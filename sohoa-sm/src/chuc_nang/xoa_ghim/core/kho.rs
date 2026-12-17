//! Dữ liệu Xóa ghim trong kho riêng `<gốc dữ liệu>/kho_xoa_ghim.bin` (cùng code kho Tách, loại bản ghi riêng):
//! - `VUNG_FILE`: vùng riêng của 1 PDF (khoá id nội dung PDF — đổi tên / di chuyển vẫn theo);
//! - `VUNG_THU_MUC`: vùng chung + tuỳ chọn của 1 thư mục nguồn (khoá đường dẫn thư mục — đổi tên thư mục thì chọn lại);
//! - `NHAT_KY`: lần xoá ghim sau cùng của 1 PDF nguồn (khoá id nguồn): id file kết quả, mã cấu hình, trang đã xử lý;
//! - `GHI_THU_MUC`: nơi ghi kết quả của thư mục nguồn (cùng khoá với `VUNG_THU_MUC`);
//! - `THAO_TAC_THU_MUC` / `THAO_TAC_FILE`: vùng cắt (dải mép, khung giữ) + xoay / nghiêng — phần chung của thư mục
//!   (mức Mọi / Lẻ / Chẵn) và phần riêng của 1 PDF (mức Trang chọn). Dữ liệu mới nằm ở loại bản ghi riêng (phiên bản 3):
//!   bản cũ bỏ qua loại lạ nên không mất vùng xoá, còn `VUNG_*` không có dữ liệu mới thì ghi đúng byte phiên bản 2.
//!
//! Nơi ghi là bản ghi riêng chứ không nối đuôi `VUNG_THU_MUC`: bản 2.5.x đọc `VUNG_THU_MUC` đòi hết byte đúng chỗ
//! (`het`) nên gặp phần đuôi sẽ bỏ cả vùng của thư mục; còn loại bản ghi lạ thì bản cũ giữ nguyên, không đọc.
//! "Nhận diện layout" nằm ở bit 4 của byte cờ tuỳ chọn — bản cũ chỉ đọc bit 0–3.
//!
//! Mọi nội dung mở đầu bằng phiên bản định dạng (1 byte) + mốc sửa (ms) — gộp giữa máy: mốc sau thắng.
//! Đọc nội dung lạ / hỏng / ngoài giới hạn → coi như không có (không làm hỏng phần khác).
//! Thứ tự khoá khi cần cả 2 kho: kho Tách rồi kho Xóa ghim, không giữ 2 khoá qua đọc / ghi file.

use super::khung_giu::KhungGiu;
use super::thao_tac::{LoaiThaoTac, ThaoTac, NGHIENG_TOI_DA};
use super::net_but::NetBut;
use super::vung::{ApTrang, LoaiVung, ViTri, Vung};
use super::xu_ly::TuyChon;
use crate::chung::kho::{Id, Kho, KHAC_TU};
use std::path::PathBuf;

pub const VUNG_FILE: u8 = KHAC_TU;
pub const VUNG_THU_MUC: u8 = KHAC_TU + 1;
pub const NHAT_KY: u8 = KHAC_TU + 2;
pub const GHI_THU_MUC: u8 = KHAC_TU + 3;
pub const THAO_TAC_THU_MUC: u8 = KHAC_TU + 4;
pub const THAO_TAC_FILE: u8 = KHAC_TU + 5;
/// Kết quả Scan hướng của 1 PDF (khoá id nội dung): đúng định dạng cache phân tích của Tách (`cache_trang`).
pub const QUET: u8 = KHAC_TU + 6;
/// Góc nghiêng đã đo của từng trang (thưa) của 1 PDF.
pub const NGHIENG: u8 = KHAC_TU + 7;
/// Nhãn Trắng / Nội dung người dùng đã duyệt + xác nhận xoay của từng trang (thưa) của 1 PDF.
pub const DUYET_FILE: u8 = KHAC_TU + 8;
/// Nét bút lông xoá riêng của 1 PDF (khoá id nội dung) / chung của thư mục (khoá đường dẫn). Bản ghi riêng để bản cũ
/// của app vẫn đọc nguyên các bản ghi vùng.
pub const NET_BUT_FILE: u8 = KHAC_TU + 9;
pub const NET_BUT_THU_MUC: u8 = KHAC_TU + 10;

/// Phiên bản ghi của bản ghi cũ (`VUNG_*`, `NHAT_KY`, `GHI_THU_MUC`) và tiền tố mã cấu hình.
/// 2: vùng lưu mức xoá 0–100; 1: ngưỡng 1–30 (đọc được, đổi sang mức xoá).
const PHIEN_BAN_CU: u8 = 2;
/// Phiên bản ghi của loại bản ghi thao tác; đọc được 1…3 (loại vùng cắt chỉ hợp lệ từ bản 3).
const PHIEN_BAN: u8 = 3;
/// Cỡ 1 vùng khi ghi (byte): vị trí 1 + loại 1 + kiểu trang 1 + trang 4 + 4 toạ độ 32 + 2 cỡ điểm ảnh 8 + mức 1.
/// Không có giới hạn số vùng; khi đọc, số khai báo × cỡ này phải vừa số byte còn lại (không cấp bộ nhớ theo dữ liệu lạ).
const CO_VUNG: usize = 48;
/// Cỡ 1 thao tác khi ghi (byte): loại 1 + kiểu trang 1 + trang 4 + giá trị 2.
const CO_THAO_TAC: usize = 8;
/// Giới hạn độ dài đường dẫn thư mục ghi (byte UTF-8).
const TOI_DA_DUONG_DAN: usize = 32 * 1024;

/// Cách ghi trang đã xử lý.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CauHinhXuat {
    /// DPI vẽ trang đã xử lý; 0 = theo ảnh scan của trang (tối đa 600).
    pub dpi: u16,
    /// Chất lượng JPEG (1–100).
    pub chat_luong: u8,
    /// Trang đen trắng / xám ghi gọn hơn (đen trắng: ảnh 2 mức nén không mất; xám: JPEG xám).
    pub nen_den_trang: bool,
}

impl Default for CauHinhXuat {
    fn default() -> Self {
        CauHinhXuat { dpi: 0, chat_luong: 90, nen_den_trang: false }
    }
}

pub use crate::chung::cau_hinh::KieuGhi;

/// Nơi ghi kết quả của 1 thư mục nguồn (không vào mã cấu hình: vị trí ghi không đổi nội dung kết quả).
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct CauHinhGhi {
    pub kieu: KieuGhi,
    /// Thư mục ra khi nhân bản; `None` = `<nguồn>_xoaghim` cạnh nguồn.
    pub thu_muc: Option<PathBuf>,
    /// Ghi đè chính file nguồn (thắng `kieu`).
    pub ghi_de: bool,
}

impl CauHinhGhi {
    pub fn ma_hoa(&self, luc: u64) -> Vec<u8> {
        let mut g = Ghi::moi(PHIEN_BAN_CU, luc);
        g.u8(match self.kieu {
            KieuGhi::NhanBan => 0,
            KieuGhi::CanhFile => 1,
        });
        g.u8(self.ghi_de as u8);
        let p = self.thu_muc.as_ref().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
        g.u32(p.len() as u32);
        g.0.extend(p.as_bytes());
        g.0
    }
    pub fn giai_ma(b: &[u8]) -> Option<Self> {
        let mut d = Doc(b, 0);
        d.dau()?;
        let kieu = match d.u8()? {
            0 => KieuGhi::NhanBan,
            1 => KieuGhi::CanhFile,
            _ => return None,
        };
        let ghi_de = match d.u8()? {
            0 => false,
            1 => true,
            _ => return None,
        };
        let n = d.u32()? as usize;
        (n <= TOI_DA_DUONG_DAN && n == d.0.len()).then_some(())?;
        let p = std::str::from_utf8(d.0).ok()?;
        Some(CauHinhGhi { kieu, thu_muc: (!p.is_empty()).then(|| PathBuf::from(p)), ghi_de })
    }
}

/// Phần chung của 1 thư mục nguồn.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct ThuMuc {
    pub luc: u64,
    /// Vùng xoá / bảo vệ (bản ghi `VUNG_THU_MUC`) rồi vùng cắt chung (bản ghi `THAO_TAC_THU_MUC`).
    pub vung: Vec<Vung>,
    /// Xoay / nghiêng chung (chỉ mức Mọi / Lẻ / Chẵn).
    pub thao_tac: Vec<ThaoTac>,
    /// Nét bút lông xoá chung (bản ghi `NET_BUT_THU_MUC`).
    pub net: Vec<NetBut>,
    pub tuy_chon: TuyChon,
    pub xuat: CauHinhXuat,
    /// Nơi ghi kết quả — lưu ở bản ghi `GHI_THU_MUC` (`ma_hoa` / `giai_ma` của `ThuMuc` không chứa phần này).
    pub ghi: CauHinhGhi,
}

/// Vùng riêng của 1 PDF.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct VungFile {
    pub luc: u64,
    /// Vùng xoá / bảo vệ (bản ghi `VUNG_FILE`) rồi vùng cắt riêng (bản ghi `THAO_TAC_FILE`, chỉ Trang chọn).
    pub vung: Vec<Vung>,
    /// Xoay / nghiêng riêng (chỉ Trang chọn).
    pub thao_tac: Vec<ThaoTac>,
    /// Nét bút lông xoá riêng (chỉ Trang chọn; bản ghi `NET_BUT_FILE`).
    pub net: Vec<NetBut>,
}

/// Lần xoá ghim sau cùng của 1 PDF nguồn.
#[derive(Clone, Debug, PartialEq)]
pub struct NhatKy {
    pub luc: u64,
    /// Id nội dung file kết quả lúc ghi — so với file đang có ở thư mục ra để biết kết quả còn nguyên.
    pub ket_qua: Id,
    /// Băm vùng + tuỳ chọn đã dùng (đổi cấu hình → biết kết quả cũ không còn đúng cấu hình hiện tại).
    pub ma_cau_hinh: u64,
    pub so_trang: u32,
    /// DPI lớn nhất đã vẽ (0 = không trang nào phải vẽ lại).
    pub dpi: u16,
    pub ai: bool,
    /// Trang đã xử lý (từ 0), dạng dải `[đầu, cuối]`.
    pub trang: Vec<(u32, u32)>,
}

/// Gộp danh sách trang tăng dần thành dải liền.
pub fn thanh_dai(trang: &[u32]) -> Vec<(u32, u32)> {
    let mut ra: Vec<(u32, u32)> = Vec::new();
    for &t in trang {
        match ra.last_mut() {
            Some((_, cuoi)) if *cuoi + 1 == t => *cuoi = t,
            _ => ra.push((t, t)),
        }
    }
    ra
}

struct Ghi(Vec<u8>);

