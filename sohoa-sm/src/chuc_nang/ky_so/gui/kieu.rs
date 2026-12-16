//! Màu, cỡ và widget vẽ tay dùng chung cho màn Ký số, theo prototype đã chốt: nền trang xám nhạt, các vùng là tấm
//! trắng bo 16 px, nút dạng viên, ô nhập bo 6 px, chữ #151515, nhấn xanh #0066cc. Chủ đề Cổ điển dùng cùng bố cục
//! nhưng phẳng: không khe giữa các vùng, góc 3 px, kẻ mảnh, nhấn xanh #2563eb; bảng màu ở nhóm `CD_*`.

use eframe::egui::{self, Color32, FontId, Rect, Response, RichText, Sense, Stroke, StrokeKind, Ui};

use crate::giao_dien::{chu_de, icon_svg};

pub(super) const XANH: Color32 = Color32::from_rgb(0x00, 0x66, 0xCC);
pub(super) const XANH_DAM: Color32 = Color32::from_rgb(0x00, 0x40, 0x80);
pub(super) const XANH_CHU: Color32 = Color32::from_rgb(0x00, 0x66, 0xCC);
pub(super) const XANH_NHAT: Color32 = Color32::from_rgb(0xE0, 0xF0, 0xFF);
pub(super) const CHU: Color32 = Color32::from_rgb(0x15, 0x15, 0x15);
pub(super) const CHU_VUA: Color32 = Color32::from_rgb(0x4D, 0x4D, 0x4D);
pub(super) const CHU_PHU: Color32 = Color32::from_rgb(0x6A, 0x6E, 0x73);
pub(super) const CHU_MO: Color32 = Color32::from_rgb(0x8A, 0x8D, 0x90);
pub(super) const VIEN: Color32 = Color32::from_rgb(0xC7, 0xC7, 0xC7);
pub(super) const VIEN_KHUNG: Color32 = Color32::from_rgb(0xE0, 0xE0, 0xE0);
pub(super) const VIEN_NHAT: Color32 = Color32::from_rgb(0xEC, 0xEC, 0xEC);
/// Nền trang giữa các tấm.
pub(super) const NEN: Color32 = Color32::from_rgb(0xF2, 0xF2, 0xF2);
pub(super) const NEN_NUT: Color32 = Color32::WHITE;
pub(super) const NEN_DAY: Color32 = Color32::WHITE;
pub(super) const NEN_DS_TIEU_DE: Color32 = Color32::from_rgb(0xF5, 0xF5, 0xF5);
pub(super) const NEN_XEM: Color32 = Color32::from_rgb(0xE8, 0xE8, 0xE8);
pub(super) const NEN_DONG_CHON: Color32 = XANH_NHAT;
pub(super) const NEN_DONG_RE: Color32 = Color32::from_rgb(0xF2, 0xF2, 0xF2);
pub(super) const DO: Color32 = Color32::from_rgb(0xC9, 0x19, 0x0B);
pub(super) const DO_DAM: Color32 = Color32::from_rgb(0x7D, 0x10, 0x07);
pub(super) const DO_NEN: Color32 = Color32::from_rgb(0xFA, 0xEA, 0xE8);
pub(super) const DO_VIEN: Color32 = Color32::from_rgb(0xF0, 0xB4, 0xAE);
pub(super) const XANH_LA: Color32 = Color32::from_rgb(0x3E, 0x86, 0x35);
pub(super) const CAM: Color32 = Color32::from_rgb(0xF0, 0xAB, 0x00);
pub(super) const CAM_CHU: Color32 = Color32::from_rgb(0x79, 0x56, 0x00);
pub(super) const VANG_NEN: Color32 = Color32::from_rgb(0xFD, 0xF7, 0xE7);
pub(super) const VANG_VIEN: Color32 = Color32::from_rgb(0xF4, 0xDC, 0x9A);
pub(super) const VANG_THU_MUC: Color32 = XANH;

// ---- Chủ đề Cổ điển ----
/// Đường kẻ giữa các vùng, kẻ mảnh trong cột, viền ô nhập và nút.
pub(super) const CD_VIEN: Color32 = Color32::from_rgb(0xDC, 0xDF, 0xE3);
pub(super) const CD_VIEN_NHAT: Color32 = Color32::from_rgb(0xEC, 0xEE, 0xF1);
pub(super) const CD_VIEN_O: Color32 = Color32::from_rgb(0xCF, 0xD4, 0xDA);
pub(super) const CD_VIEN_O_RE: Color32 = Color32::from_rgb(0x9A, 0xA0, 0xA8);
/// Nhấn xanh dương: tab chọn, ô tích, nút Ký số.
pub(super) const CD_XANH: Color32 = Color32::from_rgb(0x25, 0x63, 0xEB);
pub(super) const CD_XANH_DAM: Color32 = Color32::from_rgb(0x1D, 0x4E, 0xD8);
/// Dòng file đang chọn.
pub(super) const CD_CHON: Color32 = Color32::from_rgb(0xDB, 0xE9, 0xF9);
/// Dải tab, dải đầu mỗi khung ở cột phải, nền khi rê.
pub(super) const CD_NEN_DAI: Color32 = Color32::from_rgb(0xF3, 0xF4, 0xF6);
/// Hàng tên cột, khối Lọc chữ ký, đầu cột trang thu nhỏ.
pub(super) const CD_NEN_CAO: Color32 = Color32::from_rgb(0xFA, 0xFB, 0xFC);
pub(super) const CD_NEN_XEM: Color32 = Color32::from_rgb(0xE4, 0xE6, 0xEA);
pub(super) const CD_NEN_DUOI: Color32 = Color32::from_rgb(0xF7, 0xF8, 0xF9);
pub(super) const CD_CHU: Color32 = Color32::from_rgb(0x1F, 0x23, 0x28);

