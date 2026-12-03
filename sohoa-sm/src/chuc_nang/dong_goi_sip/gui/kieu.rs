//! Màu, cỡ và widget vẽ tay của màn Đóng gói SIP — cùng ngôn ngữ thiết kế với màn Ký số (nền xám nhạt, các vùng là
//! tấm trắng bo 16 px, nút dạng viên, chữ #151515, nhấn xanh #0066cc, phông Red Hat). Chép riêng vì chức năng không
//! dùng module của chức năng khác.

use eframe::egui::{self, Color32, FontId, Rect, Response, Sense, Stroke, StrokeKind, Ui};

use crate::giao_dien::icon_svg;

pub(super) const XANH: Color32 = Color32::from_rgb(0x00, 0x66, 0xCC);
pub(super) const XANH_DAM: Color32 = Color32::from_rgb(0x00, 0x40, 0x80);
pub(super) const XANH_NHAT: Color32 = Color32::from_rgb(0xE0, 0xF0, 0xFF);
pub(super) const CHU: Color32 = Color32::from_rgb(0x15, 0x15, 0x15);
pub(super) const CHU_VUA: Color32 = Color32::from_rgb(0x4D, 0x4D, 0x4D);
pub(super) const CHU_PHU: Color32 = Color32::from_rgb(0x6A, 0x6E, 0x73);
pub(super) const CHU_MO: Color32 = Color32::from_rgb(0x8A, 0x8D, 0x90);
pub(super) const VIEN: Color32 = Color32::from_rgb(0xC7, 0xC7, 0xC7);
pub(super) const VIEN_KHUNG: Color32 = Color32::from_rgb(0xE0, 0xE0, 0xE0);
pub(super) const VIEN_NHAT: Color32 = Color32::from_rgb(0xEC, 0xEC, 0xEC);
pub(super) const NEN: Color32 = Color32::from_rgb(0xF2, 0xF2, 0xF2);
pub(super) const NEN_DS_TIEU_DE: Color32 = Color32::from_rgb(0xF5, 0xF5, 0xF5);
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

pub(super) const HO: f32 = 8.0;
pub(super) const BO_TAM: f32 = 16.0;
pub(super) const CAO_VAO: f32 = 58.0;
pub(super) const CAO_DUOI: f32 = 50.0;
pub(super) const RONG_DS: f32 = 320.0;
pub(super) const RONG_PHAI: f32 = 344.0;
pub(super) const CAO_NUT: f32 = 32.0;

pub(super) fn rong_phai(tong: f32) -> f32 {
    (tong * 0.3).clamp(290.0, RONG_PHAI)
}

pub(super) fn rong_ds(tong: f32) -> f32 {
    (tong * 0.25).clamp(230.0, RONG_DS)
}

/// Tấm trắng bo góc làm nền một vùng.
pub(super) fn tam(ui: &Ui, r: Rect) {
    ui.painter().rect_filled(r, BO_TAM, Color32::WHITE);
}

