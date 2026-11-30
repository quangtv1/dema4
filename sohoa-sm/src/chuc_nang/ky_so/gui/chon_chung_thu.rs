//! Thẻ "Chứng thư số": liệt kê chứng thư từ nguồn khoá ở luồng nền (có thể chậm), mỗi chứng thư một thẻ chọn;
//! chứng thư không ký được hiện mờ kèm lý do. Kèm ô vàng của màn đầu khi máy chỉ kiểm tra chữ ký được.

use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::Arc;

use eframe::egui::{self, Color32, Rect, RichText, Sense, Stroke};

use super::kieu::{self, font, KieuNut};
use super::ManKySo;
use crate::chuc_nang::ky_so::core::nguon_khoa::{CertEntry, CertScan, NguonKhoa};
use crate::giao_dien::chu_de::NHAN_KY_SO;
use crate::giao_dien::icon_svg;

/// Chiều cao ô vàng "chưa hỗ trợ token" ở màn đầu.
pub(super) const CAO_KHOI_CHI_KIEM_TRA: f32 = 124.0;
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
}

impl Default for TrangThai {
    fn default() -> Self {
        Self { nhan: None, quet: None, chon: None, can_quet: true }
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

/// Liệt kê chứng thư; thêm chẩn đoán driver trên Windows khi không thấy chứng thư nào.
fn quet_nen(nguon: &dyn NguonKhoa) -> CertScan {
    #[allow(unused_mut)]
    let mut quet = nguon.liet_ke();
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

/// Máy chủ của URL TSA (`http://tsa.ca.gov.vn/` → `tsa.ca.gov.vn`).
pub(super) fn may_chu_tsa(url: &str) -> String {
    let sau = url.trim().split_once("://").map_or(url.trim(), |(_, s)| s);
    sau.split(['/', ':']).next().unwrap_or("").to_owned()
}

/// Việc người dùng bấm trong ô vàng của màn đầu.
pub(super) enum ViecChiKiemTra {
    TimLai,
    HuongDan,
}

/// Ô vàng "chưa hỗ trợ token": tiêu đề, lý do kỹ thuật (từ chẩn đoán của nguồn khoá), hai nút.
pub(super) fn khoi_chi_kiem_tra(ui: &mut egui::Ui, r: Rect, chan_doan: &[String]) -> Option<ViecChiKiemTra> {
    let mut viec = None;
    let p = ui.painter().clone();
    p.rect(r, 6.0, kieu::VANG_NEN, Stroke::new(1.0, kieu::VANG_VIEN), egui::StrokeKind::Inside);
    icon_svg::ve(ui, Rect::from_center_size(egui::pos2(r.left() + 28.0, r.top() + 30.0), egui::vec2(20.0, 20.0)), "canh_bao", None);
    let trong = Rect::from_min_max(egui::pos2(r.left() + 52.0, r.top() + 12.0), egui::pos2(r.right() - 14.0, r.bottom() - 8.0));
    ui.scope_builder(egui::UiBuilder::new().max_rect(trong), |ui| {
        ui.spacing_mut().item_spacing.y = 5.0;
        let he_dieu_hanh = if cfg!(target_os = "macos") { "macOS" } else { "hệ điều hành này" };
        ui.label(RichText::new(format!("Ký số trên {he_dieu_hanh} chưa hỗ trợ token này; vẫn kiểm tra chữ ký được.")).font(font(13.0, true)).color(kieu::CHU));
        let ly_do: Vec<&str> = chan_doan.iter().map(String::as_str).filter(|d| !d.starts_with("Chưa ký được trên máy này")).take(TOI_DA_CHAN_DOAN).collect();
        let mut chu = ly_do.join(" ");
        if !chu.is_empty() {
            chu.push(' ');
        }
        chu.push_str("Mở thư mục / file PDF ở trên sẽ vào thẳng tab Kiểm tra chữ ký (không tính lượt).");
        ui.add(egui::Label::new(RichText::new(chu).font(font(12.5, false)).color(Color32::from_rgb(0x5B, 0x62, 0x6B))).wrap());
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            if kieu::nut(ui, Some("lam_moi"), "Tìm lại token", KieuNut::Thuong, true).clicked() {
                viec = Some(ViecChiKiemTra::TimLai);
            }
            if kieu::nut(ui, Some("menu_tro_giup"), "Cách cài driver token", KieuNut::Thuong, true).clicked() {
                viec = Some(ViecChiKiemTra::HuongDan);
            }
            ui.label(RichText::new("Ký được trên Windows với cùng token.").font(font(12.0, false)).color(kieu::CHU_PHU));
        });
    });
    viec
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
    pub(super) fn the_chung_thu(&mut self, ui: &mut egui::Ui) {
        let mut lam_moi = false;
        let nhan_nguon = if cfg!(windows) { "Kho Windows · token" } else { "PKCS#11 · token" };
        let dang_tai = self.chung_thu.dang_tai();
        let mut chon_moi = None;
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
                for c in &quet.certificates {
                    let chon = self.chung_thu.chon.as_deref() == Some(c.thumbprint.as_str());
                    if the_mot_chung_thu(ui, c, chon) {
                        chon_moi = Some(c.thumbprint.clone());
                    }
                }
            },
        );
        if let Some(tp) = chon_moi {
            self.chung_thu.chon = Some(tp);
        }
        if lam_moi {
            self.chung_thu.can_quet = true;
        }
    }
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
    fn dong_phu_bo_cn_va_nuoc_noi_cac_phan_con_lai() {
        assert_eq!(dong_phu("CN=Nguyễn Văn An, T=Chủ tịch, O=UBND xã Tân Lập, L=Quảng Trị, C=VN"), "Chủ tịch · UBND xã Tân Lập · Quảng Trị");
        assert_eq!(dong_phu("CN=Chỉ tên"), "");
        assert_eq!(dong_phu("không phải DN"), "");
        let dai = format!("CN=A, O={}", "x".repeat(200));
        assert_eq!(dong_phu(&dai).chars().count(), 90);
    }

    #[test]
    fn may_chu_tsa_bo_giao_thuc_cong_va_duong_dan() {
        assert_eq!(may_chu_tsa("http://tsa.ca.gov.vn/"), "tsa.ca.gov.vn");
        assert_eq!(may_chu_tsa("https://tsa.example.vn:8443/tsa/x"), "tsa.example.vn");
    }
}
