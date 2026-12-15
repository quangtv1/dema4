//! Nguồn văn bản từ kho S3 (RustFS / MinIO / Amazon S3) hoặc Google Cloud Storage: liệt kê PDF dưới tiền tố, đồng bộ về
//! bộ đệm trên máy (chỉ tải file mới / đổi theo ETag + kích thước) rồi Bóc tách chạy trên bộ đệm như một thư mục máy.
//! Việc tải không tính lượt license. Khoá truy cập chỉ đi vào `KhachS3` (đã lấy từ kho bí mật), không vào log hay lỗi.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::chung::luu_tru_s3::luu_tru::{chuan_hoa_tien_to, url_endpoint, DichMay, LoaiLuuTru};
use crate::chung::luu_tru_s3::s3::{DoiTuong, KhachS3, LoiS3, NGHI_THU_LAI, SO_LAN_TOI_DA};

/// Số file tải đồng thời.
pub const SONG_SONG_TAI: usize = 4;
/// Thư mục con của tiền tố nguồn chứa kết quả đẩy lên; PDF nằm ở đó không phải văn bản nguồn.
pub const THU_MUC_KET_QUA: &str = "ket_qua";

pub use crate::chung::luu_tru_s3::luu_tru::duong_dan_hien;

/// Tên một đoạn đường dẫn dùng được trên mọi hệ điều hành (ký tự cấm của Windows và ký tự điều khiển → `_`).
fn doan_an_toan(s: &str) -> String {
    let t: String = s.trim().chars().map(|c| if c.is_control() || matches!(c, '<' | '>' | ':' | '"' | '|' | '?' | '*' | '\\' | '/') { '_' } else { c }).collect();
    let t = t.trim_end_matches(['.', ' ']).to_string();
    if t.is_empty() { "_".into() } else { t }
}

/// Bộ đệm của một nguồn: `<gốc dữ liệu>/boc_tach/nguon_s3/<máy chủ>/<bucket>/<tiền tố>`.
pub fn thu_muc_bo_dem(goc_du_lieu: &Path, loai: LoaiLuuTru, d: &DichMay) -> PathBuf {
    let may = match loai {
        LoaiLuuTru::Gcs => "storage.googleapis.com".to_string(),
        LoaiLuuTru::S3 => format!("s3.{}.amazonaws.com", d.vung.trim()),
        _ => url_endpoint(&d.endpoint).and_then(|u| u.host_str().map(|h| u.port().map_or(h.to_string(), |p| format!("{h}_{p}")))).unwrap_or_else(|| "may_chu".into()),
    };
    let mut p = goc_du_lieu.join("boc_tach").join("nguon_s3").join(doan_an_toan(&may)).join(doan_an_toan(d.bucket.trim()));
    for doan in chuan_hoa_tien_to(&d.tien_to).split('/').filter(|x| !x.is_empty()) {
        p.push(doan_an_toan(doan));
    }
    p
}

/// Đường dẫn tương đối (dùng `/`) của khoá `khoa` trong bộ đệm; `None` nếu khoá không phải văn bản nguồn hợp lệ:
/// ngoài tiền tố, giống thư mục, có đoạn rỗng / `.` / `..`, hoặc nằm trong thư mục kết quả.
fn duong_tuong_doi(khoa: &str, tien_to: &str) -> Option<String> {
    let rel = khoa.strip_prefix(tien_to)?;
    let doan: Vec<&str> = rel.split('/').collect();
    if doan.iter().any(|d| d.is_empty() || *d == "." || *d == "..") || doan[0] == THU_MUC_KET_QUA && doan.len() > 1 {
        return None;
    }
    Some(doan.iter().map(|d| doan_an_toan(d)).collect::<Vec<_>>().join("/"))
}

/// Đối tượng là PDF nguồn (đuôi `.pdf` không phân biệt hoa thường, có đường dẫn bộ đệm hợp lệ).
fn la_pdf_nguon(d: &DoiTuong, tien_to: &str) -> bool {
    d.khoa.to_lowercase().ends_with(".pdf") && duong_tuong_doi(&d.khoa, tien_to).is_some()
}

