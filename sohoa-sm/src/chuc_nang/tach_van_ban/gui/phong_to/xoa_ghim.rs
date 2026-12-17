//! Xóa ghim trong hộp Xem lớn: trạng thái công cụ và phần tính thuần (đổi toạ độ màn ↔ tỉ lệ trang theo góc xoay, phạm
//! vi trang, nhóm trang theo vùng bảo vệ, dựng `LanXoa`). Phần vẽ / chuột ở `ve_xoa_ghim.rs`.
//!
//! Toạ độ lưu là **tỉ lệ trang như MuPDF hiển thị** (chưa gồm xoay thêm của Tách) — như `LanXoa`. Ảnh lớn được xoay
//! bằng UV theo `t.sua.goc` (theo kim đồng hồ) nên điểm màn phải qua phép xoay ngược mới ra toạ độ trang.

use std::collections::HashMap;
use std::time::Instant;

use eframe::egui::{Pos2, Rect};

use crate::chuc_nang::tach_van_ban::core::xoa_ghim_trang::{HinhXoa, LanXoa, LocTrang, TapTrang, VungBaoVe};
use crate::chuc_nang::tach_van_ban::gui::bang_trang::BangTrang;
use crate::chuc_nang::xoa_ghim::core::net_but::{DauBut, NetBut, BE_DAY_MAC_DINH, BE_DAY_MAX, BE_DAY_MIN, MUC_MAC_DINH, TOI_DA_DIEM};
use crate::chuc_nang::xoa_ghim::core::vung::ApTrang;

/// Vùng kéo nhỏ hơn mức này (tỉ lệ trang, mỗi chiều) coi như bấm nhầm.
pub const VUNG_TOI_THIEU: f32 = 0.01;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum CongCu {
    /// Không vẽ (chọn / xoá vùng bảo vệ).
    Tat,
    /// Vùng xoá chữ nhật (−).
    Xoa,
    /// Vùng bảo vệ chữ nhật (+).
    BaoVe,
    /// Bút lông xoá.
    #[default]
    But,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum PhamVi {
    MoiTrang,
    TrangLe,
    TrangChan,
    #[default]
    TrangChon,
}

impl PhamVi {
    pub const TAT_CA: [PhamVi; 4] = [PhamVi::MoiTrang, PhamVi::TrangLe, PhamVi::TrangChan, PhamVi::TrangChon];

    pub fn ten(self) -> &'static str {
        match self {
            PhamVi::MoiTrang => "Mọi trang",
            PhamVi::TrangLe => "Trang lẻ",
            PhamVi::TrangChan => "Trang chẵn",
            PhamVi::TrangChon => "Trang chọn",
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            PhamVi::MoiTrang => "moi_trang",
            PhamVi::TrangLe => "trang_le",
            PhamVi::TrangChan => "trang_chan",
            PhamVi::TrangChon => "trang_nay",
        }
    }

    pub fn tip(self, so_chon: usize) -> String {
        match self {
            PhamVi::MoiTrang => "Áp cho: mọi trang đang hiện trên lưới của hồ sơ".into(),
            PhamVi::TrangLe => "Áp cho: trang lẻ (1, 3, 5…) đang hiện của hồ sơ".into(),
            PhamVi::TrangChan => "Áp cho: trang chẵn (2, 4, 6…) đang hiện của hồ sơ".into(),
            PhamVi::TrangChon => format!("Áp cho: các trang đang chọn ({so_chon}) và trang đang xem — chọn trang trên lưới (Ctrl/Cmd + bấm, Shift + bấm)"),
        }
    }

    fn loc(self) -> LocTrang {
        match self {
            PhamVi::TrangLe => LocTrang::Le,
            PhamVi::TrangChan => LocTrang::Chan,
            _ => LocTrang::Moi,
        }
    }
}

/// Menu nổi đang mở của nhóm Xóa ghim.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pop {
    But,
    Pham,
    Them,
}

/// Vùng bảo vệ (+) trong hộp: chỉ chặn các lần xoá **tạo sau** (chụp vào `chan` lúc xoá); không lưu kho.
#[derive(Clone, Debug, PartialEq)]
pub struct VungBv {
    pub id: u32,
    pub ho_so: usize,
    pub trang: TapTrang,
    pub x: f32,
    pub y: f32,
    pub rong: f32,
    pub cao: f32,
}

impl VungBv {
    pub fn ap_trang(&self, ho_so: usize, so: u32) -> bool {
        self.ho_so == ho_so && self.trang.ap_dung(so)
    }

    pub fn vung(&self) -> VungBaoVe {
        VungBaoVe { x: self.x, y: self.y, rong: self.rong, cao: self.cao }
    }
}

