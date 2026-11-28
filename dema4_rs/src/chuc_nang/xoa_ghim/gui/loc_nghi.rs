//! Bộ lọc trang **Nghi trắng / Nghi xoay** của màn Xóa ghim và Scan hướng.
//!
//! - Nút **Scan hướng** (thanh công cụ) chạy `quet::PhienQuet` ở nền; hộp tiến độ "Đang quét hướng trang…" (file i/N ·
//!   trang j, số trang nghi, dùng lại từ bộ nhớ, Dừng); xong thì tự chuyển sang bộ lọc Nghi đầu tiên còn trang.
//! - Tab lọc ở đầu trái tiêu đề Gốc (rộng đúng cột trang thu nhỏ): "Tất cả (x/y)" · "Nghi trắng (N)" · "Nghi xoay (N)".
//!   Hai mục Nghi mờ khi chưa file đã tick nào được Scan hướng ở Xóa ghim.
//! - Bộ lọc Nghi thay Gốc | Đích bằng lưới các trang còn cờ của mọi file đã tick, kèm thanh hỏi duyệt như Tách:
//!   Nghi trắng chọn nhãn (B Trắng · C Nội dung, mặc định Trắng) rồi Xong / Enter; Nghi xoay 1. Xoay thử → 2. Đúng rồi,
//!   tiếp (R xoay tay · C về như cũ). Quyết định ghi vào kho (`DUYET_FILE`, thao tác xoay riêng của file) và có lịch
//!   sử hoàn tác riêng (Ctrl+Z) trong bộ lọc.
//! - Bấm đúp (tự nhận) / ⤢ / Space mở hộp phóng to (`phong_to.rs`).
//!
//! Dữ liệu Nghi đọc ở luồng nền (`lo::doc_nghi_chi_tiet`) rồi giữ trong bộ nhớ; mỗi quyết định cập nhật bộ nhớ ngay,
//! ghi kho, rồi để luồng nền xác nhận lại.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, Pos2, Rect, Sense, Stroke, StrokeKind};

use super::hop::{chan_xg, chu_tieu_de, hop_xg, nut_hop, CAO_TIEU_DE_HOP};
use super::thiet_ke as tk;
use super::widget::{font, font_dam};
use super::ManXoaGhim;
use crate::chuc_nang::xoa_ghim::loi::kho::{self as kho_xg, DuyetFile, NhanDuyet};
use crate::chuc_nang::xoa_ghim::loi::lo::{self, DuLieuNghi};
use crate::chuc_nang::xoa_ghim::loi::quet::{self, FileQuet, GiaiDoan, NhomTrang, PhienQuet, QuyetDinh, TienDo};
use crate::chuc_nang::xoa_ghim::loi::thao_tac::{giai_trang, LoaiThaoTac, ThaoTac};
use crate::chuc_nang::xoa_ghim::loi::vung::ApTrang;
use crate::chung::kho::Id;
use crate::chung::pdf::cache_trang::TrangCache;
use crate::chung::phan_tich::phan_tich_trang::CauHinhPhanTich;
use crate::giao_dien::anh_nho::{self, bac_cho, AnhNho, KhoaAnh, YeuCau};
use crate::giao_dien::bo_chon::{BoChon, BoCucLuoi, PhimDiChuyen, PhimPhu};
use crate::giao_dien::chu_de::{CHU, CHU_PHU, NEN_TAB_CHON, VIEN_TAB_CHON};
use crate::giao_dien::dinh_dang::so_nguyen;
use crate::giao_dien::luoi_chon::{chuot_luoi, ChuotLuoi};
use crate::giao_dien::thanh_hoi::{thanh_hoi, NEN_HOI_NGHI_TRANG, NEN_HOI_NGHI_XOAY};

/// Bộ lọc trang đang chọn ở tab lọc.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum BoLoc {
    /// Gốc | Đích như thường.
    #[default]
    TatCa,
    NghiTrang,
    NghiXoay,
}

/// Mỗi file chiếm 100 000 số hiệu đầu của khoá trang (khoá = file × 100 000 + trang) — khoá ổn định khi danh sách đổi.
const BUOC_FILE: u32 = 100_000;
const VANG: Color32 = Color32::from_rgb(0xD4, 0xA0, 0x00);
const CAM_NGHI: Color32 = Color32::from_rgb(0xE0, 0x7A, 0x10);
/// Ô lưới (`.nxTile` của prototype): chọn / rê chuột / vòng đang duyệt, chữ tên ô.
const NEN_O_CHON: Color32 = Color32::from_rgb(0xCF, 0xE3, 0xFB);
const NEN_O_HOVER: Color32 = Color32::from_rgba_premultiplied(0x8C, 0x8C, 0x8C, 0x8C);
const VONG_DANG_DUYET: Color32 = Color32::from_rgb(0x2F, 0x7B, 0xD9);
const CHU_TEN_O: Color32 = Color32::from_rgb(0x37, 0x41, 0x51);
/// Nút xem lớn góc trên trái ô: nền tối mờ, rê chuột xanh.
const NEN_NUT_TO: Color32 = Color32::from_rgba_premultiplied(0x18, 0x20, 0x2B, 0xC7);
const NEN_NUT_TO_HOVER: Color32 = Color32::from_rgb(0x25, 0x63, 0xEB);
/// Nút − + cỡ ảnh (`.ibtn.sm`).
const NEN_NUT_SM: Color32 = Color32::from_rgb(0xF6, 0xF7, 0xF8);
const NEN_NUT_SM_HOVER: Color32 = Color32::from_rgb(0xE9, 0xEC, 0xEF);
const VIEN_NUT_SM: Color32 = Color32::from_rgb(0xC9, 0xCC, 0xD1);
/// Chữ mục menu tắt (`.dit:disabled`).
const MAU_MUC_TAT: Color32 = Color32::from_rgb(0xA3, 0xA8, 0xAE);
/// Thanh hỏi: chữ 13 px, nút đề xuất xanh lá, chữ phụ xám.
const CO_CHU_HOI: f32 = 13.0;
const XANH_NUT_HOI: Color32 = Color32::from_rgb(0x00, 0x80, 0x00);
const CHU_HOI_PHU: Color32 = Color32::from_rgb(0x60, 0x60, 0x60);
/// Hộp Scan hướng: tiêu đề khi chạy; nền tiêu đề khi xong; thanh tiến độ (nền, chạy, xong).
const TIEU_DE_QUET: &str = "Scan hướng: đang phân tích trang (hướng, trang trắng)…";
const NEN_QUET_XONG: Color32 = Color32::from_rgb(0xF0, 0xFD, 0xF4);
const NEN_TIEN_DO: Color32 = Color32::from_rgb(0xE5, 0xE7, 0xEB);
const XANH_TIEN_DO: Color32 = Color32::from_rgb(0x0D, 0x94, 0x88);
const XANH_TIEN_DO_XONG: Color32 = Color32::from_rgb(0x16, 0xA3, 0x4A);
/// "Không còn trang …" khi lưới trống; tiêu đề "Xong" của hộp Scan hướng.
const XANH_XONG: Color32 = Color32::from_rgb(0x15, 0x80, 0x3D);
/// Đệm trong ô lưới, khe ảnh ↔ tên, cao dòng tên (11.5 px).
const DEM_O: f32 = 8.0;
const KHE_TEN: f32 = 6.0;
const CAO_TEN: f32 = 15.0;
/// Lề lưới 16, khe cột 14, khe hàng 18 (`.nxGrid`).
const LE: f32 = 16.0;
const KHE_X: f32 = 14.0;
const KHE_Y: f32 = 18.0;
/// Trang chiếm 94 % ô ảnh vuông.
const TI_LE_TRANG: f32 = 0.94;
/// Bóng trang `0 1 4 rgba(0,0,0,.3)`.
const BONG_TRANG: egui::Shadow = egui::Shadow { offset: [0, 1], blur: 4, spread: 0, color: Color32::from_black_alpha(77) };
const CO_ANH_MIN: f32 = 120.0;
const CO_ANH_MAX: f32 = 360.0;
const BUOC_CO_ANH: f32 = 20.0;
/// Quét đang chạy: đọc lại dữ liệu Nghi chừng này một lần để số trang nghi cập nhật.
const NHIP_DOC_KHI_QUET: Duration = Duration::from_millis(700);
const BUOC_HOAN_TAC: usize = 200;
/// Bấm đúp: 2 lần nhấn trái trên cùng 1 đối tượng trong chừng này và không lệch quá `DUNG_SAI_BAM_DUP` điểm.
const THOI_BAM_DUP: f64 = 0.4;
const DUNG_SAI_BAM_DUP: f32 = 6.0;

pub(super) fn khoa(vao: usize, trang: u32) -> u32 {
    (vao as u32).saturating_mul(BUOC_FILE).saturating_add(trang.min(BUOC_FILE - 1))
}

pub(super) fn tach_khoa(k: u32) -> (usize, u32) {
    ((k / BUOC_FILE) as usize, k % BUOC_FILE)
}

/// Đối tượng của 1 lần nhấn (để nhận bấm đúp: 2 lần nhấn liên tiếp phải trùng đối tượng).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum MucBam {
    /// Ô lưới Nghi (khoá trang).
    O(u32),
    /// Ảnh nhỏ ở cột trang thu nhỏ (khoá trang).
    Nho(u32),
    /// Trang ở khung Gốc (khoá trang).
    Goc(u32),
}

/// Nhận bấm đúp **tự tính**: egui chỉ báo `double_clicked` khi 2 lần nhấn rơi vào cùng 1 widget, mà lần nhấn đầu đã làm
/// màn vẽ lại (chọn trang / ô) nên lần 2 mất widget. Ở đây: 2 lần nhấn trái không phím phụ, cùng đối tượng, trong
/// `THOI_BAM_DUP` giây và `DUNG_SAI_BAM_DUP` điểm.
#[derive(Debug, Default)]
pub(super) struct BamDup {
    cuoi: Option<(f64, Pos2, MucBam)>,
}

impl BamDup {
    /// Gọi khi vừa nhấn chuột trái trên `muc`; `true` khi đây là lần nhấn thứ 2 của 1 cú bấm đúp.
    pub fn bam(&mut self, ctx: &egui::Context, muc: MucBam) -> bool {
        let (luc, vi_tri, phu) = ctx.input(|i| (i.time, i.pointer.interact_pos(), i.modifiers));
        let Some(vi_tri) = vi_tri else { return false };
        if phu.alt || phu.ctrl || phu.shift || phu.command || phu.mac_cmd {
            self.cuoi = None;
            return false;
        }
        if let Some((t0, p0, m0)) = self.cuoi {
            if m0 == muc && luc - t0 <= THOI_BAM_DUP && p0.distance(vi_tri) <= DUNG_SAI_BAM_DUP {
                self.cuoi = None;
                return true;
            }
        }
        self.cuoi = Some((luc, vi_tri, muc));
        false
    }
}

/// Kết quả đọc nền: (chỉ số các file đã tick, cấu hình phân tích lúc đọc, dữ liệu Nghi từng file).
type KetQuaDoc = (Vec<usize>, CauHinhPhanTich, Vec<DuLieuNghi>);

