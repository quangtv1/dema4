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

/// Ngưỡng Otsu của ảnh xám 8 bit: mức tách hai nhóm điểm sáng / tối với phương sai giữa nhóm lớn nhất.
fn nguong_otsu(xam: &[u8]) -> u8 {
    let mut bd = [0u64; 256];
    for &v in xam {
        bd[v as usize] += 1;
    }
    let tong = xam.len() as f64;
    let tong_gt: f64 = bd.iter().enumerate().map(|(i, &n)| i as f64 * n as f64).sum();
    let (mut n0, mut gt0, mut tot, mut nguong) = (0f64, 0f64, -1f64, 128u8);
    for (i, &n) in bd.iter().enumerate() {
        n0 += n as f64;
        if n0 == 0.0 {
            continue;
        }
        let n1 = tong - n0;
        if n1 == 0.0 {
            break;
        }
        gt0 += i as f64 * n as f64;
        let (m0, m1) = (gt0 / n0, (tong_gt - gt0) / n1);
        let pt = n0 * n1 * (m0 - m1) * (m0 - m1);
        if pt > tot {
            (tot, nguong) = (pt, i as u8);
        }
    }
    nguong
}

/// JPEG của trang quét → JPEG xám chỉ còn hai mức (đen / trắng) theo ngưỡng Otsu, ghi lại với `chat_luong` và `dpi`.
pub fn nhi_phan_hoa_jpeg(du_lieu: &[u8], chat_luong: u8, dpi: u32) -> Result<Vec<u8>, String> {
    let anh = giai_jpeg(du_lieu)?;
    let xam: Vec<u8> = anh.du_lieu.as_chunks::<3>().0.iter().map(|p| ((u32::from(p[0]) * 299 + u32::from(p[1]) * 587 + u32::from(p[2]) * 114) / 1000) as u8).collect();
    let nguong = nguong_otsu(&xam);
    let nhi: Vec<u8> = xam.iter().map(|&v| if v > nguong { 255 } else { 0 }).collect();
    let (rong, cao) = (u16::try_from(anh.rong).map_err(|_| "ảnh quá lớn")?, u16::try_from(anh.cao).map_err(|_| "ảnh quá lớn")?);
    let mut ra = Vec::new();
    let mut bm = jpeg_encoder::Encoder::new(&mut ra, chat_luong.clamp(1, 100));
    let d = u16::try_from(dpi).unwrap_or(300);
    bm.set_density(jpeg_encoder::PixelDensity::dpi(d));
    bm.encode(&nhi, rong, cao, jpeg_encoder::ColorType::Luma).map_err(|e| e.to_string())?;
    Ok(ra)
}

/// Nhị phân hoá một file JPEG trang tại chỗ (ghi file tạm rồi đổi tên: không để file ghi dở).
pub fn nhi_phan_hoa_tep(tep: &Path, chat_luong: u8, dpi: u32) -> Result<(), String> {
    let bytes = std::fs::read(tep).map_err(|e| format!("{}: {e}", tep.display()))?;
    let moi = nhi_phan_hoa_jpeg(&bytes, chat_luong, dpi).map_err(|e| format!("{}: {e}", tep.display()))?;
    let tam = tep.with_extension("jpg.tmp");
    std::fs::write(&tam, moi).map_err(|e| format!("{}: {e}", tam.display()))?;
    std::fs::rename(&tam, tep).map_err(|e| format!("{}: {e}", tep.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chuc_nang::scan_canon::core::gia::{sinh_jpeg, KieuTrang};
    use crate::chuc_nang::scan_canon::core::may_quet::Mau;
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

    #[test]
    fn nhi_phan_hoa_chi_con_hai_muc_va_giu_kich_thuoc() {
        // Nền sáng 200, chữ tối 80: cả hai nằm trên / dưới ngưỡng Otsu
        let (r, c) = (64usize, 48usize);
        let mut xam = vec![200u8; r * c];
        for y in 10..20 {
            xam[y * r + 8..y * r + 40].fill(80);
        }
        let mut jpeg = Vec::new();
        jpeg_encoder::Encoder::new(&mut jpeg, 100).encode(&xam, r as u16, c as u16, jpeg_encoder::ColorType::Luma).unwrap();
        let ra = nhi_phan_hoa_jpeg(&jpeg, 100, 300).unwrap();
        let anh = giai_jpeg(&ra).unwrap();
        assert_eq!((anh.rong, anh.cao), (r, c));
        let toi = anh.du_lieu.chunks_exact(3).filter(|p| p[0] < 40).count();
        let sang = anh.du_lieu.chunks_exact(3).filter(|p| p[0] > 215).count();
        assert!(toi >= 250 && sang >= 2500 && toi + sang >= r * c * 95 / 100, "tối {toi}, sáng {sang}");
        assert!(nhi_phan_hoa_jpeg(b"khong phai jpeg", 100, 300).is_err());
    }

    #[test]
    fn nhi_phan_hoa_tep_ghi_de_an_toan() {
        let d = std::env::temp_dir().join(format!("dema4_sc_nhi_phan_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let tep = d.join("p000001.jpg");
        std::fs::write(&tep, sinh_jpeg(KieuTrang::ChuDam, 100, Mau::Mau, 90).unwrap()).unwrap();
        nhi_phan_hoa_tep(&tep, 100, 100).unwrap();
        assert!(giai_jpeg(&std::fs::read(&tep).unwrap()).is_ok());
        assert!(!d.join("p000001.jpg.tmp").exists());
        assert!(nhi_phan_hoa_tep(&d.join("khong_co.jpg"), 100, 100).is_err());
        let _ = std::fs::remove_dir_all(&d);
    }
}
