//! Widget dùng chung của màn Xóa ghim — vẽ đúng kiểu prototype: nút thường / nút link / nút biểu tượng + chữ,
//! ô đường dẫn chỉ đọc có ⊗ hoặc nhãn, thanh trượt rãnh mảnh + nút tròn, ô số kiểu DragValue, tooltip hiện ngay,
//! thông báo nhanh (toast).

use eframe::egui::{self, Color32, CornerRadius, FontId, Rect, Response, Sense, Stroke, StrokeKind, Ui};

use super::icon_svg;
use super::thiet_ke as tk;

pub fn font(co: f32) -> FontId {
    FontId::new(co, super::phong::ho(co, false))
}
pub fn font_dam(co: f32) -> FontId {
    FontId::new(co, super::phong::ho(co, true))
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

/// Nút chỉ có biểu tượng (`.ibtn`), cỡ `rong × cao`, icon `bt` (khoá `icon_svg`, màu gốc) cỡ `kich`; `dang` = đang bật
/// (nền xanh nhạt); không bấm được: mờ cả nút α .45 (`.ibtn:disabled{opacity:.45}`).
#[allow(clippy::too_many_arguments)]
pub fn nut_bt(ui: &mut Ui, bt: &str, kich: (f32, f32), rong: f32, cao: f32, duoc: bool, dang: bool, ten: &str) -> Response {
    let (o, ph) = ui.allocate_exact_size(egui::vec2(rong, cao), if duoc { Sense::click() } else { Sense::hover() });
    if ui.is_rect_visible(o) {
        let mo = if duoc { 1.0 } else { 0.45 };
        let (nen, vien) = if dang { (tk::NEN_NUT_VUA_DANG, tk::VIEN_NUT_VUA_DANG) } else if duoc && ph.hovered() { (tk::NEN_NUT_HOVER, tk::VIEN) } else { (tk::NEN_NUT, tk::VIEN) };
        ui.painter().rect(o, 3.0, nen.gamma_multiply(mo), Stroke::new(1.0, vien.gamma_multiply(mo)), StrokeKind::Inside);
        icon_svg::anh(ui.ctx(), bt, None, egui::vec2(kich.0, kich.1)).tint(Color32::WHITE.gamma_multiply(mo)).paint_at(ui, Rect::from_center_size(o.center(), egui::vec2(kich.0, kich.1)));
    }
    ph.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, duoc, dang, ten));
    ph
}

/// Nút biểu tượng nền trong (`.ibtn` viền / nền `transparent`): ô `rong × cao`, icon `bt` (khoá `icon_svg`, màu gốc) cỡ
/// `kich` giữa ô, `lat` = xoay 180° (prototype `transform:rotate(180deg)`).
pub fn nut_icon(ui: &mut Ui, bt: &str, kich: f32, (rong, cao): (f32, f32), lat: bool, ten: &str) -> Response {
    let (o, ph) = ui.allocate_exact_size(egui::vec2(rong, cao), Sense::click());
    if ui.is_rect_visible(o) {
        let anh = icon_svg::anh(ui.ctx(), bt, None, egui::vec2(kich, kich));
        let anh = if lat { anh.rotate(std::f32::consts::PI, egui::vec2(0.5, 0.5)) } else { anh };
        anh.paint_at(ui, Rect::from_center_size(o.center(), egui::vec2(kich, kich)));
    }
    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, ten));
    ph
}

/// Kiểu menu thả `.drop` của màn: nền trắng, viền `#d5d8dc` bo 4, bóng 0 6 18 α .16, đệm dọc 4, mục sát nhau.
pub fn kieu_drop(s: &mut egui::Style) {
    egui::containers::menu::menu_style(s);
    s.spacing.menu_margin = egui::Margin { left: 0, right: 0, top: 4, bottom: 4 };
    s.spacing.item_spacing = egui::vec2(0.0, 0.0);
    s.visuals.menu_corner_radius = CornerRadius::same(4);
    s.visuals.popup_shadow = egui::Shadow { offset: [0, 6], blur: 18, spread: 0, color: Color32::from_black_alpha(41) };
    s.visuals.window_stroke = Stroke::new(1.0, tk::VIEN_MENU);
    s.visuals.window_fill = Color32::WHITE;
}