/// Hình phủ tạm màu giấy vừa xoá (đến khi ảnh thật về).
#[derive(Clone, Debug, PartialEq)]
pub enum HinhPhu {
    ChuNhat { x: f32, y: f32, rong: f32, cao: f32 },
    Net { diem: Vec<(f32, f32)>, be_day: u32 },
}

#[derive(Clone, Debug, PartialEq)]
pub struct PhuTam {
    pub hinh: HinhPhu,
    pub nen_trang: bool,
}

/// Lượt kéo đang diễn ra trên ảnh lớn.
#[derive(Clone, Debug, PartialEq)]
pub struct Keo {
    pub cong_cu: CongCu,
    /// Chữ nhật: 2 điểm (đầu, hiện tại). Bút: các điểm của nét. Toạ độ tỉ lệ trang.
    pub diem: Vec<(f32, f32)>,
}

/// Trạng thái công cụ Xóa ghim của hộp.
#[derive(Debug)]
pub struct XoaGhimHop {
    /// Hộp đang mở (để đặt lại công cụ mỗi lần mở).
    pub dang_mo: bool,
    pub cong_cu: CongCu,
    pub be_day: u32,
    pub dau: DauBut,
    pub pham: PhamVi,
    pub ai: bool,
    pub nen_trang: bool,
    pub keo: Option<Keo>,
    pub bao_ve: Vec<VungBv>,
    pub chon_bv: Vec<u32>,
    pub hoi_xoa_ve: bool,
    pub pop: Option<Pop>,
    pub phu_tam: HashMap<u32, Vec<PhuTam>>,
    /// Khung ảnh lớn đã vẽ ở khung trước + góc xoay (kiểm thử và đo).
    pub vung_anh: Option<(Rect, u16)>,
    /// Lúc thả chuột + trang → đo thời gian tới khi ảnh đúng hiện ra.
    pub tha_luc: Option<(u32, Instant)>,
    /// Lúc mở hộp (đo ảnh tạm / ảnh đúng).
    pub mo_luc: Option<Instant>,
    /// Lần đổi độ to / đầu bút gần nhất — hiện đầu bút cỡ thật giữa trang một lúc.
    pub xem_co: Option<Instant>,
    /// Hướng duyệt gần nhất (+1 tới, −1 lùi) và vị trí trang ở khung trước — cho prefetch lân cận.
    pub huong: i32,
    pub i_truoc: usize,
    /// Số đo (ms): thả chuột → ảnh đúng hiện ra; mở hộp → ảnh đầu tiên hiện ra.
    pub do_tha_in_ms: Option<f32>,
    pub do_mo_ms: Option<f32>,
    id_ke: u32,
    /// Hiệu ứng chuyển trang: số lần đổi trang (khoá của giá trị chuyển động), ảnh đang hiện và ảnh trang trước
    /// (mờ ra trong lúc ảnh mới trượt + mờ vào). Chỉ để vẽ, không ảnh hưởng dữ liệu.
    pub so_chuyen: u32,
    pub anh_hien: Option<AnhChuyen>,
    pub anh_cu: Option<AnhChuyen>,
}

/// Ảnh 1 trang đã vẽ ở hộp: texture, góc xoay, kích thước vẽ (px màn).
#[derive(Clone)]
pub struct AnhChuyen {
    pub tex: eframe::egui::TextureHandle,
    pub goc: u16,
    pub kich: eframe::egui::Vec2,
}

impl std::fmt::Debug for AnhChuyen {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AnhChuyen").field("goc", &self.goc).field("kich", &self.kich).finish_non_exhaustive()
    }
}

impl Default for XoaGhimHop {
    fn default() -> Self {
        Self {
            dang_mo: false,
            cong_cu: CongCu::But,
            be_day: BE_DAY_MAC_DINH,
            dau: DauBut::ChoiDay,
            pham: PhamVi::TrangChon,
            ai: false,
            nen_trang: false,
            keo: None,
            bao_ve: Vec::new(),
            chon_bv: Vec::new(),
            hoi_xoa_ve: false,
            pop: None,
            phu_tam: HashMap::new(),
            vung_anh: None,
            tha_luc: None,
            mo_luc: None,
            xem_co: None,
            huong: 1,
            i_truoc: 0,
            do_tha_in_ms: None,
            do_mo_ms: None,
            id_ke: 1,
            so_chuyen: 0,
            anh_hien: None,
            anh_cu: None,
        }
    }
}

impl XoaGhimHop {
    /// Mở hộp: bút bật sẵn, phạm vi Trang chọn, bỏ trạng thái dở dang. Vùng bảo vệ đã vẽ giữ nguyên.
    pub fn mo_hop(&mut self) {
        self.dang_mo = true;
        self.cong_cu = CongCu::But;
        self.pham = PhamVi::TrangChon;
        self.keo = None;
        self.chon_bv.clear();
        self.hoi_xoa_ve = false;
        self.pop = None;
        self.phu_tam.clear();
        self.mo_luc = Some(Instant::now());
    }

