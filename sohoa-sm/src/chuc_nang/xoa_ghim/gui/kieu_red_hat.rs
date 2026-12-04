//! Khung màn làm việc Xóa ghim ở mẫu Red Hat Console: nền xám, các khối là tấm trắng bo góc cách nhau `khe` (Danh sách,
//! thanh công cụ, khung Gốc / Đích, thanh dưới), nút viên thuốc, phông Red Hat. Bố cục và việc xử lý giống bản Cổ điển
//! (`ve_lam_viec`); chỉ phần vẽ khung và nút Thực hiện khác. Nội dung từng khối dùng lại hàm sẵn có.

use std::f32::consts::{FRAC_PI_2, PI};

use eframe::egui::{self, Color32, Margin, Rect, Sense};

use super::thiet_ke as tk;
use super::widget;
use super::{icon_svg, ManXoaGhim};
use crate::giao_dien::bang_kieu::{self, BangKieu};
use crate::giao_dien::chu_de;
use crate::giao_dien::rh::{self, KieuNut};

/// Che bốn góc của tấm `r` (bo `bo`) bằng màu nền `mau`: nội dung bên trong vẽ vuông, góc thừa bị phủ để ra góc bo.
pub(super) fn che_goc_bo(p: &egui::Painter, r: Rect, bo: f32, mau: Color32) {
    const BUOC: usize = 12;
    let bo = bo.min(r.width() / 2.0).min(r.height() / 2.0);
    if bo < 1.0 {
        return;
    }
    // (đỉnh góc vuông, tâm cung bo, góc bắt đầu của cung; màn hình có y hướng xuống)
    let goc = [
        (r.left_top(), egui::pos2(r.left() + bo, r.top() + bo), PI),
        (r.right_top(), egui::pos2(r.right() - bo, r.top() + bo), 1.5 * PI),
        (r.right_bottom(), egui::pos2(r.right() - bo, r.bottom() - bo), 0.0),
        (r.left_bottom(), egui::pos2(r.left() + bo, r.bottom() - bo), FRAC_PI_2),
    ];
    for (dinh, tam, dau) in goc {
        let mut luoi = egui::epaint::Mesh::default();
        luoi.colored_vertex(dinh, mau);
        for i in 0..=BUOC {
            let a = dau + FRAC_PI_2 * i as f32 / BUOC as f32;
            luoi.colored_vertex(tam + bo * egui::vec2(a.cos(), a.sin()), mau);
        }
        for i in 1..=BUOC as u32 {
            luoi.add_triangle(0, i, i + 1);
        }
        p.add(egui::Shape::mesh(luoi));
    }
}

