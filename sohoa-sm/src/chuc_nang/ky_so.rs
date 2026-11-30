//! Ký số PDF (PAdES B-T) bằng USB token: lõi xử lý ở `loi` (không dùng egui), màn hình ở `gui`.
//!
//! Trong module này không cho phép `unsafe` và `unwrap` / `expect` / `panic`; `unsafe` chỉ mở lại trong các
//! file `ffi_*.rs` của lớp gọi API hệ điều hành, mỗi khối có `// SAFETY:`.
#![deny(unsafe_code, clippy::unwrap_used, clippy::expect_used, clippy::panic)]
// Test được dùng unwrap / expect / panic
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

pub(crate) mod gui;
// Lõi còn một số mục chưa có đường gọi từ giao diện (lập kế hoạch dấu đỏ / chữ ký tươi, nhúng dữ liệu kiểm tra dài hạn
// vào `/DSS`, một vài trường chỉ đọc của kết quả kiểm tra, mục chỉ dùng trên một hệ điều hành); phần giao diện (`gui`)
// không được có mã chết.
#[allow(dead_code)]
pub(crate) mod core;
