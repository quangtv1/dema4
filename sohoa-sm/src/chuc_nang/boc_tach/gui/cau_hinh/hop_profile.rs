//! Popup "Profile bóc tách" (1000 × 660): đầu hộp có tên profile + ★ Mặc định; thân nền xám gồm 3 thẻ chọn bước
//! (1. Đầu vào → 2. Mô hình đọc → 3. Đầu ra, mỗi thẻ tóm tắt bước) và tấm của bước đang mở (bảng theo cột + nút
//! "Thêm … ▾" mở menu chọn từ Kho / tạo mới); chân hộp: ghi chú, Huỷ, Lưu profile.
//! Mục tạo mới ở từng bước (kho, mô hình, Sheet) được ghi luôn vào Kho đám mây của bản nháp Cấu hình — Huỷ popup chỉ bỏ
//! thay đổi của profile.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, RichText, Sense};

use crate::chuc_nang::boc_tach::core::profile::{self as pf, GioiHan, LoaiMoHinh, MoHinhProfile, NguonProfile, ProfileBocTach, SheetProfile, ViTriNguon};
use crate::chung::cau_hinh::{CauHinhBocTach, CANH_KHOANG, CHO_KHOANG, DPI_KHOANG, JPEG_KHOANG, SONG_SONG_KHOANG, TOKEN_KHOANG, YEU_CAU_PHUT_KHOANG};
use crate::chung::luu_tru_s3::bi_mat::KhoBiMat;
use crate::giao_dien::hang_ds::{self as hd, cot, cot_gian, Cot, KieuPill};
use crate::giao_dien::kho_dam_may::dang_nhap::{HopDangNhap, KetQuaDangNhap};
use crate::giao_dien::kho_dam_may::{self as kdm, duyet::{HopDuyet, KetQuaDuyet}, mo_hinh as kmh, sheet as ksh};
use crate::giao_dien::rh;

pub enum KetQua {
    Mo,
    /// Đã lưu profile vào cấu hình (bản nháp của trang Cấu hình).
    Luu,
    Huy,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Buoc {
    DauVao,
    MoHinh,
    DauRa,
}

pub struct HopProfile {
    /// Mã profile đang sửa; `None` = thêm mới.
    sua: Option<String>,
    p: ProfileBocTach,
    buoc: Buoc,
    hop_mh: Option<kmh::HopMoHinh>,
    chon_loai: bool,
    hop_sheet: Option<ksh::HopSheet>,
    dang_nhap: Option<HopDangNhap>,
    /// Hộp chọn thư mục trên kho: (nguồn đang sửa — `None` = thêm mới, hộp).
    duyet: Option<(Option<usize>, HopDuyet)>,
    bm: Option<Arc<dyn KhoBiMat>>,
    /// Dòng mô hình đang mở phần Giới hạn.
    gioi_han_mo: Option<usize>,
    /// Dòng Sheet đang sửa tab.
    sua_tab: Option<usize>,
    thu: kmh::KiemTraMoHinh,
    loi: Option<String>,
    mo_luc: Instant,
}

/// Tên + dòng phụ của 1 nguồn trong bảng bước 1; `false` = nguồn chưa dùng được (chữ đỏ).
pub fn mo_ta_nguon(ch: &CauHinhBocTach, n: &NguonProfile) -> (String, String, bool) {
    match &n.vi_tri {
        ViTriNguon::May { thu_muc } if thu_muc.trim().is_empty() => ("Ổ cứng máy này".into(), "Chưa chọn thư mục".into(), false),
        ViTriNguon::May { thu_muc } => ("Ổ cứng máy này".into(), format!("Thư mục: {}", thu_muc.trim()), true),
        ViTriNguon::Kho(nk) => match ch.kho.iter().find(|k| k.ma == nk.ma_kho) {
            Some(k) => (k.ten.clone(), format!("Thư mục gốc: {}", k.duong_dan(&nk.vi_tri())), true),
            None => ("Kho đã xoá".into(), format!("{}/{}", nk.bucket, nk.tien_to), false),
        },
    }
}

/// Tên ngắn 1 nguồn cho tóm tắt: tên thư mục (ổ cứng) hoặc tên kho.
pub fn ten_ngan_nguon(ch: &CauHinhBocTach, n: &NguonProfile) -> String {
    match &n.vi_tri {
        ViTriNguon::May { thu_muc } if thu_muc.trim().is_empty() => "Ổ cứng (chưa chọn)".into(),
        ViTriNguon::May { thu_muc } => std::path::Path::new(thu_muc.trim()).file_name().map_or_else(|| thu_muc.clone(), |s| s.to_string_lossy().into_owned()),
        ViTriNguon::Kho(nk) => ch.kho.iter().find(|k| k.ma == nk.ma_kho).map_or_else(|| "Kho đã xoá".into(), |k| k.ten.clone()),
    }
}

const COT_MH: [Cot; 9] = [
    cot(32.0, true, ""),
    cot(290.0, false, "Mô hình"),
    cot(40.0, true, "Dùng"),
    cot(120.0, false, "Trạng thái"),
    cot_gian(""),
    cot(70.0, true, "Trọng số"),
    cot(130.0, false, "Tỉ lệ"),
    cot(32.0, true, "Sửa"),
    cot(32.0, true, "Bỏ"),
];

fn cot_3(ten: &'static str, o: &'static str) -> [Cot; 6] {
    [cot(32.0, true, ""), cot(340.0, false, ten), cot(40.0, true, "Dùng"), cot_gian(o), cot(32.0, true, "Sửa"), cot(32.0, true, "Bỏ")]
}

impl HopProfile {
    pub fn them() -> Self {
        let p = ProfileBocTach { ma: String::new(), ten: "Profile mới".into(), dung: true, nguon: Vec::new(), mo_hinh: Vec::new(), sheet: Vec::new(), thu_muc_excel: String::new(), noi_ket_qua: None, excel: true, lo: false };
        Self::moi(None, p)
    }

