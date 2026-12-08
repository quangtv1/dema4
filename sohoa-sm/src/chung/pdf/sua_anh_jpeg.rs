//! Sửa luồng ảnh JPEG (DCTDecode) theo khối: chỉ các khối DCT chạm vùng xoá được giải mã, tô, mã lại bằng
//! **bảng lượng tử gốc**; mọi khối khác giữ nguyên hệ số nên giải mã ra giống hệt. Luồng entropy được mã lại
//! toàn bộ với Huffman tối ưu (baseline/progressive, restart interval, số thành phần, hệ số lấy mẫu như gốc).
//!
//! Đọc/ghi hệ số đi qua libjpeg 9 đã link sẵn trong MuPDF (lớp C ở `c_ngoai/libjpeg-jctrans`, xem README.txt
//! ở đó): không có libjpeg thứ hai nên không trùng ký hiệu.
//!
//! Màu tô nằm trong **miền thành phần gốc** của ảnh (Y/Cb/Cr, xám, C/M/Y/K như lưu trong luồng), không qua RGB.

use std::ffi::{c_char, CStr};
use std::marker::PhantomData;

const TP_TOI_DA: usize = 4;
const CAP_LOI: usize = 256;

#[repr(C)]
struct TpC {
    h: i32,
    v: i32,
    dct_h: i32,
    dct_v: i32,
    rong_khoi: u32,
    cao_khoi: u32,
    luong_tu: [u16; 64],
}

#[repr(C)]
struct InfoC {
    rong: u32,
    cao: u32,
    so_tp: i32,
    khong_gian: i32,
    luy_tien: i32,
    h_max: i32,
    v_max: i32,
    tp: [TpC; TP_TOI_DA],
}

#[repr(C)]
struct SuaJpegC {
    _rieng: [u8; 0],
}

extern "C" {
    fn sua_jpeg_mo(data: *const u8, n: usize, loi: *mut c_char, cap_loi: usize) -> *mut SuaJpegC;
    fn sua_jpeg_dong(h: *mut SuaJpegC);
    fn sua_jpeg_thong_tin(h: *mut SuaJpegC, o: *mut InfoC, loi: *mut c_char, cap_loi: usize) -> i32;
    fn sua_jpeg_hang(h: *mut SuaJpegC, tp: i32, hang: u32) -> *mut i16;
    fn sua_jpeg_ghi(h: *mut SuaJpegC, out: *mut *const u8, n: *mut usize, loi: *mut c_char, cap_loi: usize) -> i32;
    fn sua_jpeg_ghi_xam(h: *mut SuaJpegC, out: *mut *const u8, n: *mut usize, loi: *mut c_char, cap_loi: usize) -> i32;
}

fn doc_loi(buf: &[c_char; CAP_LOI], mac_dinh: &str) -> String {
    // SAFETY: bộ đệm do lớp C luôn kết thúc bằng NUL (snprintf), không bao giờ vượt CAP_LOI.
    let s = unsafe { CStr::from_ptr(buf.as_ptr()) }.to_string_lossy().into_owned();
    if s.is_empty() {
        mac_dinh.to_owned()
    } else {
        s
    }
}

/// Hệ số DCT của một luồng JPEG đang mở (mượn `dct` trong suốt vòng đời).
struct HeSo<'a> {
    raw: *mut SuaJpegC,
    info: InfoC,
    _du_lieu: PhantomData<&'a [u8]>,
}

impl<'a> HeSo<'a> {
    fn mo(dct: &'a [u8]) -> Result<Self, String> {
        let mut loi = [0 as c_char; CAP_LOI];
        // SAFETY: `dct` sống suốt `'a`; libjpeg chỉ đọc. Lỗi libjpeg được lớp C bắt bằng setjmp.
        let raw = unsafe { sua_jpeg_mo(dct.as_ptr(), dct.len(), loi.as_mut_ptr(), CAP_LOI) };
        if raw.is_null() {
            return Err(format!("JPEG: {}", doc_loi(&loi, "không đọc được")));
        }
        // SAFETY: InfoC chỉ gồm số nguyên, mọi mẫu bit 0 đều hợp lệ; lớp C điền đầy.
        let mut info: InfoC = unsafe { std::mem::zeroed() };
        let ok = unsafe { sua_jpeg_thong_tin(raw, &mut info, loi.as_mut_ptr(), CAP_LOI) };
        let hs = HeSo { raw, info, _du_lieu: PhantomData };
        if ok == 0 {
            return Err(format!("JPEG: {}", doc_loi(&loi, "thiếu thông tin")));
        }
        Ok(hs)
    }

    fn so_tp(&self) -> usize {
        self.info.so_tp as usize
    }

    /// Hàng khối `hang` của thành phần `tp`: `rong_khoi * 64` hệ số (thứ tự tự nhiên, `v * 8 + u`), sửa tại chỗ.
    fn hang(&mut self, tp: usize, hang: u32) -> Result<&mut [i16], String> {
        // SAFETY: con trỏ nằm trong mảng ảo đã cấp đủ `rong_khoi * 64` phần tử, ổn định tới khi đóng `raw`;
        // mượn `&mut self` ngăn lấy hai hàng cùng lúc.
        let p = unsafe { sua_jpeg_hang(self.raw, tp as i32, hang) };
        if p.is_null() {
            return Err(format!("JPEG: không truy cập được hàng khối {hang} của thành phần {tp}"));
        }
        let n = self.info.tp[tp].rong_khoi as usize * 64;
        Ok(unsafe { std::slice::from_raw_parts_mut(p, n) })
    }

