//! Bảng kiểu của màn làm việc theo mẫu giao diện: màu nền, tấm, viền, bo góc, khe giữa các khối, nút chính.
//! Màn làm việc giữ một bố cục cho cả hai mẫu; chỉ đọc giá trị ở đây để ra kiểu Red Hat Console hay Cổ điển.

use eframe::egui::{self, Color32};

use crate::giao_dien::chu_de::{self, MauGiaoDien};

const fn rgb(c: u32) -> Color32 {
    Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct BangKieu {
    /// Nền vùng làm việc (sau các tấm).
    pub nen: Color32,
    /// Nền một khối (tấm).
    pub tam: Color32,
    /// Viền khối; Red Hat không viền (trong suốt).
    pub vien: Color32,
    /// Bo góc khối.
    pub bo_tam: f32,
    /// Khe giữa các khối và lề quanh vùng làm việc.
    pub khe: f32,
    /// Bo góc nút; Red Hat = viên thuốc.
    pub bo_nut: f32,
    /// Nút chính: nền, chữ.
    pub nut_chinh: Color32,
    pub chu_nut_chinh: Color32,
    pub chu: Color32,
    pub chu_phu: Color32,
    /// Đường kẻ nhạt trong khối (dưới thanh tab, trên thanh dưới).
    pub vien_nhat: Color32,
    /// Nền vùng lưới trang trong khối: Red Hat xám nhạt, Cổ điển trắng.
    pub nen_luoi: Color32,
    /// Mẫu Red Hat Console (khối bo tròn, phông Red Hat); false = Cổ điển.
    pub la_red_hat: bool,
}

pub(crate) const BANG_RED_HAT: BangKieu = BangKieu {
    nen: rgb(0xf0f0f0),
    tam: Color32::WHITE,
    vien: Color32::TRANSPARENT,
    bo_tam: 16.0,
    khe: 8.0,
    bo_nut: 999.0,
    nut_chinh: rgb(0x0066cc),
    chu_nut_chinh: Color32::WHITE,
    chu: rgb(0x151515),
    chu_phu: rgb(0x6a6e73),
    vien_nhat: rgb(0xe0e0e0),
    nen_luoi: rgb(0xe8e8e8),
    la_red_hat: true,
};

pub(crate) const BANG_CO_DIEN: BangKieu = BangKieu {
    nen: chu_de::NEN,
    tam: Color32::WHITE,
    vien: chu_de::VIEN_NHAT,
    bo_tam: 0.0,
    khe: 0.0,
    bo_nut: 3.0,
    nut_chinh: chu_de::XANH_LA,
    chu_nut_chinh: Color32::WHITE,
    chu: chu_de::CHU,
    chu_phu: chu_de::CHU_PHU,
    vien_nhat: chu_de::VIEN_NHAT,
    nen_luoi: Color32::WHITE,
    la_red_hat: false,
};

/// Bảng kiểu của mẫu giao diện đang dùng.
pub(crate) fn bang(ctx: &egui::Context) -> &'static BangKieu {
    match chu_de::hien_tai(ctx).mau {
        MauGiaoDien::RedHat => &BANG_RED_HAT,
        MauGiaoDien::CoDien => &BANG_CO_DIEN,
    }
}

/// Vẽ một khối (tấm) theo bảng kiểu: nền, bo góc, viền, lề trong `le`. `lap_day` = khối choán hết chỗ còn lại của `ui`
/// (cột, vùng duyệt); không thì chỉ rộng hết bề ngang và cao theo nội dung (thanh trên, thanh dưới).
pub(crate) fn tam<R>(ui: &mut egui::Ui, bang: &BangKieu, le: egui::Margin, lap_day: bool, noi_dung: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let vien = if bang.vien.a() == 0 { egui::Stroke::NONE } else { egui::Stroke::new(1.0, bang.vien) };
    egui::Frame::new()
        .fill(bang.tam)
        .corner_radius(if bang.la_red_hat { crate::giao_dien::chu_de::bo_tam() } else { bang.bo_tam })
        .stroke(vien)
        .inner_margin(le)
        .show(ui, |ui| {
            if lap_day {
                ui.set_min_size(ui.available_size());
            } else {
                ui.set_width(ui.available_width());
            }
            noi_dung(ui)
        })
        .inner
}
