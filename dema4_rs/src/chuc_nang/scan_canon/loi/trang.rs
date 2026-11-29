//! Xử lý ảnh từng trang quét: giải JPEG, thu về ~100 dpi, dò trắng, ảnh nhỏ cho lưới.

use std::path::Path;

use crate::chung::pdf::anh::Anh;
use crate::chung::phan_tich::chi_so_trang::{phan_loai, tinh_chi_so, ChiSoTrang, LoaiTrang};
use crate::chung::phan_tich::phan_tich_trang::{anh_nho, CauHinhPhanTich};

/// Ngưỡng chỉ số trắng đã chốt cho ảnh 100 dpi.
const DPI_DO_TRANG: f32 = 100.0;

/// Ngưỡng dò trắng (tỷ lệ, 0.01 = 1 %); mặc định bằng của Tách.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NguongTrang {
    pub trang: f32,
    pub nghi: f32,
}

impl Default for NguongTrang {
    fn default() -> Self {
        let ch = CauHinhPhanTich::default();
        Self { trang: ch.nguong_trang, nghi: ch.nguong_nghi }
    }
}

// Chỉ số trắng, kích thước và dpi để bước duyệt trang dùng; lưới hiện chỉ đọc ảnh nhỏ và loại.
#[allow(dead_code)]
#[derive(Clone)]
pub struct KetQuaTrang {
    /// Ảnh xám cạnh dài `CANH_ANH_NHO` cho lưới.
    pub anh_nho: Anh,
    pub chi_so: ChiSoTrang,
    pub loai: LoaiTrang,
    pub rong: u32,
    pub cao: u32,
    pub dpi: u32,
}

/// Giải mã JPEG thành ảnh RGB đủ kích thước (ảnh xám nhân ra 3 kênh).
pub(crate) fn giai_jpeg(du_lieu: &[u8]) -> Result<Anh, String> {
    use zune_core::bytestream::ZCursor;
    use zune_core::colorspace::ColorSpace;
    let mut gm = zune_jpeg::JpegDecoder::new(ZCursor::new(du_lieu));
    gm.decode_headers().map_err(|e| format!("{e:?}"))?;
    let (rong, cao) = gm.dimensions().ok_or("không đọc được kích thước ảnh")?;
    let kenh = gm.output_colorspace().map_or(0, |c| c.num_components());
    if rong == 0 || cao == 0 || !matches!(gm.output_colorspace(), Some(ColorSpace::RGB | ColorSpace::Luma)) {
        return Err("kiểu ảnh JPEG không hỗ trợ".into());
    }
    let mau = gm.decode().map_err(|e| format!("{e:?}"))?;
    if mau.len() < rong * cao * kenh {
        return Err("ảnh hỏng".into());
    }
    let du_lieu = if kenh == 1 { mau.iter().flat_map(|&v| [v, v, v]).collect() } else { mau };
    Ok(Anh { rong, cao, kenh: 3, du_lieu })
}

