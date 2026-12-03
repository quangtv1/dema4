//! Cột trái **Danh sách** (như prototype): mặc định mở rộng; thu nhỏ thành dải dọc 34 px (chữ "Danh sách" xoay dọc +
//! số file); kéo mép phải đổi rộng 200–520 (bấm đúp: 282). Tiêu đề "Danh sách (tick/tổng)" + "đang hiện m"; hàng sắp
//! xếp Tên file / Trang (1 cột mỗi lần); ô lọc tên + ô lọc gộp (trạng thái hoặc gõ số trang); dòng file: ô tick ·
//! tên · biểu tượng trạng thái · số trang; **Lọc nâng cao** (khổ / chiều / dải trang) thu gọn mặc định, áp khi bấm
//! Áp dụng.

use eframe::egui::{self, Color32, Rect, Sense, Stroke};

use super::thiet_ke as tk;
use super::widget::{self, font, font_dam};
use super::{icon_svg, khop_nang_cao, khop_so, LocNangCao, LocTrangThai, ManXoaGhim, SapTheo};
use crate::chuc_nang::xoa_ghim::core::xuat::TrangThai;

const KHO: [&str; 8] = ["A0", "A1", "A2", "A3", "A4", "A5", "A6", "A7"];
/// Hàng ô tick trong Lọc nâng cao (hộp 13–14 px + chữ 12,5).
const CAO_O_TICK: f32 = 18.0; // viết theo cỡ Vừa, dùng qua `tk::kh`

impl ManXoaGhim {
    /// Mặc định mở rộng (cả màn trống); người dùng bấm thu / mở thì giữ tới khi mở file / thư mục khác hoặc đóng.
    pub(super) fn ds_mo_rong(&self) -> bool {
        self.ds_mo.unwrap_or(true)
    }

    /// Thứ tự hiện: lọc tên (NFC, không phân biệt hoa thường) + lọc gộp + Lọc nâng cao; sắp tên tự nhiên / số trang.
    pub(super) fn thu_tu_hien(&self) -> Vec<usize> {
        let goc = self.thu_muc.clone().unwrap_or_default();
        let ten = |i: usize| self.ds[i].0.strip_prefix(&goc).unwrap_or(&self.ds[i].0).to_string_lossy().into_owned();
        let loc = crate::chung::duong_dan::nfc(&self.loc_ten.trim().to_lowercase());
        let so = khop_so(&self.loc_so);
        let nc = self.loc_nc_ap.as_ref().filter(|_| self.loc_nc_bat);
        let mut ds: Vec<usize> = (0..self.ds.len())
            .filter(|&i| loc.is_empty() || crate::chung::duong_dan::nfc(&ten(i).to_lowercase()).contains(&loc))
            .filter(|&i| match &so {
                Some(f) => self.thong_tin.get(i).and_then(Option::as_ref).is_some_and(|t| f(t.so_trang)),
                None => self.loc_so.trim().is_empty() && self.khop_trang_thai(i),
            })
            .filter(|&i| nc.is_none_or(|l| self.thong_tin.get(i).and_then(Option::as_ref).is_some_and(|t| khop_nang_cao(t, l, &self.quy_tac))))
            .collect();
        match self.sap_theo {
            SapTheo::Ten => ds.sort_by(|&a, &b| crate::chung::duyet_thu_muc::so_ten_tu_nhien(&ten(a), &ten(b))),
            SapTheo::Trang => ds.sort_by_key(|&i| (self.thong_tin.get(i).and_then(Option::as_ref).map_or(0, |t| t.so_trang), i)),
        }
        if self.sap_giam {
            ds.reverse();
        }
        ds
    }

    fn khop_trang_thai(&self, i: usize) -> bool {
        let tt = self.trang_thai_file(i);
        match self.loc_tt {
            LocTrangThai::TatCa => true,
            LocTrangThai::CanChay => !matches!(tt, Some(TrangThai::DaXoa { dung_cau_hinh: true })),
            LocTrangThai::ChuaXoa => matches!(tt, Some(TrangThai::ChuaXoa) | None),
            LocTrangThai::DaXoa => matches!(tt, Some(TrangThai::DaXoa { dung_cau_hinh: true })),
            LocTrangThai::DaDoi => matches!(tt, Some(TrangThai::DaXoa { dung_cau_hinh: false })),
            LocTrangThai::MatKetQua => matches!(tt, Some(TrangThai::KetQuaMat)),
        }
    }

