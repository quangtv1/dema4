//! Màn làm việc của Ký số theo prototype đã chốt: các tấm trắng bo góc trên nền xám — cột trái (tab, danh sách file,
//! lọc chữ ký), hàng "Đầu vào / Ghi ra", tấm giữa (vùng xem trang | cột phải) và thanh đáy có nút Ký số.

use std::sync::Arc;

use eframe::egui::{self, Color32, Rect, RichText, Sense, Stroke, StrokeKind};

use super::kieu::{self, font, KieuNut};
use super::{thiet_ke_dau, vi_tri, CotSapXep, Loai, ManKySo, Tab, TrangThaiFile};
use crate::chuc_nang::ky_so::core::bao_cao::NhomKq;
use crate::chuc_nang::ky_so::core::cau_hinh::{mau_dau_san, CauHinhKySo, MauDau, OutputMode, SignatureMode, TEN_MAU_TOI_DA};
use crate::chuc_nang::ky_so::core::nguon_khoa::NguonKhoa;
use crate::giao_dien::{chu_de, icon_svg};

/// Chiều cao dòng file, hàng tab, đầu cột, khối lọc: khung chứa chữ nên đổi chậm hơn chữ theo cỡ chữ giao diện.
fn cao_dong() -> f32 {
    chu_de::khung(if kieu::co_dien() { 24.0 } else { 38.0 })
}
fn cao_tab() -> f32 {
    chu_de::khung(if kieu::co_dien() { 32.0 } else { 36.0 })
}
fn cao_dau_cot() -> f32 {
    chu_de::khung(28.0)
}
/// Khối "Lọc chữ ký" khi mở ra (tiêu đề + hai hàng nút lọc) và khi thu lại (chỉ dòng tiêu đề).
fn cao_loc() -> f32 {
    chu_de::khung(if kieu::co_dien() { 88.0 } else { 126.0 })
}
fn cao_loc_thu() -> f32 {
    chu_de::khung(if kieu::co_dien() { 26.0 } else { 40.0 })
}
const RONG_O_GHI_RA: f32 = 150.0;
const RONG_O_GHI_RA_HEP: f32 = 104.0;

/// Khoảng từ mép phải cửa sổ rộng `tong` tới mép trái cột phải (cho kiểm thử bố cục).
#[cfg(test)]
pub(crate) fn rong_cot_phai(tong: f32) -> f32 {
    kieu::rong_phai(tong) + kieu::HO
}

/// Chữ của ô chọn mẫu: tên mẫu đang chọn, thêm "· đã sửa" khi thiết kế (cỡ khung `co_mm`) đã khác mẫu.
fn ten_mau_dang_dung(cfg: &CauHinhKySo, co_mm: (f64, f64)) -> String {
    match cfg.mau_dau_dang_chon() {
        Some(m) if m.khop(cfg, co_mm) => m.ten.clone(),
        Some(m) => format!("{} · đã sửa", m.ten),
        None => "Tuỳ chỉnh (chưa lưu)".to_owned(),
    }
}

/// Thông báo nhanh ở đáy cửa sổ.
pub(super) fn toast(ctx: &egui::Context, chu: &str) {
    egui::Area::new(egui::Id::NULL.with("ks_toast")).order(egui::Order::Tooltip).anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, -72.0)).interactable(false).show(ctx, |ui| {
        egui::Frame::new().fill(Color32::from_rgb(0x15, 0x15, 0x15)).corner_radius(18).inner_margin(egui::Margin::symmetric(16, 8)).show(ui, |ui| {
            ui.label(RichText::new(chu).font(font(13.5, false)).color(Color32::WHITE));
        });
    });
}

/// Dòng của danh sách: tiêu đề nhóm (thư mục con) hoặc một file.
/// Vẽ `f` trong khung `r` (cắt theo `r`).
fn vung<R>(ui: &mut egui::Ui, r: Rect, f: impl FnOnce(&mut egui::Ui) -> R) -> R {
    ui.scope_builder(egui::UiBuilder::new().max_rect(r), |ui| {
        ui.set_clip_rect(r.intersect(ui.clip_rect()));
        f(ui)
    })
    .inner
}

const MOI_GOC: [bool; 4] = [true; 4];

