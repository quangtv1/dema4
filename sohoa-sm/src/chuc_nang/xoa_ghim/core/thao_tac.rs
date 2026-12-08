//! Thao tác hình học theo trang: xoay 90° và nghiêng (có mức chung Mọi / Lẻ / Chẵn và mức riêng Trang chọn),
//! cùng khung cắt tính từ vùng cắt (dải mép, khung giữ).
//!
//! Mức thắng: Trang chọn > Lẻ / Chẵn > Mọi trang; cùng mức thì mục đứng sau thắng. Mỗi loại thao tác chỉ có
//! 1 mục thắng và mức thắng quyết định góc — các mức không cộng dồn. Vùng cắt thì lấy dải sâu nhất mỗi phía,
//! khung giữ (mức thắng) thay hẳn các dải.
//!
//! Vùng cắt (dải mép, khung giữ) lưu theo toạ độ **trang gốc chưa xoay** như vùng xoá, nên đổi góc xoay sau này
//! vẫn giữ đúng phần nội dung đã chọn. `giai_trang` đổi sang trang đã xoay 90° khi cần ra khung cắt cuối cùng.

use super::khung_giu::{kho_mm, KhoMm, KhungGiu};
use super::vung::{ApTrang, LoaiVung, ViTri, Vung};

/// Góc nghiêng tối đa (đơn vị 0,1°): ±45°.
pub const NGHIENG_TOI_DA: i16 = 450;
/// Cạnh nhỏ nhất của khung cắt (tỉ lệ cạnh trang).
pub const KHUNG_TOI_THIEU: f64 = 0.02;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoaiThaoTac {
    /// Xoay theo kim đồng hồ: `gia_tri` ∈ {0, 90, 180, 270} độ.
    Xoay,
    /// Nghiêng (chỉnh lệch): `gia_tri` đơn vị 0,1°, −450…450, dương = theo kim đồng hồ.
    Nghieng,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ThaoTac {
    pub loai: LoaiThaoTac,
    pub ap_trang: ApTrang,
    pub gia_tri: i16,
}

impl ThaoTac {
    /// Giá trị nằm trong miền của loại thao tác.
    pub fn hop_le(&self) -> bool {
        match self.loai {
            LoaiThaoTac::Xoay => matches!(self.gia_tri, 0 | 90 | 180 | 270),
            LoaiThaoTac::Nghieng => (-NGHIENG_TOI_DA..=NGHIENG_TOI_DA).contains(&self.gia_tri),
        }
    }
}

/// Khung giữ lại sau khi cắt, tỉ lệ cạnh trang (0..1), mỗi cạnh ≥ `KHUNG_TOI_THIEU`. Trong `BienDoiTrang` là tỉ lệ
/// của trang **đã xoay 90°** (chưa nghiêng).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KhungCat {
    pub x: f64,
    pub y: f64,
    pub rong: f64,
    pub cao: f64,
}

/// Biến đổi cuối cùng của 1 trang.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct BienDoiTrang {
    /// 0 / 90 / 180 / 270 theo kim đồng hồ.
    pub xoay: u16,
    /// Đơn vị 0,1°, dương = theo kim đồng hồ.
    pub nghieng: i16,
    /// Khung cắt theo trang đã xoay 90°.
    pub khung: Option<KhungCat>,
    /// Khung giữ (khổ giấy) lớn hơn trang nên đã bị kẹp theo trang.
    pub khung_kep: bool,
}

/// Khung `(x, y, rộng, cao)` (tỉ lệ trang gốc chưa xoay) → tỉ lệ trang đã xoay `xoay` độ theo kim đồng hồ.
pub fn xoay_khung(k: (f64, f64, f64, f64), xoay: u16) -> (f64, f64, f64, f64) {
    let (x, y, w, h) = k;
    match xoay % 360 {
        90 => (1.0 - (y + h), x, h, w),
        180 => (1.0 - (x + w), 1.0 - (y + h), w, h),
        270 => (y, 1.0 - (x + w), h, w),
        _ => k,
    }
}

/// Ngược `xoay_khung`: khung theo trang đã xoay `xoay` độ → tỉ lệ trang gốc.
pub fn khung_ve_goc(k: (f64, f64, f64, f64), xoay: u16) -> (f64, f64, f64, f64) {
    xoay_khung(k, (360 - xoay % 360) % 360)
}

