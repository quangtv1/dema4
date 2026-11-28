//! Biểu tượng + nút dùng chung của thanh công cụ, và thanh công cụ **mini** (bấm ^ thu gọn): 1 hàng biểu tượng —
//! công cụ · 4 góc / 4 mép · vẽ vùng / khung giữ · phạm vi trang · xoay · Xóa vùng vẽ · AI (nhận diện layout).
//! Cùng hành vi với thanh đầy đủ; nút đang bật nền xanh nhạt.

use eframe::egui::{self, Color32, Pos2, Rect, Sense, Stroke, StrokeKind};

use super::sua_vung::CongCu;
use super::thiet_ke as tk;
use super::widget::{self, font, font_dam};
use super::{LocTrang, ManXoaGhim};
use crate::chuc_nang::xoa_ghim::loi::vung::{LoaiVung, ViTri};

/// Cao hàng mini.
pub(super) const CAO_MINI: f32 = 44.0;
/// Cỡ nút chỉ có biểu tượng ở hàng mini.
pub(super) const NUT: egui::Vec2 = egui::vec2(32.0, 30.0);
const NET: Color32 = Color32::from_rgb(0x55, 0x55, 0x55);

/// Hình vẽ trong 1 nút.
#[derive(Clone, Copy)]
pub(super) enum Hinh {
    Goc(ViTri),
    Canh(ViTri),
    Tru,
    Cong,
    NhieuTrang,
    Chu(&'static str),
    Choi,
    Ai,
    XoayTrai,
    XoayPhai,
    Khung,
    Hoan,
    BanhRang,
    /// Công cụ Xóa ghim / Crop (trang giấy có vết / có dải cắt).
    CongCu(CongCu),
    /// Scan hướng: trang giấy có vạch quét ngang.
    Quet,
}

/// Trang giấy 11 × 14 giữa nút.
fn trang(c: Pos2) -> Rect {
    Rect::from_center_size(c, egui::vec2(11.0, 14.0))
}

/// Cung tròn tâm `c` bán kính `r` từ góc `a0` tới `a1` (radian, chiều kim đồng hồ trên màn hình), có đầu mũi tên.
fn cung_mui_ten(p: &egui::Painter, c: Pos2, r: f32, a0: f32, a1: f32, mau: Color32) {
    let n = 14;
    let diem: Vec<Pos2> = (0..=n)
        .map(|i| {
            let a = a0 + (a1 - a0) * i as f32 / n as f32;
            c + egui::vec2(a.cos(), a.sin()) * r
        })
        .collect();
    p.add(egui::Shape::line(diem.clone(), Stroke::new(1.4, mau)));
    // Mũi tên tại điểm cuối, hướng theo tiếp tuyến
    let (cuoi, truoc) = (diem[n], diem[n - 1]);
    let huong = (cuoi - truoc).normalized();
    let ngang = egui::vec2(-huong.y, huong.x);
    p.add(egui::Shape::line(vec![cuoi - huong * 3.5 + ngang * 3.0, cuoi, cuoi - huong * 3.5 - ngang * 3.0], Stroke::new(1.4, mau)));
}

pub(super) fn ve_hinh(p: &egui::Painter, o: Rect, h: Hinh, mau: Color32) {
    let c = o.center();
    let net = Stroke::new(1.2, mau);
    match h {
        Hinh::Goc(v) | Hinh::Canh(v) => {
            let t = trang(c);
            p.rect_stroke(t, 1.0, net, StrokeKind::Inside);
            let dac = match (h, v) {
                (Hinh::Goc(_), ViTri::GocTrenTrai) => Rect::from_min_size(t.min, egui::vec2(5.0, 5.0)),
                (Hinh::Goc(_), ViTri::GocTrenPhai) => Rect::from_min_size(egui::pos2(t.right() - 5.0, t.top()), egui::vec2(5.0, 5.0)),
                (Hinh::Goc(_), ViTri::GocDuoiTrai) => Rect::from_min_size(egui::pos2(t.left(), t.bottom() - 5.0), egui::vec2(5.0, 5.0)),
                (Hinh::Goc(_), _) => Rect::from_min_size(t.max - egui::vec2(5.0, 5.0), egui::vec2(5.0, 5.0)),
                (_, ViTri::CanhTren) => Rect::from_min_size(t.min, egui::vec2(t.width(), 4.0)),
                (_, ViTri::CanhDuoi) => Rect::from_min_size(egui::pos2(t.left(), t.bottom() - 4.0), egui::vec2(t.width(), 4.0)),
                (_, ViTri::CanhTrai) => Rect::from_min_size(t.min, egui::vec2(4.0, t.height())),
                _ => Rect::from_min_size(egui::pos2(t.right() - 4.0, t.top()), egui::vec2(4.0, t.height())),
            };
            p.rect_filled(dac, 0.5, mau);
        }
        Hinh::Tru => {
            p.line_segment([c - egui::vec2(7.0, 0.0), c + egui::vec2(7.0, 0.0)], Stroke::new(1.6, mau));
        }
        Hinh::Cong => {
            p.line_segment([c - egui::vec2(7.0, 0.0), c + egui::vec2(7.0, 0.0)], Stroke::new(1.6, mau));
            p.line_segment([c - egui::vec2(0.0, 7.0), c + egui::vec2(0.0, 7.0)], Stroke::new(1.6, mau));
        }
        Hinh::NhieuTrang => {
            p.rect_stroke(trang(c + egui::vec2(2.0, -2.0)), 1.0, net, StrokeKind::Inside);
            let t = trang(c + egui::vec2(-2.0, 2.0));
            p.rect(t, 1.0, Color32::WHITE, net, StrokeKind::Inside);
        }
        Hinh::Chu(k) => {
            let t = trang(c);
            p.rect_stroke(t, 1.0, net, StrokeKind::Inside);
            p.text(t.center() + egui::vec2(0.0, 0.5), egui::Align2::CENTER_CENTER, k, font(9.5), mau);
        }
        Hinh::Choi => {
            // Cán chéo + bó lông chổi
            p.line_segment([c + egui::vec2(4.0, -8.0), c + egui::vec2(-1.0, 2.0)], Stroke::new(1.4, mau));
            let lo = vec![c + egui::vec2(-4.0, 1.0), c + egui::vec2(2.0, 3.0), c + egui::vec2(1.0, 8.0), c + egui::vec2(-7.0, 8.0)];
            p.add(egui::Shape::convex_polygon(lo, Color32::TRANSPARENT, Stroke::new(1.2, mau)));
            p.line_segment([c + egui::vec2(-4.0, 8.0), c + egui::vec2(-2.0, 3.0)], Stroke::new(1.0, mau));
        }
        Hinh::Ai => {
            p.text(c, egui::Align2::CENTER_CENTER, "AI", font_dam(12.0), mau);
        }
        Hinh::XoayPhai => cung_mui_ten(p, c, 7.5, -2.2, 2.6, mau),
        // Đối xứng của XoayPhai qua trục dọc: góc θ → π − θ, quét ngược chiều
        Hinh::XoayTrai => cung_mui_ten(p, c, 7.5, 5.34, 0.54, mau),
        Hinh::Khung => {
            // Khung giữ: chữ nhật nét đứt + 4 chấm góc
            let r = Rect::from_center_size(c, egui::vec2(15.0, 12.0));
            for (a, b) in [(r.left_top(), r.right_top()), (r.right_top(), r.right_bottom()), (r.right_bottom(), r.left_bottom()), (r.left_bottom(), r.left_top())] {
                p.extend(egui::Shape::dashed_line(&[a, b], net, 3.0, 2.0));
            }
            for q in [r.left_top(), r.right_top(), r.left_bottom(), r.right_bottom()] {
                p.rect_filled(Rect::from_center_size(q, egui::vec2(3.0, 3.0)), 0.0, mau);
            }
        }
        Hinh::Hoan => {
            p.add(egui::Shape::line(vec![c + egui::vec2(-5.0, -5.0), c + egui::vec2(-8.0, -2.0), c + egui::vec2(-5.0, 1.0)], Stroke::new(1.4, mau)));
            p.add(egui::Shape::line(vec![c + egui::vec2(-8.0, -2.0), c + egui::vec2(2.0, -2.0), c + egui::vec2(7.0, 2.0), c + egui::vec2(2.0, 6.0), c + egui::vec2(-3.0, 6.0)], Stroke::new(1.4, mau)));
        }
        Hinh::BanhRang => {
            p.circle_stroke(c, 3.0, net);
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::FRAC_PI_4;
                let d = egui::vec2(a.cos(), a.sin());
                p.line_segment([c + d * 5.0, c + d * 7.5], Stroke::new(1.6, mau));
            }
            p.circle_stroke(c, 5.2, Stroke::new(1.0, mau));
        }
        Hinh::Quet => {
            // Trang giấy + vạch quét ngang vượt ra 2 bên
            let t = trang(c);
            p.rect_stroke(t, 1.0, net, StrokeKind::Inside);
            p.line_segment([c + egui::vec2(-9.0, 0.5), c + egui::vec2(9.0, 0.5)], Stroke::new(1.8, mau));
            p.line_segment([t.left_top() + egui::vec2(2.5, 3.0), t.right_top() + egui::vec2(-2.5, 3.0)], Stroke::new(1.0, mau));
            p.line_segment([t.left_bottom() + egui::vec2(2.5, -3.0), t.right_bottom() + egui::vec2(-2.5, -3.0)], Stroke::new(1.0, mau));
        }
        Hinh::CongCu(cc) => {
            let t = Rect::from_center_size(c, egui::vec2(13.0, 16.0));
            p.rect_stroke(t, 1.0, net, StrokeKind::Inside);
            match cc {
                CongCu::XoaGhim => {
                    // Vết ghim ở góc trên trái
                    p.rect_filled(Rect::from_min_size(t.min + egui::vec2(1.5, 1.5), egui::vec2(4.5, 4.5)), 0.5, mau);
                }
                CongCu::Crop => {
                    // Dải cắt bên trái + 4 dấu cắt
                    p.rect_filled(Rect::from_min_size(t.min, egui::vec2(3.5, t.height())), 0.5, mau);
                    p.line_segment([t.left_top() + egui::vec2(-2.5, 3.5), t.right_top() + egui::vec2(2.5, 3.5)], Stroke::new(1.0, mau));
                    p.line_segment([t.right_top() + egui::vec2(-3.5, -2.5), t.right_bottom() + egui::vec2(-3.5, 2.5)], Stroke::new(1.0, mau));
                }
            }
        }
    }
}

