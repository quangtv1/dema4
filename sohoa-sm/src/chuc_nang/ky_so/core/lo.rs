//! Lô ký nền: liệt kê file, đường ra, dựng khối chữ ký, mở khoá (PIN), chạy song song và theo dõi token.
//!
//! Không dùng egui: giao diện gọi [`chay::chay_nen`] rồi đọc các [`SuKien`] từ kênh. Lệnh ký trên token chạy
//! tuần tự và có hạn chờ; token bị rút thì lô tạm dừng chứ không báo lỗi từng file.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use crate::chuc_nang::ky_so::core::cau_hinh::CauHinhKySo;
use crate::chuc_nang::ky_so::core::hang_so::signing as k;
use crate::chuc_nang::ky_so::core::kiem_tra::Verdict;
use crate::chuc_nang::ky_so::core::loi_ky::{ErrorCode, LoiKy, Result};
use crate::chuc_nang::ky_so::core::nguon_khoa::SigningKey;
use crate::chuc_nang::ky_so::core::pdf::hinh_hoc::Placement;

pub(crate) mod bo_tri_file;
pub(crate) mod chay;
pub(crate) mod dung_luong;
pub(crate) mod duong_ra;
pub(crate) mod liet_ke;
pub(crate) mod mo_khoa;
pub(crate) mod ngan_sach;
pub(crate) mod nhat_ky;

#[cfg(test)]
mod tests;

use duong_ra::TuyChonRa;

/// Yêu cầu một lô ký.
#[derive(Debug, Clone)]
pub struct YeuCauLo {
    /// File cần ký (đã liệt kê bằng [`liet_ke::liet_ke_pdf`]).
    pub files: Vec<PathBuf>,
    pub cau_hinh: CauHinhKySo,
    pub ra: TuyChonRa,
    /// Khung chữ ký riêng từng file (ghi đè mẫu theo khổ giấy).
    pub vi_tri: HashMap<PathBuf, Vec<Placement>>,
    /// Dấu neo theo góc trang của từng file; có thì dùng thay cho `vi_tri`.
    pub neo: HashMap<PathBuf, bo_tri_file::DauNeo>,
    /// Xoay / bỏ trang của từng file, áp vào văn bản ngay trước khi ký (file gốc trên đĩa không bị sửa).
    pub sua_trang: HashMap<PathBuf, crate::chuc_nang::ky_so::core::pdf::ghi_noi_ban::SuaTrang>,
    /// Chỉ nhận kết quả "Hợp lệ" khi kiểm lại; tắt khi thử bằng CA thử.
    pub yeu_cau_tin_cay: bool,
    /// Hạn chờ một lệnh ký trên token.
    pub han_ky: Duration,
    /// Chu kỳ kiểm token còn cắm.
    pub chu_ky_kiem_token: Duration,
    /// Lô thuộc một lần ký đã tính lượt (ký tiếp sau khi app tắt giữa chừng): không đặt thêm lượt license.
    pub mien_luot: bool,
}

impl YeuCauLo {
    pub fn moi(files: Vec<PathBuf>, cau_hinh: CauHinhKySo, ra: TuyChonRa) -> Self {
        Self {
            files,
            cau_hinh,
            ra,
            vi_tri: HashMap::new(),
            neo: HashMap::new(),
            sua_trang: HashMap::new(),
            yeu_cau_tin_cay: true,
            han_ky: Duration::from_secs(k::SIGN_TIMEOUT_SECONDS),
            chu_ky_kiem_token: Duration::from_secs(k::TOKEN_MONITOR_INTERVAL_SECONDS),
            mien_luot: false,
        }
    }

    pub fn kiem_tra(&self) -> Result<()> {
        if self.files.is_empty() {
            return Err(LoiKy::from_code(ErrorCode::SignNoPdfFound));
        }
        bo_tri_file::kiem_cau_hinh(&self.cau_hinh).map(|_| ())
    }
}

/// Kết quả kiểm lại của một file vừa ký.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KetQuaFile {
    pub phan_quyet: Verdict,
    pub ly_do: Option<String>,
    /// Giờ dấu thời gian (giờ Việt Nam), `None` khi ký không có dấu thời gian.
    pub gio_tsa: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LyDoTamDung {
    NguoiDung,
    /// Đã rút USB token: cắm lại rồi Tiếp tục, hoặc Dừng.
    RutToken,
    /// Ổ đĩa lưu kết quả đầy: giải phóng chỗ rồi Tiếp tục, hoặc Dừng.
    DayO,
}

