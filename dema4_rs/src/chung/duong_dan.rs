//! Đường dẫn thư mục kết quả và so đường dẫn cha / con (chuẩn hoá NFC, không phân biệt hoa / thường).

use std::path::{Path, PathBuf};

/// Thư mục kết quả `<cha>/<tên nguồn><hau_to>` (`cha` mặc định = thư mục cha của nguồn). Báo lỗi khi thư mục kết quả
/// nằm trong nguồn — so sau khi chuẩn hoá (NFC, không phân biệt hoa / thường như Windows / macOS).
pub fn thu_muc_ra_hau_to(nguon: &Path, cha: Option<&Path>, hau_to: &str) -> Result<PathBuf, String> {
    let ten = nguon.file_name().ok_or("thư mục nguồn không có tên")?.to_string_lossy().into_owned();
    let cha = match cha {
        Some(c) => c.to_path_buf(),
        None => nguon.parent().ok_or("thư mục nguồn không có thư mục cha")?.to_path_buf(),
    };
    let ra = cha.join(format!("{ten}{hau_to}"));
    if nam_trong(&ra, nguon) {
        return Err(format!("thư mục lưu kết quả {} nằm trong thư mục nguồn — lần quét sau sẽ lẫn kết quả", ra.display()));
    }
    Ok(ra)
}

/// `con` nằm trong (hoặc là) `cha`: so từng phần đường dẫn tuyệt đối sau khi chuẩn hoá NFC + chữ thường.
pub fn nam_trong(con: &Path, cha: &Path) -> bool {
    let chuan = |p: &Path| -> Vec<String> {
        std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf()).components().map(|c| crate::chung::duong_dan::nfc(&c.as_os_str().to_string_lossy()).to_lowercase()).collect()
    };
    chuan(con).starts_with(&chuan(cha))
}

/// Unicode NFC: Drive trên macOS đặt tên tiếng Việt dạng tách dấu (NFD), Windows dạng dựng sẵn (NFC) —
/// không chuẩn hoá thì cùng 1 hồ sơ ra 2 khoá khác nhau giữa 2 máy.
pub fn nfc(s: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    s.nfc().collect()
}

/// Chuẩn hoá đường dẫn trong file: bỏ khoảng trắng hai đầu, `\` → `/`, NFC.
pub fn chuan_duong_dan(p: &str) -> String {
    nfc(&p.trim().replace('\\', "/"))
}