/// Liệt kê PDF nguồn dưới tiền tố của `khach`.
pub fn liet_ke_pdf(khach: &KhachS3, nghi: Duration) -> Result<Vec<DoiTuong>, LoiS3> {
    let tien_to = khach.tien_to().to_string();
    khach.liet_ke(SO_LAN_TOI_DA, nghi, &|d| la_pdf_nguon(d, &tien_to))
}

/// Như `liet_ke_pdf`, đếm dần số PDF đã liệt kê vào `dem` (thanh đáy hiện tiến độ với thư mục vài chục nghìn file).
pub fn liet_ke_pdf_dem(khach: &KhachS3, nghi: Duration, dem: &std::sync::atomic::AtomicUsize) -> Result<Vec<DoiTuong>, LoiS3> {
    let tien_to = khach.tien_to().to_string();
    khach.liet_ke(SO_LAN_TOI_DA, nghi, &|d| {
        let co = la_pdf_nguon(d, &tien_to);
        if co {
            dem.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
        co
    })
}

/// Một PDF nguồn đọc thẳng qua URL public (không tải về máy).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TepUrl {
    /// Đường dẫn tương đối dưới tiền tố nguồn (`/`), như tên file trong bộ đệm.
    pub tuong_doi: String,
    /// `https://storage.googleapis.com/<bucket>/<khoá>` (mã hoá từng đoạn).
    pub url: String,
    /// Id nội dung theo ETag + kích thước (đổi nội dung thì đổi id) — không cần tải file.
    pub id: (u64, u64),
}

/// Các PDF nguồn của `ds` (đã liệt kê dưới `tien_to` của `bucket`) thành URL public `goc` (máy chủ GCS), xếp theo tên.
/// Gốc URL công khai (kiểu đường dẫn: `<gốc>/<bucket>/<khoá>`) của bucket public: GCS `storage.googleapis.com`,
/// Amazon S3 `s3.<vùng>.amazonaws.com`, RustFS / MinIO địa chỉ máy chủ đã khai.
pub fn goc_url_cong_khai(loai: crate::chung::luu_tru_s3::luu_tru::LoaiLuuTru, dich: &crate::chung::luu_tru_s3::luu_tru::DichMay) -> String {
    use crate::chung::luu_tru_s3::luu_tru::{LoaiLuuTru, GCS_ENDPOINT};
    match loai {
        LoaiLuuTru::Gcs => GCS_ENDPOINT.to_string(),
        LoaiLuuTru::S3 => format!("https://s3.{}.amazonaws.com", dich.vung.trim()),
        _ => dich.endpoint.trim().trim_end_matches('/').to_string(),
    }
}

pub fn tep_url(ds: &[DoiTuong], goc: &str, bucket: &str, tien_to: &str) -> Vec<TepUrl> {
    let mut v: Vec<TepUrl> = ds
        .iter()
        .filter_map(|d| {
            let tuong_doi = duong_tuong_doi(&d.khoa, tien_to)?;
            let mut u = url::Url::parse(goc).ok()?;
            u.path_segments_mut().ok()?.pop_if_empty().push(bucket.trim()).extend(d.khoa.split('/'));
            Some(TepUrl { tuong_doi, url: u.to_string(), id: (van_tay_etag(&d.etag, d.kich_thuoc), d.kich_thuoc) })
        })
        .collect();
    v.sort_by(|a, b| a.tuong_doi.cmp(&b.tuong_doi));
    v
}

/// Băm FNV-1a của ETag + kích thước.
fn van_tay_etag(etag: &str, kich_thuoc: u64) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &x in kich_thuoc.to_le_bytes().iter().chain(etag.as_bytes()) {
        h = (h ^ x as u64).wrapping_mul(0x100_0000_01b3);
    }
    h
}

/// File đánh dấu ETag + kích thước của bản đã tải: `.<tên>.etag` cạnh file.
fn file_danh_dau(dich: &Path) -> PathBuf {
    let ten = dich.file_name().map_or_else(String::new, |t| t.to_string_lossy().into_owned());
    dich.with_file_name(format!(".{ten}.etag"))
}

