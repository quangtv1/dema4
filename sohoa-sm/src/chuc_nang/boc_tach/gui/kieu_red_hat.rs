//! Khung màn Bóc tách ở mẫu Red Hat Console: nền xám, các khối là tấm trắng bo góc cách nhau (khối đầu vào, hàng tab,
//! cột file, PDF, các trường, bảng kết quả, thanh dưới), nút viên thuốc, phông Red Hat. Bố cục và việc xử lý giống bản
//! Cổ điển (`ve_lam_viec`); chỉ phần vẽ khung khác. Nội dung từng khối dùng lại hàm sẵn có.

use std::collections::BTreeMap;
use std::f32::consts::{FRAC_PI_2, PI};

use eframe::egui::{self, Align, Color32, CornerRadius, Layout, Margin, Rect, RichText, Sense, Stroke, StrokeKind, TextFormat};

use super::{cau_hinh, ket_qua, truong, KetNoi, ManBocTach, Tab};
use crate::chung::cau_hinh::CauHinhBocTach;
use crate::giao_dien::bang_kieu::{self, BangKieu};
use crate::giao_dien::chu_de;
use crate::giao_dien::dinh_dang::so_nguyen;
use crate::giao_dien::hop_thuc_hien::nut_do;
use crate::giao_dien::icon_svg;
use crate::giao_dien::rh::{self, KieuNut};
use crate::giao_dien::widget::mui_ten_chon;

/// Kiểu chữ của dòng đáy: thường, số liệu, mờ, lỗi.
pub(super) struct ChuDay {
    pub thuong: TextFormat,
    pub dam: TextFormat,
    pub mo: TextFormat,
    pub loi: TextFormat,
}

/// Màu nền của các hàng / dải trong nội dung dùng chung hai mẫu: Cổ điển giữ nguyên màu cũ, Red Hat dùng màu chức năng.
#[derive(Debug, Clone, Copy)]
pub(super) struct MauNoi {
    /// Hàng đang chọn.
    pub nen_chon: Color32,
    /// Hàng đang rê chuột.
    pub nen_re: Color32,
    /// Dải tiêu đề của bảng đáy / dải đọc thử.
    pub nen_tieu_de: Color32,
    /// Hàng tiêu đề cột.
    pub nen_dau_bang: Color32,
    /// Chữ liên kết (Câu lệnh…).
    pub lien_ket: Color32,
}

pub(super) fn mau_noi(ctx: &egui::Context) -> MauNoi {
    if bang_kieu::bang(ctx).la_red_hat {
        MauNoi {
            nen_chon: rh::mau_cn(ctx, rh::M_BOC).n,
            nen_re: rh::XAM_NEN,
            nen_tieu_de: Color32::WHITE,
            nen_dau_bang: Color32::WHITE,
            lien_ket: chu_de::nhan(ctx).chinh,
        }
    } else {
        MauNoi { nen_chon: chu_de::NEN_TAB_CHON, nen_re: Color32::from_gray(0xF7), nen_tieu_de: chu_de::NEN_TIEU_DE, nen_dau_bang: Color32::from_rgb(0xF3, 0xF3, 0xF3), lien_ket: chu_de::VIEN_TAB_CHON }
    }
}

/// Che bốn góc của tấm `r` (bo `bo`) bằng màu nền `mau`: nội dung bên trong vẽ vuông, góc thừa bị phủ để ra góc bo.
pub(super) fn che_goc_bo(p: &egui::Painter, r: Rect, bo: f32, mau: Color32) {
    const BUOC: usize = 12;
    let bo = bo.min(r.width() / 2.0).min(r.height() / 2.0);
    if bo < 1.0 {
        return;
    }
    // (đỉnh góc vuông, tâm cung bo, góc bắt đầu của cung; màn hình có y hướng xuống)
    let goc = [
        (r.left_top(), egui::pos2(r.left() + bo, r.top() + bo), PI),
        (r.right_top(), egui::pos2(r.right() - bo, r.top() + bo), 1.5 * PI),
        (r.right_bottom(), egui::pos2(r.right() - bo, r.bottom() - bo), 0.0),
        (r.left_bottom(), egui::pos2(r.left() + bo, r.bottom() - bo), FRAC_PI_2),
    ];
    for (dinh, tam, dau) in goc {
        let mut luoi = egui::epaint::Mesh::default();
        luoi.colored_vertex(dinh, mau);
        for i in 0..=BUOC {
            let a = dau + FRAC_PI_2 * i as f32 / BUOC as f32;
            luoi.colored_vertex(tam + bo * egui::vec2(a.cos(), a.sin()), mau);
        }
        for i in 1..=BUOC as u32 {
            luoi.add_triangle(0, i, i + 1);
        }
        p.add(egui::Shape::mesh(luoi));
    }
}

