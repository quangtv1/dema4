//! Widget dùng chung của màn Xóa ghim — vẽ đúng kiểu prototype: nút thường / nút link / nút biểu tượng + chữ,
//! ô đường dẫn chỉ đọc có ⊗ hoặc nhãn, thanh trượt rãnh mảnh + nút tròn, ô số kiểu DragValue, tooltip hiện ngay,
//! thông báo nhanh (toast).

use crate::giao_dien::chu_de::{HO_FONT_XG, HO_FONT_XG_DAM};
use eframe::egui::{self, Color32, CornerRadius, FontId, Rect, Response, Sense, Stroke, StrokeKind, Ui};

use super::bieu_tuong;
use super::thiet_ke as tk;

pub fn font(co: f32) -> FontId {
    FontId::new(co, egui::FontFamily::Name(HO_FONT_XG.into()))
}
pub fn font_dam(co: f32) -> FontId {
    FontId::new(co, egui::FontFamily::Name(HO_FONT_XG_DAM.into()))
}

/// Áp kiểu chữ + màu nút của màn cho `ui` (con của nó thừa hưởng).
pub fn ap_kieu(ui: &mut Ui) {
    let s = ui.style_mut();
    use egui::TextStyle;
    s.text_styles.insert(TextStyle::Body, font(tk::CHU_CO));
    s.text_styles.insert(TextStyle::Button, font(tk::CHU_CO));
    s.text_styles.insert(TextStyle::Small, font(tk::CHU_NHO));
    let v = &mut s.visuals;
    v.selection.bg_fill = tk::XANH;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, tk::VIEN);
    v.widgets.inactive.weak_bg_fill = tk::NEN_NUT;
    v.widgets.hovered.weak_bg_fill = tk::NEN_NUT_HOVER;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, tk::VIEN);
    v.widgets.active.bg_stroke = Stroke::new(1.0, tk::VIEN);
    for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open, &mut v.widgets.noninteractive] {
        w.corner_radius = CornerRadius::same(3);
    }
    v.widgets.inactive.fg_stroke.color = tk::CHU;
    v.widgets.noninteractive.fg_stroke.color = tk::CHU;
}

/// Nút chỉ có biểu tượng (`.ibtn`), cỡ `rong × cao`; `dang` = đang bật (nền xanh nhạt).
#[allow(clippy::too_many_arguments)]
pub fn nut_bt(ui: &mut Ui, bt: &str, kich: (f32, f32), rong: f32, cao: f32, duoc: bool, dang: bool, ten: &str) -> Response {
    let (o, ph) = ui.allocate_exact_size(egui::vec2(rong, cao), if duoc { Sense::click() } else { Sense::hover() });
    if ui.is_rect_visible(o) {
        let p = ui.painter();
        let (nen, vien) = if dang { (tk::NEN_NUT_VUA_DANG, tk::VIEN_NUT_VUA_DANG) } else if duoc && ph.hovered() { (tk::NEN_NUT_HOVER, tk::VIEN) } else { (tk::NEN_NUT, tk::VIEN) };
        p.rect(o, 3.0, nen, Stroke::new(1.0, vien), StrokeKind::Inside);
        let mo = if duoc { 1.0 } else { 0.45 };
        bieu_tuong::anh(bt, kich.0, kich.1).tint(Color32::WHITE.gamma_multiply(mo)).paint_at(ui, Rect::from_center_size(o.center(), egui::vec2(kich.0, kich.1)));
    }
    ph.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, duoc, dang, ten));
    ph
}

/// Hướng mũi tên của nút mở / thu.
#[derive(Clone, Copy)]
pub enum Huong {
    Len,
    Xuong,
    Trai,
    Phai,
}

/// Nút mở / thu: chỉ mũi tên mảnh kiểu Evil Icons (⌄ ›), không viền, không nền; rê chuột thì mũi tên đổi xanh.
pub fn nut_mui_ten(ui: &mut Ui, huong: Huong, rong: f32, cao: f32, ten: &str) -> Response {
    let (o, ph) = ui.allocate_exact_size(egui::vec2(rong, cao), Sense::click());
    ve_mui_ten(ui.painter(), o.center(), huong, if ph.hovered() { tk::XANH } else { Color32::from_rgb(0x37, 0x41, 0x51) });
    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, ten));
    ph.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Mũi tên mảnh rộng 8 × cao 4 (hoặc 4 × 8 khi trái / phải), nét 1,1 — vẽ quanh tâm `c`.
