//! Nén ảnh scan khi chép trang lúc Tách, giữ nguyên số điểm ảnh (dpi).
//!
//! - **Tối ưu không mất** (`toi_uu_khong_mat`): đọc hệ số DCT, mã lại Huffman tối ưu (như `jpegtran -optimize`).
//!   Điểm ảnh giải mã ra giống hệt từng bit; chỉ giữ kết quả khi nhỏ hơn gốc.
//! - **Trang thực chất không màu** (`phan_loai_mau`): trang xám → JPEG xám từ hệ số kênh Y (`sang_xam`, bỏ kênh
//!   màu); trang chữ đen trắng → CCITT G4 (`sang_g4`, nhị phân hoá theo Otsu). Cả hai **có mất** nên mặc định tắt.
//!
//! Chỉ động tới luồng `DCTDecode` đứng một mình; JPX / JBIG2 / Flate… giữ nguyên. Điểm vào của đường xuất:
//! `ap_nen(luong, cfg)` cho một luồng, `ap_nen_tai_lieu(doc, cfg)` cho mọi ảnh của PDF vừa ghép trang.

use super::sua_anh_jpeg as jpeg;
use crate::chung::cau_hinh::CauHinhNen;
use mupdf::pdf::{PdfDocument, PdfObject};
use std::collections::HashSet;

/// Ngưỡng độ lệch màu (thang 0..255) của một khối chroma so với màu giấy (trung vị) để coi là có màu.
const LECH_MAU: f32 = 8.0;
/// Tổng biên độ AC chroma (thang 0..255) của một khối coi là có nét màu mảnh.
const AC_MAU: f32 = 8.0;
/// Số khối chroma có màu tối thiểu để xếp trang vào loại Màu (dấu đỏ / chữ ký xanh chiếm ≥ vài khối).
const SO_KHOI_MAU_TOI_THIEU: usize = 3;
/// Tương phản (nền − nét) tối thiểu để coi là trang chữ đen trắng.
const TUONG_PHAN_DEN_TRANG: f32 = 90.0;
/// Tỉ lệ tối đa khối 8×8 "toàn xám trung gian" (vùng ảnh chụp / bóng đổ phẳng) mà trang vẫn là đen trắng.
const KHOI_XAM_TOI_DA: f32 = 0.005;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoaiMau {
    Mau,
    Xam,
    DenTrang,
}

/// Kết quả phân tích một ảnh JPEG: loại + kênh sáng đã giải mã (chỉ khi trang không màu).
struct PhanTich {
    loai: LoaiMau,
    luma: Option<Vec<u8>>,
}

fn kiem_so_do(ra: &[u8]) -> Result<(), String> {
    if ra.len() > 4 && ra.starts_with(&[0xFF, 0xD8]) && ra.ends_with(&[0xFF, 0xD9]) {
        Ok(())
    } else {
        Err("luồng JPEG sau khi mã lại không hợp lệ".into())
    }
}

/// Mã lại luồng DCT bằng Huffman tối ưu. `Some` chỉ khi nhỏ hơn gốc; không gian màu lạ (RGB lưu thẳng…) → `None`
/// vì libjpeg không ghi lại được dấu hiệu chuyển màu của loại đó.
pub fn toi_uu_khong_mat(dct: &[u8]) -> Result<Option<Vec<u8>>, String> {
    let tt = jpeg::doc_thong_tin(dct)?;
    if !matches!(tt.khong_gian, jpeg::KhongGianJpeg::Xam | jpeg::KhongGianJpeg::YCbCr | jpeg::KhongGianJpeg::Cmyk | jpeg::KhongGianJpeg::Ycck) {
        return Ok(None);
    }
    let ra = jpeg::ghi_lai_toi_uu(dct)?;
    kiem_so_do(&ra)?;
    Ok((ra.len() < dct.len()).then_some(ra))
}

/// JPEG YCbCr → JPEG xám từ hệ số kênh Y (không giải mã điểm ảnh).
pub fn sang_xam(dct: &[u8]) -> Result<Vec<u8>, String> {
    let ra = jpeg::ghi_xam(dct)?;
    kiem_so_do(&ra)?;
    Ok(ra)
}

