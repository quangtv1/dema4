//! Màn Xóa ghim — bố cục theo prototype đã chốt (`plans/261126-0727-prototype-man-xoa-ghim/`):
//! - trái: **Danh sách** file (kéo rộng 200–520, thu nhỏ thành dải dọc), sắp xếp, trạng thái, lọc gộp, Lọc nâng cao;
//! - trên: thanh công cụ **1 hàng** (công cụ Xóa ghim | Crop · góc / mép · vùng vẽ · phạm vi trang gồm Trang chọn ·
//!   AI · Nền trắng · xoay · nghiêng · Xoá vẽ · Hoàn tác · Cấu hình);
//! - giữa: khung **Gốc** (cột trang thu nhỏ + trang) và **Đích** rộng bằng nhau, cuộn đồng bộ;
//! - đáy: đếm vùng, chuyển trang, kiểu xem, tỉ lệ, nút **Thực hiện (n)**.
//!
//! Mọi thao tác (góc / mép, vùng vẽ, xoay, nghiêng, cắt) theo **phạm vi**: Mọi trang / Trang lẻ / Trang chẵn = chung
//! thư mục (áp mọi file đã tick); Trang chọn = riêng file, mỗi trang chọn 1 mục. Mỗi công cụ nhớ phạm vi của nó.
//! Ảnh Đích vẽ ở đúng DPI xuất bằng đúng bước xoá. Vùng / tuỳ chọn theo thư mục lưu kho Xóa ghim; tuỳ chọn chung
//! (hiển thị, hiệu năng) lưu cấu hình app.

mod bien_hinh;
mod chay;
mod chon_trang;
mod danh_sach;
mod hop;
mod hop_thuc_hien;
/// Icon SVG dùng chung (bộ Lucide mảnh + icon vẽ sẵn), tô màu theo trạng thái.
pub(crate) use crate::giao_dien::icon_svg;
mod but_long;
mod khung_trang;
mod kieu_red_hat;
mod scan_huong;
mod loc_trang;
mod luoi_trang;
mod tab_loc;
mod phong;
mod phong_to;
mod sua_vung;
mod thanh_mini;
mod thanh_tren;
mod the_cau_hinh;
mod thiet_ke;
mod viec_luoi;
mod ve_vung;
mod widget;
mod xem_truoc;

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use eframe::egui::{self, Pos2, TextureHandle};

use crate::chung::cau_hinh::CauHinhXoaGhim;
use crate::chuc_nang::xoa_ghim::core::kho::{self as kho_xg, CauHinhXuat, ThuMuc};
use crate::chuc_nang::xoa_ghim::core::khung_giu::KhungGiu;
use crate::chuc_nang::xoa_ghim::core::thao_tac::{khung_ve_goc, BienDoiTrang, KhungCat};
use crate::chuc_nang::xoa_ghim::core::vung::{ApTrang, LoaiVung, ViTri, Vung};
use crate::chuc_nang::xoa_ghim::core::xuat;
use crate::giao_dien::bo_chon::PhimPhu;
use sua_vung::{BoVung, Canh, ChonVung, CongCu, Muc};
use thanh_tren::KhoCat;
use xem_truoc::{CauHinhXem, KetQua, XemTruoc, YeuCau};

pub use the_cau_hinh::{CauHinhThuMuc, TabXoaGhim};

/// Ghi vùng / tuỳ chọn vào kho sau khi ngừng chỉnh chừng này (kéo thanh trượt không ghi liên tục).
const TRE_GHI: Duration = Duration::from_millis(600);
/// Thông báo nhanh hiện trong chừng này.
const THOI_TOAST: Duration = Duration::from_millis(2400);
/// Báo khi mở file đang là kết quả ghi đè, và khi bấm xoay / nghiêng / cắt trên file đó.
pub(super) const DA_GHI_DE_THONG_BAO: &str = "Đã ghi đè — thao tác đã áp vào file";

/// Thêm họ phông của màn (gọi khi cài phông giao diện); `thuong` / `dam` = phông dự phòng.
pub(crate) fn cai_phong(fonts: &mut egui::FontDefinitions, thuong: &[String], dam: &[String]) {
    phong::cai(fonts, thuong, dam);
}

/// Phông của màn Ký số (Red Hat Text / Display, thiếu ký tự thì về phông của Xóa ghim). `co` viết theo cỡ Vừa 14,
/// tự đổi theo cỡ chữ đang chọn.
pub(crate) fn font_ks(co: f32, dam: bool) -> egui::FontId {
    let co = crate::giao_dien::chu_de::co(co);
    egui::FontId::new(co, phong::ho_ks(co, dam))
}

/// Thư mục chưa chỉnh lần nào: chưa có vùng nào (góc / cạnh / Tùy biến đều tắt) — người dùng tự chọn.
pub fn thu_muc_mac_dinh() -> ThuMuc {
    ThuMuc::default()
}

/// Phạm vi trang: Mọi trang / Lẻ / Chẵn / Trang chọn (+ Vô đối khi vẽ / chọn vùng xoá vẽ).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LocTrang {
    TatCa,
    Le,
    Chan,
    TrangChon,
    VoDoi,
}

impl LocTrang {
    /// Lựa chọn tương ứng phạm vi / loại của 1 vùng (hiện ở cột lọc trang khi chọn đúng 1 vùng).
    fn cua_vung(z: &Vung) -> Self {
        if z.loai == LoaiVung::VoDoi {
            return LocTrang::VoDoi;
        }
        match z.ap_trang {
            ApTrang::TatCa => LocTrang::TatCa,
            ApTrang::Le => LocTrang::Le,
            ApTrang::Chan => LocTrang::Chan,
            ApTrang::MotTrang(_) => LocTrang::TrangChon,
        }
    }
}

/// Sắp xếp danh sách: theo tên (tự nhiên) hoặc số trang — 1 cột mỗi lần.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SapTheo {
    Ten,
    Trang,
}

/// Lọc trạng thái (ô lọc gộp).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LocTrangThai {
    TatCa,
    CanChay,
    ChuaXoa,
    DaXoa,
    DaDoi,
    MatKetQua,
}

impl LocTrangThai {
    pub const DS: [LocTrangThai; 6] = [LocTrangThai::TatCa, LocTrangThai::CanChay, LocTrangThai::ChuaXoa, LocTrangThai::DaXoa, LocTrangThai::DaDoi, LocTrangThai::MatKetQua];
    pub fn ten(self) -> &'static str {
        match self {
            LocTrangThai::TatCa => "Tất cả",
            LocTrangThai::CanChay => "Cần chạy",
            LocTrangThai::ChuaXoa => "Chưa xóa",
            LocTrangThai::DaXoa => "Đã xóa",
            LocTrangThai::DaDoi => "Đã đổi vùng",
            LocTrangThai::MatKetQua => "Mất kết quả",
        }
    }
}

/// Điều kiện Lọc nâng cao: có trang khổ A0–A7 (đúng chiều) trong dải trang.
#[derive(Clone, Debug, PartialEq)]
pub struct LocNangCao {
    pub kho: [bool; 8],
    pub ngang: bool,
    pub doc: bool,
    pub dai: String,
}

impl Default for LocNangCao {
    fn default() -> Self {
        // Chọn hết: ô nào có trang trong các file đang mở thì đều được tick (ô không có trang hiện mờ, bỏ tick)
        LocNangCao { kho: [true; 8], ngang: true, doc: true, dai: String::new() }
    }
}

/// Số trang + cỡ (rộng, cao — điểm PDF, như màn Đếm) từng trang — đọc ở luồng nền. Khổ tính lúc lọc theo quy tắc
/// Cấu hình › Đếm trang A4 đang dùng (đổi ranh giới không phải đọc lại file).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ThongTinFile {
    pub so_trang: u32,
    pub trang: Vec<(f64, f64)>,
}

impl ThongTinFile {
    /// (khổ A0..A7, ngang?) từng trang theo quy tắc `qt` — như màn Đếm: khổ theo cạnh dài, ngang khi rộng > cao.
    pub fn kho_chieu<'a>(&'a self, qt: &'a crate::chung::pdf::dem::QuyTac) -> impl Iterator<Item = (usize, bool)> + 'a {
        self.trang.iter().map(move |&(w, h)| (qt.kho(w, h), w > h))
    }
}

/// Tỉ lệ hiển thị: vừa bề ngang / vừa chiều cao khung (tính lại theo khung) hoặc cố định (điểm màn / 1 điểm PDF).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TyLe {
    VuaNgang,
    VuaCao,
    CoDinh(f32),
}