/// Chủ đề đang vẽ là Cổ điển; đặt mỗi khung hình ở đầu màn Ký số (`dat_co_dien`), các hàm vẽ đọc lại.
/// Khi chạy test, mỗi test (một luồng) có bản riêng để các test Ký số song song ở hai mẫu giao diện không lệch nhau.
#[cfg(not(test))]
static CO_DIEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
#[cfg(test)]
thread_local! {
    static CO_DIEN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

pub(super) fn dat_co_dien(bat: bool) {
    #[cfg(not(test))]
    CO_DIEN.store(bat, std::sync::atomic::Ordering::Relaxed);
    #[cfg(test)]
    CO_DIEN.with(|c| c.set(bat));
}

pub(super) fn co_dien() -> bool {
    #[cfg(not(test))]
    return CO_DIEN.load(std::sync::atomic::Ordering::Relaxed);
    #[cfg(test)]
    return CO_DIEN.with(std::cell::Cell::get);
}

/// Khoảng hở giữa các tấm (Cổ điển: các vùng liền nhau, chỉ kẻ mảnh).
pub(super) fn ho() -> f32 {
    if co_dien() { 0.0 } else { HO }
}

/// Bán kính góc tấm (Cổ điển: vuông).
pub(super) fn bo_tam() -> f32 {
    if co_dien() { 0.0 } else { chu_de::bo_tam() }
}

/// Bán kính góc nút cao `cao`: viên thuốc, hoặc 3 ở Cổ điển.
pub(super) fn bo_nut(cao: f32) -> f32 {
    if co_dien() { 3.0 } else { cao / 2.0 }
}

/// Màu nhấn của chủ đề (tab chọn, ô tích, nút chính).
pub(super) fn nhan() -> Color32 {
    if co_dien() { CD_XANH } else { XANH }
}

/// Đường kẻ giữa các vùng.
pub(super) fn vien_khung() -> Color32 {
    if co_dien() { CD_VIEN } else { VIEN_KHUNG }
}

/// Viền ô nhập, ô chọn và nút.
pub(super) fn vien_o() -> Color32 {
    if co_dien() { CD_VIEN_O } else { VIEN }
}

/// Nền vùng xem trang.
pub(super) fn nen_xem() -> Color32 {
    if co_dien() { CD_NEN_XEM } else { NEN_XEM }
}

/// Nền khi rê chuột trên nút tròn / ô nhỏ.
pub(super) fn nen_re() -> Color32 {
    if co_dien() { CD_NEN_DAI } else { NEN }
}

/// Màu chữ chính của chủ đề.
pub(super) fn chu() -> Color32 {
    if co_dien() { CD_CHU } else { CHU }
}

/// Bán kính góc nhỏ: `rh` ở Red Hat, `cd` ở Cổ điển.
pub(super) fn goc(rh: u8, cd: u8) -> u8 {
    if co_dien() { cd } else { rh }
}

/// Nền dòng / nhãn đang chọn.
pub(super) fn nen_chon() -> Color32 {
    if co_dien() { CD_CHON } else { XANH_NHAT }
}

/// Đường kẻ mảnh trong hộp thoại.
pub(super) fn vien_nhat() -> Color32 {
    if co_dien() { CD_VIEN_NHAT } else { crate::giao_dien::chu_de::VIEN_NHAT }
}

/// Khoảng hở giữa các tấm và bán kính góc tấm.
pub(super) const HO: f32 = 4.0;
const CAO_CONG_CU: f32 = 54.0;
const CAO_DUOI: f32 = 44.0;
pub(super) const RONG_DS: f32 = 308.0;
pub(super) const RONG_DS_GON: f32 = 48.0;
pub(super) const RONG_PHAI: f32 = 344.0;
pub(super) const RONG_NHO: f32 = 124.0;
/// Chiều cao nút và ô nhập (theo cỡ Vừa).
const CAO_NUT: f32 = 32.0;

/// Chiều cao thanh vào, thanh công cụ, thanh đáy, nút và ô nhập: đổi chậm hơn chữ theo cỡ chữ giao diện.
pub(super) fn cao_vao() -> f32 {
    chu_de::khung(36.0)
}
pub(super) fn cao_cong_cu() -> f32 {
    chu_de::khung(if co_dien() { 34.0 } else { CAO_CONG_CU })
}
pub(super) fn cao_duoi() -> f32 {
    chu_de::khung(if co_dien() { 40.0 } else { CAO_DUOI })
}
pub(super) fn cao_nut() -> f32 {
    chu_de::khung(if co_dien() { 26.0 } else { CAO_NUT })
}

/// Cột phải theo bề rộng vùng làm việc: đủ rộng ở cửa sổ lớn, thu lại (không dưới 300) ở cửa sổ nhỏ.
pub(super) fn rong_phai(tong: f32) -> f32 {
    (tong * 0.3).clamp(300.0, RONG_PHAI)
}

/// Bề rộng cột danh sách bên trái theo bề rộng vùng làm việc.
pub(super) fn rong_ds(tong: f32) -> f32 {
    (tong * 0.24).clamp(220.0, RONG_DS)
}

/// Tấm trắng bo góc làm nền một vùng.
pub(super) fn tam(ui: &Ui, r: Rect) {
    ui.painter().rect_filled(r, bo_tam(), Color32::WHITE);
}

/// Tô màu `nen` lên phần ngoài cung tròn ở các góc `goc` (nw, ne, sw, se) của `r`: nội dung vẽ vuông bên trong tấm
/// trông như được cắt theo góc bo.
pub(super) fn che_goc(ui: &Ui, r: Rect, ban_kinh: f32, nen: Color32, goc: [bool; 4]) {
    if ban_kinh <= 0.0 {
        return;
    }
    let cac = [(r.left_top(), 1.0, 1.0), (r.right_top(), -1.0, 1.0), (r.left_bottom(), 1.0, -1.0), (r.right_bottom(), -1.0, -1.0)];
    for (k, (dinh, sx, sy)) in cac.into_iter().enumerate() {
        if !goc[k] {
            continue;
        }
        let tam = dinh + egui::vec2(sx * ban_kinh, sy * ban_kinh);
        let mut luoi = egui::Mesh::default();
        luoi.colored_vertex(dinh, nen);
        const N: u32 = 10;
        for i in 0..=N {
            let a = std::f32::consts::FRAC_PI_2 * i as f32 / N as f32;
            luoi.colored_vertex(tam - egui::vec2(sx * ban_kinh * a.cos(), sy * ban_kinh * a.sin()), nen);
        }
        for i in 1..=N {
            luoi.add_triangle(0, i, i + 1);
        }
        ui.painter().add(egui::Shape::mesh(luoi));
    }
}

/// Phông chữ giao diện: `co` theo cỡ Vừa, tự nhân tỉ lệ cỡ chữ đã chọn.
pub(super) fn font(co: f32, dam: bool) -> FontId {
    crate::chuc_nang::xoa_ghim::gui::font_ks(co, dam)
}

/// Phông cùng họ nhưng cỡ `co` giữ nguyên, KHÔNG đổi theo cỡ chữ giao diện: dùng cho chữ của dấu chữ ký vẽ trên
/// trang PDF và bản xem trước dấu, vì chúng mô phỏng kích thước thật trên giấy (`font_ks` tự nhân tỉ lệ nên chia
/// ngược ở đây).
pub(super) fn font_goc(co: f32, dam: bool) -> FontId {
    crate::chuc_nang::xoa_ghim::gui::font_ks(co / chu_de::he_so_co(), dam)
}

/// Kiểu chữ, ô nhập và ô chọn của màn (con thừa hưởng).
pub(super) fn ap_kieu(ui: &mut Ui) {
    let s = ui.style_mut();
    s.text_styles.insert(egui::TextStyle::Body, font(13.5, false));
    s.text_styles.insert(egui::TextStyle::Button, font(13.5, false));
    s.text_styles.insert(egui::TextStyle::Small, font(12.0, false));
    s.interaction.selectable_labels = false;
    s.spacing.interact_size.y = cao_nut();
    s.spacing.button_padding = egui::vec2(10.0, 5.0);
    // Thanh cuộn mảnh nổi trên nội dung; rê chuột vào chỉ dày lên chút và đổi sang xanh nhạt
    s.spacing.scroll = egui::style::ScrollStyle {
        bar_width: 7.0,
        floating_width: 4.0,
        floating_allocated_width: 0.0,
        handle_min_length: 28.0,
        bar_inner_margin: 2.0,
        bar_outer_margin: 0.0,
        dormant_background_opacity: 0.0,
        active_background_opacity: 0.0,
        interact_background_opacity: 0.0,
        dormant_handle_opacity: 0.7,
        active_handle_opacity: 1.0,
        interact_handle_opacity: 1.0,
        ..egui::style::ScrollStyle::thin()
    };
    let v = &mut s.visuals;
    // Vùng bôi đen trong ô nhập và mục đang chọn trong danh sách: nền xanh nhạt, chữ vẫn đậm màu để đọc rõ
    v.selection.bg_fill = Color32::from_rgb(0xBF, 0xDD, 0xF9);
    v.selection.stroke = Stroke::new(1.0, XANH_DAM);
    v.extreme_bg_color = Color32::WHITE;
    let cd = co_dien();
    for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open, &mut v.widgets.noninteractive] {
        w.corner_radius = egui::CornerRadius::same(if cd { 3 } else { 6 });
    }
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, vien_o());
    v.widgets.inactive.weak_bg_fill = Color32::WHITE;
    // `bg_fill` là màu tay nắm thanh cuộn: xám nhạt khi nghỉ, xanh nhạt khi rê / kéo
    v.widgets.inactive.bg_fill = Color32::from_rgb(0xD5, 0xD8, 0xDC);
    v.widgets.hovered.bg_fill = Color32::from_rgb(0xA9, 0xD3, 0xF5);
    v.widgets.active.bg_fill = Color32::from_rgb(0x73, 0xBC, 0xF7);
    v.widgets.hovered.weak_bg_fill = Color32::WHITE;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, Color32::from_rgb(0x70, 0x70, 0x70));
    v.widgets.open.weak_bg_fill = Color32::WHITE;
    v.widgets.open.bg_stroke = Stroke::new(1.0, nhan());
    v.widgets.active.bg_stroke = Stroke::new(1.0, nhan());
    if cd {
        v.selection.bg_fill = CD_CHON;
        v.selection.stroke = Stroke::new(1.0, CD_XANH_DAM);
        v.widgets.hovered.bg_stroke = Stroke::new(1.0, CD_VIEN_O_RE);
    }
    let chu = if cd { CD_CHU } else { CHU };
    v.widgets.inactive.fg_stroke.color = chu;
    v.widgets.noninteractive.fg_stroke.color = chu;
}

