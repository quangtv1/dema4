//! Nhớ các văn bản đã tách của một thư mục nguồn (`van_ban_da_tach.txt` trong dữ liệu ẩn của thư mục đó).
//!
//! Dùng cho hai việc:
//! - Kiểu ghi cạnh file gốc đặt văn bản ngay trong cây nguồn: lần quét sau phải bỏ qua chúng, không coi là hồ sơ.
//! - Tách lại một hồ sơ ra ít văn bản hơn: xoá đúng văn bản cũ của hồ sơ đó (kể cả ở thư mục dùng chung), không đoán
//!   theo mẫu tên.
//!
//! Mỗi dòng: `<hồ sơ>\t<văn bản>`; đường dẫn nằm trong nguồn ghi tương đối (`/`), ngoài nguồn ghi tuyệt đối. Văn bản
//! trùng đúng file gốc (Ghi đè) không ghi: đó vẫn là hồ sơ.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use super::dau_ra::khoa;

const TEN_FILE: &str = "van_ban_da_tach.txt";

fn file_nho(nguon: &Path) -> PathBuf {
    crate::chung::du_lieu_an::thu_muc_an(nguon).join(TEN_FILE)
}

fn ghi_duong(nguon: &Path, p: &Path) -> String {
    match p.strip_prefix(nguon) {
        Ok(t) => t.to_string_lossy().replace('\\', "/"),
        Err(_) => p.to_string_lossy().into_owned(),
    }
}

fn doc_duong(nguon: &Path, s: &str) -> PathBuf {
    let p = Path::new(s);
    if p.is_absolute() {
        p.to_path_buf()
    } else {
        s.split('/').fold(nguon.to_path_buf(), |d, t| d.join(t))
    }
}

/// Bản ghi đã lưu: (hồ sơ, văn bản), đường dẫn tuyệt đối.
pub fn doc(nguon: &Path) -> Vec<(PathBuf, PathBuf)> {
    let Ok(s) = std::fs::read_to_string(file_nho(nguon)) else { return Vec::new() };
    s.lines().filter_map(|d| d.split_once('\t')).map(|(h, v)| (doc_duong(nguon, h), doc_duong(nguon, v))).collect()
}

/// Khoá (NFC, chữ thường) các văn bản đã tách mà hồ sơ gốc còn trên đĩa: bộ quét bỏ qua những file này. Hồ sơ gốc đã
/// bị xoá / chuyển đi thì văn bản hiện lại như PDF thường (không giấu file mồ côi).
pub fn can_bo_qua(nguon: &Path) -> HashSet<String> {
    doc(nguon).into_iter().filter(|(h, v)| khoa(h) != khoa(v) && h.is_file()).map(|(_, v)| khoa(&v)).collect()
}

/// Lọc danh sách PDF quét được: bỏ văn bản đã tách.
pub fn loc_pdf(nguon: &Path, pdf: Vec<PathBuf>) -> Vec<PathBuf> {
    let bo = can_bo_qua(nguon);
    if bo.is_empty() {
        return pdf;
    }
    pdf.into_iter().filter(|p| !bo.contains(&khoa(p))).collect()
}

/// Cập nhật sau một lần tách. `xong` = hồ sơ tách thành công lần này kèm văn bản của nó. Văn bản cũ của các hồ sơ đó
/// không còn sinh ra nữa thì xoá, nhưng chỉ khi nằm đúng thư mục hồ sơ đó vừa ghi lần này (tách ra Đích khác / đổi
/// Kiểu lưu thì bản ở chỗ cũ được giữ), và không phải file gốc của hồ sơ trong lô hay văn bản mới của hồ sơ khác. Hồ sơ
/// không tách lần này (lỗi, bị dừng) giữ nguyên bản ghi. Trả các file cũ không xoá được.
pub fn cap_nhat(nguon: &Path, goc_lo: &[PathBuf], xong: &[(PathBuf, Vec<PathBuf>)]) -> Result<Vec<PathBuf>, String> {
    let cu = doc(nguon);
    let da_tach: HashSet<String> = xong.iter().map(|(h, _)| khoa(h)).collect();
    let moi: HashSet<String> = xong.iter().flat_map(|(_, v)| v.iter().map(|p| khoa(p))).collect();
    let goc: HashSet<String> = goc_lo.iter().map(|p| khoa(p)).collect();
    // (hồ sơ, thư mục) nơi lần này đã ghi văn bản của hồ sơ đó
    let cho_ghi: HashSet<(String, String)> = xong.iter().flat_map(|(h, v)| v.iter().filter_map(move |p| Some((khoa(h), khoa(p.parent()?))))).collect();
    let mut khong_xoa = Vec::new();
    let mut giu: Vec<(PathBuf, PathBuf)> = Vec::new();
    for (h, v) in cu {
        let kv = khoa(&v);
        if !da_tach.contains(&khoa(&h)) {
            // Hồ sơ không tách lần này: giữ bản ghi nếu văn bản còn đó
            if v.is_file() {
                giu.push((h, v));
            }
            continue;
        }
        if moi.contains(&kv) || goc.contains(&kv) || !v.is_file() {
            continue;
        }
        if !v.parent().is_some_and(|d| cho_ghi.contains(&(khoa(&h), khoa(d)))) {
            // Bản ở chỗ khác (Đích cũ): giữ file, vẫn nhớ
            giu.push((h, v));
            continue;
        }
        if std::fs::remove_file(&v).is_err() {
            khong_xoa.push(v.clone());
            giu.push((h, v));
        }
    }
    let mut thay: HashSet<String> = HashSet::new();
    let mut s = String::new();
    for (h, v) in giu.iter().cloned().chain(xong.iter().flat_map(|(h, vs)| vs.iter().map(move |v| (h.clone(), v.clone())))) {
        if khoa(&h) == khoa(&v) || !thay.insert(khoa(&v)) {
            continue;
        }
        s += &format!("{}\t{}\n", ghi_duong(nguon, &h), ghi_duong(nguon, &v));
    }
    let f = file_nho(nguon);
    std::fs::create_dir_all(f.parent().unwrap()).and_then(|_| std::fs::write(&f, s)).map_err(|e| format!("không ghi được {}: {e}", f.display()))?;
    Ok(khong_xoa)
}
