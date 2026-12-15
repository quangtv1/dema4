//! Màn Bóc tách — Gemini gọi theo lô (Vertex AI batch): gửi lô ở luồng nền, hỏi trạng thái mỗi phút, lô xong thì tải
//! kết quả rồi chạy hàng đợi bình thường với mô hình "trả sẵn" (ghi kết quả, Excel, Sheet, tổng kết như gọi trực tiếp).
//! Gửi lô và lúc Google xử lý xong (hoặc lỗi / huỷ) đều báo trạm để nhắn Telegram. File lô trên bucket không xoá.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui;

use crate::chuc_nang::boc_tach::core::lan_chay;
use crate::chuc_nang::boc_tach::core::lo_vertex::{self, Lo};
use crate::chuc_nang::boc_tach::core::profile::{GioiHan, LoaiMoHinh, MoHinhKho};
use crate::chuc_nang::boc_tach::gui::ManBocTach;
use crate::chung::cau_hinh::CauHinhBocTach;

/// Bucket Google Cloud Storage chung của mọi file (`https://storage.googleapis.com/<bucket>/…`); file trên máy, kho khác
/// hoặc khác bucket → `None`.
fn bucket_gcs(files: &[(usize, std::path::PathBuf)]) -> Option<String> {
    let goc = crate::chung::luu_tru_s3::luu_tru::GCS_ENDPOINT.trim_end_matches('/');
    let mut chung: Option<String> = None;
    for (_, p) in files {
        let s = p.to_string_lossy();
        let b = s.strip_prefix(goc)?.strip_prefix('/')?.split('/').next().filter(|b| !b.is_empty())?.to_string();
        match &chung {
            Some(c) if *c != b => return None,
            _ => chung = Some(b),
        }
    }
    chung
}

/// Hỏi Google trạng thái lô chưa xong mỗi chừng này.
const KHOANG_HOI: Duration = Duration::from_secs(60);

use crate::chuc_nang::boc_tach::core::lo_vertex::KetQuaLo;

enum TinLo {
    DaGui(Result<Lo, String>),
    TrangThai(Vec<(String, Result<(String, Option<String>), String>)>),
    DaTai(String, Result<KetQuaLo, String>),
    /// Đã bỏ lô (huỷ trên Google nếu còn chờ; lỗi khi huỷ).
    DaBo(String, Result<(), String>),
}

#[derive(Default)]
pub(crate) struct TheoDoiLo {
    /// Lô đã gửi của thư mục nguồn đang mở.
    pub ds: Vec<Lo>,
    viec: Option<Receiver<TinLo>>,
    /// Đang chuẩn bị lô: (số file đã render, tổng file, cờ dừng).
    chuan_bi: Option<(Arc<AtomicUsize>, usize, Arc<AtomicBool>)>,
    hoi_luc: Option<Instant>,
    /// Kết quả lô đã tải, chờ chạy hàng đợi: (job, kết quả theo khoá trang).
    pub(crate) nhap: Option<(String, KetQuaLo)>,
    pub loi: Option<String>,
}

impl ManBocTach {
    /// Mô hình gửi / nhận lô: Gemini đang bật của profile bật gửi theo lô; không có (nhận lô cũ khi profile đã đổi) → mô hình
    /// Gemini xác thực JSON đầu tiên trong Kho. Trả (mô hình, giới hạn).
    pub(crate) fn mo_hinh_lo(&self, cfg: &CauHinhBocTach) -> Option<(MoHinhKho, GioiHan)> {
        if let Some((k, ct)) = self.profile_hien_tai(cfg).and_then(|p| lan_chay::mo_hinh_lo(p, &cfg.ds_mo_hinh)) {
            return Some((k.clone(), ct.gioi_han));
        }
        let k = cfg.ds_mo_hinh.iter().find(|k| k.dung_json())?;
        Some((k.clone(), GioiHan::tu_mau(&cfg.nang_cao, LoaiMoHinh::Gemini)))
    }

    /// File khoá service account của mô hình lô (hỏi trạng thái / tải kết quả / huỷ lô).
    fn file_khoa_lo(&self, cfg: &CauHinhBocTach) -> String {
        self.mo_hinh_lo(cfg).map(|(k, _)| k.lo_file_khoa.trim().to_string()).unwrap_or_default()
    }

