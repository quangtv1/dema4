//! Thiết kế dấu: vẽ xem trước nội dung dấu (dùng chung cho trang PDF, cột phải và popup) và bàn thiết kế trong popup
//! "Sửa dấu và kết nối": bố cục có sẵn, cỡ khung, kéo / đổi cỡ từng phần, ảnh trong dấu, các dòng thông tin, phông
//! và cỡ chữ. Ô của từng phần lấy từ [`CauHinhKySo::o_dau`], cũng là nguồn của khối hiển thị khi ký, nên thứ thấy ở
//! đây là thứ in lên trang (chữ dùng phông của app nên bề rộng dòng chỉ gần đúng).

use std::cell::RefCell;
use std::collections::HashMap;

use eframe::egui::{self, Color32, Rect, RichText, Sense, Stroke, StrokeKind, TextureHandle, TextureOptions, Vec2};

use super::kieu::{self, font, KieuNut};
use super::vi_tri::BoDau;
use crate::chuc_nang::ky_so::core::cau_hinh::{BoCucTuDo, CauHinhKySo, SignatureMode, DAU_CO_KHOANG_MM, LY_DO_TOI_DA};
use crate::chuc_nang::ky_so::core::hang_so::appearance as ap;
use crate::chuc_nang::ky_so::core::pdf::khoi_chu_ky::{parse_color, ImageLayout, PartBox};
use crate::giao_dien::icon_svg;

const PT_MOI_MM: f32 = 72.0 / 25.4;
/// Cạnh nhỏ nhất của một phần khi đổi cỡ (tỉ lệ khung dấu).
const O_NHO: f64 = 0.08;
/// Điểm ảnh màn tối đa cho một mm ở bàn thiết kế.
const PX_MOI_MM_TOI_DA: f32 = 7.6;
const CO_CHU_PT: [f64; 8] = [6.0, 7.0, 8.0, 9.0, 10.0, 11.0, 12.0, 14.0];
const NEN_BAN: Color32 = Color32::from_rgb(0xEE, 0xF0, 0xF2);
const CARO: Color32 = Color32::from_rgb(0xE3, 0xE6, 0xEA);

/// Người ký của chứng thư đang chọn, để xem trước các dòng chữ.
#[derive(Clone, Debug, Default)]
pub(crate) struct NguoiXem {
    pub ten: String,
    pub chuc_vu: String,
    pub co_quan: String,
}

/// Một phần của dấu trên bàn thiết kế.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Phan {
    Anh,
    Anh2,
    Chu,
}

impl Phan {
    fn ten(self) -> &'static str {
        match self {
            Phan::Anh => "Phần ảnh",
            Phan::Anh2 => "Phần ảnh 2",
            Phan::Chu => "Phần chữ",
        }
    }
}

/// Bố cục có sẵn ở thanh "Bố cục".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum KieuXep {
    Ngang,
    Doc,
    Chong,
}

struct KeoPhan {
    phan: Phan,
    /// `None` = dời cả phần; còn lại là tay nắm (dx, dy ∈ {-1, 0, 1}).
    tay: Option<(i8, i8)>,
    o_dau: PartBox,
    tong: Vec2,
}

/// Trạng thái bàn thiết kế và ảnh xem trước đã nạp.
#[derive(Default)]
pub(crate) struct ThietKe {
    anh: RefCell<HashMap<String, Option<TextureHandle>>>,
    /// Phần đang chọn trên bàn thiết kế.
    pub(crate) chon: Option<Phan>,
    keo: Option<KeoPhan>,
    /// Cấu hình và bộ dấu lúc mở popup, để "Huỷ" trả lại.
    pub(super) goc: Option<(CauHinhKySo, BoDau)>,
}

fn hop(d: Rect, b: PartBox) -> Rect {
    Rect::from_min_size(d.min + egui::vec2(b.x as f32 * d.width(), b.y as f32 * d.height()), egui::vec2(b.w as f32 * d.width(), b.h as f32 * d.height()))
}

