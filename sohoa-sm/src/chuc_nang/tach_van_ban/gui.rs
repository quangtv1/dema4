//! Màn "Tách văn bản": hàng thư mục + Phân tích nền, tab Hồ sơ (bảng hồ sơ, lưới gộp mọi trang để duyệt và
//! gán nhãn kiểu Explorer), dòng đáy. Đặc tả = `plans/261027-1736-tach-van-ban-tu-dong/prototype-tach-van-ban.html`.
//!
//! File này giữ trạng thái màn (`ManTach`, `Viec`, hằng số lưới); phần xử lý / vẽ chia theo vùng màn ở các file con.

pub mod bang_trang;
mod dem_lop_chu;
mod quet_nen;
mod cat_nang_cao;
pub mod nut_tach;
pub mod phong_to;
pub mod tab_van_ban;
pub mod van_ban;
pub mod xem_trang;

mod anh_ai;
mod anh_da_sua;
mod bang_ho_so;
mod do_nhip;
mod hop_dau_ra;
mod du_lieu;
mod kieu_red_hat;
mod loc_ho_so;
mod luoi;
pub mod sap_xep;
mod thanh_cong_cu;
mod ve;
mod xu_ly_viec;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_hien_thi;
#[cfg(test)]
mod tests_loc_ho_so;
#[cfg(test)]
mod tests_dem_thao_tac;
#[cfg(test)]
mod tests_hieu_nang;
#[cfg(test)]
mod tests_cap_nhat_luu;
#[cfg(test)]
mod tests_vi_tri_luu;


use bang_ho_so::cot_trai_panel;
use crate::giao_dien::bang::{bat_dau_bang, ke_duoi, o_so, cao_dau_bang, LE_O_BANG, VACH_DONG};
use crate::giao_dien::cot_trai;
use thanh_cong_cu::{ngan, ngan_nho, nhom_nut, nut_nhom, nut_thu_phong, nut_xoay, NoiDungNut, MAU_S};

use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::Receiver;
use std::sync::Arc;
use std::time::Instant;

use eframe::egui::{Color32, Pos2, Rect};

use crate::chung::phan_tich::hang_doi::{self, HangDoi, SuKienPhanTich};
use crate::chuc_nang::tach_van_ban::core::dem_thao_tac;
use crate::chuc_nang::tach_van_ban::core::nhan::Nhan;
use crate::chuc_nang::tach_van_ban::core::phien::PhienPhanTich;
use crate::giao_dien::anh_nho::{self, AnhNho, YeuCau};
use bang_trang::{BangTrang, HienThiTrang, KhoiVanBan, Loc, Sap};
// Tên `chon` giữ cho các file con chưa đổi đường dẫn (`du_lieu`, `ve`).
use crate::giao_dien::bo_chon::{self as chon, BoChon};

/// Nấc cỡ ảnh lưới (bề ngang ô, px) dùng chung tab Hồ sơ và Văn bản. 100 % = `PX_100` (cỡ trang ở hộp phóng to
/// của prototype); nấc cuối 1075 px = 250 % như khi bấm vào từng trang. Ô lớn hơn khung thì co vừa bề ngang.
pub const NAC_ANH: [f32; 12] = [56.0, 72.0, 88.0, 110.0, 140.0, 180.0, 230.0, 300.0, 430.0, 645.0, 860.0, 1075.0];
pub const PX_100: f32 = 430.0;

/// Phần trăm hiển thị của 1 nấc lưới.
pub fn phan_tram_nac(nac: u8) -> u32 {
    (NAC_ANH[(nac as usize).min(NAC_ANH.len() - 1)] / PX_100 * 100.0).round() as u32
}

/// Cỡ ô thật: nấc đã chọn nhưng không rộng hơn bề ngang khung (chừa lề 2 bên + khe).
pub(super) fn co_vua_khung(nac: u8, rong_khung: f32) -> f32 {
    NAC_ANH[(nac as usize).min(NAC_ANH.len() - 1)].min((rong_khung - 2.0 * LE - DEM_O).max(NAC_ANH[0]))
}
/// Lưới như prototype: cột tối thiểu = ảnh + 22 px, khe 12 px, hàng cách nhau đủ cho 2 dòng chữ + khe.
pub(super) const DEM_O: f32 = 22.0;
pub(super) const KHE_X: f32 = 12.0;
pub(super) const KHE_Y: f32 = 36.0;
/// 2 dòng chữ dưới ảnh.
const CAO_CHU: f32 = 30.0;
pub(super) const LE: f32 = 12.0;
const SU_KIEN_MOI_KHUNG: usize = 5_000;

