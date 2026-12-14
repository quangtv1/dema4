//! Hộp chọn Google Sheet + tab sẽ ghi kết quả bóc tách: dán link → đọc danh sách tab (nút Cập nhật đọc lại) → chọn tab
//! có sẵn trong ô thả xuống hoặc "Tạo tab mới" (tên mặc định hoặc tự nhập) → xem 10 dòng đầu cùng số dòng OK / chưa OK.
//! Đọc Sheet chạy ở luồng nền bằng cách ghi Drive của Cấu hình (tài khoản Google / service account).

use std::sync::mpsc::{self, Receiver, TryRecvError};

use eframe::egui::{self, Color32, RichText};

use crate::chuc_nang::boc_tach::core::{sheet, tron_sheet};
use crate::chung::cau_hinh::CauHinhBocTach;
use crate::chung::google_drive as gd;
use crate::giao_dien::chu_de;
use crate::giao_dien::dinh_dang::so_nguyen;
use crate::giao_dien::khung_hop as kh;
use crate::giao_dien::rh;

/// Cỡ hộp cố định (mẫu Red Hat).
const RONG_HOP: f32 = 760.0;
const CAO_HOP: f32 = 640.0;

/// Số dòng dữ liệu xem trước (không tính dòng tiêu đề).
const SO_DONG_XEM: usize = 10;

/// Sheet + tab người dùng vừa chọn.
pub(crate) struct SheetDaChon {
    pub link: String,
    /// Tên file Google Sheet (đọc từ Sheet).
    pub ten: String,
    pub tab: String,
    /// Có ghi Google Sheet lần chạy này (checkbox Google Sheet).
    pub dung_sheet: bool,
    /// Tab Excel sẽ ghi (Excel luôn ghi; tab chưa có thì tự tạo).
    pub tab_excel: String,
    /// File Excel người dùng chọn lại bằng nút Chọn (None = giữ file mặc định của profile).
    pub file_excel: Option<std::path::PathBuf>,
}

/// Bảng xem trước từ cả tab (dòng tiêu đề + dữ liệu): vài dòng đầu và số dòng OK / chưa OK.
fn bang_xem(b: Vec<Vec<String>>) -> BangXem {
    let trang_thai = b.first().is_some_and(|h| h.iter().any(|c| c == tron_sheet::COT_DUONG_DAN)).then(|| {
        let ok = tron_sheet::trang_thai_theo_khoa(&b);
        let n_ok = ok.values().filter(|v| **v).count();
        (n_ok, ok.len() - n_ok)
    });
    BangXem { tong: b.len().saturating_sub(1), dau: b.into_iter().take(SO_DONG_XEM + 1).collect(), trang_thai }
}

/// Xem trước 1 tab: vài dòng đầu + đếm trạng thái theo cột Trạng thái.
struct XemTab {
    tab: String,
    kq: Result<BangXem, String>,
}

struct BangXem {
    /// Dòng tiêu đề + tối đa `SO_DONG_XEM` dòng đầu.
    dau: Vec<Vec<String>>,
    tong: usize,
    /// (OK, chưa OK) khi tab có cột Đường dẫn của app; `None` = tab không phải bảng kết quả bóc tách.
    trang_thai: Option<(usize, usize)>,
}

pub(crate) struct HopChonSheet {
    link: String,
    tab: String,
    /// Tab ghi khi để trống: tên thư mục nguồn (1 nguồn) / tên profile (nhiều nguồn).
    tab_mac_dinh: String,
    /// Link đã đọc + kết quả (tên Sheet, danh sách tab).
    doc: Option<(String, Result<(String, Vec<String>), String>)>,
    nhan_doc: Option<(String, Receiver<Result<(String, Vec<String>), String>>)>,
    xem: Option<XemTab>,
    nhan_xem: Option<(String, Receiver<Result<BangXem, String>>)>,
    /// Đang ở chế độ "Tạo tab mới" (ô chọn tab hiện tên tab mới để nhập).
    tao_moi: bool,
    /// Đã xét lần đầu có danh sách tab (tab sẽ ghi chưa có trên Sheet thì mở sẵn chế độ tạo tab mới).
    da_khoi_tao: bool,
    /// Checkbox Google Sheet.
    dung_sheet: bool,
    /// File Excel sẽ ghi (có thể chưa tồn tại → tự tạo) và các tab đang có trong file.
    excel_f: Option<std::path::PathBuf>,
    excel_tabs: Result<Vec<String>, String>,
    excel_tab: String,
    excel_tao_moi: bool,
    /// Xem trước tab Excel đang chọn.
    excel_xem: Option<XemTab>,
    /// Đang xem phần Google Sheet (không thì phần Excel).
    dang_xem_sheet: bool,
    /// Đã chọn lại file Excel bằng nút Chọn.
    excel_doi: bool,
    /// Đang duyệt Drive để chọn Google Sheet (thay phần thân hộp).
    duyet: Option<DuyetSheet>,
}

/// Duyệt Drive của tài khoản đã đăng nhập, bắt đầu từ thư mục Drive mặc định trong Cấu hình: vào thư mục con, bấm Sheet để chọn.
/// `duong` = [thư mục…] đang mở (rỗng = danh sách Drive).
struct DuyetSheet {
    email: String,
    duong: Vec<gd::MucDrive>,
    thu_muc: Vec<gd::MucDrive>,
    sheet: Vec<gd::MucDrive>,
    nhan: Option<Receiver<Result<(Vec<gd::MucDrive>, Vec<gd::MucDrive>), String>>>,
    loi: Option<String>,
}

impl DuyetSheet {
    fn moi(ctx: &egui::Context, email: String, goc: Option<gd::MucDrive>) -> Self {
        let mut d = Self { email, duong: goc.into_iter().collect(), thu_muc: Vec::new(), sheet: Vec::new(), nhan: None, loi: None };
        d.tai(ctx);
        d
    }

    fn tai(&mut self, ctx: &egui::Context) {
        let (email, cha) = (self.email.clone(), self.duong.last().map(|m| m.id.clone()));
        let (gui, nhan) = mpsc::channel();
        let ctx2 = ctx.clone();
        self.loi = None;
        std::thread::spawn(move || {
            let kq = crate::chung::google_oauth::token_email(&email).and_then(|tk| match cha {
                None => gd::ds_drive(&tk).map(|d| (d, Vec::new())),
                Some(c) => gd::ds_thu_muc(&tk, &c).and_then(|t| gd::ds_sheet(&tk, &c).map(|s| (t, s))),
            });
            let _ = gui.send(kq);
            ctx2.request_repaint();
        });
        self.nhan = Some(nhan);
    }

    fn nhan(&mut self, ctx: &egui::Context) {
        let Some(n) = &self.nhan else { return };
        match n.try_recv() {
            Ok(kq) => {
                self.nhan = None;
                match kq {
                    Ok((t, s)) => (self.thu_muc, self.sheet) = (t, s),
                    Err(e) => {
                        self.thu_muc.clear();
                        self.sheet.clear();
                        self.loi = Some(e);
                    }
                }
            }
            Err(TryRecvError::Disconnected) => self.nhan = None,
            Err(TryRecvError::Empty) => ctx.request_repaint_after(std::time::Duration::from_millis(120)),
        }
    }
}

