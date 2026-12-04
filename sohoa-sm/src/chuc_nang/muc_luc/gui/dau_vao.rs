//! Hai dòng đầu vào của màn Sinh mục lục: file biên mục + sheet + dòng tiêu đề (bảng xem nhanh các dòng đầu),
//! mẫu mục lục + Ghép biến.

use std::path::Path;

use eframe::egui::{self, Align, Color32, Layout, Margin, Rect, RichText, Sense, Stroke};

use super::{chon_file_nen, kieu_o_chon, luu_file_nen, mui_ten_chon, rut_gon_trai, ten_mau, ManMucLuc, Tab, RONG_KHOI_PHAI, RONG_NHAN, RONG_NUT_XO, RONG_O_SO, RONG_TANG_GIAM};
use crate::chuc_nang::muc_luc::core::{khop, mau};
use crate::giao_dien::chu_de::{self, CHU, CHU_MO, CHU_PHU, NEN, VIEN, VIEN_NHAT};
use crate::giao_dien::widget::nut;

impl ManMucLuc {
    fn nhan_co_dinh(ui: &mut egui::Ui, chu: &str) -> egui::Response {
        ui.allocate_ui_with_layout(egui::vec2(chu_de::khung(RONG_NHAN), chu_de::khung(26.0)), Layout::left_to_right(Align::Center), |ui| {
            ui.set_min_width(chu_de::khung(RONG_NHAN));
            ui.label(chu)
        })
        .inner
    }

