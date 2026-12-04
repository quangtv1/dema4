//! Kiểm thử tải trên thư mục PDF lớn (chạy tay, `#[ignore]`): gọi thẳng phần xử lý của từng chức năng — không qua
//! license / máy chủ, dữ liệu làm dở ghi trong thư mục tạm của test.
//!
//! `DEMA4_TAI=<thư mục pdf> DEMA4_TAI_RA=<thư mục kết quả> cargo test --release kiem_thu_tai -- --ignored --test-threads 1`
//! (lọc 1 chức năng: `kiem_thu_tai::dem`, `::tach`, `::xoa_ghim`, `::xoa_ghim_crop_xoay`, `::xoa_ghim_chi_cat`,
//! `::xoa_ghim_chi_xoay`, `::xoa_ghim_quet`, `::boc_tach`, `::muc_luc`). Dữ liệu làm dở (kho Tách, kho Xóa ghim) nằm trong
//! thư mục tạm riêng của tiến trình test → mỗi lần chạy bắt đầu từ gốc dữ liệu trống. `DEMA4_TAI_GIOI_HAN=n`
//! = chỉ lấy n file đầu (theo thứ tự đường dẫn; `::tach` phân tích cả thư mục `DEMA4_TAI` nên cần thư mục con nhỏ).
//! Mỗi chức năng ghi `<ra>/<chức năng>.tsv` (dòng theo file, sắp xếp ổn định để so giữa hai bản) và
//! `<ra>/<chức năng>_tong.txt` (thời gian, số lỗi).

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Instant;

use rayon::prelude::*;

use crate::chuc_nang::boc_tach::core::anh as anh_bt;
use crate::chuc_nang::muc_luc::core::{doc_bang, khop, kiem_tra, mau, sinh, ten_file};
use crate::chung::phan_tich::phan_tich_trang as phan_tich;
use crate::chuc_nang::tach_van_ban::core::{phien, tach};
use crate::chuc_nang::xoa_ghim::core::thao_tac::{KhungCat, LoaiThaoTac, ThaoTac};
use crate::chuc_nang::xoa_ghim::core::{kho as kho_xg, quet, vung, xu_ly, xuat};
use crate::chung::cau_hinh;
use crate::chung::pdf::dem;

fn dau_vao() -> Option<(PathBuf, PathBuf)> {
    let vao = PathBuf::from(std::env::var("DEMA4_TAI").ok()?);
    let ra = PathBuf::from(std::env::var("DEMA4_TAI_RA").ok()?);
    std::fs::create_dir_all(&ra).unwrap();
    Some((vao, ra))
}

/// Mọi file .pdf dưới `goc`, sắp theo đường dẫn, cắt theo `DEMA4_TAI_GIOI_HAN`.
fn ds_pdf(goc: &Path) -> Vec<PathBuf> {
    let mut v = Vec::new();
    let mut cho = vec![goc.to_path_buf()];
    while let Some(d) = cho.pop() {
        for m in std::fs::read_dir(&d).unwrap().flatten() {
            let p = m.path();
            if p.is_dir() {
                cho.push(p);
            } else if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf")) {
                v.push(p);
            }
        }
    }
    v.sort();
    if let Some(n) = std::env::var("DEMA4_TAI_GIOI_HAN").ok().and_then(|s| s.parse().ok()) {
        v.truncate(n);
    }
    v
}

fn bam(b: &[u8]) -> u64 {
    let mut h = DefaultHasher::new();
    b.hash(&mut h);
    h.finish()
}

fn tuong_doi(goc: &Path, p: &Path) -> String {
    p.strip_prefix(goc).unwrap_or(p).to_string_lossy().into_owned()
}

fn ghi(ra: &Path, ten: &str, mut dong: Vec<String>, tong: String) {
    dong.sort();
    let mut f = std::io::BufWriter::new(std::fs::File::create(ra.join(format!("{ten}.tsv"))).unwrap());
    for d in &dong {
        writeln!(f, "{d}").unwrap();
    }
    std::fs::write(ra.join(format!("{ten}_tong.txt")), &tong).unwrap();
    eprintln!("{ten}: {tong}");
}

