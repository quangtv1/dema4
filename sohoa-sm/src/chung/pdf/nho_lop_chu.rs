//! Bộ nhớ trên đĩa kết quả đọc chữ trang scan (PDF 2 lớp): quét nền lúc mở app, hộp Xem lớn và lệnh Tách cùng ghi /
//! đọc, nên trang đã đọc không phải đọc lại khi tách.
//!
//! Mỗi file nguồn 1 tệp JSON trong `<dữ liệu app>/lop_chu/`, tên theo SHA-256 của (đường dẫn, mã gói). Tệp chỉ dùng
//! khi khớp dung lượng + giờ sửa của file nguồn (file bị thay → bỏ, đọc lại). Khoá trang = (số trang, góc xoay thêm):
//! xoay trang thì chữ đổi chiều, trang đó đọc lại; trang khác giữ nguyên.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

use super::lop_chu_ocr::DocTrang;

#[derive(Default, Serialize, Deserialize)]
struct TepNho {
    file: String,
    co: u64,
    sua: u64,
    ma: String,
    /// `"<số trang>:<góc>"` → kết quả (`None` = không phải trang scan / giữ nguyên lớp chữ của app).
    trang: HashMap<String, Option<DocTrang>>,
}

/// (file nguồn, mã gói) → (tệp nhớ, có thay đổi chưa ghi).
type Bang = HashMap<(PathBuf, String), (TepNho, bool)>;

static NHO: Mutex<Option<Bang>> = Mutex::new(None);
/// Thư mục nhớ thay thế (test).
static THU_MUC: Mutex<Option<PathBuf>> = Mutex::new(None);

fn thu_muc() -> PathBuf {
    THU_MUC.lock().ok().and_then(|t| t.clone()).unwrap_or_else(|| crate::chung::du_lieu_an::goc_du_lieu().join("lop_chu"))
}

/// Test: thư mục nhớ tạm dùng chung cho cả tiến trình test (không ghi vào dữ liệu app thật).
#[cfg(test)]
pub fn dung_thu_muc_thu() {
    *THU_MUC.lock().unwrap() = Some(std::env::temp_dir().join(format!("dema4_nho_lop_chu_thu_{}", std::process::id())));
}

fn dau_file(pdf: &Path) -> Option<(u64, u64)> {
    let m = std::fs::metadata(pdf).ok()?;
    let sua = m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs();
    Some((m.len(), sua))
}

fn tep(pdf: &Path, ma: &str) -> PathBuf {
    use sha2::Digest;
    let h = sha2::Sha256::digest(format!("{}\n{ma}", pdf.display()).as_bytes());
    thu_muc().join(format!("{}.json", &crate::chung::tai_mo_hinh::hex(&h)[..24]))
}

fn khoa_trang(so: usize, goc: u16) -> String {
    format!("{so}:{}", goc % 360)
}

/// Chạy `f` trên tệp nhớ của (`pdf`, `ma`) — nạp từ đĩa lần đầu; file nguồn đổi (cỡ / giờ sửa) → tệp rỗng mới.
fn voi<R>(pdf: &Path, ma: &str, f: impl FnOnce(&mut TepNho, &mut bool) -> R) -> Option<R> {
    let (co, sua) = dau_file(pdf)?;
    let mut g = NHO.lock().unwrap_or_else(|e| e.into_inner());
    let bang = g.get_or_insert_with(HashMap::new);
    let k = (pdf.to_path_buf(), ma.to_string());
    let hop_le = |t: &TepNho| t.co == co && t.sua == sua && t.ma == ma;
    if bang.get(&k).is_none_or(|(t, _)| !hop_le(t)) {
        let doc = std::fs::read(tep(pdf, ma)).ok().and_then(|b| serde_json::from_slice::<TepNho>(&b).ok()).filter(|t| hop_le(t));
        let t = doc.unwrap_or_else(|| TepNho { file: pdf.display().to_string(), co, sua, ma: ma.to_string(), trang: HashMap::new() });
        bang.insert(k.clone(), (t, false));
    }
    let (t, ban) = bang.get_mut(&k).expect("vừa nạp");
    Some(f(t, ban))
}

