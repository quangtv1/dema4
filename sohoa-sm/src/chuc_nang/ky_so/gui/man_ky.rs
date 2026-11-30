//! Màn làm việc của Ký số: thanh tab + "Đầu vào:", danh sách file bên trái, vùng xem trang ở giữa, cột phải
//! (chứng thư, hiển thị chữ ký, PIN và dấu thời gian), thanh dưới (đếm, thư mục ra, nút Ký số).

use std::sync::Arc;

use eframe::egui::{self, Color32, Rect, RichText, Sense, Stroke};

use super::chon_chung_thu::may_chu_tsa;
use super::kieu::{self, font, KieuNut};
use super::{vi_tri, Loai, LocTrangThai, ManKySo, Tab, TrangThaiFile};
use crate::chuc_nang::ky_so::core::cau_hinh::{CauHinhKySo, OutputMode, SignKind, SignatureMode};
use crate::chuc_nang::ky_so::core::lo::duong_ra::{thu_muc_ra_tren_cung, XuLyTrung};
use crate::chuc_nang::ky_so::core::nguon_khoa::NguonKhoa;
use crate::giao_dien::chan_trang::{self, ViecChung};
use crate::giao_dien::icon_svg;

const CAO_DONG: f32 = 26.0;
const CAO_DONG_NHOM: f32 = 22.0;
const RONG_NHAN: f32 = 70.0;
/// Ô chọn mẫu ở đầu thẻ "Hiển thị chữ ký": rộng nhất / nhỏ nhất, và chỗ cho nhãn "Mẫu" đứng cạnh.
const RONG_O_MAU: f32 = 112.0;
const RONG_O_MAU_NHO: f32 = 92.0;
const RONG_NHAN_MAU: f32 = 28.0;

/// Bề rộng cột phải ở vùng làm việc `tong` (cho kiểm thử bố cục).
#[cfg(test)]
pub(crate) fn rong_cot_phai(tong: f32) -> f32 {
    kieu::rong_phai(tong)
}

/// Thông báo nhanh ở đáy cửa sổ.
pub(super) fn toast(ctx: &egui::Context, chu: &str) {
    egui::Area::new(egui::Id::NULL.with("ks_toast")).order(egui::Order::Tooltip).anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, -64.0)).interactable(false).show(ctx, |ui| {
        egui::Frame::new().fill(Color32::from_rgb(0x1F, 0x29, 0x37)).corner_radius(6).inner_margin(egui::Margin::symmetric(14, 8)).show(ui, |ui| {
            ui.label(RichText::new(chu).font(font(12.5, false)).color(Color32::WHITE));
        });
    });
}

/// Dòng của danh sách: tiêu đề nhóm (thư mục con) hoặc một file.
enum Dong {
    Nhom(String),
    File(usize),
}

