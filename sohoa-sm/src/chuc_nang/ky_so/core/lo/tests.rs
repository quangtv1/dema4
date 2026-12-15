use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use sha2_011::{Digest, Sha256};
use zeroize::Zeroizing;

use super::chay::{chay_nen, GioLo, LoNen};
use super::duong_ra::{ghi_nguyen_tu, ke_hoach, GiuCho, TuyChonRa, XuLyTrung};
use super::liet_ke::{la_ten_da_ky_cu, liet_ke_pdf};
use super::mo_khoa::{mo_khoa, KhoaCoHan, YeuCauMoKhoa};
use super::{LyDoTamDung, SuKien, TongKet, YeuCauLo};
use crate::chung::license::{ChucNang, KiemTra};
use crate::chung::tram::KhoGia;
use crate::chuc_nang::ky_so::core::cau_hinh::{CauHinhKySo, OutputMode, SignatureMode};
use crate::chuc_nang::ky_so::core::kiem_tra::{verify_pdf, VerifyOptions};
use crate::chuc_nang::ky_so::core::loi_ky::{ErrorCode, LoiKy, Result};
use crate::chuc_nang::ky_so::core::mat_ma::chung_thu::Cert;
use crate::chuc_nang::ky_so::core::mat_ma::khoa::{software::SoftwareKey, SigAlg};
use crate::chuc_nang::ky_so::core::mat_ma::thu_pki::TestPki;
use crate::chuc_nang::ky_so::core::mat_ma::tsa::TsaClient;
use crate::chuc_nang::ky_so::core::nguon_khoa::{CachNhapPin, CertScan, NguonKhoa, SigningKey};
use crate::chuc_nang::ky_so::core::pdf::fixture;
use crate::chuc_nang::ky_so::core::pin::{KhoPin, KhoPinBoNho};

const FIXTURES: [&str; 3] = ["table-xref.pdf", "xref-stream.pdf", "word-hybrid-xref.pdf"];

fn thu_muc(ten: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("dema4_ks_lo_{ten}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn tao_pdf(duong: &Path, mau: usize) {
    std::fs::create_dir_all(duong.parent().unwrap()).unwrap();
    std::fs::write(duong, fixture(FIXTURES[mau % FIXTURES.len()])).unwrap();
}

fn bam(b: &[u8]) -> String {
    Sha256::digest(b).iter().map(|x| format!("{x:02x}")).collect()
}

fn sha(p: &Path) -> String {
    bam(&std::fs::read(p).unwrap())
}

/// Ghi ra thư mục `<nguồn>_DaKySo` (chế độ lõi vẫn hỗ trợ; mặc định mới là cạnh file gốc).
fn ra_thu_muc() -> TuyChonRa {
    TuyChonRa { che_do: OutputMode::Folder, ..TuyChonRa::default() }
}

fn cau_hinh_an() -> CauHinhKySo {
    CauHinhKySo { hien_thi: SignatureMode::Hidden, song_song: 4, ..CauHinhKySo::default() }
}

fn tat_ca_file(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            tat_ca_file(&p, out);
        } else {
            out.push(p);
        }
    }
}

// ---- liệt kê ----

#[test]
fn thu_tu_tu_nhien_bo_ten_cu_va_file_khong_phai_pdf() {
    let d = thu_muc("liet_ke");
    for ten in ["10.pdf", "2.pdf", "1.pdf", "ghi_chu.txt", "a_daky_20250101_120000.pdf", "B.PDF"] {
        std::fs::write(d.join(ten), if ten.ends_with("txt") { b"x".to_vec() } else { fixture(FIXTURES[0]) }).unwrap();
    }
    let ds = liet_ke_pdf(std::slice::from_ref(&d)).unwrap();
    assert_eq!(ds.iter().map(|f| f.ten.as_str()).collect::<Vec<_>>(), ["1.pdf", "2.pdf", "10.pdf", "B.PDF"]);
    assert!(la_ten_da_ky_cu("a_daky_20250101_120000"));
    assert!(!la_ten_da_ky_cu("a_daky_2025"));
    assert!(liet_ke_pdf(&[d.join("khong_co")]).is_err());
}