pub fn ve_mui_ten(p: &egui::Painter, c: egui::Pos2, huong: Huong, mau: Color32) {
    let (a, b) = (4.0, 2.0);
    let diem = match huong {
        Huong::Xuong => [c + egui::vec2(-a, -b), c + egui::vec2(0.0, b), c + egui::vec2(a, -b)],
        Huong::Len => [c + egui::vec2(-a, b), c + egui::vec2(0.0, -b), c + egui::vec2(a, b)],
        Huong::Phai => [c + egui::vec2(-b, -a), c + egui::vec2(b, 0.0), c + egui::vec2(-b, a)],
        Huong::Trai => [c + egui::vec2(b, -a), c + egui::vec2(-b, 0.0), c + egui::vec2(b, a)],
    };
    p.add(egui::Shape::line(diem.to_vec(), Stroke::new(1.1, mau)));
}

/// Như `o_so`, chữ số canh theo `canh` (ô số trang ở thanh đáy canh giữa).
#[allow(clippy::too_many_arguments)]
pub fn o_so_canh(ui: &mut Ui, gia_tri: &mut f32, min: f32, max: f32, don_vi: &str, duoc: bool, ten: &str, canh: egui::Align2) -> bool {
    o_so_chung(ui, gia_tri, (min, max), don_vi, duoc, ten, canh, false)
}

/// Ô số 1 chữ số thập phân (gõ "1,5" hoặc "1.5"), bề rộng `rong` — ô Nghiêng (độ). Trả `true` khi đổi.
pub fn o_so_thap_phan(ui: &mut Ui, gia_tri: &mut f32, (min, max): (f32, f32), rong: f32, don_vi: &str, duoc: bool, ten: &str) -> bool {
    ui.allocate_ui(egui::vec2(rong, 24.0), |ui| o_so_chung(ui, gia_tri, (min, max), don_vi, duoc, ten, egui::Align2::RIGHT_CENTER, true)).inner
}

#[allow(clippy::too_many_arguments)]
fn o_so_chung(ui: &mut Ui, gia_tri: &mut f32, (min, max): (f32, f32), don_vi: &str, duoc: bool, ten: &str, canh: egui::Align2, thap_phan: bool) -> bool {
    // Ô nhập kiểu prototype: 58 × 24, số canh phải, đơn vị xám nhỏ; nhận số khi Enter / rời ô (kẹp trong min..max)
    let (o, _) = ui.allocate_exact_size(egui::vec2(if thap_phan { ui.available_width() } else { 58.0 }, 24.0), Sense::hover());
    let id = ui.make_persistent_id(("xg_o_so", ten));
    let dang_go = ui.memory(|m| m.has_focus(id));
    let hien = if thap_phan { format!("{:.1}", gia_tri).replace('.', ",") } else { format!("{}", gia_tri.round() as i64) };
    let mut chu = if dang_go { ui.data(|d| d.get_temp::<String>(id)).unwrap_or_default() } else { hien };
    let nen = if duoc { Color32::from_rgb(0xF8, 0xF9, 0xFA) } else { Color32::from_rgb(0xF3, 0xF4, 0xF6) };
    let vien = if dang_go { tk::XANH_THANH } else { Color32::from_rgb(0xD0, 0xD4, 0xD9) };
    ui.painter().rect(o, 4.0, nen, Stroke::new(1.0, vien), StrokeKind::Inside);
    let rong_dv = if don_vi.trim().is_empty() { 0.0 } else { ui.painter().layout_no_wrap(don_vi.trim().to_string(), font(11.0), tk::CHU_PHU).size().x + 3.0 };
    let o_chu = Rect::from_min_max(o.min + egui::vec2(4.0, 0.0), egui::pos2(o.right() - 7.0 - rong_dv, o.bottom()));
    let mut con = ui.new_child(egui::UiBuilder::new().max_rect(o_chu));
    let r = con.add_enabled(
        duoc,
        egui::TextEdit::singleline(&mut chu).id(id).frame(egui::Frame::NONE).font(font(tk::CHU_CO)).text_color(if duoc { tk::CHU } else { tk::CHU_MO }).align(canh).desired_width(o_chu.width()).min_size(o_chu.size()),
    );
    if rong_dv > 0.0 {
        ui.painter().text(egui::pos2(o.right() - 7.0, o.center().y + 0.5), egui::Align2::RIGHT_CENTER, don_vi.trim(), font(11.0), if duoc { tk::CHU_PHU } else { tk::CHU_MO });
    }
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::SpinButton, duoc, ten));
    let mut doi = false;
    if r.has_focus() {
        ui.data_mut(|d| d.insert_temp(id, chu.clone()));
    }
    if r.lost_focus() {
        if let Ok(v) = chu.trim().replace(',', ".").parse::<f32>() {
            let v = if thap_phan { (v * 10.0).round() / 10.0 } else { v.round() }.clamp(min, max);
            if (v - *gia_tri).abs() >= if thap_phan { 0.05 } else { 1.0 } {
                *gia_tri = v;
                doi = true;
            }
        }
        ui.data_mut(|d| d.remove::<String>(id));
    }
    doi
}