/// Đang kéo chuột trên trang Gốc.
#[derive(Clone, Debug)]
enum Keo {
    /// Vẽ vùng mới: trang, điểm bắt đầu (màn hình).
    Moi { trang: u32, dau: Pos2 },
    /// Di chuyển / đổi cỡ 1 vùng.
    Vung { trang: u32, chon: ChonVung, canh: Canh, goc: Vung, dau: Pos2 },
    /// Kéo cả nhóm đang chọn.
    Nhom { trang: u32, goc: Vec<(ChonVung, Vung)>, dau: Pos2 },
    /// Quét khung chọn (sang phải = Window, sang trái = Crossing); `them` = giữ Shift.
    Quet { trang: u32, dau: Pos2, them: bool },
    /// Kéo khung giữ của Crop: cạnh đang kéo (rỗng = di chuyển) + các khung kéo cùng độ dời (chọn, bản lúc bắt đầu
    /// kéo, trang) — khung chính đứng cuối; nhiều trang chọn có khung riêng thì kéo theo nhau.
    /// `tach` = khung riêng vừa tạo ở đầu lượt kéo (từ khung chung ở Trang chọn) — Esc bỏ chúng đi.
    Khung { trang: u32, canh: Canh, goc: Vec<(ChonVung, Vung, u32)>, dau: Pos2, tach: Vec<ChonVung> },
    /// Kéo cạnh tự do của 1 dải mép cắt của Crop: dải, bản lúc bắt đầu kéo, điểm bắt đầu (màn hình).
    Dai { trang: u32, chon: ChonVung, goc: Vung, dau: Pos2 },
}

/// Ảnh 1 trang đang hiện: gốc + đích (đích theo cấu hình mã `ma`).
struct AnhTrang {
    goc: TextureHandle,
    dich: TextureHandle,
    ma: u64,
    dpi: u16,
    co_anh: (usize, usize),
    /// Khung nhận diện layout (điểm ảnh của `co_anh`) — tô đỏ nhạt trên Gốc.
    ai: Vec<crate::chuc_nang::xoa_ghim::core::vung::Hcn>,
    /// Khung bao nội dung (tỉ lệ trang đã xoay 90°) cho Frame "Theo nội dung trang".
    noi_dung: Option<KhungCat>,
    /// Màu giấy của trang (trắng khi Nền trắng) — tô tạm nét bút lên Đích trong lúc chờ ảnh mới.
    nen: [u8; 3],
}

/// Tóm tắt "Chạy: x xoay · y nghiêng · z cắt" đã tính, kèm khoá dữ liệu lúc tính và thời gian tốn.
struct TomTat {
    khoa: (u64, u64, Option<crate::chung::kho::Id>, usize, u64, usize, usize, usize),
    kq: (usize, usize, usize),
    mat: Duration,
    luc: Instant,
}

pub struct ManXoaGhim {
    /// Thư mục nguồn (mở 1 file: thư mục chứa file — vùng chung theo thư mục này).
    pub thu_muc: Option<PathBuf>,
    /// Đang mở đúng 1 file PDF.
    mot_file: Option<PathBuf>,
    /// (PDF nguồn, PDF kết quả) theo thứ tự cây thư mục.
    ds: Vec<(PathBuf, PathBuf)>,
    /// File được tick để chạy.
    chon_chay: Vec<bool>,
    thong_tin: Vec<Option<ThongTinFile>>,
    nhan_thong_tin: Option<Receiver<(usize, ThongTinFile)>>,
    // --- Danh sách ---
    sap_theo: SapTheo,
    sap_giam: bool,
    loc_ten: String,
    loc_tt: LocTrangThai,
    /// Chữ gõ vào ô lọc gộp (lọc theo số trang); trống = lọc theo `loc_tt`.
    loc_so: String,
    loc_nc: LocNangCao,
    loc_nc_ap: Option<LocNangCao>,
    /// Ô bật / tắt Lọc nâng cao: tắt thì giữ điều kiện đã áp nhưng không lọc.
    loc_nc_bat: bool,
    /// Khối Lọc nâng cao đang mở rộng (mặc định thu gọn).
    loc_nc_mo: bool,
    /// `None` = mặc định (mở rộng); `Some(false)` = người dùng đã thu nhỏ.
    ds_mo: Option<bool>,
    chon: usize,
    bo: BoVung,
    /// Đang vẽ: `Some(Xoa)` = "−", `Some(BaoVe)` = "+", `Some(Giu)` = khung giữ (Crop); `None` = chọn / kéo vùng.
    ve: Option<LoaiVung>,
    /// Bút lông xoá (bật / tắt, độ to, nét đang tô).
    but: but_long::ButLong,
    /// Công cụ đang dùng (Tab đổi).
    cong_cu: CongCu,
    /// Phạm vi trang của công cụ đang dùng; `pham_vi_nho` giữ phạm vi riêng của từng công cụ (theo `CongCu::chi_so`).
    loc_trang: LocTrang,
    pham_vi_nho: [LocTrang; 2],
    /// Trang chọn của file đang xem (chọn tuỳ ý nhiều trang).
    chon_trang: chon_trang::ChonTrang,
    /// Đang giữ chuột kéo thanh nghiêng mà chưa ghi bước hoàn tác của lượt kéo.
    nghieng_moi_keo: bool,
    /// Khổ giấy đã chọn ở Frame ▾ của Crop.
    kho_cat: KhoCat,
    /// Khổ Frame ▾ đã áp vào khung giữ (đổi khổ → áp lại 1 lần).
    kho_cat_da_ap: KhoCat,
    /// Ctrl+A chọn mọi trang (đang thao tác ở cột trang thu nhỏ / trang) thay vì mọi vùng.
    tieu_diem_trang: bool,
    an_cong_cu: bool,
    keo: Option<Keo>,
    // --- Xem ---
    xem: XemTruoc,
    the_he: u64,
    /// Khổ từng trang (điểm) của file đang xem; trống = đang mở.
    kho_trang: Vec<(f32, f32)>,
    anh: HashMap<u32, AnhTrang>,
    /// Xoay 90° / nghiêng / khung cắt của từng trang file đang xem, tính 1 lần mỗi khung hình.
    bd_hien: Vec<BienDoiTrang>,
    /// Trang nào đang xoay ngang (khổ ô đổi chiều) ở khung hình trước — đổi thì neo lại cuộn dọc.
    chu_ky_xoay: Vec<bool>,
    /// Ô trang Gốc trên màn hình (các trang đang thấy) ở khung hình vừa vẽ.
    o_goc_man: Vec<(u32, egui::Rect)>,
    /// Ô trang Đích đang thấy trên màn ở khung hình vừa vẽ (khoá trang, ô).
    o_dich_man: Vec<(u32, egui::Rect)>,
    /// Thông báo nổi của hộp phóng to "tên.trang được gán nhãn: …".
    bao_noi: Option<(String, Instant)>,
    /// Mã cấu hình xem lần cuối + lúc nó đổi (chờ yên rồi mới xin ảnh Đích khi đang kéo thanh nghiêng).
    ma_cuoi: Option<(u64, Instant)>,
    tom_tat: Option<TomTat>,
    /// (góc / cạnh gần con trỏ ở trang gốc, cạnh gần con trỏ ở trang đã xoay) lúc bấm chuột phải.
    menu_vi_tri: (Option<ViTri>, Option<ViTri>),
    cho_anh: HashSet<(u32, u64)>,
    /// Góc nghiêng tự động đã đo của từng trang file đang xem: trang → (góc xoay lúc đo, góc 0,1°). Chỉ dùng khi bật
    /// Tự chỉnh nghiêng, để xem trước nghiêng đúng như file ra.
    nghieng_tu: HashMap<u32, (u16, i16)>,
    /// Trang đang được đo góc ở luồng xem trước: (trang, góc xoay).
    dang_do_nghieng: HashSet<(u32, u16)>,
    anh_nho: HashMap<u32, TextureHandle>,
    cho_nho: HashSet<u32>,
    ty_le: TyLe,
    /// Tỉ lệ đang hiển thị ở khung vừa vẽ (cho − / +, ô tỉ lệ).
    ty_le_cuoi: f32,
    /// Khoá bố cục khung hình trước (chế độ, bề ngang / chiều cao khung hoặc tỉ lệ cố định) — đổi thì neo lại.
    khoa_bo_cuc: Option<(u8, f32)>,
    trang: u32,
    /// Cuộn tới trang này ở khung tới (chuyển trang / file).
    cuon_toi: Option<u32>,
    /// Offset cuộn 2 khung ở khung trước + khung cần ép theo khung kia.
    cuon_goc: egui::Vec2,
    cuon_dich: egui::Vec2,
    ep_cuon: Option<(bool, egui::Vec2)>,
    loi: Option<String>,
    can_ghi: Option<Instant>,
    pub license: std::sync::Arc<crate::chung::license::KiemTra>,
    /// Trạng thái từng file (theo `ds`); trống = đang đọc.
    tinh_trang: Vec<crate::chuc_nang::xoa_ghim::core::lo::TinhTrangFile>,
    nhan_tt: Option<Receiver<Vec<crate::chuc_nang::xoa_ghim::core::lo::TinhTrangFile>>>,
    chay: Option<chay::DangChay>,
    da_chay: Option<chay::DaChay>,
    hop_license: Option<crate::giao_dien::hop_license::HopLicense>,
    /// Việc chờ chạy sau khi hộp license cho phép (chỉ số file).
    cho_chay: Option<Vec<usize>>,
    /// Hộp đang mở trước khi chạy: Thực hiện (nơi lưu + phạm vi xử lý) hoặc "Chưa thực hiện được" (còn trang Nghi).
    hoi_chay: Option<hop_thuc_hien::Hop>,
    /// Đang đợi kiểm trang Nghi ở luồng nền sau khi bấm Thực hiện.
    cho_nghi: Option<hop_thuc_hien::ChoNghi>,
    /// Việc màn Duyệt Nghi cần làm sau khi bấm nút ở hộp "Chưa thực hiện được" (màn Duyệt lấy bằng `take()`).
    pub yeu_cau_duyet: Option<hop_thuc_hien::YeuCauDuyet>,
    /// Báo nhỏ "xong" góc dưới phải (tự ẩn sau `hop_thuc_hien::THOI_BAO_XONG`).
    toast_xong: Option<(String, Instant)>,
    /// Bộ lọc trang (Tất cả / Nghi trắng / Nghi xoay), Scan hướng, lưới và duyệt Nghi.
    loc_nghi: luoi_trang::LocNghi,
    /// Bảng nhãn Trắng / Nội dung, cờ Nghi và bộ lọc trang (nguồn đúng duy nhất của nhãn).
    loc_nhan: loc_trang::LocTrangXg,
    /// Hộp phóng to 1 trang.
    phong_to: Option<phong_to::PhongToXg>,
    so_da_xoa: Option<(usize, usize)>,
    /// Bấm "Mở ở Tách" ở hộp kết quả → màn chính chuyển sang Tách với thư mục này.
    pub mo_o_tach: Option<PathBuf>,
    /// Bấm logo Sao Mai ở màn trống → về Trang chủ.
    pub ve_trang_chu: bool,
    // --- Hộp / thông báo ---
    /// Hộp xác nhận "Xóa n vùng vẽ?".
    xac_nhan_xoa: Option<Vec<ChonVung>>,
    tro_giup: bool,
    toast: Option<(String, Instant)>,
    /// Tuỳ chọn chung (cấu hình app) — đồng bộ ra ngoài khi đổi.
    pub cfg: CauHinhXoaGhim,
    /// Quy tắc xếp khổ của Cấu hình › Đếm trang A4 (Lọc nâng cao xếp khổ giống màn Đếm); app cập nhật khi lưu cấu hình.
    pub quy_tac: crate::chung::pdf::dem::QuyTac,
    /// Bề rộng Danh sách đang kéo (chưa ghi cấu hình tới khi thả chuột).
    rong_keo: Option<f32>,
    /// Neo trục đứng trang đang xem vào trục giữa khung Gốc / Đích (bỏ khi người dùng tự cuộn ngang).
    neo_ngang: bool,
    /// Bề rộng khung xem ở khung hình trước (đổi → neo lại).
    rong_xem_cu: f32,
    /// Cuộn dọc cần giữ sau khi đổi tỉ lệ: (Gốc, Đích, số khung hình còn áp).
    neo_doc: Option<(u32, f32, u8)>,
    /// Bố cục trang khung hình trước (đo điểm neo dọc khi đổi tỉ lệ).
    bo_cuc_cu: Vec<(u32, f32, egui::Vec2)>,
    /// Cao khối Lọc nâng cao đo ở khung trước (danh sách file chừa chỗ đúng bằng nó).
    cao_nc: f32,
    cfg_doi: bool,
    /// Việc tải / nhập mô hình AI đang chạy (nhận diện layout); `None` = không có việc.
    pub mo_hinh: Option<crate::chuc_nang::xoa_ghim::core::mo_hinh::TaiMoHinh>,
    /// Bấm "tải mô hình" → màn chính mở Cấu hình ở tab Xóa ghim.
    pub mo_cau_hinh: bool,
}

