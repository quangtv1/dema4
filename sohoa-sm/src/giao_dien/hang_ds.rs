//! Phần tử danh sách kiểu prototype "profile + kho" (Cấu hình › Bóc tách, popup profile, Kho đám mây): bảng theo cột
//! (tiêu đề cột và từng dòng cùng bề rộng ô, kẻ mảnh giữa dòng), ô icon 32 bo 9 có nền màu, tên hai tầng, ô tick 18,
//! nút icon tròn 32, nút viên thuốc (có chevron mở menu), chấm trạng thái, thanh tỉ lệ, nhãn loại, ô trống viền đứt,
//! thẻ chọn bước và mục menu thả. Vẽ bằng painter với kích thước cố định để hai mẫu giao diện cùng một dáng.

use std::sync::Arc;

use eframe::egui::{self, Align, Color32, Layout, Rect, Sense, Stroke, StrokeKind};

use crate::giao_dien::{chu_de, icon_svg, rh};

/// Khe giữa hai cột.
pub(crate) const KHE: f32 = 14.0;
/// Cao một dòng có tên hai tầng.
pub(crate) const CAO_DONG: f32 = 36.0;

pub(crate) const CHU_OK: Color32 = Color32::from_rgb(0x3d, 0x73, 0x17);
pub(crate) const CHU_LOI: Color32 = Color32::from_rgb(0xa3, 0x00, 0x00);
pub(crate) const CHU_VANG: Color32 = Color32::from_rgb(0x73, 0x48, 0x0b);
pub(crate) const MAU_SAO: Color32 = Color32::from_rgb(0xb2, 0x6a, 0x00);

/// 1 cột: bề rộng cố định (`None` = chia phần còn lại), căn giữa hay trái, tiêu đề.
#[derive(Clone, Copy)]
pub(crate) struct Cot {
    pub rong: Option<f32>,
    pub giua: bool,
    /// Ô xếp từ mép phải (widget thêm trước nằm sát phải).
    pub phai: bool,
    pub tieu_de: &'static str,
}

pub(crate) const fn cot(rong: f32, giua: bool, tieu_de: &'static str) -> Cot {
    Cot { rong: Some(rong), giua, phai: false, tieu_de }
}

pub(crate) const fn cot_gian(tieu_de: &'static str) -> Cot {
    Cot { rong: None, giua: false, phai: false, tieu_de }
}

pub(crate) const fn cot_phai(rong: f32, tieu_de: &'static str) -> Cot {
    Cot { rong: Some(rong), giua: false, phai: true, tieu_de }
}

fn chia(cot: &[Cot], tong: f32) -> Vec<f32> {
    let co_dinh: f32 = cot.iter().filter_map(|c| c.rong).sum::<f32>() + KHE * cot.len().saturating_sub(1) as f32;
    let so_gian = cot.iter().filter(|c| c.rong.is_none()).count().max(1) as f32;
    let gian = ((tong - co_dinh) / so_gian).max(24.0);
    cot.iter().map(|c| c.rong.unwrap_or(gian)).collect()
}

/// Hàng tiêu đề cột: chữ 12 xám, kẻ dưới.
pub(crate) fn dau_cot(ui: &mut egui::Ui, cot: &[Cot]) {
    let rong = ui.available_width();
    let w = chia(cot, rong);
    let (r, _) = ui.allocate_exact_size(egui::vec2(rong, 24.0), Sense::hover());
    let p = ui.painter();
    let mut x = r.left();
    for (c, w) in cot.iter().zip(&w) {
        if !c.tieu_de.is_empty() {
            let (pos, canh) = if c.giua {
                (egui::pos2(x + w / 2.0, r.top() + 9.0), egui::Align2::CENTER_CENTER)
            } else if c.phai {
                (egui::pos2(x + w, r.top() + 9.0), egui::Align2::RIGHT_CENTER)
            } else {
                (egui::pos2(x, r.top() + 9.0), egui::Align2::LEFT_CENTER)
            };
            p.text(pos, canh, c.tieu_de, rh::chu(12.0), rh::CHU_PHU);
        }
        x += w + KHE;
    }
    p.hline(r.x_range(), r.bottom() - 0.5, Stroke::new(1.0, rh::VIEN));
}

/// Một dòng bảng: `o(i, ui)` vẽ ô thứ `i` (ô căn giữa: widget nằm giữa ô; ô trái: xếp ngang, căn giữa dọc).
/// `dau`: dòng đầu (không kẻ trên).
pub(crate) fn dong(ui: &mut egui::Ui, cot: &[Cot], dau: bool, o: impl FnMut(usize, &mut egui::Ui)) {
    dong_nen(ui, cot, dau, None, o);
}

