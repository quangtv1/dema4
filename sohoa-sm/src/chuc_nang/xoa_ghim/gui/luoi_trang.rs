//! Lưới trang của bộ lọc Nghi trắng / Nghi xoay: thanh hỏi duyệt, ô ảnh (vẽ theo prototype `.nxTile`), chọn bằng chuột
//! kiểu Explorer, menu chuột phải. Ảnh nhỏ lấy từ `AnhNho`; bậc ảnh theo cỡ ô và số ô thấy để không bị xin lại liên tục.

use std::path::PathBuf;
use std::sync::mpsc::Receiver;

use eframe::egui::{self, Color32, Pos2, Rect, Sense, Stroke, StrokeKind};

use super::loc_trang::{BoLoc, MucNghi};
use super::scan_huong::{ChuanBiQuet, HopQuet};
use super::thiet_ke::XANH_XONG;
use super::thiet_ke as tk;
use super::viec_luoi::ViecLuoi;
use super::widget::{font, font_dam};
use super::ManXoaGhim;
use crate::chuc_nang::xoa_ghim::core::kho::NhanDuyet;
use crate::chuc_nang::xoa_ghim::core::thao_tac::{giai_trang, LoaiThaoTac};
use crate::chuc_nang::xoa_ghim::core::vung::ApTrang;
use crate::giao_dien::anh_nho::{self, bac_cho, AnhNho, KhoaAnh, YeuCau};
use crate::giao_dien::bo_chon::{BoChon, BoCucLuoi};
use crate::giao_dien::chu_de::{CHU, CHU_PHU};
use crate::giao_dien::dinh_dang::so_nguyen;
use crate::giao_dien::luoi_chon::{chuot_luoi, ChuotLuoi};
use crate::giao_dien::thanh_hoi::{thanh_hoi, NEN_HOI_NGHI_TRANG, NEN_HOI_NGHI_XOAY, NEN_HOI_XAC_NHAN};

/// Mỗi file chiếm 100 000 số hiệu đầu của khoá trang (khoá = file × 100 000 + trang) — khoá ổn định khi danh sách đổi.
const BUOC_FILE: u32 = 100_000;
pub(super) const VANG: Color32 = Color32::from_rgb(0xD4, 0xA0, 0x00);
pub(super) const CAM_NGHI: Color32 = Color32::from_rgb(0xE0, 0x7A, 0x10);
/// Ô lưới (`.nxTile` của prototype): chọn / rê chuột / vòng đang duyệt, chữ tên ô.
const NEN_O_CHON: Color32 = Color32::from_rgb(0xCF, 0xE3, 0xFB);
const NEN_O_HOVER: Color32 = Color32::from_rgba_premultiplied(0x8C, 0x8C, 0x8C, 0x8C);
const VONG_DANG_DUYET: Color32 = Color32::from_rgb(0x2F, 0x7B, 0xD9);
const CHU_TEN_O: Color32 = Color32::from_rgb(0x37, 0x41, 0x51);
/// Nút xem lớn góc trên trái ô: nền tối mờ, rê chuột xanh.
const NEN_NUT_TO: Color32 = Color32::from_rgba_premultiplied(0x18, 0x20, 0x2B, 0xC7);
const NEN_NUT_TO_HOVER: Color32 = Color32::from_rgb(0x25, 0x63, 0xEB);
/// Thanh hỏi: chữ 13 px, nút đề xuất xanh lá, chữ phụ xám.
const CO_CHU_HOI: f32 = 13.0;
const XANH_NUT_HOI: Color32 = Color32::from_rgb(0x00, 0x80, 0x00);
const CHU_HOI_PHU: Color32 = Color32::from_rgb(0x60, 0x60, 0x60);
/// Đệm trong ô lưới, khe ảnh ↔ tên, cao dòng tên (11.5 px).
const DEM_O: f32 = 8.0;
const KHE_TEN: f32 = 6.0;
const CAO_TEN: f32 = 15.0;
/// Lề lưới 16, khe cột 14, khe hàng 18 (`.nxGrid`).
const LE: f32 = 16.0;
const KHE_X: f32 = 14.0;
const KHE_Y: f32 = 18.0;
/// Trang chiếm 94 % ô ảnh vuông.
const TI_LE_TRANG: f32 = 0.94;
/// Bóng trang `0 1 4 rgba(0,0,0,.3)`.
const BONG_TRANG: egui::Shadow = egui::Shadow { offset: [0, 1], blur: 4, spread: 0, color: Color32::from_black_alpha(77) };

pub(super) fn khoa(vao: usize, trang: u32) -> u32 {
    (vao as u32).saturating_mul(BUOC_FILE).saturating_add(trang.min(BUOC_FILE - 1))
}

pub(super) fn tach_khoa(k: u32) -> (usize, u32) {
    ((k / BUOC_FILE) as usize, k % BUOC_FILE)
}

impl ManXoaGhim {