    pub fn dong_hop(&mut self) {
        self.dang_mo = false;
        self.keo = None;
        self.pop = None;
        self.hoi_xoa_ve = false;
    }

    /// P: bật / tắt bút.
    pub fn bat_tat_but(&mut self) {
        self.cong_cu = if self.cong_cu == CongCu::But { CongCu::Tat } else { CongCu::But };
        self.keo = None;
        self.chon_bv.clear();
    }

    /// Chọn công cụ (bấm lại cùng nút thì tắt). Bật công cụ vẽ thì bỏ chọn vùng bảo vệ.
    pub fn chon_cong_cu(&mut self, c: CongCu) {
        self.cong_cu = if self.cong_cu == c { CongCu::Tat } else { c };
        self.keo = None;
        if self.cong_cu != CongCu::Tat {
            self.chon_bv.clear();
        }
    }

    /// `[` / `]`: đổi độ to (nhân 1,15; Shift 1,6; ít nhất ±1), kẹp trong khoảng cho phép.
    pub fn doi_co(&mut self, tang: bool, buoc_lon: bool) {
        let he_so = if buoc_lon { 1.6 } else { 1.15 };
        let c = self.be_day as f32;
        let moi = if tang { (c * he_so).max(c + 1.0) } else { (c / he_so).min(c - 1.0) };
        self.dat_co(moi.round() as i64);
        self.xem_co = Some(Instant::now());
    }

    pub fn dat_co(&mut self, c: i64) {
        self.be_day = c.clamp(i64::from(BE_DAY_MIN), i64::from(BE_DAY_MAX)) as u32;
    }

    /// Esc khi đang mở hộp hỏi Xoá vẽ / menu nổi (độ to bút, phạm vi, thêm): đóng đúng cái đó. `true` nếu đã bắt Esc.
    pub fn dong_menu(&mut self) -> bool {
        if self.hoi_xoa_ve {
            self.hoi_xoa_ve = false;
        } else if self.pop.is_some() {
            self.pop = None;
        } else {
            return false;
        }
        true
    }

    pub fn cap_id(&mut self) -> u32 {
        let i = self.id_ke;
        self.id_ke += 1;
        i
    }

    /// Vùng bảo vệ áp cho trang `so` của hồ sơ `h`.
    pub fn bao_ve_trang(&self, h: usize, so: u32) -> impl Iterator<Item = &VungBv> {
        self.bao_ve.iter().filter(move |v| v.ap_trang(h, so))
    }

    /// Bỏ các vùng bảo vệ đang chọn; trả số vùng bỏ.
    pub fn xoa_bao_ve_chon(&mut self) -> usize {
        let truoc = self.bao_ve.len();
        let chon = std::mem::take(&mut self.chon_bv);
        self.bao_ve.retain(|v| !chon.contains(&v.id));
        truoc - self.bao_ve.len()
    }
}

// ---- Toạ độ ----

/// Điểm màn trong khung ảnh đã xoay `goc` (theo kim) → toạ độ tỉ lệ trang chưa xoay, kẹp trong [0, 1].
pub fn man_sang_trang(p: Pos2, hop: Rect, goc: u16) -> (f32, f32) {
    let (x, y) = man_sang_trang_tu_do(p, hop, goc);
    (x.clamp(0.0, 1.0), y.clamp(0.0, 1.0))
}

/// Như `man_sang_trang` nhưng không bám vào trang: điểm ngoài trang cho toạ độ < 0 hoặc > 1 (nét bút kéo ra ngoài).
pub fn man_sang_trang_tu_do(p: Pos2, hop: Rect, goc: u16) -> (f32, f32) {
    let x = (p.x - hop.left()) / hop.width().max(1e-3);
    let y = (p.y - hop.top()) / hop.height().max(1e-3);
    match goc % 360 {
        90 => (y, 1.0 - x),
        180 => (1.0 - x, 1.0 - y),
        270 => (1.0 - y, x),
        _ => (x, y),
    }
}

/// Toạ độ tỉ lệ trang chưa xoay → điểm màn trong khung ảnh đã xoay `goc` (nghịch đảo của `man_sang_trang`).
pub fn trang_sang_man(p: (f32, f32), hop: Rect, goc: u16) -> Pos2 {
    let (u, v) = p;
    let (x, y) = match goc % 360 {
        90 => (1.0 - v, u),
        180 => (1.0 - u, 1.0 - v),
        270 => (v, 1.0 - u),
        _ => (u, v),
    };
    Pos2::new(hop.left() + x * hop.width(), hop.top() + y * hop.height())
}

