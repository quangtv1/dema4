//! Tab Kết quả bóc (prototype `#boc-tach-ket-qua`, `-dang-chay`, `-loi`, `-loc`, `-gon`, `-xong`): sidebar file (lọc, thu
//! gọn), chi tiết PDF | các trường (sửa tay → Lưu), bảng "Kết quả bóc" ở đáy; chạy hàng loạt ở luồng nền, kết quả ghi
//! `boc_tach.jsonl` sau mỗi file; popup "Đã bóc tách xong".

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::Receiver;
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, Margin, Rect, RichText, Sense, Stroke};

use super::xem_pdf::XemPdf;
use super::ManBocTach;
use crate::chuc_nang::boc_tach::core::diem_tin_cay::{DiemO, MOC_TRANG};
use crate::chuc_nang::boc_tach::core::chay::SuKien;
use crate::chuc_nang::boc_tach::core::sheet::{self, CachGhi, DichSheet};
use crate::chuc_nang::boc_tach::core::loai_tai_lieu::LoaiTaiLieu;
use crate::chuc_nang::boc_tach::core::luu::BanGhi;
use crate::chung::cau_hinh::{CachGhiSheet, CauHinhBocTach};
use crate::giao_dien::chu_de;
use crate::giao_dien::chu_de::{CHU, CHU_MO, CHU_PHU, DO, VIEN, VIEN_NHAT};
use crate::giao_dien::dinh_dang::so_nguyen;
use crate::giao_dien::bieu_tuong::{self as bt, BieuTuong};
use crate::giao_dien::khung_hop as kh;
use crate::chuc_nang::muc_luc::core::khop::chuan_hoa as dang_so;
use super::kieu_red_hat::mau_noi;

mod bang_day;
mod bo_cuc_rh;
mod chay;
pub(crate) use chay::{dich_sa, ChonSheet, NguonOk, DocTrangThaiSheet, DsChay, HuongDongBo, KeHoach, LanChayProfile, SheetChon, SheetLam};
mod hop_rh;
pub(crate) mod lo;

use bang_day::bang_day;
pub(crate) use bo_cuc_rh::ve_rh;
pub(crate) use hop_rh::{hop_xac_nhan_chay, ChonChay, ThongTinChay};

fn cao_dau() -> f32 { chu_de::khung(30.0) }
fn cao_dong() -> f32 { chu_de::khung(29.0) }
fn cao_dong_bang() -> f32 { chu_de::khung(27.0) }
fn rong_so() -> f32 { chu_de::khung(40.0) }
fn rong_trang() -> f32 { chu_de::khung(50.0) }
fn rong_truong() -> f32 { chu_de::khung(58.0) }
const RONG_GON: f32 = 44.0;
const XANH_DOC: Color32 = Color32::from_rgb(0x1E, 0x6F, 0xD0);
const NAU: Color32 = Color32::from_rgb(0x8A, 0x4B, 0x08);
const CAM_CB: Color32 = Color32::from_rgb(0xB8, 0x5F, 0x00);

/// Trạng thái 1 file.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum TrangThai {
    Cho,
    Dang,
    Xong(BanGhi),
    Loi(String),
}

impl TrangThai {
    /// Chữ cột Trường của sidebar: "x/6", "Đọc…", "-", "Lỗi".
    fn nhan(&self, n_truong: usize) -> (String, Color32) {
        match self {
            TrangThai::Cho => ("-".into(), CHU_MO),
            TrangThai::Dang => ("Đọc…".into(), XANH_DOC),
            TrangThai::Xong(b) => (format!("{}/{n_truong}", b.gia_tri.values().filter(|g| !g.is_empty()).count()), CHU),
            TrangThai::Loi(_) => ("Lỗi".into(), DO),
        }
    }
}

pub(crate) struct DangChay {
    nhan: Receiver<SuKien>,
    pub dung: Arc<AtomicBool>,
    bat_dau: Instant,
    /// Danh sách file của lần chạy — giữ cố định (lọc đổi trong lúc chạy không làm mất dòng).
    pub ds: Vec<usize>,
    /// File của lần chạy chưa có kết quả về: khoá Lưu (kết quả về sau sẽ ghi đè bản Lưu).
    chua_xong: std::collections::HashSet<usize>,
    xong: usize,
    truong_boc: usize,
    bat_dau_file: HashMap<usize, Instant>,
    dung_som: Option<String>,
    mo_hinh: String,
    ok: usize,
    /// Loại tài liệu lúc bấm Bắt đầu — luồng nền dùng đúng bộ trường này (sửa / xoá loại giữa chừng không lệch cột).
    loai: LoaiTaiLieu,
    /// Trạng thái trước khi đọc lại từng file: đọc lại bị lỗi thì giữ kết quả tốt cũ.
    truoc: HashMap<usize, TrangThai>,
    /// Bộ đếm token của từng mô hình trong lần chạy (luồng nền cộng dồn; thanh đáy hiện tổng).
    dem: Vec<Arc<crate::chuc_nang::boc_tach::core::mo_hinh::DemToken>>,
    /// Nhịp gửi yêu cầu của từng mô hình; nút ở thanh đáy chỉnh mô hình đầu tiên, Dừng huỷ hết.
    pub nhip: Vec<Arc<crate::chuc_nang::boc_tach::core::mo_hinh::NhipGoi>>,
    /// Lần chạy nhận kết quả của lô (job Vertex): xong thì dọn file lô trên bucket.
    pub lo: Option<String>,
    /// Mô hình bị loại giữa lần chạy (nhiều mô hình) kèm lý do.
    loai_mo_hinh: Vec<String>,
}

impl DangChay {
    /// Bấm Dừng: không lấy file mới, thôi chờ lượt gửi.
    pub(crate) fn dung(&self) {
        self.dung.store(true, std::sync::atomic::Ordering::Relaxed);
        for n in &self.nhip {
            n.huy();
        }
    }
}

/// Khoảng cách giữa hai yêu cầu (giây, 1 số lẻ) khi gửi `n` yêu cầu / phút.
pub(crate) fn giay_cach(n: u32) -> String {
    format!("{:.1}", 60.0 / n.max(1) as f64).replace('.', ",")
}

/// Nút chỉnh nhịp ở thanh đáy lúc đang chạy (vẽ trong bố cục phải → trái): "− 30 / phút +". Bậc 5; dưới 5 thì bậc 1;
/// 0 = không giới hạn, bấm − từ đó về 60.
pub(crate) fn nut_nhip(ui: &mut egui::Ui, nhip: &crate::chuc_nang::boc_tach::core::mo_hinh::NhipGoi) {
    let n = nhip.yeu_cau_phut();
    let buoc = |n: u32| if n <= 5 { 1 } else { 5 };
    if ui.small_button("+").on_hover_text("Tăng số yêu cầu / phút").clicked() && n > 0 {
        nhip.dat((n + buoc(n)).min(crate::chung::cau_hinh::YEU_CAU_PHUT_KHOANG.1));
    }
    let ha = nhip.so_lan_ha();
    let chu = match (n, ha) {
        (0, _) => "không giới hạn".to_string(),
        (n, 0) => format!("{n} / phút"),
        (n, _) => format!("{n} / phút (tự hạ)"),
    };
    let goi_y = match n {
        0 => "Gửi ngay khi có luồng rảnh; gặp lỗi 429 (vượt quota) thì tự đặt giới hạn theo nhịp thật".to_string(),
        n if ha > 0 => format!("Đã tự hạ {ha} lần vì Google báo vượt quota (429); đang gửi cách đều {} giây — hết 429 thì giữ mức này", giay_cach(n)),
        n => format!("Gửi cách đều {} giây; gặp 429 (vượt quota) tự hạ 20% tới khi ổn định", giay_cach(n)),
    };
    ui.label(RichText::new(chu).size(chu_de::co(12.5)).color(CHU)).on_hover_text(goi_y);
    if ui.small_button("−").on_hover_text("Giảm số yêu cầu / phút (tránh lỗi 429)").clicked() {
        nhip.dat(if n == 0 { 60 } else { n.saturating_sub(buoc(n)).max(1) });
    }
    ui.label(RichText::new("Nhịp gửi").size(chu_de::co(12.5)).color(CHU_PHU));
}

/// Số liệu popup "Đã bóc tách xong".
pub(crate) struct TongKet {
    ten_nguon: String,
    tong: usize,
    ok: usize,
    loi: usize,
    trang: usize,
    loai: String,
    truong_co: usize,
    truong_tong: usize,
    thieu: usize,
    mo_hinh: String,
    thoi_gian: Duration,
    so_file_chay: usize,
    dung_som: Option<String>,
    loai_mo_hinh: Vec<String>,
    excel: Option<Result<PathBuf, String>>,
    tab_sheet: Option<String>,
    /// Đã gửi thống kê lên trạm → hiện câu "Thông tin và kết quả bóc tách đã được ghi lại" (kết quả còn được sao lưu lên trạm).
    co_telegram: bool,
    /// (token vào, token ra, số yêu cầu) của lần chạy.
    token: (u64, u64, u64),
    /// Thời điểm chạy xong (dd/mm/yyyy HH:MM) cho bản chép tính tiền.
    luc: String,
}

/// Việc người dùng chọn ở popup "Đã bóc tách xong".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ViecTongKet {
    XemLoi,
    /// Đọc lại mọi file đang lỗi (không cần lọc rồi bấm Chạy lại).
    ChayLaiLoi,
    Dong,
}

impl TongKet {
    /// Dòng token cho popup: "1.234.567 vào · 45.678 ra · 120 yêu cầu".
    pub(crate) fn chu_token(&self) -> String {
        let (vao, ra, lan) = self.token;
        format!("{} vào · {} ra · {} yêu cầu", so_nguyen(vao as usize), so_nguyen(ra as usize), so_nguyen(lan as usize))
    }

