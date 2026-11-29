//! Nguồn khoá trên macOS: PKCS#11 cho USB token.

use crate::chuc_nang::ky_so::loi::nguon_khoa::{KhoKhongHoTro, NguonKhoa};

/// Nguồn khoá của macOS.
pub(crate) fn nguon() -> Box<dyn NguonKhoa> {
    Box::new(KhoKhongHoTro)
}