fn trung_vi(v: &mut [f32]) -> f32 {
    if v.is_empty() {
        return 0.0;
    }
    let giua = v.len() / 2;
    *v.select_nth_unstable_by(giua, |a, b| a.total_cmp(b)).1
}

/// Có khối chroma nào lệch màu giấy không (DC lệch trung vị, hoặc AC chroma đáng kể). YCbCr: thành phần 1, 2.
fn co_mau(dct: &[u8]) -> Result<bool, String> {
    let mut dc: [Vec<f32>; 2] = [Vec::new(), Vec::new()];
    let mut ac: [Vec<f32>; 2] = [Vec::new(), Vec::new()];
    jpeg::duyet_khoi(dct, 1, |tp, he_so, q| {
        let k = (tp - 1).min(1);
        dc[k].push(f32::from(he_so[0]) * f32::from(q[0]) / 8.0);
        ac[k].push((1..64).map(|i| f32::from(he_so[i].unsigned_abs()) * f32::from(q[i])).sum::<f32>() / 8.0);
    })?;
    let mut so_khoi = 0;
    for k in 0..2 {
        let nen = trung_vi(&mut dc[k].clone());
        let n = dc[k].iter().zip(&ac[k]).filter(|(d, a)| (**d - nen).abs() > LECH_MAU || **a > AC_MAU).count();
        so_khoi = so_khoi.max(n);
    }
    Ok(so_khoi >= SO_KHOI_MAU_TOI_THIEU)
}

/// Kênh sáng 8 bit (`rong × cao`) của JPEG xám / YCbCr.
fn giai_ma_luma(dct: &[u8], rong: u32, cao: u32) -> Result<Vec<u8>, String> {
    use zune_core::bytestream::ZCursor;
    use zune_core::colorspace::ColorSpace;
    use zune_core::options::DecoderOptions;
    let tuy_chon = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::Luma);
    let mut gm = zune_jpeg::JpegDecoder::new_with_options(ZCursor::new(dct), tuy_chon);
    let px = gm.decode().map_err(|e| format!("JPEG: {e:?}"))?;
    if px.len() != rong as usize * cao as usize {
        return Err("JPEG: kích thước giải mã không khớp".into());
    }
    Ok(px)
}

/// Ngưỡng Otsu: mức tách hai nhóm điểm tối / sáng với phương sai giữa nhóm lớn nhất. Điểm `< ngưỡng` là nét.
fn nguong_otsu(luma: &[u8]) -> u8 {
    let mut bd = [0u64; 256];
    for &v in luma {
        bd[v as usize] += 1;
    }
    let tong = luma.len() as f64;
    let tong_gt: f64 = bd.iter().enumerate().map(|(i, &n)| i as f64 * n as f64).sum();
    let (mut n0, mut t0, mut tot, mut ng) = (0f64, 0f64, -1f64, 128u8);
    for (t, &so) in bd.iter().enumerate().take(255) {
        n0 += so as f64;
        t0 += t as f64 * so as f64;
        let n1 = tong - n0;
        if n0 == 0.0 || n1 == 0.0 {
            continue;
        }
        let (m0, m1) = (t0 / n0, (tong_gt - t0) / n1);
        let pt = n0 * n1 * (m0 - m1) * (m0 - m1);
        if pt > tot {
            tot = pt;
            ng = (t + 1) as u8;
        }
    }
    ng
}