/// Bố cục có sẵn `kieu`: `None` là xếp theo `bo_cuc` của cấu hình (một ảnh). Có ảnh thứ hai thì kiểu nào cũng là một
/// bố cục tự do, vì xếp theo `bo_cuc` chỉ biết một ảnh.
pub(crate) fn bo_cuc_san(kieu: KieuXep, hai_anh: bool) -> Option<BoCucTuDo> {
    let o = |x, y, w, h| PartBox { x, y, w, h };
    match (kieu, hai_anh) {
        (KieuXep::Chong, _) => Some(BoCucTuDo::CHONG),
        (_, false) => None,
        (KieuXep::Ngang, true) => Some(BoCucTuDo { anh: o(0.0, 0.0, 0.25, 1.0), anh2: o(0.27, 0.0, 0.25, 1.0), chu: o(0.55, 0.0, 0.45, 1.0), chu_giua: false }),
        (KieuXep::Doc, true) => Some(BoCucTuDo { anh: o(0.0, 0.0, 0.49, 0.55), anh2: o(0.51, 0.0, 0.49, 0.55), chu: o(0.0, 0.58, 1.0, 0.42), chu_giua: true }),
    }
}

/// Đưa dấu về bố cục có sẵn `kieu`.
pub(crate) fn dat_kieu(cfg: &mut CauHinhKySo, kieu: KieuXep) {
    cfg.dau_o = bo_cuc_san(kieu, !cfg.anh2.trim().is_empty());
    if kieu != KieuXep::Chong {
        cfg.bo_cuc = if kieu == KieuXep::Doc { ImageLayout::Top } else { ImageLayout::Left };
        (cfg.ty_le_anh, cfg.khoang) = (None, None);
    }
}

/// Bố cục có sẵn đang dùng; `None` khi người dùng đã kéo thả khác đi.
pub(crate) fn kieu_dang_dung(cfg: &CauHinhKySo) -> Option<KieuXep> {
    let hai_anh = !cfg.anh2.trim().is_empty();
    match cfg.dau_o {
        None => Some(if cfg.bo_cuc.is_stacked() { KieuXep::Doc } else { KieuXep::Ngang }),
        Some(o) => [KieuXep::Ngang, KieuXep::Doc, KieuXep::Chong].into_iter().find(|k| bo_cuc_san(*k, hai_anh) == Some(o)),
    }
}

/// Ô của `phan` trong bố cục tự do; dấu đang xếp theo bố cục có sẵn thì chuyển sang tự do, giữ nguyên chỗ các phần
/// đang hiện.
fn o_tu_do(cfg: &mut CauHinhKySo, phan: Phan) -> &mut PartBox {
    let hien = cfg.o_dau();
    let o = cfg.dau_o.get_or_insert_with(|| {
        let md = bo_cuc_san(KieuXep::Ngang, true).unwrap_or(BoCucTuDo::CHONG);
        BoCucTuDo { anh: hien.anh.unwrap_or(md.anh), anh2: md.anh2, chu: hien.chu.unwrap_or(md.chu), chu_giua: hien.chu_giua }
    });
    match phan {
        Phan::Anh => &mut o.anh,
        Phan::Anh2 => &mut o.anh2,
        Phan::Chu => &mut o.chu,
    }
}

/// Thêm một ảnh vào dấu (tối đa hai). Ảnh đầu tiên bật luôn kiểu hiển thị có ảnh; ảnh thứ hai chuyển bố cục có sẵn
/// sang bản hai ảnh. Trả `false` khi đã đủ hai ảnh.
pub(crate) fn them_anh(cfg: &mut CauHinhKySo, duong: &str) -> bool {
    if cfg.anh.trim().is_empty() {
        cfg.anh = duong.to_owned();
        if cfg.hien_thi == SignatureMode::Text {
            cfg.hien_thi = SignatureMode::ImageAndText;
        }
        return true;
    }
    if !cfg.anh2.trim().is_empty() {
        return false;
    }
    let kieu = kieu_dang_dung(cfg);
    cfg.anh2 = duong.to_owned();
    if let (None, Some(k)) = (cfg.dau_o, kieu) {
        cfg.dau_o = bo_cuc_san(k, true);
    }
    true
}

/// Bỏ ảnh `phan` khỏi dấu; bỏ ảnh đầu thì ảnh thứ hai (nếu có) lên thay, giữ ô của nó.
pub(crate) fn bo_anh(cfg: &mut CauHinhKySo, phan: Phan) {
    match phan {
        Phan::Anh => {
            cfg.anh = std::mem::take(&mut cfg.anh2);
            if let Some(o) = cfg.dau_o.as_mut().filter(|_| !cfg.anh.trim().is_empty()) {
                std::mem::swap(&mut o.anh, &mut o.anh2);
            }
        }
        Phan::Anh2 => cfg.anh2.clear(),
        Phan::Chu => {}
    }
}

