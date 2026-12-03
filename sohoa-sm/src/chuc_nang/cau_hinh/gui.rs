//! Trang **Cấu hình**: khung Red Hat (nền xám, cột trái và nội dung là các tấm trắng bo 16 cách nhau 8, nội dung trải
//! hết bề ngang) hoặc khung Cổ điển (cột trái xám nhạt, thẻ trắng viền mảnh trong cột nội dung) theo mẫu giao diện
//! đang chọn; nút Lưu trên đầu trang; có chế độ cửa sổ thu nhỏ.
//!
//! Module này giữ phần dùng chung cho thân các chức năng: thẻ (`the`), dòng `nhãn | ô` (`dong`), chữ gợi ý (`goi_y`),
//! công tắc (`cong_tac`: ô tích ở Cổ điển). Thân chỉ khác kiểu ở các hàm này, không nhân đôi nội dung.

pub mod du_lieu;
pub mod hop_cau_hinh;
pub mod khung;
pub mod phan;
pub mod thanh_nguong;
pub mod thuoc_kho;

use eframe::egui::{self, Color32, Margin, RichText, Stroke};

use crate::giao_dien::chu_de::{co, khung, la_co_dien, ChuDam, HO_FONT_DAM};
use crate::giao_dien::rh;

/// Bề rộng cột nội dung khi dựng riêng thân một chức năng (test, ảnh chụp); trang thật trải hết bề ngang.
#[cfg(test)]
pub const RONG_COT: f32 = 880.0;
/// Cột nhãn của dòng `nhãn | ô` (cỡ chữ Vừa); chỗ bố cục dùng `rong_nhan()` để theo cỡ chữ đang chọn.
pub const RONG_NHAN: f32 = 220.0;

/// Bề rộng cột nhãn theo cỡ chữ đang chọn.
pub fn rong_nhan() -> f32 {
    khung(RONG_NHAN)
}
/// Khoảng cách giữa các thẻ.
pub const KHE_THE: f32 = rh::KHE_TAM;

pub const CHU: Color32 = rh::CHU;
pub const CHU_PHU: Color32 = rh::CHU_PHU;
#[cfg(test)]
pub const NEN_TRANG: Color32 = rh::NEN;
pub const KE_DONG: Color32 = rh::VIEN_NHAT;
pub const CAM_CHU: Color32 = Color32::from_rgb(0x73, 0x48, 0x0B);
pub const CAM_NEN: Color32 = Color32::from_rgb(0xFF, 0xF4, 0xCC);

/// Màu của khung Cổ điển: viền thẻ, kẻ dòng, chữ phụ, nền cột trái.
pub(crate) mod co_dien {
    use eframe::egui::Color32;

    pub const VIEN_THE: Color32 = Color32::from_rgb(0xE5, 0xE7, 0xEB);
    pub const KE_DONG: Color32 = Color32::from_rgb(0xF0, 0xF1, 0xF3);
    pub const CHU: Color32 = crate::giao_dien::chu_de::MD_CHU;
    pub const CHU_PHU: Color32 = crate::giao_dien::chu_de::MD_CHU_PHU;
}

/// Nhãn phạm vi lưu của thẻ (góc phải tiêu đề thẻ).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pham {
    /// Lưu cùng vùng của thư mục đang mở (Xóa ghim).
    ThuMuc,
    /// Áp dụng cho mọi thư mục.
    Chung,
}

/// Thẻ = tấm trắng bo 16: tiêu đề 16 đậm (+ ⓘ `giai_thich`, + nhãn `pham`), rồi các dòng.
pub fn the(ui: &mut egui::Ui, tieu_de: &str, giai_thich: Option<&str>, pham: Option<Pham>, noi_dung: impl FnOnce(&mut egui::Ui)) {
    the_tuy_bien(
        ui,
        |ui| {
            if la_co_dien(ui.ctx()) {
                ui.label(RichText::new(tieu_de).size(co(14.0)).color(co_dien::CHU).dam());
            } else {
                ui.label(RichText::new(tieu_de).font(rh::dam(16.0)).color(CHU));
            }
            if let Some(g) = giai_thich {
                crate::giao_dien::bieu_tuong::thong_tin(ui, g);
            }
            if let Some(p) = pham {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| nhan_pham(ui, p));
            }
        },
        noi_dung,
    );
}