/// 1 file đã tick và đã Scan hướng.
struct FileNghi {
    /// Chỉ số trong `ManXoaGhim::ds`.
    vao: usize,
    id: Id,
    nhom: NhomTrang,
    duyet: DuyetFile,
    ket_qua: Vec<TrangCache>,
}

/// 1 trang còn cờ trong bộ lọc đang chọn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct MucNghi {
    /// Chỉ số file trong `ds` và trong `files`.
    pub vao: usize,
    pub fi: usize,
    pub trang: u32,
    /// `Some(gợi ý Trắng)` nếu nghi trắng.
    pub nghi_trang: Option<bool>,
    /// `Some((góc đề xuất, tin cậy))` nếu nghi xoay.
    pub nghi_xoay: Option<(u16, f32)>,
}

impl MucNghi {
    pub fn khoa(&self) -> u32 {
        khoa(self.vao, self.trang)
    }
}

/// 1 bước hoàn tác của lưới: duyệt + thao tác riêng của các file bị đổi lúc trước khi áp.
#[derive(Default)]
struct BuocDuyet {
    /// (chỉ số file trong `ds`, duyệt cũ, thao tác riêng cũ).
    file: Vec<(usize, DuyetFile, Vec<ThaoTac>)>,
    /// Khoá các trang vừa duyệt (chọn lại khi hoàn tác).
    trang: Vec<u32>,
}

/// Việc người dùng yêu cầu ở lưới / thanh hỏi / hộp phóng to (gom lại rồi áp sau khi vẽ xong).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ViecNghi {
    ChonNhan(NhanDuyet),
    /// Nghi trắng: áp nhãn đang chọn, sang trang kế.
    Xong,
    XoayThu,
    XacNhanXoay,
    XoayTay(i16),
    VeNhuCu,
    HoanTac,
    MoPhongTo(u32),
    DoiCoAnh(i8),
}

/// Lệnh áp cho 1 trang khi duyệt.
#[derive(Clone, Copy, Debug)]
enum Lenh {
    Q(QuyetDinh),
    XoayThu { trang: u32, goc: u16 },
}

impl Lenh {
    fn trang(&self) -> u32 {
        match *self {
            Lenh::Q(QuyetDinh::GanNhan { trang, .. } | QuyetDinh::ChapNhanXoay { trang, .. } | QuyetDinh::GiuHuong { trang } | QuyetDinh::VeNhuCu { trang }) => trang,
            Lenh::XoayThu { trang, .. } => trang,
        }
    }
}

/// Hộp tiến độ Scan hướng.
struct HopQuet {
    phien: PhienQuet,
    bat_dau: Instant,
    tien: TienDo,
    /// Chỉ số file (trong `ds`) đưa vào quét, theo thứ tự.
    vao: Vec<usize>,
    /// Quét đã kết thúc (xong / dừng) và đang chờ đọc lại dữ liệu Nghi lần cuối.
    cho_doc: bool,
    /// Đã có dữ liệu cuối: hiện "Xong: …".
    ket_thuc: Option<Duration>,
    lan_doc: Instant,
    da_quet_lan_doc: usize,
}

/// Kết quả chuẩn bị quét ở luồng nền: chỉ số file (trong `ds`) đã tick, cặp (nguồn, đích) tương ứng, id nội dung.
type ChuanBiQuet = (Vec<usize>, Vec<(PathBuf, PathBuf)>, Vec<Option<Id>>);

/// Trạng thái bộ lọc Nghi của màn.
pub(super) struct LocNghi {
    pub loc: BoLoc,
    files: Vec<FileNghi>,
    /// Trang còn cờ của bộ lọc đang chọn, theo thứ tự file / trang.
    ds: Vec<MucNghi>,
    /// Khoá các phần tử của `ds`, cùng thứ tự.
    thu_tu: Vec<u32>,
    /// Có file đã tick được Scan hướng ở Xóa ghim.
    pub da_quet: bool,
    n_trang: usize,
    n_xoay: usize,
    chon: BoChon,
    keo_tu: Option<Pos2>,
    so_cot: usize,
    so_hang_nhin: usize,
    pub co_anh: f32,
    cuon_toi: Option<u32>,
    chon_nhan: NhanDuyet,
    lich_su: Vec<BuocDuyet>,
    anh: Option<AnhNho>,
    anh_so_file: usize,
    cho_yeu_cau: Vec<YeuCau>,
    nhan: Option<Receiver<KetQuaDoc>>,
    can_doc: bool,
    tick_cu: Vec<bool>,
    ch: CauHinhPhanTich,
    quet: Option<HopQuet>,
    /// Đang đọc id nội dung các file đã tick ở luồng nền trước khi bắt đầu quét: (chỉ số file, cặp việc, id).
    cho_quet: Option<Receiver<ChuanBiQuet>>,
    pub bam_dup: BamDup,
    /// Hộp "AI layout" báo cần tải mô hình đang mở.
    pub hop_ai: bool,
    /// Ô lưới đang thấy trên màn ở khung hình vừa vẽ (khoá trang, ô).
    pub o_man: Vec<(u32, Rect)>,
    /// Số ô lưới thiếu ảnh (phải xin render) ở khung hình vừa vẽ; chỉ test đọc.
    #[cfg(test)]
    pub so_yeu_cau_cuoi: usize,
    /// Bậc ảnh lưới dùng ở khung vừa vẽ; chỉ test đọc.
    #[cfg(test)]
    pub bac_cuoi: u8,
}

impl Default for LocNghi {
    fn default() -> Self {
        LocNghi {
            loc: BoLoc::TatCa,
            files: Vec::new(),
            ds: Vec::new(),
            thu_tu: Vec::new(),
            da_quet: false,
            n_trang: 0,
            n_xoay: 0,
            chon: BoChon::default(),
            keo_tu: None,
            so_cot: 1,
            so_hang_nhin: 1,
            co_anh: 200.0,
            cuon_toi: None,
            chon_nhan: NhanDuyet::Trang,
            lich_su: Vec::new(),
            anh: None,
            anh_so_file: 0,
            cho_yeu_cau: Vec::new(),
            #[cfg(test)]
            so_yeu_cau_cuoi: 0,
            #[cfg(test)]
            bac_cuoi: 0,
            nhan: None,
            can_doc: true,
            tick_cu: Vec::new(),
            ch: CauHinhPhanTich::default(),
            quet: None,
            cho_quet: None,
            bam_dup: BamDup::default(),
            hop_ai: false,
            o_man: Vec::new(),
        }
    }
}

impl LocNghi {
    /// Phiên quét đã kết thúc, dữ liệu cuối đã đọc và hộp đang báo "Xong: …" / "Đã dừng …".
    #[cfg(test)]
    pub fn quet_xong(&self) -> bool {
        self.quet.as_ref().is_some_and(|q| q.ket_thuc.is_some())
    }

    /// Đang hiện lưới Nghi (có bộ lọc Nghi và có dữ liệu quét).
    pub fn dang_nghi(&self) -> bool {
        self.loc != BoLoc::TatCa && self.da_quet
    }

    pub fn dang_quet(&self) -> bool {
        self.quet.is_some() || self.cho_quet.is_some()
    }

    /// Nhóm Nghi của các file `da_tick` (chỉ số trong `ds`) từ dữ liệu đã đọc nền, khi dữ liệu còn mới: đọc xong, cùng
    /// các ô tick, cùng ngưỡng `ch`, không đang quét. Quyết định duyệt cập nhật bộ nhớ ngay nên số đếm luôn đúng; dữ
    /// liệu cũ (hoặc đang đọc) → `None`, nơi gọi tự đọc lại ở luồng nền.
    pub fn nhom_da_doc(&self, da_tick: &[usize], tick: &[bool], ch: &CauHinhPhanTich) -> Option<Vec<NhomTrang>> {
        let moi = !self.can_doc && self.nhan.is_none() && self.quet.is_none() && self.cho_quet.is_none() && self.tick_cu == tick && self.ch == *ch;
        moi.then(|| da_tick.iter().map(|&i| self.files.iter().find(|f| f.vao == i).map(|f| f.nhom.clone()).unwrap_or_default()).collect())
    }

    /// Số trang còn cờ của từng loại (Nghi trắng, Nghi xoay) trên mọi file đã tick đã quét.
    pub fn dem(&self) -> (usize, usize) {
        (self.n_trang, self.n_xoay)
    }

    /// Số trang đã gán Trắng (tự bỏ khi xuất) trên mọi file đã tick đã quét.
    pub fn dem_bo(&self) -> usize {
        self.files.iter().map(|f| f.nhom.bo.len()).sum()
    }

    pub fn thu_tu(&self) -> &[u32] {
        &self.thu_tu
    }

    pub fn muc(&self, k: u32) -> Option<&MucNghi> {
        self.thu_tu.iter().position(|&x| x == k).map(|i| &self.ds[i])
    }

    /// Dựng lại `ds` / `thu_tu` / số đếm từ nhóm trang của từng file; giữ phần chọn còn hiện.
    fn xay_ds(&mut self) {
        let nhom: Vec<NhomTrang> = self.files.iter().map(|f| f.nhom.clone()).collect();
        (self.n_trang, self.n_xoay) = quet::con_lai_tung_loai(&nhom);
        let loc = self.loc;
        self.ds = quet::liet_ke_nghi(&nhom)
            .into_iter()
            .filter(|t| match loc {
                BoLoc::TatCa => false,
                BoLoc::NghiTrang => t.nghi_trang.is_some(),
                BoLoc::NghiXoay => t.nghi_xoay.is_some(),
            })
            .map(|t| MucNghi { vao: self.files[t.file].vao, fi: t.file, trang: t.trang, nghi_trang: t.nghi_trang, nghi_xoay: t.nghi_xoay })
            .collect();
        self.thu_tu = self.ds.iter().map(MucNghi::khoa).collect();
        self.chon.giu_trong(&self.thu_tu);
        if self.loc != BoLoc::TatCa && self.chon.so_luong() == 0 {
            if let Some(&k) = self.thu_tu.first() {
                self.chon.chon_rieng(k);
                self.cuon_toi = Some(k);
            }
        }
    }

    /// Chọn trang đầu tiên còn cờ sau trang `sau` trong danh sách cũ `truoc` (không có thì trang đầu danh sách).
    fn chon_ke(&mut self, truoc: &[u32], sau: &[u32]) -> Option<u32> {
        let cuoi = sau.iter().filter_map(|k| truoc.iter().position(|x| x == k)).max();
        let ke = cuoi.and_then(|c| truoc[c + 1..].iter().copied().find(|k| self.thu_tu.contains(k))).or_else(|| self.thu_tu.first().copied());
        if let Some(k) = ke {
            self.chon.chon_rieng(k);
            self.cuon_toi = Some(k);
        } else {
            self.chon.bo_het();
        }
        self.chon_nhan = NhanDuyet::Trang;
        ke
    }

    fn file(&self, vao: usize) -> Option<&FileNghi> {
        self.files.iter().find(|f| f.vao == vao)
    }

