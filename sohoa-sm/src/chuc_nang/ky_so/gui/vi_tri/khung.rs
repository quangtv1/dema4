//! Hình học thuần của khung chữ ký trên trang (không dùng egui): đổi toạ độ màn ↔ tỉ lệ trang, kéo, đổi cỡ, các vị trí
//! có sẵn. Mọi khung là [`Placement`] (tỉ lệ 0–1 so với khung nhìn của trang, gốc ở góc trên trái).

use crate::chuc_nang::ky_so::core::pdf::hinh_hoc::Placement;

/// Cạnh nhỏ nhất của khung (tỉ lệ trang).
pub const CO_TOI_THIEU: f64 = 0.04;

/// Hình chữ nhật trên màn (điểm), gốc trên trái.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HinhChuNhat {
    pub x: f64,
    pub y: f64,
    pub rong: f64,
    pub cao: f64,
}

/// Góc kéo đổi cỡ.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Goc {
    TrenTrai,
    TrenPhai,
    DuoiTrai,
    DuoiPhai,
}

/// Điểm trên màn → tỉ lệ trang (có thể ngoài [0, 1] nếu điểm ngoài trang).
pub fn man_sang_ti_le(diem: (f64, f64), trang: &HinhChuNhat) -> (f64, f64) {
    ((diem.0 - trang.x) / trang.rong, (diem.1 - trang.y) / trang.cao)
}

/// Khung tỉ lệ → hình chữ nhật trên màn.
pub fn ti_le_sang_man(p: &Placement, trang: &HinhChuNhat) -> HinhChuNhat {
    HinhChuNhat { x: trang.x + p.x_ratio * trang.rong, y: trang.y + p.y_ratio * trang.cao, rong: p.width_ratio * trang.rong, cao: p.height_ratio * trang.cao }
}

/// Ép khung vào trong trang: cỡ không quá trang và không dưới [`CO_TOI_THIEU`], vị trí không ra ngoài.
pub fn ep_vao_trang(p: &Placement) -> Placement {
    let w = p.width_ratio.clamp(CO_TOI_THIEU, 1.0);
    let h = p.height_ratio.clamp(CO_TOI_THIEU, 1.0);
    Placement { page: p.page, x_ratio: p.x_ratio.clamp(0.0, 1.0 - w), y_ratio: p.y_ratio.clamp(0.0, 1.0 - h), width_ratio: w, height_ratio: h }
}

/// Dời khung `dx`, `dy` (tỉ lệ trang); kẹp trong trang.
pub fn keo(p: &Placement, dx: f64, dy: f64) -> Placement {
    ep_vao_trang(&Placement { x_ratio: p.x_ratio + dx, y_ratio: p.y_ratio + dy, ..*p })
}

/// Kéo một góc `dx`, `dy` (tỉ lệ trang); góc đối diện đứng yên. Cạnh không âm và không dưới [`CO_TOI_THIEU`], không
/// ra ngoài trang. `giu_ti_le = Some(ty_le_trang)` (rộng / cao của trang) giữ nguyên tỉ lệ rộng : cao tính theo điểm
/// ảnh của khung (kiểu kéo giữ Shift).
pub fn doi_co(p: &Placement, goc: Goc, dx: f64, dy: f64, giu_ti_le: Option<f64>) -> Placement {
    let (mut x0, mut y0, mut x1, mut y1) = (p.x_ratio, p.y_ratio, p.x_ratio + p.width_ratio, p.y_ratio + p.height_ratio);
    let (keo_trai, keo_tren) = (matches!(goc, Goc::TrenTrai | Goc::DuoiTrai), matches!(goc, Goc::TrenTrai | Goc::TrenPhai));
    if keo_trai {
        x0 = (x0 + dx).clamp(0.0, x1 - CO_TOI_THIEU);
    } else {
        x1 = (x1 + dx).clamp(x0 + CO_TOI_THIEU, 1.0);
    }
    if keo_tren {
        y0 = (y0 + dy).clamp(0.0, y1 - CO_TOI_THIEU);
    } else {
        y1 = (y1 + dy).clamp(y0 + CO_TOI_THIEU, 1.0);
    }
    if let Some(ty_le_trang) = giu_ti_le.filter(|t| *t > 0.0) {
        // rộng_px / cao_px của khung gốc = (w * PW) / (h * PH); giữ cố định khi đổi cỡ
        let ty_le = p.width_ratio / p.height_ratio * ty_le_trang;
        let (w, h) = (x1 - x0, y1 - y0);
        // lấy cạnh theo hướng kéo nhiều hơn làm chuẩn
        let (w2, h2) = if (w / p.width_ratio - 1.0).abs() >= (h / p.height_ratio - 1.0).abs() { (w, w / ty_le * ty_le_trang) } else { (h * ty_le / ty_le_trang, h) };
        // không vượt phía còn tự do của trang: thu về cho vừa
        let (cho_rong, cho_cao) = (if keo_trai { x1 } else { 1.0 - x0 }, if keo_tren { y1 } else { 1.0 - y0 });
        let he_so = (cho_rong / w2).min(cho_cao / h2).min(1.0);
        let (w2, h2) = (w2 * he_so, h2 * he_so);
        if keo_trai {
            x0 = x1 - w2;
        } else {
            x1 = x0 + w2;
        }
        if keo_tren {
            y0 = y1 - h2;
        } else {
            y1 = y0 + h2;
        }
    }
    ep_vao_trang(&Placement { page: p.page, x_ratio: x0, y_ratio: y0, width_ratio: x1 - x0, height_ratio: y1 - y0 })
}

