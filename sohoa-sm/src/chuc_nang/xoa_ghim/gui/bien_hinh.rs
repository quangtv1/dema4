//! Hình học thuần của khung xem Gốc / Đích (không vẽ, không trạng thái — test được):
//! - `BienHinh`: ánh xạ giữa toạ độ **trang gốc** (tỉ lệ 0..1 của trang chưa xoay) và điểm trên màn hình khi trang
//!   được xoay 90° rồi nghiêng quanh tâm ô; trang nghiêng mạnh thu lại `k` cho lọt ô. Vùng xoá / bảo vệ lưu theo
//!   trang gốc, chỉ qua phép này khi vẽ và khi bắt chuột.
//! - Lớp Crop vẽ và bắt chuột theo trang **đã xoay 90° nhưng chưa nghiêng** (`ra_man_khung` / `tu_man_khung`); khung
//!   giữ và dải mép lưu theo trang gốc, đổi qua `xoay_khung` / `khung_ve_goc` ở chỗ vẽ và chỗ ghi.
//! - Kéo khung giữ (di chuyển, đổi cỡ, khoá tỉ lệ khổ giấy), tên khổ giấy, các dải của lớp phủ phần bị cắt.

use eframe::egui::{self, Color32, Pos2, Rect, Vec2};

use super::sua_vung::Canh;
use super::thanh_tren::KhoCat;
use crate::chuc_nang::xoa_ghim::core::thao_tac::KHUNG_TOI_THIEU;
use crate::chuc_nang::xoa_ghim::core::vung::ViTri;

/// 1 điểm PDF = 25,4 / 72 mm.
const MM_MOI_DIEM: f32 = 25.4 / 72.0;
/// Sai số khi nhận ra tên khổ giấy (mm).
const SAI_SO_KHO_MM: f32 = 1.0;

/// Cặp (rộng, cao) sau khi xoay `xoay` độ (bội 90).
pub fn kho_xoay<T: Copy>(rong: T, cao: T, xoay: u16) -> (T, T) {
    if xoay % 180 == 90 { (cao, rong) } else { (rong, cao) }
}

/// Điểm PDF → mm (làm tròn).
pub fn diem_ra_mm(d: f32) -> u32 {
    (d * MM_MOI_DIEM).round().max(0.0) as u32
}

/// Phép biến hình của 1 trang trên màn hình.
#[derive(Clone, Copy, Debug)]
pub struct BienHinh {
    /// Ô trang trên màn: khổ **đã xoay 90°** (cũng là ô chứa trang nghiêng).
    pub o: Rect,
    /// 0 / 90 / 180 / 270 theo kim đồng hồ.
    pub xoay: u16,
    /// Góc nghiêng (radian), dương = theo kim đồng hồ trên màn.
    pub nghieng_rad: f32,
    /// Hệ số thu cho trang nghiêng lọt ô (1 khi không nghiêng hoặc ở Đích).
    pub k: f32,
}

impl BienHinh {
    /// `nghieng` đơn vị 0,1° (dương = theo kim đồng hồ). `thu_vua` = thu `k` cho trang nghiêng lọt ô (Gốc).
    pub fn moi(o: Rect, xoay: u16, nghieng: i16, thu_vua: bool) -> Self {
        let rad = (nghieng as f32 / 10.0).to_radians();
        let k = if thu_vua { he_so_thu(o.width(), o.height(), rad) } else { 1.0 };
        BienHinh { o, xoay: xoay % 360, nghieng_rad: rad, k }
    }

    fn tam(&self) -> Pos2 {
        self.o.center()
    }

    /// Trang gốc (tỉ lệ) → trang đã xoay 90° (tỉ lệ).
    fn xoay_tu_goc(&self, p: Pos2) -> Pos2 {
        match self.xoay {
            90 => Pos2::new(1.0 - p.y, p.x),
            180 => Pos2::new(1.0 - p.x, 1.0 - p.y),
            270 => Pos2::new(p.y, 1.0 - p.x),
            _ => p,
        }
    }

    /// Ngược `xoay_tu_goc`.
    fn goc_tu_xoay(&self, a: Pos2) -> Pos2 {
        match self.xoay {
            90 => Pos2::new(a.y, 1.0 - a.x),
            180 => Pos2::new(1.0 - a.x, 1.0 - a.y),
            270 => Pos2::new(1.0 - a.y, a.x),
            _ => a,
        }
    }