/// Ô tick kiểu trình duyệt: hộp 14 px bo 2,5 — bật = nền xanh + dấu tích trắng, tắt = nền trắng viền xám.
pub fn tick(ui: &mut Ui, gia_tri: &mut bool, chu: impl Into<egui::WidgetText>) -> Response {
    let chu: egui::WidgetText = chu.into();
    let ten = chu.text().to_string();
    let g = (!ten.is_empty()).then(|| chu.into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, egui::TextStyle::Body));
    let rong = 14.0 + g.as_ref().map_or(0.0, |g| 6.0 + g.size().x);
    let (o, mut ph) = ui.allocate_exact_size(egui::vec2(rong, 20.0), Sense::click());
    if ph.clicked() {
        *gia_tri = !*gia_tri;
        ph.mark_changed();
    }
    let duoc = ui.is_enabled();
    let bat = *gia_tri;
    ph.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, duoc, bat, ten.clone()));
    let p = ui.painter();
    let hop = Rect::from_center_size(egui::pos2(o.left() + 7.0, o.center().y), egui::vec2(14.0, 14.0));
    if bat {
        p.rect_filled(hop, 2.5, if duoc { tk::XANH } else { tk::XANH_NUT_MO });
        let c = hop.center();
        let net = Stroke::new(1.8, Color32::WHITE);
        p.line_segment([c + egui::vec2(-3.6, 0.2), c + egui::vec2(-1.0, 2.8)], net);
        p.line_segment([c + egui::vec2(-1.0, 2.8), c + egui::vec2(3.8, -2.6)], net);
    } else {
        let vien = if !duoc { Color32::from_rgb(0xC9, 0xCC, 0xD1) } else if ph.hovered() { tk::XANH } else { Color32::from_rgb(0x76, 0x76, 0x76) };
        p.rect(hop, 2.5, if duoc { Color32::WHITE } else { Color32::from_rgb(0xF3, 0xF4, 0xF6) }, Stroke::new(1.0, vien), StrokeKind::Inside);
    }
    if let Some(g) = g {
        let mau = if duoc { tk::CHU } else { tk::CHU_MO };
        p.galley(egui::pos2(o.left() + 20.0, o.center().y - g.size().y / 2.0), g, mau);
    }
    ph
}

/// Nút tròn (radio) thêm huy hiệu số (ô xanh nhỏ sau chữ, vd. số trang của "Trang chọn"); `None` = không có.
/// `co_cham = false` (thanh công cụ gọn): bỏ chấm tròn, mục đang chọn tô nền xanh nhạt. `rong_min` = bề rộng tối thiểu
/// của nút (để các cột nút chọn thẳng hàng).
pub fn tron_huy_hieu(ui: &mut Ui, chon: bool, chu: impl Into<egui::WidgetText>, huy_hieu: Option<usize>, co_cham: bool, rong_min: f32) -> Response {
    let chu: egui::WidgetText = chu.into();
    let ten = chu.text().to_string();
    let g = chu.into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, egui::TextStyle::Body);
    let g_huy = huy_hieu.map(|n| ui.painter().layout_no_wrap(n.to_string(), font_dam(10.5), Color32::WHITE));
    let rong_huy = g_huy.as_ref().map_or(0.0, |h| 4.0 + h.size().x + 8.0);
    let le = if co_cham { 20.0 } else { 6.0 };
    let rong = (le + g.size().x + rong_huy + if co_cham { 0.0 } else { 6.0 }).max(rong_min);
    let (o, ph) = ui.allocate_exact_size(egui::vec2(rong, 21.0), Sense::click());
    let duoc = ui.is_enabled();
    ph.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, duoc, chon, ten.clone()));
    let p = ui.painter();
    let c = egui::pos2(o.left() + 7.0, o.center().y);
    if !co_cham {
        if chon {
            p.rect(o, 4.0, tk::NEN_NUT_VUA_DANG, Stroke::new(1.0, tk::VIEN_NUT_VUA_DANG), StrokeKind::Inside);
        } else if duoc && ph.hovered() {
            p.rect_filled(o, 4.0, tk::NEN_NUT_HOVER);
        }
    } else if chon {
        p.circle_filled(c, 7.0, if duoc { tk::XANH } else { tk::XANH_NUT_MO });
        p.circle_filled(c, 5.0, Color32::WHITE);
        p.circle_filled(c, 3.3, if duoc { tk::XANH } else { tk::XANH_NUT_MO });
    } else {
        let vien = if ph.hovered() && duoc { tk::XANH } else { Color32::from_rgb(0x76, 0x76, 0x76) };
        p.circle(c, 6.5, Color32::WHITE, Stroke::new(1.0, vien));
    }
    let x_huy = o.left() + le + g.size().x + 4.0;
    p.galley(egui::pos2(o.left() + le, o.center().y - g.size().y / 2.0), g, if duoc { tk::CHU } else { tk::CHU_MO });
    if let Some(h) = g_huy {
        let r = Rect::from_min_size(egui::pos2(x_huy, o.center().y - 7.5), egui::vec2(h.size().x + 8.0, 15.0));
        p.rect_filled(r, 7.5, if duoc { tk::XANH } else { tk::XANH_NUT_MO });
        p.galley(r.center() - h.size() / 2.0, h, Color32::WHITE);
    }
    ph
}

