//! Thẻ "Chứng thư số": liệt kê chứng thư từ nguồn khoá ở luồng nền (có thể chậm), mỗi chứng thư một thẻ chọn;
//! chứng thư không ký được hiện mờ kèm lý do. Kèm ô vàng của màn đầu khi máy chỉ kiểm tra chữ ký được.

use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::Arc;

use eframe::egui::{self, Color32, RichText, Sense, Stroke};

use super::kieu::{self, font};
use super::ManKySo;
use crate::chuc_nang::ky_so::core::cau_hinh::CauHinhKySo;
use crate::chuc_nang::ky_so::core::nguon_khoa::{CachNhapPin, CertEntry, CertScan, NguonKhoa};
use crate::giao_dien::chu_de::NHAN_KY_SO;
use crate::giao_dien::icon_svg;

/// Số dòng chẩn đoán tối đa hiện trong ô vàng / thẻ chứng thư.
const TOI_DA_CHAN_DOAN: usize = 3;

/// Trạng thái liệt kê và lựa chọn chứng thư.
pub(crate) struct TrangThai {
    nhan: Option<Receiver<CertScan>>,
    pub quet: Option<CertScan>,
    /// Thumbprint chứng thư đang chọn.
    pub chon: Option<String>,
    /// Cần liệt kê lại (lần đầu, hoặc bấm Làm mới / Tìm lại).
    pub can_quet: bool,
    /// Đang mở mục "Chứng thư khác (n)".
    pub mo_khac: bool,
}

impl Default for TrangThai {
    fn default() -> Self {
        Self { nhan: None, quet: None, chon: None, can_quet: true, mo_khac: false }
    }
}

impl TrangThai {
    pub(crate) fn dang_tai(&self) -> bool {
        self.nhan.is_some()
    }

    /// Chứng thư đang chọn (phải còn trong danh sách và ký được).
    pub(crate) fn chung_thu_chon(&self) -> Option<&CertEntry> {
        let tp = self.chon.as_deref()?;
        self.quet.as_ref()?.certificates.iter().find(|c| c.thumbprint == tp && c.can_sign)
    }
}

/// Một chứng thư được nhiều nguồn cùng báo (hai module PKCS#11, hoặc vừa kho Windows vừa token) chỉ giữ một dòng:
/// ưu tiên dòng ký được, rồi tới dòng gặp trước.
pub(super) fn bo_chung_thu_trung(ds: &mut Vec<CertEntry>) {
    let mut giu: Vec<CertEntry> = Vec::with_capacity(ds.len());
    for c in ds.drain(..) {
        match giu.iter_mut().find(|g| g.thumbprint == c.thumbprint) {
            Some(g) if c.can_sign && !g.can_sign => *g = c,
            Some(_) => {}
            None => giu.push(c),
        }
    }
    *ds = giu;
}

/// Liệt kê chứng thư; thêm chẩn đoán driver trên Windows khi không thấy chứng thư nào.
fn quet_nen(nguon: &dyn NguonKhoa) -> CertScan {
    let mut quet = nguon.liet_ke();
    bo_chung_thu_trung(&mut quet.certificates);
    #[cfg(windows)]
    if quet.certificates.is_empty() {
        let tt = crate::chuc_nang::ky_so::core::mat_ma::win::driver::kiem_tra();
        if !tt.any_installed {
            quet.diagnostics.push(format!("Chưa thấy driver USB token (bit4id, SafeNet) trên máy. Tải driver: {}", tt.download_url));
        }
        if tt.smart_card_disabled {
            quet.diagnostics.push("Dịch vụ Smart Card của Windows đang tắt nên token không làm việc được.".to_owned());
        }
    }
    quet
}

/// Ngày `dd/mm/yyyy` (giờ Việt Nam, UTC+7) từ giây Unix.
pub(super) fn ngay_tu_unix(giay: i64) -> String {
    let ngay = (giay + 7 * 3600).div_euclid(86_400);
    // Chuyển số ngày kể từ 1970-01-01 sang lịch Gregory (thuật toán civil_from_days)
    let z = ngay + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{d:02}/{m:02}/{y}")
}

