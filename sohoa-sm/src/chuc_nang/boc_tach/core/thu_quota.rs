//! Chạy tay (bị `#[ignore]`): đo tốc độ và ngưỡng quota của Gemini trên Vertex AI bằng service account.
//!
//! - Phần chạy thật: bóc tách cả thư mục PDF theo một loại tài liệu bằng đúng lõi của app (`doc_file`), ghi Excel.
//! - Phần dò quota: nhiều luồng gọi liên tục cùng 1 trang trong 60 giây, đếm yêu cầu thành công / 429 theo từng giây.
//!
//! Gọi qua endpoint tương thích OpenAI của Vertex (`…/endpoints/openapi`, token OAuth của service account); không in khoá
//! hay token ra màn hình.
//!
//! ```text
//! DEMA4_SA=<file khoá service account> DEMA4_PDF=<thư mục PDF> DEMA4_RA=<file .xlsx> \
//!   [DEMA4_MODEL=gemini-2.5-flash] [DEMA4_LOAI="Văn bản hành chính"] [DEMA4_LUONG=16] [DEMA4_DO=64] [DEMA4_VUNG=global] \
//!   cargo test --release -- --ignored --nocapture thu_quota
//! ```

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::chay::{doc_file, KetQua};
use super::excel::{self, DongExcel};
use super::mo_hinh::{KetNoi, LoiDoc, MoHinhDoc, NhaCungCap};

const PHAM_VI: &str = "https://www.googleapis.com/auth/cloud-platform";

/// Kết nối đếm từng yêu cầu: thời điểm, thành công / 429 / lỗi khác. Không tự hạ nhịp (để thấy ngưỡng quota thật).
struct DemGoi {
    kn: KetNoi,
    goc: Instant,
    /// (mili-giây từ lúc bắt đầu, 0 = ok, 1 = 429, 2 = lỗi khác)
    nhat_ky: Mutex<Vec<(u64, u8)>>,
}

impl DemGoi {
    fn ghi(&self, kq: &Result<String, LoiDoc>) {
        let loai = match kq {
            Ok(_) => 0,
            Err(LoiDoc::QuaTai { .. }) => 1,
            Err(_) => 2,
        };
        self.nhat_ky.lock().unwrap().push((self.goc.elapsed().as_millis() as u64, loai));
    }
}

impl MoHinhDoc for DemGoi {
    // Nhịp gửi như app: trần `DEMA4_NHIP` yêu cầu / phút, gặp 429 thì kết nối tự hạ
    fn doc(&self, cau_lenh: &str, jpeg: &[u8]) -> Result<String, LoiDoc> {
        let kq = self.kn.doc(cau_lenh, jpeg);
        self.ghi(&kq);
        kq
    }

    fn doc_url(&self, cau_lenh: &str, url: &str) -> Result<String, LoiDoc> {
        let kq = self.kn.doc_url(cau_lenh, url);
        self.ghi(&kq);
        kq
    }

    fn nhan_pdf(&self) -> bool {
        self.kn.nhan_pdf()
    }

    fn chi_anh(&self) -> bool {
        self.kn.chi_anh()
    }

    fn doc_pdf(&self, cau_lenh: &str, pdf: &[u8]) -> Result<String, LoiDoc> {
        let kq = self.kn.doc_pdf(cau_lenh, pdf);
        self.ghi(&kq);
        kq
    }
}

fn bien(ten: &str, mac_dinh: &str) -> String {
    std::env::var(ten).unwrap_or_else(|_| mac_dinh.to_string())
}

/// Số yêu cầu thành công nhiều nhất trong một khung 60 giây bất kỳ.
fn dinh_60s(ok_ms: &[u64]) -> usize {
    let mut d = 0;
    let mut j = 0;
    for i in 0..ok_ms.len() {
        while ok_ms[i] - ok_ms[j] >= 60_000 {
            j += 1;
        }
        d = d.max(i - j + 1);
    }
    d
}

