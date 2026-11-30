//! Màu, cỡ và widget vẽ tay dùng chung cho màn Ký số, theo prototype đã duyệt (cùng ngôn ngữ với màn Xóa ghim:
//! chữ #1f2328 / #6b7280, viền #dcdfe3, xanh chính #2563eb, nút bo 3 px). Màu nhấn đỏ son chỉ dùng cho ô icon và nhãn
//! nguồn; nút chính vẫn xanh.

use eframe::egui::{self, Color32, FontId, Rect, Response, RichText, Sense, Stroke, StrokeKind, Ui};

use crate::giao_dien::icon_svg;

pub(super) const XANH: Color32 = Color32::from_rgb(0x25, 0x63, 0xEB);
pub(super) const XANH_CHU: Color32 = Color32::from_rgb(0x1F, 0x5F, 0xBF);
pub(super) const CHU: Color32 = Color32::from_rgb(0x1F, 0x23, 0x28);
pub(super) const CHU_PHU: Color32 = Color32::from_rgb(0x6B, 0x72, 0x80);
pub(super) const CHU_MO: Color32 = Color32::from_rgb(0x9A, 0xA0, 0xA6);
pub(super) const VIEN: Color32 = Color32::from_rgb(0xC9, 0xCC, 0xD1);
pub(super) const VIEN_KHUNG: Color32 = Color32::from_rgb(0xDC, 0xDF, 0xE3);
pub(super) const VIEN_NHAT: Color32 = Color32::from_rgb(0xE6, 0xE8, 0xEB);
pub(super) const NEN_NUT: Color32 = Color32::from_rgb(0xF6, 0xF7, 0xF8);
pub(super) const NEN_NUT_RE: Color32 = Color32::from_rgb(0xEC, 0xEE, 0xF1);
pub(super) const NEN_DAY: Color32 = Color32::from_rgb(0xF7, 0xF8, 0xF9);
pub(super) const NEN_DS_TIEU_DE: Color32 = Color32::from_rgb(0xF3, 0xF4, 0xF6);
pub(super) const NEN_XEM: Color32 = Color32::from_rgb(0xE4, 0xE6, 0xEA);
pub(super) const NEN_DONG_CHON: Color32 = Color32::from_rgb(0xDC, 0xEB, 0xFA);
pub(super) const NEN_DONG_RE: Color32 = Color32::from_rgb(0xF1, 0xF5, 0xFB);
pub(super) const NEN_TAB_CHON: Color32 = Color32::from_rgb(0xF5, 0xF8, 0xFF);
pub(super) const DO: Color32 = Color32::from_rgb(0xDC, 0x26, 0x26);
pub(super) const DO_DAM: Color32 = Color32::from_rgb(0x99, 0x1B, 0x1B);
pub(super) const DO_NEN: Color32 = Color32::from_rgb(0xFE, 0xF2, 0xF2);
pub(super) const DO_VIEN: Color32 = Color32::from_rgb(0xFC, 0xA5, 0xA5);
pub(super) const XANH_LA: Color32 = Color32::from_rgb(0x16, 0xA3, 0x4A);
pub(super) const CAM: Color32 = Color32::from_rgb(0xD9, 0x77, 0x06);
pub(super) const CAM_CHU: Color32 = Color32::from_rgb(0xB4, 0x53, 0x09);
pub(super) const VANG_NEN: Color32 = Color32::from_rgb(0xFF, 0xFB, 0xEB);
pub(super) const VANG_VIEN: Color32 = Color32::from_rgb(0xFD, 0xE6, 0x8A);
pub(super) const TIM: Color32 = Color32::from_rgb(0x7C, 0x3A, 0xED);
pub(super) const VANG_THU_MUC: Color32 = Color32::from_rgb(0xE5, 0xA8, 0x2B);

pub(super) const CAO_TAB: f32 = 40.0;
pub(super) const CAO_DUOI: f32 = 44.0;
pub(super) const RONG_DS: f32 = 292.0;
pub(super) const RONG_PHAI: f32 = 372.0;
/// Bề rộng tối thiểu của vùng xem trang ở giữa; danh sách bên trái không được kéo rộng quá mức này.
pub(super) const RONG_GIUA_TOI_THIEU: f32 = 260.0;

/// Cột phải theo bề rộng vùng làm việc: đủ rộng ở cửa sổ lớn, thu lại (không dưới 300) ở cửa sổ nhỏ.
pub(super) fn rong_phai(tong: f32) -> f32 {
    (tong * 0.3).clamp(300.0, RONG_PHAI)
}

/// Bề rộng mặc định của danh sách bên trái theo bề rộng vùng làm việc.
pub(super) fn rong_ds_mac_dinh(tong: f32) -> f32 {
    (tong * 0.24).clamp(220.0, RONG_DS)
}

/// Bề rộng lớn nhất danh sách được kéo tới: vẫn chừa chỗ cho cột phải và vùng giữa.
pub(super) fn rong_ds_toi_da(tong: f32) -> f32 {
    (tong - rong_phai(tong) - RONG_GIUA_TOI_THIEU).clamp(220.0, 520.0)
}