    /// Trang đã được duyệt là Trắng (bỏ khi xuất).
    pub fn trang_bo(&self, vao: usize, trang: u32) -> bool {
        self.file(vao).is_some_and(|f| f.duyet.trang.get(&trang).is_some_and(|d| d.nhan == Some(NhanDuyet::Trang)))
    }

    /// Mượn bộ ảnh nhỏ ra ngoài lúc vẽ (trả lại bằng `tra_anh`).
    pub fn lay_anh(&mut self) -> Option<AnhNho> {
        self.anh.take()
    }

    pub fn tra_anh(&mut self, a: Option<AnhNho>) {
        self.anh = a;
    }

    /// Yêu cầu ảnh của hộp phóng to đi trước yêu cầu của lưới.
    pub fn them_yeu_cau_dau(&mut self, y: Vec<YeuCau>) {
        self.cho_yeu_cau.splice(0..0, y);
    }
}

/// Đặt tên trang như Tách: "HS_002.2" (tên file không đuôi + số trang từ 1).
fn ten_trang(duong_dan: &std::path::Path, trang: u32) -> String {
    format!("{}.{}", duong_dan.file_stem().map_or(String::new(), |t| t.to_string_lossy().into_owned()), trang + 1)
}

/// Nhóm trang các file đang chờ áp cùng lúc.
fn nhom_theo_file(ds: Vec<(usize, Lenh)>) -> BTreeMap<usize, Vec<Lenh>> {
    let mut nhom: BTreeMap<usize, Vec<Lenh>> = BTreeMap::new();
    for (vao, l) in ds {
        nhom.entry(vao).or_default().push(l);
    }
    nhom
}

impl ManXoaGhim {
    pub(super) fn ten_trang_nghi(&self, vao: usize, trang: u32) -> String {
        self.ds.get(vao).map_or_else(String::new, |(n, _)| ten_trang(n, trang))
    }

    /// Thao tác riêng của file `vao` đang có (file đang xem lấy bản đang sửa).
    fn thao_tac_rieng_hien(&self, vao: usize) -> &[ThaoTac] {
        if vao == self.chon {
            &self.bo.vf.thao_tac
        } else {
            self.tinh_trang.get(vao).map_or(&[], |t| t.thao_tac.as_slice())
        }
    }

    /// Góc xoay (0 / 90 / 180 / 270) đang áp cho trang: chung của thư mục + riêng của file.
    pub(super) fn xoay_hien(&self, vao: usize, trang: u32) -> u16 {
        giai_trang(&[], &[], &self.bo.tm.thao_tac, self.thao_tac_rieng_hien(vao), trang, None).xoay
    }

    /// Trang đã xoay thử / xoay tay riêng (có thao tác xoay riêng của trang) → bước "Xoay thử" đã làm.
    fn da_chinh(&self, vao: usize, trang: u32) -> bool {
        self.thao_tac_rieng_hien(vao).iter().any(|t| t.loai == LoaiThaoTac::Xoay && t.ap_trang == ApTrang::MotTrang(trang))
    }

    /// Các trang bộ lọc đang duyệt: trang của hộp phóng to khi `trong_hop`, không thì các trang đang chọn (không chọn
    /// gì thì trang tiêu điểm).
    pub(super) fn muc_dang_duyet(&self, trong_hop: bool) -> Vec<MucNghi> {
        let l = &self.loc_nghi;
        if !l.dang_nghi() {
            return Vec::new();
        }
        if trong_hop {
            return self.phong_to.as_ref().and_then(|p| l.muc(p.k)).copied().into_iter().collect();
        }
        let mut ks = l.chon.theo_thu_tu(&l.thu_tu);
        if ks.is_empty() {
            ks.extend(l.chon.tieu_diem.filter(|k| l.thu_tu.contains(k)));
        }
        ks.iter().filter_map(|&k| l.muc(k)).copied().collect()
    }

    // ---------------------------------------------------------------- dữ liệu

    /// Mỗi khung hình: nhận dữ liệu Nghi từ luồng nền, xin đọc lại khi cần, theo dõi phiên quét, nhận yêu cầu duyệt từ
    /// hộp "Chưa thực hiện được".
    pub(super) fn cap_nhat_nghi(&mut self, ctx: &egui::Context) {
        if let Some(n) = &self.loc_nghi.nhan {
            match n.try_recv() {
                Ok((vao, ch, data)) => {
                    self.loc_nghi.nhan = None;
                    self.ap_du_lieu_nghi(vao, ch, data);
                }
                Err(TryRecvError::Disconnected) => self.loc_nghi.nhan = None,
                Err(TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(60)),
            }
        }
        if self.thu_muc.is_some() && self.loc_nghi.tick_cu != self.chon_chay {
            self.loc_nghi.can_doc = true;
        }
        self.nhan_chuan_bi_quet(ctx);
        self.theo_doi_quet(ctx);
        if self.loc_nghi.can_doc && self.loc_nghi.nhan.is_none() && self.thu_muc.is_some() && !self.ds.is_empty() {
            self.chay_doc_nghi(ctx);
        }
        if let Some(y) = self.yeu_cau_duyet.take() {
            use super::hop_thuc_hien::YeuCauDuyet;
            self.dat_loc(match y {
                YeuCauDuyet::NghiTrang => BoLoc::NghiTrang,
                YeuCauDuyet::NghiXoay => BoLoc::NghiXoay,
            });
        }
    }

