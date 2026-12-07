//! Ghép tiêu đề cột Excel ↔ trường chuẩn và tên sheet ↔ tên sheet chuẩn.
//!
//! Như `kssm.be` (`DongGoiService.NormalizeHeader` + `Score`): bỏ phần trong ngoặc, bỏ dấu, chữ thường, chỉ giữ chữ / số,
//! gộp khoảng trắng; điểm = 1 nếu trùng hẳn, còn lại lấy max(độ giống Levenshtein, hệ số Dice theo từ); ngưỡng 0,8,
//! ghép tham lam theo điểm cao nhất để một cột không bị hai trường giành.

use unicode_normalization::UnicodeNormalization;

use super::chuan::Truong;

pub const NGUONG: f64 = 0.8;

/// Dạng so khớp: bỏ `( … )`, `đ → d`, bỏ dấu, chữ thường, ký tự khác chữ / số thành khoảng trắng, gộp khoảng trắng.
pub fn chuan_hoa(s: &str) -> String {
    let mut bo_ngoac = String::with_capacity(s.len());
    let mut sau = 0usize;
    for c in s.chars() {
        match c {
            '(' => sau += 1,
            ')' if sau > 0 => sau -= 1,
            _ if sau == 0 => bo_ngoac.push(c),
            _ => {}
        }
    }
    let mut ra = String::with_capacity(bo_ngoac.len());
    let mut cach = true;
    for c in bo_ngoac.replace(['Đ', 'đ'], "d").nfd() {
        if ('\u{0300}'..='\u{036F}').contains(&c) {
            continue;
        }
        if c.is_alphanumeric() {
            ra.extend(c.to_lowercase());
            cach = false;
        } else if !cach {
            ra.push(' ');
            cach = true;
        }
    }
    ra.trim_end().to_string()
}

fn levenshtein(a: &[char], b: &[char]) -> usize {
    let mut truoc: Vec<usize> = (0..=b.len()).collect();
    let mut nay = vec![0; b.len() + 1];
    for (i, ca) in a.iter().enumerate() {
        nay[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let thay = truoc[j] + usize::from(ca != cb);
            nay[j + 1] = thay.min(truoc[j + 1] + 1).min(nay[j] + 1);
        }
        std::mem::swap(&mut truoc, &mut nay);
    }
    truoc[b.len()]
}

/// Điểm giống nhau của hai chuỗi đã chuẩn hoá, 0…1.
pub fn diem(a: &str, b: &str) -> f64 {
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    if a == b {
        return 1.0;
    }
    let ca: Vec<char> = a.chars().collect();
    let cb: Vec<char> = b.chars().collect();
    let dai = ca.len().max(cb.len()) as f64;
    let lev = 1.0 - levenshtein(&ca, &cb) as f64 / dai;
    let ta: Vec<&str> = a.split(' ').collect();
    let tb: Vec<&str> = b.split(' ').collect();
    let mut con = tb.clone();
    let mut chung = 0usize;
    for w in &ta {
        if let Some(i) = con.iter().position(|x| x == w) {
            con.swap_remove(i);
            chung += 1;
        }
    }
    let dice = 2.0 * chung as f64 / (ta.len() + tb.len()) as f64;
    lev.max(dice)
}

/// Điểm cao nhất của tiêu đề `tieu_de` (đã chuẩn hoá) với tên chuẩn hoặc một tên khác của trường.
fn diem_truong(tieu_de: &str, tr: &Truong) -> f64 {
    std::iter::once(tr.ten)
        .chain(tr.ten_khac.iter().copied())
        .chain(std::iter::once(tr.khoa))
        .map(|t| diem(tieu_de, &chuan_hoa(t)))
        .fold(0.0, f64::max)
}

