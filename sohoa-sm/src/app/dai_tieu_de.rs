//! Dải tiêu đề tự vẽ trên macOS (thay chữ đậm của thanh tiêu đề hệ thống).

use eframe::egui::{self, Color32};

use super::UngDungChinh;
use crate::giao_dien::chu_de::NEN_TAB;

/// Cao dải tiêu đề tự vẽ trên macOS (bằng thanh tiêu đề hệ thống).
const CAO_DAI_TIEU_DE: f32 = 28.0;
/// Tự vẽ tiêu đề chữ thường thay chữ đậm của hệ thống — chỉ macOS.
pub(super) const TIEU_DE_RIENG: bool = cfg!(target_os = "macos");

impl UngDungChinh {
    /// Dải tiêu đề tự vẽ (macOS): chữ thường giữa dải, chừa chỗ 3 nút cửa sổ bên trái; kéo để di chuyển cửa sổ,
    /// bấm đúp để phóng to / thu lại như thanh tiêu đề hệ thống.
    pub(super) fn dai_tieu_de(&mut self, ui: &mut egui::Ui) {
        egui::Panel::top("tieu_de_rieng").exact_size(CAO_DAI_TIEU_DE).frame(egui::Frame::new().fill(NEN_TAB)).show(ui, |ui| {
            let o = ui.max_rect();
            let ph = ui.interact(o, ui.scope_id().with("keo_cua_so"), egui::Sense::click_and_drag());
            if ph.drag_started() {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
            }
            if ph.double_clicked() {
                let to = ui.ctx().input(|i| i.viewport().maximized.unwrap_or(false));
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Maximized(!to));
            }
            ui.painter().text(o.center(), egui::Align2::CENTER_CENTER, self.tieu_de_da_dat, egui::FontId::proportional(crate::giao_dien::chu_de::co(13.0)), Color32::from_gray(0x44));
        });
    }
}
