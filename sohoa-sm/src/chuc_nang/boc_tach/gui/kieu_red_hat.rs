//! Khung màn Bóc tách ở mẫu Red Hat Console: nền xám, các khối là tấm trắng bo góc cách nhau (khối đầu vào, hàng tab,
//! cột file, PDF, các trường, bảng kết quả, thanh dưới), nút viên thuốc, phông Red Hat. Bố cục và việc xử lý giống bản
//! Cổ điển (`ve_lam_viec`); chỉ phần vẽ khung khác. Nội dung từng khối dùng lại hàm sẵn có.

use std::collections::BTreeMap;
use std::f32::consts::{FRAC_PI_2, PI};

use eframe::egui::{self, Align, Color32, CornerRadius, Layout, Margin, Rect, RichText, Sense, Stroke, TextFormat};

use super::chon_profile::KieuO;
use super::{ket_qua, truong, ManBocTach, Tab};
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

/// Nhãn của khối đầu vào: rộng cố định `rong` để các ô hai dòng thẳng cột.

fn nhan(ui: &mut egui::Ui, chu: &str, rong: f32, mau: Color32) -> egui::Response {
    ui.allocate_ui_with_layout(egui::vec2(rong, chu_de::khung(34.0)), Layout::left_to_right(Align::Center), |ui| {
        ui.set_min_width(rong);
        ui.label(RichText::new(chu).font(rh::chu(13.5)).color(mau))
    })
    .inner
}

