//! Ghi kết quả bóc ra Excel `<tên thư mục nguồn>_boc_tach.xlsx`: dòng 1 = tên cột (Tên file, Hồ sơ, Số trang, các
//! trường theo thứ tự loại tài liệu), mỗi file 1 dòng. Ô trường định dạng văn bản (`@`) để Excel không đổi số ký hiệu /
//! ngày thành số. Tên cột trùng biến Sinh mục lục (so khớp không dấu) → file nạp thẳng làm file biên mục.
//! Profile nhiều nguồn: 1 file, 1 sheet, cột đầu "Nguồn" cho biết dòng thuộc nguồn nào.

use std::path::{Path, PathBuf};

use rust_xlsxwriter::{Format, FormatAlign, Workbook};

use super::loai_tai_lieu::LoaiTaiLieu;

/// 1 dòng Excel.
#[derive(Debug, Clone, PartialEq)]
pub struct DongExcel {
    pub ten_file: String,
    pub ho_so: String,
    pub so_trang: usize,
    /// Theo thứ tự trường của loại.
    pub gia_tri: Vec<String>,
    pub loi: Option<String>,
}

pub const TAB: &str = "Boc_tach";

/// Tên cột đầu của file / tab gộp nhiều nguồn.
pub const COT_NGUON: &str = "Nguồn";

/// `<thư mục ghi>/<tên nguồn>_boc_tach.xlsx`; thư mục ghi trống = thư mục cha của thư mục nguồn (cạnh thư mục nguồn).
pub fn duong_dan(thu_muc_nguon: &Path, thu_muc_ghi: &str) -> PathBuf {
    let ten = thu_muc_nguon.file_name().map_or_else(|| "van_ban".into(), |s| s.to_string_lossy().into_owned());
    let cha = if thu_muc_ghi.trim().is_empty() { thu_muc_nguon.parent().map(Path::to_path_buf).unwrap_or_else(|| thu_muc_nguon.to_path_buf()) } else { PathBuf::from(thu_muc_ghi.trim()) };
    cha.join(format!("{ten}_boc_tach.xlsx"))
}

/// Tiêu đề cột (dùng chung cho Excel và Google Sheet).
pub fn tieu_de(loai: &LoaiTaiLieu, co_loi: bool) -> Vec<String> {
    let mut t: Vec<String> = ["Tên file", "Hồ sơ", "Số trang"].iter().map(|s| s.to_string()).chain(loai.truong.iter().map(|t| t.ten_cot.clone())).collect();
    if co_loi {
        t.push("Lỗi bóc tách".into());
    }
    t
}

/// Tiêu đề cột khi gộp nhiều nguồn: cột "Nguồn" đứng đầu.
pub fn tieu_de_nhieu_nguon(loai: &LoaiTaiLieu, co_loi: bool) -> Vec<String> {
    std::iter::once(COT_NGUON.to_string()).chain(tieu_de(loai, co_loi)).collect()
}

/// Bề rộng cột theo tên cột (Excel: số ký tự; Google Sheet: pixel) — Trích yếu / Nội dung rộng nhất.
pub fn rong_cot(ten: &str) -> (f64, u32) {
    match crate::chuc_nang::muc_luc::core::khop::chuan_hoa(ten).as_str() {
        "trichyeu" | "noidung" => (70.0, 480),
        "tenfile" => (30.0, 220),
        "nguon" => (22.0, 160),
        "loiboctach" => (40.0, 280),
        "hoso" => (14.0, 110),
        "sotrang" => (9.0, 70),
        _ => (22.0, 160),
    }
}

/// Dòng dạng chữ (Google Sheet).
pub fn dong_chu(d: &DongExcel, co_loi: bool) -> Vec<String> {
    let mut v = vec![d.ten_file.clone(), d.ho_so.clone(), d.so_trang.to_string()];
    v.extend(d.gia_tri.iter().cloned());
    if co_loi {
        v.push(d.loi.clone().unwrap_or_default());
    }
    v
}

/// Dòng dạng chữ khi gộp nhiều nguồn (Google Sheet): cột đầu là tên nguồn.
pub fn dong_chu_nhieu_nguon(nguon: &str, d: &DongExcel, co_loi: bool) -> Vec<String> {
    std::iter::once(nguon.to_string()).chain(dong_chu(d, co_loi)).collect()
}