/// Kiểu nút.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum KieuNut {
    /// Nền trắng, viền và chữ xanh.
    Thuong,
    /// Nền xanh, chữ trắng.
    Chinh,
    /// Viền đỏ, chữ đỏ (Dừng).
    Do,
    /// Viền xám đậm, chữ đen (Reset).
    Toi,
}

/// Nút viên chữ (+ icon) cao [`cao_nut`]; `bat` = false thì mờ, không bấm được.
pub(super) fn nut(ui: &mut Ui, icon: Option<&str>, chu: &str, kieu: KieuNut, bat: bool) -> Response {
    nut_day_du(ui, icon.map(|i| (i, None)), chu, kieu, bat, None)
}

/// Nút có icon màu riêng.
pub(super) fn nut_mau(ui: &mut Ui, icon: &str, mau_icon: Color32, chu: &str) -> Response {
    nut_day_du(ui, Some((icon, Some(mau_icon))), chu, KieuNut::Thuong, true, None)
}

/// Nút viên rộng đúng `rong` (chữ + icon căn giữa).
pub(super) fn nut_rong(ui: &mut Ui, icon: Option<&str>, chu: &str, kieu: KieuNut, bat: bool, rong: f32) -> Response {
    nut_day_du(ui, icon.map(|i| (i, None)), chu, kieu, bat, Some(rong))
}

