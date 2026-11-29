//! Lưu mã PIN trong kho bí mật của hệ điều hành (DPAPI trên Windows, Keychain trên macOS).
//!
//! Chỉ lưu khi người dùng bật "Nhớ mã PIN". Khoá lưu là thumbprint chuẩn hoá của chứng thư nên PIN của chứng thư này
//! không dùng được cho chứng thư khác. PIN không bao giờ vào log, cấu hình, phiên hay thông báo lỗi; PIN rõ luôn nằm
//! trong `Zeroizing`. Không struct nào ở đây tự suy ra `Debug` trên dữ liệu PIN.

use zeroize::Zeroizing;

use super::loi_ky::{ErrorCode, LoiKy, Result};

#[cfg(any(windows, test))]
use std::{collections::BTreeMap, path::PathBuf, sync::Mutex};

/// Độ dài PIN chấp nhận (token bit4id / SafeNet: 4–16 ký tự, để dư tới 32).
pub const PIN_MIN_LEN: usize = 4;
pub const PIN_MAX_LEN: usize = 32;

/// Tên file (trong thư mục dữ liệu của app) chứa các PIN đã mã hoá, chỉ dùng trên Windows.
#[cfg(any(windows, test))]
const TEN_FILE_PIN: &str = "ky_so_pin.json";

/// Thumbprint chuẩn hoá: bỏ khoảng trắng hai đầu, chữ hoa.
pub fn chuan_hoa_thumbprint(thumbprint: &str) -> String {
    thumbprint.trim().to_ascii_uppercase()
}

/// Kiểm độ dài và ký tự của PIN (không đưa PIN vào thông báo).
pub fn check_pin(pin: &str) -> Result<()> {
    let n = pin.chars().count();
    if !(PIN_MIN_LEN..=PIN_MAX_LEN).contains(&n) || pin.chars().any(char::is_control) {
        return Err(LoiKy::new(
            ErrorCode::PinIncorrect,
            format!("Mã PIN phải dài {PIN_MIN_LEN}–{PIN_MAX_LEN} ký tự và không chứa ký tự điều khiển."),
        ));
    }
    Ok(())
}

fn kiem_thumbprint(thumbprint: &str) -> Result<String> {
    let t = chuan_hoa_thumbprint(thumbprint);
    if t.is_empty() {
        return Err(LoiKy::new(ErrorCode::SignTokenInvalid, "Chưa chọn chứng thư để lưu mã PIN."));
    }
    Ok(t)
}

/// Kho PIN theo chứng thư.
pub trait KhoPin: Send + Sync {
    /// PIN đã lưu; bản lưu hỏng / không giải được thì xoá mục đó và trả `None`.
    fn doc(&self, thumbprint: &str) -> Option<Zeroizing<String>>;
    /// Lưu PIN sau khi `check_pin`.
    fn luu(&self, thumbprint: &str, pin: &str) -> Result<()>;
    /// Xoá PIN của một chứng thư (không có thì vẫn Ok).
    fn xoa(&self, thumbprint: &str) -> Result<()>;
    /// Xoá mọi PIN đã lưu; trả số mục đã xoá (nút "Xoá PIN đã lưu").
    fn xoa_het(&self) -> Result<usize>;
    /// Chứng thư này có PIN đã lưu.
    fn co(&self, thumbprint: &str) -> bool;
}

/// Kho PIN của hệ điều hành đang chạy. Nền tảng chưa hỗ trợ: kho rỗng, không lưu gì.
pub fn kho_pin() -> Box<dyn KhoPin> {
    #[cfg(windows)]
    {
        Box::new(KhoPinTep::moi(
            crate::chung::du_lieu_an::goc_du_lieu().join(TEN_FILE_PIN),
            super::mat_ma::win::pin_dpapi::PinDpapi,
        ))
    }
    #[cfg(target_os = "macos")]
    {
        Box::new(super::mat_ma::mac::keychain::KhoKeychain)
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        Box::new(KhoPinRong)
    }
}

/// Sau khi ký bằng PIN đã lưu mà token báo lỗi PIN: xoá PIN đã lưu (không tự thử lại để khỏi làm khoá token) và trả
/// lỗi để hiển thị. Lỗi khác giữ nguyên.
pub fn sau_loi_pin_da_luu(kho: &dyn KhoPin, thumbprint: &str, loi: LoiKy) -> LoiKy {
    match loi.code {
        ErrorCode::PinIncorrect => {
            // Xoá không được thì thông báo vẫn đúng ý: người dùng phải nhập lại; PIN còn lại sẽ lại bị xoá lần sau.
            let _ = kho.xoa(thumbprint);
            LoiKy::new(ErrorCode::PinIncorrect, "Mã PIN đã lưu không đúng, đã xoá; hãy nhập lại.")
        }
        ErrorCode::PinBlocked => {
            let _ = kho.xoa(thumbprint);
            loi
        }
        _ => loi,
    }
}