impl Default for ManXoaGhim {
    fn default() -> Self {
        ManXoaGhim {
            thu_muc: None,
            mot_file: None,
            ds: Vec::new(),
            chon_chay: Vec::new(),
            thong_tin: Vec::new(),
            nhan_thong_tin: None,
            sap_theo: SapTheo::Ten,
            sap_giam: false,
            loc_ten: String::new(),
            loc_tt: LocTrangThai::TatCa,
            loc_so: String::new(),
            loc_nc: LocNangCao::default(),
            loc_nc_ap: None,
            loc_nc_bat: true,
            loc_nc_mo: false,
            ds_mo: None,
            chon: 0,
            bo: BoVung::moi(thu_muc_mac_dinh()),
            ve: None,
            cong_cu: CongCu::XoaGhim,
            // Mở Xóa ghim là bật sẵn bút lông (chổi lông dày) → phạm vi Trang chọn; Crop cũng theo Trang chọn
            loc_trang: LocTrang::TrangChon,
            pham_vi_nho: [LocTrang::TrangChon, LocTrang::TrangChon],
            chon_trang: chon_trang::ChonTrang::default(),
            nghieng_moi_keo: false,
            kho_cat: KhoCat::default(),
            kho_cat_da_ap: KhoCat::default(),
            tieu_diem_trang: false,
            an_cong_cu: false,
            keo: None,
            xem: XemTruoc::default(),
            the_he: 0,
            kho_trang: Vec::new(),
            anh: HashMap::new(),
            bd_hien: Vec::new(),
            chu_ky_xoay: Vec::new(),
            o_goc_man: Vec::new(),
            o_dich_man: Vec::new(),
            bao_noi: None,
            ma_cuoi: None,
            tom_tat: None,
            menu_vi_tri: (None, None),
            cho_anh: HashSet::new(),
            nghieng_tu: HashMap::new(),
            dang_do_nghieng: HashSet::new(),
            anh_nho: HashMap::new(),
            cho_nho: HashSet::new(),
            ty_le: TyLe::VuaNgang,
            ty_le_cuoi: 1.0,
            khoa_bo_cuc: None,
            trang: 0,
            cuon_toi: None,
            cuon_goc: egui::Vec2::ZERO,
            cuon_dich: egui::Vec2::ZERO,
            ep_cuon: None,
            loi: None,
            can_ghi: None,
            license: crate::chung::license::KiemTra::mac_dinh(),
            tinh_trang: Vec::new(),
            nhan_tt: None,
            chay: None,
            da_chay: None,
            hop_license: None,
            cho_chay: None,
            hoi_chay: None,
            cho_nghi: None,
            yeu_cau_duyet: None,
            toast_xong: None,
            loc_nghi: luoi_trang::LocNghi::default(),
            loc_nhan: loc_trang::LocTrangXg::moi(0),
            phong_to: None,
            but: Default::default(),
            so_da_xoa: None,
            mo_o_tach: None,
            ve_trang_chu: false,
            xac_nhan_xoa: None,
            tro_giup: false,
            toast: None,
            cfg: CauHinhXoaGhim::default(),
            quy_tac: crate::chung::pdf::dem::QuyTac::default(),
            rong_keo: None,
            cao_nc: 31.0,
            neo_ngang: true,
            rong_xem_cu: 0.0,
            neo_doc: None,
            bo_cuc_cu: Vec::new(),
            cfg_doi: false,
            mo_hinh: None,
            mo_cau_hinh: false,
        }
    }
}

impl ManXoaGhim {
    /// Đang mở thư mục / file.
    pub fn dang_mo(&self) -> bool {
        self.thu_muc.is_some()
    }

    /// Mở thư mục nguồn: liệt kê PDF theo kiểu ghi của thư mục (bỏ kết quả `*_xoaghim`), nạp vùng chung từ kho.
    pub fn mo_thu_muc(&mut self, p: PathBuf) {
        self.mo(p, None);
    }

