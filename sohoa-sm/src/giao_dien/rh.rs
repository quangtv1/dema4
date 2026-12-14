//! Kiểu Red Hat dùng chung cho Trang chủ, màn đầu các chức năng, chân trang và thanh menu: bảng màu, phông Red Hat
//! Text / Display (nhúng trong app), màu riêng từng chức năng, và mấy hình vẽ lặp lại (tấm trắng bo 16, nút viên thuốc,
//! nhãn viên, chữ cắt cho vừa).

use std::sync::Arc;

use eframe::egui::{self, Color32, Rect, Sense, Stroke, StrokeKind};

use crate::giao_dien::chu_de;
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
/// Xanh mặc định của Red Hat (màu nhấn số 0). Chỗ vẽ dùng màu nhấn người dùng chọn thì lấy `chu_de::nhan(ctx)`.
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
pub(crate) use crate::giao_dien::chu_de::bo_tam;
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
pub(crate) const M_DANG_PHAT_TRIEN: Mau = Mau::moi(0x6a6e73, 0xededed);

/// Màu riêng của chức năng theo cấu hình: tắt "Màu riêng từng chức năng" → một màu xám cho mọi chức năng.
pub(crate) fn mau_cn(ctx: &egui::Context, m: Mau) -> Mau {
    if chu_de::hien_tai(ctx).mau_chuc_nang { m } else { M_DANG_PHAT_TRIEN }
}

/// Chiều cao widget `cao` (mật độ Thoáng) theo mật độ đang chọn: Gọn thấp hơn 4 px.
pub(crate) fn cao(ctx: &egui::Context, cao: f32) -> f32 {
    let cao = chu_de::khung(cao);
    if chu_de::la_gon(ctx) { cao - 4.0 } else { cao }
}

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
    p.rect_filled(r, bo_tam(), Color32::WHITE);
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
    /// Không viền, không nền, chữ thường màu chữ; rê chuột mới hiện nền xanh nhạt.
    Phang,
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
    let sac = chu_de::nhan(ui.ctx());
    let (nen, vien, mau) = match (kieu, re) {
        (KieuNut::Chinh, false) => (sac.chinh, sac.chinh, Color32::WHITE),
        (KieuNut::Chinh, true) => (sac.dam, sac.dam, Color32::WHITE),
        (KieuNut::VienXanh, false) => (Color32::WHITE, sac.chinh, sac.chinh),
        (KieuNut::VienXanh, true) => (sac.nhat, sac.chinh, sac.chinh),
        (KieuNut::Vien, false) => (Color32::WHITE, VIEN, CHU),
        (KieuNut::Vien, true) => (Color32::WHITE, sac.chinh, sac.chinh),
        (KieuNut::Phang, false) => (Color32::TRANSPARENT, Color32::TRANSPARENT, CHU),
        (KieuNut::Phang, true) => (sac.nhat, sac.nhat, CHU),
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
        p.rect_stroke(r.expand(2.0), r.height() / 2.0 + 2.0, Stroke::new(2.0, sac.chinh), StrokeKind::Outside);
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
    let xanh = chu_de::nhan(ui.ctx()).chinh;
    let g = ui.painter().layout_no_wrap(chu_link.into(), f, xanh);
    let r = Rect::from_min_size(goc, g.size());
    let ph = ui.interact(r.expand2(egui::vec2(4.0, 2.0)), id, Sense::click());
    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, chu_link));
    let p = ui.painter();
    if ph.hovered() || ph.has_focus() {
        p.hline(r.x_range(), r.bottom() - 1.0, Stroke::new(1.0, xanh));
    }
    p.galley(r.min, g, xanh);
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

