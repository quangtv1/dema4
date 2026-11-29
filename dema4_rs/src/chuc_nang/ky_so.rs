//! Ký số PDF (PAdES B-T) bằng USB token: lõi xử lý ở `loi` (không dùng egui), màn hình ở `gui`.
//!
//! Trong module này không cho phép `unsafe` và `unwrap` / `expect` / `panic`; `unsafe` chỉ mở lại trong các
//! file `ffi_*.rs` của lớp gọi API hệ điều hành, mỗi khối có `// SAFETY:`.
#![deny(unsafe_code, clippy::unwrap_used, clippy::expect_used, clippy::panic)]
// Test được dùng unwrap / expect / panic
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

pub(crate) mod gui;
// Lõi còn các hàm cho phần kiểm tra chữ ký và đặt vị trí chữ ký, chưa nối vào giao diện; phần giao diện (`gui`) không
// được có mã chết.
#[allow(dead_code)]
pub(crate) mod loi;
