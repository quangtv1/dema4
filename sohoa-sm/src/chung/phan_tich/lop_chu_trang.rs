//! Các dòng chữ của 1 trang PDF để hiện khung + chọn / chép (hộp Xem lớn, nút PDF/A): trang đã có lớp chữ (PDF 2 lớp,
//! chữ thật) → lấy thẳng từ PDF; không có → đọc ảnh trang bằng gói mô hình tiếng Việt.
//!
//! Hộp trả về chuẩn hoá 0..1 theo **trang đang hiển thị** (đã xoay thêm `goc` độ theo chiều kim đồng hồ như
//! `anh_nho::ve_xoay`), gốc trên-trái — vẽ thẳng lên khung ảnh ở mọi mức zoom.

use std::path::Path;

use super::doc_chu::MoHinhChu;
use super::goi_mo_hinh_chu::{co_goi, nap_goi, GOI_PDF_2_LOP};

/// Độ phân giải render trang để đọc chữ (A4 → ~1650 điểm ảnh ngang, cỡ ảnh vào mô hình tìm dòng).
const DPI_DOC: f32 = 200.0;

/// 1 dòng: hộp `[x0, y0, x1, y1]` chuẩn hoá theo trang hiển thị + chữ.
#[derive(Debug, Clone, PartialEq)]
pub struct DongHien {
    pub hop: [f32; 4],
    pub chu: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum KetQuaLop {
    /// Lớp chữ có sẵn trong PDF; `cua_app` = lớp chữ do app này ghi (Tách PDF 2 lớp).
    CoSan { dong: Vec<DongHien>, cua_app: bool },
    /// Vừa đọc bằng mô hình.
    DocMoi(Vec<DongHien>),
    /// Trang không có lớp chữ và chưa có gói mô hình tiếng Việt.
    CanTaiGoi,
}

/// Điểm `(u, v)` chuẩn hoá của trang gốc → trang xoay thêm `goc` theo chiều kim đồng hồ.
fn xoay_diem(u: f32, v: f32, goc: u16) -> (f32, f32) {
    match goc % 360 {
        90 => (1.0 - v, u),
        180 => (1.0 - u, 1.0 - v),
        270 => (v, 1.0 - u),
        _ => (u, v),
    }
}

/// Hộp chuẩn hoá của trang gốc → trang xoay `goc`.
pub fn xoay_hop(h: [f32; 4], goc: u16) -> [f32; 4] {
    let (a, b) = (xoay_diem(h[0], h[1], goc), xoay_diem(h[2], h[3], goc));
    [a.0.min(b.0), a.1.min(b.1), a.0.max(b.0), a.1.max(b.1)]
}

/// Ảnh RGB xoay `goc` (bội 90) theo chiều kim đồng hồ.
pub fn xoay_anh(rgb: &[u8], rong: usize, cao: usize, goc: u16) -> (Vec<u8>, usize, usize) {
    let goc = goc % 360;
    if goc == 0 {
        return (rgb.to_vec(), rong, cao);
    }
    let (rr, cr) = if goc == 180 { (rong, cao) } else { (cao, rong) };
    let mut ra = vec![0u8; rgb.len()];
    for y in 0..cao {
        for x in 0..rong {
            let (xr, yr) = match goc {
                90 => (cao - 1 - y, x),
                180 => (rong - 1 - x, cao - 1 - y),
                _ => (y, rong - 1 - x),
            };
            let (s, d) = ((y * rong + x) * 3, (yr * rr + xr) * 3);
            ra[d..d + 3].copy_from_slice(&rgb[s..s + 3]);
        }
    }
    (ra, rr, cr)
}

/// Lớp chữ có sẵn của trang (dòng có chữ hoặc số), chuẩn hoá theo khung trang gốc.
fn lop_co_san(trang: &mupdf::Page) -> Result<Vec<DongHien>, String> {
    let k = trang.bounds().map_err(|e| e.to_string())?;
    let (w, h) = ((k.x1 - k.x0).max(1.0), (k.y1 - k.y0).max(1.0));
    let tp = trang.to_text_page(mupdf::TextPageFlags::empty()).map_err(|e| e.to_string())?;
    let mut ra = Vec::new();
    for b in tp.blocks() {
        for l in b.lines() {
            let chu: String = l.chars().filter_map(|c| c.char()).collect();
            let chu = chu.split_whitespace().collect::<Vec<_>>().join(" ");
            if !chu.chars().any(|c| c.is_alphanumeric()) {
                continue;
            }
            let r = l.bounds();
            ra.push(DongHien { hop: [((r.x0 - k.x0) / w).clamp(0.0, 1.0), ((r.y0 - k.y0) / h).clamp(0.0, 1.0), ((r.x1 - k.x0) / w).clamp(0.0, 1.0), ((r.y1 - k.y0) / h).clamp(0.0, 1.0)], chu });
        }
    }
    Ok(ra)
}

/// Dòng chữ trang `so` (1-based) của `pdf`, hiển thị xoay `goc`. `mo_hinh` = mô hình tiếng Việt đã nạp (nạp lần đầu
/// cần, giữ lại cho trang sau).
pub fn dong_cua_trang(pdf: &Path, so: u32, goc: u16, mo_hinh: &mut Option<MoHinhChu>) -> Result<KetQuaLop, String> {
    let doc = mupdf::pdf::PdfDocument::open(pdf.to_str().ok_or("đường dẫn không hợp lệ")?).map_err(|e| e.to_string())?;
    let trang = doc.load_page(so as i32 - 1).map_err(|e| e.to_string())?;
    let co_san = lop_co_san(&trang)?;
    if !co_san.is_empty() {
        let cua_app = crate::chung::pdf::lop_chu_ocr::la_lop_chu_cua_app(&doc, so as usize - 1);
        return Ok(KetQuaLop::CoSan { dong: co_san.into_iter().map(|d| DongHien { hop: xoay_hop(d.hop, goc), chu: d.chu }).collect(), cua_app });
    }
    // Trang scan: dùng / ghi chung bộ nhớ đọc chữ với quét nền và lệnh Tách (cùng cách đọc, cùng gói)
    if let Some(Some(d)) = crate::chung::pdf::nho_lop_chu::lay(pdf, so as usize, goc, GOI_PDF_2_LOP) {
        return Ok(KetQuaLop::DocMoi(chuan_hoa(d)));
    }
    if !co_goi(GOI_PDF_2_LOP) {
        return Ok(KetQuaLop::CanTaiGoi);
    }
    if crate::chung::pdf::lop_chu_ocr::la_trang_scan(&doc, so as usize - 1)? {
        let d = crate::chung::pdf::lop_chu_ocr::doc_trang_scan_nho(&doc, pdf, so as usize - 1, goc, GOI_PDF_2_LOP)?;
        crate::chung::pdf::nho_lop_chu::luu(pdf, GOI_PDF_2_LOP);
        if let Some(d) = d {
            return Ok(KetQuaLop::DocMoi(chuan_hoa(d)));
        }
    }
    if mo_hinh.is_none() {
        *mo_hinh = Some(nap_goi(GOI_PDF_2_LOP)?);
    }
    let anh = crate::chung::pdf::render::render_rgb(&trang, DPI_DOC)?;
    let (rgb, rong, cao) = xoay_anh(&anh.du_lieu, anh.rong, anh.cao, goc);
    let dong = mo_hinh.as_mut().map(|m| m.doc_ca_trang(&rgb, rong, cao)).transpose()?.unwrap_or_default();
    let (w, h) = (rong as f32, cao as f32);
    Ok(KetQuaLop::DocMoi(dong.into_iter().map(|d| DongHien { hop: [d.hop[0] / w, d.hop[1] / h, d.hop[2] / w, d.hop[3] / h], chu: d.chu }).collect()))
}

/// Kết quả đọc (điểm ảnh của ảnh đúng chiều hiển thị) → dòng hiển thị chuẩn hoá 0..1.
fn chuan_hoa(d: crate::chung::pdf::lop_chu_ocr::DocTrang) -> Vec<DongHien> {
    let (w, h) = (d.anh_px.0.max(1.0), d.anh_px.1.max(1.0));
    d.dong.into_iter().map(|x| DongHien { hop: [x.hop[0] / w, x.hop[1] / h, x.hop[2] / w, x.hop[3] / h], chu: x.chu }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xoay_hop_theo_chieu_kim_khop_ve_xoay() {
        // Hộp ở góc trên-trái trang gốc
        let h = [0.1, 0.2, 0.3, 0.4];
        assert_eq!(xoay_hop(h, 0), h);
        // Xoay phải 90°: góc trên-trái sang góc trên-phải
        let r = xoay_hop(h, 90);
        assert!((r[0] - 0.6).abs() < 1e-6 && (r[1] - 0.1).abs() < 1e-6 && (r[2] - 0.8).abs() < 1e-6 && (r[3] - 0.3).abs() < 1e-6, "{r:?}");
        let r = xoay_hop(h, 180);
        assert!((r[0] - 0.7).abs() < 1e-6 && (r[1] - 0.6).abs() < 1e-6, "{r:?}");
        let r = xoay_hop(h, 270);
        assert!((r[0] - 0.2).abs() < 1e-6 && (r[1] - 0.7).abs() < 1e-6, "{r:?}");
    }

    #[test]
    fn xoay_anh_khop_xoay_hop() {
        // Ảnh 3 × 2, điểm đỏ ở (0, 0) → xoay 90 nằm ở góc trên-phải của ảnh 2 × 3
        let mut rgb = vec![255u8; 3 * 2 * 3];
        rgb[0] = 0;
        let (r, w, h) = xoay_anh(&rgb, 3, 2, 90);
        assert_eq!((w, h), (2, 3));
        assert_eq!(r[(0 * w + 1) * 3], 0);
        let (r, w, _) = xoay_anh(&rgb, 3, 2, 270);
        assert_eq!(r[(2 * w) * 3], 0, "xoay 270: góc dưới-trái");
        let (r, w, h) = xoay_anh(&rgb, 3, 2, 180);
        assert_eq!(r[((h - 1) * w + w - 1) * 3], 0);
    }

    #[test]
    fn trang_co_lop_chu_lay_thang_tu_pdf() {
        let p = std::env::temp_dir().join(format!("dema4_lop_chu_trang_{}.pdf", std::process::id()));
        crate::chung::thu_nghiem::tao_pdf(&p, 2);
        let mut khong = None;
        match dong_cua_trang(&p, 2, 0, &mut khong).unwrap() {
            KetQuaLop::CoSan { dong: d, cua_app } => {
                assert!(!cua_app);
                assert_eq!(d.iter().map(|x| x.chu.as_str()).collect::<Vec<_>>(), ["Trang 2"]);
                assert!(d[0].hop.iter().all(|v| (0.0..=1.0).contains(v)) && d[0].hop[0] < d[0].hop[2]);
            }
            k => panic!("{k:?}"),
        }
        assert!(khong.is_none(), "không nạp mô hình khi đã có lớp chữ");
        let _ = std::fs::remove_file(&p);
    }
}
