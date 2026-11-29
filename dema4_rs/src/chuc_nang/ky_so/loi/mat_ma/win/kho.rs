//! Nguồn khoá trên Windows: kho chứng thư, CNG / CAPI.

use crate::chuc_nang::ky_so::loi::nguon_khoa::{KhoKhongHoTro, NguonKhoa};

/// Nguồn khoá của Windows.
pub(crate) fn nguon() -> Box<dyn NguonKhoa> {
    Box::new(KhoKhongHoTro)
}
