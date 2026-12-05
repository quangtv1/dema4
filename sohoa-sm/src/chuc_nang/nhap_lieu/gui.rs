//! Màn Nhaplieu.com: thanh công cụ (Quay lại, Tiến tới, Tải lại, Trang đầu, Mở bằng trình duyệt) + khung web chiếm phần
//! còn lại của màn + thanh đáy chung. Khung web tạo lần đầu vào màn và giữ sống khi rời màn (chỉ ẩn), nên trang đang
//! nhập dở và phiên đăng nhập còn nguyên khi quay lại.
//! Nút "Máy chủ: …" chọn mở bản online, máy chủ nội bộ trong mạng LAN (`http://<IP>:<cổng>`, có dò tự động) hoặc
//! cho chính máy này làm máy chủ (tải mã nguồn từ GitHub, chạy bằng Docker Desktop; máy chủ chạy độc lập với app —
//! xem `core/may_chu_noi_bo.rs`, `gui/chon_may_chu.rs`).

mod chon_may_chu;

use std::sync::Arc;

use eframe::egui::{self, Color32, Sense, Stroke};
use wry::raw_window_handle::HasWindowHandle;

use super::core::khung_web::KhungWeb;
use super::core::may_chu::CaiDat;
use super::core::may_chu_noi_bo::{CauHinhMayChu, ThuMuc, CONG_WEB_MAC_DINH};
use super::core::quan_ly::{QuanLyMayChu, TrangThai};
use super::core::{sang_diem_anh, thu_muc_web};
use chon_may_chu::SuaMayChu;
use crate::giao_dien::rh::{CHU as MD_CHU, CHU_PHU as MD_CHU_PHU, VIEN as MD_VIEN, XAM as MD_NEN_DAY};
use crate::giao_dien::widget::nut;

pub(crate) const TIEU_DE: &str = "Nhaplieu.com (Giải pháp số Sao Mai)";

/// Cao thanh công cụ trên khung web.
const CAO_THANH: f32 = 40.0;

pub(crate) struct ManNhapLieu {
    khung: Option<KhungWeb>,
    /// Lỗi tạo khung web lần gần nhất (không tự thử lại mỗi khung hình; bấm "Thử lại").
    loi: Option<String>,
    /// Máy chủ đang dùng (nhớ giữa các lần mở app).
    cd: CaiDat,
    /// Đang mở khung chọn máy chủ (khung web ẩn trong lúc này).
    sua: Option<SuaMayChu>,
    /// Máy chủ Nhập liệu chạy trên chính máy này.
    ql: QuanLyMayChu,
    /// Cấu hình máy chủ trên máy này (đọc khi cần: tài khoản quản trị, nguồn mã…).
    cd_may: Option<CauHinhMayChu>,
    /// Tự hỏi Docker trạng thái máy chủ khi cần (test tắt để không chạy `docker`).
    tu_kiem: bool,
    /// Cổng máy chủ trên máy này mà khung web đã mở (máy chủ vừa lên → mở lại trang).
    da_mo_cong: Option<u16>,
}

impl Default for ManNhapLieu {
    fn default() -> Self {
        // Test không đụng tới thư mục máy chủ thật
        let td = if cfg!(test) { ThuMuc(std::env::temp_dir().join(format!("dema4_nl_maychu_{}", std::process::id()))) } else { ThuMuc::mac_dinh() };
        Self { khung: None, loi: None, cd: CaiDat::doc(), sua: None, ql: QuanLyMayChu::moi(td), cd_may: None, tu_kiem: !cfg!(test), da_mo_cong: None }
    }
}

