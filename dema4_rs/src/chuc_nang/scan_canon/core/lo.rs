//! Lô tạm bền vững: ảnh trang `p%06d.jpg` + `lo.json` (nhãn, mặt, lần nạp) trong
//! `<gốc dữ liệu>/scan_canon/<mã lô>/`. App tắt đột ngột thì lần sau mở lại được; lưu xong thì xoá.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use serde::{Deserialize, Serialize};

use super::ho_so::HoSoQuet;
use super::may_quet::{so_tu_ten_tep, MatTrang};
use crate::chung::ghi_file::ghi_an_toan;
use crate::chung::phan_tich::chi_so_trang::LoaiTrang;

pub const TEN_THU_MUC: &str = "scan_canon";
const TEN_FILE_LO: &str = "lo.json";
/// Chỗ trống tối thiểu để bắt đầu quét.
pub const CHO_TRONG_TOI_THIEU: u64 = 2 << 30;
/// Khoảng cách tối thiểu giữa hai lần ghi `lo.json` khi trang về dồn dập.
const GIAN_CACH_GHI: Duration = Duration::from_secs(1);

/// Nhãn người dùng gán cho trang nghi trắng.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Nhan {
    /// B: trang trắng, bỏ khi xuất.
    Trang,
    /// C: có nội dung, giữ.
    NoiDung,
}

/// Loại do máy dò trắng.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LoaiMay {
    Trang,
    Nghi,
    NoiDung,
}

