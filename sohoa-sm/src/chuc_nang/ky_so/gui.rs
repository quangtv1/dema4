//! Màn hình Ký số (egui): màn đầu D1, màn làm việc (danh sách file, chứng thư, hiển thị chữ ký, PIN, dấu thời gian,
//! thư mục ra), hộp PIN, tiến độ lô và các hộp hỏi. Lõi xử lý ở `loi`, không dùng egui.
//!
//! Việc chậm (liệt kê file, liệt kê chứng thư, mở khoá token, chạy lô) đều ở luồng nền; giao diện chỉ nhận kết quả qua
//! kênh. Mã PIN chỉ nằm trong bộ đệm `Zeroizing` của hộp PIN và truyền thẳng cho lõi, không vào log, cấu hình hay
//! thông báo.

pub(crate) mod chay_lo;
pub(crate) mod chon_chung_thu;
pub(crate) mod hop_pin;
pub(crate) mod kiem_tra;
mod kieu;
pub(crate) mod man_ky;
pub(crate) mod thiet_ke_dau;
#[cfg(test)]
pub(crate) mod tests;
pub(crate) mod vi_tri;

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui;

use crate::chung::license::KiemTra;
use crate::chuc_nang::ky_so::core::bao_cao::{nhom_cua, nhom_file, NhomKq};
use crate::chuc_nang::ky_so::core::pdf::hinh_hoc::Placement;
use crate::chuc_nang::ky_so::core::cau_hinh::{CauHinhKySo, OutputMode};
use crate::chuc_nang::ky_so::core::kiem_tra::{verify_pdf, VerifyOptions};
use crate::chuc_nang::ky_so::core::lo::duong_ra::{thu_muc_ra_tren_cung, TuyChonRa, XuLyTrung};
use crate::chuc_nang::ky_so::core::lo::liet_ke::{doc_thong_tin, liet_ke_ten, FileNguon};
use crate::chuc_nang::ky_so::core::nguon_khoa::{NguonKhoa};
use crate::chuc_nang::ky_so::core::pin::{kho_pin, KhoPin};
use crate::giao_dien::gan_day::{ChucNang, MucGanDay, TinhTrang};
use crate::giao_dien::man_dau::{self, BamManDau};

const THOI_TOAST: Duration = Duration::from_millis(2600);

/// Tab chế độ của màn làm việc.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Tab {
    Ky,
    KiemTra,
}

/// Trạng thái của một file trong danh sách.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum TrangThaiFile {
    Chua,
    Xong,
    Loi(String),
}

/// Nhóm hiển thị / lọc.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Loai {
    Chua,
    Xong,
    Loi,
    /// Chưa ký trong phiên này nhưng PDF đã có chữ ký (ký thêm sẽ nối bản, không phá chữ ký cũ).
    DaCoChuKy,
}

/// Cột sắp xếp danh sách (trong từng thư mục con).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CotSapXep {
    Ten,
    SoTrang,
}

/// Một dòng của danh sách file.
pub(crate) struct MucFile {
    pub f: FileNguon,
    pub chon: bool,
    pub tt: TrangThaiFile,
    /// Kết luận về chữ ký đã có trong file (luồng nền kiểm, chưa xong thì `None`).
    pub nhom_ck: Option<NhomKq>,
    /// Các chữ ký đã có trong file (để vẽ khung trên trang và liệt kê ở cột phải).
    pub chu_ky: Vec<ChuKyCu>,
}

/// Một việc sửa trang trên file đang xem; số trang là trang đang hiện (từ 1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ViecTrang {
    Xoay(u32),
    Xoa(u32),
}

/// Thư mục đích của kiểu ghi ra thư mục trong cấu hình; `None` khi chưa chọn.
pub(crate) fn thu_muc_dich_cua(cfg: &CauHinhKySo) -> Option<PathBuf> {
    let d = cfg.thu_muc_dich.trim();
    (!d.is_empty()).then(|| PathBuf::from(d))
}

/// Tin của luồng nền mở nguồn: danh sách tên trước, rồi thông tin từng file theo chỉ số dòng, cuối cùng là `Xong`.
/// Đọc nguồn ở luồng nền: gửi danh sách tên trước (không mở file nào, nhanh) để hiện ngay, rồi đọc số trang / số
/// chữ ký theo từng đợt từ đầu danh sách xuống (dòng người dùng đang nhìn có trước), mỗi đợt đọc song song.
fn doc_nen(nguon: Vec<PathBuf>) -> Receiver<TinDanhSach> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        use rayon::prelude::*;
        let ds = match liet_ke_ten(&nguon) {
            Ok(ds) => ds,
            Err(e) => {
                let _ = tx.send(TinDanhSach::Loi(e.message));
                return;
            }
        };
        let duong: Vec<PathBuf> = ds.iter().map(|f| f.duong_dan.clone()).collect();
        if tx.send(TinDanhSach::Ten(ds)).is_err() {
            return;
        }
        // Kênh đóng (người dùng đã mở nguồn khác) thì các file còn lại bỏ qua, không đọc nữa
        let dung = std::sync::atomic::AtomicBool::new(false);
        let co_dot = rayon::current_num_threads().max(1) * 4;
        for (dot, khuc) in duong.chunks(co_dot).enumerate() {
            if dung.load(std::sync::atomic::Ordering::Relaxed) {
                return;
            }
            khuc.par_iter().enumerate().for_each_with(tx.clone(), |tx, (j, p)| {
                let (so_chu_ky, so_trang, hong) = doc_thong_tin(p);
                if tx.send(TinDanhSach::ThongTin { i: dot * co_dot + j, so_chu_ky, so_trang, hong }).is_err() {
                    dung.store(true, std::sync::atomic::Ordering::Relaxed);
                }
            });
        }
        let _ = tx.send(TinDanhSach::Xong);
    });
    rx
}

enum TinDanhSach {
    Ten(Vec<FileNguon>),
    ThongTin { i: usize, so_chu_ky: usize, so_trang: usize, hong: bool },
    Xong,
    Loi(String),
}

/// Tóm tắt một chữ ký đã có trong file.
#[derive(Clone, Debug)]
pub(crate) struct ChuKyCu {
    pub ten: String,
    pub thoi_gian: String,
    pub nhom: NhomKq,
    pub ket_luan: &'static str,
    pub trang: Option<u32>,
    pub khung: Option<Placement>,
    /// Cỡ hiển thị (pt) của trang có chữ ký, để so với chỗ của dấu sắp đặt.
    pub kich_trang: Option<(f64, f64)>,
    /// Đơn vị của người ký và nơi cấp chứng thư (rỗng nếu chứng thư không ghi).
    pub don_vi: String,
    pub noi_cap: String,
    /// "Dấu thời gian · <máy chủ>" hoặc "Giờ tự khai".
    pub nguon_gio: String,
    /// Nội dung không đổi kể từ khi ký.
    pub toan_ven: bool,
}

