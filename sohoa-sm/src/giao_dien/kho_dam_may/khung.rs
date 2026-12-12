//! Khung chung của hai hộp về kho (Đăng nhập kho, Chọn thư mục trên kho): mẫu Red Hat dùng hộp của `hop_thuc_hien`,
//! mẫu Cổ điển dùng hộp `khung_hop`; ô nhập, hàng nhãn + ô và ghi chú theo từng mẫu.

use eframe::egui::{self, Color32, Margin, RichText};

use crate::giao_dien::chu_de::{self, khung};
use crate::giao_dien::hop_thuc_hien::{self as ht, KieuNutHop, NutHop};
use crate::giao_dien::khung_hop as kh;
use crate::giao_dien::rh;

/// Bề rộng hộp (bằng hộp chuẩn của mẫu Red Hat).
pub(super) const RONG_HOP: f32 = ht::RONG_HOP;

/// Nút ở chân hộp, liệt kê từ trái sang phải. `bat` = false: khoá nút (mẫu Red Hat chỉ làm mờ ở nơi xử lý kết quả).
pub(super) struct NutKho<'a> {
    pub nhan: &'a str,
    pub chinh: bool,
    pub bat: bool,
}

impl<'a> NutKho<'a> {
    pub fn chinh(nhan: &'a str, bat: bool) -> Self {
        Self { nhan, chinh: true, bat }
    }

    pub fn phu(nhan: &'a str) -> Self {
        Self { nhan, chinh: false, bat: true }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Viec {
    /// Nút thứ `i` (theo thứ tự đã truyền, và đang bật).
    Nut(usize),
    /// ✕ hoặc Esc.
    Dong,
}

pub(super) fn la_red_hat(ctx: &egui::Context) -> bool {
    crate::giao_dien::bang_kieu::bang(ctx).la_red_hat
}

/// Vẽ hộp: `than(ui, la_red_hat)` là phần thân, `ghi_chu` chữ nhỏ ở chân (có thể rỗng).
pub(super) fn hop(ctx: &egui::Context, id: &'static str, tieu_de: &str, than: impl FnOnce(&mut egui::Ui, bool), ghi_chu: &str, nut: &[NutKho]) -> Option<Viec> {
    if la_red_hat(ctx) {
        let ds: Vec<NutHop> = nut.iter().map(|n| NutHop::moi(n.nhan, if n.chinh { KieuNutHop::Chinh } else { KieuNutHop::Vien })).collect();
        return match ht::hop(ctx, id, tieu_de, |ui| than(ui, true), ghi_chu, &ds)? {
            ht::KetQuaHop::Nut(i) if nut.get(i).is_some_and(|n| n.bat) => Some(Viec::Nut(i)),
            ht::KetQuaHop::Nut(_) => None,
            ht::KetQuaHop::Dong => Some(Viec::Dong),
        };
    }
    let mut viec = None;
    let ph = kh::hop(ctx, id, RONG_HOP, tieu_de, |ui| {
        egui::Frame::new().inner_margin(Margin::symmetric(16, 12)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
            ui.spacing_mut().interact_size.y = khung(24.0);
            for kieu in [egui::TextStyle::Body, egui::TextStyle::Button] {
                ui.style_mut().text_styles.insert(kieu, egui::FontId::proportional(chu_de::co(12.0)));
            }
            than(ui, false);
        });
        kh::chan(ui, |ui| {
            if !ghi_chu.is_empty() {
                ui.label(RichText::new(ghi_chu).size(chu_de::co(11.5)).color(chu_de::CHU_PHU));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                for (i, n) in nut.iter().enumerate().rev() {
                    let b = if n.chinh { kh::nut_chan_mau(n.nhan, chu_de::XANH_COBALT) } else { kh::nut_chan(n.nhan) };
                    if ui.add_enabled(n.bat, b).clicked() {
                        viec = Some(Viec::Nut(i));
                    }
                }
            });
        });
    });
    viec.or(ph.should_close().then_some(Viec::Dong))
}