/// Ghi file; file đang mở (khoá ghi) → ghi bản có hậu tố thời gian bên cạnh. Trả đường dẫn đã ghi.
pub fn ghi(duong_dan: &Path, loai: &LoaiTaiLieu, dong: &[DongExcel]) -> Result<PathBuf, String> {
    ghi_hoac_ban_khac(duong_dan, |p| ghi_vao(p, loai, dong, None))
}

/// Ghi file gộp nhiều nguồn: mỗi dòng kèm tên nguồn ở cột đầu; khoá ghi xử lý như `ghi`.
pub fn ghi_nhieu_nguon(duong_dan: &Path, loai: &LoaiTaiLieu, dong: &[(String, DongExcel)]) -> Result<PathBuf, String> {
    let (nguon, dong): (Vec<&str>, Vec<DongExcel>) = dong.iter().map(|(n, d)| (n.as_str(), d.clone())).unzip();
    ghi_hoac_ban_khac(duong_dan, |p| ghi_vao(p, loai, &dong, Some(&nguon)))
}

fn ghi_hoac_ban_khac(duong_dan: &Path, ghi: impl Fn(&Path) -> Result<(), String>) -> Result<PathBuf, String> {
    match ghi(duong_dan) {
        Ok(()) => Ok(duong_dan.to_path_buf()),
        Err(e) if duong_dan.exists() => {
            let goc = duong_dan.file_stem().map_or_else(String::new, |s| s.to_string_lossy().into_owned());
            let khac = duong_dan.with_file_name(format!("{goc}_{}.xlsx", chrono::Local::now().format("%Y%m%d_%H%M%S")));
            ghi(&khac).map(|_| khac).map_err(|e2| format!("{e}; {e2}"))
        }
        Err(e) => Err(e),
    }
}

/// `nguon`: tên nguồn từng dòng (cùng thứ tự `dong`) → thêm cột "Nguồn" ở đầu.
fn ghi_vao(duong_dan: &Path, loai: &LoaiTaiLieu, dong: &[DongExcel], nguon: Option<&[&str]>) -> Result<(), String> {
    let co_loi = dong.iter().any(|d| d.loi.is_some());
    let le = u16::from(nguon.is_some());
    let mut wb = Workbook::new();
    let ws = wb.add_worksheet();
    ws.set_name(TAB).map_err(|e| e.to_string())?;
    // Mọi ô: xuống dòng, căn giữa theo chiều dọc; ô chữ định dạng văn bản (@) để Excel không đổi số ký hiệu / ngày
    let dam = Format::new().set_bold().set_background_color(0xF3F3F3).set_text_wrap().set_align(FormatAlign::VerticalCenter);
    let chu = Format::new().set_num_format("@").set_text_wrap().set_align(FormatAlign::VerticalCenter);
    let so = Format::new().set_align(FormatAlign::VerticalCenter).set_align(FormatAlign::Center);
    let td = if nguon.is_some() { tieu_de_nhieu_nguon(loai, co_loi) } else { tieu_de(loai, co_loi) };
    for (c, t) in td.iter().enumerate() {
        ws.write_string_with_format(0, c as u16, t, &dam).map_err(|e| e.to_string())?;
        ws.set_column_width(c as u16, rong_cot(t).0).map_err(|e| e.to_string())?;
    }
    for (r, d) in dong.iter().enumerate() {
        let r = r as u32 + 1;
        if let Some(n) = nguon.and_then(|n| n.get(r as usize - 1)) {
            ws.write_string_with_format(r, 0, *n, &chu).map_err(|e| e.to_string())?;
        }
        ws.write_string_with_format(r, le, &d.ten_file, &chu).map_err(|e| e.to_string())?;
        ws.write_string_with_format(r, le + 1, &d.ho_so, &chu).map_err(|e| e.to_string())?;
        ws.write_number_with_format(r, le + 2, d.so_trang as f64, &so).map_err(|e| e.to_string())?;
        for (k, g) in d.gia_tri.iter().enumerate() {
            ws.write_string_with_format(r, le + 3 + k as u16, g, &chu).map_err(|e| e.to_string())?;
        }
        if let (true, Some(l)) = (co_loi, &d.loi) {
            ws.write_string_with_format(r, le + 3 + loai.truong.len() as u16, l, &chu).map_err(|e| e.to_string())?;
        }
    }
    // Dòng tiêu đề cố định + bộ lọc trên toàn bảng
    ws.set_freeze_panes(1, 0).map_err(|e| e.to_string())?;
    ws.autofilter(0, 0, dong.len() as u32, td.len().saturating_sub(1) as u16).map_err(|e| e.to_string())?;
    if let Some(cha) = duong_dan.parent() {
        std::fs::create_dir_all(cha).map_err(|e| format!("Không tạo được thư mục {}: {e}", cha.display()))?;
    }
    wb.save(duong_dan).map_err(|e| format!("Không ghi được {}: {e}", duong_dan.display()))
}

