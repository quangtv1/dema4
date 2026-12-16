//! Nguồn khoá trên Windows: kho chứng thư và khoá ký trên USB token.
//!
//! - Quét `CurrentUser\My` rồi `LocalMachine\My`, gộp theo thumbprint, ưu tiên bản ký được.
//! - "Có khoá bí mật" và tên provider đọc từ thuộc tính của chứng thư trong kho, **không mở khoá** nên liệt kê
//!   không làm middleware hỏi PIN.
//! - Khoá là token phần cứng khi tên provider chứa dấu hiệu token và không phải provider phần mềm của
//!   Microsoft.
//! - [`StoreKey`]: khoá CNG (`NCryptSignHash`, PKCS#1 v1.5 / ECDSA) hoặc CAPI (`CryptSignHashW`). Mọi lệnh ký
//!   qua một `Mutex` vì token chỉ xử lý một lệnh một lúc. Hộp PIN gắn vào cửa sổ chính.

use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::Mutex;

use zeroize::Zeroizing;

use crate::chuc_nang::ky_so::core::hang_so::{app::VIETNAM_UTC_OFFSET_SECONDS, token};
use crate::chuc_nang::ky_so::core::loi_ky::{ErrorCode, LoiKy, Result};
use crate::chuc_nang::ky_so::core::mat_ma::chuoi::is_trusted_signer;
use crate::chuc_nang::ky_so::core::mat_ma::chung_thu::Cert;
use crate::chuc_nang::ky_so::core::mat_ma::khoa::{ecdsa_raw_to_der, SigAlg};
use crate::chuc_nang::ky_so::core::nguon_khoa::{
    CachNhapPin, CertEntry, CertScan, CertSource, NguonKhoa, SigningKey,
};

use super::ffi_kho as ffi;

/// Vị trí kho chứng thư.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum StoreLocation {
    CurrentUser,
    LocalMachine,
}

/// Nguồn khoá của Windows.
pub(crate) fn nguon() -> Box<dyn NguonKhoa> {
    Box::new(KhoWindows)
}

/// Kho chứng thư Windows (USB token qua middleware KSP / CSP).
#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct KhoWindows;

impl NguonKhoa for KhoWindows {
    fn liet_ke(&self) -> CertScan {
        list_certificates(&is_trusted_signer)
    }

    fn con_cam(&self, thumbprint: &str) -> bool {
        is_present(thumbprint)
    }

    /// Mặc định hộp PIN do middleware của token hiện. Khi chứng thư có PIN đã lưu thì app nhập: `mo` đưa PIN cho
    /// middleware; provider không nhận thì middleware vẫn tự hỏi.
    fn cach_nhap_pin(&self, thumbprint: &str) -> CachNhapPin {
        if crate::chuc_nang::ky_so::core::pin::kho_pin().co(thumbprint) {
            CachNhapPin::App
        } else {
            CachNhapPin::Middleware
        }
    }

    fn mo(&self, thumbprint: &str, pin: Option<&Zeroizing<String>>) -> Result<Box<dyn SigningKey>> {
        let key = StoreKey::open(thumbprint)?;
        if let Some(pin) = pin {
            // Provider không nhận PIN (`NotSupported`) không phải lỗi: middleware tự hỏi lúc ký.
            let _ = key.set_pin(pin.as_str())?;
        }
        Ok(Box::new(key))
    }
}

fn now_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
        .unwrap_or(0)
}

/// `dd/MM/yyyy HH:mm:ss` theo giờ Việt Nam (hiển thị trong thông báo).
pub(crate) fn format_vietnam_time(unix: i64) -> String {
    let secs = unix + i64::from(VIETNAM_UTC_OFFSET_SECONDS);
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{day:02}/{month:02}/{year:04} {:02}:{:02}:{:02}",
        rem / 3600,
        rem % 3600 / 60,
        rem % 60
    )
}

/// Provider là token phần cứng: có dấu hiệu token và không phải provider phần mềm của Microsoft.
pub(crate) fn is_hardware_provider(provider: &str) -> bool {
    let p = provider.to_lowercase();
    !p.is_empty()
        && !token::SOFTWARE_PROVIDER_MARKERS
            .iter()
            .any(|m| p.contains(m))
        && token::HARDWARE_PROVIDER_MARKERS
            .iter()
            .any(|m| p.contains(m))
}

