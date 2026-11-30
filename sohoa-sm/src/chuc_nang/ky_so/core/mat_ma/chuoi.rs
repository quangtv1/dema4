//! Kiểm chuỗi chứng thư tới Root G1 / Root G2 đã ghim và tình trạng thu hồi.
//! Việc dựng chuỗi do hệ điều hành đảm nhiệm: Windows qua CryptoAPI (`win::chuoi`), macOS bằng Rust thuần
//! (`mac::chuoi_rust`). Hệ điều hành khác không kiểm được chuỗi.

use crate::chuc_nang::ky_so::core::loi_ky::Result;
use crate::chuc_nang::ky_so::core::mat_ma::chung_thu::Cert;

/// Tình trạng thu hồi.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Revocation {
    NotChecked,
    Good,
    Revoked,
    /// Không tải được CRL/OCSP (mất mạng, máy chủ CA không trả lời).
    Unknown,
}

/// Kết quả kiểm chuỗi.
#[derive(Debug, Clone)]
pub struct ChainCheck {
    /// Chuỗi về một gốc đã ghim và mọi chữ ký trong chuỗi đúng.
    pub trusted: bool,
    /// "Root G1" hoặc "Root G2".
    pub root: Option<&'static str>,
    /// Mọi chứng thư trong chuỗi còn hiệu lực ở thời điểm kiểm.
    pub time_valid: bool,
    pub revocation: Revocation,
    /// Ngày thu hồi (giây Unix) khi `revocation` là `Revoked` và nguồn cho biết ngày.
    pub revoked_at: Option<i64>,
    /// Từ chứng thư được kiểm tới gốc.
    pub elements: Vec<Cert>,
    /// Mô tả tiếng Việt các vấn đề (rỗng nếu không có).
    pub problems: Vec<String>,
}

/// Kiểm chuỗi của `cert` tại thời điểm `at_unix` (None = bây giờ). `extra`: chứng thư kèm theo (ví dụ trong CMS).
pub fn kiem(
    cert: &Cert,
    extra: &[Cert],
    at_unix: Option<i64>,
    check_revocation: bool,
) -> Result<ChainCheck> {
    #[cfg(windows)]
    {
        super::win::chuoi::validate(cert, extra, at_unix, check_revocation)
    }
    #[cfg(target_os = "macos")]
    {
        super::mac::chuoi_rust::validate(cert, extra, at_unix, check_revocation)
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        use crate::chuc_nang::ky_so::core::loi_ky::{ErrorCode, LoiKy};
        let _ = (cert, extra, at_unix, check_revocation);
        Err(LoiKy::new(
            ErrorCode::InternalError,
            "Chưa kiểm được chuỗi chứng thư trên hệ điều hành này.",
        ))
    }
}

/// Chứng thư người ký có chuỗi về CA Ban Cơ yếu ở thời điểm hiện tại (không kiểm thu hồi).
pub fn is_trusted_signer(cert: &Cert) -> bool {
    kiem(cert, &[], None, false).is_ok_and(|r| r.trusted && r.time_valid)
}

/// CA trung gian (không gồm gốc) để nhúng vào CMS cùng chứng thư người ký.
pub fn intermediates_for(cert: &Cert) -> Vec<Cert> {
    kiem(cert, &[], None, false)
        .map(|r| {
            let n = r.elements.len();
            r.elements
                .into_iter()
                .skip(1)
                .take(n.saturating_sub(2))
                .collect()
        })
        .unwrap_or_default()
}