/// Kết quả thao tác trên thanh nghiêng.
#[derive(Default)]
pub struct KetQuaThanh {
    /// Góc mới (đơn vị 0,1°) khi kéo / bấm.
    pub moi: Option<i16>,
    /// Vừa bắt đầu kéo (ghi 1 bước hoàn tác cho cả lượt kéo).
    pub bat_dau: bool,
    /// Bấm đúp = về 0.
    pub bam_dup: bool,
}

/// Thanh nghiêng ±45° phi tuyến (`goc_tu_thanh`: mịn gần 0, tới ±45° ở hai đầu), rãnh có vạch ±5°, ±15°, ±45°.
/// `goc` đơn vị 0,1°; kéo theo bước 0,1° (giữ Shift: 1°, Alt: 5°).
pub fn thanh_nghieng(ui: &mut Ui, goc: i16, rong: f32, duoc: bool) -> KetQuaThanh {
    use crate::chuc_nang::xoa_ghim::loi::thao_tac::{goc_tu_thanh, thanh_tu_goc, NGHIENG_TOI_DA};
    let (o, ph) = ui.allocate_exact_size(egui::vec2(rong, 20.0), if duoc { Sense::click_and_drag() } else { Sense::hover() });
    let (x0, x1) = (o.left() + 7.0, o.right() - 7.0);
    let ket_qua = KetQuaThanh { moi: None, bat_dau: ph.drag_started() || ph.clicked(), bam_dup: ph.double_clicked() };
    let mut ket_qua = ket_qua;
    if duoc && !ket_qua.bam_dup && (ph.dragged() || ph.clicked()) {
        if let Some(q) = ph.interact_pointer_pos() {
            let t = (((q.x - x0) / (x1 - x0)) * 2.0 - 1.0).clamp(-1.0, 1.0) as f64;
            let (shift, alt) = ui.input(|i| (i.modifiers.shift, i.modifiers.alt));
            let buoc = if alt { 5.0 } else if shift { 1.0 } else { 0.1 };
            let g = ((goc_tu_thanh(t) / buoc).round() * buoc * 10.0).round() as i16;
            let g = g.clamp(-NGHIENG_TOI_DA, NGHIENG_TOI_DA);
            if g != goc {
                ket_qua.moi = Some(g);
            }
        }
    }
    if ui.is_rect_visible(o) {
        let p = ui.painter();
        let cy = o.center().y;
        let vi_tri = |g: f64| x0 + ((thanh_tu_goc(g) as f32 + 1.0) / 2.0) * (x1 - x0);
        let ray = Rect::from_min_max(egui::pos2(x0 - 2.0, cy - 2.0), egui::pos2(x1 + 2.0, cy + 2.0));
        p.rect_filled(ray, 2.0, if duoc { Color32::from_rgb(0xDF, 0xE3, 0xE8) } else { Color32::from_rgb(0xEC, 0xEE, 0xF1) });
        for g in [-45.0, -15.0, -5.0, 5.0, 15.0, 45.0] {
            let x = vi_tri(g);
            p.vline(x, (cy - 5.0)..=(cy + 5.0), Stroke::new(1.0, Color32::from_rgb(0xB3, 0xB7, 0xBD)));
        }
        let g_do = goc as f64 / 10.0;
        let cx = vi_tri(g_do);
        let giua = vi_tri(0.0);
        if duoc {
            p.rect_filled(Rect::from_min_max(egui::pos2(cx.min(giua), ray.min.y), egui::pos2(cx.max(giua), ray.max.y)), 2.0, tk::XANH_THANH);
        }
        let to = ui.ctx().animate_bool_with_time(ph.id.with("to"), duoc && (ph.hovered() || ph.dragged()), 0.08);
        let r = 7.0 * (1.0 + 0.15 * to);
        let c = egui::pos2(cx, cy);
        if duoc {
            p.circle_filled(c + egui::vec2(0.0, 1.0), r + 0.5, Color32::from_black_alpha(50));
        }
        p.circle(c, r - 1.0, Color32::WHITE, Stroke::new(2.0, if duoc { tk::XANH_THANH } else { Color32::from_rgb(0xC4, 0xC8, 0xCE) }));
    }
    ph.widget_info(|| egui::WidgetInfo::slider(duoc, goc as f64 / 10.0, "Nghiêng"));
    ket_qua
}

