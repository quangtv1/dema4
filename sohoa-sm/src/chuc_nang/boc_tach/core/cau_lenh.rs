//! Câu lệnh gửi mô hình đọc cho 1 trang — đúng nội dung popup Câu lệnh của prototype đã duyệt.

use super::loai_tai_lieu::{ChuanHoa, LoaiTaiLieu};

/// Câu lệnh cho trang `trang` (từ 1) của văn bản `tong` trang.
pub fn cau_lenh(loai: &LoaiTaiLieu, trang: usize, tong: usize) -> String {
    let mut s = String::new();
    if !loai.huong_dan.trim().is_empty() {
        s += loai.huong_dan.trim();
        s.push('\n');
    }
    s += &if trang == 1 {
        format!("Đây là TRANG ĐẦU (trang 1/{tong}) của văn bản.\n")
    } else if trang == tong {
        format!("Đây là TRANG CUỐI (trang {tong}/{tong}) của văn bản.\n")
    } else {
        format!("Đây là trang {trang}/{tong} của văn bản.\n")
    };
    s += "Trích xuất các dữ liệu trong ảnh. Trường không có trên trang này để chuỗi rỗng \"\". Tuyệt đối không suy đoán.\nTrả về đúng JSON theo mẫu:\n{";
    let dong: Vec<String> = loai
        .truong
        .iter()
        .map(|t| {
            let ds = if t.chuan_hoa == ChuanHoa::DanhSach && !t.danh_sach.is_empty() { format!(": {}", t.danh_sach.join(" | ")) } else { String::new() };
            format!("\n  \"{}\": \"{}{}\"", t.bien, mo_ta_json(&t.mo_ta), ds)
        })
        .collect();
    s += &dong.join(",");
    s += "\n}";
    s
}

/// Câu lệnh đọc cả file PDF trong 1 yêu cầu (nguồn URL): trường nhắc "trang cuối" lấy ở trang cuối, còn lại ở trang đầu
/// (trống thì lấy trang khác); kèm trường `so_trang` = tổng số trang để thống kê.
pub fn cau_lenh_ca_file(loai: &LoaiTaiLieu) -> String {
    let mut s = String::new();
    if !loai.huong_dan.trim().is_empty() {
        s += loai.huong_dan.trim();
        s.push('\n');
    }
    s += "Đây là TOÀN BỘ file PDF của văn bản. Trường mô tả nhắc \"trang cuối\" lấy ở trang cuối, các trường khác lấy ở trang đầu; trang đó không có thì lấy ở trang khác.\n";
    s += "Trích xuất các dữ liệu trong văn bản. Trường không có để chuỗi rỗng \"\". Tuyệt đối không suy đoán.\nTrả về đúng JSON theo mẫu:\n{";
    let mut dong: Vec<String> = loai
        .truong
        .iter()
        .map(|t| {
            let ds = if t.chuan_hoa == ChuanHoa::DanhSach && !t.danh_sach.is_empty() { format!(": {}", t.danh_sach.join(" | ")) } else { String::new() };
            format!("\n  \"{}\": \"{}{}\"", t.bien, mo_ta_json(&t.mo_ta), ds)
        })
        .collect();
    dong.push(format!("\n  \"{TRUONG_SO_TRANG}\": \"tổng số trang của file PDF (chỉ ghi số)\""));
    s += &dong.join(",");
    s += "\n}";
    s
}

/// Thêm vào câu lệnh `cl` (mẫu JSON kết thúc bằng `}`) khoá khung vùng giá trị `<biến>_box_2d` cho mỗi trường và câu
/// hướng dẫn; `xin = false` → giữ nguyên. `anh`: câu lệnh gửi ảnh 1 trang (khung trên ảnh đó) thay vì PDF (khung trên
/// trang 1).
pub fn them_khung(mut cl: String, loai: &LoaiTaiLieu, xin: bool, anh: bool) -> String {
    use super::doi_chieu_ocr::{HAU_TO_KHUNG, HAU_TO_TRANG_KHUNG};
    if !xin || !cl.ends_with("\n}") {
        return cl;
    }
    cl.truncate(cl.len() - 2);
    for t in &loai.truong {
        cl += &format!(",\n  \"{}{HAU_TO_KHUNG}\": []", t.bien);
        if !anh {
            cl += &format!(",\n  \"{}{HAU_TO_TRANG_KHUNG}\": 1", t.bien);
        }
    }
    cl += "\n}\n";
    cl += &if anh {
        format!("Với mỗi trường, khoá `<tên trường>{HAU_TO_KHUNG}` là khung chữ nhật bao sát vùng chữ chứa giá trị trên ảnh trang này, dạng [ymin, xmin, ymax, xmax] theo thang 0–1000 (góc trên trái là 0). Trường trống thì để [].")
    } else {
        format!("Với mỗi trường, khoá `<tên trường>{HAU_TO_KHUNG}` là khung chữ nhật bao sát vùng chữ chứa giá trị trên trang có giá trị đó, dạng [ymin, xmin, ymax, xmax] theo thang 0–1000 (góc trên trái của trang là 0); khoá `<tên trường>{HAU_TO_TRANG_KHUNG}` là số thứ tự trang đó trong file (trang đầu = 1). Trường trống thì để [] và 1.")
    };
    cl
}