/// Bề rộng của `nut` với chữ và icon đã cho.
pub(super) fn rong_nut(ui: &Ui, co_icon: bool, chu: &str) -> f32 {
    16.0 + if co_icon { 21.0 } else { 0.0 } + ui.painter().layout_no_wrap(chu.to_owned(), font(13.5, false), CHU).size().x + 16.0
}

fn nut_day_du(ui: &mut Ui, icon: Option<(&str, Option<Color32>)>, chu: &str, kieu: KieuNut, bat: bool, rong_co_dinh: Option<f32>) -> Response {
    let cao = cao_nut();
    let cd = co_dien();
    let (nen, vien, mau_chu) = match kieu {
        // Cổ điển: nút thường và nút tối đều trắng, viền mảnh xám, chữ đen; chỉ nút chính xanh dương
        KieuNut::Thuong | KieuNut::Toi if cd => (Color32::WHITE, CD_VIEN_O, CD_CHU),
        KieuNut::Chinh if cd => (CD_XANH, CD_XANH_DAM, Color32::WHITE),
        KieuNut::Thuong => (Color32::WHITE, XANH, XANH),
        KieuNut::Chinh => (XANH, XANH, Color32::WHITE),
        KieuNut::Do => (Color32::WHITE, DO, DO),
        KieuNut::Toi => (Color32::WHITE, CHU_VUA, CHU),
    };
    let (nen, vien, mau_chu) = if bat { (nen, vien, mau_chu) } else { (Color32::from_rgb(0xD2, 0xD2, 0xD2), Color32::from_rgb(0xD2, 0xD2, 0xD2), CHU_PHU) };
    let (nen, vien) = if bat || kieu == KieuNut::Chinh { (nen, vien) } else { (NEN, VIEN) };
    let g = ui.painter().layout_no_wrap(chu.to_owned(), font(13.5, false), mau_chu);
    let w_icon = if icon.is_some() { 14.0 + 7.0 } else { 0.0 };
    let w_trong = w_icon + g.size().x;
    let rong = rong_co_dinh.unwrap_or(16.0 + w_trong + 16.0);
    let (r, ph) = ui.allocate_exact_size(egui::vec2(rong, cao), if bat { Sense::click() } else { Sense::hover() });
    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, bat, chu));
    let re = bat && ph.hovered();
    let nen = match (kieu, re) {
        (KieuNut::Chinh, true) if cd => CD_XANH_DAM,
        (KieuNut::Thuong | KieuNut::Toi, true) if cd => CD_NEN_DAI,
        (KieuNut::Chinh, true) => XANH_DAM,
        (KieuNut::Thuong, true) => XANH_NHAT,
        (KieuNut::Do, true) => DO_NEN,
        (KieuNut::Toi, true) => NEN,
        _ => nen,
    };
    let bo = bo_nut(cao);
    let vien = if cd && re && matches!(kieu, KieuNut::Thuong | KieuNut::Toi) { CD_VIEN_O_RE } else { vien };
    ui.painter().rect(r, bo, nen, Stroke::new(1.0, vien), StrokeKind::Inside);
    let mut x = r.center().x - w_trong / 2.0;
    if let Some((ic, mau_ic)) = icon {
        icon_svg::ve_net(ui, Rect::from_center_size(egui::pos2(x + 7.0, r.center().y), egui::vec2(14.0, 14.0)), ic, Some(if bat { mau_ic.unwrap_or(mau_chu) } else { mau_chu }), 1.6);
        x += w_icon;
    }
    let tam = r.center().y - g.size().y / 2.0;
    ui.painter().galley(egui::pos2(x, tam), g, mau_chu);
    if ph.has_focus() {
        ui.painter().rect_stroke(r, bo, Stroke::new(2.0, nhan()), StrokeKind::Inside);
    }
    if bat {
        ph.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        ph
    }
}