    /// Bản tóm tắt để chép (dán vào bảng tính / tin nhắn tính tiền).
    pub(crate) fn chu_chep(&self) -> String {
        let (vao, ra, lan) = self.token;
        format!(
            "Bóc tách: {}\nLúc xong: {}\nMô hình: {}\nLoại tài liệu: {}\nVăn bản: {} / {} file đọc được, {} lỗi\nTrang đã đọc: {}\nToken vào: {vao}\nToken ra: {ra}\nTổng token: {}\nSố yêu cầu: {lan}\nThời gian: {}",
            self.ten_nguon,
            self.luc,
            self.mo_hinh,
            self.loai,
            self.ok,
            self.tong,
            self.loi,
            self.trang,
            vao + ra,
            crate::giao_dien::dinh_dang::gio_phut_giay(self.thoi_gian)
        )
    }
}

/// Chỉ số các file đang lỗi (nút "Chạy lại N file lỗi" của popup tổng kết).
pub(crate) fn chi_so_loi(tt: &[TrangThai]) -> Vec<usize> {
    tt.iter().enumerate().filter(|(_, t)| matches!(t, TrangThai::Loi(_))).map(|(i, _)| i).collect()
}

/// Khoá cột Thời gian / Token vào / Token ra của bảng đáy (gạch dưới đầu: không trùng biến của trường).
pub(crate) const COT_THOI_GIAN: &str = "_thoi_gian";
pub(crate) const COT_TOKEN_VAO: &str = "_token_vao";
pub(crate) const COT_TOKEN_RA: &str = "_token_ra";
/// Khoá cột Độ tin cậy (điểm ô thấp nhất của dòng) của bảng đáy.
pub(crate) const COT_DO_TIN_CAY: &str = "_do_tin_cay";

/// Cỡ bảng "Kết quả bóc": giữa (kéo cao / thấp được), đầy (chiếm cả vùng Kết quả), gọn (chỉ hàng tiêu đề).
#[derive(Default, Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum CoBang {
    #[default]
    Giua,
    Day,
    Gon,
}

impl CoBang {
    /// Bấm nút: Giữa → Đầy → Gọn → Giữa.
    pub(crate) fn tiep(self) -> Self {
        match self {
            Self::Giua => Self::Day,
            Self::Day => Self::Gon,
            Self::Gon => Self::Giua,
        }
    }
}

#[derive(Default)]
pub(crate) struct TabKetQua {
    pub i_xem: usize,
    pub loc: String,
    pub gon_trai: bool,
    /// Cỡ bảng "Kết quả bóc" ở đáy; nút ở góc phải tiêu đề đổi vòng Giữa → Đầy → Gọn → Giữa.
    pub co_bang: CoBang,
    /// Vừa chuyển về Giữa: khung hình tới đặt lại bảng cao nửa vùng (sau đó kéo mép trên để đổi cao / thấp).
    pub ve_giua: bool,
    /// Bảng đáy: chữ dài xuống dòng trong ô (dòng cao theo nội dung) thay vì cắt "…".
    pub xuong_dong: bool,
    pub xem: XemPdf,
    /// Cỡ chữ khối Kết quả (%), lấy từ cấu hình mỗi khung hình; A- / A+ đổi rồi ghi lại cấu hình.
    pub co_chu: u16,
    /// Rộng cột nhãn trường ở khối nhập (đã chia tỉ lệ cỡ chữ); None = mặc định bằng nửa nhãn dài nhất. Kéo mép phải cột để đổi.
    pub rong_nhan: Option<f32>,
    /// Ô đang chọn ở bảng Kết quả bóc (file, biến) — vùng của ô đang tô trên khung xem PDF.
    pub o_chon: Option<(usize, String)>,
    /// (file, giá trị lúc mở, bản đang sửa) — khác nhau → bật Lưu; chuyển file khi chưa Lưu → hỏi Lưu / Bỏ / Huỷ.
    sua: Option<(usize, Vec<String>, Vec<String>)>,
    /// Hộp "Chưa lưu" đang mở: file định chuyển tới (đang giữ file có ô sửa chưa Lưu).
    hoi_chuyen: Option<usize>,
    cuon_toi: bool,
    rong_cot: BTreeMap<String, f32>,
    o_so: String,
    /// ReOCR: đọc lại 1 file (chỉ số file, kết quả từ luồng nền).
    pub doc_lai: Option<(usize, Receiver<Result<crate::chuc_nang::boc_tach::core::chay::KetQua, String>>)>,
    truoc_doc_lai: Option<TrangThai>,
    /// ReOCR đang chạy: tên mô hình (ghi vào bản ghi kết quả).
    pub(crate) mo_hinh_doc_lai: String,
    /// ReOCR lỗi (đã giữ kết quả cũ): file, thông báo.
    loi_doc_lai: Option<(usize, String)>,
    /// Bấm Đẩy lên / Kéo về ở bảng đáy (làm ở lượt vẽ có khoá mô hình).
    pub yc_day: bool,
    pub yc_keo: bool,
    /// Đẩy lên / Kéo về: đang đọc tab Google Sheet để so (luồng nền).
    pub doc_sheet: Option<(chay::HuongDongBo, Receiver<Result<Vec<Vec<String>>, String>>)>,
    /// Hộp xác nhận Đẩy lên / Kéo về đang mở.
    pub xac_nhan: Option<chay::XacNhanDongBo>,
    /// Đang kiểm Google Sheet còn dùng được (link, kết quả từ luồng nền).
    pub ktra_sheet: Option<(String, Receiver<Result<bool, String>>)>,
    /// Lần kiểm gần nhất: (link, còn dùng được / lỗi kết nối, lúc kiểm).
    pub sheet_song: Option<(String, Result<bool, String>, std::time::Instant)>,
    /// Kết quả Đẩy lên / Kéo về gần nhất (chữ, có lỗi).
    pub tin_dong_bo: Option<(String, bool)>,
    /// Đẩy lên đang chờ luồng nền ghi Google Sheet: số dòng đẩy.
    pub dang_day: Option<usize>,
    /// Tin đồng bộ đang hiện và lúc bắt đầu hiện (tin xong tự ẩn sau vài giây).
    pub tin_moc: Option<(String, Instant)>,
}

impl TabKetQua {
    /// Bỏ bản sửa đang mở (dữ liệu file vừa đổi từ ngoài): khung hình sau nạp lại form.
    pub(crate) fn bo_sua(&mut self) {
        self.sua = None;
    }

    /// Đang có giá trị sửa tay chưa Lưu.
    pub(crate) fn dang_sua(&self) -> bool {
        self.sua.as_ref().is_some_and(|(_, g, b)| g != b)
    }
}

/// Nút chạy chính của màn Bóc tách. Mỗi lần đọc file đều tốn lượt gọi mô hình, nên khi ô lọc trống mặc định
/// chỉ đọc file **chưa có kết quả**; đọc lại file đã có kết quả phải qua xác nhận.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NutChay {
    /// Chưa file nào có kết quả.
    BatDau,
    /// Còn `n` file chưa có kết quả → chỉ đọc chúng (nút phụ "Chạy lại tất cả" cần xác nhận).
    TiepTuc(usize),
    /// Mọi file đã có kết quả → chỉ còn "Chạy lại tất cả" (cần xác nhận).
    ChayLaiTatCa,
    /// Ô lọc có chữ → đọc lại `k` file đang hiện (người dùng đã tự chọn).
    ChayLaiLoc(usize),
}

/// `tt`: trạng thái mọi file; `so_hien`: số file đang hiện theo ô lọc. File lỗi tính là đã có kết quả (lọc `lỗi` để đọc lại).
pub(crate) fn nut_chay(tt: &[TrangThai], loc_trong: bool, so_hien: usize) -> NutChay {
    if !loc_trong {
        return NutChay::ChayLaiLoc(so_hien);
    }
    match tt.iter().filter(|t| matches!(t, TrangThai::Cho)).count() {
        n if n == tt.len() => NutChay::BatDau,
        0 => NutChay::ChayLaiTatCa,
        n => NutChay::TiepTuc(n),
    }
}

/// Chỉ số các file chưa có kết quả (danh sách cho nút Tiếp tục).
pub(crate) fn chi_so_chua_doc(tt: &[TrangThai]) -> Vec<usize> {
    tt.iter().enumerate().filter(|(_, t)| matches!(t, TrangThai::Cho)).map(|(i, _)| i).collect()
}

/// Bộ lọc của ô tìm: tên file (không dấu, không hoa) hoặc trạng thái cột Trường ("lỗi", "đọc", "-", "5/6").
pub(crate) fn khop_loc(ten: &str, tt: &TrangThai, loc: &str, n_truong: usize) -> bool {
    let q = loc.trim().to_lowercase();
    if q.is_empty() {
        return true;
    }
    let theo_tt = match q.as_str() {
        "lỗi" | "loi" => matches!(tt, TrangThai::Loi(_)),
        "đọc" | "doc" | "đọc…" => matches!(tt, TrangThai::Dang),
        "-" => matches!(tt, TrangThai::Cho),
        _ => match q.split_once('/') {
            Some((a, b)) if a.trim().parse::<usize>().is_ok() => tt.nhan(n_truong).0 == format!("{}/{}", a.trim(), b.trim()),
            _ => false,
        },
    };
    theo_tt || (!dang_so(&q).is_empty() && dang_so(ten).contains(&dang_so(&q)))
}

/// Số liệu như tin Telegram (văn bản đọc được / lỗi, trang đã đọc, trường có / tổng) tính từ bảng `dong_chu`
/// (Tên file, Hồ sơ, Số trang, các trường, Lỗi bóc tách).
fn so_lieu_tu_bang(loai: &LoaiTaiLieu, chon_trang: &str, dong: &[Vec<String>], thoi_gian: Duration) -> crate::chung::tram::SoLieuSaoLuu {
    let n = loai.truong.len();
    let mut sl = crate::chung::tram::SoLieuSaoLuu { van_ban: dong.len(), thoi_gian, ..Default::default() };
    for d in dong {
        if d.get(3 + n).is_some_and(|l| !l.is_empty()) {
            sl.loi += 1;
            continue;
        }
        sl.ok += 1;
        sl.trang += crate::chuc_nang::tach_van_ban::core::cat_nang_cao::trang_theo_chuoi(chon_trang, d.get(2).and_then(|s| s.parse().ok()).unwrap_or(0)).len();
        sl.truong_co += d.iter().skip(3).take(n).filter(|g| !g.is_empty()).count();
        sl.truong_tong += n;
    }
    sl
}