#[test]
fn thu_muc_duyet_de_quy_bo_thu_muc_ket_qua_va_gop_trung() {
    let d = thu_muc("de_quy");
    let goc = d.join("HoSo");
    tao_pdf(&goc.join("a.pdf"), 0);
    tao_pdf(&goc.join("PhongA").join("b.pdf"), 1);
    tao_pdf(&goc.join("PhongA").join("To 1").join("c.pdf"), 2);
    tao_pdf(&goc.join("Cu_DaKySo").join("x.pdf"), 0);
    let sep = std::path::MAIN_SEPARATOR;
    let ds = liet_ke_pdf(&[goc.clone(), goc.join("a.pdf")]).unwrap();
    assert_eq!(
        ds.iter().map(|f| f.ten.clone()).collect::<Vec<_>>(),
        ["a.pdf".to_owned(), format!("PhongA{sep}b.pdf"), format!("PhongA{sep}To 1{sep}c.pdf")],
        "file trùng chỉ giữ một, thư mục *_DaKySo bị bỏ"
    );
    assert!(ds.iter().all(|f| f.goc.is_some() && f.so_chu_ky == 0 && !f.khong_doc_duoc));
}

// ---- đường ra ----

#[test]
fn thu_muc_ket_qua_song_song_giu_cau_truc_va_khong_ghi_vao_nguon() {
    let d = thu_muc("duong_ra");
    let goc = std::path::absolute(d.join("HoSo")).unwrap();
    let files = [goc.join("a.pdf"), goc.join("PhongA").join("b.pdf")];
    let opt = TuyChonRa { thu_muc_goc: vec![goc.clone()], ..ra_thu_muc() };
    let song_song = d.join("HoSo_DaKySo");
    let kh = ke_hoach(&files, &opt);
    assert_eq!(kh[0].ra, std::path::absolute(&song_song).unwrap().join("a.pdf"));
    assert_eq!(kh[1].ra, std::path::absolute(&song_song).unwrap().join("PhongA").join("b.pdf"));
    // Chọn từng file: thư mục `<thư mục chứa>_DaKySo` cùng cấp.
    let le = ke_hoach(&files[..1], &ra_thu_muc());
    assert_eq!(le[0].ra, goc.parent().unwrap().join("HoSo_DaKySo").join("a.pdf"));
    // Cạnh file gốc: có hậu tố, không trùng tên nguồn.
    let canh = ke_hoach(&files[..1], &TuyChonRa { che_do: OutputMode::Beside, ..TuyChonRa::default() });
    assert_eq!(canh[0].ra, goc.join("a_signed.pdf"));
}

#[test]
fn trung_ten_giu_ca_hai_hoac_ghi_de_va_khong_bao_gio_la_file_nguon() {
    let d = thu_muc("trung_ten");
    let nguon = d.join("src").join("a.pdf");
    tao_pdf(&nguon, 0);
    let files = vec![nguon.clone()];
    let opt = ra_thu_muc();
    let ra = d.join("src_DaKySo").join("a.pdf");
    std::fs::create_dir_all(ra.parent().unwrap()).unwrap();
    std::fs::write(&ra, b"cu").unwrap();
    assert!(ke_hoach(&files, &opt)[0].da_co);
    let giu = GiuCho::moi(&opt, &files);
    let p1 = giu.giu(&nguon).unwrap();
    assert_eq!(p1.file_name().unwrap(), "a (1).pdf");
    // Ký lại cùng file trong lô (sau rút token / ổ đầy): nhận lại đúng tên đã giữ, không thành "a (2).pdf"
    assert_eq!(giu.giu(&nguon).unwrap(), p1, "ký lại cùng file giữ nguyên tên kết quả");
    let de = TuyChonRa { trung: XuLyTrung::GhiDe, ..ra_thu_muc() };
    assert_eq!(GiuCho::moi(&de, &files).giu(&nguon).unwrap(), ra);
    // Chế độ cạnh file: kết quả `a_signed.pdf` trùng một file nguồn khác của lô thì né sang tên khác.
    let khac = d.join("src").join("a_signed.pdf");
    tao_pdf(&khac, 1);
    let canh = TuyChonRa { che_do: OutputMode::Beside, trung: XuLyTrung::GhiDe, ..TuyChonRa::default() };
    let hai = vec![nguon.clone(), khac.clone()];
    let p = GiuCho::moi(&canh, &hai).giu(&nguon).unwrap();
    assert_ne!(p, khac);
    assert_eq!(sha(&khac), bam(&fixture(FIXTURES[1])));
}

