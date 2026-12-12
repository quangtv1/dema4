//! Đầu vào màn Bóc tách, chế độ "Mặc định": chọn ngay trên màn 1 nguồn (thư mục máy hoặc thư mục trên kho), 1 mô hình
//! trong Kho mô hình và nơi ghi (Excel và / hoặc 1 Google Sheet). Lựa chọn lưu vào `profile_nhanh` của Cấu hình nên lần
//! chạy dùng lại nguyên đường của profile. Kèm các việc của nút ✕ (bỏ profile / mô hình / nguồn để chọn lại).

use std::path::PathBuf;
use std::sync::mpsc::Receiver;

use eframe::egui;

use super::chon_profile::KieuO;
use super::ManBocTach;
use crate::chuc_nang::boc_tach::core::profile::{tim, GioiHan, MoHinhProfile, NguonProfile, SheetProfile, ViTriNguon, MA_NHANH};
use crate::chung::cau_hinh::CauHinhBocTach;

/// Việc chọn nguồn đang chờ ở chế độ Mặc định.
#[derive(Default)]
pub(crate) struct ChoNguonNhanh {
    /// Hộp chọn thư mục máy đang mở.
    thu_muc: Option<Receiver<Option<PathBuf>>>,
    /// Hộp duyệt kho đang mở để chọn nguồn cho chế độ Mặc định (không phải mở thư mục từ ngoài).
    pub(crate) kho: bool,
    /// Hộp chọn thư mục ghi Excel (Kết quả: Đường dẫn) đang mở.
    ket_qua: Option<Receiver<Option<PathBuf>>>,
    /// Hộp Google Sheet đang mở: (mã Sheet trong Kho, tab).
    /// Hộp chọn Sheet của chế độ nhanh đang mở: (link, tab).
    hop_sheet: Option<(String, String)>,
}

/// Nơi ghi kết quả của chế độ Mặc định (1 nơi).
#[derive(Clone, Copy, PartialEq, Eq)]
enum KieuKetQua {
    CanhGoc,
    DuongDan,
    Sheet,
}

impl KieuKetQua {
    fn cua(p: &crate::chuc_nang::boc_tach::core::profile::ProfileBocTach) -> Self {
        if !p.excel && p.sheet.iter().any(|s| s.bat) {
            Self::Sheet
        } else if !p.thu_muc_excel.trim().is_empty() {
            Self::DuongDan
        } else {
            Self::CanhGoc
        }
    }
}

