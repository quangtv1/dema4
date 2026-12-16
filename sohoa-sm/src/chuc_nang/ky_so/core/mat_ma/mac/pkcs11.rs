//! Nguồn khoá của macOS: USB token qua PKCS#11 (thư viện driver của nhà sản xuất, nạp bằng `cryptoki`).
//!
//! Không đăng nhập khi liệt kê chứng thư. PIN do ứng dụng giữ và truyền vào `mo`; token có đường nhập PIN riêng
//! (PIN pad) thì đăng nhập không kèm PIN. Nếu không nạp được driver nào hoặc không có token, nguồn liệt kê rỗng
//! kèm chẩn đoán, màn Ký số hiểu là chỉ kiểm tra chữ ký được.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

use cryptoki::context::{CInitializeArgs, CInitializeFlags, Pkcs11};
use cryptoki::error::{Error as LoiCryptoki, RvError};
use cryptoki::mechanism::{Mechanism, MechanismType};
use cryptoki::object::{Attribute, AttributeType, ObjectClass, ObjectHandle};
use cryptoki::session::{Session, UserType};
use cryptoki::slot::Slot;
use cryptoki::types::AuthPin;
use zeroize::Zeroizing;

use crate::chuc_nang::ky_so::core::loi_ky::{ErrorCode, LoiKy, Result};
use crate::chuc_nang::ky_so::core::mat_ma::chuoi;
use crate::chuc_nang::ky_so::core::mat_ma::chung_thu::Cert;
use crate::chuc_nang::ky_so::core::mat_ma::khoa::{ecdsa_raw_to_der, SigAlg};
use crate::chuc_nang::ky_so::core::mat_ma::mac::chuoi_rust::la_ca;
use crate::chuc_nang::ky_so::core::nguon_khoa::{
    CachNhapPin, CertEntry, CertScan, CertSource, NguonKhoa, SigningKey,
};

/// Thông báo khi macOS không có đường ký: màn Ký số dùng làm trạng thái "chỉ kiểm tra chữ ký".
pub(crate) const CHI_KIEM_TRA_CHU_KY: &str = "Chưa ký được trên máy này (không có driver USB token cho macOS hoặc chưa cắm token); \
     vẫn kiểm tra chữ ký được.";

/// Một thư viện PKCS#11 có thể có trên máy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct UngVien {
    pub ten: String,
    pub duong_dan: PathBuf,
    /// Đã kiểm bằng token thật chưa (SafeNet, VNPT-CA chưa).
    pub da_kiem: bool,
}

/// Danh sách module dò theo thứ tự: đường dẫn người dùng thêm, bit4id, SafeNet, rồi VNPT-CA. Viettel-CA chưa có
/// đường dẫn cố định (bộ cài macOS chưa kiểm), người dùng thêm trong Cấu hình.
pub(crate) fn danh_sach_module(them: &[PathBuf]) -> Vec<UngVien> {
    let co_dinh: [(&str, &str, bool); 5] = [
        (
            "bit4id",
            "/Applications/PKIManager-bit4id.app/Contents/Resources/etc/libbit4xpki.dylib",
            true,
        ),
        ("bit4id", "/usr/local/lib/libbit4xpki.dylib", true),
        ("SafeNet eToken", "/usr/local/lib/libeTPkcs11.dylib", false),
        (
            "SafeNet eToken",
            "/Library/Frameworks/eToken.framework/Versions/Current/libeToken.dylib",
            false,
        ),
        // VNPT-CA Token Manager 1.0.1 cho macOS: thư viện universal (x86_64 + arm64) nằm trong gói ứng dụng.
        (
            "VNPT-CA",
            "/Applications/VNPT-CA Token Manager.app/Contents/Resources/libvnptca_p11_v8.dylib",
            false,
        ),
    ];
    let mut out: Vec<UngVien> = Vec::new();
    let mut them_vao = |ten: String, duong_dan: PathBuf, da_kiem: bool| {
        if !out.iter().any(|u| u.duong_dan == duong_dan) {
            out.push(UngVien { ten, duong_dan, da_kiem });
        }
    };
    for p in them {
        let ten = p
            .file_name()
            .map_or_else(|| "PKCS#11".to_owned(), |n| n.to_string_lossy().into_owned());
        them_vao(ten, p.clone(), true);
    }
    for (ten, path, da_kiem) in co_dinh {
        them_vao(ten.to_owned(), PathBuf::from(path), da_kiem);
    }
    out
}

const CPU_ARM64: u32 = 0x0100_000C;
const CPU_X86_64: u32 = 0x0100_0007;

/// Kiến trúc CPU của tiến trình này theo mã Mach-O.
fn cpu_hien_tai() -> u32 {
    if cfg!(target_arch = "aarch64") {
        CPU_ARM64
    } else {
        CPU_X86_64
    }
}