/// Bảng chữ của mọi tab trong file xlsx, theo thứ tự tab.
fn doc_het(duong_dan: &Path) -> Result<Vec<(String, Vec<Vec<String>>)>, String> {
    use calamine::{open_workbook_auto, Reader};
    let mut wb = open_workbook_auto(duong_dan).map_err(|e| format!("Không đọc được {}: {e}", duong_dan.display()))?;
    let ten: Vec<String> = wb.sheet_names().to_vec();
    ten.into_iter()
        .map(|t| {
            let r = wb.worksheet_range(&t).map_err(|e| format!("Không đọc được tab {t}: {e}"))?;
            let mut bang: Vec<Vec<String>> = r.rows().map(|d| d.iter().map(ToString::to_string).collect()).collect();
            while bang.last().is_some_and(|d| d.iter().all(|c| c.trim().is_empty())) {
                bang.pop();
            }
            Ok((t, bang))
        })
        .collect()
}

/// Tên các tab của file xlsx (theo thứ tự gốc); file chưa có → rỗng.
pub fn doc_cac_tab(duong_dan: &Path) -> Result<Vec<String>, String> {
    if !duong_dan.exists() {
        return Ok(Vec::new());
    }
    Ok(doc_het(duong_dan)?.into_iter().map(|(t, _)| t).collect())
}

/// Bảng (cả dòng tiêu đề) của 1 tab; file hoặc tab chưa có → rỗng.
pub fn doc_bang_tab(duong_dan: &Path, tab: &str) -> Result<Vec<Vec<String>>, String> {
    if !duong_dan.exists() {
        return Ok(Vec::new());
    }
    Ok(doc_het(duong_dan)?.into_iter().find(|(t, _)| t == tab).map(|(_, b)| b).unwrap_or_default())
}

/// Ghi `b` vào tab `tab` của file xlsx, giống ghi lên Google Sheet: dòng cùng khoá "Đường dẫn" thay tại chỗ, dòng khác
/// giữ nguyên, file chưa có thì thêm cuối. File chưa có thì tạo; tab chưa có thì thêm. Các tab khác giữ giá trị (mất
/// định dạng). File đang mở (khoá ghi) → ghi bản có hậu tố thời gian bên cạnh. File hỏng → báo lỗi, không ghi đè.
pub fn ghi_tron_tab(duong_dan: &Path, tab: &str, b: &super::tron_sheet::BangGhi) -> Result<PathBuf, String> {
    let mut cac_tab = if duong_dan.exists() { doc_het(duong_dan)? } else { Vec::new() };
    let goc = cac_tab.iter().find(|(t, _)| t == tab).map(|(_, g)| g.clone()).unwrap_or_default();
    let moi = super::tron_sheet::tron(&goc, b);
    match cac_tab.iter_mut().find(|(t, _)| t == tab) {
        Some(x) => x.1 = moi,
        None => cac_tab.push((tab.to_string(), moi)),
    }
    ghi_hoac_ban_khac(duong_dan, |p| ghi_cac_tab(p, &cac_tab, tab))
}