pub(super) const NEN_HOVER: Color32 = Color32::from_rgb(0xE5, 0xF3, 0xFF);
pub(super) const VIEN_CHON: Color32 = Color32::from_rgb(0x99, 0xD1, 0xFF);
pub(super) use crate::giao_dien::luoi_chon::XANH_NUT;
pub(super) const CAM: Color32 = Color32::from_rgb(0xE0, 0x7A, 0x10);
const VANG: Color32 = Color32::from_rgb(0xD4, 0xA0, 0x00);
const NEN_TRANG_NHAN: Color32 = Color32::from_rgb(0xEA, 0xF3, 0xFC);
pub(super) const NEN_ANH_CHO: Color32 = Color32::from_rgb(0xE6, 0xE6, 0xE6);
/// Xanh lá của Điểm cắt / Nghi cắt: viền + chữ, nền bao quanh ô, nền chân ô.
pub(super) const XANH_CAT: Color32 = Color32::from_rgb(0x1E, 0x8E, 0x3E);
pub(super) const NEN_O_CAT: Color32 = Color32::from_rgb(0xE3, 0xF5, 0xE7);
const NEN_CHAN_CAT: Color32 = Color32::from_rgb(0xBF, 0xE6, 0xC8);
/// Nền ô đang mang con trỏ (tiêu điểm bàn phím): khác hẳn các nền còn lại để thấy mũi tên đang đứng ở đâu.
pub(super) const NEN_CON_TRO: Color32 = Color32::from_rgb(0xBF, 0xDD, 0xFF);
pub(super) const VIEN_CON_TRO: Color32 = Color32::from_rgb(0x2F, 0x7F, 0xD9);

/// Dấu tích báo "đã áp thay đổi" hiện trong bấy nhiêu giây rồi mờ hẳn; không chặn thao tác kế tiếp.
pub(super) const HIEN_DAU_TICH: f64 = 0.5;

/// Dấu tích trắng trên nền tròn xanh lá theo `tien` 0..1: nở ra ở phần đầu, mờ dần ở nửa sau.
pub(super) fn ve_dau_tich(p: &eframe::egui::Painter, tam: eframe::egui::Pos2, ban_kinh: f32, tien: f32) {
    if !(0.0..1.0).contains(&tien) {
        return;
    }
    let no = 1.0 - (1.0 - (tien / 0.3).min(1.0)).powi(3);
    let mo = no * (1.0 - ((tien - 0.5) / 0.5).clamp(0.0, 1.0));
    let bk = ban_kinh * (0.5 + 0.5 * no);
    p.circle_filled(tam, bk * 1.13, Color32::from_white_alpha((200.0 * mo) as u8));
    p.circle_filled(tam, bk, XANH_CAT.gamma_multiply(mo));
    let d = |x: f32, y: f32| tam + eframe::egui::vec2(x, y) * bk;
    p.add(eframe::egui::Shape::line(vec![d(-0.45, 0.02), d(-0.12, 0.34), d(0.48, -0.30)], eframe::egui::Stroke::new(bk * 0.16, Color32::from_white_alpha((255.0 * mo) as u8))));
}

/// Nền chân ô (vùng chữ dưới ảnh) theo loại trang — luôn tô để nhìn lướt là biết loại.
pub(super) fn nen_chan(t: &bang_trang::TrangMeta) -> Color32 {
    match t.nhan() {
        Nhan::Split | Nhan::Dau => NEN_CHAN_CAT,
        Nhan::Index => Color32::from_rgb(0xD2, 0xDF, 0xF7),
        Nhan::Trang => Color32::from_rgb(0xE4, 0xE7, 0xEC),
        Nhan::NoiDung if t.nghi_trang() => Color32::from_rgb(0xFB, 0xEE, 0xBF),
        Nhan::NoiDung if t.nghi_xoay().is_some() => Color32::from_rgb(0xFD, 0xE2, 0xC6),
        Nhan::NoiDung if t.nghi_tach() => NEN_CHAN_CAT,
        Nhan::NoiDung => Color32::from_rgb(0xF1, 0xF2, 0xF4),
    }
}

