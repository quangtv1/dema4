//! Màn Bóc tách dữ liệu (theo prototype đã duyệt `plans/261027-1736-tach-van-ban-tu-dong/prototype-tach-van-ban.html`,
//! màn `#manBocTach`): khối đầu vào 2 dòng (Nguồn văn bản · Loại tài liệu / Mô hình đọc · Ghi ra), giới thiệu 3 bước
//! tới khi chọn đủ, rồi 2 tab Trường dữ liệu / Kết quả bóc; dòng đáy tóm tắt + nút Bắt đầu.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::Duration;

use eframe::egui::{self, Align, Color32, Layout, Margin, Rect, RichText, Sense, Stroke};

use crate::chuc_nang::boc_tach::core::loai_tai_lieu::{self, LoaiTaiLieu};
use crate::chung::cau_hinh::CauHinhBocTach;
use crate::giao_dien::chu_de;
use crate::giao_dien::chu_de::{CHU, CHU_MO, CHU_PHU, DO, NEN_TIEU_DE, VIEN, VIEN_NHAT, VIEN_TAB_CHON, XANH_LA};
use crate::giao_dien::dinh_dang::so_nguyen;
use crate::giao_dien::widget::{nut, nut_mau};
use crate::giao_dien::widget::{kieu_o_chon, mui_ten_chon};
use crate::giao_dien::bieu_tuong::{self as bt, BieuTuong};

pub mod cau_hinh;
mod chip_trang_thai;
mod chon_profile;
mod dau_vao;
pub(crate) mod nang_cao_nguon;
mod hop_chon_sheet;
mod hop_loai;
pub(crate) mod ket_qua;
mod kieu_red_hat;
mod len_bucket;
mod nguon_kho;
mod truong;
mod xem_pdf;

fn rong_nhan() -> f32 { chu_de::khung(104.0) }
fn rong_nguon() -> f32 { chu_de::khung(150.0) }
/// Khối phải 2 dòng đầu vào (Loại tài liệu / Ghi ra) — như khối phải màn Sinh mục lục.
fn rong_khoi_phai() -> f32 { chu_de::khung(354.0) }
fn cao_tab() -> f32 { chu_de::khung(30.0) }
fn rong_tab() -> f32 { chu_de::khung(170.0) }
const CAM: Color32 = Color32::from_rgb(0xB8, 0x5F, 0x00);
const NUT_TAT: Color32 = Color32::from_rgb(0xB8, 0xB8, 0xB8);
/// Giây đọc 1 trang khi chưa Thử đọc (ước tính thời gian ở dòng đáy).
const GIAY_MOI_TRANG: f32 = 3.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Truong,
    KetQua,
}

/// File PDF trong thư mục nguồn (gồm thư mục con), số trang đếm ở luồng nền.
#[derive(Debug, Clone, PartialEq)]
pub struct FilePdf {
    pub duong_dan: PathBuf,
    /// Tên hiển thị: đường dẫn tương đối so với thư mục nguồn.
    pub ten: String,
    pub so_trang: usize,
    /// Id nội dung PDF (kho) — kết quả tìm lại được khi đổi tên / di chuyển thư mục.
    pub id: Option<crate::chung::kho::Id>,
}

/// Danh sách PDF của nguồn kho nhớ lại lần liệt kê gần nhất (trong thư mục dữ liệu của bộ đệm): mở lại hiện bảng ngay.
const FILE_DS_NHO: &str = "ds_file_kho.json";

#[derive(serde::Serialize, serde::Deserialize)]
struct DongDsNho {
    ten: String,
    url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    id: Option<crate::chung::kho::Id>,
}

fn ds_file_nho(thu_muc: &Path) -> Option<Vec<FilePdf>> {
    let s = std::fs::read_to_string(crate::chung::du_lieu_an::thu_muc_an(thu_muc).join(FILE_DS_NHO)).ok()?;
    let ds: Vec<DongDsNho> = serde_json::from_str(&s).ok()?;
    (!ds.is_empty()).then(|| ds.into_iter().map(|d| FilePdf { ten: d.ten, duong_dan: PathBuf::from(d.url), so_trang: 0, id: d.id }).collect())
}

/// Danh sách file tạm từ các file đã có kết quả (bản ghi mới nhất mỗi file, mọi loại tài liệu): URL dựng theo
/// `goc/bucket/tiền tố/tên`. Chỉ để hiện bảng trong lúc liệt kê kho — liệt kê xong thay bằng danh sách thật.
fn ds_tu_ket_qua(thu_muc: &Path, goc: &str, bucket: &str, tien_to: &str) -> Option<Vec<FilePdf>> {
    let s = std::fs::read_to_string(crate::chuc_nang::boc_tach::core::luu::file_jsonl(thu_muc)).ok()?;
    let mut theo_ten: BTreeMap<String, Option<crate::chung::kho::Id>> = BTreeMap::new();
    for ((ten, _), b) in crate::chuc_nang::boc_tach::core::luu::doc_tat_ca(&s) {
        let id = theo_ten.entry(ten).or_default();
        if id.is_none() {
            *id = b.id;
        }
    }
    let ds: Vec<FilePdf> = theo_ten
        .into_iter()
        .filter_map(|(ten, id)| {
            let mut u = url::Url::parse(goc).ok()?;
            u.path_segments_mut().ok()?.pop_if_empty().push(bucket.trim()).extend(format!("{tien_to}{ten}").split('/'));
            Some(FilePdf { duong_dan: PathBuf::from(u.to_string()), ten, so_trang: 0, id })
        })
        .collect();
    (!ds.is_empty()).then_some(ds)
}

fn ghi_ds_file_nho(thu_muc: &Path, files: &[FilePdf]) {
    let ds: Vec<DongDsNho> = files.iter().map(|f| DongDsNho { ten: f.ten.clone(), url: f.duong_dan.to_string_lossy().into_owned(), id: f.id }).collect();
    let an = crate::chung::du_lieu_an::thu_muc_an(thu_muc);
    if std::fs::create_dir_all(&an).is_ok() {
        // Ghi file tạm rồi đổi tên: tắt app giữa chừng không để lại danh sách dở
        let tam = an.join(format!("{FILE_DS_NHO}.tam"));
        if serde_json::to_vec(&ds).ok().is_some_and(|b| std::fs::write(&tam, b).is_ok()) {
            let _ = std::fs::rename(&tam, an.join(FILE_DS_NHO));
        }
    }
}

/// Cỡ chữ khối Kết quả (%): bước, nhỏ nhất, lớn nhất.
pub(crate) const BUOC_CO_CHU: u16 = 10;
pub(crate) const CO_CHU_NHO: u16 = 70;
pub(crate) const CO_CHU_LON: u16 = 200;

/// Kẹp cỡ chữ khối Kết quả vào khoảng cho phép (file cấu hình sửa tay).
pub(crate) fn kep_co_chu(v: u16) -> u16 {
    v.clamp(CO_CHU_NHO, CO_CHU_LON)
}

pub(crate) enum Hop {
    CauLenh(bool),
    Sua(hop_loai::BanSua),
    XacNhanXoa(hop_loai::BanSua),
    LuuMoi(hop_loai::BanSua, String),
    /// Hỏi trước khi đọc lại cả thư mục (kể cả file đã có kết quả); danh sách file lập lúc bấm xác nhận
    /// (thư mục có thể đã đổi trong lúc hộp đang mở).
    XacNhanChayLai,
    /// Mẫu Red Hat: hộp xác nhận trước khi chạy `ds` (nút chạy nào đã bấm) — Cổ điển chạy ngay.
    XacNhanChay(Vec<usize>, ket_qua::NutChay),
    /// Bấm chạy: so trạng thái OK (Google Sheet → Excel → kết quả trên máy) với thư mục rồi chọn "chưa OK và file mới"
    /// hoặc "chạy lại toàn bộ". `true` = đã yêu cầu đọc lại trạng thái lúc mở hộp.
    ChonChay(bool),
}

