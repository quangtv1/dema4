//! Thân chức năng Đếm trang A4 trong trang Cấu hình: lưới hệ số quy A4, A0 lớn, thước ranh giới khổ theo cạnh dài.

use std::cell::Cell;

use eframe::egui::{self, Align, Color32, Rect, RichText, Sense, Stroke, StrokeKind};

use super::super::thanh_nguong as tn;
use super::super::thuoc_kho as tk;
use super::super::{dong, goi_y, the};
use super::{doc_so, doc_so64, HopCauHinh, VIEN_THUOC};
use crate::chung::cau_hinh::{A0Lon, LoiCauHinh, CANH_CHUAN_MM, RANH_GIOI_MAC_DINH};
use crate::chung::pdf::dem::{KHO, PT_MOI_MM};
use crate::giao_dien::bieu_tuong::thong_tin;
use crate::giao_dien::chu_de::{ChuDam, CHU, CHU_PHU, DO, HO_FONT_DAM, VIEN_TAB_CHON};
use crate::giao_dien::khung_hop as kh;

/// Cột nhãn A0…A7 trong lưới hệ số.
const RONG_NHAN_HE_SO: f32 = 34.0;
const NAU: Color32 = Color32::from_rgb(0x7A, 0x4A, 0x00);

impl HopCauHinh {
    pub(super) fn tab_dem(&mut self, ui: &mut egui::Ui) {
        let loi = self.loi();
        the(ui, "1. Hệ số quy A4", Some("Số trang A4 tương đương của 1 trang mỗi khổ (A0 lớn hơn ngưỡng tính theo diện tích thật)"), None, |ui| {
            // Lưới 4 cột (nhãn 34 px + ô co giãn), khe 10 ngang · 8 dọc như prototype
            let o_rong = ((ui.available_width() - 4.0 * RONG_NHAN_HE_SO - 7.0 * 10.0) / 4.0).max(40.0);
            ui.scope(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(10.0, 8.0);
                ui.spacing_mut().interact_size.y = crate::giao_dien::chu_de::khung(24.0);
                for hang in [0..4, 4..8] {
                    ui.horizontal(|ui| {
                        for k in hang {
                            let nhan = ui.allocate_ui_with_layout(egui::vec2(RONG_NHAN_HE_SO, crate::giao_dien::chu_de::khung(24.0)), egui::Layout::left_to_right(Align::Center), |ui| {
                                ui.set_min_width(RONG_NHAN_HE_SO);
                                ui.label(RichText::new(KHO[k]).size(crate::giao_dien::chu_de::co(11.5)).color(CHU_PHU))
                            });
                            let sai = loi.contains(&LoiCauHinh::HeSo(k));
                            let khac = (self.nhap.he_so[k] - crate::chung::pdf::dem::HE_SO_MAC_DINH[k]).abs() > 1e-9;
                            let o = kh::o_so(&mut self.o_he_so[k]).desired_width(o_rong).text_color(if sai { DO } else if khac { VIEN_TAB_CHON } else { CHU });
                            if ui.add(o).labelled_by(nhan.inner.id).changed() {
                                if let Some(v) = doc_so64(&self.o_he_so[k]).filter(|v| *v > 0.0) {
                                    self.nhap.he_so[k] = v;
                                }
                            }
                        }
                    });
                }
            });
            // Vạch đứt ngăn lưới hệ số với dòng "Lớn hơn A0"
            ui.add_space(8.0);
            let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), Sense::hover());
            ui.painter().extend(egui::Shape::dashed_line(&[r.left_center(), r.right_center()], Stroke::new(1.0, Color32::from_gray(0xE2)), 3.0, 3.0));
            dong(
                ui,
                true,
                |ui| {
                    ui.label("Lớn hơn A0");
                    thong_tin(ui, "Trang A0 có cạnh dài vượt ngưỡng ở thước mục 2 (mặc định 1399 mm). Chọn hệ số cố định (≥ hệ số A0) hoặc quy theo diện tích thật ÷ diện tích A4 (không thấp hơn hệ số A0).");
                },
                |ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    kh::o_radio(ui, &mut self.nhap.a0_lon, A0Lon::DienTich, "Theo diện tích ÷ A4");
                    ui.add_space(14.0);
                    kh::o_radio(ui, &mut self.nhap.a0_lon, A0Lon::CoDinh, "Hệ số cố định");
                    ui.add_space(2.0);
                    ui.add_enabled_ui(self.nhap.a0_lon == A0Lon::CoDinh, |ui| {
                        let sai = loi.contains(&LoiCauHinh::A0LonHeSo);
                        let o = kh::o_so(&mut self.o_a0_he_so).desired_width(80.0).text_color(if sai { DO } else { CHU });
                        if ui.add(o).on_hover_text("Hệ số cố định cho trang A0 lớn").changed() {
                            if let Some(v) = doc_so64(&self.o_a0_he_so) {
                                self.nhap.a0_lon_he_so = v;
                            }
                        }
                    });
                },
            );
            if loi.contains(&LoiCauHinh::A0LonHeSo) {
                goi_y(ui, &format!("Hệ số phải ≥ hệ số A0 ({})", self.o_he_so[0]), Some(DO));
            } else if self.nhap.a0_lon == A0Lon::CoDinh {
                goi_y(ui, &format!("Mọi trang A0 lớn tính {} trang A4", self.o_a0_he_so), None);
            } else {
                let q = self.nhap.quy_tac().quy_a4(0, 900.0 * PT_MOI_MM, 1500.0 * PT_MOI_MM);
                goi_y(ui, &format!("Vd trang 1500 × 900 mm = {} trang A4", tn::so_vn(q as f32)), None);
            }
        });
        the(
            ui,
            "2. Ranh giới khổ theo cạnh dài (mm)",
            Some("Kéo vạch đen giữa 2 khổ: trang có cạnh dài nằm trong đoạn nào thì tính khổ đó. Vạch chấm = cạnh dài chuẩn. Vạch nâu cuối = ngưỡng A0 lớn quy A4 theo diện tích thật (mặc định 1399 = 1189 + 210 mm)."),
            None,
            |ui| {
                self.thuoc_kho(ui);
                chu_thich_thuoc(ui);
                ui.add_space(4.0);
                // Nhãn bên trái, ô bên phải: nhãn trao id cho ô qua Cell để đọc màn hình gắn đúng cặp
                let id_nhan = Cell::new(None);
                dong(
                    ui,
                    false,
                    |ui| {
                        id_nhan.set(Some(ui.label("Thử cạnh dài").id));
                    },
                    |ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let mut o = ui.add(kh::o_so(&mut self.o_thu).desired_width(120.0).hint_text("mm"));
                        if let Some(id) = id_nhan.get() {
                            o = o.labelled_by(id);
                        }
                        o.on_hover_text("Cạnh dài trang (mm)");
                        if let Some(mm) = doc_so(&self.o_thu).filter(|v| *v > 0.0) {
                            let co_dinh = (self.nhap.a0_lon == A0Lon::CoDinh).then_some(self.o_a0_he_so.as_str());
                            ui.label(RichText::new("→").color(CHU_PHU));
                            ui.label(RichText::new(tk::thu(mm as f64, &self.nhap.ranh_gioi, self.nhap.a0_nguong_mm, co_dinh)).dam());
                        }
                    },
                );
            },
        );
    }

    /// Thước ranh giới khổ: 7 tay ranh giới + tay nâu ngưỡng A0 lớn; ô Thử → vạch đỏ đứt.
    // Chỉ số `i` chọn cả tay (0..7 ranh giới, 7 = ngưỡng A0) lẫn mặc định tương ứng — giữ vòng theo chỉ số.
    #[allow(clippy::needless_range_loop)]
    fn thuoc_kho(&mut self, ui: &mut egui::Ui) {
        let rong = ui.available_width() - 20.0;
        let (o, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 8.0 + 88.0), Sense::hover());
        let goc = o.min + egui::vec2(10.0, 8.0);
        let dai = Rect::from_min_size(goc + egui::vec2(0.0, 20.0), egui::vec2(rong, 22.0));
        let x_cua = |mm: f32| dai.left() + tk::vi_tri(mm) * dai.width();
        let id = ui.make_persistent_id("thuoc_kho");
        let gia_tri = |h: &Self, i: usize| if i == 7 { h.nhap.a0_nguong_mm as f32 } else { h.nhap.ranh_gioi[i] as f32 };
        let vi_tri = ui.input(|i| i.pointer.interact_pos());
        let mut hover = None;
        for i in 0..8 {
            let r = Rect::from_min_max(egui::pos2(x_cua(gia_tri(self, i)) - 6.0, dai.top() - 4.0), egui::pos2(x_cua(gia_tri(self, i)) + 7.0, dai.top() + 34.0));
            let p = ui.interact(r, id.with(i), Sense::click_and_drag());
            if p.hovered() {
                hover = Some(i);
            }
            if p.drag_started() {
                self.keo_tay = Some(i);
            }
            if p.drag_started() || p.clicked() {
                self.tay_chon = Some(i);
            }
            p.on_hover_text(if i == 7 {
                "Trên ngưỡng này trang A0 quy A4 theo diện tích thật (mặc định 1399 = 1189 + 210 mm) · kéo hoặc ←/→".to_string()
            } else {
                format!("Ranh giới {} | {} (mặc định {} mm) · kéo hoặc ←/→", KHO[i], KHO[i + 1], tn::so_vn(RANH_GIOI_MAC_DINH[i] as f32))
            });
        }
        let dat = |h: &mut Self, i: usize, mm: f32| {
            let mm = tk::dat(i, mm) as f64;
            if i == 7 {
                h.nhap.a0_nguong_mm = mm;
            } else {
                h.nhap.ranh_gioi[i] = mm;
            }
        };
        if let (Some(i), Some(p)) = (self.keo_tay, vi_tri) {
            if ui.input(|i| i.pointer.primary_down()) {
                dat(self, i, tk::mm_tai((p.x - dai.left()) / dai.width()));
            } else {
                self.keo_tay = None;
            }
        }
        if let Some(i) = self.tay_chon {
            if !ui.ctx().egui_wants_keyboard_input() {
                let (trai, phai, lon) = ui.input(|k| (k.key_pressed(egui::Key::ArrowLeft), k.key_pressed(egui::Key::ArrowRight), k.modifiers.shift));
                if trai || phai {
                    let v = tk::phim(i, gia_tri(self, i), phai, lon);
                    dat(self, i, v);
                }
            }
        }
        // Dải trắng viền xám (mỗi đoạn 1 khổ), đoạn A0 lớn gạch chéo, cạnh chuẩn chấm, tay kéo + tam giác + số mm
        let p = ui.painter();
        let xa0 = x_cua(self.nhap.a0_nguong_mm as f32);
        p.rect_filled(dai, 0.0, Color32::WHITE);
        ve_gach_cheo(p, Rect::from_x_y_ranges(xa0..=dai.right(), dai.y_range()), 7.0, 2.0, Color32::from_gray(0xED));
        p.text(egui::pos2((xa0 + dai.right()) / 2.0, dai.center().y), egui::Align2::CENTER_CENTER, "A0 lớn", egui::FontId::proportional(crate::giao_dien::chu_de::co(10.5)), Color32::from_gray(0x55));
        let vien = Stroke::new(1.0, VIEN_THUOC);
        p.hline(dai.x_range(), dai.top(), vien);
        p.hline(dai.x_range(), dai.bottom(), vien);
        for x in [dai.left(), dai.right()].into_iter().chain((0..7).map(|i| x_cua(self.nhap.ranh_gioi[i] as f32))) {
            p.vline(x, dai.y_range(), vien);
        }
        let chu_chuan = egui::FontId::proportional(crate::giao_dien::chu_de::co(10.0));
        for (k, &c) in CANH_CHUAN_MM.iter().enumerate() {
            let xc = x_cua(c as f32);
            p.extend(egui::Shape::dotted_line(&[egui::pos2(xc, dai.top() - 8.0), egui::pos2(xc, dai.bottom())], Color32::from_gray(0x8A), 2.0, 0.5));
            p.text(egui::pos2(xc, dai.top() - 10.0), egui::Align2::CENTER_BOTTOM, format!("{} {}", KHO[k], c as u32), chu_chuan.clone(), Color32::from_gray(0x66));
        }
        if let Some(mm) = doc_so(&self.o_thu).filter(|v| *v > 0.0) {
            let xt = x_cua(mm).clamp(dai.left(), dai.right());
            p.extend(egui::Shape::dashed_line(&[egui::pos2(xt, dai.top() - 8.0), egui::pos2(xt, dai.bottom() + 8.0)], Stroke::new(2.0, Color32::from_rgb(0xC0, 0x39, 0x2B)), 4.0, 3.0));
        }
        for i in 0..8 {
            let v = gia_tri(self, i);
            let xt = x_cua(v);
            let sang = hover == Some(i) || self.keo_tay == Some(i) || self.tay_chon == Some(i);
            let mau = if sang { VIEN_TAB_CHON } else if i == 7 { NAU } else { Color32::from_gray(0x1F) };
            p.vline(xt, (dai.top() - 4.0)..=(dai.top() + 26.0), Stroke::new(2.0, mau));
            let (dinh, day) = (dai.top() + 29.0, dai.top() + 34.0);
            p.add(egui::Shape::convex_polygon(vec![egui::pos2(xt, dinh), egui::pos2(xt + 5.0, day), egui::pos2(xt - 5.0, day)], mau, Stroke::NONE));
            let md = if i == 7 { crate::chung::cau_hinh::A0_NGUONG_MAC_DINH as f32 } else { RANH_GIOI_MAC_DINH[i] as f32 };
            let doi = (v - md).abs() > 1e-3;
            let chu = if doi { egui::FontId::new(crate::giao_dien::chu_de::co(10.5), egui::FontFamily::Name(HO_FONT_DAM.into())) } else { egui::FontId::proportional(crate::giao_dien::chu_de::co(10.5)) };
            p.text(egui::pos2(xt, dai.top() + 36.0), egui::Align2::CENTER_TOP, tn::so_vn(v), chu, if doi { VIEN_TAB_CHON } else { CHU });
        }
        if hover.is_some() || self.keo_tay.is_some() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
        }
    }
}