/// Viền ảnh trang theo loại: (màu, độ dày trên lưới). Mọi viền đều nét liền; loại trang phân biệt bằng màu + nền chân ô.
pub(super) fn vien_trang(t: &bang_trang::TrangMeta) -> (Color32, f32) {
    match t.nhan() {
        Nhan::Index => (crate::giao_dien::chu_de::XANH_COBALT, 1.0),
        Nhan::Trang => (crate::giao_dien::chu_de::XANH_COBALT, 1.0),
        Nhan::Split | Nhan::Dau => (XANH_CAT, 1.0),
        Nhan::NoiDung if t.nghi_trang() => (VANG, 1.0),
        Nhan::NoiDung if t.nghi_xoay().is_some() => (CAM, 1.0),
        Nhan::NoiDung if t.nghi_tach() => (XANH_CAT, 1.0),
        Nhan::NoiDung => (crate::giao_dien::chu_de::VIEN_NHAT, 1.0),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    HoSo,
    VanBan,
}

enum Chay {
    /// Đang tìm PDF + đọc dung lượng / cache.
    Mo { nhan: Receiver<PhienPhanTich>, dung: Arc<AtomicBool> },
    PhanTich { nhan: Receiver<SuKienPhanTich>, hang: Arc<HangDoi>, tong: usize, xong: usize, loi: usize, bat_dau: Instant, xep: hang_doi::XepThuTu<KetQuaVe>, ghi_luc: Instant },
}

/// Kết quả 1 trang chờ tới lượt hiển thị (nhiều luồng về lệch thứ tự).
enum KetQuaVe {
    Trang(crate::chung::phan_tich::phan_tich_trang::KetQuaTrang, Option<crate::chung::pdf::anh::Anh>),
    Loi,
}

/// Việc người dùng bấm trong lúc vẽ (thực hiện sau khi vẽ xong để khỏi vướng mượn).
#[derive(Debug, Clone, Copy, PartialEq)]
enum Viec {
    Gan(Nhan),
    Xoa,
    KhoiPhuc,
    Xoay(u16),
    XoayDeXuat,
    VeGoc,
    XacNhanXoay,
    DuyetNghiTrang(Nhan),
    /// Chọn nhãn sẽ áp khi Enter trong bộ lọc Nghi trắng (chưa đổi gì).
    ChonNghi(Nhan),
    /// Hộp phóng to (nhóm Tất cả / Index / Trắng / Điểm cắt): áp nhãn đã chọn cho trang đang xem rồi sang trang kế.
    ApNhanHop(Nhan),
    HoanTac,
    LamLai,
    ChonTat,
    BoChon,
    DatLoc(Loc),
    DatSap(Sap),
    /// Đổi trạng thái Hiển thị (ẩn trang theo loại).
    DatAn(HienThiTrang),
    CoAnh(i32),
    LuuNhan,
    /// Bấm nhãn góc "Trắng?" / góc đề xuất ngoài bộ lọc → mở bộ lọc, chọn sẵn trang.
    MoLoc(Loc, u32),
    /// Hộp phóng to tại trang (thứ tự = danh sách đang xem).
    PhongTo(u32),
    /// Tab Văn bản: văn bản trước / sau, tới văn bản thứ i, bỏ trang khỏi văn bản, chế độ xem, nấc cỡ/tỷ lệ.
    DoiVb(i32),
    DenVb(usize),
    BoKhoiVb,
    CheDoVb(crate::chung::cau_hinh::CheDoVb),
    NacVb(i32),
    /// Kéo thả trang (trang đang kéo, chỗ thả) trong tab Hồ sơ / tab Văn bản.
    KeoTha(u32, sap_xep::Dich),
    /// Tab Văn bản: thả trang đang kéo lên 1 văn bản khác (cột trái) → vào cuối văn bản đó.
    KeoVaoVb(u32, usize),
    /// Đảo ngược thứ tự các trang đang chọn trong chính các vị trí của chúng.
    DaoNguoc,
    /// Mở / đóng ô nổi Cắt nâng cao.
    MoCatNangCao,
    /// Sang tab Văn bản xem các file Cắt nâng cao tạo ra (nháy dòng đổi).
    XemFileCat,
}

impl Viec {
    /// Việc sửa dữ liệu làm việc (tính vào bộ đếm thao tác khi thật sự đổi gì): không gồm hoàn tác / làm lại và các
    /// việc chỉ chọn, lọc, sắp xếp, hiển thị, zoom.
    fn la_sua(self) -> bool {
        matches!(
            self,
            Viec::Gan(_) | Viec::Xoa | Viec::KhoiPhuc | Viec::Xoay(_) | Viec::XoayDeXuat | Viec::VeGoc | Viec::XacNhanXoay | Viec::DuyetNghiTrang(_) | Viec::BoKhoiVb | Viec::KeoTha(..) | Viec::KeoVaoVb(..) | Viec::DaoNguoc
        )
    }
}

pub struct ManTach {
    pub thu_muc: String,
    phien: Option<PhienPhanTich>,
    pub bang: Option<BangTrang>,
    chay: Option<Chay>,
    pub tab: Tab,
    pub chon: BoChon,
    pub loc: Loc,
    /// Mục đang chọn trong menu lọc (nhớ khi đang xem Điểm cắt).
    loc_menu: Loc,
    pub ho_so_loc: Option<u32>,
    pub sap: Sap,
    /// Ẩn trang theo loại (Sắp xếp ▸ Hiển thị): một trạng thái dùng chung cho lưới và hộp Xem lớn.
    pub an: HienThiTrang,
    thu_tu: Vec<u32>,
    /// Khối văn bản của lưới khi Sắp xếp = Lát văn bản (rỗng ở chế độ khác).
    khoi_vb: Vec<KhoiVanBan>,
    khoa_thu_tu: Option<(Loc, Option<u32>, Sap, HienThiTrang, u64, u64)>,
    ten_hien: Vec<String>,
    /// Tên hồ sơ ở cột trái: `ten_hien` + đuôi gốc (`.pdf` / `.PDF`).
    ten_cot: Vec<String>,
    bao: Option<(String, Instant)>,
    /// Thông báo nổi góc dưới phải khi duyệt Nghi trắng (lưới hoặc hộp phóng to): "… được gán nhãn: …", tự ẩn.
    bao_noi: Option<(String, Instant)>,
    /// Backspace đang chờ (xem `backspace_xoa`): bộ gõ tiếng Việt gửi Backspace + chữ có dấu khi sửa chữ vừa gõ.
    cho_backspace: Option<Instant>,
    /// Vị trí dòng "Tự động lưu index_and_blank.txt" (khung trước): thông báo nổi hiện ngay phía trên dòng này.
    o_luu_nhan: Option<Rect>,
    /// Khung hộp Xem lớn (khung trước): thông báo gán nhãn hiện trong hộp, căn phải theo mép hộp.
    khung_phong_to: Option<Rect>,
    /// Khung trắng vùng làm việc (hàng tab + danh sách + lưới), khung trước: thông báo nổi nằm trong khung này.
    khung_view: Option<Rect>,
    /// Mép phải cột trái (khung trước): nút thu gọn / mở rộng ở hàng tab căn thẳng mép này.
    phai_cot_trai: Option<f32>,
    /// Vùng lưới xem PDF của tab đang mở (dưới thanh công cụ), khung trước: thông báo nổi nằm trong rect này.
    khung_luoi: Option<Rect>,
    /// Trang đang chọn cuối cùng của từng bộ lọc (Tất cả, Index, Nghi trắng…): quay lại bộ lọc thì chọn lại trang đó;
    /// lần đầu vào bộ lọc (sau Phân tích) thì cuộn về đầu danh sách. Xoá khi đổi thư mục / phân tích lại.
    vi_tri_loc: std::collections::HashMap<Loc, u32>,
    /// Nhãn đang chọn để duyệt Nghi trắng: (trang tiêu điểm, nhãn). I / C / S / B chọn, Enter áp.
    chon_nghi: Option<(u32, Nhan)>,
    pub(crate) trang_thai: String,
    so_cot: usize,
    /// Số hàng lưới thấy được (PageUp / PageDown dời đúng 1 vùng nhìn).
    so_hang_nhin: usize,
    /// Kéo khung: điểm bắt đầu (toạ độ nội dung lưới).
    keo_tu: Option<Pos2>,
    /// Đang giữ chuột trên trang đã chọn để kéo đổi thứ tự (cả 2 tab).
    giu_trang: Option<crate::giao_dien::luoi_chon::GiuTrang>,
    /// Tab Văn bản: văn bản (cột trái) đang nằm dưới con trỏ lúc kéo trang — chỗ nhận trang ngoài lưới.
    vb_duoi_tro: Option<usize>,
    cuon_toi: Option<u32>,
    dang_xem: Vec<u32>,
    hoi_phan_tich_lai: bool,
    /// Chế độ lưu tay còn nhãn chưa lưu mà định rời thư mục: hỏi Lưu / Bỏ / Huỷ rồi làm việc đang chờ.
    hoi_luu: Option<ViecChoLuu>,
    /// Người dùng chọn Bỏ: việc đang chờ chạy tiếp không lưu nhãn (một lần).
    bo_luu: bool,
    /// Cấu hình đang ở chế độ lưu nhãn bằng tay (cập nhật mỗi khung hình).
    luu_tay: bool,
    /// Bộ đếm thao tác của thư mục đang mở (nạp từ kho lúc mở; +1 mỗi lần sửa, xem `dem_them`).
    dem: dem_thao_tac::DemThaoTac,
    /// Bộ đếm có thay đổi chưa ghi kho (ghi cùng nhịp lưu nhãn trong `luu_vao_kho`).
    dem_doi: bool,
    /// Ô trang vừa chèn / đổi chỗ / đảo thứ tự: nháy viền + nền xanh nhạt ngắn trên lưới.
    nhay_o: Option<(Vec<u32>, Instant)>,
    /// Popup mở lại thư mục làm dở: bộ đếm đã lưu (tổng, lúc cuối) khi > 0; chờ người dùng chọn.
    hoi_phien_dang_do: Option<dem_thao_tac::DemThaoTac>,
    /// Đang mở lại thư mục do bấm Cập nhật: danh sách hồ sơ trước đó (để báo số file thêm / bớt).
    cap_nhat_tu: Option<Vec<String>>,
    /// Người dùng bấm Dừng giữa lúc phân tích: nút chính thành "Phân tích tiếp" (chạy nốt trang còn thiếu, không xoá gì).
    pt_do_dang: bool,
    anh: Option<AnhNho>,
    /// Ảnh trang đã xoá ghim (dựng ở luồng nền từ lần xoá) — thay `anh` cho trang có lần xoá.
    anh_sua: Option<anh_da_sua::AnhSua>,
    /// Khối AI layout của trang (tính nền) cho lần xoá trong hộp Xem lớn.
    ai_trang: Option<anh_ai::AiTrang>,
    /// Công cụ Xóa ghim của hộp Xem lớn (công cụ, độ to bút, phạm vi, vùng bảo vệ, lớp phủ tạm).
    xg: phong_to::xoa_ghim::XoaGhimHop,
    /// Nút PDF/A của hộp Xem lớn: lớp chữ của trang đang xem.
    lop_chu: phong_to::lop_chu_xem::LopChuXem,
    /// Đếm trang có lớp chữ của các hồ sơ (mục PDF/A ở thanh đáy).
    dem_lop_chu: dem_lop_chu::DemLopChu,
    /// Quét nền đọc chữ trang scan khi bật Tạo PDF 2 lớp (kết quả dùng lại lúc Tách).
    quet_nen: quet_nen::QuetNen,
    /// Có lần xoá chưa ghi kho (lưu tự động gom ~1 s sau lần xoá cuối).
    luu_cho: Option<Instant>,
    /// Đo nhịp ẩn (biến môi trường `SOHOA_DO_NHIP=1`).
    do_nhip: do_nhip::DoNhip,
    // Tab Văn bản
    ds_vb: Vec<van_ban::MucVanBan>,
    khoa_ds_vb: Option<u64>,
    luc_tinh_vb: Option<Instant>,
    pub vb: usize,
    o_so_vb: String,
    pub chon_vb: BoChon,
    keo_tu_vb: Option<Pos2>,
    so_cot_vb: usize,
    cuon_ds_vb: bool,
    cuon_dau_vb: bool,
    dat_giua_ngang: bool,
    pub phong_to: Option<phong_to::PhongTo>,
    // Tách
    tach: Option<nut_tach::DangTach>,
    xong_tach: Option<nut_tach::XongTach>,
    chua_tach: Option<(u32, u32, u32)>,
    hoi_luu_tach: bool,
    /// Red Hat: hộp xác nhận Tách đang mở / hộp tiến độ đã bị ẩn (✕) trong lúc đang tách.
    hop_xn_tach: bool,
    /// Hộp xác nhận đã bấm "Tải mô hình rồi tách": gói PDF 2 lớp tải xong thì tách luôn.
    cho_goi_roi_tach: bool,
    an_hop_dang_tach: bool,
    /// Popup "Đầu ra khi tách" (bản nháp) và cờ mở ở khung sau (nút Kết quả tách không có cấu hình trong tay).
    hop_dau_ra: Option<hop_dau_ra::HopDauRa>,
    mo_dau_ra: bool,
    /// Kế hoạch đầu ra nhớ theo khoá (thanh dưới + popup).
    ke_hoach_nho: Vec<(u64, Arc<crate::chuc_nang::tach_van_ban::core::dau_ra::KeHoach>)>,
    /// Hỏi trước khi tách: số văn bản trùng đúng file gốc sẽ ghi đè; người dùng đã đồng ý (dùng 1 lần).
    hoi_ghi_de_goc: Option<usize>,
    dong_y_ghi_de_goc: bool,
    /// License dùng chung với màn Đếm; popup "Liên hệ Sao Mai" khi hết lượt Tách.
    pub license: Arc<crate::chung::license::KiemTra>,
    hop_license: Option<crate::giao_dien::hop_license::HopLicense>,
    tong_tt: Option<(u64, crate::chung::pdf::dem::QuyTac, van_ban::TongVanBan)>,
    /// Ảnh cần render trong khung này (gom từ lưới, xem trang, hộp phóng to rồi gửi 1 lần).
    yeu_cau_anh: Vec<YeuCau>,
    /// Cấu hình đổi trong màn (độ rộng cột, cỡ ảnh…) → app ghi `.sohoa-sm.cfg`.
    pub cfg_doi: bool,
    /// Lúc bấm Phân tích (tính tổng thời gian cả bước đọc thư mục).
    bat_dau_pt: Option<Instant>,
    /// Vừa xoá cache: không ghi lại cache cũ trong bộ nhớ cho tới lần Phân tích sau.
    khong_ghi_cache: bool,
    /// Cột trái: chuỗi tìm tab Văn bản, thu gọn (không lưu cfg: mở app luôn mở rộng), hồ sơ đã tự cuộn tới.
    /// Lọc nâng cao của cột hồ sơ (khổ / chiều trang, áp ngay), kết quả lọc hồ sơ đã tính,
    /// và quy tắc xếp khổ của Cấu hình › Đếm trang A4 (cập nhật mỗi khung từ cấu hình).
    pub(crate) loc_hs: loc_ho_so::LocKhoChieu,
    bo_loc_hs: loc_ho_so::BoLocHoSo,
    quy_tac: crate::chung::pdf::dem::QuyTac,
    tim_vb: String,
    pub trai_gon: bool,
    /// Đủ đầu vào (có thư mục) ở khung trước: cột trái co lại khi chưa đủ, tự mở khi đủ — chỉ đổi lúc trạng thái này đổi
    /// (người dùng bấm thu gọn / mở rộng tay vẫn giữ).
    du_truoc: Option<bool>,
    hs_dang_cuon: Option<u32>,
    /// Chọn thư mục (chưa Phân tích): danh sách PDF đọc nền để hiện ngay tên ở cột trái.
    xem_truoc: XemTruoc,
    /// Đang Phân tích: tiến độ từng hồ sơ (vạch dưới dòng cột trái), hồ sơ cột trái đã tự cuộn tới,
    /// lần cuối người dùng chạm cột trái / lưới (tạm dừng tự cuộn 5 s).
    tien_do_hs: cot_trai::TienDoHoSo,
    hs_pt_cuon: Option<u32>,
    trai_cham: Option<Instant>,
    luoi_cham: Option<Instant>,
    /// Phân tích vừa xong hết: chọn trang cuối của lưới Tất cả.
    nhay_het: bool,
    /// Cuộn tới `cuon_toi` đặt giữa vùng nhìn (nhảy tới trang cuối hồ sơ vừa xong).
    cuon_giua: bool,
    /// Đang gõ ô thư mục (chưa quét cho tới khi gõ xong) / hộp chọn thư mục chạy luồng riêng (Windows).
    dang_go_tm: bool,
    chon_tm: Option<Receiver<Option<PathBuf>>>,
    /// (lúc sửa, chữ ký) phần Tách của từng PDF trong kho lúc mở / lần ghi gần nhất — chỉ ghi hồ sơ có thay đổi.
    moc_kho: std::collections::HashMap<crate::chung::kho::Id, (u64, u64)>,
    /// Chữ ký phần Tách (kể cả nhãn tự động) của từng hồ sơ (đường dẫn) lúc mở / lần ghi gần nhất — chỉ ghi hồ sơ có
    /// chữ ký đổi (2 PDF giống hệt trong thư mục: chỉ bản vừa sửa, không đè qua lại).
    ck_da_ghi: std::collections::HashMap<String, u64>,
    /// Chữ ký lần xoá ghim của từng hồ sơ (đường dẫn) lúc mở / lần ghi gần nhất.
    ck_xoa_da_ghi: std::collections::HashMap<String, u64>,
    /// PDF trùng id mà khác số trang với bản ghi trong kho (file khác): không đọc, không bao giờ ghi đè.
    id_bo_qua: std::collections::HashSet<crate::chung::kho::Id>,
    /// Vừa ghi kết quả phân tích: lưu nhãn tự động theo (sau khi nhận sự kiện).
    cho_luu_kho: bool,
    /// Mở lại thư mục từ đĩa ở lần vẽ tới (sau Nhập phiên / mở từ Làm tiếp gần đây).
    cho_mo_lai: bool,
    /// Lần tách gần nhất của thư mục đang mở: (số hồ sơ, số văn bản) — cho tình trạng Làm tiếp gần đây.
    da_tach: Option<(usize, usize)>,
    /// Hộp Xuất / Nhập phiên đang mở: tắt phím tắt (modal chỉ chặn chuột).
    pub khoa_phim: bool,
    /// Cắt nâng cao: ô nổi chip, bảng huy hiệu trên lưới, dòng văn bản đang nháy (chip nằm trong `BangTrang`, không lưu).
    o_chip: cat_nang_cao::OChip,
    huy_hieu: Option<cat_nang_cao::HuyHieu>,
    nhay_vb: Option<(Vec<usize>, Instant)>,
    /// Menu Hiển thị của hộp Xem lớn đang mở (trạng thái giao diện; loại trang ẩn nằm ở `an`, dùng chung với lưới).
    pub(crate) hien_thi_mo: bool,
}

/// Danh sách hồ sơ xem trước: thư mục đã quét, kết quả đang chờ, tên hiển thị + số trang (nếu có cache).
#[derive(Default)]
struct XemTruoc {
    thu_muc: String,
    nhan: Option<Receiver<crate::chuc_nang::tach_van_ban::core::phien::XemTruocSuKien>>,
    /// Đường dẫn đầy đủ + tương đối (theo thứ tự cây), đã duyệt hết chưa (dùng lại khi bấm Phân tích).
    pdf: Vec<PathBuf>,
    tuong_doi: Vec<String>,
    da_duyet: bool,
    ten: Vec<String>,
    so_trang: Vec<Option<usize>>,
    /// Tên hiển thị tính lại tối đa 5 lần/giây khi danh sách còn đang về.
    luc_tinh_ten: Option<Instant>,
}

impl Default for ManTach {
    fn default() -> Self {
        Self {
            thu_muc: String::new(),
            phien: None,
            bang: None,
            chay: None,
            tab: Tab::HoSo,
            chon: BoChon::default(),
            loc: Loc::TatCa,
            loc_menu: Loc::TatCa,
            ho_so_loc: None,
            sap: Sap::ThuTu,
            an: HienThiTrang::default(),
            khoi_vb: Vec::new(),
            thu_tu: Vec::new(),
            khoa_thu_tu: None,
            ten_hien: Vec::new(),
            ten_cot: Vec::new(),
            bao: None,
            bao_noi: None,
            cho_backspace: None,
            o_luu_nhan: None,
            khung_phong_to: None,
            khung_view: None,
            phai_cot_trai: None,
            khung_luoi: None,
            vi_tri_loc: Default::default(),
            chon_nghi: None,
            trang_thai: String::new(),
            so_cot: 1,
            so_hang_nhin: 1,
            keo_tu: None,
            giu_trang: None,
            vb_duoi_tro: None,
            cuon_toi: None,
            dang_xem: Vec::new(),
            hoi_phan_tich_lai: false,
            hoi_luu: None,
            bo_luu: false,
            luu_tay: false,
            dem: Default::default(),
            dem_doi: false,
            nhay_o: None,
            hoi_phien_dang_do: None,
            cap_nhat_tu: None,
            pt_do_dang: false,
            anh: None,
            anh_sua: None,
            ai_trang: None,
            xg: Default::default(),
            lop_chu: Default::default(),
            dem_lop_chu: Default::default(),
            quet_nen: Default::default(),
            luu_cho: None,
            do_nhip: Default::default(),
            ds_vb: Vec::new(),
            khoa_ds_vb: None,
            luc_tinh_vb: None,
            vb: 0,
            o_so_vb: "1".into(),
            chon_vb: BoChon::default(),
            keo_tu_vb: None,
            so_cot_vb: 1,
            cuon_ds_vb: false,
            cuon_dau_vb: false,
            dat_giua_ngang: true,
            phong_to: None,
            tach: None,
            xong_tach: None,
            chua_tach: None,
            hoi_luu_tach: false,
            hop_xn_tach: false,
            cho_goi_roi_tach: false,
            an_hop_dang_tach: false,
            hop_dau_ra: None,
            mo_dau_ra: false,
            ke_hoach_nho: Vec::new(),
            hoi_ghi_de_goc: None,
            dong_y_ghi_de_goc: false,
            license: crate::chung::license::KiemTra::mac_dinh(),
            hop_license: None,
            tong_tt: None,
            yeu_cau_anh: Vec::new(),
            cfg_doi: false,
            bat_dau_pt: None,
            khong_ghi_cache: false,
            loc_hs: Default::default(),
            bo_loc_hs: Default::default(),
            quy_tac: Default::default(),
            tim_vb: String::new(),
            trai_gon: false,
            du_truoc: None,
            hs_dang_cuon: None,
            xem_truoc: XemTruoc::default(),
            tien_do_hs: Default::default(),
            hs_pt_cuon: None,
            trai_cham: None,
            luoi_cham: None,
            nhay_het: false,
            cuon_giua: false,
            dang_go_tm: false,
            chon_tm: None,
            cho_mo_lai: false,
            moc_kho: Default::default(),
            ck_da_ghi: Default::default(),
            ck_xoa_da_ghi: Default::default(),
            id_bo_qua: Default::default(),
            cho_luu_kho: false,
            da_tach: None,
            khoa_phim: false,
            o_chip: Default::default(),
            huy_hieu: None,
            nhay_vb: None,
            hien_thi_mo: false,
        }
    }
}

fn ten_loc(l: Loc) -> &'static str {
    match l {
        Loc::TatCa => "Tất cả",
        Loc::Index => "Index",
        Loc::Trang => "Trắng",
        Loc::NghiTrang => "Nghi trắng",
        Loc::NghiXoay => "Nghi xoay",
        Loc::NghiTach => "Nghi cắt",
        Loc::DiemCat => "Điểm cắt",
    }
}

