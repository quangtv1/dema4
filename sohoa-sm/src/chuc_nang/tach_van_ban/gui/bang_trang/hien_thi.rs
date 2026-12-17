//! Trạng thái "Hiển thị" của lưới: ẩn trang theo loại. Chỉ đổi danh sách trang đang hiện — nhãn, thứ tự, kết quả tách
//! không đổi. Một trạng thái dùng chung cho menu Sắp xếp ▸ Hiển thị, lưới, hộp Xem lớn.

use super::{BangTrang, Dem};
use crate::chuc_nang::tach_van_ban::core::nhan::Nhan;

/// Loại trang bị ẩn. Nội dung gồm cả trang Split (Split chỉ đánh dấu đầu văn bản).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub struct HienThiTrang {
    pub an_trang: bool,
    pub an_index: bool,
    pub an_noi_dung: bool,
}

/// 3 ô tick của menu Hiển thị trong hộp Xem lớn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoaiAn {
    Trang,
    Index,
    NoiDung,
}

impl LoaiAn {
    pub const TAT_CA: [LoaiAn; 3] = [LoaiAn::Trang, LoaiAn::Index, LoaiAn::NoiDung];

    pub fn ten(self) -> &'static str {
        match self {
            LoaiAn::Trang => "Ẩn trang trắng",
            LoaiAn::Index => "Ẩn trang index",
            LoaiAn::NoiDung => "Ẩn nội dung",
        }
    }

    /// Loại ẩn của 1 nhãn.
    pub fn cua(n: Nhan) -> Self {
        match n {
            Nhan::Trang => LoaiAn::Trang,
            Nhan::Index => LoaiAn::Index,
            Nhan::NoiDung | Nhan::Split | Nhan::Dau => LoaiAn::NoiDung,
        }
    }
}

/// Số trang theo loại hiển thị.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SoLoai {
    pub trang: u32,
    pub index: u32,
    pub noi_dung: u32,
}

impl SoLoai {
    /// Phân loại số đếm (trang chưa xoá): nội dung = còn lại sau Index và Trắng, gồm Split.
    pub fn cua(d: Dem) -> Self {
        SoLoai { trang: d.trang, index: d.index, noi_dung: d.hien.saturating_sub(d.trang + d.index) }
    }
}

impl HienThiTrang {
    /// Trang mang nhãn `nhan` đang bị ẩn không.
    pub fn an(self, nhan: Nhan) -> bool {
        match nhan {
            Nhan::Trang => self.an_trang,
            Nhan::Index => self.an_index,
            Nhan::NoiDung | Nhan::Split | Nhan::Dau => self.an_noi_dung,
        }
    }

    /// Có ô nào đang tick (khác mặc định).
    pub fn co_an(self) -> bool {
        self.an_trang || self.an_index || self.an_noi_dung
    }

    /// Số trang đang bị ẩn theo loại, từ số đếm `d` của phạm vi đang xem (chỉ loại đang tick).
    pub fn dem(self, d: Dem) -> SoLoai {
        let s = SoLoai::cua(d);
        SoLoai { trang: if self.an_trang { s.trang } else { 0 }, index: if self.an_index { s.index } else { 0 }, noi_dung: if self.an_noi_dung { s.noi_dung } else { 0 } }
    }

    /// "Ẩn 2 trắng · 3 index · 19 nội dung" (chỉ loại đang tick có trang); rỗng khi không ẩn trang nào.
    pub fn chu_dem(self, d: Dem) -> String {
        let a = self.dem(d);
        let phan: Vec<String> = [(a.trang, "trắng"), (a.index, "index"), (a.noi_dung, "nội dung")].into_iter().filter(|&(n, _)| n > 0).map(|(n, ten)| format!("{n} {ten}")).collect();
        if phan.is_empty() { String::new() } else { format!("Ẩn {}", phan.join(" · ")) }
    }

    pub fn dang_an(self, l: LoaiAn) -> bool {
        match l {
            LoaiAn::Trang => self.an_trang,
            LoaiAn::Index => self.an_index,
            LoaiAn::NoiDung => self.an_noi_dung,
        }
    }

    /// Đảo tick của loại `l`.
    pub fn dao(&mut self, l: LoaiAn) {
        match l {
            LoaiAn::Trang => self.an_trang = !self.an_trang,
            LoaiAn::Index => self.an_index = !self.an_index,
            LoaiAn::NoiDung => self.an_noi_dung = !self.an_noi_dung,
        }
    }

    /// Vị trí (trong `ds`) của các trang đang hiện.
    pub fn chi_so_hien(self, b: &BangTrang, ds: &[u32]) -> Vec<usize> {
        (0..ds.len()).filter(|&j| !self.an(b.trang[ds[j] as usize].nhan())).collect()
    }

    /// Số trang của `ds` thuộc loại `l` (ghi bên phải ô tick, kể cả khi chưa tick).
    pub fn so_trang_loai(b: &BangTrang, ds: &[u32], l: LoaiAn) -> usize {
        ds.iter().filter(|&&k| LoaiAn::cua(b.trang[k as usize].nhan()) == l).count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chuc_nang::tach_van_ban::core::phan_tich::NhanTuDong;
    use crate::chuc_nang::tach_van_ban::gui::bang_trang::{Sua, TrangMeta};

    fn bang(nhan: &[Nhan]) -> BangTrang {
        let trang = nhan
            .iter()
            .enumerate()
            .map(|(i, &n)| TrangMeta { ho_so: 0, so: i as u32 + 1, dung_luong: 1, rong: 595.0, cao: 842.0, dau_dai: false, tu_dong: Some(NhanTuDong { nhan: n, nghi_trang: false, nghi_xoay: None, nghi_tach: false }), sua: Sua::default() })
            .collect();
        BangTrang::moi(vec!["a.pdf".into()], trang)
    }

    #[test]
    fn an_theo_loai_va_split_tinh_la_noi_dung() {
        let mut h = HienThiTrang::default();
        assert!((0..4).all(|i| !h.an([Nhan::NoiDung, Nhan::Index, Nhan::Trang, Nhan::Split][i])));
        h.dao(LoaiAn::NoiDung);
        assert!(h.an(Nhan::NoiDung) && h.an(Nhan::Split) && !h.an(Nhan::Index) && !h.an(Nhan::Trang));
        h.dao(LoaiAn::Trang);
        assert!(h.dang_an(LoaiAn::Trang) && h.dang_an(LoaiAn::NoiDung) && !h.dang_an(LoaiAn::Index));
        h.dao(LoaiAn::NoiDung);
        assert!(!h.an(Nhan::Split) && h.an(Nhan::Trang));
    }

    #[test]
    fn chi_so_hien_bo_trang_bi_an() {
        let b = bang(&[Nhan::NoiDung, Nhan::Trang, Nhan::Index, Nhan::Split, Nhan::Trang]);
        let ds = [0, 1, 2, 3, 4];
        let mut h = HienThiTrang::default();
        assert_eq!(h.chi_so_hien(&b, &ds), [0, 1, 2, 3, 4]);
        h.an_trang = true;
        assert_eq!(h.chi_so_hien(&b, &ds), [0, 2, 3]);
        h.an_noi_dung = true;
        assert_eq!(h.chi_so_hien(&b, &ds), [2]);
        assert_eq!(HienThiTrang::so_trang_loai(&b, &ds, LoaiAn::NoiDung), 2);
        assert_eq!(HienThiTrang::so_trang_loai(&b, &ds, LoaiAn::Trang), 2);
    }
}
