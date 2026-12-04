//! Nút phẳng của Scan Canon (vẽ bằng painter, đặt theo toạ độ): thường, chính (xanh), dừng (đỏ).

use eframe::egui::{self, Color32, Pos2, Rect, Sense, Stroke, StrokeKind};

use super::font;
use crate::giao_dien::chu_de::{khung, la_co_dien, MD_CHU, MD_XANH};
use crate::giao_dien::{icon_svg, rh};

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
    /// Nút viên thuốc kiểu Red Hat Console (chỉ có tác dụng ở mẫu Red Hat; Cổ điển giữ nút phẳng).
    pub thuoc: bool,
}

impl<'a> Nut<'a> {
    pub fn moi(nhan: &'a str) -> Self {
        Self { nhan, icon: None, kieu: KieuNut::Thuong, bat: true, cao: khung(28.0), co: 12.5, dam: false, ten_ax: None, thuoc: false }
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
}

impl Nut<'_> {
    /// Nút viên thuốc cao 32, chữ vừa 13 của Red Hat Console khi `rh`; không thì giữ nguyên nút hiện có.
    pub fn thuoc_neu(mut self, rh: bool) -> Self {
        if rh {
            (self.thuoc, self.cao, self.co, self.dam) = (true, khung(32.0), 13.0, false);
        }
        self
    }
}

/// Phông chữ nút: viên thuốc dùng Red Hat Text vừa như mọi nút viên thuốc khác của mẫu Red Hat.
fn phong(n: &Nut, cd: bool) -> egui::FontId {
    if n.thuoc && !cd { rh::dam(n.co) } else { font(n.co, dam_hieu(n, cd)) }
}

/// Nút chính ở Cổ điển viết đậm vừa (chữ trắng trên nền xanh lá).
fn dam_hieu(n: &Nut, cd: bool) -> bool {
    n.dam || (cd && n.kieu == KieuNut::Chinh)
}

/// Xanh lá của nút chính ở Cổ điển: (nền, nền khi rê chuột, viền, nền khi khoá).
const LA_NEN: Color32 = Color32::from_rgb(0x15, 0x80, 0x3d);
const LA_VIEN: Color32 = Color32::from_rgb(0x11, 0x64, 0x30);
const LA_KHOA: Color32 = Color32::from_rgb(0x9d, 0xb8, 0xa5);

pub(crate) fn rong(ui: &egui::Ui, n: &Nut) -> f32 {
    let cd = la_co_dien(ui.ctx());
    let chu = ui.painter().layout_no_wrap(n.nhan.into(), phong(n, cd), MD_CHU).size().x;
    let le = if cd {
        14.0
    } else if n.thuoc {
        16.0
    } else if n.cao > khung(30.0) {
        16.0
    } else {
        12.0
    };
    le * 2.0 + chu + if n.icon.is_some() { 15.0 + 7.0 } else { 0.0 }
}

fn mau(kieu: KieuNut, re: bool, cd: bool) -> (Color32, Color32, Color32) {
    // (nền, viền, chữ)
    if cd {
        // Cổ điển: nút thường xám viền mảnh (rê chuột: nền xanh nhạt viền xanh), nút chính xanh lá, nút dừng chữ đỏ
        return match kieu {
            KieuNut::Chinh => (if re { LA_VIEN } else { LA_NEN }, LA_VIEN, Color32::WHITE),
            _ => {
                let chu = if kieu == KieuNut::Dung { Color32::from_rgb(0xb9, 0x1c, 0x1c) } else { Color32::from_rgb(0x1f, 0x23, 0x28) };
                if re { (Color32::from_rgb(0xe5, 0xf1, 0xfb), Color32::from_rgb(0x00, 0x78, 0xd7), chu) } else { (Color32::from_rgb(0xe1, 0xe1, 0xe1), Color32::from_rgb(0xad, 0xad, 0xad), chu) }
            }
        };
    }
    match kieu {
        KieuNut::Thuong => (if re { Color32::from_rgb(0xec, 0xee, 0xf0) } else { Color32::from_rgb(0xf6, 0xf7, 0xf8) }, Color32::from_rgb(0xc9, 0xcc, 0xd1), MD_CHU),
        KieuNut::Chinh => (if re { Color32::from_rgb(0x1d, 0x4f, 0xd7) } else { MD_XANH }, MD_XANH, Color32::WHITE),
        KieuNut::Dung => (if re { Color32::from_rgb(0xfe, 0xe2, 0xe2) } else { Color32::from_rgb(0xff, 0xf5, 0xf5) }, Color32::from_rgb(0xfc, 0xa5, 0xa5), Color32::from_rgb(0xb9, 0x1c, 0x1c)),
    }
}