pub(super) fn font(co: f32, dam: bool) -> FontId {
    crate::chuc_nang::xoa_ghim::gui::font_xg(co, dam)
}

/// Kiểu chữ và nút của màn (con thừa hưởng).
pub(super) fn ap_kieu(ui: &mut Ui) {
    let s = ui.style_mut();
    s.text_styles.insert(egui::TextStyle::Body, font(12.5, false));
    s.text_styles.insert(egui::TextStyle::Button, font(12.5, false));
    s.text_styles.insert(egui::TextStyle::Small, font(11.5, false));
    s.interaction.selectable_labels = false;
    let v = &mut s.visuals;
    v.selection.bg_fill = XANH;
    v.selection.stroke = Stroke::new(1.0, XANH);
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, VIEN);
    v.widgets.inactive.weak_bg_fill = NEN_NUT;
    v.widgets.hovered.weak_bg_fill = NEN_NUT_RE;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, VIEN);
    v.widgets.inactive.fg_stroke.color = CHU;
    v.widgets.noninteractive.fg_stroke.color = CHU;
}

/// Kiểu nút.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum KieuNut {
    Thuong,
    /// Nền xanh, chữ trắng.
    Chinh,
    /// Viền đỏ, chữ đỏ (Dừng).
    Do,
}

/// Nút chữ (+ icon) cao 26 (hoặc `cao`); `bat` = false thì mờ, không bấm được.
pub(super) fn nut(ui: &mut Ui, icon: Option<&str>, chu: &str, kieu: KieuNut, bat: bool) -> Response {
    nut_day_du(ui, icon.map(|i| (i, None)), chu, kieu, bat)
}

/// Nút có icon màu riêng (thư mục vàng, PDF đỏ như prototype).
pub(super) fn nut_mau(ui: &mut Ui, icon: &str, mau_icon: Color32, chu: &str) -> Response {
    nut_day_du(ui, Some((icon, Some(mau_icon))), chu, KieuNut::Thuong, true)
}

fn nut_day_du(ui: &mut Ui, icon: Option<(&str, Option<Color32>)>, chu: &str, kieu: KieuNut, bat: bool) -> Response {
    let cao = 26.0;
    let (nen, vien, mau_chu) = match kieu {
        KieuNut::Thuong => (NEN_NUT, VIEN, CHU),
        KieuNut::Chinh => (XANH, XANH, Color32::WHITE),
        KieuNut::Do => (Color32::WHITE, DO_VIEN, DO),
    };
    let g = ui.painter().layout_no_wrap(chu.to_owned(), font(12.5, kieu == KieuNut::Chinh), mau_chu);
    let w_icon = if icon.is_some() { 14.0 + 6.0 } else { 0.0 };
    let rong = 12.0 + w_icon + g.size().x + 12.0;
    let (r, ph) = ui.allocate_exact_size(egui::vec2(rong, cao), if bat { Sense::click() } else { Sense::hover() });
    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, bat, chu));
    let mo = if bat { 1.0 } else { 0.45 };
    let re = bat && ph.hovered();
    let nen = match (kieu, re) {
        (KieuNut::Chinh, true) => Color32::from_rgb(0x1D, 0x4E, 0xD8),
        (KieuNut::Thuong, true) => NEN_NUT_RE,
        (KieuNut::Do, true) => DO_NEN,
        _ => nen,
    };
    let p = ui.painter();
    p.rect(r, 3.0, nen.gamma_multiply(mo), Stroke::new(1.0, vien.gamma_multiply(mo)), StrokeKind::Inside);
    let mut x = r.left() + 12.0;
    if let Some((ic, mau_ic)) = icon {
        icon_svg::ve_net(ui, Rect::from_center_size(egui::pos2(x + 7.0, r.center().y), egui::vec2(14.0, 14.0)), ic, Some(mau_ic.unwrap_or(mau_chu).gamma_multiply(mo)), 1.6);
        x += w_icon;
    }
    let tam = r.center().y - g.size().y / 2.0;
    ui.painter().galley(egui::pos2(x, tam), g, mau_chu.gamma_multiply(mo));
    if ph.has_focus() {
        ui.painter().rect_stroke(r, 3.0, Stroke::new(2.0, XANH), StrokeKind::Inside);
    }
    if bat {
        ph.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        ph
    }
}

/// Liên kết chữ (xanh, gạch chân khi rê), có thể đổi màu (vd. "Xoá PIN đã lưu" đỏ).
pub(super) fn link(ui: &mut Ui, chu: &str, mau: Color32) -> Response {
    let g = ui.painter().layout_no_wrap(chu.to_owned(), font(12.5, false), mau);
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
    let g = ui.painter().layout_no_wrap(chu.to_owned(), font(12.5, false), CHU);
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

/// Ô nhập một dòng cao 26, chữ 12,5.
pub(super) fn o_nhap(s: &mut String) -> egui::TextEdit<'_> {
    egui::TextEdit::singleline(s).font(font(12.5, false)).margin(egui::Margin::symmetric(6, 4)).min_size(egui::vec2(0.0, 26.0)).align(egui::Align2::LEFT_CENTER)
}

