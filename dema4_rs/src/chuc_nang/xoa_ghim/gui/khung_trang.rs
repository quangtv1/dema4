//! Khung giữa màn Xóa ghim (như prototype): hàng tiêu đề **Gốc** (phủ cả cột trang thu nhỏ; ◂ ▸ đổi file, luôn hiện,
//! tooltip ngay) | **Đích** (› thu gọn), cân giữa; bên dưới cột **trang thu nhỏ** (chỉ khi đã mở file / thư mục) +
//! khung xem Gốc và Đích **rộng bằng nhau**, mỗi khung 1 vùng cuộn, cuộn đồng bộ. Thanh đáy: đếm vùng, chuyển trang,
//! kiểu xem, vừa ngang / vừa cao, tỉ lệ, − +, nút **Xóa ghim (n)**.
//!
//! Chỉ trang đang thấy mới xin ảnh; ảnh Đích làm lại khi vùng / tuỳ chọn đổi (mã cấu hình khác), trong lúc chờ vẫn
//! hiện ảnh cũ. Giữ texture vài trang quanh trang đang xem.
//!
//! Ô mỗi trang theo khổ **đã xoay 90°**. Gốc vẽ ảnh chưa xoay qua `BienHinh` (xoay + nghiêng + thu ở GPU); Đích là
//! ảnh ra thật từ lõi xuất, cùng tỉ lệ với Gốc: trang cắt nằm đúng chỗ trong khổ gốc (viền đứt mờ + nhãn khổ).

use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, Rect, Sense, Shape, Stroke, StrokeKind};

use super::bien_hinh::{diem_ra_mm, kho_xoay, phan_bi_cat, BienHinh};
use super::luoi_trang::MucBam;
use super::luoi_trang::{khoa, ve_nut_to};
use super::sua_vung::CongCu;
use super::thiet_ke as tk;
use super::widget::{self, font};
use super::xem_truoc::YeuCau;
use super::{icon_svg, Keo, ManXoaGhim, TyLe};
use crate::chuc_nang::xoa_ghim::loi::bien_doi::kho_ra;
use crate::chuc_nang::xoa_ghim::loi::khung_giu::{noi_dung_bi_cat, MM_MOI_DIEM};
use crate::chuc_nang::xoa_ghim::loi::thao_tac::{giai_trang, BienDoiTrang, ThaoTac};
use crate::chuc_nang::xoa_ghim::loi::vung::Vung;

const GIU_QUANH: u32 = 4;
/// Ảnh nhỏ (`.thumb`): viền thường, vòng ngoài khi trang đang xem cũng đang chọn, chữ số trang.
const VIEN_ANH_NHO: Color32 = Color32::from_rgb(0xCF, 0xD3, 0xD8);
const VONG_ANH_NHO: Color32 = Color32::from_rgb(0xBF, 0xDB, 0xFE);
/// Màu huy hiệu trang thu nhỏ (prototype `MAU_TT`, trang trắng `#6b7280`).
const HH_XOAY: Color32 = Color32::from_rgb(0xF5, 0x9E, 0x0B);
const HH_NGHIENG: Color32 = Color32::from_rgb(0x7C, 0x3A, 0xED);
const HH_CAT: Color32 = Color32::from_rgb(0x16, 0xA3, 0x4A);
const HH_RIENG: Color32 = Color32::from_rgb(0x25, 0x63, 0xEB);
/// Viền / biểu tượng cảnh báo khung cắt mất nội dung.
pub(super) const HH_CAT_MAT: Color32 = Color32::from_rgb(0xDC, 0x26, 0x26);
const CHU_SO_ANH_NHO: Color32 = Color32::from_rgb(0x66, 0x66, 0x66);
/// Hàng "Trang thu nhỏ" (gồm vạch dưới): prototype khai 28 nhưng cột co lại còn 17 khi danh sách trang dài.
const CAO_TD_ANH_NHO: f32 = 17.0;
const CAC_PHONG: [u16; 6] = [25, 50, 75, 100, 125, 150];
const PHONG_MIN: f32 = 0.2;
const PHONG_MAX: f32 = 1.5;
/// Kéo thanh nghiêng: chờ chừng này sau lần đổi cuối mới xin lại ảnh Đích (Gốc quay ngay ở GPU).
const CHO_DICH_KHI_KEO: Duration = Duration::from_millis(150);
/// Tính tóm tắt "Chạy" tốn hơn chừng này thì chỉ tính lại sau `NGHI_TOM_TAT`.
const TOM_TAT_NANG: Duration = Duration::from_millis(8);
const NGHI_TOM_TAT: Duration = Duration::from_millis(250);

/// Bố cục trang trong 1 khung xem: (trang, đỉnh y, cỡ màn hình).
type BoCuc = Vec<(u32, f32, egui::Vec2)>;

/// Khoảng cách dọc từ `y` tới trang (0 khi nằm trong trang).
fn khoang(y: f32, &(_, y0, co): &(u32, f32, egui::Vec2)) -> f32 {
    if y < y0 {
        y0 - y
    } else {
        (y - y0 - co.y).max(0.0)
    }
}

impl ManXoaGhim {
    // ---------------- Thanh đáy ----------------

