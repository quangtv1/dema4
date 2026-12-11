//! Cấu hình › Kho đám mây › Google Sheet: danh sách Sheet dùng chung mọi profile Bóc tách; thêm / sửa / xoá qua hộp
//! riêng. Service account: đường dẫn file khoá trong cấu hình; Apps Script: URL Web app + mã bí mật trong `khoa_cache`
//! (`sh:<mã>`, `sh:<mã>:bi_mat`), không vào file cấu hình. Tab ghi chọn ở từng profile.

use std::collections::BTreeMap;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::{Duration, Instant};

use eframe::egui::{self, RichText};

use super::khung::{self, NutKho, Viec};
use crate::chuc_nang::boc_tach::core::profile::{self as pf, SheetKho};
use crate::chung::cau_hinh::{CachGhiSheet, CauHinhBocTach};
use crate::giao_dien::bieu_tuong::{self as bt, BieuTuong};
use crate::giao_dien::chu_de::{co, khung as kh_co};

pub struct HopSheet {
    sua: Option<String>,
    s: SheetKho,
    url: String,
    bi_mat: String,
    ghi_thu: Option<Receiver<Result<String, String>>>,
    kq_ghi_thu: Option<Result<String, String>>,
    da_chep: bool,
    loi: Option<String>,
    mo_luc: Instant,
}

impl HopSheet {
    pub fn them() -> Self {
        let s = SheetKho { ma: String::new(), ten: "Google Sheet".into(), link: String::new(), cach: CachGhiSheet::ServiceAccount, file_khoa: String::new() };
        Self { sua: None, s, url: String::new(), bi_mat: String::new(), ghi_thu: None, kq_ghi_thu: None, da_chep: false, loi: None, mo_luc: Instant::now() }
    }

    pub fn sua(s: &SheetKho, khoa: &BTreeMap<String, String>) -> Self {
        let (url, bi_mat) = pf::khoa_sheet(khoa, &s.ma);
        Self { sua: Some(s.ma.clone()), s: s.clone(), url: url.into(), bi_mat: bi_mat.into(), ghi_thu: None, kq_ghi_thu: None, da_chep: false, loi: None, mo_luc: Instant::now() }
    }

    fn kiem(&self) -> Option<String> {
        if self.s.ten.trim().is_empty() {
            return Some("Nhập tên".into());
        }
        if self.s.link.trim().is_empty() {
            return Some("Dán link Google Sheet".into());
        }
        match self.s.cach {
            CachGhiSheet::ServiceAccount if self.s.file_khoa.trim().is_empty() => Some("Chọn file khoá JSON service account".into()),
            CachGhiSheet::AppsScript if self.url.trim().is_empty() => Some("Dán URL Web app của Apps Script".into()),
            _ => None,
        }
    }

    /// Khoá tạm của bản nháp (để ghi thử trước khi Lưu).
    fn khoa_nhap(&self) -> BTreeMap<String, String> {
        let ma = if self.s.ma.is_empty() { "nhap" } else { self.s.ma.as_str() };
        BTreeMap::from([(pf::ten_khoa_sheet(ma), self.url.trim().to_string()), (pf::ten_khoa_sheet_bi_mat(ma), self.bi_mat.trim().to_string())])
    }

    fn bat_ghi_thu(&mut self, ctx: &egui::Context) {
        let mut s = self.s.clone();
        if s.ma.is_empty() {
            s.ma = "nhap".into();
        }
        let (khoa, ctx) = (self.khoa_nhap(), ctx.clone());
        let (gui, nhan) = mpsc::channel();
        std::thread::spawn(move || {
            use crate::chuc_nang::boc_tach::core::{excel, loai_tai_lieu};
            let kq = crate::chuc_nang::boc_tach::gui::ket_qua::tao_dich_sheet_kho(&s, &khoa, excel::TAB).and_then(|d| {
                let loai = &loai_tai_lieu::co_san()[0];
                let tieu_de = excel::tieu_de(loai, true);
                let mut dong = vec![String::new(); tieu_de.len()];
                dong[0] = format!("Ghi thử sohoa-sm · {}", chrono::Local::now().format("%d/%m/%Y %H:%M"));
                d.them(&tieu_de, &[dong]).map(|_| excel::TAB.to_string())
            });
            let _ = gui.send(kq);
            ctx.request_repaint();
        });
        self.kq_ghi_thu = None;
        self.ghi_thu = Some(nhan);
    }