/// Một khối (tấm trắng bo) như `bang_kieu::tam`, thêm che góc để nội dung vẽ vuông (nền xám của PDF, hàng chọn) không
/// tràn ra ngoài góc bo.
pub(super) fn the<R>(ui: &mut egui::Ui, bk: &BangKieu, le: Margin, lap_day: bool, noi_dung: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let mut r = None;
    let phan_hoi = egui::Frame::new().fill(bk.tam).corner_radius(chu_de::bo_tam()).inner_margin(le).show(ui, |ui| {
        if lap_day {
            ui.set_min_size(ui.available_size());
        } else {
            ui.set_width(ui.available_width());
        }
        r = Some(noi_dung(ui));
    });
    che_goc_bo(ui.painter(), phan_hoi.response.rect, chu_de::bo_tam(), bk.nen);
    r.expect("nội dung khối luôn được vẽ")
}

/// Kiểu ô chọn / ô nhập của Red Hat trong phạm vi `ui`: nền trắng, viền xám, bo 6, cao `cao`.
pub(super) fn kieu_o(ui: &mut egui::Ui, cao: f32) {
    crate::giao_dien::widget::kieu_o_chon(ui, Color32::WHITE, Color32::from_rgb(0xc7, 0xc7, 0xc7));
    let w = &mut ui.visuals_mut().widgets;
    for v in [&mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
        v.corner_radius = CornerRadius::same(6);
    }
    w.hovered.bg_stroke = Stroke::new(1.0, rh::CHU_PHU);
    ui.spacing_mut().interact_size.y = cao;
}

/// Nút ✕ xám tròn (xoá nội dung ô) tâm `c`; trả `true` khi bấm.
fn nut_x(ui: &egui::Ui, c: egui::Pos2, ten: &str) -> bool {
    let o = Rect::from_center_size(c, egui::vec2(18.0, 18.0));
    let ph = ui.interact(o, ui.scope_id().with(("bt_nut_x", ten)), Sense::click());
    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, ten));
    ui.painter().circle_filled(o.center(), 9.0, if ph.hovered() { rh::DO } else { rh::CHU_MO });
    icon_svg::ve_net(ui, Rect::from_center_size(o.center(), egui::vec2(10.0, 10.0)), "rh_x", Some(Color32::WHITE), 2.4);
    ph.on_hover_text(ten).on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// Nhãn cột trái của khối đầu vào: rộng cố định để các ô thẳng cột.
fn nhan(ui: &mut egui::Ui, chu: &str, rong: f32, mau: Color32) -> egui::Response {
    ui.allocate_ui_with_layout(egui::vec2(rong, chu_de::khung(34.0)), Layout::left_to_right(Align::Center), |ui| {
        ui.set_min_width(rong);
        ui.label(RichText::new(chu).font(rh::chu(13.5)).color(mau))
    })
    .inner
}

/// Nút viên thuốc rộng cố định `rong` (để hai nút ở cùng một cột bằng nhau).
fn nut_rong(ui: &mut egui::Ui, nhan: &str, icon: Option<&str>, kieu: KieuNut, bat: bool, rong: f32) -> egui::Response {
    let (r, _) = ui.allocate_exact_size(egui::vec2(rong, rh::cao(ui.ctx(), 32.0)), Sense::hover());
    rh::nut(ui, r, ui.next_auto_id().with(("bt_nut_rong", nhan)), nhan, icon.map(|k| (k, 15.0)), rh::dam(13.0), kieu, bat)
}

