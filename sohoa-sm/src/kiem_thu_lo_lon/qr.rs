//! Biến thể lô QR (`DEMA4_LO_1000_INDEX=qr`): tờ index là mã QR có nội dung `NAMSAO-TACH`, trộn với trang nhiễu.
//! Sinh mẫu: cùng 1000 đường dẫn của lô thường; trang index QR (cỡ, xoay, scan, vị trí, đầu/giữa/cuối, 1–2 tờ liên
//! tiếp hoặc rời), trang chữ thường, trang có Code 128 cùng giá trị (không phải index khi chọn QR), trang có QR khác
//! nội dung, trang ảnh nhiễu, và hồ sơ không có index.
//!
//! Đáp án (ghi cạnh `manifest.tsv`):
//! - `qr_nhan.tsv`: `duong_dan  trang  loai  bien_the` cho từng trang (loai: index / chu / ma128 / qr_khac / anh).
//!   `bien_the` của index: `kich|xoay|scan|vi`.
//! - `qr_van_ban.tsv`: `duong_dan  van_ban  trang` (trang gốc, 1-based, cách nhau bằng dấu phẩy). Mỗi tờ index cắt
//!   văn bản và bị bỏ; trang khác giữ nguyên thứ tự.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::time::Instant;

use miniz_oxide::deflate::compress_to_vec_zlib;
use zxingcpp::{BarcodeError, BarcodeFormat, Binarizer, ImageFormat, ImageView};

use super::{doc_mau, duong_dan_tep, goc_ra, moi_tep, Kho, Rng, Tep, HAT_GIONG, SO_FILE, TIEU_DE_MANIFEST};
use crate::chung::cau_hinh::{CauHinh, LoaiMa};
use crate::chung::pdf::render::render_rgb;
use crate::chung::phan_tich::phan_tich_trang::{lech_ky_tu, phan_tich_trang, LECH_MA_TOI_DA};
use crate::chuc_nang::tach_van_ban::core::nhan::{duong_dan_ghi, BangNhan, Nhan};
use crate::chuc_nang::tach_van_ban::core::phan_tich::gan_nhan;
use crate::chuc_nang::tach_van_ban::core::tach;

/// Nội dung mã index QR; trùng mã index mặc định của Cấu hình.
const MA_INDEX_QR: &str = "NAMSAO-TACH";
/// QR khác nội dung: không được nhận là index.
const MA_QR_KHAC: &str = "HOSO-KHAC-000123";
const DPI: f32 = 150.0;

// ---------------------------------------------------------------- Kế hoạch trang

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kich {
    To,
    Nho,
    RatNho,
}

impl Kich {
    /// Cạnh QR / cạnh ngắn của trang.
    fn ti_le(self) -> f32 {
        match self {
            Kich::To => 0.42,
            Kich::Nho => 0.20,
            Kich::RatNho => 0.10,
        }
    }
    fn ten(self) -> &'static str {
        match self {
            Kich::To => "to",
            Kich::Nho => "nho",
            Kich::RatNho => "rat_nho",
        }
    }
}

