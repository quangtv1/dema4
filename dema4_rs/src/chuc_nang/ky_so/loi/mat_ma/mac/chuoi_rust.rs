//! Kiểm chuỗi chứng thư trên macOS bằng Rust thuần.

use crate::chuc_nang::ky_so::loi::loi_ky::{ErrorCode, LoiKy, Result};
use crate::chuc_nang::ky_so::loi::mat_ma::chuoi::ChainCheck;
use crate::chuc_nang::ky_so::loi::mat_ma::chung_thu::Cert;

/// Chưa kiểm được chuỗi trên macOS; người gọi hiểu là "chưa kết luận về chuỗi".
pub(crate) fn validate(_: &Cert, _: &[Cert], _: Option<i64>, _: bool) -> Result<ChainCheck> {
    Err(LoiKy::new(
        ErrorCode::InternalError,
        "Chưa kiểm được chuỗi chứng thư trên macOS.",
    ))
}
