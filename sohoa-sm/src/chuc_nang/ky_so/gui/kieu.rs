//! Màu, cỡ và widget vẽ tay dùng chung cho màn Ký số, theo prototype đã chốt: nền trang xám nhạt, các vùng là tấm
//! trắng bo 16 px, nút dạng viên, ô nhập bo 6 px, chữ #151515, nhấn xanh #0066cc.

use eframe::egui::{self, Color32, FontId, Rect, Response, RichText, Sense, Stroke, StrokeKind, Ui};

use crate::giao_dien::icon_svg;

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

/// Khoảng hở giữa các tấm và bán kính góc tấm.
pub(super) const HO: f32 = 8.0;
pub(super) const BO_TAM: f32 = 16.0;
pub(super) const CAO_VAO: f32 = 58.0;
pub(super) const CAO_CONG_CU: f32 = 54.0;
pub(super) const CAO_DUOI: f32 = 50.0;
pub(super) const RONG_DS: f32 = 308.0;
pub(super) const RONG_DS_GON: f32 = 48.0;
pub(super) const RONG_PHAI: f32 = 344.0;
pub(super) const RONG_NHO: f32 = 124.0;
/// Chiều cao nút và ô nhập.
pub(super) const CAO_NUT: f32 = 32.0;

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
    ui.painter().rect_filled(r, BO_TAM, Color32::WHITE);
}

/// Tô màu `nen` lên phần ngoài cung tròn ở các góc `goc` (nw, ne, sw, se) của `r`: nội dung vẽ vuông bên trong tấm
/// trông như được cắt theo góc bo.
pub(super) fn che_goc(ui: &Ui, r: Rect, ban_kinh: f32, nen: Color32, goc: [bool; 4]) {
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

pub(super) fn font(co: f32, dam: bool) -> FontId {
    crate::chuc_nang::xoa_ghim::gui::font_ks(co, dam)
}

/// Kiểu chữ, ô nhập và ô chọn của màn (con thừa hưởng).
pub(super) fn ap_kieu(ui: &mut Ui) {
    let s = ui.style_mut();
    s.text_styles.insert(egui::TextStyle::Body, font(13.5, false));
    s.text_styles.insert(egui::TextStyle::Button, font(13.5, false));
    s.text_styles.insert(egui::TextStyle::Small, font(12.0, false));
    s.interaction.selectable_labels = false;
    s.spacing.interact_size.y = CAO_NUT;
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
    for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open, &mut v.widgets.noninteractive] {
        w.corner_radius = egui::CornerRadius::same(6);
    }
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, VIEN);
    v.widgets.inactive.weak_bg_fill = Color32::WHITE;
    // `bg_fill` là màu tay nắm thanh cuộn: xám nhạt khi nghỉ, xanh nhạt khi rê / kéo
    v.widgets.inactive.bg_fill = Color32::from_rgb(0xD5, 0xD8, 0xDC);
    v.widgets.hovered.bg_fill = Color32::from_rgb(0xA9, 0xD3, 0xF5);
    v.widgets.active.bg_fill = Color32::from_rgb(0x73, 0xBC, 0xF7);
    v.widgets.hovered.weak_bg_fill = Color32::WHITE;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, Color32::from_rgb(0x70, 0x70, 0x70));
    v.widgets.open.weak_bg_fill = Color32::WHITE;
    v.widgets.open.bg_stroke = Stroke::new(1.0, XANH);
    v.widgets.active.bg_stroke = Stroke::new(1.0, XANH);
    v.widgets.inactive.fg_stroke.color = CHU;
    v.widgets.noninteractive.fg_stroke.color = CHU;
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

/// Nút viên chữ (+ icon) cao [`CAO_NUT`]; `bat` = false thì mờ, không bấm được.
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
    let cao = CAO_NUT;
    let (nen, vien, mau_chu) = match kieu {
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
        (KieuNut::Chinh, true) => XANH_DAM,
        (KieuNut::Thuong, true) => XANH_NHAT,
        (KieuNut::Do, true) => DO_NEN,
        (KieuNut::Toi, true) => NEN,
        _ => nen,
    };
    let bo = cao / 2.0;
    ui.painter().rect(r, bo, nen, Stroke::new(1.0, vien), StrokeKind::Inside);
    let mut x = r.center().x - w_trong / 2.0;
    if let Some((ic, mau_ic)) = icon {
        icon_svg::ve_net(ui, Rect::from_center_size(egui::pos2(x + 7.0, r.center().y), egui::vec2(14.0, 14.0)), ic, Some(if bat { mau_ic.unwrap_or(mau_chu) } else { mau_chu }), 1.6);
        x += w_icon;
    }
    let tam = r.center().y - g.size().y / 2.0;
    ui.painter().galley(egui::pos2(x, tam), g, mau_chu);
    if ph.has_focus() {
        ui.painter().rect_stroke(r, bo, Stroke::new(2.0, XANH), StrokeKind::Inside);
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
    let (r, ph) = ui.allocate_exact_size(egui::vec2(g.size().x, 18.0), Sense::click());
    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, chu));
    let y = r.center().y - g.size().y / 2.0;
    let rong = g.size().x;
    ui.painter().galley(egui::pos2(r.left(), y), g, mau);
    if ph.hovered() {
        ui.painter().hline(egui::Rangef::new(r.left(), r.left() + rong), r.center().y + 7.0, Stroke::new(1.0, mau));
    }
    ph.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Ô tick 14 px: bật = nền xanh + dấu ✓; chỉ vẽ ô (chữ do nơi gọi vẽ). `ten` cho accesskit.