    fn nhan_ghi_thu(&mut self, ctx: &egui::Context) {
        let Some(n) = &self.ghi_thu else { return };
        match n.try_recv() {
            Ok(kq) => {
                self.kq_ghi_thu = Some(kq);
                self.ghi_thu = None;
            }
            Err(TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(100)),
            Err(TryRecvError::Disconnected) => self.ghi_thu = None,
        }
    }
}

/// Vẽ hộp; `Some(Some(mã))` = đã lưu, `Some(None)` = đóng không lưu.
pub fn ve_hop(ctx: &egui::Context, hop: &mut HopSheet, ch: &mut CauHinhBocTach, khoa: &mut BTreeMap<String, String>) -> Option<Option<String>> {
    hop.nhan_ghi_thu(ctx);
    let dang = hop.ghi_thu.is_some();
    let mut ghi_thu = false;
    let tieu_de = if hop.sua.is_some() { "Sửa Google Sheet" } else { "Thêm Google Sheet" };
    let viec = khung::hop(
        ctx,
        "kho_sheet_hop",
        tieu_de,
        |ui, rh| {
            let s = &mut hop.s;
            khung::truong(ui, rh, "Tên", |ui| {
                ui.add(khung::o_nhap(rh, &mut s.ten).desired_width(ui.available_width()));
            });
            khung::truong(ui, rh, "Link Sheet", |ui| {
                ui.add(khung::o_nhap(rh, &mut s.link).desired_width(ui.available_width()).hint_text("https://docs.google.com/spreadsheets/d/…/edit"));
            });
            khung::truong(ui, rh, "Cách ghi", |ui| {
                ui.horizontal(|ui| {
                    ui.radio_value(&mut s.cach, CachGhiSheet::ServiceAccount, "Khoá service account");
                    ui.radio_value(&mut s.cach, CachGhiSheet::AppsScript, "Apps Script");
                });
            });
            match s.cach {
                CachGhiSheet::ServiceAccount => {
                    khung::truong(ui, rh, "File khoá JSON", |ui| {
                        ui.horizontal(|ui| {
                            ui.add(khung::o_nhap(rh, &mut s.file_khoa).desired_width(ui.available_width() - kh_co(64.0)).hint_text("Service account (.json)"));
                            if ui.button("Chọn…").clicked() {
                                if let Some(p) = rfd::FileDialog::new().add_filter("Khoá JSON", &["json"]).pick_file() {
                                    s.file_khoa = p.display().to_string();
                                }
                            }
                        });
                        match crate::chuc_nang::boc_tach::gui::cau_hinh::email_service_account(&s.file_khoa) {
                            Some(email) => {
                                ui.horizontal_wrapped(|ui| {
                                    khung::ghi_chu(ui, rh, &format!("Chia sẻ Sheet cho {email} quyền Biên tập"), khung::mau_phu(rh));
                                    if ui.small_button("Chép email").clicked() {
                                        ui.ctx().copy_text(email.clone());
                                    }
                                });
                            }
                            None if !s.file_khoa.trim().is_empty() => khung::ghi_chu(ui, rh, "Không đọc được email trong file khoá (cần file JSON service account)", khung::mau_loi(rh)),
                            None => {}
                        }
                    });
                }
                CachGhiSheet::AppsScript => {
                    khung::truong(ui, rh, "URL Web app", |ui| {
                        ui.add(khung::o_nhap(rh, &mut hop.url).desired_width(ui.available_width()).hint_text("https://script.google.com/macros/s/…/exec"));
                    });
                    khung::truong(ui, rh, "Mã bí mật", |ui| {
                        ui.add(khung::o_nhap(rh, &mut hop.bi_mat).password(true).desired_width(ui.available_width()).hint_text("Trùng BI_MAT trong script"));
                        ui.horizontal_wrapped(|ui| {
                            khung::ghi_chu(ui, rh, "Dán script mẫu vào Sheet (Tiện ích › Apps Script), triển khai Web app rồi dán URL.", khung::mau_phu(rh));
                            if ui.small_button(if hop.da_chep { "Đã chép" } else { "Chép script mẫu" }).clicked() {
                                ui.ctx().copy_text(crate::chuc_nang::boc_tach::gui::cau_hinh::SCRIPT_MAU.to_string());
                                hop.da_chep = true;
                            }
                        });
                    });
                }
            }
            khung::truong(ui, rh, "", |ui| {
                ui.horizontal_wrapped(|ui| {
                    if ui.add_enabled(!dang, egui::Button::new(if dang { "Đang ghi…" } else { "Ghi thử 1 dòng" })).on_hover_text("Ghi 1 dòng thử vào tab Kết quả để kiểm tra quyền ghi").clicked() {
                        ghi_thu = true;
                    }
                    match &hop.kq_ghi_thu {
                        Some(Ok(tab)) => khung::ghi_chu(ui, rh, &format!("Đã ghi vào tab {tab}"), khung::mau_ok(rh)),
                        Some(Err(e)) => khung::ghi_chu(ui, rh, e, khung::mau_loi(rh)),
                        None => {}
                    }
                });
            });
            if let Some(l) = &hop.loi {
                khung::ghi_chu(ui, rh, l, khung::mau_loi(rh));
            }
        },
        "Tab ghi chọn ở từng profile (trống = tên thư mục nguồn).",
        &[NutKho::phu("Huỷ"), NutKho::chinh("Lưu", !dang)],
    );
    if ghi_thu {
        hop.bat_ghi_thu(ctx);
    }
    match viec {
        Some(Viec::Dong | Viec::Nut(0)) if hop.mo_luc.elapsed() > Duration::from_millis(150) => Some(None),
        Some(Viec::Nut(1)) => {
            if let Some(l) = hop.kiem() {
                hop.loi = Some(l);
                return None;
            }
            Some(Some(luu(hop, ch, khoa)))
        }
        _ => None,
    }
}

