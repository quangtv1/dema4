//! Khung chính của màn Sinh mục lục: thanh tab Mẫu / Kết quả, sidebar hồ sơ, khung xem bên phải, dòng đáy + nút Sinh.

use std::sync::atomic::Ordering;

use eframe::egui::{self, Align, Color32, Layout, Rect, RichText, Sense, Stroke};

use super::bang_bien::{self, Loai};
use super::trang;
use super::{chon_file_nen, ten_mau, ManMucLuc, Tab, CAM, CAO_TAB, NUT_TAT};
use crate::chuc_nang::muc_luc::core::mo_phong::{self, Khoi};
use crate::chuc_nang::muc_luc::core::Nguon;
use crate::chung::cau_hinh::CauHinhMucLuc;
use crate::giao_dien::chu_de::{self, CHU, CHU_MO, CHU_PHU, DO, NEN_TIEU_DE, VIEN_NHAT, VIEN_TAB_CHON, XANH_LA};
use crate::giao_dien::dinh_dang::so_nguyen;
use crate::giao_dien::widget::nut_mau;

impl ManMucLuc {
    pub(super) fn thanh_tab(&mut self, ui: &mut egui::Ui) {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), chu_de::khung(CAO_TAB)), Sense::hover());
        ui.painter().rect_filled(rect, 0.0, NEN_TIEU_DE);
        ui.painter().hline(rect.x_range(), rect.bottom() - 0.5, Stroke::new(1.0, VIEN_NHAT));
        let co = self.co_du_lieu();
        let (tong_bien, chua) = self.mau.as_ref().map_or((0, 0), |m| (m.nhom.tong(), m.nhom.nhom.iter().flatten().filter(|b| m.nhom.loai(&self.rb, b) == Loai::ChuaGhep).count()));
        let co_mau = self.mau.is_some();
        let ds = [
            (Tab::Mau, co_mau, if co { format!("Mẫu ({}/{} biến)", tong_bien - chua, tong_bien) } else if co_mau { format!("Mẫu ({tong_bien} biến)") } else { "Mẫu".into() }),
            (Tab::KetQua, co, if co { format!("Kết quả ({})", so_nguyen(self.kq.ho_so.len())) } else { "Kết quả".into() }),
        ];
        // 2 tab chia đôi bề rộng sidebar (co giãn theo sidebar)
        let rong = (self.rong_trai / 2.0).round();
        for (i, (tab, co, chu)) in ds.iter().enumerate() {
            let co = *co;
            // Chưa có file: tab Mẫu là tab duy nhất xem được
            let chon = co && (self.tab == *tab || (*tab == Tab::Mau && self.du_lieu.is_none()));
            let r = Rect::from_min_size(egui::pos2(rect.left() + i as f32 * rong, rect.top()), egui::vec2(rong, chu_de::khung(CAO_TAB)));
            let ph = ui.interact(r, ui.scope_id().with(("ml_tab", i)), if co { Sense::click() } else { Sense::hover() });
            ph.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, co, chon, chu));
            if chon {
                ui.painter().rect_filled(r, 0.0, crate::giao_dien::chu_de::NEN_TAB_CHON);
                ui.painter().hline(r.x_range(), r.bottom() - 1.0, Stroke::new(1.0, VIEN_TAB_CHON));
            } else if co && ph.hovered() {
                ui.painter().rect_filled(r, 0.0, crate::giao_dien::chu_de::NUT_HOVER);
            }
            let font = egui::FontId::proportional(chu_de::co(13.0));
            let mut job = egui::text::LayoutJob::single_section(chu.clone(), egui::TextFormat { font_id: font, color: if co { CHU } else { CHU_MO }, ..Default::default() });
            job.wrap = egui::text::TextWrapping::truncate_at_width(rong - 12.0);
            let g = ui.fonts_mut(|f| f.layout_job(job));
            ui.painter().galley(r.center() - g.size() / 2.0, g, CHU);
            if ph.clicked() {
                self.tab = *tab;
            }
        }
        // Cảnh báo đầu khung: biến chưa ghép · hồ sơ cần xem / lỗi chặn — bấm tới hồ sơ đầu tiên
        let (chu, la_loi, hs_dau) = self.chu_kiem_tra();
        if !chu.is_empty() {
            let mau = if la_loi { DO } else { CAM };
            let x_trai = rect.left() + 2.0 * rong + 30.0;
            let mut job = egui::text::LayoutJob::single_section(chu.clone(), egui::TextFormat { font_id: egui::FontId::proportional(chu_de::co(12.0)), color: mau, ..Default::default() });
            job.wrap = egui::text::TextWrapping::truncate_at_width((rect.right() - 12.0 - x_trai).max(20.0));
            let g = ui.fonts_mut(|f| f.layout_job(job));
            let r = Rect::from_min_size(egui::pos2(rect.right() - 12.0 - g.size().x, rect.center().y - g.size().y / 2.0), g.size());
            ui.painter().galley(r.min, g, mau);
            let ph = ui.interact(r, ui.scope_id().with("ml_canh_bao"), Sense::click()).on_hover_text(&chu);
            if let Some(i) = hs_dau {
                if ph.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    self.tab = Tab::KetQua;
                    self.hs = i;
                }
            }
        }
    }

    /// Dòng "Kiểm tra: …" (biến chưa ghép · hồ sơ cần xem · lỗi chặn): (chữ, là lỗi chặn, hồ sơ đầu tiên cần xem).
    /// Chữ rỗng = không có gì để báo.
    pub(super) fn chu_kiem_tra(&self) -> (String, bool, Option<usize>) {
        let chua = self.mau.as_ref().map_or(0, |m| m.nhom.nhom.iter().flatten().filter(|b| m.nhom.loai(&self.rb, b) == Loai::ChuaGhep).count());
        let mut phan = Vec::new();
        if self.co_du_lieu() && chua > 0 {
            phan.push(format!("{chua} biến chưa ghép"));
        }
        let loi_hs: Vec<usize> = self.canh_bao_hs.iter().enumerate().filter(|(_, c)| c.is_some()).map(|(i, _)| i).collect();
        if !loi_hs.is_empty() {
            let ten: Vec<String> = loi_hs.iter().take(3).map(|&i| self.kq.ho_so[i].khoa.clone()).collect();
            phan.push(format!("{} hồ sơ cần xem ({}{})", loi_hs.len(), ten.join(", "), if loi_hs.len() > 3 { ", …" } else { "" }));
        }
        let loi_chan = self.loi_doc.clone().or_else(|| self.loi_mau.clone()).or_else(|| self.kq.loi.first().cloned());
        let chu = match &loi_chan {
            Some(l) => format!("Kiểm tra: {l}"),
            None if phan.is_empty() => String::new(),
            None => format!("Kiểm tra: {}", phan.join(" · ")),
        };
        (chu, loi_chan.is_some(), loi_hs.first().copied())
    }

    /// Chữ trạng thái ở dòng đáy: nhãn dạng `thuong`, số dạng `dam`.
    pub(super) fn chu_trang_thai(&self, thuong: &egui::TextFormat, dam: &egui::TextFormat) -> egui::text::LayoutJob {
        let mut job = egui::text::LayoutJob::default();
        match &self.sinh {
            Some(s) => {
                job.append("Đang sinh ", 0.0, thuong.clone());
                job.append(&format!("{}/{}", (s.i + 1).min(s.tong), s.tong), 0.0, dam.clone());
                job.append(&format!(" hồ sơ · {} · đã chạy {}", s.ten, crate::giao_dien::dinh_dang::gio_phut_giay(s.bat_dau.elapsed())), 0.0, thuong.clone());
            }
            None if self.co_du_lieu() => {
                for (i, (ten, so)) in [("Hồ sơ", self.kq.ho_so.len()), ("Văn bản", self.so_van_ban())].into_iter().enumerate() {
                    job.append(&format!("{}{ten}: ", if i == 0 { "" } else { "; " }), 0.0, thuong.clone());
                    job.append(&so_nguyen(so), 0.0, dam.clone());
                }
            }
            None if self.doc_nen.is_some() => job.append("Đang đọc file biên mục…", 0.0, thuong.clone()),
            None if self.mau.is_some() && self.du_lieu.is_none() => {
                job.append("Đã chọn mẫu · chọn ", 0.0, thuong.clone());
                job.append("File biên mục", 0.0, dam.clone());
                job.append(" để ghép biến và sinh mục lục", 0.0, thuong.clone());
            }
            None if self.mau_chon.is_empty() && self.du_lieu.is_some() => {
                job.append("Đã đọc ", 0.0, thuong.clone());
                job.append(&so_nguyen(self.du_lieu.as_ref().map_or(0, |d| d.bang.dong.len())), 0.0, dam.clone());
                job.append(" dòng dữ liệu · chọn ", 0.0, thuong.clone());
                job.append("Mẫu mục lục", 0.0, dam.clone());
                job.append(" để tiếp tục", 0.0, thuong.clone());
            }
            None => {}
        }
        job
    }

    pub(super) fn sidebar(&mut self, ui: &mut egui::Ui) {
        let co = self.co_du_lieu();
        let mau_tab = co && self.tab == Tab::Mau;
        // Có mẫu, chưa có file: bảng biến chỉ xem (Lấy từ chờ file biên mục)
        if !co {
            if let Some(m) = &self.mau {
                let v = bang_bien::VaoBang { nhom: &m.nhom, rb: &self.rb, cot: &[], khac_nhau: &[], mo: None, sang: self.sang.as_deref(), chi_xem: true };
                let mut re = None;
                bang_bien::ve(ui, &v, &mut self.o_go, &mut re);
                if ui.ui_contains_pointer() {
                    self.sang = re;
                }
            }
            return;
        }
        // Chân sidebar chỉ ở tab Mẫu: hàng "Nhóm theo"
        if mau_tab {
            // Red Hat: chân sidebar nền trắng như tấm chứa nó (không lộ góc dưới bo tròn)
            let rh = crate::giao_dien::bang_kieu::bang(ui.ctx()).la_red_hat;
            let nen = if rh { Color32::WHITE } else { Color32::from_gray(0xFA) };
            let cao = chu_de::khung(crate::giao_dien::cot_trai::CAO_DAY + if rh { 8.0 } else { 0.0 });
            egui::Panel::bottom("ml_day_trai").exact_size(cao).frame(egui::Frame::new().fill(nen)).show(ui, |ui| {
                let d = self.du_lieu.as_ref().expect("có dữ liệu");
                if let Some(c) = bang_bien::hang_nhom_theo(ui, &d.bang.tieu_de, &d.khac_nhau, &self.rb.cot_nhom, if rh { Color32::WHITE } else { Color32::from_rgb(0xF4, 0xF6, 0xF9) }) {
                    self.dat_nhom(&c);
                }
            });
        }
        if !co {
            return;
        }
        match self.tab {
            Tab::Mau => {
                let (Some(m), Some(d)) = (&self.mau, &self.du_lieu) else { return };
                let mut re = None;
                let v = bang_bien::VaoBang { nhom: &m.nhom, rb: &self.rb, cot: &d.bang.tieu_de, khac_nhau: &d.khac_nhau, mo: self.mo.as_deref(), sang: self.sang.as_deref(), chi_xem: false };
                let viec = bang_bien::ve(ui, &v, &mut self.o_go, &mut re);
                if ui.ui_contains_pointer() {
                    self.sang = re;
                }
                for v in viec {
                    match v {
                        bang_bien::Viec::MoSua(b) => {
                            self.o_go = match self.rb.nguon(&b) {
                                Some(Nguon::Hang(h)) => h.clone(),
                                _ => String::new(),
                            };
                            self.mo = Some(b);
                        }
                        bang_bien::Viec::DongSua => self.mo = None,
                        bang_bien::Viec::DatNguon(b, n) => self.dat_nguon(&b, n),
                    }
                }
            }
            Tab::KetQua => self.bang_ho_so(ui),
        }
    }

    fn bang_ho_so(&mut self, ui: &mut egui::Ui) {
        use crate::giao_dien::bang::{bat_dau_bang, ke_duoi, o_so, cao_dau_bang, cao_dong_bang, VACH_DONG};
        use egui_extras::{Column, TableBuilder};
        let hien: Vec<usize> = (0..self.kq.ho_so.len()).collect();
        // Dải tiêu đề bảng hồ sơ cùng nền tiêu đề bảng biến (tab Mẫu)
        let dau = Rect::from_min_size(ui.cursor().min, egui::vec2(ui.available_width(), cao_dau_bang()));
        bat_dau_bang(ui);
        ui.painter().rect_filled(dau, 0.0, bang_bien::NEN_DAI_DAU);
        ui.painter().hline(dau.x_range(), dau.bottom() - 0.5, Stroke::new(1.0, VIEN_NHAT));
        let mut chon = None;
        TableBuilder::new(ui)
            .id_salt("ml_ho_so")
            .sense(Sense::click())
            .cell_layout(Layout::left_to_right(Align::Center))
            .column(Column::exact(chu_de::khung(28.0)))
            .column(Column::remainder().at_least(60.0).clip(true))
            .column(Column::exact(chu_de::khung(64.0)))
            .column(Column::exact(28.0))
            .header(cao_dau_bang(), |mut h| {
                for (i, t) in ["#", "Hồ sơ", "Số dòng", ""].into_iter().enumerate() {
                    h.col(|ui| o_so(ui, RichText::new(t).color(CHU_PHU), i != 1));
                }
            })
            .body(|body| {
                body.rows(cao_dong_bang(), hien.len(), |mut row| {
                    let i = hien[row.index()];
                    let h = &self.kq.ho_so[i];
                    row.set_selected(i == self.hs);
                    row.col(|ui| {
                        ke_duoi(ui, VACH_DONG);
                        o_so(ui, RichText::new((i + 1).to_string()).color(CHU_PHU), true);
                    });
                    row.col(|ui| {
                        ke_duoi(ui, VACH_DONG);
                        o_so(ui, RichText::new(if h.khoa.is_empty() { "(trống)" } else { h.khoa.as_str() }), false);
                    });
                    row.col(|ui| {
                        ke_duoi(ui, VACH_DONG);
                        o_so(ui, RichText::new(so_nguyen(h.dong.len())), true);
                    });
                    row.col(|ui| {
                        ke_duoi(ui, VACH_DONG);
                        if let Some(c) = &self.canh_bao_hs[i] {
                            let r = Rect::from_center_size(ui.max_rect().center(), egui::vec2(13.0, 13.0));
                            trang::dau_canh_bao(ui.painter(), r, CAM);
                            ui.interact(ui.max_rect(), ui.scope_id().with(("ml_canh_hs", i)), Sense::hover()).on_hover_text(c);
                        }
                    });
                    if row.response().clicked() {
                        chon = Some(i);
                    }
                });
            });
        if let Some(i) = chon {
            self.hs = i;
        }
    }

    fn thanh_cong_cu(&mut self, ui: &mut egui::Ui, trai: impl FnOnce(&mut Self, &mut egui::Ui)) {
        // Red Hat: cao bằng hàng tab "Mẫu · Kết quả" của cột trái (42) để hai đầu khối thẳng hàng
        let rh = crate::giao_dien::bang_kieu::bang(ui.ctx()).la_red_hat;
        let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), chu_de::khung(if rh { 42.0 } else { bang_bien::CAO_DAU })), Sense::hover());
        let nen = if rh { Color32::WHITE } else { bang_bien::NEN_DAI_DAU };
        ui.painter().rect_filled(r, 0.0, nen);
        ui.painter().hline(r.x_range(), r.bottom() - 0.5, Stroke::new(1.0, VIEN_NHAT));
        let mut con = ui.new_child(egui::UiBuilder::new().max_rect(r.shrink2(egui::vec2(12.0, 0.0))).layout(Layout::left_to_right(Align::Center)));
        con.spacing_mut().item_spacing.x = 6.0;
        trai(self, &mut con);
        con.with_layout(Layout::right_to_left(Align::Center), |ui| {
            use crate::giao_dien::bieu_tuong::{nut as nut_icon, BieuTuong};
            if nut_icon(ui, BieuTuong::KinhCong, "Phóng to", self.zoom < 2.0).clicked() {
                self.zoom = (self.zoom + 0.25).min(2.0);
            }
            ui.label(RichText::new(format!("{} %", (self.zoom * 100.0).round())).size(chu_de::co(12.0)).color(CHU_PHU));
            if nut_icon(ui, BieuTuong::KinhTru, "Thu nhỏ", self.zoom > 0.5).clicked() {
                self.zoom = (self.zoom - 0.25).max(0.5);
            }
        });
    }

    pub(super) fn khung_phai(&mut self, ui: &mut egui::Ui) {
        if self.mau.is_none() {
            // Mẫu không đúng yêu cầu: vẫn hiện nội dung mẫu, dải cảnh báo phía trên
            if let Some(trang) = &self.trang_mau_loi {
                let mau_chip = |_: &str| Loai::ChuaGhep.mau();
                let kieu = trang::KieuVe { zoom: self.zoom, mau_chip: Some(&mau_chip), sang: None };
                trang::ve(ui, "ml_trang_mau_loi", trang, &kieu, self.loi_mau.as_deref());
                return;
            }
            // Đã có file (hoặc vừa bỏ mẫu riêng) mà chưa có mẫu → làm nổi bước 2
            let noi_bat = (self.mau_chon.is_empty() && (self.da_bo_mau || self.du_lieu.is_some())).then_some(2);
            egui::Frame::new().show(ui, |ui| {
                ui.set_min_size(ui.available_size());
                let dang_doc = self.doc_nen.is_some();
                if let Some(crate::giao_dien::gioi_thieu::Bam::Chon) = crate::giao_dien::gioi_thieu::ve_noi_bat(ui, &crate::giao_dien::gioi_thieu::MUC_LUC, noi_bat) {
                    if !dang_doc && self.chon_file.is_none() {
                        self.chon_file = Some(chon_file_nen(&self.file, ui.ctx(), "Chọn file biên mục", super::DUOI_BIEN_MUC));
                    }
                }
            });
            return;
        }
        // Chọn mẫu trước file biên mục: chỉ xem tab Mẫu (màu theo vùng, chưa có "chưa ghép")
        let co_file = self.du_lieu.is_some();
        match if co_file { self.tab } else { Tab::Mau } {
            Tab::Mau => {
                // Chú thích màu kèm số biến từng loại (loại không có biến thì ẩn); số chưa ghép đậm cam
                let dem: Vec<(Loai, &str, usize)> = self.mau.as_ref().map_or_else(Vec::new, |m| {
                    let loai = |b: &str| if co_file { m.nhom.loai(&self.rb, b) } else { m.nhom.loai_vung(b) };
                    let so = |l: Loai| m.nhom.nhom.iter().flatten().filter(|b| loai(b) == l).count();
                    [(Loai::ThongTin, "thông tin hồ sơ"), (Loai::Bang, "bảng văn bản"), (Loai::TuDong, "tự động"), (Loai::ChuaGhep, "chưa ghép")].into_iter().map(|(l, t)| (l, t, so(l))).filter(|x| x.2 > 0).collect()
                });
                self.thanh_cong_cu(ui, |_, ui| {
                    for (loai, ten, so) in dem {
                        let (r, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), Sense::hover());
                        ui.painter().rect_filled(r, 2.0, loai.mau().0);
                        ui.label(RichText::new(ten).size(chu_de::co(11.5)).color(CHU_PHU));
                        let so = crate::giao_dien::chu_de::ChuDam::dam(RichText::new(so.to_string()).size(chu_de::co(11.5)));
                        ui.label(if loai == Loai::ChuaGhep { so.color(Color32::from_rgb(0xB8, 0x5F, 0x00)) } else { so.color(CHU) });
                        ui.add_space(6.0);
                    }
                    let goi_y = if co_file { "· bấm biến trên trang để sửa nguồn" } else { "· chọn file biên mục để ghép biến" };
                    ui.label(RichText::new(goi_y).size(chu_de::co(11.5)).color(CHU_MO));
                });
                let Some(m) = &self.mau else { return };
                let nhom = &m.nhom;
                let rb = &self.rb;
                let mau_chip = |t: &str| if co_file { nhom.loai(rb, t).mau() } else { nhom.loai_vung(t).mau() };
                let kieu = trang::KieuVe { zoom: self.zoom, mau_chip: Some(&mau_chip), sang: self.sang.as_deref() };
                let ph = trang::ve(ui, "ml_trang_mau", &m.trang, &kieu, None);
                if ui.ui_contains_pointer() {
                    self.sang = ph.re;
                }
                if let Some(b) = ph.bam.filter(|_| co_file) {
                    if !m.nhom.nhom[2].contains(&b) {
                        self.o_go = match self.rb.nguon(&b) {
                            Some(Nguon::Hang(h)) => h.clone(),
                            _ => String::new(),
                        };
                        self.mo = Some(b);
                    }
                }
            }
            Tab::KetQua => {
                let n = self.kq.ho_so.len();
                if n == 0 {
                    ui.add_space(24.0);
                    ui.vertical_centered(|ui| ui.label(RichText::new("Chưa có hồ sơ — kiểm tra cột Nhóm theo / dòng tiêu đề").color(CHU_PHU)));
                    return;
                }
                self.hs = self.hs.min(n - 1);
                let ten = self.kq.ho_so[self.hs].khoa.clone();
                let so_dong = self.kq.ho_so[self.hs].dong.len();
                self.thanh_cong_cu(ui, |s, ui| {
                    use crate::giao_dien::bieu_tuong::{nut as nut_icon, BieuTuong};
                    if nut_icon(ui, BieuTuong::TraiChevron, "Hồ sơ trước", s.hs > 0).clicked() {
                        s.hs -= 1;
                    }
                    ui.label(RichText::new(format!("{} / {}", s.hs + 1, n)).size(chu_de::co(12.0)));
                    if nut_icon(ui, BieuTuong::PhaiChevron, "Hồ sơ sau", s.hs + 1 < n).clicked() {
                        s.hs += 1;
                    }
                    ui.add_space(8.0);
                    ui.label(RichText::new(format!("Mục lục hồ sơ {ten} · {so_dong} dòng")).size(chu_de::co(12.0)).color(CHU_PHU));
                });
                if self.trang_kq.as_ref().is_none_or(|(h, p, _)| *h != self.hs || *p != self.phien_rb) {
                    let khoi = match (&self.mau, &self.du_lieu) {
                        (Some(m), Some(d)) => crate::chuc_nang::muc_luc::core::ghep::ghep(&m.db, &d.bang, &self.kq.ho_so[self.hs], &self.rb).and_then(|b| mo_phong::mo_phong(&b)).unwrap_or_else(|e| {
                            // Không dựng được trang xem trước: hiện lý do trên trang thay vì trang trắng
                            vec![Khoi::Doan(mo_phong::Doan { chu: format!("Không xem trước được hồ sơ này: {e}"), can: mo_phong::Can::Trai, dam: false, co: None })]
                        }),
                        _ => Vec::new(),
                    };
                    self.trang_kq = Some((self.hs, self.phien_rb, khoi));
                }
                let kieu = trang::KieuVe { zoom: self.zoom, mau_chip: None, sang: None };
                let canh_bao = self.canh_bao_hs.get(self.hs).cloned().flatten();
                if let Some((_, _, khoi)) = &self.trang_kq {
                    trang::ve(ui, "ml_trang_kq", khoi, &kieu, canh_bao.as_deref());
                }
            }
        }
    }

    pub(super) fn dong_day(&mut self, ui: &mut egui::Ui, cfg: &CauHinhMucLuc) {
        ui.horizontal(|ui| {
            if self.sinh.is_none() {
                if let Some((kq, _)) = &self.da_luu_mau {
                    let (r, _) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), Sense::hover());
                    crate::giao_dien::bieu_tuong::ve(ui.painter(), r, crate::giao_dien::bieu_tuong::BieuTuong::ThongTin, CHU_PHU);
                    match kq {
                        Ok(p) => {
                            ui.label(RichText::new(format!("Đã lưu mẫu {}: {}", ten_mau(&self.mau_chon), p.display())).color(CHU_PHU));
                            if ui.link("Mở thư mục").clicked() {
                                if let Some(cha) = p.parent() {
                                    crate::giao_dien::chon_thu_muc::mo_bang_he_dieu_hanh(cha);
                                }
                            }
                        }
                        Err(e) => {
                            ui.label(RichText::new(format!("Không lưu được mẫu: {e}")).color(DO));
                        }
                    }
                    self.nut_day(ui, cfg);
                    return;
                }
            }
            // Như prototype: nhãn xám, số đậm ("Hồ sơ: **22**; Văn bản: **326**")
            let (thuong, dam) = (crate::giao_dien::widget::chu_dong(CHU_PHU, false), crate::giao_dien::widget::chu_dong(CHU, true));
            let job = self.chu_trang_thai(&thuong, &dam);
            if !job.text.is_empty() {
                let (r, _) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), Sense::hover());
                crate::giao_dien::bieu_tuong::ve(ui.painter(), r, crate::giao_dien::bieu_tuong::BieuTuong::ThongTin, CHU_PHU);
                ui.label(job);
            }
            self.nut_day(ui, cfg);
        });
    }

    /// Bên phải dòng đáy: ☐ Kèm PDF + nút Sinh mục lục / Dừng.
    fn nut_day(&mut self, ui: &mut egui::Ui, cfg: &CauHinhMucLuc) {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if let Some(s) = &self.sinh {
                    if ui.add(nut_mau("Dừng", DO).min_size(egui::vec2(chu_de::khung(130.0), chu_de::khung(28.0)))).on_hover_text("Dừng sau hồ sơ đang làm").clicked() {
                        s.dung.store(true, Ordering::Relaxed);
                    }
                } else {
                    let bat = self.co_the_sinh();
                    let goi_y = if !self.co_du_lieu() { "Chọn file biên mục và mẫu trước".to_string() } else if let Some(l) = self.kq.loi.first() { l.clone() } else { format!("Ghi ra: {}", self.thu_muc_ra(cfg).display()) };
                    if ui.add_enabled(bat, nut_mau("Sinh mục lục", if bat { XANH_LA } else { NUT_TAT }).min_size(egui::vec2(chu_de::khung(130.0), chu_de::khung(28.0)))).on_disabled_hover_text(&goi_y).clicked() {
                        self.yeu_cau_sinh = true;
                    }
                }
                ui.add(egui::Checkbox::new(&mut self.kem_pdf, "Kèm PDF")).on_hover_text("Ghi thêm PDF cạnh mỗi DOCX (cần cài Word hoặc LibreOffice)");
        });
    }
}