const VI_TRI: [&str; 6] = ["trai_tren", "phai_tren", "trai_duoi", "phai_duoi", "giua", "mep_tren"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct IndexQr {
    kich: Kich,
    xoay: u16,
    quet: bool,
    vi: usize,
}

impl IndexQr {
    fn bien_the(&self) -> String {
        format!("{}|{}|{}|{}", self.kich.ten(), self.xoay, if self.quet { "scan" } else { "sach" }, VI_TRI[self.vi])
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Loai {
    Chu,
    Ma128,
    QrKhac,
    Anh,
    Index(IndexQr),
}

impl Loai {
    fn ten(self) -> &'static str {
        match self {
            Loai::Chu => "chu",
            Loai::Ma128 => "ma128",
            Loai::QrKhac => "qr_khac",
            Loai::Anh => "anh",
            Loai::Index(_) => "index",
        }
    }
    fn bien_the(self) -> String {
        match self {
            Loai::Index(ix) => ix.bien_the(),
            _ => "-".into(),
        }
    }
}

fn hat_giong_ho_so(i: usize) -> u64 {
    (HAT_GIONG ^ (i as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15)).max(1)
}

fn chon_kich(r: &mut Rng) -> Kich {
    match r.duoi(100) {
        0..=39 => Kich::To,
        40..=74 => Kich::Nho,
        _ => Kich::RatNho,
    }
}

/// Vị trí trang index đơn: 10 % đầu, 10 % cuối, còn lại ngẫu nhiên.
fn vi_tri_don(r: &mut Rng, n: usize) -> usize {
    match r.duoi(20) {
        0 => 1,
        1 => n,
        _ => 1 + r.duoi(n as u64) as usize,
    }
}

/// Hồ sơ i: loại + khổ + ngang của từng trang (trang 1-based theo thứ tự). 15 % không có index; 60 % một tờ;
/// 10 % hai tờ liền nhau; 15 % hai tờ rời nhau.
fn ke_hoach(i: usize) -> Vec<(Loai, Kho, bool)> {
    let mut r = Rng(hat_giong_ho_so(i));
    let mut n = super::so_trang_mau(&mut r);
    let vi: Vec<usize> = match r.duoi(100) {
        0..=14 => Vec::new(),
        15..=74 => {
            n = n.max(3);
            vec![vi_tri_don(&mut r, n)]
        }
        75..=84 => {
            n = n.max(3);
            let p = 1 + r.duoi(n as u64 - 1) as usize;
            vec![p, p + 1]
        }
        _ => {
            n = n.max(4);
            let p1 = 1 + r.duoi(n as u64 - 2) as usize;
            let p2 = p1 + 2 + r.duoi((n - p1 - 1) as u64) as usize;
            vec![p1, p2]
        }
    };
    (1..=n)
        .map(|k| {
            if vi.contains(&k) {
                let kich = chon_kich(&mut r);
                let xoay = [0u16, 90, 180, 270][r.duoi(4) as usize];
                let quet = r.duoi(100) < 35;
                let vi = r.duoi(6) as usize;
                let ngang = r.duoi(100) < 20;
                (Loai::Index(IndexQr { kich, xoay, quet, vi }), Kho::A4, ngang)
            } else {
                let kho = super::chon_kho(&mut r);
                let ngang = r.duoi(100) < 30;
                let loai = match r.duoi(100) {
                    0..=87 => Loai::Chu,
                    88..=91 => Loai::Ma128,
                    92..=94 => Loai::QrKhac,
                    _ => Loai::Anh,
                };
                (loai, kho, ngang)
            }
        })
        .collect()
}

/// Văn bản dự kiến (trang gốc 1-based): tờ index cắt, các trang còn lại giữ nguyên thứ tự.
fn van_ban_qr(ke: &[(Loai, Kho, bool)]) -> Vec<Vec<usize>> {
    let mut ds = Vec::new();
    let mut dang = Vec::new();
    for (k, (loai, _, _)) in ke.iter().enumerate() {
        if let Loai::Index(_) = loai {
            if !dang.is_empty() {
                ds.push(std::mem::take(&mut dang));
            }
        } else {
            dang.push(k + 1);
        }
    }
    if !dang.is_empty() {
        ds.push(dang);
    }
    ds
}

// ---------------------------------------------------------------- Ảnh: mã vạch, canvas, nén

/// Mã vạch thành ảnh xám (1 byte/điểm), `scale 8` để cạnh module sắc nét trước khi thu về cỡ trang.
fn ma_vach(dinh_dang: BarcodeFormat, chu: &str) -> (Vec<u8>, usize, usize) {
    let ma = zxingcpp::create(dinh_dang).from_str(chu).expect("tạo mã vạch");
    let anh = ma.to_image_with(&zxingcpp::write().scale(8).add_quiet_zones(true)).expect("ghi ảnh mã vạch");
    let (w, h) = (anh.width() as usize, anh.height() as usize);
    let du = anh.data();
    assert_eq!(du.len(), w * h, "ảnh mã phải 1 byte/điểm");
    (du, w, h)
}

/// Xoay ảnh vuông `n`×`n` theo chiều kim đồng hồ 90°.
fn xoay_90(src: &[u8], n: usize) -> Vec<u8> {
    let mut d = vec![0u8; n * n];
    for y in 0..n {
        for x in 0..n {
            d[y * n + x] = src[(n - 1 - x) * n + y];
        }
    }
    d
}

/// Thu/phóng gần nhất (không khử răng cưa, như ảnh scan có module lệch pixel).
fn thu_ve_gan(src: &[u8], sw: usize, sh: usize, dw: usize, dh: usize) -> Vec<u8> {
    let mut d = vec![0u8; dw * dh];
    for y in 0..dh {
        for x in 0..dw {
            d[y * dw + x] = src[(y * sh / dh) * sw + x * sw / dw];
        }
    }
    d
}

fn dan(canvas: &mut [u8], cw: usize, src: &[u8], sz: usize, x0: usize, y0: usize) {
    for y in 0..sz {
        canvas[(y0 + y) * cw + x0..(y0 + y) * cw + x0 + sz].copy_from_slice(&src[y * sz..(y + 1) * sz]);
    }
}

/// Điểm/pt → pixel ở 150 dpi.
fn px(pt: f32) -> usize {
    (pt * DPI / 72.0).round() as usize
}

/// Nhiễu nhẹ + làm mờ 3×3 một lần: mô phỏng trang scan.
fn quet_gia_lap(xam: &mut [u8], w: usize, h: usize, r: &mut Rng) {
    let goc = xam.to_vec();
    for y in 0..h {
        for x in 0..w {
            let (mut s, mut c) = (0u32, 0u32);
            for dy in -1i32..=1 {
                for dx in -1i32..=1 {
                    let (xx, yy) = (x as i32 + dx, y as i32 + dy);
                    if xx >= 0 && yy >= 0 && (xx as usize) < w && (yy as usize) < h {
                        s += goc[yy as usize * w + xx as usize] as u32;
                        c += 1;
                    }
                }
            }
            xam[y * w + x] = (s / c) as u8;
        }
    }
    for v in xam.iter_mut() {
        let d = r.duoi(25) as i32 - 12;
        *v = (*v as i32 + d).clamp(0, 255) as u8;
    }
}

/// Ảnh đã nén để nhúng vào PDF: bytes + bộ lọc PDF.
struct AnhNhung {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    rong: usize,
    cao: usize,
    du_lieu: Vec<u8>,
    bo_loc: &'static str,
}

struct TrangSinh {
    w: u32,
    h: u32,
    chu: String,
    anh: Vec<AnhNhung>,
}

fn nen_flate(xam: &[u8]) -> Vec<u8> {
    compress_to_vec_zlib(xam, 6)
}

/// Trang index: canvas xám 150 dpi, QR đặt theo cỡ/vị trí, xoay; scan → nhiễu + mờ + JPEG q60, sạch → Flate.
fn trang_index(w: u32, h: u32, ix: IndexQr, r: &mut Rng) -> TrangSinh {
    let (wf, hf) = (w as f32, h as f32);
    let (cw, ch) = (px(wf), px(hf));
    let mut canvas = vec![255u8; cw * ch];
    let s_pt = ix.kich.ti_le() * wf.min(hf);
    let s_px = px(s_pt);
    let (ma, mw, _mh) = ma_vach(BarcodeFormat::QRCode, MA_INDEX_QR);
    let mut qr = ma;
    for _ in 0..ix.xoay / 90 {
        qr = xoay_90(&qr, mw);
    }
    let qr = thu_ve_gan(&qr, mw, mw, s_px, s_px);
    let (x0, y0) = match ix.vi {
        0 => (0.05 * wf, 0.05 * hf),
        1 => (0.95 * wf - s_pt, 0.05 * hf),
        2 => (0.05 * wf, 0.95 * hf - s_pt),
        3 => (0.95 * wf - s_pt, 0.95 * hf - s_pt),
        4 => ((wf - s_pt) / 2.0, (hf - s_pt) / 2.0),
        _ => ((wf - s_pt) / 2.0, 0.02 * hf),
    };
    dan(&mut canvas, cw, &qr, s_px, px(x0), px(y0));
    let anh = if ix.quet {
        quet_gia_lap(&mut canvas, cw, ch, r);
        let mut jpeg = Vec::new();
        jpeg_encoder::Encoder::new(&mut jpeg, 60)
            .encode(&canvas, cw as u16, ch as u16, jpeg_encoder::ColorType::Luma)
            .expect("mã hoá JPEG");
        AnhNhung { x: 0.0, y: 0.0, w: wf, h: hf, rong: cw, cao: ch, du_lieu: jpeg, bo_loc: "/DCTDecode" }
    } else {
        AnhNhung { x: 0.0, y: 0.0, w: wf, h: hf, rong: cw, cao: ch, du_lieu: nen_flate(&canvas), bo_loc: "/FlateDecode" }
    };
    TrangSinh { w, h, chu: String::new(), anh: vec![anh] }
}

/// Trang nội dung: chữ `HSxxxx TRANG k` (để đối chiếu trang gốc) + ảnh phụ theo loại.
fn trang_noi_dung(i: usize, k: usize, loai: Loai, w: u32, h: u32, r: &mut Rng) -> TrangSinh {
    let (wf, hf) = (w as f32, h as f32);
    let mut anh = Vec::new();
    let flate = |du: &[u8], rong: usize, cao: usize, x: f32, y: f32, w: f32, h: f32| AnhNhung {
        x,
        y,
        w,
        h,
        rong,
        cao,
        du_lieu: nen_flate(du),
        bo_loc: "/FlateDecode",
    };
    match loai {
        Loai::Ma128 => {
            let (du, mw, mh) = ma_vach(BarcodeFormat::Code128, MA_INDEX_QR);
            anh.push(flate(&du, mw, mh, 0.08 * wf, 0.06 * hf, 0.5 * wf, 0.08 * hf));
        }
        Loai::QrKhac => {
            let (du, mw, mh) = ma_vach(BarcodeFormat::QRCode, MA_QR_KHAC);
            let s = 0.2 * wf.min(hf);
            anh.push(flate(&du, mw, mh, 0.1 * wf, 0.5 * hf, s, s));
        }
        Loai::Anh => {
            let (rong, cao) = (200usize, 150usize);
            let du: Vec<u8> = (0..rong * cao)
                .map(|t| {
                    let x = t % rong;
                    ((x * 255 / rong) as i32 + r.duoi(60) as i32 - 30).clamp(0, 255) as u8
                })
                .collect();
            anh.push(flate(&du, rong, cao, 0.45 * wf, 0.3 * hf, 0.4 * wf, 0.3 * hf));
        }
        Loai::Chu | Loai::Index(_) => {}
    }
    TrangSinh { w, h, chu: format!("HS{i:04} TRANG {k}"), anh }
}

fn dung_trang(i: usize, k: usize, loai: Loai, kho: Kho, ngang: bool, r: &mut Rng) -> TrangSinh {
    let (w, h) = kho.kich_thuoc();
    let (w, h) = if ngang { (h, w) } else { (w, h) };
    match loai {
        Loai::Index(ix) => trang_index(w, h, ix, r),
        _ => trang_noi_dung(i, k, loai, w, h, r),
    }
}

// ---------------------------------------------------------------- PDF viết tay với ảnh

fn flux(them: &str, du: &[u8]) -> Vec<u8> {
    let mut v = format!("<< /Length {} {them} >>\nstream\n", du.len()).into_bytes();
    v.extend_from_slice(du);
    v.extend_from_slice(b"\nendstream");
    v
}

fn anh_obj(a: &AnhNhung) -> Vec<u8> {
    flux(
        &format!("/Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /DeviceGray /BitsPerComponent 8 /Filter {}", a.rong, a.cao, a.bo_loc),
        &a.du_lieu,
    )
}

/// PDF viết tay (bảng xref đầy đủ). Mỗi trang: MediaBox, chữ (nếu có) và các ảnh vẽ bằng `cm … Do`.
fn pdf_anh(trang: &[TrangSinh]) -> Vec<u8> {
    let n = trang.len();
    let mut obj: Vec<Vec<u8>> = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        Vec::new(),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
    ];
    let mut kids = Vec::new();
    for t in trang {
        let id_trang = obj.len() + 1;
        obj.push(Vec::new());
        let id_noi = obj.len() + 1;
        obj.push(Vec::new());
        let mut xo = String::new();
        let mut noi = String::new();
        if !t.chu.is_empty() {
            noi += &format!("BT /F1 24 Tf 72 720 Td ({}) Tj ET\n", t.chu);
        }
        for (j, a) in t.anh.iter().enumerate() {
            let id_anh = obj.len() + 1;
            obj.push(anh_obj(a));
            xo += &format!("/Im{j} {id_anh} 0 R ");
            noi += &format!("q {} 0 0 {} {} {} cm /Im{j} Do Q\n", a.w, a.h, a.x, a.y);
        }
        obj[id_noi - 1] = flux("", noi.as_bytes());
        obj[id_trang - 1] = format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {} {}] /Resources << /Font << /F1 3 0 R >> /XObject << {xo}>> >> /Contents {id_noi} 0 R >>",
            t.w, t.h
        )
        .into_bytes();
        kids.push(format!("{id_trang} 0 R"));
    }
    obj[1] = format!("<< /Type /Pages /Kids [{}] /Count {n} >>", kids.join(" ")).into_bytes();
    let mut ra = b"%PDF-1.4\n".to_vec();
    let mut vi_tri = Vec::with_capacity(obj.len());
    for (i, o) in obj.iter().enumerate() {
        vi_tri.push(ra.len());
        ra.extend(format!("{} 0 obj\n", i + 1).bytes());
        ra.extend_from_slice(o);
        ra.extend_from_slice(b"\nendobj\n");
    }
    let xref = ra.len();
    ra.extend(format!("xref\n0 {}\n0000000000 65535 f \n", obj.len() + 1).bytes());
    for v in vi_tri {
        ra.extend(format!("{v:010} 00000 n \n").bytes());
    }
    ra.extend(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", obj.len() + 1).bytes());
    ra
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chu() -> (Loai, Kho, bool) {
        (Loai::Chu, Kho::A4, false)
    }
    fn ix() -> (Loai, Kho, bool) {
        (Loai::Index(IndexQr { kich: Kich::To, xoay: 0, quet: false, vi: 0 }), Kho::A4, false)
    }

    /// Đáp án văn bản: tờ index cắt; index liền nhau chỉ cắt một lần; trang đầu/cuối là index không tạo văn bản rỗng.
    #[test]
    fn dap_an_van_ban_cat_tai_moi_to_index() {
        let ke = vec![ix(), chu(), chu(), ix(), ix(), chu(), ix()];
        assert_eq!(van_ban_qr(&ke), vec![vec![2, 3], vec![6]]);
        assert_eq!(van_ban_qr(&[chu(), chu()]), vec![vec![1, 2]], "không index → một văn bản");
        assert_eq!(van_ban_qr(&[ix(), ix()]), Vec::<Vec<usize>>::new(), "toàn index → không văn bản");
    }

    #[test]
    fn xoay_90_bon_lan_ve_nguyen_ban() {
        let n = 3;
        let goc: Vec<u8> = (0..(n * n) as u8).collect();
        let mut v = goc.clone();
        for _ in 0..4 {
            v = xoay_90(&v, n);
        }
        assert_eq!(v, goc);
        assert_eq!(xoay_90(&goc, n), vec![6, 3, 0, 7, 4, 1, 8, 5, 2], "chiều kim đồng hồ: góc dưới-trái lên góc trên-trái");
    }

    #[test]
    fn ke_hoach_dung_so_trang_va_toi_thieu() {
        for i in 0..200 {
            let ke = ke_hoach(i);
            let index: Vec<usize> = ke.iter().enumerate().filter(|(_, (l, _, _))| matches!(l, Loai::Index(_))).map(|(k, _)| k + 1).collect();
            assert!(index.len() <= 2, "hồ sơ {i}: tối đa 2 tờ index");
            if index.len() == 2 && index[1] == index[0] + 1 {
                assert!(ke.len() >= 3);
            }
            assert!(!ke.is_empty() && ke.len() <= 30, "hồ sơ {i}: {} trang", ke.len());
            assert_eq!(ke, ke_hoach(i), "cùng hạt giống → cùng kế hoạch");
        }
    }
}