/// Cạnh của trang gốc nằm ở vị trí `v` (trái / phải / trên / dưới) khi nhìn trang đã xoay `xoay` độ — dải cắt đặt
/// ở mép đang thấy được lưu vào cạnh này. Vị trí khác cạnh giữ nguyên.
pub fn canh_goc(v: ViTri, xoay: u16) -> ViTri {
    let lui = |v| match v {
        ViTri::CanhTren => ViTri::CanhTrai,
        ViTri::CanhPhai => ViTri::CanhTren,
        ViTri::CanhDuoi => ViTri::CanhPhai,
        ViTri::CanhTrai => ViTri::CanhDuoi,
        khac => khac,
    };
    (0..xoay % 360 / 90).fold(v, |c, _| lui(c))
}

/// Mức của phạm vi trang: Mọi = 0, Lẻ / Chẵn = 1, Trang chọn = 2.
fn muc_pham_vi(ap: ApTrang) -> u8 {
    match ap {
        ApTrang::TatCa => 0,
        ApTrang::Le | ApTrang::Chan => 1,
        ApTrang::MotTrang(_) => 2,
    }
}

/// Giá trị của thao tác `loai` thắng ở `trang` trong các danh sách (xét theo thứ tự đưa vào).
fn thao_tac_thang(loai: LoaiThaoTac, ds: [&[ThaoTac]; 2], trang: u32) -> Option<i16> {
    let mut thang: Option<(u8, i16)> = None;
    for t in ds.into_iter().flatten().filter(|t| t.loai == loai && t.ap_trang.ap_dung(trang)) {
        let muc = muc_pham_vi(t.ap_trang);
        if thang.is_none_or(|(m, _)| muc >= m) {
            thang = Some((muc, t.gia_tri));
        }
    }
    thang.map(|(_, g)| g)
}

/// Giá trị `loai` mà phạm vi `ap` thừa hưởng khi bản thân nó không có mục nào, tính từ danh sách thao tác chung
/// `chung`: Mọi trang → 0; Lẻ / Chẵn → mục Mọi trang (không có thì 0); Trang chọn → mức thắng của trang đó ở phần chung.
pub fn gia_tri_ke_thua(loai: LoaiThaoTac, chung: &[ThaoTac], ap: ApTrang) -> i16 {
    match ap {
        ApTrang::TatCa => 0,
        ApTrang::Le | ApTrang::Chan => chung.iter().rev().find(|t| t.loai == loai && t.ap_trang == ApTrang::TatCa).map_or(0, |t| t.gia_tri),
        ApTrang::MotTrang(trang) => thao_tac_thang(loai, [chung, &[]], trang).unwrap_or(0),
    }
}

/// Giá trị hiện có của đúng mức `ap` trong `ds`: mục của mức đó (mục đứng sau thắng), không có thì giá trị thừa
/// hưởng từ mức thấp hơn trong `chung`.
pub fn gia_tri_muc(loai: LoaiThaoTac, ds: &[ThaoTac], chung: &[ThaoTac], ap: ApTrang) -> i16 {
    ds.iter().rev().find(|t| t.loai == loai && t.ap_trang == ap).map_or_else(|| gia_tri_ke_thua(loai, chung, ap), |t| t.gia_tri)
}

/// Kẹp khung vào trang với cạnh tối thiểu.
pub(super) fn kep_khung(x: f64, y: f64, rong: f64, cao: f64) -> KhungCat {
    let rong = rong.clamp(KHUNG_TOI_THIEU, 1.0);
    let cao = cao.clamp(KHUNG_TOI_THIEU, 1.0);
    KhungCat { x: x.clamp(0.0, 1.0 - rong), y: y.clamp(0.0, 1.0 - cao), rong, cao }
}

