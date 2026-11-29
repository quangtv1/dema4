//! Tab "Kiểm tra chữ ký". Hiện chỉ là chỗ giữ cho phần kiểm tra chữ ký của màn Ký số.

use eframe::egui::{self, RichText};

use super::kieu::{self, font};

pub(super) fn ve(ui: &mut egui::Ui) {
    ui.vertical_centered(|ui| {
        ui.add_space((ui.available_height() / 2.0 - 40.0).max(20.0));
        ui.label(RichText::new("Kiểm tra chữ ký").font(font(14.0, true)).color(kieu::CHU));
        ui.label(RichText::new("Kiểm tra file PDF đã ký (không tính lượt): sắp có.").font(font(12.5, false)).color(kieu::CHU_PHU));
    });
}
