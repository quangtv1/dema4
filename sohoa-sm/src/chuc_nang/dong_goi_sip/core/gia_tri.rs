//! Chuẩn hoá + kiểm giá trị một dòng Excel theo bộ trường TT05.
//!
//! Như `kssm.be` (`ValidateFieldValue`, `TachMa`): mã nhận dạng "01" hoặc "01: Vĩnh viễn"; ngôn ngữ nhận nhiều mã;
//! ngày `DD/MM/YYYY`; số chỉ gồm chữ số; đúng / sai là 1 / 0; độ dài xét sau khi tách mã. Thêm so với bản web: gõ tên
//! ("Vĩnh viễn", "Có") cũng nhận ra mã, ngày một chữ số (1/2/2001) được đệm thành 01/02/2001, và kiểm ngày bắt đầu ≤
//! ngày kết thúc.

use super::chuan::{self, KieuDuLieu, Truong, YeuCau};
use super::so_khop::chuan_hoa;

/// Tách mã khỏi chuỗi "01: Vĩnh viễn" / "01 - Vĩnh viễn"; tên đúng trong bảng mã → mã; không nhận ra → `None`.
pub fn tach_ma(nhom: &str, v: &str) -> Option<&'static str> {
    let v = v.trim();
    let dau = v.split([':', '-', '–']).next().unwrap_or("").trim();
    let khop_ma = |m: &str| chuan::ma_cua(nhom).find(|(ma, _)| *ma == m || (m.len() == 1 && ma.len() == 2 && ma.ends_with(m) && ma.starts_with('0'))).map(|(ma, _)| ma);
    if let Some(m) = khop_ma(dau) {
        return Some(m);
    }
    let ch = chuan_hoa(v);
    chuan::ma_cua(nhom).find(|(_, ten)| chuan_hoa(ten) == ch).map(|(ma, _)| ma)
}

/// Ngày `d/m/yyyy` (cũng nhận `-` hoặc `.`) → `dd/mm/yyyy` nếu là ngày có thật.
pub fn chuan_ngay(v: &str) -> Option<String> {
    let p: Vec<&str> = v.trim().split(['/', '-', '.']).collect();
    if p.len() != 3 || p[2].len() != 4 || p[0].is_empty() || p[1].is_empty() || p[0].len() > 2 || p[1].len() > 2 {
        return None;
    }
    let (d, m, y) = (p[0].parse::<u32>().ok()?, p[1].parse::<u32>().ok()?, p[2].parse::<i32>().ok()?);
    chrono::NaiveDate::from_ymd_opt(y, m, d)?;
    Some(format!("{d:02}/{m:02}/{y:04}"))
}

fn ngay_so(v: &str) -> Option<chrono::NaiveDate> {
    chrono::NaiveDate::parse_from_str(v, "%d/%m/%Y").ok()
}

fn dung_sai(v: &str) -> Option<&'static str> {
    match chuan_hoa(v).as_str() {
        "1" | "co" | "true" | "x" => Some("1"),
        "0" | "khong" | "false" => Some("0"),
        _ => None,
    }
}

/// Giá trị đã chuẩn hoá (để ghi XML) + các lỗi. `gia_tri[i]` ứng `truong[i]`.
pub fn kiem_dong(truong: &[Truong], gia_tri: &[String]) -> (Vec<String>, Vec<String>) {
    let mut ra: Vec<String> = Vec::with_capacity(truong.len());
    let mut loi = Vec::new();
    for (i, t) in truong.iter().enumerate() {
        let v = gia_tri.get(i).map_or("", |s| s.trim());
        let (gt, l) = kiem_o(t, v);
        ra.push(gt);
        if let Some(l) = l {
            loi.push(format!("{}: {l}", t.ten));
        }
    }
    // Bắt buộc có điều kiện: xét sau khi mọi trường đã chuẩn hoá (điều kiện so theo mã đã tách)
    for (i, t) in truong.iter().enumerate() {
        if let YeuCau::CoDieuKien { truong: tr_dk, gia_tri: can } = t.yeu_cau {
            let j = truong.iter().position(|x| x.khoa == tr_dk);
            let gt_dk = j.map_or("", |j| ra[j].as_str());
            if ra[i].is_empty() && can.contains(&gt_dk) {
                let ten_dk = j.map_or(tr_dk, |j| truong[j].ten);
                loi.push(format!("{}: bắt buộc khi {ten_dk} = {gt_dk}", t.ten));
            }
        }
    }
    let lay = |k: &str| truong.iter().position(|t| t.khoa == k).map(|i| ra[i].as_str());
    if let (Some(a), Some(b)) = (lay("startDate").and_then(ngay_so), lay("endDate").and_then(ngay_so)) {
        if a > b {
            loi.push("Thời gian bắt đầu sau thời gian kết thúc".into());
        }
    }
    (ra, loi)
}

