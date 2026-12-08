//! Lớp vùng trên ảnh Gốc. Hai lớp, chỉ hiện lớp của công cụ đang chọn:
//!
//! **Xóa ghim** (như prototype): màu theo loại — góc / cạnh xanh lá, vẽ xoá xanh lam, bảo vệ hồng tím nét đứt, vô đối
//! cam; vùng chọn đậm hơn + nhãn tên; vùng chính có tay nắm ở các cạnh kéo được. Vùng lưu theo **trang gốc**, qua
//! `BienHinh` khi vẽ (trang xoay / nghiêng thì vùng quay theo) và khi bắt chuột (con trỏ → trang gốc); vẽ trên trang
//! nghiêng cho hình chữ nhật trục của trang gốc. Chuột: bấm chọn (Shift: thêm / bớt); kéo thân vùng vẽ = di chuyển
//! (nhiều vùng đang chọn → cả nhóm); kéo tay nắm / cạnh = đổi cỡ (góc / cạnh có sẵn: chỉ cạnh phía trong); kéo trên
//! chỗ trống = khung quét kiểu AutoCAD (sang phải **Window** — vùng nằm trọn; sang trái **Crossing** — vùng chạm
//! khung); chuột phải = menu. Chế độ vẽ: kéo để vẽ vùng mới theo phạm vi ở thanh công cụ.
//!
//! **Crop**: toạ độ theo trang **đã xoay 90°, chưa nghiêng**. Phần bị cắt (dải mép + ngoài khung giữ) phủ hồng có
//! lưới ô / caro chéo (Cấu hình › Hiển thị), mép phần giữ viền trắng; mỗi trang một khung giữ hiệu lực (viền đứt
//! xanh, 8 nút) luôn sửa được: kéo trong = di chuyển, kéo mép / nút = đổi cỡ (Frame ▾ khoá tỉ lệ khổ giấy, giữ Shift
//! để tự do). Esc giữa lúc kéo trả khung về như trước.

use eframe::egui::{self, Color32, Pos2, Rect, Sense, Shape, Stroke, StrokeKind};

use super::bien_hinh::{self, caro_cheo, keo_khung, khung_ra_mm, luoi_o, phan_bi_cat, ten_kho_giay, ty_le_khung, ve_khung, BienHinh};
use super::sua_vung::{canh_keo_duoc, hien_trong, huong_sau_dai_cat, keo_dai_cat, keo_vung, Canh, ChonVung, CongCu, Muc};
use super::thanh_tren::KhoCat;
use super::thiet_ke as tk;
use super::widget::font;
use super::{ten_pham_vi, Keo, LocTrang, ManXoaGhim};
use crate::chung::cau_hinh::KieuBo;
use crate::chuc_nang::xoa_ghim::core::khung_giu::{do_doi_canh, khung_sau_dat, khung_sau_dich, phan_noi_dung_bi_cat, so_do_truong, KhoMm, KhungGiu, TruongMm, MM_MOI_DIEM};
use crate::chuc_nang::xoa_ghim::core::thao_tac::{khung_ve_goc, xoay_khung, KhungCat, KHUNG_TOI_THIEU};
use crate::chuc_nang::xoa_ghim::core::vung::{ApTrang, Hcn, LoaiVung, ViTri, Vung};

/// Khoảng bắt cạnh khi kéo đổi cỡ (điểm màn hình).
const BAT_CANH: f32 = 6.0;
/// Khung quét nhỏ hơn chừng này (điểm màn hình) coi như bấm.
const QUET_TOI_THIEU: f32 = 4.0;
/// Khoảng (điểm màn) hút điểm vẽ vào mép trang.
const HUT_MEP: f32 = 4.0;
/// Chuột phải trong chừng này (tỉ lệ trang) tính từ mép = "gần góc / mép".
const GAN_MEP: f32 = 0.12;
/// Nét ô lưới / caro của phần bị cắt (điểm màn hình).
const BUOC_LUOI_O: f32 = 5.0;
const BUOC_CARO: f32 = 6.0;
/// Phần bị cắt: nền `rgba(252,165,165,.4)`, nét lưới / caro 1 px `rgba(220,38,38,.34)`.
/// Phủ đỏ lên phần nội dung bị khung giữ cắt mất.
const PHU_NOI_DUNG_CAT: Color32 = Color32::from_rgba_unmultiplied_const(220, 38, 38, 96);
pub(super) const PHU_HONG: Color32 = Color32::from_rgba_unmultiplied_const(252, 165, 165, 102);
const NET_HONG: Color32 = Color32::from_rgba_unmultiplied_const(220, 38, 38, 87);
/// Vòng đỏ ngoài vạch trắng ở mép phần giữ (`#dc2626`).
const DO_MEP_GIU: Color32 = Color32::from_rgb(0xDC, 0x26, 0x26);
/// Xanh của khung giữ (`#1a73e8`).
const XANH_KHUNG: Color32 = Color32::from_rgb(0x1A, 0x73, 0xE8);
/// Nút kéo của khung giữ (8 × 8).
const NUT_KHUNG: f32 = 8.0;
/// Nhãn tên vùng nằm ngay trên vùng: cao 14, chữ đậm 10.
const CAO_NHAN: f32 = 14.0;
const CHU_NHAN: f32 = 10.0;
/// Gợi ý vị trí khi rê chuột: viền đứt 2 px `#2563eb`, nền `rgba(37,99,235,.08)`, nhãn trắng 11 px trên `#2563eb`.
const GOI_Y_VIEN: Color32 = Color32::from_rgb(0x25, 0x63, 0xEB);
const GOI_Y_NEN: Color32 = Color32::from_rgba_unmultiplied_const(37, 99, 235, 20);
// Thanh nổi của vùng chọn
const TV_VIEN: Color32 = Color32::from_rgb(0xCF, 0xD4, 0xDA);
const TV_CHU: Color32 = Color32::from_rgb(0x1F, 0x23, 0x28);
const TV_MO: Color32 = Color32::from_rgb(0x6B, 0x72, 0x80);
const TV_CO_CHU: f32 = 12.0;
const TV_CAO: f32 = 30.0;
const X_VIEN: Color32 = Color32::from_rgb(0xD5, 0xD8, 0xDC);
const X_NEN: Color32 = Color32::from_rgb(0xF6, 0xF7, 0xF8);
const X_VIEN_RE: Color32 = Color32::from_rgb(0xFC, 0xA5, 0xA5);
const X_NEN_RE: Color32 = Color32::from_rgb(0xFE, 0xE2, 0xE2);
const X_CHU_RE: Color32 = Color32::from_rgb(0xB9, 0x1C, 0x1C);
const TRUOT_XANH: Color32 = Color32::from_rgb(0x3B, 0x82, 0xF6);
const TRUOT_RANH: Color32 = Color32::from_rgb(0xDF, 0xE3, 0xE8);
const SO_VIEN: Color32 = Color32::from_rgb(0xD0, 0xD4, 0xD9);
const SO_NEN: Color32 = Color32::from_rgb(0xF8, 0xF9, 0xFA);
// Menu chuột phải
const MN_VIEN: Color32 = Color32::from_rgb(0xD5, 0xD8, 0xDC);
const MN_MO: Color32 = Color32::from_rgb(0x8A, 0x8F, 0x96);
const MN_RE: Color32 = Color32::from_rgb(0xEE, 0xF3, 0xFB);
const MN_TAT: Color32 = Color32::from_rgb(0xA3, 0xA8, 0xAE);
const MN_VACH: Color32 = Color32::from_rgb(0xEC, 0xEE, 0xF1);
const MN_HIEN: Color32 = Color32::from_rgb(0x1F, 0x5F, 0xBF);
const MN_CAO_DONG: f32 = 27.0;
/// Cột biểu tượng `.mic` của menu chuột phải: rộng 16, chữ 14 px #4b5563.
const MN_ICON: Color32 = Color32::from_rgb(0x4B, 0x55, 0x63);

/// Biểu tượng đầu dòng menu chuột phải: ký tự (▣ ✚ ⟳ ⟲ ⇅ ↺) hoặc icon SVG (khoá `icon_svg`, crop Lucide 14 px).
#[derive(Clone, Copy)]
enum IconMenu {
    Chu(&'static str),
    Svg(&'static str),
}
const IC_XOA: Option<IconMenu> = Some(IconMenu::Chu("▣"));
const IC_BAO: Option<IconMenu> = Some(IconMenu::Chu("✚"));
const IC_CAT: Option<IconMenu> = Some(IconMenu::Svg("menu_crop"));
const IC_XOAY_PHAI: Option<IconMenu> = Some(IconMenu::Chu("⟳"));

/// (nền, viền, nét đứt) của vùng.
fn mau_vung(z: &Vung, chon: bool) -> (Color32, Color32, bool) {
    match z.loai {
        LoaiVung::BaoVe => (tk::VUNG_BAO_VE_NEN, tk::VUNG_BAO_VE_VIEN, true),
        LoaiVung::VoDoi => (if chon { tk::VUNG_VO_DOI_NEN_CHON } else { tk::VUNG_VO_DOI_NEN }, tk::VUNG_VO_DOI_VIEN, false),
        LoaiVung::Xoa if z.vi_tri != ViTri::Tay => (if chon { tk::VUNG_GOC_NEN_CHON } else { tk::VUNG_GOC_NEN }, tk::VUNG_GOC_VIEN, false),
        LoaiVung::Xoa | LoaiVung::Cat | LoaiVung::Giu => (if chon { tk::VUNG_VE_NEN_CHON } else { tk::VUNG_VE_NEN }, tk::VUNG_VE_VIEN, false),
    }
}

/// Màu khung xem trước khi đang vẽ vùng mới.
fn mau_ve_moi(loai: LoaiVung) -> (Color32, Color32, bool) {
    let z = Vung { loai, ..crate::chuc_nang::xoa_ghim::core::vung::co_san(ViTri::GocTrenTrai) };
    mau_vung(&Vung { vi_tri: ViTri::Tay, ..z }, true)
}

/// Kẹp `v` vào [0, 1]; cách mép ≤ `tol` thì hút đúng vào mép (vùng sát mép, không hở).
fn hut_mep(v: f64, tol: f64) -> f64 {
    let v = v.clamp(0.0, 1.0);
    if v <= tol {
        0.0
    } else if 1.0 - v <= tol {
        1.0
    } else {
        v
    }
}

fn vien_dut(p: &egui::Painter, r: Rect, s: Stroke) {
    vien_dut_diem(p, &[r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()], s);
}

/// Viền nét đứt quanh đa giác (đóng).
fn vien_dut_diem(p: &egui::Painter, q: &[Pos2; 4], s: Stroke) {
    p.extend(Shape::dashed_line(&[q[0], q[1], q[2], q[3], q[0]], s, 5.0, 3.0));
}

/// Con trỏ đổi cỡ theo hướng thật trên màn: cạnh nằm ngang / dọc, góc chéo nào (trang xoay thì tráo theo).
fn con_tro_canh(bh: &BienHinh, hcn: &Hcn, canh: Canh, (w, h): (f32, f32)) -> egui::CursorIcon {
    let diem = |x: i64, y: i64| bh.ra_man(Pos2::new(x as f32 / w, y as f32 / h));
    let (cx, cy) = ((hcn.x1 + hcn.x2) / 2, (hcn.y1 + hcn.y2) / 2);
    let x = if canh.trai { hcn.x1 } else if canh.phai { hcn.x2 } else { cx };
    let y = if canh.tren { hcn.y1 } else if canh.duoi { hcn.y2 } else { cy };
    let d = diem(x, y) - diem(cx, cy);
    match (canh.trai || canh.phai, canh.tren || canh.duoi) {
        (true, true) if d.x * d.y > 0.0 => egui::CursorIcon::ResizeNwSe,
        (true, true) => egui::CursorIcon::ResizeNeSw,
        (false, false) => egui::CursorIcon::Move,
        _ if d.x.abs() > d.y.abs() => egui::CursorIcon::ResizeHorizontal,
        _ => egui::CursorIcon::ResizeVertical,
    }
}

/// Con trỏ đổi cỡ của khung giữ (lớp Crop không xoay: cạnh trái / phải = ngang, trên / dưới = dọc).
fn con_tro_khung(c: Canh) -> egui::CursorIcon {
    match (c.trai || c.phai, c.tren || c.duoi) {
        (true, true) if c.trai == c.tren => egui::CursorIcon::ResizeNwSe,
        (true, true) => egui::CursorIcon::ResizeNeSw,
        (true, false) => egui::CursorIcon::ResizeHorizontal,
        (false, true) => egui::CursorIcon::ResizeVertical,
        _ => egui::CursorIcon::Move,
    }
}

/// Nút ✕ của thanh nổi: ô 24 × 22 viền `#d5d8dc` nền `#f6f7f8` bo 3 (rê: nền / viền / dấu đỏ); `true` khi bấm.
fn nut_x(ui: &mut egui::Ui, ten: &str, goi_y: &str) -> bool {
    let (o, ph) = ui.allocate_exact_size(egui::vec2(tk::kh(24.0), tk::kh(22.0)), Sense::click());
    let re = ph.hovered();
    let (nen, vien, dau) = if re { (X_NEN_RE, X_VIEN_RE, X_CHU_RE) } else { (X_NEN, X_VIEN, TV_CHU) };
    ui.painter().rect(o, 3.0, nen, Stroke::new(1.0, vien), StrokeKind::Inside);
    // `.x`: chữ "✕" 12 px
    ui.painter().text(o.center(), egui::Align2::CENTER_CENTER, "✕", font(12.0), dau);
    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, ten));
    ph.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(goi_y).clicked()
}

