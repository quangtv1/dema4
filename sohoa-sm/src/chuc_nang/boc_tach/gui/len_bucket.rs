//! Màn Bóc tách, nguồn Kho S3 / Google Cloud Storage: đưa kết quả (Excel + JSONL) lên `<tiền tố>/ket_qua/` trong bucket.
//! Theo dõi file kết quả trên máy; có thay đổi thì đánh dấu "chưa đồng bộ" cạnh dữ liệu của thư mục, gộp các lần lưu
//! trong một khoảng (mặc định 1 phút) thành một lần tải ở luồng nền. Lỗi / mất mạng không ảnh hưởng kết quả trên máy:
//! cờ còn đó, lần lưu sau hoặc lần mở lại sẽ tải bù.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::time::{Duration, Instant, SystemTime};

use eframe::egui;

use super::ManBocTach;
use crate::chuc_nang::boc_tach::core::{excel, ket_qua_s3, luu, nguon_s3};
use crate::chung::cau_hinh::CauHinhBocTach;
use crate::chung::luu_tru_s3::kho_dang_nhap::{self as kdn, KhoDangNhap};
use crate::chung::luu_tru_s3::luu_tru::DichMay;
use crate::chung::luu_tru_s3::s3::{KhachS3, NGHI_THU_LAI};

/// Gộp các lần lưu trong khoảng này thành một lần tải (cùng nhịp sao lưu Bóc tách).
pub(crate) const KHOANG_GOP: Duration = Duration::from_secs(60);
/// Nhịp xét file kết quả có đổi không.
const NHIP_XET: Duration = Duration::from_secs(2);

/// Trạng thái đẩy kết quả lên bucket của thư mục đang mở.
pub(crate) struct LenBucket {
    /// Thư mục nguồn (bộ đệm) đang theo dõi; đổi thư mục thì làm lại từ đầu.
    thu_muc: String,
    /// Lần đổi đầu tiên chưa được tải lên: cuối khoảng gộp thì tải.
    cho_tu: Option<Instant>,
    /// Tải ngay khi tới lượt (cuối lần chạy), khỏi chờ hết khoảng gộp.
    ngay: bool,
    dang: Option<Receiver<Result<(), String>>>,
    /// Lần tải gần nhất: lúc xong hoặc lý do lỗi.
    ket_qua: Option<Result<chrono::DateTime<chrono::Local>, String>>,
    /// Lúc sửa file JSONL lần cuối đã thấy.
    luc_jsonl: Option<SystemTime>,
    lan_xet: Option<Instant>,
    khoang_gop: Duration,
}

impl Default for LenBucket {
    fn default() -> Self {
        Self { thu_muc: String::new(), cho_tu: None, ngay: false, dang: None, ket_qua: None, luc_jsonl: None, lan_xet: None, khoang_gop: KHOANG_GOP }
    }
}

fn luc_sua(p: &Path) -> Option<SystemTime> {
    std::fs::metadata(p).and_then(|m| m.modified()).ok()
}

impl ManBocTach {
    /// Nguồn kho đang dùng và thư mục đang mở đúng là bộ đệm của nguồn đó (thư mục máy khác thì không đẩy lên bucket).
    /// Trả (kho nhận kết quả, đích đầy đủ, bộ đệm). Đích mặc định là `<tiền tố nguồn>/ket_qua/` cùng bucket với nguồn; người
    /// dùng đã chọn nơi khác (và kho đó còn đăng nhập) thì dùng đúng nơi đó.
    pub(super) fn kho_ket_qua(&self, cfg: &CauHinhBocTach) -> Option<(KhoDangNhap, DichMay, PathBuf)> {
        let (kho, nguon) = self.nguon_dang_dung(cfg)?;
        let dich_nguon = kho.dich_nguon(nguon);
        let bo_dem = nguon_s3::thu_muc_bo_dem(crate::chung::du_lieu_an::goc_du_lieu(), kho.loai, &dich_nguon);
        if self.thu_muc.trim().is_empty() || Path::new(self.thu_muc.trim()) != bo_dem {
            return None;
        }
        let rieng = cfg.noi_ket_qua.as_ref().and_then(|n| cfg.kho.iter().find(|k| k.ma == n.ma_kho).map(|k| (k.clone(), k.dich_nguon(n))));
        let (kho_dich, dich) = rieng.unwrap_or_else(|| (kho.clone(), ket_qua_s3::dich_ket_qua(&dich_nguon)));
        Some((kho_dich, dich, bo_dem))
    }

