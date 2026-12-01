//! Lõi PDF của Ký số: đọc, ghi nối bản, khối chữ ký, hình học trang, quét chữ ký, so revision.

pub(crate) mod doc;
pub(crate) mod doi_ban;
pub(crate) mod ghi_noi_ban;
pub(crate) mod hinh_hoc;
pub(crate) mod khoi_chu_ky;
pub(crate) mod quet_chu_ky;
pub(crate) mod va_nguyen_ban;

/// Đọc file mẫu trong `ky_so/tests/fixtures`.
#[cfg(test)]
pub(crate) fn fixture(name: &str) -> Vec<u8> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src/chuc_nang/ky_so/tests/fixtures")
        .join(name);
    std::fs::read(&path).unwrap_or_else(|e| panic!("không đọc được {}: {e}", path.display()))
}
