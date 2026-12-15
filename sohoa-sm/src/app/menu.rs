//! Thanh menu đầu cửa sổ: Tệp tin, Chức năng, Cấu hình, Trợ giúp.

use eframe::egui::{self, Color32, CornerRadius, Margin, Rect, Sense, Shadow, Stroke, TextStyle};

use super::{Man, UngDungChinh};
use crate::giao_dien::chon_thu_muc::mo_bang_he_dieu_hanh;
use crate::giao_dien::chu_de::{co as co_chu, khung};
use crate::giao_dien::rh::CHU;

/// Nền nút menu khi rê chuột / đang mở menu thả.
const NEN_NUT_MO: Color32 = crate::giao_dien::rh::DEN_RE;
const NEN_RE_MUC: Color32 = crate::giao_dien::rh::NEN;
const CHU_PHIM: Color32 = crate::giao_dien::rh::CHU_PHU;
const CHU_MUC_MO: Color32 = crate::giao_dien::rh::CHU_MO;
/// Thanh menu nền đen cao 38; nút menu phủ hết chiều cao.
const CAO_THANH: f32 = 38.0;
/// Tấm thả rộng 264 (đệm 6 mỗi bên), mục cao 36 bo 10; mục chức năng cao 38.
const RONG_THA: f32 = 252.0;
const CAO_MUC: f32 = 36.0;
const CAO_MUC_CN: f32 = 38.0;
/// Menu Chức năng rộng hơn cho vừa tên dài + nhãn "đang phát triển".
const RONG_THA_CN: f32 = 304.0;
const CO_CHU: f32 = 14.0;
/// Rời nút menu và tấm thả quá chừng này thì tấm tự đóng.
const CHO_DONG: f64 = 0.25;

/// Kiểu nút trên thanh menu: nền trong, chữ trắng; rê / mở nền #292929 góc vuông (thanh đỏ ở chân nút vẽ riêng).
fn kieu_thanh(s: &mut egui::Style) {
    egui::containers::menu::menu_style(s);
    for w in [&mut s.visuals.widgets.hovered, &mut s.visuals.widgets.active, &mut s.visuals.widgets.open] {
        w.weak_bg_fill = NEN_NUT_MO;
        w.bg_fill = NEN_NUT_MO;
        w.bg_stroke = Stroke::NONE;
        w.corner_radius = CornerRadius::ZERO;
        w.expansion = 0.0;
    }
    s.visuals.widgets.inactive.corner_radius = CornerRadius::ZERO;
    s.visuals.override_text_color = Some(Color32::WHITE);
    s.visuals.selection.bg_fill = NEN_NUT_MO;
    s.spacing.button_padding = egui::vec2(12.0, 0.0);
}

/// Mẫu Cổ điển: thanh menu nền sáng cao 30, kẻ dưới; rê / mở nền xám nhạt, chữ đen 13.
const CAO_THANH_CO_DIEN: f32 = 30.0;
const NEN_THANH_CO_DIEN: Color32 = Color32::from_rgb(0xf3, 0xf4, 0xf6);
const VIEN_THANH_CO_DIEN: Color32 = Color32::from_rgb(0xdf, 0xe2, 0xe6);
const NEN_RE_CO_DIEN: Color32 = Color32::from_rgb(0xe5, 0xe7, 0xeb);
const ICON_CO_DIEN: Color32 = Color32::from_rgb(0x55, 0x55, 0x55);

/// Kiểu nút trên thanh menu Cổ điển: nền trong, chữ đen; rê / mở nền xám nhạt góc vuông.
fn kieu_thanh_co_dien(s: &mut egui::Style) {
    egui::containers::menu::menu_style(s);
    for w in [&mut s.visuals.widgets.hovered, &mut s.visuals.widgets.active, &mut s.visuals.widgets.open] {
        w.weak_bg_fill = NEN_RE_CO_DIEN;
        w.bg_fill = NEN_RE_CO_DIEN;
        w.bg_stroke = Stroke::NONE;
        w.corner_radius = CornerRadius::ZERO;
        w.expansion = 0.0;
    }
    s.visuals.widgets.inactive.corner_radius = CornerRadius::ZERO;
    s.visuals.override_text_color = Some(crate::giao_dien::chu_de::MD_CHU);
    s.visuals.selection.bg_fill = NEN_RE_CO_DIEN;
    s.spacing.button_padding = egui::vec2(12.0, 0.0);
}

/// Kiểu chữ mục đang dùng của menu thả (đậm), đặt cạnh `Body`.
fn kieu_dam() -> TextStyle {
    TextStyle::Name("menu_dam".into())
}