impl ManKySo {
    /// Màn làm việc: cột trái, hàng đầu vào, rồi tab Ký số (vùng xem | cột phải, thanh đáy) hoặc tab Kiểm tra.
    pub(super) fn ve_lam_viec(&mut self, ui: &mut egui::Ui, cfg: &mut CauHinhKySo, nguon: &Arc<dyn NguonKhoa>) {
        let _ = nguon;
        kieu::ap_kieu(ui);
        let tong = ui.available_rect_before_wrap();
        let cd = kieu::co_dien();
        ui.painter().rect_filled(tong, 0.0, if cd { Color32::WHITE } else { kieu::NEN });
        let ho = kieu::ho();
        let trong = tong.shrink(ho);
        let rong_trai = if self.thu_gon { kieu::RONG_DS_GON } else { self.rong_trai.unwrap_or_else(|| kieu::rong_ds(tong.width())).clamp(200.0, (tong.width() * 0.45).max(200.0)) };
        let r_trai = Rect::from_min_size(trong.min, egui::vec2(rong_trai, trong.height()));
        let x0 = r_trai.right() + ho;
        let r_vao = Rect::from_min_max(egui::pos2(x0, trong.top()), egui::pos2(trong.right(), trong.top() + kieu::cao_vao()));
        let r_duoi = Rect::from_min_max(egui::pos2(x0, trong.bottom() - kieu::cao_duoi()), trong.max);
        let r_than = Rect::from_min_max(egui::pos2(x0, r_vao.bottom() + ho), egui::pos2(trong.right(), r_duoi.top() - ho));
        if self.tab == Tab::KiemTra {
            self.kt_chuan_bi(ui.ctx());
        }
        kieu::tam(ui, r_trai);
        vung(ui, r_trai, |ui| self.cot_trai(ui));
        if cd {
            // Cột danh sách kẻ một nét bên phải
            ui.painter().vline(r_trai.right() - 0.5, r_trai.y_range(), Stroke::new(1.0, kieu::CD_VIEN));
        }
        if !self.thu_gon {
            // Kéo khe giữa cột trái và phần còn lại để đổi bề rộng cột trái (Cổ điển không có khe: dải kéo đè lên nét kẻ)
            let khe = Rect::from_min_max(egui::pos2(r_trai.right(), trong.top()), egui::pos2(x0, trong.bottom())).expand2(egui::vec2(if cd { 3.0 } else { 0.0 }, 0.0));
            if let Some(d) = tay_keo_cot(ui, khe, "Kéo đổi bề rộng danh sách") {
                self.rong_trai = Some(rong_trai + d);
            }
        }
        kieu::che_goc(ui, r_trai, kieu::bo_tam(), kieu::NEN, MOI_GOC);
        kieu::tam(ui, r_vao);
        vung(ui, r_vao.shrink2(egui::vec2(if cd { 10.0 } else { 16.0 }, 0.0)), |ui| self.hang_dau_vao(ui, cfg));
        if cd {
            ui.painter().hline(r_vao.x_range(), r_vao.bottom() - 0.5, Stroke::new(1.0, kieu::CD_VIEN_NHAT));
        }
        if self.tab == Tab::KiemTra {
            let r = Rect::from_min_max(r_than.min, trong.max);
            kieu::tam(ui, r);
            vung(ui, r, |ui| self.ve_kt_phai(ui));
            kieu::che_goc(ui, r, kieu::bo_tam(), kieu::NEN, MOI_GOC);
            return;
        }
        kieu::tam(ui, r_than);
        let rong_phai = self.rong_phai.unwrap_or_else(|| kieu::rong_phai(tong.width())).clamp(260.0, (r_than.width() * 0.6).max(260.0));
        let nguoi = self.nguoi_xem();
        let khoa = self.dang_chay() || self.co_hop();
        let thu_tu = self.dong_hien();
        let mut kq = vi_tri::KetQua::default();
        let dau_vua_sua;
        let (r_phai, r_nho, r_xem) = {
            let chu_ky_chon = self.mo_chu_ky.filter(|(f, _)| Some(*f) == self.chay.xem).map(|(_, c)| c);
            let mut vao = vi_tri::DauVao { cfg, ds: &self.ds, xem: self.chay.xem, nguoi: &nguoi, tk: &self.tk, khoa, chu_ky_chon, thu_tu: &thu_tu };
            self.vt.chuan_bi(ui.ctx(), &vao, &mut kq);
            let r_cong_cu = Rect::from_min_size(r_than.min, egui::vec2(r_than.width(), self.vt.cao_cong_cu(ui, r_than.width())));
            let r_duoi_cc = Rect::from_min_max(egui::pos2(r_than.left(), r_cong_cu.bottom()), r_than.max);
            let r_phai = Rect::from_min_max(egui::pos2(r_duoi_cc.right() - rong_phai, r_duoi_cc.top()), r_duoi_cc.max);
            let rong_nho = self.rong_nho.unwrap_or(kieu::RONG_NHO.min(r_duoi_cc.width() * 0.2)).clamp(90.0, ((r_duoi_cc.width() - rong_phai) * 0.7).max(90.0));
            let r_nho = Rect::from_min_size(r_duoi_cc.min, egui::vec2(rong_nho, r_duoi_cc.height()));
            let r_xem = Rect::from_min_max(egui::pos2(r_nho.right(), r_duoi_cc.top()), egui::pos2(r_phai.left(), r_duoi_cc.bottom()));
            let lan_sua = self.vt.lan_sua();
            vung(ui, r_cong_cu, |ui| self.vt.thanh_cong_cu(ui, r_cong_cu, &mut vao, &mut kq));
            vung(ui, r_nho, |ui| self.vt.cot_nho(ui, r_nho, &vao, &mut kq));
            vung(ui, r_xem, |ui| self.vt.vung_xem(ui, r_xem, &mut vao, &mut kq));
            dau_vua_sua = self.vt.lan_sua() != lan_sua;
            (r_phai, r_nho, r_xem)
        };
        // Kéo mép phải cột trang thu nhỏ: rộng ra thì các trang xếp thành lưới
        if let Some(d) = tay_keo_cot(ui, Rect::from_center_size(r_nho.right_center(), egui::vec2(8.0, r_nho.height())), "Kéo đổi bề rộng trang thu nhỏ") {
            self.rong_nho = Some(r_nho.width() + d);
        }
        // Vùng vừa bấm chuột vào nhận phím tắt; viền xanh báo vùng đang nhận
        if !khoa {
            if let Some(d) = ui.input(|i| i.pointer.any_pressed().then(|| i.pointer.interact_pos()).flatten()) {
                for (vung_bam, f) in [(r_trai, vi_tri::VungFocus::DanhSach), (r_nho, vi_tri::VungFocus::Nho), (r_xem, vi_tri::VungFocus::Xem)] {
                    if vung_bam.contains(d) {
                        self.vt.focus = f;
                    }
                }
            }
        }
        match self.vt.focus {
            vi_tri::VungFocus::DanhSach => ui.painter().rect_stroke(r_trai, kieu::bo_tam(), Stroke::new(1.0, Color32::from_rgb(0xA9, 0xD3, 0xF5)), StrokeKind::Inside),
            vi_tri::VungFocus::Nho => ui.painter().rect_stroke(r_nho, 0.0, Stroke::new(1.0, Color32::from_rgb(0xA9, 0xD3, 0xF5)), StrokeKind::Inside),
            vi_tri::VungFocus::Xem => ui.painter().rect_stroke(r_xem, 0.0, Stroke::new(1.0, Color32::from_rgb(0xA9, 0xD3, 0xF5)), StrokeKind::Inside),
        };
        let rong_nho = r_nho.width();
        vung(ui, r_phai, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                self.the_chu_ky_trong_file(ui);
                self.the_dau(ui, cfg, &nguoi);
            });
        });
        ui.painter().vline(r_phai.left() - 0.5, r_phai.y_range(), Stroke::new(1.0, kieu::vien_khung()));
        // Kéo mép trái cột phải để đổi bề rộng
        if let Some(d) = tay_keo_cot(ui, Rect::from_center_size(r_phai.left_center(), egui::vec2(8.0, r_phai.height())), "Kéo đổi bề rộng cột phải") {
            self.rong_phai = Some(rong_phai - d);
        }
        kieu::che_goc(ui, r_than, kieu::bo_tam(), kieu::NEN, MOI_GOC);
        kieu::tam(ui, r_duoi);
        if cd {
            // Thanh đáy xám rất nhạt, kẻ trên
            ui.painter().rect_filled(r_duoi, 0.0, kieu::CD_NEN_DUOI);
            ui.painter().hline(r_duoi.x_range(), r_duoi.top() + 0.5, Stroke::new(1.0, kieu::CD_VIEN));
        }
        let r_giua = Rect::from_min_max(egui::pos2(r_duoi.left() + rong_nho, r_duoi.top()), egui::pos2(r_duoi.right() - rong_phai, r_duoi.bottom()));
        vung(ui, r_giua, |ui| self.vt.thanh_xem(ui, r_giua));
        if let Some(t) = kq.toast {
            self.toast = Some((t, std::time::Instant::now()));
        }
        if dau_vua_sua {
            self.chon_lai_file_da_ky_dang_xem();
        }
        if let Some(t) = kq.xoay_trang {
            self.yeu_cau_sua_trang(super::ViecTrang::Xoay(t));
        } else if let Some(t) = kq.xoa_trang {
            self.yeu_cau_sua_trang(super::ViecTrang::Xoa(t));
        }
        if kq.bo_chon_chu_ky {
            self.mo_chu_ky = None;
        }
        if let (Some(f), Some(c)) = (self.chay.xem, kq.chon_chu_ky) {
            self.mo_chu_ky = Some((f, c));
        }
        if let Some(i) = kq.den_file {
            self.chay.xem = Some(i);
            self.cuon_ds = true;
        }
        // File đã có chữ ký: lần đầu chọn file thì nhảy tới chữ ký mới nhất và mở sẵn chi tiết của nó
        if let Some(f) = self.chay.xem.filter(|f| self.da_tu_mo_chu_ky != Some(*f) && self.vt.so_trang() > 0) {
            if let Some(m) = self.ds.get(f).filter(|m| m.nhom_ck.is_some() || m.f.so_chu_ky == 0) {
                self.da_tu_mo_chu_ky = Some(f);
                if let Some((c, ck)) = m.chu_ky.iter().enumerate().next_back() {
                    self.mo_chu_ky = Some((f, c));
                    self.vt.den_chu_ky(ck.trang, c);
                }
            }
        }
        vung(ui, r_duoi, |ui| self.thanh_duoi(ui, cfg, rong_phai));
    }

    /// Cột trái: hàng tab (nút thu gọn + Ký số / Kiểm tra chữ ký), rồi danh sách của tab đang chọn.
    fn cot_trai(&mut self, ui: &mut egui::Ui) {
        ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
        let o = ui.max_rect();
        let khoa_ui = self.co_hop();
        let cac_tab = [(Tab::Ky, "Ký số", "ky"), (Tab::KiemTra, "Kiểm tra", "khien_dung")];
        let nut_thu = |ui: &mut egui::Ui, tam: egui::Pos2, gon: bool| -> bool {
            let r = Rect::from_center_size(tam, egui::vec2(36.0, 36.0));
            let ten = if gon { "Mở rộng danh sách" } else { "Thu gọn danh sách" };
            let ph = ui.interact(r, ui.scope_id().with("ks_thu_gon"), Sense::click());
            ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, ten));
            if ph.hovered() {
                ui.painter().circle_filled(tam, 18.0, if kieu::co_dien() { kieu::CD_VIEN_NHAT } else { kieu::NEN });
            }
            let k = Rect::from_center_size(tam, egui::vec2(15.0, 13.0));
            ui.painter().rect_stroke(k, 2.5, Stroke::new(1.4, kieu::CHU_VUA), StrokeKind::Inside);
            ui.painter().vline(k.left() + 5.0, k.y_range(), Stroke::new(1.4, kieu::CHU_VUA));
            ph.on_hover_text(ten).on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
        };
        if self.thu_gon {
            let x = o.center().x;
            if nut_thu(ui, egui::pos2(x, o.top() + 25.0), true) {
                self.thu_gon = false;
            }
            for (i, (t, ten, ic)) in cac_tab.iter().enumerate() {
                let tam = egui::pos2(x, o.top() + 72.0 + i as f32 * 42.0);
                let r = Rect::from_center_size(tam, egui::vec2(36.0, 36.0));
                let dang = self.tab == *t;
                let ph = ui.interact(r, ui.scope_id().with(("ks_tab", i)), if khoa_ui { Sense::hover() } else { Sense::click() });
                ph.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, dang, *ten));
                if dang {
                    ui.painter().circle_filled(tam, 18.0, kieu::XANH_NHAT);
                } else if ph.hovered() {
                    ui.painter().circle_filled(tam, 18.0, kieu::NEN);
                }
                icon_svg::ve_net(ui, Rect::from_center_size(tam, egui::vec2(16.0, 16.0)), ic, Some(if dang { kieu::XANH } else { kieu::CHU_VUA }), 1.5);
                if ph.on_hover_text(*ten).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    self.tab = *t;
                }
            }
            return;
        }
        let (rt, _) = ui.allocate_exact_size(egui::vec2(o.width(), cao_tab()), Sense::hover());
        if kieu::co_dien() {
            self.tab_co_dien(ui, rt, &cac_tab, khoa_ui, &nut_thu);
            self.danh_sach_ky(ui);
            return;
        }
        ui.painter().hline(rt.x_range(), rt.bottom() - 0.5, Stroke::new(1.0, kieu::VIEN_KHUNG));
        if nut_thu(ui, egui::pos2(rt.left() + 24.0, rt.center().y), false) {
            self.thu_gon = true;
        }
        let (x_dau, rong_tab) = (rt.left() + 46.0, (rt.width() - 46.0 - 8.0) / 2.0);
        for (i, (t, ten, _)) in cac_tab.iter().enumerate() {
            let dang = self.tab == *t;
            let r = Rect::from_min_size(egui::pos2(x_dau + i as f32 * rong_tab, rt.top()), egui::vec2(rong_tab, rt.height() - 1.0));
            let ph = ui.interact(r, ui.scope_id().with(("ks_tab", i)), if khoa_ui { Sense::hover() } else { Sense::click() });
            ph.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, dang, *ten));
            if dang {
                ui.painter().rect_filled(Rect::from_min_max(egui::pos2(r.left(), r.bottom() - 3.0), r.max), 0.0, kieu::XANH);
            } else if ph.hovered() {
                ui.painter().rect_filled(Rect::from_min_max(egui::pos2(r.left(), r.bottom() - 3.0), r.max), 0.0, kieu::VIEN);
            }
            ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, *ten, font(14.0, dang), if dang { kieu::CHU } else { kieu::CHU_VUA });
            if ph.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                self.tab = *t;
            }
        }
        // Cả hai tab dùng chung danh sách file và bộ lọc theo chữ ký
        self.danh_sach_ky(ui);
    }

    /// Dải tab Cổ điển: nền xám nhạt kẻ dưới, tab rộng theo chữ, tab chọn đậm gạch chân xanh, nút thu gọn ở mép phải.
    fn tab_co_dien(&mut self, ui: &mut egui::Ui, rt: Rect, cac_tab: &[(Tab, &'static str, &'static str)], khoa_ui: bool, nut_thu: &dyn Fn(&mut egui::Ui, egui::Pos2, bool) -> bool) {
        ui.painter().rect_filled(rt, 0.0, kieu::CD_NEN_DAI);
        ui.painter().hline(rt.x_range(), rt.bottom() - 0.5, Stroke::new(1.0, kieu::CD_VIEN));
        let mut x = rt.left() + 4.0;
        for (i, (t, ten, _)) in cac_tab.iter().enumerate() {
            let dang = self.tab == *t;
            let g = ui.painter().layout_no_wrap((*ten).to_owned(), font(13.5, dang), kieu::CD_CHU);
            let r = Rect::from_min_size(egui::pos2(x, rt.top()), egui::vec2(g.size().x + 28.0, rt.height() - 1.0));
            x = r.right();
            let ph = ui.interact(r, ui.scope_id().with(("ks_tab", i)), if khoa_ui { Sense::hover() } else { Sense::click() });
            ph.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, dang, *ten));
            if dang {
                ui.painter().rect_filled(Rect::from_min_max(egui::pos2(r.left(), r.bottom() - 2.0), r.max), 0.0, kieu::CD_XANH);
            } else if ph.hovered() {
                ui.painter().rect_filled(r, 0.0, kieu::CD_VIEN_NHAT);
            }
            ui.painter().galley(egui::pos2(r.left() + 14.0, r.center().y - g.size().y / 2.0), g, Color32::PLACEHOLDER);
            if ph.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                self.tab = *t;
            }
        }
        if nut_thu(ui, egui::pos2(rt.right() - 18.0, rt.center().y), false) {
            self.thu_gon = true;
        }
    }

    /// Danh sách của tab Ký số: đầu cột (☑ Tên file | Số trang), các dòng theo thư mục con, tiến độ kiểm chữ ký,
    /// khối "Lọc chữ ký".
    fn danh_sach_ky(&mut self, ui: &mut egui::Ui) {
        let khoa_ui = self.dang_chay() || self.co_hop();
        let hien = self.dong_hien();
        let (rd, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), cao_dau_cot()), Sense::hover());
        let cd = kieu::co_dien();
        if cd {
            // Hàng tên cột: nền #fafbfc, kẻ mảnh dưới
            ui.painter().rect_filled(rd, 0.0, kieu::CD_NEN_CAO);
            ui.painter().hline(rd.x_range(), rd.bottom() - 0.5, Stroke::new(1.0, kieu::CD_VIEN_NHAT));
        }
        let tat_ca = !hien.is_empty() && hien.iter().all(|&i| self.ds[i].chon || self.ds[i].f.khong_doc_duoc);
        let o_tat = Rect::from_min_size(egui::pos2(rd.left() + 12.0, rd.top()), egui::vec2(26.0, rd.height()));
        let ph = ui.interact(o_tat, ui.scope_id().with("ks_tick_tat_ca"), if khoa_ui { Sense::hover() } else { Sense::click() });
        ph.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, !khoa_ui, tat_ca, "Chọn tất cả"));
        kieu::o_tick(ui, o_tat, tat_ca, khoa_ui);
        if ph.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            for &i in &hien {
                self.ds[i].chon = !tat_ca && !self.ds[i].f.khong_doc_duoc;
            }
        }
        let (cot, tang) = self.sap_xep;
        let mui = if tang { " ↑" } else { " ↓" };
        for (c, ten, x, can) in [(CotSapXep::Ten, "Tên file", rd.left() + 44.0, egui::Align2::LEFT_CENTER), (CotSapXep::SoTrang, "Số trang", rd.right() - 16.0, egui::Align2::RIGHT_CENTER)] {
            let chu = if cot == c { format!("{ten}{mui}") } else { ten.to_owned() };
            let g = ui.painter().layout_no_wrap(chu, font(if cd { 12.5 } else { 13.5 }, false), if cd { kieu::CD_CHU } else { kieu::CHU_VUA });
            let r = can.anchor_size(egui::pos2(x, rd.center().y), g.size());
            let ph = ui.interact(r.expand2(egui::vec2(4.0, 8.0)), ui.scope_id().with(("ks_sap", ten)), Sense::click());
            ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Sắp xếp theo {ten}")));
            ui.painter().galley(r.min, g, Color32::PLACEHOLDER);
            if ph.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                self.sap_xep = if cot == c { (c, !tang) } else { (c, true) };
            }
            // Nút làm mới ngay sau "Tên file": quét lại thư mục đang mở (file mới, file đã mất, chữ ký)
            if c == CotSapXep::Ten {
                let dang = self.dang_lam_moi();
                let bat = !khoa_ui && !dang && self.dang_mo();
                let o = Rect::from_center_size(egui::pos2(r.right() + 16.0, rd.center().y), egui::vec2(22.0, 22.0));
                let nut = ui.interact(o, ui.scope_id().with("ks_lam_moi_ds"), if bat { Sense::click() } else { Sense::hover() });
                nut.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, bat, "Quét lại danh sách"));
                if bat && nut.hovered() {
                    ui.painter().rect_filled(o, if cd { 3.0 } else { 6.0 }, if cd { kieu::CD_CHON } else { kieu::XANH_NHAT });
                }
                let mau = if !bat { kieu::CHU_MO.gamma_multiply(0.6) } else if nut.hovered() { kieu::XANH_CHU } else { kieu::CHU_PHU };
                icon_svg::ve_net(ui, Rect::from_center_size(o.center(), egui::vec2(14.0, 14.0)), "lam_moi", Some(mau), 1.5);
                if nut.on_hover_text(if dang { "Đang quét lại…" } else { "Quét lại thư mục: thêm file mới, bỏ file đã mất, kiểm lại chữ ký" }).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() && bat {
                    self.lam_moi_danh_sach();
                    self.bao("Đang quét lại danh sách…");
                }
            }
        }
        // Đang đọc số trang / chữ ký của các file vừa mở thì báo việc đó; xong mới tới lượt kiểm tra chữ ký
        let dang_doc = self.tien_do_doc();
        let tien_do = dang_doc.or_else(|| self.tien_do_phan_nhom());
        let cao_chan = if self.loc_mo { cao_loc() } else { cao_loc_thu() } + if tien_do.is_some() { chu_de::khung(26.0) } else { 0.0 };
        let cao_ds = (ui.available_height() - cao_chan).max(40.0);
        let dong = hien.clone();
        let cuon_ds = std::mem::take(&mut self.cuon_ds);
        let mut doi_tick = None;
        let mut xem = self.chay.xem;
        ui.allocate_ui(egui::vec2(ui.available_width(), cao_ds), |ui| {
            if dong.is_empty() {
                ui.add_space(18.0);
                let chu = if let Some(l) = &self.loi_mo {
                    l.clone()
                } else if self.nhan_ds.is_some() {
                    "Đang đọc danh sách PDF…".to_owned()
                } else if self.ds.is_empty() {
                    "Thư mục không có file PDF nào.".to_owned()
                } else {
                    "Không có file nào khớp bộ lọc.".to_owned()
                };
                ui.vertical_centered(|ui| ui.label(RichText::new(chu).color(kieu::CHU_PHU)));
                return;
            }
            let mut cuon = egui::ScrollArea::vertical().auto_shrink([false, false]);
            if let Some(k) = dong.iter().position(|&i| Some(i) == xem).filter(|_| cuon_ds) {
                // Đổi file bằng phím: đưa dòng đang xem vào giữa danh sách
                cuon = cuon.vertical_scroll_offset((k as f32 * cao_dong() - (cao_ds - cao_dong()) / 2.0).max(0.0));
            }
            cuon.show_rows(ui, cao_dong(), dong.len(), |ui, kg| {
                for k in kg {
                    let i = dong[k];
                    let (t, x) = ve_dong_file(ui, &self.ds[i], xem == Some(i), khoa_ui, self.dau_de_chu_ky(&self.ds[i]));
                    if t {
                        doi_tick = Some(i);
                    }
                    if x {
                        xem = Some(i);
                    }
                }
            });
        });
        self.chay.xem = xem;
        if let Some(i) = doi_tick {
            self.ds[i].chon = !self.ds[i].chon;
        }
        if let Some((xong, tong)) = tien_do {
            let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), chu_de::khung(26.0)), Sense::hover());
            ui.painter().hline(r.x_range(), r.top() + 0.5, Stroke::new(1.0, kieu::VIEN_NHAT));
            ui.painter().circle_stroke(egui::pos2(r.left() + 22.0, r.center().y), 4.5, Stroke::new(1.4, kieu::VIEN));
            ui.painter().text(egui::pos2(r.left() + 34.0, r.center().y), egui::Align2::LEFT_CENTER, if dang_doc.is_some() { format!("Đang đọc file {xong}/{tong}…") } else { format!("Đang kiểm tra chữ ký {xong}/{tong}…") }, font(12.0, false), kieu::CHU_PHU);
        }
        self.khoi_loc(ui);
    }

    /// Khối "Lọc chữ ký": bốn nút chọn một theo kết luận chữ ký đã có, và Reset (bỏ lọc, chọn lại file, xoá dấu tạm).
    fn khoi_loc(&mut self, ui: &mut egui::Ui) {
        let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), if self.loc_mo { cao_loc() } else { cao_loc_thu() }), Sense::hover());
        let cd = kieu::co_dien();
        if cd {
            ui.painter().rect_filled(r, 0.0, kieu::CD_NEN_CAO);
        }
        ui.painter().hline(r.x_range(), r.top() + 0.5, Stroke::new(1.0, kieu::vien_khung()));
        let y_td = r.top() + chu_de::khung(if cd { 13.0 } else { 20.0 });
        // Reset nằm cùng dòng tiêu đề, luôn hiện: bỏ lọc, chọn lại các file và xoá dấu tạm đã đặt
        let bat_reset = !self.ds.is_empty() && !self.dang_chay() && !self.co_hop();
        let mau = if bat_reset { kieu::nhan() } else { kieu::CHU_MO };
        let g = ui.painter().layout_no_wrap("↺ Reset".to_owned(), font(13.5, false), mau);
        let o = egui::Align2::RIGHT_CENTER.anchor_size(egui::pos2(r.right() - 16.0, y_td), g.size());
        let ph = ui.interact(o.expand(4.0), ui.scope_id().with("ks_loc_bo"), if bat_reset { Sense::click() } else { Sense::hover() });
        ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, bat_reset, "Bỏ lọc chữ ký"));
        ui.painter().galley(o.min, g, mau);
        if bat_reset && ph.on_hover_text("Bỏ lọc, chọn lại các file và xoá mọi dấu tạm đã đặt (chưa ký) trên các file").on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            self.reset_loc_va_dau();
        }
        // Tiêu đề: bấm để mở ra / thu lại. Đang thu lại mà có lọc thì ghi kèm tên bộ lọc để không bị quên.
        let muc = [(NhomKq::HopLe, "Hợp lệ"), (NhomKq::KhongHopLe, "Không hợp lệ"), (NhomKq::ChuaXacDinh, "Chưa xác định"), (NhomKq::KhongCoChuKy, "Không có")];
        let dang_loc = self.loc_ck.and_then(|l| muc.iter().find(|(n, _)| *n == l)).map(|(_, t)| *t);
        let o_td = if cd {
            Rect::from_min_max(egui::pos2(r.left() + 4.0, r.top() + 2.0), egui::pos2(o.left() - 10.0, r.top() + chu_de::khung(24.0)))
        } else {
            Rect::from_min_max(egui::pos2(r.left() + 8.0, r.top() + 4.0), egui::pos2(o.left() - 10.0, r.top() + 36.0))
        };
        let ph_td = ui.interact(o_td, ui.scope_id().with("ks_loc_tieu_de"), Sense::click());
        let mo = self.loc_mo;
        ph_td.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, mo, "Lọc chữ ký"));
        if ph_td.hovered() {
            ui.painter().rect_filled(o_td, if cd { 3.0 } else { 6.0 }, if cd { kieu::CD_NEN_DAI } else { kieu::NEN_DONG_RE });
        }
        // Mũi tên nhỏ: ▸ khi thu lại, ▾ khi mở ra
        let c = egui::pos2(r.left() + 20.0, y_td);
        let tam = if mo { [egui::vec2(-4.0, -2.5), egui::vec2(4.0, -2.5), egui::vec2(0.0, 3.0)] } else { [egui::vec2(-2.5, -4.0), egui::vec2(-2.5, 4.0), egui::vec2(3.0, 0.0)] };
        ui.painter().add(egui::Shape::convex_polygon(tam.iter().map(|v| c + *v).collect(), kieu::CHU_PHU, Stroke::NONE));
        let g_td = ui.painter().layout_no_wrap("Lọc chữ ký".to_owned(), font(14.0, true), if cd { kieu::CD_CHU } else { kieu::CHU });
        let x_sau = r.left() + 32.0 + g_td.size().x;
        ui.painter().galley(egui::pos2(r.left() + 32.0, y_td - g_td.size().y / 2.0), g_td, kieu::CHU);
        if let (false, Some(ten)) = (mo, dang_loc) {
            let g = crate::app::trang_chu::cat(ui.painter(), &format!("· {ten}"), font(13.0, false), kieu::XANH_CHU, (o_td.right() - x_sau - 8.0).max(10.0), false);
            ui.painter().galley(egui::pos2(x_sau + 8.0, y_td - g.size().y / 2.0), g, Color32::PLACEHOLDER);
        }
        if ph_td.on_hover_text(if mo { "Thu gọn khối lọc" } else { "Mở các nút lọc theo chữ ký" }).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            self.loc_mo = !mo;
        }
        if !mo {
            return;
        }
        let rong = (r.width() - if cd { 16.0 } else { 32.0 } - 8.0) / 2.0;
        for (k, (nhom, ten)) in muc.into_iter().enumerate() {
            let (y_hang0, cach_hang, cao_nut_loc) = if cd { (26.0, 28.0, 24.0) } else { (40.0, 38.0, 30.0) };
            let o = Rect::from_min_size(egui::pos2(r.left() + if cd { 8.0 } else { 16.0 } + (k % 2) as f32 * (rong + 8.0), r.top() + chu_de::khung(y_hang0) + (k / 2) as f32 * chu_de::khung(cach_hang)), egui::vec2(rong, chu_de::khung(cao_nut_loc)));
            let bat = self.loc_ck == Some(nhom);
            let ph = ui.interact(o, ui.scope_id().with(("ks_loc", k)), Sense::click());
            ph.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, bat, format!("Lọc {ten}")));
            let (nen, vien, mau) = match (bat, cd) {
                (true, true) => (kieu::CD_CHON, kieu::CD_XANH, kieu::CD_XANH_DAM),
                (true, false) => (kieu::XANH_NHAT, kieu::XANH, Color32::from_rgb(0x00, 0x4D, 0x99)),
                (false, true) => (Color32::WHITE, if ph.hovered() { kieu::CD_VIEN_O_RE } else { kieu::CD_VIEN_O }, kieu::CD_CHU),
                (false, false) => (Color32::WHITE, if ph.hovered() { kieu::CHU_MO } else { kieu::VIEN }, kieu::CHU),
            };
            ui.painter().rect(o, kieu::bo_nut(o.height()), nen, Stroke::new(1.0, vien), StrokeKind::Inside);
            let so = self.dem_nhom(nhom).to_string();
            let g_so = ui.painter().layout_no_wrap(so, font(12.0, false), if bat { mau } else { kieu::CHU_PHU });
            let g = crate::app::trang_chu::cat(ui.painter(), ten, font(13.5, false), mau, o.width() - 28.0 - g_so.size().x - 6.0, true);
            ui.painter().galley(egui::pos2(o.left() + 14.0, o.center().y - g.size().y / 2.0), g, Color32::PLACEHOLDER);
            ui.painter().galley(egui::pos2(o.right() - 14.0 - g_so.size().x, o.center().y - g_so.size().y / 2.0), g_so, Color32::PLACEHOLDER);
            if ph.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                self.loc_ck = if bat { None } else { Some(nhom) };
            }
        }
    }

    /// Hàng "Đầu vào": ô đường dẫn (đếm file, nút ⓧ), Mở thư mục, Mở file PDF, Ghi ra.
    fn hang_dau_vao(&mut self, ui: &mut egui::Ui, cfg: &mut CauHinhKySo) {
        let khoa_ui = self.co_hop();
        let kich = ui.available_size();
        ui.allocate_ui_with_layout(kich, egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            // Cửa sổ rất hẹp: bỏ nhãn "Đầu vào" và icon của hai nút mở để cả hàng vẫn nằm gọn trong tấm
            let chat = kich.x < 620.0;
            if !chat {
                ui.label(RichText::new("Đầu vào").font(font(13.5, false)).color(kieu::CHU));
            }
            let (ic_thu_muc, ic_file) = if chat { (None, None) } else { (Some("thu_muc"), Some("trang")) };
            let w_ghi = ui.painter().layout_no_wrap("Ghi ra".to_owned(), font(13.5, false), kieu::CHU).size().x;
            // Cửa sổ hẹp: ô "Ghi ra" thu lại để ô đường dẫn và hai nút mở vẫn nằm gọn trong hàng
            let rong_ghi_ra = if kich.x < 700.0 { RONG_O_GHI_RA_HEP } else { RONG_O_GHI_RA };
            let con = kieu::rong_nut(ui, !chat, "Mở thư mục") + kieu::rong_nut(ui, !chat, "Mở file PDF") + w_ghi + rong_ghi_ra + 4.0 * 10.0 + 14.0;
            let rong_o = (ui.available_width() - con).max(48.0);
            let cd = kieu::co_dien();
            let (ro, _) = ui.allocate_exact_size(egui::vec2(rong_o, if cd { kieu::cao_nut() } else { chu_de::khung(34.0) }), Sense::hover());
            ui.painter().rect(ro, if cd { 3.0 } else { 6.0 }, Color32::WHITE, Stroke::new(1.0, kieu::vien_o()), StrokeKind::Inside);
            let n_thu_muc = {
                let mut v: Vec<&str> = self.ds.iter().map(|m| m.nhom()).filter(|n| !n.is_empty()).collect();
                v.sort_unstable();
                v.dedup();
                v.len()
            };
            let dem = if n_thu_muc > 0 { format!("{} PDF · {} thư mục", self.ds.len(), n_thu_muc) } else { format!("{} PDF", self.ds.len()) };
            let g_dem = ui.painter().layout_no_wrap(dem, font(12.0, false), kieu::CHU_PHU);
            let w_dem = if ro.width() > 260.0 { g_dem.size().x } else { 0.0 };
            let le_x = 28.0;
            if w_dem > 0.0 {
                ui.painter().galley(egui::pos2(ro.right() - le_x - w_dem, ro.center().y - g_dem.size().y / 2.0), g_dem, kieu::CHU_PHU);
            }
            let duong = self.duong_dan_mo().map(|p| p.display().to_string()).unwrap_or_default();
            let g = crate::app::trang_chu::cat(ui.painter(), &duong, font(13.5, false), kieu::CHU, (ro.width() - 18.0 - le_x - 8.0 - w_dem).max(20.0), true);
            ui.painter().galley(egui::pos2(ro.left() + 9.0, ro.center().y - g.size().y / 2.0), g, Color32::PLACEHOLDER);
            if !khoa_ui && !self.dang_chay() && crate::giao_dien::widget::nut_xoa_trong_o(ui, ro, "Đóng thư mục đang mở") {
                self.dong();
                ui.ctx().request_repaint();
            }
            ui.add_enabled_ui(!khoa_ui, |ui| {
                if kieu::nut(ui, ic_thu_muc, "Mở thư mục", KieuNut::Thuong, true).clicked() {
                    self.chon_thu_muc();
                }
                if kieu::nut(ui, ic_file, "Mở file PDF", KieuNut::Thuong, true).clicked() {
                    self.chon_file_pdf();
                }
            });
            ui.add_space(4.0);
            ui.label(RichText::new("Ghi ra").font(font(13.5, false)).color(kieu::CHU));
            let mut ra = cfg.ra;
            // Kiểu Thư mục: ô chỉ ghi "Thư mục" (không hiện đường dẫn), cuối ô có chữ "path" để mở thư mục đang lưu;
            // tổng bề rộng của ô và chữ "path" vẫn bằng bề rộng ô cũ.
            let co_path = cfg.ra == OutputMode::Folder;
            let rong_path = if co_path { ui.painter().layout_no_wrap("path".to_owned(), font(12.5, false), kieu::XANH_CHU).size().x + 10.0 } else { 0.0 };
            let mut chon_thu_muc = false;
            ui.add_enabled_ui(!khoa_ui && !self.dang_chay(), |ui| {
                egui::ComboBox::from_id_salt("ks_ghi_ra").width(rong_ghi_ra - 8.0 - rong_path).selected_text(ten_ghi_ra(ra)).truncate().show_ui(ui, |ui| {
                    for k in [OutputMode::Beside, OutputMode::Overwrite] {
                        ui.selectable_value(&mut ra, k, ten_ghi_ra(k));
                    }
                    let goi_y = if cfg.thu_muc_dich.trim().is_empty() {
                        "Chọn thư mục lưu; giữ nguyên cấu trúc thư mục và tên file như gốc"
                    } else if co_path {
                        "Bấm lần nữa để chọn thư mục khác"
                    } else {
                        "Dùng thư mục đã chọn lần trước"
                    };
                    if ui.selectable_label(ra == OutputMode::Folder, "Thư mục…").on_hover_text(goi_y).clicked() {
                        // Chưa có thư mục, hoặc đang ở kiểu này mà bấm lại: mở hộp chọn. Đã có thư mục: dùng lại.
                        if cfg.thu_muc_dich.trim().is_empty() || co_path {
                            chon_thu_muc = true;
                        } else {
                            ra = OutputMode::Folder;
                        }
                    }
                });
            });
            if co_path {
                let dich = self.thu_muc_mo_xem(cfg);
                let ph = kieu::link(ui, "path", kieu::XANH_CHU).on_hover_text(format!("Mở thư mục đang lưu: {}", dich.display()));
                if ph.clicked() {
                    crate::giao_dien::chon_thu_muc::mo_bang_he_dieu_hanh(&dich);
                }
            }
            if chon_thu_muc {
                let mut hop = rfd::FileDialog::new().set_title("Chọn thư mục lưu file đã ký");
                let dau = std::path::PathBuf::from(cfg.thu_muc_dich.trim());
                if dau.is_dir() {
                    hop = hop.set_directory(&dau);
                }
                if let Some(p) = hop.pick_folder() {
                    cfg.thu_muc_dich = p.display().to_string();
                    ra = OutputMode::Folder;
                    self.cfg_doi = true;
                    self.bao(format!("Ghi ra thư mục: {}", p.display()));
                }
            }
            if ra != cfg.ra {
                cfg.ra = ra;
                self.cfg_doi = true;
                if ra == OutputMode::Overwrite {
                    self.bao("Ghi đè: file gốc sẽ bị thay bằng bản đã ký");
                }
            }
        });
    }

    /// Thư mục mở ra khi bấm "path": thư mục kết quả của nguồn đang mở nếu đã có trên đĩa, chưa có thì thư mục đích đã
    /// chọn.
    fn thu_muc_mo_xem(&self, cfg: &CauHinhKySo) -> std::path::PathBuf {
        let dich = std::path::PathBuf::from(cfg.thu_muc_dich.trim());
        match self.goc.as_deref().and_then(std::path::Path::file_name) {
            Some(ten) => Some(dich.join(format!("{}_signed", ten.to_string_lossy()))).filter(|p| p.is_dir()).unwrap_or(dich),
            None => dich,
        }
    }

    /// Thẻ "Chữ ký trong file": các chữ ký đã có của file đang xem, chấm màu theo kết luận.
    fn the_chu_ky_trong_file(&mut self, ui: &mut egui::Ui) {
        let muc = self.chay.xem.and_then(|i| self.ds.get(i));
        let (ds, dang_kiem) = muc.map_or((Vec::new(), false), |m| (m.chu_ky.clone(), m.nhom_ck.is_none() && m.f.so_chu_ky > 0));
        let so = muc.map_or(0, |m| m.f.so_chu_ky.max(ds.len()));
        let xem = self.chay.xem;
        let mut sang_kiem_tra = false;
        kieu::the(
            ui,
            "",
            "Chữ ký trong file",
            |ui| {
                let g = ui.painter().layout_no_wrap(so.to_string(), font(12.0, false), kieu::CHU);
                let (o, _) = ui.allocate_exact_size(egui::vec2((g.size().x + 16.0).max(22.0), chu_de::khung(22.0)), Sense::hover());
                ui.painter().rect(o, o.height() / 2.0, kieu::NEN_DS_TIEU_DE, Stroke::new(1.0, Color32::from_rgb(0xD2, 0xD2, 0xD2)), StrokeKind::Inside);
                ui.painter().galley(o.center() - g.size() / 2.0, g, kieu::CHU);
            },
            |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                if dang_kiem {
                    ui.label(RichText::new("Đang kiểm tra chữ ký…").color(kieu::CHU_PHU));
                } else if ds.is_empty() {
                    ui.label(RichText::new("File chưa có chữ ký nào.").color(kieu::CHU_PHU));
                }
                for (i, c) in ds.iter().enumerate() {
                    let mo = xem.is_some_and(|f| self.mo_chu_ky == Some((f, i)));
                    let (o, ph) = ui.allocate_exact_size(egui::vec2(ui.available_width(), chu_de::khung(38.0)), Sense::click());
                    ph.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, mo, format!("Chữ ký của {}", c.ten)));
                    let mau = mau_ket_luan(c.nhom);
                    if ph.hovered() || mo {
                        ui.painter().rect_filled(o, 8.0, kieu::NEN);
                    }
                    ui.painter().circle_filled(egui::pos2(o.left() + 9.0, o.center().y), 4.0, mau);
                    ui.painter().text(egui::pos2(o.right() - 8.0, o.center().y), egui::Align2::CENTER_CENTER, if mo { "▾" } else { "▸" }, font(12.0, false), kieu::CHU_PHU);
                    let g_tg = ui.painter().layout_no_wrap(c.thoi_gian.chars().take(16).collect(), font(12.5, false), kieu::CHU_PHU);
                    let g = crate::app::trang_chu::cat(ui.painter(), &c.ten, font(14.0, false), kieu::CHU, (o.width() - 30.0 - g_tg.size().x - 26.0).max(40.0), false);
                    ui.painter().galley(egui::pos2(o.left() + 22.0, o.center().y - g.size().y / 2.0), g, Color32::PLACEHOLDER);
                    ui.painter().galley(egui::pos2(o.right() - 20.0 - g_tg.size().x, o.center().y - g_tg.size().y / 2.0), g_tg, kieu::CHU_PHU);
                    if ph.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        // Bấm để mở chi tiết và nhảy tới trang có chữ ký; bấm lần nữa thì thu lại
                        self.mo_chu_ky = if mo { None } else { xem.map(|f| (f, i)) };
                        if !mo {
                            self.vt.den_chu_ky(c.trang, i);
                        }
                    }
                    if !mo {
                        continue;
                    }
                    egui::Frame::new().inner_margin(egui::Margin { left: 22, right: 4, top: 4, bottom: 10 }).show(ui, |ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(8.0, 5.0);
                        ui.horizontal(|ui| {
                            egui::Frame::new().fill(mau.gamma_multiply(0.14)).corner_radius(10).inner_margin(egui::Margin::symmetric(8, 2)).show(ui, |ui| {
                                ui.label(RichText::new(c.ket_luan).font(font(12.0, false)).color(mau));
                            });
                            if let Some(t) = c.trang {
                                ui.label(RichText::new(format!("trang {t}")).font(font(12.5, false)).color(kieu::CHU_PHU));
                            }
                        });
                        let toan_ven = if c.toan_ven { ("Không đổi kể từ khi ký", kieu::XANH_LA) } else { ("Đã bị sửa sau khi ký", kieu::DO) };
                        for (k, v, mau_v) in [("Đơn vị", c.don_vi.as_str(), kieu::CHU), ("Thời điểm ký", c.thoi_gian.as_str(), kieu::CHU), ("Nguồn thời gian", c.nguon_gio.as_str(), kieu::CHU), ("Đơn vị cấp", c.noi_cap.as_str(), kieu::CHU), ("Toàn vẹn", toan_ven.0, toan_ven.1)] {
                            if v.is_empty() {
                                continue;
                            }
                            ui.horizontal_top(|ui| {
                                let (r, _) = ui.allocate_exact_size(egui::vec2(chu_de::khung(104.0), chu_de::khung(18.0)), Sense::hover());
                                ui.painter().text(r.left_center(), egui::Align2::LEFT_CENTER, k, font(12.5, false), kieu::CHU_PHU);
                                ui.add(egui::Label::new(RichText::new(v).font(font(12.5, false)).color(mau_v)).wrap());
                            });
                        }
                        if kieu::link(ui, "Xem đầy đủ ở tab Kiểm tra chữ ký →", kieu::XANH_CHU).clicked() {
                            sang_kiem_tra = true;
                        }
                    });
                }
            },
        );
        if sang_kiem_tra {
            self.tab = Tab::KiemTra;
        }
    }

    /// Thẻ "Dấu và thông tin": kiểu hiển thị, xem trước dấu, người ký và nút mở popup sửa dấu / chọn chứng thư.
    fn the_dau(&mut self, ui: &mut egui::Ui, cfg: &mut CauHinhKySo, nguoi: &thiet_ke_dau::NguoiXem) {
        let ho_ten = nguoi.ten.as_str();
        let khoa_ui = self.dang_chay() || self.co_hop();
        let mut mo_hop = false;
        let mut doi = false;
        let co_chung = self.vt.bo.chung.co_mm;
        let mut co_moi: Option<(f64, f64)> = None;
        kieu::the(ui, "", "Dấu và thông tin", |_| {}, |ui| {
            ui.add_enabled_ui(!khoa_ui, |ui| {
                // Nhãn hai hàng rộng bằng nhau để hai ô chọn thẳng hàng và cùng bề rộng
                let nhan = |ui: &mut egui::Ui, chu: &str| {
                    let (r, _) = ui.allocate_exact_size(egui::vec2(chu_de::khung(56.0), chu_de::khung(26.0)), Sense::hover());
                    ui.painter().text(egui::pos2(r.left(), r.center().y), egui::Align2::LEFT_CENTER, chu, font(13.5, false), kieu::CHU);
                };
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    nhan(ui, "Hiển thị");
                    let mut m = cfg.hien_thi;
                    egui::ComboBox::from_id_salt("ks_kieu_hien").width(ui.available_width()).selected_text(ten_hien_thi(m)).truncate().show_ui(ui, |ui| {
                        for k in [SignatureMode::ImageAndText, SignatureMode::Image, SignatureMode::Text, SignatureMode::Hidden] {
                            ui.selectable_value(&mut m, k, ten_hien_thi(k));
                        }
                    });
                    if m != cfg.hien_thi {
                        cfg.hien_thi = m;
                        doi = true;
                    }
                });
                // Mẫu dấu: chọn là đổi cả thiết kế (cỡ khung, các dòng, phông · cỡ · kiểu chữ…), không cần mở popup
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    nhan(ui, "Mẫu");
                    let mut chon: Option<usize> = None;
                    egui::ComboBox::from_id_salt("ks_mau_dau_phai").width(ui.available_width()).selected_text(ten_mau_dang_dung(cfg, co_chung)).truncate().show_ui(ui, |ui| {
                        for (i, m) in cfg.mau_dau.iter().enumerate() {
                            if ui.selectable_label(m.ten == cfg.mau_dau_chon, &m.ten).clicked() {
                                chon = Some(i);
                            }
                        }
                    });
                    if let Some(m) = chon.and_then(|i| cfg.mau_dau.get(i).cloned()) {
                        m.ap(cfg);
                        co_moi = Some(m.co_mm);
                        doi = true;
                    }
                });
            });
            if let Some(co) = co_moi {
                self.vt.dat_co(co);
            }
            // Xem trước đúng bố cục của dấu, theo tỉ lệ khung dấu chung; bấm để mở popup sửa
            let co = self.vt.bo.chung.co_mm;
            let rong = ui.available_width();
            let cao = (rong * (co.1 / co.0) as f32).clamp(48.0, 150.0);
            let (o, xem) = ui.allocate_exact_size(egui::vec2(rong, cao), if khoa_ui { Sense::hover() } else { Sense::click_and_drag() });
            if cfg.hien_thi_hieu_luc() == SignatureMode::Hidden {
                ui.painter().rect_filled(o, 8.0, kieu::NEN);
                ui.painter().text(o.center(), egui::Align2::CENTER_CENTER, "Ẩn hết: vẫn ký số, không in gì lên trang", font(12.5, false), kieu::CHU_PHU);
            } else {
                let k = (o.width() / co.0 as f32).min(o.height() / co.1 as f32);
                let d = Rect::from_center_size(o.center(), egui::vec2(co.0 as f32 * k, co.1 as f32 * k));
                thiet_ke_dau::ve_caro(ui, d);
                ui.painter().rect_stroke(d, 0.0, Stroke::new(1.0, kieu::VIEN_KHUNG), StrokeKind::Inside);
                self.tk.ve_mau(ui, d, k * 25.4 / 72.0, cfg, nguoi);
            }
            xem.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, !khoa_ui, "Xem trước dấu"));
            // Kéo ô xem trước thả vào trang: đặt dấu ở chỗ thả. Trong lúc kéo, bản dấu đi theo con trỏ.
            let keo_duoc = cfg.hien_thi_hieu_luc() != SignatureMode::Hidden && self.chay.xem.is_some();
            if keo_duoc && xem.dragged() {
                if let Some(tro) = ui.ctx().pointer_latest_pos() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                    let s = self.vt.px_moi_pt();
                    let co_pt = (co.0 as f32 * 72.0 / 25.4, co.1 as f32 * 72.0 / 25.4);
                    let d = Rect::from_center_size(tro, egui::vec2(co_pt.0 * s, co_pt.1 * s));
                    let lop = egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("ks_keo_dau"));
                    let mut con = ui.new_child(egui::UiBuilder::new().layer_id(lop).max_rect(d));
                    con.set_clip_rect(ui.ctx().content_rect());
                    con.painter().rect(d, 0.0, Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 200), Stroke::new(1.5, kieu::XANH), StrokeKind::Outside);
                    self.tk.ve_mau(&con, d, s, cfg, nguoi);
                }
            }
            if keo_duoc && xem.drag_stopped() {
                self.vt.tha_dau(ui.ctx().pointer_latest_pos());
                ui.ctx().request_repaint();
            }
            if xem.on_hover_text("Bấm để sửa mẫu dấu · kéo thả vào trang để thêm dấu").on_hover_cursor(egui::CursorIcon::Grab).clicked() {
                mo_hop = true;
            }
            ui.horizontal(|ui| {
                let da = self.da_ket_noi();
                let (chu, mau) = if ho_ten.is_empty() { ("Chưa có chứng thư", kieu::CHU_PHU) } else if da { ("Đã kết nối", Color32::from_rgb(0x1E, 0x4F, 0x18)) } else { ("Chưa kết nối", kieu::CHU_PHU) };
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new(chu).font(font(13.0, false)).color(mau));
                    let (c, _) = ui.allocate_exact_size(egui::vec2(8.0, 8.0), Sense::hover());
                    if !da {
                        ui.painter().circle_stroke(c.center(), 3.5, Stroke::new(1.3, kieu::CHU_MO));
                    } else {
                        ui.painter().circle_filled(c.center(), 4.0, kieu::XANH_LA);
                    }
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.add(egui::Label::new(RichText::new(ho_ten).font(font(14.0, false)).color(kieu::CHU)).truncate());
                    });
                });
            });
            if kieu::nut_rong(ui, None, "Sửa dấu và kết nối…", KieuNut::Thuong, !khoa_ui, ui.available_width()).clicked() {
                mo_hop = true;
            }
        });
        self.cfg_doi |= doi;
        if mo_hop {
            self.hop_dau = true;
        }
    }

    /// Popup "Thiết kế dấu": bên trái là vùng xem dấu và khung "Chứng thư số" (chọn chứng thư, PIN, kết nối); bên
    /// phải là khung "Mẫu" (chọn / lưu / cập nhật / xoá mẫu, ảnh trong dấu, thông tin hiển thị). Vạch giữa kéo được.
    /// "Đóng" giữ thiết kế đang có và chỉ bấm được khi thiết kế đã nằm trong một mẫu; nút ✕ (hoặc Esc) đóng và trả
    /// thiết kế về như lúc mở, nhưng giữ các mẫu đã lưu.
    pub(super) fn hop_sua_dau(&mut self, ctx: &egui::Context, cfg: &mut CauHinhKySo, nguon: &Arc<dyn NguonKhoa>) {
        if !self.hop_dau {
            // Popup tự đóng sau "Kết nối" rồi ký: giữ thiết kế đang có
            self.tk.goc = None;
            self.tk.chon = None;
            self.tk.ten_moi = None;
            self.tk.hoi_xoa = false;
            self.tk.thoi_sua_chu();
            return;
        }
        if self.tk.goc.is_none() {
            self.tk.goc = Some((cfg.clone(), self.vt.bo.clone()));
        }
        let man = ctx.content_rect();
        let rong = (man.width() - 48.0).min(1060.0);
        // Cao vừa nội dung cột phải (đo ở khung trước) để không phải cuộn; màn hình thấp thì dừng ở mép màn hình
        let cao = self.tk.cao_cot_phai.max(567.0).min(man.height() - 130.0).max(260.0).round();
        let rong_phai_toi_da = (rong - 380.0).clamp(300.0, 560.0);
        let rong_phai = self.tk.rong_phai.unwrap_or(400.0).clamp(300.0, rong_phai_toi_da).round();
        let rong_trai = rong - rong_phai - 1.0;
        let nguoi = self.nguoi_xem();
        let loi_font = self.loi_font(cfg);
        let khoa_ui = self.dang_chay() || self.chay.co_hop();
        let co_truoc = self.vt.bo.chung.co_mm;
        let mut co_mm = co_truoc;
        let (mut dong, mut doi) = (false, false);
        let mut keo_cot = 0.0_f32;
        let bam_x = std::cell::Cell::new(false);
        let kq = kieu::hop_ks_x(ctx, "ks_hop_dau", rong, "khung_ky", "Thiết kế dấu", Color32::WHITE, kieu::chu(), Some(&bam_x), |ui| {
            kieu::ap_kieu(ui);
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                ui.allocate_ui_with_layout(egui::vec2(rong_trai, cao), egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.set_width(rong_trai);
                    ui.set_height(cao);
                    egui::Frame::new().inner_margin(egui::Margin { left: 16, right: 16, top: 12, bottom: 12 }).show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        // Vùng xem dấu thấp lại, phần còn lại của cột dành cho Chứng thư số
                        let cao_trong = cao - 24.0;
                        let cao_ban = (cao_trong * 0.56).min(296.0);
                        ui.add_enabled_ui(!khoa_ui, |ui| {
                            doi |= self.tk.ban(ui, cfg, &mut co_mm, &nguoi, cao_ban);
                        });
                        ui.add_space(10.0);
                        let con = (cao_trong - (ui.cursor().top() - ui.max_rect().top())).max(96.0);
                        self.the_chung_thu(ui, cfg, nguon, con);
                    });
                });
                // Vạch giữa hai cột: kéo để đổi bề rộng cột phải
                let (vach, _) = ui.allocate_exact_size(egui::vec2(1.0, cao), Sense::hover());
                let keo = ui.interact(vach.expand2(egui::vec2(4.0, 0.0)), ui.scope_id().with("ks_hop_dau_keo"), Sense::drag());
                keo.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Splitter, true, "Kéo để đổi bề rộng cột"));
                let dang_keo = keo.hovered() || keo.dragged();
                ui.painter().rect_filled(if dang_keo { vach.expand2(egui::vec2(0.5, 0.0)) } else { vach }, 0.0, if dang_keo { kieu::nhan() } else { kieu::vien_khung() });
                if keo.dragged() {
                    keo_cot = keo.drag_delta().x;
                }
                keo.on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
                ui.allocate_ui_with_layout(egui::vec2(rong_phai, cao), egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.set_width(rong_phai);
                    let cuon = egui::ScrollArea::vertical().id_salt("ks_hop_dau_phai").max_height(cao).auto_shrink([false, false]).show(ui, |ui| {
                        egui::Frame::new().inner_margin(egui::Margin { left: 14, right: 14, top: 12, bottom: 14 }).show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 0.0;
                            doi |= self.khung_mau(ui, cfg, &mut co_mm, loi_font.as_deref(), khoa_ui);
                        });
                    });
                    let can = cuon.content_size.y.ceil();
                    if (can - self.tk.cao_cot_phai).abs() >= 1.0 {
                        self.tk.cao_cot_phai = can;
                        ui.ctx().request_repaint();
                    }
                });
            });
            crate::giao_dien::khung_hop::ke_ngang(ui, kieu::vien_khung());
            // Thiết kế chưa nằm trong mẫu nào, hoặc khác mẫu đang chọn: phải Cập nhật / Lưu mẫu mới rồi mới Đóng được
            let chua_luu = !cfg.mau_dau_dang_chon().is_some_and(|m| m.khop(cfg, co_mm));
            egui::Frame::new().inner_margin(egui::Margin::symmetric(20, 12)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    if kieu::link(ui, "Về mặc định", kieu::XANH_CHU).on_hover_text("Đưa thiết kế về mẫu mặc định của ứng dụng; giữ ảnh đang có").clicked() && !khoa_ui {
                        let m = mau_dau_san().swap_remove(0);
                        m.ap(cfg);
                        co_mm = m.co_mm;
                        doi = true;
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        dong = kieu::nut(ui, None, "Đóng", KieuNut::Thuong, !chua_luu)
                            .on_hover_text("Đóng cửa sổ; thiết kế đang có được dùng để ký")
                            .on_disabled_hover_text("Cần Cập nhật mẫu hoặc Lưu mẫu mới trước khi đóng (nút × ở góc: đóng và bỏ thay đổi)")
                            .clicked();
                        if chua_luu {
                            ui.label(RichText::new("Có thay đổi chưa lưu · bấm Cập nhật hoặc Lưu mẫu mới").font(font(12.5, false)).color(kieu::CAM_CHU));
                            let (c, _) = ui.allocate_exact_size(egui::vec2(8.0, 8.0), Sense::hover());
                            ui.painter().circle_filled(c.center(), 4.0, kieu::CAM);
                        }
                    });
                });
            });
        });
        if keo_cot != 0.0 {
            self.tk.rong_phai = Some((rong_phai - keo_cot).clamp(300.0, rong_phai_toi_da));
        }
        if co_mm != co_truoc {
            self.vt.dat_co(co_mm);
            cfg.dau_co_mm = co_mm;
        }
        self.cfg_doi |= doi;
        // `should_close` nhận phím Esc ngay khi được gọi nên chỉ gọi một lần
        let thoat = kq.should_close() || bam_x.get();
        if thoat && !dong {
            if let Some((mut c, bo)) = self.tk.goc.take() {
                // Bỏ các thay đổi của thiết kế, nhưng mẫu đã lưu / cập nhật / xoá trong popup thì giữ
                c.mau_dau = cfg.mau_dau.clone();
                c.lam_sach();
                if *cfg != c {
                    *cfg = c;
                    self.cfg_doi = true;
                }
                self.vt.bo = bo;
            }
        }
        if dong || thoat {
            self.hop_dau = false;
            self.tk.goc = None;
            self.tk.chon = None;
            self.tk.ten_moi = None;
            self.tk.hoi_xoa = false;
            self.tk.thoi_sua_chu();
        }
    }

    /// Khung "Mẫu" của popup: đầu khung chọn mẫu (kèm nút xoá, hỏi lại trước khi xoá); bên trong là ảnh trong dấu
    /// và thông tin hiển thị; đáy khung có "Lưu mẫu mới…" và "Cập nhật" (chỉ bấm được khi thiết kế khác mẫu đang
    /// chọn). Trả `true` khi cấu hình đổi.
    fn khung_mau(&mut self, ui: &mut egui::Ui, cfg: &mut CauHinhKySo, co_mm: &mut (f64, f64), loi_font: Option<&str>, khoa_ui: bool) -> bool {
        enum Viec {
            Ap(usize),
            DatTen,
            LaySan,
            Xoa,
            CapNhat,
            LuuTen(String),
            ThoiTen,
        }
        let vien_mau = if kieu::co_dien() { kieu::CD_VIEN_O } else { Color32::from_rgb(0xCF, 0xD6, 0xDE) };
        let mut doi = false;
        let mut viec: Option<Viec> = None;
        let dang = cfg.mau_dau_dang_chon().cloned();
        let da_sua = dang.as_ref().is_some_and(|m| !m.khop(cfg, *co_mm));
        let xoa_duoc = dang.is_some() && cfg.mau_dau.len() > 1;
        egui::Frame::new().fill(Color32::WHITE).stroke(Stroke::new(1.0, vien_mau)).corner_radius(kieu::goc(12, 3)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 0.0;
            // Đầu khung: "Mẫu" + ô chọn + xoá, hoặc câu hỏi xác nhận xoá
            egui::Frame::new().fill(if kieu::co_dien() { kieu::CD_NEN_DAI } else { Color32::from_rgb(0xEE, 0xF4, 0xFB) }).corner_radius(egui::CornerRadius { nw: kieu::goc(11, 2), ne: kieu::goc(11, 2), sw: 0, se: 0 }).inner_margin(egui::Margin::symmetric(12, 9)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.add_enabled_ui(!khoa_ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        ui.set_min_height(kieu::cao_nut());
                        if let Some(m) = dang.as_ref().filter(|_| self.tk.hoi_xoa && xoa_duoc) {
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if kieu::link(ui, "Thôi", kieu::XANH_CHU).clicked() {
                                    self.tk.hoi_xoa = false;
                                }
                                if kieu::nut(ui, None, "Xoá", KieuNut::Do, true).clicked() {
                                    viec = Some(Viec::Xoa);
                                }
                                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                    let cau = if m.la_san() { format!("Xoá mẫu \"{}\"? Lấy lại được ở cuối danh sách mẫu.", m.ten) } else { format!("Xoá mẫu \"{}\"? Không khôi phục được.", m.ten) };
                                    ui.add(egui::Label::new(RichText::new(cau).font(font(13.0, false)).color(kieu::DO_DAM)).truncate());
                                });
                            });
                            return;
                        }
                        ui.label(RichText::new("Mẫu").font(font(13.5, false)).color(kieu::chu()));
                        let rong = (ui.available_width() - 30.0).max(80.0);
                        egui::ComboBox::from_id_salt("ks_tk_mau").width(rong).selected_text(ten_mau_dang_dung(cfg, *co_mm)).truncate().show_ui(ui, |ui| {
                            for (san, ten_nhom) in [(true, "Mẫu đặt sẵn"), (false, "Mẫu của tôi")] {
                                let ds: Vec<usize> = (0..cfg.mau_dau.len()).filter(|i| cfg.mau_dau[*i].la_san() == san).collect();
                                if ds.is_empty() {
                                    continue;
                                }
                                ui.label(RichText::new(ten_nhom).font(font(11.5, false)).color(kieu::CHU_PHU));
                                for i in ds {
                                    if ui.selectable_label(cfg.mau_dau[i].ten == cfg.mau_dau_chon, &cfg.mau_dau[i].ten).clicked() {
                                        viec = Some(Viec::Ap(i));
                                    }
                                }
                            }
                            ui.separator();
                            if ui.selectable_label(false, "+ Tạo mẫu mới từ thiết kế này…").clicked() {
                                viec = Some(Viec::DatTen);
                            }
                            let thieu = cfg.mau_dau_san_thieu().len();
                            if thieu > 0 && ui.selectable_label(false, format!("Lấy lại {thieu} mẫu đặt sẵn đã xoá")).clicked() {
                                viec = Some(Viec::LaySan);
                            }
                        });
                        let xoa = ui.add_enabled(xoa_duoc, egui::Button::image(icon_svg::anh(ui.ctx(), "thung_rac", Some(kieu::CHU_PHU), egui::vec2(15.0, 15.0))).frame(false));
                        xoa.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, xoa_duoc, "Xoá mẫu"));
                        if xoa.on_hover_text("Xoá mẫu đang chọn…").on_disabled_hover_text(if dang.is_some() { "Phải còn ít nhất một mẫu" } else { "Thiết kế này chưa thuộc mẫu nào" }).clicked() {
                            self.tk.hoi_xoa = true;
                        }
                    });
                });
            });
            crate::giao_dien::khung_hop::ke_ngang(ui, vien_mau);
            ui.add_enabled_ui(!khoa_ui, |ui| {
                doi |= self.tk.the_anh(ui, cfg, *co_mm);
                thiet_ke_dau::ke_muc(ui);
                doi |= thiet_ke_dau::the_thong_tin(ui, cfg, loi_font);
            });
            crate::giao_dien::khung_hop::ke_ngang(ui, vien_mau);
            // Đáy khung: lưu mẫu
            egui::Frame::new().fill(if kieu::co_dien() { kieu::CD_NEN_DAI } else { Color32::from_rgb(0xF7, 0xF9, 0xFC) }).corner_radius(egui::CornerRadius { nw: 0, ne: 0, sw: kieu::goc(11, 2), se: kieu::goc(11, 2) }).inner_margin(egui::Margin::symmetric(12, 9)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if let Some(ten) = self.tk.ten_moi.as_mut() {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if kieu::link(ui, "Thôi", kieu::XANH_CHU).clicked() {
                                viec = Some(Viec::ThoiTen);
                            }
                            let luu = kieu::nut(ui, None, "Lưu mẫu", KieuNut::Chinh, true).clicked();
                            let r = ui.add(kieu::o_nhap(ten).char_limit(TEN_MAU_TOI_DA).hint_text("Tên mẫu mới").desired_width(ui.available_width()));
                            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Tên mẫu mới"));
                            if luu || (r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))) {
                                viec = Some(Viec::LuuTen(ten.trim().to_owned()));
                            }
                        });
                        return;
                    }
                    if kieu::nut(ui, None, "Lưu mẫu mới…", KieuNut::Thuong, !khoa_ui).on_hover_text("Lưu thiết kế đang có thành một mẫu mới, mẫu cũ giữ nguyên").clicked() {
                        viec = Some(Viec::DatTen);
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let chu_mo = if dang.is_some() { "Chưa có thay đổi nào so với mẫu" } else { "Thiết kế này chưa thuộc mẫu nào" };
                        if kieu::nut(ui, None, "Cập nhật", KieuNut::Chinh, da_sua && !khoa_ui).on_hover_text("Ghi các thay đổi vào mẫu đang chọn").on_disabled_hover_text(chu_mo).clicked() {
                            viec = Some(Viec::CapNhat);
                        }
                    });
                });
            });
        });
        match viec {
            None => {}
            Some(Viec::Ap(i)) => {
                if let Some(m) = cfg.mau_dau.get(i).cloned() {
                    m.ap(cfg);
                    *co_mm = m.co_mm;
                    (self.tk.ten_moi, self.tk.hoi_xoa, self.tk.chon) = (None, false, None);
                    doi = true;
                }
            }
            Some(Viec::DatTen) => {
                // Gợi ý tên: "<mẫu đang chọn> (2)", "(3)"… chưa trùng
                let goc = dang.as_ref().map_or("Mẫu của tôi", |m| m.ten.as_str());
                let ten = (2..).map(|n| format!("{goc} ({n})")).find(|t| !cfg.mau_dau.iter().any(|m| &m.ten == t)).unwrap_or_default();
                self.tk.ten_moi = Some(ten.chars().take(TEN_MAU_TOI_DA).collect());
                self.tk.hoi_xoa = false;
            }
            Some(Viec::ThoiTen) => self.tk.ten_moi = None,
            Some(Viec::LuuTen(ten)) => {
                if ten.is_empty() {
                    self.bao("Chưa nhập tên mẫu");
                } else if cfg.mau_dau.iter().any(|m| m.ten == ten) {
                    self.bao(format!("Đã có mẫu tên \"{ten}\" — chọn tên khác"));
                } else {
                    cfg.mau_dau.push(MauDau::tu_cau_hinh(&ten, cfg, *co_mm));
                    cfg.mau_dau_chon = ten.clone();
                    self.tk.ten_moi = None;
                    doi = true;
                    self.bao(format!("Đã lưu mẫu \"{ten}\""));
                }
            }
            Some(Viec::CapNhat) => {
                if let Some(m) = &dang {
                    let moi = MauDau::tu_cau_hinh(&m.ten, cfg, *co_mm);
                    if let Some(cu) = cfg.mau_dau.iter_mut().find(|x| x.ten == m.ten) {
                        *cu = moi;
                        doi = true;
                        self.bao(format!("Đã cập nhật mẫu \"{}\"", m.ten));
                    }
                }
            }
            Some(Viec::LaySan) => {
                let mut ds = cfg.mau_dau_san_thieu();
                let so = ds.len();
                ds.append(&mut cfg.mau_dau);
                cfg.mau_dau = ds;
                doi = true;
                self.bao(format!("Đã lấy lại {so} mẫu đặt sẵn"));
            }
            Some(Viec::Xoa) => {
                self.tk.hoi_xoa = false;
                if let Some(m) = dang.as_ref().filter(|_| xoa_duoc) {
                    cfg.mau_dau.retain(|x| x.ten != m.ten);
                    if let Some(dau) = cfg.mau_dau.first().cloned() {
                        dau.ap(cfg);
                        *co_mm = dau.co_mm;
                        self.bao(format!("Đã xoá mẫu \"{}\" · chuyển sang \"{}\"", m.ten, dau.ten));
                    }
                    doi = true;
                }
            }
        }
        doi
    }

    /// Hộp hỏi trước lần ghi đè đầu tiên: file gốc bị thay, không giữ bản sao.
    pub(super) fn hop_ghi_de(&mut self, ctx: &egui::Context, cfg: &CauHinhKySo) {
        if !self.hoi_ghi_de {
            return;
        }
        let n = self.so_se_ky();
        let mut chon: Option<bool> = None;
        let kq = kieu::hop_ks(ctx, "ks_hoi_ghi_de", 460.0, "canh_bao", "Ghi đè file gốc?", kieu::VANG_NEN, kieu::CAM_CHU, |ui| {
            egui::Frame::new().inner_margin(egui::Margin::symmetric(20, 16)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 8.0;
                ui.add(egui::Label::new(RichText::new(format!("{n} file gốc sẽ bị thay bằng bản đã ký. App không giữ bản sao file gốc.")).font(font(13.5, false)).color(kieu::chu())).wrap());
                ui.add(egui::Label::new(RichText::new("Bản đã ký là file gốc nối thêm chữ ký; chữ ký được kiểm lại rồi mới thay file. Muốn giữ file gốc thì chọn Ghi ra: Cạnh gốc.").font(font(13.0, false)).color(kieu::CHU_PHU)).wrap());
            });
            crate::giao_dien::khung_hop::ke_ngang(ui, kieu::vien_khung());
            egui::Frame::new().inner_margin(egui::Margin::symmetric(20, 12)).show(ui, |ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if kieu::nut(ui, None, "Ghi đè và ký", KieuNut::Chinh, true).clicked() {
                        chon = Some(true);
                    }
                    if kieu::nut(ui, None, "Huỷ", KieuNut::Thuong, true).clicked() {
                        chon = Some(false);
                    }
                });
            });
        });
        if kq.should_close() {
            chon = chon.or(Some(false));
        }
        match chon {
            Some(true) => {
                self.hoi_ghi_de = false;
                self.da_dong_y_ghi_de = true;
                self.bam_ky(cfg);
            }
            Some(false) => self.hoi_ghi_de = false,
            None => {}
        }
    }

    /// Hộp hỏi lại trước lần sửa trang đầu tiên trên một file đã có chữ ký.
    pub(super) fn hop_sua_trang(&mut self, ctx: &egui::Context) {
        let Some(viec) = self.hoi_sua_trang else { return };
        let so_ck = self.chay.xem.and_then(|i| self.ds.get(i)).map_or(0, |m| m.f.so_chu_ky);
        let (tieu_de, nut) = match viec {
            super::ViecTrang::Xoay(_) => ("Xoay trang của file đã ký?", "Vẫn xoay"),
            super::ViecTrang::Xoa(_) => ("Bỏ trang của file đã ký?", "Vẫn bỏ trang"),
        };
        let mut chon: Option<bool> = None;
        let kq = kieu::hop_ks(ctx, "ks_hoi_sua_trang", 460.0, "canh_bao", tieu_de, kieu::VANG_NEN, kieu::CAM_CHU, |ui| {
            egui::Frame::new().inner_margin(egui::Margin::symmetric(20, 16)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 8.0;
                ui.add(egui::Label::new(RichText::new(format!("File này đã có {so_ck} chữ ký. Xoay hoặc bỏ trang là sửa văn bản sau khi ký: trong file kết quả, các chữ ký cũ sẽ bị báo \"văn bản đã sửa sau khi ký\" (không còn toàn vẹn); chữ ký nằm trên trang bị bỏ cũng không còn hiện.")).font(font(13.5, false)).color(kieu::chu())).wrap());
                ui.add(egui::Label::new(RichText::new("File gốc trên đĩa không bị sửa; thay đổi chỉ áp vào file ký ra. Bấm Reset ở khối Lọc chữ ký để khôi phục.").font(font(12.5, false)).color(kieu::CHU_PHU)).wrap());
            });
            crate::giao_dien::khung_hop::ke_ngang(ui, kieu::vien_khung());
            egui::Frame::new().inner_margin(egui::Margin::symmetric(20, 12)).show(ui, |ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if kieu::nut(ui, None, nut, KieuNut::Chinh, true).clicked() {
                        chon = Some(true);
                    }
                    if kieu::nut(ui, None, "Huỷ", KieuNut::Thuong, true).clicked() {
                        chon = Some(false);
                    }
                });
            });
        });
        if kq.should_close() && chon.is_none() {
            chon = Some(false);
        }
        match chon {
            Some(true) => {
                self.hoi_sua_trang = None;
                self.ap_sua_trang(viec);
            }
            Some(false) => self.hoi_sua_trang = None,
            None => {}
        }
    }

    /// Thanh đáy: nút Ký số dưới cột phải (rộng `rong_phai`).
    fn thanh_duoi(&mut self, ui: &mut egui::Ui, cfg: &mut CauHinhKySo, rong_phai: f32) {
        let khoa_ui = self.dang_chay() || self.co_hop();
        let n = self.so_se_ky();
        let loi_font = self.loi_font(cfg);
        let ly_do_tat = if self.chung_thu.dang_tai() {
            Some("Đang tìm chứng thư…".to_owned())
        } else if self.chung_thu.chung_thu_chon().is_none() {
            Some("Chọn một chứng thư ký được".to_owned())
        } else if n == 0 {
            Some("Chưa có file nào để ký".to_owned())
        } else {
            loi_font
        };
        let o = ui.max_rect();
        let r_phai = Rect::from_min_max(egui::pos2(o.right() - rong_phai, o.top()), o.max);
        let cd = kieu::co_dien();
        // Cổ điển: nút ở góc phải thanh đáy, rộng 150
        let rong_nut = if cd { (rong_phai - 16.0).min(150.0) } else { rong_phai - 40.0 };
        let o_nut = if cd { Rect::from_min_size(egui::pos2(o.right() - 8.0 - rong_nut, o.center().y - chu_de::khung(28.0) / 2.0), egui::vec2(rong_nut, chu_de::khung(28.0))) } else { Rect::from_center_size(r_phai.center(), egui::vec2(rong_nut, chu_de::khung(34.0))) };
        vung(ui, o_nut, |ui| {
            let nhan = format!("Ký số ({n})");
            let r = kieu::nut_cao_chinh(ui, &nhan, ly_do_tat.is_none() && !khoa_ui, rong_nut);
            let r = match &ly_do_tat {
                Some(l) => r.on_disabled_hover_text(l),
                None => r,
            };
            if r.clicked() {
                if let Some((i, so)) = self.thieu_dau() {
                    // Còn file đã chọn chưa có dấu: tới file đó, bật sẵn chế độ đặt dấu và nhắc
                    self.chay.xem = Some(i);
                    self.cuon_ds = true;
                    self.vt.dang_dat = true;
                    self.bao(format!("File này chưa có vùng ký: bấm vào trang để đặt dấu (còn {so} file chưa có dấu)"));
                } else if cfg.ra == OutputMode::Overwrite && !self.da_dong_y_ghi_de {
                    self.hoi_ghi_de = true;
                } else {
                    self.bam_ky(cfg);
                }
            }
        });
    }
}

