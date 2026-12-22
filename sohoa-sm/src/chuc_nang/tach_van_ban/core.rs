//! Tách văn bản: nhãn trang theo kết quả phân tích (`chung::phan_tich`), cắt PDF thành các văn bản.

pub mod cat_nang_cao;
pub mod dau_ra;
#[cfg(test)]
mod tests_dau_ra;
pub mod chuyen_kho;
pub mod dem_thao_tac;
pub mod nhan;
pub mod phan_tich;
pub mod phien;
pub mod tach;
pub mod van_ban_da_tach;
pub mod thu_tu;
pub mod thong_ke_nguong;
pub mod xoa_ghim_trang;

/// Thư mục mẫu 1 (`temp/function2/mau`) cho các test vàng chạy tay (`cargo test -- --ignored`).
#[cfg(test)]
pub(crate) fn thu_muc_mau() -> Option<std::path::PathBuf> {
    std::env::var_os("DEMA4_MAU_TACH").map(std::path::PathBuf::from)
}