/// Thanh trượt Mức xoá 0–100 kiểu prototype: rãnh 4 px (phần đã qua `#3b82f6`, còn lại `#dfe3e8`), núm tròn 14 trắng
/// viền 2 `#3b82f6`.
fn truot(ui: &mut egui::Ui, v: &mut u8, rong: f32) -> egui::Response {
    let (o, mut ph) = ui.allocate_exact_size(egui::vec2(rong, tk::kh(20.0)), Sense::click_and_drag());
    let r = 7.0;
    let (x0, x1) = (o.left() + r, o.right() - r);
    if let Some(q) = ph.interact_pointer_pos().filter(|_| ph.dragged() || ph.clicked() || ph.drag_started()) {
        let moi = (((q.x - x0) / (x1 - x0)).clamp(0.0, 1.0) * 100.0).round() as u8;
        if moi != *v {
            *v = moi;
            ph.mark_changed();
        }
    }
    let f = *v as f32 / 100.0;
    let cx = x0 + (x1 - x0) * f;
    let ranh = Rect::from_min_max(egui::pos2(o.left(), o.center().y - 2.0), egui::pos2(o.right(), o.center().y + 2.0));
    let p = ui.painter();
    p.rect_filled(ranh, 2.0, TRUOT_RANH);
    p.rect_filled(Rect::from_min_max(ranh.min, egui::pos2(cx, ranh.max.y)), 2.0, TRUOT_XANH);
    p.circle_filled(egui::pos2(cx, o.center().y + 1.0), r, Color32::from_black_alpha(40));
    p.circle(egui::pos2(cx, o.center().y), r - 1.0, Color32::WHITE, Stroke::new(2.0, TRUOT_XANH));
    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, "Mức xoá"));
    ph
}

/// Ô số cạnh thanh trượt: rộng `rong` cao 22, viền `#d0d4d9` bo 4 nền `#f8f9fa`, số canh phải.
fn o_so(ui: &mut egui::Ui, v: &mut u8, rong: f32) -> egui::Response {
    o_gia_tri(ui, rong, |con| con.add(egui::DragValue::new(v).range(0..=100).speed(0.5)).on_hover_text("Mức xoá (số)"))
}

/// Ô số mm (1 số lẻ) của thanh nổi: gõ trực tiếp hoặc kéo; `ten` là nhãn truy cập.
fn o_mm(ui: &mut egui::Ui, v: &mut f64, rong: f32, ten: &str) -> egui::Response {
    let r = o_gia_tri(ui, rong, |con| con.add(egui::DragValue::new(v).range(0.0..=5000.0).speed(0.5).max_decimals(1)).on_hover_text(format!("{ten} (mm) · gõ số rồi Enter")));
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::SpinButton, true, format!("{ten} (mm)")));
    r
}

/// Ô số kiểu prototype (nền trắng, viền, cao 22) chứa một `DragValue` do `them` thêm vào.
fn o_gia_tri(ui: &mut egui::Ui, rong: f32, them: impl FnOnce(&mut egui::Ui) -> egui::Response) -> egui::Response {
    let (o, _) = ui.allocate_exact_size(egui::vec2(rong, tk::kh(22.0)), Sense::hover());
    ui.painter().rect(o, 4.0, SO_NEN, Stroke::new(1.0, SO_VIEN), StrokeKind::Inside);
    let mut con = ui.new_child(egui::UiBuilder::new().max_rect(o.shrink2(egui::vec2(6.0, 1.0))).layout(egui::Layout::right_to_left(egui::Align::Center)));
    let w = &mut con.visuals_mut().widgets;
    for k in [&mut w.inactive, &mut w.hovered, &mut w.active] {
        k.bg_fill = Color32::TRANSPARENT;
        k.weak_bg_fill = Color32::TRANSPARENT;
        k.bg_stroke = Stroke::NONE;
        k.fg_stroke.color = TV_CHU;
    }
    con.style_mut().override_font_id = Some(font(TV_CO_CHU));
    con.spacing_mut().button_padding = egui::vec2(0.0, 0.0);
    con.spacing_mut().interact_size = egui::vec2(0.0, tk::kh(20.0));
    them(&mut con)
}

/// Nhóm khung giữ cùng nhận một độ dời mm: `(khung, bản lúc bắt đầu, trang tham chiếu)`, các khung riêng vừa tách, và
/// vùng chọn sau khi lập nhóm (khung chính ở cuối).
struct NhomKhung {
    nhom: Vec<(ChonVung, Vung, u32)>,
    tach: Vec<ChonVung>,
    chon: Vec<ChonVung>,
}

/// Mép đối diện của mép `v`.
fn doi_canh(v: ViTri) -> Option<ViTri> {
    match v {
        ViTri::CanhTrai => Some(ViTri::CanhPhai),
        ViTri::CanhPhai => Some(ViTri::CanhTrai),
        ViTri::CanhTren => Some(ViTri::CanhDuoi),
        ViTri::CanhDuoi => Some(ViTri::CanhTren),
        _ => None,
    }
}

/// Nhãn tên vùng (chữ đậm 10 trắng, cao 14, đệm 0 4, bo 2) góc trên trái ở `goc`.
fn ve_nhan(p: &egui::Painter, ten: &str, goc: Pos2, nen: Color32) {
    let g = p.layout_no_wrap(ten.to_string(), super::widget::font(CHU_NHAN), Color32::WHITE);
    let o = Rect::from_min_size(goc, egui::vec2(g.size().x + 8.0, tk::cc(CAO_NHAN)));
    p.rect_filled(o, 2.0, nen);
    p.galley(egui::pos2(o.left() + 4.0, o.center().y - g.size().y / 2.0), g, Color32::WHITE);
}

/// Khung gợi ý nét đứt 2 px quanh `q` + nhãn trắng 11 px trên nền xanh ngay dưới (gần đáy trang: ngay trên).
fn ve_goi_y(p: &egui::Painter, q: &[Pos2; 4], chu: &str, o: Rect) {
    p.add(Shape::convex_polygon(q.to_vec(), GOI_Y_NEN, Stroke::NONE));
    vien_dut_diem(p, q, Stroke::new(2.0, GOI_Y_VIEN));
    let hop = Rect::from_points(q);
    let g = p.layout_no_wrap(chu.to_string(), font(11.0), Color32::WHITE);
    let co = egui::vec2(g.size().x + 10.0, tk::cc(15.0));
    let duoi = hop.bottom() > o.top() + o.height() * 0.9;
    let goc = if duoi { egui::pos2(hop.left(), hop.top() - 3.0 - co.y) } else { egui::pos2(hop.left(), hop.bottom() + 3.0) };
    let nhan = Rect::from_min_size(goc, co);
    p.rect_filled(nhan, 2.0, GOI_Y_VIEN);
    p.galley(egui::pos2(nhan.left() + 5.0, nhan.center().y - g.size().y / 2.0), g, Color32::WHITE);
}

impl ManXoaGhim {
    /// Lớp vùng của trang `t` trên ảnh Gốc (`bh` = phép biến hình của ô trang) + thao tác chuột.
    pub(super) fn vung_tren_trang(&mut self, ui: &mut egui::Ui, t: u32, bh: &BienHinh, ctx: &egui::Context) {
        // Trang thuộc lựa chọn nhiều trang: viền xanh 2 px cách ô trang 4 px
        if self.chon_trang.nhieu() && self.chon_trang.co(t) {
            ui.painter().rect_stroke(bh.o.expand(5.0), 0.0, Stroke::new(2.0, GOI_Y_VIEN), StrokeKind::Middle);
        }
        if self.cong_cu == CongCu::Crop {
            self.lop_crop(ui, t, bh, ctx);
        } else {
            self.lop_xoa_ghim(ui, t, bh, ctx);
        }
    }

    // ---------------- Xóa ghim ----------------