/// Đích Google Sheet theo Cấu hình (khoá service account đọc từ file, URL Apps Script từ kho khoá).
/// Tab trống ở Cấu hình → `tab_mac_dinh` (tên thư mục nguồn).
pub(crate) fn tao_dich_sheet(cfg: &CauHinhBocTach, khoa: &BTreeMap<String, String>, tab_mac_dinh: &str) -> Result<DichSheet, String> {
    let cach = match cfg.sheet_cach {
        CachGhiSheet::ServiceAccount => {
            if cfg.sheet_file_khoa.trim().is_empty() {
                return Err("Chưa chọn file khoá service account (Cấu hình › Bóc tách › Ghi kết quả)".into());
            }
            let (email, khoa_pem) = sheet::doc_khoa_sa(&cfg.sheet_file_khoa)?;
            CachGhi::ServiceAccount { email, khoa_pem }
        }
        CachGhiSheet::AppsScript => CachGhi::AppsScript {
            url: khoa.get(super::cau_hinh::KHOA_APPS_SCRIPT).cloned().unwrap_or_default(),
            bi_mat: khoa.get(super::cau_hinh::KHOA_APPS_SCRIPT_BI_MAT).cloned().unwrap_or_default(),
        },
    };
    DichSheet::moi(cach, &cfg.sheet_link, if cfg.sheet_tab.trim().is_empty() { tab_mac_dinh } else { &cfg.sheet_tab })
}

/// Đích của 1 Google Sheet trong Kho; tab trống → `tab_mac_dinh`.
pub(crate) fn tao_dich_sheet_kho(s: &crate::chuc_nang::boc_tach::core::profile::SheetKho, khoa: &BTreeMap<String, String>, tab: &str) -> Result<DichSheet, String> {
    let cach = match s.cach {
        CachGhiSheet::ServiceAccount => {
            if s.file_khoa.trim().is_empty() {
                return Err(format!("Sheet {}: chưa chọn file khoá service account (Cấu hình › Kho đám mây)", s.ten));
            }
            let (email, khoa_pem) = sheet::doc_khoa_sa(&s.file_khoa)?;
            CachGhi::ServiceAccount { email, khoa_pem }
        }
        CachGhiSheet::AppsScript => {
            let (url, bi_mat) = crate::chuc_nang::boc_tach::core::profile::khoa_sheet(khoa, &s.ma);
            CachGhi::AppsScript { url: url.into(), bi_mat: bi_mat.into() }
        }
    };
    DichSheet::moi(cach, &s.link, tab)
}

fn giay(d: Duration) -> String {
    format!("{:.1}", d.as_secs_f32()).replace('.', ",")
}

pub(crate) fn ve(m: &mut ManBocTach, ui: &mut egui::Ui, cfg: &CauHinhBocTach, khoa: &BTreeMap<String, String>) {
    let Some(loai) = m.loai_chon().cloned() else { return };
    let hien = m.hien();
    if m.kq.i_xem >= m.files.len() {
        m.kq.i_xem = 0;
    }
    // Nguồn URL (không có PDF trên máy) hoặc bảng mở đầy: chỉ bảng, chiếm cả vùng
    if m.nguon_url() || m.kq.co_bang == CoBang::Day {
        egui::CentralPanel::default().frame(egui::Frame::new().fill(Color32::WHITE)).show(ui, |ui| bang_day(m, ui, &loai, &hien, cfg));
        return;
    }
    let gon = m.kq.co_bang == CoBang::Gon;
    // Giữa: mặc định chia đôi vùng Kết quả; kéo mép trên để mở rộng / thu hẹp (chừa tối thiểu 120 cho PDF và trường)
    let tong = ui.available_height();
    let nua = (tong / 2.0).max(60.0);
    let mut p = egui::Panel::bottom("bt_kq_bang_doi").frame(egui::Frame::new().fill(Color32::WHITE)).resizable(!gon).size_range(60.0..=(tong - 120.0).max(60.0)).default_size(nua);
    if gon {
        p = p.exact_size(cao_dong_bang() + 1.0);
    } else if std::mem::take(&mut m.kq.ve_giua) {
        p = p.exact_size(nua);
    }
    p.show(ui, |ui| bang_day(m, ui, &loai, &hien, cfg));
    let mut trai = egui::Panel::left("bt_kq_trai").frame(egui::Frame::new().fill(Color32::WHITE));
    trai = if m.kq.gon_trai { trai.exact_size(RONG_GON).resizable(false) } else { trai.resizable(true).default_size(300.0).size_range(200.0..=520.0) };
    trai.show(ui, |ui| {
        let r = ui.max_rect();
        ui.painter().vline(r.right() - 0.5, r.y_range(), Stroke::new(1.0, VIEN_NHAT));
        sidebar(m, ui, &loai, &hien, cao_dau());
    });
    egui::CentralPanel::default().frame(egui::Frame::new().fill(Color32::WHITE)).show(ui, |ui| chi_tiet(m, ui, &loai, cfg, khoa));
    m.kq.cuon_toi = false;
}

/// Sidebar: # | Tên file | Trang | Trường; vạch tiến độ dưới tên file đang bóc; ô tìm + nút thu gọn ở đáy.
fn sidebar(m: &mut ManBocTach, ui: &mut egui::Ui, loai: &LoaiTaiLieu, hien: &[usize], cao_hang_dau: f32) {
    let khung = ui.max_rect();
    let gon = m.kq.gon_trai;
    let p = ui.painter().clone();
    let dau = Rect::from_min_size(khung.min, egui::vec2(khung.width() - 1.0, cao_hang_dau));
    p.hline(dau.x_range(), dau.bottom() - 0.5, Stroke::new(1.0, VIEN_NHAT));
    let f = egui::FontId::proportional(chu_de::co(12.0));
    let x_trang = dau.right() - rong_truong() - rong_trang();
    p.text(egui::pos2(dau.left() + 12.0, dau.center().y), egui::Align2::LEFT_CENTER, "#", f.clone(), CHU_PHU);
    if !gon {
        p.text(egui::pos2(dau.left() + rong_so(), dau.center().y), egui::Align2::LEFT_CENTER, "Tên file", f.clone(), CHU_PHU);
        p.text(egui::pos2(x_trang + rong_trang() - 10.0, dau.center().y), egui::Align2::RIGHT_CENTER, "Trang", f.clone(), CHU_PHU);
        p.text(egui::pos2(dau.right() - 8.0, dau.center().y), egui::Align2::RIGHT_CENTER, "Trường", f.clone(), CHU_PHU);
    }
    let cao_tim = 34.0;
    let than = Rect::from_min_max(egui::pos2(khung.left(), dau.bottom()), egui::pos2(khung.right() - 1.0, khung.bottom() - cao_tim));
    let mut con = ui.new_child(egui::UiBuilder::new().max_rect(than));
    let mut sa = egui::ScrollArea::vertical().id_salt("bt_kq_ds").auto_shrink([false, false]);
    if m.kq.cuon_toi {
        if let Some(k) = hien.iter().position(|&i| i == m.kq.i_xem) {
            sa = sa.vertical_scroll_offset((k as f32 * cao_dong() - than.height() / 2.0 + cao_dong() / 2.0).max(0.0));
        }
    }
    let n = loai.truong.len();
    let mau = mau_noi(ui.ctx());
    let mut bam = None;
    sa.show_rows(&mut con, cao_dong(), hien.len(), |ui, pham_vi| {
        for k in pham_vi {
            let i = hien[k];
            let (r, ph) = ui.allocate_exact_size(egui::vec2(than.width(), cao_dong()), Sense::click());
            let p = ui.painter();
            if i == m.kq.i_xem {
                p.rect_filled(r, 0.0, mau.nen_chon);
            } else if ph.hovered() {
                p.rect_filled(r, 0.0, mau.nen_re);
            }
            p.hline(r.x_range(), r.bottom() - 0.5, Stroke::new(1.0, Color32::from_gray(0xEC)));
            let f13 = egui::FontId::proportional(chu_de::co(12.5));
            p.text(egui::pos2(r.left() + 12.0, r.center().y), egui::Align2::LEFT_CENTER, (i + 1).to_string(), f13.clone(), CHU_PHU);
            let fp = &m.files[i];
            let tt = m.tt.get(i).cloned().unwrap_or(TrangThai::Cho);
            if !gon {
                let rong_ten = x_trang - r.left() - rong_so() - 6.0;
                let mut job = egui::text::LayoutJob::single_section(fp.ten.clone(), egui::TextFormat { font_id: f13.clone(), color: CHU, ..Default::default() });
                job.wrap = egui::text::TextWrapping::truncate_at_width(rong_ten);
                let g = ui.fonts_mut(|fo| fo.layout_job(job));
                let gw = g.size().x;
                p.galley(egui::pos2(r.left() + rong_so(), r.center().y - g.size().y / 2.0), g, CHU);
                p.text(egui::pos2(x_trang + rong_trang() - 10.0, r.center().y), egui::Align2::RIGHT_CENTER, fp.so_trang.to_string(), f13.clone(), CHU);
                let (chu, mau) = tt.nhan(n);
                p.text(egui::pos2(r.right() - 8.0, r.center().y), egui::Align2::RIGHT_CENTER, chu, f13.clone(), mau);
                // Vạch tiến độ mảnh dưới tên file đang bóc (ước theo thời gian đọc trung bình)
                if tt == TrangThai::Dang {
                    if let Some(t0) = m.chay.as_ref().and_then(|c| c.bat_dau_file.get(&i)) {
                        let uoc = m.truong.giay_moi_trang().unwrap_or(3.0) * m.so_trang_se_doc(fp.so_trang).max(1) as f32;
                        let tl = (t0.elapsed().as_secs_f32() / uoc).min(0.95);
                        let y = r.bottom() - 4.0;
                        let x0 = r.left() + rong_so();
                        p.hline(x0..=x0 + rong_ten.min(gw.max(60.0)) * tl, y, Stroke::new(1.5, XANH_DOC));
                    }
                }
            }
            if let TrangThai::Loi(e) = &tt {
                ph.clone().on_hover_text(e);
            }
            ph.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, i == m.kq.i_xem, &fp.ten));
            if ph.clicked() {
                bam = Some(i);
            }
        }
    });
    if let Some(i) = bam {
        m.kq.i_xem = i;
    }
    // Ô tìm + nút thu gọn sidebar
    let o = Rect::from_min_max(egui::pos2(khung.left() + 6.0, khung.bottom() - cao_tim + 5.0), egui::pos2(khung.right() - 7.0, khung.bottom() - 5.0));
    ui.painter().hline(khung.x_range(), khung.bottom() - cao_tim + 0.5, Stroke::new(1.0, VIEN_NHAT));
    let mut con = ui.new_child(egui::UiBuilder::new().max_rect(o).layout(egui::Layout::right_to_left(egui::Align::Center)));
    con.spacing_mut().item_spacing.x = 4.0;
    let (bt_ico, ten) = if gon { (BieuTuong::MoRong, "Mở rộng danh sách file") } else { (BieuTuong::ThuGon, "Thu gọn danh sách file") };
    if bt::nut(&mut con, bt_ico, ten, true).clicked() {
        m.kq.gon_trai = !gon;
    }
    if !gon {
        if crate::giao_dien::bang_kieu::bang(con.ctx()).la_red_hat {
            super::kieu_red_hat::kieu_o(&mut con, chu_de::khung(28.0));
        }
        con.add(kh::o_nhap(&mut m.kq.loc).desired_width(con.available_width()).hint_text("Tìm file, lỗi, 5/6…")).on_hover_text("Lọc theo tên file hoặc cột Trường: lỗi, đọc, -, 5/6");
    }
    // Giữ bề rộng panel (kéo được), không co theo nội dung
    ui.allocate_rect(khung, Sense::hover());
}