/// Tên hiển thị hồ sơ: tên file bỏ `.pdf`; trùng tên ở thư mục khác → kèm thư mục cha.
pub fn ten_hien_ho_so(duong_dan: &[String]) -> Vec<String> {
    let ten = |p: &str| -> String {
        let f = p.rsplit('/').next().unwrap_or(p);
        f.strip_suffix(".pdf").or_else(|| f.strip_suffix(".PDF")).unwrap_or(f).to_string()
    };
    let mut dem = std::collections::HashMap::new();
    for p in duong_dan {
        *dem.entry(ten(p)).or_insert(0) += 1;
    }
    duong_dan
        .iter()
        .map(|p| {
            let t = ten(p);
            if dem[&t] > 1 {
                let mut phan = p.rsplit('/');
                phan.next();
                phan.next().map_or(t.clone(), |cha| format!("{cha}/{t}"))
            } else {
                t
            }
        })
        .collect()
}

/// Gắn lại đuôi gốc của file (`.pdf` / `.PDF` …) vào tên hiển thị — dùng cho cột tên hồ sơ.
pub fn kem_duoi(ten: &[String], duong_dan: &[String]) -> Vec<String> {
    ten.iter().zip(duong_dan).map(|(t, p)| format!("{t}{}", p.rfind('.').filter(|&i| !p[i..].contains('/')).map_or("", |i| &p[i..]))).collect()
}

/// Việc rời thư mục đang mở, chờ trả lời hộp "Nhãn chưa lưu" (chế độ lưu tay).
#[derive(Clone)]
pub(crate) enum ViecChoLuu {
    /// ✕ ở ô đường dẫn / menu Đóng thư mục.
    DatLai,
    /// Ô đường dẫn đã đổi sang thư mục khác.
    DoiThuMuc,
    /// Nút Cập nhật (quét lại cây thư mục).
    CapNhat,
    /// Mở thư mục từ danh sách Gần đây.
    GanDay(String),
}
