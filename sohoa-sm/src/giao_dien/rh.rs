//! Kiểu Red Hat dùng chung cho Trang chủ, màn đầu các chức năng, chân trang và thanh menu: bảng màu, phông Red Hat
//! Text / Display (nhúng trong app), màu riêng từng chức năng, và mấy hình vẽ lặp lại (tấm trắng bo 16, nút viên thuốc,
//! nhãn viên, chữ cắt cho vừa).

use std::sync::Arc;

use eframe::egui::{self, Color32, Rect, Sense, Stroke, StrokeKind};

use crate::giao_dien::icon_svg;

const fn rgb(c: u32) -> Color32 {
    Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

pub(crate) const NEN: Color32 = rgb(0xf0f0f0);
pub(crate) const CHU: Color32 = rgb(0x151515);
pub(crate) const CHU_VUA: Color32 = rgb(0x4d4d4d);
pub(crate) const CHU_PHU: Color32 = rgb(0x6a6e73);
pub(crate) const CHU_MO: Color32 = rgb(0x8a8d90);
pub(crate) const VIEN: Color32 = rgb(0xd2d2d2);
pub(crate) const VIEN_NHAT: Color32 = rgb(0xe0e0e0);
pub(crate) const VIEN_DUT: Color32 = rgb(0xb8bbbe);
pub(crate) const XAM: Color32 = rgb(0xf5f5f5);
pub(crate) const XAM_NEN: Color32 = rgb(0xfafafa);
pub(crate) const XANH: Color32 = rgb(0x0066cc);
pub(crate) const XANH_DAM: Color32 = rgb(0x004d99);
pub(crate) const XANH_NHAT: Color32 = rgb(0xe0f0ff);
pub(crate) const XANH_LA: Color32 = rgb(0x3e8635);
pub(crate) const XANH_LA_NEN: Color32 = rgb(0xf3faf2);
pub(crate) const DO: Color32 = rgb(0xc9190b);
/// Đỏ thương hiệu Red Hat: thanh 2 px ở chân mục menu khi rê chuột.
pub(crate) const DO_RH: Color32 = rgb(0xee0000);
pub(crate) const CAM: Color32 = rgb(0xb26a00);
pub(crate) const CAM_NEN: Color32 = rgb(0xfdf7e7);
pub(crate) const VANG_CHU: Color32 = rgb(0x96640f);
pub(crate) const VANG_VIEN: Color32 = rgb(0xf5e0a8);
/// Nền thanh menu và nền mục menu khi rê chuột.
pub(crate) const DEN: Color32 = rgb(0x151515);
pub(crate) const DEN_RE: Color32 = rgb(0x292929);

/// Bo góc tấm trắng và khe giữa các tấm.
pub(crate) const BO_TAM: f32 = 16.0;
pub(crate) const KHE_TAM: f32 = 8.0;

/// Màu riêng của một chức năng: `m` = nét / nhấn, `n` = nền nhạt (chấm sau icon, nhãn trên thanh menu).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Mau {
    pub m: Color32,
    pub n: Color32,
}

impl Mau {
    const fn moi(m: u32, n: u32) -> Self {
        Mau { m: rgb(m), n: rgb(n) }
    }

    /// Màu nước dâng trong ô icon khi rê chuột: màu nhấn 30 % trên nền trắng.
    pub fn nuoc(self) -> Color32 {
        tron(self.m, Color32::WHITE, 0.30)
    }
}

pub(crate) const M_DEM: Mau = Mau::moi(0x0066cc, 0xe0f0ff);
pub(crate) const M_TACH: Mau = Mau::moi(0x5e40be, 0xece6ff);
pub(crate) const M_MUC_LUC: Mau = Mau::moi(0x3e8635, 0xe9f7df);
pub(crate) const M_BOC: Mau = Mau::moi(0xca6c0f, 0xffe8cc);
pub(crate) const M_GHIM: Mau = Mau::moi(0x147878, 0xdaf2f2);
pub(crate) const M_SCAN: Mau = Mau::moi(0xa21caf, 0xf8e3fb);
pub(crate) const M_KY: Mau = Mau::moi(0xc9190b, 0xfce3e3);
/// Đóng gói SIP: nâu vàng (hộp lưu trữ), khác cam của Bóc tách.
pub(crate) const M_GOI: Mau = Mau::moi(0x8a6000, 0xf9eccb);
/// Nhaplieu.com: chàm, khác xanh của Đếm.
pub(crate) const M_NHAP_LIEU: Mau = Mau::moi(0x3c3fa8, 0xe6e7fb);
pub(crate) const M_DANG_PHAT_TRIEN: Mau = Mau::moi(0x6a6e73, 0xededed);

