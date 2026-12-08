//! Xoá vùng trên trang scan bằng cách **sửa thẳng luồng ảnh** của trang (không vẽ chồng, không raster cả trang).
//!
//! `sua_trang_vung` (tất định: cùng đầu vào → cùng byte) duyệt nội dung trang lấy mọi ảnh + CTM, đổi vùng xoá (tỉ lệ
//! trang như MuPDF hiển thị) sang điểm ảnh của từng ảnh bằng nghịch đảo CTM rồi:
//! - JPEG (`DCTDecode` đơn): chỉ khối chạm vùng được giải mã / tô / mã lại bằng bảng lượng tử gốc (`sua_anh_jpeg`);
//! - ảnh 1 bit (CCITT, JBIG2, Flate 1 bit, ImageMask): tô "trắng" theo `/Decode` rồi mã CCITT G4;
//! - ảnh 8 bit xám / RGB / CMYK không phải JPEG: tô rồi nén lại Flate;
//! - JPX, ảnh inline, định dạng lạ: không sửa, trả lý do để báo người dùng.
//!
//! `ap_vao_trang` thay luồng mới vào trang đã ghép của PDF đích theo kiểu chép-khi-sửa: không đụng đối tượng dùng chung
//! với trang khác (Resources / XObject / Form được sao riêng cho trang này).
//!
//! Màu phủ nằm trong miền thành phần gốc của ảnh (không qua RGB): Y/Cb/Cr, xám, RGB, CMYK như lưu trong luồng, đã tính
//! `/Decode`. Màu giấy = trung vị thành phần ở dải giữa-phải của ảnh (cùng dải với `mau_nen` của Xóa ghim); "nền trắng"
//! = trắng của miền đó.

use super::duyet_anh::{ap, nghich, nhan, quet_trang, LanVe, Ma6};
use super::ma_anh::{ma_flate, ma_g4, COT_G4_TOI_DA};
use super::sua_anh_jpeg::{phan_tich_jpeg, sua_jpeg, KhongGianJpeg, VungDiem};
use mupdf::pdf::{PdfDocument, PdfObject};
use std::collections::HashMap;

fn loi(e: mupdf::Error) -> String {
    e.to_string()
}

/// Mặt nạ vẽ sẵn trên lưới `rong × cao` phủ cả trang (tỉ lệ trang → ô lưới); chỉ giữ khung `[x1, x2) × [y1, y2)` có dữ liệu.
#[derive(Clone, Debug, PartialEq)]
pub struct MatNaTiLe {
    pub rong: u32,
    pub cao: u32,
    pub x1: u32,
    pub y1: u32,
    pub x2: u32,
    pub y2: u32,
    /// `(x2 - x1) * (y2 - y1)` byte, khác 0 = trong hình.
    pub du_lieu: Vec<u8>,
}

impl MatNaTiLe {
    fn chua(&self, rx: f64, ry: f64) -> bool {
        if !(0.0..1.0).contains(&rx) || !(0.0..1.0).contains(&ry) {
            return false;
        }
        let (cx, cy) = ((rx * f64::from(self.rong)) as u32, (ry * f64::from(self.cao)) as u32);
        cx >= self.x1 && cx < self.x2 && cy >= self.y1 && cy < self.y2 && self.du_lieu[(cy - self.y1) as usize * (self.x2 - self.x1) as usize + (cx - self.x1) as usize] != 0
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum HinhVung {
    /// Đúng `khung`.
    ChuNhat,
    MatNa(MatNaTiLe),
}

/// 1 vùng xoá trên 1 trang, toạ độ tỉ lệ trang (gốc trên-trái, y xuống) như MuPDF hiển thị.
#[derive(Clone, Debug, PartialEq)]
pub struct VungTrang {
    /// `[x0, y0, x1, y1]` bao của vùng.
    pub khung: [f64; 4],
    pub hinh: HinhVung,
    /// Phủ trắng thay vì màu giấy đo được.
    pub nen_trang: bool,
    /// Vùng không được xoá (đã cộng lề an toàn), `[x0, y0, x1, y1]`.
    pub chan: Vec<[f64; 4]>,
}

impl VungTrang {
    fn chua(&self, rx: f64, ry: f64) -> bool {
        let k = self.khung;
        if !(rx >= k[0] && rx < k[2] && ry >= k[1] && ry < k[3]) {
            return false;
        }
        if let HinhVung::MatNa(m) = &self.hinh {
            if !m.chua(rx, ry) {
                return false;
            }
        }
        !self.chan.iter().any(|c| rx >= c[0] && rx <= c[2] && ry >= c[1] && ry <= c[3])
    }
}

/// Vì sao 1 vùng xoá không (hoặc không hết) thực hiện được trên trang.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LyDoKhong {
    /// Ảnh nhúng thẳng trong nội dung trang (`BI … EI`).
    AnhInline,
    /// Ảnh JPEG 2000 (`JPXDecode`): không có bộ mã.
    Jpx,
    /// Định dạng ảnh chưa hỗ trợ (mô tả ngắn).
    KhongHoTro(String),
    /// Vùng xoá không chạm ảnh nào (trang vector / vùng ngoài ảnh).
    KhongCoAnh,
    /// Nội dung trang quá lớn / quá nhiều lệnh vẽ: chỉ duyệt được một phần.
    NoiDungQuaLon,
    /// Lỗi khi sửa ảnh.
    Loi(String),
}

impl std::fmt::Display for LyDoKhong {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LyDoKhong::AnhInline => write!(f, "ảnh nhúng trực tiếp trong nội dung trang (inline)"),
            LyDoKhong::Jpx => write!(f, "ảnh JPEG 2000 (JPX)"),
            LyDoKhong::KhongHoTro(s) => write!(f, "ảnh định dạng chưa hỗ trợ ({s})"),
            LyDoKhong::KhongCoAnh => write!(f, "vùng xoá không chạm ảnh nào của trang"),
            LyDoKhong::NoiDungQuaLon => write!(f, "nội dung trang quá lớn, chỉ duyệt được một phần"),
            LyDoKhong::Loi(s) => write!(f, "lỗi khi sửa ảnh: {s}"),
        }
    }
}

/// Bộ lọc của luồng ảnh mới.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BoLoc {
    /// JPEG: giữ `/Filter` và `/DecodeParms` của ảnh gốc.
    Giu,
    /// CCITT G4 (`K -1`).
    G4 { cot: u32, hang: u32 },
    /// Flate; `predictor` = số thành phần mỗi điểm khi dùng PNG predictor.
    Flate { cot: u32, predictor: Option<u32> },
}

/// Luồng ảnh mới thay cho ảnh ở `duong` (tên XObject từng tầng: trang → Form → ảnh).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LuongMoi {
    pub duong: Vec<Vec<u8>>,
    pub luong: Vec<u8>,
    pub bo_loc: BoLoc,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KetQuaTrang {
    pub luong: Vec<LuongMoi>,
    pub khong_sua: Vec<LyDoKhong>,
}

impl KetQuaTrang {
    fn bao(&mut self, l: LyDoKhong) {
        if !self.khong_sua.contains(&l) {
            self.khong_sua.push(l);
        }
    }
}

/// Khung hiển thị gốc của trang + `/Rotate` → (hộp trang, góc).
fn hop_va_goc(trang: &PdfObject) -> Result<([f32; 4], i32), String> {
    Ok((super::cat::hop_hien_thi(trang)?, super::cat::goc_nguon(trang)?))
}

/// Kích thước trang như MuPDF hiển thị (điểm, đã xoay theo `/Rotate` của nguồn), chưa nhân `UserUnit`.
pub fn kich_thuoc_hien_thi(doc: &PdfDocument, so: usize) -> Result<(f64, f64), String> {
    let trang = doc.find_page(so as i32 - 1).map_err(loi)?;
    let (h, goc) = hop_va_goc(&trang)?;
    let (w, c) = (f64::from(h[2] - h[0]), f64::from(h[3] - h[1]));
    Ok(if goc % 180 == 90 { (c, w) } else { (w, c) })
}

/// Toạ độ người dùng PDF → tỉ lệ trang hiển thị (gốc trên-trái, y xuống).
fn ma_tran_ti_le(hop: [f32; 4], goc: i32) -> Ma6 {
    let (x0, y1) = (f64::from(hop[0]), f64::from(hop[3]));
    let (bw, bh) = (f64::from(hop[2] - hop[0]), f64::from(hop[3] - hop[1]));
    match goc.rem_euclid(360) {
        90 => [0.0, 1.0 / bw, 1.0 / bh, 0.0, 1.0 - y1 / bh, -x0 / bw],
        180 => [-1.0 / bw, 0.0, 0.0, 1.0 / bh, 1.0 + x0 / bw, 1.0 - y1 / bh],
        270 => [0.0, -1.0 / bw, -1.0 / bh, 0.0, y1 / bh, 1.0 + x0 / bw],
        _ => [1.0 / bw, 0.0, 0.0, -1.0 / bh, -x0 / bw, y1 / bh],
    }
}

/// Điểm ảnh (chỉ số cột, hàng; tâm điểm) → toạ độ đơn vị của ảnh (`[0,1]²`, y hướng lên).
fn diem_sang_don_vi(rong: u32, cao: u32) -> Ma6 {
    let (w, h) = (f64::from(rong), f64::from(cao));
    [1.0 / w, 0.0, 0.0, -1.0 / h, 0.5 / w, 1.0 - 0.5 / h]
}

fn bao_hop_anh(m: Ma6, k: [f64; 4]) -> [f64; 4] {
    let mut b = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    for (x, y) in [(k[0], k[1]), (k[2], k[1]), (k[0], k[3]), (k[2], k[3])] {
        let (u, v) = ap(m, x, y);
        b = [b[0].min(u), b[1].min(v), b[2].max(u), b[3].max(v)];
    }
    b
}

fn giao_khung(a: [f64; 4], b: [f64; 4]) -> bool {
    a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3]
}

// ---- Đặc tả ảnh ----

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Mien {
    Xam,
    Rgb,
    Cmyk,
}

