//! Xóa ghim: xoá vết ghim / bấm lỗ / bóng mép trên trang scan theo vùng (góc, cạnh, vẽ tay),
//! giữ nét chữ đen, dấu đỏ / chữ ký xanh (tuỳ chọn) và vùng bảo vệ. Cùng thuật toán XoaGhim (Python).

pub mod ai;
// Chưa nối vào màn; bỏ allow khi màn dùng mô hình.
#[allow(dead_code)]
pub mod bang_nhan;
pub mod bien_doi;
pub mod gioi_han;
mod hinh_thai;
pub mod kho;
pub mod lo;
pub mod mo_hinh;
pub mod nghieng;
pub mod quet;
pub mod thao_tac;
pub mod vung;
pub mod xu_ly;
pub mod xuat;

#[cfg(test)]
mod doi_chieu;