impl ManKySo {
    /// Màn làm việc: thanh trên, rồi tab Ký số (danh sách | xem trang | cột phải | thanh dưới) hoặc tab Kiểm tra.
    pub(super) fn ve_lam_viec(&mut self, ui: &mut egui::Ui, cfg: &mut CauHinhKySo, nguon: &Arc<dyn NguonKhoa>) {
        kieu::ap_kieu(ui);
        if self.chi_kiem_tra() {
            self.tab = Tab::KiemTra;
        }
        self.thanh_tab(ui);
        if self.tab == Tab::KiemTra {
            self.ve_kiem_tra(ui);
            return;
        }
        egui::Panel::bottom("ks_duoi").exact_size(kieu::CAO_DUOI).show_separator_line(false).frame(egui::Frame::new().fill(kieu::NEN_DAY).inner_margin(egui::Margin { left: 12, right: 12, top: 1, bottom: 0 })).show(ui, |ui| {
            let o = ui.max_rect().expand2(egui::vec2(12.0, 0.0));
            ui.painter().hline(o.x_range(), o.top() - 0.5, Stroke::new(1.0, kieu::VIEN_KHUNG));
            self.thanh_duoi(ui, cfg, nguon);
        });
        let tong = ui.available_width();
        self.cot_danh_sach(ui, tong);
        egui::Panel::right("ks_phai").resizable(false).exact_size(kieu::rong_phai(tong)).show_separator_line(false).frame(egui::Frame::new().fill(kieu::NEN_DAY).inner_margin(egui::Margin::symmetric(12, 12))).show(ui, |ui| {
            ui.painter().vline(ui.max_rect().left() - 12.5, ui.max_rect().y_range().expand(12.0), Stroke::new(1.0, kieu::VIEN_KHUNG));
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 12.0;
                self.the_chung_thu(ui);
                self.the_hien_thi(ui, cfg);
                self.the_pin(ui, cfg);
            });
        });
        let ho_ten = self.chung_thu.chung_thu_chon().map(|c| c.common_name.clone()).unwrap_or_default();
        let khoa = self.dang_chay() || self.co_hop();
        egui::CentralPanel::default().frame(egui::Frame::new().fill(kieu::NEN_XEM)).show(ui, |ui| {
            let mut vao = vi_tri::DauVao { cfg, ds: &self.ds, xem: self.chay.xem, ho_ten: &ho_ten, khoa };
            let kq = self.vt.ve(ui, &mut vao);
            self.cfg_doi |= kq.cfg_doi;
            if let Some(t) = kq.toast {
                self.toast = Some((t, std::time::Instant::now()));
            }
        });
    }

    /// Thanh 40 px: tab chế độ, "Đầu vào:", hai nút mở, "Hướng dẫn".
    fn thanh_tab(&mut self, ui: &mut egui::Ui) {
        egui::Panel::top("ks_tab").exact_size(kieu::CAO_TAB).show_separator_line(false).frame(egui::Frame::new().fill(Color32::WHITE)).show(ui, |ui| {
            let o = ui.max_rect();
            ui.painter().hline(o.x_range(), o.bottom() - 0.5, Stroke::new(1.0, kieu::VIEN_KHUNG));
            let khoa_ui = self.co_hop();
            let mut x = o.left();
            let cac_tab: &[(Tab, &str, &str)] = if self.chi_kiem_tra() { &[(Tab::KiemTra, "Kiểm tra chữ ký", "khien_dung")] } else { &[(Tab::Ky, "Ký số", "ky"), (Tab::KiemTra, "Kiểm tra chữ ký", "khien_dung")] };
            for (i, (t, ten, ic)) in cac_tab.iter().enumerate() {
                let dang = self.tab == *t;
                let g = ui.painter().layout_no_wrap((*ten).to_owned(), font(13.0, dang), if dang { kieu::XANH_CHU } else { kieu::CHU });
                let r = Rect::from_min_size(egui::pos2(x, o.top()), egui::vec2(16.0 + 16.0 + 6.0 + g.size().x + 16.0, o.height() - 1.0));
                x = r.right();
                let ph = ui.interact(r, ui.scope_id().with(("ks_tab", i)), if khoa_ui { Sense::hover() } else { Sense::click() });
                ph.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, dang, ten));
                if dang {
                    ui.painter().rect_filled(r, 0.0, kieu::NEN_TAB_CHON);
                    ui.painter().rect_filled(Rect::from_min_max(egui::pos2(r.left(), r.bottom() - 2.0), r.max), 0.0, kieu::XANH);
                } else if ph.hovered() {
                    ui.painter().rect_filled(r, 0.0, kieu::NEN_NUT);
                }
                icon_svg::ve_net(ui, Rect::from_center_size(egui::pos2(r.left() + 16.0 + 8.0, r.center().y), egui::vec2(16.0, 16.0)), ic, Some(if dang { kieu::XANH_CHU } else { kieu::CHU_PHU }), 1.5);
                let mau = g.job.sections.first().map_or(kieu::CHU, |s| s.format.color);
                ui.painter().galley(egui::pos2(r.left() + 16.0 + 22.0, r.center().y - g.size().y / 2.0), g, mau);
                if ph.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    self.tab = *t;
                }
            }
            let mut r_ngang = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_max(egui::pos2(x + 14.0, o.top()), o.right_bottom())).layout(egui::Layout::left_to_right(egui::Align::Center)));
            let ui2 = &mut r_ngang;
            ui2.spacing_mut().item_spacing.x = 8.0;
            ui2.label(RichText::new("Đầu vào:").font(font(12.5, false)).color(Color32::from_gray(0x33)));
            // Ô chỉ đọc: đường dẫn + nhãn đếm; chừa chỗ cho 2 nút và link Hướng dẫn
            let rong_o = (ui2.available_width() - 392.0).max(120.0);
            let (ro, _) = ui2.allocate_exact_size(egui::vec2(rong_o, 28.0), Sense::hover());
            ui2.painter().rect(ro, 3.0, Color32::WHITE, Stroke::new(1.0, kieu::VIEN), egui::StrokeKind::Inside);
            let n_thu_muc = {
                let mut v: Vec<&str> = self.ds.iter().map(|m| m.nhom()).filter(|n| !n.is_empty()).collect();
                v.sort_unstable();
                v.dedup();
                v.len()
            };
            let dem = if n_thu_muc > 0 { format!("{} PDF · {} thư mục", self.ds.len(), n_thu_muc) } else { format!("{} PDF", self.ds.len()) };
            let g_dem = ui2.painter().layout_no_wrap(dem, font(11.5, false), kieu::CHU_PHU);
            let w_dem = g_dem.size().x;
            // Đuôi ô: nút ⓧ đóng đầu vào (như các chức năng khác), nhãn đếm nằm trước nút
            let le_x = 26.0;
            ui2.painter().galley(egui::pos2(ro.right() - le_x - w_dem, ro.center().y - g_dem.size().y / 2.0), g_dem, kieu::CHU_PHU);
            let duong = self.duong_dan_mo().map(|p| p.display().to_string()).unwrap_or_default();
            let g = crate::app::trang_chu::cat(ui2.painter(), &duong, font(12.5, false), kieu::CHU, (ro.width() - 16.0 - le_x - 8.0 - w_dem).max(20.0), true);
            ui2.painter().galley(egui::pos2(ro.left() + 8.0, ro.center().y - g.size().y / 2.0), g, Color32::PLACEHOLDER);
            if !khoa_ui && !self.dang_chay() && crate::giao_dien::widget::nut_xoa_trong_o(ui2, ro, "Đóng thư mục đang mở") {
                self.dong();
                ui2.ctx().request_repaint();
            }
            ui2.add_enabled_ui(!khoa_ui, |ui| {
                if kieu::nut_mau(ui, "thu_muc", kieu::VANG_THU_MUC, "Mở thư mục").clicked() {
                    self.chon_thu_muc();
                }
                if kieu::nut_mau(ui, "trang", Color32::from_rgb(0xC0, 0x39, 0x2B), "Mở file PDF").clicked() {
                    self.chon_file_pdf();
                }
            });
            ui2.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_space(12.0);
                let g = ui.painter().layout_no_wrap("Hướng dẫn".into(), font(12.5, false), kieu::XANH_CHU);
                let (r, ph) = ui.allocate_exact_size(egui::vec2(15.0 + 6.0 + g.size().x, 22.0), Sense::click());
                ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, "Hướng dẫn"));
                icon_svg::ve_net(ui, Rect::from_center_size(egui::pos2(r.left() + 7.5, r.center().y), egui::vec2(15.0, 15.0)), "menu_tro_giup", Some(kieu::XANH_CHU), 1.5);
                ui.painter().galley(egui::pos2(r.left() + 21.0, r.center().y - g.size().y / 2.0), g, kieu::XANH_CHU);
                if ph.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    chan_trang::dat_viec(ui.ctx(), ViecChung::HuongDan);
                }
            });
        });
    }

    fn dong_danh_sach(&self, hien: &[usize]) -> Vec<Dong> {
        let mut out = Vec::new();
        let mut nhom_cu: Option<&str> = None;
        for &i in hien {
            let n = self.ds[i].nhom();
            if nhom_cu != Some(n) {
                if !n.is_empty() {
                    out.push(Dong::Nhom(n.to_owned()));
                }
                nhom_cu = Some(n);
            }
            out.push(Dong::File(i));
        }
        out
    }

    /// Cột trái "Danh sách".
    fn cot_danh_sach(&mut self, ui: &mut egui::Ui, tong: f32) {
        egui::Panel::left("ks_ds").resizable(true).default_size(kieu::rong_ds_mac_dinh(tong)).size_range(220.0..=kieu::rong_ds_toi_da(tong)).show_separator_line(false).frame(egui::Frame::new().fill(Color32::WHITE)).show(ui, |ui| {
            let o = ui.max_rect();
            ui.painter().vline(o.right() - 0.5, o.y_range(), Stroke::new(1.0, kieu::VIEN_KHUNG));
            ui.spacing_mut().item_spacing.y = 0.0;
            let khoa_ui = self.dang_chay() || self.co_hop();
            let hien = self.dong_hien();
            // Tiêu đề + ô tick tất cả
            let n_chon = self.ds.iter().filter(|m| m.chon).count();
            let (rt, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 32.0), Sense::hover());
            ui.painter().rect_filled(rt, 0.0, Color32::WHITE);
            ui.painter().hline(rt.x_range(), rt.bottom() - 0.5, Stroke::new(1.0, kieu::VIEN_NHAT));
            let tat_ca = !hien.is_empty() && hien.iter().all(|&i| self.ds[i].chon);
            let o_tat = Rect::from_min_size(rt.min, egui::vec2(32.0, 32.0));
            let ph = ui.interact(o_tat, ui.scope_id().with("ks_tick_tat_ca"), if khoa_ui { Sense::hover() } else { Sense::click() });
            ph.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, !khoa_ui, tat_ca, "Chọn tất cả"));
            kieu::o_tick(ui, o_tat.shrink2(egui::vec2(9.0, 9.0)).translate(egui::vec2(0.0, 0.0)), tat_ca, khoa_ui);
            if ph.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                for &i in &hien {
                    self.ds[i].chon = !tat_ca && !self.ds[i].f.khong_doc_duoc;
                }
            }
            let g = ui.painter().layout_no_wrap("Danh sách".into(), font(12.5, true), kieu::CHU);
            let w = g.size().x;
            ui.painter().galley(egui::pos2(rt.left() + 32.0, rt.center().y - g.size().y / 2.0), g, kieu::CHU);
            ui.painter().text(egui::pos2(rt.left() + 32.0 + w + 6.0, rt.center().y), egui::Align2::LEFT_CENTER, format!("({}/{} file)", n_chon, self.ds.len()), font(12.5, false), kieu::CHU_PHU);
            // Lọc tên + trạng thái
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                ui.spacing_mut().item_spacing.x = 6.0;
                let rong = (ui.available_width() - 110.0 - 8.0).max(60.0);
                ui.add(kieu::o_nhap(&mut self.loc_ten).hint_text("Lọc tên file…").desired_width(rong));
                egui::ComboBox::from_id_salt("ks_loc_tt").width(94.0).selected_text(self.loc_tt.ten()).show_ui(ui, |ui| {
                    for l in LocTrangThai::DS {
                        ui.selectable_value(&mut self.loc_tt, l, l.ten());
                    }
                });
            });
            ui.add_space(6.0);
            ui.painter().hline(ui.max_rect().x_range(), ui.cursor().top() - 0.5, Stroke::new(1.0, kieu::VIEN_NHAT));
            // Chân: đếm theo trạng thái (cao ~ 2 dòng)
            let cao_chan = 50.0;
            let cao_ds = (ui.available_height() - cao_chan).max(40.0);
            let dong = self.dong_danh_sach(&hien);
            let mut doi_tick = None;
            let mut xem = self.chay.xem;
            ui.allocate_ui(egui::vec2(ui.available_width(), cao_ds), |ui| {
                if self.ds.is_empty() {
                    ui.add_space(18.0);
                    let chu = if let Some(l) = &self.loi_mo { l.clone() } else if self.nhan_ds.is_some() { "Đang đọc danh sách PDF…".to_owned() } else { "Thư mục không có file PDF nào.".to_owned() };
                    ui.vertical_centered(|ui| ui.label(RichText::new(chu).color(kieu::CHU_PHU)));
                    return;
                }
                egui::ScrollArea::vertical().auto_shrink([false, false]).show_rows(ui, CAO_DONG, dong.len(), |ui, kg| {
                    for k in kg {
                        match &dong[k] {
                            Dong::Nhom(n) => ve_dong_nhom(ui, n),
                            Dong::File(i) => {
                                let (t, x) = ve_dong_file(ui, &self.ds[*i], xem == Some(*i), khoa_ui);
                                if t {
                                    doi_tick = Some(*i);
                                }
                                if x {
                                    xem = Some(*i);
                                }
                            }
                        }
                    }
                });
            });
            self.chay.xem = xem;
            if let Some(i) = doi_tick {
                self.ds[i].chon = !self.ds[i].chon;
            }
            // Chân danh sách
            let (rc, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), cao_chan), Sense::hover());
            ui.painter().rect_filled(rc, 0.0, kieu::NEN_DS_TIEU_DE);
            ui.painter().hline(rc.x_range(), rc.top() + 0.5, Stroke::new(1.0, kieu::VIEN_NHAT));
            let muc = [(Loai::Chua, "Chưa ký", kieu::CHU_MO, 10.0, 0.0), (Loai::Xong, "Đã ký", kieu::XANH_LA, 86.0, 0.0), (Loai::Loi, "Lỗi", kieu::DO, 150.0, 0.0), (Loai::DaCoChuKy, "Đã có chữ ký", kieu::TIM, 10.0, 1.0)];
            for (l, ten, mau, x, hang) in muc {
                let (x, y) = (rc.left() + x, rc.top() + 14.0 + hang * 20.0);
                ve_dau_trang_thai(ui, egui::pos2(x + 6.0, y), l);
                ui.painter().text(egui::pos2(x + 16.0, y), egui::Align2::LEFT_CENTER, format!("{ten} {}", self.dem(l)), font(12.0, false), mau);
            }
        });
    }

    /// Thẻ "Hiển thị chữ ký": mẫu, kiểu, họ tên (theo chứng thư), lý do, nơi ký, ảnh / logo, font.
    fn the_hien_thi(&mut self, ui: &mut egui::Ui, cfg: &mut CauHinhKySo) {
        let khoa_ui = self.dang_chay() || self.co_hop();
        let ho_ten = self.chung_thu.chung_thu_chon().map(|c| c.common_name.clone());
        let loi_font = self.loi_font(cfg);
        let doi = std::cell::Cell::new(false);
        let mut kieu_ky = cfg.kieu;
        kieu::the(
            ui,
            "khung_ky",
            "Hiển thị chữ ký",
            |ui| {
                // Chỗ còn lại sau tên thẻ: nhãn "Mẫu" chỉ hiện khi còn đủ chỗ, ô chọn co lại để đầu thẻ không tràn ra
                // ngoài cột phải (tràn làm cột bị đẩy lùi và vùng giữa đè lên thẻ).
                let con = ui.available_width();
                let co_nhan = con >= RONG_O_MAU_NHO + 8.0 + RONG_NHAN_MAU;
                let rong_o = (con - if co_nhan { 8.0 + RONG_NHAN_MAU } else { 0.0 }).clamp(RONG_O_MAU_NHO, RONG_O_MAU);
                egui::ComboBox::from_id_salt("ks_mau").width(rong_o).selected_text(ten_kieu_ky(kieu_ky)).truncate().show_ui(ui, |ui| {
                    ui.selectable_value(&mut kieu_ky, SignKind::Main, "Chữ ký chính");
                    ui.selectable_value(&mut kieu_ky, SignKind::Initial, "Ký nháy");
                });
                if co_nhan {
                    ui.label(RichText::new("Mẫu").font(font(11.5, false)).color(kieu::CHU_PHU));
                }
            },
            |ui| {
                ui.add_enabled_ui(!khoa_ui, |ui| {
                    let dong = |ui: &mut egui::Ui, nhan: &str, noi_dung: &mut dyn FnMut(&mut egui::Ui)| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            let (r, _) = ui.allocate_exact_size(egui::vec2(RONG_NHAN, 26.0), Sense::hover());
                            ui.painter().text(egui::pos2(r.left(), r.center().y), egui::Align2::LEFT_CENTER, nhan, font(12.5, false), kieu::CHU_PHU);
                            noi_dung(ui);
                        });
                    };
                    dong(ui, "Kiểu", &mut |ui| {
                        let mut m = cfg.hien_thi;
                        egui::ComboBox::from_id_salt("ks_kieu_hien").width(ui.available_width()).selected_text(ten_hien_thi(m)).show_ui(ui, |ui| {
                            for k in [SignatureMode::Text, SignatureMode::ImageAndText, SignatureMode::Image, SignatureMode::Hidden] {
                                ui.selectable_value(&mut m, k, ten_hien_thi(k));
                            }
                        });
                        if m != cfg.hien_thi {
                            cfg.hien_thi = m;
                            doi.set(true);
                        }
                    });
                    dong(ui, "Họ tên", &mut |ui| {
                        let mut t = ho_ten.clone().unwrap_or_default();
                        ui.add_enabled(false, kieu::o_nhap(&mut t).hint_text("Lấy từ chứng thư đã chọn").desired_width(ui.available_width()));
                    });
                    dong(ui, "Lý do", &mut |ui| {
                        let r = ui.add(kieu::o_nhap(&mut cfg.ly_do).char_limit(crate::chuc_nang::ky_so::core::cau_hinh::LY_DO_TOI_DA).desired_width(ui.available_width()));
                        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Lý do"));
                        doi.set(doi.get() | sau_go(&r, cfg));
                    });
                    dong(ui, "Nơi ký", &mut |ui| {
                        let r = ui.add(kieu::o_nhap(&mut cfg.noi_ky).char_limit(crate::chuc_nang::ky_so::core::cau_hinh::LY_DO_TOI_DA).desired_width(ui.available_width()));
                        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Nơi ký"));
                        doi.set(doi.get() | sau_go(&r, cfg));
                    });
                    dong(ui, "Ảnh / logo", &mut |ui| {
                        let ten_anh = std::path::Path::new(cfg.anh.trim()).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                        let rong = (ui.available_width() - 108.0).max(60.0);
                        let (r, _) = ui.allocate_exact_size(egui::vec2(rong, 26.0), Sense::hover());
                        ui.painter().rect(r, 3.0, Color32::WHITE, Stroke::new(1.0, kieu::VIEN), egui::StrokeKind::Inside);
                        icon_svg::ve_net(ui, Rect::from_center_size(egui::pos2(r.left() + 14.0, r.center().y), egui::vec2(14.0, 14.0)), "anh", Some(kieu::CHU_PHU), 1.5);
                        let chu = if ten_anh.is_empty() { "Chưa chọn".to_owned() } else { ten_anh.clone() };
                        let g = crate::app::trang_chu::cat(ui.painter(), &chu, font(12.5, false), if ten_anh.is_empty() { kieu::CHU_MO } else { kieu::CHU }, r.width() - 52.0, true);
                        ui.painter().galley(egui::pos2(r.left() + 28.0, r.center().y - g.size().y / 2.0), g, Color32::PLACEHOLDER);
                        if !ten_anh.is_empty() {
                            let rx = Rect::from_center_size(egui::pos2(r.right() - 12.0, r.center().y), egui::vec2(20.0, 20.0));
                            let ph = ui.interact(rx, ui.scope_id().with("ks_bo_anh"), Sense::click());
                            ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Bỏ ảnh"));
                            ui.painter().text(rx.center(), egui::Align2::CENTER_CENTER, "×", font(15.0, false), kieu::CHU_PHU);
                            if ph.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                                cfg.anh.clear();
                                doi.set(true);
                            }
                        }
                        if kieu::nut(ui, None, "Chọn ảnh…", KieuNut::Thuong, true).clicked() {
                            if let Some(p) = rfd::FileDialog::new().set_title("Chọn ảnh chữ ký / logo").add_filter("Ảnh", &["png", "jpg", "jpeg"]).pick_file() {
                                cfg.anh = p.display().to_string();
                                if cfg.hien_thi == SignatureMode::Text {
                                    cfg.hien_thi = SignatureMode::ImageAndText;
                                }
                                doi.set(true);
                            }
                        }
                    });
                });
                // Font: thiếu thì đỏ và nút Ký tắt
                // Dòng này xuống dòng trong bề rộng thẻ: để nguyên một hàng thì thẻ rộng hơn cột phải ở cửa sổ nhỏ.
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    ui.add_space(RONG_NHAN + 8.0);
                    let (chu, mau) = match &loi_font {
                        None => (format!("✓ {} (font của máy)", cfg.font), kieu::XANH_LA),
                        Some(_) => (format!("Không tìm thấy font {} trên máy", cfg.font), kieu::DO),
                    };
                    ui.add(egui::Label::new(RichText::new(chu).font(font(12.5, false)).color(mau)).wrap());
                });
            },
        );
        if kieu_ky != cfg.kieu {
            cfg.kieu = kieu_ky;
            doi.set(true);
        }
        if doi.get() {
            self.cfg_doi = true;
        }
    }

    /// Thẻ "PIN và dấu thời gian".
    fn the_pin(&mut self, ui: &mut egui::Ui, cfg: &mut CauHinhKySo) {
        let khoa_ui = self.dang_chay() || self.co_hop();
        let mut doi = false;
        let mut xoa_pin = false;
        let mut mo_cau_hinh = false;
        let may_chu = may_chu_tsa(&cfg.tsa);
        kieu::the(ui, "chia_khoa", "PIN và dấu thời gian", |_| {}, |ui| {
            ui.add_enabled_ui(!khoa_ui, |ui| {
                ui.horizontal(|ui| {
                    if kieu::tick_chu(ui, &mut cfg.nho_pin, "Nhớ mã PIN").changed() {
                        doi = true;
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if kieu::link(ui, "Xoá PIN đã lưu", kieu::DO).clicked() {
                            xoa_pin = true;
                        }
                    });
                });
                let mat_khau = if cfg!(windows) { "kho bảo mật của Windows" } else { "Keychain của macOS" };
                ui.add(egui::Label::new(RichText::new(format!("Chỉ bật trên máy riêng. PIN cất trong {mat_khau}, gắn với từng chứng thư.")).font(font(11.5, false)).color(kieu::CHU_PHU)).wrap());
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let (r, _) = ui.allocate_exact_size(egui::vec2(RONG_NHAN, 20.0), Sense::hover());
                    ui.painter().text(egui::pos2(r.left(), r.center().y), egui::Align2::LEFT_CENTER, "Dấu t.gian", font(12.5, false), kieu::CHU_PHU);
                    let ten = if may_chu == "tsa.ca.gov.vn" { format!("Ban Cơ yếu {may_chu}") } else { may_chu.clone() };
                    ui.label(RichText::new(ten).font(font(12.5, false)).color(kieu::CHU));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if kieu::link(ui, "Đổi…", kieu::XANH_CHU).clicked() {
                            mo_cau_hinh = true;
                        }
                    });
                });
            });
        });
        if doi {
            self.cfg_doi = true;
        }
        if xoa_pin {
            match self.kho_pin.xoa_het() {
                Ok(0) => self.bao("Không có mã PIN nào đang lưu"),
                Ok(n) => self.bao(format!("Đã xoá {n} mã PIN đã lưu")),
                Err(e) => self.bao(format!("Không xoá được mã PIN đã lưu: {}", e.message)),
            }
        }
        if mo_cau_hinh {
            self.mo_cau_hinh = true;
        }
    }

    /// Thanh dưới 44 px: đếm, thư mục ra, mở thư mục kết quả, nút Ký số.
    fn thanh_duoi(&mut self, ui: &mut egui::Ui, cfg: &mut CauHinhKySo, nguon: &Arc<dyn NguonKhoa>) {
        let _ = nguon;
        let khoa_ui = self.dang_chay() || self.co_hop();
        let n = self.so_se_ky();
        let loi_font = self.loi_font(cfg);
        let ly_do_tat = if self.chung_thu.dang_tai() {
            Some("Đang tìm chứng thư…".to_owned())
        } else if self.chung_thu.chung_thu_chon().is_none() {
            Some("Chọn một chứng thư ký được".to_owned())
        } else if n == 0 {
            Some("Chưa có file nào để ký".to_owned())
        } else {
            loi_font.clone()
        };
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let (cho, xong, loi) = (self.dem(Loai::Chua) + self.dem(Loai::DaCoChuKy), self.dem(Loai::Xong), self.dem(Loai::Loi));
            let mut job = egui::text::LayoutJob::default();
            for (so, chu) in [(cho, " file chờ ký · "), (xong, " đã ký · "), (loi, " lỗi")] {
                job.append(&so.to_string(), 0.0, egui::TextFormat { font_id: font(12.5, true), color: kieu::CHU, ..Default::default() });
                job.append(chu, 0.0, egui::TextFormat { font_id: font(12.5, false), color: kieu::CHU_PHU, ..Default::default() });
            }
            ui.label(job);
            ui.add_space(6.0);
            ui.label(RichText::new("Ghi ra:").font(font(12.5, false)).color(kieu::CHU_PHU));
            let ra = self.ds.first().map(|m| thu_muc_ra_tren_cung(&m.f.duong_dan, &self.tuy_chon_ra(cfg.ra, XuLyTrung::GiuCaHai)));
            let rong_ra = (ui.available_width() - 640.0).clamp(140.0, 330.0);
            let (ro, _) = ui.allocate_exact_size(egui::vec2(rong_ra, 28.0), Sense::hover());
            ui.painter().rect(ro, 3.0, Color32::WHITE, Stroke::new(1.0, kieu::VIEN), egui::StrokeKind::Inside);
            let mac_dinh = cfg.ra == OutputMode::Folder;
            let w_chip = if mac_dinh { 60.0 } else { 0.0 };
            let chu_ra = match (&ra, cfg.ra) {
                (Some(p), OutputMode::Folder) => p.display().to_string(),
                (_, OutputMode::Beside) => "Cạnh file gốc (thêm _signed)".to_owned(),
                _ => String::new(),
            };
            let g = crate::app::trang_chu::cat(ui.painter(), &chu_ra, font(12.5, false), kieu::CHU, ro.width() - 16.0 - w_chip, true);
            ui.painter().galley(egui::pos2(ro.left() + 8.0, ro.center().y - g.size().y / 2.0), g, Color32::PLACEHOLDER);
            if mac_dinh {
                ui.painter().text(egui::pos2(ro.right() - 8.0, ro.center().y), egui::Align2::RIGHT_CENTER, "mặc định", font(11.5, false), kieu::CHU_PHU);
            }
            let chon = ui.add_enabled_ui(!khoa_ui, |ui| kieu::nut(ui, None, "Chọn…", KieuNut::Thuong, true)).inner;
            egui::Popup::menu(&chon).show(|ui| {
                let mut ra_moi = cfg.ra;
                if ui.selectable_label(cfg.ra == OutputMode::Folder, "Thư mục <nguồn>_DaKySo (mặc định)").clicked() {
                    ra_moi = OutputMode::Folder;
                    ui.close();
                }
                if ui.selectable_label(cfg.ra == OutputMode::Beside, "Cạnh file gốc, thêm hậu tố _signed").clicked() {
                    ra_moi = OutputMode::Beside;
                    ui.close();
                }
                if ra_moi != cfg.ra {
                    cfg.ra = ra_moi;
                    self.cfg_doi = true;
                }
            });
            ui.label(RichText::new("giữ thư mục con · không ghi đè file gốc").font(font(11.5, false)).color(kieu::CHU_PHU));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let nhan = format!("Ký số ({n})");
                let r = kieu::nut_cao_chinh(ui, &nhan, ly_do_tat.is_none() && !khoa_ui);
                let r = match &ly_do_tat {
                    Some(l) => r.on_disabled_hover_text(l),
                    None => r,
                };
                if r.clicked() {
                    self.bam_ky(cfg);
                }
                let co_ra = self.thu_muc_ket_qua().is_some_and(|p| p.is_dir());
                let r = ui.add_enabled_ui(co_ra, |ui| kieu::nut_mau(ui, "thu_muc", kieu::VANG_THU_MUC, "Mở thư mục kết quả")).inner;
                if r.clicked() {
                    if let Some(p) = self.thu_muc_ket_qua() {
                        crate::giao_dien::chon_thu_muc::mo_bang_he_dieu_hanh(&p);
                    }
                }
            });
        });
    }
}