/// Chi tiết: thanh "‹ n / N › tên file · Đã đọc: 2,4 s" · thu phóng · Lưu; PDF | các trường.
fn chi_tiet(m: &mut ManBocTach, ui: &mut egui::Ui, loai: &LoaiTaiLieu, cfg: &CauHinhBocTach, khoa: &BTreeMap<String, String>) {
    giu_file_dang_sua(m, ui.ctx(), loai);
    let i = m.kq.i_xem;
    let n_file = m.files.len();
    let Some(fp) = m.files.get(i).cloned() else { return };
    let (tt, doi) = chuan_bi_sua(m, loai, i);
    let thanh = Rect::from_min_size(ui.max_rect().min, egui::vec2(ui.max_rect().width(), cao_dau()));
    ui.painter().hline(thanh.x_range(), thanh.bottom() - 0.5, Stroke::new(1.0, VIEN_NHAT));
    let mut con = ui.new_child(egui::UiBuilder::new().max_rect(thanh.shrink2(egui::vec2(8.0, 3.0))).layout(egui::Layout::left_to_right(egui::Align::Center)));
    con.spacing_mut().item_spacing.x = 4.0;
    let mut toi = None;
    if bt::nut(&mut con, BieuTuong::TraiChevron, "File trước", i > 0).clicked() {
        toi = Some(i - 1);
    }
    let o = con.add(kh::o_so(&mut m.kq.o_so).desired_width(44.0));
    if o.lost_focus() {
        match m.kq.o_so.trim().parse::<usize>() {
            Ok(k) if (1..=n_file).contains(&k) => toi = Some(k - 1),
            _ => m.kq.o_so = (i + 1).to_string(),
        }
    }
    o.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Số thứ tự file"));
    con.label(RichText::new(format!("/ {}", so_nguyen(n_file))).color(CHU_PHU));
    if bt::nut(&mut con, BieuTuong::PhaiChevron, "File sau", i + 1 < n_file).clicked() {
        toi = Some(i + 1);
    }
    con.add_space(8.0);
    let (tt_chu, tt_mau) = chu_trang_thai(m, i, &tt);
    let rong_chu = (con.available_width() - 210.0).max(60.0);
    let mut job = egui::text::LayoutJob::default();
    job.append(&fp.ten, 0.0, crate::giao_dien::widget::chu_dong(CHU, false));
    job.append(" · ", 0.0, crate::giao_dien::widget::chu_dong(CHU_PHU, false));
    job.append(&tt_chu, 0.0, crate::giao_dien::widget::chu_dong(tt_mau, false));
    job.wrap = egui::text::TextWrapping::truncate_at_width(rong_chu);
    con.add(egui::Label::new(job).sense(Sense::hover())).on_hover_text(format!("{} · {tt_chu}", fp.ten));
    let mut luu = false;
    let mut ocr_lai = false;
    let co_mo_hinh = m.mo_hinh_don(cfg, khoa).is_some();
    let ranh = m.chay.is_none() && m.kq.doc_lai.is_none();
    con.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        let nut_luu = if doi {
            let bk = crate::giao_dien::bang_kieu::bang(ui.ctx());
            egui::Button::new(RichText::new("Lưu").size(chu_de::co(12.0)).color(bk.chu_nut_chinh)).fill(bk.nut_chinh)
        } else {
            egui::Button::new(RichText::new("Lưu").size(chu_de::co(12.0)))
        };
        luu = ui.add_enabled(doi, nut_luu.min_size(egui::vec2(chu_de::khung(76.0), chu_de::khung(22.0)))).on_hover_text(GOI_Y_LUU).on_disabled_hover_text("Không có ô sửa hay ô cần kiểm để lưu").clicked();
        ui.add_space(4.0);
        let dang_lai = m.kq.doc_lai.as_ref().is_some_and(|(j, _)| *j == i);
        let goi_y_ocr = if !co_mo_hinh { "Profile chưa có mô hình đọc thường dùng được" } else if m.chay.is_some() { "Đang chạy hàng loạt" } else { "Đang đọc lại file khác" };
        ocr_lai = ui
            .add_enabled(ranh && co_mo_hinh, egui::Button::new(RichText::new(if dang_lai { "Đang đọc…" } else { "ReOCR" }).size(chu_de::co(12.0))).min_size(egui::vec2(chu_de::khung(76.0), chu_de::khung(22.0))))
            .on_hover_text("Đọc lại file này bằng mô hình đang chọn; cập nhật bảng, chi tiết, Excel và Sheet (bỏ giá trị sửa tay chưa Lưu)")
            .on_disabled_hover_text(if dang_lai { "Đang đọc lại file này" } else { goi_y_ocr })
            .clicked();
        ui.add_space(8.0);
        // Cách xem trang: 2 trang / 1 trang (100% = vừa khít bề ngang khung PDF)
        for (hai, icon, ten) in [(true, BieuTuong::HaiTrang, "2 trang cạnh nhau, vừa bề ngang khung"), (false, BieuTuong::MotTrang, "1 trang mỗi hàng, cuộn dọc")] {
            let ph = bt::nut(ui, icon, ten, true);
            if m.kq.xem.hai_trang == hai {
                ui.painter().rect_stroke(ph.rect.shrink(1.0), 3.0, Stroke::new(1.0, crate::giao_dien::chu_de::VIEN_TAB_CHON), egui::StrokeKind::Inside);
            }
            ph.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, m.kq.xem.hai_trang == hai, ten));
            if ph.clicked() {
                m.kq.xem.hai_trang = hai;
                m.kq.xem.nac = 3;
            }
        }
        ui.add_space(6.0);
        let x = &mut m.kq.xem;
        // Bên phải nút +: trang vừa chiều cao khung (bố cục phải → trái)
        let vua = bt::nut(ui, BieuTuong::VuaCao, "Vừa chiều cao: cả trang nằm gọn trong khung", true);
        if x.dang_vua_cao() {
            ui.painter().rect_stroke(vua.rect.shrink(1.0), 3.0, Stroke::new(1.0, crate::giao_dien::chu_de::VIEN_TAB_CHON), egui::StrokeKind::Inside);
        }
        if vua.clicked() {
            x.vua_chieu_cao();
        }
        if bt::nut(ui, BieuTuong::KinhCong, "Phóng to", x.co_the_to()).clicked() {
            x.phong_to();
        }
        ui.add_sized(egui::vec2(chu_de::khung(44.0), chu_de::khung(22.0)), egui::Label::new(RichText::new(format!("{}%", x.ty_le())).size(chu_de::co(12.0))));
        if bt::nut(ui, BieuTuong::KinhTru, "Thu nhỏ", x.co_the_nho()).clicked() {
            x.thu_nho();
        }
    });
    ui.allocate_rect(thanh, Sense::hover());
    ap_dung_viec(m, ui.ctx(), loai, cfg, khoa, i, &fp, VietThanh { luu, ocr_lai, toi });
    let vung = Rect::from_min_max(egui::pos2(thanh.left(), thanh.bottom()), ui.max_rect().max);
    let mut con = ui.new_child(egui::UiBuilder::new().max_rect(vung));
    let rong_form = (vung.width() * 0.45).round();
    egui::Panel::right("bt_kq_form").resizable(true).default_size(rong_form).size_range(220.0..=vung.width() * 0.75).frame(egui::Frame::new().fill(Color32::WHITE).inner_margin(Margin { left: 14, right: 14, top: 12, bottom: 8 })).show(&mut con, |ui| {
        let r = ui.max_rect().expand2(egui::vec2(14.0, 12.0));
        ui.painter().vline(r.left() + 0.5, r.y_range(), Stroke::new(1.0, VIEN_NHAT));
        form(m, ui, loai, &tt);
    });
    egui::CentralPanel::default().frame(egui::Frame::new()).show(&mut con, |ui| {
        m.kq.xem.mo(Some(fp.duong_dan.as_path()));
        m.kq.xem.ve(ui);
    });
}