    fn ghi(&mut self) -> Result<Vec<u8>, String> {
        let mut loi = [0 as c_char; CAP_LOI];
        let mut p: *const u8 = std::ptr::null();
        let mut n = 0usize;
        // SAFETY: lớp C giữ bộ đệm kết quả trong `raw` tới lần ghi sau / khi đóng; ta chép ra ngay.
        let ok = unsafe { sua_jpeg_ghi(self.raw, &mut p, &mut n, loi.as_mut_ptr(), CAP_LOI) };
        if ok == 0 || p.is_null() {
            return Err(format!("JPEG: không ghi được: {}", doc_loi(&loi, "lỗi không rõ")));
        }
        Ok(unsafe { std::slice::from_raw_parts(p, n) }.to_vec())
    }
}

impl Drop for HeSo<'_> {
    fn drop(&mut self) {
        // SAFETY: `raw` hợp lệ, chỉ đóng một lần.
        unsafe { sua_jpeg_dong(self.raw) }
    }
}

/// Hình chữ nhật điểm ảnh nửa mở `[x0, x1) × [y0, y1)` (toạ độ ảnh, gốc trên-trái) chứa mặt nạ.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VungDiem {
    pub x0: u32,
    pub y0: u32,
    pub x1: u32,
    pub y1: u32,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct KetQuaSua {
    /// Khối có điểm nằm trong mặt nạ nhưng không trọn khối: giải mã, tô điểm, mã lại.
    pub khoi_mot_phan: u32,
    /// Khối nằm trọn trong mặt nạ: AC = 0, DC = màu tô (phẳng tuyệt đối).
    pub khoi_tron: u32,
}

/// Ma trận DCT 8×8 chuẩn hoá: `X = Cᵀ F C`, `F = C X Cᵀ`; hệ số DC = 8 × giá trị trung bình (như libjpeg).
struct MaTranDct([[f32; 8]; 8]);

impl MaTranDct {
    fn moi() -> Self {
        let mut c = [[0f32; 8]; 8];
        for (u, hang) in c.iter_mut().enumerate() {
            let he_so = if u == 0 { 0.5 * std::f64::consts::FRAC_1_SQRT_2 } else { 0.5 };
            for (x, o) in hang.iter_mut().enumerate() {
                *o = (he_so * (((2 * x + 1) as f64) * u as f64 * std::f64::consts::PI / 16.0).cos()) as f32;
            }
        }
        MaTranDct(c)
    }

    /// Hệ số (đã nhân bảng lượng tử) → mẫu điểm ảnh đã dịch về giữa 0 (chưa cộng 128).
    fn nghich(&self, f: &[f32; 64]) -> [f32; 64] {
        let c = &self.0;
        let mut t = [0f32; 64]; // t = Cᵀ · F
        for x in 0..8 {
            for v in 0..8 {
                t[x * 8 + v] = (0..8).map(|u| c[u][x] * f[u * 8 + v]).sum();
            }
        }
        let mut ra = [0f32; 64]; // ra = t · C
        for x in 0..8 {
            for y in 0..8 {
                ra[x * 8 + y] = (0..8).map(|v| t[x * 8 + v] * c[v][y]).sum();
            }
        }
        ra
    }

    /// Mẫu (đã trừ 128) → hệ số chưa lượng tử.
    fn thuan(&self, x: &[f32; 64]) -> [f32; 64] {
        let c = &self.0;
        let mut t = [0f32; 64]; // t = C · X
        for u in 0..8 {
            for y in 0..8 {
                t[u * 8 + y] = (0..8).map(|i| c[u][i] * x[i * 8 + y]).sum();
            }
        }
        let mut ra = [0f32; 64]; // ra = t · Cᵀ
        for u in 0..8 {
            for v in 0..8 {
                ra[u * 8 + v] = (0..8).map(|j| t[u * 8 + j] * c[v][j]).sum();
            }
        }
        ra
    }
}

fn lam_tron_he_so(f: f32, q: u16) -> i16 {
    (f / f32::from(q.max(1))).round().clamp(-2047.0, 2047.0) as i16
}

/// Sửa `dct` (luồng JPEG thô của ảnh `rong × cao`): điểm `(x, y)` trong `vung` mà `mat_na(x, y)` đúng được tô
/// bằng `mau_to` (một giá trị 0..=255 cho mỗi thành phần gốc, theo thứ tự thành phần của luồng).
///
/// Thành phần lấy mẫu thấp (chroma 4:2:0…): điểm chroma bị tô khi **bất kỳ** điểm sáng nào nó phủ nằm trong mặt nạ.
/// Lỗi (không đọc/ghi được, 12 bit, kích thước lệch…) trả `Err`; người gọi nên giữ luồng cũ.
pub fn sua_jpeg(
    dct: &[u8],
    rong: u32,
    cao: u32,
    vung: VungDiem,
    mat_na: impl Fn(u32, u32) -> bool,
    mau_to: &[u8],
) -> Result<(Vec<u8>, KetQuaSua), String> {
    let mut hs = HeSo::mo(dct)?;
    if hs.info.rong != rong || hs.info.cao != cao {
        return Err(format!("JPEG {}×{} lệch khai báo {rong}×{cao}", hs.info.rong, hs.info.cao));
    }
    if mau_to.len() != hs.so_tp() {
        return Err(format!("màu tô có {} thành phần, JPEG có {}", mau_to.len(), hs.so_tp()));
    }
    let vung = VungDiem { x0: vung.x0.min(rong), y0: vung.y0.min(cao), x1: vung.x1.min(rong), y1: vung.y1.min(cao) };
    let mut kq = KetQuaSua::default();
    if vung.x0 < vung.x1 && vung.y0 < vung.y1 {
        let dct8 = MaTranDct::moi();
        for (tp, &mau) in mau_to.iter().enumerate() {
            sua_thanh_phan(&mut hs, tp, rong, cao, vung, &mat_na, mau, &dct8, &mut kq)?;
        }
    }
    Ok((hs.ghi()?, kq))
}