/// Khung cắt của `trang` theo toạ độ trang gốc (khổ `kho` mm): trang trừ dải mép sâu nhất mỗi phía; có khung giữ
/// (mức thắng) thì lấy khung giữ. Phần tử thứ hai: khung giữ bị kẹp vì lớn hơn trang. `None` khi trang không có vùng cắt.
fn khung_cat(vung: [&[Vung]; 2], trang: u32, kho: KhoMm) -> Option<(KhungCat, bool)> {
    let (mut trai, mut phai, mut tren, mut duoi) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
    let mut co_cat = false;
    let mut giu: Option<(u8, KhungGiu)> = None;
    for v in vung.into_iter().flatten().filter(|v| v.loai.la_cat() && v.ap_trang.ap_dung(trang)) {
        match (v.loai, v.vi_tri) {
            (LoaiVung::Giu, ViTri::Tay) => {
                let muc = muc_pham_vi(v.ap_trang);
                if let (Some(k), true) = (KhungGiu::tu_vung(v), giu.is_none_or(|(m, _)| muc >= m)) {
                    giu = Some((muc, k));
                }
            }
            (LoaiVung::Cat, ViTri::CanhTrai) => (trai, co_cat) = (trai.max(v.rong), true),
            (LoaiVung::Cat, ViTri::CanhPhai) => (phai, co_cat) = (phai.max(v.rong), true),
            (LoaiVung::Cat, ViTri::CanhTren) => (tren, co_cat) = (tren.max(v.cao), true),
            (LoaiVung::Cat, ViTri::CanhDuoi) => (duoi, co_cat) = (duoi.max(v.cao), true),
            _ => {}
        }
    }
    if let Some((_, k)) = giu {
        let g = k.giai(kho);
        return Some((g.khung, g.bi_kep));
    }
    co_cat.then(|| (kep_khung(trai, tren, 1.0 - trai - phai, 1.0 - tren - duoi), false))
}

/// Biến đổi của `trang` (từ 0) từ phần chung của thư mục và phần riêng của file. `nghieng_tu_dong` là góc
/// (0,1°) đo được khi bật Tự chỉnh nghiêng; chỉ dùng khi không có thao tác nghiêng nào áp dụng cho trang.
/// Khung giữ tính theo khổ A4 (không biết khổ trang) — dùng `giai_trang_kho` khi cần khung theo mm.
pub fn giai_trang(vung_chung: &[Vung], vung_rieng: &[Vung], tt_chung: &[ThaoTac], tt_rieng: &[ThaoTac], trang: u32, nghieng_tu_dong: Option<i16>) -> BienDoiTrang {
    giai_trang_kho(vung_chung, vung_rieng, tt_chung, tt_rieng, trang, nghieng_tu_dong, None)
}

/// Như `giai_trang`, với khổ trang gốc `kho_pt` (điểm PDF, chưa xoay) của `trang` để đổi khung giữ theo mm ra tỉ lệ trang.
/// Một hàm dùng chung cho hình vẽ trên màn và lúc xuất file.
pub fn giai_trang_kho(vung_chung: &[Vung], vung_rieng: &[Vung], tt_chung: &[ThaoTac], tt_rieng: &[ThaoTac], trang: u32, nghieng_tu_dong: Option<i16>, kho_pt: Option<(f32, f32)>) -> BienDoiTrang {
    let ds = [tt_chung, tt_rieng];
    let xoay = thao_tac_thang(LoaiThaoTac::Xoay, ds, trang).map_or(0, |g| g as u16);
    let cat = khung_cat([vung_chung, vung_rieng], trang, kho_mm(kho_pt));
    BienDoiTrang {
        xoay,
        nghieng: thao_tac_thang(LoaiThaoTac::Nghieng, ds, trang).or(nghieng_tu_dong).unwrap_or(0),
        khung: cat.map(|(k, _)| {
            let (x, y, rong, cao) = xoay_khung((k.x, k.y, k.rong, k.cao), xoay);
            KhungCat { x, y, rong, cao }
        }),
        khung_kep: cat.is_some_and(|(_, kep)| kep),
    }
}

/// Góc (độ) của vị trí thanh trượt `t` ∈ [−1, 1]: `45·dấu(t)·t²` — mịn gần 0, tới ±45° ở hai đầu.
pub fn goc_tu_thanh(t: f64) -> f64 {
    let t = t.clamp(-1.0, 1.0);
    45.0 * t.signum() * t * t
}

/// Ngược `goc_tu_thanh`.
pub fn thanh_tu_goc(goc: f64) -> f64 {
    let g = goc.clamp(-45.0, 45.0);
    if g == 0.0 { 0.0 } else { g.signum() * (g.abs() / 45.0).sqrt() }
}

#[cfg(test)]
mod tests {
    use super::super::vung::co_san_cat;
    use super::*;

