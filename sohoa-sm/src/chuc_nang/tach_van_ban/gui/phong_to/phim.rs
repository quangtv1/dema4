//! Phím trong hộp Xem lớn (đọc 1 lần mỗi khung): ←↑ / →↓ trang trước–tiếp · Ctrl/Cmd+mũi tên hồ sơ (tab Hồ sơ) hoặc
//! văn bản (tab Văn bản) trước–tiếp · + / − thu phóng · S I B C chọn nhãn · Tab / Shift+Tab nhãn kế · Enter áp ·
//! R / Shift+R xoay 90° / 180° · Delete xoá · Ctrl+Z / Ctrl+Y / Ctrl+Shift+Z · P bút Xóa ghim · `[` `]` độ to bút.

use eframe::egui::{self, Key};

use crate::chuc_nang::tach_van_ban::core::nhan::Nhan;

#[derive(Debug, Default, Clone, PartialEq)]
pub struct PhimHop {
    /// −1 trang trước, +1 trang tiếp.
    pub trang: i32,
    /// −1 / +1: hồ sơ (tab Hồ sơ) hoặc văn bản (tab Văn bản) trước / tiếp.
    pub nhom: i32,
    /// −1 thu nhỏ, +1 phóng to.
    pub zoom: i32,
    pub nhan: Option<Nhan>,
    /// Tab: `Some(false)` nhãn kế, `Some(true)` (Shift) nhãn trước.
    pub vong: Option<bool>,
    pub enter: bool,
    /// Phím cách: xác nhận cắt ở bộ lọc Nghi cắt.
    pub cach: bool,
    pub xoay: Option<u16>,
    pub xoa: bool,
    pub hoan_tac: bool,
    pub lam_lai: bool,
    /// P: bật / tắt bút Xóa ghim.
    pub but: bool,
    /// `[` −1 / `]` +1 đổi độ to bút (Shift: bước lớn).
    pub co_but: i32,
    pub co_but_lon: bool,
}

/// Vòng nhãn của Tab: Nội dung → Trắng → Index → Split → Nội dung. Trang Nghi coi như Nội dung (nhãn hiện tại).
pub const VONG_NHAN: [Nhan; 4] = [Nhan::NoiDung, Nhan::Trang, Nhan::Index, Nhan::Split];

/// Nhãn kế / trước trong vòng, bắt đầu từ nhãn `hien_tai`.
pub fn nhan_ke(hien_tai: Nhan, lui: bool) -> Nhan {
    let vi_tri = VONG_NHAN.iter().position(|&n| n == hien_tai).unwrap_or(0);
    VONG_NHAN[(vi_tri + if lui { VONG_NHAN.len() - 1 } else { 1 }) % VONG_NHAN.len()]
}

pub fn doc(i: &egui::InputState) -> PhimHop {
    let m = i.modifiers;
    let bam = |k: Key| i.key_pressed(k);
    let mut p = PhimHop::default();
    for (k, d) in [(Key::ArrowLeft, -1), (Key::ArrowUp, -1), (Key::ArrowRight, 1), (Key::ArrowDown, 1)] {
        if bam(k) {
            if m.command {
                p.nhom = d;
            } else {
                p.trang = d;
            }
        }
    }
    if m.command {
        if bam(Key::Z) {
            if m.shift {
                p.lam_lai = true;
            } else {
                p.hoan_tac = true;
            }
        }
        if bam(Key::Y) {
            p.lam_lai = true;
        }
        return p;
    }
    if bam(Key::Plus) || bam(Key::Equals) {
        p.zoom = 1;
    }
    if bam(Key::Minus) {
        p.zoom = -1;
    }
    for (k, n) in [(Key::S, Nhan::Split), (Key::I, Nhan::Index), (Key::B, Nhan::Trang), (Key::C, Nhan::NoiDung)] {
        if bam(k) {
            p.nhan = Some(n);
        }
    }
    if bam(Key::P) {
        p.but = true;
    }
    if bam(Key::OpenBracket) {
        p.co_but = -1;
    }
    if bam(Key::CloseBracket) {
        p.co_but = 1;
    }
    p.co_but_lon = m.shift;
    if bam(Key::Tab) {
        p.vong = Some(m.shift);
    }
    p.enter = bam(Key::Enter);
    p.cach = bam(Key::Space);
    if bam(Key::R) {
        p.xoay = Some(if m.shift { 180 } else { 90 });
    }
    p.xoa = bam(Key::Delete);
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tab_vong_tu_nhan_hien_tai_moi_loai() {
        // (nhãn hiện tại, Tab, Shift+Tab) theo bảng prototype: Nội dung → Trắng → Index → Split → Nội dung
        let bang = [
            (Nhan::NoiDung, Nhan::Trang, Nhan::Split),
            (Nhan::Trang, Nhan::Index, Nhan::NoiDung),
            (Nhan::Index, Nhan::Split, Nhan::Trang),
            (Nhan::Split, Nhan::NoiDung, Nhan::Index),
        ];
        for (hien, ke, truoc) in bang {
            assert_eq!(nhan_ke(hien, false), ke, "Tab từ {hien:?}");
            assert_eq!(nhan_ke(hien, true), truoc, "Shift+Tab từ {hien:?}");
        }
    }
}