/// Mục menu thả `.dit`: đệm 6 14, chữ 12,5 `#1f2328` (rê nền `#eef3fb`), rộng ít nhất `rong_min` (hoặc hết bề rộng menu).
pub fn dong_drop(ui: &mut Ui, chu: &str, rong_min: f32) -> Response {
    let g = ui.painter().layout_no_wrap(chu.to_owned(), font(tk::CHU_CO), tk::CHU);
    let can = (14.0 + g.size().x + 14.0).max(rong_min);
    let rong = if ui.is_sizing_pass() { can } else { can.max(ui.available_width()) };
    let (o, ph) = ui.allocate_exact_size(egui::vec2(rong, 12.0 + g.size().y), Sense::click());
    if ph.hovered() {
        ui.painter().rect_filled(o, 0.0, tk::NEN_MENU_RE);
    }
    ui.painter().galley(egui::pos2(o.left() + 14.0, o.top() + 6.0), g, tk::CHU);
    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::MenuItem, true, chu));
    ph
}

/// Vạch ngăn menu thả `.dsep`: 1 px `#eceef1`, lề trên dưới 4.
pub fn vach_drop(ui: &mut Ui) {
    let rong = if ui.is_sizing_pass() { 0.0 } else { ui.available_width() };
    let (o, _) = ui.allocate_exact_size(egui::vec2(rong, 9.0), Sense::hover());
    ui.painter().rect_filled(Rect::from_min_size(egui::pos2(o.left(), o.top() + 4.0), egui::vec2(o.width(), 1.0)), 0.0, tk::VACH_MENU);
}

