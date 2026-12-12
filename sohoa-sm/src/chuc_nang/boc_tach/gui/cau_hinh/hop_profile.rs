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
use crate::chung::cau_hinh::{CauHinhBocTach, CHO_KHOANG, SONG_SONG_KHOANG, TOKEN_KHOANG, YEU_CAU_PHUT_KHOANG};
use crate::chung::luu_tru_s3::bi_mat::KhoBiMat;
use crate::giao_dien::hang_ds::{self as hd, cot, cot_gian, Cot, KieuPill};
use crate::giao_dien::kho_dam_may::dang_nhap::{HopDangNhap, KetQuaDangNhap};
use crate::giao_dien::kho_dam_may::{self as kdm, duyet::{HopDuyet, KetQuaDuyet}, mo_hinh as kmh};
use crate::giao_dien::rh;

pub enum KetQua {
    Mo,
    /// Đã lưu profile vào cấu hình (bản nháp của trang Cấu hình).
    Luu,
    Huy,
}

/// Bề rộng cột các bước bên trái hộp profile.
/// Cảnh báo / lỗi chặn Lưu khi gửi theo lô mà có nguồn không nằm trên Google Cloud Storage.
const CANH_BAO_LO_GCS: &str = "Gửi theo lô chỉ đọc thư mục PDF trên Google Cloud Storage (gs://): bỏ các nguồn ổ cứng / kho khác hoặc bỏ gửi theo lô";

/// Nền chân bảng Mô hình đọc (dòng gửi theo lô + Test kết nối), khác nền các dòng mô hình.
const NEN_CHAN_BANG: egui::Color32 = egui::Color32::from_rgb(0xF6, 0xF7, 0xF9);

const RONG_COT_BUOC: f32 = 200.0;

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
    dang_nhap: Option<HopDangNhap>,
    /// Hộp chọn thư mục trên kho: (nguồn đang sửa — `None` = thêm mới, hộp).
    duyet: Option<(Option<usize>, HopDuyet)>,
    bm: Option<Arc<dyn KhoBiMat>>,
    /// Dòng mô hình đang mở phần Giới hạn.
    gioi_han_mo: Option<usize>,
    /// Nguồn trên máy đang mở ô Nâng cao (bước 1).
    nguon_mo: Option<usize>,
    /// Ô Excel (thư mục + tên file) đang mở ở bước 3.
    excel_mo: bool,
    /// Bước cần cuộn tới (lỗi khi Lưu).
    cuon_toi: Option<Buoc>,
    /// Mở ô tuỳ chọn Google Sheet (tạo mới / chỉ định) ở bước 3.
    sheet_mo: bool,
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

// Mọi bảng cùng khuôn: icon | tên (giãn) | thiết lập | thao tác; chỉ bảng mô hình có cột Dùng (tạm không gửi)
const COT_NGUON: [Cot; 5] = [cot(32.0, true, ""), cot_gian("Nguồn"), cot(250.0, false, "Gửi cho mô hình"), cot(110.0, false, "Thư mục"), cot(32.0, true, "Bỏ")];

const COT_MH: [Cot; 7] = [
    cot(44.0, true, "Dùng"),
    cot(32.0, true, ""),
    cot_gian("Mô hình"),
    cot(140.0, false, "Trạng thái"),
    cot(70.0, true, "Trọng số"),
    cot(190.0, false, "Nâng cao"),
    cot(32.0, true, "Bỏ"),
];

const COT_RA: [Cot; 5] = [cot(32.0, true, ""), cot_gian("Nơi ghi"), cot(250.0, false, "Thư mục / tab"), cot(32.0, true, "Sửa"), cot(32.0, true, "Bỏ")];

/// Tóm tắt 1 dòng giới hạn gọi của mô hình trong profile: "2000/phút · ~256 luồng".
fn tom_tat_gioi_han(g: &GioiHan, lo: bool) -> String {
    if lo {
        return format!("Theo lô · {} token", g.max_tokens);
    }
    let nhip = if g.yeu_cau_phut == 0 { "không giới hạn".to_string() } else { format!("{}/phút", g.yeu_cau_phut) };
    let luong = match g.song_song {
        Some(n) => format!("{n} luồng"),
        None => format!("~{} luồng", g.song_song_chay()),
    };
    format!("{nhip} · {luong}")
}

impl HopProfile {
    pub fn them() -> Self {
        let p = ProfileBocTach { ma: String::new(), ten: "Profile mới".into(), dung: true, nguon: Vec::new(), mo_hinh: Vec::new(), sheet: Vec::new(), thu_muc_excel: String::new(), noi_ket_qua: None, excel: true, lo: false, ten_excel: String::new() };
        Self::moi(None, p)
    }

    pub fn sua(p: &ProfileBocTach) -> Self {
        Self::moi(Some(p.ma.clone()), p.clone())
    }

