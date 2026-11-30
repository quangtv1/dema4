//! Kho bí mật cho khoá truy cập của nơi lưu đám mây: Keychain (macOS), DPAPI + file mã hoá (Windows). Giá trị bí mật
//! không bao giờ vào cấu hình JSON, log hay thông báo lỗi; bản rõ luôn nằm trong `Zeroizing`.

use std::sync::Arc;

use zeroize::Zeroizing;

use super::luu_tru::{KhoaTruyCap, LoaiLuuTru};

/// Kho khoá-giá trị bí mật. Khoá là tên mục (không bí mật), giá trị là bí mật.
pub trait KhoBiMat: Send + Sync {
    fn doc(&self, khoa: &str) -> Option<Zeroizing<String>>;
    fn luu(&self, khoa: &str, gia_tri: &str) -> Result<(), String>;
    /// Không có mục thì vẫn `Ok`.
    fn xoa(&self, khoa: &str) -> Result<(), String>;
}

fn khoa_access(loai: LoaiLuuTru) -> String {
    format!("luu-tru.{}.access", loai.khoa())
}

fn khoa_bi_mat(loai: LoaiLuuTru) -> String {
    format!("luu-tru.{}.secret", loai.khoa())
}

/// Khoá truy cập đã lưu của `loai`; thiếu một trong hai thì `None`.
pub fn doc_truy_cap(kho: &dyn KhoBiMat, loai: LoaiLuuTru) -> Option<KhoaTruyCap> {
    let access = kho.doc(&khoa_access(loai))?;
    let bi_mat = kho.doc(&khoa_bi_mat(loai))?;
    Some(KhoaTruyCap { access: access.to_string(), bi_mat })
}

/// Lưu khoá truy cập của `loai`; cả hai rỗng thì xoá. Không lưu nửa vời: một mục lỗi thì thu hồi mục kia.
pub fn luu_truy_cap(kho: &dyn KhoBiMat, loai: LoaiLuuTru, access: &str, bi_mat: &str) -> Result<(), String> {
    let (access, bi_mat) = (access.trim(), bi_mat.trim());
    if access.is_empty() && bi_mat.is_empty() {
        kho.xoa(&khoa_access(loai))?;
        return kho.xoa(&khoa_bi_mat(loai));
    }
    if access.is_empty() || bi_mat.is_empty() {
        return Err("Cần nhập cả khoá truy cập (Access key) và khoá bí mật (Secret key).".into());
    }
    kho.luu(&khoa_access(loai), access)?;
    if let Err(e) = kho.luu(&khoa_bi_mat(loai), bi_mat) {
        let _ = kho.xoa(&khoa_access(loai));
        return Err(e);
    }
    Ok(())
}

