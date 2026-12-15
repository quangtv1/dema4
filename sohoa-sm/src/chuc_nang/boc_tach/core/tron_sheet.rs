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
/// Dòng đọc được nhưng độ tin cậy dưới mốc OK: cần người kiểm (cũng là dòng sẽ đọc lại như mọi dòng chưa OK).
pub const TT_CAN_KIEM: &str = "Cần kiểm";
/// Cột điểm ô thấp nhất của dòng (số) và cột tên các ô dưới mốc trắng — đứng ngay sau cột Trạng thái.
pub const COT_DO_TIN_CAY: &str = "Độ tin cậy";
pub const COT_O_CAN_KIEM: &str = "Ô cần kiểm";

/// Bảng nộp cho một lần ghi: `dong[..so_thay]` là dòng vừa đọc / sửa trong phiên này (thay dòng cùng khoá trên Sheet),
/// phần còn lại là kết quả cũ trên máy (chỉ thêm khi Sheet chưa có dòng của file đó — không đè trạng thái người dùng
/// đã sửa trên Sheet).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BangGhi {
    pub tieu_de: Vec<String>,
    pub dong: Vec<Vec<String>>,
    pub so_thay: usize,
    /// Điểm tin cậy các ô theo khoá dòng (Đường dẫn): tô nền + ghi chú sau khi trộn. Trống = không tô.
    pub to_o: HashMap<String, Vec<ToO>>,
    /// Đẩy lên: xoá sạch tab rồi ghi đúng bảng này (không trộn với dòng đang có trên Sheet), tô lại màu từ đầu.
    pub thay_het: bool,
}

/// Điểm của 1 ô sẽ tô: cột theo tên, kèm giá trị lúc chấm (ô trên Sheet đã bị sửa khác đi thì không tô).
#[derive(Debug, Clone, PartialEq)]
pub struct ToO {
    pub cot: String,
    pub gia_tri: String,
    pub diem: super::diem_tin_cay::DiemO,
}

/// 1 ô cần tô trong bảng đã trộn (chỉ số tính cả dòng tiêu đề).
#[derive(Debug, Clone, PartialEq)]
pub struct OTo {
    pub dong: usize,
    pub cot: usize,
    pub diem: super::diem_tin_cay::DiemO,
}

impl BangGhi {
    /// Mọi dòng đều thay (bảng không trộn: sao lưu trạm, test).
    pub fn moi(tieu_de: Vec<String>, dong: Vec<Vec<String>>) -> Self {
        let so_thay = dong.len();
        Self { tieu_de, dong, so_thay, to_o: HashMap::new(), thay_het: false }
    }

    /// Bảng có cột điểm tin cậy (ghi kèm tab Thang màu, tô ô).
    pub fn co_diem(&self) -> bool {
        vi_tri_cot(&self.tieu_de, COT_DO_TIN_CAY).is_some()
    }
}

/// Các ô của `bang` (đã trộn, dòng đầu là tiêu đề) có điểm trong `b.to_o` và còn đúng giá trị lúc chấm.
pub fn o_can_to(bang: &[Vec<String>], b: &BangGhi) -> Vec<OTo> {
    let Some(td) = bang.first() else { return Vec::new() };
    if b.to_o.is_empty() {
        return Vec::new();
    }
    let k = vi_tri_cot(td, COT_DUONG_DAN).unwrap_or(0);
    let mut ra = Vec::new();
    for (r, d) in bang.iter().enumerate().skip(1) {
        let Some(ds) = d.get(k).and_then(|kh| b.to_o.get(kh.trim())) else { continue };
        for o in ds {
            if let Some(c) = vi_tri_cot(td, &o.cot) {
                if d.get(c).map_or("", |s| s.trim()) == o.gia_tri.trim() {
                    ra.push(OTo { dong: r, cot: c, diem: o.diem.clone() });
                }
            }
        }
    }
    ra
}