/// Trang chữ đen trắng: tương phản mạnh giữa nền sáng và nét tối, gần như không có vùng xám trung gian phẳng
/// (ảnh chụp, bóng đổ, dấu mờ). Vùng chuyển tiếp ở mép nét luôn kề điểm sáng hoặc tối nên không tính.
fn la_den_trang(luma: &[u8], rong: usize, cao: usize) -> bool {
    let t = nguong_otsu(luma);
    let (mut n_sang, mut s_sang, mut n_toi, mut s_toi) = (0u64, 0u64, 0u64, 0u64);
    for &v in luma {
        if v >= t {
            n_sang += 1;
            s_sang += u64::from(v);
        } else {
            n_toi += 1;
            s_toi += u64::from(v);
        }
    }
    if n_sang == 0 || n_toi == 0 {
        return false;
    }
    let (nen, net) = (s_sang as f32 / n_sang as f32, s_toi as f32 / n_toi as f32);
    let khoang = nen - net;
    if khoang < TUONG_PHAN_DEN_TRANG || n_toi as f32 / luma.len() as f32 > 0.4 {
        return false;
    }
    let (thap, cao_m) = (net + 0.25 * khoang, nen - 0.25 * khoang);
    let (mut khoi, mut khoi_xam) = (0u32, 0u32);
    for by in 0..cao / 8 {
        for bx in 0..rong / 8 {
            let (mut mn, mut mx) = (255u8, 0u8);
            for y in by * 8..by * 8 + 8 {
                let hang = &luma[y * rong + bx * 8..y * rong + bx * 8 + 8];
                mn = mn.min(*hang.iter().min().unwrap_or(&255));
                mx = mx.max(*hang.iter().max().unwrap_or(&0));
            }
            khoi += 1;
            if f32::from(mn) > thap && f32::from(mx) < cao_m {
                khoi_xam += 1;
            }
        }
    }
    khoi > 0 && khoi_xam as f32 / khoi as f32 <= KHOI_XAM_TOI_DA
}

fn phan_tich(dct: &[u8], tt: &jpeg::ThongTinJpeg) -> Result<PhanTich, String> {
    if tt.khong_gian == jpeg::KhongGianJpeg::YCbCr && tt.so_tp == 3 && co_mau(dct)? {
        return Ok(PhanTich { loai: LoaiMau::Mau, luma: None });
    }
    if !(tt.khong_gian == jpeg::KhongGianJpeg::Xam || tt.khong_gian == jpeg::KhongGianJpeg::YCbCr) {
        return Ok(PhanTich { loai: LoaiMau::Mau, luma: None });
    }
    let luma = giai_ma_luma(dct, tt.rong, tt.cao)?;
    let loai = if la_den_trang(&luma, tt.rong as usize, tt.cao as usize) { LoaiMau::DenTrang } else { LoaiMau::Xam };
    Ok(PhanTich { loai, luma: Some(luma) })
}

/// Nhãn Màu / Xám / Đen trắng của một luồng JPEG (kể cả JPEG không phải YCbCr / xám → `Mau`, không đụng tới).
#[allow(dead_code)] // chưa có màn nào hiện nhãn trên lưới; `ap_nen` dùng `phan_tich` trực tiếp
pub fn phan_loai_mau(dct: &[u8]) -> Result<LoaiMau, String> {
    let tt = jpeg::doc_thong_tin(dct)?;
    Ok(phan_tich(dct, &tt)?.loai)
}

/// Ảnh xám 8 bit → luồng CCITT G4 (nhóm 4, không `EndOfLine`, có EOFB). Điểm `< ngưỡng Otsu` là đen.
/// Giải mã theo PDF với `/K -1 /Columns rong /Rows cao`, `BlackIs1 false`: bit 0 = đen.
pub fn sang_g4(luma: &[u8], rong: usize, cao: usize) -> Result<Vec<u8>, String> {
    if rong == 0 || cao == 0 || rong > usize::from(u16::MAX) || luma.len() != rong * cao {
        return Err("ảnh xám không hợp lệ cho G4".into());
    }
    sang_g4_nguong(luma, rong, cao, nguong_otsu(luma))
}

fn sang_g4_nguong(luma: &[u8], rong: usize, cao: usize, nguong: u8) -> Result<Vec<u8>, String> {
    use fax::{encoder::Encoder, Color, VecWriter};
    let mut mh = Encoder::new(VecWriter::with_capacity(rong * cao / 16));
    for hang in luma.chunks_exact(rong) {
        let diem = hang.iter().map(|&v| if v < nguong { Color::Black } else { Color::White });
        mh.encode_line(diem, rong as u16).unwrap_or_else(|e| match e {});
    }
    Ok(mh.finish().unwrap_or_else(|e| match e {}).finish())
}

// --- Một luồng ảnh ---

/// Kênh màu khai báo trong từ điển ảnh PDF.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KenhPdf {
    Xam,
    Rgb,
    Khac,
}

