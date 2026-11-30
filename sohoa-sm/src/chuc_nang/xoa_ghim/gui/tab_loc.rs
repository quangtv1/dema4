//! Tab lọc (Tất cả · Trắng · Nghi trắng · Nghi xoay) và tiêu đề khung lưới: cỡ ảnh − +.

use eframe::egui::{self, Color32, Rect, Sense, Stroke, StrokeKind};

use super::loc_trang::BoLoc;
use super::luoi_trang::{CO_ANH_MAX, CO_ANH_MIN};
use super::thiet_ke as tk;
use super::viec_luoi::ViecLuoi;
use super::widget::{font, font_dam};
use super::ManXoaGhim;
use crate::giao_dien::chu_de::{CHU, CHU_PHU, NEN_TAB_CHON, VIEN_TAB_CHON};
use crate::giao_dien::dinh_dang::so_nguyen;

/// Nút − + cỡ ảnh (`.ibtn.sm`).
const NEN_NUT_SM: Color32 = Color32::from_rgb(0xF6, 0xF7, 0xF8);
const NEN_NUT_SM_HOVER: Color32 = Color32::from_rgb(0xE9, 0xEC, 0xEF);
const VIEN_NUT_SM: Color32 = Color32::from_rgb(0xC9, 0xCC, 0xD1);
/// Chữ mục menu tắt (`.dit:disabled`).
const MAU_MUC_TAT: Color32 = Color32::from_rgb(0xA3, 0xA8, 0xAE);

impl ManXoaGhim {
    /// Tab lọc rộng đúng `o` (bằng cột trang thu nhỏ): tên bộ lọc đang chọn + ▾; menu: Tất cả (x/y) · Trắng (n) · vạch ·
    /// Nghi trắng (N) · Nghi xoay (N) — Trắng mờ khi chưa có trang B, Nghi mờ khi chưa Scan hướng.
    pub(super) fn tab_loc_xg(&mut self, ui: &mut egui::Ui, o: Rect) {
        if self.ds.is_empty() {
            return;
        }
        let xy = format!("Tất cả ({}/{})", self.chon + 1, self.ds.len());
        let (n_trang, n_xoay) = self.loc_nhan.dem();
        let da_quet = self.loc_nhan.da_quet;
        let n_bo = self.loc_nhan.dem_bo();
        let loc = if self.loc_nhan.dang_luoi() { self.loc_nhan.loc } else { BoLoc::TatCa };
        let chu = match loc {
            BoLoc::TatCa => xy.clone(),
            BoLoc::Trang => format!("Trắng ({})", so_nguyen(n_bo)),
            BoLoc::NghiTrang => format!("Nghi trắng ({})", so_nguyen(n_trang)),
            BoLoc::NghiXoay => format!("Nghi xoay ({})", so_nguyen(n_xoay)),
        };
        // `.tabLocNut` rộng 150, cao hết phần trong của tiêu đề (trừ viền dưới 1 px)
        let o = o.with_max_y(o.bottom() - 1.0);
        let ph = ui.interact(o, ui.scope_id().with("xg_tab_loc"), Sense::click());
        ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, chu.clone()));
        // Như prototype: luôn nền xanh nhạt + gạch dưới trong 2 px, chữ đậm 12.5, đệm 0 8 0 10, caret 8 px
        let p = ui.painter();
        p.rect_filled(o, 0.0, NEN_TAB_CHON);
        p.rect_filled(Rect::from_min_max(egui::pos2(o.left(), o.bottom() - 2.0), o.max), 0.0, VIEN_TAB_CHON);
        let rong_chu = (o.width() - 10.0 - 8.0 - 8.0 - 6.0).max(0.0);
        let mut job = egui::text::LayoutJob::simple_singleline(chu.clone(), font_dam(tk::CHU_CO), CHU);
        job.wrap = egui::text::TextWrapping::truncate_at_width(rong_chu);
        let g = p.layout_job(job);
        p.galley(egui::pos2(o.left() + 10.0, o.center().y - g.size().y / 2.0), g, CHU);
        super::icon_svg::ve(ui, Rect::from_center_size(egui::pos2(o.right() - 8.0 - 4.0, o.center().y), egui::vec2(8.0, 8.0)), "caret", None);
        let mut chon_moi = None;
        egui::Popup::menu(&ph).style(super::widget::kieu_drop).show(|ui| {
            // Như prototype: cột ký hiệu 24 px #6b7280 (▤ · □? · ⟳?), mục đang chọn đậm xanh
            let muc = [
                (BoLoc::TatCa, "▤", xy.clone(), true, false, ""),
                (BoLoc::Trang, "□", format!("Trắng ({})", so_nguyen(n_bo)), n_bo > 0 || loc == BoLoc::Trang, false, "Chưa có trang nào gán Trắng (phím B)"),
                (BoLoc::NghiTrang, "□?", format!("Nghi trắng ({})", so_nguyen(n_trang)), da_quet, true, "Bấm Scan hướng để quét"),
                (BoLoc::NghiXoay, "⟳?", format!("Nghi xoay ({})", so_nguyen(n_xoay)), da_quet, false, "Bấm Scan hướng để quét"),
            ];
            for (l, ky_hieu, ten, bat, ngan, tip) in muc {
                if ngan {
                    super::widget::vach_drop(ui);
                }
                let r = muc_loc(ui, ky_hieu, &ten, loc == l, bat);
                if !bat {
                    r.on_disabled_hover_text(tip);
                } else if r.clicked() {
                    chon_moi = Some(l);
                    ui.close();
                }
            }
        });
        if let Some(l) = chon_moi {
            self.dat_loc(l);
        }
    }

    /// Tiêu đề khi ở bộ lọc Nghi: tab lọc · khoảng giãn · ("n trang đang chọn · ") "cỡ ảnh" · − +.
    pub(super) fn tieu_de_nghi(&mut self, ui: &mut egui::Ui, o: Rect) {
        let p = ui.painter();
        p.rect_filled(o, 0.0, tk::NEN_TIEU_DE_KHUNG);
        p.hline(o.x_range(), o.bottom() - 0.5, Stroke::new(1.0, tk::VIEN_KHUNG));
        let rong_tab = tk::RONG_COT_NHO;
        self.tab_loc_xg(ui, Rect::from_min_size(o.min, egui::vec2(rong_tab, o.height())));
        let so_chon = self.loc_nghi.chon.so_luong();
        let mut doi = None;
        // Nút `.ibtn.sm` 22×22 có viền, cách nhau 6, lề phải 8
        let x_phai = o.right() - 8.0;
        for (i, (chu, d, tip)) in [("+", 1i8, "Ảnh lớn hơn (Ctrl + cuộn)"), ("−", -1i8, "Ảnh nhỏ hơn (Ctrl + cuộn)")].into_iter().enumerate() {
            let r = Rect::from_min_size(egui::pos2(x_phai - 22.0 - i as f32 * 28.0, o.center().y - 11.0), egui::vec2(22.0, 22.0));
            let bat = if d > 0 { self.loc_nghi.co_anh < CO_ANH_MAX } else { self.loc_nghi.co_anh > CO_ANH_MIN };
            let ph = ui.interact(r, ui.scope_id().with(("xg_co_anh", d)), if bat { Sense::click() } else { Sense::hover() });
            ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, bat, if d > 0 { "Ảnh lớn hơn" } else { "Ảnh nhỏ hơn" }));
            let mo = if bat { 1.0 } else { 0.45 };
            let nen = if bat && ph.hovered() { NEN_NUT_SM_HOVER } else { NEN_NUT_SM };
            ui.painter().rect(r, 3.0, nen.gamma_multiply(mo), Stroke::new(1.0, VIEN_NUT_SM.gamma_multiply(mo)), StrokeKind::Inside);
            ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, chu, font(tk::CHU_CO), CHU.gamma_multiply(mo));
            if ph.on_hover_text(tip).clicked() {
                doi = Some(d);
            }
        }
        let mut chu = String::new();
        if so_chon > 1 {
            chu += &format!("{} trang đang chọn · ", so_nguyen(so_chon));
        }
        chu += "cỡ ảnh";
        ui.painter().text(egui::pos2(x_phai - 2.0 * 22.0 - 6.0 - 6.0, o.center().y), egui::Align2::RIGHT_CENTER, chu, font(tk::CHU_NHO), CHU_PHU);
        if let Some(d) = doi {
            self.lam_viec_luoi(ViecLuoi::DoiCoAnh(d));
        }
    }

}