    pub(super) fn thanh_duoi(&mut self, ui: &mut egui::Ui) {
        // Như prototype: [dòng trạng thái ≤ 600 px] <giãn> [nhóm chuyển trang / kiểu xem / tỉ lệ] <giãn> [Thực hiện];
        // các mục cách nhau 6 px, nhóm giữa nằm giữa khoảng trống còn lại
        let o = ui.max_rect();
        let mut phai = ui.new_child(egui::UiBuilder::new().max_rect(o).layout(egui::Layout::right_to_left(egui::Align::Center)));
        self.nut_chay(&mut phai);
        let x_chay = phai.min_rect().left();
        // Bề rộng nhóm giữa đo ở khung trước
        let id = ui.scope_id().with("xg_nhom_giua");
        let rong = ui.data(|d| d.get_temp::<f32>(id)).unwrap_or(500.0);
        let rong_tt = (x_chay - KHE_DAY - rong - KHE_DAY - o.left()).clamp(0.0, RONG_TRANG_THAI);
        let x_tt = o.left() + rong_tt;
        let x0 = ((x_tt + KHE_DAY + x_chay - KHE_DAY - rong) / 2.0).max(x_tt + KHE_DAY);
        let chu = self.chu_trang_thai();
        if !chu.is_empty() && rong_tt > 20.0 {
            let mut job = dong_trang_thai(&chu);
            let so_chon = self.chon_trang.so_luong(self.trang, self.kho_trang.len() as u32);
            if so_chon > 1 {
                them_chu(&mut job, " · ", false, MAU_TT);
                them_chu(&mut job, &so_chon.to_string(), true, tk::XANH);
                them_chu(&mut job, " trang chọn", false, tk::XANH);
            }
            job.wrap = egui::text::TextWrapping::truncate_at_width(rong_tt);
            let o_trai = Rect::from_min_max(o.min, egui::pos2(x_tt, o.max.y));
            let mut trai = ui.new_child(egui::UiBuilder::new().max_rect(o_trai).layout(egui::Layout::left_to_right(egui::Align::Center)));
            trai.add(egui::Label::new(job).selectable(false)).on_hover_text(&chu);
        }
        let mut giua = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_max(egui::pos2(x0, o.top()), o.max)).layout(egui::Layout::left_to_right(egui::Align::Center)));
        giua.spacing_mut().item_spacing.x = KHE_DAY;
        giua.spacing_mut().interact_size.y = CAO_NUT_DAY;
        kieu_o_chon(&mut giua);
        let co = !self.kho_trang.is_empty();
        let n = self.so_trang_xem();
        if nut_day(&mut giua, "chev_trai", (8.0, 8.0), self.trang > 0, false, "Trang trước").on_hover_text("Trang trước (← ↑ PageUp)").clicked() {
            self.sang_trang(self.trang.saturating_sub(1));
        }
        if nut_day(&mut giua, "chev_phai", (8.0, 8.0), self.trang + 1 < n, false, "Trang sau").on_hover_text("Trang sau (→ ↓ PageDown)").clicked() {
            self.sang_trang(self.trang + 1);
        }
        giua.add_space(6.0);
        if let Some(so) = o_so_trang(&mut giua, self.trang + 1, n, co) {
            self.sang_trang(so - 1);
        }
        giua.label(egui::RichText::new(format!("/ {n}")).font(font(tk::CHU_CO)).color(tk::CHU_PHU));
        giua.add_space(10.0);
        let tung = self.cfg.tung_trang;
        giua.add_enabled_ui(co, |ui| {
            egui::ComboBox::from_id_salt("xg_kieu_xem")
                .icon(widget::mui_ten)
                .width(108.0)
                .selected_text(egui::RichText::new(if tung { "Từng trang" } else { "Liên tiếp" }).font(font(tk::CHU_CO)))
                .show_ui(ui, |ui| {
                    if ui.selectable_label(!tung, egui::RichText::new("Liên tiếp").font(font(tk::CHU_CO))).clicked() && tung {
                        self.doi_cfg(|c| c.tung_trang = false);
                        self.cuon_toi = Some(self.trang);
                    }
                    if ui.selectable_label(tung, egui::RichText::new("Từng trang").font(font(tk::CHU_CO))).clicked() && !tung {
                        self.doi_cfg(|c| c.tung_trang = true);
                    }
                })
                .response
                .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, "Kiểu xem"));
        });
        giua.add_space(6.0);
        if nut_day(&mut giua, "vua_ngang", (16.0, 12.0), co, co && self.ty_le == TyLe::VuaNgang, "Vừa bề ngang").on_hover_text("Vừa bề ngang khung (=)").clicked() {
            self.ty_le = TyLe::VuaNgang;
            self.cuon_toi = Some(self.trang);
        }
        if nut_day(&mut giua, "vua_cao", (12.0, 16.0), co, co && self.ty_le == TyLe::VuaCao, "Vừa chiều cao").on_hover_text("Vừa chiều cao khung").clicked() {
            self.ty_le = TyLe::VuaCao;
            self.cuon_toi = Some(self.trang);
        }
        giua.add_space(10.0);
        let hien = (self.ty_le_cuoi * 100.0).round() as u16;
        giua.add_enabled_ui(co, |ui| {
            egui::ComboBox::from_id_salt("xg_phong")
                .icon(widget::mui_ten)
                .width(84.0)
                .selected_text(egui::RichText::new(format!("{hien}%")).font(font(tk::CHU_CO)))
                .show_ui(ui, |ui| {
                    for p in CAC_PHONG {
                        if ui.selectable_label(p == hien && matches!(self.ty_le, TyLe::CoDinh(_)), egui::RichText::new(format!("{p}%")).font(font(tk::CHU_CO))).clicked() {
                            self.ty_le = TyLe::CoDinh(p as f32 / 100.0);
                            self.cuon_toi = Some(self.trang);
                        }
                    }
                })
                .response
                .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, "Tỉ lệ"));
        });
        if nut_day_chu(&mut giua, "−", co, "Thu nhỏ").on_hover_text("Thu nhỏ (−)").clicked() {
            self.phong(-10.0);
        }
        if nut_day_chu(&mut giua, "+", co, "Phóng to").on_hover_text("Phóng to (+) · Ctrl + cuộn chuột").clicked() {
            self.phong(10.0);
        }
        let do_duoc = giua.min_rect().width();
        if (do_duoc - rong).abs() > 0.5 {
            ui.data_mut(|d| d.insert_temp(id, do_duoc));
            ui.ctx().request_repaint();
        }
    }

    /// Dòng trạng thái 1 hàng của trang đang xem (xem `chu_trang_thai`); trống khi chưa mở file.
    pub(super) fn chu_trang_thai(&mut self) -> String {
        if self.thu_muc.is_none() || self.kho_trang.is_empty() {
            return String::new();
        }
        let t = self.trang.min(self.kho_trang.len() as u32 - 1);
        let bd = self.bd_hien.get(t as usize).copied().unwrap_or_else(|| self.bo.bien_doi(t));
        let (rong, cao) = kho_ra(self.kho_trang[t as usize], &bd);
        let tom_tat = self.tom_tat_chay();
        let mut chu = chu_trang_thai(t + 1, &bd, (diem_ra_mm(rong), diem_ra_mm(cao)), self.bo.dem(), tom_tat);
        let bo = self.so_trang_bo();
        if bo > 0 {
            chu += &format!(" · {} trang trắng bỏ", bo);
        }
        if self.bo.da_ghi_de {
            return format!("{chu} | {}", super::DA_GHI_DE_THONG_BAO);
        }
        chu
    }

    /// Số trang xoay / nghiêng / cắt khi chạy, tính trên các file đã tick (file đang xem lấy bản đang sửa). Tính lại
    /// khi dữ liệu đổi; nếu 1 lần tính tốn hơn `TOM_TAT_NANG` (nhiều file) thì cách `NGHI_TOM_TAT` mới tính lại.
    fn tom_tat_chay(&mut self) -> (usize, usize, usize) {
        let tick = self.chon_chay.iter().enumerate().fold(0u64, |h, (i, &c)| if c { h.wrapping_mul(31).wrapping_add(i as u64 + 1) } else { h });
        let khoa = (self.bo.tm.luc, self.bo.vf.luc, self.bo.id_file, self.chon, tick, self.tinh_trang.len(), self.thong_tin.iter().filter(|t| t.is_some()).count(), self.kho_trang.len());
        if let Some(c) = &self.tom_tat {
            if c.khoa == khoa {
                return c.kq;
            }
            if c.mat > TOM_TAT_NANG && c.luc.elapsed() < NGHI_TOM_TAT {
                return c.kq;
            }
        }
        let bat_dau = Instant::now();
        let mut kq = (0, 0, 0);
        for i in (0..self.ds.len()).filter(|&i| self.chon_chay.get(i).copied().unwrap_or(false)) {
            let (so_trang, vung_rieng, tt_rieng): (u32, &[Vung], &[ThaoTac]) = if i == self.chon {
                (if self.kho_trang.is_empty() { self.thong_tin.get(i).and_then(|t| t.as_ref()).map_or(0, |t| t.so_trang) } else { self.kho_trang.len() as u32 }, &self.bo.vf.vung, &self.bo.vf.thao_tac)
            } else {
                let Some(tt) = self.thong_tin.get(i).and_then(|t| t.as_ref()) else { continue };
                match self.tinh_trang.get(i) {
                    Some(t) => (tt.so_trang, &t.vung_rieng, &t.thao_tac),
                    None => (tt.so_trang, &[], &[]),
                }
            };
            let (x, n, c) = dem_thao_tac(&self.bo.tm.vung, vung_rieng, &self.bo.tm.thao_tac, tt_rieng, so_trang);
            (kq.0, kq.1, kq.2) = (kq.0 + x, kq.1 + n, kq.2 + c);
        }
        self.tom_tat = Some(super::TomTat { khoa, kq, mat: bat_dau.elapsed(), luc: Instant::now() });
        kq
    }

    // ---------------- Khung giữa ----------------

    pub(super) fn khung_trang(&mut self, ui: &mut egui::Ui) {
        let tong = ui.available_rect_before_wrap();
        let nho = self.rong_nho();
        let co_dich = self.cfg.khung_dich;
        let x = if co_dich { ((tong.width() - tk::RONG_RANH - nho) / 2.0).max(40.0) } else { (tong.width() - nho).max(40.0) };
        let cao_td = tk::CAO_TIEU_DE_KHUNG;
        // Hàng tiêu đề
        let o_td_goc = Rect::from_min_size(tong.min, egui::vec2(nho + x, cao_td));
        let o_td_dich = Rect::from_min_max(egui::pos2(o_td_goc.right() + tk::RONG_RANH, tong.top()), egui::pos2(tong.right(), tong.top() + cao_td));
        // Bộ lọc Nghi: tiêu đề + lưới thay cả Gốc | Đích
        let nghi = self.thu_muc.is_some() && self.loc_nhan.dang_luoi();
        if nghi {
            self.tieu_de_nghi(ui, Rect::from_min_max(tong.min, egui::pos2(tong.right(), tong.top() + cao_td)));
        } else {
            self.tieu_de_goc(ui, o_td_goc, !co_dich);
            if co_dich {
                self.tieu_de_dich(ui, o_td_dich);
            }
        }
        // Thân
        let than = Rect::from_min_max(egui::pos2(tong.left(), tong.top() + cao_td), tong.max);
        let p = ui.painter().clone();
        p.rect_filled(than, 0.0, tk::NEN_XEM);
        let o_nho = Rect::from_min_size(than.min, egui::vec2(nho, than.height()));
        let o_goc = Rect::from_min_size(egui::pos2(than.left() + nho, than.top()), egui::vec2(x, than.height()));
        let o_dich = Rect::from_min_max(egui::pos2(o_goc.right() + tk::RONG_RANH, than.top()), than.max);
        if co_dich && !nghi {
            let ranh = Rect::from_min_max(egui::pos2(o_goc.right(), tong.top()), egui::pos2(o_dich.left(), tong.bottom()));
            p.rect_filled(ranh, 0.0, tk::NEN_RANH);
            p.vline(ranh.left() + 0.5, ranh.y_range(), Stroke::new(1.0, tk::VIEN_NHAT));
            p.vline(ranh.right() - 0.5, ranh.y_range(), Stroke::new(1.0, tk::VIEN_NHAT));
        }
        ui.allocate_rect(tong, Sense::hover());
        if self.thu_muc.is_none() {
            self.man_trong(ui, o_goc, than);
            return;
        }
        if nghi {
            self.khung_luoi(ui, than);
            return;
        }
        // Biến đổi từng trang 1 lần mỗi khung hình: bố cục, cột thu nhỏ, Gốc, Đích và vùng cùng dùng
        self.xin_nghieng_tu_dong();
        self.bo.dat_kho_trang(&self.kho_trang);
        self.bd_hien = (0..self.kho_trang.len() as u32).map(|t| self.bo.bien_doi_voi(t, self.nghieng_tu_cua(t))).collect();
        self.ap_kho_cat();
        if nho > 0.0 {
            self.cot_anh_nho(ui, o_nho);
        }
        if self.ds.is_empty() || self.kho_trang.is_empty() {
            let chu = self.loi.clone();
            let mut con = ui.new_child(egui::UiBuilder::new().max_rect(o_goc));
            con.centered_and_justified(|ui| match chu {
                Some(e) => {
                    ui.label(egui::RichText::new(e).font(font(tk::CHU_CO)).color(tk::DO_NUT));
                }
                None => {
                    ui.spinner();
                }
            });
            return;
        }
        // Ctrl + cuộn chuột trên khung xem: phóng
        let vung_xem = Rect::from_min_max(o_goc.min, if co_dich { o_dich.max } else { o_goc.max });
        if ui.rect_contains_pointer(vung_xem) {
            let z = ui.ctx().input(|i| i.zoom_delta());
            if z != 1.0 {
                self.ty_le = TyLe::CoDinh((self.ty_le_cuoi * z).clamp(PHONG_MIN, PHONG_MAX));
            }
        }
        let n_trang = self.kho_trang.len() as u32;
        let rong_max = (0..n_trang).map(|t| self.kho_hien(t).0).fold(1.0, f32::max);
        // Vừa ngang / vừa cao: **mỗi trang một tỉ lệ** cho vừa khung (file trộn dọc / ngang: trang nào cũng đúng bề
        // ngang khung) → cuộn qua trang khác khổ không đổi phóng, vừa ngang không còn cuộn ngang
        let cao_vua = o_goc.height() - tk::DEM_TREN_TRANG - tk::DEM_DUOI_TRANG;
        let ty_trang = |(w, h): (f32, f32)| {
            match self.ty_le {
                TyLe::VuaNgang => (x - tk::LE_VUA) / w.max(1.0),
                TyLe::VuaCao => cao_vua / h.max(1.0),
                TyLe::CoDinh(v) => v,
            }
            .max(0.05)
        };
        let ty = ty_trang(if self.trang < n_trang { self.kho_hien(self.trang) } else { (rong_max, 1.0) });
        // Bố cục chỉ đổi khi đổi chế độ / tỉ lệ cố định / cỡ khung — không phải khi cuộn sang trang khác khổ.
        // Đổi bố cục: trục giữa khung trùng trục giữa trang; chiều dọc giữ điểm đang ở giữa khung
        let khoa = match self.ty_le {
            TyLe::VuaNgang => (0, x),
            TyLe::VuaCao => (1, cao_vua),
            TyLe::CoDinh(v) => (2, v),
        };
        // Xoay 90° đổi khổ ô của trang → bố cục dọc đổi: neo lại điểm đang ở giữa khung như khi đổi tỉ lệ
        let chu_ky_xoay: Vec<bool> = self.bd_hien.iter().map(|b| b.xoay % 180 != 0).collect();
        let doi_xoay = !self.chu_ky_xoay.is_empty() && self.chu_ky_xoay.len() == chu_ky_xoay.len() && self.chu_ky_xoay != chu_ky_xoay;
        self.chu_ky_xoay = chu_ky_xoay;
        let doi_ty = doi_xoay || self.khoa_bo_cuc.is_some_and(|k| k.0 != khoa.0 || (k.1 - khoa.1).abs() > 1e-4);
        self.khoa_bo_cuc = Some(khoa);
        self.ty_le_cuoi = ty;
        let cac: Vec<u32> = if self.cfg.tung_trang { vec![self.trang.min(n_trang - 1)] } else { (0..n_trang).collect() };
        let mut bo_cuc: BoCuc = Vec::with_capacity(cac.len());
        let mut y = tk::DEM_TREN_TRANG;
        let mut rong_noi: f32 = 0.0;
        for &t in &cac {
            let (w, h) = self.kho_hien(t);
            let k = ty_trang((w, h));
            bo_cuc.push((t, y, egui::vec2(w * k, h * k)));
            rong_noi = rong_noi.max(w * k);
            y += h * k + tk::DEM_DUOI_TRANG.min(tk::KHE_TRANG + 12.0);
        }
        let noi = egui::vec2((rong_noi + tk::LE_VUA).max(x), y + tk::DEM_DUOI_TRANG);
        // Neo ngang: trục đứng trang đang xem ở trục giữa khung — giữ mỗi khung hình (kể cả khi ScrollArea còn kẹp
        // theo nội dung cũ) tới khi người dùng tự cuộn ngang; đổi tỉ lệ / đổi bề rộng khung (ẩn hiện Danh sách, Đích) neo lại
        let rong_xem = o_goc.width();
        if doi_ty || (rong_xem - self.rong_xem_cu).abs() > 0.5 {
            self.neo_ngang = true;
        }
        self.rong_xem_cu = rong_xem;
        if ui.rect_contains_pointer(vung_xem) && ui.input(|i| i.smooth_scroll_delta.x != 0.0) {
            self.neo_ngang = false;
        }
        // Neo dọc: điểm giữa khung = (trang, tỉ lệ theo chiều cao trang) đo trên bố cục cũ, đặt lại đúng chỗ đó trên
        // bố cục mới (khoảng cách giữa trang không co giãn theo tỉ lệ nên không nhân thẳng offset). Đang neo (phóng liên
        // tục) thì giữ điểm neo cũ, không đo lại từ offset có thể đã bị ScrollArea kẹp → không trôi.
        let cao_xem = o_goc.height();
        if doi_ty && self.cuon_toi.is_none() {
            let tam = self.cuon_goc.y + cao_xem / 2.0;
            let diem = self.neo_doc.map(|(t, f, _)| (t, f)).or_else(|| {
                self.bo_cuc_cu
                    .iter()
                    .min_by(|a, b| khoang(tam, a).total_cmp(&khoang(tam, b)))
                    .map(|&(t, y0, co)| (t, ((tam - y0) / co.y.max(1.0)).clamp(0.0, 1.0)))
            });
            self.neo_doc = diem.map(|(t, f)| (t, f, 4));
        }
        self.bo_cuc_cu = bo_cuc.clone();
        let x_neo = ((noi.x - rong_xem) / 2.0).max(0.0);
        // Ép cuộn: tới trang (chuyển trang / file) hoặc theo khung kia (cuộn đồng bộ)
        let toi = self.cuon_toi.take().and_then(|t| bo_cuc.iter().find(|(x, _, _)| *x == t).map(|(_, y0, _)| (y0 - tk::DEM_TREN_TRANG).max(0.0)));
        let ep = self.ep_cuon.take();
        let mut ep_goc = toi.map(|y| egui::vec2(self.cuon_goc.x, y)).or(ep.filter(|e| e.0).map(|e| e.1));
        let mut ep_dich = toi.map(|y| egui::vec2(self.cuon_dich.x, y)).or(ep.filter(|e| !e.0).map(|e| e.1));
        let neo_doc = self.neo_doc.take();
        if let Some((t, f, n)) = neo_doc {
            if n > 1 {
                self.neo_doc = Some((t, f, n - 1));
                ui.ctx().request_repaint();
            }
        }
        let y_neo = neo_doc.and_then(|(t, f, _)| bo_cuc.iter().find(|b| b.0 == t).map(|&(_, y0, co)| (y0 + f * co.y - cao_xem / 2.0).max(0.0)));
        for (ep, cu, y_neo) in [(&mut ep_goc, self.cuon_goc, y_neo), (&mut ep_dich, self.cuon_dich, y_neo)] {
            let mut v = ep.unwrap_or(cu);
            if let Some(y) = y_neo.filter(|_| toi.is_none()) {
                v.y = y;
            }
            if self.neo_ngang {
                v.x = x_neo;
            }
            if ep.is_some() || (v - cu).length() > 0.5 {
                *ep = Some(v);
            }
        }
        let (og, trang_tren) = self.khung_xem(ui, o_goc, true, &bo_cuc, noi, ep_goc);
        let od = if co_dich { self.khung_xem(ui, o_dich, false, &bo_cuc, noi, ep_dich).0 } else { og };
        // Kéo thanh cuộn ngang → bỏ neo (người dùng muốn tự xem lệch)
        if self.neo_ngang && ui.input(|i| i.pointer.any_down()) && ((ep_goc.is_none() && (og.x - self.cuon_goc.x).abs() > 0.5) || (co_dich && ep_dich.is_none() && (od.x - self.cuon_dich.x).abs() > 0.5)) {
            self.neo_ngang = false;
        }
        if self.cfg.cuon_cung && co_dich {
            if og != self.cuon_goc && ep_goc.is_none() {
                self.ep_cuon = Some((false, og));
            } else if od != self.cuon_dich && ep_dich.is_none() {
                self.ep_cuon = Some((true, od));
            }
            if self.ep_cuon.is_some() {
                ui.ctx().request_repaint();
            }
        }
        self.cuon_goc = og;
        self.cuon_dich = od;
        if !self.cfg.tung_trang {
            if let Some(t) = trang_tren {
                self.trang = t;
            }
        }
        // Bỏ texture trang ở xa trang đang xem (giới hạn bộ nhớ đồ hoạ)
        let giu = self.trang.saturating_sub(GIU_QUANH)..=self.trang + GIU_QUANH;
        self.anh.retain(|t, _| giu.contains(t));
    }

    /// 1 khung xem (Gốc hoặc Đích) ở `o`: vùng cuộn 2 chiều chứa các trang theo `bo_cuc`. Trả offset cuộn + trang
    /// đang ở trên cùng (chỉ khung Gốc tính).
    fn khung_xem(&mut self, ui: &mut egui::Ui, o: Rect, la_goc: bool, bo_cuc: &BoCuc, noi: egui::Vec2, ep: Option<egui::Vec2>) -> (egui::Vec2, Option<u32>) {
        let (ch, ma) = self.cau_hinh_xem();
        let ctx = ui.ctx().clone();
        let xin_anh = self.cho_dich_on_dinh(&ctx, ma);
        if la_goc {
            self.o_goc_man.clear();
        } else {
            self.o_dich_man.clear();
        }
        let mut trang_tren = None;
        // Trang mở hộp phóng to (bấm đúp tự nhận / nút ⤢) trong khung hình này
        let mut mo_to: Option<u32> = None;
        let mut con = ui.new_child(egui::UiBuilder::new().max_rect(o).layout(egui::Layout::top_down(egui::Align::Min)));
        con.set_clip_rect(o);
        let mut sa = egui::ScrollArea::both().id_salt(("xg_cuon", la_goc, self.the_he, self.cfg.tung_trang)).auto_shrink([false, false]);
        if let Some(e) = ep {
            sa = sa.scroll_offset(e);
        }
        let ra = sa.show(&mut con, |ui| {
            let (r, _) = ui.allocate_exact_size(noi, Sense::hover());
            let nhin = ui.clip_rect();
            let o_cua = |y0: f32, co: egui::Vec2| Rect::from_min_size(egui::pos2(r.left() + ((r.width() - co.x) / 2.0).max(tk::LE_VUA / 2.0), r.top() + y0), co);
            // Kéo bắt đầu ở nền xám ngoài trang (khung Gốc): vẽ vùng (− / +) hoặc quét chọn vẫn được — điểm đầu kéo về
            // điểm gần nhất trên mép trang gần nhất. Đăng ký trước các trang nên trên trang thì trang nhận chuột.
            if la_goc {
                let nen = ui.interact(nhin, ui.scope_id().with("xg_nen_keo"), Sense::drag());
                if nen.drag_started() {
                    if let Some(q) = ctx.input(|i| i.pointer.press_origin()) {
                        let gan = bo_cuc.iter().map(|&(t, y0, co)| (t, o_cua(y0, co))).min_by(|a, b| a.1.distance_sq_to_pos(q).total_cmp(&b.1.distance_sq_to_pos(q)));
                        if let Some((t, o)) = gan {
                            let dau = q.clamp(o.min, o.max);
                            let them = ctx.input(|i| i.modifiers.shift);
                            if self.ve.is_some() {
                                self.keo = Some(Keo::Moi { trang: t, dau });
                            } else if self.cong_cu == CongCu::XoaGhim {
                                self.keo = Some(Keo::Quet { trang: t, dau, them });
                            }
                        }
                    }
                }
                if self.ve.is_some() {
                    nen.on_hover_cursor(egui::CursorIcon::Crosshair);
                }
            }
            for &(t, y0, co) in bo_cuc {
                let o_trang = o_cua(y0, co);
                if la_goc && trang_tren.is_none() && o_trang.bottom() > nhin.top() + nhin.height() * 0.3 {
                    trang_tren = Some(t);
                }
                if !nhin.expand(co.y * 0.5).intersects(o_trang) {
                    continue;
                }
                let bd = self.bd_hien.get(t as usize).copied().unwrap_or_default();
                let bh = BienHinh::moi(o_trang, bd.xoay, bd.nghieng, true);
                if la_goc {
                    self.o_goc_man.push((t, o_trang));
                } else {
                    self.o_dich_man.push((t, o_trang));
                }
                // Mã riêng từng trang: đổi thao tác ở 1 trang chỉ vẽ lại ảnh Đích của trang đó
                let ma_t = ma_trang(&ch, t, &bd);
                let can = self.anh.get(&t).is_none_or(|a| a.ma != ma_t);
                if can && xin_anh && !self.cho_anh.contains(&(t, ma_t)) {
                    self.cho_anh.retain(|(x, _)| *x != t);
                    self.cho_anh.insert((t, ma_t));
                    self.xem.gui(YeuCau::Trang { the_he: self.the_he, trang: t, ma: ma_t, ch: ch.clone(), bd });
                }
                if la_goc {
                    self.ve_trang_goc(ui, t, &bh);
                } else {
                    self.ve_trang_dich(ui, t, &bh, &bd, ma_t);
                }
                ui.painter().text(egui::pos2(o_trang.center().x, o_trang.bottom() + 10.0), egui::Align2::CENTER_CENTER, format!("{}", t + 1), font(tk::CHU_NHO), tk::CHU_PHU);
                if la_goc && self.ve.is_none() {
                    // Bấm đúp trang Gốc (không đang vẽ vùng, không trên 1 vùng đã có): xem lớn
                    if ctx.input(|i| i.pointer.primary_pressed()) && ui.rect_contains_pointer(o_trang.intersect(nhin)) && !self.con_tro_tren_vung(&ctx, t, &bh) && self.loc_nghi.bam_dup.bam(&ctx, MucBam::Goc(khoa(self.chon, t))) {
                        mo_to = Some(t);
                    }
                } else if !la_goc && ctx.input(|i| i.pointer.primary_pressed()) && ui.rect_contains_pointer(o_trang.intersect(nhin)) && self.loc_nghi.bam_dup.bam(&ctx, MucBam::Dich(khoa(self.chon, t))) {
                    // Bấm đúp trang Đích: xem lớn ảnh Đích
                    mo_to = Some(t);
                }
                if la_goc {
                    self.vung_tren_trang(ui, t, &bh, &ctx);
                }
                if la_goc && self.ve.is_none() && ui.rect_contains_pointer(o_trang.intersect(nhin)) {
                    // ⤢ góc trên phải trang khi rê chuột (đăng ký sau lớp vùng nên nhận chuột trước)
                    let nut = Rect::from_center_size(o_trang.right_top() + egui::vec2(-16.0, 16.0), egui::vec2(22.0, 22.0));
                    let ph = ui.interact(nut, ui.scope_id().with(("xg_to_goc", t)), Sense::click());
                    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Xem lớn trang"));
                    ve_nut_to(ui.painter(), nut, ph.hovered());
                    if ph.on_hover_text("Xem lớn (Space · bấm đúp)").clicked() {
                        mo_to = Some(t);
                    }
                }
            }
        });
        if let Some(t) = mo_to {
            if la_goc {
                self.mo_phong_to_trang(t);
            } else {
                self.mo_phong_to_dich(t);
            }
        }
        (ra.state.clamped_offset(), trang_tren)
    }

    /// Con trỏ đang trên 1 vùng (xoá / bảo vệ) đã vẽ của công cụ Xóa ghim ở trang `t`: bấm ở đó là chọn / sửa vùng, không mở
    /// xem lớn.
    fn con_tro_tren_vung(&self, ctx: &egui::Context, t: u32, bh: &BienHinh) -> bool {
        if self.cong_cu != CongCu::XoaGhim {
            return false;
        }
        let (Some(a), Some(q)) = (self.anh.get(&t), ctx.input(|i| i.pointer.interact_pos())) else { return false };
        let f = bh.tu_man(q);
        let (w, h) = (a.co_anh.0 as f32, a.co_anh.1 as f32);
        self.tim_hien(t, ((f.x * w) as i64, (f.y * h) as i64), (a.co_anh.0 as i64, a.co_anh.1 as i64), a.dpi as f64).is_some()
    }

    /// Tự chỉnh nghiêng bật: xin đo góc nghiêng (luồng xem trước, cùng cách đo với lúc xuất) cho các trang quanh trang
    /// đang xem chưa có góc đo và không có nghiêng tay. Tắt thì bỏ các góc đã đo.
    pub(super) fn xin_nghieng_tu_dong(&mut self) {
        if !self.bo.tm.tuy_chon.tu_nghieng {
            self.nghieng_tu.clear();
            self.dang_do_nghieng.clear();
            return;
        }
        let n = self.kho_trang.len() as u32;
        if n == 0 {
            return;
        }
        for t in self.trang.saturating_sub(GIU_QUANH)..=(self.trang + GIU_QUANH).min(n - 1) {
            // Góc ngoài miền hợp lệ làm "góc tự động": còn nguyên ⇔ không có nghiêng tay áp cho trang
            let b = self.bo.bien_doi_voi(t, Some(i16::MAX));
            if b.nghieng != i16::MAX {
                continue;
            }
            let da_do = self.nghieng_tu.get(&t).is_some_and(|(x, _)| *x == b.xoay);
            if !da_do && self.dang_do_nghieng.insert((t, b.xoay)) {
                self.xem.gui(YeuCau::DoNghieng { the_he: self.the_he, trang: t, xoay: b.xoay, id: self.bo.id_file });
            }
        }
    }

    /// Góc nghiêng tự động đã đo của trang `t` (cho đúng góc xoay hiện tại); `None` khi tắt hoặc chưa đo.
    pub(super) fn nghieng_tu_cua(&self, t: u32) -> Option<i16> {
        if !self.bo.tm.tuy_chon.tu_nghieng {
            return None;
        }
        let (xoay, goc) = *self.nghieng_tu.get(&t)?;
        (xoay == self.bo.bien_doi(t).xoay).then_some(goc)
    }

    /// Khổ (điểm PDF) của trang `t` sau xoay 90° — khổ ô trang trên màn hình.
    pub(super) fn kho_hien(&self, t: u32) -> (f32, f32) {
        let (w, h) = self.kho_trang.get(t as usize).copied().unwrap_or((595.0, 842.0));
        kho_xoay(w, h, self.bd_hien.get(t as usize).map_or(0, |b| b.xoay))
    }

    /// `true` khi được xin ảnh trang. Đang kéo thanh nghiêng thì đợi mã cấu hình đứng yên `CHO_DICH_KHI_KEO` (Gốc quay
    /// ngay ở GPU, ảnh Đích chỉ làm khi dừng).
    fn cho_dich_on_dinh(&mut self, ctx: &egui::Context, ma: u64) -> bool {
        let luc = match self.ma_cuoi {
            Some((m, l)) if m == ma => l,
            _ => Instant::now(),
        };
        self.ma_cuoi = Some((ma, luc));
        if !self.nghieng_moi_keo {
            return true;
        }
        let con = CHO_DICH_KHI_KEO.saturating_sub(luc.elapsed());
        if con.is_zero() {
            return true;
        }
        ctx.request_repaint_after(con);
        false
    }

    /// Trang Gốc: ảnh chưa xoay vẽ thành 4 đỉnh (xoay 90° + nghiêng + thu theo `bh`), bóng và viền theo hình trang.
    fn ve_trang_goc(&self, ui: &egui::Ui, t: u32, bh: &BienHinh) {
        let p = ui.painter();
        let goc = bh.goc_trang();
        p.add(Shape::convex_polygon(goc.map(|q| q + egui::vec2(0.0, 2.0)).to_vec(), Color32::from_black_alpha(28), Stroke::NONE));
        p.add(Shape::convex_polygon(goc.to_vec(), tk::NEN_TRANG_GOC, Stroke::NONE));
        match self.anh.get(&t) {
            Some(a) => bh.ve_goc(p, a.goc.id()),
            None => {
                p.text(bh.o.center(), egui::Align2::CENTER_CENTER, "Đang vẽ trang…", font(tk::CHU_CO), tk::CHU_PHU);
            }
        }
        p.add(Shape::closed_line(goc.to_vec(), Stroke::new(1.0, tk::VIEN)));
    }

    /// Trang Đích = ảnh ra thật (đã xoay, nghiêng, cắt). Trang cắt: vẽ cùng tỉ lệ với Gốc, đặt đúng chỗ phần giữ trong
    /// khổ gốc, bao quanh bằng viền đứt mờ + nhãn "khổ gốc W×H".
    fn ve_trang_dich(&self, ui: &egui::Ui, t: u32, bh: &BienHinh, bd: &BienDoiTrang, ma: u64) {
        let p = ui.painter();
        let anh = self.anh.get(&t);
        let Some(kh) = bd.khung else {
            ve_anh_dich(p, bh.o, anh, ma);
            return;
        };
        let vf = bh.khung_man();
        let mo = Color32::from_rgba_unmultiplied(100, 116, 139, 115);
        p.rect_filled(vf, 0.0, Color32::from_rgba_unmultiplied(100, 116, 139, 10));
        p.extend(Shape::dashed_line(&[vf.left_top(), vf.right_top(), vf.right_bottom(), vf.left_bottom(), vf.left_top()], Stroke::new(1.0, mo), 4.0, 3.0));
        let (fw, fh) = self.kho_hien(t);
        p.text(vf.left_top() + egui::vec2(4.0, 3.0), egui::Align2::LEFT_TOP, format!("khổ gốc {}×{}", diem_ra_mm(fw), diem_ra_mm(fh)), font(10.0), Color32::from_rgba_unmultiplied(71, 85, 105, 190));
        let giu = Rect::from_min_size(vf.min + egui::vec2(kh.x as f32 * vf.width(), kh.y as f32 * vf.height()), egui::vec2(kh.rong as f32 * vf.width(), kh.cao as f32 * vf.height()));
        ve_anh_dich(p, giu, anh, ma);
    }

    /// Huy hiệu góc trên phải trang thu nhỏ (`.bdg`, như prototype): "B" xám (trang trắng sẽ bỏ), "⟳90" cam (xoay),
    /// "∠1,5" tím (nghiêng), icon crop xanh lá (cắt) — chữ trắng đậm 9,5 / cao 13, đệm 0 3, bo 2, cách 2; cột canh phải
    /// thò ra ngoài ảnh (right −12, top −5).
    fn huy_hieu_nho(&self, ui: &egui::Ui, anh_o: Rect, t: u32, bd: &BienDoiTrang) {
        let bo = self.tinh_trang.get(self.chon).is_some_and(|f| f.trang_trang.contains(&t));
        let mut ds: Vec<(Option<String>, Color32)> = Vec::new();
        if bo {
            ds.push((Some("B".into()), tk::HH_BO));
        }
        if bd.xoay != 0 {
            ds.push((Some(format!("⟳{}", bd.xoay)), HH_XOAY));
        }
        if bd.nghieng != 0 {
            ds.push((Some(format!("∠{}", dinh_dang_do(bd.nghieng))), HH_NGHIENG));
        }
        if bd.khung.is_some() {
            ds.push((None, HH_CAT));
        }
        // Crop: trang có khung giữ riêng; ⚠ khi khung khổ giấy lớn hơn trang nên đã bị kẹp
        let crop = self.cong_cu == CongCu::Crop;
        if crop && self.bo.co_giu_rieng(t) {
            ds.push((Some("riêng".into()), HH_RIENG));
        }
        let canh_bao = crop && bd.khung_kep;
        let cat_mat = self.cat_mat_noi_dung(t, bd);
        let p = ui.painter();
        let mut y = anh_o.top() - 5.0;
        for (chu, mau) in ds {
            let g = chu.map(|c| p.layout_no_wrap(c, widget::font_dam(9.5), Color32::WHITE));
            let rong = g.as_ref().map_or(11.0, |g| g.size().x) + 6.0;
            let r = Rect::from_min_size(egui::pos2(anh_o.right() + 12.0 - rong, y), egui::vec2(rong, 13.0));
            p.rect_filled(r, 2.0, mau);
            match g {
                Some(g) => p.galley(egui::pos2(r.left() + 3.0, r.center().y - g.size().y / 2.0), g, Color32::WHITE),
                // Icon crop Lucide 11 px nét 2,6 trắng, lệch xuống 1 px (`vertical-align:-1px`)
                None => icon_svg::ve(ui, Rect::from_min_size(egui::pos2(r.left() + 3.0, r.top() + 2.0), egui::vec2(11.0, 11.0)), "hh_cat", Some(Color32::WHITE)),
            }
            y += 13.0 + 2.0;
        }
        if canh_bao {
            let r = Rect::from_min_size(egui::pos2(anh_o.right() + 12.0 - 15.0, y), egui::vec2(15.0, 13.0));
            p.rect_filled(r, 2.0, Color32::WHITE);
            p.rect_stroke(r, 2.0, Stroke::new(1.0, HH_RIENG), StrokeKind::Inside);
            icon_svg::ve(ui, r.shrink(1.0), "canh_bao", None);
            y += 13.0 + 2.0;
        }
        // Khung cắt mất nội dung đã dò được: cùng dạng ⚠ nhưng đỏ
        if cat_mat {
            let r = Rect::from_min_size(egui::pos2(anh_o.right() + 12.0 - 15.0, y), egui::vec2(15.0, 13.0));
            p.rect_filled(r, 2.0, Color32::from_rgb(0xFE, 0xE2, 0xE2));
            p.rect_stroke(r, 2.0, Stroke::new(1.0, HH_CAT_MAT), StrokeKind::Inside);
            icon_svg::ve(ui, r.shrink(1.0), "canh_bao", Some(HH_CAT_MAT));
        }
    }

    /// Ở Crop: khung cắt của trang `t` có cắt mất phần nội dung đã dò (chỉ trang đã dò được nội dung; trang chưa có ảnh
    /// thì chưa biết nên không báo).
    pub(super) fn cat_mat_noi_dung(&self, t: u32, bd: &BienDoiTrang) -> bool {
        if self.cong_cu != CongCu::Crop {
            return false;
        }
        let (Some(khung), Some(nd)) = (bd.khung, self.anh.get(&t).and_then(|a| a.noi_dung)) else { return false };
        let (fw, fh) = self.kho_hien(t);
        noi_dung_bi_cat(nd, khung, (fw as f64 * MM_MOI_DIEM, fh as f64 * MM_MOI_DIEM))
    }

    /// Tiêu đề khung Gốc: bên trái chừa bề rộng cột trang thu nhỏ (chỗ tab lọc), rồi ◂ ▸; "Gốc: <đường dẫn đầy
    /// đủ>" cân giữa phần còn lại (chừa 70 px 2 bên); × tròn ở cuối đóng đầu vào (về màn đầu).
    /// `mo_dich` = khung Đích đang thu → nút ‹ bên phải mở lại.
    fn tieu_de_goc(&mut self, ui: &mut egui::Ui, o: Rect, mo_dich: bool) {
        let p = ui.painter();
        p.rect_filled(o, 0.0, tk::NEN_TIEU_DE_KHUNG);
        p.hline(o.x_range(), o.bottom() - 0.5, Stroke::new(1.0, tk::VIEN_KHUNG));
        let ten = self.ds.get(self.chon).map(|(n, _)| n.clone());
        let chu = format!("Gốc: {}", ten.as_ref().map_or(String::new(), |n| n.display().to_string()));
        let co_nut = self.thu_muc.is_some() && self.mot_file.is_none() && !self.ds.is_empty();
        // Tab lọc ở đầu trái, rộng đúng cột trang thu nhỏ (kể cả khi cột đang ẩn); ◂ ▸ ngay bên phải tab
        let rong_tab = if self.thu_muc.is_some() && !self.ds.is_empty() { tk::RONG_COT_NHO } else { 0.0 };
        self.tab_loc_xg(ui, Rect::from_min_size(o.min, egui::vec2(rong_tab, o.height())));
        // Chừa chỗ nhóm ◂ ▸ bên trái (cân đối 2 bên để chữ vẫn ở giữa khung)
        let rong_nhom = if co_nut { 6.0 + 2.0 * tk::RONG_NUT_VB + 4.0 + 10.0 } else { 0.0 };
        tieu_de_giua(ui, Rect::from_min_max(egui::pos2(o.left() + rong_tab, o.top()), o.max), &chu, rong_nhom.max(if mo_dich { 40.0 } else { 0.0 }));
        if co_nut {
            let goc = o.min + egui::vec2(rong_tab, 0.0);
            let mut con = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_max(goc + egui::vec2(6.0, 0.0), egui::pos2(goc.x + 6.0 + 2.0 * tk::RONG_NUT_VB + 12.0, o.bottom()))).layout(egui::Layout::left_to_right(egui::Align::Center)));
            con.spacing_mut().item_spacing.x = 4.0;
            let r = widget::nut_bt(&mut con, "chev_trai", (8.0, 8.0), tk::RONG_NUT_VB, tk::CAO_NUT_NHO, self.chon > 0, false, "Văn bản trước");
            widget::tooltip_ngay(&con, &r, "Văn bản trước  ( [ )");
            if r.clicked() && self.chon > 0 {
                self.chon_file(self.chon - 1);
            }
            let r = widget::nut_bt(&mut con, "chev_phai", (8.0, 8.0), tk::RONG_NUT_VB, tk::CAO_NUT_NHO, self.chon + 1 < self.ds.len(), false, "Văn bản sau");
            widget::tooltip_ngay(&con, &r, "Văn bản sau  ( ] )");
            if r.clicked() {
                self.chon_file(self.chon + 1);
            }
        }
        let mut le_phai = o.right() - 6.0;
        if mo_dich {
            if nut_khung(ui, egui::pos2(le_phai, o.center().y), true, "Mở khung Đích").clicked() {
                self.doi_cfg(|c| c.khung_dich = true);
            }
            le_phai -= 22.0 + 6.0;
        }
        // Nút ⓧ như ô đường dẫn ở các màn khác
        if self.thu_muc.is_some() && crate::giao_dien::widget::nut_xoa_tai(ui, egui::pos2(le_phai - 10.0, o.center().y), "Đóng thư mục đang mở") {
            self.dong();
        }
    }

    fn tieu_de_dich(&mut self, ui: &mut egui::Ui, o: Rect) {
        let p = ui.painter();
        p.rect_filled(o, 0.0, tk::NEN_TIEU_DE_KHUNG);
        p.hline(o.x_range(), o.bottom() - 0.5, Stroke::new(1.0, tk::VIEN_KHUNG));
        let ra = self.ds.get(self.chon).map(|(_, d)| d.clone()).filter(|_| self.thu_muc.is_some());
        let chu = format!("Đích: {}", ra.as_ref().map_or(String::new(), |d| d.display().to_string()));
        tieu_de_giua(ui, o, &chu, 40.0);
        if nut_khung(ui, egui::pos2(o.right() - 6.0, o.center().y), false, "Thu gọn khung Đích").clicked() {
            self.doi_cfg(|c| c.khung_dich = false);
        }
    }

    /// Cột trang thu nhỏ 150 px: ảnh nhỏ như Đích (đã xoay / nghiêng / cắt) + số trang + huy hiệu xoay · nghiêng · cắt
    /// (thao tác chung mờ hơn riêng); trang đang xem viền xanh, số nền xanh, trang chọn có ✓. Bấm → sang trang.
    fn cot_anh_nho(&mut self, ui: &mut egui::Ui, o: Rect) {
        let p = ui.painter();
        p.rect_filled(o, 0.0, tk::NEN_DAY);
        p.vline(o.right() - 0.5, o.y_range(), Stroke::new(1.0, tk::VIEN_KHUNG));
        let rong = tk::ANH_NHO.0;
        let mut bam = None;
        let mut mo_to: Option<u32> = None;
        let o_td = Rect::from_min_size(o.min, egui::vec2(o.width() - 1.0, CAO_TD_ANH_NHO));
        p.hline(o_td.x_range(), o_td.bottom() - 0.5, Stroke::new(1.0, Color32::from_rgb(0xEC, 0xEE, 0xF1)));
        p.text(egui::pos2(o_td.left() + 10.0, o_td.center().y), egui::Align2::LEFT_CENTER, "Trang thu nhỏ", font(tk::CHU_CO), tk::CHU);
        let o = Rect::from_min_max(egui::pos2(o.left(), o_td.bottom()), o.max);
        let mut con = ui.new_child(egui::UiBuilder::new().max_rect(o.with_max_x(o.right() - 1.0)));
        con.set_clip_rect(o);
        egui::ScrollArea::vertical().id_salt(("xg_nho_cuon", self.the_he)).auto_shrink([false, false]).show(&mut con, |ui| {
            for t in 0..self.kho_trang.len() as u32 {
                let bd = self.bd_hien.get(t as usize).copied().unwrap_or_default();
                // Khổ ra của trang (xoay rồi cắt) quyết định tỉ lệ ô; ô cao quá thì thu bề ngang theo
                let (fw, fh) = self.kho_hien(t);
                // Crop: ô là cả trang gốc, khung giữ vẽ đè lên (đổi theo khung từng khung hình); Xóa ghim: ô là trang sau cắt
                let crop = self.cong_cu == CongCu::Crop;
                let khung_nho = if crop { None } else { bd.khung };
                let (rw, rh) = khung_nho.map_or((fw, fh), |k| (fw * k.rong as f32, fh * k.cao as f32));
                let ty_cao = rh / rw.max(1.0);
                // Như prototype: đệm trên 12, các ô cách 14; ô = ảnh + 5 + số trang 14
                ui.add_space(if t == 0 { 12.0 } else { 14.0 });
                let cao = (rong * ty_cao).min(tk::ANH_NHO.1 * 1.6);
                let rong_o = (cao / ty_cao.max(1e-3)).min(rong);
                let (oo, ph) = ui.allocate_exact_size(egui::vec2(ui.available_width(), cao + 5.0 + 14.0), Sense::click());
                let anh_o = Rect::from_min_size(egui::pos2(oo.center().x - rong_o / 2.0, oo.top()), egui::vec2(rong_o, cao));
                if ui.is_rect_visible(oo) {
                    let p = ui.painter();
                    p.rect_filled(anh_o, 0.0, Color32::WHITE);
                    match self.anh_nho.get(&t) {
                        Some(tex) => {
                            // Trang đầy đủ (xoay 90° + nghiêng) vẽ sao cho phần giữ của khung cắt vừa khít ô
                            let (kx, ky, kr, kc) = khung_nho.map_or((0.0, 0.0, 1.0, 1.0), |k| (k.x as f32, k.y as f32, k.rong as f32, k.cao as f32));
                            let (ow, oh) = (anh_o.width() / kr, anh_o.height() / kc);
                            let trang_day = Rect::from_min_size(anh_o.min - egui::vec2(kx * ow, ky * oh), egui::vec2(ow, oh));
                            BienHinh::moi(trang_day, bd.xoay, bd.nghieng, false).ve_goc(&p.with_clip_rect(anh_o.intersect(p.clip_rect())), tex.id());
                        }
                        None if self.cho_nho.insert(t) => self.xem.gui(YeuCau::AnhNho { the_he: self.the_he, trang: t }),
                        None => {}
                    }
                    let dang = t == self.trang;
                    // Như prototype: viền 1 px #CFD3D8; trang đang xem hoặc đang chọn (chọn nhiều) viền 2 px #2563EB;
                    // vừa đang xem vừa đang chọn thêm vòng ngoài #BFDBFE tới 5 px
                    let chon = self.chon_trang.co(t) && self.chon_trang.nhieu();
                    if dang && chon {
                        p.rect_stroke(anh_o.expand(2.0), 0.0, Stroke::new(3.0, VONG_ANH_NHO), StrokeKind::Outside);
                    }
                    if let (true, Some(k)) = (crop, bd.khung) {
                        // Khung giữ hiện tại của trang trên cả trang gốc: ngoài khung làm tối, viền khung đỏ như trang Gốc
                        let giu = Rect::from_min_size(anh_o.min + egui::vec2(k.x as f32 * anh_o.width(), k.y as f32 * anh_o.height()), egui::vec2(k.rong as f32 * anh_o.width(), k.cao as f32 * anh_o.height()));
                        for r in phan_bi_cat(anh_o, giu) {
                            p.rect_filled(r, 0.0, Color32::from_black_alpha(90));
                        }
                        p.rect_stroke(giu, 0.0, Stroke::new(1.0, HH_CAT_MAT), StrokeKind::Inside);
                    }
                    let vien = if dang || chon { Stroke::new(2.0, tk::XANH) } else { Stroke::new(1.0, VIEN_ANH_NHO) };
                    p.rect_stroke(anh_o, 0.0, vien, StrokeKind::Outside);
                    self.huy_hieu_nho(ui, anh_o, t, &bd);
                    if chon {
                        // ✓ tròn 15 px thò ra ngoài góc trên trái (left / top −6)
                        ve_dau_chon(ui.painter(), anh_o.left_top() + egui::vec2(1.5, 1.5));
                    }
                    let p = ui.painter();
                    // Số trang 11 px #666 cách ảnh 5; đang xem: nền #2563EB chữ trắng, đệm 0 6, bo 2
                    let g = p.layout_no_wrap(format!("{}", t + 1), font(11.0), if dang { Color32::WHITE } else { CHU_SO_ANH_NHO });
                    let o_so = Rect::from_center_size(egui::pos2(oo.center().x, anh_o.bottom() + 5.0 + 7.0), egui::vec2(g.size().x + 12.0, 14.0));
                    if dang {
                        p.rect_filled(o_so, 2.0, tk::XANH);
                    }
                    p.galley(o_so.center() - g.size() / 2.0, g, CHU_SO_ANH_NHO);
                }
                ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Trang thu nhỏ {}", t + 1)));
                let ph = if self.cat_mat_noi_dung(t, &bd) { ph.on_hover_text("Khung cắt mất nội dung") } else { ph };
                if ph.hovered() && ui.input(|i| i.pointer.primary_pressed()) && self.loc_nghi.bam_dup.bam(ui.ctx(), MucBam::Nho(khoa(self.chon, t))) {
                    mo_to = Some(t);
                }
                if ph.clicked() {
                    // Bấm = chỉ trang đó · Ctrl / Cmd = thêm / bỏ · Shift = dải từ neo
                    bam = Some((t, ui.input(|i| crate::giao_dien::bo_chon::PhimPhu { ctrl: i.modifiers.command, shift: i.modifiers.shift })));
                }
            }
            ui.add_space(12.0);
        });
        if let Some((t, phu)) = bam {
            self.bam_trang(t, phu, true);
        }
        if let Some(t) = mo_to {
            self.mo_phong_to_trang(t);
        }
    }

    /// Chưa mở gì (như prototype `.empty`): 2 nút lớn "Mở file pdf" / "Mở thư mục" (đệm 14 × 18, biểu tượng cao 50,
    /// cách chữ 10, chữ 12,5 px #8A8F96, hai nút cách 56) + dòng gợi ý bên dưới (cách 10); cả nhóm giữa khung Gốc;
    /// logo Sao Mai + "Trang chủ" góc dưới phải vùng xem → về Trang chủ.
    fn man_trong(&mut self, ui: &mut egui::Ui, o_goc: Rect, than: Rect) {
        let nut = [("lon_pdf", egui::vec2(40.0, 50.0), "Mở file pdf", "Mở 1 file PDF (Ctrl+O)"), ("lon_thu_muc", egui::vec2(48.0, 40.0), "Mở thư mục", "Mở cả thư mục PDF (Ctrl+Shift+O)")];
        let mau_chu = Color32::from_rgb(0x8A, 0x8F, 0x96);
        let cao_chu = 17.0;
        let cao_nut = 14.0 + 50.0 + 10.0 + cao_chu + 14.0;
        let rong_nut: Vec<f32> = nut.iter().map(|n| 36.0 + ui.painter().layout_no_wrap(n.2.to_owned(), font(tk::CHU_CO), mau_chu).size().x.max(n.1.x)).collect();
        let tong = rong_nut.iter().sum::<f32>() + 56.0;
        // Giới thiệu + 2 nút mở + gợi ý + "Gần đây" xếp dọc, cuộn khi cửa sổ thấp
        let mut con = ui.new_child(egui::UiBuilder::new().max_rect(o_goc));
        let ra = egui::ScrollArea::vertical().id_salt("xg_man_trong").auto_shrink([false, false]).show(&mut con, |ui| {
            let rong = ui.available_width();
            let (o_gt, _) = ui.allocate_exact_size(egui::vec2(rong, CAO_GIOI_THIEU), Sense::hover());
            let mut con_gt = ui.new_child(egui::UiBuilder::new().max_rect(o_gt));
            crate::giao_dien::gioi_thieu::ve_than(&mut con_gt, &crate::giao_dien::gioi_thieu::XOA_GHIM, None, [false; 3]);
            let (o_nut, _) = ui.allocate_exact_size(egui::vec2(rong, cao_nut), Sense::hover());
            let mut x = o_nut.center().x - tong / 2.0;
            for (i, (bt, kich, ten, tip)) in nut.into_iter().enumerate() {
                let vung = Rect::from_min_size(egui::pos2(x, o_nut.top()), egui::vec2(rong_nut[i], cao_nut));
                x += rong_nut[i] + 56.0;
                let ph = ui.interact(vung, ui.scope_id().with(("xg_mo", i)), Sense::click());
                let p = ui.painter();
                if ph.hovered() {
                    p.rect_filled(vung, 6.0, Color32::from_black_alpha(13));
                }
                // Ô biểu tượng cao 50 (`.big svg{height:50px}`); SVG giữ bề rộng gốc nên hình thư mục 48 × 40 nằm giữa ô
                let o_bt = Rect::from_min_size(egui::pos2(vung.center().x - kich.x / 2.0, vung.top() + 14.0 + (50.0 - kich.y) / 2.0), kich);
                icon_svg::ve(ui, o_bt, bt, None);
                if i == 0 {
                    // Chữ "PDF" của biểu tượng (SVG không vẽ chữ): giữa ngang, đáy chữ ở y 34 / 50
                    p.text(o_bt.min + egui::vec2(20.0, 30.5), egui::Align2::CENTER_CENTER, "PDF", font(10.0), mau_chu);
                }
                let mau = if ph.hovered() { Color32::from_gray(0x55) } else { mau_chu };
                p.text(egui::pos2(vung.center().x, vung.top() + 14.0 + 50.0 + 10.0 + cao_chu / 2.0), egui::Align2::CENTER_CENTER, ten, font(tk::CHU_CO), mau);
                ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, ten));
                if ph.on_hover_text(tip).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    if i == 0 {
                        self.chon_file_pdf();
                    } else {
                        self.chon_thu_muc();
                    }
                }
            }
            // Gợi ý dưới 2 nút mở: kéo thả, phím tắt
            let (o_goi_y, _) = ui.allocate_exact_size(egui::vec2(rong, cao_chu), Sense::hover());
            ui.put(o_goi_y.shrink2(egui::vec2(12.0, 0.0)), egui::Label::new(egui::RichText::new("Kéo thả thư mục / file PDF vào đây · Ctrl+O: mở file · Ctrl+Shift+O: mở thư mục").font(font(tk::CHU_CO)).color(mau_chu)).truncate());
            ui.add_space(18.0);
            crate::giao_dien::lich_su_mo::ve(ui, crate::giao_dien::gan_day::ChucNang::XoaGhim);
            ui.add_space(12.0);
        });
        // Logo góc dưới phải (cách phải 18, đáy 14; đệm 6, ảnh 74 px, "Trang chủ" 11 px cách 2), mờ .85, rê chuột rõ + nền trắng;
        // chỉ khi nội dung ngắn hơn khung (không phải cuộn) để không đè lên nội dung
        let kich = crate::giao_dien::logo_sao_mai::kich(74.0);
        let o_nut = Rect::from_min_size(egui::pos2(than.right() - 18.0 - kich.x - 12.0, than.bottom() - 14.0 - kich.y - 12.0 - 2.0 - 13.0), kich + egui::vec2(12.0, 12.0 + 2.0 + 13.0));
        if o_nut.top() > ra.inner_rect.top() + ra.content_size.y + 8.0 {
            let ph = ui.interact(o_nut, ui.scope_id().with("xg_logo"), Sense::click());
            let mut p = ui.painter().clone();
            if ph.hovered() {
                p.rect_filled(o_nut, 8.0, Color32::from_white_alpha(178));
            } else {
                p.set_opacity(0.85);
            }
            crate::giao_dien::logo_sao_mai::ve_tinh(&p, Rect::from_min_size(o_nut.min + egui::vec2(6.0, 6.0), kich));
            p.text(egui::pos2(o_nut.center().x, o_nut.bottom() - 6.0 - 6.5), egui::Align2::CENTER_CENTER, "Trang chủ", font(11.0), tk::CHU_PHU);
            ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, "Trang chủ"));
            if ph.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Về Trang chủ DEMA4").clicked() {
                self.ve_trang_chu = true;
            }
        }
    }
}