/// Chạy `f` cho từng file song song, bắt panic thành dòng lỗi.
fn moi_file(ds: &[PathBuf], f: impl Fn(&Path) -> Result<String, String> + Sync) -> (Vec<String>, usize, usize) {
    let (loi, panic, xong) = (AtomicUsize::new(0), AtomicUsize::new(0), AtomicUsize::new(0));
    let dong = ds
        .par_iter()
        .map(|p| {
            let kq = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(p)));
            let n = xong.fetch_add(1, Ordering::Relaxed) + 1;
            if n % 5000 == 0 {
                eprintln!("  {n}/{}", ds.len());
            }
            match kq {
                Ok(Ok(s)) => s,
                Ok(Err(e)) => {
                    loi.fetch_add(1, Ordering::Relaxed);
                    format!("LOI\t{}", e.replace(['\t', '\n'], " "))
                }
                Err(_) => {
                    panic.fetch_add(1, Ordering::Relaxed);
                    "PANIC".into()
                }
            }
        })
        .collect::<Vec<_>>();
    (dong, loi.into_inner(), panic.into_inner())
}

#[test]
#[ignore]
fn dem() {
    let Some((vao, ra)) = dau_vao() else { return };
    let bd = Instant::now();
    let (gui, nhan) = std::sync::mpsc::channel();
    dem::dem_thu_muc(vao.to_str().unwrap(), cau_hinh::CauHinh::default().quy_tac(), true, true, &AtomicBool::new(false), &gui);
    drop(gui);
    let mut kq = None;
    let mut loi_mo = 0;
    for s in nhan {
        match s {
            dem::SuKien::Dong(s) if s.starts_with("Lỗi mở tệp") => loi_mo += 1,
            dem::SuKien::Xong(k) => kq = Some(k),
            _ => {}
        }
    }
    let kq = kq.expect("không có kết quả đếm");
    let tg = bd.elapsed();
    // Chi tiết giữ nguyên thứ tự gốc (đã sắp theo đường dẫn) — ghi riêng để so từng byte
    std::fs::write(ra.join("dem_chi_tiet.txt"), kq.dong_chi_tiet.join("\n")).unwrap();
    std::fs::write(ra.join("dem_tong_hop.txt"), kq.dong_tong_hop.join("\n") + "\n" + &kq.tong_hop).unwrap();
    let tong = format!(
        "thoi_gian={:.1}s so_dong_tong_hop={} tong_trang={} quy_a4={:?} file_loi={} loi_mo={} trang_canh_bao={}",
        tg.as_secs_f64(), kq.dong_tong_hop.len(), kq.tong_so_trang, kq.quy_a4, kq.so_file_loi, loi_mo, kq.so_trang_canh_bao
    );
    ghi(&ra, "dem", Vec::new(), tong);
}

#[test]
#[ignore]
fn tach() {
    let Some((vao, ra)) = dau_vao() else { return };
    let ch = phan_tich::CauHinhPhanTich::default();
    let bd = Instant::now();
    let ph = phien::phan_tich_thu_muc(&vao, &ch, &|xong, tong| {
        if xong % 20000 == 0 || xong == tong {
            eprintln!("  phân tích {xong}/{tong} trang");
        }
    });
    let tg_pt = bd.elapsed();
    let bang = ph.bang_nhan_tu_dong(&ch);
    let mut dong: Vec<String> = ph
        .ho_so
        .iter()
        .map(|h| {
            let nhan: Vec<String> = bang.get(&h.tuong_doi).map(|n| n.iter().map(|(k, v)| format!("{k}:{v:?}")).collect()).unwrap_or_default();
            let huong: Vec<String> = h.trang.iter().map(|t| format!("{:?}", t)).map(|s| format!("{:x}", bam(s.as_bytes()))).collect();
            format!("PT\t{}\t{}\t{}\t{}\t{}", h.tuong_doi, h.trang.len(), h.loi.clone().unwrap_or_default().replace(['\t', '\n'], " "), nhan.join(","), huong.join(","))
        })
        .collect();
    let ho_so: Vec<tach::HoSoTach> = ph
        .ho_so
        .iter()
        .filter(|h| h.loi.is_none())
        .map(|h| tach::HoSoTach { pdf: h.pdf.clone(), nhan: bang.get(&h.tuong_doi).cloned().unwrap_or_default(), xoay: Default::default(), thu_tu: Vec::new(), id: None })
        .collect();
    let ra_tach = ra.join("tach_ra");
    let _ = std::fs::remove_dir_all(&ra_tach);
    let bd2 = Instant::now();
    let kq = tach::tach_thu_muc(&vao, &ra_tach, &ho_so, tach::MAU_TEN_MAC_DINH, &AtomicBool::new(false), &|_| {}).expect("tách lỗi");
    let tg_tach = bd2.elapsed();
    for d in &kq.dong {
        let b = std::fs::read(&d.file_ra).map(|b| bam(&b)).unwrap_or(0);
        dong.push(format!("RA\t{}\t{}-{}\t{}\t{}\t{:?}\t{:x}", tuong_doi(&vao, &d.file_vao), d.tu, d.den, tuong_doi(&ra_tach, &d.file_ra), d.so_trang, d.trang_bo, b));
    }
    for (p, e) in &kq.loi {
        dong.push(format!("LOI\t{}\t{}", tuong_doi(&vao, p), e.replace(['\t', '\n'], " ")));
    }
    let tong = format!(
        "phan_tich={:.1}s tach={:.1}s ho_so={} loi_mo={} van_ban={} sao_nguyen={} loi_tach={} canh_bao={}",
        tg_pt.as_secs_f64(), tg_tach.as_secs_f64(), ph.ho_so.len(), ph.ho_so.iter().filter(|h| h.loi.is_some()).count(),
        kq.dong.len(), kq.sao_nguyen, kq.loi.len(), kq.canh_bao.len()
    );
    // Không giữ PDF ra (tốn đĩa): đã băm từng file
    let _ = std::fs::remove_dir_all(&ra_tach);
    ghi(&ra, "tach", dong, tong);
}

