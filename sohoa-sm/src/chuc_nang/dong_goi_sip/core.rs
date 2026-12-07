//! Lõi đóng gói SIP: bộ trường + bảng mã (`chuan`), ghép cột Excel (`so_khop`), đọc / ghi Excel (`excel`), kiểm
//! giá trị (`gia_tri`), xem PDF (`pdf`), quét + ghép hồ sơ (`kiem_tra`), sinh XML (`xml`), ghi ZIP + báo cáo (`goi`).

pub mod chuan;
pub mod excel;
pub mod gia_tri;
pub mod goi;
pub mod kiem_tra;
pub mod pdf;
pub mod so_khop;
pub mod xml;

#[cfg(test)]
pub(crate) mod tests;