fn ten_kieu_ky(k: SignKind) -> &'static str {
    match k {
        SignKind::Main => "Chữ ký chính",
        SignKind::Initial => "Ký nháy",
    }
}

fn ten_hien_thi(k: SignatureMode) -> &'static str {
    match k {
        SignatureMode::Text => "Chỉ chữ",
        SignatureMode::ImageAndText => "Ảnh và chữ",
        SignatureMode::Image => "Chỉ ảnh",
        SignatureMode::Hidden => "Ẩn (không hiện trên trang)",
    }
}

/// Sau khi gõ xong một ô chữ của cấu hình: làm sạch (cắt khoảng trắng, bỏ ký tự điều khiển); trả `true` khi có đổi.
fn sau_go(r: &egui::Response, cfg: &mut CauHinhKySo) -> bool {
    if r.lost_focus() {
        cfg.lam_sach();
    }
    r.changed() || r.lost_focus()
}

/// Dấu trạng thái ở `tam`: vòng xám (chưa), ✓ xanh (xong), chấm đỏ (lỗi), khiên tím (đã có chữ ký).
fn ve_dau_trang_thai(ui: &egui::Ui, tam: egui::Pos2, l: Loai) {
    let o = Rect::from_center_size(tam, egui::vec2(12.0, 12.0));
    match l {
        Loai::Chua => icon_svg::ve(ui, o, "tt_chua", None),
        Loai::Xong => icon_svg::ve(ui, o, "tt_xong", None),
        Loai::Loi => {
            ui.painter().circle_filled(tam, 5.5, kieu::DO);
            ui.painter().text(tam, egui::Align2::CENTER_CENTER, "!", font(9.0, true), Color32::WHITE);
        }
        Loai::DaCoChuKy => icon_svg::ve_net(ui, Rect::from_center_size(tam, egui::vec2(13.0, 13.0)), "khien_dung", Some(kieu::TIM), 1.6),
    }
}

