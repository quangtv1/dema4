//! Giao diện Scan Canon.

use eframe::egui;

use crate::giao_dien::gan_day::MucGanDay;
use crate::giao_dien::man_dau::{self, BamManDau};

pub(crate) mod man_quet;

/// Tiêu đề cửa sổ khi ở màn Scan Canon.
pub const TIEU_DE: &str = "Scan Canon (Giải pháp số Sao Mai)";

/// Màn Scan Canon. Hiện chỉ có màn đầu: chưa nối máy quét nên nút Quét chưa làm gì.
#[derive(Default)]
pub struct ManScanCanon;

impl ManScanCanon {
    pub fn ve(&mut self, ui: &mut egui::Ui) -> Option<BamManDau> {
        man_dau::ve(ui, &man_dau::SCAN_CANON)
    }

    /// Đang quét hoặc xuất PDF (khoá chuyển màn, hỏi khi đóng app).
    pub fn dang_ban(&self) -> bool {
        false
    }

    /// Dòng "Gần đây" của màn (thư mục đích vừa lưu); chưa có việc nào ghi.
    pub fn muc_gan_day(&self) -> Option<MucGanDay> {
        None
    }
}