/// Cột mới của app chưa có trên tab mà phải đứng ngay sau một cột khác (2 cột điểm tin cậy sau Trạng thái).
fn cot_dung_sau(ten: &str) -> Option<&'static str> {
    match ten {
        COT_DO_TIN_CAY => Some(COT_TRANG_THAI),
        COT_O_CAN_KIEM => Some(COT_DO_TIN_CAY),
        _ => None,
    }
}

/// Trạng thái này coi là đã đọc tốt.
pub fn la_ok(tt: &str) -> bool {
    tt.trim().eq_ignore_ascii_case("ok")
}

fn chuan(s: &str) -> String {
    s.trim().to_lowercase()
}

pub(crate) fn vi_tri_cot(tieu_de: &[String], ten: &str) -> Option<usize> {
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
    // Cột "Ô cần kiểm" của bản cũ: bỏ (ô cần kiểm đã tô nền theo điểm)
    let bo_cot = vi_tri_cot(&goc[0], COT_O_CAN_KIEM).filter(|_| vi_tri_cot(&b.tieu_de, COT_O_CAN_KIEM).is_none());
    let goc_bo: Vec<Vec<String>>;
    let goc = match bo_cot {
        Some(c) => {
            goc_bo = goc.iter().map(|d| d.iter().enumerate().filter(|(j, _)| *j != c).map(|(_, o)| o.clone()).collect()).collect();
            &goc_bo[..]
        }
        None => goc,
    };
    // Tiêu đề = tiêu đề Gốc + cột mới của app chưa có (thêm bên phải; 2 cột điểm tin cậy chen ngay sau Trạng thái,
    // dòng cũ chen ô trống ở cùng chỗ); map cột app → cột kết quả
    let mut td = goc[0].clone();
    let mut chen: Vec<usize> = Vec::new();
    for c in &b.tieu_de {
        if vi_tri_cot(&td, c).is_some() {
            continue;
        }
        match cot_dung_sau(c).and_then(|t| vi_tri_cot(&td, t)) {
            Some(p) => {
                td.insert(p + 1, c.clone());
                chen.push(p + 1);
            }
            None => td.push(c.clone()),
        }
    }
    let goc: Vec<Vec<String>> = goc
        .iter()
        .map(|d| {
            let mut d = d.clone();
            for &p in &chen {
                if p <= d.len() {
                    d.insert(p, String::new());
                }
            }
            d
        })
        .collect();
    let map: Vec<usize> = b.tieu_de.iter().map(|c| vi_tri_cot(&td, c).unwrap_or(0)).collect();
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
        let b = BangGhi { tieu_de: td, dong: vec![v(&["/a/1.pdf", "OK", "1/QĐ-UB", "TY1"]), v(&["/a/2.pdf", "OK", "2/cũ", "TY2"]), v(&["/a/4.pdf", "OK", "4/QĐ", "TY4"])], so_thay: 1, ..Default::default() };
        let o = tron(&goc, &b);
        assert_eq!(o[0], v(&["Đường dẫn", "Trạng thái", "Số ký hiệu", "Ghi chú duyệt", "Trích yếu"]), "cột mới thêm bên phải");
        assert_eq!(o[1], v(&["/a/2.pdf", "OK", "2/QĐ", "đã duyệt", ""]), "dòng không đọc lại giữ nguyên");
        assert_eq!(o[2], v(&["/a/1.pdf", "OK", "1/QĐ-UB", "mờ", "TY1"]), "thay tại chỗ, giữ ghi chú");
        assert_eq!(o[3], v(&["/a/3.pdf", "Lỗi", "", "", ""]));
        assert_eq!(o[4], v(&["/a/4.pdf", "OK", "4/QĐ", "", "TY4"]), "file mới thêm cuối");
        assert_eq!(o.len(), 5);
    }

    #[test]
    fn cot_diem_tin_cay_chen_sau_trang_thai_khi_tab_cu_chua_co() {
        // Tab cũ: chưa có 2 cột điểm, có cột người dùng ngay sau Trạng thái
        let goc = vec![
            v(&["Đường dẫn", "Trạng thái", "Ghi chú duyệt", "Số"]),
            v(&["/a/1.pdf", "OK", "đã duyệt", "1"]),
            v(&["/a/2.pdf", "Lỗi", "mờ", ""]),
            v(&["/a/3.pdf"]),
        ];
        let td = v(&["Đường dẫn", "Trạng thái", COT_DO_TIN_CAY, COT_O_CAN_KIEM, "Số"]);
        let b = BangGhi { tieu_de: td.clone(), dong: vec![v(&["/a/2.pdf", "Cần kiểm", "41", "Số", "2"]), v(&["/a/1.pdf", "OK", "99", "", "1-cũ"])], so_thay: 1, ..Default::default() };
        let o = tron(&goc, &b);
        assert_eq!(o[0], v(&["Đường dẫn", "Trạng thái", COT_DO_TIN_CAY, COT_O_CAN_KIEM, "Ghi chú duyệt", "Số"]));
        assert_eq!(o[1], v(&["/a/1.pdf", "OK", "", "", "đã duyệt", "1"]), "dòng không đọc lại giữ nguyên (kể cả OK người dùng đặt), ô mới trống");
        assert_eq!(o[2], v(&["/a/2.pdf", "Cần kiểm", "41", "Số", "mờ", "2"]), "cột người dùng đi theo dòng");
        assert_eq!(o[3], v(&["/a/3.pdf", "", "", "", "", ""]));
        assert_eq!(trang_thai_theo_khoa(&o)["/a/2.pdf"], false, "Cần kiểm = chưa OK → đọc lại");
        // Lần sau: tab đã có 2 cột → không chen nữa, đổi tại chỗ
        let b2 = BangGhi { tieu_de: td, dong: vec![v(&["/a/2.pdf", "OK", "97", "", "2"])], so_thay: 1, ..Default::default() };
        let o2 = tron(&o, &b2);
        assert_eq!(o2[0], o[0]);
        assert_eq!(o2[2], v(&["/a/2.pdf", "OK", "97", "", "mờ", "2"]));
        // Tab không có Trạng thái: cột mới thêm bên phải như mọi cột khác
        let o3 = tron(&[v(&["Đường dẫn", "X"]), v(&["/a/1.pdf", "x"])], &BangGhi::moi(v(&["Đường dẫn", COT_DO_TIN_CAY]), vec![v(&["/a/1.pdf", "50"])]));
        assert_eq!(o3, vec![v(&["Đường dẫn", "X", COT_DO_TIN_CAY]), v(&["/a/1.pdf", "x", "50"])]);
    }

    #[test]
    fn o_can_to_theo_khoa_va_bo_o_da_sua_tren_sheet() {
        use super::super::diem_tin_cay::DiemO;
        let d = |n: u8| DiemO { diem: n, ly_do: String::new() };
        let bang = vec![v(&["Đường dẫn", "Ghi chú", "Số", "Ký hiệu"]), v(&["/a/1.pdf", "", "762", "/QĐ"]), v(&["/a/2.pdf", "", "9", "/HĐ"])];
        let mut b = BangGhi::moi(vec![], vec![]);
        b.to_o.insert("/a/1.pdf".into(), vec![ToO { cot: "Số".into(), gia_tri: "762".into(), diem: d(41) }, ToO { cot: "Ký hiệu".into(), gia_tri: "/QD".into(), diem: d(79) }]);
        b.to_o.insert("/a/khac.pdf".into(), vec![ToO { cot: "Số".into(), gia_tri: "1".into(), diem: d(10) }]);
        assert_eq!(o_can_to(&bang, &b), vec![OTo { dong: 1, cot: 2, diem: d(41) }], "ô Ký hiệu đã sửa trên Sheet (khác giá trị lúc chấm) không tô");
        assert!(o_can_to(&[], &b).is_empty());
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