fn ten_ghi_ra(k: OutputMode) -> &'static str {
    match k {
        OutputMode::Beside => "Cạnh gốc",
        OutputMode::Overwrite => "Ghi đè",
        OutputMode::Folder => "Thư mục",
    }
}

fn ten_hien_thi(k: SignatureMode) -> &'static str {
    match k {
        SignatureMode::Text => "Chỉ thông tin",
        SignatureMode::ImageAndText => "Dấu và thông tin",
        SignatureMode::Image => "Chỉ dấu",
        SignatureMode::Hidden => "Ẩn hết",
    }
}

/// Dải dọc `r` kéo được để đổi bề rộng cột; trả độ dời ngang (điểm màn) của khung hình này khi đang kéo.
fn tay_keo_cot(ui: &mut egui::Ui, r: Rect, ten: &str) -> Option<f32> {
    let ph = ui.interact(r, ui.scope_id().with(("ks_keo_cot", ten)), Sense::drag());
    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Splitter, true, ten));
    if ph.hovered() || ph.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
        ui.painter().vline(r.center().x, r.y_range().shrink(12.0), Stroke::new(2.0, kieu::XANH.gamma_multiply(if ph.dragged() { 1.0 } else { 0.45 })));
    }
    ph.dragged().then(|| ph.drag_delta().x).filter(|d| *d != 0.0)
}