    /// Thanh hỏi duyệt (`trong_hop`: ở hộp phóng to, nhắc tên trang như Tách). Trả bề rộng nội dung thanh (0 khi
    /// không vẽ) để hộp phóng to nở theo thanh như prototype.
    pub(super) fn thanh_hoi_xg(&self, ui: &mut egui::Ui, trong_hop: bool, viec: &mut Vec<ViecLuoi>) -> f32 {
        let muc = self.muc_dang_duyet(trong_hop);
        let Some(dau) = muc.first() else { return 0.0 };
        let ten = self.ten_trang_nghi(dau.vao, dau.trang);
        let (n_trang, n_xoay) = self.loc_nhan.dem();
        let chu = |ui: &mut egui::Ui, t: String| {
            ui.label(egui::RichText::new(t).font(font(CO_CHU_HOI)).color(CHU));
        };
        let phu = |ui: &mut egui::Ui, t: String| {
            ui.label(egui::RichText::new(t).font(font(CO_CHU_HOI)).color(CHU_HOI_PHU));
        };
        let mut rong = 0.0;
        // Thanh cao 32 = đệm 4 + nút 24 + đệm 4
        ui.scope(|ui| {
            ui.spacing_mut().interact_size.y = tk::kh(24.0);
            match self.loc_nhan.loc {
                BoLoc::NghiTrang => thanh_hoi(ui, NEN_HOI_NGHI_TRANG, |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let x0 = ui.cursor().left();
                    chu(ui, if muc.len() == 1 { format!("Trang {ten} gán nhãn:") } else { format!("{} trang gán nhãn:", muc.len()) });
                    for (n, t) in [(NhanDuyet::Trang, "Trắng (B)"), (NhanDuyet::NoiDung, "Nội dung (C)")] {
                        if nut_hoi(ui, t, n == self.loc_nghi.chon_nhan).on_hover_text("Chọn nhãn thật của trang, rồi Xong / Enter").clicked() {
                            viec.push(ViecLuoi::ChonNhan(n));
                        }
                    }
                    if nut_hoi(ui, "Xong (Enter)", false).on_hover_text("Áp nhãn đang chọn, bỏ cờ nghi, sang trang nghi kế").clicked() {
                        viec.push(ViecLuoi::Xong);
                    }
                    phu(ui, format!("còn {} trang", so_nguyen(n_trang)));
                    rong = ui.min_rect().right() - x0;
                }),
                BoLoc::NghiXoay => {
                    let da_chinh = muc.iter().all(|m| self.da_chinh(m.vao, m.trang));
                    thanh_hoi(ui, NEN_HOI_NGHI_XOAY, |ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let x0 = ui.cursor().left();
                        chu(ui, if muc.len() == 1 { format!("Trang {ten} xoay {}°:", dau.nghi_xoay.map_or(0, |x| x.0)) } else { format!("{} trang xoay:", muc.len()) });
                        let (t1, t2) = if da_chinh { ("1. Xoay thử", "2. Đúng rồi, tiếp (Enter)") } else { ("1. Xoay thử (Enter)", "2. Đúng rồi, tiếp") };
                        if nut_hoi(ui, t1, !da_chinh).clicked() {
                            viec.push(ViecLuoi::XoayThu);
                        }
                        chu(ui, "→".into());
                        if nut_hoi(ui, t2, da_chinh).clicked() {
                            viec.push(ViecLuoi::XacNhanXoay);
                        }
                        phu(ui, format!("R xoay tay · C về như cũ · còn {} trang", so_nguyen(n_xoay)));
                        rong = ui.min_rect().right() - x0;
                    });
                }
                BoLoc::TatCa | BoLoc::Trang => {}
            }
        });
        rong
    }

    /// Thanh hỏi ở hộp phóng to khi ở Tất cả / Trắng: chọn nhãn của trang đang xem (B / C) rồi Xong / Enter mới áp, như
    /// nhóm thường của Tách. Trả bề rộng nội dung thanh.
    pub(super) fn thanh_hoi_nhan_hop(&self, ui: &mut egui::Ui, ten: &str, nhan_chon: NhanDuyet, viec: &mut Vec<ViecLuoi>) -> f32 {
        let mut rong = 0.0;
        ui.scope(|ui| {
            ui.spacing_mut().interact_size.y = tk::kh(24.0);
            thanh_hoi(ui, NEN_HOI_XAC_NHAN, |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let x0 = ui.cursor().left();
                ui.label(egui::RichText::new(format!("Trang {ten} gán nhãn:")).font(font(CO_CHU_HOI)).color(CHU));
                for (n, t) in [(NhanDuyet::Trang, "Trắng (B)"), (NhanDuyet::NoiDung, "Nội dung (C)")] {
                    if nut_hoi(ui, t, n == nhan_chon).on_hover_text("Chọn nhãn của trang, rồi Xong / Enter").clicked() {
                        viec.push(ViecLuoi::ChonNhanHop(n));
                    }
                }
                if nut_hoi(ui, "Xong (Enter)", false).on_hover_text("Áp nhãn đang chọn, sang trang kế").clicked() {
                    viec.push(ViecLuoi::ApNhanHop);
                }
                ui.label(egui::RichText::new("R xoay · + − phóng to · ← → trang · Esc đóng").font(font(CO_CHU_HOI)).color(CHU_HOI_PHU));
                rong = ui.min_rect().right() - x0;
            });
        });
        rong
    }

    /// Thân khung ở bộ lọc Nghi (thay Gốc | Đích): thanh hỏi + lưới các trang còn cờ.
    pub(super) fn khung_luoi(&mut self, ui: &mut egui::Ui, than: Rect) {
        let ctx = ui.ctx().clone();
        self.bao_dam_anh(&ctx);
        let mut viec: Vec<ViecLuoi> = Vec::new();
        let mut con = ui.new_child(egui::UiBuilder::new().max_rect(than).layout(egui::Layout::top_down(egui::Align::Min)));
        con.set_clip_rect(than.intersect(ui.clip_rect()));
        con.spacing_mut().item_spacing.y = 0.0;
        self.thanh_hoi_xg(&mut con, false, &mut viec);
        let vung = con.available_rect_before_wrap();
        self.luoi_trang(&mut con, vung, &ctx, &mut viec);
        for v in viec {
            self.lam_viec_luoi(v);
        }
    }

    fn luoi_trang(&mut self, ui: &mut egui::Ui, vung: Rect, ctx: &egui::Context, viec: &mut Vec<ViecLuoi>) {
        if self.loc_nhan.ds.is_empty() {
            self.loc_nghi.o_man.clear();
            let (ten, dau) = match self.loc_nhan.loc {
                BoLoc::Trang => ("Trắng", ""),
                BoLoc::NghiTrang => ("Nghi trắng", " ✓"),
                _ => ("Nghi xoay", " ✓"),
            };
            // Như `.nxRong`: đệm trên 80 (sau lề lưới 16), chữ 15 đậm xanh lá + ✓, dòng phụ 12 xám, khe 8
            let mut c = ui.new_child(egui::UiBuilder::new().max_rect(vung).layout(egui::Layout::top_down(egui::Align::Center)));
            c.spacing_mut().item_spacing.y = 8.0;
            c.add_space(LE + 80.0);
            c.label(egui::RichText::new(format!("Không còn trang {ten}{dau}")).font(font_dam(15.0)).color(XANH_XONG));
            c.vertical_centered(|ui| ui.label(egui::RichText::new("Chọn bộ lọc khác ở tab lọc (đầu trái)").font(font(12.0)).color(CHU_PHU)));
            return;
        }
        // Ctrl + cuộn (chụm 2 ngón) đổi cỡ ảnh
        if ui.rect_contains_pointer(vung) {
            let z = ctx.input(|i| i.zoom_delta());
            if z > 1.05 {
                viec.push(ViecLuoi::DoiCoAnh(1));
            } else if z < 0.95 {
                viec.push(ViecLuoi::DoiCoAnh(-1));
            }
        }
        let co = self.loc_nghi.co_anh;
        // Ô = đệm 8 · ảnh vuông `co` · khe 6 · tên · đệm 8; ô lưới chỉ tính bề ngang ảnh, nền ô trải hết cột
        let cao_o = DEM_O + co + KHE_TEN + tk::cc(CAO_TEN) + DEM_O;
        let loc = self.loc_nhan.loc;
        let ppp = ctx.pixels_per_point();
        let mut chon = std::mem::take(&mut self.loc_nghi.chon);
        let thu_tu = std::mem::take(&mut self.loc_nhan.thu_tu);
        let ds = std::mem::take(&mut self.loc_nhan.ds);
        let mut anh = self.loc_nghi.anh.take();
        let mut keo_tu = self.loc_nghi.keo_tu;
        let mut cuon_toi = self.loc_nghi.cuon_toi.take();
        let mut yeu: Vec<YeuCau> = Vec::new();
        let (mut so_cot, mut so_hang_nhin) = (1, 1);
        let mut bac = 0u8;
        let mut bam_o: Option<u32> = None;
        let mut o_man: Vec<(u32, Rect)> = Vec::new();
        let n = ds.len();
        let mut con = ui.new_child(egui::UiBuilder::new().max_rect(vung).layout(egui::Layout::top_down(egui::Align::Min)));
        con.set_clip_rect(vung.intersect(ui.clip_rect()));
        egui::ScrollArea::vertical().id_salt("xg_luoi_nghi").auto_shrink(false).show_viewport(&mut con, |ui, vp| {
            let rong = ui.available_width();
            let mut bc = BoCucLuoi::deu(rong - 2.0 * LE, co, cao_o, 0.0, KHE_X, KHE_Y);
            bc.le_trai += LE;
            so_cot = bc.so_cot;
            let rong_cot = bc.rong_o + bc.khe_x - KHE_X;
            ui.set_min_size(egui::vec2(rong, bc.so_hang(n) as f32 * bc.cao_hang() - KHE_Y + 2.0 * LE));
            let goc = ui.max_rect().min + egui::vec2(0.0, LE);
            let vung_nhin = Rect::from_min_size(ui.max_rect().min + vp.min.to_vec2(), vp.size());
            so_hang_nhin = ((vp.height() / bc.cao_hang()).floor() as usize).max(1);
            bac = bac_luoi(co, ppp, so_cot, so_hang_nhin);
            let phan_hoi = ui.interact(vung_nhin, ui.scope_id().with("luoi_nghi"), Sense::click_and_drag());
            let ChuotLuoi { hover, nhan, .. } = chuot_luoi(ui, &phan_hoi, &bc, goc, vung_nhin, &thu_tu, &mut chon, &mut keo_tu, None);
            if nhan {
                bam_o = hover;
            }
            if let Some(k) = cuon_toi.take() {
                if let Some(i) = thu_tu.iter().position(|&x| x == k) {
                    let r = Rect::from_min_size(goc + egui::Vec2::from(bc.goc_o(i)), egui::vec2(co, cao_o));
                    ui.scroll_to_rect(r, None);
                }
            }
            let hang_dau = ((vp.min.y - LE) / bc.cao_hang()).floor().max(0.0) as usize;
            let hang_cuoi = ((vp.max.y / bc.cao_hang()).ceil() as usize).min(bc.so_hang(n));
            let painter = ui.painter_at(vung_nhin);
            let chu_nho = font(tk::CHU_NHO);
            for hang in hang_dau..hang_cuoi {
                for cot in 0..bc.so_cot {
                    let i = hang * bc.so_cot + cot;
                    if i >= n {
                        break;
                    }
                    let (m, k) = (ds[i], thu_tu[i]);
                    let o = Rect::from_min_size(goc + egui::Vec2::from(bc.goc_o(i)), egui::vec2(co, cao_o));
                    o_man.push((k, o));
                    let o_nen = Rect::from_center_size(o.center(), egui::vec2(rong_cot, o.height()));
                    if chon.co(k) {
                        painter.rect_filled(o_nen, 6.0, NEN_O_CHON);
                    } else if hover == Some(k) {
                        painter.rect_filled(o_nen, 6.0, NEN_O_HOVER);
                    }
                    if chon.tieu_diem == Some(k) {
                        painter.rect_stroke(o_nen, 6.0, Stroke::new(2.0, VONG_DANG_DUYET), StrokeKind::Outside);
                    }
                    let hop = o_anh(o, co);
                    let khoa_anh = KhoaAnh { trang: k, bac };
                    let tex = anh.as_mut().and_then(|a| {
                        if !a.co(&khoa_anh) {
                            yeu.push(YeuCau { khoa: khoa_anh, file: m.vao, so: m.trang as usize + 1 });
                        }
                        a.lay(k, bac)
                    });
                    let goc_xoay = self.xoay_hien(m.vao, m.trang);
                    let mau = match loc {
                        BoLoc::NghiTrang => VANG,
                        BoLoc::Trang => tk::HH_BO,
                        _ => CAM_NGHI,
                    };
                    let o_trang = Rect::from_center_size(hop.center(), hop.size() * TI_LE_TRANG);
                    let anh_r = match &tex {
                        Some(t) => {
                            let [w, h] = t.size().map(|x| x as f32);
                            let (w, h) = if goc_xoay % 180 == 90 { (h, w) } else { (w, h) };
                            let ty = (o_trang.width() / w).min(o_trang.height() / h);
                            painter.add(BONG_TRANG.as_shape(Rect::from_center_size(o_trang.center(), egui::vec2(w * ty, h * ty)), 0.0));
                            anh_nho::ve_xoay(&painter, o_trang, t, goc_xoay)
                        }
                        None => {
                            let r = Rect::from_center_size(o_trang.center(), egui::vec2(o_trang.width() * 595.0 / 842.0, o_trang.height()));
                            painter.rect_filled(r, 0.0, Color32::from_rgb(0xE6, 0xE6, 0xE6));
                            r
                        }
                    };
                    // Nghi: viền đứt 1.5 thụt ra ngoài trang 2 px; Trắng (đã gán, không còn nghi): viền liền xám nhạt
                    if loc == BoLoc::Trang {
                        painter.rect_stroke(anh_r.expand(2.0 + 0.75), 0.0, Stroke::new(1.5, tk::VIEN), StrokeKind::Middle);
                    } else {
                        ve_net_dut(&painter, anh_r.expand(2.0 + 0.75), Stroke::new(1.5, mau), 4.0);
                    }
                    // Nhãn góc `.nxGoc`: góc trên phải ô ảnh (3, 3), chữ 600 11/15, đệm ngang 4, bo 2
                    let chu_goc = match loc {
                        BoLoc::NghiTrang => "Trắng?".to_string(),
                        BoLoc::Trang => "B".to_string(),
                        _ => format!("{}°?", m.nghi_xoay.map_or(0, |x| x.0)),
                    };
                    let g = painter.layout_no_wrap(chu_goc, font(11.0), Color32::WHITE);
                    let r_goc = Rect::from_min_size(egui::pos2(hop.right() - 3.0 - g.size().x - 8.0, hop.top() + 3.0), egui::vec2(g.size().x + 8.0, tk::kh(15.0)));
                    painter.rect_filled(r_goc, 2.0, mau);
                    painter.galley(r_goc.center() - g.size() / 2.0, g, Color32::WHITE);
                    let ten = self.ds.get(m.vao).and_then(|(n, _)| n.file_stem()).map_or(String::new(), |t| t.to_string_lossy().into_owned());
                    let mut job = egui::text::LayoutJob::simple_singleline(format!("{ten} · tr.{}", m.trang + 1), chu_nho.clone(), CHU_TEN_O);
                    job.wrap = egui::text::TextWrapping::truncate_at_width(rong_cot - 2.0 * DEM_O);
                    let g = painter.layout_job(job);
                    painter.galley(egui::pos2(o.center().x - g.size().x / 2.0, hop.bottom() + KHE_TEN + (tk::cc(CAO_TEN) - g.size().y) / 2.0), g, CHU_TEN_O);
                    // Nút xem lớn khi rê chuột / đang chọn / đang duyệt
                    if hover == Some(k) || chon.co(k) || chon.tieu_diem == Some(k) {
                        let nut_to = rect_nut_to(o, co);
                        let ph = ui.interact(nut_to, ui.scope_id().with(("xg_to", k)), Sense::click());
                        ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Xem lớn"));
                        painter.rect_filled(nut_to, 4.0, if ph.hovered() { NEN_NUT_TO_HOVER } else { NEN_NUT_TO });
                        painter.text(nut_to.center(), egui::Align2::CENTER_CENTER, "⤢", font(16.0), Color32::WHITE);
                        if ph.on_hover_text("Xem lớn (Space · bấm đúp)").clicked() {
                            viec.push(ViecLuoi::MoPhongTo(k));
                        }
                    }
                }
            }
            egui::Popup::context_menu(&phan_hoi).style(super::widget::kieu_drop).show(|ui| menu_phai_xg(ui, &ds, &thu_tu, &chon, loc, viec));
        });
        self.loc_nghi.chon = chon;
        self.loc_nhan.thu_tu = thu_tu;
        self.loc_nhan.ds = ds;
        self.loc_nghi.anh = anh;
        self.loc_nghi.keo_tu = keo_tu;
        self.loc_nghi.cuon_toi = cuon_toi;
        self.loc_nghi.so_cot = so_cot;
        self.loc_nghi.so_hang_nhin = so_hang_nhin;
        #[cfg(test)]
        {
            self.loc_nghi.so_yeu_cau_cuoi = yeu.len();
            self.loc_nghi.bac_cuoi = bac;
        }
        self.loc_nghi.cho_yeu_cau.extend(yeu);
        self.loc_nghi.o_man = o_man;
        if let Some(k) = bam_o {
            if self.loc_nghi.bam_dup.bam(ctx, MucBam::O(k)) {
                self.loc_nghi.chon.chon_rieng(k);
                viec.push(ViecLuoi::MoPhongTo(k));
            }
        }
    }
}