/// Chuyển sang file khác khi file đang xem còn ô sửa chưa Lưu: giữ file đó và hỏi Lưu / Bỏ / Huỷ.
pub(super) fn giu_file_dang_sua(m: &mut ManBocTach, ctx: &egui::Context, loai: &LoaiTaiLieu) {
    if let Some((j, g, b)) = &m.kq.sua {
        let j = *j;
        if j != m.kq.i_xem && g != b && j < m.files.len() {
            if m.kq.hoi_chuyen.is_none() {
                m.kq.hoi_chuyen = Some(m.kq.i_xem);
            }
            m.kq.i_xem = j;
        }
    }
    let Some(toi) = m.kq.hoi_chuyen else { return };
    let i = m.kq.i_xem;
    let ten = m.files.get(i).map_or_else(String::new, |f| f.ten.clone());
    let chu = format!("File «{ten}» có ô đã sửa chưa Lưu. Lưu trước khi chuyển file?");
    // 0 = Huỷ (ở lại), 1 = Bỏ phần sửa, 2 = Lưu
    let mut chon = None;
    if crate::giao_dien::bang_kieu::bang(ctx).la_red_hat {
        use crate::giao_dien::hop_thuc_hien::{self as ht, KetQuaHop, KieuNutHop, NutHop};
        let nut = [NutHop::moi("Huỷ", KieuNutHop::Vien), NutHop::moi("Bỏ", KieuNutHop::Vien), NutHop::moi("Lưu", KieuNutHop::Chinh).icon("luu")];
        match ht::hop(ctx, "bt_hoi_chuyen_rh", "Chưa lưu", |ui| ht::bao(ui, ht::KieuBao::Vang, &chu), "", &nut) {
            Some(KetQuaHop::Nut(c)) => chon = Some(c),
            Some(_) => chon = Some(0),
            None => {}
        }
    } else {
        use crate::giao_dien::khung_hop as kh;
        kh::hop(ctx, "bt_hoi_chuyen", 360.0, "Chưa lưu", |ui| {
            kh::than_chu(ui, &chu);
            kh::chan(ui, |ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add(kh::nut_chan_mau("Lưu", crate::giao_dien::chu_de::XANH_LA)).clicked() {
                        chon = Some(2);
                    }
                    if ui.add(kh::nut_chan("Bỏ")).clicked() {
                        chon = Some(1);
                    }
                    if ui.add(kh::nut_chan("Huỷ")).clicked() {
                        chon = Some(0);
                    }
                });
            });
        });
    }
    let Some(c) = chon else { return };
    m.kq.hoi_chuyen = None;
    if c == 0 {
        return;
    }
    if c == 2 {
        let (ten, so_trang) = (m.files[i].ten.clone(), m.files[i].so_trang);
        luu_sua(m, loai, i, &ten, so_trang);
    } else {
        m.kq.sua = None;
    }
    if toi < m.files.len() {
        m.kq.i_xem = toi;
        m.kq.cuon_toi = true;
    }
}

/// Việc người dùng bấm ở thanh công cụ của chi tiết file.
struct VietThanh {
    luu: bool,
    ocr_lai: bool,
    toi: Option<usize>,
}

/// Chuẩn bị bản sửa tay của file `i`: nạp giá trị hiện có khi đổi file / có kết quả mới; trả (trạng thái, đang có sửa chưa Lưu).
fn chuan_bi_sua(m: &mut ManBocTach, loai: &LoaiTaiLieu, i: usize) -> (TrangThai, bool) {
    let tt = m.tt.get(i).cloned().unwrap_or(TrangThai::Cho);
    // Giá trị hiện tại + bản sửa
    let goc: Vec<String> = match &tt {
        TrangThai::Xong(b) => b.theo_truong(loai),
        _ => vec![String::new(); loai.truong.len()],
    };
    let can_moi = match &m.kq.sua {
        Some((j, g, b)) => *j != i || b.len() != goc.len() || (*g != goc && b == g),
        None => true,
    };
    if can_moi {
        m.kq.sua = Some((i, goc.clone(), goc.clone()));
        m.kq.o_so = (i + 1).to_string();
    }
    // Bật Lưu khi đã sửa, hoặc file còn ô tô màu / cảnh báo cần người kiểm xác nhận
    let can_xac_nhan = matches!(&tt, TrangThai::Xong(b) if b.canh_bao.is_some() || b.diem.values().any(|d| d.diem < MOC_TRANG));
    // File còn chờ đọc trong lần chạy: chưa cho Lưu (kết quả về sau sẽ ghi đè bản Lưu)
    let cho_doc = m.chay.as_ref().is_some_and(|c| c.chua_xong.contains(&i));
    let doi = !cho_doc && (can_xac_nhan || m.kq.sua.as_ref().is_some_and(|(_, g, b)| g != b));
    (tt, doi)
}

/// Chữ và màu trạng thái của file `i` (đã đọc bao lâu, lỗi, cần kiểm tra…).
fn chu_trang_thai(m: &ManBocTach, i: usize, tt: &TrangThai) -> (String, Color32) {
    match tt {
        TrangThai::Xong(_) if m.kq.loi_doc_lai.as_ref().is_some_and(|(j, _)| *j == i) => (format!("ReOCR lỗi, giữ kết quả cũ: {}", m.kq.loi_doc_lai.as_ref().map_or("", |(_, e)| e.as_str())), DO),
        TrangThai::Xong(b) if b.canh_bao.is_some() => (format!("Cần kiểm tra: {}", b.canh_bao.as_deref().unwrap_or("")), CAM_CB),
        TrangThai::Cho => ("Chưa đọc".to_string(), CHU_PHU),
        TrangThai::Dang => ("Đang đọc…".to_string(), CHU_PHU),
        TrangThai::Xong(b) => (format!("Đã đọc: {} s", giay(Duration::from_secs_f32(b.giay))), CHU_PHU),
        TrangThai::Loi(e) => (format!("Lỗi: {e}"), DO),
    }
}

/// Hộp xác nhận Đẩy lên / Kéo về (kiểu Red Hat, hộp chung `hop_thuc_hien`): `Some(true)` = Thực hiện, `Some(false)` = Huỷ.
pub(crate) fn ve_xac_nhan_dong_bo(ctx: &egui::Context, x: &chay::XacNhanDongBo) -> Option<bool> {
    use crate::giao_dien::hop_thuc_hien::{self as ht, KetQuaHop, KieuBao, KieuNutHop, NutHop};
    let keo = x.huong == chay::HuongDongBo::Keo;
    let co_viec = x.so_file > 0;
    let mut hang = vec![(if keo { "Dòng (file) cập nhật" } else { "Dòng ghi lại" }, so_nguyen(x.so_file))];
    if keo {
        hang.push(("Trường thay đổi", x.so_truong.map_or_else(|| "—".into(), so_nguyen)));
        if x.so_xac_nhan > 0 {
            hang.push(("Xác nhận OK trên Sheet", so_nguyen(x.so_xac_nhan)));
        }
        if x.so_giu > 0 {
            hang.push(("Giữ bản trên máy", format!("{} (sửa chưa Đẩy lên)", so_nguyen(x.so_giu))));
        }
    } else {
        hang.push(("Google Sheet", "xoá toàn bộ tab rồi ghi lại, tô màu độ tin cậy".into()));
        hang.push(("Excel", "ghi lại theo bảng".into()));
    }
    let (tieu_de, bao, ghi_chu, chu_nut, kieu_nut) = if keo {
        (
            "Kéo về từ Google Sheet",
            if co_viec { (KieuBao::Xanh, format!("*{} file* có giá trị khác trên Google Sheet sẽ thay vào app và ghi lại Excel.", so_nguyen(x.so_file))) } else { (KieuBao::Xanh, "App và Google Sheet *đã khớp* — không có gì cần kéo về.".to_string()) },
            "Ô kéo về coi như sửa tay (100%).",
            "Nhận bản Sheet",
            KieuNutHop::Chinh,
        )
    } else {
        (
            "Đẩy lên Google Sheet và Excel",
            (KieuBao::Vang, "Google Sheet sẽ *chỉ còn đúng bảng đang hiện* — mọi dòng khác trên tab bị xoá; sửa trực tiếp trên Sheet chưa Kéo về *sẽ mất*.".to_string()),
            "Lấy lại bản cũ: Google Sheet › Tệp › Nhật ký phiên bản.",
            "Xoá và ghi lại",
            KieuNutHop::Do,
        )
    };
    let mut nut = vec![NutHop::moi("Huỷ", KieuNutHop::Vien)];
    if co_viec {
        nut.push(NutHop::moi(chu_nut, kieu_nut));
    }
    let kq = ht::hop(ctx, "bt_xn_dong_bo", tieu_de, |ui| {
        ht::bao(ui, bao.0, &bao.1);
        ht::kv(ui, &hang);
        ht::ghi_chu(ui, ghi_chu, crate::giao_dien::rh::CHU_PHU);
    }, "", &nut);
    match kq {
        Some(KetQuaHop::Nut(1)) => Some(true),
        Some(_) => Some(false),
        None => None,
    }
}

/// Gợi ý nút Lưu (cả hai kiểu giao diện).
pub(super) const GOI_Y_LUU: &str = "Lưu và xác nhận file này: ô sửa tay và ô đang tô thành 100%, lưu trên máy — bấm Đẩy lên để ghi Excel và Google Sheet (Ctrl+Enter: lưu rồi sang file sau; Ctrl+↓ hoặc Ctrl+→: file sau, Shift+Enter, Ctrl+↑ hoặc Ctrl+←: file trước, không lưu; khi đang gõ trong ô thì Ctrl+←/→ để di chuyển trong chữ)";

