//! Lớp vùng trên ảnh Gốc. Hai lớp, chỉ hiện lớp của công cụ đang chọn:
//!
//! **Xóa ghim** (như prototype): màu theo loại — góc / cạnh xanh lá, vẽ xoá xanh lam, bảo vệ hồng tím nét đứt, vô đối
//! cam; vùng chọn đậm hơn + nhãn tên; vùng chính có tay nắm ở các cạnh kéo được. Vùng lưu theo **trang gốc**, qua
//! `BienHinh` khi vẽ (trang xoay / nghiêng thì vùng quay theo) và khi bắt chuột (con trỏ → trang gốc); vẽ trên trang
//! nghiêng cho hình chữ nhật trục của trang gốc. Chuột: bấm chọn (Shift: thêm / bớt); kéo thân vùng vẽ = di chuyển
//! (nhiều vùng đang chọn → cả nhóm); kéo tay nắm / cạnh = đổi cỡ (góc / cạnh có sẵn: chỉ cạnh phía trong); kéo trên
//! chỗ trống = khung quét kiểu AutoCAD (sang phải **Window** — vùng nằm trọn; sang trái **Crossing** — vùng chạm
//! khung); chuột phải = menu. Chế độ vẽ: kéo để vẽ vùng mới theo phạm vi ở thanh công cụ.
//!
//! **Crop**: toạ độ theo trang **đã xoay 90°, chưa nghiêng**. Phần bị cắt (dải mép + ngoài khung giữ) phủ hồng có
//! lưới ô / caro chéo (Cấu hình › Hiển thị), mép phần giữ viền trắng; mỗi trang một khung giữ hiệu lực (viền đứt
//! xanh, 8 nút) luôn sửa được: kéo trong = di chuyển, kéo mép / nút = đổi cỡ (Frame ▾ khoá tỉ lệ khổ giấy, giữ Shift
//! để tự do). Esc giữa lúc kéo trả khung về như trước.

use eframe::egui::{self, Color32, Pos2, Rect, Sense, Shape, Stroke, StrokeKind};

use super::bien_hinh::{self, caro_cheo, keo_khung, khung_ra_mm, luoi_o, phan_bi_cat, ten_kho_giay, ty_le_khung, ve_khung, BienHinh};
use super::sua_vung::{canh_keo_duoc, hien_trong, keo_vung, Canh, ChonVung, CongCu};
use super::thanh_tren::KhoCat;
use super::thiet_ke as tk;
use super::widget::font;
use super::{ten_pham_vi, Keo, LocTrang, ManXoaGhim};
use crate::chung::cau_hinh::KieuBo;
use crate::chuc_nang::xoa_ghim::loi::thao_tac::{khung_ve_goc, xoay_khung, KHUNG_TOI_THIEU};
use crate::chuc_nang::xoa_ghim::loi::vung::{ApTrang, Hcn, LoaiVung, ViTri, Vung};

/// Khoảng bắt cạnh khi kéo đổi cỡ (điểm màn hình).
const BAT_CANH: f32 = 6.0;
/// Khung quét nhỏ hơn chừng này (điểm màn hình) coi như bấm.
const QUET_TOI_THIEU: f32 = 4.0;
/// Khoảng (điểm màn) hút điểm vẽ vào mép trang.
const HUT_MEP: f32 = 4.0;
/// Chuột phải trong chừng này (tỉ lệ trang) tính từ mép = "gần góc / mép".
const GAN_MEP: f32 = 0.12;
/// Nét ô lưới / caro của phần bị cắt (điểm màn hình).
const BUOC_LUOI_O: f32 = 5.0;
const BUOC_CARO: f32 = 6.0;
pub(super) const PHU_HONG: Color32 = Color32::from_rgba_unmultiplied_const(236, 72, 153, 56);
const NET_HONG: Color32 = Color32::from_rgba_unmultiplied_const(190, 24, 93, 120);
/// Xanh của khung giữ (`#1a73e8`).
const XANH_KHUNG: Color32 = Color32::from_rgb(0x1A, 0x73, 0xE8);

/// (nền, viền, nét đứt) của vùng.
fn mau_vung(z: &Vung, chon: bool) -> (Color32, Color32, bool) {
    match z.loai {
        LoaiVung::BaoVe => (tk::VUNG_BAO_VE_NEN, tk::VUNG_BAO_VE_VIEN, true),
        LoaiVung::VoDoi => (if chon { tk::VUNG_VO_DOI_NEN_CHON } else { tk::VUNG_VO_DOI_NEN }, tk::VUNG_VO_DOI_VIEN, false),
        LoaiVung::Xoa if z.vi_tri != ViTri::Tay => (if chon { tk::VUNG_GOC_NEN_CHON } else { tk::VUNG_GOC_NEN }, tk::VUNG_GOC_VIEN, false),
        LoaiVung::Xoa | LoaiVung::Cat | LoaiVung::Giu => (if chon { tk::VUNG_VE_NEN_CHON } else { tk::VUNG_VE_NEN }, tk::VUNG_VE_VIEN, false),
    }
}

/// Màu khung xem trước khi đang vẽ vùng mới.
fn mau_ve_moi(loai: LoaiVung) -> (Color32, Color32, bool) {
    let z = Vung { loai, ..crate::chuc_nang::xoa_ghim::loi::vung::co_san(ViTri::GocTrenTrai) };
    mau_vung(&Vung { vi_tri: ViTri::Tay, ..z }, true)
}

/// Kẹp `v` vào [0, 1]; cách mép ≤ `tol` thì hút đúng vào mép (vùng sát mép, không hở).
fn hut_mep(v: f64, tol: f64) -> f64 {
    let v = v.clamp(0.0, 1.0);
    if v <= tol {
        0.0
    } else if 1.0 - v <= tol {
        1.0
    } else {
        v
    }
}

fn vien_dut(p: &egui::Painter, r: Rect, s: Stroke) {
    vien_dut_diem(p, &[r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()], s);
}

/// Viền nét đứt quanh đa giác (đóng).
fn vien_dut_diem(p: &egui::Painter, q: &[Pos2; 4], s: Stroke) {
    p.extend(Shape::dashed_line(&[q[0], q[1], q[2], q[3], q[0]], s, 5.0, 3.0));
}

/// Con trỏ đổi cỡ theo hướng thật trên màn: cạnh nằm ngang / dọc, góc chéo nào (trang xoay thì tráo theo).
fn con_tro_canh(bh: &BienHinh, hcn: &Hcn, canh: Canh, (w, h): (f32, f32)) -> egui::CursorIcon {
    let diem = |x: i64, y: i64| bh.ra_man(Pos2::new(x as f32 / w, y as f32 / h));
    let (cx, cy) = ((hcn.x1 + hcn.x2) / 2, (hcn.y1 + hcn.y2) / 2);
    let x = if canh.trai { hcn.x1 } else if canh.phai { hcn.x2 } else { cx };
    let y = if canh.tren { hcn.y1 } else if canh.duoi { hcn.y2 } else { cy };
    let d = diem(x, y) - diem(cx, cy);
    match (canh.trai || canh.phai, canh.tren || canh.duoi) {
        (true, true) if d.x * d.y > 0.0 => egui::CursorIcon::ResizeNwSe,
        (true, true) => egui::CursorIcon::ResizeNeSw,
        (false, false) => egui::CursorIcon::Move,
        _ if d.x.abs() > d.y.abs() => egui::CursorIcon::ResizeHorizontal,
        _ => egui::CursorIcon::ResizeVertical,
    }
}