impl MucFile {
    pub(crate) fn loai(&self) -> Loai {
        match &self.tt {
            TrangThaiFile::Xong => Loai::Xong,
            TrangThaiFile::Loi(_) => Loai::Loi,
            TrangThaiFile::Chua if self.f.so_chu_ky > 0 => Loai::DaCoChuKy,
            TrangThaiFile::Chua => Loai::Chua,
        }
    }

    /// Tên cuối (không có thư mục con).
    pub(crate) fn ten_cuoi(&self) -> &str {
        self.f.ten.rsplit(['/', '\\']).next().unwrap_or(&self.f.ten)
    }

    /// Thư mục con chứa file so với thư mục đã mở (rỗng = ngay trong thư mục đó).
    pub(crate) fn nhom(&self) -> &str {
        self.f.ten.rsplit_once(['/', '\\']).map_or("", |(n, _)| n)
    }
}

/// Màn Ký số.
pub struct ManKySo {
    pub license: Arc<KiemTra>,
    nguon: Option<(String, Arc<dyn NguonKhoa>)>,
    nguon_co_dinh: bool,
    kho_pin: Arc<dyn KhoPin>,
    /// Thư mục đã mở (`None` khi mở một file PDF).
    goc: Option<PathBuf>,
    /// File PDF lẻ đã mở.
    mot_file: Option<PathBuf>,
    pub(crate) ds: Vec<MucFile>,
    /// Nguồn đang được mở ở luồng nền: tên file về trước (danh sách hiện ngay), rồi thông tin từng file.
    nhan_ds: Option<Receiver<TinDanhSach>>,
    /// Số file đã đọc xong thông tin trong lần mở đang chạy.
    da_doc: usize,
    /// Danh sách đang được liệt kê lại sau khi ký xong.
    /// Lượt đọc nền đang chạy là quét lại (ghép vào danh sách đang có), không phải mở nguồn mới.
    lam_moi: bool,
    /// File kết quả của các lần ký từ lúc mở nguồn này: nút Reset không tick chúng (tránh ký chồng lên bản đã ký).
    vua_ky: std::collections::HashSet<PathBuf>,
    /// File kết quả mới ra cạnh (hoặc trong thư mục khác với) file gốc: có trong danh sách nhưng không phải file cần ký,
    /// nên không tính vào "Đã ký x/y". Ghi đè thì file ra chính là file gốc, không thuộc nhóm này.
    ban_ky_moi: std::collections::HashSet<PathBuf>,
    /// Việc sửa trang đang chờ người dùng đồng ý (file đã có chữ ký).
    pub(crate) hoi_sua_trang: Option<ViecTrang>,
    loi_mo: Option<String>,
    pub(crate) tab: Tab,
    /// Lọc danh sách theo kết luận chữ ký đã có (chọn một).
    pub(crate) loc_ck: Option<NhomKq>,
    /// (cột, tăng dần) của danh sách.
    pub(crate) sap_xep: (CotSapXep, bool),
    /// Cột trái đang thu gọn thành dải hẹp.
    pub(crate) thu_gon: bool,
    /// Khối "Lọc chữ ký" đang mở ra (mặc định thu lại chỉ còn dòng tiêu đề).
    pub(crate) loc_mo: bool,
    /// Kết quả kiểm chữ ký từ luồng nền: (vị trí trong danh sách lúc gửi, đường dẫn, nhóm, chữ ký).
    nhan_nhom: Option<Receiver<(usize, PathBuf, NhomKq, Vec<ChuKyCu>)>>,
    /// Kiểu hiển thị đang là Ẩn: ký không cần dấu trên trang.
    an_dau: bool,
    chung_thu: chon_chung_thu::TrangThai,
    pub(crate) chay: chay_lo::ChayLo,
    /// Vùng xem trang và khung chữ ký.
    pub(crate) vt: vi_tri::ViTri,
    /// Tab Kiểm tra chữ ký.
    pub(crate) kt: kiem_tra::TrangThaiKt,
    /// Font của cấu hình hiện đã kiểm: (tên font, lỗi nếu thiếu).
    font_da_kiem: Option<(String, Option<String>)>,
    /// Chế độ ra của cấu hình (để biết thư mục kết quả cho menu).
    che_do_ra: OutputMode,
    /// Thư mục đích của kiểu ghi ra thư mục (theo cấu hình, cập nhật mỗi lần vẽ).
    thu_muc_dich: Option<PathBuf>,
    /// Màn Cấu hình › Ký số được yêu cầu mở (nút "Đổi…").
    pub mo_cau_hinh: bool,
    /// Hướng dẫn Ký số được yêu cầu mở (nút "Cách cài driver token").
    pub mo_huong_dan: bool,
    cfg_doi: bool,
    /// Popup "Sửa dấu và kết nối" đang mở.
    pub(crate) hop_dau: bool,
    /// Mã PIN đang gõ ở popup (xoá trắng khi gửi đi hoặc đóng popup).
    /// Bề rộng cột trái / cột phải do người dùng kéo (`None` = theo bề rộng cửa sổ).
    pub(crate) rong_trai: Option<f32>,
    pub(crate) rong_phai: Option<f32>,
    /// Bề rộng cột trang thu nhỏ do người dùng kéo; đủ rộng thì xếp thành lưới.
    pub(crate) rong_nho: Option<f32>,
    /// File đã được tự nhảy tới chữ ký mới nhất (mỗi lần chọn file làm một lần).
    da_tu_mo_chu_ky: Option<usize>,
    /// Lần vẽ tới cuộn danh sách file tới file đang xem (sau khi đổi file bằng phím).
    cuon_ds: bool,
    /// Chữ ký đã có đang mở chi tiết ở cột phải: (chỉ số file, chỉ số chữ ký).
    pub(crate) mo_chu_ky: Option<(usize, usize)>,
    /// Bàn thiết kế dấu và ảnh xem trước của dấu.
    pub(crate) tk: thiet_ke_dau::ThietKe,
    /// Đang hỏi xác nhận ghi đè file gốc; đã đồng ý một lần trong phiên mở thư mục này thì không hỏi lại.
    pub(crate) hoi_ghi_de: bool,
    /// Vừa mở thư mục: lần vẽ tới áp mặc định đặt dấu của cấu hình.
    can_ap_mac_dinh: bool,
    da_dong_y_ghi_de: bool,
    toast: Option<(String, Instant)>,
}