impl HopChonSheet {
    /// Thêm phần Excel: file ghi, tab đang chọn (trống = tab mặc định) và trạng thái checkbox Google Sheet.
    pub(crate) fn voi_excel(mut self, f: Option<std::path::PathBuf>, tab: &str, dung_sheet: bool) -> Self {
        self.excel_tabs = f.as_deref().map_or(Ok(Vec::new()), crate::chuc_nang::boc_tach::core::excel::doc_cac_tab);
        self.excel_tao_moi = self.excel_tabs.as_ref().is_ok_and(|t| !t.iter().any(|x| x == tab));
        self.excel_tab = tab.to_string();
        self.excel_f = f;
        self.dung_sheet = dung_sheet;
        self.dang_xem_sheet = dung_sheet;
        self
    }

    /// Tick sẵn Google Sheet (mở từ lệnh chọn Google Sheet).
    pub(crate) fn bat_sheet(&mut self) {
        self.dung_sheet = true;
        self.dang_xem_sheet = true;
    }

    fn tab_excel_ghi(&self) -> String {
        Some(self.excel_tab.trim()).filter(|t| !t.is_empty()).unwrap_or(crate::chuc_nang::boc_tach::core::excel::TAB).to_string()
    }

    /// Mở hộp với Sheet / tab đang chọn (có link thì đọc ngay danh sách tab).
    pub(crate) fn moi(link: &str, tab: &str, tab_mac_dinh: &str) -> Self {
        Self { link: link.trim().to_string(), tab: tab.trim().to_string(), tab_mac_dinh: tab_mac_dinh.trim().to_string(), doc: None, nhan_doc: None, xem: None, nhan_xem: None, tao_moi: false, da_khoi_tao: false, dung_sheet: false, excel_f: None, excel_tabs: Ok(Vec::new()), excel_tab: String::new(), excel_tao_moi: false, excel_xem: None, dang_xem_sheet: false, excel_doi: false, duyet: None }
    }

    fn tab_ghi(&self) -> String {
        if self.tab.trim().is_empty() { self.tab_mac_dinh.clone() } else { self.tab.trim().to_string() }
    }

    fn doc_sheet(&mut self, cfg: &CauHinhBocTach, ctx: &egui::Context) {
        let link = self.link.trim().to_string();
        let (gui, nhan) = mpsc::channel();
        let cach = cfg.cach_ghi_drive();
        let ctx2 = ctx.clone();
        std::thread::spawn(move || {
            let _ = gui.send(cach.and_then(|c| sheet::doc_ten_va_tab(&c, &link)));
            ctx2.request_repaint();
        });
        self.nhan_doc = Some((self.link.trim().to_string(), nhan));
        self.xem = None;
        self.nhan_xem = None;
    }

    fn xem_tab(&mut self, cfg: &CauHinhBocTach, tab: String, ctx: &egui::Context) {
        let (gui, nhan) = mpsc::channel();
        let dich = crate::chuc_nang::boc_tach::gui::ket_qua::dich_sa(cfg, &self.link, &tab);
        let ctx2 = ctx.clone();
        std::thread::spawn(move || {
            let kq = dich.and_then(|d| d.doc_bang()).map(bang_xem);
            let _ = gui.send(kq);
            ctx2.request_repaint();
        });
        self.nhan_xem = Some((tab, nhan));
    }

    /// Nhận kết quả các lần đọc nền.
    fn nhan(&mut self) {
        if let Some((link, n)) = &self.nhan_doc {
            match n.try_recv() {
                Ok(kq) => {
                    self.doc = Some((link.clone(), kq));
                    self.nhan_doc = None;
                }
                Err(TryRecvError::Disconnected) => self.nhan_doc = None,
                Err(TryRecvError::Empty) => {}
            }
        }
        if let Some((tab, n)) = &self.nhan_xem {
            match n.try_recv() {
                Ok(kq) => {
                    self.xem = Some(XemTab { tab: tab.clone(), kq });
                    self.nhan_xem = None;
                }
                Err(TryRecvError::Disconnected) => self.nhan_xem = None,
                Err(TryRecvError::Empty) => {}
            }
        }
    }

