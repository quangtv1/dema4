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
    // Mặc định nền trắng (lẫn vào ô), dấu x xám; rê chuột vào mới hiện nền xám nhẹ, dấu x đậm hơn
    let (nen, net) = if ph.hovered() { (Color32::from_rgb(0xe8, 0xe8, 0xe8), rh::CHU) } else { (Color32::WHITE, rh::CHU_PHU) };
    ui.painter().circle_filled(o.center(), 9.0, nen);
    icon_svg::ve_net(ui, Rect::from_center_size(o.center(), egui::vec2(10.0, 10.0)), "rh_x", Some(net), 1.8);
    ph.on_hover_text(ten).on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// Nhãn cột trái của một ô: căn phải trong cột rộng `rong` để chữ luôn nằm sát ô của nó (hai dòng vẫn thẳng mép ô).
fn nhan(ui: &mut egui::Ui, chu: &str, rong: f32, mau: Color32) -> egui::Response {
    ui.allocate_ui_with_layout(egui::vec2(rong, chu_de::khung(34.0)), Layout::right_to_left(Align::Center), |ui| {
        ui.set_min_width(rong);
        ui.label(RichText::new(chu).font(rh::chu(13.5)).color(mau))
    })
    .inner
}

/// Nút viên thuốc rộng cố định `rong` (để hai nút ở cùng một cột bằng nhau), cao bằng ô chọn cùng dòng.
fn nut_rong(ui: &mut egui::Ui, nhan: &str, icon: Option<&str>, kieu: KieuNut, bat: bool, rong: f32) -> egui::Response {
    let (r, _) = ui.allocate_exact_size(egui::vec2(rong, chu_de::khung(34.0)), Sense::hover());
    rh::nut(ui, r, ui.next_auto_id().with(("bt_nut_rong", nhan)), nhan, icon.map(|k| (k, 14.0)), rh::chu(13.0), kieu, bat)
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
            // Lề trái / phải 12: nhãn "Chọn mô hình", "Thư mục PDF" gần mép thẻ, ô Metadata / Kết quả kéo sát mép phải
            the(ui, bk, Margin { left: 12, right: 12, top: 14, bottom: 14 }, false, |ui| {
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

    /// Hai dòng đầu vào trên một lưới cột, nhãn căn phải sát ô của nó:
    /// `Chọn mô hình` Đầu vào · Mô hình  │ ☐ Theo lô [Kiểm tra] │ `Metadata` ▾
    /// `Thư mục PDF`  Nguồn (= Đầu vào + Mô hình) │ Nâng cao ▾ [Cập nhật] │ `Kết quả`  ▾
    /// Cột nhãn / cột phụ / cột nút rộng theo chữ thật; Đầu vào + Mô hình và Metadata / Kết quả chia phần còn lại nên giãn
    /// theo cửa sổ. Mọi ô luôn có mặt (không dùng được thì mờ) và hai chế độ dùng cùng ô Kết quả, nên đổi giữa profile và
    /// chế độ Mặc định (1-1) không làm ô nào xê dịch. "Cập nhật" / F5 quét lại nguồn; quay lại cửa sổ tự quét
    /// lại nguồn 1 thư mục trên máy (`tu_nap_lai`). Trả `true` khi đổi tuỳ chọn cần ghi.
    fn hai_dong_dau_vao_rh(&mut self, ui: &mut egui::Ui, cfg: &mut CauHinhBocTach, khoa: &BTreeMap<String, String>) -> bool {
        let mut cfg_doi = false;
        let cao = chu_de::khung(34.0);
        let khe_x = chu_de::khung(10.0);
        let f_nhan = rh::chu(13.5);
        let f_nut = rh::chu(13.0);
        let (rong_nhan, rong_nhan_phai, rong_phu, rong_cot_nut) = {
            let p = ui.painter();
            let do_chu = |s: &str| p.layout_no_wrap(s.into(), f_nhan.clone(), rh::CHU).size().x;
            (
                do_chu("Chọn mô hình").max(do_chu("Thư mục PDF")).ceil() + 2.0,
                do_chu("Metadata").max(do_chu("Kết quả")).ceil() + 2.0,
                // Ô tick (≈ 18 + 6) + "Theo lô" và link "Nâng cao ▾"
                (do_chu("Theo lô") + 24.0).max(do_chu("Nâng cao ▾")).ceil(),
                // Nút gọn: đệm 8 mỗi bên, rộng theo chữ dài nhất ("Đang cập nhật…" hiện chữ "Cập nhật" mờ nên không tính)
                ["Kiểm tra", "Đang thử…", "Cập nhật"].iter().map(|c| rh::rong_nut(p, c, &f_nut, Some(14.0), 8.0)).fold(0.0, f32::max).ceil(),
            )
        };
        // Phần giãn chia cho Đầu vào + Mô hình (≈ 54%) và ô Metadata / Kết quả (≈ 46%, cùng cột cùng bề rộng); chừa 4 px
        // mép phải vì ô chọn vẽ rộng hơn `width` một chút
        let khe_phai = chu_de::khung(16.0);
        let co_dinh = rong_nhan + rong_phu + rong_cot_nut + khe_phai + rong_nhan_phai + 4.0 * khe_x + chu_de::khung(6.0) + 4.0;
        let gian = (ui.available_width() - co_dinh).max(0.0);
        let rong_dd = (gian * 0.46).max(chu_de::khung(220.0)).floor();
        let rong_ab = (gian - rong_dd).max(chu_de::khung(320.0)).floor();
        let rong_dv = (rong_ab * 0.4).round();
        let rong_mh = rong_ab - rong_dv - khe_x;
        ui.spacing_mut().item_spacing = egui::vec2(khe_x, chu_de::khung(10.0));
        let kieu = KieuO { font: Some(rh::chu(13.5)), xanh: rh::XANH_LA, do_: rh::DO, mo: rh::CHU_MO };
        let nhanh = self.che_do_nhanh();
        // Ô phụ (Theo lô / Nâng cao) rộng cố định, căn giữa theo chiều dọc; nút Kiểm tra / Cập nhật đứng sát sau (khe nhỏ
        // hơn khe thường) để cụm tuỳ chọn – nút gọn một chỗ
        let khe_nut = chu_de::khung(6.0);
        let o_phu = |ui: &mut egui::Ui, ve: &mut dyn FnMut(&mut egui::Ui)| {
            ui.allocate_ui_with_layout(egui::vec2(rong_phu, cao), Layout::left_to_right(Align::Center), |ui| {
                ui.set_min_width(rong_phu);
                ve(ui);
            });
            ui.add_space(khe_nut - khe_x);
        };
        // Dòng 1 ghi lại mép trái của cột phụ, cột nút, nhãn phải và bề rộng ô cuối; dòng 2 bám đúng các mốc đó (ô chọn vẽ
        // rộng hơn `width` khác nhau tuỳ loại nên tự xếp thì hai dòng lệch nhau, ô cuối dòng 2 tràn mép)
        let (mut x_phu, mut x_nut, mut x_phai, mut rong_cuoi) = (0.0f32, 0.0f32, 0.0f32, rong_dd);
        // Mép phải thật của ô Mô hình / ô Metadata ở dòng 1; ô Nguồn / Kết quả dòng 2 bù bề rộng cho trùng mép. Mỗi loại ô
        // chọn vẽ rộng hơn `width` một khoảng riêng nên đo thật rồi bù dần qua từng khung hình (lưu trong bộ nhớ egui)
        let (mut phai_mh, mut phai_md) = (0.0f32, 0.0f32);
        let id_bu = ui.scope_id().with("bt_bu_mep_dong_2");
        let bu: [f32; 2] = ui.ctx().data(|d| d.get_temp(id_bu)).unwrap_or([0.0, 0.0]);
        let toi = |ui: &mut egui::Ui, x: f32| {
            let thieu = x - ui.cursor().min.x;
            if thieu > 0.0 {
                ui.add_space(thieu);
            }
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
            phai_mh = o_mh.response.rect.right();
            if nhanh {
                if !cfg.profile_nhanh.mo_hinh.is_empty() && nut_x(ui, o_mh.response.rect.right_center() - egui::vec2(36.0, 0.0), "Bỏ mô hình để chọn lại") {
                    cfg_doi |= self.bo_mo_hinh_nhanh(cfg);
                }
            } else if self.profile.is_some() && !self.dang_chay() && nut_x(ui, o_dv.response.rect.right_center() - egui::vec2(36.0, 0.0), "Bỏ profile để chọn lại") {
                cfg_doi |= self.bo_profile(cfg, ui.ctx());
            }
            let co_gemini = self.co_gemini(cfg);
            x_phu = ui.cursor().min.x;
            o_phu(ui, &mut |ui| {
                if co_gemini {
                    cfg_doi |= self.o_theo_lo(ui, cfg);
                } else {
                    let mut tat = false;
                    ui.add_enabled_ui(false, |ui| crate::giao_dien::khung_hop::o_tick(ui, &mut tat, "Theo lô")).response.on_disabled_hover_text("Gửi theo lô chỉ có với mô hình Gemini");
                }
            });
            let dang = self.dang_thu_ket_noi();
            x_nut = ui.cursor().min.x;
            if nut_rong(ui, if dang { "Đang thử…" } else { "Kiểm tra" }, Some("rh_tick"), KieuNut::Vien, self.profile.is_some() && !dang, rong_cot_nut).on_hover_text("Kiểm tra kết nối tới mọi mô hình đang bật").on_disabled_hover_text("Chưa chọn đầu vào").clicked() {
                self.kiem_tra_ket_noi(ui.ctx(), cfg, khoa);
            }
            if let Some(ma) = chon {
                cfg_doi |= self.chon_profile(&ma, cfg, ui.ctx());
            }
            ui.add_space(khe_phai - khe_x);
            x_phai = ui.cursor().min.x;
            nhan(ui, "Metadata", rong_nhan_phai, rh::CHU).on_hover_text("Loại tài liệu: mỗi loại có bộ trường, mô tả, chuẩn hoá và trang đọc riêng");
            // Ô cuối dòng lấp phần còn lại tới mép (chừa 6 px vì ô chọn vẽ rộng hơn `width`); dòng 2 dùng lại đúng bề rộng này
            rong_cuoi = (ui.available_width() - 6.0).max(rong_dd).floor();
            phai_md = ui.scope(|ui| self.o_loai_tai_lieu_rh(ui, cao, rong_cuoi)).response.rect.right();
        });
        ui.horizontal(|ui| {
            nhan(ui, "Thư mục PDF", rong_nhan, rh::CHU);
            let mut chon = None;
            let o_ng = ui.scope(|ui| {
                kieu_o(ui, cao);
                let rong_ng = (rong_ab + bu[0]).max(chu_de::khung(200.0));
                if nhanh {
                    cfg_doi |= self.o_nguon_nhanh(ui, cfg, rong_ng, &kieu);
                } else {
                    chon = self.o_nguon(ui, rong_ng, &kieu);
                }
            });
            let lech_ng = phai_mh - o_ng.response.rect.right();
            let co_nguon = if nhanh { !cfg.profile_nhanh.nguon.is_empty() } else { !self.nguon_lam.is_empty() };
            if co_nguon && !self.dang_chay() && nut_x(ui, o_ng.response.rect.right_center() - egui::vec2(36.0, 0.0), "Bỏ nguồn để chọn lại") {
                cfg_doi |= self.bo_nguon(cfg, ui.ctx());
            }
            // Nâng cao (gửi PDF / ảnh, trang đọc): chỉ thư mục trên máy; nguồn kho luôn gửi cả file
            let co_nang_cao = self.nang_cao_nguon_mut(cfg).is_some();
            toi(ui, x_phu);
            o_phu(ui, &mut |ui| {
                if co_nang_cao {
                    cfg_doi |= self.nut_nang_cao_nguon(ui, cfg);
                } else {
                    ui.add_enabled(false, egui::Label::new(RichText::new("Nâng cao ▾").font(rh::chu(13.5)).color(rh::CHU_MO))).on_disabled_hover_text("Nâng cao chỉ áp cho thư mục PDF trên máy này (nguồn trên kho luôn gửi cả file)");
                }
            });
            if let Some(j) = chon {
                self.chuyen_nguon(j);
            }
            // "Cập nhật" thẳng cột dưới "Kiểm tra": quét lại thư mục / liệt kê lại kho để đếm lại PDF (F5 cũng vậy)
            let nap = self.dang_nap();
            let bat = self.profile.is_some() && !nap && !self.dang_chay() && !self.nguon_lam.is_empty();
            toi(ui, x_nut);
            if nut_rong(ui, "Cập nhật", Some("rh_lam_moi"), KieuNut::Vien, bat, rong_cot_nut)
                .on_hover_text("Đếm lại file PDF trong thư mục / kho đang chọn (phím F5)")
                .on_disabled_hover_text(if nap { "Đang đọc danh sách file…" } else { "Chưa có thư mục PDF hoặc kho" })
                .clicked()
            {
                self.nap_lai_nguon(cfg, ui.ctx());
            }
            ui.add_space(khe_phai - khe_x);
            toi(ui, x_phai);
            nhan(ui, "Kết quả", rong_nhan_phai, rh::CHU);
            // Phòng khi dòng 2 lỡ rộng hơn dòng 1: không vượt phần còn lại tới mép
            let rong_cuoi = (rong_cuoi + bu[1]).min((ui.available_width() - 6.0).floor()).max(chu_de::khung(120.0));
            // Chế độ Mặc định ghi Google Sheet dùng chung ô Kết quả với profile (Sheet lần trước, đọc lại file chưa OK)
            let nhanh_sheet = nhanh && super::dau_vao::KieuKetQua::cua(&cfg.profile_nhanh) == super::dau_vao::KieuKetQua::Sheet;
            let o_kq = ui.scope(|ui| {
                if nhanh_sheet {
                    cfg_doi |= self.khoi_ghi_ra_rh(ui, cfg, khoa, cao, rong_cuoi, true);
                    cfg_doi |= self.hop_ket_qua_nhanh(cfg);
                } else if nhanh {
                    kieu_o(ui, cao);
                    cfg_doi |= self.khoi_ket_qua_nhanh(ui, cfg, rong_cuoi);
                } else {
                    cfg_doi |= self.khoi_ghi_ra_rh(ui, cfg, khoa, cao, rong_cuoi, false);
                }
            });
            self.nut_chon_sheet(ui, o_kq.response.rect, cfg);
            let lech_kq = phai_md - o_kq.response.rect.right();
            // Còn lệch quá nửa điểm: cộng dồn vào phần bù và vẽ lại khung sau (một hai khung là khớp)
            // (phần bù chạm giới hạn hoặc ô không dãn thêm được vì cửa sổ hẹp thì thôi, không vẽ lại mãi)
            let moi = [(bu[0] + lech_ng).clamp(-80.0, 80.0), (bu[1] + lech_kq).clamp(-80.0, 80.0)];
            if (moi[0] - bu[0]).abs() > 0.5 || (moi[1] - bu[1]).abs() > 0.5 {
                ui.ctx().data_mut(|d| d.insert_temp(id_bu, moi));
                ui.ctx().request_repaint();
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
            // Giới hạn bề rộng: tên mô hình dài bị rút gọn "…" thay vì kéo ô dài ra, đẩy cả dòng
            ui.set_max_width(rong + 1.0);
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
            ui.set_max_width(rong);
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

    /// Ô "Kết quả" của profile, cùng hình dạng với chế độ Mặc định: ô hiện nơi ghi thật (`noi_ghi_hien`); menu chọn Sheet lần
    /// chạy này (theo profile / Sheet lần trước / dán link), "Đọc … file chưa OK trên Sheet", mở thư mục Excel / mở Sheet.
    /// Excel luôn ghi. Trả `true` khi Cấu hình đổi.
    /// `nhanh`: chế độ Mặc định đang ghi Google Sheet — đầu menu thêm các mục đổi kiểu nơi ghi (Cạnh gốc / Đường dẫn /
    /// Sheet mới / Sheet có sẵn), phần còn lại (Sheet lần trước, đọc file chưa OK…) dùng chung với profile.
    fn khoi_ghi_ra_rh(&mut self, ui: &mut egui::Ui, cfg: &mut CauHinhBocTach, khoa: &BTreeMap<String, String>, cao: f32, rong_dd: f32, nhanh: bool) -> bool {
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
        // Sheet có sẵn: đếm file chưa OK theo cột Trạng thái (lệnh "Đọc … file chưa OK" trong menu)
        let mut tt_sheet: Option<(String, Option<String>, Option<usize>)> = None; // (chữ, gợi ý, số file đọc lại được)
        // Đọc lại bằng Pro: chỉ các dòng đã có mà chưa OK (Lỗi, Cần kiểm…) — (chữ, gợi ý, bấm được)
        let mut tt_pro: Option<(String, String, bool)> = None;
        if let Some(d) = &self.sheet_tt {
            if d.dang() {
                tt_sheet = Some(("Đang đọc trạng thái…".into(), None, None));
            } else {
                match d.kq.clone() {
                    Some(Ok(ok)) => {
                        let can = self.chi_so_theo_sheet(&ok, super::ket_qua::ChonSheet::ChuaOkHoacMoi).len();
                        let n_ok = ok.values().filter(|v| **v).count();
                        let tip = format!("Trên Sheet: {} dòng · {n_ok} OK · {} chưa OK (trống, Lỗi, Cần kiểm…). Nguồn đang xem: {can} file cần đọc (chưa OK hoặc chưa có trên Sheet). Dòng đã OK giữ nguyên.", ok.len(), ok.len() - n_ok);
                        let n_pro = self.chi_so_theo_sheet(&ok, super::ket_qua::ChonSheet::ChiChuaOk).len();
                        let noi = if d.tu_excel { "Excel" } else { "Sheet" };
                        tt_pro = Some(match self.mo_hinh_pro(cfg, khoa) {
                            Ok(m) => (format!("Đọc lại {n_pro} dòng chưa OK bằng Pro"), format!("Đọc lại bằng {} các dòng chưa OK trên {noi} (Lỗi, Cần kiểm…) của nguồn đang xem; kết quả Pro thay cả dòng và chấm lại độ tin cậy. File chưa có dòng không đọc. Pro chậm và đắt hơn nhiều.", m.ten), n_pro > 0),
                            Err(e) => (format!("Đọc lại {n_pro} dòng chưa OK bằng Pro"), e, false),
                        });
                        tt_sheet = Some(if can == 0 { (format!("{} đã OK hết", if d.tu_excel { "Excel" } else { "Sheet" }), Some(tip), None) } else { (format!("Đọc {can} file chưa OK trên {}", if d.tu_excel { "Excel" } else { "Sheet" }), Some(tip), Some(can)) });
                    }
                    Some(Err(e)) => tt_sheet = Some(("Không đọc được Sheet".into(), Some(e), None)),
                    None => {}
                }
            }
        }
        let font = rh::chu(13.5);
        let day_du = self.noi_ghi_hien(cfg);
        let hien = super::dau_vao::rut_trai(ui, &day_du, &font, rong_dd - 66.0);
        let tom_tat = self.tom_tat_ghi_ra(cfg);
        let mut chon_kieu: Option<super::dau_vao::ChonKetQua> = None;
        let mut doc_lai = false;
        let mut doc_pro = false;
        let mut doi_pro = false;
        let mut mo_menu = false;
        let mut mo_chon = false;
        let khoa_doi = self.dang_chay();
        ui.add_enabled_ui(!khoa_doi, |ui| {
            kieu_o(ui, cao);
            ui.set_max_width(rong_dd);
            let ph = egui::ComboBox::from_id_salt("bt_sheet_dich").icon(mui_ten_chon).truncate().width(rong_dd).selected_text(RichText::new(hien).font(font.clone())).show_ui(ui, |ui| {
                if nhanh {
                    chon_kieu = Self::muc_kieu_nhanh(ui, cfg);
                    ui.separator();
                }
                if ui.selectable_label(false, "Chọn nơi ghi kết quả…").on_hover_text("Excel (chọn tab, tự tạo nếu chưa có) và Google Sheet (tick tuỳ chọn)").clicked() {
                    mo_chon = true;
                }
                if let Some((chu, tip, can)) = &tt_sheet {
                    ui.separator();
                    let r = ui.add_enabled(can.is_some(), egui::Button::selectable(false, chu.as_str()));
                    let r = match tip { Some(t) => r.on_hover_text(t).on_disabled_hover_text(t), None => r };
                    if r.clicked() {
                        doc_lai = true;
                    }
                }
                if let Some((chu, tip, bat)) = &tt_pro {
                    let r = ui.add_enabled(*bat, egui::Button::selectable(false, chu.as_str())).on_hover_text(tip.as_str()).on_disabled_hover_text(tip.as_str());
                    if r.clicked() {
                        doc_pro = true;
                    }
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Mô hình Pro").font(rh::chu(12.5)).color(rh::CHU_PHU));
                        let o = ui.add(egui::TextEdit::singleline(&mut cfg.model_pro).desired_width(190.0).hint_text(crate::chuc_nang::boc_tach::core::mo_hinh::MODEL_PRO_MAC_DINH));
                        doi_pro |= o.on_hover_text("Tên model Pro gọi qua cùng kết nối Gemini của profile; để trống = mặc định. Model không có trên dự án sẽ báo lỗi 404.").changed();
                    });
                }
                self.muc_mo_ket_qua(ui, cfg);
            });
            mo_menu = ph.response.clicked();
            ph.response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, "Kết quả"));
            ph.response.on_hover_text(format!("{day_du}\n{tom_tat}"));
        })
        .response
        .on_disabled_hover_text("Đang chạy: đổi nơi ghi sau khi chạy xong");
        if doc_lai && !self.dang_chay() {
            self.chay_theo_sheet(super::ket_qua::ChonSheet::ChuaOkHoacMoi, false, cfg, khoa, ui.ctx());
        }
        if doc_pro && !self.dang_chay() {
            self.chay_theo_sheet(super::ket_qua::ChonSheet::ChiChuaOk, true, cfg, khoa, ui.ctx());
        }
        doi |= doi_pro;
        // Mở menu: số "file chưa OK" phải theo Sheet lúc này, không theo lần đọc trước
        if mo_menu && !self.dang_chay() {
            self.doc_lai_sheet_tt(cfg, ui.ctx());
        }
        if let Some(c) = chon_kieu {
            doi |= self.ap_chon_nhanh(c, cfg, ui.ctx());
        }
        if mo_chon {
            self.mo_hop_chon_sheet(cfg);
        }
        doi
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
        let noi_xem = self.noi_xem_ket_qua(cfg);
        let rong_xem = if noi_xem.is_some() { rh::rong_nut(ui.painter(), "Xem kết quả", &rh::dam(13.0), None, 14.0) + 8.0 } else { 0.0 };
        let rong_phu = rh::rong_nut(ui.painter(), "Chạy lại tất cả", &rh::dam(13.0), None, 14.0);
        let dang_chay = self.chay.is_some();
        let rong_nut_phai = if dang_chay { rh::rong_nut(ui.painter(), "Đang dừng…", &rh::chu(13.0), Some(15.0), 14.0) + chu_de::khung(200.0) } else { rong_chinh + if co_phu { rong_phu + 8.0 } else { 0.0 } + rong_xem };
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
                // Xem lại kết quả khi chưa tắt app: ưu tiên Google Sheet, không có thì mở file Excel
                if let Some(noi) = &noi_xem {
                    let goi_y = match noi {
                        super::chon_profile::NoiXem::Sheet(_) => "Mở Google Sheet kết quả trên trình duyệt".to_string(),
                        super::chon_profile::NoiXem::Excel(p) => format!("Mở file Excel kết quả: {}", p.display()),
                    };
                    if rh::nut_xep(ui, "Xem kết quả", None, KieuNut::VienXanh, true, 32.0).on_hover_text(goi_y).clicked() {
                        Self::mo_noi_xem(ui.ctx(), noi);
                    }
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