/// Xử lý một file JPEG quét ở `dpi`: kích thước, chỉ số trắng, loại theo `nguong`, ảnh nhỏ.
pub fn xu_ly_trang(jpeg: &Path, dpi: u32, nguong: NguongTrang) -> Result<KetQuaTrang, String> {
    let bytes = std::fs::read(jpeg).map_err(|e| format!("{}: {e}", jpeg.display()))?;
    let anh = giai_jpeg(&bytes).map_err(|e| format!("{}: {e}", jpeg.display()))?;
    let (rong, cao) = (anh.rong as u32, anh.cao as u32);
    let r100 = if dpi as f32 > DPI_DO_TRANG { anh.thu_nho(DPI_DO_TRANG / dpi as f32) } else { anh };
    let chi_so = tinh_chi_so(&r100);
    Ok(KetQuaTrang { anh_nho: anh_nho(&r100), chi_so, loai: phan_loai(chi_so, nguong.trang, nguong.nghi), rong, cao, dpi })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chuc_nang::scan_canon::loi::gia::{sinh_jpeg, KieuTrang};
    use crate::chuc_nang::scan_canon::loi::may_quet::Mau;
    use crate::chung::phan_tich::phan_tich_trang::CANH_ANH_NHO;

    fn xu_ly(kieu: KieuTrang, dpi: u32, mau: Mau) -> KetQuaTrang {
        let d = std::env::temp_dir().join(format!("dema4_sc_trang_{}_{kieu:?}_{dpi}_{mau:?}.jpg", std::process::id()));
        std::fs::write(&d, sinh_jpeg(kieu, dpi, mau, 80).unwrap()).unwrap();
        let kq = xu_ly_trang(&d, dpi, NguongTrang::default());
        let _ = std::fs::remove_file(&d);
        kq.unwrap()
    }

    #[test]
    fn trang_tinh_la_trang() {
        let kq = xu_ly(KieuTrang::Trang, 100, Mau::Mau);
        assert_eq!(kq.loai, LoaiTrang::Trang);
        assert_eq!((kq.rong, kq.cao, kq.dpi), (827, 1169, 100));
    }

    #[test]
    fn dau_nho_o_goc_la_nghi_trang() {
        assert_eq!(xu_ly(KieuTrang::DauNho, 100, Mau::Mau).loai, LoaiTrang::NghiTrang);
    }

    #[test]
    fn trang_chu_la_noi_dung() {
        assert_eq!(xu_ly(KieuTrang::ChuDam, 100, Mau::Mau).loai, LoaiTrang::NoiDung);
    }

    #[test]
    fn anh_xam_mot_kenh_cung_dung() {
        assert_eq!(xu_ly(KieuTrang::Trang, 100, Mau::Xam).loai, LoaiTrang::Trang);
        assert_eq!(xu_ly(KieuTrang::ChuDam, 100, Mau::Xam).loai, LoaiTrang::NoiDung);
    }

    #[test]
    fn do_phan_giai_cao_thu_ve_100_dpi_van_phan_loai_dung() {
        for (kieu, loai) in [(KieuTrang::Trang, LoaiTrang::Trang), (KieuTrang::DauNho, LoaiTrang::NghiTrang), (KieuTrang::ChuDam, LoaiTrang::NoiDung)] {
            let kq = xu_ly(kieu, 200, Mau::Mau);
            assert_eq!(kq.loai, loai, "{kieu:?}");
            assert_eq!((kq.rong, kq.dpi), (1654, 200));
        }
    }

    #[test]
    fn anh_nho_co_canh_dai_dung() {
        let kq = xu_ly(KieuTrang::ChuDam, 100, Mau::Mau);
        assert_eq!(kq.anh_nho.kenh, 1);
        assert_eq!(kq.anh_nho.rong.max(kq.anh_nho.cao), CANH_ANH_NHO);
        assert!(kq.anh_nho.cao > kq.anh_nho.rong, "giữ tỷ lệ dọc");
    }

    #[test]
    fn nguong_rieng_doi_loai() {
        let d = std::env::temp_dir().join(format!("dema4_sc_trang_nguong_{}.jpg", std::process::id()));
        std::fs::write(&d, sinh_jpeg(KieuTrang::DauNho, 100, Mau::Mau, 80).unwrap()).unwrap();
        let kq = xu_ly_trang(&d, 100, NguongTrang { trang: 0.5, nghi: 0.6 });
        let _ = std::fs::remove_file(&d);
        assert_eq!(kq.unwrap().loai, LoaiTrang::Trang);
    }

    #[test]
    fn file_hong_hoac_khong_co_la_loi() {
        let d = std::env::temp_dir().join(format!("dema4_sc_trang_hong_{}.jpg", std::process::id()));
        std::fs::write(&d, b"khong phai jpeg").unwrap();
        assert!(xu_ly_trang(&d, 100, NguongTrang::default()).is_err());
        let _ = std::fs::remove_file(&d);
        assert!(xu_ly_trang(&d, 100, NguongTrang::default()).is_err());
    }

    /// Đo tay: `cargo test --release do_toc_do_xu_ly_trang -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn do_toc_do_xu_ly_trang() {
        let d = std::env::temp_dir().join(format!("dema4_sc_trang_do_{}.jpg", std::process::id()));
        for mau in [Mau::Mau, Mau::Xam] {
            std::fs::write(&d, sinh_jpeg(KieuTrang::ChuDam, 300, mau, 80).unwrap()).unwrap();
            xu_ly_trang(&d, 300, NguongTrang::default()).unwrap();
            let t = std::time::Instant::now();
            for _ in 0..5 {
                xu_ly_trang(&d, 300, NguongTrang::default()).unwrap();
            }
            println!("{mau:?} 300 dpi: {:.1} ms / trang", t.elapsed().as_secs_f64() * 200.0);
        }
        let _ = std::fs::remove_file(&d);
    }
}
