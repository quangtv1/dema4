//! Vẽ nhóm nút Xóa ghim của hàng đầu hộp Xem lớn và lớp tương tác trên ảnh lớn (kéo vẽ, vùng bảo vệ, con trỏ bút,
//! lớp phủ tạm). Không đổi dữ liệu: mọi thay đổi gửi ra `Vec<LenhXg>`, `hop_phong_to` áp sau khi vẽ xong.

use eframe::egui::{self, Align2, Color32, CursorIcon, FontId, Pos2, Rect, RichText, Sense, Shape, Stroke, StrokeKind};

use super::xoa_ghim::{
    ban_kinh_man, cat_net_trong_trang, chu_nhat_tu_diem, hinh_tu_keo, man_sang_trang, man_sang_trang_tu_do, trang_sang_man, CongCu, HinhPhu, Keo, PhamVi, Pop, XoaGhimHop,
    VUNG_TOI_THIEU,
};
use crate::chuc_nang::xoa_ghim::gui::thiet_ke::{VUNG_BAO_VE_NEN, VUNG_BAO_VE_VIEN};
use crate::chuc_nang::tach_van_ban::core::xoa_ghim_trang::{HinhXoa, VungBaoVe};
use crate::chuc_nang::tach_van_ban::gui::bang_trang::BangTrang;
use crate::chuc_nang::xoa_ghim::core::net_but::{DauBut, BE_DAY_MAX, BE_DAY_MIN, TOI_DA_DIEM};
use crate::giao_dien::bieu_tuong::{self, BieuTuong};
use crate::giao_dien::chu_de::{self, CHU_PHU, XANH_COBALT};
use crate::giao_dien::icon_svg;

/// Việc người dùng vừa làm trong nhóm / trên ảnh — `hop_phong_to` áp sau khi vẽ xong.
#[derive(Debug, Clone, PartialEq)]
pub enum LenhXg {
    /// Thả chuột xong 1 hình xoá (đã đủ lớn).
    Xoa(HinhXoa),
    /// Vẽ xong 1 vùng bảo vệ (x, y, rộng, cao; tỉ lệ trang).
    BaoVe(f32, f32, f32, f32),
    /// Xoá các vùng bảo vệ đang chọn.
    XoaBaoVeChon,
    /// Xác nhận "Bỏ mọi lần xoá ghim của trang này".
    /// Xoá hết vùng vẽ (lần xoá ghim + vùng bảo vệ) của hồ sơ đang xem.
    XoaVeHoSo,
}

/// Màu giấy tạm phủ lên chỗ vừa xoá (chỉ là lớp UI đến khi ảnh thật về).
pub const MAU_GIAY: Color32 = Color32::from_rgb(0xF8, 0xF4, 0xEA);
const XANH_KEO: Color32 = Color32::from_rgb(0x25, 0x63, 0xEB);
const XANH_LA: Color32 = Color32::from_rgb(0x16, 0xA3, 0x4A);
const NEN_SANG: Color32 = Color32::from_rgb(0xDB, 0xEA, 0xFE);
/// Màn hẹp: gom AI / Nền trắng / Xoá vẽ vào "⋯".
pub const MAN_HEP: f32 = 1200.0;

pub struct DauVaoNhom {
    pub so_chon: usize,
    /// Hồ sơ đang xem có lần xoá ghim hoặc vùng bảo vệ (nút cục tẩy bật).
    pub co_ve_ho_so: bool,
    pub hep: bool,
    pub co_mo_hinh: bool,
}