    /// Đổi nơi đẩy kết quả: đẩy lại ngay kết quả hiện có lên nơi mới.
    pub(crate) fn len_bucket_lai(&mut self) {
        let l = &mut self.len_bucket;
        l.ket_qua = None;
        l.cho_tu = Some(Instant::now());
        l.ngay = true;
    }

    /// Nút "Đổi…" nơi đẩy kết quả cạnh dòng trạng thái đáy (chỉ khi nguồn là kho): menu chọn kho / mặc định. Việc chọn
    /// được xử lý ở `xu_ly_noi_ket_qua`.
    pub(super) fn nut_noi_ket_qua(&mut self, ui: &mut egui::Ui, cfg: &CauHinhBocTach) {
        let Some((kho, dich, _)) = self.kho_ket_qua(cfg) else { return };
        let dich_chu = crate::chung::luu_tru_s3::luu_tru::duong_dan_hien(kho.loai, &dich);
        let r = ui.add_enabled(!self.dang_chay(), egui::Button::new("Đổi…")).on_hover_text(format!("Kết quả đang đẩy lên {} · {dich_chu}. Bấm để chọn kho, bucket, thư mục khác.", kho.ten));
        let bm = self.kho_bi_mat();
        if let Some(l) = crate::giao_dien::kho_dam_may::menu_noi_luu(&r, Some(("Mặc định (cạnh thư mục nguồn)", cfg.noi_ket_qua.is_none())), &cfg.kho, cfg.noi_ket_qua.as_ref().map(|n| n.ma_kho.as_str()), &*bm) {
            self.viec_noi_ket_qua = Some(l);
        }
    }

    /// Có nút "Đổi…" ở dòng đáy không.
    pub(super) fn co_nut_noi_ket_qua(&self, cfg: &CauHinhBocTach) -> bool {
        self.kho_ket_qua(cfg).is_some()
    }

    /// Xử lý việc chọn ở menu "Đổi…". `true` khi cấu hình đổi (cần ghi).
    pub(crate) fn xu_ly_noi_ket_qua(&mut self, cfg: &mut CauHinhBocTach) -> bool {
        use crate::giao_dien::kho_dam_may::{self, LuaChonNoi};
        match self.viec_noi_ket_qua.take() {
            Some(LuaChonNoi::MucDau) => {
                let doi = cfg.noi_ket_qua.take().is_some();
                if doi {
                    self.len_bucket_lai();
                }
                doi
            }
            Some(LuaChonNoi::Kho(ma)) => {
                // Chưa chọn riêng mà chọn đúng kho của nguồn: mở ngay ở thư mục kết quả mặc định
                let vi_tri = match (&cfg.noi_ket_qua, self.kho_ket_qua(cfg)) {
                    (Some(n), _) if n.ma_kho == ma => Some(n.vi_tri()),
                    (None, Some((k, dich, _))) if k.ma == ma => Some(crate::chung::luu_tru_s3::kho_dang_nhap::ViTriKho { bucket: dich.bucket, tien_to: dich.tien_to, vung: dich.vung }),
                    _ => None,
                };
                let bm = self.kho_bi_mat();
                match kho_dam_may::mo_hop_cho_kho(&*bm, &cfg.kho, &ma, vi_tri) {
                    Some(kho_dam_may::HopChoKho::NoiLuu(h)) => self.hop_kho = Some(super::nguon_kho::HopKho::NoiKetQua(h)),
                    Some(kho_dam_may::HopChoKho::KetNoi(h)) => self.hop_kho = Some(super::nguon_kho::HopKho::DangNhap(h)),
                    None => {}
                }
                false
            }
            Some(LuaChonNoi::DangNhap) => {
                self.mo_hop_dang_nhap();
                false
            }
            None => false,
        }
    }

