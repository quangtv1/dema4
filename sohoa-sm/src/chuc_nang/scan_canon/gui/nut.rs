//! Nút phẳng của Scan Canon (vẽ bằng painter, đặt theo toạ độ): thường, chính (xanh), dừng (đỏ).

use eframe::egui::{self, Color32, Pos2, Rect, Sense, Stroke, StrokeKind};

use super::font;
use crate::giao_dien::chu_de::{MD_CHU, MD_XANH};
use crate::giao_dien::icon_svg;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum KieuNut {
    Thuong,
    Chinh,
    Dung,
}

pub(crate) struct Nut<'a> {
    pub nhan: &'a str,
    pub icon: Option<&'static str>,
    pub kieu: KieuNut,
    pub bat: bool,
    pub cao: f32,
    pub co: f32,
    pub dam: bool,
    /// Tên cho trình đọc màn hình / kiểm thử khi khác chữ hiện trên nút.
    pub ten_ax: Option<&'a str>,
}

impl<'a> Nut<'a> {
    pub fn moi(nhan: &'a str) -> Self {
        Self { nhan, icon: None, kieu: KieuNut::Thuong, bat: true, cao: 28.0, co: 12.5, dam: false, ten_ax: None }
    }
    pub fn icon(mut self, icon: &'static str) -> Self {
        self.icon = Some(icon);
        self
    }
    pub fn kieu(mut self, kieu: KieuNut) -> Self {
        self.kieu = kieu;
        self
    }
    pub fn bat(mut self, bat: bool) -> Self {
        self.bat = bat;
        self
    }
    pub fn ten_ax(mut self, ten: &'a str) -> Self {
        self.ten_ax = Some(ten);
        self
    }
    /// Nút lớn của thanh quét: cao 40, chữ đậm 13,5.
    pub fn lon(mut self) -> Self {
        (self.cao, self.co, self.dam) = (40.0, 13.5, true);
        self
    }
}

pub(crate) fn rong(ui: &egui::Ui, n: &Nut) -> f32 {
    let chu = ui.painter().layout_no_wrap(n.nhan.into(), font(n.co, n.dam), MD_CHU).size().x;
    let le = if n.cao > 30.0 { 16.0 } else { 12.0 };
    le * 2.0 + chu + if n.icon.is_some() { 15.0 + 7.0 } else { 0.0 }
}

fn mau(kieu: KieuNut, re: bool) -> (Color32, Color32, Color32) {
    // (nền, viền, chữ)
    match kieu {
        KieuNut::Thuong => (if re { Color32::from_rgb(0xec, 0xee, 0xf0) } else { Color32::from_rgb(0xf6, 0xf7, 0xf8) }, Color32::from_rgb(0xc9, 0xcc, 0xd1), MD_CHU),
        KieuNut::Chinh => (if re { Color32::from_rgb(0x1d, 0x4f, 0xd7) } else { MD_XANH }, MD_XANH, Color32::WHITE),
        KieuNut::Dung => (if re { Color32::from_rgb(0xfe, 0xe2, 0xe2) } else { Color32::from_rgb(0xff, 0xf5, 0xf5) }, Color32::from_rgb(0xfc, 0xa5, 0xa5), Color32::from_rgb(0xb9, 0x1c, 0x1c)),
    }
}

/// Vẽ nút với góc trái trên tại `goc`; trả về phản hồi (bấm chỉ tính khi `bat`).
pub(crate) fn ve(ui: &mut egui::Ui, goc: Pos2, n: &Nut, id: &str) -> egui::Response {
    let r = Rect::from_min_size(goc, egui::vec2(rong(ui, n), n.cao));
    let ph = ui.interact(r, ui.scope_id().with(id), if n.bat { Sense::click() } else { Sense::hover() });
    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, n.bat, n.ten_ax.unwrap_or(n.nhan)));
    let (nen, vien, chu) = mau(n.kieu, ph.hovered() && n.bat);
    let mo = |c: Color32| if n.bat { c } else { c.gamma_multiply(0.45) };
    let p = ui.painter();
    p.rect(r, 4.0, mo(nen), Stroke::new(1.0, mo(vien)), StrokeKind::Inside);
    let g = p.layout_no_wrap(n.nhan.into(), font(n.co, n.dam), mo(chu));
    let tong = g.size().x + if n.icon.is_some() { 15.0 + 7.0 } else { 0.0 };
    let mut x = r.center().x - tong / 2.0;
    if let Some(ic) = n.icon {
        icon_svg::ve_net(ui, Rect::from_center_size(egui::pos2(x + 7.5, r.center().y), egui::vec2(15.0, 15.0)), ic, Some(mo(chu)), 1.5);
        x += 22.0;
    }
    ui.painter().galley(egui::pos2(x, r.center().y - g.size().y / 2.0), g, Color32::PLACEHOLDER);
    if ph.has_focus() {
        ui.painter().rect_stroke(r, 4.0, Stroke::new(2.0, MD_XANH), StrokeKind::Inside);
    }
    if n.bat {
        ph.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        ph
    }
}
