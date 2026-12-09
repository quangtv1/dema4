//! Lọc hồ sơ ở cột trái tab Hồ sơ: ô Tìm kiếm (theo tên, không dấu) + Lọc nâng cao (khổ / chiều / dải trang) dùng chung
//! với Xóa ghim (`giao_dien::loc_nang_cao`), nằm ở đáy cột, trên dải thu gọn.
//!
//! Lọc **chỉ là hiển thị**: cột hồ sơ, lưới tab Hồ sơ (khi xem Tất cả) và danh sách văn bản chỉ còn hồ sơ khớp; nhãn,
//! thứ tự trang và kết quả Tách không đổi (nút Tách vẫn tách toàn bộ thư mục). Khổ trang lấy từ `TrangMeta.rong / cao`
//! (điểm PDF) của dữ liệu đã phân tích — không đọc / render thêm.

use eframe::egui::{self, Color32};

use crate::chung::pdf::dem::QuyTac;
use crate::giao_dien::loc_nang_cao::{self, khop_nang_cao, khop_ten, LocNangCao, ThongSoKhoi, ThongTinFile};

use super::bang_trang::{BangTrang, HienThiTrang, KhoiVanBan, Loc, Sap};
use super::ManTach;

/// Dữ liệu quyết định kết quả lọc: đổi 1 trong các mục này thì tính lại.
#[derive(Clone, PartialEq)]
struct KhoaLoc {
    /// Bảng trang: `phien_ban` + địa chỉ / số phần tử của mảng trang (bảng mới thay bảng cũ thì khác).
    bang: (u64, usize, usize),
    tim: String,
    nang_cao: Option<LocNangCao>,
    quy_tac: QuyTac,
}

/// Khổ / chiều từng hồ sơ kèm khoá bảng trang đã tính ra chúng.
type ThongTinCache = ((u64, usize, usize), Vec<Option<ThongTinFile>>);

/// Bộ nhớ đệm lọc hồ sơ.
#[derive(Default)]
pub(super) struct BoLocHoSo {
    /// Khổ / chiều từng hồ sơ — chỉ phụ thuộc bảng trang (quy tắc xếp khổ áp lúc khớp).
    tt: Option<ThongTinCache>,
    khoa: Option<KhoaLoc>,
    /// `None` = không lọc; `Some(v)`: `v[h]` = hồ sơ h khớp.
    khop: Option<Vec<bool>>,
    /// Tăng mỗi lần kết quả lọc đổi (khoá thứ tự lưới).
    pub phien: u64,
}

fn khoa_bang(b: &BangTrang) -> (u64, usize, usize) {
    (b.phien_ban, b.trang.as_ptr() as usize, b.trang.len())
}

/// Khổ / chiều của từng hồ sơ theo trang gốc (1..=n), từ dữ liệu đã phân tích.
fn thong_tin_ho_so(b: &BangTrang) -> Vec<Option<ThongTinFile>> {
    (0..b.ho_so.len())
        .map(|h| {
            let trang: Vec<(f64, f64)> = (1..=b.so_trang(h)).map(|so| b.trang[b.chi_so(h, so) as usize]).map(|t| (t.rong as f64, t.cao as f64)).collect();
            Some(ThongTinFile { so_trang: trang.len() as u32, trang })
        })
        .collect()
}

impl BoLocHoSo {
    fn hien(&self, h: u32) -> bool {
        self.khop.as_ref().is_none_or(|k| k.get(h as usize).copied().unwrap_or(true))
    }

    fn loc_trang(&self, b: &BangTrang, ho_so_loc: Option<u32>, ds: &mut Vec<u32>, khoi: &mut Vec<KhoiVanBan>) {
        if ho_so_loc.is_some() || self.khop.is_none() {
            return;
        }
        ds.retain(|&k| self.hien(b.trang[k as usize].ho_so));
        khoi.retain(|k| self.hien(k.ho_so));
    }
}

/// Thứ tự hiện của lưới với bộ lọc `l`, đã bỏ trang của hồ sơ không khớp.
pub(super) fn thu_tu_hien_da_loc(b: &BangTrang, bo: &BoLocHoSo, ho_so_loc: Option<u32>, l: Loc, sap: Sap, an: HienThiTrang) -> (Vec<u32>, Vec<KhoiVanBan>) {
    let (mut ds, mut khoi) = b.thu_tu_hien(l, ho_so_loc, sap, an);
    bo.loc_trang(b, ho_so_loc, &mut ds, &mut khoi);
    (ds, khoi)
}