impl Default for ManKySo {
    fn default() -> Self {
        Self {
            license: KiemTra::mac_dinh(),
            nguon: None,
            nguon_co_dinh: false,
            kho_pin: Arc::from(kho_pin()),
            goc: None,
            mot_file: None,
            ds: Vec::new(),
            nhan_ds: None,
            da_doc: 0,
            loi_mo: None,
            tab: Tab::Ky,
            loc_ck: None,
            sap_xep: (CotSapXep::Ten, true),
            thu_gon: false,
            loc_mo: false,
            nhan_nhom: None,
            an_dau: false,
            chung_thu: Default::default(),
            chay: Default::default(),
            vt: Default::default(),
            kt: Default::default(),
            font_da_kiem: None,
            che_do_ra: OutputMode::default(),
            thu_muc_dich: None,
            mo_cau_hinh: false,
            mo_huong_dan: false,
            cfg_doi: false,
            hop_dau: false,
            rong_trai: None,
            rong_phai: None,
            rong_nho: None,
            da_tu_mo_chu_ky: None,
            cuon_ds: false,
            lam_moi: false,
            vua_ky: std::collections::HashSet::new(),
            ban_ky_moi: std::collections::HashSet::new(),
            hoi_sua_trang: None,
            mo_chu_ky: None,
            tk: Default::default(),
            hoi_ghi_de: false,
            can_ap_mac_dinh: false,
            da_dong_y_ghi_de: false,
            toast: None,
        }
    }
}

/// Đặt cửa sổ chính làm cha cho hộp PIN của middleware token (Windows). Trả `true` khi đã đặt.
#[cfg(windows)]
pub(crate) fn dat_cua_so_cha(frame: &eframe::Frame) -> bool {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    match frame.window_handle().map(|h| h.as_raw()) {
        Ok(RawWindowHandle::Win32(w)) => {
            crate::chuc_nang::ky_so::core::mat_ma::win::kho::set_window_handle(w.hwnd.get());
            true
        }
        _ => false,
    }
}

impl ManKySo {
    /// Màn với nguồn khoá và kho PIN cho trước (test dùng nguồn giả).
    #[cfg(test)]
    pub(crate) fn voi_nguon(nguon: Arc<dyn NguonKhoa>, kho_pin: Arc<dyn KhoPin>, license: Arc<KiemTra>) -> Self {
        Self { nguon: Some((String::new(), nguon)), nguon_co_dinh: true, kho_pin, license, ..Default::default() }
    }

    /// Nguồn khoá theo cấu hình (macOS: thêm đường dẫn module PKCS#11 người dùng khai); dựng lại khi cấu hình đổi.
    fn nguon_hien_tai(&mut self, cfg: &CauHinhKySo) -> Arc<dyn NguonKhoa> {
        if let Some((khoa, n)) = &self.nguon {
            if self.nguon_co_dinh || *khoa == cfg.pkcs11_them {
                return n.clone();
            }
        }
        #[cfg(target_os = "macos")]
        let moi: Arc<dyn NguonKhoa> = Arc::from(crate::chuc_nang::ky_so::core::mat_ma::mac::pkcs11::nguon_voi_them(&cfg.pkcs11_them_duong_dan()));
        #[cfg(not(target_os = "macos"))]
        let moi: Arc<dyn NguonKhoa> = Arc::from(crate::chuc_nang::ky_so::core::nguon_khoa::nguon_mac_dinh());
        let da_co = self.nguon.is_some();
        self.nguon = Some((cfg.pkcs11_them.clone(), moi.clone()));
        if da_co {
            self.chung_thu.can_quet = true;
        }
        moi
    }

    /// Đã mở thư mục / file (màn làm việc).
    pub fn dang_mo(&self) -> bool {
        self.goc.is_some() || self.mot_file.is_some()
    }

    /// Đang mở khoá token hoặc chạy lô (khoá menu, hỏi khi đóng app).
    pub fn dang_chay(&self) -> bool {
        self.chay.dang_chay()
    }

    /// Đang ghi file ký (đóng app lúc này thì file đang ký dở không ghi); khác `dang_chay` ở bước nhập PIN.
    pub fn dang_ghi_file(&self) -> bool {
        self.chay.dang_ghi_file()
    }

    /// Có hộp thoại đang mở (không nhận kéo thả).
    pub fn co_hop(&self) -> bool {
        self.chay.co_hop() || self.hop_dau || self.hoi_ghi_de || self.hoi_sua_trang.is_some()
    }

    pub(crate) fn bao(&mut self, chu: impl Into<String>) {
        self.toast = Some((chu.into(), Instant::now()));
    }

    /// Hộp chọn thư mục.
    pub fn chon_thu_muc(&mut self) {
        if let Some(p) = rfd::FileDialog::new().set_title("Chọn thư mục PDF cần ký số").pick_folder() {
            self.mo_duong_dan(p);
        }
    }

    /// Hộp chọn một file PDF.
    pub fn chon_file_pdf(&mut self) {
        if let Some(p) = rfd::FileDialog::new().set_title("Chọn file PDF cần ký số").add_filter("PDF", &["pdf", "PDF"]).pick_file() {
            self.mo_duong_dan(p);
        }
    }

    /// Mở thư mục (liệt kê PDF, cả thư mục con) hoặc một file PDF; `false` nếu không phải một trong hai.
    pub fn mo_duong_dan(&mut self, p: PathBuf) -> bool {
        if self.dang_chay() {
            return false;
        }
        let la_pdf = p.is_file() && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf"));
        if !p.is_dir() && !la_pdf {
            return false;
        }
        self.nhan_ds = Some(doc_nen(vec![p.clone()]));
        self.da_doc = 0;
        self.lam_moi = false;
        self.vua_ky.clear();
        self.ban_ky_moi.clear();
        self.bo_sua_trang();
        (self.goc, self.mot_file) = if la_pdf { (None, Some(p)) } else { (Some(std::path::absolute(&p).unwrap_or(p)), None) };
        self.ds.clear();
        self.loi_mo = None;
        self.loc_ck = None;
        self.nhan_nhom = None;
        self.chay.dat_lai();
        self.vt.dat_lai();
        self.kt.dat_lai();
        self.tab = Tab::Ky;
        self.can_ap_mac_dinh = true;
        self.hop_dau = false;
        self.hoi_ghi_de = false;
        self.da_dong_y_ghi_de = false;
        true
    }