    /// Vẽ hộp. `Some(Some(..))` = đã chọn, `Some(None)` = huỷ / đóng, `None` = còn mở.
    pub(crate) fn ve(&mut self, ctx: &egui::Context, cfg: &CauHinhBocTach) -> Option<Option<SheetDaChon>> {
        self.nhan();
        let link_dung = sheet::id_sheet(&self.link).is_some();
        // Có link mới chưa đọc → đọc danh sách tab
        let da_doc_link = self.doc.as_ref().is_some_and(|(l, _)| *l == self.link.trim()) || self.nhan_doc.as_ref().is_some_and(|(l, _)| *l == self.link.trim());
        if link_dung && !da_doc_link {
            self.doc_sheet(cfg, ctx);
        }
        let tabs: Vec<String> = match &self.doc {
            Some((l, Ok((_, t)))) if *l == self.link.trim() => t.clone(),
            _ => Vec::new(),
        };
        // Lần đầu có danh sách tab: tab sẽ ghi chưa có trên Sheet thì mở sẵn ở chế độ tạo tab mới
        if !self.da_khoi_tao && !tabs.is_empty() {
            self.da_khoi_tao = true;
            self.tao_moi = !tabs.contains(&self.tab_ghi());
        }
        // Tab đang chọn đã có trên Sheet → xem trước (đọc lại khi đổi tab)
        let tab_ghi = self.tab_ghi();
        let co_tab = tabs.iter().any(|t| *t == tab_ghi);
        let dang_xem = self.xem.as_ref().is_some_and(|x| x.tab == tab_ghi) || self.nhan_xem.as_ref().is_some_and(|(t, _)| *t == tab_ghi);
        if co_tab && !dang_xem {
            self.xem_tab(cfg, tab_ghi.clone(), ctx);
        }
        if self.nhan_doc.is_some() || self.nhan_xem.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(150));
        }
        let doc_ok = matches!(&self.doc, Some((l, Ok(_))) if *l == self.link.trim()) && self.nhan_doc.is_none();
        let la_rh = !chu_de::la_co_dien(ctx);
        let (chan_chu, chan_loi, chan_goi_y) = if self.dung_sheet { self.thong_tin_chan(cfg, link_dung, co_tab) } else { self.chan_excel() };
        // Tên tab Excel mới sai quy tắc của Excel: báo ngay ở chân hộp, không đợi tới lúc ghi mới lỗi
        let loi_tab = self.loi_ten_tab_excel();
        let (chan_chu, chan_loi, chan_goi_y) = match &loi_tab {
            Some(e) => (e.clone(), true, e.clone()),
            None => (chan_chu, chan_loi, chan_goi_y),
        };
        // Google Sheet bật: link đã đọc được, hoặc để trống để app tạo Sheet mới trong thư mục Drive mặc định
        let sheet_moi = self.link.trim().is_empty() && !cfg.drive_sheet.link.trim().is_empty();
        let ghi_duoc = (!self.dung_sheet || (doc_ok && !tab_ghi.is_empty()) || sheet_moi) && self.excel_tabs.is_ok() && loi_tab.is_none();
        let dang_doc = self.nhan_doc.is_some() || self.nhan_xem.is_some();
        let mut xong: Option<bool> = None;
        let mut doc_lai = false;
        let mut dong = false;
        let tieu_de = "Chọn nơi ghi kết quả";
        if la_rh {
            // Hộp cố định cỡ: đổi tab, tạo tab mới hay nạp lại đều không làm hộp co giãn
            // Gần full cửa sổ: chừa ~110 px hai bên, ~75 px trên dưới; cửa sổ nhỏ thì co lại (tối thiểu cỡ cũ)
            let man = ctx.content_rect();
            let kich = egui::vec2((man.width() - 220.0).max(RONG_HOP), (man.height() - 150.0).max(CAO_HOP));
            let cao_hieu = kich.y.min(man.height() - 40.0);
            let cao_than = cao_hieu - 2.0 * chu_de::khung(62.0);
            let ph = rh::hop(ctx, "bt_hop_chon_sheet", kich, tieu_de, &mut dong, |ui| {
                egui::Frame::new().inner_margin(egui::Margin { left: 24, right: 24, top: 0, bottom: 0 }).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.set_height(cao_than);
                    ui.spacing_mut().item_spacing = egui::vec2(8.0, 12.0);
                    self.ve_than(ui, true, cfg, &tabs, link_dung, &mut doc_lai);
                });
                rh::chan_hop(
                    ui,
                    |ui| {
                        // Khối chữ có giới hạn bề rộng riêng để không kéo hai nút vào giữa
                        ui.scope(|ui| {
                            ui.set_max_width((ui.available_width() - 290.0).max(80.0));
                            if dang_doc {
                                ui.spinner();
                            }
                            let r = ui.add(egui::Label::new(RichText::new(&chan_chu).font(rh::chu(12.5)).color(if chan_loi { rh::DO } else { rh::CHU_PHU })).truncate());
                            if !chan_goi_y.is_empty() {
                                r.on_hover_text(&chan_goi_y);
                            }
                        });
                    },
                    |ui| {
                        if nut_thuong(ui, "Áp dụng", true, ghi_duoc).clicked() {
                            xong = Some(true);
                        }
                        if nut_thuong(ui, "Huỷ", false, true).clicked() {
                            xong = Some(false);
                        }
                    },
                );
            });
            if dong || ph.should_close() {
                xong.get_or_insert(false);
            }
        } else {
            let ph = kh::hop(ctx, "bt_hop_chon_sheet", RONG_HOP, tieu_de, |ui| {
                egui::Frame::new().inner_margin(egui::Margin::same(14)).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 6.0;
                    self.ve_than(ui, false, cfg, &tabs, link_dung, &mut doc_lai);
                });
                kh::chan(ui, |ui| {
                    ui.scope(|ui| {
                        ui.set_max_width((ui.available_width() - 200.0).max(80.0));
                        let r = ui.add(egui::Label::new(RichText::new(&chan_chu).size(11.5).color(if chan_loi { chu_de::DO } else { chu_de::CHU_PHU })).truncate());
                        if !chan_goi_y.is_empty() {
                            r.on_hover_text(&chan_goi_y);
                        }
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.add_enabled(ghi_duoc, kh::nut_chan_mau("Áp dụng", rh::XANH)).clicked() {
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
        }
        if doc_lai {
            self.doc_sheet(cfg, ctx);
        }
        match xong? {
            false => Some(None),
            true => {
                let ten = match &self.doc {
                    Some((_, Ok((t, _)))) => t.clone(),
                    _ => String::new(),
                };
                Some(Some(SheetDaChon { link: self.link.trim().to_string(), ten, tab: self.tab_ghi(), dung_sheet: self.dung_sheet, tab_excel: self.tab_excel_ghi(), file_excel: self.excel_f.clone().filter(|_| self.excel_doi) }))
            }
        }
    }

    /// Thân hộp: hàng link + Cập nhật, hàng tab (ô chọn + số dòng, hoặc tên tab mới), bảng xem trước.
    fn ve_than(&mut self, ui: &mut egui::Ui, la_rh: bool, cfg: &CauHinhBocTach, tabs: &[String], link_dung: bool, doc_lai: &mut bool) {
        let cao_o = if la_rh { rh::cao(ui.ctx(), 32.0) } else { chu_de::khung(24.0) };
        let rong_nhan = chu_de::khung(74.0);
        let font = if la_rh { rh::chu(13.5) } else { egui::FontId::proportional(chu_de::co(12.0)) };
        let mau_phu = if la_rh { rh::CHU_PHU } else { chu_de::CHU_PHU };
        let nhan = |ui: &mut egui::Ui, chu: &str| {
            let (r, _) = ui.allocate_exact_size(egui::vec2(rong_nhan, cao_o), egui::Sense::hover());
            ui.put(r, egui::Label::new(RichText::new(chu).font(font.clone()).color(mau_phu)).selectable(false));
        };
        if self.duyet.is_some() {
            self.ve_duyet(ui, la_rh, cao_o, &font);
            return;
        }
        // Hai khối xếp trên dưới: Excel (luôn ghi, nền xanh lá) rồi Google Sheet (tuỳ chọn, nền xanh dương, xám khi tắt).
        // Chiều cao còn lại chia đều cho hai bảng xem mẫu.
        let cao_cd = if la_rh { 2.0 * (chu_de::khung(40.0) + 2.0 * (cao_o + 8.0) + 26.0) + 12.0 } else { 0.0 };
        let cao_xem = if la_rh { ((ui.available_height() - cao_cd) / 2.0).clamp(64.0, 360.0) } else { chu_de::khung(96.0) };
        let mau = |nen: Color32, vien: Color32, dai: Color32, chu: Color32| (nen, vien, dai, chu);
        let (mau_ex, mau_sh) = (
            mau(Color32::from_rgb(0xf6, 0xfb, 0xf7), Color32::from_rgb(0x9f, 0xd3, 0xae), Color32::from_rgb(0xe3, 0xf3, 0xe8), Color32::from_rgb(0x1d, 0x6b, 0x35)),
            if self.dung_sheet { mau(Color32::from_rgb(0xf5, 0xf9, 0xfe), Color32::from_rgb(0x9e, 0xc2, 0xee), Color32::from_rgb(0xe1, 0xed, 0xfb), Color32::from_rgb(0x0b, 0x4f, 0x9e)) } else { mau(rh::XAM_NEN, rh::VIEN, rh::XAM, rh::CHU_PHU) },
        );
        let chu_tieu = if la_rh { rh::dam(14.5) } else { egui::FontId::proportional(chu_de::co(13.0)) };
        // Một khối: dải tiêu đề (tên, chú thích, công tắc Sử dụng bên phải) + thân
        let ve_khoi = |ui: &mut egui::Ui, m: (Color32, Color32, Color32, Color32), ten: &str, ghi_chu: &str, tip: &str, bat: &mut bool, khoa: bool, than: &mut dyn FnMut(&mut egui::Ui)| {
            egui::Frame::new().fill(m.0).stroke(egui::Stroke::new(1.0, m.1)).corner_radius(10).show(ui, |ui| {
                ui.set_width(ui.available_width());
                egui::Frame::new().fill(m.2).corner_radius(egui::CornerRadius { nw: 10, ne: 10, sw: 0, se: 0 }).inner_margin(egui::Margin::symmetric(14, 8)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(ten).font(chu_tieu.clone()).color(m.3));
                        ui.label(RichText::new(ghi_chu).font(font.clone()).color(mau_phu)).on_hover_text(tip);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            cong_tac(ui, &format!("Sử dụng {ten}"), bat, khoa, &font);
                        });
                    });
                });
                egui::Frame::new().inner_margin(egui::Margin::symmetric(14, 10)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().item_spacing.y = 8.0;
                    ui.visuals_mut().extreme_bg_color = Color32::WHITE;
                    than(ui);
                });
            });
        };
        let mut excel_luon_bat = true;
        ve_khoi(
            ui,
            mau_ex,
            "Excel",
            "(Luôn được ghi)",
            "Chưa có file thì tạo cạnh thư mục PDF, chưa có tab thì thêm. Ghi lại file: các tab KHÁC giữ giá trị nhưng mất định dạng và công thức.",
            &mut excel_luon_bat,
            true,
            &mut |ui| self.ve_excel(ui, la_rh, &cfg.thu_muc_mac_dinh, &nhan, cao_o, &font, cao_xem),
        );
        let mut dung = self.dung_sheet;
        let mut sheet_hien = self.dung_sheet;
        ve_khoi(
            ui,
            mau_sh,
            "Google Sheet",
            "(Tuỳ chọn · lỗi thì dùng Excel)",
            "Tick để ghi thêm vào Sheet. Khi bóc tách, trạng thái lấy từ Sheet; không tick hoặc không đọc được Sheet thì lấy từ Excel.",
            &mut dung,
            false,
            &mut |ui| {
                ui.add_enabled_ui(sheet_hien, |ui| self.ve_sheet(ui, la_rh, cfg, tabs, link_dung, doc_lai, cao_o, &font, &nhan, mau_phu, cao_xem));
            },
        );
        self.dung_sheet = dung;
        sheet_hien = self.dung_sheet;
        let _ = sheet_hien;
    }

    /// Thay thân hộp khi duyệt Drive: đường dẫn (bấm để lùi), thư mục con, Google Sheet; bấm Sheet = chọn.
    fn ve_duyet(&mut self, ui: &mut egui::Ui, la_rh: bool, cao_o: f32, font: &egui::FontId) {
        let ctx = ui.ctx().clone();
        let Some(d) = &mut self.duyet else { return };
        d.nhan(&ctx);
        let (mut lui, mut vao, mut chon, mut thoat): (Option<usize>, Option<gd::MucDrive>, Option<gd::MucDrive>, bool) = (None, None, None, false);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.label(RichText::new(format!("Google Drive · {}", d.email)).font(font.clone()).color(if la_rh { rh::CHU_PHU } else { chu_de::CHU_PHU }));
        });
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            if d.duong.is_empty() {
                ui.label(RichText::new("Drive").font(font.clone()).strong());
            } else if ui.link(RichText::new("Drive").font(font.clone())).on_hover_text("Về danh sách Drive").clicked() {
                lui = Some(0);
            }
            for (i, m) in d.duong.iter().enumerate() {
                ui.label("›");
                if i + 1 == d.duong.len() {
                    ui.label(RichText::new(&m.ten).font(font.clone()).strong());
                } else if ui.link(RichText::new(&m.ten).font(font.clone())).clicked() {
                    lui = Some(i + 1);
                }
            }
        });
        let cao = (ui.available_height() - cao_o - 12.0).max(120.0);
        egui::Frame::new().stroke(egui::Stroke::new(1.0, if la_rh { rh::VIEN } else { chu_de::VIEN_NHAT })).corner_radius(8).inner_margin(6).show(ui, |ui| {
            ui.set_width(ui.available_width());
            egui::ScrollArea::vertical().max_height(cao - 14.0).min_scrolled_height(cao - 14.0).auto_shrink([false, false]).show(ui, |ui| {
                if d.nhan.is_some() {
                    ui.label(RichText::new("Đang tải…").font(font.clone()).color(rh::CHU_PHU));
                } else if let Some(e) = &d.loi {
                    ui.label(RichText::new(e).font(font.clone()).color(rh::DO));
                } else if d.thu_muc.is_empty() && d.sheet.is_empty() {
                    ui.label(RichText::new(if d.duong.is_empty() { "Không thấy Drive nào" } else { "Thư mục này không có thư mục con hay Google Sheet" }).font(font.clone()).color(rh::CHU_PHU));
                }
                for m in &d.thu_muc {
                    if ui.selectable_label(false, RichText::new(format!("›  {}", m.ten)).font(font.clone())).clicked() {
                        vao = Some(m.clone());
                    }
                }
                for m in &d.sheet {
                    if ui.selectable_label(false, RichText::new(format!("▦  {}", m.ten)).font(font.clone()).color(if la_rh { rh::XANH } else { chu_chinh_co_dien() })).on_hover_text("Chọn Google Sheet này").clicked() {
                        chon = Some(m.clone());
                    }
                }
            });
        });
        ui.horizontal(|ui| {
            if nut_thuong(ui, "Quay lại", false, true).clicked() {
                thoat = true;
            }
            ui.label(RichText::new("Bấm tên thư mục để vào, bấm biểu tượng ▦ để chọn Google Sheet").font(font.clone()).color(if la_rh { rh::CHU_PHU } else { chu_de::CHU_PHU }));
        });
        if let Some(i) = lui {
            d.duong.truncate(i);
            d.tai(&ctx);
        }
        if let Some(m) = vao {
            d.duong.push(m);
            d.tai(&ctx);
        }
        if let Some(m) = chon {
            self.link = format!("https://docs.google.com/spreadsheets/d/{}/edit", m.id);
            self.tab.clear();
            self.tao_moi = false;
            self.da_khoi_tao = false;
            thoat = true;
        }
        if thoat {
            self.duyet = None;
        }
    }

    /// Phần Excel: file ghi (luôn bật) + ô chọn tab hoặc tạo tab mới.
    fn ve_excel(&mut self, ui: &mut egui::Ui, la_rh: bool, cfg_mac_dinh: &str, nhan: &dyn Fn(&mut egui::Ui, &str), cao_o: f32, font: &egui::FontId, cao_xem: f32) {
        let mut doc_lai = false;
        ui.horizontal(|ui| {
            nhan(ui, "File Excel");
            let rong_nut = if la_rh { rh::rong_nut(ui.painter(), "Cập nhật", &rh::chu(13.0), None, 14.0) + rh::rong_nut(ui.painter(), "Chọn", &rh::chu(13.0), None, 14.0) + ui.spacing().item_spacing.x } else { chu_de::khung(72.0) * 2.0 + ui.spacing().item_spacing.x };
            let mut f = self.excel_f.as_ref().map_or_else(String::new, |f| f.display().to_string());
            let moi = self.excel_f.as_ref().is_some_and(|f| !f.exists());
            let o = ui.add_enabled(false, o_nhap(la_rh, cao_o, &mut f).desired_width((ui.available_width() - rong_nut - ui.spacing().item_spacing.x).max(60.0)));
            if moi {
                o.on_disabled_hover_text("File chưa có: app tự tạo khi chạy");
            }
            if nut_thuong(ui, "Chọn", false, true).on_hover_text("Chọn file Excel khác (mở sẵn thư mục mặc định trong Cấu hình)").clicked() {
                let mut hop = rfd::FileDialog::new().add_filter("Excel", &["xlsx"]);
                let thu_muc = self.excel_f.as_deref().and_then(|f| f.parent()).filter(|d| d.is_dir()).map(|d| d.to_path_buf()).or_else(|| Some(std::path::PathBuf::from(cfg_mac_dinh.trim())).filter(|d| d.is_dir()));
                if let Some(d) = thu_muc {
                    hop = hop.set_directory(d);
                }
                if let Some(f) = hop.pick_file() {
                    self.excel_f = Some(f);
                    self.excel_doi = true;
                    doc_lai = true;
                }
            }
            if nut_thuong(ui, "Cập nhật", false, self.excel_f.is_some()).on_hover_text("Đọc lại danh sách tab và dữ liệu của file (khi vừa sửa file bằng Excel)").clicked() {
                doc_lai = true;
            }
        });
        if doc_lai {
            self.excel_tabs = self.excel_f.as_deref().map_or(Ok(Vec::new()), crate::chuc_nang::boc_tach::core::excel::doc_cac_tab);
            self.excel_xem = None;
            if self.excel_doi {
                // File mới chọn: giữ tên tab nếu có trong file, không thì tab mặc định
                let co = self.excel_tabs.as_ref().is_ok_and(|t| t.iter().any(|x| *x == self.excel_tab));
                self.excel_tao_moi = !co;
            }
        }
        let tabs = self.excel_tabs.clone().unwrap_or_default();
        let tab_chon = self.tab_excel_ghi();
        ui.horizontal(|ui| {
            nhan(ui, "Tab sẽ ghi");
            let ten_chon = if self.excel_tao_moi { "＋ Tạo tab mới".to_string() } else { tab_chon.clone() };
            let mut chon: Option<Option<String>> = None;
            if la_rh {
                super::kieu_red_hat::kieu_o(ui, cao_o);
            }
            egui::ComboBox::from_id_salt("bt_hop_chon_tab_excel").icon(crate::giao_dien::widget::mui_ten_chon).truncate().width(chu_de::khung(300.0)).selected_text(ten_chon).show_ui(ui, |ui| {
                for t in &tabs {
                    if ui.add(egui::Button::selectable(!self.excel_tao_moi && *t == tab_chon, t)).clicked() {
                        chon = Some(Some(t.clone()));
                    }
                }
                if !tabs.is_empty() {
                    ui.separator();
                }
                if ui.add(egui::Button::selectable(self.excel_tao_moi, "＋ Tạo tab mới…")).clicked() {
                    chon = Some(None);
                }
            });
            match chon {
                Some(Some(t)) => {
                    self.excel_tao_moi = false;
                    self.excel_tab = t;
                }
                Some(None) => {
                    self.excel_tao_moi = true;
                    self.excel_tab = crate::chuc_nang::boc_tach::core::excel::TAB.to_string();
                }
                None => {}
            }
            if self.excel_tao_moi {
                ui.label(RichText::new("Tên tab mới").font(font.clone()).color(if la_rh { rh::XANH } else { chu_chinh_co_dien() }));
                ui.add(o_nhap(la_rh, cao_o, &mut self.excel_tab).desired_width(ui.available_width()).hint_text(crate::chuc_nang::boc_tach::core::excel::TAB));
            } else if let Some(Ok(b)) = self.excel_xem.as_ref().filter(|x| x.tab == tab_chon).map(|x| &x.kq) {
                ve_so_dong(ui, b, la_rh);
            }
        });
        // Tab có sẵn: xem trước (đọc file một lần cho mỗi tab chọn); chưa có file / tab thì mô tả sẽ tạo gì
        let tab_chon = self.tab_excel_ghi();
        let co_tab = !self.excel_tao_moi && tabs.iter().any(|t| *t == tab_chon);
        if co_tab && self.excel_xem.as_ref().is_none_or(|x| x.tab != tab_chon) {
            let kq = self.excel_f.as_deref().map_or_else(|| Ok(Vec::new()), |f| crate::chuc_nang::boc_tach::core::excel::doc_bang_tab(f, &tab_chon)).map(bang_xem);
            self.excel_xem = Some(XemTab { tab: tab_chon.clone(), kq });
        }
        let file_co = self.excel_f.as_ref().is_some_and(|f| f.exists());
        let trong = if !file_co {
            format!("Chưa có file — lần chạy đầu sẽ tạo mới file này, tab «{tab_chon}»")
        } else if !co_tab {
            format!("Tab «{tab_chon}» chưa có — lần chạy đầu sẽ tạo mới trong file này")
        } else {
            format!("Tab «{tab_chon}» chưa có dữ liệu")
        };
        ve_xem(ui, "bt_xem_excel", self.excel_xem.as_ref().filter(|x| co_tab && x.tab == tab_chon), false, la_rh, cao_xem, &trong);
    }

    /// Tên tab Excel mới không hợp lệ (Excel giới hạn 31 ký tự, cấm `[ ] : * ? / \\`, không mở/đóng bằng dấu ').
    fn loi_ten_tab_excel(&self) -> Option<String> {
        if !self.excel_tao_moi {
            return None;
        }
        let t = self.excel_tab.trim();
        if t.chars().count() > 31 {
            return Some(format!("Tên tab Excel dài {} ký tự — Excel chỉ nhận tối đa 31", t.chars().count()));
        }
        if let Some(c) = t.chars().find(|c| "[]:*?/\\".contains(*c)) {
            return Some(format!("Tên tab Excel không được có ký tự “{c}” (cấm [ ] : * ? / \\)"));
        }
        if t.starts_with('\'') || t.ends_with('\'') {
            return Some("Tên tab Excel không được bắt đầu hay kết thúc bằng dấu '".into());
        }
        None
    }

    /// Chữ ở chân hộp khi không ghi Sheet: lỗi đọc file Excel hoặc nơi ghi.
    fn chan_excel(&self) -> (String, bool, String) {
        match &self.excel_tabs {
            Err(e) => (e.clone(), true, e.clone()),
            Ok(_) => ("Ghi vào Excel; Google Sheet không bật".into(), false, "Tab có sẵn: dòng cùng file được thay, dòng khác giữ nguyên, file mới thêm cuối. Tab mới: app tạo khi chạy.".into()),
        }
    }

    /// Phần Google Sheet: link + Cập nhật, tab, xem trước.
    #[allow(clippy::too_many_arguments)]
    fn ve_sheet(&mut self, ui: &mut egui::Ui, la_rh: bool, cfg: &CauHinhBocTach, tabs: &[String], link_dung: bool, doc_lai: &mut bool, cao_o: f32, font: &egui::FontId, nhan: &dyn Fn(&mut egui::Ui, &str), _mau_phu: Color32, cao_xem: f32) {
        // Hàng 1: link Google Sheet + Cập nhật (đọc lại danh sách tab và dữ liệu, khi vừa thêm tab mới trên Sheet)
        ui.horizontal(|ui| {
            nhan(ui, "Link Sheet");
            let rong_nut = if la_rh { rh::rong_nut(ui.painter(), "Cập nhật", &rh::chu(13.0), None, 14.0) + rh::rong_nut(ui.painter(), "Chọn", &rh::chu(13.0), None, 14.0) + ui.spacing().item_spacing.x } else { chu_de::khung(72.0) * 2.0 + ui.spacing().item_spacing.x };
            let o = ui.add(o_nhap(la_rh, cao_o, &mut self.link).desired_width((ui.available_width() - rong_nut - ui.spacing().item_spacing.x).max(60.0)).hint_text("Để trống: app tạo Google Sheet mới · hoặc dán https://docs.google.com/spreadsheets/d/…"));
            o.on_hover_text(ghi_chu_tai_khoan(cfg).0);
            let email = cfg.drive_sheet.email.trim().to_string();
            let da_dn = !email.is_empty() && crate::chung::google_oauth::phien_da_luu(&email).is_some();
            let goi_y = if da_dn { format!("Duyệt Google Drive của {email}, bắt đầu từ thư mục Drive mặc định trong Cấu hình") } else { "Cần đăng nhập Google ở Cấu hình › Kho đám mây › Tài khoản Google".to_string() };
            if nut_thuong(ui, "Chọn", false, da_dn).on_hover_text(goi_y).on_disabled_hover_text("Cần đăng nhập Google ở Cấu hình › Kho đám mây › Tài khoản Google").clicked() {
                let goc = sheet::id_thu_muc(&cfg.drive_sheet.link).map(|id| gd::MucDrive { id, ten: if cfg.drive_sheet.ten.trim().is_empty() { "Thư mục mặc định".into() } else { cfg.drive_sheet.ten.trim().to_string() } });
                self.duyet = Some(DuyetSheet::moi(ui.ctx(), email, goc));
            }
            let bat = link_dung && self.nhan_doc.is_none();
            if nut_thuong(ui, "Cập nhật", false, bat).on_hover_text("Đọc lại danh sách tab và dữ liệu của Sheet (khi vừa thêm tab mới)").clicked() {
                *doc_lai = true;
            }
        });
        // Hàng 2: tab sẽ ghi
        let tab_ghi = self.tab_ghi();
        ui.horizontal(|ui| {
            nhan(ui, "Tab sẽ ghi");
            let ten_chon = if self.tao_moi {
                "＋ Tạo tab mới".to_string()
            } else if tabs.is_empty() {
                format!("Tab mới: {tab_ghi}")
            } else {
                tab_ghi.clone()
            };
            let mut chon: Option<Option<String>> = None;
            ui.add_enabled_ui(!tabs.is_empty(), |ui| {
                if la_rh {
                    super::kieu_red_hat::kieu_o(ui, cao_o);
                }
                egui::ComboBox::from_id_salt("bt_hop_chon_tab").icon(crate::giao_dien::widget::mui_ten_chon).truncate().width(chu_de::khung(300.0)).selected_text(ten_chon).show_ui(ui, |ui| {
                    // Đúng thứ tự các tab trong Sheet
                    for t in tabs {
                        if ui.add(egui::Button::selectable(!self.tao_moi && *t == tab_ghi, t)).clicked() {
                            chon = Some(Some(t.clone()));
                        }
                    }
                    ui.separator();
                    if ui.add(egui::Button::selectable(self.tao_moi, "＋ Tạo tab mới…")).clicked() {
                        chon = Some(None);
                    }
                });
            });
            match chon {
                Some(Some(t)) => {
                    self.tao_moi = false;
                    self.tab = t;
                }
                // Tạo tab mới: điền sẵn tên mặc định, sửa được
                Some(None) => {
                    self.tao_moi = true;
                    self.tab = self.tab_mac_dinh.clone();
                }
                None => {}
            }
            if self.tao_moi {
                ui.label(RichText::new("Tên tab mới").font(font.clone()).color(if la_rh { rh::XANH } else { chu_chinh_co_dien() }));
                // Ô tên giãn tới mép phải, thẳng với nút Cập nhật ở hàng trên
                ui.add(o_nhap(la_rh, cao_o, &mut self.tab).desired_width(ui.available_width()).hint_text(self.tab_mac_dinh.clone()));
            } else if let Some(x) = self.xem.as_ref().filter(|x| x.tab == tab_ghi) {
                if let Ok(b) = &x.kq {
                    ve_so_dong(ui, b, la_rh);
                }
            }
        });
        let tab_ghi = self.tab_ghi();
        let co_tab = tabs.iter().any(|t| *t == tab_ghi);
        let co_drive = !cfg.drive_sheet.link.trim().is_empty();
        let trong = if self.link.trim().is_empty() {
            if co_drive {
                let drive = if cfg.drive_sheet.ten.trim().is_empty() { "thư mục Drive mặc định".to_string() } else { crate::giao_dien::kho_dam_may::sheet::duong_drive_tu_ten(&cfg.drive_sheet.ten) };
                format!("Sẽ tạo Google Sheet mới trong {drive}\nLần chạy đầu sẽ tạo mới, tab «{tab_ghi}»")
            } else {
                "Chưa chọn thư mục Drive mặc định (Cấu hình › Kho đám mây › Tài khoản Google)\nDán link Google Sheet có sẵn, hoặc chọn thư mục Drive để app tạo Sheet mới".to_string()
            }
        } else if !link_dung {
            "Link chưa đúng dạng https://docs.google.com/spreadsheets/d/…".to_string()
        } else if co_tab {
            format!("Tab «{tab_ghi}» chưa có dữ liệu")
        } else if tabs.is_empty() {
            "Đang đọc Sheet…".to_string()
        } else {
            format!("Tab «{tab_ghi}» chưa có — lần chạy đầu sẽ tạo mới trong Sheet này")
        };
        ve_xem(ui, "bt_xem_sheet", self.xem.as_ref().filter(|x| co_tab && x.tab == tab_ghi), self.nhan_xem.is_some(), la_rh, cao_xem, &trong);
    }

    /// Chữ ở chân hộp: (nội dung, có phải lỗi, gợi ý khi rê chuột). Lỗi và mô tả dồn xuống đây thay vì xen giữa hộp.
    fn thong_tin_chan(&self, cfg: &CauHinhBocTach, link_dung: bool, co_tab: bool) -> (String, bool, String) {
        let (tai_khoan, tai_khoan_loi) = ghi_chu_tai_khoan(cfg);
        let tab_goi_y = if co_tab { "Tab có sẵn: dòng cùng file được thay, dòng khác giữ nguyên, file mới thêm cuối" } else { "Tab mới: app tạo khi chạy" };
        let goi_y = format!("{tai_khoan}\n{tab_goi_y}");
        let link = self.link.trim();
        if self.nhan_doc.is_some() {
            return ("Đang đọc Sheet…".into(), false, goi_y);
        }
        if !link.is_empty() && !link_dung {
            return ("Link chưa đúng dạng https://docs.google.com/spreadsheets/d/…".into(), true, goi_y);
        }
        if let Some((l, Err(e))) = &self.doc {
            if l == link {
                return (e.clone(), true, e.clone());
            }
        }
        let tab_ghi = self.tab_ghi();
        if let Some(Err(e)) = self.xem.as_ref().filter(|x| x.tab == tab_ghi).map(|x| &x.kq) {
            return (e.clone(), true, e.clone());
        }
        if self.nhan_xem.is_some() {
            return ("Đang đọc dữ liệu tab…".into(), false, goi_y);
        }
        if link.is_empty() && !cfg.drive_sheet.link.trim().is_empty() {
            return ("Chưa chọn Sheet: lần chạy đầu sẽ tạo Google Sheet mới trong thư mục Drive mặc định".into(), false, goi_y);
        }
        if link.is_empty() {
            return if tai_khoan_loi { (tai_khoan.clone(), true, tai_khoan) } else { ("Dán link Google Sheet đã chia sẻ quyền Biên tập cho tài khoản ghi".into(), false, goi_y) };
        }
        match &self.doc {
            Some((l, Ok((ten, _)))) if l == link => (format!("Sheet: {ten}"), false, goi_y),
            _ => (String::new(), false, goi_y),
        }
    }
}

