//! Xoá ghim theo trang trong Tách: dữ liệu "lần xoá" (hình, phạm vi trang, vùng bảo vệ chụp lúc xoá), mã hoá lưu kho,
//! và `sua_trang` — hàm duy nhất cho xuất file, xem trước hộp Xem lớn và ảnh nhỏ (tất định: cùng đầu vào → cùng byte).
//!
//! Toạ độ hình / vùng bảo vệ là **tỉ lệ trang như MuPDF hiển thị** (đã gồm `/Rotate` của nguồn, chưa gồm xoay thêm của
//! Tách) — cùng quy ước `Vung` của Xóa ghim. Xoá = phủ đặc theo vùng (màu giấy trung vị của ảnh, hoặc trắng) và sửa thẳng
//! luồng ảnh scan (xem `chung::pdf::sua_anh`); lớp chữ OCR ẩn nằm trong vùng xoá được giữ nguyên.
//!
//! Vùng bảo vệ và khối nhận diện AI do nơi tạo lần xoá **chụp lúc xoá** vào `chan` (vd từ `khung_ai` đổi sang tỉ lệ bằng
//! `chan_tu_khung_diem`): xoá / thêm bảo vệ về sau không đổi lần xoá cũ.

use crate::chung::kho::{Id, KHAC_TU};
use crate::chung::pdf::sua_anh::{kich_thuoc_hien_thi, sua_trang_vung, HinhVung, KetQuaTrang, MatNaTiLe, VungTrang};
use crate::chuc_nang::xoa_ghim::core::net_but::{self, NetBut};
use crate::chuc_nang::xoa_ghim::core::vung::{ApTrang, Hcn, LoaiVung, ViTri, Vung, DPI_GOC};
use crate::chuc_nang::xoa_ghim::core::xu_ly::LE_BAO_VE;
use mupdf::pdf::PdfDocument;

/// Loại bản ghi của kho Tách: danh sách lần xoá ghim của 1 PDF (khoá = id nội dung). Cách dải loại của kho Xóa ghim
/// (`xoa_ghim/core/kho.rs`) để 2 nơi không dẫm nhau nếu về sau gộp kho.
pub const XOA_GHIM_TACH: u8 = KHAC_TU + 32;

/// Giới hạn khi đọc kho (chặn dữ liệu lạ cấp bộ nhớ quá mức).
pub const TOI_DA_LAN: usize = 4096;
/// Bằng giới hạn trường số vùng (u16) khi ghi: mọi bản ghi ghi được thì đọc lại được, không mất lần xoá lặng lẽ.
pub const TOI_DA_CHAN: usize = u16::MAX as usize;
pub const TOI_DA_TRANG: usize = 200_000;

/// Độ phân giải lưới vẽ mặt nạ nét bút (điểm ảnh / inch) — chỉ phụ thuộc khổ trang, không phụ thuộc ảnh scan, để cùng nét
/// luôn cho cùng hình trên mọi ảnh.
const DPI_LUOI_NET: f64 = 300.0;
/// Lề an toàn quanh vùng bảo vệ (điểm PDF): `LE_BAO_VE` điểm ảnh ở 120 dpi.
const LE_BAO_VE_PT: f64 = LE_BAO_VE as f64 / DPI_GOC * 72.0;
const CANH_LUOI_TOI_DA: f64 = 30_000.0;

/// Lọc lẻ / chẵn trên tập trang (đếm từ 1: lẻ = 1, 3, 5…).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum LocTrang {
    #[default]
    Moi,
    Le,
    Chan,
}

impl LocTrang {
    fn khop(self, so: u32) -> bool {
        match self {
            LocTrang::Moi => true,
            LocTrang::Le => so % 2 == 1,
            LocTrang::Chan => so.is_multiple_of(2),
        }
    }

    fn ma(self) -> u8 {
        self as u8
    }

    fn tu_ma(m: u8) -> Option<Self> {
        match m {
            0 => Some(LocTrang::Moi),
            1 => Some(LocTrang::Le),
            2 => Some(LocTrang::Chan),
            _ => None,
        }
    }
}

/// Tập trang gốc (đếm từ 1) lần xoá áp vào — chụp lúc tạo — cộng cờ lẻ / chẵn.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct TapTrang {
    /// Tăng dần, không trùng.
    tap: Vec<u32>,
    pub loc: LocTrang,
}

impl TapTrang {
    pub fn moi(tap: impl IntoIterator<Item = u32>, loc: LocTrang) -> Self {
        let mut tap: Vec<u32> = tap.into_iter().filter(|&t| t >= 1).collect();
        tap.sort_unstable();
        tap.dedup();
        TapTrang { tap, loc }
    }

    #[allow(dead_code)] // chỉ test dùng
    pub fn mot(so: u32) -> Self {
        Self::moi([so], LocTrang::Moi)
    }

    pub fn tap(&self) -> &[u32] {
        &self.tap
    }

    /// Bỏ trang `so` khỏi tập; trả `true` nếu có bỏ.
    pub fn bo(&mut self, so: u32) -> bool {
        match self.tap.binary_search(&so) {
            Ok(i) => {
                self.tap.remove(i);
                true
            }
            Err(_) => false,
        }
    }

    pub fn ap_dung(&self, so: u32) -> bool {
        self.tap.binary_search(&so).is_ok() && self.loc.khop(so)
    }
}

/// Vùng không được xoá, tỉ lệ trang (chưa cộng lề).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VungBaoVe {
    pub x: f32,
    pub y: f32,
    pub rong: f32,
    pub cao: f32,
}

impl VungBaoVe {
    fn hop_le(&self) -> bool {
        let ti_le = |v: f32| v.is_finite() && (0.0..=1.0).contains(&v);
        ti_le(self.x) && ti_le(self.y) && ti_le(self.rong) && ti_le(self.cao) && self.rong > 0.0 && self.cao > 0.0
    }
}

/// Hình xoá: vùng chữ nhật vẽ tay (`Vung` kiểu `Tay`, loại `Xoa`, mức 100) hoặc nét bút lông.
#[derive(Clone, Debug, PartialEq)]
pub enum HinhXoa {
    Vung(Vung),
    Net(NetBut),
}

impl HinhXoa {
    /// Vùng chữ nhật tỉ lệ trang (toạ độ giữ ở độ chính xác f32 như khi lưu kho).
    pub fn chu_nhat(x: f32, y: f32, rong: f32, cao: f32) -> Self {
        HinhXoa::Vung(Vung {
            vi_tri: ViTri::Tay,
            loai: LoaiVung::Xoa,
            ap_trang: ApTrang::TatCa,
            x: f64::from(x),
            y: f64::from(y),
            rong: f64::from(rong),
            cao: f64::from(cao),
            rong_px: 0,
            cao_px: 0,
            muc: 100,
        })
    }

    /// Nét bút (đưa về `ApTrang::TatCa` — phạm vi trang nằm ở `LanXoa::trang`).
    pub fn net(mut n: NetBut) -> Self {
        n.ap_trang = ApTrang::TatCa;
        HinhXoa::Net(n)
    }

    fn hop_le(&self) -> bool {
        match self {
            HinhXoa::Vung(v) => {
                let ti_le = |x: f64| x.is_finite() && (0.0..=1.0).contains(&x);
                v.vi_tri == ViTri::Tay && ti_le(v.x) && ti_le(v.y) && ti_le(v.rong) && ti_le(v.cao) && v.rong > 0.0 && v.cao > 0.0
            }
            HinhXoa::Net(n) => n.hop_le(),
        }
    }
}

/// 1 lần xoá ghim.
#[derive(Clone, Debug, PartialEq)]
pub struct LanXoa {
    pub hinh: HinhXoa,
    pub trang: TapTrang,
    /// Vùng bảo vệ + khối AI chụp lúc xoá.
    pub chan: Vec<VungBaoVe>,
    /// Khối nhận diện AI có nằm trong `chan` không (chỉ để hiển thị / thống kê).
    pub ai: bool,
    /// Phủ trắng thay vì màu giấy.
    pub nen_trang: bool,
}

/// Lần xoá `l` có áp cho trang gốc `so` (đếm từ 1) không.
pub fn ap_trang(l: &LanXoa, so: u32) -> bool {
    l.trang.ap_dung(so)
}

