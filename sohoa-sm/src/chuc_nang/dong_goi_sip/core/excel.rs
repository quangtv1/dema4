//! File Excel biên mục: sheet cấp gói (`Hồ sơ` / `Tài liệu rời lẻ`) + sheet `Văn bản`, dòng 1 = tiêu đề.
//! Đọc: ghép cột theo tên (không phân biệt dấu / hoa thường / phần trong ngoặc), mỗi dòng → giá trị theo thứ tự trường.
//! Ghi: file mẫu có đủ cột, ghi chú gợi ý ở tiêu đề, ô chọn mã ở cột mã, sheet `Danh mục mã`.

use std::path::Path;

use calamine::{open_workbook_auto, Data, Reader};
use rust_xlsxwriter::{DataValidation, Format, FormatAlign, FormatBorder, Formula, Note, Workbook, Worksheet};

use super::chuan::{self, LoaiGoi, Truong, YeuCau, SHEET_DANH_MUC, SHEET_VAN_BAN, TRUONG_VAN_BAN};
use super::so_khop;

/// Một dòng dữ liệu đã ánh xạ: `gia_tri[i]` ứng `truong[i]` (cột thiếu → chuỗi rỗng).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Dong {
    /// Số dòng trên Excel (1-based) để báo lỗi.
    pub so_dong: usize,
    pub gia_tri: Vec<String>,
}

impl Dong {
    pub fn lay<'a>(&'a self, truong: &[Truong], khoa: &str) -> &'a str {
        truong.iter().position(|t| t.khoa == khoa).and_then(|i| self.gia_tri.get(i)).map_or("", |s| s.as_str())
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Bang {
    pub ten_sheet: String,
    pub dong: Vec<Dong>,
    /// Trường bắt buộc không tìm thấy cột (tên hiển thị).
    pub thieu_cot: Vec<&'static str>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct BienMuc {
    pub goi: Bang,
    pub van_ban: Bang,
}

/// Đọc file biên mục theo loại gói. Lỗi = không mở được / thiếu sheet (thiếu cột bắt buộc ghi ở `thieu_cot`).
pub fn doc(p: &Path, loai: LoaiGoi) -> Result<BienMuc, String> {
    let mut wb = open_workbook_auto(p).map_err(|e| format!("không mở được: {e}"))?;
    let cac_sheet = wb.sheet_names();
    let mut doc_bang = |ten_chuan: &str, truong: &'static [Truong]| -> Result<Bang, String> {
        let ten = so_khop::chon_sheet(&cac_sheet, ten_chuan)
            .ok_or_else(|| format!("không có sheet \"{ten_chuan}\" (đang có: {})", cac_sheet.join(", ")))?
            .to_string();
        let vung = wb.worksheet_range(&ten).map_err(|e| format!("không đọc được sheet \"{ten}\": {e}"))?;
        let (r0, c0) = vung.start().map_or((0, 0), |(r, c)| (r as usize, c as usize));
        let mut hang = vung.rows();
        let tieu_de: Vec<String> = match hang.next() {
            Some(h) => std::iter::repeat_n(String::new(), c0).chain(h.iter().map(o_excel)).collect(),
            None => Vec::new(),
        };
        Ok(tu_bang(ten, &tieu_de, hang.map(|h| std::iter::repeat_n(String::new(), c0).chain(h.iter().map(o_excel)).collect()), r0 + 2, truong))
    };
    let goi = doc_bang(loai.ten_sheet(), loai.truong())?;
    let van_ban = doc_bang(SHEET_VAN_BAN, TRUONG_VAN_BAN)?;
    Ok(BienMuc { goi, van_ban })
}

