//! Thân chức năng Scan Canon trong trang Cấu hình (chưa có tuỳ chọn để sửa).

use eframe::egui;

use crate::chung::cau_hinh::CauHinhScanCanon;

pub(super) fn ve(ui: &mut egui::Ui, _cfg: &mut CauHinhScanCanon) {
    ui.label("Hồ sơ quét và ngưỡng dò trang trắng sẽ có ở bản sau.");
}
