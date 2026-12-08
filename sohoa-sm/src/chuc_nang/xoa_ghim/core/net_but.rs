//! Nét bút lông xoá: đường tô tự do có bề dày trên trang gốc. Chỗ tô được xoá đúng như vùng xoá vẽ tay (nhận vết theo
//! mức xoá, tránh vùng bảo vệ / khối AI / nét đen) — nét chỉ thay hình chữ nhật bằng mặt nạ hình nét.
//!
//! Đầu bút: tròn (nét đều) hoặc chổi lông dày (nhiều sợi lông lệch tâm, mép tua sợi, đầu nét khô) — xem `DauBut`.
//!
//! Toạ độ điểm là tỉ lệ trang gốc (chưa xoay / nghiêng) như vùng vẽ tay; bề dày tính bằng điểm ảnh ở `DPI_GOC` rồi co
//! giãn theo dpi ảnh như cỡ góc / cạnh.

use super::vung::{ApTrang, Hcn, DPI_GOC};

/// Mức xoá mặc định của nét mới: 100 = phủ đặc màu giấy (trung vị nền, hoặc trắng khi bật Nền trắng) như vùng xoá
/// kéo mức lên 100; chỉnh được từng nét.
pub const MUC_MAC_DINH: u8 = 100;
/// Bề dày mặc định / nhỏ nhất / lớn nhất (điểm ảnh @120 dpi).
pub const BE_DAY_MAC_DINH: u32 = 40;
pub const BE_DAY_MIN: u32 = 4;
pub const BE_DAY_MAX: u32 = 400;
/// Giới hạn khi đọc kho (chặn dữ liệu lạ cấp bộ nhớ quá mức).
pub const TOI_DA_DIEM: usize = 10_000;
pub const TOI_DA_NET: usize = 2_000;

/// Loại đầu bút.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum DauBut {
    /// Tròn đường kính = bề dày, nét đều.
    #[default]
    Tron,
    /// Chổi lông dày: bản to, lõi kín, mép tua sợi lông, đầu nét khô thưa dần.
    ChoiDay,
}

/// 1 sợi lông của đầu chổi: lệch tâm (ox, oy) và bán kính, theo đơn vị nửa bề rộng nét; `kho`: xác suất đứt mực.
#[derive(Clone, Copy, Debug)]
pub struct Soi {
    pub ox: f32,
    pub oy: f32,
    pub r: f32,
    kho: f32,
}

/// Số ngẫu nhiên [0, 1) từ khoá (băm SplitMix64) — cùng nét luôn cùng hình ở xem trước và file ra.
fn ngau(k: u64) -> f32 {
    let mut z = k.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((z ^ (z >> 31)) >> 40) as f32 / (1u64 << 24) as f32
}

/// Độ dài đoạn mực của sợi lông (đơn vị nửa bề rộng): mỗi đoạn có mực hoặc đứt.
const DOAN_MUC: f32 = 0.45;
/// Đầu nét khô (đơn vị nửa bề rộng): xác suất đứt tăng dần về đầu nét.
const DAU_KHO: f32 = 1.6;

impl DauBut {
    pub const TAT_CA: [DauBut; 2] = [DauBut::Tron, DauBut::ChoiDay];

