//! Cấu hình › Kho đám mây › Tài khoản Google › "Thư mục Drive mặc định": profile chọn "Tạo Sheet mới" thì app tạo
//! Google Sheet trong thư mục này (lần chạy đầu).
//!
//! Cách chính: Đăng nhập Google qua trình duyệt rồi bấm chọn thư mục (My Drive / Drive dùng chung / thư mục con),
//! Huỷ / Lưu — giống chọn thư mục trên Kho lưu trữ. Cách cũ (nâng cao): khoá service account + dán link thư mục trong
//! Drive dùng chung (service account không có dung lượng My Drive), email service account là Người quản lý nội dung.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui::{self, RichText};

use super::khung::{self, NutKho, Viec};
use crate::chuc_nang::boc_tach::core::profile::ThuMucDrive;
use crate::chung::cau_hinh::CauHinhBocTach;
use crate::chung::google_drive::{self as gd, MucDrive};

/// Kết quả chạy nền nhận qua kênh.
type Cho<T> = Option<Receiver<Result<T, String>>>;

fn chay_nen<T: Send + 'static>(ctx: &egui::Context, f: impl FnOnce() -> Result<T, String> + Send + 'static) -> Receiver<Result<T, String>> {
    let (gui, nhan) = mpsc::channel();
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        let _ = gui.send(f());
        ctx.request_repaint();
    });
    nhan
}

/// Lấy kết quả nếu đã xong (kênh đóng mà không có kết quả = lỗi).
fn nhan_nen<T>(cho: &mut Cho<T>, ctx: &egui::Context) -> Option<Result<T, String>> {
    let n = cho.as_ref()?;
    match n.try_recv() {
        Ok(kq) => {
            *cho = None;
            Some(kq)
        }
        Err(TryRecvError::Empty) => {
            ctx.request_repaint_after(Duration::from_millis(120));
            None
        }
        Err(TryRecvError::Disconnected) => {
            *cho = None;
            Some(Err("Tác vụ nền dừng bất thường".into()))
        }
    }
}

/// Cấu hình cũ chỉ nhớ tên thư mục cuối (vd "sohoa-sm"): hỏi Drive đủ thư mục cha một lần rồi ghi lại tên dạng
/// `My Drive\…` / `Shared Drive\<Drive>\…`. Gọi mỗi khung hình ở nơi hiện thư mục; tự bỏ qua khi tên đã đủ.
#[derive(Default)]
pub struct LamDayDuong {
    cho: Cho<String>,
    /// Link đã hỏi (thành công hay lỗi) — không hỏi lại mỗi khung hình.
    da_hoi: String,
}

impl LamDayDuong {
    /// Trả `true` khi vừa cập nhật `d.ten` (nơi gọi lưu cấu hình nếu cần).
    pub fn ve(&mut self, ctx: &egui::Context, d: &mut ThuMucDrive) -> bool {
        if let Some(kq) = nhan_nen(&mut self.cho, ctx) {
            if let Ok(t) = kq {
                if !t.is_empty() && d.link.trim() == self.da_hoi {
                    d.ten = t;
                    return true;
                }
            }
            return false;
        }
        let link = d.link.trim();
        let du = ["My Drive", "Shared Drive"].iter().any(|g| d.ten.strip_prefix(g).is_some_and(|s| s.starts_with(['/', '\\']))) || d.ten.trim() == "My Drive";
        if du || link.is_empty() || d.email.trim().is_empty() || self.cho.is_some() || self.da_hoi == link {
            return false;
        }
        let Some(id) = crate::chuc_nang::boc_tach::core::sheet::id_thu_muc(link) else { return false };
        self.da_hoi = link.to_string();
        let email = d.email.clone();
        self.cho = Some(chay_nen(ctx, move || {
            let tk = crate::chung::google_oauth::token_email(&email)?;
            let phan = gd::duong_thu_muc(&tk, &id)?;
            Ok(super::sheet::duong_drive(&phan.iter().map(String::as_str).collect::<Vec<_>>()))
        }));
        false
    }
}

/// Duyệt Drive của tài khoản đã đăng nhập: `duong` = [Drive, thư mục, thư mục con…] đang mở (rỗng = danh sách Drive).
struct DuyetDrive {
    email: String,
    duong: Vec<MucDrive>,
    ds: Vec<MucDrive>,
    tai: Cho<Vec<MucDrive>>,
    loi: Option<String>,
    /// Ô tên thư mục mới đang mở.
    ten_moi: Option<String>,
    tao: Cho<MucDrive>,
}