/// Nút icon SVG 26 × 20 của nhóm: `sang` = đang bật (nền xanh nhạt), `bat` = bấm được.
fn nut_icon(ui: &mut egui::Ui, khoa: &str, ten: &str, sang: bool, bat: bool, tip: &str) -> egui::Response {
    let (r, ph) = ui.allocate_exact_size(egui::vec2(chu_de::khung(26.0), chu_de::khung(20.0)), if bat { Sense::click() } else { Sense::hover() });
    ph.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, bat, sang, ten));
    let bo = if crate::giao_dien::bang_kieu::bang(ui.ctx()).la_red_hat { r.height() / 2.0 } else { 3.0 };
    if sang {
        ui.painter().rect(r, bo, NEN_SANG, Stroke::new(1.0, XANH_COBALT), StrokeKind::Inside);
    } else if bat && ph.hovered() {
        ui.painter().rect_filled(r, bo, super::super::thanh_cong_cu::NEN_NHOM_HOVER);
    }
    if bat && ph.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let mau = if sang { XANH_COBALT } else { Color32::from_gray(0x2B) }.gamma_multiply(if bat { 1.0 } else { 0.4 });
    icon_svg::anh(ui.ctx(), khoa, Some(mau), egui::vec2(16.0, 16.0)).paint_at(ui, Rect::from_center_size(r.center(), egui::vec2(16.0, 16.0)));
    ph.on_hover_text(tip)
}

/// Nút "⋯" (phông app không có glyph này nên vẽ 3 chấm).
fn nut_ba_cham(ui: &mut egui::Ui, sang: bool) -> egui::Response {
    let (r, ph) = ui.allocate_exact_size(egui::vec2(chu_de::khung(26.0), chu_de::khung(22.0)), Sense::click());
    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Thêm"));
    if sang || ph.hovered() {
        ui.painter().rect_filled(r, 3.0, if sang { NEN_SANG } else { super::super::thanh_cong_cu::NEN_NHOM_HOVER });
    }
    for dx in [-5.0, 0.0, 5.0] {
        ui.painter().circle_filled(r.center() + egui::vec2(dx, 0.0), 1.6, Color32::from_gray(0x2B));
    }
    ph
}

/// Mẫu đầu bút trong ô `o`: đĩa (tròn) hoặc chấm các sợi lông (chổi).
fn ve_mau_dau(p: &egui::Painter, o: Rect, dau: DauBut, mau: Color32) {
    let r = o.height() * 0.42;
    let c = o.center();
    let soi = dau.soi(7);
    if soi.is_empty() {
        p.circle_filled(c, r, mau);
        return;
    }
    for s in &soi {
        p.circle_filled(c + egui::vec2(s.ox * r, s.oy * r), (s.r * r).max(0.5), mau);
    }
}

/// Menu nổi gắn dưới nút `neo`; trả khung menu (để biết bấm ra ngoài).
fn popover(ctx: &egui::Context, id: &'static str, neo: Rect, noi_dung: impl FnOnce(&mut egui::Ui)) -> Rect {
    let ar = egui::Area::new(egui::Id::unique(id)).order(egui::Order::Tooltip).pivot(Align2::LEFT_TOP).fixed_pos(neo.left_bottom() + egui::vec2(0.0, 4.0)).show(ctx, |ui| {
        egui::Frame::popup(ui.style()).show(ui, |ui| {
            // Cùng bề rộng với menu Hiển thị của hộp (190)
            ui.set_width(190.0);
            noi_dung(ui);
        });
    });
    ar.response.rect
}