/// Bậc ảnh lưới: quy tắc của lưới Tách (ô ≤ 230 điểm lấy bậc 1, lớn hơn tối đa bậc 3), và bậc ≥ 2 chỉ khi số ô thấy
/// (cột × (hàng nhìn + 1), tính từ bố cục nên không dao động theo ảnh) còn chừa chỗ trong bộ nhớ ảnh lớn cho hộp phóng
/// to — không thì ảnh bị đẩy ra rồi xin lại liên tục.
pub(super) fn bac_luoi(co: f32, ppp: f32, so_cot: usize, so_hang_nhin: usize) -> u8 {
    let bac = bac_cho(co * ppp).min(if co > 230.0 { 3 } else { 1 });
    if bac >= 2 && so_cot * (so_hang_nhin + 1) > anh_nho::SO_ANH_LON_TOI_DA - CHO_HOP_PHONG_TO {
        1
    } else {
        bac
    }
}

/// Số chỗ ảnh lớn chừa cho hộp phóng to.
const CHO_HOP_PHONG_TO: usize = 4;

/// Nút thanh hỏi (`.hoiNut`): cao 24, nền trắng; `mau` = nút đề xuất (nền xanh lá, chữ trắng đậm).
fn nut_hoi(ui: &mut egui::Ui, chu: &str, mau: bool) -> egui::Response {
    super::hop::nut_phang(ui, chu, 24.0, Color32::WHITE, mau.then_some(XANH_NUT_HOI))
}