fn mau_ket_luan(n: NhomKq) -> Color32 {
    match n {
        NhomKq::HopLe => kieu::XANH_LA,
        NhomKq::KhongHopLe => kieu::DO,
        NhomKq::ChuaXacDinh => kieu::CAM,
        NhomKq::KhongCoChuKy => kieu::CHU_MO,
    }
}

/// Chấm trạng thái của dòng file ở `tam`: ✓ khi đã ký xong, ! đỏ khi lỗi; còn lại theo kết luận chữ ký đã có trong
/// file (vòng xám = đang kiểm, không vẽ gì = file không có chữ ký).
fn ve_dau_trang_thai(ui: &egui::Ui, tam: egui::Pos2, m: &super::MucFile) {
    match (m.loai(), m.nhom_ck) {
        (Loai::Xong, _) => icon_svg::ve(ui, Rect::from_center_size(tam, egui::vec2(12.0, 12.0)), "tt_xong", None),
        (Loai::Loi, _) => {
            ui.painter().circle_filled(tam, 5.5, kieu::DO);
            ui.painter().text(tam, egui::Align2::CENTER_CENTER, "!", font(9.0, true), Color32::WHITE);
        }
        (_, None) => {
            ui.painter().circle_stroke(tam, 4.0, Stroke::new(1.3, kieu::VIEN));
        }
        (_, Some(NhomKq::HopLe)) => {
            ui.painter().circle_filled(tam, 4.0, kieu::XANH_LA);
        }
        (_, Some(NhomKq::KhongHopLe)) => {
            ui.painter().circle_filled(tam, 4.0, kieu::DO);
        }
        (_, Some(NhomKq::ChuaXacDinh)) => {
            ui.painter().circle_filled(tam, 4.0, kieu::CAM);
        }
        (_, Some(NhomKq::KhongCoChuKy)) => {}
    }
}