/// Các kiến trúc trong header Mach-O (thin hoặc universal). `None` nếu không phải Mach-O.
fn kien_truc_mach_o(head: &[u8]) -> Option<Vec<u32>> {
    let u32_be = |o: usize| head.get(o..o + 4).map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]));
    let u32_le = |o: usize| head.get(o..o + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    match u32_be(0)? {
        magic @ (0xCAFE_BABE | 0xCAFE_BABF) => {
            let stride = if magic == 0xCAFE_BABE { 20 } else { 32 };
            let n = usize::try_from(u32_be(4)?).ok().filter(|n| *n <= 16)?;
            (0..n).map(|i| u32_be(8 + i * stride)).collect()
        }
        // Mach-O 64 bit little-endian: các byte đầu là CF FA ED FE, đọc big-endian ra 0xCFFAEDFE.
        0xCFFA_EDFE => Some(vec![u32_le(4)?]),
        0xCEFA_EDFE => Some(vec![u32_le(4)?]),
        _ => None,
    }
}

/// Báo lỗi dễ hiểu nếu thư viện không có bản cho CPU của tiến trình này. Không phải Mach-O thì để `dlopen` quyết định.
fn kiem_kien_truc(head: &[u8], can: u32) -> std::result::Result<(), String> {
    let Some(co) = kien_truc_mach_o(head) else {
        return Ok(());
    };
    if co.contains(&can) {
        return Ok(());
    }
    Err(if can == CPU_ARM64 {
        "Driver token chỉ có bản Intel, cần bản cho Apple Silicon (arm64).".to_owned()
    } else {
        "Driver token chỉ có bản Apple Silicon, cần bản Intel (x86_64).".to_owned()
    })
}

fn doc_dau_file(path: &Path) -> std::io::Result<Vec<u8>> {
    use std::io::Read;
    let mut buf = vec![0u8; 8 + 32 * 16];
    let n = std::fs::File::open(path)?.read(&mut buf)?;
    buf.truncate(n);
    Ok(buf)
}

/// Đổi lỗi `cryptoki` sang lỗi nghiệp vụ. Không đưa PIN hay dữ liệu bí mật vào thông báo.
fn anh_xa_loi(e: &LoiCryptoki, viec: &str) -> LoiKy {
    match e {
        LoiCryptoki::Pkcs11(RvError::PinIncorrect, _) => LoiKy::from_code(ErrorCode::PinIncorrect),
        LoiCryptoki::Pkcs11(RvError::PinLocked, _) => LoiKy::from_code(ErrorCode::PinBlocked),
        LoiCryptoki::Pkcs11(
            RvError::DeviceRemoved
            | RvError::TokenNotPresent
            | RvError::SessionHandleInvalid
            | RvError::SessionClosed
            | RvError::DeviceError,
            _,
        ) => LoiKy::from_code(ErrorCode::TokenRemoved),
        other => LoiKy::new(ErrorCode::SignFailed, format!("{viec}: {other}")),
    }
}

/// Chứng thư (DER) và `CKA_ID` của nó.
type DerVaId = (Vec<u8>, Vec<u8>);

/// Module đã nạp và khởi tạo.
struct DaNap {
    ten: String,
    ctx: Pkcs11,
}

impl Drop for DaNap {
    fn drop(&mut self) {
        // Báo driver ngừng dùng (lỗi bỏ qua vì đang đóng). Giữ thư viện nằm trong bộ nhớ: gỡ thư viện driver sau
        // `C_Finalize` có thể làm sập tiến trình với một số driver.
        std::mem::forget(self.ctx.clone());
        let _ = self.ctx.clone().finalize();
    }
}

/// Vị trí chứng thư trên token.
#[derive(Clone)]
struct ViTri {
    module: Arc<DaNap>,
    slot: Slot,
    id: Vec<u8>,
    serial_token: String,
    nha_cung_cap: String,
}

/// Nguồn khoá PKCS#11. Nạp module lười: chỉ khi liệt kê hoặc mở khoá.
pub(crate) struct KhoPkcs11 {
    ung_vien: Vec<UngVien>,
    da_nap: Mutex<HashMap<PathBuf, Arc<DaNap>>>,
    vi_tri: Mutex<HashMap<String, ViTri>>,
}

impl std::fmt::Debug for KhoPkcs11 {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("KhoPkcs11").field("ung_vien", &self.ung_vien).finish_non_exhaustive()
    }
}

fn khoa<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

impl KhoPkcs11 {
    pub(crate) fn moi(them: &[PathBuf]) -> Self {
        Self::voi_ung_vien(danh_sach_module(them))
    }

    pub(crate) fn voi_ung_vien(ung_vien: Vec<UngVien>) -> Self {
        Self { ung_vien, da_nap: Mutex::new(HashMap::new()), vi_tri: Mutex::new(HashMap::new()) }
    }

