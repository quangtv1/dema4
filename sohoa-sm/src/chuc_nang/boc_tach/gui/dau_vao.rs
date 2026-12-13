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
}

/// Nơi ghi kết quả của chế độ Mặc định (1 nơi).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum KieuKetQua {
    CanhGoc,
    DuongDan,
    Sheet,
}

/// Mục chọn ở ô Kết quả chế độ Mặc định.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ChonKetQua {
    CanhGoc,
    DuongDan,
    /// Mỗi lần chạy tạo Sheet mới trong thư mục Drive mặc định (như profile).
    SheetMoi,
    /// Dán link Sheet có sẵn (hộp chọn Sheet + tab).
    SheetCoSan,
}

impl KieuKetQua {
    pub(crate) fn cua(p: &crate::chuc_nang::boc_tach::core::profile::ProfileBocTach) -> Self {
        if !p.excel && p.sheet.iter().any(|s| s.bat) {
            Self::Sheet
        } else if !p.thu_muc_excel.trim().is_empty() {
            Self::DuongDan
        } else {
            Self::CanhGoc
        }
    }
}

/// Rút chữ dài (đường dẫn, url) từ bên trái cho vừa `rong`: giữ phần cuối (tên file / thư mục cuối) là phần cần nhìn.
pub(crate) fn rut_trai(ui: &egui::Ui, chu: &str, font: &egui::FontId, rong: f32) -> String {
    let do_ = |s: &str| ui.painter().layout_no_wrap(s.to_string(), font.clone(), egui::Color32::WHITE).size().x;
    if rong <= 0.0 || do_(chu) <= rong {
        return chu.to_string();
    }
    let ky: Vec<char> = chu.chars().collect();
    // Tìm số ký tự đầu bỏ đi ít nhất để "…" + phần còn lại vừa ô
    let (mut lo, mut hi) = (0usize, ky.len());
    while lo < hi {
        let giua = (lo + hi) / 2;
        let thu: String = std::iter::once('…').chain(ky[giua..].iter().copied()).collect();
        if do_(&thu) <= rong { hi = giua } else { lo = giua + 1 }
    }
    std::iter::once('…').chain(ky[lo..].iter().copied()).collect()
}

impl ManBocTach {
    /// Cuối menu ô Kết quả (hai chế độ như nhau): mở thư mục chứa file Excel · mở Google Sheet đang ghi.
    pub(crate) fn muc_mo_ket_qua(&self, ui: &mut egui::Ui, cfg: &CauHinhBocTach) {
        ui.separator();
        let tm = self.thu_muc_ghi_excel(cfg).filter(|t| t.is_dir());
        if ui.add_enabled(tm.is_some(), egui::Button::selectable(false, "Mở thư mục Excel")).on_disabled_hover_text("Thư mục ghi Excel chưa có (tạo khi chạy xong)").clicked() {
            if let Some(t) = &tm {
                crate::giao_dien::chon_thu_muc::mo_bang_he_dieu_hanh(t);
            }
        }
        let link = self.link_sheet(cfg);
        if ui.add_enabled(!link.is_empty(), egui::Button::selectable(false, "Mở Google Sheet")).on_disabled_hover_text("Chưa có Google Sheet nào có link").clicked() {
            ui.ctx().open_url(egui::OpenUrl::new_tab(link));
        }
    }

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

    /// Thư mục PDF trên máy thành nguồn duy nhất của chế độ Mặc định, giữ nguyên Nâng cao của đầu vào trên máy đang dùng.
    fn dat_thu_muc_nhanh(cfg: &mut CauHinhBocTach, tm: &std::path::Path) {
        let nang_cao = cfg.profile_nhanh.nguon.iter().find(|n| matches!(n.vi_tri, ViTriNguon::May { .. })).map(|n| n.nang_cao.clone()).unwrap_or_default();
        cfg.profile_nhanh.nguon = vec![NguonProfile { nang_cao, ..NguonProfile::moi(ViTriNguon::May { thu_muc: tm.display().to_string() }) }];
    }