/// 1 nút mini: nền xanh nhạt khi `dang`, xám khi rê chuột; mờ khi `!duoc`. Tên trợ năng = `ten`.
pub(super) fn nut(ui: &mut egui::Ui, h: Hinh, dang: bool, duoc: bool, ten: &str, tip: &str) -> egui::Response {
    nut_kich(ui, h, None, NUT, dang, duoc, ten, tip)
}

/// Nút biểu tượng cỡ `kich`; `nhan` (nếu có) in nhỏ dưới biểu tượng (thanh công cụ đủ rộng).
#[allow(clippy::too_many_arguments)]
pub(super) fn nut_kich(ui: &mut egui::Ui, h: Hinh, nhan: Option<&str>, kich: egui::Vec2, dang: bool, duoc: bool, ten: &str, tip: &str) -> egui::Response {
    let (o, ph) = ui.allocate_exact_size(kich, if duoc { Sense::click() } else { Sense::hover() });
    let p = ui.painter();
    if dang {
        p.rect(o, 4.0, tk::NEN_NUT_VUA_DANG, Stroke::new(1.0, tk::VIEN_NUT_VUA_DANG), StrokeKind::Inside);
    } else if duoc && ph.hovered() {
        p.rect_filled(o, 4.0, tk::NEN_NUT_HOVER);
    }
    let mau = if !duoc { tk::CHU_MO } else if dang { tk::XANH_DAM_CHU } else { NET };
    match nhan {
        Some(chu) => {
            let o_hinh = Rect::from_min_size(o.min, egui::vec2(o.width(), 28.0));
            ve_hinh(p, o_hinh, h, mau);
            p.text(egui::pos2(o.center().x, o.bottom() - 10.0), egui::Align2::CENTER_CENTER, chu, font(tk::CHU_NHO), if !duoc { tk::CHU_MO } else if dang { tk::XANH_DAM_CHU } else { tk::CHU_PHU });
        }
        None => ve_hinh(p, o, h, mau),
    }
    ph.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, duoc, dang, ten));
    // Mô tả hiện ngay khi rê chuột (kể cả nút mờ) — nút chỉ có hình nên cần biết chức năng
    widget::tooltip_ngay(ui, &ph, tip);
    ph
}