    /// Mở lại dòng "Gần đây": file PDF hoặc thư mục.
    pub fn mo_tu_gan_day(&mut self, duong_dan: &str) {
        let p = PathBuf::from(duong_dan.trim());
        if self.mot_file.as_ref().or(self.goc.as_ref()) == Some(&p) && self.dang_mo() {
            return;
        }
        if self.mo_duong_dan(p) {
            self.hoi_tiep_neu_dung_nguon();
        }
    }

    /// Đóng thư mục: về màn đầu.
    pub fn dong(&mut self) {
        if self.dang_chay() {
            return;
        }
        (self.goc, self.mot_file) = (None, None);
        self.ds.clear();
        self.nhan_ds = None;
        self.nhan_nhom = None;
        self.loi_mo = None;
        self.chay.dat_lai();
        self.vt.dat_lai();
        self.kt.dat_lai();
    }

    fn nhan_danh_sach(&mut self) {
        const LOI_DOC: &str = "Không đọc được như một file PDF.";
        // Mỗi khung hình chỉ nhận trong một khoảng ngắn để giao diện luôn phản hồi; phần còn lại nhận ở khung sau
        let han = Instant::now() + Duration::from_millis(8);
        while Instant::now() < han {
            let Some(rx) = &self.nhan_ds else { return };
            match rx.try_recv() {
                Ok(TinDanhSach::Ten(ds)) if self.lam_moi => self.ghep_danh_sach(ds),
                Ok(TinDanhSach::Ten(ds)) => {
                    self.ds = ds.into_iter().map(|f| MucFile { chon: true, nhom_ck: None, chu_ky: Vec::new(), tt: TrangThaiFile::Chua, f }).collect();
                    self.chay.xem = (!self.ds.is_empty()).then_some(0);
                    // Đang ký tiếp lần ký trước: chọn đúng các file còn lại
                    self.ap_tiep_lo();
                }
                Ok(TinDanhSach::ThongTin { i, so_chu_ky, so_trang, hong }) => {
                    self.da_doc += 1;
                    let Some(m) = self.ds.get_mut(i) else { continue };
                    (m.f.so_chu_ky, m.f.so_trang, m.f.khong_doc_duoc) = (so_chu_ky, so_trang, hong);
                    if hong {
                        (m.chon, m.tt) = (false, TrangThaiFile::Loi(LOI_DOC.into()));
                        // File đang xem hoá ra không đọc được: chuyển sang file đầu tiên chưa bị loại
                        if self.chay.xem == Some(i) {
                            self.chay.xem = self.ds.iter().position(|m| !m.f.khong_doc_duoc);
                        }
                    }
                }
                Ok(TinDanhSach::Xong) => {
                    (self.nhan_ds, self.lam_moi) = (None, false);
                    self.bat_dau_phan_nhom();
                }
                Ok(TinDanhSach::Loi(e)) => {
                    // Quét lại lỗi (thư mục tạm không đọc được): giữ nguyên danh sách đang có
                    if !std::mem::take(&mut self.lam_moi) {
                        self.loi_mo = Some(e);
                    }
                    self.nhan_ds = None;
                }
                Err(TryRecvError::Disconnected) => (self.nhan_ds, self.lam_moi) = (None, false),
                Err(TryRecvError::Empty) => return,
            }
        }
    }

    /// (đã đọc, tổng) khi đang đọc số trang / số chữ ký của các file vừa mở.
    pub(crate) fn tien_do_doc(&self) -> Option<(usize, usize)> {
        (self.nhan_ds.is_some() && !self.ds.is_empty()).then_some((self.da_doc.min(self.ds.len()), self.ds.len()))
    }

    /// Người dùng vừa bấm xoay / nhấn Delete trên trang thu nhỏ. File đã có chữ ký thì hỏi lại trước lần sửa đầu tiên
    /// (sửa trang làm các chữ ký đó bị báo là văn bản đã sửa sau khi ký); còn lại làm luôn.
    pub(crate) fn yeu_cau_sua_trang(&mut self, viec: ViecTrang) {
        if self.dang_chay() || self.co_hop() {
            return;
        }
        let Some(m) = self.chay.xem.and_then(|i| self.ds.get(i)) else { return };
        if m.f.so_chu_ky > 0 && !self.vt.sua_trang.contains_key(&m.f.duong_dan) {
            self.hoi_sua_trang = Some(viec);
        } else {
            self.ap_sua_trang(viec);
        }
    }

    /// Ghi nhận việc sửa trang cho file đang xem; vùng xem tự sắp lại trang (xoay thì chỉ dựng lại ảnh của trang đó).
    /// File gốc trên đĩa không bị sửa: thay đổi được áp vào văn bản lúc ký.
    pub(crate) fn ap_sua_trang(&mut self, viec: ViecTrang) {
        let Some(m) = self.chay.xem.and_then(|i| self.ds.get(i)) else { return };
        let (p, tong) = (m.f.duong_dan.clone(), self.vt.so_trang_goc());
        let mut moi = self.vt.sua_trang.get(&p).cloned().unwrap_or_default();
        let (xoay_lai, bao) = match viec {
            ViecTrang::Xoay(t) => {
                let Some(goc) = moi.trang_goc(t, tong) else { return };
                let x = (moi.xoay.get(&goc).copied().unwrap_or(0) + 1) % 4;
                if x == 0 {
                    moi.xoay.remove(&goc);
                } else {
                    moi.xoay.insert(goc, x);
                }
                (Some(goc), format!("Đã xoay trang {t} · áp vào file khi ký, file gốc không đổi"))
            }
            ViecTrang::Xoa(t) => {
                let Some(goc) = moi.trang_goc(t, tong) else { return };
                if tong as usize <= moi.xoa.len() + 1 {
                    self.bao("Không thể bỏ trang cuối cùng của văn bản");
                    return;
                }
                moi.xoa.insert(goc);
                moi.xoay.remove(&goc);
                (None, format!("Đã bỏ trang {t} · áp vào file khi ký, file gốc không đổi · Reset để khôi phục"))
            }
        };
        self.vt.dat_sua_trang(&p, moi, xoay_lai);
        self.bao(bao);
    }

    /// Bỏ mọi việc xoay / bỏ trang đã làm; trả số file vừa được khôi phục.
    pub(crate) fn bo_sua_trang(&mut self) -> usize {
        let n = self.vt.sua_trang.len();
        self.vt.sua_trang.clear();
        self.hoi_sua_trang = None;
        if n > 0 {
            self.vt.quen_file();
        }
        n
    }