    /// Đọc dữ liệu Nghi của mọi file đã tick ở luồng nền.
    fn chay_doc_nghi(&mut self, ctx: &egui::Context) {
        let vao: Vec<usize> = (0..self.ds.len()).filter(|&i| self.chon_chay.get(i).copied().unwrap_or(false)).collect();
        let viec: Vec<(PathBuf, PathBuf)> = vao.iter().map(|&i| self.ds[i].clone()).collect();
        let ch = crate::chung::cau_hinh::doc().cau_hinh_phan_tich();
        let (gui, nhan) = mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let d = lo::doc_nghi_chi_tiet(crate::chung::kho::chung(), kho_xg::chung(), &viec, &ch);
            let _ = gui.send((vao, ch, d));
            ctx.request_repaint();
        });
        self.loc_nghi.nhan = Some(nhan);
        self.loc_nghi.can_doc = false;
        self.loc_nghi.tick_cu = self.chon_chay.clone();
    }

    fn ap_du_lieu_nghi(&mut self, vao: Vec<usize>, ch: CauHinhPhanTich, data: Vec<DuLieuNghi>) {
        let files: Vec<FileNghi> = vao.into_iter().zip(data).filter_map(|(vao, d)| d.id.filter(|_| d.da_quet).map(|id| FileNghi { vao, id, nhom: d.nhom, duyet: d.duyet, ket_qua: d.ket_qua })).collect();
        let l = &mut self.loc_nghi;
        l.ch = ch;
        l.da_quet = !files.is_empty();
        l.files = files;
        l.xay_ds();
        // Quét vừa xong và dữ liệu cuối đã về: tự chuyển sang bộ lọc Nghi đầu tiên còn trang (Nghi trắng trước)
        let chuyen = l.quet.as_mut().filter(|q| q.cho_doc).map(|q| {
            q.cho_doc = false;
            q.ket_thuc = Some(q.bat_dau.elapsed());
        });
        if chuyen.is_some() {
            let loc = if l.n_trang > 0 { BoLoc::NghiTrang } else if l.n_xoay > 0 { BoLoc::NghiXoay } else { BoLoc::TatCa };
            self.dat_loc(loc);
        } else if !self.loc_nghi.da_quet && self.loc_nghi.loc != BoLoc::TatCa {
            self.loc_nghi.loc = BoLoc::TatCa;
        }
    }

    /// Đổi bộ lọc trang. Rời bộ lọc Nghi: file / trang tiêu điểm của lưới thành file / trang đang xem.
    pub(super) fn dat_loc(&mut self, loc: BoLoc) {
        if self.loc_nghi.loc == loc {
            return;
        }
        self.phong_to = None;
        if loc == BoLoc::TatCa {
            if let Some((vao, trang)) = self.loc_nghi.chon.tieu_diem.map(tach_khoa).filter(|(v, _)| *v < self.ds.len()) {
                self.chon_file(vao);
                self.trang = trang;
                self.cuon_toi = Some(trang);
            }
        }
        self.loc_nghi.loc = loc;
        self.loc_nghi.chon_nhan = NhanDuyet::Trang;
        self.loc_nghi.chon.bo_het();
        self.loc_nghi.xay_ds();
        self.loc_nghi.can_doc = true;
    }

    // ---------------------------------------------------------------- Scan hướng

    /// Bấm Scan hướng: quét các file đã tick (luôn chạy — mô hình hướng nhúng sẵn trong app, không cần tải). Id nội dung
    /// các file (đọc / băm đầu file khi chưa có trong bảng) lấy ở luồng nền; `nhan_chuan_bi_quet` bắt đầu quét khi có.
    pub(super) fn bat_dau_quet(&mut self, ctx: &egui::Context) {
        if self.loc_nghi.dang_quet() || self.thu_muc.is_none() || self.chay.is_some() {
            return;
        }
        let vao: Vec<usize> = (0..self.ds.len()).filter(|&i| self.chon_chay.get(i).copied().unwrap_or(false)).collect();
        if vao.is_empty() {
            self.bao("Chưa tick file nào để quét");
            return;
        }
        let viec: Vec<(PathBuf, PathBuf)> = vao.iter().map(|&i| self.ds[i].clone()).collect();
        let (gui, nhan) = mpsc::channel();
        let c = ctx.clone();
        std::thread::spawn(move || {
            let ids = lo::ids_file(crate::chung::kho::chung(), &viec);
            let _ = gui.send((vao, viec, ids));
            c.request_repaint();
        });
        self.loc_nghi.cho_quet = Some(nhan);
    }

    /// Nhận id nội dung từ luồng nền rồi bắt đầu phiên quét.
    fn nhan_chuan_bi_quet(&mut self, ctx: &egui::Context) {
        let Some(n) = &self.loc_nghi.cho_quet else { return };
        let (vao, viec, ids) = match n.try_recv() {
            Ok(kq) => kq,
            Err(TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(60));
                return;
            }
            Err(TryRecvError::Disconnected) => {
                self.loc_nghi.cho_quet = None;
                return;
            }
        };
        self.loc_nghi.cho_quet = None;
        let (vao, file): (Vec<usize>, Vec<FileQuet>) = vao.into_iter().zip(&viec).zip(ids).filter_map(|((v, (n, _)), id)| id.map(|id| (v, FileQuet { pdf: n.clone(), id }))).unzip();
        if file.is_empty() {
            self.bao("Chưa tick file nào để quét");
            return;
        }
        let ch = crate::chung::cau_hinh::doc().cau_hinh_phan_tich();
        let c = ctx.clone();
        let phien = PhienQuet::bat_dau(crate::chung::kho::chung(), kho_xg::chung(), file, &ch, Box::new(move |_| c.request_repaint()));
        let tien = phien.tien_do();
        let bay_gio = Instant::now();
        self.loc_nghi.quet = Some(HopQuet { phien, bat_dau: bay_gio, tien, vao, cho_doc: false, ket_thuc: None, lan_doc: bay_gio, da_quet_lan_doc: 0 });
    }

    fn theo_doi_quet(&mut self, ctx: &egui::Context) {
        let Some(q) = &mut self.loc_nghi.quet else { return };
        q.tien = q.phien.tien_do();
        let dang = matches!(q.tien.giai_doan, GiaiDoan::ChuanBi | GiaiDoan::DangQuet) && !q.phien.da_ket_thuc();
        if dang {
            ctx.request_repaint_after(Duration::from_millis(150));
            if q.tien.da_quet != q.da_quet_lan_doc && q.lan_doc.elapsed() >= NHIP_DOC_KHI_QUET {
                q.lan_doc = Instant::now();
                q.da_quet_lan_doc = q.tien.da_quet;
                self.loc_nghi.can_doc = true;
            }
        } else if q.ket_thuc.is_none() && !q.cho_doc {
            // Xong / dừng: đọc dữ liệu lần cuối rồi mới báo "Xong: …" và chuyển bộ lọc
            q.cho_doc = true;
            self.loc_nghi.can_doc = true;
            self.loc_nghi.nhan = None;
        }
    }

    /// (file thứ i trong số n, trang j của file đó) đang quét, ước theo số trang đã xử lý + dùng lại.
    fn vi_tri_quet(&self, q: &HopQuet) -> Option<(usize, usize, usize)> {
        let xong = q.tien.da_quet + q.tien.dung_lai;
        let mut con = xong;
        for (i, &v) in q.vao.iter().enumerate() {
            let n = self.thong_tin.get(v)?.as_ref()?.so_trang as usize;
            if con < n {
                return Some((i + 1, q.vao.len(), con + 1));
            }
            con -= n;
        }
        None
    }

    /// Hộp tiến độ Scan hướng: đang quét (file i/N · trang j, số trang nghi, dùng lại từ bộ nhớ, Dừng) rồi "✓ Xong: …".
    pub(super) fn hop_quet(&mut self, ctx: &egui::Context) {
        if self.loc_nghi.cho_quet.is_some() {
            let ph = hop_xg(ctx, "xg_quet_huong", 460.0, CAO_TIEU_DE_HOP, Color32::WHITE, |ui| chu_tieu_de(ui, TIEU_DE_QUET, CHU), |ui| {
                egui::Frame::new().inner_margin(egui::Margin::symmetric(18, 16)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(egui::RichText::new("Đang kiểm tra các file đã tick…").font(font(12.0)).color(CHU_PHU));
                });
            });
            if ph.should_close() {
                self.loc_nghi.cho_quet = None;
            }
            return;
        }
        let Some(q) = &self.loc_nghi.quet else { return };
        let (n_trang, n_xoay) = self.loc_nghi.dem();
        let n_bo = self.loc_nghi.dem_bo();
        let ket_thuc = q.ket_thuc;
        let dang = ket_thuc.is_none();
        let da_dung = q.tien.giai_doan == GiaiDoan::DaDung;
        let xong_het = !dang && !da_dung;
        let tong = q.tien.tong_trang.max(1);
        let xong = (q.tien.da_quet + q.tien.dung_lai).min(tong);
        let phan = xong as f32 / tong as f32;
        let vi_tri = if dang && q.tien.tong_trang > 0 { self.vi_tri_quet(q) } else { None };
        let dong_tien = match (dang, vi_tri) {
            (true, Some((i, n, j))) => format!("file {i}/{n} · trang {j}"),
            _ => format!("{} / {} trang", so_nguyen(xong), so_nguyen(q.tien.tong_trang)),
        };
        let tieu_de = if dang {
            TIEU_DE_QUET.to_string()
        } else if da_dung {
            "Đã dừng Scan hướng".to_string()
        } else {
            format!("Xong: {} trang Nghi trắng · {} trang Nghi xoay", so_nguyen(n_trang), so_nguyen(n_xoay))
        };
        let dung_lai = q.tien.dung_lai;
        let loi: Vec<String> = q.tien.thong_bao_loi.iter().take(3).cloned().collect();
        let so_loi = q.tien.so_loi;
        let ten_file = vi_tri.and_then(|(i, _, _)| q.vao.get(i - 1)).and_then(|&v| self.ds.get(v)).and_then(|(n, _)| n.file_name()).map(|t| t.to_string_lossy().into_owned());
        let loc_moi = match self.loc_nghi.loc {
            BoLoc::NghiTrang => "Nghi trắng",
            BoLoc::NghiXoay => "Nghi xoay",
            BoLoc::TatCa => "",
        };
        let giay = ket_thuc.map(|d| d.as_secs_f32());
        let (mut dung, mut dong) = (false, false);
        let (nen_td, chu_td) = if xong_het { (NEN_QUET_XONG, XANH_XONG) } else { (Color32::WHITE, CHU) };
        let tieu_de = if xong_het { format!("✓ {tieu_de}") } else { tieu_de };
        let td = |ui: &mut egui::Ui| chu_tieu_de(ui, &tieu_de, chu_td);
        let ph = hop_xg(ctx, "xg_quet_huong", 460.0, CAO_TIEU_DE_HOP, nen_td, td, |ui| {
            egui::Frame::new().inner_margin(egui::Margin::symmetric(18, 16)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 9.0;
                // Thanh tiến độ 8 px bo 4: nền xám, xanh ngọc khi chạy, xanh lá khi xong
                let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 8.0), Sense::hover());
                ui.painter().rect_filled(r, 4.0, NEN_TIEN_DO);
                if phan > 0.0 {
                    let cat = ui.painter().with_clip_rect(Rect::from_min_size(r.min, egui::vec2(r.width() * phan, r.height())));
                    cat.rect_filled(r, 4.0, if xong_het { XANH_TIEN_DO_XONG } else { XANH_TIEN_DO });
                }
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(&dong_tien).font(font(tk::CHU_CO)).color(CHU));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.label(egui::RichText::new(format!("{}%", (phan * 100.0).round() as u32)).font(font(tk::CHU_CO)).color(CHU_PHU)));
                });
                // "Nghi trắng: **2** · Nghi xoay: **3** · Trắng (tự bỏ khi xuất): **1**" (+ dùng lại từ bộ nhớ)
                let mut job = egui::text::LayoutJob::default();
                let thuong = |m: Color32| egui::TextFormat::simple(font(tk::CHU_CO), m);
                let dam = |m: Color32| egui::TextFormat::simple(font_dam(tk::CHU_CO), m);
                for (i, (chu, so)) in [("Nghi trắng: ", n_trang), ("Nghi xoay: ", n_xoay), ("Trắng (tự bỏ khi xuất): ", n_bo)].into_iter().enumerate() {
                    if i > 0 {
                        job.append(" · ", 0.0, thuong(CHU));
                    }
                    job.append(chu, 0.0, thuong(CHU));
                    job.append(&so_nguyen(so), 0.0, dam(CHU));
                }
                if dung_lai > 0 {
                    job.append(" · ", 0.0, thuong(CHU));
                    job.append("dùng lại từ bộ nhớ: ", 0.0, thuong(CHU_PHU));
                    job.append(&so_nguyen(dung_lai), 0.0, dam(CHU_PHU));
                    job.append(" trang", 0.0, thuong(CHU_PHU));
                }
                ui.label(job);
                match (&ten_file, dang) {
                    (Some(t), true) => {
                        ui.label(egui::RichText::new(t).font(font(12.0)).color(CHU_PHU));
                    }
                    (_, false) => {
                        let mut chu = String::new();
                        if da_dung {
                            chu += "Giữ kết quả các trang đã quét. ";
                        }
                        if n_trang + n_xoay == 0 {
                            chu += "Không có trang nào cần duyệt. ";
                        } else if !loc_moi.is_empty() {
                            chu += &format!("Đã chuyển sang bộ lọc *{loc_moi}*. ");
                        }
                        if let Some(g) = giay {
                            chu += &format!("{} giây", format!("{g:.1}").replace('.', ","));
                        }
                        let mut job = egui::text::LayoutJob::default();
                        for (i, d) in chu.split('*').enumerate() {
                            job.append(d, 0.0, egui::TextFormat::simple(if i % 2 == 1 { font_dam(12.0) } else { font(12.0) }, CHU_PHU));
                        }
                        ui.label(job);
                    }
                    _ => {}
                }
                if so_loi > 0 {
                    ui.label(egui::RichText::new(format!("{} lỗi: {}", so_nguyen(so_loi), loi.join(" · "))).font(font(11.5)).color(tk::DO_NUT));
                }
            });
            chan_xg(ui, |ui| {
                if dang {
                    dung = nut_hop(ui, "Dừng", None).clicked();
                } else {
                    dong = nut_hop(ui, "Đóng", Some(tk::XANH)).clicked();
                }
            });
        });
        if ph.should_close() && !dang {
            dong = true;
        }
        if dang && (dung || ph.should_close()) {
            if let Some(q) = &self.loc_nghi.quet {
                q.phien.dung();
            }
        }
        if dong || (!dang && ctx.input(|i| i.key_pressed(egui::Key::Enter))) {
            self.loc_nghi.quet = None;
        }
    }

    // ---------------------------------------------------------------- AI layout

    /// Hộp "AI layout" khi chưa có mô hình: tải ngay tại chỗ (không nhảy sang Cấu hình); có mô hình thì bật AI layout.
    pub(super) fn hop_ai_layout(&mut self, ctx: &egui::Context) {
        use crate::chuc_nang::xoa_ghim::loi::mo_hinh::{self, TaiMoHinh, TrangThaiMoHinh};
        if !self.loc_nghi.hop_ai {
            return;
        }
        if mo_hinh::co_san() {
            self.bo.tm.tuy_chon.nhan_dien = true;
            self.bo.doi_chung();
            self.loc_nghi.hop_ai = false;
            self.mo_hinh = None;
            self.bao("Đã bật AI layout");
            return;
        }
        let tt = self.mo_hinh.as_ref().map_or(TrangThaiMoHinh::ChuaCo, |m| m.trang_thai());
        let (mut tai, mut huy) = (false, false);
        let ph = hop_xg(ctx, "xg_ai_layout", 440.0, CAO_TIEU_DE_HOP, Color32::WHITE, |ui| chu_tieu_de(ui, "AI layout — nhận diện khối chữ, bảng", CHU), |ui| {
            egui::Frame::new().inner_margin(egui::Margin { left: 18, right: 18, top: 16, bottom: 12 }).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                match &tt {
                    TrangThaiMoHinh::DangTai { da, tong } => {
                        let phan = *da as f32 / (*tong).max(1) as f32;
                        ui.label("Đang tải mô hình AI…");
                        ui.add(egui::ProgressBar::new(phan).desired_width(ui.available_width()).desired_height(8.0).fill(tk::XANH).corner_radius(4));
                        ui.label(egui::RichText::new(format!("{}% · xong sẽ tự bật AI layout", (phan * 100.0).round() as u32)).size(12.0).color(CHU_PHU));
                    }
                    TrangThaiMoHinh::KiemTra => {
                        ui.label("Đang kiểm tra tệp mô hình (SHA-256)…");
                    }
                    TrangThaiMoHinh::Loi(e) => {
                        ui.label(egui::RichText::new(e.as_str()).color(tk::DO_NUT));
                        tai = nut_hop(ui, "Tải lại mô hình (37,5 MB)", Some(tk::XANH)).clicked();
                    }
                    TrangThaiMoHinh::ChuaCo | TrangThaiMoHinh::SanSang => {
                        ui.label("Chưa có mô hình AI trên máy — cần tải 1 lần.");
                        tai = nut_hop(ui, "Tải mô hình (37,5 MB)", Some(tk::XANH)).clicked();
                    }
                }
            });
            chan_xg(ui, |ui| {
                huy = nut_hop(ui, "Huỷ", None).clicked();
            });
        });
        if tai {
            let c = ctx.clone();
            self.mo_hinh = Some(TaiMoHinh::tai(move || c.request_repaint()));
        }
        if huy || ph.should_close() {
            if let Some(m) = &self.mo_hinh {
                m.huy();
            }
            self.loc_nghi.hop_ai = false;
        }
        if self.mo_hinh.as_ref().is_some_and(|m| !m.xong()) {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
    }

    // ---------------------------------------------------------------- duyệt

    /// Áp các lệnh (đã gom theo file) rồi ghi kho. `sang_ke`: chọn trang còn cờ kế tiếp sau khi áp.
    fn ap_lenh(&mut self, ds: Vec<(usize, Lenh)>, sang_ke: bool) {
        if ds.is_empty() {
            return;
        }
        let truoc = self.loc_nghi.thu_tu.clone();
        let da_ap: Vec<u32> = ds.iter().map(|(v, l)| khoa(*v, l.trang())).collect();
        let luc = crate::chung::moc_sua::bay_gio_ms();
        let mut buoc = BuocDuyet { trang: da_ap.clone(), ..Default::default() };
        for (vao, lenh) in nhom_theo_file(ds) {
            let Some(fi) = self.loc_nghi.files.iter().position(|f| f.vao == vao) else { continue };
            let mut tt = self.thao_tac_rieng_ghi(vao);
            buoc.file.push((vao, self.loc_nghi.files[fi].duyet.clone(), tt.clone()));
            let mut quyet = Vec::new();
            for l in lenh {
                match l {
                    Lenh::Q(q) => quyet.push(q),
                    Lenh::XoayThu { trang, goc } => {
                        quet::xoay_thu(&mut tt, trang, goc);
                    }
                }
            }
            let ch = self.loc_nghi.ch.clone();
            let f = &mut self.loc_nghi.files[fi];
            let duyet_cu = f.duyet.clone();
            quet::ap_quyet_dinh(&mut f.duyet, &mut tt, &quyet, luc);
            f.nhom = quet::phan_nhom(&f.ket_qua, &f.duyet, &ch);
            self.luu_duyet(fi, tt, luc, Some(duyet_cu));
        }
        self.loc_nghi.lich_su.push(buoc);
        if self.loc_nghi.lich_su.len() > BUOC_HOAN_TAC {
            self.loc_nghi.lich_su.remove(0);
        }
        self.hoan_tat_duyet(&truoc, &da_ap, sang_ke);
    }

    /// Thao tác riêng của file `vao` (file đang xem: bản đang sửa; file khác: đọc từ kho).
    fn thao_tac_rieng_ghi(&self, vao: usize) -> Vec<ThaoTac> {
        if vao == self.chon {
            return self.bo.vf.thao_tac.clone();
        }
        let Some(id) = self.loc_nghi.file(vao).map(|f| f.id) else { return Vec::new() };
        kho_xg::doc_vung_file(&mut kho_xg::kho(), id).map(|v| v.thao_tac).unwrap_or_default()
    }

    /// Ghi duyệt của file `fi` + thao tác riêng `tt` xuống kho (file đang xem: qua `BoVung`, ghi theo nhịp thường).
    /// `duyet_cu` = duyệt trước quyết định: file đang xem ghi thêm bước hoàn tác của màn chính (Ctrl+Z trả lại cả thao
    /// tác riêng lẫn duyệt); `None` khi chính lịch sử duyệt đang hoàn tác.
    fn luu_duyet(&mut self, fi: usize, tt: Vec<ThaoTac>, luc: u64, duyet_cu: Option<DuyetFile>) {
        let (vao, id) = (self.loc_nghi.files[fi].vao, self.loc_nghi.files[fi].id);
        if vao == self.chon {
            match duyet_cu {
                Some(d) => self.bo.ghi_buoc_duyet(d),
                None => self.bo.bo_buoc_duyet_cuoi(),
            }
        }
        let mut k = kho_xg::kho();
        kho_xg::ghi_duyet(&mut k, id, &self.loc_nghi.files[fi].duyet);
        if vao != self.chon {
            let mut vf = kho_xg::doc_vung_file(&mut k, id).unwrap_or_default();
            if vf.thao_tac != tt {
                vf.thao_tac = tt.clone();
                vf.luc = luc;
                kho_xg::ghi_vung_file(&mut k, id, &vf);
            }
        }
        if let Err(e) = k.day() {
            self.loi = Some(format!("Chưa lưu được kết quả duyệt: {e}"));
        }
        drop(k);
        if vao == self.chon {
            self.bo.thay_thao_tac_rieng(tt);
        } else if let Some(t) = self.tinh_trang.get_mut(vao) {
            t.thao_tac = tt;
        }
    }

    /// Sau khi áp: dựng lại danh sách, chọn trang kế, cập nhật hộp phóng to, đọc lại trạng thái file (mã cấu hình, số
    /// trang bỏ) và xin luồng nền xác nhận.
    fn hoan_tat_duyet(&mut self, truoc: &[u32], da_ap: &[u32], sang_ke: bool) {
        self.loc_nghi.xay_ds();
        if sang_ke {
            let ke = self.loc_nghi.chon_ke(truoc, da_ap);
            if let Some(p) = &mut self.phong_to {
                match ke {
                    Some(k) => p.k = k,
                    None => self.phong_to = None,
                }
            }
        }
        self.doc_trang_thai();
        self.loc_nghi.nhan = None;
        self.loc_nghi.can_doc = true;
    }

    /// Hoàn tác của màn chính (Ctrl+Z, nút Hoàn tác, menu chuột phải). Bước do duyệt Nghi tạo trả lại cả thao tác riêng
    /// lẫn duyệt: trang đã xác nhận xoay mà bị hoàn tác xoay thì quay về hàng Nghi xoay.
    pub(super) fn hoan_tac_chinh(&mut self) -> bool {
        let ok = self.bo.hoan_tac();
        if let Some(duyet) = self.bo.lay_duyet_khoi_phuc() {
            self.khoi_phuc_duyet(duyet);
        }
        ok
    }

    /// Đặt lại duyệt của file đang xem (sau hoàn tác của màn chính): bộ nhớ, kho, nhóm Nghi.
    fn khoi_phuc_duyet(&mut self, duyet: DuyetFile) {
        let Some(fi) = self.loc_nghi.files.iter().position(|f| f.vao == self.chon) else { return };
        let truoc = self.loc_nghi.thu_tu.clone();
        let ch = self.loc_nghi.ch.clone();
        let f = &mut self.loc_nghi.files[fi];
        f.duyet = duyet;
        f.nhom = quet::phan_nhom(&f.ket_qua, &f.duyet, &ch);
        let mut k = kho_xg::kho();
        kho_xg::ghi_duyet(&mut k, f.id, &f.duyet);
        if let Err(e) = k.day() {
            self.loi = Some(format!("Chưa lưu được kết quả duyệt: {e}"));
        }
        drop(k);
        self.hoan_tat_duyet(&truoc, &[], false);
    }

    /// Hoàn tác lần duyệt gần nhất của bộ lọc.
    fn hoan_tac_duyet(&mut self) {
        let Some(buoc) = self.loc_nghi.lich_su.pop() else {
            self.bao("Không còn bước duyệt để hoàn tác");
            return;
        };
        let truoc = self.loc_nghi.thu_tu.clone();
        let luc = crate::chung::moc_sua::bay_gio_ms();
        for (vao, duyet, tt) in buoc.file {
            let Some(fi) = self.loc_nghi.files.iter().position(|f| f.vao == vao) else { continue };
            let ch = self.loc_nghi.ch.clone();
            let f = &mut self.loc_nghi.files[fi];
            f.duyet = duyet;
            f.nhom = quet::phan_nhom(&f.ket_qua, &f.duyet, &ch);
            self.luu_duyet(fi, tt, luc, None);
        }
        self.hoan_tat_duyet(&truoc, &[], false);
        // Chọn lại các trang vừa hoàn tác (những trang quay về bộ lọc)
        let ks: Vec<u32> = buoc.trang.into_iter().filter(|k| self.loc_nghi.thu_tu.contains(k)).collect();
        if let Some(&dau) = ks.first() {
            self.loc_nghi.chon.chon_rieng(dau);
            for &k in &ks[1..] {
                self.loc_nghi.chon.dao_tieu_diem_k(k);
            }
            self.loc_nghi.chon.tieu_diem = Some(dau);
            self.loc_nghi.cuon_toi = Some(dau);
            if let Some(p) = &mut self.phong_to {
                p.k = dau;
            }
        }
    }

    /// Áp 1 việc của thanh hỏi / phím / hộp phóng to.
    pub(super) fn ap_viec_nghi(&mut self, v: ViecNghi) {
        let muc = self.muc_dang_duyet(self.phong_to.is_some());
        match v {
            ViecNghi::ChonNhan(n) => self.loc_nghi.chon_nhan = n,
            ViecNghi::Xong => {
                let n = self.loc_nghi.chon_nhan;
                let ds: Vec<(usize, Lenh)> = muc.iter().filter(|m| m.nghi_trang.is_some()).map(|m| (m.vao, Lenh::Q(QuyetDinh::GanNhan { trang: m.trang, nhan: Some(n) }))).collect();
                if let Some(m) = muc.first().filter(|_| !ds.is_empty()) {
                    let chu = if muc.len() == 1 { self.ten_trang_nghi(m.vao, m.trang) } else { format!("{} trang", muc.len()) };
                    self.bao(format!("{chu}: {}", if n == NhanDuyet::Trang { "Trắng — bỏ khi xuất" } else { "Nội dung — giữ" }));
                }
                self.ap_lenh(ds, true);
            }
            ViecNghi::XoayThu => {
                let ds = muc.iter().filter_map(|m| m.nghi_xoay.map(|(goc, _)| (m.vao, Lenh::XoayThu { trang: m.trang, goc }))).collect();
                self.ap_lenh(ds, false);
            }
            ViecNghi::XacNhanXoay => {
                let ds = muc.iter().filter(|m| m.nghi_xoay.is_some()).map(|m| (m.vao, Lenh::Q(QuyetDinh::GiuHuong { trang: m.trang }))).collect();
                self.ap_lenh(ds, true);
            }
            ViecNghi::XoayTay(d) => {
                let ds = muc.iter().map(|m| (m.vao, Lenh::XoayThu { trang: m.trang, goc: (self.xoay_hien(m.vao, m.trang) as i16 + d).rem_euclid(360) as u16 })).collect();
                self.ap_lenh(ds, false);
            }
            ViecNghi::VeNhuCu => {
                let ds = muc.iter().filter(|m| m.nghi_xoay.is_some()).map(|m| (m.vao, Lenh::Q(QuyetDinh::VeNhuCu { trang: m.trang }))).collect();
                self.ap_lenh(ds, false);
            }
            ViecNghi::HoanTac => self.hoan_tac_duyet(),
            ViecNghi::MoPhongTo(k) => self.mo_phong_to(k),
            ViecNghi::DoiCoAnh(d) => {
                let l = &mut self.loc_nghi;
                l.co_anh = (l.co_anh + d as f32 * BUOC_CO_ANH).clamp(CO_ANH_MIN, CO_ANH_MAX);
            }
        }
    }

    /// Enter ở Nghi xoay: lần đầu xoay thử, khi mọi trang đang duyệt đã chỉnh thì xác nhận.
    fn viec_enter(&self, trong_hop: bool) -> Option<ViecNghi> {
        let muc = self.muc_dang_duyet(trong_hop);
        if muc.is_empty() {
            return None;
        }
        Some(match self.loc_nghi.loc {
            BoLoc::NghiTrang => ViecNghi::Xong,
            _ if muc.iter().all(|m| self.da_chinh(m.vao, m.trang)) => ViecNghi::XacNhanXoay,
            _ => ViecNghi::XoayThu,
        })
    }

    /// Phím duyệt dùng chung cho lưới và hộp phóng to: B / C (nhãn · về như cũ), Enter, R / Shift+R, Ctrl+Z.
    pub(super) fn phim_duyet(&self, ctx: &egui::Context, trong_hop: bool) -> Vec<ViecNghi> {
        use egui::Key;
        let (b, c, enter, r, hoan_tac) = ctx.input(|i| {
            let m = i.modifiers;
            let chi = !m.command && !m.alt;
            (
                i.key_pressed(Key::B) && chi,
                i.key_pressed(Key::C) && chi,
                i.key_pressed(Key::Enter) && !m.command,
                (i.key_pressed(Key::R) && chi).then_some(if m.shift { 180 } else { 90 }),
                m.command && !m.shift && i.key_pressed(Key::Z),
            )
        });
        let mut viec = Vec::new();
        match self.loc_nghi.loc {
            BoLoc::NghiTrang => {
                if b {
                    viec.push(ViecNghi::ChonNhan(NhanDuyet::Trang));
                }
                if c {
                    viec.push(ViecNghi::ChonNhan(NhanDuyet::NoiDung));
                }
            }
            BoLoc::NghiXoay => {
                if c {
                    viec.push(ViecNghi::VeNhuCu);
                }
                if let Some(d) = r {
                    viec.push(ViecNghi::XoayTay(d));
                }
            }
            BoLoc::TatCa => {}
        }
        if enter {
            viec.extend(self.viec_enter(trong_hop));
        }
        if hoan_tac {
            viec.push(ViecNghi::HoanTac);
        }
        viec
    }

    /// Phím của màn khi đang ở bộ lọc Nghi (lưới): di chuyển ← → ↑ ↓ Home End PageUp PageDown, Space xem lớn, Ctrl+A,
    /// Esc bỏ chọn, + − cỡ ảnh, F1, Ctrl+O; cộng phím duyệt.
    pub(super) fn phim_nghi(&mut self, ctx: &egui::Context) {
        use egui::Key;
        let (di_chuyen, phu, space, chon_het, esc, to, nho, f1, mo_file, mo_tm) = ctx.input(|i| {
            let m = i.modifiers;
            let p = PhimPhu { ctrl: m.command, shift: m.shift };
            let h = self.loc_nghi.so_hang_nhin;
            let di = [(Key::ArrowLeft, PhimDiChuyen::Trai), (Key::ArrowRight, PhimDiChuyen::Phai), (Key::ArrowUp, PhimDiChuyen::Len), (Key::ArrowDown, PhimDiChuyen::Xuong), (Key::Home, PhimDiChuyen::DauDs), (Key::End, PhimDiChuyen::CuoiDs), (Key::PageUp, PhimDiChuyen::TrangTruoc(h)), (Key::PageDown, PhimDiChuyen::TrangSau(h))]
                .into_iter()
                .find(|(k, _)| i.key_pressed(*k))
                .map(|(_, d)| d);
            (
                di,
                p,
                i.key_pressed(Key::Space),
                m.command && i.key_pressed(Key::A),
                i.key_pressed(Key::Escape),
                i.key_pressed(Key::Plus) || (i.key_pressed(Key::Equals) && m.shift),
                i.key_pressed(Key::Minus) && !m.command,
                i.key_pressed(Key::F1),
                m.command && !m.shift && i.key_pressed(Key::O),
                m.command && m.shift && i.key_pressed(Key::O),
            )
        });
        if let Some(d) = di_chuyen {
            let (thu_tu, so_cot) = (self.loc_nghi.thu_tu.clone(), self.loc_nghi.so_cot);
            if let Some(k) = self.loc_nghi.chon.phim(d, phu, &thu_tu, so_cot) {
                self.loc_nghi.cuon_toi = Some(k);
                self.loc_nghi.chon_nhan = NhanDuyet::Trang;
            }
        }
        if chon_het {
            let thu_tu = self.loc_nghi.thu_tu.clone();
            self.loc_nghi.chon.chon_tat(&thu_tu);
        }
        if esc {
            self.loc_nghi.chon.bo_het();
        }
        if space {
            if let Some(k) = self.muc_dang_duyet(false).first().map(MucNghi::khoa) {
                self.mo_phong_to(k);
            }
        }
        for v in self.phim_duyet(ctx, false) {
            self.ap_viec_nghi(v);
        }
        if to {
            self.ap_viec_nghi(ViecNghi::DoiCoAnh(1));
        }
        if nho {
            self.ap_viec_nghi(ViecNghi::DoiCoAnh(-1));
        }
        if f1 {
            self.tro_giup = true;
        }
        if mo_file {
            self.chon_file_pdf();
        }
        if mo_tm {
            self.chon_thu_muc();
        }
    }

    // ---------------------------------------------------------------- ảnh nhỏ cho lưới / hộp phóng to

    /// Đảm bảo có bộ vẽ ảnh nhỏ cho các file hiện có (dựng lại khi danh sách file đổi).
    pub(super) fn bao_dam_anh(&mut self, ctx: &egui::Context) {
        if self.loc_nghi.anh.is_none() || self.loc_nghi.anh_so_file != self.ds.len() {
            let pdf: Vec<PathBuf> = self.ds.iter().map(|(n, _)| n.clone()).collect();
            self.loc_nghi.anh_so_file = pdf.len();
            self.loc_nghi.anh = Some(AnhNho::moi(pdf, 2, ctx.clone()));
        }
    }

    /// Cuối mỗi khung hình: nhận ảnh về và gửi 1 lần danh sách ô đang cần (lưới + hộp phóng to), hộp phóng to trước.
    pub(super) fn day_yeu_cau_anh(&mut self, ctx: &egui::Context) {
        let yeu = std::mem::take(&mut self.loc_nghi.cho_yeu_cau);
        if let Some(a) = &mut self.loc_nghi.anh {
            a.nhan_anh(ctx);
            if !yeu.is_empty() || self.loc_nghi.loc == BoLoc::TatCa {
                a.yeu_cau(yeu);
            }
        }
    }

    /// Chọn riêng ô `k` ở lưới Nghi và cuộn tới đó.
    pub(super) fn chon_o_nghi(&mut self, k: u32) {
        self.loc_nghi.chon.chon_rieng(k);
        self.loc_nghi.cuon_toi = Some(k);
        self.loc_nghi.chon_nhan = NhanDuyet::Trang;
    }

    /// File trên đĩa đổi (Ghi đè xong): bỏ ảnh đã nạp và đọc lại dữ liệu Nghi.
    pub(super) fn lam_moi_nghi(&mut self) {
        self.loc_nghi.anh = None;
        self.loc_nghi.can_doc = true;
    }

    // ---------------------------------------------------------------- tab lọc + tiêu đề

    /// Tab lọc rộng đúng `o` (bằng cột trang thu nhỏ): tên bộ lọc đang chọn + ▾; menu: Tất cả (x/y) · vạch · Nghi trắng
    /// (N) · Nghi xoay (N) — mờ khi chưa Scan hướng.
    pub(super) fn tab_loc_xg(&mut self, ui: &mut egui::Ui, o: Rect) {
        if self.ds.is_empty() {
            return;
        }
        let xy = format!("Tất cả ({}/{})", self.chon + 1, self.ds.len());
        let (n_trang, n_xoay) = self.loc_nghi.dem();
        let da_quet = self.loc_nghi.da_quet;
        let loc = if self.loc_nghi.dang_nghi() { self.loc_nghi.loc } else { BoLoc::TatCa };
        let chu = match loc {
            BoLoc::TatCa => xy.clone(),
            BoLoc::NghiTrang => format!("Nghi trắng ({})", so_nguyen(n_trang)),
            BoLoc::NghiXoay => format!("Nghi xoay ({})", so_nguyen(n_xoay)),
        };
        // `.tabLocNut` rộng 150, cao hết phần trong của tiêu đề (trừ viền dưới 1 px)
        let o = o.with_max_y(o.bottom() - 1.0);
        let ph = ui.interact(o, ui.scope_id().with("xg_tab_loc"), Sense::click());
        ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, chu.clone()));
        // Như prototype: luôn nền xanh nhạt + gạch dưới trong 2 px, chữ đậm 12.5, đệm 0 8 0 10, caret 8 px
        let p = ui.painter();
        p.rect_filled(o, 0.0, NEN_TAB_CHON);
        p.rect_filled(Rect::from_min_max(egui::pos2(o.left(), o.bottom() - 2.0), o.max), 0.0, VIEN_TAB_CHON);
        let rong_chu = (o.width() - 10.0 - 8.0 - 8.0 - 6.0).max(0.0);
        let mut job = egui::text::LayoutJob::simple_singleline(chu.clone(), font_dam(tk::CHU_CO), CHU);
        job.wrap = egui::text::TextWrapping::truncate_at_width(rong_chu);
        let g = p.layout_job(job);
        p.galley(egui::pos2(o.left() + 10.0, o.center().y - g.size().y / 2.0), g, CHU);
        super::icon_svg::ve(ui, Rect::from_center_size(egui::pos2(o.right() - 8.0 - 4.0, o.center().y), egui::vec2(8.0, 8.0)), "caret", None);
        let mut chon_moi = None;
        egui::Popup::menu(&ph).style(super::widget::kieu_drop).show(|ui| {
            // Như prototype: cột ký hiệu 24 px #6b7280 (▤ · □? · ⟳?), mục đang chọn đậm xanh
            let muc = [
                (BoLoc::TatCa, "▤", xy.clone(), true, false),
                (BoLoc::NghiTrang, "□?", format!("Nghi trắng ({})", so_nguyen(n_trang)), da_quet, true),
                (BoLoc::NghiXoay, "⟳?", format!("Nghi xoay ({})", so_nguyen(n_xoay)), da_quet, false),
            ];
            for (l, ky_hieu, ten, bat, ngan) in muc {
                if ngan {
                    super::widget::vach_drop(ui);
                }
                let r = muc_loc(ui, ky_hieu, &ten, loc == l, bat);
                if !bat {
                    r.on_disabled_hover_text("Bấm Scan hướng để quét");
                } else if r.clicked() {
                    chon_moi = Some(l);
                    ui.close();
                }
            }
        });
        if let Some(l) = chon_moi {
            self.dat_loc(l);
        }
    }

    /// Tiêu đề khi ở bộ lọc Nghi: tab lọc · khoảng giãn · ("n trang đang chọn · ") "cỡ ảnh" · − +.
    pub(super) fn tieu_de_nghi(&mut self, ui: &mut egui::Ui, o: Rect) {
        let p = ui.painter();
        p.rect_filled(o, 0.0, tk::NEN_TIEU_DE_KHUNG);
        p.hline(o.x_range(), o.bottom() - 0.5, Stroke::new(1.0, tk::VIEN_KHUNG));
        let rong_tab = tk::RONG_COT_NHO;
        self.tab_loc_xg(ui, Rect::from_min_size(o.min, egui::vec2(rong_tab, o.height())));
        let so_chon = self.loc_nghi.chon.so_luong();
        let mut doi = None;
        // Nút `.ibtn.sm` 22×22 có viền, cách nhau 6, lề phải 8
        let x_phai = o.right() - 8.0;
        for (i, (chu, d, tip)) in [("+", 1i8, "Ảnh lớn hơn (Ctrl + cuộn)"), ("−", -1i8, "Ảnh nhỏ hơn (Ctrl + cuộn)")].into_iter().enumerate() {
            let r = Rect::from_min_size(egui::pos2(x_phai - 22.0 - i as f32 * 28.0, o.center().y - 11.0), egui::vec2(22.0, 22.0));
            let bat = if d > 0 { self.loc_nghi.co_anh < CO_ANH_MAX } else { self.loc_nghi.co_anh > CO_ANH_MIN };
            let ph = ui.interact(r, ui.scope_id().with(("xg_co_anh", d)), if bat { Sense::click() } else { Sense::hover() });
            ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, bat, if d > 0 { "Ảnh lớn hơn" } else { "Ảnh nhỏ hơn" }));
            let mo = if bat { 1.0 } else { 0.45 };
            let nen = if bat && ph.hovered() { NEN_NUT_SM_HOVER } else { NEN_NUT_SM };
            ui.painter().rect(r, 3.0, nen.gamma_multiply(mo), Stroke::new(1.0, VIEN_NUT_SM.gamma_multiply(mo)), StrokeKind::Inside);
            ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, chu, font(tk::CHU_CO), CHU.gamma_multiply(mo));
            if ph.on_hover_text(tip).clicked() {
                doi = Some(d);
            }
        }
        let mut chu = String::new();
        if so_chon > 1 {
            chu += &format!("{} trang đang chọn · ", so_nguyen(so_chon));
        }
        chu += "cỡ ảnh";
        ui.painter().text(egui::pos2(x_phai - 2.0 * 22.0 - 6.0 - 6.0, o.center().y), egui::Align2::RIGHT_CENTER, chu, font(tk::CHU_NHO), CHU_PHU);
        if let Some(d) = doi {
            self.ap_viec_nghi(ViecNghi::DoiCoAnh(d));
        }
    }

    // ---------------------------------------------------------------- thanh hỏi + lưới

    /// Thanh hỏi duyệt (`trong_hop`: ở hộp phóng to, nhắc tên trang như Tách). Trả bề rộng nội dung thanh (0 khi
    /// không vẽ) để hộp phóng to nở theo thanh như prototype.
    pub(super) fn thanh_hoi_xg(&self, ui: &mut egui::Ui, trong_hop: bool, viec: &mut Vec<ViecNghi>) -> f32 {
        let muc = self.muc_dang_duyet(trong_hop);
        let Some(dau) = muc.first() else { return 0.0 };
        let ten = self.ten_trang_nghi(dau.vao, dau.trang);
        let (n_trang, n_xoay) = self.loc_nghi.dem();
        let chu = |ui: &mut egui::Ui, t: String| {
            ui.label(egui::RichText::new(t).font(font(CO_CHU_HOI)).color(CHU));
        };
        let phu = |ui: &mut egui::Ui, t: String| {
            ui.label(egui::RichText::new(t).font(font(CO_CHU_HOI)).color(CHU_HOI_PHU));
        };
        let mut rong = 0.0;
        // Thanh cao 32 = đệm 4 + nút 24 + đệm 4
        ui.scope(|ui| {
            ui.spacing_mut().interact_size.y = 24.0;
            match self.loc_nghi.loc {
                BoLoc::NghiTrang => thanh_hoi(ui, NEN_HOI_NGHI_TRANG, |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let x0 = ui.cursor().left();
                    chu(ui, if muc.len() == 1 { format!("Trang {ten} gán nhãn:") } else { format!("{} trang gán nhãn:", muc.len()) });
                    for (n, t) in [(NhanDuyet::Trang, "Trắng (B)"), (NhanDuyet::NoiDung, "Nội dung (C)")] {
                        if nut_hoi(ui, t, n == self.loc_nghi.chon_nhan).on_hover_text("Chọn nhãn thật của trang, rồi Xong / Enter").clicked() {
                            viec.push(ViecNghi::ChonNhan(n));
                        }
                    }
                    if nut_hoi(ui, "Xong (Enter)", false).on_hover_text("Áp nhãn đang chọn, bỏ cờ nghi, sang trang nghi kế").clicked() {
                        viec.push(ViecNghi::Xong);
                    }
                    phu(ui, format!("còn {} trang", so_nguyen(n_trang)));
                    rong = ui.min_rect().right() - x0;
                }),
                BoLoc::NghiXoay => {
                    let da_chinh = muc.iter().all(|m| self.da_chinh(m.vao, m.trang));
                    thanh_hoi(ui, NEN_HOI_NGHI_XOAY, |ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let x0 = ui.cursor().left();
                        chu(ui, if muc.len() == 1 { format!("Trang {ten} xoay {}°:", dau.nghi_xoay.map_or(0, |x| x.0)) } else { format!("{} trang xoay:", muc.len()) });
                        let (t1, t2) = if da_chinh { ("1. Xoay thử", "2. Đúng rồi, tiếp (Enter)") } else { ("1. Xoay thử (Enter)", "2. Đúng rồi, tiếp") };
                        if nut_hoi(ui, t1, !da_chinh).clicked() {
                            viec.push(ViecNghi::XoayThu);
                        }
                        chu(ui, "→".into());
                        if nut_hoi(ui, t2, da_chinh).clicked() {
                            viec.push(ViecNghi::XacNhanXoay);
                        }
                        phu(ui, format!("R xoay tay · C về như cũ · còn {} trang", so_nguyen(n_xoay)));
                        rong = ui.min_rect().right() - x0;
                    });
                }
                BoLoc::TatCa => {}
            }
        });
        rong
    }

    /// Thân khung ở bộ lọc Nghi (thay Gốc | Đích): thanh hỏi + lưới các trang còn cờ.
    pub(super) fn khung_nghi(&mut self, ui: &mut egui::Ui, than: Rect) {
        let ctx = ui.ctx().clone();
        self.bao_dam_anh(&ctx);
        let mut viec: Vec<ViecNghi> = Vec::new();
        let mut con = ui.new_child(egui::UiBuilder::new().max_rect(than).layout(egui::Layout::top_down(egui::Align::Min)));
        con.set_clip_rect(than.intersect(ui.clip_rect()));
        con.spacing_mut().item_spacing.y = 0.0;
        self.thanh_hoi_xg(&mut con, false, &mut viec);
        let vung = con.available_rect_before_wrap();
        self.luoi_nghi(&mut con, vung, &ctx, &mut viec);
        for v in viec {
            self.ap_viec_nghi(v);
        }
    }

    fn luoi_nghi(&mut self, ui: &mut egui::Ui, vung: Rect, ctx: &egui::Context, viec: &mut Vec<ViecNghi>) {
        if self.loc_nghi.ds.is_empty() {
            self.loc_nghi.o_man.clear();
            let ten = if self.loc_nghi.loc == BoLoc::NghiTrang { "Nghi trắng" } else { "Nghi xoay" };
            // Như `.nxRong`: đệm trên 80 (sau lề lưới 16), chữ 15 đậm xanh lá + ✓, dòng phụ 12 xám, khe 8
            let mut c = ui.new_child(egui::UiBuilder::new().max_rect(vung).layout(egui::Layout::top_down(egui::Align::Center)));
            c.spacing_mut().item_spacing.y = 8.0;
            c.add_space(LE + 80.0);
            c.label(egui::RichText::new(format!("Không còn trang {ten} ✓")).font(font_dam(15.0)).color(XANH_XONG));
            c.vertical_centered(|ui| ui.label(egui::RichText::new("Chọn bộ lọc khác ở tab lọc (đầu trái)").font(font(12.0)).color(CHU_PHU)));
            return;
        }
        // Ctrl + cuộn (chụm 2 ngón) đổi cỡ ảnh
        if ui.rect_contains_pointer(vung) {
            let z = ctx.input(|i| i.zoom_delta());
            if z > 1.05 {
                viec.push(ViecNghi::DoiCoAnh(1));
            } else if z < 0.95 {
                viec.push(ViecNghi::DoiCoAnh(-1));
            }
        }
        let co = self.loc_nghi.co_anh;
        // Ô = đệm 8 · ảnh vuông `co` · khe 6 · tên · đệm 8; ô lưới chỉ tính bề ngang ảnh, nền ô trải hết cột
        let cao_o = DEM_O + co + KHE_TEN + CAO_TEN + DEM_O;
        let nghi_trang = self.loc_nghi.loc == BoLoc::NghiTrang;
        let ppp = ctx.pixels_per_point();
        let bac = bac_cho(co * ppp).min(3);
        let mut chon = std::mem::take(&mut self.loc_nghi.chon);
        let thu_tu = std::mem::take(&mut self.loc_nghi.thu_tu);
        let ds = std::mem::take(&mut self.loc_nghi.ds);
        let mut anh = self.loc_nghi.anh.take();
        let mut keo_tu = self.loc_nghi.keo_tu;
        let mut cuon_toi = self.loc_nghi.cuon_toi.take();
        let mut yeu: Vec<YeuCau> = Vec::new();
        let (mut so_cot, mut so_hang_nhin) = (1, 1);
        let mut bam_o: Option<u32> = None;
        let mut o_man: Vec<(u32, Rect)> = Vec::new();
        let n = ds.len();
        let mut con = ui.new_child(egui::UiBuilder::new().max_rect(vung).layout(egui::Layout::top_down(egui::Align::Min)));
        con.set_clip_rect(vung.intersect(ui.clip_rect()));
        egui::ScrollArea::vertical().id_salt("xg_luoi_nghi").auto_shrink(false).show_viewport(&mut con, |ui, vp| {
            let rong = ui.available_width();
            let mut bc = BoCucLuoi::deu(rong - 2.0 * LE, co, cao_o, 0.0, KHE_X, KHE_Y);
            bc.le_trai += LE;
            so_cot = bc.so_cot;
            let rong_cot = bc.rong_o + bc.khe_x - KHE_X;
            ui.set_min_size(egui::vec2(rong, bc.so_hang(n) as f32 * bc.cao_hang() - KHE_Y + 2.0 * LE));
            let goc = ui.max_rect().min + egui::vec2(0.0, LE);
            let vung_nhin = Rect::from_min_size(ui.max_rect().min + vp.min.to_vec2(), vp.size());
            so_hang_nhin = ((vp.height() / bc.cao_hang()).floor() as usize).max(1);
            let phan_hoi = ui.interact(vung_nhin, ui.scope_id().with("luoi_nghi"), Sense::click_and_drag());
            let ChuotLuoi { hover, nhan, .. } = chuot_luoi(ui, &phan_hoi, &bc, goc, vung_nhin, &thu_tu, &mut chon, &mut keo_tu);
            if nhan {
                bam_o = hover;
            }
            if let Some(k) = cuon_toi.take() {
                if let Some(i) = thu_tu.iter().position(|&x| x == k) {
                    let r = Rect::from_min_size(goc + egui::Vec2::from(bc.goc_o(i)), egui::vec2(co, cao_o));
                    ui.scroll_to_rect(r, None);
                }
            }
            let hang_dau = ((vp.min.y - LE) / bc.cao_hang()).floor().max(0.0) as usize;
            let hang_cuoi = ((vp.max.y / bc.cao_hang()).ceil() as usize).min(bc.so_hang(n));
            let painter = ui.painter_at(vung_nhin);
            let chu_nho = font(tk::CHU_NHO);
            for hang in hang_dau..hang_cuoi {
                for cot in 0..bc.so_cot {
                    let i = hang * bc.so_cot + cot;
                    if i >= n {
                        break;
                    }
                    let (m, k) = (ds[i], thu_tu[i]);
                    let o = Rect::from_min_size(goc + egui::Vec2::from(bc.goc_o(i)), egui::vec2(co, cao_o));
                    o_man.push((k, o));
                    let o_nen = Rect::from_center_size(o.center(), egui::vec2(rong_cot, o.height()));
                    if chon.co(k) {
                        painter.rect_filled(o_nen, 6.0, NEN_O_CHON);
                    } else if hover == Some(k) {
                        painter.rect_filled(o_nen, 6.0, NEN_O_HOVER);
                    }
                    if chon.tieu_diem == Some(k) {
                        painter.rect_stroke(o_nen, 6.0, Stroke::new(2.0, VONG_DANG_DUYET), StrokeKind::Outside);
                    }
                    let hop = o_anh(o, co);
                    let khoa_anh = KhoaAnh { trang: k, bac };
                    let tex = anh.as_mut().and_then(|a| {
                        if !a.co(&khoa_anh) {
                            yeu.push(YeuCau { khoa: khoa_anh, file: m.vao, so: m.trang as usize + 1 });
                        }
                        a.lay(k, bac)
                    });
                    let goc_xoay = self.xoay_hien(m.vao, m.trang);
                    let mau = if nghi_trang { VANG } else { CAM_NGHI };
                    let o_trang = Rect::from_center_size(hop.center(), hop.size() * TI_LE_TRANG);
                    let anh_r = match &tex {
                        Some(t) => {
                            let [w, h] = t.size().map(|x| x as f32);
                            let (w, h) = if goc_xoay % 180 == 90 { (h, w) } else { (w, h) };
                            let ty = (o_trang.width() / w).min(o_trang.height() / h);
                            painter.add(BONG_TRANG.as_shape(Rect::from_center_size(o_trang.center(), egui::vec2(w * ty, h * ty)), 0.0));
                            anh_nho::ve_xoay(&painter, o_trang, t, goc_xoay)
                        }
                        None => {
                            let r = Rect::from_center_size(o_trang.center(), egui::vec2(o_trang.width() * 595.0 / 842.0, o_trang.height()));
                            painter.rect_filled(r, 0.0, Color32::from_rgb(0xE6, 0xE6, 0xE6));
                            r
                        }
                    };
                    // Viền đứt 1.5 thụt ra ngoài trang 2 px
                    ve_net_dut(&painter, anh_r.expand(2.0 + 0.75), Stroke::new(1.5, mau), 4.0);
                    // Nhãn góc `.nxGoc`: góc trên phải ô ảnh (3, 3), chữ 600 11/15, đệm ngang 4, bo 2
                    let chu_goc = if nghi_trang { "Trắng?".to_string() } else { format!("{}°?", m.nghi_xoay.map_or(0, |x| x.0)) };
                    let g = painter.layout_no_wrap(chu_goc, font_dam(11.0), Color32::WHITE);
                    let r_goc = Rect::from_min_size(egui::pos2(hop.right() - 3.0 - g.size().x - 8.0, hop.top() + 3.0), egui::vec2(g.size().x + 8.0, 15.0));
                    painter.rect_filled(r_goc, 2.0, mau);
                    painter.galley(r_goc.center() - g.size() / 2.0, g, Color32::WHITE);
                    let ten = self.ds.get(m.vao).and_then(|(n, _)| n.file_stem()).map_or(String::new(), |t| t.to_string_lossy().into_owned());
                    let mut job = egui::text::LayoutJob::simple_singleline(format!("{ten} · tr.{}", m.trang + 1), chu_nho.clone(), CHU_TEN_O);
                    job.wrap = egui::text::TextWrapping::truncate_at_width(rong_cot - 2.0 * DEM_O);
                    let g = painter.layout_job(job);
                    painter.galley(egui::pos2(o.center().x - g.size().x / 2.0, hop.bottom() + KHE_TEN + (CAO_TEN - g.size().y) / 2.0), g, CHU_TEN_O);
                    // Nút xem lớn khi rê chuột / đang chọn / đang duyệt
                    if hover == Some(k) || chon.co(k) || chon.tieu_diem == Some(k) {
                        let nut_to = rect_nut_to(o, co);
                        let ph = ui.interact(nut_to, ui.scope_id().with(("xg_to", k)), Sense::click());
                        ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Xem lớn"));
                        painter.rect_filled(nut_to, 4.0, if ph.hovered() { NEN_NUT_TO_HOVER } else { NEN_NUT_TO });
                        painter.text(nut_to.center(), egui::Align2::CENTER_CENTER, "⤢", font(16.0), Color32::WHITE);
                        if ph.on_hover_text("Xem lớn (Space · bấm đúp)").clicked() {
                            viec.push(ViecNghi::MoPhongTo(k));
                        }
                    }
                }
            }
        });
        self.loc_nghi.chon = chon;
        self.loc_nghi.thu_tu = thu_tu;
        self.loc_nghi.ds = ds;
        self.loc_nghi.anh = anh;
        self.loc_nghi.keo_tu = keo_tu;
        self.loc_nghi.cuon_toi = cuon_toi;
        self.loc_nghi.so_cot = so_cot;
        self.loc_nghi.so_hang_nhin = so_hang_nhin;
        #[cfg(test)]
        {
            self.loc_nghi.so_yeu_cau_cuoi = yeu.len();
            self.loc_nghi.bac_cuoi = bac;
        }
        self.loc_nghi.cho_yeu_cau.extend(yeu);
        self.loc_nghi.o_man = o_man;
        if let Some(k) = bam_o {
            if self.loc_nghi.bam_dup.bam(ctx, MucBam::O(k)) {
                self.loc_nghi.chon.chon_rieng(k);
                viec.push(ViecNghi::MoPhongTo(k));
            }
        }
    }
}