/// Phần phụ của DN chủ thể (không có CN và nước): chức danh · đơn vị · địa phương.
pub(super) fn dong_phu(subject: &str) -> String {
    let mut phan: Vec<&str> = Vec::new();
    for p in subject.split(',') {
        let Some((k, v)) = p.trim().split_once('=') else { continue };
        let (k, v) = (k.trim().to_ascii_uppercase(), v.trim());
        if v.is_empty() || matches!(k.as_str(), "CN" | "C") {
            continue;
        }
        phan.push(v);
    }
    let chu = phan.join(" · ");
    if chu.chars().count() > 90 {
        format!("{}…", chu.chars().take(89).collect::<String>())
    } else {
        chu
    }
}

impl ManKySo {
    /// Nhận kết quả liệt kê; bắt đầu liệt kê mới khi cần. Tự chọn chứng thư ký được đầu tiên nếu chưa chọn (hoặc lựa
    /// chọn cũ không còn dùng được).
    pub(super) fn nhan_chung_thu(&mut self, ctx: &egui::Context, nguon: &Arc<dyn NguonKhoa>) {
        if self.chung_thu.can_quet && self.chung_thu.nhan.is_none() {
            self.chung_thu.can_quet = false;
            let (tx, rx) = mpsc::channel();
            let (n, ctx2) = (nguon.clone(), ctx.clone());
            std::thread::spawn(move || {
                let _ = tx.send(quet_nen(n.as_ref()));
                ctx2.request_repaint();
            });
            self.chung_thu.nhan = Some(rx);
        }
        let Some(rx) = &self.chung_thu.nhan else { return };
        let quet = match rx.try_recv() {
            Ok(q) => q,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => CertScan { certificates: Vec::new(), diagnostics: vec!["Không liệt kê được chứng thư (lỗi khi đọc token).".to_owned()] },
        };
        self.chung_thu.nhan = None;
        let con_dung = self.chung_thu.chon.as_deref().is_some_and(|tp| quet.certificates.iter().any(|c| c.thumbprint == tp && c.can_sign));
        if !con_dung {
            self.chung_thu.chon = quet.certificates.iter().find(|c| c.can_sign).map(|c| c.thumbprint.clone());
        }
        self.chung_thu.quet = Some(quet);
    }