impl From<LoaiTrang> for LoaiMay {
    fn from(l: LoaiTrang) -> Self {
        match l {
            LoaiTrang::Trang => LoaiMay::Trang,
            LoaiTrang::NghiTrang => LoaiMay::Nghi,
            LoaiTrang::NoiDung => LoaiMay::NoiDung,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrangLo {
    /// Tên file trong thư mục lô.
    pub tep: String,
    pub mat: MatTrang,
    pub loai_may: LoaiMay,
    pub nhan: Option<Nhan>,
    /// Lần nạp giấy (từ 1) đã sinh ra trang này.
    pub lan_nap: u32,
}

impl TrangLo {
    pub fn moi(tep: String, mat: MatTrang, loai_may: LoaiMay, lan_nap: u32) -> Self {
        Self { tep, mat, loai_may, nhan: None, lan_nap }
    }

    /// Máy cho là trắng hoặc nghi trắng nhưng người dùng chưa quyết.
    pub fn chua_xac_nhan(&self) -> bool {
        self.nhan.is_none() && self.loai_may != LoaiMay::NoiDung
    }
}

/// Nhãn cũ của các trang vừa đổi: `(tên file, nhãn trước đó)`.
pub type MucHoanTac = Vec<(String, Option<Nhan>)>;

#[derive(Serialize, Deserialize)]
struct LoJson {
    ma: String,
    #[serde(default)]
    ho_so: serde_json::Value,
    #[serde(default)]
    trang: Vec<TrangLo>,
}

pub struct Lo {
    pub ma: String,
    pub thu_muc: PathBuf,
    pub trang: Vec<TrangLo>,
    pub ho_so: HoSoQuet,
    ban: bool,
    lan_ghi: Option<Instant>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TomTatLo {
    pub ma: String,
    pub thu_muc: PathBuf,
    pub so_trang: usize,
    pub sua_luc: Option<SystemTime>,
}

/// Thư mục chứa mọi lô trong gốc dữ liệu `goc`.
pub fn thu_muc_cac_lo(goc: &Path) -> PathBuf {
    goc.join(TEN_THU_MUC)
}

fn ma_lo_moi() -> String {
    let mut ngau = [0u8; 3];
    // Không lấy được ngẫu nhiên thì mã chỉ còn dựa vào giờ: vẫn dùng được, cùng giây mới trùng
    let _ = getrandom::getrandom(&mut ngau);
    format!("{}-{:02x}{:02x}{:02x}", chrono::Local::now().format("%Y%m%d-%H%M%S"), ngau[0], ngau[1], ngau[2])
}

impl Lo {
    pub fn moi_trong(goc: &Path, ho_so: HoSoQuet) -> std::io::Result<Self> {
        let ma = ma_lo_moi();
        let thu_muc = thu_muc_cac_lo(goc).join(&ma);
        std::fs::create_dir_all(&thu_muc)?;
        let lo = Self { ma, thu_muc, trang: Vec::new(), ho_so, ban: false, lan_ghi: None };
        lo.ghi()?;
        Ok(lo)
    }

    pub fn duong_dan_trang(&self, t: &TrangLo) -> PathBuf {
        self.thu_muc.join(&t.tep)
    }

    /// Số thứ tự file kế tiếp (để "Quét tiếp" nối vào cùng lô).
    pub fn so_ke_tiep(&self) -> u32 {
        self.trang.iter().filter_map(|t| so_tu_ten_tep(&t.tep)).max().map_or(1, |m| m + 1)
    }

    /// Lần nạp kế tiếp.
    pub fn lan_nap_ke_tiep(&self) -> u32 {
        self.trang.iter().map(|t| t.lan_nap).max().map_or(1, |m| m + 1)
    }

    pub fn them_trang(&mut self, t: TrangLo) {
        self.trang.push(t);
        self.ban = true;
    }

    /// Đánh dấu đã đổi (nhãn, thứ tự) để `ghi_neu_can` ghi.
    pub fn danh_dau_da_doi(&mut self) {
        self.ban = true;
    }

    /// Ghi `lo.json` an toàn ngay.
    pub fn ghi(&self) -> std::io::Result<()> {
        let dto = LoJson { ma: self.ma.clone(), ho_so: serde_json::from_str(&self.ho_so.ghi_json()).unwrap_or_default(), trang: self.trang.clone() };
        let json = serde_json::to_string(&dto).map_err(std::io::Error::other)?;
        ghi_an_toan(&self.thu_muc.join(TEN_FILE_LO), json)
    }

    /// Ghi nếu có thay đổi và đã quá 1 giây từ lần ghi trước. `ep` = ghi ngay (khi kết thúc lượt quét).
    pub fn ghi_neu_can(&mut self, bay_gio: Instant, ep: bool) -> std::io::Result<()> {
        if !self.ban || (!ep && self.lan_ghi.is_some_and(|l| bay_gio.duration_since(l) < GIAN_CACH_GHI)) {
            return Ok(());
        }
        self.ghi()?;
        self.ban = false;
        self.lan_ghi = Some(bay_gio);
        Ok(())
    }

    /// Mở lại lô từ thư mục. `lo.json` hỏng hoặc mất thì dựng lại từ các file `p*.jpg` có trên đĩa;
    /// trang trong `lo.json` mà file đã mất thì bỏ, file có trên đĩa mà `lo.json` chưa kịp ghi thì thêm cuối.
    pub fn doc(thu_muc: &Path) -> Result<Self, String> {
        let ma_thu_muc = thu_muc.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let dto: Option<LoJson> = std::fs::read_to_string(thu_muc.join(TEN_FILE_LO)).ok().and_then(|s| serde_json::from_str(&s).ok());
        let tep_tren_dia = liet_ke_tep_trang(thu_muc).map_err(|e| format!("{}: {e}", thu_muc.display()))?;
        let (ma, ho_so, da_co) = match dto {
            Some(d) => (d.ma, HoSoQuet::doc_json(&d.ho_so.to_string()).unwrap_or_else(HoSoQuet::mac_dinh), d.trang),
            None => (ma_thu_muc, HoSoQuet::mac_dinh(), Vec::new()),
        };
        let mut trang: Vec<TrangLo> = da_co.into_iter().filter(|t| tep_tren_dia.contains(&t.tep)).collect();
        let lan_cuoi = trang.iter().map(|t| t.lan_nap).max().unwrap_or(1);
        for tep in tep_tren_dia {
            if !trang.iter().any(|t| t.tep == tep) {
                // Chưa dò trắng được: coi là có nội dung để không bao giờ tự bỏ trang
                trang.push(TrangLo::moi(tep, MatTrang::Truoc, LoaiMay::NoiDung, lan_cuoi));
            }
        }
        Ok(Self { ma, thu_muc: thu_muc.to_path_buf(), trang, ho_so, ban: false, lan_ghi: None })
    }

    /// Các lô chưa lưu trong gốc dữ liệu `goc`, mới nhất trước. Thư mục không có trang nào thì bỏ qua.
    pub fn tim_lo_chua_luu(goc: &Path) -> Vec<TomTatLo> {
        let Ok(rd) = std::fs::read_dir(thu_muc_cac_lo(goc)) else { return Vec::new() };
        let mut ds: Vec<TomTatLo> = rd
            .filter_map(Result::ok)
            .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
            .filter_map(|e| {
                let lo = Lo::doc(&e.path()).ok()?;
                (!lo.trang.is_empty()).then(|| TomTatLo {
                    ma: lo.ma,
                    so_trang: lo.trang.len(),
                    sua_luc: e.metadata().and_then(|m| m.modified()).ok(),
                    thu_muc: e.path(),
                })
            })
            .collect();
        ds.sort_by(|a, b| b.ma.cmp(&a.ma));
        ds
    }

    /// Xoá cả lô (ảnh + `lo.json`). Chỉ xoá thư mục nằm trực tiếp trong `scan_canon/`.
    pub fn xoa(thu_muc: &Path) -> std::io::Result<()> {
        let trong_thu_muc_lo = thu_muc.parent().and_then(Path::file_name).is_some_and(|n| n == TEN_THU_MUC);
        if !trong_thu_muc_lo {
            return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, "không phải thư mục lô quét"));
        }
        std::fs::remove_dir_all(thu_muc)
    }

    /// Các trang đưa vào PDF, theo thứ tự lô: bỏ đúng trang người dùng đã xác nhận là trắng.
    /// Trang nghi chưa gán nhãn vẫn nằm trong danh sách (chỉ B mới bị bỏ).
    pub fn chon_trang_xuat(&self) -> Vec<&TrangLo> {
        self.trang.iter().filter(|t| t.nhan != Some(Nhan::Trang)).collect()
    }

    /// Số trang máy nghi hoặc cho là trắng mà người dùng chưa gán nhãn.
    pub fn chua_xac_nhan(&self) -> usize {
        self.trang.iter().filter(|t| t.chua_xac_nhan()).count()
    }

    /// Số trang máy chắc là trắng mà người dùng chưa gán nhãn (nút "Xác nhận … là Trắng").
    pub fn chac_trang_chua_xac_nhan(&self) -> usize {
        self.trang.iter().filter(|t| t.chua_xac_nhan() && t.loai_may == LoaiMay::Trang).count()
    }

    /// Gán `nhan` cho mọi trang thoả `chon`. Trả về nhãn cũ của các trang đã đổi (để hoàn tác); rỗng = không đổi gì.
    pub fn gan_nhan(&mut self, nhan: Option<Nhan>, chon: impl Fn(&TrangLo) -> bool) -> MucHoanTac {
        let mut truoc = Vec::new();
        for t in self.trang.iter_mut().filter(|t| chon(t)) {
            if t.nhan != nhan {
                truoc.push((t.tep.clone(), t.nhan));
                t.nhan = nhan;
            }
        }
        if !truoc.is_empty() {
            self.ban = true;
        }
        truoc
    }

    /// Trả nhãn về như trước một lần `gan_nhan`.
    pub fn khoi_phuc_nhan(&mut self, truoc: &MucHoanTac) {
        for (tep, nhan) in truoc {
            if let Some(t) = self.trang.iter_mut().find(|t| &t.tep == tep) {
                t.nhan = *nhan;
            }
        }
        self.ban = true;
    }

    /// Có thay đổi chưa ghi vào `lo.json`.
    pub fn con_cho_ghi(&self) -> bool {
        self.ban
    }
}

/// Tên các file `p%06d.jpg` trong thư mục, theo số thứ tự tăng dần.
fn liet_ke_tep_trang(thu_muc: &Path) -> std::io::Result<Vec<String>> {
    let mut v: Vec<(u32, String)> = std::fs::read_dir(thu_muc)?
        .filter_map(Result::ok)
        .filter_map(|e| {
            let ten = e.file_name().to_string_lossy().into_owned();
            so_tu_ten_tep(&ten).map(|so| (so, ten))
        })
        .collect();
    v.sort();
    Ok(v.into_iter().map(|(_, t)| t).collect())
}

/// Số byte trống trên ổ chứa `p`; không hỏi được → `None` (không chặn quét).
pub fn cho_trong(p: &Path) -> Option<u64> {
    cho_trong_he_dieu_hanh(p)
}

#[cfg(unix)]
fn cho_trong_he_dieu_hanh(p: &Path) -> Option<u64> {
    let ra = std::process::Command::new("df").arg("-Pk").arg(p).output().ok()?;
    ra.status.success().then(|| phan_tich_df(&String::from_utf8_lossy(&ra.stdout)))?
}

/// Cột "Available" (KB) của dòng dữ liệu `df -Pk`: đứng ngay trước cột phần trăm `NN%`.
fn phan_tich_df(ra: &str) -> Option<u64> {
    let dong = ra.lines().nth(1)?;
    let cot: Vec<&str> = dong.split_whitespace().collect();
    let vt = cot.iter().position(|c| c.ends_with('%') && c.len() > 1 && c[..c.len() - 1].bytes().all(|b| b.is_ascii_digit()))?;
    cot.get(vt.checked_sub(1)?)?.parse::<u64>().ok()?.checked_mul(1024)
}

#[cfg(windows)]
#[allow(unsafe_code)]
fn cho_trong_he_dieu_hanh(p: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let w: Vec<u16> = p.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    let mut trong = 0u64;
    // SAFETY: `w` kết thúc bằng 0 và sống tới hết lời gọi; con trỏ ra đầu tiên trỏ tới `trong` hợp lệ, hai con trỏ còn lại được phép null
    let ok = unsafe { GetDiskFreeSpaceExW(w.as_ptr(), &mut trong, std::ptr::null_mut(), std::ptr::null_mut()) };
    (ok != 0).then_some(trong)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chuc_nang::scan_canon::core::may_quet::ten_tep_trang;

    fn goc_tam(ten: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("dema4_sc_lo_{ten}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn them(lo: &mut Lo, so: u32, loai: LoaiMay) {
        let tep = ten_tep_trang(so);
        std::fs::write(lo.thu_muc.join(&tep), b"jpeg").unwrap();
        lo.them_trang(TrangLo::moi(tep, if so % 2 == 1 { MatTrang::Truoc } else { MatTrang::Sau }, loai, 1));
    }

    #[test]
    fn gan_nhan_tra_ve_nhan_cu_va_khoi_phuc_duoc() {
        let g = goc_tam("nhan");
        let mut lo = Lo::moi_trong(&g, HoSoQuet::mac_dinh()).unwrap();
        for (so, loai) in [(1, LoaiMay::NoiDung), (2, LoaiMay::Trang), (3, LoaiMay::Nghi), (4, LoaiMay::Trang)] {
            them(&mut lo, so, loai);
        }
        assert_eq!((lo.chua_xac_nhan(), lo.chac_trang_chua_xac_nhan()), (3, 2));
        let truoc = lo.gan_nhan(Some(Nhan::Trang), |t| t.loai_may == LoaiMay::Trang);
        assert_eq!(truoc.len(), 2);
        assert_eq!((lo.chua_xac_nhan(), lo.chac_trang_chua_xac_nhan()), (1, 0));
        assert!(lo.gan_nhan(Some(Nhan::Trang), |t| t.loai_may == LoaiMay::Trang).is_empty(), "đã đúng nhãn thì không đổi");
        let thu_hai = lo.gan_nhan(Some(Nhan::NoiDung), |t| t.tep == "p000002.jpg");
        assert_eq!(thu_hai, [("p000002.jpg".to_string(), Some(Nhan::Trang))]);
        lo.khoi_phuc_nhan(&thu_hai);
        lo.khoi_phuc_nhan(&truoc);
        assert_eq!((lo.chua_xac_nhan(), lo.chac_trang_chua_xac_nhan()), (3, 2), "về như chưa duyệt");
        assert!(lo.con_cho_ghi());
        let _ = std::fs::remove_dir_all(&g);
    }

    #[test]
    fn ghi_roi_doc_khop_nhau() {
        let g = goc_tam("khop");
        let mut ho_so = HoSoQuet::mac_dinh();
        ho_so.ten = "Hồ sơ A".into();
        ho_so.dpi = 200;
        let mut lo = Lo::moi_trong(&g, ho_so.clone()).unwrap();
        them(&mut lo, 1, LoaiMay::NoiDung);
        them(&mut lo, 2, LoaiMay::Trang);
        lo.trang[1].nhan = Some(Nhan::Trang);
        lo.ghi().unwrap();
        let doc = Lo::doc(&lo.thu_muc).unwrap();
        assert_eq!((doc.ma.as_str(), doc.trang.as_slice(), &doc.ho_so), (lo.ma.as_str(), lo.trang.as_slice(), &ho_so));
        let _ = std::fs::remove_dir_all(&g);
    }

    #[test]
    fn lo_json_hong_dung_lai_tu_file_tren_dia() {
        let g = goc_tam("hong");
        let mut lo = Lo::moi_trong(&g, HoSoQuet::mac_dinh()).unwrap();
        for so in [3, 1, 2] {
            them(&mut lo, so, LoaiMay::Trang);
        }
        lo.ghi().unwrap();
        let json = std::fs::read_to_string(lo.thu_muc.join("lo.json")).unwrap();
        std::fs::write(lo.thu_muc.join("lo.json"), &json[..json.len() / 2]).unwrap();
        let doc = Lo::doc(&lo.thu_muc).unwrap();
        let ten: Vec<_> = doc.trang.iter().map(|t| t.tep.as_str()).collect();
        assert_eq!(ten, ["p000001.jpg", "p000002.jpg", "p000003.jpg"]);
        assert_eq!(doc.ma, lo.ma, "mã lấy theo tên thư mục");
        assert!(doc.trang.iter().all(|t| t.loai_may == LoaiMay::NoiDung && t.nhan.is_none()), "không tự bỏ trang nào");
        let _ = std::fs::remove_dir_all(&g);
    }

    #[test]
    fn doi_chieu_lo_json_voi_dia() {
        let g = goc_tam("doichieu");
        let mut lo = Lo::moi_trong(&g, HoSoQuet::mac_dinh()).unwrap();
        them(&mut lo, 1, LoaiMay::Nghi);
        them(&mut lo, 2, LoaiMay::Nghi);
        lo.ghi().unwrap();
        std::fs::remove_file(lo.thu_muc.join("p000001.jpg")).unwrap();
        std::fs::write(lo.thu_muc.join("p000003.jpg"), b"x").unwrap();
        std::fs::write(lo.thu_muc.join("p000004.jpg.tmp"), b"x").unwrap();
        let doc = Lo::doc(&lo.thu_muc).unwrap();
        let ten: Vec<_> = doc.trang.iter().map(|t| t.tep.as_str()).collect();
        assert_eq!(ten, ["p000002.jpg", "p000003.jpg"]);
        assert_eq!(doc.trang[0].loai_may, LoaiMay::Nghi, "trang cũ giữ loại máy");
        let _ = std::fs::remove_dir_all(&g);
    }

    #[test]
    fn chon_trang_xuat_chi_bo_trang_da_xac_nhan_b() {
        let g = goc_tam("xuat");
        let mut lo = Lo::moi_trong(&g, HoSoQuet::mac_dinh()).unwrap();
        for (so, loai) in [(1, LoaiMay::NoiDung), (2, LoaiMay::Trang), (3, LoaiMay::Nghi), (4, LoaiMay::Nghi), (5, LoaiMay::NoiDung)] {
            them(&mut lo, so, loai);
        }
        lo.trang[1].nhan = Some(Nhan::Trang); // B
        lo.trang[2].nhan = Some(Nhan::NoiDung); // C
        let ten: Vec<_> = lo.chon_trang_xuat().iter().map(|t| t.tep.clone()).collect();
        assert_eq!(ten, ["p000001.jpg", "p000003.jpg", "p000004.jpg", "p000005.jpg"]);
        let _ = std::fs::remove_dir_all(&g);
    }

    #[test]
    fn chua_xac_nhan_dem_trang_may_nghi_chua_gan_nhan() {
        let g = goc_tam("xacnhan");
        let mut lo = Lo::moi_trong(&g, HoSoQuet::mac_dinh()).unwrap();
        for (so, loai) in [(1, LoaiMay::NoiDung), (2, LoaiMay::Trang), (3, LoaiMay::Nghi), (4, LoaiMay::Nghi)] {
            them(&mut lo, so, loai);
        }
        assert_eq!(lo.chua_xac_nhan(), 3);
        lo.trang[1].nhan = Some(Nhan::Trang);
        lo.trang[2].nhan = Some(Nhan::NoiDung);
        assert_eq!(lo.chua_xac_nhan(), 1);
        let _ = std::fs::remove_dir_all(&g);
    }

    #[test]
    fn so_ke_tiep_va_lan_nap() {
        let g = goc_tam("soke");
        let mut lo = Lo::moi_trong(&g, HoSoQuet::mac_dinh()).unwrap();
        assert_eq!((lo.so_ke_tiep(), lo.lan_nap_ke_tiep()), (1, 1));
        them(&mut lo, 1, LoaiMay::NoiDung);
        them(&mut lo, 2, LoaiMay::NoiDung);
        assert_eq!((lo.so_ke_tiep(), lo.lan_nap_ke_tiep()), (3, 2));
        let _ = std::fs::remove_dir_all(&g);
    }

    #[test]
    fn tim_lo_chua_luu_bo_lo_rong_va_xoa_gon() {
        let g = goc_tam("tim");
        assert!(Lo::tim_lo_chua_luu(&g).is_empty(), "chưa có thư mục scan_canon");
        let rong = Lo::moi_trong(&g, HoSoQuet::mac_dinh()).unwrap();
        let mut co = Lo::moi_trong(&g, HoSoQuet::mac_dinh()).unwrap();
        // Hai lô tạo trong cùng giây vẫn khác mã nhờ phần ngẫu nhiên
        assert_ne!(rong.ma, co.ma);
        them(&mut co, 1, LoaiMay::NoiDung);
        them(&mut co, 2, LoaiMay::Trang);
        co.ghi().unwrap();
        let ds = Lo::tim_lo_chua_luu(&g);
        assert_eq!(ds.len(), 1);
        assert_eq!((ds[0].ma.as_str(), ds[0].so_trang), (co.ma.as_str(), 2));
        Lo::xoa(&co.thu_muc).unwrap();
        assert!(Lo::tim_lo_chua_luu(&g).is_empty());
        assert!(!co.thu_muc.exists());
        let _ = std::fs::remove_dir_all(&g);
    }

    #[test]
    fn xoa_tu_choi_thu_muc_ngoai_scan_canon() {
        let g = goc_tam("xoa");
        let la = g.join("tai_lieu_quan_trong");
        std::fs::create_dir_all(&la).unwrap();
        assert!(Lo::xoa(&la).is_err());
        assert!(la.exists());
        let _ = std::fs::remove_dir_all(&g);
    }

    #[test]
    fn ghi_gop_toi_da_mot_lan_moi_giay() {
        let g = goc_tam("gop");
        let mut lo = Lo::moi_trong(&g, HoSoQuet::mac_dinh()).unwrap();
        let t0 = Instant::now();
        them(&mut lo, 1, LoaiMay::NoiDung);
        lo.ghi_neu_can(t0, false).unwrap();
        assert_eq!(Lo::doc(&lo.thu_muc).unwrap().trang.len(), 1);
        // Trang thứ hai dồn tới trong 1 s: lo.json chưa ghi
        them(&mut lo, 2, LoaiMay::NoiDung);
        lo.ghi_neu_can(t0 + Duration::from_millis(500), false).unwrap();
        let json = std::fs::read_to_string(lo.thu_muc.join("lo.json")).unwrap();
        assert_eq!(serde_json::from_str::<LoJson>(&json).unwrap().trang.len(), 1);
        lo.ghi_neu_can(t0 + Duration::from_millis(1100), false).unwrap();
        let json = std::fs::read_to_string(lo.thu_muc.join("lo.json")).unwrap();
        assert_eq!(serde_json::from_str::<LoJson>(&json).unwrap().trang.len(), 2);
        // Ép ghi bỏ qua khoảng cách
        lo.trang[0].nhan = Some(Nhan::Trang);
        lo.danh_dau_da_doi();
        lo.ghi_neu_can(t0 + Duration::from_millis(1200), true).unwrap();
        assert_eq!(Lo::doc(&lo.thu_muc).unwrap().trang[0].nhan, Some(Nhan::Trang));
        let _ = std::fs::remove_dir_all(&g);
    }

    #[test]
    fn phan_tich_df_dung() {
        let ra = "Filesystem 1024-blocks Used Available Capacity Mounted on\n/dev/disk3s5 971350180 640000000 306000000 68% /System/Volumes/Data\n";
        assert_eq!(phan_tich_df(ra), Some(306_000_000 * 1024));
        // Tên thiết bị và điểm gắn có dấu cách
        let ra = "Filesystem 1024-blocks Used Available Capacity Mounted on\nmap auto home 10 5 5 50% /Volumes/Ổ đĩa ngoài\n";
        assert_eq!(phan_tich_df(ra), Some(5 * 1024));
        assert_eq!(phan_tich_df(""), None);
        assert_eq!(phan_tich_df("a\nb c d\n"), None);
    }

    #[cfg(unix)]
    #[test]
    fn cho_trong_thu_muc_tam_hoi_duoc() {
        assert!(cho_trong(&std::env::temp_dir()).is_some_and(|b| b > 0));
    }
}