    /// Báo trạm (Telegram) 1 mốc của lô: "bat_dau" / "ket_thuc".
    fn bao_tram_lo(&self, giai_doan: &'static str, lo: &Lo) {
        let thu_muc = self.thu_muc.trim().to_string();
        let (loai, model, so_file, so_trang, anh_moi) = (lo.loai.clone(), format!("Gemini theo lô · {}", lo.model), lo.files.len(), lo.so_yeu_cau, lo.anh_moi);
        let trang_thai = if giai_doan == "bat_dau" { "đã gửi".to_string() } else { format!("{}{}", lo.mo_ta(), lo.loi.as_ref().map(|e| format!(" ({e})")).unwrap_or_default()) };
        let cho = Duration::from_millis(crate::chung::moc_sua::bay_gio_ms().saturating_sub(lo.gui_ms));
        let cho = if giai_doan == "bat_dau" || lo.gui_ms == 0 { Duration::ZERO } else { cho };
        self.license.thong_ke("thong_ke_lo_boc_tach", move |_| crate::chung::tram::so_lieu_lo_boc_tach(giai_doan, &thu_muc, &loai, &model, so_file, so_trang, anh_moi, &trang_thai, cho));
    }

    fn goc_lo(&self) -> Option<std::path::PathBuf> {
        Some(self.thu_muc.trim()).filter(|t| !t.is_empty()).map(std::path::PathBuf::from)
    }

    /// Nạp các lô đã gửi của thư mục nguồn (mở thư mục / đổi loại).
    pub(crate) fn nap_lo(&mut self) {
        if self.lo.viec.is_some() {
            return;
        }
        self.lo.ds = self.goc_lo().map(|g| lo_vertex::doc_ds(&g)).unwrap_or_default();
        self.lo.hoi_luc = None;
        self.lo.loi = None;
    }

    fn ghi_lo(&self) {
        if let Some(g) = self.goc_lo() {
            lo_vertex::ghi_ds(&g, &self.lo.ds);
        }
    }