fn luu(hop: &HopSheet, ch: &mut CauHinhBocTach, khoa: &mut BTreeMap<String, String>) -> String {
    let mut s = hop.s.clone();
    s.ten = s.ten.trim().into();
    s.link = s.link.trim().into();
    s.ma = match &hop.sua {
        Some(ma) => ma.clone(),
        None => pf::ma_moi("s", &mut ch.ma_tiep),
    };
    match ch.ds_sheet.iter_mut().find(|x| x.ma == s.ma) {
        Some(x) => *x = s.clone(),
        None => ch.ds_sheet.push(s.clone()),
    }
    let (k_url, k_bm) = (pf::ten_khoa_sheet(&s.ma), pf::ten_khoa_sheet_bi_mat(&s.ma));
    if s.cach == CachGhiSheet::AppsScript && !hop.url.trim().is_empty() {
        khoa.insert(k_url, hop.url.trim().into());
        khoa.insert(k_bm, hop.bi_mat.trim().into());
    } else {
        khoa.remove(&k_url);
        khoa.remove(&k_bm);
    }
    s.ma
}

/// Xoá Sheet khỏi Kho, khỏi mọi profile và xoá khoá Apps Script của nó.
pub fn xoa(ch: &mut CauHinhBocTach, khoa: &mut BTreeMap<String, String>, ma: &str) {
    ch.ds_sheet.retain(|s| s.ma != ma);
    for p in &mut ch.ds_profile {
        p.sheet.retain(|s| s.ma != ma);
    }
    khoa.remove(&pf::ten_khoa_sheet(ma));
    khoa.remove(&pf::ten_khoa_sheet_bi_mat(ma));
}

#[derive(Default)]
pub struct TrangThaiSheet {
    pub hop: Option<HopSheet>,
    hoi_xoa: Option<String>,
}

