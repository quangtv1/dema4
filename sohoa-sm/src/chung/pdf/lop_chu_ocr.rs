//! Lớp chữ ẩn từ kết quả đọc chữ (PDF 2 lớp): Form XObject phủ lên trang ảnh, mỗi dòng một đoạn chữ chế độ ẩn
//! (`3 Tr`) đặt khít hộp dòng — trang nhìn không đổi, tìm / chọn / chép được chữ tiếng Việt có dấu.
//!
//! Font: Google Sans Flex (nhúng sẵn trong app, đủ chữ tiếng Việt) thêm vào PDF dạng CID Identity-H kèm ToUnicode
//! (`PdfDocument::add_font`), một lần mỗi file ra. Chữ ghi bằng mã glyph 2 byte; ký tự font không có bị bỏ.

use mupdf::pdf::{PdfDocument, PdfObject};
use mupdf::Font;

use crate::chung::phan_tich::doc_chu::DongChu;

static FONT_CHU: &[u8] = include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/fonts/GoogleSansFlex-Regular.ttf"));

fn loi(e: mupdf::Error) -> String {
    e.to_string()
}

/// Font lớp chữ của 1 file ra: font MuPDF (đo glyph) + đối tượng font đã thêm vào tài liệu.
pub struct FontLopChu {
    font: Font,
    obj: PdfObject,
}

impl FontLopChu {
    /// Thêm font vào `dst` (gọi 1 lần mỗi tài liệu, dùng lại cho mọi trang).
    pub fn them(dst: &mut PdfDocument) -> Result<Self, String> {
        let font = Font::from_bytes("GoogleSansFlex", FONT_CHU).map_err(loi)?;
        let obj = dst.add_font(&font).map_err(loi)?;
        Ok(Self { font, obj })
    }
}

/// Nội dung Form: mỗi dòng `BT /F0 1 Tf 3 Tr <cỡ> 0 0 <cỡ> x y Tm <giãn> Tz <glyph hex> Tj ET`, toạ độ trang (điểm,
/// gốc dưới-trái). `ti_le` = điểm / điểm ảnh theo 2 chiều; `cao_pt` = chiều cao trang (điểm).
fn noi_dung(font: &Font, dong: &[DongChu], ti_le: (f32, f32), cao_pt: f32) -> String {
    let mut nd = String::new();
    for d in dong {
        let [x0, y0, x1, y1] = d.hop;
        let (w, h) = ((x1 - x0) * ti_le.0, (y1 - y0) * ti_le.1);
        if w <= 0.0 || h <= 0.0 {
            continue;
        }
        let mut hex = String::new();
        let mut rong_1 = 0f32; // bề rộng chuỗi ở cỡ 1
        for c in d.chu.chars() {
            let Ok(g) = font.encode_character(c as i32) else { continue };
            if g <= 0 && c != ' ' {
                continue;
            }
            rong_1 += font.advance_glyph(g).unwrap_or(0.5);
            hex.push_str(&format!("{:04X}", g.clamp(0, 0xFFFF)));
        }
        if hex.is_empty() || rong_1 <= 0.0 {
            continue;
        }
        // Cỡ chữ theo chiều cao hộp, giãn ngang cho đúng bề rộng hộp; đường chân chữ cách đáy hộp ~1/5 chiều cao
        let co = h * 0.8;
        let gian = (100.0 * w / (rong_1 * co)).clamp(1.0, 10_000.0);
        let (x, y) = (x0 * ti_le.0, cao_pt - y1 * ti_le.1 + h * 0.2);
        nd.push_str(&format!("BT /F0 1 Tf 3 Tr {co:.3} 0 0 {co:.3} {x:.3} {y:.3} Tm {gian:.3} Tz <{hex}> Tj ET\n"));
    }
    nd
}