/// Ghép từng trường với một cột: `ket[i] = Some(cot)` cho `truong[i]`. Tham lam theo điểm cao nhất, ngưỡng [`NGUONG`].
pub fn ghep_cot(tieu_de: &[String], truong: &[Truong]) -> Vec<Option<usize>> {
    let td: Vec<String> = tieu_de.iter().map(|s| chuan_hoa(s)).collect();
    let mut cap: Vec<(f64, usize, usize)> = Vec::new();
    for (i, tr) in truong.iter().enumerate() {
        for (c, h) in td.iter().enumerate() {
            let d = diem_truong(h, tr);
            if d >= NGUONG {
                cap.push((d, i, c));
            }
        }
    }
    // Điểm cao trước; bằng điểm thì trường trước, cột trái trước — kết quả ổn định
    cap.sort_by(|x, y| y.0.total_cmp(&x.0).then(x.1.cmp(&y.1)).then(x.2.cmp(&y.2)));
    let mut ket = vec![None; truong.len()];
    let mut da_dung = vec![false; td.len()];
    for (_, i, c) in cap {
        if ket[i].is_none() && !da_dung[c] {
            ket[i] = Some(c);
            da_dung[c] = true;
        }
    }
    ket
}

/// Chọn sheet giống `ten_chuan` nhất (đạt ngưỡng).
pub fn chon_sheet<'a>(cac_sheet: &'a [String], ten_chuan: &str) -> Option<&'a str> {
    let ch = chuan_hoa(ten_chuan);
    cac_sheet
        .iter()
        .map(|s| (diem(&chuan_hoa(s), &ch), s))
        .filter(|(d, _)| *d >= NGUONG)
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, s)| s.as_str())
}

#[cfg(test)]
mod tests {
    use super::super::chuan::{TRUONG_HO_SO, TRUONG_VAN_BAN};
    use super::*;

    #[test]
    fn chuan_hoa_bo_dau_ngoac_va_ky_tu_la() {
        assert_eq!(chuan_hoa("Thời hạn bảo quản (mã)"), "thoi han bao quan");
        assert_eq!(chuan_hoa("  ĐƯỜNG dẫn_tài-liệu  "), "duong dan tai lieu");
        // Chữ gõ tổ hợp (NFD) cũng như chữ dựng sẵn
        assert_eq!(chuan_hoa("Ma\u{0303} hô\u{0302}\u{0300} sơ"), "ma ho so");
    }

    #[test]
    fn diem_trung_va_gan_dung() {
        assert_eq!(diem("ma ho so", "ma ho so"), 1.0);
        assert!(diem("so luong trang", "so luong trangg") >= NGUONG);
        assert!(diem("ngon ngu", "ma ho so") < NGUONG);
    }

    #[test]
    fn ghep_cot_dung_khi_co_ngoac_va_ten_khac() {
        let td: Vec<String> =
            ["STT", "Mã hồ sơ", "Tiêu đề hồ sơ", "Thời hạn bảo quản (mã)", "Ngôn ngữ", "Số lượng trang", "Số lượng tờ"]
                .map(String::from)
                .to_vec();
        let k = ghep_cot(&td, TRUONG_HO_SO);
        let cot = |khoa: &str| k[TRUONG_HO_SO.iter().position(|t| t.khoa == khoa).unwrap()];
        assert_eq!(cot("fileCode"), Some(1));
        assert_eq!(cot("title"), Some(2));
        assert_eq!(cot("maintenance"), Some(3));
        assert_eq!(cot("numberOfPage"), Some(5));
        assert_eq!(cot("numberOfPaper"), Some(6), "tờ ≠ trang, không bị giành cột");
        assert_eq!(cot("keyword"), None);
    }

    #[test]
    fn ghep_cot_van_ban_theo_ten_ngan() {
        let td: Vec<String> = ["Mã định danh", "Số văn bản", "Ký hiệu văn bản", "Trích yếu"].map(String::from).to_vec();
        let k = ghep_cot(&td, TRUONG_VAN_BAN);
        let cot = |khoa: &str| k[TRUONG_VAN_BAN.iter().position(|t| t.khoa == khoa).unwrap()];
        assert_eq!(cot("docId"), Some(0));
        assert_eq!(cot("codeNumber"), Some(1));
        assert_eq!(cot("codeNotation"), Some(2));
        assert_eq!(cot("subject"), Some(3));
    }

    #[test]
    fn chon_sheet_khong_dau() {
        let ds: Vec<String> = ["Ho so", "Van ban", "Danh mục mã"].map(String::from).to_vec();
        assert_eq!(chon_sheet(&ds, "Hồ sơ"), Some("Ho so"));
        assert_eq!(chon_sheet(&ds, "Văn bản"), Some("Van ban"));
        assert_eq!(chon_sheet(&ds, "Tài liệu rời lẻ"), None);
    }
}
