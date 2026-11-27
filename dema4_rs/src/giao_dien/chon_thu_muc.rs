//! Mở file / thư mục bằng hệ điều hành và hộp chọn thư mục không chặn giao diện.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};

use eframe::egui;

/// Mở file bằng app mặc định (PDF: trình duyệt / Foxit…), hoặc mở thư mục bằng trình quản lý file
pub(crate) fn mo_bang_he_dieu_hanh(p: &Path) {
    let lenh = if cfg!(windows) { "explorer" } else if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
    let _ = std::process::Command::new(lenh).arg(p).spawn();
}

/// Hộp chọn thư mục: Windows chạy ở luồng riêng để cửa sổ app không đứng hình lúc hộp thoại mở / duyệt ổ mạng;
/// macOS bắt buộc mở trên luồng chính (rfd) nên mở trực tiếp.
pub(crate) fn chon_thu_muc_nen(hien_tai: &str, ctx: &egui::Context) -> Receiver<Option<PathBuf>> {
    let (gui, nhan) = mpsc::channel();
    let dau = PathBuf::from(hien_tai.trim());
    let ctx = ctx.clone();
    let mo = move || {
        let mut hop = rfd::FileDialog::new();
        if dau.is_dir() {
            hop = hop.set_directory(&dau);
        }
        let _ = gui.send(hop.pick_folder());
        // Hộp chọn chạy ở luồng riêng (Windows): đánh thức giao diện để nhận thư mục ngay, không chờ người dùng di chuột
        ctx.request_repaint();
    };
    if cfg!(target_os = "windows") {
        std::thread::spawn(mo);
    } else {
        mo();
    }
    nhan
}