/// Liên kết chữ (xanh, gạch chân khi rê), có thể đổi màu (vd. "Xoá PIN đã lưu" đỏ).
pub(super) fn link(ui: &mut Ui, chu: &str, mau: Color32) -> Response {
    let g = ui.painter().layout_no_wrap(chu.to_owned(), font(13.5, false), mau);
    let (r, ph) = ui.allocate_exact_size(egui::vec2(g.size().x, chu_de::khung(18.0)), Sense::click());
    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, chu));
    let y = r.center().y - g.size().y / 2.0;
    let rong = g.size().x;
    ui.painter().galley(egui::pos2(r.left(), y), g, mau);
    if ph.hovered() {
        ui.painter().hline(egui::Rangef::new(r.left(), r.left() + rong), r.center().y + chu_de::khung(7.0), Stroke::new(1.0, mau));
    }
    ph.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Ô tick 14 px: bật = nền xanh + dấu ✓; chỉ vẽ ô (chữ do nơi gọi vẽ). `ten` cho accesskit.
pub(super) fn o_tick(ui: &mut Ui, r: Rect, bat: bool, mo: bool) {
    let p = ui.painter();
    let o = Rect::from_center_size(r.center(), egui::vec2(14.0, 14.0));
    let a = if mo { 0.45 } else { 1.0 };
    if bat {
        p.rect_filled(o, 2.0, nhan().gamma_multiply(a));
        let d = |x: f32, y: f32| o.min + egui::vec2(x, y);
        p.add(egui::Shape::line(vec![d(3.2, 7.2), d(5.9, 9.9), d(10.8, 4.0)], Stroke::new(1.8, Color32::WHITE)));
    } else {
        p.rect(o, 2.0, Color32::WHITE, Stroke::new(1.0, Color32::from_rgb(0x76, 0x76, 0x76).gamma_multiply(a)), StrokeKind::Inside);
    }
}

/// Dòng "ô tick + chữ" bấm được (cỡ 12,5).
pub(super) fn tick_chu(ui: &mut Ui, bat: &mut bool, chu: &str) -> Response {
    let g = ui.painter().layout_no_wrap(chu.to_owned(), font(13.5, false), CHU);
    let (r, mut ph) = ui.allocate_exact_size(egui::vec2(14.0 + 6.0 + g.size().x, chu_de::khung(20.0)), Sense::click());
    if ph.clicked() {
        *bat = !*bat;
        ph.mark_changed();
    }
    let gia_tri = *bat;
    ph.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, gia_tri, chu));
    o_tick(ui, Rect::from_min_size(r.min, egui::vec2(14.0, r.height())), gia_tri, false);
    ui.painter().galley(egui::pos2(r.left() + 20.0, r.center().y - g.size().y / 2.0), g, CHU);
    ph.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Ô nhập một dòng cao [`cao_nut`], chữ 13,5.
pub(super) fn o_nhap(s: &mut String) -> egui::TextEdit<'_> {
    egui::TextEdit::singleline(s).font(font(13.5, false)).margin(egui::Margin::symmetric(8, 6)).min_size(egui::vec2(0.0, cao_nut())).align(egui::Align2::LEFT_CENTER)
}

/// Ô nhập số rộng `rong`, bo góc: gõ trực tiếp (nền luôn trắng, chỉ viền đổi xanh khi đang gõ). Bấm vào ô thì hai
/// nút nhỏ ▲ ▼ hiện ở mép phải để tăng / giảm mỗi lần `buoc`; bấm ra ngoài thì ẩn. Giá trị luôn nằm trong `khoang`,
/// hiện tối đa `le` chữ số lẻ. Trả `true` khi đổi.
#[allow(clippy::too_many_arguments)]
pub(super) fn o_so(ui: &mut Ui, id: &str, v: &mut f64, khoang: std::ops::RangeInclusive<f64>, buoc: f64, le: usize, rong: f32, ten: &str) -> bool {
    o_so_don_vi(ui, id, v, khoang, buoc, le, rong, ten, "")
}

