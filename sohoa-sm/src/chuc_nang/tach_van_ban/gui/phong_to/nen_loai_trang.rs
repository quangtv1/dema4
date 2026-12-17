//! Nền vùng ảnh theo loại trang (hộp Xem lớn và ô đang chọn trên lưới): màu nền + hoạ tiết icon lặp mờ tô bằng
//! painter, lát so le từng hàng. Nội dung "Aa" + vạch dòng · Index mã vạch + "NAMSAO-TACH" · Trắng chữ "blank".
//! Điểm cắt và ba loại Nghi đều là trang Nội dung nên dùng chung nền Nội dung, mỗi ô lát xen thêm 1 dấu hiệu đậm hơn:
//! Điểm cắt cái kéo xám như "Aa" · Nghi cắt kéo xanh lá + "?" · Nghi trắng "blank" + "?" · Nghi xoay "↻" + "?".

use eframe::egui::{self, vec2, Color32, FontId, Painter, Pos2, Rect, Shape, Stroke};

use crate::chuc_nang::tach_van_ban::core::nhan::Nhan;
use crate::chuc_nang::tach_van_ban::gui::bang_trang::TrangMeta;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoaiNen {
    NoiDung,
    Index,
    Trang,
    Split,
    NghiCat,
    NghiTrang,
    NghiXoay,
}

/// Hoạ tiết nền. Bốn loại sau là nền Nội dung xen dấu hiệu (`co_hoi` = thêm "?" cho loại còn nghi).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HoaTiet {
    ChuVaDong,
    MaVach,
    Blank,
    Keo { co_hoi: bool },
    BlankVaHoi,
    XoayVaHoi,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KieuNen {
    pub nen: Color32,
    /// Màu mực hoạ tiết nền (đã gồm độ mờ).
    pub muc: Color32,
    /// Màu dấu hiệu xen thêm (kéo, "?", "blank", "↻") — đậm hơn mực nền để nổi lên.
    pub dau: Color32,
    pub hoa_tiet: HoaTiet,
    /// Viền liền mảnh quanh nền (chỉ nền trắng cần, để tách khỏi nền hộp).
    pub vien: Option<Color32>,
    /// Cỡ ô lát (đơn vị prototype, trước khi nhân tỉ lệ).
    pub o_lat: (f32, f32),
}

const NEN_NOI_DUNG: Color32 = Color32::from_rgb(0xEE, 0xF0, 0xF3);
const O_LAT_NOI_DUNG: (f32, f32) = (112.0, 64.0);

fn mo(r: u8, g: u8, b: u8, do_ro: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(r, g, b, (do_ro * 255.0).round() as u8)
}

impl LoaiNen {
    /// Loại nền của 1 nhãn đã gán (xem trước nhãn chưa áp).
    pub fn tu_nhan(n: Nhan) -> Self {
        match n {
            Nhan::NoiDung => LoaiNen::NoiDung,
            Nhan::Index => LoaiNen::Index,
            Nhan::Trang => LoaiNen::Trang,
            // Điểm đầu cũng là trang nội dung mở đầu văn bản: cùng nền với Điểm cắt
            Nhan::Split | Nhan::Dau => LoaiNen::Split,
        }
    }

    /// Loại nền thật của trang: Nghi trắng / Nghi xoay / Nghi cắt chỉ khi còn cờ (nhãn nội dung, người chưa duyệt).
    pub fn tu_trang(t: &TrangMeta) -> Self {
        match t.nhan() {
            Nhan::NoiDung if t.nghi_trang() => LoaiNen::NghiTrang,
            Nhan::NoiDung if t.nghi_xoay().is_some() => LoaiNen::NghiXoay,
            Nhan::NoiDung if t.nghi_tach() => LoaiNen::NghiCat,
            n => Self::tu_nhan(n),
        }
    }
}