impl Mien {
    fn kenh(self) -> usize {
        match self {
            Mien::Xam => 1,
            Mien::Rgb => 3,
            Mien::Cmyk => 4,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum KieuAnh {
    Dct,
    /// Mẫu 1 bit: `la_mask` = `ImageMask`.
    MotBit,
    Mau8,
}

struct DacTa {
    rong: u32,
    cao: u32,
    kieu: KieuAnh,
    mien: Option<Mien>,
    decode: Vec<f32>,
    /// Ảnh Indexed: chỉ số bảng màu của màu gần trắng nhất (ảnh coi như 1 thành phần = chỉ số).
    chi_so_trang: Option<u8>,
}

impl DacTa {
    /// Mẫu "trắng" theo từng thành phần (8 bit); thành phần đảo theo `/Decode`.
    fn trang_8_bit(&self, mien: Mien) -> Vec<u8> {
        if let Some(i) = self.chi_so_trang {
            return vec![i];
        }
        (0..mien.kenh())
            .map(|i| {
                let dao = self.decode.len() == 2 * mien.kenh() && self.decode[2 * i] > self.decode[2 * i + 1];
                match (mien, dao) {
                    (Mien::Cmyk, d) => 255 * u8::from(d),
                    (_, d) => 255 * u8::from(!d),
                }
            })
            .collect()
    }

    /// Bit mẫu của "trắng" / "không vẽ" ở ảnh 1 bit.
    fn bit_trang(&self) -> u8 {
        let dao = self.decode.len() == 2 && self.decode[0] > self.decode[1];
        match self.chi_so_trang {
            Some(i) => i & 1 ^ u8::from(dao),
            None => u8::from(!dao),
        }
    }
}

fn ten_loc(o: &PdfObject) -> Result<Vec<Vec<u8>>, String> {
    let Some(f) = o.get_dict("Filter").map_err(loi)? else { return Ok(Vec::new()) };
    if f.is_name().map_err(loi)? {
        return Ok(vec![f.as_name().map_err(loi)?]);
    }
    let mut ra = Vec::new();
    if f.is_array().map_err(loi)? {
        for i in 0..f.len().map_err(loi)? {
            if let Some(x) = f.get_array(i as i32).map_err(loi)? {
                ra.push(x.as_name().map_err(loi)?);
            }
        }
    }
    Ok(ra)
}

fn mien_theo_ten(ten: &[u8]) -> Option<Mien> {
    match ten {
        b"DeviceGray" | b"G" | b"CalGray" => Some(Mien::Xam),
        b"DeviceRGB" | b"RGB" | b"CalRGB" => Some(Mien::Rgb),
        b"DeviceCMYK" | b"CMYK" => Some(Mien::Cmyk),
        _ => None,
    }
}

fn mien_mau(cs: &PdfObject) -> Result<Option<Mien>, String> {
    if cs.is_name().map_err(loi)? {
        return Ok(mien_theo_ten(&cs.as_name().map_err(loi)?));
    }
    if cs.is_array().map_err(loi)? && cs.len().map_err(loi)? >= 1 {
        let Some(dau) = cs.get_array(0).map_err(loi)? else { return Ok(None) };
        let ten = dau.as_name().map_err(loi)?;
        if ten == b"ICCBased" {
            let n = cs.get_array(1).map_err(loi)?.and_then(|s| s.get_dict("N").ok().flatten()).and_then(|n| n.as_int().ok());
            return Ok(match n {
                Some(1) => Some(Mien::Xam),
                Some(3) => Some(Mien::Rgb),
                Some(4) => Some(Mien::Cmyk),
                _ => None,
            });
        }
        return Ok(mien_theo_ten(&ten));
    }
    Ok(None)
}

/// Ảnh Indexed: (miền màu nền, chỉ số bảng màu gần trắng nhất). `None` = không phải Indexed / bảng lạ. Chỉ xét chỉ số
/// pixel có thể đạt tới (`2^bpc - 1`): mục bảng màu ngoài dải đó không bao giờ xuất hiện trong ảnh.
fn doc_indexed(cs: &PdfObject, bpc: i32) -> Result<Option<(Mien, u8)>, String> {
    if !cs.is_array().map_err(loi)? || cs.len().map_err(loi)? < 4 {
        return Ok(None);
    }
    let Some(dau) = cs.get_array(0).map_err(loi)? else { return Ok(None) };
    if !matches!(dau.as_name().map_err(loi)?.as_slice(), b"Indexed" | b"I") {
        return Ok(None);
    }
    let Some(nen) = cs.get_array(1).map_err(loi)? else { return Ok(None) };
    let Some(mien) = mien_mau(&nen)? else { return Ok(None) };
    let hival = cs.get_array(2).map_err(loi)?.and_then(|h| h.as_int().ok()).unwrap_or(-1);
    let Some(bang) = cs.get_array(3).map_err(loi)? else { return Ok(None) };
    let bang = if bang.is_stream().map_err(loi)? { bang.read_stream().map_err(loi)? } else { bang.as_bytes().map_err(loi)? };
    let k = mien.kenh();
    if !(0..=255).contains(&hival) || bang.len() < (hival as usize + 1) * k {
        return Ok(None);
    }
    // Khoảng cách tới trắng: xám / RGB = 255 - thành phần; CMYK = lượng mực
    let xa = |m: &[u8]| -> u32 { m.iter().map(|&c| { let d = if mien == Mien::Cmyk { u32::from(c) } else { 255 - u32::from(c) }; d * d }).sum() };
    let tran = if (1..8).contains(&bpc) { (1usize << bpc) - 1 } else { 255 };
    let tot = (0..=(hival as usize).min(tran)).min_by_key(|&i| (xa(&bang[i * k..(i + 1) * k]), i)).unwrap_or(0);
    Ok(Some((mien, tot as u8)))
}

fn doc_anh(o: &PdfObject) -> Result<DacTa, LyDoKhong> {
    let e = |e: mupdf::Error| LyDoKhong::Loi(e.to_string());
    let so = |k: &str| -> Result<Option<i32>, LyDoKhong> { Ok(o.get_dict(k).map_err(e)?.and_then(|v| v.as_int().ok())) };
    let (Some(rong), Some(cao)) = (so("Width")?, so("Height")?) else { return Err(LyDoKhong::KhongHoTro("thiếu Width/Height".into())) };
    if rong <= 0 || cao <= 0 || i64::from(rong) * i64::from(cao) > 1 << 29 {
        return Err(LyDoKhong::KhongHoTro(format!("kích thước {rong}×{cao}")));
    }
    let (rong, cao) = (rong as u32, cao as u32);
    let la_mask = o.get_dict("ImageMask").map_err(e)?.and_then(|v| v.as_bool().ok()).unwrap_or(false);
    let bpc = if la_mask { 1 } else { so("BitsPerComponent")?.unwrap_or(0) };
    let loc = ten_loc(o).map_err(LyDoKhong::Loi)?;
    let decode: Vec<f32> = match o.get_dict("Decode").map_err(e)? {
        Some(d) if d.is_array().map_err(e)? => (0..d.len().map_err(e)?).filter_map(|i| d.get_array(i as i32).ok().flatten().and_then(|x| x.as_float().ok())).collect(),
        _ => Vec::new(),
    };
    let (mut mien, mut chi_so_trang) = (None, None);
    if let Some(cs) = o.get_dict("ColorSpace").map_err(e)? {
        match doc_indexed(&cs, bpc).map_err(LyDoKhong::Loi)? {
            Some((_, i)) => (mien, chi_so_trang) = (Some(Mien::Xam), Some(i)),
            None => mien = mien_mau(&cs).map_err(LyDoKhong::Loi)?,
        }
    }
    if loc.iter().any(|l| l == b"JPXDecode") {
        return Err(LyDoKhong::Jpx);
    }
    let moi = |kieu| Ok(DacTa { rong, cao, kieu, mien, decode: decode.clone(), chi_so_trang });
    let dct = |l: &[u8]| l == b"DCTDecode" || l == b"DCT";
    if loc.iter().any(|l| dct(l)) {
        if loc.len() != 1 {
            return Err(LyDoKhong::KhongHoTro("DCT trong chuỗi bộ lọc".into()));
        }
        if la_mask || mien.is_none() || chi_so_trang.is_some() {
            return Err(LyDoKhong::KhongHoTro("JPEG không phải xám / RGB / CMYK".into()));
        }
        return moi(KieuAnh::Dct);
    }
    if bpc == 1 {
        if !la_mask && mien != Some(Mien::Xam) {
            return Err(LyDoKhong::KhongHoTro("ảnh 1 bit không phải xám / mặt nạ".into()));
        }
        return moi(KieuAnh::MotBit);
    }
    if bpc == 8 && mien.is_some() {
        if chi_so_trang.is_some() && !decode.is_empty() {
            return Err(LyDoKhong::KhongHoTro("ảnh Indexed có /Decode".into()));
        }
        return moi(KieuAnh::Mau8);
    }
    Err(LyDoKhong::KhongHoTro(format!("{bpc} bit / thành phần, không gian màu lạ")))
}

// ---- Mặt nạ điểm ảnh ----

/// Nhãn từng điểm trong khung `[x0, x1) × [y0, y1)` của ảnh: 0 không xoá, 1 phủ màu giấy, 2 phủ trắng.
struct MatNaAnh {
    x0: u32,
    y0: u32,
    x1: u32,
    y1: u32,
    nhan: Vec<u8>,
}

impl MatNaAnh {
    fn lay(&self, x: u32, y: u32) -> u8 {
        if x < self.x0 || x >= self.x1 || y < self.y0 || y >= self.y1 {
            return 0;
        }
        self.nhan[(y - self.y0) as usize * (self.x1 - self.x0) as usize + (x - self.x0) as usize]
    }

    fn co(&self, k: u8) -> bool {
        self.nhan.contains(&k)
    }

    fn vung(&self) -> VungDiem {
        VungDiem { x0: self.x0, y0: self.y0, x1: self.x1, y1: self.y1 }
    }
}

/// Khung điểm ảnh (nửa mở, đã cắt vào ảnh) chứa khung tỉ lệ `k` qua phép ratio→điểm `nguoc`.
fn khung_diem(nguoc: Ma6, k: [f64; 4], rong: u32, cao: u32) -> Option<[u32; 4]> {
    let b = bao_hop_anh(nguoc, k);
    let ghim = |v: f64, tran: u32| v.clamp(0.0, f64::from(tran)) as u32;
    let r = [ghim((b[0] - 1.0).floor(), rong), ghim((b[1] - 1.0).floor(), cao), ghim((b[2] + 2.0).ceil(), rong), ghim((b[3] + 2.0).ceil(), cao)];
    (r[0] < r[2] && r[1] < r[3]).then_some(r)
}

fn dung_mat_na(rong: u32, cao: u32, vung: &[VungTrang], phep: &[(Ma6, Ma6)]) -> Option<MatNaAnh> {
    let mut bao: Option<[u32; 4]> = None;
    for v in vung {
        for &(_, nguoc) in phep {
            if let Some(k) = khung_diem(nguoc, v.khung, rong, cao) {
                bao = Some(bao.map_or(k, |b| [b[0].min(k[0]), b[1].min(k[1]), b[2].max(k[2]), b[3].max(k[3])]));
            }
        }
    }
    let [x0, y0, x1, y1] = bao?;
    let mut mn = MatNaAnh { x0, y0, x1, y1, nhan: vec![0u8; (x1 - x0) as usize * (y1 - y0) as usize] };
    let rong_khung = (x1 - x0) as usize;
    for v in vung {
        let nhan = if v.nen_trang { 2 } else { 1 };
        for &(thuan, nguoc) in phep {
            let Some([ax0, ay0, ax1, ay1]) = khung_diem(nguoc, v.khung, rong, cao) else { continue };
            for y in ay0..ay1 {
                for x in ax0..ax1 {
                    let (rx, ry) = ap(thuan, f64::from(x), f64::from(y));
                    if v.chua(rx, ry) {
                        mn.nhan[(y - y0) as usize * rong_khung + (x - x0) as usize] = nhan;
                    }
                }
            }
        }
    }
    mn.co(1).then_some(()).or_else(|| mn.co(2).then_some(()))?;
    Some(mn)
}

// ---- Sửa từng loại ảnh ----

struct Moi {
    luong: Vec<u8>,
    bo_loc: BoLoc,
}

/// Trung vị từng thành phần ở dải giữa-phải (dòng 1/3–2/3, cột 1/2–3/4) của mẫu 8 bit `kenh` thành phần.
fn trung_vi_dai(mau: &[u8], rong: u32, cao: u32, kenh: usize, mac_dinh: &[u8]) -> Vec<u8> {
    let (w, h) = (rong as usize, cao as usize);
    let (y1, y2, x1, x2) = (h / 3, 2 * h / 3, w / 2, 3 * w / 4);
    let n = y2.saturating_sub(y1) * x2.saturating_sub(x1);
    if n == 0 {
        return mac_dinh.to_vec();
    }
    let mut dem = vec![[0u32; 256]; kenh];
    for y in y1..y2 {
        for p in mau[(y * w + x1) * kenh..(y * w + x2) * kenh].chunks_exact(kenh) {
            for (c, d) in dem.iter_mut().enumerate() {
                d[p[c] as usize] += 1;
            }
        }
    }
    let thu = |d: &[u32; 256], k: usize| {
        let mut cong = 0usize;
        d.iter()
            .position(|&c| {
                cong += c as usize;
                cong > k
            })
            .unwrap_or(255) as u32
    };
    dem.iter().map(|d| if n % 2 == 1 { thu(d, n / 2) } else { (thu(d, n / 2 - 1) + thu(d, n / 2)) / 2 } as u8).collect()
}

fn sua_dct(muc: &PdfObject, dac: &DacTa, mn: &MatNaAnh) -> Result<Moi, LyDoKhong> {
    let loi_ = |s: String| LyDoKhong::Loi(s);
    let mien = dac.mien.ok_or_else(|| LyDoKhong::KhongHoTro("JPEG thiếu không gian màu".into()))?;
    let raw = muc.read_raw_stream().map_err(|e| loi_(e.to_string()))?;
    let (tt, _) = phan_tich_jpeg(&raw, &vec![0u8; mien.kenh()]).map_err(loi_)?;
    if tt.rong != dac.rong || tt.cao != dac.cao {
        return Err(LyDoKhong::Loi(format!("JPEG {}×{} lệch khai báo {}×{}", tt.rong, tt.cao, dac.rong, dac.cao)));
    }
    if tt.so_tp != mien.kenh() {
        return Err(LyDoKhong::KhongHoTro(format!("JPEG {} thành phần không khớp không gian màu", tt.so_tp)));
    }
    // Trắng theo miền thành phần của luồng
    let trang: Vec<u8> = match (tt.khong_gian, mien) {
        (KhongGianJpeg::YCbCr, Mien::Rgb) => vec![255, 128, 128],
        (KhongGianJpeg::Xam, Mien::Xam) | (KhongGianJpeg::Rgb, Mien::Rgb) | (KhongGianJpeg::Cmyk, Mien::Cmyk) => dac.trang_8_bit(mien),
        (kg, _) => return Err(LyDoKhong::KhongHoTro(format!("JPEG {kg:?}"))),
    };
    let (_, giay) = phan_tich_jpeg(&raw, &trang).map_err(loi_)?;
    let mut cur = raw;
    for (k, mau) in [(1u8, &giay), (2u8, &trang)] {
        if mn.co(k) {
            let (moi, _) = sua_jpeg(&cur, dac.rong, dac.cao, mn.vung(), |x, y| mn.lay(x, y) == k, mau).map_err(loi_)?;
            cur = moi;
        }
    }
    Ok(Moi { luong: cur, bo_loc: BoLoc::Giu })
}

fn doc_mau(muc: &PdfObject, dac: &DacTa, bit: bool) -> Result<Vec<u8>, LyDoKhong> {
    let mau = muc.read_stream().map_err(|e| LyDoKhong::Loi(e.to_string()))?;
    let buoc = if bit { (dac.rong as usize).div_ceil(8) } else { dac.rong as usize * dac.mien.map_or(1, Mien::kenh) };
    let can = buoc * dac.cao as usize;
    if mau.len() < can {
        return Err(LyDoKhong::KhongHoTro(format!("dữ liệu ảnh {} byte, cần {can}", mau.len())));
    }
    let mut mau = mau;
    mau.truncate(can);
    Ok(mau)
}

fn sua_mot_bit(muc: &PdfObject, dac: &DacTa, mn: &MatNaAnh) -> Result<Moi, LyDoKhong> {
    if dac.rong > COT_G4_TOI_DA {
        return Err(LyDoKhong::KhongHoTro(format!("ảnh 1 bit rộng {} điểm", dac.rong)));
    }
    let mut mau = doc_mau(muc, dac, true)?;
    let buoc = (dac.rong as usize).div_ceil(8);
    let trang = dac.bit_trang();
    for y in mn.y0..mn.y1 {
        for x in mn.x0..mn.x1 {
            if mn.lay(x, y) != 0 {
                let (o, m) = (y as usize * buoc + x as usize / 8, 0x80u8 >> (x % 8));
                if trang == 1 {
                    mau[o] |= m;
                } else {
                    mau[o] &= !m;
                }
            }
        }
    }
    let luong = ma_g4(&mau, dac.rong, dac.cao).map_err(LyDoKhong::Loi)?;
    Ok(Moi { luong, bo_loc: BoLoc::G4 { cot: dac.rong, hang: dac.cao } })
}

fn sua_mau_8(muc: &PdfObject, dac: &DacTa, mn: &MatNaAnh) -> Result<Moi, LyDoKhong> {
    let mien = dac.mien.ok_or_else(|| LyDoKhong::KhongHoTro("thiếu không gian màu".into()))?;
    let kenh = mien.kenh();
    let mut mau = doc_mau(muc, dac, false)?;
    let trang = dac.trang_8_bit(mien);
    let giay = trung_vi_dai(&mau, dac.rong, dac.cao, kenh, &trang);
    for y in mn.y0..mn.y1 {
        for x in mn.x0..mn.x1 {
            let k = mn.lay(x, y);
            if k != 0 {
                let o = (y as usize * dac.rong as usize + x as usize) * kenh;
                mau[o..o + kenh].copy_from_slice(if k == 2 { &trang } else { &giay });
            }
        }
    }
    let f = ma_flate(&mau, dac.rong, dac.cao, kenh).map_err(LyDoKhong::Loi)?;
    Ok(Moi { luong: f.du_lieu, bo_loc: BoLoc::Flate { cot: dac.rong, predictor: f.predictor.then_some(kenh as u32) } })
}

/// Sửa trang `so` (1-based) của `doc`: áp các `vung` (đã lọc theo trang, theo thứ tự tạo — vùng sau thắng chỗ chồng)
/// lên mọi ảnh trang chạm vùng. Không đổi `doc`.
pub fn sua_trang_vung(doc: &PdfDocument, so: usize, vung: &[VungTrang]) -> Result<KetQuaTrang, String> {
    let mut kq = KetQuaTrang::default();
    if vung.is_empty() {
        return Ok(kq);
    }
    let trang = doc.find_page(so as i32 - 1).map_err(loi)?;
    let (hop, goc) = hop_va_goc(&trang)?;
    let m_trang = ma_tran_ti_le(hop, goc);
    let quet = quet_trang(doc, &trang)?;
    if quet.bi_cat {
        kq.bao(LyDoKhong::NoiDungQuaLon);
    }
    let chan_vung = |ct: Ma6| {
        let b = bao_hop_anh(nhan(ct, m_trang), [0.0, 0.0, 1.0, 1.0]);
        vung.iter().any(|v| giao_khung(b, v.khung))
    };

    let mut thu_tu: Vec<i32> = Vec::new();
    let mut nhom: HashMap<i32, Vec<&LanVe>> = HashMap::new();
    for l in &quet.anh {
        nhom.entry(l.so_doi_tuong).or_insert_with(|| {
            thu_tu.push(l.so_doi_tuong);
            Vec::new()
        })
        .push(l);
    }
    let mut co_giao = false;
    for khoa in thu_tu {
        let lan = &nhom[&khoa];
        let giao: Vec<&&LanVe> = lan.iter().filter(|l| chan_vung(l.ctm)).collect();
        if giao.is_empty() {
            continue;
        }
        co_giao = true;
        let dac = match doc_anh(&lan[0].anh) {
            Ok(d) => d,
            Err(l) => {
                kq.bao(l);
                continue;
            }
        };
        let don_vi = diem_sang_don_vi(dac.rong, dac.cao);
        let phep: Vec<(Ma6, Ma6)> = giao
            .iter()
            .filter_map(|l| {
                let p = nhan(nhan(don_vi, l.ctm), m_trang);
                Some((p, nghich(p)?))
            })
            .collect();
        let Some(mn) = dung_mat_na(dac.rong, dac.cao, vung, &phep) else { continue };
        let kqa = match dac.kieu {
            KieuAnh::Dct => sua_dct(&lan[0].anh, &dac, &mn),
            KieuAnh::MotBit => sua_mot_bit(&lan[0].anh, &dac, &mn),
            KieuAnh::Mau8 => sua_mau_8(&lan[0].anh, &dac, &mn),
        };
        match kqa {
            Ok(m) => {
                for l in lan {
                    if !kq.luong.iter().any(|x| x.duong == l.duong) {
                        kq.luong.push(LuongMoi { duong: l.duong.clone(), luong: m.luong.clone(), bo_loc: m.bo_loc.clone() });
                    }
                }
            }
            Err(l) => kq.bao(l),
        }
    }
    for ct in &quet.inline {
        if chan_vung(*ct) {
            co_giao = true;
            kq.bao(LyDoKhong::AnhInline);
        }
    }
    if !co_giao {
        kq.bao(LyDoKhong::KhongCoAnh);
    }
    Ok(kq)
}

// ---- Thay luồng vào PDF đích ----

fn buffer(b: &[u8]) -> Result<mupdf::Buffer, String> {
    mupdf::Buffer::from_bytes(b).map_err(loi)
}

/// Ảnh mới trong `dst`: từ dict của `goc` (đã nằm trong `dst`) đổi bộ lọc theo `moi`.
fn tao_anh(dst: &mut PdfDocument, goc: &PdfObject, moi: &LuongMoi) -> Result<PdfObject, String> {
    let mut d = goc.copy_dict().map_err(loi)?;
    match &moi.bo_loc {
        BoLoc::Giu => {}
        BoLoc::G4 { cot, hang } => {
            let mut p = dst.new_dict().map_err(loi)?;
            p.dict_put("K", dst.new_int(-1).map_err(loi)?).map_err(loi)?;
            p.dict_put("Columns", dst.new_int(*cot as i32).map_err(loi)?).map_err(loi)?;
            p.dict_put("Rows", dst.new_int(*hang as i32).map_err(loi)?).map_err(loi)?;
            d.dict_put("Filter", dst.new_name("CCITTFaxDecode").map_err(loi)?).map_err(loi)?;
            d.dict_put("DecodeParms", p).map_err(loi)?;
        }
        BoLoc::Flate { cot, predictor } => {
            d.dict_put("Filter", dst.new_name("FlateDecode").map_err(loi)?).map_err(loi)?;
            match predictor {
                Some(kenh) => {
                    let mut p = dst.new_dict().map_err(loi)?;
                    p.dict_put("Predictor", dst.new_int(15).map_err(loi)?).map_err(loi)?;
                    p.dict_put("Colors", dst.new_int(*kenh as i32).map_err(loi)?).map_err(loi)?;
                    p.dict_put("BitsPerComponent", dst.new_int(8).map_err(loi)?).map_err(loi)?;
                    p.dict_put("Columns", dst.new_int(*cot as i32).map_err(loi)?).map_err(loi)?;
                    d.dict_put("DecodeParms", p).map_err(loi)?;
                }
                None => d.dict_delete("DecodeParms").map_err(loi)?,
            }
        }
    }
    dst.add_stream(&buffer(&moi.luong)?, Some(&d), true).map_err(loi)
}

/// Sao riêng `res` (tài nguyên của 1 tầng) rồi thay các ảnh trong `muc` (đường còn lại, luồng mới).
fn ap_nhom(dst: &mut PdfDocument, res: &mut PdfObject, muc: &[(&[Vec<u8>], &LuongMoi)]) -> Result<(), String> {
    let xo = res.get_dict("XObject").map_err(loi)?.ok_or("tài nguyên không có XObject")?;
    let mut xo_moi = xo.copy_dict().map_err(loi)?;
    let mut da_xu_ly: Vec<&[u8]> = Vec::new();
    for (duong, _) in muc {
        let ten = duong[0].as_slice();
        if da_xu_ly.contains(&ten) {
            continue;
        }
        da_xu_ly.push(ten);
        let ten_str = std::str::from_utf8(ten).map_err(|_| "tên XObject không phải UTF-8")?;
        let nhom: Vec<(&[Vec<u8>], &LuongMoi)> = muc.iter().filter(|(d, _)| d[0] == ten).map(|(d, l)| (&d[..], *l)).collect();
        let goc = xo_moi.get_dict(ten_str).map_err(loi)?.ok_or_else(|| format!("không thấy XObject {ten_str}"))?;
        let moi = if let Some((_, l)) = nhom.iter().find(|(d, _)| d.len() == 1) {
            tao_anh(dst, &goc, l)?
        } else {
            let con: Vec<(&[Vec<u8>], &LuongMoi)> = nhom.iter().map(|(d, l)| (&d[1..], *l)).collect();
            let mut d = goc.copy_dict().map_err(loi)?;
            let mut res_con = match d.get_dict("Resources").map_err(loi)? {
                Some(r) => r.copy_dict().map_err(loi)?,
                None => res.copy_dict().map_err(loi)?,
            };
            ap_nhom(dst, &mut res_con, &con)?;
            d.dict_put("Resources", res_con).map_err(loi)?;
            dst.add_stream(&buffer(&goc.read_raw_stream().map_err(loi)?)?, Some(&d), true).map_err(loi)?
        };
        xo_moi.dict_put(ten_str, moi).map_err(loi)?;
    }
    res.dict_put("XObject", xo_moi).map_err(loi)
}

/// Thay luồng ảnh vào trang `thu_tu` (từ 0) đã ghép vào `dst`. Chép-khi-sửa: `Resources`, `XObject`, Form trên đường tới
/// ảnh được sao riêng cho trang này; ảnh gốc (có thể dùng chung với trang khác) không bị đổi.
pub fn ap_vao_trang(dst: &mut PdfDocument, thu_tu: usize, luong: &[LuongMoi]) -> Result<(), String> {
    if luong.is_empty() {
        return Ok(());
    }
    if luong.iter().any(|l| l.duong.is_empty()) {
        return Err("đường tới ảnh rỗng".into());
    }
    let mut trang = dst.find_page(thu_tu as i32).map_err(loi)?;
    let mut res = match trang.get_dict_inheritable("Resources").map_err(loi)? {
        Some(r) => r.copy_dict().map_err(loi)?,
        None => return Err("trang không có Resources".into()),
    };
    let muc: Vec<(&[Vec<u8>], &LuongMoi)> = luong.iter().map(|l| (&l.duong[..], l)).collect();
    ap_nhom(dst, &mut res, &muc)?;
    trang.dict_put("Resources", res).map_err(loi)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ma_tran_ti_le_khop_hop_moi_cua_cat() {
        // Điểm góc dưới-trái của hộp, theo từng /Rotate, phải rơi đúng góc hiển thị tương ứng
        let hop = [10.0f32, 20.0, 110.0, 220.0];
        let kiem = |goc: i32, x: f64, y: f64| {
            let (rx, ry) = ap(ma_tran_ti_le(hop, goc), x, y);
            ((rx * 1000.0).round() / 1000.0, (ry * 1000.0).round() / 1000.0)
        };
        assert_eq!(kiem(0, 10.0, 20.0), (0.0, 1.0)); // dưới-trái
        assert_eq!(kiem(90, 10.0, 20.0), (0.0, 0.0)); // xoay theo kim 90: dưới-trái lên trên-trái
        assert_eq!(kiem(180, 10.0, 20.0), (1.0, 0.0));
        assert_eq!(kiem(270, 10.0, 20.0), (1.0, 1.0));
        assert_eq!(kiem(90, 110.0, 220.0), (1.0, 1.0));
    }

    #[test]
    fn diem_sang_don_vi_goc_tren_trai_o_tren_trai_cua_vuong() {
        let m = diem_sang_don_vi(4, 2);
        let (u, v) = ap(m, 0.0, 0.0);
        assert!((u - 0.125).abs() < 1e-12 && (v - 0.75).abs() < 1e-12, "{u} {v}");
    }

    #[test]
    fn mat_na_ti_le_chi_nhan_trong_khung() {
        let m = MatNaTiLe { rong: 10, cao: 10, x1: 2, y1: 2, x2: 4, y2: 4, du_lieu: vec![1, 0, 0, 1] };
        assert!(m.chua(0.25, 0.25) && m.chua(0.35, 0.35));
        assert!(!m.chua(0.35, 0.25) && !m.chua(0.05, 0.05) && !m.chua(1.0, 0.3));
    }

    #[test]
    fn vung_tru_vung_bao_ve() {
        let v = VungTrang { khung: [0.0, 0.0, 0.5, 0.5], hinh: HinhVung::ChuNhat, nen_trang: false, chan: vec![[0.2, 0.2, 0.3, 0.3]] };
        assert!(v.chua(0.1, 0.1) && !v.chua(0.25, 0.25) && !v.chua(0.6, 0.1));
    }
}

#[cfg(test)]
mod tests_pdf {
    use super::super::cat::ghep_trang;
    use super::super::pdf_mau::*;
    use super::*;
    use jpeg_encoder::SamplingFactor;

    const W: u32 = 200;
    const H: u32 = 280;
    const VET: [(u32, u32, u32, u32); 1] = [(20, 30, 50, 60)];

    fn chu_nhat(x0: f64, y0: f64, x1: f64, y1: f64) -> VungTrang {
        VungTrang { khung: [x0, y0, x1, y1], hinh: HinhVung::ChuNhat, nen_trang: false, chan: Vec::new() }
    }

    /// Vùng phủ vết (điểm ảnh 20..50 × 30..60 của ảnh 200 × 280) và chừa lề.
    fn vung_vet() -> VungTrang {
        chu_nhat(0.05, 0.08, 0.35, 0.30)
    }

    /// Hộp điểm ảnh (trang 200 × 280 vẽ 72 dpi) của `vung_vet`.
    const HOP_VET: (usize, usize, usize, usize) = (10, 22, 70, 84);

    /// PDF 1 trang: 1 ảnh `Im0` (từ khoá `khoa_anh`, dữ liệu `du_lieu`) vẽ bằng `noi_dung`.
    fn pdf_mot_anh(khoa_anh: &str, du_lieu: &[u8], noi_dung: &str, kho: (u32, u32), xoay: i32) -> Vec<u8> {
        let mut p = TaoPdf::moi();
        let cha = p.cap();
        let anh = p.luong(&format!("/Type /XObject /Subtype /Image {khoa_anh}"), du_lieu);
        let nd = p.luong("", noi_dung.as_bytes());
        let trang = p.them(&format!(
            "<< /Type /Page /Parent {cha} 0 R /MediaBox [0 0 {} {}] /Rotate {xoay} /Resources << /XObject << /Im0 {anh} 0 R >> >> /Contents {nd} 0 R >>",
            kho.0, kho.1
        ));
        p.ket_thuc(cha, &[trang], "")
    }

    fn pdf_trang_day(khoa_anh: &str, du_lieu: &[u8]) -> Vec<u8> {
        pdf_mot_anh(khoa_anh, du_lieu, &format!("q {W} 0 0 {H} 0 0 cm /Im0 Do Q"), (W, H), 0)
    }

    /// Sửa trang `so` của `pdf` rồi ghép vào PDF mới (trang đầu).
    fn sua_va_ghep(pdf: &[u8], so: usize, vung: &[VungTrang]) -> (PdfDocument, KetQuaTrang) {
        let src = PdfDocument::from_bytes(pdf).unwrap();
        let kq = sua_trang_vung(&src, so, vung).unwrap();
        let mut dst = PdfDocument::new();
        let mut ghep = dst.new_graft_map().unwrap();
        ghep_trang(&src, so - 1, &mut dst, &mut ghep, 0, 0).unwrap();
        ap_vao_trang(&mut dst, 0, &kq.luong).unwrap();
        (dst, kq)
    }

    fn kiem_vung_phang(a: &super::super::anh::Anh, hop: (usize, usize, usize, usize), la: impl Fn([u8; 3]) -> bool, ten: &str) {
        for y in hop.1 + 1..hop.3 - 1 {
            for x in hop.0 + 1..hop.2 - 1 {
                assert!(la(diem(a, x, y)), "{ten}: ({x},{y}) = {:?}", diem(a, x, y));
            }
        }
    }

    fn giay(p: [u8; 3]) -> bool {
        p.iter().all(|&c| (230..=240).contains(&c))
    }

    #[test]
    fn flate_xam_xoa_vung_phang_ngoai_vung_giu_nguyen() {
        let pdf = pdf_trang_day(&format!("/Width {W} /Height {H} /ColorSpace /DeviceGray /BitsPerComponent 8"), &anh_xam(W, H, 235, &VET));
        let truoc = ve_trang(&pdf, 1, 72.0);
        assert!(!giay(diem(&truoc, 30, 40)), "vết ghim phải có sẵn");
        let (dst, kq) = sua_va_ghep(&pdf, 1, &[vung_vet()]);
        assert!(kq.khong_sua.is_empty(), "{:?}", kq.khong_sua);
        assert_eq!(kq.luong.len(), 1);
        let sau = ve_trang_doc(&dst, 1, 72.0);
        kiem_vung_phang(&sau, HOP_VET, giay, "flate xám");
        assert_eq!(so_diem_khac_ngoai(&truoc, &sau, (HOP_VET.0, HOP_VET.1, HOP_VET.2 + 1, HOP_VET.3 + 1), 0), 0);
        // Ảnh gốc trong PDF nguồn không đổi (hàm không sửa nguồn)
        assert_eq!(so_diem_khac_ngoai(&truoc, &ve_trang(&pdf, 1, 72.0), (0, 0, 0, 0), 0), 0);
    }

    /// Nguồn Flate có PNG predictor (dạng PDF scan hay gặp): giải nén đúng rồi xoá, vùng ngoài không đổi điểm nào.
    #[test]
    fn flate_nguon_co_png_predictor_xoa_dung() {
        let mau: Vec<u8> = (0..H).flat_map(|y| (0..W).map(move |x| if (20..50).contains(&x) && (30..60).contains(&y) { 40u8 } else { 200 + (x / 8) as u8 })).collect();
        // Bộ lọc PNG Up (loại 2) từng dòng, rồi nén zlib: đúng dạng `/Predictor 15`
        let mut loc = Vec::with_capacity(mau.len() + H as usize);
        let mut dong_truoc = vec![0u8; W as usize];
        for dong in mau.chunks(W as usize) {
            loc.push(2u8);
            loc.extend(dong.iter().zip(&dong_truoc).map(|(a, b)| a.wrapping_sub(*b)));
            dong_truoc = dong.to_vec();
        }
        let du_lieu = miniz_oxide::deflate::compress_to_vec_zlib(&loc, 6);
        let khoa = format!("/Width {W} /Height {H} /ColorSpace /DeviceGray /BitsPerComponent 8 /Filter /FlateDecode /DecodeParms << /Predictor 15 /Colors 1 /BitsPerComponent 8 /Columns {W} >>");
        let pdf = pdf_trang_day(&khoa, &du_lieu);
        let truoc = ve_trang(&pdf, 1, 72.0);
        assert!(diem(&truoc, 30, 40)[0] < 100, "vết ghim phải có sẵn");
        let (dst, kq) = sua_va_ghep(&pdf, 1, &[vung_vet()]);
        assert!(kq.khong_sua.is_empty(), "{:?}", kq.khong_sua);
        assert_eq!(kq.luong.len(), 1);
        let sau = ve_trang_doc(&dst, 1, 72.0);
        for y in HOP_VET.1 + 1..HOP_VET.3 - 1 {
            for x in HOP_VET.0 + 1..HOP_VET.2 - 1 {
                assert!(diem(&sau, x, y)[0] > 150, "vết còn tại ({x},{y})");
            }
        }
        assert_eq!(so_diem_khac_ngoai(&truoc, &sau, (HOP_VET.0, HOP_VET.1, HOP_VET.2 + 1, HOP_VET.3 + 1), 0), 0);
    }

    #[test]
    fn flate_rgb_phu_mau_giay_dung_tung_kenh() {
        let pdf = pdf_trang_day(&format!("/Width {W} /Height {H} /ColorSpace /DeviceRGB /BitsPerComponent 8"), &anh_rgb(W, H, &VET));
        let truoc = ve_trang(&pdf, 1, 72.0);
        let (dst, kq) = sua_va_ghep(&pdf, 1, &[vung_vet()]);
        assert!(kq.khong_sua.is_empty());
        let sau = ve_trang_doc(&dst, 1, 72.0);
        // nền ngả vàng: R > G > B, không bị đổi sang xám
        kiem_vung_phang(&sau, HOP_VET, |p| p[0] > p[1] && p[1] > p[2] && p[0] > 228, "rgb");
        assert_eq!(so_diem_khac_ngoai(&truoc, &sau, (HOP_VET.0, HOP_VET.1, HOP_VET.2 + 1, HOP_VET.3 + 1), 0), 0);
    }

    #[test]
    fn nen_trang_phu_trang_hoan_toan() {
        let pdf = pdf_trang_day(&format!("/Width {W} /Height {H} /ColorSpace /DeviceRGB /BitsPerComponent 8"), &anh_rgb(W, H, &VET));
        let mut v = vung_vet();
        v.nen_trang = true;
        let (dst, _) = sua_va_ghep(&pdf, 1, &[v]);
        kiem_vung_phang(&ve_trang_doc(&dst, 1, 72.0), HOP_VET, |p| p == [255, 255, 255], "nền trắng");
    }

    #[test]
    fn jpeg_xam_va_mau_khoi_cham_moi_doi_dung_luong_khong_vuot() {
        for (ten, jpeg, khoa) in [
            ("xám", jpeg_xam(W, H, 235, &VET, 80), "/ColorSpace /DeviceGray"),
            ("4:2:0", jpeg_rgb(W, H, &VET, 80, SamplingFactor::F_2_2), "/ColorSpace /DeviceRGB"),
            ("4:4:4", jpeg_rgb(W, H, &VET, 80, SamplingFactor::F_1_1), "/ColorSpace /DeviceRGB"),
        ] {
            let pdf = pdf_trang_day(&format!("/Width {W} /Height {H} {khoa} /BitsPerComponent 8 /Filter /DCTDecode"), &jpeg);
            let truoc = ve_trang(&pdf, 1, 72.0);
            let (dst, kq) = sua_va_ghep(&pdf, 1, &[vung_vet()]);
            assert!(kq.khong_sua.is_empty(), "{ten}: {:?}", kq.khong_sua);
            assert_eq!(kq.luong[0].bo_loc, BoLoc::Giu);
            assert!(kq.luong[0].luong.len() as f64 <= jpeg.len() as f64 * 1.02, "{ten}: {} > {}", kq.luong[0].luong.len(), jpeg.len());
            let sau = ve_trang_doc(&dst, 1, 72.0);
            // ngoài các khối chạm vùng (MCU 16) điểm ảnh giống hệt
            let hop = (HOP_VET.0.saturating_sub(16), HOP_VET.1.saturating_sub(16), HOP_VET.2 + 16, HOP_VET.3 + 16);
            assert_eq!(so_diem_khac_ngoai(&truoc, &sau, hop, 0), 0, "{ten}");
            // trong vùng: phẳng gần màu giấy
            kiem_vung_phang(&sau, (HOP_VET.0 + 6, HOP_VET.1 + 6, HOP_VET.2 - 6, HOP_VET.3 - 6), |p| if ten == "xám" { p.iter().all(|&c| (227..=243).contains(&c)) } else { (230..=246).contains(&p[0]) && (224..=240).contains(&p[1]) && (212..=228).contains(&p[2]) }, ten);
        }
    }

    #[test]
    fn mot_bit_chuyen_g4_va_ngoai_vung_giu_nguyen() {
        let mut cac_ca = Vec::new();
        // (tên, khoá ảnh, dữ liệu, đảo)
        cac_ca.push(("mặc định", "/ColorSpace /DeviceGray".to_string(), anh_1_bit(W, H, &VET), false));
        cac_ca.push(("Decode đảo", "/ColorSpace /DeviceGray /Decode [1 0]".to_string(), anh_1_bit(W, H, &VET).iter().map(|b| !b).collect::<Vec<u8>>(), true));
        for (ten, khoa, du_lieu, _dao) in cac_ca {
            let pdf = pdf_trang_day(&format!("/Width {W} /Height {H} {khoa} /BitsPerComponent 1"), &du_lieu);
            let truoc = ve_trang(&pdf, 1, 72.0);
            assert_eq!(diem(&truoc, 30, 40), [0, 0, 0], "{ten}: vết đen có sẵn");
            let (dst, kq) = sua_va_ghep(&pdf, 1, &[vung_vet()]);
            assert!(kq.khong_sua.is_empty(), "{ten}: {:?}", kq.khong_sua);
            assert!(matches!(kq.luong[0].bo_loc, BoLoc::G4 { cot: W, hang: H }));
            let sau = ve_trang_doc(&dst, 1, 72.0);
            kiem_vung_phang(&sau, HOP_VET, |p| p == [255, 255, 255], ten);
            assert_eq!(so_diem_khac_ngoai(&truoc, &sau, (HOP_VET.0, HOP_VET.1, HOP_VET.2 + 1, HOP_VET.3 + 1), 0), 0, "{ten}");
        }
    }

    #[test]
    fn g4_goc_black_is_1_va_image_mask() {
        // Ảnh CCITT G4 gốc BlackIs1 true: mẫu sau lọc 1 = đen; nền 0 = trắng sau đảo -> dùng ImageMask giả: kiểm đủ qua Decode
        let mau_dao: Vec<u8> = anh_1_bit(W, H, &VET).iter().map(|b| !b).collect(); // 1 = đen
        let g4 = super::super::ma_anh::ma_g4(&anh_1_bit(W, H, &VET), W, H).unwrap(); // BlackIs1 false, mẫu 0 = đen
        let _ = mau_dao;
        for (ten, khoa) in [
            ("CCITT G4", format!("/ColorSpace /DeviceGray /Filter /CCITTFaxDecode /DecodeParms << /K -1 /Columns {W} /Rows {H} >>")),
            ("ImageMask", "/ImageMask true".to_string()),
        ] {
            let du_lieu: Vec<u8> = if ten == "CCITT G4" { g4.clone() } else { anh_1_bit(W, H, &VET) };
            let pdf = pdf_trang_day(&format!("/Width {W} /Height {H} /BitsPerComponent 1 {khoa}"), &du_lieu);
            let truoc = ve_trang(&pdf, 1, 72.0);
            let (dst, kq) = sua_va_ghep(&pdf, 1, &[vung_vet()]);
            assert!(kq.khong_sua.is_empty(), "{ten}: {:?}", kq.khong_sua);
            let sau = ve_trang_doc(&dst, 1, 72.0);
            kiem_vung_phang(&sau, HOP_VET, |p| p == [255, 255, 255], ten);
            assert_eq!(so_diem_khac_ngoai(&truoc, &sau, (HOP_VET.0, HOP_VET.1, HOP_VET.2 + 1, HOP_VET.3 + 1), 0), 0, "{ten}");
        }
    }

    #[test]
    fn trang_xoay_90_vung_theo_toa_do_hien_thi() {
        // Trang xoay 90: hiển thị 280 × 200. Vùng xoá chọn theo ảnh hiển thị; ngoài vùng phải giữ nguyên, trong vùng phẳng
        let pdf = pdf_mot_anh(&format!("/Width {W} /Height {H} /ColorSpace /DeviceGray /BitsPerComponent 8"), &anh_xam(W, H, 235, &VET), &format!("q {W} 0 0 {H} 0 0 cm /Im0 Do Q"), (W, H), 90);
        let truoc = ve_trang(&pdf, 1, 72.0);
        assert_eq!((truoc.rong, truoc.cao), (280, 200));
        // vết nằm ở (20..50, 30..60) của ảnh = trên-trái của trang chưa xoay; sau xoay 90 theo kim: tới trên-phải
        // (x hiển thị = H - y, y hiển thị = x): x 220..250, y 20..50 -> vùng quanh nó
        assert!(!giay(diem(&truoc, 235, 35)));
        let v = chu_nhat(210.0 / 280.0, 10.0 / 200.0, 260.0 / 280.0, 60.0 / 200.0);
        let (dst, kq) = sua_va_ghep(&pdf, 1, &[v]);
        assert!(kq.khong_sua.is_empty());
        let sau = ve_trang_doc(&dst, 1, 72.0);
        kiem_vung_phang(&sau, (210, 10, 260, 60), giay, "xoay 90");
        assert_eq!(so_diem_khac_ngoai(&truoc, &sau, (210, 10, 261, 61), 0), 0);
    }

    #[test]
    fn ctm_xoay_90_trong_noi_dung_trang() {
        // Ảnh 280 × 200 điểm, đặt xoay 90 bằng cm: u -> y, v -> -x
        let vet = [(30, 20, 60, 50)];
        let pdf = pdf_mot_anh("/Width 280 /Height 200 /ColorSpace /DeviceGray /BitsPerComponent 8", &anh_xam(280, 200, 235, &vet), "q 0 280 -200 0 200 0 cm /Im0 Do Q", (W, H), 0);
        let truoc = ve_trang(&pdf, 1, 72.0);
        // tìm vết trên ảnh vẽ: điểm tối nhất
        let mut toi = (0usize, 0usize);
        for y in 0..truoc.cao {
            for x in 0..truoc.rong {
                if diem(&truoc, x, y)[0] < 100 {
                    toi = (x, y);
                    break;
                }
            }
            if toi != (0, 0) {
                break;
            }
        }
        assert_ne!(toi, (0, 0), "không thấy vết");
        let (cx, cy) = (toi.0 as f64 + 10.0, toi.1 as f64 + 10.0);
        let v = chu_nhat((cx - 30.0) / 200.0, (cy - 30.0) / 280.0, (cx + 30.0) / 200.0, (cy + 30.0) / 280.0);
        let (dst, kq) = sua_va_ghep(&pdf, 1, &[v]);
        assert!(kq.khong_sua.is_empty(), "{:?}", kq.khong_sua);
        let sau = ve_trang_doc(&dst, 1, 72.0);
        assert!(giay(diem(&sau, toi.0 + 5, toi.1 + 5)), "vết phải biến mất");
        let hop = ((cx - 31.0) as usize, (cy - 31.0) as usize, (cx + 31.0) as usize, (cy + 31.0) as usize);
        assert_eq!(so_diem_khac_ngoai(&truoc, &sau, hop, 0), 0);
    }

    #[test]
    fn anh_co_gian_gap_doi() {
        // ảnh 100 × 140 phóng gấp đôi lên trang 200 × 280: vết (10..25, 15..30) -> trang (20..50, 30..60)
        let vet = [(10, 15, 25, 30)];
        let pdf = pdf_trang_day("/Width 100 /Height 140 /ColorSpace /DeviceGray /BitsPerComponent 8", &anh_xam(100, 140, 235, &vet));
        let truoc = ve_trang(&pdf, 1, 72.0);
        let (dst, kq) = sua_va_ghep(&pdf, 1, &[vung_vet()]);
        assert!(kq.khong_sua.is_empty());
        let sau = ve_trang_doc(&dst, 1, 72.0);
        kiem_vung_phang(&sau, (HOP_VET.0 + 3, HOP_VET.1 + 3, HOP_VET.2 - 3, HOP_VET.3 - 3), giay, "co giãn");
        assert_eq!(so_diem_khac_ngoai(&truoc, &sau, (HOP_VET.0 - 4, HOP_VET.1 - 4, HOP_VET.2 + 4, HOP_VET.3 + 4), 0), 0);
    }

    /// 2 trang dùng chung 1 ảnh (cùng Resources gián tiếp).
    fn pdf_hai_trang_dung_chung() -> Vec<u8> {
        let mut p = TaoPdf::moi();
        let cha = p.cap();
        let anh = p.luong(&format!("/Type /XObject /Subtype /Image /Width {W} /Height {H} /ColorSpace /DeviceGray /BitsPerComponent 8"), &anh_xam(W, H, 235, &VET));
        let res = p.them(&format!("<< /XObject << /Im0 {anh} 0 R >> >>"));
        let nd = p.luong("", format!("q {W} 0 0 {H} 0 0 cm /Im0 Do Q").as_bytes());
        let t1 = p.them(&format!("<< /Type /Page /Parent {cha} 0 R /Contents {nd} 0 R >>"));
        let t2 = p.them(&format!("<< /Type /Page /Parent {cha} 0 R /Contents {nd} 0 R >>"));
        p.ket_thuc(cha, &[t1, t2], &format!("/MediaBox [0 0 {W} {H}] /Resources {res} 0 R"))
    }

    #[test]
    fn anh_dung_chung_hai_trang_sua_trang_1_khong_doi_trang_2() {
        let pdf = pdf_hai_trang_dung_chung();
        let src = PdfDocument::from_bytes(&pdf).unwrap();
        let (g1, g2) = (ve_trang(&pdf, 1, 72.0), ve_trang(&pdf, 2, 72.0));
        let kq = sua_trang_vung(&src, 1, &[vung_vet()]).unwrap();
        assert_eq!(kq.luong.len(), 1);
        let mut dst = PdfDocument::new();
        let mut ghep = dst.new_graft_map().unwrap();
        ghep_trang(&src, 0, &mut dst, &mut ghep, 0, 0).unwrap();
        ghep_trang(&src, 1, &mut dst, &mut ghep, 1, 0).unwrap();
        ap_vao_trang(&mut dst, 0, &kq.luong).unwrap();
        let (s1, s2) = (ve_trang_doc(&dst, 1, 72.0), ve_trang_doc(&dst, 2, 72.0));
        kiem_vung_phang(&s1, HOP_VET, giay, "trang 1");
        assert_eq!(so_diem_khac_ngoai(&g2, &s2, (0, 0, 0, 0), 0), 0, "trang 2 phải còn nguyên vết");
        assert!(!giay(diem(&s2, 30, 40)));
        assert_eq!(so_diem_khac_ngoai(&g1, &s1, (HOP_VET.0, HOP_VET.1, HOP_VET.2 + 1, HOP_VET.3 + 1), 0), 0);
        // lưu rồi mở lại vẫn đúng
        let mut ra = Vec::new();
        dst.write_to(&mut ra).unwrap();
        assert_eq!(so_diem_khac_ngoai(&s2, &ve_trang(&ra, 2, 72.0), (0, 0, 0, 0), 0), 0);
        assert_eq!(so_diem_khac_ngoai(&s1, &ve_trang(&ra, 1, 72.0), (0, 0, 0, 0), 0), 0);
    }

    #[test]
    fn anh_trong_form_xobject_va_form_dung_chung() {
        let mut p = TaoPdf::moi();
        let cha = p.cap();
        let anh = p.luong(&format!("/Type /XObject /Subtype /Image /Width {W} /Height {H} /ColorSpace /DeviceGray /BitsPerComponent 8"), &anh_xam(W, H, 235, &VET));
        let form = p.luong(&format!("/Type /XObject /Subtype /Form /BBox [0 0 1 1] /Matrix [1 0 0 1 0 0] /Resources << /XObject << /Im9 {anh} 0 R >> >>"), b"/Im9 Do");
        let nd = p.luong("", format!("q {W} 0 0 {H} 0 0 cm /Fm0 Do Q").as_bytes());
        let res = format!("<< /XObject << /Fm0 {form} 0 R >> >>");
        let t1 = p.them(&format!("<< /Type /Page /Parent {cha} 0 R /Contents {nd} 0 R /Resources {res} /MediaBox [0 0 {W} {H}] >>"));
        let t2 = p.them(&format!("<< /Type /Page /Parent {cha} 0 R /Contents {nd} 0 R /Resources {res} /MediaBox [0 0 {W} {H}] >>"));
        let pdf = p.ket_thuc(cha, &[t1, t2], "");
        let src = PdfDocument::from_bytes(&pdf).unwrap();
        let (g1, g2) = (ve_trang(&pdf, 1, 72.0), ve_trang(&pdf, 2, 72.0));
        assert!(!giay(diem(&g1, 30, 40)));
        let kq = sua_trang_vung(&src, 1, &[vung_vet()]).unwrap();
        assert!(kq.khong_sua.is_empty(), "{:?}", kq.khong_sua);
        assert_eq!(kq.luong[0].duong, vec![b"Fm0".to_vec(), b"Im9".to_vec()]);
        let mut dst = PdfDocument::new();
        let mut ghep = dst.new_graft_map().unwrap();
        ghep_trang(&src, 0, &mut dst, &mut ghep, 0, 0).unwrap();
        ghep_trang(&src, 1, &mut dst, &mut ghep, 1, 0).unwrap();
        ap_vao_trang(&mut dst, 0, &kq.luong).unwrap();
        let (s1, s2) = (ve_trang_doc(&dst, 1, 72.0), ve_trang_doc(&dst, 2, 72.0));
        kiem_vung_phang(&s1, HOP_VET, giay, "form trang 1");
        assert_eq!(so_diem_khac_ngoai(&g2, &s2, (0, 0, 0, 0), 0), 0, "form dùng chung: trang 2 không đổi");
        assert_eq!(so_diem_khac_ngoai(&g1, &s1, (HOP_VET.0, HOP_VET.1, HOP_VET.2 + 1, HOP_VET.3 + 1), 0), 0);
    }

    #[test]
    fn nhieu_anh_tren_mot_trang_dai_tren_dai_duoi() {
        // 2 ảnh xếp dọc 200 × 140; vết ở dải trên (20..50, 30..60) và dải dưới (20..50, 30+140..) ; vùng xoá phủ cả 2 vết
        let mut p = TaoPdf::moi();
        let cha = p.cap();
        let a1 = p.luong(&format!("/Type /XObject /Subtype /Image /Width {W} /Height 140 /ColorSpace /DeviceGray /BitsPerComponent 8"), &anh_xam(W, 140, 235, &[(20, 30, 50, 60)]));
        let a2 = p.luong(&format!("/Type /XObject /Subtype /Image /Width {W} /Height 140 /ColorSpace /DeviceGray /BitsPerComponent 8"), &anh_xam(W, 140, 235, &[(20, 100, 50, 130)]));
        let nd = p.luong("", format!("q {W} 0 0 140 0 140 cm /A Do Q q {W} 0 0 140 0 0 cm /B Do Q").as_bytes());
        let t = p.them(&format!("<< /Type /Page /Parent {cha} 0 R /Contents {nd} 0 R /Resources << /XObject << /A {a1} 0 R /B {a2} 0 R >> >> /MediaBox [0 0 {W} {H}] >>"));
        let pdf = p.ket_thuc(cha, &[t], "");
        let truoc = ve_trang(&pdf, 1, 72.0);
        // vết dải trên: trang y 30..60; vết dải dưới: ảnh y 100..130 -> trang y 240..270
        let v = chu_nhat(0.05, 20.0 / 280.0, 0.35, 280.0 / 280.0 - 0.0);
        let (dst, kq) = sua_va_ghep(&pdf, 1, &[v]);
        assert_eq!(kq.luong.len(), 2, "{:?}", kq.khong_sua);
        let sau = ve_trang_doc(&dst, 1, 72.0);
        kiem_vung_phang(&sau, (10, 20, 70, 280), giay, "2 ảnh");
        assert_eq!(so_diem_khac_ngoai(&truoc, &sau, (10, 20, 71, 280), 0), 0);
    }

    #[test]
    fn vung_bao_ve_giu_nguyen_diem_trong_vung_bao_ve() {
        let pdf = pdf_trang_day(&format!("/Width {W} /Height {H} /ColorSpace /DeviceGray /BitsPerComponent 8"), &anh_xam(W, H, 235, &VET));
        let truoc = ve_trang(&pdf, 1, 72.0);
        let mut v = vung_vet();
        v.chan = vec![[30.0 / 200.0, 40.0 / 280.0, 45.0 / 200.0, 55.0 / 280.0]];
        let (dst, _) = sua_va_ghep(&pdf, 1, &[v]);
        let sau = ve_trang_doc(&dst, 1, 72.0);
        for y in 40..55 {
            for x in 30..45 {
                assert_eq!(diem(&truoc, x, y), diem(&sau, x, y), "({x},{y}) trong vùng bảo vệ phải nguyên");
            }
        }
        assert!(giay(diem(&sau, 15, 28)));
    }

    #[test]
    fn jpx_inline_va_trang_khong_anh_duoc_bao_khong_sua() {
        let jpx = pdf_trang_day(&format!("/Width {W} /Height {H} /ColorSpace /DeviceGray /BitsPerComponent 8 /Filter /JPXDecode"), b"\0\0\0\x0cjP  not really");
        let src = PdfDocument::from_bytes(&jpx).unwrap();
        let kq = sua_trang_vung(&src, 1, &[vung_vet()]).unwrap();
        assert!(kq.luong.is_empty());
        assert_eq!(kq.khong_sua, vec![LyDoKhong::Jpx]);

        let inline = pdf_mot_anh("/Width 1 /Height 1 /ColorSpace /DeviceGray /BitsPerComponent 8", &[200], &format!("q {W} 0 0 {H} 0 0 cm BI /W 2 /H 2 /CS /G /BPC 8 ID abcd EI Q"), (W, H), 0);
        let src = PdfDocument::from_bytes(&inline).unwrap();
        let kq = sua_trang_vung(&src, 1, &[vung_vet()]).unwrap();
        assert!(kq.luong.is_empty());
        assert_eq!(kq.khong_sua, vec![LyDoKhong::AnhInline]);

        let trong = pdf_mot_anh("/Width 1 /Height 1 /ColorSpace /DeviceGray /BitsPerComponent 8", &[200], "0 0 10 10 re f", (W, H), 0);
        let src = PdfDocument::from_bytes(&trong).unwrap();
        assert_eq!(sua_trang_vung(&src, 1, &[vung_vet()]).unwrap().khong_sua, vec![LyDoKhong::KhongCoAnh]);
        // Vùng ngoài ảnh nhưng trang có ảnh khác chỗ: cũng không chạm
        let pdf = pdf_mot_anh("/Width 10 /Height 10 /ColorSpace /DeviceGray /BitsPerComponent 8", &[200; 100], "q 10 0 0 10 150 250 cm /Im0 Do Q", (W, H), 0);
        let src = PdfDocument::from_bytes(&pdf).unwrap();
        assert_eq!(sua_trang_vung(&src, 1, &[vung_vet()]).unwrap().khong_sua, vec![LyDoKhong::KhongCoAnh]);
    }

    /// JBIG2 nhúng: trang + vùng generic MMR (dữ liệu G4) + hết trang.
    fn jbig2_mmr(mau: &[u8], rong: u32, cao: u32) -> Vec<u8> {
        let g4 = super::super::ma_anh::ma_g4(mau, rong, cao).unwrap();
        let doan = |so: u32, loai: u8, du_lieu: &[u8]| {
            let mut b = so.to_be_bytes().to_vec();
            b.extend([loai, 0, 1]);
            b.extend((du_lieu.len() as u32).to_be_bytes());
            b.extend(du_lieu);
            b
        };
        let mut trang = Vec::new();
        for v in [rong, cao, 0, 0] {
            trang.extend(v.to_be_bytes());
        }
        trang.extend([0, 0, 0]);
        let mut vung = Vec::new();
        for v in [rong, cao, 0, 0] {
            vung.extend(v.to_be_bytes());
        }
        vung.extend([0, 1]); // kiểu ghép OR; cờ generic: MMR
        vung.extend(&g4);
        let mut ra = doan(0, 48, &trang);
        ra.extend(doan(1, 38, &vung));
        ra.extend(doan(2, 49, &[]));
        ra
    }

    #[test]
    fn jbig2_chuyen_g4_va_ngoai_vung_giu_nguyen() {
        let pdf = pdf_trang_day(&format!("/Width {W} /Height {H} /ColorSpace /DeviceGray /BitsPerComponent 1 /Filter /JBIG2Decode"), &jbig2_mmr(&anh_1_bit(W, H, &VET), W, H));
        let truoc = ve_trang(&pdf, 1, 72.0);
        assert_eq!(diem(&truoc, 30, 40), [0, 0, 0], "MuPDF giải JBIG2 mẫu: vết đen có sẵn");
        assert_eq!(diem(&truoc, 100, 200), [255, 255, 255]);
        let (dst, kq) = sua_va_ghep(&pdf, 1, &[vung_vet()]);
        assert!(kq.khong_sua.is_empty(), "{:?}", kq.khong_sua);
        assert!(matches!(kq.luong[0].bo_loc, BoLoc::G4 { .. }), "JBIG2 mã lại G4");
        let sau = ve_trang_doc(&dst, 1, 72.0);
        kiem_vung_phang(&sau, HOP_VET, |p| p == [255, 255, 255], "jbig2");
        assert_eq!(so_diem_khac_ngoai(&truoc, &sau, (HOP_VET.0, HOP_VET.1, HOP_VET.2 + 1, HOP_VET.3 + 1), 0), 0);
    }

    #[test]
    fn mrc_nen_jpeg_cong_lop_chu_1_bit_deu_duoc_xoa() {
        // Nền JPEG 100 × 140 phóng 2×; lớp chữ ImageMask 200 × 280 phủ lên (vết cũng nằm ở lớp chữ)
        let mut p = TaoPdf::moi();
        let cha = p.cap();
        let nen = p.luong("/Type /XObject /Subtype /Image /Width 100 /Height 140 /ColorSpace /DeviceGray /BitsPerComponent 8 /Filter /DCTDecode", &jpeg_xam(100, 140, 235, &[(10, 15, 25, 30)], 85));
        let chu = p.luong(&format!("/Type /XObject /Subtype /Image /Width {W} /Height {H} /ImageMask true /BitsPerComponent 1"), &anh_1_bit(W, H, &[(20, 30, 50, 60), (120, 150, 180, 162)]));
        let nd = p.luong("", format!("q {W} 0 0 {H} 0 0 cm /Nen Do Q 0 g q {W} 0 0 {H} 0 0 cm /Chu Do Q").as_bytes());
        let t = p.them(&format!("<< /Type /Page /Parent {cha} 0 R /MediaBox [0 0 {W} {H}] /Resources << /XObject << /Nen {nen} 0 R /Chu {chu} 0 R >> >> /Contents {nd} 0 R >>"));
        let pdf = p.ket_thuc(cha, &[t], "");
        let truoc = ve_trang(&pdf, 1, 72.0);
        assert!(diem(&truoc, 30, 40)[0] < 100);
        assert!(diem(&truoc, 150, 156)[0] < 100, "chữ còn ở ngoài vùng xoá");
        let (dst, kq) = sua_va_ghep(&pdf, 1, &[vung_vet()]);
        assert!(kq.khong_sua.is_empty(), "{:?}", kq.khong_sua);
        assert_eq!(kq.luong.len(), 2, "cả lớp nền lẫn lớp chữ");
        let sau = ve_trang_doc(&dst, 1, 72.0);
        kiem_vung_phang(&sau, (HOP_VET.0 + 6, HOP_VET.1 + 6, HOP_VET.2 - 6, HOP_VET.3 - 6), |p| (226..=244).contains(&p[0]), "mrc");
        // Lớp chữ ngoài vùng xoá còn nguyên (đen)
        assert!(diem(&sau, 150, 156)[0] < 100);
        assert_eq!(so_diem_khac_ngoai(&truoc, &sau, (HOP_VET.0.saturating_sub(18), HOP_VET.1.saturating_sub(18), HOP_VET.2 + 18, HOP_VET.3 + 18), 0), 0);
    }

    #[test]
    fn cmyk_flate_va_jpeg_dao_decode_phu_dung_mau_giay_va_trang() {
        // CMYK 8 bit: giấy mực nhẹ (5, 10, 25, 0), vết mực đặc; trắng = không mực
        let cmyk = |x: u32, y: u32| -> [u8; 4] { if (20..50).contains(&x) && (30..60).contains(&y) { [0, 0, 0, 255] } else { [5 + (x % 3) as u8, 10, 25, 0] } };
        let thô: Vec<u8> = (0..H).flat_map(|y| (0..W).flat_map(move |x| cmyk(x, y))).collect();
        let pdf = pdf_trang_day(&format!("/Width {W} /Height {H} /ColorSpace /DeviceCMYK /BitsPerComponent 8"), &thô);
        let truoc = ve_trang(&pdf, 1, 72.0);
        assert!(diem(&truoc, 30, 40)[0] < 60, "vết CMYK đen có sẵn");
        let (dst, kq) = sua_va_ghep(&pdf, 1, &[vung_vet()]);
        assert!(kq.khong_sua.is_empty(), "{:?}", kq.khong_sua);
        let sau = ve_trang_doc(&dst, 1, 72.0);
        let giay = diem(&truoc, 150, 200);
        kiem_vung_phang(&sau, HOP_VET, |p| (0..3).all(|c| (i32::from(p[c]) - i32::from(giay[c])).abs() <= 3), "cmyk flate giấy");
        let mut v = vung_vet();
        v.nen_trang = true;
        let (dst, _) = sua_va_ghep(&pdf, 1, &[v]);
        kiem_vung_phang(&ve_trang_doc(&dst, 1, 72.0), HOP_VET, |p| p == [255, 255, 255], "cmyk flate trắng");

        // JPEG CMYK: jpeg-encoder lưu đảo (kiểu Adobe) → PDF cần /Decode đảo; trắng = mẫu 255
        let mut du_lieu = Vec::new();
        for y in 0..H {
            for x in 0..W {
                du_lieu.extend(cmyk(x, y));
            }
        }
        let mut jpeg = Vec::new();
        jpeg_encoder::Encoder::new(&mut jpeg, 85).encode(&du_lieu, W as u16, H as u16, jpeg_encoder::ColorType::Cmyk).unwrap();
        let pdf = pdf_trang_day(&format!("/Width {W} /Height {H} /ColorSpace /DeviceCMYK /BitsPerComponent 8 /Decode [1 0 1 0 1 0 1 0] /Filter /DCTDecode"), &jpeg);
        let truoc = ve_trang(&pdf, 1, 72.0);
        assert!(diem(&truoc, 30, 40)[0] < 80, "vết CMYK JPEG đen có sẵn: {:?}", diem(&truoc, 30, 40));
        let giay = diem(&truoc, 150, 200);
        let (dst, kq) = sua_va_ghep(&pdf, 1, &[vung_vet()]);
        assert!(kq.khong_sua.is_empty(), "{:?}", kq.khong_sua);
        let sau = ve_trang_doc(&dst, 1, 72.0);
        kiem_vung_phang(&sau, (HOP_VET.0 + 6, HOP_VET.1 + 6, HOP_VET.2 - 6, HOP_VET.3 - 6), |p| (0..3).all(|c| (i32::from(p[c]) - i32::from(giay[c])).abs() <= 8), "cmyk jpeg giấy");
        let mut v = vung_vet();
        v.nen_trang = true;
        let (dst, _) = sua_va_ghep(&pdf, 1, &[v]);
        kiem_vung_phang(&ve_trang_doc(&dst, 1, 72.0), (HOP_VET.0 + 6, HOP_VET.1 + 6, HOP_VET.2 - 6, HOP_VET.3 - 6), |p| p.iter().all(|&c| c >= 244), "cmyk jpeg trắng");
    }

    #[test]
    fn anh_indexed_8_bit_va_1_bit_phu_mau_trang_trong_bang_mau() {
        // Bảng 3 màu RGB: 0 = đen, 1 = giấy ngả vàng, 2 = trắng tinh → "trắng" = chỉ số 2, giấy trung vị = chỉ số 1
        let bang = "<FF00FF000000> ";
        let _ = bang;
        let mut p = TaoPdf::moi();
        let cha = p.cap();
        let bang_mau = p.luong("", &[0, 0, 0, 238, 232, 220, 255, 255, 255]);
        let chi_so: Vec<u8> = (0..H).flat_map(|y| (0..W).map(move |x| if (20..50).contains(&x) && (30..60).contains(&y) { 0u8 } else { 1u8 })).collect();
        let anh = p.luong(&format!("/Type /XObject /Subtype /Image /Width {W} /Height {H} /BitsPerComponent 8 /ColorSpace [/Indexed /DeviceRGB 2 {bang_mau} 0 R]"), &chi_so);
        let nd = p.luong("", format!("q {W} 0 0 {H} 0 0 cm /Im0 Do Q").as_bytes());
        let t = p.them(&format!("<< /Type /Page /Parent {cha} 0 R /MediaBox [0 0 {W} {H}] /Resources << /XObject << /Im0 {anh} 0 R >> >> /Contents {nd} 0 R >>"));
        let pdf = p.ket_thuc(cha, &[t], "");
        let truoc = ve_trang(&pdf, 1, 72.0);
        assert_eq!(diem(&truoc, 30, 40), [0, 0, 0]);
        let (dst, kq) = sua_va_ghep(&pdf, 1, &[vung_vet()]);
        assert!(kq.khong_sua.is_empty(), "{:?}", kq.khong_sua);
        kiem_vung_phang(&ve_trang_doc(&dst, 1, 72.0), HOP_VET, |p| p == [238, 232, 220], "indexed giấy");
        let mut v = vung_vet();
        v.nen_trang = true;
        let (dst, _) = sua_va_ghep(&pdf, 1, &[v]);
        kiem_vung_phang(&ve_trang_doc(&dst, 1, 72.0), HOP_VET, |p| p == [255, 255, 255], "indexed trắng");

        // 1 bit Indexed: bảng [trắng, đen] (chỉ số 0 = trắng) → "trắng" = bit 0
        let mut p = TaoPdf::moi();
        let cha = p.cap();
        let anh = p.luong(&format!("/Type /XObject /Subtype /Image /Width {W} /Height {H} /BitsPerComponent 1 /ColorSpace [/Indexed /DeviceGray 1 <FF00>]"), &anh_1_bit(W, H, &VET).iter().map(|b| !b).collect::<Vec<u8>>());
        let nd = p.luong("", format!("q {W} 0 0 {H} 0 0 cm /Im0 Do Q").as_bytes());
        let t = p.them(&format!("<< /Type /Page /Parent {cha} 0 R /MediaBox [0 0 {W} {H}] /Resources << /XObject << /Im0 {anh} 0 R >> >> /Contents {nd} 0 R >>"));
        let pdf = p.ket_thuc(cha, &[t], "");
        let truoc = ve_trang(&pdf, 1, 72.0);
        assert_eq!(diem(&truoc, 30, 40), [0, 0, 0], "bit 1 = chỉ số 1 = đen");
        let (dst, kq) = sua_va_ghep(&pdf, 1, &[vung_vet()]);
        assert!(kq.khong_sua.is_empty(), "{:?}", kq.khong_sua);
        let sau = ve_trang_doc(&dst, 1, 72.0);
        kiem_vung_phang(&sau, HOP_VET, |p| p == [255, 255, 255], "indexed 1 bit");
        assert_eq!(so_diem_khac_ngoai(&truoc, &sau, (HOP_VET.0, HOP_VET.1, HOP_VET.2 + 1, HOP_VET.3 + 1), 0), 0);
    }

    /// 1 bit Indexed với bảng 3 màu (đen, xám 0x80, trắng): pixel chỉ mang chỉ số 0/1 nên màu sáng nhất đạt được là xám.
    /// Vùng xoá phải ra màu đó (không được ra đen do chọn nhầm mục bảng 2 không dùng tới).
    #[test]
    fn indexed_1_bit_bang_nhieu_mau_van_phu_trang() {
        let mut p = TaoPdf::moi();
        let cha = p.cap();
        let anh = p.luong(&format!("/Type /XObject /Subtype /Image /Width {W} /Height {H} /BitsPerComponent 1 /ColorSpace [/Indexed /DeviceGray 2 <0080FF>]"), &vec![0xFFu8; (W as usize).div_ceil(8) * H as usize]);
        let nd = p.luong("", format!("q {W} 0 0 {H} 0 0 cm /Im0 Do Q").as_bytes());
        let t = p.them(&format!("<< /Type /Page /Parent {cha} 0 R /MediaBox [0 0 {W} {H}] /Resources << /XObject << /Im0 {anh} 0 R >> >> /Contents {nd} 0 R >>"));
        let pdf = p.ket_thuc(cha, &[t], "");
        let (dst, kq) = sua_va_ghep(&pdf, 1, &[vung_vet()]);
        assert!(kq.khong_sua.is_empty(), "{:?}", kq.khong_sua);
        kiem_vung_phang(&ve_trang_doc(&dst, 1, 72.0), HOP_VET, |p| p == [128, 128, 128], "indexed 1 bit 3 màu");
    }

    #[test]
    fn ctm_nghieng_bat_ky_va_mediabox_lech_goc_cropbox() {
        // Ma trận nghiêng + xoay ~27°, ảnh 100 × 100 thu 0,89
        let vet = [(30, 30, 50, 50)];
        let pdf = pdf_mot_anh("/Width 100 /Height 100 /ColorSpace /DeviceGray /BitsPerComponent 8", &anh_xam(100, 100, 235, &vet), "q 80 40 -40 80 60 100 cm /Im0 Do Q", (W, H), 0);
        let truoc = ve_trang(&pdf, 1, 72.0);
        // tâm vết trong trang: ảnh (40, 40) → đơn vị (0,4; 0,6) → (80*0,4 - 40*0,6 + 60, 40*0,4 + 80*0,6 + 100) = (68, 164) → y hiển thị = 280 - 164
        let (cx, cy) = (68.0f64, 280.0 - 164.0);
        assert!(diem(&truoc, cx as usize, cy as usize)[0] < 100, "vết ở tâm dự kiến");
        let v = chu_nhat((cx - 14.0) / 200.0, (cy - 14.0) / 280.0, (cx + 14.0) / 200.0, (cy + 14.0) / 280.0);
        let (dst, kq) = sua_va_ghep(&pdf, 1, &[v]);
        assert!(kq.khong_sua.is_empty(), "{:?}", kq.khong_sua);
        let sau = ve_trang_doc(&dst, 1, 72.0);
        for (dx, dy) in [(0, 0), (-5, 3), (6, -6), (4, 7)] {
            assert!(giay(diem(&sau, (cx as i32 + dx) as usize, (cy as i32 + dy) as usize)), "({dx},{dy}) còn vết");
        }
        let hop = ((cx - 24.0) as usize, (cy - 24.0) as usize, (cx + 24.0) as usize, (cy + 24.0) as usize);
        assert_eq!(so_diem_khac_ngoai(&truoc, &sau, hop, 0), 0, "ngoài vùng giữ nguyên");

        // MediaBox lệch gốc + CropBox nhỏ hơn: hộp hiển thị = CropBox (160 × 240)
        let mut p = TaoPdf::moi();
        let cha = p.cap();
        let anh = p.luong(&format!("/Type /XObject /Subtype /Image /Width {W} /Height {H} /ColorSpace /DeviceGray /BitsPerComponent 8"), &anh_xam(W, H, 235, &VET));
        let nd = p.luong("", format!("q {W} 0 0 {H} 100 50 cm /Im0 Do Q").as_bytes());
        let t = p.them(&format!("<< /Type /Page /Parent {cha} 0 R /MediaBox [100 50 300 330] /CropBox [120 70 280 310] /Resources << /XObject << /Im0 {anh} 0 R >> >> /Contents {nd} 0 R >>"));
        let pdf = p.ket_thuc(cha, &[t], "");
        let truoc = ve_trang(&pdf, 1, 72.0);
        assert_eq!((truoc.rong, truoc.cao), (160, 240));
        assert!(diem(&truoc, 10, 20)[0] < 100, "vết ở (0..30, 10..40) hiển thị");
        let v = chu_nhat(0.0, 5.0 / 240.0, 40.0 / 160.0, 50.0 / 240.0);
        let (dst, kq) = sua_va_ghep(&pdf, 1, &[v]);
        assert!(kq.khong_sua.is_empty(), "{:?}", kq.khong_sua);
        let sau = ve_trang_doc(&dst, 1, 72.0);
        kiem_vung_phang(&sau, (0, 5, 40, 50), giay, "cropbox");
        assert_eq!(so_diem_khac_ngoai(&truoc, &sau, (0, 5, 41, 50), 0), 0);
    }

    #[test]
    fn hai_muoi_vung_ngau_nhien_bang_ap_truc_tiep_len_diem_anh() {
        let du_lieu = anh_xam(W, H, 235, &VET);
        let pdf = pdf_trang_day(&format!("/Width {W} /Height {H} /ColorSpace /DeviceGray /BitsPerComponent 8"), &du_lieu);
        let truoc = ve_trang(&pdf, 1, 72.0);
        let mut x = 12345u64;
        let mut ngau = |n: u32| {
            x = x.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            ((x >> 33) % u64::from(n)) as f64 / f64::from(n)
        };
        let vung: Vec<VungTrang> = (0..20)
            .map(|_| {
                // mẫu số lớn → biên vùng không trùng đúng tâm điểm ảnh (tránh phụ thuộc làm tròn dấu phẩy động)
                let (a, b, r, c) = (ngau(999_983) * 0.9, ngau(999_983) * 0.9, 0.02 + ngau(999_979) * 0.15, 0.02 + ngau(999_979) * 0.15);
                chu_nhat(a, b, (a + r).min(1.0), (b + c).min(1.0))
            })
            .collect();
        let (dst, kq) = sua_va_ghep(&pdf, 1, &vung);
        assert!(kq.khong_sua.is_empty());
        let sau = ve_trang_doc(&dst, 1, 72.0);
        let giay = super::trung_vi_dai(&du_lieu, W, H, 1, &[255])[0];
        for y in 0..H as usize {
            for xx in 0..W as usize {
                let (rx, ry) = ((xx as f64 + 0.5) / f64::from(W), (y as f64 + 0.5) / f64::from(H));
                let trong = vung.iter().any(|v| rx >= v.khung[0] && rx < v.khung[2] && ry >= v.khung[1] && ry < v.khung[3]);
                let mong_doi = if trong { giay } else { diem(&truoc, xx, y)[0] };
                assert_eq!(diem(&sau, xx, y)[0], mong_doi, "({xx},{y}) trong={trong}");
            }
        }
        // Thêm 1 lần xoá = tính lại từ đầu (hàm thuần theo danh sách)
        let mut them = vung.clone();
        them.push(chu_nhat(0.5, 0.5, 0.6, 0.6));
        let src = PdfDocument::from_bytes(&pdf).unwrap();
        assert_eq!(sua_trang_vung(&src, 1, &them).unwrap(), sua_trang_vung(&PdfDocument::from_bytes(&pdf).unwrap(), 1, &them).unwrap());
        assert_ne!(sua_trang_vung(&src, 1, &them).unwrap(), sua_trang_vung(&src, 1, &vung).unwrap());
    }

    #[test]
    fn tat_dinh_hai_lan_cung_byte() {
        let pdf = pdf_trang_day(&format!("/Width {W} /Height {H} /ColorSpace /DeviceRGB /BitsPerComponent 8"), &anh_rgb(W, H, &VET));
        let src = PdfDocument::from_bytes(&pdf).unwrap();
        let a = sua_trang_vung(&src, 1, &[vung_vet()]).unwrap();
        let b = sua_trang_vung(&PdfDocument::from_bytes(&pdf).unwrap(), 1, &[vung_vet()]).unwrap();
        assert_eq!(a, b);
    }
}