/// Kết quả đã nhớ của trang `so` (1-based) xoay `goc`: `Some(None)` = đã xét, không cần lớp chữ mới.
pub fn lay(pdf: &Path, so: usize, goc: u16, ma: &str) -> Option<Option<DocTrang>> {
    voi(pdf, ma, |t, _| t.trang.get(&khoa_trang(so, goc)).cloned()).flatten()
}

/// Nhớ kết quả trang (ghi đĩa khi gọi `luu`).
pub fn dat(pdf: &Path, so: usize, goc: u16, ma: &str, kq: Option<&DocTrang>) {
    voi(pdf, ma, |t, ban| {
        t.trang.insert(khoa_trang(so, goc), kq.cloned());
        *ban = true;
    });
}

/// Ghi tệp nhớ của (`pdf`, `ma`) ra đĩa nếu có thay đổi.
pub fn luu(pdf: &Path, ma: &str) {
    // Ghi lần lượt (quét nền, hộp Xem lớn, Tách cùng gọi): chung tệp `.part`, và bản chụp sau không bị bản trước ghi đè
    static GHI: Mutex<()> = Mutex::new(());
    let _khoa = GHI.lock().unwrap_or_else(|e| e.into_inner());
    let du_lieu = voi(pdf, ma, |t, ban| std::mem::take(ban).then(|| serde_json::to_vec(t).unwrap_or_default())).flatten();
    if let Some(b) = du_lieu {
        let _ = crate::chung::tai_mo_hinh::ghi_an_toan(&tep(pdf, ma), |f| std::io::Write::write_all(f, &b).map_err(|e| e.to_string()));
    }
}

/// Số trang trong `ds` (số 1-based, góc) đã có kết quả nhớ.
pub fn so_da_co(pdf: &Path, ma: &str, ds: &[(usize, u16)]) -> usize {
    voi(pdf, ma, |t, _| ds.iter().filter(|&&(so, goc)| t.trang.contains_key(&khoa_trang(so, goc))).count()).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chung::phan_tich::doc_chu::DongChu;

    #[test]
    fn nho_ghi_doc_lai_tu_dia_va_bo_khi_file_doi() {
        let goc = std::env::temp_dir().join(format!("dema4_nho_lop_chu_{}", std::process::id()));
        std::fs::create_dir_all(&goc).unwrap();
        dung_thu_muc_thu();
        let pdf = goc.join("a.pdf");
        std::fs::write(&pdf, b"1234").unwrap();
        let d = DocTrang { dong: vec![DongChu { hop: [1.0, 2.0, 3.0, 4.0], chu: "Cộng hòa".into() }], anh_px: (100.0, 200.0) };
        dat(&pdf, 1, 0, "g", Some(&d));
        dat(&pdf, 2, 90, "g", None);
        luu(&pdf, "g");
        // Bỏ bản trong RAM của file này: đọc lại từ đĩa
        NHO.lock().unwrap().as_mut().unwrap().retain(|k, _| k.0 != pdf);
        assert_eq!(lay(&pdf, 1, 0, "g").unwrap().unwrap().dong[0].chu, "Cộng hòa");
        assert_eq!(lay(&pdf, 2, 90, "g"), Some(None));
        assert_eq!(lay(&pdf, 2, 0, "g"), None, "góc khác → chưa có");
        assert_eq!(lay(&pdf, 1, 0, "khac"), None, "gói khác → chưa có");
        assert_eq!(so_da_co(&pdf, "g", &[(1, 0), (2, 90), (3, 0)]), 2);
        // File nguồn đổi cỡ → bỏ kết quả cũ
        std::fs::write(&pdf, b"123456").unwrap();
        assert_eq!(lay(&pdf, 1, 0, "g"), None);
        let _ = std::fs::remove_dir_all(&goc);
    }
}