/// Nút viên thuốc rộng cố định `rong` (để hai nút ở cùng một cột bằng nhau), cao bằng ô chọn cùng dòng.
fn nut_rong(ui: &mut egui::Ui, nhan: &str, icon: Option<&str>, kieu: KieuNut, bat: bool, rong: f32) -> egui::Response {
    let (r, _) = ui.allocate_exact_size(egui::vec2(rong, chu_de::khung(34.0)), Sense::hover());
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
                // Vẽ trong vùng con đúng bề rộng khối rồi chỉ chiếm đúng bề rộng đó: hàng nào dài hơn cửa sổ (tên Sheet,
                // trạng thái…) bị cắt ở mép, không kéo giãn cả màn làm khung PDF bên dưới tràn ra ngoài cửa sổ.
                let vung = ui.available_rect_before_wrap();
                let mut con = ui.new_child(egui::UiBuilder::new().max_rect(vung).layout(Layout::top_down(Align::Min)));
                con.set_clip_rect(vung.intersect(ui.clip_rect()));
                con.add_enabled_ui(!khoa_vao, |ui| cfg_doi |= self.hai_dong_dau_vao_rh(ui, cfg, khoa));
                ui.allocate_rect(Rect::from_min_size(vung.min, egui::vec2(vung.width(), con.min_rect().height())), Sense::hover());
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
            if let Some(thieu) = self.thieu_nguon(cfg) {
                the(ui, bk, Margin::ZERO, true, |ui| {
                    ui.spacing_mut().item_spacing = sp;
                    self.ve_thieu_nguon(ui, &thieu);
                });
                return;
            }
            // Trường dữ liệu xem / sửa được ngay khi có loại tài liệu; Kết quả bóc cần đủ nguồn + mô hình + loại
            let xem_truong = self.tab == Tab::Truong && self.loai.is_some();
            if !self.san_sang() && !xem_truong {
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

    /// Hai dòng đầu vào trên một lưới cột cố định, dồn sát nhãn bên trái:
    /// `Chọn mô hình` Đầu vào · Mô hình  │ ☐ Theo lô  │ [Kiểm tra] │ `Metadata` ▾
    /// `Thư mục PDF`  Nguồn (= Đầu vào + Mô hình) │ Nâng cao ▾ │ [Nạp lại]  │ `Kết quả`  ▾ · Mở Sheet
    /// Mỗi cột rộng theo phần tử rộng nhất của cột (đo chữ thật) nên hai dòng thẳng mép; mọi ô luôn có mặt (không dùng được
    /// thì mờ) nên đổi giữa profile và chế độ Mặc định (1-1) không làm các ô xê dịch. Trả `true` khi đổi tuỳ chọn cần ghi.
    fn hai_dong_dau_vao_rh(&mut self, ui: &mut egui::Ui, cfg: &mut CauHinhBocTach, khoa: &BTreeMap<String, String>) -> bool {
        let mut cfg_doi = false;
        let cao = chu_de::khung(34.0);
        let khe_x = chu_de::khung(10.0);
        let f_nhan = rh::chu(13.5);
        let f_nut = rh::dam(13.0);
        let (rong_nhan, rong_nhan_phai, rong_phu, rong_cot_nut) = {
            let p = ui.painter();
            let do_chu = |s: &str| p.layout_no_wrap(s.into(), f_nhan.clone(), rh::CHU).size().x;
            (
                do_chu("Chọn mô hình").max(do_chu("Thư mục PDF")) + chu_de::khung(16.0),
                do_chu("Metadata").max(do_chu("Kết quả")) + chu_de::khung(14.0),
                // Ô tick (≈ 18 + 6) + "Theo lô" và link "Nâng cao ▾"
                (do_chu("Theo lô") + 24.0).max(do_chu("Nâng cao ▾")) + 4.0,
                rh::rong_nut(p, "Kiểm tra", &f_nut, Some(15.0), 14.0).max(rh::rong_nut(p, "Đang thử…", &f_nut, Some(15.0), 14.0)).max(rh::rong_nut(p, "Nạp lại", &f_nut, Some(15.0), 14.0)),
            )
        };
        // Ô Metadata / Kết quả cùng cột, cùng bề rộng; sau ô Kết quả chừa chỗ cho trạng thái Sheet · Mở Sheet (Excel luôn
        // ghi nên không có ô tick — rê chuột ô Kết quả xem file ghi ở đâu)
        let rong_dd = chu_de::khung(250.0);
        let khe_phai = chu_de::khung(28.0);
        let rong_sau_kq = chu_de::khung(170.0);
        // Đầu vào + Mô hình: phần còn lại (tối thiểu 320, tối đa 820 — không kéo giãn quá xa)
        let co_dinh = rong_nhan + rong_phu + rong_cot_nut + khe_phai + rong_nhan_phai + rong_dd + rong_sau_kq + 5.0 * khe_x;
        let rong_ab = (ui.available_width() - co_dinh).clamp(chu_de::khung(320.0), chu_de::khung(820.0)).floor();
        let rong_dv = (rong_ab * 0.4).round();
        let rong_mh = rong_ab - rong_dv - khe_x;
        ui.spacing_mut().item_spacing = egui::vec2(khe_x, chu_de::khung(10.0));
        let kieu = KieuO { font: Some(rh::chu(13.5)), xanh: rh::XANH_LA, do_: rh::DO, mo: rh::CHU_MO };
        let nhanh = self.che_do_nhanh();
        // Ô phụ (Theo lô / Nâng cao) rộng cố định, căn giữa theo chiều dọc
        let o_phu = |ui: &mut egui::Ui, ve: &mut dyn FnMut(&mut egui::Ui)| {
            ui.allocate_ui_with_layout(egui::vec2(rong_phu, cao), Layout::left_to_right(Align::Center), |ui| {
                ui.set_min_width(rong_phu);
                ve(ui);
            });
        };
        ui.horizontal(|ui| {
            nhan(ui, "Chọn mô hình", rong_nhan, rh::CHU);
            let mut chon = None;
            let o_dv = ui.scope(|ui| {
                kieu_o(ui, cao);
                chon = self.o_profile(ui, cfg, rong_dv, &kieu);
            });
            // Ô Mô hình: chế độ Mặc định chọn 1 mô hình; profile hiện tóm tắt mô hình của profile (sửa trong Cấu hình)
            let o_mh = ui.scope(|ui| {
                kieu_o(ui, cao);
                if nhanh {
                    cfg_doi |= self.o_mo_hinh_nhanh(ui, cfg, rong_mh, &kieu);
                } else {
                    self.o_mo_hinh_profile(ui, cfg, rong_mh);
                }
            });
            if nhanh {
                if !cfg.profile_nhanh.mo_hinh.is_empty() && nut_x(ui, o_mh.response.rect.right_center() - egui::vec2(36.0, 0.0), "Bỏ mô hình để chọn lại") {
                    cfg_doi |= self.bo_mo_hinh_nhanh(cfg);
                }
            } else if self.profile.is_some() && !self.dang_chay() && nut_x(ui, o_dv.response.rect.right_center() - egui::vec2(36.0, 0.0), "Bỏ profile để chọn lại") {
                cfg_doi |= self.bo_profile(cfg, ui.ctx());
            }
            let co_gemini = self.co_gemini(cfg);
            o_phu(ui, &mut |ui| {
                if co_gemini {
                    cfg_doi |= self.o_theo_lo(ui, cfg);
                } else {
                    let mut tat = false;
                    ui.add_enabled_ui(false, |ui| crate::giao_dien::khung_hop::o_tick(ui, &mut tat, "Theo lô")).response.on_disabled_hover_text("Gửi theo lô chỉ có với mô hình Gemini");
                }
            });
            let dang = self.dang_thu_ket_noi();
            if nut_rong(ui, if dang { "Đang thử…" } else { "Kiểm tra" }, Some("rh_tick"), KieuNut::Vien, self.profile.is_some() && !dang, rong_cot_nut).on_hover_text("Kiểm tra kết nối tới mọi mô hình đang bật").on_disabled_hover_text("Chưa chọn đầu vào").clicked() {
                self.kiem_tra_ket_noi(ui.ctx(), cfg, khoa);
            }
            if let Some(ma) = chon {
                cfg_doi |= self.chon_profile(&ma, cfg, ui.ctx());
            }
            ui.add_space(khe_phai - khe_x);
            nhan(ui, "Metadata", rong_nhan_phai, rh::CHU).on_hover_text("Loại tài liệu: mỗi loại có bộ trường, mô tả, chuẩn hoá và trang đọc riêng");
            self.o_loai_tai_lieu_rh(ui, cao, rong_dd);
        });
        ui.horizontal(|ui| {
            nhan(ui, "Thư mục PDF", rong_nhan, rh::CHU);
            let mut chon = None;
            let o_ng = ui.scope(|ui| {
                kieu_o(ui, cao);
                if nhanh {
                    cfg_doi |= self.o_nguon_nhanh(ui, cfg, rong_ab, &kieu);
                } else {
                    chon = self.o_nguon(ui, rong_ab, &kieu);
                }
            });
            let co_nguon = if nhanh { !cfg.profile_nhanh.nguon.is_empty() } else { !self.nguon_lam.is_empty() };
            if co_nguon && !self.dang_chay() && nut_x(ui, o_ng.response.rect.right_center() - egui::vec2(36.0, 0.0), "Bỏ nguồn để chọn lại") {
                cfg_doi |= self.bo_nguon(cfg, ui.ctx());
            }
            // Nâng cao (gửi PDF / ảnh, trang đọc): chỉ thư mục trên máy; nguồn kho luôn gửi cả file
            let co_nang_cao = self.nang_cao_nguon_mut(cfg).is_some();
            o_phu(ui, &mut |ui| {
                if co_nang_cao {
                    cfg_doi |= self.nut_nang_cao_nguon(ui, cfg);
                } else {
                    ui.add_enabled(false, egui::Label::new(RichText::new("Nâng cao ▾").font(rh::chu(13.5)).color(rh::CHU_MO))).on_disabled_hover_text("Nâng cao chỉ áp cho thư mục PDF trên máy này (nguồn trên kho luôn gửi cả file)");
                }
            });
            let (chu, bat) = if self.dang_nap() { ("Dừng", self.dang_dong_bo()) } else { ("Nạp lại", self.profile.is_some() && !self.dang_chay()) };
            if nut_rong(ui, chu, Some("rh_dong_bo"), KieuNut::Vien, bat, rong_cot_nut).on_hover_text("Nạp lại các nguồn (nguồn trên kho: liệt kê lại file, mô hình đọc thẳng từ kho)").clicked() {
                if self.dang_nap() {
                    self.bam_dong_bo(cfg, ui.ctx());
                } else {
                    self.nap_lai_nguon(cfg, ui.ctx());
                }
            }
            if let Some(j) = chon {
                self.chuyen_nguon(j);
            }
            ui.add_space(khe_phai - khe_x);
            nhan(ui, "Kết quả", rong_nhan_phai, rh::CHU);
            if nhanh {
                ui.scope(|ui| {
                    kieu_o(ui, cao);
                    cfg_doi |= self.khoi_ket_qua_nhanh(ui, cfg, rong_dd);
                });
            } else {
                cfg_doi |= self.khoi_ghi_ra_rh(ui, cfg, khoa, cao, rong_dd);
            }
        });
        cfg_doi
    }

    /// Ô Mô hình ở chế độ profile: chỉ xem (mô hình của profile sửa trong Cấu hình), liệt kê mô hình đang bật.
    fn o_mo_hinh_profile(&self, ui: &mut egui::Ui, cfg: &CauHinhBocTach, rong: f32) {
        let bat: Vec<String> = self
            .profile_hien_tai(cfg)
            .map(|p| p.mo_hinh.iter().filter(|m| m.bat).filter_map(|m| crate::chuc_nang::boc_tach::core::profile::tim(&cfg.ds_mo_hinh, &m.ma)).map(|k| format!("{} · {}", k.ten, k.model_dung())).collect())
            .unwrap_or_default();
        let hien = match bat.len() {
            0 if self.profile.is_none() => "— Chọn profile trước —".to_string(),
            0 => "Profile chưa bật mô hình".to_string(),
            1 => bat[0].clone(),
            n => format!("{n} mô hình theo profile"),
        };
        ui.add_enabled_ui(false, |ui| {
            egui::ComboBox::from_id_salt("bt_mo_hinh_profile").icon(mui_ten_chon).truncate().width(rong + 1.0).selected_text(RichText::new(hien).font(rh::chu(13.5))).show_ui(ui, |_| {}).response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, false, "Mô hình của profile"));
        })
        .response
        .on_disabled_hover_text(if bat.is_empty() { "Mô hình đọc của profile chọn ở Cấu hình › Bóc tách › Sửa profile".to_string() } else { format!("Mô hình của profile (sửa ở Cấu hình):\n{}", bat.join("\n")) });
    }

    /// Ô chọn Loại tài liệu (khối phải dòng 1).
    fn o_loai_tai_lieu_rh(&mut self, ui: &mut egui::Ui, cao: f32, rong: f32) {
        let mut chon = None;
        let mut tao = false;
        let o = ui.scope(|ui| {
            kieu_o(ui, cao);
            let hien = self.loai_chon().map_or_else(|| RichText::new("— Chọn loại tài liệu —"), |l| RichText::new(&l.ten)).font(rh::chu(13.5));
            let ph = egui::ComboBox::from_id_salt("bt_loai").icon(mui_ten_chon).truncate().width(rong).selected_text(hien).show_ui(ui, |ui| {
                for (i, l) in self.ds_loai.iter().enumerate() {
                    if ui.selectable_label(self.loai == Some(i), &l.ten).clicked() {
                        chon = Some(i);
                    }
                }
                ui.separator();
                if ui.selectable_label(false, RichText::new("+ Tạo loại tài liệu mới…").color(chu_de::nhan(ui.ctx()).chinh)).clicked() {
                    tao = true;
                }
            });
            ph.response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, "Loại tài liệu"));
            if self.mo_o == Some("bt_loai") {
                self.mo_o = None;
                egui::Popup::open_id(ui.ctx(), ph.response.id.with("popup"));
            }
        });
        // ✎ cuối ô: sửa loại đang chọn (tên cột, mô tả, chuẩn hoá, thứ tự)
        let khoa_sua = self.dang_chay();
        if let Some(i) = self.loai.filter(|_| !khoa_sua) {
            let c = o.response.rect.right_center() - egui::vec2(38.0, 0.0);
            let r = Rect::from_center_size(c, egui::vec2(22.0, 22.0));
            let ph = ui.interact(r, ui.scope_id().with("bt_sua_loai_o"), Sense::click());
            ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Sửa loại tài liệu"));
            if ph.hovered() {
                ui.painter().rect_filled(r, 4.0, rh::XAM);
            }
            icon_svg::ve_net(ui, r.shrink(4.0), "pf_ten", Some(if ph.hovered() { rh::CHU } else { rh::CHU_PHU }), 1.6);
            if ph.on_hover_text("Sửa loại tài liệu: tên cột, mô tả, chuẩn hoá, thứ tự").on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                self.hop = Some(super::Hop::Sua(super::hop_loai::BanSua::moi(&self.ds_loai[i], i)));
            }
        }
        if tao && !khoa_sua {
            self.hop = Some(super::Hop::Sua(super::hop_loai::BanSua::tao(self.ds_loai.iter().map(|l| l.ten.clone()).collect())));
        }
        if let Some(i) = chon {
            self.loai = Some(i);
            self.truong.chon = 0;
            self.truong.bo_ket_qua_thu();
            self.nap_ket_qua();
        }
    }

    /// Khối "Kết quả" (Excel luôn ghi, không có ô tick): Google Sheet ghi vào đâu lần chạy này (theo profile: tạo mới / chỉ định; hoặc chọn
    /// Sheet lần trước / dán link) · Sheet có sẵn: số file chưa OK + "Đọc lại" · Mở Sheet. Trả `true` khi Cấu hình đổi.
    fn khoi_ghi_ra_rh(&mut self, ui: &mut egui::Ui, cfg: &mut CauHinhBocTach, khoa: &BTreeMap<String, String>, cao: f32, rong_dd: f32) -> bool {
        let mut doi = false;
        let ma_p = self.profile_hien_tai(cfg).map(|p| p.ma.clone()).unwrap_or_default();
        // Nhớ Sheet vừa ghi (link có sau lần ghi đầu) để chọn lại lần sau
        for s in &self.sheet {
            let l = s.link.lock().unwrap().clone();
            if !l.is_empty() && !ma_p.is_empty() {
                let ten = if s.ten.trim().is_empty() { format!("Sheet › {}", s.tab) } else { s.ten.clone() };
                doi |= crate::chuc_nang::boc_tach::core::profile::nho_sheet(&mut cfg.sheet_gan_day, &ma_p, &ten, &l);
            }
        }
        self.theo_doi_sheet_tt(cfg, ui.ctx());
        let chinh = self.profile_hien_tai(cfg).and_then(|p| p.sheet.iter().find(|s| s.bat && !s.la_cu()).cloned());
        let co_sheet = chinh.is_some() || self.sheet_dich.is_some();
        if co_sheet {
            let mac_dinh = match &chinh {
                Some(s) if !s.tao_moi => "Sheet chỉ định",
                _ => "Tạo Sheet mới",
            };
            let hien = self.sheet_dich.as_ref().map_or(mac_dinh.to_string(), |c| c.ten.clone());
            let gan_day: Vec<crate::chuc_nang::boc_tach::core::profile::SheetGanDay> = cfg.sheet_gan_day.iter().filter(|s| s.profile == ma_p).cloned().collect();
            let mut chon: Option<Option<ket_qua::SheetChon>> = None;
            let khoa_doi = self.dang_chay();
            let tom_tat = self.tom_tat_ghi_ra(cfg);
            ui.add_enabled_ui(!khoa_doi, |ui| {
                kieu_o(ui, cao);
                egui::ComboBox::from_id_salt("bt_sheet_dich").icon(mui_ten_chon).truncate().width(rong_dd).selected_text(RichText::new(format!("Google Sheet: {hien}")).font(rh::chu(13.5))).show_ui(ui, |ui| {
                    if ui.selectable_label(self.sheet_dich.is_none(), format!("{mac_dinh} (theo profile)")).clicked() {
                        chon = Some(None);
                    }
                    if !gan_day.is_empty() {
                        ui.separator();
                        ui.label(RichText::new("Ghi tiếp vào Sheet lần trước").font(rh::chu(12.0)).color(rh::CHU_PHU));
                        for g in &gan_day {
                            let dang = self.sheet_dich.as_ref().is_some_and(|c| c.link == g.link);
                            if ui.selectable_label(dang, &g.ten).on_hover_text(&g.link).clicked() {
                                chon = Some(Some(ket_qua::SheetChon { ten: g.ten.clone(), link: g.link.clone() }));
                            }
                        }
                    }
                    ui.separator();
                    if ui.selectable_label(false, "Dán link Sheet khác…").clicked() {
                        self.dan_link_sheet = Some(String::new());
                    }
                })
                .response
                .on_hover_text(&tom_tat);
            })
            .response
            .on_disabled_hover_text("Đang chạy: đổi Sheet sau khi chạy xong");
            if let Some(c) = chon {
                self.chot_sheet(None);
                self.sheet_dich = c;
                self.sheet.clear();
            }
            // Sheet có sẵn: đếm file chưa OK theo cột Trạng thái, cho đọc lại ngay
            if let Some(d) = &self.sheet_tt {
                if d.dang() {
                    ui.label(RichText::new("Đang đọc Sheet…").font(rh::chu(12.5)).color(rh::CHU_PHU));
                } else {
                    match d.kq.clone() {
                        Some(Ok(ok)) => {
                            let can = self.chi_so_theo_sheet(&ok, false).len();
                            let n_ok = ok.values().filter(|v| **v).count();
                            let tip = format!("Trên Sheet: {} dòng · {n_ok} OK · {} chưa OK (trống, Lỗi, Kém…). Nguồn đang xem: {can} file cần đọc (chưa OK hoặc chưa có trên Sheet). Dòng đã OK giữ nguyên.", ok.len(), ok.len() - n_ok);
                            if can == 0 {
                                ui.label(RichText::new("Sheet đã OK hết").font(rh::chu(12.5)).color(crate::giao_dien::hang_ds::CHU_OK)).on_hover_text(tip);
                            } else if !self.dang_chay() && crate::giao_dien::hang_ds::link(ui, &format!("Đọc {can} file chưa OK")).on_hover_text(tip).clicked() {
                                self.chay_theo_sheet(false, cfg, khoa, ui.ctx());
                            }
                        }
                        Some(Err(e)) => {
                            ui.label(RichText::new("Không đọc được Sheet").font(rh::chu(12.5)).color(rh::DO)).on_hover_text(e);
                        }
                        None => {}
                    }
                }
            }
        } else {
            ui.add_enabled_ui(false, |ui| {
                kieu_o(ui, cao);
                egui::ComboBox::from_id_salt("bt_sheet_dich_tat").icon(mui_ten_chon).truncate().width(rong_dd).selected_text(RichText::new("Chỉ ghi Excel").font(rh::chu(13.5))).show_ui(ui, |_| {}).response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, false, "Google Sheet"));
            })
            .response
            .on_disabled_hover_text(format!("{}\nBật ghi Google Sheet ở Cấu hình › Bóc tách (Sửa profile, bước 3)", self.tom_tat_ghi_ra(cfg)));
        }
        {
            let link = self.link_sheet(cfg);
            let co_link = !link.is_empty();
            let mau = if co_link { chu_de::nhan(ui.ctx()).chinh } else { rh::CHU_MO };
            let l = ui.add_enabled(co_link, egui::Label::new(RichText::new("Mở Sheet").font(rh::chu(13.5)).color(mau)).sense(Sense::click()));
            if co_link && l.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if l.on_disabled_hover_text("Chưa có Sheet nào có link").clicked() {
                ui.ctx().open_url(egui::OpenUrl::new_tab(link));
            }
        }
        self.hop_dan_link_sheet(ui.ctx());
        doi
    }

    /// Hộp nhỏ dán link Google Sheet có sẵn để ghi lần chạy này.
    fn hop_dan_link_sheet(&mut self, ctx: &egui::Context) {
        let Some(mut link) = self.dan_link_sheet.take() else { return };
        let mut mo = true;
        let mut xong = false;
        egui::Window::new("Ghi vào Google Sheet có sẵn").collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).open(&mut mo).show(ctx, |ui| {
            ui.label("Link Google Sheet (đã chia sẻ cho email service account quyền Biên tập):");
            ui.add(egui::TextEdit::singleline(&mut link).desired_width(460.0).hint_text("https://docs.google.com/spreadsheets/d/…"));
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let dung = crate::chuc_nang::boc_tach::core::sheet::id_sheet(&link).is_some();
                if ui.add_enabled(dung, egui::Button::new("Dùng Sheet này")).clicked() {
                    xong = true;
                }
                if ui.button("Huỷ").clicked() {
                    link.clear();
                    xong = true;
                    self.dan_link_sheet = None;
                }
            });
        });
        if xong {
            if !link.trim().is_empty() {
                self.chot_sheet(None);
                self.sheet_dich = Some(ket_qua::SheetChon { ten: "Sheet đã dán link".into(), link: link.trim().to_string() });
                self.sheet.clear();
            }
        } else if mo {
            self.dan_link_sheet = Some(link);
        }
    }

    /// Hàng tab: Trường dữ liệu (n) | Kết quả bóc (n), gạch chân màu chức năng ở tab đang chọn; bên phải cảnh báo và nút
    /// thu gọn khối đầu vào.
    fn thanh_tab_rh(&mut self, ui: &mut egui::Ui, bk: &BangKieu) {
        let cao = chu_de::khung(42.0);
        let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), cao), Sense::hover());
        ui.painter().hline(rect.x_range(), rect.bottom() - 0.5, Stroke::new(1.0, bk.vien_nhat));
        let mau_cn = rh::mau_cn(ui.ctx(), rh::M_BOC).m;
        let san_kq = self.san_sang();
        let so_truong = self.loai_chon().map_or(0, |l| l.truong.len());
        let mut x = rect.left() + 6.0;
        for (tab, ten, so) in [(Tab::Truong, "Trường dữ liệu", so_truong), (Tab::KetQua, "Kết quả bóc", self.files.len())] {
            let san = if tab == Tab::Truong { self.loai.is_some() } else { san_kq };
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
        let Some(cb) = self.canh_bao().filter(|_| san_kq) else { return };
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
        let (nut, chu, goi_y, bat, hien) = self.nut_chay_hien_tai(cfg);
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
                        if let Some(n) = c.nhip.first() {
                            ket_qua::nut_nhip(ui, n);
                        }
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
