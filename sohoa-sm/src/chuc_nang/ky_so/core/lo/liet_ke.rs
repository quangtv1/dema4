//! Liệt kê file PDF cần ký: đệ quy theo thư mục, thứ tự tự nhiên, bỏ thư mục kết quả và file đã ký kiểu cũ.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::chuc_nang::ky_so::core::hang_so::{output, signing as k};
use crate::chuc_nang::ky_so::core::loi_ky::{ErrorCode, LoiKy, Result};
use crate::chuc_nang::ky_so::core::pdf::quet_chu_ky;

/// Một file trong danh sách cần ký.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileNguon {
    /// Tên hiển thị: đường dẫn tương đối so với thư mục đã chọn (`PhongA/b.pdf`), hoặc tên file khi chọn từng file.
    pub ten: String,
    pub duong_dan: PathBuf,
    pub kich_thuoc: u64,
    /// Số chữ ký đã có.
    pub so_chu_ky: usize,
    /// Số trang (0 khi không đọc được).
    pub so_trang: usize,
    /// Không đọc được như PDF.
    pub khong_doc_duoc: bool,
    /// Thư mục đã chọn mà file nằm trong (kể cả thư mục con); `None` khi chọn từng file.
    pub goc: Option<PathBuf>,
}

/// Khoá sắp xếp tự nhiên: dãy số đệm 12 chữ số, chữ thường.
fn khoa_tu_nhien(ten: &str) -> String {
    let mut out = String::with_capacity(ten.len() + 16);
    let mut so = String::new();
    for ch in ten.chars().chain(std::iter::once('\0')) {
        if ch.is_ascii_digit() {
            so.push(ch);
            continue;
        }
        if !so.is_empty() {
            out.push_str(&format!("{so:0>12}"));
            so.clear();
        }
        if ch != '\0' {
            out.extend(ch.to_lowercase());
        }
    }
    out
}

fn la_pdf(p: &Path) -> bool {
    p.extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf"))
}

/// Tên có hậu tố `_daky_yyyyMMdd_HHmmss` do bản ký số cũ tạo.
pub fn la_ten_da_ky_cu(stem: &str) -> bool {
    let Some(at) = stem.rfind(k::LEGACY_SIGNED_FILE_SUFFIX) else {
        return false;
    };
    let tail = &stem.as_bytes()[at + k::LEGACY_SIGNED_FILE_SUFFIX.len()..];
    tail.len() == 15 && tail[8] == b'_' && tail.iter().enumerate().all(|(i, b)| i == 8 || b.is_ascii_digit())
}

fn khoa_ten(p: &Path) -> String {
    khoa_tu_nhien(&p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default())
}

/// Thư mục kết quả của lần ký trước (`<tên>_DaKySo`), không liệt kê lại.
pub fn la_thu_muc_ket_qua(ten: &str) -> bool {
    ten.to_lowercase().ends_with(&output::SIGNED_FOLDER_SUFFIX.to_lowercase())
}

/// File PDF của thư mục trước (tự nhiên), rồi lần lượt từng thư mục con. Không theo lối tắt để tránh vòng lặp;
/// thư mục con không đọc được thì bỏ qua.
fn di_thu_muc(dir: &Path, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
    let (mut files, mut dirs) = (Vec::new(), Vec::new());
    for entry in std::fs::read_dir(dir)?.flatten() {
        let Ok(kind) = entry.file_type() else { continue };
        let path = entry.path();
        if kind.is_dir() {
            if !la_thu_muc_ket_qua(&entry.file_name().to_string_lossy()) {
                dirs.push(path);
            }
        } else if kind.is_file()
            && la_pdf(&path)
            && !path.file_stem().is_some_and(|s| la_ten_da_ky_cu(&s.to_string_lossy()))
        {
            files.push(path);
        }
    }
    files.sort_by_cached_key(|p| khoa_ten(p));
    dirs.sort_by_cached_key(|p| khoa_ten(p));
    out.append(&mut files);
    for sub in dirs {
        let _ = di_thu_muc(&sub, out);
    }
    Ok(())
}

/// Số chữ ký đã có, số trang, và "không đọc được như PDF" của một file. Phải đọc cả file nên chậm với file lớn / ổ
/// mạng: nơi cần hiện danh sách ngay thì gọi [`liet_ke_ten`] trước rồi đọc phần này ở nền.
pub fn doc_thong_tin(p: &Path) -> (usize, usize, bool) {
    match std::fs::read(p) {
        Ok(b) => match quet_chu_ky::scan_va_so_trang(&b) {
            Ok((s, n)) => (s.len(), n, false),
            Err(_) => (0, 0, true),
        },
        Err(_) => (0, 0, true),
    }
}

/// Liệt kê file PDF từ các nguồn (file, hoặc thư mục kể cả thư mục con); file trùng chỉ giữ một. Các file được đọc
/// song song để lấy số chữ ký và số trang.
pub fn liet_ke_pdf(nguon: &[PathBuf]) -> Result<Vec<FileNguon>> {
    use rayon::prelude::*;
    let mut ds = liet_ke_ten(nguon)?;
    ds.par_iter_mut().for_each(|f| (f.so_chu_ky, f.so_trang, f.khong_doc_duoc) = doc_thong_tin(&f.duong_dan));
    Ok(ds)
}

/// Như [`liet_ke_pdf`] nhưng chỉ duyệt thư mục, không mở file nào: số chữ ký và số trang để 0, chờ
/// [`doc_thong_tin`]. Nhanh kể cả với thư mục nhiều file lớn.
pub fn liet_ke_ten(nguon: &[PathBuf]) -> Result<Vec<FileNguon>> {
    let mut da_thay = HashSet::new();
    let mut out = Vec::new();
    for n in nguon {
        let mut goc = None;
        let duong: Vec<PathBuf> = if n.is_dir() {
            let dir = std::path::absolute(n).unwrap_or_else(|_| n.clone());
            let mut files = Vec::new();
            di_thu_muc(&dir, &mut files).map_err(|e| {
                LoiKy::new(ErrorCode::SignSourceNotFound, format!("Không đọc được thư mục {}: {e}", n.display()))
            })?;
            goc = Some(dir);
            files
        } else if n.is_file() {
            if la_pdf(n) { vec![n.clone()] } else { Vec::new() }
        } else {
            return Err(LoiKy::new(
                ErrorCode::SignSourceNotFound,
                format!("Không tìm thấy file hoặc thư mục cần ký: {}", n.display()),
            ));
        };
        for p in duong {
            let day_du = std::path::absolute(&p).unwrap_or(p);
            if !da_thay.insert(day_du.to_string_lossy().to_lowercase()) {
                continue;
            }
            let kich_thuoc = std::fs::metadata(&day_du).map(|m| m.len()).unwrap_or(0);
            let (so_chu_ky, so_trang, khong_doc_duoc) = (0, 0, false);
            let ten = goc
                .as_deref()
                .and_then(|r| day_du.strip_prefix(r).ok())
                .map(|rel| rel.display().to_string())
                .filter(|rel| !rel.is_empty())
                .unwrap_or_else(|| day_du.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default());
            out.push(FileNguon { ten, duong_dan: day_du, kich_thuoc, so_chu_ky, so_trang, khong_doc_duoc, goc: goc.clone() });
        }
    }
    Ok(out)
}