    pub fn sua(p: &ProfileBocTach) -> Self {
        Self::moi(Some(p.ma.clone()), p.clone())
    }

    fn moi(sua: Option<String>, p: ProfileBocTach) -> Self {
        Self {
            sua,
            p,
            buoc: Buoc::DauVao,
            hop_mh: None,
            chon_loai: false,
            hop_sheet: None,
            dang_nhap: None,
            duyet: None,
            bm: None,
            gioi_han_mo: None,
            sua_tab: None,
            thu: Default::default(),
            loi: None,
            mo_luc: Instant::now(),
        }
    }

    #[cfg(test)]
    pub fn dat_buoc(&mut self, b: u8) {
        self.buoc = match b {
            1 => Buoc::DauVao,
            2 => Buoc::MoHinh,
            _ => Buoc::DauRa,
        };
    }

    fn bm(&mut self) -> Arc<dyn KhoBiMat> {
        Arc::clone(self.bm.get_or_insert_with(crate::chung::luu_tru_s3::bi_mat::kho_he_thong))
    }

    fn co_hop_con(&self) -> bool {
        self.hop_mh.is_some() || self.chon_loai || self.hop_sheet.is_some() || self.duyet.is_some() || self.dang_nhap.is_some()
    }

    /// Lỗi chặn Lưu profile (kèm bước cần sửa).
    fn kiem(&self, ch: &CauHinhBocTach) -> Option<(Buoc, String)> {
        let p = &self.p;
        if p.ten.trim().is_empty() {
            return Some((self.buoc, "Nhập tên profile".into()));
        }
        if p.so_nguon_bat() == 0 {
            return Some((Buoc::DauVao, "Thêm ít nhất 1 nguồn văn bản".into()));
        }
        if p.nguon.iter().any(|n| n.bat && matches!(&n.vi_tri, ViTriNguon::May { thu_muc } if thu_muc.trim().is_empty())) {
            return Some((Buoc::DauVao, "Nguồn ổ cứng chưa chọn thư mục".into()));
        }
        let bat: Vec<_> = p.mo_hinh.iter().filter(|m| m.bat).collect();
        if bat.is_empty() {
            return Some((Buoc::MoHinh, "Bật ít nhất 1 mô hình đọc".into()));
        }
        if p.la_lo(&ch.ds_mo_hinh) && bat.len() > 1 {
            return Some((Buoc::MoHinh, "Gửi theo lô chạy riêng 1 mô hình Gemini: tắt các mô hình khác hoặc bỏ gửi theo lô".into()));
        }
        if p.so_nguon_bat() >= 2 && p.thu_muc_excel.trim().is_empty() {
            return Some((Buoc::DauRa, "Profile nhiều nguồn: chọn thư mục ghi file Excel gộp".into()));
        }
        None
    }

    /// Nhiều nguồn mà chưa có thư mục Excel → điền sẵn Desktop.
    fn dien_excel(&mut self) {
        if self.p.so_nguon_bat() >= 2 && self.p.thu_muc_excel.trim().is_empty() {
            self.p.thu_muc_excel = crate::chuc_nang::scan_canon::core::ho_so::thu_muc_desktop();
        }
    }

    fn them_mo_hinh(&mut self, ch: &CauHinhBocTach, ma: &str) {
        if self.p.mo_hinh.iter().any(|m| m.ma == ma) {
            return;
        }
        let Some(k) = pf::tim(&ch.ds_mo_hinh, ma) else { return };
        self.p.mo_hinh.push(MoHinhProfile { ma: ma.into(), trong_so: 1, bat: true, gioi_han: GioiHan::tu_mau(&ch.nang_cao, k.loai) });
    }

    fn them_sheet(&mut self, ma: String) {
        if !self.p.sheet.iter().any(|s| s.ma == ma) {
            self.p.sheet.push(SheetProfile { ma, tab: String::new(), bat: true });
        }
    }

    fn luu(&mut self, ch: &mut CauHinhBocTach) {
        let mut p = self.p.clone();
        p.ten = p.ten.trim().into();
        p.ma = match &self.sua {
            Some(ma) => ma.clone(),
            None => pf::ma_moi("p", &mut ch.ma_tiep),
        };
        match ch.ds_profile.iter_mut().find(|x| x.ma == p.ma) {
            Some(x) => *x = p.clone(),
            None => ch.ds_profile.push(p.clone()),
        }
        if ch.profile_mac_dinh.is_empty() || !ch.ds_profile.iter().any(|x| x.ma == ch.profile_mac_dinh) {
            ch.profile_mac_dinh = p.ma;
        }
    }