fn tom_tat(ten: &str, nk: &[(u64, u8)], tong_s: f64) {
    let mut ok: Vec<u64> = nk.iter().filter(|x| x.1 == 0).map(|x| x.0).collect();
    ok.sort_unstable();
    let n429 = nk.iter().filter(|x| x.1 == 1).count();
    let loi = nk.iter().filter(|x| x.1 == 2).count();
    let dau_429 = nk.iter().filter(|x| x.1 == 1).map(|x| x.0).min();
    println!("== {ten} ==");
    println!("  yêu cầu gửi: {} · thành công: {} · 429: {n429} · lỗi khác: {loi}", nk.len(), ok.len());
    println!("  thời gian: {tong_s:.1} s · trung bình {:.1} yêu cầu thành công / phút", ok.len() as f64 / tong_s * 60.0);
    println!("  đỉnh trong 1 khung 60 s: {} yêu cầu thành công", dinh_60s(&ok));
    match dau_429 {
        Some(t) => {
            let truoc = ok.iter().filter(|x| **x <= t).count();
            println!("  429 đầu tiên ở giây {:.1}, sau {truoc} yêu cầu thành công", t as f64 / 1000.0);
        }
        None => println!("  không gặp 429"),
    }
}

/// Kết nối đúng như app dựng cho Gemini xác thực bằng file JSON (Vertex gốc, token service account).
fn ket_noi(sa: &str, model: &str, vung: &str) -> KetNoi {
    let mut kn = KetNoi::moi(NhaCungCap::Gemini, "", "", model).vertex();
    kn.file_khoa = sa.to_string();
    kn.vung = if vung == "global" { String::new() } else { vung.to_string() };
    kn.cho_toi_da = Duration::from_secs(180);
    // Như mặc định Nâng cao của app (8192); Gemini 2.5 tính cả token suy nghĩ vào giới hạn này
    kn.max_tokens = bien("DEMA4_MAX_TOKENS", "8192").parse().unwrap();
    kn.nhip = Arc::new(super::mo_hinh::NhipGoi::moi(bien("DEMA4_NHIP", "2000").parse().unwrap()));
    kn
}

/// URL public của các PDF dưới `gs://bucket/tiền-tố` (liệt kê bằng API JSON của Cloud Storage, token service account).
fn liet_ke_gcs(sa: &str, gs: &str) -> Vec<PathBuf> {
    let (bucket, tien_to) = gs.trim_start_matches("gs://").split_once('/').unwrap_or((gs.trim_start_matches("gs://"), ""));
    let (token, _) = super::sheet::token_sa(sa, PHAM_VI).expect("không lấy được token service account");
    let mut ra = Vec::new();
    let mut trang: Option<String> = None;
    loop {
        let mut url = url::Url::parse(&format!("https://storage.googleapis.com/storage/v1/b/{bucket}/o")).unwrap();
        url.query_pairs_mut().append_pair("prefix", tien_to).append_pair("maxResults", "1000");
        if let Some(t) = &trang {
            url.query_pairs_mut().append_pair("pageToken", t);
        }
        let v: serde_json::Value = serde_json::from_str(&ureq::get(url.as_str()).header("Authorization", &format!("Bearer {token}")).call().unwrap().body_mut().read_to_string().unwrap()).unwrap();
        for it in v["items"].as_array().into_iter().flatten() {
            let ten = it["name"].as_str().unwrap_or("");
            if ten.to_lowercase().ends_with(".pdf") {
                let mut u = url::Url::parse(crate::chung::luu_tru_s3::luu_tru::GCS_ENDPOINT).unwrap();
                u.path_segments_mut().unwrap().pop_if_empty().push(bucket).extend(ten.split('/'));
                ra.push(PathBuf::from(u.to_string()));
            }
        }
        match v["nextPageToken"].as_str() {
            Some(t) => trang = Some(t.to_string()),
            None => break,
        }
    }
    ra
}