    fn lop_xoa_ghim(&mut self, ui: &mut egui::Ui, t: u32, bh: &BienHinh, ctx: &egui::Context) {
        let Some((co_anh, dpi)) = self.anh.get(&t).map(|a| (a.co_anh, a.dpi)) else { return };
        let (w, h) = (co_anh.0 as f32, co_anh.1 as f32);
        let kich = (co_anh.0 as i64, co_anh.1 as i64);
        let o = bh.o;
        // Điểm màn hình trên 1 điểm ảnh; (x, y) điểm ảnh ↔ điểm màn qua phép biến hình
        let ty = bh.man_tren_anh(w, h);
        let ra_man = |x: i64, y: i64| bh.ra_man(Pos2::new(x as f32 / w, y as f32 / h));
        let ra_anh = |q: Pos2| {
            let f = bh.tu_man(q);
            (f.x as f64 * w as f64, f.y as f64 * h as f64)
        };
        let pos_anh = |q: Pos2| {
            let (x, y) = ra_anh(q);
            (x as i64, y as i64)
        };
        let khung_hcn = |z: &Vung| z.khung_xoa(kich.0, kich.1, dpi as f64);
        let bon_goc = |k: &Hcn| [ra_man(k.x1, k.y1), ra_man(k.x2, k.y1), ra_man(k.x2, k.y2), ra_man(k.x1, k.y2)];
        let p = ui.painter().clone();
        // Khung nhận diện layout (vùng được bảo vệ khỏi xoá)
        if self.bo.tm.tuy_chon.nhan_dien {
            for hc in self.anh.get(&t).map(|a| a.ai.clone()).unwrap_or_default() {
                let q = bon_goc(&hc);
                p.add(Shape::convex_polygon(q.to_vec(), tk::NHAN_DIEN_NEN, Stroke::new(1.0, tk::NHAN_DIEN_VIEN)));
            }
        }
        // Nét bút lông xoá (dưới vùng)
        self.ve_net_trang(ui, t, bh, dpi as f64, ty);
        // Vẽ vùng của công cụ Xóa ghim
        let chinh = self.bo.chinh();
        let mot = self.bo.chon.len() == 1;
        let cong_cu = self.cong_cu;
        let mut o_chinh = None;
        // Vùng dưới con trỏ (nhãn tên hiện khi rê hoặc chọn)
        let re = match (self.ve, &self.keo, ui.ctx().pointer_hover_pos().filter(|q| o.contains(*q) && ui.clip_rect().contains(*q))) {
            (None, None, Some(q)) if !self.but.bat => self.tim_hien(t, pos_anh(q), kich, dpi as f64),
            _ => None,
        };
        // Nhãn tên nằm ngay trên vùng, ra ngoài trang thì bị cắt theo trang
        let p_nhan = p.with_clip_rect(p.clip_rect().intersect(o));
        let mut nhan = Vec::new();
        for c in self.vung_hien(t) {
            let Some(z) = self.bo.lay(c) else { continue };
            let Some(k) = khung_hcn(z) else { continue };
            let q = bon_goc(&k);
            let dang = self.bo.dang_chon(c);
            let (nen, vien, dut) = mau_vung(z, dang);
            let day = if dang { 2.0 } else if dut || z.loai == LoaiVung::VoDoi { 1.5 } else { 1.0 };
            let s = Stroke::new(day, vien);
            p.add(Shape::convex_polygon(q.to_vec(), nen, Stroke::NONE));
            if dut {
                vien_dut_diem(&p, &q, s);
            } else {
                p.add(Shape::closed_line(q.to_vec(), s));
            }
            let hop = Rect::from_points(&q);
            if Some(c) == chinh {
                o_chinh = Some(hop);
            }
            if dang || re == Some(c) {
                nhan.push((self.ten_vung(c), hop, vien));
            }
            if dang && mot && Some(c) == chinh {
                let duoc = canh_keo_duoc(z.vi_tri);
                let (x1, x2, y1, y2) = (k.x1, k.x2, k.y1, k.y2);
                let (cx, cy) = ((x1 + x2) / 2, (y1 + y2) / 2);
                let mut nam = Vec::new();
                for (co, x, y) in [(duoc.trai, x1, cy), (duoc.phai, x2, cy), (duoc.tren, cx, y1), (duoc.duoi, cx, y2)] {
                    if co {
                        nam.push(ra_man(x, y));
                    }
                }
                for (a, b, x, y) in [(duoc.trai, duoc.tren, x1, y1), (duoc.phai, duoc.tren, x2, y1), (duoc.trai, duoc.duoi, x1, y2), (duoc.phai, duoc.duoi, x2, y2)] {
                    if a && b {
                        nam.push(ra_man(x, y));
                    }
                }
                for q in nam {
                    let on = Rect::from_center_size(q, egui::vec2(tk::TAY_NAM, tk::TAY_NAM));
                    p.rect(on, 0.0, Color32::WHITE, Stroke::new(1.5, tk::TAY_NAM_VIEN), StrokeKind::Inside);
                }
            }
        }
        // Tên nét bút ("Nét 1"…) như tên vùng: hiện khi nét đang chọn hoặc đang rê chuột lên (ngoài lúc tô)
        let re_net = if self.but.bat || self.keo.is_some() || re.is_some() {
            None
        } else {
            ui.ctx().pointer_hover_pos().filter(|q| o.contains(*q) && ui.clip_rect().contains(*q)).and_then(|q| self.tim_net(t, q, bh, dpi as f64, ty))
        };
        for (c, n) in self.bo.net_cua_trang(t) {
            if self.bo.net_chon.contains(&c) || re_net == Some(c) {
                nhan.push((self.ten_net(c), self.hop_net_man(n, bh, dpi as f64, ty), tk::VUNG_VE_VIEN));
            }
        }
        for (ten, hop, nen) in nhan {
            ve_nhan(&p_nhan, &ten, egui::pos2(hop.left(), hop.top() - 1.0 - tk::cc(CAO_NHAN)), nen);
        }
        if let Some(hop) = o_chinh {
            self.thanh_noi(ui, t, hop, o);
        }
        let ph = ui.interact(o, ui.scope_id().with(("xg_trang", t)), Sense::click_and_drag());
        // Gợi ý góc / dải cạnh sẽ tạo ở vị trí con trỏ (chuột phải để tạo); menu đang mở thì giữ gợi ý của menu
        let goi_y = if egui::Popup::context_menu(&ph).is_open() {
            self.menu_vi_tri.0
        } else if self.ve.is_none() && !self.but.bat && self.keo.is_none() && re.is_none() && !ctx.input(|i| i.pointer.any_down()) {
            ph.hover_pos().and_then(|q| bien_hinh::vi_tri_gan(bh.tu_man(q), GAN_MEP))
        } else {
            None
        };
        if let Some(v) = goi_y {
            if let Some(k) = crate::chuc_nang::xoa_ghim::core::vung::co_san(v).khung_xoa(kich.0, kich.1, dpi as f64) {
                ve_goi_y(&p_nhan, &bon_goc(&k), &format!("{} · chuột phải", v.ten()), o);
            }
        }
        let shift = ctx.input(|i| i.modifiers.shift);
        let diem_dau = || ctx.input(|i| i.pointer.press_origin());
        self.ve_tay_nam_net(ui, t, bh, (w, h), dpi as f64);
        // ----- Bút lông -----
        if self.but.bat {
            self.lop_but(&ph, t, bh, ctx, (w, h), dpi as f64, ty);
            return;
        }
        // ----- Chế độ vẽ -----
        if let Some(loai) = self.ve {
            if ph.drag_started() {
                if let Some(q) = diem_dau().or(ph.interact_pointer_pos()) {
                    self.keo = Some(Keo::Moi { trang: t, dau: q });
                }
            }
            if let (Some(Keo::Moi { trang, dau }), Some(q)) = (self.keo.clone(), ctx.pointer_latest_pos()) {
                if trang == t {
                    // Hình chữ nhật trục của trang gốc đi qua 2 điểm con trỏ (trang xoay / nghiêng thì hiện quay theo)
                    let (tol_x, tol_y) = ((HUT_MEP / (ty * w)) as f64, (HUT_MEP / (ty * h)) as f64);
                    let diem = |q: Pos2| {
                        let f = bh.tu_man(q);
                        (hut_mep(f.x as f64, tol_x), hut_mep(f.y as f64, tol_y))
                    };
                    let (a, b) = (diem(dau), diem(q));
                    let (x1, y1, x2, y2) = (a.0.min(b.0), a.1.min(b.1), a.0.max(b.0), a.1.max(b.1));
                    let loai_hien = if loai == LoaiVung::Xoa && self.loc_trang == LocTrang::VoDoi { LoaiVung::VoDoi } else { loai };
                    let (nen, vien, dut) = mau_ve_moi(loai_hien);
                    let g = |x: f64, y: f64| bh.ra_man(Pos2::new(x as f32, y as f32));
                    let q4 = [g(x1, y1), g(x2, y1), g(x2, y2), g(x1, y2)];
                    p.add(Shape::convex_polygon(q4.to_vec(), nen, if dut { Stroke::NONE } else { Stroke::new(1.0, vien) }));
                    if dut {
                        vien_dut_diem(&p, &q4, Stroke::new(1.0, vien));
                    }
                    self.goi_y_co(ctx, q, (x2 - x1) as f32, (y2 - y1) as f32);
                    if ph.drag_stopped() || !ctx.input(|i| i.pointer.primary_down()) {
                        self.keo = None;
                        self.them_ve((x1, y1, x2 - x1, y2 - y1), t);
                    }
                }
            }
            ph.on_hover_cursor(egui::CursorIcon::Crosshair);
            return;
        }
        // ----- Chọn / kéo -----
        let bat_px = (BAT_CANH / ty.max(1e-3)) as f64;
        let canh_tai = |z: &Vung, q: Pos2| -> Option<Canh> {
            let k = khung_hcn(z)?;
            let (qx, qy) = ra_anh(q);
            let (x1, x2, y1, y2) = (k.x1 as f64, k.x2 as f64, k.y1 as f64, k.y2 as f64);
            if qx < x1 - bat_px || qx > x2 + bat_px || qy < y1 - bat_px || qy > y2 + bat_px {
                return None;
            }
            let duoc = canh_keo_duoc(z.vi_tri);
            let c = Canh { trai: duoc.trai && (qx - x1).abs() <= bat_px, phai: duoc.phai && (qx - x2).abs() <= bat_px, tren: duoc.tren && (qy - y1).abs() <= bat_px, duoi: duoc.duoi && (qy - y2).abs() <= bat_px };
            (!c.than() || (z.vi_tri == ViTri::Tay && qx >= x1 && qx <= x2 && qy >= y1 && qy <= y2)).then_some(c)
        };
        let vung_chinh_trang = |s: &Self| s.bo.chinh().filter(|c| s.bo.lay(*c).is_some_and(|z| z.ap_trang.ap_dung(t) && hien_trong(s.cong_cu, z)));
        if let Some(q) = ph.hover_pos() {
            if self.keo.is_none() {
                let tim = vung_chinh_trang(self).and_then(|c| self.bo.lay(c)).and_then(|z| canh_tai(z, q).and_then(|cn| khung_hcn(z).map(|k| (k, cn))));
                if let Some((k, cn)) = tim {
                    ctx.set_cursor_icon(con_tro_canh(bh, &k, cn, (w, h)));
                }
            }
        }
        if ph.drag_started() {
            if let Some(q) = diem_dau().or(ph.interact_pointer_pos()) {
                // Nét bút là 1 vùng chọn: tay nắm → co giãn; thân nét → dời (kèm vùng đang chọn); thân vùng đang chọn khi
                // cũng có nét đang chọn → dời cả lựa chọn; còn lại như vùng chữ nhật
                let vung = self.tim_hien(t, pos_anh(q), kich, dpi as f64);
                let than_vung_chon = vung.filter(|c| self.bo.dang_chon(*c)).and_then(|c| self.bo.lay(c)).and_then(|z| canh_tai(z, q)).is_some_and(|c| c.than());
                if let Some(canh) = self.canh_net_tai(t, q, bh, (w, h), dpi as f64) {
                    self.bat_dau_co_gian_net(t, canh, q, (w, h), dpi as f64);
                } else if let (None, Some(c)) = (vung, self.tim_net(t, q, bh, dpi as f64, ty)) {
                    self.bat_dau_keo_net(t, Some(c), q);
                } else if than_vung_chon && !self.bo.net_chon.is_empty() {
                    self.bat_dau_keo_net(t, None, q);
                } else {
                    self.bat_dau_keo(t, q, shift, &canh_tai);
                }
            }
        }
        if self.keo_net(&ph, t, bh, ctx, (w, h), dpi as f64) {
            return;
        }
        // Rê trên tay nắm nét: con trỏ đổi cỡ; trên thân nét (không trên vùng): con trỏ dời
        if let Some(q) = ph.hover_pos() {
            if self.keo.is_none() {
                if let Some(canh) = self.canh_net_tai(t, q, bh, (w, h), dpi as f64) {
                    let hop = self.hop_net_chon(t, (w, h), dpi as f64).unwrap_or_default();
                    let k = Hcn { x1: (hop[0] * w) as i64, y1: (hop[1] * h) as i64, x2: (hop[2] * w) as i64, y2: (hop[3] * h) as i64 };
                    ctx.set_cursor_icon(con_tro_canh(bh, &k, canh, (w, h)));
                } else if self.tim_hien(t, pos_anh(q), kich, dpi as f64).is_none() && self.tim_net(t, q, bh, dpi as f64, ty).is_some() {
                    ctx.set_cursor_icon(egui::CursorIcon::Move);
                }
            }
        }
        // Độ dời con trỏ so với `dau` tính theo điểm ảnh của trang gốc (đúng cả khi xoay / nghiêng)
        let doi_anh = |q: Pos2, dau: Pos2| {
            let (a, b) = (ra_anh(q), ra_anh(dau));
            (a.0 - b.0, a.1 - b.1)
        };
        match self.keo.clone() {
            Some(Keo::Vung { trang, chon, canh, goc, dau }) if trang == t => {
                if let Some(q) = ctx.pointer_latest_pos() {
                    if ph.dragged() {
                        let moi = keo_vung(&goc, canh, doi_anh(q, dau), (w as f64, h as f64), dpi as f64);
                        if self.bo.lay(chon) != Some(&moi) {
                            if let Some(v) = self.bo.lay_mut(chon) {
                                *v = moi.clone();
                            }
                            self.bo.sua_chon();
                        }
                        if let Some(k) = khung_hcn(&moi) {
                            let hop = Rect::from_points(&bon_goc(&k));
                            self.goi_y_co(ctx, q, hop.width() / o.width(), hop.height() / o.height());
                        }
                    }
                }
                if ph.drag_stopped() {
                    self.keo = None;
                }
            }
            Some(Keo::Nhom { trang, goc, dau }) if trang == t => {
                if let (Some(q), true) = (ctx.pointer_latest_pos(), ph.dragged()) {
                    let d = doi_anh(q, dau);
                    for (c, g) in &goc {
                        let moi = keo_vung(g, Canh::default(), d, (w as f64, h as f64), dpi as f64);
                        if let Some(v) = self.bo.lay_mut(*c) {
                            *v = moi;
                        }
                    }
                    self.bo.sua_chon();
                }
                if ph.drag_stopped() {
                    self.keo = None;
                }
            }
            Some(Keo::Quet { trang, dau, them }) if trang == t => {
                if let Some(q) = ctx.pointer_latest_pos() {
                    let r = Rect::from_two_pos(dau.clamp(o.min, o.max), q.clamp(o.min, o.max));
                    let cat = q.x < dau.x;
                    if cat {
                        p.rect_filled(r, 0.0, tk::QUET_CROSSING_NEN);
                        vien_dut(&p, r, Stroke::new(1.0, tk::QUET_CROSSING_VIEN));
                    } else {
                        p.rect_filled(r, 0.0, tk::QUET_WINDOW_NEN);
                        p.rect_stroke(r, 0.0, Stroke::new(1.0, tk::QUET_WINDOW_VIEN), StrokeKind::Inside);
                    }
                    if ph.drag_stopped() || !ctx.input(|i| i.pointer.primary_down()) {
                        self.keo = None;
                        if r.width().max(r.height()) < QUET_TOI_THIEU {
                            if !them {
                                self.bo.chon.clear();
                                self.bo.net_chon.clear();
                            }
                        } else {
                            // Khung quét trên màn → hộp bao trong toạ độ trang gốc
                            let g = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()].map(pos_anh);
                            let hcn = Hcn { x1: g.iter().map(|x| x.0).min().unwrap_or(0), y1: g.iter().map(|x| x.1).min().unwrap_or(0), x2: g.iter().map(|x| x.0).max().unwrap_or(0), y2: g.iter().map(|x| x.1).max().unwrap_or(0) };
                            let mut ds = self.bo.quet(t, hcn, cat, kich, dpi as f64);
                            ds.retain(|c| self.bo.lay(*c).is_some_and(|z| hien_trong(cong_cu, z)));
                            // Nét bút trong khung quét (chỉ ở Xóa ghim)
                            let nets = if cong_cu == CongCu::XoaGhim { self.bo.quet_net(t, hcn, cat, kich, dpi as f64) } else { Vec::new() };
                            if them {
                                self.bo.chon_them(ds);
                                for c in nets {
                                    if !self.bo.net_chon.contains(&c) {
                                        self.bo.net_chon.push(c);
                                    }
                                }
                            } else {
                                self.bo.chon = ds;
                                self.bo.net_chon = nets;
                            }
                        }
                    }
                }
            }
            _ => {}
        }
        if ph.clicked() {
            if let Some(q) = ph.interact_pointer_pos() {
                let net = self.tim_net(t, q, bh, dpi as f64, ty);
                let vung = self.tim_hien(t, pos_anh(q), kich, dpi as f64);
                if !shift && (vung.is_some() || net.is_none()) {
                    self.bo.net_chon.clear();
                }
                match vung {
                    Some(c) if shift => self.bo.chon_dao(c),
                    Some(c) => self.bo.chon_mot(Some(c)),
                    None if net.is_some() => {
                        let c = net.unwrap();
                        if shift {
                            // Shift: thêm / bỏ nét khỏi lựa chọn (giữ vùng đang chọn)
                            if let Some(i) = self.bo.net_chon.iter().position(|x| *x == c) {
                                self.bo.net_chon.remove(i);
                            } else {
                                self.bo.net_chon.push(c);
                            }
                        } else {
                            self.bo.chon.clear();
                            self.bo.net_chon = vec![c];
                        }
                    }
                    None => {
                        // Chỗ trống trên trang Gốc: bỏ chọn vùng và chọn trang (Ctrl / Cmd thêm / bỏ, Shift dải)
                        let (ctrl, shift) = ctx.input(|i| (i.modifiers.command, i.modifiers.shift));
                        if !shift && !ctrl {
                            self.bo.chon.clear();
                        }
                        self.bam_trang(t, crate::giao_dien::bo_chon::PhimPhu { ctrl, shift }, false);
                    }
                }
            }
        }
        if ph.secondary_clicked() {
            if let Some(q) = ph.interact_pointer_pos() {
                if let Some(c) = self.tim_hien(t, pos_anh(q), kich, dpi as f64) {
                    if !self.bo.dang_chon(c) {
                        self.bo.chon_mot(Some(c));
                    }
                }
            }
        }
        self.chuot_phai(&ph, t, bh, kich, dpi as f64);
    }

    /// Vùng áp cho trang `t` thuộc công cụ đang dùng (vùng của công cụ kia ẩn, không bắt chuột).
    pub(super) fn vung_hien(&self, t: u32) -> Vec<ChonVung> {
        let cc = self.cong_cu;
        self.bo.tat_ca().into_iter().filter(|c| self.bo.lay(*c).is_some_and(|z| z.ap_trang.ap_dung(t) && hien_trong(cc, z))).collect()
    }

    /// Vùng của công cụ đang dùng ở điểm ảnh `(px, py)` của trang `t`; vùng riêng / vẽ sau ưu tiên.
    pub(super) fn tim_hien(&self, t: u32, (px, py): (i64, i64), (w, h): (i64, i64), dpi: f64) -> Option<ChonVung> {
        let cc = self.cong_cu;
        // Thường gặp: vùng trên cùng tại điểm là vùng của công cụ đang dùng
        if let Some(c) = self.bo.tim(t, (px, py), (w, h), dpi).filter(|c| self.bo.lay(*c).is_some_and(|z| hien_trong(cc, z))) {
            return Some(c);
        }
        let trong = |z: &Vung| hien_trong(cc, z) && z.ap_trang.ap_dung(t) && z.khung_xoa(w, h, dpi).is_some_and(|k: Hcn| px >= k.x1 && px < k.x2 && py >= k.y1 && py < k.y2);
        if let Some(i) = self.bo.vf.vung.iter().rposition(trong) {
            return Some((true, i));
        }
        self.bo.tm.vung.iter().rposition(trong).map(|i| (false, i))
    }

    /// Bắt đầu kéo ở điểm `q`: tay nắm / thân vùng chính → đổi cỡ / di chuyển (nhiều vùng vẽ đang chọn → cả nhóm);
    /// trên 1 vùng khác → chọn rồi kéo; chỗ trống → khung quét.
    fn bat_dau_keo(&mut self, t: u32, q: Pos2, shift: bool, canh_tai: &dyn Fn(&Vung, Pos2) -> Option<Canh>) {
        let ap = |s: &Self, c: ChonVung| s.bo.lay(c).is_some_and(|z| z.ap_trang.ap_dung(t) && hien_trong(s.cong_cu, z));
        let chinh = self.bo.chinh().filter(|c| ap(self, *c));
        let tren_chinh = chinh.and_then(|c| self.bo.lay(c).and_then(|z| canh_tai(z, q)).map(|canh| (c, canh)));
        let (c, canh) = match tren_chinh {
            Some(x) => x,
            None => {
                // Vùng trên cùng tại điểm bấm (vùng riêng / vẽ sau ưu tiên)
                let tim = self.bo.tat_ca().into_iter().rev().find(|c| ap(self, *c) && self.bo.lay(*c).is_some_and(|z| canh_tai(z, q).is_some_and(|x| x.than()) || (z.vi_tri != ViTri::Tay && canh_tai(z, q).is_some())));
                match tim {
                    Some(c) => {
                        if shift {
                            self.bo.chon_them([c]);
                        } else if !self.bo.dang_chon(c) {
                            self.bo.chon_mot(Some(c));
                        }
                        let canh = self.bo.lay(c).and_then(|z| canh_tai(z, q)).unwrap_or_default();
                        (c, canh)
                    }
                    None => {
                        self.keo = Some(Keo::Quet { trang: t, dau: q, them: shift });
                        return;
                    }
                }
            }
        };
        let z = self.bo.lay(c).cloned();
        let Some(z) = z else { return };
        // Góc / cạnh có sẵn chỉ đổi cỡ, không di chuyển thân
        if canh.than() && z.vi_tri != ViTri::Tay {
            return;
        }
        self.bo.ghi_buoc();
        let nhom: Vec<(ChonVung, Vung)> = self.bo.chon.iter().filter(|x| ap(self, **x)).filter_map(|x| self.bo.lay(*x).filter(|v| v.vi_tri == ViTri::Tay).map(|v| (*x, v.clone()))).collect();
        self.keo = if canh.than() && nhom.len() > 1 { Some(Keo::Nhom { trang: t, goc: nhom, dau: q }) } else { Some(Keo::Vung { trang: t, chon: c, canh, goc: z, dau: q }) };
    }

    // ---------------- Crop ----------------

    /// Khung giữ có hiệu lực ở trang `t` (đúng khung mà lõi dùng): mức Trang chọn > Lẻ / Chẵn > Mọi trang, cùng mức
    /// thì khung đứng sau.
    pub(super) fn giu_hieu_luc(&self, t: u32) -> Option<ChonVung> {
        self.bo.giu_hieu_luc(t)
    }

    /// Khổ giấy (mm) của Frame ▾ theo chiều đang hiển thị của trang `t`: trang xoay 90° / 270° thì đổi rộng ↔ cao
    /// (A4 dọc trên trang đang nằm ngang ra khung A4 ngang phủ vừa trang); `None` = tự do.
    fn kho_cat_mm(&self, t: u32) -> Option<(f32, f32)> {
        // Khung tự xoay theo hướng trang đang thấy: trang ngang → khổ ngang, trang dọc → khổ dọc
        let (fw, fh) = self.kho_hien(t);
        self.kho_cat.mm().map(|(w, h)| if (fw > fh) != (w > h) { (h, w) } else { (w, h) })
    }

    /// Tỉ lệ rộng / cao (theo tỉ lệ trang đã xoay) mà Frame ▾ khoá cho khung giữ ở trang `t`; `None` = tự do.
    fn ty_khoa(&self, t: u32) -> Option<f64> {
        self.kho_cat_mm(t).map(|mm| ty_le_khung(mm, self.kho_hien(t)))
    }

    /// Cỡ ra (mm) và tên khổ giấy (nếu khớp ±1 mm) của khung `rong × cao` (tỉ lệ) trên trang `t`.
    pub(super) fn kho_ra_khung(&self, t: u32, rong: f64, cao: f64) -> ((u32, u32), Option<&'static str>) {
        let (w, h) = khung_ra_mm(rong, cao, self.kho_hien(t));
        ((w.round() as u32, h.round() as u32), ten_kho_giay(w, h))
    }

    /// Chữ cỡ ra cho gợi ý / thanh nổi: "210×297 mm" kèm tên khổ khi khớp.
    fn chu_kho_ra(&self, t: u32, rong: f64, cao: f64) -> String {
        let ((w, h), ten) = self.kho_ra_khung(t, rong, cao);
        match ten {
            Some(ten) => format!("{w}×{h} mm · {ten}"),
            None => format!("{w}×{h} mm"),
        }
    }

    /// Đổi Frame ▾ → áp ngay vào khung giữ đang có ở trang đang xem (đúng mm ở tỉ lệ thật của trang, to hơn trang thì
    /// thu, giữ tâm cũ); "Theo nội dung trang" tạo khung từ vùng nội dung dò được. Chưa có khung thì chỉ nhớ khổ cho
    /// lần vẽ tới.
    pub(super) fn ap_kho_cat(&mut self) {
        if self.kho_cat == self.kho_cat_da_ap {
            return;
        }
        self.kho_cat_da_ap = self.kho_cat;
        if self.cong_cu != CongCu::Crop || self.kho_trang.is_empty() {
            return;
        }
        let t = self.trang.min(self.kho_trang.len() as u32 - 1);
        let hien = self.giu_hieu_luc(t).and_then(|c| self.bo.lay(c).cloned());
        match self.kho_cat {
            KhoCat::TuDo => {}
            KhoCat::TheoNoiDung => match self.anh.get(&t).and_then(|a| a.noi_dung) {
                Some(k) => {
                    let khung = khung_ve_goc((k.x, k.y, k.rong, k.cao), self.xoay_trang_hien(t));
                    let goc = KhungCat { x: khung.0, y: khung.1, rong: khung.2, cao: khung.3 };
                    self.them_khung_giu(KhungGiu::le_tu_ti_le(goc, self.bo.kho_goc_mm(t)), t);
                }
                None => self.bao("Chưa dò được nội dung trang này"),
            },
            kho => {
                // Khổ giấy mới, giữ tâm khung đang có (lệch so với tâm trang, mm)
                let (Some(z), Some((w, h))) = (hien, kho.mm()) else { return };
                let trang_mm = self.bo.kho_goc_mm(t);
                let c = KhungGiu::tu_vung(&z).map_or(KhungCat { x: 0.0, y: 0.0, rong: 1.0, cao: 1.0 }, |k| k.giai(trang_mm).khung);
                let (lech_x, lech_y) = ((c.x + c.rong / 2.0 - 0.5) * trang_mm.0, (c.y + c.cao / 2.0 - 0.5) * trang_mm.1);
                self.them_khung_giu(KhungGiu::Kho { rong: w as f64, cao: h as f64, lech_x, lech_y }, t);
            }
        }
    }

    /// Bấm Khung giữ: Frame ▾ là khổ giấy → đặt ngay khung đúng khổ (mm thật; trang nào nhỏ hơn thì kẹp theo trang và
    /// báo ⚠ ở cột trang thu nhỏ) vào tâm trang đang xem; "Theo nội dung trang" → khung vùng nội dung dò được. Áp theo
    /// phạm vi đang chọn (Mọi / Lẻ / Chẵn / Trang chọn). Chỉ Frame "Tự do" mới vào chế độ tự kéo vẽ.
    pub(super) fn bam_khung_giu(&mut self) {
        if self.kho_cat == KhoCat::TuDo || self.kho_trang.is_empty() || !self.dang_mo() {
            self.bat_ve(LoaiVung::Giu);
            return;
        }
        let t = self.trang.min(self.kho_trang.len() as u32 - 1);
        if self.kho_cat == KhoCat::TheoNoiDung {
            let Some(k) = self.anh.get(&t).and_then(|a| a.noi_dung) else {
                self.bao("Chưa dò được nội dung trang này");
                return;
            };
            self.ve = Some(LoaiVung::Giu);
            self.them_ve((k.x, k.y, k.rong, k.cao), t);
            self.ve = None;
        } else {
            let Some((w, h)) = self.kho_cat.mm() else {
                self.bat_ve(LoaiVung::Giu);
                return;
            };
            self.them_khung_giu(KhungGiu::Kho { rong: w as f64, cao: h as f64, lech_x: 0.0, lech_y: 0.0 }, t);
        }
        self.kho_cat_da_ap = self.kho_cat;
    }

    /// Góc xoay (độ) của trang `t` đang hiển thị.
    fn xoay_trang_hien(&self, t: u32) -> u16 {
        self.bd_hien.get(t as usize).map_or(0, |b| b.xoay)
    }

    /// Khung giữ `z` (lưu theo trang gốc) theo trang `t` đã xoay như đang thấy: `(x, y, rộng, cao)`.
    pub(super) fn khung_hien(&self, t: u32, z: &Vung) -> (f64, f64, f64, f64) {
        let k = KhungGiu::tu_vung(z).map_or(KhungCat { x: z.x, y: z.y, rong: z.rong, cao: z.cao }, |k| k.giai(self.bo.kho_goc_mm(t)).khung);
        xoay_khung((k.x, k.y, k.rong, k.cao), self.xoay_trang_hien(t))
    }

    /// Áp 1 bước kéo khung giữ: `goc[0]` là khung đang kéo (bản lúc bắt đầu kéo), kéo theo trang đang thấy
    /// (`delta` = tỉ lệ trang đã xoay); độ dời 4 cạnh đổi ra mm theo khổ trang đó rồi áp cùng mm cho mọi khung còn lại
    /// trong `goc` ("gom, giữ phần lệch"), mỗi khung kẹp theo trang của nó. `khoa` = khoá tỉ lệ khổ của Frame ▾ (giữ
    /// Shift thì tự do). Có khung ra nhỏ hơn mức tối thiểu ở trang của nó thì cả nhóm dừng ở bước trước.
    pub(super) fn dat_khung_keo(&mut self, canh: Canh, goc: &[(ChonVung, Vung, u32)], delta: (f64, f64), khoa: bool) {
        let Some((_, g0, t0)) = goc.first() else { return };
        let kho = self.bo.kho_goc_mm(*t0);
        let Some(cu) = KhungGiu::tu_vung(g0).map(|k| k.giai(kho).khung) else { return };
        let ty = if khoa { self.ty_khoa(*t0) } else { None };
        let hien = bien_hinh::hut_mep(keo_khung(self.khung_hien(*t0, g0), canh, delta, ty), canh);
        let (x, y, rong, cao) = khung_ve_goc(hien, self.xoay_trang_hien(*t0));
        let d = do_doi_canh(cu, KhungCat { x, y, rong, cao }, kho);
        self.bo.dich_giu(goc, d);
    }

    /// Thôi nét đang kéo (Esc): vùng / khung trả về như trước lúc kéo. `true` nếu có nét đang kéo.
    pub(super) fn huy_keo(&mut self) -> bool {
        let Some(keo) = self.keo.take() else { return false };
        let mut tach_moi = Vec::new();
        let tra: Vec<(ChonVung, Vung)> = match keo {
            Keo::Vung { chon, goc, .. } => vec![(chon, goc)],
            Keo::Nhom { goc, .. } => goc,
            Keo::Khung { goc, tach, .. } => {
                tach_moi = tach;
                goc.into_iter().map(|(c, v, _)| (c, v)).collect()
            }
            Keo::Dai { chon, goc, .. } => vec![(chon, goc)],
            Keo::Moi { .. } | Keo::Quet { .. } => Vec::new(),
        };
        for (c, v) in tra {
            if let Some(z) = self.bo.lay_mut(c) {
                *z = v;
            }
        }
        self.bo.sua_chon();
        self.bo.bo_giu_rieng_vua_tach(&tach_moi);
        true
    }

    fn lop_crop(&mut self, ui: &mut egui::Ui, t: u32, bh: &BienHinh, ctx: &egui::Context) {
        let o = bh.o;
        let bd = self.bd_hien.get(t as usize).copied().unwrap_or_default();
        let p = ui.painter().clone();
        // Rect trên màn của 1 khung theo tỉ lệ trang đã xoay
        let ra_man = |x: f64, y: f64, w: f64, h: f64| Rect::from_min_max(bh.ra_man_khung(Pos2::new(x as f32, y as f32)), bh.ra_man_khung(Pos2::new((x + w) as f32, (y + h) as f32)));
        let giu_man = bd.khung.map(|k| ra_man(k.x, k.y, k.rong, k.cao));
        if let Some(g) = giu_man {
            self.ve_phu_cat(ui, o, g);
            // Phần nội dung (đã dò) nằm ngoài khung giữ: phủ đỏ đậm hơn phần cắt thường
            if let Some(nd) = self.anh.get(&t).and_then(|a| a.noi_dung) {
                let (fw, fh) = self.kho_hien(t);
                let kho_xem = (fw as f64 * MM_MOI_DIEM, fh as f64 * MM_MOI_DIEM);
                if let Some(kh) = bd.khung {
                    for d in phan_noi_dung_bi_cat(nd, kh, kho_xem) {
                        p.rect_filled(ra_man(d.x, d.y, d.rong, d.cao), 0.0, PHU_NOI_DUNG_CAT);
                    }
                }
            }
        }
        let hl = self.giu_hieu_luc(t);
        let hl_man = hl.and_then(|c| self.bo.lay(c)).and(giu_man);
        if let (Some(r), Some(c)) = (hl_man, hl) {
            let dang = self.bo.dang_chon(c);
            // Viền đứt nằm đúng mép phần giữ, chồng lên vòng đỏ (cùng làm tròn điểm ảnh) — khung bằng trang thì khớp mép trang
            let s = Stroke::new(if dang { 2.0 } else { 1.5 }, XANH_KHUNG);
            vien_dut(&p, Rect::from_min_max(r.min.round(), r.max.round()), s);
            for q in [r.left_top(), r.center_top(), r.right_top(), r.left_center(), r.right_center(), r.left_bottom(), r.center_bottom(), r.right_bottom()] {
                p.rect(Rect::from_center_size(q, egui::vec2(NUT_KHUNG, NUT_KHUNG)), 0.0, XANH_KHUNG, Stroke::new(1.0, Color32::WHITE), StrokeKind::Inside);
            }
            let re = ui.ctx().pointer_hover_pos().is_some_and(|q| r.contains(q) && ui.clip_rect().contains(q));
            if dang || re {
                let p_nhan = p.with_clip_rect(p.clip_rect().intersect(o));
                ve_nhan(&p_nhan, &self.ten_vung(c), egui::pos2(r.left(), r.top() - 1.0 - tk::cc(CAO_NHAN)), XANH_KHUNG);
            }
            if dang {
                self.thanh_noi(ui, t, r, o);
            }
        }
        let ph = ui.interact(o, ui.scope_id().with(("xg_trang", t)), Sense::click_and_drag());
        let (shift, q_nay) = (ctx.input(|i| i.modifiers.shift), ctx.pointer_latest_pos());
        let diem_dau = || ctx.input(|i| i.pointer.press_origin()).or(ph.interact_pointer_pos());
        let canh_o = |r: Rect, q: Pos2| -> Option<Canh> {
            if !r.expand(BAT_CANH).contains(q) {
                return None;
            }
            let (dt, dp, dr, dd) = ((q.x - r.left()).abs(), (q.x - r.right()).abs(), (q.y - r.top()).abs(), (q.y - r.bottom()).abs());
            let c = Canh { trai: dt <= BAT_CANH && dt <= dp, phai: dp <= BAT_CANH && dp < dt, tren: dr <= BAT_CANH && dr <= dd, duoi: dd <= BAT_CANH && dd < dr };
            (!c.than() || r.contains(q)).then_some(c)
        };
        let khung_frac = |q: Pos2| {
            let f = bh.tu_man_khung(q);
            (f.x as f64, f.y as f64)
        };
        // ----- Vẽ khung giữ mới -----
        if self.ve == Some(LoaiVung::Giu) {
            if ph.drag_started() {
                if let Some(q) = diem_dau() {
                    self.keo = Some(Keo::Moi { trang: t, dau: q });
                }
            }
            if let (Some(Keo::Moi { trang, dau }), Some(q)) = (self.keo.clone(), q_nay) {
                if trang == t {
                    let (a, b) = (khung_frac(dau), khung_frac(q));
                    let (a, b) = ((a.0.clamp(0.0, 1.0), a.1.clamp(0.0, 1.0)), (b.0.clamp(0.0, 1.0), b.1.clamp(0.0, 1.0)));
                    let ty = if shift { None } else { self.ty_khoa(t) };
                    let (x, y, w, h) = bien_hinh::hut_mep(ve_khung(a, b, ty), Canh { trai: true, tren: true, phai: true, duoi: true });
                    let r = ra_man(x, y, w, h);
                    p.rect_filled(r, 0.0, Color32::from_rgba_unmultiplied(26, 115, 232, 24));
                    vien_dut(&p, r, Stroke::new(1.5, XANH_KHUNG));
                    self.goi_y_chu(ctx, q, &self.chu_kho_ra(t, w, h));
                    if ph.drag_stopped() || !ctx.input(|i| i.pointer.primary_down()) {
                        self.keo = None;
                        if w >= KHUNG_TOI_THIEU && h >= KHUNG_TOI_THIEU {
                            self.them_ve((x, y, w, h), t);
                            // Vẽ xong về chế độ sửa: kéo trong = di chuyển, mép / nút = đổi cỡ
                            self.ve = None;
                        }
                    }
                }
            }
            ph.on_hover_cursor(egui::CursorIcon::Crosshair);
            return;
        }
        // ----- Kéo cạnh tự do của dải mép cắt (khi không có khung giữ thắng dải) -----
        if hl.is_none() {
            self.keo_dai_mep(ui, t, bh, &ph, &p);
        }
        // ----- Sửa khung giữ hiệu lực -----
        if let (Some(r), Some(c)) = (hl_man, hl) {
            if let (Some(q), true) = (ph.hover_pos(), self.keo.is_none()) {
                if let Some(cn) = canh_o(r, q) {
                    ctx.set_cursor_icon(con_tro_khung(cn));
                }
            }
            if ph.drag_started() {
                if let Some(q) = diem_dau() {
                    if let Some(cn) = canh_o(r, q) {
                        self.bat_dau_keo_khung(t, c, cn, q);
                    }
                }
            }
            if let (Some(Keo::Khung { trang, canh, goc, dau, .. }), Some(q)) = (self.keo.clone(), q_nay) {
                if trang == t && ph.dragged() {
                    let (rong, cao) = (bh.k * o.width(), bh.k * o.height());
                    let delta = (((q.x - dau.x) / rong.max(1.0)) as f64, ((q.y - dau.y) / cao.max(1.0)) as f64);
                    self.dat_khung_keo(canh, &goc, delta, !shift);
                    // Cột trang thu nhỏ vẽ trước trang Gốc: xin khung hình kế để nó theo khung mới ngay
                    ctx.request_repaint();
                    if let Some(v) = self.bo.lay(c) {
                        let (_, _, rong, cao) = self.khung_hien(t, v);
                        let chu = self.chu_kho_ra(t, rong, cao);
                        self.goi_y_chu(ctx, q, &chu);
                    }
                }
                if trang == t && ph.drag_stopped() {
                    self.keo = None;
                }
            }
        } else if self.keo.is_some() && ph.drag_stopped() {
            self.keo = None;
        }
        if ph.clicked() {
            if let Some(q) = ph.interact_pointer_pos() {
                match (hl_man, hl) {
                    (Some(r), Some(c)) if canh_o(r, q).is_some() => self.bo.chon_mot(Some(c)),
                    _ => {
                        let (ctrl, shift) = ctx.input(|i| (i.modifiers.command, i.modifiers.shift));
                        if !shift && !ctrl {
                            self.bo.chon.clear();
                        }
                        self.bam_trang(t, crate::giao_dien::bo_chon::PhimPhu { ctrl, shift }, false);
                    }
                }
            }
        }
        self.chuot_phai(&ph, t, bh, (0, 0), 0.0);
    }

    /// Dải mép cắt đang hiệu lực ở trang `t`, mỗi mép một dải: dải sâu nhất của mép đó (đúng dải mà lõi dùng để cắt).
    fn dai_cat_hieu_luc(&self, t: u32) -> Vec<(ChonVung, Vung)> {
        let mut ds: Vec<(ChonVung, Vung)> = Vec::new();
        for c in self.bo.tat_ca() {
            let Some(z) = self.bo.lay(c).filter(|z| z.loai == LoaiVung::Cat && z.ap_trang.ap_dung(t) && huong_sau_dai_cat(z.vi_tri).is_some()) else { continue };
            let sau = |z: &Vung| if matches!(z.vi_tri, ViTri::CanhTrai | ViTri::CanhPhai) { z.rong } else { z.cao };
            match ds.iter_mut().find(|(_, g)| g.vi_tri == z.vi_tri) {
                Some(cu) if sau(&cu.1) > sau(z) => {}
                Some(cu) => *cu = (c, z.clone()),
                None => ds.push((c, z.clone())),
            }
        }
        ds
    }

    /// Kéo cạnh tự do (phía trong trang) của dải mép cắt ở trang `t`: chỉ đổi độ sâu, dải vẫn bám mép và suốt chiều dài
    /// mép. Thân dải và cạnh gắn mép trang không kéo được. Hoạt động trên toạ độ trang gốc nên đúng cả khi trang xoay / nghiêng.
    fn keo_dai_mep(&mut self, ui: &egui::Ui, t: u32, bh: &BienHinh, ph: &egui::Response, p: &egui::Painter) {
        let ctx = ui.ctx();
        let dai = self.dai_cat_hieu_luc(t);
        // Đoạn cạnh trong của dải (toạ độ trang gốc 0–1) và hướng dời làm dải sâu thêm
        let canh_trong = |z: &Vung| -> (Pos2, Pos2) {
            match z.vi_tri {
                ViTri::CanhTrai => (Pos2::new(z.rong as f32, 0.0), Pos2::new(z.rong as f32, 1.0)),
                ViTri::CanhPhai => (Pos2::new((1.0 - z.rong) as f32, 0.0), Pos2::new((1.0 - z.rong) as f32, 1.0)),
                ViTri::CanhTren => (Pos2::new(0.0, z.cao as f32), Pos2::new(1.0, z.cao as f32)),
                _ => (Pos2::new(0.0, (1.0 - z.cao) as f32), Pos2::new(1.0, (1.0 - z.cao) as f32)),
            }
        };
        let khoang_cach = |q: Pos2, (a, b): (Pos2, Pos2)| {
            let (a, b) = (bh.ra_man(a), bh.ra_man(b));
            let ab = b - a;
            let u = if ab.length_sq() > 0.0 { ((q - a).dot(ab) / ab.length_sq()).clamp(0.0, 1.0) } else { 0.0 };
            (q - (a + ab * u)).length()
        };
        let gan_nhat = |q: Pos2| dai.iter().map(|(c, z)| (*c, z, khoang_cach(q, canh_trong(z)))).filter(|x| x.2 <= BAT_CANH).min_by(|a, b| a.2.total_cmp(&b.2));
        if self.keo.is_none() {
            let nut = Stroke::new(1.0, DO_MEP_GIU);
            for (_, z) in &dai {
                let (a, b) = canh_trong(z);
                let giua = bh.ra_man(Pos2::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0));
                p.rect(Rect::from_center_size(giua, egui::vec2(NUT_KHUNG, NUT_KHUNG)), 0.0, Color32::WHITE, nut, StrokeKind::Inside);
            }
            if let Some((_, z, _)) = ph.hover_pos().and_then(gan_nhat) {
                let (a, b) = canh_trong(z);
                let giua = Pos2::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
                let (hx, hy) = huong_sau_dai_cat(z.vi_tri).unwrap_or_default();
                let d = bh.ra_man(giua + egui::vec2(hx as f32, hy as f32) * 0.1) - bh.ra_man(giua);
                ctx.set_cursor_icon(if d.x.abs() > d.y.abs() { egui::CursorIcon::ResizeHorizontal } else { egui::CursorIcon::ResizeVertical });
            }
        }
        if ph.drag_started() {
            let dau = ctx.input(|i| i.pointer.press_origin()).or(ph.interact_pointer_pos());
            if let Some((q, (c, z, _))) = dau.and_then(|q| gan_nhat(q).map(|x| (q, x))) {
                self.bo.ghi_buoc();
                self.keo = Some(Keo::Dai { trang: t, chon: c, goc: z.clone(), dau: q });
            }
        }
        if let (Some(Keo::Dai { trang, chon, goc, dau }), Some(q)) = (self.keo.clone(), ctx.pointer_latest_pos()) {
            if trang == t {
                if ph.dragged() {
                    let (f, f0) = (bh.tu_man(q), bh.tu_man(dau));
                    let doi_dien = self.dai_cat_hieu_luc(t).iter().find(|(_, z)| Some(z.vi_tri) == doi_canh(goc.vi_tri)).map_or(0.0, |(_, z)| if matches!(z.vi_tri, ViTri::CanhTrai | ViTri::CanhPhai) { z.rong } else { z.cao });
                    let moi = keo_dai_cat(&goc, ((f.x - f0.x) as f64, (f.y - f0.y) as f64), doi_dien);
                    if self.bo.lay(chon) != Some(&moi) {
                        if let Some(v) = self.bo.lay_mut(chon) {
                            *v = moi.clone();
                        }
                        self.bo.sua_vung(chon);
                    }
                    let sau = if matches!(moi.vi_tri, ViTri::CanhTrai | ViTri::CanhPhai) { moi.rong } else { moi.cao };
                    self.goi_y_chu(ctx, q, &format!("Dải cắt sâu {:.1} %", sau * 100.0));
                    // Cột trang thu nhỏ vẽ trước trang Gốc: xin khung hình kế để nó theo dải mới ngay
                    ctx.request_repaint();
                }
                if ph.drag_stopped() {
                    self.keo = None;
                }
            }
        }
    }

    /// Bắt đầu kéo khung giữ `c` của trang `t` ở điểm màn `q`. Nhóm kéo cùng độ dời mm:
    /// - Mọi / Lẻ / Chẵn: một nhóm liên kết — khung chung của nhóm, các khung chung nhỏ hơn và mọi khung riêng của trang
    ///   trong nhóm cùng nhận độ dời mm (Mọi: tất cả; Chẵn / Lẻ: chỉ trang chẵn / lẻ); trang ngoài nhóm đứng yên.
    /// - Trang chọn: chỉ trang đang sửa; lần đầu tách bản riêng cho trang đó (khung chung giữ nguyên).
    fn bat_dau_keo_khung(&mut self, t: u32, c: ChonVung, canh: Canh, q: Pos2) {
        if self.bo.lay(c).is_none() {
            return;
        }
        self.bo.ghi_buoc();
        let Some(n) = self.lap_nhom_khung(t, c) else { return };
        self.bo.chon = n.chon;
        self.keo = Some(Keo::Khung { trang: t, canh, goc: n.nhom, dau: q, tach: n.tach });
    }

    /// Sửa khung giữ `c` đang hiện ở trang `t` bằng số đo mm: `tinh` nhận khung đang thấy (tỉ lệ trang đã xoay) cùng khổ
    /// trang đang thấy (mm) và trả khung mới (`None` = không đổi được). Độ dời 4 cạnh đổi ra mm rồi áp cho cả nhóm như
    /// lúc kéo (Mọi / Lẻ / Chẵn: khung chung và khung riêng trong phạm vi; Trang chọn: tách bản riêng). `ghi_buoc` = ghi
    /// 1 bước hoàn tác trước khi sửa. `true` khi khung đã đổi.
    pub(super) fn doi_khung_giu(&mut self, t: u32, c: ChonVung, ghi_buoc: bool, tinh: impl FnOnce(KhungCat, KhoMm) -> Option<KhungCat>) -> bool {
        if self.chan_hinh_hoc_da_ghi_de() {
            return false;
        }
        let Some(z) = self.bo.lay(c).cloned() else { return false };
        let kho_goc = self.bo.kho_goc_mm(t);
        let Some(cu) = KhungGiu::tu_vung(&z).map(|k| k.giai(kho_goc).khung) else { return false };
        let (x, y, rong, cao) = self.khung_hien(t, &z);
        let (fw, fh) = self.kho_hien(t);
        let Some(moi) = tinh(KhungCat { x, y, rong, cao }, (fw as f64 * MM_MOI_DIEM, fh as f64 * MM_MOI_DIEM)) else { return false };
        let (x, y, rong, cao) = khung_ve_goc((moi.x, moi.y, moi.rong, moi.cao), self.xoay_trang_hien(t));
        let d = do_doi_canh(cu, KhungCat { x, y, rong, cao }, kho_goc);
        if ghi_buoc {
            self.bo.ghi_buoc();
        }
        let Some(n) = self.lap_nhom_khung(t, c) else { return false };
        if !self.bo.dich_giu(&n.nhom, d) {
            // Có khung của trang khác ra nhỏ hơn mức tối thiểu: cả nhóm đứng yên, bỏ bản riêng vừa tách
            self.bo.bo_giu_rieng_vua_tach(&n.tach);
            return false;
        }
        self.bo.chon = n.chon;
        true
    }

    /// Phím mũi tên khi đang chọn khung giữ (Crop): dời cả khung `(dx, dy)` mm, hoặc (`canh`) chỉ cạnh phải / dưới. Mỗi
    /// lần bấm là 1 bước hoàn tác. `true` khi khung đã đổi.
    pub(super) fn dich_khung_phim(&mut self, dx: f64, dy: f64, canh: bool) -> bool {
        let Some(c) = self.bo.chinh() else { return false };
        let Some(z) = self.bo.lay(c).cloned() else { return false };
        if z.loai != LoaiVung::Giu || z.vi_tri != ViTri::Tay {
            return false;
        }
        let t = match z.ap_trang {
            ApTrang::MotTrang(u) => u,
            _ => self.trang,
        };
        if t as usize >= self.kho_trang.len() {
            return false;
        }
        self.doi_khung_giu(t, c, true, |k, kho| khung_sau_dich(k, kho, (dx, dy), canh))
    }

    /// Lập nhóm khung giữ cùng nhận một độ dời mm khi sửa khung `c` ở trang `t` (xem `bat_dau_keo_khung`). Người gọi ghi
    /// bước hoàn tác trước. Chỉ phần tách bản riêng / tạo khung nhóm ở đây làm đổi dữ liệu.
    fn lap_nhom_khung(&mut self, t: u32, c: ChonVung) -> Option<NhomKhung> {
        let mut c = c;
        let mut tach = Vec::new();
        let mut nhom: Vec<(ChonVung, Vung, u32)> = Vec::new();
        match self.muc() {
            // Trang chọn: chỉ trang đang sửa. Lần đầu tách bản riêng cho trang đó (khung chung giữ nguyên), sau đó sửa
            // thẳng bản riêng
            Muc::Rieng(_) => {
                if !c.0 {
                    let moi = self.bo.tach_giu_rieng(c, &[t]);
                    tach = moi.iter().map(|(_, nc)| *nc).collect();
                    if let Some(&(_, nc)) = moi.first() {
                        c = nc;
                    }
                }
                // Chưa tách được bản riêng (chưa đọc được PDF): không đụng khung chung của trang khác
                if !c.0 {
                    return None;
                }
                let chinh = self.bo.lay(c).cloned()?;
                nhom.push((c, chinh, t));
            }
            // Mọi / Lẻ / Chẵn: một nhóm liên kết — khung chung của nhóm và mọi khung (chung nhỏ hơn, riêng từng trang)
            // thuộc các trang của nhóm cùng nhận độ dời; trang ngoài nhóm đứng yên
            Muc::Chung(pv) => {
                let mut chinh = self.bo.lay(c).cloned()?;
                // Khung đang hiệu lực rộng hơn nhóm (vd sửa ở Chẵn nhưng trang dùng khung Mọi): lập khung của nhóm
                if !matches!(chinh.ap_trang, ApTrang::MotTrang(_)) && !trong_pham_vi(chinh.ap_trang, pv) {
                    chinh.ap_trang = pv;
                    self.bo.tm.vung.retain(|z| !(z.loai == LoaiVung::Giu && z.vi_tri == ViTri::Tay && z.ap_trang == pv));
                    self.bo.tm.vung.push(chinh.clone());
                    self.bo.doi_chung();
                    c = (false, self.bo.tm.vung.len() - 1);
                }
                nhom.push((c, chinh, t));
                for x in self.bo.tat_ca().into_iter().filter(|x| *x != c) {
                    let Some(z) = self.bo.lay(x).filter(|z| z.loai == LoaiVung::Giu && z.vi_tri == ViTri::Tay) else { continue };
                    match z.ap_trang {
                        ApTrang::MotTrang(u) if pv.ap_dung(u) => nhom.push((x, z.clone(), u)),
                        ap if !matches!(ap, ApTrang::MotTrang(_)) && trong_pham_vi(ap, pv) => nhom.push((x, z.clone(), t)),
                        _ => {}
                    }
                }
            }
        }
        let chon = vec![c];
        Some(NhomKhung { nhom, tach, chon })
    }

    /// Phần bị cắt (ô trang `o` trừ phần giữ `giu`): phủ hồng + lưới ô / caro chéo theo Cấu hình, viền trắng mép phần giữ.
    fn ve_phu_cat(&self, ui: &egui::Ui, o: Rect, giu: Rect) {
        let p = ui.painter();
        let thay = p.clip_rect();
        for r in phan_bi_cat(o, giu) {
            p.rect_filled(r, 0.0, PHU_HONG);
            let thay_r = r.intersect(thay);
            if thay_r.width() <= 0.0 || thay_r.height() <= 0.0 {
                continue;
            }
            let net = match self.cfg.kieu_bo {
                // Nét 1 px nằm giữa điểm ảnh (như dải 1 px đầu mỗi ô 5 px của prototype)
                KieuBo::LuoiO => luoi_o(thay_r, BUOC_LUOI_O, o.min + egui::vec2(0.5, 0.5)),
                KieuBo::CaroCheo => caro_cheo(thay_r, BUOC_CARO, o.min),
            };
            let s = Stroke::new(1.0, NET_HONG);
            p.extend(net.into_iter().map(|[a, b]| Shape::line_segment([a, b], s)));
        }
        // Mép phần giữ: vòng đỏ 1 px đúng mép (bám điểm ảnh), viền đứt xanh của khung giữ vẽ chồng lên cùng chỗ
        let giu = Rect::from_min_max(giu.min.round(), giu.max.round());
        p.rect_stroke(giu, 0.0, Stroke::new(1.0, DO_MEP_GIU), StrokeKind::Middle);
    }

    // ---------------- Thanh nổi, gợi ý, menu ----------------

    /// Thanh nổi nhỏ cạnh vùng chọn: tên · phạm vi · Mức xoá (vùng xoá / vô đối) hoặc "Khổ ra ≈ W×H mm" (khung giữ) ·
    /// ✕ xoá. `hop` = hộp bao của vùng trên màn, `o` = ô trang. Hiện ở trang đang xem (vùng riêng: ở trang của nó).
    fn thanh_noi(&mut self, ui: &mut egui::Ui, t: u32, hop: Rect, o: Rect) {
        let Some(c) = self.bo.chinh() else { return };
        let Some(z) = self.bo.lay(c).cloned() else { return };
        let rieng_trang = matches!(z.ap_trang, ApTrang::MotTrang(_));
        if !z.ap_trang.ap_dung(t) || !(rieng_trang || t == self.trang) || !ui.clip_rect().intersects(hop) {
            return;
        }
        let nhieu = self.bo.chon.len() > 1;
        let n_chon = self.so_trang_chon();
        let chon_ds = self.bo.chon.clone();
        let id = ui.scope_id().with(("xg_thanh_noi", t));
        // Như prototype: sát trên-phải ngoài vùng; chạm mép trên trang thì xuống dưới, rồi sang phải / trái, chật nữa
        // thì vào trong. Cỡ thanh lấy theo khung hình trước.
        let co = ui.ctx().memory(|m| m.area_rect(id)).map_or(egui::vec2(300.0, tk::kh(TV_CAO)), |r| r.size());
        let (bw, bh, g) = (co.x, co.y, 6.0);
        let (mut x, mut y) = (hop.right() - bw, hop.top() - bh - g);
        if y < o.top() + 4.0 {
            y = hop.bottom() + g;
            if y + bh > o.bottom() - 4.0 {
                y = (o.top() + 4.0).max(hop.top() + 4.0);
                x = hop.right() + g;
                if x + bw > o.right() - 4.0 {
                    x = hop.left() - bw - g;
                    if x < o.left() + 4.0 {
                        (x, y) = (hop.right() - bw - 10.0, hop.top() + 10.0);
                    }
                }
            }
        }
        let thay = ui.clip_rect();
        let x = x.min(thay.right() - bw - 16.0).max(thay.left() + 4.0);
        let y = y.min(thay.bottom() - bh - 4.0).max(thay.top() + 4.0);
        let mut xoa = false;
        let mut muc_moi = None;
        let ten = if nhieu { format!("{} vùng đang chọn", self.bo.chon.len()) } else if z.loai == LoaiVung::Giu { "Khung giữ".to_string() } else { self.ten_vung(c) };
        let pham_vi = ten_pham_vi(z.ap_trang);
        let them_trang = if !nhieu && matches!(z.ap_trang, ApTrang::MotTrang(_)) && n_chon > 1 && self.chon_trang.co(t) { format!(" · {n_chon} trang chọn") } else { String::new() };
        let kho_ra = (!nhieu && z.loai == LoaiVung::Giu).then(|| {
            let (_, _, rong, cao) = self.khung_hien(t, &z);
            let ((w, h), _) = self.kho_ra_khung(t, rong, cao);
            format!("{w}×{h} mm")
        });
        // Khung giữ đang chọn: ô số mm — khổ giấy có Rộng / Cao, khung tự do có 4 lề (theo trang đang thấy)
        let (kh_hien, kho_xem) = {
            let (x, y, rong, cao) = self.khung_hien(t, &z);
            let (fw, fh) = self.kho_hien(t);
            (KhungCat { x, y, rong, cao }, (fw as f64 * MM_MOI_DIEM, fh as f64 * MM_MOI_DIEM))
        };
        let o_mm_ds: &[(TruongMm, &str, &str)] = match KhungGiu::tu_vung(&z) {
            _ if nhieu || z.loai != LoaiVung::Giu => &[],
            Some(KhungGiu::Kho { .. }) => &[(TruongMm::Rong, "Rộng", "Rộng khung"), (TruongMm::Cao, "Cao", "Cao khung")],
            Some(_) => &[(TruongMm::Trai, "Trái", "Lề trái"), (TruongMm::Tren, "Trên", "Lề trên"), (TruongMm::Phai, "Phải", "Lề phải"), (TruongMm::Duoi, "Dưới", "Lề dưới")],
            None => &[],
        };
        let mut sua_mm: Option<(TruongMm, f64, bool)> = None;
        let co_muc = !nhieu && matches!(z.loai, LoaiVung::Xoa | LoaiVung::VoDoi);
        let mut muc = z.muc;
        let mut buoc_moi = false;
        // Lớp giữa: trên trang, dưới các hộp thoại (hộp phóng to…) và menu
        egui::Area::new(id).order(egui::Order::Middle).fixed_pos(egui::pos2(x, y)).show(ui.ctx(), |ui| {
            let khung = egui::Frame::new()
                .fill(Color32::WHITE)
                .stroke(Stroke::new(1.0, TV_VIEN))
                .corner_radius(5)
                .inner_margin(egui::Margin { left: 9, right: 6, top: 0, bottom: 0 })
                .shadow(egui::Shadow { offset: [0, 3], blur: 10, spread: 0, color: Color32::from_black_alpha(41) });
            khung.show(ui, |ui| {
                ui.allocate_ui_with_layout(egui::vec2(0.0, tk::kh(TV_CAO) - 2.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    ui.label(egui::RichText::new(&ten).font(super::widget::font(TV_CO_CHU)).color(TV_CHU));
                    if !nhieu {
                        ui.label(egui::RichText::new(format!("· {pham_vi}{them_trang}")).font(font(TV_CO_CHU)).color(TV_MO));
                    }
                    if let Some(k) = &kho_ra {
                        let mut job = egui::text::LayoutJob::default();
                        let dinh = |f: egui::FontId| egui::TextFormat { font_id: f, color: TV_CHU, ..Default::default() };
                        job.append("Khổ ra ≈ ", 0.0, dinh(font(TV_CO_CHU)));
                        job.append(k, 0.0, dinh(super::widget::font(TV_CO_CHU)));
                        ui.label(job);
                    }
                    for (truong, ngan, ten) in o_mm_ds {
                        ui.label(egui::RichText::new(*ngan).font(font(TV_CO_CHU)).color(TV_MO));
                        let goc = so_do_truong(kh_hien, kho_xem, *truong);
                        let mut v = goc;
                        let r = o_mm(ui, &mut v, 52.0, ten);
                        // Kéo số là 1 bước hoàn tác cho cả lượt; gõ số mỗi lần Enter là 1 bước
                        let id_da_ghi = ui.make_persistent_id(("xg_o_mm_da_ghi", *truong as u8));
                        if r.drag_started() {
                            ui.data_mut(|d| d.insert_temp(id_da_ghi, false));
                        }
                        if r.changed() && (v - goc).abs() > 1e-9 {
                            let da_ghi = ui.data(|d| d.get_temp::<bool>(id_da_ghi)).unwrap_or(false);
                            ui.data_mut(|d| d.insert_temp(id_da_ghi, r.dragged()));
                            sua_mm = Some((*truong, v, !(da_ghi && r.dragged())));
                        }
                    }
                    if !o_mm_ds.is_empty() {
                        ui.label(egui::RichText::new("mm").font(font(TV_CO_CHU)).color(TV_MO));
                    }
                    if co_muc {
                        ui.add_space(2.0);
                        ui.label(egui::RichText::new("Mức").font(font(TV_CO_CHU)).color(TV_MO));
                        let r = truot(ui, &mut muc, 64.0);
                        let r2 = o_so(ui, &mut muc, 34.0);
                        buoc_moi = r.drag_started() || (r.changed() && !r.dragged()) || r2.drag_started() || (r2.changed() && !r2.dragged());
                        if muc != z.muc {
                            muc_moi = Some(muc);
                        }
                    }
                    if nut_x(ui, "Xoá vùng", "Xoá vùng (Delete) · Ctrl+Z để hoàn tác") {
                        xoa = true;
                    }
                });
            });
        });
        if let Some((truong, mm, ghi)) = sua_mm {
            self.doi_khung_giu(t, c, ghi, |k, kho| khung_sau_dat(k, kho, truong, mm));
        }
        if let Some(m) = muc_moi {
            if buoc_moi {
                self.bo.ghi_buoc();
            }
            if let Some(v) = self.bo.lay_mut(c) {
                v.muc = m;
            }
            self.bo.sua_chon();
        }
        if xoa {
            let n = self.bo.xoa(&chon_ds);
            self.bao(format!("Đã xoá {n} vùng · Ctrl+Z để hoàn tác"));
        }
    }

    /// Nhãn cỡ "Rộng x% · Cao y%" cạnh con trỏ khi vẽ / kéo.
    fn goi_y_co(&self, ctx: &egui::Context, q: Pos2, rong: f32, cao: f32) {
        self.goi_y_chu(ctx, q, &format!("{:.0}% × {:.0}%", rong * 100.0, cao * 100.0));
    }

    /// Chú thích nhỏ cạnh con trỏ.
    fn goi_y_chu(&self, ctx: &egui::Context, q: Pos2, chu: &str) {
        egui::Area::new(egui::Id::unique("xg_goi_y_co")).order(egui::Order::Tooltip).fixed_pos(q + egui::vec2(14.0, 14.0)).interactable(false).show(ctx, |ui| {
            egui::Frame::new().fill(tk::NEN_TOOLTIP).corner_radius(3).inner_margin(egui::Margin::symmetric(6, 2)).show(ui, |ui| {
                ui.label(egui::RichText::new(chu).font(font(tk::CHU_NHO)).color(Color32::WHITE));
            });
        });
    }

    /// Chuột phải trên trang Gốc: nhớ góc / mép gần con trỏ (để menu đề nghị bật / tắt) rồi mở menu.
    fn chuot_phai(&mut self, ph: &egui::Response, t: u32, bh: &BienHinh, kich: (i64, i64), dpi: f64) {
        if ph.secondary_clicked() {
            if let Some(q) = ph.interact_pointer_pos() {
                // Xóa ghim: góc / cạnh theo trang gốc; Crop: cạnh theo trang đã xoay
                self.menu_vi_tri = (bien_hinh::vi_tri_gan(bh.tu_man(q), GAN_MEP), bien_hinh::canh_gan(bh.tu_man_khung(q), GAN_MEP));
                if !self.chon_trang.nhieu() {
                    self.trang = t;
                }
            }
        }
        egui::Popup::context_menu(ph).style(kieu_menu).frame(khung_menu()).show(|ui| self.menu_vung(ui, t, kich, dpi));
    }

    /// Menu chuột phải trên trang Gốc (như prototype): tiêu đề nhỏ xám, mỗi dòng biểu tượng · chữ · phím tắt ở cột
    /// phải; X / B / C / R bấm được khi menu mở.
    fn menu_vung(&mut self, ui: &mut egui::Ui, t: u32, kich: (i64, i64), dpi: f64) {
        ui.set_min_width(tk::cc(220.0));
        ui.spacing_mut().item_spacing.y = 0.0;
        let phim = |ui: &egui::Ui, k: egui::Key| ui.input(|i| i.key_pressed(k) && !i.modifiers.command && !i.modifiers.alt);
        let crop = self.cong_cu == CongCu::Crop;
        let ap_cho = |ui: &mut egui::Ui, ten: &str| dong_con(ui, None, &[("Áp cho:", false), (ten, true)]);
        // Trang có khung giữ riêng: bỏ riêng để dùng lại khung chung (các trang chọn cùng làm)
        if crop && self.bo.co_giu_rieng(t) {
            let ds = if self.chon_trang.nhieu() && self.chon_trang.co(t) { self.ds_trang_chon() } else { vec![t] };
            if dong(ui, Some(IconMenu::Chu("↩")), "Về khung chung", "", true).clicked() {
                self.bo.ve_khung_chung(&ds);
                ui.close();
            }
            vach_menu(ui);
        }
        if self.bo.chon.is_empty() {
            let (goc_canh, canh) = self.menu_vi_tri;
            tieu_de_menu(ui, &format!("Trang {} · {}", t + 1, if crop { canh.or(goc_canh) } else { goc_canh }.map_or("giữa trang", |v| v.ten()).to_lowercase()));
            let co_ap = |s: &Self, v: ViTri, cat: bool| s.bo.co_vung(v, cat, t);
            let muc_ap = self.muc();
            if let (false, Some(v)) = (crop, goc_canh) {
                let ten = v.ten().to_lowercase();
                let chu = format!("{}oá ghim {ten}", if co_ap(self, v, false) { "Bỏ x" } else { "X" });
                if dong(ui, IC_XOA, &chu, "X", true).clicked() || phim(ui, egui::Key::X) {
                    self.bat_tat_co_san(v);
                    ui.close();
                }
            } else if dong(ui, IC_XOA, "Xoá ghim vùng này", "X", true).clicked() || phim(ui, egui::Key::X) {
                self.chon_cong_cu(CongCu::XoaGhim);
                self.bat_ve(LoaiVung::Xoa);
                ui.close();
            }
            if dong(ui, IC_BAO, "Bảo vệ vùng này", "B", true).clicked() || phim(ui, egui::Key::B) {
                self.chon_cong_cu(CongCu::XoaGhim);
                self.bat_ve(LoaiVung::BaoVe);
                ui.close();
            }
            // Cắt bỏ mép gần nhất (dải mép của Crop); không gần mép → vẽ khung giữ
            if let Some(v) = canh {
                let ten = v.ten().to_lowercase();
                let chu = format!("{}ắt bỏ mép này ({ten})", if co_ap(self, v, true) { "Bỏ c" } else { "C" });
                if dong(ui, IC_CAT, &chu, "C", true).clicked() || phim(ui, egui::Key::C) {
                    if self.co_the_ap(&muc_ap) {
                        self.bo.bat_tat(v, true, &muc_ap, self.trang);
                    }
                    ui.close();
                }
            } else if dong(ui, IC_CAT, "Crop: vẽ khung giữ…", "C", true).clicked() || phim(ui, egui::Key::C) {
                self.chon_cong_cu(CongCu::Crop);
                self.bat_ve(LoaiVung::Giu);
                ui.close();
            }
            vach_menu(ui);
            let g = self.bo.bien_doi(t);
            let gia_tri = format!("{}° · {}°", g.xoay, super::khung_trang::dinh_dang_do(g.nghieng));
            let nut = dong_con(ui, IC_XOAY_PHAI, &[("Xoay · nghiêng", false), (&gia_tri, true)]);
            egui::containers::menu::SubMenu::new().show(ui, &nut, |ui| {
                ui.set_min_width(tk::cc(220.0));
                ui.spacing_mut().item_spacing.y = 0.0;
                if dong(ui, IC_XOAY_PHAI, "Xoay phải 90°", "R", true).clicked() || phim(ui, egui::Key::R) {
                    self.xoay_chon(90);
                    ui.close();
                }
                if dong(ui, Some(IconMenu::Chu("⟲")), "Xoay trái 90°", "", true).clicked() {
                    self.xoay_chon(270);
                    ui.close();
                }
                if dong(ui, Some(IconMenu::Chu("⇅")), "Lật trang 180°", "", true).clicked() {
                    self.xoay_chon(180);
                    ui.close();
                }
                vach_menu(ui);
                if dong(ui, Some(IconMenu::Chu("↺")), "Đưa nghiêng về 0°", "0", g.nghieng != 0).clicked() {
                    let m = self.muc();
                    if self.co_the_ap(&m) {
                        self.bo.nghieng_ve_0(&m);
                    }
                    ui.close();
                }
                vach_menu(ui);
                if dong(ui, IC_XOAY_PHAI, "Scan hướng trang và trang trắng… (AI)", "", true).clicked() {
                    let ctx = ui.ctx().clone();
                    self.bam_scan_huong(&ctx);
                    ui.close();
                }
            });
            vach_menu(ui);
            let nut = ap_cho(ui, ten_loc(self.loc_hien()));
            egui::containers::menu::SubMenu::new().show(ui, &nut, |ui| {
                ui.set_min_width(tk::cc(220.0));
                ui.spacing_mut().item_spacing.y = 0.0;
                for (l, ten) in [(LocTrang::TatCa, "Tất cả"), (LocTrang::Le, "Lẻ"), (LocTrang::Chan, "Chẵn"), (LocTrang::TrangChon, "Trang chọn")] {
                    let dang = self.loc_hien() == l;
                    if dong_chon(ui, ten, dang).clicked() && !dang {
                        self.chon_loc_trang(l);
                        ui.close();
                    }
                }
            });
            vach_menu(ui);
            if dong(ui, None, "Hoàn tác", "Ctrl+Z", self.bo.co_hoan_tac()).clicked() {
                self.hoan_tac_chinh();
                ui.close();
            }
            let ve = self.bo.moi_vung_ve_cua(self.cong_cu);
            let co_net = self.cong_cu == CongCu::XoaGhim && self.bo.so_net() > 0;
            if dong(ui, None, "Xoá hết vùng vẽ…", "", !ve.is_empty() || co_net).clicked() {
                self.xac_nhan_xoa = Some(ve);
                ui.close();
            }
        } else {
            let chon = self.bo.chon.clone();
            let ve = if crop { self.bo.chi_vung_ve_cua(&chon, CongCu::Crop) } else { self.bo.chi_vung_ve(&chon) };
            let mot = (self.bo.chon.len() == 1).then(|| self.bo.chinh()).flatten().and_then(|c| self.bo.lay(c).cloned().map(|z| (c, z)));
            match &mot {
                Some((c, z)) => tieu_de_menu(ui, &format!("{} · {}", self.ten_vung(*c), ten_pham_vi(z.ap_trang))),
                None => tieu_de_menu(ui, &format!("{} vùng đang chọn", self.bo.chon.len())),
            }
            if let Some((c, z)) = mot {
                let la_ve = z.vi_tri == ViTri::Tay && !z.loai.la_cat();
                let (bt, doi, chu_phim, k) = if z.loai == LoaiVung::BaoVe { (IC_XOA, "Đổi thành vùng xoá", "X", egui::Key::X) } else { (IC_BAO, "Đổi thành vùng bảo vệ", "B", egui::Key::B) };
                if !z.loai.la_cat() && (dong(ui, bt, doi, chu_phim, la_ve).clicked() || (la_ve && phim(ui, k))) {
                    self.bo.doi_loai(c);
                    ui.close();
                }
                let nut = ap_cho(ui, &ten_pham_vi(z.ap_trang));
                let vo_doi = z.loai == LoaiVung::VoDoi;
                egui::containers::menu::SubMenu::new().show(ui, &nut, |ui| {
                    ui.set_min_width(tk::cc(220.0));
                    ui.spacing_mut().item_spacing.y = 0.0;
                    let trang_nay = format!("Trang này ({})", t + 1);
                    for (ap, ten) in [(ApTrang::TatCa, "Tất cả"), (ApTrang::Le, "Lẻ"), (ApTrang::Chan, "Chẵn"), (ApTrang::MotTrang(t), trang_nay.as_str())] {
                        let dang = z.ap_trang == ap;
                        if dong_chon(ui, ten, dang).clicked() && !dang {
                            self.bo.doi_ap_trang(c, ap, vo_doi);
                            ui.close();
                        }
                    }
                });
                if z.vi_tri == ViTri::Tay && !z.loai.la_cat() && dong(ui, None, "Nhân bản vùng", "", true).clicked() {
                    if !self.bo.nhan_ban(c, kich, dpi) {
                        self.bao("Không nhân bản được (PDF chưa đọc được hoặc đã đủ số vùng)");
                    }
                    ui.close();
                }
            }
            vach_menu(ui);
            if dong(ui, None, "Hoàn tác", "Ctrl+Z", self.bo.co_hoan_tac()).clicked() {
                self.hoan_tac_chinh();
                ui.close();
            }
            let chu = if ve.len() > 1 { format!("Xoá vùng ({})", ve.len()) } else { "Xoá vùng".to_string() };
            if dong(ui, None, &chu, "Delete", !ve.is_empty()).clicked() {
                let n = self.bo.xoa(&ve);
                self.bao(format!("Đã xoá {n} vùng · Ctrl+Z để hoàn tác"));
                ui.close();
            }
        }
    }
}