/// Kho dự phòng cho nền tảng không có kho bí mật: không lưu gì.
#[cfg(not(any(windows, target_os = "macos")))]
#[derive(Debug, Default)]
struct KhoPinRong;

#[cfg(not(any(windows, target_os = "macos")))]
impl KhoPin for KhoPinRong {
    fn doc(&self, _: &str) -> Option<Zeroizing<String>> {
        None
    }
    fn luu(&self, _: &str, pin: &str) -> Result<()> {
        check_pin(pin)
    }
    fn xoa(&self, _: &str) -> Result<()> {
        Ok(())
    }
    fn xoa_het(&self) -> Result<usize> {
        Ok(0)
    }
    fn co(&self, _: &str) -> bool {
        false
    }
}

/// Mã hoá một PIN gắn với thumbprint (DPAPI trên Windows; giả trong test).
#[cfg(any(windows, test))]
pub(crate) trait MaHoaPin: Send + Sync {
    fn seal(&self, thumbprint: &str, pin: &str) -> Result<String>;
    fn open(&self, thumbprint: &str, sealed: &str) -> Result<Zeroizing<String>>;
}

/// Kho PIN dạng file JSON `{"<THUMBPRINT>": "<bản mã base64>"}`; chỉ bản mã nằm trên đĩa. File này tách khỏi
/// `.dema4_saomai.cfg` vì cấu hình có thể bị chép / gửi khi cần hỗ trợ.
#[cfg(any(windows, test))]
pub(crate) struct KhoPinTep<M: MaHoaPin> {
    duong_dan: PathBuf,
    ma: M,
    khoa: Mutex<()>,
}

#[cfg(any(windows, test))]
impl<M: MaHoaPin> std::fmt::Debug for KhoPinTep<M> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("KhoPinTep").field("duong_dan", &self.duong_dan).finish_non_exhaustive()
    }
}

#[cfg(any(windows, test))]
impl<M: MaHoaPin> KhoPinTep<M> {
    pub(crate) fn moi(duong_dan: PathBuf, ma: M) -> Self {
        Self { duong_dan, ma, khoa: Mutex::new(()) }
    }

    /// File thiếu hoặc hỏng coi như chưa lưu gì (PIN chỉ là tiện lợi, nhập lại được).
    fn doc_bang(&self) -> BTreeMap<String, String> {
        std::fs::read_to_string(&self.duong_dan)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    fn ghi_bang(&self, bang: &BTreeMap<String, String>) -> Result<()> {
        let loi = |e: String| LoiKy::new(ErrorCode::System, format!("Không ghi được kho mã PIN: {e}"));
        if bang.is_empty() {
            return match std::fs::remove_file(&self.duong_dan) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(loi(e.to_string())),
                _ => Ok(()),
            };
        }
        let json = serde_json::to_string(bang).map_err(|e| loi(e.to_string()))?;
        crate::chung::ghi_file::ghi_an_toan(&self.duong_dan, json).map_err(|e| loi(e.to_string()))
    }

    fn lay_khoa(&self) -> std::sync::MutexGuard<'_, ()> {
        self.khoa.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

#[cfg(any(windows, test))]
impl<M: MaHoaPin> KhoPin for KhoPinTep<M> {
    fn doc(&self, thumbprint: &str) -> Option<Zeroizing<String>> {
        let t = chuan_hoa_thumbprint(thumbprint);
        let _g = self.lay_khoa();
        let mut bang = self.doc_bang();
        let sealed = bang.get(&t)?.clone();
        match self.ma.open(&t, &sealed) {
            Ok(pin) => Some(pin),
            Err(_) => {
                // Bản mã hỏng, của tài khoản / máy khác: bỏ mục để lần sau hỏi lại.
                bang.remove(&t);
                let _ = self.ghi_bang(&bang);
                None
            }
        }
    }

    fn luu(&self, thumbprint: &str, pin: &str) -> Result<()> {
        check_pin(pin)?;
        let t = kiem_thumbprint(thumbprint)?;
        let sealed = self.ma.seal(&t, pin)?;
        let _g = self.lay_khoa();
        let mut bang = self.doc_bang();
        bang.insert(t, sealed);
        self.ghi_bang(&bang)
    }

    fn xoa(&self, thumbprint: &str) -> Result<()> {
        let t = chuan_hoa_thumbprint(thumbprint);
        let _g = self.lay_khoa();
        let mut bang = self.doc_bang();
        if bang.remove(&t).is_none() {
            return Ok(());
        }
        self.ghi_bang(&bang)
    }

