//! Kiểm thử lô 1000 PDF (chạy tay, `#[ignore]`): sinh bộ mẫu một lần, rồi từng chức năng đọc lại `manifest.tsv` và
//! khẳng định kết quả. Không sửa code app; lỗi của app được giữ nguyên để test đỏ và ghi trong báo cáo.
//!
//! Sinh mẫu (ghi đè thư mục mẫu):
//! `DEMA4_LO_1000=<thư mục mẫu> cargo test --release kiem_thu_lo_lon::sinh_bo_mau -- --ignored --nocapture`
//! Chức năng: thêm `DEMA4_LO_1000_RA=<thư mục ghi kết quả>`, chạy `kiem_thu_lo_lon::<tên>` (dem, tach, xoa_ghim,
//! muc_luc, ky_so, boc_tach). Cùng hạt giống → mẫu tạo lại giống hệt.
//! Biến thể index QR: thêm `DEMA4_LO_1000_INDEX=qr` khi sinh (xem `kiem_thu_lo_lon/qr.rs`), rồi chạy `kiem_thu_lo_lon::tach_qr`.

use std::collections::{BTreeMap, HashMap};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

use rayon::prelude::*;
use sha2::{Digest, Sha256};
use unicode_normalization::UnicodeNormalization;

mod qr;

use qr::sinh_bo_mau_qr;

use crate::chuc_nang::boc_tach::core::{anh::CauHinhAnh, chay as chay_bt, loai_tai_lieu, mo_hinh::{LoiDoc, MoHinhDoc}};
use crate::chuc_nang::ky_so::core::cau_hinh::{CauHinhKySo, OutputMode, SignatureMode};
use crate::chuc_nang::ky_so::core::kiem_tra::{verify_pdf, Verdict, VerifyOptions};
use crate::chuc_nang::ky_so::core::lo::duong_ra::TuyChonRa;
use crate::chuc_nang::ky_so::core::lo::{chay::chay_nen, SuKien as SuKienKy, YeuCauLo};
use crate::chuc_nang::ky_so::core::loi_ky::Result as KyResult;
use crate::chuc_nang::ky_so::core::mat_ma::chung_thu::Cert;
use crate::chuc_nang::ky_so::core::mat_ma::khoa::{software::SoftwareKey, SigAlg};
use crate::chuc_nang::ky_so::core::mat_ma::thu_pki::TestPki;
use crate::chuc_nang::ky_so::core::nguon_khoa::SigningKey;
use crate::chuc_nang::muc_luc::core::{doc_bang, khop, kiem_tra, mau, sinh, ten_file};
use crate::chuc_nang::tach_van_ban::core::{nhan, tach, thu_tu};
use crate::chuc_nang::xoa_ghim::core::{kho as kho_xg, vung, xu_ly, xuat};
use crate::chung::cau_hinh::CauHinh;
use crate::chung::license::{ChucNang, KiemTra};
use crate::chung::pdf::dem;
use crate::chung::tram::KhoGia;

const SO_FILE: usize = 1000;
/// 0..994: PDF bình thường (khổ trộn, dọc/ngang, 1–30 trang).
const SO_BINH_THUONG: usize = 994;
/// 994: 1 trang trắng. 995..998: PDF cắt đôi byte. 998..1000: file 0 byte.
const TRANG_TRANG: usize = 994;
const HAT_GIONG: u64 = 0x5EED_1000;
const TIEU_DE_MANIFEST: &str = "duong_dan\tloai\tkho";
const HO_SO_NHOM: [&str; 8] = ["Hành chính", "Tài chính", "Nhân sự", "Đất đai", "Xây dựng", "Kế hoạch", "Thanh tra", "Văn thư"];

// ---------------------------------------------------------------- Khổ giấy, PDF viết tay, sinh mẫu

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kho {
    A0,
    A3,
    A4,
    A5,
}

impl Kho {
    /// Cạnh ngắn × cạnh dài (pt), ISO 216 làm tròn.
    fn kich_thuoc(self) -> (u32, u32) {
        match self {
            Kho::A0 => (2384, 3370),
            Kho::A3 => (842, 1191),
            Kho::A4 => (595, 842),
            Kho::A5 => (420, 595),
        }
    }
    /// Hệ số A4 mặc định của bộ đếm (A0 16, A3 2, A4 1, A5 0,5).
    fn he_so(self) -> f64 {
        match self {
            Kho::A0 => 16.0,
            Kho::A3 => 2.0,
            Kho::A4 => 1.0,
            Kho::A5 => 0.5,
        }
    }
    /// Chỉ số trong bảng đếm A0..A7 của `dem` (A0 = 0, A3 = 3 …).
    fn chi_so(self) -> usize {
        match self {
            Kho::A0 => 0,
            Kho::A3 => 3,
            Kho::A4 => 4,
            Kho::A5 => 5,
        }
    }
    fn ma(self) -> &'static str {
        match self {
            Kho::A0 => "A0",
            Kho::A3 => "A3",
            Kho::A4 => "A4",
            Kho::A5 => "A5",
        }
    }
    fn tu_ma(s: &str) -> Option<Kho> {
        [Kho::A0, Kho::A3, Kho::A4, Kho::A5].into_iter().find(|k| k.ma() == s)
    }
}

/// Bộ sinh số giả ngẫu nhiên xorshift64 (không phụ thuộc crate ngoài, cùng hạt giống → cùng chuỗi).
struct Rng(u64);