/// Ô nhập một dòng theo mẫu giao diện.
fn o_nhap(la_rh: bool, cao: f32, s: &mut String) -> egui::TextEdit<'_> {
    if la_rh {
        egui::TextEdit::singleline(s).font(rh::chu(13.5)).margin(egui::Margin::symmetric(10, 6)).min_size(egui::vec2(0.0, cao)).align(egui::Align2::LEFT_CENTER)
    } else {
        kh::o_nhap(s)
    }
}

/// Công tắc gạt "Sử dụng": nhãn bên trái, track 36×20 bo tròn (bật xanh #0066cc, tắt xám) có núm trượt mượt. Bấm nhãn hay track
/// đều đổi; `khoa` = luôn bật, mờ, không đổi được.
fn cong_tac(ui: &mut egui::Ui, nhan_acc: &str, bat: &mut bool, khoa: bool, font: &egui::FontId) {
    let g = ui.painter().layout_no_wrap("Sử dụng".into(), font.clone(), rh::CHU);
    let (rong_track, cao_track) = (36.0, 20.0);
    let rong = g.size().x + 10.0 + rong_track;
    let (r, ph) = ui.allocate_exact_size(egui::vec2(rong, 24.0), if khoa { egui::Sense::hover() } else { egui::Sense::click() });
    let ph = if khoa { ph.on_hover_text("Excel luôn được dùng, không tắt được") } else { ph.on_hover_cursor(egui::CursorIcon::PointingHand) };
    if ph.clicked() {
        *bat = !*bat;
    }
    let t = ui.ctx().animate_bool_with_time(ph.id, *bat, 0.15);
    let mo = if khoa { 0.5 } else { 1.0 };
    let o = egui::Rect::from_min_size(egui::pos2(r.right() - rong_track, r.center().y - cao_track / 2.0), egui::vec2(rong_track, cao_track));
    let nen = rh::tron(Color32::from_rgb(0x00, 0x66, 0xcc), Color32::from_rgb(0xb8, 0xbe, 0xc4), t);
    ui.painter().rect_filled(o, cao_track / 2.0, nen.gamma_multiply(mo));
    let x_nut = o.left() + 10.0 + 16.0 * t;
    ui.painter().circle_filled(egui::pos2(x_nut, o.center().y), 8.0, Color32::WHITE.gamma_multiply(mo));
    ui.painter().galley(egui::pos2(r.left(), r.center().y - g.size().y / 2.0), g, rh::CHU.gamma_multiply(mo));
    let (bat_nay, tieu) = (*bat, nhan_acc.to_string());
    ph.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::CheckBox, !khoa, bat_nay, tieu.clone()));
}

