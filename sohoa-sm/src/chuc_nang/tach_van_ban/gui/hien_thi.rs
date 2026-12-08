//! Trạng thái "Hiển thị" của hộp Xem lớn: ẩn trang trắng / index / nội dung (gồm Split) khỏi cột ảnh nhỏ và khỏi
//! ‹ › / ←→. Chỉ đổi cách xem, không đổi nhãn hay kết quả tách.
//!
//! Bản tối thiểu đặt riêng để dễ hợp nhất với trạng thái dùng chung của lưới (Sắp xếp ▸ Hiển thị): khi có trạng thái
//! chung thì `HienThiTrang` trở thành bản nhìn vào đó, giữ nguyên `an` / `chi_so_hien`.

use crate::chuc_nang::tach_van_ban::core::nhan::Nhan;

use super::bang_trang::BangTrang;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct HienThiTrang {
    pub an_trang: bool,
    pub an_index: bool,
    /// Nội dung không nhãn + Split (S chỉ đánh dấu đầu văn bản).
    pub an_noi_dung: bool,
    /// Menu Hiển thị đang mở (trạng thái giao diện, không phải lựa chọn).
    pub mo: bool,
}

/// 3 ô tick của menu Hiển thị.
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
            Nhan::NoiDung | Nhan::Split => LoaiAn::NoiDung,
        }
    }
}

impl HienThiTrang {
    pub fn dang_an(&self, l: LoaiAn) -> bool {
        match l {
            LoaiAn::Trang => self.an_trang,
            LoaiAn::Index => self.an_index,
            LoaiAn::NoiDung => self.an_noi_dung,
        }
    }

    pub fn dao(&mut self, l: LoaiAn) {
        match l {
            LoaiAn::Trang => self.an_trang = !self.an_trang,
            LoaiAn::Index => self.an_index = !self.an_index,
            LoaiAn::NoiDung => self.an_noi_dung = !self.an_noi_dung,
        }
    }

    /// Trang mang nhãn `n` đang bị ẩn?
    pub fn an(&self, n: Nhan) -> bool {
        self.dang_an(LoaiAn::cua(n))
    }

    /// Vị trí (trong `ds`) của các trang đang hiện.
    pub fn chi_so_hien(&self, b: &BangTrang, ds: &[u32]) -> Vec<usize> {
        (0..ds.len()).filter(|&j| !self.an(b.trang[ds[j] as usize].nhan())).collect()
    }

    /// Số trang của `ds` thuộc từng loại (để ghi bên phải ô tick).
    pub fn dem(b: &BangTrang, ds: &[u32], l: LoaiAn) -> usize {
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
            .map(|(i, &n)| TrangMeta { ho_so: 0, so: i as u32 + 1, dung_luong: 1, rong: 595.0, cao: 842.0, tu_dong: Some(NhanTuDong { nhan: n, nghi_trang: false, nghi_xoay: None }), sua: Sua::default() })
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
        assert_eq!(HienThiTrang::dem(&b, &ds, LoaiAn::NoiDung), 2);
        assert_eq!(HienThiTrang::dem(&b, &ds, LoaiAn::Trang), 2);
    }
}