impl DuyetDrive {
    fn moi(ctx: &egui::Context, email: String) -> Self {
        let mut d = Self { email, duong: Vec::new(), ds: Vec::new(), tai: None, loi: None, ten_moi: None, tao: None };
        d.tai_lai(ctx);
        d
    }

    fn tai_lai(&mut self, ctx: &egui::Context) {
        let email = self.email.clone();
        let cha = self.duong.last().map(|m| m.id.clone());
        self.loi = None;
        self.tai = Some(chay_nen(ctx, move || {
            let tk = crate::chung::google_oauth::token_email(&email)?;
            match cha {
                None => gd::ds_drive(&tk),
                Some(c) => gd::ds_thu_muc(&tk, &c),
            }
        }));
    }

    fn ten_duong(&self) -> String {
        self.duong.iter().map(|m| m.ten.as_str()).collect::<Vec<_>>().join(" / ")
    }
}

enum CheDo {
    /// Chưa đăng nhập (hoặc phiên hết hạn): nút Đăng nhập Google; `cho` = đang chờ trình duyệt (cờ huỷ).
    DangNhap { cho: Cho<crate::chung::google_oauth::PhienGoogle>, huy: Arc<AtomicBool>, loi: Option<String> },
    Duyet(DuyetDrive),
    /// Cách cũ: khoá service account + link thư mục.
    KhoaSa,
}

pub struct HopDrive {
    che_do: CheDo,
    d: ThuMucDrive,
    /// Kiểm tra đang chạy → tên thư mục.
    kiem: Option<Receiver<Result<String, String>>>,
    kq_kiem: Option<Result<(), String>>,
    luu_sau_kiem: bool,
    focus_link: bool,
    mo_luc: Instant,
}

impl HopDrive {
    /// Mở hộp: đã đăng nhập → duyệt Drive; cấu hình cũ dùng service account (có link, chưa có tài khoản) → cách cũ;
    /// còn lại → Đăng nhập Google.
    pub fn moi(ctx: &egui::Context, ch: &CauHinhBocTach) -> Self {
        let mut d = ch.drive_sheet.clone();
        if d.file_khoa.trim().is_empty() {
            d.file_khoa = ch.khoa_sa_co_san().unwrap_or_default();
        }
        let focus_link = d.link.trim().is_empty();
        let che_do = if crate::chung::google_oauth::phien_da_luu(&d.email).is_some() {
            CheDo::Duyet(DuyetDrive::moi(ctx, d.email.clone()))
        } else if d.email.trim().is_empty() && !d.link.trim().is_empty() {
            CheDo::KhoaSa
        } else {
            CheDo::DangNhap { cho: None, huy: Arc::new(AtomicBool::new(false)), loi: None }
        };
        Self { che_do, d, kiem: None, kq_kiem: None, luu_sau_kiem: false, focus_link, mo_luc: Instant::now() }
    }

    fn mo_dang_nhap(&mut self) {
        self.che_do = CheDo::DangNhap { cho: None, huy: Arc::new(AtomicBool::new(false)), loi: None };
    }

    fn bat_kiem(&mut self, ctx: &egui::Context) {
        let (khoa, link, ctx) = (self.d.file_khoa.trim().to_string(), self.d.link.trim().to_string(), ctx.clone());
        let (gui, nhan) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = gui.send(crate::chuc_nang::boc_tach::core::sheet::kiem_tra_thu_muc(&khoa, &link));
            ctx.request_repaint();
        });
        self.kq_kiem = None;
        self.kiem = Some(nhan);
    }

    /// `true` = vừa kiểm được và đang chờ lưu.
    fn nhan_kiem(&mut self, ctx: &egui::Context) -> bool {
        let Some(n) = &self.kiem else { return false };
        match n.try_recv() {
            Ok(Ok(ten)) => {
                self.kiem = None;
                self.d.ten = ten;
                self.kq_kiem = Some(Ok(()));
                std::mem::take(&mut self.luu_sau_kiem)
            }
            Ok(Err(e)) => {
                self.kiem = None;
                self.luu_sau_kiem = false;
                self.kq_kiem = Some(Err(e));
                false
            }
            Err(TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(100));
                false
            }
            Err(TryRecvError::Disconnected) => {
                self.kiem = None;
                false
            }
        }
    }
}