/// Chiều dài màn của cạnh ngang trang (trục x của trang chưa xoay) — cơ sở đổi điểm ảnh @120 dpi ra điểm màn.
pub fn rong_trang_man(hop: Rect, goc: u16) -> f32 {
    if goc % 180 == 90 { hop.height() } else { hop.width() }
}

/// Bán kính màn của nét bề dày `be_day` (điểm ảnh @120 dpi) trên trang rộng `rong_pt` điểm PDF.
pub fn ban_kinh_man(be_day: u32, rong_pt: f32, hop: Rect, goc: u16) -> f32 {
    (be_day as f32 / 2.0) * (72.0 / 120.0) / rong_pt.max(1.0) * rong_trang_man(hop, goc)
}

/// Hình chữ nhật (x, y, rộng, cao; tỉ lệ trang) từ 2 điểm kéo.
pub fn chu_nhat_tu_diem(a: (f32, f32), b: (f32, f32)) -> (f32, f32, f32, f32) {
    (a.0.min(b.0), a.1.min(b.1), (a.0 - b.0).abs(), (a.1 - b.1).abs())
}

// ---- Phạm vi ----

/// Phạm vi → (hồ sơ, tập trang gốc) cho lần xoá / vùng bảo vệ mới.
///
/// `hien`: các trang đang hiện (đã bỏ trang ẩn theo Hiển thị) của danh sách hộp; `chon`: trang đang chọn trên lưới;
/// `k`: trang đang xem. Mọi trang / Lẻ / Chẵn: chỉ trang đang hiện của hồ sơ chứa `k`. Trang chọn: trang chọn + `k`,
/// gom theo hồ sơ. Lẻ / Chẵn tính theo số trang gốc (`so`) vì lần xoá lưu theo trang gốc.
pub fn tap_theo_pham_vi(pham: PhamVi, b: &BangTrang, hien: &[u32], chon: &[u32], k: u32) -> Vec<(usize, TapTrang)> {
    let h_k = b.trang[k as usize].ho_so as usize;
    match pham {
        PhamVi::TrangChon => {
            let mut theo_hs: std::collections::BTreeMap<usize, Vec<u32>> = std::collections::BTreeMap::new();
            for &x in chon.iter().chain(std::iter::once(&k)) {
                let t = &b.trang[x as usize];
                theo_hs.entry(t.ho_so as usize).or_default().push(t.so);
            }
            theo_hs.into_iter().map(|(h, sos)| (h, TapTrang::moi(sos, LocTrang::Moi))).collect()
        }
        _ => {
            let sos: Vec<u32> = hien.iter().map(|&x| &b.trang[x as usize]).filter(|t| t.ho_so as usize == h_k).map(|t| t.so).collect();
            let tap = TapTrang::moi(sos, pham.loc());
            vec![(h_k, tap)]
        }
    }
}

/// Các trang của `tap` thật sự áp (qua lọc lẻ / chẵn).
fn trang_ap(tap: &TapTrang) -> Vec<u32> {
    tap.tap().iter().copied().filter(|&s| tap.ap_dung(s)).collect()
}

/// Chia tập trang theo bộ vùng bảo vệ áp cho từng trang: trang cùng bộ gom 1 nhóm (mỗi nhóm → 1 lần xoá với `chan`
/// riêng, để vùng bảo vệ chỉ phạm vi của nó không chặn nhầm trang khác). Trả (id vùng bảo vệ, tập trang của nhóm).
pub fn nhom_theo_bao_ve(bv: &[VungBv], h: usize, tap: &TapTrang) -> Vec<(Vec<u32>, TapTrang)> {
    let mut nhom: Vec<(Vec<u32>, Vec<u32>)> = Vec::new();
    for so in trang_ap(tap) {
        let ids: Vec<u32> = bv.iter().filter(|v| v.ap_trang(h, so)).map(|v| v.id).collect();
        match nhom.iter_mut().find(|(i, _)| *i == ids) {
            Some((_, sos)) => sos.push(so),
            None => nhom.push((ids, vec![so])),
        }
    }
    let loc = tap_loc(tap);
    nhom.into_iter().map(|(ids, sos)| (ids, TapTrang::moi(sos, loc))).collect()
}

fn tap_loc(tap: &TapTrang) -> LocTrang {
    tap.loc
}