/// Ô ảnh vuông `co` trong ô lưới `o` (dưới lề trên 8).
fn o_anh(o: Rect, co: f32) -> Rect {
    Rect::from_min_size(o.min + egui::vec2(0.0, DEM_O), egui::vec2(co, co))
}

/// Nút xem lớn góc trên trái ô ảnh (3, 3), 24×24.
pub(super) fn rect_nut_to(o: Rect, co: f32) -> Rect {
    Rect::from_min_size(o_anh(o, co).min + egui::vec2(3.0, 3.0), egui::vec2(24.0, 24.0))
}

/// Nút xem lớn trên trang Gốc: ô sáng viền xám, chữ "⤢" 16 px #444.
pub(super) fn ve_nut_to(p: &egui::Painter, r: Rect, sang: bool) {
    p.rect(r, 3.0, if sang { Color32::from_rgb(0xDB, 0xE7, 0xFB) } else { Color32::from_white_alpha(225) }, Stroke::new(1.0, Color32::from_gray(0xB0)), StrokeKind::Inside);
    p.text(r.center(), egui::Align2::CENTER_CENTER, "⤢", font(16.0), Color32::from_gray(0x44));
}

/// Viền nét đứt quanh hình chữ nhật.
pub(super) fn ve_net_dut(painter: &egui::Painter, r: Rect, net: Stroke, dai: f32) {
    let diem = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()];
    painter.extend(egui::Shape::dashed_line(&diem, net, dai, dai * 0.75));
}


