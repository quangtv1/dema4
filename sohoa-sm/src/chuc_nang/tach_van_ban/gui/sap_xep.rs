//! Kéo thả trang để đổi thứ tự trong 1 hồ sơ (lưới tab Hồ sơ và tab Văn bản): tìm chỗ thả từ vị trí con trỏ,
//! kiểm chỗ thả hợp lệ, vẽ ảnh mờ đang kéo, vạch chèn / viền đổi chỗ, con trỏ báo được / không được thả.
//!
//! Chỗ thả theo bề ngang của ô dưới con trỏ: nửa giữa ô (25 %–75 %) = **đổi chỗ** với trang đó (chỉ khi kéo đúng 1
//! trang); mép trái ô / khe bên trái = **chèn trước** trang đó; mép phải ô / khe bên phải = **chèn sau**.

use eframe::egui::{self, Color32, CursorIcon, Painter, Pos2, Rect, Stroke, StrokeKind, TextureHandle};

use super::bang_trang::BangTrang;
use super::XANH_NUT;
use crate::giao_dien::anh_nho::ve_xoay_mau;
use crate::giao_dien::bo_chon::{BoChon, BoCucLuoi};
use crate::giao_dien::luoi_chon::SuKienKeo;

/// Chỗ thả (khoá = chỉ số trang trong bảng).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dich {
    /// Đổi chỗ với trang này.
    DoiCho(u32),
    /// Chèn ngay trước / sau trang này.
    Truoc(u32),
    Sau(u32),
}

impl Dich {
    pub fn trang(self) -> u32 {
        match self {
            Dich::DoiCho(k) | Dich::Truoc(k) | Dich::Sau(k) => k,
        }
    }
}

/// Vùng giữa ô được tính là đổi chỗ: từ 25 % tới 75 % bề ngang ô.
const GIUA_TU: f32 = 0.25;
const GIUA_DEN: f32 = 0.75;

/// Chỗ thả ứng với điểm (toạ độ nội dung lưới, gốc ở góc trên trái vùng ô) trong lưới `thu_tu`. Hàng ngoài phạm vi
/// kẹp vào hàng đầu / cuối; điểm sau ô cuối = chèn sau ô cuối. `mot_trang`: kéo đúng 1 trang (mới có đổi chỗ).
pub fn dich_tai(bc: &BoCucLuoi, x: f32, y: f32, thu_tu: &[u32], mot_trang: bool) -> Option<Dich> {
    let n = thu_tu.len();
    if n == 0 {
        return None;
    }
    let hang = ((y / bc.cao_hang()).floor().max(0.0) as usize).min(bc.so_hang(n) - 1);
    let buoc = bc.rong_o + bc.khe_x;
    let xx = x - bc.le_trai;
    let cot = ((xx / buoc).floor().max(0.0) as usize).min(bc.so_cot - 1);
    let mut ti_le = (xx - cot as f32 * buoc) / bc.rong_o;
    let mut i = hang * bc.so_cot + cot;
    if i >= n {
        (i, ti_le) = (n - 1, 1.0);
    }
    let k = thu_tu[i];
    Some(if ti_le < GIUA_TU {
        Dich::Truoc(k)
    } else if ti_le > GIUA_DEN {
        Dich::Sau(k)
    } else if mot_trang {
        Dich::DoiCho(k)
    } else if ti_le < 0.5 {
        Dich::Truoc(k)
    } else {
        Dich::Sau(k)
    })
}

/// Các trang đang kéo: trang đã chọn cùng hồ sơ với trang đang giữ `k` (theo thứ tự đang hiện). Trang chọn ở hồ sơ
/// khác không đi theo.
pub fn nhom_keo(b: &BangTrang, da_chon: &[u32], k: u32) -> Vec<u32> {
    let h = b.trang[k as usize].ho_so;
    da_chon.iter().copied().filter(|&x| b.trang[x as usize].ho_so == h).collect()
}