    pub fn ve(&mut self, ctx: &egui::Context, ch: &mut CauHinhBocTach, khoa: &mut BTreeMap<String, String>) -> KetQua {
        self.thu.nhan(ctx);
        self.ve_hop_con(ctx, ch, khoa);
        let mut kq = KetQua::Mo;
        let mac_dinh = self.sua.as_deref().is_some_and(|m| m == ch.profile_mac_dinh) || (self.sua.is_none() && ch.ds_profile.is_empty());
        let khung = egui::Frame::new().fill(Color32::WHITE).corner_radius(20).shadow(egui::Shadow { offset: [0, 24], blur: 70, spread: 0, color: Color32::from_black_alpha(102) });
        let mut dong = false;
        let ph = egui::Modal::new(egui::Id::unique("bt_hop_profile")).frame(khung).backdrop_color(Color32::from_rgba_unmultiplied(21, 21, 21, 128)).show(ctx, |ui| {
            let man = ui.ctx().content_rect();
            let (rong, cao) = (1000.0_f32.min(man.width() - 40.0), 660.0_f32.min(man.height() - 40.0));
            ui.set_width(rong);
            ui.set_min_height(cao);
            ui.set_max_height(cao);
            ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
            for kieu in [egui::TextStyle::Body, egui::TextStyle::Button] {
                ui.style_mut().text_styles.insert(kieu, rh::chu(13.5));
            }
            ui.visuals_mut().override_text_color = Some(rh::CHU);
            hd::kieu_o(ui);
            // Đầu hộp: tiêu đề · ô tên · ★ Mặc định · ✕
            egui::Frame::new().inner_margin(egui::Margin { left: 24, right: 16, top: 18, bottom: 14 }).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    ui.label(RichText::new("Profile bóc tách").font(rh::dam(20.0)).color(rh::CHU));
                    ui.add_sized(egui::vec2(280.0, 32.0), hd::o_nhap(&mut self.p.ten).hint_text("Tên profile"));
                    if mac_dinh {
                        ui.label(RichText::new("★ Mặc định").font(rh::chu(13.0)).color(hd::MAU_SAO));
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if hd::nut_ic(ui, "rh_x", "Đóng (Esc)", true).clicked() {
                            dong = true;
                        }
                    });
                });
            });
            let cao_than = (ui.available_height() - 61.0).max(200.0);
            egui::Frame::new().fill(rh::NEN).inner_margin(egui::Margin { left: 24, right: 24, top: 16, bottom: 8 }).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.set_height(cao_than - 24.0);
                self.ve_buoc_chon(ui, ch);
                ui.add_space(8.0);
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    match self.buoc {
                        Buoc::DauVao => self.buoc_dau_vao(ui, ch),
                        Buoc::MoHinh => self.buoc_mo_hinh(ui, ch, khoa),
                        Buoc::DauRa => self.buoc_dau_ra(ui, ch, khoa),
                    }
                    ui.add_space(8.0);
                });
            });
            let loi = self.loi.clone();
            rh::chan_hop(
                ui,
                |ui| match &loi {
                    Some(l) => {
                        ui.label(RichText::new(l).font(rh::chu(12.5)).color(rh::DO));
                    }
                    None => {
                        ui.label(RichText::new("Mục tạo mới ở từng bước được lưu luôn vào Cấu hình › Kho đám mây").font(rh::chu(12.5)).color(rh::CHU_PHU));
                    }
                },
                |ui| {
                    if hd::pill(ui, "Lưu profile", None, false, KieuPill::Xanh, false, true).clicked() {
                        match self.kiem(ch) {
                            Some((b, l)) => {
                                self.buoc = b;
                                self.loi = Some(l);
                            }
                            None => {
                                self.luu(ch);
                                kq = KetQua::Luu;
                            }
                        }
                    }
                    if hd::pill(ui, "Huỷ", None, false, KieuPill::Vien, false, true).clicked() {
                        kq = KetQua::Huy;
                    }
                },
            );
        });
        // ✕ / Esc (bỏ qua cú bấm vừa mở hộp, và khi đang mở hộp con)
        let esc = ph.should_close() && self.mo_luc.elapsed() > Duration::from_millis(150) && !self.co_hop_con();
        if matches!(kq, KetQua::Mo) && (dong || esc) {
            kq = KetQua::Huy;
        }
        kq
    }

    /// 3 thẻ chọn bước, nối bằng "→".
    fn ve_buoc_chon(&mut self, ui: &mut egui::Ui, ch: &CauHinhBocTach) {
        let p = &self.p;
        let dv: Vec<String> = p.nguon.iter().filter(|n| n.bat).map(|n| ten_ngan_nguon(ch, n)).collect();
        let mh: Vec<String> = p.mo_hinh.iter().filter(|m| m.bat).map(|m| m.trong_so.max(1).to_string()).collect();
        let so_sheet = p.sheet.iter().filter(|s| s.bat).count();
        let b = [
            (Buoc::DauVao, "pf_folder", "1. Đầu vào", if dv.is_empty() { "chưa chọn".to_string() } else { format!("{} nguồn · {}", p.nguon.len(), dv.join(", ")) }),
            (Buoc::MoHinh, "pf_robot", "2. Mô hình đọc", if mh.is_empty() { "Chưa có mô hình".to_string() } else { format!("{} mô hình · {}", mh.len(), mh.join(" : ")) }),
            (Buoc::DauRa, "pf_bang", "3. Đầu ra", if so_sheet == 0 { "Excel".to_string() } else { format!("Excel + {so_sheet} Google Sheet") }),
        ];
        let rong = (ui.available_width() - 2.0 * 28.0) / 3.0;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            for (i, (bb, ic, ten, phu)) in b.iter().enumerate() {
                if i > 0 {
                    let (r, _) = ui.allocate_exact_size(egui::vec2(28.0, 66.0), Sense::hover());
                    ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, "→", rh::chu(14.0), rh::CHU_MO);
                }
                if hd::o_chon(ui, rong, self.buoc == *bb, ic, ten, phu).clicked() {
                    self.buoc = *bb;
                }
            }
        });
    }

    /// Hộp con: chọn loại / thêm / sửa mô hình, Sheet trong Kho; đăng nhập kho; chọn thư mục trên kho.
    fn ve_hop_con(&mut self, ctx: &egui::Context, ch: &mut CauHinhBocTach, khoa: &mut BTreeMap<String, String>) {
        if self.chon_loai {
            if let Some(kq) = kmh::ve_chon_loai(ctx) {
                self.chon_loai = false;
                if let Some(l) = kq {
                    self.hop_mh = Some(kmh::HopMoHinh::them(l));
                }
            }
        }
        if let Some(h) = &mut self.hop_mh {
            if let Some(kq) = kmh::ve_hop(ctx, h, ch, khoa) {
                self.hop_mh = None;
                if let Some(ma) = kq {
                    self.them_mo_hinh(ch, &ma);
                }
            }
        }
        if let Some(h) = &mut self.hop_sheet {
            if let Some(kq) = ksh::ve_hop(ctx, h, ch, khoa) {
                self.hop_sheet = None;
                if let Some(ma) = kq {
                    self.them_sheet(ma);
                }
            }
        }
        if let Some(mut h) = self.dang_nhap.take() {
            let bm = self.bm();
            match h.ve(ctx, &bm, &ch.kho) {
                KetQuaDangNhap::Mo => self.dang_nhap = Some(h),
                KetQuaDangNhap::Huy | KetQuaDangNhap::Xong => {}
                KetQuaDangNhap::DaLuu(k) => {
                    match ch.kho.iter_mut().find(|x| x.ma == k.ma) {
                        Some(x) => *x = k,
                        None => ch.kho.push(k),
                    }
                    self.dang_nhap = Some(h);
                }
                KetQuaDangNhap::Duyet(ma) => self.mo_duyet(ch, None, &ma, None),
            }
        }
        if let Some((i, mut h)) = self.duyet.take() {
            match h.ve(ctx) {
                KetQuaDuyet::NoiLuu(nk) => {
                    let vt = ViTriNguon::Kho(nk);
                    match i.and_then(|i| self.p.nguon.get_mut(i)) {
                        Some(x) => x.vi_tri = vt,
                        None => self.p.nguon.push(NguonProfile { vi_tri: vt, bat: true }),
                    }
                    self.dien_excel();
                }
                KetQuaDuyet::Mo => self.duyet = Some((i, h)),
                KetQuaDuyet::Huy | KetQuaDuyet::Chon(_) => {}
            }
        }
    }

    fn mo_duyet(&mut self, ch: &CauHinhBocTach, i: Option<usize>, ma_kho: &str, vi_tri: Option<crate::chung::luu_tru_s3::kho_dang_nhap::ViTriKho>) {
        let bm = self.bm();
        match kdm::mo_hop_cho_kho(&*bm, &ch.kho, ma_kho, vi_tri) {
            Some(kdm::HopChoKho::NoiLuu(h)) => self.duyet = Some((i, h)),
            Some(kdm::HopChoKho::KetNoi(h)) => self.dang_nhap = Some(h),
            None => self.loi = Some("Kho không còn trong danh sách".into()),
        }
    }

    fn chon_thu_muc_may(&mut self, i: Option<usize>) {
        if let Some(p) = rfd::FileDialog::new().pick_folder() {
            let vt = ViTriNguon::May { thu_muc: p.display().to_string() };
            match i.and_then(|i| self.p.nguon.get_mut(i)) {
                Some(x) => x.vi_tri = vt,
                None => self.p.nguon.push(NguonProfile { vi_tri: vt, bat: true }),
            }
            self.dien_excel();
        }
    }

    fn buoc_dau_vao(&mut self, ui: &mut egui::Ui, ch: &CauHinhBocTach) {
        enum Them {
            May,
            Kho(String),
            DangNhap,
        }
        let mut them = None;
        let (mut doi, mut bo) = (None, None);
        hd::tam(ui, |ui| {
            hd::tieu_de_the(ui, Some(1), "Nguồn văn bản", "chọn nhiều — kết quả gộp chung", |ui| {
                let nut = hd::pill(ui, "Thêm nguồn", Some("pf_cong"), true, KieuPill::VienXanh, true, true);
                hd::menu(&nut, 340.0).show(|ui| {
                    hd::menu_nhom(ui, "Trên máy này", rh::CHU_PHU);
                    if hd::menu_muc(ui, Some(("pf_folder", rh::CHU_VUA)), "Thư mục trên ổ cứng…", "", false, None) {
                        them = Some(Them::May);
                    }
                    hd::menu_nhom(ui, "Trong Kho đám mây", rh::CHU_PHU);
                    for k in &ch.kho {
                        if hd::menu_muc(ui, Some(("pf_kho", rh::CHU_VUA)), &k.ten, "chọn thư mục gốc", false, None) {
                            them = Some(Them::Kho(k.ma.clone()));
                        }
                    }
                    hd::menu_vach(ui);
                    if hd::menu_muc(ui, Some(("pf_cong", rh::XANH)), "Đăng nhập kho mới… (thêm vào Kho đám mây)", "", false, Some(rh::XANH)) {
                        them = Some(Them::DangNhap);
                    }
                });
            });
            let cot = cot_3("Nguồn", "Thư mục");
            if self.p.nguon.is_empty() {
                hd::trong(ui, "Chưa có nguồn nào — bấm Thêm nguồn để chọn thư mục trên máy hoặc trên kho.");
                return;
            }
            hd::dau_cot(ui, &cot);
            for (i, n) in self.p.nguon.iter_mut().enumerate() {
                let (ten, phu, ok) = mo_ta_nguon(ch, n);
                let tat = !n.bat;
                let la_kho = matches!(n.vi_tri, ViTriNguon::Kho(_));
                hd::dong(ui, &cot, i == 0, |c, ui| match c {
                    0 => hd::o_icon_xam(ui, if la_kho { "pf_kho" } else { "pf_folder" }),
                    1 => {
                        hd::ten2(ui, &ten, &phu, (!ok).then_some(rh::DO), tat);
                    }
                    2 => {
                        hd::o_tick(ui, &mut n.bat, false, "Dùng nguồn này");
                    }
                    3 => {
                        if hd::link(ui, "Đổi thư mục…").clicked() {
                            doi = Some(i);
                        }
                    }
                    4 => {
                        if la_kho && hd::nut_ic(ui, "pf_ten", "Chọn lại thư mục trên kho", true).clicked() {
                            doi = Some(i);
                        }
                    }
                    _ => {
                        if hd::nut_ic(ui, "pf_x", "Bỏ khỏi profile", true).clicked() {
                            bo = Some(i);
                        }
                    }
                });
            }
        });
        match them {
            Some(Them::May) => self.chon_thu_muc_may(None),
            Some(Them::Kho(ma)) => self.mo_duyet(ch, None, &ma, None),
            Some(Them::DangNhap) => self.dang_nhap = Some(HopDangNhap::moi()),
            None => {}
        }
        if let Some(i) = doi {
            match self.p.nguon[i].vi_tri.clone() {
                ViTriNguon::May { .. } => self.chon_thu_muc_may(Some(i)),
                ViTriNguon::Kho(nk) => self.mo_duyet(ch, Some(i), &nk.ma_kho.clone(), Some(nk.vi_tri())),
            }
        }
        if let Some(i) = bo {
            self.p.nguon.remove(i);
        }
    }

    fn buoc_mo_hinh(&mut self, ui: &mut egui::Ui, ch: &mut CauHinhBocTach, khoa: &mut BTreeMap<String, String>) {
        let mut them = None::<String>;
        let mut them_moi = false;
        let mut thu = false;
        let (mut sua, mut bo, mut mo_gh) = (None, None, None);
        let tong: u32 = self.p.mo_hinh.iter().filter(|m| m.bat).map(|m| m.trong_so.max(1)).sum();
        let co_lo = self.p.la_lo(&ch.ds_mo_hinh);
        let p_lo = self.p.lo;
        let co_gemini = self.p.mo_hinh.iter().any(|m| m.bat && pf::tim(&ch.ds_mo_hinh, &m.ma).is_some_and(|k| k.loai == LoaiMoHinh::Gemini));
        let gioi_han_mo = self.gioi_han_mo;
        hd::tam(ui, |ui| {
            hd::tieu_de_the(ui, Some(2), "Mô hình đọc", "chia request theo trọng số · bỏ tick để tạm không gửi", |ui| {
                let nut = hd::pill(ui, "Thêm mô hình", Some("pf_cong"), true, KieuPill::VienXanh, true, true);
                hd::menu(&nut, 380.0).show(|ui| {
                    let ds = kmh::sap_xep(&ch.ds_mo_hinh);
                    if ds.is_empty() {
                        hd::menu_nhom(ui, "Kho chưa có mô hình nào", rh::CHU_PHU);
                    }
                    for l in kmh::CAC_LOAI {
                        let nhom: Vec<_> = ds.iter().filter(|k| k.loai == l).collect();
                        if nhom.is_empty() {
                            continue;
                        }
                        let (m, _, ic) = kmh::mau_loai(l);
                        hd::menu_nhom(ui, kmh::ten_ngan(l), m);
                        for k in nhom {
                            let da = self.p.mo_hinh.iter().any(|x| x.ma == k.ma);
                            if hd::menu_muc(ui, Some((ic, m)), &k.ten, &k.model_dung(), da, None) {
                                them = Some(k.ma.clone());
                            }
                        }
                    }
                    hd::menu_vach(ui);
                    if hd::menu_muc(ui, Some(("pf_cong", rh::XANH)), "Thêm mô hình mới… (lưu vào Kho đám mây)", "", false, Some(rh::XANH)) {
                        them_moi = true;
                    }
                });
            });
            if self.p.mo_hinh.is_empty() {
                hd::trong(ui, "Chưa có mô hình nào trong profile — bấm Thêm mô hình để chọn trong Kho hoặc tạo mới.");
            } else {
                hd::dau_cot(ui, &COT_MH);
            }
            let thu_ref = &self.thu;
            for (i, m) in self.p.mo_hinh.iter_mut().enumerate() {
                let k = pf::tim(&ch.ds_mo_hinh, &m.ma).cloned();
                let tat = !m.bat;
                let pt = (m.bat && tong > 0).then(|| (m.trong_so.max(1) * 100 + tong / 2) / tong);
                let dang_mo = gioi_han_mo == Some(i);
                let ma = m.ma.clone();
                hd::dong(ui, &COT_MH, i == 0, |c, ui| match (c, &k) {
                    (0, Some(k)) => kmh::o_loai(ui, k.loai),
                    (0, None) => hd::o_icon_xam(ui, "pf_robot"),
                    (1, Some(k)) => {
                        hd::ten2(ui, &k.ten, &format!("{} · {}", kmh::dia_chi_ngan(k), k.model_dung()), None, tat);
                    }
                    (1, None) => {
                        hd::ten2(ui, "Không còn trong Kho", &ma, Some(rh::DO), tat);
                    }
                    (2, _) => {
                        hd::o_tick(ui, &mut m.bat, false, "Dùng mô hình này");
                    }
                    (3, Some(k)) => {
                        let (tt, ok) = thu_ref.trang_thai(k, khoa);
                        hd::cham(ui, &tt, ok);
                    }
                    (4, _) => {
                        // Giới hạn riêng của profile: nút nhỏ sát phải cột trống, chỉ hiện rõ khi đang mở
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let tip = "Giới hạn gọi + ảnh gửi đi của mô hình này trong profile (mặc định lấy theo Nâng cao)";
                            if hd::nut_ic(ui, if dang_mo { "pf_xuong" } else { "rh_cau_hinh" }, tip, true).clicked() {
                                mo_gh = Some(i);
                            }
                        });
                    }
                    (5, k) => {
                        ui.set_max_width(46.0);
                        let lo = p_lo && k.as_ref().is_some_and(|k| k.loai == LoaiMoHinh::Gemini);
                        let r = ui.add_enabled(!lo, egui::DragValue::new(&mut m.trong_so).range(1..=20).speed(0.1));
                        hd::dat_ten(&r, "Trọng số");
                        if lo {
                            r.on_disabled_hover_text("Theo lô không chia tỉ lệ");
                        }
                    }
                    (6, _) => hd::ty_le(ui, pt),
                    (7, k) => {
                        if hd::nut_ic(ui, "pf_ten", "Sửa trong Kho đám mây", k.is_some()).clicked() {
                            sua = Some(ma.clone());
                        }
                    }
                    (8, _) => {
                        if hd::nut_ic(ui, "pf_x", "Bỏ khỏi profile", true).clicked() {
                            bo = Some(i);
                        }
                    }
                    _ => {}
                });
                if dang_mo {
                    let loai = k.as_ref().map(|k| k.loai);
                    egui::Frame::new().fill(rh::XAM_NEN).corner_radius(10).inner_margin(egui::Margin::symmetric(14, 10)).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Giới hạn trong profile này").font(rh::dam(13.0)).color(rh::CHU));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if let Some(l) = loai {
                                    if hd::link(ui, "Lấy lại theo Nâng cao").clicked() {
                                        m.gioi_han = GioiHan::tu_mau(&ch.nang_cao, l);
                                    }
                                }
                            });
                        });
                        ui.add_space(6.0);
                        o_gioi_han(ui, &mut m.gioi_han, loai == Some(LoaiMoHinh::Gemini));
                    });
                    ui.add_space(6.0);
                }
            }
            let bat: Vec<String> = self.p.mo_hinh.iter().filter(|m| m.bat).map(|m| m.ma.clone()).collect();
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let dang = self.thu.dang_bat_ky();
                    if hd::pill(ui, if dang { "Đang kiểm tra…" } else { "Test kết nối tất cả" }, None, false, KieuPill::VienXanh, true, !dang && !bat.is_empty()).clicked() {
                        thu = true;
                    }
                    let xong: Vec<_> = bat.iter().filter_map(|m| self.thu.kq.get(m)).collect();
                    if !xong.is_empty() {
                        let ok = xong.iter().filter(|k| k.is_ok()).count();
                        hd::cham(ui, &format!("{ok}/{} mô hình đang dùng gọi được", bat.len()), Some(ok == bat.len()));
                    }
                });
            });
            ui.add_space(6.0);
            if co_gemini {
                crate::giao_dien::khung_hop::o_tick(ui, &mut self.p.lo, "Gửi theo lô — Gemini, rẻ khoảng 50%, trả kết quả sau; chỉ nhận thư mục PDF trên bucket Google Cloud Storage");
                ui.add_space(4.0);
            }
            let (chu, mau) = if co_lo {
                ("Đang gửi theo lô: profile chỉ gửi lô Gemini, các mô hình khác tạm không dùng.", hd::CHU_VANG)
            } else {
                ("Mô hình lỗi bị bỏ khỏi lần chạy, file chuyển sang mô hình khác; mỗi file đọc tối đa 2 lần, còn lỗi thì vào danh sách chạy lại.", rh::CHU_PHU)
            };
            ui.add(egui::Label::new(RichText::new(chu).font(rh::chu(12.5)).color(mau)).wrap());
            ui.add_space(6.0);
        });
        if let Some(ma) = them {
            self.them_mo_hinh(ch, &ma);
        }
        if them_moi {
            self.chon_loai = true;
        }
        if thu {
            for m in self.p.mo_hinh.iter().filter(|m| m.bat) {
                if let Some(k) = pf::tim(&ch.ds_mo_hinh, &m.ma).cloned() {
                    self.thu.chay(ui.ctx(), &k, &m.gioi_han, khoa);
                }
            }
        }
        if let Some(i) = mo_gh {
            self.gioi_han_mo = if self.gioi_han_mo == Some(i) { None } else { Some(i) };
        }
        if let Some(ma) = sua {
            if let Some(k) = pf::tim(&ch.ds_mo_hinh, &ma) {
                self.hop_mh = Some(kmh::HopMoHinh::sua(k, khoa));
            }
        }
        if let Some(i) = bo {
            self.p.mo_hinh.remove(i);
            self.gioi_han_mo = None;
        }
    }

    fn buoc_dau_ra(&mut self, ui: &mut egui::Ui, ch: &CauHinhBocTach, khoa: &BTreeMap<String, String>) {
        let nhieu = self.p.so_nguon_bat() >= 2;
        let mut them = None::<String>;
        let mut them_moi = false;
        let (mut doi_excel, mut sua, mut bo, mut doi_tab) = (false, None, None, None);
        let ten_profile = self.p.ten.clone();
        let sua_tab = self.sua_tab;
        hd::tam(ui, |ui| {
            hd::tieu_de_the(ui, Some(3), "Ghi kết quả", "Excel luôn ghi, thêm Google Sheet nếu cần", |ui| {
                let nut = hd::pill(ui, "Thêm Google Sheet", Some("pf_cong"), true, KieuPill::VienXanh, true, true);
                hd::menu(&nut, 340.0).show(|ui| {
                    hd::menu_nhom(ui, "Trong Kho đám mây", rh::CHU_PHU);
                    for s in &ch.ds_sheet {
                        let da = self.p.sheet.iter().any(|x| x.ma == s.ma);
                        if hd::menu_muc(ui, Some(("pf_sheet", rh::CHU_VUA)), &s.ten, "", da, None) {
                            them = Some(s.ma.clone());
                        }
                    }
                    hd::menu_vach(ui);
                    if hd::menu_muc(ui, Some(("pf_cong", rh::XANH)), "Thêm Sheet mới… (thêm vào Kho đám mây)", "", false, Some(rh::XANH)) {
                        them_moi = true;
                    }
                });
            });
            let cot = cot_3("Nơi ghi", "Thư mục / tab");
            hd::dau_cot(ui, &cot);
            let (phu_excel, mau_excel) = match (self.p.thu_muc_excel.trim(), nhieu) {
                ("", true) => ("Bắt buộc chọn thư mục khi profile có nhiều nguồn".to_string(), Some(rh::DO)),
                ("", false) => ("Luôn tạo · cạnh thư mục nguồn".to_string(), None),
                (t, true) => (format!("Luôn tạo · 1 file gộp <tên profile>_<ngày giờ>.xlsx trong {t}"), None),
                (t, false) => (format!("Luôn tạo · {t}"), None),
            };
            hd::dong(ui, &cot, true, |c, ui| match c {
                0 => hd::o_icon_xam(ui, "pf_bang"),
                1 => {
                    hd::ten2(ui, "File Excel", &phu_excel, mau_excel, false);
                }
                2 => {
                    hd::o_tick(ui, &mut true, true, "File Excel luôn tạo");
                }
                3 => {
                    if hd::link(ui, "Đổi thư mục…").clicked() {
                        doi_excel = true;
                    }
                }
                4 => {
                    hd::nut_ic(ui, "pf_ten", "File Excel luôn tạo — không sửa / bỏ được", false);
                }
                _ => {
                    hd::nut_ic(ui, "pf_x", "File Excel luôn tạo — không sửa / bỏ được", false);
                }
            });
            for (i, s) in self.p.sheet.iter_mut().enumerate() {
                let k = ch.ds_sheet.iter().find(|x| x.ma == s.ma);
                let tat = !s.bat;
                let tab = if !s.tab.trim().is_empty() {
                    s.tab.trim().to_string()
                } else if nhieu {
                    format!("{ten_profile} (tên profile)")
                } else {
                    "tên thư mục nguồn".to_string()
                };
                let ma = s.ma.clone();
                hd::dong(ui, &cot, false, |c, ui| match c {
                    0 => hd::o_icon_xam(ui, "pf_sheet"),
                    1 => match k {
                        Some(k) => {
                            hd::ten2(ui, &k.ten, &format!("Google Sheet · tab: {tab}{}", if nhieu { " · cột đầu là Nguồn" } else { "" }), None, tat);
                        }
                        None => {
                            hd::ten2(ui, "Không còn trong Kho", &ma, Some(rh::DO), tat);
                        }
                    },
                    2 => {
                        hd::o_tick(ui, &mut s.bat, false, "Ghi vào Sheet này");
                    }
                    3 => {
                        if sua_tab == Some(i) {
                            let r = ui.add_sized(egui::vec2(200.0, 30.0), hd::o_nhap(&mut s.tab).hint_text(if nhieu { "trống = tên profile" } else { "trống = tên thư mục" }));
                            if r.lost_focus() || hd::link(ui, "Xong").clicked() {
                                doi_tab = Some(None);
                            }
                        } else if hd::link(ui, "Đổi tab…").clicked() {
                            doi_tab = Some(Some(i));
                        }
                    }
                    4 => {
                        if hd::nut_ic(ui, "pf_ten", "Sửa trong Kho đám mây", k.is_some()).clicked() {
                            sua = Some(ma.clone());
                        }
                    }
                    _ => {
                        if hd::nut_ic(ui, "pf_x", "Bỏ khỏi profile", true).clicked() {
                            bo = Some(i);
                        }
                    }
                });
            }
            ui.add_space(4.0);
        });
        if doi_excel {
            if let Some(p) = rfd::FileDialog::new().pick_folder() {
                self.p.thu_muc_excel = p.display().to_string();
            }
        }
        if let Some(ma) = them {
            self.them_sheet(ma);
        }
        if them_moi {
            self.hop_sheet = Some(ksh::HopSheet::them());
        }
        if let Some(t) = doi_tab {
            self.sua_tab = t;
        }
        if let Some(ma) = sua {
            if let Some(s) = ch.ds_sheet.iter().find(|s| s.ma == ma) {
                self.hop_sheet = Some(ksh::HopSheet::sua(s, khoa));
            }
        }
        if let Some(i) = bo {
            self.p.sheet.remove(i);
            self.sua_tab = None;
        }
    }
}

