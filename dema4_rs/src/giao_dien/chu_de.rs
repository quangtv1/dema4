//! Chủ đề giao diện chung: bảng màu, họ font, cài font và kiểu egui cho cả app.

use std::sync::Arc;

use eframe::egui::{self, Color32, CornerRadius, RichText, Stroke, TextStyle};

// Bảng màu xám kiểu Windows cổ điển; chỉ nút Đếm/Dừng và chữ cảnh báo có màu
pub(crate) const NEN: Color32 = Color32::from_rgb(0xF0, 0xF0, 0xF0);
pub(crate) const VIEN: Color32 = Color32::from_rgb(0xAD, 0xAD, 0xAD);
pub(crate) const VIEN_NHAT: Color32 = Color32::from_rgb(0xD4, 0xD4, 0xD4);
pub(crate) const NUT: Color32 = Color32::from_rgb(0xE1, 0xE1, 0xE1);
pub(crate) const NUT_HOVER: Color32 = Color32::from_rgb(0xE5, 0xF1, 0xFB);
pub(crate) const CHU: Color32 = Color32::from_rgb(0x1A, 0x1A, 0x1A);
pub(crate) const CHU_PHU: Color32 = Color32::from_rgb(0x60, 0x60, 0x60);
pub(crate) const XANH_LA: Color32 = Color32::from_rgb(0x00, 0x80, 0x00);
pub(crate) const DO: Color32 = Color32::from_rgb(0xC4, 0x2B, 0x1C);
pub(crate) const CHU_MO: Color32 = Color32::from_rgb(0xA8, 0xA8, 0xA8);
/// Màu phần đã chạy của thanh tiến độ (xanh nhạt cho dễ nhìn)
pub(crate) const XAM_TIEN_DO: Color32 = Color32::from_rgb(0xA8, 0xD1, 0xF5);
pub(crate) const XANH_COBALT: Color32 = Color32::from_rgb(0x00, 0x47, 0xAB);

pub(crate) const NEN_TIEU_DE: Color32 = Color32::from_rgb(0xEB, 0xEB, 0xEB);
pub(crate) const NEN_TAB: Color32 = Color32::from_rgb(0xF7, 0xF7, 0xF7);
pub(crate) const NEN_TAB_CHON: Color32 = Color32::from_rgb(0xDC, 0xEB, 0xFA);
pub(crate) const VIEN_TAB_CHON: Color32 = Color32::from_rgb(0x2F, 0x7B, 0xD9);
pub(crate) const NEN_XEN_KE: Color32 = Color32::from_rgb(0xF6, 0xF6, 0xF6);

/// Họ phông riêng của màn Xóa ghim (Segoe UI trên Windows; nơi khác = phông giao diện chung).
pub(crate) const HO_FONT_XG: &str = "xoa_ghim";
pub(crate) const HO_FONT_XG_DAM: &str = "xoa_ghim_dam";
/// Tên họ font đậm (egui không có chữ đậm sẵn, strong() chỉ đổi màu)
pub(crate) const HO_FONT_DAM: &str = "dam";
pub(crate) const HO_FONT_TRANG: &str = "trang";
pub(crate) const HO_FONT_TRANG_DAM: &str = "trang_dam";

/// In đậm thật bằng họ font đậm của hệ thống
pub(crate) trait ChuDam {
    fn dam(self) -> Self;
}

impl ChuDam for RichText {
    fn dam(self) -> Self {
        self.family(egui::FontFamily::Name(HO_FONT_DAM.into()))
    }
}

