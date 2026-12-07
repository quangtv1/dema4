//! Màn làm việc Đóng gói SIP, cùng bố cục màn Ký số: cột trái (danh sách hồ sơ + lọc), hàng "Đầu vào / Ghi ra",
//! tấm giữa (chi tiết hồ sơ | cột phải "Thông tin gói") và thanh đáy (tiến độ + nút Đóng gói).

use eframe::egui::{self, Color32, Rect, RichText, Sense, Stroke, StrokeKind};

use super::kieu::{self, font, KieuNut};
use super::{dung_luong, hien_duong_dan, Loc, ManDongGoi, TabGiua, Xem};
use crate::chuc_nang::dong_goi_sip::core::chuan::{self, LoaiGoi, TRUONG_VAN_BAN};
use crate::chuc_nang::dong_goi_sip::core::goi::CachDatTen;
use crate::chuc_nang::dong_goi_sip::core::kiem_tra::{HoSo, MucDo, VanBan};
use crate::giao_dien::icon_svg;

const CAO_DAU: f32 = 50.0;
const CAO_DONG: f32 = 52.0;
const CAO_LOC: f32 = 92.0;
const CAO_DONG_VB: f32 = 34.0;
const RONG_O_GHI_RA: f32 = 230.0;

fn mau_muc(m: MucDo) -> Color32 {
    match m {
        MucDo::Dat => kieu::XANH_LA,
        MucDo::CanhBao => kieu::CAM,
        MucDo::Loi => kieu::DO,
    }
}

fn ten_muc(m: MucDo) -> &'static str {
    match m {
        MucDo::Dat => "Đạt",
        MucDo::CanhBao => "Cảnh báo",
        MucDo::Loi => "Lỗi",
    }
}

fn khop_loc(loc: Option<Loc>, m: MucDo) -> bool {
    match loc {
        None => true,
        Some(Loc::Dat) => m == MucDo::Dat,
        Some(Loc::CanhBao) => m == MucDo::CanhBao,
        Some(Loc::Loi) => m == MucDo::Loi,
    }
}

/// Dải dọc `r` kéo được để đổi bề rộng cột; trả độ dời ngang khi đang kéo.
fn tay_keo_cot(ui: &mut egui::Ui, r: Rect) -> Option<f32> {
    let ph = ui.interact(r, ui.scope_id().with("dg_keo_cot"), Sense::drag());
    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Splitter, true, "Kéo đổi bề rộng danh sách"));
    if ph.hovered() || ph.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
        ui.painter().vline(r.center().x, r.y_range().shrink(12.0), Stroke::new(2.0, kieu::XANH.gamma_multiply(if ph.dragged() { 1.0 } else { 0.45 })));
    }
    ph.dragged().then(|| ph.drag_delta().x).filter(|d| *d != 0.0)
}

