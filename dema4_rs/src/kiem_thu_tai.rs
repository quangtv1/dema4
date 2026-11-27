//! Kiểm thử tải trên thư mục PDF lớn (chạy tay, `#[ignore]`): gọi thẳng phần xử lý của từng chức năng — không qua
//! license / máy chủ, dữ liệu làm dở ghi trong thư mục tạm của test.
//!
//! `DEMA4_TAI=<thư mục pdf> DEMA4_TAI_RA=<thư mục kết quả> cargo test --release kiem_thu_tai -- --ignored --test-threads 1`
//! (lọc 1 chức năng: `kiem_thu_tai::dem`, `::tach`, `::xoa_ghim`, `::boc_tach`, `::muc_luc`). `DEMA4_TAI_GIOI_HAN=n`
//! = chỉ lấy n file đầu (theo thứ tự đường dẫn). Mỗi chức năng ghi `<ra>/<chức năng>.tsv` (dòng theo file, sắp xếp
//! ổn định để so giữa hai bản) và `<ra>/<chức năng>_tong.txt` (thời gian, số lỗi).

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Instant;

use rayon::prelude::*;

use crate::chuc_nang::boc_tach::loi::anh as anh_bt;
use crate::chuc_nang::muc_luc::loi::{doc_bang, khop, kiem_tra, mau, sinh, ten_file};
use crate::chung::phan_tich::phan_tich_trang as phan_tich;
use crate::chuc_nang::tach_van_ban::loi::{phien, tach};
use crate::chuc_nang::xoa_ghim::loi::{kho as kho_xg, vung, xu_ly, xuat};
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
        .map(|h| tach::HoSoTach { pdf: h.pdf.clone(), nhan: bang.get(&h.tuong_doi).cloned().unwrap_or_default(), xoay: Default::default(), id: None })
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
        let tt = crate::chuc_nang::muc_luc::loi::ghep::tom_tat(&b);
        dong.push(format!("{ten}\t{}\t{:x}", b.len(), bam(tt.join("\n").as_bytes())));
    }
    let _ = std::fs::remove_dir_all(&ra_ml);
    let tong = format!("thoi_gian={:.1}s dong_van_ban={muc_tieu} ho_so={so_hs} docx={} bo_qua={} loi={}", tg.as_secs_f64(), tk.docx, tk.bo_qua, tk.loi.len());
    ghi(&ra, "muc_luc", dong, tong);
}
