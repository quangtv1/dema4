//! Cấu hình › Kho đám mây › Tài khoản Google › "Thư mục Drive mặc định": profile chọn "Tạo Sheet mới" thì app tạo
//! Google Sheet trong thư mục này (lần chạy đầu) bằng khoá service account. Service account không có dung lượng My Drive
//! nên thư mục phải nằm trong Drive dùng chung, email service account là Người quản lý nội dung — Kiểm tra báo rõ.

use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::{Duration, Instant};

use eframe::egui::{self, RichText};

use super::khung::{self, NutKho, Viec};
use crate::chuc_nang::boc_tach::core::profile::ThuMucDrive;
use crate::chung::cau_hinh::CauHinhBocTach;

pub struct HopDrive {
    d: ThuMucDrive,
    /// Kiểm tra đang chạy → tên thư mục.
    kiem: Option<Receiver<Result<String, String>>>,
    kq_kiem: Option<Result<(), String>>,
    luu_sau_kiem: bool,
    focus_link: bool,
    mo_luc: Instant,
}

impl HopDrive {
    pub fn moi(ch: &CauHinhBocTach) -> Self {
        let mut d = ch.drive_sheet.clone();
        if d.file_khoa.trim().is_empty() {
            d.file_khoa = ch.khoa_sa_co_san().unwrap_or_default();
        }
        let focus_link = d.link.trim().is_empty();
        Self { d, kiem: None, kq_kiem: None, luu_sau_kiem: false, focus_link, mo_luc: Instant::now() }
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
    let luu_ngay = hop.nhan_kiem(ctx);
    let mut kiem = false;
    let mut bo = false;
    let link_ok = crate::chuc_nang::boc_tach::core::sheet::id_thu_muc(&hop.d.link).is_some();
    let viec = khung::hop(
        ctx,
        "kho_drive_hop",
        "Thư mục Drive mặc định",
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
            if !ch.drive_sheet.link.trim().is_empty() && ui.link("Bỏ thư mục Drive").clicked() {
                bo = true;
            }
        },
        "Lưu sẽ tự Kiểm tra nếu chưa kiểm.",
        &[NutKho::phu("Huỷ"), NutKho::chinh(if hop.luu_sau_kiem { "Đang kiểm…" } else { "Lưu" }, hop.kiem.is_none())],
    );
    if kiem {
        hop.bat_kiem(ctx);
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

/// Dòng thẻ Tài khoản Google: thư mục Drive đang đặt + nút đặt / sửa. `true` = bấm mở hộp.
pub fn dong_the(ui: &mut egui::Ui, ch: &CauHinhBocTach) -> bool {
    use crate::giao_dien::hang_ds as hd;
    let d = &ch.drive_sheet;
    let cot = super::sheet::COT_SHEET;
    let mut mo = false;
    hd::dong(ui, &cot, false, |c, ui| match c {
        0 => hd::o_icon_xam(ui, "pf_folder"),
        1 => {
            if d.link.trim().is_empty() {
                hd::ten2(ui, "Thư mục Drive mặc định", "Chưa đặt · Sheet tạo mới mỗi lần chạy nằm ở đây", None, false);
            } else {
                let ten = if d.ten.trim().is_empty() { "Thư mục Drive" } else { d.ten.trim() };
                hd::ten2(ui, &format!("Thư mục Drive mặc định: {ten}"), &d.link, None, false);
            }
        }
        2 => {
            if d.link.trim().is_empty() {
                hd::cham(ui, "Chưa đặt", None);
            } else {
                hd::cham(ui, "Service account", None);
            }
        }
        _ => {
            if hd::link(ui, if d.link.trim().is_empty() { "Đặt thư mục…" } else { "Sửa" }).clicked() {
                mo = true;
            }
        }
    });
    mo
}
