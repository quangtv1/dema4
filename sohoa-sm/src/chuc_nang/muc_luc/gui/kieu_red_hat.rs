//! Khung màn làm việc Sinh mục lục ở mẫu Red Hat Console: nền xám, các khối là tấm trắng bo góc cách nhau `khe`
//! (hai dòng đầu vào, cột trái với hàng tab, khung xem trang, thanh dưới), nút viên thuốc, phông Red Hat. Việc xử lý giống
//! bản Cổ điển (`ve_lam_viec`); chỉ phần vẽ khung khác. Bảng biến, hàng hồ sơ và trang mô phỏng dùng lại hàm sẵn có.

use std::f32::consts::{FRAC_PI_2, PI};
use std::path::Path;
use std::sync::atomic::Ordering;

use eframe::egui::{self, Align, Color32, Margin, Rect, RichText, Sense, Stroke, StrokeKind};

use super::{chon_file_nen, luu_file_nen, mui_ten_chon, rut_gon_trai, ten_mau, ManMucLuc, Tab, DUOI_BIEN_MUC};
use crate::chuc_nang::muc_luc::core::{khop, mau};
use crate::chung::cau_hinh::{CauHinhMucLuc, RONG_TRAI_ML};
use crate::giao_dien::bang_kieu;
use crate::giao_dien::bieu_tuong::{self, BieuTuong};
use crate::giao_dien::chu_de;
use crate::giao_dien::cot_trai;
use crate::giao_dien::dinh_dang::so_nguyen;
use crate::giao_dien::hop_thuc_hien::nut_do;
use crate::giao_dien::icon_svg;
use crate::giao_dien::rh::{self, KieuNut};

const RONG_NHAN: f32 = 104.0;
const CAO_O: f32 = 34.0;
const RONG_TANG_GIAM: f32 = 16.0;

/// Panel cột trái: mở rộng = kéo đổi bề rộng; thu gọn = cố định. `khe` nằm trong panel nên mép kéo rơi đúng khe giữa hai khối.
fn cot_trai_panel_rh(gon: bool, rong: f32, khe: f32) -> egui::Panel {
    let khung = egui::Frame::new().inner_margin(Margin { right: khe as i8, ..Margin::ZERO });
    if gon {
        egui::Panel::left("ml_trai_gon_rh").resizable(false).show_separator_line(false).exact_size(cot_trai::RONG_GON + khe).frame(khung)
    } else {
        egui::Panel::left("ml_trai_rh").resizable(true).show_separator_line(false).default_size(rong + khe).size_range(RONG_TRAI_ML.0 + khe..=RONG_TRAI_ML.1 + khe).frame(khung)
    }
}

/// Phủ màu nền `mau` lên phần thừa ở bốn góc của tấm `r` (bo `bo`): nội dung bên trong vẽ vuông, góc thừa bị che để ra góc bo.
fn che_goc(p: &egui::Painter, r: Rect, bo: f32, mau: Color32) {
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

/// Kiểu ô chọn (ComboBox) của Red Hat: nền trắng, viền xám, bo 6, cao bằng ô nhập.
fn kieu_o_chon_rh(ui: &mut egui::Ui) {
    ui.spacing_mut().interact_size.y = chu_de::khung(CAO_O);
    crate::giao_dien::widget::kieu_o_chon(ui, Color32::WHITE, Color32::from_rgb(0xc7, 0xc7, 0xc7));
    let w = &mut ui.visuals_mut().widgets;
    for v in [&mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
        v.corner_radius = egui::CornerRadius::same(6);
    }
    w.hovered.bg_stroke = Stroke::new(1.0, rh::CHU_MO);
}

/// Nút ✕ tròn xám ở cuối ô; true = vừa bấm.
fn nut_x_tron(ui: &mut egui::Ui, tam: egui::Pos2, id: egui::Id, tip: &str) -> bool {
    let o = Rect::from_center_size(tam, egui::vec2(18.0, 18.0));
    let ph = ui.interact(o, id, Sense::click());
    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tip));
    ui.painter().circle_filled(o.center(), 9.0, if ph.hovered() { rh::DO } else { rh::CHU_MO });
    icon_svg::ve_net(ui, Rect::from_center_size(o.center(), egui::vec2(10.0, 10.0)), "rh_x", Some(Color32::WHITE), 2.4);
    ph.on_hover_text(tip).on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// Nhãn cố định đầu dòng đầu vào.
