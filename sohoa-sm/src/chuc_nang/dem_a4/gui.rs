//! Giao diện đếm trang A4, tông xám như bản Python (dema4.py):
//! hàng chọn thư mục, hàng hệ số, dòng tóm tắt, bộ lọc theo khổ, bảng từng trang và thanh tiến độ.

mod bang;
mod chay;
mod hop_rh;
mod kieu_red_hat;
mod loc;
#[cfg(test)]
pub(crate) mod tests;
mod trang_thai;
mod ve;

use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::Receiver;
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui::Color32;

use crate::chung::pdf::dem::{self as dem_pdf, SuKien};

pub(crate) const TIEU_DE: &str = "Đếm trang A4 (Giải pháp số Sao Mai)";
/// Số sự kiện xử lý tối đa mỗi khung hình để giao diện không bị đơ khi đếm nhanh
const SU_KIEN_MOI_KHUNG: usize = 20_000;
/// Dòng báo công khai ở góc dưới khi có cấu hình Telegram; chỉ đổi sang chữ đỏ khi gửi lỗi
const THONG_BAO_THONG_KE: &str = "Thông tin đếm thư mục đã được ghi lại";
/// Số cột của bảng chi tiết
const SO_COT: usize = 10;
const DO_SAM: Color32 = Color32::from_rgb(0xA0, 0x10, 0x10);

/// Một dòng trong bảng kết quả
enum DongBang {
    Trang {
        o: Vec<String>,
        canh_bao: bool,
        /// Thứ tự file (0-based), dùng cho bộ lọc theo khổ
        file: usize,
    },
    Loi(String),
}

/// Số liệu cộng dồn trong lúc đếm, tính từ các dòng nhận được
#[derive(Default, Clone)]
struct ThongKe {
    trang: usize,
    theo_kho: [usize; 8],
    canh_bao: usize,
    loi: usize,
    /// Số file đã ký số (đếm theo file, dựa trên trang đầu của mỗi file)
    da_ky: usize,
    /// Kích thước (rộng, cao) các trang khổ A0: quy A4 theo diện tích thật nên cần giữ để tính lại khi đổi hệ số
    kich_thuoc_a0: Vec<(f64, f64)>,
}

pub(crate) struct DangDem {
    nhan: Receiver<SuKien>,
    dung: Arc<AtomicBool>,
    thu_muc: String,
    bat_dau: Instant,
    lan: crate::chung::license::LanChay,
}

/// Thông tin khi luồng đếm kết thúc
struct DaXong {
    thu_muc: String,
    thoi_gian: Duration,
    da_dung: bool,
}

/// Nội dung popup "Đã đếm xong"
pub(crate) struct ThongBaoXong {
    ten_thu_muc: String,
    so_file_dem: usize,
    so_file_loi: usize,
    so_trang: usize,
    quy_a4: f64,
    thoi_gian: Duration,
    da_dung: bool,
    /// Đường dẫn file tổng hợp đã lưu, hoặc thông báo lỗi khi ghi file
    ket_qua: Result<PathBuf, String>,
}

#[derive(PartialEq, Clone, Copy, Debug)]
enum LocKySo {
    TatCa,
    Co,
}

#[derive(PartialEq, Clone, Copy, Debug)]
enum BoLoc {
    TatCa,
    /// Trang có cảnh báo
    CanhBao,
    /// File không mở được
    Loi,
    /// Mọi trang của các file có chứa ít nhất một trang khổ này
    Kho(usize),
}