// ---------------------------------------------------------------- Sinh mẫu QR

/// Ghi `manifest.tsv` (khổ từng trang, như lô thường), `qr_nhan.tsv` và `qr_van_ban.tsv` (đáp án).
pub(super) fn sinh_bo_mau_qr(goc: &Path) {
    let _ = std::fs::remove_dir_all(goc);
    std::fs::create_dir_all(goc).unwrap();
    let mut manifest = vec![TIEU_DE_MANIFEST.to_string()];
    let mut nhan = vec!["duong_dan\ttrang\tloai\tbien_the".to_string()];
    let mut van = vec!["duong_dan\tvan_ban\ttrang".to_string()];
    let (mut trang_tong, mut index_tong, mut ho_so_co_index) = (0usize, 0usize, 0usize);
    for i in 0..SO_FILE {
        let rel = duong_dan_tep(i);
        let duong = goc.join(&rel);
        std::fs::create_dir_all(duong.parent().unwrap()).unwrap();
        let ke = ke_hoach(i);
        let mut r = Rng(hat_giong_ho_so(i) ^ 0x5CA9_0000);
        let trang: Vec<TrangSinh> = ke.iter().enumerate().map(|(k, &(loai, kho, ngang))| dung_trang(i, k + 1, loai, kho, ngang, &mut r)).collect();
        std::fs::write(&duong, pdf_anh(&trang)).unwrap();
        let ma = ke
            .iter()
            .map(|(_, kho, ngang)| format!("{}{}", kho.ma(), if *ngang { "L" } else { "" }))
            .collect::<Vec<_>>()
            .join(",");
        manifest.push(format!("{rel}\tbinh_thuong\t{ma}"));
        for (k, (loai, _, _)) in ke.iter().enumerate() {
            nhan.push(format!("{rel}\t{}\t{}\t{}", k + 1, loai.ten(), loai.bien_the()));
            if let Loai::Index(_) = loai {
                index_tong += 1;
            }
        }
        if ke.iter().any(|(l, _, _)| matches!(l, Loai::Index(_))) {
            ho_so_co_index += 1;
        }
        for (v, trang_v) in van_ban_qr(&ke).iter().enumerate() {
            van.push(format!("{rel}\t{}\t{}", v + 1, trang_v.iter().map(|p| p.to_string()).collect::<Vec<_>>().join(",")));
        }
        trang_tong += ke.len();
    }
    std::fs::write(goc.join("manifest.tsv"), manifest.join("\n") + "\n").unwrap();
    std::fs::write(goc.join("qr_nhan.tsv"), nhan.join("\n") + "\n").unwrap();
    std::fs::write(goc.join("qr_van_ban.tsv"), van.join("\n") + "\n").unwrap();
    eprintln!("sinh QR: {SO_FILE} file, {trang_tong} trang, {index_tong} tờ index QR ở {ho_so_co_index} hồ sơ");
}

