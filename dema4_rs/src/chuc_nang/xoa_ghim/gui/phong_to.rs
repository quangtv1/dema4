//! Hộp phóng to **mỏng** của Xóa ghim (không dùng vỏ phóng to của Tách): 1 trang lớn, ← → trang trước / sau (Tất cả:
//! trong file đang xem; Nghi: trong bộ lọc), + − phóng 60–200 %, Esc / nền / ✕ đóng. Trong bộ lọc Nghi có thanh hỏi duyệt
//! và phím như lưới (B / C / Enter / R), trang duyệt xong tự sang trang kế; ở Tất cả R / Shift+R xoay trang như màn chính.
//! Mở bằng bấm đúp (tự nhận ở lưới, ảnh nhỏ, trang Gốc), nút ⤢ hoặc Space.

use eframe::egui::{self, Rect, Sense};

use super::loc_nghi::{khoa, tach_khoa, BoLoc, ViecNghi};
use super::thiet_ke as tk;
use super::ManXoaGhim;
use crate::giao_dien::anh_nho::{self, bac_cho, KhoaAnh, YeuCau};
use crate::giao_dien::bieu_tuong::{self, BieuTuong};
use crate::giao_dien::chu_de::{CHU_PHU, VIEN_NHAT};
use crate::giao_dien::khung_hop;
use crate::giao_dien::thanh_hoi::{thanh_hoi, NEN_HOI_XAC_NHAN};

const TI_LE_MIN: u16 = 60;
const TI_LE_MAX: u16 = 200;
const BUOC_TI_LE: u16 = 20;

/// Trang đang xem ở hộp phóng to.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct PhongToXg {
    /// Khoá trang (`loc_nghi::khoa`): file trong `ds` × 100 000 + trang.
    pub k: u32,
    /// Vị trí cuối cùng trong danh sách (để đứng yên gần chỗ cũ khi trang rời bộ lọc).
    i: usize,
    /// Phóng to (%).
    ti_le: u16,
}

impl ManXoaGhim {
    /// Mở hộp phóng to ở trang khoá `k`.
    pub(super) fn mo_phong_to(&mut self, k: u32) {
        let ds = self.ds_phong_to();
        let Some(i) = ds.iter().position(|&x| x == k) else { return };
        self.phong_to = Some(PhongToXg { k, i, ti_le: 100 });
    }

    /// Mở hộp phóng to ở trang đang xem của file đang xem (Space / ⤢ / bấm đúp ở Tất cả).
    pub(super) fn mo_phong_to_trang(&mut self, trang: u32) {
        self.trang = trang;
        self.mo_phong_to(khoa(self.chon, trang));
    }

    /// Danh sách điều hướng: bộ lọc Nghi → các trang còn cờ; Tất cả → mọi trang của file đang xem.
    fn ds_phong_to(&self) -> Vec<u32> {
        if self.loc_nghi.dang_nghi() {
            self.loc_nghi.thu_tu().to_vec()
        } else {
            (0..self.so_trang_xem()).map(|t| khoa(self.chon, t)).collect()
        }
    }

