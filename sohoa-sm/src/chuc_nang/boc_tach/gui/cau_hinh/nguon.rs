//! Cấu hình › Bóc tách › Nguồn văn bản: Máy tính luôn dùng được; kho đám mây (RustFS / MinIO, Amazon S3, Google Cloud
//! Storage) là danh sách kho đã đăng nhập dùng chung cho cả ứng dụng, quản lý ở Cấu hình › Kho đám mây. Chọn thư mục trên
//! kho làm ở ô Nguồn văn bản của màn Bóc tách.

use eframe::egui::{self, RichText};

use super::{buoc, dong, goi_y};
use crate::chung::cau_hinh::CauHinhBocTach;
use crate::chuc_nang::cau_hinh::gui as gc;
use crate::giao_dien::chu_de::{CHU, CHU_PHU};
use crate::chung::luu_tru_s3::kho_dang_nhap as kdn;
use crate::giao_dien::khung_hop as kh;

/// Dòng phụ của ô "Nguồn văn bản" trong sơ đồ luồng.
pub fn tom_tat(ch: &CauHinhBocTach) -> String {
    match ch.kho.len() {
        0 => "Máy tính".into(),
        n => format!("Máy tính · {n} kho"),
    }
}

/// Mục Nguồn văn bản. Trả `true` khi người dùng bấm sang mục Kho đám mây.
pub fn ve(ui: &mut egui::Ui, ch: &CauHinhBocTach) -> bool {
    let mut sang_kho = false;
    gc::the_tuy_bien(
        ui,
        |ui| buoc(ui, 1, "Kho đám mây"),
        |ui| {
            goi_y(ui, "Máy tính luôn dùng được. Muốn lấy văn bản từ RustFS / MinIO, Amazon S3 hay Google Cloud Storage: đăng nhập kho ở mục Kho đám mây (dùng chung với Scan Canon), rồi chọn kho ở ô Nguồn văn bản của màn Bóc tách và duyệt thư mục bằng chuột.");
            dong(ui, &format!("Kho đã đăng nhập ({})", ch.kho.len()), |ui| {
                if ch.kho.is_empty() {
                    ui.label(RichText::new("Chưa đăng nhập kho nào.").color(CHU_PHU));
                } else {
                    // Mỗi kho một dòng, tên đầy đủ (dài thì xuống dòng), kèm loại kho
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 3.0;
                        for k in &ch.kho {
                            let mut job = egui::text::LayoutJob::default();
                            let f = |mau| egui::TextFormat { font_id: egui::FontId::proportional(crate::giao_dien::chu_de::co(13.0)), color: mau, ..Default::default() };
                            job.append(&k.ten, 0.0, f(CHU));
                            job.append(&format!("  ·  {}", kdn::ten_loai(k.loai)), 0.0, f(CHU_PHU));
                            ui.add(egui::Label::new(job).wrap());
                        }
                    });
                }
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.add_space(16.0);
                if ui.add(kh::nut_chan("Quản lý kho đám mây…")).on_hover_text("Đăng nhập, kiểm tra, đổi tên, đăng xuất kho").clicked() {
                    sang_kho = true;
                }
            });
        },
    );
    ui.add_space(gc::KHE_THE);
    sang_kho
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chung::luu_tru_s3::kho_dang_nhap::KhoDangNhap;
    use crate::chung::luu_tru_s3::luu_tru::LoaiLuuTru;

    #[test]
    fn tom_tat_theo_so_kho() {
        let mut ch = CauHinhBocTach::default();
        assert_eq!(tom_tat(&ch), "Máy tính");
        ch.kho.push(KhoDangNhap { ma: "k1".into(), ten: "RustFS a".into(), loai: LoaiLuuTru::MinIo, dia_chi: "http://10.20.0.36:9000".into(), khong_liet_ke_bucket: false, lan_cuoi: None, goi_y_khoa: String::new() });
        assert_eq!(tom_tat(&ch), "Máy tính · 1 kho");
    }
}