/// Kiểu tấm thả: nền trắng bo 14, đệm 6, bóng 0 10 30 α .22, mục bo 10 cách nhau 2.
fn kieu_tha(s: &mut egui::Style) {
    use crate::giao_dien::rh;
    egui::containers::menu::menu_style(s);
    s.spacing.menu_margin = Margin::same(6);
    s.spacing.item_spacing = egui::vec2(0.0, 2.0);
    s.spacing.button_padding = egui::vec2(12.0, 0.0);
    s.spacing.interact_size.y = khung(CAO_MUC);
    s.visuals.menu_corner_radius = CornerRadius::same(14);
    s.visuals.popup_shadow = Shadow { offset: [0, 10], blur: 30, spread: 0, color: Color32::from_black_alpha(56) };
    s.visuals.window_stroke = Stroke::new(1.0, Color32::from_black_alpha(15));
    s.visuals.window_fill = Color32::WHITE;
    s.visuals.override_text_color = Some(rh::CHU);
    for w in [&mut s.visuals.widgets.hovered, &mut s.visuals.widgets.open, &mut s.visuals.widgets.active] {
        w.weak_bg_fill = NEN_RE_MUC;
        w.corner_radius = CornerRadius::same(10);
    }
    for kieu in [TextStyle::Body, TextStyle::Button] {
        s.text_styles.insert(kieu, rh::chu(CO_CHU));
    }
    s.text_styles.insert(kieu_dam(), rh::dam(CO_CHU));
}

/// Tấm thả Cổ điển: nền trắng viền #d5d8dc bo 4, bóng 0 6 18 α .16, đệm dọc 4, mục sát nhau (prototype bản cũ).
const NEN_RE_MUC_CO_DIEN: Color32 = Color32::from_rgb(0xee, 0xf3, 0xfb);
const CHU_CHON_CO_DIEN: Color32 = Color32::from_rgb(0x1f, 0x5f, 0xbf);
const CAO_MUC_CO_DIEN: f32 = 28.0;
const RONG_THA_CO_DIEN: f32 = 250.0;

fn kieu_tha_co_dien(s: &mut egui::Style) {
    egui::containers::menu::menu_style(s);
    s.spacing.menu_margin = Margin::symmetric(0, 4);
    s.spacing.item_spacing = egui::vec2(0.0, 0.0);
    s.spacing.button_padding = egui::vec2(14.0, 0.0);
    s.spacing.interact_size.y = khung(CAO_MUC_CO_DIEN);
    s.visuals.menu_corner_radius = CornerRadius::same(4);
    s.visuals.popup_shadow = Shadow { offset: [0, 6], blur: 18, spread: 0, color: Color32::from_black_alpha(41) };
    s.visuals.window_stroke = Stroke::new(1.0, Color32::from_rgb(0xd5, 0xd8, 0xdc));
    s.visuals.window_fill = Color32::WHITE;
    s.visuals.override_text_color = Some(crate::giao_dien::chu_de::MD_CHU);
    for w in [&mut s.visuals.widgets.hovered, &mut s.visuals.widgets.open, &mut s.visuals.widgets.active] {
        w.weak_bg_fill = NEN_RE_MUC_CO_DIEN;
        w.corner_radius = CornerRadius::ZERO;
    }
    for kieu in [TextStyle::Body, TextStyle::Button] {
        s.text_styles.insert(kieu, egui::FontId::proportional(co_chu(13.0)));
    }
    s.text_styles.insert(kieu_dam(), egui::FontId::new(co_chu(13.0), egui::FontFamily::Name(crate::giao_dien::chu_de::HO_FONT_DAM.into())));
}

/// 1 mục menu thả: chữ 14 đệm trái 12, phím tắt 12,5 xám canh phải; rê chuột nền xám bo 10; chữ mờ khi `ui` đang tắt.
fn muc(ui: &mut egui::Ui, chu: &str, phim: Option<&str>) -> egui::Response {
    let cd = crate::giao_dien::chu_de::la_co_dien(ui.ctx());
    let (rong, cao, le) = if cd { (RONG_THA_CO_DIEN, CAO_MUC_CO_DIEN, 14.0) } else { (RONG_THA, CAO_MUC, 12.0) };
    let (o, r) = ui.allocate_exact_size(egui::vec2(khung(rong), khung(cao)), Sense::click());
    let bat = ui.is_enabled();
    let p = ui.painter();
    if bat && r.hovered() {
        if cd {
            p.rect_filled(o, 0.0, NEN_RE_MUC_CO_DIEN);
        } else {
            p.rect_filled(o, 10.0, NEN_RE_MUC);
        }
    }
    let font = TextStyle::Body.resolve(ui.style());
    p.text(egui::pos2(o.left() + le, o.center().y), egui::Align2::LEFT_CENTER, chu, font.clone(), if bat { CHU } else { CHU_MUC_MO });
    if let Some(k) = phim {
        p.text(egui::pos2(o.right() - le, o.center().y), egui::Align2::RIGHT_CENTER, k, egui::FontId::new(co_chu(12.5), font.family), CHU_PHIM);
    }
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::MenuItem, bat, chu));
    if bat {
        r.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        r
    }
}

/// (icon bộ nét tròn, màu riêng, đang phát triển) của một chức năng — như ô ở Trang chủ.
fn kieu_chuc_nang(cn: crate::app::trang_chu::ChonChucNang) -> (&'static str, crate::giao_dien::rh::Mau, bool) {
    use crate::app::trang_chu::ChonChucNang as C;
    use crate::giao_dien::rh;
    match cn {
        C::Dem => ("rh_dem", rh::M_DEM, false),
        C::Tach => ("rh_tach", rh::M_TACH, false),
        C::MucLuc => ("rh_muc_luc", rh::M_MUC_LUC, false),
        C::BocTach => ("rh_boc", rh::M_BOC, false),
        C::XoaGhim => ("rh_ghim", rh::M_GHIM, false),
        C::ChuanTen => ("rh_ten", rh::M_DANG_PHAT_TRIEN, true),
        C::Ky => ("rh_ky", rh::M_KY, false),
        C::Aip => ("rh_goi", rh::M_GOI, false),
        C::ScanCanon => ("rh_scan", rh::M_SCAN, false),
    }
}

