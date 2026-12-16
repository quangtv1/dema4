//! Khung "Chứng thư số" của popup Thiết kế dấu: liệt kê chứng thư từ nguồn khoá ở luồng nền (có thể chậm), mỗi
//! chứng thư một dòng (ngăn nhau bằng vạch mờ) kèm trạng thái ở cuối dòng: đang dùng, nút Kết nối (mở hộp nhập PIN), "Đã lưu PIN"
//! (rê chuột hiện nút Dùng), hoặc lý do không ký được. Kèm ô vàng của màn đầu khi máy chỉ kiểm tra chữ ký được.

use std::collections::HashMap;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, Rect, RichText, Sense, Stroke, StrokeKind};

use super::kieu::{self, font};
use super::ManKySo;
use crate::chuc_nang::ky_so::core::cau_hinh::CauHinhKySo;
use crate::chuc_nang::ky_so::core::nguon_khoa::{CachNhapPin, CertEntry, CertScan, NguonKhoa};
use crate::giao_dien::chu_de::{self, NHAN_KY_SO};
use crate::giao_dien::icon_svg;

/// Số dòng chẩn đoán tối đa hiện trong ô vàng / thẻ chứng thư.
const TOI_DA_CHAN_DOAN: usize = 3;
/// Thời gian tin kết quả "chứng thư này đã lưu PIN" trước khi hỏi lại kho.
const TUOI_PIN_LUU: Duration = Duration::from_secs(2);
/// Chiều cao một dòng chứng thư (khung chứa chữ nên đổi chậm hơn chữ theo cỡ chữ giao diện).
fn cao_dong() -> f32 {
    chu_de::khung(74.0)
}
const VIEN_KHUNG_CT: Color32 = Color32::from_rgb(0xCF, 0xD6, 0xDE);

/// Viền khung chứng thư: Cổ điển dùng viền mảnh #cfd4da.
fn vien_ct() -> Color32 {
    if kieu::co_dien() { kieu::CD_VIEN_O } else { VIEN_KHUNG_CT }
}
const VACH_MO: Color32 = Color32::from_rgb(0xED, 0xF0, 0xF3);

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
    /// Chứng thư nào đã có PIN lưu trong kho của hệ điều hành, kèm lúc hỏi: hỏi kho mỗi khung hình thì chậm nên
    /// chỉ hỏi lại sau [`TUOI_PIN_LUU`].
    pin_luu: HashMap<String, (Instant, bool)>,
}

impl Default for TrangThai {
    fn default() -> Self {
        Self { nhan: None, quet: None, chon: None, can_quet: true, mo_khac: false, pin_luu: HashMap::new() }
    }
}

impl TrangThai {
    /// Bỏ kết quả đã nhớ về PIN lưu trong kho: lần vẽ tới hỏi lại kho.
    pub(super) fn quen_pin_luu(&mut self) {
        self.pin_luu.clear();
    }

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

/// Chứng thư ký được, chưa hết hạn, hạn dùng xa nhất (rồi cấp sau nhất) trong `ds`; bằng nhau thì giữ cái gặp trước.
/// Token đã gia hạn thường còn cả chứng thư cũ lẫn mới: chứng thư mới nhất là chứng thư cần dùng.
pub(super) fn chung_thu_moi_nhat<'a>(ds: impl IntoIterator<Item = &'a CertEntry>) -> Option<&'a CertEntry> {
    ds.into_iter().filter(|c| c.can_sign && !c.is_expired).fold(None, |tot, c| match tot {
        Some(t) if (c.valid_to, c.valid_from) <= (t.valid_to, t.valid_from) => Some(t),
        _ => Some(c),
    })
}