pub fn ve_the(ui: &mut egui::Ui, st: &mut TrangThaiSheet, ch: &mut CauHinhBocTach, khoa: &mut BTreeMap<String, String>) {
    if let Some(hop) = &mut st.hop {
        if ve_hop(ui.ctx(), hop, ch, khoa).is_some() {
            st.hop = None;
        }
    }
    let rh = khung::la_red_hat(ui.ctx());
    let mut them = false;
    let mut viec: Option<(String, bool)> = None;
    crate::chuc_nang::cau_hinh::gui::the_tuy_bien(
        ui,
        |ui| {
            ui.label(RichText::new("Google Sheet").size(co(14.0)).strong().color(khung::mau_chinh(rh)));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                them = ui.button("+ Thêm Google Sheet").clicked();
            });
        },
        |ui| {
            if ch.ds_sheet.is_empty() {
                khung::ghi_chu(ui, rh, "Chưa có Google Sheet nào.", khung::mau_phu(rh));
            }
            for s in ch.ds_sheet.clone() {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    let (r, _) = ui.allocate_exact_size(egui::vec2(20.0, 20.0), egui::Sense::hover());
                    bt::ve(ui.painter(), r, BieuTuong::BangKetQua, khung::mau_chinh(rh));
                    let rong_chu = (ui.available_width() - kh_co(190.0)).max(120.0);
                    ui.allocate_ui_with_layout(egui::vec2(rong_chu, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                        ui.set_width(rong_chu);
                        ui.spacing_mut().item_spacing.y = 1.0;
                        ui.add(egui::Label::new(RichText::new(&s.ten).strong().color(khung::mau_chinh(rh))).truncate());
                        ui.add(egui::Label::new(RichText::new(&s.link).size(co(11.5)).color(khung::mau_phu(rh))).truncate());
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let (nut, _) = egui::containers::menu::MenuButton::from_button(egui::Button::new("⋯").min_size(egui::vec2(26.0, 24.0))).ui(ui, |ui| {
                            if ui.button("Sửa…").clicked() {
                                viec = Some((s.ma.clone(), false));
                                ui.close();
                            }
                            if ui.button(RichText::new("Xoá Google Sheet…").color(khung::mau_loi(rh))).clicked() {
                                viec = Some((s.ma.clone(), true));
                                ui.close();
                            }
                        });
                        nut.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Hành động"));
                        if ui.add(egui::Button::new("✎").min_size(egui::vec2(26.0, 24.0))).on_hover_text("Sửa").clicked() {
                            viec = Some((s.ma.clone(), false));
                        }
                        ui.label(RichText::new(if s.cach == CachGhiSheet::AppsScript { "Apps Script" } else { "Service account" }).size(co(12.0)).color(khung::mau_phu(rh)));
                    });
                });
                if st.hoi_xoa.as_deref() == Some(s.ma.as_str()) {
                    let dung: Vec<String> = ch.ds_profile.iter().filter(|p| p.sheet.iter().any(|x| x.ma == s.ma)).map(|p| p.ten.clone()).collect();
                    ui.horizontal_wrapped(|ui| {
                        let chu = if dung.is_empty() { format!("Xoá {}?", s.ten) } else { format!("Xoá {}? Sẽ gỡ khỏi profile: {}", s.ten, dung.join(", ")) };
                        ui.label(RichText::new(chu).size(co(12.0)).color(khung::mau_loi(rh)));
                        if ui.button(RichText::new("Xoá").color(khung::mau_loi(rh))).clicked() {
                            xoa(ch, khoa, &s.ma);
                            st.hoi_xoa = None;
                        }
                        if ui.button("Huỷ").clicked() {
                            st.hoi_xoa = None;
                        }
                    });
                }
                ui.add_space(4.0);
            }
        },
    );
    if them {
        st.hop = Some(HopSheet::them());
    }
    match viec {
        Some((ma, false)) => {
            if let Some(s) = ch.ds_sheet.iter().find(|s| s.ma == ma) {
                st.hop = Some(HopSheet::sua(s, khoa));
            }
        }
        Some((ma, true)) => st.hoi_xoa = Some(ma),
        None => {}
    }
}