#[test]
fn ghi_de_thay_file_goc_bang_ban_da_ky_giu_nguyen_phan_goc_va_khong_de_lai_file_nao_khac() {
    let d = thu_muc("ghi_de");
    let goc = std::path::absolute(d.join("HoSo")).unwrap();
    let files: Vec<PathBuf> = (0..4).map(|i| goc.join(format!("f{i}.pdf"))).collect();
    for (i, p) in files.iter().enumerate() {
        tao_pdf(p, i);
    }
    let truoc: Vec<Vec<u8>> = files.iter().map(|p| std::fs::read(p).unwrap()).collect();
    let ra = TuyChonRa { che_do: OutputMode::Overwrite, thu_muc_goc: vec![goc.clone()], ..TuyChonRa::default() };
    // Kế hoạch: kết quả chính là file nguồn, không coi là trùng tên
    assert!(ke_hoach(&files, &ra).iter().all(|k| k.ra == k.nguon && !k.da_co));
    let bo = Bo::moi();
    let (_kho, kt) = kho_va_license();
    let yc = YeuCauLo { yeu_cau_tin_cay: false, chu_ky_kiem_token: Duration::from_millis(50), ..YeuCauLo::moi(files.clone(), cau_hinh_an(), ra) };
    let lo = khoi_chay(yc, bo.khoa(0, Duration::ZERO), &bo, &kt, None);
    let (su_kien, tk) = doi_ket_thuc(&lo);
    assert_eq!((tk.tong, tk.ok, tk.loi, tk.chua_ky), (4, 4, 0, 0), "{su_kien:?}");
    for (p, cu) in files.iter().zip(&truoc) {
        let moi = std::fs::read(p).unwrap();
        assert!(moi.len() > cu.len() && moi.starts_with(cu), "{}: bản đã ký là file gốc nối thêm chữ ký", p.display());
        assert_eq!(crate::chuc_nang::ky_so::core::pdf::quet_chu_ky::scan(&moi).unwrap().len(), 1);
    }
    let con: Vec<_> = std::fs::read_dir(&goc).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    assert_eq!(con.len(), 4, "không có file tạm hay bản _signed: {con:?}");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn ghi_nguyen_tu_khong_de_lai_file_tam() {
    let d = thu_muc("nguyen_tu");
    let p = d.join("x.pdf");
    ghi_nguyen_tu(&p, b"abc").unwrap();
    ghi_nguyen_tu(&p, b"xyz").unwrap();
    assert_eq!(std::fs::read(&p).unwrap(), b"xyz");
    let mut ds = Vec::new();
    tat_ca_file(&d, &mut ds);
    assert_eq!(ds, [p]);
    assert!(ghi_nguyen_tu(&d.join("khong_co").join("y.pdf"), b"1").is_err());
}

// ---- giờ ký ----

#[test]
fn gio_lo_theo_may_chu_hoac_bao_loi_khi_khong_lay_duoc() {
    let tsa = TsaClient::new("http://127.0.0.1:9/");
    let g = GioLo::chon(Some(&tsa), &|_| Ok(1_000_100), &|| 1_000_000).unwrap();
    assert_eq!((g.co_tsa, g.lech, g.ghi_chu), (true, 100, None));
    let loi = GioLo::chon(Some(&tsa), &|_| Err(LoiKy::new(ErrorCode::TimestampInvalid, "mất mạng.")), &|| 0).unwrap_err();
    assert!(loi.contains("mất mạng") && !loi.contains("mất mạng.)"), "{loi}");
    let khong = GioLo::chon(None, &|_| Ok(0), &|| 0).unwrap();
    assert!(!khong.co_tsa);
    assert!(GioLo::gio_may_tinh(loi).ghi_chu.unwrap().contains("không có dấu thời gian"));
}

// ---- lô ký ----

/// Khoá giả: bọc khoá phần mềm, đếm lệnh ký, giả rút token và giả treo.
struct KhoaGia {
    trong: SoftwareKey,
    cam: Arc<AtomicBool>,
    so_lenh: Arc<AtomicUsize>,
    rut_o_lenh: usize,
    ngu: Duration,
}

impl SigningKey for KhoaGia {
    fn certificate(&self) -> &Cert {
        self.trong.certificate()
    }
    fn algorithm(&self) -> SigAlg {
        self.trong.algorithm()
    }
    fn sign_digest(&self, d: &[u8; 32]) -> Result<Vec<u8>> {
        let n = self.so_lenh.fetch_add(1, Ordering::SeqCst) + 1;
        if n == self.rut_o_lenh {
            self.cam.store(false, Ordering::SeqCst);
        }
        if !self.cam.load(Ordering::SeqCst) {
            return Err(LoiKy::from_code(ErrorCode::TokenRemoved));
        }
        std::thread::sleep(self.ngu);
        self.trong.sign_digest(d)
    }
    fn provider(&self) -> String {
        "khoá giả".into()
    }
}

struct Bo {
    pki: TestPki,
    cam: Arc<AtomicBool>,
    so_lenh: Arc<AtomicUsize>,
}

impl Bo {
    fn moi() -> Self {
        Self { pki: TestPki::new(), cam: Arc::new(AtomicBool::new(true)), so_lenh: Arc::new(AtomicUsize::new(0)) }
    }
    fn khoa(&self, rut_o_lenh: usize, ngu: Duration) -> Arc<dyn SigningKey> {
        Arc::new(KhoaGia { trong: self.pki.software_key(), cam: self.cam.clone(), so_lenh: self.so_lenh.clone(), rut_o_lenh, ngu })
    }
}

fn kho_va_license() -> (Arc<KhoGia>, Arc<KiemTra>) {
    let kho = Arc::new(KhoGia::moi(10));
    let kt = KiemTra::gia(kho.clone());
    kt.mo_app();
    kt.moc().recv_timeout(Duration::from_secs(5)).unwrap();
    (kho, kt)
}

fn yeu_cau(files: Vec<PathBuf>, goc: Option<&Path>) -> YeuCauLo {
    let ra = TuyChonRa { thu_muc_goc: goc.map(|g| vec![g.to_path_buf()]).unwrap_or_default(), ..ra_thu_muc() };
    YeuCauLo {
        yeu_cau_tin_cay: false,
        chu_ky_kiem_token: Duration::from_millis(50),
        ..YeuCauLo::moi(files, cau_hinh_an(), ra)
    }
}

fn khoi_chay(yc: YeuCauLo, khoa: Arc<dyn SigningKey>, bo: &Bo, kt: &Arc<KiemTra>, tsa: Option<TsaClient>) -> LoNen {
    let lan = kt.bat_dau(ChucNang::KySo).unwrap();
    let con_cam = bo.cam.clone();
    chay_nen(yc, khoa, vec![bo.pki.ca.clone()], tsa, Some(Arc::new(move || con_cam.load(Ordering::SeqCst))), kt.clone(), Some(lan))
}

fn doi_ket_thuc(lo: &LoNen) -> (Vec<SuKien>, TongKet) {
    let mut ds = Vec::new();
    loop {
        match lo.nhan.recv_timeout(Duration::from_secs(60)) {
            Ok(SuKien::KetThuc(t)) => return (ds, t),
            Ok(s) => ds.push(s),
            Err(e) => panic!("lô không kết thúc: {e}; {ds:?}"),
        }
    }
}

#[test]
fn lo_50_file_giu_cau_truc_goc_khong_doi_va_tinh_mot_luot() {
    let d = thu_muc("lo50");
    let goc = std::path::absolute(d.join("HoSo")).unwrap();
    let mut nguon = Vec::new();
    for i in 0..50 {
        let p = if i % 3 == 0 { goc.join(format!("f{i:02}.pdf")) } else { goc.join(format!("Phong{}", i % 4)).join(format!("f{i:02}.pdf")) };
        tao_pdf(&p, i);
        nguon.push(p);
    }
    let truoc: Vec<String> = nguon.iter().map(|p| sha(p)).collect();
    let ds = liet_ke_pdf(std::slice::from_ref(&goc)).unwrap();
    assert_eq!(ds.len(), 50);
    let files: Vec<PathBuf> = ds.iter().map(|f| f.duong_dan.clone()).collect();

    let bo = Bo::moi();
    let (kho, kt) = kho_va_license();
    let lo = khoi_chay(yeu_cau(files.clone(), Some(&goc)), bo.khoa(0, Duration::ZERO), &bo, &kt, None);
    let (su_kien, tk) = doi_ket_thuc(&lo);
    assert_eq!((tk.tong, tk.ok, tk.loi, tk.chua_ky), (50, 50, 0, 0), "{su_kien:?}");
    assert!(!tk.co_tsa);
    assert_eq!(tk.thu_muc_ra.as_deref(), Some(d.join("HoSo_DaKySo").as_path()).map(|p| std::path::absolute(p).unwrap()).as_deref());
    assert_eq!(bo.so_lenh.load(Ordering::SeqCst), 50);
    for f in &files {
        let rel = f.strip_prefix(&goc).unwrap();
        let ra = d.join("HoSo_DaKySo").join(rel);
        let r = verify_pdf(&std::fs::read(&ra).unwrap(), VerifyOptions::default()).unwrap();
        assert_eq!(r.signatures.len(), 1, "{}", ra.display());
    }
    assert_eq!(nguon.iter().map(|p| sha(p)).collect::<Vec<_>>(), truoc, "file gốc không đổi");
    let mut moi = Vec::new();
    tat_ca_file(&d.join("HoSo_DaKySo"), &mut moi);
    assert_eq!(moi.len(), 50, "không có file tạm");
    assert!(moi.iter().all(|p| p.extension().unwrap() == "pdf"));
    // Một lô = một lượt license; số đếm gửi trạm không chứa đường dẫn.
    kt.moc().recv_timeout(Duration::from_secs(5)).unwrap();
    assert_eq!(kho.da_dung(), 1);
    assert!(kho.thong_ke_da_gui.lock().unwrap().iter().all(|t| !t.contains("HoSo")));
}

#[test]
fn lo_khong_ra_file_nao_thi_hoan_luot() {
    let d = thu_muc("lo0");
    let hong = d.join("hong.pdf");
    std::fs::write(&hong, b"khong phai pdf").unwrap();
    let bo = Bo::moi();
    let (kho, kt) = kho_va_license();
    let lo = khoi_chay(yeu_cau(vec![hong.clone(), d.join("khong_co.pdf")], None), bo.khoa(0, Duration::ZERO), &bo, &kt, None);
    let (su_kien, tk) = doi_ket_thuc(&lo);
    assert_eq!((tk.ok, tk.loi), (0, 2), "{su_kien:?}");
    kt.moc().recv_timeout(Duration::from_secs(5)).unwrap();
    assert_eq!(kho.da_dung(), 0, "không ra file nào thì không tốn lượt");
    assert_eq!(kt.luot().map(|l| l.0), Some(0));
    let mut ds = Vec::new();
    tat_ca_file(&d, &mut ds);
    assert_eq!(ds.len(), 1, "không tạo thư mục / file kết quả");
}

#[test]
fn dung_giua_chung_khong_con_file_tam_va_bao_chua_ky() {
    let d = thu_muc("dung");
    let goc = std::path::absolute(d.join("HoSo")).unwrap();
    let files: Vec<PathBuf> = (0..30).map(|i| {
        let p = goc.join(format!("f{i:02}.pdf"));
        tao_pdf(&p, i);
        p
    }).collect();
    let bo = Bo::moi();
    let (_kho, kt) = kho_va_license();
    let mut yc = yeu_cau(files, Some(&goc));
    yc.cau_hinh.song_song = 2;
    let lo = khoi_chay(yc, bo.khoa(0, Duration::from_millis(15)), &bo, &kt, None);
    let mut dem = 0;
    let tk = loop {
        match lo.nhan.recv_timeout(Duration::from_secs(30)).unwrap() {
            SuKien::Xong { .. } => {
                dem += 1;
                if dem == 3 {
                    lo.dieu_khien.dung();
                }
            }
            SuKien::KetThuc(t) => break t,
            _ => {}
        }
    };
    assert!(tk.da_dung && tk.ok >= 3 && tk.ok < 30, "{tk:?}");
    assert_eq!(tk.ok + tk.chua_ky + tk.loi, 30);
    assert!(tk.chua_ky > 0);
    let mut moi = Vec::new();
    tat_ca_file(&d.join("HoSo_DaKySo"), &mut moi);
    assert_eq!(moi.len(), tk.ok);
    assert!(moi.iter().all(|p| p.extension().unwrap() == "pdf"), "{moi:?}");
}

#[test]
fn rut_token_tam_dung_trong_vai_giay_cam_lai_tiep_tuc_du_file() {
    let d = thu_muc("rut");
    let goc = std::path::absolute(d.join("HoSo")).unwrap();
    let files: Vec<PathBuf> = (0..20).map(|i| {
        let p = goc.join(format!("f{i:02}.pdf"));
        tao_pdf(&p, i);
        p
    }).collect();
    let bo = Bo::moi();
    let (_kho, kt) = kho_va_license();
    let mut yc = yeu_cau(files, Some(&goc));
    yc.cau_hinh.song_song = 2;
    let lo = khoi_chay(yc, bo.khoa(10, Duration::from_millis(5)), &bo, &kt, None);
    let mut da_tam_dung = None;
    let mut co_loi_file = false;
    let tk = loop {
        match lo.nhan.recv_timeout(Duration::from_secs(30)).unwrap() {
            SuKien::TamDung(ly) if da_tam_dung.is_none() => {
                assert_eq!(ly, LyDoTamDung::RutToken);
                da_tam_dung = Some(Instant::now());
                // Cắm lại rồi tiếp tục.
                bo.cam.store(true, Ordering::SeqCst);
                lo.dieu_khien.tiep_tuc();
            }
            SuKien::Loi { chua_ky: false, .. } => co_loi_file = true,
            SuKien::KetThuc(t) => break t,
            _ => {}
        }
    };
    assert!(da_tam_dung.is_some(), "phải báo tạm dừng khi rút token");
    assert!(!co_loi_file, "file ký dở vì rút token không tính lỗi");
    assert_eq!((tk.ok, tk.loi, tk.chua_ky), (20, 0, 0));
    assert!(!tk.rut_token, "đã cắm lại");
}

#[test]
fn rut_token_roi_dung_bao_chua_ky_va_khong_tinh_loi() {
    let d = thu_muc("rut_dung");
    let goc = std::path::absolute(d.join("HoSo")).unwrap();
    let files: Vec<PathBuf> = (0..12).map(|i| {
        let p = goc.join(format!("f{i:02}.pdf"));
        tao_pdf(&p, i);
        p
    }).collect();
    let bo = Bo::moi();
    let (kho, kt) = kho_va_license();
    let lo = khoi_chay(yeu_cau(files, Some(&goc)), bo.khoa(4, Duration::from_millis(5)), &bo, &kt, None);
    let tk = loop {
        match lo.nhan.recv_timeout(Duration::from_secs(30)).unwrap() {
            SuKien::TamDung(_) => lo.dieu_khien.dung(),
            SuKien::KetThuc(t) => break t,
            _ => {}
        }
    };
    assert!(tk.rut_token && tk.da_dung);
    assert_eq!(tk.loi, 0);
    assert_eq!(tk.ok + tk.chua_ky, 12);
    kt.moc().recv_timeout(Duration::from_secs(5)).unwrap();
    assert_eq!(kho.da_dung(), u32::from(tk.ok > 0));
}

#[test]
fn khoa_treo_het_han_bao_loi_va_lo_khong_treo() {
    let d = thu_muc("treo");
    let goc = std::path::absolute(d.join("HoSo")).unwrap();
    let files: Vec<PathBuf> = (0..6).map(|i| {
        let p = goc.join(format!("f{i}.pdf"));
        tao_pdf(&p, i);
        p
    }).collect();
    let bo = Bo::moi();
    let (kho, kt) = kho_va_license();
    let mut yc = yeu_cau(files, Some(&goc));
    yc.han_ky = Duration::from_millis(200);
    let bat_dau = Instant::now();
    let lo = khoi_chay(yc, bo.khoa(0, Duration::from_secs(8)), &bo, &kt, None);
    let (su_kien, tk) = doi_ket_thuc(&lo);
    assert!(bat_dau.elapsed() < Duration::from_secs(6), "lô không được chờ lệnh treo");
    assert!(tk.da_dung && tk.ok == 0 && tk.loi >= 1, "{tk:?}");
    assert!(su_kien.iter().any(|s| matches!(s, SuKien::Loi { chu, chua_ky: false, .. } if chu.contains("không trả lời"))), "{su_kien:?}");
    kt.moc().recv_timeout(Duration::from_secs(5)).unwrap();
    assert_eq!(kho.da_dung(), 0, "không ra file nào thì không tốn lượt");
}

#[test]
fn khoa_co_han_ky_tuan_tu_va_thay_khoa_xoa_dau_treo() {
    let bo = Bo::moi();
    let treo = KhoaCoHan::moi(bo.khoa(0, Duration::from_secs(3)), Duration::from_millis(100));
    let e = treo.sign_digest(&[1; 32]).unwrap_err();
    assert_eq!(e.code, ErrorCode::SignTimeout);
    let t = Instant::now();
    assert_eq!(treo.sign_digest(&[1; 32]).unwrap_err().code, ErrorCode::SignTimeout);
    assert!(t.elapsed() < Duration::from_millis(50), "đã treo thì báo lỗi ngay");
    treo.thay(bo.khoa(0, Duration::ZERO));
    assert!(treo.sign_digest(&[1; 32]).is_ok());
}

#[test]
fn may_chu_dau_thoi_gian_khong_tra_loi_thi_hoi_truoc_khi_ky() {
    let d = thu_muc("tsa_chet");
    let goc = std::path::absolute(d.join("HoSo")).unwrap();
    let files: Vec<PathBuf> = (0..3).map(|i| {
        let p = goc.join(format!("f{i}.pdf"));
        tao_pdf(&p, i);
        p
    }).collect();
    let bo = Bo::moi();
    let (kho, kt) = kho_va_license();
    let tsa = || Some(TsaClient::new("http://127.0.0.1:9/"));
    // Mặc định: dừng, chưa ký file nào, báo để giao diện hỏi.
    let lo = khoi_chay(yeu_cau(files.clone(), Some(&goc)), bo.khoa(0, Duration::ZERO), &bo, &kt, tsa());
    let (_, tk) = doi_ket_thuc(&lo);
    assert!(tk.can_hoi_khong_tsa && tk.loi_chung.is_some() && tk.ok == 0 && tk.chua_ky == 3, "{tk:?}");
    assert_eq!(bo.so_lenh.load(Ordering::SeqCst), 0);
    assert!(!d.join("HoSo_DaKySo").exists());
    kt.moc().recv_timeout(Duration::from_secs(5)).unwrap();
    assert_eq!(kho.da_dung(), 0);
    // Người dùng đồng ý: ký theo giờ máy tính, không có dấu thời gian, kèm ghi chú.
    let mut yc = yeu_cau(files, Some(&goc));
    yc.cho_phep_khong_tsa = true;
    let lo = khoi_chay(yc, bo.khoa(0, Duration::ZERO), &bo, &kt, tsa());
    let (_, tk) = doi_ket_thuc(&lo);
    assert_eq!((tk.ok, tk.co_tsa), (3, false), "{tk:?}");
    assert!(tk.ghi_chu_gio.unwrap().contains("không có dấu thời gian"));
}

#[test]
fn cau_hinh_hoac_danh_sach_sai_bao_truoc() {
    assert_eq!(YeuCauLo::moi(vec![], cau_hinh_an(), TuyChonRa::default()).kiem_tra().unwrap_err().code, ErrorCode::SignNoPdfFound);
    let sai = CauHinhKySo { hien_thi: SignatureMode::Hidden, anh: "/khong/co/anh.txt".into(), ..CauHinhKySo::default() };
    let mut yc = YeuCauLo::moi(vec![PathBuf::from("a.pdf")], sai, TuyChonRa::default());
    yc.cau_hinh.hien_thi = SignatureMode::Image;
    assert_eq!(yc.kiem_tra().unwrap_err().code, ErrorCode::StampImageInvalid);
}

#[test]
fn chu_ky_hien_thi_co_chu_khi_may_co_font() {
    if !crate::chuc_nang::ky_so::core::pdf::khoi_chu_ky::font_co_tren_may("Times New Roman") {
        eprintln!("bỏ qua: máy không có font Times New Roman");
        return;
    }
    let d = thu_muc("hien_thi");
    let goc = std::path::absolute(d.join("HoSo")).unwrap();
    let p = goc.join("a.pdf");
    tao_pdf(&p, 0);
    let bo = Bo::moi();
    let (_kho, kt) = kho_va_license();
    let mut yc = yeu_cau(vec![p.clone()], Some(&goc));
    yc.cau_hinh.hien_thi = SignatureMode::Text;
    let lo = khoi_chay(yc, bo.khoa(0, Duration::ZERO), &bo, &kt, None);
    let (su_kien, tk) = doi_ket_thuc(&lo);
    assert_eq!(tk.ok, 1, "{su_kien:?}");
    let ra = std::fs::read(d.join("HoSo_DaKySo").join("a.pdf")).unwrap();
    assert!(ra.len() > std::fs::read(&p).unwrap().len());
    let r = verify_pdf(&ra, VerifyOptions::default()).unwrap();
    assert_eq!(r.signatures[0].signed_by.as_deref(), Some("Nguyễn Văn Thử"));
}

// ---- mở khoá và PIN ----

struct NguonGia {
    pki: TestPki,
    cach: CachNhapPin,
    pin_dung: &'static str,
    ky_thu_hong: bool,
    so_lan_mo: AtomicUsize,
}

impl NguonGia {
    fn moi(cach: CachNhapPin) -> Self {
        Self { pki: TestPki::new(), cach, pin_dung: "123456", ky_thu_hong: false, so_lan_mo: AtomicUsize::new(0) }
    }
}

impl NguonKhoa for NguonGia {
    fn liet_ke(&self) -> CertScan {
        CertScan::default()
    }
    fn con_cam(&self, _: &str) -> bool {
        true
    }
    fn cach_nhap_pin(&self, _: &str) -> CachNhapPin {
        self.cach
    }
    fn mo(&self, _: &str, pin: Option<&Zeroizing<String>>) -> Result<Box<dyn SigningKey>> {
        self.so_lan_mo.fetch_add(1, Ordering::SeqCst);
        if let Some(p) = pin {
            if p.as_str() != self.pin_dung {
                return Err(LoiKy::from_code(ErrorCode::PinIncorrect));
            }
        }
        Ok(Box::new(self.pki.software_key()))
    }
    fn kiem_tra_truoc(&self, _: &dyn SigningKey) -> Result<()> {
        if self.ky_thu_hong {
            Err(LoiKy::new(ErrorCode::SignFailed, "ký thử hỏng"))
        } else {
            Ok(())
        }
    }
}

fn pin(s: &str) -> Option<Zeroizing<String>> {
    Some(Zeroizing::new(s.to_owned()))
}

const TP: &str = "AB12CD34";

fn mo(nguon: &NguonGia, kho: &KhoPinBoNho, nho: bool, nhap: Option<&'static str>, da_hoi: &AtomicUsize) -> Result<super::mo_khoa::KhoaDaMo> {
    let hoi = || {
        da_hoi.fetch_add(1, Ordering::SeqCst);
        nhap.and_then(pin)
    };
    mo_khoa(&YeuCauMoKhoa { nguon, kho_pin: kho, thumbprint: TP, nho_pin: nho, hoi_pin: &hoi })
}

#[test]
fn pin_da_luu_dung_thi_khong_hoi() {
    let (nguon, kho, hoi) = (NguonGia::moi(CachNhapPin::App), KhoPinBoNho::default(), AtomicUsize::new(0));
    kho.luu(TP, "123456").unwrap();
    assert!(mo(&nguon, &kho, false, None, &hoi).is_ok());
    assert_eq!(hoi.load(Ordering::SeqCst), 0);
    assert!(kho.co(TP), "PIN đúng vẫn được giữ");
}

#[test]
fn pin_da_luu_sai_bi_xoa_va_khong_tu_thu_lai() {
    let (nguon, kho, hoi) = (NguonGia::moi(CachNhapPin::App), KhoPinBoNho::default(), AtomicUsize::new(0));
    kho.luu(TP, "654321").unwrap();
    let e = mo(&nguon, &kho, true, Some("123456"), &hoi).err().unwrap();
    assert_eq!(e.code, ErrorCode::PinIncorrect);
    assert!(e.message.contains("đã xoá"), "{e}");
    assert!(!kho.co(TP));
    assert_eq!(hoi.load(Ordering::SeqCst), 0, "không tự hỏi / thử lại ngay trong lần này");
    assert_eq!(nguon.so_lan_mo.load(Ordering::SeqCst), 1, "một lần thử duy nhất để khỏi khoá token");
    // Lần sau: không còn PIN lưu nên hỏi người dùng.
    assert!(mo(&nguon, &kho, true, Some("123456"), &hoi).is_ok());
    assert_eq!(hoi.load(Ordering::SeqCst), 1);
}

#[test]
fn pin_nhap_chi_luu_khi_bat_nho_va_ky_thu_dat() {
    let (nguon, kho, hoi) = (NguonGia::moi(CachNhapPin::App), KhoPinBoNho::default(), AtomicUsize::new(0));
    mo(&nguon, &kho, false, Some("123456"), &hoi).unwrap();
    assert!(!kho.co(TP), "tắt Nhớ thì không lưu");
    mo(&nguon, &kho, true, Some("000000"), &hoi).err().unwrap();
    assert!(!kho.co(TP), "PIN sai thì không lưu");
    let hong = NguonGia { ky_thu_hong: true, ..NguonGia::moi(CachNhapPin::App) };
    assert!(mo(&hong, &kho, true, Some("123456"), &hoi).is_err());
    assert!(!kho.co(TP), "ký thử hỏng thì không lưu");
    let r = mo(&nguon, &kho, true, Some("123456"), &hoi).unwrap();
    assert!(r.canh_bao.is_none());
    assert_eq!(kho.doc(TP).as_deref().map(String::as_str), Some("123456"));
}

#[test]
fn pin_huy_hoac_khong_hop_le_khong_mo_khoa() {
    let (nguon, kho, hoi) = (NguonGia::moi(CachNhapPin::App), KhoPinBoNho::default(), AtomicUsize::new(0));
    assert!(mo(&nguon, &kho, true, None, &hoi).is_err());
    assert!(mo(&nguon, &kho, true, Some("12"), &hoi).is_err());
    assert_eq!(nguon.so_lan_mo.load(Ordering::SeqCst), 0, "PIN không hợp lệ không được gửi cho token");
}

#[test]
fn windows_khong_nho_thi_middleware_tu_hoi_pin() {
    let (nguon, kho, hoi) = (NguonGia::moi(CachNhapPin::Middleware), KhoPinBoNho::default(), AtomicUsize::new(0));
    assert!(mo(&nguon, &kho, false, None, &hoi).is_ok());
    assert_eq!(hoi.load(Ordering::SeqCst), 0);
    // Bật Nhớ mà chưa có PIN lưu: app hỏi lần đầu để có PIN mà lưu.
    assert!(mo(&nguon, &kho, true, Some("123456"), &hoi).is_ok());
    assert_eq!(hoi.load(Ordering::SeqCst), 1);
    assert!(kho.co(TP));
}