/// Nút thanh hỏi (`.hoiNut`): cao 24, nền trắng; `mau` = nút đề xuất (nền xanh lá, chữ trắng đậm).
fn nut_hoi(ui: &mut egui::Ui, chu: &str, mau: bool) -> egui::Response {
    super::hop::nut_phang(ui, chu, 24.0, Color32::WHITE, mau.then_some(XANH_NUT_HOI))
}

/// Ô ảnh vuông `co` trong ô lưới `o` (dưới lề trên 8).
fn o_anh(o: Rect, co: f32) -> Rect {
    Rect::from_min_size(o.min + egui::vec2(0.0, DEM_O), egui::vec2(co, co))
}

/// Nút xem lớn góc trên trái ô ảnh (3, 3), 24×24.
pub(super) fn rect_nut_to(o: Rect, co: f32) -> Rect {
    Rect::from_min_size(o_anh(o, co).min + egui::vec2(3.0, 3.0), egui::vec2(24.0, 24.0))
}

/// Nút xem lớn trên trang Gốc: ô sáng viền xám, chữ "⤢" 16 px #444.
pub(super) fn ve_nut_to(p: &egui::Painter, r: Rect, sang: bool) {
    p.rect(r, 3.0, if sang { Color32::from_rgb(0xDB, 0xE7, 0xFB) } else { Color32::from_white_alpha(225) }, Stroke::new(1.0, Color32::from_gray(0xB0)), StrokeKind::Inside);
    p.text(r.center(), egui::Align2::CENTER_CENTER, "⤢", font(16.0), Color32::from_gray(0x44));
}

