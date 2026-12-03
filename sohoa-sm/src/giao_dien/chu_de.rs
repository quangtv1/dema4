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

/// Màu nhấn của một chức năng ở Trang chủ và màn đầu: `net` cho nét / viền, `dam` cho nét icon bản đậm.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct MauNhan {
    pub net: Color32,
    pub dam: Color32,
}

const fn rgb(c: u32) -> Color32 {
    Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

impl MauNhan {
    const fn moi(net: u32, dam: u32) -> Self {
        MauNhan { net: rgb(net), dam: rgb(dam) }
    }

    /// Nền ô icon: màu nhấn ~16 % (alpha 0x29).
    pub fn nen_16(self) -> Color32 {
        Color32::from_rgba_unmultiplied(self.net.r(), self.net.g(), self.net.b(), 0x29)
    }

    /// Viền ô icon: màu nhấn ~28 % (alpha 0x47).
    pub fn vien_28(self) -> Color32 {
        Color32::from_rgba_unmultiplied(self.net.r(), self.net.g(), self.net.b(), 0x47)
    }
}

pub(crate) const NHAN_DEM: MauNhan = MauNhan::moi(0x0e7490, 0x0b5c71);
pub(crate) const NHAN_TACH: MauNhan = MauNhan::moi(0x5b4bc4, 0x45379f);
pub(crate) const NHAN_MUC_LUC: MauNhan = MauNhan::moi(0x15803d, 0x11652f);
pub(crate) const NHAN_BOC_TACH: MauNhan = MauNhan::moi(0xb45309, 0x8a4006);
pub(crate) const NHAN_XOA_GHIM: MauNhan = MauNhan::moi(0x1f5fbf, 0x174a96);
pub(crate) const NHAN_SCAN_CANON: MauNhan = MauNhan::moi(0xa21caf, 0x86198f);
pub(crate) const NHAN_KY_SO: MauNhan = MauNhan::moi(0xbe123c, 0x9f1239);
pub(crate) const NHAN_NHAP_LIEU: MauNhan = MauNhan::moi(0x0f766e, 0x115e59);
/// Đóng gói SIP: nâu vàng (hộp lưu trữ), khác cam của Bóc tách.
pub(crate) const NHAN_DONG_GOI: MauNhan = MauNhan::moi(0x854d0e, 0x713f12);
pub(crate) const NHAN_DANG_PHAT_TRIEN: MauNhan = MauNhan::moi(0x6b7280, 0x6b7280);

// Token chữ / viền / nền của Trang chủ và màn đầu (prototype đã duyệt)
pub(crate) const MD_CHU: Color32 = Color32::from_rgb(0x1f, 0x23, 0x28);
pub(crate) const MD_CHU_PHU: Color32 = Color32::from_rgb(0x6b, 0x72, 0x80);
pub(crate) const MD_VIEN: Color32 = Color32::from_rgb(0xdc, 0xdf, 0xe3);
pub(crate) const MD_VIEN_NHAT: Color32 = Color32::from_rgb(0xe3, 0xe6, 0xea);
pub(crate) const MD_XANH: Color32 = Color32::from_rgb(0x25, 0x63, 0xeb);
pub(crate) const MD_LINK: Color32 = Color32::from_rgb(0x1f, 0x5f, 0xbf);
pub(crate) const MD_NEN_RE: Color32 = Color32::from_rgb(0xee, 0xf4, 0xfc);
pub(crate) const MD_NEN_DAI: Color32 = Color32::from_rgb(0xf3, 0xf7, 0xfe);
pub(crate) const MD_CHAM_DAI: Color32 = Color32::from_rgb(0xd6, 0xe2, 0xf6);
pub(crate) const MD_NEN_DAY: Color32 = Color32::from_rgb(0xf7, 0xf7, 0xf7);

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
    // Màn Xóa ghim: phông như prototype (Segoe UI / SF), dự phòng = phông giao diện chung
    let thuong = fonts.families.get(&egui::FontFamily::Proportional).cloned().unwrap_or_default();
    crate::chuc_nang::xoa_ghim::gui::cai_phong(&mut fonts, &thuong, &dam);
    let mut trang_dam = dam;
    if let Some(du_lieu) = doc(&FONT_TRANG_DAM) {
        fonts.font_data.insert("trang_dam".into(), Arc::new(egui::FontData::from_owned(du_lieu)));
        trang_dam.insert(0, "trang_dam".into());
    }
    fonts.families.insert(egui::FontFamily::Name(HO_FONT_TRANG.into()), trang);
    fonts.families.insert(egui::FontFamily::Name(HO_FONT_TRANG_DAM.into()), trang_dam);
    ctx.set_fonts(fonts);

    crate::giao_dien::bieu_tuong::dang_ky_svg(ctx);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mau_nhan_nen_16_va_vien_28_dung_alpha() {
        let n = NHAN_XOA_GHIM;
        assert_eq!((n.net, n.dam), (Color32::from_rgb(0x1f, 0x5f, 0xbf), Color32::from_rgb(0x17, 0x4a, 0x96)));
        assert_eq!(n.nen_16(), Color32::from_rgba_unmultiplied(0x1f, 0x5f, 0xbf, 0x29));
        assert_eq!(n.vien_28(), Color32::from_rgba_unmultiplied(0x1f, 0x5f, 0xbf, 0x47));
        assert_eq!((NHAN_DANG_PHAT_TRIEN.net, NHAN_DANG_PHAT_TRIEN.dam), (Color32::from_rgb(0x6b, 0x72, 0x80), Color32::from_rgb(0x6b, 0x72, 0x80)));
        assert_ne!(NHAN_DEM, NHAN_TACH);
        assert_eq!((NHAN_SCAN_CANON.net, NHAN_SCAN_CANON.dam), (Color32::from_rgb(0xa2, 0x1c, 0xaf), Color32::from_rgb(0x86, 0x19, 0x8f)), "magenta theo thiết kế đã duyệt");
        for khac in [NHAN_DEM, NHAN_TACH, NHAN_MUC_LUC, NHAN_BOC_TACH, NHAN_XOA_GHIM, NHAN_KY_SO, NHAN_DANG_PHAT_TRIEN] {
            assert_ne!(NHAN_SCAN_CANON, khac);
        }
        for khac in [NHAN_DEM, NHAN_TACH, NHAN_MUC_LUC, NHAN_BOC_TACH, NHAN_XOA_GHIM, NHAN_SCAN_CANON, NHAN_DANG_PHAT_TRIEN] {
            assert_ne!(NHAN_KY_SO, khac, "màu nhấn Ký số khác các màu còn lại");
        }
        for khac in [NHAN_DEM, NHAN_TACH, NHAN_MUC_LUC, NHAN_BOC_TACH, NHAN_XOA_GHIM, NHAN_SCAN_CANON, NHAN_KY_SO, NHAN_NHAP_LIEU, NHAN_DANG_PHAT_TRIEN] {
            assert_ne!(NHAN_DONG_GOI, khac, "màu nhấn Đóng gói SIP khác các màu còn lại");
        }
    }
}
