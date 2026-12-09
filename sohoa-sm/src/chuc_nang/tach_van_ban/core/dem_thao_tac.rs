//! Bộ đếm thao tác của màn Tách theo **thư mục đang mở** (không theo từng PDF): tổng số lần người dùng sửa
//! (xoay, xác nhận, xoá trang, gán nhãn, kéo thứ tự, nét bút / vùng xoá ghim, bỏ lần xoá) và lúc thao tác cuối.
//!
//! Khoá kho = băm đường dẫn thư mục đã chuẩn hoá (`du_lieu_an::khoa_thu_muc`, cùng khoá với thư mục dữ liệu ẩn của
//! thư mục đó). Không dùng tập id PDF: tập này đổi mỗi khi thêm / thay / xuất một PDF nên bộ đếm sẽ mất lặng lẽ;
//! đường dẫn chỉ mất khi đổi tên / di chuyển thư mục (khi đó mở như lần đầu, bộ đếm 0).

use std::path::Path;

use crate::chung::kho::{Id, Kho, KHAC_TU};

/// Loại bản ghi của kho Tách: bộ đếm thao tác của 1 thư mục (cạnh `XOA_GHIM_TACH`, khác loại).
pub const DEM_THAO_TAC: u8 = KHAC_TU + 33;

const PHIEN_BAN: u8 = 1;
/// Phiên bản (1) + tổng (8) + lúc cuối (8).
const DO_DAI: usize = 17;

/// Tổng thao tác và lúc thao tác / lưu cuối (Unix giây) của 1 thư mục.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DemThaoTac {
    pub tong: u64,
    pub luc_cuoi: u64,
}

impl DemThaoTac {
    pub fn ma_hoa(&self) -> Vec<u8> {
        let mut b = Vec::with_capacity(DO_DAI);
        b.push(PHIEN_BAN);
        b.extend_from_slice(&self.tong.to_le_bytes());
        b.extend_from_slice(&self.luc_cuoi.to_le_bytes());
        b
    }

    /// Nội dung cụt / thừa / phiên bản lạ → `None` (đọc như chưa có bộ đếm).
    pub fn giai_ma(nd: &[u8]) -> Option<Self> {
        if nd.len() != DO_DAI || nd[0] != PHIEN_BAN {
            return None;
        }
        let u64_tu = |a: usize| u64::from_le_bytes(nd[a..a + 8].try_into().expect("đủ 8 byte"));
        Some(Self { tong: u64_tu(1), luc_cuoi: u64_tu(9) })
    }

    /// +1 thao tác, lúc cuối = `luc` (Unix giây).
    pub fn them(&mut self, luc: u64) {
        self.tong = self.tong.saturating_add(1);
        self.luc_cuoi = luc;
    }
}

fn khoa(goc: &Path) -> Id {
    (crate::chung::du_lieu_an::khoa_thu_muc(goc), 0)
}

/// Unix giây hiện tại.
pub fn bay_gio_giay() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Bộ đếm của thư mục `goc`; không có / hỏng → 0 (kho cũ không lỗi).
pub fn doc(k: &mut Kho, goc: &Path) -> DemThaoTac {
    k.khac(DEM_THAO_TAC, khoa(goc)).and_then(|b| DemThaoTac::giai_ma(&b)).unwrap_or_default()
}

/// Ghi bộ đếm của thư mục `goc` (gom trong kho, đẩy xuống đĩa khi `Kho::day`).
pub fn ghi(k: &mut Kho, goc: &Path, d: &DemThaoTac) {
    k.ghi_khac(DEM_THAO_TAC, khoa(goc), &d.ma_hoa());
}

/// Dạng "dd/mm/yyyy hh:mm:ss" theo giờ địa phương.
pub fn chu_gio(luc_giay: u64) -> String {
    use chrono::TimeZone;
    i64::try_from(luc_giay).ok().and_then(|s| chrono::Local.timestamp_opt(s, 0).single()).map_or_else(|| "?".into(), |t| t.format("%d/%m/%Y %H:%M:%S").to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ma_hoa_giai_ma_khu_hoi() {
        for d in [DemThaoTac::default(), DemThaoTac { tong: 7, luc_cuoi: 1_700_000_000 }, DemThaoTac { tong: u64::MAX, luc_cuoi: u64::MAX }] {
            assert_eq!(DemThaoTac::giai_ma(&d.ma_hoa()), Some(d));
        }
    }

    #[test]
    fn du_lieu_cut_thua_hoac_la_khong_panic() {
        let b = DemThaoTac { tong: 3, luc_cuoi: 9 }.ma_hoa();
        for n in 0..b.len() {
            assert!(DemThaoTac::giai_ma(&b[..n]).is_none(), "cụt {n}");
        }
        let mut thua = b.clone();
        thua.push(0);
        assert!(DemThaoTac::giai_ma(&thua).is_none(), "thừa byte");
        let mut la = b;
        la[0] = 99;
        assert!(DemThaoTac::giai_ma(&la).is_none(), "phiên bản lạ");
    }

    #[test]
    fn them_tang_mot_va_bao_hoa() {
        let mut d = DemThaoTac::default();
        d.them(10);
        d.them(20);
        assert_eq!(d, DemThaoTac { tong: 2, luc_cuoi: 20 });
        let mut max = DemThaoTac { tong: u64::MAX, luc_cuoi: 0 };
        max.them(1);
        assert_eq!(max.tong, u64::MAX);
    }

    #[test]
    fn chu_gio_dung_mau() {
        let s = chu_gio(1_700_000_000);
        assert_eq!(s.len(), 19, "{s}");
        assert_eq!(&s[2..3], "/");
        assert_eq!(&s[5..6], "/");
        assert_eq!(&s[10..11], " ");
        assert_eq!(&s[13..14], ":");
        assert_eq!(chu_gio(u64::MAX), "?");
    }
}