/// Vẽ nhóm nút Xóa ghim (1 hàng): − + bút · "40 px ▾" · phạm vi ▾ · AI · Nền trắng · Xoá vẽ. Màn hẹp: 3 nút cuối vào "⋯".
pub fn ve_nhom(ui: &mut egui::Ui, ctx: &egui::Context, xg: &mut XoaGhimHop, dv: &DauVaoNhom, lenh: &mut Vec<LenhXg>) {
    // Rect của nút mở menu nổi để đặt menu và để bấm ra ngoài thì đóng
    let (mut neo_them, mut neo_xoa_ve) = (Rect::NOTHING, Rect::NOTHING);
    ui.add_space(8.0);
    super::super::nhom_nut(ui, |ui| {
        if nut_icon(ui, "tru", "Vùng xoá", xg.cong_cu == CongCu::Xoa, true, "Vẽ vùng xoá — kéo trên trang, thả chuột là xoá luôn (Ctrl+Z hoàn tác) · Esc để thôi").clicked() {
            xg.chon_cong_cu(CongCu::Xoa);
        }
        super::super::ngan_nho(ui);
        if nut_icon(ui, "cong", "Vùng bảo vệ", xg.cong_cu == CongCu::BaoVe, true, "Vẽ vùng bảo vệ — không xoá vào; kéo trên trang · Esc để thôi").clicked() {
            xg.chon_cong_cu(CongCu::BaoVe);
        }
        super::super::ngan_nho(ui);
        if nut_icon(ui, "but_long", "Bút lông", xg.cong_cu == CongCu::But, true, "Bút lông xoá — tô trên trang, thả chuột là xoá luôn (Ctrl+Z hoàn tác) · P bật / tắt · [ ] đổi độ to · Esc để thôi").clicked() {
            xg.chon_cong_cu(CongCu::But);
        }
    });
    // Độ to + đầu bút
    let r = ui.add(bieu_tuong::nut_phang((RichText::new(format!("{}px", xg.be_day)), bieu_tuong::atom(BieuTuong::ChevronXuong, 12.0)), xg.pop == Some(Pop::But))).on_hover_text("Độ to và đầu bút (4–400 px @120 dpi) · [ ] đổi nhanh, Shift bước lớn");
    let neo_but = r.rect;
    if r.clicked() {
        xg.pop = if xg.pop == Some(Pop::But) { None } else { Some(Pop::But) };
    }
    // Phạm vi
    ui.add_space(2.0);
    let (rp, php) = ui.allocate_exact_size(egui::vec2(chu_de::khung(if dv.so_chon > 1 && xg.pham == PhamVi::TrangChon { 58.0 } else { 44.0 }), chu_de::khung(22.0)), Sense::click());
    let neo_pham = rp;
    php.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, xg.pham.ten()));
    if php.hovered() || xg.pop == Some(Pop::Pham) {
        ui.painter().rect_filled(rp, 3.0, super::super::thanh_cong_cu::NEN_NHOM_HOVER);
    }
    icon_svg::anh(ctx, xg.pham.icon(), Some(Color32::from_gray(0x2B)), egui::vec2(16.0, 16.0)).paint_at(ui, Rect::from_center_size(egui::pos2(rp.left() + 14.0, rp.center().y), egui::vec2(16.0, 16.0)));
    let mut x_cuoi = rp.left() + 26.0;
    if xg.pham == PhamVi::TrangChon && dv.so_chon > 1 {
        let g = ui.painter().text(egui::pos2(x_cuoi, rp.center().y), Align2::LEFT_CENTER, dv.so_chon.to_string(), FontId::proportional(chu_de::co(11.0)), XANH_COBALT);
        x_cuoi = g.right() + 3.0;
    }
    bieu_tuong::ve(ui.painter(), Rect::from_center_size(egui::pos2(x_cuoi + 5.0, rp.center().y), egui::vec2(10.0, 10.0)), BieuTuong::ChevronXuong, Color32::from_gray(0x55));
    if php.on_hover_text(format!("Áp cho: {} — {}", xg.pham.ten(), xg.pham.tip(dv.so_chon).trim_start_matches("Áp cho: "))).clicked() {
        xg.pop = if xg.pop == Some(Pop::Pham) { None } else { Some(Pop::Pham) };
    }
    ui.add_space(2.0);
    // AI · Nền trắng · Xoá vẽ (hoặc ⋯)
    if dv.hep {
        let r = nut_ba_cham(ui, xg.pop == Some(Pop::Them)).on_hover_text("AI layout · Nền trắng · Xoá vẽ");
        neo_them = r.rect;
        if r.clicked() {
            xg.pop = if xg.pop == Some(Pop::Them) { None } else { Some(Pop::Them) };
        }
    } else {
        super::super::nhom_nut(ui, |ui| {
            ve_ai_nen_xoa(ui, xg, dv, lenh, &mut neo_xoa_ve);
        });
    }
    // Menu nổi
    let mut rect_menu = Rect::NOTHING;
    match xg.pop {
        Some(Pop::But) => {
            rect_menu = popover(ctx, "xg_pop_but", neo_but, |ui| {
                ui.label(RichText::new("Độ to bút (px @120 dpi)").color(CHU_PHU).size(chu_de::co(11.5)));
                let mut co = xg.be_day;
                ui.spacing_mut().slider_width = 112.0;
                if ui.add(egui::Slider::new(&mut co, BE_DAY_MIN..=BE_DAY_MAX).logarithmic(true).suffix(" px")).changed() {
                    xg.dat_co(i64::from(co));
                    xg.xem_co = Some(std::time::Instant::now());
                }
                ui.add_space(4.0);
                ui.label(RichText::new("Đầu bút").color(CHU_PHU).size(chu_de::co(11.5)));
                for d in DauBut::TAT_CA {
                    let (r, ph) = ui.allocate_exact_size(egui::vec2(ui.available_width(), chu_de::khung(26.0)), Sense::click());
                    if ph.hovered() || xg.dau == d {
                        ui.painter().rect_filled(r, 3.0, if xg.dau == d { NEN_SANG } else { super::super::thanh_cong_cu::NEN_NHOM_HOVER });
                    }
                    ve_mau_dau(ui.painter(), Rect::from_min_size(r.min + egui::vec2(8.0, 3.0), egui::vec2(34.0, r.height() - 6.0)), d, Color32::from_gray(0x2B));
                    ui.painter().text(egui::pos2(r.left() + 52.0, r.center().y), Align2::LEFT_CENTER, d.ten(), FontId::proportional(chu_de::co(13.0)), Color32::from_gray(0x22));
                    if xg.dau == d {
                        bieu_tuong::ve(ui.painter(), Rect::from_center_size(egui::pos2(r.right() - 12.0, r.center().y), egui::vec2(12.0, 12.0)), BieuTuong::Dau, XANH_COBALT);
                    }
                    if ph.clicked() {
                        xg.dau = d;
                        xg.xem_co = Some(std::time::Instant::now());
                    }
                }
            });
        }
        Some(Pop::Pham) => {
            rect_menu = popover(ctx, "xg_pop_pham", neo_pham, |ui| {
                for p in PhamVi::TAT_CA {
                    let (r, ph) = ui.allocate_exact_size(egui::vec2(ui.available_width(), chu_de::khung(28.0)), Sense::click());
                    if ph.hovered() {
                        ui.painter().rect_filled(r, 3.0, super::super::thanh_cong_cu::NEN_NHOM_HOVER);
                    }
                    icon_svg::anh(ctx, p.icon(), Some(Color32::from_gray(0x2B)), egui::vec2(16.0, 16.0)).paint_at(ui, Rect::from_center_size(egui::pos2(r.left() + 16.0, r.center().y), egui::vec2(16.0, 16.0)));
                    ui.painter().text(egui::pos2(r.left() + 32.0, r.center().y), Align2::LEFT_CENTER, p.ten(), FontId::proportional(chu_de::co(13.0)), Color32::from_gray(0x22));
                    if xg.pham == p {
                        bieu_tuong::ve(ui.painter(), Rect::from_center_size(egui::pos2(r.right() - 12.0, r.center().y), egui::vec2(12.0, 12.0)), BieuTuong::Dau, XANH_COBALT);
                    }
                    if ph.on_hover_text(p.tip(dv.so_chon)).clicked() {
                        xg.pham = p;
                        xg.pop = None;
                    }
                }
            });
        }
        Some(Pop::Them) => {
            rect_menu = popover(ctx, "xg_pop_them", neo_them, |ui| {
                ui.horizontal(|ui| {
                    ve_ai_nen_xoa(ui, xg, dv, lenh, &mut neo_xoa_ve);
                });
            });
        }
        None => {}
    }
    // Bấm ra ngoài menu và ngoài nút mở nó thì đóng
    if let Some(pop) = xg.pop {
        let neo = match pop {
            Pop::But => neo_but,
            Pop::Pham => neo_pham,
            Pop::Them => neo_them,
        };
        let (bam, vt) = ctx.input(|i| (i.pointer.any_pressed(), i.pointer.interact_pos()));
        if bam && vt.is_some_and(|p| !rect_menu.contains(p) && !neo.contains(p)) {
            xg.pop = None;
        }
    }
    // Hỏi lại trước khi bỏ mọi lần xoá của trang
    if xg.hoi_xoa_ve {
        let ne = if neo_xoa_ve.is_positive() { neo_xoa_ve } else { neo_them };
        egui::Area::new(egui::Id::unique("xg_hoi_xoa_ve")).order(egui::Order::Tooltip).pivot(Align2::LEFT_TOP).fixed_pos(ne.left_bottom() + egui::vec2(0.0, 4.0)).show(ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.label("Xoá hết vùng vẽ của hồ sơ đang mở?");
                ui.label(RichText::new("Mọi vùng xoá, nét bút và vùng bảo vệ của hồ sơ này.").color(CHU_PHU).size(chu_de::co(11.5)));
                ui.label(RichText::new("Ctrl+Z hoàn tác được.").color(CHU_PHU).size(chu_de::co(11.5)));
                ui.horizontal(|ui| {
                    if ui.button("Bỏ").clicked() {
                        lenh.push(LenhXg::XoaVeHoSo);
                        xg.hoi_xoa_ve = false;
                    }
                    if ui.button("Huỷ").clicked() {
                        xg.hoi_xoa_ve = false;
                    }
                });
            });
        });
    }
}

