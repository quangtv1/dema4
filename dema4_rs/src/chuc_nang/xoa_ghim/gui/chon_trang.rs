//! Trang chọn: chọn tuỳ ý nhiều trang của file đang xem (bấm trang thu nhỏ hoặc trang Gốc), dùng chung bộ chọn kiểu
//! Explorer của `giao_dien::bo_chon`. Thuần dữ liệu — test được.
//!
//! Bấm = chỉ trang đó · Ctrl / Cmd + bấm = thêm / bỏ · Shift + bấm = dải từ neo · Ctrl+A = mọi trang · Esc = về
//! trang đang xem. Chỉ khi chọn từ 2 trang trở lên thì thao tác áp cho cả lựa chọn (huy hiệu số trang ở nút Trang
//! chọn); chưa chọn hoặc chọn 1 trang thì thao tác áp cho trang đang xem (trang đang xem đổi theo cuộn).

use crate::giao_dien::bo_chon::{BoChon, PhimPhu};

#[derive(Debug, Default)]
pub struct ChonTrang {
    bo: BoChon,
}

impl ChonTrang {
    /// Các trang áp cho thao tác trên thanh công cụ / phím: cả lựa chọn khi chọn từ 2 trang, không thì chỉ trang đang
    /// xem `xem`.
    pub fn ds(&self, xem: u32, so_trang: u32) -> Vec<u32> {
        let tat_ca: Vec<u32> = (0..so_trang).collect();
        let chon = self.bo.theo_thu_tu(&tat_ca);
        if chon.len() > 1 {
            chon
        } else {
            vec![xem]
        }
    }

    /// Các trang áp cho vùng vừa vẽ trên trang `t`: cả lựa chọn nếu `t` nằm trong lựa chọn nhiều trang, không thì chỉ `t`.
    pub fn ds_ve(&self, t: u32, so_trang: u32) -> Vec<u32> {
        let chon = self.ds(t, so_trang);
        if chon.contains(&t) {
            chon
        } else {
            vec![t]
        }
    }

    /// Số trang đang chọn (huy hiệu ở nút Trang chọn): 1 khi chưa chọn nhiều trang.
    pub fn so_luong(&self, xem: u32, so_trang: u32) -> usize {
        self.ds(xem, so_trang).len()
    }

    pub fn co(&self, trang: u32) -> bool {
        self.bo.co(trang)
    }

    /// Có chọn nhiều hơn trang đang xem.
    pub fn nhieu(&self) -> bool {
        self.bo.so_luong() > 1
    }

    /// Bấm trang `t` khi đang xem `xem`. Trả trang đang xem mới (theo nguyên tắc trang vừa bấm; bỏ trang đang xem
    /// khỏi lựa chọn thì lấy trang chọn sau cùng).
    pub fn bam(&mut self, t: u32, phu: PhimPhu, xem: u32, so_trang: u32) -> u32 {
        let tat_ca: Vec<u32> = (0..so_trang).collect();
        if !phu.ctrl && !phu.shift {
            self.bo.chon_rieng(t);
            return t;
        }
        // Chưa chọn gì: trang đang xem là điểm xuất phát của dải / lần thêm
        if self.bo.so_luong() == 0 {
            self.bo.chon_rieng(xem);
        }
        if phu.shift && self.bo.neo.is_none() {
            self.bo.neo = Some(xem);
        }
        self.bo.nhan(Some(t), phu, &tat_ca);
        self.bo.tha();
        if self.bo.so_luong() == 0 {
            self.bo.chon_rieng(xem);
            return xem;
        }
        if self.bo.co(t) {
            t
        } else if self.bo.co(xem) {
            xem
        } else {
            self.bo.theo_thu_tu(&tat_ca).last().copied().unwrap_or(xem)
        }
    }

    /// Ctrl+A: mọi trang.
    pub fn chon_het(&mut self, so_trang: u32) {
        let tat_ca: Vec<u32> = (0..so_trang).collect();
        self.bo.chon_tat(&tat_ca);
    }

    /// Esc: về chỉ trang đang xem.
    pub fn ve_trang_xem(&mut self, xem: u32) {
        self.bo.chon_rieng(xem);
    }

    /// Bỏ lựa chọn (đổi file).
    pub fn bo_het(&mut self) {
        self.bo.bo_het();
    }