impl Rng {
    fn tiep(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn duoi(&mut self, n: u64) -> u64 {
        self.tiep() % n
    }
}

fn chon_kho(r: &mut Rng) -> Kho {
    match r.duoi(100) {
        0..=54 => Kho::A4,
        55..=69 => Kho::A5,
        70..=94 => Kho::A3,
        _ => Kho::A0,
    }
}

fn so_trang_mau(r: &mut Rng) -> usize {
    if r.duoi(100) < 90 {
        1 + r.duoi(6) as usize
    } else {
        7 + r.duoi(24) as usize
    }
}

/// Đường dẫn tương đối của file i (thư mục hồ sơ, thư mục con, tên có dấu tiếng Việt và khoảng trắng; một phần viết
/// tổ hợp NFD như file kéo từ Drive).
fn duong_dan_tep(i: usize) -> String {
    if i >= SO_BINH_THUONG {
        return match i {
            TRANG_TRANG => "Đặc biệt/Trang trắng 994.pdf".into(),
            995..=997 => format!("Đặc biệt/Cắt đôi {i}.pdf"),
            _ => format!("Đặc biệt/Rỗng {i}.pdf"),
        };
    }
    let hs = i / 25;
    let nhom = HO_SO_NHOM[hs % HO_SO_NHOM.len()];
    let thu_muc = if i % 3 == 0 { format!("Hồ sơ {hs:02} - {nhom}") } else { format!("Hồ sơ {hs:02} - {nhom}/Phần {}", i % 3) };
    let ten = match i % 4 {
        0 => format!("Quyết định số {i:04}.pdf"),
        1 => format!("VanBanSo{i:04}.pdf"),
        2 => format!("Tờ trình {i} (bản {}).pdf", i % 7),
        _ => format!("Biên bản kiểm tra {i:04}.pdf"),
    };
    let ten = if i % 50 == 3 { ten.nfd().collect() } else { ten };
    format!("{thu_muc}/{ten}")
}

/// PDF viết tay (bảng xref đầy đủ): mỗi trang một MediaBox, chữ Helvetica; chuỗi rỗng = trang trắng.
fn pdf_bytes(trang: &[(u32, u32, String)]) -> Vec<u8> {
    let n = trang.len();
    let kids: Vec<String> = (0..n).map(|k| format!("{} 0 R", 4 + 2 * k)).collect();
    let mut obj: Vec<String> = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        format!("<< /Type /Pages /Kids [{}] /Count {n} >>", kids.join(" ")),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".into(),
    ];
    for (k, (w, h, chu)) in trang.iter().enumerate() {
        let noi = if chu.is_empty() { String::new() } else { format!("BT /F1 24 Tf 72 720 Td ({chu}) Tj ET") };
        obj.push(format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {w} {h}] /Resources << /Font << /F1 3 0 R >> >> /Contents {} 0 R >>", 5 + 2 * k));
        obj.push(format!("<< /Length {} >>\nstream\n{noi}\nendstream", noi.len()));
    }
    let mut ra = b"%PDF-1.4\n".to_vec();
    let mut vi_tri = Vec::with_capacity(obj.len());
    for (i, o) in obj.iter().enumerate() {
        vi_tri.push(ra.len());
        ra.extend(format!("{} 0 obj\n{o}\nendobj\n", i + 1).bytes());
    }
    let xref = ra.len();
    ra.extend(format!("xref\n0 {}\n0000000000 65535 f \n", obj.len() + 1).bytes());
    for v in vi_tri {
        ra.extend(format!("{v:010} 00000 n \n").bytes());
    }
    ra.extend(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", obj.len() + 1).bytes());
    ra
}

fn goc_mau() -> PathBuf {
    PathBuf::from(std::env::var("DEMA4_LO_1000").expect("đặt DEMA4_LO_1000 = thư mục mẫu"))
}

/// Thư mục ghi kết quả của 1 chức năng (làm mới mỗi lần chạy).
fn goc_ra(ten: &str) -> PathBuf {
    let ra = PathBuf::from(std::env::var("DEMA4_LO_1000_RA").expect("đặt DEMA4_LO_1000_RA = thư mục ghi kết quả")).join(ten);
    let _ = std::fs::remove_dir_all(&ra);
    std::fs::create_dir_all(&ra).unwrap();
    ra
}

#[test]
#[ignore = "chạy tay: lô 1000 PDF"]
fn sinh_bo_mau() {
    if std::env::var("DEMA4_LO_1000_INDEX").as_deref() == Ok("qr") {
        return sinh_bo_mau_qr(&goc_mau());
    }
    let goc = goc_mau();
    let _ = std::fs::remove_dir_all(&goc);
    std::fs::create_dir_all(&goc).unwrap();
    let mut r = Rng(HAT_GIONG);
    let mut manifest = vec![TIEU_DE_MANIFEST.to_string()];
    let (mut trang_tong, mut quy_tong) = (0usize, 0f64);
    for i in 0..SO_FILE {
        let rel = duong_dan_tep(i);
        let duong = goc.join(&rel);
        std::fs::create_dir_all(duong.parent().unwrap()).unwrap();
        let (bytes, loai, khos): (Vec<u8>, &str, Vec<(Kho, bool)>) = if i < SO_BINH_THUONG {
            let n = so_trang_mau(&mut r);
            let khos: Vec<(Kho, bool)> = (0..n).map(|_| (chon_kho(&mut r), r.duoi(100) < 30)).collect();
            let trang: Vec<(u32, u32, String)> = khos
                .iter()
                .enumerate()
                .map(|(k, &(kho, ngang))| {
                    let (w, h) = kho.kich_thuoc();
                    let (w, h) = if ngang { (h, w) } else { (w, h) };
                    (w, h, format!("HS{i:04} TRANG {}", k + 1))
                })
                .collect();
            (pdf_bytes(&trang), "binh_thuong", khos)
        } else if i == TRANG_TRANG {
            (pdf_bytes(&[(595, 842, String::new())]), "trang_trang", vec![(Kho::A4, false)])
        } else if i < 998 {
            let cay = pdf_bytes(&(1..=4).map(|k| (595, 842, format!("HS{i:04} TRANG {k}"))).collect::<Vec<_>>());
            (cay[..cay.len() / 2].to_vec(), "hong", Vec::new())
        } else {
            (Vec::new(), "rong", Vec::new())
        };
        std::fs::write(&duong, &bytes).unwrap();
        let ma = if khos.is_empty() {
            "-".to_string()
        } else {
            khos.iter().map(|(k, ngang)| format!("{}{}", k.ma(), if *ngang { "L" } else { "" })).collect::<Vec<_>>().join(",")
        };
        trang_tong += khos.len();
        quy_tong += khos.iter().map(|(k, _)| k.he_so()).sum::<f64>();
        manifest.push(format!("{rel}\t{loai}\t{ma}"));
    }
    std::fs::write(goc.join("manifest.tsv"), manifest.join("\n") + "\n").unwrap();
    eprintln!("sinh: {SO_FILE} file, {trang_tong} trang hợp lệ, quy A4 {quy_tong}");
}

// ---------------------------------------------------------------- Đọc lại mẫu

struct Tep {
    rel: String,
    loai: String,
    kho: Vec<(Kho, bool)>,
    duong: PathBuf,
}

impl Tep {
    fn so_trang(&self) -> usize {
        self.kho.len()
    }
    fn quy_a4(&self) -> f64 {
        self.kho.iter().map(|(k, _)| k.he_so()).sum()
    }
    /// Đếm theo A0..A7 (chỉ điền A0, A3, A4, A5 — các khổ có trong mẫu).
    fn dem_kho(&self) -> [usize; 8] {
        let mut d = [0usize; 8];
        for (k, _) in &self.kho {
            d[k.chi_so()] += 1;
        }
        d
    }
    fn loi_du_kien(&self) -> bool {
        self.loai == "hong" || self.loai == "rong"
    }
    fn ten_chuan(&self) -> String {
        Path::new(&self.rel).file_name().unwrap().to_string_lossy().nfc().collect()
    }
}

fn doc_mau() -> (PathBuf, Vec<Tep>) {
    let goc = goc_mau();
    let noi = std::fs::read_to_string(goc.join("manifest.tsv")).expect("chạy sinh_bo_mau trước");
    let teps: Vec<Tep> = noi
        .lines()
        .skip(1)
        .map(|d| {
            let c: Vec<&str> = d.split('\t').collect();
            let kho = if c[2] == "-" {
                Vec::new()
            } else {
                c[2].split(',')
                    .map(|s| {
                        let (ma, ngang) = match s.strip_suffix('L') {
                            Some(m) => (m, true),
                            None => (s, false),
                        };
                        (Kho::tu_ma(ma).expect("khổ trong manifest"), ngang)
                    })
                    .collect()
            };
            Tep { rel: c[0].into(), loai: c[1].into(), kho, duong: goc.join(c[0]) }
        })
        .collect();
    assert_eq!(teps.len(), SO_FILE, "manifest phải có đủ 1000 dòng");
    (goc, teps)
}

/// Chạy `f` cho từng file song song, giữ thứ tự; panic thành lỗi "panic".
fn moi_tep<T: Send>(teps: &[Tep], f: impl Fn(&Tep) -> Result<T, String> + Sync) -> Vec<Result<T, String>> {
    teps.par_iter()
        .map(|t| std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(t))).unwrap_or_else(|_| Err("panic".into())))
        .collect()
}