/// Mục menu tab lọc (`.dit` + `.mic` 24 px): đệm 6 14, ký hiệu #6b7280 (cả khi tắt), cách chữ 10; đang chọn: chữ đậm
/// #1f5fbf; tắt: chữ #a3a8ae. Rộng ít nhất 174 (menu 176 gồm viền).
fn muc_loc(ui: &mut egui::Ui, ky_hieu: &str, chu: &str, dang: bool, bat: bool) -> egui::Response {
    let (f, mau) = if !bat { (font(tk::CHU_CO), MAU_MUC_TAT) } else if dang { (font_dam(tk::CHU_CO), tk::XANH_DAM_CHU) } else { (font(tk::CHU_CO), CHU) };
    let g = ui.painter().layout_no_wrap(chu.to_owned(), f, mau);
    let can = (14.0 + 24.0 + 10.0 + g.size().x + 14.0).max(174.0);
    let rong = if ui.is_sizing_pass() { can } else { can.max(ui.available_width()) };
    let (o, ph) = ui.allocate_exact_size(egui::vec2(rong, 12.0 + g.size().y), if bat { Sense::click() } else { Sense::hover() });
    let p = ui.painter();
    if bat && ph.hovered() {
        p.rect_filled(o, 0.0, tk::NEN_MENU_RE);
    }
    p.text(egui::pos2(o.left() + 14.0, o.center().y), egui::Align2::LEFT_CENTER, ky_hieu, font(tk::CHU_CO), tk::CHU_PHU);
    p.galley(egui::pos2(o.left() + 14.0 + 24.0 + 10.0, o.top() + 6.0), g, mau);
    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::MenuItem, bat, chu));
    ph
}

/// Viền nét đứt quanh hình chữ nhật.
fn ve_net_dut(painter: &egui::Painter, r: Rect, net: Stroke, dai: f32) {
    let diem = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()];
    painter.extend(egui::Shape::dashed_line(&diem, net, dai, dai * 0.75));
}