impl ManBocTach {
    /// Khung làm việc Red Hat: khối đầu vào | hàng tab | nội dung theo tab | thanh dưới, mỗi khối một tấm.
    pub(super) fn ve_lam_viec_rh(&mut self, ui: &mut egui::Ui, cfg: &mut CauHinhBocTach, khoa: &BTreeMap<String, String>) -> bool {
        let bk = bang_kieu::bang(ui.ctx());
        let khe = bk.khe;
        // Khoảng cách giữa các khối do `khe` quyết định; trong mỗi khối giữ khoảng cách mặc định của giao diện
        let sp = ui.spacing().item_spacing;
        ui.spacing_mut().item_spacing.y = 0.0;
        let mut cfg_doi = false;
        if !self.gon {
            // Đang chạy: khoá khối đầu vào (đổi nguồn / loại / mô hình giữa chừng làm sai kết quả)
            let khoa_vao = self.dang_chay();
            the(ui, bk, Margin::symmetric(24, 14), false, |ui| {
                ui.spacing_mut().item_spacing = sp;
                ui.add_enabled_ui(!khoa_vao, |ui| cfg_doi |= self.hai_dong_dau_vao_rh(ui, cfg, khoa));
            });
            ui.add_space(khe);
        }
        egui::Panel::bottom("bt_day_rh").show_separator_line(false).frame(egui::Frame::new().inner_margin(Margin { top: khe as i8, ..Margin::ZERO })).show(ui, |ui| {
            the(ui, bk, Margin::symmetric(20, 8), false, |ui| {
                ui.spacing_mut().item_spacing = sp;
                self.dong_day_rh(ui, cfg);
            });
        });
        egui::CentralPanel::default().frame(egui::Frame::new()).show(ui, |ui| {
            the(ui, bk, Margin::ZERO, false, |ui| {
                ui.spacing_mut().item_spacing = sp;
                self.thanh_tab_rh(ui, bk);
            });
            ui.add_space(khe);
            if !self.san_sang() {
                the(ui, bk, Margin::ZERO, true, |ui| {
                    ui.spacing_mut().item_spacing = sp;
                    self.gioi_thieu(ui);
                });
                return;
            }
            match self.tab {
                Tab::Truong => truong::ve_rh(self, ui, cfg, khoa, bk, sp),
                Tab::KetQua => ket_qua::ve_rh(self, ui, cfg, khoa, bk, sp),
            }
        });
        cfg_doi
    }