fn sha(p: &Path) -> Vec<u8> {
    Sha256::digest(std::fs::read(p).unwrap()).to_vec()
}

fn so_pdf_trong(dir: &Path) -> usize {
    let mut n = 0;
    let mut cho = vec![dir.to_path_buf()];
    while let Some(d) = cho.pop() {
        for m in std::fs::read_dir(&d).unwrap().flatten() {
            let p = m.path();
            if p.is_dir() {
                cho.push(p);
            } else if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf")) {
                n += 1;
            }
        }
    }
    n
}

/// Số thứ tự trang sau nhãn (ví dụ "HS0004 TRANG 7" → 7).
fn so_sau_nhan(chu: &str, nhan: &str) -> Option<usize> {
    let vi = chu.find(nhan)? + nhan.len();
    chu[vi..].split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()
}

/// Số trang gốc theo thứ tự trong file PDF đầu ra (đọc chữ "TRANG n" đã ghi lúc sinh mẫu).
fn trang_goc_cua(p: &Path) -> Vec<usize> {
    let doc = mupdf::pdf::PdfDocument::open(p.to_str().unwrap()).unwrap();
    let n = doc.page_count().unwrap();
    (0..n)
        .map(|k| {
            let trang = doc.load_page(k).unwrap();
            let chu = trang.to_text_page(mupdf::TextPageFlags::empty()).unwrap().to_text().unwrap();
            so_sau_nhan(&chu, "TRANG ").unwrap_or_else(|| panic!("{}: trang {k} không có chữ 'TRANG n'", p.display()))
        })
        .collect()
}

// ---------------------------------------------------------------- Chức năng 1: đếm trang A4

#[test]
#[ignore = "chạy tay: lô 1000 PDF"]
fn dem() {
    let (goc, teps) = doc_mau();
    let _ra = goc_ra("dem");
    let dung = AtomicBool::new(false);
    let (gui, nhan_su_kien) = mpsc::channel();
    let bd = Instant::now();
    dem::dem_thu_muc(goc.to_str().unwrap(), CauHinh::default().quy_tac(), true, true, &dung, &gui);
    let tg = bd.elapsed();
    drop(gui);
    let kq = nhan_su_kien
        .into_iter()
        .find_map(|s| match s {
            dem::SuKien::Xong(k) => Some(k),
            _ => None,
        })
        .expect("không có kết quả đếm");

    // Dòng tổng hợp: "STT/tổng", đường dẫn, số trang, A0..A7 (8 cột), '=>, Quy A4, vị trí → khớp theo tên file
    let mut theo_ten: HashMap<String, Vec<&str>> = HashMap::new();
    for d in &kq.dong_tong_hop {
        let c: Vec<&str> = d.split('\t').collect();
        if c.len() == 14 {
            let ten: String = Path::new(c[1]).file_name().unwrap().to_string_lossy().nfc().collect();
            theo_ten.insert(ten, c);
        }
    }
    let mut sai = Vec::new();
    for t in &teps {
        match (t.loi_du_kien(), theo_ten.get(&t.ten_chuan())) {
            (true, None) => {}
            (true, Some(_)) => sai.push(format!("{}: có dòng đếm dù là file lỗi", t.rel)),
            (false, None) => sai.push(format!("{}: không có dòng đếm", t.rel)),
            (false, Some(c)) => {
                let trang: usize = c[2].parse().unwrap_or(usize::MAX);
                let dem_ra: Vec<usize> = (3..=10).map(|i| c[i].parse().unwrap_or(usize::MAX)).collect();
                let quy: f64 = c[12].replace(',', ".").parse().unwrap_or(f64::NAN);
                if trang != t.so_trang() || dem_ra != t.dem_kho().to_vec() || (quy - t.quy_a4()).abs() > 1e-6 {
                    sai.push(format!("{}: trang {trang}/{} quy {quy}/{} đếm {dem_ra:?}/{:?}", t.rel, t.so_trang(), t.quy_a4(), t.dem_kho()));
                }
            }
        }
    }
    let trang_ok: usize = teps.iter().filter(|t| !t.loi_du_kien()).map(|t| t.so_trang()).sum();
    let quy_ok: f64 = teps.iter().filter(|t| !t.loi_du_kien()).map(|t| t.quy_a4()).sum();
    // Dòng chi tiết: "STT/tổng", "đường dẫn => trang: n", rộng, cao, hướng, khổ, DPI, cảnh báo, ký số
    let chi_tiet_trang = kq.dong_chi_tiet.iter().filter(|l| l.split('\t').nth(1).is_some_and(|c| c.contains("=> trang: "))).count();
    let so_loi_du_kien = teps.iter().filter(|t| t.loi_du_kien()).count();
    eprintln!(
        "dem: file={SO_FILE} tong_trang={} (mong {trang_ok}) quy_a4={:?} (mong {quy_ok}) file_loi={} (mong {so_loi_du_kien}) dong_chi_tiet_trang={chi_tiet_trang} canh_bao_trang={} thoi_gian={:.1}s",
        kq.tong_so_trang, kq.quy_a4, kq.so_file_loi, kq.so_trang_canh_bao, tg.as_secs_f64()
    );
    eprintln!("dem: file đối chiếu lệch={} {:?}", sai.len(), sai.iter().take(5).collect::<Vec<_>>());
    assert_eq!(kq.tong_so_trang, trang_ok, "tổng trang");
    assert!(kq.quy_a4.is_some_and(|q| (q - quy_ok).abs() < 1e-6), "quy A4 {:?} ≠ {quy_ok}", kq.quy_a4);
    assert_eq!(kq.so_file_loi, so_loi_du_kien, "số file lỗi");
    assert_eq!(chi_tiet_trang, trang_ok, "dòng chi tiết theo trang");
    assert!(sai.is_empty(), "{} file lệch: {:?}", sai.len(), &sai[..sai.len().min(10)]);
}

