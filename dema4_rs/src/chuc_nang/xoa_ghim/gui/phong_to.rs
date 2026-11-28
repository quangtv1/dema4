//! Hộp phóng to **mỏng** của Xóa ghim (không dùng vỏ phóng to của Tách): 1 trang lớn, ← → trang trước / sau (Tất cả:
//! trong file đang xem; Nghi: trong bộ lọc), + − phóng 60–200 %, Esc / nền / ✕ đóng. Trong bộ lọc Nghi có thanh hỏi duyệt
//! và phím như lưới (B / C / Enter / R), trang duyệt xong tự sang trang kế; ở Tất cả R / Shift+R xoay trang như màn chính.
//! Mở bằng bấm đúp (tự nhận ở lưới, ảnh nhỏ, trang Gốc), nút ⤢ hoặc Space. Giao diện như prototype: tiêu đề (tên đậm ·
//! vị trí · gợi ý phím), thanh hỏi, ô xem vuông; không có thanh nút dưới.

use eframe::egui::{self, Rect, Sense};

use super::luoi_trang::{khoa, tach_khoa};
use super::viec_luoi::ViecLuoi;
use super::loc_trang::BoLoc;
use super::hop::hop_xg;
use super::thiet_ke as tk;
use super::widget::{font, font_dam};
use super::ManXoaGhim;
use crate::giao_dien::anh_nho::{self, bac_cho, KhoaAnh, YeuCau};
use crate::chuc_nang::xoa_ghim::loi::kho::NhanDuyet;

const TI_LE_MIN: u16 = 60;
const TI_LE_MAX: u16 = 200;
const BUOC_TI_LE: u16 = 20;
/// Trang chiếm 94 % ô xem; bóng trang `0 2 8 rgba(0,0,0,.3)`; chữ gợi ý phím ở Tất cả.
const TI_LE_TRANG: f32 = 0.94;
const BONG_TRANG: egui::Shadow = egui::Shadow { offset: [0, 2], blur: 8, spread: 0, color: egui::Color32::from_black_alpha(77) };

/// Trang đang xem ở hộp phóng to.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct PhongToXg {
    /// Khoá trang (`luoi_trang::khoa`): file trong `ds` × 100 000 + trang.
    pub k: u32,
    /// Vị trí cuối cùng trong danh sách (để đứng yên gần chỗ cũ khi trang rời bộ lọc).
    pub i: usize,
    /// Phóng to (%).
    ti_le: u16,
    /// Bề rộng nội dung thanh hỏi đo ở khung hình trước (hộp nở theo thanh khi thanh rộng hơn ô xem).
    rong_hoi: f32,
    /// Nhãn chọn cho trang đang xem ở Tất cả / Trắng (áp khi Xong / Enter); `None` = giữ nhãn hiện có.
    pub chon_nhan: Option<(u32, NhanDuyet)>,
}

impl ManXoaGhim {
    /// Mở hộp phóng to ở trang khoá `k`.
    pub(super) fn mo_phong_to(&mut self, k: u32) {
        let ds = self.ds_phong_to();
        let Some(i) = ds.iter().position(|&x| x == k) else { return };
        self.phong_to = Some(PhongToXg { k, i, ti_le: 100, rong_hoi: 0.0, chon_nhan: None });
    }

    /// Mở hộp phóng to ở trang đang xem của file đang xem (Space / ⤢ / bấm đúp ở Tất cả).
    pub(super) fn mo_phong_to_trang(&mut self, trang: u32) {
        self.trang = trang;
        self.mo_phong_to(khoa(self.chon, trang));
    }

    /// Danh sách điều hướng: lưới (Trắng / Nghi) → các trang của lưới; Tất cả → mọi trang của file đang xem.
    pub(super) fn ds_phong_to(&self) -> Vec<u32> {
        if self.loc_nhan.dang_luoi() {
            self.loc_nhan.thu_tu().to_vec()
        } else {
            (0..self.so_trang_xem()).map(|t| khoa(self.chon, t)).collect()
        }
    }

    /// Sang trang trước / sau trong danh sách; Nghi: chọn luôn trang đó ở lưới, Tất cả: màn chính cuộn tới trang.
    pub(super) fn phong_to_di(&mut self, ds: &[u32], toi: bool) {
        let Some(p) = &mut self.phong_to else { return };
        let i = if toi { (p.i + 1).min(ds.len() - 1) } else { p.i.saturating_sub(1) };
        p.i = i;
        p.k = ds[i];
        let k = p.k;
        if self.loc_nhan.dang_luoi() {
            self.chon_o_nghi(k);
        } else {
            self.sang_trang(tach_khoa(k).1);
        }
    }

