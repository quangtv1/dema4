//! Ô chọn (combo) và ô số kiểu Xóa ghim: nền nút `#f6f7f8`, viền `#c9ccd1` bo 4, mũi ⌄ như `<select>`, cao bằng nút
//! (28). Dùng cho Scan Canon; màn khác giữ widget riêng.

use eframe::egui::{self, Color32, CornerRadius, FontId, Rect, Stroke, StrokeKind, Ui};

use crate::giao_dien::chu_de::{co, khung};

/// Chiều cao ô, bằng nút thường.
pub(crate) const CAO: f32 = 28.0;
const CO_CHU: f32 = 12.5;
const NEN: Color32 = Color32::from_rgb(0xf6, 0xf7, 0xf8);
const NEN_RE: Color32 = Color32::from_rgb(0xec, 0xee, 0xf0);
const VIEN: Color32 = Color32::from_rgb(0xc9, 0xcc, 0xd1);
const CHU: Color32 = Color32::from_rgb(0x1f, 0x23, 0x28);
const NEN_SO: Color32 = Color32::from_rgb(0xf8, 0xf9, 0xfa);
const VIEN_SO: Color32 = Color32::from_rgb(0xd0, 0xd4, 0xd9);

/// Kiểu ô chọn và danh sách thả; dùng cả với `Popup::style`.
pub(crate) fn kieu(s: &mut egui::Style) {
    s.spacing.interact_size.y = khung(CAO);
    s.spacing.button_padding = egui::vec2(8.0, 4.0);
    s.text_styles.insert(egui::TextStyle::Button, FontId::proportional(co(CO_CHU)));
    s.text_styles.insert(egui::TextStyle::Body, FontId::proportional(co(CO_CHU)));
    let v = &mut s.visuals;
    v.selection.bg_fill = Color32::from_rgb(0x25, 0x63, 0xeb);
    v.widgets.inactive.weak_bg_fill = NEN;
    v.widgets.hovered.weak_bg_fill = NEN_RE;
    v.widgets.open.weak_bg_fill = NEN_RE;
    for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
        w.bg_stroke = Stroke::new(1.0, VIEN);
        w.fg_stroke.color = CHU;
        w.corner_radius = CornerRadius::same(4);
    }
    v.menu_corner_radius = CornerRadius::same(4);
    v.window_fill = Color32::WHITE;
    v.window_stroke = Stroke::new(1.0, Color32::from_rgb(0xd5, 0xd8, 0xdc));
    v.popup_shadow = egui::Shadow { offset: [0, 6], blur: 18, spread: 0, color: Color32::from_black_alpha(41) };
}

/// Mũi ⌄ của ô chọn: cùng icon `caret` 8×8 với ô chọn máy scan cho đồng bộ.
fn mui_ten(ui: &Ui, r: Rect, _: &egui::style::WidgetVisuals, _: bool) {
    let c = egui::pos2(r.right() - 2.0, r.center().y);
    crate::giao_dien::icon_svg::ve(ui, Rect::from_center_size(c, egui::vec2(8.0, 8.0)), "caret", Some(Color32::from_rgb(0x4b, 0x55, 0x63)));
}

/// Ô chọn một trong `ds` (giá trị, chữ hiện); `ten` là nhãn truy cập. Trả `true` khi đổi giá trị.
pub(crate) fn combo<T: PartialEq + Clone>(ui: &mut Ui, id: &str, gt: &mut T, ds: &[(T, String)], ten: &str, rong: f32) -> bool {
    let ds: Vec<(T, String, Option<&str>)> = ds.iter().map(|(v, t)| (v.clone(), t.clone(), None)).collect();
    combo_khoa(ui, id, gt, &ds, ten, rong)
}

/// Như `combo`, mục có lý do (phần tử thứ ba) bị khoá: không chọn được, rê chuột hiện lý do.
pub(crate) fn combo_khoa<T: PartialEq + Clone>(ui: &mut Ui, id: &str, gt: &mut T, ds: &[(T, String, Option<&str>)], ten: &str, rong: f32) -> bool {
    let mut doi = false;
    let hien = ds.iter().find(|(v, _, _)| v == gt).map(|(_, t, _)| t.clone()).unwrap_or_default();
    ui.scope(|ui| {
        kieu(ui.style_mut());
        let r = egui::ComboBox::from_id_salt(id).icon(mui_ten).width(rong).selected_text(hien).show_ui(ui, |ui| {
            for (v, t, khoa) in ds {
                let o = ui.add_enabled(khoa.is_none(), egui::Button::selectable(v == gt, t.as_str()));
                let o = match khoa {
                    Some(ly_do) => o.on_disabled_hover_text(*ly_do),
                    None => o,
                };
                if o.clicked() && v != gt {
                    *gt = v.clone();
                    doi = true;
                }
            }
        });
        r.response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, ten));
        r.response.on_hover_text(ten);
    });
    doi
}

/// Ô số nguyên trong `khoang` kèm hậu tố (vd "%"): nền `#f8f9fa`, viền `#d0d4d9`, gõ trực tiếp hoặc kéo. Trả phản hồi
/// của `DragValue` (dùng `.labelled_by` để gắn nhãn).
pub(crate) fn o_so(ui: &mut Ui, v: &mut u8, khoang: std::ops::RangeInclusive<u8>, hau_to: &str, rong: f32) -> egui::Response {
    let (o, _) = ui.allocate_exact_size(egui::vec2(rong, khung(CAO)), egui::Sense::hover());
    ui.painter().rect(o, 4.0, NEN_SO, Stroke::new(1.0, VIEN_SO), StrokeKind::Inside);
    let mut con = ui.new_child(egui::UiBuilder::new().max_rect(o.shrink2(egui::vec2(8.0, 1.0))).layout(egui::Layout::left_to_right(egui::Align::Center)));
    let w = &mut con.visuals_mut().widgets;
    for k in [&mut w.inactive, &mut w.hovered, &mut w.active] {
        k.bg_fill = Color32::TRANSPARENT;
        k.weak_bg_fill = Color32::TRANSPARENT;
        k.bg_stroke = Stroke::NONE;
        k.fg_stroke.color = CHU;
    }
    con.style_mut().override_font_id = Some(FontId::proportional(co(CO_CHU)));
    con.spacing_mut().button_padding = egui::vec2(0.0, 0.0);
    con.add(egui::DragValue::new(v).range(khoang).speed(0.3).suffix(hau_to))
}