impl ManTach {
    /// Đang lọc hồ sơ (có chữ tìm hoặc Lọc nâng cao đang áp).
    pub(super) fn dang_loc_ho_so(&self) -> bool {
        self.bo_loc_hs.khop.is_some()
    }

    /// Hồ sơ `h` có hiện không (không lọc = hiện hết).
    pub(super) fn ho_so_hien(&self, h: u32) -> bool {
        self.bo_loc_hs.hien(h)
    }

    /// Tính lại tập hồ sơ khớp khi ô tìm, điều kiện, quy tắc xếp khổ hoặc bảng trang đổi (rẻ khi không đổi).
    pub(super) fn cap_nhat_loc_hs(&mut self) {
        let loc = &mut self.bo_loc_hs;
        let Some(b) = &self.bang else {
            loc.khop = None;
            loc.khoa = None;
            return;
        };
        let tim = self.tim_hs.trim();
        let nang_cao = self.loc_hs.dang_loc();
        if tim.is_empty() && nang_cao.is_none() {
            if loc.khop.take().is_some() {
                loc.phien += 1;
            }
            loc.khoa = None;
            return;
        }
        let khoa = KhoaLoc { bang: khoa_bang(b), tim: tim.to_string(), nang_cao: nang_cao.cloned(), quy_tac: self.quy_tac };
        if loc.khoa.as_ref() == Some(&khoa) {
            return;
        }
        let khop: Vec<bool> = match &khoa.nang_cao {
            None => (0..b.ho_so.len()).map(|h| khop_ten(self.ten_cot.get(h).unwrap_or(&b.ho_so[h]), tim)).collect(),
            Some(nc) => {
                let tt = Self::tt_ho_so(&mut loc.tt, b);
                (0..b.ho_so.len()).map(|h| khop_ten(self.ten_cot.get(h).unwrap_or(&b.ho_so[h]), tim) && tt[h].as_ref().is_some_and(|t| khop_nang_cao(t, nc, &self.quy_tac))).collect()
            }
        };
        loc.khoa = Some(khoa);
        loc.khop = Some(khop);
        loc.phien += 1;
    }

    fn tt_ho_so<'a>(bo: &'a mut Option<ThongTinCache>, b: &BangTrang) -> &'a [Option<ThongTinFile>] {
        let k = khoa_bang(b);
        if bo.as_ref().is_none_or(|(c, _)| *c != k) {
            *bo = Some((k, thong_tin_ho_so(b)));
        }
        &bo.as_ref().expect("vừa đặt").1
    }

    /// Bỏ trang của hồ sơ không khớp khỏi danh sách (chỉ khi đang xem Tất cả hồ sơ; chọn riêng 1 hồ sơ thì giữ nguyên).
    pub(super) fn loc_trang_theo_ho_so(&self, b: &BangTrang, ds: &mut Vec<u32>) {
        self.bo_loc_hs.loc_trang(b, self.ho_so_loc, ds, &mut Vec::new());
    }

    /// Khối Tìm kiếm + Lọc nâng cao ở đáy cột trái (trên dải thu gọn). Chưa Phân tích: chỉ có ô Tìm kiếm (theo tên PDF).
    pub(super) fn khoi_loc_ho_so(&mut self, ui: &mut egui::Ui) {
        let phien = self.bo_loc_hs.phien;
        let (co_mat, dem) = match &self.bang {
            Some(b) => {
                let tt = Self::tt_ho_so(&mut self.bo_loc_hs.tt, b);
                (Some(loc_nang_cao::co_mat(tt, &self.quy_tac)), self.bo_loc_hs.khop.as_ref().map(|k| (k.iter().filter(|&&x| x).count(), k.len())))
            }
            None => {
                let x = &self.xem_truoc;
                (None, (!self.tim_hs.trim().is_empty() && !x.ten.is_empty()).then(|| (x.ten.iter().filter(|t| khop_ten(t, &self.tim_hs)).count(), x.ten.len())))
            }
        };
        let khung = egui::Frame::new().fill(Color32::WHITE);
        egui::Panel::bottom("tach_loc_ho_so").resizable(false).show_separator_line(false).frame(khung).show(ui, |ui| {
            loc_nang_cao::ve(ui, &mut self.loc_hs, ThongSoKhoi { don_vi: "hồ sơ", co_mat, tim: Some((&mut self.tim_hs, "Tìm hồ sơ")), dem });
        });
        // Gõ chữ / bấm Áp dụng xảy ra sau khi lưới đã tính thứ tự của khung này → vẽ lại ngay để lưới theo kịp
        self.cap_nhat_loc_hs();
        if self.bo_loc_hs.phien != phien {
            ui.ctx().request_repaint();
        }
    }
}