/// 1 mục của menu Chức năng: icon nét đen trên chấm màu (rê chuột / đang mở thì nước dâng), tên; `dang` = chức năng
/// đang mở (nền màu nhạt, chữ đậm, dấu tích); chức năng đang phát triển có nhãn xám ở mép phải.
fn muc_chuc_nang(ui: &mut egui::Ui, cn: crate::app::trang_chu::ChonChucNang, ten: &str, dang: bool) -> egui::Response {
    use crate::giao_dien::{icon_svg, rh};
    let (khoa, mau, dpt) = kieu_chuc_nang(cn);
    if crate::giao_dien::chu_de::la_co_dien(ui.ctx()) {
        return muc_chuc_nang_co_dien(ui, ten, dang, dpt);
    }
    let (o, r) = ui.allocate_exact_size(egui::vec2(khung(RONG_THA_CN), khung(CAO_MUC_CN)), Sense::click());
    if dang {
        ui.painter().rect_filled(o, 10.0, mau.n);
    } else if r.hovered() {
        ui.painter().rect_filled(o, 10.0, rh::XAM);
    }
    let o_icon = Rect::from_center_size(egui::pos2(o.left() + 24.0, o.center().y), egui::vec2(28.0, 28.0));
    let mau_icon = if dang { rh::Mau { m: mau.m, n: Color32::WHITE } } else { mau };
    crate::app::trang_chu::ve_icon_nuoc(ui, o_icon, ui.scope_id().with(("menu_nuoc", khoa)), khoa, mau_icon, 18.0, dang || r.hovered(), dang, false);
    let p = ui.painter();
    p.text(egui::pos2(o.left() + 50.0, o.center().y), egui::Align2::LEFT_CENTER, ten, if dang { rh::dam(CO_CHU) } else { rh::chu(CO_CHU) }, rh::CHU);
    if dang {
        icon_svg::ve_net(ui, Rect::from_center_size(egui::pos2(o.right() - 20.0, o.center().y), egui::vec2(16.0, 16.0)), "rh_tick", Some(mau.m), 2.0);
    } else if dpt {
        let f = rh::chu(11.5);
        let g = p.layout_no_wrap("đang phát triển".into(), f.clone(), rh::CHU_PHU);
        let cao_nhan = khung(20.0);
        rh::nhan_vien(p, egui::pos2(o.right() - 10.0 - g.size().x - 16.0, o.center().y - cao_nhan / 2.0), "đang phát triển", f, rh::CHU_PHU, rh::NEN, cao_nhan, 8.0);
    }
    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::MenuItem, true, dang, ten));
    r.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Mục Chức năng ở Cổ điển (prototype bản cũ): chỉ tên, đệm 14; đang mở chữ xanh đậm; đang phát triển có chữ xám mép phải.
fn muc_chuc_nang_co_dien(ui: &mut egui::Ui, ten: &str, dang: bool, dpt: bool) -> egui::Response {
    let (o, r) = ui.allocate_exact_size(egui::vec2(khung(RONG_THA_CO_DIEN), khung(CAO_MUC_CO_DIEN)), Sense::click());
    let p = ui.painter();
    if r.hovered() {
        p.rect_filled(o, 0.0, NEN_RE_MUC_CO_DIEN);
    }
    let thuong = TextStyle::Body.resolve(ui.style());
    let (font, mau) = if dang { (kieu_dam().resolve(ui.style()), CHU_CHON_CO_DIEN) } else { (thuong.clone(), crate::giao_dien::chu_de::MD_CHU) };
    p.text(egui::pos2(o.left() + 14.0, o.center().y), egui::Align2::LEFT_CENTER, ten, font, mau);
    if dpt {
        p.text(egui::pos2(o.right() - 14.0, o.center().y), egui::Align2::RIGHT_CENTER, "đang phát triển", egui::FontId::new(co_chu(12.0), thuong.family), crate::giao_dien::chu_de::MD_CHU_PHU);
    }
    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::MenuItem, true, dang, ten));
    r.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Vạch ngăn 1 px, lề trên dưới 4.
fn vach(ui: &mut egui::Ui) {
    // Cổ điển: kẻ hết bề ngang tấm, màu #eceef1, lề trên dưới 4 (prototype bản cũ)
    if crate::giao_dien::chu_de::la_co_dien(ui.ctx()) {
        let (o, _) = ui.allocate_exact_size(egui::vec2(khung(RONG_THA_CO_DIEN), 9.0), Sense::hover());
        ui.painter().hline(o.x_range(), o.center().y, Stroke::new(1.0, Color32::from_rgb(0xec, 0xee, 0xf1)));
        return;
    }
    let (o, _) = ui.allocate_exact_size(egui::vec2(khung(RONG_THA), 7.0), Sense::hover());
    ui.painter().hline(o.x_range().shrink(8.0), o.center().y, Stroke::new(1.0, crate::giao_dien::rh::VIEN_NHAT));
}