    /// Bấm Bắt đầu khi bật gọi theo lô: chuẩn bị + gửi lô các file `ds` ở luồng nền (chưa trừ lượt; trừ khi nhận).
    pub(crate) fn gui_lo(&mut self, ds: Vec<usize>, cfg: &CauHinhBocTach, khoa: &BTreeMap<String, String>, ctx: &egui::Context) {
        let Some(loai) = self.loai_chon().cloned() else { return };
        if self.lo.viec.is_some() {
            self.thong_bao_ngan("Đang làm việc với lô trước — chờ xong rồi gửi tiếp");
            return;
        }
        let _ = khoa;
        let Some((k, gh)) = self.mo_hinh_lo(cfg) else {
            self.thong_bao_ngan("Gửi theo lô cần bật 1 mô hình Gemini trong profile");
            return;
        };
        if !k.dung_json() || k.lo_file_khoa.trim().is_empty() {
            self.thong_bao_ngan(&format!("Gửi theo lô cần Gemini xác thực bằng file JSON service account — sửa \"{}\" ở Cấu hình › Kho đám mây, hoặc bỏ tick Gửi theo lô", k.ten));
            return;
        }
        let files: Vec<_> = ds.iter().map(|&i| (i, self.files[i].duong_dan.clone())).collect();
        // File lô ghi vào chính bucket nguồn: mọi file phải nằm trên cùng 1 bucket Google Cloud Storage
        let Some(bucket) = bucket_gcs(&files) else {
            self.thong_bao_ngan("Gửi theo lô chỉ nhận thư mục PDF trên bucket Google Cloud Storage — chọn thư mục trên kho GCS, hoặc bỏ tick Gửi theo lô");
            return;
        };
        let kn = k.ket_noi(&gh, "");
        let (cfg_lo, anh, song_song) = (k.cau_hinh_lo(&bucket), gh.anh(), 8);
        let (da, dung) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicBool::new(false)));
        self.lo.chuan_bi = Some((da.clone(), files.len(), dung.clone()));
        self.lo.loi = None;
        let (tx, rx) = mpsc::channel();
        self.lo.viec = Some(rx);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let bao = |k: usize| {
                da.store(k, Ordering::Relaxed);
                ctx.request_repaint();
            };
            let _ = tx.send(TinLo::DaGui(lo_vertex::gui(&cfg_lo, &kn, &files, &loai, &anh, song_song, &dung, &bao)));
            ctx.request_repaint();
        });
        self.tab = crate::chuc_nang::boc_tach::gui::Tab::KetQua;
    }

    /// Mỗi khung hình: nhận tin luồng nền, hỏi trạng thái định kỳ, tải và nhận lô đã xong.
    pub(crate) fn nhan_lo(&mut self, ctx: &egui::Context, cfg: &CauHinhBocTach, khoa: &BTreeMap<String, String>) {
        if let Some(rx) = &self.lo.viec {
            match rx.try_recv() {
                Ok(tin) => {
                    self.lo.viec = None;
                    self.xu_ly_tin_lo(tin);
                }
                Err(mpsc::TryRecvError::Disconnected) => self.lo.viec = None,
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        if self.lo.ds.is_empty() && self.lo.nhap.is_none() {
            return;
        }
        ctx.request_repaint_after(Duration::from_secs(5));
        let file_khoa = self.file_khoa_lo(cfg);
        // Kết quả đã tải: chạy hàng đợi khi rảnh và đang chọn đúng loại tài liệu của lô
        if let Some((job, _)) = &self.lo.nhap {
            // Popup license đang mở / đang chờ license cho chạy đúng danh sách của lô
            if self.dang_chay() || self.hop_license.is_some() || self.cho_chay.is_some() {
                return;
            }
            let Some(lo) = self.lo.ds.iter().find(|l| &l.job == job).cloned() else {
                self.lo.nhap = None;
                return;
            };
            if self.loai_chon().map(|l| l.ten.as_str()) != Some(lo.loai.as_str()) {
                return;
            }
            // Danh sách file đang quét / nạp: chờ quét xong mới đối chiếu
            if self.dang_nap() || self.files.is_empty() {
                return;
            }
            let cua_lo: std::collections::HashSet<&std::path::PathBuf> = lo.files.iter().collect();
            let ds: Vec<usize> = (0..self.files.len()).filter(|&i| cua_lo.contains(&self.files[i].duong_dan)).collect();
            if ds.is_empty() {
                // Thư mục đang mở không có file của lô: giữ bản ghi lô (không tự bỏ — kết quả trả tiền rồi), bỏ phần đã tải
                // cho nhẹ RAM; mở đúng thư mục nguồn của lô thì tải lại và nhận
                self.lo.nhap = None;
                self.lo.loi = Some(format!("Lô {} file ({}) đã xong nhưng thư mục đang mở không có file của lô — mở đúng thư mục nguồn đã gửi lô để nhận kết quả", lo.files.len(), lo.gui_luc));
                self.lo.hoi_luc = Some(Instant::now());
                return;
            }
            self.bat_dau(ds, cfg, khoa, ctx);
            return;
        }
        if self.lo.viec.is_some() {
            return;
        }
        // Lô đã xong trên Google: tải kết quả (1 lô mỗi lần); lần tải trước lỗi thì chờ hết khoảng hỏi mới thử lại
        let co_the_thu = self.lo.loi.is_none() || self.lo.hoi_luc.is_none_or(|t| t.elapsed() >= KHOANG_HOI);
        // Chỉ tải lô có file trong thư mục đang mở (đã quét xong): file kết quả lô lớn tới vài GB, không tải rồi bỏ
        if !self.dang_chay() && !self.dang_nap() && co_the_thu {
            let dang_mo: std::collections::HashSet<&std::path::PathBuf> = self.files.iter().map(|f| &f.duong_dan).collect();
            if let Some(lo) = self.lo.ds.iter().find(|l| l.xong() && l.loi.is_none() && l.files.iter().any(|f| dang_mo.contains(f))).cloned() {
                let (tx, rx) = mpsc::channel();
                self.lo.viec = Some(rx);
                let ctx = ctx.clone();
                std::thread::spawn(move || {
                    let _ = tx.send(TinLo::DaTai(lo.job.clone(), lo_vertex::nhan(&file_khoa, &lo)));
                    ctx.request_repaint();
                });
                return;
            }
        }
        let cho: Vec<Lo> = self.lo.ds.iter().filter(|l| !l.xong() && !l.hong()).cloned().collect();
        if !cho.is_empty() && self.lo.hoi_luc.is_none_or(|t| t.elapsed() >= KHOANG_HOI) {
            self.lo.hoi_luc = Some(Instant::now());
            let (tx, rx) = mpsc::channel();
            self.lo.viec = Some(rx);
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                let kq = cho.iter().map(|l| (l.job.clone(), lo_vertex::trang_thai(&file_khoa, l))).collect();
                let _ = tx.send(TinLo::TrangThai(kq));
                ctx.request_repaint();
            });
        }
    }

    fn xu_ly_tin_lo(&mut self, tin: TinLo) {
        match tin {
            TinLo::DaGui(kq) => {
                self.lo.chuan_bi = None;
                match kq {
                    Ok(lo) => {
                        let da_co = lo.so_yeu_cau.saturating_sub(lo.anh_moi);
                        let them = if da_co > 0 { format!(", {da_co} ảnh trang đã có sẵn trên bucket") } else { String::new() };
                        self.thong_bao_ngan(&format!("Đã gửi lô {} file ({} trang{them}) lên Google — kết quả về trong vài phút tới 24 giờ, app tự nhận khi xong", lo.files.len(), lo.so_yeu_cau));
                        self.bao_tram_lo("bat_dau", &lo);
                        self.lo.ds.push(lo);
                        self.lo.hoi_luc = Some(Instant::now());
                        self.ghi_lo();
                    }
                    Err(e) => self.lo.loi = Some(e),
                }
            }
            TinLo::TrangThai(kq) => {
                for (job, r) in kq {
                    let Some(lo) = self.lo.ds.iter_mut().find(|l| l.job == job) else { continue };
                    match r {
                        Ok((tt, loi)) => {
                            lo.trang_thai = tt;
                            lo.loi = loi.filter(|_| lo.hong());
                            self.lo.loi = None;
                        }
                        // Mất mạng / hết quyền: báo, lần hỏi sau thử lại
                        Err(e) => self.lo.loi = Some(e),
                    }
                }
                self.bao_lo_ket_thuc();
                self.ghi_lo();
            }
            TinLo::DaTai(job, Ok(kq)) => {
                self.lo.loi = None;
                self.lo.nhap = Some((job, kq));
            }
            TinLo::DaTai(_, Err(e)) => {
                self.lo.loi = Some(e);
                self.lo.hoi_luc = Some(Instant::now());
            }
            TinLo::DaBo(job, r) => {
                if let Some(lo) = self.lo.ds.iter_mut().find(|l| l.job == job) {
                    if !lo.xong() && !lo.hong() {
                        lo.trang_thai = "JOB_STATE_CANCELLED".into();
                    }
                }
                self.bao_lo_ket_thuc();
                self.lo.ds.retain(|l| l.job != job);
                self.ghi_lo();
                if let Err(e) = r {
                    self.lo.loi = Some(format!("Đã bỏ lô nhưng Google chưa nhận lệnh huỷ: {e}"));
                }
            }
        }
    }

    /// Lô vừa kết thúc trên Google (xong / lỗi / huỷ / quá hạn) mà chưa báo trạm: báo 1 lần.
    fn bao_lo_ket_thuc(&mut self) {
        let moi: Vec<Lo> = self.lo.ds.iter_mut().filter(|l| (l.xong() || l.hong()) && !l.da_bao_xong).map(|l| {
            l.da_bao_xong = true;
            l.clone()
        }).collect();
        for l in &moi {
            self.bao_tram_lo("ket_thuc", l);
        }
    }

    /// Bỏ lô: huỷ trên Google nếu còn chờ, rồi bỏ bản ghi. File trên bucket giữ nguyên (ảnh dùng lại lần gửi sau).
    fn bo_lo(&mut self, lo: &Lo, file_khoa: &str, ctx: &egui::Context) {
        if self.lo.viec.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.lo.viec = Some(rx);
        let (lo, file_khoa, ctx) = (lo.clone(), file_khoa.to_string(), ctx.clone());
        std::thread::spawn(move || {
            let _ = tx.send(TinLo::DaBo(lo.job.clone(), lo_vertex::huy(&file_khoa, &lo)));
            ctx.request_repaint();
        });
    }

    /// Hết lần chạy nhận kết quả lô `job`: bỏ bản ghi (file lô trên bucket giữ nguyên).
    pub(crate) fn xong_nhan_lo(&mut self, job: &str) {
        self.lo.ds.retain(|l| l.job != job);
        self.ghi_lo();
    }

    /// Thêm trạng thái lô vào dòng đáy. Trả `true` nếu có thêm chữ.
    pub(crate) fn chu_lo(&self, job: &mut egui::text::LayoutJob, thuong: &egui::TextFormat, dam: &egui::TextFormat, loi: &egui::TextFormat) -> bool {
        let tach = |job: &mut egui::text::LayoutJob| {
            if !job.text.is_empty() {
                job.append(" · ", 0.0, thuong.clone());
            }
        };
        let mut co = false;
        if let Some((da, tong, _)) = &self.lo.chuan_bi {
            tach(job);
            job.append("Đang chuẩn bị lô ", 0.0, thuong.clone());
            job.append(&format!("{}/{tong}", da.load(Ordering::Relaxed)), 0.0, dam.clone());
            job.append(" file", 0.0, thuong.clone());
            co = true;
        }
        for l in &self.lo.ds {
            tach(job);
            job.append(&format!("Lô {} file", l.files.len()), 0.0, dam.clone());
            job.append(&format!(" (gửi {}): ", l.gui_luc), 0.0, thuong.clone());
            let nhan_cho = self.lo.nhap.as_ref().is_some_and(|(j, _)| j == &l.job);
            if nhan_cho && self.loai_chon().map(|x| x.ten.as_str()) != Some(l.loai.as_str()) {
                job.append(&format!("đã xong — chọn loại «{}» để nhận kết quả", l.loai), 0.0, loi.clone());
            } else if l.hong() {
                job.append(&format!("{}{}", l.mo_ta(), l.loi.as_ref().map(|e| format!(" ({e})")).unwrap_or_default()), 0.0, loi.clone());
            } else {
                job.append(l.mo_ta(), 0.0, dam.clone());
            }
            co = true;
        }
        if let Some(e) = &self.lo.loi {
            tach(job);
            job.append(e, 0.0, loi.clone());
            co = true;
        }
        co
    }

    /// Nút của lô ở thanh đáy (bố cục phải → trái). Trả `true` khi đang chuẩn bị lô (ẩn nút chạy).
    pub(crate) fn nut_lo(&mut self, ui: &mut egui::Ui, cfg: &CauHinhBocTach) -> bool {
        if let Some((_, _, dung)) = &self.lo.chuan_bi {
            let da_dung = dung.load(Ordering::Relaxed);
            if ui.add_enabled(!da_dung, egui::Button::new(if da_dung { "Đang dừng…" } else { "Dừng chuẩn bị lô" })).clicked() {
                dung.store(true, Ordering::Relaxed);
            }
            return true;
        }
        if self.lo.viec.is_some() {
            return false;
        }
        let ctx = ui.ctx().clone();
        let file_khoa = self.file_khoa_lo(cfg);
        for lo in self.lo.ds.clone() {
            let (chu, goi_y) = if lo.hong() { ("Bỏ lô", "Bỏ lô này khỏi danh sách (file trên bucket giữ nguyên)") } else { ("Huỷ lô", "Huỷ lô trên Google (phần đã xử lý vẫn có thể bị tính tiền); file trên bucket giữ nguyên") };
            if ui.button(chu).on_hover_text(goi_y).clicked() {
                if self.lo.nhap.as_ref().is_some_and(|(j, _)| j == &lo.job) {
                    self.lo.nhap = None;
                }
                self.bo_lo(&lo, &file_khoa, &ctx);
                break;
            }
        }
        false
    }
}
