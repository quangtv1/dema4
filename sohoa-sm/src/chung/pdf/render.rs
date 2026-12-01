//! Render trang PDF thành ảnh.

use super::anh::Anh;

/// Render trang thành ảnh RGB ở `dpi` (chỉ nội dung trang, không vẽ chú thích).
pub fn render_rgb(trang: &mupdf::Page, dpi: f32) -> Result<Anh, String> {
    render(trang, dpi, false)
}

/// Như [`render_rgb`] nhưng vẽ cả chú thích và ô biểu mẫu (hình chữ ký số, dấu…), như người xem thấy trong trình đọc PDF.
pub fn render_rgb_kem_chu_thich(trang: &mupdf::Page, dpi: f32) -> Result<Anh, String> {
    render(trang, dpi, true)
}

fn render(trang: &mupdf::Page, dpi: f32, chu_thich: bool) -> Result<Anh, String> {
    let s = dpi / 72.0;
    let pix = trang.to_pixmap(&mupdf::Matrix::new_scale(s, s), &mupdf::Colorspace::device_rgb(), false, chu_thich).map_err(|e| e.to_string())?;
    let (rong, cao, n) = (pix.width() as usize, pix.height() as usize, pix.n() as usize);
    let du_lieu = if n == 3 { pix.samples().to_vec() } else { pix.samples().chunks_exact(n).flat_map(|p| [p[0], p[1], p[2]]).collect() };
    Ok(Anh { rong, cao, kenh: 3, du_lieu })
}