    pub(super) fn danh_sach(&mut self, ui: &mut egui::Ui) {
        if !self.ds_mo_rong() {
            self.dai_thu_nho(ui);
            return;
        }
        let rong = self.cfg.rong_ds.clamp(tk::DS_RONG_MIN, tk::DS_RONG_MAX);
        // Kéo mép phải đổi bề rộng: dùng tay nắm có sẵn của Panel (nằm trên màn trang, không bị vùng trang che mất)
        let kq = egui::Panel::left("xg_ds").resizable(true).default_size(rong).size_range(tk::DS_RONG_MIN..=tk::DS_RONG_MAX).show_separator_line(false).frame(egui::Frame::new().fill(Color32::WHITE)).show(ui, |ui_panel| {
            // Panel lấy bề rộng theo nội dung → nội dung đã trải hết bề rộng thì kéo nhỏ không được. Vẽ trong ô con
            // giới hạn đúng bề rộng panel (cắt phần thừa) để kéo nhỏ được tới mức tối thiểu.
            // Chỉ viền phải 1 px như prototype (`.list{border-right}`); panel vẫn chiếm hết bề rộng (không co dần)
            let o_panel = ui_panel.max_rect();
            let o_ds = o_panel.with_max_x(o_panel.right() - 1.0);
            ui_panel.painter().vline(o_ds.right() + 0.5, ui_panel.max_rect().y_range(), Stroke::new(1.0, tk::VIEN_KHUNG));
            let mut con = ui_panel.new_child(egui::UiBuilder::new().max_rect(o_ds).layout(egui::Layout::top_down(egui::Align::Min)));
            con.set_clip_rect(o_ds.intersect(ui_panel.clip_rect()));
            ui_panel.expand_to_include_rect(o_panel);
            self.than_ds(&mut con);
        });
        self.nho_rong_ds(ui, kq.response.rect.width());
    }

    /// Thân cột Danh sách (tiêu đề, sắp xếp, lọc, các dòng, Lọc nâng cao) — dùng chung Cổ điển và Red Hat.
    pub(super) fn than_ds(&mut self, ui: &mut egui::Ui) {
        // Các hàng (tiêu đề 32, sắp xếp 28, lọc, danh sách) nối liền như prototype
        ui.spacing_mut().item_spacing.y = 0.0;
        self.tieu_de_ds(ui);
        if self.thu_muc.is_none() {
            ui.add_space(24.0);
            ui.vertical_centered(|ui| ui.label(egui::RichText::new("Chưa mở file hoặc thư mục.").font(font(tk::CHU_CO)).color(tk::CHU_PHU)));
        } else {
            self.hang_sap_xep(ui);
            self.hang_loc(ui);
            // Khối Lọc nâng cao đo ở khung trước → danh sách chừa đúng chỗ, nút Áp dụng không bị cắt
            let cao_ds = (ui.available_height() - self.cao_nc).max(40.0);
            ui.allocate_ui(egui::vec2(ui.available_width(), cao_ds), |ui| self.cac_dong(ui));
            // Đo đúng phần khối chiếm (scope riêng) — min_rect của cả cột luôn chạm đáy nên không co lại được
            let cao = ui.scope(|ui| self.loc_nang_cao(ui)).response.rect.height();
            if (cao - self.cao_nc).abs() > 0.5 {
                self.cao_nc = cao;
                ui.ctx().request_repaint();
            }
        }
    }

    /// Ghi bề rộng Danh sách vào cấu hình khi thả chuột (đang kéo chỉ nhớ tạm). `w` = bề rộng panel hiện tại.
    pub(super) fn nho_rong_ds(&mut self, ui: &egui::Ui, w: f32) {
        if ui.input(|i| i.pointer.any_down()) {
            if (w - self.cfg.rong_ds).abs() > 0.5 {
                self.rong_keo = Some(w);
            }
        } else if let Some(w) = self.rong_keo.take() {
            self.doi_cfg(|c| c.rong_ds = w);
        }
    }

    /// Dải thu nhỏ: ▸| · "Danh sách" dọc · số file; bấm bất kỳ đâu → mở rộng.
    fn dai_thu_nho(&mut self, ui: &mut egui::Ui) {
        // `.rail`: nền #f3f4f6 (rê #eceef1), chỉ viền phải
        egui::Panel::left("xg_ds_nho").resizable(false).show_separator_line(false).exact_size(tk::kh(tk::DS_DAI_THU_NHO)).frame(egui::Frame::new().fill(tk::NEN_DS_TIEU_DE)).show(ui, |ui| self.noi_dung_dai(ui));
    }