    /// Nhận thư mục máy vừa chọn ở hộp chọn thư mục.
    fn nhan_thu_muc_nhanh(&mut self, cfg: &mut CauHinhBocTach) -> bool {
        let Some(n) = &self.cho_nhanh.thu_muc else { return false };
        match n.try_recv() {
            Ok(tm) => {
                self.cho_nhanh.thu_muc = None;
                let Some(tm) = tm else { return false };
                Self::dat_thu_muc_nhanh(cfg, &tm);
                true
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => false,
            Err(_) => {
                self.cho_nhanh.thu_muc = None;
                false
            }
        }
    }

    /// Ô "Kết quả" (chế độ Mặc định): Cạnh gốc (Excel cạnh thư mục PDF trên máy) · Đường dẫn… (chọn thư mục ghi Excel) ·
    /// Google Sheet… (hộp chọn Sheet + tab). Ô hiện nơi ghi thật (`noi_ghi_hien`), menu có lệnh mở thư mục / Sheet — cùng
    /// hình dạng với ô Kết quả của profile. Trả `true` khi Cấu hình đổi.
    pub(crate) fn khoi_ket_qua_nhanh(&mut self, ui: &mut egui::Ui, cfg: &mut CauHinhBocTach, rong: f32) -> bool {
        let mut doi = self.nhan_thu_muc_ket_qua(cfg);
        let kieu = KieuKetQua::cua(&cfg.profile_nhanh);
        let font = crate::giao_dien::rh::chu(13.5);
        let day_du = self.noi_ghi_hien(cfg);
        let hien = rut_trai(ui, &day_du, &font, rong - 66.0);
        let ten = |k: KieuKetQua| match k {
            KieuKetQua::CanhGoc => "Cạnh gốc",
            KieuKetQua::DuongDan => "Đường dẫn",
            KieuKetQua::Sheet => "Google Sheet",
        };
        let mut chon: Option<ChonKetQua> = None;
        let khoa = self.dang_chay();
        ui.add_enabled_ui(!khoa, |ui| {
            // Cùng kiểu ô, cùng bề rộng cố định với ô Metadata: chữ dài bị rút gọn, không đẩy ô tràn ra ngoài
            super::kieu_red_hat::kieu_o(ui, crate::giao_dien::chu_de::khung(34.0));
            ui.set_max_width(rong);
            let ph = egui::ComboBox::from_id_salt("bt_ket_qua_nhanh").icon(crate::giao_dien::widget::mui_ten_chon).truncate().width(rong).selected_text(egui::RichText::new(hien).font(font.clone())).show_ui(ui, |ui| {
                chon = Self::muc_kieu_nhanh(ui, cfg);
                self.muc_mo_ket_qua(ui, cfg);
            });
            ph.response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, "Kết quả"));
            ph.response.on_hover_text(format!("{}: {day_du}", ten(kieu)));
        });
        if let Some(c) = chon {
            doi |= self.ap_chon_nhanh(c, cfg, ui.ctx());
        }
        doi
    }

    /// Hộp chọn thư mục Excel của chế độ Mặc định: nhận kết quả mỗi khung hình (gọi cả khi ô Kết quả đang ở dạng Sheet,
    /// do `khoi_ghi_ra_rh` vẽ). Trả `true` khi Cấu hình đổi.
    pub(crate) fn hop_ket_qua_nhanh(&mut self, cfg: &mut CauHinhBocTach) -> bool {
        self.nhan_thu_muc_ket_qua(cfg)
    }

    /// Các mục chọn kiểu nơi ghi của chế độ Mặc định (đầu menu ô Kết quả): Cạnh gốc · Đường dẫn… · Google Sheet mới ·
    /// Google Sheet có sẵn…. Trả mục vừa bấm.
    pub(crate) fn muc_kieu_nhanh(ui: &mut egui::Ui, cfg: &CauHinhBocTach) -> Option<ChonKetQua> {
        let p = &cfg.profile_nhanh;
        let kieu = KieuKetQua::cua(p);
        let sheet_moi = kieu == KieuKetQua::Sheet && p.sheet.iter().any(|s| s.bat && s.tao_moi);
        let nguon_may = p.nguon.iter().all(|n| matches!(n.vi_tri, ViTriNguon::May { .. }));
        let co_drive = !cfg.drive_sheet.link.trim().is_empty();
        let mut chon = None;
        let r = ui.add_enabled(nguon_may, egui::Button::selectable(kieu == KieuKetQua::CanhGoc, "Cạnh gốc"));
        if r.on_hover_text("File Excel ghi cạnh thư mục PDF").on_disabled_hover_text("Nguồn trên kho không có thư mục trên máy: chọn Đường dẫn hoặc Google Sheet").clicked() {
            chon = Some(ChonKetQua::CanhGoc);
        }
        if ui.selectable_label(kieu == KieuKetQua::DuongDan, "Đường dẫn…").on_hover_text("Chọn thư mục ghi file Excel").clicked() {
            chon = Some(ChonKetQua::DuongDan);
        }
        let r = ui.add_enabled(co_drive, egui::Button::selectable(sheet_moi, "Google Sheet mới"));
        if r.on_hover_text(format!("Mỗi lần chạy tạo Sheet mới trong thư mục Drive «{}»", cfg.drive_sheet.ten.trim())).on_disabled_hover_text("Chưa chọn thư mục Drive: Cấu hình › Kho đám mây › Tài khoản Google").clicked() {
            chon = Some(ChonKetQua::SheetMoi);
        }
        if ui.selectable_label(kieu == KieuKetQua::Sheet && !sheet_moi, "Google Sheet có sẵn…").on_hover_text("Dán link Google Sheet và tab sẽ ghi").clicked() {
            chon = Some(ChonKetQua::SheetCoSan);
        }
        chon
    }

    /// Áp mục vừa chọn ở ô Kết quả chế độ Mặc định. Trả `true` khi Cấu hình đổi (Đường dẫn / Sheet có sẵn mở hộp, đổi khi
    /// người dùng chọn xong).
    pub(crate) fn ap_chon_nhanh(&mut self, c: ChonKetQua, cfg: &mut CauHinhBocTach, ctx: &egui::Context) -> bool {
        // Đổi kiểu nơi ghi thì bỏ Sheet chọn riêng cho lần chạy (Sheet lần trước / link dán)
        self.chot_sheet(None);
        self.sheet_dich = None;
        self.khong_sheet = false;
        self.sheet.clear();
        let p = &mut cfg.profile_nhanh;
        match c {
            ChonKetQua::CanhGoc => {
                p.excel = true;
                p.thu_muc_excel.clear();
                p.sheet.clear();
                true
            }
            ChonKetQua::SheetMoi => {
                p.sheet = vec![SheetProfile::moi()];
                p.excel = false;
                p.thu_muc_excel.clear();
                true
            }
            // Chọn lại cùng kiểu cũng mở hộp: đổi thư mục / Sheet khác
            ChonKetQua::DuongDan => {
                self.cho_nhanh.ket_qua = Some(crate::giao_dien::chon_thu_muc::chon_thu_muc_nen(&p.thu_muc_excel, ctx));
                false
            }
            ChonKetQua::SheetCoSan => {
                self.mo_hop_chon_sheet(cfg);
                if let Some(h) = &mut self.hop_chon_sheet {
                    h.bat_sheet();
                }
                false
            }
        }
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

}