pub(super) fn o_tick(ui: &mut Ui, r: Rect, bat: bool, mo: bool) {
    let p = ui.painter();
    let o = Rect::from_center_size(r.center(), egui::vec2(14.0, 14.0));
    let a = if mo { 0.45 } else { 1.0 };
    if bat {
        p.rect_filled(o, 2.0, XANH.gamma_multiply(a));
        let d = |x: f32, y: f32| o.min + egui::vec2(x, y);
        p.add(egui::Shape::line(vec![d(3.2, 7.2), d(5.9, 9.9), d(10.8, 4.0)], Stroke::new(1.8, Color32::WHITE)));
    } else {
        p.rect(o, 2.0, Color32::WHITE, Stroke::new(1.0, Color32::from_rgb(0x76, 0x76, 0x76).gamma_multiply(a)), StrokeKind::Inside);
    }
}

/// Dòng "ô tick + chữ" bấm được (cỡ 12,5).
pub(super) fn tick_chu(ui: &mut Ui, bat: &mut bool, chu: &str) -> Response {
    let g = ui.painter().layout_no_wrap(chu.to_owned(), font(13.5, false), CHU);
    let (r, mut ph) = ui.allocate_exact_size(egui::vec2(14.0 + 6.0 + g.size().x, 20.0), Sense::click());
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

/// Ô nhập một dòng cao [`CAO_NUT`], chữ 13,5.
pub(super) fn o_nhap(s: &mut String) -> egui::TextEdit<'_> {
    egui::TextEdit::singleline(s).font(font(13.5, false)).margin(egui::Margin::symmetric(8, 6)).min_size(egui::vec2(0.0, CAO_NUT)).align(egui::Align2::LEFT_CENTER)
}

/// Ô nhập số rộng `rong`, bo góc: gõ trực tiếp (nền luôn trắng, chỉ viền đổi xanh khi đang gõ). Bấm vào ô thì hai
/// nút nhỏ ▲ ▼ hiện ở mép phải để tăng / giảm mỗi lần `buoc`; bấm ra ngoài thì ẩn. Giá trị luôn nằm trong `khoang`,
/// hiện tối đa `le` chữ số lẻ. Trả `true` khi đổi.
#[allow(clippy::too_many_arguments)]
pub(super) fn o_so(ui: &mut Ui, id: &str, v: &mut f64, khoang: std::ops::RangeInclusive<f64>, buoc: f64, le: usize, rong: f32, ten: &str) -> bool {
    const BO: f32 = 8.0;
    let id = ui.make_persistent_id(("ks_o_so", id));
    let (id_chu, id_mo) = (id.with("chu"), id.with("mo"));
    let gon = |x: f64| {
        let s = format!("{x:.le$}");
        if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_owned() } else { s }
    };
    let truoc = *v;
    let (r, _) = ui.allocate_exact_size(egui::vec2(rong, CAO_NUT - 2.0), Sense::hover());
    // Ô đang "mở" (hiện nút tăng giảm): đang có tiêu điểm, hoặc vừa mất tiêu điểm vì con trỏ bấm vào chính các nút
    // của ô (con trỏ vẫn nằm trong ô)
    let dang_go = ui.ctx().memory(|m| m.has_focus(id_chu));
    let mo = dang_go || (ui.data(|d| d.get_temp::<bool>(id_mo)).unwrap_or(false) && ui.rect_contains_pointer(r));
    ui.data_mut(|d| d.insert_temp(id_mo, mo));
    // Chuỗi đang gõ giữ riêng trong lúc ô có tiêu điểm, để gõ dở ("1", "12.") không bị sửa ngược lại
    let mut chu = ui.data(|d| d.get_temp::<String>(id)).unwrap_or_else(|| gon(*v));
    // Nền và viền vẽ trước. Ô chữ nằm trong một vùng con, để bố cục của dòng chỉ tính đúng khung `r` đã cấp: các
    // phần đứng sau (chữ "pt", ô kế tiếp) không bị xô đè lên ô.
    ui.painter().rect(r, BO, Color32::WHITE, Stroke::new(1.0, if dang_go { XANH } else { VIEN }), StrokeKind::Inside);
    // Vùng của ô chữ cao đúng một dòng chữ và đặt chính giữa khung theo chiều dọc: chữ số luôn nằm giữa ô
    let cao_dong = ui.fonts_mut(|f| f.row_height(&font(13.5, false)));
    let o_chu = Rect::from_min_max(egui::pos2(r.left() + 9.0, r.center().y - cao_dong / 2.0), egui::pos2(r.right() - if mo { 20.0 } else { 9.0 }, r.center().y + cao_dong / 2.0));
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