    /// Thẻ "Chứng thư số" của cột phải.
    pub(super) fn the_chung_thu(&mut self, ui: &mut egui::Ui, cfg: &CauHinhKySo, nguon: &Arc<dyn NguonKhoa>) {
        let mut lam_moi = false;
        let nhan_nguon = if cfg!(windows) { "Kho Windows · token" } else { "PKCS#11 · token" };
        let dang_tai = self.chung_thu.dang_tai();
        let mut chon_moi = None;
        let mut doi_mo_khac = false;
        kieu::the(
            ui,
            "chung_thu",
            "Chứng thư số",
            |ui| {
                let r = ui.add_enabled(!dang_tai, egui::Button::image(icon_svg::anh(ui.ctx(), "lam_moi", Some(kieu::CHU_PHU), egui::vec2(14.0, 14.0))).frame(false));
                r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, !dang_tai, "Làm mới chứng thư"));
                if r.on_hover_text("Làm mới").clicked() {
                    lam_moi = true;
                }
                ui.label(RichText::new(nhan_nguon).font(font(11.0, false)).color(kieu::CHU_PHU));
            },
            |ui| {
                if dang_tai {
                    ui.label(RichText::new("Đang tìm chứng thư…").color(kieu::CHU_PHU));
                    return;
                }
                let Some(quet) = &self.chung_thu.quet else { return };
                if quet.certificates.is_empty() {
                    ui.label(RichText::new("Không thấy chứng thư nào. Cắm USB token rồi bấm Làm mới.").color(kieu::CHU));
                    for d in quet.diagnostics.iter().take(TOI_DA_CHAN_DOAN) {
                        ui.add(egui::Label::new(RichText::new(d).font(font(11.5, false)).color(kieu::CHU_PHU)).wrap());
                    }
                    return;
                }
                // Chứng thư do CA Việt Nam cấp hiện trước; còn lại gom vào "Chứng thư khác (n)"
                let (chinh, khac): (Vec<&CertEntry>, Vec<&CertEntry>) = quet.certificates.iter().partition(|c| !cfg.chi_ca_viet_nam || la_ca_viet_nam(c));
                for c in &chinh {
                    let chon = self.chung_thu.chon.as_deref() == Some(c.thumbprint.as_str());
                    if the_mot_chung_thu(ui, c, chon) {
                        chon_moi = Some(c.thumbprint.clone());
                    }
                }
                if chinh.is_empty() {
                    ui.label(RichText::new("Không có chứng thư nào do CA Việt Nam cấp.").color(kieu::CHU_PHU));
                }
                if !khac.is_empty() {
                    let nhan = format!("{} Chứng thư khác ({})", if self.chung_thu.mo_khac { "▾" } else { "▸" }, khac.len());
                    if kieu::link(ui, &nhan, kieu::XANH_CHU).clicked() {
                        doi_mo_khac = true;
                    }
                    if self.chung_thu.mo_khac {
                        for c in &khac {
                            let chon = self.chung_thu.chon.as_deref() == Some(c.thumbprint.as_str());
                            if the_mot_chung_thu(ui, c, chon) {
                                chon_moi = Some(c.thumbprint.clone());
                            }
                        }
                    }
                }
            },
        );
        if doi_mo_khac {
            self.chung_thu.mo_khac = !self.chung_thu.mo_khac;
        }
        if let Some(tp) = chon_moi {
            self.chung_thu.chon = Some(tp);
            self.chay.loi_ket_noi = None;
            self.pin_nhap.clear();
        }
        self.khoi_ket_noi(ui, cfg, nguon);
        if lam_moi {
            self.chung_thu.can_quet = true;
        }
    }
}