/// Menu chuột phải của lưới, áp cho các trang đang chọn: chọn nhãn rồi áp ngay (không có Split / Index / xoá khỏi lưới).
fn menu_phai_xg(ui: &mut egui::Ui, ds: &[MucNghi], thu_tu: &[u32], chon: &BoChon, loc: BoLoc, viec: &mut Vec<ViecLuoi>) {
    let dang_chon = chon.theo_thu_tu(thu_tu);
    let mut muc = |ui: &mut egui::Ui, chu: &str, v: &[ViecLuoi]| {
        if super::widget::dong_drop(ui, chu, tk::cc(220.0)).clicked() {
            viec.extend_from_slice(v);
            ui.close();
        }
    };
    if dang_chon.is_empty() {
        muc(ui, "Chọn tất cả (Ctrl+A)", &[ViecLuoi::ChonTat]);
        return;
    }
    ui.add_space(3.0);
    ui.horizontal(|ui| {
        ui.add_space(14.0);
        ui.label(egui::RichText::new(format!("{} trang đang chọn", so_nguyen(dang_chon.len()))).font(font(11.5)).color(CHU_PHU));
    });
    ui.add_space(3.0);
    if let Some(k) = chon.tieu_diem.or(dang_chon.first().copied()) {
        muc(ui, "Xem lớn (Space · bấm đúp)", &[ViecLuoi::MoPhongTo(k)]);
    }
    super::widget::vach_drop(ui);
    match loc {
        BoLoc::NghiTrang => {
            muc(ui, "Gán nhãn Trắng — bỏ khi xuất (B · Enter)", &[ViecLuoi::ChonNhan(NhanDuyet::Trang), ViecLuoi::Xong]);
            muc(ui, "Giữ nội dung — bỏ cờ nghi (C)", &[ViecLuoi::ChonNhan(NhanDuyet::NoiDung), ViecLuoi::Xong]);
        }
        BoLoc::NghiXoay => {
            let co_xoay = dang_chon.iter().any(|k| thu_tu.iter().position(|x| x == k).and_then(|i| ds.get(i)).is_some_and(|m| m.nghi_xoay.is_some()));
            if co_xoay {
                muc(ui, "Xoay đề xuất", &[ViecLuoi::XoayThu]);
                muc(ui, "Về chiều gốc (C)", &[ViecLuoi::VeNhuCu]);
                muc(ui, "Xác nhận và tiếp (Enter)", &[ViecLuoi::XacNhanXoay]);
            }
        }
        BoLoc::Trang => {
            muc(ui, "Giữ nội dung — bỏ nhãn Trắng (C)", &[ViecLuoi::Gan(NhanDuyet::NoiDung)]);
        }
        BoLoc::TatCa => {}
    }
    super::widget::vach_drop(ui);
    muc(ui, "Xoay phải 90° (R)", &[ViecLuoi::XoayTay(90)]);
    muc(ui, "Xoay 180° (Shift+R)", &[ViecLuoi::XoayTay(180)]);
    super::widget::vach_drop(ui);
    muc(ui, "Chọn tất cả (Ctrl+A)", &[ViecLuoi::ChonTat]);
    muc(ui, "Bỏ chọn (Esc)", &[ViecLuoi::BoChon]);
}

