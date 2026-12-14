//! Một lần chạy cả profile Bóc tách: tên file Excel (1 nguồn theo mẫu, nhiều nguồn theo `<profile>_<yyyymmdd_HHMM>`),
//! bản ghi lần chạy để sửa tay / đọc lại / chạy lại file lỗi ghi đúng file đó, và dựng các thành viên mô hình từ profile.
//! Không phụ thuộc giao diện.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use chrono::{DateTime, Local};
use serde::{Deserialize, Serialize};

use super::mo_hinh::{DemToken, KetNoi, NhipGoi};
use super::nhom_mo_hinh::ThanhVien;
use super::profile::{khoa_mo_hinh, tim, GioiHan, LoaiMoHinh, MoHinhKho, MoHinhProfile, ProfileBocTach};

/// File ghi lần chạy gần nhất của từng profile, nằm trong thư mục Excel.
pub const FILE_LAN_CHAY: &str = ".boc_tach_lan_chay.json";

/// Tên file dùng được trên mọi hệ điều hành: ký tự cấm của Windows và ký tự điều khiển → `_`; không để đuôi chấm / cách.
pub fn ten_tep_an_toan(s: &str) -> String {
    let t: String = s.trim().chars().map(|c| if c.is_control() || matches!(c, '<' | '>' | ':' | '"' | '|' | '?' | '*' | '\\' | '/') { '_' } else { c }).collect();
    t.trim_end_matches(['.', ' ']).to_string()
}

/// Tên file Excel (không đuôi) của profile 1 nguồn theo mẫu `{nguon}` `{profile}` `{ngay}`; mẫu trống → `<nguồn>_boc_tach`.
pub fn ten_excel_mot_nguon(mau: &str, nguon: &str, profile: &str, ngay: &str) -> String {
    let mau = if mau.trim().is_empty() { crate::chung::cau_hinh::MAU_TEN_EXCEL_MAC_DINH } else { mau.trim() };
    let ten = ten_tep_an_toan(&mau.replace("{nguon}", nguon).replace("{profile}", profile).replace("{ngay}", ngay));
    let ten = ten.strip_suffix(".xlsx").map_or(ten.clone(), str::to_string);
    if ten.is_empty() { "boc_tach".into() } else { ten }
}

/// Thư mục ghi Excel: thư mục khai ở profile; trống → cạnh thư mục nguồn (`thu_muc_nguon.parent()`).
fn thu_muc_ghi(thu_muc_excel: &str, thu_muc_nguon: &Path) -> PathBuf {
    if thu_muc_excel.trim().is_empty() { thu_muc_nguon.parent().map(Path::to_path_buf).unwrap_or_else(|| thu_muc_nguon.to_path_buf()) } else { PathBuf::from(thu_muc_excel.trim()) }
}

/// Excel của profile 1 nguồn: `<thư mục Excel>/<mẫu>.xlsx`. `ten_nguon` = tên thư mục nguồn (nguồn kho: tên thư mục trên kho,
/// không phải tên thư mục bộ đệm).
pub fn duong_dan_mot_nguon(thu_muc_nguon: &Path, ten_nguon: &str, thu_muc_excel: &str, mau: &str, profile: &str, luc: &DateTime<Local>) -> PathBuf {
    let ten = ten_excel_mot_nguon(mau, &ten_tep_an_toan(ten_nguon), profile, &luc.format("%Y%m%d").to_string());
    thu_muc_ghi(thu_muc_excel, thu_muc_nguon).join(format!("{ten}.xlsx"))
}

