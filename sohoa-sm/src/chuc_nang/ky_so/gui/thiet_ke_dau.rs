//! Thiết kế dấu: vẽ xem trước nội dung dấu (dùng chung cho trang PDF, cột phải và popup) và bàn thiết kế trong popup
//! "Thiết kế dấu": vùng xem dấu (cỡ khung, thu phóng, kéo / đổi cỡ từng phần), ảnh trong dấu, các dòng thông tin,
//! phông, cỡ và kiểu chữ. Ô của từng phần lấy từ [`CauHinhKySo::o_dau`], cũng là nguồn của khối hiển thị khi ký, nên thứ thấy ở
//! đây là thứ in lên trang (chữ dùng phông của app nên bề rộng dòng chỉ gần đúng).

use std::cell::RefCell;
use std::collections::HashMap;

use eframe::egui::{self, Color32, Rect, RichText, Sense, Stroke, StrokeKind, TextureHandle, TextureOptions, Vec2};

use super::kieu::{self, font};
use super::vi_tri::BoDau;
use crate::chuc_nang::ky_so::core::cau_hinh::{chu_ngay_ky, BoCucTuDo, SO_DONG_THONG_TIN, TRUONG, CauHinhKySo, DinhDangNgay, HuongAnh, MuiGio, KieuChu, KieuDoan, SignatureMode, DAU_CO_KHOANG_MM, LY_DO_TOI_DA};
use crate::chuc_nang::ky_so::core::hang_so::appearance as ap;
use crate::chuc_nang::ky_so::core::pdf::khoi_chu_ky::{parse_color, PartBox};
use crate::giao_dien::chu_de;
use crate::giao_dien::khung_hop::ke_ngang;
use crate::giao_dien::icon_svg;

const PT_MOI_MM: f32 = 72.0 / 25.4;
/// Cạnh nhỏ nhất của một phần khi đổi cỡ (tỉ lệ khung dấu).
const O_NHO: f64 = 0.08;
/// Khoảng thu phóng vùng xem dấu (1 = khung dấu vừa vùng xem) và bước mỗi lần bấm.
const ZOOM_KHOANG: (f32, f32) = (0.25, 4.0);
/// Bề rộng tay nắm ⋮ ở đầu mỗi trường thông tin (kéo để đổi vị trí).
const TAY_NAM: f32 = 10.0;
const ZOOM_BUOC: f32 = 0.25;
const NEN_BAN: Color32 = Color32::from_rgb(0xEE, 0xF0, 0xF2);
const CARO: Color32 = Color32::from_rgb(0xE3, 0xE6, 0xEA);

/// Người ký của chứng thư đang chọn, để xem trước các dòng chữ.
#[derive(Clone, Debug, Default)]
pub(crate) struct NguoiXem {
    pub ten: String,
    pub chuc_vu: String,
    pub co_quan: String,
    pub email: String,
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

/// Các kiểu xếp ảnh và chữ có sẵn (dấu chưa kéo thả thì đang theo một trong các kiểu này).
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
    /// Cấu hình và bộ dấu lúc mở popup, để nút ✕ trả lại.
    pub(super) goc: Option<(CauHinhKySo, BoDau)>,
    /// Mức thu phóng vùng xem dấu; `None` = 1 (khung dấu vừa vùng xem).
    zoom: Option<f32>,
    /// Bề rộng cột phải của popup sau khi người dùng kéo vạch giữa (giữ trong phiên).
    pub(super) rong_phai: Option<f32>,
    /// Chiều cao nội dung cột phải đo ở khung trước: popup cao vừa đủ để cột này không phải cuộn (nếu màn hình đủ).
    pub(super) cao_cot_phai: f32,
    /// Đang đặt tên cho mẫu mới: nội dung ô tên.
    pub(super) ten_moi: Option<String>,
    /// Đang hỏi xác nhận xoá mẫu đang chọn.
    pub(super) hoi_xoa: bool,
    /// Ô thông tin đang ở chế độ đổi kiểu chữ từng đoạn (vào bằng bấm đúp): bấm / bôi đen để chọn đoạn, không kéo ô.
    pub(super) sua_chu: bool,
    /// Các đoạn đang chọn: (dòng, 0 = tiêu đề / 1 = thông tin).
    pub(super) doan_chon: Vec<(usize, usize)>,
    /// Vị trí ký tự nơi bắt đầu bôi đen.
    keo_chon: Option<usize>,
}

/// Nền của đoạn đang chọn trong ô thông tin.
const NEN_DOAN_CHON: Color32 = Color32::from_rgb(0xBF, 0xDD, 0xF9);

/// Một đoạn của cụm thông tin: (dòng, phần) và khoảng ký tự của nó trong chữ đã dàn.
type ViTriDoan = ((usize, usize), std::ops::Range<usize>);

/// Chữ của cụm thông tin sau khi vẽ, để dò đoạn nằm dưới con trỏ.
struct ChuDaVe {
    galley: std::sync::Arc<egui::Galley>,
    /// Điểm đã đặt chữ trên màn.
    goc: egui::Pos2,
    doan: Vec<ViTriDoan>,
}

impl ChuDaVe {
    /// Vị trí ký tự tại điểm `p` trên màn.
    fn ky_tu_tai(&self, p: egui::Pos2) -> usize {
        self.galley.cursor_from_pos(p - self.goc).index.into()
    }
}