// ---------------------------------------------------------------- trạng thái lưới, ảnh nhỏ, bấm đúp

pub(super) const CO_ANH_MIN: f32 = 120.0;
pub(super) const CO_ANH_MAX: f32 = 360.0;
pub(super) const BUOC_CO_ANH: f32 = 20.0;
/// Bấm đúp: 2 lần nhấn trái trên cùng 1 đối tượng trong chừng này và không lệch quá `DUNG_SAI_BAM_DUP` điểm.
const THOI_BAM_DUP: f64 = 0.4;
const DUNG_SAI_BAM_DUP: f32 = 6.0;


/// Đối tượng của 1 lần nhấn (để nhận bấm đúp: 2 lần nhấn liên tiếp phải trùng đối tượng).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum MucBam {
    /// Ô lưới Nghi (khoá trang).
    O(u32),
    /// Ảnh nhỏ ở cột trang thu nhỏ (khoá trang).
    Nho(u32),
    /// Trang ở khung Gốc (khoá trang).
    Goc(u32),
    /// Trang ở khung Đích (khoá trang).
    Dich(u32),
}

/// Nhận bấm đúp **tự tính**: egui chỉ báo `double_clicked` khi 2 lần nhấn rơi vào cùng 1 widget, mà lần nhấn đầu đã làm
/// màn vẽ lại (chọn trang / ô) nên lần 2 mất widget. Ở đây: 2 lần nhấn trái không phím phụ, cùng đối tượng, trong
/// `THOI_BAM_DUP` giây và `DUNG_SAI_BAM_DUP` điểm.
#[derive(Debug, Default)]
pub(super) struct BamDup {
    cuoi: Option<(f64, Pos2, MucBam)>,
}

impl BamDup {
    /// Gọi khi vừa nhấn chuột trái trên `muc`; `true` khi đây là lần nhấn thứ 2 của 1 cú bấm đúp.
    pub fn bam(&mut self, ctx: &egui::Context, muc: MucBam) -> bool {
        let (luc, vi_tri, phu) = ctx.input(|i| (i.time, i.pointer.interact_pos(), i.modifiers));
        let Some(vi_tri) = vi_tri else { return false };
        if phu.alt || phu.ctrl || phu.shift || phu.command || phu.mac_cmd {
            self.cuoi = None;
            return false;
        }
        if let Some((t0, p0, m0)) = self.cuoi {
            if m0 == muc && luc - t0 <= THOI_BAM_DUP && p0.distance(vi_tri) <= DUNG_SAI_BAM_DUP {
                self.cuoi = None;
                return true;
            }
        }
        self.cuoi = Some((luc, vi_tri, muc));
        false
    }
}


/// Trạng thái lưới Nghi, hộp tiến độ Scan hướng của màn (dữ liệu nhãn nằm ở `LocTrangXg`).
pub(super) struct LocNghi {
    pub(super) chon: BoChon,
    pub(super) keo_tu: Option<Pos2>,
    pub(super) so_cot: usize,
    pub(super) so_hang_nhin: usize,
    pub co_anh: f32,
    pub(super) cuon_toi: Option<u32>,
    pub(super) chon_nhan: NhanDuyet,
    pub(super) anh: Option<AnhNho>,
    pub(super) anh_so_file: usize,
    pub(super) cho_yeu_cau: Vec<YeuCau>,
    pub(super) quet: Option<HopQuet>,
    /// Hộp hỏi "Scan hướng lại từ đầu?" đang mở.
    pub(super) hoi_lam_lai: bool,
    /// Đang đọc id nội dung các file đã tick ở luồng nền trước khi bắt đầu quét: (chỉ số file, cặp việc, id).
    pub(super) cho_quet: Option<Receiver<ChuanBiQuet>>,
    pub bam_dup: BamDup,
    /// Hộp "AI layout" báo cần tải mô hình đang mở.
    pub hop_ai: bool,
    /// Ô lưới đang thấy trên màn ở khung hình vừa vẽ (khoá trang, ô).
    pub o_man: Vec<(u32, Rect)>,
    /// Số ô lưới thiếu ảnh (phải xin render) ở khung hình vừa vẽ; chỉ test đọc.
    #[cfg(test)]
    pub so_yeu_cau_cuoi: usize,
    /// Bậc ảnh lưới dùng ở khung vừa vẽ; chỉ test đọc.
    #[cfg(test)]
    pub bac_cuoi: u8,
}

