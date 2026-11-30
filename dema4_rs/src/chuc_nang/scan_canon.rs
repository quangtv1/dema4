//! Scan Canon: quét máy Canon DR-G1130 / DR-G1100 ra PDF. TWAIN chạy trong tiến trình con (Windows),
//! `scanimage` (macOS); cả hai nói chung một giao thức sự kiện JSON dòng với app.
#![deny(unsafe_code)]

pub(crate) mod gui;
pub(crate) mod core;
