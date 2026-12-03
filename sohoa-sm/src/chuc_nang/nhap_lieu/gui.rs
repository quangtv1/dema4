//! Màn Nhaplieu.com: thanh công cụ (Quay lại, Tiến tới, Tải lại, Trang đầu, Mở bằng trình duyệt) + khung web chiếm phần
//! còn lại của màn + thanh đáy chung. Khung web tạo lần đầu vào màn và giữ sống khi rời màn (chỉ ẩn), nên trang đang
//! nhập dở và phiên đăng nhập còn nguyên khi quay lại.

use eframe::egui::{self, Color32, Sense, Stroke};
use wry::raw_window_handle::HasWindowHandle;

use super::core::khung_web::KhungWeb;
use super::core::{sang_diem_anh, thu_muc_web, TRANG_DAU};
use crate::giao_dien::rh::{CHU as MD_CHU, CHU_PHU as MD_CHU_PHU, VIEN as MD_VIEN, XAM as MD_NEN_DAY};
use crate::giao_dien::widget::nut;

pub(crate) const TIEU_DE: &str = "Nhaplieu.com (Giải pháp số Sao Mai)";

/// Cao thanh công cụ trên khung web.
const CAO_THANH: f32 = 40.0;

#[derive(Default)]
pub(crate) struct ManNhapLieu {
    khung: Option<KhungWeb>,
    /// Lỗi tạo khung web lần gần nhất (không tự thử lại mỗi khung hình; bấm "Thử lại").
    loi: Option<String>,
}

impl ManNhapLieu {
    /// Màn không hiện (đang ở màn khác, trang Cấu hình…): ẩn khung web, giữ trang đang mở.
    pub(crate) fn an(&mut self) {
        if let Some(k) = &mut self.khung {
            k.an();
        }
    }

    /// Đã tạo được khung web (test dùng).
    #[cfg(test)]
    pub(crate) fn co_khung(&self) -> bool {
        self.khung.is_some()
    }

    /// Vẽ cả vùng dưới thanh menu. `cua_so` = cửa sổ chính (cha của khung web); `hien` = false khi menu / hộp thoại của
    /// app đang đè lên vùng nội dung → ẩn khung web cho thấy menu / hộp (khung web luôn nằm trên phần egui vẽ).
    pub(crate) fn ve<W: HasWindowHandle>(&mut self, ui: &mut egui::Ui, cua_so: Option<&W>, hien: bool) {
        crate::giao_dien::chan_trang::ve(ui, false);
        egui::CentralPanel::default().frame(egui::Frame::new().fill(Color32::WHITE)).show(ui, |ui| {
            self.thanh_cong_cu(ui);
            let vung = ui.available_rect_before_wrap();
            ui.allocate_rect(vung, Sense::hover());
            if let Some(loi) = self.loi.clone() {
                self.an();
                self.ve_loi(ui, vung, &loi);
                return;
            }
            // Chữ chờ nằm dưới khung web: thấy được tới khi trang đầu tiên vẽ xong
            ui.painter().text(vung.center(), egui::Align2::CENTER_CENTER, "Đang mở v2.nhaplieu.com…", egui::FontId::proportional(14.0), MD_CHU_PHU);
            let khung = sang_diem_anh((vung.min.x, vung.min.y), (vung.width(), vung.height()), ui.ctx().pixels_per_point());
            match (&mut self.khung, hien) {
                (Some(k), true) => k.hien_tai(khung),
                (Some(k), false) => k.an(),
                (None, true) => {
                    let tao = match cua_so {
                        Some(w) => KhungWeb::tao(w, TRANG_DAU, thu_muc_web(), khung),
                        None => Err("không lấy được cửa sổ ứng dụng".into()),
                    };
                    match tao {
                        Ok(k) => self.khung = Some(k),
                        Err(e) => self.loi = Some(e),
                    }
                }
                (None, false) => {}
            }
        });
    }