impl Default for LocNghi {
    fn default() -> Self {
        LocNghi {
            chon: BoChon::default(),
            keo_tu: None,
            so_cot: 1,
            so_hang_nhin: 1,
            co_anh: 200.0,
            cuon_toi: None,
            chon_nhan: NhanDuyet::Trang,
            anh: None,
            anh_so_file: 0,
            cho_yeu_cau: Vec::new(),
            #[cfg(test)]
            so_yeu_cau_cuoi: 0,
            #[cfg(test)]
            bac_cuoi: 0,
            quet: None,
            hoi_lam_lai: false,
            cho_quet: None,
            bam_dup: BamDup::default(),
            hop_ai: false,
            o_man: Vec::new(),
        }
    }
}

impl LocNghi {
    /// Phiên quét đã kết thúc, dữ liệu cuối đã đọc và hộp đang báo "Xong: …" / "Đã dừng …".
    #[cfg(test)]
    pub fn quet_xong(&self) -> bool {
        self.quet.as_ref().is_some_and(|q| q.ket_thuc.is_some())
    }

    pub fn dang_quet(&self) -> bool {
        self.quet.is_some() || self.cho_quet.is_some()
    }

    /// Chọn trang đầu tiên còn cờ sau trang `sau` trong danh sách cũ `truoc` (không có thì trang đầu danh sách `moi`).
    pub(super) fn chon_ke(&mut self, moi: &[u32], truoc: &[u32], sau: &[u32]) -> Option<u32> {
        let cuoi = sau.iter().filter_map(|k| truoc.iter().position(|x| x == k)).max();
        let ke = cuoi.and_then(|c| truoc[c + 1..].iter().copied().find(|k| moi.contains(k))).or_else(|| moi.first().copied());
        if let Some(k) = ke {
            self.chon.chon_rieng(k);
            self.cuon_toi = Some(k);
        } else {
            self.chon.bo_het();
        }
        self.chon_nhan = NhanDuyet::Trang;
        ke
    }

    /// Mượn bộ ảnh nhỏ ra ngoài lúc vẽ (trả lại bằng `tra_anh`).
    pub fn lay_anh(&mut self) -> Option<AnhNho> {
        self.anh.take()
    }

    pub fn tra_anh(&mut self, a: Option<AnhNho>) {
        self.anh = a;
    }

    /// Yêu cầu ảnh của hộp phóng to đi trước yêu cầu của lưới.
    pub fn them_yeu_cau_dau(&mut self, y: Vec<YeuCau>) {
        self.cho_yeu_cau.splice(0..0, y);
    }
}

/// Đặt tên trang như Tách: "HS_002.2" (tên file không đuôi + số trang từ 1).
fn ten_trang(duong_dan: &std::path::Path, trang: u32) -> String {
    format!("{}.{}", duong_dan.file_stem().map_or(String::new(), |t| t.to_string_lossy().into_owned()), trang + 1)
}

impl ManXoaGhim {
    pub(super) fn ten_trang_nghi(&self, vao: usize, trang: u32) -> String {
        self.ds.get(vao).map_or_else(String::new, |(n, _)| ten_trang(n, trang))
    }

    /// Góc xoay (0 / 90 / 180 / 270) đang áp cho trang: chung của thư mục + riêng của file.
    pub(super) fn xoay_hien(&self, vao: usize, trang: u32) -> u16 {
        giai_trang(&[], &[], &self.bo.tm.thao_tac, self.thao_tac_rieng_hien(vao), trang, None).xoay
    }

    /// Trang đã xoay thử / xoay tay riêng (có thao tác xoay riêng của trang) → bước "Xoay thử" đã làm.
    pub(super) fn da_chinh(&self, vao: usize, trang: u32) -> bool {
        self.thao_tac_rieng_hien(vao).iter().any(|t| t.loai == LoaiThaoTac::Xoay && t.ap_trang == ApTrang::MotTrang(trang))
    }

    /// Các trang bộ lọc đang duyệt: trang của hộp phóng to khi `trong_hop`, không thì các trang đang chọn (không chọn
    /// gì thì trang tiêu điểm).
    pub(super) fn muc_dang_duyet(&self, trong_hop: bool) -> Vec<MucNghi> {
        let (l, n) = (&self.loc_nghi, &self.loc_nhan);
        if !n.dang_luoi() {
            return Vec::new();
        }
        if trong_hop {
            return self.phong_to.as_ref().and_then(|p| n.muc(p.k)).copied().into_iter().collect();
        }
        let mut ks = l.chon.theo_thu_tu(n.thu_tu());
        if ks.is_empty() {
            ks.extend(l.chon.tieu_diem.filter(|k| n.thu_tu().contains(k)));
        }
        ks.iter().filter_map(|&k| n.muc(k)).copied().collect()
    }

    /// Dựng lại danh sách lưới từ bảng nhãn; giữ phần chọn còn hiện, chưa chọn gì thì chọn trang đầu.
    pub(super) fn lam_moi_ds(&mut self) {
        self.loc_nhan.xay_ds(&self.chon_chay);
        let l = &mut self.loc_nghi;
        let thu_tu = self.loc_nhan.thu_tu();
        l.chon.giu_trong(thu_tu);
        if self.loc_nhan.loc != BoLoc::TatCa && l.chon.so_luong() == 0 {
            if let Some(&k) = thu_tu.first() {
                l.chon.chon_rieng(k);
                l.cuon_toi = Some(k);
            }
        }
    }