impl Ghi {
    fn moi(phien_ban: u8, luc: u64) -> Self {
        let mut b = vec![phien_ban];
        b.extend(luc.to_le_bytes());
        Ghi(b)
    }
    fn u8(&mut self, v: u8) {
        self.0.push(v);
    }
    fn u16(&mut self, v: u16) {
        self.0.extend(v.to_le_bytes());
    }
    fn u32(&mut self, v: u32) {
        self.0.extend(v.to_le_bytes());
    }
    fn u64(&mut self, v: u64) {
        self.0.extend(v.to_le_bytes());
    }
    fn f64(&mut self, v: f64) {
        self.0.extend(v.to_le_bytes());
    }
    fn vung(&mut self, ds: &[Vung]) {
        self.u32(ds.len() as u32);
        for v in ds {
            self.u8(ma_vi_tri(v.vi_tri));
            self.u8(match v.loai {
                LoaiVung::Xoa => 0,
                LoaiVung::BaoVe => 1,
                LoaiVung::VoDoi => 2,
                LoaiVung::Cat => 3,
                LoaiVung::Giu => 4,
            });
            self.ap_trang(v.ap_trang);
            for x in [v.x, v.y, v.rong, v.cao] {
                self.f64(x);
            }
            self.u32(v.rong_px);
            self.u32(v.cao_px);
            self.u8(v.muc);
        }
    }
    fn ap_trang(&mut self, ap: ApTrang) {
        let (kieu, trang) = match ap {
            ApTrang::TatCa => (0, 0),
            ApTrang::Le => (1, 0),
            ApTrang::Chan => (2, 0),
            ApTrang::MotTrang(t) => (3, t),
        };
        self.u8(kieu);
        self.u32(trang);
    }
    fn thao_tac(&mut self, ds: &[ThaoTac]) {
        self.u32(ds.len() as u32);
        for t in ds {
            self.u8(match t.loai {
                LoaiThaoTac::Xoay => 0,
                LoaiThaoTac::Nghieng => 1,
            });
            self.ap_trang(t.ap_trang);
            self.0.extend(t.gia_tri.to_le_bytes());
        }
    }
}

/// Vùng xoá / bảo vệ trong danh sách (bản ghi cũ chỉ chứa nhóm này).
fn vung_xoa(ds: &[Vung]) -> Vec<Vung> {
    ds.iter().filter(|v| !v.loai.la_cat()).cloned().collect()
}

/// Vùng cắt trong danh sách.
fn vung_cat(ds: &[Vung]) -> Vec<Vung> {
    ds.iter().filter(|v| v.loai.la_cat()).cloned().collect()
}

/// Bộ đọc: dữ liệu còn lại + phiên bản (đọc ở `dau`).
struct Doc<'a>(&'a [u8], u8);

impl Doc<'_> {
    fn lay<const N: usize>(&mut self) -> Option<[u8; N]> {
        let (a, b) = self.0.split_first_chunk::<N>()?;
        self.0 = b;
        Some(*a)
    }
    fn u8(&mut self) -> Option<u8> {
        Some(self.lay::<1>()?[0])
    }
    fn u16(&mut self) -> Option<u16> {
        Some(u16::from_le_bytes(self.lay()?))
    }
    fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.lay()?))
    }
    fn u64(&mut self) -> Option<u64> {
        Some(u64::from_le_bytes(self.lay()?))
    }
    fn f64(&mut self) -> Option<f64> {
        Some(f64::from_le_bytes(self.lay()?))
    }
    /// Phiên bản + mốc sửa.
    fn dau(&mut self) -> Option<u64> {
        let pb = self.u8()?;
        (1..=PHIEN_BAN).contains(&pb).then_some(())?;
        self.1 = pb;
        self.u64()
    }
    fn vung(&mut self) -> Option<Vec<Vung>> {
        let n = self.so_muc(CO_VUNG)?;
        let mut ds = Vec::with_capacity(n);
        for _ in 0..n {
            let vi_tri = vi_tri_tu_ma(self.u8()?)?;
            let loai = match self.u8()? {
                0 => LoaiVung::Xoa,
                1 => LoaiVung::BaoVe,
                2 => LoaiVung::VoDoi,
                3 if self.1 >= 3 => LoaiVung::Cat,
                4 if self.1 >= 3 => LoaiVung::Giu,
                _ => return None,
            };
            let ap_trang = self.ap_trang()?;
            let v = Vung { vi_tri, loai, ap_trang, x: self.f64()?, y: self.f64()?, rong: self.f64()?, cao: self.f64()?, rong_px: self.u32()?, cao_px: self.u32()?, muc: {
                let m = self.u8()?;
                if self.1 == 1 { crate::chuc_nang::xoa_ghim::core::vung::muc_tu_nguong(m) } else { m }
            } };
            hop_le(&v).then_some(())?;
            ds.push(v);
        }
        Some(ds)
    }
    /// Số mục khai báo, kiểm số × cỡ 1 mục ≤ số byte còn lại trước khi cấp bộ nhớ.
    fn so_muc(&mut self, co_muc: usize) -> Option<usize> {
        let n = self.u32()? as usize;
        (n.checked_mul(co_muc)? <= self.0.len()).then_some(n)
    }
    fn ap_trang(&mut self) -> Option<ApTrang> {
        let (kieu, trang) = (self.u8()?, self.u32()?);
        Some(match kieu {
            0 => ApTrang::TatCa,
            1 => ApTrang::Le,
            2 => ApTrang::Chan,
            3 => ApTrang::MotTrang(trang),
            _ => return None,
        })
    }
    fn thao_tac(&mut self) -> Option<Vec<ThaoTac>> {
        let n = self.so_muc(CO_THAO_TAC)?;
        let mut ds = Vec::with_capacity(n);
        for _ in 0..n {
            let loai = match self.u8()? {
                0 => LoaiThaoTac::Xoay,
                1 => LoaiThaoTac::Nghieng,
                _ => return None,
            };
            let ap_trang = self.ap_trang()?;
            let t = ThaoTac { loai, ap_trang, gia_tri: i16::from_le_bytes(self.lay()?) };
            t.hop_le().then_some(())?;
            ds.push(t);
        }
        Some(ds)
    }
    fn het(&self) -> Option<()> {
        self.0.is_empty().then_some(())
    }
}

fn ma_vi_tri(v: ViTri) -> u8 {
    match v {
        ViTri::GocTrenTrai => 0,
        ViTri::GocTrenPhai => 1,
        ViTri::GocDuoiTrai => 2,
        ViTri::GocDuoiPhai => 3,
        ViTri::CanhTrai => 4,
        ViTri::CanhPhai => 5,
        ViTri::CanhTren => 6,
        ViTri::CanhDuoi => 7,
        ViTri::Tay => 8,
    }
}

fn vi_tri_tu_ma(m: u8) -> Option<ViTri> {
    Some(match m {
        0 => ViTri::GocTrenTrai,
        1 => ViTri::GocTrenPhai,
        2 => ViTri::GocDuoiTrai,
        3 => ViTri::GocDuoiPhai,
        4 => ViTri::CanhTrai,
        5 => ViTri::CanhPhai,
        6 => ViTri::CanhTren,
        7 => ViTri::CanhDuoi,
        8 => ViTri::Tay,
        _ => return None,
    })
}

/// Vùng hợp lệ: toạ độ tỉ lệ trong trang, kích thước dương; kích thước điểm ảnh ≤ 10.000 (ở 120 dpi).
/// Dải cắt phải ở mép (`Canh*`); khung giữ phải là vùng vẽ (`Tay`) có cạnh không nhỏ hơn mức tối thiểu.
pub fn hop_le(v: &Vung) -> bool {
    // Khung giữ có 3 kiểu số liệu (tỉ lệ trang / khổ giấy mm / lề mm) nên tự kiểm; không dùng kích thước điểm ảnh
    if v.loai == LoaiVung::Giu {
        return v.rong_px == 0 && v.cao_px == 0 && KhungGiu::tu_vung(v).is_some_and(|k| k.hop_le());
    }
    let dung_vi_tri = match v.loai {
        LoaiVung::Cat => matches!(v.vi_tri, ViTri::CanhTrai | ViTri::CanhPhai | ViTri::CanhTren | ViTri::CanhDuoi),
        _ => true,
    };
    let ti_le = |x: f64| x.is_finite() && (0.0..=1.0).contains(&x);
    let tran = 1.0 + 1e-6;
    dung_vi_tri && ti_le(v.x) && ti_le(v.y) && ti_le(v.rong) && ti_le(v.cao) && v.x + v.rong <= tran && v.y + v.cao <= tran && (v.rong > 0.0 || v.rong_px > 0) && (v.cao > 0.0 || v.cao_px > 0) && v.rong_px <= 10_000 && v.cao_px <= 10_000
}

impl VungFile {
    pub fn ma_hoa(&self) -> Vec<u8> {
        let mut g = Ghi::moi(PHIEN_BAN_CU, self.luc);
        g.vung(&vung_xoa(&self.vung));
        g.0
    }
    /// Ngược `ma_hoa`: chỉ vùng xoá / bảo vệ (phần cắt + thao tác ở bản ghi `THAO_TAC_FILE`).
    pub fn giai_ma(b: &[u8]) -> Option<Self> {
        let mut d = Doc(b, 0);
        let luc = d.dau()?;
        let vung = d.vung()?;
        d.het()?;
        Some(VungFile { luc, vung, thao_tac: Vec::new(), net: Vec::new() })
    }
}

/// Byte cờ tuỳ chọn: bit 0 nét đen, 1 đỏ / xanh, 2 nền trắng, 3 nén đen trắng, 4 nhận diện layout, 5 tự chỉnh nghiêng.
fn co_tuy_chon(tc: &TuyChon, xuat: &CauHinhXuat) -> u8 {
    tc.bao_ve_net_den as u8 | (tc.bao_ve_do_xanh as u8) << 1 | (tc.nen_trang as u8) << 2 | (xuat.nen_den_trang as u8) << 3 | (tc.nhan_dien as u8) << 4 | (tc.tu_nghieng as u8) << 5
}

/// Phần chung hoặc riêng của vùng cắt + thao tác xoay / nghiêng (nội dung của `THAO_TAC_THU_MUC` / `THAO_TAC_FILE`).
#[derive(Clone, Debug, PartialEq, Default)]
pub struct DuLieuThaoTac {
    pub luc: u64,
    /// Chỉ vùng cắt (`Cat` / `Giu`).
    pub vung: Vec<Vung>,
    pub thao_tac: Vec<ThaoTac>,
}

impl DuLieuThaoTac {
    /// Lấy phần cắt của `vung` (bỏ vùng xoá) và `thao_tac`.
    pub fn tu(luc: u64, vung: &[Vung], thao_tac: &[ThaoTac]) -> Self {
        DuLieuThaoTac { luc, vung: vung_cat(vung), thao_tac: thao_tac.to_vec() }
    }
    pub fn rong(&self) -> bool {
        self.vung.is_empty() && self.thao_tac.is_empty()
    }
    pub fn ma_hoa(&self) -> Vec<u8> {
        let mut g = Ghi::moi(PHIEN_BAN, self.luc);
        g.vung(&self.vung);
        g.thao_tac(&self.thao_tac);
        g.0
    }
    /// `rieng`: bản ghi của PDF (chỉ Trang chọn) hay của thư mục (chỉ Mọi / Lẻ / Chẵn); sai phạm vi → `None`.
    pub fn giai_ma(b: &[u8], rieng: bool) -> Option<Self> {
        let mut d = Doc(b, 0);
        let luc = d.dau()?;
        let vung = d.vung()?;
        let thao_tac = d.thao_tac()?;
        d.het()?;
        let dung_pham_vi = |ap: ApTrang| matches!(ap, ApTrang::MotTrang(_)) == rieng;
        (vung.iter().all(|v| v.loai.la_cat() && dung_pham_vi(v.ap_trang)) && thao_tac.iter().all(|t| dung_pham_vi(t.ap_trang))).then_some(())?;
        Some(DuLieuThaoTac { luc, vung, thao_tac })
    }
}