/// Tô màu nền lên phần ngoài cung tròn ở 4 góc của `r`: nội dung vẽ vuông bên trong trông như được cắt theo góc bo.
pub(super) fn che_goc(ui: &Ui, r: Rect) {
    let ban_kinh = BO_TAM;
    let cac = [(r.left_top(), 1.0, 1.0), (r.right_top(), -1.0, 1.0), (r.left_bottom(), 1.0, -1.0), (r.right_bottom(), -1.0, -1.0)];
    for (dinh, sx, sy) in cac {
        let tam = dinh + egui::vec2(sx * ban_kinh, sy * ban_kinh);
        let mut luoi = egui::Mesh::default();
        luoi.colored_vertex(dinh, NEN);
        const N: u32 = 10;
        for i in 0..=N {
            let a = std::f32::consts::FRAC_PI_2 * i as f32 / N as f32;
            luoi.colored_vertex(tam - egui::vec2(sx * ban_kinh * a.cos(), sy * ban_kinh * a.sin()), NEN);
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

/// Vẽ `f` trong khung `r` (cắt theo `r`).
pub(super) fn vung<R>(ui: &mut Ui, r: Rect, f: impl FnOnce(&mut Ui) -> R) -> R {
    ui.scope_builder(egui::UiBuilder::new().max_rect(r), |ui| {
        ui.set_clip_rect(r.intersect(ui.clip_rect()));
        f(ui)
    })
    .inner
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
    // Vùng bôi đen trong ô nhập và mục đang chọn: nền xanh nhạt, chữ vẫn đậm màu để đọc rõ (như Ký số)
    v.selection.bg_fill = Color32::from_rgb(0xBF, 0xDD, 0xF9);
    v.selection.stroke = Stroke::new(1.0, XANH_DAM);
    v.extreme_bg_color = Color32::WHITE;
    for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open, &mut v.widgets.noninteractive] {
        w.corner_radius = egui::CornerRadius::same(6);
    }
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, VIEN);
    v.widgets.inactive.weak_bg_fill = Color32::WHITE;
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

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum KieuNut {
    /// Nền trắng, viền và chữ xanh.
    Thuong,
}

/// Nút viên chữ (+ icon) cao [`CAO_NUT`]; `bat` = false thì mờ, không bấm được.
pub(super) fn nut(ui: &mut Ui, icon: Option<&str>, chu: &str, kieu: KieuNut, bat: bool) -> Response {
    let cao = CAO_NUT;
    let (nen, vien, mau_chu) = match kieu {
        KieuNut::Thuong => (Color32::WHITE, XANH, XANH),
    };
    let (nen, vien, mau_chu) = if bat { (nen, vien, mau_chu) } else { (NEN, VIEN, CHU_PHU) };
    let g = ui.painter().layout_no_wrap(chu.to_owned(), font(13.5, false), mau_chu);
    let w_icon = if icon.is_some() { 21.0 } else { 0.0 };
    let w_trong = w_icon + g.size().x;
    let (r, ph) = ui.allocate_exact_size(egui::vec2(16.0 + w_trong + 16.0, cao), if bat { Sense::click() } else { Sense::hover() });
    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, bat, chu));
    let nen = match (kieu, bat && ph.hovered()) {
        (KieuNut::Thuong, true) => XANH_NHAT,
        _ => nen,
    };
    ui.painter().rect(r, cao / 2.0, nen, Stroke::new(1.0, vien), StrokeKind::Inside);
    let mut x = r.center().x - w_trong / 2.0;
    if let Some(ic) = icon {
        icon_svg::ve_net(ui, Rect::from_center_size(egui::pos2(x + 7.0, r.center().y), egui::vec2(14.0, 14.0)), ic, Some(mau_chu), 1.6);
        x += w_icon;
    }
    ui.painter().galley(egui::pos2(x, r.center().y - g.size().y / 2.0), g, mau_chu);
    if ph.has_focus() {
        ui.painter().rect_stroke(r, cao / 2.0, Stroke::new(2.0, XANH), StrokeKind::Inside);
    }
    if bat {
        ph.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        ph
    }
}

/// Bề rộng của `nut` với chữ và icon đã cho.
pub(super) fn rong_nut(ui: &Ui, co_icon: bool, chu: &str) -> f32 {
    16.0 + if co_icon { 21.0 } else { 0.0 } + ui.painter().layout_no_wrap(chu.to_owned(), font(13.5, false), CHU).size().x + 16.0
}

/// Liên kết chữ (gạch chân khi rê).
pub(super) fn link(ui: &mut Ui, chu: &str, mau: Color32) -> Response {
    let g = ui.painter().layout_no_wrap(chu.to_owned(), font(13.5, false), mau);
    let (r, ph) = ui.allocate_exact_size(egui::vec2(g.size().x, 18.0), Sense::click());
    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, chu));
    let rong = g.size().x;
    ui.painter().galley(egui::pos2(r.left(), r.center().y - g.size().y / 2.0), g, mau);
    if ph.hovered() {
        ui.painter().hline(egui::Rangef::new(r.left(), r.left() + rong), r.center().y + 7.0, Stroke::new(1.0, mau));
    }
    ph.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Ô tick 14 px (chỉ vẽ ô).
pub(super) fn o_tick(ui: &Ui, r: Rect, bat: bool, mo: bool) {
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

/// Dòng "ô tick + chữ" bấm được.
pub(super) fn tick_chu(ui: &mut Ui, bat: &mut bool, chu: &str, mo: bool) -> Response {
    let g = ui.painter().layout_no_wrap(chu.to_owned(), font(13.5, false), CHU);
    let (r, mut ph) = ui.allocate_exact_size(egui::vec2(20.0 + g.size().x, 20.0), if mo { Sense::hover() } else { Sense::click() });
    if ph.clicked() {
        *bat = !*bat;
        ph.mark_changed();
    }
    let gia_tri = *bat;
    ph.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, !mo, gia_tri, chu));
    o_tick(ui, Rect::from_min_size(r.min, egui::vec2(14.0, r.height())), gia_tri, mo);
    ui.painter().galley(egui::pos2(r.left() + 20.0, r.center().y - g.size().y / 2.0), g, if mo { CHU_PHU } else { CHU });
    if mo {
        ph
    } else {
        ph.on_hover_cursor(egui::CursorIcon::PointingHand)
    }
}

