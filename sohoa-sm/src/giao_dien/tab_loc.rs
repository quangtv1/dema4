//! Tab lọc phẳng trên thanh công cụ và menu thả xuống của tab lọc nhiều mục.

use eframe::egui::{self, Rect, Sense, Stroke};

use super::bieu_tuong::{self, muc_menu_icon, BieuTuong};
use super::chu_de::{CHU, CHU_PHU, NEN_TAB_CHON, VIEN_TAB_CHON};

/// Tab lọc phẳng trên thanh công cụ: đang chọn = nền xanh nhạt + gạch dưới 2 px + chữ đậm; `mui` = có ▾ (mở menu).
pub(crate) fn tab_loc(ui: &mut egui::Ui, chu: &str, chon: bool, mui: bool) -> egui::Response {
    let font = if chon { egui::FontId::new(13.0, egui::FontFamily::Name(crate::giao_dien::chu_de::HO_FONT_DAM.into())) } else { egui::FontId::proportional(13.0) };
    let rong_chu = ui.fonts_mut(|f| f.layout_no_wrap(chu.to_owned(), font.clone(), CHU).size().x);
    let rong = if mui { (rong_chu + 40.0).max(128.0) } else { rong_chu + 20.0 };
    let (r, ph) = ui.allocate_exact_size(egui::vec2(rong, ui.available_height()), Sense::click());
    ph.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, chon, chu));
    if chon {
        ui.painter().rect_filled(r, 0.0, NEN_TAB_CHON);
        ui.painter().hline(r.x_range(), r.bottom() - 1.0, Stroke::new(2.0, VIEN_TAB_CHON));
    } else if ph.hovered() {
        ui.painter().rect_filled(r, 0.0, crate::giao_dien::chu_de::NUT_HOVER);
    }
    let x_chu = if mui { r.left() + 14.0 } else { r.left() + 10.0 };
    ui.painter().text(egui::pos2(x_chu, r.center().y), egui::Align2::LEFT_CENTER, chu, font, CHU);
    if mui {
        bieu_tuong::ve(ui.painter(), Rect::from_center_size(egui::pos2(r.right() - 16.0, r.center().y), egui::vec2(11.0, 11.0)), BieuTuong::ChevronXuong, CHU_PHU);
    }
    ph
}

/// Rộng menu lọc "Tất cả ▾".
pub(crate) const RONG_MENU_LOC: f32 = 156.0;

/// Một mục của menu lọc: icon nét mảnh, chữ, đang chọn (✓ cuối dòng), có vạch ngăn trước mục.
pub(crate) struct MucLoc {
    pub icon: BieuTuong,
    pub chu: String,
    pub dang_chon: bool,
    pub ngan_truoc: bool,
}

/// Menu thả xuống gắn vào `tab` (tab lọc có ▾). Trả chỉ số mục vừa bấm (menu tự đóng).
pub(crate) fn menu_loc(tab: &egui::Response, muc: &[MucLoc]) -> Option<usize> {
    let mut bam = None;
    egui::Popup::menu(tab).show(|ui| {
        for (i, m) in muc.iter().enumerate() {
            if m.ngan_truoc {
                ui.separator();
            }
            if muc_menu_icon(ui, m.icon, m.chu.as_str(), m.dang_chon, RONG_MENU_LOC).clicked() {
                bam = Some(i);
                ui.close();
            }
        }
    });
    bam
}