pub struct ManBocTach {
    pub thu_muc: String,
    pub files: Vec<FilePdf>,
    quet: Option<Receiver<Result<Vec<FilePdf>, String>>>,
    /// Số PDF đã liệt kê được trên kho trong lượt quét đang chạy (thanh đáy đếm dần).
    dem_quet: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    /// Bảng đang hiện danh sách file nhớ từ lần mở trước, chờ liệt kê lại trên kho xong để cập nhật.
    pub(crate) ds_nho: bool,
    loi_quet: Option<String>,
    pub ds_loai: Vec<LoaiTaiLieu>,
    pub loai: Option<usize>,
    /// Mã profile đang chọn (`None` = chưa có profile nào đang Dùng).
    pub(crate) profile: Option<String>,
    /// Thư mục đang mở từ ngoài (Gần đây, kéo thả, Scan): thay nguồn của profile cho lần này, không sửa profile.
    pub(crate) ghi_de: bool,
    /// Nguồn đang bật của profile lúc nạp: profile đổi nguồn (Sửa profile) thì nạp lại.
    pub(crate) nguon_da_nap: Vec<crate::chuc_nang::boc_tach::core::profile::ViTriNguon>,
    /// Các nguồn của profile (mỗi nguồn 1 thư mục làm việc) và nguồn đang xem.
    pub(crate) nguon_lam: Vec<chon_profile::NguonLam>,
    /// Cửa sổ app có đang được chọn ở khung hình trước (`None` = chưa biết): quay lại app thì quét lại nguồn.
    focus_truoc: Option<bool>,
    pub(crate) i_nguon: usize,
    /// Trang cần đọc của đầu vào đang xem (chip, trống = cả file), cập nhật mỗi khung hình theo Nâng cao của đầu vào.
    pub(crate) chon_trang: String,
    pub(crate) nap: Option<chon_profile::NapNguon>,
    /// Việc mở thư mục từ ngoài chờ `ve` xử lý (cần Cấu hình).
    pub(crate) cho_mo: Option<chon_profile::MoNgoai>,
    /// Mở lại từ Gần đây: (file Excel, (link, tab) Google Sheet) đã ghi lần trước — áp sau khi mở thư mục.
    pub(crate) cho_noi_ghi: Option<(Option<std::path::PathBuf>, Option<(String, String)>)>,
    /// Kết quả Kiểm tra kết nối các mô hình của profile.
    pub(crate) ket_noi: Option<chon_profile::KetNoi>,
    /// Profile có mô hình dùng được (cập nhật mỗi khung hình).
    pub(crate) mo_hinh_ok: bool,
    /// Lần chạy cả profile đang diễn ra (bao quanh các lần chạy từng thư mục nguồn).
    pub(crate) lan: Option<ket_qua::LanChayProfile>,
    /// Việc chạy kèm theo lần bấm nút chạy sắp tới (các nguồn còn lại, chạy lại file lỗi).
    pub(crate) ke_hoach: ket_qua::KeHoach,
    pub tab: Tab,
    /// Thu gọn khối đầu vào (nút góc phải hàng tab).
    pub gon: bool,
    /// Màn giới thiệu (chưa đủ Nguồn + Mô hình + Loại): cột trái mở sẵn với "Gần đây"; nút ở chân dải thu gọn / mở lại.
    mo_trai_gt: bool,
    pub(crate) truong: truong::TabTruong,
    pub(crate) hop: Option<Hop>,
    /// Bấm mục "Cấu hình mô hình…" của ô Mô hình đọc → app mở Cấu hình › Bóc tách.
    pub mo_cau_hinh: bool,
    /// Bấm link Mô hình đọc / Loại tài liệu ở màn giới thiệu → mở ô chọn tương ứng.
    mo_o: Option<&'static str>,
    /// Trạng thái từng file (cùng thứ tự `files`).
    pub(crate) tt: Vec<ket_qua::TrangThai>,
    pub(crate) chay: Option<ket_qua::DangChay>,
    pub(crate) kq: ket_qua::TabKetQua,
    pub(crate) tong_ket: Option<ket_qua::TongKet>,
    /// File Excel đã ghi lần gần nhất (hoặc lỗi ghi).
    pub(crate) excel: Option<Result<PathBuf, String>>,
    /// Hàng đợi Google Sheet của lần chạy (giữ sau khi chạy để gửi lại / ghi đè khi Lưu).
    pub(crate) sheet: Vec<ket_qua::SheetLam>,
    /// Sao lưu kết quả lên trạm (Drive của Sao Mai, mỗi máy 1 thư mục) — luôn bật, ngoài cấu hình Sheet người dùng.
    pub(crate) sao_luu: Option<crate::chuc_nang::boc_tach::core::sheet::DongBoSheet>,
    pub(crate) loi_sheet: Option<String>,
    /// Khoảng tối thiểu giữa 2 lần ghi lại cả tab Sheet.
    pub(crate) khoang_sheet: std::time::Duration,
    pub(crate) tab_sheet: String,
    /// Khoá (đường dẫn đầy đủ) các file vừa đọc / sửa trong phiên ghi Sheet này: thay dòng cùng khoá trên Sheet; kết quả
    /// cũ khác chỉ thêm khi Sheet chưa có (không đè trạng thái người dùng đã sửa trên Sheet).
    pub(crate) doc_lan_nay: std::collections::HashSet<String>,
    /// Đẩy lên vừa bấm: bảng nộp tới cho Sheet ghi lại cả tab (xoá sạch rồi ghi), dùng 1 lần.
    pub(crate) day_thay_het: std::cell::Cell<bool>,
    /// Sheet chọn lúc chạy (ghi vào Sheet có sẵn thay cho cấu hình của profile); `None` = theo profile.
    pub(crate) sheet_dich: Option<ket_qua::SheetChon>,
    /// Trạng thái từng file đọc từ Sheet đích có sẵn (để đọc lại file chưa OK).
    pub(crate) sheet_tt: Option<ket_qua::DocTrangThaiSheet>,
    /// Tab Excel ghi lần chạy này (`None` = tab mặc định, tự tạo nếu chưa có).
    pub(crate) tab_excel: Option<String>,
    /// File Excel chọn lại trong hộp Kết quả (None = file mặc định theo profile).
    pub(crate) excel_chon: Option<std::path::PathBuf>,
    /// Lần chạy này không ghi Google Sheet (người dùng bỏ tick Sheet ở hộp Kết quả), kể cả khi profile có Sheet.
    pub(crate) khong_sheet: bool,
    /// Hộp chọn Google Sheet + tab (xem trước dữ liệu) đang mở.
    pub(crate) hop_chon_sheet: Option<hop_chon_sheet::HopChonSheet>,
    /// Thời gian lần chạy gần nhất (dòng đáy).
    pub(crate) thoi_gian_chay: Option<Duration>,
    /// Thời gian lượt chạy gần nhất (ms) cho tab Thông tin của bản sao lưu (luồng sao lưu đọc).
    pub(crate) ms_chay_sao_luu: std::sync::Arc<std::sync::atomic::AtomicU64>,
    /// Bấm Bắt đầu / Chạy lại: danh sách file cần chạy (xử lý sau khi vẽ, cần Cấu hình + khoá).
    yeu_cau_chay: Option<Vec<usize>>,
    /// Đã chọn sẵn profile (1 lần mỗi lần mở màn).
    da_mac_dinh: bool,
    pub license: std::sync::Arc<crate::chung::license::KiemTra>,
    pub(crate) hop_license: Option<crate::giao_dien::hop_license::HopLicense>,
    /// Danh sách file chờ chạy khi popup license cho phép chạy.
    cho_chay: Option<Vec<usize>>,
    /// Ô đường dẫn của màn làm việc đang có focus: xoá hết chữ để gõ đường dẫn khác không đưa về màn đầu.
    dang_go: bool,
    /// PDF vừa lưu từ Scan Canon: chạy riêng các file này khi danh sách thư mục đã quét xong.
    cho_tu_scan: Vec<PathBuf>,
    /// Gemini gọi theo lô: lô đã gửi / đang chuẩn bị / kết quả chờ nhận.
    pub(crate) lo: ket_qua::lo::TheoDoiLo,
    /// Dòng thông báo ngắn ở cuối màn (hiện vài giây).
    ghi_chu: Option<(String, std::time::Instant)>,
    /// Mẫu Red Hat: đã bấm ✕ ở hộp "Đang bóc tách" (việc vẫn chạy, nút Dừng ở thanh dưới); hết lần chạy thì hiện lại.
    pub(crate) an_hop_chay: bool,
    /// Nguồn đang dùng là một thư mục trên kho đám mây (`None` = Máy tính). Chỉ sống trong phiên làm việc của màn.
    nguon: Option<crate::chung::luu_tru_s3::kho_dang_nhap::NguonKho>,
    /// `nguon` còn khớp một kho đã đăng nhập (cập nhật mỗi khung hình): màn đầu không thay cho màn làm việc.
    la_kho: bool,
    /// Hộp đăng nhập kho / chọn thư mục trên kho đang mở.
    hop_kho: Option<nguon_kho::HopKho>,
    /// Kho bí mật của hệ điều hành (nạp lần đầu dùng): khoá truy cập của nguồn kho.
    kho_bi_mat: Option<std::sync::Arc<dyn crate::chung::luu_tru_s3::bi_mat::KhoBiMat>>,
    /// Đã bấm ✕ ở ô Profile: không tự chọn lại profile, chờ người dùng chọn.
    pub(crate) bo_chon: bool,
    /// Chế độ Mặc định: hộp chọn thư mục / duyệt kho đang chờ.
    pub(crate) cho_nhanh: dau_vao::ChoNguonNhanh,
    /// Đồng bộ bucket → bộ đệm đang chạy.
    dong_bo: Option<nguon_kho::DongBoKho>,
    /// Kết quả đồng bộ gần nhất (thanh đáy).
    ket_qua_kho: Option<nguon_kho::KetQuaKho>,
    /// Đường dẫn kho đang gõ tay ở ô đầu vào (`None` = hiện đường dẫn của nguồn đang dùng).
    go_kho: Option<String>,
    /// Đường dẫn kho gõ tay không dùng được (cảnh báo đỏ ở thanh đáy).
    loi_go_kho: Option<String>,
    /// Đẩy kết quả lên bucket của thư mục đang mở.
    len_bucket: len_bucket::LenBucket,
    /// Việc chọn ở menu "Đổi…" nơi đẩy kết quả (dòng đáy vẽ, `ve` xử lý vì cần sửa Cấu hình).
    viec_noi_ket_qua: Option<crate::giao_dien::kho_dam_may::LuaChonNoi>,
}

/// Loại tài liệu chọn sẵn khi mở màn Bóc tách.
const LOAI_MAC_DINH: &str = "Văn bản hành chính";

impl Default for ManBocTach {
    fn default() -> Self {
        let mut m = Self {
            thu_muc: String::new(),
            files: vec![],
            quet: None,
            dem_quet: Default::default(),
            ds_nho: false,
            loi_quet: None,
            ds_loai: loai_tai_lieu::doc(&loai_tai_lieu::file_mac_dinh()),
            loai: None,
            profile: None,
            ghi_de: false,
            nguon_da_nap: Vec::new(),
            nguon_lam: Vec::new(),
            focus_truoc: None,
            i_nguon: 0,
            chon_trang: String::new(),
            nap: None,
            cho_mo: None,
            cho_noi_ghi: None,
            ket_noi: None,
            mo_hinh_ok: false,
            lan: None,
            ke_hoach: Default::default(),
            tab: Tab::Truong,
            gon: false,
            mo_trai_gt: true,
            truong: Default::default(),
            hop: None,
            mo_cau_hinh: false,
            mo_o: None,
            tt: vec![],
            chay: None,
            kq: Default::default(),
            tong_ket: None,
            thoi_gian_chay: None,
            ms_chay_sao_luu: Default::default(),
            excel: None,
            sheet: Vec::new(),
            sao_luu: None,
            loi_sheet: None,
            khoang_sheet: crate::chuc_nang::boc_tach::core::sheet::KHOANG_GHI,
            tab_sheet: String::new(),
            doc_lan_nay: Default::default(),
            day_thay_het: Default::default(),
            sheet_dich: None,
            sheet_tt: None,
            tab_excel: None,
            excel_chon: None,
            khong_sheet: false,
            hop_chon_sheet: None,
            yeu_cau_chay: None,
            da_mac_dinh: false,
            dang_go: false,
            license: crate::chung::license::KiemTra::mac_dinh(),
            hop_license: None,
            cho_chay: None,
            cho_tu_scan: Vec::new(),
            lo: Default::default(),
            ghi_chu: None,
            an_hop_chay: false,
            nguon: None,
            la_kho: false,
            bo_chon: false,
            cho_nhanh: Default::default(),
            hop_kho: None,
            kho_bi_mat: None,
            dong_bo: None,
            ket_qua_kho: None,
            go_kho: None,
            loi_go_kho: None,
            len_bucket: Default::default(),
            viec_noi_ket_qua: None,
        };
        // Mở màn là đã chọn sẵn loại tài liệu mặc định
        m.loai = m.loai_mac_dinh();
        m
    }
}

