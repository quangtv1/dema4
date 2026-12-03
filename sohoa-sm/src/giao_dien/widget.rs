//! Widget dùng chung: nút chuẩn, nút ⓧ xoá trong ô, định dạng chữ dòng trạng thái.

use eframe::egui::{self, Color32, Margin, Rect, RichText, Stroke};

use super::chu_de::{co, khung, CHU, CHU_MO, HO_FONT_DAM};

pub(crate) const RONG_NUT: f32 = 80.0;

/// Lề ô đường dẫn có nút ⓧ ở cuối (chừa chỗ bên phải để chữ không chạy dưới nút).
pub(crate) const LE_O_CO_NUT_XOA: Margin = Margin { left: 8, right: 26, top: 4, bottom: 4 };

/// Nút ⓧ (x trong vòng tròn) ở cuối ô đường dẫn `o`; true khi bấm. Rê chuột → đậm lên.
pub(crate) fn nut_xoa_trong_o(ui: &mut egui::Ui, o: egui::Rect, ten: &str) -> bool {
    nut_xoa_tai(ui, egui::pos2(o.right() - 13.0, o.center().y), ten)
}

/// Nút ⓧ tâm `c` (dùng khi đuôi ô đã có thứ khác, vd mũi tên ô chọn).
pub(crate) fn nut_xoa_tai(ui: &mut egui::Ui, c: egui::Pos2, ten: &str) -> bool {
    let ph = ui.interact(egui::Rect::from_center_size(c, egui::vec2(20.0, 20.0)), ui.scope_id().with(("nut_xoa_o", ten)), egui::Sense::click());
    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, ten));
    let net = Stroke::new(1.2, if ph.hovered() { CHU } else { Color32::from_gray(0x99) });
    ui.painter().circle_stroke(c, 7.0, net);
    ui.painter().line_segment([c + egui::vec2(-3.0, -3.0), c + egui::vec2(3.0, 3.0)], net);
    ui.painter().line_segment([c + egui::vec2(3.0, -3.0), c + egui::vec2(-3.0, 3.0)], net);
    ph.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(ten).clicked()
}

pub(crate) fn nut(chu: &str) -> egui::Button<'static> {
    egui::Button::new(chu.to_owned()).min_size(egui::vec2(RONG_NUT, khung(26.0)))
}

pub(crate) fn nut_mau(chu: &str, nen: Color32) -> egui::Button<'static> {
    egui::Button::new(RichText::new(chu.to_owned()).color(Color32::WHITE)).fill(nen).min_size(egui::vec2(RONG_NUT, khung(26.0)))
}

/// Định dạng chữ 12 px của các dòng trạng thái / thông tin.
pub(crate) fn chu_dong(mau: Color32, dam: bool) -> egui::TextFormat {
    let ho = if dam { egui::FontFamily::Name(HO_FONT_DAM.into()) } else { egui::FontFamily::Proportional };
    egui::TextFormat { color: mau, font_id: egui::FontId::new(co(12.0), ho), ..Default::default() }
}

/// Ô chọn như prototype: nền `nen`, viền `vien`, bo 3 px; rê chuột viền đậm hơn.
pub(crate) fn kieu_o_chon(ui: &mut egui::Ui, nen: Color32, vien: Color32) {
    let w = &mut ui.visuals_mut().widgets;
    for v in [&mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
        v.weak_bg_fill = nen;
        v.bg_fill = nen;
        v.corner_radius = egui::CornerRadius::same(3);
        v.bg_stroke = Stroke::new(1.0, vien);
        v.expansion = 0.0;
    }
    w.hovered.bg_stroke = Stroke::new(1.0, Color32::from_gray(0x8A));
}

/// Mũi tên ⌄ nét mảnh của ô chọn (thay tam giác đặc mặc định của egui).
pub(crate) fn mui_ten_chon(ui: &egui::Ui, r: Rect, _: &egui::style::WidgetVisuals, _: bool) {
    let c = r.center();
    let mau = if ui.is_enabled() { Color32::from_gray(0x55) } else { CHU_MO };
    ui.painter().add(egui::Shape::line(vec![c + egui::vec2(-4.5, -2.0), c + egui::vec2(0.0, 2.5), c + egui::vec2(4.5, -2.0)], Stroke::new(1.3, mau)));
}
