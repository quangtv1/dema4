//! Ký số PDF (PAdES B-T) bằng USB token: lõi xử lý ở `loi` (không dùng egui), màn hình ở `gui`.
//!
//! Trong module này không cho phép `unsafe` và `unwrap` / `expect` / `panic`; `unsafe` chỉ mở lại trong các
//! file `ffi_*.rs` của lớp gọi API hệ điều hành, mỗi khối có `// SAFETY:`.
#![deny(unsafe_code, clippy::unwrap_used, clippy::expect_used, clippy::panic)]
// Test được dùng unwrap / expect / panic
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]
// Lõi chưa có nơi gọi cho tới khi màn Ký số được nối vào app; gỡ dòng này khi ghép nối
#![allow(dead_code)]

pub(crate) mod gui;
pub(crate) mod loi;