/// 3 nút AI layout · Nền trắng · Xoá vẽ (dùng cả trong nhóm và trong menu "⋯").
fn ve_ai_nen_xoa(ui: &mut egui::Ui, xg: &mut XoaGhimHop, dv: &DauVaoNhom, _lenh: &mut Vec<LenhXg>, neo_xoa_ve: &mut Rect) {
    let tip_ai = if dv.co_mo_hinh { "Nhận diện layout (AI) — bảo vệ khối chữ, bảng: chụp vào lần xoá lúc thả chuột" } else { "Nhận diện layout (AI) — chưa có mô hình: tải ở màn Xóa ghim (37,5 MB)" };
    if nut_icon(ui, "ai", "AI layout", xg.ai && dv.co_mo_hinh, dv.co_mo_hinh, tip_ai).clicked() {
        xg.ai = !xg.ai;
    }
    super::super::ngan_nho(ui);
    if nut_icon(ui, "cfg_nen_trang", "Nền trắng", xg.nen_trang, true, "Nền trắng: tô vết bằng màu trắng thay màu nền đo được (áp cho lần xoá mới)").clicked() {
        xg.nen_trang = !xg.nen_trang;
    }
    super::super::ngan_nho(ui);
    let r = nut_icon(ui, "tay_xoa", "Xoá vẽ", false, dv.co_ve_ho_so, "Xoá hết vùng vẽ của hồ sơ đang mở: vùng xoá, nét bút, vùng bảo vệ (có hỏi lại, Ctrl+Z hoàn tác). Xoá vùng bảo vệ đang chọn: phím Delete");
    *neo_xoa_ve = r.rect;
    if r.clicked() && dv.co_ve_ho_so {
        xg.hoi_xoa_ve = true;
        xg.pop = None;
    }
}