fn ghi_cac_tab(duong_dan: &Path, cac_tab: &[(String, Vec<Vec<String>>)], tab_chinh: &str) -> Result<(), String> {
    let mut wb = Workbook::new();
    let dam = Format::new().set_bold().set_background_color(0xF3F3F3).set_text_wrap().set_align(FormatAlign::VerticalCenter);
    let chu = Format::new().set_num_format("@").set_text_wrap().set_align(FormatAlign::VerticalCenter);
    for (ten, bang) in cac_tab {
        let ws = wb.add_worksheet();
        ws.set_name(ten).map_err(|e| e.to_string())?;
        for (r, d) in bang.iter().enumerate() {
            for (c, v) in d.iter().enumerate() {
                let f = if r == 0 && ten == tab_chinh { &dam } else { &chu };
                ws.write_string_with_format(r as u32, c as u16, v, f).map_err(|e| e.to_string())?;
            }
        }
        if ten == tab_chinh {
            let rong = bang.first().map_or(0, Vec::len);
            for (c, t) in bang.first().into_iter().flatten().enumerate() {
                ws.set_column_width(c as u16, rong_cot(t).0).map_err(|e| e.to_string())?;
            }
            ws.set_freeze_panes(1, 0).map_err(|e| e.to_string())?;
            if rong > 0 {
                ws.autofilter(0, 0, bang.len().saturating_sub(1) as u32, (rong - 1) as u16).map_err(|e| e.to_string())?;
            }
        }
    }
    if let Some(cha) = duong_dan.parent() {
        std::fs::create_dir_all(cha).map_err(|e| format!("Không tạo được thư mục {}: {e}", cha.display()))?;
    }
    wb.save(duong_dan).map_err(|e| format!("Không ghi được {}: {e}", duong_dan.display()))
}

#[cfg(test)]
mod tests {
    use super::super::loai_tai_lieu::co_san;
    use super::*;

    fn dong() -> Vec<DongExcel> {
        vec![
            DongExcel { ten_file: "HS-01/VB01.pdf".into(), ho_so: "HS-01".into(), so_trang: 3, gia_tri: ["Tờ trình", "15/TTr-TCKH", "20/01/2015", "Phòng A", "Dự toán", "Trần Thị B"].map(String::from).to_vec(), loi: None },
            DongExcel { ten_file: "HS-01/VB02.pdf".into(), ho_so: "HS-01".into(), so_trang: 2, gia_tri: vec![String::new(); 6], loi: Some("Máy chủ báo lỗi 500".into()) },
        ]
    }

    #[test]
    fn duong_dan_canh_thu_muc_nguon_hoac_thu_muc_cau_hinh() {
        assert_eq!(duong_dan(Path::new("/tmp/SoHoa/Van_ban"), ""), Path::new("/tmp/SoHoa/Van_ban_boc_tach.xlsx"));
        assert_eq!(duong_dan(Path::new("/tmp/SoHoa/Van_ban"), "/tmp/Ra"), Path::new("/tmp/Ra/Van_ban_boc_tach.xlsx"));
    }

