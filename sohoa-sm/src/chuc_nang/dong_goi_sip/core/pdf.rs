//! Xem nhanh một PDF trước khi đóng gói: số trang, đã ký số chưa, có khai báo PDF/A không, có đủ hai lớp
//! (ảnh scan + lớp chữ) không. Chỉ đọc cấu trúc, không dựng hình nên nhanh cả với lô lớn.

use std::path::Path;

use mupdf::pdf::{PdfDocument, PdfObject};

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ThongTinPdf {
    pub so_trang: usize,
    pub da_ky: bool,
    /// `pdfaid:part` + `conformance` trong XMP, vd "2B"; `None` = không khai báo PDF/A.
    pub pdf_a: Option<String>,
    pub co_anh: bool,
    pub co_chu: bool,
}

pub fn xem(p: &Path) -> Result<ThongTinPdf, String> {
    let s = p.to_str().ok_or("đường dẫn không hợp lệ")?;
    let doc = PdfDocument::open(s).map_err(|e| format!("không mở được PDF: {e}"))?;
    let so_trang = doc.page_count().map_err(|e| format!("không đọc được số trang: {e}"))?.max(0) as usize;
    crate::chung::pdf::kiem_tra::trang_hong(&doc, so_trang)?;
    let da_ky = crate::chung::pdf::dem::co_truong_da_ky(&doc).unwrap_or(false);
    let pdf_a = doc
        .catalog()
        .ok()
        .and_then(|c| c.get_dict("Metadata").ok().flatten())
        .and_then(|m| m.read_stream().ok())
        .and_then(|b| pdfa_tu_xmp(&String::from_utf8_lossy(&b)));
    let (mut co_anh, mut co_chu) = (false, false);
    for i in 0..so_trang {
        if co_anh && co_chu {
            break;
        }
        let Ok(trang) = doc.find_page(i as i32) else { continue };
        if let Ok(Some(res)) = trang.get_dict_inheritable("Resources") {
            xet_tai_nguyen(&res, 0, &mut co_anh, &mut co_chu);
        }
    }
    Ok(ThongTinPdf { so_trang, da_ky, pdf_a, co_anh, co_chu })
}

/// Duyệt `Resources`: có `/Font` → có lớp chữ; XObject `/Image` → có ảnh; XObject `/Form` → xét tiếp bên trong.
fn xet_tai_nguyen(res: &PdfObject, do_sau: u32, co_anh: &mut bool, co_chu: &mut bool) {
    if do_sau > 4 {
        return;
    }
    if res.get_dict("Font").ok().flatten().and_then(|f| f.dict_len().ok()).unwrap_or(0) > 0 {
        *co_chu = true;
    }
    let Some(xo) = res.get_dict("XObject").ok().flatten() else { return };
    let Ok(ds) = xo.dict_iter() else { return };
    for cap in ds {
        let Ok((_, x)) = cap else { continue };
        match x.get_dict("Subtype").ok().flatten().and_then(|v| v.as_name().ok()).as_deref() {
            Some(b"Image") => *co_anh = true,
            Some(b"Form") => {
                if let Some(r) = x.get_dict("Resources").ok().flatten() {
                    xet_tai_nguyen(&r, do_sau + 1, co_anh, co_chu);
                }
            }
            _ => {}
        }
        if *co_anh && *co_chu {
            return;
        }
    }
}

/// Đọc `pdfaid:part` / `pdfaid:conformance` ở cả dạng thuộc tính (`pdfaid:part="2"`) lẫn phần tử
/// (`<pdfaid:part>2</pdfaid:part>`).
pub fn pdfa_tu_xmp(xmp: &str) -> Option<String> {
    let lay = |ten: &str| -> Option<String> {
        let khoa = format!("pdfaid:{ten}");
        let i = xmp.find(&khoa)? + khoa.len();
        let sau = xmp[i..].trim_start();
        let gia_tri = if let Some(r) = sau.strip_prefix('=') {
            let r = r.trim_start();
            let ngoac = r.chars().next().filter(|c| *c == '"' || *c == '\'')?;
            r[1..].split(ngoac).next()?.to_string()
        } else {
            sau.strip_prefix('>')?.split('<').next()?.to_string()
        };
        let g = gia_tri.trim().to_string();
        (!g.is_empty()).then_some(g)
    };
    let part = lay("part")?;
    Some(format!("{part}{}", lay("conformance").unwrap_or_default().to_uppercase()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn doc_pdfa_ca_hai_dang_xmp() {
        assert_eq!(pdfa_tu_xmp(r#"<rdf:Description pdfaid:part="2" pdfaid:conformance="b"/>"#).as_deref(), Some("2B"));
        assert_eq!(pdfa_tu_xmp("<pdfaid:part>1</pdfaid:part><pdfaid:conformance>A</pdfaid:conformance>").as_deref(), Some("1A"));
        assert_eq!(pdfa_tu_xmp("<pdfaid:part>3</pdfaid:part>").as_deref(), Some("3"));
        assert_eq!(pdfa_tu_xmp("<x:xmpmeta></x:xmpmeta>"), None);
    }
}