fn nhan_dong(ui: &mut egui::Ui, chu: &str) -> egui::Response {
    ui.allocate_ui_with_layout(egui::vec2(chu_de::khung(RONG_NHAN), chu_de::khung(CAO_O)), egui::Layout::left_to_right(Align::Center), |ui| {
        ui.set_min_width(chu_de::khung(RONG_NHAN));
        ui.label(RichText::new(chu).font(rh::chu(13.5)).color(rh::CHU))
    })
    .inner
}

/// Khung ô nhập đường dẫn rộng `rong`: nền trắng, viền xám, gạch chân mờ; trả vùng gõ và nút ✕ nếu `co_x`.
fn khung_o(ui: &mut egui::Ui, rong: f32, co_x: bool) -> (Rect, Rect) {
    let (r, _) = ui.allocate_exact_size(egui::vec2(rong, chu_de::khung(CAO_O)), Sense::hover());
    let p = ui.painter();
    p.rect(r, 6.0, Color32::WHITE, Stroke::new(1.0, Color32::from_rgb(0xc7, 0xc7, 0xc7)), StrokeKind::Inside);
    p.hline(r.x_range().shrink(5.0), r.bottom() - 0.5, Stroke::new(1.0, rh::CHU_MO));
    (Rect::from_min_max(r.min + egui::vec2(10.0, 0.0), egui::pos2(r.right() - if co_x { 34.0 } else { 10.0 }, r.bottom())), r)
}

impl ManMucLuc {
    /// Khung làm việc Red Hat: hai dòng đầu vào | cột trái (hàng tab + bảng) và khung xem trang | thanh dưới.
    pub(super) fn ve_lam_viec_rh(&mut self, ui: &mut egui::Ui, cfg: &CauHinhMucLuc) {
        let ctx = ui.ctx().clone();
        let bk = bang_kieu::bang(&ctx);
        let khe = bk.khe;
        // Khoảng cách giữa các khối do `khe` quyết định; trong mỗi khối giữ khoảng cách mặc định của giao diện
        let sp = ui.spacing().item_spacing;
        ui.spacing_mut().item_spacing.y = 0.0;
        bang_kieu::tam(ui, bk, Margin::symmetric(16, 10), false, |ui| {
            ui.spacing_mut().item_spacing = sp;
            self.hai_dong_rh(ui);
        });
        ui.add_space(khe);
        egui::Panel::bottom("ml_day_rh").show_separator_line(false).frame(egui::Frame::new().inner_margin(Margin { top: khe as i8, ..Margin::ZERO })).show(ui, |ui| {
            bang_kieu::tam(ui, bk, Margin::symmetric(20, 8), false, |ui| {
                ui.spacing_mut().item_spacing = sp;
                self.dong_day_rh(ui, cfg);
            });
        });
        egui::CentralPanel::default().frame(egui::Frame::new()).show(ui, |ui| {
            let du = self.du_lieu.is_some() && self.mau.is_some();
            if self.du_truoc != Some(du) {
                self.trai_gon = !du;
                self.du_truoc = Some(du);
            }
            let (gon, rong_cu) = (self.trai_gon, self.rong_trai);
            let trai = cot_trai_panel_rh(gon, rong_cu, khe).show(ui, |ui| {
                bang_kieu::tam(ui, bk, Margin::ZERO, true, |ui| {
                    ui.spacing_mut().item_spacing = sp;
                    if gon {
                        cot_trai::day(ui, "ml_day_gon", &mut String::new(), "", &mut self.trai_gon);
                    } else {
                        self.hang_tab_rh(ui);
                        self.sidebar(ui);
                    }
                });
            });
            let rong = (trai.response.rect.width() - khe).round();
            if !gon && !self.trai_gon && (rong - rong_cu).abs() >= 1.0 && !ctx.input(|i| i.pointer.any_down()) {
                self.rong_trai = rong;
                self.cfg_doi = true;
            }
            egui::CentralPanel::default().frame(egui::Frame::new()).show(ui, |ui| {
                let tam = ui.available_rect_before_wrap();
                bang_kieu::tam(ui, bk, Margin::ZERO, true, |ui| {
                    ui.spacing_mut().item_spacing = sp;
                    self.khung_phai(ui);
                });
                // Trang xem vẽ vuông tới mép: che góc để khớp bo của tấm
                che_goc(ui.painter(), tam, chu_de::bo_tam(), bk.nen);
            });
        });
    }