/// Nền chung của 1 dòng đang mở ô Nâng cao và khung mở rộng bên dưới (liền thành 1 khối).
pub(crate) const NEN_MO_RONG: Color32 = Color32::from_rgb(0xF2, 0xF7, 0xFD);
/// Màu icon gửi theo lô.
const MAU_LO: Color32 = Color32::from_rgb(0xC2, 0x7C, 0x0E);
/// Chú thích chung của icon gửi theo lô.
pub(crate) const CHU_LO: &str = "Gửi theo lô (Gemini): rẻ hơn nhưng chậm — kết quả trả sau, không đọc ngay";

/// Vẽ icon gửi theo lô tâm `tam`: đồng hồ nét mảnh (vòng tròn + núm trên), kim phút quay chậm — "chờ, kết quả trả sau".
pub(crate) fn ve_icon_lo(ve: &egui::Painter, tam: egui::Pos2) {
    let t = ve.ctx().input(|i| i.time) as f32;
    let net = Stroke::new(1.4, MAU_LO);
    let r = 6.5;
    let o = tam + egui::vec2(0.0, 1.0);
    ve.circle_stroke(o, r, net);
    // Núm bấm phía trên
    ve.line_segment([egui::pos2(o.x - 2.0, o.y - r - 2.2), egui::pos2(o.x + 2.0, o.y - r - 2.2)], net);
    ve.line_segment([egui::pos2(o.x, o.y - r - 2.2), egui::pos2(o.x, o.y - r)], net);
    // Kim giờ cố định, kim phút quay 1 vòng / 3 giây
    ve.line_segment([o, o + egui::vec2(0.0, -3.2)], net);
    let goc = t * std::f32::consts::TAU / 3.0;
    ve.line_segment([o, o + egui::vec2(goc.sin(), -goc.cos()) * 4.6], net);
    ve.circle_filled(o, 1.1, MAU_LO);
    ve.ctx().request_repaint_after(std::time::Duration::from_millis(60));
}

/// Như `dong`, tô nền `nen` (nếu có) phía sau cả dòng.
pub(crate) fn dong_nen(ui: &mut egui::Ui, cot: &[Cot], dau: bool, nen: Option<Color32>, mut o: impl FnMut(usize, &mut egui::Ui)) {
    let cho_nen = nen.map(|_| ui.painter().add(egui::Shape::Noop));
    let tren = ui.cursor().top();
    let rong = ui.available_width();
    let w = chia(cot, rong);
    if !dau {
        let y = ui.cursor().top();
        ui.painter().hline(ui.cursor().left()..=ui.cursor().left() + rong, y, Stroke::new(1.0, rh::VIEN_NHAT));
    }
    ui.add_space(9.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = KHE;
        for (i, (c, w)) in cot.iter().zip(&w).enumerate() {
            let bo_cuc = if c.giua {
                Layout::centered_and_justified(egui::Direction::LeftToRight)
            } else if c.phai {
                Layout::right_to_left(Align::Center)
            } else {
                Layout::left_to_right(Align::Center)
            };
            ui.allocate_ui_with_layout(egui::vec2(*w, CAO_DONG), bo_cuc, |ui| {
                ui.set_min_size(egui::vec2(*w, CAO_DONG));
                ui.set_max_width(*w);
                ui.spacing_mut().item_spacing.x = 8.0;
                o(i, ui);
            });
        }
    });
    ui.add_space(9.0);
    if let (Some(idx), Some(mau)) = (cho_nen, nen) {
        let r = egui::Rect::from_min_max(egui::pos2(ui.min_rect().left(), tren + 1.0), egui::pos2(ui.min_rect().left() + rong, ui.cursor().top()));
        // Bo 2 góc trên: dòng mở rộng nối liền khung bên dưới
        ui.painter().set(idx, egui::Shape::rect_filled(r, egui::CornerRadius { nw: 8, ne: 8, sw: 0, se: 0 }, mau));
    }
}

/// Khung mở rộng dưới 1 dòng bảng (Nâng cao…): cùng nền `NEN_MO_RONG` với dòng (vẽ bằng `dong_nen`), liền ngay dưới,
/// bo 2 góc dưới — nhìn như 1 khối với dòng đang mở. Nội dung thụt trái `thut` cho thẳng cột tên.
pub(crate) fn khung_mo_rong<R>(ui: &mut egui::Ui, thut: i8, noi_dung: impl FnOnce(&mut egui::Ui) -> R) -> R {
    egui::Frame::new()
        .fill(NEN_MO_RONG)
        .corner_radius(egui::CornerRadius { nw: 0, ne: 0, sw: 8, se: 8 })
        .inner_margin(egui::Margin { left: thut, right: 16, top: 4, bottom: 14 })
        .outer_margin(egui::Margin { bottom: 6, ..Default::default() })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            noi_dung(ui)
        })
        .inner
}