/// Tông xám, font hệ thống có dấu tiếng Việt; áp cho cả chế độ sáng và tối của hệ điều hành
pub(crate) fn cai_giao_dien(ctx: &egui::Context) {
    // Ưu tiên Arial trên mọi hệ điều hành
    const FONT_THUONG: [&str; 5] = [
        r"C:\Windows\Fonts\arial.ttf",
        r"C:\Windows\Fonts\segoeui.ttf",
        "/System/Library/Fonts/Supplemental/Arial.ttf",
        "/Library/Fonts/Arial.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    ];
    const FONT_DAM: [&str; 5] = [
        r"C:\Windows\Fonts\arialbd.ttf",
        r"C:\Windows\Fonts\segoeuib.ttf",
        "/System/Library/Fonts/Supplemental/Arial Bold.ttf",
        "/Library/Fonts/Arial Bold.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
    ];
    let doc = |ds: &[&str]| ds.iter().find_map(|p| std::fs::read(p).ok());
    let mut fonts = egui::FontDefinitions::default();
    let mac_dinh = fonts.families.get(&egui::FontFamily::Proportional).cloned().unwrap_or_default();
    if let Some(du_lieu) = doc(&FONT_THUONG) {
        fonts.font_data.insert("he_thong".into(), Arc::new(egui::FontData::from_owned(du_lieu)));
        fonts.families.entry(egui::FontFamily::Proportional).or_default().insert(0, "he_thong".into());
        fonts.families.entry(egui::FontFamily::Monospace).or_default().push("he_thong".into());
    }
    // Họ font đậm: font đậm của hệ thống, rồi tới font thường để không thiếu ký tự
    let mut dam = fonts.families.get(&egui::FontFamily::Proportional).cloned().unwrap_or(mac_dinh);
    if let Some(du_lieu) = doc(&FONT_DAM) {
        fonts.font_data.insert("he_thong_dam".into(), Arc::new(egui::FontData::from_owned(du_lieu)));
        dam.insert(0, "he_thong_dam".into());
    }
    fonts.families.insert(egui::FontFamily::Name(HO_FONT_DAM.into()), dam.clone());
    // Họ font trang mô phỏng (Sinh mục lục): Times New Roman của hệ thống như văn bản Word; thiếu → font giao diện
    const FONT_TRANG: [&str; 3] = [r"C:\Windows\Fonts\times.ttf", "/System/Library/Fonts/Supplemental/Times New Roman.ttf", "/usr/share/fonts/truetype/dejavu/DejaVuSerif.ttf"];
    const FONT_TRANG_DAM: [&str; 3] = [r"C:\Windows\Fonts\timesbd.ttf", "/System/Library/Fonts/Supplemental/Times New Roman Bold.ttf", "/usr/share/fonts/truetype/dejavu/DejaVuSerif-Bold.ttf"];
    let mut trang = fonts.families.get(&egui::FontFamily::Proportional).cloned().unwrap_or_default();
    if let Some(du_lieu) = doc(&FONT_TRANG) {
        fonts.font_data.insert("trang".into(), Arc::new(egui::FontData::from_owned(du_lieu)));
        trang.insert(0, "trang".into());
    }
    // Màn Xóa ghim: Segoe UI như prototype (Windows); máy khác dùng phông giao diện chung
    let mut xg = fonts.families.get(&egui::FontFamily::Proportional).cloned().unwrap_or_default();
    if let Some(du_lieu) = doc(&[r"C:\Windows\Fonts\segoeui.ttf"]) {
        fonts.font_data.insert("xg".into(), Arc::new(egui::FontData::from_owned(du_lieu)));
        xg.insert(0, "xg".into());
    }
    let mut xg_dam = dam.clone();
    if let Some(du_lieu) = doc(&[r"C:\Windows\Fonts\segoeuisb.ttf", r"C:\Windows\Fonts\segoeuib.ttf"]) {
        fonts.font_data.insert("xg_dam".into(), Arc::new(egui::FontData::from_owned(du_lieu)));
        xg_dam.insert(0, "xg_dam".into());
    }
    fonts.families.insert(egui::FontFamily::Name(HO_FONT_XG.into()), xg);
    fonts.families.insert(egui::FontFamily::Name(HO_FONT_XG_DAM.into()), xg_dam);
    let mut trang_dam = dam;
    if let Some(du_lieu) = doc(&FONT_TRANG_DAM) {
        fonts.font_data.insert("trang_dam".into(), Arc::new(egui::FontData::from_owned(du_lieu)));
        trang_dam.insert(0, "trang_dam".into());
    }
    fonts.families.insert(egui::FontFamily::Name(HO_FONT_TRANG.into()), trang);
    fonts.families.insert(egui::FontFamily::Name(HO_FONT_TRANG_DAM.into()), trang_dam);
    ctx.set_fonts(fonts);

    crate::giao_dien::bieu_tuong::dang_ky_svg(ctx);
    crate::chuc_nang::xoa_ghim::gui::dang_ky_bieu_tuong(ctx);
    crate::chuc_nang::cau_hinh::gui::bieu_tuong::dang_ky(ctx);
    ctx.set_theme(egui::ThemePreference::Light);
    ctx.all_styles_mut(|style| {
        use egui::{FontFamily::Proportional, FontId};
        style.visuals = egui::Visuals::light();
        style.text_styles = [
            (TextStyle::Heading, FontId::new(15.0, Proportional)),
            (TextStyle::Body, FontId::new(12.5, Proportional)),
            (TextStyle::Button, FontId::new(12.5, Proportional)),
            (TextStyle::Small, FontId::new(11.0, Proportional)),
            (TextStyle::Monospace, FontId::new(13.0, egui::FontFamily::Monospace)),
        ]
        .into();
        style.spacing.item_spacing = egui::vec2(6.0, 6.0);
        style.spacing.button_padding = egui::vec2(10.0, 4.0);
        style.spacing.interact_size.y = 26.0;

        let v = &mut style.visuals;
        v.override_text_color = Some(CHU);
        v.panel_fill = NEN;
        v.window_fill = NEN;
        v.extreme_bg_color = Color32::WHITE;
        v.text_edit_bg_color = Some(Color32::WHITE);
        v.faint_bg_color = NEN_XEN_KE; // màu dòng xen kẽ của bảng (striped)
        v.selection.bg_fill = Color32::from_rgb(0xCC, 0xE4, 0xF7);
        v.selection.stroke = Stroke::new(1.0, CHU);
        v.hyperlink_color = CHU;
        v.window_corner_radius = CornerRadius::same(4);
        v.window_stroke = Stroke::new(1.0, VIEN);
        for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.noninteractive, &mut v.widgets.open] {
            w.corner_radius = CornerRadius::same(3);
        }
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, VIEN_NHAT);
        v.widgets.inactive.weak_bg_fill = NUT;
        v.widgets.inactive.bg_fill = NUT;
        v.widgets.inactive.bg_stroke = Stroke::new(1.0, VIEN);
        v.widgets.hovered.weak_bg_fill = NUT_HOVER;
        v.widgets.hovered.bg_fill = NUT_HOVER;
        v.widgets.hovered.bg_stroke = Stroke::new(1.0, Color32::from_rgb(0x00, 0x78, 0xD7));
        v.widgets.active.weak_bg_fill = Color32::from_rgb(0xCC, 0xE4, 0xF7);
        v.widgets.active.bg_stroke = Stroke::new(1.0, Color32::from_rgb(0x00, 0x54, 0x99));
    });
}
