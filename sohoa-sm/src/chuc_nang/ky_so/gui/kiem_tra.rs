//! Tab "Kiểm tra chữ ký": kiểm một file PDF hoặc cả thư mục (đệ quy) ở luồng nền, mỗi chữ ký một thẻ với từng mức
//! kiểm, và xuất báo cáo PDF. Kiểm tra không dùng lượt license: không gọi `bat_dau` / `ket_thuc`, hết lượt vẫn kiểm
//! được.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;

use eframe::egui::{self, Color32, Rect, RichText, Sense, Stroke};

use super::kieu::{self, font, KieuNut};
use super::ManKySo;
use crate::chuc_nang::ky_so::core::bao_cao::{dung_bao_cao, nhom_cua, nhom_file, DauBaoCao, KetQuaFile, NhomKq};
use crate::chuc_nang::ky_so::core::kiem_tra::{now_vietnam, verify_pdf, CheckState, PdfReport, RevocationStatus, SignatureKind, SignatureReport, VerifyOptions};
use crate::giao_dien::icon_svg;

/// Độ sâu thư mục tối đa khi duyệt (chống vòng lặp liên kết).
const DO_SAU_TOI_DA: usize = 32;

/// Một file trong danh sách kiểm tra; `kq = None` là chưa kiểm xong.
pub(crate) struct MucKt {
    pub ten: String,
    pub kq: Option<Result<PdfReport, String>>,
}

enum Tin {
    DanhSach(Result<Vec<(String, PathBuf)>, String>),
    Xong(usize, Result<PdfReport, String>),
}

/// Trạng thái của tab Kiểm tra.
pub(crate) struct TrangThaiKt {
    /// Thư mục / file đang kiểm.
    muc_tieu: Option<PathBuf>,
    pub(crate) ds: Vec<MucKt>,
    nhan: Option<Receiver<Tin>>,
    dung: Arc<AtomicBool>,
    /// Kiểm thu hồi chứng thư qua mạng (CRL / OCSP).
    pub(crate) thu_hoi: bool,
    pub(crate) mo_sau_khi_luu: bool,
    loc: Option<NhomKq>,
    chon: usize,
    thoi_diem: String,
    loi: Option<String>,
    /// Đã có một lần kiểm chạy hết (để ghi Gần đây).
    pub(crate) da_kiem: bool,
    hop_luu: Option<Receiver<Option<PathBuf>>>,
    ghi: Option<Receiver<Result<PathBuf, String>>>,
}

impl Default for TrangThaiKt {
    fn default() -> Self {
        Self { muc_tieu: None, ds: Vec::new(), nhan: None, dung: Arc::new(AtomicBool::new(false)), thu_hoi: true, mo_sau_khi_luu: true, loc: None, chon: 0, thoi_diem: String::new(), loi: None, da_kiem: false, hop_luu: None, ghi: None }
    }
}

/// Liệt kê PDF của một thư mục (đệ quy, kể cả thư mục `*_DaKySo`) hoặc một file; tên tương đối so với thư mục.
pub(crate) fn liet_ke(goc: &Path) -> Result<Vec<(String, PathBuf)>, String> {
    let la_pdf = |p: &Path| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf"));
    if goc.is_file() {
        let ten = goc.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        return if la_pdf(goc) { Ok(vec![(ten, goc.to_owned())]) } else { Err("Không phải file PDF.".into()) };
    }
    fn duyet(dir: &Path, goc: &Path, sau: usize, ra: &mut Vec<(String, PathBuf)>) -> Result<(), String> {
        let doc = std::fs::read_dir(dir).map_err(|e| format!("Không đọc được thư mục {}: {e}", dir.display()))?;
        for e in doc.flatten() {
            let p = e.path();
            let Ok(kieu) = e.file_type() else { continue };
            if kieu.is_dir() {
                if sau < DO_SAU_TOI_DA {
                    duyet(&p, goc, sau + 1, ra)?;
                }
            } else if kieu.is_file() && p.extension().is_some_and(|x| x.eq_ignore_ascii_case("pdf")) {
                let ten = p.strip_prefix(goc).unwrap_or(&p).to_string_lossy().replace('\\', "/");
                ra.push((ten, p));
            }
        }
        Ok(())
    }
    if !goc.is_dir() {
        return Err(format!("Không phải thư mục hoặc file PDF: {}", goc.display()));
    }
    let mut ra = Vec::new();
    duyet(goc, goc, 0, &mut ra)?;
    ra.sort_by_cached_key(|(t, _)| crate::chung::duong_dan::nfc(&t.to_lowercase()));
    Ok(ra)
}