/// Như [`o_so`], kèm đơn vị `don_vi` (ví dụ "pt") đứng ngay sau số; cả cụm "số đơn vị" nằm giữa ô. Bấm chỗ nào
/// trong ô cũng vào gõ số.
#[allow(clippy::too_many_arguments)]
pub(super) fn o_so_don_vi(ui: &mut Ui, id: &str, v: &mut f64, khoang: std::ops::RangeInclusive<f64>, buoc: f64, le: usize, rong: f32, ten: &str, don_vi: &str) -> bool {
    let bo: f32 = if co_dien() { 3.0 } else { 8.0 };
    let id = ui.make_persistent_id(("ks_o_so", id));
    let (id_chu, id_mo) = (id.with("chu"), id.with("mo"));
    let gon = |x: f64| {
        let s = format!("{x:.le$}");
        if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_owned() } else { s }
    };
    let truoc = *v;
    let (r, _) = ui.allocate_exact_size(egui::vec2(rong, cao_nut() - 2.0), Sense::hover());
    // Ô đang "mở" (hiện nút tăng giảm): đang có tiêu điểm, hoặc vừa mất tiêu điểm vì con trỏ bấm vào chính các nút
    // của ô (con trỏ vẫn nằm trong ô)
    let dang_go = ui.ctx().memory(|m| m.has_focus(id_chu));
    let mo = dang_go || (ui.data(|d| d.get_temp::<bool>(id_mo)).unwrap_or(false) && ui.rect_contains_pointer(r));
    ui.data_mut(|d| d.insert_temp(id_mo, mo));
    // Chuỗi đang gõ giữ riêng trong lúc ô có tiêu điểm, để gõ dở ("1", "12.") không bị sửa ngược lại
    let mut chu = ui.data(|d| d.get_temp::<String>(id)).unwrap_or_else(|| gon(*v));
    // Nền và viền vẽ trước. Ô chữ nằm trong một vùng con, để bố cục của dòng chỉ tính đúng khung `r` đã cấp: các
    // phần đứng sau (chữ "pt", ô kế tiếp) không bị xô đè lên ô.
    ui.painter().rect(r, bo, Color32::WHITE, Stroke::new(1.0, if dang_go { nhan() } else { vien_o() }), StrokeKind::Inside);
    // Vùng của ô chữ cao đúng một dòng chữ và đặt chính giữa khung theo chiều dọc: chữ số luôn nằm giữa ô
    let cao_dong = ui.fonts_mut(|f| f.row_height(&font(13.5, false)));
    let mut o_chu = Rect::from_min_max(egui::pos2(r.left() + 9.0, r.center().y - cao_dong / 2.0), egui::pos2(r.right() - if mo { 20.0 } else { 9.0 }, r.center().y + cao_dong / 2.0));
    if !don_vi.is_empty() {
        // Bấm vào phần trống của ô cũng vào gõ (ô chữ chỉ rộng bằng con số)
        if ui.interact(r, id.with("o"), Sense::click()).on_hover_cursor(egui::CursorIcon::Text).clicked() {
            ui.ctx().memory_mut(|m| m.request_focus(id_chu));
        }
        let do_rong = |s: &str| ui.painter().layout_no_wrap(s.to_owned(), font(13.5, false), CHU).size().x;
        let (rong_so, rong_dv, cach) = (do_rong(&chu).max(8.0) + 2.0, do_rong(don_vi), 4.0);
        let trai = (o_chu.center().x - (rong_so + cach + rong_dv) / 2.0).max(o_chu.left());
        o_chu = Rect::from_min_max(egui::pos2(trai, o_chu.top()), egui::pos2((trai + rong_so).min(o_chu.right()), o_chu.bottom()));
        ui.painter().text(egui::pos2(o_chu.right() + cach, r.center().y), egui::Align2::LEFT_CENTER, don_vi, font(13.5, false), CHU_PHU);
    }
    let mut con = ui.new_child(egui::UiBuilder::new().max_rect(o_chu).layout(egui::Layout::top_down(egui::Align::Min)));
    con.spacing_mut().interact_size.y = 0.0;
    let ph = con.add(egui::TextEdit::singleline(&mut chu).id(id_chu).frame(egui::Frame::NONE).font(font(13.5, false)).margin(egui::Margin::ZERO).desired_width(o_chu.width()));
    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::SpinButton, true, ten));
    if ph.has_focus() {
        if let Ok(x) = chu.trim().replace(',', ".").parse::<f64>() {
            if x.is_finite() && khoang.contains(&x) {
                *v = x;
            }
        }
        ui.data_mut(|d| d.insert_temp(id, chu));
    } else {
        ui.data_mut(|d| d.remove::<String>(id));
    }
    if mo {
        let cot = Rect::from_min_max(egui::pos2(r.right() - 19.0, r.top() + 3.0), egui::pos2(r.right() - 3.0, r.bottom() - 3.0));
        for (len, o) in [(true, Rect::from_min_max(cot.min, egui::pos2(cot.right(), cot.center().y))), (false, Rect::from_min_max(egui::pos2(cot.left(), cot.center().y), cot.max))] {
            let nut = ui.interact(o, id.with(("nut", len)), Sense::click());
            nut.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{ten}: {}", if len { "tăng" } else { "giảm" })));
            if nut.hovered() {
                ui.painter().rect_filled(o, 4.0, XANH_NHAT);
            }
            let (c, d) = (o.center(), if len { -1.0 } else { 1.0 });
            ui.painter().add(egui::Shape::convex_polygon(vec![egui::pos2(c.x - 3.5, c.y - 2.0 * d), egui::pos2(c.x + 3.5, c.y - 2.0 * d), egui::pos2(c.x, c.y + 2.5 * d)], if nut.hovered() { XANH } else { CHU_VUA }, Stroke::NONE));
            if nut.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                *v = (*v + if len { buoc } else { -buoc }).clamp(*khoang.start(), *khoang.end());
                // Giữ ô ở trạng thái đang gõ để bấm tiếp được, và hiện ngay giá trị mới
                ui.data_mut(|d| d.remove::<String>(id));
                ui.ctx().memory_mut(|m| m.request_focus(id_chu));
            }
        }
    }
    (*v - truoc).abs() > 1e-9
}

/// Một phần của cột phải: tiêu đề (tên · phần phải) rồi nội dung, kẻ ngang ở đáy. `icon` giữ cho nơi gọi cũ.
pub(super) fn the(ui: &mut Ui, _icon: &str, tieu_de: &str, phai: impl FnOnce(&mut Ui), noi_dung: impl FnOnce(&mut Ui)) {
    if co_dien() {
        the_co_dien(ui, tieu_de, phai, noi_dung);
        return;
    }
    egui::Frame::new().fill(Color32::WHITE).inner_margin(egui::Margin::symmetric(20, 18)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 10.0;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            ui.label(egui::RichText::new(tieu_de).font(font(15.0, true)).color(CHU));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), phai);
        });
        noi_dung(ui);
    });
    let y = ui.cursor().top();
    ui.painter().hline(ui.max_rect().x_range(), y - 0.5, Stroke::new(1.0, VIEN_KHUNG));
}