/// Ô icon 32 × 32 bo 9, nền `nen`, icon `khoa` màu `mau`.
pub(crate) fn o_icon(ui: &mut egui::Ui, khoa: &str, nen: Color32, mau: Color32) {
    let (r, _) = ui.allocate_exact_size(egui::vec2(32.0, 32.0), Sense::hover());
    ui.painter().rect_filled(r, 9.0, nen);
    icon_svg::ve(ui, Rect::from_center_size(r.center(), egui::vec2(16.0, 16.0)), khoa, Some(mau));
}

/// Ô icon 32 × 32 của dòng gửi theo lô: đồng hồ động trên nền cam rất nhạt (thay icon loại ở đầu dòng, không đẩy chữ).
pub(crate) fn o_icon_lo(ui: &mut egui::Ui) -> egui::Response {
    let (r, ph) = ui.allocate_exact_size(egui::vec2(32.0, 32.0), Sense::hover());
    ui.painter().rect_filled(r, 9.0, Color32::from_rgb(0xFD, 0xF3, 0xE3));
    ve_icon_lo(ui.painter(), r.center() - egui::vec2(0.0, 1.0));
    ph.on_hover_text(CHU_LO)
}

/// Ô icon xám mặc định.
pub(crate) fn o_icon_xam(ui: &mut egui::Ui, khoa: &str) {
    o_icon(ui, khoa, rh::XAM, rh::CHU_VUA);
}

/// Tên đậm + dòng phụ (cắt "…" theo bề rộng còn lại; rê chuột hiện đủ). `tat`: chữ mờ (dòng đang tắt).
pub(crate) fn ten2(ui: &mut egui::Ui, ten: &str, phu: &str, mau_phu: Option<Color32>, tat: bool) -> egui::Response {
    let rong = ui.available_width().max(40.0);
    let co_phu = !phu.is_empty();
    let (r, ph) = ui.allocate_exact_size(egui::vec2(rong, if co_phu { 36.0 } else { 20.0 }), Sense::hover());
    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, ten));
    let p = ui.painter();
    let (mau_ten, mau_p) = if tat { (rh::CHU_MO, rh::CHU_MO) } else { (rh::CHU, mau_phu.unwrap_or(rh::CHU_PHU)) };
    let g = rh::cat(p, ten, rh::dam(13.5), mau_ten, rong, false);
    let cat_ten = g.size().x >= rong - 1.0;
    p.galley(egui::pos2(r.left(), r.top()), g, mau_ten);
    let mut cat_phu = false;
    if co_phu {
        let g = rh::cat(p, phu, rh::chu(12.5), mau_p, rong, false);
        cat_phu = g.size().x >= rong - 1.0;
        p.galley(egui::pos2(r.left(), r.top() + 19.0), g, mau_p);
    }
    if cat_ten || cat_phu {
        let day = if co_phu { format!("{ten}\n{phu}") } else { ten.to_string() };
        return ph.on_hover_text(day);
    }
    ph
}

/// Chữ một dòng cỡ 13 (cắt "…").
pub(crate) fn chu(ui: &mut egui::Ui, s: &str, mau: Color32) -> egui::Response {
    let rong = ui.available_width().max(20.0);
    let g = rh::cat(ui.painter(), s, rh::chu(13.0), mau, rong, false);
    let (r, ph) = ui.allocate_exact_size(egui::vec2(g.size().x, 20.0), Sense::hover());
    ui.painter().galley(egui::pos2(r.left(), r.center().y - g.size().y / 2.0), g, mau);
    ph
}

/// Ô tick vuông 18 bo 4 (xanh + dấu ✓ khi bật). `khoa`: không bấm được, mờ.
pub(crate) fn o_tick(ui: &mut egui::Ui, bat: &mut bool, khoa: bool, ten: &str) -> egui::Response {
    let mau = chu_de::nhan(ui.ctx()).chinh;
    o_tick_mau(ui, bat, khoa, ten, mau)
}

/// Màu ô tick trong hộp Profile: xám than đậm, tách khỏi màu xanh của tiêu đề / link.
pub(crate) const MAU_TICK_PROFILE: Color32 = Color32::from_rgb(0x33, 0x41, 0x55);