// ---------------------------------------------------------------- Kiểm thử tách bằng QR

/// Đáp án đọc từ `qr_nhan.tsv` / `qr_van_ban.tsv`: trang → (loại, biến thể); văn bản theo đường dẫn.
#[derive(Default)]
struct DapAn {
    nhan: BTreeMap<String, BTreeMap<usize, (String, String)>>,
    van: BTreeMap<String, Vec<Vec<usize>>>,
}

fn doc_dap_an(goc: &Path) -> DapAn {
    let nhan_txt = std::fs::read_to_string(goc.join("qr_nhan.tsv")).expect("chạy sinh_bo_mau với DEMA4_LO_1000_INDEX=qr");
    let van_txt = std::fs::read_to_string(goc.join("qr_van_ban.tsv")).expect("thiếu qr_van_ban.tsv");
    let mut d = DapAn::default();
    for dong in nhan_txt.lines().skip(1) {
        let c: Vec<&str> = dong.split('\t').collect();
        d.nhan.entry(c[0].to_string()).or_default().insert(c[1].parse().unwrap(), (c[2].to_string(), c[3].to_string()));
    }
    for dong in van_txt.lines().skip(1) {
        let c: Vec<&str> = dong.split('\t').collect();
        d.van.entry(c[0].to_string()).or_default().push(c[2].split(',').map(|s| s.parse().unwrap()).collect());
    }
    d
}