/// File Excel theo mẫu có `{ngay}` của ngày khác: `hom_nay` là đường dẫn tính theo hôm nay (chưa có file) → file cùng
/// thư mục khớp mẫu, chỉ khác 8 chữ số ngày, sửa gần nhất. Dùng cho "Mở Excel" khi mở lại thư mục sang ngày khác.
pub fn ban_ngay_khac(hom_nay: &Path) -> Option<PathBuf> {
    let ngay = Local::now().format("%Y%m%d").to_string();
    let ten = hom_nay.file_name()?.to_string_lossy().into_owned();
    let vt = ten.rfind(&ngay)?;
    let (dau, cuoi) = (&ten[..vt], &ten[vt + ngay.len()..]);
    std::fs::read_dir(hom_nay.parent()?)
        .ok()?
        .flatten()
        .filter_map(|e| {
            let t = e.file_name().to_string_lossy().into_owned();
            let giua = t.strip_prefix(dau)?.strip_suffix(cuoi)?;
            if giua.len() != 8 || !giua.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            Some((e.metadata().ok()?.modified().ok()?, e.path()))
        })
        .max_by_key(|(luc, _)| *luc)
        .map(|(_, p)| p)
}

/// Excel của lần chạy nhiều nguồn: `<thư mục Excel>/<tên profile>_<yyyymmdd_HHMM lúc bắt đầu>.xlsx`; profile đặt tên riêng
/// (`ten_rieng`, mẫu `{profile}` `{ngay}`, `{nguon}` = tên profile) → `<tên riêng>.xlsx`.
pub fn duong_dan_nhieu_nguon(thu_muc_excel: &Path, ten_profile: &str, ten_rieng: &str, bat_dau: &DateTime<Local>) -> PathBuf {
    if !ten_rieng.trim().is_empty() {
        let p = ten_tep_an_toan(ten_profile);
        return thu_muc_excel.join(format!("{}.xlsx", ten_excel_mot_nguon(ten_rieng, &p, &p, &bat_dau.format("%Y%m%d").to_string())));
    }
    let ten = match ten_tep_an_toan(ten_profile) {
        t if t.is_empty() => "profile".to_string(),
        t => t,
    };
    thu_muc_excel.join(format!("{ten}_{}.xlsx", bat_dau.format("%Y%m%d_%H%M")))
}

/// Lần chạy nhiều nguồn gần nhất của 1 profile: file Excel đã chốt lúc bắt đầu chạy.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BanGhiLanChay {
    pub excel: String,
    /// Lúc bắt đầu chạy (dd/mm/yyyy HH:MM:SS) — chỉ để người đọc file tra cứu.
    pub bat_dau: String,
}

fn file_lan_chay(thu_muc_excel: &Path) -> PathBuf {
    thu_muc_excel.join(FILE_LAN_CHAY)
}

/// Bản ghi lần chạy của profile `ma` trong thư mục Excel (không có / hỏng → `None`).
pub fn doc_lan_chay(thu_muc_excel: &Path, ma: &str) -> Option<BanGhiLanChay> {
    let nd = std::fs::read_to_string(file_lan_chay(thu_muc_excel)).ok()?;
    serde_json::from_str::<BTreeMap<String, BanGhiLanChay>>(&nd).ok()?.remove(ma)
}

/// Ghi bản ghi lần chạy của profile `ma` (giữ bản ghi các profile khác dùng chung thư mục Excel).
pub fn ghi_lan_chay(thu_muc_excel: &Path, ma: &str, b: &BanGhiLanChay) -> Result<(), String> {
    let f = file_lan_chay(thu_muc_excel);
    let mut tat_ca: BTreeMap<String, BanGhiLanChay> = std::fs::read_to_string(&f).ok().and_then(|nd| serde_json::from_str(&nd).ok()).unwrap_or_default();
    tat_ca.insert(ma.to_string(), b.clone());
    std::fs::create_dir_all(thu_muc_excel).map_err(|e| format!("Không tạo được thư mục {}: {e}", thu_muc_excel.display()))?;
    let nd = serde_json::to_string_pretty(&tat_ca).map_err(|e| e.to_string())?;
    std::fs::write(&f, nd).map_err(|e| format!("Không ghi được {}: {e}", f.display()))
}