/// Khung của cột phải ở Cổ điển: dải xám nhạt cao 28 mang tiêu đề (đậm) và phần phải, nội dung đệm ngang 12, kẻ ngang ở đáy.
fn the_co_dien(ui: &mut Ui, tieu_de: &str, phai: impl FnOnce(&mut Ui), noi_dung: impl FnOnce(&mut Ui)) {
    let (dai, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), chu_de::khung(28.0)), Sense::hover());
    ui.painter().rect_filled(dai, 0.0, CD_NEN_DAI);
    ui.painter().hline(dai.x_range(), dai.bottom() - 0.5, Stroke::new(1.0, CD_VIEN_NHAT));
    ui.painter().text(egui::pos2(dai.left() + 12.0, dai.center().y), egui::Align2::LEFT_CENTER, tieu_de, font(14.0, true), CD_CHU);
    let mut con = ui.new_child(egui::UiBuilder::new().max_rect(dai.shrink2(egui::vec2(12.0, 0.0))).layout(egui::Layout::right_to_left(egui::Align::Center)));
    phai(&mut con);
    egui::Frame::new().fill(Color32::WHITE).inner_margin(egui::Margin { left: 12, right: 12, top: 6, bottom: 8 }).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 8.0;
        noi_dung(ui);
    });
    let y = ui.cursor().top();
    ui.painter().hline(ui.max_rect().x_range(), y - 0.5, Stroke::new(1.0, CD_VIEN));
}

/// Hộp báo lỗi / cảnh báo: nền + viền theo màu, icon trái, chữ phải (hỗ trợ `RichText` nhiều đoạn qua `LayoutJob`).
pub(super) fn hop_bao(ui: &mut Ui, icon: &str, nen: Color32, vien: Color32, mau_icon: Color32, job: egui::text::LayoutJob) {
    egui::Frame::new().fill(nen).stroke(Stroke::new(1.0, vien)).corner_radius(goc(8, 3)).inner_margin(egui::Margin::symmetric(10, 8)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let (o, _) = ui.allocate_exact_size(egui::vec2(15.0, 15.0), Sense::hover());
            icon_svg::ve_net(ui, o, icon, Some(mau_icon), 1.6);
            ui.add(egui::Label::new(job).wrap());
        });
    });
}

/// Đoạn chữ cho `hop_bao`: (chữ, đậm?) nối nhau.
pub(super) fn doan(phan: &[(&str, bool)], mau: Color32) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    for (chu, dam) in phan {
        job.append(chu, 0.0, egui::TextFormat { font_id: font(12.0, *dam), color: mau, line_height: Some(chu_de::khung(17.0)), ..Default::default() });
    }
    job
}

/// Nút chính của thanh đáy: viên xanh rộng `rong`, cao 32, icon ký + chữ trắng; tắt thì xám.
pub(super) fn nut_cao_chinh(ui: &mut Ui, chu: &str, bat: bool, rong: f32) -> Response {
    let cd = co_dien();
    let mau_chu = if bat || cd { Color32::WHITE } else { CHU_PHU };
    let g = ui.painter().layout_no_wrap(chu.to_owned(), font(14.0, cd), mau_chu);
    let cao = chu_de::khung(if cd { 28.0 } else { 32.0 });
    let (r, ph) = ui.allocate_exact_size(egui::vec2(rong.max(22.0 + g.size().x + 32.0), cao), if bat { Sense::click() } else { Sense::hover() });
    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, bat, chu));
    // Cổ điển: xanh dương #2563eb, tắt thì xanh nhạt; góc 3
    let nen = match (bat, ph.hovered(), cd) {
        (false, _, true) => Color32::from_rgb(0x9D, 0xB4, 0xE8),
        (true, true, true) => CD_XANH_DAM,
        (true, false, true) => CD_XANH,
        (false, _, false) => Color32::from_rgb(0xD2, 0xD2, 0xD2),
        (true, true, false) => XANH_DAM,
        (true, false, false) => XANH,
    };
    ui.painter().rect_filled(r, bo_nut(r.height()), nen);
    let x = r.center().x - (22.0 + g.size().x) / 2.0;
    icon_svg::ve_net(ui, Rect::from_center_size(egui::pos2(x + 8.0, r.center().y), egui::vec2(16.0, 16.0)), "ky", Some(mau_chu), 1.5);
    ui.painter().galley(egui::pos2(x + 22.0, r.center().y - g.size().y / 2.0), g, mau_chu);
    if bat {
        ph.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        ph
    }
}

/// Hộp modal rộng `rong` có dải tiêu đề tô màu `nen_dau` (đỏ nhạt khi lỗi) kèm icon; thân do `noi_dung` vẽ.
#[allow(clippy::too_many_arguments)]
pub(super) fn hop_ks<R>(ctx: &egui::Context, id: &'static str, rong: f32, icon: &str, tieu_de: &str, nen_dau: Color32, mau_chu: Color32, noi_dung: impl FnOnce(&mut Ui) -> R) -> egui::ModalResponse<R> {
    hop_ks_x(ctx, id, rong, icon, tieu_de, nen_dau, mau_chu, None, noi_dung)
}

