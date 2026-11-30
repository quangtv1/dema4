//! Lưu mã PIN trong Keychain của người dùng (generic password): service cố định, account = thumbprint chuẩn hoá.
//! Không có file nào trên đĩa của app. Keychain có thể hỏi quyền truy cập khi bản chạy chưa được ký mã.

use security_framework::item::{ItemClass, ItemSearchOptions, Limit, SearchResult};
use security_framework::passwords::{delete_generic_password, get_generic_password, set_generic_password};
use zeroize::Zeroizing;

use crate::chuc_nang::ky_so::core::loi_ky::{ErrorCode, LoiKy, Result};
use crate::chuc_nang::ky_so::core::pin::{check_pin, chuan_hoa_thumbprint, KhoPin};

/// Tên service của mục Keychain.
pub(crate) const SERVICE: &str = "vn.saomai.dema4.ky-so.pin";

/// `errSecItemNotFound`.
const KHONG_THAY: i32 = -25300;

/// Kho PIN bằng Keychain.
#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct KhoKeychain;

fn loi_kho(viec: &str, e: &security_framework::base::Error) -> LoiKy {
    LoiKy::new(ErrorCode::System, format!("Keychain không {viec} được mã PIN (mã {}).", e.code()))
}

/// Các account (thumbprint) đang có dưới service của app; không đọc nội dung PIN nên không hỏi quyền.
fn liet_ke_account() -> Result<Vec<String>> {
    let mut tim = ItemSearchOptions::new();
    tim.class(ItemClass::generic_password()).service(SERVICE).load_attributes(true).limit(Limit::All);
    match tim.search() {
        Ok(kq) => Ok(kq
            .iter()
            .filter_map(SearchResult::simplify_dict)
            .filter_map(|mut d| d.remove("acct"))
            .collect()),
        Err(e) if e.code() == KHONG_THAY => Ok(Vec::new()),
        Err(e) => Err(loi_kho("liệt kê", &e)),
    }
}

impl KhoPin for KhoKeychain {
    fn doc(&self, thumbprint: &str) -> Option<Zeroizing<String>> {
        let t = chuan_hoa_thumbprint(thumbprint);
        let byte = Zeroizing::new(get_generic_password(SERVICE, &t).ok()?);
        match String::from_utf8(byte.to_vec()) {
            Ok(s) => Some(Zeroizing::new(s)),
            Err(_) => {
                // Mục hỏng: bỏ để lần sau hỏi lại.
                let _ = delete_generic_password(SERVICE, &t);
                None
            }
        }
    }

    fn luu(&self, thumbprint: &str, pin: &str) -> Result<()> {
        check_pin(pin)?;
        let t = chuan_hoa_thumbprint(thumbprint);
        if t.is_empty() {
            return Err(LoiKy::new(ErrorCode::SignTokenInvalid, "Chưa chọn chứng thư để lưu mã PIN."));
        }
        set_generic_password(SERVICE, &t, pin.as_bytes()).map_err(|e| loi_kho("lưu", &e))
    }

    fn xoa(&self, thumbprint: &str) -> Result<()> {
        match delete_generic_password(SERVICE, &chuan_hoa_thumbprint(thumbprint)) {
            Err(e) if e.code() != KHONG_THAY => Err(loi_kho("xoá", &e)),
            _ => Ok(()),
        }
    }

    fn xoa_het(&self) -> Result<usize> {
        let mut dem = 0;
        for acct in liet_ke_account()? {
            match delete_generic_password(SERVICE, &acct) {
                Ok(()) => dem += 1,
                Err(e) if e.code() == KHONG_THAY => {}
                Err(e) => return Err(loi_kho("xoá", &e)),
            }
        }
        Ok(dem)
    }

    fn co(&self, thumbprint: &str) -> bool {
        // Không đọc nội dung (tránh hộp hỏi quyền chỉ để biết có hay không): tra danh sách account.
        let t = chuan_hoa_thumbprint(thumbprint);
        liet_ke_account().is_ok_and(|l| l.contains(&t))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Chạy tay: Keychain trên CI có thể hỏi quyền. Kiểm thêm bằng
    /// `security find-generic-password -s vn.saomai.dema4.ky-so.pin`.
    #[test]
    #[ignore = "đụng Keychain thật, có thể hỏi quyền"]
    fn keychain_luu_doc_xoa_va_xoa_het() {
        let kho = KhoKeychain;
        let t = "ZZ-KIEM-THU-KY-SO";
        kho.luu(t, "4821-thu").unwrap();
        assert!(kho.co(&t.to_ascii_lowercase()));
        assert_eq!(kho.doc(t).unwrap().as_str(), "4821-thu");
        kho.luu("ZZ-KIEM-THU-HAI", "5555").unwrap();
        assert_eq!(kho.xoa_het().unwrap(), 2);
        assert!(!kho.co(t) && kho.doc(t).is_none());
        kho.xoa(t).unwrap();
    }

    #[test]
    fn pin_khong_hop_le_bi_tu_choi_truoc_khi_cham_keychain() {
        assert_eq!(KhoKeychain.luu("AB", "1").unwrap_err().code, ErrorCode::PinIncorrect);
        assert_eq!(KhoKeychain.luu("  ", "123456").unwrap_err().code, ErrorCode::SignTokenInvalid);
    }
}