fn chu_chinh_co_dien() -> Color32 {
    chu_de::XANH_COBALT
}

/// Nút chữ thường (không đậm): `chinh` = nền xanh, ngược lại viền xám.
fn nut_thuong(ui: &mut egui::Ui, nhan: &str, chinh: bool, bat: bool) -> egui::Response {
    if chu_de::la_co_dien(ui.ctx()) {
        let b = if chinh { kh::nut_chan_mau(nhan, chu_de::XANH_COBALT) } else { kh::nut_chan(nhan) };
        return ui.add_enabled(bat, b);
    }
    let f = rh::chu(13.0);
    let rong = rh::rong_nut(ui.painter(), nhan, &f, None, 14.0);
    let (r, _) = ui.allocate_exact_size(egui::vec2(rong, rh::cao(ui.ctx(), 32.0)), egui::Sense::hover());
    rh::nut(ui, r, ui.next_auto_id().with(("bt_nut_hop_sheet", nhan)), nhan, None, f, if chinh { rh::KieuNut::Chinh } else { rh::KieuNut::Vien }, bat)
}

/// Tổng số dòng, số dòng OK và chưa OK của tab đang chọn, ngay bên phải ô chọn tab.
fn ve_so_dong(ui: &mut egui::Ui, b: &BangXem, la_rh: bool) {
    let font = if la_rh { rh::chu(13.0) } else { egui::FontId::proportional(chu_de::co(12.0)) };
    let xam = if la_rh { rh::CHU_PHU } else { chu_de::CHU_PHU };
    ui.spacing_mut().item_spacing.x = 14.0;
    ui.label(RichText::new(format!("{} dòng", so_nguyen(b.tong))).font(font.clone()).color(xam));
    if let Some((ok, chua)) = b.trang_thai {
        ui.label(RichText::new(format!("{} dòng OK", so_nguyen(ok))).font(font.clone()).color(rh::XANH_LA));
        ui.label(RichText::new(format!("{} chưa OK", so_nguyen(chua))).font(font).color(if chua > 0 { rh::DO } else { rh::CHU_MO }));
    }
}