    /// Bỏ khỏi lựa chọn các trang vượt số trang file.
    pub fn giu_trong(&mut self, so_trang: u32) {
        let tat_ca: Vec<u32> = (0..so_trang).collect();
        self.bo.giu_trong(&tat_ca);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CTRL: PhimPhu = PhimPhu { ctrl: true, shift: false };
    const SHIFT: PhimPhu = PhimPhu { ctrl: false, shift: true };
    const KHONG: PhimPhu = PhimPhu { ctrl: false, shift: false };

    #[test]
    fn chua_chon_thi_chi_trang_dang_xem_va_bam_chon_rieng() {
        let mut c = ChonTrang::default();
        assert_eq!(c.ds(3, 10), vec![3]);
        assert_eq!(c.bam(5, KHONG, 3, 10), 5);
        assert_eq!(c.ds(5, 10), vec![5]);
        assert_eq!(c.bam(5, KHONG, 5, 10), 5, "bấm lại trang đã chọn vẫn giữ nó (trang đang xem luôn trong lựa chọn)");
        assert_eq!(c.ds(5, 10), vec![5]);
    }

    #[test]
    fn ctrl_them_bo_va_giu_trang_xem_trong_lua_chon() {
        let mut c = ChonTrang::default();
        assert_eq!(c.bam(2, KHONG, 0, 10), 2);
        assert_eq!(c.bam(6, CTRL, 2, 10), 6);
        assert_eq!(c.bam(8, CTRL, 6, 10), 8);
        assert_eq!(c.ds(8, 10), vec![2, 6, 8]);
        assert_eq!(c.so_luong(8, 10), 3);
        // Bỏ trang đang xem → trang đang xem chuyển sang trang chọn còn lại
        let xem = c.bam(8, CTRL, 8, 10);
        assert_eq!(c.ds(xem, 10), vec![2, 6]);
        assert_eq!(xem, 6);
        // Ctrl + bấm khi chưa chọn gì: trang đang xem + trang bấm
        let mut c = ChonTrang::default();
        assert_eq!(c.bam(4, CTRL, 1, 10), 4);
        assert_eq!(c.ds(4, 10), vec![1, 4]);
        // Bỏ nốt trang cuối → về trang đang xem
        let mut c = ChonTrang::default();
        c.bam(3, KHONG, 0, 10);
        assert_eq!(c.bam(3, CTRL, 3, 10), 3);
        assert_eq!(c.ds(3, 10), vec![3]);
        // Chọn 1 trang rồi xem trang khác: áp cho trang đang xem
        let mut c = ChonTrang::default();
        c.bam(3, KHONG, 0, 10);
        assert_eq!(c.ds(7, 10), vec![7]);
    }

    #[test]
    fn shift_chon_dai_tu_neo() {
        let mut c = ChonTrang::default();
        c.bam(2, KHONG, 0, 10);
        assert_eq!(c.bam(5, SHIFT, 2, 10), 5);
        assert_eq!(c.ds(5, 10), vec![2, 3, 4, 5]);
        // Neo giữ nguyên: Shift tới trang 0 chọn lại dải 0..=2
        assert_eq!(c.bam(0, SHIFT, 5, 10), 0);
        assert_eq!(c.ds(0, 10), vec![0, 1, 2]);
        // Chưa chọn gì: neo = trang đang xem
        let mut c = ChonTrang::default();
        assert_eq!(c.bam(4, SHIFT, 1, 10), 4);
        assert_eq!(c.ds(4, 10), vec![1, 2, 3, 4]);
    }

    #[test]
    fn ctrl_a_esc_va_trang_xem_ngoai_lua_chon() {
        let mut c = ChonTrang::default();
        c.chon_het(6);
        assert_eq!(c.ds(2, 6), vec![0, 1, 2, 3, 4, 5]);
        assert!(c.nhieu());
        c.ve_trang_xem(3);
        assert_eq!(c.ds(3, 6), vec![3]);
        // Lựa chọn nhiều trang áp dù đang xem trang ngoài nó; vẽ trên trang ngoài lựa chọn thì chỉ trang đó
        c.bam(1, KHONG, 3, 6);
        c.bam(2, CTRL, 1, 6);
        assert_eq!(c.ds(5, 6), vec![1, 2]);
        assert_eq!((c.ds_ve(5, 6), c.ds_ve(2, 6)), (vec![5], vec![1, 2]));
        c.bo_het();
        assert!(!c.nhieu() && !c.co(1));
        // Đổi sang file ít trang hơn
        c.chon_het(10);
        c.giu_trong(4);
        assert_eq!(c.ds(0, 4), vec![0, 1, 2, 3]);
    }
}