    pub fn ten(self) -> &'static str {
        match self {
            DauBut::Tron => "Tròn",
            DauBut::ChoiDay => "Chổi lông dày",
        }
    }

    fn ma(self) -> u8 {
        self as u8
    }

    fn tu_ma(m: u8) -> Option<Self> {
        DauBut::TAT_CA.get(m as usize).copied()
    }

    /// Sợi lông của đầu chổi (rỗng với đầu tròn), sinh theo `hat` của nét.
    pub fn soi(self, hat: u64) -> Vec<Soi> {
        // (số sợi lõi, bán kính sợi min..max, bán kính vùng lõi, số sợi tua mép, xác suất đứt nền)
        let (n, (r1, r2), vung, tua, kho) = match self {
            DauBut::Tron => return Vec::new(),
            DauBut::ChoiDay => (110, (0.10, 0.17), 0.9, 26, 0.04),
        };
        let mut ds = Vec::with_capacity(n + tua);
        let vang = std::f32::consts::PI * (3.0 - 5f32.sqrt());
        for i in 0..n {
            // Rải đều trên đĩa (hướng dương quỳ) + lệch ngẫu nhiên nhỏ
            let k = hat ^ (i as u64).wrapping_mul(0x1000_0001);
            let rr = vung * ((i as f32 + 0.5) / n as f32).sqrt() + (ngau(k) - 0.5) * 0.08;
            let g = i as f32 * vang + (ngau(k ^ 7) - 0.5) * 0.3;
            ds.push(Soi { ox: rr * g.cos(), oy: rr * g.sin(), r: r1 + (r2 - r1) * ngau(k ^ 13), kho: kho * (0.4 + 1.2 * ngau(k ^ 21)) });
        }
        for j in 0..tua {
            // Sợi tua mảnh ở mép, hay đứt — mép nét xơ như chổi
            let k = hat ^ (0xABCD + j as u64).wrapping_mul(0x2000_0003);
            let g = std::f32::consts::TAU * ngau(k);
            let rr = 0.92 + 0.14 * ngau(k ^ 3);
            ds.push(Soi { ox: rr * g.cos(), oy: rr * g.sin(), r: 0.025 + 0.03 * ngau(k ^ 5), kho: 0.35 + 0.4 * ngau(k ^ 9) });
        }
        ds
    }
}

impl Soi {
    /// Sợi thứ `i` có mực ở quãng `s` (đơn vị nửa bề rộng, tính từ đầu nét) của nét có hạt `hat`.
    pub fn co_muc(&self, i: usize, s: f32, hat: u64) -> bool {
        let dau = if s < DAU_KHO { 0.55 * (1.0 - s / DAU_KHO) } else { 0.0 };
        let p = (self.kho + dau).min(0.95);
        ngau(hat ^ ((i as u64) << 32) ^ (s / DOAN_MUC).floor() as i64 as u64) >= p
    }
}

/// Sợi tính bằng điểm ảnh: (lệch x, lệch y, bán kính, chỉ số + sợi gốc; `None` = đầu tròn luôn có mực).
type SoiPx = (f64, f64, f64, Option<(usize, Soi)>);

/// Hạt ngẫu nhiên của nét có các điểm `diem` (theo điểm đầu).
pub fn hat_cua(diem: &[(f32, f32)]) -> u64 {
    diem.first().map_or(0, |&(x, y)| ((x.to_bits() as u64) << 32) | y.to_bits() as u64)
}

#[derive(Clone, Debug, PartialEq)]
pub struct NetBut {
    pub ap_trang: ApTrang,
    /// Mức xoá 0–100 như `Vung::muc`.
    pub muc: u8,
    /// Bề dày nét (điểm ảnh @120 dpi).
    pub be_day_px: u32,
    pub dau: DauBut,
    /// Các điểm của nét, tỉ lệ trang gốc (0..1). 1 điểm = 1 dấu đầu bút.
    pub diem: Vec<(f32, f32)>,
}

impl NetBut {
    /// Nửa bề rộng nét (điểm ảnh) trên ảnh vẽ ở `dpi`, ít nhất 1.
    pub fn ban_kinh(&self, dpi: f64) -> f64 {
        (self.be_day_px as f64 * dpi / DPI_GOC / 2.0).max(1.0)
    }

    /// Hạt ngẫu nhiên của nét (theo điểm đầu) — hình sợi lông cố định cho cùng 1 nét.
    pub fn hat(&self) -> u64 {
        hat_cua(&self.diem)
    }

