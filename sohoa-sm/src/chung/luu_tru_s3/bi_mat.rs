//! Kho bí mật cho khoá truy cập của nơi lưu đám mây: file mã hoá trong thư mục dữ liệu của app — DPAPI (Windows) hoặc
//! AES-256-GCM gắn với máy (macOS; không dùng Keychain vì app chưa ký chứng chỉ Apple nên mỗi bản dựng bị Keychain
//! hỏi mật khẩu lại). Giá trị bí mật không bao giờ vào cấu hình JSON, log hay thông báo lỗi; bản rõ luôn nằm trong `Zeroizing`.

use std::sync::Arc;

use zeroize::Zeroizing;

use super::luu_tru::{KhoaTruyCap, LoaiLuuTru};

/// Kho khoá-giá trị bí mật. Khoá là tên mục (không bí mật), giá trị là bí mật.
pub trait KhoBiMat: Send + Sync {
    fn doc(&self, khoa: &str) -> Option<Zeroizing<String>>;
    fn luu(&self, khoa: &str, gia_tri: &str) -> Result<(), String>;
    /// Không có mục thì vẫn `Ok`.
    fn xoa(&self, khoa: &str) -> Result<(), String>;
    /// Giữ giá trị chỉ trong phiên chạy (bộ nhớ, không ghi đĩa) và bỏ mục đã lưu cùng tên nếu có. Kho không phân biệt
    /// phiên thì ghi như `luu`.
    fn luu_phien(&self, khoa: &str, gia_tri: &str) -> Result<(), String> {
        self.luu(khoa, gia_tri)
    }
    /// Mục này chỉ có trong phiên (không nằm trên đĩa).
    fn chi_trong_phien(&self, _khoa: &str) -> bool {
        false
    }
}

/// Kho dùng chung cả phiên app: các mục đã nhớ nằm ở kho nền (file mã hoá), các mục "không nhớ" chỉ ở bộ nhớ (xoá
/// trắng khi đóng app). Mọi nơi trong app dùng chung một đối tượng (`kho_he_thong`) nên khoá phiên không bị mất giữa
/// các màn, và các lần đọc-ghi file kho không giẫm lên nhau.
pub struct KhoPhien {
    nen: Arc<dyn KhoBiMat>,
    phien: std::sync::Mutex<std::collections::BTreeMap<String, Zeroizing<String>>>,
}

impl KhoPhien {
    pub fn moi(nen: Arc<dyn KhoBiMat>) -> Self {
        Self { nen, phien: std::sync::Mutex::default() }
    }

    fn bang_phien(&self) -> std::sync::MutexGuard<'_, std::collections::BTreeMap<String, Zeroizing<String>>> {
        self.phien.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

impl KhoBiMat for KhoPhien {
    fn doc(&self, khoa: &str) -> Option<Zeroizing<String>> {
        if let Some(v) = self.bang_phien().get(khoa) {
            return Some(v.clone());
        }
        self.nen.doc(khoa)
    }

    fn luu(&self, khoa: &str, gia_tri: &str) -> Result<(), String> {
        self.nen.luu(khoa, gia_tri)?;
        self.bang_phien().remove(khoa);
        Ok(())
    }

    fn xoa(&self, khoa: &str) -> Result<(), String> {
        self.nen.xoa(khoa)?;
        self.bang_phien().remove(khoa);
        Ok(())
    }

    fn luu_phien(&self, khoa: &str, gia_tri: &str) -> Result<(), String> {
        // Bản đã nhớ cũ của mục này không còn đúng với khoá vừa nhập: bỏ để lần mở app sau không đọc nhầm khoá cũ
        self.nen.xoa(khoa)?;
        self.bang_phien().insert(khoa.to_string(), Zeroizing::new(gia_tri.to_string()));
        Ok(())
    }