/// Ô số Nghiêng `.so` trong khung `o` (44 × 24): nền trắng, viền `#c9ccd1` bo 4, chữ 12,5 canh giữa "0,0°" (dấu ° liền
/// số, "+" khi dương, "−" khi âm); đang gõ: viền xanh, nền xanh nhạt. Gõ "1,5" / "1.5" / "-2" (có hay không "°"), nhận
/// khi Enter / rời ô. Trả `true` khi đổi.
pub fn o_so_nghieng(ui: &mut Ui, o: Rect, gia_tri: &mut f32, ten: &str) -> bool {
    let id = ui.make_persistent_id(("xg_o_so", ten));
    let dang_go = ui.memory(|m| m.has_focus(id));
    // Như prototype: dấu "+" khi dương, "−" (U+2212) khi âm
    let dau = if *gia_tri > 0.0 { "+" } else if *gia_tri < 0.0 { "−" } else { "" };
    let hien = format!("{dau}{:.1}°", gia_tri.abs()).replace('.', ",");
    let mut chu = if dang_go { ui.data(|d| d.get_temp::<String>(id)).unwrap_or(hien) } else { hien };
    let (nen, vien) = if dang_go { (tk::NEN_XANH_NHAT, tk::XANH_THANH) } else { (Color32::WHITE, tk::VIEN) };
    ui.painter().rect(o, 4.0, nen, Stroke::new(1.0, vien), StrokeKind::Inside);
    let o_chu = o.shrink2(egui::vec2(2.0, 0.0));
    let mut con = ui.new_child(egui::UiBuilder::new().max_rect(o_chu));
    let r = con.add(egui::TextEdit::singleline(&mut chu).id(id).frame(egui::Frame::NONE).margin(egui::Margin::ZERO).font(font(tk::CHU_CO)).text_color(tk::CHU).align(egui::Align2::CENTER_CENTER).desired_width(o_chu.width()).min_size(o_chu.size()));
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::SpinButton, true, ten));
    let mut doi = false;
    if r.has_focus() {
        ui.data_mut(|d| d.insert_temp(id, chu.clone()));
    }
    if r.lost_focus() {
        if let Ok(v) = chu.trim().trim_end_matches('°').trim().replace(',', ".").replace('−', "-").trim_start_matches('+').parse::<f32>() {
            let v = ((v * 10.0).round() / 10.0).clamp(-45.0, 45.0);
            if (v - *gia_tri).abs() >= 0.05 {
                *gia_tri = v;
                doi = true;
            }
        }
        ui.data_mut(|d| d.remove::<String>(id));
    }
    doi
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
    // Ô 13 × 13 bo 2 như checkbox Chrome (macOS), dấu tích nét ~1,9 trắng
    let rong = 13.0 + g.as_ref().map_or(0.0, |g| 6.0 + g.size().x);
    let (o, mut ph) = ui.allocate_exact_size(egui::vec2(rong, 20.0), Sense::click());
    if ph.clicked() {
        *gia_tri = !*gia_tri;
        ph.mark_changed();
    }
    let duoc = ui.is_enabled();
    let bat = *gia_tri;
    ph.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, duoc, bat, ten.clone()));
    let p = ui.painter();
    let hop = Rect::from_min_size(egui::pos2(o.left(), (o.center().y - 7.0).round()), egui::vec2(13.0, 13.0));
    if bat {
        p.rect_filled(hop, 2.0, if duoc { tk::XANH } else { tk::XANH_NUT_MO });
        let d = |x: f32, y: f32| hop.min + egui::vec2(x, y);
        p.add(egui::Shape::line(vec![d(2.2, 6.4), d(4.9, 9.1), d(10.3, 2.6)], Stroke::new(1.9, Color32::WHITE)));
    } else {
        let vien = if !duoc { Color32::from_rgb(0xC9, 0xCC, 0xD1) } else if ph.hovered() { tk::XANH } else { Color32::from_rgb(0x76, 0x76, 0x76) };
        p.rect(hop, 2.0, if duoc { Color32::WHITE } else { Color32::from_rgb(0xF3, 0xF4, 0xF6) }, Stroke::new(1.0, vien), StrokeKind::Inside);
    }
    if let Some(g) = g {
        let mau = if duoc { tk::CHU } else { tk::CHU_MO };
        p.galley(egui::pos2(o.left() + 19.0, o.center().y - g.size().y / 2.0), g, mau);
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

/// Thanh nghiêng ±45° phi tuyến (`goc_tu_thanh`: mịn gần 0, tới ±45° ở hai đầu) trong khung `o` (rộng × 22) như
/// `input[type=range]` của prototype: rãnh 4 bo 2 `#dfe3e8` trọn bề rộng, đoạn từ giữa tới giá trị tô `#3b82f6`; vạch 0 ở
/// giữa 1,5 × 14 `#9aa0a6`, vạch ±5° ±15° ±45° 1 × 8 `#cfd4da` (rãnh vẽ đè lên vạch); núm 14 trắng viền 2 xanh có bóng,
/// chạy trong [trái + 7, phải − 7]. `goc` đơn vị 0,1°; kéo theo bước 0,1° (giữ Shift: 1°, Alt: 5°).
pub fn thanh_nghieng(ui: &mut Ui, o: Rect, goc: i16, duoc: bool) -> KetQuaThanh {
    use crate::chuc_nang::xoa_ghim::loi::thao_tac::{goc_tu_thanh, thanh_tu_goc, NGHIENG_TOI_DA};
    let ph = ui.interact(o, ui.make_persistent_id("xg_thanh_nghieng"), if duoc { Sense::click_and_drag() } else { Sense::hover() });
    let (x0, x1) = (o.left() + 7.0, o.right() - 7.0);
    let mut ket_qua = KetQuaThanh { moi: None, bat_dau: ph.drag_started() || ph.clicked(), bam_dup: ph.double_clicked() };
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
        // Phần trăm bề rộng của góc g (vạch, đoạn tô) theo trọn rãnh
        let phan = |g: f64| ((thanh_tu_goc(g) as f32 + 1.0) / 2.0) * o.width();
        let tam = o.left() + o.width() / 2.0;
        p.rect_filled(Rect::from_center_size(egui::pos2(tam, o.top() + 11.0), egui::vec2(1.5, 14.0)), 1.0, tk::NG_VACH_0);
        for g in [-5.0, 5.0, -15.0, 15.0, -45.0, 45.0] {
            let x = o.left() + phan(g);
            p.rect_filled(Rect::from_center_size(egui::pos2(x, o.top() + 11.0), egui::vec2(1.0, 8.0)), 0.0, tk::NG_VACH);
        }
        let ray = Rect::from_min_max(egui::pos2(o.left(), cy - 2.0), egui::pos2(o.right(), cy + 2.0));
        p.rect_filled(ray, 2.0, if duoc { tk::NG_RANH } else { tk::NEN_NUT_HOVER });
        let g_do = goc as f64 / 10.0;
        let (a, b) = (o.left() + phan(g_do).min(o.width() / 2.0), o.left() + phan(g_do).max(o.width() / 2.0));
        if duoc && b > a {
            p.rect_filled(Rect::from_min_max(egui::pos2(a, ray.top()), egui::pos2(b, ray.bottom())), 0.0, tk::XANH_THANH);
        }
        let c = egui::pos2(x0 + ((thanh_tu_goc(g_do) as f32 + 1.0) / 2.0) * (x1 - x0), cy);
        if duoc {
            p.add(egui::Shape::circle_filled(c + egui::vec2(0.0, 1.0), 6.5, Color32::from_black_alpha(30)));
        }
        p.circle(c, 5.5, Color32::WHITE, Stroke::new(2.0, if duoc { tk::XANH_THANH } else { Color32::from_rgb(0xC4, 0xC8, 0xCE) }));
    }
    ph.widget_info(|| egui::WidgetInfo::slider(duoc, goc as f64 / 10.0, "Nghiêng"));
    ket_qua
}