/// Như `the` nhưng dòng tiêu đề do nơi gọi vẽ (biểu tượng, vòng số bước, liên kết bên phải…); khung, lề, khoảng cách giống nhau.
pub fn the_tuy_bien(ui: &mut egui::Ui, tieu_de: impl FnOnce(&mut egui::Ui), noi_dung: impl FnOnce(&mut egui::Ui)) {
    let cd = la_co_dien(ui.ctx());
    // Cổ điển: thẻ trắng viền mảnh, góc gần vuông, kẻ ngang dưới tiêu đề; Red Hat: tấm trắng bo theo cấu hình
    let khung_the = if cd {
        egui::Frame::new().fill(Color32::WHITE).stroke(Stroke::new(1.0, co_dien::VIEN_THE)).corner_radius(3).inner_margin(Margin { left: 16, right: 16, top: 12, bottom: 6 })
    } else {
        egui::Frame::new().fill(Color32::WHITE).corner_radius(rh::bo_tam() as u8).inner_margin(Margin { left: 24, right: 24, top: 16, bottom: 10 })
    };
    khung_the.show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 0.0;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = if cd { 6.0 } else { 8.0 };
            tieu_de(ui);
        });
        ui.add_space(6.0);
        if cd {
            ui.painter().hline(ui.max_rect().x_range(), ui.cursor().top(), Stroke::new(1.0, co_dien::KE_DONG));
        }
        ui.spacing_mut().interact_size.y = rh::cao(ui.ctx(), 26.0);
        noi_dung(ui);
    });
    ui.add_space(if cd { khung(14.0) } else { KHE_THE });
}

/// Nhãn "theo thư mục" / "chung" bo tròn.
pub fn nhan_pham(ui: &mut egui::Ui, p: Pham) {
    let nhan = crate::giao_dien::chu_de::nhan(ui.ctx());
    let (chu, nen, mau, tip) = match p {
        Pham::ThuMuc => ("theo thư mục", nhan.nhat, nhan.dam, "Lưu cùng vùng của thư mục đang mở"),
        Pham::Chung if la_co_dien(ui.ctx()) => ("chung", Color32::from_rgb(0xF1, 0xF5, 0xF9), Color32::from_rgb(0x47, 0x55, 0x69), "Áp dụng cho mọi thư mục"),
        Pham::Chung => ("chung", rh::NEN, rh::CHU_VUA, "Áp dụng cho mọi thư mục"),
    };
    let phong = if la_co_dien(ui.ctx()) { egui::FontId::new(co(11.5), egui::FontFamily::Name(HO_FONT_DAM.into())) } else { rh::dam(12.0) };
    let g = ui.painter().layout_no_wrap(chu.to_string(), phong, mau);
    let (o, ph) = ui.allocate_exact_size(g.size() + egui::vec2(20.0, 6.0), egui::Sense::hover());
    ui.painter().rect_filled(o, o.height() / 2.0, nen);
    ui.painter().galley(o.min + egui::vec2(10.0, 3.0), g, mau);
    ph.on_hover_text(tip);
}

/// Dòng `nhãn | ô` (lưới 220 px + phần còn lại), kẻ mảnh phía trên (trừ dòng đầu thẻ: `dau = true`).
pub fn dong(ui: &mut egui::Ui, dau: bool, nhan: impl FnOnce(&mut egui::Ui), o: impl FnOnce(&mut egui::Ui)) {
    let cd = la_co_dien(ui.ctx());
    if !dau {
        let y = ui.cursor().top();
        ui.painter().hline(ui.max_rect().x_range(), y, Stroke::new(1.0, if cd { co_dien::KE_DONG } else { KE_DONG }));
    }
    // Mật độ Gọn: đệm trên / dưới dòng thấp hơn
    let dem = rh::cao(ui.ctx(), if cd { 8.0 } else { 10.0 });
    ui.add_space(dem);
    ui.horizontal(|ui| {
        // Ô bắt đầu đúng cột `RONG_NHAN + 12` (thẳng với chữ gợi ý bên dưới)
        let khe = std::mem::replace(&mut ui.spacing_mut().item_spacing.x, 0.0);
        ui.allocate_ui_with_layout(egui::vec2(rong_nhan(), rh::cao(ui.ctx(), 26.0)), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.set_min_width(rong_nhan());
            ui.spacing_mut().item_spacing.x = 6.0;
            nhan(ui);
        });
        ui.add_space(12.0);
        ui.spacing_mut().item_spacing.x = khe;
        o(ui);
    });
    ui.add_space(dem);
}

/// Chữ gợi ý 12 xám dưới dòng, thẳng cột ô (sau cột nhãn).
pub fn goi_y(ui: &mut egui::Ui, chu: &str, mau: Option<Color32>) {
    let cd = la_co_dien(ui.ctx());
    ui.add_space(if cd { -4.0 } else { -6.0 });
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.add_space(rong_nhan() + 12.0);
        let chu_phu = if cd { co_dien::CHU_PHU } else { CHU_PHU };
        ui.add(egui::Label::new(RichText::new(chu).size(co(if cd { 11.5 } else { 12.0 })).color(mau.unwrap_or(chu_phu))).wrap());
    });
    ui.add_space(if cd { 8.0 } else { 10.0 });
}

/// Công tắc bật / tắt: công tắc trượt ở Red Hat, ô tích ở Cổ điển (rẽ trong `rh::cong_tac`). `ten` = tên trợ năng.
pub fn cong_tac(ui: &mut egui::Ui, bat: &mut bool, ten: &str) -> egui::Response {
    rh::cong_tac(ui, bat, ten)
}