/// Mã băm tất định của riêng nội dung 1 lần xoá (không gồm tập trang).
pub fn ma_lan(l: &LanXoa) -> u64 {
    let mut b = Vec::new();
    ma_hoa_noi_dung(l, &mut b);
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for x in b {
        h = (h ^ u64::from(x)).wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

/// Mã của từng lần xoá trong `ds` (tính 1 lần để gấp cho nhiều trang qua `ma_xoa_trang_tu`).
pub fn ma_cac_lan(ds: &[LanXoa]) -> Vec<u64> {
    ds.iter().map(ma_lan).collect()
}

/// Như `ma_xoa_trang` nhưng dùng mã từng lần đã tính (`ma[i]` ứng với `ds[i]`) — tính cho cả hồ sơ không phải mã hoá lại
/// hình mỗi trang.
pub fn ma_xoa_trang_tu(ds: &[LanXoa], ma: &[u64], so: u32) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut co = false;
    for (_, &m) in ds.iter().zip(ma).filter(|(l, _)| ap_trang(l, so)) {
        co = true;
        h = (h ^ m).wrapping_mul(0x0000_0100_0000_01b3);
        h = (h ^ 0xFF).wrapping_mul(0x0000_0100_0000_01b3);
    }
    if co {
        h | 1
    } else {
        0
    }
}

/// Mã băm tất định của các lần xoá áp cho trang `so` (0 = không có lần nào): khoá đệm ảnh nhỏ / luồng đã sửa. Đổi hình,
/// bảo vệ, màu phủ hoặc thứ tự → đổi mã; đổi phạm vi trang của lần xoá không áp vào `so` → không đổi.
#[cfg(test)]
pub fn ma_xoa_trang(ds: &[LanXoa], so: u32) -> u64 {
    ma_xoa_trang_tu(ds, &ma_cac_lan(ds), so)
}

/// Chữ ký (băm tất định) của cả danh sách, gồm tập trang; danh sách rỗng → 0.
pub fn chu_ky_danh_sach(ds: &[LanXoa]) -> u64 {
    if ds.is_empty() {
        return 0;
    }
    let b = DuLieuXoaGhim { luc: 0, lan: ds.to_vec() }.ma_hoa();
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for x in b {
        h = (h ^ u64::from(x)).wrapping_mul(0x0000_0100_0000_01b3);
    }
    h | 1
}

/// Có lần xoá nào áp cho trang `so` không.
pub fn co_xoa_trang(ds: &[LanXoa], so: u32) -> bool {
    ds.iter().any(|l| ap_trang(l, so))
}

/// Đổi khung điểm ảnh (của ảnh `rong × cao` chiếm cả trang hiển thị) sang vùng bảo vệ tỉ lệ trang — để nơi tạo lần xoá
/// chụp khối AI (`xu_ly::khung_ai`) vào `chan`.
pub fn chan_tu_khung_diem(khung: &[Hcn], rong: i64, cao: i64) -> Vec<VungBaoVe> {
    if rong <= 0 || cao <= 0 {
        return Vec::new();
    }
    khung
        .iter()
        .filter(|k| k.rong() > 0 && k.cao() > 0)
        .map(|k| VungBaoVe { x: (k.x1 as f64 / rong as f64) as f32, y: (k.y1 as f64 / cao as f64) as f32, rong: (k.rong() as f64 / rong as f64) as f32, cao: (k.cao() as f64 / cao as f64) as f32 })
        .collect()
}

// ---- Đổi sang vùng của trang ----

fn ghim(v: f64) -> f64 {
    v.clamp(0.0, 1.0)
}

fn mat_na_net(n: &NetBut, rong_pt: f64, cao_pt: f64) -> Option<VungTrang> {
    let canh = |pt: f64| (pt / 72.0 * DPI_LUOI_NET).round().clamp(1.0, CANH_LUOI_TOI_DA) as i64;
    let (w, h) = (canh(rong_pt), canh(cao_pt));
    let (k, m) = n.mat_na(w, h, DPI_LUOI_NET)?;
    let (kw, kh) = (w as f64, h as f64);
    Some(VungTrang {
        khung: [k.x1 as f64 / kw, k.y1 as f64 / kh, k.x2 as f64 / kw, k.y2 as f64 / kh],
        hinh: HinhVung::MatNa(MatNaTiLe { rong: w as u32, cao: h as u32, x1: k.x1 as u32, y1: k.y1 as u32, x2: k.x2 as u32, y2: k.y2 as u32, du_lieu: m }),
        nen_trang: false,
        chan: Vec::new(),
    })
}

/// Vùng xoá của lần `l` trên trang hiển thị `rong_pt × cao_pt` điểm; `None` khi hình nằm ngoài trang.
fn vung_trang(l: &LanXoa, rong_pt: f64, cao_pt: f64) -> Option<VungTrang> {
    let mut v = match &l.hinh {
        HinhXoa::Vung(v) => {
            let khung = [ghim(v.x), ghim(v.y), ghim(v.x + v.rong), ghim(v.y + v.cao)];
            (khung[2] > khung[0] && khung[3] > khung[1]).then_some(VungTrang { khung, hinh: HinhVung::ChuNhat, nen_trang: false, chan: Vec::new() })?
        }
        HinhXoa::Net(n) => mat_na_net(n, rong_pt, cao_pt)?,
    };
    v.nen_trang = l.nen_trang;
    let (mx, my) = (LE_BAO_VE_PT / rong_pt.max(1.0), LE_BAO_VE_PT / cao_pt.max(1.0));
    v.chan = l.chan.iter().map(|c| [f64::from(c.x) - mx, f64::from(c.y) - my, f64::from(c.x + c.rong) + mx, f64::from(c.y + c.cao) + my]).collect();
    Some(v)
}

/// Các lần xoá `ds` áp cho trang `so` (1-based) → luồng ảnh mới của trang + lý do không sửa được. Hàm duy nhất cho xuất,
/// xem trước và ảnh nhỏ; không đổi `doc`.
pub fn sua_trang(doc: &PdfDocument, so: usize, ds: &[LanXoa]) -> Result<KetQuaTrang, String> {
    let ap: Vec<&LanXoa> = ds.iter().filter(|l| ap_trang(l, so as u32)).collect();
    if ap.is_empty() {
        return Ok(KetQuaTrang::default());
    }
    let (w, h) = kich_thuoc_hien_thi(doc, so)?;
    let vung: Vec<VungTrang> = ap.iter().filter_map(|l| vung_trang(l, w, h)).collect();
    sua_trang_vung(doc, so, &vung)
}

/// PDF tạm 1 trang gồm trang `so` của `src` (xoay thêm `goc`) đã thay luồng ảnh — render bằng đúng hàm render hiện có cho
/// xem trước; trùng từng byte với trang tương ứng trong file xuất.
pub fn tao_trang_xem_truoc(src: &PdfDocument, so: usize, goc: u16, ds: &[LanXoa]) -> Result<(PdfDocument, KetQuaTrang), String> {
    let kq = sua_trang(src, so, ds)?;
    let mut dst = PdfDocument::new();
    let mut ghep = dst.new_graft_map().map_err(|e| e.to_string())?;
    crate::chung::pdf::cat::ghep_trang(src, so - 1, &mut dst, &mut ghep, 0, goc)?;
    crate::chung::pdf::sua_anh::ap_vao_trang(&mut dst, 0, &kq.luong)?;
    Ok((dst, kq))
}

// ---- Mã hoá ----

const PHIEN_BAN: u8 = 1;
const CO_AI: u8 = 1;
const CO_NEN_TRANG: u8 = 2;
const CO_NET: u8 = 4;

/// Nội dung 1 lần xoá không gồm tập trang (dùng cho mã băm).
fn ma_hoa_noi_dung(l: &LanXoa, ra: &mut Vec<u8>) {
    let loai = match &l.hinh {
        HinhXoa::Vung(_) => 0,
        HinhXoa::Net(_) => CO_NET,
    };
    ra.push((u8::from(l.ai) * CO_AI) | (u8::from(l.nen_trang) * CO_NEN_TRANG) | loai);
    ra.extend((l.chan.len() as u16).to_le_bytes());
    for c in &l.chan {
        for v in [c.x, c.y, c.rong, c.cao] {
            ra.extend(v.to_le_bytes());
        }
    }
    match &l.hinh {
        HinhXoa::Vung(v) => {
            for x in [v.x as f32, v.y as f32, v.rong as f32, v.cao as f32] {
                ra.extend(x.to_le_bytes());
            }
        }
        HinhXoa::Net(n) => net_but::ma_hoa(std::slice::from_ref(n), ra),
    }
}

/// Nội dung bản ghi `XOA_GHIM_TACH`: mốc sửa + danh sách lần xoá theo thứ tự tạo. Danh sách rỗng vẫn là bản ghi hợp lệ
/// (bia mộ mang mốc để gộp giữa máy).
#[derive(Clone, Debug, PartialEq, Default)]
pub struct DuLieuXoaGhim {
    pub luc: u64,
    pub lan: Vec<LanXoa>,
}

impl DuLieuXoaGhim {
    pub fn ma_hoa(&self) -> Vec<u8> {
        let mut ra = vec![PHIEN_BAN];
        ra.extend(self.luc.to_le_bytes());
        ra.extend((self.lan.len() as u32).to_le_bytes());
        for l in &self.lan {
            ra.push(l.trang.loc.ma());
            ra.extend((l.trang.tap.len() as u32).to_le_bytes());
            for t in &l.trang.tap {
                ra.extend(t.to_le_bytes());
            }
            ma_hoa_noi_dung(l, &mut ra);
        }
        ra
    }

    /// Ngược `ma_hoa`; dữ liệu cụt / số khai báo khống / giá trị ngoài miền → `None`.
    pub fn giai_ma(b: &[u8]) -> Option<Self> {
        let mut d = Doc { b, i: 0 };
        (d.lay(1)?[0] == PHIEN_BAN).then_some(())?;
        let luc = u64::from_le_bytes(d.lay(8)?.try_into().ok()?);
        let so_lan = u32::from_le_bytes(d.lay(4)?.try_into().ok()?) as usize;
        (so_lan <= TOI_DA_LAN).then_some(())?;
        let mut lan = Vec::with_capacity(so_lan.min(64));
        for _ in 0..so_lan {
            let loc = LocTrang::tu_ma(d.lay(1)?[0])?;
            let so_tap = u32::from_le_bytes(d.lay(4)?.try_into().ok()?) as usize;
            (so_tap <= TOI_DA_TRANG && so_tap.checked_mul(4)? <= b.len()).then_some(())?;
            let tap: Vec<u32> = d.lay(so_tap * 4)?.as_chunks::<4>().0.iter().map(|c| u32::from_le_bytes(*c)).collect();
            // tăng dần, không trùng, từ trang 1 — đúng dạng `TapTrang::moi` tạo ra
            (tap.windows(2).all(|w| w[0] < w[1]) && tap.first().is_none_or(|&t| t >= 1)).then_some(())?;
            let co = d.lay(1)?[0];
            (co & !(CO_AI | CO_NEN_TRANG | CO_NET) == 0).then_some(())?;
            let so_chan = u16::from_le_bytes(d.lay(2)?.try_into().ok()?) as usize;
            (so_chan <= TOI_DA_CHAN).then_some(())?;
            let mut chan = Vec::with_capacity(so_chan);
            for _ in 0..so_chan {
                let f = |s: &[u8]| f32::from_le_bytes([s[0], s[1], s[2], s[3]]);
                let r = d.lay(16)?;
                let c = VungBaoVe { x: f(&r[0..4]), y: f(&r[4..8]), rong: f(&r[8..12]), cao: f(&r[12..16]) };
                c.hop_le().then_some(())?;
                chan.push(c);
            }
            let hinh = if co & CO_NET != 0 {
                let (mut ds, dung) = net_but::giai_ma(d.con_lai())?;
                (ds.len() == 1).then_some(())?;
                d.i += dung;
                HinhXoa::Net(ds.pop()?)
            } else {
                let r = d.lay(16)?;
                let f = |s: &[u8]| f32::from_le_bytes([s[0], s[1], s[2], s[3]]);
                HinhXoa::chu_nhat(f(&r[0..4]), f(&r[4..8]), f(&r[8..12]), f(&r[12..16]))
            };
            hinh.hop_le().then_some(())?;
            lan.push(LanXoa { hinh, trang: TapTrang { tap, loc }, chan, ai: co & CO_AI != 0, nen_trang: co & CO_NEN_TRANG != 0 });
        }
        (d.i == b.len()).then_some(())?;
        Some(DuLieuXoaGhim { luc, lan })
    }
}

struct Doc<'a> {
    b: &'a [u8],
    i: usize,
}

