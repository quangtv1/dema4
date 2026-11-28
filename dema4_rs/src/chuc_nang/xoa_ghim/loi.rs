//! Xóa ghim: xoá vết ghim / bấm lỗ / bóng mép trên trang scan theo vùng (góc, cạnh, vẽ tay),
//! giữ nét chữ đen, dấu đỏ / chữ ký xanh (tuỳ chọn) và vùng bảo vệ. Cùng thuật toán XoaGhim (Python).

pub mod ai;
// Một số hàm của bảng nhãn (hoàn tác theo bộ lọc, Enter Nghi xoay, đếm theo bộ lọc) chỉ lưới mới dùng.
#[allow(dead_code)]
pub mod bang_nhan;
pub mod bien_doi;
pub mod gioi_han;
mod hinh_thai;
pub mod kho;
pub mod lo;
pub mod mo_hinh;
pub mod nghieng;
// Các hàm duyệt từng quyết định (`ap_quyet_dinh`, `liet_ke_nghi`, …) không còn dùng ở màn: nhãn đi qua `bang_nhan`.
#[allow(dead_code)]
pub mod quet;
pub mod thao_tac;
pub mod vung;
pub mod xu_ly;
pub mod xuat;

#[cfg(test)]
mod doi_chieu;
