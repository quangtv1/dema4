//! Ước tính chỗ trống cần cho một lô ký, để cảnh báo trước khi chạy thay vì chỉ biết lúc ổ đã đầy (lô 100.000 file có
//! thể chạy hàng giờ mới chạm tới).
//!
//! - Mỗi file kết quả bằng file nguồn cộng phần chữ ký nối thêm ([`PHAN_THEM`]: vùng chữ ký chừa sẵn, chứng thư, dữ
//!   liệu kiểm tra dài hạn), cộng 10% dự phòng.
//! - Ghi đè file gốc: chỉ tốn phần nối thêm, cộng chỗ cho file tạm của file lớn nhất (ghi tạm rồi đổi tên).
//! - File được gom theo ổ đĩa của thư mục kết quả; mỗi ổ hỏi chỗ trống một lần. Không hỏi được (ổ mạng, Drive báo
//!   sai) thì bỏ qua ổ đó: đây chỉ là cảnh báo, lô vẫn tự tạm dừng khi ổ đầy thật.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use super::duong_ra::{thu_muc_ra, TuyChonRa};
use crate::chuc_nang::ky_so::core::cau_hinh::OutputMode;

/// Phần một chữ ký làm file to thêm (ước lượng rộng tay).
pub const PHAN_THEM: u64 = 256 * 1024;

/// Một ổ đĩa không đủ (hoặc gần không đủ) chỗ cho lô.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThieuCho {
    /// Một thư mục kết quả trên ổ đó (để hiện cho người dùng).
    pub thu_muc: PathBuf,
    pub can: u64,
    pub trong: u64,
    /// Số file (theo thứ tự ký) còn đủ chỗ.
    pub du_cho: usize,
    pub tong_file: usize,
}

impl ThieuCho {
    /// Thiếu thật (không chỉ sát nút).
    pub fn thieu(&self) -> bool {
        self.can > self.trong
    }
}

/// Thư mục gần nhất đang có của `p` (thư mục kết quả có thể chưa được tạo).
fn cha_dang_co(p: &Path) -> Option<PathBuf> {
    p.ancestors().find(|a| a.is_dir()).map(Path::to_path_buf)
}

/// Khoá nhận diện ổ đĩa chứa `p`.
#[cfg(unix)]
fn khoa_o(p: &Path) -> Option<String> {
    use std::os::unix::fs::MetadataExt;
    std::fs::metadata(p).ok().map(|m| m.dev().to_string())
}

#[cfg(windows)]
fn khoa_o(p: &Path) -> Option<String> {
    use std::path::Component;
    match p.components().next()? {
        Component::Prefix(pre) => Some(pre.as_os_str().to_string_lossy().to_uppercase()),
        _ => None,
    }
}

/// Các ổ không đủ hoặc sát nút (dư dưới 5%) chỗ cho lô `files` (đường dẫn, dung lượng, theo thứ tự ký). `cho_trong`
/// trả số byte trống của ổ chứa một thư mục.
pub fn kiem_cho_trong(files: &[(PathBuf, u64)], ra: &TuyChonRa, cho_trong: impl Fn(&Path) -> Option<u64>) -> Vec<ThieuCho> {
    let ghi_de = ra.che_do == OutputMode::Overwrite;
    // Thư mục kết quả → khoá ổ (nhiều file chung một thư mục, chỉ hỏi hệ thống một lần)
    let mut o_cua_thu_muc: HashMap<PathBuf, Option<(String, PathBuf)>> = HashMap::new();
    // Khoá ổ → (thư mục đại diện, các dung lượng theo thứ tự)
    let mut theo_o: Vec<(String, PathBuf, Vec<u64>)> = Vec::new();
    for (f, co) in files {
        let dir = thu_muc_ra(f, ra);
        let o = o_cua_thu_muc
            .entry(dir.clone())
            .or_insert_with(|| {
                let co_that = cha_dang_co(&dir)?;
                Some((khoa_o(&co_that)?, co_that))
            })
            .clone();
        let Some((khoa, dai_dien)) = o else { continue };
        match theo_o.iter_mut().find(|(k, ..)| *k == khoa) {
            Some((.., ds)) => ds.push(*co),
            None => theo_o.push((khoa, dai_dien, vec![*co])),
        }
    }
    let mut out = Vec::new();
    for (_, dai_dien, ds) in theo_o {
        let Some(trong) = cho_trong(&dai_dien) else { continue };
        let moi_file = |co: u64| if ghi_de { PHAN_THEM } else { co.saturating_add(PHAN_THEM) };
        let lon_nhat = if ghi_de { ds.iter().copied().max().unwrap_or(0) } else { 0 };
        let tong: u64 = ds.iter().map(|&c| moi_file(c)).fold(lon_nhat, u64::saturating_add);
        let can = tong.saturating_add(tong / 10);
        if can.saturating_add(can / 20) <= trong {
            continue;
        }
        // Số file đầu hàng còn đủ chỗ (cùng tỉ lệ dự phòng)
        let mut dung = lon_nhat;
        let du_cho = ds
            .iter()
            .take_while(|&&c| {
                dung = dung.saturating_add(moi_file(c));
                dung.saturating_add(dung / 10) <= trong
            })
            .count();
        out.push(ThieuCho { thu_muc: dai_dien, can, trong, du_cho, tong_file: ds.len() });
    }
    out
}