#[test]
#[ignore]
fn xoa_ghim() {
    let Some((vao, ra)) = dau_vao() else { return };
    let ds = ds_pdf(&vao);
    let vung = [vung::co_san(vung::ViTri::GocTrenTrai), vung::co_san(vung::ViTri::CanhTrai)];
    let tc = xu_ly::TuyChon::default();
    let xuat_ch = kho_xg::CauHinhXuat::default();
    let dung = AtomicBool::new(false);
    let bd = Instant::now();
    let trang = AtomicUsize::new(0);
    let (mut dong, loi, panic) = moi_file(&ds, |p| {
        let (b, kq) = xuat::xoa_ghim_pdf(p, &vung, &tc, &xuat_ch, &dung)?;
        trang.fetch_add(kq.so_trang as usize, Ordering::Relaxed);
        Ok(format!("{}\t{}\t{}\t{}\t{:x}", kq.so_trang, kq.trang_xu_ly.len(), kq.dpi, b.len(), bam(&b)))
    });
    let tg = bd.elapsed();
    for (d, p) in dong.iter_mut().zip(&ds) {
        *d = format!("{}\t{d}", tuong_doi(&vao, p));
    }
    let n = trang.into_inner();
    let tong = format!("thoi_gian={:.1}s file={} trang={} trang/s={:.1} loi={loi} panic={panic}", tg.as_secs_f64(), ds.len(), n, n as f64 / tg.as_secs_f64());
    ghi(&ra, "xoa_ghim", dong, tong);
}

/// Bóc tách: chỉ phần chạy trên máy (vẽ trang → JPEG gửi mô hình); không gọi dịch vụ AI.
#[test]
#[ignore]
fn boc_tach() {
    let Some((vao, ra)) = dau_vao() else { return };
    let ds = ds_pdf(&vao);
    let ch = anh_bt::CauHinhAnh::default();
    let bd = Instant::now();
    let trang = AtomicUsize::new(0);
    let (mut dong, loi, panic) = moi_file(&ds, |p| {
        let doc = mupdf::Document::open(p.to_str().ok_or("đường dẫn")?).map_err(|e| e.to_string())?;
        let n = doc.page_count().map_err(|e| e.to_string())? as usize;
        // Bóc tách đọc trang đầu (bìa / trang 1) của văn bản: vẽ tối đa 2 trang đầu
        let mut h = Vec::new();
        for i in 1..=n.min(2) {
            let j = anh_bt::jpeg_trang(&doc, i, &ch)?;
            h.push(format!("{}:{:x}", j.len(), bam(&j)));
        }
        trang.fetch_add(n.min(2), Ordering::Relaxed);
        Ok(format!("{n}\t{}", h.join(",")))
    });
    let tg = bd.elapsed();
    for (d, p) in dong.iter_mut().zip(&ds) {
        *d = format!("{}\t{d}", tuong_doi(&vao, p));
    }
    let n = trang.into_inner();
    let tong = format!("thoi_gian={:.1}s file={} trang_ve={} trang/s={:.1} loi={loi} panic={panic}", tg.as_secs_f64(), ds.len(), n, n as f64 / tg.as_secs_f64());
    ghi(&ra, "boc_tach", dong, tong);
}