/// Đánh thức giao diện từ luồng nền.
fn danh_thuc(ctx: &egui::Context) -> Arc<dyn Fn() + Send + Sync> {
    let ctx = ctx.clone();
    Arc::new(move || ctx.request_repaint())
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

    /// Gọi mỗi khung hình từ app (ở mọi màn): máy này làm máy chủ thì hỏi Docker trạng thái máy chủ một lần lúc mở
    /// app (máy chủ chạy độc lập, không tự bật: người dùng đã tắt thì để tắt).
    pub(crate) fn nhip(&mut self, ctx: &egui::Context) {
        if self.cd.lam_may_chu {
            self.kiem_tra_lan_dau(ctx);
        }
    }

    fn kiem_tra_lan_dau(&mut self, ctx: &egui::Context) {
        if self.tu_kiem && !self.ql.da_khoi_dong() {
            self.ql.kiem_tra(danh_thuc(ctx));
        }
    }

    /// Cổng web của máy chủ trên máy này.
    fn cong_may_nay(&self) -> u16 {
        match self.ql.trang_thai() {
            TrangThai::DangChay { cong, .. } => cong,
            _ => self.cd_may.as_ref().map_or(CONG_WEB_MAC_DINH, CauHinhMayChu::cong),
        }
    }

    fn trang_dau(&self) -> String {
        self.cd.trang_dau(self.cong_may_nay())
    }

    /// Mở khung chọn máy chủ.
    fn mo_chon_may_chu(&mut self) {
        self.sua = Some(SuaMayChu::tu(&self.cd));
    }

    /// Lưu lựa chọn máy chủ và mở trang đầu của máy chủ mới trong khung web.
    fn dung_may_chu(&mut self, cd: CaiDat, ctx: &egui::Context) {
        cd.ghi();
        // Chuyển sang máy chủ khác không tắt máy chủ trên máy này: nó chạy độc lập, có thể đang phục vụ máy khác
        self.cd = cd;
        self.sua = None;
        self.loi = None;
        self.da_mo_cong = None;
        if self.cd.lam_may_chu {
            let tt = self.ql.trang_thai();
            if matches!(tt, TrangThai::DaCai { .. }) {
                self.ql.bat_dau(danh_thuc(ctx));
            } else {
                self.kiem_tra_lan_dau(ctx);
            }
            return; // khung web mở trang khi máy chủ đã lên (xem `ve`)
        }
        if let Some(k) = &self.khung {
            k.mo(&self.trang_dau());
        }
    }

    /// Vẽ cả vùng dưới thanh menu. `cua_so` = cửa sổ chính (cha của khung web); `hien` = false khi menu / hộp thoại của
    /// app đang đè lên vùng nội dung → ẩn khung web cho thấy menu / hộp (khung web luôn nằm trên phần egui vẽ).
    pub(crate) fn ve<W: HasWindowHandle>(&mut self, ui: &mut egui::Ui, cua_so: Option<&W>, hien: bool) {
        crate::giao_dien::chan_trang::ve(ui, false);
        egui::CentralPanel::default().frame(egui::Frame::new().fill(Color32::WHITE)).show(ui, |ui| {
            self.thanh_cong_cu(ui);
            let vung = ui.available_rect_before_wrap();
            ui.allocate_rect(vung, Sense::hover());
            if self.sua.is_some() {
                self.an();
                self.ve_chon_may_chu(ui, vung);
                return;
            }
            if let Some(loi) = self.loi.clone() {
                self.an();
                self.ve_loi(ui, vung, &loi);
                return;
            }
            if self.cd.lam_may_chu {
                // Máy này làm máy chủ: chưa chạy thì hiện bảng trạng thái (cài / bật), chạy rồi mới mở khung web
                let Some(cong) = self.ql.trang_thai().dang_chay() else {
                    self.an();
                    self.ve_bang_may_nay(ui, vung);
                    return;
                };
                if self.da_mo_cong != Some(cong) {
                    if let Some(k) = &self.khung {
                        k.mo(&self.trang_dau());
                        self.da_mo_cong = Some(cong);
                    }
                }
            }
            // Chữ chờ nằm dưới khung web: thấy được tới khi trang đầu tiên vẽ xong
            let cho = if self.cd.lam_may_chu {
                "Đang mở máy chủ trên máy này…".to_string()
            } else if self.cd.la_noi_bo() {
                format!("Đang mở máy chủ nội bộ {}…", self.cd.nhan())
            } else {
                "Đang mở v2.nhaplieu.com…".to_string()
            };
            ui.painter().text(vung.center(), egui::Align2::CENTER_CENTER, cho, egui::FontId::proportional(14.0), MD_CHU_PHU);
            let khung = sang_diem_anh((vung.min.x, vung.min.y), (vung.width(), vung.height()), ui.ctx().pixels_per_point());
            match (&mut self.khung, hien) {
                (Some(k), true) => k.hien_tai(khung),
                (Some(k), false) => k.an(),
                (None, true) => {
                    let tao = match cua_so {
                        Some(w) => KhungWeb::tao(w, &self.trang_dau(), thu_muc_web(), khung),
                        None => Err("không lấy được cửa sổ ứng dụng".into()),
                    };
                    match tao {
                        Ok(k) => {
                            self.khung = Some(k);
                            if self.cd.lam_may_chu {
                                self.da_mo_cong = self.ql.trang_thai().dang_chay();
                            }
                        }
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
        let trang_dau = self.trang_dau();
        if con.add_enabled(co_khung, nut("Trang đầu")).on_hover_text(&trang_dau).clicked() {
            if let Some(k) = &self.khung {
                k.mo(&trang_dau);
            }
        }
        con.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.add(nut("Mở bằng trình duyệt")).on_hover_text("Mở trang đang xem bằng trình duyệt của máy").clicked() {
                let url = self.khung.as_ref().and_then(KhungWeb::dia_chi).unwrap_or_else(|| trang_dau.clone());
                ui.ctx().open_url(egui::OpenUrl::new_tab(url));
            }
            let nhan = format!("Máy chủ: {}", self.cd.nhan());
            if ui.add_enabled(self.sua.is_none(), nut(&nhan)).on_hover_text("Chọn bản online, máy chủ nội bộ trong mạng LAN, hoặc cho máy này làm máy chủ").clicked() {
                self.mo_chon_may_chu();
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
                    ui.ctx().open_url(egui::OpenUrl::new_tab(self.trang_dau()));
                }
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::kittest::{NodeT, Queryable};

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
    fn chon_may_chu_noi_bo_roi_luu() {
        let mut h = harness(false);
        h.run_steps(2);
        h.get_by_label("Máy chủ: Online").click();
        h.run_steps(2);
        h.get_by_label("Máy chủ Nhaplieu.com");
        h.get_by_label("Máy chủ nội bộ trong mạng LAN").click();
        h.run_steps(2);
        // Lưu khi địa chỉ trống → báo lỗi, chưa đổi máy chủ
        h.get_by_label("Lưu và mở").click();
        h.run_steps(2);
        assert!(!h.state().cd.la_noi_bo());
        assert!(h.query_all_by_label_contains("Nhập địa chỉ máy chủ").next().is_some(), "báo thiếu địa chỉ");
        h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Địa chỉ").click();
        h.run_steps(1);
        h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Địa chỉ").type_text("192.168.1.10:3000/admin");
        h.run_steps(2);
        h.get_by_label("Lưu và mở").click();
        h.run_steps(2);
        assert!(h.state().sua.is_none(), "đã đóng khung chọn");
        assert_eq!(h.state().cd.may_chu, "http://192.168.1.10:3000");
        assert_eq!(h.state().trang_dau(), "http://192.168.1.10:3000/");
        h.get_by_label("Máy chủ: 192.168.1.10:3000");
        // Quay về bản online
        h.get_by_label("Máy chủ: 192.168.1.10:3000").click();
        h.run_steps(2);
        h.get_by_label("Bản online (v2.nhaplieu.com)").click();
        h.run_steps(2); // phần máy chủ nội bộ thu lại → nút Lưu dịch lên
        h.get_by_label("Lưu và mở").click();
        h.run_steps(2);
        assert!(!h.state().cd.la_noi_bo());
        assert!(h.state().sua.is_none());
    }

    #[test]
    fn chon_may_nay_lam_may_chu_khi_chua_cai() {
        let mut h = harness(false);
        h.run_steps(2);
        h.get_by_label("Máy chủ: Online").click();
        h.run_steps(2);
        h.get_by_label("Máy này làm máy chủ (cài Nhập liệu trên máy này)").click();
        h.run_steps(2);
        assert!(h.query_all_by_label_contains("Chưa cài máy chủ").next().is_some());
        // Chưa cài thì nút Bật bị khoá; nguồn mã có sẵn mặc định (repo + nhánh) nên cài được ngay
        assert!(h.get_by_label("Bật máy chủ").accesskit_node().is_disabled());
        assert!(!h.get_by_label("Cài đặt").accesskit_node().is_disabled());
        assert!(h.query_all_by_label_contains("local-lan").next().is_some(), "hiện nhánh mã nguồn sẽ tải");
        h.get_by_label("Lưu và mở").click();
        h.run_steps(2);
        assert!(h.state().cd.lam_may_chu);
        h.get_by_label("Máy chủ: Máy này");
        // Máy chủ chưa chạy → bảng trạng thái thay chỗ khung web, có lối chọn máy chủ khác
        h.get_by_label("Máy chủ Nhập liệu trên máy này");
        h.get_by_label("Chọn máy chủ khác").click();
        h.run_steps(2);
        h.get_by_label("Bản online (v2.nhaplieu.com)").click();
        h.run_steps(2);
        h.get_by_label("Lưu và mở").click();
        h.run_steps(2);
        assert!(!h.state().cd.lam_may_chu);
    }

    #[test]
    fn dang_an_thi_khong_tao_khung() {
        let mut h = harness(false);
        h.run_steps(2);
        assert!(h.state().loi.is_none(), "chưa hiện thì chưa thử tạo khung web");
        h.get_by_label("Tải lại");
    }
}
