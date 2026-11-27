//! Widget dùng chung: nút chuẩn, nút ⓧ xoá trong ô, định dạng chữ dòng trạng thái.

use eframe::egui::{self, Color32, Margin, RichText, Stroke};

use super::chu_de::{CHU, HO_FONT_DAM};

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
    egui::Button::new(chu.to_owned()).min_size(egui::vec2(RONG_NUT, 26.0))
}

pub(crate) fn nut_mau(chu: &str, nen: Color32) -> egui::Button<'static> {
    egui::Button::new(RichText::new(chu.to_owned()).color(Color32::WHITE)).fill(nen).min_size(egui::vec2(RONG_NUT, 26.0))
}

/// Định dạng chữ 12 px của các dòng trạng thái / thông tin.
pub(crate) fn chu_dong(mau: Color32, dam: bool) -> egui::TextFormat {
    let ho = if dam { egui::FontFamily::Name(HO_FONT_DAM.into()) } else { egui::FontFamily::Proportional };
    egui::TextFormat { color: mau, font_id: egui::FontId::new(12.0, ho), ..Default::default() }
}