/// Công tắc 38 × 22: bật = nền xanh, núm trắng trượt sang phải. `ten` = tên trợ năng. Tắt (`ui` đang khoá): mờ.
pub(crate) fn cong_tac(ui: &mut egui::Ui, bat: &mut bool, ten: &str) -> egui::Response {
    // Cổ điển: ô tích thay công tắc trượt (mọi nơi dùng công tắc đều đổi theo mẫu giao diện)
    if chu_de::la_co_dien(ui.ctx()) {
        let gt = *bat;
        let r = ui.add(egui::Checkbox::without_text(bat));
        r.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, gt, ten));
        return r.on_hover_cursor(egui::CursorIcon::PointingHand);
    }
    let duoc = ui.is_enabled();
    let (r, mut ph) = ui.allocate_exact_size(egui::vec2(38.0, 22.0), Sense::click());
    if ph.clicked() {
        *bat = !*bat;
        ph.mark_changed();
    }
    let gt = *bat;
    ph.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, duoc, gt, ten));
    let t = ui.ctx().animate_bool_with_time(ph.id, gt, 0.12);
    let mo = |c: Color32| if duoc { c } else { tron(c, Color32::WHITE, 0.4) };
    let xanh = chu_de::nhan(ui.ctx()).chinh;
    let p = ui.painter();
    p.rect_filled(r, 11.0, mo(tron(xanh, CHU_MO, t)));
    p.circle_filled(egui::pos2(r.left() + 11.0 + 16.0 * t, r.center().y), 8.0, Color32::WHITE);
    if ph.has_focus() {
        p.rect_stroke(r.expand(2.0), 13.0, Stroke::new(2.0, xanh), StrokeKind::Outside);
    }
    if duoc { ph.on_hover_cursor(egui::CursorIcon::PointingHand) } else { ph }
}

/// Nút icon tròn 32 (nền xám nhạt khi rê chuột) trong `r`; `tip` = chú thích, phần trước " (" là tên trợ năng.
pub(crate) fn nut_icon(ui: &egui::Ui, r: Rect, id: egui::Id, khoa: &str, tip: &str) -> egui::Response {
    let ph = ui.interact(r, id, Sense::click());
    let ten = tip.split(" (").next().unwrap_or(tip).to_string();
    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, ten.clone()));
    if ph.hovered() {
        ui.painter().circle_filled(r.center(), r.width().min(r.height()) / 2.0, NEN);
    }
    icon_svg::ve_net(ui, Rect::from_center_size(r.center(), egui::vec2(18.0, 18.0)), khoa, Some(if ph.hovered() { CHU } else { CHU_VUA }), 1.7);
    ph.on_hover_text(tip).on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Nút viên thuốc tự cấp chỗ trong bố cục (cao `cao`, đệm 14, chữ đậm 13).
pub(crate) fn nut_xep(ui: &mut egui::Ui, nhan: &str, icon: Option<&str>, kieu: KieuNut, bat: bool, cao: f32) -> egui::Response {
    nut_xep_co(ui, nhan, icon, kieu, bat, cao, 13.0)
}

/// Như `nut_xep` với cỡ chữ `co` (icon và đệm co theo chữ) — dùng cho đầu khối thấp.
pub(crate) fn nut_xep_co(ui: &mut egui::Ui, nhan: &str, icon: Option<&str>, kieu: KieuNut, bat: bool, cao: f32, co: f32) -> egui::Response {
    // Nút phẳng: chữ thường (không đậm) như chữ trong khối
    let f = if matches!(kieu, KieuNut::Phang) { chu(co) } else { dam(co) };
    let (co_icon, dem) = (co + 2.0, co + 1.0);
    let rong = rong_nut(ui.painter(), nhan, &f, icon.map(|_| co_icon), dem);
    let (r, _) = ui.allocate_exact_size(egui::vec2(rong, self::cao(ui.ctx(), cao)), Sense::hover());
    nut(ui, r, ui.next_auto_id().with(("rh_nut_xep", nhan)), nhan, icon.map(|k| (k, co_icon)), f, kieu, bat)
}

/// Hộp modal kiểu Red Hat: tấm trắng bo 20, tiêu đề đậm 20 + nút ✕, rồi `noi_dung` (thân và chân do nơi gọi vẽ).
/// `dong` được đặt true khi bấm ✕.
pub(crate) fn hop<R>(ctx: &egui::Context, id: &'static str, kich: egui::Vec2, tieu_de: &str, dong: &mut bool, noi_dung: impl FnOnce(&mut egui::Ui) -> R) -> egui::ModalResponse<R> {
    egui::Modal::new(egui::Id::unique(id)).frame(khung_hop()).backdrop_color(Color32::from_rgba_unmultiplied(21, 21, 21, 128)).show(ctx, |ui| than_hop(ui, kich, tieu_de, dong, noi_dung))
}