    /// Nạp (hoặc lấy lại) một module.
    fn nap(&self, u: &UngVien) -> std::result::Result<Arc<DaNap>, String> {
        if let Some(m) = khoa(&self.da_nap).get(&u.duong_dan) {
            return Ok(Arc::clone(m));
        }
        let head = doc_dau_file(&u.duong_dan).map_err(|e| format!("không đọc được thư viện ({e})"))?;
        kiem_kien_truc(&head, cpu_hien_tai())?;
        let ctx = Pkcs11::new(&u.duong_dan).map_err(|e| format!("không nạp được thư viện ({e})"))?;
        match ctx.initialize(CInitializeArgs::new(CInitializeFlags::OS_LOCKING_OK)) {
            Ok(()) | Err(LoiCryptoki::Pkcs11(RvError::CryptokiAlreadyInitialized, _)) => {}
            Err(e) => return Err(format!("C_Initialize lỗi ({e})")),
        }
        let m = Arc::new(DaNap { ten: u.ten.clone(), ctx });
        khoa(&self.da_nap).insert(u.duong_dan.clone(), Arc::clone(&m));
        Ok(m)
    }

    /// Chứng thư (DER, CKA_ID, nhãn) trong một slot, không đăng nhập.
    fn doc_chung_thu(session: &Session) -> std::result::Result<Vec<DerVaId>, LoiCryptoki> {
        let objs = session.find_objects(&[Attribute::Class(ObjectClass::CERTIFICATE)])?;
        let mut out = Vec::new();
        for o in objs {
            let attrs = session.get_attributes(o, &[AttributeType::Value, AttributeType::Id])?;
            let (mut value, mut id) = (None, Vec::new());
            for a in attrs {
                match a {
                    Attribute::Value(v) => value = Some(v),
                    Attribute::Id(i) => id = i,
                    _ => {}
                }
            }
            if let Some(v) = value {
                out.push((v, id));
            }
        }
        Ok(out)
    }

    fn quet(&self) -> (CertScan, HashMap<String, ViTri>) {
        let mut quet = CertScan::default();
        let mut vi_tri = HashMap::new();
        let mut thay_module = false;
        // Driver (bit4id) chỉ đọc danh sách đầu đọc lúc `C_Initialize`: token cắm sau khi app đã quét một lần sẽ không
        // bao giờ hiện ra. Mỗi lần quét, bỏ các module không còn ai dùng (không có khoá đang mở) để nạp và khởi tạo lại.
        khoa(&self.vi_tri).clear();
        khoa(&self.da_nap).retain(|_, m| Arc::strong_count(m) > 1);
        for u in &self.ung_vien {
            if !u.duong_dan.exists() {
                continue;
            }
            let module = match self.nap(u) {
                Ok(m) => m,
                Err(e) => {
                    let ghi_chu = if u.da_kiem { "" } else { " (loại token này chưa kiểm bằng token thật)" };
                    quet.diagnostics.push(format!("{}: {e}{ghi_chu}.", u.ten));
                    continue;
                }
            };
            thay_module = true;
            let slots = match module.ctx.get_slots_with_initialized_token() {
                Ok(s) => s,
                Err(e) => {
                    quet.diagnostics.push(format!("{}: không liệt kê được token ({e}).", u.ten));
                    continue;
                }
            };
            for slot in slots {
                let Ok(info) = module.ctx.get_token_info(slot) else { continue };
                let serial_token = info.serial_number().trim().to_owned();
                let nha_cung_cap = format!("{} · {}", module.ten, info.label().trim());
                let session = match module.ctx.open_ro_session(slot) {
                    Ok(s) => s,
                    Err(e) => {
                        quet.diagnostics.push(format!("{}: không mở được phiên với token ({e}).", u.ten));
                        continue;
                    }
                };
                let certs = match Self::doc_chung_thu(&session) {
                    Ok(c) => c,
                    Err(e) => {
                        quet.diagnostics.push(format!("{}: không đọc được chứng thư trên token ({e}).", u.ten));
                        continue;
                    }
                };
                for (der, id) in certs {
                    let Ok(cert) = Cert::from_der(&der) else { continue };
                    // Chứng thư CA lưu trên token không phải chứng thư để ký.
                    if la_ca(&cert) {
                        continue;
                    }
                    let entry = muc_tu_chung_thu(&cert, &nha_cung_cap, unix_now());
                    vi_tri.entry(entry.thumbprint.clone()).or_insert_with(|| ViTri {
                        module: Arc::clone(&module),
                        slot,
                        id,
                        serial_token: serial_token.clone(),
                        nha_cung_cap: nha_cung_cap.clone(),
                    });
                    quet.certificates.push(entry);
                }
            }
        }
        if quet.certificates.is_empty() {
            if !thay_module && quet.diagnostics.is_empty() {
                quet.diagnostics.push("Chưa thấy driver USB token (PKCS#11) nào trên máy; cài driver bit4id cho macOS.".to_owned());
            }
            quet.diagnostics.push(CHI_KIEM_TRA_CHU_KY.to_owned());
        }
        (quet, vi_tri)
    }