    fn xoay(ap_trang: ApTrang, gia_tri: i16) -> ThaoTac {
        ThaoTac { loai: LoaiThaoTac::Xoay, ap_trang, gia_tri }
    }
    fn nghieng(ap_trang: ApTrang, gia_tri: i16) -> ThaoTac {
        ThaoTac { loai: LoaiThaoTac::Nghieng, ap_trang, gia_tri }
    }
    fn giu(ap_trang: ApTrang, x: f64, y: f64, rong: f64, cao: f64) -> Vung {
        Vung { vi_tri: ViTri::Tay, loai: LoaiVung::Giu, ap_trang, x, y, rong, cao, rong_px: 0, cao_px: 0, muc: 0 }
    }

    #[test]
    fn trang_chon_thang_le_chan_thang_moi() {
        let chung = [xoay(ApTrang::TatCa, 90), nghieng(ApTrang::Le, 25), nghieng(ApTrang::TatCa, -10)];
        let rieng = [xoay(ApTrang::MotTrang(1), 180)];
        let kq = |t| giai_trang(&[], &[], &chung, &rieng, t, None);
        // Trang 1 (chỉ số 1 = trang chẵn): Trang chọn 180° thắng Mọi 90°; nghiêng chỉ còn Mọi
        assert_eq!((kq(1).xoay, kq(1).nghieng), (180, -10));
        // Trang 0 (trang lẻ): xoay Mọi 90°, nghiêng Lẻ thắng Mọi
        assert_eq!((kq(0).xoay, kq(0).nghieng), (90, 25));
        // Không cộng dồn: 90 + 180 không thành 270
        assert_ne!(kq(1).xoay, 270);
    }

    #[test]
    fn cung_muc_muc_sau_thang_va_gia_tri_khong_van_thang() {
        let chung = [xoay(ApTrang::TatCa, 90), xoay(ApTrang::TatCa, 270)];
        assert_eq!(giai_trang(&[], &[], &chung, &[], 0, None).xoay, 270);
        // Trang chọn đặt 0 = giữ nguyên dù chung xoay 90°
        assert_eq!(giai_trang(&[], &[], &[xoay(ApTrang::TatCa, 90)], &[xoay(ApTrang::MotTrang(0), 0)], 0, None).xoay, 0);
        // Chưa có thao tác nào → mặc định
        assert_eq!(giai_trang(&[], &[], &[], &[], 4, None), BienDoiTrang::default());
    }

    #[test]
    fn nghieng_tu_dong_chi_khi_khong_co_nghieng_tay() {
        assert_eq!(giai_trang(&[], &[], &[], &[], 0, Some(17)).nghieng, 17);
        assert_eq!(giai_trang(&[], &[], &[nghieng(ApTrang::TatCa, 0)], &[], 0, Some(17)).nghieng, 0);
    }

    #[test]
    fn khung_cat_lay_dai_sau_nhat_va_khung_giu_thang() {
        let sau = |vi_tri, d: f64| match vi_tri {
            ViTri::CanhTrai | ViTri::CanhPhai => Vung { rong: d, ..co_san_cat(vi_tri) },
            _ => Vung { cao: d, ..co_san_cat(vi_tri) },
        };
        let chung = [co_san_cat(ViTri::CanhTrai), sau(ViTri::CanhTrai, 0.1), sau(ViTri::CanhTren, 0.05)];
        let k = giai_trang(&chung, &[], &[], &[], 0, None).khung.unwrap();
        assert!((k.x - 0.1).abs() < 1e-12 && (k.y - 0.05).abs() < 1e-12 && (k.rong - 0.9).abs() < 1e-12 && (k.cao - 0.95).abs() < 1e-12);
        // Khung giữ thắng dải mép; Trang chọn thắng khung giữ chung
        let g_chung = giu(ApTrang::TatCa, 0.2, 0.2, 0.5, 0.5);
        let g_rieng = giu(ApTrang::MotTrang(3), 0.1, 0.3, 0.4, 0.6);
        let k = giai_trang(&[chung[1].clone(), g_chung.clone()], &[g_rieng], &[], &[], 3, None).khung.unwrap();
        assert_eq!(k, KhungCat { x: 0.1, y: 0.3, rong: 0.4, cao: 0.6 });
        let k = giai_trang(&[chung[1].clone(), g_chung], &[], &[], &[], 3, None).khung.unwrap();
        assert_eq!(k, KhungCat { x: 0.2, y: 0.2, rong: 0.5, cao: 0.5 });
        // Trang không có vùng cắt → không khung
        let le = Vung { ap_trang: ApTrang::Le, ..co_san_cat(ViTri::CanhDuoi) };
        assert!(giai_trang(&[le], &[], &[], &[], 1, None).khung.is_none());
    }

