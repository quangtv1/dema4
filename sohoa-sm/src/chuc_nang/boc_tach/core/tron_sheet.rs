//! Trộn bảng ghi lên Google Sheet với dữ liệu đang có trên tab (Gốc) trước mỗi lần ghi lại cả tab.
//!
//! Khoá mỗi dòng là cột "Đường dẫn" (đường dẫn đầy đủ của file). Dòng có kết quả mới thay tại chỗ, dòng không đổi giữ
//! nguyên, file chưa có thì thêm cuối; thứ tự theo Gốc. Cột ghép theo tên ở dòng tiêu đề nên cột người dùng tự thêm
//! (ghi chú người duyệt…) giữ nguyên giá trị, kể cả ở dòng vừa thay. Cột "Trạng thái": chỉ `ok` (không phân biệt hoa
//! thường, bỏ khoảng trắng) là xong; trống, Lỗi, Kém… đều là cần đọc lại.

use std::collections::{HashMap, HashSet};

pub const COT_DUONG_DAN: &str = "Đường dẫn";
pub const COT_TRANG_THAI: &str = "Trạng thái";
pub const TT_OK: &str = "OK";
pub const TT_LOI: &str = "Lỗi";

/// Bảng nộp cho một lần ghi: `dong[..so_thay]` là dòng vừa đọc / sửa trong phiên này (thay dòng cùng khoá trên Sheet),
/// phần còn lại là kết quả cũ trên máy (chỉ thêm khi Sheet chưa có dòng của file đó — không đè trạng thái người dùng
/// đã sửa trên Sheet).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BangGhi {
    pub tieu_de: Vec<String>,
    pub dong: Vec<Vec<String>>,
    pub so_thay: usize,
}

impl BangGhi {
    /// Mọi dòng đều thay (bảng không trộn: sao lưu trạm, test).
    pub fn moi(tieu_de: Vec<String>, dong: Vec<Vec<String>>) -> Self {
        let so_thay = dong.len();
        Self { tieu_de, dong, so_thay }
    }
}

/// Trạng thái này coi là đã đọc tốt.
pub fn la_ok(tt: &str) -> bool {
    tt.trim().eq_ignore_ascii_case("ok")
}

fn chuan(s: &str) -> String {
    s.trim().to_lowercase()
}

fn vi_tri_cot(tieu_de: &[String], ten: &str) -> Option<usize> {
    let t = chuan(ten);
    tieu_de.iter().position(|c| chuan(c) == t)
}

/// Gốc có dòng tiêu đề dùng được (dòng 1 không trống).
fn co_tieu_de(goc: &[Vec<String>]) -> bool {
    goc.first().is_some_and(|d| d.iter().any(|c| !c.trim().is_empty()))
}

/// Trạng thái theo khoá đọc từ bảng Gốc (cả dòng tiêu đề): `true` = OK. Tab không có cột Đường dẫn → rỗng.
pub fn trang_thai_theo_khoa(goc: &[Vec<String>]) -> HashMap<String, bool> {
    let Some(td) = goc.first().filter(|_| co_tieu_de(goc)) else { return HashMap::new() };
    let Some(k) = vi_tri_cot(td, COT_DUONG_DAN) else { return HashMap::new() };
    let t = vi_tri_cot(td, COT_TRANG_THAI);
    goc[1..]
        .iter()
        .filter_map(|d| {
            let khoa = d.get(k)?.trim();
            (!khoa.is_empty()).then(|| (khoa.to_string(), t.and_then(|t| d.get(t)).is_some_and(|s| la_ok(s))))
        })
        .collect()
}