    /// Điểm `p` của trang gốc (tỉ lệ 0..1) → điểm trên màn.
    pub fn ra_man(&self, p: Pos2) -> Pos2 {
        let a = self.xoay_tu_goc(p);
        let d = Vec2::new((a.x - 0.5) * self.o.width(), (a.y - 0.5) * self.o.height());
        let (s, c) = self.nghieng_rad.sin_cos();
        let q = Vec2::new(d.x * c - d.y * s, d.x * s + d.y * c) * self.k;
        self.tam() + q
    }

    /// Điểm trên màn → điểm của trang gốc (tỉ lệ; có thể ngoài 0..1). Ngược `ra_man`.
    pub fn tu_man(&self, q: Pos2) -> Pos2 {
        let d = (q - self.tam()) / self.k.max(1e-6);
        let (s, c) = self.nghieng_rad.sin_cos();
        let u = Vec2::new(d.x * c + d.y * s, -d.x * s + d.y * c);
        self.goc_tu_xoay(Pos2::new(u.x / self.o.width().max(1e-6) + 0.5, u.y / self.o.height().max(1e-6) + 0.5))
    }

    /// Điểm của trang đã xoay 90° (tỉ lệ), không nghiêng → điểm trên màn (lớp Crop).
    pub fn ra_man_khung(&self, f: Pos2) -> Pos2 {
        self.tam() + Vec2::new((f.x - 0.5) * self.o.width(), (f.y - 0.5) * self.o.height()) * self.k
    }

    /// Ngược `ra_man_khung`.
    pub fn tu_man_khung(&self, q: Pos2) -> Pos2 {
        let d = (q - self.tam()) / self.k.max(1e-6);
        Pos2::new(d.x / self.o.width().max(1e-6) + 0.5, d.y / self.o.height().max(1e-6) + 0.5)
    }

    /// Hình chữ nhật của trang đã xoay (chưa nghiêng) trên màn: ô thu `k`.
    pub fn khung_man(&self) -> Rect {
        Rect::from_center_size(self.tam(), self.o.size() * self.k)
    }

    /// Bốn góc trang trên màn (trên trái, trên phải, dưới phải, dưới trái của trang gốc).
    pub fn goc_trang(&self) -> [Pos2; 4] {
        [Pos2::new(0.0, 0.0), Pos2::new(1.0, 0.0), Pos2::new(1.0, 1.0), Pos2::new(0.0, 1.0)].map(|p| self.ra_man(p))
    }

    /// Số điểm màn hình trên 1 điểm ảnh của ảnh trang `w × h` (ảnh chưa xoay).
    pub fn man_tren_anh(&self, w: f32, h: f32) -> f32 {
        let rong_anh = if self.xoay % 180 == 90 { h } else { w };
        self.k * self.o.width() / rong_anh.max(1.0)
    }

    /// Vẽ texture `tex` (ảnh chưa xoay) thành 4 đỉnh: xoay 90° + nghiêng + thu theo GPU, không render lại.
    pub fn ve_goc(&self, painter: &egui::Painter, tex: egui::TextureId) {
        let uv = [Pos2::new(0.0, 0.0), Pos2::new(1.0, 0.0), Pos2::new(1.0, 1.0), Pos2::new(0.0, 1.0)];
        let goc = self.goc_trang();
        let mut mesh = egui::Mesh::with_texture(tex);
        for (p, uv) in goc.into_iter().zip(uv) {
            mesh.vertices.push(egui::epaint::Vertex { pos: p, uv, color: Color32::WHITE });
        }
        mesh.indices.extend([0, 1, 2, 0, 2, 3]);
        painter.add(egui::Shape::mesh(mesh));
    }
}

/// `k = min(1, FW / (FW·cos + FH·sin), FH / (FW·sin + FH·cos))`: trang nghiêng `rad` vẫn lọt ô `rong × cao`.
pub fn he_so_thu(rong: f32, cao: f32, rad: f32) -> f32 {
    let (s, c) = (rad.sin().abs(), rad.cos().abs());
    let (a, b) = (rong * c + cao * s, rong * s + cao * c);
    if a <= 0.0 || b <= 0.0 {
        return 1.0;
    }
    (rong / a).min(cao / b).min(1.0)
}

