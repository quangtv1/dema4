//! Lớp chữ ẩn từ kết quả đọc chữ (PDF 2 lớp): Form XObject phủ lên trang ảnh, mỗi dòng một đoạn chữ chế độ ẩn
//! (`3 Tr`) đặt khít hộp dòng — trang nhìn không đổi, tìm / chọn / chép được chữ tiếng Việt có dấu.
//!
//! Font: Google Sans Flex (nhúng sẵn trong app, đủ chữ tiếng Việt) thêm vào PDF dạng CID Identity-H kèm ToUnicode
//! (`PdfDocument::add_font`), một lần mỗi file ra. Chữ ghi bằng mã glyph 2 byte; ký tự font không có bị bỏ.

use std::cell::RefCell;
use std::path::Path;

use mupdf::pdf::{PdfDocument, PdfObject, PdfRedactImageMethod, PdfRedactLineArtMethod, PdfRedactOptions, PdfRedactTextMethod};
use mupdf::Font;

use super::duyet_anh::{ap, nghich, nhan, Ma6};
use crate::chung::phan_tich::doc_chu::{DongChu, MoHinhChu};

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
pub const MA_TRAN_DON_VI: Ma6 = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

// ---- Trang scan: nhận diện, đọc chữ, thay lớp chữ ----

/// Ảnh phủ tối thiểu (tỷ lệ khung trang) để coi là trang scan.
const PHU_TOI_THIEU: f64 = 0.9;
/// Chữ nhìn thấy (tỷ lệ điểm ảnh đổi khi gỡ chữ) tối đa của trang scan.
const CHU_THAY_TOI_DA: f64 = 0.02;
/// Độ phân giải kiểm chữ nhìn thấy / đọc chữ; cạnh dài ảnh đọc chữ tối đa (trang khổ lớn hạ dpi).
const DPI_KIEM: f32 = 36.0;
const DPI_DOC: f32 = 200.0;
const CANH_DOC_TOI_DA: f32 = 3300.0;

fn go_chu(doc: &PdfDocument, so: usize) -> Result<(), String> {
    let mut trang = doc.load_pdf_page(so as i32).map_err(loi)?;
    let b = trang.bounds().map_err(loi)?;
    trang.add_redact_annotation(mupdf::Rect::new(b.x0 - 1.0, b.y0 - 1.0, b.x1 + 1.0, b.y1 + 1.0)).map_err(loi)?;
    let chon = PdfRedactOptions { black_boxes: false, image_method: PdfRedactImageMethod::None, line_art: PdfRedactLineArtMethod::None, text: PdfRedactTextMethod::Remove };
    trang.apply_redactions_with_options(chon).map(|_| ()).map_err(loi)
}

/// Tỷ lệ khung `hop` bị ảnh (hình vuông đơn vị qua `ctm`) phủ.
fn ty_le_phu(ctm: Ma6, hop: [f32; 4]) -> f64 {
    let d = [ap(ctm, 0.0, 0.0), ap(ctm, 1.0, 0.0), ap(ctm, 0.0, 1.0), ap(ctm, 1.0, 1.0)];
    let x0 = d.iter().map(|p| p.0).fold(f64::INFINITY, f64::min).max(hop[0] as f64);
    let x1 = d.iter().map(|p| p.0).fold(f64::NEG_INFINITY, f64::max).min(hop[2] as f64);
    let y0 = d.iter().map(|p| p.1).fold(f64::INFINITY, f64::min).max(hop[1] as f64);
    let y1 = d.iter().map(|p| p.1).fold(f64::NEG_INFINITY, f64::max).min(hop[3] as f64);
    let dt = ((hop[2] - hop[0]) as f64 * (hop[3] - hop[1]) as f64).max(1e-9);
    ((x1 - x0).max(0.0) * (y1 - y0).max(0.0) / dt).min(1.0)
}

