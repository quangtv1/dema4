//! Render trang PDF thành ảnh.

use super::anh::Anh;

/// Render trang thành ảnh RGB ở `dpi`.
pub fn render_rgb(trang: &mupdf::Page, dpi: f32) -> Result<Anh, String> {
    let s = dpi / 72.0;
    let pix = trang.to_pixmap(&mupdf::Matrix::new_scale(s, s), &mupdf::Colorspace::device_rgb(), false, false).map_err(|e| e.to_string())?;
    let (rong, cao, n) = (pix.width() as usize, pix.height() as usize, pix.n() as usize);
    let du_lieu = if n == 3 { pix.samples().to_vec() } else { pix.samples().chunks_exact(n).flat_map(|p| [p[0], p[1], p[2]]).collect() };
    Ok(Anh { rong, cao, kenh: 3, du_lieu })
}
