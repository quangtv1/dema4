//! Scan Canon: quét máy Canon DR-G1130 / DR-G1100 ra PDF. TWAIN chạy trong tiến trình con (Windows),
//! `scanimage` (macOS); cả hai nói chung một giao thức sự kiện JSON dòng với app.
#![deny(unsafe_code)]

pub(crate) mod gui;
// Màn quét chưa nối vào lô, backend và xuất PDF nên các phần này chưa có chỗ gọi; bỏ khi màn quét dùng tới.
#[allow(dead_code)]
pub(crate) mod loi;