/// Mục lục: nhân bảng mẫu `tests_data/muc_luc` lên `DEMA4_TAI_MUC_LUC` hồ sơ (mặc định 100 000 dòng văn bản), sinh DOCX.
#[test]
#[ignore]
fn muc_luc() {
    let Some((_, ra)) = dau_vao() else { return };
    let muc_tieu: usize = std::env::var("DEMA4_TAI_MUC_LUC").ok().and_then(|s| s.parse().ok()).unwrap_or(100_000);
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests_data/muc_luc/bien_muc_tong_hop.xlsx");
    let ma_tran = doc_bang::doc_ma_tran(&p, Some("Bien muc"), 4).unwrap();
    let mau_bang = doc_bang::tu_ma_tran(ma_tran.clone(), 4).unwrap();
    let cot_hs = mau_bang.tieu_de.iter().position(|t| t.contains("Số HS") || t.contains("Hồ sơ số") || t.to_lowercase().contains("hồ sơ")).unwrap_or(0);
    let (dau, than) = ma_tran.split_at(4);
    let mut mt = dau.to_vec();
    let mut lan = 0;
    while mt.len() - 4 < muc_tieu {
        for d in than {
            let mut d = d.clone();
            if let Some(o) = d.get_mut(cot_hs) {
                *o = format!("{o}-{lan}");
            }
            mt.push(d);
            if mt.len() - 4 >= muc_tieu {
                break;
            }
        }
        lan += 1;
    }
    let bang = doc_bang::tu_ma_tran(mt, 4).unwrap();
    let m = mau::bien_dich(mau::MAU_CO_SAN[0].1).unwrap();
    let rb = khop::tu_khop(&m, &bang.tieu_de);
    let ho_so = kiem_tra::kiem_tra(&m, &bang, &rb).ho_so;
    let ra_ml = ra.join("muc_luc_ra");
    let _ = std::fs::remove_dir_all(&ra_ml);
    std::fs::create_dir_all(&ra_ml).unwrap();
    let so_hs = ho_so.len();
    let yc = sinh::YeuCau {
        mau: std::sync::Arc::new(m),
        bang: std::sync::Arc::new(bang),
        ho_so: std::sync::Arc::new(ho_so),
        rb,
        thu_muc_ra: ra_ml.clone(),
        mau_ten: ten_file::MAU_MAC_DINH.into(),
        ghi_de: true,
        kem_pdf: false,
    };
    let (tx, _rx) = std::sync::mpsc::channel();
    let bd = Instant::now();
    let tk = sinh::chay(&yc, &AtomicBool::new(false), &tx);
    let tg = bd.elapsed();
    let mut dong = Vec::new();
    for m in std::fs::read_dir(&ra_ml).unwrap().flatten() {
        let b = std::fs::read(m.path()).unwrap();
        // DOCX là zip có thời điểm tạo → băm nội dung tài liệu (document.xml) thay vì cả file
        let ten = m.file_name().to_string_lossy().into_owned();
        let tt = crate::chuc_nang::muc_luc::core::ghep::tom_tat(&b);
        dong.push(format!("{ten}\t{}\t{:x}", b.len(), bam(tt.join("\n").as_bytes())));
    }
    let _ = std::fs::remove_dir_all(&ra_ml);
    let tong = format!("thoi_gian={:.1}s dong_van_ban={muc_tieu} ho_so={so_hs} docx={} bo_qua={} loi={}", tg.as_secs_f64(), tk.docx, tk.bo_qua, tk.loi.len());
    ghi(&ra, "muc_luc", dong, tong);
}

// ---------------------------------------------------------------- Xóa ghim: xoay / nghiêng / cắt / Scan hướng

/// Khổ (rộng, cao) đã tính /Rotate + CropBox và /Rotate của 1 trang.
type KhoVaXoay = ((f32, f32), i32);