impl ThuMuc {
    /// Vùng xoá + tuỳ chọn + cách ghi trang (bố cục bản 2.5.x; không có vùng cắt, thao tác, nơi ghi `ghi`).
    pub fn ma_hoa(&self) -> Vec<u8> {
        let mut g = Ghi::moi(PHIEN_BAN_CU, self.luc);
        g.vung(&vung_xoa(&self.vung));
        g.u8(co_tuy_chon(&self.tuy_chon, &self.xuat));
        g.u16(self.xuat.dpi);
        g.u8(self.xuat.chat_luong);
        g.0
    }
    /// Ngược `ma_hoa`; `ghi` = mặc định, không có vùng cắt / thao tác.
    pub fn giai_ma(b: &[u8]) -> Option<Self> {
        let mut d = Doc(b, 0);
        let luc = d.dau()?;
        let vung = d.vung()?;
        let co = d.u8()?;
        let dpi = d.u16()?;
        let chat_luong = d.u8()?;
        d.het()?;
        (dpi <= 600 && (1..=100).contains(&chat_luong)).then_some(())?;
        Some(ThuMuc {
            luc,
            vung,
            thao_tac: Vec::new(),
            net: Vec::new(),
            tuy_chon: TuyChon { bao_ve_net_den: co & 1 != 0, bao_ve_do_xanh: co & 2 != 0, nen_trang: co & 4 != 0, nhan_dien: co & 16 != 0, tu_nghieng: co & 32 != 0 },
            xuat: CauHinhXuat { dpi, chat_luong, nen_den_trang: co & 8 != 0 },
            ghi: CauHinhGhi::default(),
        })
    }
}

impl NhatKy {
    pub fn ma_hoa(&self) -> Vec<u8> {
        let mut g = Ghi::moi(PHIEN_BAN_CU, self.luc);
        g.u64(self.ket_qua.0);
        g.u64(self.ket_qua.1);
        g.u64(self.ma_cau_hinh);
        g.u32(self.so_trang);
        g.u16(self.dpi);
        g.u8(self.ai as u8);
        g.u32(self.trang.len() as u32);
        for &(a, b) in &self.trang {
            g.u32(a);
            g.u32(b);
        }
        g.0
    }
    pub fn giai_ma(b: &[u8]) -> Option<Self> {
        let mut d = Doc(b, 0);
        let luc = d.dau()?;
        let ket_qua = (d.u64()?, d.u64()?);
        let (ma_cau_hinh, so_trang, dpi, ai) = (d.u64()?, d.u32()?, d.u16()?, d.u8()? != 0);
        let n = d.u32()? as usize;
        // Số dải phải khớp số byte còn lại (không cấp bộ nhớ theo số khai trong dữ liệu lạ)
        (n <= so_trang as usize && n * 8 == d.0.len()).then_some(())?;
        let mut trang = Vec::with_capacity(n);
        for _ in 0..n {
            let (a, b) = (d.u32()?, d.u32()?);
            (a <= b && b < so_trang).then_some(())?;
            trang.push((a, b));
        }
        d.het()?;
        Some(NhatKy { luc, ket_qua, ma_cau_hinh, so_trang, dpi, ai, trang })
    }
}

/// Mốc sửa của 1 nội dung bản ghi Xóa ghim bất kỳ (gộp giữa máy, dọn dữ liệu cũ).
pub fn luc_cua(nd: &[u8]) -> Option<u64> {
    Doc(nd, 0).dau()
}

/// Mã cấu hình: băm vùng + thao tác áp dụng cho file + tuỳ chọn xử lý + cách ghi trang (không gồm nơi ghi).
/// `vung` gồm cả vùng xoá và vùng cắt. Tiền tố cố định (phiên bản 2); không có vùng cắt / thao tác / tự chỉnh nghiêng /
/// nhận diện layout thì ra đúng mã bản 2.5.x (kết quả cũ vẫn "đúng cấu hình"), phần mới chỉ nối thêm khi có.
pub fn ma_cau_hinh(vung: &[Vung], thao_tac: &[ThaoTac], tc: &TuyChon, xuat: &CauHinhXuat) -> u64 {
    let mut g = Ghi::moi(PHIEN_BAN_CU, 0);
    g.vung(&vung_xoa(vung));
    g.u8(co_tuy_chon(tc, xuat));
    g.u16(xuat.dpi);
    g.u8(xuat.chat_luong);
    let cat = vung_cat(vung);
    if !cat.is_empty() || !thao_tac.is_empty() {
        g.vung(&cat);
        g.thao_tac(thao_tac);
    }
    g.0.iter().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ *b as u64).wrapping_mul(0x0100_0000_01b3))
}

/// Khoá bản ghi vùng chung của thư mục nguồn.
pub fn khoa_thu_muc(thu_muc: &std::path::Path) -> Id {
    (crate::chung::kho::khoa_duong_dan(thu_muc), 0)
}

/// Vùng + thao tác chung + tuỳ chọn + nơi ghi của thư mục (nơi ghi / phần cắt chưa có hoặc hỏng → mặc định / rỗng).
pub fn doc_thu_muc(k: &mut Kho, thu_muc: &std::path::Path) -> Option<ThuMuc> {
    let khoa = khoa_thu_muc(thu_muc);
    let mut tm = ThuMuc::giai_ma(&k.khac(VUNG_THU_MUC, khoa)?)?;
    tm.ghi = k.khac(GHI_THU_MUC, khoa).and_then(|b| CauHinhGhi::giai_ma(&b)).unwrap_or_default();
    if let Some(tt) = k.khac(THAO_TAC_THU_MUC, khoa).and_then(|b| DuLieuThaoTac::giai_ma(&b, false)) {
        tm.vung.extend(tt.vung);
        tm.thao_tac = tt.thao_tac;
    }
    tm.net = k.khac(NET_BUT_THU_MUC, khoa).and_then(|b| giai_ma_net(&b, false)).map(|(_, n)| n).unwrap_or_default();
    Some(tm)
}

/// Bản ghi nét bút: phiên bản + mốc sửa + danh sách nét (`net_but::ma_hoa`).
fn ma_hoa_net(luc: u64, net: &[NetBut]) -> Vec<u8> {
    let mut g = Ghi::moi(PHIEN_BAN, luc);
    super::net_but::ma_hoa(net, &mut g.0);
    g.0
}

/// Ngược `ma_hoa_net`; `rieng`: bản ghi của PDF (chỉ Trang chọn) hay của thư mục (chỉ Mọi / Lẻ / Chẵn); sai → `None`.
fn giai_ma_net(b: &[u8], rieng: bool) -> Option<(u64, Vec<NetBut>)> {
    let mut d = Doc(b, 0);
    let luc = d.dau()?;
    let (net, n) = super::net_but::giai_ma(d.0)?;
    (n == d.0.len() && net.iter().all(|x| matches!(x.ap_trang, ApTrang::MotTrang(_)) == rieng)).then_some((luc, net))
}

fn ghi_net(k: &mut Kho, loai: u8, khoa: Id, luc: u64, net: &[NetBut]) {
    k.ghi_khac(loai, khoa, &if net.is_empty() { Vec::new() } else { ma_hoa_net(luc, net) });
}

/// Ghi các bản ghi của thư mục; nơi ghi mặc định → bỏ bản ghi `GHI_THU_MUC`, không có vùng cắt / thao tác → bỏ
/// bản ghi `THAO_TAC_THU_MUC`.
pub fn ghi_thu_muc(k: &mut Kho, thu_muc: &std::path::Path, tm: &ThuMuc) {
    let khoa = khoa_thu_muc(thu_muc);
    k.ghi_khac(VUNG_THU_MUC, khoa, &tm.ma_hoa());
    k.ghi_khac(GHI_THU_MUC, khoa, &if tm.ghi == CauHinhGhi::default() { Vec::new() } else { tm.ghi.ma_hoa(tm.luc) });
    ghi_thao_tac(k, THAO_TAC_THU_MUC, khoa, &DuLieuThaoTac::tu(tm.luc, &tm.vung, &tm.thao_tac));
    ghi_net(k, NET_BUT_THU_MUC, khoa, tm.luc, &tm.net);
}

fn ghi_thao_tac(k: &mut Kho, loai: u8, khoa: Id, tt: &DuLieuThaoTac) {
    k.ghi_khac(loai, khoa, &if tt.rong() { Vec::new() } else { tt.ma_hoa() });
}

/// Vùng + thao tác riêng của PDF; không có bản ghi nào (hoặc đều hỏng) → `None`.
pub fn doc_vung_file(k: &mut Kho, id: Id) -> Option<VungFile> {
    let xoa = k.khac(VUNG_FILE, id).and_then(|b| VungFile::giai_ma(&b));
    let cat = k.khac(THAO_TAC_FILE, id).and_then(|b| DuLieuThaoTac::giai_ma(&b, true));
    let net = k.khac(NET_BUT_FILE, id).and_then(|b| giai_ma_net(&b, true));
    if xoa.is_none() && cat.is_none() && net.is_none() {
        return None;
    }
    let mut vf = xoa.unwrap_or_default();
    if let Some(tt) = cat {
        vf.luc = vf.luc.max(tt.luc);
        vf.vung.extend(tt.vung);
        vf.thao_tac = tt.thao_tac;
    }
    if let Some((luc, net)) = net {
        vf.luc = vf.luc.max(luc);
        vf.net = net;
    }
    Some(vf)
}

/// Ghi vùng + thao tác riêng của PDF; phần nào không còn gì → bỏ bản ghi của phần đó.
pub fn ghi_vung_file(k: &mut Kho, id: Id, vf: &VungFile) {
    k.ghi_khac(VUNG_FILE, id, &if vung_xoa(&vf.vung).is_empty() { Vec::new() } else { vf.ma_hoa() });
    ghi_thao_tac(k, THAO_TAC_FILE, id, &DuLieuThaoTac::tu(vf.luc, &vf.vung, &vf.thao_tac));
    ghi_net(k, NET_BUT_FILE, id, vf.luc, &vf.net);
}

/// Đổi vùng xoá riêng của file kiểu cũ (áp Mọi / Lẻ / Chẵn trang) thành vùng Trang chọn: mỗi vùng thành các vùng
/// `MotTrang(t)` cho đúng những trang áp dụng của file `so_trang` trang, giữ thứ tự. Kết quả xoá không đổi (vùng nào
/// áp trang nào vẫn y nguyên). `true` khi có đổi; `so_trang` = 0 thì không đổi gì.
pub fn chuyen_vung_rieng_cu(vf: &mut VungFile, so_trang: u32) -> bool {
    let can_doi = |v: &Vung| !v.loai.la_cat() && !matches!(v.ap_trang, ApTrang::MotTrang(_));
    if so_trang == 0 || !vf.vung.iter().any(can_doi) {
        return false;
    }
    let cu = std::mem::take(&mut vf.vung);
    for v in cu {
        if can_doi(&v) {
            vf.vung.extend((0..so_trang).filter(|&t| v.ap_trang.ap_dung(t)).map(|t| Vung { ap_trang: ApTrang::MotTrang(t), ..v.clone() }));
        } else {
            vf.vung.push(v);
        }
    }
    true
}