fn kiem_mot(duong: &Path, thu_hoi: bool) -> Result<PdfReport, String> {
    let bytes = std::fs::read(duong).map_err(|e| format!("Không đọc được file: {e}"))?;
    verify_pdf(&bytes, VerifyOptions { check_revocation: thu_hoi }).map_err(|e| e.message)
}

impl TrangThaiKt {
    pub(crate) fn dat_lai(&mut self) {
        self.dung.store(true, Ordering::SeqCst);
        let (thu_hoi, mo) = (self.thu_hoi, self.mo_sau_khi_luu);
        *self = Self::default();
        self.thu_hoi = thu_hoi;
        self.mo_sau_khi_luu = mo;
    }

    pub(crate) fn dang_chay(&self) -> bool {
        self.nhan.is_some()
    }

    fn so_xong(&self) -> usize {
        self.ds.iter().filter(|m| m.kq.is_some()).count()
    }

    pub(crate) fn dem(&self, g: NhomKq) -> usize {
        self.ds.iter().filter(|m| m.kq.as_ref().is_some_and(|k| nhom_file(k) == g)).count()
    }

    /// Bắt đầu kiểm `muc_tieu` ở luồng nền (huỷ lần đang chạy nếu có).
    pub(crate) fn bat_dau(&mut self, muc_tieu: PathBuf, ctx: &egui::Context) {
        self.dat_lai();
        self.dung = Arc::new(AtomicBool::new(false));
        self.muc_tieu = Some(muc_tieu.clone());
        self.thoi_diem = now_vietnam().1;
        let (tx, rx) = mpsc::channel();
        self.nhan = Some(rx);
        let (dung, thu_hoi, ctx) = (self.dung.clone(), self.thu_hoi, ctx.clone());
        std::thread::spawn(move || chay_nen(&muc_tieu, thu_hoi, &dung, &tx, &ctx));
    }

    fn dung_lai(&mut self) {
        self.dung.store(true, Ordering::SeqCst);
    }

    fn nhan_tin(&mut self) {
        let Some(rx) = &self.nhan else { return };
        loop {
            match rx.try_recv() {
                Ok(Tin::DanhSach(Ok(ds))) => self.ds = ds.into_iter().map(|(ten, _)| MucKt { ten, kq: None }).collect(),
                Ok(Tin::DanhSach(Err(e))) => self.loi = Some(e),
                Ok(Tin::Xong(i, kq)) => {
                    if let Some(m) = self.ds.get_mut(i) {
                        m.kq = Some(kq);
                    }
                }
                Err(mpsc::TryRecvError::Empty) => return,
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.nhan = None;
                    self.da_kiem = !self.ds.is_empty() && self.ds.iter().all(|m| m.kq.is_some());
                    return;
                }
            }
        }
    }
}

fn chay_nen(muc_tieu: &Path, thu_hoi: bool, dung: &AtomicBool, tx: &Sender<Tin>, ctx: &egui::Context) {
    let ds = liet_ke(muc_tieu);
    let danh_sach: Vec<PathBuf> = ds.as_ref().map(|d| d.iter().map(|(_, p)| p.clone()).collect()).unwrap_or_default();
    if tx.send(Tin::DanhSach(ds)).is_err() {
        return;
    }
    ctx.request_repaint();
    for (i, p) in danh_sach.iter().enumerate() {
        if dung.load(Ordering::SeqCst) {
            return;
        }
        if tx.send(Tin::Xong(i, kiem_mot(p, thu_hoi))).is_err() {
            return;
        }
        ctx.request_repaint();
    }
}