/// Như `hop` nhưng không chặn app (không nền mờ): nổi giữa cửa sổ, phần còn lại vẫn bấm được. Trả `true` ở phần tử
/// thứ hai khi người dùng bấm ra ngoài hộp hoặc nhấn Esc (nơi gọi đóng hộp).
pub(crate) fn hop_noi<R>(ctx: &egui::Context, id: &'static str, kich: egui::Vec2, tieu_de: &str, dong: &mut bool, noi_dung: impl FnOnce(&mut egui::Ui) -> R) -> (R, bool) {
    let ph = egui::Area::new(egui::Id::unique(id)).order(egui::Order::Foreground).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| khung_hop().show(ui, |ui| than_hop(ui, kich, tieu_de, dong, noi_dung)).inner);
    let o = ph.response.rect;
    let ngoai = ctx.input(|i| i.key_pressed(egui::Key::Escape) || (i.pointer.any_pressed() && i.pointer.press_origin().is_some_and(|p| !o.contains(p))));
    (ph.inner, ngoai)
}

fn khung_hop() -> egui::Frame {
    egui::Frame::new().fill(Color32::WHITE).corner_radius(20).shadow(egui::Shadow { offset: [0, 24], blur: 70, spread: 0, color: Color32::from_black_alpha(102) })
}

/// Thân chung của `hop` / `hop_noi`: tiêu đề + nút ✕ rồi `noi_dung`.
fn than_hop<R>(ui: &mut egui::Ui, kich: egui::Vec2, tieu_de: &str, dong: &mut bool, noi_dung: impl FnOnce(&mut egui::Ui) -> R) -> R {
    {
        let man = ui.ctx().content_rect();
        ui.set_width(kich.x.min(man.width() - 40.0));
        if kich.y > 0.0 {
            let cao = kich.y.min(man.height() - 40.0);
            ui.set_min_height(cao);
            ui.set_max_height(cao);
        }
        ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
        for kieu in [egui::TextStyle::Body, egui::TextStyle::Button] {
            ui.style_mut().text_styles.insert(kieu, chu(13.5));
        }
        ui.visuals_mut().override_text_color = Some(CHU);
        let cao_dau = chu_de::khung(62.0);
        let (o, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), cao_dau), Sense::hover());
        ui.painter().text(egui::pos2(o.left() + 24.0, o.center().y + 2.0), egui::Align2::LEFT_CENTER, tieu_de, dam(20.0), CHU);
        let o_x = Rect::from_center_size(egui::pos2(o.right() - 32.0, o.center().y + 2.0), egui::vec2(32.0, 32.0));
        if nut_icon(ui, o_x, ui.scope_id().with("rh_hop_dong"), "rh_x", "Đóng (Esc)").clicked() {
            *dong = true;
        }
        noi_dung(ui)
    }
}

/// Chân hộp `hop`: kẻ trên, đệm 14 × 24; `trai` vẽ phía trái, `phai` vẽ từ mép phải vào (nút đầu tiên nằm sát phải).
pub(crate) fn chan_hop(ui: &mut egui::Ui, trai: impl FnOnce(&mut egui::Ui), phai: impl FnOnce(&mut egui::Ui)) {
    let (k, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(k, 0.0, VIEN_NHAT);
    egui::Frame::new().inner_margin(egui::Margin::symmetric(24, 14)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            trai(ui);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), phai);
        });
    });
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
        let ds = [M_DEM, M_TACH, M_MUC_LUC, M_BOC, M_GHIM, M_SCAN, M_KY, M_GOI, M_DANG_PHAT_TRIEN];
        for (i, a) in ds.iter().enumerate() {
            for b in &ds[i + 1..] {
                assert_ne!(a, b);
            }
        }
    }
}