/// Form XObject lớp chữ cho trang `trang_pt` (rộng, cao điểm) phủ ảnh `anh_px` (rộng, cao điểm ảnh) mà `dong` đọc ra.
/// Ma trận đặt Form lên trang là đơn vị (Form dùng thẳng toạ độ trang).
pub fn tao_form_ocr(dst: &mut PdfDocument, font: &FontLopChu, dong: &[DongChu], anh_px: (f32, f32), trang_pt: (f32, f32)) -> Result<PdfObject, String> {
    let ti_le = (trang_pt.0 / anh_px.0.max(1.0), trang_pt.1 / anh_px.1.max(1.0));
    let nd = noi_dung(&font.font, dong, ti_le, trang_pt.1);
    let mut d = dst.new_dict().map_err(loi)?;
    d.dict_put("Type", dst.new_name("XObject").map_err(loi)?).map_err(loi)?;
    d.dict_put("Subtype", dst.new_name("Form").map_err(loi)?).map_err(loi)?;
    let mut khung = dst.new_array().map_err(loi)?;
    for v in [0.0, 0.0, trang_pt.0, trang_pt.1] {
        khung.array_push(dst.new_real(v).map_err(loi)?).map_err(loi)?;
    }
    d.dict_put("BBox", khung).map_err(loi)?;
    let mut fonts = dst.new_dict().map_err(loi)?;
    fonts.dict_put("F0", font.obj.clone()).map_err(loi)?;
    let mut tn = dst.new_dict().map_err(loi)?;
    tn.dict_put("Font", fonts).map_err(loi)?;
    d.dict_put("Resources", tn).map_err(loi)?;
    let buf = mupdf::Buffer::from_bytes(nd.as_bytes()).map_err(loi)?;
    dst.add_stream(&buf, Some(&d), false).map_err(loi)
}

/// Ma trận đơn vị để đặt Form của `tao_form_ocr`.
pub const MA_TRAN_DON_VI: super::duyet_anh::Ma6 = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

#[cfg(test)]
mod tests {
    use super::*;

    fn jpeg_trang(rong: u16, cao: u16) -> Vec<u8> {
        let mut ra = Vec::new();
        jpeg_encoder::Encoder::new(&mut ra, 80).encode(&vec![255u8; rong as usize * cao as usize], rong, cao, jpeg_encoder::ColorType::Luma).unwrap();
        ra
    }

    #[test]
    fn lop_chu_trich_lai_dung_chu_co_dau_va_vi_tri() {
        // Ảnh 1240 × 1754 (A4 150 dpi) lên trang A4 595 × 842 điểm
        let (rpx, cpx) = (1240.0, 1754.0);
        let dong = vec![
            DongChu { hop: [200.0, 100.0, 1040.0, 150.0], chu: "CỘNG HÒA XÃ HỘI CHỦ NGHĨA VIỆT NAM".into() },
            DongChu { hop: [300.0, 170.0, 940.0, 210.0], chu: "Độc lập - Tự do - Hạnh phúc".into() },
        ];
        let mut doc = PdfDocument::new();
        let font = FontLopChu::them(&mut doc).unwrap();
        let form = tao_form_ocr(&mut doc, &font, &dong, (rpx, cpx), (595.0, 842.0)).unwrap();
        let anh = mupdf::Image::from_bytes(&jpeg_trang(1240, 1754)).unwrap();
        super::super::ghi_anh::them_trang_anh_chu(&mut doc, 0, 595.0, 842.0, &anh, Some((form, MA_TRAN_DON_VI))).unwrap();
        let mut ra = Vec::new();
        doc.write_to(&mut ra).unwrap();
        let p = std::env::temp_dir().join(format!("dema4_lop_chu_ocr_{}.pdf", std::process::id()));
        std::fs::write(&p, &ra).unwrap();
        let doc = mupdf::Document::open(p.to_str().unwrap()).unwrap();
        let trang = doc.load_page(0).unwrap();
        let chu = trang.text(Default::default()).unwrap();
        assert!(chu.contains("CỘNG HÒA XÃ HỘI CHỦ NGHĨA VIỆT NAM") && chu.contains("Độc lập - Tự do - Hạnh phúc"), "{chu}");
        // Dòng đầu nằm khít hộp: hộp ảnh 200..1040 × 100..150 px → điểm ≈ 96..504 × 48..72 (gốc trên-trái)
        let tp = trang.to_text_page(mupdf::TextPageFlags::empty()).unwrap();
        let dong_dau = tp.blocks().find_map(|b| b.lines().next().map(|l| l.bounds())).unwrap();
        assert!((dong_dau.x0 - 96.0).abs() < 3.0 && (dong_dau.x1 - 504.0).abs() < 6.0, "{dong_dau:?}");
        assert!(dong_dau.y0 > 40.0 && dong_dau.y1 < 80.0, "{dong_dau:?}");
        let _ = std::fs::remove_file(&p);
    }
}