/// Trang `so` (từ 0) là trang scan: 1 ảnh phủ ≥ 90 % khung trang và chữ nhìn thấy < 2 % diện tích (chữ ẩn của lớp OCR
/// cũ không tính). Trang có chữ: **gỡ chữ trang đó trong `doc`** để so (dùng bản mở riêng).
pub fn la_trang_scan(doc: &PdfDocument, so: usize) -> Result<bool, String> {
    if !co_anh_phu_kin(doc, so)? {
        return Ok(false);
    }
    if !super::lop_chu::co_chu(doc, so) {
        return Ok(true);
    }
    let truoc = super::render::render_rgb(&doc.load_page(so as i32).map_err(loi)?, DPI_KIEM)?;
    go_chu(doc, so)?;
    let sau = super::render::render_rgb(&doc.load_page(so as i32).map_err(loi)?, DPI_KIEM)?;
    if (truoc.rong, truoc.cao) != (sau.rong, sau.cao) {
        return Ok(false);
    }
    let doi = truoc.du_lieu.chunks_exact(3).zip(sau.du_lieu.chunks_exact(3)).filter(|(a, b)| a.iter().zip(b.iter()).any(|(x, y)| x.abs_diff(*y) > 40)).count();
    Ok((doi as f64) < CHU_THAY_TOI_DA * (truoc.rong * truoc.cao) as f64)
}

/// Trang `so` (từ 0) có 1 ảnh phủ ≥ 90 % khung trang — chỉ đọc nội dung trang, không dựng hình.
fn co_anh_phu_kin(doc: &PdfDocument, so: usize) -> Result<bool, String> {
    let obj = doc.find_page(so as i32).map_err(loi)?;
    let hop = super::cat::hop_hien_thi(&obj)?;
    let q = super::duyet_anh::quet_trang(doc, &obj)?;
    Ok(q.anh.iter().map(|l| l.ctm).chain(q.inline.iter().copied()).map(|m| ty_le_phu(m, hop)).fold(0.0, f64::max) >= PHU_TOI_THIEU)
}

/// File có thể có trang scan (trang có ảnh phủ kín) — để quyết dựng lại file thay vì chép nguyên. Chỉ xét ảnh, không
/// dựng hình (nhanh cả với file nghìn trang); trang ảnh phủ kín mà chữ máy nhiều vẫn được giữ nguyên lúc ghi.
pub fn co_trang_scan(pdf: &Path) -> bool {
    let Some(doc) = pdf.to_str().and_then(|p| PdfDocument::open(p).ok()) else { return false };
    let n = doc.page_count().unwrap_or(0).max(0) as usize;
    (0..n).any(|so| co_anh_phu_kin(&doc, so).unwrap_or(false))
}

/// Kết quả đọc chữ 1 trang scan: dòng (điểm ảnh của ảnh đúng chiều hiển thị) + cỡ ảnh đó.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct DocTrang {
    pub dong: Vec<DongChu>,
    pub anh_px: (f32, f32),
}

thread_local! {
    /// Mô hình đọc chữ của luồng (giữ qua các trang, theo mã gói).
    static MO_HINH: RefCell<Option<(String, MoHinhChu)>> = const { RefCell::new(None) };
}

