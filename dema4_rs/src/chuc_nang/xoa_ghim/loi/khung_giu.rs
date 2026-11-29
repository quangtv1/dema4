//! Khung giữ (Crop) theo milimét: cùng một khung áp lên các trang khác khổ vẫn ra đúng cỡ vật lý.
//!
//! Khung lưu trong `Vung` (`LoaiVung::Giu`, `ViTri::Tay`), kiểu khung nằm ở `muc` (khung giữ không dùng mức xoá), nên
//! bản ghi cũ (tỉ lệ trang, `muc = 0`) vẫn đọc và dùng như trước:
//! - `TiLe` (`muc = 0`): `x, y, rong, cao` là tỉ lệ trang gốc — khung co giãn theo trang.
//! - `Kho` (`muc = 1`): khung khổ giấy, `rong × cao` mm, `x, y` = độ lệch tâm khung so với tâm trang (mm). Mỗi trang ra
//!   đúng cỡ đó đặt quanh tâm trang; trang khác chiều (ngang / dọc) thì đổi rộng ↔ cao; lớn hơn trang thì kẹp theo trang.
//! - `Le` (`muc = 2`): khung tự do, `x, y, rong, cao` = lề trái, trên, phải, dưới (mm) tính từ mép từng trang.
//!
//! Mọi toạ độ mm theo trang gốc chưa xoay; `giai` đổi ra tỉ lệ trang gốc — một hàm duy nhất cho cả hình vẽ trên màn
//! và lúc xuất file.

use super::thao_tac::{kep_khung, KhungCat, KHUNG_TOI_THIEU};
use super::vung::{ApTrang, LoaiVung, ViTri, Vung};

/// Điểm PDF → mm.
pub const MM_MOI_DIEM: f64 = 25.4 / 72.0;
/// Số đo mm lớn nhất chấp nhận khi đọc từ kho (chặn dữ liệu hỏng).
const MM_TOI_DA: f64 = 20_000.0;
const SAI_SO: f64 = 1e-6;

const KIEU_TI_LE: u8 = 0;
const KIEU_KHO: u8 = 1;
const KIEU_LE: u8 = 2;

/// Khổ trang gốc `(rộng, cao)` mm.
pub type KhoMm = (f64, f64);

/// Khổ trang gốc (mm) từ khổ điểm PDF; chưa biết thì A4 dọc.
pub fn kho_mm(kho_pt: Option<(f32, f32)>) -> KhoMm {
    let (w, h) = kho_pt.unwrap_or((595.0, 842.0));
    (w as f64 * MM_MOI_DIEM, h as f64 * MM_MOI_DIEM)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum KhungGiu {
    TiLe(KhungCat),
    Kho { rong: f64, cao: f64, lech_x: f64, lech_y: f64 },
    Le { trai: f64, tren: f64, phai: f64, duoi: f64 },
}

/// Kết quả `giai`: khung theo tỉ lệ trang gốc và có bị kẹp vì lớn hơn trang không.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KhungGiai {
    pub khung: KhungCat,
    pub bi_kep: bool,
}

/// Khung khổ giấy `rong × cao` cần đổi chiều để cùng chiều (ngang / dọc) với trang `kho`.
fn can_doi_chieu(rong: f64, cao: f64, kho: KhoMm) -> bool {
    (rong > cao && kho.0 < kho.1) || (rong < cao && kho.0 > kho.1)
}

impl KhungGiu {
    /// Khung giữ lưu trong `v`; `None` khi `v` không phải khung giữ hoặc kiểu không biết.
    pub fn tu_vung(v: &Vung) -> Option<Self> {
        if v.loai != LoaiVung::Giu || v.vi_tri != ViTri::Tay {
            return None;
        }
        match v.muc {
            KIEU_TI_LE => Some(KhungGiu::TiLe(KhungCat { x: v.x, y: v.y, rong: v.rong, cao: v.cao })),
            KIEU_KHO => Some(KhungGiu::Kho { rong: v.rong, cao: v.cao, lech_x: v.x, lech_y: v.y }),
            KIEU_LE => Some(KhungGiu::Le { trai: v.x, tren: v.y, phai: v.rong, duoi: v.cao }),
            _ => None,
        }
    }