/// Chiều cao chừa cho khối giới thiệu (logo, tiêu đề, mô tả, 3 thẻ bước) trên màn đầu.
const CAO_GIOI_THIEU: f32 = 370.0;

/// Ảnh Đích vừa khít `o`: nền trắng + bóng + viền; chưa có ảnh → báo đang vẽ; ảnh cũ (mã khác) → "đang cập nhật…".
fn ve_anh_dich(p: &egui::Painter, o: Rect, anh: Option<&super::AnhTrang>, ma: u64) {
    p.rect_filled(o.translate(egui::vec2(0.0, 2.0)), 0.0, Color32::from_black_alpha(28));
    p.rect_filled(o, 0.0, Color32::WHITE);
    match anh {
        Some(a) => {
            p.image(a.dich.id(), o, Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
            if a.ma != ma {
                p.text(o.right_top() + egui::vec2(-8.0, 8.0), egui::Align2::RIGHT_TOP, "đang cập nhật…", font(tk::CHU_NHO), tk::CHU_PHU);
            }
        }
        None => {
            p.text(o.center(), egui::Align2::CENTER_CENTER, "Đang vẽ trang…", font(tk::CHU_CO), tk::CHU_PHU);
        }
    }
    p.rect_stroke(o, 0.0, Stroke::new(1.0, tk::VIEN), StrokeKind::Outside);
}

/// Mã ảnh Đích của trang `t`: chỉ gồm tuỳ chọn, DPI, vùng áp cho đúng trang đó và biến đổi cuối của trang (xoay, nghiêng,
/// khung) — vùng / thao tác của trang khác không làm trang này vẽ lại.
pub(super) fn ma_trang(ch: &super::xem_truoc::CauHinhXem, t: u32, bd: &BienDoiTrang) -> u64 {
    let vung: Vec<Vung> = ch.vung.iter().filter(|v| v.ap_trang.ap_dung(t)).cloned().collect();
    let ma = crate::chuc_nang::xoa_ghim::loi::kho::ma_cau_hinh(&vung, &[], &ch.tc, &crate::chuc_nang::xoa_ghim::loi::kho::CauHinhXuat { dpi: ch.dpi_chon, ..Default::default() });
    let khung = bd.khung.map_or([0.0; 4], |k| [k.x, k.y, k.rong, k.cao]);
    let them = [bd.xoay as u64, bd.nghieng as u16 as u64, bd.khung.is_some() as u64].into_iter().chain(khung.iter().map(|v| v.to_bits()));
    them.fold(ma, |h, b| (h ^ b).wrapping_mul(0x0100_0000_01b3))
}

/// Số trang có xoay 90° / nghiêng / khung cắt khi chạy (theo mức thắng của từng trang).
fn dem_thao_tac(vung_chung: &[Vung], vung_rieng: &[Vung], tt_chung: &[ThaoTac], tt_rieng: &[ThaoTac], so_trang: u32) -> (usize, usize, usize) {
    let (mut x, mut n, mut c) = (0, 0, 0);
    if tt_chung.is_empty() && tt_rieng.is_empty() && !vung_chung.iter().chain(vung_rieng).any(|v| v.loai.la_cat()) {
        return (x, n, c);
    }
    for t in 0..so_trang {
        let bd = giai_trang(vung_chung, vung_rieng, tt_chung, tt_rieng, t, None);
        x += (bd.xoay != 0) as usize;
        n += (bd.nghieng != 0) as usize;
        c += bd.khung.is_some() as usize;
    }
    (x, n, c)
}

/// Góc nghiêng (đơn vị 0,1°) viết 1 số lẻ, dấu phẩy, dấu như prototype (`fmtDo`): `-35` → "−3,5", `16` → "+1,6", 0 → "0,0".
pub(super) fn dinh_dang_do(nghieng: i16) -> String {
    let dau = match nghieng.signum() {
        1 => "+",
        -1 => "−",
        _ => "",
    };
    format!("{dau}{:.1}", (nghieng as f32 / 10.0).abs()).replace('.', ",")
}

/// Dòng trạng thái đáy: "Tr.N: X° · nghiêng Y° · W×H mm | a vùng chung · b riêng | Chạy: c xoay · d nghiêng · e cắt".
/// `bd` = biến đổi của trang `trang` (từ 1), `mm` = khổ ra, `vung` = (chung, riêng), `chay` = (xoay, nghiêng, cắt).
pub(super) fn chu_trang_thai(trang: u32, bd: &BienDoiTrang, mm: (u32, u32), vung: (usize, usize), chay: (usize, usize, usize)) -> String {
    format!(
        "Tr.{trang}: {}° · nghiêng {}° · {}×{} mm | {} vùng chung · {} riêng | Chạy: {} xoay · {} nghiêng · {} cắt",
        bd.xoay,
        dinh_dang_do(bd.nghieng),
        mm.0,
        mm.1,
        vung.0,
        vung.1,
        chay.0,
        chay.1,
        chay.2
    )
}

/// Khe giữa các mục thanh đáy, cỡ nút `.ibtn` 28 × 26, dòng trạng thái tối đa 600 px.
const KHE_DAY: f32 = 6.0;
const RONG_NUT_DAY: f32 = 28.0;
const CAO_NUT_DAY: f32 = 26.0;
const RONG_TRANG_THAI: f32 = 600.0;
/// Dòng trạng thái: chữ 12 px #4B5563, số đậm #1F2937, vạch "|" #C7CBD1 cách 7 px hai bên.
const CO_TRANG_THAI: f32 = 12.0;
const MAU_TT: Color32 = Color32::from_rgb(0x4B, 0x55, 0x63);
const MAU_TT_SO: Color32 = Color32::from_rgb(0x1F, 0x29, 0x37);
const MAU_TT_VACH: Color32 = Color32::from_rgb(0xC7, 0xCB, 0xD1);
/// Ô nhập (`.fld`): nền trắng, viền #C9CCD1, bo 3.
const RONG_O_SO_TRANG: f32 = 54.0;

fn them_chu(job: &mut egui::text::LayoutJob, chu: &str, dam: bool, mau: Color32) {
    let f = if dam { widget::font_dam(CO_TRANG_THAI) } else { font(CO_TRANG_THAI) };
    job.append(chu, 0.0, egui::TextFormat::simple(f, if dam { MAU_TT_SO } else { mau }));
}

/// Dựng dòng trạng thái có định dạng từ chuỗi phẳng: số (kèm °, ×, dấu phẩy, dấu trừ) đậm, " | " thành vạch nhạt.
fn dong_trang_thai(chu: &str) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    for (i, phan) in chu.split(" | ").enumerate() {
        if i > 0 {
            // Giữ " | " trong chữ (đọc màn hình, test tìm theo chuỗi phẳng); vạch cách chữ ~7 px mỗi bên
            job.append(" ", 3.5, egui::TextFormat::simple(font(CO_TRANG_THAI), MAU_TT));
            job.append("|", 0.0, egui::TextFormat::simple(font(CO_TRANG_THAI), MAU_TT_VACH));
            job.append(" ", 0.0, egui::TextFormat::simple(font(CO_TRANG_THAI), MAU_TT));
            job.append("", 3.5, egui::TextFormat::simple(font(CO_TRANG_THAI), MAU_TT));
        }
        let ky: Vec<char> = phan.chars().collect();
        let mut k = 0;
        let mut thuong = String::new();
        while k < ky.len() {
            let la_so = ky[k].is_ascii_digit() || (ky[k] == '-' && ky.get(k + 1).is_some_and(char::is_ascii_digit));
            if !la_so {
                thuong.push(ky[k]);
                k += 1;
                continue;
            }
            let mut so = String::new();
            while k < ky.len() {
                let c = ky[k];
                let tiep_so = ky.get(k + 1).is_some_and(char::is_ascii_digit);
                if c.is_ascii_digit() || matches!(c, '°' | '×') || (matches!(c, ',' | '-') && tiep_so) || (c == '.' && tiep_so) {
                    so.push(c);
                    k += 1;
                } else {
                    break;
                }
            }
            them_chu(&mut job, &std::mem::take(&mut thuong), false, MAU_TT);
            them_chu(&mut job, &so, true, MAU_TT);
        }
        them_chu(&mut job, &thuong, false, MAU_TT);
    }
    job
}

