//! Giao diện nguồn khoá ký dùng chung cho Windows (kho chứng thư, CNG / CAPI) và macOS (PKCS#11):
//! liệt kê chứng thư, mở khoá, ký digest. Phần còn lại của lõi chỉ thấy các trait này.

use zeroize::Zeroizing;

use crate::chuc_nang::ky_so::core::loi_ky::Result;
use crate::chuc_nang::ky_so::core::mat_ma::chung_thu::Cert;
use crate::chuc_nang::ky_so::core::mat_ma::khoa::SigAlg;

/// Khoá dùng để ký.
pub trait SigningKey: Send + Sync {
    /// Chứng thư của người ký.
    fn certificate(&self) -> &Cert;

    fn algorithm(&self) -> SigAlg;

    /// Ký băm SHA-256 (32 byte). RSA trả về chữ ký PKCS#1 v1.5; ECDSA trả về dạng DER `SEQUENCE { r, s }`.
    fn sign_digest(&self, digest: &[u8; 32]) -> Result<Vec<u8>>;

    /// Tên nhà cung cấp khoá (middleware token, hoặc "khoá phần mềm"), để ghi log và hiển thị.
    fn provider(&self) -> String;
}

/// Nguồn của chứng thư: token phần cứng, kho người dùng, kho máy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CertSource {
    UsbToken,
    Local,
    Server,
}

/// Một chứng thư trong nguồn khoá, kèm lý do không ký được (nếu có).
#[derive(Debug, Clone)]
pub struct CertEntry {
    pub thumbprint: String,
    pub common_name: String,
    /// Chức vụ và cơ quan của chủ thể (rỗng nếu chứng thư không ghi).
    pub title: String,
    pub organization: String,
    /// Email của chủ thể (rỗng nếu chứng thư không ghi).
    pub email: String,
    pub subject: String,
    pub issuer: String,
    pub issuer_common_name: String,
    pub serial_number: String,
    /// Giây Unix.
    pub valid_from: i64,
    pub valid_to: i64,
    pub source: CertSource,
    pub key_provider: Option<String>,
    pub has_secret_key: bool,
    pub is_expired: bool,
    pub allows_signing: bool,
    pub is_trusted: bool,
    pub can_sign: bool,
    pub reason: Option<String>,
}

/// Kết quả liệt kê chứng thư.
#[derive(Debug, Clone, Default)]
pub struct CertScan {
    pub certificates: Vec<CertEntry>,
    /// Thông tin chẩn đoán tiếng Việt (vì sao không thấy chứng thư nào, v.v.).
    pub diagnostics: Vec<String>,
}

/// Ai nhập mã PIN của token.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CachNhapPin {
    /// Middleware của token tự hiện hộp PIN (Windows); app không giữ PIN.
    Middleware,
    /// App hỏi PIN (hoặc lấy từ kho PIN) rồi truyền vào `mo` (macOS).
    App,
}

/// Nguồn các khoá ký.
pub trait NguonKhoa: Send + Sync {
    /// Liệt kê chứng thư; không được làm token hỏi PIN.
    fn liet_ke(&self) -> CertScan;

    /// Chứng thư còn cắm trên máy (theo dõi rút token giữa lô).
    fn con_cam(&self, thumbprint: &str) -> bool;

    fn cach_nhap_pin(&self, thumbprint: &str) -> CachNhapPin;

    /// Mở khoá của chứng thư. `pin` chỉ cần khi `cach_nhap_pin` là `App`.
    fn mo(&self, thumbprint: &str, pin: Option<&Zeroizing<String>>) -> Result<Box<dyn SigningKey>>;

    /// Ký thử 32 byte rồi xác minh bằng khoá công khai trong chứng thư, để báo lỗi (PIN, token) trước khi chạy lô.
    fn kiem_tra_truoc(&self, khoa: &dyn SigningKey) -> Result<()> {
        kiem_tra_truoc_mac_dinh(khoa)
    }
}