/// Bảng ghi lại cả tab = Gốc trộn với `b` (đã gồm dòng tiêu đề). Gốc rỗng → tiêu đề + mọi dòng của `b`.
/// Không bao giờ ít dòng hơn Gốc.
pub fn tron(goc: &[Vec<String>], b: &BangGhi) -> Vec<Vec<String>> {
    let k_moi = vi_tri_cot(&b.tieu_de, COT_DUONG_DAN).unwrap_or(0);
    let khoa = |d: &Vec<String>, k: usize| d.get(k).map_or(String::new(), |s| s.trim().to_string());
    if !co_tieu_de(goc) {
        let mut bang = vec![b.tieu_de.clone()];
        bang.extend(b.dong.iter().cloned());
        return bang;
    }
    // Tiêu đề = tiêu đề Gốc + cột mới của app chưa có (thêm bên phải); map cột app → cột kết quả
    let mut td = goc[0].clone();
    let map: Vec<usize> = b
        .tieu_de
        .iter()
        .map(|c| {
            vi_tri_cot(&td, c).unwrap_or_else(|| {
                td.push(c.clone());
                td.len() - 1
            })
        })
        .collect();
    let rong = td.len();
    let k_goc = vi_tri_cot(&td, COT_DUONG_DAN).unwrap_or(0);
    let dung_dong = |moi: &Vec<String>, cu: Option<&Vec<String>>| {
        let mut d = cu.cloned().unwrap_or_default();
        d.resize(rong, String::new());
        for (j, v) in moi.iter().enumerate() {
            if let Some(&c) = map.get(j) {
                d[c] = v.clone();
            }
        }
        d
    };
    let thay: HashMap<String, &Vec<String>> = b.dong[..b.so_thay.min(b.dong.len())].iter().map(|d| (khoa(d, k_moi), d)).filter(|(k, _)| !k.is_empty()).collect();
    let mut da_co: HashSet<String> = HashSet::new();
    let mut bang = vec![td];
    for cu in &goc[1..] {
        let k = khoa(cu, k_goc);
        match thay.get(&k).filter(|_| !k.is_empty() && !da_co.contains(&k)) {
            Some(moi) => bang.push(dung_dong(moi, Some(cu))),
            None => {
                let mut d = cu.clone();
                d.resize(rong, String::new());
                bang.push(d);
            }
        }
        if !k.is_empty() {
            da_co.insert(k);
        }
    }
    // File chưa có trên Sheet: thêm cuối theo thứ tự của app
    for d in &b.dong {
        let k = khoa(d, k_moi);
        if !k.is_empty() && da_co.insert(k) {
            bang.push(dung_dong(d, None));
        }
    }
    bang
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(ds: &[&str]) -> Vec<String> {
        ds.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn tron_thay_tai_cho_giu_thu_tu_va_cot_nguoi_dung() {
        let goc = vec![
            v(&["Đường dẫn", "Trạng thái", "Số ký hiệu", "Ghi chú duyệt"]),
            v(&["/a/2.pdf", "OK", "2/QĐ", "đã duyệt"]),
            v(&["/a/1.pdf", "Đọc lại", "1/QĐ", "mờ"]),
            v(&["/a/3.pdf", "Lỗi"]),
        ];
        let td = v(&["Đường dẫn", "Trạng thái", "Số ký hiệu", "Trích yếu"]);
        // 1.pdf vừa đọc lại (thay); 2.pdf kết quả cũ trên máy (không đè); 4.pdf mới (thêm cuối)
        let b = BangGhi { tieu_de: td, dong: vec![v(&["/a/1.pdf", "OK", "1/QĐ-UB", "TY1"]), v(&["/a/2.pdf", "OK", "2/cũ", "TY2"]), v(&["/a/4.pdf", "OK", "4/QĐ", "TY4"])], so_thay: 1 };
        let o = tron(&goc, &b);
        assert_eq!(o[0], v(&["Đường dẫn", "Trạng thái", "Số ký hiệu", "Ghi chú duyệt", "Trích yếu"]), "cột mới thêm bên phải");
        assert_eq!(o[1], v(&["/a/2.pdf", "OK", "2/QĐ", "đã duyệt", ""]), "dòng không đọc lại giữ nguyên");
        assert_eq!(o[2], v(&["/a/1.pdf", "OK", "1/QĐ-UB", "mờ", "TY1"]), "thay tại chỗ, giữ ghi chú");
        assert_eq!(o[3], v(&["/a/3.pdf", "Lỗi", "", "", ""]));
        assert_eq!(o[4], v(&["/a/4.pdf", "OK", "4/QĐ", "", "TY4"]), "file mới thêm cuối");
        assert_eq!(o.len(), 5);
    }

    #[test]
    fn goc_trong_ghi_ca_bang_va_trang_thai_theo_khoa() {
        let b = BangGhi::moi(v(&["Đường dẫn", "Trạng thái"]), vec![v(&["x", "OK"])]);
        assert_eq!(tron(&[], &b), vec![v(&["Đường dẫn", "Trạng thái"]), v(&["x", "OK"])]);
        let goc = vec![v(&["Trạng thái", "Đường dẫn"]), v(&[" ok ", "/a"]), v(&["Kém", "/b"]), v(&["", "/c"]), v(&["OK", ""])];
        let tt = trang_thai_theo_khoa(&goc);
        assert_eq!((tt["/a"], tt["/b"], tt["/c"], tt.len()), (true, false, false, 3));
    }
}