/// Trang gốc theo thứ tự trong file ra. Trang không có chữ `TRANG n` (tờ index quét, không có lớp chữ) ghi 0: đó là
/// trang lọt vào kết quả, phải bị đếm là trang thừa.
fn trang_goc_qr(p: &Path) -> Vec<usize> {
    let doc = mupdf::pdf::PdfDocument::open(p.to_str().unwrap()).unwrap();
    let n = doc.page_count().unwrap();
    (0..n)
        .map(|k| {
            let trang = doc.load_page(k).unwrap();
            let chu = trang.to_text_page(mupdf::TextPageFlags::empty()).unwrap().to_text().unwrap();
            super::so_sau_nhan(&chu, "TRANG ").unwrap_or(0)
        })
        .collect()
}

/// Đọc QR bằng bộ đọc zxing trực tiếp (không qua app): trần của thuật toán trên cùng ảnh 150 dpi.
fn doc_qr_thuan(trang: &mupdf::Page) -> Result<bool, String> {
    let xam = render_rgb(trang, DPI)?.sang_xam();
    let anh = ImageView::from_slice(&xam.du_lieu, xam.rong as u32, xam.cao as u32, ImageFormat::Lum).map_err(|e| format!("{e}"))?;
    let ds = zxingcpp::read().formats([BarcodeFormat::QRCode]).binarizer(Binarizer::LocalAverage).from(anh).map_err(|e| format!("{e}"))?;
    Ok(ds.iter().any(|m| matches!(m.error(), BarcodeError::None()) && lech_ky_tu(&m.text(), MA_INDEX_QR) <= LECH_MA_TOI_DA))
}