    #[test]
    fn khung_luu_theo_trang_goc_doi_goc_xoay_van_giu_dung_noi_dung() {
        let g = giu(ApTrang::TatCa, 0.1, 0.2, 0.3, 0.4);
        for xoay_do in [0u16, 90, 180, 270] {
            let tt = [xoay(ApTrang::TatCa, xoay_do as i16)];
            let k = giai_trang(std::slice::from_ref(&g), &[], &tt, &[], 0, None).khung.unwrap();
            let tro_ve = khung_ve_goc((k.x, k.y, k.rong, k.cao), xoay_do);
            assert!((tro_ve.0 - 0.1).abs() < 1e-12 && (tro_ve.1 - 0.2).abs() < 1e-12 && (tro_ve.2 - 0.3).abs() < 1e-12 && (tro_ve.3 - 0.4).abs() < 1e-12, "xoay {xoay_do}: {tro_ve:?}");
            // Khổ ra = khung đã đổi: xoay 90° / 270° đổi chỗ rộng ↔ cao
            let doi_cho = xoay_do % 180 == 90;
            assert!((k.rong - if doi_cho { 0.4 } else { 0.3 }).abs() < 1e-12 && (k.cao - if doi_cho { 0.3 } else { 0.4 }).abs() < 1e-12, "xoay {xoay_do}");
        }
        // Xoay 90°: góc trên trái của trang gốc là góc trên phải của trang đã xoay
        let k = giai_trang(&[giu(ApTrang::TatCa, 0.0, 0.0, 0.2, 0.1)], &[], &[xoay(ApTrang::TatCa, 90)], &[], 0, None).khung.unwrap();
        assert_eq!(k, KhungCat { x: 0.9, y: 0.0, rong: 0.1, cao: 0.2 });
    }

    #[test]
    fn dai_mep_luu_theo_canh_trang_goc_va_doi_mep_khi_xoay() {
        // Mép trái trang gốc 10%: trang xoay 90° (theo kim đồng hồ) thì mép đó nằm ở trên
        let trai = Vung { rong: 0.1, ..co_san_cat(ViTri::CanhTrai) };
        let k = giai_trang(std::slice::from_ref(&trai), &[], &[xoay(ApTrang::TatCa, 90)], &[], 0, None).khung.unwrap();
        assert!((k.x - 0.0).abs() < 1e-12 && (k.y - 0.1).abs() < 1e-12 && (k.rong - 1.0).abs() < 1e-12 && (k.cao - 0.9).abs() < 1e-12, "{k:?}");
        // Không xoay: giữ nguyên là dải trái
        let k = giai_trang(&[trai], &[], &[], &[], 0, None).khung.unwrap();
        assert!((k.x - 0.1).abs() < 1e-12 && (k.rong - 0.9).abs() < 1e-12);
        // Mép đang thấy → cạnh lưu: nhìn trang xoay 90° thì mép trái đang thấy là cạnh dưới của trang gốc
        assert_eq!(canh_goc(ViTri::CanhTrai, 90), ViTri::CanhDuoi);
        assert_eq!(canh_goc(ViTri::CanhTren, 90), ViTri::CanhTrai);
        assert_eq!(canh_goc(ViTri::CanhPhai, 180), ViTri::CanhTrai);
        assert_eq!(canh_goc(ViTri::CanhTrai, 0), ViTri::CanhTrai);
        assert_eq!(canh_goc(ViTri::GocTrenTrai, 90), ViTri::GocTrenTrai);
        // Vòng đủ 4 lần về chỗ cũ, và khớp phép xoay khung của dải
        for v in [ViTri::CanhTrai, ViTri::CanhPhai, ViTri::CanhTren, ViTri::CanhDuoi] {
            assert_eq!(canh_goc(canh_goc(canh_goc(canh_goc(v, 90), 90), 90), 90), v);
            for xoay_do in [90u16, 180, 270] {
                let luu = Vung { rong: 0.1, cao: 0.1, ..co_san_cat(canh_goc(v, xoay_do)) };
                let k = giai_trang(&[luu], &[], &[xoay(ApTrang::TatCa, xoay_do as i16)], &[], 0, None).khung.unwrap();
                let hien = Vung { rong: 0.1, cao: 0.1, ..co_san_cat(v) };
                let ky_vong = giai_trang(&[hien], &[], &[], &[], 0, None).khung.unwrap();
                assert!((k.x - ky_vong.x).abs() < 1e-12 && (k.y - ky_vong.y).abs() < 1e-12 && (k.rong - ky_vong.rong).abs() < 1e-12 && (k.cao - ky_vong.cao).abs() < 1e-12, "{v:?} xoay {xoay_do}");
            }
        }
    }