impl ManKySo {
    /// Khối kết nối dưới danh sách chứng thư: ô mã PIN + Kết nối, hoặc trạng thái đã kết nối + Ngắt kết nối.
    fn khoi_ket_noi(&mut self, ui: &mut egui::Ui, cfg: &CauHinhKySo, nguon: &Arc<dyn NguonKhoa>) {
        let Some(tp) = self.chung_thu.chung_thu_chon().map(|c| c.thumbprint.clone()) else { return };
        let khoa_ui = self.dang_chay() || self.chay.co_hop();
        let (da, dang) = (self.da_ket_noi(), self.dang_ket_noi());
        let app_hoi = nguon.cach_nhap_pin(&tp) == CachNhapPin::App;
        let co_pin_luu = app_hoi && self.kho_pin.doc(&tp).is_some();
        let mut ket_noi = false;
        let mut ngat = false;
        egui::Frame::new().inner_margin(egui::Margin { left: 20, right: 20, top: 0, bottom: 18 }).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 8.0;
            if da {
                ui.horizontal(|ui| {
                    let (c, _) = ui.allocate_exact_size(egui::vec2(8.0, 8.0), Sense::hover());
                    ui.painter().circle_filled(c.center(), 4.0, kieu::XANH_LA);
                    ui.label(RichText::new("Đã kết nối token").font(font(13.5, true)).color(Color32::from_rgb(0x1E, 0x4F, 0x18)));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if kieu::nut(ui, None, "Ngắt kết nối", kieu::KieuNut::Thuong, !khoa_ui).clicked() {
                            ngat = true;
                        }
                    });
                });
                return;
            }
            ui.add_enabled_ui(!khoa_ui && !dang, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if app_hoi && !co_pin_luu {
                        ui.label(RichText::new("Mã PIN").font(font(13.5, true)).color(kieu::CHU));
                        let rong = (ui.available_width() - kieu::rong_nut(ui, false, "Kết nối") - 8.0).max(60.0);
                        let r = ui.add(egui::TextEdit::singleline(&mut *self.pin_nhap).password(true).id(egui::Id::NULL.with("ks_pin_ket_noi")).font(font(14.0, false)).margin(egui::Margin::symmetric(8, 6)).min_size(egui::vec2(0.0, kieu::CAO_NUT)).desired_width(rong));
                        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::PasswordInput, true, "Mã PIN"));
                        if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                            ket_noi = true;
                        }
                    } else {
                        let chu = if co_pin_luu { "Dùng mã PIN đã lưu." } else { "Token tự hỏi mã PIN khi kết nối." };
                        ui.label(RichText::new(chu).font(font(13.0, false)).color(kieu::CHU_PHU));
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if kieu::nut(ui, None, "Kết nối", kieu::KieuNut::Chinh, true).clicked() {
                            ket_noi = true;
                        }
                    });
                });
            });
            if dang {
                ui.horizontal(|ui| {
                    ui.add(egui::Spinner::new().size(14.0));
                    ui.label(RichText::new("Đang kết nối token…").font(font(13.0, false)).color(kieu::CHU_PHU));
                });
            } else if let Some(l) = &self.chay.loi_ket_noi {
                kieu::hop_bao(ui, "canh_bao", kieu::DO_NEN, kieu::DO_VIEN, kieu::DO, kieu::doan(&[(l.as_str(), true)], kieu::DO_DAM));
            } else if let Some(yc) = &self.chay.ky_sau_ket_noi {
                ui.label(RichText::new(format!("Kết nối xong sẽ ký {} file.", yc.files.len())).font(font(12.5, false)).color(kieu::CHU_PHU));
            } else {
                ui.label(RichText::new("Token bị khoá khi nhập sai mã PIN nhiều lần; mã PIN không ghi vào log.").font(font(12.0, false)).color(kieu::CHU_PHU));
            }
        });
        if ngat {
            self.ngat_ket_noi();
        }
        if ket_noi {
            let pin = (app_hoi && !co_pin_luu).then(|| std::mem::take(&mut self.pin_nhap));
            match pin.as_ref().map(|p| crate::chuc_nang::ky_so::core::pin::check_pin(p)) {
                Some(Err(e)) => self.chay.loi_ket_noi = Some(e.message),
                _ => self.ket_noi(pin, cfg, nguon),
            }
            // Bộ đệm và lịch sử hoàn tác của ô nhập không giữ lại mã PIN
            let id = egui::Id::NULL.with("ks_pin_ket_noi");
            if let Some(mut st) = egui::TextEdit::load_state(ui.ctx(), id) {
                st.clear_undoer();
                egui::TextEdit::store_state(ui.ctx(), id, st);
            }
        }
    }
}

/// Chứng thư do một CA Việt Nam cấp (tên nhà cấp có nước `C=VN`).
pub(super) fn la_ca_viet_nam(c: &CertEntry) -> bool {
    c.issuer.split(',').filter_map(|p| p.trim().split_once('=')).any(|(k, v)| k.trim().eq_ignore_ascii_case("C") && v.trim().eq_ignore_ascii_case("VN"))
}