    /// Có kết quả mới: tải lên ngay khi tới lượt thay vì chờ hết khoảng gộp (cuối lần chạy).
    pub(crate) fn len_bucket_ngay(&mut self) {
        self.len_bucket.ngay = true;
    }

    /// Dòng trạng thái cho thanh đáy: (chữ, có phải lỗi). `None` = không dùng kho hoặc chưa có gì để báo.
    pub(crate) fn chu_len_bucket(&self) -> Option<(String, bool)> {
        let l = &self.len_bucket;
        if l.dang.is_some() {
            return Some(("Đang đưa kết quả lên bucket…".into(), false));
        }
        match &l.ket_qua {
            Some(Err(e)) => Some((format!("Chưa lên bucket ({e})"), true)),
            Some(Ok(luc)) if l.cho_tu.is_some() => Some((format!("Đã lên bucket lúc {} · có thay đổi chờ tải", luc.format("%H:%M")), false)),
            Some(Ok(luc)) => Some((format!("Đã lên bucket lúc {}", luc.format("%H:%M")), false)),
            None if l.cho_tu.is_some() => Some(("Kết quả chờ lên bucket".into(), false)),
            None => None,
        }
    }

    /// Mỗi khung hình: phát hiện kết quả đổi, nhận kết quả tải lên, bắt đầu lần tải mới khi tới lượt.
    pub(crate) fn nhan_len_bucket(&mut self, ctx: &egui::Context, cfg: &CauHinhBocTach) {
        let Some((kho, dich, goc)) = self.kho_ket_qua(cfg) else {
            if !self.len_bucket.thu_muc.is_empty() || self.len_bucket.dang.is_some() {
                self.len_bucket = LenBucket { khoang_gop: self.len_bucket.khoang_gop, ..Default::default() };
            }
            return;
        };
        let jsonl = luu::file_jsonl(&goc);
        if self.len_bucket.thu_muc != self.thu_muc {
            // Mở thư mục mới: coi trạng thái hiện có là mốc; còn cờ chưa đồng bộ thì tải bù ngay
            self.len_bucket = LenBucket { thu_muc: self.thu_muc.clone(), luc_jsonl: luc_sua(&jsonl), khoang_gop: self.len_bucket.khoang_gop, ..Default::default() };
            if ket_qua_s3::co_cho(&goc) {
                self.len_bucket.cho_tu = Some(Instant::now());
                self.len_bucket.ngay = true;
            }
        }
        let l = &mut self.len_bucket;
        if let Some(n) = &l.dang {
            match n.try_recv() {
                Ok(kq) => {
                    l.dang = None;
                    l.ket_qua = Some(kq.map(|_| chrono::Local::now()));
                    // Không có thay đổi mới trong lúc tải thì xoá cờ; có lỗi thì cờ ở lại để tải bù
                    if matches!(l.ket_qua, Some(Ok(_))) && l.cho_tu.is_none() {
                        ket_qua_s3::xoa_co_cho(&goc);
                    }
                }
                Err(TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(200)),
                Err(TryRecvError::Disconnected) => {
                    l.dang = None;
                    l.ket_qua = Some(Err("luồng tải lên bị ngắt".into()));
                }
            }
        }
        if l.lan_xet.is_none_or(|t| t.elapsed() >= NHIP_XET) {
            l.lan_xet = Some(Instant::now());
            let moi = luc_sua(&jsonl);
            if moi.is_some() && moi != l.luc_jsonl {
                l.luc_jsonl = moi;
                ket_qua_s3::dat_co_cho(&goc);
                l.cho_tu.get_or_insert_with(Instant::now);
            }
        }
        let Some(tu) = l.cho_tu else { return };
        if l.dang.is_some() {
            return;
        }
        let con = l.khoang_gop.saturating_sub(tu.elapsed());
        if !con.is_zero() && !l.ngay {
            ctx.request_repaint_after(con.min(NHIP_XET));
            return;
        }
        self.bat_dau_len_bucket(ctx, &kho, &dich, &goc, &cfg.thu_muc_excel);
    }