/// Luồng ảnh PDF cần xét: dữ liệu thô + khai báo trong từ điển.
pub struct LuongAnh<'a> {
    pub du_lieu: &'a [u8],
    pub rong: u32,
    pub cao: u32,
    pub kenh: KenhPdf,
    /// Bộ lọc duy nhất là `DCTDecode`, 8 bit / thành phần, không phải mặt nạ ảnh.
    pub la_dct_8bit: bool,
    /// Có `/Decode`, `/Mask` hoặc `/ImageMask`: đổi kênh / nhị phân hoá sẽ làm sai nghĩa.
    pub co_decode_hoac_mat_na: bool,
}

/// Luồng thay thế.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LuongMoi {
    /// JPEG cùng không gian màu (đã tối ưu).
    Dct(Vec<u8>),
    /// JPEG xám (từ ảnh YCbCr): đổi `/ColorSpace` thành `DeviceGray`.
    DctXam(Vec<u8>),
    /// CCITT G4 1 bit.
    G4(Vec<u8>),
}

impl LuongMoi {
    pub fn so_byte(&self) -> usize {
        match self {
            LuongMoi::Dct(d) | LuongMoi::DctXam(d) | LuongMoi::G4(d) => d.len(),
        }
    }
}

/// Điểm móc của đường xuất: áp cấu hình nén cho một luồng ảnh. `None` = giữ nguyên luồng cũ (cấu hình tắt,
/// không phải DCT, không nhỏ hơn…). Lỗi giải mã / mã hoá trả `Err`; người gọi nên giữ luồng cũ.
pub fn ap_nen(luong: &LuongAnh<'_>, cfg: &CauHinhNen) -> Result<Option<LuongMoi>, String> {
    if cfg.dang_tat() || !luong.la_dct_8bit {
        return Ok(None);
    }
    let tt = jpeg::doc_thong_tin(luong.du_lieu)?;
    if (tt.rong, tt.cao) != (luong.rong, luong.cao) {
        return Ok(None); // khai báo lệch luồng: không đụng
    }
    let khop_kenh = matches!((tt.khong_gian, luong.kenh), (jpeg::KhongGianJpeg::Xam, KenhPdf::Xam) | (jpeg::KhongGianJpeg::YCbCr, KenhPdf::Rgb));
    if cfg.tu_nhan_xam_den_trang && khop_kenh && !luong.co_decode_hoac_mat_na {
        let pt = phan_tich(luong.du_lieu, &tt)?;
        if let (LoaiMau::DenTrang, Some(luma)) = (pt.loai, &pt.luma) {
            let g4 = sang_g4(luma, tt.rong as usize, tt.cao as usize)?;
            if g4.len() < luong.du_lieu.len() {
                return Ok(Some(LuongMoi::G4(g4)));
            }
        }
        if pt.loai != LoaiMau::Mau && tt.khong_gian == jpeg::KhongGianJpeg::YCbCr {
            let xam = sang_xam(luong.du_lieu)?;
            if xam.len() < luong.du_lieu.len() {
                return Ok(Some(LuongMoi::DctXam(xam)));
            }
        }
    }
    if cfg.toi_uu_khong_mat {
        return Ok(toi_uu_khong_mat(luong.du_lieu)?.map(LuongMoi::Dct));
    }
    Ok(None)
}

// --- Cả tài liệu ---

/// Tổng kết một lượt nén.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ThongKeNen {
    /// Số ảnh DCT đã xét.
    pub anh: u32,
    pub toi_uu: u32,
    pub xam: u32,
    pub den_trang: u32,
    pub byte_truoc: u64,
    pub byte_sau: u64,
}

fn ten(v: Option<PdfObject>) -> Option<Vec<u8>> {
    v?.as_name().ok()
}

fn la_dct(bo_loc: Option<PdfObject>) -> bool {
    let Some(b) = bo_loc else { return false };
    let dct = |n: Option<Vec<u8>>| n.is_some_and(|n| n == b"DCTDecode" || n == b"DCT");
    if b.is_array().unwrap_or(false) {
        b.len().ok() == Some(1) && dct(ten(b.get_array(0).ok().flatten()))
    } else {
        dct(b.as_name().ok())
    }
}