/// Một dòng file; trả (bấm ô tick, bấm dòng để xem).
fn ve_dong_file(ui: &mut egui::Ui, m: &super::MucFile, dang_xem: bool, khoa: bool, de_chu_ky: Option<u32>) -> (bool, bool) {
    let (r_ngoai, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), cao_dong()), Sense::hover());
    let cd = kieu::co_dien();
    // Cổ điển: dòng liền, không bo, không kẻ
    let r = if cd { r_ngoai } else { r_ngoai.shrink2(egui::vec2(8.0, 1.0)) };
    let ph_dong = ui.interact(r, ui.scope_id().with(("ks_dong", &m.f.duong_dan)), if khoa { Sense::hover() } else { Sense::click() });
    let o_tick = Rect::from_min_size(egui::pos2(r.left() + 4.0, r.top()), egui::vec2(26.0, r.height()));
    let ph_tick = ui.interact(o_tick, ui.scope_id().with(("ks_tick", &m.f.duong_dan)), if khoa || m.f.khong_doc_duoc { Sense::hover() } else { Sense::click() });
    ph_tick.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, !khoa && !m.f.khong_doc_duoc, m.chon, m.ten_cuoi()));
    ph_dong.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, !khoa, format!("Xem {}", m.ten_cuoi())));
    let re = (ph_dong.hovered() || ph_tick.hovered()) && !khoa;
    if dang_xem {
        ui.painter().rect_filled(r, if cd { 0.0 } else { 8.0 }, if cd { kieu::CD_CHON } else { kieu::NEN_DONG_CHON });
    } else if re {
        ui.painter().rect_filled(r, if cd { 0.0 } else { 8.0 }, if cd { kieu::CD_NEN_DAI } else { kieu::NEN_DONG_RE });
    }
    kieu::o_tick(ui, o_tick, m.chon, khoa || m.f.khong_doc_duoc);
    let loi = matches!(m.tt, TrangThaiFile::Loi(_));
    let mau = if loi { kieu::DO } else { kieu::CHU };
    let so = if m.f.so_trang > 0 { m.f.so_trang.to_string() } else { "–".to_owned() };
    ui.painter().text(egui::pos2(r.right() - 10.0, r.center().y), egui::Align2::RIGHT_CENTER, so, font(13.5, false), kieu::CHU_PHU);
    let dau_x = r.right() - 46.0;
    // ⚠ khi dấu sắp đặt đè lên một chữ ký đã có trong file
    let rong_canh_bao = if de_chu_ky.is_some() { 20.0 } else { 0.0 };
    if let Some(trang) = de_chu_ky {
        let o = Rect::from_center_size(egui::pos2(dau_x - 20.0, r.center().y), egui::vec2(14.0, 14.0));
        let chu = format!("Dấu đè lên chữ ký đã có ở trang {trang}");
        let ph = ui.interact(o.expand(3.0), ui.scope_id().with(("ks_de", &m.f.duong_dan)), Sense::hover());
        ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, &chu));
        icon_svg::ve_net(ui, o, "canh_bao", None, 1.6);
        ph.on_hover_text(format!("{chu}. Dời dấu sang chỗ trống để không che chữ ký cũ."));
    }
    let g = crate::app::trang_chu::cat(ui.painter(), m.ten_cuoi(), font(13.5, false), mau, (dau_x - 12.0 - rong_canh_bao - (r.left() + 36.0)).max(20.0), true);
    ui.painter().galley(egui::pos2(r.left() + 36.0, r.center().y - g.size().y / 2.0), g, Color32::PLACEHOLDER);
    ve_dau_trang_thai(ui, egui::pos2(dau_x, r.center().y), m);
    // Rê chuột: thư mục chứa file (danh sách chỉ hiện tên file), kèm lý do nếu ký lỗi
    let thu_muc = m.f.duong_dan.parent().map(|p| p.display().to_string()).unwrap_or_default();
    match &m.tt {
        TrangThaiFile::Loi(ly_do) => ph_dong.clone().on_hover_text(format!("{ly_do}\n{thu_muc}")),
        _ => ph_dong.clone().on_hover_text(thu_muc),
    };
    (ph_tick.clicked(), ph_dong.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() && !ph_tick.hovered())
}
