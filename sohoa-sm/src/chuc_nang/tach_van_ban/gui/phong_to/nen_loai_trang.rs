//! Nền vùng ảnh theo loại trang (hộp Xem lớn và ô đang chọn trên lưới): màu nền + hoạ tiết icon lặp mờ (~8–12 %)
//! tô bằng painter, lát so le từng hàng. Nội dung "Aa" + vạch dòng · Index mã vạch + "NAMSAO-TACH" · Trắng chữ
//! "blank" · Split cái kéo + đường cắt nét đứt · Nghi trắng "blank" + "?" · Nghi xoay "↻".

use eframe::egui::{self, vec2, Color32, FontId, Painter, Pos2, Rect, Shape, Stroke};

use crate::chuc_nang::tach_van_ban::core::nhan::Nhan;
use crate::chuc_nang::tach_van_ban::gui::bang_trang::TrangMeta;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoaiNen {
    NoiDung,
    Index,
    Trang,
    Split,
    NghiTrang,
    NghiXoay,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HoaTiet {
    ChuVaDong,
    MaVach,
    Blank,
    Keo,
    BlankVaHoi,
    XoayLai,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vien {
    pub mau: Color32,
    pub net_dut: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KieuNen {
    pub nen: Color32,
    /// Màu mực hoạ tiết (đã gồm độ mờ).
    pub muc: Color32,
    pub hoa_tiet: HoaTiet,
    pub vien: Option<Vien>,
    /// Split: vạch cam bên trái ảnh.
    pub vach_cam_trai: bool,
    /// Cỡ ô lát (đơn vị prototype, trước khi nhân tỉ lệ).
    pub o_lat: (f32, f32),
}

const VANG_VIEN: Color32 = Color32::from_rgb(0xD4, 0xA0, 0x00);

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
            Nhan::Split => LoaiNen::Split,
        }
    }

    /// Loại nền thật của trang: Nghi trắng / Nghi xoay chỉ khi còn cờ (nhãn nội dung, người chưa duyệt).
    pub fn tu_trang(t: &TrangMeta) -> Self {
        match t.nhan() {
            Nhan::NoiDung if t.nghi_trang() => LoaiNen::NghiTrang,
            Nhan::NoiDung if t.nghi_xoay().is_some() => LoaiNen::NghiXoay,
            n => Self::tu_nhan(n),
        }
    }

    /// Tên trong dải đáy "(gán …)".
    pub fn ten(self) -> &'static str {
        match self {
            LoaiNen::NoiDung => "Nội dung",
            LoaiNen::Index => "Index",
            LoaiNen::Trang => "Trắng",
            LoaiNen::Split => "Split",
            LoaiNen::NghiTrang => "Nghi trắng",
            LoaiNen::NghiXoay => "Nghi xoay",
        }
    }
}