impl ManDongGoi {
    pub(super) fn ve_lam_viec(&mut self, ui: &mut egui::Ui) {
        kieu::ap_kieu(ui);
        let tong = ui.available_rect_before_wrap();
        ui.painter().rect_filled(tong, 0.0, kieu::NEN);
        let trong = tong.shrink(kieu::HO);
        let rong_trai = self.rong_trai.unwrap_or_else(|| kieu::rong_ds(tong.width())).clamp(220.0, (tong.width() * 0.4).max(220.0));
        let r_trai = Rect::from_min_size(trong.min, egui::vec2(rong_trai, trong.height()));
        let x0 = r_trai.right() + kieu::HO;
        let r_vao = Rect::from_min_max(egui::pos2(x0, trong.top()), egui::pos2(trong.right(), trong.top() + kieu::CAO_VAO));
        let r_duoi = Rect::from_min_max(egui::pos2(x0, trong.bottom() - kieu::CAO_DUOI), trong.max);
        let r_than = Rect::from_min_max(egui::pos2(x0, r_vao.bottom() + kieu::HO), egui::pos2(trong.right(), r_duoi.top() - kieu::HO));
        self.phim_tat(ui);

        kieu::tam(ui, r_trai);
        kieu::vung(ui, r_trai, |ui| self.cot_trai(ui));
        let khe = Rect::from_min_max(egui::pos2(r_trai.right(), trong.top()), egui::pos2(x0, trong.bottom()));
        if let Some(d) = tay_keo_cot(ui, khe) {
            self.rong_trai = Some(rong_trai + d);
        }
        kieu::che_goc(ui, r_trai);

        kieu::tam(ui, r_vao);
        kieu::vung(ui, r_vao.shrink2(egui::vec2(16.0, 0.0)), |ui| self.hang_dau_vao(ui));
        kieu::che_goc(ui, r_vao);

        kieu::tam(ui, r_than);
        let rong_phai = kieu::rong_phai(tong.width()).min(r_than.width() * 0.5);
        let r_phai = Rect::from_min_max(egui::pos2(r_than.right() - rong_phai, r_than.top()), r_than.max);
        let r_giua = Rect::from_min_max(r_than.min, egui::pos2(r_phai.left(), r_than.bottom()));
        kieu::vung(ui, r_giua, |ui| self.ve_giua(ui));
        ui.painter().vline(r_phai.left() - 0.5, r_phai.y_range(), Stroke::new(1.0, kieu::VIEN_KHUNG));
        kieu::vung(ui, r_phai, |ui| {
            egui::ScrollArea::vertical().id_salt("dg_cot_phai").auto_shrink([false, false]).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                self.cot_phai(ui);
            });
        });
        kieu::che_goc(ui, r_than);

        kieu::tam(ui, r_duoi);
        kieu::vung(ui, r_duoi, |ui| self.thanh_duoi(ui, rong_phai));
        kieu::che_goc(ui, r_duoi);
    }

    /// Mũi tên lên / xuống đổi hồ sơ đang xem trong danh sách đã lọc.
    fn phim_tat(&mut self, ui: &egui::Ui) {
        if ui.ctx().text_edit_focused() || egui::Popup::is_any_open(ui.ctx()) {
            return;
        }
        let (len, xuong) = ui.input(|i| (i.key_pressed(egui::Key::ArrowUp), i.key_pressed(egui::Key::ArrowDown)));
        if !len && !xuong {
            return;
        }
        let ds = self.dong_hien();
        if ds.is_empty() {
            return;
        }
        let k = ds.iter().position(|x| Some(*x) == self.xem).unwrap_or(0);
        let k = if xuong { (k + 1).min(ds.len() - 1) } else { k.saturating_sub(1) };
        self.xem = Some(ds[k]);
        self.cuon_ds = true;
    }

    /// Các mục của danh sách sau lọc (hồ sơ + nhóm "Chưa ghép được" ở cuối).
    pub(super) fn dong_hien(&self) -> Vec<Xem> {
        let Some(kq) = &self.kq else { return Vec::new() };
        let mut v: Vec<Xem> = kq.ho_so.iter().enumerate().filter(|(_, h)| khop_loc(self.loc, h.muc_do())).map(|(i, _)| Xem::HoSo(i)).collect();
        if (!kq.le.is_empty() || !kq.loi_chung.is_empty()) && khop_loc(self.loc, MucDo::Loi) {
            v.push(Xem::ChuaGhep);
        }
        v
    }

    fn dem_muc(&self, m: MucDo) -> usize {
        self.kq.as_ref().map_or(0, |k| k.ho_so.iter().filter(|h| h.muc_do() == m).count())
    }

    // ------------------------------------------------------------ Cột trái

    fn cot_trai(&mut self, ui: &mut egui::Ui) {
        ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
        let khoa = self.dang_chay();
        let (rd, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), CAO_DAU), Sense::hover());
        ui.painter().hline(rd.x_range(), rd.bottom() - 0.5, Stroke::new(1.0, kieu::VIEN_KHUNG));
        // Tick tất cả hồ sơ đủ điều kiện
        let du: Vec<String> = self.kq.as_ref().map(|k| k.ho_so.iter().filter(|h| self.du_dieu_kien(h)).map(|h| h.ma.clone()).collect()).unwrap_or_default();
        let tat_ca = !du.is_empty() && du.iter().all(|m| !self.bo_chon.contains(m));
        let o_tat = Rect::from_min_size(egui::pos2(rd.left() + 16.0, rd.top()), egui::vec2(26.0, rd.height()));
        let bam_duoc = !khoa && !du.is_empty();
        let ph = ui.interact(o_tat, ui.scope_id().with("dg_tick_tat"), if bam_duoc { Sense::click() } else { Sense::hover() });
        ph.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, bam_duoc, tat_ca, "Chọn tất cả hồ sơ đủ điều kiện"));
        kieu::o_tick(ui, o_tat, tat_ca, !bam_duoc);
        if ph.on_hover_text("Chọn / bỏ chọn mọi hồ sơ đủ điều kiện").clicked() {
            for m in du {
                if tat_ca {
                    self.bo_chon.insert(m);
                } else {
                    self.bo_chon.remove(&m);
                }
            }
        }
        ui.painter().text(egui::pos2(rd.left() + 48.0, rd.center().y), egui::Align2::LEFT_CENTER, "Hồ sơ", font(14.0, true), kieu::CHU);
        let tong = self.kq.as_ref().map_or(0, |k| k.ho_so.len());
        let so_chon = self.ho_so_se_dong().len();
        ui.painter().text(egui::pos2(rd.right() - 16.0, rd.center().y), egui::Align2::RIGHT_CENTER, format!("chọn {so_chon}/{tong}"), font(12.0, false), kieu::CHU_PHU);

        let cao_ds = (ui.available_height() - CAO_LOC).max(40.0);
        let dong = self.dong_hien();
        let mut bam_xem = None;
        let mut doi_tick = None;
        let cuon = std::mem::take(&mut self.cuon_ds);
        ui.allocate_ui(egui::vec2(ui.available_width(), cao_ds), |ui| {
            if dong.is_empty() {
                ui.add_space(22.0);
                let chu = if let Some((x, t)) = self.tien_do_quet() {
                    if t == 0 { "Đang tìm PDF và file Excel…".to_owned() } else { format!("Đang kiểm tra {x}/{t} PDF…") }
                } else if let Some(l) = &self.loi_mo {
                    l.clone()
                } else if self.kq.as_ref().is_some_and(|k| k.ho_so.is_empty()) {
                    "Chưa có hồ sơ nào — kiểm tra file Excel biên mục".to_owned()
                } else {
                    "Không có hồ sơ nào khớp bộ lọc.".to_owned()
                };
                ui.vertical_centered(|ui| ui.add(egui::Label::new(RichText::new(chu).color(kieu::CHU_PHU)).wrap()));
                return;
            }
            let mut sa = egui::ScrollArea::vertical().id_salt("dg_ds").auto_shrink([false, false]);
            if cuon {
                if let Some(k) = dong.iter().position(|x| Some(*x) == self.xem) {
                    sa = sa.vertical_scroll_offset((k as f32 * CAO_DONG - (cao_ds - CAO_DONG) / 2.0).max(0.0));
                }
            }
            sa.show_rows(ui, CAO_DONG, dong.len(), |ui, kg| {
                for k in kg {
                    let muc = dong[k];
                    let (t, x) = self.ve_dong_ho_so(ui, muc, khoa);
                    if t {
                        doi_tick = Some(muc);
                    }
                    if x {
                        bam_xem = Some(muc);
                    }
                }
            });
        });
        if let Some(x) = bam_xem {
            self.xem = Some(x);
        }
        if let Some(Xem::HoSo(i)) = doi_tick {
            if let Some(m) = self.kq.as_ref().and_then(|k| k.ho_so.get(i)).map(|h| h.ma.clone()) {
                if !self.bo_chon.remove(&m) {
                    self.bo_chon.insert(m);
                }
            }
        }
        self.khoi_loc(ui);
    }

    /// Một dòng danh sách; trả (bấm ô tick, bấm dòng).
    fn ve_dong_ho_so(&self, ui: &mut egui::Ui, muc: Xem, khoa: bool) -> (bool, bool) {
        let (r_ngoai, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), CAO_DONG), Sense::hover());
        let r = r_ngoai.shrink2(egui::vec2(8.0, 2.0));
        let Some(kq) = &self.kq else { return (false, false) };
        let (ma, phu, muc_do, so, du, chon, ket_qua) = match muc {
            Xem::HoSo(i) => {
                let h = &kq.ho_so[i];
                let phu = if h.tieu_de.is_empty() { "(chưa có tiêu đề)".to_owned() } else { h.tieu_de.clone() };
                (h.ma.clone(), phu, h.muc_do(), format!("{} VB", h.van_ban.len()), self.du_dieu_kien(h), self.duoc_chon(h), self.ket_qua_cua(&h.ma).map(|r| r.is_ok()))
            }
            Xem::ChuaGhep => ("Chưa ghép được".to_owned(), format!("{} file PDF · {} lỗi chung", kq.le.len(), kq.loi_chung.len()), MucDo::Loi, String::new(), false, false, None),
        };
        let ph_dong = ui.interact(r, ui.scope_id().with(("dg_dong", &ma)), Sense::click());
        ph_dong.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Xem {ma}")));
        let o_tick = Rect::from_min_size(egui::pos2(r.left() + 4.0, r.top()), egui::vec2(26.0, r.height()));
        let co_tick = matches!(muc, Xem::HoSo(_));
        let ph_tick = ui.interact(o_tick, ui.scope_id().with(("dg_tick", &ma)), if co_tick && du && !khoa { Sense::click() } else { Sense::hover() });
        if co_tick {
            ph_tick.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, du && !khoa, chon, format!("Đóng gói {ma}")));
        }
        let dang_xem = self.xem == Some(muc);
        if dang_xem {
            ui.painter().rect_filled(r, 8.0, kieu::NEN_DONG_CHON);
        } else if ph_dong.hovered() || ph_tick.hovered() {
            ui.painter().rect_filled(r, 8.0, kieu::NEN_DONG_RE);
        }
        if co_tick {
            kieu::o_tick(ui, o_tick, chon, !du || khoa);
            if !du {
                ph_tick.clone().on_hover_text(if muc_do == MucDo::Loi { "Hồ sơ có lỗi — sửa rồi bấm Kiểm tra lại" } else { "Bật \"Đóng cả hồ sơ có cảnh báo\" ở cột phải để chọn" });
            }
        }
        let x_chu = r.left() + 38.0;
        // Chấm trạng thái / kết quả đóng gói
        let tam = egui::pos2(r.right() - 12.0, r.top() + 17.0);
        match ket_qua {
            Some(true) => icon_svg::ve(ui, Rect::from_center_size(tam, egui::vec2(13.0, 13.0)), "tt_xong", None),
            Some(false) => {
                ui.painter().circle_filled(tam, 6.0, kieu::DO);
                ui.painter().text(tam, egui::Align2::CENTER_CENTER, "!", font(9.0, true), Color32::WHITE);
            }
            None => {
                ui.painter().circle_filled(tam, 4.5, mau_muc(muc_do));
            }
        }
        let g_so = ui.painter().layout_no_wrap(so, font(12.0, false), kieu::CHU_PHU);
        let rong_so = g_so.size().x;
        ui.painter().galley(egui::pos2(r.right() - 12.0 - rong_so, r.bottom() - 17.0 - g_so.size().y / 2.0), g_so, kieu::CHU_PHU);
        let rong_chu = (r.right() - 26.0 - x_chu).max(20.0);
        let g = crate::app::trang_chu::cat(ui.painter(), &ma, font(13.5, true), if muc == Xem::ChuaGhep { kieu::DO } else { kieu::CHU }, rong_chu, false);
        ui.painter().galley(egui::pos2(x_chu, r.top() + 17.0 - g.size().y / 2.0), g, Color32::PLACEHOLDER);
        let g = crate::app::trang_chu::cat(ui.painter(), &phu, font(12.0, false), kieu::CHU_PHU, (rong_chu - rong_so - 8.0).max(20.0), false);
        ui.painter().galley(egui::pos2(x_chu, r.bottom() - 17.0 - g.size().y / 2.0), g, Color32::PLACEHOLDER);
        let bam_tick = ph_tick.clicked() && co_tick && du && !khoa;
        let bam_dong = ph_dong.on_hover_text(phu).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() && !ph_tick.hovered();
        (bam_tick, bam_dong)
    }

    /// Khối lọc: ba nút chọn một theo mức (Đạt / Cảnh báo / Lỗi).
    fn khoi_loc(&mut self, ui: &mut egui::Ui) {
        let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), CAO_LOC), Sense::hover());
        ui.painter().hline(r.x_range(), r.top() + 0.5, Stroke::new(1.0, kieu::VIEN_KHUNG));
        ui.painter().text(egui::pos2(r.left() + 16.0, r.top() + 22.0), egui::Align2::LEFT_CENTER, "Lọc theo kết quả kiểm tra", font(13.5, true), kieu::CHU);
        if self.loc.is_some() {
            let g = ui.painter().layout_no_wrap("↺ Bỏ lọc".to_owned(), font(12.5, false), kieu::XANH);
            let o = egui::Align2::RIGHT_CENTER.anchor_size(egui::pos2(r.right() - 16.0, r.top() + 22.0), g.size());
            let ph = ui.interact(o.expand(4.0), ui.scope_id().with("dg_bo_loc"), Sense::click());
            ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Bỏ lọc"));
            ui.painter().galley(o.min, g, kieu::XANH);
            if ph.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                self.loc = None;
            }
        }
        let muc = [(Loc::Dat, MucDo::Dat), (Loc::CanhBao, MucDo::CanhBao), (Loc::Loi, MucDo::Loi)];
        let rong = (r.width() - 32.0 - 12.0) / 3.0;
        for (k, (loc, m)) in muc.into_iter().enumerate() {
            let o = Rect::from_min_size(egui::pos2(r.left() + 16.0 + k as f32 * (rong + 6.0), r.top() + 44.0), egui::vec2(rong, 30.0));
            let bat = self.loc == Some(loc);
            let ph = ui.interact(o, ui.scope_id().with(("dg_loc", k)), Sense::click());
            ph.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, bat, format!("Lọc {}", ten_muc(m))));
            let (nen, vien) = if bat { (kieu::XANH_NHAT, kieu::XANH) } else { (Color32::WHITE, if ph.hovered() { kieu::CHU_MO } else { kieu::VIEN }) };
            ui.painter().rect(o, 15.0, nen, Stroke::new(1.0, vien), StrokeKind::Inside);
            ui.painter().circle_filled(egui::pos2(o.left() + 14.0, o.center().y), 4.0, mau_muc(m));
            let so = self.dem_muc(m) + if m == MucDo::Loi { usize::from(self.kq.as_ref().is_some_and(|k| !k.le.is_empty() || !k.loi_chung.is_empty())) } else { 0 };
            let g_so = ui.painter().layout_no_wrap(so.to_string(), font(12.0, false), kieu::CHU_PHU);
            let g = crate::app::trang_chu::cat(ui.painter(), ten_muc(m), font(12.5, bat), kieu::CHU, (o.width() - 30.0 - g_so.size().x - 8.0).max(10.0), false);
            ui.painter().galley(egui::pos2(o.left() + 24.0, o.center().y - g.size().y / 2.0), g, Color32::PLACEHOLDER);
            ui.painter().galley(egui::pos2(o.right() - 10.0 - g_so.size().x, o.center().y - g_so.size().y / 2.0), g_so, Color32::PLACEHOLDER);
            if ph.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                self.loc = if bat { None } else { Some(loc) };
            }
        }
    }

    // ------------------------------------------------------------ Hàng đầu vào

    fn hang_dau_vao(&mut self, ui: &mut egui::Ui) {
        let khoa = self.dang_chay();
        let kich = ui.available_size();
        ui.allocate_ui_with_layout(kich, egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            let chat = kich.x < 760.0;
            if !chat {
                ui.label(RichText::new("Đầu vào").font(font(13.5, true)).color(kieu::CHU));
            }
            let rong_ra = if chat { 150.0 } else { RONG_O_GHI_RA };
            let w_ghi = ui.painter().layout_no_wrap("Ghi ra".to_owned(), font(13.5, true), kieu::CHU).size().x;
            let con = kieu::rong_nut(ui, !chat, "Mở thư mục") + kieu::rong_nut(ui, !chat, "Kiểm tra lại") + w_ghi + rong_ra + kieu::rong_nut(ui, false, "Đổi…") + 5.0 * 10.0 + 8.0;
            let rong_o = (ui.available_width() - con).max(60.0);
            let (ro, _) = ui.allocate_exact_size(egui::vec2(rong_o, 34.0), Sense::hover());
            ui.painter().rect(ro, 6.0, Color32::WHITE, Stroke::new(1.0, kieu::VIEN), StrokeKind::Inside);
            let dem = self.kq.as_ref().map(|k| {
                let pdf: usize = k.ho_so.iter().map(|h| h.van_ban.len()).sum::<usize>() + k.le.len();
                format!("{pdf} PDF · {} Excel", k.so_excel)
            });
            let g_dem = dem.map(|d| ui.painter().layout_no_wrap(d, font(12.0, false), kieu::CHU_PHU));
            let w_dem = g_dem.as_ref().filter(|_| ro.width() > 280.0).map_or(0.0, |g| g.size().x);
            let le_x = 28.0;
            if let Some(g) = g_dem.filter(|_| w_dem > 0.0) {
                ui.painter().galley(egui::pos2(ro.right() - le_x - w_dem, ro.center().y - g.size().y / 2.0), g, kieu::CHU_PHU);
            }
            let duong = self.goc.as_deref().map(hien_duong_dan).unwrap_or_default();
            let g = crate::app::trang_chu::cat(ui.painter(), &duong, font(13.5, false), kieu::CHU, (ro.width() - 18.0 - le_x - 8.0 - w_dem).max(20.0), true);
            ui.painter().galley(egui::pos2(ro.left() + 9.0, ro.center().y - g.size().y / 2.0), g, Color32::PLACEHOLDER);
            ui.interact(ro, ui.scope_id().with("dg_o_vao"), Sense::hover()).on_hover_text(&duong);
            if !khoa && crate::giao_dien::widget::nut_xoa_trong_o(ui, ro, "Đóng thư mục đang mở") {
                self.dong();
                ui.ctx().request_repaint();
                return;
            }
            if kieu::nut(ui, (!chat).then_some("thu_muc"), "Mở thư mục", KieuNut::Thuong, !khoa).clicked() {
                self.chon_thu_muc();
            }
            if kieu::nut(ui, (!chat).then_some("lam_moi"), "Kiểm tra lại", KieuNut::Thuong, !khoa).on_hover_text("Đọc lại PDF + Excel sau khi sửa").clicked() {
                self.quet_lai();
            }
            ui.add_space(4.0);
            ui.label(RichText::new("Ghi ra").font(font(13.5, true)).color(kieu::CHU));
            let (rr, _) = ui.allocate_exact_size(egui::vec2(rong_ra, 34.0), Sense::hover());
            ui.painter().rect(rr, 6.0, Color32::WHITE, Stroke::new(1.0, kieu::VIEN), StrokeKind::Inside);
            let ra = self.thu_muc_ra().map(|p| hien_duong_dan(&p)).unwrap_or_else(|| "—".into());
            let le_ra = if self.thu_muc_ra_rieng.is_some() { 28.0 } else { 8.0 };
            let g = crate::app::trang_chu::cat(ui.painter(), &ra, font(13.0, false), kieu::CHU_VUA, (rr.width() - 9.0 - le_ra).max(20.0), true);
            ui.painter().galley(egui::pos2(rr.left() + 9.0, rr.center().y - g.size().y / 2.0), g, Color32::PLACEHOLDER);
            let goi_y = if self.thu_muc_ra_rieng.is_some() { format!("{ra}\nBấm ⓧ để về mặc định <nguồn>_SIP") } else { format!("{ra}\n(mặc định: <nguồn>_SIP cạnh thư mục nguồn)") };
            ui.interact(rr, ui.scope_id().with("dg_o_ra"), Sense::hover()).on_hover_text(goi_y);
            if self.thu_muc_ra_rieng.is_some() && !khoa && crate::giao_dien::widget::nut_xoa_trong_o(ui, rr, "Về thư mục ghi mặc định") {
                self.thu_muc_ra_rieng = None;
            }
            if kieu::nut(ui, None, "Đổi…", KieuNut::Thuong, !khoa).on_hover_text("Chọn thư mục ghi gói SIP").clicked() {
                let mut hop = rfd::FileDialog::new().set_title("Chọn thư mục ghi gói SIP");
                if let Some(p) = self.thu_muc_ra().and_then(|p| p.parent().map(std::path::Path::to_path_buf)) {
                    hop = hop.set_directory(p);
                }
                if let Some(p) = hop.pick_folder() {
                    match &self.goc {
                        Some(g) if crate::chung::duong_dan::nam_trong(&p, g) => self.bao("Thư mục ghi không được nằm trong thư mục nguồn"),
                        _ => self.thu_muc_ra_rieng = Some(p),
                    }
                }
            }
        });
    }

    // ------------------------------------------------------------ Giữa

    fn ve_giua(&mut self, ui: &mut egui::Ui) {
        let r = ui.max_rect();
        let trong = r.shrink2(egui::vec2(20.0, 16.0));
        match self.xem {
            None => {
                let chu = if let Some((x, t)) = self.tien_do_quet() {
                    if t == 0 { "Đang tìm PDF và file Excel biên mục…".to_owned() } else { format!("Đang kiểm tra {x}/{t} file PDF…") }
                } else if let Some(l) = &self.loi_mo {
                    l.clone()
                } else {
                    "Chọn một hồ sơ ở danh sách bên trái.".to_owned()
                };
                ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, chu, font(13.5, false), kieu::CHU_PHU);
            }
            Some(Xem::ChuaGhep) => kieu::vung(ui, trong, |ui| self.ve_chua_ghep(ui)),
            Some(Xem::HoSo(i)) => {
                // Mượn tạm kết quả quét (ve_ho_so không đọc self.kq) để khỏi chép cả hồ sơ mỗi khung hình
                let Some(kq) = self.kq.take() else {
                    self.xem = None;
                    return;
                };
                match kq.ho_so.get(i) {
                    Some(hs) => kieu::vung(ui, trong, |ui| self.ve_ho_so(ui, hs)),
                    None => self.xem = None,
                }
                self.kq = Some(kq);
            }
        }
    }

    fn ve_chua_ghep(&mut self, ui: &mut egui::Ui) {
        let Some(kq) = &self.kq else { return };
        ui.spacing_mut().item_spacing.y = 10.0;
        ui.label(RichText::new("Chưa ghép được vào hồ sơ").font(font(17.0, true)).color(kieu::CHU));
        ui.label(RichText::new("Các file / lỗi dưới đây không thuộc gói nào và sẽ không được đóng. Sửa tên file hoặc file Excel biên mục rồi bấm Kiểm tra lại.").font(font(12.5, false)).color(kieu::CHU_PHU));
        egui::ScrollArea::vertical().id_salt("dg_chua_ghep").auto_shrink([false, false]).show(ui, |ui| {
            if !kq.loi_chung.is_empty() {
                kieu::hop_bao(ui, true, &kq.loi_chung);
                ui.add_space(6.0);
            }
            for v in &kq.le {
                egui::Frame::new().stroke(Stroke::new(1.0, kieu::VIEN_NHAT)).corner_radius(8).inner_margin(egui::Margin::symmetric(12, 8)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.label(RichText::new(v.ten_file()).font(font(13.5, true)).color(kieu::CHU));
                    ui.label(RichText::new(v.pdf.parent().map(hien_duong_dan).unwrap_or_default()).font(font(12.0, false)).color(kieu::CHU_PHU));
                    for l in &v.loi {
                        ui.label(RichText::new(l).font(font(12.5, false)).color(kieu::DO));
                    }
                });
                ui.add_space(4.0);
            }
        });
    }

    fn ve_ho_so(&mut self, ui: &mut egui::Ui, hs: &HoSo) {
        ui.spacing_mut().item_spacing.y = 8.0;
        let muc = hs.muc_do();
        // Dòng 1: mã hồ sơ + nhãn mức + kết quả đóng gói
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            ui.label(RichText::new(&hs.ma).font(font(18.0, true)).color(kieu::CHU));
            let (nen, chu) = match muc {
                MucDo::Dat => (Color32::from_rgb(0xE9, 0xF5, 0xE7), kieu::XANH_LA),
                MucDo::CanhBao => (kieu::VANG_NEN, kieu::CAM_CHU),
                MucDo::Loi => (kieu::DO_NEN, kieu::DO),
            };
            egui::Frame::new().fill(nen).corner_radius(10).inner_margin(egui::Margin::symmetric(9, 2)).show(ui, |ui| {
                ui.label(RichText::new(ten_muc(muc)).font(font(12.0, true)).color(chu));
            });
            match self.ket_qua_cua(&hs.ma) {
                Some(Ok(k)) => {
                    let ten = k.zip.file_name().map_or_else(String::new, |s| s.to_string_lossy().into_owned());
                    let zip = k.zip.clone();
                    if kieu::link(ui, &format!("✓ Đã đóng: {ten}"), kieu::XANH_LA).on_hover_text(format!("{}\nSHA-256: {}\nBấm để mở thư mục chứa gói", hien_duong_dan(&k.zip), k.sha256)).clicked() {
                        if let Some(p) = zip.parent() {
                            crate::giao_dien::chon_thu_muc::mo_bang_he_dieu_hanh(p);
                        }
                    }
                }
                Some(Err(e)) => {
                    ui.label(RichText::new(format!("Lỗi khi ghi gói: {e}")).font(font(12.5, false)).color(kieu::DO));
                }
                None => {}
            }
        });
        ui.add(egui::Label::new(RichText::new(if hs.tieu_de.is_empty() { "(chưa có tiêu đề)" } else { &hs.tieu_de }).font(font(14.0, false)).color(kieu::CHU_VUA)).wrap());
        let kich: u64 = hs.van_ban.iter().map(VanBan::kich_thuoc).sum();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let excel = hs.excel.file_name().map_or_else(String::new, |s| s.to_string_lossy().into_owned());
            ui.label(RichText::new(format!("{} văn bản · {} trang · {} · Excel:", hs.van_ban.len(), hs.so_trang(), dung_luong(kich))).font(font(12.5, false)).color(kieu::CHU_PHU));
            if kieu::link(ui, &excel, kieu::XANH).on_hover_text(format!("{}\nBấm để mở file", hien_duong_dan(&hs.excel))).clicked() {
                crate::giao_dien::chon_thu_muc::mo_bang_he_dieu_hanh(&hs.excel);
            }
        });
        if !hs.loi.is_empty() {
            kieu::hop_bao(ui, true, &hs.loi);
        }
        if !hs.canh_bao.is_empty() {
            kieu::hop_bao(ui, false, &hs.canh_bao);
        }
        // Tab
        let (rt, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 36.0), Sense::hover());
        ui.painter().hline(rt.x_range(), rt.bottom() - 0.5, Stroke::new(1.0, kieu::VIEN_KHUNG));
        let mut x = rt.left();
        for (t, ten) in [(TabGiua::VanBan, format!("Văn bản ({})", hs.van_ban.len())), (TabGiua::SieuDuLieu, "Siêu dữ liệu hồ sơ".to_owned())] {
            let dang = self.tab == t;
            let g = ui.painter().layout_no_wrap(ten.clone(), font(13.5, dang), if dang { kieu::CHU } else { kieu::CHU_VUA });
            let o = Rect::from_min_size(egui::pos2(x, rt.top()), egui::vec2(g.size().x + 24.0, rt.height()));
            let ph = ui.interact(o, ui.scope_id().with(("dg_tab", &ten)), Sense::click());
            ph.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, dang, &ten));
            if dang {
                ui.painter().rect_filled(Rect::from_min_max(egui::pos2(o.left(), o.bottom() - 3.0), o.max), 0.0, kieu::XANH);
            } else if ph.hovered() {
                ui.painter().rect_filled(Rect::from_min_max(egui::pos2(o.left(), o.bottom() - 3.0), o.max), 0.0, kieu::VIEN);
            }
            ui.painter().galley(egui::pos2(o.left() + 12.0, o.center().y - g.size().y / 2.0), g, Color32::PLACEHOLDER);
            if ph.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                self.tab = t;
            }
            x = o.right() + 4.0;
        }
        match self.tab {
            TabGiua::VanBan => bang_van_ban(ui, &hs.van_ban),
            TabGiua::SieuDuLieu => bang_sieu_du_lieu(ui, self.cd.loai.truong(), &hs.dong.gia_tri, "dg_sdl_hs"),
        }
    }

    // ------------------------------------------------------------ Cột phải

    fn cot_phai(&mut self, ui: &mut egui::Ui) {
        let khoa = self.dang_chay();
        kieu::the(ui, "Loại gói", |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            let mut doi = None;
            for l in [LoaiGoi::HoSo, LoaiGoi::TaiLieuRoiLe] {
                if kieu::chon_mot(ui, self.cd.loai == l, l.ten(), khoa).clicked() && self.cd.loai != l {
                    doi = Some(l);
                }
            }
            if let Some(l) = doi {
                self.cd.loai = l;
                self.bo_chon.clear();
                self.quet_lai();
            }
            let goi_y = match self.cd.loai {
                LoaiGoi::HoSo => "Mỗi dòng sheet \"Hồ sơ\" là một gói; văn bản thuộc hồ sơ theo tiền tố mã.",
                LoaiGoi::TaiLieuRoiLe => "Mỗi dòng sheet \"Tài liệu rời lẻ\" là một gói (5 trường, có Nguồn gốc).",
            };
            ui.add(egui::Label::new(RichText::new(goi_y).font(font(12.0, false)).color(kieu::CHU_PHU)).wrap());
        });
        kieu::the(ui, "Thông tin đóng gói", |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            ui.add_enabled_ui(!khoa, |ui| {
                nhan(ui, "Mã phông", true);
                let thieu = self.cd.ma_phong.trim().is_empty();
                let o = ui.add(kieu::o_nhap(&mut self.cd.ma_phong).desired_width(f32::INFINITY).hint_text("vd P_KHCN"));
                if thieu {
                    ui.painter().rect_stroke(o.rect, 6.0, Stroke::new(1.0, kieu::CAM), StrokeKind::Inside);
                }
                o.on_hover_text("Mã phông lưu trữ — ghi vào agent/note IDENTIFICATIONCODE ở cả hai METS");
                ui.add_space(4.0);
                nhan(ui, "Người đóng gói", true);
                ui.add(kieu::o_nhap(&mut self.cd.nguoi_dong_goi).desired_width(f32::INFINITY)).on_hover_text("Tài khoản / tên người đóng gói — ghi vào agent của METS rep1");
                ui.add_space(4.0);
                nhan(ui, "Tên file ZIP", false);
                egui::ComboBox::from_id_salt("dg_ten_zip")
                    .width(ui.available_width() - 4.0)
                    .selected_text(self.cd.cach_dat_ten.ten())
                    .show_ui(ui, |ui| {
                        for c in CachDatTen::TAT_CA {
                            ui.selectable_value(&mut self.cd.cach_dat_ten, c, c.ten());
                        }
                    })
                    .response
                    .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, "Tên file ZIP"));
            });
        });
        kieu::the(ui, "Kiểm tra", |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            let mut c = self.cd.dong_ca_canh_bao;
            if kieu::tick_chu(ui, &mut c, "Đóng cả hồ sơ có cảnh báo", khoa).on_hover_text("Cảnh báo: chưa ký số, không khai báo PDF/A, thiếu lớp chữ OCR, lệch số trang / tổng số tài liệu… Hồ sơ có lỗi luôn bị bỏ qua.").changed() {
                self.cd.dong_ca_canh_bao = c;
            }
            for m in [MucDo::Dat, MucDo::CanhBao, MucDo::Loi] {
                ui.horizontal(|ui| {
                    let (o, _) = ui.allocate_exact_size(egui::vec2(14.0, 18.0), Sense::hover());
                    ui.painter().circle_filled(o.center(), 4.0, mau_muc(m));
                    ui.label(RichText::new(format!("{}: {} hồ sơ", ten_muc(m), self.dem_muc(m))).font(font(13.0, false)).color(kieu::CHU_VUA));
                });
            }
            let ds = self.ho_so_se_dong();
            let vb: usize = ds.iter().map(|h| h.van_ban.len()).sum();
            let kich: u64 = ds.iter().flat_map(|h| &h.van_ban).map(VanBan::kich_thuoc).sum();
            ui.label(RichText::new(format!("Sẽ đóng {} gói · {vb} văn bản · {}", ds.len(), dung_luong(kich))).font(font(13.0, true)).color(kieu::CHU));
        });
        kieu::the(ui, "File Excel biên mục", |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            let chu = format!(
                "Sheet \"{}\" + \"Văn bản\", dòng 1 là tên cột (khớp gần đúng, không phân biệt dấu). Mã nhập \"01\" hoặc \"01: Vĩnh viễn\"; ngày DD/MM/YYYY. Tên file PDF = Mã định danh văn bản.",
                self.cd.loai.ten_sheet()
            );
            ui.add(egui::Label::new(RichText::new(chu).font(font(12.0, false)).color(kieu::CHU_PHU)).wrap());
            if kieu::link(ui, "Tải file Excel mẫu", kieu::XANH).clicked() {
                self.luu_excel_mau();
            }
            if kieu::link(ui, "Hướng dẫn đóng gói SIP", kieu::XANH).clicked() {
                self.mo_huong_dan = true;
            }
        });
    }

    // ------------------------------------------------------------ Thanh đáy

    fn thanh_duoi(&mut self, ui: &mut egui::Ui, rong_phai: f32) {
        let o = ui.max_rect();
        let r_phai = Rect::from_min_max(egui::pos2(o.right() - rong_phai, o.top()), o.max);
        let r_trai = Rect::from_min_max(egui::pos2(o.left() + 16.0, o.top()), egui::pos2(r_phai.left() - 12.0, o.bottom()));
        let ly_do = self.ly_do_tat();
        let dang_goi = self.dang_goi();
        // Trái: tiến độ hoặc kết quả
        kieu::vung(ui, r_trai, |ui| {
            ui.allocate_ui_with_layout(r_trai.size(), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                if let Some((xong, tong, doc, tong_b, dang)) = self.tien_do_goi() {
                    let ti_le = if tong_b > 0 { (doc as f32 / tong_b as f32).clamp(0.0, 1.0) } else { xong as f32 / tong.max(1) as f32 };
                    let rong = (ui.available_width() * 0.35).clamp(120.0, 260.0);
                    let (rb, _) = ui.allocate_exact_size(egui::vec2(rong, 8.0), Sense::hover());
                    ui.painter().rect_filled(rb, 4.0, kieu::VIEN_NHAT);
                    ui.painter().rect_filled(Rect::from_min_size(rb.min, egui::vec2(rb.width() * ti_le, rb.height())), 4.0, kieu::XANH);
                    let chu = format!("Đang đóng {}/{tong} · {dang} · {}%", (xong + 1).min(tong), (ti_le * 100.0).round() as u32);
                    ui.add(egui::Label::new(RichText::new(chu).font(font(13.0, false)).color(kieu::CHU_VUA)).truncate());
                } else if let Some((x, t)) = self.tien_do_quet() {
                    ui.add(egui::Spinner::new().size(14.0).color(kieu::XANH));
                    let chu = if t == 0 { "Đang tìm PDF và file Excel…".to_owned() } else { format!("Đang kiểm tra {x}/{t} file PDF…") };
                    ui.label(RichText::new(chu).font(font(13.0, false)).color(kieu::CHU_VUA));
                } else if !self.da_goi.is_empty() || !self.loi_goi.is_empty() {
                    let mut chu = format!("Đã đóng {} gói", self.da_goi.len());
                    if !self.loi_goi.is_empty() {
                        chu.push_str(&format!(" · {} lỗi", self.loi_goi.len()));
                    }
                    ui.label(RichText::new(chu).font(font(13.0, true)).color(if self.loi_goi.is_empty() { kieu::XANH_LA } else { kieu::DO }));
                    if let Some(ra) = self.thu_muc_ra() {
                        if kieu::nut(ui, Some("mo_dich"), "Mở thư mục kết quả", KieuNut::Thuong, true).clicked() {
                            crate::giao_dien::chon_thu_muc::mo_bang_he_dieu_hanh(&ra);
                        }
                    }
                    if let Some(bc) = self.bao_cao.clone() {
                        if kieu::nut(ui, Some("bang_tinh"), "Báo cáo", KieuNut::Thuong, true).on_hover_text(hien_duong_dan(&bc)).clicked() {
                            crate::giao_dien::chon_thu_muc::mo_bang_he_dieu_hanh(&bc);
                        }
                    }
                } else if let Some(l) = &ly_do {
                    ui.add(egui::Label::new(RichText::new(l).font(font(13.0, false)).color(kieu::CHU_PHU)).truncate());
                } else if let Some(ra) = self.thu_muc_ra() {
                    ui.add(egui::Label::new(RichText::new(format!("Ghi vào {}", hien_duong_dan(&ra))).font(font(13.0, false)).color(kieu::CHU_PHU)).truncate());
                }
            });
        });
        // Phải: nút chính
        let rong_nut = rong_phai - 40.0;
        kieu::vung(ui, Rect::from_center_size(r_phai.center(), egui::vec2(rong_nut, 34.0)), |ui| {
            if self.dang_chay() {
                let chu = if dang_goi { "Dừng đóng gói" } else { "Dừng kiểm tra" };
                if kieu::nut_cao_chinh(ui, chu, true, rong_nut, true).clicked() {
                    self.dung();
                }
                return;
            }
            let n = self.ho_so_se_dong().len();
            let r = kieu::nut_cao_chinh(ui, &format!("Đóng gói SIP ({n})"), ly_do.is_none(), rong_nut, false);
            let r = match &ly_do {
                Some(l) => r.on_disabled_hover_text(l),
                None => r,
            };
            if r.clicked() {
                self.bat_dau_goi();
            }
        });
    }
}