impl<'a> Doc<'a> {
    fn lay(&mut self, n: usize) -> Option<&'a [u8]> {
        let s = self.b.get(self.i..self.i.checked_add(n)?)?;
        self.i += n;
        Some(s)
    }

    fn con_lai(&self) -> &'a [u8] {
        &self.b[self.i..]
    }
}

/// Mốc sửa của nội dung bản ghi (không giải mã cả danh sách) — gộp giữa máy theo "mốc sau thắng".
pub fn luc_cua(nd: &[u8]) -> Option<u64> {
    (nd.len() >= 9 && nd[0] == PHIEN_BAN).then(|| u64::from_le_bytes(nd[1..9].try_into().unwrap()))
}

/// Đọc danh sách lần xoá của PDF `id` từ kho (không có / hỏng → rỗng, mốc 0).
pub fn doc_kho(k: &mut crate::chung::kho::Kho, id: Id) -> DuLieuXoaGhim {
    k.khac(XOA_GHIM_TACH, id).and_then(|b| DuLieuXoaGhim::giai_ma(&b)).unwrap_or_default()
}

/// Ghi danh sách lần xoá của PDF `id`. Danh sách rỗng và chưa từng có bản ghi → không ghi gì; đã có bản ghi → ghi bia
/// mộ (rỗng, mang mốc) để lần xoá đã bỏ không "sống lại" khi gộp giữa máy.
pub fn ghi_kho(k: &mut crate::chung::kho::Kho, id: Id, d: &DuLieuXoaGhim) {
    if d.lan.is_empty() && k.khac(XOA_GHIM_TACH, id).is_none() {
        return;
    }
    k.ghi_khac(XOA_GHIM_TACH, id, &d.ma_hoa());
}