/// Rê chuột vào nút menu là xổ tấm thả (không cần bấm). Trả vùng nút + vùng tấm đang mở để tính lúc tự đóng.
fn xo_khi_re<R>(ctx: &egui::Context, r: &egui::Response, mo: &Option<egui::InnerResponse<R>>) -> (Rect, bool) {
    let id = egui::Popup::default_response_id(r);
    let dang_mo = mo.is_some() || egui::Popup::is_id_open(ctx, id);
    if r.enabled() && r.hovered() && !r.clicked() && !dang_mo {
        egui::Popup::open_id(ctx, id);
    }
    (r.rect, dang_mo)
}

/// Tấm thả đang mở mà con trỏ rời khỏi các nút menu và mọi tấm thả quá `CHO_DONG` giây thì đóng.
fn dong_khi_roi(ctx: &egui::Context, nut: &[(Rect, bool)]) {
    let id = egui::Id::unique("menu_roi_tu");
    if !nut.iter().any(|(_, mo)| *mo) {
        ctx.data_mut(|d| d.remove::<f64>(id));
        return;
    }
    let trong = ctx.pointer_latest_pos().is_some_and(|c| nut.iter().any(|(o, _)| o.expand2(egui::vec2(0.0, 8.0)).contains(c)) || ctx.layer_id_at(c).is_some_and(|l| l.order == egui::Order::Foreground));
    let gio = ctx.input(|i| i.time);
    if trong {
        ctx.data_mut(|d| d.remove::<f64>(id));
    } else {
        let tu = ctx.data_mut(|d| *d.get_temp_mut_or(id, gio));
        if gio - tu >= CHO_DONG {
            egui::Popup::close_all(ctx);
            ctx.data_mut(|d| d.remove::<f64>(id));
        } else {
            ctx.request_repaint_after(std::time::Duration::from_millis(60));
        }
    }
}

/// Thanh đỏ 2 px ở chân nút menu đang rê chuột / đang mở.
fn thanh_do(ui: &egui::Ui, r: egui::Rect) {
    ui.painter().rect_filled(egui::Rect::from_min_max(egui::pos2(r.left(), r.bottom() - 2.0), r.max), 0.0, crate::giao_dien::rh::DO_RH);
}

/// (tên, icon, màu) của chức năng đang mở, cho nhãn ở mép phải thanh menu. Trang chủ không có nhãn.
fn nhan_chuc_nang(man: Man) -> Option<(&'static str, &'static str, crate::giao_dien::rh::Mau)> {
    use crate::giao_dien::rh;
    Some(match man {
        Man::Dem => ("Đếm trang A4", "rh_dem", rh::M_DEM),
        Man::Tach => ("Tách văn bản", "rh_tach", rh::M_TACH),
        Man::MucLuc => ("Sinh mục lục", "rh_muc_luc", rh::M_MUC_LUC),
        Man::BocTach => ("Bóc tách dữ liệu", "rh_boc", rh::M_BOC),
        Man::XoaGhim => ("Xóa ghim", "rh_ghim", rh::M_GHIM),
        Man::ScanCanon => ("Scan Canon", "rh_scan", rh::M_SCAN),
        Man::Ky => ("Ký số", "rh_ky", rh::M_KY),
        Man::ChuanTen => ("Đổi tên (Bàn giao)", "rh_ten", rh::M_DANG_PHAT_TRIEN),
        Man::Aip => ("Đóng gói SIP", "rh_goi", rh::M_GOI),
        _ => return None,
    })
}

/// Nút đổi mẫu giao diện ở mép phải thanh menu Trang chủ: icon giao diện + tên mẫu sẽ chuyển sang.
fn nut_doi_mau(ui: &mut egui::Ui, co_dien: bool, cao: f32) -> egui::Response {
    use crate::giao_dien::icon_svg;
    let (ten, goi_y) = if co_dien { ("Hiện đại", "Chuyển sang giao diện Hiện đại (Red Hat Console)") } else { ("Cổ điển", "Chuyển sang giao diện Cổ điển (bản 2.11 trở về trước)") };
    let mau_icon = if co_dien { crate::giao_dien::chu_de::CHU } else { Color32::WHITE };
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        let anh = icon_svg::anh_net(ui.ctx(), "rh_cua_so", Some(mau_icon), egui::vec2(16.0, 16.0), Some(1.7)).tint(mau_icon);
        let r = ui.add(egui::Button::new((egui::Atom::from(anh), ten)).min_size(egui::vec2(0.0, cao)));
        if !co_dien && r.hovered() {
            thanh_do(ui, r.rect);
        }
        r.on_hover_text(goi_y)
    })
    .inner
}