    pub fn vao_vung(self, ap_trang: ApTrang) -> Vung {
        let (muc, x, y, rong, cao) = match self {
            KhungGiu::TiLe(k) => (KIEU_TI_LE, k.x, k.y, k.rong, k.cao),
            KhungGiu::Kho { rong, cao, lech_x, lech_y } => (KIEU_KHO, lech_x, lech_y, rong, cao),
            KhungGiu::Le { trai, tren, phai, duoi } => (KIEU_LE, trai, tren, phai, duoi),
        };
        Vung { vi_tri: ViTri::Tay, loai: LoaiVung::Giu, ap_trang, x, y, rong, cao, rong_px: 0, cao_px: 0, muc }
    }

    /// Số liệu đủ điều kiện lưu / đọc.
    pub fn hop_le(&self) -> bool {
        let mm = |x: f64, thap: f64| x.is_finite() && (thap..=MM_TOI_DA).contains(&x);
        match *self {
            KhungGiu::TiLe(k) => {
                let ti_le = |x: f64| x.is_finite() && (0.0..=1.0).contains(&x);
                let tran = 1.0 + SAI_SO;
                ti_le(k.x) && ti_le(k.y) && ti_le(k.rong) && ti_le(k.cao) && k.x + k.rong <= tran && k.y + k.cao <= tran && k.rong >= KHUNG_TOI_THIEU && k.cao >= KHUNG_TOI_THIEU
            }
            KhungGiu::Kho { rong, cao, lech_x, lech_y } => mm(rong, 1.0) && mm(cao, 1.0) && mm(lech_x, -MM_TOI_DA) && mm(lech_y, -MM_TOI_DA),
            KhungGiu::Le { trai, tren, phai, duoi } => mm(trai, 0.0) && mm(tren, 0.0) && mm(phai, 0.0) && mm(duoi, 0.0),
        }
    }

    /// Khung khổ giấy (mm theo trang gốc) từ khung tỉ lệ `k` thấy trên trang khổ `kho`: giữ cỡ vật lý và tâm.
    pub fn kho_tu_ti_le(k: KhungCat, kho: KhoMm) -> Self {
        KhungGiu::Kho { rong: k.rong * kho.0, cao: k.cao * kho.1, lech_x: (k.x + k.rong / 2.0 - 0.5) * kho.0, lech_y: (k.y + k.cao / 2.0 - 0.5) * kho.1 }
    }

    /// Khung tự do (lề mm) từ khung tỉ lệ `k` thấy trên trang khổ `kho`.
    pub fn le_tu_ti_le(k: KhungCat, kho: KhoMm) -> Self {
        KhungGiu::Le { trai: k.x * kho.0, tren: k.y * kho.1, phai: (1.0 - k.x - k.rong).max(0.0) * kho.0, duoi: (1.0 - k.y - k.cao).max(0.0) * kho.1 }
    }

    /// Khung trên trang gốc khổ `kho`, theo tỉ lệ trang gốc, mỗi cạnh ≥ `KHUNG_TOI_THIEU` và nằm trong trang.
    pub fn giai(&self, kho: KhoMm) -> KhungGiai {
        let (pw, ph) = (kho.0.max(1e-6), kho.1.max(1e-6));
        match *self {
            KhungGiu::TiLe(k) => KhungGiai { khung: kep_khung(k.x, k.y, k.rong, k.cao), bi_kep: false },
            KhungGiu::Kho { rong, cao, lech_x, lech_y } => {
                let (w0, h0) = if can_doi_chieu(rong, cao, kho) { (cao, rong) } else { (rong, cao) };
                let bi_kep = w0 > pw + SAI_SO || h0 > ph + SAI_SO;
                let (w, h) = (w0.min(pw), h0.min(ph));
                let x = (pw / 2.0 + lech_x - w / 2.0).clamp(0.0, pw - w);
                let y = (ph / 2.0 + lech_y - h / 2.0).clamp(0.0, ph - h);
                KhungGiai { khung: kep_khung(x / pw, y / ph, w / pw, h / ph), bi_kep }
            }
            KhungGiu::Le { trai, tren, phai, duoi } => {
                let (trai, tren, phai, duoi) = (trai.max(0.0), tren.max(0.0), phai.max(0.0), duoi.max(0.0));
                KhungGiai { khung: kep_khung(trai / pw, tren / ph, 1.0 - (trai + phai) / pw, 1.0 - (tren + duoi) / ph), bi_kep: false }
            }
        }
    }

