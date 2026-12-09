//! Nhãn tự động của trang Tách: suy ra từ kết quả thô của động cơ phân tích (`chung::phan_tich`) + Cấu hình
//! (hàm thuần — đổi ngưỡng / mã index / độ tin cậy không render lại).

use super::nhan::Nhan;
use crate::chung::phan_tich::chi_so_trang::{phan_loai, LoaiTrang};
use crate::chung::phan_tich::huong_trang::ket_luan;
use crate::chung::phan_tich::phan_tich_trang::{la_index, CauHinhPhanTich, KetQuaTrang};

/// Nhãn tự động của trang.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NhanTuDong {
    pub nhan: Nhan,
    pub nghi_trang: bool,
    /// Góc đề xuất (90/180/270) khi mô hình cho là trang scan bị xoay.
    pub nghi_xoay: Option<u16>,
}

/// Gán nhãn tự động: index trước, rồi trắng / nghi trắng; chỉ trang nội dung mới xét Nghi xoay.
pub fn gan_nhan(kq: &KetQuaTrang, ch: &CauHinhPhanTich) -> NhanTuDong {
    if ch.quet_ma && la_index(&kq.ma, &ch.ma_index) {
        return NhanTuDong { nhan: Nhan::Index, nghi_trang: false, nghi_xoay: None };
    }
    let loai = match (ch.quet_trang, kq.chi_so) {
        (true, Some(cs)) => phan_loai(cs, ch.nguong_trang, ch.nguong_nghi),
        _ => LoaiTrang::NoiDung,
    };
    match loai {
        LoaiTrang::Trang => NhanTuDong { nhan: Nhan::Trang, nghi_trang: false, nghi_xoay: None },
        LoaiTrang::NghiTrang => NhanTuDong { nhan: Nhan::NoiDung, nghi_trang: true, nghi_xoay: None },
        LoaiTrang::NoiDung => {
            let nghi_xoay = if ch.quet_xoay { kq.huong.as_ref().and_then(|pb| ket_luan(pb, ch.tin_cay_xoay)).map(|h| h.goc).filter(|&g| g != 0) } else { None };
            NhanTuDong { nhan: Nhan::NoiDung, nghi_trang: false, nghi_xoay }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chung::phan_tich::chi_so_trang::ChiSoTrang;
    use crate::chung::phan_tich::doc_ma::MaDoc;
    use crate::chung::phan_tich::huong_trang::PhanBoHuong;
    use crate::chung::phan_tich::phan_tich_trang::la_noi_dung;

    fn ma(g: &str, loi: bool) -> MaDoc {
        MaDoc { gia_tri: g.into(), loi_checksum: loi }
    }

    #[test]
    fn gan_nhan_theo_thu_tu_uu_tien() {
        let ch = CauHinhPhanTich::default();
        let trang_co_ma = KetQuaTrang { loai_quet: Some(crate::chung::cau_hinh::LoaiMa::Code128), ma: vec![ma("NAMSAO-TACH", false)], chi_so: Some(ChiSoTrang { dam: 0.0, mau: 0.0 }), huong: None };
        assert_eq!(gan_nhan(&trang_co_ma, &ch).nhan, Nhan::Index, "trang vừa có mã vừa trắng → index");
        let trang = KetQuaTrang { chi_so: Some(ChiSoTrang { dam: 0.002, mau: 0.0 }), ..Default::default() };
        assert_eq!(gan_nhan(&trang, &ch).nhan, Nhan::Trang);
        let nghi = KetQuaTrang { chi_so: Some(ChiSoTrang { dam: 0.02, mau: 0.0 }), ..Default::default() };
        assert!(gan_nhan(&nghi, &ch).nghi_trang);
        let xoay = KetQuaTrang { chi_so: Some(ChiSoTrang { dam: 0.2, mau: 0.0 }), huong: Some(PhanBoHuong { tang_1: [0.05, 0.05, 0.85, 0.05], tang_2: None }), ..Default::default() };
        assert_eq!(gan_nhan(&xoay, &ch).nghi_xoay, Some(180));
        assert_eq!(gan_nhan(&xoay, &CauHinhPhanTich { tin_cay_xoay: 0.9, ..ch.clone() }).nghi_xoay, None, "tăng độ tin cậy → bỏ cờ");
        assert_eq!(gan_nhan(&xoay, &CauHinhPhanTich { quet_xoay: false, ..ch.clone() }).nghi_xoay, None);
        // Tắt quét mã → không có index dù có mã trong kết quả cũ
        assert_eq!(gan_nhan(&trang_co_ma, &CauHinhPhanTich { quet_ma: false, ..ch.clone() }).nhan, Nhan::Trang);
        // Đổi ngưỡng → nhãn đổi, không cần render
        assert_eq!(gan_nhan(&nghi, &CauHinhPhanTich { nguong_trang: 0.03, ..ch }).nhan, Nhan::Trang);
    }

    /// `la_noi_dung` của động cơ phân tích phải khớp đúng điều kiện nơi `gan_nhan` cho trang chạy hướng:
    /// nhãn Nội dung và không Nghi trắng — trên mọi tổ hợp mã index, chỉ số, ngưỡng, loại quét.
    #[test]
    fn la_noi_dung_khop_gan_nhan() {
        let mut so_noi_dung = 0;
        for co_ma in [false, true] {
            for dam in [0.0, 0.002, 0.01, 0.02, 0.032, 0.2] {
                for (nguong_trang, nguong_nghi) in [(0.01, 0.032), (0.03, 0.05), (0.0, 0.0)] {
                    for (quet_trang, quet_ma) in [(true, true), (true, false), (false, true), (false, false)] {
                        let kq = KetQuaTrang { loai_quet: Some(crate::chung::cau_hinh::LoaiMa::Code128), ma: if co_ma { vec![ma("NAMSAO-TACH", false)] } else { vec![] }, chi_so: Some(ChiSoTrang { dam, mau: 0.0 }), huong: None };
                        let ch = CauHinhPhanTich { quet_trang, quet_ma, nguong_trang, nguong_nghi, ..Default::default() };
                        let nhan = gan_nhan(&kq, &CauHinhPhanTich { quet_xoay: false, ..ch.clone() });
                        let mong_doi = nhan.nhan == Nhan::NoiDung && !nhan.nghi_trang;
                        assert_eq!(la_noi_dung(&kq, &ch), mong_doi, "ma {co_ma} dam {dam} ngưỡng {nguong_trang}/{nguong_nghi} quét {quet_trang}/{quet_ma}");
                        so_noi_dung += mong_doi as usize;
                    }
                }
            }
        }
        assert!(so_noi_dung > 0 && so_noi_dung < 2 * 6 * 3 * 4, "bộ mẫu phải có cả hai kết quả");
    }
}

/// Hai mẫu thật qua hàng đợi phân tích, so nhãn tự động (`gan_nhan`) với nhãn tay.
#[cfg(test)]
mod hang_doi_mau {
    use super::*;
    use crate::chung::phan_tich::hang_doi::{chay, viec_ca_thu_muc, HangDoi, SuKienPhanTich};
    use std::collections::HashMap;
    use std::path::PathBuf;
    use std::sync::atomic::AtomicBool;
    use std::sync::{mpsc, Arc};

    /// Mẫu 1 qua hàng đợi thật: index 209/209, blank 1/1, không thừa.
    #[test]
    #[ignore = "cần DEMA4_MAU_TACH (thư mục mẫu 1)"]
    fn phan_tich_mau_1() {
        let mau = crate::chuc_nang::tach_van_ban::core::thu_muc_mau().expect("đặt DEMA4_MAU_TACH");
        let ten = ["L1_05_13.pdf", "L1_06_14.pdf"];
        let pdf: Vec<PathBuf> = ten.iter().map(|t| mau.join("pdf_goc").join(t)).collect();
        let nhan_tay = std::fs::read_to_string(mau.join("index_and_blank.txt")).unwrap();
        let (bang, _) = crate::chuc_nang::tach_van_ban::core::nhan::doc_file_nhan(&nhan_tay, &|_| None).unwrap();
        let t0 = std::time::Instant::now();
        let so_luong = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4);
        let ch = CauHinhPhanTich::default();
        let hang = HangDoi::moi(viec_ca_thu_muc(&[491, 405]));
        let (gui, nhan) = mpsc::channel();
        chay(hang, Arc::new(pdf), ch.clone(), so_luong, gui);
        let mut sai = Vec::new();
        let (mut n_index, mut n_trang, mut n_xoay) = (0, 0, 0);
        for sk in nhan {
            let SuKienPhanTich::Trang { viec, kq, .. } = sk else { if matches!(sk, SuKienPhanTich::Xong) { break } else { panic!("lỗi trang") } };
            let nhan = gan_nhan(&kq, &ch);
            let chuan = bang.get(&format!("pdf_goc/{}", ten[viec.file])).and_then(|m| m.get(&viec.trang)).copied().unwrap_or(Nhan::NoiDung);
            if chuan == Nhan::Trang || nhan.nghi_xoay.is_some() || nhan.nghi_trang {
                println!("  {} tr.{}: máy {:?}, tay {:?}, chỉ số {:?}, hướng {:?}", ten[viec.file], viec.trang, nhan, chuan, kq.chi_so, kq.huong);
            }
            n_index += (nhan.nhan == Nhan::Index) as usize;
            n_trang += (nhan.nhan == Nhan::Trang) as usize;
            n_xoay += nhan.nghi_xoay.is_some() as usize;
            // Trang trắng theo nhãn tay mà có dấu màu → Nghi trắng (người dùng tự phân loại) cũng là đúng
            let sai_trang = (nhan.nhan == Nhan::Trang && chuan != Nhan::Trang) || (chuan == Nhan::Trang && nhan.nhan != Nhan::Trang && !nhan.nghi_trang);
            if (nhan.nhan == Nhan::Index) != (chuan == Nhan::Index) || sai_trang {
                sai.push((ten[viec.file], viec.trang, nhan, chuan));
            }
        }
        println!("896 trang, {} luồng: {:.1} s; index {n_index}, trắng {n_trang}, nghi xoay {n_xoay}", so_luong, t0.elapsed().as_secs_f64());
        assert!(sai.is_empty(), "{sai:?}");
        assert_eq!(n_index, 209);
    }

    /// Mẫu 2 qua hàng đợi thật, so với nhãn tay: index, bảng nhầm lẫn trắng / nghi trắng / nội dung, cờ nghi xoay, thời gian.
    #[test]
    #[ignore = "cần DEMA4_MAU2 + DEMA4_MAU2_NHAN, chạy ~10 phút"]
    fn phan_tich_mau_2() {
        let thu_muc = PathBuf::from(std::env::var_os("DEMA4_MAU2").expect("đặt DEMA4_MAU2"));
        let nhan_tay = std::fs::read_to_string(std::env::var_os("DEMA4_MAU2_NHAN").expect("đặt DEMA4_MAU2_NHAN")).unwrap();
        let ten = |p: &std::path::Path| p.file_stem().unwrap().to_string_lossy().to_string();
        let mut chuan: HashMap<(String, usize), Nhan> = HashMap::new();
        for d in nhan_tay.lines() {
            let c: Vec<&str> = d.trim().split(';').collect();
            if c.len() == 3 {
                chuan.insert((ten(std::path::Path::new(c[0])), c[1].parse().unwrap()), if c[2] == "index" { Nhan::Index } else { Nhan::Trang });
            }
        }
        let (gui_tim, _n) = mpsc::channel();
        let pdf = crate::chung::pdf::dem::tim_file_pdf(&thu_muc.to_string_lossy(), &AtomicBool::new(false), &gui_tim);
        let so_trang: Vec<usize> = pdf.iter().map(|p| mupdf::Document::open(p.to_string_lossy().as_ref()).unwrap().page_count().unwrap() as usize).collect();
        let so_luong = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4);
        let ch = CauHinhPhanTich::default();
        let t0 = std::time::Instant::now();
        let (gui, nhan) = mpsc::channel();
        chay(HangDoi::moi(viec_ca_thu_muc(&so_trang)), Arc::new(pdf.clone()), ch.clone(), so_luong, gui);
        // bảng[nhãn tay: 0 nội dung, 1 trắng, 2 index][máy: 0 nội dung, 1 nghi trắng, 2 trắng, 3 index]
        let mut bang = [[0usize; 4]; 3];
        let (mut nghi_xoay, mut tang_2, mut tong) = (0, 0, 0);
        let mut sot_index = Vec::new();
        // DEMA4_GHI_TSV = đường dẫn → ghi số liệu từng trang để thử ngưỡng không cần render lại
        let mut tsv = std::env::var_os("DEMA4_GHI_TSV").map(|p| std::fs::File::create(p).unwrap());
        for sk in nhan {
            let SuKienPhanTich::Trang { viec, kq, .. } = sk else { if matches!(sk, SuKienPhanTich::Xong) { break } else { continue } };
            tong += 1;
            let nhan = gan_nhan(&kq, &ch);
            let tay = match chuan.get(&(ten(&pdf[viec.file]), viec.trang)) { Some(Nhan::Index) => 2, Some(_) => 1, None => 0 };
            if let Some(f) = tsv.as_mut() {
                use std::io::Write;
                let cs = kq.chi_so.unwrap_or_default();
                let h = kq.huong.map(|h| format!("{:?}|{:?}", h.tang_1, h.tang_2)).unwrap_or_default();
                writeln!(f, "{}\t{}\t{tay}\t{}\t{}\t{}\t{h}", ten(&pdf[viec.file]), viec.trang, cs.dam, cs.mau, (nhan.nhan == Nhan::Index) as u8).unwrap();
            }
            let may = match (nhan.nhan, nhan.nghi_trang) { (Nhan::Index, _) => 3, (Nhan::Trang, _) => 2, (_, true) => 1, _ => 0 };
            bang[tay][may] += 1;
            if tay == 2 && may != 3 { sot_index.push((ten(&pdf[viec.file]), viec.trang)); }
            nghi_xoay += nhan.nghi_xoay.is_some() as usize;
            tang_2 += kq.huong.is_some_and(|h| h.tang_2.is_some()) as usize;
        }
        let tg = t0.elapsed().as_secs_f64();
        println!("{tong} trang, {so_luong} luồng: {tg:.0} s ({:.1} ms/trang/lõi)", tg * 1e3 * so_luong as f64 / tong as f64);
        println!("tay \\ máy      nội dung  nghi trắng  trắng  index");
        for (i, t) in ["nội dung", "trắng", "index"].iter().enumerate() {
            println!("{t:10} {:>9} {:>11} {:>6} {:>6}", bang[i][0], bang[i][1], bang[i][2], bang[i][3]);
        }
        let may_trang: usize = (0..3).map(|i| bang[i][2]).sum();
        let tay_trang: usize = bang[1].iter().sum();
        println!("Trắng máy đúng {:.2} %, trắng lọt nội dung {:.2} %, nghi trắng {}, nghi xoay {nghi_xoay} (tầng 2: {tang_2}), sót index {sot_index:?}",
            bang[1][2] as f64 * 100.0 / may_trang as f64, bang[1][0] as f64 * 100.0 / tay_trang as f64, (0..3).map(|i| bang[i][1]).sum::<usize>());
        assert_eq!(bang[0][3] + bang[1][3], 0, "gán index thừa");
        assert!(sot_index.len() <= 2, "sót index {sot_index:?}");
        assert!(bang[1][2] as f64 / may_trang as f64 >= 0.995);
        assert!(bang[1][0] as f64 / tay_trang as f64 <= 0.01);
    }
}