/// Gửi lô Vertex cho các file trên bucket, hỏi trạng thái mỗi 30 giây tới khi xong, nhận kết quả, ghi Excel.
fn chay_lo(sa: &str, model: &str, vung: &str, nguon: &str, ds: &[PathBuf], loai: &super::loai_tai_lieu::LoaiTaiLieu, anh: &super::anh::CauHinhAnh) {
    let bucket = nguon.trim_start_matches("gs://").split('/').next().unwrap().to_string();
    let cfg = super::lo_vertex::CauHinhLo { file_khoa: sa.into(), bucket, vung: if vung == "global" { String::new() } else { vung.into() } };
    let kn = ket_noi(sa, model, vung);
    let files: Vec<(usize, PathBuf)> = ds.iter().cloned().enumerate().collect();
    let bat_dau = Instant::now();
    let mut lo = super::lo_vertex::gui(&cfg, &kn, &files, loai, anh, 8, &AtomicBool::new(false), &|_| {}).expect("gửi lô lỗi");
    println!("  đã gửi lô: {} yêu cầu sau {:.1} s · job {}", lo.so_yeu_cau, bat_dau.elapsed().as_secs_f64(), lo.job.rsplit('/').next().unwrap_or_default());
    loop {
        std::thread::sleep(Duration::from_secs(30));
        match super::lo_vertex::trang_thai(sa, &lo) {
            Ok((t, loi)) => {
                if t != lo.trang_thai {
                    println!("  {:>6.0} s: {t}{}", bat_dau.elapsed().as_secs_f64(), loi.map(|e| format!(" ({e})")).unwrap_or_default());
                }
                lo.trang_thai = t;
            }
            Err(e) => println!("  hỏi trạng thái lỗi: {e}"),
        }
        if lo.xong() || lo.hong() || bat_dau.elapsed() > Duration::from_secs(6 * 3600) {
            break;
        }
    }
    let tong_s = bat_dau.elapsed().as_secs_f64();
    assert!(lo.xong(), "lô không xong: {}", lo.trang_thai);
    let kq = super::lo_vertex::nhan(sa, &lo).expect("nhận lô lỗi");
    let ts = super::lo_vertex::TraSan::moi(kq, Arc::new(super::mo_hinh::DemToken::default()));
    let mut token = (0u64, 0u64);
    let dong: Vec<DongExcel> = ds
        .iter()
        .map(|p| {
            let ten_file = p.to_string_lossy().rsplit('/').next().unwrap_or_default().to_string();
            match doc_file(p, loai, anh, &ts, &AtomicBool::new(false)) {
                Ok(k) => {
                    token.0 += k.token.0;
                    token.1 += k.token.1;
                    DongExcel { ten_file, ho_so: String::new(), so_trang: k.so_trang, gia_tri: k.gia_tri, loi: None, diem: vec![] }
                }
                Err(e) => DongExcel { ten_file, ho_so: String::new(), so_trang: 0, gia_tri: vec![String::new(); loai.truong.len()], loi: Some(format!("{e:?}")), diem: vec![] },
            }
        })
        .collect();
    let so_ok = dong.iter().filter(|d| d.loi.is_none()).count();
    let f = excel::ghi(&PathBuf::from(bien("DEMA4_RA", "/tmp/ket_qua_lo.xlsx")), loai, &dong).expect("không ghi được Excel");
    println!("== Lô ==\n  thời gian: {tong_s:.1} s (gửi → nhận) · file đọc được: {so_ok}/{} · token vào {} · ra {}", dong.len(), token.0, token.1);
    println!("  Excel: {}", f.display());
}