/// Dữ liệu 1 khung của lớp trên ảnh lớn.
pub struct DauVaoLop<'a> {
    pub b: &'a BangTrang,
    pub k: u32,
    pub anh: Rect,
    pub goc: u16,
    /// Khổ trang (điểm PDF, chưa xoay thêm).
    pub rong_pt: f32,
    /// Ảnh đang hiện chưa phản ánh lần xoá mới nhất → vẽ lớp phủ tạm.
    pub cu: bool,
    pub ly_do: Option<String>,
    pub ai_chan: &'a [VungBaoVe],
}

/// Lớp trên ảnh lớn: phủ tạm, vùng bảo vệ, khối AI, hình đang kéo, con trỏ bút, báo "không sửa được".
pub fn ve_lop(ui: &mut egui::Ui, xg: &mut XoaGhimHop, dv: DauVaoLop, lenh: &mut Vec<LenhXg>) {
    let DauVaoLop { b, k, anh, goc, rong_pt, cu, ly_do, ai_chan } = dv;
    let t = &b.trang[k as usize];
    let (h, so) = (t.ho_so as usize, t.so);
    xg.vung_anh = Some((anh, goc));
    let painter = ui.painter_at(anh);
    // Lớp phủ tạm màu giấy ở chỗ vừa xoá, đến khi ảnh thật về
    if cu {
        if let Some(ds) = xg.phu_tam.get(&k) {
            for p in ds {
                let mau = if p.nen_trang { Color32::WHITE } else { MAU_GIAY };
                match &p.hinh {
                    HinhPhu::ChuNhat { x, y, rong, cao } => {
                        painter.rect_filled(Rect::from_two_pos(trang_sang_man((*x, *y), anh, goc), trang_sang_man((x + rong, y + cao), anh, goc)), 0.0, mau);
                    }
                    HinhPhu::Net { diem, be_day } => ve_net_phu(&painter, diem, ban_kinh_man(*be_day, rong_pt, anh, goc), anh, goc, mau),
                }
            }
        }
    } else {
        xg.phu_tam.remove(&k);
    }
    // Khối AI của trang (đã chụp / đang chụp)
    if xg.ai {
        for c in ai_chan {
            let r = Rect::from_two_pos(trang_sang_man((c.x, c.y), anh, goc), trang_sang_man((c.x + c.rong, c.y + c.cao), anh, goc));
            painter.rect_stroke(r, 0.0, Stroke::new(1.0, XANH_KEO.gamma_multiply(0.7)), StrokeKind::Inside);
            painter.text(r.left_top() + egui::vec2(3.0, 2.0), Align2::LEFT_TOP, "AI · khối chữ", FontId::proportional(chu_de::co(10.5)), XANH_KEO);
        }
    }
    // Vùng bảo vệ áp cho trang này (màu tím trong suốt như vùng bảo vệ của Xóa ghim)
    let bv: Vec<(u32, Rect)> = xg.bao_ve_trang(h, so).map(|v| (v.id, Rect::from_two_pos(trang_sang_man((v.x, v.y), anh, goc), trang_sang_man((v.x + v.rong, v.y + v.cao), anh, goc)))).collect();
    for (id, r) in &bv {
        let chon = xg.chon_bv.contains(id);
        let nen = if chon { VUNG_BAO_VE_NEN.gamma_multiply(1.6) } else { VUNG_BAO_VE_NEN };
        painter.rect(*r, 0.0, nen, Stroke::new(if chon { 2.0 } else { 1.2 }, VUNG_BAO_VE_VIEN), StrokeKind::Inside);
    }
    // Tương tác trên cả vùng hiện ảnh (không chỉ trang): nhấn, kéo, con trỏ đều được ở ngoài trang; nét / vùng
    // chỉ hiện và chỉ áp phần nằm trong trang (vùng = giao hình chữ nhật với trang; nét = các đoạn cắt theo mép trang)
    let vung = ui.max_rect().intersect(ui.clip_rect()).union(anh);
    let ph = ui.interact(vung, ui.scope_id().with("xg_lop_anh"), Sense::click_and_drag());
    let ve = matches!(xg.cong_cu, CongCu::Xoa | CongCu::BaoVe | CongCu::But);
    let vi_tri = ph.interact_pointer_pos().or_else(|| ph.hover_pos());
    if ve && (ph.hovered() || xg.keo.is_some()) {
        ui.ctx().set_cursor_icon(if xg.cong_cu == CongCu::But { CursorIcon::None } else { CursorIcon::Crosshair });
    }
    // Vùng chữ nhật: góc bám trong trang (giao với trang); bút: toạ độ tự do, cắt theo mép khi thả
    let diem_keo = |cc: CongCu, p: Pos2| if cc == CongCu::But { man_sang_trang_tu_do(p, anh, goc) } else { man_sang_trang(p, anh, goc) };
    let r_man = ban_kinh_man(xg.be_day, rong_pt, anh, goc);
    let cach_toi_thieu = (r_man * 0.12).max(1.5);
    match xg.cong_cu {
        CongCu::Tat => {
            if ph.clicked() {
                let them = ui.input(|i| i.modifiers.shift);
                // Vùng trên cùng (vẽ sau) được chọn trước
                let trung = vi_tri.and_then(|p| bv.iter().rev().find(|(_, r)| r.contains(p)).map(|(id, _)| *id));
                match (trung, them) {
                    (Some(id), true) => match xg.chon_bv.iter().position(|&x| x == id) {
                        Some(i) => {
                            xg.chon_bv.remove(i);
                        }
                        None => xg.chon_bv.push(id),
                    },
                    (Some(id), false) => xg.chon_bv = vec![id],
                    (None, false) => xg.chon_bv.clear(),
                    (None, true) => {}
                }
            }
        }
        cc => {
            if ph.drag_started_by(egui::PointerButton::Primary) {
                // Điểm đầu là đúng chỗ nhấn chuột, kể cả ngoài trang (egui chỉ báo bắt đầu kéo sau khi chuột đi một đoạn)
                if let Some(p0) = ui.input(|i| i.pointer.press_origin()).or(vi_tri) {
                    let q = diem_keo(cc, p0);
                    xg.keo = Some(Keo { cong_cu: cc, diem: if cc == CongCu::But { vec![q] } else { vec![q, q] } });
                }
            }
            if ph.dragged() {
                if let (Some(p), Some(keo)) = (vi_tri, &mut xg.keo) {
                    let q = diem_keo(cc, p);
                    if cc == CongCu::But {
                        let cuoi = trang_sang_man(*keo.diem.last().unwrap_or(&q), anh, goc);
                        if cuoi.distance(p) >= cach_toi_thieu && keo.diem.len() < TOI_DA_DIEM {
                            keo.diem.push(q);
                        }
                    } else if let Some(l) = keo.diem.last_mut() {
                        *l = q;
                    }
                }
            }
            // Bấm không kéo: bút chấm 1 dấu đầu bút (chỉ khi bấm trong trang)
            if ph.clicked() && cc == CongCu::But {
                if let Some(p) = vi_tri.filter(|p| anh.contains(*p)) {
                    xg.keo = Some(Keo { cong_cu: cc, diem: vec![man_sang_trang(p, anh, goc)] });
                }
            }
            if ph.drag_stopped() || (ph.clicked() && cc == CongCu::But) {
                if let Some(keo) = xg.keo.take() {
                    match cc {
                        CongCu::BaoVe => {
                            if let (Some(&a), Some(&c)) = (keo.diem.first(), keo.diem.last()) {
                                let (x, y, w, hh) = chu_nhat_tu_diem(a, c);
                                if w >= VUNG_TOI_THIEU && hh >= VUNG_TOI_THIEU {
                                    lenh.push(LenhXg::BaoVe(x, y, w, hh));
                                }
                            }
                        }
                        CongCu::But => {
                            // Mỗi đoạn nét nằm trong trang là 1 nét (đi ra rồi vào lại → nhiều nét, không nối qua mép)
                            for doan in cat_net_trong_trang(&keo.diem) {
                                if let Some(hinh) = hinh_tu_keo(&Keo { cong_cu: cc, diem: doan }, xg.be_day, xg.dau) {
                                    lenh.push(LenhXg::Xoa(hinh));
                                }
                            }
                        }
                        _ => {
                            if let Some(hinh) = hinh_tu_keo(&keo, xg.be_day, xg.dau) {
                                lenh.push(LenhXg::Xoa(hinh));
                            }
                        }
                    }
                }
            }
        }
    }
    // Hình trong suốt lúc đang kéo, chỉ hiện phần trong trang (painter cắt theo khung trang)
    if let Some(keo) = &xg.keo {
        match keo.cong_cu {
            CongCu::But => ve_net_phu(&painter, &keo.diem, r_man, anh, goc, XANH_KEO.gamma_multiply(0.28)),
            cc => {
                if let (Some(&a), Some(&c)) = (keo.diem.first(), keo.diem.last()) {
                    let (nen, vien) = if cc == CongCu::BaoVe { (VUNG_BAO_VE_NEN, VUNG_BAO_VE_VIEN) } else { (XANH_KEO.gamma_multiply(0.22), XANH_KEO) };
                    let r = Rect::from_two_pos(trang_sang_man(a, anh, goc), trang_sang_man(c, anh, goc));
                    painter.rect(r, 0.0, nen, Stroke::new(1.2, vien), StrokeKind::Inside);
                }
            }
        }
    }
    // Con trỏ bút: hình đầu bút, hiện cả ngoài trang (trong vùng xem)
    if xg.cong_cu == CongCu::But {
        if let Some(p) = ph.hover_pos().or(ph.interact_pointer_pos()) {
            ve_con_tro(&ui.painter_at(vung), p, r_man, xg.dau);
        }
    }
    // Xem trước cỡ bút giữa trang sau khi đổi độ to / đầu bút
    if let Some(t0) = xg.xem_co {
        let da = t0.elapsed().as_secs_f32();
        if da < 0.9 {
            let mo = (1.0 - (da - 0.5).max(0.0) / 0.4).clamp(0.0, 1.0);
            ve_con_tro_mau(&painter, anh.center(), r_man, xg.dau, mo);
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(40));
        } else {
            xg.xem_co = None;
        }
    }
    // Báo trang không sửa được ảnh
    if let Some(chu) = ly_do {
        let g = painter.layout(format!("Trang này không sửa được ảnh scan — xoá ghim không áp ({chu})"), FontId::proportional(chu_de::co(12.0)), Color32::from_rgb(0x5A, 0x46, 0x00), (anh.width() - 16.0).max(80.0));
        let r = Rect::from_min_size(anh.min + egui::vec2(8.0, 8.0), g.size() + egui::vec2(12.0, 8.0));
        painter.rect(r, 3.0, Color32::from_rgb(0xFF, 0xF4, 0xCC), Stroke::new(1.0, Color32::from_rgb(0xE6, 0xC8, 0x5C)), StrokeKind::Inside);
        painter.galley(r.min + egui::vec2(6.0, 4.0), g, Color32::from_rgb(0x5A, 0x46, 0x00));
    }
    // Dấu "đang cập nhật" khi ảnh chưa phản ánh lần xoá mới nhất
    if cu && b.ma_xoa(k) != 0 {
        painter.text(anh.right_top() + egui::vec2(-8.0, 8.0), Align2::RIGHT_TOP, "đang cập nhật…", FontId::proportional(chu_de::co(11.0)), CHU_PHU);
    }
    if xg.keo.is_some() {
        ui.ctx().request_repaint();
    }
}