/// `chuyen_vung_rieng_cu` cho PDF `id_file` trong kho, ghi lại bản ghi. Nhật ký của nguồn `id_nguon` đang "đúng cấu
/// hình" theo mã cũ (vùng chung của `chung` + vùng riêng cũ) thì ghi mã mới — kết quả thật không đổi nên vẫn đúng.
/// `true` khi đã đổi.
pub fn chuyen_vung_rieng_file(k: &mut Kho, id_file: Id, id_nguon: Id, so_trang: u32, chung: &ThuMuc, luc: u64) -> bool {
    let Some(mut vf) = doc_vung_file(k, id_file) else { return false };
    // Mã tính đúng như lúc chạy (`VungChay`): gồm cả trang gán Trắng đã duyệt của file
    let bo: Vec<u32> = doc_duyet(k, id_file).map(|d| d.trang.iter().filter(|(_, t)| t.nhan == Some(NhanDuyet::Trang)).map(|(&p, _)| p).collect()).unwrap_or_default();
    let ma = |vf: &VungFile| super::xuat::VungChay { chung: &chung.vung, rieng: &vf.vung, tt_chung: &chung.thao_tac, tt_rieng: &vf.thao_tac, trang_trang: &bo, net_chung: &chung.net, net_rieng: &vf.net, ..Default::default() }.ma_cau_hinh(&chung.tuy_chon, &chung.xuat);
    let ma_cu = ma(&vf);
    if !chuyen_vung_rieng_cu(&mut vf, so_trang) {
        return false;
    }
    vf.luc = luc;
    ghi_vung_file(k, id_file, &vf);
    if let Some(nk) = doc_nhat_ky(k, id_nguon).filter(|nk| nk.ma_cau_hinh == ma_cu) {
        ghi_nhat_ky(k, id_nguon, &NhatKy { ma_cau_hinh: ma(&vf), ..nk });
    }
    true
}

pub fn doc_nhat_ky(k: &mut Kho, id_nguon: Id) -> Option<NhatKy> {
    NhatKy::giai_ma(&k.khac(NHAT_KY, id_nguon)?)
}

pub fn ghi_nhat_ky(k: &mut Kho, id_nguon: Id, nk: &NhatKy) {
    k.ghi_khac(NHAT_KY, id_nguon, &nk.ma_hoa());
}

/// Bảng id file kết quả → id nguồn theo nhật ký (dựng 1 lần cho cả lượt chạy — để không ghi đè kết quả của nguồn
/// khác cùng tên). Trong 1 lượt các file đích khác nhau nên không cần cập nhật giữa chừng.
pub fn nguon_theo_ket_qua(k: &mut Kho) -> std::collections::HashMap<Id, Id> {
    k.khoa_khac(NHAT_KY).into_iter().filter_map(|id| Some((doc_nhat_ky(k, id)?.ket_qua, id))).collect()
}

/// Kho Xóa ghim của app, mở 1 lần. Mở chỉ đọc khi biết chắc nơi khác đang giữ khoá "app đang chạy"; ổ không khoá
/// được (khoá không xác định) thì vẫn ghi như kho Tách. Không mở được → kho chỉ trong bộ nhớ.
pub fn chung() -> &'static std::sync::Mutex<Kho> {
    static KHO: std::sync::OnceLock<std::sync::Mutex<Kho>> = std::sync::OnceLock::new();
    KHO.get_or_init(|| {
        let f = crate::chung::du_lieu_an::goc_du_lieu().join("kho_xoa_ghim.bin");
        let kho = if crate::chung::kho::giu_khoa_that() == Some(false) { Kho::mo_chi_doc(&f) } else { Kho::mo(&f) };
        std::sync::Mutex::new(kho.unwrap_or_else(|_| Kho::bo_nho()))
    })
}

pub fn kho() -> std::sync::MutexGuard<'static, Kho> {
    chung().lock().unwrap_or_else(|e| e.into_inner())
}

/// Nhãn người dùng gán cho 1 trang khi duyệt Nghi trắng.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NhanDuyet {
    /// Trang trắng: bỏ khi xuất.
    Trang,
    /// Trang có nội dung: giữ.
    NoiDung,
}

/// Trạng thái duyệt của 1 trang: nhãn (nếu đã gán) và đã xác nhận hướng xoay hay chưa.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct DuyetTrang {
    pub nhan: Option<NhanDuyet>,
    pub xac_nhan_xoay: bool,
}

/// Cỡ 1 mục `DUYET_FILE` khi ghi (byte): trang 4 + nhãn 1 + xác nhận xoay 1.
const CO_MUC_DUYET: usize = 6;
/// Cỡ 1 mục `NGHIENG` khi ghi (byte): trang 4 + góc 2.
const CO_MUC_NGHIENG: usize = 6;

/// Duyệt của 1 PDF (nội dung của `DUYET_FILE`): chỉ giữ trang có gì đó khác mặc định; trang đánh số từ 0.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct DuyetFile {
    pub luc: u64,
    pub trang: std::collections::BTreeMap<u32, DuyetTrang>,
}

impl DuyetFile {
    #[cfg(test)]
    pub fn rong(&self) -> bool {
        self.trang.is_empty()
    }
    pub fn ma_hoa(&self) -> Vec<u8> {
        let mut g = Ghi::moi(PHIEN_BAN, self.luc);
        let co_gi: Vec<_> = self.trang.iter().filter(|(_, d)| **d != DuyetTrang::default()).collect();
        g.u32(co_gi.len() as u32);
        for (t, d) in co_gi {
            g.u32(*t);
            g.u8(match d.nhan {
                None => 0,
                Some(NhanDuyet::Trang) => 1,
                Some(NhanDuyet::NoiDung) => 2,
            });
            g.u8(d.xac_nhan_xoay as u8);
        }
        g.0
    }
    /// Mục lạ, trang trùng hoặc mục không mang thông tin → `None` (cả bản ghi bị bỏ).
    pub fn giai_ma(b: &[u8]) -> Option<Self> {
        let mut d = Doc(b, 0);
        let luc = d.dau()?;
        let n = d.so_muc(CO_MUC_DUYET)?;
        let mut trang = std::collections::BTreeMap::new();
        for _ in 0..n {
            let t = d.u32()?;
            let nhan = match d.u8()? {
                0 => None,
                1 => Some(NhanDuyet::Trang),
                2 => Some(NhanDuyet::NoiDung),
                _ => return None,
            };
            let xac_nhan_xoay = match d.u8()? {
                0 => false,
                1 => true,
                _ => return None,
            };
            let muc = DuyetTrang { nhan, xac_nhan_xoay };
            (muc != DuyetTrang::default() && trang.insert(t, muc).is_none()).then_some(())?;
        }
        d.het()?;
        Some(DuyetFile { luc, trang })
    }
}

/// Góc nghiêng đã đo (nội dung của `NGHIENG`): trang đánh số từ 0 → đơn vị 0,1° (dương = theo kim đồng hồ).
/// Có cả trang đo ra 0 — để biết trang đã đo, khỏi vẽ lại.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct DoNghieng {
    pub luc: u64,
    pub trang: std::collections::BTreeMap<u32, i16>,
}

impl DoNghieng {
    pub fn ma_hoa(&self) -> Vec<u8> {
        let mut g = Ghi::moi(PHIEN_BAN, self.luc);
        g.u32(self.trang.len() as u32);
        for (t, n) in &self.trang {
            g.u32(*t);
            g.0.extend(n.to_le_bytes());
        }
        g.0
    }
    pub fn giai_ma(b: &[u8]) -> Option<Self> {
        let mut d = Doc(b, 0);
        let luc = d.dau()?;
        let n = d.so_muc(CO_MUC_NGHIENG)?;
        let mut trang = std::collections::BTreeMap::new();
        for _ in 0..n {
            let t = d.u32()?;
            let g = i16::from_le_bytes(d.lay()?);
            ((-NGHIENG_TOI_DA..=NGHIENG_TOI_DA).contains(&g) && trang.insert(t, g).is_none()).then_some(())?;
        }
        d.het()?;
        Some(DoNghieng { luc, trang })
    }
}

/// Khoá giả của file trong định dạng cache phân tích: bản ghi `QUET` tra theo id nên đường dẫn / thời điểm sửa để trống.
fn khoa_quet(id: Id) -> crate::chung::pdf::cache_trang::KhoaFile {
    crate::chung::pdf::cache_trang::KhoaFile { duong_dan: String::new(), kich_thuoc: id.1, sua_luc: 0, van_tay: id.0 }
}

/// Kết quả Scan hướng đã lưu của PDF (mỗi phần tử = 1 trang, `ket_qua = None` = trang chưa quét).
pub fn doc_quet(k: &mut Kho, id: Id) -> Option<Vec<crate::chung::pdf::cache_trang::TrangCache>> {
    crate::chung::pdf::cache_trang::giai_ma(&k.khac(QUET, id)?).map(|(_, t)| t)
}

/// Ghi kết quả Scan hướng của PDF; danh sách rỗng = bỏ bản ghi. Gom, ghi xuống đĩa khi `day`.
pub fn ghi_quet(k: &mut Kho, id: Id, trang: &[crate::chung::pdf::cache_trang::TrangCache]) {
    k.ghi_khac(QUET, id, &if trang.is_empty() { Vec::new() } else { crate::chung::pdf::cache_trang::ma_hoa(&khoa_quet(id), trang) });
}

pub fn doc_nghieng(k: &mut Kho, id: Id) -> Option<DoNghieng> {
    DoNghieng::giai_ma(&k.khac(NGHIENG, id)?)
}

pub fn ghi_nghieng(k: &mut Kho, id: Id, dn: &DoNghieng) {
    k.ghi_khac(NGHIENG, id, &if dn.trang.is_empty() { Vec::new() } else { dn.ma_hoa() });
}

pub fn doc_duyet(k: &mut Kho, id: Id) -> Option<DuyetFile> {
    DuyetFile::giai_ma(&k.khac(DUYET_FILE, id)?)
}

/// Ghi duyệt của PDF; không còn trang nào có nhãn / xác nhận → bỏ bản ghi.
pub fn ghi_duyet(k: &mut Kho, id: Id, d: &DuyetFile) {
    let co_gi = d.trang.values().any(|t| *t != DuyetTrang::default());
    k.ghi_khac(DUYET_FILE, id, &if co_gi { d.ma_hoa() } else { Vec::new() });
}

/// Bỏ hết nhãn và xác nhận xoay của PDF nhưng **giữ bản ghi** (rỗng, mốc `luc`): nhập gói phiên cũ gộp theo mốc nên
/// bản ghi bị xoá sẽ để gói cũ hồi sinh nhãn đã bỏ.
pub fn ghi_duyet_rong(k: &mut Kho, id: Id, luc: u64) {
    k.ghi_khac(DUYET_FILE, id, &DuyetFile { luc, trang: Default::default() }.ma_hoa());
}