/// Hình xoá từ lượt kéo; `None` nếu quá nhỏ / không hợp lệ.
pub fn hinh_tu_keo(keo: &Keo, be_day: u32, dau: DauBut) -> Option<HinhXoa> {
    match keo.cong_cu {
        CongCu::Xoa => {
            let (&a, &b) = (keo.diem.first()?, keo.diem.last()?);
            let (x, y, w, h) = chu_nhat_tu_diem(a, b);
            (w >= VUNG_TOI_THIEU && h >= VUNG_TOI_THIEU).then(|| HinhXoa::chu_nhat(x, y, w, h))
        }
        CongCu::But => {
            let mut diem = keo.diem.clone();
            diem.truncate(TOI_DA_DIEM);
            let net = NetBut { ap_trang: ApTrang::TatCa, muc: MUC_MAC_DINH, be_day_px: be_day, dau, diem };
            net.hop_le().then(|| HinhXoa::net(net))
        }
        _ => None,
    }
}

/// Hình phủ tạm tương ứng với hình xoá.
pub fn hinh_phu(h: &HinhXoa, be_day: u32) -> Option<HinhPhu> {
    match h {
        HinhXoa::Vung(v) => Some(HinhPhu::ChuNhat { x: v.x as f32, y: v.y as f32, rong: v.rong as f32, cao: v.cao as f32 }),
        HinhXoa::Net(n) => Some(HinhPhu::Net { diem: n.diem.clone(), be_day }),
    }
}