// ---------------------------------------------------------------- Chức năng 2: tách văn bản

/// Nhãn trang của hồ sơ có nhãn (trang 1-based): trang 2 trắng, 3 và 6 tờ index, 5 cắt trước (split).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NhanMau {
    Index,
    Trang,
    Split,
}

impl NhanMau {
    fn chu(self) -> &'static str {
        match self {
            NhanMau::Index => "index",
            NhanMau::Trang => "blank",
            NhanMau::Split => "split",
        }
    }
}

/// Hồ sơ được gán nhãn: chỉ số trong danh sách, PDF thường, từ 6 trang trở lên, mỗi 5 file.
fn co_nhan(idx: usize, t: &Tep) -> bool {
    idx % 5 == 0 && t.loai == "binh_thuong" && t.so_trang() >= 6
}

fn nhan_cua_hs(n: usize) -> BTreeMap<usize, NhanMau> {
    debug_assert!(n >= 6);
    BTreeMap::from([(2, NhanMau::Trang), (3, NhanMau::Index), (5, NhanMau::Split), (6, NhanMau::Index)])
}

/// Văn bản dự kiến theo thứ tự trang hiện tại: tờ index cắt và bị bỏ, trang blank bị bỏ, split cắt trước trang đó.
fn van_ban_du_kien(thu_tu: &[usize], nhan: &BTreeMap<usize, NhanMau>) -> Vec<Vec<usize>> {
    let mut ds: Vec<Vec<usize>> = Vec::new();
    let mut dang: Vec<usize> = Vec::new();
    for &p in thu_tu {
        match nhan.get(&p) {
            Some(NhanMau::Index) => {
                if !dang.is_empty() {
                    ds.push(std::mem::take(&mut dang));
                }
            }
            Some(NhanMau::Trang) => {}
            Some(NhanMau::Split) => {
                if !dang.is_empty() {
                    ds.push(std::mem::take(&mut dang));
                }
                dang.push(p);
            }
            None => dang.push(p),
        }
    }
    if !dang.is_empty() {
        ds.push(dang);
    }
    ds
}

fn dem_trong_chuoi(ds: &[Vec<usize>]) -> usize {
    ds.iter().map(|v| v.len()).sum()
}

#[test]
#[ignore = "chạy tay: lô 1000 PDF"]
fn tach() {
    let (goc, teps) = doc_mau();
    let ra_goc = goc_ra("tach");
    let ra = ra_goc.join("tach_ra");

    // Nhãn và thứ tự trang viết đúng định dạng người dùng / script cũ, rồi đọc lại bằng bộ đọc của app
    let mut nhan_txt = String::new();
    let mut tt_txt = String::new();
    let mut nhan_theo_idx: BTreeMap<usize, BTreeMap<usize, NhanMau>> = BTreeMap::new();
    let mut thu_tu_theo_idx: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    let so_nhan_dau = teps.iter().enumerate().find(|(idx, t)| co_nhan(*idx, t)).map(|(idx, _)| idx);
    for (idx, t) in teps.iter().enumerate() {
        if !co_nhan(idx, t) {
            continue;
        }
        let nhan = nhan_cua_hs(t.so_trang());
        for (p, nh) in &nhan {
            nhan_txt.push_str(&format!("{};{};{}\n", t.rel, p, nh.chu()));
        }
        nhan_theo_idx.insert(idx, nhan);
        if Some(idx) == so_nhan_dau {
            // Hồ sơ đổi thứ tự: đảo ngược toàn bộ trang (index / blank đi cùng trang gốc)
            let tt: Vec<usize> = (1..=t.so_trang()).rev().collect();
            tt_txt.push_str(&format!("{};{}\n", t.rel, tt.iter().map(|p| p.to_string()).collect::<Vec<_>>().join(",")));
            thu_tu_theo_idx.insert(idx, tt);
        }
    }
    let (bang, cb_nhan) = nhan::doc_file_nhan(&nhan_txt, &|_| None).expect("file nhãn hợp lệ");
    assert!(cb_nhan.is_empty(), "cảnh báo file nhãn: {cb_nhan:?}");
    let (bang_tt, cb_tt) = thu_tu::doc_file_thu_tu(&tt_txt, &|_| None);
    assert!(cb_tt.is_empty(), "cảnh báo thứ tự: {cb_tt:?}");
    let pdf: Vec<PathBuf> = teps.iter().map(|t| t.duong.clone()).collect();
    let (mut ho_so, cb_ghep) = tach::ghep_ho_so(&pdf, bang, &goc, Default::default(), &goc);
    assert!(cb_ghep.is_empty(), "cảnh báo ghép nhãn: {cb_ghep:?}");
    let cb_gan = tach::gan_thu_tu(&mut ho_so, bang_tt, &goc);
    assert!(cb_gan.is_empty(), "cảnh báo gán thứ tự: {cb_gan:?}");

    let bd = Instant::now();
    let kq = tach::tach_thu_muc(&goc, &ra, &ho_so, tach::MAU_TEN_MAC_DINH, &AtomicBool::new(false), &|_| {}).expect("tách lỗi");
    let tg = bd.elapsed();

    // Kỳ vọng theo hồ sơ
    let mut sao_du_kien = 0usize;
    let mut loi_du_kien = 0usize;
    let mut van_ban_theo_file: HashMap<PathBuf, Vec<Vec<usize>>> = HashMap::new();
    for (idx, t) in teps.iter().enumerate() {
        if t.loi_du_kien() {
            loi_du_kien += 1;
        } else if let Some(nhan) = nhan_theo_idx.get(&idx) {
            let thu = thu_tu_theo_idx.get(&idx).cloned().unwrap_or_else(|| (1..=t.so_trang()).collect());
            van_ban_theo_file.insert(t.duong.clone(), van_ban_du_kien(&thu, nhan));
        } else {
            sao_du_kien += 1;
        }
    }
    let van_ban_mong: usize = van_ban_theo_file.values().map(|v| v.len()).sum();
    let trang_mong: usize = van_ban_theo_file.values().map(|v| dem_trong_chuoi(v)).sum();
    // Hồ sơ chép nguyên file (không nhãn) vẫn có 1 dòng log: đủ trang của file
    let trang_sao: usize = teps.iter().enumerate().filter(|(idx, t)| !t.loi_du_kien() && !nhan_theo_idx.contains_key(idx)).map(|(_, t)| t.so_trang()).sum();

    let trang_ra: usize = kq.dong.iter().map(|d| d.so_trang).sum();
    let mut sai = Vec::new();
    for t in &teps {
        let ra_file: Vec<&tach::DongLog> = kq.dong.iter().filter(|d| d.file_vao == t.duong).collect();
        if t.loi_du_kien() {
            if !ra_file.is_empty() {
                sai.push(format!("{}: hồ sơ lỗi nhưng có dòng log", t.rel));
            }
        } else if let Some(ds) = van_ban_theo_file.get(&t.duong) {
            // Hồ sơ có nhãn: số văn bản, rồi nội dung + thứ tự trang của từng văn bản trong file ra
            if ra_file.len() != ds.len() {
                sai.push(format!("{}: {} văn bản ≠ {}", t.rel, ra_file.len(), ds.len()));
                continue;
            }
            let mut thuc: Vec<Vec<usize>> = ra_file.iter().map(|d| trang_goc_cua(&d.file_ra)).collect();
            let mut mong = ds.clone();
            thuc.sort();
            mong.sort();
            if thuc != mong {
                sai.push(format!("{}: thứ tự/nội dung trang văn bản không khớp nhãn", t.rel));
            }
        } else if ra_file.len() != 1 || ra_file[0].so_trang != t.so_trang() {
            sai.push(format!("{}: hồ sơ chép nguyên phải có 1 dòng {} trang (có {})", t.rel, t.so_trang(), ra_file.len()));
        }
    }
    // Tổng: dòng log = văn bản có nhãn + hồ sơ chép nguyên; file ra khớp dòng log; log đủ dòng
    let dong_mong = van_ban_mong + sao_du_kien;
    let log = tach::noi_dung_log(&kq.dong);
    let file_ra = so_pdf_trong(&ra);
    eprintln!(
        "tach: ho_so={} dong_log={} (mong {dong_mong}: văn bản {van_ban_mong} + chép nguyên {sao_du_kien}) trang_ra={trang_ra} (mong {}) sao_nguyen={} loi={} (mong {loi_du_kien}) file_ra={file_ra} thoi_gian={:.1}s canh_bao={}",
        ho_so.len(), kq.dong.len(), trang_mong + trang_sao, kq.sao_nguyen, kq.loi.len(), tg.as_secs_f64(), kq.canh_bao.len()
    );
    eprintln!("tach: lệch={} {:?}", sai.len(), &sai[..sai.len().min(10)]);
    assert_eq!(kq.dong.len(), dong_mong, "số dòng log (văn bản + chép nguyên)");
    assert_eq!(trang_ra, trang_mong + trang_sao, "tổng trang văn bản ra");
    assert_eq!(kq.sao_nguyen, sao_du_kien, "hồ sơ chép nguyên file");
    assert_eq!(kq.loi.len(), loi_du_kien, "hồ sơ lỗi (cắt đôi / 0 byte)");
    assert_eq!(log.lines().count(), kq.dong.len() + 1, "log đủ dòng (kể cả tiêu đề)");
    assert_eq!(file_ra, kq.dong.len(), "số file ra = số dòng log");
    assert!(sai.is_empty(), "{} hồ sơ lệch: {:?}", sai.len(), &sai[..sai.len().min(10)]);

    // Chạy lại lần 2 vào cùng thư mục: không nhân đôi kết quả
    let kq2 = tach::tach_thu_muc(&goc, &ra, &ho_so, tach::MAU_TEN_MAC_DINH, &AtomicBool::new(false), &|_| {}).expect("tách lần 2 lỗi");
    let file_ra2 = so_pdf_trong(&ra);
    let trang_ra2: usize = kq2.dong.iter().map(|d| d.so_trang).sum();
    eprintln!("tach lần 2: van_ban={} trang={trang_ra2} file_ra={file_ra2}", kq2.dong.len());
    assert_eq!((kq2.dong.len(), trang_ra2, file_ra2), (kq.dong.len(), trang_ra, file_ra), "chạy lại phải cho cùng kết quả, không nhân đôi");
}