/// Nút chọn một (radio) tròn 14 px + chữ.
pub(super) fn chon_mot(ui: &mut Ui, bat: bool, chu: &str, mo: bool) -> Response {
    let g = ui.painter().layout_no_wrap(chu.to_owned(), font(13.5, bat), if mo { CHU_PHU } else { CHU });
    let (r, ph) = ui.allocate_exact_size(egui::vec2(20.0 + g.size().x, 22.0), if mo { Sense::hover() } else { Sense::click() });
    ph.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, !mo, bat, chu));
    let tam = egui::pos2(r.left() + 7.0, r.center().y);
    let mau = if mo { VIEN } else if bat { XANH } else { Color32::from_rgb(0x76, 0x76, 0x76) };
    ui.painter().circle(tam, 7.0, Color32::WHITE, Stroke::new(if bat { 1.5 } else { 1.0 }, mau));
    if bat {
        ui.painter().circle_filled(tam, 3.6, mau);
    }
    ui.painter().galley(egui::pos2(r.left() + 20.0, r.center().y - g.size().y / 2.0), g, Color32::PLACEHOLDER);
    if mo {
        ph
    } else {
        ph.on_hover_cursor(egui::CursorIcon::PointingHand)
    }
}

/// Ô nhập một dòng cao [`CAO_NUT`].
pub(super) fn o_nhap(s: &mut String) -> egui::TextEdit<'_> {
    egui::TextEdit::singleline(s).font(font(13.5, false)).margin(egui::Margin::symmetric(8, 6)).min_size(egui::vec2(0.0, CAO_NUT)).align(egui::Align2::LEFT_CENTER)
}

/// Một phần của cột phải: tiêu đề rồi nội dung, kẻ ngang ở đáy.
pub(super) fn the(ui: &mut Ui, tieu_de: &str, noi_dung: impl FnOnce(&mut Ui)) {
    egui::Frame::new().fill(Color32::WHITE).inner_margin(egui::Margin::symmetric(20, 16)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 10.0;
        ui.label(egui::RichText::new(tieu_de).font(font(15.0, true)).color(CHU));
        noi_dung(ui);
    });
    let y = ui.cursor().top();
    ui.painter().hline(ui.max_rect().x_range(), y - 0.5, Stroke::new(1.0, VIEN_KHUNG));
}

/// Hộp báo lỗi / cảnh báo: nền + viền theo màu, icon trái, các dòng chữ phải.
pub(super) fn hop_bao(ui: &mut Ui, loi: bool, dong: &[String]) {
    let (nen, vien, mau, icon) = if loi { (DO_NEN, DO_VIEN, DO_DAM, "canh_bao_net") } else { (VANG_NEN, VANG_VIEN, CAM_CHU, "canh_bao_net") };
    egui::Frame::new().fill(nen).stroke(Stroke::new(1.0, vien)).corner_radius(8).inner_margin(egui::Margin::symmetric(10, 8)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let (o, _) = ui.allocate_exact_size(egui::vec2(15.0, 15.0), Sense::hover());
            icon_svg::ve_net(ui, o, icon, Some(mau), 1.6);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 3.0;
                for d in dong {
                    ui.add(egui::Label::new(egui::RichText::new(d).font(font(12.5, false)).color(mau)).wrap());
                }
            });
        });
    });
}

/// Nút chính của thanh đáy: viên xanh rộng `rong`, cao 34, icon gói + chữ trắng; `do_` = nút Dừng (viền đỏ).
pub(super) fn nut_cao_chinh(ui: &mut Ui, chu: &str, bat: bool, rong: f32, do_: bool) -> Response {
    let mau_chu = if do_ { DO } else if bat { Color32::WHITE } else { CHU_PHU };
    let g = ui.painter().layout_no_wrap(chu.to_owned(), font(14.0, false), mau_chu);
    let (r, ph) = ui.allocate_exact_size(egui::vec2(rong.max(22.0 + g.size().x + 32.0), 34.0), if bat { Sense::click() } else { Sense::hover() });
    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, bat, chu));
    if do_ {
        ui.painter().rect(r, 17.0, if ph.hovered() { DO_NEN } else { Color32::WHITE }, Stroke::new(1.0, DO), StrokeKind::Inside);
    } else {
        let nen = if !bat { Color32::from_rgb(0xD2, 0xD2, 0xD2) } else if ph.hovered() { XANH_DAM } else { XANH };
        ui.painter().rect_filled(r, 17.0, nen);
    }
    let x = r.center().x - (22.0 + g.size().x) / 2.0;
    icon_svg::ve_net(ui, Rect::from_center_size(egui::pos2(x + 8.0, r.center().y), egui::vec2(16.0, 16.0)), if do_ { "dung" } else { "goi" }, Some(mau_chu), 1.5);
    ui.painter().galley(egui::pos2(x + 22.0, r.center().y - g.size().y / 2.0), g, mau_chu);
    if bat {
        ph.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        ph
    }
}

/// Thông báo nhanh ở đáy cửa sổ.
pub(super) fn toast(ctx: &egui::Context, chu: &str) {
    egui::Area::new(egui::Id::NULL.with("dg_toast")).order(egui::Order::Tooltip).anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, -72.0)).interactable(false).show(ctx, |ui| {
        egui::Frame::new().fill(CHU).corner_radius(18).inner_margin(egui::Margin::symmetric(16, 8)).show(ui, |ui| {
            ui.label(egui::RichText::new(chu).font(font(13.5, false)).color(Color32::WHITE));
        });
    });
}