/// Dựng các lần xoá cho 1 hình: mỗi (hồ sơ, tập trang) tách tiếp theo vùng bảo vệ. `ai_chan` + `ai_k`: khối AI chụp của
/// trang đang xem `(hồ sơ, số trang gốc)` — chỉ vào nhóm chứa trang đó.
pub fn dung_lan_xoa(hinh: &HinhXoa, tap_hs: &[(usize, TapTrang)], bv: &[VungBv], ai_chan: &[VungBaoVe], ai_k: (usize, u32), nen_trang: bool) -> Vec<(usize, LanXoa)> {
    let mut ra = Vec::new();
    for (h, tap) in tap_hs {
        for (ids, tap_nhom) in nhom_theo_bao_ve(bv, *h, tap) {
            let mut chan: Vec<VungBaoVe> = bv.iter().filter(|v| ids.contains(&v.id)).map(VungBv::vung).collect();
            let co_ai = !ai_chan.is_empty() && *h == ai_k.0 && tap_nhom.ap_dung(ai_k.1);
            if co_ai {
                chan.extend_from_slice(ai_chan);
            }
            ra.push((*h, LanXoa { hinh: hinh.clone(), trang: tap_nhom, chan, ai: co_ai, nen_trang }));
        }
    }
    ra
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chuc_nang::tach_van_ban::core::nhan::Nhan;
    use crate::chuc_nang::tach_van_ban::core::phan_tich::NhanTuDong;
    use crate::chuc_nang::tach_van_ban::gui::bang_trang::{Sua, TrangMeta};

    fn bang(so_trang: &[u32]) -> BangTrang {
        let mut trang = Vec::new();
        for (h, &n) in so_trang.iter().enumerate() {
            for so in 1..=n {
                trang.push(TrangMeta { ho_so: h as u32, so, dung_luong: 1, rong: 595.0, cao: 842.0, dau_dai: false, tu_dong: Some(NhanTuDong { nhan: Nhan::NoiDung, nghi_trang: false, nghi_xoay: None, nghi_tach: false }), sua: Sua::default() });
            }
        }
        BangTrang::moi((0..so_trang.len()).map(|h| format!("h{h}.pdf")).collect(), trang)
    }

    #[test]
    fn toa_do_man_trang_nghich_dao_moi_goc_xoay() {
        let hop = Rect::from_min_size(Pos2::new(100.0, 50.0), eframe::egui::vec2(200.0, 400.0));
        for goc in [0u16, 90, 180, 270] {
            for p in [(0.0f32, 0.0f32), (1.0, 0.0), (0.25, 0.8), (0.5, 0.5), (1.0, 1.0)] {
                let man = trang_sang_man(p, hop, goc);
                assert!(hop.expand(0.01).contains(man), "góc {goc}: {man:?} ngoài khung");
                let lai = man_sang_trang(man, hop, goc);
                assert!((lai.0 - p.0).abs() < 1e-5 && (lai.1 - p.1).abs() < 1e-5, "góc {goc}: {p:?} → {lai:?}");
            }
        }
    }

    #[test]
    fn xoay_90_dua_goc_trai_duoi_len_trai_tren_nhu_anh_hien_thi() {
        // Trang xoay 90° theo kim: góc trái-dưới của trang gốc nằm ở góc trái-trên của ảnh hiện
        let hop = Rect::from_min_size(Pos2::ZERO, eframe::egui::vec2(100.0, 200.0));
        let man = trang_sang_man((0.0, 1.0), hop, 90);
        assert!((man.x - 0.0).abs() < 1e-4 && (man.y - 0.0).abs() < 1e-4, "{man:?}");
        // Điểm màn ở góc phải-trên của ảnh hiện = góc trái-trên của trang gốc
        assert_eq!(man_sang_trang(Pos2::new(100.0, 0.0), hop, 90), (0.0, 0.0));
        assert_eq!(man_sang_trang(Pos2::new(0.0, 0.0), hop, 180), (1.0, 1.0));
        assert_eq!(man_sang_trang(Pos2::new(0.0, 0.0), hop, 270), (1.0, 0.0));
    }

    #[test]
    fn ban_kinh_man_theo_be_ngang_trang_ca_khi_xoay() {
        let hop = Rect::from_min_size(Pos2::ZERO, eframe::egui::vec2(300.0, 424.0));
        // 120 px @120 dpi = 1 inch = 72 pt: nét 120 → bán kính 36 pt trên trang rộng 595 pt
        let r0 = ban_kinh_man(120, 595.0, hop, 0);
        assert!((r0 - 36.0 / 595.0 * 300.0).abs() < 1e-3);
        let hop90 = Rect::from_min_size(Pos2::ZERO, eframe::egui::vec2(424.0, 300.0));
        // Xoay 90: trục ngang của trang nằm dọc trên màn → dùng chiều cao khung
        assert!((ban_kinh_man(120, 595.0, hop90, 90) - r0).abs() < 1e-3);
    }

    #[test]
    fn pham_vi_moi_le_chan_chi_trang_dang_hien_cua_ho_so_dang_xem() {
        let b = bang(&[6, 4]);
        // Hiển thị đã ẩn trang 2 và 5 của hồ sơ 0; hồ sơ 1 cũng nằm trong danh sách hộp
        let hien: Vec<u32> = vec![0, 2, 3, 5, 6, 7, 8, 9];
        let r = tap_theo_pham_vi(PhamVi::MoiTrang, &b, &hien, &[], 0);
        assert_eq!(r.len(), 1);
        assert_eq!((r[0].0, r[0].1.tap(), r[0].1.loc), (0, &[1, 3, 4, 6][..], LocTrang::Moi));
        let le = tap_theo_pham_vi(PhamVi::TrangLe, &b, &hien, &[], 7);
        assert_eq!((le[0].0, le[0].1.tap(), le[0].1.loc), (1, &[1, 2, 3, 4][..], LocTrang::Le));
        assert!(le[0].1.ap_dung(1) && !le[0].1.ap_dung(2));
        let chan = tap_theo_pham_vi(PhamVi::TrangChan, &b, &hien, &[], 0);
        assert_eq!(chan[0].1.loc, LocTrang::Chan);
        assert!(chan[0].1.ap_dung(4) && !chan[0].1.ap_dung(3));
    }

    #[test]
    fn pham_vi_trang_chon_gom_trang_chon_va_trang_dang_xem_theo_ho_so() {
        let b = bang(&[3, 3]);
        // Chọn trang 1 của hồ sơ 0 và trang 2 của hồ sơ 1; đang xem trang 3 của hồ sơ 0
        let r = tap_theo_pham_vi(PhamVi::TrangChon, &b, &[0, 1, 2, 3, 4, 5], &[0, 4], 2);
        assert_eq!(r.len(), 2);
        assert_eq!((r[0].0, r[0].1.tap()), (0, &[1, 3][..]));
        assert_eq!((r[1].0, r[1].1.tap()), (1, &[2][..]));
        // Chỉ trang đang xem
        let r = tap_theo_pham_vi(PhamVi::TrangChon, &b, &[], &[], 4);
        assert_eq!((r.len(), r[0].0, r[0].1.tap()), (1, 1, &[2][..]));
    }

    fn bv(id: u32, h: usize, trang: &[u32]) -> VungBv {
        VungBv { id, ho_so: h, trang: TapTrang::moi(trang.iter().copied(), LocTrang::Moi), x: 0.1, y: 0.1, rong: 0.2, cao: 0.2 }
    }

    #[test]
    fn nhom_theo_bao_ve_tach_trang_co_bo_vung_bao_ve_khac_nhau() {
        let tap = TapTrang::moi([1, 2, 3, 4], LocTrang::Moi);
        let v = [bv(1, 0, &[1, 2]), bv(2, 0, &[2]), bv(3, 1, &[1, 3, 4])];
        let n = nhom_theo_bao_ve(&v, 0, &tap);
        let khoa: Vec<(Vec<u32>, Vec<u32>)> = n.iter().map(|(i, t)| (i.clone(), t.tap().to_vec())).collect();
        assert_eq!(khoa, vec![(vec![1], vec![1]), (vec![1, 2], vec![2]), (vec![], vec![3, 4])]);
    }

    #[test]
    fn dung_lan_xoa_chup_bao_ve_va_ai_chi_vao_nhom_cua_trang_dang_xem() {
        let hinh = HinhXoa::chu_nhat(0.5, 0.5, 0.2, 0.2);
        let tap = vec![(0usize, TapTrang::moi([1, 2, 3], LocTrang::Moi))];
        let v = [bv(7, 0, &[1])];
        let ai = [VungBaoVe { x: 0.0, y: 0.0, rong: 0.3, cao: 0.1 }];
        let r = dung_lan_xoa(&hinh, &tap, &v, &ai, (0, 3), true);
        assert_eq!(r.len(), 2, "trang 1 có bảo vệ riêng, trang 2–3 không");
        let (_, l1) = &r[0];
        assert_eq!((l1.trang.tap(), l1.chan.len(), l1.ai, l1.nen_trang), (&[1][..], 1, false, true));
        let (_, l23) = &r[1];
        assert_eq!((l23.trang.tap(), l23.chan.len(), l23.ai), (&[2, 3][..], 1, true), "khối AI của trang 3 chụp vào nhóm của nó");
        // Không bật AI → không có khối nào
        let r = dung_lan_xoa(&hinh, &tap, &[], &[], (0, 3), false);
        assert_eq!(r.len(), 1);
        assert!(r[0].1.chan.is_empty() && !r[0].1.ai);
    }

    #[test]
    fn cat_net_theo_mep_trang_lay_dung_giao_diem() {
        // Đi từ ngoài trái vào giữa: đoạn bắt đầu đúng ở mép x = 0
        let d = cat_net_trong_trang(&[(-0.5, 0.5), (0.5, 0.5)]);
        assert_eq!(d.len(), 1);
        assert!((d[0][0].0 - 0.0).abs() < 1e-6 && (d[0][0].1 - 0.5).abs() < 1e-6 && (d[0][1].0 - 0.5).abs() < 1e-6, "{d:?}");
        // Chéo từ góc ngoài: giao điểm đúng trên mép trên
        let d = cat_net_trong_trang(&[(0.0, -0.2), (0.4, 0.2)]);
        assert!((d[0][0].0 - 0.2).abs() < 1e-5 && d[0][0].1.abs() < 1e-6, "{d:?}");
        // Ra rồi vào lại: 2 đoạn, không nối qua mép
        let d = cat_net_trong_trang(&[(0.5, 0.5), (1.5, 0.5), (1.5, 0.8), (0.5, 0.8)]);
        assert_eq!(d.len(), 2, "{d:?}");
        assert!((d[0][1].0 - 1.0).abs() < 1e-6 && (d[1][0].0 - 1.0).abs() < 1e-6);
        // Hoàn toàn ngoài trang: không có nét; chấm 1 điểm ngoài: bỏ
        assert!(cat_net_trong_trang(&[(-0.5, -0.5), (-0.2, -0.1)]).is_empty());
        assert!(cat_net_trong_trang(&[(1.2, 0.5)]).is_empty());
        // Hoàn toàn trong trang: giữ nguyên
        assert_eq!(cat_net_trong_trang(&[(0.1, 0.1), (0.2, 0.3), (0.4, 0.4)]), vec![vec![(0.1, 0.1), (0.2, 0.3), (0.4, 0.4)]]);
    }

    #[test]
    fn hinh_tu_keo_bo_vung_be_va_gioi_han_diem() {
        let be = Keo { cong_cu: CongCu::Xoa, diem: vec![(0.1, 0.1), (0.105, 0.5)] };
        assert!(hinh_tu_keo(&be, 40, DauBut::Tron).is_none());
        let ok = Keo { cong_cu: CongCu::Xoa, diem: vec![(0.6, 0.7), (0.2, 0.1)] };
        match hinh_tu_keo(&ok, 40, DauBut::Tron) {
            Some(HinhXoa::Vung(v)) => {
                let (x, y, w, h) = (v.x as f32, v.y as f32, v.rong as f32, v.cao as f32);
                assert!((x - 0.2).abs() < 1e-6 && (y - 0.1).abs() < 1e-6 && (w - 0.4).abs() < 1e-6 && (h - 0.6).abs() < 1e-6, "{x} {y} {w} {h}");
            }
            h => panic!("{h:?}"),
        }
        // Bút 1 điểm = 1 dấu đầu bút
        let but = Keo { cong_cu: CongCu::But, diem: vec![(0.5, 0.5)] };
        assert!(matches!(hinh_tu_keo(&but, 40, DauBut::ChoiDay), Some(HinhXoa::Net(n)) if n.be_day_px == 40 && n.dau == DauBut::ChoiDay));
        let nhieu = Keo { cong_cu: CongCu::But, diem: (0..TOI_DA_DIEM + 50).map(|i| (0.1 + (i % 100) as f32 * 0.001, 0.2)).collect() };
        assert!(matches!(hinh_tu_keo(&nhieu, 40, DauBut::Tron), Some(HinhXoa::Net(n)) if n.diem.len() == TOI_DA_DIEM));
    }

    #[test]
    fn co_but_doi_theo_he_so_va_ke_trong_khoang() {
        let mut x = XoaGhimHop::default();
        assert_eq!(x.be_day, 40);
        x.doi_co(true, false);
        assert_eq!(x.be_day, 46);
        x.doi_co(true, true);
        assert_eq!(x.be_day, 74);
        for _ in 0..40 {
            x.doi_co(true, true);
        }
        assert_eq!(x.be_day, BE_DAY_MAX);
        for _ in 0..40 {
            x.doi_co(false, true);
        }
        assert_eq!(x.be_day, BE_DAY_MIN);
        x.dat_co(1);
        assert_eq!(x.be_day, BE_DAY_MIN);
    }

    #[test]
    fn esc_chi_dong_hoi_va_menu_noi() {
        let mut x = XoaGhimHop { hoi_xoa_ve: true, pop: Some(Pop::But), keo: Some(Keo { cong_cu: CongCu::But, diem: vec![(0.1, 0.1)] }), chon_bv: vec![3], ..Default::default() };
        assert!(x.dong_menu() && !x.hoi_xoa_ve && x.pop.is_some());
        assert!(x.dong_menu() && x.pop.is_none());
        assert!(!x.dong_menu(), "hết menu: Esc đóng hộp, không đụng bút / nét / vùng chọn");
        let cong_cu = x.cong_cu;
        assert!(x.keo.is_some() && x.chon_bv.len() == 1 && x.cong_cu == cong_cu);
        assert_ne!(cong_cu, CongCu::Tat, "bút không bị Esc tắt");
    }

    #[test]
    fn mo_hop_dat_lai_cong_cu_nhung_giu_vung_bao_ve() {
        let mut x = XoaGhimHop::default();
        x.bao_ve.push(bv(1, 0, &[1]));
        x.cong_cu = CongCu::Tat;
        x.pham = PhamVi::MoiTrang;
        x.mo_hop();
        assert_eq!((x.cong_cu, x.pham, x.bao_ve.len()), (CongCu::But, PhamVi::TrangChon, 1));
        x.bat_tat_but();
        assert_eq!(x.cong_cu, CongCu::Tat);
        x.chon_cong_cu(CongCu::BaoVe);
        x.chon_cong_cu(CongCu::BaoVe);
        assert_eq!(x.cong_cu, CongCu::Tat, "bấm lại cùng nút thì tắt");
    }
}