/// Tách với nhãn index tự động bằng mã QR (mẫu `DEMA4_LO_1000_INDEX=qr`).
#[test]
#[ignore = "chạy tay: lô 1000 PDF QR"]
fn tach_qr() {
    qr::tach_qr_chay();
}

// ---------------------------------------------------------------- Chức năng 3: xóa ghim

#[test]
#[ignore = "chạy tay: lô 1000 PDF"]
fn xoa_ghim() {
    let (_goc, teps) = doc_mau();
    let _ra = goc_ra("xoa_ghim");
    let vung = [vung::co_san(vung::ViTri::GocTrenTrai), vung::co_san(vung::ViTri::CanhTrai)];
    let tc = xu_ly::TuyChon::default();
    let xuat_ch = kho_xg::CauHinhXuat::default();
    let truoc: Vec<Vec<u8>> = teps.iter().map(|t| sha(&t.duong)).collect();

    let bd = Instant::now();
    let kq = moi_tep(&teps, |t| {
        let (b, k) = xuat::xoa_ghim_pdf(&t.duong, &vung, &tc, &xuat_ch, &AtomicBool::new(false))?;
        let so_ra = mupdf::pdf::PdfDocument::from_bytes(&b).map_err(|e| e.to_string())?.page_count().map_err(|e| e.to_string())? as usize;
        if so_ra != k.so_trang as usize {
            return Err(format!("số trang ra {so_ra} ≠ vào {}", k.so_trang));
        }
        Ok((k.so_trang as usize, b.len()))
    });
    let tg = bd.elapsed();
    let sau: Vec<Vec<u8>> = teps.iter().map(|t| sha(&t.duong)).collect();

    let mut sai = Vec::new();
    let (mut ok, mut loi) = (0usize, Vec::new());
    for (t, kq) in teps.iter().zip(&kq) {
        match kq {
            Ok((trang, _)) => {
                ok += 1;
                if t.loi_du_kien() {
                    sai.push(format!("{}: file lỗi mà lại xử lý được", t.rel));
                } else if *trang != t.so_trang() {
                    sai.push(format!("{}: {trang} ≠ {} trang", t.rel, t.so_trang()));
                }
            }
            Err(e) => {
                loi.push(e.clone());
                if !t.loi_du_kien() {
                    sai.push(format!("{}: lỗi ngoài dự kiến: {e}", t.rel));
                }
            }
        }
    }
    let goc_doi = truoc.iter().zip(&sau).filter(|(a, b)| a != b).count();
    let trang: usize = kq.iter().filter_map(|r| r.as_ref().ok()).map(|(n, _)| *n).sum();
    eprintln!(
        "xoa_ghim: file_vao={SO_FILE} ok={ok} loi={} trang={trang} thoi_gian={:.1}s trang/s={:.1} file_goc_doi={goc_doi} ly_do_loi={:?}",
        loi.len(), tg.as_secs_f64(), trang as f64 / tg.as_secs_f64(), loi.iter().take(5).collect::<Vec<_>>()
    );
    eprintln!("xoa_ghim: lệch={} {:?}", sai.len(), &sai[..sai.len().min(10)]);
    assert_eq!(goc_doi, 0, "file gốc bị thay đổi");
    assert_eq!(ok + loi.len(), SO_FILE);
    assert_eq!(loi.len(), teps.iter().filter(|t| t.loi_du_kien()).count(), "số file lỗi");
    assert!(sai.is_empty(), "{} lệch: {:?}", sai.len(), &sai[..sai.len().min(10)]);
}

