//! Khung thanh hỏi duyệt: nền trải hết bề ngang, nội dung 1 hàng căn giữa. Nội dung (nút, nhãn) do từng màn tự vẽ.

use eframe::egui::{self, Color32, Margin};

/// Nền thanh hỏi duyệt nhãn trang nghi trắng.
pub(crate) const NEN_HOI_NGHI_TRANG: Color32 = Color32::from_rgb(0xFF, 0xF4, 0xCC);
/// Nền thanh hỏi duyệt trang nghi xoay.
pub(crate) const NEN_HOI_NGHI_XOAY: Color32 = Color32::from_rgb(0xFD, 0xEB, 0xD8);
/// Nền thanh xác nhận nhãn trong hộp phóng to.
pub(crate) const NEN_HOI_XAC_NHAN: Color32 = Color32::from_rgb(0xEA, 0xF2, 0xFC);

/// Vẽ khung nền `nen` trải hết bề ngang, `noi` vẽ trong 1 hàng ngang. Nội dung căn giữa theo bề rộng hàng đo ở
/// khung hình trước (egui không biết trước bề rộng); đổi bề rộng thì xin vẽ lại 1 khung.
pub(crate) fn thanh_hoi(ui: &mut egui::Ui, nen: Color32, noi: impl FnOnce(&mut egui::Ui)) {
    let id = ui.scope_id().with("thanh_hoi_rong");
    let rong_truoc: Option<f32> = ui.data(|d| d.get_temp(id));
    egui::Frame::new().fill(nen).inner_margin(Margin::symmetric(8, 4)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            if let Some(w) = rong_truoc {
                ui.add_space(((ui.available_width() - w) / 2.0).max(0.0));
            }
            let x0 = ui.cursor().left();
            noi(ui);
            let rong = ui.min_rect().right() - x0;
            if rong_truoc.is_none_or(|w| (w - rong).abs() > 0.5) {
                ui.data_mut(|d| d.insert_temp(id, rong));
                ui.ctx().request_repaint();
            }
        });
    });
}
