//! Ghi ảnh thành trang PDF dùng chung (Xóa ghim, Scan Canon): trang mới phủ kín bằng một ảnh. Ảnh JPEG đưa vào
//! bằng `mupdf::Image::from_bytes` giữ nguyên luồng DCT, không giải nén rồi nén lại.

use super::duyet_anh::Ma6;
use mupdf::pdf::{PdfDocument, PdfObject};

fn loi(e: mupdf::Error) -> String {
    e.to_string()
}

/// Thêm trang mới khổ `rong` × `cao` điểm, phủ kín bằng `anh`, ở vị trí `thu_tu`.
pub fn them_trang_anh(dst: &mut PdfDocument, thu_tu: usize, rong: f32, cao: f32, anh: &mupdf::Image) -> Result<(), String> {
    them_trang_anh_chu(dst, thu_tu, rong, cao, anh, None)
}

/// Như `them_trang_anh`, phủ thêm lớp chữ `chu` = (Form XObject trong `dst`, ma trận Form → trang) lên trên ảnh, cắt
/// theo khổ trang.
pub fn them_trang_anh_chu(dst: &mut PdfDocument, thu_tu: usize, rong: f32, cao: f32, anh: &mupdf::Image, chu: Option<(PdfObject, Ma6)>) -> Result<(), String> {
    let anh_obj = dst.add_image(anh).map_err(loi)?;
    let mut xobject = dst.new_dict().map_err(loi)?;
    xobject.dict_put("Im0", anh_obj).map_err(loi)?;
    let mut lenh = format!("q {rong} 0 0 {cao} 0 0 cm /Im0 Do Q");
    if let Some((form, m)) = chu {
        xobject.dict_put("Fm0", form).map_err(loi)?;
        let [a, b, c, d, e, f] = m.map(|v| format!("{v:.6}"));
        lenh.push_str(&format!("\nq 0 0 {rong} {cao} re W n {a} {b} {c} {d} {e} {f} cm /Fm0 Do Q"));
    }
    let mut tai_nguyen = dst.new_dict().map_err(loi)?;
    tai_nguyen.dict_put("XObject", xobject).map_err(loi)?;
    let noi_dung = dst.add_stream(&mupdf::Buffer::from_bytes(lenh.as_bytes()).map_err(loi)?, None, false).map_err(loi)?;
    let mut khung = dst.new_array().map_err(loi)?;
    for v in [0.0, 0.0, rong, cao] {
        khung.array_push(dst.new_real(v).map_err(loi)?).map_err(loi)?;
    }
    let mut trang = dst.new_dict().map_err(loi)?;
    trang.dict_put("Type", dst.new_name("Page").map_err(loi)?).map_err(loi)?;
    trang.dict_put("MediaBox", khung).map_err(loi)?;
    trang.dict_put("Resources", tai_nguyen).map_err(loi)?;
    trang.dict_put("Contents", noi_dung).map_err(loi)?;
    let obj = dst.add_object(&trang).map_err(loi)?;
    dst.insert_page(thu_tu as i32, &obj).map_err(loi)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn jpeg_xam(rong: u16, cao: u16, muc: u8) -> Vec<u8> {
        let mut ra = Vec::new();
        let bm = jpeg_encoder::Encoder::new(&mut ra, 85);
        // Nhiễu giả ngẫu nhiên để JPEG đủ lớn so với phần khung PDF
        let mut x = muc as u32 + 1;
        let anh: Vec<u8> = (0..rong as usize * cao as usize)
            .map(|_| {
                x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                muc.wrapping_add((x >> 24) as u8)
            })
            .collect();
        bm.encode(&anh, rong, cao, jpeg_encoder::ColorType::Luma).unwrap();
        ra
    }

    #[test]
    fn them_trang_dung_kho_vi_tri_va_giu_nguyen_luong_jpeg() {
        let (a, b) = (jpeg_xam(600, 800, 100), jpeg_xam(800, 600, 50));
        let mut doc = PdfDocument::new();
        // Trang chèn sau xuống đầu: thứ tự trang theo `thu_tu`
        them_trang_anh(&mut doc, 0, 90.0, 120.0, &mupdf::Image::from_bytes(&a).unwrap()).unwrap();
        them_trang_anh(&mut doc, 0, 120.0, 90.0, &mupdf::Image::from_bytes(&b).unwrap()).unwrap();
        let mut ra = Vec::new();
        doc.write_to(&mut ra).unwrap();
        let p = std::env::temp_dir().join(format!("dema4_ghi_anh_{}.pdf", std::process::id()));
        std::fs::write(&p, &ra).unwrap();
        let doc = PdfDocument::open(p.to_str().unwrap()).unwrap();
        assert_eq!(doc.page_count().unwrap(), 2);
        let khung = |i| {
            let k = doc.load_page(i).unwrap().bounds().unwrap();
            (k.x1 - k.x0, k.y1 - k.y0)
        };
        assert_eq!((khung(0), khung(1)), ((120.0, 90.0), (90.0, 120.0)));
        // Luồng DCT còn nguyên: file chỉ lớn hơn tổng JPEG một chút (khung PDF)
        let tong = (a.len() + b.len()) as f64;
        assert!(ra.len() as f64 >= tong && (ra.len() as f64) < tong * 1.02 + 4000.0, "pdf {} / jpeg {}", ra.len(), tong);
        let _ = std::fs::remove_file(&p);
    }
}