pub use crate::chuc_nang::xoa_ghim::core::thao_tac::xoay_khung;

// ---------------- Vị trí gần mép (chuột phải) ----------------

/// Góc hoặc cạnh gần điểm `f` (tỉ lệ trang) trong `nguong` (tỉ lệ cạnh trang); góc ưu tiên hơn cạnh. `None` ở giữa trang.
pub fn vi_tri_gan(f: Pos2, nguong: f32) -> Option<ViTri> {
    let (trai, phai, tren, duoi) = (f.x <= nguong, f.x >= 1.0 - nguong, f.y <= nguong, f.y >= 1.0 - nguong);
    match (trai, phai, tren, duoi) {
        (true, _, true, _) => Some(ViTri::GocTrenTrai),
        (_, true, true, _) => Some(ViTri::GocTrenPhai),
        (true, _, _, true) => Some(ViTri::GocDuoiTrai),
        (_, true, _, true) => Some(ViTri::GocDuoiPhai),
        (true, ..) => Some(ViTri::CanhTrai),
        (_, true, ..) => Some(ViTri::CanhPhai),
        (_, _, true, _) => Some(ViTri::CanhTren),
        (_, _, _, true) => Some(ViTri::CanhDuoi),
        _ => None,
    }
}

/// Cạnh trang gần `f` nhất khi `f` nằm trong `nguong` của ít nhất 1 mép (dải cắt mép chỉ có 4 cạnh, không có góc).
pub fn canh_gan(f: Pos2, nguong: f32) -> Option<ViTri> {
    let ds = [(f.x, ViTri::CanhTrai), (1.0 - f.x, ViTri::CanhPhai), (f.y, ViTri::CanhTren), (1.0 - f.y, ViTri::CanhDuoi)];
    ds.into_iter().filter(|(d, _)| *d <= nguong).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, v)| v)
}

// ---------------- Khung giữ: kéo, khoá tỉ lệ khổ giấy ----------------

/// Tỉ lệ rộng / cao của khung theo **tỉ lệ trang đã xoay** để khung đúng khổ `mm` (rộng × cao mm) trên trang
/// `kho` (rộng × cao, đơn vị bất kỳ, đã xoay).
pub fn ty_le_khung(mm: (f32, f32), kho: (f32, f32)) -> f64 {
    (mm.0 / mm.1.max(1e-6)) as f64 * (kho.1 / kho.0.max(1e-6)) as f64
}

/// Cỡ vật lý (mm) của khung tỉ lệ `rong × cao` trên trang `kho_pt` (điểm PDF, đã xoay).
pub fn khung_ra_mm(rong: f64, cao: f64, kho_pt: (f32, f32)) -> (f32, f32) {
    (rong as f32 * kho_pt.0 * MM_MOI_DIEM, cao as f32 * kho_pt.1 * MM_MOI_DIEM)
}

/// Tên khổ giấy khi cỡ `(w, h)` mm khớp 1 khổ của Frame trong ±1 mm.
pub fn ten_kho_giay(w: f32, h: f32) -> Option<&'static str> {
    // Khổ giấy không phân dọc / ngang (khung tự xoay theo trang): so cả hai chiều
    let khop = |kw: f32, kh: f32| (kw - w).abs() <= SAI_SO_KHO_MM && (kh - h).abs() <= SAI_SO_KHO_MM;
    KhoCat::DS.into_iter().find(|k| k.mm().is_some_and(|(kw, kh)| khop(kw, kh) || khop(kh, kw))).map(KhoCat::ten)
}