/// Liệt kê chứng thư; thêm chẩn đoán driver trên Windows khi không thấy chứng thư nào.
fn quet_nen(nguon: &dyn NguonKhoa) -> CertScan {
    let mut quet = nguon.liet_ke();
    bo_chung_thu_trung(&mut quet.certificates);
    #[cfg(windows)]
    if quet.certificates.is_empty() {
        let tt = crate::chuc_nang::ky_so::core::mat_ma::win::driver::kiem_tra();
        if !tt.any_installed {
            quet.diagnostics.push(format!("Chưa thấy driver USB token (bit4id, SafeNet, VNPT-CA, Viettel-CA) trên máy. Tải driver: {}", tt.noi_tai()));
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
    /// Nhận kết quả liệt kê; bắt đầu liệt kê mới khi cần. Chưa chọn (hoặc lựa chọn cũ không còn dùng được) thì tự chọn
    /// chứng thư mới nhất còn hạn; đang chọn chứng thư cũ mà cùng người có chứng thư mới hơn (token đã gia hạn) thì
    /// chuyển sang chứng thư mới.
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
        let dang = self.chung_thu.chon.as_deref().and_then(|tp| quet.certificates.iter().find(|c| c.thumbprint == tp && c.can_sign));
        let moi = match dang {
            Some(d) => chung_thu_moi_nhat(quet.certificates.iter().filter(|c| c.common_name == d.common_name)).filter(|m| m.valid_to > d.valid_to),
            // Chưa chọn: chứng thư còn hạn mới nhất; token chỉ có chứng thư hết hạn thì lấy cái hết hạn muộn nhất (ký được,
            // có cảnh báo)
            None => chung_thu_moi_nhat(&quet.certificates)
                .or_else(|| quet.certificates.iter().filter(|c| c.can_sign).max_by_key(|c| (c.valid_to, c.valid_from))),
        };
        if let Some(m) = moi {
            self.chung_thu.chon = Some(m.thumbprint.clone());
        } else if dang.is_none() {
            self.chung_thu.chon = None;
        }
        self.chung_thu.quet = Some(quet);
    }

    /// Chứng thư `tp` đã có PIN lưu trong kho (và PIN do app hỏi). Kết quả giữ [`TUOI_PIN_LUU`].
    fn co_pin_luu(&mut self, tp: &str, nguon: &Arc<dyn NguonKhoa>) -> bool {
        if let Some((luc, co)) = self.chung_thu.pin_luu.get(tp) {
            if luc.elapsed() < TUOI_PIN_LUU {
                return *co;
            }
        }
        let co = nguon.cach_nhap_pin(tp) == CachNhapPin::App && self.kho_pin.co(tp);
        self.chung_thu.pin_luu.insert(tp.to_owned(), (Instant::now(), co));
        co
    }

    /// Khung "Chứng thư số" cao `cao` (dưới vùng xem dấu): mỗi chứng thư một dòng; danh sách dài thì cuộn trong khung.
    pub(super) fn the_chung_thu(&mut self, ui: &mut egui::Ui, cfg: &CauHinhKySo, nguon: &Arc<dyn NguonKhoa>, cao: f32) {
        enum Viec {
            Chon(String),
            KetNoi,
            Dung(String),
            QuenPin(String),
            Ngat,
        }
        let dang_tai = self.chung_thu.dang_tai();
        let khoa_ui = self.dang_chay() || self.chay.co_hop();
        let (da, dang) = (self.da_ket_noi(), self.dang_ket_noi());
        let chon_tp = self.chung_thu.chon.clone();
        // Dùng được để ký (và do CA Việt Nam cấp, nếu cấu hình yêu cầu) hiện trước; còn lại gom vào "Chứng thư khác"
        let (chinh, khac): (Vec<CertEntry>, Vec<CertEntry>) =
            self.chung_thu.quet.as_ref().map(|q| q.certificates.clone()).unwrap_or_default().into_iter().partition(|c| c.can_sign && (!cfg.chi_ca_viet_nam || la_ca_viet_nam(c)));
        let chan_doan: Vec<String> = self.chung_thu.quet.as_ref().map(|q| q.diagnostics.iter().take(TOI_DA_CHAN_DOAN).cloned().collect()).unwrap_or_default();
        let co_quet = self.chung_thu.quet.is_some();
        let mo_khac = self.chung_thu.mo_khac;
        let mut viec: Option<Viec> = None;
        let (mut lam_moi, mut doi_mo_khac) = (false, false);
        egui::Frame::new().fill(Color32::WHITE).stroke(Stroke::new(1.0, vien_ct())).corner_radius(kieu::goc(12, 3)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_height((cao - 2.0).max(60.0));
            ui.spacing_mut().item_spacing.y = 0.0;
            // Đầu khung
            egui::Frame::new().fill(if kieu::co_dien() { kieu::CD_NEN_DAI } else { Color32::from_rgb(0xEE, 0xF4, 0xFB) }).corner_radius(egui::CornerRadius { nw: kieu::goc(11, 2), ne: kieu::goc(11, 2), sw: 0, se: 0 }).inner_margin(egui::Margin::symmetric(12, 8)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    ui.label(RichText::new("Chứng thư số").font(font(13.5, true)).color(kieu::chu()));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let r = ui.add_enabled(!dang_tai, egui::Button::image(icon_svg::anh(ui.ctx(), "lam_moi", Some(kieu::CHU_PHU), egui::vec2(14.0, 14.0))).frame(false));
                        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, !dang_tai, "Làm mới chứng thư"));
                        if r.on_hover_text("Tìm lại chứng thư trên các USB token đang cắm").clicked() {
                            lam_moi = true;
                        }
                        if !khac.is_empty() {
                            let nhan = if mo_khac { "Ẩn chứng thư khác".to_owned() } else { format!("Chứng thư khác ({})", khac.len()) };
                            if kieu::link(ui, &nhan, kieu::XANH_CHU).clicked() {
                                doi_mo_khac = true;
                            }
                        }
                    });
                });
            });
            crate::giao_dien::khung_hop::ke_ngang(ui, vien_ct());
            egui::ScrollArea::vertical().id_salt("ks_ds_chung_thu").auto_shrink([false, false]).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                let chu_mo = |ui: &mut egui::Ui, t: &str| {
                    egui::Frame::new().inner_margin(egui::Margin::symmetric(12, 10)).show(ui, |ui| {
                        ui.add(egui::Label::new(RichText::new(t).font(font(13.0, false)).color(kieu::CHU_PHU)).wrap());
                    });
                };
                if dang_tai {
                    chu_mo(ui, "Đang tìm chứng thư…");
                    return;
                }
                if !co_quet {
                    return;
                }
                if chinh.is_empty() && khac.is_empty() {
                    chu_mo(ui, "Không thấy chứng thư nào. Cắm USB token rồi bấm nút làm mới ở góc trên.");
                    for d in &chan_doan {
                        chu_mo(ui, d);
                    }
                    return;
                }
                if chinh.is_empty() {
                    chu_mo(ui, "Không có chứng thư nào dùng được để ký. Xem lý do ở \"Chứng thư khác\".");
                }
                let hien_khac = if mo_khac { khac.as_slice() } else { &[] };
                for (thu, c) in chinh.iter().chain(hien_khac).enumerate() {
                    let tp = c.thumbprint.as_str();
                    let chon = chon_tp.as_deref() == Some(tp);
                    let dung = chon && da;
                    let luu = c.can_sign && self.co_pin_luu(tp, nguon);
                    let app_hoi = nguon.cach_nhap_pin(tp) == CachNhapPin::App;
                    let bam_duoc = c.can_sign && !khoa_ui;
                    let (r, ph) = ui.allocate_exact_size(egui::vec2(ui.available_width(), cao_dong()), if bam_duoc && !chon { Sense::click() } else { Sense::hover() });
                    ph.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, bam_duoc, chon, &c.common_name));
                    let re = ui.rect_contains_pointer(r);
                    let nen = if dung { Some(Color32::from_rgb(0xF1, 0xF8, 0xF0)) } else if chon { Some(if kieu::co_dien() { kieu::CD_CHON } else { Color32::from_rgb(0xF3, 0xF8, 0xFE) }) } else if re && bam_duoc { Some(if kieu::co_dien() { kieu::CD_NEN_DAI } else { Color32::from_rgb(0xF7, 0xF9, 0xFC) }) } else { None };
                    if let Some(n) = nen {
                        ui.painter().rect_filled(r, 0.0, n);
                    }
                    if thu > 0 {
                        ui.painter().hline(r.x_range(), r.top(), Stroke::new(1.0, VACH_MO));
                    }
                    let mo = if c.can_sign { 1.0 } else { 0.55 };
                    // Nút tròn chọn
                    let tam = egui::pos2(r.left() + 19.0, r.center().y);
                    if c.can_sign {
                        if chon {
                            ui.painter().circle_filled(tam, 6.5, if dung { kieu::XANH_LA } else { kieu::nhan() });
                            ui.painter().circle_filled(tam, 2.5, Color32::WHITE);
                        } else {
                            ui.painter().circle(tam, 6.0, Color32::WHITE, Stroke::new(1.3, kieu::CHU_MO));
                        }
                    }
                    // Phần cuối dòng: bề rộng theo trạng thái
                    let ly_do = c.reason.clone().unwrap_or_else(|| "Không dùng được để ký".to_owned());
                    let rong_phai = if !c.can_sign {
                        (ui.painter().layout_no_wrap(ly_do.clone(), font(12.0, false), kieu::CAM_CHU).size().x + 22.0).min(r.width() * 0.5)
                    } else if dung {
                        176.0
                    } else if chon && !luu && !(dang && chon) {
                        if app_hoi { 250.0 } else { 220.0 }
                    } else if luu || (dang && chon) {
                        160.0
                    } else {
                        92.0
                    };
                    let phai = Rect::from_min_max(egui::pos2(r.right() - 12.0 - rong_phai, r.top()), egui::pos2(r.right() - 12.0, r.bottom()));
                    // Tên, nhãn đơn vị cấp và "Đang dùng" sát ngay bên phải tên; dòng phụ bên dưới
                    let (x0, x1) = (r.left() + 36.0, phai.left() - 10.0);
                    let rong_chu = (x1 - x0).max(40.0);
                    // Các nhãn xếp lần lượt sau tên. Nhãn "Đang dùng" được giữ chỗ trước, nhãn đơn vị cấp (có thể dài) chỉ
                    // dùng phần còn lại và bị cắt đuôi nếu thiếu chỗ, nên hai nhãn không bao giờ đè lên nhau.
                    let rong_dang_dung = if dung { ui.painter().layout_no_wrap("Đang dùng".to_owned(), font(11.0, false), kieu::chu()).size().x + 14.0 + 6.0 } else { 0.0 };
                    let g_ten = crate::app::trang_chu::cat(ui.painter(), &c.common_name, font(13.0, false), kieu::chu().gamma_multiply(mo), (rong_chu - rong_dang_dung) * 0.6, false);
                    let y1 = r.top() + chu_de::khung(11.0);
                    let mut x = x0 + g_ten.size().x + 6.0;
                    ui.painter().galley(egui::pos2(x0, y1), g_ten, Color32::PLACEHOLDER);
                    let mut nhan = |ui: &egui::Ui, chu: &str, nen: Color32, vien: Option<Color32>, mau: Color32, chua_cho: f32| {
                        let con = (x1 - x - 14.0 - chua_cho).max(0.0);
                        if con < 24.0 {
                            return;
                        }
                        let g = crate::app::trang_chu::cat(ui.painter(), chu, font(11.0, false), mau, con, false);
                        let o = Rect::from_min_size(egui::pos2(x, y1), egui::vec2(g.size().x + 14.0, chu_de::khung(17.0)));
                        ui.painter().rect(o, if kieu::co_dien() { 3.0 } else { o.height() / 2.0 }, nen, Stroke::new(if vien.is_some() { 1.0 } else { 0.0 }, vien.unwrap_or(Color32::TRANSPARENT)), StrokeKind::Inside);
                        ui.painter().galley(egui::pos2(o.left() + 7.0, o.center().y - g.size().y / 2.0), g, Color32::PLACEHOLDER);
                        x = o.right() + 6.0;
                    };
                    if !c.issuer_common_name.is_empty() {
                        nhan(ui, &c.issuer_common_name, NHAN_KY_SO.nen_16(), None, NHAN_KY_SO.dam.gamma_multiply(mo), rong_dang_dung);
                    }
                    if c.is_expired {
                        nhan(ui, "Hết hạn", kieu::VANG_NEN, Some(kieu::VANG_VIEN), kieu::CAM_CHU, rong_dang_dung);
                    }
                    if dung {
                        nhan(ui, "Đang dùng", Color32::from_rgb(0xDF, 0xF3, 0xDC), Some(Color32::from_rgb(0x9B, 0xD3, 0x97)), Color32::from_rgb(0x1E, 0x4F, 0x18), 0.0);
                    }
                    // Dòng hai: chức vụ · cơ quan của chủ thể; dòng ba: token giữ khoá · hạn dùng
                    let chu_the = dong_phu(&c.subject);
                    let mut token: Vec<String> = c.key_provider.iter().cloned().collect();
                    token.push(format!("hạn {}", ngay_tu_unix(c.valid_to)));
                    for (thu_dong, chu) in [chu_the, token.join(" · ")].into_iter().filter(|t| !t.is_empty()).enumerate() {
                        let g = crate::app::trang_chu::cat(ui.painter(), &chu, font(12.0, false), kieu::CHU_PHU.gamma_multiply(mo), rong_chu, false);
                        ui.painter().galley(egui::pos2(x0, y1 + chu_de::khung(22.0) + thu_dong as f32 * chu_de::khung(18.0)), g, Color32::PLACEHOLDER);
                    }

                    if !c.can_sign {
                        // Lý do không chọn được, rõ nét trên nền vàng
                        let g = crate::app::trang_chu::cat(ui.painter(), &ly_do, font(12.0, false), kieu::CAM_CHU, phai.width() - 20.0, false);
                        let o = Rect::from_center_size(egui::pos2(phai.right() - (g.size().x + 20.0) / 2.0, phai.center().y), egui::vec2(g.size().x + 20.0, chu_de::khung(22.0)));
                        ui.painter().rect(o, if kieu::co_dien() { 3.0 } else { o.height() / 2.0 }, kieu::VANG_NEN, Stroke::new(1.0, kieu::VANG_VIEN), StrokeKind::Inside);
                        ui.painter().galley(egui::pos2(o.left() + 10.0, o.center().y - g.size().y / 2.0), g, Color32::PLACEHOLDER);
                        // Chữ vẽ bằng painter không có nhãn trợ năng: gắn nhãn cho khung lý do để trình đọc màn hình đọc được
                        let nhan_ly_do = ui.interact(o, ph.id.with("ly_do"), Sense::hover());
                        nhan_ly_do.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &ly_do));
                        nhan_ly_do.on_hover_text(format!("Không chọn được: {ly_do}")).on_hover_cursor(egui::CursorIcon::NotAllowed);
                        ph.on_hover_text(format!("Không chọn được: {ly_do}")).on_hover_cursor(egui::CursorIcon::NotAllowed);
                        continue;
                    }
                    let mut con = ui.new_child(egui::UiBuilder::new().max_rect(phai).layout(egui::Layout::right_to_left(egui::Align::Center)));
                    con.spacing_mut().item_spacing.x = 8.0;
                    if dung {
                        if kieu::nut(&mut con, None, "Ngắt", kieu::KieuNut::Thuong, !khoa_ui).clicked() {
                            viec = Some(Viec::Ngat);
                        }
                        con.label(RichText::new("Đã kết nối").font(font(13.0, false)).color(Color32::from_rgb(0x1E, 0x4F, 0x18)));
                        let (cham, _) = con.allocate_exact_size(egui::vec2(8.0, 8.0), Sense::hover());
                        con.painter().circle_filled(cham.center(), 4.0, kieu::XANH_LA);
                    } else if dang && chon {
                        con.label(RichText::new("Đang kết nối…").font(font(13.0, false)).color(kieu::CHU_PHU));
                        con.add(egui::Spinner::new().size(14.0));
                    } else if luu {
                        // PIN đã lưu: bình thường ghi "Đã lưu PIN"; rê chuột vào dòng thì hiện nút Dùng và "Quên PIN"
                        if re && !khoa_ui && !dang {
                            if kieu::nut(&mut con, None, "Dùng", kieu::KieuNut::Chinh, true).on_hover_text("Kết nối bằng mã PIN đã lưu, không phải nhập lại").clicked() {
                                viec = Some(Viec::Dung(tp.to_owned()));
                            }
                            if kieu::link(&mut con, "Quên PIN", kieu::XANH_CHU).on_hover_text("Xoá mã PIN đã lưu của token này").clicked() {
                                viec = Some(Viec::QuenPin(tp.to_owned()));
                            }
                        } else {
                            con.label(RichText::new("Đã lưu PIN").font(font(12.5, false)).color(kieu::CHU_VUA));
                            let (o, _) = con.allocate_exact_size(egui::vec2(13.0, 13.0), Sense::hover());
                            icon_svg::ve_net(&con, o, "chia_khoa", Some(kieu::CHU_VUA), 1.4);
                        }
                    } else if chon {
                        con.add_enabled_ui(!khoa_ui, |con| {
                            if kieu::nut(con, None, "Kết nối", kieu::KieuNut::Chinh, true).clicked() {
                                viec = Some(Viec::KetNoi);
                            }
                            if !app_hoi {
                                con.label(RichText::new("Token tự hỏi mã PIN").font(font(12.5, false)).color(kieu::CHU_PHU));
                            }
                        });
                    } else {
                        con.label(RichText::new(if da { "Chuyển sang" } else { "Chọn" }).font(font(12.5, false)).color(kieu::CHU_PHU));
                    }
                    if ph.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        viec = Some(Viec::Chon(tp.to_owned()));
                    }
                }
            });
        });
        if doi_mo_khac {
            self.chung_thu.mo_khac = !self.chung_thu.mo_khac;
        }
        if lam_moi {
            self.chung_thu.can_quet = true;
            self.chung_thu.pin_luu.clear();
        }
        match viec {
            None => {}
            Some(Viec::Ngat) => self.ngat_ket_noi(),
            Some(Viec::Chon(tp)) => self.chon_chung_thu(tp),
            Some(Viec::QuenPin(tp)) => {
                let _ = self.kho_pin.xoa(&tp);
                self.chung_thu.pin_luu.remove(&tp);
                // Token này đang kết nối thì ngắt luôn: khoá đã mở còn giữ trong phiên thì lần ký sau vẫn không hỏi PIN
                let dang_dung = self.chung_thu.chon.as_deref() == Some(tp.as_str()) && self.da_ket_noi();
                if dang_dung {
                    self.ngat_ket_noi();
                }
                self.bao(if dang_dung { "Đã xoá mã PIN đã lưu và ngắt kết nối: lần ký sau phải nhập lại mã PIN" } else { "Đã xoá mã PIN đã lưu của token này: lần ký sau phải nhập lại mã PIN" });
            }
            Some(Viec::Dung(tp)) => {
                self.chon_chung_thu(tp);
                self.ket_noi(cfg, nguon);
            }
            // Hộp nhập PIN (như lúc bấm Ký số khi chưa kết nối) lo phần hỏi PIN, báo sai và hỏi lại
            Some(Viec::KetNoi) => self.ket_noi(cfg, nguon),
        }
    }

    /// Chọn chứng thư `tp`; đang kết nối chứng thư khác thì ngắt, chờ kết nối bằng token mới.
    fn chon_chung_thu(&mut self, tp: String) {
        if self.chung_thu.chon.as_deref() != Some(tp.as_str()) {
            self.ngat_ket_noi();
            self.chung_thu.chon = Some(tp);
        }
    }
}