/// Như `o_tick` nhưng nền ô đã tick màu `mau`.
pub(crate) fn o_tick_mau(ui: &mut egui::Ui, bat: &mut bool, khoa: bool, ten: &str, mau: Color32) -> egui::Response {
    let (r, mut ph) = ui.allocate_exact_size(egui::vec2(18.0, 18.0), if khoa { Sense::hover() } else { Sense::click() });
    if !khoa && ph.clicked() {
        *bat = !*bat;
        ph.mark_changed();
    }
    let gt = *bat;
    ph.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, !khoa, gt, ten));
    let mo = |c: Color32| if khoa { rh::tron(c, Color32::WHITE, 0.5) } else { c };
    let p = ui.painter();
    if gt {
        p.rect_filled(r, 4.0, mo(mau));
        icon_svg::ve(ui, Rect::from_center_size(r.center(), egui::vec2(12.0, 12.0)), "pf_tick", Some(Color32::WHITE));
    } else {
        p.rect(r, 4.0, Color32::WHITE, Stroke::new(1.0, mo(rh::CHU_MO)), StrokeKind::Inside);
    }
    if khoa { ph } else { ph.on_hover_cursor(egui::CursorIcon::PointingHand) }
}

/// Nút icon tròn 32 (`khoa` = icon). `bat = false`: icon mờ 35 %, không bấm.
pub(crate) fn nut_ic(ui: &mut egui::Ui, khoa: &str, tip: &str, bat: bool) -> egui::Response {
    let (r, ph) = ui.allocate_exact_size(egui::vec2(32.0, 32.0), Sense::hover());
    if !bat {
        icon_svg::ve(ui, Rect::from_center_size(r.center(), egui::vec2(16.0, 16.0)), khoa, Some(rh::tron(rh::CHU_VUA, Color32::WHITE, 0.35)));
        return ph.on_hover_text(tip);
    }
    let id = ui.next_auto_id().with(("hang_ds_nut_ic", khoa, tip));
    ui.skip_ahead_auto_ids(1);
    rh::nut_icon(ui, r, id, khoa, tip)
}

/// Kiểu nút viên thuốc.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum KieuPill {
    /// Nền xanh chữ trắng.
    Xanh,
    /// Viền xanh chữ xanh.
    VienXanh,
    /// Viền đen chữ đen.
    Vien,
    /// Viền đỏ chữ đỏ.
    Do,
}

/// Nút viên thuốc: icon trái (tuỳ chọn) + chữ + chevron (khi mở menu). `nho`: cao 28, chữ 13; không thì cao 32.
pub(crate) fn pill(ui: &mut egui::Ui, nhan: &str, icon: Option<&str>, chevron: bool, kieu: KieuPill, nho: bool, bat: bool) -> egui::Response {
    let (cao, dem, f) = if nho { (28.0, 12.0, rh::dam(13.0)) } else { (32.0, 16.0, rh::dam(13.5)) };
    let g0 = ui.painter().layout_no_wrap(nhan.into(), f.clone(), rh::CHU);
    let rong = 2.0 * dem + g0.size().x + icon.map_or(0.0, |_| 16.0 + 8.0) + if chevron { 8.0 + 14.0 } else { 0.0 };
    let (r, ph) = ui.allocate_exact_size(egui::vec2(rong, cao), if bat { Sense::click() } else { Sense::hover() });
    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, bat, nhan));
    let re = bat && ph.hovered();
    let sac = chu_de::nhan(ui.ctx());
    let (nen, vien, mau) = match (kieu, re) {
        (KieuPill::Xanh, false) => (sac.chinh, sac.chinh, Color32::WHITE),
        (KieuPill::Xanh, true) => (sac.dam, sac.dam, Color32::WHITE),
        (KieuPill::VienXanh, false) => (Color32::WHITE, sac.chinh, sac.chinh),
        (KieuPill::VienXanh, true) => (sac.nhat, sac.chinh, sac.chinh),
        (KieuPill::Vien, false) => (Color32::WHITE, rh::CHU, rh::CHU),
        (KieuPill::Vien, true) => (rh::NEN, rh::CHU, rh::CHU),
        (KieuPill::Do, false) => (Color32::WHITE, Color32::from_rgb(0xb1, 0x38, 0x0b), Color32::from_rgb(0xb1, 0x38, 0x0b)),
        (KieuPill::Do, true) => (Color32::from_rgb(0xff, 0xe3, 0xd9), Color32::from_rgb(0xb1, 0x38, 0x0b), Color32::from_rgb(0xb1, 0x38, 0x0b)),
    };
    let mo = |c: Color32| if bat { c } else { rh::tron(c, Color32::WHITE, 0.4) };
    let p = ui.painter();
    p.rect(r, cao / 2.0, mo(nen), Stroke::new(1.0, mo(vien)), StrokeKind::Inside);
    let mut x = r.left() + dem;
    if let Some(k) = icon {
        icon_svg::ve(ui, Rect::from_min_size(egui::pos2(x, r.center().y - 8.0), egui::vec2(16.0, 16.0)), k, Some(mo(mau)));
        x += 16.0 + 8.0;
    }
    let g = ui.painter().layout_no_wrap(nhan.into(), f, mo(mau));
    let w = g.size().x;
    ui.painter().galley(egui::pos2(x, r.center().y - g.size().y / 2.0), g, mo(mau));
    if chevron {
        icon_svg::ve(ui, Rect::from_min_size(egui::pos2(x + w + 8.0, r.center().y - 7.0), egui::vec2(14.0, 14.0)), "pf_xuong", Some(mo(mau)));
    }
    if ph.has_focus() {
        ui.painter().rect_stroke(r.expand(2.0), cao / 2.0 + 2.0, Stroke::new(2.0, sac.chinh), StrokeKind::Outside);
    }
    if bat { ph.on_hover_cursor(egui::CursorIcon::PointingHand) } else { ph }
}