/// Ô sau khi dời một đoạn `d` (tỉ lệ khung), giữ cỡ, không ra ngoài khung.
pub(crate) fn doi_cho(o: PartBox, d: (f64, f64)) -> PartBox {
    PartBox { x: (o.x + d.0).clamp(0.0, (1.0 - o.w).max(0.0)), y: (o.y + d.1).clamp(0.0, (1.0 - o.h).max(0.0)), ..o }
}

/// Ô sau khi kéo tay nắm `tay` một đoạn `d` (tỉ lệ khung): cạnh đối diện đứng yên, cạnh không nhỏ hơn [`O_NHO`].
pub(crate) fn doi_o(o: PartBox, tay: (i8, i8), d: (f64, f64)) -> PartBox {
    let (mut x0, mut y0, mut x1, mut y1) = (o.x, o.y, o.x + o.w, o.y + o.h);
    match tay.0 {
        -1 => x0 = (x0 + d.0).clamp(0.0, (x1 - O_NHO).max(0.0)),
        1 => x1 = (x1 + d.0).clamp((x0 + O_NHO).min(1.0), 1.0),
        _ => {}
    }
    match tay.1 {
        -1 => y0 = (y0 + d.1).clamp(0.0, (y1 - O_NHO).max(0.0)),
        1 => y1 = (y1 + d.1).clamp((y0 + O_NHO).min(1.0), 1.0),
        _ => {}
    }
    PartBox { x: x0, y: y0, w: x1 - x0, h: y1 - y0 }
}

/// Nền ô caro (nền trong suốt của dấu) trong khung `d`.
pub(crate) fn ve_caro(ui: &egui::Ui, d: Rect) {
    const O: f32 = 12.0;
    let p = ui.painter().with_clip_rect(d.intersect(ui.clip_rect()));
    p.rect_filled(d, 0.0, Color32::WHITE);
    let (cot, hang) = ((d.width() / O).ceil() as u32, (d.height() / O).ceil() as u32);
    for h in 0..hang.min(200) {
        for c in (h % 2..cot.min(400)).step_by(2) {
            p.rect_filled(Rect::from_min_size(d.min + egui::vec2(c as f32 * O, h as f32 * O), Vec2::splat(O)), 0.0, CARO);
        }
    }
}

impl ThietKe {
    /// Ảnh xem trước của file `duong` (thu nhỏ còn tối đa 600 px); `None` khi chưa chọn hoặc không đọc được.
    fn anh_xem(&self, ctx: &egui::Context, duong: &str) -> Option<TextureHandle> {
        let duong = duong.trim();
        if duong.is_empty() {
            return None;
        }
        self.anh
            .borrow_mut()
            .entry(duong.to_owned())
            .or_insert_with(|| {
                let a = image::open(duong).ok()?.thumbnail(600, 600).to_rgba8();
                let co = [a.width() as usize, a.height() as usize];
                Some(ctx.load_texture(format!("ks_anh_dau_{duong}"), egui::ColorImage::from_rgba_unmultiplied(co, &a), TextureOptions::LINEAR))
            })
            .clone()
    }