/// Đọc chữ trang `so` (từ 0) của `doc` (bản mở riêng: có thể bị gỡ chữ) nếu là trang scan; `goc` = xoay thêm khi ghi
/// ra; `ma_goi` rỗng = mô hình nhúng. Trang không phải scan, hoặc đã có lớp chữ do app ghi (giữ nguyên) → `None`.
pub fn doc_trang_scan(doc: &PdfDocument, so: usize, goc: u16, ma_goi: &str) -> Result<Option<DocTrang>, String> {
    if la_lop_chu_cua_app(doc, so) || !la_trang_scan(doc, so)? {
        return Ok(None);
    }
    let trang = doc.load_page(so as i32).map_err(loi)?;
    let k = trang.bounds().map_err(loi)?;
    let dpi = DPI_DOC.min(CANH_DOC_TOI_DA * 72.0 / (k.x1 - k.x0).max(k.y1 - k.y0).max(1.0));
    let anh = super::render::render_rgb(&trang, dpi)?;
    let (rgb, rong, cao) = crate::chung::phan_tich::lop_chu_trang::xoay_anh(&anh.du_lieu, anh.rong, anh.cao, goc);
    let dong = MO_HINH.with(|o| -> Result<Vec<DongChu>, String> {
        let mut o = o.borrow_mut();
        if o.as_ref().is_none_or(|(m, _)| m != ma_goi) {
            // Mã rỗng = mô hình nhúng sẵn trong app
            let m = if ma_goi.is_empty() { MoHinhChu::nap()? } else { crate::chung::phan_tich::goi_mo_hinh_chu::nap_goi(ma_goi)? };
            *o = Some((ma_goi.to_string(), m));
        }
        o.as_mut().expect("vừa nạp").1.doc_ca_trang(&rgb, rong, cao)
    })?;
    Ok(Some(DocTrang { dong, anh_px: (rong as f32, cao as f32) }))
}

/// Như `doc_trang_scan`, dùng / ghi bộ nhớ kết quả (`nho_lop_chu`) của file `pdf`: trang đã đọc lần trước (quét nền,
/// hộp Xem lớn, lần tách trước) lấy lại ngay. Lỗi đọc không nhớ.
pub fn doc_trang_scan_nho(doc: &PdfDocument, pdf: &Path, so: usize, goc: u16, ma_goi: &str) -> Result<Option<DocTrang>, String> {
    if let Some(kq) = super::nho_lop_chu::lay(pdf, so + 1, goc, ma_goi) {
        return Ok(kq);
    }
    let kq = doc_trang_scan(doc, so, goc, ma_goi)?;
    super::nho_lop_chu::dat(pdf, so + 1, goc, ma_goi, kq.as_ref());
    Ok(kq)
}

/// Số lệnh Tách đang chạy: > 0 thì quét nền tạm dừng (nhường lõi cho Tách).
pub static SO_TACH_DANG_CHAY: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// Pool quét nền lúc mở app: nửa số lõi (tối đa 8), chừa lõi cho thao tác khác.
pub fn pool_quet_nen() -> &'static rayon::ThreadPool {
    static POOL: std::sync::OnceLock<rayon::ThreadPool> = std::sync::OnceLock::new();
    POOL.get_or_init(|| {
        let n = (std::thread::available_parallelism().map_or(2, |n| n.get()) / 2).clamp(1, 8);
        rayon::ThreadPoolBuilder::new().num_threads(n).thread_name(|i| format!("quet-nen-{i}")).build().expect("tạo luồng quét nền")
    })
}