/// Link chữ xanh 13,5 (gạch chân khi rê chuột).
pub(crate) fn link(ui: &mut egui::Ui, s: &str) -> egui::Response {
    let g = ui.painter().layout_no_wrap(s.into(), rh::chu(13.5), rh::XANH);
    let (r, _) = ui.allocate_exact_size(g.size(), Sense::hover());
    let id = ui.next_auto_id().with(("hang_ds_link", s));
    ui.skip_ahead_auto_ids(1);
    rh::link(ui, r.min, id, s, rh::chu(13.5))
}

/// Link gói trong bề rộng còn lại của ô: chữ dài thì cắt "…" (không tràn đè cột bên), rê chuột xem đủ.
pub(crate) fn link_gon(ui: &mut egui::Ui, s: &str) -> egui::Response {
    let rong = ui.available_width().max(40.0);
    let do_rong = |t: &str| ui.painter().layout_no_wrap(t.into(), rh::chu(13.5), rh::XANH).size().x;
    if do_rong(s) <= rong {
        return link(ui, s);
    }
    let ky: Vec<char> = s.chars().collect();
    let mut n = ky.len();
    while n > 1 && do_rong(&format!("{}…", ky[..n].iter().collect::<String>())) > rong {
        n -= 1;
    }
    let gon = format!("{}…", ky[..n].iter().collect::<String>().trim_end());
    link(ui, &gon).on_hover_text(s)
}

/// Trạng thái: chấm 8 + chữ 13 (`Some(true)` xanh, `Some(false)` đỏ, `None` xám).
pub(crate) fn cham(ui: &mut egui::Ui, s: &str, ok: Option<bool>) -> egui::Response {
    let (dot, mau) = match ok {
        Some(true) => (rh::XANH_LA, CHU_OK),
        Some(false) => (rh::DO, CHU_LOI),
        None => (rh::CHU_MO, rh::CHU_PHU),
    };
    let rong = ui.available_width().max(30.0);
    let g = rh::cat(ui.painter(), s, rh::chu(13.0), mau, rong - 14.0, false);
    let cat = g.size().x >= rong - 15.0;
    let (r, ph) = ui.allocate_exact_size(egui::vec2(14.0 + g.size().x, 20.0), Sense::hover());
    ui.painter().circle_filled(egui::pos2(r.left() + 4.0, r.center().y), 4.0, dot);
    ui.painter().galley(egui::pos2(r.left() + 14.0, r.center().y - g.size().y / 2.0), g, mau);
    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, s));
    if cat { ph.on_hover_text(s) } else { ph }
}

/// Nhãn loại bo tròn cao 22 (chữ `m` trên nền `n`).
pub(crate) fn nhan_loai(ui: &mut egui::Ui, s: &str, m: Color32, n: Color32) {
    let g = ui.painter().layout_no_wrap(s.into(), rh::dam(12.0), m);
    let (r, _) = ui.allocate_exact_size(egui::vec2(g.size().x + 18.0, 22.0), Sense::hover());
    ui.painter().rect_filled(r, 11.0, n);
    ui.painter().galley(egui::pos2(r.left() + 9.0, r.center().y - g.size().y / 2.0), g, m);
}

/// Ô trống viền đứt bo 12, chữ xám giữa.
pub(crate) fn trong(ui: &mut egui::Ui, s: &str) {
    ui.add_space(6.0);
    let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 56.0), Sense::hover());
    rh::vien_dut(ui.painter(), r, 12.0, Stroke::new(1.0, rh::VIEN_DUT), 4.0, 3.0);
    ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, s, rh::chu(13.5), rh::CHU_PHU);
    ui.add_space(6.0);
}

/// Vòng số bước (màu chính, giống cột các bước bên trái).
pub(crate) fn so_buoc(ui: &mut egui::Ui, so: u8) {
    let (r, _) = ui.allocate_exact_size(egui::vec2(24.0, 24.0), Sense::hover());
    ui.painter().circle_filled(r.center(), 12.0, crate::giao_dien::chu_de::nhan(ui.ctx()).chinh);
    ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, so.to_string(), rh::dam(12.5), Color32::WHITE);
}