    /// Sang trang trước / sau trong danh sách; Nghi: chọn luôn trang đó ở lưới, Tất cả: màn chính cuộn tới trang.
    fn phong_to_di(&mut self, ds: &[u32], toi: bool) {
        let Some(p) = &mut self.phong_to else { return };
        let i = if toi { (p.i + 1).min(ds.len() - 1) } else { p.i.saturating_sub(1) };
        p.i = i;
        p.k = ds[i];
        let k = p.k;
        if self.loc_nghi.dang_nghi() {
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
        self.phong_to = Some(PhongToXg { k: ds[i], i, ti_le: pt.ti_le });
        self.bao_dam_anh(ctx);
        let nghi = self.loc_nghi.dang_nghi();
        // Phím: ← → + − (+ R / Shift+R ở Tất cả, + phím duyệt ở Nghi)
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
        let mut viec: Vec<ViecNghi> = if nghi { self.phim_duyet(ctx, true) } else { Vec::new() };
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
        if let (Some(d), false) = (xoay, nghi) {
            self.trang = tach_khoa(self.phong_to.as_ref().map_or(0, |p| p.k)).1;
            self.xoay_chon(d);
        }
        let Some(pt) = self.phong_to.clone() else { return };
        let (vao, trang) = tach_khoa(pt.k);
        let ten = self.ten_trang_nghi(vao, trang);
        let loai = match self.loc_nghi.loc {
            BoLoc::NghiTrang if nghi => "Nghi trắng",
            BoLoc::NghiXoay if nghi => "Nghi xoay",
            _ => "",
        };
        let mut tieu_de = if nghi { format!("{ten}  ·  {loai} {}/{}", pt.i + 1, ds.len()) } else { ten.clone() };
        if !nghi && self.loc_nghi.trang_bo(vao, trang) {
            tieu_de += "  ·  Trắng — bỏ khi xuất";
        }
        let man = ctx.content_rect();
        let rong = (man.width() - 120.0).clamp(480.0, 1100.0);
        let cao_vung = (man.height() * 0.58).max(240.0);
        let goc_xoay = self.xoay_hien(vao, trang);
        let ppp = ctx.pixels_per_point();
        let z = pt.ti_le as f32 / 100.0;
        let bac = bac_cho((rong.min(cao_vung * 0.75)) * z * ppp).clamp(2, 4);
        let khoa_anh = KhoaAnh { trang: pt.k, bac };
        let mut anh = self.loc_nghi.lay_anh();
        let mut yeu: Vec<YeuCau> = Vec::new();
        let tex = anh.as_mut().and_then(|a| {
            if !a.co(&khoa_anh) {
                yeu.push(YeuCau { khoa: khoa_anh, file: vao, so: trang as usize + 1 });
            }
            a.lay(pt.k, bac)
        });
        let (mut dong, mut truoc, mut sau, mut doi) = (false, false, false, 0i8);
        let ph = khung_hop::hop(ctx, "xg_phong_to", rong, egui::RichText::new(tieu_de).strong(), |ui| {
            if nghi {
                self.thanh_hoi_xg(ui, true, &mut viec);
            } else {
                thanh_hoi(ui, NEN_HOI_XAC_NHAN, |ui| {
                    ui.label(egui::RichText::new("R xoay phải 90° · Shift+R 180° · + − phóng to · ← → trang trước / sau · Esc đóng").color(CHU_PHU));
                });
            }
            egui::ScrollArea::both().id_salt("xg_phong_to_cuon").max_height(cao_vung).auto_shrink([false, false]).show(ui, |ui| {
                let vung_xem = egui::vec2(ui.available_width(), cao_vung);
                let hop = vung_xem * z;
                let (r, _) = ui.allocate_exact_size(egui::vec2(hop.x.max(vung_xem.x), hop.y.max(vung_xem.y)), Sense::hover());
                let o = Rect::from_center_size(r.center(), hop);
                ui.painter().rect_filled(r, 0.0, tk::NEN_XEM);
                match &tex {
                    Some(t) => {
                        anh_nho::ve_xoay(ui.painter(), o.shrink(8.0), t, goc_xoay);
                    }
                    None => {
                        ui.painter().text(o.center(), egui::Align2::CENTER_CENTER, "Đang vẽ trang…", super::widget::font(tk::CHU_CO), tk::CHU_PHU);
                    }
                }
            });
            khung_hop::ke_ngang(ui, VIEN_NHAT);
            egui::Frame::new().inner_margin(egui::Margin::symmetric(12, 6)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    truoc = bieu_tuong::nut(ui, BieuTuong::TraiChevron, "Trang trước (←)", i > 0).clicked();
                    sau = bieu_tuong::nut(ui, BieuTuong::PhaiChevron, "Trang sau (→)", i + 1 < ds.len()).clicked();
                    ui.add_space(8.0);
                    if bieu_tuong::nut(ui, BieuTuong::KinhTru, "Thu nhỏ (−)", pt.ti_le > TI_LE_MIN).clicked() {
                        doi = -1;
                    }
                    ui.label(egui::RichText::new(format!("{}%", pt.ti_le)).color(CHU_PHU));
                    if bieu_tuong::nut(ui, BieuTuong::KinhCong, "Phóng to (+)", pt.ti_le < TI_LE_MAX).clicked() {
                        doi = 1;
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        dong = bieu_tuong::nut(ui, BieuTuong::Dong, "Đóng (Esc)", true).clicked();
                        ui.label(egui::RichText::new(format!("{}/{}", i + 1, ds.len())).color(CHU_PHU));
                    });
                });
            });
        });
        self.loc_nghi.tra_anh(anh);
        self.loc_nghi.them_yeu_cau_dau(yeu);
        if truoc {
            self.phong_to_di(&ds, false);
        }
        if sau {
            self.phong_to_di(&ds, true);
        }
        if doi != 0 {
            self.doi_ti_le_phong_to(doi > 0);
        }
        for v in viec {
            self.ap_viec_nghi(v);
        }
        if dong || ph.should_close() {
            self.phong_to = None;
        }
    }

    fn doi_ti_le_phong_to(&mut self, lon: bool) {
        if let Some(p) = &mut self.phong_to {
            p.ti_le = if lon { (p.ti_le + BUOC_TI_LE).min(TI_LE_MAX) } else { p.ti_le.saturating_sub(BUOC_TI_LE).max(TI_LE_MIN) };
        }
    }
}