    /// Hai dòng đầu vào: File biên mục (Chọn · Sheet · Dòng tiêu đề · Xem 10 dòng đầu) và Mẫu mục lục (Chọn · Lưu mẫu · Ghép biến…).
    fn hai_dong_rh(&mut self, ui: &mut egui::Ui) {
        let khoa = self.sinh.is_some();
        let f = rh::dam(13.0);
        let rong_nut = |ui: &egui::Ui, chu: &str, icon: bool| rh::rong_nut(ui.painter(), chu, &f, icon.then_some(15.0), 14.0);
        let (khe_x, so_o) = (10.0, chu_de::khung(CAO_O));
        ui.spacing_mut().item_spacing.x = khe_x;
        ui.horizontal(|ui| {
            ui.set_min_height(so_o);
            let nhan = nhan_dong(ui, "File biên mục:");
            let rong_sheet = chu_de::khung(170.0);
            let rong_so = chu_de::khung(66.0);
            let nhan_dong_td = ui.painter().layout_no_wrap("Dòng tiêu đề".into(), rh::chu(13.5), rh::CHU_PHU).size().x;
            let phai = rong_nut(ui, "Chọn", true) + rong_sheet + nhan_dong_td + rong_so + rong_nut(ui, "Xem 10 dòng đầu", false) + 5.0 * khe_x;
            let rong_o = (ui.available_width() - phai).max(120.0);
            let co_x = !khoa && !self.file.is_empty();
            let (vung, r) = khung_o(ui, rong_o, co_x);
            let o = egui::TextEdit::singleline(&mut self.file).frame(egui::Frame::NONE).font(rh::chu(13.5)).hint_text("Chọn file Excel (.xlsx .xlsb .xls) hoặc CSV").align(egui::Align2::LEFT_CENTER);
            let ph = ui.add_enabled_ui(!khoa, |ui| ui.put(vung, o)).inner.labelled_by(nhan.id);
            self.dang_go = ph.has_focus();
            if ph.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && !self.file.trim().is_empty() {
                self.doc_du_lieu(Some(ui.ctx()), None);
            }
            if co_x && nut_x_tron(ui, egui::pos2(r.right() - 18.0, r.center().y), ui.scope_id().with("ml_xoa_file"), "Xoá đường dẫn") {
                self.xoa_file();
            }
            if rh::nut_xep(ui, "Chọn", Some("rh_thu_muc"), KieuNut::Vien, !khoa && self.chon_file.is_none(), 32.0).clicked() {
                self.chon_file = Some(chon_file_nen(&self.file, ui.ctx(), "Chọn file biên mục", DUOI_BIEN_MUC));
            }
            // Ô sheet: chưa đọc file → mờ, chữ gợi ý "Chọn sheet"
            let co = self.du_lieu.is_some();
            let ds: Vec<String> = self.du_lieu.as_ref().map(|d| d.ds_sheet.clone()).unwrap_or_default();
            let hien = self.du_lieu.as_ref().map(|d| d.sheet.clone()).unwrap_or_default();
            let mut chon = None;
            ui.add_enabled_ui(!khoa && co, |ui| {
                kieu_o_chon_rh(ui);
                egui::ComboBox::from_id_salt("ml_sheet")
                    .icon(mui_ten_chon)
                    .width(rong_sheet - 14.0)
                    .selected_text(if hien.is_empty() { RichText::new("Chọn sheet").color(rh::CHU_MO) } else { RichText::new(hien.clone()) })
                    .show_ui(ui, |ui| {
                        for s in &ds {
                            if ui.selectable_label(*s == hien, s).clicked() {
                                chon = Some(s.clone());
                            }
                        }
                    })
                    .response
                    .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, co, "Sheet"));
            });
            if let Some(s) = chon {
                self.doc_du_lieu(Some(ui.ctx()), Some(s));
            }
            let nhan_td = ui.label(RichText::new("Dòng tiêu đề").font(rh::chu(13.5)).color(rh::CHU_PHU));
            let (chot, o_so) = self.o_so_dong_rh(ui, !khoa, rong_so);
            o_so.labelled_by(nhan_td.id);
            if chot && !self.file.trim().is_empty() {
                let sheet = self.du_lieu.as_ref().map(|d| d.sheet.clone());
                self.doc_du_lieu(Some(ui.ctx()), sheet);
            }
            let co_dau = !self.dong_dau.is_empty();
            let kieu = if self.xem_dong { KieuNut::VienXanh } else { KieuNut::Vien };
            let ph = rh::nut_xep(ui, "Xem 10 dòng đầu", None, kieu, co_dau, 32.0);
            if ph.on_hover_text("Xem 10 dòng đầu sheet — dòng tô nền là Dòng tiêu đề, dữ liệu lấy từ dòng sau nó").on_disabled_hover_text("Chọn file biên mục trước").clicked() {
                self.xem_dong = !self.xem_dong;
            }
        });
        if self.xem_dong && !self.dong_dau.is_empty() {
            Self::xem_dong_dau(ui, &self.dong_dau, self.dong_tieu_de());
        }
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.set_min_height(so_o);
            let nhan_mau = nhan_dong(ui, "Mẫu mục lục:");
            let rieng = !self.mau_chon.is_empty() && self.mau_chon.parse::<usize>().is_err();
            let co_link = !self.mau_chon.is_empty() && !rieng;
            let rong_link = if co_link { ui.painter().layout_no_wrap("Lưu mẫu".into(), rh::chu(13.0), rh::CHU).size().x + khe_x } else { 0.0 };
            let phai = rong_nut(ui, "Chọn", true) + rong_link + rong_nut(ui, "Ghép biến…", false) + 3.0 * khe_x;
            let rong_o = (ui.available_width() - phai).max(120.0);
            let hien = if rieng { rut_gon_trai(ui, &self.mau_chon, rong_o - 60.0) } else { ten_mau(&self.mau_chon) };
            let mut chon = None;
            let mut xoa_mau = false;
            let (vung, r) = khung_o(ui, rong_o, !self.mau_chon.is_empty());
            // Ô mẫu: bấm cả ô mở danh sách mẫu có sẵn; chữ vẽ đè lên, ✕ ở cuối ô bỏ mẫu
            let combo_r = ui
                .add_enabled_ui(!khoa, |ui| {
                    ui.scope_builder(egui::UiBuilder::new().max_rect(r), |ui| {
                        kieu_o_chon_rh(ui);
                        ui.visuals_mut().widgets.inactive.bg_stroke = Stroke::NONE;
                        ui.visuals_mut().widgets.hovered.bg_stroke = Stroke::NONE;
                        ui.visuals_mut().widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
                        ui.visuals_mut().widgets.hovered.weak_bg_fill = Color32::TRANSPARENT;
                        egui::ComboBox::from_id_salt("ml_mau")
                            .icon(|_, _, _, _| {})
                            .width(r.width() - 1.0)
                            .selected_text(RichText::new(if self.mau_chon.is_empty() { String::new() } else { hien.clone() }).font(rh::chu(13.5)))
                            .show_ui(ui, |ui| {
                                for (i, (ten, _)) in mau::MAU_CO_SAN.iter().enumerate() {
                                    let ma = (i + 1).to_string();
                                    if ui.selectable_label(self.mau_chon == ma, *ten).clicked() {
                                        chon = Some(ma);
                                    }
                                }
                                if rieng {
                                    let _ = ui.selectable_label(true, ten_mau(&self.mau_chon));
                                }
                            })
                            .response
                    })
                    .inner
                })
                .inner;
            let combo_r = combo_r.labelled_by(nhan_mau.id);
            if self.mau_chon.is_empty() {
                ui.painter().text(egui::pos2(vung.left(), r.center().y), egui::Align2::LEFT_CENTER, ten_mau(""), rh::chu(13.5), rh::CHU_MO);
            } else if rieng {
                combo_r.on_hover_text(self.mau_chon.as_str());
            }
            if !self.mau_chon.is_empty() && !khoa {
                xoa_mau = nut_x_tron(ui, egui::pos2(r.right() - 18.0, r.center().y), ui.scope_id().with("ml_bo_mau"), "Bỏ mẫu");
            }
            if xoa_mau {
                self.bo_mau();
                self.ap_rang_buoc();
            }
            if let Some(ma) = chon {
                self.mau_chon = ma;
                self.cfg_doi = true;
                self.tab = Tab::Mau;
                self.nap_mau();
            }
            if rh::nut_xep(ui, "Chọn", Some("rh_thu_muc"), KieuNut::Vien, !khoa && self.chon_mau.is_none(), 32.0).on_hover_text("Chọn mẫu DOCX riêng của đơn vị").clicked() {
                self.chon_mau = Some(chon_file_nen(&self.mau_chon, ui.ctx(), "Chọn mẫu mục lục (DOCX)", &["docx"]));
            }
            if co_link {
                let g = ui.painter().layout_no_wrap("Lưu mẫu".into(), rh::chu(13.0), rh::CHU);
                let (o, _) = ui.allocate_exact_size(egui::vec2(g.size().x, chu_de::khung(CAO_O)), Sense::hover());
                let ph = rh::link(ui, egui::pos2(o.left(), o.center().y - g.size().y / 2.0), ui.scope_id().with("ml_luu_mau"), "Lưu mẫu", rh::chu(13.0));
                if ph.on_hover_text("Lưu mẫu đang chọn ra file DOCX — sửa trong Word rồi bấm Chọn để dùng làm mẫu riêng").clicked() && !khoa && self.luu_mau.is_none() {
                    let ten = format!("{}.docx", khop::ten_file_khong_dau(&ten_mau(&self.mau_chon)));
                    self.luu_mau = Some(luu_file_nen(&ten, ui.ctx()));
                }
            }
            let bat = !khoa && self.co_du_lieu();
            let ph = rh::nut_xep(ui, "Ghép biến…", None, KieuNut::VienXanh, bat, 32.0);
            if ph.on_hover_text("Chọn nguồn dữ liệu cho từng biến của mẫu").on_disabled_hover_text("Chọn file biên mục trước").clicked() {
                self.mo_hop_ghep();
            }
        });
    }

    /// Ô số Dòng tiêu đề rộng `rong`, cột ▲▼ bên phải; true khi giá trị đã chốt (rời ô / bấm tăng giảm) → đọc lại file.
    fn o_so_dong_rh(&mut self, ui: &mut egui::Ui, bat: bool, rong: f32) -> (bool, egui::Response) {
        let (r, _) = ui.allocate_exact_size(egui::vec2(rong, chu_de::khung(CAO_O)), Sense::hover());
        let nen = if bat { Color32::WHITE } else { rh::XAM };
        ui.painter().rect(r, 6.0, nen, Stroke::new(1.0, Color32::from_rgb(0xc7, 0xc7, 0xc7)), StrokeKind::Inside);
        let o_chu = Rect::from_min_max(r.min + egui::vec2(6.0, 1.0), egui::pos2(r.right() - RONG_TANG_GIAM - 4.0, r.bottom() - 1.0));
        let te = egui::TextEdit::singleline(&mut self.o_dong).frame(egui::Frame::NONE).font(rh::chu(13.5)).align(egui::Align2::RIGHT_CENTER).interactive(bat);
        // Ô chữ vẽ trong ui con (không chiếm chỗ thêm trong hàng)
        let mut con = ui.new_child(egui::UiBuilder::new().max_rect(o_chu).layout(egui::Layout::left_to_right(Align::Center)));
        let te = con.add_sized(o_chu.size(), te);
        let mut chot = te.lost_focus();
        let cot_x = r.right() - RONG_TANG_GIAM;
        ui.painter().vline(cot_x, r.y_range().shrink(4.0), Stroke::new(1.0, rh::VIEN_NHAT));
        let mau = if bat { rh::CHU_VUA } else { rh::CHU_MO };
        for (k, (ten, len)) in [("Tăng dòng tiêu đề", true), ("Giảm dòng tiêu đề", false)].into_iter().enumerate() {
            let o = Rect::from_min_size(egui::pos2(cot_x, r.top() + k as f32 * r.height() / 2.0), egui::vec2(RONG_TANG_GIAM, r.height() / 2.0));
            let ph = ui.interact(o, ui.scope_id().with(("ml_tang_giam_rh", k)), if bat { Sense::click() } else { Sense::hover() });
            ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, bat, ten));
            let c = o.center();
            let d = if len { -1.0 } else { 1.0 };
            let mau = if bat && ph.hovered() { rh::CHU } else { mau };
            ui.painter().add(egui::Shape::line(vec![c + egui::vec2(-3.0, -1.5 * d), c + egui::vec2(0.0, 1.5 * d), c + egui::vec2(3.0, -1.5 * d)], Stroke::new(1.3, mau)));
            if ph.clicked() {
                let n = self.dong_tieu_de();
                self.o_dong = if len { n + 1 } else { n.saturating_sub(1).max(1) }.to_string();
                chot = true;
            }
        }
        if te.has_focus() {
            ui.painter().rect_stroke(r, 6.0, Stroke::new(2.0, chu_de::nhan(ui.ctx()).chinh), StrokeKind::Inside);
        }
        (chot, te)
    }

    /// Hàng tab đầu cột trái: Mẫu (đã ghép / tổng biến) | Kết quả (số hồ sơ), gạch chân xanh lá màu chức năng ở tab đang
    /// chọn, nút thu gọn cột ở cuối hàng.
    fn hang_tab_rh(&mut self, ui: &mut egui::Ui) {
        let cao = chu_de::khung(42.0);
        let bk = bang_kieu::bang(ui.ctx());
        let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), cao), Sense::hover());
        ui.painter().hline(rect.x_range(), rect.bottom() - 0.5, Stroke::new(1.0, bk.vien_nhat));
        let co = self.co_du_lieu();
        let co_mau = self.mau.is_some();
        let (tong, chua) = self.mau.as_ref().map_or((0, 0), |m| (m.nhom.tong(), m.nhom.nhom.iter().flatten().filter(|b| m.nhom.loai(&self.rb, b) == super::bang_bien::Loai::ChuaGhep).count()));
        let phu_mau = if co { format!("{}/{} biến", tong - chua, tong) } else if co_mau { format!("{tong} biến") } else { String::new() };
        let phu_kq = if co { so_nguyen(self.kq.ho_so.len()) } else { String::new() };
        let mut x = rect.left() + 6.0;
        for (tab, ten, phu, bat) in [(Tab::Mau, "Mẫu", phu_mau, co_mau), (Tab::KetQua, "Kết quả", phu_kq, co)] {
            // Chưa có file: tab Mẫu là tab duy nhất xem được
            let chon = bat && (self.tab == tab || (tab == Tab::Mau && self.du_lieu.is_none()));
            let mau_ten = if !bat { rh::CHU_MO } else if chon { rh::CHU } else { rh::CHU_VUA };
            let g_ten = ui.painter().layout_no_wrap(ten.into(), rh::chu(13.5), mau_ten);
            let g_phu = ui.painter().layout_no_wrap(phu.clone(), rh::chu(12.0), rh::CHU_PHU);
            let rong = g_ten.size().x + if phu.is_empty() { 0.0 } else { 5.0 + g_phu.size().x } + 24.0;
            let r = Rect::from_min_size(egui::pos2(x, rect.top()), egui::vec2(rong, cao));
            let ph = ui.interact(r, ui.scope_id().with(("ml_tab_rh", tab == Tab::Mau)), if bat { Sense::click() } else { Sense::hover() });
            ph.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, bat, chon, ten));
            let p = ui.painter();
            if chon {
                p.rect_filled(Rect::from_min_max(egui::pos2(r.left() + 8.0, r.bottom() - 3.0), egui::pos2(r.right() - 8.0, r.bottom())), egui::CornerRadius { nw: 3, ne: 3, sw: 0, se: 0 }, rh::M_MUC_LUC.m);
            }
            let y = r.center().y;
            let (rong_ten, cao_ten) = (g_ten.size().x, g_ten.size().y);
            p.galley(egui::pos2(r.left() + 12.0, y - cao_ten / 2.0), g_ten, mau_ten);
            if !phu.is_empty() {
                p.galley(egui::pos2(r.left() + 12.0 + rong_ten + 5.0, y - g_phu.size().y / 2.0 + 1.0), g_phu, rh::CHU_PHU);
            }
            if ph.clicked() {
                self.tab = tab;
            }
            x += rong;
        }
        let o = Rect::from_center_size(egui::pos2(rect.right() - 20.0, rect.center().y), egui::vec2(28.0, 28.0));
        let ph = ui.interact(o, ui.scope_id().with("ml_thu_gon_rh"), Sense::click());
        ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Thu gọn cột trái"));
        if ph.hovered() {
            ui.painter().circle_filled(o.center(), 14.0, rh::NEN);
        }
        bieu_tuong::ve(ui.painter(), Rect::from_center_size(o.center(), egui::vec2(16.0, 16.0)), BieuTuong::ThuGon, if ph.hovered() { rh::CHU } else { rh::CHU_VUA });
        if ph.on_hover_text("Thu gọn cột trái — mở rộng vùng xem").on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            self.trai_gon = true;
        }
    }

    /// Thanh dưới: số hồ sơ · văn bản (hoặc tiến độ), nhãn kiểm tra, Kèm PDF, nút Sinh mục lục (đang sinh: Dừng).
    /// Chữ thường không đậm; số liệu chỉ khác màu.
    fn dong_day_rh(&mut self, ui: &mut egui::Ui, cfg: &CauHinhMucLuc) {
        let dang_sinh = self.sinh.is_some();
        let f = rh::dam(14.5);
        let rong_phai = if dang_sinh { rh::rong_nut(ui.painter(), "Dừng", &rh::chu(13.0), Some(15.0), 14.0) } else { rh::rong_nut(ui.painter(), "Sinh mục lục", &f, Some(16.0), 26.0) + 120.0 } + 24.0;
        let cao = chu_de::khung(38.0);
        ui.horizontal(|ui| {
            ui.set_min_height(cao);
            ui.spacing_mut().item_spacing.x = 18.0;
            let rong_trai = (ui.available_width() - rong_phai).max(40.0);
            ui.allocate_ui_with_layout(egui::vec2(rong_trai, cao), egui::Layout::left_to_right(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 14.0;
                self.chu_day_rh(ui, rong_trai);
            });
            ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                if let Some(s) = &self.sinh {
                    if nut_do(ui, "Dừng", Some("dung"), true, 38.0).on_hover_text("Dừng sau hồ sơ đang làm").clicked() {
                        s.dung.store(true, Ordering::Relaxed);
                    }
                    return;
                }
                let bat = self.co_the_sinh();
                let goi_y = if !self.co_du_lieu() { "Chọn file biên mục và mẫu trước".to_string() } else if let Some(l) = self.kq.loi.first() { l.clone() } else { format!("Ghi ra: {}", self.thu_muc_ra(cfg).display()) };
                let rong = rh::rong_nut(ui.painter(), "Sinh mục lục", &f, Some(16.0), 26.0);
                let (r, _) = ui.allocate_exact_size(egui::vec2(rong, cao), Sense::hover());
                let ph = rh::nut(ui, r, ui.scope_id().with("nut_sinh_rh"), "Sinh mục lục", Some(("chay_net", 16.0)), f.clone(), KieuNut::Chinh, bat);
                if ph.on_hover_text(goi_y).clicked() {
                    self.hop_xn_sinh = true;
                }
                ui.add(egui::Checkbox::new(&mut self.kem_pdf, RichText::new("Kèm PDF").font(rh::chu(13.5)))).on_hover_text("Ghi thêm PDF cạnh mỗi DOCX (cần cài Word hoặc LibreOffice)");
            });
        });
    }

    /// Phần chữ bên trái thanh dưới: kết quả lưu mẫu (15 giây) hoặc trạng thái + nhãn kiểm tra, vừa trong `rong`.
    fn chu_day_rh(&mut self, ui: &mut egui::Ui, rong: f32) {
        if self.sinh.is_none() {
            if let Some((kq, _)) = &self.da_luu_mau {
                match kq {
                    Ok(p) => {
                        ui.add(egui::Label::new(RichText::new(format!("Đã lưu mẫu {}: {}", ten_mau(&self.mau_chon), p.display())).font(rh::chu(13.5)).color(rh::CHU_VUA)).truncate());
                        if ui.link(RichText::new("Mở thư mục").font(rh::chu(13.5))).clicked() {
                            if let Some(cha) = p.parent().filter(|c| c != &Path::new("")) {
                                crate::giao_dien::chon_thu_muc::mo_bang_he_dieu_hanh(cha);
                            }
                        }
                    }
                    Err(e) => {
                        ui.add(egui::Label::new(RichText::new(format!("Không lưu được mẫu: {e}")).font(rh::chu(13.5)).color(rh::DO)).truncate());
                    }
                }
                return;
            }
        }
        let dinh_dang = |mau: Color32| egui::TextFormat { font_id: rh::chu(13.5), color: mau, ..Default::default() };
        let job = self.chu_trang_thai(&dinh_dang(rh::CHU_VUA), &dinh_dang(rh::CHU));
        let rong_chu = if job.text.is_empty() { 0.0 } else { ui.fonts_mut(|f| f.layout_job(job.clone())).size().x };
        if !job.text.is_empty() {
            ui.add(egui::Label::new(job).truncate());
        }
        let (chu, la_loi, hs_dau) = self.chu_kiem_tra();
        if chu.is_empty() {
            return;
        }
        let (nen, mau) = if la_loi { (Color32::from_rgb(0xfc, 0xe3, 0xe3), Color32::from_rgb(0xa3, 0x00, 0x00)) } else { (Color32::from_rgb(0xff, 0xf4, 0xcc), Color32::from_rgb(0x73, 0x48, 0x0b)) };
        let toi_da = (rong - rong_chu - 14.0 - 20.0).max(60.0);
        let g = rh::cat(ui.painter(), &chu, rh::chu(12.5), mau, toi_da, false);
        let cao = chu_de::khung(24.0);
        let (r, ph) = ui.allocate_exact_size(egui::vec2(g.size().x + 20.0, cao), if hs_dau.is_some() { Sense::click() } else { Sense::hover() });
        ui.painter().rect_filled(r, cao / 2.0, nen);
        ui.painter().galley(egui::pos2(r.left() + 10.0, r.center().y - g.size().y / 2.0), g, mau);
        let ph = ph.on_hover_text(&chu);
        if let Some(i) = hs_dau {
            if ph.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                self.tab = Tab::KetQua;
                self.hs = i;
            }
        }
    }
}