#[allow(clippy::too_many_arguments)]
fn sua_thanh_phan(
    hs: &mut HeSo<'_>,
    tp: usize,
    rong: u32,
    cao: u32,
    vung: VungDiem,
    mat_na: &impl Fn(u32, u32) -> bool,
    mau: u8,
    dct8: &MaTranDct,
    kq: &mut KetQuaSua,
) -> Result<(), String> {
    let t = &hs.info.tp[tp];
    if t.dct_h != 8 || t.dct_v != 8 {
        return Err("JPEG dùng khối DCT khác 8×8".into());
    }
    if t.h <= 0 || t.v <= 0 || hs.info.h_max % t.h != 0 || hs.info.v_max % t.v != 0 {
        return Err("JPEG có hệ số lấy mẫu không nguyên".into());
    }
    let (sx, sy) = ((hs.info.h_max / t.h) as u32, (hs.info.v_max / t.v) as u32);
    let (rong_khoi, cao_khoi, q) = (t.rong_khoi, t.cao_khoi, t.luong_tu);
    // Khoảng điểm của thành phần này chạm vùng (toạ độ thành phần), rồi quy ra khối
    let (cx0, cx1) = (vung.x0 / sx, vung.x1.div_ceil(sx));
    let (cy0, cy1) = (vung.y0 / sy, vung.y1.div_ceil(sy));
    let (bx0, bx1) = (cx0 / 8, cx1.div_ceil(8).min(rong_khoi));
    let (by0, by1) = (cy0 / 8, cy1.div_ceil(8).min(cao_khoi));
    let dc_phang = lam_tron_he_so((f32::from(mau) - 128.0) * 8.0, q[0]);

    for by in by0..by1 {
        let hang = hs.hang(tp, by)?;
        for bx in bx0..bx1 {
            let khoi: &mut [i16] = &mut hang[bx as usize * 64..bx as usize * 64 + 64];
            // Phân loại 64 điểm của khối: ngoài ảnh (đệm) / trong ảnh không bị tô / trong ảnh bị tô
            let mut tren = [false; 64];
            let (mut so_trong, mut so_tren) = (0u32, 0u32);
            for v in 0..8u32 {
                let cy = by * 8 + v;
                for u in 0..8u32 {
                    let cx = bx * 8 + u;
                    let (x_dau, y_dau) = (cx * sx, cy * sy);
                    if x_dau >= rong || y_dau >= cao {
                        continue;
                    }
                    so_trong += 1;
                    let (x_cuoi, y_cuoi) = (((cx + 1) * sx).min(rong), ((cy + 1) * sy).min(cao));
                    let bi_to = (y_dau.max(vung.y0)..y_cuoi.min(vung.y1))
                        .any(|y| (x_dau.max(vung.x0)..x_cuoi.min(vung.x1)).any(|x| mat_na(x, y)));
                    if bi_to {
                        tren[(v * 8 + u) as usize] = true;
                        so_tren += 1;
                    }
                }
            }
            if so_tren == 0 {
                continue;
            }
            if so_tren == so_trong {
                khoi.fill(0);
                khoi[0] = dc_phang;
                kq.khoi_tron += 1;
                continue;
            }
            let mut f = [0f32; 64];
            for (i, o) in f.iter_mut().enumerate() {
                *o = f32::from(khoi[i]) * f32::from(q[i]);
            }
            let mut mau_diem = dct8.nghich(&f);
            for (i, m) in mau_diem.iter_mut().enumerate() {
                if tren[i] {
                    *m = f32::from(mau) - 128.0;
                }
            }
            let moi = dct8.thuan(&mau_diem);
            for i in 0..64 {
                khoi[i] = lam_tron_he_so(moi[i], q[i]);
            }
            kq.khoi_mot_phan += 1;
        }
    }
    Ok(())
}

/// Không gian màu libjpeg nhận ra từ luồng (miền của các thành phần lưu trong luồng).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KhongGianJpeg {
    Xam,
    Rgb,
    YCbCr,
    Cmyk,
    Ycck,
    Khac,
}

/// Kích thước + thành phần của luồng JPEG.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThongTinJpeg {
    pub rong: u32,
    pub cao: u32,
    pub so_tp: usize,
    pub khong_gian: KhongGianJpeg,
}

fn khong_gian_tu_ma(m: i32) -> KhongGianJpeg {
    match m {
        1 => KhongGianJpeg::Xam,
        2 => KhongGianJpeg::Rgb,
        3 => KhongGianJpeg::YCbCr,
        4 => KhongGianJpeg::Cmyk,
        5 => KhongGianJpeg::Ycck,
        _ => KhongGianJpeg::Khac,
    }
}