pub(super) fn vach(ui: &mut egui::Ui) {
    ui.add_space(4.0);
    widget::vach_doc(ui, 22.0);
    ui.add_space(4.0);
}

/// Biểu tượng 4 góc theo thứ tự trên trái, trên phải, dưới trái, dưới phải: (vị trí, tên).
pub(super) const GOC: [(ViTri, &str); 4] = [(ViTri::GocTrenTrai, "Góc trên trái"), (ViTri::GocTrenPhai, "Góc trên phải"), (ViTri::GocDuoiTrai, "Góc dưới trái"), (ViTri::GocDuoiPhai, "Góc dưới phải")];
/// 4 mép: trên, dưới, trái, phải.
pub(super) const MEP: [(ViTri, &str); 4] = [(ViTri::CanhTren, "Mép trên"), (ViTri::CanhDuoi, "Mép dưới"), (ViTri::CanhTrai, "Mép trái"), (ViTri::CanhPhai, "Mép phải")];

impl ManXoaGhim {
    pub(super) fn thanh_mini(&mut self, ui: &mut egui::Ui) {
        let (o, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), CAO_MINI), Sense::hover());
        ui.painter().hline(o.x_range(), o.bottom() - 0.5, Stroke::new(1.0, tk::VIEN_KHUNG));
        let mut h = ui.new_child(egui::UiBuilder::new().max_rect(o.shrink2(egui::vec2(10.0, 0.0))).layout(egui::Layout::left_to_right(egui::Align::Center)));
        h.spacing_mut().item_spacing.x = 4.0;
        let ui = &mut h;
        let (cat, trang) = (self.cong_cu == CongCu::Crop, self.trang);
        // Công cụ
        for (cc, ten) in [(CongCu::XoaGhim, "Xóa ghim"), (CongCu::Crop, "Crop")] {
            if nut(ui, Hinh::CongCu(cc), self.cong_cu == cc, true, ten, &format!("Công cụ {ten} (Tab đổi công cụ)")).clicked() {
                self.chon_cong_cu(cc);
            }
        }
        vach(ui);
        // 4 góc (chỉ Xóa ghim) · 4 mép
        if !cat {
            for (v, ten) in GOC {
                let bat = self.bo.co_vung(v, false, trang);
                if nut(ui, Hinh::Goc(v), bat, true, ten, &format!("{ten} — bấm để {}", if bat { "bỏ" } else { "thêm" })).clicked() {
                    self.bat_tat_co_san(v);
                }
            }
            vach(ui);
        }
        for (v, ten) in MEP {
            let bat = self.bo.co_vung(v, cat, trang);
            if nut(ui, Hinh::Canh(v), bat, true, ten, &format!("{ten} — bấm để {}", if bat { "bỏ" } else if cat { "cắt" } else { "thêm" })).clicked() {
                self.bat_tat_co_san(v);
            }
        }
        vach(ui);
        // Vẽ vùng / khung giữ
        if cat {
            if nut(ui, Hinh::Khung, self.ve == Some(LoaiVung::Giu), true, "Khung giữ", "Khung giữ — kéo trên trang Gốc · Esc để thôi").clicked() {
                self.bat_ve(LoaiVung::Giu);
            }
        } else {
            if nut(ui, Hinh::Tru, self.ve == Some(LoaiVung::Xoa), true, "Vẽ vùng xoá", "Vẽ vùng xoá — kéo trên trang Gốc · Esc để thôi").clicked() {
                self.bat_ve(LoaiVung::Xoa);
            }
            if nut(ui, Hinh::Cong, self.ve == Some(LoaiVung::BaoVe), true, "Vẽ vùng bảo vệ", "Vẽ vùng bảo vệ — kéo trên trang Gốc · Esc để thôi").clicked() {
                self.bat_ve(LoaiVung::BaoVe);
            }
        }
        vach(ui);
        // Phạm vi trang
        let hien = self.loc_hien();
        let n = self.so_trang_chon();
        let mut ds = vec![(LocTrang::TatCa, Hinh::NhieuTrang, "Mọi trang"), (LocTrang::Le, Hinh::Chu("1"), "Trang lẻ"), (LocTrang::Chan, Hinh::Chu("2"), "Trang chẵn"), (LocTrang::TrangChon, Hinh::Chu("*"), "Trang chọn")];
        if self.co_vo_doi() {
            ds.push((LocTrang::VoDoi, Hinh::Chu("!"), "Vô đối"));
        }
        for (l, hinh, ten) in ds {
            let tip = if l == LocTrang::TrangChon { format!("Phạm vi: {ten} ({n} trang)") } else { format!("Phạm vi: {ten}") };
            if nut(ui, hinh, hien == l, true, ten, &tip).clicked() {
                self.chon_loc_trang(l);
            }
        }
        vach(ui);
        if nut(ui, Hinh::XoayTrai, false, true, "Trái 90°", "Xoay trái 90° (Shift+R: 180°) theo phạm vi trang").clicked() {
            self.xoay_chon(-90);
        }
        if nut(ui, Hinh::XoayPhai, false, true, "Phải 90°", "Xoay phải 90° (R) theo phạm vi trang").clicked() {
            self.xoay_chon(90);
        }
        vach(ui);
        let co_ve = !self.bo.moi_vung_ve_cua(self.cong_cu).is_empty();
        if nut(ui, Hinh::Choi, false, co_ve, "Xóa vùng vẽ", "Xoá hết các vùng vẽ của công cụ đang dùng (có hỏi lại). Cạnh, góc giữ nguyên.").clicked() {
            self.xac_nhan_xoa = Some(self.bo.moi_vung_ve_cua(self.cong_cu));
        }
        if nut(ui, Hinh::Quet, self.loc_nghi.dang_quet(), !self.loc_nghi.dang_quet(), "Scan hướng", "Scan hướng — quét hướng trang và trang trắng của các file đã tick, rồi duyệt ở bộ lọc Nghi trắng / Nghi xoay").clicked() {
            let ctx = ui.ctx().clone();
            self.bat_dau_quet(&ctx);
        }
        vach(ui);
        let co_mo_hinh = crate::chuc_nang::xoa_ghim::loi::mo_hinh::co_san();
        let nd = self.bo.tm.tuy_chon.nhan_dien && co_mo_hinh;
        let tip = if co_mo_hinh { "Nhận diện layout — bảo vệ khối chữ, bảng" } else { "Nhận diện layout — chưa có mô hình: bấm để tải ngay (37,5 MB)" };
        if nut(ui, Hinh::Ai, nd, true, "Nhận diện layout", tip).clicked() {
            if co_mo_hinh {
                self.bo.tm.tuy_chon.nhan_dien = !nd;
                self.bo.doi_chung();
            } else {
                self.loc_nghi.hop_ai = true;
            }
        }
    }
}