/// Chỗ thả có nhận được không: cùng hồ sơ với trang đang kéo, và không phải chính 1 trang trong nhóm kéo.
pub fn hop_le(b: &BangTrang, k: u32, nhom: &[u32], d: Dich) -> bool {
    let x = d.trang();
    b.trang[x as usize].ho_so == b.trang[k as usize].ho_so && !nhom.contains(&x)
}

/// Vạch chèn (xanh, dọc) ở khe bên trái / phải ô, hoặc viền sáng quanh ô sẽ đổi chỗ.
pub fn ve_dich(painter: &Painter, bc: &BoCucLuoi, goc: Pos2, thu_tu: &[u32], d: Dich, cao_anh: f32) {
    let Some(i) = thu_tu.iter().position(|&k| k == d.trang()) else { return };
    let o = Rect::from_min_size(goc + egui::Vec2::from(bc.goc_o(i)), egui::vec2(bc.rong_o, bc.cao_o));
    match d {
        Dich::DoiCho(_) => {
            painter.rect(o.expand(4.0), 2.0, XANH_NUT.gamma_multiply(0.12), Stroke::new(2.5, XANH_NUT), StrokeKind::Inside);
        }
        Dich::Truoc(_) | Dich::Sau(_) => {
            let x = if matches!(d, Dich::Truoc(_)) { o.left() - bc.khe_x / 2.0 } else { o.right() + bc.khe_x / 2.0 };
            let vach = Rect::from_min_max(egui::pos2(x - 1.5, o.top()), egui::pos2(x + 1.5, o.top() + cao_anh));
            painter.rect_filled(vach, 1.5, XANH_NUT);
            // Hai đầu vạch cho dễ thấy
            for y in [vach.top(), vach.bottom()] {
                painter.rect_filled(Rect::from_center_size(egui::pos2(x, y), egui::vec2(9.0, 3.0)), 1.5, XANH_NUT);
            }
        }
    }
}

/// Ảnh mờ của trang đang kéo đi theo con trỏ (nổi trên mọi thứ); kéo nhiều trang thì có số lượng ở góc.
pub fn ve_ma(ctx: &egui::Context, tex: Option<&TextureHandle>, goc_xoay: u16, con_tro: Pos2, rong: f32, so_trang: usize) {
    let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::NULL.with("keo_trang_ma")));
    let w = rong.clamp(56.0, 120.0);
    let hop = Rect::from_center_size(con_tro, egui::vec2(w, w * 1.414));
    let r = match tex {
        Some(t) => ve_xoay_mau(&painter, hop, t, goc_xoay, Color32::from_white_alpha(150)),
        None => {
            painter.rect_filled(hop, 0.0, Color32::from_gray(0xE6).gamma_multiply(0.6));
            hop
        }
    };
    painter.rect_stroke(r, 0.0, Stroke::new(1.5, XANH_NUT), StrokeKind::Outside);
    if so_trang > 1 {
        let tam = r.right_top();
        painter.circle_filled(tam, 11.0, XANH_NUT);
        painter.text(tam, egui::Align2::CENTER_CENTER, so_trang.to_string(), egui::FontId::proportional(crate::giao_dien::chu_de::co(12.0)), Color32::WHITE);
    }
}