/// Khổ và /Rotate của từng trang trong PDF `b`.
fn kho_va_xoay(b: &[u8]) -> Result<Vec<KhoVaXoay>, String> {
    let doc = mupdf::pdf::PdfDocument::from_bytes(b).map_err(|e| e.to_string())?;
    let n = doc.page_count().map_err(|e| e.to_string())?;
    (0..n)
        .map(|i| {
            let k = doc.load_page(i).and_then(|t| t.bounds()).map_err(|e| e.to_string())?;
            let xoay = doc.find_page(i).and_then(|t| t.get_dict_inheritable("Rotate")).map_err(|e| e.to_string())?.map_or(Ok(0), |v| v.as_int().map_err(|e| e.to_string()))?;
            Ok(((k.x1 - k.x0, k.y1 - k.y0), xoay.rem_euclid(360)))
        })
        .collect()
}

/// Ghi `b` ra file tạm duy nhất dưới `thu_muc` (để so băm ảnh nhúng, chỉ cần đường dẫn).
fn ghi_tam(thu_muc: &Path, b: &[u8]) -> Result<PathBuf, String> {
    static DEM: AtomicUsize = AtomicUsize::new(0);
    let p = thu_muc.join(format!("{}.pdf", DEM.fetch_add(1, Ordering::Relaxed)));
    std::fs::write(&p, b).map_err(|e| e.to_string())?;
    Ok(p)
}

fn gan_nhau(thuc: f32, mong: f32) -> bool {
    (thuc - mong).abs() <= (mong * 0.01).max(2.0)
}

fn xoay_chung(ap_trang: vung::ApTrang, gia_tri: i16) -> ThaoTac {
    ThaoTac { loai: LoaiThaoTac::Xoay, ap_trang, gia_tri }
}

/// Chạy `xoa_ghim_pdf_voi` trên cả kho với `vc`, ghi TSV: mỗi dòng `<file> <số trang> <trang vẽ> <xoay> <nghiêng> <cắt> <byte> <băm>`.
/// `kiem` kiểm file ra so với file nguồn (khổ, /Rotate, ảnh nhúng…) với 1 thư mục tạm để ghi file ra, lỗi → dòng LOI.
fn chay_xoa_ghim(ten: &str, vc: &xuat::VungChay, kiem: impl Fn(&Path, &[u8], &xuat::KetQuaFile, &Path) -> Result<(), String> + Sync) {
    let Some((vao, ra)) = dau_vao() else { return };
    let ds = ds_pdf(&vao);
    let tc = xu_ly::TuyChon::default();
    let xuat_ch = kho_xg::CauHinhXuat::default();
    let dung = AtomicBool::new(false);
    let tam = ra.join(format!("{ten}_tam"));
    let _ = std::fs::remove_dir_all(&tam);
    std::fs::create_dir_all(&tam).unwrap();
    let (trang, ve, tg_xuat_ns) = (AtomicUsize::new(0), AtomicUsize::new(0), std::sync::atomic::AtomicU64::new(0));
    let bd = Instant::now();
    let (mut dong, loi, panic) = moi_file(&ds, |p| {
        let t0 = Instant::now();
        let (b, kq) = xuat::xoa_ghim_pdf_voi(p, vc, &tc, &xuat_ch, xuat::TuyChonChay::default(), &dung)?;
        tg_xuat_ns.fetch_add(t0.elapsed().as_nanos() as u64, Ordering::Relaxed);
        trang.fetch_add(kq.so_trang as usize, Ordering::Relaxed);
        ve.fetch_add(kq.trang_xu_ly.len(), Ordering::Relaxed);
        kiem(p, &b, &kq, &tam)?;
        Ok(format!("{}\t{}\t{}\t{}\t{}\t{}\t{:x}", kq.so_trang, kq.trang_xu_ly.len(), kq.so_xoay, kq.so_nghieng, kq.so_cat, b.len(), bam(&b)))
    });
    let tg = bd.elapsed();
    let _ = std::fs::remove_dir_all(&tam);
    for (d, p) in dong.iter_mut().zip(&ds) {
        *d = format!("{}\t{d}", tuong_doi(&vao, p));
    }
    let (n, ve) = (trang.into_inner(), ve.into_inner());
    let tong = format!(
        "thoi_gian={:.1}s file={} trang={n} trang_ve={ve} trang/s={:.1} cpu_xuat={:.0}s loi={loi} panic={panic}",
        tg.as_secs_f64(), ds.len(), n as f64 / tg.as_secs_f64(), tg_xuat_ns.into_inner() as f64 / 1e9
    );
    ghi(&ra, ten, dong, tong);
}

