//! Màn Bóc tách dữ liệu (theo prototype đã duyệt `plans/261027-1736-tach-van-ban-tu-dong/prototype-tach-van-ban.html`,
//! màn `#manBocTach`): khối đầu vào 2 dòng (Nguồn văn bản · Loại tài liệu / Mô hình đọc · Ghi ra), giới thiệu 3 bước
//! tới khi chọn đủ, rồi 2 tab Trường dữ liệu / Kết quả bóc; dòng đáy tóm tắt + nút Bắt đầu.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::Duration;

use eframe::egui::{self, Align, Color32, Layout, Margin, Rect, RichText, Sense, Stroke};

use crate::chuc_nang::boc_tach::core::loai_tai_lieu::{self, LoaiTaiLieu};
use crate::chuc_nang::boc_tach::core::mo_hinh::{LuaChon, NhaCungCap};
use crate::chung::cau_hinh::CauHinhBocTach;
use crate::giao_dien::chu_de;
use crate::giao_dien::chu_de::{CHU, CHU_MO, CHU_PHU, DO, NEN, NEN_TIEU_DE, VIEN, VIEN_NHAT, VIEN_TAB_CHON, XANH_LA};
use crate::giao_dien::dinh_dang::so_nguyen;
use crate::giao_dien::widget::{nut, nut_mau};
use crate::giao_dien::widget::{kieu_o_chon, mui_ten_chon};
use crate::giao_dien::bieu_tuong::{self as bt, BieuTuong};

pub mod cau_hinh;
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

/// Kết quả kiểm tra kết nối mô hình đang chọn.
enum KetNoi {
    /// Đang kiểm tra; xong trả danh sách model dùng được (lô: rỗng).
    Dang(LuaChon, Receiver<Result<Vec<String>, String>>),
    Xong(LuaChon, Result<(), String>),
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
}