    fn xoa_het(&self) -> Result<usize> {
        let _g = self.lay_khoa();
        let bang = self.doc_bang();
        let n = bang.len();
        self.ghi_bang(&BTreeMap::new())?;
        Ok(n)
    }

    fn co(&self, thumbprint: &str) -> bool {
        let t = chuan_hoa_thumbprint(thumbprint);
        let _g = self.lay_khoa();
        self.doc_bang().contains_key(&t)
    }
}

#[cfg(test)]
pub(crate) use thu::KhoPinBoNho;

#[cfg(test)]
mod thu {
    use super::*;

    /// Kho trong bộ nhớ cho test của lô ký và giao diện.
    #[derive(Default)]
    pub(crate) struct KhoPinBoNho(Mutex<BTreeMap<String, String>>);

    impl std::fmt::Debug for KhoPinBoNho {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            let n = self.0.lock().map(|m| m.len()).unwrap_or(0);
            f.debug_struct("KhoPinBoNho").field("so_muc", &n).finish()
        }
    }

    impl KhoPin for KhoPinBoNho {
        fn doc(&self, t: &str) -> Option<Zeroizing<String>> {
            let m = self.0.lock().ok()?;
            m.get(&chuan_hoa_thumbprint(t)).map(|p| Zeroizing::new(p.clone()))
        }
        fn luu(&self, t: &str, pin: &str) -> Result<()> {
            check_pin(pin)?;
            let t = kiem_thumbprint(t)?;
            if let Ok(mut m) = self.0.lock() {
                m.insert(t, pin.to_owned());
            }
            Ok(())
        }
        fn xoa(&self, t: &str) -> Result<()> {
            if let Ok(mut m) = self.0.lock() {
                m.remove(&chuan_hoa_thumbprint(t));
            }
            Ok(())
        }
        fn xoa_het(&self) -> Result<usize> {
            let mut m = self.0.lock().map_err(|_| LoiKy::from_code(ErrorCode::System))?;
            let n = m.len();
            m.clear();
            Ok(n)
        }
        fn co(&self, t: &str) -> bool {
            self.0.lock().is_ok_and(|m| m.contains_key(&chuan_hoa_thumbprint(t)))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PIN_MAU: &str = "7391@mau";
    const THUMB: &str = "ab12cd34";

    fn kho_bo_nho() -> KhoPinBoNho {
        KhoPinBoNho::default()
    }

    /// Mã hoá giả: đảo chuỗi rồi gắn thumbprint, để kiểm ràng buộc thumbprint và file không chứa PIN rõ.
    struct MaGia;
    impl MaHoaPin for MaGia {
        fn seal(&self, t: &str, pin: &str) -> Result<String> {
            check_pin(pin)?;
            let dao: String = pin.chars().rev().collect();
            Ok(format!("{t}|{dao}"))
        }
        fn open(&self, t: &str, sealed: &str) -> Result<Zeroizing<String>> {
            let dao = sealed
                .strip_prefix(&format!("{t}|"))
                .ok_or_else(|| LoiKy::from_code(ErrorCode::System))?;
            Ok(Zeroizing::new(dao.chars().rev().collect()))
        }
    }

    fn thu_muc(ten: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("dema4_kho_pin_{ten}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn kho_tep(d: &std::path::Path) -> KhoPinTep<MaGia> {
        KhoPinTep::moi(d.join(TEN_FILE_PIN), MaGia)
    }

    #[test]
    fn kho_bo_nho_luu_doc_xoa_va_xoa_het() {
        let kho = kho_bo_nho();
        assert!(!kho.co(THUMB));
        kho.luu(THUMB, PIN_MAU).unwrap();
        kho.luu("EF56", "123456").unwrap();
        assert!(kho.co(THUMB));
        assert_eq!(kho.doc(THUMB).unwrap().as_str(), PIN_MAU);
        kho.xoa(THUMB).unwrap();
        assert!(kho.doc(THUMB).is_none());
        kho.xoa("khong-co").unwrap();
        assert_eq!(kho.xoa_het().unwrap(), 1);
        assert!(!kho.co("EF56"));
    }

    #[test]
    fn thumbprint_khong_phan_biet_hoa_thuong_va_khoang_trang() {
        let kho = kho_bo_nho();
        kho.luu("  ab12  ", PIN_MAU).unwrap();
        assert!(kho.co("AB12"));
        assert_eq!(kho.doc("Ab12").unwrap().as_str(), PIN_MAU);
        assert_eq!(chuan_hoa_thumbprint(" aB1 "), "AB1");
    }

    #[test]
    fn pin_khong_hop_le_bi_tu_choi_va_khong_lo_pin_trong_loi() {
        for xau in ["12", "12\n34", &"9".repeat(33), ""] {
            for kho in [&kho_bo_nho() as &dyn KhoPin, &kho_tep(&thu_muc("hl"))] {
                let loi = kho.luu(THUMB, xau).unwrap_err();
                assert_eq!(loi.code, ErrorCode::PinIncorrect);
                if xau.len() > 3 {
                    assert!(!loi.message.contains(xau));
                }
                assert!(!kho.co(THUMB));
            }
        }
        assert!(kho_bo_nho().luu("  ", PIN_MAU).is_err(), "thumbprint rỗng");
    }

    #[test]
    fn kho_tep_khong_chua_pin_ro_doc_lai_dung_va_khoa_theo_thumbprint() {
        let d = thu_muc("tep");
        let kho = kho_tep(&d);
        kho.luu(THUMB, PIN_MAU).unwrap();
        let noi_dung = std::fs::read_to_string(d.join(TEN_FILE_PIN)).unwrap();
        assert!(!noi_dung.contains(PIN_MAU));
        assert!(noi_dung.contains("AB12CD34"));
        // Mở lại bằng đối tượng mới: dữ liệu ở file.
        assert_eq!(kho_tep(&d).doc("AB12CD34").unwrap().as_str(), PIN_MAU);
        assert!(kho.doc("CD34").is_none());
        assert!(!d.join(format!("{TEN_FILE_PIN}.tmp")).exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn muc_hong_tu_xoa_khi_doc_va_file_hong_coi_nhu_rong() {
        let d = thu_muc("hong");
        let kho = kho_tep(&d);
        kho.luu(THUMB, PIN_MAU).unwrap();
        kho.luu("EF56", "123456").unwrap();
        // Làm hỏng bản mã của AB12CD34.
        let p = d.join(TEN_FILE_PIN);
        let sua = std::fs::read_to_string(&p).unwrap().replace("AB12CD34|", "khac|");
        std::fs::write(&p, sua).unwrap();
        assert!(kho.doc(THUMB).is_none());
        assert!(!kho.co(THUMB), "mục hỏng đã bị xoá");
        assert!(kho.co("EF56"), "mục khác giữ nguyên");
        std::fs::write(&p, "khong phai json").unwrap();
        assert!(!kho.co("EF56") && kho.doc("EF56").is_none());
        kho.luu("EF56", "123456").unwrap();
        assert!(kho.co("EF56"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn xoa_het_dem_so_muc_va_xoa_file() {
        let d = thu_muc("het");
        let kho = kho_tep(&d);
        assert_eq!(kho.xoa_het().unwrap(), 0);
        kho.luu("AA", "1234").unwrap();
        kho.luu("BB", "5678").unwrap();
        assert_eq!(kho.xoa_het().unwrap(), 2);
        assert!(!d.join(TEN_FILE_PIN).exists());
        assert!(!kho.co("AA"));
        kho.xoa("AA").unwrap();
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn pin_sai_xoa_pin_da_luu_va_bao_nhap_lai() {
        let kho = kho_bo_nho();
        kho.luu(THUMB, PIN_MAU).unwrap();
        let loi = sau_loi_pin_da_luu(&kho, THUMB, LoiKy::from_code(ErrorCode::PinIncorrect));
        assert_eq!(loi.code, ErrorCode::PinIncorrect);
        assert!(loi.message.contains("đã xoá"));
        assert!(!kho.co(THUMB));

        kho.luu(THUMB, PIN_MAU).unwrap();
        let khoa = sau_loi_pin_da_luu(&kho, THUMB, LoiKy::from_code(ErrorCode::PinBlocked));
        assert_eq!(khoa.code, ErrorCode::PinBlocked);
        assert!(!kho.co(THUMB));

        kho.luu(THUMB, PIN_MAU).unwrap();
        let khac = sau_loi_pin_da_luu(&kho, THUMB, LoiKy::from_code(ErrorCode::TokenRemoved));
        assert_eq!(khac.code, ErrorCode::TokenRemoved);
        assert!(kho.co(THUMB), "lỗi không liên quan PIN thì giữ PIN");
    }

    #[test]
    fn debug_khong_lo_pin() {
        let d = thu_muc("dbg");
        let tep = kho_tep(&d);
        let bo_nho = kho_bo_nho();
        tep.luu(THUMB, PIN_MAU).unwrap();
        bo_nho.luu(THUMB, PIN_MAU).unwrap();
        assert!(!format!("{tep:?}").contains(PIN_MAU));
        assert!(!format!("{bo_nho:?}").contains(PIN_MAU));
        let loi = LoiKy::from_code(ErrorCode::PinIncorrect);
        assert!(!format!("{loi:?}").contains(PIN_MAU));
        let _ = std::fs::remove_dir_all(&d);
    }
}
