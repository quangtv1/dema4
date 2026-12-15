//! Nhật ký lô ký: trạng thái từng file của lần ký gần nhất, ghi xuống thư mục dữ liệu của app ngay khi mỗi file xong.
//!
//! App tắt đột ngột, mất điện, treo giữa lô thì lần mở Ký số sau đọc lại nhật ký và hỏi có ký tiếp các file còn lại
//! không. Lô kết thúc mà vẫn còn file lỗi ký lại được thì nhật ký cũng được giữ, để ký vét cả sau khi tắt app.
//!
//! - File "hỏng" (mã hoá, bị khoá ký thêm, cấu trúc không đọc được) không đưa vào lần ký tiếp: ký lại cũng không được,
//!   người dùng cần kiểm tra file.
//! - Vị trí dấu riêng và sửa trang của từng file được lưu để lần ký tiếp ra đúng như ý ban đầu.
//! - Chỉ giữ một nhật ký (lần ký gần nhất); bắt đầu lần ký mới ở nguồn khác thì ghi đè.
//! - Ký tiếp không tính thêm lượt license, nên nhật ký mang mã xác thực (HMAC theo mã máy): sửa tay file JSON hoặc chép
//!   từ máy khác thì nhật ký bị bỏ qua.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::bo_tri_file::DauNeo;
use super::duong_ra::thu_muc_ra;
use super::YeuCauLo;
use crate::chuc_nang::ky_so::core::hang_so::output;
use crate::chuc_nang::ky_so::core::pdf::ghi_noi_ban::SuaTrang;