/// Phân tích lại: bỏ mọi lần xoá của các PDF `ids` khỏi kho — PDF đã có bản ghi thì ghi bia mộ rỗng mang mốc mới
/// (lần xoá cũ không "sống lại" khi gộp giữa máy); chưa có thì không ghi gì.
pub fn xoa_het_kho(k: &mut crate::chung::kho::Kho, ids: &[Id], luc: u64) {
    for &id in ids {
        let Some(cu) = k.khac(XOA_GHIM_TACH, id) else { continue };
        let luc_cu = luc_cua(&cu).unwrap_or(0);
        ghi_kho(k, id, &DuLieuXoaGhim { luc: luc.max(luc_cu + 1), lan: Vec::new() });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chuc_nang::xoa_ghim::core::net_but::{DauBut, MUC_MAC_DINH};

    fn net() -> NetBut {
        NetBut { ap_trang: ApTrang::TatCa, muc: MUC_MAC_DINH, be_day_px: 40, dau: DauBut::ChoiDay, diem: vec![(0.1, 0.2), (0.3, 0.4), (0.35, 0.45)] }
    }

    fn mau() -> Vec<LanXoa> {
        vec![
            LanXoa { hinh: HinhXoa::chu_nhat(0.1, 0.2, 0.3, 0.15), trang: TapTrang::moi([3, 1, 2, 2, 7], LocTrang::Moi), chan: vec![VungBaoVe { x: 0.2, y: 0.2, rong: 0.1, cao: 0.05 }], ai: true, nen_trang: false },
            LanXoa { hinh: HinhXoa::net(net()), trang: TapTrang::moi(1..=10, LocTrang::Le), chan: vec![], ai: false, nen_trang: true },
        ]
    }

    #[test]
    fn tap_trang_chuan_hoa_va_loc_le_chan() {
        let t = TapTrang::moi([5, 3, 3, 0, 1, 8], LocTrang::Moi);
        assert_eq!(t.tap(), [1, 3, 5, 8]);
        assert!(t.ap_dung(3) && !t.ap_dung(4) && !t.ap_dung(0) && !t.ap_dung(9));
        let le = TapTrang::moi(1..=6, LocTrang::Le);
        assert!([1, 3, 5].iter().all(|&s| le.ap_dung(s)) && [2, 4, 6, 7].iter().all(|&s| !le.ap_dung(s)));
        let chan = TapTrang::moi(1..=6, LocTrang::Chan);
        assert!([2, 4, 6].iter().all(|&s| chan.ap_dung(s)) && !chan.ap_dung(1));
    }

    #[test]
    fn ma_hoa_giai_ma_khu_hoi_ke_ca_rong() {
        for d in [DuLieuXoaGhim { luc: 123_456_789, lan: mau() }, DuLieuXoaGhim { luc: 5, lan: vec![] }] {
            let b = d.ma_hoa();
            assert_eq!(DuLieuXoaGhim::giai_ma(&b), Some(d.clone()));
            assert_eq!(luc_cua(&b), Some(d.luc));
        }
    }

    /// Trang có nhiều hơn 512 vùng bảo vệ (mô hình AI đếm được nhiều khối) vẫn đọc lại đủ lần xoá.
    #[test]
    fn nhieu_vung_bao_ve_van_doc_lai_du() {
        let chan: Vec<VungBaoVe> = (0..600).map(|i| VungBaoVe { x: 0.001 * i as f32, y: 0.0, rong: 0.001, cao: 0.001 }).collect();
        let d = DuLieuXoaGhim { luc: 1, lan: vec![LanXoa { hinh: HinhXoa::chu_nhat(0.1, 0.1, 0.2, 0.2), trang: TapTrang::mot(1), chan, ai: true, nen_trang: false }] };
        assert_eq!(DuLieuXoaGhim::giai_ma(&d.ma_hoa()), Some(d));
    }

    #[test]
    fn giai_ma_chan_du_lieu_lang_va_hong() {
        let d = DuLieuXoaGhim { luc: 1, lan: mau() };
        let b = d.ma_hoa();
        for n in [0, 1, 8, 12, 20, b.len() - 1] {
            assert!(DuLieuXoaGhim::giai_ma(&b[..n]).is_none(), "cụt {n}");
        }
        let mut du = b.clone();
        du.push(0);
        assert!(DuLieuXoaGhim::giai_ma(&du).is_none(), "thừa byte");
        let mut khong = b.clone();
        khong[9..13].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(DuLieuXoaGhim::giai_ma(&khong).is_none(), "số lần khống");
        let mut ban = b.clone();
        ban[0] = 9;
        assert!(DuLieuXoaGhim::giai_ma(&ban).is_none(), "phiên bản lạ");
        // toạ độ ngoài trang
        let hong = DuLieuXoaGhim { luc: 1, lan: vec![LanXoa { hinh: HinhXoa::chu_nhat(1.5, 0.0, 0.1, 0.1), trang: TapTrang::mot(1), chan: vec![], ai: false, nen_trang: false }] };
        assert!(DuLieuXoaGhim::giai_ma(&hong.ma_hoa()).is_none());
        // tập trang khai khống
        let mut tap = DuLieuXoaGhim { luc: 1, lan: vec![mau().remove(0)] }.ma_hoa();
        tap[14..18].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(DuLieuXoaGhim::giai_ma(&tap).is_none(), "tập trang khống");
    }

    #[test]
    fn ma_xoa_trang_theo_trang_va_thu_tu() {
        let ds = mau();
        assert_eq!(ma_xoa_trang(&ds, 99), 0);
        assert_ne!(ma_xoa_trang(&ds, 1), 0);
        // trang 2 chỉ có lần xoá 1 (lần 2 chỉ trang lẻ), trang 1 có cả hai
        assert_ne!(ma_xoa_trang(&ds, 1), ma_xoa_trang(&ds, 2));
        // đổi thứ tự → đổi mã; đổi phạm vi trang không áp vào trang đang xét → giữ mã
        let dao: Vec<LanXoa> = ds.iter().rev().cloned().collect();
        assert_ne!(ma_xoa_trang(&ds, 1), ma_xoa_trang(&dao, 1));
        let mut khac = ds.clone();
        khac[0].trang = TapTrang::moi([2, 3], LocTrang::Moi);
        assert_eq!(ma_xoa_trang(&ds, 2), ma_xoa_trang(&khac, 2));
        // tất định
        assert_eq!(ma_xoa_trang(&ds, 1), ma_xoa_trang(&mau(), 1));
        let mut doi = ds.clone();
        doi[0].nen_trang = true;
        assert_ne!(ma_xoa_trang(&ds, 1), ma_xoa_trang(&doi, 1));
    }

    #[test]
    fn chan_tu_khung_diem_ve_ti_le() {
        let c = chan_tu_khung_diem(&[Hcn { x1: 100, y1: 50, x2: 300, y2: 150 }, Hcn { x1: 5, y1: 5, x2: 5, y2: 9 }], 1000, 500);
        assert_eq!(c, vec![VungBaoVe { x: 0.1, y: 0.1, rong: 0.2, cao: 0.2 }]);
    }

    #[test]
    fn vung_trang_net_va_chu_nhat_co_khung_va_le_bao_ve() {
        let l = &mau()[0];
        let v = vung_trang(l, 595.0, 842.0).unwrap();
        assert_eq!(v.khung[0], 0.1f32 as f64);
        assert!(v.chan[0][0] < 0.2 && v.chan[0][2] > 0.3, "lề cộng quanh vùng bảo vệ");
        let n = vung_trang(&mau()[1], 595.0, 842.0).unwrap();
        assert!(matches!(n.hinh, HinhVung::MatNa(_)) && n.nen_trang);
        assert!(n.khung[0] >= 0.0 && n.khung[2] <= 1.0 && n.khung[2] > n.khung[0]);
        // Ngoài trang → không có vùng
        let ngoai = LanXoa { hinh: HinhXoa::chu_nhat(0.5, 0.5, 0.0, 0.0), trang: TapTrang::mot(1), chan: vec![], ai: false, nen_trang: false };
        assert!(vung_trang(&ngoai, 595.0, 842.0).is_none());
    }
}

#[cfg(test)]
mod tests_tach {
    use super::super::nhan::{Nhan, Xoay};
    use super::super::tach::{tach_thu_muc, tach_thu_muc_voi, HoSoTach, TuyChonTach, MAU_TEN_MAC_DINH};
    use super::*;
    use crate::chung::pdf::pdf_mau::*;
    use std::collections::BTreeMap;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::AtomicBool;

    const W: u32 = 200;
    const H: u32 = 280;
    const VET: [(u32, u32, u32, u32); 1] = [(20, 30, 50, 60)];

    fn thu_muc_tam(ten: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("dema4_xg_tach_{ten}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// 4 trang khổ 200 × 280, mỗi trang 1 ảnh phủ kín, mỗi trang một kiểu ảnh: Flate xám, JPEG xám, 1 bit, Flate RGB.
    fn pdf_scan_4_trang() -> Vec<u8> {
        let mut p = TaoPdf::moi();
        let cha = p.cap();
        let mut trang = Vec::new();
        for k in 0..4 {
            let (khoa, du_lieu) = match k {
                0 => (format!("/Width {W} /Height {H} /ColorSpace /DeviceGray /BitsPerComponent 8"), anh_xam(W, H, 235, &VET)),
                1 => (format!("/Width {W} /Height {H} /ColorSpace /DeviceGray /BitsPerComponent 8 /Filter /DCTDecode"), jpeg_xam(W, H, 235, &VET, 80)),
                2 => (format!("/Width {W} /Height {H} /ColorSpace /DeviceGray /BitsPerComponent 1"), anh_1_bit(W, H, &VET)),
                _ => (format!("/Width {W} /Height {H} /ColorSpace /DeviceRGB /BitsPerComponent 8"), anh_rgb(W, H, &VET)),
            };
            let anh = p.luong(&format!("/Type /XObject /Subtype /Image {khoa}"), &du_lieu);
            let nd = p.luong("", format!("q {W} 0 0 {H} 0 0 cm /Im0 Do Q").as_bytes());
            trang.push(p.them(&format!("<< /Type /Page /Parent {cha} 0 R /MediaBox [0 0 {W} {H}] /Resources << /XObject << /Im0 {anh} 0 R >> >> /Contents {nd} 0 R >>")));
        }
        p.ket_thuc(cha, &trang, "")
    }

    fn vung_vet(tap: TapTrang) -> LanXoa {
        LanXoa { hinh: HinhXoa::chu_nhat(0.05, 0.08, 0.3, 0.22), trang: tap, chan: vec![], ai: false, nen_trang: false }
    }

    fn ho_so(pdf: &Path, nhan: &[(usize, Nhan)], xoay: &[(usize, u16)]) -> HoSoTach {
        HoSoTach {
            pdf: pdf.to_path_buf(),
            nhan: nhan.iter().copied().collect(),
            xoay: xoay.iter().map(|&(t, g)| (t, Xoay { goc: g, xac_nhan: true })).collect::<BTreeMap<_, _>>(),
            thu_tu: Vec::new(),
            id: None,
        }
    }

    /// Luồng ảnh thô đầu tiên của trang `i` (từ 0) trong PDF.
    fn luong_anh(doc: &PdfDocument, i: i32) -> Vec<u8> {
        let trang = doc.find_page(i).unwrap();
        let xo = trang.get_dict_inheritable("Resources").unwrap().unwrap().get_dict("XObject").unwrap().unwrap();
        xo.dict_iter().unwrap().next().unwrap().unwrap().1.read_raw_stream().unwrap()
    }

    #[test]
    fn xuat_trang_co_xoa_ghim_khop_xem_truoc_tung_byte() {
        let d = thu_muc_tam("khop");
        let nguon = d.join("nguon");
        std::fs::create_dir_all(&nguon).unwrap();
        let pdf = nguon.join("hs.pdf");
        std::fs::write(&pdf, pdf_scan_4_trang()).unwrap();
        let ds = vec![
            vung_vet(TapTrang::moi(1..=4, LocTrang::Moi)),
            LanXoa { hinh: HinhXoa::net(NetBut { ap_trang: ApTrang::TatCa, muc: 100, be_day_px: 60, dau: net_but::DauBut::Tron, diem: vec![(0.5, 0.5), (0.7, 0.6)] }), trang: TapTrang::moi([2, 3], LocTrang::Moi), chan: vec![], ai: false, nen_trang: true },
        ];
        // Index ở trang 3 → 2 văn bản; trang 2 xoay thêm 90
        let hs = vec![ho_so(&pdf, &[(3, Nhan::Index)], &[(2, 90)])];
        let ra = d.join("ra");
        let tc = TuyChonTach { xoa_ghim: vec![ds.clone()], ..Default::default() };
        let kq = tach_thu_muc_voi(&nguon, &ra, &hs, MAU_TEN_MAC_DINH, &AtomicBool::new(false), &|_| {}, &tc).unwrap();
        assert!(kq.loi.is_empty(), "{:?}", kq.loi);
        assert_eq!(kq.sao_nguyen, 0);
        assert!(kq.canh_bao.is_empty(), "{:?}", kq.canh_bao);
        let src = PdfDocument::open(pdf.to_str().unwrap()).unwrap();
        let mut so_trang_kiem = 0;
        for dong in &kq.dong {
            let out = PdfDocument::open(dong.file_ra.to_str().unwrap()).unwrap();
            let giu: Vec<usize> = dong.trang_dai.iter().copied().filter(|t| !dong.trang_bo.contains(t)).collect();
            assert_eq!(out.page_count().unwrap() as usize, giu.len());
            for (k, &so) in giu.iter().enumerate() {
                let goc = if so == 2 { 90 } else { 0 };
                // Luồng ảnh: xem trước (sua_trang) == đọc lại từ file xuất
                let kqs = sua_trang(&src, so, &ds).unwrap();
                assert_eq!(kqs.luong.len(), 1, "trang {so}");
                assert_eq!(luong_anh(&out, k as i32), kqs.luong[0].luong, "trang {so}: luồng ảnh");
                // Render: trang xem trước (PDF tạm) == trang trong file xuất, cùng dpi
                let (tam, _) = tao_trang_xem_truoc(&src, so, goc, &ds).unwrap();
                let (a, b) = (ve_trang_doc(&tam, 1, 72.0), ve_trang_doc(&out, k + 1, 72.0));
                assert_eq!((a.rong, a.cao), (b.rong, b.cao));
                assert_eq!(a.du_lieu, b.du_lieu, "trang {so}: render khác");
                // Và vết đã mất (không còn điểm tối trong vùng đã xoá)
                let hop = if goc == 90 { (H as usize - 60, 20, H as usize - 30, 50) } else { (20, 30, 50, 60) };
                assert!(diem(&a, (hop.0 + hop.2) / 2, (hop.1 + hop.3) / 2)[0] > 150, "trang {so}: vết còn");
                so_trang_kiem += 1;
            }
        }
        assert_eq!(so_trang_kiem, 3, "trang 3 là Index nên bị bỏ?");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// PDF 2 trang (ảnh Flate xám + JPEG xám) với `/Rotate` = `r` ở cả hai trang.
    fn pdf_2_trang_xoay_nguon(r: i32) -> Vec<u8> {
        let mut p = TaoPdf::moi();
        let cha = p.cap();
        let mut trang = Vec::new();
        for k in 0..2 {
            let (khoa, du_lieu) = if k == 0 {
                (format!("/Width {W} /Height {H} /ColorSpace /DeviceGray /BitsPerComponent 8"), anh_xam(W, H, 235, &VET))
            } else {
                (format!("/Width {W} /Height {H} /ColorSpace /DeviceGray /BitsPerComponent 8 /Filter /DCTDecode"), jpeg_xam(W, H, 235, &VET, 80))
            };
            let anh = p.luong(&format!("/Type /XObject /Subtype /Image {khoa}"), &du_lieu);
            let nd = p.luong("", format!("q {W} 0 0 {H} 0 0 cm /Im0 Do Q").as_bytes());
            trang.push(p.them(&format!("<< /Type /Page /Parent {cha} 0 R /MediaBox [0 0 {W} {H}] /Rotate {r} /Resources << /XObject << /Im0 {anh} 0 R >> >> /Contents {nd} 0 R >>")));
        }
        p.ket_thuc(cha, &trang, "")
    }

    /// Mọi tổ hợp `/Rotate` của trang nguồn × xoay thêm của Tách: xem trước (PDF tạm) == trang xuất từng điểm ảnh, và
    /// trang đã có luồng ảnh được sửa (không so sánh rỗng).
    #[test]
    fn xuat_khop_xem_truoc_moi_goc_xoay_va_rotate_nguon() {
        let d = thu_muc_tam("goc_xoay");
        let nguon = d.join("nguon");
        std::fs::create_dir_all(&nguon).unwrap();
        let ds = vec![vung_vet(TapTrang::moi([1, 2], LocTrang::Moi))];
        for r in [0, 90, 180, 270] {
            let pdf = nguon.join(format!("nguon_{r}.pdf"));
            std::fs::write(&pdf, pdf_2_trang_xoay_nguon(r)).unwrap();
            let src = PdfDocument::open(pdf.to_str().unwrap()).unwrap();
            for goc in [0u16, 90, 180, 270] {
                let hs = vec![ho_so(&pdf, &[], &[(2, goc)])];
                let tc = TuyChonTach { xoa_ghim: vec![ds.clone()], ..Default::default() };
                let kq = tach_thu_muc_voi(&nguon, &d.join(format!("ra_{r}_{goc}")), &hs, MAU_TEN_MAC_DINH, &AtomicBool::new(false), &|_| {}, &tc).unwrap();
                assert!(kq.loi.is_empty(), "rotate {r}, xoay {goc}: {:?}", kq.loi);
                assert_eq!(kq.dong.len(), 1, "rotate {r}, xoay {goc}");
                let out = PdfDocument::open(kq.dong[0].file_ra.to_str().unwrap()).unwrap();
                assert_eq!(out.page_count().unwrap(), 2);
                for so in [1usize, 2] {
                    let g = if so == 2 { goc } else { 0 };
                    let kqs = sua_trang(&src, so, &ds).unwrap();
                    assert_eq!(kqs.luong.len(), 1, "rotate {r}, trang {so}: không sửa luồng ảnh");
                    let (tam, _) = tao_trang_xem_truoc(&src, so, g, &ds).unwrap();
                    let (a, b) = (ve_trang_doc(&tam, 1, 72.0), ve_trang_doc(&out, so, 72.0));
                    assert_eq!((a.rong, a.cao), (b.rong, b.cao), "rotate {r}, xoay {goc}, trang {so}: kích thước");
                    assert_eq!(a.du_lieu, b.du_lieu, "rotate {r}, xoay {goc}, trang {so}: xem trước khác xuất");
                }
            }
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn van_ban_khong_trang_xoa_van_chep_nguyen_luong_anh_va_ho_so_khong_xoa_byte_nhu_cu() {
        let d = thu_muc_tam("khong_xoa");
        let nguon = d.join("nguon");
        std::fs::create_dir_all(&nguon).unwrap();
        let pdf = nguon.join("hs.pdf");
        std::fs::write(&pdf, pdf_scan_4_trang()).unwrap();
        let nhan = [(3, Nhan::Index)];
        // Cũ: không tuỳ chọn
        let (ra_cu, ra_moi, ra_xoa4) = (d.join("cu"), d.join("moi"), d.join("xoa4"));
        let kq_cu = tach_thu_muc(&nguon, &ra_cu, &[ho_so(&pdf, &nhan, &[])], MAU_TEN_MAC_DINH, &AtomicBool::new(false), &|_| {}).unwrap();
        let kq_moi = tach_thu_muc_voi(&nguon, &ra_moi, &[ho_so(&pdf, &nhan, &[])], MAU_TEN_MAC_DINH, &AtomicBool::new(false), &|_| {}, &TuyChonTach::default()).unwrap();
        assert_eq!(kq_cu.dong.len(), kq_moi.dong.len());
        for (a, b) in kq_cu.dong.iter().zip(&kq_moi.dong) {
            assert_eq!(std::fs::read(&a.file_ra).unwrap(), std::fs::read(&b.file_ra).unwrap());
        }
        // Lần xoá chỉ ở trang 4: văn bản chứa trang 1–2 giữ đúng byte như đường cũ
        let tc = TuyChonTach { xoa_ghim: vec![vec![vung_vet(TapTrang::mot(4))]], ..Default::default() };
        let kq4 = tach_thu_muc_voi(&nguon, &ra_xoa4, &[ho_so(&pdf, &nhan, &[])], MAU_TEN_MAC_DINH, &AtomicBool::new(false), &|_| {}, &tc).unwrap();
        assert!(kq4.loi.is_empty(), "{:?}", kq4.loi);
        let vb_khong_xoa = kq_cu.dong.iter().position(|x| !x.trang_dai.contains(&4)).expect("có văn bản không chứa trang 4");
        assert_eq!(std::fs::read(&kq_cu.dong[vb_khong_xoa].file_ra).unwrap(), std::fs::read(&kq4.dong[vb_khong_xoa].file_ra).unwrap(), "văn bản không có trang xoá phải y nguyên");
        let vb_xoa = kq_cu.dong.iter().position(|x| x.trang_dai.contains(&4)).unwrap();
        assert_ne!(std::fs::read(&kq_cu.dong[vb_xoa].file_ra).unwrap(), std::fs::read(&kq4.dong[vb_xoa].file_ra).unwrap());
        // Hồ sơ không nhãn + có lần xoá: không còn chép nguyên file
        let (ra_a, ra_b) = (d.join("a"), d.join("b"));
        let khong_nhan = tach_thu_muc(&nguon, &ra_a, &[ho_so(&pdf, &[], &[])], MAU_TEN_MAC_DINH, &AtomicBool::new(false), &|_| {}).unwrap();
        assert_eq!(khong_nhan.sao_nguyen, 1);
        assert_eq!(std::fs::read(&khong_nhan.dong[0].file_ra).unwrap(), std::fs::read(&pdf).unwrap(), "hồ sơ nguyên vẹn phải chép đúng từng byte (giữ chữ ký số)");
        let tc = TuyChonTach { xoa_ghim: vec![vec![vung_vet(TapTrang::mot(1))]], ..Default::default() };
        let co_xoa = tach_thu_muc_voi(&nguon, &ra_b, &[ho_so(&pdf, &[], &[])], MAU_TEN_MAC_DINH, &AtomicBool::new(false), &|_| {}, &tc).unwrap();
        assert_eq!(co_xoa.sao_nguyen, 0);
        let (goc, moi) = (std::fs::read(&pdf).unwrap(), std::fs::read(&co_xoa.dong[0].file_ra).unwrap());
        assert_ne!(goc, moi);
        // Trang 2–4 giữ nguyên luồng ảnh gốc
        let (dg, dm) = (PdfDocument::open(pdf.to_str().unwrap()).unwrap(), PdfDocument::open(co_xoa.dong[0].file_ra.to_str().unwrap()).unwrap());
        for i in 1..4 {
            assert_eq!(luong_anh(&dg, i), luong_anh(&dm, i), "trang {} không có lần xoá", i + 1);
        }
        assert_ne!(luong_anh(&dg, 0), luong_anh(&dm, 0));
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Xoá thật: file xuất không còn luồng ảnh gốc (chứa vết ghim) của trang đã xoá, dù ảnh gốc từng được ghép vào.
    #[test]
    fn file_xuat_khong_con_luong_anh_goc_cua_trang_da_xoa() {
        let d = thu_muc_tam("xoa_that");
        let nguon = d.join("nguon");
        std::fs::create_dir_all(&nguon).unwrap();
        let pdf = nguon.join("hs.pdf");
        std::fs::write(&pdf, pdf_scan_4_trang()).unwrap();
        let goc_p1 = anh_xam(W, H, 235, &VET); // ảnh trang 1, lưu thô không nén trong PDF nguồn
        let ra = d.join("ra");
        let tc = TuyChonTach { xoa_ghim: vec![vec![vung_vet(TapTrang::mot(1))]], ..Default::default() };
        let kq = tach_thu_muc_voi(&nguon, &ra, &[ho_so(&pdf, &[], &[])], MAU_TEN_MAC_DINH, &AtomicBool::new(false), &|_| {}, &tc).unwrap();
        let bytes = std::fs::read(&kq.dong[0].file_ra).unwrap();
        let tim = |kim: &[u8]| bytes.windows(kim.len()).any(|w| w == kim);
        assert!(!tim(&goc_p1[1000..1200]), "luồng ảnh gốc trang 1 còn trong file xuất");
        // Trang không xoá vẫn nguyên (kiểm cách tìm đúng)
        assert!(tim(&anh_rgb(W, H, &VET)[1000..1200]));
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Chip chọn trang + xoá ghim + nén Mức 1 trong cùng một lần tách: đúng trang theo chip, vết đã xoá, không lớn hơn
    /// file gốc, trang xem trước == trang xuất.
    #[test]
    fn tach_voi_chip_xoa_ghim_va_nen_muc_1_xuat_dung_trang_va_khop_xem_truoc() {
        use crate::chuc_nang::tach_van_ban::core::cat_nang_cao::CatNangCao;
        use crate::chung::cau_hinh::CauHinhNen;
        let d = thu_muc_tam("chip_xoa_nen");
        let nguon = d.join("nguon");
        std::fs::create_dir_all(&nguon).unwrap();
        let pdf = nguon.join("hs.pdf");
        std::fs::write(&pdf, pdf_scan_4_trang()).unwrap();
        let ds = vec![vung_vet(TapTrang::mot(2))];
        let tc = TuyChonTach { xoa_ghim: vec![ds.clone()], cat: CatNangCao::moi(vec!["2-3".into()]), nen: CauHinhNen::default() };
        let kq = tach_thu_muc_voi(&nguon, &d.join("ra"), &[ho_so(&pdf, &[], &[])], MAU_TEN_MAC_DINH, &AtomicBool::new(false), &|_| {}, &tc).unwrap();
        assert!(kq.loi.is_empty(), "{:?}", kq.loi);
        assert_eq!(kq.sao_nguyen, 0, "có chip + lần xoá thì phải ghi lại file");
        assert_eq!(kq.dong.len(), 1);
        let ra = &kq.dong[0].file_ra;
        let out = PdfDocument::open(ra.to_str().unwrap()).unwrap();
        assert_eq!(out.page_count().unwrap(), 2, "chip 2-3 lấy đúng 2 trang");
        assert!(std::fs::metadata(ra).unwrap().len() <= std::fs::metadata(&pdf).unwrap().len(), "dung lượng vượt file gốc");
        // Vết ghim của trang 2 không còn trong file xuất (gồm cả luồng ảnh gốc), trang 3 (không xoá) vẫn còn nguyên
        let bytes = std::fs::read(ra).unwrap();
        let tim = |kim: &[u8]| bytes.windows(kim.len()).any(|w| w == kim);
        let goc_p2 = jpeg_xam(W, H, 235, &VET, 80);
        assert!(!tim(&goc_p2[200..400]), "luồng ảnh gốc trang 2 còn trong file xuất");
        let src = PdfDocument::open(pdf.to_str().unwrap()).unwrap();
        let (tam, _) = tao_trang_xem_truoc(&src, 2, 0, &ds).unwrap();
        let (a, b) = (ve_trang_doc(&tam, 1, 72.0), ve_trang_doc(&out, 1, 72.0));
        assert_eq!((a.rong, a.cao), (b.rong, b.cao));
        assert_eq!(a.du_lieu, b.du_lieu, "xem trước khác xuất");
        assert!(diem(&b, 35, 45)[0] > 150, "vết còn");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn lan_xoa_vuot_so_trang_bi_bo_va_bao_khong_loi() {
        let d = thu_muc_tam("vuot");
        let nguon = d.join("nguon");
        std::fs::create_dir_all(&nguon).unwrap();
        let pdf = nguon.join("hs.pdf");
        std::fs::write(&pdf, pdf_scan_4_trang()).unwrap();
        let tc = TuyChonTach { xoa_ghim: vec![vec![vung_vet(TapTrang::moi([2, 9], LocTrang::Moi))]], ..Default::default() };
        let kq = tach_thu_muc_voi(&nguon, &d.join("ra"), &[ho_so(&pdf, &[], &[])], MAU_TEN_MAC_DINH, &AtomicBool::new(false), &|_| {}, &tc).unwrap();
        assert!(kq.loi.is_empty(), "{:?}", kq.loi);
        assert!(kq.canh_bao.iter().any(|c| c.contains("trang 9") && c.contains("4 trang")), "{:?}", kq.canh_bao);
        assert_eq!(kq.sao_nguyen, 1, "lần xoá bị bỏ nên vẫn chép nguyên");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Trang 200 × 280 có ảnh chỉ phủ góc dưới-trái (100 × 100 điểm).
    fn pdf_anh_goc_trai_duoi() -> Vec<u8> {
        let mut p = TaoPdf::moi();
        let cha = p.cap();
        let anh = p.luong(&format!("/Type /XObject /Subtype /Image /Width {W} /Height {H} /ColorSpace /DeviceGray /BitsPerComponent 8"), &anh_xam(W, H, 235, &VET));
        let nd = p.luong("", b"q 100 0 0 100 0 0 cm /Im0 Do Q");
        let t = p.them(&format!("<< /Type /Page /Parent {cha} 0 R /MediaBox [0 0 {W} {H}] /Resources << /XObject << /Im0 {anh} 0 R >> >> /Contents {nd} 0 R >>"));
        p.ket_thuc(cha, &[t], "")
    }

    /// Nét bút chỉ 1 điểm (bấm không kéo): xoá được chấm đó, không panic, luồng ảnh của trang đổi.
    #[test]
    fn net_mot_diem_xoa_duoc_cham_khong_panic() {
        let src = PdfDocument::from_bytes(&pdf_scan_4_trang()).unwrap();
        let net = NetBut { ap_trang: ApTrang::TatCa, muc: 100, be_day_px: 40, dau: net_but::DauBut::Tron, diem: vec![(0.5, 0.5)] };
        let ds = vec![LanXoa { hinh: HinhXoa::net(net), trang: TapTrang::mot(1), chan: vec![], ai: false, nen_trang: false }];
        let kq = sua_trang(&src, 1, &ds).unwrap();
        assert_eq!(kq.luong.len(), 1, "nét 1 điểm không sửa được ảnh: {:?}", kq.khong_sua);
        assert_ne!(kq.luong[0].luong, luong_anh(&src, 0));
    }

    /// Vùng xoá không chạm ảnh nào của trang (chỉ có chữ / vector ở đó): không đổi luồng ảnh, vẫn ghi file, báo cảnh báo.
    #[test]
    fn vung_xoa_ngoai_anh_bao_canh_bao_va_giu_nguyen_anh() {
        let d = thu_muc_tam("ngoai_anh");
        let nguon = d.join("nguon");
        std::fs::create_dir_all(&nguon).unwrap();
        let pdf = nguon.join("hs.pdf");
        std::fs::write(&pdf, pdf_anh_goc_trai_duoi()).unwrap();
        let ds = vec![LanXoa { hinh: HinhXoa::chu_nhat(0.6, 0.05, 0.3, 0.2), trang: TapTrang::mot(1), chan: vec![], ai: false, nen_trang: false }];
        let tc = TuyChonTach { xoa_ghim: vec![ds], ..Default::default() };
        let kq = tach_thu_muc_voi(&nguon, &d.join("ra"), &[ho_so(&pdf, &[], &[])], MAU_TEN_MAC_DINH, &AtomicBool::new(false), &|_| {}, &tc).unwrap();
        assert!(kq.loi.is_empty(), "{:?}", kq.loi);
        assert_eq!(kq.dong.len(), 1);
        assert!(kq.canh_bao.iter().any(|c| c.contains("không chạm ảnh")), "{:?}", kq.canh_bao);
        let out = PdfDocument::open(kq.dong[0].file_ra.to_str().unwrap()).unwrap();
        assert_eq!(luong_anh(&out, 0), luong_anh(&PdfDocument::open(pdf.to_str().unwrap()).unwrap(), 0));
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Thư mục đích của hồ sơ bị một file cùng tên chiếm chỗ: báo lỗi của hồ sơ đó, không panic, không ghi gì.
    #[test]
    fn thu_muc_ra_bi_file_chiem_cho_bao_loi_khong_panic() {
        let d = thu_muc_tam("ra_la_file");
        let nguon = d.join("nguon");
        std::fs::create_dir_all(&nguon).unwrap();
        let pdf = nguon.join("hs.pdf");
        std::fs::write(&pdf, pdf_scan_4_trang()).unwrap();
        let ra = d.join("ra");
        std::fs::create_dir_all(&ra).unwrap();
        std::fs::write(ra.join("hs"), b"file").unwrap();
        let tc = TuyChonTach { xoa_ghim: vec![vec![vung_vet(TapTrang::mot(1))]], ..Default::default() };
        let kq = tach_thu_muc_voi(&nguon, &ra, &[ho_so(&pdf, &[], &[])], MAU_TEN_MAC_DINH, &AtomicBool::new(false), &|_| {}, &tc).unwrap();
        assert!(kq.dong.is_empty());
        assert_eq!(kq.loi.len(), 1, "{:?}", kq.loi);
        assert!(kq.loi[0].1.contains("không tạo được thư mục"), "{:?}", kq.loi);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Phạm vi Lẻ: chỉ trang 1 và 3 bị sửa luồng ảnh khi xuất; trang 2 và 4 giữ nguyên luồng gốc.
    #[test]
    fn pham_vi_le_chi_sua_trang_le_khi_xuat() {
        let d = thu_muc_tam("le");
        let nguon = d.join("nguon");
        std::fs::create_dir_all(&nguon).unwrap();
        let pdf = nguon.join("hs.pdf");
        std::fs::write(&pdf, pdf_scan_4_trang()).unwrap();
        let tc = TuyChonTach { xoa_ghim: vec![vec![vung_vet(TapTrang::moi(1..=4, LocTrang::Le))]], ..Default::default() };
        let kq = tach_thu_muc_voi(&nguon, &d.join("ra"), &[ho_so(&pdf, &[], &[])], MAU_TEN_MAC_DINH, &AtomicBool::new(false), &|_| {}, &tc).unwrap();
        assert!(kq.loi.is_empty(), "{:?}", kq.loi);
        let out = PdfDocument::open(kq.dong[0].file_ra.to_str().unwrap()).unwrap();
        let src = PdfDocument::open(pdf.to_str().unwrap()).unwrap();
        assert_eq!(out.page_count().unwrap(), 4);
        for i in 0..4 {
            let (goc, moi) = (luong_anh(&src, i), luong_anh(&out, i));
            if i % 2 == 0 {
                assert_ne!(goc, moi, "trang {} lẻ phải bị sửa", i + 1);
            } else {
                assert_eq!(goc, moi, "trang {} chẵn không được đổi", i + 1);
            }
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn trang_khong_sua_duoc_bao_canh_bao_va_van_ban_van_ra() {
        let d = thu_muc_tam("jpx");
        let nguon = d.join("nguon");
        std::fs::create_dir_all(&nguon).unwrap();
        let mut p = TaoPdf::moi();
        let cha = p.cap();
        let anh = p.luong(&format!("/Type /XObject /Subtype /Image /Width {W} /Height {H} /ColorSpace /DeviceGray /BitsPerComponent 8 /Filter /JPXDecode"), b"khong phai jpx that");
        let nd = p.luong("", format!("q {W} 0 0 {H} 0 0 cm /Im0 Do Q").as_bytes());
        let t = p.them(&format!("<< /Type /Page /Parent {cha} 0 R /MediaBox [0 0 {W} {H}] /Resources << /XObject << /Im0 {anh} 0 R >> >> /Contents {nd} 0 R >>"));
        let pdf = nguon.join("jpx.pdf");
        std::fs::write(&pdf, p.ket_thuc(cha, &[t], "")).unwrap();
        let tc = TuyChonTach { xoa_ghim: vec![vec![vung_vet(TapTrang::mot(1))]], ..Default::default() };
        let kq = tach_thu_muc_voi(&nguon, &d.join("ra"), &[ho_so(&pdf, &[], &[])], MAU_TEN_MAC_DINH, &AtomicBool::new(false), &|_| {}, &tc).unwrap();
        assert!(kq.loi.is_empty(), "{:?}", kq.loi);
        assert_eq!(kq.dong.len(), 1);
        assert!(kq.canh_bao.iter().any(|c| c.contains("trang 1") && c.contains("JPEG 2000")), "{:?}", kq.canh_bao);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn kho_ghi_doc_lan_xoa_kho_cu_van_doc_va_nen_giu_ban_ghi() {
        use crate::chung::kho::Kho;
        let d = thu_muc_tam("kho");
        let duong = d.join("kho_tach.bin");
        let id: Id = (0xAB, 1234);
        let du_lieu = DuLieuXoaGhim { luc: 777, lan: mau_lan() };
        {
            let mut k = Kho::mo(&duong).unwrap();
            assert!(doc_kho(&mut k, id).lan.is_empty());
            ghi_kho(&mut k, id, &DuLieuXoaGhim { luc: 1, lan: vec![] });
            assert!(k.khac(XOA_GHIM_TACH, id).is_none(), "chưa từng có + rỗng → không ghi");
            ghi_kho(&mut k, id, &du_lieu);
            k.day().unwrap();
        }
        let mut k = Kho::mo(&duong).unwrap();
        assert_eq!(doc_kho(&mut k, id), du_lieu);
        // Phần Tách cũ (nhãn) cùng khoá đọc / ghi bình thường bên cạnh bản ghi lần xoá
        let mut bt = crate::chung::kho::BanTach { so_trang: 4, luc: 5, ..Default::default() };
        bt.nhan.insert(2, Nhan::Index);
        k.ghi_tach(id, &bt).unwrap();
        assert_eq!(k.tach(id).unwrap().nhan.get(&2), Some(&Nhan::Index));
        assert_eq!(doc_kho(&mut k, id), du_lieu);
        // Nén kho vẫn giữ bản ghi loại mới
        k.nen().unwrap();
        drop(k);
        let mut k = Kho::mo(&duong).unwrap();
        assert_eq!(doc_kho(&mut k, id), du_lieu);
        // Xoá hết lần xoá → bia mộ mang mốc mới
        ghi_kho(&mut k, id, &DuLieuXoaGhim { luc: 900, lan: vec![] });
        k.day().unwrap();
        drop(k);
        let mut k = Kho::mo(&duong).unwrap();
        let bia = doc_kho(&mut k, id);
        assert!(bia.lan.is_empty() && bia.luc == 900);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Đo xuất 40 trang A4 300 dpi (JPEG màu 4:2:0 và 1 bit G4): `cargo test --release do_hieu_nang_xuat -- --ignored --nocapture`.
    #[test]
    #[ignore = "đo hiệu năng, chạy tay ở bản release"]
    fn do_hieu_nang_xuat_xoa_ghim() {
        use jpeg_encoder::SamplingFactor;
        let (rong, cao, so_trang) = (2480u32, 3508u32, 40usize);
        let vet = [(200, 300, 554, 654)];
        let jpeg = jpeg_rgb(rong, cao, &vet, 75, SamplingFactor::F_2_2);
        let bit = crate::chung::pdf::ma_anh::ma_g4(&anh_1_bit(rong, cao, &vet), rong, cao).unwrap();
        for (ten, khoa, du_lieu) in [
            ("JPEG 4:2:0", format!("/Width {rong} /Height {cao} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode"), jpeg),
            ("1 bit G4", format!("/Width {rong} /Height {cao} /ColorSpace /DeviceGray /BitsPerComponent 1 /Filter /CCITTFaxDecode /DecodeParms << /K -1 /Columns {rong} /Rows {cao} >>"), bit),
        ] {
            let d = thu_muc_tam("hieu_nang");
            let nguon = d.join("nguon");
            std::fs::create_dir_all(&nguon).unwrap();
            let mut p = TaoPdf::moi();
            let cha = p.cap();
            let mut trang = Vec::new();
            for _ in 0..so_trang {
                let anh = p.luong(&format!("/Type /XObject /Subtype /Image {khoa}"), &du_lieu);
                let nd = p.luong("", b"q 595 0 0 842 0 0 cm /Im0 Do Q");
                trang.push(p.them(&format!("<< /Type /Page /Parent {cha} 0 R /MediaBox [0 0 595 842] /Resources << /XObject << /Im0 {anh} 0 R >> >> /Contents {nd} 0 R >>")));
            }
            let pdf = nguon.join("hs.pdf");
            std::fs::write(&pdf, p.ket_thuc(cha, &trang, "")).unwrap();
            let goc_kb = std::fs::metadata(&pdf).unwrap().len() / 1024;
            let tc = TuyChonTach { xoa_ghim: vec![vec![vung_vet(TapTrang::moi(1..=so_trang as u32, LocTrang::Moi))]], ..Default::default() };
            let t0 = std::time::Instant::now();
            let kq = tach_thu_muc_voi(&nguon, &d.join("ra"), &[ho_so(&pdf, &[], &[])], MAU_TEN_MAC_DINH, &AtomicBool::new(false), &|_| {}, &tc).unwrap();
            let giay = t0.elapsed().as_secs_f64();
            assert!(kq.loi.is_empty() && kq.canh_bao.is_empty(), "{:?} {:?}", kq.loi, kq.canh_bao);
            let ra_kb = std::fs::metadata(&kq.dong[0].file_ra).unwrap().len() / 1024;
            // Một trang: thời gian sua_trang riêng
            let src = PdfDocument::open(pdf.to_str().unwrap()).unwrap();
            let t1 = std::time::Instant::now();
            let _ = sua_trang(&src, 1, &tc.xoa_ghim[0]).unwrap();
            println!("{ten}: {so_trang} trang xuất {giay:.2} s = {:.1} trang/s ({goc_kb} KB → {ra_kb} KB); 1 trang sua_trang {:.0} ms", so_trang as f64 / giay, t1.elapsed().as_secs_f64() * 1000.0);
            let _ = std::fs::remove_dir_all(&d);
        }
    }

    fn mau_lan() -> Vec<LanXoa> {
        vec![
            vung_vet(TapTrang::moi([1, 2, 3], LocTrang::Le)),
            LanXoa { hinh: HinhXoa::net(NetBut { ap_trang: ApTrang::TatCa, muc: 100, be_day_px: 40, dau: net_but::DauBut::Tron, diem: vec![(0.2, 0.2), (0.4, 0.4)] }), trang: TapTrang::mot(4), chan: vec![VungBaoVe { x: 0.1, y: 0.1, rong: 0.1, cao: 0.1 }], ai: true, nen_trang: true },
        ]
    }
}