/// Cắt đường nét (toạ độ tỉ lệ trang, có thể ra ngoài [0, 1]) theo mép trang: trả các đoạn nằm trong trang, điểm
/// đầu / cuối mỗi đoạn là đúng giao điểm với mép (Liang–Barsky từng đoạn thẳng). Nét đi ra rồi vào lại → nhiều đoạn.
pub fn cat_net_trong_trang(diem: &[(f32, f32)]) -> Vec<Vec<(f32, f32)>> {
    let trong = |p: (f32, f32)| (0.0..=1.0).contains(&p.0) && (0.0..=1.0).contains(&p.1);
    let mut kq: Vec<Vec<(f32, f32)>> = Vec::new();
    let mut dang: Vec<(f32, f32)> = Vec::new();
    if let [p] = diem {
        if trong(*p) {
            kq.push(vec![*p]);
        }
        return kq;
    }
    for w in diem.windows(2) {
        let (a, b) = (w[0], w[1]);
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let (mut t0, mut t1) = (0.0_f32, 1.0_f32);
        let mut ok = true;
        for (p, q) in [(-dx, a.0), (dx, 1.0 - a.0), (-dy, a.1), (dy, 1.0 - a.1)] {
            if p == 0.0 {
                if q < 0.0 {
                    ok = false;
                    break;
                }
            } else {
                let r = q / p;
                if p < 0.0 {
                    t0 = t0.max(r);
                } else {
                    t1 = t1.min(r);
                }
            }
        }
        if !ok || t0 > t1 {
            if !dang.is_empty() {
                kq.push(std::mem::take(&mut dang));
            }
            continue;
        }
        let c = |t: f32| ((a.0 + t * dx).clamp(0.0, 1.0), (a.1 + t * dy).clamp(0.0, 1.0));
        let (p0, p1) = (c(t0), c(t1));
        if dang.is_empty() {
            dang.push(p0);
        }
        dang.push(p1);
        // Đoạn đi ra khỏi trang: kết thúc phần trong trang hiện tại
        if t1 < 1.0 {
            kq.push(std::mem::take(&mut dang));
        }
    }
    if !dang.is_empty() {
        kq.push(dang);
    }
    kq
}