/// Vẽ hộp; `true` = đóng (đã lưu vào `ch` hoặc huỷ).
pub fn ve_hop(ctx: &egui::Context, hop: &mut HopDrive, ch: &mut CauHinhBocTach) -> bool {
    match hop.che_do {
        CheDo::DangNhap { .. } => return ve_dang_nhap(ctx, hop, ch),
        CheDo::Duyet(_) => return ve_duyet(ctx, hop, ch),
        CheDo::KhoaSa => {}
    }
    let mut doi_dang_nhap = false;
    let luu_ngay = hop.nhan_kiem(ctx);
    let mut kiem = false;
    let mut bo = false;
    let link_ok = crate::chuc_nang::boc_tach::core::sheet::id_thu_muc(&hop.d.link).is_some();
    let viec = khung::hop(
        ctx,
        "kho_drive_hop",
        "Thư mục Drive mặc định — khoá service account",
        |ui, rh| {
            let d = &mut hop.d;
            khung::ghi_chu(ui, rh, "Profile chọn «Tạo Sheet mới» thì app tạo Google Sheet trong thư mục này ở lần chạy đầu; Sheet cùng tên đã có thì ghi tiếp vào đó.", khung::mau_phu(rh));
            khung::truong(ui, rh, "1 · Link thư mục", |ui| {
                let r = ui.add(khung::o_nhap(rh, &mut d.link).desired_width(ui.available_width()).hint_text("https://drive.google.com/drive/folders/…"));
                if std::mem::take(&mut hop.focus_link) {
                    r.request_focus();
                }
                if r.changed() {
                    hop.kq_kiem = None;
                }
                khung::ghi_chu(ui, rh, "Thư mục phải nằm trong Drive dùng chung (Shared drive) — service account không có dung lượng My Drive.", khung::mau_phu(rh));
            });
            khung::truong(ui, rh, "2 · Thêm thành viên", |ui| {
                match crate::chuc_nang::boc_tach::gui::cau_hinh::email_service_account(&d.file_khoa) {
                    Some(email) => {
                        ui.horizontal_wrapped(|ui| {
                            khung::ghi_chu(ui, rh, "Drive dùng chung › Quản lý thành viên, thêm", khung::mau_phu(rh));
                            ui.label(RichText::new(&email).strong());
                            khung::ghi_chu(ui, rh, "vai trò Người quản lý nội dung", khung::mau_phu(rh));
                        });
                        ui.horizontal(|ui| {
                            if ui.button("Chép email").clicked() {
                                ui.ctx().copy_text(email.clone());
                            }
                            if ui.add_enabled(link_ok, egui::Button::new("Mở thư mục ↗")).clicked() {
                                ui.ctx().open_url(egui::OpenUrl::new_tab(d.link.trim()));
                            }
                        });
                    }
                    None if !d.file_khoa.trim().is_empty() => khung::ghi_chu(ui, rh, "Không đọc được email trong file khoá (cần file JSON service account)", khung::mau_loi(rh)),
                    None => khung::ghi_chu(ui, rh, "Chưa có khoá service account — chọn file khoá JSON bên dưới", khung::mau_loi(rh)),
                }
                ui.horizontal(|ui| {
                    let ten = std::path::Path::new(d.file_khoa.trim()).file_name().map(|t| t.to_string_lossy().into_owned()).unwrap_or_else(|| "chưa chọn".into());
                    khung::ghi_chu(ui, rh, &format!("Khoá: {ten}"), khung::mau_phu(rh));
                    if ui.small_button(if d.file_khoa.trim().is_empty() { "Chọn file khoá…" } else { "Đổi…" }).clicked() {
                        if let Some(p) = rfd::FileDialog::new().add_filter("Khoá JSON", &["json"]).pick_file() {
                            d.file_khoa = p.display().to_string();
                            hop.kq_kiem = None;
                        }
                    }
                });
            });
            khung::truong(ui, rh, "3 · Kiểm tra", |ui| {
                ui.horizontal_wrapped(|ui| {
                    let cho = hop.kiem.is_some();
                    if ui.add_enabled(!cho && link_ok && !d.file_khoa.trim().is_empty(), egui::Button::new(if cho { "Đang kiểm tra…" } else { "Kiểm tra" })).on_hover_text("Đọc thư mục, xem có trong Drive dùng chung và được thêm file không").clicked() {
                        kiem = true;
                    }
                    match &hop.kq_kiem {
                        Some(Ok(())) => khung::ghi_chu(ui, rh, &format!("✓ Tạo được Sheet trong «{}»", d.ten), khung::mau_ok(rh)),
                        Some(Err(e)) => khung::ghi_chu(ui, rh, e, khung::mau_loi(rh)),
                        None => {}
                    }
                });
            });
            ui.horizontal(|ui| {
                if ui.link("Đăng nhập Google thay cho khoá service account").clicked() {
                    doi_dang_nhap = true;
                }
                if !ch.drive_sheet.link.trim().is_empty() && ui.link("Bỏ thư mục Drive").clicked() {
                    bo = true;
                }
            });
        },
        "Lưu sẽ tự Kiểm tra nếu chưa kiểm.",
        &[NutKho::phu("Huỷ"), NutKho::chinh(if hop.luu_sau_kiem { "Đang kiểm…" } else { "Lưu" }, hop.kiem.is_none())],
    );
    if kiem {
        hop.bat_kiem(ctx);
    }
    if doi_dang_nhap {
        hop.mo_dang_nhap();
        return false;
    }
    if bo {
        ch.drive_sheet = ThuMucDrive::default();
        return true;
    }
    if luu_ngay {
        ch.drive_sheet = hop.d.clone();
        return true;
    }
    match viec {
        Some(Viec::Dong | Viec::Nut(0)) => hop.mo_luc.elapsed() > Duration::from_millis(150),
        Some(Viec::Nut(1)) => {
            if !link_ok {
                hop.kq_kiem = Some(Err("Dán link thư mục Drive".into()));
            } else if hop.d.file_khoa.trim().is_empty() {
                hop.kq_kiem = Some(Err("Chọn file khoá JSON service account".into()));
            } else if hop.kq_kiem == Some(Ok(())) {
                ch.drive_sheet = hop.d.clone();
                return true;
            } else {
                hop.luu_sau_kiem = true;
                hop.bat_kiem(ctx);
            }
            false
        }
        _ => false,
    }
}