/// Ánh xạ cột + lọc dòng trống. `so_dong_dau` = số dòng Excel của dòng dữ liệu đầu.
fn tu_bang(ten_sheet: String, tieu_de: &[String], hang: impl Iterator<Item = Vec<String>>, so_dong_dau: usize, truong: &'static [Truong]) -> Bang {
    let cot = so_khop::ghep_cot(tieu_de, truong);
    let thieu_cot = truong.iter().zip(&cot).filter(|(t, c)| t.bat_buoc() && c.is_none()).map(|(t, _)| t.ten).collect();
    let dong = hang
        .enumerate()
        .filter_map(|(i, h)| {
            if h.iter().all(|s| s.is_empty()) {
                return None;
            }
            let gia_tri = cot.iter().map(|c| c.and_then(|c| h.get(c)).cloned().unwrap_or_default()).collect();
            Some(Dong { so_dong: so_dong_dau + i, gia_tri })
        })
        .collect();
    Bang { ten_sheet, dong, thieu_cot }
}

/// Ô Excel → chữ: ngày `dd/MM/yyyy`, số nguyên không phần thập phân.
fn o_excel(o: &Data) -> String {
    match o {
        Data::Empty | Data::Error(_) => String::new(),
        Data::String(s) => s.trim().to_string(),
        Data::Int(i) => i.to_string(),
        Data::Float(f) => so(*f),
        Data::Bool(b) => if *b { "1" } else { "0" }.into(),
        Data::DateTime(d) => d.as_datetime().map_or_else(|| so(d.as_f64()), |t| t.format("%d/%m/%Y").to_string()),
        Data::DateTimeIso(s) | Data::DurationIso(s) => s.trim().to_string(),
    }
}

fn so(f: f64) -> String {
    if f.is_finite() && f == f.floor() { format!("{f:.0}") } else { f.to_string() }
}

// ---------------------------------------------------------------- File mẫu

/// Ghi file Excel mẫu cho loại gói: sheet cấp gói, sheet Văn bản, sheet Danh mục mã.
pub fn ghi_mau(p: &Path, loai: LoaiGoi) -> Result<(), String> {
    let e = |e: rust_xlsxwriter::XlsxError| e.to_string();
    let mut wb = Workbook::new();
    let nhom = chuan::cac_nhom_ma();

    let ws = wb.add_worksheet();
    ws.set_name(loai.ten_sheet()).map_err(e)?;
    sheet_mau(ws, loai.truong(), &nhom).map_err(e)?;
    let ws = wb.add_worksheet();
    ws.set_name(SHEET_VAN_BAN).map_err(e)?;
    sheet_mau(ws, TRUONG_VAN_BAN, &nhom).map_err(e)?;

    let ws = wb.add_worksheet();
    ws.set_name(SHEET_DANH_MUC).map_err(e)?;
    let dam = Format::new().set_bold().set_background_color(0xE0F0FF).set_border(FormatBorder::Thin);
    for (c, n) in nhom.iter().enumerate() {
        let c = c as u16;
        ws.write_string_with_format(0, c, *n, &dam).map_err(e)?;
        ws.set_column_width(c, if *n == "typeName" { 24 } else { 22 }).map_err(e)?;
        for (r, (ma, ten)) in chuan::ma_cua(n).enumerate() {
            ws.write_string(r as u32 + 1, c, format!("{ma}: {ten}")).map_err(e)?;
        }
    }
    ws.set_freeze_panes(1, 0).map_err(e)?;

    wb.save(p).map_err(|er| format!("không ghi được {}: {er}", p.display()))
}

/// Chữ cột Excel (0 → A).
fn chu_cot(mut c: usize) -> String {
    let mut s = String::new();
    loop {
        s.insert(0, (b'A' + (c % 26) as u8) as char);
        if c < 26 {
            break;
        }
        c = c / 26 - 1;
    }
    s
}

