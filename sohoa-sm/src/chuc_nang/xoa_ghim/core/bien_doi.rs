//! Biến đổi hình học của ảnh trang: xoay 90°, nghiêng quanh tâm, cắt theo khung, tô phần hở bằng màu nền.
//!
//! `xu_ly_anh` là hàm duy nhất dựng ảnh trang ra — lõi xuất và xem trước cùng gọi nên ảnh xem trước = ảnh ghi vào
//! PDF (trước nén JPEG). Thứ tự: xoá ghim (toạ độ gốc) → xoay 90° → nghiêng (tâm trang, giữ khổ) → cắt.
//! Khung cắt (`KhungCat`) là tỉ lệ của trang **đã xoay 90°** (nghiêng giữ nguyên khổ nên không đổi tỉ lệ).

use super::thao_tac::{BienDoiTrang, KhungCat};
use super::vung::{Hcn, Vung};
use super::net_but::NetBut;
use super::xu_ly::{xoa_ghim_trang_net, TuyChon};
use crate::chung::pdf::anh::Anh;
use crate::chung::pdf::duyet_anh::{nhan, Ma6, DONG_NHAT};
use rayon::prelude::*;

/// Điểm có xám dưới ngưỡng này (nền tối, mép đen của máy quét) không tham gia đo màu nền viền.
const XAM_TOI_THIEU_NEN: u32 = 80;
/// Bề dày dải viền đo màu nền: 2 % cạnh ngắn của trang.
const TY_LE_VIEN: f64 = 0.02;
const TRANG: [u8; 3] = [255; 3];

/// Xoay ảnh RGB `goc` độ theo chiều kim đồng hồ (0 / 90 / 180 / 270; giá trị khác → giữ nguyên).
/// Nhận ảnh theo giá trị để nhả bộ nhớ ngay sau khi xoay.
pub fn xoay_90(anh: Anh, goc: u16) -> Anh {
    let (w, h) = (anh.rong, anh.cao);
    let k = anh.kenh;
    let (rong, cao) = match goc % 360 {
        0 => return anh,
        90 | 270 => (h, w),
        180 => (w, h),
        _ => return anh,
    };
    let mut ra = vec![0u8; rong * cao * k];
    for y in 0..cao {
        for x in 0..rong {
            // Điểm đích (x, y) lấy từ điểm nguồn tương ứng
            let (sx, sy) = match goc % 360 {
                90 => (y, h - 1 - x),
                180 => (w - 1 - x, h - 1 - y),
                _ => (w - 1 - y, x),
            };
            let (d, s) = ((y * rong + x) * k, (sy * w + sx) * k);
            ra[d..d + k].copy_from_slice(&anh.du_lieu[s..s + k]);
        }
    }
    Anh { rong, cao, kenh: k, du_lieu: ra }
}

/// Khổ sau khi xoay `goc` độ (90 / 270 đổi chỗ rộng ↔ cao).
pub fn khung_sau_xoay<T>(rong: T, cao: T, goc: u16) -> (T, T) {
    if matches!(goc % 360, 90 | 270) { (cao, rong) } else { (rong, cao) }
}

/// Màu nền của trang: trung vị từng kênh của dải viền 2 %, bỏ điểm xám < 80 (mép đen). Không còn điểm nào → trắng.
pub fn mau_nen_vien(anh: &Anh) -> [u8; 3] {
    if anh.kenh != 3 || anh.rong == 0 || anh.cao == 0 {
        return TRANG;
    }
    let (w, h) = (anh.rong, anh.cao);
    let day = ((w.min(h) as f64 * TY_LE_VIEN).ceil() as usize).max(1).min(w.min(h) / 2 + 1);
    let mut bang = [[0u32; 256]; 3];
    let mut so = 0u32;
    let mut them = |p: &[u8; 3]| {
        if (p[0] as u32 * 77 + p[1] as u32 * 151 + p[2] as u32 * 28) >> 8 >= XAM_TOI_THIEU_NEN {
            for (c, b) in bang.iter_mut().enumerate() {
                b[p[c] as usize] += 1;
            }
            so += 1;
        }
    };
    for y in 0..h {
        let ngang = y < day || y + day >= h;
        if ngang {
            anh.du_lieu[y * w * 3..(y + 1) * w * 3].as_chunks::<3>().0.iter().for_each(&mut them);
        } else {
            anh.du_lieu[y * w * 3..(y * w + day.min(w)) * 3].as_chunks::<3>().0.iter().for_each(&mut them);
            let tu = w.saturating_sub(day).max(day.min(w));
            anh.du_lieu[(y * w + tu) * 3..(y + 1) * w * 3].as_chunks::<3>().0.iter().for_each(&mut them);
        }
    }
    if so == 0 {
        return TRANG;
    }
    let mut mau = [0u8; 3];
    for (c, b) in bang.iter().enumerate() {
        let (mut tich, nua) = (0u32, so.div_ceil(2));
        for (v, &n) in b.iter().enumerate() {
            tich += n;
            if tich >= nua {
                mau[c] = v as u8;
                break;
            }
        }
    }
    mau
}