/// Nút `.ibtn` của thanh đáy 28 × 26; mờ cả nút (α .45) khi không bấm được.
fn nut_day(ui: &mut egui::Ui, bt: &str, kich: (f32, f32), duoc: bool, dang: bool, ten: &str) -> egui::Response {
    widget::nut_bt(ui, bt, kich, RONG_NUT_DAY, CAO_NUT_DAY, duoc, dang, ten)
}

/// Nút `.ibtn` 28 × 26 thanh đáy mang chữ (− / +, chữ 12,5 #1f2328); mờ (α .45) khi không bấm được.
fn nut_day_chu(ui: &mut egui::Ui, chu: &str, duoc: bool, ten: &str) -> egui::Response {
    let (o, ph) = ui.allocate_exact_size(egui::vec2(RONG_NUT_DAY, CAO_NUT_DAY), if duoc { Sense::click() } else { Sense::hover() });
    if ui.is_rect_visible(o) {
        let mo = if duoc { 1.0 } else { 0.45 };
        let nen = if duoc && ph.hovered() { tk::NEN_NUT_HOVER } else { tk::NEN_NUT };
        let p = ui.painter();
        p.rect(o, 3.0, nen.gamma_multiply(mo), Stroke::new(1.0, tk::VIEN.gamma_multiply(mo)), StrokeKind::Inside);
        p.text(o.center(), egui::Align2::CENTER_CENTER, chu, font(tk::CHU_CO), tk::CHU.gamma_multiply(mo));
    }
    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, duoc, ten));
    ph
}