/// Mô hình đang bật của profile dùng gọi trực tiếp (không phải lô), đã khai đủ thông số + khoá.
pub struct MoHinhChay<'a> {
    pub kho: &'a MoHinhKho,
    pub ct: &'a MoHinhProfile,
    pub khoa: &'a str,
}

/// Các mô hình gọi trực tiếp đang bật và dùng được, theo thứ tự trong profile.
pub fn mo_hinh_chay<'a>(p: &'a ProfileBocTach, kho: &'a [MoHinhKho], khoa: &'a BTreeMap<String, String>) -> Vec<MoHinhChay<'a>> {
    p.mo_hinh
        .iter()
        .filter(|m| m.bat)
        .filter_map(|m| tim(kho, &m.ma).map(|k| (k, m)))
        // Profile gửi theo lô: Gemini đi lô, không gọi trực tiếp
        .filter(|(k, _)| !(p.lo && k.loai == LoaiMoHinh::Gemini))
        .map(|(k, m)| MoHinhChay { kho: k, ct: m, khoa: khoa_mo_hinh(khoa, k) })
        .filter(|m| m.kho.da_cai(m.khoa))
        .collect()
}

/// Mô hình Gemini đang bật của profile bật gửi theo lô.
pub fn mo_hinh_lo<'a>(p: &'a ProfileBocTach, kho: &'a [MoHinhKho]) -> Option<(&'a MoHinhKho, &'a MoHinhProfile)> {
    p.mo_hinh.iter().filter(|m| m.bat).filter_map(|m| tim(kho, &m.ma).map(|k| (k, m))).find(|(k, _)| p.lo && k.loai == LoaiMoHinh::Gemini)
}

/// Kết nối + giới hạn của 1 mô hình trong lần chạy. Kết nối nhân bản dùng chung bộ đếm token và nhịp gửi, nên chạy
/// nhiều nguồn nối tiếp vẫn cộng dồn token và giữ nhịp liên tục.
#[derive(Clone)]
pub struct MauThanhVien {
    pub ten: String,
    pub ket_noi: KetNoi,
    pub gioi_han: GioiHan,
    pub trong_so: u32,
}

impl MauThanhVien {
    pub fn tu_profile(m: &MoHinhChay) -> Self {
        Self { ten: m.kho.ten.clone(), ket_noi: m.kho.ket_noi(&m.ct.gioi_han, m.khoa), gioi_han: m.ct.gioi_han, trong_so: m.ct.trong_so.max(1) }
    }

    /// Thành viên cho `chay_nhom`: dùng chung bộ đếm / nhịp với mẫu.
    pub fn thanh_vien(&self) -> ThanhVien {
        ThanhVien { ten: self.ten.clone(), mo_hinh: Box::new(self.ket_noi.clone()), anh: self.gioi_han.anh(), song_song: self.gioi_han.song_song_chay(), trong_so: self.trong_so }
    }
}

/// Bộ đếm token và nhịp gửi của mọi thành viên (thanh đáy cộng token cả nhóm; Dừng huỷ nhịp của từng mô hình).
pub fn bo_dem(mau: &[MauThanhVien]) -> Vec<Arc<DemToken>> {
    mau.iter().map(|m| m.ket_noi.dem.clone()).collect()
}

pub fn bo_nhip(mau: &[MauThanhVien]) -> Vec<Arc<NhipGoi>> {
    mau.iter().map(|m| m.ket_noi.nhip.clone()).collect()
}

/// Tổng token (vào, ra, số yêu cầu) của nhiều bộ đếm.
pub fn tong_token(dem: &[Arc<DemToken>]) -> (u64, u64, u64) {
    dem.iter().map(|d| d.doc()).fold((0, 0, 0), |a, b| (a.0 + b.0, a.1 + b.1, a.2 + b.2))
}

#[cfg(test)]
mod tests {