/// Thông tin luồng + **màu giấy** theo miền thành phần gốc: trung vị (theo thành phần) của giá trị trung bình khối
/// (DC) trong dải giữa-phải của ảnh (dòng 1/3–2/3, cột 1/2–3/4 — cùng dải với `mau_nen` của Xóa ghim). Không giải mã
/// điểm ảnh; dải rỗng (ảnh quá nhỏ) → `mac_dinh`.
pub fn phan_tich_jpeg(dct: &[u8], mac_dinh: &[u8]) -> Result<(ThongTinJpeg, Vec<u8>), String> {
    let mut hs = HeSo::mo(dct)?;
    let tt = ThongTinJpeg { rong: hs.info.rong, cao: hs.info.cao, so_tp: hs.so_tp(), khong_gian: khong_gian_tu_ma(hs.info.khong_gian) };
    if mac_dinh.len() != tt.so_tp {
        return Err(format!("màu mặc định có {} thành phần, JPEG có {}", mac_dinh.len(), tt.so_tp));
    }
    let (x0, x1, y0, y1) = (tt.rong / 2, 3 * tt.rong / 4, tt.cao / 3, 2 * tt.cao / 3);
    let mut mau = mac_dinh.to_vec();
    if x0 >= x1 || y0 >= y1 {
        return Ok((tt, mau));
    }
    for (tp, m) in mau.iter_mut().enumerate() {
        let t = &hs.info.tp[tp];
        if t.dct_h != 8 || t.dct_v != 8 || t.h <= 0 || t.v <= 0 || hs.info.h_max % t.h != 0 || hs.info.v_max % t.v != 0 {
            continue;
        }
        let (sx, sy) = ((hs.info.h_max / t.h) as u32, (hs.info.v_max / t.v) as u32);
        let (rong_khoi, cao_khoi, q0) = (t.rong_khoi, t.cao_khoi, i32::from(t.luong_tu[0]));
        let (bx0, bx1) = ((x0 / sx) / 8, ((x1.div_ceil(sx)).div_ceil(8)).min(rong_khoi));
        let (by0, by1) = ((y0 / sy) / 8, ((y1.div_ceil(sy)).div_ceil(8)).min(cao_khoi));
        let mut tb: Vec<i32> = Vec::new();
        for by in by0..by1 {
            let hang = hs.hang(tp, by)?;
            for bx in bx0..bx1 {
                let dc = i32::from(hang[bx as usize * 64]) * q0;
                tb.push((dc as f32 / 8.0 + 128.0).round().clamp(0.0, 255.0) as i32);
            }
        }
        if !tb.is_empty() {
            tb.sort_unstable();
            *m = tb[tb.len() / 2] as u8;
        }
    }
    Ok((tt, mau))
}

// --- Dùng cho nén ảnh khi Tách (`nen_anh`): đọc thông tin, duyệt khối, ghi lại không mất / thành xám ---

/// Kích thước + thành phần của luồng JPEG, không đọc hệ số.
pub(super) fn doc_thong_tin(dct: &[u8]) -> Result<ThongTinJpeg, String> {
    let hs = HeSo::mo(dct)?;
    Ok(ThongTinJpeg { rong: hs.info.rong, cao: hs.info.cao, so_tp: hs.so_tp(), khong_gian: khong_gian_tu_ma(hs.info.khong_gian) })
}

/// Mã lại luồng bằng Huffman tối ưu, hệ số / bảng lượng tử giữ nguyên (điểm ảnh giải mã ra giống hệt).
pub(super) fn ghi_lai_toi_uu(dct: &[u8]) -> Result<Vec<u8>, String> {
    HeSo::mo(dct)?.ghi()
}

/// JPEG YCbCr → JPEG xám từ hệ số kênh Y (không giải mã điểm ảnh).
pub(super) fn ghi_xam(dct: &[u8]) -> Result<Vec<u8>, String> {
    let mut hs = HeSo::mo(dct)?;
    let mut loi = [0 as c_char; CAP_LOI];
    let mut p: *const u8 = std::ptr::null();
    let mut n = 0usize;
    // SAFETY: như `HeSo::ghi`; bộ đệm kết quả do lớp C giữ tới khi đóng `raw`, ta chép ra ngay.
    let ok = unsafe { sua_jpeg_ghi_xam(hs.raw, &mut p, &mut n, loi.as_mut_ptr(), CAP_LOI) };
    if ok == 0 || p.is_null() {
        return Err(format!("JPEG: không ghi được ảnh xám: {}", doc_loi(&loi, "lỗi không rõ")));
    }
    Ok(unsafe { std::slice::from_raw_parts(p, n) }.to_vec())
}