/// Ô nhập một dòng theo mẫu.
pub(super) fn o_nhap(la_rh: bool, s: &mut String) -> egui::TextEdit<'_> {
    if la_rh {
        egui::TextEdit::singleline(s).font(rh::chu(13.5)).margin(Margin::symmetric(10, 6)).align(egui::Align2::LEFT_CENTER)
    } else {
        kh::o_nhap(s)
    }
}

/// Cao một ô nhập theo mẫu.
pub(super) fn cao_o(ctx: &egui::Context, la_rh: bool) -> f32 {
    if la_rh { rh::cao(ctx, 32.0) } else { khung(24.0) }
}

/// Màu chữ phụ theo mẫu.
pub(super) fn mau_phu(la_rh: bool) -> Color32 {
    if la_rh { rh::CHU_PHU } else { chu_de::CHU_PHU }
}

pub(super) fn mau_loi(la_rh: bool) -> Color32 {
    if la_rh { rh::DO } else { chu_de::DO }
}

/// Màu báo thành công theo mẫu.
pub(super) fn mau_ok(la_rh: bool) -> Color32 {
    if la_rh { rh::XANH_LA } else { chu_de::XANH_LA }
}

pub(super) fn mau_chinh(la_rh: bool) -> Color32 {
    if la_rh { rh::CHU } else { chu_de::CHU }
}

/// Chữ thường cỡ theo mẫu.
pub(super) fn chu(la_rh: bool, s: &str, mau: Color32) -> RichText {
    if la_rh { RichText::new(s).font(rh::chu(13.5)).color(mau) } else { RichText::new(s).size(chu_de::co(12.0)).color(mau) }
}

/// Một hàng: nhãn xám rộng cố định bên trái, nội dung bên phải.
pub(super) fn truong(ui: &mut egui::Ui, la_rh: bool, nhan: &str, noi_dung: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 12.0;
        let w = khung(if la_rh { 110.0 } else { 104.0 });
        ui.allocate_ui(egui::vec2(w, 0.0), |ui| {
            ui.set_width(w);
            if !nhan.is_empty() {
                ui.label(chu(la_rh, nhan, mau_phu(la_rh)));
            }
        });
        ui.vertical(|ui| {
            ui.set_width(ui.available_width());
            noi_dung(ui);
        });
    });
}

/// Ghi chú nhỏ, tự xuống dòng.
pub(super) fn ghi_chu(ui: &mut egui::Ui, la_rh: bool, s: &str, mau: Color32) {
    let co = if la_rh { 12.5 } else { chu_de::co(11.5) };
    ui.add(egui::Label::new(RichText::new(s).size(co).color(mau)).wrap());
}

/// Cỡ chữ của danh sách theo mẫu.
pub(super) fn font_hang(la_rh: bool) -> egui::FontId {
    if la_rh { rh::chu(13.5) } else { egui::FontId::proportional(chu_de::co(12.0)) }
}

/// Nút nhỏ trong thân hộp: mẫu Red Hat là nút viên thuốc viền xám (icon nét tuỳ chọn), Cổ điển là nút thường.
pub(super) fn nut(ui: &mut egui::Ui, la_rh: bool, nhan: &str, icon: Option<&str>, bat: bool) -> egui::Response {
    if !la_rh {
        return ui.add_enabled(bat, egui::Button::new(nhan));
    }
    let f = rh::dam(13.0);
    let rong = rh::rong_nut(ui.painter(), nhan, &f, icon.map(|_| 14.0), 12.0);
    let (r, _) = ui.allocate_exact_size(egui::vec2(rong, rh::cao(ui.ctx(), 30.0)), egui::Sense::hover());
    rh::nut(ui, r, ui.next_auto_id().with(("kho_nut", nhan)), nhan, icon.map(|k| (k, 14.0)), f, rh::KieuNut::Vien, bat)
}