/// Khung `(x, y, rộng, cao)` (tỉ lệ trang đã xoay) vẽ từ điểm đầu `p0` tới con trỏ `p1`. `ty` khoá rộng / cao;
/// khung bám theo con trỏ và không ra khỏi trang.
pub fn ve_khung(p0: (f64, f64), p1: (f64, f64), ty: Option<f64>) -> (f64, f64, f64, f64) {
    let (dx, dy) = (p1.0 - p0.0, p1.1 - p0.1);
    let (sx, sy) = (if dx < 0.0 { -1.0 } else { 1.0 }, if dy < 0.0 { -1.0 } else { 1.0 });
    let (mut w, mut h) = (dx.abs(), dy.abs());
    if let Some(r) = ty.filter(|r| *r > 0.0) {
        if w >= h * r {
            h = w / r;
        } else {
            w = h * r;
        }
        let (max_w, max_h) = (if sx > 0.0 { 1.0 - p0.0 } else { p0.0 }, if sy > 0.0 { 1.0 - p0.1 } else { p0.1 });
        if w > max_w {
            (w, h) = (max_w, max_w / r);
        }
        if h > max_h {
            (w, h) = (max_h * r, max_h);
        }
    } else {
        w = w.min(if sx > 0.0 { 1.0 - p0.0 } else { p0.0 });
        h = h.min(if sy > 0.0 { 1.0 - p0.1 } else { p0.1 });
    }
    let (x, y) = (if sx > 0.0 { p0.0 } else { p0.0 - w }, if sy > 0.0 { p0.1 } else { p0.1 - h });
    (x, y, w, h)
}

/// Kéo khung `g = (x, y, rộng, cao)` (tỉ lệ trang đã xoay): `canh` rỗng = di chuyển cả khung; có cạnh = đổi cỡ.
/// `(fx, fy)` = độ dời con trỏ so với lúc bắt đầu kéo (tỉ lệ trang). `ty` = khoá rộng / cao (`None` = tự do).
/// Khung luôn nằm trong trang và mỗi cạnh ≥ `KHUNG_TOI_THIEU`.
/// Khoảng hút sát mép trang (tỉ lệ cạnh trang, ≈ 3–4 mm trên A4): cạnh khung giữ cách mép trang ít hơn thế thì dính
/// vào mép — trang scan hiếm khi đúng tỉ lệ khổ giấy nên khung khoá tỉ lệ hụt mép vài mm.
pub const HUT_MEP: f64 = 0.015;

/// Hút cạnh khung `(x, y, rộng, cao)` (tỉ lệ trang) sát mép trang. Kéo cả khung (`canh` không cạnh nào) thì dời cả
/// khung tới mép; kéo / vẽ cạnh thì chỉ cạnh đang kéo dính mép.
pub fn hut_mep((x, y, w, h): (f64, f64, f64, f64), canh: Canh) -> (f64, f64, f64, f64) {
    let ca_khung = !(canh.trai || canh.tren || canh.phai || canh.duoi);
    let hut = |a: f64, dai: f64, dau: bool, cuoi: bool| -> (f64, f64) {
        let (mut a, mut dai) = (a, dai);
        if ca_khung {
            if a < HUT_MEP {
                a = 0.0;
            } else if 1.0 - (a + dai) < HUT_MEP {
                a = 1.0 - dai;
            }
            return (a, dai);
        }
        if dau && a < HUT_MEP {
            dai += a;
            a = 0.0;
        }
        if cuoi && 1.0 - (a + dai) < HUT_MEP {
            dai = 1.0 - a;
        }
        (a, dai)
    };
    let (x, w) = hut(x, w, canh.trai, canh.phai);
    let (y, h) = hut(y, h, canh.tren, canh.duoi);
    (x, y, w, h)
}