/// Nhãn tên chức năng ở mép phải thanh menu: viên cao 26, nền màu nhạt của chức năng, icon màu nhấn, chữ đen.
fn ve_nhan_chuc_nang(ui: &mut egui::Ui, ten: &str, khoa_icon: &str, mau: crate::giao_dien::rh::Mau) {
    use crate::giao_dien::{icon_svg, rh};
    let g = ui.painter().layout_no_wrap(ten.into(), rh::dam(13.0), rh::CHU);
    let rong = 8.0 + 16.0 + 8.0 + g.size().x + 12.0;
    let vung = ui.available_rect_before_wrap();
    let cao = khung(26.0);
    let r = egui::Rect::from_min_size(egui::pos2(vung.right() - rong, vung.center().y - cao / 2.0), egui::vec2(rong, cao));
    if r.left() < vung.left() + 8.0 {
        return;
    }
    let p = ui.painter();
    p.rect_filled(r, cao / 2.0, mau.n);
    icon_svg::ve_net(ui, egui::Rect::from_center_size(egui::pos2(r.left() + 16.0, r.center().y), egui::vec2(16.0, 16.0)), khoa_icon, Some(mau.m), 1.8);
    p.galley(egui::pos2(r.left() + 32.0, r.center().y - g.size().y / 2.0), g, rh::CHU);
}