    /// Nội dung dải thu nhỏ trong ô `ui.max_rect()`: icon mở, chữ "Danh sách" xoay dọc, số file. Bấm → mở rộng.
    pub(super) fn noi_dung_dai(&mut self, ui: &mut egui::Ui) {
        {
            let rh = widget::la_red_hat();
            let o = ui.max_rect();
            let ph = ui.interact(o, ui.scope_id().with("dai_thu_nho"), Sense::click());
            let p = ui.painter();
            if ph.hovered() && !rh {
                p.rect_filled(o, 0.0, tk::NEN_NUT_HOVER);
            }
            if !rh {
                p.vline(o.right() - 0.5, o.y_range(), Stroke::new(1.0, tk::VIEN_KHUNG));
            }
            let tren = egui::pos2(o.center().x, o.top() + 6.0 + 11.0);
            icon_svg::ve(ui, Rect::from_center_size(tren, egui::vec2(12.0, 12.0)), "mo_ds", None);
            let g = p.layout_no_wrap("Danh sách".to_owned(), font(tk::CHU_CO), Color32::from_rgb(0x37, 0x41, 0x51));
            let (gw, gh) = (g.size().x, g.size().y);
            // Xoay −90°: đọc từ dưới lên; đỉnh chữ nằm trên đáy khung chữ
            let goc = egui::pos2(o.center().x - gh / 2.0, tren.y + 21.0 + gw);
            p.add(egui::epaint::TextShape::new(goc, g, Color32::from_rgb(0x37, 0x41, 0x51)).with_angle(-std::f32::consts::FRAC_PI_2));
            if self.thu_muc.is_some() {
                let so = self.ds.len().to_string();
                let gs = p.layout_no_wrap(so, font(10.5), Color32::WHITE);
                let r = Rect::from_center_size(egui::pos2(o.center().x, tren.y + 21.0 + gw + 10.0 + 8.0), egui::vec2(gs.size().x + 10.0, tk::kh(15.0)));
                p.rect_filled(r, 8.0, widget::xanh());
                p.galley(r.center() - gs.size() / 2.0, gs, Color32::WHITE);
            }
            ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Mở rộng danh sách"));
            if ph.on_hover_text("Mở rộng danh sách").clicked() {
                self.ds_mo = Some(true);
            }
        }
    }