/// Con trỏ đổi cỡ của khung giữ (lớp Crop không xoay: cạnh trái / phải = ngang, trên / dưới = dọc).
fn con_tro_khung(c: Canh) -> egui::CursorIcon {
    match (c.trai || c.phai, c.tren || c.duoi) {
        (true, true) if c.trai == c.tren => egui::CursorIcon::ResizeNwSe,
        (true, true) => egui::CursorIcon::ResizeNeSw,
        (true, false) => egui::CursorIcon::ResizeHorizontal,
        (false, true) => egui::CursorIcon::ResizeVertical,
        _ => egui::CursorIcon::Move,
    }
}

/// Mức thắng của phạm vi trang (như lõi): Mọi = 0, Lẻ / Chẵn = 1, Trang chọn = 2.
fn muc_pham_vi(ap: ApTrang) -> u8 {
    match ap {
        ApTrang::TatCa => 0,
        ApTrang::Le | ApTrang::Chan => 1,
        ApTrang::MotTrang(_) => 2,
    }
}

/// Nút ✕ nhỏ (vẽ bằng nét, không phụ thuộc phông) kích thước 20; `true` khi bấm.
fn nut_x(ui: &mut egui::Ui, ten: &str, goi_y: &str) -> bool {
    let (o, ph) = ui.allocate_exact_size(egui::vec2(20.0, 20.0), Sense::click());
    let mau = if ph.hovered() { tk::DO_NUT } else { tk::CHU_PHU };
    let (c, s) = (o.center(), Stroke::new(1.5, mau));
    ui.painter().line_segment([c + egui::vec2(-4.0, -4.0), c + egui::vec2(4.0, 4.0)], s);
    ui.painter().line_segment([c + egui::vec2(-4.0, 4.0), c + egui::vec2(4.0, -4.0)], s);
    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, ten));
    ph.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(goi_y).clicked()
}

impl ManXoaGhim {
    /// Lớp vùng của trang `t` trên ảnh Gốc (`bh` = phép biến hình của ô trang) + thao tác chuột.
    pub(super) fn vung_tren_trang(&mut self, ui: &mut egui::Ui, t: u32, bh: &BienHinh, ctx: &egui::Context) {
        if self.cong_cu == CongCu::Crop {
            self.lop_crop(ui, t, bh, ctx);
        } else {
            self.lop_xoa_ghim(ui, t, bh, ctx);
        }
    }

    // ---------------- Xóa ghim ----------------

