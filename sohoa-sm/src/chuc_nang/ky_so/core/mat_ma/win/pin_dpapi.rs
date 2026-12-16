//! Mã hoá mã PIN bằng DPAPI phạm vi người dùng hiện tại: chỉ đúng tài khoản Windows này trên máy này giải được.
//! Thumbprint của chứng thư làm entropy phụ nên bản mã của chứng thư này không dùng được cho chứng thư khác.
//! Entropy giữ nguyên định dạng của bản Ký số cũ để PIN lưu bởi bản đó trên cùng máy vẫn giải được.

use base64ct::{Base64, Encoding};
use zeroize::Zeroizing;

use crate::chung::ffi_dpapi as ffi;
use crate::chuc_nang::ky_so::core::loi_ky::{ErrorCode, LoiKy, Result};
use crate::chuc_nang::ky_so::core::pin::{check_pin, chuan_hoa_thumbprint, MaHoaPin};

fn entropy(thumbprint: &str) -> Vec<u8> {
    format!("SaoMai-KySo/pin/{}", chuan_hoa_thumbprint(thumbprint)).into_bytes()
}

/// Bộ mã hoá PIN bằng DPAPI.
#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct PinDpapi;

impl MaHoaPin for PinDpapi {
    /// Mã hoá PIN của chứng thư `thumbprint`; trả chuỗi Base64 để lưu.
    fn seal(&self, thumbprint: &str, pin: &str) -> Result<String> {
        check_pin(pin)?;
        let blob = ffi::protect(pin.as_bytes(), &entropy(thumbprint)).map_err(|e| {
            LoiKy::new(ErrorCode::System, format!("Không mã hoá được mã PIN để lưu ({e})."))
        })?;
        Ok(Base64::encode_string(&blob))
    }

    /// Giải mã PIN đã lưu. Lỗi khi bản mã hỏng, của tài khoản / máy khác, hoặc của chứng thư khác.
    fn open(&self, thumbprint: &str, sealed: &str) -> Result<Zeroizing<String>> {
        let bad = |detail: &str| {
            LoiKy::new(
                ErrorCode::System,
                format!("Không đọc được mã PIN đã lưu ({detail}); hãy nhập lại PIN."),
            )
        };
        let blob = Base64::decode_vec(sealed.trim()).map_err(|_| bad("không phải Base64"))?;
        let plain = ffi::unprotect(&blob, &entropy(thumbprint)).map_err(|e| bad(&e))?;
        let text = String::from_utf8(plain.to_vec()).map_err(|_| bad("không phải UTF-8"))?;
        Ok(Zeroizing::new(text))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seal_va_open_gan_voi_thumbprint() {
        let sealed = PinDpapi.seal("AB12", "123456").unwrap();
        assert!(!sealed.contains("123456"));
        assert_eq!(PinDpapi.open("ab12", &sealed).unwrap().as_str(), "123456");
        assert!(PinDpapi.open("CD34", &sealed).is_err(), "bản mã gắn với thumbprint");
        assert!(PinDpapi.open("AB12", "khong-phai-base64!").is_err());
    }

    #[test]
    fn pin_ngan_hoac_co_ky_tu_dieu_khien_bi_tu_choi() {
        assert!(PinDpapi.seal("AB12", "12").is_err());
        assert!(PinDpapi.seal("AB12", "12\n34").is_err());
    }
}