/// Làm các việc đã bấm ở thanh công cụ: Lưu (ghi Excel, báo Sheet), ReOCR, chuyển file.
fn ap_dung_viec(m: &mut ManBocTach, ctx: &egui::Context, loai: &LoaiTaiLieu, cfg: &CauHinhBocTach, khoa: &BTreeMap<String, String>, i: usize, fp: &super::FilePdf, mut viec: VietThanh) {
    // Phím tắt (Ctrl hoặc ⌘ trên macOS), bắt trước khi vẽ ô nhập để ô chữ không nhận phím:
    // Ctrl+Enter: có gì cần lưu thì Lưu rồi sang file sau, không có thì chỉ sang file sau;
    // Ctrl+→ / Ctrl+↓: sang file sau, không lưu; Shift+Enter / Ctrl+← / Ctrl+↑: về file trước, không lưu
    // Đang gõ trong ô giá trị: Ctrl/⌘+←/→ để ô chữ nhảy theo từ / đầu cuối dòng, không chuyển file
    let dang_go = ctx.egui_wants_keyboard_input();
    let (lui, toi, luu_toi) = ctx.input_mut(|n| {
        let mut ctrl = |k| n.consume_key(egui::Modifiers::COMMAND, k) | n.consume_key(egui::Modifiers::CTRL, k);
        let luu_toi = ctrl(egui::Key::Enter);
        let toi = (!dang_go && ctrl(egui::Key::ArrowRight)) | ctrl(egui::Key::ArrowDown);
        let lui = (!dang_go && ctrl(egui::Key::ArrowLeft)) | ctrl(egui::Key::ArrowUp);
        (lui | n.consume_key(egui::Modifiers::SHIFT, egui::Key::Enter), toi, luu_toi)
    });
    let cho_doc = m.chay.as_ref().is_some_and(|c| c.chua_xong.contains(&i));
    if luu_toi && !cho_doc {
        let can_xac_nhan = matches!(m.tt.get(i), Some(TrangThai::Xong(b)) if b.canh_bao.is_some() || b.diem.values().any(|d| d.diem < MOC_TRANG));
        viec.luu |= can_xac_nhan || m.kq.sua.as_ref().is_some_and(|(j, g, b)| *j == i && g != b);
    }
    if (luu_toi || toi) && i + 1 < m.files.len() {
        viec.toi = Some(i + 1);
    } else if lui && i > 0 {
        viec.toi = Some(i - 1);
    }
    if viec.luu {
        // Lưu: chỉ ghi kết quả trên máy (đánh dấu chưa đẩy); Excel / Sheet cập nhật khi bấm Đẩy lên
        luu_sua(m, loai, i, &fp.ten, fp.so_trang);
    }
    if viec.ocr_lai {
        m.doc_lai(i, cfg, khoa, ctx);
    }
    if let Some(k) = viec.toi {
        m.kq.i_xem = k;
        m.kq.cuon_toi = true;
    }
}

/// Các trường: nhãn | ô (Trích yếu / Nội dung nhiều dòng); đang bóc → vòng xoay + "Đang bóc".
fn form(m: &mut ManBocTach, ui: &mut egui::Ui, loai: &LoaiTaiLieu, tt: &TrangThai) {
    // Tỉ lệ cỡ chữ (A- / A+): nhân cỡ chữ và chiều cao ô
    let z = if m.kq.co_chu == 0 { 1.0 } else { f32::from(m.kq.co_chu) / 100.0 };
    if m.kq.sua.as_ref().is_none_or(|(_, _, ban)| ban.len() != loai.truong.len()) {
        return;
    }
    let la_rh = crate::giao_dien::bang_kieu::bang(ui.ctx()).la_red_hat;
    let (f_nhan, mau_nhan) = if la_rh { (crate::giao_dien::rh::chu(13.0 * z), crate::giao_dien::rh::CHU_VUA) } else { (egui::FontId::proportional(chu_de::co(12.5) * z), CHU) };
    // Cột nhãn mặc định bằng nửa nhãn dài nhất (nhãn dài cắt "…", rê chuột xem đủ); kéo mép phải cột để đổi rộng,
    // bấm đúp mép về mặc định. Rộng lưu theo cỡ chữ 100% nên A- / A+ vẫn giữ tỉ lệ.
    let rong_max = loai.truong.iter().map(|t| ui.fonts_mut(|x| x.layout_no_wrap(t.ten_cot.clone(), f_nhan.clone(), mau_nhan).size().x)).fold(0.0_f32, f32::max).ceil() + 4.0;
    let rong_mac_dinh = (rong_max / 2.0).max(chu_de::khung(60.0) * z);
    let rong_nhan = m.kq.rong_nhan.map_or(rong_mac_dinh, |r| r * z).clamp(chu_de::khung(40.0) * z, rong_max.max(ui.available_width() * 0.6));
    // Điểm tin cậy từng trường của file đang xem (hiện % bên phải ô, bấm ô → tô vùng trên PDF)
    let diem = match tt {
        TrangThai::Xong(b) => b.diem.clone(),
        _ => Default::default(),
    };
    let mut chon: Option<(String, String)> = None;
    // Ô đang tô mất focus (bấm ra ngoài) mà không sang ô khác → bỏ tô, trang PDF về bình thường
    let mut roi_o = false;
    let vung = ui.available_rect_before_wrap();
    let Some((_, _, ban)) = &mut m.kq.sua else { return };
    egui::ScrollArea::vertical().id_salt("bt_kq_form_cuon").auto_shrink([false, false]).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 10.0;
        for (k, tr) in loai.truong.iter().enumerate() {
            let nhieu_dong = matches!(tr.bien.as_str(), "trich_yeu" | "noi_dung");
            ui.horizontal_top(|ui| {
                let cao_o = ui.spacing().interact_size.y.max(chu_de::khung(26.0)) * z;
                let (r, ph_nhan) = ui.allocate_exact_size(egui::vec2(rong_nhan, cao_o), Sense::hover());
                let g = crate::giao_dien::rh::cat(ui.painter(), &tr.ten_cot, f_nhan.clone(), mau_nhan, rong_nhan - 4.0, false);
                let bi_cat = ui.fonts_mut(|x| x.layout_no_wrap(tr.ten_cot.clone(), f_nhan.clone(), mau_nhan).size().x) > rong_nhan - 4.0;
                ui.painter().galley(egui::pos2(r.left(), r.center().y - g.size().y / 2.0), g, mau_nhan);
                if bi_cat {
                    ph_nhan.on_hover_text(&tr.ten_cot);
                }
                // Cột % vừa chữ "100%": ô giá trị kéo sát tới số %
                let f_diem = egui::FontId::proportional(chu_de::co(11.5) * z);
                let rong_diem = ui.fonts_mut(|x| x.layout_no_wrap("100%".into(), f_diem.clone(), CHU).size().x).ceil() + 2.0;
                let w = (ui.available_width() - rong_diem - ui.spacing().item_spacing.x).max(60.0);
                if *tt == TrangThai::Dang {
                    let cao = if nhieu_dong { chu_de::khung(56.0) * z } else { cao_o };
                    let (o, _) = ui.allocate_exact_size(egui::vec2(w, cao), Sense::hover());
                    ui.painter().rect(o, 3.0, Color32::WHITE, Stroke::new(1.0, VIEN), egui::StrokeKind::Inside);
                    let mut c = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(o.min + egui::vec2(8.0, 5.0), egui::vec2(w - 16.0, chu_de::khung(16.0)))).layout(egui::Layout::left_to_right(egui::Align::Center)));
                    c.spacing_mut().item_spacing.x = 6.0;
                    c.add(egui::Spinner::new().size(12.0).color(CHU_MO));
                    c.label(RichText::new("Đang bóc").size(chu_de::co(12.0)).color(CHU_MO));
                } else {
                    // Ô đang tô vùng trên PDF: chính viền ô nhập đổi sang màu nút chính (không vẽ thêm khung)
                    let dang_to = m.kq.o_chon.as_ref().is_some_and(|(j, b)| *j == m.kq.i_xem && *b == tr.bien);
                    let ph = ui
                        .scope(|ui| {
                            if dang_to {
                                let net = Stroke::new(1.5, crate::giao_dien::bang_kieu::bang(ui.ctx()).nut_chinh);
                                let v = ui.visuals_mut();
                                v.widgets.inactive.bg_stroke = net;
                                v.widgets.hovered.bg_stroke = net;
                                v.selection.stroke = net;
                            }
                            if nhieu_dong {
                                ui.add(egui::TextEdit::multiline(&mut ban[k]).desired_rows(3).desired_width(w).font(egui::FontId::proportional(chu_de::co(12.5) * z)).hint_text(&tr.ten_cot))
                            } else {
                                // Ô 1 dòng: chữ dài tự xuống dòng (ô cao theo nội dung); Enter không thêm dòng mới
                                let f = egui::FontId::proportional(chu_de::co(12.0) * z);
                                let dem_doc = ((cao_o - ui.fonts_mut(|x| x.row_height(&f))) / 2.0).max(4.0);
                                ui.add(egui::TextEdit::multiline(&mut ban[k]).desired_rows(1).return_key(None).font(f).margin(egui::Margin::symmetric(6, dem_doc as i8)).desired_width(w).hint_text(&tr.ten_cot))
                            }
                        })
                        .inner;
                    let d = diem.get(&tr.bien);
                    if dang_to && ph.lost_focus() {
                        roi_o = true;
                    }
                    if ph.gained_focus() || ph.clicked() {
                        chon = Some((tr.bien.clone(), tr.ten_cot.clone()));
                    }
                    let (r, _) = ui.allocate_exact_size(egui::vec2(rong_diem, cao_o), Sense::hover());
                    if let Some(d) = d {
                        let mau = match crate::chuc_nang::boc_tach::core::diem_tin_cay::Bac::cua(Some(d.diem)) {
                            crate::chuc_nang::boc_tach::core::diem_tin_cay::Bac::Trang => crate::giao_dien::chu_de::XANH_LA,
                            crate::chuc_nang::boc_tach::core::diem_tin_cay::Bac::Cam => DO,
                            _ => CAM_CB,
                        };
                        ui.painter().text(r.right_center(), egui::Align2::RIGHT_CENTER, format!("{}%", d.diem), f_diem.clone(), mau);
                        if !d.ly_do.is_empty() {
                            ui.interact(r, ui.scope_id().with(("bt_kq_diem", k)), Sense::hover()).on_hover_text(&d.ly_do);
                        }
                    }
                }
            });
        }
    });
    // Mép kéo cột nhãn: dải dọc ở mép phải cột, ẩn khi thường; rê chuột mới hiện vạch, kéo đổi rộng, bấm đúp về mặc định
    let x_mep = vung.left() + rong_nhan + ui.spacing().item_spacing.x / 2.0;
    let mep = Rect::from_x_y_ranges(x_mep - 4.0..=x_mep + 4.0, vung.y_range());
    let ph_mep = ui.interact(mep, ui.scope_id().with("bt_kq_mep_nhan"), Sense::click_and_drag());
    if ph_mep.hovered() || ph_mep.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
        let mau = if ph_mep.dragged() { crate::giao_dien::bang_kieu::bang(ui.ctx()).nut_chinh } else { VIEN };
        ui.painter().vline(x_mep, vung.y_range(), Stroke::new(2.0, mau));
    }
    if ph_mep.dragged() {
        m.kq.rong_nhan = Some((rong_nhan + ph_mep.drag_delta().x) / z);
    }
    if ph_mep.double_clicked() {
        m.kq.rong_nhan = None;
    }
    if roi_o && chon.is_none() {
        m.kq.o_chon = None;
        m.kq.xem.bo_to();
    }
    if let Some((bien, ten)) = chon {
        let i = m.kq.i_xem;
        bang_day::chon_o(m, i, &bien, &ten);
    }
}