fn doc_kenh(cs: Option<PdfObject>) -> KenhPdf {
    let Some(cs) = cs else { return KenhPdf::Khac };
    if let Ok(n) = cs.as_name() {
        return match n.as_slice() {
            b"DeviceGray" | b"G" => KenhPdf::Xam,
            b"DeviceRGB" | b"RGB" => KenhPdf::Rgb,
            _ => KenhPdf::Khac,
        };
    }
    // [/ICCBased luồng] với /N = 1 hoặc 3
    if cs.is_array().unwrap_or(false) && cs.len().ok() == Some(2) && ten(cs.get_array(0).ok().flatten()).as_deref() == Some(b"ICCBased") {
        let n = cs.get_array(1).ok().flatten().and_then(|s| s.get_dict("N").ok().flatten()).and_then(|n| n.as_int().ok());
        return match n {
            Some(1) => KenhPdf::Xam,
            Some(3) => KenhPdf::Rgb,
            _ => KenhPdf::Khac,
        };
    }
    KenhPdf::Khac
}

fn so_nguyen(v: Option<PdfObject>) -> Option<u32> {
    u32::try_from(v?.as_int().ok()?).ok()
}

/// Cập nhật từ điển ảnh cho kiểu luồng mới (bộ lọc, không gian màu…): `(tài liệu, ảnh, rộng, cao)`.
type DoiTuDien = fn(&PdfDocument, &mut PdfObject, u32, u32) -> Result<(), String>;

/// Xử lý một ảnh XObject; `ghi` = ghi luồng mới vào `doc` (false: chỉ thống kê, dùng để ước lượng).
fn xu_ly_anh(doc: &PdfDocument, anh: &mut PdfObject, cfg: &CauHinhNen, ghi: bool, tk: &mut ThongKeNen) -> Result<(), String> {
    let loi = |e: mupdf::Error| e.to_string();
    if ten(anh.get_dict("Subtype").map_err(loi)?).as_deref() != Some(b"Image") || !la_dct(anh.get_dict("Filter").map_err(loi)?) {
        return Ok(());
    }
    let (Some(rong), Some(cao)) = (so_nguyen(anh.get_dict("Width").map_err(loi)?), so_nguyen(anh.get_dict("Height").map_err(loi)?)) else {
        return Ok(());
    };
    let bpc = anh.get_dict("BitsPerComponent").map_err(loi)?.and_then(|v| v.as_int().ok());
    let la_mat_na = anh.get_dict("ImageMask").map_err(loi)?.and_then(|v| v.as_bool().ok()).unwrap_or(false);
    let co_decode_mask = anh.get_dict("Decode").map_err(loi)?.is_some() || anh.get_dict("Mask").map_err(loi)?.is_some();
    let du_lieu = anh.read_raw_stream().map_err(loi)?;
    let luong = LuongAnh {
        du_lieu: &du_lieu,
        rong,
        cao,
        kenh: doc_kenh(anh.get_dict("ColorSpace").map_err(loi)?),
        la_dct_8bit: bpc == Some(8) && !la_mat_na,
        co_decode_hoac_mat_na: co_decode_mask,
    };
    tk.anh += 1;
    tk.byte_truoc += du_lieu.len() as u64;
    // Ảnh hỏng / lạ: giữ nguyên, không làm hỏng cả lần tách
    let moi = ap_nen(&luong, cfg).unwrap_or(None);
    let Some(moi) = moi else {
        tk.byte_sau += du_lieu.len() as u64;
        return Ok(());
    };
    tk.byte_sau += moi.so_byte() as u64;
    match &moi {
        LuongMoi::Dct(_) => tk.toi_uu += 1,
        LuongMoi::DctXam(_) => tk.xam += 1,
        LuongMoi::G4(_) => tk.den_trang += 1,
    }
    if !ghi {
        return Ok(());
    }
    let (byte, doi): (&[u8], Option<DoiTuDien>) = match &moi {
        LuongMoi::Dct(d) => (d, None),
        LuongMoi::DctXam(d) => (d, Some(dat_xam)),
        LuongMoi::G4(d) => (d, Some(dat_g4)),
    };
    if let Some(doi) = doi {
        doi(doc, anh, rong, cao)?;
    }
    let buf = mupdf::Buffer::from_bytes(byte).map_err(loi)?;
    anh.write_raw_stream_buffer(&buf).map_err(loi)
}