    // ---------------------------------------------------------------- dữ liệu

    /// Mỗi khung hình: nhận dữ liệu nhãn từ luồng nền, theo dõi phiên quét, nhận yêu cầu duyệt từ hộp "Chưa thực hiện
    /// được".
    pub(super) fn cap_nhat_nghi(&mut self, ctx: &egui::Context) {
        if self.cap_nhat_nhan(ctx) {
            self.sau_nap_du_lieu();
        }
        self.nhan_chuan_bi_quet(ctx);
        self.theo_doi_quet(ctx);
        if let Some(y) = self.yeu_cau_duyet.take() {
            use super::hop_thuc_hien::YeuCauDuyet;
            self.dat_loc(match y {
                YeuCauDuyet::NghiTrang => BoLoc::NghiTrang,
                YeuCauDuyet::NghiXoay => BoLoc::NghiXoay,
            });
        }
    }

    /// Sau mỗi lượt nạp dữ liệu: quét vừa xong và dữ liệu cuối đã về thì báo "Xong: …" và tự chuyển sang bộ lọc Nghi đầu
    /// tiên còn trang (Nghi trắng trước); không còn file nào đã quét thì về Tất cả.
    fn sau_nap_du_lieu(&mut self) {
        let (n_trang, n_xoay) = self.loc_nhan.dem();
        let chuyen = self.loc_nghi.quet.as_mut().filter(|q| q.cho_doc).map(|q| {
            q.cho_doc = false;
            q.ket_thuc = Some(q.bat_dau.elapsed());
        });
        if chuyen.is_some() {
            let loc = if n_trang > 0 { BoLoc::NghiTrang } else if n_xoay > 0 { BoLoc::NghiXoay } else { BoLoc::TatCa };
            self.dat_loc(loc);
        } else if self.loc_nhan.mat_du_lieu_nghi() {
            self.loc_nhan.loc = BoLoc::TatCa;
        }
    }

    /// Đổi bộ lọc trang. Rời bộ lọc Nghi: file / trang tiêu điểm của lưới thành file / trang đang xem. Đổi ngưỡng phân
    /// tích từ lần đọc trước thì đọc lại.
    pub(super) fn dat_loc(&mut self, loc: BoLoc) {
        if self.loc_nhan.loc == loc {
            return;
        }
        self.phong_to = None;
        if loc == BoLoc::TatCa {
            if let Some((vao, trang)) = self.loc_nghi.chon.tieu_diem.map(tach_khoa).filter(|(v, _)| *v < self.ds.len()) {
                self.chon_file(vao);
                self.trang = trang;
                self.cuon_toi = Some(trang);
            }
        }
        self.loc_nhan.loc = loc;
        self.loc_nghi.chon_nhan = NhanDuyet::Trang;
        self.loc_nghi.chon.bo_het();
        self.lam_moi_ds();
        if self.loc_nhan.ch != crate::chung::cau_hinh::doc().cau_hinh_phan_tich() {
            self.loc_nhan.can_doc = true;
        }
    }

    // ---------------------------------------------------------------- ảnh nhỏ cho lưới / hộp phóng to

    /// Đảm bảo có bộ vẽ ảnh nhỏ cho các file hiện có (dựng lại khi danh sách file đổi).
    pub(super) fn bao_dam_anh(&mut self, ctx: &egui::Context) {
        if self.loc_nghi.anh.is_none() || self.loc_nghi.anh_so_file != self.ds.len() {
            let pdf: Vec<PathBuf> = self.ds.iter().map(|(n, _)| n.clone()).collect();
            self.loc_nghi.anh_so_file = pdf.len();
            self.loc_nghi.anh = Some(AnhNho::moi(pdf, 2, ctx.clone()));
        }
    }

    /// Cuối mỗi khung hình: nhận ảnh về và gửi 1 lần danh sách ô đang cần (lưới + hộp phóng to), hộp phóng to trước.
    pub(super) fn day_yeu_cau_anh(&mut self, ctx: &egui::Context) {
        let yeu = std::mem::take(&mut self.loc_nghi.cho_yeu_cau);
        if let Some(a) = &mut self.loc_nghi.anh {
            a.nhan_anh(ctx);
            if !yeu.is_empty() || self.loc_nhan.loc == BoLoc::TatCa {
                a.yeu_cau(yeu);
            }
        }
    }

    /// Chọn riêng ô `k` ở lưới Nghi và cuộn tới đó.
    pub(super) fn chon_o_nghi(&mut self, k: u32) {
        self.loc_nghi.chon.chon_rieng(k);
        self.loc_nghi.cuon_toi = Some(k);
        self.loc_nghi.chon_nhan = NhanDuyet::Trang;
    }

    /// Chạy xong: bỏ ảnh đã nạp và đọc lại nhãn. `ghi_de` = các file vừa bị ghi đè (đổi nội dung → đổi id): lịch sử hoàn
    /// tác nhãn của chúng trỏ sai trang nên bỏ.
    pub(super) fn lam_moi_nghi(&mut self, ghi_de: &[usize]) {
        self.loc_nghi.anh = None;
        self.loc_nhan.can_doc = true;
        for &v in ghi_de {
            self.loc_nhan.bang.bo_lich_su_file(v as u32);
        }
    }

}