#[test]
#[ignore]
fn thu_quota() {
    let sa = bien("DEMA4_SA", "");
    let nguon = bien("DEMA4_PDF", "");
    // Chế độ: anh (JPEG từng trang, mặc định) · pdf (PDF các trang cần đọc gửi kèm) · nguồn gs://… thì đọc thẳng URL
    let che_do = bien("DEMA4_CHE_DO", "anh");
    assert!(!sa.is_empty() && !nguon.is_empty(), "cần DEMA4_SA và DEMA4_PDF");
    let model = bien("DEMA4_MODEL", "gemini-2.5-flash");
    let vung = bien("DEMA4_VUNG", "global");
    let ten_loai = bien("DEMA4_LOAI", "Văn bản hành chính");
    let luong: usize = bien("DEMA4_LUONG", "16").parse().unwrap();
    let do_luong: usize = bien("DEMA4_DO", "0").parse().unwrap();
    // `DEMA4_FILE_LOAI` = file loại tài liệu (cùng dạng `loai_tai_lieu.json` của app); không có → loại có sẵn
    let ds_loai = match std::env::var("DEMA4_FILE_LOAI") {
        Ok(f) => super::loai_tai_lieu::doc(std::path::Path::new(&f)),
        Err(_) => super::loai_tai_lieu::co_san(),
    };
    let loai = ds_loai.into_iter().find(|l| l.ten == ten_loai).expect("không có loại tài liệu này");
    // Ảnh / PDF như Nâng cao của đầu vào trong app (ảnh mặc định 300 DPI, cạnh 4961, JPEG 90); `DEMA4_TRANG` = chip trang
    let nc = super::profile::NangCaoNguon { gui_anh: che_do == "anh", trang: bien("DEMA4_TRANG", ""), ..Default::default() };
    let anh = nc.anh();
    let lo = bien("DEMA4_LO", "0") == "1";
    let mut ds: Vec<PathBuf> = if nguon.starts_with("gs://") {
        liet_ke_gcs(&sa, &nguon)
    } else if nguon.ends_with(".txt") {
        // File liệt kê URL PDF public (mỗi dòng 1 URL), giữ thứ tự trong file
        std::fs::read_to_string(&nguon).unwrap().lines().map(str::trim).filter(|l| !l.is_empty()).map(PathBuf::from).collect()
    } else {
        std::fs::read_dir(&nguon).unwrap().filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf"))).collect()
    };
    // Danh sách URL giữ thứ tự trong file
    ds.sort_by_key(|p| {
        if nguon.ends_with(".txt") {
            return (0, String::new());
        }
        // 610.2 trước 610.10
        let t = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        (t.rsplit('.').next().and_then(|s| s.parse::<u64>().ok()).unwrap_or(u64::MAX), t)
    });
    let che_do = if lo { "theo lô (Vertex batch, gs://)" } else if nguon.starts_with("gs://") { "đọc thẳng GCS (gs://, cả file 1 yêu cầu)" } else if che_do == "pdf" { "PDF gửi kèm" } else { "ảnh JPEG từng trang" };
    println!("model {model} · vùng {vung} · loại {ten_loai} · {} file · {luong} luồng · {che_do} · trang \"{}\"", ds.len(), anh.trang);
    if lo {
        chay_lo(&sa, &model, &vung, &nguon, &ds, &loai, &anh);
        return;
    }

    // ----- Phần chạy thật -----
    let dem = Arc::new(DemGoi { kn: ket_noi(&sa, &model, &vung), goc: Instant::now(), nhat_ky: Mutex::new(Vec::new()) });
    let ket_qua: Arc<Mutex<Vec<Option<Result<KetQua, LoiDoc>>>>> = Arc::new(Mutex::new((0..ds.len()).map(|_| None).collect()));
    let ke_tiep = Arc::new(AtomicUsize::new(0));
    let ds = Arc::new(ds);
    let dung = Arc::new(AtomicBool::new(false));
    let bat_dau = Instant::now();
    let tay: Vec<_> = (0..luong)
        .map(|_| {
            let (dem, ket_qua, ke_tiep, ds, dung, loai, anh) = (dem.clone(), ket_qua.clone(), ke_tiep.clone(), ds.clone(), dung.clone(), loai.clone(), anh.clone());
            std::thread::spawn(move || loop {
                let i = ke_tiep.fetch_add(1, Ordering::Relaxed);
                if i >= ds.len() {
                    break;
                }
                let kq = doc_file(&ds[i], &loai, &anh, &*dem, &dung);
                if let Err(e) = &kq {
                    println!("  lỗi {}: {e:?}", ds[i].display());
                }
                ket_qua.lock().unwrap()[i] = Some(kq);
            })
        })
        .collect();
    for t in tay {
        t.join().unwrap();
    }
    let tong_s = bat_dau.elapsed().as_secs_f64();
    let kq = std::mem::take(&mut *ket_qua.lock().unwrap());
    let mut token = (0u64, 0u64);
    let dong: Vec<DongExcel> = ds
        .iter()
        .zip(kq)
        .map(|(p, k)| {
            // Nguồn URL: giữ cả URL (cột "Đường dẫn" của bảng mẫu) vì tên file trùng nhau giữa các thư mục
            let ten_file = match super::chay::la_url(p) {
                Some(u) => u.to_string(),
                None => p.to_string_lossy().rsplit('/').next().unwrap_or_default().to_string(),
            };
            match k {
                Some(Ok(k)) => {
                    token.0 += k.token.0;
                    token.1 += k.token.1;
                    DongExcel { ten_file, ho_so: String::new(), so_trang: k.so_trang, gia_tri: k.gia_tri, loi: None, diem: vec![] }
                }
                Some(Err(e)) => DongExcel { ten_file, ho_so: String::new(), so_trang: 0, gia_tri: vec![String::new(); loai.truong.len()], loi: Some(format!("{e:?}")), diem: vec![] },
                None => DongExcel { ten_file, ho_so: String::new(), so_trang: 0, gia_tri: vec![String::new(); loai.truong.len()], loi: Some("chưa chạy".into()), diem: vec![] },
            }
        })
        .collect();
    let so_ok = dong.iter().filter(|d| d.loi.is_none()).count();
    let ra = PathBuf::from(bien("DEMA4_RA", "/tmp/ket_qua_boc_tach.xlsx"));
    let f = excel::ghi(&ra, &loai, &dong).expect("không ghi được Excel");
    tom_tat("Chạy thật", &dem.nhat_ky.lock().unwrap(), tong_s);
    println!("  file đọc được: {so_ok}/{} · {:.1} s / file (đồng hồ thật, {luong} luồng) · token vào {} · ra {}", dong.len(), tong_s / dong.len() as f64, token.0, token.1);
    println!("  Excel: {}", f.display());

    // ----- Phần dò quota: `DEMA4_DO` luồng gọi liên tục 60 giây cùng 1 trang -----
    if do_luong == 0 || nguon.starts_with("gs://") {
        return;
    }
    let doc = mupdf::Document::open(ds[0].to_string_lossy().as_ref()).unwrap();
    let jpeg = Arc::new(super::anh::jpeg_trang(&doc, 1, &anh).unwrap());
    let cl = Arc::new(super::cau_lenh::cau_lenh(&loai, 1, 1));
    let dem = Arc::new(DemGoi { kn: ket_noi(&sa, &model, &vung), goc: Instant::now(), nhat_ky: Mutex::new(Vec::new()) });
    let het = Instant::now() + Duration::from_secs(60);
    let dang_bay = Arc::new(AtomicU64::new(0));
    let tay: Vec<_> = (0..do_luong)
        .map(|_| {
            let (dem, jpeg, cl, dang_bay) = (dem.clone(), jpeg.clone(), cl.clone(), dang_bay.clone());
            std::thread::spawn(move || {
                while Instant::now() < het {
                    dang_bay.fetch_add(1, Ordering::Relaxed);
                    let _ = dem.doc(&cl, &jpeg);
                    dang_bay.fetch_sub(1, Ordering::Relaxed);
                }
            })
        })
        .collect();
    for t in tay {
        t.join().unwrap();
    }
    let nk = dem.nhat_ky.lock().unwrap().clone();
    tom_tat(&format!("Dò quota: {do_luong} luồng gọi liên tục"), &nk, dem.goc.elapsed().as_secs_f64());
    // Theo từng 10 giây: ok / 429
    for k in 0..7u64 {
        let o = nk.iter().filter(|x| x.0 / 10_000 == k && x.1 == 0).count();
        let q = nk.iter().filter(|x| x.0 / 10_000 == k && x.1 == 1).count();
        println!("  giây {:>2}–{:>2}: ok {o:>4} · 429 {q:>4}", k * 10, k * 10 + 10);
    }
}