/// Gạch chéo 135° trên nền trắng: `buoc` px một chu kỳ, nét `day` px.
fn ve_gach_cheo(p: &egui::Painter, r: Rect, buoc: f32, day: f32, mau: Color32) {
    if r.width() <= 0.0 {
        return;
    }
    let p = p.with_clip_rect(r.intersect(p.clip_rect()));
    let mut x = r.left() - r.height();
    while x < r.right() + r.height() {
        p.line_segment([egui::pos2(x, r.bottom()), egui::pos2(x + r.height(), r.top())], Stroke::new(day, mau));
        x += buoc;
    }
}

/// Chú thích thước khổ: cạnh dài chuẩn · ranh giới · A0 lớn.
fn chu_thich_thuoc(ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        ui.add_space(10.0);
        ui.spacing_mut().item_spacing.x = 4.0;
        let chu = |ui: &mut egui::Ui, s: &str| ui.label(RichText::new(s).size(crate::giao_dien::chu_de::co(11.0)).color(CHU_PHU));
        let (r, _) = ui.allocate_exact_size(egui::vec2(1.0, 12.0), Sense::hover());
        ui.painter().extend(egui::Shape::dotted_line(&[r.center_top(), r.center_bottom()], Color32::from_gray(0x66), 2.0, 0.5));
        chu(ui, "cạnh dài chuẩn");
        ui.add_space(12.0);
        let (r, _) = ui.allocate_exact_size(egui::vec2(2.0, 12.0), Sense::hover());
        ui.painter().rect_filled(r, 0.0, Color32::from_gray(0x1F));
        chu(ui, "ranh giới (kéo được)");
        ui.add_space(12.0);
        let (r, _) = ui.allocate_exact_size(egui::vec2(14.0, 10.0), Sense::hover());
        ui.painter().rect_filled(r, 0.0, Color32::WHITE);
        ve_gach_cheo(ui.painter(), r, 5.0, 2.0, Color32::from_gray(0xDD));
        ui.painter().rect_stroke(r, 0.0, Stroke::new(1.0, VIEN_THUOC), StrokeKind::Inside);
        chu(ui, "A0 lớn: cách quy A4 chọn ở mục 1");
    });
}