/// Trộn `a` (tỉ lệ `t`) với `b`.
pub(crate) fn tron(a: Color32, b: Color32, t: f32) -> Color32 {
    let k = |x: u8, y: u8| (x as f32 * t + y as f32 * (1.0 - t)).round() as u8;
    Color32::from_rgb(k(a.r(), b.r()), k(a.g(), b.g()), k(a.b(), b.b()))
}

/// Red Hat Text thường.
pub(crate) fn chu(co: f32) -> egui::FontId {
    crate::chuc_nang::xoa_ghim::gui::font_ks(co, false)
}

/// Red Hat Text vừa (cỡ < 15) hoặc Red Hat Display vừa (cỡ ≥ 15, dùng cho tiêu đề).
pub(crate) fn dam(co: f32) -> egui::FontId {
    crate::chuc_nang::xoa_ghim::gui::font_ks(co, true)
}

/// Tấm trắng bo 16.
pub(crate) fn tam(p: &egui::Painter, r: Rect) {
    p.rect_filled(r, BO_TAM, Color32::WHITE);
}

/// Chữ một dòng cắt cho vừa `rong`: `dau` = cắt đầu (giữ đuôi đường dẫn), không thì cắt cuối; thêm "…".
pub(crate) fn cat(p: &egui::Painter, chu: &str, f: egui::FontId, mau: Color32, rong: f32, dau: bool) -> Arc<egui::Galley> {
    crate::app::trang_chu::cat(p, chu, f, mau, rong, dau)
}

/// Kiểu nút viên thuốc.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum KieuNut {
    /// Nền xanh chữ trắng (hành động chính).
    Chinh,
    /// Viền xanh chữ xanh trên nền trắng.
    VienXanh,
    /// Viền xám chữ đen trên nền trắng; rê chuột viền và chữ chuyển xanh.
    Vien,
}

/// Bề rộng nút viên thuốc: đệm `dem` hai bên, icon `co_icon` (nếu có) cách chữ 8.
pub(crate) fn rong_nut(p: &egui::Painter, nhan: &str, f: &egui::FontId, co_icon: Option<f32>, dem: f32) -> f32 {
    let g = p.layout_no_wrap(nhan.into(), f.clone(), CHU);
    2.0 * dem + g.size().x + co_icon.map_or(0.0, |c| c + 8.0)
}

/// Nút viên thuốc trong `r` (icon bộ nét tròn + chữ, căn giữa). `bat = false`: mờ, không nhận bấm.
#[allow(clippy::too_many_arguments)]
pub(crate) fn nut(ui: &egui::Ui, r: Rect, id: egui::Id, nhan: &str, icon: Option<(&str, f32)>, f: egui::FontId, kieu: KieuNut, bat: bool) -> egui::Response {
    let ph = ui.interact(r, id, if bat { Sense::click() } else { Sense::hover() });
    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, bat, nhan));
    let re = bat && ph.hovered();
    let (nen, vien, mau) = match (kieu, re) {
        (KieuNut::Chinh, false) => (XANH, XANH, Color32::WHITE),
        (KieuNut::Chinh, true) => (XANH_DAM, XANH_DAM, Color32::WHITE),
        (KieuNut::VienXanh, false) => (Color32::WHITE, XANH, XANH),
        (KieuNut::VienXanh, true) => (XANH_NHAT, XANH, XANH),
        (KieuNut::Vien, false) => (Color32::WHITE, VIEN, CHU),
        (KieuNut::Vien, true) => (Color32::WHITE, XANH, XANH),
    };
    let mo = |c: Color32| if bat { c } else { tron(c, Color32::WHITE, 0.45) };
    let p = ui.painter();
    p.rect(r, r.height() / 2.0, mo(nen), Stroke::new(1.0, mo(vien)), StrokeKind::Inside);
    let g = p.layout_no_wrap(nhan.into(), f, mo(mau));
    let rong = g.size().x + icon.map_or(0.0, |(_, c)| c + 8.0);
    let mut x = r.center().x - rong / 2.0;
    if let Some((khoa, co)) = icon {
        icon_svg::ve_net(ui, Rect::from_center_size(egui::pos2(x + co / 2.0, r.center().y), egui::vec2(co, co)), khoa, Some(mo(mau)), 1.7);
        x += co + 8.0;
    }
    p.galley(egui::pos2(x, r.center().y - g.size().y / 2.0), g, mo(mau));
    if ph.has_focus() {
        p.rect_stroke(r.expand(2.0), r.height() / 2.0 + 2.0, Stroke::new(2.0, XANH), StrokeKind::Outside);
    }
    if bat { ph.on_hover_cursor(egui::CursorIcon::PointingHand) } else { ph }
}