/// Một ô: (giá trị chuẩn hoá, lỗi). Ô trống không bắt buộc → ("", None); bắt buộc có điều kiện xét ở [`kiem_dong`].
fn kiem_o(t: &Truong, v: &str) -> (String, Option<String>) {
    if v.is_empty() {
        let l = (t.yeu_cau == YeuCau::BatBuoc).then(|| "bắt buộc nhưng đang trống".to_string());
        return (String::new(), l);
    }
    let gt: Result<String, String> = if let Some(nhom) = t.nhom_ma {
        if t.nhieu_gia_tri() {
            let mut ma = Vec::new();
            let mut sai = Vec::new();
            for p in v.split([',', ';']).map(str::trim).filter(|p| !p.is_empty()) {
                match tach_ma(nhom, p) {
                    Some(m) if !ma.contains(&m) => ma.push(m),
                    Some(_) => {}
                    None => sai.push(p.to_string()),
                }
            }
            if sai.is_empty() { Ok(ma.join(", ")) } else { Err(format!("mã không hợp lệ \"{}\"", sai.join(", "))) }
        } else {
            tach_ma(nhom, v).map(str::to_string).ok_or_else(|| format!("\"{v}\" không có trong bảng mã ({})", goi_y_ma(nhom)))
        }
    } else {
        match t.kieu {
            KieuDuLieu::Chu => Ok(v.to_string()),
            KieuDuLieu::So => {
                if v.chars().all(|c| c.is_ascii_digit()) {
                    Ok(v.to_string())
                } else {
                    Err(format!("\"{v}\" phải là số nguyên"))
                }
            }
            KieuDuLieu::Ngay => chuan_ngay(v).ok_or_else(|| format!("\"{v}\" không phải ngày DD/MM/YYYY")),
            KieuDuLieu::DungSai => dung_sai(v).map(str::to_string).ok_or_else(|| format!("\"{v}\" phải là 1 hoặc 0")),
        }
    };
    match gt {
        Ok(g) => {
            let n = g.chars().count();
            match t.do_dai {
                Some(max) if n > max => (g, Some(format!("dài {n} ký tự, tối đa {max}"))),
                _ => (g, None),
            }
        }
        Err(l) => (v.to_string(), Some(l)),
    }
}

fn goi_y_ma(nhom: &str) -> String {
    let ds: Vec<String> = chuan::ma_cua(nhom).take(6).map(|(m, t)| format!("{m}: {t}")).collect();
    let tong = chuan::ma_cua(nhom).count();
    if tong > ds.len() { format!("{}, …", ds.join(", ")) } else { ds.join(", ") }
}