    fn moi(sua: Option<String>, mut p: ProfileBocTach) -> Self {
        // Nguồn và nơi ghi không còn cột Dùng: mục nào có trong profile là dùng (muốn thôi thì Bỏ)
        p.nguon.iter_mut().for_each(|n| n.bat = true);
        p.sheet.iter_mut().for_each(|s| s.bat = true);
        p.dung = true;
        Self {
            sua,
            p,
            buoc: Buoc::DauVao,
            hop_mh: None,
            chon_loai: false,
            dang_nhap: None,
            duyet: None,
            bm: None,
            gioi_han_mo: None,
            nguon_mo: None,
            excel_mo: false,
            cuon_toi: None,
            sheet_mo: false,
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
        self.cuon_toi = Some(self.buoc);
    }

    /// Mở sẵn ô Nâng cao của nguồn đầu tiên và mô hình đầu tiên (chụp ảnh kiểm bố cục).
    #[cfg(test)]
    pub fn mo_nang_cao_thu(&mut self) {
        self.nguon_mo = Some(0);
        self.gioi_han_mo = Some(0);
    }

    fn bm(&mut self) -> Arc<dyn KhoBiMat> {
        Arc::clone(self.bm.get_or_insert_with(crate::chung::luu_tru_s3::bi_mat::kho_he_thong))
    }

    fn co_hop_con(&self) -> bool {
        self.hop_mh.is_some() || self.chon_loai || self.duyet.is_some() || self.dang_nhap.is_some()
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
        if p.la_lo(&ch.ds_mo_hinh) && self.so_nguon_khong_gcs(ch) > 0 {
            return Some((Buoc::DauVao, CANH_BAO_LO_GCS.into()));
        }
        if p.so_nguon_bat() >= 2 && p.thu_muc_excel.trim().is_empty() {
            return Some((Buoc::DauRa, "Profile nhiều nguồn: chọn thư mục ghi file Excel gộp".into()));
        }
        None
    }

    /// Số nguồn đang bật không nằm trên Google Cloud Storage (`gs://`) — gửi theo lô chỉ nhận nguồn gs://.
    fn so_nguon_khong_gcs(&self, ch: &CauHinhBocTach) -> usize {
        self.p
            .nguon
            .iter()
            .filter(|n| n.bat)
            .filter(|n| match &n.vi_tri {
                ViTriNguon::Kho(nk) => ch.kho.iter().find(|k| k.ma == nk.ma_kho).is_none_or(|k| k.loai != crate::chung::luu_tru_s3::luu_tru::LoaiLuuTru::Gcs),
                ViTriNguon::May { .. } => true,
            })
            .count()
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
                        let (o, _) = ui.allocate_exact_size(egui::vec2(13.0, 13.0), egui::Sense::hover());
                        super::sao(ui.painter(), o, hd::MAU_SAO);
                        ui.add_space(-8.0);
                        ui.label(RichText::new("Mặc định").font(rh::chu(13.0)).color(hd::MAU_SAO));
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
                // Cột trái: 3 bước (bấm để cuộn tới, sáng bước đang xem) · bên phải: 3 bước xếp dọc trong một vùng cuộn
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 16.0;
                    let cao = ui.available_height();
                    ui.allocate_ui_with_layout(egui::vec2(RONG_COT_BUOC, cao), egui::Layout::top_down(egui::Align::Min), |ui| {
                        ui.set_width(RONG_COT_BUOC);
                        self.ve_cot_buoc(ui, ch);
                    });
                    let rong_phai = ui.available_width();
                    ui.allocate_ui_with_layout(egui::vec2(rong_phai, cao), egui::Layout::top_down(egui::Align::Min), |ui| {
                    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        let tren = ui.clip_rect().top();
                        let mut dang_xem = Buoc::DauVao;
                        for b in [Buoc::DauVao, Buoc::MoHinh, Buoc::DauRa] {
                            let r = ui
                                .scope(|ui| match b {
                                    Buoc::DauVao => self.buoc_dau_vao(ui, ch),
                                    Buoc::MoHinh => self.buoc_mo_hinh(ui, ch, khoa),
                                    Buoc::DauRa => self.buoc_dau_ra(ui, ch, khoa),
                                })
                                .response
                                .rect;
                            if r.top() <= tren + 60.0 {
                                dang_xem = b;
                            }
                            if self.cuon_toi == Some(b) {
                                ui.scroll_to_rect(r, Some(egui::Align::TOP));
                                self.cuon_toi = None;
                            }
                            ui.add_space(16.0);
                        }
                        // Cuộn hết cỡ xuống đáy: bước cuối là bước đang xem dù đầu bước chưa chạm mép trên
                        if ui.clip_rect().bottom() >= ui.min_rect().bottom() - 4.0 && tren > ui.min_rect().top() {
                            dang_xem = Buoc::DauRa;
                        }
                        self.buoc = dang_xem;
                    });
                    });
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
                                self.cuon_toi = Some(b);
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
            let kq = kmh::ve_hop(ctx, h, ch, khoa);
            // Test kết nối trong hộp được → bảng mô hình ngoài cập nhật theo
            if let Some((ma, k)) = h.ket_qua_thu(kq.clone().flatten().as_deref()) {
                self.thu.dat(ma, k);
            }
            if let Some(kq) = kq {
                self.hop_mh = None;
                if let Some(ma) = kq {
                    self.them_mo_hinh(ch, &ma);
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
                        None => self.p.nguon.push(NguonProfile::moi(vt)),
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
                None => self.p.nguon.push(NguonProfile::moi(vt)),
            }
            self.dien_excel();
        }
    }

    /// Cột trái của hộp: 3 bước nối bằng đường dọc; mỗi bước có số, tên và tóm tắt lựa chọn. Bấm → cuộn tới bước.
    fn ve_cot_buoc(&mut self, ui: &mut egui::Ui, ch: &CauHinhBocTach) {
        let p = &self.p;
        let dv: Vec<String> = p.nguon.iter().filter(|n| n.bat).map(|n| ten_ngan_nguon(ch, n)).collect();
        let mh: Vec<String> = p.mo_hinh.iter().filter(|m| m.bat).map(|m| m.trong_so.max(1).to_string()).collect();
        let sheet = p.sheet.iter().any(|s| s.bat);
        let ds = [
            (Buoc::DauVao, "Đầu vào", if dv.is_empty() { "Chưa chọn nguồn".to_string() } else { format!("{} nguồn · {}", dv.len(), dv.join(", ")) }),
            (Buoc::MoHinh, "Mô hình đọc", if mh.is_empty() { "Chưa có mô hình".to_string() } else { format!("{} mô hình · {}", mh.len(), mh.join(" : ")) }),
            (Buoc::DauRa, "Đầu ra", if sheet { "Excel + Google Sheet".to_string() } else { "Excel".to_string() }),
        ];
        let mau_chinh = crate::giao_dien::chu_de::nhan(ui.ctx()).chinh;
        let mut tam_truoc: Option<egui::Pos2> = None;
        for (i, (b, ten, phu)) in ds.iter().enumerate() {
            let dang = self.buoc == *b;
            let (r, ph) = ui.allocate_exact_size(egui::vec2(RONG_COT_BUOC, 64.0), Sense::click());
            if ph.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if ph.clicked() {
                self.buoc = *b;
                self.cuon_toi = Some(*b);
            }
            let ve = ui.painter();
            if dang || ph.hovered() {
                ve.rect_filled(r, 10.0, if dang { Color32::WHITE } else { Color32::from_white_alpha(140) });
            }
            let tam = egui::pos2(r.left() + 22.0, r.top() + 22.0);
            if let Some(t) = tam_truoc {
                ve.line_segment([egui::pos2(t.x, t.y + 13.0), egui::pos2(tam.x, tam.y - 13.0)], egui::Stroke::new(1.5, rh::VIEN));
            }
            tam_truoc = Some(tam);
            ve.circle_filled(tam, 12.0, if dang { mau_chinh } else { rh::VIEN });
            ve.text(tam, egui::Align2::CENTER_CENTER, (i + 1).to_string(), rh::dam(13.0), if dang { Color32::WHITE } else { rh::CHU });
            let x = r.left() + 44.0;
            ve.text(egui::pos2(x, r.top() + 13.0), egui::Align2::LEFT_TOP, *ten, rh::dam(14.0), if dang { mau_chinh } else { rh::CHU });
            let g = ui.ctx().fonts_mut(|f| f.layout(phu.clone(), rh::chu(12.0), rh::CHU_PHU, RONG_COT_BUOC - 52.0));
            let g = if g.rows.len() > 2 { ui.ctx().fonts_mut(|f| f.layout_no_wrap(phu.chars().take(48).collect::<String>() + "…", rh::chu(12.0), rh::CHU_PHU)) } else { g };
            ve.galley(egui::pos2(x, r.top() + 32.0), g, rh::CHU_PHU);
            ph.on_hover_text(phu);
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
            hd::tieu_de_the(ui, None, "Nguồn văn bản", "chọn nhiều — kết quả gộp chung", |ui| {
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
            let cot = COT_NGUON;
            if self.p.nguon.is_empty() {
                hd::trong(ui, "Chưa có nguồn nào — bấm Thêm nguồn để chọn thư mục trên máy hoặc trên kho.");
                return;
            }
            hd::dau_cot(ui, &cot);
            let nguon_mo = self.nguon_mo;
            let mut mo_nc = None;
            for (i, n) in self.p.nguon.iter_mut().enumerate() {
                let (ten, phu, ok) = mo_ta_nguon(ch, n);
                let tat = !n.bat;
                let la_kho = matches!(n.vi_tri, ViTriNguon::Kho(_));
                let mo = nguon_mo == Some(i) && !la_kho;
                hd::dong_nen(ui, &cot, i == 0, mo.then_some(hd::NEN_MO_RONG), |c, ui| match c + 1 {
                    1 => hd::o_icon_xam(ui, if la_kho { "pf_kho" } else { "pf_folder" }),
                    2 => {
                        hd::ten2(ui, &ten, &phu, (!ok).then_some(rh::DO), tat);
                    }
                    3 => {
                        if la_kho {
                            ui.label(RichText::new("Cả file PDF qua URL").font(rh::chu(13.0)).color(rh::CHU_PHU)).on_hover_text("Nguồn trên kho: mô hình đọc thẳng file, không có tuỳ chọn");
                        } else {
                            let chu = format!("{} {}", crate::chuc_nang::boc_tach::gui::nang_cao_nguon::tom_tat(&n.nang_cao), if nguon_mo == Some(i) { "▴" } else { "▾" });
                            if hd::link_gon(ui, &chu).on_hover_text("Nâng cao: gửi PDF hay ảnh, trang cần đọc").clicked() {
                                mo_nc = Some(i);
                            }
                        }
                    }
                    4 => {
                        if hd::link(ui, "Đổi thư mục…").clicked() {
                            doi = Some(i);
                        }
                    }
                    _ => {
                        if hd::nut_ic(ui, "pf_x", "Bỏ khỏi profile", true).clicked() {
                            bo = Some(i);
                        }
                    }
                });
                if nguon_mo == Some(i) && !la_kho {
                    hd::khung_mo_rong(ui, 64, |ui| {
                        crate::chuc_nang::boc_tach::gui::nang_cao_nguon::ve(ui, &mut n.nang_cao);
                    });
                }
            }
            if let Some(i) = mo_nc {
                self.nguon_mo = if self.nguon_mo == Some(i) { None } else { Some(i) };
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
            self.nguon_mo = None;
        }
    }

    fn buoc_mo_hinh(&mut self, ui: &mut egui::Ui, ch: &mut CauHinhBocTach, khoa: &mut BTreeMap<String, String>) {
        let mut them = None::<String>;
        let mut them_moi = false;
        let mut thu = false;
        let (mut sua, mut bo, mut mo_gh) = (None, None, None);
        let p_lo = self.p.lo;
        let co_gemini = self.p.mo_hinh.iter().any(|m| m.bat && pf::tim(&ch.ds_mo_hinh, &m.ma).is_some_and(|k| k.loai == LoaiMoHinh::Gemini));
        let gioi_han_mo = self.gioi_han_mo;
        hd::tam(ui, |ui| {
            hd::tieu_de_the_goi_y(ui, None, "Mô hình đọc", "Chia request theo trọng số · bỏ tick để tạm không gửi", |ui| {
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
                let dang_mo = gioi_han_mo == Some(i);
                let ma = m.ma.clone();
                let lo_mh = p_lo && k.as_ref().is_some_and(|k| k.loai == LoaiMoHinh::Gemini);
                let tom_tat = tom_tat_gioi_han(&m.gioi_han, lo_mh);
                // Bỏ cột Sửa: chỉ số cột từ 6 trở đi lùi một
                // Dòng đang mở Nâng cao: cùng nền với khung bên dưới
                hd::dong_nen(ui, &COT_MH, i == 0, dang_mo.then_some(hd::NEN_MO_RONG), |c, ui| match (if c >= 6 { c + 1 } else { c }, &k) {
                    (0, _) => {
                        hd::o_tick_mau(ui, &mut m.bat, false, "Dùng mô hình này", hd::MAU_TICK_PROFILE);
                    }
                    // Bấm icon / tên = sửa mô hình trong Kho đám mây
                    (1, Some(k)) => {
                        if lo_mh {
                            hd::o_icon_lo(ui);
                        } else {
                            kmh::o_loai(ui, k.loai);
                        }
                        if hd::bam_sua(ui, ui.min_rect(), ("pf_mh_ic", &ma), "Sửa mô hình") {
                            sua = Some(ma.clone());
                        }
                    }
                    (1, None) => hd::o_icon_xam(ui, "pf_robot"),
                    (2, Some(k)) => {
                        // Mô hình chỉ đọc ảnh: mỗi file 1 trang → các trường ở trang khác (vd người ký ở trang cuối) để trống
                        let phu = format!("{}{} · {}", if k.chi_anh() { "Ảnh 1 trang · " } else { "" }, kmh::dia_chi_ngan(k), k.model_dung());
                        let r = hd::ten2(ui, &k.ten, &phu, None, tat);
                        if k.chi_anh() {
                            r.clone().on_hover_text("Chỉ đọc ảnh 1 trang mỗi file (trang đầu, hoặc trang chọn ở Nâng cao của đầu vào)");
                        }
                        if hd::bam_sua(ui, r.rect, ("pf_mh_ten", &ma), "Sửa mô hình") {
                            sua = Some(ma.clone());
                        }
                    }
                    (2, None) => {
                        hd::ten2(ui, "Không còn trong Kho", &ma, Some(rh::DO), tat);
                    }
                    (3, Some(k)) => {
                        let (tt, ok) = thu_ref.trang_thai(k, khoa);
                        hd::cham(ui, &tt, ok);
                    }
                    (4, _) => {
                        ui.set_max_width(46.0);
                        // Như chữ thường: không khung / nền cho tới khi bấm vào sửa
                        let w = &mut ui.visuals_mut().widgets;
                        for t in [&mut w.inactive, &mut w.hovered] {
                            (t.bg_fill, t.weak_bg_fill, t.bg_stroke) = (egui::Color32::TRANSPARENT, egui::Color32::TRANSPARENT, egui::Stroke::NONE);
                        }
                        let r = ui.add_enabled(!lo_mh, egui::DragValue::new(&mut m.trong_so).range(1..=20).speed(0.1));
                        hd::dat_ten(&r, "Trọng số");
                        if lo_mh {
                            r.on_disabled_hover_text("Theo lô không chia tỉ lệ");
                        }
                    }
                    (5, _) => {
                        let chu = format!("{tom_tat} {}", if dang_mo { "▴" } else { "▾" });
                        if hd::link_gon(ui, &chu).on_hover_text("Nâng cao: nhịp gửi, số luồng, chờ tối đa, token của mô hình này trong profile").clicked() {
                            mo_gh = Some(i);
                        }
                    }
                    (7, _) => {
                        if hd::nut_ic(ui, "pf_x", "Bỏ khỏi profile", true).clicked() {
                            bo = Some(i);
                        }
                    }
                    _ => {}
                });
                if dang_mo {
                    let loai = k.as_ref().map(|k| k.loai);
                    hd::khung_mo_rong(ui, 64, |ui| {
                        o_gioi_han(ui, &mut m.gioi_han, loai == Some(LoaiMoHinh::Gemini), lo_mh);
                        if let Some(l) = loai {
                            ui.add_space(4.0);
                            if hd::link(ui, "Đặt lại mặc định").on_hover_text("Lấy lại theo Cấu hình mặc định").clicked() {
                                m.gioi_han = GioiHan::tu_mau(&ch.nang_cao, l);
                            }
                        }
                    });
                }
            }
            let bat: Vec<String> = self.p.mo_hinh.iter().filter(|m| m.bat).map(|m| m.ma.clone()).collect();
            let so_khong_gcs = self.so_nguon_khong_gcs(ch);
            // Chân bảng: vạch ngăn + nền xám nhạt — gửi theo lô bên trái, "Test kết nối tất cả" (chữ link) bên phải
            ui.add_space(6.0);
            let tren = ui.cursor().top();
            let (trai, phai) = (ui.max_rect().left() - 12.0, ui.max_rect().right() + 12.0);
            ui.painter().hline(trai..=phai, tren, egui::Stroke::new(1.0, rh::VIEN));
            egui::Frame::new()
                .fill(NEN_CHAN_BANG)
                .corner_radius(egui::CornerRadius { nw: 0, ne: 0, sw: 10, se: 10 })
                .outer_margin(egui::Margin { left: -12, right: -12, top: 1, bottom: 0 })
                .inner_margin(egui::Margin { left: 12, right: 12, top: 8, bottom: 8 })
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().item_spacing.y = 6.0;
                    ui.horizontal(|ui| {
                        ui.set_min_height(26.0);
                        ui.spacing_mut().item_spacing.x = 10.0;
                        if co_gemini {
                            // Gửi theo lô: rẻ hơn nhưng chậm (kết quả trả sau); mô hình theo lô hiện đồng hồ thay icon ở đầu dòng
                            let goi_y = "Chỉ nhận thư mục PDF trên bucket Google Cloud Storage; profile chỉ dùng 1 mô hình Gemini";
                            hd::o_tick_mau(ui, &mut self.p.lo, false, "Gửi theo lô (Gemini)", hd::MAU_TICK_PROFILE).on_hover_text(goi_y);
                            ui.label(RichText::new("Gửi theo lô (Gemini) — rẻ ~50%, kết quả trả sau").font(rh::chu(13.5)).color(rh::CHU)).on_hover_text(goi_y);
                            if self.p.lo && so_khong_gcs > 0 {
                                ui.label(RichText::new(format!("⚠ {so_khong_gcs} nguồn không phải gs://")).font(rh::chu(12.5)).color(rh::DO)).on_hover_text(CANH_BAO_LO_GCS);
                            }
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let dang = self.thu.dang_bat_ky();
                            if dang || bat.is_empty() {
                                ui.label(RichText::new(if dang { "Đang kiểm tra…" } else { "Test kết nối tất cả" }).font(rh::chu(13.5)).color(rh::CHU_PHU));
                            } else if hd::link(ui, "Test kết nối tất cả").on_hover_text("Gọi thử mọi mô hình đang dùng").clicked() {
                                thu = true;
                            }
                            let xong: Vec<_> = bat.iter().filter_map(|m| self.thu.kq.get(m)).collect();
                            if !xong.is_empty() {
                                let ok = xong.iter().filter(|k| k.is_ok()).count();
                                hd::cham(ui, &format!("{ok}/{} mô hình đang dùng gọi được", bat.len()), Some(ok == bat.len()));
                            }
                        });
                    });
                });
            ui.add_space(4.0);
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

    fn buoc_dau_ra(&mut self, ui: &mut egui::Ui, ch: &CauHinhBocTach, _khoa: &BTreeMap<String, String>) {
        let nhieu = self.p.so_nguon_bat() >= 2;
        let (mut doi_excel, mut bo) = (false, None);
        let ten_profile = self.p.ten.clone();
        let excel_mo = self.excel_mo;
        let mau_chung = if ch.mau_ten_excel.trim().is_empty() { crate::chung::cau_hinh::MAU_TEN_EXCEL_MAC_DINH.to_string() } else { ch.mau_ten_excel.trim().to_string() };
        let mut mo_excel = false;
        hd::tam(ui, |ui| {
            hd::tieu_de_the(ui, None, "Ghi kết quả", "Excel luôn ghi trên máy, tick thêm Google Sheet nếu cần", |_| {});
            let cot = COT_RA;
            hd::dau_cot(ui, &cot);
            // Tên file sẽ ghi (ví dụ): tên riêng của profile hoặc mẫu chung
            let ten_file = if nhieu && self.p.ten_excel.trim().is_empty() {
                format!("{}_<ngày giờ>.xlsx", self.p.ten.trim())
            } else {
                format!("{}.xlsx", self.p.mau_excel(&mau_chung).trim().trim_end_matches(".xlsx"))
            };
            let (phu_excel, mau_excel) = match (self.p.thu_muc_excel.trim(), nhieu) {
                ("", true) => ("Bắt buộc chọn thư mục khi profile có nhiều nguồn".to_string(), Some(rh::DO)),
                ("", false) => (format!("Luôn tạo · cạnh thư mục nguồn / {ten_file}"), None),
                (t, _) => (format!("Luôn tạo · {t} / {ten_file}"), None),
            };
            hd::dong_nen(ui, &cot, true, excel_mo.then_some(hd::NEN_MO_RONG), |c, ui| match c + 1 {
                // Excel luôn ghi: ô tick khoá ở trạng thái đã chọn
                1 => {
                    hd::o_tick_mau(ui, &mut true, true, "Ghi file Excel (luôn bật)", hd::MAU_TICK_PROFILE).on_hover_text("File Excel luôn ghi trên máy");
                }
                2 => {
                    hd::ten2(ui, "File Excel", &phu_excel, mau_excel, false);
                }
                3 => {
                    let ten = if self.p.ten_excel.trim().is_empty() { "tên mặc định" } else { "tên riêng" };
                    if hd::link_gon(ui, &format!("Thư mục · {ten} {}", if excel_mo { "▴" } else { "▾" })).on_hover_text("Chọn thư mục ghi và đặt tên file Excel").clicked() {
                        mo_excel = true;
                    }
                }
                4 => {
                    if hd::nut_ic(ui, "pf_ten", "Thư mục + tên file Excel", true).clicked() {
                        mo_excel = true;
                    }
                }
                _ => {
                    hd::nut_ic(ui, "pf_x", "File Excel luôn tạo — không sửa / bỏ được", false);
                }
            });
            if excel_mo {
                hd::khung_mo_rong(ui, 64, |ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(10.0, 8.0);
                    ui.label(RichText::new("File Excel").font(rh::dam(13.0)).color(rh::CHU));
                    egui::Grid::new("pf_excel_o").num_columns(2).spacing([14.0, 8.0]).show(ui, |ui| {
                        let xam = |ui: &mut egui::Ui, s: &str| {
                            ui.label(RichText::new(s).font(rh::chu(12.5)).color(rh::CHU_PHU));
                        };
                        xam(ui, "Thư mục");
                        ui.horizontal(|ui| {
                            let tm = self.p.thu_muc_excel.trim();
                            ui.label(if tm.is_empty() { if nhieu { "chưa chọn" } else { "cạnh thư mục nguồn" } } else { tm });
                            if ui.button("Chọn…").clicked() {
                                doi_excel = true;
                            }
                            if !tm.is_empty() && !nhieu && ui.button("Về cạnh thư mục nguồn").clicked() {
                                self.p.thu_muc_excel.clear();
                            }
                        });
                        ui.end_row();
                        xam(ui, "Tên file");
                        ui.vertical(|ui| {
                            let rieng = !self.p.ten_excel.trim().is_empty();
                            let mac = if nhieu { format!("Mặc định ({}_<ngày giờ>)", self.p.ten.trim()) } else { format!("Mặc định ({mau_chung})") };
                            if ui.radio(!rieng, mac).clicked() {
                                self.p.ten_excel.clear();
                            }
                            ui.horizontal(|ui| {
                                if ui.radio(rieng, "Tên riêng").clicked() && !rieng {
                                    self.p.ten_excel = if nhieu { "{profile}_{ngay}".into() } else { mau_chung.clone() };
                                }
                                if rieng {
                                    ui.add(egui::TextEdit::singleline(&mut self.p.ten_excel).desired_width(260.0).hint_text("Ví dụ: Ho_tich_{ngay}"));
                                    ui.label(".xlsx");
                                }
                            });
                            xam(ui, "Ghép được {nguon} = tên thư mục nguồn, {profile} = tên profile, {ngay} = ngày chạy. Trùng tên file đã có thì ghi đè — thêm {ngay} để mỗi ngày một file.");
                        });
                        ui.end_row();
                    });
                });
            }
            // Google Sheet: tick = ghi thêm; mặc định mỗi lần chạy tạo Sheet mới trong thư mục Drive mặc định, hoặc
            // ghi vào Sheet chỉ định (link)
            let dr = &ch.drive_sheet;
            let mut bat = self.p.sheet.iter().any(|s| !s.la_cu());
            let tab_mac = if nhieu { format!("{} (tên profile)", ten_profile.trim()) } else { "tên thư mục nguồn".to_string() };
            let (phu, mau) = match self.p.sheet.iter().find(|s| !s.la_cu()) {
                None => ("Không ghi — tick để ghi thêm kết quả lên Google Sheet".to_string(), None),
                Some(s) if !s.tao_moi => {
                    let tab = if s.tab.trim().is_empty() { tab_mac.clone() } else { s.tab.trim().to_string() };
                    if s.link.trim().is_empty() { ("Sheet chỉ định: chưa dán link".to_string(), Some(rh::DO)) } else { (format!("Sheet chỉ định · tab: {tab}"), None) }
                }
                Some(_) if dr.link.trim().is_empty() => ("Chưa đặt thư mục Drive mặc định — Cấu hình › Kho đám mây › Tài khoản Google".to_string(), Some(rh::DO)),
                Some(s) => {
                    let ten = s.ten_sheet_moi(&ten_profile, if nhieu { "" } else { "<nguồn>" }, chrono::Local::now().naive_local());
                    let tm = if dr.ten.trim().is_empty() { "thư mục Drive" } else { dr.ten.trim() };
                    (format!("Mỗi lần chạy tạo Sheet mới «{ten}» trong Drive/{tm}/"), None)
                }
            };
            let sheet_mo = self.sheet_mo && bat;
            let mut mo_sheet = false;
            hd::dong_nen(ui, &cot, false, sheet_mo.then_some(hd::NEN_MO_RONG), |c, ui| match c + 1 {
                1 => {
                    hd::o_tick_mau(ui, &mut bat, false, "Ghi lên Google Sheet", hd::MAU_TICK_PROFILE);
                }
                2 => {
                    hd::ten2(ui, "Google Sheet", &phu, mau, !bat);
                }
                3 => {
                    if bat && hd::link_gon(ui, &format!("Tạo mới / chỉ định Sheet {}", if sheet_mo { "▴" } else { "▾" })).on_hover_text("Chọn tạo Sheet mới mỗi lần chạy (mặc định) hay ghi vào một Sheet có sẵn").clicked() {
                        mo_sheet = true;
                    }
                }
                4 => {
                    if bat && hd::nut_ic(ui, "pf_ten", "Tuỳ chọn Google Sheet", true).clicked() {
                        mo_sheet = true;
                    }
                }
                _ => {}
            });
            if bat != self.p.sheet.iter().any(|s| !s.la_cu()) {
                if bat {
                    self.p.sheet.insert(0, SheetProfile::moi());
                    self.sheet_mo = true;
                } else {
                    self.p.sheet.retain(|s| s.la_cu());
                }
            }
            if mo_sheet {
                self.sheet_mo = !self.sheet_mo;
            }
            if let Some(s) = self.p.sheet.iter_mut().find(|s| !s.la_cu()).filter(|_| sheet_mo) {
                hd::khung_mo_rong(ui, 64, |ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(10.0, 8.0);
                    let xam = |ui: &mut egui::Ui, t: &str| {
                        ui.add(egui::Label::new(RichText::new(t).font(rh::chu(12.5)).color(rh::CHU_PHU)).wrap());
                    };
                    if ui.radio(s.tao_moi, "Tạo Sheet mới mỗi lần chạy (mặc định)").clicked() {
                        s.tao_moi = true;
                    }
                    if s.tao_moi {
                        ui.horizontal(|ui| {
                            ui.add_space(24.0);
                            ui.label("Tên");
                            ui.add(egui::TextEdit::singleline(&mut s.ten_moi).desired_width(280.0).hint_text(pf::MAU_TEN_SHEET));
                        });
                        xam(ui, "Ghép được {profile}, {nguon}, {ngay}, {ngaygio}. Sheet nằm trong thư mục Drive mặc định (Cấu hình › Kho đám mây › Tài khoản Google). Muốn đọc lại file lỗi của lần trước: ở màn Bóc tách chọn ghi vào Sheet lần trước.");
                    }
                    if ui.radio(!s.tao_moi, "Ghi vào Sheet chỉ định").clicked() {
                        s.tao_moi = false;
                    }
                    if !s.tao_moi {
                        ui.horizontal(|ui| {
                            ui.add_space(24.0);
                            ui.label("Link");
                            ui.add(egui::TextEdit::singleline(&mut s.link).desired_width(420.0).hint_text("https://docs.google.com/spreadsheets/d/…"));
                        });
                        xam(ui, "Chia sẻ Sheet cho email service account quyền Biên tập. Mỗi lần chạy app trộn kết quả vào Sheet theo cột Đường dẫn: dòng đã OK giữ nguyên, file chưa có thêm cuối.");
                    }
                    ui.horizontal(|ui| {
                        ui.add_space(24.0);
                        ui.label("Tab");
                        ui.add(egui::TextEdit::singleline(&mut s.tab).desired_width(220.0).hint_text(format!("trống = {tab_mac}")));
                    });
                });
                ui.add_space(6.0);
            }
            // Sheet cũ (cấu hình trước: Sheet lưu ở Kho đám mây) — vẫn ghi, chỉ còn cho bỏ
            for (i, s) in self.p.sheet.iter().enumerate().filter(|(_, s)| s.la_cu()) {
                let k = ch.ds_sheet.iter().find(|x| x.ma == s.ma);
                let ten = k.map_or_else(|| "Không còn trong Kho".to_string(), |k| k.ten.clone());
                hd::dong(ui, &cot, false, |c, ui| match c + 1 {
                    1 => hd::o_icon_xam(ui, "pf_sheet"),
                    2 => {
                        hd::ten2(ui, &ten, "Sheet theo cấu hình cũ (Kho đám mây) · vẫn ghi", k.is_none().then_some(rh::DO), false);
                    }
                    5 => {
                        if hd::nut_ic(ui, "pf_x", "Bỏ khỏi profile", true).clicked() {
                            bo = Some(i);
                        }
                    }
                    _ => {}
                });
            }
            ui.add_space(4.0);
        });
        if mo_excel {
            self.excel_mo = !self.excel_mo;
        }
        if doi_excel {
            if let Some(p) = rfd::FileDialog::new().pick_folder() {
                self.p.thu_muc_excel = p.display().to_string();
            }
        }
        if let Some(i) = bo {
            self.p.sheet.remove(i);
        }
    }
}

/// Ô sửa giới hạn gọi của 1 mô hình trong profile, mỗi thông số một dòng (nhãn trái · ô số · đơn vị ngắn).
/// `tu_tinh`: Gemini gửi luôn — song song tự tính được. `lo`: gửi theo lô — Google tự xử lý nhịp / luồng / chờ (làm mờ).
pub fn o_gioi_han(ui: &mut egui::Ui, g: &mut GioiHan, tu_tinh: bool, lo: bool) {
    let so = |ui: &mut egui::Ui, v: &mut u32, (a, b): (u32, u32), ten: &str| {
        let r = ui.add_sized(egui::vec2(72.0, 26.0), egui::DragValue::new(v).range(a..=b).speed(1.0));
        hd::dat_ten(&r, ten);
    };
    let nhan = |ui: &mut egui::Ui, s: &str| {
        ui.label(RichText::new(s).font(rh::chu(13.0)).color(rh::CHU));
    };
    let don_vi = |ui: &mut egui::Ui, s: &str| {
        ui.label(RichText::new(s).font(rh::chu(12.5)).color(rh::CHU_PHU));
    };
    let tat_lo = "Gửi theo lô: Google tự xử lý";
    egui::Grid::new(ui.next_auto_id()).num_columns(2).min_col_width(110.0).spacing([12.0, 8.0]).show(ui, |ui| {
        nhan(ui, "Yêu cầu / phút");
        ui.add_enabled_ui(!lo, |ui| {
            ui.horizontal(|ui| {
                so(ui, &mut g.yeu_cau_phut, YEU_CAU_PHUT_KHOANG, "Yêu cầu / phút");
                don_vi(ui, "0 = không giới hạn");
            });
        })
        .response
        .on_disabled_hover_text(tat_lo);
        ui.end_row();
        nhan(ui, "Song song");
        ui.add_enabled_ui(!lo, |ui| {
            ui.horizontal(|ui| {
                if tu_tinh {
                    let mut tu = g.song_song.is_none();
                    if ui.checkbox(&mut tu, "Tự tính").changed() {
                        g.song_song = if tu { None } else { Some(8) };
                    }
                }
                match &mut g.song_song {
                    Some(s) => so(ui, s, SONG_SONG_KHOANG, "Song song"),
                    None => don_vi(ui, &format!("~{} luồng", g.song_song_chay())),
                }
            });
        })
        .response
        .on_disabled_hover_text(tat_lo);
        ui.end_row();
        nhan(ui, "Chờ tối đa");
        ui.add_enabled_ui(!lo, |ui| {
            ui.horizontal(|ui| {
                so(ui, &mut g.cho_s, CHO_KHOANG, "Chờ tối đa (giây)");
                don_vi(ui, "giây");
            });
        })
        .response
        .on_disabled_hover_text(tat_lo);
        ui.end_row();
        nhan(ui, "Token tối đa");
        so(ui, &mut g.max_tokens, TOKEN_KHOANG, "Token tối đa");
        ui.end_row();
    });
}