/// Xoá ghim kèm thao tác thật: xoay chung 90° (Trang chọn 2 xoay 180°), nghiêng tay 1,5° riêng trang 1, 2 mép cắt 3 %
/// chung, khung giữ riêng trang 1 (thắng mép), xoá góc trên trái + cạnh trái như `xoa_ghim`. Kiểm khổ từng trang ra.
#[test]
#[ignore]
fn xoa_ghim_crop_xoay() {
    let sau = vung::SAU_CAT_MAC_DINH as f32;
    let chung = [vung::co_san(vung::ViTri::GocTrenTrai), vung::co_san(vung::ViTri::CanhTrai), vung::co_san_cat(vung::ViTri::CanhTren), vung::co_san_cat(vung::ViTri::CanhDuoi)];
    let giu = KhungCat { x: 0.1, y: 0.1, rong: 0.8, cao: 0.8 };
    let rieng = [vung::Vung { vi_tri: vung::ViTri::Tay, loai: vung::LoaiVung::Giu, ap_trang: vung::ApTrang::MotTrang(0), x: giu.x, y: giu.y, rong: giu.rong, cao: giu.cao, rong_px: 0, cao_px: 0, muc: 0 }];
    let tt_chung = [xoay_chung(vung::ApTrang::TatCa, 90)];
    let tt_rieng = [ThaoTac { loai: LoaiThaoTac::Nghieng, ap_trang: vung::ApTrang::MotTrang(0), gia_tri: 15 }, xoay_chung(vung::ApTrang::MotTrang(1), 180)];
    let vc = xuat::VungChay { chung: &chung, rieng: &rieng, tt_chung: &tt_chung, tt_rieng: &tt_rieng, ..Default::default() };
    chay_xoa_ghim("xoa_ghim_crop_xoay", &vc, |p, b, kq, _| {
        let nguon = kho_va_xoay(&std::fs::read(p).map_err(|e| e.to_string())?).map_err(|e| format!("đọc khổ nguồn: {e}"))?;
        let ra = kho_va_xoay(b).map_err(|e| format!("đọc khổ file ra: {e}"))?;
        if ra.len() != nguon.len() || kq.so_trang_ra as usize != nguon.len() {
            return Err(format!("số trang ra {} ≠ nguồn {}", ra.len(), nguon.len()));
        }
        if kq.trang_xu_ly.len() != nguon.len() || kq.so_xoay as usize != nguon.len() || kq.so_cat as usize != nguon.len() || kq.so_nghieng as usize != nguon.len().min(1) {
            return Err(format!("đếm lệch: vẽ {} xoay {} cắt {} nghiêng {}", kq.trang_xu_ly.len(), kq.so_xoay, kq.so_cat, kq.so_nghieng));
        }
        for (i, (((w, h), _), ((rw, rh), xoay))) in nguon.iter().zip(&ra).enumerate() {
            let (dw, dh) = if i == 1 { (*w, *h) } else { (*h, *w) };
            let (mong_r, mong_c) = if i == 0 { (dw * giu.rong as f32, dh * giu.cao as f32) } else { (dw, dh * (1.0 - 2.0 * sau)) };
            if !gan_nhau(*rw, mong_r) || !gan_nhau(*rh, mong_c) {
                return Err(format!("trang {i}: khổ {rw}×{rh}, mong {mong_r}×{mong_c}"));
            }
            if *xoay != 0 {
                return Err(format!("trang {i}: trang vẽ lại phải có /Rotate 0, có {xoay}"));
            }
        }
        Ok(())
    });
}