/// Trường phụ trong câu trả lời cả file: tổng số trang mô hình đếm được.
pub const TRUONG_SO_TRANG: &str = "so_trang_pdf";

/// Mô tả nằm trong chuỗi JSON mẫu: bỏ xuống dòng, thay `"` để mẫu vẫn là JSON hợp lệ.
fn mo_ta_json(mo_ta: &str) -> String {
    mo_ta.split_whitespace().collect::<Vec<_>>().join(" ").replace('"', "'")
}

#[cfg(test)]
mod tests {
    use super::super::loai_tai_lieu::co_san;
    use super::*;

    #[test]
    fn them_khung_vao_mau_json_khi_xin() {
        let l = &co_san()[0];
        let cl = cau_lenh_ca_file(l);
        assert_eq!(them_khung(cl.clone(), l, false, false), cl, "không xin: giữ nguyên");
        let k = them_khung(cl.clone(), l, true, false);
        let mau = &k[k.find('{').unwrap()..=k.rfind('}').unwrap()];
        let v: serde_json::Value = serde_json::from_str(mau).expect("mẫu vẫn là JSON hợp lệ");
        for t in &l.truong {
            assert_eq!(v[format!("{}_box_2d", t.bien)], serde_json::json!([]));
        }
        assert!(k.contains("dạng [ymin, xmin, ymax, xmax] theo thang 0–1000"));
        for t in &l.truong {
            assert_eq!(v[format!("{}_box_2d_trang", t.bien)], serde_json::json!(1));
        }
        assert!(!them_khung(cau_lenh(l, 1, 3), l, true, true).contains("_box_2d_trang"), "ảnh 1 trang: không cần số trang");
        assert!(them_khung(cau_lenh(l, 1, 3), l, true, true).contains("trên ảnh trang này"));
    }

    #[test]
    fn trang_dau_khop_prototype() {
        let s = cau_lenh(&co_san()[0], 1, 4);
        let mong_doi = "Văn bản hành chính Việt Nam theo Nghị định 30/2020/NĐ-CP: quốc hiệu góc trên phải, cơ quan ban hành góc trên trái, khối chữ ký cuối văn bản.\n\
Đây là TRANG ĐẦU (trang 1/4) của văn bản.\n\
Trích xuất các dữ liệu trong ảnh. Trường không có trên trang này để chuỗi rỗng \"\". Tuyệt đối không suy đoán.\n\
Trả về đúng JSON theo mẫu:\n{\n  \"loai_van_ban\": \"Loại văn bản ở trang đầu, chỉ chọn một trong danh sách: Quyết định | Công văn | Tờ trình | Báo cáo | Kế hoạch | Thông báo | Giấy mời | Kết luận\",\n  \"so_ky_hieu\": \"Số, ký hiệu văn bản ở trang đầu (vd 123/QĐ-UBND, 45/CV-VP)\",\n  \"ngay_thang\": \"Ngày ban hành ở trang đầu, định dạng dd/mm/yyyy\",\n  \"tac_gia\": \"Tên đầy đủ cơ quan, tổ chức ban hành, góc trên trái trang đầu\",\n  \"trich_yeu\": \"Trích yếu nội dung ở trang đầu: văn bản về việc gì (dòng dưới tên loại văn bản)\",\n  \"nguoi_ky\": \"Họ tên người ký ở khối chữ ký, trang cuối văn bản\"\n}";
        assert_eq!(s, mong_doi);
    }

    #[test]
    fn trang_cuoi_giua_va_mau_la_json() {
        let l = &co_san()[0];
        assert!(cau_lenh(l, 4, 4).contains("Đây là TRANG CUỐI (trang 4/4) của văn bản."));
        assert!(cau_lenh(l, 2, 4).contains("Đây là trang 2/4 của văn bản."));
        let s = cau_lenh(l, 1, 1);
        let mau = &s[s.find('{').unwrap()..];
        assert!(serde_json::from_str::<serde_json::Value>(mau).is_ok());
    }
}