    /// Mở lại một dòng "Gần đây": file PDF → mở đúng file đó, ngược lại mở thư mục; đang mở đúng đường dẫn đó thì giữ nguyên.
    pub fn mo_tu_gan_day(&mut self, duong_dan: &str) {
        let p = PathBuf::from(duong_dan.trim());
        if self.mot_file.as_ref().or(self.thu_muc.as_ref()) == Some(&p) {
            return;
        }
        if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf")) {
            self.mo_pdf(p);
        } else {
            self.mo_thu_muc(p);
        }
    }

    /// Mở `goc` (thư mục), hoặc đúng 1 file `file` trong thư mục `goc`.
    fn mo(&mut self, goc: PathBuf, file: Option<PathBuf>) {
        self.ghi_ngay();
        let tm = kho_xg::doc_thu_muc(&mut kho_xg::kho(), &goc).unwrap_or_else(thu_muc_mac_dinh);
        self.bo = BoVung::moi(tm);
        self.thu_muc = Some(goc);
        self.mot_file = file;
        self.lap_ds();
        self.chon = usize::MAX;
        self.chon_file(0);
        // Như prototype: vùng đầu tiên đang chọn để thanh Rộng / Cao / Ngưỡng sẵn sàng
        self.bo.chon = self.bo.tat_ca().into_iter().take(1).collect();
        self.so_da_xoa = None;
        self.ds_mo = None;
        self.loc_ten.clear();
        self.loc_so.clear();
        self.loc_tt = LocTrangThai::TatCa;
        self.loc_nc = LocNangCao::default();
        self.loc_nc_ap = None;
        self.ty_le = TyLe::VuaNgang;
    }

    /// Dựng lại danh sách việc (nguồn → đích) theo kiểu ghi hiện tại; đọc lại số trang + trạng thái.
    fn lap_ds(&mut self) {
        let Some(goc) = self.thu_muc.clone() else { return };
        let ghi = self.bo.tm.ghi.clone();
        self.loi = None;
        self.ds = match &self.mot_file {
            Some(f) => match xuat::dich_cua(&goc, f, &ghi) {
                Ok(d) => vec![(f.clone(), d)],
                Err(e) => {
                    self.loi = Some(e);
                    Vec::new()
                }
            },
            None => match xuat::ds_viec_ghi(&goc, &ghi, &std::sync::atomic::AtomicBool::new(false)) {
                Ok(ds) => ds,
                Err(e) => {
                    self.loi = Some(e);
                    Vec::new()
                }
            },
        };
        self.chon_chay = vec![true; self.ds.len()];
        // Danh sách file đổi: bộ lọc Nghi, lưới và hộp phóng to theo chỉ số file cũ không còn đúng
        self.loc_nghi = luoi_trang::LocNghi::default();
        self.lam_moi_nhan();
        self.phong_to = None;
        self.doc_thong_tin();
        self.tinh_trang.clear();
        self.doc_trang_thai();
        if self.ds.is_empty() && self.loi.is_none() {
            self.loi = Some("Thư mục không có PDF".into());
        }
    }

    /// Dựng lại danh sách (đích đổi theo kiểu ghi) mà vẫn giữ file đang xem.
    pub(super) fn lap_ds_giu_chon(&mut self) {
        let dang = self.ds.get(self.chon).map(|(n, _)| n.clone());
        self.ghi_ngay();
        self.lap_ds();
        if let Some(i) = dang.and_then(|n| self.ds.iter().position(|(x, _)| *x == n)) {
            self.chon = i;
        }
    }

    /// File đang xem vừa biết số trang: bỏ khỏi Trang chọn các trang không còn, và đổi vùng xoá riêng kiểu cũ
    /// (áp Mọi / Lẻ / Chẵn trang của file) thành vùng Trang chọn — kết quả xoá không đổi.
    fn khi_biet_so_trang(&mut self) {
        let so_trang = self.so_trang_xem();
        self.chon_trang.giu_trong(so_trang);
        let Some(id) = self.bo.id_file else { return };
        if self.bo.doi_rieng || so_trang == 0 || !self.bo.vf.vung.iter().any(|z| !z.loai.la_cat() && !matches!(z.ap_trang, ApTrang::MotTrang(_))) {
            return;
        }
        let mut k = kho_xg::kho();
        if kho_xg::chuyen_vung_rieng_file(&mut k, id, id, so_trang, &self.bo.tm, crate::chung::moc_sua::bay_gio_ms()) {
            if let Some(vf) = kho_xg::doc_vung_file(&mut k, id) {
                self.bo.doi_file(Some(id), vf);
            }
            if let Err(e) = k.day() {
                self.loi = Some(format!("Chưa lưu được vùng: {e}"));
            }
        }
    }

    // ---------------- Công cụ, phạm vi, Trang chọn ----------------

    /// Các trang đang áp thao tác khi xem trang hiện tại (Trang chọn; chưa chọn → chỉ trang đang xem).
    fn ds_trang_chon(&self) -> Vec<u32> {
        self.chon_trang.ds(self.trang, self.so_trang_xem())
    }

    /// Số trang đang chọn (huy hiệu ở nút Trang chọn).
    fn so_trang_chon(&self) -> usize {
        self.chon_trang.so_luong(self.trang, self.so_trang_xem())
    }

    /// Mức áp của thao tác theo phạm vi đang hiện ở thanh công cụ: Mọi / Lẻ / Chẵn → chung; Trang chọn → riêng.
    fn muc(&self) -> Muc {
        match self.loc_hien() {
            LocTrang::TatCa => Muc::Chung(ApTrang::TatCa),
            LocTrang::Le => Muc::Chung(ApTrang::Le),
            LocTrang::Chan => Muc::Chung(ApTrang::Chan),
            LocTrang::TrangChon | LocTrang::VoDoi => Muc::Rieng(self.ds_trang_chon()),
        }
    }

    /// Mức riêng cần PDF đã đọc được (để có id nội dung): báo lỗi khi chưa có.
    fn co_the_ap(&mut self, muc: &Muc) -> bool {
        if matches!(muc, Muc::Rieng(_)) && self.bo.id_file.is_none() {
            self.loi = Some("Không đọc được PDF này — không áp riêng cho trang chọn được".into());
            return false;
        }
        true
    }

    /// Đổi công cụ (Xóa ghim ↔ Crop): nhớ phạm vi của công cụ cũ, nạp phạm vi của công cụ mới, thôi vẽ / bỏ chọn vùng.
    pub(super) fn chon_cong_cu(&mut self, cc: CongCu) {
        if cc == self.cong_cu {
            return;
        }
        self.pham_vi_nho[self.cong_cu.chi_so()] = self.loc_trang;
        self.cong_cu = cc;
        self.loc_trang = self.pham_vi_nho[cc.chi_so()];
        self.ve = None;
        self.keo = None;
        self.bo.chon.clear();
    }

    /// File đang xem là kết quả ghi đè: xoay / nghiêng / cắt đã áp vào file nên không đặt thêm. `true` = đã chặn (có báo).
    pub(super) fn chan_hinh_hoc_da_ghi_de(&mut self) -> bool {
        let chan = self.bo.da_ghi_de;
        if chan {
            self.bao(DA_GHI_DE_THONG_BAO);
        }
        chan
    }

    /// Xoay thêm `delta` độ theo phạm vi / Trang chọn hiện tại (kể cả khi ngoài bộ lọc).
    pub(super) fn xoay_chon(&mut self, delta: i16) {
        if self.dang_mo() && self.chan_hinh_hoc_da_ghi_de() {
            return;
        }
        let muc = self.muc();
        if self.dang_mo() && self.co_the_ap(&muc) {
            self.bo.xoay(&muc, self.trang, delta);
        }
    }

    /// Nghiêng thêm `buoc` (0,1°) theo phạm vi hiện tại (phím [ ]).
    fn nghieng_them(&mut self, buoc: i16) {
        if self.dang_mo() && self.chan_hinh_hoc_da_ghi_de() {
            return;
        }
        let muc = self.muc();
        if self.dang_mo() && self.co_the_ap(&muc) {
            self.bo.nghieng_them(&muc, self.trang, buoc, true);
        }
    }

    /// Bấm trang `t` (cột trang thu nhỏ hoặc chỗ trống trên trang Gốc): bấm = chỉ trang đó, Ctrl / Cmd = thêm / bỏ,
    /// Shift = dải từ neo. Trang vừa bấm thành trang đang xem (cột thu nhỏ thì cuộn tới).
    pub(super) fn bam_trang(&mut self, t: u32, phu: PhimPhu, tu_cot_nho: bool) {
        let n = self.so_trang_xem();
        if n == 0 {
            return;
        }
        let xem = self.chon_trang.bam(t.min(n - 1), phu, self.trang.min(n - 1), n);
        self.tieu_diem_trang = tu_cot_nho;
        if tu_cot_nho {
            self.sang_trang(xem);
        } else {
            self.trang = xem;
        }
    }

    /// Hộp chọn thư mục PDF.
    pub fn chon_thu_muc(&mut self) {
        if let Some(p) = rfd::FileDialog::new().set_title("Chọn thư mục PDF cần xoá ghim").pick_folder() {
            self.mo_thu_muc(p);
        }
    }

    /// Hộp chọn 1 file PDF: mở đúng file đó (vùng chung theo thư mục chứa nó).
    pub fn chon_file_pdf(&mut self) {
        if let Some(p) = rfd::FileDialog::new().set_title("Chọn file PDF cần xoá ghim").add_filter("PDF", &["pdf", "PDF"]).pick_file() {
            self.mo_pdf(p);
        }
    }

    fn mo_pdf(&mut self, p: PathBuf) {
        if let Some(cha) = p.parent() {
            self.mo(cha.to_path_buf(), Some(p));
        }
    }

    /// ⊗ / Đóng thư mục: về màn ban đầu.
    pub fn dong(&mut self) {
        self.ghi_ngay();
        if let Some(c) = &self.chay {
            c.dung.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        let (license, cfg, mo_hinh, quy_tac) = (self.license.clone(), self.cfg.clone(), std::mem::take(&mut self.mo_hinh), self.quy_tac);
        *self = ManXoaGhim { license, cfg, mo_hinh, quy_tac, ..Default::default() };
    }

    /// Thư mục kết quả hiện tại (theo kiểu ghi; ghi cạnh file / ghi đè = thư mục nguồn).
    pub fn thu_muc_ket_qua_hien_tai(&self) -> Option<PathBuf> {
        let goc = self.thu_muc.as_ref()?;
        let ghi = &self.bo.tm.ghi;
        if ghi.ghi_de || ghi.kieu == kho_xg::KieuGhi::CanhFile {
            return Some(goc.clone());
        }
        match &ghi.thu_muc {
            Some(d) => Some(d.clone()),
            None => crate::chung::duong_dan::thu_muc_ra_hau_to(goc, None, xuat::HAU_TO).ok(),
        }
    }

    /// Số trang + khổ / chiều từng trang ở luồng nền (danh sách hiện dần; Lọc nâng cao dùng khổ).
    fn doc_thong_tin(&mut self) {
        self.thong_tin = vec![None; self.ds.len()];
        let ds: Vec<PathBuf> = self.ds.iter().map(|(n, _)| n.clone()).collect();
        let (gui, nhan) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            for (i, p) in ds.iter().enumerate() {
                if gui.send((i, doc_thong_tin_file(p))).is_err() {
                    return;
                }
            }
        });
        self.nhan_thong_tin = Some(nhan);
    }

    /// Ghi phần đã đổi xuống kho ngay (đổi file / thư mục / rời màn).
    pub fn ghi_ngay(&mut self) {
        self.can_ghi = None;
        let (chung, rieng) = (std::mem::take(&mut self.bo.doi_chung), std::mem::take(&mut self.bo.doi_rieng));
        if !chung && !rieng {
            return;
        }
        let mut k = kho_xg::kho();
        if let (true, Some(tm)) = (chung, &self.thu_muc) {
            kho_xg::ghi_thu_muc(&mut k, tm, &self.bo.tm);
        }
        if let (true, Some(id)) = (rieng, self.bo.id_file) {
            kho_xg::ghi_vung_file(&mut k, id, &self.bo.vf);
        }
        if let Err(e) = k.day() {
            self.loi = Some(format!("Chưa lưu được vùng: {e}"));
        }
    }

    fn chon_file(&mut self, i: usize) {
        if i >= self.ds.len() || i == self.chon {
            return;
        }
        self.ghi_ngay();
        // Trạng thái file cũ theo vùng riêng vừa sửa (đếm "đã sửa", trạng thái chạy không phải đợi đọc lại kho)
        if let Some(t) = self.tinh_trang.get_mut(self.chon) {
            t.vung_rieng = self.bo.vf.vung.clone();
        }
        self.chon = i;
        self.trang = 0;
        self.cuon_toi = Some(0);
        self.nap_file();
    }

    /// Nạp lại file đang xem sau khi Ghi đè đã thay nội dung trên đĩa (giữ trang đang xem).
    pub(super) fn nap_lai_file_dang_xem(&mut self) {
        if self.chon < self.ds.len() {
            self.cuon_toi = Some(self.trang);
            self.nap_file();
        }
    }

    /// Mở file `self.chon` ở khung xem (xoá ảnh cũ) và nạp vùng riêng theo id nội dung.
    fn nap_file(&mut self) {
        let i = self.chon;
        self.the_he += 1;
        self.kho_trang.clear();
        self.bd_hien.clear();
        self.chu_ky_xoay.clear();
        self.anh.clear();
        self.cho_anh.clear();
        self.anh_nho.clear();
        self.cho_nho.clear();
        self.nghieng_tu.clear();
        self.dang_do_nghieng.clear();
        self.keo = None;
        self.chon_trang.bo_het();
        self.tieu_diem_trang = false;
        self.xem.gui(YeuCau::Mo { the_he: self.the_he, pdf: self.ds[i].0.clone(), bo_nho: self.bo.tm.ghi.ghi_de });
        // Id qua bảng đường dẫn của kho Tách (Dọn dữ liệu cũ dựa vào bảng này để biết PDF còn dùng)
        let id = crate::chung::kho::ids_cua(std::slice::from_ref(&self.ds[i].0))[0];
        let mut k = kho_xg::kho();
        // Ghi đè file gốc: file đang là kết quả của lần chạy trước thì thao tác đã áp vào file — mở như hiện có, vùng /
        // thao tác riêng cũ của nguồn gốc (khoá theo id trước khi ghi đè) không áp lại; sửa tiếp là dữ liệu mới của nội
        // dung này, khoá theo id hiện tại
        let da_ghi_de = self.bo.tm.ghi.ghi_de && id.is_some_and(|id| kho_xg::nguon_theo_ket_qua(&mut k).contains_key(&id));
        let vf = id.and_then(|id| kho_xg::doc_vung_file(&mut k, id)).unwrap_or_default();
        drop(k);
        self.bo.doi_file(id, vf);
        self.bo.da_ghi_de = da_ghi_de;
        if da_ghi_de {
            self.bao(DA_GHI_DE_THONG_BAO);
        }
    }

    /// Cấu hình xoá hiện tại + mã của nó (đổi mã → ảnh Đích phải làm lại).
    fn cau_hinh_xem(&self) -> (CauHinhXem, u64) {
        let ch = CauHinhXem { vung: self.bo.vung(), net: self.bo.net(), tc: self.bo.tm.tuy_chon, dpi_chon: self.bo.tm.xuat.dpi };
        let mut ma = kho_xg::ma_cau_hinh(&ch.vung, &self.bo.thao_tac(), &ch.tc, &CauHinhXuat { dpi: ch.dpi_chon, ..Default::default() });
        if !ch.net.is_empty() {
            let mut b = Vec::new();
            crate::chuc_nang::xoa_ghim::core::net_but::ma_hoa(&ch.net, &mut b);
            ma = b.iter().fold(ma, |h, &x| (h ^ x as u64).wrapping_mul(0x0100_0000_01b3));
        }
        (ch, ma)
    }

    fn nhan_nen(&mut self, ctx: &egui::Context) {
        if let Some(n) = &self.nhan_thong_tin {
            for (i, tt) in n.try_iter() {
                if let Some(x) = self.thong_tin.get_mut(i) {
                    *x = Some(tt);
                }
            }
            if self.thong_tin.iter().all(Option::is_some) {
                self.nhan_thong_tin = None;
            }
        }
        for kq in self.xem.nhan() {
            match kq {
                KetQua::KhoTrang { the_he, kho } if the_he == self.the_he => {
                    self.kho_trang = kho;
                    self.khi_biet_so_trang();
                }
                KetQua::AnhNho { the_he, trang, anh } if the_he == self.the_he => {
                    self.cho_nho.remove(&trang);
                    self.anh_nho.insert(trang, ctx.load_texture(format!("xg_nho_{trang}"), anh, egui::TextureOptions::LINEAR));
                }
                KetQua::Trang { the_he, trang, ma, dpi, co_anh, goc, dich, ai, noi_dung, nen } if the_he == self.the_he => {
                    self.cho_anh.retain(|(t, _)| *t != trang);
                    let opt = egui::TextureOptions::LINEAR;
                    self.anh.insert(trang, AnhTrang { goc: ctx.load_texture(format!("xg_goc_{trang}"), goc, opt), dich: ctx.load_texture(format!("xg_dich_{trang}"), dich, opt), ma, dpi, co_anh, ai, noi_dung, nen });
                    if self.loi.as_deref().is_some_and(|l| l.starts_with("Không mở được PDF")) {
                        self.loi = None;
                    }
                }
                KetQua::Nghieng { the_he, trang, xoay, goc } if the_he == self.the_he => {
                    self.dang_do_nghieng.remove(&(trang, xoay));
                    self.nghieng_tu.insert(trang, (xoay, goc));
                }
                KetQua::Loi { the_he, loi } if the_he == self.the_he => {
                    self.cho_anh.clear();
                    self.loi = Some(loi);
                }
                _ => {}
            }
        }
    }

    /// Vẽ cả màn. `cfg` = tuỳ chọn chung trong cấu hình app; trả `true` khi đã đổi (để app ghi file cấu hình).
    pub fn ve(&mut self, ui: &mut egui::Ui, cfg: &mut CauHinhXoaGhim) -> bool {
        if self.cfg != *cfg && !self.cfg_doi {
            self.cfg = cfg.clone();
        }
        let ctx = ui.ctx().clone();
        widget::ap_kieu(ui);
        self.nhan_nen(&ctx);
        self.nhan_trang_thai();
        self.nhan_chay();
        self.cap_nhat_nghi(&ctx);
        self.cac_hop(&ctx);
        self.hop_phu(&ctx);
        self.hop_scan_huong(&ctx);
        self.hop_ai_layout(&ctx);
        self.hop_phong_to(&ctx);
        self.ve_bao_noi(&ctx);
        if (self.bo.doi_chung || self.bo.doi_rieng) && self.can_ghi.is_none() {
            self.can_ghi = Some(Instant::now());
        }
        let tre = if self.cfg.tu_luu_phut == 0 { TRE_GHI } else { Duration::from_secs(self.cfg.tu_luu_phut as u64 * 60) };
        if self.can_ghi.is_some_and(|t| t.elapsed() >= tre) {
            self.ghi_ngay();
        } else if self.can_ghi.is_some() {
            ctx.request_repaint_after(tre.min(Duration::from_secs(30)));
        }
        let hop_phu_mo = self.phong_to.is_some() || self.loc_nghi.dang_quet() || self.loc_nghi.hoi_lam_lai || self.loc_nghi.hop_ai;
        if self.chay.is_none() && self.hop_license.is_none() && self.da_chay.is_none() && self.xac_nhan_xoa.is_none() && self.hoi_chay.is_none() && self.cho_nghi.is_none() && !self.tro_giup && !hop_phu_mo {
            if self.dang_mo() {
                self.phim(&ctx);
            } else {
                self.phim_man_dau(&ctx);
            }
            self.tha_vao(&ctx);
        }
        if self.dang_mo() {
            self.ve_lam_viec(ui);
        } else {
            self.ve_man_dau(ui);
        }
        self.day_yeu_cau_anh(&ctx);
        if let Some((chu, t)) = &self.toast {
            if t.elapsed() < THOI_TOAST {
                widget::toast(&ctx, chu);
                ctx.request_repaint_after(Duration::from_millis(200));
            } else {
                self.toast = None;
            }
        }
        let cho_mo = self.kho_trang.is_empty() && !self.ds.is_empty() && self.loi.is_none();
        if !self.cho_anh.is_empty() || !self.cho_nho.is_empty() || cho_mo || self.nhan_thong_tin.is_some() || self.nhan_tt.is_some() || self.mo_hinh.as_ref().is_some_and(|m| !m.xong()) {
            ctx.request_repaint_after(Duration::from_millis(60));
        }
        if std::mem::take(&mut self.cfg_doi) {
            *cfg = self.cfg.clone();
            return true;
        }
        false
    }

    /// Khung làm việc: danh sách trái, thanh đáy, thanh công cụ và khung trang.
    fn ve_lam_viec(&mut self, ui: &mut egui::Ui) {
        if crate::giao_dien::bang_kieu::bang(ui.ctx()).la_red_hat {
            self.ve_lam_viec_rh(ui);
            return;
        }
        self.danh_sach(ui);
        // `.foot`: cao 40 gồm viền trên 1 px #dcdfe3 (chỉ viền trên)
        egui::Panel::bottom("xg_duoi").exact_size(thiet_ke::kh(thiet_ke::CAO_DAY)).show_separator_line(false).frame(egui::Frame::new().fill(thiet_ke::NEN_DAY).inner_margin(egui::Margin { left: 12, right: 12, top: 1, bottom: 0 })).show(ui, |ui| {
            let o = ui.max_rect().expand2(egui::vec2(12.0, 0.0));
            ui.painter().hline(o.x_range(), o.top() - 0.5, egui::Stroke::new(1.0, thiet_ke::VIEN_KHUNG));
            self.thanh_duoi(ui);
        });
        egui::CentralPanel::default().frame(egui::Frame::new().fill(egui::Color32::WHITE)).show(ui, |ui| {
            // Thu gọn (^): hàng biểu tượng mini thay thanh công cụ đầy đủ
            if self.an_cong_cu {
                self.thanh_mini(ui);
            } else {
                self.thanh_tren(ui);
            }
            self.khung_trang(ui);
        });
    }

    /// Màn đầu (chưa mở gì): không danh sách, thanh công cụ hay thanh đáy riêng của Xóa ghim.
    fn ve_man_dau(&mut self, ui: &mut egui::Ui) {
        use crate::giao_dien::man_dau::BamManDau;
        match crate::giao_dien::man_dau::ve(ui, &crate::giao_dien::man_dau::XOA_GHIM) {
            Some(BamManDau::MoThuMuc) => self.chon_thu_muc(),
            Some(BamManDau::MoFile) => self.chon_file_pdf(),
            Some(BamManDau::Dan(p)) => {
                self.mo_duong_dan(p);
            }
            None | Some(BamManDau::Lenh(_) | BamManDau::Kho(_) | BamManDau::DangNhapKho) => {}
        }
    }

    /// Nút ^ / v trên thanh menu chung: thu gọn / mở thanh công cụ.
    pub fn nut_thu_gon_cong_cu(&mut self, ui: &mut egui::Ui) {
        // `.ibtn` nền trong 28 × 24, icon ^ 14 px #555; đang thu gọn: xoay 180°
        let r = widget::nut_icon(ui, "thu_gon", 14.0, (28.0, 24.0), self.an_cong_cu, "Thu gọn / mở thanh công cụ");
        if r.on_hover_text(if self.an_cong_cu { "Mở thanh công cụ đầy đủ" } else { "Thu gọn thành hàng biểu tượng (mini)" }).clicked() {
            self.an_cong_cu = !self.an_cong_cu;
        }
    }

    pub(crate) fn bao(&mut self, chu: impl Into<String>) {
        self.toast = Some((chu.into(), Instant::now()));
    }

    fn doi_cfg(&mut self, f: impl FnOnce(&mut CauHinhXoaGhim)) {
        f(&mut self.cfg);
        self.cfg_doi = true;
    }

    /// Kéo thả thư mục (mở) hoặc 1 PDF (mở đúng file) vào cửa sổ.
    fn tha_vao(&mut self, ctx: &egui::Context) {
        let Some(p) = ctx.input(|i| i.raw.dropped_files.first().map(|f| f.path().to_path_buf())) else { return };
        self.mo_duong_dan(p);
    }

    /// Mở thư mục (liệt kê PDF) hoặc 1 file PDF (mở đúng file đó); `false` nếu không phải một trong hai.
    pub(crate) fn mo_duong_dan(&mut self, p: PathBuf) -> bool {
        if p.is_dir() {
            self.mo_thu_muc(p);
        } else if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf")) {
            self.mo_pdf(p);
        } else {
            return false;
        }
        true
    }

    /// Phím ở màn đầu: chỉ mở thư mục / file và trợ giúp. Không gọi `phim` vì nó lấy Tab và bỏ focus, làm hỏng việc đi qua các nút.
    fn phim_man_dau(&mut self, ctx: &egui::Context) {
        if ctx.text_edit_focused() || egui::Popup::is_any_open(ctx) {
            return;
        }
        let (f1, mo_file, mo_tm) = ctx.input(|i| {
            (
                i.key_pressed(egui::Key::F1),
                i.modifiers.command && !i.modifiers.shift && i.key_pressed(egui::Key::O),
                i.modifiers.command && i.modifiers.shift && i.key_pressed(egui::Key::O),
            )
        });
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

    fn so_trang_xem(&self) -> u32 {
        self.kho_trang.len() as u32
    }

    fn sang_trang(&mut self, t: u32) {
        let n = self.so_trang_xem();
        if n > 0 {
            self.trang = t.min(n - 1);
            self.cuon_toi = Some(self.trang);
        }
    }

    /// − / +: ±10% (20–150%).
    fn phong(&mut self, buoc: f32) {
        let pt = ((self.ty_le_cuoi * 100.0).round() + buoc).clamp(20.0, 150.0);
        self.ty_le = TyLe::CoDinh(pt / 100.0);
        self.cuon_toi = Some(self.trang);
    }

    /// Phím tắt của màn (khi không gõ chữ và không có hộp / menu mở):
    /// Tab đổi công cụ · R xoay phải 90° (Shift+R 180°) · `[` `]` nghiêng −/+0,1° (Shift 1°, Alt 5°) · `0` nghiêng về 0 ·
    /// Alt+← / Alt+→ file trước / sau · ← ↑ PageUp trang trước, → ↓ PageDown trang sau, Home / End trang đầu / cuối file · Ctrl+A chọn mọi trang (khi đang ở cột trang thu nhỏ)
    /// hoặc mọi vùng · Crop đang chọn vùng: ← → ↑ ↓ dời khung giữ 1 mm (Shift 5 mm), Alt + mũi tên dời cạnh phải / dưới (thay cho đổi trang / file) · Delete xoá vùng · Esc thôi vẽ / bỏ chọn vùng / về trang đang xem · Ctrl+Z hoàn tác.
    fn phim(&mut self, ctx: &egui::Context) {
        if ctx.egui_wants_keyboard_input() || egui::Popup::is_any_open(ctx) {
            return;
        }
        if self.loc_nhan.dang_luoi() {
            self.phim_luoi(ctx);
            return;
        }
        self.phim_nhan_tat_ca(ctx);
        self.phim_but(ctx);
        use egui::Key;
        // Crop có vùng đang chọn: mũi tên dời khung (Alt + mũi tên: cạnh phải / dưới) thay vì đổi trang / file
        let dang_dich_khung = self.cong_cu == CongCu::Crop && !self.bo.chon.is_empty();
        let (tab, (len, xuong, dau, cuoi), xoa, hoan_tac, thoat, phong_to, thu_nho, vua, chon_het, f1, mo_file, mo_tm) = ctx.input_mut(|i| {
            (
                i.consume_key(egui::Modifiers::NONE, Key::Tab),
                {
                    // Phím trang chỉ khi không giữ Alt / Ctrl (Alt+← → là đổi file)
                    let tron = !i.modifiers.alt && !i.modifiers.command;
                    (
                        tron && (i.key_pressed(Key::PageUp) || (!dang_dich_khung && (i.key_pressed(Key::ArrowLeft) || i.key_pressed(Key::ArrowUp)))),
                        tron && (i.key_pressed(Key::PageDown) || (!dang_dich_khung && (i.key_pressed(Key::ArrowRight) || i.key_pressed(Key::ArrowDown)))),
                        tron && i.key_pressed(Key::Home),
                        tron && i.key_pressed(Key::End),
                    )
                },
                i.key_pressed(Key::Delete) || i.key_pressed(Key::Backspace),
                i.modifiers.command && i.key_pressed(Key::Z),
                i.key_pressed(Key::Escape),
                i.key_pressed(Key::Plus) || (i.key_pressed(Key::Equals) && i.modifiers.shift),
                i.key_pressed(Key::Minus) && !i.modifiers.command,
                i.key_pressed(Key::Equals) && !i.modifiers.shift && !i.modifiers.command,
                i.modifiers.command && i.key_pressed(Key::A),
                i.key_pressed(Key::F1),
                i.modifiers.command && !i.modifiers.shift && i.key_pressed(Key::O),
                i.modifiers.command && i.modifiers.shift && i.key_pressed(Key::O),
            )
        });
        if ctx.input(|i| i.key_pressed(Key::Space) && !i.modifiers.any()) && self.dang_mo() && !self.kho_trang.is_empty() {
            self.mo_phong_to_trang(self.trang.min(self.so_trang_xem() - 1));
        }
        let (xoay, nghieng, ve_0, file_truoc, file_sau) = ctx.input(|i| {
            let m = i.modifiers;
            let chi_phim = !m.command && !m.alt;
            let buoc = if m.alt { 50 } else if m.shift { 10 } else { 1 };
            (
                (i.key_pressed(Key::R) && chi_phim).then_some(if m.shift { 180 } else { 90 }),
                (i.key_pressed(Key::OpenBracket) && !m.command).then_some(-buoc).or_else(|| (i.key_pressed(Key::CloseBracket) && !m.command).then_some(buoc)),
                i.key_pressed(Key::Num0) && chi_phim,
                m.alt && !dang_dich_khung && i.key_pressed(Key::ArrowLeft),
                m.alt && !dang_dich_khung && i.key_pressed(Key::ArrowRight),
            )
        });
        if dang_dich_khung {
            if let Some((dx, dy, canh)) = phim_dich_khung(ctx) {
                self.dich_khung_phim(dx, dy, canh);
            }
        }
        if tab && self.dang_mo() {
            self.chon_cong_cu(self.cong_cu.doi());
        }
        if tab {
            // Tab của egui chuyển tiêu điểm trước khi ta đọc phím: trả tiêu điểm về để Space / Enter không bấm nhầm nút
            ctx.memory_mut(|m| {
                if let Some(id) = m.focused() {
                    m.surrender_focus(id);
                }
            });
        }
        if file_truoc && self.chon > 0 && self.mot_file.is_none() {
            self.chon_file(self.chon - 1);
        }
        if file_sau && self.mot_file.is_none() {
            self.chon_file(self.chon + 1);
        }
        if let Some(d) = xoay {
            self.xoay_chon(d);
        }
        if let Some(b) = nghieng {
            self.nghieng_them(b);
        }
        if ve_0 && self.dang_mo() && !self.chan_hinh_hoc_da_ghi_de() {
            let muc = self.muc();
            if self.co_the_ap(&muc) {
                self.bo.nghieng_ve_0(&muc);
            }
        }
        if len && self.trang > 0 {
            self.sang_trang(self.trang - 1);
        }
        if xuong {
            self.sang_trang(self.trang + 1);
        }
        if dau {
            self.sang_trang(0);
        }
        if cuoi {
            self.sang_trang(u32::MAX);
        }
        if xoa && !self.bo.net_chon.is_empty() && self.bo.chon.is_empty() {
            let n = self.bo.xoa_cac_net(&self.bo.net_chon.clone());
            self.bao(format!("Đã xoá {n} nét bút · Ctrl+Z để hoàn tác"));
        } else if xoa && !self.bo.chon.is_empty() {
            // Xoá vùng chọn kèm nét bút đang chọn (cùng 1 lượt hoàn tác như nhau: mỗi bên 1 bước)
            if !self.bo.net_chon.is_empty() {
                self.bo.xoa_cac_net(&self.bo.net_chon.clone());
            }
            let ve = self.bo.chi_vung_ve_cua(&self.bo.chon.clone(), self.cong_cu);
            if ve.is_empty() {
                self.bao("Vùng cạnh / góc: bỏ bằng cách bấm lại trên biểu tượng");
            } else {
                let n = self.bo.xoa(&ve);
                self.bao(format!("Đã xoá {n} vùng · Ctrl+Z để hoàn tác"));
            }
        }
        if hoan_tac {
            self.hoan_tac_chinh();
        }
        if thoat {
            if self.huy_keo() {
                // Đang kéo vùng / khung: trả về như trước lúc kéo
            } else if self.ve.is_some() {
                self.ve = None;
            } else if self.but.bat {
                self.bat_but();
            } else if !self.bo.net_chon.is_empty() {
                self.bo.net_chon.clear();
            } else if !self.bo.chon.is_empty() {
                self.bo.chon.clear();
            } else if self.chon_trang.nhieu() {
                self.chon_trang.ve_trang_xem(self.trang);
            }
        }
        if phong_to {
            self.phong(10.0);
        }
        if thu_nho {
            self.phong(-10.0);
        }
        if vua {
            self.ty_le = TyLe::VuaNgang;
            self.cuon_toi = Some(self.trang);
        }
        if chon_het && self.dang_mo() {
            if self.tieu_diem_trang && self.bo.chon.is_empty() && self.so_trang_xem() > 0 {
                self.chon_trang.chon_het(self.so_trang_xem());
            } else {
                let cc = self.cong_cu;
                self.bo.chon = self.bo.tat_ca().into_iter().filter(|c| self.bo.lay(*c).is_some_and(|z| sua_vung::hien_trong(cc, z))).collect();
                if cc == CongCu::XoaGhim {
                    self.bo.net_chon = self.bo.moi_net();
                }
            }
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

    /// Bấm 1 góc / mép trên thanh công cụ: bật (theo phạm vi: Mọi / Lẻ / Chẵn → chung, Trang chọn → từng trang chọn) /
    /// tắt. Ở Crop là dải cắt mép (3 %), ở Xóa ghim là vùng xoá.
    fn bat_tat_co_san(&mut self, v: ViTri) {
        if self.cong_cu == CongCu::Crop && self.chan_hinh_hoc_da_ghi_de() {
            return;
        }
        let muc = self.muc();
        if !self.co_the_ap(&muc) {
            return;
        }
        self.bo.bat_tat(v, self.cong_cu == CongCu::Crop, &muc, self.trang);
    }

    /// Thêm vùng vẽ (vùng xoá / bảo vệ / vô đối, hoặc khung giữ ở Crop) theo phạm vi: Mọi / Lẻ / Chẵn → vùng chung;
    /// Trang chọn / Vô đối → mỗi trang chọn 1 vùng riêng (trang vừa vẽ nằm ngoài lựa chọn nhiều trang thì chỉ trang đó).
    fn them_ve(&mut self, khung: (f64, f64, f64, f64), trang: u32) {
        let Some(loai) = self.ve else { return };
        let loai = if loai == LoaiVung::Xoa && self.loc_trang == LocTrang::VoDoi { LoaiVung::VoDoi } else { loai };
        if loai.la_cat() && self.chan_hinh_hoc_da_ghi_de() {
            return;
        }
        let muc = self.muc_ve(trang);
        // Khung giữ vẽ trên trang đã xoay → lưu theo trang gốc; Frame khổ giấy lưu mm theo khổ giấy, còn lại lưu lề mm
        if loai == LoaiVung::Giu {
            let (x, y, rong, cao) = khung_ve_goc(khung, self.bd_hien.get(trang as usize).map_or(0, |b| b.xoay));
            let goc = KhungCat { x, y, rong, cao };
            let kho = self.bo.kho_goc_mm(trang);
            // Khung vẽ đúng tỉ lệ khổ giấy của Frame ▾ → khung khổ giấy (tự đổi chiều theo trang); vẽ tự do (Shift) hoặc
            // Frame Tự do / Theo nội dung → lề mm
            let theo_kho = self.kho_cat.mm().is_some_and(|(w, h)| {
                let ra = KhungGiu::kho_tu_ti_le(goc, kho);
                matches!(ra, KhungGiu::Kho { rong, cao, .. } if ((rong / cao) / (w as f64 / h as f64) - 1.0).abs() < 0.02)
            });
            let k = if theo_kho { KhungGiu::kho_tu_ti_le(goc, kho) } else { KhungGiu::le_tu_ti_le(goc, kho) };
            self.them_khung_giu(k, trang);
            return;
        }
        if !self.bo.them_ve(khung, loai, &muc) && matches!(muc, Muc::Rieng(_)) && self.bo.id_file.is_none() {
            self.loi = Some("Không đọc được PDF này — không vẽ được vùng riêng".into());
        }
    }

    /// Mức của vùng vừa vẽ ở `trang`: Mọi / Lẻ / Chẵn → chung; Trang chọn / Vô đối → mỗi trang chọn 1 vùng riêng (trang
    /// vừa vẽ nằm ngoài lựa chọn nhiều trang thì chỉ trang đó).
    fn muc_ve(&self, trang: u32) -> Muc {
        match self.loc_trang {
            LocTrang::TatCa => Muc::Chung(ApTrang::TatCa),
            LocTrang::Le => Muc::Chung(ApTrang::Le),
            LocTrang::Chan => Muc::Chung(ApTrang::Chan),
            LocTrang::TrangChon | LocTrang::VoDoi => Muc::Rieng(self.chon_trang.ds_ve(trang, self.so_trang_xem())),
        }
    }

    /// Thêm khung giữ `khung` theo phạm vi đang chọn (như `them_ve`).
    pub(super) fn them_khung_giu(&mut self, khung: KhungGiu, trang: u32) {
        if self.chan_hinh_hoc_da_ghi_de() {
            return;
        }
        let muc = self.muc_ve(trang);
        if !self.bo.them_giu(khung, &muc) && matches!(muc, Muc::Rieng(_)) && self.bo.id_file.is_none() {
            self.loi = Some("Không đọc được PDF này — không vẽ được vùng riêng".into());
        }
    }

    /// Tên vùng như prototype: "Góc trên trái", "Xóa 2", "Bảo vệ 1", "Vô đối 1".
    fn ten_vung(&self, c: ChonVung) -> String {
        let Some(z) = self.bo.lay(c) else { return String::new() };
        if z.vi_tri != ViTri::Tay {
            return z.vi_tri.ten().to_string();
        }
        let cung: Vec<ChonVung> = self.bo.tat_ca().into_iter().filter(|x| self.bo.lay(*x).is_some_and(|v| v.vi_tri == ViTri::Tay && v.loai == z.loai)).collect();
        let so = cung.iter().position(|x| *x == c).map_or(0, |i| i + 1);
        let ten = match z.loai {
            LoaiVung::Xoa => "Xóa",
            LoaiVung::BaoVe => "Bảo vệ",
            LoaiVung::VoDoi => "Vô đối",
            LoaiVung::Cat => "Cắt",
            LoaiVung::Giu => "Giữ",
        };
        format!("{ten} {so}")
    }

    /// Dòng Làm tiếp gần đây khi rời màn.
    pub fn muc_gan_day(&self) -> Option<crate::giao_dien::gan_day::MucGanDay> {
        use crate::giao_dien::gan_day::{ChucNang, MucGanDay, TinhTrang};
        let tm = self.thu_muc.as_ref()?;
        // Mở đúng 1 file PDF → dòng của file đó (loại File); mở thư mục → dòng của thư mục
        let duong_dan = self.mot_file.as_ref().unwrap_or(tm);
        let tinh = match self.so_da_xoa {
            Some((ok, tong)) => TinhTrang { chu: format!("Đã xoá ghim {ok}/{tong} file"), xong: ok as u32, tong: tong as u32, loi: ok < tong },
            None => TinhTrang { chu: format!("{} file", self.ds.len()), ..Default::default() },
        };
        Some(MucGanDay::moi(ChucNang::XoaGhim, duong_dan.display().to_string(), tinh))
    }
}

/// Mũi tên đang bấm để dời khung giữ: `(dx, dy, chỉ cạnh)` — mm (Shift 5 mm, còn lại 1 mm), `Alt` = chỉ dời cạnh phải /
/// dưới; `None` khi không bấm mũi tên (hoặc giữ Ctrl / Cmd).
fn phim_dich_khung(ctx: &egui::Context) -> Option<(f64, f64, bool)> {
    use egui::Key;
    ctx.input(|i| {
        let m = i.modifiers;
        if m.command {
            return None;
        }
        let buoc = if m.shift { 5.0 } else { 1.0 };
        let (dx, dy) = if i.key_pressed(Key::ArrowLeft) {
            (-buoc, 0.0)
        } else if i.key_pressed(Key::ArrowRight) {
            (buoc, 0.0)
        } else if i.key_pressed(Key::ArrowUp) {
            (0.0, -buoc)
        } else if i.key_pressed(Key::ArrowDown) {
            (0.0, buoc)
        } else {
            return None;
        };
        Some((dx, dy, m.alt))
    })
}

/// Tên phạm vi trang của vùng (combo Vùng, menu chuột phải, hộp xác nhận).
fn ten_pham_vi(ap: ApTrang) -> String {
    match ap {
        ApTrang::TatCa => "mọi trang".into(),
        ApTrang::Le => "trang lẻ".into(),
        ApTrang::Chan => "trang chẵn".into(),
        ApTrang::MotTrang(t) => format!("trang {}", t + 1),
    }
}

/// Số trang + cỡ từng trang của 1 PDF (lỗi → 0 trang).
fn doc_thong_tin_file(p: &Path) -> ThongTinFile {
    let Ok(d) = mupdf::Document::open(p.to_string_lossy().as_ref()) else { return ThongTinFile::default() };
    let n = d.page_count().unwrap_or(0).max(0);
    let trang = (0..n)
        .map(|i| {
            d.load_page(i)
                .and_then(|pg| pg.bounds())
                // Cùng cách đo với màn Đếm: điểm PDF, làm tròn 3 số lẻ
                .map(|b| (((b.x1 - b.x0) as f64 * 1000.0).round() / 1000.0, ((b.y1 - b.y0) as f64 * 1000.0).round() / 1000.0))
                .unwrap_or((595.276, 841.89))
        })
        .collect();
    ThongTinFile { so_trang: n as u32, trang }
}

/// "1-3, 7, >10, <=5" → bộ kiểm số (`None` = chuỗi trống / không hiểu).
pub fn khop_so(txt: &str) -> Option<Box<dyn Fn(u32) -> bool>> {
    let mut ds: Vec<Box<dyn Fn(u32) -> bool>> = Vec::new();
    for p in txt.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        let so = |s: &str| s.trim().parse::<u32>().ok();
        if let Some((a, b)) = p.split_once('-') {
            if let (Some(a), Some(b)) = (so(a), so(b)) {
                ds.push(Box::new(move |n| n >= a && n <= b));
            }
        } else if let Some(r) = p.strip_prefix(">=") {
            if let Some(a) = so(r) {
                ds.push(Box::new(move |n| n >= a));
            }
        } else if let Some(r) = p.strip_prefix("<=") {
            if let Some(a) = so(r) {
                ds.push(Box::new(move |n| n <= a));
            }
        } else if let Some(r) = p.strip_prefix('>') {
            if let Some(a) = so(r) {
                ds.push(Box::new(move |n| n > a));
            }
        } else if let Some(r) = p.strip_prefix('<') {
            if let Some(a) = so(r) {
                ds.push(Box::new(move |n| n < a));
            }
        } else if let Some(a) = so(p) {
            ds.push(Box::new(move |n| n == a));
        }
    }
    if ds.is_empty() {
        None
    } else {
        Some(Box::new(move |n| ds.iter().any(|f| f(n))))
    }
}

/// File có ≥ 1 trang (trong dải) khớp khổ + chiều đã chọn; khổ theo quy tắc Đếm trang A4 `qt`.
pub fn khop_nang_cao(tt: &ThongTinFile, l: &LocNangCao, qt: &crate::chung::pdf::dem::QuyTac) -> bool {
    let trong = khop_so(&l.dai);
    tt.kho_chieu(qt).enumerate().any(|(i, (kho, ngang))| trong.as_ref().is_none_or(|f| f(i as u32 + 1)) && l.kho.get(kho).copied().unwrap_or(false) && if ngang { l.ngang } else { l.doc })
}

/// Khổ (A0..A7) và chiều (ngang, dọc) **có mặt** trong các file đã đọc — ô lọc không có trang nào thì mờ.
pub fn co_mat(ds: &[Option<ThongTinFile>], qt: &crate::chung::pdf::dem::QuyTac) -> ([bool; 8], bool, bool) {
    let (kho, ngang, doc) = dem_file(ds, qt);
    (kho.map(|n| n > 0), ngang > 0, doc > 0)
}

/// Số file có ít nhất 1 trang mỗi khổ (A0..A7), có trang ngang, có trang dọc — hiện cạnh từng ô lọc.
pub fn dem_file(ds: &[Option<ThongTinFile>], qt: &crate::chung::pdf::dem::QuyTac) -> ([usize; 8], usize, usize) {
    let (mut kho, mut ngang, mut doc) = ([0usize; 8], 0, 0);
    for t in ds.iter().flatten() {
        let (mut k1, mut n1, mut d1) = ([false; 8], false, false);
        for (k, n) in t.kho_chieu(qt) {
            k1[k] = true;
            if n {
                n1 = true;
            } else {
                d1 = true;
            }
        }
        for (a, b) in kho.iter_mut().zip(k1) {
            *a += b as usize;
        }
        ngang += n1 as usize;
        doc += d1 as usize;
    }
    (kho, ngang, doc)
}

#[cfg(test)]
pub(crate) mod tests;