    fn tim(&self, thumbprint: &str) -> Option<ViTri> {
        let key = thumbprint.to_ascii_uppercase();
        if let Some(v) = khoa(&self.vi_tri).get(&key) {
            return Some(v.clone());
        }
        let (_, moi) = self.quet();
        let found = moi.get(&key).cloned();
        khoa(&self.vi_tri).extend(moi);
        found
    }
}

fn unix_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()
        .and_then(|d| i64::try_from(d.as_secs()).ok())
        .unwrap_or(0)
}

/// Mục liệt kê của một chứng thư đọc từ token. Không đăng nhập nên chưa thấy khoá riêng: coi là có, kiểm khi mở.
fn muc_tu_chung_thu(cert: &Cert, nha_cung_cap: &str, now: i64) -> CertEntry {
    let (valid_from, valid_to) = cert.validity();
    let is_expired = !cert.is_valid_at(now);
    let allows_signing = cert.allows_signing();
    let is_trusted = chuoi::is_trusted_signer(cert);
    // Hết hạn không chặn ký, chỉ cảnh báo ở danh sách chứng thư và khi ký xong
    let reason = if !allows_signing {
        Some("Chứng thư không được phép dùng để ký số.".to_owned())
    } else if SigAlg::for_certificate(cert).is_none() {
        Some("Loại khoá của chứng thư chưa được hỗ trợ.".to_owned())
    } else if !is_trusted {
        Some("Chứng thư không thuộc CA tin cậy (Ban Cơ yếu / Root CA quốc gia).".to_owned())
    } else {
        None
    };
    CertEntry {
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
        source: CertSource::UsbToken,
        key_provider: Some(nha_cung_cap.to_owned()),
        has_secret_key: true,
        is_expired,
        allows_signing,
        is_trusted,
        can_sign: reason.is_none(),
        reason,
    }
}

impl NguonKhoa for KhoPkcs11 {
    fn liet_ke(&self) -> CertScan {
        let (quet, vi_tri) = self.quet();
        *khoa(&self.vi_tri) = vi_tri;
        quet
    }

    fn con_cam(&self, thumbprint: &str) -> bool {
        let Some(v) = khoa(&self.vi_tri).get(&thumbprint.to_ascii_uppercase()).cloned() else {
            return false;
        };
        let ctx = &v.module.ctx;
        ctx.get_slot_info(v.slot).is_ok_and(|s| s.token_present())
            && ctx
                .get_token_info(v.slot)
                .is_ok_and(|t| t.serial_number().trim() == v.serial_token)
    }

    fn cach_nhap_pin(&self, _: &str) -> CachNhapPin {
        CachNhapPin::App
    }

    fn mo(&self, thumbprint: &str, pin: Option<&Zeroizing<String>>) -> Result<Box<dyn SigningKey>> {
        let v = self.tim(thumbprint).ok_or_else(|| {
            LoiKy::new(
                ErrorCode::CertificateNotFound,
                "Không thấy chứng thư này trên token; kiểm tra token đã cắm chưa.",
            )
        })?;
        let ctx = &v.module.ctx;
        let loi = |e: LoiCryptoki, viec: &str| anh_xa_loi(&e, viec);
        let token = ctx.get_token_info(v.slot).map_err(|e| loi(e, "Đọc thông tin token"))?;
        let session = ctx.open_ro_session(v.slot).map_err(|e| loi(e, "Mở phiên với token"))?;

        // PIN pad của token: đăng nhập không kèm PIN.
        let ket_qua = if token.protected_authentication_path() {
            session.login(UserType::User, None)
        } else {
            let pin = pin.ok_or_else(|| LoiKy::from_code(ErrorCode::PinIncorrect))?;
            session.login(UserType::User, Some(&AuthPin::from(pin.as_str())))
        };
        match ket_qua {
            Ok(()) | Err(LoiCryptoki::Pkcs11(RvError::UserAlreadyLoggedIn, _)) => {}
            Err(e) => return Err(loi(e, "Đăng nhập token")),
        }

        let tim_doi_tuong = |lop: ObjectClass| -> Result<Option<ObjectHandle>> {
            let r = session
                .find_objects(&[Attribute::Class(lop), Attribute::Id(v.id.clone())])
                .map_err(|e| loi(e, "Tìm đối tượng trên token"))?;
            Ok(r.into_iter().next())
        };
        let cert_obj = tim_doi_tuong(ObjectClass::CERTIFICATE)?.ok_or_else(|| {
            LoiKy::new(ErrorCode::CertificateNotFound, "Không thấy chứng thư trên token.")
        })?;
        let der = session
            .get_attributes(cert_obj, &[AttributeType::Value])
            .map_err(|e| loi(e, "Đọc chứng thư"))?
            .into_iter()
            .find_map(|a| if let Attribute::Value(d) = a { Some(d) } else { None })
            .ok_or_else(|| LoiKy::new(ErrorCode::CertificateNotFound, "Chứng thư trên token không có nội dung."))?;
        let cert = Cert::from_der(&der)?;
        if cert.thumbprint() != thumbprint.to_ascii_uppercase() {
            return Err(LoiKy::new(ErrorCode::CertificateNotFound, "Chứng thư trên token đã thay đổi; hãy làm mới danh sách."));
        }
        let key = tim_doi_tuong(ObjectClass::PRIVATE_KEY)?.ok_or_else(|| {
            LoiKy::new(ErrorCode::SignTokenInvalid, "Token không có khoá riêng ứng với chứng thư này.")
        })?;

        let alg = SigAlg::for_certificate(&cert).ok_or_else(|| {
            LoiKy::new(ErrorCode::SignatureUnsupported, "Loại khoá của chứng thư chưa được hỗ trợ.")
        })?;
        let can = match alg {
            SigAlg::RsaPkcs1Sha256 => MechanismType::RSA_PKCS,
            SigAlg::EcdsaSha256 => MechanismType::ECDSA,
        };
        let ho_tro = ctx
            .get_mechanism_list(v.slot)
            .map_err(|e| loi(e, "Đọc cơ chế ký của token"))?;
        if !ho_tro.contains(&can) {
            return Err(LoiKy::new(
                ErrorCode::SignTokenInvalid,
                "Token không hỗ trợ ký trực tiếp trên giá trị băm (CKM_RSA_PKCS / CKM_ECDSA) nên chưa dùng được với ứng dụng.",
            ));
        }
        Ok(Box::new(KhoaPkcs11 {
            cert,
            alg,
            nha_cung_cap: v.nha_cung_cap,
            key,
            phien: Mutex::new(session),
            _module: Arc::clone(&v.module),
        }))
    }
}

