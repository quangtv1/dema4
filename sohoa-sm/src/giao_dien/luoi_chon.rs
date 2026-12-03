//! Xử lý chuột trên lưới ô cùng cỡ kiểu Explorer: hover, nhấn chọn, Ctrl / Shift, kéo khung (sát mép tự cuộn),
//! bấm phải, bấm đúp. Không biết nghiệp vụ của ô: trả sự kiện để màn gọi đổi thành việc của mình.

use eframe::egui::{self, Color32, Pos2, Rect, Stroke, StrokeKind};

use super::bo_chon::{BoChon, BoCucLuoi, PhimPhu};

/// Nền khung kéo chọn và ô đang chọn.
pub(crate) const NEN_CHON: Color32 = Color32::from_rgb(0xCC, 0xE8, 0xFF);
/// Xanh nút / viền khung kéo chọn.
pub(crate) const XANH_NUT: Color32 = Color32::from_rgb(0x00, 0x67, 0xC0);

/// Đang giữ chuột trên 1 ô đã chọn (không phím phụ) để kéo trang đi chỗ khác — không quét chọn.
/// Chưa kéo quá ngưỡng thì thả chuột vẫn là bấm thường (thu vùng chọn về 1 ô).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct GiuTrang {
    /// Ô đang giữ.
    pub k: u32,
    /// Chỗ nhấn (toạ độ màn).
    pub dau: Pos2,
    /// Đã kéo quá ngưỡng.
    pub da_keo: bool,
}

/// Sự kiện kéo trang trong khung.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SuKienKeo {
    /// Đang kéo ô `k`.
    Dang(u32),
    /// Vừa thả chuột khi đang kéo ô `k` (chỗ thả = `vi_tri`).
    Tha(u32),
}

/// Kết quả xử lý chuột 1 khung trên lưới ô đều.
pub(crate) struct ChuotLuoi {
    pub hover: Option<u32>,
    /// Vừa nhấn chuột trái (để các nút nhỏ trên ô xử lý tiếp).
    pub nhan: bool,
    pub vi_tri: Option<Pos2>,
    pub bam_dup: Option<u32>,
    pub keo: Option<SuKienKeo>,
}

/// Chọn kiểu Explorer trên lưới ô đều (dùng chung cho mọi lưới trang): nhấn chọn ngay, kéo khung
/// (sát mép tự cuộn), thả, bấm phải chọn riêng ô chưa chọn, bấm đúp. `goc` = gốc toạ độ nội dung trên màn.
/// `giu`: `Some` = lưới cho kéo trang — nhấn (không Ctrl / Shift) lên ô **đã chọn** thì kéo các trang đã chọn đi
/// (kéo khung không chạy, sát mép cũng tự cuộn); nhấn ô chưa chọn hoặc chỗ trống vẫn kéo khung như cũ.
#[allow(clippy::too_many_arguments)]
pub(crate) fn chuot_luoi(ui: &egui::Ui, phan_hoi: &egui::Response, bc: &BoCucLuoi, goc: Pos2, vung_nhin: Rect, thu_tu: &[u32], chon: &mut BoChon, keo_tu: &mut Option<Pos2>, mut giu: Option<&mut Option<GiuTrang>>) -> ChuotLuoi {
    let n = thu_tu.len();
    let toa_do = |p: Pos2| p - goc.to_vec2();
    let o_tai = |p: Pos2| {
        let q = toa_do(p);
        bc.o_tai(q.x, q.y, n).map(|i| thu_tu[i])
    };
    let (nhan, giu_chuot, tha, vi_tri, phu) = ui.input(|i| (i.pointer.primary_pressed(), i.pointer.primary_down(), i.pointer.primary_released(), i.pointer.interact_pos(), PhimPhu { ctrl: i.modifiers.command, shift: i.modifiers.shift }));
    let canh_tren_duoi = |ui: &egui::Ui, p: Pos2| {
        if p.y > vung_nhin.bottom() - 28.0 {
            ui.scroll_with_delta(egui::vec2(0.0, -16.0));
        } else if p.y < vung_nhin.top() + 28.0 {
            ui.scroll_with_delta(egui::vec2(0.0, 16.0));
        }
    };
    if nhan && phan_hoi.hovered() {
        if let Some(p) = vi_tri {
            let o = o_tai(p);
            let keo_trang = giu.is_some() && !phu.ctrl && !phu.shift && o.is_some_and(|k| chon.co(k));
            chon.nhan(o, phu, thu_tu);
            match (&mut giu, o) {
                (Some(g), Some(k)) if keo_trang => {
                    **g = Some(GiuTrang { k, dau: p, da_keo: false });
                    *keo_tu = None;
                }
                _ => {
                    if let Some(g) = &mut giu {
                        **g = None;
                    }
                    *keo_tu = Some(toa_do(p));
                }
            }
        }
    }
    let mut keo = None;
    if let Some(g) = giu.as_deref_mut() {
        if let Some(h) = g.as_mut() {
            match vi_tri.filter(|_| giu_chuot) {
                Some(p) => {
                    if !h.da_keo && (p - h.dau).length() > 5.0 {
                        h.da_keo = true;
                        chon.huy_cho_tha();
                    }
                    if h.da_keo {
                        canh_tren_duoi(ui, p);
                        ui.ctx().request_repaint();
                        keo = Some(SuKienKeo::Dang(h.k));
                    }
                }
                // Chuột đã nhả mà không thấy sự kiện thả (mất tiêu điểm cửa sổ…): bỏ việc đang kéo
                None if !tha => *g = None,
                None => {}
            }
        }
        if tha {
            if let Some(h) = g.take() {
                if h.da_keo {
                    keo = Some(SuKienKeo::Tha(h.k));
                }
                chon.tha();
            }
        }
    }
    if let (Some(dau), true, Some(p)) = (*keo_tu, giu_chuot, vi_tri) {
        let cuoi = toa_do(p);
        if (cuoi - dau).length() > 5.0 {
            let ds: Vec<u32> = bc.o_giao_khung((dau.x, dau.y), (cuoi.x, cuoi.y), n).into_iter().map(|i| thu_tu[i]).collect();
            chon.keo(&ds);
            let khung = Rect::from_two_pos(dau + goc.to_vec2(), p);
            ui.painter().rect(khung, 0.0, NEN_CHON.gamma_multiply(0.4), Stroke::new(1.0, XANH_NUT), StrokeKind::Inside);
            canh_tren_duoi(ui, p);
            ui.ctx().request_repaint();
        }
    }
    if tha && keo_tu.is_some() {
        chon.tha();
        *keo_tu = None;
    }
    if phan_hoi.secondary_clicked() {
        if let Some(k) = phan_hoi.interact_pointer_pos().and_then(o_tai) {
            chon.bam_phai(k);
        }
    }
    let bam_dup = if phan_hoi.double_clicked() { phan_hoi.interact_pointer_pos().and_then(o_tai) } else { None };
    ChuotLuoi { hover: phan_hoi.hover_pos().and_then(o_tai), nhan, vi_tri, bam_dup, keo }
}