/// Kiểu chung của menu chuột phải (cả menu con): như menu egui, viền `#d5d8dc` bo 4, bóng 0 6 18.
fn kieu_menu(s: &mut egui::Style) {
    egui::containers::menu::menu_style(s);
    s.spacing.menu_margin = egui::Margin { left: 0, right: 0, top: 4, bottom: 4 };
    s.visuals.menu_corner_radius = egui::CornerRadius::same(4);
    s.visuals.popup_shadow = egui::Shadow { offset: [0, 6], blur: 18, spread: 0, color: Color32::from_black_alpha(46) };
    s.visuals.window_stroke = Stroke::new(1.0, MN_VIEN);
    s.visuals.window_fill = Color32::WHITE;
}

fn khung_menu() -> egui::Frame {
    let mut s = egui::Style::default();
    kieu_menu(&mut s);
    egui::Frame::menu(&s)
}

/// Tiêu đề menu: 11 px `#8a8f96`, đệm 4 14 2.
fn tieu_de_menu(ui: &mut egui::Ui, chu: &str) {
    let g = ui.painter().layout_no_wrap(chu.to_string(), font(11.0), MN_MO);
    let can = g.size().x + 28.0;
    let rong = if ui.is_sizing_pass() { can } else { can.max(ui.available_width()) };
    let (o, _) = ui.allocate_exact_size(egui::vec2(rong, g.size().y + 6.0), Sense::hover());
    ui.painter().galley(egui::pos2(o.left() + 14.0, o.top() + 4.0), g, MN_MO);
}

