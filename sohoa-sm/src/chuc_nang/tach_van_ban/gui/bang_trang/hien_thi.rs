//! Trạng thái "Hiển thị" của lưới: ẩn trang theo loại. Chỉ đổi danh sách trang đang hiện — nhãn, thứ tự, kết quả tách
//! không đổi. Một trạng thái dùng chung cho menu Sắp xếp ▸ Hiển thị, lưới, hộp Xem lớn.

use super::Dem;
use crate::chuc_nang::tach_van_ban::core::nhan::Nhan;

/// Loại trang bị ẩn. Nội dung gồm cả trang Split (Split chỉ đánh dấu đầu văn bản).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub struct HienThiTrang {
    pub an_trang: bool,
    pub an_index: bool,
    pub an_noi_dung: bool,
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
            Nhan::NoiDung | Nhan::Split => self.an_noi_dung,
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
}