/// Khung ngoài của hộp thoại: Red Hat bo 16 viền nhạt; Cổ điển bo 4, viền mảnh #cfd4da, bóng nhẹ.
pub(super) fn khung_hop() -> egui::Frame {
    let cd = co_dien();
    egui::Frame::new()
        .fill(Color32::WHITE)
        .stroke(Stroke::new(1.0, if cd { CD_VIEN_O } else { VIEN_KHUNG }))
        .corner_radius(goc(16, 4))
        .shadow(egui::Shadow { offset: [0, if cd { 6 } else { 8 }], blur: if cd { 20 } else { 28 }, spread: 0, color: Color32::from_black_alpha(if cd { 44 } else { 56 }) })
}

/// Dải tiêu đề của hộp: bo hai góc trên theo khung hộp.
fn goc_dau() -> egui::CornerRadius {
    let b = goc(16, 4);
    egui::CornerRadius { nw: b, ne: b, sw: 0, se: 0 }
}

/// Hộp nhỏ chỉ có tiêu đề chữ rồi thân: Red Hat dùng khung chung; Cổ điển dải xám nhạt #f3f4f6, chữ đậm, góc 4.
pub(super) fn hop_nho<R>(ctx: &egui::Context, id: &'static str, rong: f32, tieu_de: &str, noi_dung: impl FnOnce(&mut Ui) -> R) -> egui::ModalResponse<R> {
    if !co_dien() {
        return crate::giao_dien::khung_hop::hop(ctx, id, rong, tieu_de, noi_dung);
    }
    egui::Modal::new(egui::Id::NULL.with(id)).frame(khung_hop()).backdrop_color(Color32::from_black_alpha(64)).show(ctx, |ui| {
        ui.set_width(rong);
        ui.spacing_mut().item_spacing.y = 0.0;
        ui.style_mut().text_styles.insert(egui::TextStyle::Body, font(13.0, false));
        ui.visuals_mut().selection.stroke = Stroke::new(1.0, CD_XANH);
        egui::Frame::new().fill(CD_NEN_DAI).corner_radius(goc_dau()).inner_margin(egui::Margin { left: 12, right: 12, top: 9, bottom: 9 }).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.add(egui::Label::new(RichText::new(tieu_de).font(font(13.0, true)).color(CD_CHU)).truncate());
        });
        crate::giao_dien::khung_hop::ke_ngang(ui, CD_VIEN);
        noi_dung(ui)
    })
}

/// Chân hộp chứa nút: Red Hat dùng chân chung; Cổ điển nền xám nhạt, viền trên mảnh, góc dưới 4.
pub(super) fn chan_hop(ui: &mut Ui, f: impl FnOnce(&mut Ui)) {
    if !co_dien() {
        crate::giao_dien::khung_hop::chan(ui, f);
        return;
    }
    crate::giao_dien::khung_hop::ke_ngang(ui, CD_VIEN);
    egui::Frame::new().fill(CD_NEN_DAI).corner_radius(egui::CornerRadius { nw: 0, ne: 0, sw: 4, se: 4 }).inner_margin(egui::Margin::symmetric(12, 8)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            f(ui);
        });
    });
}

/// Như [`hop_ks`], thêm nút ✕ ở góc phải thanh tiêu đề khi có `dong_x` (được đặt `true` khi bấm).
#[allow(clippy::too_many_arguments)]
pub(super) fn hop_ks_x<R>(ctx: &egui::Context, id: &'static str, rong: f32, icon: &str, tieu_de: &str, nen_dau: Color32, mau_chu: Color32, dong_x: Option<&std::cell::Cell<bool>>, noi_dung: impl FnOnce(&mut Ui) -> R) -> egui::ModalResponse<R> {
    let cd = co_dien();
    // Cổ điển: dải tiêu đề luôn xám nhạt, chữ đen, kể cả hộp cảnh báo (icon cảnh báo giữ màu riêng)
    let (nen_dau, mau_chu) = if cd { (CD_NEN_DAI, CD_CHU) } else { (nen_dau, mau_chu) };
    egui::Modal::new(egui::Id::NULL.with(id)).frame(khung_hop()).backdrop_color(Color32::from_black_alpha(64)).show(ctx, |ui| {
        ui.set_width(rong);
        ui.spacing_mut().item_spacing.y = 0.0;
        ui.style_mut().text_styles.insert(egui::TextStyle::Body, font(13.0, false));
        egui::Frame::new().fill(nen_dau).corner_radius(goc_dau()).inner_margin(if cd { egui::Margin { left: 12, right: 12, top: 9, bottom: 9 } } else { egui::Margin { left: 16, right: 16, top: 11, bottom: 10 } }).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let (o, _) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), Sense::hover());
                icon_svg::ve_net(ui, o, icon, if icon == "canh_bao" { None } else { Some(mau_chu) }, 1.6);
                ui.add(egui::Label::new(RichText::new(tieu_de).font(font(13.0, true)).color(mau_chu)).truncate());
                if let Some(x) = dong_x {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let (o, ph) = ui.allocate_exact_size(egui::vec2(22.0, chu_de::khung(18.0)), Sense::click());
                        ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Đóng cửa sổ"));
                        ui.painter().text(o.center(), egui::Align2::CENTER_CENTER, "×", font(18.0, false), if ph.hovered() { chu() } else { CHU_PHU });
                        if ph.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                            x.set(true);
                        }
                    });
                }
            });
        });
        crate::giao_dien::khung_hop::ke_ngang(ui, vien_nhat());
        noi_dung(ui)
    })
}