    /// Hai dòng đầu vào: Nguồn văn bản · đường dẫn · Chọn · Loại tài liệu / Mô hình đọc · Kiểm tra · Ghi ra. Hai dòng
    /// cùng một lưới cột nên ô đường dẫn và ô mô hình kết thúc thẳng nhau. Trả `true` khi đổi tuỳ chọn cần ghi Cấu hình.
    fn hai_dong_dau_vao_rh(&mut self, ui: &mut egui::Ui, cfg: &mut CauHinhBocTach, khoa: &BTreeMap<String, String>) -> bool {
        let mut cfg_doi = false;
        let cao = chu_de::khung(34.0);
        let khe_x = 10.0;
        // Khối phải co lại khi cửa sổ hẹp (tối thiểu 280) để cả hàng không tràn mép phải
        let rong_phai = chu_de::khung(380.0).min((ui.available_width() * 0.3).max(chu_de::khung(280.0)));
        let (rong_nhan, rong_nguon) = (chu_de::khung(112.0), chu_de::khung(150.0));
        let f_nut = rh::dam(13.0);
        let rong_cot_nut = {
            let p = ui.painter();
            rh::rong_nut(p, "Chọn", &f_nut, Some(15.0), 14.0).max(rh::rong_nut(p, "Đang thử…", &f_nut, None, 14.0)).max(rh::rong_nut(p, "Đồng bộ", &f_nut, None, 14.0))
        };
        // Bề rộng của ô đường dẫn: phần còn lại sau nhãn, ô Máy tính, nút, khối phải và 4 khoảng cách
        let rong_giua = (ui.available_width() - rong_nhan - rong_nguon - rong_cot_nut - rong_phai - 4.0 * khe_x).max(120.0);
        ui.spacing_mut().item_spacing = egui::vec2(khe_x, 10.0);
        ui.horizontal(|ui| {
            let nh = nhan(ui, "Nguồn văn bản:", rong_nhan, rh::CHU);
            ui.scope(|ui| {
                kieu_o(ui, cao);
                // Chữ dài (tên kho) cắt "…" trong ô, không nở ô đẩy cả hàng tràn mép phải
                ui.set_max_width(rong_nguon);
                egui::ComboBox::from_id_salt("bt_nguon")
                    .icon(mui_ten_chon)
                    .truncate()
                    .width(rong_nguon)
                    .selected_text(RichText::new(self.ten_nguon(cfg)).font(rh::chu(13.5)))
                    .show_ui(ui, |ui| self.menu_nguon(ui, cfg))
                    .response
                    .labelled_by(nh.id);
            });
            // Ô đường dẫn: nút ✕ xoá nằm trong ô
            let (r, _) = ui.allocate_exact_size(egui::vec2(rong_giua, cao), Sense::hover());
            ui.painter().rect(r, 6.0, Color32::WHITE, Stroke::new(1.0, Color32::from_rgb(0xc7, 0xc7, 0xc7)), StrokeKind::Inside);
            ui.painter().hline(r.x_range().shrink(5.0), r.bottom() - 0.5, Stroke::new(1.0, rh::CHU_MO));
            let la_kho = self.la_kho;
            let co_x = !self.thu_muc.is_empty() && !la_kho;
            let co_doi = self.co_nut_doi_kho(cfg);
            let vung_go = Rect::from_min_max(r.min + egui::vec2(10.0, 0.0), egui::pos2(r.right() - if co_doi { 66.0 } else if co_x { 34.0 } else { 10.0 }, r.bottom()));
            // Ô gõ đặt trong khung vẽ tay, ở lớp con để không kéo con trỏ bố cục của hàng lùi lại
            // Nguồn kho: gõ `s3://bucket/thư-mục` + Enter, hoặc "Đổi…" ở cuối ô; nguồn Máy tính: ô gõ đường dẫn thư mục
            if la_kho {
                let nut = co_doi.then(|| Rect::from_min_max(egui::pos2(r.right() - 60.0, r.top() + 5.0), egui::pos2(r.right() - 6.0, r.bottom() - 5.0)));
                self.o_duong_dan_kho(ui, cfg, true, vung_go, nut, Some(nh.id));
            } else {
                let go = egui::TextEdit::singleline(&mut self.thu_muc)
                    .hint_text("Chọn thư mục PDF (gồm cả thư mục con)")
                    .frame(egui::Frame::NONE)
                    .font(rh::chu(13.5))
                    .desired_width(vung_go.width())
                    .min_size(vung_go.size())
                    .align(egui::Align2::LEFT_CENTER);
                let mut o_go = ui.new_child(egui::UiBuilder::new().max_rect(vung_go).layout(Layout::left_to_right(Align::Center)));
                let ph = o_go.add(go).labelled_by(nh.id);
                self.dang_go = ph.has_focus();
                if co_x && nut_x(ui, egui::pos2(r.right() - 18.0, r.center().y), "Xoá đường dẫn") {
                    self.dang_go = false;
                    ph.surrender_focus();
                    self.chon_thu_muc(String::new(), ui.ctx());
                }
                if ph.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    let tm = self.thu_muc.clone();
                    self.chon_thu_muc(tm, ui.ctx());
                }
            }
            if la_kho {
                let dang = self.dang_dong_bo();
                if nut_rong(ui, if dang { "Dừng" } else { "Đồng bộ" }, Some("rh_dong_bo"), KieuNut::Vien, !self.dang_chay(), rong_cot_nut).on_hover_text("Tải PDF mới / đã đổi từ kho về máy rồi mở như thư mục").clicked() {
                    self.bam_dong_bo(cfg, ui.ctx());
                }
            } else if nut_rong(ui, "Chọn", Some("rh_thu_muc"), KieuNut::Vien, self.chon_tm.is_none(), rong_cot_nut).clicked() {
                self.chon_tm = Some(crate::giao_dien::chon_thu_muc::chon_thu_muc_nen(&self.thu_muc, ui.ctx()));
            }
            ui.allocate_ui_with_layout(egui::vec2(rong_phai, cao), Layout::left_to_right(Align::Center), |ui| {
                self.o_loai_tai_lieu_rh(ui, cao);
            });
        });
        ui.horizontal(|ui| {
            nhan(ui, "Mô hình đọc:", rong_nhan, rh::CHU);
            self.o_mo_hinh_rh(ui, cfg, khoa, rong_nguon + khe_x + rong_giua, cao);
            let dang = matches!(self.ket_noi, Some(KetNoi::Dang(..)));
            if nut_rong(ui, if dang { "Đang thử…" } else { "Kiểm tra" }, None, KieuNut::VienXanh, self.ncc.is_some() && !dang, rong_cot_nut).on_hover_text("Kiểm tra kết nối tới mô hình đọc").on_disabled_hover_text("Chọn mô hình đọc trước").clicked() {
                self.kiem_tra_ket_noi(ui.ctx(), cfg, khoa);
            }
            ui.allocate_ui_with_layout(egui::vec2(rong_phai, cao), Layout::left_to_right(Align::Center), |ui| {
                cfg_doi |= Self::khoi_ghi_ra_rh(ui, cfg);
            });
        });
        cfg_doi
    }

    /// Ô chọn Loại tài liệu (khối phải dòng 1).
    fn o_loai_tai_lieu_rh(&mut self, ui: &mut egui::Ui, cao: f32) {
        let mut chon = None;
        ui.label(RichText::new("Loại tài liệu").font(rh::chu(13.5)).color(rh::CHU_PHU)).on_hover_text("Mỗi loại tài liệu có bộ trường, mô tả, chuẩn hoá và trang đọc riêng");
        ui.scope(|ui| {
            kieu_o(ui, cao);
            let hien = self.loai_chon().map_or_else(|| RichText::new("— Chọn loại tài liệu —"), |l| RichText::new(&l.ten)).font(rh::chu(13.5));
            let ph = egui::ComboBox::from_id_salt("bt_loai").icon(mui_ten_chon).truncate().width(ui.available_width() - 2.0).selected_text(hien).show_ui(ui, |ui| {
                for (i, l) in self.ds_loai.iter().enumerate() {
                    if ui.selectable_label(self.loai == Some(i), &l.ten).clicked() {
                        chon = Some(i);
                    }
                }
            });
            ph.response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, "Loại tài liệu"));
            if self.mo_o == Some("bt_loai") {
                self.mo_o = None;
                egui::Popup::open_id(ui.ctx(), ph.response.id.with("popup"));
            }
        });
        if let Some(i) = chon {
            self.loai = Some(i);
            self.truong.chon = 0;
            self.truong.bo_ket_qua_thu();
            self.nap_ket_qua();
        }
    }

    /// Ô Mô hình đọc: chọn trong danh sách đã khai, trạng thái kết nối và ✕ bỏ chọn nằm trong ô.
    fn o_mo_hinh_rh(&mut self, ui: &mut egui::Ui, cfg: &CauHinhBocTach, khoa: &BTreeMap<String, String>, rong: f32, cao: f32) {
        let ds = Self::ds_lua_chon(cfg, khoa);
        let mut chon = None;
        let mut mo_ch = false;
        let o = ui
            .scope(|ui| {
                kieu_o(ui, cao);
                let hien = self.lua_chon().map_or_else(|| RichText::new("— Chọn mô hình bóc tách —"), |c| RichText::new(cau_hinh::ten_mo_hinh(cfg, c))).font(rh::chu(13.5));
                // Không vẽ mũi tên (bấm cả ô mở danh sách); đuôi ô dành cho trạng thái kết nối và ✕
                ui.set_max_width(rong);
                let ph = egui::ComboBox::from_id_salt("bt_mo_hinh").icon(|_, _, _, _| {}).truncate().width(rong).selected_text(hien).show_ui(ui, |ui| {
                    for c in &ds {
                        if ui.selectable_label(self.lua_chon() == Some(*c), cau_hinh::ten_mo_hinh(cfg, *c)).clicked() {
                            chon = Some(*c);
                        }
                    }
                    if ds.is_empty() {
                        ui.label(RichText::new("Chưa khai mô hình nào").color(rh::CHU_MO));
                    }
                    ui.separator();
                    if ui.selectable_label(false, "Cấu hình mô hình…").clicked() {
                        mo_ch = true;
                    }
                });
                ph.response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, "Mô hình đọc"));
                if self.mo_o == Some("bt_mo_hinh") {
                    self.mo_o = None;
                    egui::Popup::open_id(ui.ctx(), ph.response.id.with("popup"));
                }
                ph.response.rect
            })
            .inner;
        if self.ncc.is_some() && nut_x(ui, egui::pos2(o.right() - 18.0, o.center().y), "Bỏ chọn mô hình") {
            self.dat_lua_chon(None);
            self.ket_noi = None;
            self.truong.bo_ket_qua_thu();
        }
        // Trạng thái kết nối trong ô, trước ✕
        if let Some(KetNoi::Xong(c, kq)) = &self.ket_noi {
            if Some(*c) == self.lua_chon() {
                let (chu, mau) = match kq {
                    Ok(()) => ("Đã kết nối".to_string(), rh::XANH_LA),
                    Err(_) => ("Lỗi kết nối".to_string(), rh::DO),
                };
                let g = ui.painter().layout_no_wrap(chu, rh::chu(12.5), mau);
                let x = o.right() - 38.0 - g.size().x;
                ui.painter().circle_filled(egui::pos2(x - 9.0, o.center().y), 3.5, mau);
                let r = Rect::from_min_size(egui::pos2(x, o.center().y - g.size().y / 2.0), g.size());
                ui.painter().galley(r.min, g, mau);
                if let Err(e) = kq {
                    ui.interact(r, ui.scope_id().with("bt_loi_kn"), Sense::hover()).on_hover_text(e);
                }
            }
        }
        if let Some(c) = chon {
            if self.lua_chon() != Some(c) {
                self.dat_lua_chon(Some(c));
                self.truong.bo_ket_qua_thu();
            }
            // Bấm chọn mô hình: tự kiểm tra kết nối, model cũ đã ngừng thì đổi sang model dùng được
            self.kiem_tra_ket_noi(ui.ctx(), cfg, khoa);
        }
        if mo_ch {
            self.mo_cau_hinh = true;
        }
    }

    /// Khối "Ghi ra": Excel (luôn bật) · Google Sheet · Mở Sheet. Trả `true` khi đổi ô Google Sheet.
    fn khoi_ghi_ra_rh(ui: &mut egui::Ui, cfg: &mut CauHinhBocTach) -> bool {
        let mut doi = false;
        ui.label(RichText::new("Ghi ra").font(rh::chu(13.5)).color(rh::CHU_PHU));
        let mut excel = true;
        ui.add_enabled_ui(false, |ui| crate::giao_dien::khung_hop::o_tick(ui, &mut excel, "Excel")).response.on_disabled_hover_text("File Excel luôn được tạo");
        ui.add_space(4.0);
        if crate::giao_dien::khung_hop::o_tick(ui, &mut cfg.ghi_sheet, "Google Sheet").changed() {
            doi = true;
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let co_link = !cfg.sheet_link.trim().is_empty();
            let mau = if co_link { chu_de::nhan(ui.ctx()).chinh } else { rh::CHU_MO };
            let l = ui.add_enabled(co_link, egui::Label::new(RichText::new("Mở Sheet").font(rh::chu(13.5)).color(mau)).sense(Sense::click()));
            if co_link && l.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if l.on_disabled_hover_text("Nhập link Google Sheet ở Cấu hình › Bóc tách › Ghi kết quả").clicked() {
                ui.ctx().open_url(egui::OpenUrl::new_tab(cfg.sheet_link.trim()));
            }
        });
        doi
    }

    /// Hàng tab: Trường dữ liệu (n) | Kết quả bóc (n), gạch chân màu chức năng ở tab đang chọn; bên phải cảnh báo và nút
    /// thu gọn khối đầu vào.
    fn thanh_tab_rh(&mut self, ui: &mut egui::Ui, bk: &BangKieu) {
        let cao = chu_de::khung(42.0);
        let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), cao), Sense::hover());
        ui.painter().hline(rect.x_range(), rect.bottom() - 0.5, Stroke::new(1.0, bk.vien_nhat));
        let mau_cn = rh::mau_cn(ui.ctx(), rh::M_BOC).m;
        let san = self.san_sang();
        let so_truong = self.loai_chon().map_or(0, |l| l.truong.len());
        let mut x = rect.left() + 6.0;
        for (tab, ten, so) in [(Tab::Truong, "Trường dữ liệu", so_truong), (Tab::KetQua, "Kết quả bóc", self.files.len())] {
            let chon = san && self.tab == tab;
            let mau_ten = if !san { rh::CHU_MO } else if chon { rh::CHU } else { rh::CHU_VUA };
            let g_ten = ui.painter().layout_no_wrap(ten.into(), rh::chu(13.5), mau_ten);
            let g_so = san.then(|| ui.painter().layout_no_wrap(so_nguyen(so), rh::chu(12.0), rh::CHU_PHU));
            let rong = g_ten.size().x + g_so.as_ref().map_or(0.0, |g| 5.0 + g.size().x) + 24.0;
            let r = Rect::from_min_size(egui::pos2(x, rect.top()), egui::vec2(rong, cao));
            let ph = ui.interact(r, ui.scope_id().with(("bt_tab_rh", tab == Tab::Truong)), if san { Sense::click() } else { Sense::hover() });
            ph.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, san, chon, ten));
            let p = ui.painter();
            if chon {
                p.rect_filled(Rect::from_min_max(egui::pos2(r.left() + 8.0, r.bottom() - 3.0), egui::pos2(r.right() - 8.0, r.bottom())), CornerRadius { nw: 3, ne: 3, sw: 0, se: 0 }, mau_cn);
            }
            let y = r.center().y;
            let w_ten = g_ten.size().x;
            p.galley(egui::pos2(r.left() + 12.0, y - g_ten.size().y / 2.0), g_ten.clone(), mau_ten);
            if let Some(g) = g_so {
                p.galley(egui::pos2(r.left() + 12.0 + w_ten + 5.0, y - g.size().y / 2.0 + 1.0), g.clone(), rh::CHU_PHU);
            }
            if ph.clicked() {
                self.tab = tab;
            }
            x += rong;
        }
        // Nút thu gọn / mở khối đầu vào ở góc phải
        let o = Rect::from_center_size(egui::pos2(rect.right() - 26.0, rect.center().y), egui::vec2(32.0, 32.0));
        let ten = if self.gon { "Hiện khối đầu vào" } else { "Thu gọn khối đầu vào" };
        if rh::nut_icon(ui, o, ui.scope_id().with("bt_gon_rh"), "thu_gon", ten).clicked() {
            self.gon = !self.gon;
        }
        // Cảnh báo đầu khung: file lỗi / thiếu trường bắt buộc — bấm lọc file lỗi
        let Some(cb) = self.canh_bao().filter(|_| san) else { return };
        let (nen, mau) = if cb.contains("lỗi") { (Color32::from_rgb(0xfc, 0xe3, 0xe3), Color32::from_rgb(0xa3, 0x00, 0x00)) } else { (Color32::from_rgb(0xff, 0xf4, 0xcc), Color32::from_rgb(0x73, 0x48, 0x0b)) };
        let rong_toi_da = (o.left() - 12.0 - (x + 20.0)).max(60.0);
        let g = rh::cat(ui.painter(), &cb, rh::chu(12.5), mau, rong_toi_da - 20.0, false);
        let chip = Rect::from_center_size(egui::pos2(o.left() - 12.0 - (g.size().x + 20.0) / 2.0, rect.center().y), egui::vec2(g.size().x + 20.0, chu_de::khung(24.0)));
        let ph = ui.interact(chip, ui.scope_id().with("bt_canh_bao_rh"), Sense::click());
        ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &cb));
        let p = ui.painter();
        p.rect_filled(chip, chip.height() / 2.0, nen);
        p.galley(egui::pos2(chip.left() + 10.0, chip.center().y - g.size().y / 2.0), g, mau);
        if ph.on_hover_text(&cb).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() && cb.contains("lỗi") {
            self.tab = Tab::KetQua;
            self.kq.loc = "lỗi".into();
        }
    }

    /// Thanh dưới: tóm tắt (File PDF · Trang sẽ đọc · Ước tính, hoặc trạng thái chạy) và nút chạy; đang chạy: nút Dừng.
    /// Chữ thường không đậm; số liệu chỉ khác màu.
    fn dong_day_rh(&mut self, ui: &mut egui::Ui, cfg: &CauHinhBocTach) {
        let cao = chu_de::khung(44.0);
        let cao_nut = chu_de::khung(32.0);
        let dinh_dang = |mau: Color32| TextFormat { font_id: rh::chu(13.5), color: mau, ..Default::default() };
        let kieu = ChuDay { thuong: dinh_dang(rh::CHU_VUA), dam: dinh_dang(rh::CHU), mo: dinh_dang(rh::CHU_MO), loi: dinh_dang(rh::DO) };
        let mut job = self.job_dong_day(cfg, &kieu);
        let (nut, chu, goi_y, bat, hien) = self.nut_chay_hien_tai();
        let f_chinh = rh::dam(14.5);
        let rong_chinh = rh::rong_nut(ui.painter(), &chu, &f_chinh, Some(16.0), 26.0);
        let co_phu = bat && matches!(nut, ket_qua::NutChay::TiepTuc(_));
        let rong_phu = rh::rong_nut(ui.painter(), "Chạy lại tất cả", &rh::dam(13.0), None, 14.0);
        let dang_chay = self.chay.is_some();
        let rong_nut_phai = if dang_chay { rh::rong_nut(ui.painter(), "Đang dừng…", &rh::chu(13.0), Some(15.0), 14.0) + chu_de::khung(200.0) } else { rong_chinh + if co_phu { rong_phu + 8.0 } else { 0.0 } };
        ui.horizontal(|ui| {
            ui.set_min_height(cao);
            ui.spacing_mut().item_spacing.x = 18.0;
            let rong_chu = (ui.available_width() - rong_nut_phai - 24.0).max(60.0);
            if !job.text.is_empty() {
                job.wrap = egui::text::TextWrapping::truncate_at_width(rong_chu);
                let g = ui.fonts_mut(|f| f.layout_job(job));
                let ph = ui.label(g.clone());
                ph.on_hover_text(g.text());
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if let Some(c) = &self.chay {
                    let dung = c.dung.load(std::sync::atomic::Ordering::Relaxed);
                    if nut_do(ui, if dung { "Đang dừng…" } else { "Dừng" }, Some("dung"), !dung, 32.0).on_hover_text("Dừng sau file đang đọc").clicked() {
                        c.dung();
                    }
                    if !dung {
                        ui.add_space(8.0);
                        ket_qua::nut_nhip(ui, &c.nhip);
                    }
                    return;
                }
                if self.nut_lo(ui, cfg) {
                    return;
                }
                let (r, _) = ui.allocate_exact_size(egui::vec2(rong_chinh, cao_nut), Sense::hover());
                let ph = rh::nut(ui, r, ui.scope_id().with("bt_nut_chay_rh"), &chu, Some(("chay_net", 16.0)), f_chinh, KieuNut::Chinh, bat);
                if ph.on_hover_text(&goi_y).on_disabled_hover_text(&goi_y).clicked() {
                    self.bam_nut_chay(nut, hien, true);
                }
                // Còn file chưa đọc: "Chạy lại tất cả" là nút phụ, vẫn phải xác nhận
                if co_phu && rh::nut_xep(ui, "Chạy lại tất cả", None, KieuNut::VienXanh, true, 32.0).on_hover_text("Đọc lại cả thư mục, kể cả file đã có kết quả (hỏi xác nhận trước)").clicked() {
                    self.hop = Some(super::Hop::XacNhanChayLai);
                }
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chung::cau_hinh::MauGiaoDien;

    #[test]
    fn mau_noi_co_dien_giu_mau_cu_red_hat_dung_mau_chuc_nang() {
        let ctx = egui::Context::default();
        // Mặc định là Red Hat: hàng chọn theo màu chức năng Bóc tách, tiêu đề bảng nền trắng
        let rh_mau = mau_noi(&ctx);
        assert_eq!((rh_mau.nen_chon, rh_mau.nen_tieu_de, rh_mau.nen_dau_bang), (rh::M_BOC.n, Color32::WHITE, Color32::WHITE));
        chu_de::dat(&ctx, chu_de::ChuDe { mau: MauGiaoDien::CoDien, ..Default::default() });
        let cd = mau_noi(&ctx);
        assert_eq!((cd.nen_chon, cd.nen_re, cd.nen_tieu_de), (chu_de::NEN_TAB_CHON, Color32::from_gray(0xF7), chu_de::NEN_TIEU_DE));
        assert_eq!((cd.nen_dau_bang, cd.lien_ket), (Color32::from_rgb(0xF3, 0xF3, 0xF3), chu_de::VIEN_TAB_CHON), "Cổ điển giữ đúng màu trước đây");
    }
}