    fn lop_xoa_ghim(&mut self, ui: &mut egui::Ui, t: u32, bh: &BienHinh, ctx: &egui::Context) {
        let Some((co_anh, dpi)) = self.anh.get(&t).map(|a| (a.co_anh, a.dpi)) else { return };
        let (w, h) = (co_anh.0 as f32, co_anh.1 as f32);
        let kich = (co_anh.0 as i64, co_anh.1 as i64);
        let o = bh.o;
        // Điểm màn hình trên 1 điểm ảnh; (x, y) điểm ảnh ↔ điểm màn qua phép biến hình
        let ty = bh.man_tren_anh(w, h);
        let ra_man = |x: i64, y: i64| bh.ra_man(Pos2::new(x as f32 / w, y as f32 / h));
        let ra_anh = |q: Pos2| {
            let f = bh.tu_man(q);
            (f.x as f64 * w as f64, f.y as f64 * h as f64)
        };
        let pos_anh = |q: Pos2| {
            let (x, y) = ra_anh(q);
            (x as i64, y as i64)
        };
        let khung_hcn = |z: &Vung| z.khung_xoa(kich.0, kich.1, dpi as f64);
        let bon_goc = |k: &Hcn| [ra_man(k.x1, k.y1), ra_man(k.x2, k.y1), ra_man(k.x2, k.y2), ra_man(k.x1, k.y2)];
        let p = ui.painter().clone();
        // Khung nhận diện layout (vùng được bảo vệ khỏi xoá)
        if self.bo.tm.tuy_chon.nhan_dien {
            for hc in self.anh.get(&t).map(|a| a.ai.clone()).unwrap_or_default() {
                let q = bon_goc(&hc);
                p.add(Shape::convex_polygon(q.to_vec(), tk::NHAN_DIEN_NEN, Stroke::new(1.0, tk::NHAN_DIEN_VIEN)));
            }
        }
        // Vẽ vùng của công cụ Xóa ghim
        let chinh = self.bo.chinh();
        let mot = self.bo.chon.len() == 1;
        let cong_cu = self.cong_cu;
        let mut o_chinh = None;
        for c in self.vung_hien(t) {
            let Some(z) = self.bo.lay(c) else { continue };
            let Some(k) = khung_hcn(z) else { continue };
            let q = bon_goc(&k);
            let dang = self.bo.dang_chon(c);
            let (nen, vien, dut) = mau_vung(z, dang);
            let s = Stroke::new(if dang { 1.2 } else { 0.8 }, vien);
            p.add(Shape::convex_polygon(q.to_vec(), nen, if dut { Stroke::NONE } else { s }));
            if dut {
                vien_dut_diem(&p, &q, s);
            }
            let hop = Rect::from_points(&q);
            if Some(c) == chinh {
                o_chinh = Some(hop);
            }
            if dang {
                let ten = self.ten_vung(c);
                let g = p.layout_no_wrap(ten, font(10.5), Color32::WHITE);
                let o_nhan = Rect::from_min_size(egui::pos2(hop.left(), (hop.top() - g.size().y - 4.0).max(o.top())), g.size() + egui::vec2(8.0, 4.0));
                p.rect_filled(o_nhan, 2.0, vien);
                p.galley(o_nhan.min + egui::vec2(4.0, 2.0), g, Color32::WHITE);
            }
            if dang && mot && Some(c) == chinh {
                let duoc = canh_keo_duoc(z.vi_tri);
                let (x1, x2, y1, y2) = (k.x1, k.x2, k.y1, k.y2);
                let (cx, cy) = ((x1 + x2) / 2, (y1 + y2) / 2);
                let mut nam = Vec::new();
                for (co, x, y) in [(duoc.trai, x1, cy), (duoc.phai, x2, cy), (duoc.tren, cx, y1), (duoc.duoi, cx, y2)] {
                    if co {
                        nam.push(ra_man(x, y));
                    }
                }
                for (a, b, x, y) in [(duoc.trai, duoc.tren, x1, y1), (duoc.phai, duoc.tren, x2, y1), (duoc.trai, duoc.duoi, x1, y2), (duoc.phai, duoc.duoi, x2, y2)] {
                    if a && b {
                        nam.push(ra_man(x, y));
                    }
                }
                for q in nam {
                    let on = Rect::from_center_size(q, egui::vec2(tk::TAY_NAM, tk::TAY_NAM));
                    p.rect(on, 1.0, Color32::WHITE, Stroke::new(1.2, tk::TAY_NAM_VIEN), StrokeKind::Inside);
                }
            }
        }
        if let Some(hop) = o_chinh {
            self.thanh_noi(ui, t, hop, o);
        }
        let ph = ui.interact(o, ui.scope_id().with(("xg_trang", t)), Sense::click_and_drag());
        let shift = ctx.input(|i| i.modifiers.shift);
        let diem_dau = || ctx.input(|i| i.pointer.press_origin());
        // ----- Chế độ vẽ -----
        if let Some(loai) = self.ve {
            if ph.drag_started() {
                if let Some(q) = diem_dau().or(ph.interact_pointer_pos()) {
                    self.keo = Some(Keo::Moi { trang: t, dau: q });
                }
            }
            if let (Some(Keo::Moi { trang, dau }), Some(q)) = (self.keo.clone(), ctx.pointer_latest_pos()) {
                if trang == t {
                    // Hình chữ nhật trục của trang gốc đi qua 2 điểm con trỏ (trang xoay / nghiêng thì hiện quay theo)
                    let (tol_x, tol_y) = ((HUT_MEP / (ty * w)) as f64, (HUT_MEP / (ty * h)) as f64);
                    let diem = |q: Pos2| {
                        let f = bh.tu_man(q);
                        (hut_mep(f.x as f64, tol_x), hut_mep(f.y as f64, tol_y))
                    };
                    let (a, b) = (diem(dau), diem(q));
                    let (x1, y1, x2, y2) = (a.0.min(b.0), a.1.min(b.1), a.0.max(b.0), a.1.max(b.1));
                    let loai_hien = if loai == LoaiVung::Xoa && self.loc_trang == LocTrang::VoDoi { LoaiVung::VoDoi } else { loai };
                    let (nen, vien, dut) = mau_ve_moi(loai_hien);
                    let g = |x: f64, y: f64| bh.ra_man(Pos2::new(x as f32, y as f32));
                    let q4 = [g(x1, y1), g(x2, y1), g(x2, y2), g(x1, y2)];
                    p.add(Shape::convex_polygon(q4.to_vec(), nen, if dut { Stroke::NONE } else { Stroke::new(1.0, vien) }));
                    if dut {
                        vien_dut_diem(&p, &q4, Stroke::new(1.0, vien));
                    }
                    self.goi_y_co(ctx, q, (x2 - x1) as f32, (y2 - y1) as f32);
                    if ph.drag_stopped() || !ctx.input(|i| i.pointer.primary_down()) {
                        self.keo = None;
                        self.them_ve((x1, y1, x2 - x1, y2 - y1), t);
                    }
                }
            }
            ph.on_hover_cursor(egui::CursorIcon::Crosshair);
            return;
        }
        // ----- Chọn / kéo -----
        let bat_px = (BAT_CANH / ty.max(1e-3)) as f64;
        let canh_tai = |z: &Vung, q: Pos2| -> Option<Canh> {
            let k = khung_hcn(z)?;
            let (qx, qy) = ra_anh(q);
            let (x1, x2, y1, y2) = (k.x1 as f64, k.x2 as f64, k.y1 as f64, k.y2 as f64);
            if qx < x1 - bat_px || qx > x2 + bat_px || qy < y1 - bat_px || qy > y2 + bat_px {
                return None;
            }
            let duoc = canh_keo_duoc(z.vi_tri);
            let c = Canh { trai: duoc.trai && (qx - x1).abs() <= bat_px, phai: duoc.phai && (qx - x2).abs() <= bat_px, tren: duoc.tren && (qy - y1).abs() <= bat_px, duoi: duoc.duoi && (qy - y2).abs() <= bat_px };
            (!c.than() || (z.vi_tri == ViTri::Tay && qx >= x1 && qx <= x2 && qy >= y1 && qy <= y2)).then_some(c)
        };
        let vung_chinh_trang = |s: &Self| s.bo.chinh().filter(|c| s.bo.lay(*c).is_some_and(|z| z.ap_trang.ap_dung(t) && hien_trong(s.cong_cu, z)));
        if let Some(q) = ph.hover_pos() {
            if self.keo.is_none() {
                let tim = vung_chinh_trang(self).and_then(|c| self.bo.lay(c)).and_then(|z| canh_tai(z, q).and_then(|cn| khung_hcn(z).map(|k| (k, cn))));
                if let Some((k, cn)) = tim {
                    ctx.set_cursor_icon(con_tro_canh(bh, &k, cn, (w, h)));
                }
            }
        }
        if ph.drag_started() {
            if let Some(q) = diem_dau().or(ph.interact_pointer_pos()) {
                self.bat_dau_keo(t, q, shift, &canh_tai);
            }
        }
        // Độ dời con trỏ so với `dau` tính theo điểm ảnh của trang gốc (đúng cả khi xoay / nghiêng)
        let doi_anh = |q: Pos2, dau: Pos2| {
            let (a, b) = (ra_anh(q), ra_anh(dau));
            (a.0 - b.0, a.1 - b.1)
        };
        match self.keo.clone() {
            Some(Keo::Vung { trang, chon, canh, goc, dau }) if trang == t => {
                if let Some(q) = ctx.pointer_latest_pos() {
                    if ph.dragged() {
                        let moi = keo_vung(&goc, canh, doi_anh(q, dau), (w as f64, h as f64), dpi as f64);
                        if self.bo.lay(chon) != Some(&moi) {
                            if let Some(v) = self.bo.lay_mut(chon) {
                                *v = moi.clone();
                            }
                            self.bo.sua_chon();
                        }
                        if let Some(k) = khung_hcn(&moi) {
                            let hop = Rect::from_points(&bon_goc(&k));
                            self.goi_y_co(ctx, q, hop.width() / o.width(), hop.height() / o.height());
                        }
                    }
                }
                if ph.drag_stopped() {
                    self.keo = None;
                }
            }
            Some(Keo::Nhom { trang, goc, dau }) if trang == t => {
                if let (Some(q), true) = (ctx.pointer_latest_pos(), ph.dragged()) {
                    let d = doi_anh(q, dau);
                    for (c, g) in &goc {
                        let moi = keo_vung(g, Canh::default(), d, (w as f64, h as f64), dpi as f64);
                        if let Some(v) = self.bo.lay_mut(*c) {
                            *v = moi;
                        }
                    }
                    self.bo.sua_chon();
                }
                if ph.drag_stopped() {
                    self.keo = None;
                }
            }
            Some(Keo::Quet { trang, dau, them }) if trang == t => {
                if let Some(q) = ctx.pointer_latest_pos() {
                    let r = Rect::from_two_pos(dau.clamp(o.min, o.max), q.clamp(o.min, o.max));
                    let cat = q.x < dau.x;
                    if cat {
                        p.rect_filled(r, 0.0, tk::QUET_CROSSING_NEN);
                        vien_dut(&p, r, Stroke::new(1.0, tk::QUET_CROSSING_VIEN));
                    } else {
                        p.rect_filled(r, 0.0, tk::QUET_WINDOW_NEN);
                        p.rect_stroke(r, 0.0, Stroke::new(1.0, tk::QUET_WINDOW_VIEN), StrokeKind::Inside);
                    }
                    if ph.drag_stopped() || !ctx.input(|i| i.pointer.primary_down()) {
                        self.keo = None;
                        if r.width().max(r.height()) < QUET_TOI_THIEU {
                            if !them {
                                self.bo.chon.clear();
                            }
                        } else {
                            // Khung quét trên màn → hộp bao trong toạ độ trang gốc
                            let g = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()].map(pos_anh);
                            let hcn = Hcn { x1: g.iter().map(|x| x.0).min().unwrap_or(0), y1: g.iter().map(|x| x.1).min().unwrap_or(0), x2: g.iter().map(|x| x.0).max().unwrap_or(0), y2: g.iter().map(|x| x.1).max().unwrap_or(0) };
                            let mut ds = self.bo.quet(t, hcn, cat, kich, dpi as f64);
                            ds.retain(|c| self.bo.lay(*c).is_some_and(|z| hien_trong(cong_cu, z)));
                            if them {
                                self.bo.chon_them(ds);
                            } else {
                                self.bo.chon = ds;
                            }
                        }
                    }
                }
            }
            _ => {}
        }
        if ph.clicked() {
            if let Some(q) = ph.interact_pointer_pos() {
                match self.tim_hien(t, pos_anh(q), kich, dpi as f64) {
                    Some(c) if shift => self.bo.chon_dao(c),
                    Some(c) => self.bo.chon_mot(Some(c)),
                    None => {
                        // Chỗ trống trên trang Gốc: bỏ chọn vùng và chọn trang (Ctrl / Cmd thêm / bỏ, Shift dải)
                        let (ctrl, shift) = ctx.input(|i| (i.modifiers.command, i.modifiers.shift));
                        if !shift && !ctrl {
                            self.bo.chon.clear();
                        }
                        self.bam_trang(t, crate::giao_dien::bo_chon::PhimPhu { ctrl, shift }, false);
                    }
                }
            }
        }
        if ph.secondary_clicked() {
            if let Some(q) = ph.interact_pointer_pos() {
                if let Some(c) = self.tim_hien(t, pos_anh(q), kich, dpi as f64) {
                    if !self.bo.dang_chon(c) {
                        self.bo.chon_mot(Some(c));
                    }
                }
            }
        }
        self.chuot_phai(&ph, t, bh, kich, dpi as f64);
    }

    /// Vùng áp cho trang `t` thuộc công cụ đang dùng (vùng của công cụ kia ẩn, không bắt chuột).
    pub(super) fn vung_hien(&self, t: u32) -> Vec<ChonVung> {
        let cc = self.cong_cu;
        self.bo.tat_ca().into_iter().filter(|c| self.bo.lay(*c).is_some_and(|z| z.ap_trang.ap_dung(t) && hien_trong(cc, z))).collect()
    }

    /// Vùng của công cụ đang dùng ở điểm ảnh `(px, py)` của trang `t`; vùng riêng / vẽ sau ưu tiên.
    pub(super) fn tim_hien(&self, t: u32, (px, py): (i64, i64), (w, h): (i64, i64), dpi: f64) -> Option<ChonVung> {
        let cc = self.cong_cu;
        // Thường gặp: vùng trên cùng tại điểm là vùng của công cụ đang dùng
        if let Some(c) = self.bo.tim(t, (px, py), (w, h), dpi).filter(|c| self.bo.lay(*c).is_some_and(|z| hien_trong(cc, z))) {
            return Some(c);
        }
        let trong = |z: &Vung| hien_trong(cc, z) && z.ap_trang.ap_dung(t) && z.khung_xoa(w, h, dpi).is_some_and(|k: Hcn| px >= k.x1 && px < k.x2 && py >= k.y1 && py < k.y2);
        if let Some(i) = self.bo.vf.vung.iter().rposition(trong) {
            return Some((true, i));
        }
        self.bo.tm.vung.iter().rposition(trong).map(|i| (false, i))
    }

    /// Bắt đầu kéo ở điểm `q`: tay nắm / thân vùng chính → đổi cỡ / di chuyển (nhiều vùng vẽ đang chọn → cả nhóm);
    /// trên 1 vùng khác → chọn rồi kéo; chỗ trống → khung quét.
    fn bat_dau_keo(&mut self, t: u32, q: Pos2, shift: bool, canh_tai: &dyn Fn(&Vung, Pos2) -> Option<Canh>) {
        let ap = |s: &Self, c: ChonVung| s.bo.lay(c).is_some_and(|z| z.ap_trang.ap_dung(t) && hien_trong(s.cong_cu, z));
        let chinh = self.bo.chinh().filter(|c| ap(self, *c));
        let tren_chinh = chinh.and_then(|c| self.bo.lay(c).and_then(|z| canh_tai(z, q)).map(|canh| (c, canh)));
        let (c, canh) = match tren_chinh {
            Some(x) => x,
            None => {
                // Vùng trên cùng tại điểm bấm (vùng riêng / vẽ sau ưu tiên)
                let tim = self.bo.tat_ca().into_iter().rev().find(|c| ap(self, *c) && self.bo.lay(*c).is_some_and(|z| canh_tai(z, q).is_some_and(|x| x.than()) || (z.vi_tri != ViTri::Tay && canh_tai(z, q).is_some())));
                match tim {
                    Some(c) => {
                        if shift {
                            self.bo.chon_them([c]);
                        } else if !self.bo.dang_chon(c) {
                            self.bo.chon_mot(Some(c));
                        }
                        let canh = self.bo.lay(c).and_then(|z| canh_tai(z, q)).unwrap_or_default();
                        (c, canh)
                    }
                    None => {
                        self.keo = Some(Keo::Quet { trang: t, dau: q, them: shift });
                        return;
                    }
                }
            }
        };
        let z = self.bo.lay(c).cloned();
        let Some(z) = z else { return };
        // Góc / cạnh có sẵn chỉ đổi cỡ, không di chuyển thân
        if canh.than() && z.vi_tri != ViTri::Tay {
            return;
        }
        self.bo.ghi_buoc();
        let nhom: Vec<(ChonVung, Vung)> = self.bo.chon.iter().filter(|x| ap(self, **x)).filter_map(|x| self.bo.lay(*x).filter(|v| v.vi_tri == ViTri::Tay).map(|v| (*x, v.clone()))).collect();
        self.keo = if canh.than() && nhom.len() > 1 { Some(Keo::Nhom { trang: t, goc: nhom, dau: q }) } else { Some(Keo::Vung { trang: t, chon: c, canh, goc: z, dau: q }) };
    }

    // ---------------- Crop ----------------

    /// Khung giữ có hiệu lực ở trang `t` (đúng khung mà lõi dùng): mức Trang chọn > Lẻ / Chẵn > Mọi trang, cùng mức
    /// thì khung đứng sau.
    pub(super) fn giu_hieu_luc(&self, t: u32) -> Option<ChonVung> {
        let mut thang: Option<(u8, ChonVung)> = None;
        for c in self.bo.tat_ca() {
            let Some(z) = self.bo.lay(c) else { continue };
            if z.loai == LoaiVung::Giu && z.vi_tri == ViTri::Tay && z.ap_trang.ap_dung(t) {
                let m = muc_pham_vi(z.ap_trang);
                if thang.is_none_or(|(mm, _)| m >= mm) {
                    thang = Some((m, c));
                }
            }
        }
        thang.map(|x| x.1)
    }

    /// Khổ giấy (mm) của Frame ▾ theo chiều đang hiển thị của trang `t`: trang xoay 90° / 270° thì đổi rộng ↔ cao
    /// (A4 dọc trên trang đang nằm ngang ra khung A4 ngang phủ vừa trang); `None` = tự do.
    fn kho_cat_mm(&self, t: u32) -> Option<(f32, f32)> {
        let doi_chieu = self.bd_hien.get(t as usize).is_some_and(|b| b.xoay % 180 != 0);
        self.kho_cat.mm().map(|(w, h)| if doi_chieu { (h, w) } else { (w, h) })
    }

    /// Tỉ lệ rộng / cao (theo tỉ lệ trang đã xoay) mà Frame ▾ khoá cho khung giữ ở trang `t`; `None` = tự do.
    fn ty_khoa(&self, t: u32) -> Option<f64> {
        self.kho_cat_mm(t).map(|mm| ty_le_khung(mm, self.kho_hien(t)))
    }

    /// Cỡ ra (mm) và tên khổ giấy (nếu khớp ±1 mm) của khung `rong × cao` (tỉ lệ) trên trang `t`.
    pub(super) fn kho_ra_khung(&self, t: u32, rong: f64, cao: f64) -> ((u32, u32), Option<&'static str>) {
        let (w, h) = khung_ra_mm(rong, cao, self.kho_hien(t));
        ((w.round() as u32, h.round() as u32), ten_kho_giay(w, h))
    }

    /// Chữ cỡ ra cho gợi ý / thanh nổi: "210×297 mm" kèm tên khổ khi khớp.
    fn chu_kho_ra(&self, t: u32, rong: f64, cao: f64) -> String {
        let ((w, h), ten) = self.kho_ra_khung(t, rong, cao);
        match ten {
            Some(ten) => format!("{w}×{h} mm · {ten}"),
            None => format!("{w}×{h} mm"),
        }
    }

    /// Đổi Frame ▾ → áp ngay vào khung giữ đang có ở trang đang xem (đúng mm ở tỉ lệ thật của trang, to hơn trang thì
    /// thu, giữ tâm cũ); "Theo nội dung trang" tạo khung từ vùng nội dung dò được. Chưa có khung thì chỉ nhớ khổ cho
    /// lần vẽ tới.
    pub(super) fn ap_kho_cat(&mut self) {
        if self.kho_cat == self.kho_cat_da_ap {
            return;
        }
        self.kho_cat_da_ap = self.kho_cat;
        if self.cong_cu != CongCu::Crop || self.kho_trang.is_empty() {
            return;
        }
        let t = self.trang.min(self.kho_trang.len() as u32 - 1);
        let hien = self.giu_hieu_luc(t).and_then(|c| self.bo.lay(c).cloned());
        let khung = match self.kho_cat {
            KhoCat::TuDo => return,
            KhoCat::TheoNoiDung => match self.anh.get(&t).and_then(|a| a.noi_dung) {
                Some(k) => (k.x, k.y, k.rong, k.cao),
                None => {
                    self.bao("Chưa dò được nội dung trang này");
                    return;
                }
            },
            _ => {
                let (Some(z), Some(mm)) = (hien, self.kho_cat_mm(t)) else { return };
                let (fw, fh) = self.kho_hien(t);
                // Cỡ trang (mm) → khung đúng mm theo tỉ lệ trang
                let trang_mm = khung_ra_mm(1.0, 1.0, (fw, fh));
                let (w, h) = (mm.0 as f64 / trang_mm.0 as f64, mm.1 as f64 / trang_mm.1 as f64);
                let thu = (1.0 / w).min(1.0 / h).min(1.0);
                let (w, h) = (w * thu, h * thu);
                let (zx, zy, zr, zc) = self.khung_hien(t, &z);
                ((zx + zr / 2.0 - w / 2.0).clamp(0.0, 1.0 - w), (zy + zc / 2.0 - h / 2.0).clamp(0.0, 1.0 - h), w, h)
            }
        };
        let muc = self.muc();
        if self.co_the_ap(&muc) {
            self.bo.them_ve(khung_ve_goc(khung, self.xoay_trang_hien(t)), LoaiVung::Giu, &muc);
        }
    }

    /// Góc xoay (độ) của trang `t` đang hiển thị.
    fn xoay_trang_hien(&self, t: u32) -> u16 {
        self.bd_hien.get(t as usize).map_or(0, |b| b.xoay)
    }

    /// Khung giữ `z` (lưu theo trang gốc) theo trang `t` đã xoay như đang thấy: `(x, y, rộng, cao)`.
    pub(super) fn khung_hien(&self, t: u32, z: &Vung) -> (f64, f64, f64, f64) {
        xoay_khung((z.x, z.y, z.rong, z.cao), self.xoay_trang_hien(t))
    }

    /// Áp 1 bước kéo khung giữ: mỗi khung trong `goc` (chọn, bản lúc bắt đầu kéo, trang) đổi theo cùng độ dời
    /// (tỉ lệ trang đã xoay) và cùng cạnh; `khoa` = khoá tỉ lệ khổ của Frame ▾ (giữ Shift thì tự do). Kéo theo trang
    /// đang thấy rồi đổi ngược về toạ độ trang gốc để lưu.
    pub(super) fn dat_khung_keo(&mut self, canh: Canh, goc: &[(ChonVung, Vung, u32)], delta: (f64, f64), khoa: bool) {
        for (c, g, trang) in goc {
            let ty = if khoa { self.ty_khoa(*trang) } else { None };
            let xoay = self.xoay_trang_hien(*trang);
            let hien = keo_khung(self.khung_hien(*trang, g), canh, delta, ty);
            let (x, y, rong, cao) = khung_ve_goc(hien, xoay);
            if let Some(v) = self.bo.lay_mut(*c) {
                (v.x, v.y, v.rong, v.cao) = (x, y, rong, cao);
            }
        }
        self.bo.sua_chon();
    }

    /// Thôi nét đang kéo (Esc): vùng / khung trả về như trước lúc kéo. `true` nếu có nét đang kéo.
    pub(super) fn huy_keo(&mut self) -> bool {
        let Some(keo) = self.keo.take() else { return false };
        let tra: Vec<(ChonVung, Vung)> = match keo {
            Keo::Vung { chon, goc, .. } => vec![(chon, goc)],
            Keo::Nhom { goc, .. } => goc,
            Keo::Khung { goc, .. } => goc.into_iter().map(|(c, v, _)| (c, v)).collect(),
            Keo::Moi { .. } | Keo::Quet { .. } => Vec::new(),
        };
        for (c, v) in tra {
            if let Some(z) = self.bo.lay_mut(c) {
                *z = v;
            }
        }
        self.bo.sua_chon();
        true
    }

    fn lop_crop(&mut self, ui: &mut egui::Ui, t: u32, bh: &BienHinh, ctx: &egui::Context) {
        let o = bh.o;
        let bd = self.bd_hien.get(t as usize).copied().unwrap_or_default();
        let p = ui.painter().clone();
        // Rect trên màn của 1 khung theo tỉ lệ trang đã xoay
        let ra_man = |x: f64, y: f64, w: f64, h: f64| Rect::from_min_max(bh.ra_man_khung(Pos2::new(x as f32, y as f32)), bh.ra_man_khung(Pos2::new((x + w) as f32, (y + h) as f32)));
        let giu_man = bd.khung.map(|k| ra_man(k.x, k.y, k.rong, k.cao));
        if let Some(g) = giu_man {
            self.ve_phu_cat(ui, o, g);
        }
        let hl = self.giu_hieu_luc(t);
        let hl_man = hl.and_then(|c| self.bo.lay(c)).and(giu_man);
        if let (Some(r), Some(c)) = (hl_man, hl) {
            let dang = self.bo.dang_chon(c);
            let s = Stroke::new(if dang { 2.0 } else { 1.5 }, XANH_KHUNG);
            vien_dut(&p, r, s);
            for q in [r.left_top(), r.center_top(), r.right_top(), r.left_center(), r.right_center(), r.left_bottom(), r.center_bottom(), r.right_bottom()] {
                p.rect(Rect::from_center_size(q, egui::vec2(tk::TAY_NAM, tk::TAY_NAM)), 1.0, XANH_KHUNG, Stroke::new(1.0, Color32::WHITE), StrokeKind::Inside);
            }
            if dang {
                self.thanh_noi(ui, t, r, o);
            }
        }
        let ph = ui.interact(o, ui.scope_id().with(("xg_trang", t)), Sense::click_and_drag());
        let (shift, q_nay) = (ctx.input(|i| i.modifiers.shift), ctx.pointer_latest_pos());
        let diem_dau = || ctx.input(|i| i.pointer.press_origin()).or(ph.interact_pointer_pos());
        let canh_o = |r: Rect, q: Pos2| -> Option<Canh> {
            if !r.expand(BAT_CANH).contains(q) {
                return None;
            }
            let (dt, dp, dr, dd) = ((q.x - r.left()).abs(), (q.x - r.right()).abs(), (q.y - r.top()).abs(), (q.y - r.bottom()).abs());
            let c = Canh { trai: dt <= BAT_CANH && dt <= dp, phai: dp <= BAT_CANH && dp < dt, tren: dr <= BAT_CANH && dr <= dd, duoi: dd <= BAT_CANH && dd < dr };
            (!c.than() || r.contains(q)).then_some(c)
        };
        let khung_frac = |q: Pos2| {
            let f = bh.tu_man_khung(q);
            (f.x as f64, f.y as f64)
        };
        // ----- Vẽ khung giữ mới -----
        if self.ve == Some(LoaiVung::Giu) {
            if ph.drag_started() {
                if let Some(q) = diem_dau() {
                    self.keo = Some(Keo::Moi { trang: t, dau: q });
                }
            }
            if let (Some(Keo::Moi { trang, dau }), Some(q)) = (self.keo.clone(), q_nay) {
                if trang == t {
                    let (a, b) = (khung_frac(dau), khung_frac(q));
                    let (a, b) = ((a.0.clamp(0.0, 1.0), a.1.clamp(0.0, 1.0)), (b.0.clamp(0.0, 1.0), b.1.clamp(0.0, 1.0)));
                    let ty = if shift { None } else { self.ty_khoa(t) };
                    let (x, y, w, h) = ve_khung(a, b, ty);
                    let r = ra_man(x, y, w, h);
                    p.rect_filled(r, 0.0, Color32::from_rgba_unmultiplied(26, 115, 232, 24));
                    vien_dut(&p, r, Stroke::new(1.5, XANH_KHUNG));
                    self.goi_y_chu(ctx, q, &self.chu_kho_ra(t, w, h));
                    if ph.drag_stopped() || !ctx.input(|i| i.pointer.primary_down()) {
                        self.keo = None;
                        if w >= KHUNG_TOI_THIEU && h >= KHUNG_TOI_THIEU {
                            self.them_ve((x, y, w, h), t);
                            // Vẽ xong về chế độ sửa: kéo trong = di chuyển, mép / nút = đổi cỡ
                            self.ve = None;
                        }
                    }
                }
            }
            ph.on_hover_cursor(egui::CursorIcon::Crosshair);
            return;
        }
        // ----- Sửa khung giữ hiệu lực -----
        if let (Some(r), Some(c)) = (hl_man, hl) {
            if let (Some(q), true) = (ph.hover_pos(), self.keo.is_none()) {
                if let Some(cn) = canh_o(r, q) {
                    ctx.set_cursor_icon(con_tro_khung(cn));
                }
            }
            if ph.drag_started() {
                if let Some(q) = diem_dau() {
                    if let Some(cn) = canh_o(r, q) {
                        self.bat_dau_keo_khung(t, c, cn, q);
                    }
                }
            }
            if let (Some(Keo::Khung { trang, canh, goc, dau }), Some(q)) = (self.keo.clone(), q_nay) {
                if trang == t && ph.dragged() {
                    let (rong, cao) = (bh.k * o.width(), bh.k * o.height());
                    let delta = (((q.x - dau.x) / rong.max(1.0)) as f64, ((q.y - dau.y) / cao.max(1.0)) as f64);
                    self.dat_khung_keo(canh, &goc, delta, !shift);
                    if let Some(v) = self.bo.lay(c) {
                        let (_, _, rong, cao) = self.khung_hien(t, v);
                        let chu = self.chu_kho_ra(t, rong, cao);
                        self.goi_y_chu(ctx, q, &chu);
                    }
                }
                if trang == t && ph.drag_stopped() {
                    self.keo = None;
                }
            }
        } else if self.keo.is_some() && ph.drag_stopped() {
            self.keo = None;
        }
        if ph.clicked() {
            if let Some(q) = ph.interact_pointer_pos() {
                match (hl_man, hl) {
                    (Some(r), Some(c)) if canh_o(r, q).is_some() => self.bo.chon_mot(Some(c)),
                    _ => {
                        let (ctrl, shift) = ctx.input(|i| (i.modifiers.command, i.modifiers.shift));
                        if !shift && !ctrl {
                            self.bo.chon.clear();
                        }
                        self.bam_trang(t, crate::giao_dien::bo_chon::PhimPhu { ctrl, shift }, false);
                    }
                }
            }
        }
        self.chuot_phai(&ph, t, bh, (0, 0), 0.0);
    }

    /// Bắt đầu kéo khung giữ `c` của trang `t` ở điểm màn `q`. Khung là khung riêng của 1 trang trong lựa chọn nhiều
    /// trang → các khung riêng của những trang chọn khác kéo theo cùng độ dời.
    fn bat_dau_keo_khung(&mut self, t: u32, c: ChonVung, canh: Canh, q: Pos2) {
        let Some(chinh) = self.bo.lay(c).cloned() else { return };
        self.bo.ghi_buoc();
        let mut nhom = vec![(c, chinh.clone(), t)];
        if matches!(chinh.ap_trang, ApTrang::MotTrang(_)) && self.chon_trang.nhieu() && self.chon_trang.co(t) {
            for u in self.ds_trang_chon().into_iter().filter(|u| *u != t) {
                let tim = self.bo.vf.vung.iter().position(|z| z.loai == LoaiVung::Giu && z.vi_tri == ViTri::Tay && z.ap_trang == ApTrang::MotTrang(u));
                if let Some(i) = tim {
                    nhom.push(((true, i), self.bo.vf.vung[i].clone(), u));
                }
            }
        }
        // Khung chính chọn sau cùng (vùng chính của thanh nổi)
        self.bo.chon = nhom.iter().skip(1).map(|x| x.0).chain([c]).collect();
        self.keo = Some(Keo::Khung { trang: t, canh, goc: nhom, dau: q });
    }

    /// Phần bị cắt (ô trang `o` trừ phần giữ `giu`): phủ hồng + lưới ô / caro chéo theo Cấu hình, viền trắng mép phần giữ.
    fn ve_phu_cat(&self, ui: &egui::Ui, o: Rect, giu: Rect) {
        let p = ui.painter();
        let thay = p.clip_rect();
        for r in phan_bi_cat(o, giu) {
            p.rect_filled(r, 0.0, PHU_HONG);
            let thay_r = r.intersect(thay);
            if thay_r.width() <= 0.0 || thay_r.height() <= 0.0 {
                continue;
            }
            let net = match self.cfg.kieu_bo {
                KieuBo::LuoiO => luoi_o(thay_r, BUOC_LUOI_O, o.min),
                KieuBo::CaroCheo => caro_cheo(thay_r, BUOC_CARO, o.min),
            };
            let s = Stroke::new(0.6, NET_HONG);
            p.extend(net.into_iter().map(|[a, b]| Shape::line_segment([a, b], s)));
        }
        p.rect_stroke(giu, 0.0, Stroke::new(1.5, Color32::WHITE), StrokeKind::Middle);
    }

    // ---------------- Thanh nổi, gợi ý, menu ----------------

    /// Thanh nổi nhỏ cạnh vùng chọn: tên · phạm vi · Mức xoá (vùng xoá / vô đối) hoặc "Khổ ra ≈ W×H mm" (khung giữ) ·
    /// ✕ xoá. `hop` = hộp bao của vùng trên màn, `o` = ô trang. Hiện ở trang đang xem (vùng riêng: ở trang của nó).
    fn thanh_noi(&mut self, ui: &mut egui::Ui, t: u32, hop: Rect, o: Rect) {
        let Some(c) = self.bo.chinh() else { return };
        let Some(z) = self.bo.lay(c).cloned() else { return };
        let rieng_trang = matches!(z.ap_trang, ApTrang::MotTrang(_));
        if !z.ap_trang.ap_dung(t) || !(rieng_trang || t == self.trang) || !ui.clip_rect().intersects(hop) {
            return;
        }
        let nhieu = self.bo.chon.len() > 1;
        let n_chon = self.so_trang_chon();
        let chon_ds = self.bo.chon.clone();
        // Đặt trên cùng bên phải ngoài vùng; sát mép trên trang thì lật xuống dưới, chật nữa thì vào trong
        let cao_uoc = 30.0;
        let (diem, neo) = if hop.top() - 6.0 - cao_uoc >= o.top() - 16.0 {
            (egui::pos2(hop.right(), hop.top() - 6.0), egui::Align2::RIGHT_BOTTOM)
        } else if hop.bottom() + 6.0 + cao_uoc <= o.bottom() + 16.0 {
            (egui::pos2(hop.right(), hop.bottom() + 6.0), egui::Align2::RIGHT_TOP)
        } else {
            (egui::pos2(hop.right() - 10.0, hop.top() + 10.0), egui::Align2::RIGHT_TOP)
        };
        let mut xoa = false;
        let mut muc_moi = None;
        let ten = if nhieu { format!("{} vùng đang chọn", self.bo.chon.len()) } else if z.loai == LoaiVung::Giu { "Khung giữ".to_string() } else { self.ten_vung(c) };
        let pham_vi = ten_pham_vi(z.ap_trang);
        let them_trang = if !nhieu && matches!(z.ap_trang, ApTrang::MotTrang(_)) && n_chon > 1 && self.chon_trang.co(t) { format!(" · {n_chon} trang chọn") } else { String::new() };
        let kho_ra = (!nhieu && z.loai == LoaiVung::Giu).then(|| {
            let (_, _, rong, cao) = self.khung_hien(t, &z);
            self.chu_kho_ra(t, rong, cao)
        });
        let co_muc = !nhieu && matches!(z.loai, LoaiVung::Xoa | LoaiVung::VoDoi) && z.vi_tri == ViTri::Tay;
        let mut muc = z.muc;
        let mut buoc_moi = false;
        egui::Area::new(ui.scope_id().with(("xg_thanh_noi", t))).order(egui::Order::Foreground).fixed_pos(diem).pivot(neo).constrain_to(ui.clip_rect()).show(ui.ctx(), |ui| {
            egui::Frame::new().fill(Color32::WHITE).stroke(Stroke::new(1.0, tk::VIEN)).corner_radius(6).inner_margin(egui::Margin::symmetric(8, 3)).shadow(egui::Shadow { offset: [0, 2], blur: 6, spread: 0, color: Color32::from_black_alpha(40) }).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    ui.label(egui::RichText::new(&ten).font(super::widget::font_dam(tk::CHU_CO)).color(tk::CHU));
                    ui.label(egui::RichText::new(format!("· {pham_vi}{them_trang}")).font(font(tk::CHU_NHO)).color(tk::CHU_PHU));
                    if let Some(k) = &kho_ra {
                        ui.label(egui::RichText::new(format!("Khổ ra ≈ {k}")).font(font(tk::CHU_NHO)).color(Color32::from_rgb(0x17, 0x66, 0x3A)));
                    }
                    if co_muc {
                        ui.label(egui::RichText::new("Mức").font(font(tk::CHU_NHO)).color(tk::CHU_PHU));
                        ui.spacing_mut().slider_width = 64.0;
                        let r = ui.add(egui::Slider::new(&mut muc, 0..=100).show_value(true));
                        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, "Mức xoá"));
                        buoc_moi = r.drag_started() || (r.changed() && !r.dragged());
                        if muc != z.muc {
                            muc_moi = Some(muc);
                        }
                    }
                    if nut_x(ui, "Xoá vùng", "Xoá vùng (Delete) · Ctrl+Z để hoàn tác") {
                        xoa = true;
                    }
                });
            });
        });
        if let Some(m) = muc_moi {
            if buoc_moi {
                self.bo.ghi_buoc();
            }
            if let Some(v) = self.bo.lay_mut(c) {
                v.muc = m;
            }
            self.bo.sua_chon();
        }
        if xoa {
            let n = self.bo.xoa(&chon_ds);
            self.bao(format!("Đã xoá {n} vùng · Ctrl+Z để hoàn tác"));
        }
    }

    /// Nhãn cỡ "Rộng x% · Cao y%" cạnh con trỏ khi vẽ / kéo.
    fn goi_y_co(&self, ctx: &egui::Context, q: Pos2, rong: f32, cao: f32) {
        self.goi_y_chu(ctx, q, &format!("{:.0}% × {:.0}%", rong * 100.0, cao * 100.0));
    }

    /// Chú thích nhỏ cạnh con trỏ.
    fn goi_y_chu(&self, ctx: &egui::Context, q: Pos2, chu: &str) {
        egui::Area::new(egui::Id::unique("xg_goi_y_co")).order(egui::Order::Tooltip).fixed_pos(q + egui::vec2(14.0, 14.0)).interactable(false).show(ctx, |ui| {
            egui::Frame::new().fill(tk::NEN_TOOLTIP).corner_radius(3).inner_margin(egui::Margin::symmetric(6, 2)).show(ui, |ui| {
                ui.label(egui::RichText::new(chu).font(font(tk::CHU_NHO)).color(Color32::WHITE));
            });
        });
    }

    /// Chuột phải trên trang Gốc: nhớ góc / mép gần con trỏ (để menu đề nghị bật / tắt) rồi mở menu.
    fn chuot_phai(&mut self, ph: &egui::Response, t: u32, bh: &BienHinh, kich: (i64, i64), dpi: f64) {
        if ph.secondary_clicked() {
            if let Some(q) = ph.interact_pointer_pos() {
                // Xóa ghim: góc / cạnh theo trang gốc; Crop: cạnh theo trang đã xoay
                self.menu_vi_tri = (bien_hinh::vi_tri_gan(bh.tu_man(q), GAN_MEP), bien_hinh::canh_gan(bh.tu_man_khung(q), GAN_MEP));
                if !self.chon_trang.nhieu() {
                    self.trang = t;
                }
            }
        }
        ph.context_menu(|ui| self.menu_vung(ui, t, kich, dpi));
    }

    /// Menu chuột phải trên trang Gốc: mỗi dòng có biểu tượng đầu dòng; X / B / C / R bấm được khi menu mở.
    fn menu_vung(&mut self, ui: &mut egui::Ui, t: u32, kich: (i64, i64), dpi: f64) {
        ui.set_min_width(230.0);
        let muc = |ui: &mut egui::Ui, bt: &str, chu: &str, duoc: bool| {
            let anh = super::bieu_tuong::anh(bt, 14.0, 14.0);
            let anh = if duoc { anh } else { anh.tint(Color32::from_white_alpha(110)) };
            ui.add_enabled(duoc, egui::Button::image_and_text(anh, egui::RichText::new(chu).font(font(tk::CHU_CO))).frame(false).min_size(egui::vec2(0.0, 24.0))).clicked()
        };
        let phim = |ui: &egui::Ui, k: egui::Key| ui.input(|i| i.key_pressed(k) && !i.modifiers.command && !i.modifiers.alt);
        let crop = self.cong_cu == CongCu::Crop;
        if self.bo.chon.is_empty() {
            let (goc_canh, canh) = self.menu_vi_tri;
            ui.label(egui::RichText::new(format!("Trang {} · {}", t + 1, if crop { canh.or(goc_canh) } else { goc_canh }.map_or("giữa trang", |v| v.ten()).to_lowercase())).font(super::widget::font_dam(tk::CHU_CO)).color(tk::CHU_PHU));
            ui.separator();
            let co_ap = |s: &Self, v: ViTri, cat: bool| s.bo.co_vung(v, cat, t);
            let muc_ap = self.muc();
            if let (false, Some(v)) = (crop, goc_canh) {
                let ten = v.ten().to_lowercase();
                let dang = co_ap(self, v, false);
                if muc(ui, "m_ve_xoa", &format!("{} ghim {ten} (X)", if dang { "Bỏ xoá" } else { "Xoá" }), true) || phim(ui, egui::Key::X) {
                    self.bat_tat_co_san(v);
                    ui.close();
                }
            } else if muc(ui, "m_ve_xoa", "Xoá ghim vùng này (X)", true) || phim(ui, egui::Key::X) {
                self.chon_cong_cu(CongCu::XoaGhim);
                self.bat_ve(LoaiVung::Xoa);
                ui.close();
            }
            if muc(ui, "m_ve_bao", "Bảo vệ vùng này (B)", true) || phim(ui, egui::Key::B) {
                self.chon_cong_cu(CongCu::XoaGhim);
                self.bat_ve(LoaiVung::BaoVe);
                ui.close();
            }
            // Cắt bỏ mép gần nhất (dải mép của Crop); không gần mép → vẽ khung giữ
            if let Some(v) = canh {
                let ten = v.ten().to_lowercase();
                let dang = co_ap(self, v, true);
                if muc(ui, "m_ve_xoa", &format!("{} cắt mép {ten} (C)", if dang { "Bỏ" } else { "Bật" }), true) || phim(ui, egui::Key::C) {
                    if self.co_the_ap(&muc_ap) {
                        self.bo.bat_tat(v, true, &muc_ap, self.trang);
                    }
                    ui.close();
                }
            } else if muc(ui, "m_ve_xoa", "Crop: vẽ khung giữ… (C)", true) || phim(ui, egui::Key::C) {
                self.chon_cong_cu(CongCu::Crop);
                self.bat_ve(LoaiVung::Giu);
                ui.close();
            }
            ui.separator();
            let g = self.bo.bien_doi(t);
            ui.menu_button(egui::RichText::new(format!("Xoay · nghiêng  {}° · {}°", g.xoay, super::khung_trang::dinh_dang_do(g.nghieng))).font(font(tk::CHU_CO)), |ui| {
                if muc(ui, "m_trang", "Xoay phải 90° (R)", true) || phim(ui, egui::Key::R) {
                    self.xoay_chon(90);
                    ui.close();
                }
                if muc(ui, "m_trang", "Xoay trái 90°", true) {
                    self.xoay_chon(270);
                    ui.close();
                }
                if muc(ui, "m_trang", "Lật trang 180°", true) {
                    self.xoay_chon(180);
                    ui.close();
                }
                if muc(ui, "m_trang", "Đưa nghiêng về 0° (0)", g.nghieng != 0) {
                    let m = self.muc();
                    if self.co_the_ap(&m) {
                        self.bo.nghieng_ve_0(&m);
                    }
                    ui.close();
                }
            });
            ui.menu_button(egui::RichText::new(format!("Áp cho: {}", ten_loc(self.loc_hien()))).font(font(tk::CHU_CO)), |ui| {
                for (l, ten) in [(LocTrang::TatCa, "Mọi trang"), (LocTrang::Le, "Trang lẻ"), (LocTrang::Chan, "Trang chẵn"), (LocTrang::TrangChon, "Trang chọn")] {
                    let dang = self.loc_hien() == l;
                    if muc(ui, if dang { "m_chon" } else { "m_trang" }, ten, !dang) {
                        self.chon_loc_trang(l);
                        ui.close();
                    }
                }
            });
            ui.separator();
            if muc(ui, "m_chon_het", "Chọn tất cả (Ctrl+A)", !self.bo.tat_ca().is_empty()) {
                let cc = self.cong_cu;
                self.bo.chon = self.bo.tat_ca().into_iter().filter(|c| self.bo.lay(*c).is_some_and(|z| hien_trong(cc, z))).collect();
                ui.close();
            }
            let ve = self.bo.moi_vung_ve_cua(self.cong_cu);
            if muc(ui, "m_xoa", "Xoá hết vùng vẽ…", !ve.is_empty()) {
                self.xac_nhan_xoa = Some(ve);
                ui.close();
            }
        } else {
            let tieu_de = if self.bo.chon.len() == 1 { self.bo.chinh().map(|c| self.ten_vung(c)).unwrap_or_default() } else { format!("{} vùng đang chọn", self.bo.chon.len()) };
            ui.label(egui::RichText::new(tieu_de).font(super::widget::font_dam(tk::CHU_CO)).color(tk::CHU_PHU));
            ui.separator();
            let chon = self.bo.chon.clone();
            let ve = if crop { self.bo.chi_vung_ve_cua(&chon, CongCu::Crop) } else { self.bo.chi_vung_ve(&chon) };
            if muc(ui, "m_xoa", &format!("Xóa vùng{} (Delete)", if ve.len() > 1 { format!(" ({})", ve.len()) } else { String::new() }), !ve.is_empty()) {
                let n = self.bo.xoa(&ve);
                self.bao(format!("Đã xoá {n} vùng · Ctrl+Z để hoàn tác"));
                ui.close();
            }
            if self.bo.chon.len() == 1 {
                let c = self.bo.chinh().expect("có vùng chọn");
                let z = self.bo.lay(c).cloned();
                if let Some(z) = z {
                    let la_ve = z.vi_tri == ViTri::Tay && !z.loai.la_cat();
                    let doi = if z.loai == LoaiVung::BaoVe { "Đổi thành vùng xoá" } else { "Đổi thành vùng bảo vệ" };
                    if muc(ui, "m_doi", doi, la_ve) {
                        self.bo.doi_loai(c);
                        ui.close();
                    }
                    if muc(ui, "m_nhan_ban", "Nhân bản", !z.loai.la_cat()) {
                        if !self.bo.nhan_ban(c, kich, dpi) {
                            self.bao("Không nhân bản được (PDF chưa đọc được hoặc đã đủ số vùng)");
                        }
                        ui.close();
                    }
                    ui.separator();
                    ui.label(egui::RichText::new(format!("Áp cho: {}", ten_pham_vi(z.ap_trang))).font(font(tk::CHU_NHO)).color(tk::CHU_PHU));
                    let vo_doi = z.loai == LoaiVung::VoDoi;
                    for (ap, ten) in [(ApTrang::TatCa, "Mọi trang"), (ApTrang::Le, "Trang lẻ"), (ApTrang::Chan, "Trang chẵn"), (ApTrang::MotTrang(t), "Chỉ trang này")] {
                        let dang = z.ap_trang == ap;
                        if muc(ui, if dang { "m_chon" } else { "m_trang" }, ten, !dang) {
                            self.bo.doi_ap_trang(c, ap, vo_doi);
                            ui.close();
                        }
                    }
                }
            }
        }
        ui.separator();
        if muc(ui, "m_hoan_tac", "Hoàn tác (Ctrl+Z)", self.bo.co_hoan_tac()) {
            self.hoan_tac_chinh();
            ui.close();
        }
    }
}

/// Tên phạm vi trang của thanh công cụ (menu "Áp cho").
fn ten_loc(l: LocTrang) -> &'static str {
    match l {
        LocTrang::TatCa => "mọi trang",
        LocTrang::Le => "trang lẻ",
        LocTrang::Chan => "trang chẵn",
        LocTrang::TrangChon | LocTrang::VoDoi => "trang chọn",
    }
}