/// Chỉ số trong `files` của các đường dẫn `cho` (so theo NFC, không phân biệt hoa thường: ổ Windows và macOS
/// mặc định không phân biệt), theo thứ tự danh sách.
fn chi_so_theo_duong_dan(files: &[FilePdf], cho: &[PathBuf]) -> Vec<usize> {
    let chuan = |p: &Path| crate::chung::duong_dan::nfc(&p.to_string_lossy().replace('\\', "/")).to_lowercase();
    let cho: std::collections::HashSet<String> = cho.iter().map(|p| chuan(p)).collect();
    files.iter().enumerate().filter(|(_, f)| cho.contains(&chuan(&f.duong_dan))).map(|(i, _)| i).collect()
}

impl ManBocTach {
    /// Mở lại như lần đầu (chuyển từ chức năng khác sang).
    pub fn dat_lai(&mut self) {
        let license = self.license.clone();
        *self = Self { license, ..Self::default() };
    }

    pub fn dang_chay(&self) -> bool {
        self.chay.is_some() || self.kq.doc_lai.is_some() || self.lan.is_some()
    }

    /// Mở thư mục `thu_muc` và chạy riêng các PDF `files` vừa lưu từ Scan Canon. Chưa chọn đủ loại tài liệu và mô hình
    /// thì chỉ mở thư mục và nhắc chọn.
    pub fn nhan_tu_scan(&mut self, thu_muc: &Path, files: Vec<PathBuf>, ctx: &egui::Context) {
        self.chon_thu_muc(thu_muc.display().to_string(), ctx);
        self.cho_tu_scan = files;
    }

    /// Danh sách file của thư mục vừa quét xong: có việc chờ từ Scan Canon thì chạy đúng các file đó.
    pub(crate) fn ap_cho_tu_scan(&mut self) {
        if self.cho_tu_scan.is_empty() {
            return;
        }
        let cho = std::mem::take(&mut self.cho_tu_scan);
        let ds = chi_so_theo_duong_dan(&self.files, &cho);
        if ds.is_empty() {
            self.ghi_chu = Some(("Không thấy các PDF vừa quét trong thư mục.".into(), std::time::Instant::now()));
        } else if self.loai_chon().is_some() && self.mo_hinh_ok {
            self.yeu_cau_chay = Some(ds);
        } else {
            self.ghi_chu = Some(("Chọn loại tài liệu và kiểm tra mô hình của profile rồi bấm Bắt đầu.".into(), std::time::Instant::now()));
        }
    }

    /// Dòng thông báo ngắn ở cuối màn.
    fn thong_bao_ngan(&mut self, chu: &str) {
        self.ghi_chu = Some((chu.to_string(), std::time::Instant::now()));
    }