const TEN_FILE: &str = "ky_so_lo_gan_nhat.json";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum TrangThaiNk {
    Chua,
    Xong,
    /// `hong`: lỗi ở chính file PDF, không đưa vào lần ký tiếp.
    Loi { ly_do: String, hong: bool },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MucNk {
    pub duong_dan: PathBuf,
    pub tt: TrangThaiNk,
    #[serde(default)]
    pub neo: Option<DauNeo>,
    #[serde(default)]
    pub sua_trang: Option<SuaTrang>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NhatKyLo {
    /// Thư mục hoặc file PDF đã mở trên màn Ký số.
    pub nguon: PathBuf,
    /// Giờ bắt đầu lần ký (giờ máy, để hiện cho người dùng).
    pub luc: String,
    /// Lô cuối cùng đã chạy hết (không phải tắt ngang).
    pub ket_thuc: bool,
    /// Các thư mục file kết quả được ghi vào (để dọn file tạm còn sót khi tắt ngang).
    pub thu_muc_ra: Vec<PathBuf>,
    pub files: Vec<MucNk>,
    /// Tổng thời gian đã ký của cả lần ký (mọi lượt: lượt đầu, ký lại, ký tiếp sau khi tắt app), không tính lúc tạm
    /// dừng; tính bằng giây.
    #[serde(default)]
    pub tong_giay: u64,
    /// Giờ bắt đầu (giây Unix): chỉ dọn file tạm sinh ra sau mốc này.
    #[serde(default)]
    pub bat_dau: u64,
    /// HMAC-SHA256 (hex) của nội dung, khoá dẫn xuất từ mã máy.
    #[serde(default)]
    xac_thuc: String,
    /// Chỉ mục đường dẫn → vị trí trong `files` (lô hàng chục nghìn file không tra tuyến tính).
    #[serde(skip)]
    chi_so: ChiSo,
}

/// Chỉ mục phụ, không tham gia so sánh.
#[derive(Debug, Clone, Default)]
struct ChiSo(HashMap<PathBuf, usize>);

impl PartialEq for ChiSo {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

fn bay_gio_unix() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// HMAC-SHA256 (RFC 2104) với khoá dẫn xuất từ mã máy.
fn hmac_hex(du_lieu: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let khoa: [u8; 32] = Sha256::digest(format!("sohoa-sm/nhat-ky-lo/{}", crate::chung::license::ma_may())).into();
    let dem = |x: u8| -> Vec<u8> {
        let mut k = [x; 64];
        k.iter_mut().zip(khoa).for_each(|(a, b)| *a ^= b);
        k.to_vec()
    };
    let trong = Sha256::new().chain_update(dem(0x36)).chain_update(du_lieu).finalize();
    let ngoai = Sha256::new().chain_update(dem(0x5c)).chain_update(trong).finalize();
    ngoai.iter().map(|b| format!("{b:02x}")).collect()
}

fn duong_dan() -> Option<PathBuf> {
    let d = crate::chung::cau_hinh::thu_muc_nguoi_dung()?;
    // Test chạy song song trong cùng tiến trình (chung thư mục dữ liệu): mỗi luồng test một nhật ký riêng
    #[cfg(test)]
    let d = d.join(format!("nhat_ky_{:?}", std::thread::current().id()).replace(['(', ')'], ""));
    Some(d.join(TEN_FILE))
}

impl NhatKyLo {
    /// Nhật ký mới cho một lần ký ở nguồn `nguon`.
    pub fn moi(nguon: &Path, yc: &YeuCauLo) -> Self {
        let mut nk = Self {
            nguon: nguon.to_path_buf(),
            luc: chrono::Local::now().format("%H:%M %d/%m/%Y").to_string(),
            ket_thuc: false,
            thu_muc_ra: Vec::new(),
            files: Vec::new(),
            tong_giay: 0,
            bat_dau: bay_gio_unix(),
            xac_thuc: String::new(),
            chi_so: ChiSo::default(),
        };
        nk.them_lo(yc);
        nk
    }

    /// Ghi nhận một lô sắp chạy (lô đầu, ký lại file lỗi, ký tiếp): file chưa có thì thêm, file đã có thì cập nhật vị
    /// trí dấu / sửa trang và đưa về "chưa ký".
    pub fn them_lo(&mut self, yc: &YeuCauLo) {
        self.ket_thuc = false;
        self.lap_chi_so();
        for f in &yc.files {
            let muc = MucNk { duong_dan: f.clone(), tt: TrangThaiNk::Chua, neo: yc.neo.get(f).copied(), sua_trang: yc.sua_trang.get(f).cloned() };
            match self.chi_so.0.get(f) {
                Some(&k) => self.files[k] = muc,
                None => {
                    self.chi_so.0.insert(f.clone(), self.files.len());
                    self.files.push(muc);
                }
            }
            let ra = thu_muc_ra(f, &yc.ra);
            if !self.thu_muc_ra.contains(&ra) {
                self.thu_muc_ra.push(ra);
            }
        }
    }

    pub fn danh_dau(&mut self, f: &Path, tt: TrangThaiNk) {
        self.lap_chi_so();
        if let Some(&k) = self.chi_so.0.get(f) {
            self.files[k].tt = tt;
        }
    }

    /// Mục của một file (nếu có trong nhật ký).
    pub fn muc(&mut self, f: &Path) -> Option<&MucNk> {
        self.lap_chi_so();
        self.chi_so.0.get(f).map(|&k| &self.files[k])
    }

    fn lap_chi_so(&mut self) {
        if self.chi_so.0.len() != self.files.len() {
            self.chi_so.0 = self.files.iter().enumerate().map(|(k, m)| (m.duong_dan.clone(), k)).collect();
        }
    }

    pub fn so_da_ky(&self) -> usize {
        self.files.iter().filter(|m| m.tt == TrangThaiNk::Xong).count()
    }

    /// File còn ký được: chưa ký, hoặc lỗi không phải do file hỏng.
    pub fn con_lai(&self) -> impl Iterator<Item = &MucNk> {
        self.files.iter().filter(|m| matches!(&m.tt, TrangThaiNk::Chua | TrangThaiNk::Loi { hong: false, .. }))
    }

    /// File hỏng cần người dùng kiểm tra.
    pub fn file_hong(&self) -> impl Iterator<Item = &MucNk> {
        self.files.iter().filter(|m| matches!(&m.tt, TrangThaiNk::Loi { hong: true, .. }))
    }

    /// Đáng hỏi người dùng ký tiếp: còn file ký được, và lần ký đã ký được ít nhất một file hoặc bị tắt ngang.
    pub fn can_hoi(&self) -> bool {
        self.con_lai().next().is_some() && (self.so_da_ky() > 0 || !self.ket_thuc)
    }

    /// Đọc nhật ký đã lưu (không có / hỏng thì `None`).
    pub fn doc() -> Option<Self> {
        Self::doc_tu(&duong_dan()?)
    }

    fn doc_tu(p: &Path) -> Option<Self> {
        let mut nk: Self = serde_json::from_slice(&std::fs::read(p).ok()?).ok()?;
        let ma = std::mem::take(&mut nk.xac_thuc);
        (!ma.is_empty() && ma == hmac_hex(&serde_json::to_vec(&nk).ok()?)).then_some(nk)
    }

    /// Ghi nhật ký (qua file tạm rồi đổi tên). Lỗi ghi bỏ qua: nhật ký không được làm hỏng việc ký.
    pub fn ghi(&self) {
        if let Some(p) = duong_dan() {
            self.ghi_vao(&p);
        }
    }

    fn ghi_vao(&self, p: &Path) {
        let mut ban = self.clone();
        ban.xac_thuc = String::new();
        let Ok(than) = serde_json::to_vec(&ban) else { return };
        ban.xac_thuc = hmac_hex(&than);
        let Ok(json) = serde_json::to_vec(&ban) else { return };
        if let Some(d) = p.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        // Ghi file tạm, đẩy xuống đĩa rồi mới đổi tên: mất điện không để lại nhật ký rỗng
        let tam = p.with_extension("json.tmp");
        let ghi = || -> std::io::Result<()> {
            use std::io::Write;
            let mut f = std::fs::File::create(&tam)?;
            f.write_all(&json)?;
            f.sync_all()?;
            std::fs::rename(&tam, p)
        };
        if ghi().is_err() {
            let _ = std::fs::remove_file(&tam);
        }
    }

    /// Bỏ nhật ký đã lưu.
    pub fn xoa() {
        if let Some(p) = duong_dan() {
            let _ = std::fs::remove_file(p);
        }
    }

    /// Xoá các file tạm `*.pdf.tmp` còn sót trong thư mục kết quả (app tắt ngang lúc đang ghi): chỉ file sinh ra sau
    /// lúc bắt đầu lần ký, để không đụng file `.tmp` khác của người dùng. Trả số file đã xoá.
    pub fn don_tep_tam(&self) -> usize {
        let duoi = format!(".pdf{}", output::TEMP_EXTENSION);
        let moc = std::time::UNIX_EPOCH + std::time::Duration::from_secs(self.bat_dau);
        let mut n = 0;
        for d in &self.thu_muc_ra {
            let Ok(rd) = std::fs::read_dir(d) else { continue };
            for e in rd.flatten() {
                let ten = e.file_name().to_string_lossy().to_lowercase();
                let sau_moc = self.bat_dau > 0 && e.metadata().and_then(|m| m.modified()).is_ok_and(|t| t >= moc);
                if ten.ends_with(&duoi) && sau_moc && e.path().is_file() && std::fs::remove_file(e.path()).is_ok() {
                    n += 1;
                }
            }
        }
        n
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chuc_nang::ky_so::core::cau_hinh::CauHinhKySo;
    use crate::chuc_nang::ky_so::core::lo::duong_ra::TuyChonRa;

    fn tam(ten: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("nk_ky_so_{}_{ten}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn yc(files: &[PathBuf]) -> YeuCauLo {
        YeuCauLo::moi(files.to_vec(), CauHinhKySo::default(), TuyChonRa::default())
    }

    #[test]
    fn con_lai_bo_file_hong_va_file_da_ky() {
        let (a, b, c, d) = (PathBuf::from("/x/a.pdf"), PathBuf::from("/x/b.pdf"), PathBuf::from("/x/c.pdf"), PathBuf::from("/x/d.pdf"));
        let mut nk = NhatKyLo::moi(Path::new("/x"), &yc(&[a.clone(), b.clone(), c.clone(), d.clone()]));
        nk.danh_dau(&a, TrangThaiNk::Xong);
        nk.danh_dau(&b, TrangThaiNk::Loi { ly_do: "mất mạng".into(), hong: false });
        nk.danh_dau(&c, TrangThaiNk::Loi { ly_do: "mã hoá".into(), hong: true });
        let con: Vec<_> = nk.con_lai().map(|m| m.duong_dan.clone()).collect();
        assert_eq!(con, [b, d]);
        assert_eq!(nk.file_hong().count(), 1);
        assert_eq!(nk.so_da_ky(), 1);
        assert!(nk.can_hoi());
    }

    #[test]
    fn khong_hoi_khi_lo_xong_ma_chua_ky_duoc_file_nao() {
        let a = PathBuf::from("/x/a.pdf");
        let mut nk = NhatKyLo::moi(Path::new("/x"), &yc(&[a.clone()]));
        assert!(nk.can_hoi(), "tắt ngang khi chưa xong thì hỏi");
        nk.ket_thuc = true;
        assert!(!nk.can_hoi(), "lô chạy hết mà không ký được file nào (vd. máy chủ dấu thời gian lỗi) thì không hỏi");
        nk.danh_dau(&a, TrangThaiNk::Loi { ly_do: "hỏng".into(), hong: true });
        nk.ket_thuc = false;
        assert!(!nk.can_hoi(), "chỉ còn file hỏng thì không có gì để ký tiếp");
    }

    #[test]
    fn ghi_roi_doc_lai_giu_nguyen_vi_tri_dau() {
        use crate::chuc_nang::ky_so::core::lo::bo_tri_file::TrangNeo;
        use crate::chuc_nang::ky_so::core::pdf::hinh_hoc::Anchor;
        let d = tam("ghi_doc");
        let a = d.join("a.pdf");
        let mut y = yc(&[a.clone()]);
        y.neo.insert(a.clone(), DauNeo { goc: Anchor::Br, le_mm: (10.0, 12.5), co_mm: (60.0, 25.0), trang: TrangNeo::So(2) });
        y.sua_trang.insert(a.clone(), SuaTrang { xoay: [(1, 1)].into(), xoa: [3].into() });
        let nk = NhatKyLo::moi(&d, &y);
        let p = d.join(TEN_FILE);
        nk.ghi_vao(&p);
        assert_eq!(NhatKyLo::doc_tu(&p), Some(nk));
        // Sửa tay (vd. đổi file lỗi thành chưa ký, thêm file để được miễn lượt): mã xác thực không khớp thì bỏ
        let sua = std::fs::read_to_string(&p).unwrap().replace("\"ket_thuc\":false", "\"ket_thuc\":true");
        std::fs::write(&p, sua).unwrap();
        assert_eq!(NhatKyLo::doc_tu(&p), None, "nhật ký bị sửa tay");
        std::fs::write(&p, b"{hong").unwrap();
        assert_eq!(NhatKyLo::doc_tu(&p), None);
    }

    #[test]
    fn don_tep_tam_chi_xoa_file_pdf_tmp() {
        let d = tam("don");
        std::fs::write(d.join("a.pdf.tmp"), b"x").unwrap();
        std::fs::write(d.join("b.pdf"), b"x").unwrap();
        std::fs::write(d.join("c.tmp"), b"x").unwrap();
        let mut nk = NhatKyLo::moi(&d, &yc(&[]));
        nk.thu_muc_ra = vec![d.clone()];
        nk.bat_dau = bay_gio_unix() + 3600;
        assert_eq!(nk.don_tep_tam(), 0, "file tạm có từ trước lần ký không phải của app");
        nk.bat_dau = bay_gio_unix() - 60;
        assert_eq!(nk.don_tep_tam(), 1);
        assert!(!d.join("a.pdf.tmp").exists() && d.join("b.pdf").exists() && d.join("c.tmp").exists());
    }
}