    fn chi_trong_phien(&self, khoa: &str) -> bool {
        self.bang_phien().contains_key(khoa)
    }
}

/// Nhóm mục khoá của nơi lưu Scan Canon bản cũ (tên mục đã có từ trước: giữ nguyên để khoá đã lưu vẫn đọc được; kho chuyển
/// từ nơi lưu cũ mang mã `sc-<loại>` đọc khoá ở nhóm này).
pub const NHOM_SCAN_CANON: &str = "luu-tru";
/// Nhóm mục khoá của nguồn văn bản Bóc tách (tách riêng, không đè khoá nơi lưu Scan Canon cùng loại máy chủ).
pub const NHOM_BOC_TACH: &str = "boc-tach-nguon";

/// Nhóm mục khoá của các kho đã đăng nhập ở Bóc tách: mỗi kho một mã riêng (xem `kho_dang_nhap`).
pub const NHOM_KHO_DANG_NHAP: &str = "boc-tach-kho";

fn khoa_access(nhom: &str, ten: &str) -> String {
    format!("{nhom}.{ten}.access")
}

fn khoa_bi_mat(nhom: &str, ten: &str) -> String {
    format!("{nhom}.{ten}.secret")
}

/// Khoá truy cập đã lưu của `loai` ở nhóm Scan Canon cũ (chỉ test kiểm đọc được khoá cũ).
#[cfg(test)]
pub fn doc_truy_cap(kho: &dyn KhoBiMat, loai: LoaiLuuTru) -> Option<KhoaTruyCap> {
    doc_truy_cap_nhom(kho, NHOM_SCAN_CANON, loai)
}

/// Lưu khoá truy cập của `loai` ở nhóm Scan Canon cũ (chỉ test dựng khoá cũ).
#[cfg(test)]
pub fn luu_truy_cap(kho: &dyn KhoBiMat, loai: LoaiLuuTru, access: &str, bi_mat: &str) -> Result<(), String> {
    luu_truy_cap_nhom(kho, NHOM_SCAN_CANON, loai, access, bi_mat)
}

/// Khoá truy cập đã lưu của `loai` trong `nhom`; thiếu một trong hai thì `None`.
pub fn doc_truy_cap_nhom(kho: &dyn KhoBiMat, nhom: &str, loai: LoaiLuuTru) -> Option<KhoaTruyCap> {
    doc_truy_cap_ten(kho, nhom, loai.khoa())
}

/// Khoá truy cập của kho đã đăng nhập mang mã `ma`; thiếu một trong hai thì `None`.
pub fn doc_truy_cap_ma(kho: &dyn KhoBiMat, ma: &str) -> Option<KhoaTruyCap> {
    doc_truy_cap_ten(kho, NHOM_KHO_DANG_NHAP, ma)
}

/// Lưu khoá truy cập của kho `ma` vào kho bền (nhớ qua lần mở app sau); cả hai rỗng thì xoá.
pub fn luu_truy_cap_ma(kho: &dyn KhoBiMat, ma: &str, access: &str, bi_mat: &str) -> Result<(), String> {
    luu_truy_cap_ten(kho, NHOM_KHO_DANG_NHAP, ma, access, bi_mat, false)
}

/// Giữ khoá truy cập của kho `ma` chỉ trong phiên này (không ghi đĩa, bỏ bản đã nhớ cũ nếu có).
pub fn luu_truy_cap_ma_phien(kho: &dyn KhoBiMat, ma: &str, access: &str, bi_mat: &str) -> Result<(), String> {
    luu_truy_cap_ten(kho, NHOM_KHO_DANG_NHAP, ma, access, bi_mat, true)
}

/// Khoá của kho `ma` (mục mới theo mã kho) chỉ đang giữ trong phiên.
pub fn khoa_ma_chi_trong_phien(kho: &dyn KhoBiMat, ma: &str) -> bool {
    kho.chi_trong_phien(&khoa_access(NHOM_KHO_DANG_NHAP, ma)) && kho.chi_trong_phien(&khoa_bi_mat(NHOM_KHO_DANG_NHAP, ma))
}

fn doc_truy_cap_ten(kho: &dyn KhoBiMat, nhom: &str, ten: &str) -> Option<KhoaTruyCap> {
    let access = kho.doc(&khoa_access(nhom, ten))?;
    let bi_mat = kho.doc(&khoa_bi_mat(nhom, ten))?;
    Some(KhoaTruyCap { access: access.to_string(), bi_mat })
}

/// Lưu khoá truy cập của `loai` trong `nhom`; cả hai rỗng thì xoá. Không lưu nửa vời: một mục lỗi thì thu hồi mục kia.
pub fn luu_truy_cap_nhom(kho: &dyn KhoBiMat, nhom: &str, loai: LoaiLuuTru, access: &str, bi_mat: &str) -> Result<(), String> {
    luu_truy_cap_ten(kho, nhom, loai.khoa(), access, bi_mat, false)
}

fn luu_truy_cap_ten(kho: &dyn KhoBiMat, nhom: &str, ten: &str, access: &str, bi_mat: &str, chi_phien: bool) -> Result<(), String> {
    let (access, bi_mat) = (access.trim(), bi_mat.trim());
    if access.is_empty() && bi_mat.is_empty() {
        kho.xoa(&khoa_access(nhom, ten))?;
        return kho.xoa(&khoa_bi_mat(nhom, ten));
    }
    if access.is_empty() || bi_mat.is_empty() {
        return Err("Cần nhập cả khoá truy cập (Access key) và khoá bí mật (Secret key).".into());
    }
    let ghi = |khoa: &str, v: &str| if chi_phien { kho.luu_phien(khoa, v) } else { kho.luu(khoa, v) };
    ghi(&khoa_access(nhom, ten), access)?;
    if let Err(e) = ghi(&khoa_bi_mat(nhom, ten), bi_mat) {
        let _ = kho.xoa(&khoa_access(nhom, ten));
        return Err(e);
    }
    Ok(())
}

/// Kho trên đĩa của hệ điều hành đang chạy (file mã hoá trong thư mục dữ liệu). Nền tảng chưa hỗ trợ: không lưu được gì
/// (báo lỗi khi lưu).
#[cfg(not(test))]
fn kho_tren_dia() -> Arc<dyn KhoBiMat> {
    #[cfg(target_os = "macos")]
    {
        Arc::new(KhoTep::moi(crate::chung::du_lieu_an::goc_du_lieu().join(TEN_FILE), aes::MaAes::cho_may()))
    }
    #[cfg(windows)]
    {
        Arc::new(KhoTep::moi(crate::chung::du_lieu_an::goc_du_lieu().join(TEN_FILE), win::Dpapi))
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    {
        Arc::new(KhoKhongCo)
    }
}

/// Kho khoá dùng chung của cả app: một đối tượng duy nhất trong suốt phiên (khoá "không nhớ" nằm ở bộ nhớ của nó).
#[cfg(not(test))]
pub fn kho_he_thong() -> Arc<dyn KhoBiMat> {
    static KHO: std::sync::OnceLock<Arc<dyn KhoBiMat>> = std::sync::OnceLock::new();
    Arc::clone(KHO.get_or_init(|| Arc::new(KhoPhien::moi(kho_tren_dia()))))
}

/// Bản test không bao giờ chạm vào file kho khoá / DPAPI thật: mỗi lần gọi một kho trong bộ nhớ.
#[cfg(test)]
pub fn kho_he_thong() -> Arc<dyn KhoBiMat> {
    Arc::new(KhoPhien::moi(Arc::new(KhoBoNho::default())))
}

/// Kho như app thật nhưng ghi vào file `duong_dan` (mã hoá AES theo máy này): test dựng "lần mở app" mới bằng cách gọi lại
/// với cùng đường dẫn.
#[cfg(test)]
pub(crate) fn kho_tep_that(duong_dan: std::path::PathBuf) -> Arc<dyn KhoBiMat> {
    Arc::new(KhoPhien::moi(Arc::new(KhoTep::moi(duong_dan, aes::MaAes::cho_may()))))
}

/// Nền tảng không có kho bí mật.
#[cfg(not(any(target_os = "macos", windows)))]
struct KhoKhongCo;

#[cfg(not(any(target_os = "macos", windows)))]
impl KhoBiMat for KhoKhongCo {
    fn doc(&self, _: &str) -> Option<Zeroizing<String>> {
        None
    }
    fn luu(&self, _: &str, _: &str) -> Result<(), String> {
        Err("Hệ điều hành này chưa có kho bí mật để lưu khoá truy cập.".into())
    }
    fn xoa(&self, _: &str) -> Result<(), String> {
        Ok(())
    }
}

/// Mã hoá AES-256-GCM gắn với máy, dùng trên macOS (và test).
///
/// Khoá = SHA-256(bí mật lúc build `DEMA4_KHOA_CACHE` nếu có, KHÔNG thì hằng muối của app ‖ 0 ‖ ID gốc của máy). Bản mã
/// = base64(nonce 12 byte ngẫu nhiên ‖ bản mã), tên mục là AAD nên bản mã của mục này không mở được ở mục khác.
///
/// Giới hạn bảo mật: chống chép file sang máy khác hoặc đọc trộm file; KHÔNG chống người chạy được app trên chính máy
/// đó, và bản build thiếu `DEMA4_KHOA_CACHE` chỉ dựa vào muối nằm trong file chạy + ID máy (đủ để bản dựng dev không
/// phải đăng nhập lại, không hơn).
#[cfg(any(target_os = "macos", test))]
mod aes {
    use aes_gcm::aead::{Aead, Payload};
    use aes_gcm::{Aes256Gcm, KeyInit, Nonce};
    use base64::Engine;
    use zeroize::Zeroizing;

    use super::MaHoa;

    /// Muối riêng của app khi build không có `DEMA4_KHOA_CACHE`.
    const MUOI_APP: &str = "SaoMai-sohoa-sm/kho-khoa-truy-cap/v1";

    pub(crate) struct MaAes {
        khoa: Zeroizing<[u8; 32]>,
    }

    impl MaAes {
        pub(crate) fn tu_khoa(bi_mat: &str, id_may: &str) -> Self {
            Self { khoa: Zeroizing::new(crate::chuc_nang::boc_tach::core::khoa_cache::khoa(bi_mat, id_may)) }
        }

        /// Khoá của máy này với bản build hiện tại.
        #[cfg_attr(test, allow(dead_code))]
        pub(crate) fn cho_may() -> Self {
            let bi_mat = crate::chuc_nang::boc_tach::core::khoa_cache::bi_mat_build().unwrap_or(MUOI_APP);
            Self::tu_khoa(bi_mat, &crate::chung::license::id_goc_may())
        }
    }

    impl MaHoa for MaAes {
        fn seal(&self, khoa: &str, gia_tri: &str) -> Result<String, String> {
            let mut nonce = [0u8; 12];
            getrandom::getrandom(&mut nonce).map_err(|_| "Không mã hoá được khoá truy cập để lưu.".to_string())?;
            let ma = Aes256Gcm::new(self.khoa.as_slice().into())
                .encrypt(Nonce::from_slice(&nonce), Payload { msg: gia_tri.as_bytes(), aad: khoa.as_bytes() })
                .map_err(|_| "Không mã hoá được khoá truy cập để lưu.".to_string())?;
            Ok(base64::engine::general_purpose::STANDARD.encode([&nonce[..], &ma].concat()))
        }

        fn open(&self, khoa: &str, ban_ma: &str) -> Result<Zeroizing<String>, String> {
            let b = base64::engine::general_purpose::STANDARD.decode(ban_ma.trim()).map_err(|_| "không phải Base64".to_string())?;
            if b.len() < 12 {
                return Err("bản mã quá ngắn".into());
            }
            let ro = Aes256Gcm::new(self.khoa.as_slice().into())
                .decrypt(Nonce::from_slice(&b[..12]), Payload { msg: &b[12..], aad: khoa.as_bytes() })
                .map_err(|_| "không giải mã được".to_string())?;
            let ro = Zeroizing::new(ro);
            String::from_utf8(ro.to_vec()).map(Zeroizing::new).map_err(|_| "không phải UTF-8".to_string())
        }
    }
}

/// Tên file (trong thư mục dữ liệu của app) chứa các mục đã mã hoá.
#[cfg(any(windows, target_os = "macos", test))]
const TEN_FILE: &str = "scan_canon_khoa.json";

/// Mã hoá một giá trị gắn với tên mục (DPAPI trên Windows, AES-256-GCM trên macOS; giả trong test).
#[cfg(any(windows, target_os = "macos", test))]
pub(crate) trait MaHoa: Send + Sync {
    fn seal(&self, khoa: &str, gia_tri: &str) -> Result<String, String>;
    fn open(&self, khoa: &str, ban_ma: &str) -> Result<Zeroizing<String>, String>;
}

/// Kho dạng file JSON `{"<mục>": "<bản mã base64>"}`: chỉ bản mã nằm trên đĩa, tách khỏi file cấu hình vì cấu hình có
/// thể bị chép / gửi khi cần hỗ trợ.
#[cfg(any(windows, target_os = "macos", test))]
pub(crate) struct KhoTep<M: MaHoa> {
    duong_dan: std::path::PathBuf,
    ma: M,
    khoa: std::sync::Mutex<()>,
}

#[cfg(any(windows, target_os = "macos", test))]
impl<M: MaHoa> KhoTep<M> {
    pub(crate) fn moi(duong_dan: std::path::PathBuf, ma: M) -> Self {
        Self { duong_dan, ma, khoa: std::sync::Mutex::new(()) }
    }

    fn doc_bang(&self) -> std::collections::BTreeMap<String, String> {
        std::fs::read_to_string(&self.duong_dan).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }

    fn ghi_bang(&self, bang: &std::collections::BTreeMap<String, String>) -> Result<(), String> {
        let loi = |e: String| format!("Không ghi được kho khoá truy cập: {e}");
        if bang.is_empty() {
            return match std::fs::remove_file(&self.duong_dan) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(loi(e.to_string())),
                _ => Ok(()),
            };
        }
        let json = serde_json::to_string(bang).map_err(|e| loi(e.to_string()))?;
        crate::chung::ghi_file::ghi_an_toan(&self.duong_dan, json).map_err(|e| loi(e.to_string()))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&self.duong_dan, std::fs::Permissions::from_mode(0o600));
        }
        Ok(())
    }

    fn khoa_ghi(&self) -> std::sync::MutexGuard<'_, ()> {
        self.khoa.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