    #[test]
    fn khung_cat_khong_nho_hon_toi_thieu() {
        let chung = [Vung { rong: 0.7, ..co_san_cat(ViTri::CanhTrai) }, Vung { rong: 0.7, ..co_san_cat(ViTri::CanhPhai) }, giu(ApTrang::MotTrang(9), 0.99, 0.99, 0.001, 0.001)];
        let k = giai_trang(&chung, &[], &[], &[], 0, None).khung.unwrap();
        assert!(k.rong >= KHUNG_TOI_THIEU && k.x + k.rong <= 1.0 + 1e-12);
        let k = giai_trang(&chung, &[], &[], &[], 9, None).khung.unwrap();
        assert!(k.rong >= KHUNG_TOI_THIEU && k.cao >= KHUNG_TOI_THIEU && k.x + k.rong <= 1.0 + 1e-12 && k.y + k.cao <= 1.0 + 1e-12);
    }

    #[test]
    fn goc_thanh_khu_hoi() {
        assert_eq!((goc_tu_thanh(0.0), goc_tu_thanh(1.0), goc_tu_thanh(-1.0)), (0.0, 45.0, -45.0));
        assert!((goc_tu_thanh(0.5) - 11.25).abs() < 1e-12);
        for t in [-1.0, -0.37, 0.0, 0.2, 0.9] {
            assert!((thanh_tu_goc(goc_tu_thanh(t)) - t).abs() < 1e-9, "t = {t}");
        }
    }

    #[test]
    fn hop_le_theo_loai() {
        assert!(xoay(ApTrang::TatCa, 270).hop_le() && !xoay(ApTrang::TatCa, 45).hop_le());
        assert!(nghieng(ApTrang::TatCa, -450).hop_le() && !nghieng(ApTrang::TatCa, 451).hop_le());
    }

    /// 200 trang, mỗi trang 4 dải mép riêng (800 vùng) + thao tác riêng.
    fn vung_va_thao_tac_200_trang() -> (Vec<Vung>, Vec<ThaoTac>) {
        let mut vung = Vec::new();
        let mut tt = Vec::new();
        for t in 0..200 {
            for vi_tri in [ViTri::CanhTrai, ViTri::CanhPhai, ViTri::CanhTren, ViTri::CanhDuoi] {
                vung.push(Vung { ap_trang: ApTrang::MotTrang(t), ..co_san_cat(vi_tri) });
            }
            tt.push(xoay(ApTrang::MotTrang(t), 90));
        }
        (vung, tt)
    }

    /// Giải 800 vùng / 200 trang ra đúng biến đổi của từng trang (không phụ thuộc đồng hồ).
    #[test]
    fn giai_800_vung_200_trang_ra_dung_bien_doi() {
        let (vung, tt) = vung_va_thao_tac_200_trang();
        let ra: Vec<BienDoiTrang> = (0..200).map(|t| giai_trang(&[], &vung, &[], &tt, t, None)).collect();
        assert_eq!(ra.len(), 200);
        assert!(ra.iter().all(|b| b.xoay == 90 && b.khung.is_some()));
    }

    /// Đo thời gian dựng biến đổi cả file 200 trang (chạy tay: `cargo test --release -- --ignored`).
    #[test]
    #[ignore = "đo hiệu năng, chạy tay ở bản release"]
    fn giai_800_vung_200_trang_du_nhanh() {
        let (vung, tt) = vung_va_thao_tac_200_trang();
        let bat = std::time::Instant::now();
        let ra: Vec<BienDoiTrang> = (0..200).map(|t| giai_trang(&[], &vung, &[], &tt, t, None)).collect();
        let troi = bat.elapsed();
        assert_eq!(ra.len(), 200);
        assert!(troi < std::time::Duration::from_millis(5), "mất {troi:?}");
    }
}