pub fn keo_khung(g: (f64, f64, f64, f64), canh: Canh, (fx, fy): (f64, f64), ty: Option<f64>) -> (f64, f64, f64, f64) {
    let (x, y, w, h) = g;
    if canh.than() {
        return ((x + fx).clamp(0.0, 1.0 - w), (y + fy).clamp(0.0, 1.0 - h), w, h);
    }
    let (mut x1, mut y1, mut x2, mut y2) = (x, y, x + w, y + h);
    let min = KHUNG_TOI_THIEU;
    if canh.trai {
        x1 = (x1 + fx).clamp(0.0, x2 - min);
    }
    if canh.phai {
        x2 = (x2 + fx).clamp(x1 + min, 1.0);
    }
    if canh.tren {
        y1 = (y1 + fy).clamp(0.0, y2 - min);
    }
    if canh.duoi {
        y2 = (y2 + fy).clamp(y1 + min, 1.0);
    }
    let Some(r) = ty.filter(|r| *r > 0.0) else { return (x1, y1, x2 - x1, y2 - y1) };
    let (ngang, doc) = (canh.trai || canh.phai, canh.tren || canh.duoi);
    // Cạnh đối diện cố định làm mốc: góc → góc đối; cạnh → cạnh đối, cạnh còn lại giữ nguyên tâm
    let (ax, ay) = (if canh.trai { x + w } else { x }, if canh.tren { y + h } else { y });
    let (huong_x, huong_y) = (if canh.trai { -1.0 } else { 1.0 }, if canh.tren { -1.0 } else { 1.0 });
    let (mut nw, mut nh) = (x2 - x1, y2 - y1);
    match (ngang, doc) {
        (true, true) => {
            if nw >= nh * r {
                nh = nw / r;
            } else {
                nw = nh * r;
            }
        }
        (true, false) => nh = nw / r,
        _ => nw = nh * r,
    }
    // Chỗ trống tối đa tính từ mốc theo hướng kéo (cạnh không kéo: đối xứng quanh tâm)
    let (cx, cy) = (x + w / 2.0, y + h / 2.0);
    let room_w = if ngang { if huong_x > 0.0 { 1.0 - ax } else { ax } } else { 2.0 * cx.min(1.0 - cx) };
    let room_h = if doc { if huong_y > 0.0 { 1.0 - ay } else { ay } } else { 2.0 * cy.min(1.0 - cy) };
    if nw > room_w {
        (nw, nh) = (room_w, room_w / r);
    }
    if nh > room_h {
        (nw, nh) = (room_h * r, room_h);
    }
    if nw < min {
        (nw, nh) = (min, min / r);
    }
    if nh < min {
        (nw, nh) = (min * r, min);
    }
    let nx = if ngang { if huong_x > 0.0 { ax } else { ax - nw } } else { cx - nw / 2.0 };
    let ny = if doc { if huong_y > 0.0 { ay } else { ay - nh } } else { cy - nh / 2.0 };
    (nx.clamp(0.0, (1.0 - nw).max(0.0)), ny.clamp(0.0, (1.0 - nh).max(0.0)), nw, nh)
}

// ---------------- Lớp phủ phần bị cắt ----------------

/// Phần ô `o` nằm ngoài `giu` (≤ 4 hình chữ nhật: trên, dưới, trái, phải). `giu` được kẹp vào `o`.
pub fn phan_bi_cat(o: Rect, giu: Rect) -> Vec<Rect> {
    let g = giu.intersect(o);
    if g.width() <= 0.0 || g.height() <= 0.0 {
        return vec![o];
    }
    [
        Rect::from_min_max(o.min, Pos2::new(o.max.x, g.min.y)),
        Rect::from_min_max(Pos2::new(o.min.x, g.max.y), o.max),
        Rect::from_min_max(Pos2::new(o.min.x, g.min.y), Pos2::new(g.min.x, g.max.y)),
        Rect::from_min_max(Pos2::new(g.max.x, g.min.y), Pos2::new(o.max.x, g.max.y)),
    ]
    .into_iter()
    .filter(|r| r.width() > 0.01 && r.height() > 0.01)
    .collect()
}

/// Lưới ô vuông cạnh `buoc` trong `r`: các đoạn thẳng đứng và nằm ngang, neo ở gốc `neo` để lưới liền giữa các mảnh.
pub fn luoi_o(r: Rect, buoc: f32, neo: Pos2) -> Vec<[Pos2; 2]> {
    let mut ds = Vec::new();
    let mut x = neo.x + ((r.min.x - neo.x) / buoc).ceil() * buoc;
    while x <= r.max.x {
        ds.push([Pos2::new(x, r.min.y), Pos2::new(x, r.max.y)]);
        x += buoc;
    }
    let mut y = neo.y + ((r.min.y - neo.y) / buoc).ceil() * buoc;
    while y <= r.max.y {
        ds.push([Pos2::new(r.min.x, y), Pos2::new(r.max.x, y)]);
        y += buoc;
    }
    ds
}