fn noi_dung_danh_dau(d: &DoiTuong) -> String {
    format!("{}\n{}", d.etag, d.kich_thuoc)
}

/// Bản trên máy còn khớp đối tượng (cùng ETag + kích thước, file đủ dài) thì khỏi tải lại.
fn con_khop(dich: &Path, d: &DoiTuong) -> bool {
    std::fs::metadata(dich).is_ok_and(|m| m.len() == d.kich_thuoc) && std::fs::read_to_string(file_danh_dau(dich)).is_ok_and(|s| s == noi_dung_danh_dau(d))
}

/// Lỗi chung cả nguồn (sai khoá, không có bucket, mất mạng…): các file còn lại sẽ gặp đúng lỗi này, dừng sớm.
fn loi_chung(e: &LoiS3) -> bool {
    !matches!(e, LoiS3::MayChu(_) | LoiS3::Khac(..) | LoiS3::Tep(_))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TienDoDongBo {
    /// Số file đã thử tải (thành công hoặc lỗi).
    pub xong: usize,
    /// Số file cần tải (không tính file đã khớp).
    pub tong: usize,
    pub ten: String,
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct KetQuaDongBo {
    pub thu_muc: PathBuf,
    /// Tổng PDF nguồn trong bucket dưới tiền tố.
    pub tong_pdf: usize,
    pub da_tai: usize,
    /// Đã có đủ trên máy, không tải lại.
    pub khong_doi: usize,
    /// (tên tương đối, lý do) của từng file tải lỗi.
    pub that_bai: Vec<(String, String)>,
    /// Chưa thử tải vì dừng sớm (Dừng / lỗi chung).
    pub chua_thu: usize,
    pub bi_dung: bool,
    /// Lỗi chung làm dừng sớm.
    pub loi_chung: Option<String>,
}

impl KetQuaDongBo {
    /// Số file nguồn chưa có trên máy sau lượt này.
    pub fn chua_tai(&self) -> usize {
        self.that_bai.len() + self.chua_thu
    }
}

/// Đồng bộ PDF của `khach` về `thu_muc` (bộ đệm): liệt kê, chỉ tải file mới / đổi, `song_song` file một lúc.
/// Lỗi liệt kê trả `Err`; lỗi tải từng file nằm trong kết quả. `dung` bật thì thôi nhận file mới.
pub fn dong_bo(khach: &KhachS3, thu_muc: &Path, song_song: usize, nghi: Duration, dung: &AtomicBool, bao: &(dyn Fn(TienDoDongBo) + Sync)) -> Result<KetQuaDongBo, LoiS3> {
    let ds = liet_ke_pdf(khach, nghi)?;
    let tien_to = khach.tien_to().to_string();
    let mut kq = KetQuaDongBo { thu_muc: thu_muc.to_path_buf(), tong_pdf: ds.len(), ..Default::default() };
    let mut can: Vec<(DoiTuong, String, PathBuf)> = Vec::new();
    for d in ds {
        let Some(rel) = duong_tuong_doi(&d.khoa, &tien_to) else { continue };
        let dich = rel.split('/').fold(thu_muc.to_path_buf(), |p, doan| p.join(doan));
        if con_khop(&dich, &d) {
            kq.khong_doi += 1;
        } else {
            can.push((d, rel, dich));
        }
    }
    let tong = can.len();
    let (tiep, xong, ngat) = (AtomicUsize::new(0), AtomicUsize::new(0), AtomicBool::new(false));
    let (da_tai, that_bai, loi_ch) = (AtomicUsize::new(0), Mutex::new(Vec::<(String, String)>::new()), Mutex::new(None::<String>));
    std::thread::scope(|s| {
        for _ in 0..song_song.clamp(1, tong.max(1)) {
            s.spawn(|| loop {
                if dung.load(Ordering::Relaxed) || ngat.load(Ordering::Relaxed) {
                    return;
                }
                let i = tiep.fetch_add(1, Ordering::SeqCst);
                let Some((d, rel, dich)) = can.get(i) else { return };
                // Bản cũ không còn khớp: bỏ dấu cũ trước để tải dở không được coi là bản đủ
                let _ = std::fs::remove_file(file_danh_dau(dich));
                let kq_tai = khach.tai_ve(&d.khoa, dich, SO_LAN_TOI_DA, nghi).and_then(|_| {
                    std::fs::write(file_danh_dau(dich), noi_dung_danh_dau(d)).map_err(|e| LoiS3::Tep(e.to_string()))
                });
                match kq_tai {
                    Ok(()) => {
                        da_tai.fetch_add(1, Ordering::SeqCst);
                    }
                    Err(e) => {
                        that_bai.lock().unwrap_or_else(|p| p.into_inner()).push((rel.clone(), e.chu()));
                        if loi_chung(&e) {
                            loi_ch.lock().unwrap_or_else(|p| p.into_inner()).get_or_insert_with(|| e.chu());
                            ngat.store(true, Ordering::SeqCst);
                        }
                    }
                }
                bao(TienDoDongBo { xong: xong.fetch_add(1, Ordering::SeqCst) + 1, tong, ten: rel.clone() });
            });
        }
    });
    kq.da_tai = da_tai.load(Ordering::SeqCst);
    kq.that_bai = that_bai.into_inner().unwrap_or_else(|p| p.into_inner());
    kq.that_bai.sort();
    kq.loi_chung = loi_ch.into_inner().unwrap_or_else(|p| p.into_inner());
    kq.bi_dung = dung.load(Ordering::Relaxed);
    // File chưa được thử = tổng cần tải - số đã thử; một file lỗi chung đã nằm trong `that_bai`
    kq.chua_thu = tong.saturating_sub(kq.da_tai + kq.that_bai.len());
    Ok(kq)
}

pub enum SuKienDongBo {
    TienDo(TienDoDongBo),
    Xong(Result<KetQuaDongBo, LoiS3>),
}

/// Đồng bộ chạy ở luồng nền: nhận sự kiện qua `nhan`, `huy()` để dừng.
pub struct DongBoNen {
    pub nhan: Receiver<SuKienDongBo>,
    dung: Arc<AtomicBool>,
}

impl DongBoNen {
    pub fn huy(&self) {
        self.dung.store(true, Ordering::Relaxed);
    }

    pub fn dang_dung(&self) -> bool {
        self.dung.load(Ordering::Relaxed)
    }
}

/// Chạy `dong_bo` ở luồng nền; `lam_moi` gọi sau mỗi sự kiện (vẽ lại giao diện).
pub fn chay_nen(khach: KhachS3, thu_muc: PathBuf, song_song: usize, lam_moi: impl Fn() + Send + Sync + 'static) -> DongBoNen {
    let (gui, nhan) = channel();
    let dung = Arc::new(AtomicBool::new(false));
    let d2 = dung.clone();
    std::thread::spawn(move || {
        let kq = dong_bo(&khach, &thu_muc, song_song, NGHI_THU_LAI, &d2, &|t| {
            let _ = gui.send(SuKienDongBo::TienDo(t));
            lam_moi();
        });
        let _ = gui.send(SuKienDongBo::Xong(kq));
        lam_moi();
    });
    DongBoNen { nhan, dung }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use zeroize::Zeroizing;

    use super::*;
    use crate::chung::luu_tru_s3::luu_tru::KhoaTruyCap;
    use crate::chung::luu_tru_s3::s3::may_chu_gia::{KichBan, MayChuGia, YeuCau};

    const BI_MAT: &str = "SECRET-KHONG-DUOC-LO";

    fn khach(m: &MayChuGia) -> KhachS3 {
        let d = DichMay { endpoint: m.dia_chi(), vung: "us-east-1".into(), bucket: "kho".into(), tien_to: "quet/2026".into() };
        KhachS3::tu_cau_hinh(LoaiLuuTru::MinIo, &d, &KhoaTruyCap { access: "AKIAEXAMPLE".into(), bi_mat: Zeroizing::new(BI_MAT.into()) }, false).unwrap()
    }

    fn thu_muc_thu(ten: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("dema4_nguon_s3_{ten}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// Kho giả: danh sách cố định (khoá, nội dung, etag); GET đối tượng trả nội dung, khoá lạ trả 404.
    fn kho_gia(doi_tuong: Vec<(&'static str, &'static str, &'static str)>) -> Arc<Mutex<Vec<(&'static str, &'static str, &'static str)>>> {
        Arc::new(Mutex::new(doi_tuong))
    }

    fn kich_ban(kho: Arc<Mutex<Vec<(&'static str, &'static str, &'static str)>>>) -> KichBan {
        Arc::new(move |y: &YeuCau, _| {
            let kho = kho.lock().unwrap();
            if y.truy_van.contains("list-type=2") {
                let mut x = String::from("<?xml version=\"1.0\"?><ListBucketResult xmlns=\"http://s3.amazonaws.com/doc/2006-03-01/\"><Name>kho</Name>");
                for (k, nd, e) in kho.iter() {
                    x += &format!("<Contents><Key>{k}</Key><LastModified>2026-12-01T00:00:00.000Z</LastModified><ETag>&quot;{e}&quot;</ETag><Size>{}</Size></Contents>", nd.len());
                }
                x += "<IsTruncated>false</IsTruncated></ListBucketResult>";
                return (200, x);
            }
            let khoa = y.duong_dan.trim_start_matches("/kho/");
            match kho.iter().find(|(k, _, _)| *k == khoa) {
                Some((_, nd, _)) => (200, (*nd).to_string()),
                None => (404, "<Error><Code>NoSuchKey</Code></Error>".into()),
            }
        })
    }

    fn so_lan_tai(m: &MayChuGia) -> usize {
        m.yeu_cau.lock().unwrap().iter().filter(|y| !y.truy_van.contains("list-type=2")).count()
    }

    fn chay(k: &KhachS3, d: &Path) -> KetQuaDongBo {
        dong_bo(k, d, 2, Duration::from_millis(1), &AtomicBool::new(false), &|_| {}).unwrap()
    }

    #[test]
    fn duong_dan_hien_va_bo_dem_theo_loai() {
        let mut d = DichMay { endpoint: "http://10.20.0.50:9000".into(), vung: "us-east-1".into(), bucket: "kho".into(), tien_to: "/quet//2026/".into() };
        assert_eq!(duong_dan_hien(LoaiLuuTru::MinIo, &d), "s3://kho/quet/2026");
        assert_eq!(duong_dan_hien(LoaiLuuTru::Gcs, &DichMay { tien_to: String::new(), ..d.clone() }), "gs://kho");
        let goc = Path::new("/du_lieu");
        assert_eq!(thu_muc_bo_dem(goc, LoaiLuuTru::MinIo, &d), Path::new("/du_lieu/boc_tach/nguon_s3/10.20.0.50_9000/kho/quet/2026"));
        assert_eq!(thu_muc_bo_dem(goc, LoaiLuuTru::Gcs, &d), Path::new("/du_lieu/boc_tach/nguon_s3/storage.googleapis.com/kho/quet/2026"));
        d.vung = "ap-southeast-1".into();
        assert_eq!(thu_muc_bo_dem(goc, LoaiLuuTru::S3, &d), Path::new("/du_lieu/boc_tach/nguon_s3/s3.ap-southeast-1.amazonaws.com/kho/quet/2026"));
    }

    #[test]
    fn khoa_nguy_hiem_hoac_ngoai_nguon_bi_bo() {
        for khoa in ["quet/2026/../x.pdf", "quet/2026/a//b.pdf", "quet/2026/ket_qua/a.pdf", "khac/a.pdf", "quet/2026/thu_muc/", "quet/2026/./a.pdf"] {
            assert!(duong_tuong_doi(khoa, "quet/2026/").is_none(), "{khoa}");
        }
        assert_eq!(duong_tuong_doi("quet/2026/HS 01/a:b.pdf", "quet/2026/").as_deref(), Some("HS 01/a_b.pdf"));
        assert_eq!(duong_tuong_doi("ket_qua", "").as_deref(), Some("ket_qua"));
    }

    #[test]
    fn dong_bo_tai_pdf_ke_ca_thu_muc_con_va_lan_hai_khong_tai_lai() {
        let kho = kho_gia(vec![
            ("quet/2026/a.pdf", "%PDF-a", "e1"),
            ("quet/2026/HS01/b.PDF", "%PDF-bb", "e2"),
            ("quet/2026/ghi_chu.txt", "khong phai pdf", "e3"),
            ("quet/2026/ket_qua/x.pdf", "bo qua", "e4"),
        ]);
        let m = MayChuGia::chay(kich_ban(kho));
        let d = thu_muc_thu("hai_lan");
        let kq = chay(&khach(&m), &d);
        assert_eq!((kq.tong_pdf, kq.da_tai, kq.khong_doi, kq.chua_tai()), (2, 2, 0, 0), "{kq:?}");
        assert_eq!(std::fs::read(d.join("a.pdf")).unwrap(), b"%PDF-a");
        assert_eq!(std::fs::read(d.join("HS01/b.PDF")).unwrap(), b"%PDF-bb");
        assert!(!d.join("ghi_chu.txt").exists() && !d.join("ket_qua").exists());
        assert_eq!(so_lan_tai(&m), 2);
        let kq = chay(&khach(&m), &d);
        assert_eq!((kq.da_tai, kq.khong_doi), (0, 2), "{kq:?}");
        assert_eq!(so_lan_tai(&m), 2, "lần hai không tải lại file không đổi");
        assert!(m.yeu_cau.lock().unwrap().iter().all(|y| !y.truy_van.contains(BI_MAT)));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn doi_etag_hoac_kich_thuoc_thi_tai_lai_dung_file_do() {
        let kho = kho_gia(vec![("quet/2026/a.pdf", "%PDF-a", "e1"), ("quet/2026/b.pdf", "%PDF-b", "e2")]);
        let m = MayChuGia::chay(kich_ban(kho.clone()));
        let d = thu_muc_thu("doi_etag");
        chay(&khach(&m), &d);
        *kho.lock().unwrap() = vec![("quet/2026/a.pdf", "%PDF-a2-dai-hon", "e1x"), ("quet/2026/b.pdf", "%PDF-b", "e2")];
        let kq = chay(&khach(&m), &d);
        assert_eq!((kq.da_tai, kq.khong_doi), (1, 1), "{kq:?}");
        assert_eq!(std::fs::read(d.join("a.pdf")).unwrap(), b"%PDF-a2-dai-hon");
        // Chỉ đổi ETag (cùng kích thước) cũng tải lại
        *kho.lock().unwrap() = vec![("quet/2026/a.pdf", "%PDF-a2-dai-hon", "e1y"), ("quet/2026/b.pdf", "%PDF-b", "e2")];
        assert_eq!(chay(&khach(&m), &d).da_tai, 1);
        // File trên máy bị xoá thì tải lại dù dấu còn
        std::fs::remove_file(d.join("b.pdf")).unwrap();
        assert_eq!(chay(&khach(&m), &d).da_tai, 1);
        assert!(d.join("b.pdf").exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn mot_file_loi_may_chu_khong_chan_cac_file_khac() {
        let kho = kho_gia(vec![("quet/2026/a.pdf", "%PDF-a", "e1"), ("quet/2026/hong.pdf", "%PDF-h", "e2"), ("quet/2026/c.pdf", "%PDF-c", "e3")]);
        let co_ban = kich_ban(kho);
        let m = MayChuGia::chay(Arc::new(move |y, n| if y.duong_dan.ends_with("hong.pdf") { (500, String::new()) } else { co_ban(y, n) }));
        let d = thu_muc_thu("loi_mot_file");
        let kq = chay(&khach(&m), &d);
        assert_eq!((kq.da_tai, kq.that_bai.len(), kq.chua_thu, kq.loi_chung.is_none()), (2, 1, 0, true), "{kq:?}");
        assert_eq!(kq.that_bai[0].0, "hong.pdf");
        assert_eq!(kq.chua_tai(), 1);
        assert!(d.join("a.pdf").exists() && d.join("c.pdf").exists() && !d.join("hong.pdf").exists());
        // Lần sau chỉ tải bù file lỗi
        let dem = so_lan_tai(&m);
        let kq = chay(&khach(&m), &d);
        assert_eq!((kq.khong_doi, kq.that_bai.len()), (2, 1));
        assert_eq!(so_lan_tai(&m) - dem, 3, "file lỗi thử 3 lần, file đủ không tải lại");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn loi_chung_dung_som_va_dem_file_chua_thu() {
        let kho = kho_gia(vec![("quet/2026/a.pdf", "%PDF-a", "e1"), ("quet/2026/b.pdf", "%PDF-b", "e2"), ("quet/2026/c.pdf", "%PDF-c", "e3")]);
        let co_ban = kich_ban(kho);
        let m = MayChuGia::chay(Arc::new(move |y, n| if y.truy_van.contains("list-type=2") { co_ban(y, n) } else { (403, "<Error><Code>AccessDenied</Code></Error>".into()) }));
        let d = thu_muc_thu("loi_chung");
        let kq = dong_bo(&khach(&m), &d, 1, Duration::from_millis(1), &AtomicBool::new(false), &|_| {}).unwrap();
        assert_eq!((kq.da_tai, kq.that_bai.len(), kq.chua_thu), (0, 1, 2), "{kq:?}");
        assert!(kq.loi_chung.as_deref().is_some_and(|c| c.contains("quyền")));
        assert_eq!(kq.chua_tai(), 3);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn loi_liet_ke_tra_loi_de_hieu() {
        let m = MayChuGia::chay(Arc::new(|_, _| (403, "<Error><Code>SignatureDoesNotMatch</Code></Error>".into())));
        let d = thu_muc_thu("loi_liet_ke");
        let e = dong_bo(&khach(&m), &d, 1, Duration::from_millis(1), &AtomicBool::new(false), &|_| {}).unwrap_err();
        assert_eq!(e, LoiS3::SaiKhoa);
        assert!(!e.chu().contains(BI_MAT));
        assert_eq!(liet_ke_pdf(&khach(&m), Duration::ZERO), Err(LoiS3::SaiKhoa));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn liet_ke_pdf_chi_giu_pdf_nguon_khong_phan_biet_hoa_thuong() {
        let kho = kho_gia(vec![("quet/2026/a.pdf", "%PDF-a", "e1"), ("quet/2026/b.PDF", "%PDF-b", "e2"), ("quet/2026/x.docx", "x", "e3")]);
        let m = MayChuGia::chay(kich_ban(kho));
        assert_eq!(liet_ke_pdf(&khach(&m), Duration::ZERO).map(|v| v.len()), Ok(2));
    }

    #[test]
    fn dung_giua_chung_thi_thoi_nhan_file_moi() {
        let kho = kho_gia(vec![("quet/2026/a.pdf", "%PDF-a", "e1"), ("quet/2026/b.pdf", "%PDF-b", "e2")]);
        let m = MayChuGia::chay(kich_ban(kho));
        let d = thu_muc_thu("dung");
        let dung = AtomicBool::new(true);
        let kq = dong_bo(&khach(&m), &d, 1, Duration::from_millis(1), &dung, &|_| {}).unwrap();
        assert!(kq.bi_dung);
        assert_eq!((kq.da_tai, kq.chua_thu), (0, 2));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn chay_nen_bao_tien_do_roi_ket_qua() {
        let kho = kho_gia(vec![("quet/2026/a.pdf", "%PDF-a", "e1"), ("quet/2026/b.pdf", "%PDF-b", "e2")]);
        let m = MayChuGia::chay(kich_ban(kho));
        let d = thu_muc_thu("nen");
        let nen = chay_nen(khach(&m), d.clone(), 2, || {});
        let (mut tien_do, mut ket_qua) = (0, None);
        while ket_qua.is_none() {
            match nen.nhan.recv_timeout(Duration::from_secs(20)).expect("đồng bộ nền phải báo kết quả") {
                SuKienDongBo::TienDo(t) => {
                    tien_do += 1;
                    assert_eq!(t.tong, 2);
                }
                SuKienDongBo::Xong(kq) => ket_qua = Some(kq),
            }
        }
        assert_eq!(tien_do, 2);
        assert_eq!(ket_qua.unwrap().unwrap().da_tai, 2);
        let _ = std::fs::remove_dir_all(&d);
    }
}
