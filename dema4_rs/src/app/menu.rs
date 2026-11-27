//! Thanh menu đầu cửa sổ: Tệp tin, Chức năng, Cấu hình, Trợ giúp.

use eframe::egui::{self, Color32, Margin, Stroke, TextStyle};

use super::{Man, UngDungChinh};
use crate::giao_dien::chon_thu_muc::mo_bang_he_dieu_hanh;
use crate::giao_dien::chu_de::{CHU, NEN_TAB, VIEN_NHAT};

impl UngDungChinh {
    pub(super) fn thanh_menu(&mut self, ui: &mut egui::Ui) {
        let khoa = self.dang_chay();
        use crate::giao_dien::bieu_tuong::{atom_mau, BieuTuong};
        // Icon xám nét đơn ở đầu mỗi mục (lưới · bánh răng · dấu hỏi)
        let xam = Color32::from_gray(0x55);
        // Thanh menu như prototype: nền #F7F7F7, viền dưới, nút có mũi ▾ khi mở menu con
        let r = egui::Panel::top("menu").frame(egui::Frame::new().fill(NEN_TAB).inner_margin(Margin::symmetric(6, 1))).show(ui, |ui| {
            // Như prototype: chữ 13 px, mỗi mục đệm 12 px hai bên, icon cách chữ 6 px, cao 28 px
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.spacing_mut().icon_spacing = 6.0;
            ui.spacing_mut().button_padding = egui::vec2(12.0, 5.0);
            ui.spacing_mut().interact_size.y = 26.0;
            for kieu in [TextStyle::Body, TextStyle::Button] {
                ui.style_mut().text_styles.insert(kieu, egui::FontId::proportional(13.0));
            }
            egui::MenuBar::new().ui(ui, |ui| {
                // MenuBar đặt lại khoảng cách: đệm 12 px mỗi bên mục = 24 px giữa 2 mục, lề trái 12 px
                ui.spacing_mut().item_spacing.x = 24.0;
                ui.add_space(12.0);
                ui.add_enabled_ui(!khoa, |ui| {
                    egui::containers::menu::MenuButton::from_button(egui::Button::new((atom_mau(BieuTuong::ThuMuc, 14.0, xam), "Tệp tin", atom_mau(BieuTuong::MuiTenXuong, 13.0, CHU)))).ui(ui, |ui| self.menu_tep_tin(ui));
                })
                .response
                .on_disabled_hover_text("Đang chạy — dừng hoặc chờ xong");
                ui.add_enabled_ui(!khoa, |ui| {
                    egui::containers::menu::MenuButton::from_button(egui::Button::new((atom_mau(BieuTuong::MenuLuoi, 14.0, xam), "Chức năng", atom_mau(BieuTuong::MuiTenXuong, 13.0, CHU)))).ui(ui, |ui| {
                        use crate::giao_dien::bieu_tuong::{muc_menu_day, BieuTuong};
                        for (man, ten, icon) in [(Man::TrangChu, "Trang chủ", BieuTuong::TrangChu), (Man::Dem, "Đếm trang A4", BieuTuong::TaiLieu), (Man::Tach, "Tách văn bản", BieuTuong::Keo), (Man::MucLuc, "Sinh mục lục", BieuTuong::DanhSachSo), (Man::BocTach, "Bóc tách dữ liệu", BieuTuong::BocTach), (Man::XoaGhim, "Xóa ghim", BieuTuong::TaiLieu), (Man::ChuanTen, "Chuẩn hoá tên", BieuTuong::ChuanTen), (Man::Ky, "Ký văn bản", BieuTuong::But), (Man::Aip, "Đóng gói AIP", BieuTuong::GoiAip)] {
                            if muc_menu_day(ui, icon, ten, self.man == man, None, 190.0).clicked() {
                                self.chuyen_man(man);
                                ui.close();
                            }
                        }
                    });
                })
                .response
                .on_disabled_hover_text("Đang chạy — dừng hoặc chờ xong để đổi chức năng");
                let dang_mo = self.hop_cau_hinh.is_some();
                let cau_hinh = ui.add_enabled(!khoa, egui::Button::new((atom_mau(BieuTuong::BanhRang, 14.0, xam), "Cấu hình")).frame(false).selected(dang_mo)).on_disabled_hover_text("Đang chạy — dừng hoặc chờ xong để sửa Cấu hình");
                if cau_hinh.clicked() && !dang_mo {
                    use crate::chuc_nang::cau_hinh::gui::hop_cau_hinh::{HopCauHinh, TabCauHinh};
                    let tab = match self.man {
                        Man::Tach => TabCauHinh::Tach,
                        Man::MucLuc => TabCauHinh::MucLuc,
                        Man::BocTach => TabCauHinh::BocTach,
                        Man::XoaGhim => TabCauHinh::XoaGhim,
                        _ => TabCauHinh::Dem,
                    };
                    self.mo_cau_hinh(&ui.ctx().clone(), HopCauHinh::moi(&self.cfg, tab));
                }
                egui::containers::menu::MenuButton::from_button(egui::Button::new((atom_mau(BieuTuong::HoiDap, 14.0, xam), "Trợ giúp", atom_mau(BieuTuong::MuiTenXuong, 13.0, CHU)))).ui(ui, |ui| {
                    use crate::giao_dien::bieu_tuong::{muc_menu_day, BieuTuong};
                    use crate::app::tro_giup::HopTroGiup;
                    if muc_menu_day(ui, BieuTuong::CapNhat, "Kiểm tra cập nhật…", false, None, 210.0).clicked() {
                        self.tro_giup = Some(HopTroGiup::cap_nhat());
                        ui.close();
                    }
                    if muc_menu_day(ui, BieuTuong::HoiDap, "Hướng dẫn sử dụng", false, Some("F1"), 210.0).clicked() {
                        self.tro_giup = Some(HopTroGiup::HuongDan(self.tab_huong_dan()));
                        ui.close();
                    }
                    if muc_menu_day(ui, BieuTuong::ThongTin, "Thông tin", false, None, 210.0).clicked() {
                        self.tro_giup = Some(HopTroGiup::ThongTin);
                        ui.close();
                    }
                });
                // Màn Xóa ghim: ^ thu gọn / mở thanh công cụ ở góc phải
                if self.man == Man::XoaGhim {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.add_space(6.0);
                        self.xoa_ghim.nut_thu_gon_cong_cu(ui);
                    });
                }
            });
        });
        ui.painter().hline(r.response.rect.x_range(), r.response.rect.bottom() - 0.5, Stroke::new(1.0, VIEN_NHAT));
    }

    /// Mở trang Cấu hình: nạp cache Tách, khoá Bóc tách, tuỳ chọn thư mục + việc tải mô hình của màn Xóa ghim; nhớ
    /// màn để "Quay lại".
    pub(super) fn mo_cau_hinh(&mut self, ctx: &egui::Context, mut hop: crate::chuc_nang::cau_hinh::gui::hop_cau_hinh::HopCauHinh) {
        hop.co_cache = self.tach.co_cache();
        hop.khoa = self.khoa_bt.clone();
        hop.xg.thu_muc = self.xoa_ghim.cau_hinh_thu_muc();
        hop.xg.mo_hinh = self.xoa_ghim.mo_hinh.take();
        hop.du_lieu = Some(crate::chuc_nang::cau_hinh::gui::du_lieu::TrangDuLieu::moi(ctx, crate::chung::du_lieu_an::goc_du_lieu().to_path_buf(), self.tach.cache_dang_mo()));
        hop.tu = self.man.ten_ngan();
        hop.chot_goc();
        self.hop_cau_hinh = Some(hop);
    }

    /// Menu **Tệp tin** (đầu mọi màn): mở file / thư mục theo màn đang mở, Gần đây, thư mục kết quả, Xuất / Nhập phiên,
    /// đóng thư mục. Mục màn hiện tại chưa hỗ trợ: mờ + lý do khi rê.
    fn menu_tep_tin(&mut self, ui: &mut egui::Ui) {
        use crate::giao_dien::bieu_tuong::{muc_menu_day, BieuTuong};
        const RONG: f32 = 230.0;
        let ctx = ui.ctx().clone();
        let man = self.man;
        let (ten_file, duoc_file) = match man {
            Man::XoaGhim => ("Mở file PDF…", true),
            Man::MucLuc => ("Mở file dữ liệu…", true),
            _ => ("Mở file PDF…", false),
        };
        let ly_do = "Chức năng này làm việc theo thư mục / chưa hỗ trợ mở file";
        if ui.add_enabled_ui(duoc_file, |ui| muc_menu_day(ui, BieuTuong::TaiLieu, ten_file, false, Some("Ctrl+O"), RONG)).inner.on_disabled_hover_text(ly_do).clicked() {
            ui.close();
            match man {
                Man::XoaGhim => self.xoa_ghim.chon_file_pdf(),
                Man::MucLuc => {
                    if let Some(p) = rfd::FileDialog::new().set_title("Chọn file dữ liệu").add_filter("Bảng tính", &["xlsx", "xls", "csv", "ods"]).pick_file() {
                        self.muc_luc.mo_tu_gan_day(&p.display().to_string(), None, None, None, &ctx);
                    }
                }
                _ => {}
            }
        }
        let duoc_tm = matches!(man, Man::Dem | Man::Tach | Man::BocTach | Man::XoaGhim);
        if ui.add_enabled_ui(duoc_tm, |ui| muc_menu_day(ui, BieuTuong::ThuMuc, "Mở thư mục…", false, Some("Ctrl+Shift+O"), RONG)).inner.on_disabled_hover_text("Chọn chức năng làm việc theo thư mục trước").clicked() {
            ui.close();
            if man == Man::XoaGhim {
                self.xoa_ghim.chon_thu_muc();
            } else if let Some(p) = rfd::FileDialog::new().set_title("Chọn thư mục chứa PDF").pick_folder() {
                let p = p.display().to_string();
                match man {
                    Man::Dem => self.dem.chon_thu_muc(p, &ctx),
                    Man::Tach => {
                        self.tach.mo_tu_gan_day(&p);
                    }
                    Man::BocTach => self.boc_tach.chon_thu_muc(p, &ctx),
                    _ => {}
                }
            }
        }
        // Làm tiếp gần đây: cùng danh sách Trang chủ
        let mut chon_gd = None;
        ui.add_enabled_ui(!self.gan_day.ds.is_empty(), |ui| {
            ui.menu_button("      Gần đây", |ui| {
                for (i, m) in self.gan_day.ds.iter().enumerate() {
                    let cn = match m.cn {
                        crate::giao_dien::gan_day::ChucNang::Dem => "Đếm",
                        crate::giao_dien::gan_day::ChucNang::Tach => "Tách",
                        crate::giao_dien::gan_day::ChucNang::MucLuc => "Mục lục",
                        crate::giao_dien::gan_day::ChucNang::BocTach => "Bóc tách",
                        crate::giao_dien::gan_day::ChucNang::XoaGhim => "Xóa ghim",
                    };
                    let nut = ui.add_enabled(!self.gan_day.mat(i), egui::Button::new(format!("{cn} · {}", m.ten())).frame(false)).on_hover_text(&m.duong_dan).on_disabled_hover_text("Không tìm thấy — chọn lại ở Trang chủ");
                    if nut.clicked() {
                        chon_gd = Some(crate::app::trang_chu::ChonTrangChu::GanDay(i));
                        ui.close();
                    }
                }
                ui.separator();
                if ui.add(egui::Button::new("Xoá lịch sử").frame(false)).clicked() {
                    chon_gd = Some(crate::app::trang_chu::ChonTrangChu::XoaHet);
                    ui.close();
                }
            });
        })
        .response
        .on_disabled_hover_text("Chưa có thư mục / file nào làm gần đây");
        if let Some(c) = chon_gd {
            self.chon_trang_chu(c, &ctx);
        }
        ui.separator();
        let ra = if man == Man::XoaGhim { self.xoa_ghim.thu_muc_ket_qua_hien_tai().filter(|p| p.is_dir()) } else { None };
        if ui.add_enabled_ui(ra.is_some(), |ui| muc_menu_day(ui, BieuTuong::ThuMuc, "Mở thư mục kết quả", false, None, RONG)).inner.on_disabled_hover_text("Chưa có thư mục kết quả").clicked() {
            ui.close();
            if let Some(p) = &ra {
                mo_bang_he_dieu_hanh(p);
            }
        }
        ui.separator();
        // Mang phần đang làm dở của thư mục đang mở (Tách / Bóc tách / Xóa ghim) sang máy khác
        let goc = self.thu_muc_phien();
        let ly_do_phien = "Mở thư mục ở màn Tách văn bản, Bóc tách dữ liệu hoặc Xóa ghim trước";
        ui.add_enabled_ui(goc.is_some(), |ui| {
            if muc_menu_day(ui, BieuTuong::TaiLieu, "Xuất phiên làm việc…", false, None, RONG).on_disabled_hover_text(ly_do_phien).clicked() {
                if let Some(g) = goc.clone() {
                    if self.ghi_xuong_dia_neu_dang_mo(&g) {
                        self.hop_phien.xuat(g, ui.ctx());
                    } else {
                        self.hop_phien.bao_loi(format!("Không lưu được nhãn đang sửa ({}) — chưa xuất. Sửa lỗi ghi rồi xuất lại.", self.tach.trang_thai));
                    }
                }
                ui.close();
            }
            if muc_menu_day(ui, BieuTuong::TaiLieu, "Nhập phiên làm việc…", false, None, RONG).on_disabled_hover_text(ly_do_phien).clicked() {
                if let Some(g) = goc.clone() {
                    self.hop_phien.chon_goi(g, ui.ctx());
                }
                ui.close();
            }
        });
        ui.separator();
        let mo = man == Man::XoaGhim && self.xoa_ghim.dang_mo();
        if ui.add_enabled_ui(mo, |ui| muc_menu_day(ui, BieuTuong::Dong, "Đóng thư mục", false, None, RONG)).inner.on_disabled_hover_text("Chưa mở thư mục").clicked() {
            ui.close();
            self.xoa_ghim.dong();
        }
    }
}