/// Thẻ viền như Cấu hình Xóa ghim: đầu thẻ (icon · tên đậm · phần phải) rồi nội dung.
pub(super) fn the(ui: &mut Ui, icon: &str, tieu_de: &str, phai: impl FnOnce(&mut Ui), noi_dung: impl FnOnce(&mut Ui)) {
    egui::Frame::new().fill(Color32::WHITE).stroke(Stroke::new(1.0, VIEN_KHUNG)).corner_radius(6).inner_margin(egui::Margin::symmetric(12, 10)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 8.0;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let (o, _) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), Sense::hover());
            icon_svg::ve_net(ui, o, icon, Some(CHU), 1.5);
            ui.label(egui::RichText::new(tieu_de).font(font(13.0, true)).color(CHU));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), phai);
        });
        noi_dung(ui);
    });
}

/// Hộp báo lỗi / cảnh báo: nền + viền theo màu, icon trái, chữ phải (hỗ trợ `RichText` nhiều đoạn qua `LayoutJob`).
pub(super) fn hop_bao(ui: &mut Ui, icon: &str, nen: Color32, vien: Color32, mau_icon: Color32, job: egui::text::LayoutJob) {
    egui::Frame::new().fill(nen).stroke(Stroke::new(1.0, vien)).corner_radius(4).inner_margin(egui::Margin::symmetric(10, 8)).show(ui, |ui| {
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

/// Nút chính cao 32 của thanh dưới: icon ký + chữ đậm trắng trên nền xanh.
pub(super) fn nut_cao_chinh(ui: &mut Ui, chu: &str, bat: bool) -> Response {
    let g = ui.painter().layout_no_wrap(chu.to_owned(), font(13.0, true), Color32::WHITE);
    let (r, ph) = ui.allocate_exact_size(egui::vec2(16.0 + 16.0 + 6.0 + g.size().x + 16.0, 32.0), if bat { Sense::click() } else { Sense::hover() });
    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, bat, chu));
    let nen = if bat && ph.hovered() { Color32::from_rgb(0x1D, 0x4E, 0xD8) } else { XANH };
    let mo = if bat { 1.0 } else { 0.45 };
    ui.painter().rect_filled(r, 3.0, nen.gamma_multiply(mo));
    icon_svg::ve_net(ui, Rect::from_center_size(egui::pos2(r.left() + 16.0 + 8.0, r.center().y), egui::vec2(16.0, 16.0)), "ky", Some(Color32::WHITE.gamma_multiply(mo)), 1.5);
    ui.painter().galley(egui::pos2(r.left() + 16.0 + 22.0, r.center().y - g.size().y / 2.0), g, Color32::WHITE.gamma_multiply(mo));
    if bat {
        ph.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        ph
    }
}

/// Hộp modal rộng `rong` có dải tiêu đề tô màu `nen_dau` (đỏ nhạt khi lỗi) kèm icon; thân do `noi_dung` vẽ.
#[allow(clippy::too_many_arguments)]
pub(super) fn hop_ks<R>(ctx: &egui::Context, id: &'static str, rong: f32, icon: &str, tieu_de: &str, nen_dau: Color32, mau_chu: Color32, noi_dung: impl FnOnce(&mut Ui) -> R) -> egui::ModalResponse<R> {
    let khung = egui::Frame::new().fill(Color32::WHITE).stroke(Stroke::new(1.0, Color32::from_rgb(0xAD, 0xAD, 0xAD))).corner_radius(6).shadow(egui::Shadow { offset: [0, 8], blur: 28, spread: 0, color: Color32::from_black_alpha(56) });
    egui::Modal::new(egui::Id::NULL.with(id)).frame(khung).backdrop_color(Color32::from_black_alpha(64)).show(ctx, |ui| {
        ui.set_width(rong);
        ui.spacing_mut().item_spacing.y = 0.0;
        ui.style_mut().text_styles.insert(egui::TextStyle::Body, font(13.0, false));
        egui::Frame::new().fill(nen_dau).corner_radius(egui::CornerRadius { nw: 6, ne: 6, sw: 0, se: 0 }).inner_margin(egui::Margin { left: 16, right: 16, top: 11, bottom: 10 }).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let (o, _) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), Sense::hover());
                icon_svg::ve_net(ui, o, icon, if icon == "canh_bao" { None } else { Some(mau_chu) }, 1.6);
                ui.add(egui::Label::new(RichText::new(tieu_de).font(font(13.0, true)).color(mau_chu)).truncate());
            });
        });
        crate::giao_dien::khung_hop::ke_ngang(ui, crate::giao_dien::chu_de::VIEN_NHAT);
        noi_dung(ui)
    })
}