/// Dựng báo cáo và ghi ra `dich` (ghi file tạm rồi đổi tên).
pub(crate) fn ghi_bao_cao(dich: &Path, dau: &DauBaoCao, ds: &[KetQuaFile]) -> Result<(), String> {
    let pdf = dung_bao_cao(dau, ds).map_err(|e| e.message)?;
    let tam = dich.with_extension("pdf.tmp");
    std::fs::write(&tam, &pdf).map_err(|e| format!("Không ghi được báo cáo: {e}"))?;
    std::fs::rename(&tam, dich).map_err(|e| {
        let _ = std::fs::remove_file(&tam);
        format!("Không ghi được báo cáo: {e}")
    })
}

fn mau_nhom(g: NhomKq) -> Color32 {
    match g {
        NhomKq::HopLe => kieu::XANH_LA,
        NhomKq::KhongHopLe => kieu::DO,
        NhomKq::ChuaXacDinh => kieu::CAM,
        NhomKq::KhongCoChuKy => kieu::CHU_MO,
    }
}

fn icon_nhom(g: NhomKq) -> &'static str {
    match g {
        NhomKq::HopLe | NhomKq::KhongCoChuKy => "khien_dung",
        NhomKq::KhongHopLe => "khien_x",
        NhomKq::ChuaXacDinh => "khien_hoi",
    }
}

fn nhan_chip(ui: &mut egui::Ui, chu: &str, mau: Color32) {
    egui::Frame::new().fill(mau.gamma_multiply(0.14)).corner_radius(3).inner_margin(egui::Margin::symmetric(7, 2)).show(ui, |ui| {
        ui.label(RichText::new(chu).font(font(11.5, true)).color(mau));
    });
}

fn dong_kv(ui: &mut egui::Ui, k: &str, v: &str) {
    ui.label(RichText::new(k).font(font(12.0, false)).color(kieu::CHU_PHU));
    ui.add(egui::Label::new(RichText::new(v).font(font(12.0, false)).color(kieu::CHU)).wrap());
    ui.end_row();
}

fn dong_kiem(ui: &mut egui::Ui, trang_thai: CheckState, tieu_de: &str, chi_tiet: &str) {
    let (icon, mau) = match trang_thai {
        CheckState::Ok => ("khien_dung", kieu::XANH_LA),
        CheckState::Warn | CheckState::Unknown => ("khien_hoi", kieu::CAM),
        CheckState::Fail => ("khien_x", kieu::DO),
    };
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 7.0;
        let (o, _) = ui.allocate_exact_size(egui::vec2(15.0, 15.0), Sense::hover());
        icon_svg::ve_net(ui, o, icon, Some(mau), 1.6);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            ui.label(RichText::new(tieu_de).font(font(12.0, true)).color(kieu::CHU));
            if !chi_tiet.is_empty() {
                ui.add(egui::Label::new(RichText::new(chi_tiet).font(font(11.5, false)).color(kieu::CHU_PHU)).wrap());
            }
        });
    });
}

fn thu_hoi_chu(s: &SignatureReport) -> (CheckState, String) {
    let nguon = if s.revocation_embedded { " (dữ liệu nhúng trong file)" } else { "" };
    let ngay = s.revoked_at.as_deref().map(|d| format!(" ({d})")).unwrap_or_default();
    match s.revocation {
        RevocationStatus::NotChecked => (CheckState::Unknown, "Chưa kiểm tra thu hồi (không bắt buộc, không phải lỗi).".into()),
        RevocationStatus::Good => (CheckState::Ok, format!("Chứng thư chưa bị thu hồi{nguon}.")),
        RevocationStatus::RevokedAfterSigning => (CheckState::Warn, format!("Bị thu hồi sau thời điểm ký{ngay}: chữ ký vẫn hợp lệ.")),
        RevocationStatus::Revoked => (CheckState::Fail, format!("Chứng thư đã bị thu hồi{ngay}.")),
        RevocationStatus::Unknown => (CheckState::Warn, "Chưa kiểm tra được thu hồi (không tải được danh sách thu hồi); không phải lỗi.".into()),
    }
}