/// Lưu bản sửa tay của file `i`: ghi jsonl (biến đã sửa cộng dồn), cập nhật bảng.
fn luu_sua(m: &mut ManBocTach, loai: &LoaiTaiLieu, i: usize, ten: &str, so_trang: usize) {
    let Some((_, goc, ban)) = m.kq.sua.clone() else { return };
    let mut b = match m.tt.get(i) {
        Some(TrangThai::Xong(b)) => b.clone(),
        _ => BanGhi { file: ten.into(), loai: loai.ten.clone(), so_trang, gia_tri: BTreeMap::new(), loi: None, sua: vec![], canh_bao: None, giay: 0.0, token_vao: 0, token_ra: 0, tho: vec![], luc: 0, id: None, diem: Default::default(), vung: Default::default(), lan: String::new(), mo_hinh: String::new(), chua_day: false },
    };
    // Chỉ ghi các trường người dùng đã sửa (trường khác giữ giá trị hiện có)
    for (k, tr) in loai.truong.iter().enumerate() {
        let moi = ban.get(k).map_or_else(String::new, |s| s.trim().to_string());
        if goc.get(k).is_some_and(|g| *g == moi) {
            continue;
        }
        if !b.sua.contains(&tr.bien) {
            b.sua.push(tr.bien.clone());
        }
        b.gia_tri.insert(tr.bien.clone(), moi);
        b.diem.insert(tr.bien.clone(), DiemO { diem: 100, ly_do: "Đã sửa tay".into() });
    }
    // Lưu = người kiểm đã xem cả file: ô còn tô (dưới mức trắng) coi như đã xác nhận → 100%, hết tô, hết cảnh báo
    for d in b.diem.values_mut() {
        if d.diem < MOC_TRANG {
            *d = DiemO { diem: 100, ly_do: "Người kiểm đã xác nhận".into() };
        }
    }
    b.canh_bao = None;
    // Lưu (kể cả chỉ xác nhận) → chờ Đẩy lên: Sheet nhận giá trị và trạng thái OK mới
    b.chua_day = true;
    b.loi = None;
    b.luc = crate::chung::moc_sua::bay_gio_ms(); // sửa tay = lần sửa mới nhất của file này
    b.id = b.id.or(m.files[i].id);
    let _ = crate::chuc_nang::boc_tach::core::theo_id::ghi(Path::new(m.thu_muc.trim()), &b);
    m.tt[i] = TrangThai::Xong(b);
    m.kq.sua = None;
}

/// Hộp "Đã bóc tách xong" theo mẫu giao diện đang dùng (cùng kết quả như `ve_tong_ket`).
pub(crate) fn ve_tong_ket_theo_giao_dien(ctx: &egui::Context, t: &TongKet, link_sheet: &str) -> Option<ViecTongKet> {
    if crate::giao_dien::bang_kieu::bang(ctx).la_red_hat {
        hop_rh::ve_tong_ket_rh(ctx, t, link_sheet)
    } else {
        ve_tong_ket(ctx, t, link_sheet)
    }
}

/// Popup "Đã bóc tách xong" (mẫu Cổ điển).
pub(crate) fn ve_tong_ket(ctx: &egui::Context, t: &TongKet, link_sheet: &str) -> Option<ViecTongKet> {
    let mut kq = None;
    let tieu_de = {
        let mut job = egui::text::LayoutJob::default();
        job.append("Đã bóc tách xong ", 0.0, crate::giao_dien::widget::chu_dong(CHU, false));
        job.append(&t.ten_nguon, 0.0, crate::giao_dien::widget::chu_dong(CHU, true));
        job
    };
    let ph = kh::hop(ctx, "bt_tong_ket", 440.0, tieu_de, |ui| {
        kh::than(ui, "bt_than_tong_ket", 230.0, Margin::same(14), |ui| {
            let dong = |ui: &mut egui::Ui, nhan: &str, f: &dyn Fn(&mut egui::text::LayoutJob)| {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(egui::vec2(100.0, chu_de::khung(18.0)), Sense::hover());
                    ui.painter().text(r.left_center(), egui::Align2::LEFT_CENTER, nhan, egui::FontId::proportional(chu_de::co(12.0)), CHU_PHU);
                    let mut job = egui::text::LayoutJob::default();
                    f(&mut job);
                    // Đường dẫn dài xuống dòng, không kéo rộng popup
                    job.wrap.max_width = 440.0 - 28.0 - 100.0 - 12.0;
                    job.wrap.break_anywhere = true;
                    // Dựng sẵn galley: Label nhận LayoutJob sẽ ghi đè chế độ ngắt dòng của hàng ngang
                    let g = ui.fonts_mut(|f| f.layout_job(job));
                    ui.label(g);
                });
            };
            let dam = crate::giao_dien::widget::chu_dong(CHU, true);
            dong(ui, "Văn bản", &|j| {
                j.append(&format!("{} / {} file", so_nguyen(t.ok), so_nguyen(t.tong)), 0.0, dam.clone());
                if t.loi > 0 {
                    j.append(&format!(" · {} lỗi", t.loi), 0.0, crate::giao_dien::widget::chu_dong(DO, true));
                }
            });
            dong(ui, "Trang đã đọc", &|j| j.append(&format!("{} trang ({})", so_nguyen(t.trang), t.loai), 0.0, dam.clone()));
            dong(ui, "Trường", &|j| j.append(&format!("{} / {}{}", so_nguyen(t.truong_co), so_nguyen(t.truong_tong), if t.thieu > 0 { format!(" · {} file thiếu trường", t.thieu) } else { String::new() }), 0.0, dam.clone()));
            dong(ui, "Mô hình đọc", &|j| j.append(&t.mo_hinh, 0.0, dam.clone()));
            let tb = if t.so_file_chay > 0 { format!(" · TB {} s / file", giay(t.thoi_gian / t.so_file_chay as u32)) } else { String::new() };
            dong(ui, "Thời gian", &|j| j.append(&format!("{}{tb}", crate::giao_dien::dinh_dang::gio_phut_giay(t.thoi_gian)), 0.0, dam.clone()));
            dong(ui, "Token", &|j| j.append(&t.chu_token(), 0.0, dam.clone()));
            let excel = match &t.excel {
                Some(Ok(p)) => p.display().to_string(),
                Some(Err(e)) => format!("Excel lỗi: {e}"),
                None => "—".into(),
            };
            let sheet = t.tab_sheet.as_ref().map(|tab| format!("\nGoogle Sheet › tab {tab}"));
            dong(ui, "Ghi ra", &|j| j.append(&format!("{excel}{}", sheet.clone().unwrap_or_default()), 0.0, crate::giao_dien::widget::chu_dong(CHU, false)));
            if let Some(l) = &t.dung_som {
                dong(ui, "Dừng sớm", &|j| j.append(l, 0.0, crate::giao_dien::widget::chu_dong(DO, false)));
            }
            for l in &t.loai_mo_hinh {
                dong(ui, "Bỏ mô hình", &|j| j.append(l, 0.0, crate::giao_dien::widget::chu_dong(DO, false)));
            }
            if t.co_telegram {
                ui.add_space(6.0);
                ui.label(RichText::new("Thông tin và kết quả bóc tách đã được ghi lại").size(chu_de::co(11.0)).color(CHU_PHU));
            }
        });
        kh::chan(ui, |ui| {
            if t.loi > 0 && ui.add(kh::nut_chan(&format!("Chạy lại {} file lỗi", so_nguyen(t.loi)))).on_hover_text("Đọc lại mọi file đang lỗi").clicked() {
                kq = Some(ViecTongKet::ChayLaiLoi);
            }
            if t.loi > 0 && ui.add(kh::nut_chan("Xem file lỗi")).on_hover_text("Lọc danh sách: chỉ file lỗi").clicked() {
                kq = Some(ViecTongKet::XemLoi);
            }
            if ui.add(kh::nut_chan("Chép thông tin")).on_hover_text("Chép số file, trang, token vào / ra để tính tiền").clicked() {
                ui.ctx().copy_text(t.chu_chep());
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add(kh::nut_chan("Đóng")).clicked() {
                    kq = Some(ViecTongKet::Dong);
                }
                let co_sheet = !link_sheet.trim().is_empty();
                if ui.add_enabled(co_sheet, kh::nut_chan("Mở GSheet")).on_disabled_hover_text("Chưa khai link Google Sheet").clicked() {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(link_sheet.trim()));
                }
                let p_excel = t.excel.as_ref().and_then(|k| k.as_ref().ok()).filter(|p| p.exists());
                if ui.add_enabled(p_excel.is_some(), kh::nut_chan("Mở Excel")).on_disabled_hover_text("Không có file Excel").clicked() {
                    if let Some(p) = p_excel {
                        crate::giao_dien::chon_thu_muc::mo_bang_he_dieu_hanh(p);
                    }
                }
            });
        });
    });
    kq.or(ph.should_close().then_some(ViecTongKet::Dong))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn xong(n: usize) -> TrangThai {
        let gia_tri = (0..6).map(|k| (format!("b{k}"), if k < n { "x".to_string() } else { String::new() })).collect();
        TrangThai::Xong(BanGhi { file: String::new(), loai: String::new(), so_trang: 1, gia_tri, loi: None, sua: vec![], canh_bao: None, giay: 1.0, token_vao: 0, token_ra: 0, tho: vec![], luc: 0, id: None, diem: Default::default(), vung: Default::default(), lan: String::new(), mo_hinh: String::new(), chua_day: false })
    }

    #[test]
    fn nut_chay_khong_doc_lai_file_da_co_ket_qua_khi_chua_xac_nhan() {
        let cho = || TrangThai::Cho;
        assert_eq!(nut_chay(&[cho(), cho(), cho()], true, 3), NutChay::BatDau, "chưa chạy lần nào");
        let lo: Vec<TrangThai> = (0..100).map(|i| if i < 60 { xong(6) } else { cho() }).collect();
        assert_eq!(nut_chay(&lo, true, 100), NutChay::TiepTuc(40), "60/100 xong → chỉ đọc 40 file còn lại");
        let co_loi = [xong(6), TrangThai::Loi("x".into()), cho()];
        assert_eq!(nut_chay(&co_loi, true, 3), NutChay::TiepTuc(1), "file lỗi đã có kết quả (lọc `lỗi` để đọc lại)");
        assert_eq!(nut_chay(&[xong(6), xong(5)], true, 2), NutChay::ChayLaiTatCa, "đã đọc hết → chỉ còn Chạy lại tất cả (có xác nhận)");
        assert_eq!(nut_chay(&lo, false, 7), NutChay::ChayLaiLoc(7), "ô lọc có chữ → như cũ: đọc lại file đang hiện");
        assert_eq!(chi_so_chua_doc(&co_loi), vec![2]);
    }

    #[test]
    fn loc_theo_ten_va_trang_thai() {
        assert!(khop_loc("HS01_VB05.pdf", &xong(5), "5/6", 6));
        assert!(!khop_loc("HS01_VB06.pdf", &xong(6), "5/6", 6));
        assert!(khop_loc("HS02_VB04.pdf", &TrangThai::Loi("x".into()), "lỗi", 6));
        assert!(khop_loc("a.pdf", &TrangThai::Dang, "Đọc", 6));
        assert!(khop_loc("a.pdf", &TrangThai::Cho, "-", 6));
        assert!(khop_loc("HS-01/Tờ trình.pdf", &TrangThai::Cho, "to trinh", 6), "tên không dấu");
        assert!(!khop_loc("HS-01/a.pdf", &TrangThai::Cho, "vb09", 6));
        assert!(khop_loc("x", &TrangThai::Cho, "  ", 6));
    }
}