    /// Phím + vẽ hộp phóng to (gọi mỗi khung hình).
    pub(super) fn hop_phong_to(&mut self, ctx: &egui::Context) {
        let Some(pt) = self.phong_to.clone() else { return };
        let ds = self.ds_phong_to();
        if ds.is_empty() || self.thu_muc.is_none() {
            self.phong_to = None;
            return;
        }
        // Đứng đúng trang; trang đã rời danh sách (vừa duyệt xong) thì đứng ở vị trí cũ
        let i = ds.iter().position(|&x| x == pt.k).unwrap_or(pt.i.min(ds.len() - 1));
        self.phong_to = Some(PhongToXg { k: ds[i], i, ..pt });
        self.bao_dam_anh(ctx);
        let luoi = self.loc_nhan.dang_luoi();
        let nghi = self.loc_nhan.loc.la_nghi() && luoi;
        // Phím: ← → + − (+ R / Shift+R ở Tất cả; phím duyệt: Nghi như lưới, Trắng / Tất cả chọn nhãn rồi Enter)
        let (trai, phai, to, nho, xoay) = ctx.input(|inp| {
            use egui::Key;
            let m = inp.modifiers;
            (
                inp.key_pressed(Key::ArrowLeft) && !m.alt,
                inp.key_pressed(Key::ArrowRight) && !m.alt,
                inp.key_pressed(Key::Plus) || (inp.key_pressed(Key::Equals) && m.shift),
                inp.key_pressed(Key::Minus) && !m.command,
                (inp.key_pressed(Key::R) && !m.command && !m.alt).then_some(if m.shift { 180 } else { 90 }),
            )
        });
        let mut viec: Vec<ViecLuoi> = if luoi { self.phim_duyet(ctx, true) } else { self.phim_hop_tat_ca(ctx) };
        if trai && i > 0 {
            self.phong_to_di(&ds, false);
        }
        if phai && i + 1 < ds.len() {
            self.phong_to_di(&ds, true);
        }
        let doi_ti_le = i32::from(to) - i32::from(nho);
        if doi_ti_le != 0 {
            self.doi_ti_le_phong_to(doi_ti_le > 0);
        }
        if let (Some(d), false) = (xoay, luoi) {
            self.trang = tach_khoa(self.phong_to.as_ref().map_or(0, |p| p.k)).1;
            self.xoay_chon(d);
        }
        let Some(pt) = self.phong_to.clone() else { return };
        let (vao, trang) = tach_khoa(pt.k);
        let ten = self.ten_trang_nghi(vao, trang);
        let nhom = match self.loc_nhan.loc {
            BoLoc::NghiTrang if nghi => "Nghi trắng",
            BoLoc::NghiXoay if nghi => "Nghi xoay",
            BoLoc::Trang => "Trắng",
            _ => "trang",
        };
        let vi_tri = format!("{nhom} {}/{}", pt.i + 1, ds.len());
        let bo = !nghi && self.loc_nhan.trang_bo(vao, trang);
        let nhan_hien = self.nhan_hop_dang_chon(pt.k);
        let goi_y = format!("{}% · ← → trang trước / sau · Esc đóng", pt.ti_le);
        // Như prototype: ô xem vuông min(72 % cao cửa sổ, 780) ở giữa, hộp nở theo thanh hỏi nếu thanh rộng hơn
        let man = ctx.content_rect();
        let o = (man.height() * 0.72).clamp(240.0, 780.0);
        let rong = o.max(pt.rong_hoi + 16.0).min(man.width() - 40.0);
        let goc_xoay = self.xoay_hien(vao, trang);
        let ppp = ctx.pixels_per_point();
        let z = pt.ti_le as f32 / 100.0;
        let bac = bac_cho(o * z * ppp).clamp(2, 4);
        let khoa_anh = KhoaAnh { trang: pt.k, bac };
        let mut anh = self.loc_nghi.lay_anh();
        let mut yeu: Vec<YeuCau> = Vec::new();
        let tex = anh.as_mut().and_then(|a| {
            if !a.co(&khoa_anh) {
                yeu.push(YeuCau { khoa: khoa_anh, file: vao, so: trang as usize + 1 });
            }
            a.lay(pt.k, bac)
        });
        let tieu_de = |ui: &mut egui::Ui| {
            ui.label(egui::RichText::new(&ten).font(font_dam(tk::CHU_CO)).color(tk::CHU));
            ui.add_space(8.0);
            ui.label(egui::RichText::new(&vi_tri).font(font(tk::CHU_CO)).color(tk::CHU_PHU));
            if bo {
                ui.label(egui::RichText::new(" · ").font(font(tk::CHU_CO)).color(tk::CHU_PHU));
                ui.label(egui::RichText::new("Trắng — bỏ khi xuất").font(font_dam(tk::CHU_CO)).color(tk::CHU_PHU));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(egui::RichText::new(&goi_y).font(font(12.0)).color(tk::CHU_PHU));
            });
        };
        let mut rong_hoi = 0.0;
        let ph = hop_xg(ctx, "xg_phong_to", rong, 38.0, egui::Color32::WHITE, tieu_de, |ui| {
            if nghi {
                rong_hoi = self.thanh_hoi_xg(ui, true, &mut viec);
            } else {
                rong_hoi = self.thanh_hoi_nhan_hop(ui, &ten, nhan_hien, &mut viec);
            }
            let (hang, _) = ui.allocate_exact_size(egui::vec2(rong, o), Sense::hover());
            let o_xem = Rect::from_center_size(hang.center(), egui::vec2(o, o));
            ui.painter().rect_filled(o_xem, 0.0, tk::NEN_XEM);
            let mut con = ui.new_child(egui::UiBuilder::new().max_rect(o_xem).layout(egui::Layout::top_down(egui::Align::Min)));
            con.set_clip_rect(o_xem);
            egui::ScrollArea::both().id_salt("xg_phong_to_cuon").max_width(o).max_height(o).auto_shrink([false, false]).show(&mut con, |ui| {
                let canh = (o * z).max(o);
                let (r, _) = ui.allocate_exact_size(egui::vec2(canh, canh), Sense::hover());
                let o_trang = Rect::from_center_size(r.center(), egui::vec2(o * z, o * z) * TI_LE_TRANG);
                match &tex {
                    Some(t) => {
                        let [w, h] = t.size().map(|x| x as f32);
                        let (w, h) = if goc_xoay % 180 == 90 { (h, w) } else { (w, h) };
                        let ty = (o_trang.width() / w).min(o_trang.height() / h);
                        ui.painter().add(BONG_TRANG.as_shape(Rect::from_center_size(o_trang.center(), egui::vec2(w * ty, h * ty)), 0.0));
                        anh_nho::ve_xoay(ui.painter(), o_trang, t, goc_xoay);
                    }
                    None => {
                        ui.painter().text(o_trang.center(), egui::Align2::CENTER_CENTER, "Đang vẽ trang…", font(tk::CHU_CO), tk::CHU_PHU);
                    }
                }
            });
        });
        self.loc_nghi.tra_anh(anh);
        self.loc_nghi.them_yeu_cau_dau(yeu);
        if let Some(p) = &mut self.phong_to {
            if (p.rong_hoi - rong_hoi).abs() > 0.5 {
                p.rong_hoi = rong_hoi;
                ctx.request_repaint();
            }
        }
        for v in viec {
            self.lam_viec_luoi(v);
        }
        if ph.should_close() {
            self.phong_to = None;
        }
    }

    /// Nhãn đang chọn cho trang `k` ở hộp (Tất cả / Trắng): nhãn vừa bấm B / C, chưa thì nhãn hiện có của trang.
    pub(super) fn nhan_hop_dang_chon(&self, k: u32) -> NhanDuyet {
        match self.phong_to.as_ref().and_then(|p| p.chon_nhan) {
            Some((kc, n)) if kc == k => n,
            _ => {
                let (vao, trang) = tach_khoa(k);
                if self.loc_nhan.trang_bo(vao, trang) { NhanDuyet::Trang } else { NhanDuyet::NoiDung }
            }
        }
    }

    fn doi_ti_le_phong_to(&mut self, lon: bool) {
        if let Some(p) = &mut self.phong_to {
            p.ti_le = if lon { (p.ti_le + BUOC_TI_LE).min(TI_LE_MAX) } else { p.ti_le.saturating_sub(BUOC_TI_LE).max(TI_LE_MIN) };
        }
    }
}