/// Hộp Đăng nhập Google: mở trình duyệt, chờ người dùng cho phép (Huỷ được), xong chuyển sang duyệt thư mục.
fn ve_dang_nhap(ctx: &egui::Context, hop: &mut HopDrive, ch: &mut CauHinhBocTach) -> bool {
    let CheDo::DangNhap { cho, huy, loi } = &mut hop.che_do else { return false };
    if let Some(kq) = nhan_nen(cho, ctx) {
        match kq {
            Ok(p) => {
                // Đổi tài khoản: thư mục cũ có thể không thuộc tài khoản mới → chọn lại
                if !ch.drive_sheet.email.eq_ignore_ascii_case(&p.email) {
                    ch.drive_sheet = ThuMucDrive { email: p.email.clone(), file_khoa: ch.drive_sheet.file_khoa.clone(), ..Default::default() };
                }
                hop.d = ch.drive_sheet.clone();
                hop.che_do = CheDo::Duyet(DuyetDrive::moi(ctx, p.email));
                return false;
            }
            Err(e) => *loi = Some(e),
        }
    }
    let dang_cho = cho.is_some();
    let mut dung_sa = false;
    let viec = khung::hop(
        ctx,
        "kho_drive_dang_nhap",
        "Đăng nhập Google",
        |ui, rh| {
            khung::ghi_chu(ui, rh, "App mở trang đăng nhập Google trên trình duyệt. Chọn tài khoản và bấm Cho phép, rồi quay lại đây chọn thư mục lưu Google Sheet kết quả.", khung::mau_phu(rh));
            if !ch.drive_sheet.email.trim().is_empty() {
                khung::ghi_chu(ui, rh, &format!("Tài khoản trước: {} (phiên đã hết hạn hoặc đã đăng xuất)", ch.drive_sheet.email), khung::mau_phu(rh));
            }
            if dang_cho {
                ui.horizontal(|ui| {
                    ui.spinner();
                    khung::ghi_chu(ui, rh, "Đang chờ đăng nhập trên trình duyệt… (tối đa 5 phút)", khung::mau_chinh(rh));
                });
            }
            if let Some(e) = loi.as_deref() {
                khung::ghi_chu(ui, rh, e, khung::mau_loi(rh));
            }
            ui.add_space(4.0);
            if ui.link("Dùng khoá service account (nâng cao)").on_hover_text("Cách cũ: file khoá JSON + thư mục trong Drive dùng chung").clicked() {
                dung_sa = true;
            }
        },
        "App chỉ xin quyền Google Drive (duyệt thư mục, tạo / ghi Sheet) và email tài khoản.",
        &[NutKho::phu("Huỷ"), NutKho::chinh(if dang_cho { "Đang chờ…" } else { "Đăng nhập Google" }, !dang_cho)],
    );
    if dung_sa {
        huy.store(true, Ordering::Relaxed);
        hop.che_do = CheDo::KhoaSa;
        return false;
    }
    match viec {
        Some(Viec::Dong | Viec::Nut(0)) if hop.mo_luc.elapsed() > Duration::from_millis(150) => {
            huy.store(true, Ordering::Relaxed);
            true
        }
        Some(Viec::Nut(1)) => {
            *loi = None;
            let h = Arc::new(AtomicBool::new(false));
            *huy = h.clone();
            *cho = Some(chay_nen(ctx, move || crate::chung::google_oauth::dang_nhap_luu(&h)));
            false
        }
        _ => false,
    }
}