/// Chỉ cắt 2 mép 3 % → CropBox mới, không vẽ lại: ảnh nhúng từng trang trùng băm nguồn, khổ = 97 % theo mép cắt.
#[test]
#[ignore]
fn xoa_ghim_chi_cat() {
    let sau = vung::SAU_CAT_MAC_DINH as f32;
    let chung = [vung::co_san_cat(vung::ViTri::CanhTren), vung::co_san_cat(vung::ViTri::CanhTrai)];
    let vc = xuat::VungChay { chung: &chung, ..Default::default() };
    chay_xoa_ghim("xoa_ghim_chi_cat", &vc, |p, b, kq, tam| {
        if !kq.trang_xu_ly.is_empty() || kq.dpi != 0 || kq.so_cat != kq.so_trang {
            return Err(format!("phải không vẽ lại: vẽ {} dpi {} cắt {}/{}", kq.trang_xu_ly.len(), kq.dpi, kq.so_cat, kq.so_trang));
        }
        let (nguon, ket_qua) = (kho_va_xoay(&std::fs::read(p).map_err(|e| e.to_string())?).map_err(|e| format!("đọc khổ nguồn: {e}"))?, kho_va_xoay(b).map_err(|e| format!("đọc khổ file ra: {e}"))?);
        for (i, (((w, h), r0), ((rw, rh), r1))) in nguon.iter().zip(&ket_qua).enumerate() {
            if !gan_nhau(*rw, w * (1.0 - sau)) || !gan_nhau(*rh, h * (1.0 - sau)) || r0 != r1 {
                return Err(format!("trang {i}: khổ {rw}×{rh} xoay {r1}, nguồn {w}×{h} xoay {r0}"));
            }
        }
        let tam_ra = ghi_tam(tam, b)?;
        let hop = std::panic::catch_unwind(|| (1..=nguon.len()).all(|t| crate::chung::pdf::cat::hash_anh_trang(&tam_ra, t) == crate::chung::pdf::cat::hash_anh_trang(p, t)));
        let _ = std::fs::remove_file(&tam_ra);
        match hop {
            Ok(true) => Ok(()),
            Ok(false) => Err("ảnh nhúng khác nguồn".into()),
            Err(_) => Err("không đọc được ảnh nhúng".into()),
        }
    });
}

/// Chỉ xoay: chung 90°, Trang chọn 1 xoay 180° (thắng) → /Rotate = nguồn + góc, ảnh nhúng trùng băm nguồn, không vẽ lại.
#[test]
#[ignore]
fn xoa_ghim_chi_xoay() {
    let tt_chung = [xoay_chung(vung::ApTrang::TatCa, 90)];
    let tt_rieng = [xoay_chung(vung::ApTrang::MotTrang(0), 180)];
    let vc = xuat::VungChay { tt_chung: &tt_chung, tt_rieng: &tt_rieng, ..Default::default() };
    chay_xoa_ghim("xoa_ghim_chi_xoay", &vc, |p, b, kq, tam| {
        if !kq.trang_xu_ly.is_empty() || kq.dpi != 0 || kq.so_xoay != kq.so_trang {
            return Err(format!("phải không vẽ lại: vẽ {} dpi {} xoay {}/{}", kq.trang_xu_ly.len(), kq.dpi, kq.so_xoay, kq.so_trang));
        }
        let (nguon, ket_qua) = (kho_va_xoay(&std::fs::read(p).map_err(|e| e.to_string())?).map_err(|e| format!("đọc khổ nguồn: {e}"))?, kho_va_xoay(b).map_err(|e| format!("đọc khổ file ra: {e}"))?);
        for (i, (((w, h), r0), ((rw, rh), r1))) in nguon.iter().zip(&ket_qua).enumerate() {
            let them = if i == 0 { 180 } else { 90 };
            let (mong_r, mong_c) = if them == 180 { (*w, *h) } else { (*h, *w) };
            if *r1 != (r0 + them) % 360 || !gan_nhau(*rw, mong_r) || !gan_nhau(*rh, mong_c) {
                return Err(format!("trang {i}: /Rotate {r0}→{r1} (mong +{them}), khổ {rw}×{rh} (mong {mong_r}×{mong_c})"));
            }
        }
        let tam_ra = ghi_tam(tam, b)?;
        let hop = std::panic::catch_unwind(|| (1..=nguon.len()).all(|t| crate::chung::pdf::cat::hash_anh_trang(&tam_ra, t) == crate::chung::pdf::cat::hash_anh_trang(p, t)));
        let _ = std::fs::remove_file(&tam_ra);
        match hop {
            Ok(true) => Ok(()),
            Ok(false) => Err("ảnh nhúng khác nguồn".into()),
            Err(_) => Err("không đọc được ảnh nhúng".into()),
        }
    });
}