    /// Nút Reset của khối "Lọc chữ ký": bỏ lọc, tick lại mọi file đọc được (trừ các file vừa ký ra trong lần mở này),
    /// và xoá mọi dấu tạm đã đặt trên các file (khung dấu chưa ký; chữ ký đã có trong PDF không bị đụng tới). Các
    /// thiết lập đặt dấu khác giữ nguyên, không tự đặt lại dấu mặc định. Hoàn tác việc xoá dấu bằng Ctrl+Z.
    pub(super) fn reset_loc_va_dau(&mut self) {
        self.loc_ck = None;
        for m in &mut self.ds {
            m.chon = !m.f.khong_doc_duoc && !self.vua_ky.contains(&m.f.duong_dan);
        }
        let n = self.vt.so_file_co_dau();
        if n > 0 {
            self.vt.reset();
        }
        // Xoay / bỏ trang cũng là thay đổi tạm chưa ký: trả các file về như gốc
        let so_sua = self.bo_sua_trang();
        self.bao(match (n, so_sua) {
            (0, 0) => "Đã bỏ lọc và chọn lại các file · chưa có dấu tạm nào để xoá".to_owned(),
            (n, 0) => format!("Đã xoá dấu tạm đã đặt trên {n} file · Ctrl+Z để hoàn tác"),
            (0, k) => format!("Đã khôi phục các trang đã xoay / bỏ của {k} file"),
            (n, k) => format!("Đã xoá dấu tạm trên {n} file và khôi phục trang của {k} file"),
        });
    }

    /// Ký xong: liệt kê lại nguồn đang mở ở luồng nền, để file kết quả nằm trong thư mục đang mở (`*_signed.pdf` cạnh
    /// file gốc) hiện ra trong danh sách và file ghi đè được đọc lại.
    pub(super) fn lam_moi_sau_ky(&mut self) {
        if !self.chay.ra_moi.is_empty() {
            self.lam_moi_danh_sach();
        }
    }

    /// Đang liệt kê lại danh sách (sau khi ký, hoặc do bấm nút làm mới ở đầu cột).
    pub(super) fn dang_lam_moi(&self) -> bool {
        self.lam_moi && self.nhan_ds.is_some()
    }

    /// Quét lại nguồn đang mở ở luồng nền: file mới thêm vào danh sách, file đã mất bỏ khỏi danh sách, mọi file được
    /// đọc lại số trang và kiểm lại chữ ký. Tick, trạng thái và dấu đã đặt của các file còn lại giữ nguyên.
    pub(super) fn lam_moi_danh_sach(&mut self) {
        if self.nhan_ds.is_some() {
            return;
        }
        // Mở thư mục: quét lại cả thư mục. Mở một file: không quét thư mục chứa nó (các PDF khác ở đó không liên quan),
        // chỉ giữ các file đang có trong danh sách và thêm đúng các file vừa ký ra.
        let nguon: Vec<PathBuf> = match (&self.goc, &self.mot_file) {
            (Some(goc), _) => vec![goc.clone()],
            (None, Some(_)) => {
                let mut v: Vec<PathBuf> = self.ds.iter().map(|m| m.f.duong_dan.clone()).collect();
                for (_, ra) in &self.chay.ra_moi {
                    if !v.contains(ra) {
                        v.push(ra.clone());
                    }
                }
                v.retain(|p| p.is_file());
                v
            }
            (None, None) => return,
        };
        if nguon.is_empty() {
            return;
        }
        // Chỉ quét tên ở nền rồi ghép ngay vào danh sách; số trang / chữ ký đọc dần từ đầu danh sách xuống
        self.nhan_ds = Some(doc_nen(nguon));
        self.lam_moi = true;
        self.da_doc = 0;
    }

    /// Nhận danh sách liệt kê lại sau khi ký: dòng cũ giữ nguyên tick / trạng thái / dấu, file mới thêm vào không
    /// tick (để lần ký sau không ký chồng lên bản đã ký), kiểm lại chữ ký của mọi file, rồi chuyển sang xem bản đã ký
    /// của file đang xem lúc bấm ký (không có thì file đầu tiên vừa ký). File kết quả nằm ngoài nguồn đang mở thì
    /// không có trong danh sách: giữ nguyên file đang xem.
    fn ghep_danh_sach(&mut self, ds_moi: Vec<FileNguon>) {
        // Kết quả kiểm chữ ký đang chạy trỏ theo danh sách cũ: bỏ, kiểm lại khi đọc xong
        self.nhan_nhom = None;
        let duong_cu: Vec<PathBuf> = self.ds.iter().map(|m| m.f.duong_dan.clone()).collect();
        let mut cu: std::collections::HashMap<PathBuf, MucFile> = std::mem::take(&mut self.ds).into_iter().map(|m| (m.f.duong_dan.clone(), m)).collect();
        self.ds = ds_moi
            .into_iter()
            .map(|f| {
                let hong = f.khong_doc_duoc;
                match cu.remove(&f.duong_dan) {
                    // Dòng cũ giữ số trang / chữ ký đã biết cho tới khi đọc lại xong
                    Some(m) => MucFile { f: FileNguon { so_chu_ky: m.f.so_chu_ky, so_trang: m.f.so_trang, khong_doc_duoc: m.f.khong_doc_duoc, ..f }, ..m },
                    None => MucFile { chon: false, nhom_ck: None, chu_ky: Vec::new(), tt: if hong { TrangThaiFile::Loi("Không đọc được như một file PDF.".into()) } else { TrangThaiFile::Chua }, f },
                }
            })
            .collect();
        // Bảng đường dẫn → vị trí mới: lô lớn (hàng trăm nghìn dòng) không dò tuần tự cho từng chỉ số
        let vi_tri: std::collections::HashMap<&PathBuf, usize> = self.ds.iter().enumerate().map(|(i, m)| (&m.f.duong_dan, i)).collect();
        let vi_tri_moi = |p: &PathBuf| vi_tri.get(p).copied();
        // Các chỉ số đang giữ (bảng file của lô, file đang xem) trỏ theo danh sách cũ: đổi sang vị trí mới
        let map_moi: Vec<usize> = self.chay.map.iter().map(|i| duong_cu.get(*i).and_then(&vi_tri_moi).unwrap_or(usize::MAX)).collect();
        let ra_moi = std::mem::take(&mut self.chay.ra_moi);
        self.vua_ky.extend(ra_moi.iter().map(|(_, ra)| ra.clone()));
        self.ban_ky_moi.extend(ra_moi.iter().filter(|(nguon, ra)| nguon != ra).map(|(_, ra)| ra.clone()));
        let dich = self.chay.xem_luc_ky.as_ref().and_then(|nguon| ra_moi.iter().find(|(s, _)| s == nguon)).or(ra_moi.first()).map(|(_, ra)| ra.clone());
        let xem_cu = self.chay.xem.and_then(|i| duong_cu.get(i).cloned());
        let xem_moi = dich.as_ref().and_then(&vi_tri_moi).or_else(|| xem_cu.as_ref().and_then(&vi_tri_moi));
        drop(vi_tri);
        self.chay.map = map_moi;
        self.chay.xem = xem_moi;
        // Mở lại file từ đĩa và để màn tự nhảy tới chữ ký mới nhất của file đó khi kiểm xong
        (self.mo_chu_ky, self.da_tu_mo_chu_ky) = (None, None);
        self.vt.quen_file();
        self.cuon_ds = true;
    }