/// Mã lưu trữ văn bản (`docCode`) = mã hồ sơ + `.` + số thứ tự 7 chữ số.
pub fn kiem_doc_code(doc_code: &str, file_code: &str) -> Option<String> {
    let Some((dau, stt)) = doc_code.rsplit_once('.') else {
        return Some(format!("Mã lưu trữ \"{doc_code}\" phải có dạng <mã hồ sơ>.<7 chữ số>"));
    };
    if stt.len() != 7 || !stt.chars().all(|c| c.is_ascii_digit()) {
        return Some(format!("Mã lưu trữ \"{doc_code}\": phần cuối phải là số thứ tự 7 chữ số"));
    }
    let nfc = |s: &str| crate::chung::duong_dan::nfc(s).to_lowercase();
    if nfc(dau) != nfc(file_code) {
        return Some(format!("Mã lưu trữ \"{doc_code}\" không bắt đầu bằng mã hồ sơ \"{file_code}\""));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::super::chuan::{TRUONG_HO_SO, TRUONG_VAN_BAN};
    use super::*;

    #[test]
    fn tach_ma_nhieu_dang() {
        assert_eq!(tach_ma("maintenance", "01: Vĩnh viễn"), Some("01"));
        assert_eq!(tach_ma("maintenance", "01 - Vĩnh viễn"), Some("01"));
        assert_eq!(tach_ma("maintenance", "1"), Some("01"), "Excel ăn số 0 đầu");
        assert_eq!(tach_ma("maintenance", "vinh vien"), Some("01"));
        assert_eq!(tach_ma("riskRecovery", "Có"), Some("1"));
        assert_eq!(tach_ma("typeName", "22"), Some("22"));
        assert_eq!(tach_ma("mode", "99"), None);
    }

    #[test]
    fn ngay_hop_le_va_dem_so() {
        assert_eq!(chuan_ngay("1/2/2001").as_deref(), Some("01/02/2001"));
        assert_eq!(chuan_ngay("31/12/2001").as_deref(), Some("31/12/2001"));
        assert_eq!(chuan_ngay("30/02/2001"), None);
        assert_eq!(chuan_ngay("2001-02-01"), None);
    }

    fn dong(truong: &[Truong], cap: &[(&str, &str)]) -> Vec<String> {
        truong.iter().map(|t| cap.iter().find(|(k, _)| *k == t.khoa).map_or(String::new(), |(_, v)| v.to_string())).collect()
    }

    #[test]
    fn ho_so_hop_le_va_dieu_kien() {
        let mut cap = vec![
            ("fileCode", "H49.64.33.2001.160"),
            ("title", "Hồ sơ A"),
            ("maintenance", "01: Vĩnh viễn"),
            ("mode", "01"),
            ("language", "01; 02"),
            ("startDate", "1/1/2001"),
            ("endDate", "31/12/2001"),
            ("totalDoc", "3"),
            ("numberOfPaper", "10"),
            ("numberOfPage", "12"),
            ("riskRecovery", "0"),
        ];
        let (ra, loi) = kiem_dong(TRUONG_HO_SO, &dong(TRUONG_HO_SO, &cap));
        assert!(loi.is_empty(), "{loi:?}");
        assert_eq!(ra[2], "01");
        assert_eq!(ra[4], "01, 02");
        assert_eq!(ra[5], "01/01/2001");
        cap.retain(|(k, _)| *k != "riskRecovery");
        cap.push(("riskRecovery", "1"));
        cap.push(("confidenceLevel", "02: Số hóa"));
        let (_, loi) = kiem_dong(TRUONG_HO_SO, &dong(TRUONG_HO_SO, &cap));
        assert_eq!(loi.len(), 2, "{loi:?}");
        assert!(loi.iter().any(|l| l.starts_with("Mã hồ sơ gốc giấy")));
        assert!(loi.iter().any(|l| l.starts_with("Tình trạng dự phòng")));
    }

    #[test]
    fn loi_kieu_va_do_dai() {
        let cap = [("docId", "X"), ("numberOfPage", "12a"), ("issuedDate", "32/01/2001"), ("codeNumber", "123456789012"), ("language", "01, ZZ")];
        let (_, loi) = kiem_dong(TRUONG_VAN_BAN, &dong(TRUONG_VAN_BAN, &cap));
        for can in ["Số lượng trang", "Ngày, tháng, năm", "Số của tài liệu", "Ngôn ngữ", "Mã lưu trữ", "Trích yếu"] {
            assert!(loi.iter().any(|l| l.starts_with(can)), "thiếu lỗi {can}: {loi:?}");
        }
    }

    #[test]
    fn ngay_bat_dau_sau_ket_thuc() {
        let cap = [("startDate", "02/01/2002"), ("endDate", "01/01/2002")];
        let (_, loi) = kiem_dong(TRUONG_HO_SO, &dong(TRUONG_HO_SO, &cap));
        assert!(loi.iter().any(|l| l.contains("sau thời gian kết thúc")));
    }

    #[test]
    fn doc_code_theo_ma_ho_so() {
        assert_eq!(kiem_doc_code("H49.2001.160.0000001", "H49.2001.160"), None);
        assert!(kiem_doc_code("H49.2001.160.001", "H49.2001.160").is_some());
        assert!(kiem_doc_code("H49.2001.161.0000001", "H49.2001.160").is_some());
        assert!(kiem_doc_code("abc", "H49").is_some());
    }
}
