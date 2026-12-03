//! Mẩu bảng dùng chung (cột trái các màn): dải tiêu đề, ô chữ / số, vạch dòng.

use eframe::egui::{self, Color32, Rect, RichText, Stroke};

use crate::giao_dien::chu_de::{NEN_TAB_CHON, NEN_TIEU_DE, VIEN_NHAT};

/// Chiều cao đầu bảng và dòng bảng (theo cỡ chữ: khung chứa chữ đổi nửa mức của chữ).
pub(crate) fn cao_dau_bang() -> f32 {
    crate::giao_dien::chu_de::khung(28.0)
}

pub(crate) fn cao_dong_bang() -> f32 {
    crate::giao_dien::chu_de::khung(28.0)
}
/// Vạch mảnh giữa các dòng bảng (#F0F0F0).
pub(crate) const VACH_DONG: Color32 = Color32::from_rgb(0xF0, 0xF0, 0xF0);

/// Trước `TableBuilder` của cột trái: nền xám dải tiêu đề + viền dưới, dòng chọn nền xanh nhạt, bỏ khoảng cách dọc.
pub(crate) fn bat_dau_bang(ui: &mut egui::Ui) {
    let dau = Rect::from_min_size(ui.cursor().min, egui::vec2(ui.available_width(), cao_dau_bang()));
    ui.painter().rect_filled(dau, 0.0, NEN_TIEU_DE);
    ui.painter().hline(dau.x_range(), dau.bottom() - 0.5, Stroke::new(1.0, VIEN_NHAT));
    ui.visuals_mut().selection.bg_fill = NEN_TAB_CHON;
    // Cột sát nhau (lề chữ nằm trong ô) để vạch dòng và nền dòng chọn liền một dải
    ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
    // Chữ trong ô không bắt chuột (mặc định egui cho bôi chọn chữ) → bấm chỗ nào trên dòng cũng chọn dòng
    ui.style_mut().interaction.selectable_labels = false;
}

/// Lề chữ hai bên trong ô bảng.
pub(crate) const LE_O_BANG: f32 = 5.0;

/// Ô bảng cột trái: số canh giữa (`giua`), chữ canh trái.
pub(crate) fn o_so(ui: &mut egui::Ui, chu: RichText, giua: bool) {
    if giua {
        ui.centered_and_justified(|ui| {
            ui.add(egui::Label::new(chu).truncate());
        });
    } else {
        ui.add_space(LE_O_BANG);
        ui.add(egui::Label::new(chu).truncate());
    }
}

/// Vạch dưới ô.
pub(crate) fn ke_duoi(ui: &egui::Ui, mau: Color32) {
    let r = ui.max_rect();
    ui.painter().hline(r.x_range(), r.bottom() - 0.5, Stroke::new(1.0, mau));
}