/// Nhãn viên (nền `nen`, chữ `mau`) đặt tại góc trên trái `goc`, cao `cao`, đệm ngang `dem`. Trả khung đã vẽ.
pub(crate) fn nhan_vien(p: &egui::Painter, goc: egui::Pos2, chu_nhan: &str, f: egui::FontId, mau: Color32, nen: Color32, cao: f32, dem: f32) -> Rect {
    let g = p.layout_no_wrap(chu_nhan.into(), f, mau);
    let r = Rect::from_min_size(goc, egui::vec2(g.size().x + 2.0 * dem, cao));
    p.rect_filled(r, cao / 2.0, nen);
    p.galley(egui::pos2(r.left() + dem, r.center().y - g.size().y / 2.0), g, mau);
    r
}

/// Link chữ xanh tại `goc` (trên trái); rê chuột thì gạch chân.
pub(crate) fn link(ui: &egui::Ui, goc: egui::Pos2, id: egui::Id, chu_link: &str, f: egui::FontId) -> egui::Response {
    let g = ui.painter().layout_no_wrap(chu_link.into(), f, XANH);
    let r = Rect::from_min_size(goc, g.size());
    let ph = ui.interact(r.expand2(egui::vec2(4.0, 2.0)), id, Sense::click());
    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, chu_link));
    let p = ui.painter();
    if ph.hovered() || ph.has_focus() {
        p.hline(r.x_range(), r.bottom() - 1.0, Stroke::new(1.0, XANH));
    }
    p.galley(r.min, g, XANH);
    ph.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Đường viền đứt bo góc `bo` quanh `r` (nét `dai`, hở `ho`).
pub(crate) fn vien_dut(p: &egui::Painter, r: Rect, bo: f32, net: Stroke, dai: f32, ho: f32) {
    let mut diem: Vec<egui::Pos2> = Vec::with_capacity(4 * 9 + 1);
    let goc = [(r.right() - bo, r.top() + bo, -90.0_f32), (r.right() - bo, r.bottom() - bo, 0.0), (r.left() + bo, r.bottom() - bo, 90.0), (r.left() + bo, r.top() + bo, 180.0)];
    for (cx, cy, bat_dau) in goc {
        for i in 0..=8 {
            let a = (bat_dau + 90.0 * i as f32 / 8.0).to_radians();
            diem.push(egui::pos2(cx + bo * a.cos(), cy + bo * a.sin()));
        }
    }
    diem.push(diem[0]);
    p.extend(egui::Shape::dashed_line(&diem, net, dai, ho));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tron_mau_theo_ti_le() {
        assert_eq!(tron(Color32::BLACK, Color32::WHITE, 0.0), Color32::WHITE);
        assert_eq!(tron(Color32::BLACK, Color32::WHITE, 1.0), Color32::BLACK);
        assert_eq!(M_DEM.nuoc(), Color32::from_rgb(0xb3, 0xd1, 0xf0), "30 % #0066cc trên trắng");
    }

    #[test]
    fn mau_chuc_nang_khac_nhau() {
        let ds = [M_DEM, M_TACH, M_MUC_LUC, M_BOC, M_GHIM, M_SCAN, M_KY, M_GOI, M_NHAP_LIEU, M_DANG_PHAT_TRIEN];
        for (i, a) in ds.iter().enumerate() {
            for b in &ds[i + 1..] {
                assert_ne!(a, b);
            }
        }
    }
}