    /// Vẽ nội dung dấu vào khung `d`; `s` là số điểm ảnh màn cho một pt của trang.
    pub(crate) fn ve_mau(&self, ui: &egui::Ui, d: Rect, s: f32, cfg: &CauHinhKySo, nguoi: &NguoiXem) {
        let o = cfg.o_dau();
        let p = ui.painter().with_clip_rect(d.intersect(ui.clip_rect()));
        for (o_anh, duong) in [(o.anh, &cfg.anh), (o.anh2, &cfg.anh2)] {
            let Some(b) = o_anh else { continue };
            let r = hop(d, b);
            match self.anh_xem(ui.ctx(), duong) {
                Some(t) => {
                    let co = t.size_vec2();
                    let k = (r.width() / co.x).min(r.height() / co.y);
                    p.image(t.id(), Rect::from_center_size(r.center(), co * k), Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
                }
                None => {
                    // Không đọc được ảnh: ô xám có biểu tượng ảnh
                    p.rect(r, 2.0, Color32::from_black_alpha(10), Stroke::new(1.0, kieu::VIEN), StrokeKind::Inside);
                    let canh = r.width().min(r.height()).clamp(8.0, 22.0);
                    icon_svg::ve_net(ui, Rect::from_center_size(r.center(), Vec2::splat(canh)), "anh", Some(kieu::CHU_MO), 1.4);
                }
            }
        }
        let Some(b) = o.chu else { return };
        let r = hop(d, b);
        let ten = if nguoi.ten.is_empty() { "…" } else { nguoi.ten.as_str() };
        let dong = cfg.dong_thong_tin(ten, &nguoi.chuc_vu, &nguoi.co_quan, "(khi ký)");
        let mau = parse_color(&cfg.mau_chu).map_or(kieu::CHU, |c| Color32::from_rgb((c[0] * 255.0) as u8, (c[1] * 255.0) as u8, (c[2] * 255.0) as u8));
        let xep = |co: f32| dong.iter().map(|x| p.layout_no_wrap(x.clone(), font(co, false), mau)).collect::<Vec<_>>();
        let co = (cfg.co_chu as f32 * s).max(1.0);
        let mut g = xep(co);
        let kich = |g: &[std::sync::Arc<egui::Galley>]| (g.iter().map(|x| x.size().x).fold(0.0_f32, f32::max), g.iter().map(|x| x.size().y).sum::<f32>());
        let (rong, cao) = kich(&g);
        let vua = (r.width() / rong.max(0.1)).min(r.height() / cao.max(0.1));
        if vua < 1.0 {
            g = xep((co * vua).max(1.0));
        }
        let mut y = r.center().y - kich(&g).1 / 2.0;
        for x in g {
            let trai = if o.chu_giua { r.center().x - x.size().x / 2.0 } else { r.left() };
            let cao_dong = x.size().y;
            p.galley(egui::pos2(trai, y), x, mau);
            y += cao_dong;
        }
    }

    /// Bàn thiết kế cao `cao`: thanh bố cục + cỡ khung (`co_mm`), khung dấu có các phần kéo / đổi cỡ được, dòng chú
    /// thích. Trả `true` khi có thay đổi.
    pub(super) fn ban(&mut self, ui: &mut egui::Ui, cfg: &mut CauHinhKySo, co_mm: &mut (f64, f64), nguoi: &NguoiXem, cao: f32) -> bool {
        let mut doi = false;
        let nhan = |ui: &mut egui::Ui, chu: &str| {
            ui.label(RichText::new(chu).font(font(13.5, false)).color(kieu::CHU_PHU));
        };
        let dang = kieu_dang_dung(cfg);
        let thanh_bo_cuc = |ui: &mut egui::Ui, cfg: &mut CauHinhKySo, doi: &mut bool| {
            nhan(ui, "Bố cục");
            for (k, ten, goi_y) in [(KieuXep::Ngang, "Ngang", "Ảnh trái, chữ phải"), (KieuXep::Doc, "Dọc", "Ảnh trên, chữ dưới"), (KieuXep::Chong, "Chồng", "Chữ đè lên ảnh")] {
                let bat = dang == Some(k);
                if kieu::nut(ui, None, ten, if bat { KieuNut::Chinh } else { KieuNut::Thuong }, true).on_hover_text(goi_y).clicked() && !bat {
                    dat_kieu(cfg, k);
                    *doi = true;
                }
            }
        };
        let o_co_khung = |ui: &mut egui::Ui, co_mm: &mut (f64, f64), doi: &mut bool| {
            nhan(ui, "Cỡ khung");
            for (i, ten) in ["Khung rộng (mm)", "Khung cao (mm)"].into_iter().enumerate() {
                if i == 1 {
                    nhan(ui, "×");
                }
                let v = if i == 0 { &mut co_mm.0 } else { &mut co_mm.1 };
                let ph = ui.add_sized([52.0, 26.0], egui::DragValue::new(v).speed(0.25).max_decimals(0).range(DAU_CO_KHOANG_MM.0..=DAU_CO_KHOANG_MM.1));
                ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::SpinButton, true, ten));
                *doi |= ph.changed();
            }
            nhan(ui, "mm");
        };
        let hep = ui.available_width() < 470.0;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            thanh_bo_cuc(ui, cfg, &mut doi);
            if !hep {
                // Cụm "Cỡ khung" rộng khoảng 216 px, dồn sát mép phải
                ui.add_space((ui.available_width() - 216.0).max(0.0));
                o_co_khung(ui, co_mm, &mut doi);
            }
        });
        if hep {
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                o_co_khung(ui, co_mm, &mut doi);
            });
        }
        ui.add_space(10.0);

        // Bàn và khung dấu
        let cao_ban = (cao - if hep { 34.0 } else { 0.0 }).max(120.0);
        let (r, nen) = ui.allocate_exact_size(egui::vec2(ui.available_width(), cao_ban), Sense::click());
        ui.painter().rect(r, 6.0, NEN_BAN, Stroke::new(1.0, kieu::VIEN_KHUNG), StrokeKind::Inside);
        let ks = PX_MOI_MM_TOI_DA.min((r.width() - 56.0) / co_mm.0 as f32).min((r.height() - 56.0) / co_mm.1 as f32).max(0.5);
        let d = Rect::from_center_size(r.center(), egui::vec2(co_mm.0 as f32 * ks, co_mm.1 as f32 * ks));
        ui.painter().rect_filled(d.translate(egui::vec2(0.0, 2.0)).expand(1.0), 0.0, Color32::from_black_alpha(22));
        ve_caro(ui, d);
        ui.painter().rect_stroke(d, 0.0, Stroke::new(1.0, Color32::from_rgb(0xC9, 0xCC, 0xD1)), StrokeKind::Outside);
        self.ve_mau(ui, d, ks / PT_MOI_MM, cfg, nguoi);
        if nen.clicked() {
            self.chon = None;
        }

        let hien = cfg.o_dau();
        let mut ds: Vec<(Phan, PartBox)> = [(Phan::Anh, hien.anh), (Phan::Anh2, hien.anh2), (Phan::Chu, hien.chu)].into_iter().filter_map(|(p, o)| Some((p, o?))).collect();
        if self.chon.is_some_and(|c| !ds.iter().any(|(p, _)| *p == c)) {
            self.chon = None;
        }
        if ds.is_empty() {
            ui.painter().text(egui::pos2(r.center().x, d.bottom() + 16.0), egui::Align2::CENTER_CENTER, "Đang chọn \"Ẩn hết\": vẫn ký số, không in gì lên trang", font(12.5, false), kieu::CHU_PHU);
        }
        // Phần đang chọn nhận chuột sau cùng nên nằm trên các phần khác (kể cả khi bị phần khác phủ kín)
        ds.sort_by_key(|(p, _)| self.chon == Some(*p));
        let mut moi: Option<(Phan, PartBox)> = None;
        let ti_le = |v: Vec2| (f64::from(v.x / d.width()), f64::from(v.y / d.height()));
        for (phan, b) in ds {
            let rr = hop(d, b);
            let ph = ui.interact(rr, ui.scope_id().with(("ks_tk_phan", phan as u8)), Sense::click_and_drag());
            ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, phan.ten()));
            let chon = self.chon == Some(phan);
            if chon {
                ui.painter().rect_stroke(rr, 0.0, Stroke::new(1.5, kieu::XANH), StrokeKind::Inside);
            } else if ph.hovered() {
                ui.painter().rect_stroke(rr, 0.0, Stroke::new(1.0, kieu::XANH.gamma_multiply(0.5)), StrokeKind::Inside);
            }
            if ph.clicked() || ph.drag_started() {
                self.chon = Some(phan);
            }
            if ph.drag_started() {
                self.keo = Some(KeoPhan { phan, tay: None, o_dau: b, tong: Vec2::ZERO });
            }
            if ph.dragged() {
                if let Some(k) = self.keo.as_mut().filter(|k| k.phan == phan && k.tay.is_none()) {
                    k.tong += ph.drag_delta();
                    moi = Some((phan, doi_cho(k.o_dau, ti_le(k.tong))));
                }
            }
            if ph.drag_stopped() {
                self.keo = None;
            }
            ph.on_hover_cursor(egui::CursorIcon::Grab);
            if !chon {
                continue;
            }
            for (dx, dy) in [(-1_i8, -1_i8), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)] {
                let tam = egui::pos2(rr.center().x + f32::from(dx) * rr.width() / 2.0, rr.center().y + f32::from(dy) * rr.height() / 2.0);
                let pt = ui.interact(Rect::from_center_size(tam, Vec2::splat(14.0)), ui.scope_id().with(("ks_tk_tay", dx, dy)), Sense::drag());
                pt.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Tay nắm phần {dx} {dy}")));
                ui.painter().rect(Rect::from_center_size(tam, Vec2::splat(8.0)), 0.0, Color32::WHITE, Stroke::new(1.5, kieu::XANH), StrokeKind::Inside);
                if pt.drag_started() {
                    self.keo = Some(KeoPhan { phan, tay: Some((dx, dy)), o_dau: b, tong: Vec2::ZERO });
                }
                if pt.dragged() {
                    if let Some(k) = self.keo.as_mut().filter(|k| k.phan == phan && k.tay == Some((dx, dy))) {
                        k.tong += pt.drag_delta();
                        moi = Some((phan, doi_o(k.o_dau, (dx, dy), ti_le(k.tong))));
                    }
                }
                if pt.drag_stopped() {
                    self.keo = None;
                }
                pt.on_hover_cursor(match (dx, dy) {
                    (0, _) => egui::CursorIcon::ResizeVertical,
                    (_, 0) => egui::CursorIcon::ResizeHorizontal,
                    (a, b) if a == b => egui::CursorIcon::ResizeNwSe,
                    _ => egui::CursorIcon::ResizeNeSw,
                });
            }
            // Mũi tên dời 1% khi không gõ ở ô nào
            if ui.ctx().memory(|m| m.focused().is_none()) {
                let buoc = ui.input(|i| {
                    let co = |k| i32::from(i.key_pressed(k));
                    (co(egui::Key::ArrowRight) - co(egui::Key::ArrowLeft), co(egui::Key::ArrowDown) - co(egui::Key::ArrowUp))
                });
                if buoc != (0, 0) {
                    moi = Some((phan, doi_cho(b, (f64::from(buoc.0) * 0.01, f64::from(buoc.1) * 0.01))));
                }
            }
        }
        if let Some((phan, b)) = moi {
            *o_tu_do(cfg, phan) = b;
            doi = true;
        }

        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(14.0, 2.0);
            let chu = |ui: &mut egui::Ui, t: &str| {
                ui.label(RichText::new(t).font(font(12.0, false)).color(kieu::CHU_PHU));
            };
            chu(ui, "Ô caro = nền trong suốt, dấu in đè lên trang");
            chu(ui, "Kéo để dời · kéo ô góc để đổi cỡ · mũi tên dời 1%");
        });
        doi
    }

    /// Phần "Ảnh trong dấu": tối đa hai ảnh, mỗi dòng có ảnh nhỏ, tên file, "Đổi…" và nút bỏ. Bấm dòng để chọn phần
    /// đó trên bàn thiết kế (cần khi phần bị chữ phủ kín). Trả `true` khi có thay đổi.
    pub(super) fn the_anh(&mut self, ui: &mut egui::Ui, cfg: &mut CauHinhKySo) -> bool {
        let mut doi = false;
        let so = [&cfg.anh, &cfg.anh2].iter().filter(|a| !a.trim().is_empty()).count();
        let chon_file = || rfd::FileDialog::new().set_title("Chọn ảnh chữ ký / dấu").add_filter("Ảnh", &["png", "jpg", "jpeg"]).pick_file().map(|p| p.display().to_string());
        kieu::the(
            ui,
            "",
            "Ảnh trong dấu",
            |ui| {
                ui.label(RichText::new(format!("{so}/2")).font(font(13.0, false)).color(kieu::CHU_PHU));
            },
            |ui| {
                for phan in [Phan::Anh, Phan::Anh2] {
                    let duong = if phan == Phan::Anh { cfg.anh.clone() } else { cfg.anh2.clone() };
                    if duong.trim().is_empty() {
                        continue;
                    }
                    let ten = std::path::Path::new(duong.trim()).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    let (r, ph) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 36.0), Sense::click());
                    let chon = self.chon == Some(phan);
                    ui.painter().rect(r, 6.0, if chon { kieu::XANH_NHAT } else { Color32::WHITE }, Stroke::new(1.0, if chon { kieu::XANH } else { kieu::VIEN_KHUNG }), StrokeKind::Inside);
                    let o_nho = Rect::from_min_size(r.min + egui::vec2(6.0, 4.0), Vec2::splat(28.0));
                    match self.anh_xem(ui.ctx(), &duong) {
                        Some(t) => {
                            let co = t.size_vec2();
                            let k = (o_nho.width() / co.x).min(o_nho.height() / co.y);
                            ui.painter().image(t.id(), Rect::from_center_size(o_nho.center(), co * k), Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
                        }
                        None => icon_svg::ve_net(ui, o_nho.shrink(6.0), "anh", Some(kieu::CHU_MO), 1.4),
                    }
                    let g = crate::app::trang_chu::cat(ui.painter(), &ten, font(13.5, false), kieu::CHU, (r.width() - 44.0 - 86.0).max(20.0), true);
                    ui.painter().galley(egui::pos2(r.left() + 42.0, r.center().y - g.size().y / 2.0), g, Color32::PLACEHOLDER);
                    let so_anh = if phan == Phan::Anh { "" } else { " 2" };
                    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Chọn ảnh{so_anh}")));
                    if ph.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        self.chon = Some(phan);
                    }
                    // "Đổi…" và ✕ ở mép phải, vẽ đè lên dòng
                    let rx = Rect::from_center_size(egui::pos2(r.right() - 16.0, r.center().y), Vec2::splat(22.0));
                    let bo = ui.interact(rx, ui.scope_id().with(("ks_tk_bo_anh", phan as u8)), Sense::click());
                    bo.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Bỏ ảnh{so_anh}")));
                    ui.painter().text(rx.center(), egui::Align2::CENTER_CENTER, "×", font(16.0, false), kieu::CHU_PHU);
                    if bo.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        bo_anh(cfg, phan);
                        self.chon = None;
                        doi = true;
                    }
                    let rd = Rect::from_min_max(egui::pos2(rx.left() - 46.0, r.top()), egui::pos2(rx.left() - 4.0, r.bottom()));
                    let doi_anh = ui.interact(rd, ui.scope_id().with(("ks_tk_doi_anh", phan as u8)), Sense::click());
                    doi_anh.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, format!("Đổi ảnh{so_anh}")));
                    ui.painter().text(rd.center(), egui::Align2::CENTER_CENTER, "Đổi…", font(13.5, false), kieu::XANH_CHU);
                    if doi_anh.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        if let Some(p) = chon_file() {
                            *(if phan == Phan::Anh { &mut cfg.anh } else { &mut cfg.anh2 }) = p;
                            doi = true;
                        }
                    }
                }
                if so < 2 && kieu::link(ui, "＋ Thêm ảnh…", kieu::XANH_CHU).on_hover_text("Ảnh PNG / JPG, nền trong suốt càng tốt").clicked() {
                    if let Some(p) = chon_file() {
                        doi |= them_anh(cfg, &p);
                    }
                }
            },
        );
        doi
    }
}