    /// Ô số Dòng tiêu đề có cột ▲▼ bên phải; trả về true khi giá trị đã chốt (rời ô / bấm tăng giảm) → đọc lại file.
    fn o_so_dong(&mut self, ui: &mut egui::Ui, bat: bool) -> (bool, egui::Response) {
        let (r, _) = ui.allocate_exact_size(egui::vec2(chu_de::khung(RONG_O_SO), chu_de::khung(26.0)), Sense::hover());
        let p = ui.painter().clone();
        p.rect_filled(r, 2.0, if bat { Color32::WHITE } else { NEN });
        let o_chu = Rect::from_min_max(r.min + egui::vec2(4.0, 1.0), egui::pos2(r.right() - RONG_TANG_GIAM - 4.0, r.bottom() - 1.0));
        // Ô chữ vẽ trong ui con (không chiếm chỗ thêm trong hàng)
        let mut con = ui.new_child(egui::UiBuilder::new().max_rect(o_chu).layout(Layout::left_to_right(Align::Center)));
        let te = con.add_sized(o_chu.size(), egui::TextEdit::singleline(&mut self.o_dong).frame(egui::Frame::NONE).align(egui::Align2::RIGHT_CENTER).interactive(bat));
        let mut chot = te.lost_focus();
        let cot = Rect::from_min_max(egui::pos2(r.right() - RONG_TANG_GIAM, r.top()), r.max);
        p.vline(cot.left(), r.y_range(), Stroke::new(1.0, VIEN_NHAT));
        let mau = if bat { Color32::from_gray(0x55) } else { CHU_MO };
        for (k, (ten, len)) in [("Tăng dòng tiêu đề", true), ("Giảm dòng tiêu đề", false)].into_iter().enumerate() {
            let o = Rect::from_min_size(egui::pos2(cot.left(), cot.top() + k as f32 * r.height() / 2.0), egui::vec2(RONG_TANG_GIAM, r.height() / 2.0));
            let ph = ui.interact(o, ui.scope_id().with(("ml_tang_giam", k)), if bat { Sense::click() } else { Sense::hover() });
            ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, bat, ten));
            if bat && ph.hovered() {
                p.rect_filled(o.shrink(1.0), 0.0, crate::giao_dien::chu_de::NUT_HOVER);
            }
            let c = o.center();
            let d = if len { -1.0 } else { 1.0 };
            p.add(egui::Shape::line(vec![c + egui::vec2(-3.0, -1.5 * d), c + egui::vec2(0.0, 1.5 * d), c + egui::vec2(3.0, -1.5 * d)], Stroke::new(1.2, mau)));
            if ph.clicked() {
                let n = self.dong_tieu_de();
                self.o_dong = if len { n + 1 } else { n.saturating_sub(1).max(1) }.to_string();
                chot = true;
            }
        }
        p.rect_stroke(r, 2.0, Stroke::new(1.0, if te.has_focus() { crate::giao_dien::chu_de::VIEN_TAB_CHON } else { VIEN }), egui::StrokeKind::Inside);
        (chot, te)
    }

    /// Bảng dưới dòng 1: các dòng đầu sheet, cột đầu = số dòng như Excel; dòng tiêu đề tô nền xanh nhạt + đậm,
    /// dòng phía trên nó chữ mờ (bị bỏ qua) — dữ liệu lấy từ dòng ngay sau dòng tô nền. Cột co theo chữ, cuộn ngang.
    pub(super) fn xem_dong_dau(ui: &mut egui::Ui, dau: &[(usize, Vec<String>)], dong_tieu_de: usize) {
        let cao = chu_de::khung(22.0);
        const NEN_DAU: Color32 = Color32::from_rgb(0xDC, 0xE8, 0xF7);
        let f = egui::FontId::proportional(chu_de::co(12.0));
        let f_dam = f.clone();
        let do_rong = |chu: &str, font: &egui::FontId| ui.fonts_mut(|x| x.layout_no_wrap(chu.into(), font.clone(), CHU).size().x);
        let so_cot = dau.iter().map(|(_, d)| d.iter().rposition(|o| !o.is_empty()).map_or(0, |i| i + 1)).max().unwrap_or(0).max(1);
        let rong_so = dau.iter().map(|(n, _)| do_rong(&n.to_string(), &f)).fold(0.0, f32::max) + 20.0;
        let rong: Vec<f32> = (0..so_cot)
            .map(|c| {
                let max = dau.iter().map(|(n, d)| d.get(c).map_or(0.0, |o| do_rong(o, if *n == dong_tieu_de { &f_dam } else { &f }))).fold(0.0, f32::max);
                (max + 20.0).clamp(40.0, 180.0)
            })
            .collect();
        ui.add_space(6.0 - ui.spacing().item_spacing.y);
        ui.horizontal(|ui| {
            ui.add_space(chu_de::khung(RONG_NHAN) + ui.spacing().item_spacing.x);
            egui::Frame::new().fill(Color32::WHITE).stroke(Stroke::new(1.0, VIEN)).show(ui, |ui| {
                egui::ScrollArea::horizontal().id_salt("ml_xem_dong").auto_shrink([false, true]).show(ui, |ui| {
                    let tong = rong_so + rong.iter().sum::<f32>();
                    let (r, _) = ui.allocate_exact_size(egui::vec2(tong.max(ui.available_width()), dau.len() as f32 * cao), Sense::hover());
                    let p = ui.painter_at(r);
                    let ke = Stroke::new(1.0, VIEN_NHAT);
                    p.rect_filled(Rect::from_min_size(r.min, egui::vec2(rong_so, r.height())), 0.0, Color32::from_gray(0xF3));
                    for (k, (n, d)) in dau.iter().enumerate() {
                        let y = r.top() + k as f32 * cao;
                        let la_dau = *n == dong_tieu_de;
                        if la_dau {
                            p.rect_filled(Rect::from_min_size(egui::pos2(r.left(), y), egui::vec2(r.width(), cao)), 0.0, NEN_DAU);
                        }
                        let (font, mau) = if la_dau { (&f_dam, CHU) } else if *n < dong_tieu_de { (&f, CHU_MO) } else { (&f, CHU) };
                        let g = ui.fonts_mut(|x| x.layout_no_wrap(n.to_string(), f.clone(), CHU_PHU));
                        p.galley(egui::pos2(r.left() + rong_so - 10.0 - g.size().x, y + (cao - g.size().y) / 2.0), g, CHU_PHU);
                        let mut x = r.left() + rong_so;
                        for (c, w) in rong.iter().enumerate() {
                            let mut job = egui::text::LayoutJob::single_section(d.get(c).cloned().unwrap_or_default(), egui::TextFormat { font_id: font.clone(), color: mau, ..Default::default() });
                            job.wrap = egui::text::TextWrapping::truncate_at_width(w - 20.0);
                            let g = ui.fonts_mut(|x| x.layout_job(job));
                            p.galley(egui::pos2(x + 10.0, y + (cao - g.size().y) / 2.0), g, mau);
                            x += w;
                            p.vline(x - 0.5, egui::Rangef::new(y, y + cao), ke);
                        }
                        p.hline(r.x_range(), y + cao - 0.5, ke);
                    }
                    p.vline(r.left() + rong_so - 0.5, r.y_range(), ke);
                });
            });
        });
    }

    pub(super) fn hai_dong_dau_vao(&mut self, ui: &mut egui::Ui) {
        let khoa = self.sinh.is_some();
        let khe = ui.spacing().item_spacing.x;
        let rong_o = |ui: &egui::Ui| ui.available_width() - crate::giao_dien::widget::RONG_NUT - chu_de::khung(RONG_KHOI_PHAI) - 3.0 * khe - 3.0;
        ui.horizontal(|ui| {
            let nhan = Self::nhan_co_dinh(ui, "File biên mục:");
            let w = rong_o(ui);
            let r = ui.add_enabled(!khoa, egui::TextEdit::singleline(&mut self.file).hint_text("Chọn file Excel (.xlsx .xlsb .xls) hoặc CSV").desired_width(w).margin(Margin { left: 14, ..crate::giao_dien::widget::LE_O_CO_NUT_XOA })).labelled_by(nhan.id);
            self.dang_go = r.has_focus();
            // Nút ⓧ cuối ô đường dẫn: xoá file đã chọn, về trạng thái chưa chọn
            if !khoa && !self.file.is_empty() && crate::giao_dien::widget::nut_xoa_trong_o(ui, r.rect, "Xoá đường dẫn") {
                self.xoa_file();
            }
            if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && !self.file.trim().is_empty() {
                self.doc_du_lieu(Some(ui.ctx()), None);
            }
            if ui.add_enabled(!khoa && self.chon_file.is_none(), nut("Chọn")).clicked() {
                self.chon_file = Some(chon_file_nen(&self.file, ui.ctx(), "Chọn file biên mục", super::DUOI_BIEN_MUC));
            }
            ui.add_space(10.0);
            // Xếp từ phải sang trái: mép phải cố định (thẳng nút Ghép biến… dòng dưới), ô sheet lấy phần còn lại
            ui.allocate_ui_with_layout(egui::vec2(chu_de::khung(RONG_KHOI_PHAI), chu_de::khung(26.0)), Layout::right_to_left(Align::Center), |ui| {
                let co_dau = !self.dong_dau.is_empty();
                let nut_xo = ui.add_enabled(co_dau, egui::Button::new("").min_size(egui::vec2(RONG_NUT_XO, chu_de::khung(26.0))));
                let c = nut_xo.rect.center();
                let mau = if co_dau { Color32::from_gray(0x55) } else { CHU_MO };
                let (a, b) = if self.xem_dong { (2.0, -2.5) } else { (-2.0, 2.5) };
                ui.painter().add(egui::Shape::line(vec![c + egui::vec2(-4.5, a), c + egui::vec2(0.0, b), c + egui::vec2(4.5, a)], Stroke::new(1.3, mau)));
                nut_xo.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, co_dau, "Xem các dòng đầu sheet"));
                if nut_xo.on_hover_text("Xem 10 dòng đầu sheet — dòng tô nền là Dòng tiêu đề, dữ liệu lấy từ dòng sau nó").on_disabled_hover_text("Chọn file biên mục trước").clicked() {
                    self.xem_dong = !self.xem_dong;
                }
                let (chot, o_so) = self.o_so_dong(ui, !khoa);
                let nhan_dong = ui.label(RichText::new("Dòng tiêu đề").color(CHU_PHU));
                o_so.labelled_by(nhan_dong.id);
                if chot && !self.file.trim().is_empty() {
                    let sheet = self.du_lieu.as_ref().map(|d| d.sheet.clone());
                    self.doc_du_lieu(Some(ui.ctx()), sheet);
                }
                // Ô sheet không nhãn: chưa đọc file → mờ, chữ gợi ý "Chọn sheet" trong ô
                let co = self.du_lieu.is_some();
                let ds: Vec<String> = self.du_lieu.as_ref().map(|d| d.ds_sheet.clone()).unwrap_or_default();
                let hien = self.du_lieu.as_ref().map(|d| d.sheet.clone()).unwrap_or_default();
                let mut chon = None;
                ui.add_enabled_ui(!khoa && co, |ui| {
                    kieu_o_chon(ui, Color32::WHITE, VIEN);
                    egui::ComboBox::from_id_salt("ml_sheet")
                        .icon(mui_ten_chon)
                        .width(ui.available_width())
                        .selected_text(if hien.is_empty() { RichText::new("Chọn sheet").color(CHU_MO) } else { RichText::new(hien.clone()) })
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
            });
        });
        if self.xem_dong && !self.dong_dau.is_empty() {
            Self::xem_dong_dau(ui, &self.dong_dau, self.dong_tieu_de());
        }
        ui.add_space(8.0 - ui.spacing().item_spacing.y);
        ui.horizontal(|ui| {
            let nhan_mau = Self::nhan_co_dinh(ui, "Mẫu mục lục:");
            let w = rong_o(ui);
            let mut chon = None;
            let mut xoa_mau = false;
            // Mẫu riêng: hiện đường dẫn đầy đủ (dài thì cắt bớt đầu, giữ tên file) + ⓧ; mẫu có sẵn: tên + link "Lưu mẫu"
            let rieng = !self.mau_chon.is_empty() && self.mau_chon.parse::<usize>().is_err();
            let hien = if rieng { rut_gon_trai(ui, &self.mau_chon, w - 44.0) } else { ten_mau(&self.mau_chon) };
            ui.add_enabled_ui(!khoa, |ui| {
                kieu_o_chon(ui, Color32::WHITE, VIEN);
                // ComboBox vẽ rộng hơn ô chữ cùng tham số 1 px (đo trên ảnh chụp ở nhiều cỡ) → trừ để thẳng ô đường dẫn dòng trên
                // Không vẽ mũi tên (bấm cả ô vẫn mở danh sách); đuôi ô dành cho "Lưu mẫu" + ⓧ
                let ph = egui::ComboBox::from_id_salt("ml_mau").icon(|_, _, _, _| {}).width(w - 1.0).selected_text(hien).show_ui(ui, |ui| {
                    for (i, (ten, _)) in mau::MAU_CO_SAN.iter().enumerate() {
                        let ma = (i + 1).to_string();
                        if ui.selectable_label(self.mau_chon == ma, *ten).clicked() {
                            chon = Some(ma);
                        }
                    }
                    if self.mau_chon.parse::<usize>().is_err() {
                        let _ = ui.selectable_label(true, ten_mau(&self.mau_chon));
                    }
                });
                let o = ph.response.rect;
                let ph = ph.response.labelled_by(nhan_mau.id);
                if rieng {
                    ph.on_hover_text(self.mau_chon.as_str());
                }
                if self.mau_chon.is_empty() {
                    return;
                }
                // ⓧ bỏ mẫu (mọi mẫu) ngay trước mũi tên; mẫu có sẵn thêm link "Lưu mẫu" bên trái ⓧ
                xoa_mau = !khoa && crate::giao_dien::widget::nut_xoa_trong_o(ui, o, "Bỏ mẫu");
                if rieng {
                    return;
                }
                // Link "Lưu mẫu": chữ xám, rê chuột → đen + gạch chân
                let f = egui::FontId::proportional(chu_de::co(12.0));
                let rong_chu = ui.fonts_mut(|x| x.layout_no_wrap("Lưu mẫu".into(), f.clone(), CHU).size().x);
                let r = Rect::from_center_size(egui::pos2(o.right() - 32.0 - rong_chu / 2.0, o.center().y), egui::vec2(rong_chu + 8.0, chu_de::khung(18.0)));
                let link = ui.interact(r, ui.scope_id().with("ml_luu_mau"), if khoa { Sense::hover() } else { Sense::click() });
                link.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, !khoa, "Lưu mẫu"));
                let re = link.hovered() && !khoa;
                let g = ui.painter().layout_no_wrap("Lưu mẫu".into(), f, if re { CHU } else { CHU_PHU });
                let goc = egui::pos2(r.center().x - g.size().x / 2.0, r.center().y - g.size().y / 2.0);
                if re {
                    ui.painter().hline(goc.x..=goc.x + g.size().x, goc.y + g.size().y - 1.0, Stroke::new(1.0, CHU));
                }
                ui.painter().galley(goc, g, CHU);
                if link.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Lưu mẫu đang chọn ra file DOCX — sửa trong Word rồi bấm Chọn để dùng làm mẫu riêng").clicked() && self.luu_mau.is_none() {
                    let ten = match self.mau_chon.parse::<usize>() {
                        Ok(_) => format!("{}.docx", khop::ten_file_khong_dau(&ten_mau(&self.mau_chon))),
                        Err(_) => Path::new(&self.mau_chon).file_name().map_or_else(|| "mau_muc_luc.docx".into(), |s| s.to_string_lossy().into_owned()),
                    };
                    self.luu_mau = Some(luu_file_nen(&ten, ui.ctx()));
                }
            });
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
            if ui.add_enabled(!khoa && self.chon_mau.is_none(), nut("Chọn")).on_hover_text("Chọn mẫu DOCX riêng của đơn vị").clicked() {
                self.chon_mau = Some(chon_file_nen(&self.mau_chon, ui.ctx(), "Chọn mẫu mục lục (DOCX)", &["docx"]));
            }
            ui.add_space(10.0);
            let bat = !khoa && self.co_du_lieu();
            if ui.add_enabled(bat, egui::Button::new("Ghép biến…").min_size(egui::vec2(chu_de::khung(RONG_KHOI_PHAI), chu_de::khung(26.0)))).on_hover_text("Chọn nguồn dữ liệu cho từng biến của mẫu").on_disabled_hover_text("Chọn file biên mục trước").clicked() {
                self.mo_hop_ghep();
            }
        });
    }
}