fn the_chu_ky(ui: &mut egui::Ui, i: usize, n: usize, s: &SignatureReport) {
    let g = nhom_cua(s.verdict);
    let ten = match s.kind {
        SignatureKind::DocTimestamp => "Dấu thời gian tài liệu".to_owned(),
        SignatureKind::Signature => s.signed_by.clone().unwrap_or_else(|| "(không rõ người ký)".into()),
    };
    let vien = if g == NhomKq::KhongHopLe { kieu::DO_VIEN } else { kieu::VIEN_KHUNG };
    egui::Frame::new().fill(Color32::WHITE).stroke(Stroke::new(1.0, vien)).corner_radius(6).inner_margin(egui::Margin::symmetric(14, 12)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            nhan_chip(ui, s.verdict.label(), mau_nhom(g));
            ui.label(RichText::new(format!("Chữ ký {}/{n} — {ten}", i + 1)).font(font(13.0, true)).color(kieu::CHU));
            if let Some(t) = s.page {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new(format!("Xem trên trang {t}")).font(font(11.5, false)).color(kieu::CHU_PHU));
                });
            }
        });
        ui.add_space(8.0);
        ui.columns(2, |cot| {
            let ui = &mut cot[0];
            ui.spacing_mut().item_spacing.y = 4.0;
            egui::Grid::new(("ks_kt_kv", i)).num_columns(2).spacing([10.0, 5.0]).show(ui, |ui| {
                let co = |v: &Option<String>| v.clone().filter(|x| !x.is_empty());
                if let Some(v) = co(&s.organization) {
                    dong_kv(ui, "Đơn vị", &v);
                }
                if let Some(v) = co(&s.issuer) {
                    dong_kv(ui, "Đơn vị cấp", &v);
                }
                if let Some(v) = co(&s.display_time) {
                    dong_kv(ui, "Thời điểm ký", &v);
                }
                let nguon = match (&s.timestamp_authority, s.has_timestamp) {
                    (Some(t), true) => format!("Dấu thời gian · {t}"),
                    (None, true) => "Dấu thời gian".to_owned(),
                    _ => "Giờ tự khai (không chứng minh được)".to_owned(),
                };
                dong_kv(ui, "Nguồn thời gian", &nguon);
                if let (Some(a), Some(b)) = (&s.cert_valid_from, &s.cert_valid_to) {
                    dong_kv(ui, "Hiệu lực chứng thư", &format!("{a} – {b}"));
                }
                dong_kv(ui, "Phạm vi bản", if s.covers_whole_file { "Phủ toàn bộ file" } else { "File có bản cập nhật sau chữ ký này" });
                dong_kv(ui, "Kiểu PAdES", &format!("{}{}", s.sub_filter, if s.long_term { " · có dữ liệu kiểm tra dài hạn" } else { "" }));
            });
            let ui = &mut cot[1];
            ui.spacing_mut().item_spacing.y = 6.0;
            for c in &s.checks {
                dong_kiem(ui, c.state, c.label, &c.detail);
            }
            let (st, chu) = thu_hoi_chu(s);
            dong_kiem(ui, st, "Thu hồi chứng thư", &chu);
            if let Some(r) = &s.signer_root {
                dong_kiem(ui, CheckState::Ok, "Chuỗi chứng thực", &format!("Đến {r}"));
            }
        });
        if let Some(r) = &s.reason {
            ui.add_space(8.0);
            kieu::hop_bao(ui, "khien_x", kieu::DO_NEN, kieu::DO_VIEN, kieu::DO, kieu::doan(&[(r.as_str(), false)], kieu::DO_DAM));
        }
        for w in &s.warnings {
            ui.add_space(6.0);
            kieu::hop_bao(ui, "khien_hoi", kieu::VANG_NEN, kieu::VANG_VIEN, kieu::CAM, kieu::doan(&[(w.as_str(), false)], kieu::CAM_CHU));
        }
    });
}

