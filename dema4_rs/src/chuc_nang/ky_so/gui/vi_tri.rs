//! Vùng xem trang và đặt khung chữ ký (giữa màn làm việc). Hiện chỉ là chỗ giữ: chưa xem trước trang, khung chữ ký đặt
//! theo mẫu của khổ giấy trong cấu hình.

use eframe::egui::{self, RichText};

use super::kieu::{self, font};

/// Vùng giữa: nền xám của vùng xem; `ten_file` = file đang chọn ở danh sách.
pub(super) fn ve(ui: &mut egui::Ui, ten_file: Option<&str>) {
    ui.vertical_centered(|ui| {
        ui.add_space((ui.available_height() / 2.0 - 40.0).max(20.0));
        if let Some(t) = ten_file {
            ui.label(RichText::new(t).font(font(13.0, true)).color(kieu::CHU));
        }
        ui.label(RichText::new("Xem trước trang và kéo khung chữ ký: sắp có.").font(font(12.5, false)).color(kieu::CHU_PHU));
        ui.label(RichText::new("Khung chữ ký hiện đặt theo mẫu của khổ giấy trong Cấu hình › Ký số.").font(font(12.0, false)).color(kieu::CHU_MO));
    });
}
