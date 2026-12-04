//! Phần không giao diện của Nhaplieu.com: địa chỉ trang (online / máy chủ nội bộ), đổi khung sang điểm ảnh thật, WebView con của cửa sổ chính.

pub(crate) mod do_tim;
pub(crate) mod khung_web;
pub(crate) mod may_chu;
pub(crate) mod may_chu_noi_bo;
pub(crate) mod quan_ly;

use std::path::PathBuf;

/// Trang mở đầu của bản online (máy chủ nội bộ: xem `may_chu`).
pub(crate) const TRANG_DAU: &str = "https://v2.nhaplieu.com/";

/// Khung trên màn hình theo điểm ảnh thật: (x, y, rộng, cao), gốc ở góc trên trái vùng vẽ của cửa sổ.
pub(crate) type KhungDiemAnh = (i32, i32, u32, u32);

/// Khung tính bằng điểm egui (góc trên trái, kích thước) → điểm ảnh thật theo `ppp` (điểm ảnh / điểm).
/// Mép làm tròn riêng từng cạnh để hai khung kề nhau không hở / chồng 1 điểm ảnh; cỡ tối thiểu 1×1.
pub(crate) fn sang_diem_anh(min: (f32, f32), co: (f32, f32), ppp: f32) -> KhungDiemAnh {
    let (trai, tren) = ((min.0 * ppp).round(), (min.1 * ppp).round());
    let (phai, duoi) = (((min.0 + co.0) * ppp).round(), ((min.1 + co.1) * ppp).round());
    (trai as i32, tren as i32, (phai - trai).max(1.0) as u32, (duoi - tren).max(1.0) as u32)
}

/// Thư mục dữ liệu của WebView (cookie, phiên đăng nhập, bộ nhớ đệm) trong thư mục dữ liệu app — không để WebView2
/// tự tạo thư mục cạnh file chạy (thường nằm ở Downloads).
pub(crate) fn thu_muc_web() -> PathBuf {
    crate::chung::du_lieu_an::goc_du_lieu().join("nhap_lieu").join("web")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn doi_khung_theo_ti_le_man_hinh() {
        assert_eq!(sang_diem_anh((0.0, 30.0), (800.0, 500.0), 1.0), (0, 30, 800, 500));
        assert_eq!(sang_diem_anh((10.0, 30.0), (800.0, 500.0), 1.5), (15, 45, 1200, 750));
        assert_eq!(sang_diem_anh((10.0, 30.0), (800.0, 500.0), 2.0), (20, 60, 1600, 1000));
    }

    #[test]
    fn khung_le_lam_tron_theo_mep() {
        // 0.5 điểm × 1.25: mép trái 13 (12.5 làm tròn lên), mép phải round(112.5) = 113 → rộng 100
        assert_eq!(sang_diem_anh((10.0, 10.0), (80.4, 80.4), 1.25), (13, 13, 100, 100));
    }

    #[test]
    fn khung_rong_khong_ve_kich_thuoc_0() {
        assert_eq!(sang_diem_anh((5.0, 5.0), (0.0, 0.0), 1.0), (5, 5, 1, 1));
    }

    #[test]
    fn trang_dau_la_https_nhaplieu() {
        assert!(TRANG_DAU.starts_with("https://") && TRANG_DAU.contains("nhaplieu.com"));
    }
}