    /// Cùng kiểu với `self`, ra đúng khung tỉ lệ `moi` (theo trang gốc) trên trang khổ `kho`.
    pub fn theo_khung(&self, moi: KhungCat, kho: KhoMm) -> Self {
        match *self {
            KhungGiu::TiLe(_) => KhungGiu::TiLe(moi),
            KhungGiu::Kho { rong, cao, .. } => match Self::kho_tu_ti_le(moi, kho) {
                // Trang đã đổi chiều khung thì đổi lại về chiều đang lưu; độ lệch giữ nguyên (không đổi theo chiều)
                KhungGiu::Kho { rong: w, cao: h, lech_x, lech_y } if can_doi_chieu(rong, cao, kho) => KhungGiu::Kho { rong: h, cao: w, lech_x, lech_y },
                k => k,
            },
            KhungGiu::Le { .. } => Self::le_tu_ti_le(moi, kho),
        }
    }

    /// Dời các cạnh (mm, toạ độ trang gốc; + = sang phải / xuống) của khung đang thấy trên trang khổ `kho`. Mỗi cạnh
    /// kẹp trong trang; `None` khi khung ra nhỏ hơn mức tối thiểu của trang đó.
    pub fn dich_canh(&self, (trai, tren, phai, duoi): (f64, f64, f64, f64), kho: KhoMm) -> Option<Self> {
        let (pw, ph) = (kho.0.max(1e-6), kho.1.max(1e-6));
        let k = self.giai(kho).khung;
        let l = (k.x * pw + trai).max(0.0);
        let t = (k.y * ph + tren).max(0.0);
        let r = ((k.x + k.rong) * pw + phai).min(pw);
        let b = ((k.y + k.cao) * ph + duoi).min(ph);
        let (w, h) = (r - l, b - t);
        if w < KHUNG_TOI_THIEU * pw - SAI_SO || h < KHUNG_TOI_THIEU * ph - SAI_SO {
            return None;
        }
        Some(self.theo_khung(KhungCat { x: l / pw, y: t / ph, rong: w / pw, cao: h / ph }, kho))
    }
}