/// Thẻ một chứng thư; trả `true` khi được bấm chọn.
fn the_mot_chung_thu(ui: &mut egui::Ui, c: &CertEntry, chon: bool) -> bool {
    let (nen, vien) = if chon { (kieu::NEN_DONG_CHON.gamma_multiply(0.55), kieu::XANH) } else { (Color32::WHITE, kieu::VIEN_KHUNG) };
    let mo = if c.can_sign { 1.0 } else { 0.6 };
    let kq = egui::Frame::new().fill(nen).stroke(Stroke::new(1.0, vien)).corner_radius(6).inner_margin(egui::Margin::symmetric(10, 8)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 2.0;
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let (o, _) = ui.allocate_exact_size(egui::vec2(16.0, 18.0), Sense::hover());
            let tam = egui::pos2(o.center().x, o.top() + 9.0);
            let p = ui.painter();
            p.circle_filled(tam, 6.5, Color32::WHITE);
            if chon {
                p.circle_stroke(tam, 6.0, Stroke::new(1.5, kieu::XANH));
                p.circle_filled(tam, 3.5, kieu::XANH);
            } else {
                p.circle_stroke(tam, 6.0, Stroke::new(1.0, Color32::from_rgb(0x76, 0x76, 0x76).gamma_multiply(mo)));
            }
            // Cột chữ không được rộng hơn phần còn lại của thẻ: chữ dài (mã khoá, tên nhà cung cấp khoá, lý do) mà
            // đẩy bề rộng ra thì cả cột phải phình theo và bị vùng giữa đè mất phần đầu.
            let rong = ui.available_width().max(40.0);
            ui.vertical(|ui| {
                ui.set_max_width(rong);
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.add(egui::Label::new(RichText::new(&c.common_name).font(font(13.0, true)).color(kieu::CHU.gamma_multiply(mo))).truncate()).on_hover_text(&c.common_name);
                if let Some(ncc) = &c.key_provider {
                    ui.add(egui::Label::new(RichText::new(ncc).font(font(10.5, false)).color(NHAN_KY_SO.dam.gamma_multiply(mo)).background_color(NHAN_KY_SO.nen_16())).truncate()).on_hover_text(ncc);
                }
                let phu = dong_phu(&c.subject);
                if !phu.is_empty() {
                    ui.add(egui::Label::new(RichText::new(phu).font(font(12.0, false)).color(kieu::CHU_PHU)).truncate());
                }
                if c.can_sign {
                    ui.add(egui::Label::new(RichText::new(format!("{} · hạn {}", c.issuer_common_name, ngay_tu_unix(c.valid_to))).font(font(12.0, false)).color(kieu::CHU_PHU)).truncate());
                } else {
                    let ly_do = c.reason.clone().unwrap_or_else(|| "Không dùng được để ký.".to_owned());
                    ui.add(egui::Label::new(RichText::new(ly_do).font(font(12.0, false)).color(kieu::DO)).wrap());
                }
            });
        });
    });
    let r = kq.response.rect;
    let ph = ui.interact(r, ui.scope_id().with(("ks_the_ct", &c.thumbprint)), if c.can_sign { Sense::click() } else { Sense::hover() });
    ph.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, c.can_sign, chon, &c.common_name));
    c.can_sign && ph.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ngay_tu_unix_theo_gio_viet_nam() {
        assert_eq!(ngay_tu_unix(0), "01/01/1970");
        // 2028-03-14 12:00 UTC
        assert_eq!(ngay_tu_unix(1_836_648_000), "14/03/2028");
        // 23:30 UTC ngày 31/12 đã sang 01/01 ở UTC+7
        assert_eq!(ngay_tu_unix(1_767_223_800), "01/01/2026");
        assert_eq!(ngay_tu_unix(1_709_164_800), "29/02/2024", "năm nhuận");
    }

    #[test]
    fn ca_viet_nam_nhan_theo_nuoc_cua_nha_cap() {
        let mut c = crate::chuc_nang::ky_so::gui::tests::muc("A", "01", true);
        c.issuer = "CN=CA Nhà nước G2, O=Ban Cơ yếu Chính phủ, C=VN".into();
        assert!(la_ca_viet_nam(&c));
        c.issuer = "cn=VNPT-CA SHA-256, c = vn".into();
        assert!(la_ca_viet_nam(&c));
        c.issuer = "CN=DigiCert Global G2, O=DigiCert Inc, C=US".into();
        assert!(!la_ca_viet_nam(&c));
        c.issuer = "CN=Tự ký, O=VN".into();
        assert!(!la_ca_viet_nam(&c), "O=VN không phải nước");
    }

    #[test]
    fn dong_phu_bo_cn_va_nuoc_noi_cac_phan_con_lai() {
        assert_eq!(dong_phu("CN=Nguyễn Văn An, T=Chủ tịch, O=UBND xã Tân Lập, L=Quảng Trị, C=VN"), "Chủ tịch · UBND xã Tân Lập · Quảng Trị");
        assert_eq!(dong_phu("CN=Chỉ tên"), "");
        assert_eq!(dong_phu("không phải DN"), "");
        let dai = format!("CN=A, O={}", "x".repeat(200));
        assert_eq!(dong_phu(&dai).chars().count(), 90);
    }
}