    fn ve_ghi_chu(&mut self, ctx: &egui::Context) {
        let Some((chu, luc)) = &self.ghi_chu else { return };
        if luc.elapsed() > Duration::from_secs(6) {
            self.ghi_chu = None;
            return;
        }
        ctx.request_repaint_after(Duration::from_millis(500));
        egui::Area::new(egui::Id::NULL.with("bt_ghi_chu")).anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, -64.0)).order(egui::Order::Foreground).show(ctx, |ui| {
            egui::Frame::new().fill(Color32::from_rgb(0x1f, 0x29, 0x37)).corner_radius(4).inner_margin(Margin::symmetric(14, 7)).show(ui, |ui| {
                ui.label(RichText::new(chu.as_str()).size(chu_de::co(12.0)).color(Color32::WHITE));
            });
        });
    }

    /// Loại tài liệu chọn sẵn: "Văn bản hành chính" nếu còn trong danh sách.
    fn loai_mac_dinh(&self) -> Option<usize> {
        self.ds_loai.iter().position(|l| l.ten == LOAI_MAC_DINH)
    }

    pub fn loai_chon(&self) -> Option<&LoaiTaiLieu> {
        self.loai.and_then(|i| self.ds_loai.get(i))
    }

    /// Đủ 3 bước: có file PDF, profile có mô hình đọc dùng được và đã chọn loại tài liệu.
    pub fn du_buoc(&self) -> [bool; 3] {
        [!self.files.is_empty(), self.mo_hinh_ok, self.loai.is_some()]
    }

    fn san_sang(&self) -> bool {
        self.du_buoc().iter().all(|x| *x)
    }

    /// Số trang sẽ gửi đọc theo trang đọc của loại tài liệu.
    pub fn so_trang_doc(&self) -> usize {
        self.loai_chon().map_or(0, |_| self.files.iter().map(|f| self.so_trang_se_doc(f.so_trang)).sum())
    }

    /// Số trang sẽ gửi đọc của 1 file `n` trang theo trang đã chọn ở Nâng cao của đầu vào (nguồn kho: cả file).
    pub(crate) fn so_trang_se_doc(&self, n: usize) -> usize {
        crate::chuc_nang::tach_van_ban::core::cat_nang_cao::trang_theo_chuoi(&self.chon_trang, n).len()
    }

    /// Dòng Làm tiếp gần đây: số file đã có kết quả của loại đang chọn (+ số lỗi). Chỉ ghi phiên đã chạy (có file đã đọc
    /// xong / lỗi, đang chạy, hoặc đã gửi lô); mở thư mục rồi bỏ đi không thêm dòng.
    pub fn muc_gan_day(&self) -> Option<crate::giao_dien::gan_day::MucGanDay> {
        use crate::giao_dien::gan_day::{so, ChucNang, MucGanDay, TinhTrang};
        use ket_qua::TrangThai;
        if self.thu_muc.trim().is_empty() || self.files.is_empty() {
            return None;
        }
        let l = self.loai_chon()?;
        let tong = self.files.len();
        let xong = self.tt.iter().filter(|t| matches!(t, TrangThai::Xong(_))).count();
        let loi = self.tt.iter().filter(|t| matches!(t, TrangThai::Loi(_))).count();
        if xong + loi == 0 && !self.dang_chay() && self.lo.ds.is_empty() {
            return None;
        }
        let mut chu = format!("{}/{} file", so(xong), so(tong));
        if loi > 0 {
            chu += &format!(" · {loi} lỗi");
        }
        let mut m = MucGanDay::moi(ChucNang::BocTach, self.thu_muc.trim(), TinhTrang { chu, xong: (xong + loi) as u32, tong: tong as u32, loi: loi > 0 });
        m.loai = Some(l.ten.clone());
        m.kho = self.nguon.clone();
        // Nơi đã ghi kết quả: mở lại từ Gần đây thì ghi tiếp / mở đúng file Excel và Google Sheet này
        m.excel = self.excel_da_ghi().map(|p| p.display().to_string());
        m.link_sheet = self.sheet_da_ghi();
        m.profile = self.profile.clone();
        Some(m)
    }

    /// Mở từ Làm tiếp gần đây: thư mục + loại tài liệu (còn trong danh sách) + tab Kết quả; kết quả cũ nạp khi quét xong.
    /// `kho` = thư mục trên kho đám mây mà `thu_muc` (bộ đệm) là bản tải về: mở lại đúng nguồn kho đó.
    pub fn mo_tu_gan_day(&mut self, m: &crate::giao_dien::gan_day::MucGanDay, _cfg: &CauHinhBocTach, _ctx: &egui::Context) {
        self.loai = m.loai.as_deref().and_then(|t| self.ds_loai.iter().position(|l| l.ten == t)).or_else(|| self.loai_mac_dinh());
        if self.loai.is_some() {
            self.tab = Tab::KetQua;
        }
        self.cho_mo = Some(chon_profile::MoNgoai { thu_muc: m.duong_dan.clone(), kho: m.kho.clone(), profile: m.profile.clone() });
        self.cho_noi_ghi = Some((m.excel.as_ref().map(std::path::PathBuf::from), m.link_sheet.clone()));
    }

    /// File Excel kết quả đã ghi / sẽ ghi tiếp (đã ghi trong phiên, hoặc file chọn / mở lại từ Gần đây).
    pub(crate) fn excel_da_ghi(&self) -> Option<std::path::PathBuf> {
        match &self.excel {
            Some(Ok(p)) => Some(p.clone()),
            _ => self.excel_chon.clone(),
        }
    }

    /// Google Sheet đã ghi (link, tab): Sheet đang đồng bộ có link, không thì Sheet chọn riêng (mở lại từ Gần đây).
    pub(crate) fn sheet_da_ghi(&self) -> Option<(String, String)> {
        if self.khong_sheet {
            return None;
        }
        self.sheet
            .iter()
            .find_map(|s| {
                let l = s.link.lock().ok()?.trim().to_string();
                (!l.is_empty()).then(|| (l, s.tab.clone()))
            })
            .or_else(|| self.sheet_dich.as_ref().map(|c| (c.link.clone(), c.tab.clone())))
    }

    /// Mở một thư mục từ ngoài (menu, kéo thả, Scan Canon): chạy bằng profile mặc định, thư mục đó là nguồn của lần này.
    pub fn chon_thu_muc(&mut self, thu_muc: String, _ctx: &egui::Context) {
        self.cho_mo = Some(chon_profile::MoNgoai { thu_muc, kho: None, profile: None });
    }

    /// Quét thư mục `thu_muc` (luồng nền) thành danh sách file; chuỗi rỗng = bỏ thư mục đang mở.
    pub(crate) fn quet_thu_muc(&mut self, thu_muc: String, ctx: &egui::Context) {
        self.thu_muc = thu_muc;
        self.files.clear();
        self.tt.clear();
        self.loi_quet = None;
        self.ds_nho = false;
        self.truong.dat_lai_file();
        if self.thu_muc.trim().is_empty() {
            self.quet = None;
            return;
        }
        let (gui, nhan) = mpsc::channel();
        let goc = PathBuf::from(self.thu_muc.trim());
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = gui.send(quet_pdf(&goc));
            ctx.request_repaint();
        });
        self.quet = Some(nhan);
    }

    /// Nguồn trên kho (bucket public: GCS, S3, RustFS / MinIO): liệt kê PDF dưới thư mục ở luồng nền, mỗi file là URL đọc thẳng — không tải về
    /// máy. Kết quả đọc vẫn lưu theo thư mục `thu_muc` (bộ đệm của nguồn) như khi đã đồng bộ.
    pub(crate) fn quet_url(&mut self, thu_muc: PathBuf, khach: crate::chung::luu_tru_s3::s3::KhachS3, bucket: String, goc: String, ctx: &egui::Context) {
        use crate::chuc_nang::boc_tach::core::nguon_s3;
        self.quet_thu_muc(String::new(), ctx);
        self.thu_muc = thu_muc.display().to_string();
        // Danh sách file nhớ từ lần mở trước: hiện bảng + kết quả đã bóc ngay, liệt kê lại trên kho ở nền rồi cập nhật
        // Chưa có danh sách nhớ (lần đầu mở): dựng tạm từ các file đã có kết quả trong `boc_tach.jsonl`
        if let Some(ds) = ds_file_nho(&thu_muc).or_else(|| ds_tu_ket_qua(&thu_muc, &goc, &bucket, khach.tien_to())) {
            self.files = ds;
            self.ds_nho = true;
            self.nap_ket_qua();
        }
        let (gui, nhan) = mpsc::channel();
        let ctx = ctx.clone();
        let dem = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        self.dem_quet = dem.clone();
        std::thread::spawn(move || {
            let tien_to = khach.tien_to().to_string();
            let kq = nguon_s3::liet_ke_pdf_dem(&khach, crate::chung::luu_tru_s3::s3::NGHI_THU_LAI, &dem)
                .map_err(|e| e.chu())
                .and_then(|ds| {
                    std::fs::create_dir_all(&thu_muc).map_err(|e| format!("Không tạo được thư mục kết quả {}: {e}", thu_muc.display()))?;
                    let files: Vec<FilePdf> = nguon_s3::tep_url(&ds, &goc, &bucket, &tien_to)
                        .into_iter()
                        .map(|t| FilePdf { ten: crate::chuc_nang::tach_van_ban::core::nhan::duong_dan_ghi(&thu_muc, &thu_muc.join(&t.tuong_doi)), duong_dan: PathBuf::from(t.url), so_trang: 0, id: Some(t.id) })
                        .collect();
                    crate::chuc_nang::boc_tach::core::theo_id::bo_sung(&thu_muc, &files.iter().map(|f| (f.ten.clone(), f.id)).collect::<Vec<_>>());
                    ghi_ds_file_nho(&thu_muc, &files);
                    Ok(files)
                });
            let _ = gui.send(kq);
            ctx.request_repaint();
        });
        self.quet = Some(nhan);
    }

    /// Đang làm việc với nguồn đọc thẳng qua URL (không có PDF trên máy để xem trước).
    pub(crate) fn nguon_url(&self) -> bool {
        self.files.first().is_some_and(|f| crate::chuc_nang::boc_tach::core::chay::la_url(&f.duong_dan).is_some())
    }

    fn nhan_nen(&mut self, ctx: &egui::Context) {
        if let Some(n) = &self.quet {
            match n.try_recv() {
                Ok(kq) => {
                    self.quet = None;
                    let nho = std::mem::take(&mut self.ds_nho);
                    // Liệt kê lại trên kho ra đúng danh sách đang hiện: giữ nguyên bảng, dòng đang xem, phần đang sửa
                    if nho && kq.as_ref().is_ok_and(|ds| *ds == self.files) {
                        self.ap_cho_tu_scan();
                        return;
                    }
                    let ten_xem = self.files.get(self.kq.i_xem).map(|f| f.ten.clone());
                    match kq {
                        Ok(ds) => {
                            // Nguồn trên kho đọc thẳng URL: tải sẵn vài file đầu để khung xem PDF mở ngay
                            let urls = ds.iter().take(xem_pdf::SO_TAI_TRUOC).filter_map(|f| crate::chuc_nang::boc_tach::core::chay::la_url(&f.duong_dan).map(str::to_string)).collect();
                            xem_pdf::tai_truoc(urls);
                            self.files = ds;
                        }
                        Err(e) => {
                            // Không liệt kê được trên kho: bỏ cả danh sách nhớ lần trước (file có thể đã đổi, đọc URL cũng không được)
                            if nho {
                                self.files.clear();
                            }
                            self.loi_quet = Some(e);
                        }
                    }
                    self.truong.dat_lai_file();
                    self.kq.i_xem = ten_xem.and_then(|t| self.files.iter().position(|f| f.ten == t)).unwrap_or(0);
                    self.nap_ket_qua();
                    self.ap_cho_tu_scan();
                }
                Err(TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(100)),
                Err(TryRecvError::Disconnected) => self.quet = None,
            }
        }
    }

    pub fn ve(&mut self, ui: &mut egui::Ui, cfg: &mut CauHinhBocTach, khoa: &BTreeMap<String, String>) -> bool {
        let ctx = ui.ctx().clone();
        // Thư mục mở từ ngoài (đang chạy thì bỏ: không đổi danh sách file giữa chừng)
        if let Some(m) = self.cho_mo.take().filter(|_| !self.dang_chay()) {
            self.mo_ngoai(m, cfg, &ctx);
            // Mở lại từ Gần đây: ghi tiếp đúng file Excel / Google Sheet của lần trước
            if let Some((excel, sheet)) = self.cho_noi_ghi.take() {
                if let Some(f) = excel {
                    self.excel_chon = Some(f);
                }
                if let Some((link, tab)) = sheet {
                    self.sheet_dich = Some(ket_qua::SheetChon { ten: String::new(), link, tab });
                }
            }
        }
        if !std::mem::replace(&mut self.da_mac_dinh, true) {
            self.tu_chon_profile(cfg, &ctx);
        }
        self.chon_trang = if self.nguon_url() { String::new() } else { self.nang_cao_nguon(cfg).trang };
        self.nhan_nen(&ctx);
        self.nhan_dong_bo(&ctx);
        self.tien_nap(cfg, &ctx);
        self.tu_nap_lai(cfg, &ctx);
        self.theo_doi_profile(cfg, &ctx);
        self.nhan_ket_noi(&ctx);
        self.mo_hinh_ok = self.co_mo_hinh(cfg, khoa);
        self.nhan_len_bucket(&ctx, cfg);
        self.nhan_chay(&ctx, cfg);
        self.nhan_lo(&ctx, cfg, khoa);
        self.nhan_doc_lai(&ctx, cfg, khoa);
        self.nop_sheet();
        // Đồng bộ tay (bảng Kết quả bóc): Đẩy lên / Kéo về
        if std::mem::take(&mut self.kq.yc_day) {
            self.so_sanh_sheet(ket_qua::HuongDongBo::Day, cfg, &ctx);
        }
        if std::mem::take(&mut self.kq.yc_keo) {
            self.so_sanh_sheet(ket_qua::HuongDongBo::Keo, cfg, &ctx);
        }
        self.nhan_doc_sheet();
        self.kiem_sheet_con(cfg, &ctx);
        if let Some(x) = &self.kq.xac_nhan {
            match ket_qua::ve_xac_nhan_dong_bo(&ctx, x) {
                Some(true) => {
                    let x = self.kq.xac_nhan.take().unwrap();
                    match x.huong {
                        ket_qua::HuongDongBo::Day => self.day_len(cfg, khoa, &ctx),
                        ket_qua::HuongDongBo::Keo => self.keo_ve(&x.bang, cfg),
                    }
                }
                Some(false) => self.kq.xac_nhan = None,
                None => {}
            }
        }
        let mut cfg_doi = false;
        self.kq.co_chu = cfg.co_chu_kq;
        let bk = crate::giao_dien::bang_kieu::bang(&ctx);
        // Hai kiểu giao diện dùng chung một bố cục (đủ chế độ Mặc định 1-1 lẫn profile), chỉ khác màu / phông theo bảng kiểu;
        // vào thẳng màn làm việc, "Gần đây" nằm ở cột trái khi chưa có nguồn
        let khung = egui::Frame::new().fill(bk.nen).inner_margin(Margin::same(bk.khe as i8));
        egui::CentralPanel::default().frame(khung).show(ui, |ui| cfg_doi = self.ve_lam_viec_rh(ui, cfg, khoa));
        // Đang nạp nguồn: chờ nạp xong mới chạy (danh sách file chỉ có nghĩa sau khi nạp)
        if !self.dang_nap() {
            if let Some(ds) = self.yeu_cau_chay.take() {
                self.bat_dau(ds, cfg, khoa, &ctx);
            }
        }
        self.cac_hop(&ctx, cfg);
        // A- / A+ ở khối Kết quả: nhớ cỡ chữ cho lần mở sau
        if self.kq.co_chu != cfg.co_chu_kq {
            cfg.co_chu_kq = self.kq.co_chu;
            cfg_doi = true;
        }
        cfg_doi |= self.xu_ly_noi_ket_qua(cfg);
        cfg_doi |= self.ve_hop_chon_sheet(&ctx, cfg);
        cfg_doi |= self.ve_hop_kho(&ctx, cfg);
        self.ve_ghi_chu(&ctx);
        if let Some(h) = &mut self.hop_license {
            use crate::giao_dien::hop_license::KetQuaHop;
            match h.ve(&ctx, &self.license) {
                KetQuaHop::Mo => {}
                KetQuaHop::Dong => {
                    self.hop_license = None;
                    self.cho_chay = None;
                    self.ke_hoach = Default::default();
                }
                KetQuaHop::DuocChay => {
                    self.hop_license = None;
                    if let Some(ds) = self.cho_chay.take() {
                        self.bat_dau(ds, cfg, khoa, &ctx);
                    }
                }
            }
        }
        cfg_doi
    }

    /// Màn đầu: chưa có nguồn, thư mục, danh sách file, lượt nạp hay lượt chạy nào.
    pub(crate) fn man_dau(&self) -> bool {
        self.thu_muc.trim().is_empty() && self.files.is_empty() && self.quet.is_none() && !self.dang_chay() && self.nap.is_none() && self.nguon_lam.iter().all(|n| n.files.is_empty())
    }

    #[cfg(test)]
    pub(crate) fn dang_quet(&self) -> bool {
        self.quet.is_some()
    }

    /// Mở thư mục (kéo thả, dán, chọn); `false` nếu không phải thư mục.
    pub(crate) fn mo_duong_dan(&mut self, p: PathBuf, ctx: &egui::Context) -> bool {
        if !p.is_dir() {
            return false;
        }
        self.chon_thu_muc(p.display().to_string(), ctx);
        true
    }

    /// Cột trái của màn chưa có nguồn: danh sách "Gần đây" (mở lại nguồn đã làm) và dải đáy thu gọn; thu gọn thì ẩn danh sách.
    fn cot_trai_gan_day(&mut self, ui: &mut egui::Ui) {
        let mut gon = !self.mo_trai_gt;
        let rong = if gon { crate::giao_dien::cot_trai::RONG_GON } else { 300.0 };
        egui::Panel::left(if gon { "bt_trai_gt_gon" } else { "bt_trai_gt" }).exact_size(rong).resizable(false).frame(egui::Frame::new().fill(Color32::WHITE)).show(ui, |ui| {
            crate::giao_dien::cot_trai::day_chi_thu_gon(ui, "bt_day_gt", &mut gon);
            if !gon {
                crate::giao_dien::lich_su_mo::ve_cot_trai(ui, crate::giao_dien::gan_day::ChucNang::BocTach);
            }
        });
        self.mo_trai_gt = !gon;
        let r = ui.available_rect_before_wrap();
        ui.painter().vline(r.left() - 0.5, r.y_range(), Stroke::new(1.0, VIEN_NHAT));
    }

    /// Màn giới thiệu khi chưa chọn đủ: cột trái "Gần đây", 3 bước (bước xong có dấu ✓).
    pub(super) fn gioi_thieu(&mut self, ui: &mut egui::Ui) {
        self.cot_trai_gan_day(ui);
        egui::CentralPanel::default().frame(egui::Frame::new().fill(Color32::WHITE)).show(ui, |ui| {
            match crate::giao_dien::gioi_thieu::ve_trang_thai(ui, &crate::giao_dien::gioi_thieu::BOC_TACH, None, self.du_buoc()) {
                // Nguồn và mô hình do profile quy định: sửa ở Cấu hình
                Some(crate::giao_dien::gioi_thieu::Bam::Chon) | Some(crate::giao_dien::gioi_thieu::Bam::MoHinh) => self.mo_cau_hinh = true,
                Some(crate::giao_dien::gioi_thieu::Bam::LoaiTaiLieu) | Some(crate::giao_dien::gioi_thieu::Bam::TruongDuLieu) => self.mo_o = Some("bt_loai"),
                _ => {}
            }
        });
    }

    fn nhan_co_dinh(ui: &mut egui::Ui, chu: &str) -> egui::Response {
        ui.allocate_ui_with_layout(egui::vec2(rong_nhan(), chu_de::khung(26.0)), Layout::left_to_right(Align::Center), |ui| {
            ui.set_min_width(rong_nhan());
            ui.label(chu)
        })
        .inner
    }

    /// Màn khi profile chưa có thư mục làm việc nào dùng được: nói rõ lý do và nút mở Cấu hình để sửa profile.
    pub(super) fn ve_thieu_nguon(&mut self, ui: &mut egui::Ui, thieu: &str) {
        self.cot_trai_gan_day(ui);
        ui.vertical_centered(|ui| {
            ui.add_space(chu_de::khung(80.0));
            let chu = if thieu == "Profile chưa có thư mục" { "Profile chưa có thư mục — Sửa profile".to_string() } else { thieu.to_string() };
            ui.label(RichText::new(chu).size(chu_de::co(14.0)).color(CHU_PHU));
            ui.add_space(10.0);
            if ui.add(nut("Sửa profile")).on_hover_text("Mở Cấu hình › Bóc tách để sửa nguồn, mô hình và nơi ghi của profile").clicked() {
                self.mo_cau_hinh = true;
            }
        });
    }

    /// 2 dòng đầu vào: Profile · Kiểm tra · Loại tài liệu / Nguồn · Nạp lại · Ghi ra (chỉ xem). Trả `true` khi Cấu hình đổi
    /// (nhớ profile vừa chọn).
    fn hai_dong_dau_vao(&mut self, ui: &mut egui::Ui, cfg: &mut CauHinhBocTach, khoa: &BTreeMap<String, String>) -> bool {
        let khe = ui.spacing().item_spacing.x;
        let mut cfg_doi = false;
        let rong_giua = |ui: &egui::Ui| ui.available_width() - crate::giao_dien::widget::RONG_NUT - rong_khoi_phai() - 3.0 * khe - 13.0;
        let kieu = chon_profile::KieuO { font: None, xanh: XANH_LA, do_: DO, mo: CHU_MO };
        ui.horizontal(|ui| {
            Self::nhan_co_dinh(ui, "Profile:");
            let w = rong_giua(ui);
            let mut chon_pf = None;
            ui.scope(|ui| {
                kieu_o_chon(ui, Color32::WHITE, VIEN);
                chon_pf = self.o_profile(ui, cfg, w, &kieu);
            });
            let dang = self.dang_thu_ket_noi();
            if ui.add_enabled(self.profile.is_some() && !dang, nut(if dang { "Đang thử…" } else { "Kiểm tra" })).on_hover_text("Kiểm tra kết nối tới mọi mô hình đang bật của profile").on_disabled_hover_text("Chưa có profile").clicked() {
                self.kiem_tra_ket_noi(ui.ctx(), cfg, khoa);
            }
            if let Some(ma) = chon_pf {
                cfg_doi |= self.chon_profile(&ma, cfg, ui.ctx());
            }
            ui.add_space(10.0);
            ui.allocate_ui_with_layout(egui::vec2(rong_khoi_phai(), chu_de::khung(26.0)), Layout::left_to_right(Align::Center), |ui| {
                let mut chon = None;
                // Cột nhãn chung 2 dòng khối phải: "Metadata" / "Ghi ra" thẳng mép trái
                nhan_khoi_phai(ui, "Metadata").on_hover_text("Loại tài liệu: mỗi loại có bộ trường, mô tả, chuẩn hoá và trang đọc riêng");
                ui.scope(|ui| {
                    kieu_o_chon(ui, Color32::WHITE, VIEN);
                    let hien = self.loai_chon().map_or_else(|| RichText::new("— Chọn loại tài liệu —"), |l| RichText::new(&l.ten));
                    let ph = egui::ComboBox::from_id_salt("bt_loai").icon(mui_ten_chon).truncate().width(ui.available_width() - 2.0).selected_text(hien).show_ui(ui, |ui| {
                        for (i, l) in self.ds_loai.iter().enumerate() {
                            if ui.selectable_label(self.loai == Some(i), &l.ten).clicked() {
                                chon = Some(i);
                            }
                        }
                    });
                    ph.response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, "Loại tài liệu"));
                    if self.mo_o == Some("bt_loai") {
                        self.mo_o = None;
                        egui::Popup::open_id(ui.ctx(), ph.response.id.with("popup"));
                    }
                });
                if let Some(i) = chon {
                    self.loai = Some(i);
                    self.truong.chon = 0;
                    self.truong.bo_ket_qua_thu();
                    self.nap_ket_qua();
                }
            });
        });
        ui.add_space(8.0 - ui.spacing().item_spacing.y);
        ui.horizontal(|ui| {
            Self::nhan_co_dinh(ui, "Nguồn:");
            let w = rong_giua(ui);
            let mut chon = None;
            ui.scope(|ui| {
                kieu_o_chon(ui, Color32::WHITE, VIEN);
                chon = self.o_nguon(ui, w, &kieu);
            });
            if let Some(j) = chon {
                self.chuyen_nguon(j);
            }
            ui.add_space(10.0);
            ui.allocate_ui_with_layout(egui::vec2(rong_khoi_phai(), chu_de::khung(26.0)), Layout::left_to_right(Align::Center), |ui| {
                nhan_khoi_phai(ui, "Ghi ra");
                let n_sheet = self.profile_hien_tai(cfg).map_or(0, |p| p.sheet.iter().filter(|s| s.bat).count());
                let mut excel = true;
                ui.add_enabled_ui(false, |ui| crate::giao_dien::khung_hop::o_tick(ui, &mut excel, "Excel")).response.on_disabled_hover_text(self.tom_tat_ghi_ra(cfg));
                ui.add_space(14.0);
                let mut co_sheet = n_sheet > 0;
                let chu = if n_sheet > 1 { format!("Google Sheet ({n_sheet})") } else { "Google Sheet".to_string() };
                ui.add_enabled_ui(false, |ui| crate::giao_dien::khung_hop::o_tick(ui, &mut co_sheet, &chu)).response.on_disabled_hover_text("Đổi nơi ghi ở Cấu hình › Bóc tách (Sửa profile)");
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let link = self.link_sheet(cfg);
                    let co_link = !link.is_empty();
                    let l = ui.add_enabled(co_link, egui::Label::new(RichText::new("Mở Sheet").color(CHU)).sense(Sense::click()));
                    if co_link && l.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if l.on_disabled_hover_text("Profile chưa ghi ra Google Sheet nào có link").clicked() {
                        ui.ctx().open_url(egui::OpenUrl::new_tab(link));
                    }
                });
            });
        });
        cfg_doi
    }

    /// Hàng tab: 2 tab rộng cố định 170 px, gạch chọn 1 px; nút thu gọn khối đầu vào ở góc phải.
    fn thanh_tab(&mut self, ui: &mut egui::Ui) {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), cao_tab()), Sense::hover());
        ui.painter().rect_filled(rect, 0.0, NEN_TIEU_DE);
        ui.painter().hline(rect.x_range(), rect.bottom() - 0.5, Stroke::new(1.0, VIEN_NHAT));
        let san = self.san_sang();
        let so_truong = self.loai_chon().map_or(0, |l| l.truong.len());
        let ds = [(Tab::Truong, if san { format!("Trường dữ liệu ({so_truong})") } else { "Trường dữ liệu".into() }), (Tab::KetQua, if san { format!("Kết quả bóc ({})", so_nguyen(self.files.len())) } else { "Kết quả bóc".into() })];
        for (i, (tab, chu)) in ds.iter().enumerate() {
            let chon = san && self.tab == *tab;
            let r = Rect::from_min_size(egui::pos2(rect.left() + i as f32 * rong_tab(), rect.top()), egui::vec2(rong_tab(), cao_tab()));
            let ph = ui.interact(r, ui.scope_id().with(("bt_tab", i)), if san { Sense::click() } else { Sense::hover() });
            ph.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, san, chon, chu));
            if chon {
                ui.painter().rect_filled(r, 0.0, crate::giao_dien::chu_de::NEN_TAB_CHON);
                ui.painter().hline(r.x_range(), r.bottom() - 1.0, Stroke::new(1.0, VIEN_TAB_CHON));
            } else if san && ph.hovered() {
                ui.painter().rect_filled(r, 0.0, crate::giao_dien::chu_de::NUT_HOVER);
            }
            let font = egui::FontId::proportional(chu_de::co(13.0));
            ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, chu, font, CHU);
            if ph.clicked() {
                self.tab = *tab;
            }
        }
        // Cảnh báo đầu khung: file lỗi / thiếu trường bắt buộc — bấm lọc file lỗi
        if let Some(cb) = self.canh_bao().filter(|_| san) {
            let x_trai = rect.left() + 2.0 * rong_tab() + 20.0;
            let mut job = egui::text::LayoutJob::single_section(cb.clone(), egui::TextFormat { font_id: egui::FontId::proportional(chu_de::co(12.0)), color: CAM, ..Default::default() });
            job.wrap = egui::text::TextWrapping::truncate_at_width((rect.right() - 44.0 - x_trai).max(20.0));
            let g = ui.fonts_mut(|f| f.layout_job(job));
            let r = Rect::from_min_size(egui::pos2(rect.right() - 40.0 - g.size().x, rect.center().y - g.size().y / 2.0), g.size());
            ui.painter().galley(r.min, g, CAM);
            let ph = ui.interact(r, ui.scope_id().with("bt_canh_bao"), Sense::click()).on_hover_text(&cb);
            if ph.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() && cb.contains("lỗi") {
                self.tab = Tab::KetQua;
                self.kq.loc = "lỗi".into();
            }
        }
        // Thu gọn / mở khối đầu vào
        let o = Rect::from_center_size(egui::pos2(rect.right() - 18.0, rect.center().y), egui::vec2(24.0, 24.0));
        let ph = ui.interact(o, ui.scope_id().with("bt_gon"), Sense::click());
        let ten = if self.gon { "Hiện khối đầu vào" } else { "Thu gọn khối đầu vào" };
        ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, ten));
        if ph.hovered() {
            ui.painter().rect_filled(o, 3.0, crate::giao_dien::chu_de::NUT_HOVER);
        }
        bt::ve(ui.painter(), o.shrink(5.0), if self.gon { BieuTuong::HienDong } else { BieuTuong::AnDong }, CHU);
        if ph.on_hover_text(ten).clicked() {
            self.gon = !self.gon;
        }
    }

    /// Nội dung dòng đáy: File PDF · Trang sẽ đọc · Ước tính (song song), hoặc trạng thái chạy / lỗi quét; kiểu chữ theo `c`.
    fn job_dong_day(&self, cfg: &CauHinhBocTach, c: &kieu_red_hat::ChuDay) -> egui::text::LayoutJob {
        let mut job = egui::text::LayoutJob::default();
        if self.dong_chu_dong_bo(&mut job, c) {
            return job;
        }
        if self.dong_trang_thai(&mut job, c) {
        } else if self.quet.is_some() {
            let n = self.dem_quet.load(std::sync::atomic::Ordering::Relaxed);
            if self.ds_nho {
                job.append("Đang hiện ", 0.0, c.thuong.clone());
                job.append(&so_nguyen(self.files.len()), 0.0, c.dam.clone());
                job.append(" file đã lưu · đang cập nhật danh sách PDF trên kho: ", 0.0, c.thuong.clone());
            } else {
                job.append("Đang tìm file PDF: ", 0.0, c.thuong.clone());
            }
            job.append(&so_nguyen(n), 0.0, c.dam.clone());
            job.append(" file…", 0.0, c.thuong.clone());
        } else if let Some(e) = &self.loi_quet {
            job.append(e, 0.0, c.loi.clone());
        } else if !self.files.is_empty() {
            job.append("File PDF: ", 0.0, c.thuong.clone());
            job.append(&so_nguyen(self.files.len()), 0.0, c.dam.clone());
            if self.loai.is_some() && self.nguon_url() {
                job.append(" · Đọc thẳng từ kho (mỗi file 1 yêu cầu, không tải về máy)", 0.0, c.thuong.clone());
            } else if self.loai.is_some() {
                let trang = self.so_trang_doc();
                job.append(" · Trang sẽ đọc: ", 0.0, c.thuong.clone());
                job.append(&so_nguyen(trang), 0.0, c.dam.clone());
                if self.lo_bat(cfg) {
                    job.append(" · Gửi theo lô: kết quả về trong vài phút tới 24 giờ", 0.0, c.thuong.clone());
                } else if let Some(p) = self.profile_hien_tai(cfg) {
                    let ss = p.mo_hinh.iter().filter(|m| m.bat).map(|m| m.gioi_han.song_song_chay()).sum::<usize>().max(1);
                    let giay = trang as f32 * self.truong.giay_moi_trang().unwrap_or(GIAY_MOI_TRANG) / ss as f32;
                    job.append(&format!(" · Ước tính ~{}", crate::giao_dien::dinh_dang::gio_phut_giay(Duration::from_secs_f32(giay))), 0.0, c.thuong.clone());
                    job.append(&format!(" ({ss} yêu cầu song song)"), 0.0, c.mo.clone());
                }
            }
        } else if !self.thu_muc.trim().is_empty() {
            job.append("Không có file PDF trong thư mục này", 0.0, c.thuong.clone());
        }
        self.them_tinh_trang_kho(&mut job, c);
        job
    }

    /// Nút chạy chính theo trạng thái: (loại nút, nhãn, gợi ý, bật được, danh sách file đang hiện theo ô lọc).
    fn nut_chay_hien_tai(&self, cfg: &CauHinhBocTach) -> (ket_qua::NutChay, String, String, bool, Vec<usize>) {
        let san_sang = self.san_sang();
        let hien = if san_sang { self.hien() } else { vec![] };
        let nut = ket_qua::nut_chay(&self.tt, self.kq.loc.trim().is_empty(), hien.len());
        let (chu, goi_y) = match nut {
            _ if !san_sang => ("Bắt đầu".to_string(), "Cần có nguồn có file PDF, profile có mô hình đọc dùng được và loại tài liệu".to_string()),
            ket_qua::NutChay::BatDau => ("Bắt đầu".into(), if self.nhieu_nguon() { "Đọc mọi file PDF của mọi nguồn trong profile".into() } else { "Đọc mọi file PDF trong thư mục".into() }),
            ket_qua::NutChay::TiepTuc(_) | ket_qua::NutChay::ChayLaiTatCa => ("Chạy…".into(), "So trạng thái OK (Google Sheet → Excel → kết quả trên máy) với thư mục, rồi chọn chạy file chưa OK và file mới, hoặc chạy lại toàn bộ".into()),
            ket_qua::NutChay::ChayLaiLoc(k) => (format!("Chạy lại ({k})"), format!("Đọc lại {k} file đang hiện theo bộ lọc")),
        };
        // Gọi theo lô: nút gửi lô thay vì đọc ngay
        let (chu, goi_y) = if san_sang && self.lo_bat(cfg) {
            let chu = match nut {
                ket_qua::NutChay::ChayLaiLoc(k) => format!("Gửi lô ({k})"),
                ket_qua::NutChay::BatDau => "Gửi lô".into(),
                _ => "Gửi lô…".into(),
            };
            (chu, format!("{goi_y} — gửi theo lô Vertex: rẻ ~50%, kết quả về trong vài phút tới 24 giờ, app tự nhận khi xong (đổi ở profile)"))
        } else {
            (chu, goi_y)
        };
        let bat = san_sang && !hien.is_empty() && self.kq.doc_lai.is_none();
        (nut, chu, goi_y, bat, hien)
    }

    /// Điều kèm theo lần chạy sắp tới: profile nhiều nguồn thì các nguồn còn lại cũng chạy (cùng cách chọn file như nút);
    /// "chạy lại theo bộ lọc" chỉ áp cho nguồn đang xem.
    pub(crate) fn dat_ke_hoach(&mut self, nut: ket_qua::NutChay) {
        let nguon_khac = match nut {
            _ if !self.nhieu_nguon() => None,
            ket_qua::NutChay::BatDau | ket_qua::NutChay::TiepTuc(_) => Some(ket_qua::DsChay::ChuaDoc),
            ket_qua::NutChay::ChayLaiTatCa => Some(ket_qua::DsChay::TatCa),
            ket_qua::NutChay::ChayLaiLoc(_) => None,
        };
        self.ke_hoach = ket_qua::KeHoach { nguon_khac, chay_lai_loi: false, pro: false };
    }

    /// Bấm nút chạy chính: chạy cả thư mục (Bắt đầu / Tiếp tục / Chạy lại tất cả) → hộp so trạng thái OK để chọn
    /// "chưa OK và file mới" hay "toàn bộ"; chạy lại theo bộ lọc: `xac_nhan` (mẫu Red Hat) hỏi trước, Cổ điển chạy ngay.
    fn bam_nut_chay(&mut self, nut: ket_qua::NutChay, hien: Vec<usize>, xac_nhan: bool) {
        match nut {
            ket_qua::NutChay::BatDau | ket_qua::NutChay::TiepTuc(_) | ket_qua::NutChay::ChayLaiTatCa => self.hop = Some(Hop::ChonChay(false)),
            _ => {
                let ds = if let ket_qua::NutChay::TiepTuc(_) = nut { ket_qua::chi_so_chua_doc(&self.tt) } else { hien };
                if xac_nhan {
                    self.hop = Some(Hop::XacNhanChay(ds, nut));
                } else {
                    self.dat_ke_hoach(nut);
                    self.yeu_cau_chay = Some(ds);
                }
            }
        }
    }

    /// Dòng đáy: File PDF · Trang sẽ đọc · Ước tính (song song) + nút Bắt đầu.
    fn dong_day(&mut self, ui: &mut egui::Ui, cfg: &CauHinhBocTach) {
        ui.horizontal(|ui| {
            let kieu = kieu_red_hat::ChuDay {
                thuong: crate::giao_dien::widget::chu_dong(CHU_PHU, false),
                dam: crate::giao_dien::widget::chu_dong(CHU, true),
                mo: crate::giao_dien::widget::chu_dong(CHU_MO, false),
                loi: crate::giao_dien::widget::chu_dong(DO, false),
            };
            let job = self.job_dong_day(cfg, &kieu);
            let chips = self.chip_day();
            if !job.text.is_empty() {
                let (r, _) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), Sense::hover());
                bt::ve(ui.painter(), r, BieuTuong::ThongTin, CHU_PHU);
                ui.label(job);
            }
            if chip_trang_thai::ve_ca(ui, &chips, (ui.available_width() - 320.0).max(160.0)) {
                self.kq.tin_dong_bo = None;
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if let Some(c) = &self.chay {
                    let dung = c.dung.load(std::sync::atomic::Ordering::Relaxed);
                    if ui.add_enabled(!dung, nut_mau(if dung { "Đang dừng…" } else { "Dừng" }, DO).min_size(egui::vec2(chu_de::khung(130.0), chu_de::khung(28.0)))).on_hover_text("Dừng sau file đang đọc").clicked() {
                        c.dung();
                    }
                    if !dung {
                        ui.add_space(8.0);
                        if let Some(n) = c.nhip.first() {
                            ket_qua::nut_nhip(ui, n);
                        }
                    }
                    return;
                }
                if self.nut_lo(ui, cfg) {
                    return;
                }
                let (nut, chu, goi_y, bat, hien) = self.nut_chay_hien_tai(cfg);
                if ui.add_enabled(bat, nut_mau(&chu, if bat { XANH_LA } else { NUT_TAT }).min_size(egui::vec2(chu_de::khung(130.0), chu_de::khung(28.0)))).on_hover_text(&goi_y).on_disabled_hover_text(&goi_y).clicked() {
                    self.bam_nut_chay(nut, hien, false);
                }
                // Xem lại kết quả khi chưa tắt app: ưu tiên Google Sheet, không có thì mở file Excel
                if let Some(noi) = self.noi_xem_ket_qua(cfg) {
                    let goi_y = match &noi {
                        chon_profile::NoiXem::Sheet(_) => "Mở Google Sheet kết quả trên trình duyệt".to_string(),
                        chon_profile::NoiXem::Excel(p) => format!("Mở file Excel kết quả: {}", p.display()),
                    };
                    if ui.add(egui::Button::new("Xem kết quả").min_size(egui::vec2(chu_de::khung(0.0), chu_de::khung(28.0)))).on_hover_text(goi_y).clicked() {
                        Self::mo_noi_xem(ui.ctx(), &noi);
                    }
                }
            });
        });
    }

    fn cac_hop(&mut self, ctx: &egui::Context, cfg: &CauHinhBocTach) {
        let link_sheet = self.link_sheet(cfg);
        if let Some(t) = &self.tong_ket {
            match ket_qua::ve_tong_ket_theo_giao_dien(ctx, t, &link_sheet) {
                Some(ket_qua::ViecTongKet::XemLoi) => {
                    self.tong_ket = None;
                    self.tab = Tab::KetQua;
                    self.kq.loc = "lỗi".into();
                }
                Some(ket_qua::ViecTongKet::ChayLaiLoi) => {
                    self.tong_ket = None;
                    self.tab = Tab::KetQua;
                    // Đọc lại đúng các file lỗi (mọi nguồn của profile); không trừ thêm lượt, ghi vào cùng file Excel;
                    // kết quả tốt cũ của file nào cũng không bị mất nếu lại lỗi
                    self.ke_hoach = ket_qua::KeHoach { nguon_khac: self.nhieu_nguon().then_some(ket_qua::DsChay::Loi), chay_lai_loi: true, pro: false };
                    self.yeu_cau_chay = Some(ket_qua::chi_so_loi(&self.tt));
                }
                Some(ket_qua::ViecTongKet::Dong) => self.tong_ket = None,
                None => {}
            }
        }
        self.hop_dang_chay_rh(ctx);
        // Đang chạy: không áp thay đổi loại tài liệu (đóng popup nếu đang mở)
        if self.dang_chay() && matches!(self.hop, Some(Hop::Sua(_) | Hop::XacNhanXoa(_) | Hop::LuuMoi(..) | Hop::XacNhanChayLai | Hop::XacNhanChay(..) | Hop::ChonChay(_))) {
            self.hop = None;
        }
        let la_red_hat = crate::giao_dien::bang_kieu::bang(ctx).la_red_hat;
        let thong_tin = (self.mo_hinh_va_ghi_ra(cfg), self.thu_muc.clone());
        let Some(hop) = &mut self.hop else { return };
        let mut dong = false;
        let mut sau: Option<Hop> = None;
        match hop {
            Hop::CauLenh(da_chep) => {
                if let Some(l) = self.loai.and_then(|i| self.ds_loai.get(i)) {
                    let so = self.truong.file_xem(&self.files).map_or(1, |f| f.so_trang);
                    dong = hop_loai::ve_cau_lenh(ctx, l, so, da_chep);
                } else {
                    dong = true;
                }
            }
            Hop::Sua(b) => match hop_loai::ve_sua(ctx, b) {
                hop_loai::HanhDong::Mo => {}
                hop_loai::HanhDong::Huy => dong = true,
                hop_loai::HanhDong::Luu => {
                    if b.tao_moi.is_some() {
                        self.ds_loai.push(b.ket_qua());
                        self.loai = Some(self.ds_loai.len() - 1);
                        self.truong.chon = 0;
                        self.tab = Tab::Truong;
                    } else {
                        self.ds_loai[b.chi_so] = b.ket_qua();
                    }
                    let _ = loai_tai_lieu::ghi(&loai_tai_lieu::file_mac_dinh(), &self.ds_loai);
                    self.truong.bo_ket_qua_thu();
                    self.nap_ket_qua();
                    dong = true;
                }
                hop_loai::HanhDong::Xoa => sau = Some(Hop::XacNhanXoa(b.clone())),
                hop_loai::HanhDong::LuuMoi => sau = Some(Hop::LuuMoi(b.clone(), format!("{} (bản sao)", b.loai.ten.trim()))),
            },
            Hop::XacNhanXoa(b) => match hop_loai::ve_xn_xoa(ctx, &self.ds_loai[b.chi_so].ten, self.ds_loai[b.chi_so].truong.len()) {
                Some(true) => {
                    self.ds_loai.remove(b.chi_so);
                    if self.ds_loai.is_empty() {
                        self.ds_loai = loai_tai_lieu::co_san();
                    }
                    let _ = loai_tai_lieu::ghi(&loai_tai_lieu::file_mac_dinh(), &self.ds_loai);
                    self.loai = self.loai_mac_dinh();
                    self.truong.bo_ket_qua_thu();
                    dong = true;
                }
                Some(false) => sau = Some(Hop::Sua(b.clone())),
                None => {}
            },
            Hop::ChonChay(da_doc) => {
                // Mở hộp: đọc lại trạng thái lúc này (người duyệt có thể vừa sửa Sheet)
                if !std::mem::replace(da_doc, true) {
                    self.doc_lai_sheet_tt(cfg, ctx);
                }
                let lo = self.lo_bat(cfg);
                match self.ve_chon_chay(ctx, lo) {
                    Some(ket_qua::ChonChay::ChuaOk(ok)) => {
                        let chon = ket_qua::ChonSheet::ChuaOkHoacMoi;
                        self.yeu_cau_chay = Some(self.chi_so_theo_sheet(&ok, chon));
                        self.ke_hoach = ket_qua::KeHoach { nguon_khac: self.nhieu_nguon().then(|| ket_qua::DsChay::TheoSheet { ok, chon }), chay_lai_loi: false, pro: false };
                        dong = true;
                    }
                    Some(ket_qua::ChonChay::ToanBo) => sau = Some(Hop::XacNhanChayLai),
                    Some(ket_qua::ChonChay::DocLai) => self.doc_lai_sheet_tt(cfg, ctx),
                    Some(ket_qua::ChonChay::Huy) => dong = true,
                    None => {}
                }
            }
            Hop::XacNhanChayLai => {
                let tong = self.files.len();
                let da_co = (0..tong).filter(|&i| !matches!(self.tt.get(i), Some(ket_qua::TrangThai::Cho) | None)).count();
                let tra_loi = if la_red_hat { ket_qua::hop_xac_nhan_chay(ctx, &ket_qua::ThongTinChay { thu_muc: &thong_tin.1, files: &self.files, loai: self.loai.and_then(|i| self.ds_loai.get(i)), trang: &self.chon_trang, mo_hinh: thong_tin.0 .0.clone(), ghi_ra: thong_tin.0 .1.clone() }, &(0..tong).collect::<Vec<_>>(), ket_qua::NutChay::ChayLaiTatCa, da_co) } else { hop_loai::ve_xn_chay_lai(ctx, tong, da_co) };
                match tra_loi {
                    Some(true) => {
                        self.ke_hoach = ket_qua::KeHoach { nguon_khac: self.nhieu_nguon().then_some(ket_qua::DsChay::TatCa), chay_lai_loi: false, pro: false };
                        self.yeu_cau_chay = Some((0..tong).collect());
                        dong = true;
                    }
                    Some(false) => dong = true,
                    None => {}
                }
            }
            Hop::XacNhanChay(ds, nut) => match ket_qua::hop_xac_nhan_chay(ctx, &ket_qua::ThongTinChay { thu_muc: &thong_tin.1, files: &self.files, loai: self.loai.and_then(|i| self.ds_loai.get(i)), trang: &self.chon_trang, mo_hinh: thong_tin.0 .0.clone(), ghi_ra: thong_tin.0 .1.clone() }, ds, *nut, 0) {
                Some(true) => {
                    let nut = *nut;
                    self.yeu_cau_chay = Some(std::mem::take(ds));
                    self.dat_ke_hoach(nut);
                    dong = true;
                }
                Some(false) => dong = true,
                None => {}
            },
            Hop::LuuMoi(b, ten) => {
                let da_co: Vec<String> = self.ds_loai.iter().map(|l| l.ten.clone()).collect();
                match hop_loai::ve_luu_moi(ctx, ten, &self.ds_loai[b.chi_so].ten, &da_co) {
                    Some(true) => {
                        let mut moi = b.ket_qua();
                        moi.ten = ten.trim().to_string();
                        self.ds_loai.push(moi);
                        let _ = loai_tai_lieu::ghi(&loai_tai_lieu::file_mac_dinh(), &self.ds_loai);
                        self.loai = Some(self.ds_loai.len() - 1);
                        self.truong.bo_ket_qua_thu();
                        self.nap_ket_qua();
                        dong = true;
                    }
                    Some(false) => sau = Some(Hop::Sua(b.clone())),
                    None => {}
                }
            }
        }
        if let Some(h) = sau {
            self.hop = Some(h);
        } else if dong {
            self.hop = None;
        }
    }
}