pub fn kieu(l: LoaiNen) -> KieuNen {
    let muc_nd = mo(0x3C, 0x3F, 0x44, 0.10);
    // Nền Nội dung + dấu hiệu màu `dau`
    let noi_dung = |hoa_tiet, dau| KieuNen { nen: NEN_NOI_DUNG, muc: muc_nd, dau, hoa_tiet, vien: None, o_lat: O_LAT_NOI_DUNG };
    let xanh_la = mo(0x1E, 0x8E, 0x3E, 0.45);
    match l {
        LoaiNen::NoiDung => noi_dung(HoaTiet::ChuVaDong, muc_nd),
        LoaiNen::Index => KieuNen { nen: Color32::from_rgb(0xDC, 0xEC, 0xFD), muc: mo(0x0B, 0x3D, 0x77, 0.12), dau: Color32::TRANSPARENT, hoa_tiet: HoaTiet::MaVach, vien: None, o_lat: (128.0, 70.0) },
        LoaiNen::Trang => KieuNen { nen: Color32::WHITE, muc: mo(0x3C, 0x3F, 0x44, 0.11), dau: Color32::TRANSPARENT, hoa_tiet: HoaTiet::Blank, vien: Some(Color32::from_rgb(0xD2, 0xD5, 0xDA)), o_lat: (120.0, 70.0) },
        LoaiNen::Split => noi_dung(HoaTiet::Keo { co_hoi: false }, muc_nd),
        LoaiNen::NghiCat => noi_dung(HoaTiet::Keo { co_hoi: true }, xanh_la),
        LoaiNen::NghiTrang => noi_dung(HoaTiet::BlankVaHoi, mo(0xB0, 0x84, 0x00, 0.45)),
        LoaiNen::NghiXoay => noi_dung(HoaTiet::XoayVaHoi, mo(0xE0, 0x7A, 0x10, 0.45)),
    }
}

/// Gốc từng ô lát phủ `r`: hàng lẻ lệch nửa ô (so le).
pub fn goc_o_lat(r: Rect, loai: LoaiNen, ti_le: f32) -> Vec<Pos2> {
    let (w, h) = kieu(loai).o_lat;
    let (w, h) = ((w * ti_le).max(4.0), (h * ti_le).max(4.0));
    let mut out = Vec::new();
    let mut hang = 0usize;
    let mut y = r.top();
    while y < r.bottom() {
        let mut x = r.left() - if hang % 2 == 1 { w / 2.0 } else { 0.0 };
        while x < r.right() {
            out.push(Pos2::new(x, y));
            x += w;
        }
        y += h;
        hang += 1;
    }
    out
}

/// Vẽ nền (màu + hoạ tiết lát + viền) kín `r`. `ti_le` 1.0 = cỡ prototype; ô lưới thu nhỏ dùng ~0.5.
pub fn ve_nen(painter: &Painter, r: Rect, loai: LoaiNen, ti_le: f32) {
    let k = kieu(loai);
    let p = painter.with_clip_rect(r.intersect(painter.clip_rect()));
    p.rect_filled(r, 0.0, k.nen);
    for o in goc_o_lat(r, loai, ti_le) {
        ve_mot_o(&p, o, k, ti_le);
    }
    if let Some(mau) = k.vien {
        p.rect_stroke(r.shrink(0.5), 0.0, Stroke::new(1.0, mau), egui::StrokeKind::Inside);
    }
}

/// Chữ nghiêng (xoay −12°; phông mặc định không có nghiêng) hoặc thẳng.
fn chu(p: &Painter, vi_tri: Pos2, s: &str, co: f32, mau: Color32, goc_do: f32, mono: bool) {
    if co < 3.5 {
        return;
    }
    let font = if mono { FontId::monospace(co) } else { FontId::proportional(co) };
    let galley = p.layout_no_wrap(s.to_string(), font, mau);
    p.add(egui::epaint::TextShape::new(vi_tri, galley, mau).with_angle(goc_do.to_radians()));
}