/// Khung ở góc dưới của trang, cách mép `le` (tỉ lệ trang theo ngang, dọc).
pub fn goc_duoi(trang: u32, rong: f64, cao: f64, phai: bool, le: (f64, f64)) -> Placement {
    ep_vao_trang(&Placement { page: trang, x_ratio: if phai { 1.0 - rong - le.0 } else { le.0 }, y_ratio: 1.0 - cao - le.1, width_ratio: rong, height_ratio: cao })
}

/// Khung ngay dưới một dòng chữ (`chu` = hộp chữ theo tỉ lệ trang: x0, y0, x1, y1), căn giữa theo dòng chữ, cách
/// `khoang` (tỉ lệ trang theo chiều dọc). Kẹp trong trang.
pub fn duoi_chu(trang: u32, chu: (f64, f64, f64, f64), rong: f64, cao: f64, khoang: f64) -> Placement {
    ep_vao_trang(&Placement { page: trang, x_ratio: (chu.0 + chu.2) / 2.0 - rong / 2.0, y_ratio: chu.3 + khoang, width_ratio: rong, height_ratio: cao })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(x: f64, y: f64, w: f64, h: f64) -> Placement {
        Placement { page: 1, x_ratio: x, y_ratio: y, width_ratio: w, height_ratio: h }
    }

    fn gan(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn doi_toa_do_man_ti_le_trang_doc_va_ngang() {
        for (rong, cao) in [(400.0, 565.0), (565.0, 400.0)] {
            let trang = HinhChuNhat { x: 100.0, y: 50.0, rong, cao };
            let (rx, ry) = man_sang_ti_le((100.0 + rong * 0.25, 50.0 + cao * 0.75), &trang);
            assert!(gan(rx, 0.25) && gan(ry, 0.75));
            let khung = ti_le_sang_man(&p(0.25, 0.75, 0.2, 0.1), &trang);
            assert!(gan(khung.x, 100.0 + rong * 0.25) && gan(khung.rong, rong * 0.2) && gan(khung.cao, cao * 0.1));
        }
    }

    #[test]
    fn toa_do_trang_xoay_khop_voi_hinh_hoc_loi() {
        use crate::chuc_nang::ky_so::core::pdf::doc::{PageInfo, Rect};
        use crate::chuc_nang::ky_so::core::pdf::hinh_hoc::{frame, from_user_space, to_placement, to_user_space};
        // Trang 595 × 842 xoay 90: khung nhìn là 842 × 595; khung tỉ lệ → toạ độ trang → ngược lại không đổi
        let trang = PageInfo { media_box: Rect::new(0.0, 0.0, 595.0, 842.0), crop_box: Rect::new(0.0, 0.0, 595.0, 842.0), rotation: 90, number: 1, id: (1, 0) };
        let d = trang.display_box();
        let khung = p(0.1, 0.05, 0.3, 0.1);
        let r = frame(&d, &khung).unwrap();
        let ve = from_user_space(&trang, &to_user_space(&trang, &r));
        assert!((ve.x - r.x).abs() < 1e-6 && (ve.y - r.y).abs() < 1e-6 && (ve.width - r.width).abs() < 1e-6);
        let lai = to_placement(&d, 1, &ve);
        assert!(gan(lai.x_ratio, khung.x_ratio) && gan(lai.y_ratio, khung.y_ratio));
    }

    #[test]
    fn keo_khong_ra_ngoai_trang() {
        let k = keo(&p(0.5, 0.5, 0.3, 0.1), 2.0, 2.0);
        assert!(gan(k.x_ratio, 0.7) && gan(k.y_ratio, 0.9));
        let k = keo(&p(0.5, 0.5, 0.3, 0.1), -2.0, -2.0);
        assert!(gan(k.x_ratio, 0.0) && gan(k.y_ratio, 0.0));
    }

    #[test]
    fn keo_goc_giu_goc_doi_dien() {
        let k = doi_co(&p(0.4, 0.4, 0.2, 0.1), Goc::DuoiPhai, 0.1, 0.05, None);
        assert!(gan(k.x_ratio, 0.4) && gan(k.y_ratio, 0.4) && gan(k.width_ratio, 0.3) && gan(k.height_ratio, 0.15));
        let k = doi_co(&p(0.4, 0.4, 0.2, 0.1), Goc::TrenTrai, 0.1, 0.05, None);
        assert!(gan(k.x_ratio + k.width_ratio, 0.6) && gan(k.y_ratio + k.height_ratio, 0.5));
    }

    #[test]
    fn keo_goc_khong_am_va_khong_duoi_co_toi_thieu() {
        let k = doi_co(&p(0.4, 0.4, 0.2, 0.1), Goc::DuoiPhai, -5.0, -5.0, None);
        assert!(gan(k.width_ratio, CO_TOI_THIEU) && gan(k.height_ratio, CO_TOI_THIEU));
        assert!(gan(k.x_ratio, 0.4) && gan(k.y_ratio, 0.4));
        let k = doi_co(&p(0.4, 0.4, 0.2, 0.1), Goc::TrenTrai, 5.0, 5.0, None);
        assert!(k.width_ratio >= CO_TOI_THIEU && k.height_ratio >= CO_TOI_THIEU);
    }

    #[test]
    fn keo_goc_kep_trong_trang() {
        let k = doi_co(&p(0.4, 0.4, 0.2, 0.1), Goc::DuoiPhai, 5.0, 5.0, None);
        assert!(gan(k.x_ratio + k.width_ratio, 1.0) && gan(k.y_ratio + k.height_ratio, 1.0));
        let k = doi_co(&p(0.4, 0.4, 0.2, 0.1), Goc::TrenTrai, -5.0, -5.0, None);
        assert!(gan(k.x_ratio, 0.0) && gan(k.y_ratio, 0.0));
    }

    #[test]
    fn shift_giu_ti_le_theo_diem_anh() {
        // Trang 0,7 (rộng / cao); khung 0,2 × 0,1 → tỉ lệ điểm ảnh 1,4
        let goc = p(0.2, 0.2, 0.2, 0.1);
        let k = doi_co(&goc, Goc::DuoiPhai, 0.1, 0.0, Some(0.7));
        let (cu, moi) = (goc.width_ratio / goc.height_ratio * 0.7, k.width_ratio / k.height_ratio * 0.7);
        assert!(gan(cu, moi), "tỉ lệ đổi: {cu} → {moi}");
        assert!(k.width_ratio > goc.width_ratio);
        assert!(gan(k.x_ratio, 0.2) && gan(k.y_ratio, 0.2));
    }

    #[test]
    fn shift_giu_ti_le_o_goc_tren_trai_va_sat_mep() {
        let goc = p(0.2, 0.2, 0.2, 0.1);
        let k = doi_co(&goc, Goc::TrenTrai, -0.15, -0.01, Some(0.7));
        assert!(gan(k.width_ratio / k.height_ratio, goc.width_ratio / goc.height_ratio));
        assert!(gan(k.x_ratio + k.width_ratio, 0.4) && gan(k.y_ratio + k.height_ratio, 0.3));
        // kéo vượt mép: vẫn trong trang, vẫn giữ tỉ lệ
        let k = doi_co(&goc, Goc::DuoiPhai, 3.0, 0.0, Some(0.7));
        assert!(k.x_ratio + k.width_ratio <= 1.0 + 1e-9 && k.y_ratio + k.height_ratio <= 1.0 + 1e-9);
        assert!((k.width_ratio / k.height_ratio - goc.width_ratio / goc.height_ratio).abs() < 1e-9);
    }

    #[test]
    fn goc_duoi_phai_va_trai() {
        let k = goc_duoi(3, 0.3, 0.05, true, (0.05, 0.04));
        assert_eq!(k.page, 3);
        assert!(gan(k.x_ratio + k.width_ratio, 0.95) && gan(k.y_ratio + k.height_ratio, 0.96));
        let k = goc_duoi(0, 0.3, 0.05, false, (0.05, 0.04));
        assert!(gan(k.x_ratio, 0.05));
    }

    #[test]
    fn duoi_chu_can_giua_va_kep() {
        let k = duoi_chu(2, (0.5, 0.60, 0.7, 0.62), 0.3, 0.05, 0.01);
        assert!(gan(k.x_ratio, 0.45) && gan(k.y_ratio, 0.63));
        // chữ sát đáy: khung kẹp lại trong trang
        let k = duoi_chu(2, (0.5, 0.97, 0.7, 0.99), 0.3, 0.05, 0.01);
        assert!(gan(k.y_ratio + k.height_ratio, 1.0));
        // chữ sát mép phải
        let k = duoi_chu(2, (0.9, 0.5, 1.0, 0.52), 0.3, 0.05, 0.01);
        assert!(gan(k.x_ratio + k.width_ratio, 1.0));
    }
}