/// Điểm nội suy song tuyến tại (`x`, `y`) (toạ độ tâm điểm ảnh); ngoài ảnh tính là màu `nen` để mép hoà vào nền.
#[inline]
fn lay_mau(anh: &Anh, x: f32, y: f32, nen: [u8; 3]) -> [u8; 3] {
    let (x0, y0) = (x.floor(), y.floor());
    let (fx, fy) = (x - x0, y - y0);
    let (x0, y0) = (x0 as i64, y0 as i64);
    let diem = |xx: i64, yy: i64| -> [f32; 3] {
        if xx < 0 || yy < 0 || xx >= anh.rong as i64 || yy >= anh.cao as i64 {
            return [nen[0] as f32, nen[1] as f32, nen[2] as f32];
        }
        let i = (yy as usize * anh.rong + xx as usize) * 3;
        [anh.du_lieu[i] as f32, anh.du_lieu[i + 1] as f32, anh.du_lieu[i + 2] as f32]
    };
    let (a, b, c, d) = (diem(x0, y0), diem(x0 + 1, y0), diem(x0, y0 + 1), diem(x0 + 1, y0 + 1));
    let mut ra = [0u8; 3];
    for k in 0..3 {
        let tren = a[k] + (b[k] - a[k]) * fx;
        let duoi = c[k] + (d[k] - c[k]) * fx;
        ra[k] = (tren + (duoi - tren) * fy + 0.5).clamp(0.0, 255.0) as u8;
    }
    ra
}

/// Nghiêng ảnh RGB `do_01` (đơn vị 0,1°, dương = theo chiều kim đồng hồ) quanh tâm, giữ khổ; phần hở tô `nen`.
/// Nội suy song tuyến (đích lấy mẫu từ nguồn qua phép xoay ngược). Góc 0 → trả nguyên ảnh.
pub fn xoay_nghieng(anh: Anh, do_01: i16, nen: [u8; 3]) -> Anh {
    if do_01 == 0 || anh.kenh != 3 || anh.rong == 0 || anh.cao == 0 {
        return anh;
    }
    let rad = (do_01 as f64 / 10.0).to_radians() as f32;
    let (sin, cos) = rad.sin_cos();
    let (w, h) = (anh.rong, anh.cao);
    let (tx, ty) = (w as f32 / 2.0, h as f32 / 2.0);
    let mut ra = vec![0u8; w * h * 3];
    // Màn hình có y hướng xuống: xoay theo kim đồng hồ ánh xạ (x, y) → (x·cos − y·sin, x·sin + y·cos);
    // ánh xạ ngược cho điểm nguồn của điểm đích.
    ra.par_chunks_mut(w * 3).enumerate().for_each(|(y, hang)| {
        let dy = y as f32 + 0.5 - ty;
        for x in 0..w {
            let dx = x as f32 + 0.5 - tx;
            let sx = dx * cos + dy * sin + tx - 0.5;
            let sy = -dx * sin + dy * cos + ty - 0.5;
            hang[x * 3..x * 3 + 3].copy_from_slice(&lay_mau(&anh, sx, sy, nen));
        }
    });
    Anh { rong: w, cao: h, kenh: 3, du_lieu: ra }
}

/// Hình chữ nhật điểm ảnh `(x, y, rộng, cao)` của khung cắt trên ảnh `rong` × `cao`: làm tròn, mỗi cạnh ≥ 1,
/// nằm trong ảnh.
pub fn khung_diem(rong: usize, cao: usize, k: &KhungCat) -> (usize, usize, usize, usize) {
    let doan = |tu: f64, dai: f64, tong: usize| -> (usize, usize) {
        let a = ((tu * tong as f64).round().max(0.0) as usize).min(tong.saturating_sub(1));
        let b = (((tu + dai) * tong as f64).round().max(0.0) as usize).clamp(a + 1, tong.max(1));
        (a, b - a)
    };
    let (x, w) = doan(k.x, k.rong, rong);
    let (y, h) = doan(k.y, k.cao, cao);
    (x, y, w, h)
}