pub(crate) struct UngDung {
    pub(crate) thu_muc: String,
    dong: Vec<DongBang>,
    /// Với mỗi file: tập các khổ có trong file (bit k = có trang khổ KHO[k])
    kho_cua_file: Vec<u8>,
    bo_loc: BoLoc,
    /// Kết quả lọc đã tính: (bộ lọc, số dòng lúc tính, chỉ số các dòng hiện)
    /// Lọc theo cột Ký số (dropdown ở header)
    loc_ky_so: LocKySo,
    da_loc: Option<((BoLoc, LocKySo, usize), Vec<usize>)>,
    thong_ke: ThongKe,
    tien_do: Option<(usize, usize)>,
    pub(crate) dang_dem: Option<DangDem>,
    trang_thai: String,
    /// Quy tắc xếp khổ / quy A4 từ Cấu hình › Đếm trang A4
    pub(crate) quy_tac: dem_pdf::QuyTac,
    /// Quy tắc đã dùng cho lần đếm gần nhất (để nhắc khi người dùng đổi Cấu hình sau đó)
    quy_tac_da_dung: Option<dem_pdf::QuyTac>,
    pub(crate) thong_bao: Option<ThongBaoXong>,
    /// Thời gian của lần đếm xong gần nhất (hiện ở dòng chân khi bảng có kết quả)
    thoi_gian_dem: Option<Duration>,
    /// Đường dẫn và chỉ số file của dòng trang gần nhất, để gom các trang cùng file
    file_cuoi: Option<(String, usize)>,
    /// Số dòng của bảng lúc cuộn tới cuối lần gần nhất; khác dong.len() là có dòng mới cần cuộn theo
    so_dong_da_cuon: usize,
    /// Khối "KẾT QUẢ ĐẾM" của lần đếm xong gần nhất, dùng cho nút copy
    ket_qua_chep: Option<String>,
    da_chep_luc: Option<Instant>,
    /// Ô "Check DPI": mặc định tắt cho nhanh
    kiem_tra_dpi: bool,
    /// Ô "Check chữ ký": mặc định tắt
    kiem_tra_ky: bool,
    /// Đã gửi số liệu lên trạm (có trạm); quyết định có hiện dòng báo trong popup không
    co_telegram: bool,
    /// License dùng chung với màn Tách; popup "Liên hệ Sao Mai" khi hết lượt Đếm.
    pub(crate) license: Arc<crate::chung::license::KiemTra>,
    pub(crate) hop_license: Option<crate::giao_dien::hop_license::HopLicense>,
    /// Số file PDF của thư mục vừa chọn (quét nền, chưa đếm) — hiện ở "File PDF:" và thay lời giới thiệu bằng lời nhắc bấm Đếm.
    pub(crate) so_pdf: Option<usize>,
    /// Lần đếm gần nhất: (thư mục, số trang A4 quy đổi, số file) — tình trạng Làm tiếp gần đây.
    da_dem: Option<(String, f64, usize)>,
    quet_pdf: Option<Receiver<usize>>,
    /// Ô thư mục của màn làm việc đang có focus: đang gõ / xoá đường dẫn thì không về màn đầu.
    dang_go: bool,
    /// Hộp chọn thư mục đang mở (luồng nền) từ nút ở màn đầu.
    chon_tm: Option<Receiver<Option<std::path::PathBuf>>>,
    /// Mẫu Red Hat: hộp xác nhận trước khi đếm đang mở.
    hop_xn_dem: bool,
    /// Mẫu Red Hat: người dùng đã đóng (✕) hộp "Đang đếm"; việc đếm vẫn chạy, nút Dừng ở hàng thư mục.
    an_hop_dang_dem: bool,
    /// Lần đếm gần nhất bị Dừng giữa chừng (nhãn trạng thái ở thanh tab).
    da_dung_lan_cuoi: bool,
}

impl Default for UngDung {
    fn default() -> Self {
        Self {
            thu_muc: String::new(),
            dong: Vec::new(),
            kho_cua_file: Vec::new(),
            bo_loc: BoLoc::TatCa,
            loc_ky_so: LocKySo::TatCa,
            da_loc: None,
            thong_ke: ThongKe::default(),
            tien_do: None,
            dang_dem: None,
            trang_thai: String::new(),
            quy_tac: dem_pdf::QuyTac::default(),
            quy_tac_da_dung: None,
            thong_bao: None,
            thoi_gian_dem: None,
            file_cuoi: None,
            so_dong_da_cuon: 0,
            ket_qua_chep: None,
            da_chep_luc: None,
            kiem_tra_dpi: false,
            kiem_tra_ky: true,
            co_telegram: false,
            license: crate::chung::license::KiemTra::mac_dinh(),
            hop_license: None,
            so_pdf: None,
            da_dem: None,
            quet_pdf: None,
            dang_go: false,
            chon_tm: None,
            hop_xn_dem: false,
            an_hop_dang_dem: false,
            da_dung_lan_cuoi: false,
        }
    }
}