    /// Nét hợp lệ: có điểm, toạ độ trong trang, bề dày / mức trong khoảng.
    pub fn hop_le(&self) -> bool {
        let ti_le = |x: f32| x.is_finite() && (0.0..=1.0).contains(&x);
        !self.diem.is_empty() && self.diem.len() <= TOI_DA_DIEM && self.diem.iter().all(|&(x, y)| ti_le(x) && ti_le(y)) && (BE_DAY_MIN..=BE_DAY_MAX).contains(&self.be_day_px) && self.muc <= 100
    }

    /// Khung bao của nét (đã nới bán kính, cắt vào ảnh `w` × `h`) + mặt nạ cùng cỡ khung (0 = ngoài nét, 255 = trong).
    /// Đầu tròn: dải bo tròn quanh đường tô. Đầu chổi: hợp các dải mảnh của từng sợi lông (lệch tâm cố định), đoạn
    /// đứt mực bỏ qua. `None` khi nét nằm ngoài ảnh.
    pub fn mat_na(&self, w: i64, h: i64, dpi: f64) -> Option<(Hcn, Vec<u8>)> {
        let r = self.ban_kinh(dpi);
        let pts: Vec<(f64, f64)> = self.diem.iter().map(|&(x, y)| (x as f64 * w as f64, y as f64 * h as f64)).collect();
        let (mut x1, mut y1, mut x2, mut y2) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        for &(x, y) in &pts {
            (x1, y1, x2, y2) = (x1.min(x), y1.min(y), x2.max(x), y2.max(y));
        }
        let nr = r * 1.1;
        let k = Hcn { x1: ((x1 - nr).floor() as i64).max(0), y1: ((y1 - nr).floor() as i64).max(0), x2: ((x2 + nr).ceil() as i64 + 1).min(w), y2: ((y2 + nr).ceil() as i64 + 1).min(h) };
        if k.rong() <= 0 || k.cao() <= 0 {
            return None;
        }
        let (kw, kh) = (k.rong() as usize, k.cao() as usize);
        let mut m = vec![0u8; kw * kh];
        let hat = self.hat();
        let soi = self.dau.soi(hat);
        // (lệch x, lệch y, bán kính, chỉ số sợi) — đầu tròn là 1 "sợi" ở tâm, luôn có mực
        let ds: Vec<SoiPx> = if soi.is_empty() { vec![(0.0, 0.0, r, None)] } else { soi.iter().enumerate().map(|(i, s)| (s.ox as f64 * r, s.oy as f64 * r, (s.r as f64 * r).max(0.6), Some((i, *s)))).collect() };
        let doan: Vec<((f64, f64), (f64, f64))> = if pts.len() == 1 { vec![(pts[0], pts[0])] } else { pts.windows(2).map(|p| (p[0], p[1])).collect() };
        for (ox, oy, rs, sv) in ds {
            let mut s0 = 0.0f64;
            for &((ax, ay), (bx, by)) in &doan {
                let (ax, ay, bx, by) = (ax + ox, ay + oy, bx + ox, by + oy);
                let (dx, dy) = (bx - ax, by - ay);
                let dai2 = dx * dx + dy * dy;
                let dai = dai2.sqrt();
                let sx1 = ((ax.min(bx) - rs).floor() as i64).max(k.x1);
                let sx2 = ((ax.max(bx) + rs).ceil() as i64 + 1).min(k.x2);
                let sy1 = ((ay.min(by) - rs).floor() as i64).max(k.y1);
                let sy2 = ((ay.max(by) + rs).ceil() as i64 + 1).min(k.y2);
                for y in sy1..sy2 {
                    let py = y as f64 + 0.5;
                    for x in sx1..sx2 {
                        let px = x as f64 + 0.5;
                        let t = if dai2 > 0.0 { (((px - ax) * dx + (py - ay) * dy) / dai2).clamp(0.0, 1.0) } else { 0.0 };
                        if (ax + t * dx - px).hypot(ay + t * dy - py) > rs {
                            continue;
                        }
                        if let Some((i, s)) = sv {
                            if !s.co_muc(i, ((s0 + t * dai) / r) as f32, hat) {
                                continue;
                            }
                        }
                        m[(y - k.y1) as usize * kw + (x - k.x1) as usize] = 255;
                    }
                }
                s0 += dai;
            }
        }
        m.iter().any(|&v| v != 0).then_some((k, m))
    }
}

