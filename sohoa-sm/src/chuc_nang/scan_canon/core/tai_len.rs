//! Tải các PDF đã ghi ở máy lên MinIO / S3 / GCS ở luồng nền, báo tiến độ từng file và gom file lỗi để "Thử lại tải
//! lên". File trên máy không bao giờ bị xoá hay đổi: tải lỗi chỉ để lại danh sách file chưa lên.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::time::Duration;

use super::s3::{KhachS3, SO_LAN_TOI_DA};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TienDoTaiLen {
    pub xong: usize,
    pub tong: usize,
    /// Tên file đang tải.
    pub dang_gui: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct KetQuaTaiLen {
    pub da_len: Vec<PathBuf>,
    /// (file, lý do) của từng file lỗi.
    pub that_bai: Vec<(PathBuf, String)>,
    /// Người dùng bấm Dừng: các file còn lại chưa được thử, nằm trong `chua_thu`.
    pub bi_dung: bool,
    pub chua_thu: Vec<PathBuf>,
}

impl KetQuaTaiLen {
    /// Các file cần tải lại nếu bấm "Thử lại tải lên": file lỗi và file chưa thử.
    pub fn can_tai_lai(&self) -> Vec<PathBuf> {
        self.that_bai.iter().map(|(p, _)| p.clone()).chain(self.chua_thu.iter().cloned()).collect()
    }

    pub fn tron_ven(&self) -> bool {
        self.that_bai.is_empty() && self.chua_thu.is_empty()
    }
}

pub enum SuKienTaiLen {
    TienDo(TienDoTaiLen),
    Xong(KetQuaTaiLen),
}

pub struct TaiLenNen {
    pub nhan: Receiver<SuKienTaiLen>,
    dung: Arc<AtomicBool>,
}

impl TaiLenNen {
    pub fn huy(&self) {
        self.dung.store(true, Ordering::Relaxed);
    }
}

/// Tải tuần tự `tep` lên; mỗi file thử tối đa `SO_LAN_TOI_DA` lần với lỗi tạm thời. Lỗi một file không chặn các file
/// sau, trừ lỗi dùng chung cho cả đích (sai khoá, không có bucket…) thì dừng sớm: các file còn lại vào `chua_thu` để
/// khỏi nhận N lần cùng một lỗi.
pub fn tai_len(khach: &KhachS3, tep: &[PathBuf], nghi: Duration, dung: &AtomicBool, bao: &dyn Fn(TienDoTaiLen)) -> KetQuaTaiLen {
    let mut kq = KetQuaTaiLen::default();
    let tong = tep.len();
    for (i, p) in tep.iter().enumerate() {
        if dung.load(Ordering::Relaxed) {
            kq.bi_dung = true;
            kq.chua_thu = tep[i..].to_vec();
            return kq;
        }
        bao(TienDoTaiLen { xong: kq.da_len.len() + kq.that_bai.len(), tong, dang_gui: p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default() });
        match khach.tai_tep(p, SO_LAN_TOI_DA, nghi) {
            Ok(_) => kq.da_len.push(p.clone()),
            Err(e) => {
                let dung_chung = matches!(e, super::s3::LoiS3::SaiKhoa | super::s3::LoiS3::TuChoi | super::s3::LoiS3::KhongCoBucket | super::s3::LoiS3::SaiVung | super::s3::LoiS3::CauHinh(_));
                kq.that_bai.push((p.clone(), e.chu()));
                if dung_chung {
                    kq.chua_thu = tep[i + 1..].to_vec();
                    return kq;
                }
            }
        }
    }
    bao(TienDoTaiLen { xong: tong, tong, dang_gui: String::new() });
    kq
}

/// Chạy `tai_len` ở luồng nền; `danh_thuc` gọi sau mỗi sự kiện (vd `ctx.request_repaint()`).
pub fn tai_len_nen(khach: KhachS3, tep: Vec<PathBuf>, nghi: Duration, danh_thuc: Arc<dyn Fn() + Send + Sync>) -> TaiLenNen {
    let (gui, nhan) = channel();
    let dung = Arc::new(AtomicBool::new(false));
    let dung2 = dung.clone();
    let gui2 = gui.clone();
    let danh_thuc2 = danh_thuc.clone();
    let tao = std::thread::Builder::new().name("scan-canon-tai-len".into()).spawn(move || {
        let bao = |t: TienDoTaiLen| {
            let _ = gui2.send(SuKienTaiLen::TienDo(t));
            danh_thuc2();
        };
        let kq = tai_len(&khach, &tep, nghi, &dung2, &bao);
        let _ = gui2.send(SuKienTaiLen::Xong(kq));
        danh_thuc2();
    });
    if let Err(e) = tao {
        let _ = gui.send(SuKienTaiLen::Xong(KetQuaTaiLen { that_bai: vec![(PathBuf::new(), format!("không tạo được luồng tải lên: {e}"))], ..Default::default() }));
        danh_thuc();
    }
    TaiLenNen { nhan, dung }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use zeroize::Zeroizing;

    use super::*;
    use crate::chuc_nang::scan_canon::core::luu_tru::{DichMay, KhoaTruyCap, LoaiLuuTru};
    use crate::chuc_nang::scan_canon::core::s3::may_chu_gia::MayChuGia;

    fn khach(m: &MayChuGia) -> KhachS3 {
        let d = DichMay { endpoint: m.dia_chi(), bucket: "kho".into(), ..DichMay::mac_dinh(LoaiLuuTru::MinIo) };
        KhachS3::tu_cau_hinh(LoaiLuuTru::MinIo, &d, &KhoaTruyCap { access: "a".into(), bi_mat: Zeroizing::new("b".into()) }, false).unwrap()
    }

    fn cac_tep(ten: &str, n: usize) -> Vec<PathBuf> {
        let d = std::env::temp_dir().join(format!("dema4_sc_tai_len_{ten}_{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        (1..=n)
            .map(|i| {
                let p = d.join(format!("scan_{i:04}.pdf"));
                std::fs::write(&p, format!("pdf {i}")).unwrap();
                p
            })
            .collect()
    }

    fn chay(k: &KhachS3, tep: &[PathBuf]) -> (KetQuaTaiLen, Vec<TienDoTaiLen>) {
        let ds = Mutex::new(Vec::new());
        let kq = tai_len(k, tep, Duration::from_millis(1), &AtomicBool::new(false), &|t| ds.lock().unwrap().push(t));
        (kq, ds.into_inner().unwrap())
    }

    #[test]
    fn tai_het_va_bao_tien_do_tung_file() {
        let m = MayChuGia::chay(Arc::new(|_, _| (200, String::new())));
        let tep = cac_tep("het", 3);
        let (kq, tien_do) = chay(&khach(&m), &tep);
        assert!(kq.tron_ven() && kq.da_len == tep);
        assert_eq!(m.so_yeu_cau(), 3);
        assert_eq!(tien_do.iter().map(|t| t.xong).collect::<Vec<_>>(), [0, 1, 2, 3]);
        assert_eq!(tien_do[1].dang_gui, "scan_0002.pdf");
        assert!(tien_do.iter().all(|t| t.tong == 3));
    }

    #[test]
    fn mot_file_loi_tam_thoi_van_tai_tiep_file_sau_va_cho_thu_lai_rieng_file_loi() {
        // File thứ hai luôn 500 (ba lần), các file khác 200
        let m = MayChuGia::chay(Arc::new(|y, _| (if y.duong_dan.ends_with("scan_0002.pdf") { 500 } else { 200 }, String::new())));
        let tep = cac_tep("tam", 3);
        let (kq, _) = chay(&khach(&m), &tep);
        assert_eq!(kq.da_len, [tep[0].clone(), tep[2].clone()]);
        assert_eq!(kq.that_bai.len(), 1);
        assert_eq!(kq.that_bai[0].0, tep[1]);
        assert!(kq.that_bai[0].1.contains("500"));
        assert_eq!(kq.can_tai_lai(), [tep[1].clone()]);
        assert!(!kq.tron_ven());
        // Máy chủ khoẻ lại: thử lại chỉ file lỗi
        let m2 = MayChuGia::chay(Arc::new(|_, _| (200, String::new())));
        let (kq2, _) = chay(&khach(&m2), &kq.can_tai_lai());
        assert!(kq2.tron_ven() && kq2.da_len == [tep[1].clone()]);
        assert_eq!(m2.so_yeu_cau(), 1);
    }

    #[test]
    fn sai_khoa_403_dung_som_khong_gui_cac_file_con_lai() {
        let m = MayChuGia::chay(Arc::new(|_, _| (403, "<Error><Code>SignatureDoesNotMatch</Code></Error>".into())));
        let tep = cac_tep("khoa", 3);
        let (kq, _) = chay(&khach(&m), &tep);
        assert_eq!(m.so_yeu_cau(), 1, "một lần thử rồi dừng, không thử lại, không gửi file khác");
        assert_eq!(kq.that_bai.len(), 1);
        assert!(kq.that_bai[0].1.contains("khoá"));
        assert_eq!(kq.chua_thu, tep[1..].to_vec());
        assert_eq!(kq.can_tai_lai(), tep, "thử lại tải đủ ba file");
    }

    #[test]
    fn thieu_bucket_404_bao_ro_ly_do() {
        let m = MayChuGia::chay(Arc::new(|_, _| (404, "<Error><Code>NoSuchBucket</Code></Error>".into())));
        let tep = cac_tep("bucket", 2);
        let (kq, _) = chay(&khach(&m), &tep);
        assert!(kq.that_bai[0].1.contains("bucket"));
        assert_eq!(m.so_yeu_cau(), 1);
    }

    #[test]
    fn bam_dung_giu_file_chua_tai_de_thu_lai() {
        let m = MayChuGia::chay(Arc::new(|_, _| (200, String::new())));
        let tep = cac_tep("dung", 3);
        let dung = AtomicBool::new(false);
        let kq = tai_len(&khach(&m), &tep, Duration::ZERO, &dung, &|t| {
            if t.xong == 0 {
                dung.store(true, Ordering::Relaxed);
            }
        });
        assert!(kq.bi_dung);
        assert_eq!(kq.da_len.len(), 1);
        assert_eq!(kq.chua_thu, tep[1..].to_vec());
    }

    #[test]
    fn chay_nen_gui_su_kien_xong() {
        let m = MayChuGia::chay(Arc::new(|_, _| (200, String::new())));
        let tep = cac_tep("nen", 2);
        let nen = tai_len_nen(khach(&m), tep.clone(), Duration::ZERO, Arc::new(|| {}));
        let kq = loop {
            match nen.nhan.recv_timeout(Duration::from_secs(20)).expect("có sự kiện") {
                SuKienTaiLen::Xong(kq) => break kq,
                SuKienTaiLen::TienDo(_) => {}
            }
        };
        assert!(kq.tron_ven() && kq.da_len == tep);
    }
}