fn ve_mot_o(p: &Painter, o: Pos2, k: KieuNen, s: f32) {
    let pt = |x: f32, y: f32| o + vec2(x, y) * s;
    let net = |w: f32| Stroke::new((w * s).max(0.6), k.muc);
    // Nửa trên ô lát Nội dung: "Aa" + 2 vạch dòng
    let aa_tren = || {
        chu(p, pt(6.0, 6.0), "Aa", 16.0 * s, k.muc, 0.0, false);
        for (a, b) in [((34.0, 14.0), (104.0, 14.0)), ((34.0, 21.0), (84.0, 21.0))] {
            p.line_segment([pt(a.0, a.1), pt(b.0, b.1)], net(2.5));
        }
    };
    // "?" nhỏ, đậm hơn dấu hiệu để không lẫn với mực xám của nền
    let hoi = |x: f32| chu(p, pt(x, 36.5), "?", 12.5 * s, k.dau.gamma_multiply(1.7), 0.0, false);
    match k.hoa_tiet {
        HoaTiet::ChuVaDong => {
            aa_tren();
            chu(p, pt(62.0, 38.0), "Aa", 16.0 * s, k.muc, 0.0, false);
            for (a, b) in [((6.0, 46.0), (54.0, 46.0)), ((6.0, 53.0), (42.0, 53.0))] {
                p.line_segment([pt(a.0, a.1), pt(b.0, b.1)], net(2.5));
            }
        }
        HoaTiet::MaVach => {
            // Code 128 giả: các vạch rộng hẹp xen kẽ, 2 dải so le trong 1 ô
            const DAI_1: [(f32, f32); 14] = [(4.0, 1.0), (8.0, 3.0), (13.0, 1.0), (17.0, 1.0), (20.0, 2.0), (24.0, 3.0), (29.0, 1.0), (31.0, 1.0), (34.0, 2.0), (37.0, 2.0), (41.0, 2.0), (45.0, 2.0), (49.0, 2.0), (53.0, 3.0)];
            const DAI_2: [(f32, f32); 13] = [(68.0, 2.0), (72.0, 2.0), (76.0, 3.0), (80.0, 1.0), (83.0, 1.0), (85.0, 3.0), (91.0, 2.0), (96.0, 3.0), (102.0, 2.0), (107.0, 2.0), (110.0, 2.0), (114.0, 2.0), (117.0, 2.0)];
            for (x, w) in DAI_1 {
                p.rect_filled(Rect::from_min_size(pt(x, 6.0), vec2(w * s, 18.0 * s)), 0.0, k.muc);
            }
            for (x, w) in DAI_2 {
                p.rect_filled(Rect::from_min_size(pt(x, 40.0), vec2(w * s, 18.0 * s)), 0.0, k.muc);
            }
            chu(p, pt(4.0, 27.0), "NAMSAO-TACH", 6.0 * s, k.muc, 0.0, true);
            chu(p, pt(68.0, 61.0), "NAMSAO-TACH", 6.0 * s, k.muc, 0.0, true);
        }
        HoaTiet::Blank => {
            chu(p, pt(8.0, 12.0), "blank", 14.0 * s, k.muc, -12.0, false);
            chu(p, pt(66.0, 46.0), "blank", 14.0 * s, k.muc, -12.0, false);
        }
        // Bốn loại dưới: nửa trên là Nội dung, nửa dưới là dấu hiệu của loại (hàng so le nên dấu hiệu xen giữa các "Aa")
        HoaTiet::Keo { co_hoi } => {
            aa_tren();
            keo(p, pt(if co_hoi { 40.0 } else { 46.0 }, 36.0), 0.28 * s, k.dau);
            if co_hoi {
                hoi(62.0);
            }
        }
        HoaTiet::BlankVaHoi => {
            aa_tren();
            chu(p, pt(22.0, 43.0), "blank", 15.0 * s, k.dau, -12.0, false);
            hoi(64.0);
        }
        HoaTiet::XoayVaHoi => {
            aa_tren();
            xoay_lai(p, pt(48.0, 47.0), 11.0 * s, k.dau, s);
            hoi(64.0);
        }
    }
}

