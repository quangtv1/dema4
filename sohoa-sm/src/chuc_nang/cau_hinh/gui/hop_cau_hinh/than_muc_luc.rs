//! Thân chức năng Sinh mục lục trong trang Cấu hình: nơi ghi, mẫu tên file, ghi đè, định dạng.

use eframe::egui;

use super::super::{dong, goi_y, the};
use super::{HopCauHinh, RONG_NUT_CHON};
use crate::chung::cau_hinh::LoiCauHinh;
use crate::giao_dien::bieu_tuong::thong_tin;
use crate::giao_dien::chu_de::DO;
use crate::giao_dien::khung_hop as kh;

impl HopCauHinh {
    pub(super) fn tab_muc_luc(&mut self, ui: &mut egui::Ui) {
        let loi = self.loi();
        the(ui, "File kết quả", None, None, |ui| {
            let m = &mut self.nhap.muc_luc;
            let mut focus_ra = false;
            dong(
                ui,
                true,
                |ui| {
                    ui.label("Thư mục ra");
                },
                |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let r = ui.add(kh::o_nhap(&mut m.thu_muc_ra).desired_width(ui.available_width() - RONG_NUT_CHON - 8.0).hint_text("trống = thư mục dữ liệu cạnh app")).on_hover_text("Thư mục ghi các file mục lục");
                    focus_ra = r.has_focus();
                    if ui.add(egui::Button::new("…").min_size(egui::vec2(RONG_NUT_CHON, crate::giao_dien::chu_de::khung(24.0)))).on_hover_text("Chọn thư mục").clicked() {
                        if let Some(p) = rfd::FileDialog::new().pick_folder() {
                            m.thu_muc_ra = p.display().to_string();
                        }
                    }
                },
            );
            if focus_ra || m.thu_muc_ra.trim().is_empty() {
                goi_y(ui, &format!("Trống: muc_luc{s}<tên file biên mục> trong thư mục dữ liệu của ứng dụng (mở bằng nút Mở thư mục sau khi sinh)", s = std::path::MAIN_SEPARATOR), None);
            }
            dong(
                ui,
                false,
                |ui| {
                    ui.label("Mẫu tên file");
                    thong_tin(ui, "Biến bất kỳ của mẫu trong {…}, vd {so_ho_so}. Ký tự cấm trong tên file được thay bằng _; trùng tên tự thêm _2, _3…");
                },
                |ui| {
                    ui.add(kh::o_nhap(&mut m.mau_ten).desired_width(ui.available_width())).on_hover_text("Mẫu tên file mục lục");
                },
            );
            if loi.contains(&LoiCauHinh::MauTenMucLuc) {
                goi_y(ui, "Nhập mẫu tên, vd MLHS_{so_ho_so}", Some(DO));
            } else {
                goi_y(ui, &format!("Vd: {}.docx", crate::chuc_nang::muc_luc::core::token::thay(&m.mau_ten, &|t| Some(if t == "so_ho_so" { "HS-01".into() } else { format!("<{t}>") }))), None);
            }
            dong(
                ui,
                false,
                |ui| {
                    ui.label("File đã có");
                },
                |ui| {
                    ui.spacing_mut().item_spacing.x = 18.0;
                    kh::o_radio(ui, &mut m.ghi_de, true, "Ghi đè");
                    kh::o_radio(ui, &mut m.ghi_de, false, "Bỏ qua");
                },
            );
            dong(
                ui,
                false,
                |ui| {
                    ui.label("Định dạng");
                },
                |ui| {
                    ui.spacing_mut().item_spacing.x = 18.0;
                    let mut docx = true;
                    ui.add_enabled_ui(false, |ui| kh::o_tick(ui, &mut docx, "DOCX"));
                    let mut pdf = false;
                    ui.add_enabled_ui(false, |ui| kh::o_tick(ui, &mut pdf, "Kèm PDF")).response.on_disabled_hover_text("Xuất PDF cần Word / LibreOffice — có ở bản sau");
                },
            );
        });
    }
}