/// Ô chọn (`select.fld`) thanh đáy: nền trắng, viền #C9CCD1, bo 3, cao 26, đệm ngang 8.
fn kieu_o_chon(ui: &mut egui::Ui) {
    ui.spacing_mut().button_padding = egui::vec2(8.0, 0.0);
    let v = ui.visuals_mut();
    for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
        w.weak_bg_fill = Color32::WHITE;
        w.bg_fill = Color32::WHITE;
        w.bg_stroke = Stroke::new(1.0, tk::VIEN);
        w.corner_radius = egui::CornerRadius::same(3);
        w.expansion = 0.0;
    }
}

/// Ô số trang (`.fld` 54 × 26, canh giữa); nhận số khi Enter / rời ô. Trả trang mới (từ 1) khi đổi.
fn o_so_trang(ui: &mut egui::Ui, hien_tai: u32, n: u32, duoc: bool) -> Option<u32> {
    let (o, _) = ui.allocate_exact_size(egui::vec2(RONG_O_SO_TRANG, CAO_NUT_DAY), Sense::hover());
    let id = ui.make_persistent_id("xg_o_so_trang");
    let dang_go = ui.memory(|m| m.has_focus(id));
    let mut chu = if dang_go { ui.data(|d| d.get_temp::<String>(id)).unwrap_or_default() } else { hien_tai.to_string() };
    let vien = if dang_go { tk::XANH_THANH } else { tk::VIEN };
    ui.painter().rect(o, 3.0, Color32::WHITE, Stroke::new(1.0, vien), StrokeKind::Inside);
    let o_chu = o.shrink2(egui::vec2(8.0, 0.0));
    let mut con = ui.new_child(egui::UiBuilder::new().max_rect(o_chu));
    if !duoc {
        con.multiply_opacity(0.45);
    }
    let r = con.add_enabled(duoc, egui::TextEdit::singleline(&mut chu).id(id).frame(egui::Frame::NONE).font(font(tk::CHU_CO)).text_color(tk::CHU).align(egui::Align2::CENTER_CENTER).desired_width(o_chu.width()).min_size(o_chu.size()));
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::SpinButton, duoc, "Trang"));
    if r.has_focus() {
        ui.data_mut(|d| d.insert_temp(id, chu.clone()));
    }
    let mut ra = None;
    if r.lost_focus() {
        if let Ok(v) = chu.trim().parse::<u32>() {
            let v = v.clamp(1, n.max(1));
            if v != hien_tai {
                ra = Some(v);
            }
        }
        ui.data_mut(|d| d.remove::<String>(id));
    }
    ra
}