/// Nền dải tiêu đề thẻ: xanh xám nhạt, tách tiêu đề khỏi nội dung bên dưới.
const NEN_TIEU_DE: Color32 = Color32::from_rgb(0xEB, 0xF1, 0xF9);

/// Dải tiêu đề thẻ: nền `NEN_TIEU_DE` tràn gần sát mép tấm, (vòng số) + `giua` + `phai` sát mép phải.
fn dai_tieu_de(ui: &mut egui::Ui, so: Option<u8>, giua: impl FnOnce(&mut egui::Ui), phai: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .fill(NEN_TIEU_DE)
        .corner_radius(10)
        .outer_margin(egui::Margin { left: -12, right: -12, top: 0, bottom: 0 })
        .inner_margin(egui::Margin { left: 12, right: 12, top: 6, bottom: 6 })
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.set_min_height(32.0);
                ui.spacing_mut().item_spacing.x = 10.0;
                if let Some(s) = so {
                    so_buoc(ui, s);
                }
                giua(ui);
                ui.with_layout(Layout::right_to_left(Align::Center), phai);
            });
        });
    ui.add_space(10.0);
}

/// Tiêu đề thẻ kiểu prototype: (vòng số) + tên 17 + chữ nhỏ xám; `phai` vẽ sát mép phải.
pub(crate) fn tieu_de_the(ui: &mut egui::Ui, so: Option<u8>, ten: &str, nho: &str, phai: impl FnOnce(&mut egui::Ui)) {
    dai_tieu_de(
        ui,
        so,
        |ui| {
            ui.label(egui::RichText::new(ten).font(rh::dam(17.0)).color(rh::CHU));
            if !nho.is_empty() {
                ui.label(egui::RichText::new(nho).font(rh::chu(13.0)).color(rh::CHU_PHU));
            }
        },
        phai,
    );
}

/// Biến vùng `r` vừa vẽ (icon / tên ở dòng bảng) thành chỗ bấm mở sửa: con trỏ tay + gợi ý. `true` = vừa bấm.
pub(crate) fn bam_sua(ui: &mut egui::Ui, r: Rect, id: impl std::hash::Hash + std::fmt::Debug, tip: &str) -> bool {
    let id = ui.make_persistent_id(("hang_ds_bam_sua", id));
    ui.interact(r, id, Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(tip).clicked()
}

/// Như `tieu_de_the` nhưng câu giải thích không hiện sẵn: rê chuột vào tiêu đề mới thấy.
pub(crate) fn tieu_de_the_goi_y(ui: &mut egui::Ui, so: Option<u8>, ten: &str, goi_y: &str, phai: impl FnOnce(&mut egui::Ui)) {
    dai_tieu_de(
        ui,
        so,
        |ui| {
            let r = ui.add(egui::Label::new(egui::RichText::new(ten).font(rh::dam(17.0)).color(rh::CHU)).sense(Sense::hover()));
            r.on_hover_cursor(egui::CursorIcon::Help).on_hover_text(goi_y);
        },
        phai,
    );
}

/// Tấm trắng bo 16 (đệm 18 × 24) — thẻ trong popup nền xám.
pub(crate) fn tam<R>(ui: &mut egui::Ui, than: impl FnOnce(&mut egui::Ui) -> R) -> R {
    egui::Frame::new()
        .fill(Color32::WHITE)
        .corner_radius(16)
        .inner_margin(egui::Margin { left: 24, right: 24, top: 18, bottom: 10 })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 0.0;
            than(ui)
        })
        .inner
}

/// Thẻ chọn bước (icon 36 + "1. Đầu vào" + tóm tắt), rộng `rong`, cao 66; `on`: viền xanh 2.
pub(crate) fn o_chon(ui: &mut egui::Ui, rong: f32, on: bool, icon: &str, tieu: &str, phu: &str) -> egui::Response {
    let (r, ph) = ui.allocate_exact_size(egui::vec2(rong, 66.0), Sense::click());
    ph.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, on, tieu));
    let sac = chu_de::nhan(ui.ctx());
    let p = ui.painter();
    p.rect_filled(r, 16.0, Color32::WHITE);
    if on {
        p.rect_stroke(r, 16.0, Stroke::new(2.0, sac.chinh), StrokeKind::Inside);
    } else if ph.hovered() {
        p.rect_stroke(r, 16.0, Stroke::new(1.0, rh::VIEN_DUT), StrokeKind::Inside);
    }
    let o = Rect::from_min_size(egui::pos2(r.left() + 16.0, r.center().y - 18.0), egui::vec2(36.0, 36.0));
    p.rect_filled(o, 10.0, if on { sac.nhat } else { rh::NEN });
    icon_svg::ve(ui, Rect::from_center_size(o.center(), egui::vec2(18.0, 18.0)), icon, Some(if on { sac.chinh } else { rh::CHU_VUA }));
    let x = o.right() + 12.0;
    let rong_chu = r.right() - 16.0 - x;
    let g = rh::cat(ui.painter(), tieu, rh::dam(14.0), rh::CHU, rong_chu, false);
    ui.painter().galley(egui::pos2(x, r.center().y - 18.0), g, rh::CHU);
    let g = rh::cat(ui.painter(), phu, rh::chu(12.5), rh::CHU_PHU, rong_chu, false);
    ui.painter().galley(egui::pos2(x, r.center().y + 2.0), g, rh::CHU_PHU);
    ph.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Chữ nhóm trong menu thả (11,5 xám hoặc màu loại).