fn dat_xam(doc: &PdfDocument, anh: &mut PdfObject, _: u32, _: u32) -> Result<(), String> {
    let loi = |e: mupdf::Error| e.to_string();
    anh.dict_put("ColorSpace", doc.new_name("DeviceGray").map_err(loi)?).map_err(loi)?;
    anh.dict_delete("DecodeParms").map_err(loi)
}

fn dat_g4(doc: &PdfDocument, anh: &mut PdfObject, rong: u32, cao: u32) -> Result<(), String> {
    let loi = |e: mupdf::Error| e.to_string();
    let mut tham_so = doc.new_dict().map_err(loi)?;
    tham_so.dict_put("K", doc.new_int(-1).map_err(loi)?).map_err(loi)?;
    tham_so.dict_put("Columns", doc.new_int(rong as i32).map_err(loi)?).map_err(loi)?;
    tham_so.dict_put("Rows", doc.new_int(cao as i32).map_err(loi)?).map_err(loi)?;
    anh.dict_put("Filter", doc.new_name("CCITTFaxDecode").map_err(loi)?).map_err(loi)?;
    anh.dict_put("DecodeParms", tham_so).map_err(loi)?;
    anh.dict_put("ColorSpace", doc.new_name("DeviceGray").map_err(loi)?).map_err(loi)?;
    anh.dict_put("BitsPerComponent", doc.new_int(1).map_err(loi)?).map_err(loi)
}

fn duyet_anh_trang(doc: &PdfDocument, trang: &PdfObject, cfg: &CauHinhNen, ghi: bool, da_xu_ly: &mut HashSet<i32>, tk: &mut ThongKeNen) -> Result<(), String> {
    let loi = |e: mupdf::Error| e.to_string();
    let Some(tai_nguyen) = trang.get_dict_inheritable("Resources").map_err(loi)? else { return Ok(()) };
    let Some(xobject) = tai_nguyen.get_dict("XObject").map_err(loi)? else { return Ok(()) };
    if !xobject.is_dict().map_err(loi)? {
        return Ok(());
    }
    for cap in xobject.dict_iter().map_err(loi)? {
        let (_, mut anh) = cap.map_err(loi)?;
        // Ảnh dùng chung nhiều trang (bảng ghép) chỉ xử lý một lần; không có số đối tượng (trực tiếp) thì bỏ qua
        if !anh.is_indirect().map_err(loi)? || !da_xu_ly.insert(anh.as_indirect().map_err(loi)?) {
            continue;
        }
        xu_ly_anh(doc, &mut anh, cfg, ghi, tk)?;
    }
    Ok(())
}

/// Điểm móc của đường xuất: áp cấu hình nén cho mọi ảnh XObject trực tiếp của các trang trong `doc` (đã ghép
/// xong). Đặt **sau** bước sửa ảnh theo trang (nếu có) và trước khi lưu. Cấu hình tắt → không làm gì.
pub fn ap_nen_tai_lieu(doc: &mut PdfDocument, cfg: &CauHinhNen) -> Result<ThongKeNen, String> {
    let mut tk = ThongKeNen::default();
    if cfg.dang_tat() {
        return Ok(tk);
    }
    let so_trang = doc.page_count().map_err(|e| e.to_string())?;
    let mut da = HashSet::new();
    for i in 0..so_trang {
        let trang = doc.find_page(i).map_err(|e| e.to_string())?;
        duyet_anh_trang(doc, &trang, cfg, true, &mut da, &mut tk)?;
    }
    Ok(tk)
}

/// Ước lượng dung lượng ảnh trước / sau nén cho các trang `trang` (1-based) của `doc` mà không ghi gì.
#[allow(dead_code)] // chờ nối vào thanh trạng thái / hộp xác nhận Tách
pub fn uoc_luong(doc: &PdfDocument, trang: &[usize], cfg: &CauHinhNen) -> Result<ThongKeNen, String> {
    let mut tk = ThongKeNen::default();
    if cfg.dang_tat() {
        return Ok(tk);
    }
    let mut da = HashSet::new();
    for &so in trang {
        let t = doc.find_page(so as i32 - 1).map_err(|e| e.to_string())?;
        duyet_anh_trang(doc, &t, cfg, false, &mut da, &mut tk)?;
    }
    Ok(tk)
}

#[cfg(test)]
mod tests;