/// Độ dời 4 cạnh (mm) khi khung `cu` thành `moi` (cùng tỉ lệ trang gốc) trên trang khổ `kho`.
pub fn do_doi_canh(cu: KhungCat, moi: KhungCat, kho: KhoMm) -> (f64, f64, f64, f64) {
    ((moi.x - cu.x) * kho.0, (moi.y - cu.y) * kho.1, ((moi.x + moi.rong) - (cu.x + cu.rong)) * kho.0, ((moi.y + moi.cao) - (cu.y + cu.cao)) * kho.1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a4() -> KhoMm {
        (210.0, 297.0)
    }
    fn gan(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }
    fn mm_cua(g: KhungGiai, kho: KhoMm) -> (f64, f64, f64, f64) {
        (g.khung.x * kho.0, g.khung.y * kho.1, g.khung.rong * kho.0, g.khung.cao * kho.1)
    }

    #[test]
    fn khung_kho_ra_dung_mm_o_tam_tung_trang_khac_kho() {
        let k = KhungGiu::Kho { rong: 150.0, cao: 200.0, lech_x: 0.0, lech_y: 0.0 };
        for kho in [a4(), (297.0, 420.0) /* A3 dọc */, (180.0, 260.0)] {
            let g = k.giai(kho);
            let (x, y, w, h) = mm_cua(g, kho);
            assert!(gan(w, 150.0) && gan(h, 200.0), "{kho:?}");
            assert!(gan(x, (kho.0 - 150.0) / 2.0) && gan(y, (kho.1 - 200.0) / 2.0), "{kho:?}");
            assert!(!g.bi_kep);
        }
    }

    #[test]
    fn khung_kho_lech_tam_va_giu_trong_trang() {
        let k = KhungGiu::Kho { rong: 100.0, cao: 100.0, lech_x: 20.0, lech_y: -30.0 };
        let (x, y, ..) = mm_cua(k.giai(a4()), a4());
        assert!(gan(x, 105.0 - 50.0 + 20.0) && gan(y, 148.5 - 50.0 - 30.0));
        // Lệch quá xa: dồn vào mép, không ra ngoài trang
        let xa = KhungGiu::Kho { rong: 100.0, cao: 100.0, lech_x: 500.0, lech_y: -500.0 };
        let (x, y, w, h) = mm_cua(xa.giai(a4()), a4());
        assert!(gan(x + w, 210.0) && gan(y, 0.0) && gan(w, 100.0) && gan(h, 100.0));
    }

    #[test]
    fn khung_kho_doi_chieu_theo_trang_ngang_doc() {
        // A4 dọc đặt lên trang ngang → thành 297 × 210
        let k = KhungGiu::Kho { rong: 210.0, cao: 297.0, lech_x: 0.0, lech_y: 0.0 };
        let ngang = (420.0, 297.0);
        let g = k.giai(ngang);
        let (x, _, w, h) = mm_cua(g, ngang);
        assert!(gan(w, 297.0) && gan(h, 210.0) && gan(x, (420.0 - 297.0) / 2.0) && !g.bi_kep);
        // Trang dọc giữ nguyên chiều
        let (_, _, w, h) = mm_cua(k.giai(a4()), a4());
        assert!(gan(w, 210.0) && gan(h, 297.0));
        // Khung ngang lên trang dọc → đổi
        let ng = KhungGiu::Kho { rong: 297.0, cao: 210.0, lech_x: 0.0, lech_y: 0.0 };
        let (_, _, w, h) = mm_cua(ng.giai(a4()), a4());
        assert!(gan(w, 210.0) && gan(h, 297.0));
    }

    #[test]
    fn khung_kho_lon_hon_trang_bi_kep_va_bao() {
        let a3 = KhungGiu::Kho { rong: 297.0, cao: 420.0, lech_x: 0.0, lech_y: 0.0 };
        let g = a3.giai(a4());
        assert!(g.bi_kep);
        let (x, y, w, h) = mm_cua(g, a4());
        assert!(gan(x, 0.0) && gan(y, 0.0) && gan(w, 210.0) && gan(h, 297.0));
        // Chỉ 1 chiều lớn hơn: kẹp chiều đó, chiều kia giữ mm
        let rong = KhungGiu::Kho { rong: 250.0, cao: 100.0, lech_x: 0.0, lech_y: 0.0 };
        let kho = (200.0, 300.0);
        let g = rong.giai(kho);
        let (_, _, w, h) = mm_cua(g, kho);
        // 250 × 100 trên trang dọc → đổi thành 100 × 250 (vừa trang)
        assert!(gan(w, 100.0) && gan(h, 250.0) && !g.bi_kep);
    }

    #[test]
    fn khung_le_theo_le_tung_trang() {
        let k = KhungGiu::Le { trai: 10.0, tren: 20.0, phai: 30.0, duoi: 40.0 };
        for kho in [a4(), (297.0, 420.0)] {
            let (x, y, w, h) = mm_cua(k.giai(kho), kho);
            assert!(gan(x, 10.0) && gan(y, 20.0) && gan(w, kho.0 - 40.0) && gan(h, kho.1 - 60.0), "{kho:?}");
        }
        // Lề ăn hết trang → vẫn còn khung tối thiểu trong trang
        let het = KhungGiu::Le { trai: 200.0, tren: 0.0, phai: 200.0, duoi: 0.0 };
        let g = het.giai(a4()).khung;
        assert!(g.rong >= KHUNG_TOI_THIEU && g.x + g.rong <= 1.0 + 1e-12);
    }

    #[test]
    fn khung_ti_le_cu_van_dung_nhu_truoc() {
        let cu = Vung { vi_tri: ViTri::Tay, loai: LoaiVung::Giu, ap_trang: ApTrang::TatCa, x: 0.1, y: 0.2, rong: 0.3, cao: 0.4, rong_px: 0, cao_px: 0, muc: 0 };
        let k = KhungGiu::tu_vung(&cu).unwrap();
        assert_eq!(k, KhungGiu::TiLe(KhungCat { x: 0.1, y: 0.2, rong: 0.3, cao: 0.4 }));
        for kho in [a4(), (420.0, 297.0)] {
            assert_eq!(k.giai(kho).khung, KhungCat { x: 0.1, y: 0.2, rong: 0.3, cao: 0.4 });
        }
        assert!(k.hop_le());
    }

    #[test]
    fn vung_vao_ra_giu_nguyen_kieu_va_chan_kieu_la() {
        for k in [KhungGiu::TiLe(KhungCat { x: 0.1, y: 0.1, rong: 0.5, cao: 0.5 }), KhungGiu::Kho { rong: 210.0, cao: 297.0, lech_x: -5.0, lech_y: 3.0 }, KhungGiu::Le { trai: 1.0, tren: 2.0, phai: 3.0, duoi: 4.0 }] {
            let v = k.vao_vung(ApTrang::MotTrang(4));
            assert_eq!(v.ap_trang, ApTrang::MotTrang(4));
            assert_eq!(KhungGiu::tu_vung(&v), Some(k));
            assert!(k.hop_le());
        }
        let la = Vung { muc: 9, ..KhungGiu::Le { trai: 1.0, tren: 1.0, phai: 1.0, duoi: 1.0 }.vao_vung(ApTrang::TatCa) };
        assert!(KhungGiu::tu_vung(&la).is_none());
        assert!(!KhungGiu::Kho { rong: f64::NAN, cao: 10.0, lech_x: 0.0, lech_y: 0.0 }.hop_le());
        assert!(!KhungGiu::Le { trai: -1.0, tren: 0.0, phai: 0.0, duoi: 0.0 }.hop_le());
        assert!(!KhungGiu::Kho { rong: 1e9, cao: 10.0, lech_x: 0.0, lech_y: 0.0 }.hop_le());
    }

    #[test]
    fn tu_ti_le_giu_cho_vat_ly_va_theo_khung_khong_lat_chieu() {
        let kho = a4();
        let k = KhungCat { x: 0.1, y: 0.2, rong: 0.5, cao: 0.4 };
        let kho_mm_k = KhungGiu::kho_tu_ti_le(k, kho);
        let g = kho_mm_k.giai(kho).khung;
        assert!(gan(g.x, k.x) && gan(g.y, k.y) && gan(g.rong, k.rong) && gan(g.cao, k.cao));
        let le = KhungGiu::le_tu_ti_le(k, kho);
        let g = le.giai(kho).khung;
        assert!(gan(g.x, k.x) && gan(g.y, k.y) && gan(g.rong, k.rong) && gan(g.cao, k.cao));
        // Khung ngang lưu, thấy trên trang dọc (đã đổi chiều): sửa trên trang đó không làm lật chiều lưu
        let ng = KhungGiu::Kho { rong: 297.0, cao: 210.0, lech_x: 0.0, lech_y: 0.0 };
        let thay = ng.giai(kho).khung;
        match ng.theo_khung(thay, kho) {
            KhungGiu::Kho { rong, cao, .. } => assert!(gan(rong, 297.0) && gan(cao, 210.0)),
            k => panic!("{k:?}"),
        }
    }

    #[test]
    fn dich_canh_cung_mm_tren_trang_khac_kho_va_dung_khi_qua_nho() {
        let k = KhungGiu::Le { trai: 20.0, tren: 20.0, phai: 20.0, duoi: 20.0 };
        // Kéo cạnh trái vào 10 mm: lề trái mọi trang thành 30 mm
        for kho in [a4(), (297.0, 420.0)] {
            let g = k.dich_canh((10.0, 0.0, 0.0, 0.0), kho).unwrap().giai(kho);
            assert!(gan(g.khung.x * kho.0, 30.0) && gan(g.khung.rong * kho.0, kho.0 - 50.0), "{kho:?}");
        }
        let moi = k.dich_canh((10.0, 0.0, 0.0, 0.0), a4()).unwrap();
        match moi {
            KhungGiu::Le { trai, tren, phai, duoi } => assert!(gan(trai, 30.0) && gan(tren, 20.0) && gan(phai, 20.0) && gan(duoi, 20.0)),
            k => panic!("{k:?}"),
        }
        // Dời cả khung (4 cạnh cùng đổi) trên khung khổ giấy: lệch tâm đổi đúng mm
        let kk = KhungGiu::Kho { rong: 100.0, cao: 100.0, lech_x: 0.0, lech_y: 0.0 };
        match kk.dich_canh((15.0, -10.0, 15.0, -10.0), a4()).unwrap() {
            KhungGiu::Kho { rong, cao, lech_x, lech_y } => assert!(gan(rong, 100.0) && gan(cao, 100.0) && gan(lech_x, 15.0) && gan(lech_y, -10.0)),
            k => panic!("{k:?}"),
        }
        // Nhỏ hơn mức tối thiểu của trang → từ chối
        assert!(k.dich_canh((0.0, 0.0, -200.0, 0.0), a4()).is_none());
        // Ra ngoài trang → kẹp ở mép
        match k.dich_canh((-100.0, 0.0, 0.0, 0.0), a4()).unwrap() {
            KhungGiu::Le { trai, .. } => assert!(gan(trai, 0.0)),
            k => panic!("{k:?}"),
        }
    }

    #[test]
    fn do_doi_canh_la_mm_theo_khung_trang() {
        let cu = KhungCat { x: 0.1, y: 0.1, rong: 0.5, cao: 0.5 };
        let moi = KhungCat { x: 0.2, y: 0.1, rong: 0.4, cao: 0.6 };
        let d = do_doi_canh(cu, moi, (200.0, 300.0));
        assert!(gan(d.0, 20.0) && gan(d.1, 0.0) && gan(d.2, 0.0) && gan(d.3, 30.0));
    }
}