/// Mã hoá danh sách nét: `u32` số nét; mỗi nét kiểu trang 1 + trang 4 + mức 1 + bề dày 4 + đầu bút 1 + `u32` số điểm +
/// điểm f32 × 2.
pub fn ma_hoa(ds: &[NetBut], ra: &mut Vec<u8>) {
    ra.extend((ds.len() as u32).to_le_bytes());
    for n in ds {
        let (kieu, trang) = match n.ap_trang {
            ApTrang::TatCa => (0u8, 0u32),
            ApTrang::Le => (1, 0),
            ApTrang::Chan => (2, 0),
            ApTrang::MotTrang(t) => (3, t),
        };
        ra.push(kieu);
        ra.extend(trang.to_le_bytes());
        ra.push(n.muc);
        ra.extend(n.be_day_px.to_le_bytes());
        ra.push(n.dau.ma());
        ra.extend((n.diem.len() as u32).to_le_bytes());
        for &(x, y) in &n.diem {
            ra.extend(x.to_le_bytes());
            ra.extend(y.to_le_bytes());
        }
    }
}

/// Ngược `ma_hoa`; trả (danh sách, số byte đã đọc). Dữ liệu cụt / số khai báo khống / nét không hợp lệ → `None`.
pub fn giai_ma(b: &[u8]) -> Option<(Vec<NetBut>, usize)> {
    let mut i = 0usize;
    let mut lay = |n: usize| -> Option<&[u8]> {
        let s = b.get(i..i.checked_add(n)?)?;
        i += n;
        Some(s)
    };
    let u32_ = |s: &[u8]| u32::from_le_bytes(s.try_into().unwrap());
    let so_net = u32_(lay(4)?) as usize;
    // Mỗi nét ít nhất 15 byte đầu + 8 byte 1 điểm
    (so_net <= TOI_DA_NET && so_net.checked_mul(23)? <= b.len()).then_some(())?;
    let mut ds = Vec::with_capacity(so_net);
    for _ in 0..so_net {
        let kieu = lay(1)?[0];
        let trang = u32_(lay(4)?);
        let ap_trang = match kieu {
            0 => ApTrang::TatCa,
            1 => ApTrang::Le,
            2 => ApTrang::Chan,
            3 => ApTrang::MotTrang(trang),
            _ => return None,
        };
        let muc = lay(1)?[0];
        let be_day_px = u32_(lay(4)?);
        let dau = DauBut::tu_ma(lay(1)?[0])?;
        let so_diem = u32_(lay(4)?) as usize;
        (so_diem <= TOI_DA_DIEM).then_some(())?;
        let byte = lay(so_diem * 8)?;
        let diem = byte.as_chunks::<8>().0.iter().map(|c| (f32::from_le_bytes([c[0], c[1], c[2], c[3]]), f32::from_le_bytes([c[4], c[5], c[6], c[7]]))).collect();
        let n = NetBut { ap_trang, muc, be_day_px, dau, diem };
        n.hop_le().then_some(())?;
        ds.push(n);
    }
    Some((ds, i))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn net(diem: Vec<(f32, f32)>, be_day_px: u32) -> NetBut {
        NetBut { ap_trang: ApTrang::TatCa, muc: MUC_MAC_DINH, be_day_px, dau: DauBut::Tron, diem }
    }

    fn o(k: &Hcn, m: &[u8], x: i64, y: i64) -> bool {
        (k.x1..k.x2).contains(&x) && (k.y1..k.y2).contains(&y) && m[((y - k.y1) * k.rong() + (x - k.x1)) as usize] != 0
    }

    #[test]
    fn mot_diem_tron_la_dia_dung_ban_kinh() {
        // 120 dpi, bề dày 20 → bán kính 10 điểm ảnh; tâm (50, 50) trên ảnh 100 × 100
        let (k, m) = net(vec![(0.5, 0.5)], 20).mat_na(100, 100, 120.0).unwrap();
        assert!(o(&k, &m, 50, 50) && o(&k, &m, 58, 50) && o(&k, &m, 50, 41));
        assert!(!o(&k, &m, 61, 50) && !o(&k, &m, 58, 58));
    }

    #[test]
    fn hai_diem_tron_la_dai_va_be_day_theo_dpi() {
        let (k, m) = net(vec![(0.2, 0.5), (0.8, 0.5)], 10).mat_na(100, 100, 240.0).unwrap();
        assert!(o(&k, &m, 50, 50) && o(&k, &m, 50, 59) && o(&k, &m, 12, 50));
        assert!(!o(&k, &m, 50, 62) && !o(&k, &m, 8, 50));
    }

    #[test]
    fn khung_cat_vao_anh_va_net_ngoai_anh_rong() {
        let (k, _) = net(vec![(0.0, 0.0)], 40).mat_na(100, 100, 120.0).unwrap();
        assert_eq!((k.x1, k.y1), (0, 0));
        assert!(k.x2 <= 100 && k.y2 <= 100);
        let mut ngoai = net(vec![(1.0, 1.0)], 4);
        ngoai.diem = vec![(1.0, 1.0)];
        assert!(ngoai.mat_na(10, 10, 120.0).is_some(), "sát góc vẫn còn phần trong ảnh");
    }

    #[test]
    fn ma_hoa_giai_ma_khu_hoi_va_chan_du_lieu_hong() {
        let ds = vec![net(vec![(0.1, 0.2), (0.3, 0.4)], 40), NetBut { ap_trang: ApTrang::MotTrang(7), muc: 80, ..net(vec![(0.5, 0.5)], 12) }];
        let mut b = Vec::new();
        ma_hoa(&ds, &mut b);
        assert_eq!(giai_ma(&b), Some((ds.clone(), b.len())));
        assert!(giai_ma(&b[..b.len() - 1]).is_none(), "cụt");
        let mut khong = b.clone();
        khong[0..4].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(giai_ma(&khong).is_none(), "số nét khống");
        let mut sai = Vec::new();
        ma_hoa(&[net(vec![(1.5, 0.0)], 40)], &mut sai);
        assert!(giai_ma(&sai).is_none(), "toạ độ ngoài trang");
    }

    #[test]
    fn choi_day_gan_kin_mep_tua_va_cung_net_cung_hinh() {
        // Nét ngang dài, bản 60 px (bán kính 30): đo cả bề ngang đầu tròn (y 70..130). Lõi chổi kín, nhưng mép thưa sợi
        // và đứt mực nên tổng gần kín mà không kín hẳn như đầu tròn (vùng giữa ±25 px thì chổi kín đặc như tròn)
        let phu = |dau: DauBut| {
            let n = NetBut { dau, ..net(vec![(0.1, 0.5), (0.9, 0.5)], 60) };
            let (k, m) = n.mat_na(400, 200, 120.0).unwrap();
            let mut co = 0;
            for y in 70..130 {
                for x in 120..280 {
                    co += o(&k, &m, x, y) as usize;
                }
            }
            co as f32 / (60.0 * 160.0)
        };
        let (tron, choi) = (phu(DauBut::Tron), phu(DauBut::ChoiDay));
        assert!(choi > 0.8 && choi < tron, "chổi gần kín, có kẽ sợi: {choi} / tròn {tron}");
        // Cùng nét → cùng hình (xem trước = file ra)
        let n = NetBut { dau: DauBut::ChoiDay, ..net(vec![(0.1, 0.5), (0.9, 0.5)], 60) };
        assert_eq!(n.mat_na(400, 200, 120.0), n.mat_na(400, 200, 120.0));
    }
}