/// Dung lượng dễ đọc: "182 GB", "850 MB".
pub fn de_doc(b: u64) -> String {
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    let b = b as f64;
    if b >= GB {
        format!("{:.1} GB", b / GB).replace(".0 ", " ")
    } else {
        format!("{:.0} MB", (b / MB).ceil())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tam(ten: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("dema4_dung_luong_{ten}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    const MB: u64 = 1024 * 1024;

    #[test]
    fn du_cho_thi_khong_canh_bao_thieu_thi_bao_so_file_con_ky_duoc() {
        let d = tam("thieu");
        let files: Vec<(PathBuf, u64)> = (0..10).map(|i| (d.join(format!("{i}.pdf")), 100 * MB)).collect();
        let ra = TuyChonRa::default();
        // Cần ~ 10 × (100 MB + 256 KB) × 1,1 ≈ 1103 MB
        assert!(kiem_cho_trong(&files, &ra, |_| Some(5_000 * MB)).is_empty());
        let t = kiem_cho_trong(&files, &ra, |_| Some(500 * MB));
        assert_eq!(t.len(), 1, "một ổ");
        assert!(t[0].thieu());
        assert_eq!((t[0].du_cho, t[0].tong_file), (4, 10), "4 × 100,25 MB × 1,1 ≈ 441 MB vừa, 5 file thì quá 500 MB");
        // Dư dưới 5%: vẫn báo (sát nút) nhưng không là thiếu
        let sat = kiem_cho_trong(&files, &ra, |_| Some(1_120 * MB));
        assert_eq!(sat.len(), 1);
        assert!(!sat[0].thieu());
        // Không hỏi được chỗ trống: không cảnh báo
        assert!(kiem_cho_trong(&files, &ra, |_| None).is_empty());
    }

    #[test]
    fn ghi_de_file_goc_chi_can_phan_noi_them_va_file_tam_lon_nhat() {
        let d = tam("ghi_de");
        let files: Vec<(PathBuf, u64)> = (0..100).map(|i| (d.join(format!("{i}.pdf")), 100 * MB)).collect();
        let ra = TuyChonRa { che_do: OutputMode::Overwrite, ..TuyChonRa::default() };
        // 100 MB (file tạm) + 100 × 256 KB = 125 MB, × 1,1 ≈ 137,5 MB
        assert!(kiem_cho_trong(&files, &ra, |_| Some(200 * MB)).is_empty());
        assert_eq!(kiem_cho_trong(&files, &ra, |_| Some(130 * MB)).len(), 1);
    }

    #[test]
    fn de_doc_gb_va_mb() {
        assert_eq!(de_doc(182 * 1024 * MB), "182 GB");
        assert_eq!(de_doc(1536 * MB), "1.5 GB");
        assert_eq!(de_doc(850 * MB), "850 MB");
    }
}