/// Màu viên thuốc (nền, viền, chữ): thường viền đen trên nền trắng, chính màu nhấn, dừng viền đỏ.
fn mau_thuoc(kieu: KieuNut, re: bool, sac: crate::giao_dien::chu_de::SacThai) -> (Color32, Color32, Color32) {
    match kieu {
        KieuNut::Thuong => (if re { rh::NEN } else { Color32::WHITE }, rh::CHU, rh::CHU),
        KieuNut::Chinh => (if re { sac.dam } else { sac.chinh }, if re { sac.dam } else { sac.chinh }, Color32::WHITE),
        KieuNut::Dung => (if re { Color32::from_rgb(0xfc, 0xe3, 0xe3) } else { Color32::WHITE }, rh::DO, rh::DO),
    }
}

/// Vẽ nút với góc trái trên tại `goc`; trả về phản hồi (bấm chỉ tính khi `bat`).
pub(crate) fn ve(ui: &mut egui::Ui, goc: Pos2, n: &Nut, id: &str) -> egui::Response {
    let r = Rect::from_min_size(goc, egui::vec2(rong(ui, n), n.cao));
    let ph = ui.interact(r, ui.scope_id().with(id), if n.bat { Sense::click() } else { Sense::hover() });
    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, n.bat, n.ten_ax.unwrap_or(n.nhan)));
    let cd = la_co_dien(ui.ctx());
    let thuoc = n.thuoc && !cd;
    let bo = if thuoc { n.cao / 2.0 } else if cd { 3.0 } else { 4.0 };
    let re = ph.hovered() && n.bat;
    let (nen, vien, chu) = if thuoc { mau_thuoc(n.kieu, re, crate::giao_dien::chu_de::nhan(ui.ctx())) } else { mau(n.kieu, re, cd) };
    // Nút chính xanh lá bị khoá ở Cổ điển đổi sang xanh xám nhạt thay vì làm mờ
    let khoa_la = cd && !n.bat && n.kieu == KieuNut::Chinh;
    let mo = |c: Color32| if n.bat { c } else if thuoc { rh::tron(c, Color32::WHITE, 0.45) } else { c.gamma_multiply(if cd { 0.5 } else { 0.45 }) };
    let (nen, vien, chu) = if khoa_la { (LA_KHOA, LA_KHOA, Color32::WHITE) } else { (mo(nen), mo(vien), mo(chu)) };
    let p = ui.painter();
    p.rect(r, bo, nen, Stroke::new(1.0, vien), StrokeKind::Inside);
    let g = p.layout_no_wrap(n.nhan.into(), phong(n, cd), chu);
    let tong = g.size().x + if n.icon.is_some() { 15.0 + 7.0 } else { 0.0 };
    let mut x = r.center().x - tong / 2.0;
    if let Some(ic) = n.icon {
        icon_svg::ve_net(ui, Rect::from_center_size(egui::pos2(x + 7.5, r.center().y), egui::vec2(15.0, 15.0)), ic, Some(chu), 1.5);
        x += 22.0;
    }
    ui.painter().galley(egui::pos2(x, r.center().y - g.size().y / 2.0), g, Color32::PLACEHOLDER);
    if ph.has_focus() {
        ui.painter().rect_stroke(r, bo, Stroke::new(2.0, MD_XANH), StrokeKind::Inside);
    }
    if n.bat {
        ph.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        ph
    }
}