/// Phần "Thông tin hiển thị": các dòng hiện trong dấu, lý do ký, phông và cỡ chữ. `loi_font`: phông đang chọn không
/// có trên máy. Trả `true` khi có thay đổi.
pub(super) fn the_thong_tin(ui: &mut egui::Ui, cfg: &mut CauHinhKySo, loi_font: Option<&str>) -> bool {
    let mut doi = false;
    kieu::the(ui, "khung_ky", "Thông tin hiển thị", |_| {}, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(16.0, 6.0);
            let truoc = cfg.dong;
            let d = &mut cfg.dong;
            for (bat, ten) in [(&mut d.ky_boi, "Ký bởi"), (&mut d.chuc_vu, "Chức vụ"), (&mut d.co_quan, "Cơ quan"), (&mut d.ngay, "Ngày ký"), (&mut d.ly_do, "Lý do")] {
                doi |= kieu::tick_chu(ui, bat, ten).changed();
            }
            // Dấu phải còn ít nhất một dòng
            if cfg.dong.so_bat() == 0 {
                cfg.dong = truoc;
            }
        });
        let dong = |ui: &mut egui::Ui, nhan: &str, noi_dung: &mut dyn FnMut(&mut egui::Ui)| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let (r, _) = ui.allocate_exact_size(egui::vec2(70.0, 26.0), Sense::hover());
                ui.painter().text(egui::pos2(r.left(), r.center().y), egui::Align2::LEFT_CENTER, nhan, font(13.5, false), kieu::CHU_PHU);
                noi_dung(ui);
            });
        };
        dong(ui, "Lý do", &mut |ui| {
            let r = ui.add(kieu::o_nhap(&mut cfg.ly_do).char_limit(LY_DO_TOI_DA).hint_text("Lý do ký").desired_width(ui.available_width()));
            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Lý do"));
            if r.lost_focus() {
                cfg.lam_sach();
            }
            doi |= r.changed() || r.lost_focus();
        });
        dong(ui, "Phông chữ", &mut |ui| {
            let mut f = cfg.font.clone();
            egui::ComboBox::from_id_salt("ks_tk_font").width(ui.available_width()).selected_text(f.clone()).show_ui(ui, |ui| {
                for ten in ap::FONT_FAMILIES {
                    ui.selectable_value(&mut f, ten.to_owned(), ten);
                }
            });
            if f != cfg.font {
                cfg.font = f;
                doi = true;
            }
        });
        dong(ui, "Cỡ chữ", &mut |ui| {
            let mut c = cfg.co_chu;
            egui::ComboBox::from_id_salt("ks_tk_co_chu").width(84.0).selected_text(format!("{c} pt")).show_ui(ui, |ui| {
                for z in CO_CHU_PT {
                    ui.selectable_value(&mut c, z, format!("{z} pt"));
                }
            });
            if c != cfg.co_chu {
                cfg.co_chu = c;
                doi = true;
            }
            ui.label(RichText::new(format!("≈ {:.1} mm", cfg.co_chu as f32 / PT_MOI_MM)).font(font(13.0, false)).color(kieu::CHU_PHU));
        });
        if loi_font.is_some() {
            ui.add(egui::Label::new(RichText::new(format!("Không tìm thấy font {} trên máy", cfg.font)).font(font(13.5, false)).color(kieu::DO)).wrap());
        }
    });
    doi
}