fn ve_dong_nhom(ui: &mut egui::Ui, ten: &str) {
    let (r, ph) = ui.allocate_exact_size(egui::vec2(ui.available_width(), CAO_DONG), Sense::hover());
    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, ten));
    let rr = Rect::from_center_size(r.center(), egui::vec2(r.width(), CAO_DONG_NHOM));
    ui.painter().rect_filled(rr, 0.0, kieu::NEN_DS_TIEU_DE);
    icon_svg::ve_net(ui, Rect::from_center_size(egui::pos2(rr.left() + 16.0, rr.center().y), egui::vec2(14.0, 14.0)), "thu_muc", Some(kieu::VANG_THU_MUC), 1.5);
    let g = crate::app::trang_chu::cat(ui.painter(), ten, font(11.5, true), kieu::CHU_PHU, rr.width() - 36.0, true);
    ui.painter().galley(egui::pos2(rr.left() + 30.0, rr.center().y - g.size().y / 2.0), g, Color32::PLACEHOLDER);
}

/// Một dòng file; trả (bấm ô tick, bấm dòng để xem).
fn ve_dong_file(ui: &mut egui::Ui, m: &super::MucFile, dang_xem: bool, khoa: bool) -> (bool, bool) {
    let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), CAO_DONG), Sense::hover());
    let ph_dong = ui.interact(r, ui.scope_id().with(("ks_dong", &m.f.duong_dan)), if khoa { Sense::hover() } else { Sense::click() });
    let o_tick = Rect::from_min_size(egui::pos2(r.left() + 4.0, r.top()), egui::vec2(26.0, r.height()));
    let ph_tick = ui.interact(o_tick, ui.scope_id().with(("ks_tick", &m.f.duong_dan)), if khoa || m.f.khong_doc_duoc { Sense::hover() } else { Sense::click() });
    ph_tick.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, !khoa && !m.f.khong_doc_duoc, m.chon, m.ten_cuoi()));
    ph_dong.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, !khoa, format!("Xem {}", m.ten_cuoi())));
    let re = (ph_dong.hovered() || ph_tick.hovered()) && !khoa;
    if dang_xem {
        ui.painter().rect_filled(r, 0.0, kieu::NEN_DONG_CHON);
    } else if re {
        ui.painter().rect_filled(r, 0.0, kieu::NEN_DONG_RE);
    }
    kieu::o_tick(ui, o_tick, m.chon, khoa || m.f.khong_doc_duoc);
    let loi = matches!(m.tt, TrangThaiFile::Loi(_));
    let mau = if loi { kieu::DO } else if dang_xem { kieu::XANH_CHU } else { kieu::CHU };
    let (so, dau_x) = (m.f.so_chu_ky, r.right() - 14.0);
    let _ = so;
    let g = crate::app::trang_chu::cat(ui.painter(), m.ten_cuoi(), font(12.5, false), mau, (dau_x - 14.0 - (r.left() + 36.0)).max(20.0), true);
    ui.painter().galley(egui::pos2(r.left() + 36.0, r.center().y - g.size().y / 2.0), g, Color32::PLACEHOLDER);
    ve_dau_trang_thai(ui, egui::pos2(dau_x, r.center().y), m.loai());
    if let TrangThaiFile::Loi(ly_do) = &m.tt {
        ph_dong.clone().on_hover_text(ly_do);
    }
    (ph_tick.clicked(), ph_dong.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() && !ph_tick.hovered())
}