    /// Mẫu tên có {ngay}: hôm nay chưa có file → lấy file cùng mẫu của ngày khác, sửa gần nhất; bỏ file khác mẫu.
    #[test]
    fn ban_ngay_khac_lay_file_moi_nhat_cung_mau() {
        let d = std::env::temp_dir().join(format!("dema4_ngay_khac_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let hom_nay = d.join(format!("HS_{}_boc.xlsx", chrono::Local::now().format("%Y%m%d")));
        assert_eq!(super::ban_ngay_khac(&hom_nay), None, "chưa có file nào");
        std::fs::write(d.join("HS_20261201_boc.xlsx"), b"1").unwrap();
        std::thread::sleep(std::time::Duration::from_millis(30));
        std::fs::write(d.join("HS_20261210_boc.xlsx"), b"2").unwrap();
        std::fs::write(d.join("HS_abc_boc.xlsx"), b"3").unwrap();
        std::fs::write(d.join("Khac_20261211_boc.xlsx"), b"4").unwrap();
        assert_eq!(super::ban_ngay_khac(&hom_nay), Some(d.join("HS_20261210_boc.xlsx")));
        let _ = std::fs::remove_dir_all(&d);
    }
    use super::*;

    fn luc() -> DateTime<Local> {
        use chrono::TimeZone;
        Local.with_ymd_and_hms(2026, 12, 11, 15, 30, 7).unwrap()
    }

    #[test]
    fn ten_tep_thay_ky_tu_cam_bang_gach_duoi() {
        assert_eq!(ten_tep_an_toan(" Hộ tịch: A/B* "), "Hộ tịch_ A_B_");
        assert_eq!(ten_tep_an_toan("a."), "a");
    }

    #[test]
    fn excel_mot_nguon_theo_mau() {
        assert_eq!(ten_excel_mot_nguon("{nguon}_boc_tach", "Van_ban", "P", "20261211"), "Van_ban_boc_tach");
        assert_eq!(ten_excel_mot_nguon("{profile}-{nguon}-{ngay}.xlsx", "A", "Hộ tịch", "20261211"), "Hộ tịch-A-20261211");
        assert_eq!(ten_excel_mot_nguon("  ", "A", "P", "x"), "A_boc_tach");
        let p = duong_dan_mot_nguon(Path::new("/tmp/SoHoa/Van_ban"), "Van_ban", "", "{nguon}_boc_tach", "P", &luc());
        assert_eq!(p, Path::new("/tmp/SoHoa/Van_ban_boc_tach.xlsx"), "trống = cạnh thư mục nguồn, như trước");
        let p = duong_dan_mot_nguon(Path::new("/tmp/SoHoa/Van_ban"), "Van_ban", "/tmp/Ra", "{nguon}_boc_tach", "P", &luc());
        assert_eq!(p, Path::new("/tmp/Ra/Van_ban_boc_tach.xlsx"));
    }

    #[test]
    fn excel_nhieu_nguon_chot_theo_luc_bat_dau() {
        assert_eq!(duong_dan_nhieu_nguon(Path::new("/tmp/Ra"), "Hộ tịch/2026", "", &luc()), Path::new("/tmp/Ra/Hộ tịch_2026_20261211_1530.xlsx"));
    }

    #[test]
    fn ban_ghi_lan_chay_doc_ghi_giu_profile_khac() {
        let d = std::env::temp_dir().join(format!("dema4_lan_chay_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        assert!(doc_lan_chay(&d, "p1").is_none());
        let b = |x: &str| BanGhiLanChay { excel: x.into(), bat_dau: "11/12/2026 15:30:07".into() };
        ghi_lan_chay(&d, "p1", &b("/a/1.xlsx")).unwrap();
        ghi_lan_chay(&d, "p2", &b("/a/2.xlsx")).unwrap();
        ghi_lan_chay(&d, "p1", &b("/a/3.xlsx")).unwrap();
        assert_eq!(doc_lan_chay(&d, "p1"), Some(b("/a/3.xlsx")));
        assert_eq!(doc_lan_chay(&d, "p2"), Some(b("/a/2.xlsx")));
        let _ = std::fs::remove_dir_all(&d);
    }
}