    fn bat_dau_len_bucket(&mut self, ctx: &egui::Context, kho_dn: &KhoDangNhap, dich: &DichMay, goc: &Path, thu_muc_excel: &str) {
        let ten_loai = self.loai_chon().map_or_else(|| "boc_tach".to_string(), |l| l.ten.clone());
        let excel_duong_dan = self.excel.as_ref().and_then(|k| k.as_ref().ok()).filter(|p| p.exists()).cloned().unwrap_or_else(|| excel::duong_dan(goc, thu_muc_excel));
        let tep = ket_qua_s3::tep_can_len(&luu::file_jsonl(goc), &excel_duong_dan, &ten_loai, &crate::chung::license::ma_may());
        let kho = self.kho_bi_mat();
        let khach = match kdn::doc_khoa(&*kho, kho_dn) {
            Some(k) => KhachS3::tu_cau_hinh(kho_dn.loai, dich, &k, false).map_err(|e| e.chu()),
            None => Err("chưa có khoá truy cập của kho".to_string()),
        };
        let l = &mut self.len_bucket;
        l.cho_tu = None;
        l.ngay = false;
        if tep.is_empty() {
            return;
        }
        let khach = match khach {
            Ok(k) => k,
            Err(e) => {
                l.ket_qua = Some(Err(e));
                return;
            }
        };
        let (gui, nhan) = channel();
        l.dang = Some(nhan);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let kq = ket_qua_s3::day_len(&khach, &tep, NGHI_THU_LAI).map(|_| ()).map_err(|e| e.chu());
            let _ = gui.send(kq);
            ctx.request_repaint();
        });
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::super::nguon_kho::thu::*;
    use super::*;
    use crate::chuc_nang::boc_tach::core::luu::{ghi_them, BanGhi};
    use crate::chung::luu_tru_s3::s3::may_chu_gia::{KichBan, MayChuGia};

    /// Máy chủ giả ghi nhận PUT; `hong` > 0 thì N yêu cầu PUT đầu trả 503.
    fn may_chu_ghi(hong: usize) -> (MayChuGia, Arc<Mutex<usize>>) {
        let da_loi = Arc::new(Mutex::new(0usize));
        let d2 = da_loi.clone();
        let kich_ban: KichBan = Arc::new(move |_, _| {
            let mut n = d2.lock().unwrap();
            if *n < hong {
                *n += 1;
                (503, String::new())
            } else {
                (200, String::new())
            }
        });
        (MayChuGia::chay(kich_ban), da_loi)
    }

    fn man_mo_bo_dem(m: &MayChuGia) -> (ManBocTach, CauHinhBocTach, PathBuf) {
        let cfg = cau_hinh(m);
        let goc = bo_dem(&cfg, &nguon("boc"));
        std::fs::create_dir_all(&goc).unwrap();
        let mut man = man_nguon_kho("boc");
        man.thu_muc = goc.display().to_string();
        man.len_bucket.khoang_gop = Duration::ZERO;
        (man, cfg, goc)
    }

    fn ghi_ket_qua(goc: &Path, file: &str) {
        let b = BanGhi { file: file.into(), loai: "Văn bản hành chính".into(), so_trang: 1, gia_tri: Default::default(), loi: None, sua: vec![], canh_bao: None, giay: 0.0, tho: vec![], luc: 1, id: None };
        ghi_them(&luu::file_jsonl(goc), &b).unwrap();
    }

    /// Chạy khung hình cho tới khi không còn lần tải nào đang chờ / chạy.
    fn chay_het(man: &mut ManBocTach, ctx: &egui::Context, cfg: &CauHinhBocTach) {
        let t = Instant::now();
        loop {
            man.len_bucket.lan_xet = None;
            man.nhan_len_bucket(ctx, cfg);
            if man.len_bucket.dang.is_none() && man.len_bucket.cho_tu.is_none() {
                return;
            }
            assert!(t.elapsed() < Duration::from_secs(20), "quá thời gian chờ");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn don(goc: &Path) {
        let _ = std::fs::remove_dir_all(goc);
        let _ = std::fs::remove_dir_all(crate::chung::du_lieu_an::thu_muc_an(goc));
    }

    #[test]
    fn luu_ket_qua_thi_len_dung_khoa_ket_qua_voi_ma_may_va_bao_gio_len() {
        let (m, _) = may_chu_ghi(0);
        let (mut man, cfg, goc) = man_mo_bo_dem(&m);
        let ctx = egui::Context::default();
        man.nhan_len_bucket(&ctx, &cfg);
        assert!(man.chu_len_bucket().is_none(), "mới mở, chưa có thay đổi: chưa báo gì");
        ghi_ket_qua(&goc, "a.pdf");
        std::fs::write(excel::duong_dan(&goc, ""), b"XLSX").unwrap();
        chay_het(&mut man, &ctx, &cfg);
        let g = m.yeu_cau.lock().unwrap();
        let ds: Vec<&str> = g.iter().filter(|y| y.phuong_thuc == "PUT").map(|y| y.duong_dan.as_str()).collect();
        let ma = crate::chung::license::ma_may();
        assert_eq!(ds.len(), 2, "{ds:?}");
        assert!(ds.iter().all(|d| d.starts_with("/kho/boc/ket_qua/") && d.contains(&format!("__{ma}."))), "{ds:?}");
        assert!(ds.iter().any(|d| d.ends_with(".jsonl")) && ds.iter().any(|d| d.ends_with(".xlsx")));
        drop(g);
        let (chu, loi) = man.chu_len_bucket().unwrap();
        assert!(chu.starts_with("Đã lên bucket lúc ") && !loi, "{chu}");
        assert!(!ket_qua_s3::co_cho(&goc), "tải xong thì xoá cờ chưa đồng bộ");
        don(&goc);
    }

    #[test]
    fn nhieu_lan_luu_trong_khoang_gop_chi_tai_mot_lan() {
        let (m, _) = may_chu_ghi(0);
        let (mut man, cfg, goc) = man_mo_bo_dem(&m);
        man.len_bucket.khoang_gop = Duration::from_secs(3600);
        let ctx = egui::Context::default();
        man.nhan_len_bucket(&ctx, &cfg);
        for f in ["a.pdf", "b.pdf", "c.pdf"] {
            ghi_ket_qua(&goc, f);
            man.len_bucket.lan_xet = None;
            man.nhan_len_bucket(&ctx, &cfg);
            // mtime có thể trùng nhau giữa các lần ghi nhanh; cờ phải đã được đặt từ lần đổi đầu tiên
        }
        assert_eq!(m.so_yeu_cau(), 0, "còn trong khoảng gộp: chưa tải");
        assert!(ket_qua_s3::co_cho(&goc), "đã đánh dấu chưa đồng bộ");
        assert_eq!(man.chu_len_bucket().unwrap().0, "Kết quả chờ lên bucket");
        // Hết khoảng gộp (hoặc cuối lần chạy): một lần tải duy nhất
        man.len_bucket.khoang_gop = Duration::ZERO;
        chay_het(&mut man, &ctx, &cfg);
        assert_eq!(m.so_yeu_cau(), 1, "ba lần lưu gộp thành một lần tải (chỉ có JSONL)");
        don(&goc);
    }

    #[test]
    fn loi_may_chu_giu_co_roi_tai_bu_khi_mo_lai_ket_qua_tren_may_nguyen_ven() {
        // 3 lần PUT đầu lỗi = đúng số lần thử của file đầu tiên
        let (m, _) = may_chu_ghi(3);
        let (mut man, cfg, goc) = man_mo_bo_dem(&m);
        let ctx = egui::Context::default();
        man.nhan_len_bucket(&ctx, &cfg);
        ghi_ket_qua(&goc, "a.pdf");
        let truoc = std::fs::read(luu::file_jsonl(&goc)).unwrap();
        chay_het(&mut man, &ctx, &cfg);
        let (chu, loi) = man.chu_len_bucket().unwrap();
        assert!(loi && chu.starts_with("Chưa lên bucket (") && chu.contains("503"), "{chu}");
        assert!(!chu.contains("SECRET-KHONG-DUOC-LO"));
        assert!(ket_qua_s3::co_cho(&goc), "lỗi thì giữ cờ chưa đồng bộ");
        assert_eq!(std::fs::read(luu::file_jsonl(&goc)).unwrap(), truoc, "kết quả trên máy không bị ảnh hưởng");
        assert_eq!(m.so_yeu_cau(), 3);
        // Không tự thử lại liên tục: chưa có thay đổi mới thì không gọi mạng thêm
        chay_het(&mut man, &ctx, &cfg);
        assert_eq!(m.so_yeu_cau(), 3);
        // Mở lại thư mục (phiên mới) khi mạng đã ổn: cờ còn thì tải bù ngay
        let mut man2 = man_nguon_kho("boc");
        man2.thu_muc = goc.display().to_string();
        chay_het(&mut man2, &ctx, &cfg);
        assert_eq!(m.so_yeu_cau(), 4, "tải bù khi mở lại");
        assert!(!ket_qua_s3::co_cho(&goc));
        assert!(man2.chu_len_bucket().unwrap().0.starts_with("Đã lên bucket lúc "));
        don(&goc);
    }

    #[test]
    fn thu_muc_may_thuong_hoac_nguon_may_tinh_khong_day_len_bucket() {
        let (m, _) = may_chu_ghi(0);
        let (mut man, cfg, goc) = man_mo_bo_dem(&m);
        let ctx = egui::Context::default();
        ghi_ket_qua(&goc, "a.pdf");
        let nguon_kho = man.nguon.take();
        chay_het(&mut man, &ctx, &cfg);
        assert_eq!(m.so_yeu_cau(), 0, "nguồn Máy tính");
        man.nguon = nguon_kho;
        man.thu_muc = std::env::temp_dir().display().to_string();
        man.nhan_len_bucket(&ctx, &cfg);
        assert_eq!(m.so_yeu_cau(), 0, "thư mục không phải bộ đệm của kho");
        assert!(man.chu_len_bucket().is_none());
        don(&goc);
    }

    fn put_den(m: &MayChuGia) -> Vec<String> {
        m.yeu_cau.lock().unwrap().iter().filter(|y| y.phuong_thuc == "PUT").map(|y| y.duong_dan.clone()).collect()
    }

    #[test]
    fn doi_noi_day_ket_qua_len_dung_kho_bucket_thu_muc_da_chon_va_ve_mac_dinh_thi_tro_lai() {
        use crate::chung::luu_tru_s3::bi_mat::{luu_truy_cap_ma, KhoBoNho};
        use crate::chung::luu_tru_s3::kho_dang_nhap::NguonKho;
        use crate::chung::luu_tru_s3::luu_tru::LoaiLuuTru;
        use crate::giao_dien::kho_dam_may::LuaChonNoi;
        let (m, _) = may_chu_ghi(0);
        let (m2, _) = may_chu_ghi(0);
        let (mut man, mut cfg, goc) = man_mo_bo_dem(&m);
        cfg.kho.push(KhoDangNhap { ma: "k2".into(), ten: "Kho kết quả".into(), loai: LoaiLuuTru::MinIo, dia_chi: m2.dia_chi(), khong_liet_ke_bucket: false, lan_cuoi: None, goi_y_khoa: String::new() });
        let bm = Arc::new(KhoBoNho::default());
        for ma in ["k1", "k2"] {
            luu_truy_cap_ma(&*bm, ma, "AKIAEXAMPLE", "SECRET-KHONG-DUOC-LO").unwrap();
        }
        man.dat_kho_bi_mat(bm);
        let ctx = egui::Context::default();
        man.nhan_len_bucket(&ctx, &cfg);
        assert!(man.co_nut_noi_ket_qua(&cfg), "nguồn kho + bộ đệm: có nút Đổi…");
        ghi_ket_qua(&goc, "a.pdf");
        chay_het(&mut man, &ctx, &cfg);
        assert_eq!(put_den(&m), [format!("/kho/boc/ket_qua/boc_tach__{}.jsonl", crate::chung::license::ma_may())], "mặc định: <tiền tố nguồn>/ket_qua/ cùng bucket");
        // Chọn kho khác, bucket khác, thư mục khác: đẩy lại ngay kết quả hiện có lên đó
        cfg.noi_ket_qua = Some(NguonKho { ma_kho: "k2".into(), bucket: "kq".into(), tien_to: "xuat/2026/".into(), vung: "us-east-1".into() });
        man.len_bucket_lai();
        chay_het(&mut man, &ctx, &cfg);
        let moi = put_den(&m2);
        assert_eq!(moi.len(), 1, "{moi:?}");
        assert!(moi[0].starts_with("/kq/xuat/2026/boc_tach__") && !moi[0].contains("ket_qua"), "đúng thư mục đã chọn, không chèn thêm ket_qua: {moi:?}");
        assert_eq!(put_den(&m).len(), 1, "kho cũ không nhận thêm");
        assert!(man.chu_len_bucket().unwrap().0.starts_with("Đã lên bucket lúc "));
        // Kho đã chọn bị đăng xuất: về mặc định, kết quả không mất
        let mut khong_kho = cfg.clone();
        khong_kho.kho.retain(|k| k.ma != "k2");
        man.len_bucket_lai();
        chay_het(&mut man, &ctx, &khong_kho);
        assert_eq!(put_den(&m).len(), 2, "kho riêng không còn: dùng lại mặc định");
        // "Về mặc định" ở menu Đổi…: bỏ nơi riêng và đẩy lại
        man.viec_noi_ket_qua = Some(LuaChonNoi::MucDau);
        assert!(man.xu_ly_noi_ket_qua(&mut cfg));
        assert!(cfg.noi_ket_qua.is_none() && man.viec_noi_ket_qua.is_none());
        chay_het(&mut man, &ctx, &cfg);
        assert_eq!(put_den(&m).len(), 3);
        assert!(!man.xu_ly_noi_ket_qua(&mut cfg), "không có việc thì không đổi gì");
        // Chọn một kho ở menu: mở hộp chọn nơi lưu vào đúng thư mục kết quả mặc định
        man.viec_noi_ket_qua = Some(LuaChonNoi::Kho("k1".into()));
        assert!(!man.xu_ly_noi_ket_qua(&mut cfg));
        assert_eq!(man.ten_hop_kho(), "noi_ket_qua");
        assert!(![&m, &m2].iter().any(|x| x.yeu_cau.lock().unwrap().iter().any(|y| y.truy_van.contains("SECRET-KHONG-DUOC-LO"))));
        don(&goc);
    }

    #[test]
    fn thieu_khoa_bao_ly_do_va_khong_goi_mang() {
        let (m, _) = may_chu_ghi(0);
        let (mut man, cfg, goc) = man_mo_bo_dem(&m);
        man.dat_kho_bi_mat(Arc::new(crate::chung::luu_tru_s3::bi_mat::KhoBoNho::default()));
        let ctx = egui::Context::default();
        man.nhan_len_bucket(&ctx, &cfg);
        ghi_ket_qua(&goc, "a.pdf");
        chay_het(&mut man, &ctx, &cfg);
        let (chu, loi) = man.chu_len_bucket().unwrap();
        assert!(loi && chu.contains("khoá truy cập"), "{chu}");
        assert_eq!(m.so_yeu_cau(), 0);
        don(&goc);
    }
}