#[cfg(any(windows, target_os = "macos", test))]
impl<M: MaHoa> KhoBiMat for KhoTep<M> {
    fn doc(&self, khoa: &str) -> Option<Zeroizing<String>> {
        let _g = self.khoa_ghi();
        let bang = self.doc_bang();
        // Giải mã lỗi (bản mã hỏng, bản dựng / máy khác) chỉ coi như chưa có khoá, KHÔNG xoá mục: lỗi tạm thời (vd ID máy
        // đọc hụt một lần) không được làm mất khoá; lần nhập lại sẽ ghi đè mục này
        self.ma.open(khoa, bang.get(khoa)?).ok()
    }

    fn luu(&self, khoa: &str, gia_tri: &str) -> Result<(), String> {
        let ban_ma = self.ma.seal(khoa, gia_tri)?;
        let _g = self.khoa_ghi();
        let mut bang = self.doc_bang();
        bang.insert(khoa.to_string(), ban_ma);
        self.ghi_bang(&bang)
    }

    fn xoa(&self, khoa: &str) -> Result<(), String> {
        let _g = self.khoa_ghi();
        let mut bang = self.doc_bang();
        if bang.remove(khoa).is_none() {
            return Ok(());
        }
        self.ghi_bang(&bang)
    }
}

#[cfg(windows)]
mod win {
    use base64ct::{Base64, Encoding};
    use zeroize::Zeroizing;