/// Ghi bằng tài khoản nào / chia sẻ Sheet cho email nào: (chữ, `true` nếu là cảnh báo chưa đăng nhập).
fn ghi_chu_tai_khoan(cfg: &CauHinhBocTach) -> (String, bool) {
    let gg = cfg.drive_sheet.email.trim();
    if !gg.is_empty() {
        return (format!("Ghi bằng tài khoản Google {gg}: Sheet phải mở được bằng tài khoản này với quyền Biên tập."), false);
    }
    let file = Some(cfg.drive_sheet.file_khoa.trim().to_string()).filter(|f| !f.is_empty()).or_else(|| cfg.khoa_sa_co_san()).unwrap_or_default();
    match crate::chuc_nang::boc_tach::gui::cau_hinh::email_service_account(&file) {
        Some(e) => (format!("Chia sẻ Sheet quyền Biên tập cho {e}"), false),
        None => ("Chưa đăng nhập Google: Cấu hình › Kho đám mây › Tài khoản Google › Đăng nhập.".into(), true),
    }
}

/// Bảng xem trước tab: vài dòng đầu (cuộn ngang / dọc trong phần còn lại của hộp, ô dài rút gọn).
fn ve_xem(ui: &mut egui::Ui, id: &str, xem: Option<&XemTab>, dang: bool, la_rh: bool, cao: f32, trong: &str) {
    let co = if la_rh { 12.5 } else { 12.0 };
    let cao_trong = (cao - 14.0).max(40.0);
    egui::Frame::new().stroke(egui::Stroke::new(1.0, rh::VIEN)).fill(Color32::WHITE).corner_radius(6).inner_margin(egui::Margin::same(6)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        let du_lieu = xem.and_then(|x| x.kq.as_ref().ok()).filter(|b| !b.dau.is_empty());
        let Some(b) = du_lieu else {
            // Chưa có dữ liệu để xem: vẫn giữ nguyên chiều cao, nói rõ điều gì sẽ xảy ra
            ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), cao_trong), egui::Layout::centered_and_justified(egui::Direction::TopDown), |ui| {
                let (chu, mau) = match xem.map(|x| &x.kq) {
                    Some(Err(e)) => (e.as_str(), rh::DO),
                    _ if dang => ("Đang đọc…", rh::CHU_PHU),
                    _ => (trong, rh::CHU_PHU),
                };
                ui.label(RichText::new(chu).size(co + 0.5).color(mau));
            });
            return;
        };
        egui::ScrollArea::both().id_salt(id).min_scrolled_height(cao_trong).max_height(cao_trong).auto_shrink([false, false]).show(ui, |ui| {
            egui::Grid::new(id).striped(true).spacing(egui::vec2(14.0, 4.0)).show(ui, |ui| {
                for (i, dong) in b.dau.iter().enumerate() {
                    for o in dong {
                        let chu: String = if o.chars().count() > 40 { format!("{}…", o.chars().take(40).collect::<String>()) } else { o.clone() };
                        let r = if i == 0 { RichText::new(chu).strong() } else { RichText::new(chu) };
                        ui.label(r.size(co)).on_hover_text(o);
                    }
                    ui.end_row();
                }
            });
        });
    });
}