/// Chứng thư do một CA Việt Nam cấp (tên nhà cấp có nước `C=VN`).
pub(super) fn la_ca_viet_nam(c: &CertEntry) -> bool {
    c.issuer.split(',').filter_map(|p| p.trim().split_once('=')).any(|(k, v)| k.trim().eq_ignore_ascii_case("C") && v.trim().eq_ignore_ascii_case("VN"))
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
    fn chon_chung_thu_moi_nhat_con_han() {
        use crate::chuc_nang::ky_so::gui::tests::muc;
        let mut cu = muc("An", "cu", true);
        cu.valid_to = 1_800_000_000;
        let mut moi = muc("An", "moi", true);
        moi.valid_to = 1_950_000_000;
        let mut het = muc("An", "het", true);
        (het.valid_to, het.is_expired, het.can_sign) = (2_000_000_000, true, false);
        let ds = [cu.clone(), het, moi.clone()];
        assert_eq!(chung_thu_moi_nhat(&ds).map(|c| c.thumbprint.as_str()), Some("moi"), "bỏ chứng thư hết hạn / không ký được");
        // Cùng hạn: giữ cái gặp trước
        let mut moi2 = moi.clone();
        moi2.thumbprint = "moi2".into();
        assert_eq!(chung_thu_moi_nhat(&[moi, moi2]).map(|c| c.thumbprint.as_str()), Some("moi"));
        assert!(chung_thu_moi_nhat(&[muc("B", "x", false)]).is_none());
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