    fn thanh_cong_cu(&mut self, ui: &mut egui::Ui) {
        let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), CAO_THANH), Sense::hover());
        ui.painter().rect_filled(r, 0.0, MD_NEN_DAY);
        ui.painter().hline(r.x_range(), r.bottom() - 0.5, Stroke::new(1.0, MD_VIEN));
        let mut con = ui.new_child(egui::UiBuilder::new().max_rect(r.shrink2(egui::vec2(12.0, 7.0))).layout(egui::Layout::left_to_right(egui::Align::Center)));
        con.label(egui::RichText::new("Nhaplieu.com").strong().color(MD_CHU).size(14.0));
        con.add_space(12.0);
        let co_khung = self.khung.is_some();
        if con.add_enabled(co_khung, nut("Quay lại")).on_hover_text("Về trang trước trong khung web").clicked() {
            if let Some(k) = &self.khung {
                k.quay_lai();
            }
        }
        if con.add_enabled(co_khung, nut("Tiến tới")).clicked() {
            if let Some(k) = &self.khung {
                k.tien_toi();
            }
        }
        if con.add_enabled(co_khung, nut("Tải lại")).clicked() {
            if let Some(k) = &self.khung {
                k.tai_lai();
            }
        }
        if con.add_enabled(co_khung, nut("Trang đầu")).on_hover_text(TRANG_DAU).clicked() {
            if let Some(k) = &self.khung {
                k.mo(TRANG_DAU);
            }
        }
        con.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.add(nut("Mở bằng trình duyệt")).on_hover_text("Mở trang đang xem bằng trình duyệt của máy").clicked() {
                let url = self.khung.as_ref().and_then(KhungWeb::dia_chi).unwrap_or_else(|| TRANG_DAU.into());
                ui.ctx().open_url(egui::OpenUrl::new_tab(url));
            }
        });
    }

    /// Không tạo được khung web: báo lý do, cho thử lại hoặc mở bằng trình duyệt.
    fn ve_loi(&mut self, ui: &mut egui::Ui, vung: egui::Rect, loi: &str) {
        let o = egui::Rect::from_center_size(vung.center(), egui::vec2(vung.width().min(520.0), 170.0));
        ui.scope_builder(egui::UiBuilder::new().max_rect(o).layout(egui::Layout::top_down(egui::Align::Center)), |ui| {
            ui.label(egui::RichText::new("Không mở được trang Nhaplieu.com trong ứng dụng").strong().size(15.0).color(MD_CHU));
            ui.add_space(6.0);
            ui.label(egui::RichText::new(format!("Lý do: {loi}")).color(MD_CHU_PHU));
            #[cfg(windows)]
            ui.label(egui::RichText::new("Máy cần Microsoft Edge WebView2 Runtime (Windows 10 cũ có thể chưa có).").color(MD_CHU_PHU));
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.add_space(((ui.available_width() - 2.0 * 150.0 - 8.0) / 2.0).max(0.0));
                if ui.add(nut("Thử lại").min_size(egui::vec2(150.0, 28.0))).clicked() {
                    self.loi = None;
                }
                if ui.add(nut("Mở bằng trình duyệt").min_size(egui::vec2(150.0, 28.0))).clicked() {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(TRANG_DAU));
                }
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::kittest::Queryable;

    /// Cửa sổ giả không có handle (như khi chạy test / app chưa có cửa sổ thật).
    struct KhongCuaSo;
    impl HasWindowHandle for KhongCuaSo {
        fn window_handle(&self) -> Result<wry::raw_window_handle::WindowHandle<'_>, wry::raw_window_handle::HandleError> {
            Err(wry::raw_window_handle::HandleError::Unavailable)
        }
    }

    /// Màn trong harness có phông, màu của app; `hien` = khung web được phép hiện.
    fn harness(hien: bool) -> egui_kittest::Harness<'static, ManNhapLieu> {
        let mut da_cai = false;
        egui_kittest::Harness::builder().with_size(egui::vec2(1100.0, 700.0)).build_ui_state(
            move |ui, man: &mut ManNhapLieu| {
                if !std::mem::replace(&mut da_cai, true) {
                    crate::giao_dien::chu_de::cai_giao_dien(ui.ctx());
                }
                man.ve(ui, Some(&KhongCuaSo), hien);
            },
            ManNhapLieu::default(),
        )
    }

    #[test]
    fn khong_co_cua_so_thi_bao_loi_va_cho_mo_bang_trinh_duyet() {
        let mut h = harness(true);
        h.run_steps(2);
        assert!(!h.state().co_khung());
        h.get_by_label("Không mở được trang Nhaplieu.com trong ứng dụng");
        assert!(h.get_all_by_label("Mở bằng trình duyệt").count() >= 1);
        // Thử lại: xoá lỗi rồi tạo lại (vẫn lỗi vì không có cửa sổ) — không treo, không panic
        h.get_by_label("Thử lại").click();
        h.run_steps(3);
        h.get_by_label("Không mở được trang Nhaplieu.com trong ứng dụng");
    }

    #[test]
    fn dang_an_thi_khong_tao_khung() {
        let mut h = harness(false);
        h.run_steps(2);
        assert!(h.state().loi.is_none(), "chưa hiện thì chưa thử tạo khung web");
        h.get_by_label("Tải lại");
    }
}