/// Cái kéo: 2 vòng + 2 lưỡi bắt chéo (hệ toạ độ 64 × 64 nhân `s`).
fn keo(p: &Painter, o: Pos2, s: f32, mau: Color32) {
    let pt = |x: f32, y: f32| o + vec2(x, y) * s;
    let net = Stroke::new((7.0 * s).max(0.6), mau);
    p.circle_stroke(pt(12.0, 14.0), 11.0 * s, net);
    p.circle_stroke(pt(12.0, 50.0), 11.0 * s, net);
    p.line_segment([pt(21.0, 19.0), pt(62.0, 46.0)], net);
    p.line_segment([pt(21.0, 45.0), pt(62.0, 18.0)], net);
}

/// "↻" bằng nét vẽ (phông mặc định không chắc có ký tự này): cung 300° + đầu mũi tên.
fn xoay_lai(p: &Painter, tam: Pos2, ban_kinh: f32, mau: Color32, s: f32) {
    let net = Stroke::new((2.6 * s).max(0.8), mau);
    let goc = |d: f32| {
        let a = d.to_radians();
        (tam + vec2(a.cos(), a.sin()) * ban_kinh, vec2(-a.sin(), a.cos()))
    };
    let diem: Vec<Pos2> = (0..=24).map(|i| goc(-60.0 + 300.0 * i as f32 / 24.0).0).collect();
    p.add(Shape::line(diem, net));
    let (mui, tiep) = goc(240.0);
    let phap = vec2(-tiep.y, tiep.x);
    let (dai, rong) = (5.0 * s, 4.0 * s);
    p.add(Shape::convex_polygon(vec![mui + tiep * dai, mui + phap * rong, mui - phap * rong], mau, Stroke::NONE));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chuc_nang::tach_van_ban::core::phan_tich::NhanTuDong;
    use crate::chuc_nang::tach_van_ban::gui::bang_trang::Sua;

    fn trang(nhan: Nhan, nghi_trang: bool, nghi_xoay: Option<u16>, tay: Option<Nhan>) -> TrangMeta {
        TrangMeta { ho_so: 0, so: 1, dung_luong: 1, rong: 595.0, cao: 842.0, dau_dai: false, tu_dong: Some(NhanTuDong { nhan, nghi_trang, nghi_xoay, nghi_tach: false }), sua: Sua { tay, ..Sua::default() } }
    }

    #[test]
    fn loai_nen_theo_trang_va_cac_co_nghi() {
        assert_eq!(LoaiNen::tu_trang(&trang(Nhan::NoiDung, false, None, None)), LoaiNen::NoiDung);
        assert_eq!(LoaiNen::tu_trang(&trang(Nhan::Index, false, None, None)), LoaiNen::Index);
        assert_eq!(LoaiNen::tu_trang(&trang(Nhan::Trang, false, None, None)), LoaiNen::Trang);
        assert_eq!(LoaiNen::tu_trang(&trang(Nhan::NoiDung, false, None, Some(Nhan::Split))), LoaiNen::Split);
        assert_eq!(LoaiNen::tu_trang(&trang(Nhan::NoiDung, true, None, None)), LoaiNen::NghiTrang);
        assert_eq!(LoaiNen::tu_trang(&trang(Nhan::NoiDung, false, Some(90), None)), LoaiNen::NghiXoay);
        // Người đã gán nhãn thì hết nghi
        assert_eq!(LoaiNen::tu_trang(&trang(Nhan::NoiDung, true, None, Some(Nhan::Trang))), LoaiNen::Trang);
    }

    #[test]
    fn kieu_dung_hoa_tiet_mau_va_vien_tung_loai() {
        let ds = [
            (LoaiNen::NoiDung, HoaTiet::ChuVaDong, false),
            (LoaiNen::Index, HoaTiet::MaVach, false),
            (LoaiNen::Trang, HoaTiet::Blank, true),
            (LoaiNen::Split, HoaTiet::Keo { co_hoi: false }, false),
            (LoaiNen::NghiCat, HoaTiet::Keo { co_hoi: true }, false),
            (LoaiNen::NghiTrang, HoaTiet::BlankVaHoi, false),
            (LoaiNen::NghiXoay, HoaTiet::XoayVaHoi, false),
        ];
        for (l, ht, co_vien) in ds {
            let k = kieu(l);
            assert_eq!(k.hoa_tiet, ht, "{l:?}");
            assert_eq!(k.vien.is_some(), co_vien, "{l:?}");
            // Hoạ tiết nền mờ ~8–12 % (alpha 20–36 / 255), nền đặc
            assert!((20..=40).contains(&k.muc.a()), "{l:?} alpha {}", k.muc.a());
            assert_eq!(k.nen.a(), 255);
        }
        // Điểm cắt và ba loại Nghi dùng chung nền Nội dung; dấu hiệu của loại Nghi đậm hơn mực nền, kéo Điểm cắt
        // cùng mực xám với "Aa"
        for l in [LoaiNen::Split, LoaiNen::NghiCat, LoaiNen::NghiTrang, LoaiNen::NghiXoay] {
            assert_eq!(kieu(l).nen, kieu(LoaiNen::NoiDung).nen, "{l:?}");
        }
        for l in [LoaiNen::NghiCat, LoaiNen::NghiTrang, LoaiNen::NghiXoay] {
            assert!(kieu(l).dau.a() > kieu(l).muc.a(), "{l:?}");
        }
        assert_eq!(kieu(LoaiNen::Split).dau, kieu(LoaiNen::Split).muc);
        assert_ne!(kieu(LoaiNen::Index).nen, kieu(LoaiNen::NoiDung).nen);
        assert_eq!(kieu(LoaiNen::Trang).nen, Color32::WHITE);
    }

    #[test]
    fn o_lat_phu_kin_vung_va_hang_le_lech_nua_o() {
        let r = Rect::from_min_size(Pos2::new(10.0, 20.0), vec2(300.0, 200.0));
        for l in [LoaiNen::NoiDung, LoaiNen::Index, LoaiNen::Trang, LoaiNen::Split, LoaiNen::NghiCat, LoaiNen::NghiTrang, LoaiNen::NghiXoay] {
            let (w, h) = kieu(l).o_lat;
            let go = goc_o_lat(r, l, 1.0);
            assert!(!go.is_empty());
            assert!(go.iter().any(|p| p.x <= r.left() && p.y <= r.top()), "{l:?}: phủ góc trên trái");
            let hang_1: Vec<f32> = go.iter().filter(|p| (p.y - r.top()).abs() < 0.01).map(|p| p.x).collect();
            let hang_2: Vec<f32> = go.iter().filter(|p| (p.y - (r.top() + h)).abs() < 0.01).map(|p| p.x).collect();
            assert!((hang_1[0] - r.left()).abs() < 0.01);
            assert!((hang_2[0] - (r.left() - w / 2.0)).abs() < 0.01, "{l:?}: hàng 2 so le");
            // Ô cuối mỗi hàng còn chạm mép phải
            assert!(hang_1.last().unwrap() + w >= r.right());
        }
        // Thu nhỏ thì nhiều ô hơn
        assert!(goc_o_lat(r, LoaiNen::Index, 0.5).len() > goc_o_lat(r, LoaiNen::Index, 1.0).len());
    }

    #[test]
    fn ve_nen_khong_loi_va_them_hinh_cho_moi_loai() {
        let ctx = egui::Context::default();
        let mut ra = ctx.run_ui(egui::RawInput::default(), |ui| {
            let r = Rect::from_min_size(Pos2::new(5.0, 5.0), vec2(220.0, 160.0));
            for l in [LoaiNen::NoiDung, LoaiNen::Index, LoaiNen::Trang, LoaiNen::Split, LoaiNen::NghiCat, LoaiNen::NghiTrang, LoaiNen::NghiXoay] {
                let p = ui.painter().clone();
                let truoc = ctx_so_hinh(ui);
                ve_nen(&p, r, l, 1.0);
                ve_nen(&p, r, l, 0.4);
                assert!(ctx_so_hinh(ui) > truoc + 2, "{l:?} phải vẽ nền + hoạ tiết");
            }
        });
        ra.textures_delta.clear();
    }

    fn ctx_so_hinh(ui: &egui::Ui) -> usize {
        ui.ctx().graphics(|g| g.get(ui.layer_id()).map_or(0, |l| l.next_idx().0))
    }
}