/// Các ô giới hạn gọi + ảnh gửi đi của 1 mô hình trong profile. `tu_tinh`: Gemini gửi luôn — song song tự tính được.
pub fn o_gioi_han(ui: &mut egui::Ui, g: &mut GioiHan, tu_tinh: bool) {
    let so = |ui: &mut egui::Ui, v: &mut u32, (a, b): (u32, u32), ten: &str| {
        let r = ui.add(egui::DragValue::new(v).range(a..=b).speed(1.0));
        hd::dat_ten(&r, ten);
    };
    let xam = |ui: &mut egui::Ui, s: &str| {
        ui.label(RichText::new(s).font(rh::chu(13.0)).color(rh::CHU_PHU));
    };
    egui::Grid::new(ui.next_auto_id()).num_columns(2).spacing([14.0, 8.0]).show(ui, |ui| {
        xam(ui, "Gọi API");
        ui.horizontal(|ui| {
            so(ui, &mut g.yeu_cau_phut, YEU_CAU_PHUT_KHOANG, "Yêu cầu / phút");
            xam(ui, "yêu cầu / phút (0 = không giới hạn) ·");
            if tu_tinh {
                let mut tu = g.song_song.is_none();
                if ui.checkbox(&mut tu, "song song tự tính").changed() {
                    g.song_song = if tu { None } else { Some(8) };
                }
            }
            if let Some(s) = &mut g.song_song {
                so(ui, s, SONG_SONG_KHOANG, "Song song");
                xam(ui, "song song ·");
            }
            so(ui, &mut g.cho_s, CHO_KHOANG, "Chờ tối đa (giây)");
            xam(ui, "giây chờ tối đa");
        });
        ui.end_row();
        xam(ui, "Token tối đa");
        ui.horizontal(|ui| {
            so(ui, &mut g.max_tokens, TOKEN_KHOANG, "Token tối đa");
            xam(ui, "mỗi câu trả lời");
        });
        ui.end_row();
        xam(ui, "Ảnh gửi đi");
        ui.horizontal(|ui| {
            so(ui, &mut g.dpi, DPI_KHOANG, "DPI");
            xam(ui, "DPI · cạnh tối đa");
            so(ui, &mut g.canh_toi_da, CANH_KHOANG, "Cạnh tối đa (px)");
            xam(ui, "px · JPEG");
            so(ui, &mut g.jpeg, JPEG_KHOANG, "Chất lượng JPEG");
        });
        ui.end_row();
        xam(ui, "Gửi PDF");
        ui.horizontal(|ui| {
            crate::giao_dien::khung_hop::o_tick(ui, &mut g.gui_pdf, "Gửi PDF các trang cần đọc thay ảnh");
            xam(ui, "chỉ Gemini · 1 yêu cầu mỗi file, ít token hơn");
        });
        ui.end_row();
    });
}