/// Cắt ảnh theo khung (tỉ lệ của chính ảnh).
pub fn cat(anh: Anh, khung: &KhungCat) -> Anh {
    let (x, y, w, h) = khung_diem(anh.rong, anh.cao, khung);
    if (x, y, w, h) == (0, 0, anh.rong, anh.cao) {
        return anh;
    }
    let k = anh.kenh;
    let mut du_lieu = Vec::with_capacity(w * h * k);
    for yy in y..y + h {
        du_lieu.extend_from_slice(&anh.du_lieu[(yy * anh.rong + x) * k..(yy * anh.rong + x + w) * k]);
    }
    Anh { rong: w, cao: h, kenh: k, du_lieu }
}

/// Khổ trang ra (điểm) từ khổ trang gốc `(rộng, cao)` theo biến đổi: khổ đã xoay 90° nhân khung cắt (nếu có).
pub fn kho_ra(kho_goc: (f32, f32), bd: &BienDoiTrang) -> (f32, f32) {
    let (r, c) = khung_sau_xoay(kho_goc.0, kho_goc.1, bd.xoay);
    match &bd.khung {
        Some(k) => (r * k.rong as f32, c * k.cao as f32),
        None => (r, c),
    }
}

/// Ma trận toạ độ hiển thị của trang gốc (điểm, gốc trên-trái, y xuống; khổ `kho_goc`) → toạ độ PDF của trang ra
/// (khổ `kho_ra`, gốc dưới-trái): cùng chuỗi `bien_hinh` làm trên ảnh — xoay 90° → nghiêng quanh tâm → cắt — rồi lật
/// trục y. Dùng đặt lớp chữ gốc đúng chỗ trên ảnh mới.
pub fn ma_tran_ra(kho_goc: (f32, f32), bd: &BienDoiTrang) -> Ma6 {
    let (w, h) = (kho_goc.0 as f64, kho_goc.1 as f64);
    // x' = a x + c y + e, y' = b x + d y + f (y xuống)
    let mut m: Ma6 = match bd.xoay % 360 {
        90 => [0.0, 1.0, -1.0, 0.0, h, 0.0],
        180 => [-1.0, 0.0, 0.0, -1.0, w, h],
        270 => [0.0, -1.0, 1.0, 0.0, 0.0, w],
        _ => DONG_NHAT,
    };
    let (w, h) = khung_sau_xoay(w, h, bd.xoay);
    if bd.nghieng != 0 {
        // Như `xoay_nghieng`: theo kim đồng hồ trên màn hình (y xuống), quanh tâm trang
        let (sin, cos) = (bd.nghieng as f64 / 10.0).to_radians().sin_cos();
        let (cx, cy) = (w / 2.0, h / 2.0);
        m = nhan(m, [cos, sin, -sin, cos, cx - cx * cos + cy * sin, cy - cx * sin - cy * cos]);
    }
    if let Some(k) = &bd.khung {
        m = nhan(m, [1.0, 0.0, 0.0, 1.0, -k.x * w, -k.y * h]);
    }
    let cao = kho_ra(kho_goc, bd).1 as f64;
    nhan(m, [1.0, 0.0, 0.0, -1.0, 0.0, cao])
}

/// Dựng ảnh trang ra từ ảnh vẽ `anh` (RGB, vẽ ở `dpi`): xoá ghim theo `vung` (toạ độ gốc; vùng cắt / khung giữ bị
/// bỏ qua) → xoay 90° → nghiêng quanh tâm → cắt. Phần hở do nghiêng tô màu nền viền của trang (trắng khi
/// `tc.nen_trang`). Trang không có thao tác hình học → đúng ảnh `xoa_ghim_trang` cho ra.
#[allow(clippy::too_many_arguments)]
pub fn xu_ly_anh(mut anh: Anh, dpi: u16, vung: &[Vung], net: &[NetBut], trang: u32, bd: &BienDoiTrang, tc: &TuyChon, ai: &[Hcn]) -> Anh {
    xoa_ghim_trang_net(&mut anh, vung, net, trang, dpi as f64, tc, ai);
    bien_hinh(anh, bd, tc)
}