/// Khoá riêng trên token. Một phiên, một lệnh ký tại một thời điểm.
struct KhoaPkcs11 {
    cert: Cert,
    alg: SigAlg,
    nha_cung_cap: String,
    key: ObjectHandle,
    phien: Mutex<Session>,
    /// Giữ module sống tới khi phiên đóng.
    _module: Arc<DaNap>,
}

impl std::fmt::Debug for KhoaPkcs11 {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("KhoaPkcs11").field("nha_cung_cap", &self.nha_cung_cap).finish_non_exhaustive()
    }
}

/// Tiền tố DER của `DigestInfo` cho SHA-256 (RFC 8017, mục 9.2).
const TIEN_TO_DIGEST_INFO_SHA256: [u8; 19] = [
    0x30, 0x31, 0x30, 0x0d, 0x06, 0x09, 0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02, 0x01, 0x05, 0x00,
    0x04, 0x20,
];

/// Dữ liệu đưa cho `CKM_RSA_PKCS`: `DigestInfo` của SHA-256.
fn digest_info_sha256(digest: &[u8; 32]) -> Vec<u8> {
    let mut v = Vec::with_capacity(TIEN_TO_DIGEST_INFO_SHA256.len() + 32);
    v.extend_from_slice(&TIEN_TO_DIGEST_INFO_SHA256);
    v.extend_from_slice(digest);
    v
}

impl SigningKey for KhoaPkcs11 {
    fn certificate(&self) -> &Cert {
        &self.cert
    }

    fn algorithm(&self) -> SigAlg {
        self.alg
    }

    fn sign_digest(&self, digest: &[u8; 32]) -> Result<Vec<u8>> {
        let phien = khoa(&self.phien);
        match self.alg {
            SigAlg::RsaPkcs1Sha256 => phien
                .sign(&Mechanism::RsaPkcs, self.key, &digest_info_sha256(digest))
                .map_err(|e| anh_xa_loi(&e, "Ký trên token")),
            SigAlg::EcdsaSha256 => {
                let raw = phien
                    .sign(&Mechanism::Ecdsa, self.key, digest)
                    .map_err(|e| anh_xa_loi(&e, "Ký trên token"))?;
                ecdsa_raw_to_der(&raw).ok_or_else(|| {
                    LoiKy::new(ErrorCode::SignFailed, "Token trả chữ ký ECDSA sai định dạng.")
                })
            }
        }
    }

    fn provider(&self) -> String {
        self.nha_cung_cap.clone()
    }
}

/// Nguồn khoá của macOS (không có đường dẫn driver thêm; cấu hình dùng `nguon_voi_them`).
pub(crate) fn nguon() -> Box<dyn NguonKhoa> {
    nguon_voi_them(&[])
}