/// Dọn dữ liệu Xóa ghim cũ: giữ vùng / nhật ký của PDF còn sống (`con_song` — lấy từ kho Tách **trước** khi dọn kho Tách)
/// và vùng thư mục sửa từ `truoc` (ms) trở đi.
pub fn don(k: &mut Kho, con_song: &std::collections::HashSet<Id>, truoc: u64) -> std::io::Result<usize> {
    k.don_khac(|loai, id, nd| match loai {
        VUNG_THU_MUC | GHI_THU_MUC | THAO_TAC_THU_MUC | NET_BUT_THU_MUC => luc_cua(nd).is_some_and(|l| l >= truoc),
        VUNG_FILE | NHAT_KY | THAO_TAC_FILE | QUET | NGHIENG | DUYET_FILE | NET_BUT_FILE => con_song.contains(&id),
        _ => true,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vung_mau() -> Vec<Vung> {
        vec![
            Vung { vi_tri: ViTri::GocTrenTrai, loai: LoaiVung::Xoa, ap_trang: ApTrang::TatCa, x: 0.0, y: 0.0, rong: 0.12, cao: 0.12, rong_px: 130, cao_px: 130, muc: 56 },
            Vung { vi_tri: ViTri::Tay, loai: LoaiVung::VoDoi, ap_trang: ApTrang::MotTrang(4), x: 0.1, y: 0.2, rong: 0.3, cao: 0.4, rong_px: 0, cao_px: 0, muc: 48 },
            Vung { vi_tri: ViTri::Tay, loai: LoaiVung::BaoVe, ap_trang: ApTrang::Chan, x: 0.5, y: 0.5, rong: 0.5, cao: 0.5, rong_px: 0, cao_px: 0, muc: 52 },
        ]
    }

    #[test]
    fn ma_hoa_giai_ma_ca_ba_loai() {
        let tm = ThuMuc { luc: 9, vung: vung_mau(), thao_tac: vec![], net: vec![], tuy_chon: TuyChon { bao_ve_net_den: false, bao_ve_do_xanh: true, nen_trang: true, nhan_dien: true, tu_nghieng: false }, xuat: CauHinhXuat { dpi: 300, chat_luong: 80, nen_den_trang: true }, ghi: CauHinhGhi::default() };
        assert_eq!(ThuMuc::giai_ma(&tm.ma_hoa()), Some(tm.clone()));
        let vf = VungFile { luc: 5, vung: vung_mau(), ..Default::default() };
        assert_eq!(VungFile::giai_ma(&vf.ma_hoa()), Some(vf));
        let nk = NhatKy { luc: 7, ket_qua: (1, 2), ma_cau_hinh: 3, so_trang: 10, dpi: 300, ai: false, trang: thanh_dai(&[0, 1, 2, 5, 7, 8]) };
        assert_eq!(nk.trang, vec![(0, 2), (5, 5), (7, 8)]);
        assert_eq!(NhatKy::giai_ma(&nk.ma_hoa()), Some(nk.clone()));
        assert_eq!(luc_cua(&nk.ma_hoa()), Some(7));
    }

    #[test]
    fn du_lieu_sai_hoac_ngoai_gioi_han_bi_bo() {
        let vf = VungFile { luc: 1, vung: vung_mau(), ..Default::default() };
        let b = vf.ma_hoa();
        assert!(VungFile::giai_ma(&b[..b.len() - 1]).is_none(), "cụt");
        let mut thua = b.clone();
        thua.push(0);
        assert!(VungFile::giai_ma(&thua).is_none(), "thừa");
        let mut phien_ban_la = b.clone();
        phien_ban_la[0] = 9;
        assert!(VungFile::giai_ma(&phien_ban_la).is_none());
        // Toạ độ ra ngoài trang / NaN / x1 ≥ x2
        for sai in [Vung { x: 0.9, rong: 0.2, ..vung_mau()[1].clone() }, Vung { y: f64::NAN, ..vung_mau()[1].clone() }, Vung { rong: 0.0, ..vung_mau()[1].clone() }] {
            assert!(VungFile::giai_ma(&VungFile { luc: 1, vung: vec![sai], ..Default::default() }.ma_hoa()).is_none());
        }
                let nk = NhatKy { luc: 1, ket_qua: (1, 1), ma_cau_hinh: 0, so_trang: 3, dpi: 0, ai: false, trang: vec![(2, 3)] };
        assert!(NhatKy::giai_ma(&nk.ma_hoa()).is_none(), "trang vượt số trang");
        // Số dải khai rất lớn (gói lạ) → bỏ, không cấp bộ nhớ theo số khai
        let mut b = NhatKy { luc: 1, ket_qua: (1, 1), ma_cau_hinh: 0, so_trang: u32::MAX, dpi: 0, ai: false, trang: vec![] }.ma_hoa();
        let n = b.len();
        b[n - 4..].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(NhatKy::giai_ma(&b).is_none());
        let tm = ThuMuc { xuat: CauHinhXuat { chat_luong: 0, ..Default::default() }, ..Default::default() };
        assert!(ThuMuc::giai_ma(&tm.ma_hoa()).is_none());
    }

    #[test]
    fn kho_ghi_doc_tim_nguon_cua_ket_qua_va_don() {
        let d = std::env::temp_dir().join(format!("dema4_kho_xg_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let mut k = Kho::mo(&d.join("kho_xoa_ghim.bin")).unwrap();
        let thu_muc = d.join("nguon");
        ghi_thu_muc(&mut k, &thu_muc, &ThuMuc { luc: 100, vung: vung_mau(), ..Default::default() });
        ghi_vung_file(&mut k, (1, 1), &VungFile { luc: 1, vung: vung_mau(), ..Default::default() });
        ghi_vung_file(&mut k, (2, 2), &VungFile { luc: 1, vung: vung_mau(), ..Default::default() });
        ghi_vung_file(&mut k, (2, 2), &VungFile { luc: 2, ..Default::default() });
        let nk = NhatKy { luc: 3, ket_qua: (9, 9), ma_cau_hinh: 0, so_trang: 1, dpi: 0, ai: false, trang: vec![] };
        ghi_nhat_ky(&mut k, (1, 1), &nk);
        k.day().unwrap();
        assert_eq!(doc_thu_muc(&mut k, &thu_muc).unwrap().vung.len(), 3);
        assert!(doc_vung_file(&mut k, (2, 2)).is_none(), "hết vùng = bỏ bản ghi");
        assert_eq!(nguon_theo_ket_qua(&mut k), [((9, 9), (1, 1))].into_iter().collect());
        // (1, 1) không còn sống; thư mục sửa trước mốc dọn
        assert_eq!(don(&mut k, &Default::default(), 50).unwrap(), 2, "bỏ vùng + nhật ký của PDF không còn");
        assert!(doc_thu_muc(&mut k, &thu_muc).is_some());
        assert_eq!(don(&mut k, &Default::default(), 200).unwrap(), 1, "thư mục sửa trước mốc");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Bản 2.5.x: cờ tuỳ chọn 4 bit, đọc đòi hết byte; không có nơi ghi. Chép nguyên mã hoá / giải mã / mã cấu hình cũ.
    mod ban_cu {
        use super::super::*;

        pub fn ma_hoa(luc: u64, vung: &[Vung], tc: (bool, bool, bool), xuat: &CauHinhXuat) -> Vec<u8> {
            let mut g = Ghi::moi(PHIEN_BAN_CU, luc);
            g.vung(vung);
            g.u8(tc.0 as u8 | (tc.1 as u8) << 1 | (tc.2 as u8) << 2 | (xuat.nen_den_trang as u8) << 3);
            g.u16(xuat.dpi);
            g.u8(xuat.chat_luong);
            g.0
        }

        /// (luc, vùng, (nét đen, đỏ/xanh, nền trắng), cách ghi trang)
        pub fn giai_ma(b: &[u8]) -> Option<(u64, Vec<Vung>, (bool, bool, bool), CauHinhXuat)> {
            let mut d = Doc(b, 0);
            let luc = d.dau()?;
            let vung = d.vung()?;
            let co = d.u8()?;
            let dpi = d.u16()?;
            let chat_luong = d.u8()?;
            d.het()?;
            (dpi <= 600 && (1..=100).contains(&chat_luong)).then_some(())?;
            Some((luc, vung, (co & 1 != 0, co & 2 != 0, co & 4 != 0), CauHinhXuat { dpi, chat_luong, nen_den_trang: co & 8 != 0 }))
        }

        pub fn ma_cau_hinh(vung: &[Vung], tc: (bool, bool, bool), xuat: &CauHinhXuat) -> u64 {
            let mut g = Ghi::moi(PHIEN_BAN_CU, 0);
            g.vung(vung);
            g.u8(tc.0 as u8 | (tc.1 as u8) << 1 | (tc.2 as u8) << 2 | (xuat.nen_den_trang as u8) << 3);
            g.u16(xuat.dpi);
            g.u8(xuat.chat_luong);
            g.0.iter().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ *b as u64).wrapping_mul(0x0100_0000_01b3))
        }
    }

    #[test]
    fn thu_muc_doc_duoc_giua_ban_cu_va_moi() {
        let xuat = CauHinhXuat { dpi: 200, chat_luong: 70, nen_den_trang: true };
        // Dữ liệu bản cũ → bản mới: nhận diện tắt, nơi ghi mặc định
        let cu = ban_cu::ma_hoa(5, &vung_mau(), (true, false, true), &xuat);
        let tm = ThuMuc::giai_ma(&cu).unwrap();
        assert_eq!(tm, ThuMuc { luc: 5, vung: vung_mau(), thao_tac: vec![], net: vec![], tuy_chon: TuyChon { bao_ve_net_den: true, bao_ve_do_xanh: false, nen_trang: true, nhan_dien: false, tu_nghieng: false }, xuat, ghi: CauHinhGhi::default() });
        assert_eq!(tm.ma_hoa(), cu, "tắt nhận diện: ghi ra đúng byte bản cũ");
        // Dữ liệu bản mới (bật nhận diện, có nơi ghi) → bản cũ đọc được, giữ phần cũ
        let moi = ThuMuc { tuy_chon: TuyChon { nhan_dien: true, ..tm.tuy_chon }, ghi: CauHinhGhi { kieu: KieuGhi::CanhFile, thu_muc: Some("/ra/kết quả".into()), ghi_de: true }, ..tm.clone() };
        assert_eq!(ban_cu::giai_ma(&moi.ma_hoa()), Some((5, vung_mau(), (true, false, true), xuat)));
        // Mã cấu hình: tắt nhận diện = mã bản cũ (kết quả cũ vẫn đúng cấu hình); bật → khác
        assert_eq!(ma_cau_hinh(&vung_mau(), &[], &tm.tuy_chon, &xuat), ban_cu::ma_cau_hinh(&vung_mau(), (true, false, true), &xuat));
        assert_ne!(ma_cau_hinh(&vung_mau(), &[], &moi.tuy_chon, &xuat), ma_cau_hinh(&vung_mau(), &[], &tm.tuy_chon, &xuat));
    }

    #[test]
    fn noi_ghi_luu_ban_ghi_rieng_ban_cu_van_doc_vung_thu_muc() {
        let ghi = CauHinhGhi { kieu: KieuGhi::NhanBan, thu_muc: Some("/Ổ D/Kết quả".into()), ghi_de: false };
        assert_eq!(CauHinhGhi::giai_ma(&ghi.ma_hoa(3)), Some(ghi.clone()));
        assert_eq!(luc_cua(&ghi.ma_hoa(3)), Some(3));
        let b = ghi.ma_hoa(3);
        assert!(CauHinhGhi::giai_ma(&b[..b.len() - 1]).is_none(), "cụt");
        let mut sai = b.clone();
        sai[9] = 7;
        assert!(CauHinhGhi::giai_ma(&sai).is_none(), "kiểu lạ");
        let d = std::env::temp_dir().join(format!("dema4_kho_xg_ghi_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let f = d.join("kho_xoa_ghim.bin");
        let thu_muc = d.join("nguon");
        let tm = ThuMuc { luc: 100, vung: vung_mau(), ghi: ghi.clone(), ..Default::default() };
        {
            let mut k = Kho::mo(&f).unwrap();
            ghi_thu_muc(&mut k, &thu_muc, &tm);
            k.day().unwrap();
        }
        let mut k = Kho::mo(&f).unwrap();
        assert_eq!(doc_thu_muc(&mut k, &thu_muc), Some(tm.clone()));
        // Bản cũ chỉ đọc VUNG_THU_MUC: vẫn nguyên vùng
        assert_eq!(ban_cu::giai_ma(&k.khac(VUNG_THU_MUC, khoa_thu_muc(&thu_muc)).unwrap()).unwrap().1, vung_mau());
        // Về nơi ghi mặc định → bỏ bản ghi riêng
        ghi_thu_muc(&mut k, &thu_muc, &ThuMuc { ghi: CauHinhGhi::default(), ..tm.clone() });
        assert!(k.khac(GHI_THU_MUC, khoa_thu_muc(&thu_muc)).is_none());
        assert_eq!(doc_thu_muc(&mut k, &thu_muc).unwrap().ghi, CauHinhGhi::default());
        // Dọn: nơi ghi theo mốc sửa như vùng thư mục
        ghi_thu_muc(&mut k, &thu_muc, &tm);
        assert_eq!(don(&mut k, &Default::default(), 200).unwrap(), 2);
        let _ = std::fs::remove_dir_all(&d);
    }

    fn cat_chung() -> Vec<Vung> {
        use super::super::vung::co_san_cat;
        vec![co_san_cat(ViTri::CanhTrai), Vung { ap_trang: ApTrang::Le, ..co_san_cat(ViTri::CanhTren) }]
    }
    fn tt_chung() -> Vec<ThaoTac> {
        vec![ThaoTac { loai: LoaiThaoTac::Xoay, ap_trang: ApTrang::TatCa, gia_tri: 90 }, ThaoTac { loai: LoaiThaoTac::Nghieng, ap_trang: ApTrang::Chan, gia_tri: -37 }]
    }
    fn cat_rieng() -> Vec<Vung> {
        let giu = Vung { vi_tri: ViTri::Tay, loai: LoaiVung::Giu, ap_trang: ApTrang::MotTrang(2), x: 0.1, y: 0.2, rong: 0.5, cao: 0.6, rong_px: 0, cao_px: 0, muc: 0 };
        vec![giu, Vung { ap_trang: ApTrang::MotTrang(0), ..super::super::vung::co_san_cat(ViTri::CanhPhai) }]
    }
    fn tt_rieng() -> Vec<ThaoTac> {
        vec![ThaoTac { loai: LoaiThaoTac::Xoay, ap_trang: ApTrang::MotTrang(3), gia_tri: 270 }, ThaoTac { loai: LoaiThaoTac::Nghieng, ap_trang: ApTrang::MotTrang(3), gia_tri: 450 }]
    }
    fn tao_kho(ten: &str) -> (std::path::PathBuf, Kho) {
        let d = std::env::temp_dir().join(format!("dema4_kho_xg_{ten}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let k = Kho::mo(&d.join("kho_xoa_ghim.bin")).unwrap();
        (d, k)
    }

    #[test]
    fn ban_ghi_thao_tac_khu_hoi_chung_va_rieng() {
        let chung = DuLieuThaoTac { luc: 11, vung: cat_chung(), thao_tac: tt_chung() };
        assert_eq!(DuLieuThaoTac::giai_ma(&chung.ma_hoa(), false), Some(chung.clone()));
        assert_eq!(chung.ma_hoa()[0], 3, "loại bản ghi mới ghi phiên bản 3");
        let rieng = DuLieuThaoTac { luc: 12, vung: cat_rieng(), thao_tac: tt_rieng() };
        assert_eq!(DuLieuThaoTac::giai_ma(&rieng.ma_hoa(), true), Some(rieng.clone()));
        assert_eq!(luc_cua(&rieng.ma_hoa()), Some(12));
        // Sai phạm vi: bản ghi chung không nhận Trang chọn và ngược lại
        assert!(DuLieuThaoTac::giai_ma(&chung.ma_hoa(), true).is_none());
        assert!(DuLieuThaoTac::giai_ma(&rieng.ma_hoa(), false).is_none());
        assert!(DuLieuThaoTac::tu(1, &vung_mau(), &[]).rong(), "vùng xoá không vào bản ghi thao tác");
    }

    #[test]
    fn ban_ghi_thao_tac_sai_bi_bo() {
        let tot = DuLieuThaoTac { luc: 1, vung: cat_rieng(), thao_tac: tt_rieng() }.ma_hoa();
        assert!(DuLieuThaoTac::giai_ma(&tot[..tot.len() - 1], true).is_none(), "cụt");
        let mut thua = tot.clone();
        thua.push(0);
        assert!(DuLieuThaoTac::giai_ma(&thua, true).is_none(), "thừa");
        let sai = |tt: ThaoTac| DuLieuThaoTac { luc: 1, vung: vec![], thao_tac: vec![tt] }.ma_hoa();
        let nghieng = |g| ThaoTac { loai: LoaiThaoTac::Nghieng, ap_trang: ApTrang::MotTrang(0), gia_tri: g };
        assert!(DuLieuThaoTac::giai_ma(&sai(nghieng(451)), true).is_none(), "nghiêng quá 45°");
        assert!(DuLieuThaoTac::giai_ma(&sai(nghieng(-451)), true).is_none());
        assert!(DuLieuThaoTac::giai_ma(&sai(nghieng(-450)), true).is_some());
        assert!(DuLieuThaoTac::giai_ma(&sai(ThaoTac { loai: LoaiThaoTac::Xoay, ap_trang: ApTrang::MotTrang(0), gia_tri: 45 }), true).is_none(), "xoay không phải bội 90");
        // Dải cắt không ở mép, khung giữ quá nhỏ
        let canh_sai = Vung { vi_tri: ViTri::GocTrenTrai, ..cat_rieng()[1].clone() };
        assert!(DuLieuThaoTac::giai_ma(&DuLieuThaoTac { luc: 1, vung: vec![canh_sai], thao_tac: vec![] }.ma_hoa(), true).is_none());
        let be = Vung { rong: 0.01, ..cat_rieng()[0].clone() };
        assert!(DuLieuThaoTac::giai_ma(&DuLieuThaoTac { luc: 1, vung: vec![be], thao_tac: vec![] }.ma_hoa(), true).is_none());
        // Loại vùng cắt (mã 3 / 4) không hợp lệ ở phiên bản 2
        let mut b2 = tot.clone();
        b2[0] = 2;
        assert!(DuLieuThaoTac::giai_ma(&b2, true).is_none());
    }

    #[test]
    fn so_khai_bao_vuot_so_byte_con_lai_bi_bo_khong_cap_bo_nho() {
        // Phiên bản 2, mốc, khai u32::MAX vùng nhưng chỉ còn 10 byte
        let mut b = vec![2u8];
        b.extend(1u64.to_le_bytes());
        b.extend(u32::MAX.to_le_bytes());
        b.extend([0u8; 10]);
        assert!(VungFile::giai_ma(&b).is_none());
        assert!(ThuMuc::giai_ma(&b).is_none());
        // Số vùng khai × 48 vượt đúng 1 byte so với dữ liệu còn lại
        let mut vua = vec![2u8];
        vua.extend(1u64.to_le_bytes());
        vua.extend(2u32.to_le_bytes());
        vua.extend(vec![0u8; 2 * CO_VUNG - 1]);
        assert!(VungFile::giai_ma(&vua).is_none());
        // Danh sách thao tác khai u32::MAX mục
        let mut tt = vec![3u8];
        tt.extend(1u64.to_le_bytes());
        tt.extend(0u32.to_le_bytes());
        tt.extend(u32::MAX.to_le_bytes());
        tt.extend([0u8; 10]);
        assert!(DuLieuThaoTac::giai_ma(&tt, true).is_none());
        // Nhân tràn số học cũng bị bỏ
        let mut tran = vec![3u8];
        tran.extend(1u64.to_le_bytes());
        tran.extend(u32::MAX.to_le_bytes());
        assert!(DuLieuThaoTac::giai_ma(&tran, false).is_none());
    }

    #[test]
    fn khong_con_gioi_han_500_vung_800_vung_luu_doc_duoc() {
        use super::super::vung::co_san_cat;
        // Vùng xoá 501 (trước đây bị bỏ cả bản ghi) và 800 vùng cắt riêng (200 trang × 4 mép)
        let nhieu_xoa = VungFile { luc: 1, vung: vec![vung_mau()[0].clone(); 501], ..Default::default() };
        assert_eq!(VungFile::giai_ma(&nhieu_xoa.ma_hoa()), Some(nhieu_xoa));
        let mut cat = Vec::new();
        for t in 0..200 {
            for vi in [ViTri::CanhTrai, ViTri::CanhPhai, ViTri::CanhTren, ViTri::CanhDuoi] {
                cat.push(Vung { ap_trang: ApTrang::MotTrang(t), ..co_san_cat(vi) });
            }
        }
        let vf = VungFile { luc: 7, vung: [vung_mau(), cat].concat(), thao_tac: tt_rieng(), net: vec![] };
        let (d, mut k) = tao_kho("800");
        ghi_vung_file(&mut k, (3, 3), &vf);
        k.day().unwrap();
        drop(k);
        let mut k = Kho::mo(&d.join("kho_xoa_ghim.bin")).unwrap();
        assert_eq!(doc_vung_file(&mut k, (3, 3)), Some(vf));
        let tm = ThuMuc { luc: 8, vung: vec![vung_mau()[0].clone(); 2000], ..Default::default() };
        ghi_thu_muc(&mut k, std::path::Path::new("/nhieu"), &tm);
        assert_eq!(doc_thu_muc(&mut k, std::path::Path::new("/nhieu")), Some(tm));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn kho_luu_vung_cat_va_thao_tac_ban_cu_van_doc_vung_xoa() {
        let (d, mut k) = tao_kho("moi");
        let thu_muc = d.join("nguon");
        let xuat = CauHinhXuat::default();
        let tm = ThuMuc { luc: 20, vung: [vung_mau(), cat_chung()].concat(), thao_tac: tt_chung(), net: vec![], tuy_chon: TuyChon { tu_nghieng: true, ..Default::default() }, xuat, ghi: CauHinhGhi::default() };
        ghi_thu_muc(&mut k, &thu_muc, &tm);
        let vf = VungFile { luc: 21, vung: [vung_mau(), cat_rieng()].concat(), thao_tac: tt_rieng(), net: vec![] };
        ghi_vung_file(&mut k, (5, 5), &vf);
        assert_eq!(doc_thu_muc(&mut k, &thu_muc), Some(tm.clone()));
        assert_eq!(doc_vung_file(&mut k, (5, 5)), Some(vf.clone()));
        // Bản cũ chỉ đọc VUNG_*: vẫn đủ vùng xoá, không thấy vùng cắt; bản ghi VUNG_* ghi phiên bản 2
        let b = k.khac(VUNG_THU_MUC, khoa_thu_muc(&thu_muc)).unwrap();
        assert_eq!(b[0], 2);
        assert_eq!(ban_cu::giai_ma(&b).unwrap().1, vung_mau());
        let b = k.khac(VUNG_FILE, (5, 5)).unwrap();
        assert_eq!(b[0], 2);
        assert_eq!(VungFile::giai_ma(&b).unwrap().vung, vung_mau());
        assert_eq!(k.khac(THAO_TAC_THU_MUC, khoa_thu_muc(&thu_muc)).unwrap()[0], 3);
                // Bỏ hết vùng cắt + thao tác → bản ghi thao tác bị bỏ, phần cũ còn
        ghi_thu_muc(&mut k, &thu_muc, &ThuMuc { vung: vung_mau(), thao_tac: vec![], ..tm.clone() });
        assert!(k.khac(THAO_TAC_THU_MUC, khoa_thu_muc(&thu_muc)).is_none());
        ghi_vung_file(&mut k, (5, 5), &VungFile { luc: 22, vung: vung_mau(), thao_tac: vec![], net: vec![] });
        assert!(k.khac(THAO_TAC_FILE, (5, 5)).is_none());
        // Chỉ có thao tác (không có vùng xoá) → VUNG_FILE bỏ, vẫn đọc lại được
        let chi_xoay = VungFile { luc: 30, vung: vec![], thao_tac: tt_rieng(), net: vec![] };
        ghi_vung_file(&mut k, (6, 6), &chi_xoay);
        assert!(k.khac(VUNG_FILE, (6, 6)).is_none());
        assert_eq!(doc_vung_file(&mut k, (6, 6)), Some(chi_xoay));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn thu_muc_cu_mo_lai_khong_them_dai_cat_va_ma_khong_doi() {
        let (d, mut k) = tao_kho("cu");
        let thu_muc = d.join("nguon");
        let xuat = CauHinhXuat { dpi: 200, chat_luong: 70, nen_den_trang: false };
        let cu = ban_cu::ma_hoa(5, &vung_mau(), (true, false, false), &xuat);
        k.ghi_khac(VUNG_THU_MUC, khoa_thu_muc(&thu_muc), &cu);
        let tm = doc_thu_muc(&mut k, &thu_muc).unwrap();
        assert_eq!(tm.vung, vung_mau());
        assert!(tm.thao_tac.is_empty() && tm.vung.iter().all(|v| !v.loai.la_cat()), "không dải cắt nào tự sinh");
        assert_eq!(ma_cau_hinh(&tm.vung, &tm.thao_tac, &tm.tuy_chon, &tm.xuat), ban_cu::ma_cau_hinh(&vung_mau(), (true, false, false), &xuat));
        // Ghi lại không đổi byte và không tạo bản ghi thao tác
        ghi_thu_muc(&mut k, &thu_muc, &tm);
        assert_eq!(k.khac(VUNG_THU_MUC, khoa_thu_muc(&thu_muc)).unwrap(), cu);
        assert!(k.khac(THAO_TAC_THU_MUC, khoa_thu_muc(&thu_muc)).is_none());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn ma_cau_hinh_doi_khi_co_thao_tac_moi() {
        let xuat = CauHinhXuat::default();
        let tc = TuyChon::default();
        let goc = ma_cau_hinh(&vung_mau(), &[], &tc, &xuat);
        assert_eq!(goc, ban_cu::ma_cau_hinh(&vung_mau(), (true, false, false), &xuat));
        assert_ne!(ma_cau_hinh(&vung_mau(), &tt_chung(), &tc, &xuat), goc, "thêm xoay / nghiêng");
        assert_ne!(ma_cau_hinh(&[vung_mau(), cat_chung()].concat(), &[], &tc, &xuat), goc, "thêm vùng cắt");
        assert_ne!(ma_cau_hinh(&vung_mau(), &[], &TuyChon { tu_nghieng: true, ..tc }, &xuat), goc, "bật tự chỉnh nghiêng");
        let a = ma_cau_hinh(&vung_mau(), &tt_chung(), &tc, &xuat);
        let doi_goc = [ThaoTac { gia_tri: 180, ..tt_chung()[0] }, tt_chung()[1]];
        assert_ne!(ma_cau_hinh(&vung_mau(), &doi_goc, &tc, &xuat), a, "đổi góc xoay");
    }

    #[test]
    fn ban_1_van_doc_va_doi_sang_muc_xoa() {
        let mut g = Ghi::moi(1, 4);
        g.vung(&vung_mau().iter().map(|v| Vung { muc: 10, ..v.clone() }).collect::<Vec<_>>());
        let vf = VungFile::giai_ma(&g.0).unwrap();
        assert!(vf.vung.iter().all(|v| v.muc == super::super::vung::muc_tu_nguong(10)));
        assert_eq!(vf.vung.len(), 3);
    }

    #[test]
    fn don_giu_thao_tac_theo_moc_va_file_con_song() {
        let (d, mut k) = tao_kho("don");
        let thu_muc = d.join("nguon");
        ghi_thu_muc(&mut k, &thu_muc, &ThuMuc { luc: 100, thao_tac: tt_chung(), ..Default::default() });
        ghi_vung_file(&mut k, (1, 1), &VungFile { luc: 1, thao_tac: tt_rieng(), ..Default::default() });
        ghi_vung_file(&mut k, (2, 2), &VungFile { luc: 1, thao_tac: tt_rieng(), ..Default::default() });
        k.day().unwrap();
        let song: std::collections::HashSet<Id> = [(2, 2)].into_iter().collect();
        assert_eq!(don(&mut k, &song, 50).unwrap(), 1, "thao tác của PDF không còn sống bị dọn");
        assert!(k.khac(THAO_TAC_FILE, (2, 2)).is_some() && k.khac(THAO_TAC_FILE, (1, 1)).is_none());
        assert!(k.khac(THAO_TAC_THU_MUC, khoa_thu_muc(&thu_muc)).is_some());
        assert_eq!(don(&mut k, &song, 200).unwrap(), 2, "thư mục sửa trước mốc: bỏ cả vùng lẫn thao tác chung; PDF còn sống giữ");
        assert!(k.khac(THAO_TAC_FILE, (2, 2)).is_some());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn chuyen_vung_rieng_cu_thanh_trang_chon_giu_nguyen_trang_ap_dung() {
        let le = Vung { ap_trang: ApTrang::Le, ..vung_mau()[0].clone() };
        let mot = vung_mau()[1].clone(); // MotTrang(4) giữ nguyên
        let tat_ca = Vung { ap_trang: ApTrang::TatCa, ..vung_mau()[2].clone() };
        let mut vf = VungFile { luc: 1, vung: vec![le.clone(), mot.clone(), tat_ca.clone()], thao_tac: vec![], net: vec![] };
        let truoc = vf.clone();
        assert!(chuyen_vung_rieng_cu(&mut vf, 5));
        let trang_le: Vec<ApTrang> = vf.vung.iter().take(3).map(|v| v.ap_trang).collect();
        assert_eq!(trang_le, vec![ApTrang::MotTrang(0), ApTrang::MotTrang(2), ApTrang::MotTrang(4)], "vùng Lẻ của file 5 trang");
        assert_eq!(vf.vung.len(), 3 + 1 + 5);
        assert!(vf.vung.iter().all(|v| matches!(v.ap_trang, ApTrang::MotTrang(_))));
        // Vùng nào áp trang nào vẫn như cũ
        for t in 0..5 {
            let ap = |f: &VungFile| f.vung.iter().filter(|v| v.ap_trang.ap_dung(t)).map(|v| (v.vi_tri, v.loai, v.rong.to_bits(), v.muc)).collect::<Vec<_>>();
            // Thứ tự xử lý của các vùng áp trang đó cũng giữ nguyên
            assert_eq!(ap(&truoc), ap(&vf), "trang {t}");
        }
        assert!(!chuyen_vung_rieng_cu(&mut vf, 5), "đã là Trang chọn thì không đổi nữa");
        assert!(!chuyen_vung_rieng_cu(&mut truoc.clone(), 0), "chưa biết số trang thì không đổi");
    }

    #[test]
    fn chuyen_vung_rieng_cu_trong_kho_cap_nhat_nhat_ky_dang_dung() {
        let (d, mut k) = tao_kho("chuyen");
        let chung = ThuMuc { luc: 1, vung: vec![super::super::vung::co_san(ViTri::GocTrenTrai)], ..Default::default() };
        let rieng = vec![Vung { ap_trang: ApTrang::Chan, ..vung_mau()[0].clone() }];
        ghi_vung_file(&mut k, (1, 1), &VungFile { luc: 2, vung: rieng.clone(), ..Default::default() });
        let ma = |v: &[Vung]| ma_cau_hinh(&[chung.vung.clone(), v.to_vec()].concat(), &[], &chung.tuy_chon, &chung.xuat);
        let nk = |m| NhatKy { luc: 3, ket_qua: (9, 9), ma_cau_hinh: m, so_trang: 4, dpi: 0, ai: false, trang: vec![(0, 3)] };
        ghi_nhat_ky(&mut k, (1, 1), &nk(ma(&rieng)));
        assert!(chuyen_vung_rieng_file(&mut k, (1, 1), (1, 1), 4, &chung, 50));
        let vf = doc_vung_file(&mut k, (1, 1)).unwrap();
        assert_eq!(vf.luc, 50);
        assert_eq!(vf.vung.iter().map(|v| v.ap_trang).collect::<Vec<_>>(), vec![ApTrang::MotTrang(1), ApTrang::MotTrang(3)]);
        let moi = doc_nhat_ky(&mut k, (1, 1)).unwrap();
        assert_eq!(moi.ma_cau_hinh, ma(&vf.vung), "nhật ký vẫn đúng cấu hình");
        assert_ne!(moi.ma_cau_hinh, ma(&rieng));
        assert_eq!((moi.ket_qua, moi.luc), ((9, 9), 3));
        // Nhật ký đã lệch cấu hình từ trước (mã khác mã cũ) thì giữ nguyên mã
        ghi_vung_file(&mut k, (2, 2), &VungFile { luc: 2, vung: rieng.clone(), ..Default::default() });
        ghi_nhat_ky(&mut k, (2, 2), &nk(12345));
        assert!(chuyen_vung_rieng_file(&mut k, (2, 2), (2, 2), 4, &chung, 50));
        assert_eq!(doc_nhat_ky(&mut k, (2, 2)).unwrap().ma_cau_hinh, 12345);
        assert!(!chuyen_vung_rieng_file(&mut k, (7, 7), (7, 7), 4, &chung, 50), "file không có vùng riêng");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// File đã gán nhãn Trắng: mã nhật ký mới tính cả trang bỏ như lúc chạy, nên chuyển vùng riêng cũ không làm trạng
    /// thái hiện "đổi cấu hình" giả.
    #[test]
    fn chuyen_vung_rieng_cu_tinh_ca_trang_bo_khi_cap_nhat_nhat_ky() {
        use super::super::xuat::VungChay;
        let (d, mut k) = tao_kho("chuyen_bo");
        let chung = ThuMuc { luc: 1, vung: vec![super::super::vung::co_san(ViTri::GocTrenTrai)], ..Default::default() };
        let rieng = vec![Vung { ap_trang: ApTrang::Chan, ..vung_mau()[0].clone() }];
        ghi_vung_file(&mut k, (5, 5), &VungFile { luc: 2, vung: rieng.clone(), ..Default::default() });
        ghi_duyet(&mut k, (5, 5), &DuyetFile { luc: 2, trang: [(2, DuyetTrang { nhan: Some(NhanDuyet::Trang), xac_nhan_xoay: false })].into_iter().collect() });
        let ma = |v: &[Vung]| VungChay { chung: &chung.vung, rieng: v, trang_trang: &[2], ..Default::default() }.ma_cau_hinh(&chung.tuy_chon, &chung.xuat);
        ghi_nhat_ky(&mut k, (5, 5), &NhatKy { luc: 3, ket_qua: (9, 9), ma_cau_hinh: ma(&rieng), so_trang: 4, dpi: 0, ai: false, trang: vec![(0, 3)] });
        assert!(chuyen_vung_rieng_file(&mut k, (5, 5), (5, 5), 4, &chung, 50));
        let vf = doc_vung_file(&mut k, (5, 5)).unwrap();
        assert_eq!(doc_nhat_ky(&mut k, (5, 5)).unwrap().ma_cau_hinh, ma(&vf.vung), "mã mới gồm trang bỏ, đúng như lúc chạy");
        let _ = std::fs::remove_dir_all(&d);
    }

    fn duyet_mau() -> DuyetFile {
        DuyetFile {
            luc: 11,
            trang: [(0, DuyetTrang { nhan: Some(NhanDuyet::Trang), xac_nhan_xoay: false }), (7, DuyetTrang { nhan: Some(NhanDuyet::NoiDung), xac_nhan_xoay: true }), (9, DuyetTrang { nhan: None, xac_nhan_xoay: true })].into_iter().collect(),
        }
    }

    #[test]
    fn ban_ghi_quet_nghieng_duyet_khu_hoi_qua_kho_va_don() {
        use crate::chung::pdf::cache_trang::TrangCache;
        use crate::chung::phan_tich::chi_so_trang::ChiSoTrang;
        use crate::chung::phan_tich::dung_luong::ThongTinTrang;
        use crate::chung::phan_tich::huong_trang::PhanBoHuong;
        use crate::chung::phan_tich::phan_tich_trang::KetQuaTrang;
        let d = std::env::temp_dir().join(format!("dema4_kho_xg_quet_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let mut k = Kho::mo(&d.join("kho_xoa_ghim.bin")).unwrap();
        let trang = vec![
            TrangCache { thong_tin: ThongTinTrang { dung_luong: 9, rong: 595.0, cao: 842.0 }, ket_qua: None, trang_thai: 0 },
            TrangCache {
                thong_tin: ThongTinTrang { dung_luong: 5, rong: 842.0, cao: 595.0 },
                ket_qua: Some(KetQuaTrang { chu_dau: None, loai_quet: None, ma: vec![], chi_so: Some(ChiSoTrang { dam: 0.125, mau: 0.0 }), huong: Some(PhanBoHuong { tang_1: [0.0, 0.0, 0.0, 1.0], tang_2: None }) }),
                trang_thai: 0,
            },
        ];
        let dn = DoNghieng { luc: 4, trang: [(0, -37), (3, 0), (5, 450)].into_iter().collect() };
        ghi_quet(&mut k, (1, 1), &trang);
        ghi_nghieng(&mut k, (1, 1), &dn);
        ghi_duyet(&mut k, (1, 1), &duyet_mau());
        ghi_quet(&mut k, (2, 2), &trang);
        ghi_nghieng(&mut k, (2, 2), &dn);
        ghi_duyet(&mut k, (2, 2), &duyet_mau());
        k.day().unwrap();
        drop(k);
        let mut k = Kho::mo(&d.join("kho_xoa_ghim.bin")).unwrap();
        assert_eq!(doc_quet(&mut k, (1, 1)), Some(trang.clone()));
        assert_eq!(doc_nghieng(&mut k, (1, 1)), Some(dn.clone()));
        assert_eq!(doc_duyet(&mut k, (1, 1)), Some(duyet_mau()));
        // Rỗng = bỏ bản ghi
        ghi_quet(&mut k, (1, 1), &[]);
        ghi_nghieng(&mut k, (1, 1), &DoNghieng::default());
        ghi_duyet(&mut k, (1, 1), &DuyetFile { luc: 1, trang: [(3, DuyetTrang::default())].into_iter().collect() });
        assert!(doc_quet(&mut k, (1, 1)).is_none() && doc_nghieng(&mut k, (1, 1)).is_none() && doc_duyet(&mut k, (1, 1)).is_none());
        // Dọn: giữ theo PDF còn sống (không đụng bản ghi cũ)
        let con_song = [(2, 2)].into_iter().collect();
        ghi_quet(&mut k, (3, 3), &trang);
        ghi_duyet(&mut k, (3, 3), &duyet_mau());
        assert_eq!(don(&mut k, &con_song, 0).unwrap(), 2, "quét + duyệt của PDF không còn");
        assert!(doc_quet(&mut k, (2, 2)).is_some() && doc_nghieng(&mut k, (2, 2)).is_some() && doc_duyet(&mut k, (2, 2)).is_some());
        assert!(doc_quet(&mut k, (3, 3)).is_none() && doc_duyet(&mut k, (3, 3)).is_none());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn duyet_va_nghieng_sai_bi_bo() {
        let b = duyet_mau().ma_hoa();
        assert!(DuyetFile::giai_ma(&b[..b.len() - 1]).is_none(), "cụt");
        let mut thua = b.clone();
        thua.push(0);
        assert!(DuyetFile::giai_ma(&thua).is_none(), "thừa");
        let mut nhan_la = b.clone();
        nhan_la[9 + 4 + 4] = 3; // nhãn của mục đầu
        assert!(DuyetFile::giai_ma(&nhan_la).is_none());
        // Mục không mang thông tin và trang trùng
        let mut g = Ghi::moi(PHIEN_BAN, 1);
        g.u32(1);
        g.u32(2);
        g.u8(0);
        g.u8(0);
        assert!(DuyetFile::giai_ma(&g.0).is_none());
        let mut g = Ghi::moi(PHIEN_BAN, 1);
        g.u32(2);
        for _ in 0..2 {
            g.u32(2);
            g.u8(1);
            g.u8(0);
        }
        assert!(DuyetFile::giai_ma(&g.0).is_none());
        // Số mục khai vượt dữ liệu / tràn nhân → bỏ, không cấp bộ nhớ theo số khai
        for n in [u32::MAX, 1000] {
            let mut g = Ghi::moi(PHIEN_BAN, 1);
            g.u32(n);
            assert!(DuyetFile::giai_ma(&g.0).is_none() && DoNghieng::giai_ma(&g.0).is_none());
        }
        // Nghiêng ngoài ±45° / trang trùng / cụt
        let dn = DoNghieng { luc: 1, trang: [(0, 451)].into_iter().collect() };
        assert!(DoNghieng::giai_ma(&dn.ma_hoa()).is_none());
        let bn = DoNghieng { luc: 1, trang: [(0, 10), (1, -10)].into_iter().collect() }.ma_hoa();
        assert!(DoNghieng::giai_ma(&bn).is_some() && DoNghieng::giai_ma(&bn[..bn.len() - 1]).is_none());
        let mut g = Ghi::moi(PHIEN_BAN, 1);
        g.u32(2);
        for _ in 0..2 {
            g.u32(5);
            g.0.extend(10i16.to_le_bytes());
        }
        assert!(DoNghieng::giai_ma(&g.0).is_none());
        // Phiên bản lạ
        let mut la = b.clone();
        la[0] = 9;
        assert!(DuyetFile::giai_ma(&la).is_none());
    }

    /// Đo: 100.000 PDF, mỗi PDF 1 nhật ký + 1 bộ vùng riêng 3 vùng — dung lượng kho và thời gian mở.
    #[test]
    #[ignore]
    fn do_kho_100000_pdf() {
        let d = std::env::temp_dir().join(format!("dema4_do_kho_xg_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let f = d.join("kho_xoa_ghim.bin");
        let mut k = Kho::mo(&f).unwrap();
        for i in 0..100_000u64 {
            ghi_nhat_ky(&mut k, (i, i), &NhatKy { luc: i, ket_qua: (i, 1), ma_cau_hinh: i, so_trang: 20, dpi: 300, ai: false, trang: vec![(0, 19)] });
            ghi_vung_file(&mut k, (i, i), &VungFile { luc: i, vung: vung_mau(), ..Default::default() });
        }
        k.day().unwrap();
        drop(k);
        let t = std::time::Instant::now();
        let k = Kho::mo(&f).unwrap();
        println!("DO|kho_xg_100000|{} KB, mở {:.2} s, {} bản ghi", std::fs::metadata(&f).unwrap().len() / 1024, t.elapsed().as_secs_f64(), k.so_ban_ghi);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn net_but_ghi_doc_lai_va_kho_cu_khong_co_net() {
        use super::super::net_but::NetBut;
        let d = std::env::temp_dir().join(format!("dema4_kho_xg_net_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let mut k = Kho::mo(&d.join("kho_xoa_ghim.bin")).unwrap();
        let tm_dir = d.join("nguon");
        let net_chung = NetBut { ap_trang: ApTrang::Le, muc: 52, be_day_px: 40, dau: Default::default(), diem: vec![(0.1, 0.1), (0.2, 0.3)] };
        let net_rieng = NetBut { ap_trang: ApTrang::MotTrang(3), muc: 70, be_day_px: 12, dau: Default::default(), diem: vec![(0.5, 0.5)] };
        let tm = ThuMuc { luc: 5, net: vec![net_chung.clone()], ..Default::default() };
        ghi_thu_muc(&mut k, &tm_dir, &tm);
        assert_eq!(doc_thu_muc(&mut k, &tm_dir).unwrap().net, vec![net_chung]);
        let id = (7, 7);
        ghi_vung_file(&mut k, id, &VungFile { luc: 6, net: vec![net_rieng.clone()], ..Default::default() });
        assert_eq!(doc_vung_file(&mut k, id).unwrap().net, vec![net_rieng], "chỉ có nét vẫn đọc ra");
        ghi_vung_file(&mut k, id, &VungFile::default());
        assert!(doc_vung_file(&mut k, id).is_none(), "bỏ hết nét → không còn bản ghi");
        // Nét Trang chọn không hợp lệ ở bản ghi thư mục
        assert!(giai_ma_net(&ma_hoa_net(1, &[NetBut { ap_trang: ApTrang::MotTrang(0), muc: 52, be_day_px: 40, dau: Default::default(), diem: vec![(0.5, 0.5)] }]), false).is_none());
        let _ = std::fs::remove_dir_all(&d);
    }

}