/// Vạch ngăn 1 px `#eceef1`, lề trên dưới 4.
fn vach_menu(ui: &mut egui::Ui) {
    let rong = if ui.is_sizing_pass() { 0.0 } else { ui.available_width() };
    let (o, _) = ui.allocate_exact_size(egui::vec2(rong, 9.0), Sense::hover());
    ui.painter().rect_filled(Rect::from_min_size(egui::pos2(o.left(), o.top() + 4.0), egui::vec2(o.width(), 1.0)), 0.0, MN_VACH);
}

/// Một dòng menu: đệm 6 14, [biểu tượng 16] cách 10, chữ (đoạn `true` = đậm), phím tắt `#8a8f96` 12 px ở cột phải
/// (hoặc mũi ▸ của menu con). Rê: nền `#eef3fb`; tắt: chữ `#a3a8ae`.
fn dong_menu(ui: &mut egui::Ui, bt: Option<IconMenu>, doan: &[(&str, bool)], phim: &str, mui: bool, duoc: bool, mau: Color32) -> egui::Response {
    let mau = if duoc { mau } else { MN_TAT };
    let mut job = egui::text::LayoutJob::default();
    // Mỗi đoạn sau là 1 phần tử flex riêng của `.dit` (cách 10), đoạn đậm mở đầu bằng khoảng trắng không ngắt (`<b>&nbsp;`)
    for (i, (chu, dam)) in doan.iter().enumerate() {
        let chu = if i > 0 && *dam { format!("\u{a0}{chu}") } else { chu.to_string() };
        job.append(&chu, if i > 0 { 10.0 } else { 0.0 }, egui::TextFormat { font_id: if *dam { super::widget::font(tk::CHU_CO) } else { font(tk::CHU_CO) }, color: mau, ..Default::default() });
    }
    let chu: String = doan.iter().map(|x| x.0).collect();
    let g = ui.painter().layout_job(job);
    // Cột phải: phím tắt, hoặc "▸" của menu con — chữ 12 px #8a8f96 (cả khi dòng tắt), cách chữ ít nhất 18
    let phim = if mui { "▸" } else { phim };
    let gk = (!phim.is_empty()).then(|| ui.painter().layout_no_wrap(phim.to_string(), font(12.0), MN_MO));
    let rong_k = gk.as_ref().map_or(0.0, |k| 18.0 + k.size().x);
    let rong_ic = if bt.is_some() { 26.0 } else { 0.0 };
    let can = 14.0 + rong_ic + g.size().x + rong_k + 14.0;
    // Lượt đo cỡ: chỉ chiếm đúng phần cần, menu lấy bề rộng theo dòng dài nhất; lượt vẽ: hết bề rộng menu
    let rong = if ui.is_sizing_pass() { can } else { can.max(ui.available_width()) };
    let (o, ph) = ui.allocate_exact_size(egui::vec2(rong, tk::kh(MN_CAO_DONG)), if duoc { Sense::click() } else { Sense::hover() });
    let p = ui.painter();
    if duoc && (ph.hovered() || ph.has_focus()) {
        p.rect_filled(o, 0.0, MN_RE);
    }
    let mut x = o.left() + 14.0;
    // Cột biểu tượng `.mic` giữ màu #4b5563 cả khi dòng tắt (như prototype)
    match bt {
        Some(IconMenu::Chu(c)) => {
            ui.painter().text(egui::pos2(x + 8.0, o.center().y), egui::Align2::CENTER_CENTER, c, font(14.0), MN_ICON);
        }
        // Icon crop 14 px nét 1,8, lệch xuống 1 px (`vertical-align:-1px`)
        Some(IconMenu::Svg(k)) => super::icon_svg::ve(ui, Rect::from_center_size(egui::pos2(x + 8.0, o.center().y + 1.0), egui::vec2(14.0, 14.0)), k, Some(MN_ICON)),
        None => {}
    }
    if bt.is_some() {
        x += rong_ic;
    }
    let p = ui.painter();
    p.galley(egui::pos2(x, o.center().y - g.size().y / 2.0), g, mau);
    if let Some(k) = gk {
        p.galley(egui::pos2(o.right() - 14.0 - k.size().x, o.center().y - k.size().y / 2.0), k, MN_MO);
    }
    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, duoc, &chu));
    if duoc {
        ph.on_hover_cursor(egui::CursorIcon::Default)
    } else {
        ph
    }
}

