//! Tách văn bản: đọc mã vạch tờ index, đoán hướng trang scan, cắt PDF thành các văn bản.

pub(crate) use crate::chung::pdf::anh;
pub(crate) use crate::chung::pdf::cache_trang;
pub mod chuyen_kho;
pub(crate) use crate::chung::kho;
pub(crate) use crate::chung::pdf::cat as cat_pdf;
pub mod chi_so_trang;
pub mod doc_ma;
pub(crate) use crate::chung::du_lieu_an;
pub mod dung_luong;
pub mod hang_doi;
pub mod huong_trang;
pub(crate) use crate::chung::moc_sua;
pub mod nhan;
pub mod phan_tich;
pub mod phien;
pub mod tach;
pub mod thong_ke_nguong;

/// Thư mục mẫu 1 (`temp/function2/mau`) cho các test vàng chạy tay (`cargo test -- --ignored`).
#[cfg(test)]
pub(crate) fn thu_muc_mau() -> Option<std::path::PathBuf> {
    std::env::var_os("DEMA4_MAU_TACH").map(std::path::PathBuf::from)
}