/// Nguồn khoá với các đường dẫn module người dùng thêm.
pub(crate) fn nguon_voi_them(them: &[PathBuf]) -> Box<dyn NguonKhoa> {
    Box::new(KhoPkcs11::moi(them))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chuc_nang::ky_so::core::mat_ma::thu_pki::TestPki;

    #[test]
    fn danh_sach_module_thu_tu_va_khong_trung() {
        let l = danh_sach_module(&[PathBuf::from("/x/lib.dylib"), PathBuf::from("/usr/local/lib/libbit4xpki.dylib")]);
        assert_eq!(l[0].duong_dan, PathBuf::from("/x/lib.dylib"));
        assert_eq!(l.len(), 6);
        assert!(l.iter().any(|u| u.ten == "VNPT-CA" && !u.da_kiem));
        let bit4 = l.iter().filter(|u| u.ten == "bit4id").count();
        assert_eq!(bit4, 1);
        assert!(l.iter().filter(|u| u.ten.starts_with("SafeNet")).all(|u| !u.da_kiem));
        assert!(l.iter().filter(|u| u.ten == "bit4id").all(|u| u.da_kiem));
    }

    fn fat(archs: &[u32]) -> Vec<u8> {
        let mut v = 0xCAFE_BABEu32.to_be_bytes().to_vec();
        v.extend_from_slice(&u32::try_from(archs.len()).unwrap().to_be_bytes());
        for a in archs {
            v.extend_from_slice(&a.to_be_bytes());
            v.extend_from_slice(&[0u8; 16]);
        }
        v
    }

    fn thin(cpu: u32) -> Vec<u8> {
        let mut v = vec![0xCF, 0xFA, 0xED, 0xFE];
        v.extend_from_slice(&cpu.to_le_bytes());
        v
    }

    #[test]
    fn kien_truc_doc_thin_va_universal() {
        assert_eq!(kien_truc_mach_o(&thin(CPU_X86_64)), Some(vec![CPU_X86_64]));
        assert_eq!(kien_truc_mach_o(&fat(&[CPU_X86_64, CPU_ARM64])), Some(vec![CPU_X86_64, CPU_ARM64]));
        assert_eq!(kien_truc_mach_o(b"#!/bin/sh"), None);
        assert_eq!(kien_truc_mach_o(&[]), None);
    }

    #[test]
    fn driver_chi_co_ban_intel_bao_loi_ro() {
        let loi = kiem_kien_truc(&thin(CPU_X86_64), CPU_ARM64).unwrap_err();
        assert!(loi.contains("Intel") && loi.contains("Apple Silicon"), "{loi}");
        assert!(kiem_kien_truc(&fat(&[CPU_X86_64, CPU_ARM64]), CPU_ARM64).is_ok());
        assert!(kiem_kien_truc(&thin(CPU_ARM64), CPU_ARM64).is_ok());
        assert!(kiem_kien_truc(&thin(CPU_ARM64), CPU_X86_64).is_err());
        // Không phải Mach-O: để dlopen quyết định.
        assert!(kiem_kien_truc(b"khong phai mach-o", CPU_ARM64).is_ok());
    }

    #[test]
    fn anh_xa_ma_loi_pkcs11() {
        use cryptoki::error::RvError as R;
        use cryptoki::error::Error as E;
        let f = cryptoki::context::Function::Login;
        assert_eq!(anh_xa_loi(&E::Pkcs11(R::PinIncorrect, f), "x").code, ErrorCode::PinIncorrect);
        assert_eq!(anh_xa_loi(&E::Pkcs11(R::PinLocked, f), "x").code, ErrorCode::PinBlocked);
        for rv in [R::DeviceRemoved, R::TokenNotPresent, R::SessionHandleInvalid] {
            assert_eq!(anh_xa_loi(&E::Pkcs11(rv, f), "x").code, ErrorCode::TokenRemoved);
        }
        assert_eq!(anh_xa_loi(&E::Pkcs11(R::GeneralError, f), "x").code, ErrorCode::SignFailed);
    }

    #[test]
    fn digest_info_dung_do_dai_va_tien_to() {
        let d = digest_info_sha256(&[7u8; 32]);
        assert_eq!(d.len(), 51);
        assert_eq!(&d[..2], &[0x30, 0x31]);
        assert_eq!(&d[19..], &[7u8; 32]);
    }

    #[test]
    fn khong_co_driver_thi_liet_ke_rong_va_bao_chi_kiem_tra() {
        let kho = KhoPkcs11::voi_ung_vien(danh_sach_module(&[]).into_iter()
            .map(|mut u| { u.duong_dan = PathBuf::from("/khong/co/thu-vien.dylib"); u }).collect());
        let quet = kho.liet_ke();
        assert!(quet.certificates.is_empty());
        assert!(quet.diagnostics.iter().any(|d| d.contains("driver")), "{:?}", quet.diagnostics);
        assert!(quet.diagnostics.iter().any(|d| d.contains("kiểm tra chữ ký")));
        assert!(!kho.con_cam("ABC"));
        assert_eq!(kho.mo("ABC", None).err().map(|e| e.code), Some(ErrorCode::CertificateNotFound));
    }

    #[test]
    fn thu_vien_hong_chi_ghi_chan_doan() {
        let dir = std::env::temp_dir().join(format!("dema4-pkcs11-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("hong.dylib");
        std::fs::write(&file, thin(CPU_X86_64)).unwrap();
        let kho = KhoPkcs11::voi_ung_vien(vec![UngVien { ten: "Thử".into(), duong_dan: file, da_kiem: false }]);
        let quet = kho.liet_ke();
        std::fs::remove_dir_all(&dir).ok();
        if cfg!(target_arch = "aarch64") {
            assert!(quet.diagnostics.iter().any(|d| d.contains("Intel")), "{:?}", quet.diagnostics);
        }
        assert!(quet.certificates.is_empty());
    }

    #[test]
    fn muc_chung_thu_khong_thuoc_ca_ban_co_yeu_khong_ky_duoc() {
        let pki = TestPki::new();
        let e = muc_tu_chung_thu(&pki.signer, "bit4id · Token", unix_now());
        assert_eq!(e.thumbprint, pki.signer.thumbprint());
        assert_eq!(e.source, CertSource::UsbToken);
        assert!(!e.is_trusted && !e.can_sign && !e.is_expired);
        assert!(e.reason.as_deref().unwrap().contains("CA tin cậy"));
        let het_han = muc_tu_chung_thu(&pki.signer, "x", unix_now() + 3 * 365 * 86_400);
        assert!(het_han.is_expired);
        assert!(het_han.reason.as_deref().unwrap().contains("CA tin cậy"), "hết hạn không phải lý do chặn");
    }

    // ---- Thử với SoftHSM2 (không chạy mặc định) ----
    //
    // Chạy: `brew install softhsm`, rồi
    // `SOFTHSM2_LIB=/opt/homebrew/lib/softhsm/libsofthsm2.so cargo test --release pkcs11 -- --ignored --test-threads=1`.
    // Test tự tạo thư mục token riêng, nạp một khoá ECDSA P-256 và chứng thư thử, PIN thử "1234".

    use cryptoki::object::CertificateType;
    use cryptoki::object::KeyType;
    use std::sync::OnceLock;

    const PIN_THU: &str = "1234";

    /// Một nguồn khoá dùng chung cho mọi test (nạp lại SoftHSM sau `C_Finalize` trong cùng tiến trình không an toàn).
    struct SoftHsm {
        kho: KhoPkcs11,
        pki: TestPki,
    }

    fn softhsm() -> &'static SoftHsm {
        static S: OnceLock<SoftHsm> = OnceLock::new();
        S.get_or_init(|| {
            let lib = PathBuf::from(
                std::env::var("SOFTHSM2_LIB").expect("đặt SOFTHSM2_LIB tới libsofthsm2.so để chạy test này"),
            );
            let dir = std::env::temp_dir().join(format!("dema4-softhsm-{}", std::process::id()));
            let tokens = dir.join("tokens");
            std::fs::create_dir_all(&tokens).unwrap();
            let conf = dir.join("softhsm2.conf");
            std::fs::write(&conf, format!("directories.tokendir = {}\nobjectstore.backend = file\n", tokens.display()))
                .unwrap();
            std::env::set_var("SOFTHSM2_CONF", &conf);
            let util = std::env::var("SOFTHSM2_UTIL").unwrap_or_else(|_| "softhsm2-util".into());
            let st = std::process::Command::new(util)
                .args(["--init-token", "--free", "--label", "TokenThu", "--so-pin", "87654321", "--pin", PIN_THU])
                .status()
                .expect("chạy được softhsm2-util");
            assert!(st.success());

            let pki = TestPki::new();
            let kho = KhoPkcs11::voi_ung_vien(vec![UngVien { ten: "SoftHSM".into(), duong_dan: lib.clone(), da_kiem: true }]);
            {
                let u = &kho.ung_vien[0];
                let m = kho.nap(u).unwrap();
                let slot = m.ctx.get_slots_with_initialized_token().unwrap()[0];
                let ses = m.ctx.open_rw_session(slot).unwrap();
                ses.login(UserType::User, Some(&AuthPin::from(PIN_THU))).unwrap();
                // Tham số đường cong P-256 (OID 1.2.840.10045.3.1.7).
                let ec_params = vec![0x06, 0x08, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x03, 0x01, 0x07];
                ses.create_object(&[
                    Attribute::Class(ObjectClass::PRIVATE_KEY),
                    Attribute::KeyType(KeyType::EC),
                    Attribute::Token(true),
                    Attribute::Private(true),
                    Attribute::Sensitive(true),
                    Attribute::Sign(true),
                    Attribute::Id(vec![1, 2, 3]),
                    Attribute::EcParams(ec_params),
                    Attribute::Value(pki.signer_key.to_bytes().to_vec()),
                ])
                .unwrap();
                ses.create_object(&[
                    Attribute::Class(ObjectClass::CERTIFICATE),
                    Attribute::CertificateType(CertificateType::X_509),
                    Attribute::Token(true),
                    Attribute::Id(vec![1, 2, 3]),
                    Attribute::Subject(der::Encode::to_der(pki.signer.parsed().tbs_certificate().subject()).unwrap()),
                    Attribute::Value(pki.signer.der().to_vec()),
                ])
                .unwrap();
            }
            SoftHsm { kho, pki }
        })
    }

    /// Các test dùng chung một token và `C_Finalize` là toàn cục: chạy lần lượt.
    fn kho_thu() -> (MutexGuard<'static, ()>, &'static KhoPkcs11, &'static SoftHsm) {
        static LUOT: Mutex<()> = Mutex::new(());
        let g = LUOT.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let h = softhsm();
        (g, &h.kho, h)
    }

    /// Chẩn đoán trên máy có cắm USB token thật: quét hai lần liền (lần hai phải khởi tạo lại driver mà vẫn thấy token).
    /// Chỉ in số chứng thư và lý do, không in thông tin người ký.
    #[test]
    #[ignore = "cần USB token thật đang cắm"]
    fn token_that_quet_hai_lan_deu_thay_chung_thu() {
        let kho = KhoPkcs11::moi(&[]);
        for lan in 1..=2 {
            let quet = kho.liet_ke();
            eprintln!("lần {lan}: {} chứng thư, ký được: {:?}, chẩn đoán: {:?}", quet.certificates.len(), quet.certificates.iter().map(|c| (c.can_sign, c.reason.clone())).collect::<Vec<_>>(), quet.diagnostics);
            assert!(!quet.certificates.is_empty(), "{:?}", quet.diagnostics);
        }
    }

    #[test]
    #[ignore = "cần SoftHSM2 (SOFTHSM2_LIB)"]
    fn softhsm_liet_ke_thay_chung_thu_khong_hoi_pin() {
        let (_g, kho, h) = kho_thu();
        let quet = kho.liet_ke();
        assert_eq!(quet.certificates.len(), 1, "{:?}", quet.diagnostics);
        let e = &quet.certificates[0];
        assert_eq!(e.thumbprint, h.pki.signer.thumbprint());
        assert!(e.key_provider.as_deref().unwrap().contains("TokenThu"));
        assert!(kho.con_cam(&e.thumbprint));
        assert_eq!(kho.cach_nhap_pin(&e.thumbprint), CachNhapPin::App);
    }

    #[test]
    #[ignore = "cần SoftHSM2 (SOFTHSM2_LIB)"]
    fn softhsm_ky_ecdsa_va_xac_minh_bang_chung_thu() {
        let (_g, kho, h) = kho_thu();
        kho.liet_ke();
        let pin = Zeroizing::new(PIN_THU.to_owned());
        let khoa = kho.mo(&h.pki.signer.thumbprint(), Some(&pin)).unwrap();
        assert_eq!(khoa.algorithm(), SigAlg::EcdsaSha256);
        assert!(khoa.provider().contains("SoftHSM"));
        kho.kiem_tra_truoc(khoa.as_ref()).unwrap();
        // Ký thật một digest và đối chiếu bằng khoá công khai trong chứng thư.
        let digest = [9u8; 32];
        let sig = khoa.sign_digest(&digest).unwrap();
        crate::chuc_nang::ky_so::core::mat_ma::xac_minh::verify_digest_signature(
            khoa.certificate(),
            crate::chuc_nang::ky_so::core::mat_ma::xac_minh::DigestAlg::Sha256,
            &digest,
            khoa.algorithm().signature_oid(),
            &sig,
        )
        .unwrap();
    }

    #[test]
    #[ignore = "cần SoftHSM2 (SOFTHSM2_LIB)"]
    fn softhsm_pin_sai_bao_pin_sai() {
        let (_g, kho, h) = kho_thu();
        let sai = Zeroizing::new("0000".to_owned());
        let e = kho.mo(&h.pki.signer.thumbprint(), Some(&sai)).err().unwrap();
        assert_eq!(e.code, ErrorCode::PinIncorrect, "{e}");
        assert!(!e.message.contains("0000"));
    }

    #[test]
    #[ignore = "cần SoftHSM2 (SOFTHSM2_LIB)"]
    fn softhsm_thieu_pin_khong_mo_duoc() {
        let (_g, kho, h) = kho_thu();
        let e = kho.mo(&h.pki.signer.thumbprint(), None).err().unwrap();
        assert_eq!(e.code, ErrorCode::PinIncorrect);
    }

    #[test]
    #[ignore = "cần SoftHSM2 (SOFTHSM2_LIB)"]
    fn softhsm_thumbprint_la_khong_tim_thay() {
        let (_g, kho, _h) = kho_thu();
        let pin = Zeroizing::new(PIN_THU.to_owned());
        let e = kho.mo("00".repeat(20).as_str(), Some(&pin)).err().unwrap();
        assert_eq!(e.code, ErrorCode::CertificateNotFound);
        assert!(!kho.con_cam(&"00".repeat(20)));
    }
}