/// Sọc caro chéo (hai chiều chéo 45°) cách nhau `buoc` theo trục, cắt vừa trong `r`.
pub fn caro_cheo(r: Rect, buoc: f32, neo: Pos2) -> Vec<[Pos2; 2]> {
    let mut ds = Vec::new();
    // y = x + c  (chạy xuống phải)
    let (c_min, c_max) = (r.min.y - r.max.x, r.max.y - r.min.x);
    let (neo_c, neo_s) = (neo.y - neo.x, neo.y + neo.x);
    let mut c = neo_c + ((c_min - neo_c) / buoc).ceil() * buoc;
    while c <= c_max {
        let (x0, x1) = (r.min.x.max(r.min.y - c), r.max.x.min(r.max.y - c));
        if x1 > x0 {
            ds.push([Pos2::new(x0, x0 + c), Pos2::new(x1, x1 + c)]);
        }
        c += buoc;
    }
    // y = s - x  (chạy lên phải)
    let (s_min, s_max) = (r.min.y + r.min.x, r.max.y + r.max.x);
    let mut s = neo_s + ((s_min - neo_s) / buoc).ceil() * buoc;
    while s <= s_max {
        let (x0, x1) = (r.min.x.max(s - r.max.y), r.max.x.min(s - r.min.y));
        if x1 > x0 {
            ds.push([Pos2::new(x0, s - x0), Pos2::new(x1, s - x1)]);
        }
        s += buoc;
    }
    ds
}

#[cfg(test)]
mod tests {
    use super::*;

    fn o() -> Rect {
        Rect::from_min_size(Pos2::new(100.0, 50.0), Vec2::new(300.0, 400.0))
    }

    fn gan(a: Pos2, b: Pos2, tol: f32) -> bool {
        (a.x - b.x).abs() < tol && (a.y - b.y).abs() < tol
    }

    #[test]
    fn khu_hoi_moi_xoay_va_nghieng() {
        for xoay in [0u16, 90, 180, 270] {
            for nghieng in [-450i16, -30, 0, 75, 450] {
                let o = if xoay % 180 == 90 { Rect::from_min_size(Pos2::new(100.0, 50.0), Vec2::new(400.0, 300.0)) } else { o() };
                let bh = BienHinh::moi(o, xoay, nghieng, true);
                for p in [Pos2::new(0.0, 0.0), Pos2::new(1.0, 0.3), Pos2::new(0.37, 0.91), Pos2::new(0.5, 0.5)] {
                    let q = bh.tu_man(bh.ra_man(p));
                    assert!(gan(q, p, 1e-4), "xoay {xoay} nghiêng {nghieng}: {p:?} → {q:?}");
                }
                for f in [Pos2::new(0.1, 0.2), Pos2::new(0.9, 0.8)] {
                    assert!(gan(bh.tu_man_khung(bh.ra_man_khung(f)), f, 1e-4));
                }
            }
        }
    }

    #[test]
    fn goc_tren_trai_cua_trang_ve_tren_phai_khi_xoay_90() {
        let o = Rect::from_min_size(Pos2::new(0.0, 0.0), Vec2::new(400.0, 300.0));
        let bh = BienHinh::moi(o, 90, 0, true);
        assert!(gan(bh.ra_man(Pos2::new(0.0, 0.0)), o.right_top(), 1e-3));
        assert!(gan(bh.ra_man(Pos2::new(1.0, 0.0)), o.right_bottom(), 1e-3));
        assert!(gan(bh.ra_man(Pos2::new(0.0, 1.0)), o.left_top(), 1e-3));
        let bh = BienHinh::moi(o, 180, 0, true);
        assert!(gan(bh.ra_man(Pos2::new(0.0, 0.0)), o.right_bottom(), 1e-3));
        let bh = BienHinh::moi(o, 270, 0, true);
        assert!(gan(bh.ra_man(Pos2::new(0.0, 0.0)), o.left_bottom(), 1e-3));
    }

    #[test]
    fn nghieng_theo_kim_dong_ho_va_thu_cho_lot_o() {
        let bh = BienHinh::moi(o(), 0, 100, false);
        // Nghiêng +10° theo kim: điểm giữa cạnh phải đi xuống
        let phai = bh.ra_man(Pos2::new(1.0, 0.5));
        assert!(phai.y > bh.o.center().y);
        // Có thu: 4 góc trang nghiêng nằm trong ô
        let bh = BienHinh::moi(o(), 0, 450, true);
        assert!(bh.k < 1.0);
        for g in bh.goc_trang() {
            assert!(bh.o.expand(0.01).contains(g), "{g:?}");
        }
        // Không nghiêng: không thu
        assert_eq!(BienHinh::moi(o(), 0, 0, true).k, 1.0);
        // Nghiêng 45° trên trang vuông: k = 1/√2
        assert!((he_so_thu(100.0, 100.0, std::f32::consts::FRAC_PI_4) - std::f32::consts::FRAC_1_SQRT_2).abs() < 1e-4);
    }