impl super::ManBocTach {
    /// Mở hộp chọn Sheet với Sheet / tab sẽ ghi hiện tại (tab trùng tab mặc định thì để trống).
    pub(crate) fn mo_hop_chon_sheet(&mut self, cfg: &CauHinhBocTach) {
        let (link, tab) = self.sheet_co_san(cfg).unwrap_or_default();
        let mac_dinh = self.tab_mac_dinh(cfg);
        let tab = if tab == mac_dinh { String::new() } else { tab };
        let dung_sheet = self.sheet_co_san(cfg).is_some();
        self.hop_chon_sheet = Some(HopChonSheet::moi(&link, &tab, &mac_dinh).voi_excel(self.duong_dan_excel_hien(cfg), &self.tab_excel_ghi(), dung_sheet));
    }

    /// Vẽ hộp chọn Sheet (nếu đang mở) và áp lựa chọn: Sheet + tab thành nơi ghi của lần chạy; chế độ Mặc định còn lưu vào
    /// Cấu hình (lần mở app sau vẫn ghi vào đó). Trả `true` khi Cấu hình đổi.
    pub(crate) fn ve_hop_chon_sheet(&mut self, ctx: &egui::Context, cfg: &mut CauHinhBocTach) -> bool {
        let Some(mut h) = self.hop_chon_sheet.take() else { return false };
        let Some(kq) = h.ve(ctx, cfg) else {
            self.hop_chon_sheet = Some(h);
            return false;
        };
        let Some(c) = kq else { return false };
        let mut doi = false;
        self.tab_excel = Some(c.tab_excel.clone());
        if c.file_excel.is_some() {
            self.excel_chon = c.file_excel.clone();
        }
        self.chot_sheet(None);
        self.sheet.clear();
        if !c.dung_sheet {
            // Bỏ tick Google Sheet: lần chạy này chỉ ghi Excel
            self.khong_sheet = true;
            self.sheet_dich = None;
            if self.che_do_nhanh() {
                cfg.profile_nhanh.sheet.clear();
                cfg.profile_nhanh.excel = true;
                doi = true;
            }
            return doi;
        }
        self.khong_sheet = false;
        if c.link.trim().is_empty() {
            // Chưa chọn Sheet: mỗi lần chạy tạo Sheet mới trong thư mục Drive mặc định (như profile)
            self.sheet_dich = None;
            if self.che_do_nhanh() {
                let p = &mut cfg.profile_nhanh;
                p.sheet = vec![crate::chuc_nang::boc_tach::core::profile::SheetProfile::moi()];
                p.excel = false;
                p.thu_muc_excel.clear();
                doi = true;
            }
            return doi;
        }
        if self.che_do_nhanh() {
            let p = &mut cfg.profile_nhanh;
            p.sheet = vec![crate::chuc_nang::boc_tach::core::profile::SheetProfile { tab: c.tab.clone(), link: c.link.clone(), ..crate::chuc_nang::boc_tach::core::profile::SheetProfile::co_san(String::new()) }];
            p.excel = false;
            p.thu_muc_excel.clear();
            doi = true;
        }
        let ten = if c.ten.trim().is_empty() { "Sheet đã chọn".to_string() } else { c.ten };
        self.sheet_dich = Some(super::ket_qua::SheetChon { ten, link: c.link, tab: c.tab });
        doi
    }