const REASON_NO_KEY: &str =
    "Chứng thư số không có khóa bí mật trên máy này (chỉ xem được, không ký được).";
const REASON_NO_USAGE: &str =
    "Chứng thư số không được cấp quyền ký (KeyUsage thiếu digitalSignature/nonRepudiation).";
const REASON_UNTRUSTED: &str = "Chứng thư số không thuộc CA tin cậy (chain không về Root G1 / G2 của Ban Cơ yếu lẫn \
Root CA quốc gia đã ghim). Chữ ký tạo bằng chứng thư này sẽ bị đánh giá là không hợp lệ.";

fn expired_reason(cert: &Cert) -> String {
    let (from, to) = cert.validity();
    format!(
        "Chứng thư số ngoài thời hạn hiệu lực ({} - {}).",
        format_vietnam_time(from),
        format_vietnam_time(to)
    )
}

/// Quét kho chứng thư. `trusted` quyết định chứng thư có về gốc đã ghim không.
fn list_certificates(trusted: &dyn Fn(&Cert) -> bool) -> CertScan {
    let now = now_unix();
    let mut entries: Vec<CertEntry> = Vec::new();
    let mut diagnostics = Vec::new();
    for (location, source) in [
        (StoreLocation::CurrentUser, CertSource::Local),
        (StoreLocation::LocalMachine, CertSource::Server),
    ] {
        let label = match location {
            StoreLocation::CurrentUser => "CurrentUser\\My",
            StoreLocation::LocalMachine => "LocalMachine\\My",
        };
        let store = match ffi::open_my(location) {
            Ok(store) => store,
            Err(e) => {
                diagnostics.push(format!("{label}: không mở được ({e})"));
                continue;
            }
        };
        let contexts = ffi::enumerate(&store);
        diagnostics.push(format!("{label}: {} chứng thư", contexts.len()));
        for ctx in contexts {
            let Ok(cert) = Cert::from_der(&ctx.der()) else {
                continue;
            };
            let prov = ctx.key_provider();
            let has_secret_key = prov.is_some();
            let provider = prov.map(|p| p.provider).filter(|p| !p.is_empty());
            let is_hardware = provider.as_deref().is_some_and(is_hardware_provider);
            let is_expired = !cert.is_valid_at(now);
            let allows_signing = cert.allows_signing();
            let is_trusted = trusted(&cert);
            let reason = if !has_secret_key {
                Some(REASON_NO_KEY.to_owned())
            } else if is_expired {
                Some(expired_reason(&cert))
            } else if !allows_signing {
                Some(REASON_NO_USAGE.to_owned())
            } else if !is_trusted {
                Some(REASON_UNTRUSTED.to_owned())
            } else {
                None
            };
            let (valid_from, valid_to) = cert.validity();
            entries.push(CertEntry {
                thumbprint: cert.thumbprint(),
                common_name: cert.common_name(),
                title: cert.title(),
                organization: cert.organization(),
                email: cert.email(),
                subject: cert.subject(),
                issuer: cert.issuer(),
                issuer_common_name: cert.issuer_common_name(),
                serial_number: cert.serial_hex(),
                valid_from,
                valid_to,
                source: if is_hardware {
                    CertSource::UsbToken
                } else {
                    source
                },
                key_provider: provider,
                has_secret_key,
                is_expired,
                allows_signing,
                is_trusted,
                can_sign: reason.is_none(),
                reason,
            });
        }
    }
    CertScan {
        certificates: merge(entries),
        diagnostics,
    }
}

/// Gộp theo thumbprint (giữ bản ký được), rồi xếp: ký được trước, sau đó theo tên.
fn merge(entries: Vec<CertEntry>) -> Vec<CertEntry> {
    let mut out: Vec<CertEntry> = Vec::new();
    for entry in entries {
        match out
            .iter_mut()
            .find(|e| e.thumbprint.eq_ignore_ascii_case(&entry.thumbprint))
        {
            Some(existing) if !existing.can_sign && entry.can_sign => *existing = entry,
            Some(_) => {}
            None => out.push(entry),
        }
    }
    out.sort_by(|a, b| {
        b.can_sign.cmp(&a.can_sign).then_with(|| {
            a.common_name
                .to_lowercase()
                .cmp(&b.common_name.to_lowercase())
        })
    });
    out
}

