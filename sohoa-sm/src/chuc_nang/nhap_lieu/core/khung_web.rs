//! WebView con nằm trong cửa sổ chính (wry): tạo một lần, sau đó chỉ đổi khung / ẩn hiện. WebView là cửa sổ con
//! của hệ điều hành nên luôn nằm **trên** mọi thứ egui vẽ — màn phải ẩn nó khi có menu, hộp thoại đè lên.
//! Chỉ dùng ở luồng giao diện (WebView không `Send`).

use std::path::PathBuf;

use wry::dpi::{PhysicalPosition, PhysicalSize};
use wry::raw_window_handle::HasWindowHandle;
use wry::{Rect, WebContext, WebView, WebViewBuilder};

use super::KhungDiemAnh;

pub(crate) struct KhungWeb {
    web: WebView,
    /// Nơi lưu cookie / phiên đăng nhập; giữ sống cùng WebView (khai báo sau để huỷ sau WebView).
    _ngu_canh: WebContext,
    hien: bool,
    khung: KhungDiemAnh,
}

fn rect(k: KhungDiemAnh) -> Rect {
    Rect { position: PhysicalPosition::new(k.0, k.1).into(), size: PhysicalSize::new(k.2, k.3).into() }
}

impl KhungWeb {
    /// Tạo WebView con của `cua_so`, mở `url`, đặt ở `khung`. Lỗi: không có cửa sổ thật (test), máy thiếu WebView2 Runtime…
    pub(crate) fn tao(cua_so: &impl HasWindowHandle, url: &str, thu_muc_du_lieu: PathBuf, khung: KhungDiemAnh) -> Result<Self, String> {
        let _ = std::fs::create_dir_all(&thu_muc_du_lieu);
        let mut ngu_canh = WebContext::new(Some(thu_muc_du_lieu));
        let web = WebViewBuilder::new_with_web_context(&mut ngu_canh)
            .with_url(url)
            .with_bounds(rect(khung))
            .with_clipboard(true)
            .with_focused(true)
            .build_as_child(cua_so)
            .map_err(|e| e.to_string())?;
        Ok(Self { web, _ngu_canh: ngu_canh, hien: true, khung })
    }

    /// Đặt khung (điểm ảnh thật) và hiện; chỉ gọi hệ điều hành khi có thay đổi.
    pub(crate) fn hien_tai(&mut self, khung: KhungDiemAnh) {
        if self.khung != khung {
            self.khung = khung;
            let _ = self.web.set_bounds(rect(khung));
        }
        if !self.hien {
            self.hien = true;
            let _ = self.web.set_visible(true);
        }
    }

    /// Ẩn (giữ nguyên trang và phiên đăng nhập); trả bàn phím về cửa sổ chính để phím tắt của app vẫn chạy.
    pub(crate) fn an(&mut self) {
        if self.hien {
            self.hien = false;
            let _ = self.web.set_visible(false);
            let _ = self.web.focus_parent();
        }
    }

    pub(crate) fn tai_lai(&self) {
        let _ = self.web.reload();
    }

    pub(crate) fn mo(&self, url: &str) {
        let _ = self.web.load_url(url);
    }

    pub(crate) fn quay_lai(&self) {
        let _ = self.web.evaluate_script("history.back()");
    }

    pub(crate) fn tien_toi(&self) {
        let _ = self.web.evaluate_script("history.forward()");
    }

    /// Địa chỉ trang đang mở (để mở cùng trang bằng trình duyệt của máy).
    pub(crate) fn dia_chi(&self) -> Option<String> {
        self.web.url().ok().filter(|u| u.starts_with("http"))
    }
}