    /// Thêm dấu mặc định cho mọi file đọc được (test không bàn tới việc đặt dấu).
    #[cfg(test)]
    pub(crate) fn them_dau_moi_file(&mut self) {
        self.vt.bo.co_dau.extend(self.ds.iter().filter(|m| !m.f.khong_doc_duoc).map(|m| m.f.duong_dan.clone()));
    }

    /// Số file (đã tick, chưa ký xong) sẽ ký.
    pub(crate) fn so_se_ky(&self) -> usize {
        self.ds.iter().filter(|m| self.se_ky(m)).count()
    }

    /// File sẽ được ký khi bấm Ký số: đã tick và đọc được. File vừa ký xong được bỏ tick sẵn (không ký lại ngoài ý
    /// muốn); người dùng tick lại, hoặc sửa dấu của nó, thì nó được ký thêm lần nữa.
    pub(crate) fn se_ky(&self, m: &MucFile) -> bool {
        m.chon && !m.f.khong_doc_duoc
    }

    /// Dấu của file đang xem vừa được sửa: nếu file này đã ký xong và đang bỏ tick thì chọn lại nó để ký lần nữa với
    /// vị trí dấu mới.
    pub(crate) fn chon_lai_file_da_ky_dang_xem(&mut self) {
        let Some(m) = self.chay.xem.and_then(|i| self.ds.get_mut(i)) else { return };
        if m.tt == TrangThaiFile::Xong && !m.chon && !m.f.khong_doc_duoc {
            (m.chon, m.tt) = (true, TrangThaiFile::Chua);
            self.bao("File này đã ký: đã chọn lại để ký thêm lần nữa với dấu vừa sửa");
        }
    }

    /// File đầu tiên (theo danh sách) sẽ ký mà chưa có dấu, kèm số file như vậy; `None` khi đủ dấu hoặc đang "Ẩn hết".
    pub(crate) fn thieu_dau(&self) -> Option<(usize, usize)> {
        if self.an_dau {
            return None;
        }
        let thieu: Vec<usize> = self.ds.iter().enumerate().filter(|(_, m)| self.se_ky(m) && !self.vt.co_dau(&m.f.duong_dan)).map(|(i, _)| i).collect();
        thieu.first().map(|&i| (i, thieu.len()))
    }

    pub(crate) fn dem(&self, loai: Loai) -> usize {
        self.ds.iter().filter(|m| m.loai() == loai).count()
    }