/// Số đo tốc độ của một lô ký: để biết lô chậm vì máy chủ dấu thời gian hay vì token.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TocDoKy {
    /// URL máy chủ dấu thời gian đã dùng (rỗng khi ký không có dấu thời gian).
    pub tsa_url: String,
    pub tsa: crate::chuc_nang::ky_so::core::mat_ma::tsa::SoDo,
    /// Số vòng dấu thời gian phải thử lại vì lỗi mạng.
    pub tsa_thu_lai: u64,
    pub token: crate::chuc_nang::ky_so::core::mat_ma::tsa::SoDo,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TongKet {
    pub tong: usize,
    pub ok: usize,
    pub loi: usize,
    /// File chưa ký vì lô dừng hoặc tạm dừng (không phải lỗi của file).
    pub chua_ky: usize,
    pub da_dung: bool,
    pub rut_token: bool,
    pub thoi_gian: Duration,
    /// Tổng dung lượng (byte) các file đã ký xong.
    pub dung_luong: u64,
    /// Thời gian các vòng dấu thời gian và các lệnh ký trên token.
    pub toc_do: TocDoKy,
    /// Thư mục kết quả nếu mọi file chung một thư mục.
    pub thu_muc_ra: Option<PathBuf>,
    /// Có dấu thời gian cho các file đã ký.
    pub co_tsa: bool,
    /// Ký theo giờ máy tính vì không lấy được giờ máy chủ dấu thời gian: lý do.
    pub ghi_chu_gio: Option<String>,
    /// Lỗi chung khiến lô không bắt đầu ký (cấu hình, ảnh dấu).
    pub loi_chung: Option<String>,
}

/// Sự kiện tiến độ gửi ra giao diện.
#[derive(Debug, Clone)]
pub enum SuKien {
    BatDau { tong: usize, thu_muc_ra: Option<PathBuf>, co_tsa: bool, ghi_chu_gio: Option<String> },
    Xong { i: usize, ten: String, ra: PathBuf, kq: KetQuaFile },
    /// `chua_ky`: file chưa ký vì lô dừng / tạm dừng, không phải lỗi của file. `hong`: lỗi nằm ở chính file PDF
    /// ([`ErrorCode::la_file_hong`]), ký lại cũng không được, cần kiểm tra file.
    Loi { i: usize, ten: String, chu: String, chua_ky: bool, hong: bool },
    TamDung(LyDoTamDung),
    TiepTuc,
    KetThuc(TongKet),
}

/// Điều khiển lô đang chạy: dừng hẳn, tạm dừng / tiếp tục. Tạm dừng không kết thúc lô: file đang ký dở xong rồi
/// lô đứng chờ.
#[derive(Default)]
pub struct DieuKhien {
    dung: AtomicBool,
    tam_dung: AtomicBool,
    rut_token: AtomicBool,
    day_o: AtomicBool,
    khoa_moi: Mutex<Option<Arc<dyn SigningKey>>>,
}

impl DieuKhien {
    pub fn moi() -> Self {
        Self::default()
    }

    /// Dừng hẳn: file chưa ký báo "chưa ký".
    pub fn dung(&self) {
        self.dung.store(true, Ordering::SeqCst);
    }

    pub fn tam_dung(&self) {
        self.tam_dung.store(true, Ordering::SeqCst);
    }

    /// Tiếp tục với khoá hiện có (người dùng bấm Tiếp tục sau khi tạm dừng, hoặc token vẫn dùng được).
    pub fn tiep_tuc(&self) {
        self.rut_token.store(false, Ordering::SeqCst);
        self.day_o.store(false, Ordering::SeqCst);
        self.tam_dung.store(false, Ordering::SeqCst);
    }

    /// Tiếp tục bằng khoá vừa mở lại sau khi cắm lại token (khoá cũ có thể đã mất phiên làm việc).
    pub fn tiep_tuc_voi_khoa(&self, khoa: Arc<dyn SigningKey>) {
        *self.khoa_moi.lock().unwrap_or_else(PoisonError::into_inner) = Some(khoa);
        self.tiep_tuc();
    }

    pub fn da_dung(&self) -> bool {
        self.dung.load(Ordering::SeqCst)
    }

    pub fn dang_tam_dung(&self) -> bool {
        self.tam_dung.load(Ordering::SeqCst)
    }

    pub fn da_rut_token(&self) -> bool {
        self.rut_token.load(Ordering::SeqCst)
    }

    pub fn da_day_o(&self) -> bool {
        self.day_o.load(Ordering::SeqCst)
    }

    fn bao_day_o(&self) {
        self.day_o.store(true, Ordering::SeqCst);
        self.tam_dung.store(true, Ordering::SeqCst);
    }

    fn bao_rut_token(&self) {
        self.rut_token.store(true, Ordering::SeqCst);
        self.tam_dung.store(true, Ordering::SeqCst);
    }

    fn lay_khoa_moi(&self) -> Option<Arc<dyn SigningKey>> {
        self.khoa_moi.lock().unwrap_or_else(PoisonError::into_inner).take()
    }
}