#[cfg(test)]
mod tests {
    use super::*;

    fn o(x: f64, y: f64, w: f64, h: f64) -> PartBox {
        PartBox { x, y, w, h }
    }

    #[test]
    fn doi_cho_va_doi_co_khong_ra_ngoai_khung() {
        assert_eq!(doi_cho(o(0.5, 0.5, 0.4, 0.4), (0.3, -0.9)), o(0.6, 0.0, 0.4, 0.4));
        // Kéo tay nắm phải dưới ra quá khung: dừng ở mép; kéo tay nắm trái qua cạnh phải: giữ cạnh nhỏ nhất
        assert_eq!(doi_o(o(0.2, 0.2, 0.3, 0.3), (1, 1), (0.9, 0.9)), o(0.2, 0.2, 0.8, 0.8));
        let hep = doi_o(o(0.2, 0.2, 0.3, 0.3), (-1, 0), (0.9, 0.0));
        assert!((hep.w - O_NHO).abs() < 1e-9 && (hep.x + hep.w - 0.5).abs() < 1e-9 && hep.h == 0.3, "{hep:?}");
    }

    #[test]
    fn bo_cuc_co_san_va_viec_them_bo_anh() {
        let mut c = CauHinhKySo::default();
        assert_eq!(kieu_dang_dung(&c), Some(KieuXep::Ngang));
        assert!(them_anh(&mut c, "/a.png"));
        assert_eq!((c.hien_thi, c.dau_o), (SignatureMode::ImageAndText, None), "ảnh đầu bật kiểu có ảnh, vẫn xếp theo bố cục có sẵn");
        dat_kieu(&mut c, KieuXep::Doc);
        assert_eq!((kieu_dang_dung(&c), c.bo_cuc), (Some(KieuXep::Doc), ImageLayout::Top));
        // Ảnh thứ hai: bố cục Dọc chuyển sang bản hai ảnh, cả ba phần đều có ô
        assert!(them_anh(&mut c, "/b.png"));
        assert_eq!(kieu_dang_dung(&c), Some(KieuXep::Doc));
        let hien = c.o_dau();
        assert!(hien.anh.is_some() && hien.anh2.is_some() && hien.chu.is_some() && hien.chu_giua);
        assert!(!them_anh(&mut c, "/c.png"), "tối đa hai ảnh");
        // Bỏ ảnh đầu: ảnh thứ hai lên thay và giữ ô của nó
        let o_anh2 = c.dau_o.unwrap().anh2;
        bo_anh(&mut c, Phan::Anh);
        assert_eq!((c.anh.as_str(), c.anh2.as_str()), ("/b.png", ""));
        assert_eq!(c.dau_o.unwrap().anh, o_anh2);
        dat_kieu(&mut c, KieuXep::Chong);
        assert_eq!(c.dau_o, Some(BoCucTuDo::CHONG));
    }

    #[test]
    fn keo_mot_phan_chuyen_sang_bo_cuc_tu_do_va_giu_cho_phan_con_lai() {
        let mut c = CauHinhKySo { anh: "/a.png".into(), hien_thi: SignatureMode::ImageAndText, ..Default::default() };
        let truoc = c.o_dau();
        *o_tu_do(&mut c, Phan::Chu) = o(0.5, 0.5, 0.5, 0.5);
        let sau = c.o_dau();
        assert_eq!(sau.anh, truoc.anh, "ảnh không bị dời");
        assert_eq!(sau.chu, Some(o(0.5, 0.5, 0.5, 0.5)));
        assert_eq!(kieu_dang_dung(&c), None, "không còn là bố cục có sẵn");
    }
}
