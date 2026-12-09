//! Thứ tự hiện của lưới có tính ẩn trang (Hiển thị) và chia khối theo văn bản (Sắp xếp ▸ Lát văn bản).

use super::{BangTrang, HienThiTrang, Loc, Sap};

/// Một khối của lưới Lát văn bản: các ô liên tiếp thuộc cùng một văn bản (hoặc cùng đoạn ngoài mọi văn bản).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KhoiVanBan {
    pub ho_so: u32,
    /// Số thứ tự văn bản trong hồ sơ (như tab Văn bản); `None` = đoạn trang ngoài mọi văn bản (Index, dải toàn trắng).
    pub so_vb: Option<usize>,
    /// Số trang của văn bản (trang giữ lại khi tách) hoặc của đoạn ngoài văn bản; không phụ thuộc trang đang ẩn.
    pub so_trang: usize,
    /// Số ô đang hiện trong khối (luôn > 0).
    pub so_o: usize,
}

/// Khối đang gom: (văn bản chứa, số trang chưa xoá, số ô hiện).
type DangGom = (Option<usize>, usize, usize);

impl BangTrang {
    /// Thứ tự hiện của lưới (bỏ trang đã xoá và trang bị ẩn theo `an`): theo hồ sơ, trong hồ sơ theo thứ tự trang hiện
    /// tại hoặc dung lượng. Kèm các khối khi `sap` = Lát văn bản và bộ lọc Tất cả (còn lại khối rỗng).
    pub fn thu_tu_hien(&self, l: Loc, ho_so: Option<u32>, sap: Sap, an: HienThiTrang) -> (Vec<u32>, Vec<KhoiVanBan>) {
        self.thu_tu_hien_loc(l, ho_so, sap, an, &|_| true)
    }

    /// Như `thu_tu_hien`, thêm điều kiện trang `khop` (Lọc nâng cao): trang không khớp không có ô, không tính vào khối.
    pub fn thu_tu_hien_loc(&self, l: Loc, ho_so: Option<u32>, sap: Sap, an: HienThiTrang, khop: &dyn Fn(u32) -> bool) -> (Vec<u32>, Vec<KhoiVanBan>) {
        let ho_so_hien: Vec<usize> = match ho_so {
            Some(h) => (h as usize..self.ho_so.len()).take(1).collect(),
            None => (0..self.ho_so.len()).collect(),
        };
        let hien = |k: u32| self.thuoc_loc(k, l) && !an.an(self.trang[k as usize].nhan()) && khop(k);
        if sap == Sap::LatVanBan && l == Loc::TatCa {
            let (mut ds, mut khoi) = (Vec::new(), Vec::new());
            for h in ho_so_hien {
                self.lat_ho_so(h, &hien, &mut ds, &mut khoi);
            }
            return (ds, khoi);
        }
        let mut ds: Vec<u32> = ho_so_hien.into_iter().flat_map(|h| self.hoan_vi[h].iter().map(move |&so| self.dau[h] + so - 1)).filter(|&k| hien(k)).collect();
        match sap {
            Sap::ThuTu | Sap::LatVanBan => {}
            Sap::DungLuongTang => ds.sort_by_key(|&k| self.trang[k as usize].dung_luong),
            Sap::DungLuongGiam => ds.sort_by_key(|&k| std::cmp::Reverse(self.trang[k as usize].dung_luong)),
        }
        (ds, Vec::new())
    }

    /// Thêm các ô và khối của hồ sơ `h`: mỗi lần đổi văn bản (theo vị trí) mở khối mới; khối không còn ô nào hiện thì bỏ.
    fn lat_ho_so(&self, h: usize, hien: &impl Fn(u32) -> bool, ds: &mut Vec<u32>, khoi: &mut Vec<KhoiVanBan>) {
        let dai = self.van_ban(h);
        // Văn bản chứa vị trí p (0-based): dải [tu, den] 1-based, không chồng nhau
        let mut vb_tai: Vec<Option<usize>> = vec![None; self.hoan_vi[h].len()];
        for (i, vb) in dai.van_ban.iter().enumerate() {
            vb_tai[vb.tu - 1..vb.den].fill(Some(i));
        }
        let dong = |dang: DangGom, khoi: &mut Vec<KhoiVanBan>| {
            let (vb, so_ngoai, so_o) = dang;
            if so_o > 0 {
                let so_trang = vb.map_or(so_ngoai, |i| dai.van_ban[i].trang_giu.len());
                khoi.push(KhoiVanBan { ho_so: h as u32, so_vb: vb.map(|i| dai.van_ban[i].so), so_trang, so_o });
            }
        };
        let mut dang: Option<DangGom> = None;
        for (p, &so) in self.hoan_vi[h].iter().enumerate() {
            let k = self.dau[h] + so - 1;
            let vb = vb_tai[p];
            let mut d = match dang.take() {
                Some(d) if d.0 == vb => d,
                cu => {
                    if let Some(cu) = cu {
                        dong(cu, khoi);
                    }
                    (vb, 0, 0)
                }
            };
            if !self.trang[k as usize].da_xoa() {
                d.1 += 1;
            }
            if hien(k) {
                d.2 += 1;
                ds.push(k);
            }
            dang = Some(d);
        }
        if let Some(d) = dang {
            dong(d, khoi);
        }
    }
}