// ---------------------------------------------------------------- Chức năng 4: mục lục (DOCX)

#[test]
#[ignore = "chạy tay: lô 1000 PDF"]
fn muc_luc() {
    const SO_DONG: usize = 1000;
    let ra = goc_ra("muc_luc");
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests_data/muc_luc/bien_muc_tong_hop.xlsx");
    let ma_tran = doc_bang::doc_ma_tran(&p, Some("Bien muc"), 4).expect("đọc bảng mẫu");
    let mau_bang = doc_bang::tu_ma_tran(ma_tran.clone(), 4).expect("bảng mẫu");
    let cot_hs = mau_bang.tieu_de.iter().position(|t| t.contains("Số HS") || t.contains("Hồ sơ số") || t.to_lowercase().contains("hồ sơ")).unwrap_or(0);
    let (dau, than) = ma_tran.split_at(4);
    let mut mt = dau.to_vec();
    let mut lan = 0;
    while mt.len() - 4 < SO_DONG {
        for d in than {
            let mut d = d.clone();
            if let Some(o) = d.get_mut(cot_hs) {
                *o = format!("{o}-{lan}");
            }
            mt.push(d);
            if mt.len() - 4 >= SO_DONG {
                break;
            }
        }
        lan += 1;
    }
    // Số hồ sơ mong đợi = số giá trị hồ sơ phân biệt trong cột hồ sơ của 1000 dòng (dòng cùng số hồ sơ gom một DOCX)
    let mong_hs = mt[4..].iter().filter_map(|r| r.get(cot_hs).cloned()).collect::<std::collections::HashSet<_>>().len();
    let bang = doc_bang::tu_ma_tran(mt, 4).expect("bảng 1000 dòng");
    let m = mau::bien_dich(mau::MAU_CO_SAN[0].1).expect("mẫu có sẵn");
    let rb = khop::tu_khop(&m, &bang.tieu_de);
    let ho_so = kiem_tra::kiem_tra(&m, &bang, &rb).ho_so;
    let so_hs = ho_so.len();
    let ra_ml = ra.join("muc_luc_ra");
    std::fs::create_dir_all(&ra_ml).unwrap();
    let yc = sinh::YeuCau {
        mau: Arc::new(m),
        bang: Arc::new(bang),
        ho_so: Arc::new(ho_so),
        rb,
        thu_muc_ra: ra_ml.clone(),
        mau_ten: ten_file::MAU_MAC_DINH.into(),
        ghi_de: true,
        kem_pdf: false,
    };
    let (tx, _rx) = mpsc::channel();
    let bd = Instant::now();
    let tk = sinh::chay(&yc, &AtomicBool::new(false), &tx);
    let tg = bd.elapsed();

    // Mỗi DOCX phải mở được như zip và có word/document.xml; tên file không trùng
    let mut hop_le = 0usize;
    let mut ten_trung = std::collections::HashSet::new();
    let mut sai = Vec::new();
    for m in std::fs::read_dir(&ra_ml).unwrap().flatten() {
        let ten = m.file_name().to_string_lossy().into_owned();
        ten_trung.insert(ten.clone());
        let b = std::fs::read(m.path()).unwrap();
        match zip::ZipArchive::new(std::io::Cursor::new(&b)) {
            Ok(mut zf) => match zf.by_name("word/document.xml") {
                Ok(mut f) => {
                    let mut xml = String::new();
                    if f.read_to_string(&mut xml).is_ok() && xml.contains("<w:tbl") {
                        hop_le += 1;
                    } else {
                        sai.push(format!("{ten}: document.xml không có bảng"));
                    }
                }
                Err(e) => sai.push(format!("{ten}: thiếu document.xml: {e}")),
            },
            Err(e) => sai.push(format!("{ten}: zip hỏng: {e}")),
        }
    }
    eprintln!(
        "muc_luc: dong_van_ban={SO_DONG} ho_so={so_hs} docx={} docx_hop_le={hop_le} bo_qua={} loi={} thoi_gian={:.1}s",
        tk.docx, tk.bo_qua, tk.loi.len(), tg.as_secs_f64()
    );
    eprintln!("muc_luc: lệch={} {:?}", sai.len(), &sai[..sai.len().min(10)]);
    eprintln!("muc_luc: so_hs_phan_biet={mong_hs} (cột {cot_hs})");
    assert_eq!(so_hs, mong_hs, "số hồ sơ = số giá trị hồ sơ phân biệt");
    assert_eq!(tk.docx, so_hs, "số DOCX = số hồ sơ");
    assert_eq!(ten_trung.len(), so_hs, "tên DOCX không trùng");
    assert_eq!(hop_le, so_hs, "DOCX mở được");
    assert!(tk.loi.is_empty(), "lỗi sinh: {:?}", &tk.loi[..tk.loi.len().min(5)]);
    assert!(sai.is_empty(), "{:?}", &sai[..sai.len().min(10)]);
}

// ---------------------------------------------------------------- Chức năng 5: ký số lô

/// Khoá phần mềm trong PKI thử, bọc để đưa vào lô (như khoá giả của test lô ký).
struct KhoaPhanMem(SoftwareKey);

impl SigningKey for KhoaPhanMem {
    fn certificate(&self) -> &Cert {
        self.0.certificate()
    }
    fn algorithm(&self) -> SigAlg {
        self.0.algorithm()
    }
    fn sign_digest(&self, d: &[u8; 32]) -> KyResult<Vec<u8>> {
        self.0.sign_digest(d)
    }
    fn provider(&self) -> String {
        "khoá phần mềm (PKI thử)".into()
    }
}