/// Bề rộng cột nhãn khối phải 2 dòng đầu vào.
fn rong_nhan_phai() -> f32 { chu_de::khung(76.0) }

/// Nhãn xám cột trái khối phải ("Loại tài liệu" / "Ghi ra"), rộng cố định để 2 dòng thẳng cột.
fn nhan_khoi_phai(ui: &mut egui::Ui, chu: &str) -> egui::Response {
    ui.allocate_ui_with_layout(egui::vec2(rong_nhan_phai(), chu_de::khung(26.0)), Layout::left_to_right(Align::Center), |ui| {
        ui.set_min_width(rong_nhan_phai());
        ui.label(RichText::new(chu).color(CHU_PHU))
    })
    .inner
}

/// Mọi file .pdf trong `goc` (gồm thư mục con), xếp theo đường dẫn; đếm số trang từng file.
fn quet_pdf(goc: &Path) -> Result<Vec<FilePdf>, String> {
    if !goc.is_dir() {
        return Err(format!("Không mở được thư mục {}", goc.display()));
    }
    let mut ds: Vec<PathBuf> = jwalk::WalkDir::new(goc)
        .skip_hidden(true)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_file() && e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("pdf")))
        .map(|e| e.path())
        .collect();
    ds.sort();
    let ids = crate::chung::kho::ids_cua(&ds);
    let files: Vec<FilePdf> = ds
        .into_iter()
        .zip(ids)
        .map(|(p, id)| {
            let so_trang = mupdf::Document::open(p.to_string_lossy().as_ref()).and_then(|d| d.page_count()).map_or(0, |n| n.max(0) as usize);
            // Khoá file dùng chung với Tách: tương đối, `/`, NFC — giống nhau trên Mac và Windows
            let ten = crate::chuc_nang::tach_van_ban::core::nhan::duong_dan_ghi(goc, &p);
            FilePdf { duong_dan: p, ten, so_trang, id }
        })
        .collect();
    // Kết quả đã đọc ở thư mục khác (đổi tên, di chuyển, thư mục cha / con) → chép về theo đường dẫn mới
    crate::chuc_nang::boc_tach::core::theo_id::bo_sung(goc, &files.iter().map(|f| (f.ten.clone(), f.id)).collect::<Vec<_>>());
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mo_cho(man: &mut ManBocTach, tm: &Path) {
        let ctx = egui::Context::default();
        // Quét ngay thư mục (không qua hàng chờ mở từ ngoài, vì không có khung hình để nhận)
        man.quet_thu_muc(tm.display().to_string(), &ctx);
        let t = std::time::Instant::now();
        while man.quet.is_some() {
            assert!(t.elapsed() < Duration::from_secs(10));
            std::thread::sleep(Duration::from_millis(10));
            man.nhan_nen(&ctx);
        }
    }

    /// Kết quả theo id nội dung PDF: đổi tên thư mục → vẫn thấy; kết quả bản cũ (không id) → mở thư mục cha vẫn thấy.
    #[test]
    fn ket_qua_boc_theo_id_doi_ten_va_ban_cu_khong_id() {
        use crate::chuc_nang::boc_tach::core::luu::{ghi_them, BanGhi};
        let p = std::env::temp_dir().join(format!("dema4_boc_theo_id_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        let (con, cu) = (p.join("Con"), p.join("Cu"));
        std::fs::create_dir_all(&con).unwrap();
        std::fs::create_dir_all(&cu).unwrap();
        crate::chung::thu_nghiem::tao_pdf(&con.join("a.pdf"), 2);
        crate::chung::thu_nghiem::tao_pdf(&cu.join("b.pdf"), 2);
        let mut man = ManBocTach { loai: Some(0), ..Default::default() };
        let loai = man.loai_chon().unwrap().ten.clone();
        let bg = |file: &str, id| {
            let mut gia_tri = std::collections::BTreeMap::new();
            gia_tri.insert("so".to_string(), "15/TTr".to_string());
            BanGhi { file: file.into(), loai: loai.clone(), so_trang: 2, gia_tri, loi: None, sua: vec![], canh_bao: None, giay: 0.0, token_vao: 0, token_ra: 0, tho: vec![], luc: 1, id, diem: Default::default(), vung: Default::default(), lan: String::new(), mo_hinh: String::new(), chua_day: false }
        };
        // Con: kết quả mới (có id); Cu: kết quả bản cũ (không id)
        let id_a = crate::chung::kho::ids_cua(&[con.join("a.pdf")])[0];
        crate::chuc_nang::boc_tach::core::theo_id::ghi(&con, &bg("a.pdf", id_a)).unwrap();
        ghi_them(&crate::chuc_nang::boc_tach::core::luu::file_jsonl(&cu), &bg("b.pdf", None)).unwrap();
        mo_cho(&mut man, &cu); // mở thư mục cũ 1 lần: đăng ký kết quả bản cũ vào kho
        let moi = p.join("Con_doi_ten");
        std::fs::rename(&con, &moi).unwrap();
        mo_cho(&mut man, &moi);
        assert!(matches!(man.tt[0], ket_qua::TrangThai::Xong(_)), "đổi tên thư mục vẫn thấy: {:?}", man.tt);
        mo_cho(&mut man, &p);
        for ten in ["Con_doi_ten/a.pdf", "Cu/b.pdf"] {
            let i = man.files.iter().position(|f| f.ten == ten).unwrap();
            assert!(matches!(man.tt[i], ket_qua::TrangThai::Xong(_)), "{ten}: {:?}", man.tt[i]);
        }
        let _ = std::fs::remove_dir_all(&p);
    }

    fn file_pdf(p: &str) -> FilePdf {
        FilePdf { duong_dan: PathBuf::from(p), ten: p.into(), so_trang: 1, id: None }
    }

    #[test]
    fn chi_so_theo_duong_dan_khop_ca_nfc_nfd_va_hoa_thuong() {
        let files: Vec<FilePdf> = ["/d/Hồ sơ/cu_1.pdf", "/d/Hồ sơ/scan_0001.pdf", "/d/Hồ sơ/cu_2.pdf", "/d/Hồ sơ/scan_0002.pdf"].map(file_pdf).to_vec();
        // NFD (macOS Drive) và chữ hoa khác nhau vẫn khớp
        let nfc = "/d/Hồ sơ/SCAN_0001.pdf";
        let tach_dau: String = {
            use unicode_normalization::UnicodeNormalization;
            nfc.nfd().collect()
        };
        assert_ne!(tach_dau, nfc);
        let ds = chi_so_theo_duong_dan(&files, &[PathBuf::from(tach_dau), PathBuf::from("/d/Hồ sơ/scan_0002.pdf")]);
        assert_eq!(ds, [1, 3], "chỉ hai file mới, không đụng file cũ");
        assert!(chi_so_theo_duong_dan(&files, &[PathBuf::from("/d/khac.pdf")]).is_empty());
    }

    fn man_da_quet(files: &[&str], loai: Option<usize>, mo_hinh_ok: bool) -> ManBocTach {
        ManBocTach { files: files.iter().map(|p| file_pdf(p)).collect(), loai, mo_hinh_ok, ..Default::default() }
    }

    #[test]
    fn tu_scan_da_chon_loai_va_mo_hinh_thi_chay_dung_cac_file_moi() {
        let mut m = man_da_quet(&["/d/a.pdf", "/d/b.pdf", "/d/c.pdf", "/d/d.pdf"], Some(0), true);
        m.cho_tu_scan = vec![PathBuf::from("/d/c.pdf"), PathBuf::from("/d/d.pdf")];
        m.ap_cho_tu_scan();
        assert_eq!(m.yeu_cau_chay, Some(vec![2, 3]));
        assert!(m.cho_tu_scan.is_empty() && m.ghi_chu.is_none());
    }

    #[test]
    fn tu_scan_chua_chon_loai_hoac_mo_hinh_thi_nhac_va_khong_chay() {
        for (loai, ok) in [(None, true), (Some(0), false), (None, false)] {
            let mut m = man_da_quet(&["/d/a.pdf", "/d/b.pdf"], loai, ok);
            m.cho_tu_scan = vec![PathBuf::from("/d/b.pdf")];
            m.ap_cho_tu_scan();
            assert!(m.yeu_cau_chay.is_none(), "không tự chạy khi chưa chọn đủ");
            assert_eq!(m.ghi_chu.as_ref().map(|g| g.0.as_str()), Some("Chọn loại tài liệu và kiểm tra mô hình của profile rồi bấm Bắt đầu."));
            assert!(m.cho_tu_scan.is_empty(), "bỏ việc chờ");
        }
    }

    #[test]
    fn quet_pdf_gom_thu_muc_con_va_dem_trang() {
        let d = std::env::temp_dir().join(format!("dema4_bt_quet_{}", std::process::id()));
        std::fs::create_dir_all(d.join("HS02")).unwrap();
        crate::chung::thu_nghiem::tao_pdf(&d.join("b.pdf"), 2);
        crate::chung::thu_nghiem::tao_pdf(&d.join("HS02/a.PDF"), 3);
        std::fs::write(d.join("ghi_chu.txt"), "x").unwrap();
        let ds = quet_pdf(&d).unwrap();
        let ten: Vec<_> = ds.iter().map(|f| (f.ten.replace('\\', "/"), f.so_trang)).collect();
        assert_eq!(ten, [("HS02/a.PDF".to_string(), 3), ("b.pdf".to_string(), 2)]);
        assert!(quet_pdf(&d.join("khong_co")).is_err());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn trang_se_doc_theo_nang_cao_dau_vao() {
        let mut m = ManBocTach { ds_loai: loai_tai_lieu::co_san(), ..Default::default() };
        m.files = [1, 4, 2].iter().map(|&n| FilePdf { duong_dan: PathBuf::new(), ten: String::new(), so_trang: n, id: None }).collect();
        let chon_san = m.loai_mac_dinh();
        assert_eq!(m.loai, chon_san, "mặc định chọn sẵn loại");
        assert_eq!(m.loai_chon().map(|l| l.ten.as_str()), Some("Văn bản hành chính"), "mặc định chọn sẵn Văn bản hành chính");
        assert_eq!(m.so_trang_doc(), 7, "mặc định đọc cả file");
        m.loai = None;
        assert_eq!(m.so_trang_doc(), 0, "chưa chọn loại");
        assert_eq!(m.du_buoc(), [true, false, false]);
        m.loai = Some(0);
        m.chon_trang = "đầu, cuối".into();
        assert_eq!(m.so_trang_doc(), 1 + 2 + 2, "đầu + cuối");
        m.chon_trang = "cuối".into();
        assert_eq!(m.so_trang_doc(), 3);
    }

    #[test]
    fn chua_co_danh_sach_nho_thi_dung_tam_tu_ket_qua_da_luu() {
        let d = std::env::temp_dir().join(format!("sohoa_ds_tu_kq_{}", std::process::id()));
        let an = crate::chung::du_lieu_an::thu_muc_an(&d);
        let _ = std::fs::remove_dir_all(&an);
        assert!(ds_tu_ket_qua(&d, "https://storage.googleapis.com", "saomai", "qn/").is_none());
        let jsonl = crate::chuc_nang::boc_tach::core::luu::file_jsonl(&d);
        let l = &loai_tai_lieu::co_san()[0];
        use crate::chuc_nang::boc_tach::core::luu::BanGhi;
        let bg = |file: &str, id| BanGhi { id, ..BanGhi::loi(file, l, 1, "x") };
        crate::chuc_nang::boc_tach::core::luu::ghi_them(&jsonl, &bg("con/b.pdf", Some((1, 2)))).unwrap();
        crate::chuc_nang::boc_tach::core::luu::ghi_them(&jsonl, &bg("a.pdf", None)).unwrap();
        let ds = ds_tu_ket_qua(&d, "https://storage.googleapis.com", "saomai", "qn/").unwrap();
        assert_eq!(ds.iter().map(|f| f.ten.as_str()).collect::<Vec<_>>(), ["a.pdf", "con/b.pdf"]);
        assert_eq!(ds[1].duong_dan, PathBuf::from("https://storage.googleapis.com/saomai/qn/con/b.pdf"));
        assert_eq!(ds[1].id, Some((1, 2)));
        let _ = std::fs::remove_dir_all(&an);
    }
}