/// Scan hướng của Xóa ghim trên gốc dữ liệu trống (kho Tách + kho Xóa ghim chưa có gì: test dùng thư mục tạm riêng
/// của tiến trình): mỗi lượt chạy động cơ phân tích (không quét mã) cho mọi trang, lượt 2 cũng vậy (không dùng lại
/// kết quả); kho Tách không bị ghi.
#[test]
#[ignore]
fn xoa_ghim_quet() {
    let Some((vao, ra)) = dau_vao() else { return };
    let ds = ds_pdf(&vao);
    let ch = phan_tich::CauHinhPhanTich::default();
    let kho_tach = crate::chung::kho::chung();
    let kho_xg = kho_xg::chung();
    let ids = crate::chung::kho::ids_cua(&ds);
    let file: Vec<quet::FileQuet> = ds.iter().zip(&ids).filter_map(|(p, id)| Some(quet::FileQuet { pdf: p.clone(), id: (*id)? })).collect();
    let ids_ok: Vec<_> = file.iter().map(|f| f.id).collect();
    let doc_quet = || -> Vec<Vec<crate::chung::pdf::cache_trang::TrangCache>> {
        let mut k = kho_xg.lock().unwrap();
        ids_ok.iter().map(|&id| kho_xg::doc_quet(&mut k, id).unwrap_or_default()).collect()
    };
    let co_san = doc_quet().iter().filter(|k| !k.is_empty()).count();
    assert_eq!(co_san, 0, "gốc dữ liệu phải trống trước lượt 1");
    let dl_tach = kho_tach.lock().unwrap().dung_luong();
    let tong_trang = |t: &quet::TienDo| format!("tong_trang={} dung_lai={} can_quet={} da_quet={} loi={}", t.tong_trang, t.dung_lai, t.can_quet, t.da_quet, t.so_loi);

    let bd = Instant::now();
    let t1 = quet::PhienQuet::bat_dau(kho_xg, file.clone(), &ch, Box::new(|_| {})).cho();
    let tg1 = bd.elapsed();
    assert_eq!(t1.giai_doan, quet::GiaiDoan::Xong);
    assert_eq!((t1.dung_lai, t1.can_quet, t1.da_quet), (0, t1.tong_trang, t1.tong_trang), "lượt 1 chạy mọi trang");
    assert_eq!(kho_tach.lock().unwrap().dung_luong(), dl_tach, "kho Tách chỉ đọc");

    let bd = Instant::now();
    let t2 = quet::PhienQuet::bat_dau(kho_xg, file.clone(), &ch, Box::new(|_| {})).cho();
    let tg2 = bd.elapsed();
    assert_eq!((t2.dung_lai, t2.can_quet, t2.da_quet), (0, t2.tong_trang, t2.tong_trang), "lượt 2 chạy lại mọi trang");
    assert_eq!(kho_tach.lock().unwrap().dung_luong(), dl_tach, "kho Tách chỉ đọc");

    // Nhóm Nghi từ kết quả đã lưu + số trang đã chạy mô hình hướng
    let da_co = doc_quet();
    let (mut co_huong, mut nghi_trang, mut nghi_xoay, mut chua_quet) = (0usize, 0usize, 0usize, 0usize);
    let mut dong = Vec::new();
    for (f, kq) in file.iter().zip(&da_co) {
        let nhom = quet::phan_nhom(kq, &kho_xg::DuyetFile::default(), &quet::cau_hinh_quet(&ch));
        let h = kq.iter().filter(|t| t.ket_qua.as_ref().is_some_and(|k| k.huong.is_some())).count();
        (co_huong, nghi_trang, nghi_xoay, chua_quet) = (co_huong + h, nghi_trang + nhom.nghi_trang.len(), nghi_xoay + nhom.nghi_xoay.len(), chua_quet + nhom.chua_quet);
        dong.push(format!("{}\t{}\t{h}\t{}\t{}\t{}", tuong_doi(&vao, &f.pdf), kq.len(), nhom.nghi_trang.len(), nhom.nghi_xoay.len(), nhom.chua_quet));
    }
    let tong = format!(
        "luot1={:.1}s ({}) trang/s={:.1} luot2={:.2}s ({}) trang_chay_mo_hinh={co_huong} nghi_trang={nghi_trang} nghi_xoay={nghi_xoay} chua_quet={chua_quet} so_luong={}",
        tg1.as_secs_f64(), tong_trang(&t1), t1.can_quet as f64 / tg1.as_secs_f64(), tg2.as_secs_f64(), tong_trang(&t2), crate::chung::phan_tich::hang_doi::so_luong_mac_dinh()
    );
    ghi(&ra, "xoa_ghim_quet", dong, tong);
}