/// Mũi ⌄ của ô chọn như `<select>` của Chrome (macOS): rộng 8, cao 4, nét 2, tâm cách viền phải 6,5 (ô đệm ngang 8:
/// tâm = mép phải khung icon + 1,5) — dùng `.icon(widget::mui_ten)`.
pub fn mui_ten(ui: &Ui, r: Rect, _: &egui::style::WidgetVisuals, _: bool) {
    let c = egui::pos2(r.right() + 1.5, r.center().y);
    let mau = if ui.is_enabled() { tk::CHU } else { tk::CHU_MO };
    ui.painter().add(egui::Shape::line(vec![c + egui::vec2(-4.0, -2.0), c + egui::vec2(0.0, 2.0), c + egui::vec2(4.0, -2.0)], Stroke::new(2.0, mau)));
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

/// Ô tick `.ckb` của thanh công cụ: hộp 13 px (như ô kiểm của trình duyệt, màu nhấn `#2563eb`) · 5 · chữ 12,5; bấm cả
/// chữ; `ghi_chu` = tooltip. Trả `true` khi đổi.
pub fn o_tick(ui: &mut Ui, gia_tri: &mut bool, chu: &str, duoc: bool, ghi_chu: &str) -> bool {
    let g = ui.painter().layout_no_wrap(chu.to_string(), font(tk::CHU_CO), tk::CHU);
    // Chiếm trọn chiều cao hàng; vùng bấm = nhãn cao 20 canh giữa
    let h = ui.available_height();
    let (o_hang, _) = ui.allocate_exact_size(egui::vec2(13.0 + 5.0 + g.size().x, h), Sense::hover());
    let o = Rect::from_center_size(o_hang.center(), egui::vec2(o_hang.width(), 20.0));
    let ph = ui.interact(o, ui.make_persistent_id(("xg_o_tick", chu)), if duoc { Sense::click() } else { Sense::hover() });
    let bat_truoc = *gia_tri;
    if ph.clicked() {
        *gia_tri = !*gia_tri;
    }
    let bat = *gia_tri;
    ph.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, duoc, bat, chu));
    let p = ui.painter();
    let hop = Rect::from_min_size(egui::pos2(o.left(), (o.center().y - 6.5).round()), egui::vec2(13.0, 13.0));
    if bat {
        p.rect_filled(hop, 2.0, if duoc { tk::XANH } else { tk::XANH_NUT_MO });
        let c = hop.center();
        let net = Stroke::new(1.6, Color32::WHITE);
        p.add(egui::Shape::line(vec![c + egui::vec2(-3.3, 0.2), c + egui::vec2(-1.0, 2.5), c + egui::vec2(3.4, -2.3)], net));
    } else {
        let vien = if !duoc { tk::VIEN } else if ph.hovered() { Color32::from_rgb(0x4F, 0x4F, 0x4F) } else { Color32::from_rgb(0x76, 0x76, 0x76) };
        p.rect(hop, 2.0, Color32::WHITE, Stroke::new(1.0, vien), StrokeKind::Inside);
    }
    p.galley(egui::pos2(o.left() + 18.0, o.center().y - g.size().y / 2.0), g, if duoc { tk::CHU } else { tk::CHU_MO });
    if !ghi_chu.is_empty() {
        ph.on_hover_text(ghi_chu);
    }
    bat != bat_truoc
}