fn nhan(ui: &mut egui::Ui, chu: &str, bat_buoc: bool) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        ui.label(RichText::new(chu).font(font(13.0, true)).color(kieu::CHU_VUA));
        if bat_buoc {
            ui.label(RichText::new("*").font(font(13.0, true)).color(kieu::DO));
        }
    });
}

/// Bảng văn bản: STT | Tên file | Trang | PDF/A | Ký số | Kết quả.
fn bang_van_ban(ui: &mut egui::Ui, ds: &[VanBan]) {
    let r0 = ui.available_rect_before_wrap();
    let w = r0.width();
    // x bắt đầu từng cột
    let c_ten = 40.0;
    let c_kq = (w * 0.56).max(c_ten + 140.0);
    let c_ky = c_kq - 56.0;
    let c_pdfa = c_ky - 54.0;
    let c_trang = c_pdfa - 66.0;
    let (rh, _) = ui.allocate_exact_size(egui::vec2(w, 30.0), Sense::hover());
    ui.painter().rect_filled(rh, 6.0, kieu::NEN_DS_TIEU_DE);
    for (x, t) in [(10.0, "#"), (c_ten, "Tên file"), (c_trang, "Trang"), (c_pdfa, "PDF/A"), (c_ky, "Ký số"), (c_kq, "Kết quả kiểm tra")] {
        ui.painter().text(egui::pos2(rh.left() + x, rh.center().y), egui::Align2::LEFT_CENTER, t, font(12.5, true), kieu::CHU_VUA);
    }
    egui::ScrollArea::vertical().id_salt("dg_bang_vb").auto_shrink([false, false]).show_rows(ui, CAO_DONG_VB, ds.len(), |ui, kg| {
        for i in kg {
            let v = &ds[i];
            let (r, ph) = ui.allocate_exact_size(egui::vec2(w, CAO_DONG_VB), Sense::click());
            if ph.hovered() {
                ui.painter().rect_filled(r, 6.0, kieu::NEN_DONG_RE);
            }
            ui.painter().hline(r.x_range(), r.bottom() - 0.5, Stroke::new(1.0, kieu::VIEN_NHAT));
            let y = r.center().y;
            let p = ui.painter();
            p.text(egui::pos2(r.left() + 10.0, y), egui::Align2::LEFT_CENTER, (i + 1).to_string(), font(12.5, false), kieu::CHU_PHU);
            let g = crate::app::trang_chu::cat(p, &v.ten_file(), font(13.0, false), kieu::CHU, c_trang - c_ten - 10.0, false);
            p.galley(egui::pos2(r.left() + c_ten, y - g.size().y / 2.0), g, Color32::PLACEHOLDER);
            let tt = v.thong_tin.as_ref();
            let trang_excel = v.dong.as_ref().map(|d| d.lay(TRUONG_VAN_BAN, "numberOfPage").to_string()).unwrap_or_default();
            let trang_pdf = tt.map_or("–".to_owned(), |t| t.so_trang.to_string());
            let lech = tt.is_some_and(|t| trang_excel.parse::<usize>().is_ok_and(|n| n != t.so_trang));
            let chu_trang = if lech { format!("{trang_pdf}/{trang_excel}") } else { trang_pdf };
            p.text(egui::pos2(r.left() + c_trang, y), egui::Align2::LEFT_CENTER, chu_trang, font(13.0, lech), if lech { kieu::CAM_CHU } else { kieu::CHU_VUA });
            let pdfa = tt.and_then(|t| t.pdf_a.clone()).unwrap_or_else(|| "–".into());
            p.text(egui::pos2(r.left() + c_pdfa, y), egui::Align2::LEFT_CENTER, pdfa, font(13.0, false), kieu::CHU_VUA);
            if tt.is_some_and(|t| t.da_ky) {
                icon_svg::ve(ui, Rect::from_center_size(egui::pos2(r.left() + c_ky + 8.0, y), egui::vec2(13.0, 13.0)), "tt_xong", None);
            } else {
                p.text(egui::pos2(r.left() + c_ky, y), egui::Align2::LEFT_CENTER, "–", font(13.0, false), kieu::CHU_MO);
            }
            let muc = v.muc_do();
            ui.painter().circle_filled(egui::pos2(r.left() + c_kq + 4.0, y), 4.0, mau_muc(muc));
            let (chu, mau) = match muc {
                MucDo::Dat => ("Đạt".to_owned(), kieu::XANH_LA),
                MucDo::CanhBao => (v.canh_bao.join(" · "), kieu::CAM_CHU),
                MucDo::Loi => (v.loi.join(" · "), kieu::DO),
            };
            let g = crate::app::trang_chu::cat(ui.painter(), &chu, font(12.5, false), mau, (w - c_kq - 20.0).max(20.0), false);
            ui.painter().galley(egui::pos2(r.left() + c_kq + 14.0, y - g.size().y / 2.0), g, Color32::PLACEHOLDER);
            let mut goi_y = hien_duong_dan(&v.pdf);
            for l in &v.loi {
                goi_y.push_str(&format!("\n✗ {l}"));
            }
            for c in &v.canh_bao {
                goi_y.push_str(&format!("\n⚠ {c}"));
            }
            goi_y.push_str("\n(Bấm đúp để mở file)");
            if ph.on_hover_text(goi_y).double_clicked() {
                crate::giao_dien::chon_thu_muc::mo_bang_he_dieu_hanh(&v.pdf);
            }
        }
    });
}