fn sheet_mau(ws: &mut Worksheet, truong: &[Truong], nhom: &[&str]) -> Result<(), rust_xlsxwriter::XlsxError> {
    const DONG_CUOI: u32 = 5000;
    let tieu_de = Format::new().set_bold().set_text_wrap().set_align(FormatAlign::Center).set_align(FormatAlign::VerticalCenter).set_border(FormatBorder::Thin);
    let bat_buoc = tieu_de.clone().set_background_color(0xFDE2C4);
    let tuy_chon = tieu_de.clone().set_background_color(0xEDEDED);
    let chu = Format::new().set_num_format("@");
    for (c, t) in truong.iter().enumerate() {
        let col = c as u16;
        let f = if t.bat_buoc() { &bat_buoc } else { &tuy_chon };
        ws.write_string_with_format(0, col, t.ten, f)?;
        ws.set_column_width(col, match t.khoa { "title" | "subject" | "organName" | "description" | "autograph" => 40, "docId" | "docCode" | "fileCode" | "paperFileCode" => 26, _ => 18 })?;
        // Cả cột định dạng chữ để Excel không đổi "01" → 1 hay mã lưu trữ thành số
        ws.set_column_format(col, &chu)?;
        let mut ghi = format!("{} ({})", t.ten, t.khoa);
        match t.yeu_cau {
            YeuCau::BatBuoc => ghi.push_str("\nBắt buộc."),
            YeuCau::TuyChon => ghi.push_str("\nKhông bắt buộc."),
            YeuCau::CoDieuKien { .. } => {}
        }
        if let Some(n) = t.do_dai {
            ghi.push_str(&format!("\nTối đa {n} ký tự."));
        }
        if !t.goi_y.is_empty() {
            ghi.push('\n');
            ghi.push_str(t.goi_y);
        }
        if let Some(n) = t.nhom_ma {
            ghi.push_str("\nChọn trong danh sách hoặc gõ mã.");
            if let Some(k) = nhom.iter().position(|x| *x == n) {
                let so = chuan::ma_cua(n).count() + 1;
                let cot = chu_cot(k);
                let dv = DataValidation::new()
                    .allow_list_formula(Formula::new(format!("='{SHEET_DANH_MUC}'!${cot}$2:${cot}${so}")))
                    .ignore_blank(true);
                // Ngôn ngữ nhận nhiều mã ("01, 02") → không chặn giá trị ngoài danh sách
                let dv = if t.nhieu_gia_tri() { dv.set_error_style(rust_xlsxwriter::DataValidationErrorStyle::Information) } else { dv };
                ws.add_data_validation(1, col, DONG_CUOI, col, &dv)?;
            }
        }
        ws.insert_note(0, col, &Note::new(ghi).set_author("sohoa-sm").set_width(260).set_height(120))?;
    }
    ws.set_row_height(0, 45)?;
    ws.set_freeze_panes(1, 0)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chu_cot_dung() {
        assert_eq!(chu_cot(0), "A");
        assert_eq!(chu_cot(25), "Z");
        assert_eq!(chu_cot(26), "AA");
        assert_eq!(chu_cot(27), "AB");
    }

    #[test]
    fn mau_doc_lai_du_cot() {
        let d = std::env::temp_dir().join(format!("sip_mau_{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        for loai in [LoaiGoi::HoSo, LoaiGoi::TaiLieuRoiLe] {
            let p = d.join(format!("{loai:?}.xlsx"));
            ghi_mau(&p, loai).unwrap();
            let bm = doc(&p, loai).unwrap();
            assert!(bm.goi.thieu_cot.is_empty(), "{loai:?}: {:?}", bm.goi.thieu_cot);
            assert!(bm.van_ban.thieu_cot.is_empty(), "{:?}", bm.van_ban.thieu_cot);
            assert!(bm.goi.dong.is_empty() && bm.van_ban.dong.is_empty());
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn tu_bang_bo_dong_trong_va_danh_so_dong() {
        let td: Vec<String> = ["Mã hồ sơ", "Tiêu đề hồ sơ"].map(String::from).to_vec();
        let hang = vec![vec!["A.1".to_string(), "T1".into()], vec![String::new(), String::new()], vec!["A.2".into(), "T2".into()]];
        let b = tu_bang("Hồ sơ".into(), &td, hang.into_iter(), 2, chuan::TRUONG_HO_SO);
        assert_eq!(b.dong.len(), 2);
        assert_eq!(b.dong[1].so_dong, 4);
        assert_eq!(b.dong[1].lay(chuan::TRUONG_HO_SO, "title"), "T2");
        assert!(b.thieu_cot.contains(&"Ngôn ngữ"));
    }
}