/// Thay lớp chữ trang `thu_tu` (từ 0) của `dst`: gỡ mọi chữ cũ (giữ ảnh, nét vẽ), phủ lớp chữ ẩn mới từ `kq`.
pub fn thay_lop_chu(dst: &mut PdfDocument, thu_tu: usize, font: &FontLopChu, kq: &DocTrang) -> Result<(), String> {
    if super::lop_chu::co_chu(dst, thu_tu) {
        go_chu(dst, thu_tu)?;
    }
    if kq.dong.is_empty() {
        return Ok(());
    }
    let p = dst.load_pdf_page(thu_tu as i32).map_err(loi)?;
    let b = p.bounds().map_err(loi)?;
    let m = p.ctm().map_err(loi)?;
    let (w, h) = (b.x1 - b.x0, b.y1 - b.y0);
    // Form vẽ theo toạ độ hiển thị (gốc dưới-trái, y lên) → thiết bị (gốc trên-trái khung, y xuống) → người dùng
    let len_thiet_bi: Ma6 = [1.0, 0.0, 0.0, -1.0, b.x0 as f64, (h + b.y0) as f64];
    let ve_nguoi_dung = nghich([m.a, m.b, m.c, m.d, m.e, m.f].map(f64::from)).ok_or("ma trận trang suy biến")?;
    let dat = nhan(len_thiet_bi, ve_nguoi_dung);
    let form = tao_form_ocr(dst, font, &kq.dong, kq.anh_px, (w, h))?;
    let mut trang = dst.find_page(thu_tu as i32).map_err(loi)?;
    let mut res = match trang.get_dict_inheritable("Resources").map_err(loi)? {
        Some(r) => r.copy_dict().map_err(loi)?,
        None => dst.new_dict().map_err(loi)?,
    };
    let mut xo = match res.get_dict("XObject").map_err(loi)? {
        Some(x) => x.copy_dict().map_err(loi)?,
        None => dst.new_dict().map_err(loi)?,
    };
    let ten = (0..).map(|i| format!("{}{i}", String::from_utf8_lossy(TIEN_TO_FORM))).find(|t| xo.get_dict(t.as_str()).ok().flatten().is_none()).expect("tên trống");
    xo.dict_put(ten.as_str(), form).map_err(loi)?;
    res.dict_put("XObject", xo).map_err(loi)?;
    trang.dict_put("Resources", res).map_err(loi)?;
    // Nội dung cũ bọc q … Q (giữ nguyên trạng thái đồ hoạ), lớp chữ vẽ sau cùng
    let luong = |dst: &mut PdfDocument, nd: &str| dst.add_stream(&mupdf::Buffer::from_bytes(nd.as_bytes()).map_err(loi)?, None, false).map_err(loi);
    let mut moi = dst.new_array().map_err(loi)?;
    moi.array_push(luong(dst, "q\n")?).map_err(loi)?;
    if let Some(c) = trang.get_dict("Contents").map_err(loi)? {
        if c.is_array().map_err(loi)? {
            for i in 0..c.len().map_err(loi)? {
                if let Some(x) = c.get_array(i as i32).map_err(loi)? {
                    moi.array_push(x).map_err(loi)?;
                }
            }
        } else {
            moi.array_push(c).map_err(loi)?;
        }
    }
    let [a, bb, c, d, e, f] = dat.map(|v| format!("{v:.6}"));
    moi.array_push(luong(dst, &format!("\nQ\nq {a} {bb} {c} {d} {e} {f} cm /{ten} Do Q\n"))?).map_err(loi)?;
    trang.dict_put("Contents", moi).map_err(loi)
}

/// Tên Form lớp chữ app ghi (`FmOcr0`, `FmOcr1`…) — dấu để nhận trang đã làm PDF 2 lớp bằng app này.
const TIEN_TO_FORM: &[u8] = b"FmOcr";

/// Trang `so` (từ 0) có lớp chữ do app này ghi (Tách với PDF 2 lớp).
pub fn la_lop_chu_cua_app(doc: &PdfDocument, so: usize) -> bool {
    let Some(xo) = doc.find_page(so as i32).ok().and_then(|t| t.get_dict_inheritable("Resources").ok().flatten()).and_then(|r| r.get_dict("XObject").ok().flatten()) else { return false };
    xo.dict_iter().is_ok_and(|mut it| it.any(|m| m.is_ok_and(|(ten, _)| ten.as_name().is_ok_and(|n| n.starts_with(TIEN_TO_FORM)))))
}