    #[test]
    fn kho_o_doi_chieu_khi_xoay() {
        assert_eq!(kho_xoay(595.0, 842.0, 0), (595.0, 842.0));
        assert_eq!(kho_xoay(595.0, 842.0, 90), (842.0, 595.0));
        assert_eq!(kho_xoay(1, 2, 270), (2, 1));
        assert_eq!(kho_xoay(1, 2, 180), (1, 2));
        assert_eq!(diem_ra_mm(595.276), 210);
        assert_eq!(diem_ra_mm(841.89), 297);
    }

    #[test]
    fn xoay_khung_khop_ra_man() {
        // Khung góc trên trái của trang gốc → sau xoay 90° nằm ở góc trên phải
        let k = xoay_khung((0.0, 0.0, 0.2, 0.1), 90);
        assert!((k.0 - 0.9).abs() < 1e-12 && k.1 == 0.0 && (k.2 - 0.1).abs() < 1e-12 && (k.3 - 0.2).abs() < 1e-12);
        for xoay in [90u16, 180, 270] {
            let g = (0.1, 0.2, 0.3, 0.4);
            let r = xoay_khung(g, xoay);
            let bh = BienHinh::moi(if xoay == 180 { o() } else { Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 300.0)) }, xoay, 0, true);
            // Góc trên trái của khung gốc phải nằm trong khung đã xoay
            let q = bh.tu_man_khung(bh.ra_man(Pos2::new(0.1, 0.2)));
            assert!(q.x >= r.0 as f32 - 1e-4 && q.x <= (r.0 + r.2) as f32 + 1e-4 && q.y >= r.1 as f32 - 1e-4 && q.y <= (r.1 + r.3) as f32 + 1e-4);
        }
    }

    #[test]
    fn ten_kho_giay_trong_1mm() {
        assert_eq!(ten_kho_giay(210.4, 296.5), Some("A4"));
        assert_eq!(ten_kho_giay(297.0, 210.9), Some("A4"));
        assert_eq!(ten_kho_giay(212.5, 297.0), None);
        assert_eq!(ten_kho_giay(215.9, 279.4), Some("Letter"));
    }

    #[test]
    fn ve_khung_khoa_ty_le_va_giu_trong_trang() {
        let r = 210.0 / 297.0;
        for (p0, p1) in [((0.2, 0.2), (0.7, 0.5)), ((0.8, 0.8), (0.1, 0.2)), ((0.5, 0.5), (0.9, 0.9)), ((0.9, 0.1), (0.2, 0.9))] {
            let (x, y, w, h) = ve_khung(p0, p1, Some(r));
            assert!((w / h - r).abs() / r < 0.005, "{w}/{h}");
            assert!(x >= -1e-9 && y >= -1e-9 && x + w <= 1.0 + 1e-9 && y + h <= 1.0 + 1e-9, "{x} {y} {w} {h}");
        }
        // Tự do: đúng hộp kéo
        let (x, y, w, h) = ve_khung((0.2, 0.3), (0.6, 0.4), None);
        assert_eq!((x, y), (0.2, 0.3));
        assert!((w - 0.4).abs() < 1e-12 && (h - 0.1).abs() < 1e-12);
    }

    #[test]
    fn keo_khung_di_chuyen_doi_co_va_khoa_ty_le() {
        let g = (0.2, 0.2, 0.4, 0.5);
        // Di chuyển: không ra khỏi trang
        assert_eq!(keo_khung(g, Canh::default(), (0.9, -0.9), None), (0.6, 0.0, 0.4, 0.5));
        // Đổi cỡ tự do: kéo cạnh phải
        let c = Canh { phai: true, ..Default::default() };
        let (x, _, w, h) = keo_khung(g, c, (0.1, 0.0), None);
        assert!((x - 0.2).abs() < 1e-12 && (h - 0.5).abs() < 1e-12);
        assert!((w - 0.5).abs() < 1e-12);
        // Khoá tỉ lệ: kéo góc dưới phải giữ rộng / cao
        let r = 0.5;
        let goc = Canh { phai: true, duoi: true, ..Default::default() };
        for d in [(0.1, 0.05), (-0.1, 0.2), (0.5, 0.5), (-0.3, -0.3)] {
            let (x, y, w, h) = keo_khung((0.2, 0.2, 0.3, 0.6), goc, d, Some(r));
            assert!((w / h - r).abs() / r < 0.005, "{d:?}: {w}/{h}");
            assert!((x - 0.2).abs() < 1e-9 && (y - 0.2).abs() < 1e-9, "mốc góc trên trái giữ nguyên");
            assert!(x + w <= 1.0 + 1e-9 && y + h <= 1.0 + 1e-9);
        }
        // Kéo cạnh khi khoá: chiều kia đổi theo quanh tâm
        let (x, y, w, h) = keo_khung((0.3, 0.3, 0.2, 0.4), Canh { phai: true, ..Default::default() }, (0.1, 0.0), Some(0.5));
        assert!((w / h - 0.5).abs() < 1e-9 && (x - 0.3).abs() < 1e-9);
        assert!((y + h / 2.0 - 0.5).abs() < 1e-9, "giữ tâm dọc");
        // Không nhỏ hơn cạnh tối thiểu
        let c = Canh { trai: true, ..Default::default() };
        let (_, _, w, _) = keo_khung(g, c, (5.0, 0.0), None);
        assert!(w >= KHUNG_TOI_THIEU - 1e-12);
    }

    #[test]
    fn phan_bi_cat_va_hoa_van() {
        let o = Rect::from_min_size(Pos2::ZERO, Vec2::new(100.0, 100.0));
        let giu = Rect::from_min_max(Pos2::new(10.0, 20.0), Pos2::new(70.0, 90.0));
        let ds = phan_bi_cat(o, giu);
        assert_eq!(ds.len(), 4);
        let dien_tich: f32 = ds.iter().map(|r| r.width() * r.height()).sum();
        assert!((dien_tich - (10_000.0 - 60.0 * 70.0)).abs() < 1e-2);
        // Khung phủ kín ô → không còn phần cắt
        assert!(phan_bi_cat(o, o).is_empty());
        // Hoạ tiết nằm trọn trong mảnh
        let r = ds[0];
        for k in [luoi_o(r, 5.0, o.min), caro_cheo(r, 6.0, o.min)] {
            assert!(!k.is_empty());
            for [a, b] in k {
                for p in [a, b] {
                    assert!(r.expand(1e-3).contains(p), "{p:?} ngoài {r:?}");
                }
            }
        }
        assert!(luoi_o(r, 5.0, o.min).len() >= 20);
    }

    #[test]
    fn vi_tri_gan_mep_goc_uu_tien_hon_canh() {
        assert_eq!(vi_tri_gan(Pos2::new(0.05, 0.05), 0.12), Some(ViTri::GocTrenTrai));
        assert_eq!(vi_tri_gan(Pos2::new(0.95, 0.5), 0.12), Some(ViTri::CanhPhai));
        assert_eq!(vi_tri_gan(Pos2::new(0.5, 0.5), 0.12), None);
        assert_eq!(canh_gan(Pos2::new(0.05, 0.08), 0.12), Some(ViTri::CanhTrai));
        assert_eq!(canh_gan(Pos2::new(0.5, 0.5), 0.12), None);
    }

    #[test]
    fn ty_le_khung_theo_kho_giay_va_chieu_trang() {
        // A4 dọc trên trang A4 dọc: khung phủ cả trang (rộng / cao tỉ lệ = 1)
        let r = ty_le_khung((210.0, 297.0), (595.0, 842.0));
        assert!((r - 1.0).abs() < 0.01);
        // Trang đã xoay ngang: khổ đổi chiều theo trang (297 × 210) → khung phủ vừa cả trang
        let r90 = ty_le_khung((297.0, 210.0), (842.0, 595.0));
        assert!((r90 - 1.0).abs() < 0.01, "{r90}");
        let (w, h) = khung_ra_mm(r90, 1.0, (842.0, 595.0));
        assert!(((w / h) as f64 - 297.0 / 210.0).abs() / (297.0 / 210.0) < 0.005);
    }
}