fn find_context(thumbprint: &str) -> Option<ffi::Context> {
    for location in [StoreLocation::CurrentUser, StoreLocation::LocalMachine] {
        let Ok(store) = ffi::open_my(location) else {
            continue;
        };
        for ctx in ffi::enumerate(&store) {
            if Cert::from_der(&ctx.der())
                .is_ok_and(|c| c.thumbprint().eq_ignore_ascii_case(thumbprint))
            {
                return Some(ctx);
            }
        }
    }
    None
}

/// Chứng thư còn trong kho không (theo dõi token bị rút giữa lô).
fn is_present(thumbprint: &str) -> bool {
    find_context(thumbprint).is_some()
}

static WINDOW: AtomicIsize = AtomicIsize::new(0);

/// Đặt cửa sổ cha cho hộp PIN của middleware (gọi một lần khi có cửa sổ chính).
pub(crate) fn set_window_handle(hwnd: isize) {
    WINDOW.store(hwnd, Ordering::SeqCst);
    ffi::set_capi_window(hwnd);
}

/// Khoá ký gắn với một chứng thư trong kho Windows.
pub(crate) struct StoreKey {
    cert: Cert,
    algorithm: SigAlg,
    provider: String,
    hardware: bool,
    _context: ffi::Context,
    key: Mutex<ffi::KeyHandle>,
}

impl std::fmt::Debug for StoreKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StoreKey")
            .field("cert", &self.cert.common_name())
            .field("provider", &self.provider)
            .finish_non_exhaustive()
    }
}

/// HRESULT của thẻ thông minh khi PIN sai / bị khoá (WinSCard, dùng chung cho KSP và CSP).
const SCARD_W_WRONG_CHV: i32 = 0x8010_006B_u32 as i32;
const SCARD_E_INVALID_CHV: i32 = 0x8010_002A_u32 as i32;
const SCARD_W_CHV_BLOCKED: i32 = 0x8010_006C_u32 as i32;

/// Lỗi PIN của middleware thành lỗi nghiệp vụ riêng (để giao diện xoá PIN đã lưu, không tự thử lại).
fn pin_error(code: i32) -> Option<LoiKy> {
    match code {
        SCARD_W_WRONG_CHV | SCARD_E_INVALID_CHV => Some(LoiKy::new(
            ErrorCode::PinIncorrect,
            "Mã PIN của token không đúng. Lưu ý: nhập sai nhiều lần token sẽ bị khoá.",
        )),
        SCARD_W_CHV_BLOCKED => Some(LoiKy::new(
            ErrorCode::PinBlocked,
            "Token đã bị khoá do nhập sai mã PIN quá số lần cho phép. Liên hệ nơi cấp chứng thư để mở khoá (PUK).",
        )),
        _ => None,
    }
}

/// Middleware có nhận mã PIN do ứng dụng đưa vào không.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PinHandoff {
    /// Provider nhận thuộc tính PIN; lúc ký sẽ không hỏi lại (nếu middleware tôn trọng thuộc tính này).
    Accepted,
    /// Provider không nhận; middleware sẽ tự hiện hộp PIN như thường.
    NotSupported,
}

fn token_error(message: impl Into<String>) -> LoiKy {
    LoiKy::new(ErrorCode::SignTokenInvalid, message)
}

impl StoreKey {
    /// Mở khoá của chứng thư có `thumbprint`; chưa ký thử (xem `NguonKhoa::kiem_tra_truoc`).
    pub(crate) fn open(thumbprint: &str) -> Result<Self> {
        let context = find_context(thumbprint).ok_or_else(|| {
            LoiKy::new(
                ErrorCode::CertificateNotFound,
                "Không tìm thấy chứng thư số trên máy. Kiểm tra USB token đã cắm và middleware (VGCA PKI Manager/bit4id xPKI) đã chạy chưa.",
            )
        })?;
        Self::from_context(context)
    }