    /// Nút ▦ ở cuối ô Kết quả (trước mũi tên): mở hộp chọn Sheet + tab, xem trước dữ liệu.
    pub(crate) fn nut_chon_sheet(&mut self, ui: &mut egui::Ui, o: egui::Rect, cfg: &CauHinhBocTach) {
        if self.dang_chay() {
            return;
        }
        let r = egui::Rect::from_center_size(o.right_center() - egui::vec2(38.0, 0.0), egui::vec2(22.0, 22.0));
        let ph = ui.interact(r, ui.scope_id().with("bt_nut_chon_sheet"), egui::Sense::click());
        ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Chọn Google Sheet và tab"));
        if ph.hovered() {
            ui.painter().rect_filled(r, 4.0, rh::XAM);
        }
        crate::giao_dien::icon_svg::ve_net(ui, r.shrink(3.0), "bang_tinh", Some(if ph.hovered() { rh::CHU } else { rh::CHU_PHU }), 1.6);
        if ph.on_hover_text("Chọn Google Sheet và tab sẽ ghi, xem trước 10 dòng đầu").on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            self.mo_hop_chon_sheet(cfg);
            if let Some(h) = &mut self.hop_chon_sheet {
                h.bat_sheet();
            }
        }
    }
}

#[cfg(test)]
mod tests_ten_tab {
    use super::HopChonSheet;

    /// Tên tab Excel mới sai quy tắc Excel → báo lỗi (khoá Áp dụng); tab có sẵn không kiểm.
    #[test]
    fn ten_tab_excel_moi_kiem_quy_tac() {
        let mut h = HopChonSheet::moi("", "", "");
        h.excel_tao_moi = true;
        for (ten, loi) in [("Kết quả", false), ("a".repeat(31).as_str(), false), ("a".repeat(32).as_str(), true), ("Q1/2026", true), ("[x]", true), ("a:b", true), ("a*b", true), ("a?b", true), ("a\\b", true), ("'ab", true), ("ab'", true), ("a'b", false)] {
            h.excel_tab = ten.to_string();
            assert_eq!(h.loi_ten_tab_excel().is_some(), loi, "tên «{ten}»");
        }
        h.excel_tao_moi = false;
        h.excel_tab = "a/b".into();
        assert!(h.loi_ten_tab_excel().is_none(), "tab có sẵn: không kiểm");
    }
}