/// Một mục trong khung "Mẫu": tiêu đề (kèm chữ mờ bên phải) rồi nội dung.
fn muc(ui: &mut egui::Ui, tieu_de: &str, phai: Option<String>, noi_dung: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new().inner_margin(egui::Margin::symmetric(12, 10)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 8.0;
        ui.horizontal(|ui| {
            ui.label(RichText::new(tieu_de).font(font(13.5, false)).color(kieu::chu()));
            if let Some(p) = phai {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new(p).font(font(13.0, false)).color(kieu::CHU_PHU));
                });
            }
        });
        noi_dung(ui);
    });
}

/// Nút nhỏ nền trắng của cụm thu phóng; `bo` = (bo tròn đầu trái, bo tròn đầu phải) để cả cụm thành một viên thuốc.
fn nut_zoom(ui: &mut egui::Ui, chu: &str, rong: f32, bat: bool, ten: &str, bo: (bool, bool)) -> egui::Response {
    let (r, ph) = ui.allocate_exact_size(egui::vec2(rong, chu_de::khung(26.0)), if bat { Sense::click() } else { Sense::hover() });
    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, bat, ten));
    let re = bat && ph.hovered();
    let bo_goc = if kieu::co_dien() { 3 } else { (r.height() / 2.0) as u8 };
    let (trai, phai) = (if bo.0 { bo_goc } else { 0 }, if bo.1 { bo_goc } else { 0 });
    let goc = egui::CornerRadius { nw: trai, sw: trai, ne: phai, se: phai };
    ui.painter().rect(r, goc, if re { kieu::nen_chon() } else { Color32::WHITE }, Stroke::new(1.0, kieu::vien_o()), StrokeKind::Inside);
    ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, chu, font(if rong > 40.0 { 12.0 } else { 15.0 }, false), if !bat { kieu::CHU_MO } else if re { kieu::XANH_CHU } else { kieu::chu() });
    if bat { ph.on_hover_cursor(egui::CursorIcon::PointingHand) } else { ph }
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
    /// Ảnh xem trước của file `duong` (thu nhỏ còn tối đa 600 px), đã lật / xoay theo `huong`; `None` khi chưa chọn
    /// hoặc không đọc được.
    fn anh_xem(&self, ctx: &egui::Context, duong: &str, huong: HuongAnh) -> Option<TextureHandle> {
        let duong = duong.trim();
        if duong.is_empty() {
            return None;
        }
        let khoa = format!("{}{}|{duong}", huong.xoay % 4, u8::from(huong.lat));
        self.anh
            .borrow_mut()
            .entry(khoa.clone())
            .or_insert_with(|| {
                let a = huong.ap(image::open(duong).ok()?.thumbnail(600, 600)).to_rgba8();
                let co = [a.width() as usize, a.height() as usize];
                Some(ctx.load_texture(format!("ks_anh_dau_{khoa}"), egui::ColorImage::from_rgba_unmultiplied(co, &a), TextureOptions::LINEAR))
            })
            .clone()
    }

    /// Vẽ nội dung dấu vào khung `d`; `s` là số điểm ảnh màn cho một pt của trang.
    pub(crate) fn ve_mau(&self, ui: &egui::Ui, d: Rect, s: f32, cfg: &CauHinhKySo, nguoi: &NguoiXem) {
        self.ve_mau_chon(ui, d, s, cfg, nguoi, &[]);
    }

    /// Như [`Self::ve_mau`], tô nền các đoạn `chon` của cụm thông tin; trả chữ đã vẽ (nếu dấu có phần chữ).
    fn ve_mau_chon(&self, ui: &egui::Ui, d: Rect, s: f32, cfg: &CauHinhKySo, nguoi: &NguoiXem, chon: &[(usize, usize)]) -> Option<ChuDaVe> {
        let o = cfg.o_dau();
        let p = ui.painter().with_clip_rect(d.intersect(ui.clip_rect()));
        for (o_anh, duong, huong) in [(o.anh, &cfg.anh, cfg.huong_anh(false)), (o.anh2, &cfg.anh2, cfg.huong_anh(true))] {
            let Some(b) = o_anh else { continue };
            let r = hop(d, b);
            match self.anh_xem(ui.ctx(), duong, huong) {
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
        let b = o.chu?;
        let r = hop(d, b);
        let ten = if nguoi.ten.is_empty() { "…" } else { nguoi.ten.as_str() };
        let mau = parse_color(&cfg.mau_chu).map_or(kieu::CHU, |c| Color32::from_rgb((c[0] * 255.0) as u8, (c[1] * 255.0) as u8, (c[2] * 255.0) as u8));
        // Chữ dấu mô phỏng cỡ thật trên giấy theo tỉ lệ trang nên dùng `font_goc` (không đổi theo cỡ chữ giao diện).
        // Giữ đúng cỡ chữ đã chọn; dòng dài hơn ô thì xuống dòng (như khi ký). Mỗi dòng hai đoạn (tiêu đề, thông tin),
        // mỗi đoạn một kiểu chữ.
        let co = (cfg.co_chu as f32 * s).max(1.0);
        // Ngày ký xem trước là giờ mẫu cố định (lấy lần đầu vẽ) để chữ không nháy theo từng giây; khi ký dùng giờ ký thật
        static GIO_MAU: std::sync::OnceLock<(i64, u32)> = std::sync::OnceLock::new();
        let (giay, ms) = *GIO_MAU.get_or_init(|| (crate::chuc_nang::ky_so::core::kiem_tra::clock_now_ms().0, 123));
        let gio = chu_ngay_ky(giay, ms, cfg.dinh_dang_ngay, cfg.mui_gio);
        let cac_dong = cfg.doan_thong_tin(ten, &nguoi.chuc_vu, &nguoi.co_quan, &nguoi.email, &gio);
        let mut job = egui::text::LayoutJob::default();
        job.wrap.max_width = r.width();
        job.halign = if o.chu_giua { egui::Align::Center } else { egui::Align::LEFT };
        let mut doan: Vec<ViTriDoan> = Vec::new();
        let mut so_ky_tu = 0;
        let so_dong = cac_dong.len();
        for (thu, (dong, nhan, gia_tri)) in cac_dong.into_iter().enumerate() {
            let gia_tri = if thu + 1 < so_dong { gia_tri + "\n" } else { gia_tri };
            for (phan, chu) in [nhan, gia_tri].into_iter().enumerate() {
                let k = cfg.kieu_cua(dong, phan);
                let dai = chu.chars().count();
                let nen = if chon.contains(&(dong, phan)) { NEN_DOAN_CHON } else { Color32::TRANSPARENT };
                job.append(&chu, 0.0, egui::TextFormat { font_id: kieu::font_goc(co, k.dam), color: mau, italics: k.nghieng, background: nen, ..Default::default() });
                doan.push(((dong, phan), so_ky_tu..so_ky_tu + dai));
                so_ky_tu += dai;
            }
        }
        let g = p.layout_job(job);
        let tren = if g.size().y < r.height() { r.center().y - g.size().y / 2.0 } else { r.top() };
        let goc = egui::pos2(if o.chu_giua { r.center().x } else { r.left() }, tren);
        p.with_clip_rect(d.intersect(ui.clip_rect())).galley(goc, g.clone(), mau);
        Some(ChuDaVe { galley: g, goc, doan })
    }

    /// Vùng xem dấu cao `cao`: hàng "Cỡ khung" (`co_mm`, trái) và cụm thu phóng (phải) nằm trong vùng, bên dưới là
    /// khung dấu có các phần kéo / đổi cỡ được (phóng to quá vùng thì cuộn), rồi dòng chú thích. Trả `true` khi có
    /// thay đổi.
    pub(super) fn ban(&mut self, ui: &mut egui::Ui, cfg: &mut CauHinhKySo, co_mm: &mut (f64, f64), nguoi: &NguoiXem, cao: f32) -> bool {
        let mut doi = false;
        let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), cao), Sense::hover());
        ui.painter().rect(r, f32::from(kieu::goc(12, 3)), NEN_BAN, Stroke::new(1.0, kieu::vien_khung()), StrokeKind::Inside);
        let mut zoom = self.zoom.unwrap_or(1.0).clamp(ZOOM_KHOANG.0, ZOOM_KHOANG.1);
        let hang = Rect::from_min_max(r.min + egui::vec2(12.0, chu_de::khung(9.0)), egui::pos2(r.right() - 12.0, r.top() + chu_de::khung(37.0)));
        ui.scope_builder(egui::UiBuilder::new().max_rect(hang).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let nhan = |ui: &mut egui::Ui, chu: &str| {
                ui.label(RichText::new(chu).font(font(13.5, false)).color(kieu::CHU_PHU));
            };
            nhan(ui, "Cỡ khung");
            for (i, ten) in ["Khung rộng (mm)", "Khung cao (mm)"].into_iter().enumerate() {
                if i == 1 {
                    nhan(ui, "×");
                }
                let v = if i == 0 { &mut co_mm.0 } else { &mut co_mm.1 };
                doi |= kieu::o_so(ui, ten, v, DAU_CO_KHOANG_MM.0..=DAU_CO_KHOANG_MM.1, 1.0, 0, 64.0, ten);
            }
            nhan(ui, "mm");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = -1.0;
                if nut_zoom(ui, "+", 30.0, zoom < ZOOM_KHOANG.1 - 0.01, "Phóng to", (false, true)).clicked() {
                    zoom += ZOOM_BUOC;
                }
                if nut_zoom(ui, &format!("{:.0}%", zoom * 100.0), 50.0, true, "Về vừa vùng xem", (false, false)).on_hover_text("Về vừa vùng xem (100%)").clicked() {
                    zoom = 1.0;
                }
                if nut_zoom(ui, "–", 30.0, zoom > ZOOM_KHOANG.0 + 0.01, "Thu nhỏ", (true, false)).clicked() {
                    zoom -= ZOOM_BUOC;
                }
            });
        });
        zoom = ((zoom / ZOOM_BUOC).round() * ZOOM_BUOC).clamp(ZOOM_KHOANG.0, ZOOM_KHOANG.1);
        self.zoom = Some(zoom);

        // Vùng chứa khung dấu, dưới hàng trên. 100% = khung vừa vùng (hết bề ngang, hoặc hết chiều cao nếu khung cao)
        let vung = Rect::from_min_max(egui::pos2(r.left() + 6.0, hang.bottom() + 6.0), egui::pos2(r.right() - 6.0, r.bottom() - 6.0));
        let le = 14.0;
        let ks = ((vung.width() - 2.0 * le) / co_mm.0 as f32).min((vung.height() - 2.0 * le) / co_mm.1 as f32).max(0.5) * zoom;
        let co_khung = egui::vec2(co_mm.0 as f32 * ks, co_mm.1 as f32 * ks);
        ui.scope_builder(egui::UiBuilder::new().max_rect(vung), |ui| {
            egui::ScrollArea::both().id_salt("ks_tk_ban").auto_shrink([false, false]).show(ui, |ui| {
                let kich = egui::vec2((vung.width() - 2.0).max(co_khung.x + 2.0 * le), (vung.height() - 2.0).max(co_khung.y + 2.0 * le));
                let (rr, nen) = ui.allocate_exact_size(kich, Sense::click());
                let d = Rect::from_center_size(rr.center(), co_khung);
                doi |= self.khung_dau(ui, cfg, nguoi, d, ks, &nen);
            });
        });

        doi
    }

    /// Khung dấu `d` (`ks` điểm ảnh màn cho một mm) trên nền `nen`: vẽ dấu và nhận kéo / đổi cỡ từng phần.
    fn khung_dau(&mut self, ui: &mut egui::Ui, cfg: &mut CauHinhKySo, nguoi: &NguoiXem, d: Rect, ks: f32, nen: &egui::Response) -> bool {
        let mut doi = false;
        ui.painter().rect_filled(d.translate(egui::vec2(0.0, 2.0)).expand(1.0), 0.0, Color32::from_black_alpha(22));
        ve_caro(ui, d);
        ui.painter().rect_stroke(d, 0.0, Stroke::new(1.0, Color32::from_rgb(0xC9, 0xCC, 0xD1)), StrokeKind::Outside);
        let doan_chon = if self.sua_chu { self.doan_chon.clone() } else { Vec::new() };
        let chu_ve = self.ve_mau_chon(ui, d, ks / PT_MOI_MM, cfg, nguoi, &doan_chon);
        if nen.clicked() {
            self.chon = None;
            self.thoi_sua_chu();
        }

        let hien = cfg.o_dau();
        let mut ds: Vec<(Phan, PartBox)> = [(Phan::Anh, hien.anh), (Phan::Anh2, hien.anh2), (Phan::Chu, hien.chu)].into_iter().filter_map(|(p, o)| Some((p, o?))).collect();
        if self.chon.is_some_and(|c| !ds.iter().any(|(p, _)| *p == c)) {
            self.chon = None;
        }
        if ds.is_empty() {
            ui.painter().text(egui::pos2(d.center().x, d.bottom() + 16.0), egui::Align2::CENTER_CENTER, "Đang chọn \"Ẩn hết\": vẫn ký số, không in gì lên trang", font(12.5, false), kieu::CHU_PHU);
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
            // Ô thông tin đang đổi kiểu chữ: bấm để chọn một đoạn (giữ Shift để chọn thêm), kéo để bôi đen nhiều
            // đoạn; ô không dời, không đổi cỡ. Nội dung không sửa được.
            if phan == Phan::Chu && self.sua_chu {
                ui.painter().rect_stroke(rr, 0.0, Stroke::new(2.0, kieu::nhan()), StrokeKind::Outside);
                if let Some(c) = &chu_ve {
                    let tai = ph.interact_pointer_pos().map(|p| c.ky_tu_tai(p));
                    let trong = |lo: usize, hi: usize| -> Vec<(usize, usize)> { c.doan.iter().filter(|(_, r)| r.start < hi && r.end > lo).map(|(k, _)| *k).collect() };
                    if ph.drag_started() {
                        self.keo_chon = tai;
                    }
                    if let (true, Some(a), Some(b)) = (ph.dragged(), self.keo_chon, tai) {
                        self.doan_chon = trong(a.min(b), a.max(b).max(a.min(b) + 1));
                    }
                    if ph.drag_stopped() {
                        self.keo_chon = None;
                    }
                    if let (true, Some(i)) = (ph.clicked(), tai) {
                        let moi = trong(i, i + 1);
                        if ui.input(|x| x.modifiers.shift || x.modifiers.command) {
                            for k in moi {
                                match self.doan_chon.iter().position(|x| *x == k) {
                                    Some(vt) => {
                                        self.doan_chon.remove(vt);
                                    }
                                    None => self.doan_chon.push(k),
                                }
                            }
                        } else {
                            self.doan_chon = moi;
                        }
                    }
                }
                ph.on_hover_cursor(egui::CursorIcon::Text);
                continue;
            }
            if phan == Phan::Chu && ph.double_clicked() {
                self.sua_chu = true;
                self.chon = Some(Phan::Chu);
                self.doan_chon = chu_ve.as_ref().zip(ph.interact_pointer_pos()).map(|(c, p)| { let i = c.ky_tu_tai(p); c.doan.iter().filter(|(_, r)| r.contains(&i)).map(|(k, _)| *k).collect() }).unwrap_or_default();
            }
            if (ph.clicked() || ph.drag_started()) && phan != Phan::Chu {
                self.thoi_sua_chu();
            }
            if chon {
                ui.painter().rect_stroke(rr, 0.0, Stroke::new(1.5, kieu::nhan()), StrokeKind::Inside);
            } else if ph.hovered() {
                ui.painter().rect_stroke(rr, 0.0, Stroke::new(1.0, kieu::nhan().gamma_multiply(0.5)), StrokeKind::Inside);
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
                ui.painter().rect(Rect::from_center_size(tam, Vec2::splat(8.0)), 0.0, Color32::WHITE, Stroke::new(1.5, kieu::nhan()), StrokeKind::Inside);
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
        // Thanh xoay / lật neo vào ảnh đang chọn
        if let Some((phan, b)) = [(Phan::Anh, hien.anh), (Phan::Anh2, hien.anh2)].into_iter().find_map(|(p, o)| Some((p, o?)).filter(|(p, _)| self.chon == Some(*p))) {
            doi |= self.thanh_huong_anh(ui, cfg, phan == Phan::Anh2, hop(d, b));
        }
        // Thanh kiểu chữ neo vào ô thông tin đang chọn
        if let (Some(Phan::Chu), Some(b)) = (self.chon, hien.chu) {
            doi |= self.thanh_kieu_chu(ui, cfg, hop(d, b));
        }
        doi
    }

    /// Thoát chế độ đổi kiểu chữ từng đoạn.
    pub(super) fn thoi_sua_chu(&mut self) {
        self.sua_chu = false;
        self.doan_chon.clear();
        self.keo_chon = None;
    }

    /// Thanh A · B · I (thường, đậm, nghiêng) neo ngay phía trên ô thông tin `rr`. Thanh nằm ở một lớp nổi riêng nên
    /// không bị vùng xem dấu cắt mất khi ô nằm sát mép trên. Đang đổi kiểu và có đoạn được chọn: tác động lên các đoạn
    /// đó; không thì lên cả cụm thông tin. Trả `true` khi đổi.
    fn thanh_kieu_chu(&mut self, ui: &mut egui::Ui, cfg: &mut CauHinhKySo, rr: Rect) -> bool {
        let canh = chu_de::khung(28.0);
        let rieng = self.sua_chu && !self.doan_chon.is_empty();
        let kieu_dang: Vec<KieuChu> = if rieng {
            self.doan_chon.iter().map(|(d, p)| cfg.kieu_cua(*d, *p)).collect()
        } else {
            (0..cfg.kieu_doan.0.len()).flat_map(|d| [cfg.kieu_cua(d, 0), cfg.kieu_cua(d, 1)]).collect()
        };
        let (deu_dam, deu_nghieng) = (kieu_dang.iter().all(|k| k.dam), kieu_dang.iter().all(|k| k.nghieng));
        let deu_thuong = kieu_dang.iter().all(|k| !k.dam && !k.nghieng);
        let deu_hoa = kieu_dang.iter().all(|k| k.hoa);
        let mut moi: Option<Box<dyn Fn(KieuChu) -> KieuChu>> = None;
        let pham_vi = if rieng { format!("{} đoạn đang chọn", self.doan_chon.len()) } else { "cả cụm thông tin".to_owned() };
        // Ô thông tin bị cuộn khuất khỏi vùng xem thì không hiện thanh
        let trong_vung = ui.clip_rect().expand(2.0);
        if !trong_vung.intersects(rr) {
            return false;
        }
        let goc = egui::pos2(rr.left().max(trong_vung.left()), (rr.top() - canh - 6.0).max(ui.ctx().content_rect().top() + 2.0));
        egui::Area::new(egui::Id::NULL.with("ks_tk_thanh_kieu_chu")).order(egui::Order::Tooltip).fixed_pos(goc).constrain(false).show(ui.ctx(), |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 1.0;
                let nut = [("A", deu_thuong, "Thường"), ("B", deu_dam, "Đậm"), ("I", deu_nghieng, "Nghiêng"), ("AA", deu_hoa, "IN HOA")];
                for (i, (ky, bat, goi_y)) in nut.into_iter().enumerate() {
                    let (o, ph) = ui.allocate_exact_size(Vec2::splat(canh), Sense::click());
                    ph.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, bat, goi_y));
                    let (nen, mau) = if bat { (kieu::nhan(), Color32::WHITE) } else if ph.hovered() { (kieu::nen_chon(), kieu::XANH_CHU) } else { (Color32::WHITE, kieu::chu()) };
                    ui.painter().rect_filled(o.translate(egui::vec2(0.0, 1.5)), f32::from(kieu::goc(6, 3)), Color32::from_black_alpha(34));
                    ui.painter().rect(o, f32::from(kieu::goc(6, 3)), nen, Stroke::new(1.0, if bat { kieu::nhan() } else { kieu::vien_o() }), StrokeKind::Inside);
                    let mut job = egui::text::LayoutJob::simple_singleline(ky.to_owned(), font(14.5, i == 1), mau);
                    if let Some(doan) = job.sections.first_mut() {
                        doan.format.italics = i == 2;
                    }
                    let g = ui.painter().layout_job(job);
                    ui.painter().galley(o.center() - g.size() / 2.0, g, mau);
                    if ph.on_hover_text(format!("{goi_y} · áp cho {pham_vi}")).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        moi = Some(match i {
                            // Thường: bỏ đậm / nghiêng, giữ in hoa (nút AA bật tắt riêng)
                            0 => Box::new(|k| KieuChu { dam: false, nghieng: false, ..k }),
                            1 => Box::new(move |k| KieuChu { dam: !deu_dam, ..k }),
                            2 => Box::new(move |k| KieuChu { nghieng: !deu_nghieng, ..k }),
                            _ => Box::new(move |k| KieuChu { hoa: !deu_hoa, ..k }),
                        });
                    }
                }
            });
        });
        let Some(doi_kieu) = moi else { return false };
        if rieng {
            for (d, p) in self.doan_chon.clone() {
                let k = doi_kieu(cfg.kieu_cua(d, p));
                if let Some(o) = cfg.kieu_doan.0.get_mut(d).and_then(|x| x.get_mut(p)) {
                    *o = Some(k);
                }
            }
        } else {
            // Cả cụm: mọi đoạn về cùng một kiểu
            let k = doi_kieu(KieuChu { dam: deu_dam, nghieng: deu_nghieng, hoa: deu_hoa });
            (cfg.chu_dam, cfg.chu_nghieng, cfg.in_hoa) = (k.dam, k.nghieng, k.hoa);
            cfg.kieu_doan = KieuDoan::default();
        }
        true
    }

    /// Thanh ba nút (xoay 90°, lật trên–dưới, lật trái–phải) neo ngay phía trên ảnh đang chọn `rr`, cùng kiểu và
    /// cùng lớp nổi với thanh A · B · I của ô thông tin. Trả `true` khi đổi hướng ảnh.
    fn thanh_huong_anh(&mut self, ui: &mut egui::Ui, cfg: &mut CauHinhKySo, thu_hai: bool, rr: Rect) -> bool {
        const CANH: f32 = 28.0;
        let trong_vung = ui.clip_rect().expand(2.0);
        if !trong_vung.intersects(rr) {
            return false;
        }
        let huong = cfg.huong_anh(thu_hai);
        let mut moi = None;
        let goc = egui::pos2(rr.left().max(trong_vung.left()), (rr.top() - CANH - 6.0).max(ui.ctx().content_rect().top() + 2.0));
        egui::Area::new(egui::Id::NULL.with("ks_tk_thanh_huong_anh")).order(egui::Order::Tooltip).fixed_pos(goc).constrain(false).show(ui.ctx(), |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 1.0;
                for (i, goi_y) in ["Xoay 90° theo chiều kim đồng hồ", "Lật trên – dưới", "Lật trái – phải"].into_iter().enumerate() {
                    let (o, ph) = ui.allocate_exact_size(Vec2::splat(CANH), Sense::click());
                    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, goi_y));
                    let (nen, mau) = if ph.hovered() { (kieu::nen_chon(), kieu::XANH_CHU) } else { (Color32::WHITE, kieu::chu()) };
                    let p = ui.painter();
                    p.rect_filled(o.translate(egui::vec2(0.0, 1.5)), f32::from(kieu::goc(6, 3)), Color32::from_black_alpha(34));
                    p.rect(o, f32::from(kieu::goc(6, 3)), nen, Stroke::new(1.0, kieu::vien_o()), StrokeKind::Inside);
                    let c = o.center();
                    if i == 0 {
                        icon_svg::ve_net(ui, Rect::from_center_size(c, Vec2::splat(16.0)), "xoay_phai", Some(mau), 1.6);
                    } else {
                        // Mũi tên hai đầu: dọc (↕) cho lật trên–dưới, ngang (↔) cho lật trái–phải
                        let quay = |v: Vec2| if i == 1 { egui::vec2(v.y, v.x) } else { v };
                        let net = Stroke::new(1.6, mau);
                        p.line_segment([c + quay(egui::vec2(-7.0, 0.0)), c + quay(egui::vec2(7.0, 0.0))], net);
                        for dau in [-1.0_f32, 1.0] {
                            let mui = c + quay(egui::vec2(dau * 7.0, 0.0));
                            p.line_segment([mui, c + quay(egui::vec2(dau * 3.5, -3.5))], net);
                            p.line_segment([mui, c + quay(egui::vec2(dau * 3.5, 3.5))], net);
                        }
                    }
                    if ph.on_hover_text(goi_y).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        moi = Some(match i {
                            0 => huong.xoay_phai(),
                            1 => huong.lat_doc(),
                            _ => huong.lat_ngang(),
                        });
                    }
                }
            });
        });
        match moi {
            Some(h) => {
                cfg.dat_huong_anh(thu_hai, h);
                true
            }
            None => false,
        }
    }

    /// Phần "Ảnh trong dấu": tối đa hai ảnh, mỗi dòng có ảnh nhỏ, tên file, "Đổi…" và nút bỏ. Bấm dòng để chọn phần
    /// đó trên bàn thiết kế (cần khi phần bị chữ phủ kín). Trả `true` khi có thay đổi.
    pub(super) fn the_anh(&mut self, ui: &mut egui::Ui, cfg: &mut CauHinhKySo, co_mm: (f64, f64)) -> bool {
        let mut doi = false;
        let so = [&cfg.anh, &cfg.anh2].iter().filter(|a| !a.trim().is_empty()).count();
        let chon_file = || rfd::FileDialog::new().set_title("Chọn ảnh chữ ký / dấu").add_filter("Ảnh", &["png", "jpg", "jpeg"]).pick_file().map(|p| p.display().to_string());
        let o_hien = cfg.o_dau();
        muc(ui, "Ảnh trong dấu", Some(format!("{so}/2")), |ui| {
            {
                for phan in [Phan::Anh, Phan::Anh2] {
                    let duong = if phan == Phan::Anh { cfg.anh.clone() } else { cfg.anh2.clone() };
                    if duong.trim().is_empty() {
                        continue;
                    }
                    let ten = std::path::Path::new(duong.trim()).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    let (r, ph) = ui.allocate_exact_size(egui::vec2(ui.available_width(), chu_de::khung(36.0)), Sense::click());
                    let chon = self.chon == Some(phan);
                    if chon || ph.hovered() {
                        ui.painter().rect_filled(r, f32::from(kieu::goc(6, 3)), if chon { kieu::nen_chon() } else { Color32::from_rgb(0xF1, 0xF5, 0xFB) });
                    }
                    let o_nho = Rect::from_min_size(r.min + egui::vec2(6.0, 4.0), Vec2::splat(28.0));
                    match self.anh_xem(ui.ctx(), &duong, cfg.huong_anh(phan == Phan::Anh2)) {
                        Some(t) => {
                            let co = t.size_vec2();
                            let k = (o_nho.width() / co.x).min(o_nho.height() / co.y);
                            ui.painter().image(t.id(), Rect::from_center_size(o_nho.center(), co * k), Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
                        }
                        None => icon_svg::ve_net(ui, o_nho.shrink(6.0), "anh", Some(kieu::CHU_MO), 1.4),
                    }
                    // Cỡ in của ô ảnh trên trang (mm), đứng trước "Đổi…"
                    let co_o = (if phan == Phan::Anh { o_hien.anh } else { o_hien.anh2 }).map(|b| format!("{:.0}×{:.0} mm", b.w * co_mm.0, b.h * co_mm.1)).unwrap_or_default();
                    let g_co = ui.painter().layout_no_wrap(co_o, font(13.0, false), kieu::CHU_PHU);
                    let rong_co = g_co.size().x;
                    ui.painter().galley(egui::pos2(r.right() - 86.0 - rong_co, r.center().y - g_co.size().y / 2.0), g_co, kieu::CHU_PHU);
                    let g = crate::app::trang_chu::cat(ui.painter(), &ten, font(13.5, false), kieu::chu(), (r.width() - 44.0 - 96.0 - rong_co).max(20.0), true);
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
                if so < 2 && kieu::link(ui, "+ Thêm ảnh…", kieu::XANH_CHU).on_hover_text("Ảnh PNG / JPG, nền trong suốt càng tốt").clicked() {
                    if let Some(p) = chon_file() {
                        doi |= them_anh(cfg, &p);
                    }
                }
            }
        });
        doi
    }
}

/// Phần "Thông tin hiển thị": các dòng hiện trong dấu, lý do ký (luôn hiện, chỉ nhập được khi đã tick "Lý do"), phông,
/// và cỡ chữ (kiểu đậm / nghiêng đổi bằng thanh neo vào ô thông tin trong khung dấu). `loi_font`: phông đang chọn không có trên máy. Trả `true` khi có thay đổi.
pub(super) fn the_thong_tin(ui: &mut egui::Ui, cfg: &mut CauHinhKySo, loi_font: Option<&str>) -> bool {
    let mut doi = false;
    muc(ui, "Thông tin hiển thị", None, |ui| {
        // Các trường xếp trái sang phải, trên xuống dưới theo thứ tự in. Di chuột vào một trường thì hiện tay nắm ⋮ ở
        // đầu: kéo tay nắm thả lên trường khác để đổi vị trí.
        let truoc = cfg.dong;
        let mut keo: Option<(usize, bool)> = None;
        let mut o_truong: Vec<egui::Rect> = Vec::with_capacity(SO_DONG_THONG_TIN);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(14.0, 6.0);
            for vi_tri in 0..SO_DONG_THONG_TIN {
                let i = cfg.dong.thu_tu[vi_tri] as usize;
                let ten = TRUONG[i].1;
                let rong_chu = ui.painter().layout_no_wrap(ten.to_owned(), font(13.5, false), kieu::CHU).size().x;
                let co = egui::vec2(TAY_NAM + 14.0 + 6.0 + rong_chu, chu_de::khung(20.0));
                let o = ui.allocate_ui_with_layout(co, egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    let (tay, ph) = ui.allocate_exact_size(egui::vec2(TAY_NAM, co.y), Sense::drag());
                    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Kéo để đổi vị trí {ten}")));
                    doi |= kieu::tick_chu(ui, cfg.dong.bat_mut(i), ten).changed();
                    (tay, ph)
                });
                let (tay, ph) = o.inner;
                if ph.dragged() {
                    keo = Some((vi_tri, false));
                } else if ph.drag_stopped() {
                    keo = Some((vi_tri, true));
                }
                let hien = ph.dragged() || ui.rect_contains_pointer(o.response.rect);
                if hien {
                    let mau = if ph.hovered() || ph.dragged() { kieu::XANH_CHU } else { kieu::CHU_PHU };
                    for k in -1..=1 {
                        ui.painter().circle_filled(egui::pos2(tay.center().x - 1.0, tay.center().y + k as f32 * 4.0), 1.3, mau);
                    }
                    ph.on_hover_cursor(egui::CursorIcon::Grab);
                }
                o_truong.push(o.response.rect);
            }
        });
        if let Some((tu, tha)) = keo {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
            // Trường đang trỏ tới (gần con trỏ nhất); vạch xanh đánh dấu chỗ sẽ thả
            let den = ui.ctx().pointer_latest_pos().and_then(|p| {
                o_truong.iter().enumerate().min_by(|(_, a), (_, b)| a.distance_sq_to_pos(p).total_cmp(&b.distance_sq_to_pos(p))).map(|(j, _)| j)
            });
            if let Some(den) = den.filter(|d| *d != tu) {
                if tha {
                    cfg.dong.di_chuyen(tu, den);
                    doi = true;
                } else {
                    let r = o_truong[den];
                    let x = if den > tu { r.right() + 7.0 } else { r.left() - 7.0 };
                    ui.painter().line_segment([egui::pos2(x, r.top()), egui::pos2(x, r.bottom())], Stroke::new(2.0, kieu::XANH_CHU));
                }
            }
        }
        // Dấu phải còn ít nhất một dòng
        if cfg.dong.so_bat() == 0 {
            cfg.dong = truoc;
        }
        ui.add_space(6.0);
        let co_ly_do = cfg.dong.ly_do;
        ui.add_enabled_ui(co_ly_do, |ui| {
            let r = ui.add(kieu::o_nhap(&mut cfg.ly_do).char_limit(LY_DO_TOI_DA).hint_text("Lý do ký").desired_width(ui.available_width()));
            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, co_ly_do, "Lý do"));
            if r.lost_focus() {
                cfg.lam_sach();
            }
            doi |= r.changed() || r.lost_focus();
            r.on_disabled_hover_text("Tick ô Lý do để nhập");
        });
        let dong = |ui: &mut egui::Ui, nhan: &str, noi_dung: &mut dyn FnMut(&mut egui::Ui)| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let (r, _) = ui.allocate_exact_size(egui::vec2(chu_de::khung(70.0), chu_de::khung(26.0)), Sense::hover());
                ui.painter().text(egui::pos2(r.left(), r.center().y), egui::Align2::LEFT_CENTER, nhan, font(13.5, false), kieu::CHU_PHU);
                noi_dung(ui);
            });
        };
        doi |= kieu::tick_chu(ui, &mut cfg.an_tieu_de, "Ẩn tiêu đề")
            .on_hover_text("Chỉ in thông tin, bỏ chữ \"Người ký:\", \"Thời gian ký:\"…")
            .changed();
        // Hàng Ngày ký và hàng Phông chữ chia cùng hai cột: cột phải cỡ ô cỡ chữ cũ (ô số + "pt"), cột trái phần còn
        // lại; mỗi ô cố định độ rộng (chữ dài thì cắt "…") để mép phải thẳng với các hàng trên.
        const GIUA: f32 = 8.0;
        let rong_pt = ui.painter().layout_no_wrap("pt".to_owned(), font(13.0, false), kieu::CHU_PHU).size().x;
        let cot_phai = 64.0 + GIUA + rong_pt;
        let cot = |ui: &egui::Ui| ((ui.available_width() - cot_phai - GIUA).max(80.0), cot_phai);
        let o_chon = |ui: &mut egui::Ui, rong: f32, them: &mut dyn FnMut(&mut egui::Ui)| {
            ui.allocate_ui_with_layout(egui::vec2(rong, chu_de::khung(26.0)), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.set_width(rong);
                them(ui);
            });
        };
        let co_ngay = cfg.dong.ngay;
        dong(ui, "Thời gian", &mut |ui| {
            let (trai, phai) = cot(ui);
            ui.add_enabled_ui(co_ngay, |ui| {
                let mut dd = cfg.dinh_dang_ngay;
                o_chon(ui, trai, &mut |ui| {
                    egui::ComboBox::from_id_salt("ks_tk_dinh_dang_ngay").width(trai).truncate().selected_text(dd.ten()).show_ui(ui, |ui| {
                        for d in DinhDangNgay::TAT_CA {
                            ui.selectable_value(&mut dd, d, d.ten());
                        }
                    })
                    .response
                    .on_hover_text(dd.ten());
                });
                let mut mg = cfg.mui_gio;
                ui.add_enabled_ui(dd.co_gio(), |ui| {
                    o_chon(ui, phai, &mut |ui| {
                        egui::ComboBox::from_id_salt("ks_tk_mui_gio").width(phai).truncate().selected_text(mg.ten()).show_ui(ui, |ui| {
                            for m in MuiGio::TAT_CA {
                                ui.selectable_value(&mut mg, m, m.ten());
                            }
                        });
                    });
                })
                .response
                .on_disabled_hover_text("Định dạng chỉ có ngày nên không ghi múi giờ");
                if (dd, mg) != (cfg.dinh_dang_ngay, cfg.mui_gio) {
                    (cfg.dinh_dang_ngay, cfg.mui_gio) = (dd, mg);
                    doi = true;
                }
            })
            .response
            .on_disabled_hover_text("Tick ô Thời gian ký để chọn định dạng");
        });
        dong(ui, "Phông chữ", &mut |ui| {
            let (trai, phai) = cot(ui);
            let mut f = cfg.font.clone();
            o_chon(ui, trai, &mut |ui| {
                egui::ComboBox::from_id_salt("ks_tk_font").width(trai).truncate().selected_text(f.clone()).show_ui(ui, |ui| {
                    for ten in ap::FONT_FAMILIES {
                        ui.selectable_value(&mut f, ten.to_owned(), ten);
                    }
                });
            });
            if f != cfg.font {
                cfg.font = f;
                doi = true;
            }
            // Ô cỡ chữ (pt) rộng bằng ô múi giờ ngay trên
            o_chon(ui, phai, &mut |ui| {
                doi |= kieu::o_so_don_vi(ui, "co_chu", &mut cfg.co_chu, ap::MIN_FONT_SIZE_PT..=ap::MAX_FONT_SIZE_PT, 1.0, 1, phai, "Cỡ chữ (pt)", "pt");
            });
        });
        ui.add(egui::Label::new(RichText::new("Chữ dài hơn ô thông tin sẽ tự xuống dòng. Đậm / nghiêng: chọn ô thông tin trong khung dấu rồi dùng thanh A · B · I.").font(font(12.0, false)).color(kieu::CHU_PHU)).wrap());
        if loi_font.is_some() {
            ui.add(egui::Label::new(RichText::new(format!("Không tìm thấy font {} trên máy", cfg.font)).font(font(13.5, false)).color(kieu::DO)).wrap());
        }
    });
    doi
}

/// Kẻ ngang mờ giữa các mục trong khung "Mẫu".
pub(super) fn ke_muc(ui: &mut egui::Ui) {
    ke_ngang(ui, kieu::VIEN_NHAT);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chuc_nang::ky_so::core::pdf::khoi_chu_ky::ImageLayout;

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
        c.bo_cuc = ImageLayout::Top;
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