/// Nét tô dày `2r` đi qua `diem` (toạ độ tỉ lệ trang) với đầu tròn — dải xem trước / lớp phủ tạm.
fn ve_net_phu(p: &egui::Painter, diem: &[(f32, f32)], r: f32, hop: Rect, goc: u16, mau: Color32) {
    let man: Vec<Pos2> = diem.iter().map(|&d| trang_sang_man(d, hop, goc)).collect();
    if man.len() > 1 {
        p.add(Shape::line(man.clone(), Stroke::new(2.0 * r, mau)));
    }
    for q in [man.first(), man.last()].into_iter().flatten() {
        p.circle_filled(*q, r, mau);
    }
}

fn ve_con_tro(p: &egui::Painter, q: Pos2, r: f32, dau: DauBut) {
    ve_con_tro_mau(p, q, r, dau, 1.0);
}

fn ve_con_tro_mau(p: &egui::Painter, q: Pos2, r: f32, dau: DauBut, mo: f32) {
    let soi = dau.soi(7);
    if soi.is_empty() {
        p.circle_filled(q, r.max(1.0), XANH_KEO.gamma_multiply(0.3 * mo));
        return;
    }
    for s in &soi {
        p.circle_filled(q + egui::vec2(s.ox * r, s.oy * r), (s.r * r).max(0.7), XANH_KEO.gamma_multiply(0.6 * mo));
    }
}