#[test]
#[ignore = "chạy tay: lô 1000 PDF"]
fn ky_so() {
    let (goc, teps) = doc_mau();
    let ra = goc_ra("ky_so");
    let pki = TestPki::new();
    let khoa: Arc<dyn SigningKey> = Arc::new(KhoaPhanMem(pki.software_key()));
    let kt: Arc<KiemTra> = KiemTra::gia(Arc::new(KhoGia::moi(10)));
    kt.mo_app();
    kt.moc().recv_timeout(Duration::from_secs(5)).unwrap();
    let lan = kt.bat_dau(ChucNang::KySo).unwrap();
    let truoc: Vec<Vec<u8>> = teps.iter().map(|t| sha(&t.duong)).collect();

    let files: Vec<PathBuf> = teps.iter().map(|t| t.duong.clone()).collect();
    let cau_hinh = CauHinhKySo { hien_thi: SignatureMode::Hidden, song_song: 4, ..CauHinhKySo::default() };
    let ra_opt = TuyChonRa { che_do: OutputMode::Folder, thu_muc_goc: vec![goc.clone()], thu_muc_dich: Some(ra.clone()), ..Default::default() };
    let yc = YeuCauLo { yeu_cau_tin_cay: false, chu_ky_kiem_token: Duration::from_millis(50), ..YeuCauLo::moi(files, cau_hinh, ra_opt) };
    let con_cam: Arc<dyn Fn() -> bool + Send + Sync> = Arc::new(|| true);
    let lo = chay_nen(yc, khoa, vec![pki.ca.clone()], None, Some(con_cam), kt.clone(), Some(lan));

    let bd = Instant::now();
    let (mut ra_xong, mut loi_file) = (Vec::new(), Vec::new());
    let tk = loop {
        match lo.nhan.recv_timeout(Duration::from_secs(900)) {
            Ok(SuKienKy::Xong { ra: duong, .. }) => ra_xong.push(duong),
            Ok(SuKienKy::Loi { i, chu, chua_ky, .. }) => loi_file.push((i, chu, chua_ky)),
            Ok(SuKienKy::KetThuc(t)) => break t,
            Ok(_) => {}
            Err(e) => panic!("lô không kết thúc: {e}"),
        }
    };
    let tg = bd.elapsed();

    // Mẫu chữ ký: xác minh các file đã ký (cách không nhắm vào thu hồi mạng)
    // Chữ ký khoá PKI thử: chuỗi không về root thật nên verdict UntrustedSigner là đúng; chữ ký sai / bị sửa thì fail
    let buoc = (ra_xong.len() / 5).max(1);
    let mut xac_minh = Vec::new();
    let mut chu_ky_hong = Vec::new();
    for duong in ra_xong.iter().step_by(buoc).take(5) {
        let b = std::fs::read(duong).unwrap();
        let r = verify_pdf(&b, VerifyOptions::default()).expect("xác minh");
        xac_minh.push(format!("{:?}", r.verdict));
        if !matches!(r.verdict, Verdict::ValidTrusted | Verdict::RevocationUnknown | Verdict::UntrustedSigner) {
            chu_ky_hong.push(format!("{}: {:?} {:?}", duong.display(), r.verdict, r.reason));
        }
    }
    let sau: Vec<Vec<u8>> = teps.iter().map(|t| sha(&t.duong)).collect();
    let goc_doi = truoc.iter().zip(&sau).filter(|(a, b)| a != b).count();
    let loi_ngoai_du_kien = loi_file.iter().filter(|(i, _, chua)| !teps[*i].loi_du_kien() || *chua).count();
    eprintln!(
        "ky_so: tong={} ok={} loi={} chua_ky={} ra_xong={} thoi_gian={:.1}s xac_minh={xac_minh:?} file_goc_doi={goc_doi} loi_ngoai_du_kien={loi_ngoai_du_kien} loi_ly_do={:?}",
        tk.tong, tk.ok, tk.loi, tk.chua_ky, ra_xong.len(), tg.as_secs_f64(), loi_file.iter().take(5).map(|x| &x.1).collect::<Vec<_>>()
    );
    assert!(chu_ky_hong.is_empty(), "chữ ký sai: {chu_ky_hong:?}");
    assert_eq!(goc_doi, 0, "file gốc bị thay đổi");
    assert_eq!(tk.chua_ky, 0, "không được có file chưa ký");
    assert_eq!(tk.ok, SO_FILE - teps.iter().filter(|t| t.loi_du_kien()).count(), "số file ký xong");
    assert_eq!(loi_ngoai_du_kien, 0, "lỗi ngoài dự kiến");
}

// ---------------------------------------------------------------- Chức năng 6: bóc tách (mô hình giả trong bộ nhớ)

/// Mô hình đọc giả: trang đầu trả JSON trường đầu, trang cuối trả người ký; đếm số lần gọi.
struct MoHinhGia {
    so_lan: std::sync::atomic::AtomicUsize,
}

const TRANG_DAU: &str = r#"{"loai_van_ban": "Loại văn bản: Báo cáo", "so_ky_hieu": "Số 36/BC-NTTS", "ngay_thang": "6 tháng 4 năm 2015", "tac_gia": "Chi cục A", "trich_yeu": "Kết quả thực hiện", "nguoi_ky": ""}"#;
const TRANG_CUOI: &str = r#"{"loai_van_ban": "", "so_ky_hieu": "", "ngay_thang": "", "tac_gia": "", "trich_yeu": "", "nguoi_ky": "NGUYỄN VĂN A"}"#;

impl MoHinhDoc for MoHinhGia {
    fn doc(&self, cau_lenh: &str, jpeg: &[u8]) -> Result<String, LoiDoc> {
        assert_eq!(&jpeg[..2], [0xFF, 0xD8], "ảnh trang phải là JPEG");
        self.so_lan.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        Ok(if cau_lenh.contains("TRANG ĐẦU") { TRANG_DAU.into() } else { format!("```json\n{TRANG_CUOI}\n```") })
    }
}

#[test]
#[ignore = "chạy tay: lô 1000 PDF"]
fn boc_tach() {
    const SO_FILE_BT: usize = 100;
    let (_goc, teps) = doc_mau();
    let _ra = goc_ra("boc_tach");
    let files: Vec<(usize, PathBuf)> = teps.iter().filter(|t| t.loai == "binh_thuong").take(SO_FILE_BT).enumerate().map(|(i, t)| (i, t.duong.clone())).collect();
    let loai = loai_tai_lieu::co_san().into_iter().next().expect("có loại tài liệu");
    let anh = CauHinhAnh::default();
    let mo = MoHinhGia { so_lan: Default::default() };
    let (gui, nhan_su_kien) = mpsc::channel();
    let bd = Instant::now();
    chay_bt::chay_hang(&files, &loai, &anh, &mo, 4, &AtomicBool::new(false), &gui);
    let tg = bd.elapsed();
    drop(gui);
    let mut xong = Vec::new();
    let mut loi = Vec::new();
    for s in nhan_su_kien {
        match s {
            chay_bt::SuKien::Xong(i, kq) => xong.push((i, kq)),
            chay_bt::SuKien::Loi(i, e) => loi.push((i, e)),
            _ => {}
        }
    }
    let so_lan = mo.so_lan.load(std::sync::atomic::Ordering::Relaxed);
    let tho_tong: usize = xong.iter().map(|(_, kq)| kq.tho.len()).sum();
    let mut sai = Vec::new();
    for (i, kq) in &xong {
        let n = teps.iter().filter(|t| t.loai == "binh_thuong").nth(*i).map(|t| t.so_trang()).unwrap();
        if kq.so_trang != n {
            sai.push(format!("file {i}: {} ≠ {n} trang", kq.so_trang));
        }
        // Trang đầu và trang cuối là một trang khi file chỉ có 1 trang: người ký (trang cuối) trống → 5 trường
        let mong_so_co = if n >= 2 { 6 } else { 5 };
        if kq.gia_tri.len() != 6 || kq.so_co() != mong_so_co {
            sai.push(format!("file {i} ({n} trang): trường trích ra {}, cần {mong_so_co}", kq.so_co()));
        }
        let trang_doc: Vec<usize> = kq.tho.iter().map(|t| t.0).collect();
        if trang_doc.first() != Some(&1) || trang_doc.last() != Some(&n) {
            sai.push(format!("file {i}: trang đã đọc {trang_doc:?}, cần đầu 1 và cuối {n}"));
        }
    }
    eprintln!(
        "boc_tach (mô hình giả trong bộ nhớ): file={} xong={} loi={} so_lan_goi={so_lan} tho={tho_tong} thoi_gian={:.1}s loi_ly_do={:?}",
        files.len(), xong.len(), loi.len(), tg.as_secs_f64(), loi.iter().take(3).collect::<Vec<_>>()
    );
    eprintln!("boc_tach: lệch={} {:?}", sai.len(), &sai[..sai.len().min(10)]);
    assert_eq!(xong.len(), files.len(), "mọi file phải đọc xong");
    assert!(loi.is_empty(), "lỗi đọc: {loi:?}");
    assert_eq!(so_lan, tho_tong, "số lần gọi mô hình khớp số trang đã đọc");
    assert!(sai.is_empty(), "{:?}", &sai[..sai.len().min(10)]);
}