impl UngDungChinh {
    pub(super) fn thanh_menu(&mut self, ui: &mut egui::Ui) {
        let khoa = self.dang_chay();
        use crate::giao_dien::icon_svg;
        let ctx = ui.ctx().clone();
        let cd = crate::giao_dien::chu_de::la_co_dien(&ctx);
        let cao_thanh = khung(if cd { CAO_THANH_CO_DIEN } else { CAO_THANH });
        let (nen_thanh, nen_nut_mo, mau_icon) = if cd { (NEN_THANH_CO_DIEN, NEN_RE_CO_DIEN, ICON_CO_DIEN) } else { (crate::giao_dien::rh::DEN, NEN_NUT_MO, Color32::WHITE) };
        // Icon của prototype (thư mục · lưới · nắng · dấu hỏi 14 px #555, mũi 8 px #444); nút tắt: mờ
        let mo = if khoa { 0.45 } else { 1.0 };
        let icon = |khoa_icon: &str, co: f32| egui::Atom::from(icon_svg::anh(&ctx, khoa_icon, Some(mau_icon), egui::vec2(co, co)).tint(Color32::WHITE.gamma_multiply(mo)));
        // Thanh menu như prototype: cao 38, nền đen #151515, lề 10 hai bên; mỗi nút đệm 12 px hai bên, icon / chữ / mũi
        // cách 7 px, chữ trắng 14 px; rê hoặc đang mở: nền #292929 và thanh đỏ 2 px ở chân nút
        egui::Panel::top("menu").exact_size(cao_thanh).show_separator_line(false).frame(egui::Frame::new().fill(nen_thanh).inner_margin(Margin { left: 10, right: 10, top: 0, bottom: 0 })).show(ui, |ui| {
            if cd {
                let r = ui.max_rect();
                // Kẻ trong panel (mép dưới), trên lớp nền trước: kẻ ngoài panel thì bị nền xám của màn bên dưới vẽ đè mất
                ui.painter().with_clip_rect(r.expand2(egui::vec2(10.0, 0.0))).hline(r.x_range().expand(10.0), r.bottom() - 0.5, Stroke::new(1.0, VIEN_THANH_CO_DIEN));
            }
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.spacing_mut().icon_spacing = 7.0;
            ui.spacing_mut().interact_size.y = cao_thanh;
            for kieu in [TextStyle::Body, TextStyle::Button] {
                ui.style_mut().text_styles.insert(kieu, crate::giao_dien::rh::chu(if cd { 13.0 } else { 14.0 }));
            }
            let cau_hinh_tha = egui::containers::menu::MenuConfig::new().style(if cd { kieu_tha_co_dien } else { kieu_tha });
            egui::MenuBar::new().style(if cd { kieu_thanh_co_dien } else { kieu_thanh }).config(cau_hinh_tha).ui(ui, |ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                // Nút đang mở menu thả: tô nền dưới chữ (MenuButton không tự đánh dấu)
                let nen_mo = |ui: &egui::Ui, idx: egui::layers::ShapeIdx, r: &egui::Response, mo: bool| {
                    if mo {
                        ui.painter().set(idx, egui::Shape::rect_filled(r.rect, 0.0, nen_nut_mo));
                    }
                    if !cd && (mo || (r.hovered() && r.enabled())) {
                        thanh_do(ui, r.rect);
                    }
                };
                let nut_menu = |ten: &'static str, khoa_icon: &str| egui::Button::new((icon(khoa_icon, 14.0), ten, icon("caret", 8.0))).min_size(egui::vec2(0.0, cao_thanh));
                // Nút Trang chủ cố định ở đầu thanh (Red Hat: chỉ icon + vạch ngăn; Cổ điển: icon + chữ, không vạch)
                let nut_nha = if cd {
                    egui::Button::new((icon("rh_nha", 15.0), "Trang chủ")).min_size(egui::vec2(0.0, cao_thanh))
                } else {
                    egui::Button::new(egui::Atom::from(icon_svg::anh_net(&ctx, "rh_nha", Some(Color32::WHITE), egui::vec2(18.0, 18.0), Some(1.7)).tint(Color32::WHITE.gamma_multiply(mo)))).min_size(egui::vec2(40.0, cao_thanh))
                };
                let nha = ui.add_enabled(!khoa, nut_nha);
                nha.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, !khoa, "Trang chủ"));
                // Thanh đỏ: rê chuột, hoặc đang ở Trang chủ (đánh dấu mục đang mở)
                if !cd && ((nha.hovered() && nha.enabled()) || (self.man == Man::TrangChu && self.hop_cau_hinh.is_none())) {
                    thanh_do(ui, nha.rect);
                }
                if nha.on_hover_text("Trang chủ").on_disabled_hover_text("Đang chạy — dừng hoặc chờ xong").clicked() {
                    self.di_toi(Man::TrangChu);
                }
                if !cd {
                    let (o_vach, _) = ui.allocate_exact_size(egui::vec2(9.0, cao_thanh), Sense::hover());
                    ui.painter().vline(o_vach.center().x, egui::Rangef::new(o_vach.center().y - 9.0, o_vach.center().y + 9.0), Stroke::new(1.0, crate::giao_dien::rh::CHU_VUA));
                }
                let mut nut_tha: Vec<(Rect, bool)> = Vec::with_capacity(3);
                ui.add_enabled_ui(!khoa, |ui| {
                    let idx = ui.painter().add(egui::Shape::Noop);
                    let (r, mo) = egui::containers::menu::MenuButton::from_button(nut_menu("Tệp tin", "menu_tep")).ui(ui, |ui| self.menu_tep_tin(ui));
                    nen_mo(ui, idx, &r, mo.is_some());
                    nut_tha.push(xo_khi_re(&ctx, &r, &mo));
                })
                .response
                .on_disabled_hover_text("Đang chạy — dừng hoặc chờ xong");
                ui.add_enabled_ui(!khoa, |ui| {
                    let idx = ui.painter().add(egui::Shape::Noop);
                    let (r, mo) = egui::containers::menu::MenuButton::from_button(nut_menu("Chức năng", "menu_chuc_nang")).ui(ui, |ui| {
                        // Các chức năng có màn theo thứ tự ô ở Trang chủ (tên cũng từ đó); về Trang chủ bằng nút đầu thanh
                        for (ten, cn) in crate::app::trang_chu::ds_menu(&self.cfg.tc_thu_tu) {
                            let man = super::man_cua(cn);
                            if muc_chuc_nang(ui, cn, ten, self.man == man && self.hop_cau_hinh.is_none()).clicked() {
                                self.di_toi(man);
                                ui.close();
                            }
                        }
                    });
                    nen_mo(ui, idx, &r, mo.is_some());
                    nut_tha.push(xo_khi_re(&ctx, &r, &mo));
                })
                .response
                .on_disabled_hover_text("Đang chạy — dừng hoặc chờ xong để đổi chức năng");
                let dang_mo = self.hop_cau_hinh.is_some();
                let cau_hinh = ui.add_enabled(!khoa, egui::Button::new((icon("menu_cau_hinh", 14.0), "Cấu hình")).min_size(egui::vec2(0.0, cao_thanh)).selected(dang_mo)).on_disabled_hover_text("Đang chạy — dừng hoặc chờ xong để sửa Cấu hình");
                if !cd && (dang_mo || (cau_hinh.hovered() && cau_hinh.enabled())) {
                    thanh_do(ui, cau_hinh.rect);
                }
                // Bấm lần nữa khi đang mở: tắt Cấu hình, về màn trước lúc mở (như Quay lại)
                if cau_hinh.clicked() && dang_mo {
                    if let Some(h) = &mut self.hop_cau_hinh {
                        h.xin_roi = true;
                    }
                }
                if cau_hinh.clicked() && !dang_mo {
                    use crate::chuc_nang::cau_hinh::gui::hop_cau_hinh::{HopCauHinh, TabCauHinh};
                    let tab = match self.man {
                        Man::Tach => TabCauHinh::Tach,
                        Man::MucLuc => TabCauHinh::MucLuc,
                        Man::BocTach => TabCauHinh::BocTach,
                        Man::XoaGhim => TabCauHinh::XoaGhim,
                        Man::ScanCanon => TabCauHinh::ScanCanon,
                        Man::Ky => TabCauHinh::KySo,
                        _ => TabCauHinh::Dem,
                    };
                    self.mo_cau_hinh(&ui.ctx().clone(), HopCauHinh::moi(&self.cfg, tab));
                }
                let idx = ui.painter().add(egui::Shape::Noop);
                let (r, mo) = egui::containers::menu::MenuButton::from_button(nut_menu("Trợ giúp", "menu_tro_giup")).ui(ui, |ui| {
                    use crate::app::tro_giup::HopTroGiup;
                    if muc(ui, "Kiểm tra cập nhật…", None).clicked() {
                        self.tro_giup = Some(HopTroGiup::cap_nhat(self.cfg.tu_kiem_cap_nhat));
                        ui.close();
                    }
                    if muc(ui, "Hướng dẫn sử dụng", Some("F1")).clicked() {
                        self.tro_giup = Some(HopTroGiup::HuongDan(self.tab_huong_dan()));
                        ui.close();
                    }
                    vach(ui);
                    if muc(ui, "Thông tin", None).clicked() {
                        self.tro_giup = Some(HopTroGiup::ThongTin);
                        ui.close();
                    }
                });
                nen_mo(ui, idx, &r, mo.is_some());
                nut_tha.push(xo_khi_re(&ctx, &r, &mo));
                dong_khi_roi(&ctx, &nut_tha);
                // Màn Xóa ghim: ^ thu gọn / mở thanh công cụ ở góc phải (ẩn khi chưa mở gì, vì màn đầu không có thanh công cụ)
                if self.man == Man::XoaGhim && self.xoa_ghim.dang_mo() {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        self.xoa_ghim.nut_thu_gon_cong_cu(ui);
                    });
                } else if self.man == Man::TrangChu && self.hop_cau_hinh.is_none() {
                    // Trang chủ: nút đổi mẫu giao diện ở mép phải (đang Cổ điển → "Hiện đại", đang Hiện đại → "Cổ điển")
                    if nut_doi_mau(ui, cd, cao_thanh).clicked() {
                        self.doi_mau_giao_dien();
                    }
                } else if let (false, Some((ten, khoa_icon, mau))) = (cd, nhan_chuc_nang(self.man)) {
                    ve_nhan_chuc_nang(ui, ten, khoa_icon, mau);
                }
            });
        });
    }

    /// Mở trang Cấu hình: nạp cache Tách, khoá Bóc tách, tuỳ chọn thư mục + việc tải mô hình của màn Xóa ghim; nhớ
    /// màn để "Quay lại".
    pub(super) fn mo_cau_hinh(&mut self, ctx: &egui::Context, mut hop: crate::chuc_nang::cau_hinh::gui::hop_cau_hinh::HopCauHinh) {
        hop.co_cache = self.tach.co_cache();
        hop.khoa = self.khoa_bt.clone();
        hop.xg.thu_muc = self.xoa_ghim.cau_hinh_thu_muc();
        hop.xg.mo_hinh = self.xoa_ghim.mo_hinh.take();
        hop.du_lieu = Some(crate::chuc_nang::cau_hinh::gui::du_lieu::TrangDuLieu::moi(ctx, crate::chung::du_lieu_an::goc_du_lieu().to_path_buf(), self.tach.cache_dang_mo()));
        hop.scan.dat_may(self.scan_canon.thiet_bi());
        hop.tu = self.man.ten_ngan();
        hop.chot_goc();
        self.hop_cau_hinh = Some(hop);
    }

    /// Menu **Tệp tin** (đầu mọi màn): mở file / thư mục theo màn đang mở, Gần đây, thư mục kết quả, Xuất / Nhập phiên,
    /// đóng thư mục. Mục màn hiện tại chưa hỗ trợ: mờ + lý do khi rê.
    fn menu_tep_tin(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let man = self.man;
        let (ten_file, duoc_file) = match man {
            Man::XoaGhim | Man::Ky => ("Mở file PDF…", true),
            Man::MucLuc => ("Mở file dữ liệu…", true),
            _ => ("Mở file PDF…", false),
        };
        let ly_do = "Chức năng này làm việc theo thư mục / chưa hỗ trợ mở file";
        if ui.add_enabled_ui(duoc_file, |ui| muc(ui, ten_file, Some("Ctrl+O"))).inner.on_disabled_hover_text(ly_do).clicked() {
            ui.close();
            match man {
                Man::XoaGhim => self.xoa_ghim.chon_file_pdf(),
                Man::Ky => self.ky_so.chon_file_pdf(),
                Man::MucLuc => {
                    if let Some(p) = rfd::FileDialog::new().set_title("Chọn file dữ liệu").add_filter("Bảng tính", &["xlsx", "xls", "csv", "ods"]).pick_file() {
                        self.muc_luc.mo_tu_gan_day(&p.display().to_string(), None, None, None, &ctx);
                    }
                }
                _ => {}
            }
        }
        let duoc_tm = matches!(man, Man::Dem | Man::Tach | Man::BocTach | Man::XoaGhim | Man::Ky | Man::Aip);
        if ui.add_enabled_ui(duoc_tm, |ui| muc(ui, "Mở thư mục…", Some("Ctrl+Shift+O"))).inner.on_disabled_hover_text("Chọn chức năng làm việc theo thư mục trước").clicked() {
            ui.close();
            if man == Man::XoaGhim {
                self.xoa_ghim.chon_thu_muc();
            } else if man == Man::Ky {
                self.ky_so.chon_thu_muc();
            } else if man == Man::Aip {
                self.dong_goi.chon_thu_muc();
            } else if let Some(p) = rfd::FileDialog::new().set_title("Chọn thư mục chứa PDF").pick_folder() {
                let p = p.display().to_string();
                match man {
                    Man::Dem => self.dem.chon_thu_muc(p, &ctx),
                    Man::Tach => {
                        self.tach.mo_tu_gan_day(&p);
                    }
                    Man::BocTach => self.boc_tach.chon_thu_muc(p, &ctx),
                    _ => {}
                }
            }
        }
        // Làm tiếp gần đây: cùng danh sách Trang chủ
        let mut chon_gd = None;
        ui.add_enabled_ui(!self.gan_day.ds.is_empty(), |ui| {
            // Mũi menu con: chữ "›" xám ở cột phím tắt (như prototype)
            let mui = egui::RichText::new("›").font(egui::FontId::new(co_chu(14.0), TextStyle::Body.resolve(ui.style()).family)).color(CHU_PHIM);
            let nut = egui::Button::new("Gần đây").right_text(mui).min_size(egui::vec2(khung(RONG_THA), khung(CAO_MUC)));
            egui::containers::menu::SubMenuButton::from_button(nut).ui(ui, |ui| {
                for (i, m) in self.gan_day.ds.iter().enumerate().take(crate::giao_dien::gan_day::TOI_DA_TOM) {
                    let cn = match m.cn {
                        crate::giao_dien::gan_day::ChucNang::Dem => "Đếm",
                        crate::giao_dien::gan_day::ChucNang::Tach => "Tách",
                        crate::giao_dien::gan_day::ChucNang::MucLuc => "Mục lục",
                        crate::giao_dien::gan_day::ChucNang::BocTach => "Bóc tách",
                        crate::giao_dien::gan_day::ChucNang::XoaGhim => "Xóa ghim",
                        crate::giao_dien::gan_day::ChucNang::ScanCanon => "Scan Canon",
                        crate::giao_dien::gan_day::ChucNang::KySo => "Ký số",
                        crate::giao_dien::gan_day::ChucNang::DongGoi => "Đóng gói SIP",
                    };
                    let nut = ui.add_enabled_ui(!self.gan_day.mat(i), |ui| muc(ui, &format!("{cn} · {}", m.ten()), None)).inner.on_hover_text(&m.duong_dan).on_disabled_hover_text("Không tìm thấy — chọn lại ở Trang chủ");
                    if nut.clicked() {
                        chon_gd = Some(crate::app::trang_chu::ChonTrangChu::GanDay(i));
                        ui.close();
                    }
                }
                vach(ui);
                if muc(ui, "Xoá lịch sử", None).clicked() {
                    chon_gd = Some(crate::app::trang_chu::ChonTrangChu::XoaHet);
                    ui.close();
                }
            });
        })
        .response
        .on_disabled_hover_text("Chưa có thư mục / file nào làm gần đây");
        if let Some(c) = chon_gd {
            self.chon_trang_chu(c, &ctx);
        }
        vach(ui);
        let ra = match man {
            Man::XoaGhim => self.xoa_ghim.thu_muc_ket_qua_hien_tai().filter(|p| p.is_dir()),
            Man::Ky => self.ky_so.thu_muc_ket_qua().filter(|p| p.is_dir()),
            Man::Aip => self.dong_goi.thu_muc_ra().filter(|p| p.is_dir()),
            _ => None,
        };
        if ui.add_enabled_ui(ra.is_some(), |ui| muc(ui, "Mở thư mục kết quả", None)).inner.on_disabled_hover_text("Chưa có thư mục kết quả").clicked() {
            ui.close();
            if let Some(p) = &ra {
                mo_bang_he_dieu_hanh(p);
            }
        }
        vach(ui);
        // Mang phần đang làm dở của thư mục đang mở (Tách / Bóc tách / Xóa ghim) sang máy khác
        let goc = self.thu_muc_phien();
        let ly_do_phien = "Mở thư mục ở màn Tách văn bản, Bóc tách dữ liệu hoặc Xóa ghim trước";
        ui.add_enabled_ui(goc.is_some(), |ui| {
            if muc(ui, "Xuất phiên làm việc…", None).on_disabled_hover_text(ly_do_phien).clicked() {
                if let Some(g) = goc.clone() {
                    if self.ghi_xuong_dia_neu_dang_mo(&g) {
                        self.hop_phien.xuat(g, ui.ctx());
                    } else {
                        self.hop_phien.bao_loi(format!("Không lưu được nhãn đang sửa ({}) — chưa xuất. Sửa lỗi ghi rồi xuất lại.", self.tach.trang_thai));
                    }
                }
                ui.close();
            }
            if muc(ui, "Nhập phiên làm việc…", None).on_disabled_hover_text(ly_do_phien).clicked() {
                if let Some(g) = goc.clone() {
                    self.hop_phien.chon_goi(g, ui.ctx());
                }
                ui.close();
            }
        });
        vach(ui);
        // Đóng thư mục: về màn đầu của chức năng; đang chạy thì không cho (dừng hoặc chờ xong trước)
        let mo = match man {
            Man::XoaGhim => self.xoa_ghim.dang_mo(),
            Man::Ky => self.ky_so.dang_mo() && !self.ky_so.dang_chay(),
            Man::Aip => self.dong_goi.dang_mo() && !self.dong_goi.dang_chay(),
            Man::Dem => !self.dem.man_dau() && self.dem.dang_dem.is_none(),
            Man::Tach => !self.tach.man_dau() && !self.tach.dang_chay(),
            Man::BocTach => !self.boc_tach.man_dau() && !self.boc_tach.dang_chay(),
            _ => false,
        };
        if ui.add_enabled_ui(mo, |ui| muc(ui, "Đóng thư mục", None)).inner.on_disabled_hover_text("Chưa mở thư mục hoặc đang chạy").clicked() {
            ui.close();
            match man {
                Man::Ky => self.ky_so.dong(),
                Man::Aip => self.dong_goi.dong(),
                Man::Dem => self.dem.dong_thu_muc(),
                Man::Tach => self.tach.dat_lai(),
                Man::BocTach => self.boc_tach.dat_lai(),
                _ => self.xoa_ghim.dong(),
            }
        }
    }
}