/// Hộp báo lỗi / cảnh báo: nền + viền theo màu, icon trái, chữ phải (hỗ trợ `RichText` nhiều đoạn qua `LayoutJob`).
pub(super) fn hop_bao(ui: &mut Ui, icon: &str, nen: Color32, vien: Color32, mau_icon: Color32, job: egui::text::LayoutJob) {
    egui::Frame::new().fill(nen).stroke(Stroke::new(1.0, vien)).corner_radius(8).inner_margin(egui::Margin::symmetric(10, 8)).show(ui, |ui| {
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
        job.append(chu, 0.0, egui::TextFormat { font_id: font(12.0, *dam), color: mau, line_height: Some(17.0), ..Default::default() });
    }
    job
}

/// Nút chính của thanh đáy: viên xanh rộng `rong`, cao 34, icon ký + chữ trắng; tắt thì xám.
pub(super) fn nut_cao_chinh(ui: &mut Ui, chu: &str, bat: bool, rong: f32) -> Response {
    let mau_chu = if bat { Color32::WHITE } else { CHU_PHU };
    let g = ui.painter().layout_no_wrap(chu.to_owned(), font(14.0, false), mau_chu);
    let (r, ph) = ui.allocate_exact_size(egui::vec2(rong.max(22.0 + g.size().x + 32.0), 34.0), if bat { Sense::click() } else { Sense::hover() });
    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, bat, chu));
    let nen = if !bat { Color32::from_rgb(0xD2, 0xD2, 0xD2) } else if ph.hovered() { XANH_DAM } else { XANH };
    ui.painter().rect_filled(r, 17.0, nen);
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

/// Như [`hop_ks`], thêm nút ✕ ở góc phải thanh tiêu đề khi có `dong_x` (được đặt `true` khi bấm).
#[allow(clippy::too_many_arguments)]
pub(super) fn hop_ks_x<R>(ctx: &egui::Context, id: &'static str, rong: f32, icon: &str, tieu_de: &str, nen_dau: Color32, mau_chu: Color32, dong_x: Option<&std::cell::Cell<bool>>, noi_dung: impl FnOnce(&mut Ui) -> R) -> egui::ModalResponse<R> {
    let khung = egui::Frame::new().fill(Color32::WHITE).stroke(Stroke::new(1.0, VIEN_KHUNG)).corner_radius(16).shadow(egui::Shadow { offset: [0, 8], blur: 28, spread: 0, color: Color32::from_black_alpha(56) });
    egui::Modal::new(egui::Id::NULL.with(id)).frame(khung).backdrop_color(Color32::from_black_alpha(64)).show(ctx, |ui| {
        ui.set_width(rong);
        ui.spacing_mut().item_spacing.y = 0.0;
        ui.style_mut().text_styles.insert(egui::TextStyle::Body, font(13.0, false));
        egui::Frame::new().fill(nen_dau).corner_radius(egui::CornerRadius { nw: 16, ne: 16, sw: 0, se: 0 }).inner_margin(egui::Margin { left: 16, right: 16, top: 11, bottom: 10 }).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let (o, _) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), Sense::hover());
                icon_svg::ve_net(ui, o, icon, if icon == "canh_bao" { None } else { Some(mau_chu) }, 1.6);
                ui.add(egui::Label::new(RichText::new(tieu_de).font(font(13.0, true)).color(mau_chu)).truncate());
                if let Some(x) = dong_x {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let (o, ph) = ui.allocate_exact_size(egui::vec2(22.0, 18.0), Sense::click());
                        ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Đóng cửa sổ"));
                        ui.painter().text(o.center(), egui::Align2::CENTER_CENTER, "×", font(18.0, false), if ph.hovered() { CHU } else { CHU_PHU });
                        if ph.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                            x.set(true);
                        }
                    });
                }
            });
        });
        crate::giao_dien::khung_hop::ke_ngang(ui, crate::giao_dien::chu_de::VIEN_NHAT);
        noi_dung(ui)
    })
}
