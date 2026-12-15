//! Chip trạng thái ở thanh đáy Bóc tách (bên phải đoạn "Đã bóc tách …"): việc đang chạy (bóc tách, lô, Đẩy lên /
//! Kéo về) → nền xanh lá + 3 chấm lượn sóng; xong → dấu ✓; lỗi → nền đỏ (tin đồng bộ có ✕ để đóng).

use eframe::egui::{self, Color32, Rect, Sense, Stroke};

use crate::giao_dien::chu_de;
use crate::giao_dien::chu_de::{CHU, DO};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum KieuChip {
    /// Đang Đẩy lên (mũi tên lên).
    DayLen,
    /// Đang Kéo về (mũi tên xuống).
    KeoVe,
    /// Việc khác đang chạy (bóc tách, lô): chỉ chữ + sóng.
    Dang,
    Xong,
    Loi,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Chip {
    pub chu: String,
    pub kieu: KieuChip,
    /// Có ✕ đóng (tin đồng bộ lỗi).
    pub dong_duoc: bool,
}

impl Chip {
    pub fn moi(kieu: KieuChip, chu: impl Into<String>) -> Self {
        Self { chu: chu.into(), kieu, dong_duoc: false }
    }

    fn dang_chay(&self) -> bool {
        matches!(self.kieu, KieuChip::DayLen | KieuChip::KeoVe | KieuChip::Dang)
    }

    fn co_icon(&self) -> bool {
        self.kieu != KieuChip::Dang
    }
}

const CAO: f32 = 24.0;
const LE: f32 = 10.0;
const RONG_IC: f32 = 14.0;

fn mau(c: &Chip) -> (Color32, Color32) {
    if c.kieu == KieuChip::Loi {
        (Color32::from_rgb(0xfa, 0xea, 0xe8), DO)
    } else {
        (Color32::from_rgb(0xf3, 0xfa, 0xf2), Color32::from_rgb(0x1e, 0x4f, 0x18))
    }
}

fn chu_chip(ui: &egui::Ui, c: &Chip, toi_da: f32) -> std::sync::Arc<egui::Galley> {
    let phu = if c.co_icon() { RONG_IC + 6.0 } else { 0.0 } + if c.dang_chay() { 24.0 } else if c.dong_duoc { 20.0 } else { 0.0 };
    let mut job = egui::text::LayoutJob::simple_singleline(c.chu.clone(), egui::FontId::proportional(chu_de::co(12.5)), mau(c).1);
    job.wrap = egui::text::TextWrapping { max_width: (toi_da - LE * 2.0 - phu).max(40.0), max_rows: 1, break_anywhere: true, overflow_character: Some('…') };
    ui.fonts_mut(|f| f.layout_job(job))
}

fn rong_tu(c: &Chip, g: &egui::Galley) -> f32 {
    LE + if c.co_icon() { RONG_IC + 6.0 } else { 0.0 } + g.size().x + if c.dang_chay() { 24.0 } else if c.dong_duoc { 20.0 } else { 0.0 } + LE
}

/// Rộng chip khi vẽ với giới hạn `toi_da` (để chừa chỗ cho chữ bên trái).
pub(crate) fn rong(ui: &egui::Ui, c: &Chip, toi_da: f32) -> f32 {
    rong_tu(c, &chu_chip(ui, c, toi_da))
}

/// Vẽ chip trong bố cục ngang, rộng tối đa `toi_da`. `true` = vừa bấm ✕.
pub(crate) fn ve(ui: &mut egui::Ui, c: &Chip, toi_da: f32, id: egui::Id) -> bool {
    let g = chu_chip(ui, c, toi_da);
    let (r, ph) = ui.allocate_exact_size(egui::vec2(rong_tu(c, &g), chu_de::khung(CAO)), Sense::hover());
    let (nen, m) = mau(c);
    let p = ui.painter().clone();
    p.rect_filled(r, r.height() / 2.0, nen);
    let mut x = r.left() + LE;
    if c.co_icon() {
        let o = egui::pos2(x + RONG_IC / 2.0, r.center().y);
        let net = Stroke::new(1.6, m);
        match c.kieu {
            KieuChip::DayLen | KieuChip::KeoVe => {
                let d = if c.kieu == KieuChip::DayLen { -1.0 } else { 1.0 };
                p.line_segment([o - egui::vec2(0.0, 5.0 * d), o + egui::vec2(0.0, 5.0 * d)], net);
                p.line_segment([o + egui::vec2(-3.5, 1.5 * d), o + egui::vec2(0.0, 5.0 * d)], net);
                p.line_segment([o + egui::vec2(3.5, 1.5 * d), o + egui::vec2(0.0, 5.0 * d)], net);
            }
            KieuChip::Xong => {
                let net = Stroke::new(1.8, m);
                p.line_segment([o + egui::vec2(-4.5, 0.5), o + egui::vec2(-1.5, 3.5)], net);
                p.line_segment([o + egui::vec2(-1.5, 3.5), o + egui::vec2(4.5, -3.5)], net);
            }
            _ => {
                p.circle_stroke(o, 5.5, net);
                p.line_segment([o - egui::vec2(0.0, 3.0), o + egui::vec2(0.0, 1.0)], net);
                p.circle_filled(o + egui::vec2(0.0, 3.0), 0.9, m);
            }
        }
        x += RONG_IC + 6.0;
    }
    p.galley(egui::pos2(x, r.center().y - g.size().y / 2.0), g.clone(), m);
    if g.elided || c.kieu == KieuChip::Loi {
        ph.on_hover_text(&c.chu);
    }
    let x_cuoi = x + g.size().x;
    if c.dang_chay() {
        // 3 chấm nhấp nhô lần lượt (lượn sóng), chu kỳ 1,2 s
        let t = ui.input(|i| i.time) as f32;
        let cham = Color32::from_rgb(0x3e, 0x86, 0x35);
        for k in 0..3 {
            let pha = (t / 1.2 - k as f32 * 0.125).rem_euclid(1.0);
            let len = if pha < 0.3 { pha / 0.3 } else if pha < 0.6 { 1.0 - (pha - 0.3) / 0.3 } else { 0.0 };
            let tam = egui::pos2(x_cuoi + 7.0 + k as f32 * 6.5, r.center().y + 2.0 - 4.0 * len);
            p.circle_filled(tam, 2.2, cham.gamma_multiply(0.25 + 0.75 * len));
        }
        ui.ctx().request_repaint();
        return false;
    }
    if !c.dong_duoc {
        return false;
    }
    let o = Rect::from_center_size(egui::pos2(r.right() - LE - 5.0, r.center().y), egui::vec2(14.0, 14.0));
    let ph_x = ui.interact(o, id, Sense::click()).on_hover_text("Đóng");
    let net = Stroke::new(1.5, if ph_x.hovered() { CHU } else { m });
    p.line_segment([o.left_top() + egui::vec2(3.5, 3.5), o.right_bottom() - egui::vec2(3.5, 3.5)], net);
    p.line_segment([o.right_top() + egui::vec2(-3.5, 3.5), o.left_bottom() + egui::vec2(3.5, -3.5)], net);
    ph_x.clicked()
}

/// Tổng rộng các chip (kể cả khe 8) khi chia nhau `toi_da`.
pub(crate) fn rong_ca(ui: &egui::Ui, ds: &[Chip], toi_da: f32) -> f32 {
    if ds.is_empty() {
        return 0.0;
    }
    let moi = toi_da / ds.len() as f32;
    ds.iter().map(|c| rong(ui, c, moi) + 8.0).sum()
}

/// Vẽ các chip liền nhau, chia đều `toi_da`. `true` = vừa bấm ✕ trên chip đóng được.
pub(crate) fn ve_ca(ui: &mut egui::Ui, ds: &[Chip], toi_da: f32) -> bool {
    if ds.is_empty() {
        return false;
    }
    let moi = toi_da / ds.len() as f32;
    let mut dong = false;
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        for (k, c) in ds.iter().enumerate() {
            dong |= ve(ui, c, moi, ui.scope_id().with(("chip_day", k)));
        }
    });
    dong
}