/// Pool đọc chữ khi ghi PDF 2 lớp: số lõi trừ 2 (chừa cho giao diện + ghi file), tối đa 8 — mỗi luồng giữ 1 mô hình
/// trong RAM và chạy mô hình 1 luồng (đọc dòng là phần tốn nhất, ~50 ms/dòng, nên chia trang ra nhiều lõi).
pub fn pool_doc_chu() -> &'static rayon::ThreadPool {
    static POOL: std::sync::OnceLock<rayon::ThreadPool> = std::sync::OnceLock::new();
    POOL.get_or_init(|| {
        let n = std::thread::available_parallelism().map_or(2, |n| n.get()).saturating_sub(2).clamp(1, 8);
        rayon::ThreadPoolBuilder::new().num_threads(n).thread_name(|i| format!("doc-chu-{i}")).build().expect("tạo luồng đọc chữ")
    })
}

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

    /// Ảnh trang 1240 × 1754 trắng, dòng mẫu dán ở (200, 300); `goc` = xoay ảnh (trang scan nằm ngang).
    fn anh_trang_scan(goc: u16) -> mupdf::Image {
        let png = include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/chu_dong_thu.png"));
        let dong = image::load_from_memory(png).unwrap().into_rgb8();
        let (rd, cd) = (dong.width() as usize, dong.height() as usize);
        let (rong, cao) = (1240usize, 1754usize);
        let mut rgb = vec![255u8; rong * cao * 3];
        for y in 0..cd {
            let o = ((300 + y) * rong + 200) * 3;
            rgb[o..o + rd * 3].copy_from_slice(&dong.as_raw()[y * rd * 3..(y + 1) * rd * 3]);
        }
        let (rgb, w, h) = crate::chung::phan_tich::lop_chu_trang::xoay_anh(&rgb, rong, cao, goc);
        let xam: Vec<u8> = rgb.chunks_exact(3).map(|p| p[0]).collect();
        let mut ra = Vec::new();
        jpeg_encoder::Encoder::new(&mut ra, 90).encode(&xam, w as u16, h as u16, jpeg_encoder::ColorType::Luma).unwrap();
        mupdf::Image::from_bytes(&ra).unwrap()
    }

    /// Thêm trang chữ máy (Helvetica nhìn thấy, không ảnh) ở cuối `doc`.
    fn them_trang_may(doc: &mut PdfDocument, chu: &str) {
        let mut f = doc.new_dict().unwrap();
        f.dict_put("Type", doc.new_name("Font").unwrap()).unwrap();
        f.dict_put("Subtype", doc.new_name("Type1").unwrap()).unwrap();
        f.dict_put("BaseFont", doc.new_name("Helvetica").unwrap()).unwrap();
        let mut fonts = doc.new_dict().unwrap();
        fonts.dict_put("F1", f).unwrap();
        let mut res = doc.new_dict().unwrap();
        res.dict_put("Font", fonts).unwrap();
        let nd = doc.add_stream(&mupdf::Buffer::from_bytes(format!("BT /F1 24 Tf 72 700 Td ({chu}) Tj ET").as_bytes()).unwrap(), None, false).unwrap();
        let mut khung = doc.new_array().unwrap();
        for v in [0.0, 0.0, 595.0, 842.0] {
            khung.array_push(doc.new_real(v).unwrap()).unwrap();
        }
        let mut t = doc.new_dict().unwrap();
        t.dict_put("Type", doc.new_name("Page").unwrap()).unwrap();
        t.dict_put("MediaBox", khung).unwrap();
        t.dict_put("Resources", res).unwrap();
        t.dict_put("Contents", nd).unwrap();
        let obj = doc.add_object(&t).unwrap();
        let n = doc.page_count().unwrap();
        doc.insert_page(n, &obj).unwrap();
    }

    #[test]
    fn pdf_2_lop_thay_lop_chu_trang_scan_giu_trang_may_va_xoay() {
        let thu = std::env::temp_dir().join(format!("dema4_2lop_{}", std::process::id()));
        std::fs::create_dir_all(&thu).unwrap();
        super::super::nho_lop_chu::dung_thu_muc_thu();
        let nguon = thu.join("vao.pdf");
        let mut doc = PdfDocument::new();
        // Trang 1: scan đứng + lớp chữ OCR cũ "ABC XYZ" (ẩn)
        let font = FontLopChu::them(&mut doc).unwrap();
        let cu = vec![DongChu { hop: [200.0, 300.0, 830.0, 348.0], chu: "ABC XYZ".into() }];
        let form = tao_form_ocr(&mut doc, &font, &cu, (1240.0, 1754.0), (595.0, 842.0)).unwrap();
        super::super::ghi_anh::them_trang_anh_chu(&mut doc, 0, 595.0, 842.0, &anh_trang_scan(0), Some((form, MA_TRAN_DON_VI))).unwrap();
        // Trang 2: chữ máy; trang 3: scan nằm ngang (ảnh xoay trái), ghi ra xoay phải 90° cho đứng
        them_trang_may(&mut doc, "Trang may in");
        super::super::ghi_anh::them_trang_anh_chu(&mut doc, 2, 842.0, 595.0, &anh_trang_scan(270), None).unwrap();
        doc.save(nguon.to_str().unwrap()).unwrap();

        let src = PdfDocument::open(nguon.to_str().unwrap()).unwrap();
        assert!(la_trang_scan(&src, 0).unwrap() && !la_trang_scan(&src, 1).unwrap() && la_trang_scan(&src, 2).unwrap());
        assert!(co_trang_scan(&nguon));

        let ra = thu.join("ra.pdf");
        let (cb, so_doc) = super::super::cat::cat_bang_ghep_2_lop(&nguon, &[(1, 0), (2, 0), (3, 90)], &ra, None, &crate::chung::cau_hinh::CauHinhNen::TAT, "", &|| {}).unwrap();
        assert!(cb.is_empty(), "{cb:?}");
        assert_eq!(so_doc, 2);
        let d = mupdf::Document::open(ra.to_str().unwrap()).unwrap();
        assert_eq!(d.page_count().unwrap(), 3);
        let chu = |i| d.load_page(i).unwrap().to_text_page(mupdf::TextPageFlags::empty()).unwrap().to_text().unwrap();
        let (c1, c2, c3) = (chu(0), chu(1), chu(2));
        assert!(!c1.contains("ABC") && c1.contains("NAM"), "trang 1: {c1}");
        assert!(c2.contains("Trang may in"), "trang 2: {c2}");
        // Tách 2 lớp lại file app đã làm: giữ lớp chữ của app, không đọc lại trang nào
        let ra2 = thu.join("ra2.pdf");
        let (_, so_doc2) = super::super::cat::cat_bang_ghep_2_lop(&ra, &[(1, 0), (2, 0), (3, 0)], &ra2, None, &crate::chung::cau_hinh::CauHinhNen::TAT, "", &|| {}).unwrap();
        assert_eq!(so_doc2, 0);
        let d2 = mupdf::Document::open(ra2.to_str().unwrap()).unwrap();
        assert!(d2.load_page(2).unwrap().to_text_page(mupdf::TextPageFlags::empty()).unwrap().to_text().unwrap().contains("NAM"));
        let pd = PdfDocument::open(ra.to_str().unwrap()).unwrap();
        assert!(la_lop_chu_cua_app(&pd, 0) && !la_lop_chu_cua_app(&pd, 1) && la_lop_chu_cua_app(&pd, 2));
        assert!(!la_lop_chu_cua_app(&src, 0), "lớp chữ cũ (Fm0) không phải của bước Tách 2 lớp");
        assert!(c3.contains("NAM"), "trang 3: {c3}");
        // Trang 3 hiển thị đứng (842 cao) và dòng chữ nằm ngang đúng chỗ dòng trong ảnh (~ x 96..400, y 145..170 điểm)
        let t3 = d.load_page(2).unwrap();
        let k = t3.bounds().unwrap();
        assert!((k.x1 - k.x0 - 595.0).abs() < 1.0 && (k.y1 - k.y0 - 842.0).abs() < 1.0, "{k:?}");
        let l = t3.to_text_page(mupdf::TextPageFlags::empty()).unwrap().blocks().find_map(|b| b.lines().next().map(|l| l.bounds())).unwrap();
        assert!(l.x1 - l.x0 > 3.0 * (l.y1 - l.y0) && l.x0 > 80.0 && l.x0 < 115.0 && l.y0 > 130.0 && l.y1 < 185.0, "{l:?}");
        let _ = std::fs::remove_dir_all(&thu);
    }

}