fn dong(ui: &mut egui::Ui, bt: Option<IconMenu>, chu: &str, phim: &str, duoc: bool) -> egui::Response {
    dong_menu(ui, bt, &[(chu, false)], phim, false, duoc, TV_CHU)
}

/// Dòng mở menu con (mũi ▸ ở cột phải).
fn dong_con(ui: &mut egui::Ui, bt: Option<IconMenu>, doan: &[(&str, bool)]) -> egui::Response {
    dong_menu(ui, bt, doan, "", true, true, TV_CHU)
}

/// Dòng chọn một trong nhiều của menu con: dòng đang chọn "✓ …" đậm xanh `#1f5fbf`.
fn dong_chon(ui: &mut egui::Ui, ten: &str, dang: bool) -> egui::Response {
    if dang {
        dong_menu(ui, None, &[(&format!("✓ {ten}"), true)], "", false, true, MN_HIEN)
    } else {
        dong_menu(ui, None, &[(ten, false)], "", false, true, TV_CHU)
    }
}

/// Tên phạm vi trang của thanh công cụ (menu "Áp cho").
fn ten_loc(l: LocTrang) -> &'static str {
    match l {
        LocTrang::TatCa => "mọi trang",
        LocTrang::Le => "trang lẻ",
        LocTrang::Chan => "trang chẵn",
        LocTrang::TrangChon | LocTrang::VoDoi => "trang chọn",
    }
}

/// Phạm vi chung `ap` (Mọi / Lẻ / Chẵn) nằm trong phạm vi chung `pv`.
fn trong_pham_vi(ap: ApTrang, pv: ApTrang) -> bool {
    pv == ApTrang::TatCa || ap == pv
}