/// Ký thử dữ liệu 32 byte ngẫu nhiên và kiểm chữ ký bằng chứng thư của khoá.
fn kiem_tra_truoc_mac_dinh(khoa: &dyn SigningKey) -> Result<()> {
    use crate::chuc_nang::ky_so::core::hang_so::signing::PREFLIGHT_TEST_DATA_BYTES;
    use crate::chuc_nang::ky_so::core::loi_ky::{ErrorCode, LoiKy};
    use crate::chuc_nang::ky_so::core::mat_ma::xac_minh::{verify_digest_signature, DigestAlg};
    use sha2_011::{Digest, Sha256};

    let loi = |m: String| LoiKy::new(ErrorCode::SignFailed, m);
    let mut data = vec![0u8; PREFLIGHT_TEST_DATA_BYTES];
    getrandom03::fill(&mut data).map_err(|e| loi(format!("Không sinh được dữ liệu thử: {e}")))?;
    let digest: [u8; 32] = Sha256::digest(&data).into();
    let signature = khoa.sign_digest(&digest)?;
    verify_digest_signature(
        khoa.certificate(),
        DigestAlg::Sha256,
        &digest,
        khoa.algorithm().signature_oid(),
        &signature,
    )
    .map_err(|_| loi("Chữ ký thử không khớp chứng thư; khoá trên token không đúng chứng thư đã chọn.".into()))
}

/// Nguồn mặc định của hệ điều hành đang chạy.
pub fn nguon_mac_dinh() -> Box<dyn NguonKhoa> {
    #[cfg(windows)]
    {
        super::mat_ma::win::kho::nguon()
    }
    #[cfg(target_os = "macos")]
    {
        super::mat_ma::mac::pkcs11::nguon()
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        Box::new(KhoKhongHoTro)
    }
}

/// Nguồn khoá cho nền tảng chưa hỗ trợ ký: liệt kê rỗng kèm chẩn đoán, không mở được khoá.
#[derive(Debug, Default)]
pub struct KhoKhongHoTro;

impl NguonKhoa for KhoKhongHoTro {
    fn liet_ke(&self) -> CertScan {
        CertScan {
            certificates: Vec::new(),
            diagnostics: vec!["Hệ điều hành này chưa hỗ trợ ký số bằng USB token.".to_owned()],
        }
    }

    fn con_cam(&self, _: &str) -> bool {
        false
    }

    fn cach_nhap_pin(&self, _: &str) -> CachNhapPin {
        CachNhapPin::App
    }

    fn mo(&self, _: &str, _: Option<&Zeroizing<String>>) -> Result<Box<dyn SigningKey>> {
        use crate::chuc_nang::ky_so::core::loi_ky::{ErrorCode, LoiKy};
        Err(LoiKy::new(
            ErrorCode::CertificateNotFound,
            "Hệ điều hành này chưa hỗ trợ ký số bằng USB token.",
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chuc_nang::ky_so::core::mat_ma::thu_pki::TestPki;

    #[test]
    fn kho_khong_ho_tro_liet_ke_rong_va_co_chan_doan() {
        let kho = KhoKhongHoTro;
        let quet = kho.liet_ke();
        assert!(quet.certificates.is_empty());
        assert_eq!(quet.diagnostics.len(), 1);
        assert!(!kho.con_cam("ABC"));
        assert!(kho.mo("ABC", None).is_err());
    }

    #[test]
    fn kiem_tra_truoc_chap_nhan_khoa_dung() {
        let pki = TestPki::new();
        let khoa = pki.software_key();
        assert!(KhoKhongHoTro.kiem_tra_truoc(&khoa).is_ok());
    }

    /// Khoá ký bằng khoá khác với chứng thư đã chọn bị phát hiện trước khi chạy lô.
    #[test]
    fn kiem_tra_truoc_bat_khoa_khong_khop_chung_thu() {
        struct KhoaLech(Box<dyn SigningKey>, Cert);
        impl SigningKey for KhoaLech {
            fn certificate(&self) -> &Cert {
                &self.1
            }
            fn algorithm(&self) -> SigAlg {
                self.0.algorithm()
            }
            fn sign_digest(&self, d: &[u8; 32]) -> Result<Vec<u8>> {
                self.0.sign_digest(d)
            }
            fn provider(&self) -> String {
                "thử".into()
            }
        }
        let a = TestPki::new();
        let lech = KhoaLech(Box::new(a.software_key()), a.ca.clone());
        assert!(KhoKhongHoTro.kiem_tra_truoc(&lech).is_err());
    }
}