pub(crate) fn menu_nhom(ui: &mut egui::Ui, s: &str, mau: Color32) {
    ui.spacing_mut().item_spacing.y = 0.0;
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.add_space(10.0);
        ui.label(egui::RichText::new(s).font(rh::dam(11.5)).color(mau));
    });
    ui.add_space(2.0);
}

/// Kẻ ngang trong menu.
pub(crate) fn menu_vach(ui: &mut egui::Ui) {
    ui.spacing_mut().item_spacing.y = 0.0;
    let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 9.0), Sense::hover());
    ui.painter().hline(r.x_range(), r.center().y, Stroke::new(1.0, rh::VIEN_NHAT));
}

/// Mục menu cao 32: icon (khoá, màu) + chữ + phụ xám; `da_them`: mờ, ghi "đã thêm" bên phải. `mau_chu`: chữ xanh / đỏ.
pub(crate) fn menu_muc(ui: &mut egui::Ui, icon: Option<(&str, Color32)>, s: &str, phu: &str, da_them: bool, mau_chu: Option<Color32>) -> bool {
    ui.spacing_mut().item_spacing.y = 0.0;
    let rong = ui.available_width().max(300.0);
    let (r, ph) = ui.allocate_exact_size(egui::vec2(rong, 32.0), if da_them { Sense::hover() } else { Sense::click() });
    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::MenuItem, !da_them, s));
    let p = ui.painter();
    if !da_them && ph.hovered() {
        p.rect_filled(r, 8.0, rh::NEN);
    }
    let mau = if da_them { rh::CHU_MO } else { mau_chu.unwrap_or(rh::CHU) };
    let mut x = r.left() + 10.0;
    if let Some((k, m)) = icon {
        icon_svg::ve(ui, Rect::from_min_size(egui::pos2(x, r.center().y - 8.0), egui::vec2(16.0, 16.0)), k, Some(if da_them { rh::CHU_MO } else { m }));
        x += 26.0;
    }
    let g: Arc<egui::Galley> = ui.painter().layout_no_wrap(s.into(), rh::chu(13.5), mau);
    let w = g.size().x;
    ui.painter().galley(egui::pos2(x, r.center().y - g.size().y / 2.0), g, mau);
    if !phu.is_empty() {
        let con = r.right() - 10.0 - (x + w + 6.0) - if da_them { 60.0 } else { 0.0 };
        let g = rh::cat(ui.painter(), &format!("· {phu}"), rh::chu(12.0), rh::CHU_PHU, con.max(10.0), false);
        ui.painter().galley(egui::pos2(x + w + 6.0, r.center().y - g.size().y / 2.0), g, rh::CHU_PHU);
    }
    if da_them {
        ui.painter().text(egui::pos2(r.right() - 10.0, r.center().y), egui::Align2::RIGHT_CENTER, "đã thêm", rh::chu(12.0), rh::CHU_MO);
    }
    let bam = ph.clicked();
    if bam {
        ui.close();
    }
    bam
}

/// Ô nhập kiểu prototype (cao 34, chữ 13,5).
pub(crate) fn o_nhap(s: &mut String) -> egui::TextEdit<'_> {
    egui::TextEdit::singleline(s).font(rh::chu(13.5)).margin(egui::Margin::symmetric(10, 7)).vertical_align(Align::Center)
}

/// Ô chỉ đọc cùng kiểu `o_nhap`: hiện đủ chữ canh trái, chọn và chép được nhưng không sửa.
pub(crate) fn o_nhap_chi_doc<'t>(s: &'t mut &str) -> egui::TextEdit<'t> {
    egui::TextEdit::singleline(s).font(rh::chu(13.5)).margin(egui::Margin::symmetric(10, 7)).vertical_align(Align::Center)
}

/// Ô số căn phải rộng `rong`.
pub(crate) fn o_so(ui: &mut egui::Ui, v: &mut u32, (a, b): (u32, u32), rong: f32, ten: &str) -> egui::Response {
    let r = ui.add_sized(egui::vec2(rong, 32.0), egui::DragValue::new(v).range(a..=b).speed(1.0));
    dat_ten(&r, ten);
    r
}