impl ManKySo {
    /// Màn của tab Kiểm tra chữ ký: danh sách + tóm tắt bên trái, chi tiết ở giữa, thanh dưới.
    pub(super) fn ve_kiem_tra(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        if self.kt.muc_tieu.is_none() && !self.kt.dang_chay() {
            if let Some(p) = self.duong_dan_mo().map(Path::to_owned) {
                self.kt.bat_dau(p, &ctx);
            }
        }
        self.kt.nhan_tin();
        self.nhan_bao_cao(&ctx);
        if self.kt.dang_chay() || self.kt.hop_luu.is_some() || self.kt.ghi.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(80));
        }
        let mut viec: Option<Viec> = None;
        egui::Panel::bottom("ks_kt_duoi").exact_size(kieu::CAO_DUOI).show_separator_line(false).frame(egui::Frame::new().fill(kieu::NEN_DAY).inner_margin(egui::Margin { left: 12, right: 12, top: 1, bottom: 0 })).show(ui, |ui| {
            let o = ui.max_rect().expand2(egui::vec2(12.0, 0.0));
            ui.painter().hline(o.x_range(), o.top() - 0.5, Stroke::new(1.0, kieu::VIEN_KHUNG));
            viec = self.thanh_duoi_kt(ui);
        });
        egui::Panel::left("ks_kt_ds").resizable(false).exact_size(kieu::RONG_DS).show_separator_line(false).frame(egui::Frame::new().fill(Color32::WHITE)).show(ui, |ui| {
            let o = ui.max_rect();
            ui.painter().vline(o.right() - 0.5, o.y_range(), Stroke::new(1.0, kieu::VIEN_KHUNG));
            self.cot_danh_sach_kt(ui);
        });
        egui::CentralPanel::default().frame(egui::Frame::new().fill(kieu::NEN_DAY).inner_margin(egui::Margin::symmetric(16, 14))).show(ui, |ui| {
            self.chi_tiet_kt(ui);
        });
        match viec {
            Some(Viec::KiemLai(p)) => self.kt.bat_dau(p, &ctx),
            Some(Viec::Dung) => self.kt.dung_lai(),
            Some(Viec::XuatBaoCao) => self.mo_hop_luu(&ctx),
            None => {}
        }
    }

    fn thanh_duoi_kt(&mut self, ui: &mut egui::Ui) -> Option<Viec> {
        let mut viec = None;
        let dang = self.kt.dang_chay();
        let ket_qua_ra = self.chay.thu_muc_ra().filter(|p| p.is_dir() && self.kt.muc_tieu.as_deref() != Some(p.as_path()));
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            ui.label(RichText::new("Kiểm tra không tính lượt").font(font(12.0, true)).color(kieu::CHU_PHU));
            ui.add_enabled_ui(!dang, |ui| {
                let mut b = self.kt.thu_hoi;
                if kieu::tick_chu(ui, &mut b, "Kiểm tra thu hồi (cần mạng)").clicked() {
                    self.kt.thu_hoi = b;
                }
            });
            let mut mo = self.kt.mo_sau_khi_luu;
            if kieu::tick_chu(ui, &mut mo, "Mở báo cáo sau khi lưu").clicked() {
                self.kt.mo_sau_khi_luu = mo;
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let co_ket_qua = self.kt.so_xong() > 0 && !dang && self.kt.hop_luu.is_none() && self.kt.ghi.is_none();
                if kieu::nut(ui, Some("file_xuong"), "Xuất báo cáo PDF…", KieuNut::Chinh, co_ket_qua).clicked() {
                    viec = Some(Viec::XuatBaoCao);
                }
                if dang {
                    if kieu::nut(ui, None, "Dừng", KieuNut::Do, true).clicked() {
                        viec = Some(Viec::Dung);
                    }
                } else if let Some(p) = self.kt.muc_tieu.clone() {
                    if kieu::nut(ui, Some("lam_moi"), "Kiểm tra lại", KieuNut::Thuong, true).clicked() {
                        viec = Some(Viec::KiemLai(p));
                    }
                }
                if let Some(p) = ket_qua_ra {
                    if !dang && kieu::nut(ui, Some("thu_muc"), "Kiểm tra thư mục kết quả", KieuNut::Thuong, true).clicked() {
                        viec = Some(Viec::KiemLai(p));
                    }
                }
            });
        });
        viec
    }

    fn cot_danh_sach_kt(&mut self, ui: &mut egui::Ui) {
        ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
        let dang = self.kt.dang_chay();
        let tong = self.kt.ds.len();
        let (rt, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 32.0), Sense::hover());
        ui.painter().hline(rt.x_range(), rt.bottom() - 0.5, Stroke::new(1.0, kieu::VIEN_NHAT));
        let tieu_de = if dang { format!("Đang kiểm tra {}/{tong}…", self.kt.so_xong()) } else { format!("Kết quả ({tong} file)") };
        ui.painter().text(egui::pos2(rt.left() + 12.0, rt.center().y), egui::Align2::LEFT_CENTER, tieu_de, font(12.5, true), kieu::CHU);
        // Bốn nhãn tóm tắt, bấm để lọc
        ui.add_space(8.0);
        let rong = ui.available_width() - 16.0;
        for hang in NhomKq::TAT_CA.chunks(2) {
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                ui.spacing_mut().item_spacing.x = 6.0;
                for &g in hang {
                    let n = self.kt.dem(g);
                    let (r, ph) = ui.allocate_exact_size(egui::vec2((rong - 6.0) / 2.0, 28.0), Sense::click());
                    let chon = self.kt.loc == Some(g);
                    ph.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, chon, format!("{} {n}", g.ten())));
                    let mau = mau_nhom(g);
                    ui.painter().rect(r, 4.0, if chon { mau.gamma_multiply(0.16) } else if ph.hovered() { kieu::NEN_NUT_RE } else { kieu::NEN_NUT }, Stroke::new(1.0, if chon { mau } else { kieu::VIEN_KHUNG }), egui::StrokeKind::Inside);
                    ui.painter().circle_filled(egui::pos2(r.left() + 11.0, r.center().y), 4.0, mau);
                    ui.painter().text(egui::pos2(r.left() + 22.0, r.center().y), egui::Align2::LEFT_CENTER, g.ten(), font(11.5, false), kieu::CHU);
                    ui.painter().text(egui::pos2(r.right() - 8.0, r.center().y), egui::Align2::RIGHT_CENTER, n.to_string(), font(12.0, true), mau);
                    if ph.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        self.kt.loc = if chon { None } else { Some(g) };
                    }
                }
            });
            ui.add_space(6.0);
        }
        ui.painter().hline(ui.max_rect().x_range(), ui.cursor().top() - 0.5, Stroke::new(1.0, kieu::VIEN_NHAT));
        let hien: Vec<usize> = (0..tong).filter(|&i| self.kt.loc.is_none_or(|g| self.kt.ds[i].kq.as_ref().is_some_and(|k| nhom_file(k) == g))).collect();
        egui::ScrollArea::vertical().id_salt("ks_kt_cuon").auto_shrink([false, false]).show_rows(ui, 26.0, hien.len(), |ui, khoang| {
            for &i in &hien[khoang] {
                let m = &self.kt.ds[i];
                let g = m.kq.as_ref().map(nhom_file);
                let (r, ph) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 26.0), Sense::click());
                ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, m.ten.clone()));
                let dang_chon = self.kt.chon == i;
                if dang_chon {
                    ui.painter().rect_filled(r, 0.0, kieu::NEN_DONG_CHON);
                } else if ph.hovered() {
                    ui.painter().rect_filled(r, 0.0, kieu::NEN_DONG_RE);
                }
                match g {
                    Some(g) => icon_svg::ve_net(ui, Rect::from_center_size(egui::pos2(r.left() + 20.0, r.center().y), egui::vec2(15.0, 15.0)), icon_nhom(g), Some(mau_nhom(g)), 1.6),
                    None => icon_svg::ve_net(ui, Rect::from_center_size(egui::pos2(r.left() + 20.0, r.center().y), egui::vec2(14.0, 14.0)), "tt_chua", Some(kieu::CHU_MO), 1.5),
                }
                let gl = crate::app::trang_chu::cat(ui.painter(), &m.ten, font(12.5, false), if dang_chon { kieu::XANH_CHU } else { kieu::CHU }, r.width() - 44.0, true);
                ui.painter().galley(egui::pos2(r.left() + 36.0, r.center().y - gl.size().y / 2.0), gl, Color32::PLACEHOLDER);
                if ph.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    self.kt.chon = i;
                }
            }
        });
    }

    fn chi_tiet_kt(&mut self, ui: &mut egui::Ui) {
        if let Some(e) = &self.kt.loi {
            kieu::hop_bao(ui, "khien_x", kieu::DO_NEN, kieu::DO_VIEN, kieu::DO, kieu::doan(&[("Không kiểm tra được: ", true), (e.as_str(), false)], kieu::DO_DAM));
            return;
        }
        if self.kt.muc_tieu.is_none() {
            ui.label(RichText::new("Mở một thư mục hoặc file PDF để kiểm tra chữ ký.").font(font(12.5, false)).color(kieu::CHU_PHU));
            return;
        }
        if self.kt.ds.is_empty() {
            let chu = if self.kt.dang_chay() { "Đang liệt kê file PDF…" } else { "Không có file PDF nào để kiểm tra." };
            ui.label(RichText::new(chu).font(font(12.5, false)).color(kieu::CHU_PHU));
            return;
        }
        let i = self.kt.chon.min(self.kt.ds.len() - 1);
        let m = &self.kt.ds[i];
        egui::ScrollArea::vertical().id_salt("ks_kt_chi_tiet").auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 10.0;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                ui.label(RichText::new(&m.ten).font(font(14.0, true)).color(kieu::CHU));
                if let Some(k) = &m.kq {
                    let g = nhom_file(k);
                    nhan_chip(ui, k.as_ref().map_or(g.ten(), |r| r.verdict.label()), mau_nhom(g));
                }
            });
            match &m.kq {
                None => {
                    ui.label(RichText::new("Đang kiểm tra…").font(font(12.5, false)).color(kieu::CHU_PHU));
                }
                Some(Err(e)) => kieu::hop_bao(ui, "khien_x", kieu::DO_NEN, kieu::DO_VIEN, kieu::DO, kieu::doan(&[("Không đọc được file: ", true), (e.as_str(), false)], kieu::DO_DAM)),
                Some(Ok(r)) => {
                    ui.label(RichText::new(format!("{} chữ ký · kiểm lúc {}{}", r.signatures.len(), self.kt.thoi_diem, if r.revocation_checked { " · đã kiểm thu hồi" } else { "" })).font(font(12.0, false)).color(kieu::CHU_PHU));
                    if r.signatures.is_empty() {
                        kieu::hop_bao(ui, "khien_dung", kieu::NEN_NUT, kieu::VIEN_KHUNG, kieu::CHU_PHU, kieu::doan(&[("Không có chữ ký. ", true), ("Văn bản này chưa có chữ ký số nào.", false)], kieu::CHU));
                    }
                    let n = r.signatures.len();
                    for (j, s) in r.signatures.iter().enumerate() {
                        the_chu_ky(ui, j, n, s);
                    }
                }
            }
        });
    }

    /// Mở hộp "Lưu báo cáo": macOS bắt buộc ở luồng chính, Windows chạy ở luồng riêng để cửa sổ không đứng hình.
    fn mo_hop_luu(&mut self, ctx: &egui::Context) {
        let (gui, nhan) = mpsc::channel();
        let ctx = ctx.clone();
        let mo = move || {
            let p = rfd::FileDialog::new().set_title("Lưu báo cáo kiểm tra chữ ký").set_file_name("Bao_cao_kiem_tra_chu_ky.pdf").add_filter("PDF", &["pdf"]).save_file();
            let _ = gui.send(p);
            ctx.request_repaint();
        };
        if cfg!(windows) {
            std::thread::spawn(mo);
        } else {
            mo();
        }
        self.kt.hop_luu = Some(nhan);
    }

    /// Ghi báo cáo ra `dich` ở luồng nền (hộp lưu đã chọn xong).
    pub(crate) fn xuat_bao_cao_vao(&mut self, dich: PathBuf, ctx: &egui::Context) {
        let ds: Vec<KetQuaFile> = self.kt.ds.iter().filter_map(|m| m.kq.clone().map(|ket_qua| KetQuaFile { ten: m.ten.clone(), ket_qua })).collect();
        let dau = DauBaoCao {
            thoi_diem: self.kt.thoi_diem.clone(),
            may: crate::giao_dien::chan_trang::lay_thong_tin(ctx).map_or_else(|| "máy này".to_owned(), |t| t.ten_pc),
            phien_ban: format!("Sao Mai {}", env!("CARGO_PKG_VERSION")),
            pham_vi: self.kt.muc_tieu.as_deref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
            kiem_thu_hoi: self.kt.thu_hoi,
        };
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(ghi_bao_cao(&dich, &dau, &ds).map(|()| dich));
            ctx.request_repaint();
        });
        self.kt.ghi = Some(rx);
    }

    fn nhan_bao_cao(&mut self, ctx: &egui::Context) {
        if let Some(rx) = &self.kt.hop_luu {
            match rx.try_recv() {
                Ok(Some(p)) => {
                    self.kt.hop_luu = None;
                    self.xuat_bao_cao_vao(p, ctx);
                }
                Ok(None) | Err(mpsc::TryRecvError::Disconnected) => self.kt.hop_luu = None,
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        if let Some(rx) = &self.kt.ghi {
            match rx.try_recv() {
                Ok(kq) => {
                    self.kt.ghi = None;
                    match kq {
                        Ok(p) => {
                            self.bao(format!("Đã lưu báo cáo: {}", p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()));
                            if self.kt.mo_sau_khi_luu {
                                crate::giao_dien::chon_thu_muc::mo_bang_he_dieu_hanh(&p);
                            }
                        }
                        Err(e) => self.bao(e),
                    }
                }
                Err(mpsc::TryRecvError::Disconnected) => self.kt.ghi = None,
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
    }

    /// Dòng Gần đây của lần kiểm tra: "Kiểm tra: a hợp lệ · b không hợp lệ".
    pub(crate) fn tinh_trang_kiem_tra(&self) -> Option<crate::giao_dien::gan_day::TinhTrang> {
        if !self.kt.da_kiem {
            return None;
        }
        let (a, b) = (self.kt.dem(NhomKq::HopLe), self.kt.dem(NhomKq::KhongHopLe));
        Some(crate::giao_dien::gan_day::TinhTrang { chu: format!("Kiểm tra: {a} hợp lệ · {b} không hợp lệ"), ..Default::default() })
    }
}

enum Viec {
    KiemLai(PathBuf),
    Dung,
    XuatBaoCao,
}