/// Mọi việc của 1 khung khi đang kéo / vừa thả trang trong lưới: tìm chỗ thả, vẽ chỉ dẫn + ảnh mờ + con trỏ.
/// Trả `Some((trang kéo, chỗ thả trong lưới))` đúng khung vừa thả chuột (chỗ thả `None` = không nhận / ngoài lưới).
/// `ngoai_nhan`: con trỏ đang ở 1 chỗ nhận khác ngoài lưới (vd dòng văn bản ở cột trái) → con trỏ vẫn báo được thả.
#[allow(clippy::too_many_arguments)]
pub fn xu_ly(ui: &egui::Ui, painter: &Painter, b: &BangTrang, su_kien: SuKienKeo, bc: &BoCucLuoi, goc: Pos2, vung_nhin: Rect, thu_tu: &[u32], chon: &BoChon, vi_tri: Option<Pos2>, cao_anh: f32, tex: Option<&TextureHandle>, ngoai_nhan: bool) -> Option<(u32, Option<Dich>)> {
    let (SuKienKeo::Dang(k) | SuKienKeo::Tha(k)) = su_kien;
    let nhom = nhom_keo(b, &chon.theo_thu_tu(thu_tu), k);
    let dich = vi_tri
        .filter(|p| vung_nhin.contains(*p))
        .and_then(|p| dich_tai(bc, p.x - goc.x, p.y - goc.y, thu_tu, nhom.len() == 1))
        .filter(|&d| hop_le(b, k, &nhom, d));
    match su_kien {
        SuKienKeo::Dang(_) => {
            if let Some(d) = dich {
                ve_dich(painter, bc, goc, thu_tu, d, cao_anh);
            }
            ui.ctx().set_cursor_icon(if dich.is_some() || ngoai_nhan { CursorIcon::Grabbing } else { CursorIcon::NotAllowed });
            if let Some(p) = vi_tri {
                ve_ma(ui.ctx(), tex, b.trang[k as usize].sua.goc, p, bc.rong_o, nhom.len());
            }
            None
        }
        SuKienKeo::Tha(_) => Some((k, dich)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 3 cột, ô rộng 100 cao 150, khe ngang 20, khe dọc 30, lề trái 10: ô i ở x = 10 + 120·cột.
    fn bc() -> BoCucLuoi {
        BoCucLuoi { so_cot: 3, rong_o: 100.0, cao_o: 150.0, khe_x: 20.0, khe_y: 30.0, le_trai: 10.0 }
    }
    const DS: [u32; 7] = [10, 11, 12, 13, 14, 15, 16];

    #[test]
    fn giua_o_la_doi_cho_mep_va_khe_la_chen() {
        let bc = bc();
        // Ô 1 (hàng 0, cột 1) trải x 130..230
        assert_eq!(dich_tai(&bc, 180.0, 50.0, &DS, true), Some(Dich::DoiCho(11)), "giữa ô");
        assert_eq!(dich_tai(&bc, 140.0, 50.0, &DS, true), Some(Dich::Truoc(11)), "mép trái ô");
        assert_eq!(dich_tai(&bc, 225.0, 50.0, &DS, true), Some(Dich::Sau(11)), "mép phải ô");
        assert_eq!(dich_tai(&bc, 240.0, 50.0, &DS, true), Some(Dich::Sau(11)), "khe giữa ô 1 và 2 tính là sau ô 1");
        assert_eq!(dich_tai(&bc, 125.0, 50.0, &DS, true), Some(Dich::Sau(10)), "khe giữa ô 0 và 1 tính là sau ô 0");
        // Hàng 1: ô 3 (cột 0)
        assert_eq!(dich_tai(&bc, 60.0, 200.0, &DS, true), Some(Dich::DoiCho(13)));
        // Khe dọc giữa 2 hàng vẫn thuộc hàng trên
        assert_eq!(dich_tai(&bc, 60.0, 170.0, &DS, true), Some(Dich::DoiCho(10)));
    }

    #[test]
    fn keo_nhieu_trang_khong_doi_cho_chi_chen() {
        let bc = bc();
        assert_eq!(dich_tai(&bc, 160.0, 50.0, &DS, false), Some(Dich::Truoc(11)));
        assert_eq!(dich_tai(&bc, 190.0, 50.0, &DS, false), Some(Dich::Sau(11)));
    }

    #[test]
    fn ngoai_luoi_kep_vao_o_dau_cuoi() {
        let bc = bc();
        // Hàng cuối chỉ có ô 6 (cột 0): điểm ở cột 2 trống → chèn sau ô cuối
        assert_eq!(dich_tai(&bc, 300.0, 400.0, &DS, true), Some(Dich::Sau(16)));
        // Quá thấp: kẹp hàng cuối
        assert_eq!(dich_tai(&bc, 60.0, 9999.0, &DS, true), Some(Dich::DoiCho(16)));
        // Trước ô đầu
        assert_eq!(dich_tai(&bc, -50.0, -20.0, &DS, true), Some(Dich::Truoc(10)));
        assert_eq!(dich_tai(&bc, 0.0, 0.0, &[], true), None);
    }
}