    #[test]
    fn gop_nhieu_nguon_cot_dau_la_nguon() {
        let d = std::env::temp_dir().join(format!("dema4_bt_excel_nguon_{}", std::process::id()));
        let f = d.join("Ho_tich_20261211_1530.xlsx");
        let l = &co_san()[0];
        let dong: Vec<(String, DongExcel)> = dong().into_iter().enumerate().map(|(i, x)| (format!("Nguon{}", i + 1), x)).collect();
        assert_eq!(ghi_nhieu_nguon(&f, l, &dong).unwrap(), f);
        let bang = crate::chuc_nang::muc_luc::core::doc_bang::doc(&f, None, 1).unwrap();
        assert_eq!(bang.tieu_de[..3], ["Nguồn", "Tên file", "Hồ sơ"]);
        assert_eq!(bang.dong[1][0], "Nguon2");
        assert_eq!(bang.dong[0][5], "15/TTr-TCKH");
        assert_eq!(tieu_de_nhieu_nguon(l, false)[0], COT_NGUON);
        assert_eq!(dong_chu_nhieu_nguon("A", &dong[0].1, false)[..2], ["A".to_string(), "HS-01/VB01.pdf".to_string()]);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn ghi_doc_lai_va_nap_duoc_vao_sinh_muc_luc() {
        let d = std::env::temp_dir().join(format!("dema4_bt_excel_{}", std::process::id()));
        let f = d.join("Van_ban_boc_tach.xlsx");
        let l = &co_san()[0];
        assert_eq!(ghi(&f, l, &dong()).unwrap(), f);
        let bang = crate::chuc_nang::muc_luc::core::doc_bang::doc(&f, None, 1).unwrap();
        assert_eq!(bang.tieu_de, ["Tên file", "Hồ sơ", "Số trang", "Loại văn bản", "Số, ký hiệu", "Ngày tháng", "Tác giả", "Trích yếu", "Người ký", "Lỗi bóc tách"]);
        assert_eq!(bang.dong[0][4], "15/TTr-TCKH");
        assert_eq!(bang.dong[0][5], "20/01/2015", "ngày giữ dạng chữ, không thành số");
        assert_eq!(bang.dong[1][9], "Máy chủ báo lỗi 500");
        // Biến mẫu Sinh mục lục tự khớp tên cột (so khớp không dấu)
        // Bộ lọc + xuống dòng có trong file xlsx
        let xml = {
            let mut z = zip::ZipArchive::new(std::fs::File::open(&f).unwrap()).unwrap();
            let mut s = String::new();
            std::io::Read::read_to_string(&mut z.by_name("xl/worksheets/sheet1.xml").unwrap(), &mut s).unwrap();
            s
        };
        assert!(xml.contains("<autoFilter ref=\"A1:J3\""), "có bộ lọc");
        assert_eq!(rong_cot("Trích yếu").0, 70.0);
        assert!(["Tên file", "Hồ sơ", "Số trang", "Loại văn bản", "Ngày tháng", "Người ký"].iter().all(|t| rong_cot(t).0 < rong_cot("Trích yếu").0), "Trích yếu rộng nhất");
        let khop: Vec<_> = ["so_ky_hieu", "ngay_thang", "tac_gia", "trich_yeu"].iter().map(|b| bang.tieu_de.iter().any(|t| crate::chuc_nang::muc_luc::core::khop::chuan_hoa(t) == crate::chuc_nang::muc_luc::core::khop::chuan_hoa(b))).collect();
        assert_eq!(khop, [true; 4]);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn ghi_tron_tab_tao_file_them_tab_va_giu_tab_khac() {
        use super::super::tron_sheet::BangGhi;
        let d = std::env::temp_dir().join(format!("dema4_bt_excel_tab_{}", std::process::id()));
        let f = d.join("x.xlsx");
        let td = vec!["Đường dẫn".to_string(), "Trạng thái".to_string(), "Ghi chú".to_string()];
        let b1 = BangGhi::moi(td.clone(), vec![vec!["a".into(), "Lỗi".into(), "".into()], vec!["b".into(), "OK".into(), "".into()]]);
        assert!(doc_cac_tab(&f).unwrap().is_empty());
        ghi_tron_tab(&f, "T1", &b1).unwrap();
        // Tab khác: file có sẵn được giữ giá trị, tab T1 trộn (a đổi, c thêm)
        ghi_tron_tab(&f, "T2", &BangGhi::moi(td.clone(), vec![vec!["z".into(), "OK".into(), "".into()]])).unwrap();
        let b2 = BangGhi { tieu_de: td, dong: vec![vec!["a".into(), "OK".into(), "".into()], vec!["c".into(), "OK".into(), "".into()]], so_thay: 1 };
        ghi_tron_tab(&f, "T1", &b2).unwrap();
        assert_eq!(doc_cac_tab(&f).unwrap(), ["T1", "T2"]);
        let t1 = doc_bang_tab(&f, "T1").unwrap();
        assert_eq!(t1.iter().map(|r| (r[0].as_str(), r[1].as_str())).collect::<Vec<_>>(), [("Đường dẫn", "Trạng thái"), ("a", "OK"), ("b", "OK"), ("c", "OK")]);
        assert_eq!(doc_bang_tab(&f, "T2").unwrap()[1][0], "z");
        assert!(doc_bang_tab(&f, "khong_co").unwrap().is_empty());
        // File hỏng: báo lỗi, không ghi đè
        std::fs::write(&f, b"khong phai xlsx").unwrap();
        assert!(ghi_tron_tab(&f, "T1", &b2).is_err());
        assert_eq!(std::fs::read(&f).unwrap(), b"khong phai xlsx");
        let _ = std::fs::remove_dir_all(&d);
    }
}