    /// Kiểm chữ ký đã có của từng file ở luồng nền (không kiểm thu hồi qua mạng) để lọc và tô chấm trạng thái.
    fn bat_dau_phan_nhom(&mut self) {
        let files: Vec<(usize, PathBuf, bool)> = self.ds.iter().enumerate().map(|(i, m)| (i, m.f.duong_dan.clone(), m.f.so_chu_ky > 0 && !m.f.khong_doc_duoc)).collect();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            for (i, p, co_chu_ky) in files {
                let (nhom, chu_ky) = if co_chu_ky {
                    let du_lieu = std::fs::read(&p).map_err(|e| e.to_string());
                    let kich: Vec<(f64, f64)> = du_lieu
                        .as_ref()
                        .ok()
                        .and_then(|b| crate::chuc_nang::ky_so::core::pdf::doc::PdfFile::open(b).ok()?.pages().ok())
                        .map(|trang| trang.iter().map(|t| (t.display_box().width, t.display_box().height)).collect())
                        .unwrap_or_default();
                    let kq = du_lieu.and_then(|b| verify_pdf(&b, VerifyOptions { check_revocation: false }).map_err(|e| e.message));
                    let chu_ky = kq.as_ref().map_or_else(|_| Vec::new(), |bc| {
                        bc.signatures
                            .iter()
                            .map(|c| ChuKyCu {
                                ten: c.signed_by.clone().unwrap_or_else(|| c.field_name.clone()),
                                thoi_gian: c.display_time.clone().unwrap_or_default(),
                                nhom: nhom_cua(c.verdict),
                                ket_luan: c.verdict.label(),
                                trang: c.page,
                                khung: c.placement,
                                kich_trang: c.page.and_then(|t| kich.get(t.checked_sub(1)? as usize).copied()),
                                don_vi: c.organization.clone().unwrap_or_default(),
                                noi_cap: c.issuer.clone().unwrap_or_default(),
                                nguon_gio: if c.has_timestamp { format!("Dấu thời gian · {}", c.timestamp_authority.as_deref().unwrap_or("máy chủ không rõ")) } else { "Giờ tự khai".to_owned() },
                                toan_ven: !matches!(c.verdict, crate::chuc_nang::ky_so::core::kiem_tra::Verdict::ModifiedAfterSigning | crate::chuc_nang::ky_so::core::kiem_tra::Verdict::InvalidSignature),
                            })
                            .collect()
                    });
                    (nhom_file(&kq), chu_ky)
                } else {
                    (NhomKq::KhongCoChuKy, Vec::new())
                };
                if tx.send((i, p, nhom, chu_ky)).is_err() {
                    return;
                }
            }
        });
        self.nhan_nhom = Some(rx);
    }

    fn nhan_phan_nhom(&mut self) {
        let Some(rx) = &self.nhan_nhom else { return };
        // Mỗi khung hình chỉ nhận trong một khoảng ngắn: lô lớn kiểm xong dồn dập thì giao diện vẫn mượt, phần còn
        // lại nhận ở khung sau.
        let han = std::time::Instant::now() + std::time::Duration::from_millis(8);
        while std::time::Instant::now() < han {
            match rx.try_recv() {
                Ok((i, p, nhom, chu_ky)) => {
                    // Vị trí lúc gửi thường vẫn đúng; danh sách đã đổi thì mới dò theo đường dẫn
                    let vi_tri = if self.ds.get(i).is_some_and(|m| m.f.duong_dan == p) { Some(i) } else { self.ds.iter().position(|m| m.f.duong_dan == p) };
                    if let Some(m) = vi_tri.and_then(|i| self.ds.get_mut(i)) {
                        m.nhom_ck = Some(nhom);
                        m.chu_ky = chu_ky;
                    }
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    self.nhan_nhom = None;
                    break;
                }
            }
        }
    }

    /// (số file đã kiểm chữ ký, tổng) khi luồng nền còn chạy.
    pub(crate) fn tien_do_phan_nhom(&self) -> Option<(usize, usize)> {
        self.nhan_nhom.as_ref().map(|_| (self.ds.iter().filter(|m| m.nhom_ck.is_some()).count(), self.ds.len()))
    }

    pub(crate) fn dem_nhom(&self, n: NhomKq) -> usize {
        self.ds.iter().filter(|m| m.nhom_ck == Some(n)).count()
    }

    /// Chỉ số các dòng đang hiện theo lọc chữ ký, xếp theo cột đang chọn trong từng thư mục con.
    pub(crate) fn dong_hien(&self) -> Vec<usize> {
        let mut hien: Vec<usize> = (0..self.ds.len()).filter(|&i| self.loc_ck.is_none_or(|l| self.ds[i].nhom_ck == Some(l))).collect();
        let (cot, tang) = self.sap_xep;
        if (cot, tang) != (CotSapXep::Ten, true) {
            // Thứ tự thư mục con giữ theo lần gặp đầu; chỉ xếp lại file bên trong
            let mut thu_tu_nhom: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
            for &i in &hien {
                let n = thu_tu_nhom.len();
                thu_tu_nhom.entry(self.ds[i].nhom()).or_insert(n);
            }
            let hang = |i: usize| thu_tu_nhom.get(self.ds[i].nhom()).copied().unwrap_or(0);
            hien.sort_by(|&a, &b| {
                hang(a).cmp(&hang(b)).then_with(|| {
                    let c = match cot {
                        CotSapXep::Ten => a.cmp(&b),
                        CotSapXep::SoTrang => self.ds[a].f.so_trang.cmp(&self.ds[b].f.so_trang).then(a.cmp(&b)),
                    };
                    if tang { c } else { c.reverse() }
                })
            });
        }
        hien
    }

    /// Tuỳ chọn ra theo cấu hình và thư mục đã mở.
    pub(crate) fn tuy_chon_ra(&self, che_do: OutputMode, trung: XuLyTrung) -> TuyChonRa {
        let mut goc: Vec<PathBuf> = Vec::new();
        for g in self.ds.iter().filter_map(|m| m.f.goc.clone()) {
            if !goc.contains(&g) {
                goc.push(g);
            }
        }
        TuyChonRa { che_do, trung, thu_muc_goc: goc, thu_muc_dich: self.thu_muc_dich.clone() }
    }

    /// Thư mục kết quả của lần ký gần nhất hoặc dự kiến (menu Tệp tin, nút "Mở thư mục kết quả").
    pub fn thu_muc_ket_qua(&self) -> Option<PathBuf> {
        if let Some(p) = self.chay.thu_muc_ra() {
            return Some(p);
        }
        let dau = self.ds.first()?;
        Some(thu_muc_ra_tren_cung(&dau.f.duong_dan, &self.tuy_chon_ra(self.che_do_ra, XuLyTrung::GiuCaHai)))
    }

    /// Kiểm font của cấu hình một lần cho mỗi tên font; trả lý do thiếu (nếu có).
    /// Trang mà dấu sắp đặt của file `m` đè lên một chữ ký đã có; `None` khi không đè, file chưa có dấu, hoặc đang
    /// chọn "Ẩn hết" (không in gì lên trang).
    pub(crate) fn dau_de_chu_ky(&self, m: &MucFile) -> Option<u32> {
        if self.an_dau || !self.vt.co_dau(&m.f.duong_dan) {
            return None;
        }
        let neo = self.vt.bo.neo(&m.f.duong_dan);
        let trang = neo.trang.trong(m.f.so_trang as u32);
        m.chu_ky.iter().filter(|c| c.trang == Some(trang)).find_map(|c| {
            let (k, kich) = (c.khung?, c.kich_trang?);
            let (x, y, w, h) = crate::chuc_nang::ky_so::core::lo::bo_tri_file::hop_neo(kich, &neo);
            let (x0, y0, x1, y1) = (x / kich.0, y / kich.1, (x + w) / kich.0, (y + h) / kich.1);
            (x0 < k.x_ratio + k.width_ratio && k.x_ratio < x1 && y0 < k.y_ratio + k.height_ratio && k.y_ratio < y1).then_some(trang)
        })
    }

    /// Người ký của chứng thư đang chọn (rỗng khi chưa có), để xem trước các dòng chữ của dấu.
    pub(crate) fn nguoi_xem(&self) -> thiet_ke_dau::NguoiXem {
        self.chung_thu.chung_thu_chon().map(|c| thiet_ke_dau::NguoiXem { ten: c.common_name.clone(), chuc_vu: c.title.clone(), co_quan: c.organization.clone(), email: c.email.clone() }).unwrap_or_default()
    }

    pub(crate) fn loi_font(&mut self, cfg: &CauHinhKySo) -> Option<String> {
        if self.font_da_kiem.as_ref().is_none_or(|(f, _)| *f != cfg.font) {
            let loi = crate::chuc_nang::ky_so::core::pdf::khoi_chu_ky::FontData::load(&cfg.font).err().map(|e| e.message);
            self.font_da_kiem = Some((cfg.font.clone(), loi));
        }
        self.font_da_kiem.as_ref().and_then(|(_, l)| l.clone())
    }

    /// Dòng "Gần đây" khi rời màn.
    pub fn muc_gan_day(&self) -> Option<MucGanDay> {
        let duong_dan = self.mot_file.as_ref().or(self.goc.as_ref())?;
        // Chỉ đếm các file nguồn: bản đã ký mới ra (đã nạp vào danh sách) không làm tăng mẫu số
        let nguon = || self.ds.iter().filter(|m| !self.ban_ky_moi.contains(&m.f.duong_dan));
        let tong = nguon().count() as u32;
        let (xong, loi) = (nguon().filter(|m| m.loai() == Loai::Xong).count() as u32, nguon().filter(|m| m.loai() == Loai::Loi).count() as u32);
        let tinh = if let Some(t) = self.tinh_trang_kiem_tra().filter(|_| self.tab == Tab::KiemTra || xong + loi == 0) {
            t
        } else if xong + loi > 0 {
            let chu = if loi > 0 { format!("Đã ký {xong}/{tong} file · {loi} lỗi") } else { format!("Đã ký {xong}/{tong} file") };
            TinhTrang { chu, xong, tong, loi: loi > 0 }
        } else {
            TinhTrang { chu: format!("{tong} file"), ..Default::default() }
        };
        Some(MucGanDay::moi(ChucNang::KySo, duong_dan.display().to_string(), tinh))
    }

    /// Vẽ cả màn. `cfg` = cấu hình Ký số của app; trả `true` khi đã đổi (app ghi file cấu hình).
    pub fn ve(&mut self, ui: &mut egui::Ui, cfg: &mut CauHinhKySo) -> bool {
        let ctx = ui.ctx().clone();
        // Kiểu vẽ của cả màn (làm việc, hộp thoại) theo chủ đề đang chọn
        kieu::dat_co_dien(crate::giao_dien::chu_de::la_co_dien(&ctx));
        self.che_do_ra = cfg.ra;
        self.thu_muc_dich = thu_muc_dich_cua(cfg);
        self.an_dau = cfg.hien_thi_hieu_luc() == crate::chuc_nang::ky_so::core::cau_hinh::SignatureMode::Hidden;
        let nguon = self.nguon_hien_tai(cfg);
        if std::mem::take(&mut self.can_ap_mac_dinh) {
            self.vt.ap_mac_dinh(cfg);
        }
        self.nhan_danh_sach();
        self.nhan_phan_nhom();
        self.nhan_chung_thu(&ctx, &nguon);
        self.nhan_chay(&ctx, &nguon, cfg);
        if self.nhan_ds.is_some() || self.nhan_nhom.is_some() || self.chung_thu.dang_tai() || self.chay.can_ve_lai() {
            ctx.request_repaint_after(Duration::from_millis(60));
        }
        if !self.co_hop() && !self.dang_chay() {
            if let Some(p) = ctx.input(|i| i.raw.dropped_files.first().map(|f| f.path().to_path_buf())) {
                if !self.mo_duong_dan(p) {
                    self.bao("Chỉ nhận thư mục hoặc file PDF");
                }
            }
        }
        if !self.co_hop() && !self.dang_chay() && !ctx.text_edit_focused() && !egui::Popup::is_any_open(&ctx) {
            let (mo_file, mo_thu_muc) = ctx.input(|i| (i.modifiers.command && !i.modifiers.shift && i.key_pressed(egui::Key::O), i.modifiers.command && i.modifiers.shift && i.key_pressed(egui::Key::O)));
            if mo_file {
                self.chon_file_pdf();
            } else if mo_thu_muc {
                self.chon_thu_muc();
            }
        }
        if self.dang_mo() {
            self.ve_lam_viec(ui, cfg, &nguon);
        } else {
            self.ve_man_dau(ui);
        }
        self.hop_sua_dau(&ctx, cfg, &nguon);
        self.hop_ghi_de(&ctx, cfg);
        self.hop_sua_trang(&ctx);
        self.cac_hop(&ctx, cfg, &nguon);
        if let Some((chu, t)) = &self.toast {
            if t.elapsed() < THOI_TOAST {
                man_ky::toast(&ctx, chu);
                ctx.request_repaint_after(Duration::from_millis(200));
            } else {
                self.toast = None;
            }
        }
        let doi = self.cfg_doi && !ctx.text_edit_focused();
        if doi {
            self.cfg_doi = false;
        }
        doi
    }

    /// Màn đầu D1.
    fn ve_man_dau(&mut self, ui: &mut egui::Ui) {
        let cot = self.cot_chung_thu();
        match man_dau::ve_day_du(ui, &man_dau::KY_SO, None, None, Some(&cot)) {
            Some(BamManDau::MoThuMuc) => self.chon_thu_muc(),
            Some(BamManDau::MoFile) => self.chon_file_pdf(),
            Some(BamManDau::Dan(p)) => {
                self.mo_duong_dan(p);
            }
            // "Quét lại": liệt kê lại chứng thư trên token
            Some(BamManDau::Lenh(l)) if l == man_dau::NUT_QUET_LAI => self.chung_thu.can_quet = true,
            // "Kiểm tra": chọn thư mục rồi vào thẳng tab Kiểm tra
            Some(BamManDau::Lenh(l)) if l == man_dau::NUT_KIEM_TRA => {
                self.tab = Tab::KiemTra;
                self.chon_thu_muc();
            }
            // Menu kho đám mây chỉ có ở Bóc tách
            Some(BamManDau::Lenh(_) | BamManDau::Kho(_) | BamManDau::DangNhapKho) | None => {}
        }
    }

    /// Danh sách chứng thư cho trang chính: mỗi chứng thư 3 dòng (tên · cơ quan · nguồn khoá và hạn dùng) kèm nhãn
    /// "Ký được" hoặc lý do không ký được.
    fn cot_chung_thu(&self) -> man_dau::CotPhu {
        let dong = self
            .chung_thu
            .quet
            .as_ref()
            .map(|q| {
                q.certificates
                    .iter()
                    .map(|c| {
                        let co_quan = if c.organization.is_empty() { c.issuer_common_name.clone() } else { c.organization.clone() };
                        let han = chon_chung_thu::ngay_tu_unix(c.valid_to);
                        let nguon = c.key_provider.clone().unwrap_or_else(|| "Chứng thư".to_owned());
                        man_dau::DongPhu { ten: c.common_name.clone(), phu: vec![co_quan, format!("{nguon} · hạn dùng tới {han}")], trang_thai: if !c.can_sign { "Không ký được".to_owned() } else if c.is_expired { "Hết hạn · vẫn ký được".to_owned() } else { "Ký được".to_owned() }, tot: c.can_sign }
                    })
                    .collect()
            })
            .unwrap_or_default();
        let trong = if self.chung_thu.dang_tai() || self.chung_thu.quet.is_none() { "Đang tìm chứng thư trên USB token…" } else { "Chưa thấy chứng thư nào. Cắm USB token rồi bấm Quét lại." };
        man_dau::CotPhu { tieu_de: "Danh sách chứng thư", nut: Some(man_dau::NUT_QUET_LAI), dong, trong: trong.to_owned() }
    }

    /// Đường dẫn đang mở để hiện ở ô "Đầu vào:".
    pub(crate) fn duong_dan_mo(&self) -> Option<&Path> {
        self.mot_file.as_deref().or(self.goc.as_deref())
    }
}