/// Phần sau xoá của `xu_ly_anh`: xoay 90° → nghiêng quanh tâm → cắt.
pub fn bien_hinh(anh: Anh, bd: &BienDoiTrang, tc: &TuyChon) -> Anh {
    let mut anh = xoay_90(anh, bd.xoay);
    if bd.nghieng != 0 {
        let nen = if tc.nen_trang { TRANG } else { mau_nen_vien(&anh) };
        anh = xoay_nghieng(anh, bd.nghieng, nen);
    }
    match &bd.khung {
        Some(k) => cat(anh, k),
        None => anh,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn anh_mau(w: usize, h: usize) -> Anh {
        let mut du_lieu = Vec::with_capacity(w * h * 3);
        for y in 0..h {
            for x in 0..w {
                du_lieu.extend_from_slice(&[(x * 7 % 256) as u8, (y * 5 % 256) as u8, ((x + y) % 256) as u8]);
            }
        }
        Anh { rong: w, cao: h, kenh: 3, du_lieu }
    }

    fn diem(a: &Anh, x: usize, y: usize) -> [u8; 3] {
        let i = (y * a.rong + x) * 3;
        [a.du_lieu[i], a.du_lieu[i + 1], a.du_lieu[i + 2]]
    }

    #[test]
    fn xoay_90_bon_lan_la_goc_va_dung_huong_kim_dong_ho() {
        let g = anh_mau(7, 4);
        let mut a = g.clone();
        for _ in 0..4 {
            a = xoay_90(a, 90);
        }
        assert_eq!(a.du_lieu, g.du_lieu);
        // Theo kim đồng hồ: điểm trên trái → trên phải; khổ đổi chỗ
        let r = xoay_90(g.clone(), 90);
        assert_eq!((r.rong, r.cao), (4, 7));
        assert_eq!(diem(&r, 3, 0), diem(&g, 0, 0));
        assert_eq!(diem(&r, 0, 0), diem(&g, 0, 3), "dưới trái → trên trái");
        let r = xoay_90(g.clone(), 180);
        assert_eq!(diem(&r, 6, 3), diem(&g, 0, 0));
        let r = xoay_90(g.clone(), 270);
        assert_eq!(diem(&r, 0, 6), diem(&g, 0, 0), "trên trái → dưới trái");
        assert_eq!(xoay_90(xoay_90(g.clone(), 90), 270).du_lieu, g.du_lieu);
    }

    #[test]
    fn khung_sau_xoay_khu_hoi() {
        assert_eq!(khung_sau_xoay(3, 5, 90), (5, 3));
        assert_eq!(khung_sau_xoay(3, 5, 180), (3, 5));
        assert_eq!(khung_sau_xoay(khung_sau_xoay(3, 5, 270).0, khung_sau_xoay(3, 5, 270).1, 90), (3, 5));
    }

    /// Ảnh nền sáng có 1 đường ngang đen ở giữa; trả độ nghiêng đo được (độ, dương = đầu phải thấp hơn).
    fn do_nghieng_duong(a: &Anh) -> f64 {
        let tam_y = |x: usize| -> f64 {
            let (mut tong, mut n) = (0.0, 0.0);
            for y in 0..a.cao {
                let r = diem(a, x, y)[0] as f64;
                let t = if r < 128.0 { 255.0 - r } else { 0.0 }; // chỉ điểm của đường, không tính phần hở
                tong += t * y as f64;
                n += t;
            }
            tong / n
        };
        let (x1, x2) = (a.rong / 4, a.rong * 3 / 4);
        (tam_y(x2) - tam_y(x1)).atan2((x2 - x1) as f64).to_degrees()
    }

    #[test]
    fn xoay_nghieng_dung_goc_chieu_kim_dong_ho_va_goc_hop_nen() {
        let (w, h) = (400, 300);
        let mut a = Anh { rong: w, cao: h, kenh: 3, du_lieu: vec![255; w * h * 3] };
        for y in 148..152 {
            for x in 0..w {
                a.du_lieu[(y * w + x) * 3..(y * w + x) * 3 + 3].copy_from_slice(&[0, 0, 0]);
            }
        }
        let nen = [200, 100, 50];
        let r = xoay_nghieng(a.clone(), 20, nen);
        assert_eq!((r.rong, r.cao), (w, h), "giữ khổ");
        let goc = do_nghieng_duong(&r);
        assert!((goc - 2.0).abs() < 0.1, "đo được {goc}°, dương = theo kim đồng hồ");
        let r = xoay_nghieng(a.clone(), -35, nen);
        assert!((do_nghieng_duong(&r) + 3.5).abs() < 0.1);
        // Góc trên trái bị hở → màu nền; tâm vẫn là ảnh
        let r = xoay_nghieng(a.clone(), 50, nen);
        assert_eq!(diem(&r, 0, 0), nen);
        assert_eq!(diem(&r, w - 1, h - 1), nen);
        assert_eq!(diem(&r, w / 2, 10), [255; 3], "giữa phía trên vẫn nền ảnh");
        // Góc 0: nguyên ảnh
        assert_eq!(xoay_nghieng(a.clone(), 0, nen).du_lieu, a.du_lieu);
    }

    #[test]
    fn mau_nen_vien_bo_vien_den_va_lay_trung_vi() {
        let (w, h) = (200, 100);
        let nen = [230u8, 225, 210];
        let mut a = Anh { rong: w, cao: h, kenh: 3, du_lieu: nen.repeat(w * h) };
        // Giữa trang nhiều chữ đen không ảnh hưởng (ngoài viền 2 %)
        for y in 30..70 {
            for x in 30..170 {
                a.du_lieu[(y * w + x) * 3..(y * w + x) * 3 + 3].copy_from_slice(&[0, 0, 0]);
            }
        }
        assert_eq!(mau_nen_vien(&a), nen);
        // Viền trên trái đen (mép máy quét): bị bỏ, vẫn ra màu nền
        for y in 0..2 {
            for x in 0..w {
                a.du_lieu[(y * w + x) * 3..(y * w + x) * 3 + 3].copy_from_slice(&[5, 5, 5]);
            }
        }
        assert_eq!(mau_nen_vien(&a), nen);
        // Toàn viền đen → trắng
        let den = Anh { rong: 20, cao: 20, kenh: 3, du_lieu: vec![0; 20 * 20 * 3] };
        assert_eq!(mau_nen_vien(&den), TRANG);
    }

    #[test]
    fn cat_ra_dung_khung_va_kho_ra_theo_xoay() {
        let g = anh_mau(100, 80);
        let k = KhungCat { x: 0.1, y: 0.25, rong: 0.5, cao: 0.5 };
        let c = cat(g.clone(), &k);
        assert_eq!((c.rong, c.cao), (50, 40));
        assert_eq!(diem(&c, 0, 0), diem(&g, 10, 20));
        assert_eq!(cat(g.clone(), &KhungCat { x: 0.0, y: 0.0, rong: 1.0, cao: 1.0 }).du_lieu, g.du_lieu);
        let bd = BienDoiTrang { xoay: 90, nghieng: 0, khung: Some(k), khung_kep: false };
        assert_eq!(kho_ra((200.0, 100.0), &bd), (50.0, 100.0), "xoay: 100×200, nhân khung 0,5 × 0,5");
        assert_eq!(kho_ra((200.0, 100.0), &BienDoiTrang::default()), (200.0, 100.0));
    }

    #[test]
    fn xu_ly_anh_xoay_nghieng_cat_ra_dung_khung_va_to_phan_ho() {
        let (w, h) = (240, 160);
        let nen = [230u8, 228, 220];
        let g = Anh { rong: w, cao: h, kenh: 3, du_lieu: nen.repeat(w * h) };
        let khung = KhungCat { x: 0.0, y: 0.0, rong: 0.5, cao: 0.5 };
        let bd = BienDoiTrang { xoay: 90, nghieng: 100, khung: Some(khung), khung_kep: false };
        // Xoay 90° → 160 × 240; nghiêng 10° giữ khổ; cắt nửa × nửa → 80 × 120 = khung × khổ đã xoay
        let ra = xu_ly_anh(g.clone(), 100, &[], &[], 0, &bd, &TuyChon::default(), &[]);
        assert_eq!((ra.rong, ra.cao), (80, 120));
        // Góc trên trái của trang bị hở do nghiêng: tô màu nền trung bình viền, không tối
        assert_eq!(diem(&ra, 0, 0), nen);
        // Nền trắng → hở tô trắng
        let ra = xu_ly_anh(g.clone(), 100, &[], &[], 0, &bd, &TuyChon { nen_trang: true, ..Default::default() }, &[]);
        assert_eq!(diem(&ra, 0, 0), [255; 3]);
        // Không thao tác hình học: đúng ảnh xoá ghim
        let r = xu_ly_anh(g.clone(), 100, &[], &[], 0, &BienDoiTrang::default(), &TuyChon::default(), &[]);
        assert_eq!(r.du_lieu, g.du_lieu);
    }
}
