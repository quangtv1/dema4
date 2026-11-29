//! Backend TWAIN 2.x (Windows): máy trạng thái, FFI tới DSM, tiến trình con.

pub(crate) mod con;
#[cfg(windows)]
#[allow(unsafe_code)]
pub(crate) mod dsm_windows;
#[cfg(windows)]
#[allow(unsafe_code)]
pub(crate) mod ffi;
pub(crate) mod may_trang_thai;