/// Hộp duyệt Drive: bấm Drive / thư mục để vào, đường dẫn phía trên để lùi; Lưu = thư mục đang mở.
fn ve_duyet(ctx: &egui::Context, hop: &mut HopDrive, ch: &mut CauHinhBocTach) -> bool {
    let CheDo::Duyet(dv) = &mut hop.che_do else { return false };
    if let Some(kq) = nhan_nen(&mut dv.tai, ctx) {
        match kq {
            Ok(ds) => dv.ds = ds,
            Err(e) => {
                dv.ds.clear();
                dv.loi = Some(e);
            }
        }
    }
    if let Some(kq) = nhan_nen(&mut dv.tao, ctx) {
        match kq {
            Ok(m) => {
                dv.ten_moi = None;
                dv.duong.push(m);
                dv.tai_lai(ctx);
            }
            Err(e) => dv.loi = Some(e),
        }
    }
    let mut vao: Option<MucDrive> = None;
    let mut lui: Option<usize> = None;
    let mut tao: Option<String> = None;
    let mut dang_xuat = false;
    let co_chon = !dv.duong.is_empty();
    let chan = if co_chon { format!("Lưu: Google Sheet tạo trong «{}»", dv.ten_duong()) } else { "Chọn My Drive hoặc một Drive dùng chung".to_string() };
    let viec = khung::hop(
        ctx,
        "kho_drive_duyet",
        "Chọn thư mục Google Drive",
        |ui, rh| {
            khung::truong(ui, rh, "Tài khoản", |ui| {
                ui.horizontal(|ui| {
                    ui.label(khung::chu(rh, &dv.email, khung::mau_chinh(rh)));
                    if khung::nut(ui, rh, "Đăng xuất", None, true).on_hover_text("Thu hồi quyền của app với tài khoản này và xoá khỏi máy").clicked() {
                        dang_xuat = true;
                    }
                });
            });
            // Đường dẫn: Drive / My Drive / 2026 — bấm để lùi
            khung::truong(ui, rh, "Đường dẫn", |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    let mut them = |ui: &mut egui::Ui, ten: &str, i: usize, cuoi: bool| {
                        if cuoi {
                            ui.label(khung::chu(rh, ten, khung::mau_chinh(rh)).strong());
                        } else if ui.add(egui::Button::new(khung::chu(rh, ten, crate::giao_dien::chu_de::MD_LINK)).frame(false)).on_hover_text("Về đây").clicked() {
                            lui = Some(i);
                        }
                    };
                    them(ui, "Drive", 0, dv.duong.is_empty());
                    for (i, m) in dv.duong.iter().enumerate() {
                        ui.label(khung::chu(rh, "/", khung::mau_phu(rh)));
                        them(ui, &m.ten, i + 1, i + 1 == dv.duong.len());
                    }
                });
            });
            let vien = if rh { crate::giao_dien::rh::VIEN } else { crate::giao_dien::chu_de::VIEN_NHAT };
            egui::Frame::new().stroke(egui::Stroke::new(1.0, vien)).corner_radius(if rh { 8 } else { 3 }).fill(egui::Color32::WHITE).show(ui, |ui| {
                ui.set_width(ui.available_width());
                let cao = crate::giao_dien::chu_de::khung(260.0);
                egui::ScrollArea::vertical().max_height(cao).min_scrolled_height(cao).auto_shrink([false, false]).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    let thong_bao = if dv.tai.is_some() {
                        Some(("Đang tải…", khung::mau_phu(rh)))
                    } else if let Some(e) = &dv.loi {
                        Some((e.as_str(), khung::mau_loi(rh)))
                    } else if dv.ds.is_empty() {
                        Some((if co_chon { "Không có thư mục con — bấm Lưu để chọn thư mục này" } else { "Không thấy Drive nào" }, khung::mau_phu(rh)))
                    } else {
                        None
                    };
                    if let Some((chu, mau)) = thong_bao {
                        ui.add_space(12.0);
                        ui.vertical_centered(|ui| ui.label(khung::chu(rh, chu, mau)));
                        return;
                    }
                    for m in &dv.ds {
                        let icon = if co_chon { "cd_thu_muc" } else { "pf_kho" };
                        let phu = if co_chon { "" } else if m.ten == "My Drive" { "Drive của tôi" } else { "Drive dùng chung" };
                        if super::duyet::hang(ui, rh, icon, &m.ten, phu, true, false).clicked() {
                            vao = Some(m.clone());
                        }
                    }
                });
            });
            if co_chon {
                match &mut dv.ten_moi {
                    None => {
                        if khung::nut(ui, rh, "+ Thư mục mới ở đây", None, dv.tai.is_none()).clicked() {
                            dv.ten_moi = Some(String::new());
                        }
                    }
                    Some(ten) => {
                        ui.horizontal(|ui| {
                            let r = ui.add_sized([220.0, khung::cao_o(ui.ctx(), rh)], khung::o_nhap(rh, ten).hint_text("Tên thư mục mới"));
                            r.request_focus();
                            let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                            let co_ten = !ten.trim().is_empty();
                            if khung::nut(ui, rh, if dv.tao.is_some() { "Đang tạo…" } else { "Tạo" }, None, dv.tao.is_none() && co_ten).clicked() || (enter && co_ten) {
                                tao = Some(ten.trim().to_string());
                            }
                            if khung::nut(ui, rh, "Huỷ", None, true).clicked() {
                                lui = lui.or(Some(dv.duong.len()));
                            }
                        });
                    }
                }
            }
        },
        &chan,
        &[NutKho::phu("Huỷ"), NutKho::chinh("Lưu", co_chon && dv.tai.is_none())],
    );
    if let Some(i) = lui {
        dv.ten_moi = None;
        if i < dv.duong.len() {
            dv.duong.truncate(i);
            dv.tai_lai(ctx);
        }
    }
    if let Some(m) = vao {
        dv.duong.push(m);
        dv.tai_lai(ctx);
    }
    if let (Some(ten), Some(cha)) = (tao, dv.duong.last().map(|m| m.id.clone())) {
        let email = dv.email.clone();
        dv.tao = Some(chay_nen(ctx, move || gd::tao_thu_muc(&crate::chung::google_oauth::token_email(&email)?, &cha, &ten)));
    }
    if dang_xuat {
        let email = dv.email.clone();
        std::thread::spawn(move || crate::chung::google_oauth::dang_xuat_email(&email));
        hop.mo_dang_nhap();
        return false;
    }
    match viec {
        Some(Viec::Dong | Viec::Nut(0)) => hop.mo_luc.elapsed() > Duration::from_millis(150),
        Some(Viec::Nut(1)) => {
            let Some(m) = dv.duong.last() else { return false };
            ch.drive_sheet.email = dv.email.clone();
            ch.drive_sheet.link = gd::link_thu_muc(&m.id);
            ch.drive_sheet.ten = super::sheet::duong_drive(&dv.duong.iter().map(|m| m.ten.as_str()).collect::<Vec<_>>());
            true
        }
        _ => false,
    }
}