/// Mũi tên ⌄ mảnh cho ô chọn (như `<select>` của trình duyệt) — dùng `.icon(widget::mui_ten)`.
pub fn mui_ten(ui: &Ui, r: Rect, _: &egui::style::WidgetVisuals, _: bool) {
    let c = r.center();
    let mau = if ui.is_enabled() { Color32::from_rgb(0x44, 0x44, 0x44) } else { tk::CHU_MO };
    ui.painter().add(egui::Shape::line(vec![c + egui::vec2(-4.0, -2.0), c + egui::vec2(0.0, 2.0), c + egui::vec2(4.0, -2.0)], Stroke::new(1.4, mau)));
}

/// Tooltip hiện **ngay** dưới widget khi rê chuột (kể cả widget mờ) — nền tối, chữ trắng 11,5.
pub fn tooltip_ngay(ui: &Ui, ph: &Response, chu: &str) {
    if !ph.contains_pointer() {
        return;
    }
    egui::Area::new(ph.id.with("tooltip_ngay")).order(egui::Order::Tooltip).fixed_pos(ph.rect.left_bottom() + egui::vec2(0.0, 6.0)).interactable(false).show(ui.ctx(), |ui| {
        egui::Frame::new().fill(tk::NEN_TOOLTIP).corner_radius(4).inner_margin(egui::Margin::symmetric(8, 3)).show(ui, |ui| {
            ui.label(egui::RichText::new(chu).font(font(tk::CHU_NHO)).color(Color32::WHITE));
        });
    });
}

/// Thông báo nhanh đáy giữa màn (2,4 s).
pub fn toast(ctx: &egui::Context, chu: &str) {
    let man = ctx.content_rect();
    egui::Area::new(egui::Id::unique("xg_toast")).order(egui::Order::Foreground).pivot(egui::Align2::CENTER_BOTTOM).fixed_pos(egui::pos2(man.center().x, man.bottom() - 56.0)).interactable(false).show(ctx, |ui| {
        egui::Frame::new().fill(tk::NEN_TOOLTIP).corner_radius(6).inner_margin(egui::Margin::symmetric(14, 7)).show(ui, |ui| {
            ui.label(egui::RichText::new(chu).font(font(tk::CHU_CO)).color(Color32::WHITE));
        });
    });
}

/// Vạch dọc cao `cao` (giữa các khối thanh công cụ).
pub fn vach_doc(ui: &mut Ui, cao: f32) {
    let (o, _) = ui.allocate_exact_size(egui::vec2(1.0, cao), Sense::hover());
    ui.painter().vline(o.center().x, o.y_range(), Stroke::new(1.0, tk::VIEN_NHAT));
}

/// Ô tick + chữ (bấm cả chữ); `ghi_chu` = tooltip. Trả `true` khi đổi.
pub fn o_tick(ui: &mut Ui, gia_tri: &mut bool, chu: &str, duoc: bool, ghi_chu: &str) -> bool {
    let r = ui.add_enabled_ui(duoc, |ui| tick(ui, gia_tri, egui::RichText::new(chu).font(font(tk::CHU_CO)))).inner;
    let doi = r.changed();
    if !ghi_chu.is_empty() {
        r.on_hover_text(ghi_chu);
    }
    doi
}