    fn from_context(context: ffi::Context) -> Result<Self> {
        let cert = Cert::from_der(&context.der())?;
        let prov = context.key_provider().ok_or_else(|| {
            token_error("Chứng thư số không có khóa bí mật trên máy này nên không ký được.")
        })?;
        if !cert.is_valid_at(now_unix()) {
            return Err(token_error(expired_reason(&cert)));
        }
        if !cert.allows_signing() {
            return Err(token_error(REASON_NO_USAGE));
        }
        let algorithm = SigAlg::for_certificate(&cert)
            .ok_or_else(|| token_error("Chứng thư số không dùng thuật toán RSA hoặc ECDSA."))?;
        let key = context.acquire_key().map_err(|e| {
            token_error(format!(
                "Không dùng được khóa bí mật để ký (token chưa cắm, PIN bị hủy, hoặc middleware chưa sẵn sàng): {e}"
            ))
        })?;
        if algorithm == SigAlg::EcdsaSha256 && !key.is_cng() {
            return Err(token_error(
                "Khoá ECDSA trên CSP đời cũ (CAPI) không được hỗ trợ.",
            ));
        }
        let hardware = is_hardware_provider(&prov.provider);
        Ok(Self {
            cert,
            algorithm,
            provider: prov.provider,
            hardware,
            _context: context,
            key: Mutex::new(key),
        })
    }

    pub(crate) fn is_hardware(&self) -> bool {
        self.hardware
    }

    /// Đưa mã PIN cho middleware trước khi ký thử. PIN sai mà provider kiểm ngay thì trả lỗi
    /// `PinIncorrect` / `PinBlocked`; provider không nhận thì trả [`PinHandoff::NotSupported`] và để middleware
    /// tự hỏi. Không ghi PIN vào log hay thông báo.
    pub(crate) fn set_pin(&self, pin: &str) -> Result<PinHandoff> {
        let key = self
            .key
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        match key.set_pin(pin) {
            Ok(()) => Ok(PinHandoff::Accepted),
            Err(e) => match pin_error(e.code) {
                Some(err) => Err(err),
                None => Ok(PinHandoff::NotSupported),
            },
        }
    }
}

impl SigningKey for StoreKey {
    fn certificate(&self) -> &Cert {
        &self.cert
    }

    fn algorithm(&self) -> SigAlg {
        self.algorithm
    }

    fn sign_digest(&self, digest: &[u8; 32]) -> Result<Vec<u8>> {
        let key = self
            .key
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let hwnd = WINDOW.load(Ordering::SeqCst);
        if hwnd != 0 {
            key.set_window(hwnd);
        }
        let rsa = self.algorithm == SigAlg::RsaPkcs1Sha256;
        let raw = key.sign(digest, rsa).map_err(|e| {
            pin_error(e.code).unwrap_or_else(|| {
                LoiKy::new(
                    ErrorCode::SignFailed,
                    format!("Token không ký được: {}", e.message),
                )
            })
        })?;
        if rsa {
            Ok(raw)
        } else {
            ecdsa_raw_to_der(&raw).ok_or_else(|| {
                LoiKy::new(
                    ErrorCode::SignFailed,
                    "Token trả về chữ ký ECDSA không hợp lệ.",
                )
            })
        }
    }