/// Mục menu tab lọc (`.dit` + `.mic` 24 px): đệm 6 14, ký hiệu #6b7280 (cả khi tắt), cách chữ 10; đang chọn: chữ đậm
/// #1f5fbf; tắt: chữ #a3a8ae. Rộng ít nhất 174 (menu 176 gồm viền).
fn muc_loc(ui: &mut egui::Ui, ky_hieu: &str, chu: &str, dang: bool, bat: bool) -> egui::Response {
    let (f, mau) = if !bat { (font(tk::CHU_CO), MAU_MUC_TAT) } else if dang { (font_dam(tk::CHU_CO), tk::XANH_DAM_CHU) } else { (font(tk::CHU_CO), CHU) };
    let g = ui.painter().layout_no_wrap(chu.to_owned(), f, mau);
    let can = (14.0 + 24.0 + 10.0 + g.size().x + 14.0).max(174.0);
    let rong = if ui.is_sizing_pass() { can } else { can.max(ui.available_width()) };
    let (o, ph) = ui.allocate_exact_size(egui::vec2(rong, 12.0 + g.size().y), if bat { Sense::click() } else { Sense::hover() });
    let p = ui.painter();
    if bat && ph.hovered() {
        p.rect_filled(o, 0.0, tk::NEN_MENU_RE);
    }
    p.text(egui::pos2(o.left() + 14.0, o.center().y), egui::Align2::LEFT_CENTER, ky_hieu, font(tk::CHU_CO), tk::CHU_PHU);
    p.galley(egui::pos2(o.left() + 14.0 + 24.0 + 10.0, o.top() + 6.0), g, mau);
    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::MenuItem, bat, chu));
    ph
}