#[cfg(test)]
mod tests_chuyen_file_chua_luu {
    use super::*;
    use crate::chuc_nang::boc_tach::core::loai_tai_lieu;
    use egui_kittest::kittest::Queryable;
    use std::cell::RefCell;
    use std::rc::Rc;

    /// Màn Bóc tách 3 file đã đọc, đang xem file 0 ở tab Kết quả (giao diện cổ điển).
    fn dung() -> (Rc<RefCell<ManBocTach>>, egui_kittest::Harness<'static>, std::path::PathBuf) {
        let d = std::env::temp_dir().join(format!("dema4_chuyen_file_{}_{:?}", std::process::id(), std::thread::current().id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let mut m = ManBocTach { ds_loai: loai_tai_lieu::co_san(), ..Default::default() };
        m.loai = m.ds_loai.iter().position(|l| l.ten == "Văn bản hành chính");
        let loai = m.loai_chon().unwrap().clone();
        m.thu_muc = d.display().to_string();
        for (k, ten) in ["a.pdf", "b.pdf", "c.pdf"].iter().enumerate() {
            m.files.push(super::super::FilePdf { duong_dan: d.join(ten), ten: ten.to_string(), so_trang: 1, id: None });
            let mut b = BanGhi::loi(ten, &loai, 1, "x");
            b.loi = None;
            for t in &loai.truong {
                b.gia_tri.insert(t.bien.clone(), format!("{} {k}", t.ten_cot));
                b.diem.insert(t.bien.clone(), DiemO { diem: 99, ly_do: String::new() });
            }
            m.tt.push(TrangThai::Xong(b));
        }
        let m = Rc::new(RefCell::new(m));
        let m2 = m.clone();
        let cfg = CauHinhBocTach::default();
        let h = egui_kittest::Harness::builder().with_size(egui::vec2(1300.0, 800.0)).build_ui(move |ui| {
            crate::giao_dien::chu_de::cai_giao_dien(ui.ctx());
            ve(&mut m2.borrow_mut(), ui, &cfg, &BTreeMap::new());
        });
        (m, h, d)
    }

    fn sua_o_dau(m: &Rc<RefCell<ManBocTach>>, gia_tri: &str) {
        let mut m = m.borrow_mut();
        let Some((_, _, b)) = &mut m.kq.sua else { panic!("chưa nạp bản sửa") };
        b[0] = gia_tri.to_string();
    }

    fn gia_tri_dau(m: &Rc<RefCell<ManBocTach>>, i: usize) -> String {
        let m = m.borrow();
        let loai = m.loai_chon().unwrap();
        match &m.tt[i] {
            TrangThai::Xong(b) => b.theo_truong(loai)[0].clone(),
            _ => panic!(),
        }
    }

    /// Chuyển file khi còn ô sửa chưa Lưu: giữ file, hỏi; Huỷ ở lại; Bỏ chuyển không lưu; Lưu lưu rồi chuyển.
    #[test]
    fn chuyen_file_khi_chua_luu_hoi_huy_bo_luu() {
        let (m, mut h, d) = dung();
        h.run_steps(3);
        let goc0 = gia_tri_dau(&m, 0);
        sua_o_dau(&m, "SỬA");
        m.borrow_mut().kq.i_xem = 1; // bấm file b.pdf ở danh sách
        h.run_steps(3);
        assert_eq!((m.borrow().kq.i_xem, m.borrow().kq.hoi_chuyen), (0, Some(1)), "giữ file đang sửa, hỏi");
        h.get_by_label("Huỷ").click();
        h.run_steps(3);
        assert_eq!(m.borrow().kq.i_xem, 0, "Huỷ: ở lại");
        assert!(m.borrow().kq.dang_sua(), "Huỷ: phần sửa còn");
        m.borrow_mut().kq.i_xem = 2;
        h.run_steps(3);
        h.get_by_label("Bỏ").click();
        h.run_steps(3);
        assert_eq!(m.borrow().kq.i_xem, 2, "Bỏ: chuyển tới file đã chọn");
        assert_eq!(gia_tri_dau(&m, 0), goc0, "Bỏ: không lưu");
        // Sửa file 2 rồi chuyển, chọn Lưu
        sua_o_dau(&m, "LƯU");
        m.borrow_mut().kq.i_xem = 0;
        h.run_steps(3);
        // Hộp vẽ sau cùng (lớp trên): nút "Lưu" của hộp là nút cuối, khác nút Lưu trên thanh công cụ
        h.get_all_by_label("Lưu").last().expect("có nút Lưu của hộp").click();
        h.run_steps(3);
        assert_eq!(m.borrow().kq.i_xem, 0, "Lưu: chuyển tiếp");
        assert_eq!(gia_tri_dau(&m, 2), "LƯU", "Lưu: ghi giá trị sửa");
        assert!(matches!(&m.borrow().tt[2], TrangThai::Xong(b) if b.chua_day), "chờ Đẩy lên");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Đang gõ trong ô chữ: Ctrl+→ để ô chữ di chuyển con trỏ, không chuyển file; rời ô thì Ctrl+→ sang file sau.
    #[test]
    fn ctrl_mui_ten_khi_dang_go_khong_chuyen_file() {
        let (m, mut h, d) = dung();
        h.run_steps(3);
        // Ô "Số thứ tự file" là ô chữ như ô giá trị: cùng luật bàn phím khi đang gõ
        h.get_by_label("Số thứ tự file").click();
        h.run_steps(2);
        h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::ArrowRight);
        h.run_steps(3);
        assert_eq!(m.borrow().kq.i_xem, 0, "đang gõ: không chuyển file");
        h.key_press(egui::Key::Escape);
        h.run_steps(2);
        h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::ArrowRight);
        h.run_steps(3);
        assert_eq!(m.borrow().kq.i_xem, 1, "rời ô: Ctrl+→ sang file sau");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Lưu chỉ để xác nhận (không đổi giá trị) cũng đánh dấu chờ Đẩy lên; ô dưới mức trắng thành 100%.
    #[test]
    fn luu_xac_nhan_cung_cho_day_len() {
        let (m, mut h, d) = dung();
        {
            let mut mm = m.borrow_mut();
            if let TrangThai::Xong(b) = &mut mm.tt[0] {
                b.diem.values_mut().next().unwrap().diem = 40;
            }
        }
        h.run_steps(3);
        {
            let mut mm = m.borrow_mut();
            let loai = mm.loai_chon().unwrap().clone();
            luu_sua(&mut mm, &loai, 0, "a.pdf", 1);
        }
        let mm = m.borrow();
        let TrangThai::Xong(b) = &mm.tt[0] else { panic!() };
        assert!(b.chua_day, "xác nhận → chờ Đẩy lên");
        assert!(b.diem.values().all(|d| d.diem >= MOC_TRANG), "ô tô → đã xác nhận");
        let _ = std::fs::remove_dir_all(&d);
    }
}