    fn provider(&self) -> String {
        self.provider.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chuc_nang::ky_so::core::mat_ma::xac_minh::{verify_digest_signature, DigestAlg};

    #[test]
    fn nhan_dien_provider_token_phan_cung() {
        assert!(is_hardware_provider("bit4id Universal Middleware Provider"));
        assert!(is_hardware_provider(
            "Microsoft Smart Card Key Storage Provider"
        ));
        assert!(!is_hardware_provider(
            "Microsoft Software Key Storage Provider"
        ));
        assert!(!is_hardware_provider(
            "Microsoft Enhanced RSA and AES Cryptographic Provider"
        ));
        assert!(!is_hardware_provider(""));
    }

    #[test]
    fn dinh_dang_gio_viet_nam() {
        // 2026-11-19 03:00:00 UTC = 10:00 giờ Việt Nam.
        assert_eq!(format_vietnam_time(1_795_057_200), "19/11/2026 10:00:00");
    }

    #[test]
    fn liet_ke_khong_loi_khi_khong_co_chung_thu() {
        let quet = list_certificates(&|_| false);
        assert_eq!(quet.diagnostics.len(), 2, "{:?}", quet.diagnostics);
        for c in &quet.certificates {
            assert_eq!(c.can_sign, c.reason.is_none());
        }
    }

    #[test]
    fn kho_windows_hoi_pin_qua_middleware_va_khong_co_chung_thu_la_loi() {
        let kho = KhoWindows;
        assert_eq!(kho.cach_nhap_pin("ABC"), CachNhapPin::Middleware);
        // Thumbprint không có trong kho: không còn cắm, mở khoá báo không tìm thấy.
        let khong_co = "00".repeat(20);
        assert!(!kho.con_cam(&khong_co));
        let loi = kho.mo(&khong_co, None).err().map(|e| e.code);
        assert_eq!(loi, Some(ErrorCode::CertificateNotFound));
    }

    #[test]
    fn loi_pin_cua_the_thong_minh_thanh_ma_nghiep_vu() {
        assert_eq!(
            pin_error(SCARD_W_WRONG_CHV).map(|e| e.code),
            Some(ErrorCode::PinIncorrect)
        );
        assert_eq!(
            pin_error(SCARD_E_INVALID_CHV).map(|e| e.code),
            Some(ErrorCode::PinIncorrect)
        );
        assert_eq!(
            pin_error(SCARD_W_CHV_BLOCKED).map(|e| e.code),
            Some(ErrorCode::PinBlocked)
        );
        assert!(pin_error(0).is_none());
    }

    fn entry(thumbprint: &str, name: &str, can_sign: bool) -> CertEntry {
        CertEntry {
            thumbprint: thumbprint.to_owned(),
            common_name: name.to_owned(),
            title: String::new(),
            organization: String::new(),
            email: String::new(),
            subject: String::new(),
            issuer: String::new(),
            issuer_common_name: String::new(),
            serial_number: String::new(),
            valid_from: 0,
            valid_to: 0,
            source: CertSource::Local,
            key_provider: None,
            has_secret_key: can_sign,
            is_expired: false,
            allows_signing: true,
            is_trusted: true,
            can_sign,
            reason: (!can_sign).then(|| "x".to_owned()),
        }
    }

    #[test]
    fn gop_theo_thumbprint_giu_ban_ky_duoc_va_xep_ky_duoc_truoc() {
        let gop = merge(vec![
            entry("AA", "Zed", false),
            entry("BB", "Bình", false),
            entry("aa", "Zed", true),
            entry("CC", "An", true),
        ]);
        let ten: Vec<_> = gop.iter().map(|e| (e.common_name.as_str(), e.can_sign)).collect();
        assert_eq!(ten, [("An", true), ("Zed", true), ("Bình", false)]);
    }

    fn ky_va_kiem(khoa: &StoreKey) {
        let digest = [0x5Au8; 32];
        let chu_ky = khoa.sign_digest(&digest).unwrap();
        verify_digest_signature(
            khoa.certificate(),
            DigestAlg::Sha256,
            &digest,
            khoa.algorithm().signature_oid(),
            &chu_ky,
        )
        .unwrap();
        NguonKhoa::kiem_tra_truoc(&KhoWindows, khoa).unwrap();
    }

    /// Tạo khoá tạm (Microsoft Software KSP / CSP) trong kho khoá của người dùng rồi xoá:
    /// `cargo test --release -- --ignored khoa_kho_ky_duoc`.
    #[test]
    #[ignore = "tạo khoá tạm trong kho khoá của người dùng Windows"]
    fn khoa_kho_ky_duoc_bang_cng_rsa_ecdsa_va_capi() {
        for (nhan, tam) in [
            ("CNG RSA", ffi::testkeys::cng(false)),
            ("CNG ECDSA P-256", ffi::testkeys::cng(true)),
            ("CAPI RSA", ffi::testkeys::capi()),
        ] {
            let khoa = StoreKey::from_context(tam.context.duplicate()).unwrap();
            println!(
                "{nhan}: {} | provider {} | {:?}",
                khoa.certificate().common_name(),
                khoa.provider(),
                khoa.algorithm()
            );
            assert!(!khoa.is_hardware());
            // Provider phần mềm của Microsoft không có PIN: đưa PIN không làm hỏng khoá, ký vẫn được.
            let ket_qua = khoa.set_pin("123456").unwrap();
            println!("{nhan}: đưa PIN -> {ket_qua:?}");
            ky_va_kiem(&khoa);
            drop(khoa);
            drop(tam);
        }
    }
}