impl ManXoaGhim {
    /// Khung làm việc Red Hat: Danh sách | (thanh công cụ, khung Gốc / Đích) | thanh dưới, mỗi khối một tấm.
    pub(super) fn ve_lam_viec_rh(&mut self, ui: &mut egui::Ui) {
        let bk = bang_kieu::bang(ui.ctx());
        let khe = bk.khe;
        // Khoảng cách giữa các khối do `khe` quyết định; trong mỗi khối giữ khoảng cách mặc định của giao diện
        let sp = ui.spacing().item_spacing;
        let nen = egui::Frame::new().fill(bk.nen).inner_margin(Margin::same(khe as i8));
        egui::CentralPanel::default().frame(nen).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            egui::Panel::bottom("xg_duoi_rh").show_separator_line(false).frame(egui::Frame::new().inner_margin(Margin { top: khe as i8, ..Margin::ZERO })).show(ui, |ui| {
                bang_kieu::tam(ui, bk, Margin::symmetric(20, 0), false, |ui| {
                    ui.spacing_mut().item_spacing = sp;
                    let (o, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), chu_de::khung(44.0)), Sense::hover());
                    self.thanh_duoi_trong(ui, o);
                });
            });
            self.danh_sach_rh(ui, bk, sp);
            egui::CentralPanel::default().frame(egui::Frame::new()).show(ui, |ui| {
                bang_kieu::tam(ui, bk, Margin::ZERO, false, |ui| {
                    ui.spacing_mut().item_spacing = sp;
                    if self.an_cong_cu {
                        self.thanh_mini(ui);
                    } else {
                        self.thanh_tren(ui);
                    }
                });
                ui.add_space(khe);
                self.khung_trang(ui);
            });
        });
    }

    /// Cột Danh sách là một tấm: kéo mép đổi rộng 200–520 (nhớ ở `rong_ds`), thu gọn thành dải dọc và mở lại. `khe` nằm
    /// trong panel nên mép kéo rơi đúng vào khe giữa hai khối.
    fn danh_sach_rh(&mut self, ui: &mut egui::Ui, bk: &BangKieu, sp: egui::Vec2) {
        let khe = bk.khe;
        let khung = egui::Frame::new().inner_margin(Margin { right: khe as i8, ..Margin::ZERO });
        if !self.ds_mo_rong() {
            egui::Panel::left("xg_ds_nho_rh").resizable(false).show_separator_line(false).exact_size(tk::kh(tk::DS_DAI_THU_NHO) + khe).frame(khung).show(ui, |ui| {
                bang_kieu::tam(ui, bk, Margin::ZERO, true, |ui| self.noi_dung_dai(ui));
            });
            return;
        }
        let rong = self.cfg.rong_ds.clamp(tk::DS_RONG_MIN, tk::DS_RONG_MAX);
        let kq = egui::Panel::left("xg_ds_rh").resizable(true).default_size(rong + khe).size_range(tk::DS_RONG_MIN + khe..=tk::DS_RONG_MAX + khe).show_separator_line(false).frame(khung).show(ui, |ui| {
            bang_kieu::tam(ui, bk, Margin::ZERO, true, |ui| {
                ui.spacing_mut().item_spacing = sp;
                self.than_ds(ui);
            });
        });
        self.nho_rong_ds(ui, (kq.response.rect.width() - khe).round());
    }

    /// Nút **Thực hiện (n)** ở thanh dưới: viên thuốc xanh, bấm mở hộp xác nhận; kèm nút ▾ "Chạy lại mọi file đã tick (k)".
    pub(super) fn nut_chay_rh(&mut self, ui: &mut egui::Ui) {
        let n = if self.thu_muc.is_some() { self.can_chay().len() } else { 0 };
        let k = self.chon_chay.iter().filter(|&&c| c).count();
        let duoc = n > 0 && self.chay.is_none();
        let chu = if self.thu_muc.is_some() { format!("Thực hiện ({n})") } else { "Thực hiện".to_string() };
        let f = rh::dam(14.5);
        let cao = chu_de::khung(32.0);
        let rong = rh::rong_nut(ui.painter(), &chu, &f, Some(16.0), 24.0);
        let (o, _) = ui.allocate_exact_size(egui::vec2(rong, cao), Sense::hover());
        let ph = rh::nut(ui, o, ui.scope_id().with("xg_chay_rh"), &chu, Some(("chay_net", 16.0)), f, KieuNut::Chinh, duoc);
        let goi_y = if self.thu_muc.is_none() { "Mở file hoặc thư mục trước".to_string() } else if n == 0 { "Mọi file đã tick đều đã xoá đúng vùng hiện tại".to_string() } else { format!("Thực hiện cho {n} file đã tick chưa xử lý / đã đổi cấu hình / mất kết quả") };
        if ph.on_hover_text(goi_y).clicked() {
            self.bam_chay(false);
        }
        if k == 0 {
            return;
        }
        let (o_mui, _) = ui.allocate_exact_size(egui::vec2(chu_de::khung(28.0), cao), Sense::hover());
        let mut con = ui.new_child(egui::UiBuilder::new().max_rect(o_mui));
        let nut = egui::Button::image(icon_svg::anh(ui.ctx(), "caret", None, egui::vec2(10.0, 10.0))).frame(false).min_size(o_mui.size());
        let cau_hinh = egui::containers::menu::MenuConfig::new().style(widget::kieu_drop);
        let (r, _) = egui::containers::menu::MenuButton::from_button(nut).config(cau_hinh).ui(&mut con, |ui| {
            let duoc_lai = self.chay.is_none();
            if ui.add_enabled_ui(duoc_lai, |ui| widget::dong_drop(ui, &format!("Chạy lại mọi file đã tick ({k})"), tk::cc(228.0))).inner.clicked() {
                self.bam_chay(true);
                ui.close();
            }
        });
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Tuỳ chọn chạy"));
    }
}