/// Kho của hệ điều hành đang chạy. Nền tảng chưa hỗ trợ: không lưu được gì (báo lỗi khi lưu).
#[cfg(not(test))]
pub fn kho_he_thong() -> Arc<dyn KhoBiMat> {
    #[cfg(target_os = "macos")]
    {
        Arc::new(mac::KhoKeychain)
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

/// Bản test không bao giờ chạm vào Keychain / DPAPI thật: mỗi lần gọi một kho trong bộ nhớ.
#[cfg(test)]
pub fn kho_he_thong() -> Arc<dyn KhoBiMat> {
    Arc::new(KhoBoNho::default())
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

#[cfg(target_os = "macos")]
#[cfg_attr(test, allow(dead_code))]
mod mac {
    use security_framework::passwords::{delete_generic_password, get_generic_password, set_generic_password};
    use zeroize::Zeroizing;

    use super::KhoBiMat;

    /// Tên service của mục Keychain (account = tên mục).
    const SERVICE: &str = "vn.saomai.sohoa-sm.scan-canon.luu-tru";
    /// Tên service trước khi ứng dụng đổi tên: đọc dự phòng, chuyển sang tên mới khi gặp.
    const SERVICE_CU: &str = "vn.saomai.dema4.scan-canon.luu-tru";
    /// `errSecItemNotFound`.
    const KHONG_THAY: i32 = -25300;

    pub(super) struct KhoKeychain;

    impl KhoBiMat for KhoKeychain {
        fn doc(&self, khoa: &str) -> Option<Zeroizing<String>> {
            let byte = Zeroizing::new(crate::chung::chuyen_khoa::doc_roi_chuyen(
                || get_generic_password(SERVICE, khoa).ok(),
                || get_generic_password(SERVICE_CU, khoa).ok(),
                |b| set_generic_password(SERVICE, khoa, b).is_ok(),
                || {
                    let _ = delete_generic_password(SERVICE_CU, khoa);
                },
            )?);
            String::from_utf8(byte.to_vec()).ok().map(Zeroizing::new)
        }

        fn luu(&self, khoa: &str, gia_tri: &str) -> Result<(), String> {
            set_generic_password(SERVICE, khoa, gia_tri.as_bytes()).map_err(|e| format!("Keychain không lưu được khoá truy cập (mã {}).", e.code()))?;
            let _ = delete_generic_password(SERVICE_CU, khoa); // bản dưới tên cũ (nếu có) đã lỗi thời
            Ok(())
        }

        fn xoa(&self, khoa: &str) -> Result<(), String> {
            let _ = delete_generic_password(SERVICE_CU, khoa);
            match delete_generic_password(SERVICE, khoa) {
                Err(e) if e.code() != KHONG_THAY => Err(format!("Keychain không xoá được khoá truy cập (mã {}).", e.code())),
                _ => Ok(()),
            }
        }
    }
}

/// Tên file (trong thư mục dữ liệu của app) chứa các mục đã mã hoá, chỉ dùng trên Windows.
#[cfg(any(windows, test))]
const TEN_FILE: &str = "scan_canon_khoa.json";

/// Mã hoá một giá trị gắn với tên mục (DPAPI trên Windows; giả trong test).
#[cfg(any(windows, test))]
pub(crate) trait MaHoa: Send + Sync {
    fn seal(&self, khoa: &str, gia_tri: &str) -> Result<String, String>;
    fn open(&self, khoa: &str, ban_ma: &str) -> Result<Zeroizing<String>, String>;
}

/// Kho dạng file JSON `{"<mục>": "<bản mã base64>"}`: chỉ bản mã nằm trên đĩa, tách khỏi file cấu hình vì cấu hình có
/// thể bị chép / gửi khi cần hỗ trợ.
#[cfg(any(windows, test))]
pub(crate) struct KhoTep<M: MaHoa> {
    duong_dan: std::path::PathBuf,
    ma: M,
    khoa: std::sync::Mutex<()>,
}

#[cfg(any(windows, test))]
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
        crate::chung::ghi_file::ghi_an_toan(&self.duong_dan, json).map_err(|e| loi(e.to_string()))
    }

    fn khoa_ghi(&self) -> std::sync::MutexGuard<'_, ()> {
        self.khoa.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

#[cfg(any(windows, test))]
impl<M: MaHoa> KhoBiMat for KhoTep<M> {
    fn doc(&self, khoa: &str) -> Option<Zeroizing<String>> {
        let _g = self.khoa_ghi();
        let mut bang = self.doc_bang();
        let ban_ma = bang.get(khoa)?.clone();
        match self.ma.open(khoa, &ban_ma) {
            Ok(v) => Some(v),
            Err(_) => {
                // Bản mã hỏng hoặc của tài khoản / máy khác: bỏ mục để người dùng nhập lại
                bang.remove(khoa);
                let _ = self.ghi_bang(&bang);
                None
            }
        }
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
        assert!(!std::fs::read_to_string(d.join(TEN_FILE)).map_or(false, |s| s.contains("muc-khac")), "mục hỏng đã bị dọn");
        std::fs::write(d.join(TEN_FILE), "khong phai json").unwrap();
        assert!(kho.doc("x").is_none());
        let _ = std::fs::remove_dir_all(&d);
    }
}