/// `.ckChon`: chữ "✓" trắng đậm 10 px trong vòng tròn xanh 15 px (trang đang nằm trong lựa chọn nhiều trang), tâm `tam`.
fn ve_dau_chon(p: &egui::Painter, tam: egui::Pos2) {
    p.circle_filled(tam, 7.5, tk::XANH);
    p.text(tam, egui::Align2::CENTER_CENTER, "✓", widget::font_dam(10.0), Color32::WHITE);
}

/// Nút `.ibtn.sm` 22 × 22 thu / mở khung Đích, mép phải tại `phai`, giữa dọc `y`: viền #C9CCD1, nền #F6F7F8 (rê
/// #E9ECEF), bo 3, mũi 8 × 10 #444 giữa (`mo` = ‹ mở khung, ngược lại › thu khung).
fn nut_khung(ui: &mut egui::Ui, phai: egui::Pos2, mo: bool, ten: &str) -> egui::Response {
    let o = Rect::from_min_size(egui::pos2(phai.x - 22.0, phai.y - 11.0), egui::vec2(22.0, 22.0));
    let ph = ui.interact(o, ui.scope_id().with(("xg_nut_khung", ten)), Sense::click());
    let nen = if ph.hovered() { Color32::from_rgb(0xE9, 0xEC, 0xEF) } else { tk::NEN_NUT };
    ui.painter().rect(o, 3.0, nen, Stroke::new(1.0, tk::VIEN), StrokeKind::Inside);
    icon_svg::ve(ui, Rect::from_center_size(o.center(), egui::vec2(8.0, 10.0)), if mo { "mo_dich" } else { "an_dich" }, None);
    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, ten));
    ph.on_hover_text(ten)
}

/// Chữ tiêu đề khung cân giữa `o`, chừa ít nhất 70 px (hoặc `chua` px — chỗ nút) mỗi bên, cắt "…" khi dài; rê chuột
/// hiện đủ.
fn tieu_de_giua(ui: &mut egui::Ui, o: Rect, chu: &str, chua: f32) {
    let o_chu = o.shrink2(egui::vec2(chua.max(70.0) + 6.0, 0.0));
    if o_chu.width() < 20.0 {
        return;
    }
    let mut con = ui.new_child(egui::UiBuilder::new().max_rect(o_chu).layout(egui::Layout::centered_and_justified(egui::Direction::LeftToRight)));
    con.add(egui::Label::new(egui::RichText::new(chu).font(font(tk::CHU_CO)).color(tk::CHU)).truncate()).on_hover_text(chu);
}
