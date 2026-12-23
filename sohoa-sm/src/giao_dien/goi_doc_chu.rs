//! Hàng tải gói đọc chữ tiếng Việt (PDF 2 lớp, nút PDF/A): Tải / Chọn file…, tiến độ + Huỷ, lỗi + Thử lại. Dùng chung
//! 1 lượt tải của cả app (`goi_mo_hinh_chu`), nên Cấu hình Tách, hộp xác nhận Tách và hộp Xem lớn cùng thấy 1 trạng thái.

use eframe::egui::{self, Color32, RichText};

use crate::chung::phan_tich::goi_mo_hinh_chu::{self, GOI_PDF_2_LOP};
use crate::chung::tai_mo_hinh::TrangThaiMoHinh;
use crate::giao_dien::chu_de;

/// Gói tiếng Việt đã có trên máy.
pub fn co_goi() -> bool {
    goi_mo_hinh_chu::co_goi(GOI_PDF_2_LOP)
}

/// Vẽ các nút tải / tiến độ theo trạng thái gói (không vẽ gì khi đã sẵn sàng). Trả `true` khi gói sẵn sàng.
pub fn hang_tai(ui: &mut egui::Ui, rong_tien_do: f32) -> bool {
    let tt = goi_mo_hinh_chu::trang_thai_goi(GOI_PDF_2_LOP);
    if matches!(tt, TrangThaiMoHinh::DangTai { .. } | TrangThaiMoHinh::KiemTra) {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(200));
    }
    ui.horizontal_wrapped(|ui| match &tt {
        TrangThaiMoHinh::SanSang => {}
        TrangThaiMoHinh::DangTai { da, tong } => {
            let ti = if *tong > 0 { *da as f32 / *tong as f32 } else { 0.0 };
            ui.add(egui::ProgressBar::new(ti).desired_width(rong_tien_do).text(format!("{:.1} / {:.1} MB", *da as f64 / 1e6, *tong as f64 / 1e6)));
            if ui.button("Huỷ").clicked() {
                goi_mo_hinh_chu::huy_tai();
            }
        }
        TrangThaiMoHinh::KiemTra => {
            ui.spinner();
            ui.label("Đang kiểm tra gói…");
        }
        k => {
            if let TrangThaiMoHinh::Loi(e) = k {
                ui.label(RichText::new(e).color(Color32::from_rgb(0xB0, 0x30, 0x20)).size(chu_de::co(12.0)));
            }
            let chu = if matches!(k, TrangThaiMoHinh::Loi(_)) { "Thử lại" } else { "Tải mô hình (~8 MB)" };
            if ui.button(chu).clicked() {
                goi_mo_hinh_chu::bat_dau_tai(GOI_PDF_2_LOP);
            }
            if ui.button("Chọn file…").on_hover_text("Nhập gói .zip đã tải sẵn (máy không có mạng)").clicked() {
                if let Some(p) = rfd::FileDialog::new().set_title("Chọn gói đọc chữ (.zip)").add_filter("Gói mô hình", &["zip"]).pick_file() {
                    goi_mo_hinh_chu::bat_dau_nhap(GOI_PDF_2_LOP, p);
                }
            }
        }
    });
    matches!(tt, TrangThaiMoHinh::SanSang)
}