#[derive(Default, Clone, Copy)]
struct Dem {
    dung: usize,
    tong: usize,
}

impl Dem {
    fn them(&mut self, dung: bool) {
        self.tong += 1;
        self.dung += dung as usize;
    }
}

fn phan_tram(d: Dem) -> String {
    if d.tong == 0 {
        "-".into()
    } else {
        format!("{}/{} ({:.1} %)", d.dung, d.tong, 100.0 * d.dung as f64 / d.tong as f64)
    }
}

/// Chạy: phân tích theo Cấu hình QR (như app) → nhãn tự động → tách → so đáp án. Đo precision/recall index theo
/// biến thể; song song đo trần của bộ đọc QR thuần.
pub(super) fn tach_qr_chay() {
    let (goc, mut teps) = doc_mau();
    // Chạy thử: `DEMA4_QR_SO_FILE=50` chỉ lấy N hồ sơ đầu (đáp án vẫn theo đường dẫn)
    if let Some(n) = std::env::var("DEMA4_QR_SO_FILE").ok().and_then(|s| s.parse::<usize>().ok()) {
        teps.truncate(n);
        eprintln!("tach_qr: chạy thử {n} hồ sơ đầu");
    }
    let ra = goc_ra("tach_qr").join("tach_ra");
    let dap = doc_dap_an(&goc);
    // Cấu hình như khi người dùng chọn QR code: loại QR, chỉ quét mã (tắt dò trắng và hướng cho phép đo riêng)
    let ch = CauHinh { loai_ma: LoaiMa::Qr, quet_trang: false, quet_xoay: false, ..CauHinh::default() }.cau_hinh_phan_tich();

    let bd = Instant::now();
    let phan = moi_tep(&teps, |t: &Tep| {
        let doc = mupdf::Document::open(t.duong.to_str().unwrap()).map_err(|e| e.to_string())?;
        let n = doc.page_count().map_err(|e| e.to_string())?;
        let mut ds = Vec::new();
        for k in 0..n {
            let trang = doc.load_page(k).map_err(|e| e.to_string())?;
            let (kq, _) = phan_tich_trang(&trang, &ch, None, None)?;
            let nh = gan_nhan(&kq, &ch).nhan;
            ds.push((k as usize + 1, nh == Nhan::Index, doc_qr_thuan(&trang)?));
        }
        Ok(ds)
    });
    let tg_phan_tich = bd.elapsed();

    // Chẩn đoán: `DEMA4_QR_NHAN=tran` tách theo nhãn của bộ đọc QR thuần, để tách riêng lỗi nhận diện với lỗi tách
    let tach_theo_tran = std::env::var("DEMA4_QR_NHAN").as_deref() == Ok("tran");
    if tach_theo_tran {
        eprintln!("tach_qr: CHẨN ĐOÁN — tách theo nhãn trần bộ đọc QR thuần, không phải nhãn của app");
    }
    let mut bang: BangNhan = BangNhan::new();
    let mut loi_phan = Vec::new();
    let mut app_index = Dem::default();
    let mut tran_index = Dem::default();
    let mut theo_bien_the: BTreeMap<String, (Dem, Dem)> = BTreeMap::new();
    let mut fp: BTreeMap<&'static str, (usize, usize, usize)> = BTreeMap::new();
    let mut sai_app = Vec::new();
    for (idx, t) in teps.iter().enumerate() {
        let ds = match &phan[idx] {
            Ok(ds) => ds,
            Err(e) => {
                loi_phan.push(format!("{}: {e}", t.rel));
                continue;
            }
        };
        let Some(dap_trang) = dap.nhan.get(&t.rel) else {
            loi_phan.push(format!("{}: không có đáp án", t.rel));
            continue;
        };
        let n = ds.len();
        for &(p, app, spike) in ds {
            let (loai, bt) = dap_trang[&p].clone();
            let la_index = loai == "index";
            let loai_st: &'static str = match loai.as_str() {
                "chu" => "chu",
                "ma128" => "ma128",
                "qr_khac" => "qr_khac",
                "anh" => "anh",
                _ => "index",
            };
            if app || (tach_theo_tran && spike) {
                bang.entry(duong_dan_ghi(&goc, &t.duong)).or_default().insert(p, Nhan::Index);
            }
            if la_index {
                app_index.them(app);
                tran_index.them(spike);
                // Theo biến thể: kích | xoay | scan/sạch | vị trí trong hồ sơ | tờ index liền kề
                let phan_bt: Vec<&str> = bt.split('|').collect();
                let vi_trang = match p {
                    1 => "dau",
                    _ if p == n => "cuoi",
                    _ => "giua",
                };
                let dim = [
                    format!("kich:{}", phan_bt[0]),
                    format!("xoay:{}", phan_bt[1]),
                    format!("loai:{}", phan_bt[2]),
                    format!("vi_tri_tren_trang:{}", phan_bt[3]),
                    format!("vi_trang_hs:{vi_trang}"),
                ];
                for d in dim {
                    let e = theo_bien_the.entry(d).or_default();
                    e.0.them(app);
                    e.1.them(spike);
                }
                if !app {
                    sai_app.push(format!("{}:{p} index QR không nhận ({bt})", t.rel));
                }
            } else {
                let e = fp.entry(loai_st).or_insert((0, 0, 0));
                e.2 += 1;
                e.0 += app as usize;
                e.1 += spike as usize;
                if app {
                    sai_app.push(format!("{}:{p} {loai} bị nhận là index", t.rel));
                }
            }
        }
    }
    eprintln!("tach_qr: phân tích {} file trong {:.1}s", teps.len(), tg_phan_tich.as_secs_f64());
    eprintln!("tach_qr: recall index app={} | trần bộ đọc QR thuần={}", phan_tram(app_index), phan_tram(tran_index));
    for (k, (a, s)) in &theo_bien_the {
        eprintln!("tach_qr:   {k:<26} app {:<22} trần {}", phan_tram(*a), phan_tram(*s));
    }
    for (loai, (fp_app, fp_spike, tong)) in &fp {
        eprintln!("tach_qr:   nhận nhầm {loai:<8} app {fp_app}/{tong} | trần {fp_spike}/{tong}");
    }
    if !loi_phan.is_empty() {
        eprintln!("tach_qr: lỗi phân tích {} file {:?}", loi_phan.len(), &loi_phan[..loi_phan.len().min(5)]);
    }

    // Tách theo nhãn tự động của app (chỉ index)
    let pdf: Vec<std::path::PathBuf> = teps.iter().map(|t| t.duong.clone()).collect();
    let (ho_so, cb_ghep) = tach::ghep_ho_so(&pdf, bang, &goc, Default::default(), &goc);
    let bd = Instant::now();
    let kq = tach::tach_thu_muc(&goc, &ra, &ho_so, tach::MAU_TEN_MAC_DINH, &AtomicBool::new(false), &|_| {}).expect("tách lỗi");
    let tg_tach = bd.elapsed();

    let (mut van_dung, mut van_tong, mut trang_mat, mut trang_thua) = (0usize, 0usize, 0usize, 0usize);
    let mut sai_file = Vec::new();
    for t in &teps {
        let mong = dap.van.get(&t.rel).cloned().unwrap_or_default();
        let ra_file: Vec<Vec<usize>> = kq.dong.iter().filter(|d| d.file_vao == t.duong).map(|d| trang_goc_qr(&d.file_ra)).collect();
        van_tong += mong.len();
        let mut con = ra_file.clone();
        for v in &mong {
            if let Some(pos) = con.iter().position(|x| x == v) {
                con.remove(pos);
                van_dung += 1;
            }
        }
        // Đối chiếu theo số lần xuất hiện của từng trang: thiếu → mất, thừa (kể cả trang 0) → thừa
        let mut con_trang: BTreeMap<usize, i64> = BTreeMap::new();
        for p in mong.iter().flatten() {
            *con_trang.entry(*p).or_default() += 1;
        }
        let mut thua = 0usize;
        for p in ra_file.iter().flatten() {
            match con_trang.get_mut(p) {
                Some(c) if *c > 0 => *c -= 1,
                _ => thua += 1,
            }
        }
        let mat: usize = con_trang.values().filter(|c| **c > 0).map(|c| *c as usize).sum();
        trang_mat += mat;
        trang_thua += thua;
        if !con.is_empty() || mat > 0 || thua > 0 || ra_file.len() != mong.len() {
            sai_file.push(format!("{}: ra {ra_file:?} ≠ mong {mong:?}", t.rel));
        }
    }
    let tong_trang_ra: usize = kq.dong.iter().map(|d| d.so_trang).sum();
    eprintln!(
        "tach_qr: tách {:.1}s, hồ sơ {} · văn bản ra {} · văn bản đúng {van_dung}/{van_tong} · trang mất {trang_mat} · trang thừa {trang_thua} · trang ra {tong_trang_ra} · lỗi {} · cảnh báo ghép {}",
        tg_tach.as_secs_f64(), ho_so.len(), kq.dong.len(), kq.loi.len(), cb_ghep.len()
    );
    eprintln!("tach_qr: lệch app {} {:?}", sai_app.len(), &sai_app[..sai_app.len().min(8)]);
    eprintln!("tach_qr: lệch văn bản {} {:?}", sai_file.len(), &sai_file[..sai_file.len().min(5)]);

    assert!(loi_phan.is_empty(), "lỗi phân tích: {loi_phan:?}");
    assert!(sai_app.is_empty(), "{} trang index QR không được nhận đúng: {:?}", sai_app.len(), &sai_app[..sai_app.len().min(8)]);
    assert_eq!((van_dung, van_tong, trang_mat, trang_thua), (van_tong, van_tong, 0, 0), "văn bản / trang khớp đáp án");
    assert!(sai_file.is_empty(), "{} hồ sơ lệch: {:?}", sai_file.len(), &sai_file[..sai_file.len().min(5)]);
}