/// Duyệt từng khối DCT của các thành phần từ `tu_tp` trở đi: `f(thành phần, hệ số 64, bảng lượng tử 64)`.
pub(super) fn duyet_khoi(dct: &[u8], tu_tp: usize, mut f: impl FnMut(usize, &[i16], &[u16; 64])) -> Result<(), String> {
    let mut hs = HeSo::mo(dct)?;
    for tp in tu_tp..hs.so_tp() {
        let (rk, ck, q) = (hs.info.tp[tp].rong_khoi as usize, hs.info.tp[tp].cao_khoi, hs.info.tp[tp].luong_tu);
        for by in 0..ck {
            let hang = hs.hang(tp, by)?;
            for bx in 0..rk {
                f(tp, &hang[bx * 64..bx * 64 + 64], &q);
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use jpeg_encoder::{ColorType, Encoder, SamplingFactor};

    const RONG: u32 = 203; // lẻ so với khối 8 và MCU 16: kiểm đệm mép phải/dưới
    const CAO: u32 = 149;
    const PAPER_Y: u8 = 245;

    #[derive(Clone, Copy, Debug)]
    enum Kieu {
        Mau420,
        Mau444,
        Mau422,
        Xam,
        Mau420LuyTien,
        Mau420Restart,
        Cmyk,
    }

    /// Ảnh tổng hợp: nền giấy sáng có vân + nhiễu tất định, vài nét tối (giả vết ghim), kênh `n` byte/điểm.
    fn diem_anh(x: u32, y: u32, n: usize) -> Vec<u8> {
        let nhieu = ((x.wrapping_mul(2654435761) ^ y.wrapping_mul(40503)).wrapping_add(x * y) >> 7) % 9;
        let nen = 200 + ((x / 7 + y / 5) % 30) + nhieu;
        let toi = (60..90).contains(&x) && (40..55).contains(&y) || (x as i32 - 120).abs() + (y as i32 - 100).abs() < 14;
        let g = if toi { 40 + nhieu } else { nen };
        let g = g.min(255) as u8;
        match n {
            1 => vec![g],
            3 => vec![g, g.saturating_sub((x % 11) as u8), g.saturating_sub((y % 17) as u8)],
            _ => vec![g, g / 2, g / 3, (x % 5) as u8],
        }
    }

    fn tao_jpeg(kieu: Kieu, chat_luong: u8) -> Vec<u8> {
        let (n, mau) = match kieu {
            Kieu::Xam => (1, ColorType::Luma),
            Kieu::Cmyk => (4, ColorType::Cmyk),
            _ => (3, ColorType::Rgb),
        };
        let mut px = Vec::new();
        for y in 0..CAO {
            for x in 0..RONG {
                px.extend(diem_anh(x, y, n));
            }
        }
        let mut ra = Vec::new();
        let mut enc = Encoder::new(&mut ra, chat_luong);
        match kieu {
            Kieu::Mau420 | Kieu::Mau420LuyTien | Kieu::Mau420Restart => enc.set_sampling_factor(SamplingFactor::F_2_2),
            Kieu::Mau422 => enc.set_sampling_factor(SamplingFactor::F_2_1),
            Kieu::Mau444 => enc.set_sampling_factor(SamplingFactor::F_1_1),
            _ => {}
        }
        if matches!(kieu, Kieu::Mau420LuyTien) {
            enc.set_progressive(true);
        }
        if matches!(kieu, Kieu::Mau420Restart) {
            enc.set_restart_interval(5);
        }
        enc.encode(&px, RONG as u16, CAO as u16, mau).unwrap();
        ra
    }

    /// Toàn bộ hệ số: [thành phần] → (rộng khối, cao khối, hệ số).
    fn doc_toan_bo(dct: &[u8]) -> Vec<(u32, u32, Vec<i16>)> {
        let mut hs = HeSo::mo(dct).unwrap();
        (0..hs.so_tp())
            .map(|tp| {
                let (r, c) = (hs.info.tp[tp].rong_khoi, hs.info.tp[tp].cao_khoi);
                let mut v = Vec::new();
                for by in 0..c {
                    v.extend_from_slice(hs.hang(tp, by).unwrap());
                }
                (r, c, v)
            })
            .collect()
    }

    fn mau_to_cho(kieu: Kieu) -> Vec<u8> {
        match kieu {
            Kieu::Xam => vec![PAPER_Y],
            Kieu::Cmyk => vec![30, 143, 180, 253], // jpeg-encoder lưu CMYK đảo (kiểu Adobe)
            _ => vec![PAPER_Y, 128, 128],
        }
    }

    const VUNG: VungDiem = VungDiem { x0: 52, y0: 33, x1: 131, y1: 108 };

    /// Mặt nạ hình thoi nằm trong `VUNG`, che cả nét tối hình chữ nhật và hình thoi gốc.
    fn mat_na_thoi(x: u32, y: u32) -> bool {
        (VUNG.x0..VUNG.x1).contains(&x) && (VUNG.y0..VUNG.y1).contains(&y) && (x as i32 - 91).abs() * 3 / 4 + (y as i32 - 70).abs() < 38
    }

    const TAT_CA: [Kieu; 7] =
        [Kieu::Mau420, Kieu::Mau444, Kieu::Mau422, Kieu::Xam, Kieu::Mau420LuyTien, Kieu::Mau420Restart, Kieu::Cmyk];

    #[test]
    fn khoi_khong_cham_giu_nguyen_he_so_khoi_tron_phang() {
        for kieu in TAT_CA {
            let goc = tao_jpeg(kieu, 90);
            let (ra, kq) = sua_jpeg(&goc, RONG, CAO, VUNG, mat_na_thoi, &mau_to_cho(kieu)).unwrap();
            assert!(kq.khoi_tron > 0 && kq.khoi_mot_phan > 0, "{kieu:?}: {kq:?}");
            let (a, b) = (doc_toan_bo(&goc), doc_toan_bo(&ra));
            let h = HeSo::mo(&goc).unwrap();
            let (h_max, v_max) = (h.info.h_max as u32, h.info.v_max as u32);
            for (tp, ((rk, ck, ha), (_, _, hb))) in a.iter().zip(&b).enumerate() {
                let (sx, sy) = (h_max / h.info.tp[tp].h as u32, v_max / h.info.tp[tp].v as u32);
                for by in 0..*ck {
                    for bx in 0..*rk {
                        // Khối chạm mặt nạ nếu có điểm sáng (trong ảnh) của nó nằm trong mặt nạ
                        let mut cham = false;
                        let mut tron = true;
                        let mut co_diem = false;
                        for v in 0..8 {
                            for u in 0..8 {
                                let (x0, y0) = ((bx * 8 + u) * sx, (by * 8 + v) * sy);
                                if x0 >= RONG || y0 >= CAO {
                                    continue;
                                }
                                co_diem = true;
                                let bi = (y0..((y0 + sy).min(CAO)))
                                    .any(|y| (x0..((x0 + sx).min(RONG))).any(|x| mat_na_thoi(x, y)));
                                cham |= bi;
                                tron &= bi;
                            }
                        }
                        let i = ((by * rk + bx) * 64) as usize;
                        let (kha, khb) = (&ha[i..i + 64], &hb[i..i + 64]);
                        if !cham {
                            assert_eq!(kha, khb, "{kieu:?} tp{tp} khối ({bx},{by}) không chạm mà đổi");
                        } else if tron && co_diem {
                            assert!(khb[1..].iter().all(|&c| c == 0), "{kieu:?} tp{tp} khối ({bx},{by}) trọn mà còn AC");
                        }
                    }
                }
            }
        }
    }

    /// Giải mã bằng zune-jpeg: mảng điểm xen kẽ, `n` kênh.
    fn giai_ma(dct: &[u8]) -> (Vec<u8>, usize) {
        use zune_core::bytestream::ZCursor;
        let mut gm = zune_jpeg::JpegDecoder::new(ZCursor::new(dct));
        let px = gm.decode().unwrap();
        let n = px.len() / (RONG * CAO) as usize;
        (px, n)
    }

    #[test]
    fn diem_anh_ngoai_khoi_cham_giong_het_va_trong_vung_xap_xi_mau_to() {
        for kieu in [Kieu::Mau420, Kieu::Mau444, Kieu::Mau422, Kieu::Xam, Kieu::Mau420LuyTien, Kieu::Mau420Restart] {
            let goc = tao_jpeg(kieu, 90);
            let (ra, _) = sua_jpeg(&goc, RONG, CAO, VUNG, mat_na_thoi, &mau_to_cho(kieu)).unwrap();
            let ((pa, n), (pb, n2)) = (giai_ma(&goc), giai_ma(&ra));
            assert_eq!(n, n2);
            // Vùng ảnh hưởng: VUNG nới ra theo lưới MCU 16 rồi thêm 4 điểm (chroma lân cận khi phóng to)
            let (ax0, ay0) = ((VUNG.x0 / 16 * 16).saturating_sub(4), (VUNG.y0 / 16 * 16).saturating_sub(4));
            let (ax1, ay1) = (VUNG.x1.div_ceil(16) * 16 + 4, VUNG.y1.div_ceil(16) * 16 + 4);
            let (mut tong_lech, mut so_lech, mut lech_max) = (0u32, 0u32, 0u32);
            let (mut tong_ben_trong, mut so_ben_trong) = (0u32, 0u32);
            for y in 0..CAO {
                for x in 0..RONG {
                    let i = ((y * RONG + x) as usize) * n;
                    if x < ax0 || x >= ax1 || y < ay0 || y >= ay1 {
                        assert_eq!(pa[i..i + n], pb[i..i + n], "{kieu:?}: điểm ({x},{y}) ngoài vùng ảnh hưởng đã đổi");
                    } else if mat_na_thoi(x, y) {
                        // Xám trung bình của điểm (RGB đã gần xám vì Cb = Cr = 128)
                        let g = pb[i..i + n].iter().map(|&v| u32::from(v)).sum::<u32>() / n as u32;
                        let d = g.abs_diff(u32::from(PAPER_Y));
                        tong_lech += d;
                        so_lech += 1;
                        lech_max = lech_max.max(d);
                        // Điểm sâu trong mặt nạ (cách mép ≥ 12): phải phẳng
                        if (x as i32 - 91).abs() * 3 / 4 + (y as i32 - 70).abs() < 26 {
                            tong_ben_trong += d;
                            so_ben_trong += 1;
                        }
                    }
                }
            }
            assert!(so_lech > 1000);
            assert!(tong_ben_trong / so_ben_trong.max(1) <= 2, "{kieu:?}: lõi mặt nạ chưa phẳng");
            assert!(tong_lech / so_lech <= 6, "{kieu:?}: sai số trung bình {}", tong_lech / so_lech);
            assert!(lech_max <= 60, "{kieu:?}: sai số lớn nhất {lech_max}");
        }
    }

    #[test]
    fn dung_luong_khong_vuot_goc_cong_2_phan_tram() {
        for kieu in TAT_CA {
            for chat_luong in [60, 90] {
                let goc = tao_jpeg(kieu, chat_luong);
                let (ra, _) = sua_jpeg(&goc, RONG, CAO, VUNG, mat_na_thoi, &mau_to_cho(kieu)).unwrap();
                let (khong_doi, _) = sua_jpeg(&goc, RONG, CAO, VUNG, |_, _| false, &mau_to_cho(kieu)).unwrap();
                assert!(khong_doi.len() * 100 <= goc.len() * 102, "{kieu:?} q{chat_luong}: mã lại không đổi gì mà {} → {}", goc.len(), khong_doi.len());
                assert!(ra.len() * 100 <= goc.len() * 102, "{kieu:?} q{chat_luong}: {} → {}", goc.len(), ra.len());
            }
        }
    }

    #[test]
    fn giu_dang_luy_tien_va_restart_va_so_thanh_phan() {
        for kieu in TAT_CA {
            let goc = tao_jpeg(kieu, 85);
            let (ra, _) = sua_jpeg(&goc, RONG, CAO, VUNG, mat_na_thoi, &mau_to_cho(kieu)).unwrap();
            let (a, b) = (HeSo::mo(&goc).unwrap(), HeSo::mo(&ra).unwrap());
            assert_eq!(a.info.luy_tien, b.info.luy_tien, "{kieu:?}");
            assert_eq!((a.info.so_tp, a.info.h_max, a.info.v_max), (b.info.so_tp, b.info.h_max, b.info.v_max), "{kieu:?}");
            for tp in 0..a.so_tp() {
                assert_eq!(a.info.tp[tp].luong_tu, b.info.tp[tp].luong_tu, "{kieu:?}: bảng lượng tử phải giữ nguyên");
                assert_eq!((a.info.tp[tp].h, a.info.tp[tp].v), (b.info.tp[tp].h, b.info.tp[tp].v));
            }
            let co_dri = |d: &[u8]| d.windows(2).any(|w| w == [0xFF, 0xDD]);
            assert_eq!(co_dri(&goc), co_dri(&ra), "{kieu:?}: restart interval");
        }
    }

    #[test]
    fn loi_dau_vao_tra_err_khong_panic() {
        let goc = tao_jpeg(Kieu::Mau420, 90);
        let mn = |_: u32, _: u32| true;
        assert!(sua_jpeg(b"khong phai jpeg", RONG, CAO, VUNG, mn, &[0, 0, 0]).is_err());
        let _ = sua_jpeg(&goc[..goc.len() / 3], RONG, CAO, VUNG, mn, &[0, 0, 0]); // cắt cụt: libjpeg tự bù, chỉ cần không panic/treo
        assert!(sua_jpeg(&goc, RONG + 1, CAO, VUNG, mn, &[245, 128, 128]).is_err(), "kích thước lệch");
        assert!(sua_jpeg(&goc, RONG, CAO, VUNG, mn, &[245]).is_err(), "sai số thành phần");
    }

    #[test]
    fn vung_rong_hoac_ngoai_anh_khong_doi_he_so() {
        let goc = tao_jpeg(Kieu::Mau420, 90);
        let ngoai = VungDiem { x0: RONG + 10, y0: 0, x1: RONG + 50, y1: 50 };
        let (ra, kq) = sua_jpeg(&goc, RONG, CAO, ngoai, |_, _| true, &[245, 128, 128]).unwrap();
        assert_eq!(kq, KetQuaSua::default());
        assert_eq!(doc_toan_bo(&goc), doc_toan_bo(&ra));
    }

    #[test]
    fn to_ca_anh_ra_phang_toan_bo() {
        let goc = tao_jpeg(Kieu::Mau420, 90);
        let tat = VungDiem { x0: 0, y0: 0, x1: RONG, y1: CAO };
        let (ra, kq) = sua_jpeg(&goc, RONG, CAO, tat, |_, _| true, &[PAPER_Y, 128, 128]).unwrap();
        assert_eq!(kq.khoi_mot_phan, 0);
        let (pb, n) = giai_ma(&ra);
        assert!(pb.chunks(n).all(|p| p.iter().all(|&v| v.abs_diff(PAPER_Y) <= 2)));
        assert!(ra.len() < goc.len() / 5);
    }

    // --- MuPDF (bộ vẽ của app) giải mã luồng sau sửa ---

    fn pdf_mot_anh(jpeg: &[u8], khong_gian: &str, decode: &str) -> Vec<u8> {
        let mut ra: Vec<u8> = b"%PDF-1.5\n".to_vec();
        let mut vt = Vec::new();
        let nd = format!("q {RONG} 0 0 {CAO} 0 0 cm /Im0 Do Q");
        let mut them = |ra: &mut Vec<u8>, noi_dung: &[u8]| {
            vt.push(ra.len());
            ra.extend_from_slice(noi_dung);
        };
        them(&mut ra, b"1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n");
        them(&mut ra, b"2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n");
        them(
            &mut ra,
            format!("3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {RONG} {CAO}] /Contents 4 0 R /Resources << /XObject << /Im0 5 0 R >> >> >>\nendobj\n")
                .as_bytes(),
        );
        them(&mut ra, format!("4 0 obj\n<< /Length {} >>\nstream\n{nd}\nendstream\nendobj\n", nd.len()).as_bytes());
        let mut anh = format!(
            "5 0 obj\n<< /Type /XObject /Subtype /Image /Width {RONG} /Height {CAO} /ColorSpace /{khong_gian} /BitsPerComponent 8 {decode} /Filter /DCTDecode /Length {} >>\nstream\n",
            jpeg.len()
        )
        .into_bytes();
        anh.extend_from_slice(jpeg);
        anh.extend_from_slice(b"\nendstream\nendobj\n");
        them(&mut ra, &anh);
        let xref = ra.len();
        ra.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", vt.len() + 1).as_bytes());
        for o in &vt {
            ra.extend_from_slice(format!("{o:010} 00000 n \n").as_bytes());
        }
        ra.extend_from_slice(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", vt.len() + 1).as_bytes());
        ra
    }

    fn ve_bang_mupdf(pdf: &[u8]) -> crate::chung::pdf::anh::Anh {
        let doc = mupdf::pdf::PdfDocument::from_bytes(pdf).unwrap();
        let trang = doc.load_page(0).unwrap();
        crate::chung::pdf::render::render_rgb(&trang, 72.0).unwrap()
    }

    #[test]
    fn mupdf_giai_ma_luong_sau_sua_khop_ngoai_vung_va_phang_trong_vung() {
        for (kieu, kg) in [(Kieu::Mau420, "DeviceRGB"), (Kieu::Mau444, "DeviceRGB"), (Kieu::Xam, "DeviceGray"), (Kieu::Mau420LuyTien, "DeviceRGB")] {
            let goc = tao_jpeg(kieu, 90);
            let (ra, _) = sua_jpeg(&goc, RONG, CAO, VUNG, mat_na_thoi, &mau_to_cho(kieu)).unwrap();
            let (a, b) = (ve_bang_mupdf(&pdf_mot_anh(&goc, kg, "")), ve_bang_mupdf(&pdf_mot_anh(&ra, kg, "")));
            assert_eq!((a.rong, a.cao), (RONG as usize, CAO as usize), "{kieu:?}");
            assert_eq!((b.rong, b.cao), (a.rong, a.cao));
            let (ax0, ay0) = ((VUNG.x0 / 16 * 16).saturating_sub(4), (VUNG.y0 / 16 * 16).saturating_sub(4));
            let (ax1, ay1) = (VUNG.x1.div_ceil(16) * 16 + 4, VUNG.y1.div_ceil(16) * 16 + 4);
            let (mut so_loi, mut so_loi_trong) = (0u32, 0u32);
            for y in 0..CAO {
                for x in 0..RONG {
                    let i = ((y * RONG + x) * 3) as usize;
                    let (pa, pb) = (&a.du_lieu[i..i + 3], &b.du_lieu[i..i + 3]);
                    if x < ax0 || x >= ax1 || y < ay0 || y >= ay1 {
                        if pa != pb {
                            so_loi += 1;
                        }
                    } else if (x as i32 - 91).abs() * 3 / 4 + (y as i32 - 70).abs() < 26 && pb.iter().any(|&v| v.abs_diff(PAPER_Y) > 8) {
                        so_loi_trong += 1;
                    }
                }
            }
            assert_eq!(so_loi, 0, "{kieu:?}: MuPDF vẽ khác ở ngoài vùng ảnh hưởng");
            assert_eq!(so_loi_trong, 0, "{kieu:?}: lõi mặt nạ MuPDF vẽ chưa phẳng");
        }
    }

    #[test]
    fn mupdf_giai_ma_duoc_cmyk_sau_sua() {
        let goc = tao_jpeg(Kieu::Cmyk, 90);
        let (ra, _) = sua_jpeg(&goc, RONG, CAO, VUNG, mat_na_thoi, &mau_to_cho(Kieu::Cmyk)).unwrap();
        let (a, b) = (ve_bang_mupdf(&pdf_mot_anh(&goc, "DeviceCMYK", "")), ve_bang_mupdf(&pdf_mot_anh(&ra, "DeviceCMYK", "")));
        assert_eq!((a.rong, a.cao), (b.rong, b.cao));
        // Góc trên-trái nằm ngoài vùng ảnh hưởng: giống hệt
        assert_eq!(a.du_lieu[..3 * 16], b.du_lieu[..3 * 16]);
    }

    // --- Đo thời gian (chạy tay: cargo test --release chung::pdf::sua_anh_jpeg::tests::do_a4 -- --ignored --nocapture) ---

    #[test]
    #[ignore = "đo hiệu năng, chạy tay ở bản release"]
    fn do_a4_300dpi() {
        use std::time::Instant;
        let (w, h) = (2480u32, 3508u32);
        let mut px = Vec::with_capacity((w * h * 3) as usize);
        for y in 0..h {
            for x in 0..w {
                let nhieu = ((x.wrapping_mul(2654435761) ^ y.wrapping_mul(40503)) >> 9) % 7;
                let chu = ((x / 9 + y / 7) % 13 == 0) as u32 * 120;
                let g = (235 + nhieu).saturating_sub(chu).min(255) as u8;
                px.extend([g, g.saturating_sub((x % 5) as u8), g.saturating_sub((y % 7) as u8)]);
            }
        }
        let mut goc = Vec::new();
        let mut enc = Encoder::new(&mut goc, 75);
        enc.set_sampling_factor(SamplingFactor::F_2_2);
        enc.encode(&px, w as u16, h as u16, ColorType::Rgb).unwrap();
        let mau = [PAPER_Y, 128, 128];
        for (ten, v) in [
            ("ghim 3x3cm (354px)", VungDiem { x0: 120, y0: 100, x1: 474, y1: 454 }),
            ("1/4 trang", VungDiem { x0: 0, y0: 0, x1: w / 2, y1: h / 2 }),
        ] {
            let t = Instant::now();
            let (ra, kq) = sua_jpeg(&goc, w, h, v, |x, y| x >= v.x0 && x < v.x1 && y >= v.y0 && y < v.y1, &mau).unwrap();
            println!("{ten}: {:?}, {} → {} byte ({:+.2}%), {kq:?}", t.elapsed(), goc.len(), ra.len(), (ra.len() as f64 / goc.len() as f64 - 1.0) * 100.0);
            let t = Instant::now();
            let mn = |x: u32, y: u32| (x as f32 - (v.x0 + v.x1) as f32 / 2.0).hypot(y as f32 - (v.y0 + v.y1) as f32 / 2.0) < (v.x1 - v.x0) as f32 / 2.0;
            let (ra2, kq2) = sua_jpeg(&goc, w, h, v, mn, &mau).unwrap();
            println!("{ten} (mặt nạ tròn): {:?}, {} byte, {kq2:?}", t.elapsed(), ra2.len());
        }
        let t = Instant::now();
        let hs = HeSo::mo(&goc).unwrap();
        drop(hs);
        println!("chỉ đọc hệ số: {:?}", t.elapsed());
    }
}