impl ManBocTach {
    /// Nút "Nâng cao" của đầu vào trên máy đang xem: popup chọn gửi PDF / ảnh và trang đọc (ghi thẳng vào profile).
    pub(crate) fn nut_nang_cao_nguon(&mut self, ui: &mut egui::Ui, cfg: &mut CauHinhBocTach) -> bool {
        let tom_tat = self.nang_cao_nguon_mut(cfg).map(|nc| super::nang_cao_nguon::tom_tat(nc)).unwrap_or_default();
        let nut = crate::giao_dien::hang_ds::link(ui, "Nâng cao ▾").on_hover_text(format!("Gửi cho mô hình: {tom_tat}"));
        let mut doi = false;
        let khoa = self.dang_chay();
        egui::Popup::menu(&nut).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
            ui.set_min_width(560.0);
            ui.add_enabled_ui(!khoa, |ui| {
                if let Some(nc) = self.nang_cao_nguon_mut(cfg) {
                    doi = super::nang_cao_nguon::ve(ui, nc);
                }
            });
        });
        doi
    }

    /// Profile đang chọn có mô hình Gemini đang bật (mới hiện ô "Theo lô").
    pub(crate) fn co_gemini(&self, cfg: &CauHinhBocTach) -> bool {
        self.profile_hien_tai(cfg).is_some_and(|p| p.mo_hinh.iter().any(|m| m.bat && crate::chuc_nang::boc_tach::core::profile::tim(&cfg.ds_mo_hinh, &m.ma).is_some_and(|k| k.loai == crate::chuc_nang::boc_tach::core::profile::LoaiMoHinh::Gemini)))
    }

    /// Ô tick "Theo lô" của profile đang chọn (ghi thẳng vào profile, lưu cấu hình); trả `true` khi đổi.
    pub(crate) fn o_theo_lo(&mut self, ui: &mut egui::Ui, cfg: &mut CauHinhBocTach) -> bool {
        let Some(ma) = self.profile.clone() else { return false };
        let p = if ma == crate::chuc_nang::boc_tach::core::profile::MA_NHANH { Some(&mut cfg.profile_nhanh) } else { cfg.ds_profile.iter_mut().find(|p| p.ma == ma) };
        let Some(p) = p else { return false };
        let truoc = p.lo;
        ui.add_enabled_ui(!self.dang_chay(), |ui| {
            crate::giao_dien::khung_hop::o_tick(ui, &mut p.lo, "Theo lô")
                .on_hover_text("Gửi theo lô (Vertex AI batch): rẻ khoảng 50%, Google trả kết quả sau vài phút tới 24 giờ. Cần Gemini xác thực bằng file JSON và thư mục PDF trên bucket Google Cloud Storage.");
        });
        p.lo != truoc
    }

    /// ✕ ở ô Đầu vào (chế độ profile): bỏ profile đang chọn, màn trống chờ chọn lại.
    pub(crate) fn bo_profile(&mut self, cfg: &mut CauHinhBocTach, ctx: &egui::Context) -> bool {
        if self.dang_chay() {
            return false;
        }
        self.bo_chon = true;
        self.profile = None;
        self.ket_noi = None;
        self.nap_nguon(Vec::new(), cfg, ctx);
        let doi = !cfg.profile_chon.is_empty();
        cfg.profile_chon.clear();
        doi
    }

    /// ✕ ở ô Mô hình (chế độ Mặc định): bỏ mô hình để chọn lại.
    pub(crate) fn bo_mo_hinh_nhanh(&mut self, cfg: &mut CauHinhBocTach) -> bool {
        self.ket_noi = None;
        !std::mem::take(&mut cfg.profile_nhanh.mo_hinh).is_empty()
    }

    /// ✕ ở ô Nguồn: chế độ Mặc định bỏ nguồn; chế độ profile chuyển sang Mặc định (giữ mô hình của profile) để chọn nguồn khác.
    pub(crate) fn bo_nguon(&mut self, cfg: &mut CauHinhBocTach, ctx: &egui::Context) -> bool {
        if self.dang_chay() {
            return false;
        }
        if !self.che_do_nhanh() {
            let mh = self.profile_hien_tai(cfg).and_then(|p| p.mo_hinh.iter().find(|m| m.bat).cloned());
            if let Some(m) = mh {
                cfg.profile_nhanh.mo_hinh = vec![m];
            }
            cfg.profile_nhanh.nguon.clear();
            self.chon_profile(MA_NHANH, cfg, ctx);
            return true;
        }
        !std::mem::take(&mut cfg.profile_nhanh.nguon).is_empty()
    }

    /// Ô Mô hình (chế độ Mặc định): 1 mô hình trong Kho mô hình. Trả `true` khi đổi.
    pub(crate) fn o_mo_hinh_nhanh(&mut self, ui: &mut egui::Ui, cfg: &mut CauHinhBocTach, rong: f32, kieu: &KieuO) -> bool {
        let dang = cfg.profile_nhanh.mo_hinh.first().and_then(|m| tim(&cfg.ds_mo_hinh, &m.ma)).map(|k| format!("{} · {}", k.ten, k.model_dung()));
        let hien = match &dang {
            Some(t) => kieu.chu(t.clone()),
            None => kieu.chu("— Chọn mô hình đọc —").color(kieu.mo),
        };
        let mut chon = None;
        ui.set_max_width(rong + 1.0);
        let ph = egui::ComboBox::from_id_salt("bt_mo_hinh_nhanh").icon(crate::giao_dien::widget::mui_ten_chon).truncate().width(rong + 1.0).selected_text(hien).show_ui(ui, |ui| {
            for k in &cfg.ds_mo_hinh {
                let dang_chon = cfg.profile_nhanh.mo_hinh.first().is_some_and(|m| m.ma == k.ma);
                if ui.selectable_label(dang_chon, format!("{} · {}", k.ten, k.model_dung())).clicked() {
                    chon = Some((k.ma.clone(), k.loai));
                }
            }
            if cfg.ds_mo_hinh.is_empty() {
                ui.label(kieu.chu("Kho chưa có mô hình — thêm ở Cấu hình › Kho đám mây").color(kieu.mo));
            }
        });
        ph.response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, "Mô hình đọc"));
        let Some((ma, loai)) = chon else { return false };
        self.ket_noi = None;
        cfg.profile_nhanh.mo_hinh = vec![MoHinhProfile { ma, trong_so: 1, bat: true, gioi_han: GioiHan::tu_mau(&cfg.nang_cao, loai) }];
        // Đổi mô hình ở chế độ Mặc định: chạy từng file (1-1); muốn gửi theo lô thì tick lại "Theo lô"
        cfg.profile_nhanh.lo = false;
        true
    }

    /// Ô Nguồn (chế độ Mặc định): thư mục trên máy này hoặc thư mục trên một kho đã đăng nhập. Trả `true` khi Cấu hình đổi.
    pub(crate) fn o_nguon_nhanh(&mut self, ui: &mut egui::Ui, cfg: &mut CauHinhBocTach, rong: f32, kieu: &KieuO) -> bool {
        let mut doi = self.nhan_thu_muc_nhanh(cfg);
        let co_nguon = !cfg.profile_nhanh.nguon.is_empty();
        let (chu, _) = if co_nguon { self.chu_o_nguon() } else { ("— Chọn nguồn: thư mục trên máy hoặc trên kho —".to_string(), false) };
        let hien = if co_nguon { kieu.chu(chu) } else { kieu.chu(chu).color(kieu.mo) };
        let khoa = self.dang_chay() || self.dang_nap();
        let mut viec: Option<Option<String>> = None;
        ui.set_max_width(rong + 1.0);
        let ph = ui.add_enabled_ui(!khoa, |ui| {
            egui::ComboBox::from_id_salt("bt_nguon_nhanh").icon(crate::giao_dien::widget::mui_ten_chon).truncate().width(rong + 1.0).selected_text(hien).show_ui(ui, |ui| {
                if ui.selectable_label(false, "Thư mục trên máy này…").clicked() {
                    viec = Some(None);
                }
                for k in &cfg.kho {
                    if ui.selectable_label(false, format!("Thư mục trên {}…", k.ten)).clicked() {
                        viec = Some(Some(k.ma.clone()));
                    }
                }
            })
        });
        ph.inner.response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, "Nguồn"));
        match viec {
            Some(None) => self.cho_nhanh.thu_muc = Some(crate::giao_dien::chon_thu_muc::chon_thu_muc_nen("", ui.ctx())),
            Some(Some(ma)) => {
                self.cho_nhanh.kho = true;
                self.mo_hop_duyet(cfg, &ma);
            }
            None => {}
        }
        doi |= self.nhan_thu_muc_nhanh(cfg);
        doi
    }

    /// Nhận thư mục máy vừa chọn ở hộp chọn thư mục.
    fn nhan_thu_muc_nhanh(&mut self, cfg: &mut CauHinhBocTach) -> bool {
        let Some(n) = &self.cho_nhanh.thu_muc else { return false };
        match n.try_recv() {
            Ok(tm) => {
                self.cho_nhanh.thu_muc = None;
                let Some(tm) = tm else { return false };
                // Đổi thư mục giữ nguyên Nâng cao của đầu vào trên máy đang dùng
                let nang_cao = cfg.profile_nhanh.nguon.iter().find(|n| matches!(n.vi_tri, ViTriNguon::May { .. })).map(|n| n.nang_cao.clone()).unwrap_or_default();
                cfg.profile_nhanh.nguon = vec![NguonProfile { nang_cao, ..NguonProfile::moi(ViTriNguon::May { thu_muc: tm.display().to_string() }) }];
                true
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => false,
            Err(_) => {
                self.cho_nhanh.thu_muc = None;
                false
            }
        }
    }

    /// Ô "Kết quả" (chế độ Mặc định), cách làm như ô Ghi ra của Ký số: Cạnh gốc (Excel cạnh thư mục PDF trên máy) ·
    /// Đường dẫn… (chọn thư mục ghi Excel, bên phải hiện "path" mở thư mục) · Google Sheet… (hộp chọn Sheet + tab, bên phải
    /// hiện "sheet" mở trang tính). Trả `true` khi Cấu hình đổi.
    pub(crate) fn khoi_ket_qua_nhanh(&mut self, ui: &mut egui::Ui, cfg: &mut CauHinhBocTach, rong: f32) -> bool {
        let mut doi = self.nhan_thu_muc_ket_qua(cfg);
        let nguon_may = cfg.profile_nhanh.nguon.iter().all(|n| matches!(n.vi_tri, ViTriNguon::May { .. }));
        let kieu = KieuKetQua::cua(&cfg.profile_nhanh);
        let ten = |k: KieuKetQua| match k {
            KieuKetQua::CanhGoc => "Cạnh gốc",
            KieuKetQua::DuongDan => "Đường dẫn",
            KieuKetQua::Sheet => "Google Sheet",
        };
        let mut chon: Option<KieuKetQua> = None;
        let khoa = self.dang_chay();
        ui.add_enabled_ui(!khoa, |ui| {
            let ph = egui::ComboBox::from_id_salt("bt_ket_qua_nhanh").icon(crate::giao_dien::widget::mui_ten_chon).truncate().width(rong).selected_text(egui::RichText::new(ten(kieu)).font(crate::giao_dien::rh::chu(13.5))).show_ui(ui, |ui| {
                let r = ui.add_enabled(nguon_may, egui::Button::selectable(kieu == KieuKetQua::CanhGoc, ten(KieuKetQua::CanhGoc)));
                if r.on_hover_text("File Excel ghi cạnh thư mục PDF").on_disabled_hover_text("Nguồn trên kho không có thư mục trên máy: chọn Đường dẫn hoặc Google Sheet").clicked() {
                    chon = Some(KieuKetQua::CanhGoc);
                }
                if ui.selectable_label(kieu == KieuKetQua::DuongDan, "Đường dẫn…").on_hover_text("Chọn thư mục ghi file Excel").clicked() {
                    chon = Some(KieuKetQua::DuongDan);
                }
                if ui.selectable_label(kieu == KieuKetQua::Sheet, "Google Sheet…").on_hover_text("Chọn Google Sheet và tab sẽ ghi").clicked() {
                    chon = Some(KieuKetQua::Sheet);
                }
            });
            ph.response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, "Kết quả"));
        });
        match chon {
            Some(KieuKetQua::CanhGoc) => {
                let p = &mut cfg.profile_nhanh;
                p.excel = true;
                p.thu_muc_excel.clear();
                p.sheet.clear();
                doi = true;
            }
            // Chọn lại cùng kiểu cũng mở hộp: đổi thư mục / Sheet khác
            Some(KieuKetQua::DuongDan) => self.cho_nhanh.ket_qua = Some(crate::giao_dien::chon_thu_muc::chon_thu_muc_nen(&cfg.profile_nhanh.thu_muc_excel, ui.ctx())),
            Some(KieuKetQua::Sheet) => {
                let s = cfg.profile_nhanh.sheet.iter().find(|s| s.bat && !s.la_cu());
                self.cho_nhanh.hop_sheet = Some(s.map_or_else(Default::default, |s| (s.link.clone(), s.tab.clone())));
            }
            None => {}
        }
        match kieu {
            KieuKetQua::DuongDan => {
                let tm = cfg.profile_nhanh.thu_muc_excel.clone();
                if crate::giao_dien::hang_ds::link(ui, "path").on_hover_text(format!("Mở thư mục ghi Excel: {tm}")).clicked() {
                    crate::giao_dien::chon_thu_muc::mo_bang_he_dieu_hanh(std::path::Path::new(&tm));
                }
            }
            KieuKetQua::Sheet => {
                if let Some(s) = cfg.profile_nhanh.sheet.iter().find(|s| s.bat && !s.link.trim().is_empty()) {
                    let tab = if s.tab.trim().is_empty() { "tên thư mục nguồn" } else { s.tab.trim() };
                    if crate::giao_dien::hang_ds::link(ui, "sheet").on_hover_text(format!("{}\nTab: {tab} · bấm để mở trang tính", s.link.trim())).clicked() {
                        ui.ctx().open_url(egui::OpenUrl::new_tab(s.link.trim()));
                    }
                }
            }
            KieuKetQua::CanhGoc => {}
        }
        doi |= self.hop_sheet_nhanh(ui.ctx(), cfg);
        doi
    }

    /// Nhận thư mục ghi Excel vừa chọn (Kết quả: Đường dẫn).
    fn nhan_thu_muc_ket_qua(&mut self, cfg: &mut CauHinhBocTach) -> bool {
        let Some(n) = &self.cho_nhanh.ket_qua else { return false };
        match n.try_recv() {
            Ok(tm) => {
                self.cho_nhanh.ket_qua = None;
                let Some(tm) = tm else { return false };
                let p = &mut cfg.profile_nhanh;
                p.excel = true;
                p.thu_muc_excel = tm.display().to_string();
                p.sheet.clear();
                true
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => false,
            Err(_) => {
                self.cho_nhanh.ket_qua = None;
                false
            }
        }
    }

    /// Hộp "Ghi kết quả ra Google Sheet": dán link Sheet (đã chia sẻ cho email service account) + tab. Trả `true` khi Cấu hình đổi.
    fn hop_sheet_nhanh(&mut self, ctx: &egui::Context, cfg: &mut CauHinhBocTach) -> bool {
        use crate::giao_dien::khung_hop as kh;
        let Some((link, tab)) = &mut self.cho_nhanh.hop_sheet else { return false };
        let mut xong: Option<bool> = None;
        let ph = kh::hop(ctx, "bt_hop_sheet_nhanh", 460.0, "Ghi kết quả ra Google Sheet", |ui| {
            egui::Frame::new().inner_margin(egui::Margin::same(14)).show(ui, |ui| {
                let file = Some(cfg.drive_sheet.file_khoa.trim().to_string()).filter(|f| !f.is_empty()).or_else(|| cfg.khoa_sa_co_san()).unwrap_or_default();
                let gg = cfg.drive_sheet.email.trim();
                match crate::chuc_nang::boc_tach::gui::cau_hinh::email_service_account(&file) {
                    _ if !gg.is_empty() => {
                        ui.label(egui::RichText::new(format!("Ghi bằng tài khoản Google {gg}: Sheet phải mở được bằng tài khoản này với quyền Biên tập.")).color(crate::giao_dien::rh::CHU_PHU));
                    }
                    Some(e) => {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(egui::RichText::new("Chia sẻ Sheet quyền Biên tập cho").color(crate::giao_dien::rh::CHU_PHU));
                            ui.label(egui::RichText::new(&e).strong());
                            if ui.small_button("Chép").clicked() {
                                ui.ctx().copy_text(e.clone());
                            }
                        });
                    }
                    None => {
                        ui.label(egui::RichText::new("Chưa đăng nhập Google: Cấu hình › Kho đám mây › Tài khoản Google › Đăng nhập.").color(crate::giao_dien::rh::DO));
                    }
                }
                ui.add_space(8.0);
                ui.label(egui::RichText::new("Link Google Sheet").color(crate::giao_dien::rh::CHU_PHU));
                ui.add(kh::o_nhap(link).desired_width(f32::INFINITY).hint_text("https://docs.google.com/spreadsheets/d/…"));
                ui.add_space(8.0);
                ui.label(egui::RichText::new("Tab sẽ ghi").color(crate::giao_dien::rh::CHU_PHU));
                ui.add(kh::o_nhap(tab).desired_width(f32::INFINITY).hint_text("Để trống = tên thư mục nguồn"));
            });
            kh::chan(ui, |ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let duoc = crate::chuc_nang::boc_tach::core::sheet::id_sheet(link).is_some();
                    if ui.add_enabled(duoc, kh::nut_chan_mau("Lưu", crate::giao_dien::rh::XANH)).clicked() {
                        xong = Some(true);
                    }
                    if ui.add(kh::nut_chan("Huỷ")).clicked() {
                        xong = Some(false);
                    }
                });
            });
        });
        if xong.is_none() && ph.should_close() {
            xong = Some(false);
        }
        let Some(luu) = xong else { return false };
        let (link, tab) = self.cho_nhanh.hop_sheet.take().unwrap_or_default();
        if !luu {
            return false;
        }
        let p = &mut cfg.profile_nhanh;
        p.sheet = vec![SheetProfile { tab: tab.trim().to_string(), link: link.trim().to_string(), ..SheetProfile::co_san(String::new()) }];
        p.excel = false;
        p.thu_muc_excel.clear();
        true
    }
}