pub struct ManBocTach {
    pub thu_muc: String,
    pub files: Vec<FilePdf>,
    quet: Option<Receiver<Result<Vec<FilePdf>, String>>>,
    loi_quet: Option<String>,
    chon_tm: Option<Receiver<Option<PathBuf>>>,
    pub ds_loai: Vec<LoaiTaiLieu>,
    pub loai: Option<usize>,
    pub ncc: Option<NhaCungCap>,
    /// Ô "Gemini theo lô" đang chọn (cùng `ncc` = Gemini).
    pub theo_lo: bool,
    ket_noi: Option<KetNoi>,
    pub tab: Tab,
    /// Thu gọn khối đầu vào (nút góc phải hàng tab).
    pub gon: bool,
    /// Màn giới thiệu (chưa đủ Nguồn + Mô hình + Loại): cột trái co lại; bấm nút ở chân dải để mở tay.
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
    pub(crate) sheet: Option<crate::chuc_nang::boc_tach::core::sheet::DongBoSheet>,
    /// Sao lưu kết quả lên trạm (Drive của Sao Mai, mỗi máy 1 thư mục) — luôn bật, ngoài cấu hình Sheet người dùng.
    pub(crate) sao_luu: Option<crate::chuc_nang::boc_tach::core::sheet::DongBoSheet>,
    pub(crate) loi_sheet: Option<String>,
    /// Khoảng tối thiểu giữa 2 lần ghi lại cả tab Sheet.
    pub(crate) khoang_sheet: std::time::Duration,
    pub(crate) tab_sheet: String,
    /// Thời gian lần chạy gần nhất (dòng đáy).
    pub(crate) thoi_gian_chay: Option<Duration>,
    /// Thời gian lượt chạy gần nhất (ms) cho tab Thông tin của bản sao lưu (luồng sao lưu đọc).
    pub(crate) ms_chay_sao_luu: std::sync::Arc<std::sync::atomic::AtomicU64>,
    /// Bấm Bắt đầu / Chạy lại: danh sách file cần chạy (xử lý sau khi vẽ, cần Cấu hình + khoá).
    yeu_cau_chay: Option<Vec<usize>>,
    /// Đã chọn sẵn mô hình ★ Mặc định (1 lần mỗi lần mở màn).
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
            loi_quet: None,
            chon_tm: None,
            ds_loai: loai_tai_lieu::doc(&loai_tai_lieu::file_mac_dinh()),
            loai: None,
            ncc: None,
            theo_lo: false,
            ket_noi: None,
            tab: Tab::Truong,
            gon: false,
            mo_trai_gt: false,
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
            sheet: None,
            sao_luu: None,
            loi_sheet: None,
            khoang_sheet: crate::chuc_nang::boc_tach::core::sheet::KHOANG_GHI,
            tab_sheet: String::new(),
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
        self.chay.is_some() || self.kq.doc_lai.is_some()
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
        } else if self.loai_chon().is_some() && self.ncc.is_some() {
            self.yeu_cau_chay = Some(ds);
        } else {
            self.ghi_chu = Some(("Chọn loại tài liệu và mô hình rồi bấm Bắt đầu.".into(), std::time::Instant::now()));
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

    /// Đủ 3 bước: có file PDF, đã chọn mô hình đọc và loại tài liệu.
    pub fn du_buoc(&self) -> [bool; 3] {
        [!self.files.is_empty(), self.ncc.is_some(), self.loai.is_some()]
    }

    fn san_sang(&self) -> bool {
        self.du_buoc().iter().all(|x| *x)
    }

    /// Số trang sẽ gửi đọc theo trang đọc của loại tài liệu.
    pub fn so_trang_doc(&self) -> usize {
        self.loai_chon().map_or(0, |l| self.files.iter().map(|f| l.trang_doc.cac_trang(f.so_trang).len()).sum())
    }

    /// Dòng Làm tiếp gần đây: số file đã có kết quả của loại đang chọn (+ số lỗi).
    pub fn muc_gan_day(&self) -> Option<crate::giao_dien::gan_day::MucGanDay> {
        use crate::giao_dien::gan_day::{so, ChucNang, MucGanDay, TinhTrang};
        use ket_qua::TrangThai;
        if self.thu_muc.trim().is_empty() || self.files.is_empty() {
            return None;
        }
        let tong = self.files.len();
        Some(match self.loai_chon() {
            Some(l) => {
                let xong = self.tt.iter().filter(|t| matches!(t, TrangThai::Xong(_))).count();
                let loi = self.tt.iter().filter(|t| matches!(t, TrangThai::Loi(_))).count();
                let mut chu = format!("{}/{} file", so(xong), so(tong));
                if loi > 0 {
                    chu += &format!(" · {loi} lỗi");
                }
                let mut m = MucGanDay::moi(ChucNang::BocTach, self.thu_muc.trim(), TinhTrang { chu, xong: (xong + loi) as u32, tong: tong as u32, loi: loi > 0 });
                m.loai = Some(l.ten.clone());
                m.kho = self.nguon.clone();
                m
            }
            None => {
                let mut m = MucGanDay::moi(ChucNang::BocTach, self.thu_muc.trim(), TinhTrang { chu: format!("{} file PDF · chưa chọn loại tài liệu", so(tong)), ..Default::default() });
                m.kho = self.nguon.clone();
                m
            }
        })
    }

    /// Mở từ Làm tiếp gần đây: thư mục + loại tài liệu (còn trong danh sách) + tab Kết quả; kết quả cũ nạp khi quét xong.
    /// `kho` = thư mục trên kho đám mây mà `thu_muc` (bộ đệm) là bản tải về: mở lại đúng nguồn kho đó.
    pub fn mo_tu_gan_day(&mut self, thu_muc: &str, loai: Option<&str>, kho: Option<&crate::chung::luu_tru_s3::kho_dang_nhap::NguonKho>, cfg: &CauHinhBocTach, ctx: &egui::Context) {
        self.mo_nguon_gan_day(kho, cfg);
        self.loai = loai.and_then(|t| self.ds_loai.iter().position(|l| l.ten == t)).or_else(|| self.loai_mac_dinh());
        if self.loai.is_some() {
            self.tab = Tab::KetQua;
        }
        self.chon_thu_muc(thu_muc.to_string(), ctx);
    }

    pub fn chon_thu_muc(&mut self, thu_muc: String, ctx: &egui::Context) {
        self.thu_muc = thu_muc;
        self.files.clear();
        self.tt.clear();
        self.loi_quet = None;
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

    fn nhan_nen(&mut self, ctx: &egui::Context) {
        if let Some(n) = &self.quet {
            match n.try_recv() {
                Ok(kq) => {
                    self.quet = None;
                    match kq {
                        Ok(ds) => self.files = ds,
                        Err(e) => self.loi_quet = Some(e),
                    }
                    self.truong.dat_lai_file();
                    self.kq.i_xem = 0;
                    self.nap_ket_qua();
                    self.ap_cho_tu_scan();
                }
                Err(TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(100)),
                Err(TryRecvError::Disconnected) => self.quet = None,
            }
        }
        if let Some(n) = &self.chon_tm {
            match n.try_recv() {
                Ok(kq) => {
                    self.chon_tm = None;
                    // Hộp chọn thư mục (luồng riêng trên Windows) trả về lúc đang chạy: bỏ qua, không đổi danh sách file giữa chừng
                    if let Some(p) = kq.filter(|_| !self.dang_chay()) {
                        self.chon_thu_muc(p.display().to_string(), ctx);
                    }
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => self.chon_tm = None,
            }
        }
    }

    /// Nhận kết quả Kiểm tra kết nối; model đang chọn không còn trên máy chủ (ngừng hoạt động) thì tự đổi sang model
    /// dùng được và báo. Trả `true` khi đã đổi model (cần ghi Cấu hình).
    fn nhan_ket_noi(&mut self, ctx: &egui::Context, cfg: &mut CauHinhBocTach) -> bool {
        let Some(KetNoi::Dang(c, nhan)) = &self.ket_noi else { return false };
        let c = *c;
        let kq = match nhan.try_recv() {
            Ok(kq) => kq,
            Err(TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(100));
                return false;
            }
            Err(TryRecvError::Disconnected) => {
                self.ket_noi = None;
                return false;
            }
        };
        let mut doi = false;
        if let (false, Ok(ds)) = (c.lo, &kq) {
            let m = cfg.mo_hinh_mut(c.ncc);
            if let Some(moi) = crate::chuc_nang::boc_tach::core::mo_hinh::model_thay_the(&m.model, ds) {
                let cu = std::mem::replace(&mut m.model, moi.clone());
                doi = true;
                if !cu.trim().is_empty() {
                    self.thong_bao_ngan(&format!("Model {} không còn trên máy chủ — đã chuyển sang {moi}", cu.trim()));
                }
            }
        }
        self.ket_noi = Some(KetNoi::Xong(c, kq.map(|_| ())));
        doi
    }

    /// Ô Mô hình đọc đang chọn (nhà cung cấp + cách gửi).
    pub(crate) fn lua_chon(&self) -> Option<LuaChon> {
        self.ncc.map(|ncc| LuaChon { ncc, lo: self.theo_lo && ncc == NhaCungCap::Gemini })
    }

    pub(crate) fn dat_lua_chon(&mut self, c: Option<LuaChon>) {
        self.ncc = c.map(|c| c.ncc);
        self.theo_lo = c.is_some_and(|c| c.lo);
    }

    /// Các ô đã khai đủ ở Cấu hình; ★ Mặc định đứng đầu.
    fn ds_lua_chon(cfg: &CauHinhBocTach, khoa: &BTreeMap<String, String>) -> Vec<LuaChon> {
        let mut ds: Vec<LuaChon> = LuaChon::TAT_CA.into_iter().filter(|c| cfg.da_cai_chon(*c, khoa.get(c.ncc.ma()).map_or("", String::as_str))).collect();
        ds.sort_by_key(|c| Some(*c) != cfg.lua_chon_mac_dinh());
        ds
    }

    /// Kiểm tra kết nối: gửi luôn = lấy danh sách model; theo lô = thử quyền service account trên bucket / Vertex và gọi thử model lô.
    fn kiem_tra_ket_noi(&mut self, ctx: &egui::Context, cfg: &CauHinhBocTach, khoa: &BTreeMap<String, String>) {
        let Some(c) = self.lua_chon() else { return };
        let (gui, nhan) = mpsc::channel();
        let ctx = ctx.clone();
        if c.lo {
            let (cfg_lo, model) = (cfg.cau_hinh_lo(), cfg.model_lo());
            std::thread::spawn(move || {
                let _ = gui.send(crate::chuc_nang::boc_tach::core::lo_vertex::kiem_tra(&cfg_lo, &model).map(|_| Vec::new()));
                ctx.request_repaint();
            });
        } else {
            let kn = cfg.ket_noi(c.ncc, khoa.get(c.ncc.ma()).map_or("", String::as_str));
            std::thread::spawn(move || {
                let _ = gui.send(kn.liet_ke_model().map_err(|e| e.to_string()));
                ctx.request_repaint();
            });
        }
        self.ket_noi = Some(KetNoi::Dang(c, nhan));
    }

    pub fn ve(&mut self, ui: &mut egui::Ui, cfg: &mut CauHinhBocTach, khoa: &BTreeMap<String, String>) -> bool {
        let ctx = ui.ctx().clone();
        if !std::mem::replace(&mut self.da_mac_dinh, true) {
            let c = cfg.lua_chon_mac_dinh().filter(|c| cfg.da_cai_chon(*c, khoa.get(c.ncc.ma()).map_or("", String::as_str)));
            self.dat_lua_chon(c);
        }
        // Kho đã đăng xuất ở Cấu hình: về nguồn Máy tính
        if self.nguon.is_some() && self.nguon_dang_dung(cfg).is_none() {
            self.nguon = None;
        }
        self.la_kho = self.nguon.is_some();
        self.nhan_nen(&ctx);
        self.nhan_dong_bo(&ctx);
        self.nhan_len_bucket(&ctx, cfg);
        self.nhan_chay(&ctx, cfg);
        self.nhan_lo(&ctx, cfg, khoa);
        self.nhan_doc_lai(&ctx, cfg, khoa);
        self.nop_sheet();
        let mut cfg_doi = self.nhan_ket_noi(&ctx, cfg);
        if self.man_dau() {
            crate::giao_dien::man_dau::dat_kho_nguon_khac(&ctx, cfg.kho.iter().map(|k| k.ten.clone()).collect());
            let bam = crate::giao_dien::man_dau::ve(ui, &crate::giao_dien::man_dau::BOC_TACH);
            self.xu_ly_man_dau(bam, cfg, &ctx);
        } else {
            let bk = crate::giao_dien::bang_kieu::bang(&ctx);
            if bk.la_red_hat {
                let khung = egui::Frame::new().fill(bk.nen).inner_margin(Margin::same(bk.khe as i8));
                egui::CentralPanel::default().frame(khung).show(ui, |ui| cfg_doi = self.ve_lam_viec_rh(ui, cfg, khoa));
            } else {
                let margin = Margin { left: 12, right: 12, top: 8, bottom: 0 };
                egui::CentralPanel::default().frame(egui::Frame::new().fill(NEN).inner_margin(margin)).show(ui, |ui| cfg_doi = self.ve_lam_viec(ui, cfg, khoa));
            }
        }
        if let Some(ds) = self.yeu_cau_chay.take() {
            self.bat_dau(ds, cfg, khoa, &ctx);
        }
        self.cac_hop(&ctx, cfg);
        cfg_doi |= self.xu_ly_noi_ket_qua(cfg);
        cfg_doi |= self.ve_hop_kho(&ctx, cfg);
        self.ve_ghi_chu(&ctx);
        if let Some(h) = &mut self.hop_license {
            use crate::giao_dien::hop_license::KetQuaHop;
            match h.ve(&ctx, &self.license) {
                KetQuaHop::Mo => {}
                KetQuaHop::Dong => {
                    self.hop_license = None;
                    self.cho_chay = None;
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

    /// Màn đầu: chưa có thư mục, danh sách file, lượt quét hay lượt chạy nào (trạng thái đã chốt, không xét chữ đang gõ).
    pub(crate) fn man_dau(&self) -> bool {
        self.thu_muc.trim().is_empty() && !self.dang_go && self.files.is_empty() && self.quet.is_none() && !self.dang_chay() && !self.la_kho && self.dong_bo.is_none()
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

    fn xu_ly_man_dau(&mut self, bam: Option<crate::giao_dien::man_dau::BamManDau>, cfg: &CauHinhBocTach, ctx: &egui::Context) {
        use crate::giao_dien::man_dau::BamManDau;
        match bam {
            Some(BamManDau::Kho(i)) => {
                if let Some(ma) = cfg.kho.get(i).map(|k| k.ma.clone()) {
                    self.mo_hop_duyet(cfg, &ma);
                }
            }
            Some(BamManDau::DangNhapKho) => self.mo_hop_dang_nhap(),
            Some(BamManDau::MoThuMuc) if self.chon_tm.is_none() => self.chon_tm = Some(crate::giao_dien::chon_thu_muc::chon_thu_muc_nen(&self.thu_muc, ctx)),
            Some(BamManDau::Dan(p)) => {
                self.mo_duong_dan(p, ctx);
            }
            _ => {}
        }
    }

    /// Khung làm việc: 2 dòng đầu vào, tab Trường / Kết quả, dòng đáy. Trả `true` khi đổi tuỳ chọn cần ghi Cấu hình.
    fn ve_lam_viec(&mut self, ui: &mut egui::Ui, cfg: &mut CauHinhBocTach, khoa: &BTreeMap<String, String>) -> bool {
        let mut cfg_doi = false;
        if !self.gon {
            // Đang chạy: khoá khối đầu vào (đổi nguồn / loại / mô hình giữa chừng làm sai kết quả)
            let khoa_vao = self.dang_chay();
            ui.add_enabled_ui(!khoa_vao, |ui| cfg_doi |= self.hai_dong_dau_vao(ui, cfg, khoa));
            ui.add_space(8.0);
        }
        egui::Panel::bottom("bt_day").frame(egui::Frame::new().fill(NEN).inner_margin(Margin { left: 0, right: 0, top: 8, bottom: 8 })).show(ui, |ui| self.dong_day(ui, cfg));
        egui::CentralPanel::default().frame(egui::Frame::new().fill(Color32::WHITE).stroke(Stroke::new(1.0, VIEN)).inner_margin(1)).show(ui, |ui| {
            self.thanh_tab(ui);
            ui.add_space(-ui.spacing().item_spacing.y);
            if !self.san_sang() {
                self.gioi_thieu(ui);
                return;
            }
            match self.tab {
                Tab::Truong => truong::ve(self, ui, cfg, khoa),
                Tab::KetQua => ket_qua::ve(self, ui, cfg, khoa),
            }
        });
        cfg_doi
    }

    /// Màn giới thiệu khi chưa chọn đủ: cột trái trống như prototype, 3 bước (bước xong có dấu ✓).
    fn gioi_thieu(&mut self, ui: &mut egui::Ui) {
        let mut gon = !self.mo_trai_gt;
        let rong = if gon { crate::giao_dien::cot_trai::RONG_GON } else { 300.0 };
        egui::Panel::left(if gon { "bt_trai_gt_gon" } else { "bt_trai_gt" }).exact_size(rong).resizable(false).frame(egui::Frame::new().fill(Color32::WHITE)).show(ui, |ui| {
            crate::giao_dien::cot_trai::day(ui, "bt_day_gt", &mut String::new(), "", &mut gon);
        });
        self.mo_trai_gt = !gon;
        let r = ui.available_rect_before_wrap();
        ui.painter().vline(r.left() - 0.5, r.y_range(), Stroke::new(1.0, VIEN_NHAT));
        egui::CentralPanel::default().frame(egui::Frame::new().fill(Color32::WHITE)).show(ui, |ui| {
            match crate::giao_dien::gioi_thieu::ve_trang_thai(ui, &crate::giao_dien::gioi_thieu::BOC_TACH, None, self.du_buoc()) {
                Some(crate::giao_dien::gioi_thieu::Bam::Chon) if self.chon_tm.is_none() => self.chon_tm = Some(crate::giao_dien::chon_thu_muc::chon_thu_muc_nen(&self.thu_muc, ui.ctx())),
                Some(crate::giao_dien::gioi_thieu::Bam::MoHinh) => self.mo_o = Some("bt_mo_hinh"),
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

    /// 2 dòng đầu vào; trả `true` khi đổi tuỳ chọn cần ghi Cấu hình (ô Google Sheet).
    fn hai_dong_dau_vao(&mut self, ui: &mut egui::Ui, cfg: &mut CauHinhBocTach, khoa: &BTreeMap<String, String>) -> bool {
        let khe = ui.spacing().item_spacing.x;
        let mut cfg_doi = false;
        let rong_giua = |ui: &egui::Ui| ui.available_width() - crate::giao_dien::widget::RONG_NUT - rong_khoi_phai() - 3.0 * khe - 13.0;
        ui.horizontal(|ui| {
            let nhan = Self::nhan_co_dinh(ui, "Nguồn văn bản:");
            ui.scope(|ui| {
                kieu_o_chon(ui, Color32::WHITE, VIEN);
                // Chữ dài (tên kho) cắt "…" trong ô, không nở ô đẩy cả hàng tràn mép phải
                ui.set_max_width(rong_nguon());
                egui::ComboBox::from_id_salt("bt_nguon")
                    .icon(mui_ten_chon)
                    .truncate()
                    .width(rong_nguon())
                    .selected_text(self.ten_nguon(cfg))
                    .show_ui(ui, |ui| self.menu_nguon(ui, cfg))
                    .response
                    .labelled_by(nhan.id);
            });
            // Bề rộng còn lại đã trừ ô Máy tính → ô đường dẫn kết thúc thẳng ô Mô hình đọc dòng dưới
            let w = rong_giua(ui);
            if self.la_kho {
                // Nguồn kho: gõ `s3://bucket/thư-mục` + Enter, hoặc "Đổi…" ngay sau ô
                let co_doi = self.co_nut_doi_kho(cfg);
                let rong_doi = if co_doi { 58.0 + khe } else { 0.0 };
                let cao = ui.spacing().interact_size.y.max(chu_de::khung(26.0));
                let (r, _) = ui.allocate_exact_size(egui::vec2(w - rong_doi, cao), Sense::hover());
                let o_doi = co_doi.then(|| ui.allocate_exact_size(egui::vec2(58.0, cao), Sense::hover()).0);
                self.o_duong_dan_kho(ui, cfg, false, r, o_doi, Some(nhan.id));
                let dang = self.dang_dong_bo();
                if ui.add_enabled(!self.dang_chay(), nut(if dang { "Dừng" } else { "Đồng bộ" })).on_hover_text("Tải PDF mới / đã đổi từ kho về máy rồi mở như thư mục").clicked() {
                    self.bam_dong_bo(cfg, ui.ctx());
                }
            } else {
                let r = ui.add(egui::TextEdit::singleline(&mut self.thu_muc).hint_text("Chọn thư mục PDF (gồm cả thư mục con)").desired_width(w).margin(Margin { left: 8, ..crate::giao_dien::widget::LE_O_CO_NUT_XOA }));
                self.dang_go = r.has_focus();
                if !self.thu_muc.is_empty() && crate::giao_dien::widget::nut_xoa_trong_o(ui, r.rect, "Xoá đường dẫn") {
                    self.dang_go = false;
                    r.surrender_focus();
                    self.chon_thu_muc(String::new(), ui.ctx());
                }
                if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    let tm = self.thu_muc.clone();
                    self.chon_thu_muc(tm, ui.ctx());
                }
                if ui.add_enabled(self.chon_tm.is_none(), nut("Chọn")).clicked() {
                    self.chon_tm = Some(crate::giao_dien::chon_thu_muc::chon_thu_muc_nen(&self.thu_muc, ui.ctx()));
                }
            }
            ui.add_space(10.0);
            ui.allocate_ui_with_layout(egui::vec2(rong_khoi_phai(), chu_de::khung(26.0)), Layout::left_to_right(Align::Center), |ui| {
                let mut chon = None;
                // Cột nhãn chung 2 dòng khối phải: "Loại tài liệu" / "Ghi ra" thẳng mép trái, ô chọn và ô tick Excel cùng 1 cột
                nhan_khoi_phai(ui, "Loại tài liệu").on_hover_text("Mỗi loại tài liệu có bộ trường, mô tả, chuẩn hoá và trang đọc riêng");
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
            Self::nhan_co_dinh(ui, "Mô hình đọc:");
            let w = rong_giua(ui);
            let ds = Self::ds_lua_chon(cfg, khoa);
            let mut chon = None;
            let mut mo_ch = false;
            let o = ui.scope(|ui| {
                kieu_o_chon(ui, Color32::WHITE, VIEN);
                let hien = self.lua_chon().map_or_else(|| RichText::new("— Chọn mô hình bóc tách —"), |c| RichText::new(cau_hinh::ten_mo_hinh(cfg, c)));
                // Như ô Mẫu mục lục: không vẽ mũi tên (bấm cả ô mở danh sách), đuôi ô dành cho trạng thái + ⓧ.
                // ComboBox vẽ hẹp hơn ô chữ cùng tham số ~2 px (đo trên ảnh chụp) → bù để thẳng ô đường dẫn dòng trên
                ui.set_max_width(w + 1.0);
                let ph = egui::ComboBox::from_id_salt("bt_mo_hinh").icon(|_, _, _, _| {}).truncate().width(w + 1.0).selected_text(hien).show_ui(ui, |ui| {
                    for c in &ds {
                        if ui.selectable_label(self.lua_chon() == Some(*c), cau_hinh::ten_mo_hinh(cfg, *c)).clicked() {
                            chon = Some(*c);
                        }
                    }
                    if ds.is_empty() {
                        ui.label(RichText::new("Chưa khai mô hình nào").color(CHU_MO));
                    }
                    ui.separator();
                    if ui.selectable_label(false, "Cấu hình mô hình…").clicked() {
                        mo_ch = true;
                    }
                });
                ph.response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, "Mô hình đọc"));
                if self.mo_o == Some("bt_mo_hinh") {
                    self.mo_o = None;
                    egui::Popup::open_id(ui.ctx(), ph.response.id.with("popup"));
                }
                ph.response.rect
            });
            let o = o.inner;
            if self.ncc.is_some() && crate::giao_dien::widget::nut_xoa_trong_o(ui, o, "Bỏ chọn mô hình") {
                self.dat_lua_chon(None);
                self.ket_noi = None;
                self.truong.bo_ket_qua_thu();
            }
            // Trạng thái kết nối trong ô, trước ⓧ
            if let Some(KetNoi::Xong(c, kq)) = &self.ket_noi {
                if Some(*c) == self.lua_chon() {
                    let (chu, mau) = match kq {
                        Ok(()) => ("Đã kết nối".to_string(), XANH_LA),
                        Err(_) => ("Lỗi kết nối".to_string(), DO),
                    };
                    let f = egui::FontId::proportional(chu_de::co(12.0));
                    let g = ui.painter().layout_no_wrap(chu, f, mau);
                    let x = o.right() - 30.0 - g.size().x;
                    ui.painter().circle_filled(egui::pos2(x - 8.0, o.center().y), 3.5, mau);
                    let r = Rect::from_min_size(egui::pos2(x, o.center().y - g.size().y / 2.0), g.size());
                    ui.painter().galley(r.min, g, mau);
                    if let Err(e) = kq {
                        ui.interact(r, ui.scope_id().with("bt_loi_kn"), Sense::hover()).on_hover_text(e);
                    }
                }
            }
            if let Some(c) = chon {
                if self.lua_chon() != Some(c) {
                    self.dat_lua_chon(Some(c));
                    self.truong.bo_ket_qua_thu();
                }
                // Bấm chọn mô hình: tự kiểm tra kết nối, model cũ đã ngừng thì đổi sang model dùng được
                self.kiem_tra_ket_noi(ui.ctx(), cfg, khoa);
            }
            if mo_ch {
                self.mo_cau_hinh = true;
            }
            let dang = matches!(self.ket_noi, Some(KetNoi::Dang(..)));
            if ui.add_enabled(self.ncc.is_some() && !dang, nut(if dang { "Đang thử…" } else { "Kiểm tra" })).on_hover_text("Kiểm tra kết nối tới mô hình đọc").on_disabled_hover_text("Chọn mô hình đọc trước").clicked() {
                self.kiem_tra_ket_noi(ui.ctx(), cfg, khoa);
            }
            ui.add_space(10.0);
            ui.allocate_ui_with_layout(egui::vec2(rong_khoi_phai(), chu_de::khung(26.0)), Layout::left_to_right(Align::Center), |ui| {
                nhan_khoi_phai(ui, "Ghi ra");
                let mut excel = true;
                ui.add_enabled_ui(false, |ui| crate::giao_dien::khung_hop::o_tick(ui, &mut excel, "Excel")).response.on_disabled_hover_text("File Excel luôn được tạo");
                ui.add_space(14.0);
                if crate::giao_dien::khung_hop::o_tick(ui, &mut cfg.ghi_sheet, "Google Sheet").changed() {
                    cfg_doi = true;
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let co_link = !cfg.sheet_link.trim().is_empty();
                    let l = ui.add_enabled(co_link, egui::Label::new(RichText::new("Mở Sheet").color(CHU)).sense(Sense::click()));
                    if co_link && l.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if l.on_disabled_hover_text("Nhập link Google Sheet ở Cấu hình › Bóc tách › Ghi kết quả").clicked() {
                        ui.ctx().open_url(egui::OpenUrl::new_tab(cfg.sheet_link.trim()));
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
            job.append("Đang tìm file PDF…", 0.0, c.thuong.clone());
        } else if let Some(e) = &self.loi_quet {
            job.append(e, 0.0, c.loi.clone());
        } else if !self.files.is_empty() {
            job.append("File PDF: ", 0.0, c.thuong.clone());
            job.append(&so_nguyen(self.files.len()), 0.0, c.dam.clone());
            if self.loai.is_some() {
                let trang = self.so_trang_doc();
                job.append(" · Trang sẽ đọc: ", 0.0, c.thuong.clone());
                job.append(&so_nguyen(trang), 0.0, c.dam.clone());
                if self.lo_bat() {
                    job.append(" · Gửi theo lô: kết quả về trong vài phút tới 24 giờ", 0.0, c.thuong.clone());
                } else if let Some(n) = self.ncc {
                    let ss = cfg.song_song_chay(n).max(1);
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
    fn nut_chay_hien_tai(&self) -> (ket_qua::NutChay, String, String, bool, Vec<usize>) {
        let san_sang = self.san_sang();
        let hien = if san_sang { self.hien() } else { vec![] };
        let nut = ket_qua::nut_chay(&self.tt, self.kq.loc.trim().is_empty(), hien.len());
        let (chu, goi_y) = match nut {
            _ if !san_sang => ("Bắt đầu".to_string(), "Chọn nguồn văn bản, mô hình đọc và loại tài liệu trước".to_string()),
            ket_qua::NutChay::BatDau => ("Bắt đầu".into(), "Đọc mọi file PDF trong thư mục".into()),
            ket_qua::NutChay::TiepTuc(n) => (format!("Tiếp tục ({n})"), format!("Chỉ đọc {n} file chưa có kết quả — file đã đọc giữ nguyên, không đọc lại")),
            ket_qua::NutChay::ChayLaiTatCa => ("Chạy lại tất cả".into(), "Mọi file đã có kết quả — đọc lại cả thư mục (hỏi xác nhận trước)".into()),
            ket_qua::NutChay::ChayLaiLoc(k) => (format!("Chạy lại ({k})"), format!("Đọc lại {k} file đang hiện theo bộ lọc")),
        };
        // Gọi theo lô: nút gửi lô thay vì đọc ngay
        let (chu, goi_y) = if san_sang && self.lo_bat() {
            let chu = match nut {
                ket_qua::NutChay::TiepTuc(k) | ket_qua::NutChay::ChayLaiLoc(k) => format!("Gửi lô ({k})"),
                _ => "Gửi lô".into(),
            };
            (chu, format!("{goi_y} — gửi theo lô Vertex: rẻ ~50%, kết quả về trong vài phút tới 24 giờ, app tự nhận khi xong (đổi ở ô Mô hình đọc)"))
        } else {
            (chu, goi_y)
        };
        let bat = san_sang && !hien.is_empty() && self.kq.doc_lai.is_none();
        (nut, chu, goi_y, bat, hien)
    }

    /// Bấm nút chạy chính. `xac_nhan` (mẫu Red Hat): hỏi trước, trừ "Chạy lại tất cả" vốn đã có hộp riêng; Cổ điển chạy ngay.
    fn bam_nut_chay(&mut self, nut: ket_qua::NutChay, hien: Vec<usize>, xac_nhan: bool) {
        match nut {
            ket_qua::NutChay::ChayLaiTatCa => self.hop = Some(Hop::XacNhanChayLai),
            _ => {
                let ds = if let ket_qua::NutChay::TiepTuc(_) = nut { ket_qua::chi_so_chua_doc(&self.tt) } else { hien };
                if xac_nhan {
                    self.hop = Some(Hop::XacNhanChay(ds, nut));
                } else {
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
            if !job.text.is_empty() {
                let (r, _) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), Sense::hover());
                bt::ve(ui.painter(), r, BieuTuong::ThongTin, CHU_PHU);
                ui.label(job);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if let Some(c) = &self.chay {
                    let dung = c.dung.load(std::sync::atomic::Ordering::Relaxed);
                    if ui.add_enabled(!dung, nut_mau(if dung { "Đang dừng…" } else { "Dừng" }, DO).min_size(egui::vec2(chu_de::khung(130.0), chu_de::khung(28.0)))).on_hover_text("Dừng sau file đang đọc").clicked() {
                        c.dung();
                    }
                    if !dung {
                        ui.add_space(8.0);
                        ket_qua::nut_nhip(ui, &c.nhip);
                    }
                    return;
                }
                if self.nut_lo(ui, cfg) {
                    return;
                }
                let (nut, chu, goi_y, bat, hien) = self.nut_chay_hien_tai();
                if ui.add_enabled(bat, nut_mau(&chu, if bat { XANH_LA } else { NUT_TAT }).min_size(egui::vec2(chu_de::khung(130.0), chu_de::khung(28.0)))).on_hover_text(&goi_y).on_disabled_hover_text(&goi_y).clicked() {
                    self.bam_nut_chay(nut, hien, false);
                }
                // Còn file chưa đọc: "Chạy lại tất cả" là nút phụ, vẫn phải xác nhận
                if bat && matches!(nut, ket_qua::NutChay::TiepTuc(_)) && ui.add(egui::Button::new("Chạy lại tất cả").min_size(egui::vec2(chu_de::khung(0.0), chu_de::khung(28.0)))).on_hover_text("Đọc lại cả thư mục, kể cả file đã có kết quả (hỏi xác nhận trước)").clicked() {
                    self.hop = Some(Hop::XacNhanChayLai);
                }
            });
        });
    }

    fn cac_hop(&mut self, ctx: &egui::Context, cfg: &CauHinhBocTach) {
        if let Some(t) = &self.tong_ket {
            match ket_qua::ve_tong_ket_theo_giao_dien(ctx, t, &cfg.sheet_link) {
                Some(ket_qua::ViecTongKet::XemLoi) => {
                    self.tong_ket = None;
                    self.tab = Tab::KetQua;
                    self.kq.loc = "lỗi".into();
                }
                Some(ket_qua::ViecTongKet::ChayLaiLoi) => {
                    self.tong_ket = None;
                    self.tab = Tab::KetQua;
                    // Đọc lại đúng các file lỗi; kết quả tốt cũ của file nào cũng không bị mất nếu lại lỗi
                    self.yeu_cau_chay = Some(ket_qua::chi_so_loi(&self.tt));
                }
                Some(ket_qua::ViecTongKet::Dong) => self.tong_ket = None,
                None => {}
            }
        }
        self.hop_dang_chay_rh(ctx);
        // Đang chạy: không áp thay đổi loại tài liệu (đóng popup nếu đang mở)
        if self.dang_chay() && matches!(self.hop, Some(Hop::Sua(_) | Hop::XacNhanXoa(_) | Hop::LuuMoi(..) | Hop::XacNhanChayLai | Hop::XacNhanChay(..))) {
            self.hop = None;
        }
        let la_red_hat = crate::giao_dien::bang_kieu::bang(ctx).la_red_hat;
        let lua_chon = self.lua_chon();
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
                    self.ds_loai[b.chi_so] = b.ket_qua();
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
            Hop::XacNhanChayLai => {
                let tong = self.files.len();
                let da_co = (0..tong).filter(|&i| !matches!(self.tt.get(i), Some(ket_qua::TrangThai::Cho) | None)).count();
                let tra_loi = if la_red_hat { ket_qua::hop_xac_nhan_chay(ctx, &ket_qua::ThongTinChay { thu_muc: &self.thu_muc, files: &self.files, loai: self.loai.and_then(|i| self.ds_loai.get(i)), ncc: lua_chon, cfg }, &(0..tong).collect::<Vec<_>>(), ket_qua::NutChay::ChayLaiTatCa, da_co) } else { hop_loai::ve_xn_chay_lai(ctx, tong, da_co) };
                match tra_loi {
                    Some(true) => {
                        self.yeu_cau_chay = Some((0..tong).collect());
                        dong = true;
                    }
                    Some(false) => dong = true,
                    None => {}
                }
            }
            Hop::XacNhanChay(ds, nut) => match ket_qua::hop_xac_nhan_chay(ctx, &ket_qua::ThongTinChay { thu_muc: &self.thu_muc, files: &self.files, loai: self.loai.and_then(|i| self.ds_loai.get(i)), ncc: lua_chon, cfg }, ds, *nut, 0) {
                Some(true) => {
                    self.yeu_cau_chay = Some(std::mem::take(ds));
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
        man.chon_thu_muc(tm.display().to_string(), &ctx);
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
            BanGhi { file: file.into(), loai: loai.clone(), so_trang: 2, gia_tri, loi: None, sua: vec![], canh_bao: None, giay: 0.0, token_vao: 0, token_ra: 0, tho: vec![], luc: 1, id }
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

    fn man_da_quet(files: &[&str], loai: Option<usize>, ncc: Option<NhaCungCap>) -> ManBocTach {
        ManBocTach { files: files.iter().map(|p| file_pdf(p)).collect(), loai, ncc, ..Default::default() }
    }

    #[test]
    fn tu_scan_da_chon_loai_va_mo_hinh_thi_chay_dung_cac_file_moi() {
        let mut m = man_da_quet(&["/d/a.pdf", "/d/b.pdf", "/d/c.pdf", "/d/d.pdf"], Some(0), Some(NhaCungCap::Gemini));
        m.cho_tu_scan = vec![PathBuf::from("/d/c.pdf"), PathBuf::from("/d/d.pdf")];
        m.ap_cho_tu_scan();
        assert_eq!(m.yeu_cau_chay, Some(vec![2, 3]));
        assert!(m.cho_tu_scan.is_empty() && m.ghi_chu.is_none());
    }

    #[test]
    fn tu_scan_chua_chon_loai_hoac_mo_hinh_thi_nhac_va_khong_chay() {
        for (loai, ncc) in [(None, Some(NhaCungCap::Gemini)), (Some(0), None), (None, None)] {
            let mut m = man_da_quet(&["/d/a.pdf", "/d/b.pdf"], loai, ncc);
            m.cho_tu_scan = vec![PathBuf::from("/d/b.pdf")];
            m.ap_cho_tu_scan();
            assert!(m.yeu_cau_chay.is_none(), "không tự chạy khi chưa chọn đủ");
            assert_eq!(m.ghi_chu.as_ref().map(|g| g.0.as_str()), Some("Chọn loại tài liệu và mô hình rồi bấm Bắt đầu."));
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
    fn trang_se_doc_theo_loai() {
        let mut m = ManBocTach { ds_loai: loai_tai_lieu::co_san(), ..Default::default() };
        m.files = [1, 4, 2].iter().map(|&n| FilePdf { duong_dan: PathBuf::new(), ten: String::new(), so_trang: n, id: None }).collect();
        let chon_san = m.loai_mac_dinh();
        assert_eq!(m.loai, chon_san, "mặc định chọn sẵn loại");
        assert_eq!(m.loai_chon().map(|l| l.ten.as_str()), Some("Văn bản hành chính"), "mặc định chọn sẵn Văn bản hành chính");
        assert_eq!(m.so_trang_doc(), 1 + 2 + 2, "chọn sẵn Văn bản hành chính → đọc đầu + cuối");
        m.loai = None;
        assert_eq!(m.so_trang_doc(), 0, "chưa chọn loại");
        assert_eq!(m.du_buoc(), [true, false, false]);
        m.loai = Some(0);
        assert_eq!(m.so_trang_doc(), 1 + 2 + 2, "đầu + cuối");
        m.loai = Some(2);
        assert_eq!(m.so_trang_doc(), 7, "hợp đồng đọc mọi trang");
        assert_eq!(m.du_buoc(), [true, false, true]);
    }
}
