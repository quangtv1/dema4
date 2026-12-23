//! Nhãn tự động của trang Tách: suy ra từ kết quả thô của động cơ phân tích (`chung::phan_tich`) + Cấu hình
//! (hàm thuần — đổi ngưỡng / mã index / độ tin cậy không render lại).

use super::nhan::Nhan;
use crate::chung::phan_tich::chi_so_trang::{phan_loai, LoaiTrang};
use crate::chung::phan_tich::huong_trang::ket_luan;
use crate::chung::phan_tich::khop_tu::co_tu;
use crate::chung::phan_tich::phan_tich_trang::{la_index, CauHinhPhanTich, KetQuaTrang};

/// Nhãn tự động của trang.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NhanTuDong {
    pub nhan: Nhan,
    pub nghi_trang: bool,
    /// Góc đề xuất (90/180/270) khi mô hình cho là trang scan bị xoay.
    pub nghi_xoay: Option<u16>,
    /// Đầu trang có cụm từ khoá Nghi cắt (gợi ý trang đầu văn bản).
    pub nghi_tach: bool,
}

/// Gán nhãn tự động: index trước, rồi trắng / nghi trắng; chỉ trang nội dung mới xét Nghi xoay và Nghi cắt.
pub fn gan_nhan(kq: &KetQuaTrang, ch: &CauHinhPhanTich) -> NhanTuDong {
    if ch.quet_ma && la_index(&kq.ma, &ch.ma_index) {
        return NhanTuDong { nhan: Nhan::Index, nghi_trang: false, nghi_xoay: None, nghi_tach: false };
    }
    let loai = match (ch.quet_trang, kq.chi_so) {
        (true, Some(cs)) => phan_loai(cs, ch.nguong_trang, ch.nguong_nghi),
        _ => LoaiTrang::NoiDung,
    };
    match loai {
        LoaiTrang::Trang => NhanTuDong { nhan: Nhan::Trang, nghi_trang: false, nghi_xoay: None, nghi_tach: false },
        LoaiTrang::NghiTrang => NhanTuDong { nhan: Nhan::NoiDung, nghi_trang: true, nghi_xoay: None, nghi_tach: false },
        LoaiTrang::NoiDung => {
            let nghi_xoay = if ch.quet_xoay { kq.huong.as_ref().and_then(|pb| ket_luan(pb, ch.tin_cay_xoay)).map(|h| h.goc).filter(|&g| g != 0) } else { None };
            let nghi_tach = ch.quet_chu && kq.chu_dau.as_deref().is_some_and(|chu| co_tu(chu, &ch.tu_nghi_tach));
            NhanTuDong { nhan: Nhan::NoiDung, nghi_trang: false, nghi_xoay, nghi_tach }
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
        let trang_co_ma = KetQuaTrang { chu_dau: None, loai_quet: Some(crate::chung::cau_hinh::LoaiMa::Code128), ma: vec![ma("NAMSAO-TACH", false)], chi_so: Some(ChiSoTrang { dam: 0.0, mau: 0.0 }), huong: None };
        assert_eq!(gan_nhan(&trang_co_ma, &ch).nhan, Nhan::Index, "trang vừa có mã vừa trắng → index");
        let trang = KetQuaTrang { chi_so: Some(ChiSoTrang { dam: 0.002, mau: 0.0 }), ..Default::default() };
        assert_eq!(gan_nhan(&trang, &ch).nhan, Nhan::Trang);
        let nghi = KetQuaTrang { chi_so: Some(ChiSoTrang { dam: 0.02, mau: 0.0 }), ..Default::default() };
        assert!(gan_nhan(&nghi, &ch).nghi_trang);
        let xoay = KetQuaTrang { chi_so: Some(ChiSoTrang { dam: 0.2, mau: 0.0 }), huong: Some(PhanBoHuong { tang_1: [0.05, 0.05, 0.85, 0.05], tang_2: None }), ..Default::default() };
        assert_eq!(gan_nhan(&xoay, &ch).nghi_xoay, Some(180));
        assert_eq!(gan_nhan(&xoay, &CauHinhPhanTich { tin_cay_xoay: 0.9, ..ch.clone() }).nghi_xoay, None, "tăng độ tin cậy → bỏ cờ");
        assert_eq!(gan_nhan(&xoay, &CauHinhPhanTich { quet_xoay: false, ..ch.clone() }).nghi_xoay, None);
        // Nghi cắt: chữ đầu trang có cụm từ khoá; đổi cụm từ / tắt đọc chữ → nhãn đổi, không cần đọc lại
        let bat = CauHinhPhanTich { quet_chu: true, ..ch.clone() };
        let dau_vb = KetQuaTrang { chi_so: Some(ChiSoTrang { dam: 0.2, mau: 0.0 }), chu_dau: Some("UYBANNHANDAN\nCNGHOAXAHICHNGHAVITNAM\nQUYETDINH".into()), ..Default::default() };
        assert!(gan_nhan(&dau_vb, &bat).nghi_tach);
        assert!(!gan_nhan(&dau_vb, &ch).nghi_tach, "chưa bật đọc chữ");
        assert!(!gan_nhan(&dau_vb, &CauHinhPhanTich { tu_nghi_tach: vec![vec!["TỜ TRÌNH".into()]], ..bat.clone() }).nghi_tach);
        assert!(gan_nhan(&dau_vb, &CauHinhPhanTich { tu_nghi_tach: vec![vec!["=Quyết định".into()]], ..bat.clone() }).nghi_tach);
        assert!(!gan_nhan(&KetQuaTrang { chu_dau: Some(String::new()), ..xoay.clone() }, &bat).nghi_tach, "trang không đọc ra chữ");
        assert!(!gan_nhan(&KetQuaTrang { chu_dau: dau_vb.chu_dau.clone(), ..nghi.clone() }, &bat).nghi_tach, "trang Nghi trắng không xét Nghi cắt");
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
                        let kq = KetQuaTrang { chu_dau: None, loai_quet: Some(crate::chung::cau_hinh::LoaiMa::Code128), ma: if co_ma { vec![ma("NAMSAO-TACH", false)] } else { vec![] }, chi_so: Some(ChiSoTrang { dam, mau: 0.0 }), huong: None };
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

    /// Đo Nghi cắt trên bộ hồ sơ có đáp án: `DEMA4_MAU_NGHI_CAT` = thư mục PDF, `DEMA4_MAU_NGHI_CAT_DAU` = tệp mỗi dòng
    /// `tên.pdf<TAB>trang đầu văn bản, cách nhau dấu phẩy`; `DEMA4_TU_NGHI_CAT` = cụm từ khoá (trống = mặc định). In số
    /// trang bị nghi, số đầu văn bản bắt trúng / sót (không tính trang 1) và thời gian.
    #[test]
    #[ignore = "cần DEMA4_MAU_NGHI_CAT + DEMA4_MAU_NGHI_CAT_DAU"]
    fn nghi_cat_tren_mau() {
        use crate::chung::cau_hinh::CauHinh;
        use crate::chung::phan_tich::doc_chu::MoHinhChu;
        use crate::chung::phan_tich::phan_tich_trang::phan_tich_trang;
        let thu_muc = PathBuf::from(std::env::var_os("DEMA4_MAU_NGHI_CAT").expect("đặt DEMA4_MAU_NGHI_CAT"));
        let dap = std::fs::read_to_string(std::env::var_os("DEMA4_MAU_NGHI_CAT_DAU").expect("đặt DEMA4_MAU_NGHI_CAT_DAU")).unwrap();
        let mut c = CauHinh { quet_tach: true, quet_xoay: false, ..CauHinh::default() };
        if let Ok(tu) = std::env::var("DEMA4_TU_NGHI_CAT") {
            c.tu_nghi_tach = tu;
        }
        let ch = c.cau_hinh_phan_tich();
        let mut mo_hinh = MoHinhChu::nap().expect("nạp mô hình đọc chữ");
        let (mut nghi, mut trung, mut sot, mut so_trang) = (0, 0, Vec::new(), 0);
        let bd = std::time::Instant::now();
        for dong in dap.lines().filter(|d| !d.trim().is_empty()) {
            let (ten, ds) = dong.split_once('\t').expect("dòng đáp án: tên<TAB>trang");
            let dau: Vec<usize> = ds.split(',').map(|x| x.trim().parse().unwrap()).filter(|&p| p > 1).collect();
            let doc = mupdf::Document::open(thu_muc.join(ten).to_str().unwrap()).unwrap();
            for k in 0..doc.page_count().unwrap() {
                let trang = doc.load_page(k).unwrap();
                let (kq, _) = phan_tich_trang(&trang, &ch, None, Some(&mut mo_hinh)).unwrap();
                let so = k as usize + 1;
                so_trang += 1;
                // DEMA4_IN_CHU=N: in chữ đọc được của N trang đầu để xem bằng mắt mô hình đọc tiếng Việt ra sao
                if std::env::var("DEMA4_IN_CHU").ok().and_then(|n| n.parse::<usize>().ok()).is_some_and(|n| so_trang <= n) {
                    eprintln!("--- {ten}:{so}\n{}", kq.chu_dau.as_deref().unwrap_or("(không đọc)"));
                }
                let co = so > 1 && gan_nhan(&kq, &ch).nghi_tach;
                nghi += co as usize;
                match (co, dau.contains(&so)) {
                    (true, true) => trung += 1,
                    (false, true) => sot.push(format!("{ten}:{so}")),
                    _ => {}
                }
            }
        }
        let tg = bd.elapsed();
        eprintln!("nghi_cat: {so_trang} trang, nghi {nghi}, trúng {trung}, thừa {}, sót {} {sot:?}, {:.0} ms/trang", nghi - trung, sot.len(), tg.as_secs_f64() * 1000.0 / so_trang.max(1) as f64);
    }

    fn pdf_de_quy(d: &std::path::Path, ra: &mut Vec<PathBuf>) {
        let Ok(ds) = std::fs::read_dir(d) else { return };
        let mut ds: Vec<PathBuf> = ds.flatten().map(|e| e.path()).collect();
        ds.sort();
        for p in ds {
            if p.is_dir() {
                pdf_de_quy(&p, ra);
            } else if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf")) {
                ra.push(p);
            }
        }
    }

    /// Chạy cả đường thật (hàng đợi phân tích với cấu hình mặc định → nhãn tự động → tách ra đĩa) trên nhiều thư mục
    /// PDF thật để tìm lỗi bất ngờ. `DEMA4_MAU_NHIEU` = các thư mục cách nhau `:`; `DEMA4_MAU_NHIEU_RA` = thư mục ra
    /// (xoá sau khi kiểm). Trang Nghi cắt coi như người dùng xác nhận hết là điểm cắt. Kiểm: không trang nào lỗi phân
    /// tích, không hồ sơ nào lỗi tách, file ra mở được và đủ trang, tổng trang ra = tổng trang − Index − Trắng.
    #[test]
    #[ignore = "cần DEMA4_MAU_NHIEU + DEMA4_MAU_NHIEU_RA, chạy lâu"]
    fn phan_tich_roi_tach_nhieu_thu_muc() {
        use crate::chuc_nang::tach_van_ban::core::tach::{tach_thu_muc, HoSoTach, MAU_TEN_MAC_DINH};
        use std::collections::BTreeMap;
        let ra_goc = PathBuf::from(std::env::var_os("DEMA4_MAU_NHIEU_RA").expect("đặt DEMA4_MAU_NHIEU_RA"));
        let ch = crate::chung::cau_hinh::CauHinh::default().cau_hinh_phan_tich();
        let so_luong = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4);
        let mut bat_thuong = 0;
        for (thu, nguon) in std::env::var("DEMA4_MAU_NHIEU").expect("đặt DEMA4_MAU_NHIEU").split(':').map(PathBuf::from).enumerate() {
            let mut pdf = Vec::new();
            pdf_de_quy(&nguon, &mut pdf);
            // File không mở / không đếm được trang: ghi nhận, coi như 0 trang (đường tách sẽ tự báo lỗi hồ sơ đó)
            let so_trang: Vec<usize> = pdf
                .iter()
                .map(|p| match mupdf::Document::open(p.to_str().unwrap()).and_then(|d| d.page_count()) {
                    Ok(n) => n as usize,
                    Err(e) => {
                        eprintln!("  KHÔNG MỞ ĐƯỢC {}: {e}", p.display());
                        0
                    }
                })
                .collect();
            let tong: usize = so_trang.iter().sum();
            eprintln!("== {}: {} file, {tong} trang", nguon.display(), pdf.len());
            let bd = std::time::Instant::now();
            let (gui, nhan_sk) = mpsc::channel();
            chay(HangDoi::moi(viec_ca_thu_muc(&so_trang)), Arc::new(pdf.clone()), ch.clone(), so_luong, gui);
            let mut nhan: Vec<BTreeMap<usize, Nhan>> = vec![BTreeMap::new(); pdf.len()];
            let (mut da, mut n_loi, mut n_index, mut n_trang, mut n_nghi_trang, mut n_xoay, mut n_cat) = (0usize, 0, 0, 0, 0, 0, 0);
            for sk in nhan_sk {
                match sk {
                    SuKienPhanTich::Xong => break,
                    SuKienPhanTich::Loi { viec, loi } => {
                        n_loi += 1;
                        da += 1;
                        eprintln!("  LỖI PHÂN TÍCH {}:{} — {loi}", pdf[viec.file].display(), viec.trang);
                    }
                    SuKienPhanTich::Trang { viec, kq, .. } => {
                        da += 1;
                        let g = gan_nhan(&kq, &ch);
                        n_index += (g.nhan == Nhan::Index) as usize;
                        n_trang += (g.nhan == Nhan::Trang) as usize;
                        n_nghi_trang += g.nghi_trang as usize;
                        n_xoay += g.nghi_xoay.is_some() as usize;
                        n_cat += g.nghi_tach as usize;
                        let n = if g.nghi_tach { Nhan::Split } else { g.nhan };
                        if n != Nhan::NoiDung {
                            nhan[viec.file].insert(viec.trang, n);
                        }
                    }
                }
            }
            let tg = bd.elapsed().as_secs_f64();
            eprintln!("  phân tích {da}/{tong} trang trong {tg:.0} s ({:.0} ms/trang): lỗi {n_loi}, index {n_index}, trắng {n_trang}, nghi trắng {n_nghi_trang}, nghi xoay {n_xoay}, nghi cắt {n_cat}", tg * 1000.0 / tong.max(1) as f64);
            bat_thuong += n_loi + (da != tong) as usize;

            let bo: Vec<usize> = nhan.iter().map(|m| m.values().filter(|&&n| n == Nhan::Index || n == Nhan::Trang).count()).collect();
            let ho_so: Vec<HoSoTach> = pdf.iter().zip(nhan).map(|(p, nhan)| HoSoTach { pdf: p.clone(), nhan, xoay: BTreeMap::new(), thu_tu: Vec::new(), id: None }).collect();
            let ra = ra_goc.join(format!("ra-{thu}"));
            let _ = std::fs::remove_dir_all(&ra);
            let bd = std::time::Instant::now();
            // `DEMA4_PDF_2_LOP=1`: tách kèm PDF 2 lớp (bộ nhớ đọc chữ tạm của test), tách 2 lần để đo phần dùng lại bộ nhớ
            let hai_lop = std::env::var_os("DEMA4_PDF_2_LOP").is_some();
            let tuy = crate::chuc_nang::tach_van_ban::core::tach::TuyChonTach {
                pdf_2_lop: hai_lop.then(|| crate::chung::phan_tich::goi_mo_hinh_chu::GOI_PDF_2_LOP.to_string()),
                ..Default::default()
            };
            if hai_lop {
                crate::chung::pdf::nho_lop_chu::dung_thu_muc_thu();
                // Test có thư mục dữ liệu tạm riêng: chép gói đọc chữ đã cài trên máy vào đó
                let ma = crate::chung::phan_tich::goi_mo_hinh_chu::GOI_PDF_2_LOP;
                let that = PathBuf::from(std::env::var_os("HOME").unwrap()).join("Library/Application Support/sohoa-sm/mo_hinh/chu").join(ma);
                let dich = crate::chung::phan_tich::goi_mo_hinh_chu::thu_muc_goc().join(ma);
                std::fs::create_dir_all(&dich).unwrap();
                for f in std::fs::read_dir(&that).expect("chưa cài gói đọc chữ trên máy") {
                    let f = f.unwrap().path();
                    std::fs::copy(&f, dich.join(f.file_name().unwrap())).unwrap();
                }
                let ra1 = ra_goc.join(format!("ra-{thu}-lan1"));
                let _ = std::fs::remove_dir_all(&ra1);
                let bd1 = std::time::Instant::now();
                let kq1 = crate::chuc_nang::tach_van_ban::core::tach::tach_thu_muc_voi(&nguon, &ra1, &ho_so, MAU_TEN_MAC_DINH, &AtomicBool::new(false), &|_| {}, &tuy);
                eprintln!("  tách 2 lớp lần 1 (đọc chữ): {:.0} s, {}", bd1.elapsed().as_secs_f64(), kq1.as_ref().map_or_else(|e| format!("LỖI {e}"), |k| format!("{} văn bản, hồ sơ lỗi {}, cảnh báo {}", k.dong.len(), k.loi.len(), k.canh_bao.len())));
                let _ = std::fs::remove_dir_all(&ra1);
            }
            // Đo riêng lần tách này (lần 2 khi PDF 2 lớp: dùng lại bộ nhớ đọc chữ)
            let bd = std::time::Instant::now();
            let kq = match crate::chuc_nang::tach_van_ban::core::tach::tach_thu_muc_voi(&nguon, &ra, &ho_so, MAU_TEN_MAC_DINH, &AtomicBool::new(false), &|_| {}, &tuy) {
                Ok(kq) => kq,
                Err(e) => {
                    eprintln!("  TÁCH DỪNG CẢ LÔ: {e}");
                    bat_thuong += 1;
                    continue;
                }
            };
            for (p, e) in &kq.loi {
                eprintln!("  LỖI TÁCH {} — {e}", p.display());
            }
            for c in kq.canh_bao.iter().take(20) {
                eprintln!("  cảnh báo: {c}");
            }
            let mut ra_theo_file: HashMap<&PathBuf, usize> = HashMap::new();
            let mut ten_ra = std::collections::HashSet::new();
            let mut hong = 0;
            let (mut trang_ra, mut trang_co_chu, mut trang_app) = (0usize, 0usize, 0usize);
            for d in &kq.dong {
                *ra_theo_file.entry(&d.file_vao).or_default() += d.so_trang;
                if !ten_ra.insert(&d.file_ra) {
                    hong += 1;
                    eprintln!("  TRÙNG TÊN FILE RA {}", d.file_ra.display());
                }
                if hai_lop {
                    if let Ok(x) = mupdf::pdf::PdfDocument::open(d.file_ra.to_str().unwrap()) {
                        let n = x.page_count().unwrap_or(0).max(0) as usize;
                        trang_ra += n;
                        trang_co_chu += (0..n).filter(|&i| crate::chung::pdf::lop_chu::co_chu(&x, i)).count();
                        trang_app += (0..n).filter(|&i| crate::chung::pdf::lop_chu_ocr::la_lop_chu_cua_app(&x, i)).count();
                    }
                }
                match mupdf::Document::open(d.file_ra.to_str().unwrap()).and_then(|x| x.page_count()) {
                    Ok(n) if n as usize == d.so_trang && d.so_trang > 0 => {}
                    khac => {
                        hong += 1;
                        eprintln!("  FILE RA SAI {} — log ghi {} trang, mở ra {khac:?}", d.file_ra.display(), d.so_trang);
                    }
                }
            }
            let co_loi: std::collections::HashSet<&PathBuf> = kq.loi.iter().map(|(p, _)| p).collect();
            let mut lech = 0;
            for (i, p) in pdf.iter().enumerate() {
                let co = ra_theo_file.get(p).copied().unwrap_or(0);
                if !co_loi.contains(p) && co != so_trang[i] - bo[i] {
                    lech += 1;
                    eprintln!("  LỆCH SỐ TRANG {} — {} trang, bỏ {} (index + trắng), ra {co}", p.display(), so_trang[i], bo[i]);
                }
            }
            eprintln!("  tách {:.0} s: {} văn bản, chép nguyên {}, hồ sơ lỗi {}, cảnh báo {}, file ra sai {hong}, hồ sơ lệch số trang {lech}", bd.elapsed().as_secs_f64(), kq.dong.len(), kq.sao_nguyen, kq.loi.len(), kq.canh_bao.len());
            if hai_lop {
                eprintln!("  PDF 2 lớp: {trang_ra} trang ra, có lớp chữ {trang_co_chu}, lớp chữ do app ghi {trang_app}");
            }
            bat_thuong += kq.loi.len() + hong + lech;
            let _ = std::fs::remove_dir_all(&ra);
        }
        eprintln!("TỔNG BẤT THƯỜNG: {bat_thuong}");
    }
}