    use super::MaHoa;
    use crate::chuc_nang::ky_so::core::mat_ma::win::ffi_dpapi as ffi;

    /// DPAPI phạm vi người dùng hiện tại; tên mục là entropy phụ nên bản mã của mục này không dùng được cho mục khác.
    pub(super) struct Dpapi;

    fn entropy(khoa: &str) -> Vec<u8> {
        format!("SaoMai-ScanCanon/luu-tru/{khoa}").into_bytes()
    }

    impl MaHoa for Dpapi {
        fn seal(&self, khoa: &str, gia_tri: &str) -> Result<String, String> {
            let blob = ffi::protect(gia_tri.as_bytes(), &entropy(khoa)).map_err(|e| format!("Không mã hoá được khoá truy cập để lưu ({e})."))?;
            Ok(Base64::encode_string(&blob))
        }

        fn open(&self, khoa: &str, ban_ma: &str) -> Result<Zeroizing<String>, String> {
            let blob = Base64::decode_vec(ban_ma.trim()).map_err(|_| "không phải Base64".to_string())?;
            let ro = ffi::unprotect(&blob, &entropy(khoa))?;
            String::from_utf8(ro.to_vec()).map(Zeroizing::new).map_err(|_| "không phải UTF-8".to_string())
        }
    }
}