/// Gắn tên trợ năng cho ô số (DragValue không có nhãn đi kèm).
pub(crate) fn dat_ten(r: &egui::Response, ten: &str) {
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::SpinButton, r.enabled(), ten));
}

/// Ô chữ hai tầng thường (13 xám đậm + 12 xám), cắt "…".
pub(crate) fn cot_chu(ui: &mut egui::Ui, chinh: &str, phu: &str, tat: bool) -> egui::Response {
    let rong = ui.available_width().max(30.0);
    let (r, ph) = ui.allocate_exact_size(egui::vec2(rong, if phu.is_empty() { 20.0 } else { 36.0 }), Sense::hover());
    let (m1, m2) = if tat { (rh::CHU_MO, rh::CHU_MO) } else { (rh::CHU_VUA, rh::CHU_PHU) };
    let g = rh::cat(ui.painter(), chinh, rh::chu(13.0), m1, rong, false);
    ui.painter().galley(r.min, g, m1);
    if !phu.is_empty() {
        let g = rh::cat(ui.painter(), phu, rh::chu(12.0), m2, rong, false);
        ui.painter().galley(egui::pos2(r.left(), r.top() + 19.0), g, m2);
    }
    if phu.is_empty() { ph.on_hover_text(chinh) } else { ph.on_hover_text(format!("{chinh}\n{phu}")) }
}

/// Nút lọc bo tròn cao 28 (icon 14 + chữ); `on`: viền / chữ màu `m` trên nền `n`.
pub(crate) fn chip(ui: &mut egui::Ui, s: &str, icon: Option<&str>, on: bool, m: Color32, n: Color32) -> egui::Response {
    let g = ui.painter().layout_no_wrap(s.into(), rh::chu(13.0), rh::CHU);
    let rong = 24.0 + g.size().x + icon.map_or(0.0, |_| 20.0);
    let (r, ph) = ui.allocate_exact_size(egui::vec2(rong, 28.0), Sense::click());
    ph.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, s));
    let (nen, vien, mau) = if on { (n, m, m) } else if ph.hovered() { (rh::NEN, rh::VIEN, rh::CHU) } else { (Color32::WHITE, rh::VIEN, rh::CHU) };
    ui.painter().rect(r, 14.0, nen, Stroke::new(1.0, vien), StrokeKind::Inside);
    let mut x = r.left() + 12.0;
    if let Some(k) = icon {
        icon_svg::ve(ui, Rect::from_min_size(egui::pos2(x, r.center().y - 7.0), egui::vec2(14.0, 14.0)), k, Some(if on { m } else { rh::CHU_VUA }));
        x += 20.0;
    }
    let g = ui.painter().layout_no_wrap(s.into(), rh::chu(13.0), mau);
    ui.painter().galley(egui::pos2(x, r.center().y - g.size().y / 2.0), g, mau);
    ph.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Kiểu ô nhập / ô số của prototype trong `ui`: nền trắng, viền #c7c7c7 bo 6, rê chuột viền xanh, đang gõ viền xanh 2.
pub(crate) fn kieu_o(ui: &mut egui::Ui) {
    let xanh = chu_de::nhan(ui.ctx()).chinh;
    let v = ui.visuals_mut();
    v.extreme_bg_color = Color32::WHITE;
    v.text_edit_bg_color = Some(Color32::WHITE);
    let vien = Color32::from_rgb(0xc7, 0xc7, 0xc7);
    for (w, net) in [(&mut v.widgets.inactive, Stroke::new(1.0, vien)), (&mut v.widgets.hovered, Stroke::new(1.0, xanh)), (&mut v.widgets.active, Stroke::new(2.0, xanh))] {
        w.bg_fill = Color32::WHITE;
        w.weak_bg_fill = Color32::WHITE;
        w.bg_stroke = net;
        w.corner_radius = egui::CornerRadius::same(6);
        w.fg_stroke.color = rh::CHU;
        w.expansion = 0.0;
    }
    v.selection.stroke = Stroke::new(2.0, xanh);
}

/// Menu thả từ `nut` theo prototype: tấm trắng bo 12, viền #e0e0e0, bóng mờ, đệm 6.
pub(crate) fn menu(nut: &egui::Response, rong: f32) -> egui::Popup<'_> {
    let khung = egui::Frame::new()
        .fill(Color32::WHITE)
        .stroke(Stroke::new(1.0, rh::VIEN_NHAT))
        .corner_radius(12)
        .inner_margin(6)
        .shadow(egui::Shadow { offset: [0, 8], blur: 24, spread: 0, color: Color32::from_black_alpha(41) });
    egui::Popup::menu(nut).width(rong).frame(khung).align(egui::RectAlign::BOTTOM_END)
}