// ---------------------------------------------------------------- Chức năng 7: Scan Canon (máy quét giả trong lõi)

/// Lô quét nhiều lần nạp: máy quét giả ghi JPEG vào thư mục lô, sự kiện đọc lại qua giao thức của tiến trình con,
/// rồi xuất PDF theo lần nạp bằng đường xuất của lô (cấp / hoàn lượt license).
#[test]
#[ignore = "chạy tay: lô 1000 PDF"]
fn quet_canon() {
    use crate::chuc_nang::scan_canon::core::{
        gia::{self, ThamSoGia},
        giao_thuc,
        ho_so::{ChiaFile, HoSoQuet},
        lo::{Lo, LoaiMay, TrangLo},
        may_quet::{Mat, Mau, SuKienQuet},
        xuat,
    };
    use crate::chung::license::{ChucNang, LanChay, QuyetDinh, TrangThaiLan};

    const SO_NAP: u32 = 3;
    const TRANG_MOI_NAP: u32 = 40;
    let ra = goc_ra("quet_canon");
    let ho = HoSoQuet { thu_muc_dich: ra.join("pdf").display().to_string(), chia: ChiaFile::MoiLanNap, tien_to: "scan".into(), dpi: 150, ..HoSoQuet::mac_dinh() };
    let mut lo = Lo::moi_trong(&ra, ho.clone()).expect("tạo lô");
    let dung = AtomicBool::new(false);

    let bd = Instant::now();
    let mut so_quet = 0u32;
    for lan in 1..=SO_NAP {
        let ts = ThamSoGia {
            so_trang: TRANG_MOI_NAP,
            nap_chong_o: None,
            thu_muc: lo.thu_muc.clone(),
            so_dau: (lan - 1) * TRANG_MOI_NAP + 1,
            dpi: 150,
            mau: Mau::Mau,
            mat: Mat::MotMat,
            jpeg_q: 80,
            tre_ms: 0,
        };
        let mut dong: Vec<u8> = Vec::new();
        gia::chay(&ts, &mut dong, &dung).expect("máy quét giả");
        for d in String::from_utf8(dong).expect("UTF-8").lines() {
            match giao_thuc::giai_ma(d) {
                Some(SuKienQuet::Trang { duong_dan, mat, .. }) => {
                    let ten = duong_dan.file_name().expect("tên ảnh").to_string_lossy().into_owned();
                    lo.them_trang(TrangLo::moi(ten, mat, LoaiMay::NoiDung, lan));
                    so_quet += 1;
                }
                Some(SuKienQuet::Xong) => {}
                _ => panic!("sự kiện máy quét không mong đợi"),
            }
        }
    }
    let tg_quet = bd.elapsed();

    let cap = || -> Result<LanChay, QuyetDinh> { Ok(LanChay { ma: "lo-1000".into(), cn: ChucNang::ScanCanon, luc: String::new(), trang_thai: TrangThaiLan::DatCho }) };
    let bd = Instant::now();
    let kq = xuat::xuat_lo(&lo, &ho, &cap, &|_: &LanChay, _: bool| {}, &dung, &|_| {});
    let tg_xuat = bd.elapsed();
    let het_lo = xuat::ap_ket_qua_vao_lo(&mut lo, &kq).expect("áp kết quả vào lô");

    // Mỗi lần nạp ra đúng một PDF, mọi trang A4 ở 150 dpi (≈ 595×842 pt)
    let mut pdf: Vec<PathBuf> = std::fs::read_dir(ra.join("pdf")).map(|d| d.flatten().map(|e| e.path()).collect()).unwrap_or_default();
    pdf.sort();
    let mut trang_pdf = 0usize;
    let mut sai = Vec::new();
    for p in &pdf {
        let doc = mupdf::pdf::PdfDocument::open(p.to_str().unwrap()).unwrap();
        let n = doc.page_count().unwrap() as usize;
        trang_pdf += n;
        if n != TRANG_MOI_NAP as usize {
            sai.push(format!("{}: {n} trang ≠ {TRANG_MOI_NAP}", p.display()));
        }
        for k in 0..n as i32 {
            let b = doc.load_page(k).unwrap().bounds().unwrap();
            let (w, h) = (b.x1 - b.x0, b.y1 - b.y0);
            if (w - 595.0).abs() > 2.0 || (h - 842.0).abs() > 2.0 {
                sai.push(format!("{} trang {k}: khổ {w}×{h} pt", p.display()));
                break;
            }
        }
    }
    let ten_lo_con = lo.trang.len();
    eprintln!(
        "quet_canon: nap={SO_NAP} quet={so_quet} pdf={} trang_pdf={trang_pdf} thoi_gian_quet={:.2}s thoi_gian_xuat={:.2}s xong_het={} loi={:?} tep_da_xuat={} het_lo={het_lo} trang_con_trong_lo={ten_lo_con} lệch={sai:?}",
        pdf.len(), tg_quet.as_secs_f64(), tg_xuat.as_secs_f64(), kq.xong_het, kq.loi, kq.tep_da_xuat.len()
    );
    assert_eq!(so_quet, SO_NAP * TRANG_MOI_NAP, "số trang quét");
    assert!(kq.loi.is_none() && kq.xong_het && kq.dung_vi.is_none(), "xuất lỗi: {:?}", kq.loi);
    assert!(het_lo && !lo.thu_muc.exists(), "xuất xong hết thì thư mục lô tạm phải bị xoá");
    assert_eq!(pdf.len(), SO_NAP as usize, "mỗi lần nạp một PDF");
    assert_eq!(trang_pdf, (SO_NAP * TRANG_MOI_NAP) as usize, "tổng trang PDF");
    assert!(sai.is_empty(), "{sai:?}");
}