/// Bảng hai cột "Trường | Giá trị" (mã kèm tên trong bảng mã).
fn bang_sieu_du_lieu(ui: &mut egui::Ui, truong: &[chuan::Truong], gia_tri: &[String], id: &str) {
    egui::ScrollArea::vertical().id_salt(id).auto_shrink([false, false]).show(ui, |ui| {
        let w = ui.available_width();
        let rong_ten = (w * 0.38).clamp(140.0, 300.0);
        for (i, t) in truong.iter().enumerate() {
            let v = gia_tri.get(i).map_or("", |s| s.as_str());
            let hien = match t.nhom_ma {
                Some(n) if !v.is_empty() => v
                    .split(',')
                    .map(str::trim)
                    .map(|m| chuan::ma_cua(n).find(|(ma, _)| *ma == m).map_or_else(|| m.to_owned(), |(ma, ten)| format!("{ma} · {ten}")))
                    .collect::<Vec<_>>()
                    .join(", "),
                _ => v.to_owned(),
            };
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                ui.allocate_ui(egui::vec2(rong_ten, 20.0), |ui| {
                    ui.set_width(rong_ten);
                    let mut chu = RichText::new(t.ten).font(font(12.5, false)).color(kieu::CHU_PHU);
                    if t.bat_buoc() {
                        chu = chu.strong();
                    }
                    ui.add(egui::Label::new(chu).wrap()).on_hover_text(t.khoa);
                });
                let rt = if hien.is_empty() { RichText::new("—").color(kieu::CHU_MO) } else { RichText::new(hien).color(kieu::CHU) };
                ui.add(egui::Label::new(rt.font(font(13.0, false))).wrap());
            });
            let y = ui.cursor().top() + 3.0;
            ui.painter().hline(egui::Rangef::new(ui.max_rect().left(), ui.max_rect().left() + w), y, Stroke::new(1.0, kieu::VIEN_NHAT));
            ui.add_space(8.0);
        }
    });
}