/// Kho trong bộ nhớ cho test (giao diện, lô tải lên).
#[cfg(test)]
#[derive(Default)]
pub(crate) struct KhoBoNho(std::sync::Mutex<std::collections::BTreeMap<String, String>>);

#[cfg(test)]
impl KhoBoNho {
    pub(crate) fn so_muc(&self) -> usize {
        self.0.lock().map_or(0, |m| m.len())
    }
}

#[cfg(test)]
impl KhoBiMat for KhoBoNho {
    fn doc(&self, khoa: &str) -> Option<Zeroizing<String>> {
        self.0.lock().ok()?.get(khoa).map(|v| Zeroizing::new(v.clone()))
    }
    fn luu(&self, khoa: &str, gia_tri: &str) -> Result<(), String> {
        self.0.lock().map_err(|_| "kho bị khoá".to_string())?.insert(khoa.to_string(), gia_tri.to_string());
        Ok(())
    }
    fn xoa(&self, khoa: &str) -> Result<(), String> {
        self.0.lock().map_err(|_| "kho bị khoá".to_string())?.remove(khoa);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn luu_doc_xoa_theo_tung_loai_khong_lan_nhau() {
        let kho = KhoBoNho::default();
        assert!(doc_truy_cap(&kho, LoaiLuuTru::S3).is_none());
        luu_truy_cap(&kho, LoaiLuuTru::S3, " AKIA1 ", "bi-mat-s3").unwrap();
        luu_truy_cap(&kho, LoaiLuuTru::MinIo, "minio-user", "minio-pass").unwrap();
        let k = doc_truy_cap(&kho, LoaiLuuTru::S3).unwrap();
        assert_eq!((k.access.as_str(), k.bi_mat.as_str()), ("AKIA1", "bi-mat-s3"));
        assert_eq!(doc_truy_cap(&kho, LoaiLuuTru::MinIo).unwrap().access, "minio-user");
        assert!(doc_truy_cap(&kho, LoaiLuuTru::Gcs).is_none());
        luu_truy_cap(&kho, LoaiLuuTru::S3, "", "").unwrap();
        assert!(doc_truy_cap(&kho, LoaiLuuTru::S3).is_none());
        assert_eq!(kho.so_muc(), 2, "MinIO còn nguyên");
    }

    #[test]
    fn nhom_boc_tach_khong_dung_khoa_cua_scan_canon() {
        let kho = KhoBoNho::default();
        luu_truy_cap(&kho, LoaiLuuTru::MinIo, "scan-user", "scan-pass").unwrap();
        assert!(doc_truy_cap_nhom(&kho, NHOM_BOC_TACH, LoaiLuuTru::MinIo).is_none());
        luu_truy_cap_nhom(&kho, NHOM_BOC_TACH, LoaiLuuTru::MinIo, "bt-user", "bt-pass").unwrap();
        assert_eq!(doc_truy_cap(&kho, LoaiLuuTru::MinIo).unwrap().access, "scan-user");
        assert_eq!(doc_truy_cap_nhom(&kho, NHOM_BOC_TACH, LoaiLuuTru::MinIo).unwrap().access, "bt-user");
        assert_eq!(kho.doc("luu-tru.minio.access").unwrap().as_str(), "scan-user", "tên mục của Scan Canon không đổi");
        luu_truy_cap_nhom(&kho, NHOM_BOC_TACH, LoaiLuuTru::MinIo, "", "").unwrap();
        assert!(doc_truy_cap_nhom(&kho, NHOM_BOC_TACH, LoaiLuuTru::MinIo).is_none());
        assert!(doc_truy_cap(&kho, LoaiLuuTru::MinIo).is_some());
    }

    #[test]
    fn chi_nhap_mot_nua_bi_tu_choi_va_khong_ghi_gi() {
        let kho = KhoBoNho::default();
        assert!(luu_truy_cap(&kho, LoaiLuuTru::Gcs, "chi-co-access", "").is_err());
        assert!(luu_truy_cap(&kho, LoaiLuuTru::Gcs, "", "chi-co-secret").is_err());
        assert_eq!(kho.so_muc(), 0);
    }

    /// Kho mà mục `secret` luôn lỗi khi ghi: mục `access` đã ghi phải được thu hồi.
    struct KhoLoiBiMat(KhoBoNho);
    impl KhoBiMat for KhoLoiBiMat {
        fn doc(&self, k: &str) -> Option<Zeroizing<String>> {
            self.0.doc(k)
        }
        fn luu(&self, k: &str, v: &str) -> Result<(), String> {
            if k.ends_with(".secret") { Err("lỗi giả".into()) } else { self.0.luu(k, v) }
        }
        fn xoa(&self, k: &str) -> Result<(), String> {
            self.0.xoa(k)
        }
    }

    #[test]
    fn ghi_do_thi_thu_hoi_nua_da_ghi() {
        let kho = KhoLoiBiMat(KhoBoNho::default());
        assert!(luu_truy_cap(&kho, LoaiLuuTru::S3, "a", "b").is_err());
        assert_eq!(kho.0.so_muc(), 0);
    }

    /// Mã hoá giả: đảo chuỗi rồi gắn tên mục, để kiểm ràng buộc tên mục và file không chứa bản rõ.
    struct MaGia;
    impl MaHoa for MaGia {
        fn seal(&self, khoa: &str, gt: &str) -> Result<String, String> {
            Ok(format!("{khoa}|{}", gt.chars().rev().collect::<String>()))
        }
        fn open(&self, khoa: &str, ban_ma: &str) -> Result<Zeroizing<String>, String> {
            let dao = ban_ma.strip_prefix(&format!("{khoa}|")).ok_or("sai mục")?;
            Ok(Zeroizing::new(dao.chars().rev().collect()))
        }
    }

    fn thu_muc(ten: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("dema4_sc_bi_mat_{ten}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn kho_tep_chi_ghi_ban_ma_va_doc_lai_dung() {
        let d = thu_muc("tep");
        let kho = KhoTep::moi(d.join(TEN_FILE), MaGia);
        luu_truy_cap(&kho, LoaiLuuTru::S3, "AKIAEXAMPLE", "SECRET-KHONG-DUOC-LO").unwrap();
        let noi_dung = std::fs::read_to_string(d.join(TEN_FILE)).unwrap();
        assert!(!noi_dung.contains("SECRET-KHONG-DUOC-LO") && !noi_dung.contains("AKIAEXAMPLE"));
        let k = doc_truy_cap(&kho, LoaiLuuTru::S3).unwrap();
        assert_eq!((k.access.as_str(), k.bi_mat.as_str()), ("AKIAEXAMPLE", "SECRET-KHONG-DUOC-LO"));
        luu_truy_cap(&kho, LoaiLuuTru::S3, "", "").unwrap();
        assert!(!d.join(TEN_FILE).exists(), "kho rỗng thì xoá file");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn kho_tep_ban_ma_hong_bi_bo_va_doc_ra_none() {
        let d = thu_muc("hong");
        let kho = KhoTep::moi(d.join(TEN_FILE), MaGia);
        kho.luu("luu-tru.s3.access", "a").unwrap();
        std::fs::write(d.join(TEN_FILE), r#"{"luu-tru.s3.access":"muc-khac|x"}"#).unwrap();
        assert!(kho.doc("luu-tru.s3.access").is_none());
        assert!(std::fs::read_to_string(d.join(TEN_FILE)).unwrap().contains("muc-khac"), "mục không giải mã được vẫn giữ nguyên trên đĩa");
        std::fs::write(d.join(TEN_FILE), "khong phai json").unwrap();
        assert!(kho.doc("x").is_none());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn ma_aes_khoi_phuc_dung_va_moi_lan_mot_nonce() {
        let ma = aes::MaAes::tu_khoa("bi-mat", "MAY-A");
        let a = ma.seal("luu-tru.s3.secret", "gia-tri-bi-mat").unwrap();
        assert!(!a.contains("gia-tri-bi-mat"));
        assert_eq!(ma.open("luu-tru.s3.secret", &a).unwrap().as_str(), "gia-tri-bi-mat");
        assert_ne!(a, ma.seal("luu-tru.s3.secret", "gia-tri-bi-mat").unwrap(), "nonce ngẫu nhiên");
    }

    #[test]
    fn ma_aes_sai_may_sai_khoa_sai_muc_deu_khong_mo_duoc() {
        let ma = aes::MaAes::tu_khoa("bi-mat", "MAY-A");
        let a = ma.seal("muc-1", "x").unwrap();
        assert!(aes::MaAes::tu_khoa("bi-mat", "MAY-B").open("muc-1", &a).is_err(), "chép sang máy khác");
        assert!(aes::MaAes::tu_khoa("bi-mat-khac", "MAY-A").open("muc-1", &a).is_err(), "bản build khác");
        assert!(ma.open("muc-2", &a).is_err(), "AAD là tên mục");
        assert!(ma.open("muc-1", "khong-phai-base64!!").is_err());
        assert!(ma.open("muc-1", "AAAA").is_err(), "quá ngắn");
    }

    #[test]
    fn kho_tep_aes_doc_lai_va_bo_muc_cua_may_khac() {
        let d = thu_muc("aes");
        let f = d.join(TEN_FILE);
        let kho = KhoTep::moi(f.clone(), aes::MaAes::tu_khoa("bi-mat", "MAY-A"));
        luu_truy_cap(&kho, LoaiLuuTru::MinIo, "AKIA-AES", "SECRET-AES").unwrap();
        let tren_dia = std::fs::read_to_string(&f).unwrap();
        assert!(!tren_dia.contains("AKIA-AES") && !tren_dia.contains("SECRET-AES"));
        assert_eq!(doc_truy_cap(&kho, LoaiLuuTru::MinIo).unwrap().bi_mat.as_str(), "SECRET-AES");
        let may_khac = KhoTep::moi(f.clone(), aes::MaAes::tu_khoa("bi-mat", "MAY-B"));
        assert!(doc_truy_cap(&may_khac, LoaiLuuTru::MinIo).is_none());
        assert!(std::fs::read_to_string(&f).unwrap().contains("luu-tru.minio.access"), "máy khác đọc hụt không được xoá mất khoá của máy này");
        assert_eq!(doc_truy_cap(&kho, LoaiLuuTru::MinIo).unwrap().bi_mat.as_str(), "SECRET-AES", "mở lại đúng máy vẫn đọc được");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn khoa_ma_luu_that_xuong_dia_doc_lai_sau_khi_mo_lai_app() {
        let d = thu_muc("that");
        let f = d.join("con").join(TEN_FILE);
        let lan_1 = kho_tep_that(f.clone());
        luu_truy_cap_ma(&*lan_1, "4063ca18", "AKIA-THAT", "SECRET-THAT").unwrap();
        assert!(f.is_file(), "thư mục cha chưa có vẫn được tạo và file kho khoá có thật");
        let tren_dia = std::fs::read_to_string(&f).unwrap();
        assert!(!tren_dia.contains("AKIA-THAT") && !tren_dia.contains("SECRET-THAT"));
        drop(lan_1);
        let lan_2 = kho_tep_that(f.clone());
        let k = doc_truy_cap_ma(&*lan_2, "4063ca18").expect("khoá còn sau khi mở lại app");
        assert_eq!((k.access.as_str(), k.bi_mat.as_str()), ("AKIA-THAT", "SECRET-THAT"));
        assert!(!khoa_ma_chi_trong_phien(&*lan_2, "4063ca18"));
        luu_truy_cap_ma(&*lan_2, "4063ca18", "", "").unwrap();
        assert!(doc_truy_cap_ma(&*kho_tep_that(f), "4063ca18").is_none(), "xoá khoá cũng bền");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn khoa_khong_nho_chi_o_bo_nho_phien_va_mat_khi_mo_lai_app() {
        let d = thu_muc("phien");
        let f = d.join(TEN_FILE);
        let lan_1 = kho_tep_that(f.clone());
        luu_truy_cap_ma_phien(&*lan_1, "k1", "A-PHIEN", "S-PHIEN").unwrap();
        assert_eq!(doc_truy_cap_ma(&*lan_1, "k1").unwrap().bi_mat.as_str(), "S-PHIEN", "trong phiên vẫn đọc được");
        assert!(khoa_ma_chi_trong_phien(&*lan_1, "k1"));
        assert!(!f.exists(), "khoá không nhớ không được ghi ra đĩa");
        assert!(doc_truy_cap_ma(&*kho_tep_that(f.clone()), "k1").is_none(), "mở lại app là mất");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn nho_lai_thay_khoa_phien_va_khoa_phien_thay_khoa_da_nho() {
        let d = thu_muc("doi");
        let f = d.join(TEN_FILE);
        let kho = kho_tep_that(f.clone());
        luu_truy_cap_ma(&*kho, "k1", "A-NHO", "S-NHO").unwrap();
        luu_truy_cap_ma_phien(&*kho, "k1", "A-PHIEN", "S-PHIEN").unwrap();
        assert_eq!(doc_truy_cap_ma(&*kho, "k1").unwrap().access, "A-PHIEN");
        assert!(doc_truy_cap_ma(&*kho_tep_that(f.clone()), "k1").is_none(), "bản đã nhớ cũ bị bỏ, không đọc nhầm khoá cũ ở lần sau");
        luu_truy_cap_ma(&*kho, "k1", "A-MOI", "S-MOI").unwrap();
        assert!(!khoa_ma_chi_trong_phien(&*kho, "k1"), "nhớ lại thì thôi là khoá phiên");
        assert_eq!(doc_truy_cap_ma(&*kho_tep_that(f), "k1").unwrap().access, "A-MOI");
        luu_truy_cap_ma_phien(&*kho, "k2", "A2", "S2").unwrap();
        luu_truy_cap_ma(&*kho, "k2", "", "").unwrap();
        assert!(doc_truy_cap_ma(&*kho, "k2").is_none(), "xoá khoá cũng xoá bản phiên");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn ghi_loi_thi_bao_loi_khong_nuot() {
        let d = thu_muc("loi");
        std::fs::write(d.join("la_file"), "x").unwrap();
        let kho = kho_tep_that(d.join("la_file").join(TEN_FILE));
        let loi = luu_truy_cap_ma(&*kho, "k1", "A", "S").unwrap_err();
        assert!(loi.contains("Không ghi được kho khoá"), "{loi}");
        assert!(doc_truy_cap_ma(&*kho, "k1").is_none());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn id_goc_may_on_dinh_giua_cac_lan_goi() {
        assert_eq!(crate::chung::license::id_goc_may(), crate::chung::license::id_goc_may());
        let a = aes::MaAes::cho_may().seal("m", "v").unwrap();
        assert_eq!(aes::MaAes::cho_may().open("m", &a).unwrap().as_str(), "v", "khoá AES của máy này giống nhau giữa hai lần dựng");
    }
}