pub fn kieu(l: LoaiNen) -> KieuNen {
    match l {
        LoaiNen::NoiDung => KieuNen { nen: Color32::from_rgb(0xEE, 0xF0, 0xF3), muc: mo(0x3C, 0x3F, 0x44, 0.10), hoa_tiet: HoaTiet::ChuVaDong, vien: None, vach_cam_trai: false, o_lat: (112.0, 64.0) },
        LoaiNen::Index => KieuNen { nen: Color32::from_rgb(0xDC, 0xEC, 0xFD), muc: mo(0x0B, 0x3D, 0x77, 0.12), hoa_tiet: HoaTiet::MaVach, vien: None, vach_cam_trai: false, o_lat: (128.0, 70.0) },
        LoaiNen::Trang => KieuNen { nen: Color32::WHITE, muc: mo(0x3C, 0x3F, 0x44, 0.11), hoa_tiet: HoaTiet::Blank, vien: Some(Vien { mau: Color32::from_rgb(0xD2, 0xD5, 0xDA), net_dut: false }), vach_cam_trai: false, o_lat: (120.0, 70.0) },
        LoaiNen::Split => KieuNen { nen: Color32::from_rgb(0xFF, 0xE9, 0xD1), muc: mo(0x8A, 0x43, 0x00, 0.14), hoa_tiet: HoaTiet::Keo, vien: None, vach_cam_trai: true, o_lat: (96.0, 72.0) },
        LoaiNen::NghiTrang => KieuNen { nen: Color32::WHITE, muc: mo(0x3C, 0x3F, 0x44, 0.10), hoa_tiet: HoaTiet::BlankVaHoi, vien: Some(Vien { mau: VANG_VIEN, net_dut: true }), vach_cam_trai: false, o_lat: (128.0, 76.0) },
        LoaiNen::NghiXoay => KieuNen { nen: Color32::from_rgb(0xFF, 0xF4, 0xC4), muc: mo(0x6B, 0x53, 0x00, 0.11), hoa_tiet: HoaTiet::XoayLai, vien: Some(Vien { mau: VANG_VIEN, net_dut: true }), vach_cam_trai: false, o_lat: (80.0, 80.0) },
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
    if let Some(v) = k.vien {
        let khung = r.shrink(1.5);
        if v.net_dut {
            let diem = [khung.left_top(), khung.right_top(), khung.right_bottom(), khung.left_bottom(), khung.left_top()];
            p.extend(Shape::dashed_line(&diem, Stroke::new(1.5, v.mau), 6.0, 4.5));
        } else {
            p.rect_stroke(r.shrink(0.5), 0.0, Stroke::new(1.0, v.mau), egui::StrokeKind::Inside);
        }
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
    match k.hoa_tiet {
        HoaTiet::ChuVaDong => {
            chu(p, pt(6.0, 6.0), "Aa", 16.0 * s, k.muc, 0.0, false);
            chu(p, pt(62.0, 38.0), "Aa", 16.0 * s, k.muc, 0.0, false);
            for (a, b) in [((34.0, 14.0), (104.0, 14.0)), ((34.0, 21.0), (84.0, 21.0)), ((6.0, 46.0), (54.0, 46.0)), ((6.0, 53.0), (42.0, 53.0))] {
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
        HoaTiet::Keo => {
            keo(p, pt(6.0, 4.0), 0.42 * s, k.muc);
            keo(p, pt(54.0, 40.0), 0.42 * s, k.muc);
            let dut = [pt(0.0, 34.0), pt(96.0, 34.0)];
            p.extend(Shape::dashed_line(&dut, Stroke::new((1.5 * s).max(0.6), mo(0x8A, 0x43, 0x00, 0.10)), 6.0 * s, 5.0 * s));
        }
        HoaTiet::BlankVaHoi => {
            chu(p, pt(8.0, 12.0), "blank", 14.0 * s, k.muc, -12.0, false);
            chu(p, pt(70.0, 50.0), "blank", 14.0 * s, k.muc, -12.0, false);
            let hoi = mo(0x8A, 0x6D, 0x00, 0.14);
            chu(p, pt(96.0, 10.0), "?", 20.0 * s, hoi, 0.0, false);
            chu(p, pt(30.0, 50.0), "?", 20.0 * s, hoi, 0.0, false);
        }
        HoaTiet::XoayLai => {
            xoay_lai(p, pt(26.0, 24.0), 11.0 * s, k.muc, s);
            xoay_lai(p, pt(66.0, 64.0), 11.0 * s, k.muc, s);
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
        TrangMeta { ho_so: 0, so: 1, dung_luong: 1, rong: 595.0, cao: 842.0, tu_dong: Some(NhanTuDong { nhan, nghi_trang, nghi_xoay }), sua: Sua { tay, ..Sua::default() } }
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
            (LoaiNen::NoiDung, HoaTiet::ChuVaDong, false, false),
            (LoaiNen::Index, HoaTiet::MaVach, false, false),
            (LoaiNen::Trang, HoaTiet::Blank, true, false),
            (LoaiNen::Split, HoaTiet::Keo, false, false),
            (LoaiNen::NghiTrang, HoaTiet::BlankVaHoi, true, true),
            (LoaiNen::NghiXoay, HoaTiet::XoayLai, true, true),
        ];
        for (l, ht, co_vien, dut) in ds {
            let k = kieu(l);
            assert_eq!(k.hoa_tiet, ht, "{l:?}");
            assert_eq!(k.vien.is_some(), co_vien, "{l:?}");
            assert_eq!(k.vien.is_some_and(|v| v.net_dut), dut, "{l:?}");
            // Hoạ tiết mờ ~8–12 % (alpha 20–36 / 255), nền đặc
            assert!((20..=40).contains(&k.muc.a()), "{l:?} alpha {}", k.muc.a());
            assert_eq!(k.nen.a(), 255);
        }
        assert!(kieu(LoaiNen::Split).vach_cam_trai);
        assert!(!kieu(LoaiNen::Index).vach_cam_trai);
        assert_ne!(kieu(LoaiNen::Index).nen, kieu(LoaiNen::NoiDung).nen);
        assert_eq!(kieu(LoaiNen::Trang).nen, Color32::WHITE);
    }

    #[test]
    fn o_lat_phu_kin_vung_va_hang_le_lech_nua_o() {
        let r = Rect::from_min_size(Pos2::new(10.0, 20.0), vec2(300.0, 200.0));
        for l in [LoaiNen::NoiDung, LoaiNen::Index, LoaiNen::Trang, LoaiNen::Split, LoaiNen::NghiTrang, LoaiNen::NghiXoay] {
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
            for l in [LoaiNen::NoiDung, LoaiNen::Index, LoaiNen::Trang, LoaiNen::Split, LoaiNen::NghiTrang, LoaiNen::NghiXoay] {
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