    fn tieu_de_ds(&mut self, ui: &mut egui::Ui) {
        let (o, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), tk::kh(tk::DS_CAO_TIEU_DE)), Sense::hover());
        if !widget::la_red_hat() {
            ui.painter().rect_filled(o, 0.0, tk::NEN_DS_TIEU_DE);
        }
        ui.painter().hline(o.x_range(), o.bottom() - 0.5, Stroke::new(1.0, Color32::from_rgb(0xE3, 0xE5, 0xE8)));
        let mut con = ui.new_child(egui::UiBuilder::new().max_rect(o.shrink2(egui::vec2(10.0, 0.0)).with_max_x(o.right() - 6.0)).layout(egui::Layout::left_to_right(egui::Align::Center)));
        let tieu_de = if self.thu_muc.is_none() {
            "Danh sách".to_string()
        } else if self.mot_file.is_some() {
            "Danh sách (1/1)".to_string()
        } else {
            format!("Danh sách ({}/{})", self.chon_chay.iter().filter(|&&c| c).count(), self.ds.len())
        };
        // Red Hat: "Danh sách" đậm, số file bên cạnh chữ nhạt (như prototype)
        if widget::la_red_hat() {
            let (ten, so) = tieu_de.split_once(" (").map_or((tieu_de.as_str(), String::new()), |(a, b)| (a, b.trim_end_matches(')').to_string()));
            con.label(egui::RichText::new(ten).font(font(13.5)).color(tk::CHU));
            if !so.is_empty() {
                con.label(egui::RichText::new(so).font(font(12.5)).color(tk::CHU_PHU));
            }
        } else {
            con.label(egui::RichText::new(tieu_de).font(font(tk::CHU_CO)).color(tk::CHU));
        }
        con.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let r = widget::nut_icon(ui, "thu_ds", 12.0, (22.0, 22.0), false, "Thu nhỏ danh sách");
            if r.on_hover_text("Thu nhỏ danh sách").clicked() {
                self.ds_mo = Some(false);
            }
            if self.thu_muc.is_some() && self.mot_file.is_none() {
                let hien = self.thu_tu_hien().len();
                if hien < self.ds.len() {
                    ui.add_space(6.0);
                    ui.label(egui::RichText::new(format!("đang hiện {hien}")).font(font(tk::CHU_CO)).color(tk::CHU_PHU));
                }
            }
        });
    }

    fn hang_sap_xep(&mut self, ui: &mut egui::Ui) {
        let (o, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), tk::kh(tk::DS_CAO_HANG_SAP)), Sense::hover());
        if !widget::la_red_hat() {
            ui.painter().rect_filled(o, 0.0, tk::NEN_HANG_SAP);
        }
        ui.painter().hline(o.x_range(), o.bottom() - 0.5, Stroke::new(1.0, Color32::from_rgb(0xEC, 0xEE, 0xF1)));
        let mut con = ui.new_child(egui::UiBuilder::new().max_rect(o.shrink2(egui::vec2(10.0, 0.0))).layout(egui::Layout::left_to_right(egui::Align::Center)));
        con.spacing_mut().item_spacing.x = 8.0;
        let mut tat_ca = !self.chon_chay.is_empty() && self.chon_chay.iter().all(|&c| c);
        let r = widget::tick(&mut con, &mut tat_ca, "");
        r.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, tat_ca, "Chọn mọi file"));
        if r.on_hover_text("Chọn / bỏ chọn mọi file").changed() {
            self.chon_chay.iter_mut().for_each(|c| *c = tat_ca);
        }
        let mut nut_sap = |ui: &mut egui::Ui, theo: SapTheo, ten: &str| {
            let dang = self.sap_theo == theo;
            let chu = if dang { format!("{ten} {}", if self.sap_giam { "↓" } else { "↑" }) } else { ten.to_string() };
            let r = ui.add(egui::Label::new(egui::RichText::new(chu).font(font(tk::CHU_CO)).color(if dang { tk::XANH_DAM_CHU } else { tk::CHU })).sense(Sense::click()));
            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Sắp theo {ten}")));
            if r.on_hover_text(format!("Sắp theo {} — bấm lại để đảo chiều", ten.to_lowercase())).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                if dang {
                    self.sap_giam = !self.sap_giam;
                } else {
                    self.sap_theo = theo;
                    self.sap_giam = false;
                }
            }
        };
        nut_sap(&mut con, SapTheo::Ten, "Tên file");
        con.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| nut_sap(ui, SapTheo::Trang, "Trang"));
    }

    /// Ô lọc tên + ô lọc gộp (chọn trạng thái ▾ hoặc gõ số trang).
    fn hang_loc(&mut self, ui: &mut egui::Ui) {
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.add_space(8.0);
            ui.spacing_mut().item_spacing.x = 6.0;
            let rong_gop = tk::cc(118.0);
            let rong_ten = (ui.available_width() - rong_gop - 14.0).max(60.0);
            let te = ui.add(
                egui::TextEdit::singleline(&mut self.loc_ten)
                    .hint_text("Lọc tên file…")
                    .desired_width(rong_ten)
                    .min_size(egui::vec2(rong_ten, tk::kh(tk::CAO_NUT)))
                    .align(egui::Align2::LEFT_CENTER)
                    .margin(egui::Margin { left: 24, right: 6, top: 0, bottom: 0 }),
            );
            icon_svg::ve(ui, Rect::from_min_size(egui::pos2(te.rect.left() + 7.0, te.rect.center().y - 6.0), egui::vec2(12.0, 12.0)), "kinh_lup", None);
            te.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Lọc tên file"));
            // Ô lọc gộp: chữ gõ = số trang; trống = hiện tên trạng thái làm chữ mờ đậm
            let o = ui.allocate_ui(egui::vec2(rong_gop, tk::kh(tk::CAO_NUT)), |ui| {
                let te = ui.add(
                    egui::TextEdit::singleline(&mut self.loc_so)
                        .desired_width(rong_gop - 22.0)
                        .min_size(egui::vec2(rong_gop, tk::kh(tk::CAO_NUT)))
                        .align(egui::Align2::LEFT_CENTER)
                        .margin(egui::Margin { left: 8, right: 22, top: 0, bottom: 0 }),
                );
                // Chữ gợi ý (`::placeholder{color:#1f2328}`) = tên trạng thái đang lọc, hiện khi ô trống
                if self.loc_so.is_empty() {
                    ui.painter().text(egui::pos2(te.rect.left() + 8.0, te.rect.center().y), egui::Align2::LEFT_CENTER, self.loc_tt.ten(), font(tk::CHU_CO), tk::CHU);
                }
                te.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Lọc trạng thái / số trang"));
                te.on_hover_text("Chọn trạng thái, hoặc gõ số trang: 1-3, 7, >10, <5");
            });
            let r_o = o.response.rect;
            let nut = Rect::from_min_size(egui::pos2(r_o.right() - 21.0, r_o.top() + 1.0), egui::vec2(20.0, r_o.height() - 2.0));
            let mut con = ui.new_child(egui::UiBuilder::new().max_rect(nut));
            // Nút `.cb` 20 px sát phải ô (right 1): caret 8 px #444 giữa nút
            icon_svg::ve(ui, Rect::from_center_size(nut.center(), egui::vec2(8.0, 8.0)), "caret", None);
            let nut = egui::Button::new("").frame(false).min_size(nut.size());
            let cau_hinh = egui::containers::menu::MenuConfig::new().style(widget::kieu_drop);
            let (menu, _) = egui::containers::menu::MenuButton::from_button(nut).config(cau_hinh).ui(&mut con, |ui| {
                // Như prototype: mục đang lọc có "✓ " đầu chữ, chữ thường
                for l in LocTrangThai::DS {
                    let dang = self.loc_tt == l && self.loc_so.trim().is_empty();
                    let chu = if dang { format!("✓ {}", l.ten()) } else { l.ten().to_string() };
                    if widget::dong_drop(ui, &chu, tk::cc(198.0)).clicked() {
                        self.loc_tt = l;
                        self.loc_so.clear();
                        ui.close();
                    }
                }
                widget::vach_drop(ui);
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.add_space(14.0);
                    ui.label(egui::RichText::new("Hoặc gõ số trang vào ô:\n1-3, 7, >10, <5").font(font(tk::CHU_NHO)).color(tk::CHU_PHU));
                });
                ui.add_space(6.0);
            });
            menu.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Mở danh sách lọc"));
        });
        // Đệm dưới 3 (`padding:6px 8px 3px`), rồi viền trên 1 px của danh sách
        ui.add_space(3.0);
        let y = ui.cursor().top();
        ui.painter().hline(ui.max_rect().x_range(), y + 0.5, Stroke::new(1.0, Color32::from_rgb(0xEC, 0xEE, 0xF1)));
        ui.add_space(1.0);
    }

    fn cac_dong(&mut self, ui: &mut egui::Ui) {
        let goc = self.thu_muc.clone().unwrap_or_default();
        let hien = self.thu_tu_hien();
        let mut chon = None;
        ui.spacing_mut().item_spacing.y = 0.0;
        egui::ScrollArea::vertical().id_salt("xg_ds_cuon").auto_shrink([false, false]).show_rows(ui, tk::kh(tk::DS_CAO_DONG), hien.len().max(1), |ui, hang| {
            ui.spacing_mut().item_spacing.y = 0.0;
            if hien.is_empty() {
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    ui.add_space(12.0);
                    ui.label(egui::RichText::new("Không có file khớp bộ lọc.").font(font(tk::CHU_CO)).color(tk::CHU_PHU));
                });
                return;
            }
            for i in hang.filter_map(|k| hien.get(k).copied()) {
                let (o, ph) = ui.allocate_exact_size(egui::vec2(ui.available_width(), tk::kh(tk::DS_CAO_DONG)), Sense::click());
                let p = ui.painter().clone();
                if i == self.chon {
                    p.rect_filled(o, 0.0, if widget::la_red_hat() { crate::giao_dien::rh::mau_cn(ui.ctx(), crate::giao_dien::rh::M_GHIM).n } else { tk::NEN_DONG_CHON });
                } else if ph.hovered() {
                    p.rect_filled(o, 0.0, if widget::la_red_hat() { crate::giao_dien::rh::XAM } else { tk::NEN_DONG_HOVER });
                }
                // Kẻ đứt dưới dòng
                p.add(egui::Shape::dashed_line(&[o.left_bottom() + egui::vec2(0.0, -0.5), o.right_bottom() + egui::vec2(0.0, -0.5)], Stroke::new(1.0, tk::VIEN_DONG), 3.0, 2.0));
                let mut con = ui.new_child(egui::UiBuilder::new().max_rect(o.shrink2(egui::vec2(10.0, 0.0))).layout(egui::Layout::left_to_right(egui::Align::Center)));
                con.spacing_mut().item_spacing.x = 8.0;
                let ten_file = self.ds[i].0.file_name().map(|t| t.to_string_lossy().into_owned()).unwrap_or_default();
                if let Some(c) = self.chon_chay.get_mut(i) {
                    widget::tick(&mut con, c, "").widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, *c, format!("Chọn {ten_file}")));
                }
                let ten = self.ds[i].0.strip_prefix(&goc).unwrap_or(&self.ds[i].0).display().to_string();
                let so = self.thong_tin.get(i).and_then(Option::as_ref).map_or(String::new(), |t| t.so_trang.to_string());
                let (bt, goi_y) = match self.trang_thai_file(i) {
                    None | Some(TrangThai::ChuaXoa) => ("tt_chua", "Chưa xoá ghim"),
                    Some(TrangThai::DaXoa { dung_cau_hinh: true }) => ("tt_xong", "Đã xoá ghim — đúng vùng / tuỳ chọn hiện tại"),
                    Some(TrangThai::DaXoa { dung_cau_hinh: false }) => ("tt_doi", "Đã xoá nhưng vùng / tuỳ chọn đã đổi — sẽ chạy lại"),
                    Some(TrangThai::KetQuaMat) => ("tt_mat", "File kết quả không còn / bị thay — sẽ chạy lại"),
                };
                // Cột phải cố định: số trang canh phải (26) · cách 8 · trạng thái (14) — như prototype
                let x_phai = o.right() - 10.0;
                let o_tt = Rect::from_center_size(egui::pos2(x_phai - tk::cc(26.0) - 8.0 - 7.0, o.center().y), egui::vec2(14.0, 14.0));
                let mau_ten = if i == self.chon { tk::XANH_DAM_CHU } else { tk::CHU };
                let x_ten = con.cursor().min.x;
                // Trước ô trạng thái (phải → trái): huy hiệu số trang bỏ, chấm màu file có xoay / nghiêng
                let mut x_ngoai = o_tt.left() - 8.0;
                let so_bo = self.tinh_trang.get(i).map_or(0, |t| t.trang_trang.len());
                if so_bo > 0 {
                    let g = p.layout_no_wrap(so_bo.to_string(), font(10.5), Color32::WHITE);
                    let o_huy = Rect::from_center_size(egui::pos2(x_ngoai - (g.size().x + 10.0) / 2.0, o.center().y), egui::vec2(g.size().x + 10.0, tk::kh(15.0)));
                    p.rect_filled(o_huy, 7.5, tk::CHU_PHU);
                    p.galley(o_huy.center() - g.size() / 2.0, g, Color32::WHITE);
                    con.interact(o_huy, con.scope_id().with(("xg_bo", i)), Sense::hover()).on_hover_text(format!("{so_bo} trang trắng sẽ bỏ khi thực hiện"));
                    x_ngoai = o_huy.left() - 6.0;
                }
                if self.co_xoay_nghieng(i) {
                    let o_cham = Rect::from_center_size(egui::pos2(x_ngoai - 4.0, o.center().y), egui::vec2(8.0, 8.0));
                    p.circle_filled(o_cham.center(), 3.5, tk::CAM_CHU);
                    con.interact(o_cham.expand(3.0), con.scope_id().with(("xg_xoay", i)), Sense::hover()).on_hover_text("Có xoay / nghiêng");
                    x_ngoai = o_cham.left() - 6.0;
                }
                let o_ten = Rect::from_min_max(egui::pos2(x_ten, o.top()), egui::pos2(x_ngoai, o.bottom()));
                let mut ui_ten = con.new_child(egui::UiBuilder::new().max_rect(o_ten).layout(egui::Layout::left_to_right(egui::Align::Center)));
                ui_ten.add(egui::Label::new(egui::RichText::new(&ten).font(font(tk::CHU_CO)).color(mau_ten)).truncate().selectable(false));
                icon_svg::ve(&con, Rect::from_center_size(o_tt.center(), egui::vec2(11.0, 11.0)), bt, None);
                con.interact(o_tt, con.scope_id().with(("xg_tt", i)), Sense::hover()).on_hover_text(goi_y);
                p.text(egui::pos2(x_phai, o.center().y), egui::Align2::RIGHT_CENTER, so, font(tk::CHU_CO), tk::CHU_PHU);
                if ph.clicked() {
                    chon = Some(i);
                }
            }
        });
        if self.bo.tm.ghi.kieu == crate::chuc_nang::xoa_ghim::core::kho::KieuGhi::CanhFile && self.mot_file.is_none() {
            ui.label(egui::RichText::new("   Đã ẩn các file kết quả *_xoaghim.pdf nằm cạnh file gốc.").font(font(tk::CHU_NHO)).color(tk::CHU_PHU));
        }
        if let Some(i) = chon {
            self.chon_file(i);
        }
    }

    /// Khối Lọc nâng cao ở đáy cột (như prototype): hàng 30 px gồm ô bật / tắt · "Lọc nâng cao" đậm (+ "· đang lọc")
    /// · mũi thu / mở; mở ra: khổ (lưới 4 cột), chiều, dải trang, ghi chú, nút Bỏ lọc / Áp dụng. Chỉ áp khi bấm Áp dụng;
    /// tắt ô thì giữ điều kiện đã áp nhưng không lọc.
    fn loc_nang_cao(&mut self, ui: &mut egui::Ui) {
        let o = ui.available_rect_before_wrap();
        if !widget::la_red_hat() {
            ui.painter().rect_filled(o, 0.0, tk::NEN_HANG_SAP);
        }
        ui.painter().hline(o.x_range(), o.top() + 0.5, Stroke::new(1.0, tk::VIEN_KHUNG));
        let (o_hang, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), tk::kh(30.0)), Sense::hover());
        let mut hang = ui.new_child(egui::UiBuilder::new().max_rect(o_hang.shrink2(egui::vec2(10.0, 0.0))).layout(egui::Layout::left_to_right(egui::Align::Center)));
        hang.spacing_mut().item_spacing.x = 0.0;
        let mut bat = self.loc_nc_bat;
        let r = widget::tick(&mut hang, &mut bat, "");
        r.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, bat, "Bật / tắt lọc nâng cao"));
        if r.on_hover_text("Bật / tắt lọc nâng cao").changed() {
            self.loc_nc_bat = bat;
        }
        hang.add_space(8.0);
        let mut job = egui::text::LayoutJob::default();
        job.append("Lọc nâng cao", 0.0, egui::TextFormat::simple(font_dam(tk::CHU_CO), tk::CHU));
        if self.loc_nc_bat && self.loc_nc_ap.is_some() {
            job.append(" · đang lọc", 0.0, egui::TextFormat::simple(font(tk::CHU_CO), tk::XANH_DAM_CHU));
        }
        let o_mui = Rect::from_center_size(egui::pos2(o_hang.right() - 6.0 - 11.0, o_hang.center().y), egui::vec2(22.0, 22.0));
        let o_chu = Rect::from_min_max(egui::pos2(hang.cursor().min.x, o_hang.top()), egui::pos2(o_mui.left(), o_hang.bottom()));
        let ph_chu = hang.interact(o_chu, hang.scope_id().with("xg_nc_chu"), Sense::click());
        let g = hang.painter().layout_job(job);
        hang.painter().galley(egui::pos2(o_chu.left(), o_hang.center().y - g.size().y / 2.0), g, tk::CHU);
        let ph_mui = hang.interact(o_mui, hang.scope_id().with("xg_nc_mui"), Sense::click());
        // Mũi ⌄ 12 px #444; thu gọn: xoay 180°
        let anh = icon_svg::anh(hang.ctx(), "chev_xuong", None, egui::vec2(12.0, 12.0));
        let anh = if self.loc_nc_mo { anh } else { anh.rotate(std::f32::consts::PI, egui::vec2(0.5, 0.5)) };
        anh.paint_at(&hang, Rect::from_center_size(o_mui.center(), egui::vec2(12.0, 12.0)));
        ph_mui.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, if self.loc_nc_mo { "Thu gọn lọc nâng cao" } else { "Mở lọc nâng cao" }));
        if ph_mui.on_hover_text(if self.loc_nc_mo { "Thu gọn" } else { "Mở rộng" }).clicked() || ph_chu.clicked() {
            self.loc_nc_mo = !self.loc_nc_mo;
        }
        if !self.loc_nc_mo {
            return;
        }
        // Khổ / chiều không có trang nào trong các file đang mở → ô mờ, không bấm được (khổ xếp theo quy tắc Đếm trang A4)
        let (co_kho, co_ngang, co_doc) = super::co_mat(&self.thong_tin, &self.quy_tac);
        let mut ap = false;
        let mut bo = false;
        egui::Frame::new().inner_margin(egui::Margin { left: 12, right: 12, top: 2, bottom: 10 }).show(ui, |ui| {
            if !self.loc_nc_bat {
                ui.disable();
                ui.multiply_opacity(0.5);
            }
            ui.spacing_mut().item_spacing.y = 6.0;
            let phu = |ui: &mut egui::Ui, t: &str, co: f32| ui.label(egui::RichText::new(t).font(font(co)).color(tk::CHU_PHU));
            phu(ui, "Có trang khổ:", tk::CHU_CO);
            // Lưới 4 cột, khe 4 × 8
            let rong_cot = ((ui.available_width() - 3.0 * 8.0) / 4.0).floor();
            ui.scope(|ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                ui.spacing_mut().interact_size.y = tk::kh(CAO_O_TICK);
                for dong in KHO.chunks(4).enumerate() {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        for (j, k) in dong.1.iter().enumerate() {
                            let i = dong.0 * 4 + j;
                            let mut b = self.loc_nc.kho[i] && co_kho[i];
                            let mau = if b { tk::CHU } else { tk::CHU_MO };
                            let (o, _) = ui.allocate_exact_size(egui::vec2(rong_cot, tk::kh(CAO_O_TICK)), Sense::hover());
                            let mut o_ui = ui.new_child(egui::UiBuilder::new().max_rect(o).layout(egui::Layout::left_to_right(egui::Align::Center)));
                            if !co_kho[i] {
                                o_ui.disable();
                            }
                            let r = widget::tick(&mut o_ui, &mut b, egui::RichText::new(*k).font(font(tk::CHU_CO)).color(mau));
                            if !co_kho[i] {
                                r.on_disabled_hover_text(format!("Không có trang {k} trong các file đang mở"));
                            } else if r.changed() {
                                self.loc_nc.kho[i] = b;
                            }
                        }
                    });
                }
            });
            phu(ui, "Chiều trang:", tk::CHU_CO);
            ui.horizontal(|ui| {
                ui.spacing_mut().interact_size.y = tk::kh(CAO_O_TICK);
                ui.spacing_mut().item_spacing.x = 16.0;
                for (co, gt, ten) in [(co_ngang, &mut self.loc_nc.ngang, "Ngang"), (co_doc, &mut self.loc_nc.doc, "Dọc")] {
                    let mut b = *gt && co;
                    let r = o_tick(ui, co, ten, |ui| widget::tick(ui, &mut b, egui::RichText::new(ten).font(font(tk::CHU_CO))));
                    if !co {
                        r.on_disabled_hover_text(format!("Không có trang {} trong các file đang mở", ten.to_lowercase()));
                    } else if r.changed() {
                        *gt = b;
                    }
                }
            });
            phu(ui, "Trong dải trang:", tk::CHU_CO);
            let o = ui.add(egui::TextEdit::singleline(&mut self.loc_nc.dai).hint_text("tất cả (vd: 1-5, 7, 10-15)").desired_width(f32::INFINITY).min_size(egui::vec2(0.0, tk::kh(tk::CAO_NUT))).margin(egui::Margin::symmetric(8, 0)).align(egui::Align2::LEFT_CENTER));
            o.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Trong dải trang"));
            // Enter trong ô dải trang = Áp dụng
            if o.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                ap = true;
            }
            phu(ui, "Giữ file có ít nhất 1 trang khớp các điều kiện trên.", tk::CHU_NHO);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let r = ui.add(egui::Button::new(egui::RichText::new("Áp dụng").font(font(tk::CHU_CO)).color(Color32::WHITE)).fill(widget::xanh()).stroke(Stroke::new(1.0, widget::xanh())).corner_radius(widget::bo_nut(tk::kh(24.0))).min_size(egui::vec2(0.0, tk::kh(24.0))));
                if r.clicked() {
                    ap = true;
                }
                if self.loc_nc_ap.is_some() && ui.add(egui::Button::new(egui::RichText::new("Bỏ lọc").font(font(tk::CHU_CO))).corner_radius(widget::bo_nut(tk::kh(24.0))).min_size(egui::vec2(0.0, tk::kh(24.0)))).clicked() {
                    bo = true;
                }
            });
        });
        if ap {
            self.ap_loc_nc();
        } else if bo {
            self.loc_nc_ap = None;
        }
    }

    /// Áp điều kiện đang nhập và bật lọc; trùng mặc định (chọn hết, không dải trang) = không lọc.
    fn ap_loc_nc(&mut self) {
        self.loc_nc_bat = true;
        self.loc_nc_ap = (self.loc_nc != LocNangCao::default()).then(|| self.loc_nc.clone());
    }
}

/// 1 ô tick trong hàng tự xuống dòng: xin trước đúng bề rộng ô (hộp 14 + 6 + chữ) để hết chỗ thì xuống dòng
/// (ô con không biết cỡ trước thì `horizontal_wrapped` không xuống dòng được); `duoc` = false → mờ.
fn o_tick(ui: &mut egui::Ui, duoc: bool, chu: &str, ve: impl FnOnce(&mut egui::Ui) -> egui::Response) -> egui::Response {
    let rong = 20.0 + ui.painter().layout_no_wrap(chu.to_owned(), font(tk::CHU_CO), Color32::BLACK).size().x;
    ui.allocate_ui(egui::vec2(rong, tk::kh(20.0)), |ui| {
        if !duoc {
            ui.disable();
        }
        ve(ui)
    })
    .inner
}
