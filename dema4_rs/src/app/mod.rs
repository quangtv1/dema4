//! Giao diện đếm trang A4, tông xám như bản Python (dema4.py):
//! hàng chọn thư mục, hàng hệ số, dòng tóm tắt, bộ lọc theo khổ, bảng từng trang và thanh tiến độ.


pub(crate) mod gan_day;
pub(crate) mod gioi_thieu;
pub(crate) mod logo_chuc_nang;
pub(crate) mod phien;
pub(crate) mod trang_chu;
pub(crate) mod tro_giup;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui::{self, Align, Color32, CornerRadius, Layout, Margin, RichText, Stroke, TextStyle};
use egui_extras::{Column, TableBuilder};

use crate::dem_pdf::{self, KetQuaDem, SuKien, KHO};

const TIEU_DE: &str = "Đếm trang A4 (Giải pháp số Sao Mai)";
/// Số sự kiện xử lý tối đa mỗi khung hình để giao diện không bị đơ khi đếm nhanh
const SU_KIEN_MOI_KHUNG: usize = 20_000;
pub(crate) const RONG_NUT: f32 = 80.0;
/// Dòng báo công khai ở góc dưới khi có cấu hình Telegram; chỉ đổi sang chữ đỏ khi gửi lỗi
const THONG_BAO_THONG_KE: &str = "Thông tin đếm thư mục đã được ghi lại";
/// Số cột của bảng chi tiết
const SO_COT: usize = 10;

// Bảng màu xám kiểu Windows cổ điển; chỉ nút Đếm/Dừng và chữ cảnh báo có màu
pub(crate) const NEN: Color32 = Color32::from_rgb(0xF0, 0xF0, 0xF0);
pub(crate) const VIEN: Color32 = Color32::from_rgb(0xAD, 0xAD, 0xAD);
pub(crate) const VIEN_NHAT: Color32 = Color32::from_rgb(0xD4, 0xD4, 0xD4);
const NUT: Color32 = Color32::from_rgb(0xE1, 0xE1, 0xE1);
pub(crate) const NUT_HOVER: Color32 = Color32::from_rgb(0xE5, 0xF1, 0xFB);
pub(crate) const CHU: Color32 = Color32::from_rgb(0x1A, 0x1A, 0x1A);
pub(crate) const CHU_PHU: Color32 = Color32::from_rgb(0x60, 0x60, 0x60);
pub(crate) const XANH_LA: Color32 = Color32::from_rgb(0x00, 0x80, 0x00);
pub(crate) const DO: Color32 = Color32::from_rgb(0xC4, 0x2B, 0x1C);
const DO_SAM: Color32 = Color32::from_rgb(0xA0, 0x10, 0x10);
pub(crate) const CHU_MO: Color32 = Color32::from_rgb(0xA8, 0xA8, 0xA8);
/// Màu phần đã chạy của thanh tiến độ (xanh nhạt cho dễ nhìn)
pub(crate) const XAM_TIEN_DO: Color32 = Color32::from_rgb(0xA8, 0xD1, 0xF5);
pub(crate) const XANH_COBALT: Color32 = Color32::from_rgb(0x00, 0x47, 0xAB);

/// Kiểu vẽ wgpu được dò lúc mở app. Windows: chỉ DirectX 12 (+ OpenGL dự phòng), **không dò Vulkan** — driver
/// Vulkan Intel cũ (`igvk64.dll` 31.0.101.x) crash cả tiến trình (0xC0000005) ngay khi wgpu liệt kê adapter,
/// không bắt được như lỗi thường. Biến môi trường `WGPU_BACKEND` (vd `vulkan`, `gl`) vẫn ghi đè để chẩn đoán.
fn backend_wgpu(windows: bool, bien_moi_truong: Option<&str>) -> eframe::wgpu::Backends {
    use eframe::wgpu::Backends;
    match bien_moi_truong.map(str::trim).filter(|s| !s.is_empty()) {
        Some(ds) => Backends::from_comma_list(ds),
        None if windows => Backends::DX12 | Backends::GL,
        None => Backends::PRIMARY | Backends::GL,
    }
}

fn cau_hinh_wgpu() -> eframe::egui_wgpu::WgpuConfiguration {
    let mut c = eframe::egui_wgpu::WgpuConfiguration::default();
    if let eframe::egui_wgpu::WgpuSetup::CreateNew(tao) = &mut c.wgpu_setup {
        tao.instance_descriptor.backends = backend_wgpu(cfg!(windows), std::env::var("WGPU_BACKEND").ok().as_deref());
    }
    c
}

pub fn chay() -> eframe::Result {
    let mut viewport = egui::ViewportBuilder::default().with_inner_size([1100.0, 720.0]).with_min_inner_size([800.0, 420.0]).with_title(TIEU_DE);
    // macOS: chữ tiêu đề hệ thống in đậm → ẩn đi, nội dung tràn lên dưới thanh tiêu đề trong suốt, app tự vẽ dải tiêu
    // đề chữ thường (giữ 3 nút cửa sổ của hệ thống)
    if TIEU_DE_RIENG {
        viewport = viewport.with_fullsize_content_view(true).with_title_shown(false).with_titlebar_shown(false);
    }
    if let Ok(icon) = eframe::icon_data::from_png_bytes(include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../icon.png"))) {
        viewport = viewport.with_icon(Arc::new(icon));
    }
    let options = eframe::NativeOptions { viewport, centered: true, wgpu_options: cau_hinh_wgpu(), ..Default::default() };
    eframe::run_native(
        TIEU_DE,
        options,
        Box::new(|cc| {
            cai_giao_dien(&cc.egui_ctx);
            let mut app = UngDungChinh::default();
            app.tieu_de_rieng = TIEU_DE_RIENG;
            app.dem.license.mo_app();
            Ok(Box::new(app))
        }),
    )
}

#[derive(PartialEq, Clone, Copy, Debug)]
enum Man {
    TrangChu,
    Dem,
    Tach,
    MucLuc,
    BocTach,
    ChuanTen,
    Ky,
    Aip,
    XoaGhim,
}

impl Man {
    /// Tên ngắn (nút "Quay lại <màn>" của trang Cấu hình).
    fn ten_ngan(self) -> &'static str {
        match self {
            Man::TrangChu => "Trang chủ",
            Man::Dem => "Đếm trang A4",
            Man::Tach => "Tách văn bản",
            Man::MucLuc => "Sinh mục lục",
            Man::BocTach => "Bóc tách dữ liệu",
            Man::XoaGhim => "Xóa ghim",
            Man::ChuanTen => "Chuẩn hoá tên",
            Man::Ky => "Ký văn bản",
            Man::Aip => "Đóng gói AIP",
        }
    }

    fn tieu_de(self) -> &'static str {
        match self {
            Man::TrangChu => "dema4-saomai (Giải pháp số Sao Mai)",
            Man::Dem => TIEU_DE,
            Man::Tach => "Tách văn bản PDF (Giải pháp số Sao Mai)",
            Man::MucLuc => crate::gui_muc_luc::TIEU_DE,
            Man::BocTach => crate::gui_boc_tach::TIEU_DE,
            Man::ChuanTen => "Chuẩn hoá tên (Giải pháp số Sao Mai)",
            Man::Ky => "Ký văn bản (Giải pháp số Sao Mai)",
            Man::Aip => "Đóng gói AIP (Giải pháp số Sao Mai)",
            Man::XoaGhim => crate::gui_xoa_ghim::TIEU_DE,
        }
    }
}

/// Cửa sổ chính: menu Chức năng + các màn (Đếm, Tách, Ký giữ chỗ).
struct UngDungChinh {
    man: Man,
    tieu_de_da_dat: &'static str,
    dem: UngDung,
    tach: crate::gui_tach::ManTach,
    muc_luc: crate::gui_muc_luc::ManMucLuc,
    boc_tach: crate::gui_boc_tach::ManBocTach,
    xoa_ghim: crate::gui_xoa_ghim::ManXoaGhim,
    trang_chu: crate::trang_chu::TrangChu,
    cfg: crate::cau_hinh::CauHinh,
    hop_cau_hinh: Option<crate::gui_tach::hop_cau_hinh::HopCauHinh>,
    /// Khoá API / bí mật Bóc tách: nạp từ cache mã hoá khi mở app, ghi lại khi Lưu Cấu hình.
    khoa_bt: std::collections::BTreeMap<String, String>,
    tro_giup: Option<crate::tro_giup::HopTroGiup>,
    /// Đóng app khi nhãn chưa lưu (lưu bằng tay): đang hỏi Lưu / Bỏ / Huỷ; `cho_dong` = đã trả lời, cho đóng.
    hoi_dong: bool,
    /// Đóng app khi đang phân tích / tách: hỏi Thoát luôn / Huỷ (thoát giữa chừng mất kết quả đang ghi dở).
    hoi_dong_chay: bool,
    /// Thư mục người dùng không ghi được → dữ liệu đang lưu ở thư mục tạm: báo 1 lần lúc mở app.
    bao_goc_tam: bool,
    /// Xuất / Nhập phiên làm việc (menu Chức năng).
    hop_phien: crate::gui_phien::HopPhien,
    /// Lúc nhập, màn Tách đang mở đúng thư mục → nhập xong mở lại từ đĩa.
    mo_lai_tach_sau_nhap: bool,
    /// Làm tiếp gần đây (Trang chủ, menu Tệp tin › Gần đây).
    gan_day: crate::gan_day::DanhSach,
    /// "Chọn lại…" dòng gần đây đang mở hộp chọn: (dòng, kết quả).
    chon_lai: Option<(crate::gan_day::MucGanDay, std::sync::mpsc::Receiver<Option<PathBuf>>)>,
    cho_dong: bool,
    /// Tự vẽ dải tiêu đề (macOS, cửa sổ thật — test không bật).
    tieu_de_rieng: bool,
}

impl Default for UngDungChinh {
    fn default() -> Self {
        let cfg = crate::cau_hinh::doc();
        let dem = UngDung { quy_tac: cfg.quy_tac(), ..Default::default() };
        let mut tach = crate::gui_tach::ManTach::default();
        tach.license = dem.license.clone();
        let mut muc_luc = crate::gui_muc_luc::ManMucLuc::moi(&cfg.muc_luc);
        muc_luc.license = dem.license.clone();
        let mut boc_tach = crate::gui_boc_tach::ManBocTach::default();
        boc_tach.license = dem.license.clone();
        let mut xoa_ghim = crate::gui_xoa_ghim::ManXoaGhim::default();
        xoa_ghim.license = dem.license.clone();
        // Mở app vào Trang chủ (chọn chức năng); tiêu đề cửa sổ ban đầu là của Đếm → khung đầu tiên đặt lại
        Self { man: Man::TrangChu, tieu_de_da_dat: "", dem, tach, muc_luc, boc_tach, xoa_ghim, trang_chu: Default::default(), cfg, hop_cau_hinh: None, khoa_bt: crate::boc_tach::khoa_cache::doc(), tro_giup: None, hoi_dong: false, hoi_dong_chay: false, bao_goc_tam: crate::tach_vb::du_lieu_an::goc_la_tam(), hop_phien: Default::default(), mo_lai_tach_sau_nhap: false, gan_day: crate::gan_day::DanhSach::mac_dinh(), chon_lai: None, cho_dong: false, tieu_de_rieng: false }
    }
}

/// Việc đang chạy lúc người dùng đóng app; `boc_tach` = (file đã xong, tổng file của lần chạy).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct ViecDangChay {
    /// Đang chọn file / xuất / nhập phiên làm việc.
    phien: bool,
    dem: bool,
    phan_tich: bool,
    tach: bool,
    muc_luc: bool,
    boc_tach: Option<(usize, usize)>,
    xoa_ghim: bool,
}

impl ViecDangChay {
    /// Câu mô tả cho hộp hỏi khi đóng; `None` = không có gì đang chạy → đóng luôn.
    fn mo_ta(&self) -> Option<String> {
        if self.phien {
            return Some("xuất / nhập phiên làm việc — chờ xong".into());
        }
        if let Some((xong, tong)) = self.boc_tach {
            return Some(format!("bóc tách {xong}/{tong} file — file đang đọc dở sẽ mất, lượt gọi mô hình đã tốn"));
        }
        [(self.tach, "tách văn bản"), (self.muc_luc, "sinh mục lục"), (self.xoa_ghim, "xoá ghim — file đang làm dở không ghi"), (self.phan_tich, "phân tích"), (self.dem, "đếm trang")]
            .into_iter()
            .find(|(co, _)| *co)
            .map(|(_, chu)| chu.to_string())
    }
}

impl UngDungChinh {
    fn tab_huong_dan(&self) -> crate::tro_giup::TabHuongDan {
        match self.man {
            Man::Tach => crate::tro_giup::TabHuongDan::Tach,
            Man::MucLuc => crate::tro_giup::TabHuongDan::MucLuc,
            Man::BocTach => crate::tro_giup::TabHuongDan::BocTach,
            Man::XoaGhim => crate::tro_giup::TabHuongDan::XoaGhim,
            _ => crate::tro_giup::TabHuongDan::Dem,
        }
    }

    /// Thư mục đang mở ở màn hiện tại dùng được cho Xuất / Nhập phiên (Tách, Bóc tách, Xóa ghim).
    fn thu_muc_phien(&self) -> Option<PathBuf> {
        if self.man == Man::XoaGhim {
            return self.xoa_ghim.thu_muc.clone().filter(|p| p.is_dir());
        }
        let tm = match self.man {
            Man::Tach => &self.tach.thu_muc,
            Man::BocTach => &self.boc_tach.thu_muc,
            _ => return None,
        };
        Some(PathBuf::from(tm.trim())).filter(|p| !tm.trim().is_empty() && p.is_dir())
    }

    /// Màn Tách đang ghi vào thư mục dữ liệu của `goc` → ghi nhãn chưa lưu, cờ duyệt, mốc xuống đĩa
    /// (Bóc tách ghi từng bản ghi ngay). Trả `false` khi còn nhãn chưa lưu được (lỗi ghi).
    /// Kho dùng chung theo nội dung PDF: màn Tách đang mở **bất kỳ** thư mục nào cũng ghi xuống trước khi xuất / nhập
    /// (cùng PDF có thể nằm ở thư mục đang xuất / nhập).
    fn ghi_xuong_dia_neu_dang_mo(&mut self, _goc: &Path) -> bool {
        if self.tach.co_phien() {
            self.tach.ghi_het_xuong_dia();
            return !self.tach.chua_luu();
        }
        true
    }

    /// Hộp Xuất / Nhập phiên và việc sau đó: trước khi nhập thì ghi xuống đĩa + bỏ phiên Tách đang mở (không lưu lại);
    /// nhập xong thì nạp lại Tách / Bóc tách từ đĩa.
    fn hop_phien(&mut self, ctx: &egui::Context) {
        use crate::gui_phien::HanhDong;
        if self.hop_phien.dang_mo() {
            // Vùng Xóa ghim vừa sửa (đang chờ ghi trễ) phải có trong kho trước khi đóng gói / nhập
            self.xoa_ghim.ghi_ngay();
        }
        match self.hop_phien.ve(ctx) {
            Some(HanhDong::XacNhanNhap { goc, zip }) => {
                if !self.ghi_xuong_dia_neu_dang_mo(&goc) {
                    self.hop_phien.bao_loi(format!("Không lưu được nhãn đang sửa của thư mục này ({}) — chưa nhập gì. Sửa lỗi ghi rồi nhập lại.", self.tach.trang_thai));
                    return;
                }
                // Nhập ghi vào kho theo nội dung PDF: bỏ phiên Tách đang mở (thư mục nào cũng vậy), nhập xong mở lại
                self.mo_lai_tach_sau_nhap = self.tach.co_phien();
                if self.tach.co_phien() {
                    self.tach.bo_phien_khong_luu();
                }
                self.hop_phien.nhap(goc, zip, ctx);
            }
            Some(HanhDong::DaNhap { goc }) => {
                if std::mem::take(&mut self.mo_lai_tach_sau_nhap) {
                    self.tach.mo_lai_tu_dia();
                }
                self.boc_tach.ds_loai = crate::boc_tach::loai_tai_lieu::doc(&crate::boc_tach::loai_tai_lieu::file_mac_dinh());
                let an = crate::tach_vb::du_lieu_an::thu_muc_an;
                if !self.boc_tach.thu_muc.trim().is_empty() && an(Path::new(self.boc_tach.thu_muc.trim())) == an(&goc) {
                    self.boc_tach.nap_ket_qua();
                }
                // Màn Xóa ghim đang mở đúng thư mục vừa nhập → nạp lại vùng chung / riêng từ kho
                if let Some(tm) = self.xoa_ghim.thu_muc.clone().filter(|tm| crate::tach_vb::tach::nam_trong(tm, &goc) && crate::tach_vb::tach::nam_trong(&goc, tm)) {
                    self.xoa_ghim.mo_thu_muc(tm);
                }
            }
            None => {}
        }
    }

    /// Việc đang chạy ở mọi màn (đóng app lúc này thì phần dở dang bị mất).
    fn viec_dang_chay(&self) -> ViecDangChay {
        ViecDangChay {
            phien: self.hop_phien.dang_chay(),
            dem: self.dem.dang_dem.is_some(),
            phan_tich: self.tach.dang_chay() && !self.tach.dang_tach(),
            tach: self.tach.dang_tach(),
            muc_luc: self.muc_luc.dang_chay(),
            boc_tach: self.boc_tach.tien_do_chay(),
            xoa_ghim: self.xoa_ghim.dang_chay(),
        }
    }

    /// Hỏi Thoát luôn / Huỷ khi đóng app lúc đang chạy (Đếm, Phân tích, Tách, Mục lục, Bóc tách).
    fn hop_hoi_dong_chay(&mut self, ctx: &egui::Context) {
        if !self.hoi_dong_chay {
            return;
        }
        let mut chon = None;
        use crate::gui_tach::khung_hop as kh;
        let viec = self.viec_dang_chay().mo_ta().unwrap_or_else(|| "xử lý".into());
        kh::hop(ctx, "hoi_dong_chay", 360.0, "Đang xử lý", |ui| {
            let khuyen = if self.hop_phien.dang_chay() { "nên đợi xong rồi mới thoát" } else { "nên bấm *Dừng*, đợi xong rồi mới thoát" };
            kh::than_chu(ui, &format!("Đang {viec}. Thoát ngay thì phần đang làm dở sẽ mất; {khuyen}."));
            kh::chan(ui, |ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.add(kh::nut_chan_mau("Thoát luôn", DO)).clicked() {
                        chon = Some(true);
                    }
                    if ui.add(kh::nut_chan("Huỷ")).clicked() {
                        chon = Some(false);
                    }
                });
            });
        });
        if let Some(thoat) = chon {
            self.hoi_dong_chay = false;
            if thoat && self.tach.chua_luu() {
                // Còn nhãn Tách chưa lưu: hỏi Lưu / Bỏ / Huỷ tiếp, không đóng thẳng
                self.hoi_dong = true;
            } else if thoat {
                self.cho_dong = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }

    /// Báo dữ liệu đang lưu ở thư mục tạm (thư mục người dùng không ghi được, vd máy bị chặn quyền ghi).
    fn hop_goc_tam(&mut self, ctx: &egui::Context) {
        if !self.bao_goc_tam {
            return;
        }
        use crate::gui_tach::khung_hop as kh;
        let mut dong = false;
        let goc = crate::tach_vb::du_lieu_an::goc_du_lieu().display().to_string();
        let ph = kh::hop(ctx, "bao_goc_tam", 420.0, "Không ghi được thư mục dữ liệu", |ui| {
            kh::than_chu(ui, &format!("Không ghi được thư mục dữ liệu của ứng dụng trên máy này. Nhãn, cache, kết quả bóc tách và cấu hình đang lưu tạm ở {goc} — có thể mất khi dọn máy. Liên hệ quản trị máy để cấp quyền ghi thư mục người dùng."));
            kh::chan(ui, |ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.add(kh::nut_chan("Đã hiểu")).clicked() {
                        dong = true;
                    }
                });
            });
        });
        if dong || ph.should_close() {
            self.bao_goc_tam = false;
        }
    }

    fn hop_hoi_dong(&mut self, ctx: &egui::Context) {
        if !self.hoi_dong {
            return;
        }
        let mut chon = None;
        use crate::gui_tach::khung_hop as kh;
        kh::hop(ctx, "hoi_dong", 340.0, "Nhãn chưa lưu", |ui| {
            kh::than_chu(ui, "Có thay đổi nhãn chưa ghi vào index_and_blank.txt. Lưu trước khi đóng?");
            kh::chan(ui, |ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.add(kh::nut_chan_mau("Lưu", XANH_LA)).clicked() {
                        chon = Some(1);
                    }
                    if ui.add(kh::nut_chan("Bỏ")).clicked() {
                        chon = Some(2);
                    }
                    if ui.add(kh::nut_chan("Huỷ")).clicked() {
                        chon = Some(0);
                    }
                });
            });
        });
        if let Some(c) = chon {
            self.hoi_dong = false;
            if c > 0 {
                if c == 1 {
                    self.tach.luu_nhan();
                }
                self.cho_dong = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }

    /// Áp Cấu hình mới cho cả 2 màn (`ghi` = ghi `.dema4_saomai.cfg`).
    fn ap_cau_hinh(&mut self, moi: crate::cau_hinh::CauHinh, ghi: bool) {
        self.tach.ap_cau_hinh(&self.cfg, &moi);
        self.dem.quy_tac = moi.quy_tac();
        self.xoa_ghim.quy_tac = moi.quy_tac();
        self.cfg = moi;
        if ghi {
            let _ = crate::cau_hinh::ghi(&self.cfg);
        }
    }

    /// Đổi màn. Sang Sinh mục lục từ màn khác: mở như lần đầu (không giữ file / mẫu cũ).
    fn chuyen_man(&mut self, man: Man) {
        if self.man == Man::XoaGhim && man != Man::XoaGhim {
            self.xoa_ghim.ghi_ngay();
        }
        if man != self.man {
            self.ghi_gan_day();
            if man == Man::TrangChu {
                self.gan_day.kiem_lai();
            }
        }
        if man == Man::MucLuc && self.man != Man::MucLuc {
            self.muc_luc.dat_lai();
        }
        if man == Man::BocTach && self.man != Man::BocTach {
            self.boc_tach.dat_lai();
        }
        self.man = man;
    }

    /// Rời màn (đổi chức năng, về Trang chủ, đóng app): ghi thư mục / file đang làm + tình trạng vào Làm tiếp gần đây.
    fn ghi_gan_day(&mut self) {
        let m = match self.man {
            Man::Dem => self.dem.muc_gan_day(),
            Man::Tach => self.tach.muc_gan_day(),
            Man::MucLuc => self.muc_luc.muc_gan_day(),
            Man::BocTach => self.boc_tach.muc_gan_day(),
            Man::XoaGhim => self.xoa_ghim.muc_gan_day(),
            _ => None,
        };
        if let Some(m) = m {
            self.gan_day.them(m);
        }
    }

    /// Bấm dòng gần đây thứ `i`: mở đúng chức năng với đúng thư mục / file (Bóc tách: + loại tài liệu, tab Kết quả;
    /// Mục lục: + sheet, dòng tiêu đề, mẫu), đưa dòng lên đầu. Thư mục / file không còn → không làm gì.
    fn mo_gan_day(&mut self, i: usize, ctx: &egui::Context) {
        use crate::gan_day::ChucNang;
        let Some(mut m) = self.gan_day.ds.get(i).cloned().filter(|_| !self.gan_day.mat(i)) else { return };
        let man = match m.cn {
            ChucNang::Dem => Man::Dem,
            ChucNang::Tach => Man::Tach,
            ChucNang::MucLuc => Man::MucLuc,
            ChucNang::BocTach => Man::BocTach,
            ChucNang::XoaGhim => Man::XoaGhim,
        };
        if self.man == man {
            // Mở từ menu Gần đây ngay trong màn đó: ghi dòng của việc đang làm rồi đặt lại màn như khi chuyển màn
            self.ghi_gan_day();
            match man {
                Man::MucLuc => self.muc_luc.dat_lai(),
                Man::BocTach => self.boc_tach.dat_lai(),
                _ => {}
            }
        } else {
            self.chuyen_man(man);
        }
        match m.cn {
            ChucNang::Dem => {
                if self.dem.thu_muc.trim() != m.duong_dan.trim() {
                    self.dem.chon_thu_muc(m.duong_dan.clone(), ctx);
                }
            }
            ChucNang::Tach => {
                if !self.tach.mo_tu_gan_day(&m.duong_dan) {
                    return; // nhãn thư mục đang mở chưa lưu được — giữ nguyên, lỗi hiện ở dòng trạng thái màn Tách
                }
            }
            ChucNang::BocTach => self.boc_tach.mo_tu_gan_day(&m.duong_dan, m.loai.as_deref(), ctx),
            ChucNang::MucLuc => self.muc_luc.mo_tu_gan_day(&m.duong_dan, m.sheet.clone(), m.dong_tieu_de, m.mau.as_deref(), ctx),
            ChucNang::XoaGhim => {
                if self.xoa_ghim.thu_muc.as_deref() != Some(Path::new(m.duong_dan.trim())) {
                    self.xoa_ghim.mo_thu_muc(PathBuf::from(m.duong_dan.trim()));
                }
            }
        }
        m.luc = crate::gan_day::bay_gio_ms();
        self.gan_day.them(m);
    }

    /// Việc bấm trên Trang chủ.
    fn chon_trang_chu(&mut self, chon: crate::trang_chu::ChonTrangChu, ctx: &egui::Context) {
        use crate::trang_chu::{ChonChucNang, ChonTrangChu};
        match chon {
            ChonTrangChu::ChucNang(cn) => self.chuyen_man(match cn {
                ChonChucNang::Dem => Man::Dem,
                ChonChucNang::Tach => Man::Tach,
                ChonChucNang::MucLuc => Man::MucLuc,
                ChonChucNang::BocTach => Man::BocTach,
                ChonChucNang::ChuanTen => Man::ChuanTen,
                ChonChucNang::Ky => Man::Ky,
                ChonChucNang::Aip => Man::Aip,
                ChonChucNang::XoaGhim => Man::XoaGhim,
            }),
            ChonTrangChu::GanDay(i) => self.mo_gan_day(i, ctx),
            ChonTrangChu::XoaGanDay(i) => self.gan_day.xoa(i),
            ChonTrangChu::XoaHet => self.gan_day.xoa_het(),
            ChonTrangChu::ChonLai(i) => {
                if self.chon_lai.is_none() {
                    if let Some(m) = self.gan_day.ds.get(i) {
                        let nhan = if m.cn == crate::gan_day::ChucNang::MucLuc {
                            crate::gui_muc_luc::chon_file_nen("", ctx, "Chọn lại file biên mục", &["xlsx", "xlsb", "xls", "xlsm", "csv"])
                        } else {
                            crate::gui_tach::chon_thu_muc_nen("", ctx)
                        };
                        self.chon_lai = Some((m.clone(), nhan));
                    }
                }
            }
        }
    }

    /// Nhận kết quả hộp "Chọn lại…" (cập nhật đường dẫn của dòng) + kiểm thư mục còn không.
    fn nhan_gan_day(&mut self, ctx: &egui::Context) {
        if let Some((m, n)) = &self.chon_lai {
            match n.try_recv() {
                Ok(p) => {
                    let i = self.gan_day.tim(m);
                    self.chon_lai = None;
                    if let (Some(i), Some(p)) = (i, p) {
                        self.gan_day.doi_duong_dan(i, &p);
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.chon_lai = None,
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
            }
        }
        self.gan_day.cap_nhat_mat(ctx);
    }

    /// Có chức năng nào đang chạy (khoá menu chuyển màn; đóng app thì hỏi). Một nguồn với hộp hỏi khi đóng.
    fn dang_chay(&self) -> bool {
        self.viec_dang_chay().mo_ta().is_some()
    }

    /// Dải tiêu đề tự vẽ (macOS): chữ thường giữa dải, chừa chỗ 3 nút cửa sổ bên trái; kéo để di chuyển cửa sổ,
    /// bấm đúp để phóng to / thu lại như thanh tiêu đề hệ thống.
    fn dai_tieu_de(&mut self, ui: &mut egui::Ui) {
        egui::Panel::top("tieu_de_rieng").exact_size(CAO_DAI_TIEU_DE).frame(egui::Frame::new().fill(NEN_TAB)).show(ui, |ui| {
            let o = ui.max_rect();
            let ph = ui.interact(o, ui.scope_id().with("keo_cua_so"), egui::Sense::click_and_drag());
            if ph.drag_started() {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
            }
            if ph.double_clicked() {
                let to = ui.ctx().input(|i| i.viewport().maximized.unwrap_or(false));
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Maximized(!to));
            }
            ui.painter().text(o.center(), egui::Align2::CENTER_CENTER, self.tieu_de_da_dat, egui::FontId::proportional(13.0), Color32::from_gray(0x44));
        });
    }

    fn thanh_menu(&mut self, ui: &mut egui::Ui) {
        let khoa = self.dang_chay();
        use crate::gui_tach::bieu_tuong::{atom_mau, BieuTuong};
        // Icon xám nét đơn ở đầu mỗi mục (lưới · bánh răng · dấu hỏi)
        let xam = Color32::from_gray(0x55);
        // Thanh menu như prototype: nền #F7F7F7, viền dưới, nút có mũi ▾ khi mở menu con
        let r = egui::Panel::top("menu").frame(egui::Frame::new().fill(NEN_TAB).inner_margin(Margin::symmetric(6, 1))).show(ui, |ui| {
            // Như prototype: chữ 13 px, mỗi mục đệm 12 px hai bên, icon cách chữ 6 px, cao 28 px
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.spacing_mut().icon_spacing = 6.0;
            ui.spacing_mut().button_padding = egui::vec2(12.0, 5.0);
            ui.spacing_mut().interact_size.y = 26.0;
            for kieu in [TextStyle::Body, TextStyle::Button] {
                ui.style_mut().text_styles.insert(kieu, egui::FontId::proportional(13.0));
            }
            egui::MenuBar::new().ui(ui, |ui| {
                // MenuBar đặt lại khoảng cách: đệm 12 px mỗi bên mục = 24 px giữa 2 mục, lề trái 12 px
                ui.spacing_mut().item_spacing.x = 24.0;
                ui.add_space(12.0);
                ui.add_enabled_ui(!khoa, |ui| {
                    egui::containers::menu::MenuButton::from_button(egui::Button::new((atom_mau(BieuTuong::ThuMuc, 14.0, xam), "Tệp tin", atom_mau(BieuTuong::MuiTenXuong, 13.0, CHU)))).ui(ui, |ui| self.menu_tep_tin(ui));
                })
                .response
                .on_disabled_hover_text("Đang chạy — dừng hoặc chờ xong");
                ui.add_enabled_ui(!khoa, |ui| {
                    egui::containers::menu::MenuButton::from_button(egui::Button::new((atom_mau(BieuTuong::MenuLuoi, 14.0, xam), "Chức năng", atom_mau(BieuTuong::MuiTenXuong, 13.0, CHU)))).ui(ui, |ui| {
                        use crate::gui_tach::bieu_tuong::{muc_menu_day, BieuTuong};
                        for (man, ten, icon) in [(Man::TrangChu, "Trang chủ", BieuTuong::TrangChu), (Man::Dem, "Đếm trang A4", BieuTuong::TaiLieu), (Man::Tach, "Tách văn bản", BieuTuong::Keo), (Man::MucLuc, "Sinh mục lục", BieuTuong::DanhSachSo), (Man::BocTach, "Bóc tách dữ liệu", BieuTuong::BocTach), (Man::XoaGhim, "Xóa ghim", BieuTuong::TaiLieu), (Man::ChuanTen, "Chuẩn hoá tên", BieuTuong::ChuanTen), (Man::Ky, "Ký văn bản", BieuTuong::But), (Man::Aip, "Đóng gói AIP", BieuTuong::GoiAip)] {
                            if muc_menu_day(ui, icon, ten, self.man == man, None, 190.0).clicked() {
                                self.chuyen_man(man);
                                ui.close();
                            }
                        }
                    });
                })
                .response
                .on_disabled_hover_text("Đang chạy — dừng hoặc chờ xong để đổi chức năng");
                let dang_mo = self.hop_cau_hinh.is_some();
                let cau_hinh = ui.add_enabled(!khoa, egui::Button::new((atom_mau(BieuTuong::BanhRang, 14.0, xam), "Cấu hình")).frame(false).selected(dang_mo)).on_disabled_hover_text("Đang chạy — dừng hoặc chờ xong để sửa Cấu hình");
                if cau_hinh.clicked() && !dang_mo {
                    use crate::gui_tach::hop_cau_hinh::{HopCauHinh, TabCauHinh};
                    let tab = match self.man {
                        Man::Tach => TabCauHinh::Tach,
                        Man::MucLuc => TabCauHinh::MucLuc,
                        Man::BocTach => TabCauHinh::BocTach,
                        Man::XoaGhim => TabCauHinh::XoaGhim,
                        _ => TabCauHinh::Dem,
                    };
                    self.mo_cau_hinh(&ui.ctx().clone(), HopCauHinh::moi(&self.cfg, tab));
                }
                egui::containers::menu::MenuButton::from_button(egui::Button::new((atom_mau(BieuTuong::HoiDap, 14.0, xam), "Trợ giúp", atom_mau(BieuTuong::MuiTenXuong, 13.0, CHU)))).ui(ui, |ui| {
                    use crate::gui_tach::bieu_tuong::{muc_menu_day, BieuTuong};
                    use crate::tro_giup::HopTroGiup;
                    if muc_menu_day(ui, BieuTuong::CapNhat, "Kiểm tra cập nhật…", false, None, 210.0).clicked() {
                        self.tro_giup = Some(HopTroGiup::cap_nhat());
                        ui.close();
                    }
                    if muc_menu_day(ui, BieuTuong::HoiDap, "Hướng dẫn sử dụng", false, Some("F1"), 210.0).clicked() {
                        self.tro_giup = Some(HopTroGiup::HuongDan(self.tab_huong_dan()));
                        ui.close();
                    }
                    if muc_menu_day(ui, BieuTuong::ThongTin, "Thông tin", false, None, 210.0).clicked() {
                        self.tro_giup = Some(HopTroGiup::ThongTin);
                        ui.close();
                    }
                });
                // Màn Xóa ghim: ^ thu gọn / mở thanh công cụ ở góc phải
                if self.man == Man::XoaGhim {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.add_space(6.0);
                        self.xoa_ghim.nut_thu_gon_cong_cu(ui);
                    });
                }
            });
        });
        ui.painter().hline(r.response.rect.x_range(), r.response.rect.bottom() - 0.5, Stroke::new(1.0, VIEN_NHAT));
    }

    /// Mở trang Cấu hình: nạp cache Tách, khoá Bóc tách, tuỳ chọn thư mục + việc tải mô hình của màn Xóa ghim; nhớ
    /// màn để "Quay lại".
    fn mo_cau_hinh(&mut self, ctx: &egui::Context, mut hop: crate::gui_tach::hop_cau_hinh::HopCauHinh) {
        hop.co_cache = self.tach.co_cache();
        hop.khoa = self.khoa_bt.clone();
        hop.xg.thu_muc = self.xoa_ghim.cau_hinh_thu_muc();
        hop.xg.mo_hinh = self.xoa_ghim.mo_hinh.take();
        hop.du_lieu = Some(crate::gui_cau_hinh::du_lieu::TrangDuLieu::moi(ctx, crate::tach_vb::du_lieu_an::goc_du_lieu().to_path_buf(), self.tach.cache_dang_mo()));
        hop.tu = self.man.ten_ngan();
        hop.chot_goc();
        self.hop_cau_hinh = Some(hop);
    }

    /// Menu **Tệp tin** (đầu mọi màn): mở file / thư mục theo màn đang mở, Gần đây, thư mục kết quả, Xuất / Nhập phiên,
    /// đóng thư mục. Mục màn hiện tại chưa hỗ trợ: mờ + lý do khi rê.
    fn menu_tep_tin(&mut self, ui: &mut egui::Ui) {
        use crate::gui_tach::bieu_tuong::{muc_menu_day, BieuTuong};
        const RONG: f32 = 230.0;
        let ctx = ui.ctx().clone();
        let man = self.man;
        let (ten_file, duoc_file) = match man {
            Man::XoaGhim => ("Mở file PDF…", true),
            Man::MucLuc => ("Mở file dữ liệu…", true),
            _ => ("Mở file PDF…", false),
        };
        let ly_do = "Chức năng này làm việc theo thư mục / chưa hỗ trợ mở file";
        if ui.add_enabled_ui(duoc_file, |ui| muc_menu_day(ui, BieuTuong::TaiLieu, ten_file, false, Some("Ctrl+O"), RONG)).inner.on_disabled_hover_text(ly_do).clicked() {
            ui.close();
            match man {
                Man::XoaGhim => self.xoa_ghim.chon_file_pdf(),
                Man::MucLuc => {
                    if let Some(p) = rfd::FileDialog::new().set_title("Chọn file dữ liệu").add_filter("Bảng tính", &["xlsx", "xls", "csv", "ods"]).pick_file() {
                        self.muc_luc.mo_tu_gan_day(&p.display().to_string(), None, None, None, &ctx);
                    }
                }
                _ => {}
            }
        }
        let duoc_tm = matches!(man, Man::Dem | Man::Tach | Man::BocTach | Man::XoaGhim);
        if ui.add_enabled_ui(duoc_tm, |ui| muc_menu_day(ui, BieuTuong::ThuMuc, "Mở thư mục…", false, Some("Ctrl+Shift+O"), RONG)).inner.on_disabled_hover_text("Chọn chức năng làm việc theo thư mục trước").clicked() {
            ui.close();
            if man == Man::XoaGhim {
                self.xoa_ghim.chon_thu_muc();
            } else if let Some(p) = rfd::FileDialog::new().set_title("Chọn thư mục chứa PDF").pick_folder() {
                let p = p.display().to_string();
                match man {
                    Man::Dem => self.dem.chon_thu_muc(p, &ctx),
                    Man::Tach => {
                        self.tach.mo_tu_gan_day(&p);
                    }
                    Man::BocTach => self.boc_tach.chon_thu_muc(p, &ctx),
                    _ => {}
                }
            }
        }
        // Làm tiếp gần đây: cùng danh sách Trang chủ
        let mut chon_gd = None;
        ui.add_enabled_ui(!self.gan_day.ds.is_empty(), |ui| {
            ui.menu_button("      Gần đây", |ui| {
                for (i, m) in self.gan_day.ds.iter().enumerate() {
                    let cn = match m.cn {
                        crate::gan_day::ChucNang::Dem => "Đếm",
                        crate::gan_day::ChucNang::Tach => "Tách",
                        crate::gan_day::ChucNang::MucLuc => "Mục lục",
                        crate::gan_day::ChucNang::BocTach => "Bóc tách",
                        crate::gan_day::ChucNang::XoaGhim => "Xóa ghim",
                    };
                    let nut = ui.add_enabled(!self.gan_day.mat(i), egui::Button::new(format!("{cn} · {}", m.ten())).frame(false)).on_hover_text(&m.duong_dan).on_disabled_hover_text("Không tìm thấy — chọn lại ở Trang chủ");
                    if nut.clicked() {
                        chon_gd = Some(crate::trang_chu::ChonTrangChu::GanDay(i));
                        ui.close();
                    }
                }
                ui.separator();
                if ui.add(egui::Button::new("Xoá lịch sử").frame(false)).clicked() {
                    chon_gd = Some(crate::trang_chu::ChonTrangChu::XoaHet);
                    ui.close();
                }
            });
        })
        .response
        .on_disabled_hover_text("Chưa có thư mục / file nào làm gần đây");
        if let Some(c) = chon_gd {
            self.chon_trang_chu(c, &ctx);
        }
        ui.separator();
        let ra = if man == Man::XoaGhim { self.xoa_ghim.thu_muc_ket_qua_hien_tai().filter(|p| p.is_dir()) } else { None };
        if ui.add_enabled_ui(ra.is_some(), |ui| muc_menu_day(ui, BieuTuong::ThuMuc, "Mở thư mục kết quả", false, None, RONG)).inner.on_disabled_hover_text("Chưa có thư mục kết quả").clicked() {
            ui.close();
            if let Some(p) = &ra {
                mo_bang_he_dieu_hanh(p);
            }
        }
        ui.separator();
        // Mang phần đang làm dở của thư mục đang mở (Tách / Bóc tách / Xóa ghim) sang máy khác
        let goc = self.thu_muc_phien();
        let ly_do_phien = "Mở thư mục ở màn Tách văn bản, Bóc tách dữ liệu hoặc Xóa ghim trước";
        ui.add_enabled_ui(goc.is_some(), |ui| {
            if muc_menu_day(ui, BieuTuong::TaiLieu, "Xuất phiên làm việc…", false, None, RONG).on_disabled_hover_text(ly_do_phien).clicked() {
                if let Some(g) = goc.clone() {
                    if self.ghi_xuong_dia_neu_dang_mo(&g) {
                        self.hop_phien.xuat(g, ui.ctx());
                    } else {
                        self.hop_phien.bao_loi(format!("Không lưu được nhãn đang sửa ({}) — chưa xuất. Sửa lỗi ghi rồi xuất lại.", self.tach.trang_thai));
                    }
                }
                ui.close();
            }
            if muc_menu_day(ui, BieuTuong::TaiLieu, "Nhập phiên làm việc…", false, None, RONG).on_disabled_hover_text(ly_do_phien).clicked() {
                if let Some(g) = goc.clone() {
                    self.hop_phien.chon_goi(g, ui.ctx());
                }
                ui.close();
            }
        });
        ui.separator();
        let mo = man == Man::XoaGhim && self.xoa_ghim.dang_mo();
        if ui.add_enabled_ui(mo, |ui| muc_menu_day(ui, BieuTuong::Dong, "Đóng thư mục", false, None, RONG)).inner.on_disabled_hover_text("Chưa mở thư mục").clicked() {
            ui.close();
            self.xoa_ghim.dong();
        }
    }
}

impl eframe::App for UngDungChinh {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let tieu_de = if self.hop_cau_hinh.is_some() { "Cấu hình — dema4-saomai (Giải pháp số Sao Mai)" } else { self.man.tieu_de() };
        if self.tieu_de_da_dat != tieu_de {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(tieu_de.into()));
            self.tieu_de_da_dat = tieu_de;
        }
        self.nhan_gan_day(&ctx);
        if ctx.input(|i| i.viewport().close_requested()) {
            if self.cho_dong {
                self.ghi_gan_day();
                self.tach.ghi_cache();
            } else if self.dang_chay() {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.hoi_dong_chay = true;
            } else if self.tach.chua_luu() {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.hoi_dong = true;
            } else {
                self.ghi_gan_day();
                self.tach.ghi_cache();
            }
        }
        self.hop_hoi_dong(&ctx);
        self.hop_goc_tam(&ctx);
        self.hop_phien(&ctx);
        self.hop_hoi_dong_chay(&ctx);
        if self.tro_giup.is_none() && self.hop_cau_hinh.is_none() && ctx.input(|i| i.key_pressed(egui::Key::F1)) {
            self.tro_giup = Some(crate::tro_giup::HopTroGiup::HuongDan(self.tab_huong_dan()));
        }
        self.tach.khoa_phim = self.hop_phien.dang_mo();
        if self.tieu_de_rieng {
            self.dai_tieu_de(ui);
        }
        self.thanh_menu(ui);
        // Cấu hình: toàn cửa sổ thay màn chức năng; cửa sổ thu nhỏ vẽ trước (lấy hết phím) rồi màn phía sau
        let kq_ch = self.hop_cau_hinh.as_mut().map(|h| if h.cua_so_nho { h.ve_cua_so(&ctx) } else { h.ve_trang(ui) });
        let ve_man = self.hop_cau_hinh.as_ref().is_none_or(|h| h.cua_so_nho);
        if ve_man {
        match self.man {
            Man::TrangChu => {
                if let Some(c) = self.trang_chu.ve(ui, &self.dem.license, &self.gan_day.ds, &self.gan_day.mat) {
                    self.chon_trang_chu(c, &ctx);
                }
            }
            Man::Dem => self.dem.ve(ui),
            Man::XoaGhim => {
                if self.xoa_ghim.ve(ui, &mut self.cfg.xoa_ghim) {
                    let _ = crate::cau_hinh::ghi(&self.cfg);
                }
                if std::mem::take(&mut self.xoa_ghim.mo_cau_hinh) {
                    self.mo_cau_hinh(&ctx, crate::gui_tach::hop_cau_hinh::HopCauHinh::moi(&self.cfg, crate::gui_tach::hop_cau_hinh::TabCauHinh::XoaGhim));
                }
                if std::mem::take(&mut self.xoa_ghim.ve_trang_chu) && !self.dang_chay() {
                    self.chuyen_man(Man::TrangChu);
                }
                if let Some(ra) = self.xoa_ghim.mo_o_tach.take() {
                    self.chuyen_man(Man::Tach);
                    self.tach.mo_tu_gan_day(&ra.display().to_string());
                }
            }
            Man::Tach => {
                egui::CentralPanel::default().frame(egui::Frame::new().fill(NEN).inner_margin(Margin { left: 12, right: 12, top: 8, bottom: 0 })).show(ui, |ui| self.tach.ve(ui, &mut self.cfg));
                if std::mem::take(&mut self.tach.cfg_doi) {
                    let _ = crate::cau_hinh::ghi(&self.cfg);
                }
            }
            Man::MucLuc => {
                let cfg_ml = self.cfg.muc_luc.clone();
                egui::CentralPanel::default().frame(egui::Frame::new().fill(NEN).inner_margin(Margin { left: 12, right: 12, top: 8, bottom: 0 })).show(ui, |ui| self.muc_luc.ve(ui, &cfg_ml));
                if std::mem::take(&mut self.muc_luc.cfg_doi) {
                    self.muc_luc.ghi_vao(&mut self.cfg.muc_luc);
                    let _ = crate::cau_hinh::ghi(&self.cfg);
                }
            }
            Man::BocTach => {
                let khoa = self.khoa_bt.clone();
                let mut cfg_doi = false;
                egui::CentralPanel::default().frame(egui::Frame::new().fill(NEN).inner_margin(Margin { left: 12, right: 12, top: 8, bottom: 0 })).show(ui, |ui| cfg_doi = self.boc_tach.ve(ui, &mut self.cfg.boc_tach, &khoa));
                if cfg_doi {
                    let _ = crate::cau_hinh::ghi(&self.cfg);
                }
                if std::mem::take(&mut self.boc_tach.mo_cau_hinh) {
                    self.mo_cau_hinh(&ctx, crate::gui_tach::hop_cau_hinh::HopCauHinh::moi(&self.cfg, crate::gui_tach::hop_cau_hinh::TabCauHinh::BocTach));
                }
            }
            // Chức năng đang phát triển: chỉ màn giới thiệu (mờ, nhãn ĐANG PHÁT TRIỂN)
            Man::ChuanTen | Man::Ky | Man::Aip => {
                let gt = match self.man {
                    Man::ChuanTen => &crate::gioi_thieu::CHUAN_TEN,
                    Man::Aip => &crate::gioi_thieu::AIP,
                    _ => &crate::gioi_thieu::KY,
                };
                egui::CentralPanel::default().frame(egui::Frame::new().fill(NEN)).show(ui, |ui| {
                    crate::gioi_thieu::ve(ui, gt);
                });
            }
        }
        }
        // Bấm logo Sao Mai góc dưới phải màn giới thiệu → về Trang chủ (không đổi màn khi đang chạy)
        if ctx.data_mut(|d| d.remove_temp::<bool>(crate::gioi_thieu::id_ve_trang_chu())).unwrap_or(false) && !self.dang_chay() {
            self.chuyen_man(Man::TrangChu);
        }
        if self.tro_giup.as_mut().is_some_and(|h| h.ve(&ctx)) {
            self.tro_giup = None;
        }
        if let Some(kq) = kq_ch {
            self.sau_cau_hinh(kq);
        }
    }
}

impl UngDungChinh {
    /// Xử lý sau 1 khung hình của trang Cấu hình: việc Dữ liệu ứng dụng, đổi dạng hiển thị, Lưu, rời trang.
    fn sau_cau_hinh(&mut self, kq: crate::gui_cau_hinh::khung::KetQuaTrang) {
        use crate::gui_cau_hinh::khung::KetQuaTrang;
        let Some(hop) = &mut self.hop_cau_hinh else { return };
        if std::mem::take(&mut hop.don_cu) {
            // Dọn ở luồng nền (kho lớn: vài giây) — không đứng giao diện
            std::thread::spawn(|| {
                let mot_nam = 365 * 86_400_000;
                let truoc = crate::tach_vb::moc_sua::bay_gio_ms().saturating_sub(mot_nam);
                // Tập PDF còn dùng lấy từ kho Tách **trước** khi dọn nó; mỗi lần chỉ giữ 1 khoá kho
                let con_song = crate::tach_vb::kho::kho().id_con_song(truoc);
                let _ = crate::xoa_ghim::kho::don(&mut crate::xoa_ghim::kho::kho(), &con_song, truoc);
                let _ = crate::tach_vb::kho::kho().don(truoc);
            });
            hop.bao("Đang dọn dữ liệu của PDF không mở lại quá 12 tháng (chạy ngầm)…");
        }
        if std::mem::take(&mut hop.xoa_cache) {
            self.tach.xoa_cache();
            hop.co_cache = self.tach.co_cache();
            if let Some(d) = &mut hop.du_lieu {
                d.da_xoa_cache();
            }
            hop.bao("Đã xoá cache phân tích");
        }
        // Dạng hiển thị: nhớ ngay, không qua Lưu
        if std::mem::take(&mut hop.doi_giao_dien) {
            (self.cfg.ch_cua_so_nho, self.cfg.ch_thu_ds) = (hop.cua_so_nho, hop.thu_ds);
            (hop.goc.ch_cua_so_nho, hop.goc.ch_thu_ds) = (hop.cua_so_nho, hop.thu_ds);
            (hop.nhap.ch_cua_so_nho, hop.nhap.ch_thu_ds) = (hop.cua_so_nho, hop.thu_ds);
            let _ = crate::cau_hinh::ghi(&self.cfg);
        }
        let (moi, dong) = match kq {
            KetQuaTrang::Mo => return,
            KetQuaTrang::Dong => (None, true),
            KetQuaTrang::Luu(c) => (Some(c), false),
            KetQuaTrang::LuuDong(c) => (Some(c), true),
        };
        if let Some(mut moi) = moi {
            (moi.ch_cua_so_nho, moi.ch_thu_ds) = (hop.cua_so_nho, hop.thu_ds);
            if let Some(c) = hop.xg.thu_muc.clone() {
                self.xoa_ghim.ap_cau_hinh_thu_muc(c);
            }
            self.khoa_bt = hop.khoa.clone();
            self.khoa_bt.retain(|_, v| !v.trim().is_empty());
            // Bản build không có bí mật: khoá chỉ giữ trong phiên (ô Khoá API đã báo)
            let _ = crate::boc_tach::khoa_cache::ghi(&self.khoa_bt);
            self.ap_cau_hinh(moi, true);
            if let Some(hop) = &mut self.hop_cau_hinh {
                hop.da_luu(&self.cfg);
            }
        }
        if dong {
            if let Some(m) = self.hop_cau_hinh.take().and_then(|mut h| h.xg.mo_hinh.take()) {
                self.xoa_ghim.mo_hinh = Some(m);
            }
        }
    }
}

/// Tên họ font đậm (egui không có chữ đậm sẵn, strong() chỉ đổi màu)
pub(crate) const HO_FONT_DAM: &str = "dam";
pub(crate) const HO_FONT_TRANG: &str = "trang";
pub(crate) const HO_FONT_TRANG_DAM: &str = "trang_dam";

/// In đậm thật bằng họ font đậm của hệ thống
pub(crate) trait ChuDam {
    fn dam(self) -> Self;
}

impl ChuDam for RichText {
    fn dam(self) -> Self {
        self.family(egui::FontFamily::Name(HO_FONT_DAM.into()))
    }
}

/// Tông xám, font hệ thống có dấu tiếng Việt; áp cho cả chế độ sáng và tối của hệ điều hành
pub(crate) fn cai_giao_dien(ctx: &egui::Context) {
    // Ưu tiên Arial trên mọi hệ điều hành
    const FONT_THUONG: [&str; 5] = [
        r"C:\Windows\Fonts\arial.ttf",
        r"C:\Windows\Fonts\segoeui.ttf",
        "/System/Library/Fonts/Supplemental/Arial.ttf",
        "/Library/Fonts/Arial.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    ];
    const FONT_DAM: [&str; 5] = [
        r"C:\Windows\Fonts\arialbd.ttf",
        r"C:\Windows\Fonts\segoeuib.ttf",
        "/System/Library/Fonts/Supplemental/Arial Bold.ttf",
        "/Library/Fonts/Arial Bold.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
    ];
    let doc = |ds: &[&str]| ds.iter().find_map(|p| std::fs::read(p).ok());
    let mut fonts = egui::FontDefinitions::default();
    let mac_dinh = fonts.families.get(&egui::FontFamily::Proportional).cloned().unwrap_or_default();
    if let Some(du_lieu) = doc(&FONT_THUONG) {
        fonts.font_data.insert("he_thong".into(), Arc::new(egui::FontData::from_owned(du_lieu)));
        fonts.families.entry(egui::FontFamily::Proportional).or_default().insert(0, "he_thong".into());
        fonts.families.entry(egui::FontFamily::Monospace).or_default().push("he_thong".into());
    }
    // Họ font đậm: font đậm của hệ thống, rồi tới font thường để không thiếu ký tự
    let mut dam = fonts.families.get(&egui::FontFamily::Proportional).cloned().unwrap_or(mac_dinh);
    if let Some(du_lieu) = doc(&FONT_DAM) {
        fonts.font_data.insert("he_thong_dam".into(), Arc::new(egui::FontData::from_owned(du_lieu)));
        dam.insert(0, "he_thong_dam".into());
    }
    fonts.families.insert(egui::FontFamily::Name(HO_FONT_DAM.into()), dam.clone());
    // Họ font trang mô phỏng (Sinh mục lục): Times New Roman của hệ thống như văn bản Word; thiếu → font giao diện
    const FONT_TRANG: [&str; 3] = [r"C:\Windows\Fonts\times.ttf", "/System/Library/Fonts/Supplemental/Times New Roman.ttf", "/usr/share/fonts/truetype/dejavu/DejaVuSerif.ttf"];
    const FONT_TRANG_DAM: [&str; 3] = [r"C:\Windows\Fonts\timesbd.ttf", "/System/Library/Fonts/Supplemental/Times New Roman Bold.ttf", "/usr/share/fonts/truetype/dejavu/DejaVuSerif-Bold.ttf"];
    let mut trang = fonts.families.get(&egui::FontFamily::Proportional).cloned().unwrap_or_default();
    if let Some(du_lieu) = doc(&FONT_TRANG) {
        fonts.font_data.insert("trang".into(), Arc::new(egui::FontData::from_owned(du_lieu)));
        trang.insert(0, "trang".into());
    }
    // Màn Xóa ghim: Segoe UI như prototype (Windows); máy khác dùng phông giao diện chung
    let mut xg = fonts.families.get(&egui::FontFamily::Proportional).cloned().unwrap_or_default();
    if let Some(du_lieu) = doc(&[r"C:\Windows\Fonts\segoeui.ttf"]) {
        fonts.font_data.insert("xg".into(), Arc::new(egui::FontData::from_owned(du_lieu)));
        xg.insert(0, "xg".into());
    }
    let mut xg_dam = dam.clone();
    if let Some(du_lieu) = doc(&[r"C:\Windows\Fonts\segoeuisb.ttf", r"C:\Windows\Fonts\segoeuib.ttf"]) {
        fonts.font_data.insert("xg_dam".into(), Arc::new(egui::FontData::from_owned(du_lieu)));
        xg_dam.insert(0, "xg_dam".into());
    }
    fonts.families.insert(egui::FontFamily::Name(crate::gui_xoa_ghim::HO_FONT_XG.into()), xg);
    fonts.families.insert(egui::FontFamily::Name(crate::gui_xoa_ghim::HO_FONT_XG_DAM.into()), xg_dam);
    let mut trang_dam = dam;
    if let Some(du_lieu) = doc(&FONT_TRANG_DAM) {
        fonts.font_data.insert("trang_dam".into(), Arc::new(egui::FontData::from_owned(du_lieu)));
        trang_dam.insert(0, "trang_dam".into());
    }
    fonts.families.insert(egui::FontFamily::Name(HO_FONT_TRANG.into()), trang);
    fonts.families.insert(egui::FontFamily::Name(HO_FONT_TRANG_DAM.into()), trang_dam);
    ctx.set_fonts(fonts);

    crate::gui_tach::bieu_tuong::dang_ky_svg(ctx);
    crate::gui_xoa_ghim::dang_ky_bieu_tuong(ctx);
    crate::gui_cau_hinh::bieu_tuong::dang_ky(ctx);
    ctx.set_theme(egui::ThemePreference::Light);
    ctx.all_styles_mut(|style| {
        use egui::{FontFamily::Proportional, FontId};
        style.visuals = egui::Visuals::light();
        style.text_styles = [
            (TextStyle::Heading, FontId::new(15.0, Proportional)),
            (TextStyle::Body, FontId::new(12.5, Proportional)),
            (TextStyle::Button, FontId::new(12.5, Proportional)),
            (TextStyle::Small, FontId::new(11.0, Proportional)),
            (TextStyle::Monospace, FontId::new(13.0, egui::FontFamily::Monospace)),
        ]
        .into();
        style.spacing.item_spacing = egui::vec2(6.0, 6.0);
        style.spacing.button_padding = egui::vec2(10.0, 4.0);
        style.spacing.interact_size.y = 26.0;

        let v = &mut style.visuals;
        v.override_text_color = Some(CHU);
        v.panel_fill = NEN;
        v.window_fill = NEN;
        v.extreme_bg_color = Color32::WHITE;
        v.text_edit_bg_color = Some(Color32::WHITE);
        v.faint_bg_color = NEN_XEN_KE; // màu dòng xen kẽ của bảng (striped)
        v.selection.bg_fill = Color32::from_rgb(0xCC, 0xE4, 0xF7);
        v.selection.stroke = Stroke::new(1.0, CHU);
        v.hyperlink_color = CHU;
        v.window_corner_radius = CornerRadius::same(4);
        v.window_stroke = Stroke::new(1.0, VIEN);
        for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.noninteractive, &mut v.widgets.open] {
            w.corner_radius = CornerRadius::same(3);
        }
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, VIEN_NHAT);
        v.widgets.inactive.weak_bg_fill = NUT;
        v.widgets.inactive.bg_fill = NUT;
        v.widgets.inactive.bg_stroke = Stroke::new(1.0, VIEN);
        v.widgets.hovered.weak_bg_fill = NUT_HOVER;
        v.widgets.hovered.bg_fill = NUT_HOVER;
        v.widgets.hovered.bg_stroke = Stroke::new(1.0, Color32::from_rgb(0x00, 0x78, 0xD7));
        v.widgets.active.weak_bg_fill = Color32::from_rgb(0xCC, 0xE4, 0xF7);
        v.widgets.active.bg_stroke = Stroke::new(1.0, Color32::from_rgb(0x00, 0x54, 0x99));
    });
}

/// Một dòng trong bảng kết quả
enum DongBang {
    Trang {
        o: Vec<String>,
        canh_bao: bool,
        /// Thứ tự file (0-based) và khổ của trang, dùng cho bộ lọc theo khổ
        file: usize,
        kho: Option<usize>,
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

struct DangDem {
    nhan: Receiver<SuKien>,
    dung: Arc<AtomicBool>,
    thu_muc: String,
    bat_dau: Instant,
    lan: crate::license::LanChay,
}

/// Thông tin khi luồng đếm kết thúc
struct DaXong {
    thu_muc: String,
    thoi_gian: Duration,
    da_dung: bool,
}

/// Nội dung popup "Đã đếm xong"
struct ThongBaoXong {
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

struct UngDung {
    thu_muc: String,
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
    dang_dem: Option<DangDem>,
    trang_thai: String,
    /// Quy tắc xếp khổ / quy A4 từ Cấu hình › Đếm trang A4
    quy_tac: dem_pdf::QuyTac,
    /// Quy tắc đã dùng cho lần đếm gần nhất (để nhắc khi người dùng đổi Cấu hình sau đó)
    quy_tac_da_dung: Option<dem_pdf::QuyTac>,
    thong_bao: Option<ThongBaoXong>,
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
    license: Arc<crate::license::KiemTra>,
    hop_license: Option<crate::hop_license::HopLicense>,
    /// Số file PDF của thư mục vừa chọn (quét nền, chưa đếm) — hiện ở "File PDF:" và thay lời giới thiệu bằng lời nhắc bấm Đếm.
    so_pdf: Option<usize>,
    /// Lần đếm gần nhất: (thư mục, số trang A4 quy đổi, số file) — tình trạng Làm tiếp gần đây.
    da_dem: Option<(String, f64, usize)>,
    quet_pdf: Option<Receiver<usize>>,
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
            license: crate::license::KiemTra::mac_dinh(),
            hop_license: None,
            so_pdf: None,
            da_dem: None,
            quet_pdf: None,
        }
    }
}

/// 5063 -> "5.063"
pub(crate) fn so_nguyen(n: usize) -> String {
    let s = n.to_string();
    let mut kq = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            kq.push('.');
        }
        kq.push(c);
    }
    kq
}

/// 885.5 -> "885,5"; 885.0 -> "885"
pub(crate) fn so_thuc(x: f64) -> String {
    let s = format!("{x:.2}");
    let (nguyen, thap_phan) = s.split_once('.').unwrap_or((&s, ""));
    let nguyen = nguyen.parse::<usize>().map(so_nguyen).unwrap_or_else(|_| nguyen.to_string());
    match thap_phan.trim_end_matches('0') {
        "" => nguyen,
        tp => format!("{nguyen},{tp}"),
    }
}

/// 65,4 giây -> "1 phút, 5,4 giây"
pub(crate) fn thoi_gian_phut_giay(t: Duration) -> String {
    let giay = t.as_secs_f64();
    let phut = (giay / 60.0).floor();
    let con_lai = format!("{:.1}", giay - phut * 60.0).replace('.', ",");
    format!("{} phút, {con_lai} giây", phut as u64)
}

/// Mở file bằng app mặc định (PDF: trình duyệt / Foxit…), hoặc mở thư mục bằng trình quản lý file
pub(crate) fn mo_bang_he_dieu_hanh(p: &Path) {
    let lenh = if cfg!(windows) { "explorer" } else if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
    let _ = std::process::Command::new(lenh).arg(p).spawn();
}

#[derive(Clone, Copy, PartialEq)]
enum CanLe {
    Trai,
    Giua,
    Phai,
}

pub(crate) const NEN_TIEU_DE: Color32 = Color32::from_rgb(0xEB, 0xEB, 0xEB);
pub(crate) const NEN_TAB: Color32 = Color32::from_rgb(0xF7, 0xF7, 0xF7);
pub(crate) const NEN_TAB_CHON: Color32 = Color32::from_rgb(0xDC, 0xEB, 0xFA);
pub(crate) const VIEN_TAB_CHON: Color32 = Color32::from_rgb(0x2F, 0x7B, 0xD9);
pub(crate) const NEN_XEN_KE: Color32 = Color32::from_rgb(0xF6, 0xF6, 0xF6);
/// Lề trái/phải trong mỗi ô để chữ không sát mép
const LE_O: f32 = 8.0;
const CAO_TIEU_DE: f32 = 26.0;
/// Cao dải tiêu đề tự vẽ trên macOS (bằng thanh tiêu đề hệ thống).
const CAO_DAI_TIEU_DE: f32 = 28.0;
/// Tự vẽ tiêu đề chữ thường thay chữ đậm của hệ thống — chỉ macOS.
const TIEU_DE_RIENG: bool = cfg!(target_os = "macos");
const CAO_DONG: f32 = 22.0;

/// Làm tròn một kích thước (điểm) về số pixel nguyên theo tỷ lệ màn hình.
/// Windows phóng 125%/175% làm 22pt = 27,5px → các hàng bị vẽ luân phiên 27/28px, nhìn to bé không đều.
fn tron_pixel(ui: &egui::Ui, diem: f32) -> f32 {
    let ppp = ui.ctx().pixels_per_point();
    (diem * ppp).round() / ppp
}
/// Các cột bảng chi tiết: tên, căn lề, độ rộng (None = cột File giãn theo cửa sổ)
const COT_BANG: [(&str, CanLe, Option<f32>); SO_COT] = [
    ("STT", CanLe::Giua, Some(76.0)),
    ("File (bấm để mở)", CanLe::Trai, None),
    ("Trang", CanLe::Phai, Some(48.0)),
    ("Chiều rộng", CanLe::Phai, Some(78.0)),
    ("Chiều cao", CanLe::Phai, Some(78.0)),
    ("Hướng", CanLe::Giua, Some(68.0)),
    ("Khổ", CanLe::Giua, Some(52.0)),
    ("Ký số", CanLe::Giua, Some(84.0)),
    ("DPI", CanLe::Giua, Some(58.0)),
    ("Cảnh báo", CanLe::Trai, Some(176.0)),
];

/// Một ô bảng có lề hai bên và căn trái / giữa / phải
fn o_bang(ui: &mut egui::Ui, chu: RichText, can: CanLe) {
    let nhan = egui::Label::new(chu).truncate();
    match can {
        CanLe::Trai => {
            ui.add_space(LE_O);
            ui.add(nhan);
        }
        CanLe::Giua => {
            ui.with_layout(Layout::centered_and_justified(egui::Direction::LeftToRight), |ui| ui.add(nhan));
        }
        CanLe::Phai => {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(LE_O);
                ui.add(nhan);
            });
        }
    }
}

/// Liên kết chữ kiểu web: rê chuột hiện gạch chân và con trỏ bàn tay; đang chọn thì in đậm, gạch chân;
/// không có dữ liệu thì chữ mờ, không bấm được. Trả về true khi được bấm.
fn lien_ket(ui: &mut egui::Ui, chu: RichText, dang_chon: bool, bat: bool) -> bool {
    let chu = if dang_chon { chu.dam() } else if bat { chu } else { chu.color(CHU_MO) };
    let phan_hoi = ui.add(egui::Label::new(chu).selectable(false).sense(if bat { egui::Sense::click() } else { egui::Sense::hover() }));
    if bat && (phan_hoi.hovered() || dang_chon) {
        let r = phan_hoi.rect;
        let mau = ui.style().visuals.override_text_color.unwrap_or(CHU);
        ui.painter().hline(r.x_range(), r.bottom(), Stroke::new(1.0, mau));
    }
    bat && phan_hoi.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// Nút copy vẽ bằng hình (hai tờ giấy chồng nhau), không phụ thuộc font có ký tự biểu tượng
fn nut_copy(ui: &mut egui::Ui, bat: bool) -> egui::Response {
    let (rect, phan_hoi) = ui.allocate_exact_size(egui::vec2(24.0, 24.0), if bat { egui::Sense::click() } else { egui::Sense::hover() });
    let painter = ui.painter();
    if bat && phan_hoi.hovered() {
        painter.rect_filled(rect, 4.0, NUT_HOVER);
    }
    let mau = if bat { CHU } else { CHU_MO };
    let net = Stroke::new(1.3, mau);
    let sau = egui::Rect::from_min_size(rect.min + egui::vec2(6.0, 5.0), egui::vec2(9.0, 11.0));
    let truoc = sau.translate(egui::vec2(3.5, 3.5));
    painter.rect_stroke(sau, 1.5, net, egui::StrokeKind::Middle);
    painter.rect(truoc, 1.5, if bat && phan_hoi.hovered() { NUT_HOVER } else { NEN }, net, egui::StrokeKind::Middle);
    if bat {
        phan_hoi.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        phan_hoi
    }
}

/// Lề ô đường dẫn có nút ⓧ ở cuối (chừa chỗ bên phải để chữ không chạy dưới nút).
pub(crate) const LE_O_CO_NUT_XOA: Margin = Margin { left: 8, right: 26, top: 4, bottom: 4 };

/// Nút ⓧ (x trong vòng tròn) ở cuối ô đường dẫn `o`; true khi bấm. Rê chuột → đậm lên.
pub(crate) fn nut_xoa_trong_o(ui: &mut egui::Ui, o: egui::Rect, ten: &str) -> bool {
    nut_xoa_tai(ui, egui::pos2(o.right() - 13.0, o.center().y), ten)
}

/// Nút ⓧ tâm `c` (dùng khi đuôi ô đã có thứ khác, vd mũi tên ô chọn).
pub(crate) fn nut_xoa_tai(ui: &mut egui::Ui, c: egui::Pos2, ten: &str) -> bool {
    let ph = ui.interact(egui::Rect::from_center_size(c, egui::vec2(20.0, 20.0)), ui.scope_id().with(("nut_xoa_o", ten)), egui::Sense::click());
    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, ten));
    let net = Stroke::new(1.2, if ph.hovered() { CHU } else { Color32::from_gray(0x99) });
    ui.painter().circle_stroke(c, 7.0, net);
    ui.painter().line_segment([c + egui::vec2(-3.0, -3.0), c + egui::vec2(3.0, 3.0)], net);
    ui.painter().line_segment([c + egui::vec2(3.0, -3.0), c + egui::vec2(-3.0, 3.0)], net);
    ph.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(ten).clicked()
}

pub(crate) fn nut(chu: &str) -> egui::Button<'static> {
    egui::Button::new(chu.to_owned()).min_size(egui::vec2(RONG_NUT, 26.0))
}

pub(crate) fn nut_mau(chu: &str, nen: Color32) -> egui::Button<'static> {
    egui::Button::new(RichText::new(chu.to_owned()).color(Color32::WHITE)).fill(nen).min_size(egui::vec2(RONG_NUT, 26.0))
}

impl UngDung {
    /// Xoá kết quả bảng về như lúc mới mở ứng dụng (giữ thư mục, hệ số, tuỳ chọn)
    fn xoa_ket_qua(&mut self) {
        self.dong.clear();
        self.kho_cua_file.clear();
        self.da_loc = None;
        self.bo_loc = BoLoc::TatCa;
        self.loc_ky_so = LocKySo::TatCa;
        self.thong_ke = ThongKe::default();
        self.tien_do = None;
        self.ket_qua_chep = None;
        self.da_chep_luc = None;
        self.thong_bao = None;
        self.thoi_gian_dem = None;
        self.file_cuoi = None;
        self.so_dong_da_cuon = 0;
        self.quy_tac_da_dung = None;
        self.trang_thai = String::new();
        self.so_pdf = None;
        self.quet_pdf = None;
    }

    /// Chọn thư mục mới: xoá kết quả cũ rồi quét nền số file PDF (cùng cách tìm như khi Đếm).
    /// Dòng Làm tiếp gần đây của thư mục đang chọn: kết quả lần đếm gần nhất, chưa đếm thì số file PDF.
    fn muc_gan_day(&self) -> Option<crate::gan_day::MucGanDay> {
        use crate::gan_day::{so, ChucNang, MucGanDay, TinhTrang};
        let tm = self.thu_muc.trim();
        if tm.is_empty() {
            return None;
        }
        let chu = match &self.da_dem {
            Some((d, a4, n)) if d.trim() == tm => format!("{} trang A4 · {} file", so(a4.round() as usize), so(*n)),
            _ => self.so_pdf.map_or_else(|| "Chưa đếm".into(), |n| format!("{} file PDF · chưa đếm", so(n))),
        };
        Some(MucGanDay::moi(ChucNang::Dem, tm, TinhTrang { chu, ..Default::default() }))
    }

    fn chon_thu_muc(&mut self, thu_muc: String, ctx: &egui::Context) {
        self.thu_muc = thu_muc;
        self.xoa_ket_qua();
        let tm = self.thu_muc.trim().to_string();
        if !Path::new(&tm).is_dir() {
            return;
        }
        let (gui, nhan) = mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let (bo, _nhan_bo) = mpsc::channel();
            let _ = gui.send(dem_pdf::tim_file_pdf(&tm, &AtomicBool::new(false), &bo).len());
            ctx.request_repaint();
        });
        self.quet_pdf = Some(nhan);
    }

    fn nhan_so_pdf(&mut self) {
        let Some(n) = &self.quet_pdf else { return };
        match n.try_recv() {
            Ok(so) => {
                self.so_pdf = Some(so);
                self.quet_pdf = None;
            }
            Err(TryRecvError::Disconnected) => self.quet_pdf = None,
            Err(TryRecvError::Empty) => {}
        }
    }

    fn bat_dau_dem(&mut self, ctx: &egui::Context) {
        let thu_muc = self.thu_muc.trim().to_string();
        if thu_muc.is_empty() {
            self.trang_thai = "Lỗi: hãy chọn thư mục chứa file PDF".into();
            return;
        }
        if !Path::new(&thu_muc).is_dir() {
            self.trang_thai = format!("Lỗi: không tìm thấy thư mục {thu_muc}");
            return;
        }
        let lan = match self.license.bat_dau(crate::license::ChucNang::Dem) {
            Ok(l) => l,
            Err(qd) => {
                self.hop_license = Some(crate::hop_license::HopLicense::moi(qd));
                return;
            }
        };
        let quy_tac = self.quy_tac;

        self.xoa_ket_qua();
        self.trang_thai = "Đang tìm file PDF…".into();

        let (gui, nhan) = mpsc::channel();
        let dung = Arc::new(AtomicBool::new(false));
        let (tm, dung_luong, ctx, kiem_tra_dpi, kiem_tra_ky) = (thu_muc.clone(), Arc::clone(&dung), ctx.clone(), self.kiem_tra_dpi, self.kiem_tra_ky);
        std::thread::spawn(move || {
            dem_pdf::dem_thu_muc(&tm, quy_tac, kiem_tra_dpi, kiem_tra_ky, &dung_luong, &gui);
            ctx.request_repaint();
        });
        self.quy_tac_da_dung = Some(quy_tac);
        self.dang_dem = Some(DangDem { nhan, dung, thu_muc, bat_dau: Instant::now(), lan });
    }

    fn them_dong(&mut self, s: String) {
        if let Some(duong_dan) = s.strip_prefix("Lỗi mở tệp: ") {
            self.thong_ke.loi += 1;
            self.dong.push(DongBang::Loi(duong_dan.to_string()));
            return;
        }
        let o: Vec<String> = s.split('\t').map(str::to_owned).collect();
        if o.len() != 9 || o[0] == "STT" {
            return; // dòng tiêu đề
        }
        // Các trang của một file đến liền nhau: đổi đường dẫn (phần trước " => trang: ") là sang file mới.
        // Đánh chỉ số file theo cách này nên không phụ thuộc cột STT và không thể cấp phát vô hạn
        let duong_dan = o[1].rsplit_once(" => trang: ").map_or(o[1].as_str(), |(d, _)| d);
        let file = match &self.file_cuoi {
            Some((d, i)) if d == duong_dan => *i,
            Some((_, i)) => i + 1,
            None => 0,
        };
        self.file_cuoi = Some((duong_dan.to_string(), file));
        if self.kho_cua_file.len() <= file {
            self.kho_cua_file.resize(file + 1, 0);
        }
        let kho = KHO.iter().position(|k| *k == o[5]);
        if let Some(k) = kho {
            self.kho_cua_file[file] |= 1 << k;
            self.thong_ke.theo_kho[k] += 1;
            if k == 0 {
                let so = |x: &str| x.trim().parse::<f64>().unwrap_or(0.0);
                self.thong_ke.kich_thuoc_a0.push((so(&o[2]), so(&o[3])));
            }
        }
        let canh_bao = !o[7].is_empty();
        self.thong_ke.trang += 1;
        if canh_bao {
            self.thong_ke.canh_bao += 1;
        }
        // Ký số là thuộc tính của file: đếm một lần ở trang đầu mỗi file
        if o[8] == "Có" && o[1].ends_with(" => trang: 1") {
            self.thong_ke.da_ky += 1;
        }
        self.dong.push(DongBang::Trang { o, canh_bao, file, kho });
    }

    /// Quy ra A4 = Σ (số trang khổ Ax × hệ số Ax) theo Cấu hình hiện tại
    fn quy_a4_hien_tai(&self) -> Option<f64> {
        let q = &self.quy_tac;
        // A0 lớn quy theo Cấu hình từng trang (cùng công thức với lõi đếm), các khổ khác theo hệ số
        let quy_a0: f64 = self.thong_ke.kich_thuoc_a0.iter().map(|&(r, c)| q.quy_a4(0, r, c)).sum();
        Some(dem_pdf::lam_tron_2((1..8).fold(quy_a0, |tong, k| tong + self.thong_ke.theo_kho[k] as f64 * q.he_so[k])))
    }

    /// Chỉ số các dòng hiện theo bộ lọc; tính lại khi đổi bộ lọc hoặc có thêm dòng
    fn dong_hien(&mut self) -> Option<&[usize]> {
        // Không lọc gì cả thì hiện toàn bộ (None)
        if self.bo_loc == BoLoc::TatCa && self.loc_ky_so == LocKySo::TatCa {
            return None;
        }
        let khoa = (self.bo_loc, self.loc_ky_so, self.dong.len());
        let can_tinh = !matches!(&self.da_loc, Some((k, _)) if *k == khoa);
        if can_tinh {
            let (bo_loc, loc_ky) = (self.bo_loc, self.loc_ky_so);
            let chon: Vec<usize> = self
                .dong
                .iter()
                .enumerate()
                .filter(|(_, d)| {
                    let hop_bo_loc = match (bo_loc, d) {
                        (BoLoc::TatCa, _) => true,
                        (BoLoc::CanhBao, DongBang::Trang { canh_bao, .. }) => *canh_bao,
                        (BoLoc::Loi, DongBang::Loi(_)) => true,
                        (BoLoc::Kho(k), DongBang::Trang { file, .. }) => self.kho_cua_file[*file] & (1 << k) != 0,
                        _ => false,
                    };
                    let hop_ky = match loc_ky {
                        LocKySo::TatCa => true,
                        LocKySo::Co => matches!(d, DongBang::Trang { o, .. } if o[8] == "Có"),
                    };
                    hop_bo_loc && hop_ky
                })
                .map(|(i, _)| i)
                .collect();
            self.da_loc = Some((khoa, chon));
        }
        self.da_loc.as_ref().map(|(_, v)| v.as_slice())
    }

    /// Nhận kết quả từ luồng đếm; trả về kết quả cuối cùng khi đếm xong
    fn nhan_su_kien(&mut self) -> Option<(KetQuaDem, DaXong)> {
        let dang_dem = self.dang_dem.as_ref()?;
        let mut moi = Vec::new();
        let mut xong = None;
        let mut mat_ket_noi = false;
        for _ in 0..SU_KIEN_MOI_KHUNG {
            match dang_dem.nhan.try_recv() {
                Ok(SuKien::Dong(s)) => moi.push(s),
                Ok(SuKien::DangTim(n)) => self.trang_thai = format!("Đang tìm file PDF… đã thấy {}", so_nguyen(n)),
                Ok(SuKien::TienDo(d, t)) => self.tien_do = Some((d, t)),
                Ok(SuKien::Xong(kq)) => {
                    xong = Some(kq);
                    break;
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    mat_ket_noi = true;
                    break;
                }
            }
        }
        for s in moi {
            self.them_dong(s);
        }
        if self.tien_do.is_some() {
            self.trang_thai.clear();
        }
        if mat_ket_noi {
            if let Some(dd) = self.dang_dem.take() {
                self.license.ket_thuc(&dd.lan, false);
            }
            self.trang_thai = "Lỗi: luồng đếm dừng bất thường".into();
            return None;
        }
        let kq = xong?;
        let dd = self.dang_dem.take()?;
        // Có kết quả là tính lượt (kể cả Dừng giữa chừng); không đếm được file nào → hoàn lượt
        self.license.ket_thuc(&dd.lan, !kq.dong_tong_hop.is_empty());
        let (thoi_gian, da_dung) = (dd.bat_dau.elapsed(), dd.dung.load(Ordering::Relaxed));
        Some((kq, DaXong { thu_muc: dd.thu_muc, thoi_gian, da_dung }))
    }

    /// Tự lưu vào <thư mục>/<tên thư mục>_dem.txt (ghi đè nếu đã có) rồi mở popup tóm tắt
    fn luu_va_thong_bao(&mut self, kq: &KetQuaDem, xong: DaXong) {
        self.ket_qua_chep = Some(kq.tong_hop.trim_start_matches('\n').to_string());
        self.thoi_gian_dem = Some(xong.thoi_gian);
        self.da_dem = Some((xong.thu_muc.clone(), kq.quy_a4.unwrap_or(0.0), kq.dong_tong_hop.len()));
        let duong_dan = dem_pdf::duong_dan_luu_mac_dinh(&xong.thu_muc);
        let ket_qua = match dem_pdf::luu_ket_qua(kq, &duong_dan) {
            Ok(_) => Ok(duong_dan),
            Err(e) => {
                self.trang_thai = format!("Lỗi khi ghi file {}: {e}", duong_dan.display());
                Err(format!("Không ghi được file kết quả: {e}"))
            }
        };
        // Gửi số liệu lên trạm ở luồng riêng (trạm ghi Sheet + xếp tin Telegram); chạy ngầm, im lặng khi lỗi.
        // Popup có dòng báo app gửi thống kê. Test (kể cả chụp ảnh màn hình) không gọi trạm thật
        let so_lieu = crate::tram::so_lieu_dem(&xong.thu_muc, kq, xong.thoi_gian);
        self.co_telegram = self.license.thong_ke("thong_ke_dem", move |_| so_lieu);
        let ten_thu_muc = Path::new(xong.thu_muc.trim_end_matches(['/', '\\'])).file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or(xong.thu_muc);
        self.thong_bao = Some(ThongBaoXong {
            ten_thu_muc,
            so_file_dem: kq.dong_tong_hop.len(),
            so_file_loi: kq.so_file_loi,
            so_trang: kq.tong_so_trang,
            quy_a4: kq.quy_a4.unwrap_or(0.0),
            thoi_gian: xong.thoi_gian,
            da_dung: xong.da_dung,
            ket_qua,
        });
    }

    fn hang_thu_muc(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        self.nhan_so_pdf();
        ui.horizontal(|ui| {
            let ranh = self.dang_dem.is_none();
            let nhan = ui.label("Chọn thư mục pdf:");
            let rong_o = ui.available_width() - 2.0 * (RONG_NUT + ui.spacing().item_spacing.x);
            let o = egui::TextEdit::singleline(&mut self.thu_muc).desired_width(rong_o).margin(LE_O_CO_NUT_XOA);
            let phan_hoi = ui.add_enabled(ranh, o).labelled_by(nhan.id);
            // ⓧ: bỏ thư mục, xoá kết quả — như lúc mới mở chức năng
            if ranh && !self.thu_muc.is_empty() && nut_xoa_trong_o(ui, phan_hoi.rect, "Xoá thư mục") {
                self.thu_muc.clear();
                self.xoa_ket_qua();
            }
            if ranh && phan_hoi.lost_focus() {
                if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    self.bat_dau_dem(&ctx);
                } else if self.dong.is_empty() {
                    // Gõ / dán đường dẫn rồi rời ô: quét số PDF như khi bấm Chọn
                    self.chon_thu_muc(self.thu_muc.clone(), &ctx);
                }
            }
            if ui.add_enabled(ranh, nut("Chọn")).clicked() {
                if let Some(p) = rfd::FileDialog::new().set_title("Chọn thư mục chứa PDF").pick_folder() {
                    // Chọn thư mục mới: xoá bảng kết quả cũ, quét số file PDF
                    self.chon_thu_muc(p.display().to_string(), &ctx);
                }
            }
            match &self.dang_dem {
                None => {
                    if ui.add(nut_mau("Đếm", XANH_LA)).clicked() {
                        self.bat_dau_dem(&ctx);
                    }
                }
                Some(d) if d.dung.load(Ordering::Relaxed) => {
                    ui.add_enabled(false, nut("Đang dừng"));
                }
                Some(d) => {
                    if ui.add(nut_mau("Dừng", DO)).clicked() {
                        d.dung.store(true, Ordering::Relaxed);
                    }
                }
            }
        });
    }

    /// Hàng hệ số A0..A7, chỉ hiện khi bấm nút "Hệ số"; giá trị màu xám, căn giữa ô
    /// Bấm vào một liên kết lọc: chọn bộ lọc đó, bấm lại bộ lọc đang chọn thì bỏ lọc
    fn bam_loc(&mut self, loc: BoLoc) {
        self.bo_loc = if self.bo_loc == loc { BoLoc::TatCa } else { loc };
    }

    fn dong_tom_tat(&mut self, ui: &mut egui::Ui) {
        let tk = self.thong_ke.clone();
        let so_file = self.tien_do.map(|(d, _)| d).or(self.so_pdf).unwrap_or(0);
        ui.horizontal(|ui| {
            let muc = |ui: &mut egui::Ui, nhan: &str, gia_tri: String| {
                ui.label(RichText::new(nhan).color(CHU_PHU));
                ui.label(RichText::new(gia_tri).dam());
                ui.add_space(14.0);
            };
            muc(ui, "File PDF:", so_nguyen(so_file));
            muc(ui, "Số trang:", so_nguyen(tk.trang));
            match self.quy_a4_hien_tai() {
                Some(q) => muc(ui, "Quy ra A4:", so_thuc(q)),
                None => {
                    ui.label(RichText::new("Quy ra A4:").color(CHU_PHU));
                    ui.label(RichText::new("?").dam().color(DO)).on_hover_text("Có ô hệ số không phải là số");
                    ui.add_space(14.0);
                }
            }
            // Cảnh báo và File lỗi là liên kết lọc như hàng Chi tiết
            for (nhan, so, loc) in [("Cảnh báo:", tk.canh_bao, BoLoc::CanhBao), ("File lỗi:", tk.loi, BoLoc::Loi)] {
                ui.label(RichText::new(nhan).color(CHU_PHU));
                let mau = if so > 0 { DO_SAM } else { CHU };
                if lien_ket(ui, RichText::new(so_nguyen(so)).color(mau), self.bo_loc == loc, so > 0) {
                    self.bam_loc(loc);
                }
                ui.add_space(14.0);
            }
            // Ký số: liên kết lọc nhanh các file đã ký số
            ui.label(RichText::new("Ký số:").color(CHU_PHU));
            let dang_loc_ky = self.loc_ky_so == LocKySo::Co;
            let mau_ky = if tk.da_ky > 0 { XANH_COBALT } else { CHU };
            if lien_ket(ui, RichText::new(so_nguyen(tk.da_ky)).color(mau_ky), dang_loc_ky, tk.da_ky > 0) {
                self.loc_ky_so = if dang_loc_ky { LocKySo::TatCa } else { LocKySo::Co };
            }
            ui.add_space(14.0);

            // Nút copy ngay sau "File lỗi": chép khối "KẾT QUẢ ĐẾM", chỉ bấm được sau khi đếm xong
            let co_ket_qua = self.dang_dem.is_none() && self.ket_qua_chep.is_some();
            let nut = nut_copy(ui, co_ket_qua);
            let nut = if co_ket_qua { nut.on_hover_text("Sao chép kết quả đếm") } else { nut.on_hover_text("Chỉ sao chép được sau khi đếm xong") };
            if co_ket_qua && nut.clicked() {
                if let Some(chu) = &self.ket_qua_chep {
                    ui.ctx().copy_text(chu.clone());
                    self.da_chep_luc = Some(Instant::now());
                }
            }
            if let Some(luc) = self.da_chep_luc {
                if luc.elapsed() < Duration::from_secs(2) {
                    ui.add_space(6.0);
                    ui.label(RichText::new("Đã sao chép").color(CHU_PHU));
                    ui.ctx().request_repaint_after(Duration::from_millis(200));
                } else {
                    self.da_chep_luc = None;
                }
            }

            let quy_tac_doi = self.quy_tac_da_dung.is_some_and(|cu| cu != self.quy_tac);
            if quy_tac_doi && self.dang_dem.is_none() {
                ui.add_space(14.0);
                ui.label(RichText::new("Cấu hình quy A4 đã đổi – bấm Đếm để đếm và ghi lại file kết quả").italics().color(CHU_PHU));
            }

            // Bên phải: Check ký số, Check DPI, liên kết Hệ số
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_enabled(self.dang_dem.is_none(), egui::Checkbox::new(&mut self.kiem_tra_dpi, "Check DPI")).on_hover_text(
                    "Tính DPI ảnh scan và cảnh báo trang có DPI khác 300.\nChạy nội dung từng trang nên chậm với tài liệu văn bản nhiều trang; tắt để đếm nhanh.",
                );
                ui.add_space(6.0);
                ui.add_enabled(self.dang_dem.is_none(), egui::Checkbox::new(&mut self.kiem_tra_ky, "Check ký số")).on_hover_text(
                    "Kiểm tra từng file PDF đã ký số hay chưa (đọc AcroForm, một lần mỗi file).\nNhẹ hơn Check DPI nhiều.",
                );
            });
        });
    }

    /// Thanh tab lọc liền khối ở đầu bảng: Tất cả, A0..A7 chia đều, không có khe.
    /// Tab đang chọn nền xanh nhạt + gạch xanh ở đáy; bấm lại tab đang chọn thì về Tất cả.
    fn thanh_tab_loc(&mut self, ui: &mut egui::Ui) {
        const CAO_TAB: f32 = 30.0;
        // Trải hết bề ngang khung bảng (kể cả lề trong 2px mỗi bên)
        let (vung, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), CAO_TAB), egui::Sense::hover());
        let vung = vung.expand2(egui::vec2(2.0, 0.0));
        let rong = vung.width() / 9.0;
        let painter = ui.painter().clone();
        let mut bam: Option<BoLoc> = None;

        let muc: Vec<(BoLoc, String, bool)> = std::iter::once((BoLoc::TatCa, format!("Tất cả ({})", so_nguyen(self.dong.len())), true))
            .chain((0..8).map(|k| {
                let n = self.thong_ke.theo_kho[k];
                (BoLoc::Kho(k), format!("{} ({})", KHO[k], so_nguyen(n)), n > 0)
            }))
            .collect();

        for (i, (loc, chu, bat)) in muc.into_iter().enumerate() {
            let o = egui::Rect::from_min_size(vung.min + egui::vec2(i as f32 * rong, 0.0), egui::vec2(rong, CAO_TAB));
            let phan_hoi = ui.interact(o, ui.scope_id().with(("tab_loc", i)), if bat { egui::Sense::click() } else { egui::Sense::hover() });
            let dang_chon = self.bo_loc == loc;
            let nen = if dang_chon {
                NEN_TAB_CHON
            } else if bat && phan_hoi.hovered() {
                NUT_HOVER
            } else {
                NEN_TAB
            };
            painter.rect_filled(o, 0.0, nen);
            if dang_chon {
                let day = egui::Rect::from_min_max(egui::pos2(o.left(), o.bottom() - 2.0), o.max);
                painter.rect_filled(day, 0.0, VIEN_TAB_CHON);
            }
            let mut chu = RichText::new(chu);
            chu = if dang_chon { chu.dam() } else if bat { chu } else { chu.color(CHU_MO) };
            let galley = egui::WidgetText::from(chu).into_galley(ui, Some(egui::TextWrapMode::Truncate), o.width() - 8.0, TextStyle::Button);
            painter.galley(o.center() - galley.size() / 2.0, galley, CHU);
            if bat && phan_hoi.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                bam = Some(loc);
            }
        }
        painter.hline(vung.x_range(), vung.bottom(), Stroke::new(1.0, VIEN));

        match bam {
            Some(BoLoc::TatCa) => self.bo_loc = BoLoc::TatCa,
            Some(loc) => self.bam_loc(loc),
            None => {}
        }
    }

    fn bang_ket_qua(&mut self, ui: &mut egui::Ui) {
        let khung = egui::Frame::new().fill(Color32::WHITE).inner_margin(Margin::symmetric(2, 0));
        let khung_bang = khung.show(ui, |ui| {
            // Thanh tab lọc là phần trên cùng của bảng, ngay sau là tiêu đề cột
            self.thanh_tab_loc(ui);
            ui.add_space(-ui.spacing().item_spacing.y);
            if self.dong.is_empty() {
                // Đã chọn thư mục (chưa đếm): thay lời giới thiệu bằng lời nhắc bước tiếp theo
                let nhac = if self.dang_dem.is_some() {
                    Some("Đang đọc file…")
                } else if self.quet_pdf.is_some() {
                    Some("Đang tìm file PDF…")
                } else {
                    match self.so_pdf {
                        Some(0) => Some("Thư mục không có file PDF nào — chọn thư mục khác"),
                        Some(_) => Some("Bấm nút Đếm để thực hiện tiếp"),
                        None => None,
                    }
                };
                if let Some(chu) = nhac {
                    ui.allocate_ui_with_layout(ui.available_size(), Layout::centered_and_justified(egui::Direction::TopDown), |ui| {
                        ui.label(RichText::new(chu).color(CHU_PHU));
                    });
                } else {
                    let bam = crate::gioi_thieu::ve(ui, &crate::gioi_thieu::DEM);
                    // Khung trắng kéo hết chiều cao (như các màn khác), không dừng ngay dưới khối giới thiệu
                    ui.allocate_space(ui.available_size());
                    if bam == Some(crate::gioi_thieu::Bam::Chon) {
                        // Link "Chọn" trong giới thiệu = nút Chọn
                        if let Some(p) = rfd::FileDialog::new().set_title("Chọn thư mục chứa PDF").pick_folder() {
                            self.chon_thu_muc(p.display().to_string(), ui.ctx());
                        }
                    }
                }
                return;
            }
            let bo_loc = self.bo_loc;
            let loc: Option<Vec<usize>> = self.dong_hien().map(<[usize]>::to_vec);
            let so_dong = loc.as_ref().map_or(self.dong.len(), Vec::len);
            // Số file pdf trong phần đang hiển thị: không lọc thì lấy tổng (O(1)),
            // có lọc thì đếm file khác nhau trong danh sách đã lọc (nhỏ)
            let so_file = match &loc {
                None => self.tien_do.map_or(0, |(d, _)| d),
                Some(v) => {
                    let mut files = std::collections::HashSet::new();
                    let mut loi = 0usize;
                    for &i in v {
                        match &self.dong[i] {
                            DongBang::Trang { file, .. } => {
                                files.insert(*file);
                            }
                            DongBang::Loi(_) => loi += 1,
                        }
                    }
                    files.len() + loi
                }
            };
            // Chừa chỗ cho dòng chân (số dòng / số file) ở đáy bảng: bảng chiếm phần còn lại
            const CAO_CHAN: f32 = 28.0;
            // Khe giữa các dòng và chiều cao dòng/tiêu đề/chân làm tròn về pixel nguyên để mọi hàng cao bằng nhau
            let khe = tron_pixel(ui, ui.spacing().item_spacing.y);
            ui.spacing_mut().item_spacing.y = khe;
            let cao_tieu_de = tron_pixel(ui, CAO_TIEU_DE);
            let cao_dong = tron_pixel(ui, CAO_DONG + khe) - khe;
            let cao_chan = tron_pixel(ui, CAO_CHAN);
            let cao_bang = (ui.available_height() - cao_chan).max(60.0);
            let rong_bang = ui.available_width();
            let file_can_mo = ui.allocate_ui_with_layout(egui::vec2(rong_bang, cao_bang), Layout::top_down(Align::Min), |ui| {
                let mut file_can_mo: Option<String> = None;

                // Nền xám nhạt và đường kẻ dưới cho hàng tiêu đề
                let khe = ui.spacing().item_spacing.y;
                let vung_dau = egui::Rect::from_min_size(ui.cursor().min - egui::vec2(2.0, 0.0), egui::vec2(ui.available_width() + 4.0, cao_tieu_de + khe / 2.0));
                ui.painter().rect_filled(vung_dau, 0.0, NEN_TIEU_DE);
                ui.painter().hline(vung_dau.x_range(), vung_dau.bottom(), Stroke::new(1.0, VIEN_NHAT));

                // resizable: kéo mép cột để đổi độ rộng; dùng Column::initial để cột co giãn được
                // Có dòng mới (đang đếm, hoặc đợt cuối tới cùng khung hình với "Xong"): cuộn theo dòng mới nhất.
                // Vẽ thêm một khung để bảng biết kích thước nội dung mới rồi mới cuộn chắc chắn
                let cuon_cuoi = so_dong > 0 && (self.dang_dem.is_some() || self.dong.len() != self.so_dong_da_cuon);
                if cuon_cuoi {
                    ui.ctx().request_repaint();
                }
                // striped: bảng tự tô xen kẽ theo đúng bước dòng (tự vẽ theo ô sẽ lệch trên Windows)
                let mut bang = TableBuilder::new(ui).striped(true).resizable(true).stick_to_bottom(true).auto_shrink(false).cell_layout(Layout::left_to_right(Align::Center));
                if cuon_cuoi {
                    bang = bang.scroll_to_row(so_dong - 1, Some(Align::BOTTOM));
                }
            for (_, _, rong) in COT_BANG {
                bang = bang.column(match rong {
                    Some(w) => Column::initial(w).at_least(36.0).clip(true),
                    None => Column::remainder().at_least(120.0).clip(true),
                });
            }
            bang.header(cao_tieu_de, |mut h| {
                for (ten, can, _) in COT_BANG.iter() {
                    h.col(|ui| o_bang(ui, RichText::new(*ten), *can));
                }
            })
            .body(|body| {
                body.rows(cao_dong, so_dong, |mut row| {
                    let i = loc.as_ref().map_or(row.index(), |v| v[row.index()]);
                    match &self.dong[i] {
                        DongBang::Loi(duong_dan) => {
                            let ten = Path::new(duong_dan).file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| duong_dan.clone());
                            row.col(|ui| {
                                o_bang(ui,RichText::new("—").color(CHU_PHU), CanLe::Giua);
                            });
                            row.col(|ui| {
                                ui.add_space(LE_O);
                                ui.add(egui::Label::new(RichText::new(&ten).color(DO_SAM)).truncate()).on_hover_text(duong_dan);
                            });
                            for _ in 2..SO_COT - 1 {
                                row.col(|_| {});
                            }
                            row.col(|ui| o_bang(ui, RichText::new("Không mở được file").color(DO_SAM), CanLe::Trai));
                        }
                        DongBang::Trang { o, kho, .. } => {
                            let (duong_dan, so_trang) = o[1].rsplit_once(" => trang: ").unwrap_or((&o[1], ""));
                            let ten = Path::new(duong_dan).file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                            // Khi lọc theo khổ: in đậm các trang đúng khổ đó
                            let dam = matches!(bo_loc, BoLoc::Kho(k) if *kho == Some(k));
                            let chu = |s: &str| if dam { RichText::new(s).dam() } else { RichText::new(s) };
                            row.col(|ui| {
                                o_bang(ui,chu(&o[0]).color(CHU_PHU), CanLe::Giua);
                            });
                            row.col(|ui| {
                                ui.add_space(LE_O);
                                let lien_ket = ui.add(egui::Label::new(chu(&ten)).truncate().sense(egui::Sense::click())).on_hover_text(format!("{duong_dan}\nBấm để mở file PDF"));
                                let lien_ket = lien_ket.on_hover_cursor(egui::CursorIcon::PointingHand);
                                if lien_ket.hovered() {
                                    let r = lien_ket.rect;
                                    ui.painter().hline(r.x_range(), r.bottom() - 1.0, Stroke::new(1.0, CHU));
                                }
                                if lien_ket.clicked() {
                                    file_can_mo = Some(duong_dan.to_string());
                                }
                            });
                            // Cột 2..6: Trang, Chiều rộng, Chiều cao, Hướng, Khổ
                            let gia_tri = [so_trang, &o[2], &o[3], &o[4], &o[5]];
                            for (c, gt) in gia_tri.into_iter().enumerate() {
                                row.col(|ui| o_bang(ui, chu(gt), COT_BANG[c + 2].1));
                            }
                            // Ký số (o[8]) đứng trước DPI: "Có" tô xanh cobalt; còn lại ("Không"/"-") để đen
                            let mau_ky = if o[8] == "Có" { XANH_COBALT } else { CHU };
                            row.col(|ui| o_bang(ui, RichText::new(&o[8]).color(mau_ky), CanLe::Giua));
                            row.col(|ui| o_bang(ui, chu(&o[6]), CanLe::Giua)); // DPI
                            row.col(|ui| o_bang(ui, RichText::new(&o[7]).color(DO_SAM), CanLe::Trai)); // Cảnh báo
                        }
                    }
                });
                });

                file_can_mo
            })
            .inner;

            self.so_dong_da_cuon = self.dong.len();
            if let Some(p) = file_can_mo {
                mo_bang_he_dieu_hanh(Path::new(&p));
            }

            // Dòng chân: nền xám mờ, canh giữa theo chiều dọc.
            // Trái: thời gian đếm (chạy khi đang đếm, giữ lại khi xong) · Phải: số dòng / số file đang hiển thị
            egui::Frame::new().fill(NEN_XEN_KE).inner_margin(Margin { left: 10, right: 12, top: 0, bottom: 0 }).show(ui, |ui| {
                let rong = ui.available_width();
                ui.allocate_ui_with_layout(egui::vec2(rong, cao_chan), Layout::left_to_right(Align::Center), |ui| {
                    // Đồng hồ: khi đang đếm thì chạy; đếm xong vẫn hiện nếu bảng có kết quả
                    let giay = match &self.dang_dem {
                        Some(d) => Some(d.bat_dau.elapsed().as_secs()),
                        None if !self.dong.is_empty() => self.thoi_gian_dem.map(|t| t.as_secs()),
                        None => None,
                    };
                    if let Some(s) = giay {
                        // Không xuống dòng: dòng chân chỉ cao một dòng, chữ bị gói sẽ mất phần sau
                        ui.add(egui::Label::new(RichText::new(format!("Thời gian đếm: {}:{:02}", s / 60, s % 60)).small().color(CHU_PHU)).extend());
                        if self.dang_dem.is_some() {
                            // Ép vẽ lại đều đặn để đồng hồ chạy ngay cả khi chưa có dòng mới
                            ui.ctx().request_repaint_after(Duration::from_millis(250));
                        }
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let chan = format!("Hiển thị: {} dòng ; {} file pdf", so_nguyen(so_dong), so_nguyen(so_file));
                        ui.add(egui::Label::new(RichText::new(chan).small().color(CHU_PHU)).extend());
                    });
                });
            });
        });
        // Vẽ viền sau cùng, nằm trên nền tiêu đề và nền dòng xen kẽ, để viền liền ở mọi dòng
        ui.painter().rect_stroke(khung_bang.response.rect, 0.0, Stroke::new(1.0, VIEN), egui::StrokeKind::Inside);
    }

    fn thanh_trang_thai(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| self.thanh_tien_do(ui));
    }

    /// Thanh tiến độ xám kiểu bản Python: "100% (48/48 files)"; khi có lỗi thì hiện lỗi thay thế
    fn thanh_tien_do(&self, ui: &mut egui::Ui) {
        if self.trang_thai.starts_with("Lỗi") {
            ui.label(RichText::new(&self.trang_thai).color(DO_SAM));
            return;
        }
        let (ty_le, chu) = match self.tien_do {
            Some((d, t)) if t > 0 => (d as f32 / t as f32, format!("{}% ({d}/{t} files)", d * 100 / t)),
            Some(_) => (1.0, "Không có file PDF nào".to_string()),
            None => (0.0, self.trang_thai.clone()),
        };
        // Chữ "% (x/y files)" vẽ vào chính giữa thanh (mặc định egui đặt chữ lệch trái)
        let thanh = ui.add(egui::ProgressBar::new(ty_le).desired_width(ui.available_width()).desired_height(20.0).fill(XAM_TIEN_DO).corner_radius(3));
        ui.painter().text(thanh.rect.center(), egui::Align2::CENTER_CENTER, chu, TextStyle::Body.resolve(ui.style()), CHU);
    }

    /// Popup kiểu hộp thoại: phần đầu (tiêu đề, thư mục), phần thông tin 2 cột, phần nút căn phải
    fn popup_xong(&mut self, ctx: &egui::Context) {
        let co_telegram = self.co_telegram;
        let chep = self.ket_qua_chep.clone();
        let Some(tb) = &self.thong_bao else {
            return;
        };
        const RONG: f32 = 420.0;
        const BO_GOC: u8 = 6;
        let (mut mo, mut dong) = (false, false);
        let khung = egui::Frame::popup(&ctx.global_style()).fill(Color32::WHITE).stroke(Stroke::new(1.0, VIEN)).inner_margin(Margin::ZERO).corner_radius(BO_GOC);
        let phan_hoi = egui::Modal::new(egui::Id::unique("popup_xong")).frame(khung).show(ctx, |ui| {
            ui.set_width(RONG);
            ui.spacing_mut().item_spacing.y = 0.0;
            // Chữ trong popup nhỏ hơn cửa sổ chính một chút cho cân đối với khung 420px
            ui.style_mut().text_styles.insert(TextStyle::Body, egui::FontId::proportional(12.0));

            // Phần đầu: nền xám nhạt, tiêu đề và tên thư mục
            let dau = CornerRadius { nw: BO_GOC, ne: BO_GOC, sw: 0, se: 0 };
            egui::Frame::new().fill(NEN_TIEU_DE).corner_radius(dau).inner_margin(Margin { left: 20, right: 20, top: 14, bottom: 12 }).show(ui, |ui| {
                ui.set_width(RONG - 40.0);
                ui.spacing_mut().item_spacing.y = 4.0;
                // Một dòng: "Đã đếm xong" + tên thư mục in đậm
                let tieu_de = if tb.da_dung { "Đã dừng đếm " } else { "Đã đếm xong " };
                let mut dong_tieu_de = egui::text::LayoutJob::default();
                let co_chu = egui::FontId::proportional(14.0);
                dong_tieu_de.append(tieu_de, 0.0, egui::TextFormat { font_id: co_chu, color: CHU, ..Default::default() });
                dong_tieu_de.append(&tb.ten_thu_muc, 0.0, egui::TextFormat { font_id: egui::FontId::new(14.0, egui::FontFamily::Name(HO_FONT_DAM.into())), color: CHU, ..Default::default() });
                ui.add(egui::Label::new(dong_tieu_de).truncate());
            });
            ui.painter().hline(ui.max_rect().x_range(), ui.cursor().top(), Stroke::new(1.0, VIEN_NHAT));

            // Phần thông tin: nhãn xám bên trái, giá trị đậm bên phải, thẳng hàng
            egui::Frame::new().inner_margin(Margin { left: 20, right: 20, top: 16, bottom: 16 }).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                egui::Grid::new("thong_tin_xong").num_columns(2).spacing([18.0, 10.0]).show(ui, |ui| {
                    ui.label(RichText::new("Số file pdf:").color(CHU_PHU));
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        ui.label(RichText::new(format!("{} (đếm),", so_nguyen(tb.so_file_dem))).dam());
                        ui.label(RichText::new(format!("{} (lỗi)", so_nguyen(tb.so_file_loi))).dam().color(if tb.so_file_loi > 0 { DO_SAM } else { CHU }));
                    });
                    ui.end_row();
                    ui.label(RichText::new("Số trang:").color(CHU_PHU));
                    ui.label(RichText::new(format!("{} (không quy) / {} (quy A4)", so_nguyen(tb.so_trang), so_thuc(tb.quy_a4))).dam());
                    ui.end_row();
                    ui.label(RichText::new("Thời gian đếm:").color(CHU_PHU));
                    ui.label(RichText::new(thoi_gian_phut_giay(tb.thoi_gian)).dam());
                    ui.end_row();
                });
                if let Err(e) = &tb.ket_qua {
                    ui.add_space(10.0);
                    ui.colored_label(DO_SAM, e.as_str());
                }
                if co_telegram {
                    // Báo công khai cho người dùng: app gửi thống kê sử dụng về quản trị viên
                    ui.add_space(10.0);
                    ui.add(egui::Label::new(RichText::new(THONG_BAO_THONG_KE).small().color(CHU_PHU)).truncate())
                        .on_hover_text("Sau mỗi lần đếm xong, app gửi tên người dùng, tên máy, địa chỉ MAC, thư mục và số trang đã đếm về nhóm Telegram của quản trị viên");
                }
            });
            ui.painter().hline(ui.max_rect().x_range(), ui.cursor().top(), Stroke::new(1.0, VIEN_NHAT));

            // Phần nút: nền xám như cửa sổ chính.
            // Trái: Mở kết quả (nền như nút thường) · Giữa: Copy dữ liệu · Phải: Đóng
            let cuoi = CornerRadius { nw: 0, ne: 0, sw: BO_GOC, se: BO_GOC };
            egui::Frame::new().fill(NEN).corner_radius(cuoi).inner_margin(Margin { left: 20, right: 20, top: 12, bottom: 12 }).show(ui, |ui| {
                ui.set_width(RONG - 40.0);
                // Ba nút cùng độ rộng, căn giữa mỗi cột đều nhau → khoảng cách giữa các nút bằng nhau
                let rong_nut = egui::vec2(104.0, 28.0);
                ui.columns(3, |c| {
                    c[0].with_layout(Layout::top_down(Align::Center), |ui| {
                        if tb.ket_qua.is_ok() {
                            mo = ui.add(nut("Mở kết quả").min_size(rong_nut)).clicked();
                        }
                    });
                    c[1].with_layout(Layout::top_down(Align::Center), |ui| {
                        if ui.add_enabled(chep.is_some(), nut("Copy dữ liệu").min_size(rong_nut)).clicked() {
                            if let Some(s) = &chep {
                                ui.ctx().copy_text(s.clone());
                            }
                        }
                    });
                    c[2].with_layout(Layout::top_down(Align::Center), |ui| {
                        dong = ui.add(nut("Đóng").min_size(rong_nut)).clicked();
                    });
                });
            });
        });
        if mo {
            if let Ok(p) = &tb.ket_qua {
                mo_bang_he_dieu_hanh(p);
            }
        }
        if mo || dong || phan_hoi.should_close() {
            self.thong_bao = None;
        }
    }
}

impl eframe::App for UngDung {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.ve(ui);
    }
}

impl UngDung {
    /// Màn Đếm trang A4.
    fn ve(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        if let Some((kq, xong)) = self.nhan_su_kien() {
            self.luu_va_thong_bao(&kq, xong);
        }
        if let Some(h) = &mut self.hop_license {
            use crate::hop_license::KetQuaHop;
            match h.ve(&ctx, &self.license) {
                KetQuaHop::Mo => {}
                KetQuaHop::Dong => self.hop_license = None,
                KetQuaHop::DuocChay => {
                    self.hop_license = None;
                    self.bat_dau_dem(&ctx);
                }
            }
        }
        if self.dang_dem.is_some() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }

        egui::Panel::bottom("trang_thai").frame(egui::Frame::new().fill(NEN).inner_margin(Margin { left: 12, right: 12, top: 4, bottom: 8 })).show(ui, |ui| self.thanh_trang_thai(ui));
        egui::CentralPanel::default().frame(egui::Frame::new().fill(NEN).inner_margin(Margin { left: 12, right: 12, top: 10, bottom: 4 })).show(ui, |ui| {
            self.hang_thu_muc(ui);
            ui.add_space(2.0);
            self.dong_tom_tat(ui);
            ui.add_space(4.0);
            self.bang_ket_qua(ui);
        });

        self.popup_xong(&ctx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::boc_tach::mo_hinh::NhaCungCap;

    #[test]
    fn xuat_nhap_phien_chi_o_tach_boc_tach_xoa_ghim_khi_da_mo_thu_muc() {
        let d = std::env::temp_dir().join(format!("dema4_menu_phien_{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let mut app = UngDungChinh::default();
        for man in [Man::TrangChu, Man::Dem, Man::MucLuc] {
            app.man = man;
            assert!(app.thu_muc_phien().is_none());
        }
        app.man = Man::BocTach;
        assert!(app.thu_muc_phien().is_none(), "chưa chọn thư mục");
        app.boc_tach.thu_muc = d.display().to_string();
        assert_eq!(app.thu_muc_phien(), Some(d.clone()));
        app.man = Man::XoaGhim;
        assert!(app.thu_muc_phien().is_none(), "Xóa ghim chưa mở thư mục");
        app.xoa_ghim.thu_muc = Some(d.clone());
        assert_eq!(app.thu_muc_phien(), Some(d.clone()));
        app.man = Man::Tach;
        app.tach.thu_muc = d.join("khong_co").display().to_string();
        assert!(app.thu_muc_phien().is_none(), "thư mục không tồn tại");
        assert_eq!(ViecDangChay { phien: true, ..Default::default() }.mo_ta().as_deref(), Some("xuất / nhập phiên làm việc — chờ xong"), "đang xuất / nhập → khoá menu, đóng app thì hỏi");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn dong_app_hoi_khi_bat_ky_chuc_nang_nao_dang_chay() {
        let khong = ViecDangChay::default();
        assert_eq!(khong.mo_ta(), None, "không chạy gì → đóng luôn");
        let boc = ViecDangChay { boc_tach: Some((12, 40)), ..Default::default() };
        assert_eq!(boc.mo_ta().as_deref(), Some("bóc tách 12/40 file — file đang đọc dở sẽ mất, lượt gọi mô hình đã tốn"));
        assert_eq!(ViecDangChay { dem: true, ..Default::default() }.mo_ta().as_deref(), Some("đếm trang"));
        assert_eq!(ViecDangChay { muc_luc: true, ..Default::default() }.mo_ta().as_deref(), Some("sinh mục lục"));
        assert_eq!(ViecDangChay { tach: true, ..Default::default() }.mo_ta().as_deref(), Some("tách văn bản"));
        assert_eq!(ViecDangChay { phan_tich: true, ..Default::default() }.mo_ta().as_deref(), Some("phân tích"));
    }

    #[test]
    fn windows_khong_do_vulkan_tru_khi_ep_bang_bien_moi_truong() {
        use eframe::wgpu::Backends;
        let w = backend_wgpu(true, None);
        assert!(!w.contains(Backends::VULKAN), "driver Vulkan Intel cũ crash khi bị dò");
        assert!(w.contains(Backends::DX12) && w.contains(Backends::GL));
        assert_eq!(backend_wgpu(true, Some("  ")), w, "biến rỗng = mặc định");
        assert_eq!(backend_wgpu(true, Some("vulkan")), Backends::VULKAN, "WGPU_BACKEND vẫn ép được để chẩn đoán");
        assert_eq!(backend_wgpu(true, Some("gl")), Backends::GL);
        assert_eq!(backend_wgpu(false, None), Backends::PRIMARY | Backends::GL, "macOS / Linux giữ như cũ");
    }

    #[test]
    fn dinh_dang_so_kieu_viet_nam() {
        assert_eq!(so_nguyen(5063), "5.063");
        assert_eq!(so_nguyen(999), "999");
        assert_eq!(so_nguyen(1234567), "1.234.567");
        assert_eq!(so_thuc(885.0), "885");
        assert_eq!(so_thuc(885.5), "885,5");
        assert_eq!(so_thuc(12345.126), "12.345,13");
        assert_eq!(thoi_gian_phut_giay(Duration::from_millis(65_400)), "1 phút, 5,4 giây");
        assert_eq!(thoi_gian_phut_giay(Duration::from_millis(1_900)), "0 phút, 1,9 giây");
    }

    fn app_mau(noi_dung: &str) -> UngDung {
        let mut app = UngDung::default();
        for dong in noi_dung.lines() {
            app.them_dong(dong.to_string());
        }
        app
    }

    #[test]
    fn loc_theo_kho_hien_moi_trang_cua_file_co_kho_do() {
        let noi_dung = "1/2\t/a/x.pdf => trang: 1\t595.0\t842.0\tDoc\tA4\t300\t\t-\n\
                        1/2\t/a/x.pdf => trang: 2\t842.0\t1191.0\tDoc\tA3\t300\t\t-\n\
                        2/2\t/a/y.pdf => trang: 1\t595.0\t842.0\tDoc\tA4\t300\tSat nguong A5 (90%)\tCó";
        let mut app = app_mau(noi_dung);
        app.bo_loc = BoLoc::Kho(3); // A3: chỉ file x.pdf, cả 2 trang
        assert_eq!(app.dong_hien().unwrap(), &[0, 1]);
        app.bo_loc = BoLoc::Kho(4); // A4: cả 2 file
        assert_eq!(app.dong_hien().unwrap(), &[0, 1, 2]);
        app.bo_loc = BoLoc::CanhBao;
        assert_eq!(app.dong_hien().unwrap(), &[2]);
        app.them_dong("Lỗi mở tệp: /a/z.pdf".into());
        app.bo_loc = BoLoc::Loi;
        assert_eq!(app.dong_hien().unwrap(), &[3]);
        app.bo_loc = BoLoc::CanhBao; // lỗi không lẫn vào cảnh báo
        assert_eq!(app.dong_hien().unwrap(), &[2]);
        app.bo_loc = BoLoc::TatCa;
        assert!(app.dong_hien().is_none());

        // Lọc theo cột Ký số: x.pdf (2 trang) = "-", y.pdf (1 trang) = "Có"
        app.loc_ky_so = LocKySo::Co;
        assert_eq!(app.dong_hien().unwrap(), &[2]);
        app.loc_ky_so = LocKySo::TatCa;
        // Kết hợp tab A4 + ký số Có: chỉ trang A4 của y.pdf
        app.bo_loc = BoLoc::Kho(4);
        app.loc_ky_so = LocKySo::Co;
        assert_eq!(app.dong_hien().unwrap(), &[2]);
    }

    #[test]
    fn quy_a4_tinh_lai_khi_doi_he_so() {
        let mut app = app_mau("1/1\t/a/x.pdf => trang: 1\t595.0\t842.0\tDoc\tA4\t300\t\t-\n1/1\t/a/x.pdf => trang: 2\t842.0\t1191.0\tDoc\tA3\t300\t\t-");
        assert_eq!(app.quy_a4_hien_tai(), Some(3.0)); // mặc định: 1 trang A4 × 1 + 1 trang A3 × 2
        app.quy_tac.he_so[3] = 2.5;
        assert_eq!(app.quy_a4_hien_tai(), Some(3.5));
    }

    #[test]
    fn trang_lon_hon_a0_quy_a4_theo_dien_tich_that() {
        // Trang A0 chuẩn tính 16; trang 2x A0 (4767,88 x 3370,39) vẫn là khổ A0 nhưng quy ~32,06 A4
        let mut app = app_mau(
            "1/1\t/a/x.pdf => trang: 1\t2383.94\t3370.39\tDọc\tA0\t-\t\t-\n\
             1/1\t/a/x.pdf => trang: 2\t4767.88\t3370.39\tNgang\tA0\t-\t\t-",
        );
        let q = app.quy_a4_hien_tai().unwrap();
        assert_eq!(q, 48.06); // 16 + 32,06 (2 x 16,03), làm tròn 2 chữ số
        // Hệ số A0 là mức sàn: nâng lên 40 thì trang chuẩn tính 40, trang lớn (~32) cũng lên 40
        app.quy_tac.he_so[0] = 40.0;
        assert_eq!(app.quy_a4_hien_tai(), Some(80.0));
    }

    /// Lưu Cấu hình › Đếm → màn Đếm tính lại Quy A4 theo hệ số mới
    #[test]
    fn luu_cau_hinh_cap_nhat_quy_a4_man_dem() {
        let mut app = UngDungChinh { dem: app_mau("1/1\t/a/x.pdf => trang: 1\t842.0\t1191.0\tDoc\tA3\t300\t\t-"), ..Default::default() };
        let mut cfg = crate::cau_hinh::CauHinh::default();
        app.ap_cau_hinh(cfg.clone(), false);
        assert_eq!(app.dem.quy_a4_hien_tai(), Some(2.0));
        cfg.he_so[3] = 5.0;
        app.ap_cau_hinh(cfg, false);
        assert_eq!(app.dem.quy_a4_hien_tai(), Some(5.0));
    }

    fn harness_chinh(man: Man) -> egui_kittest::Harness<'static, UngDungChinh> {
        egui_kittest::Harness::builder().with_size(egui::vec2(1100.0, 700.0)).build_eframe(move |cc| {
            cai_giao_dien(&cc.egui_ctx);
            UngDungChinh { man, cfg: crate::cau_hinh::CauHinh::default(), ..Default::default() }
        })
    }

    /// Hết lượt Đếm: popup Liên hệ Sao Mai (lý do, mã máy), không đếm; Sao Mai nâng hạn → Kiểm tra lại thì đếm luôn.
    #[test]
    fn het_luot_dem_hien_popup_kiem_tra_lai_thi_dem() {
        use egui_kittest::kittest::Queryable;
        let goc = std::env::temp_dir().join(format!("dema4_het_luot_dem_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&goc);
        std::fs::create_dir_all(&goc).unwrap();
        crate::tach_vb::tach::tests::tao_pdf(&goc.join("a.pdf"), 1);
        let kho = Arc::new(crate::tram::KhoGia::moi(0));
        let kt = crate::license::KiemTra::gia(kho.clone());
        kt.mo_app();
        kt.moc().recv().unwrap();
        let ma = kt.ma_may().to_string();
        let tm = goc.display().to_string();
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1100.0, 700.0)).build_eframe(move |cc| {
            cai_giao_dien(&cc.egui_ctx);
            let mut app = UngDungChinh { man: Man::Dem, cfg: crate::cau_hinh::CauHinh::default(), ..Default::default() };
            app.dem.license = kt.clone();
            app.dem.thu_muc = tm.clone();
            app
        });
        h.run();
        // Nút Đếm ở thanh chọn thư mục (nút đầu tiên có nhãn "Đếm")
        h.get_all_by_label("Đếm").next().unwrap().click();
        h.run();
        h.get_by_label("Lý do: Số lần dùng còn lại (");
        h.get_by_label(&ma);
        h.get_by_label(crate::hop_license::DIEN_THOAI);
        assert!(h.state().dem.dang_dem.is_none(), "hết lượt: không chạy đếm");
        *kho.han.lock().unwrap() = 5;
        h.get_by_label("Kiểm tra lại").click();
        let bat_dau = Instant::now();
        while h.state().dem.hop_license.is_some() {
            assert!(bat_dau.elapsed() < Duration::from_secs(5), "Kiểm tra lại không xong");
            std::thread::sleep(Duration::from_millis(20));
            h.run();
        }
        assert!(h.state().dem.dang_dem.is_some() || h.state().dem.thong_bao.is_some(), "được cấp lượt → đếm chạy luôn");
        let _ = std::fs::remove_dir_all(&goc);
    }

    /// Làm tiếp gần đây: rời màn Tách (đã Phân tích) → dòng Tách lên đầu, đúng tình trạng; bấm dòng Tách ở Trang chủ →
    /// về màn Tách và mở lại thư mục; bấm dòng Bóc tách → đúng thư mục + loại tài liệu + tab Kết quả; thư mục mất → không mở.
    #[test]
    fn lam_tiep_gan_day_ghi_khi_roi_man_va_mo_lai_dung_cho() {
        use crate::gan_day::{ChucNang, MucGanDay, TinhTrang};
        let goc = std::env::temp_dir().join(format!("dema4_gan_day_app_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&goc);
        std::fs::create_dir_all(&goc).unwrap();
        crate::tach_vb::tach::tests::tao_pdf(&goc.join("a.pdf"), 2);
        let _ = std::fs::remove_dir_all(crate::tach_vb::du_lieu_an::thu_muc_an(&goc));
        let mut h = harness_chinh(Man::Tach);
        h.state_mut().cfg.quet_ma = false;
        h.state_mut().cfg.quet_xoay = false;
        h.state_mut().tach.mo_tu_gan_day(&goc.display().to_string());
        let t = Instant::now();
        while h.state().tach.muc_gan_day().is_none() || h.state().tach.dang_chay() {
            assert!(t.elapsed() < Duration::from_secs(30), "không mở được thư mục");
            std::thread::sleep(Duration::from_millis(20));
            h.run_steps(2);
        }
        h.state_mut().chuyen_man(Man::TrangChu);
        let m = h.state().gan_day.ds[0].clone();
        assert_eq!((m.cn, Path::new(&m.duong_dan) == goc, m.tinh.tong), (ChucNang::Tach, true, 1), "dòng Tách đứng đầu: {m:?}");
        assert!(m.tinh.chu.contains("hồ sơ"), "{}", m.tinh.chu);
        // Dòng Bóc tách: loại đầu tiên của danh sách có sẵn
        let loai = crate::boc_tach::loai_tai_lieu::doc(&crate::boc_tach::loai_tai_lieu::file_mac_dinh())[0].ten.clone();
        let mut bt = MucGanDay::moi(ChucNang::BocTach, goc.display().to_string(), TinhTrang::default());
        bt.loai = Some(loai.clone());
        h.state_mut().gan_day.them(bt);
        h.state_mut().gan_day.them(MucGanDay::moi(ChucNang::Dem, "/khong/co/HS", TinhTrang::default()));
        let t = Instant::now();
        while !h.state().gan_day.mat(0) {
            assert!(t.elapsed() < Duration::from_secs(5), "chưa kiểm xong thư mục mất");
            std::thread::sleep(Duration::from_millis(10));
            h.run_steps(1);
        }
        let ctx = h.ctx.clone();
        h.state_mut().mo_gan_day(0, &ctx);
        assert_eq!(h.state().man, Man::TrangChu, "thư mục không còn → không chuyển màn");
        h.state_mut().mo_gan_day(1, &ctx);
        let s = h.state();
        assert_eq!((s.man, s.boc_tach.thu_muc.as_str(), s.boc_tach.loai_chon().map(|l| l.ten.clone()), s.boc_tach.tab == crate::gui_boc_tach::Tab::KetQua), (Man::BocTach, goc.to_str().unwrap(), Some(loai), true));
        assert_eq!(s.gan_day.ds[0].cn, ChucNang::BocTach, "dòng vừa mở lên đầu");
        h.state_mut().gan_day.xoa_het();
        let _ = std::fs::remove_dir_all(crate::tach_vb::du_lieu_an::thu_muc_an(&goc));
        let _ = std::fs::remove_dir_all(&goc);
    }

    /// Màn Tách: chưa chọn thư mục → giới thiệu; chọn thư mục → bỏ giới thiệu, hiện số hồ sơ + nút Phân tích.
    #[test]
    fn chon_thu_muc_tach_bo_gioi_thieu() {
        use egui_kittest::kittest::Queryable;
        let goc = std::env::temp_dir().join(format!("dema4_bo_gioi_thieu_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&goc);
        std::fs::create_dir_all(goc.join("con")).unwrap();
        for f in ["a.pdf", "b.pdf", "con/c.pdf"] {
            std::fs::write(goc.join(f), b"%PDF-1.4").unwrap();
        }
        let mut h = harness_chinh(Man::Tach);
        h.run();
        h.get_by_label("Duyệt nhãn");
        h.state_mut().tach.thu_muc = goc.display().to_string();
        let bat_dau = Instant::now();
        while h.query_by_label("3 hồ sơ PDF — bấm Phân tích để xem trang và gắn nhãn").is_none() {
            assert!(bat_dau.elapsed() < Duration::from_secs(5), "không hiện số hồ sơ");
            std::thread::sleep(Duration::from_millis(20));
            h.run_steps(2); // đang đọc danh sách: app tự vẽ lại liên tục
        }
        assert!(h.query_by_label("Duyệt nhãn").is_none(), "đã chọn thư mục → bỏ màn giới thiệu");
        assert_eq!(h.get_all_by_label("Phân tích").count(), 2, "nút Phân tích ở thanh thư mục + ở khung gợi ý");
        let _ = std::fs::remove_dir_all(&goc);
    }

    /// Menu Chức năng 3 mục đổi màn; F1 mở Hướng dẫn đúng tab của màn đang dùng; Đóng tắt hộp.
    #[test]
    fn menu_chuc_nang_doi_man_va_f1_mo_huong_dan() {
        use egui_kittest::kittest::Queryable;
        let mut h = harness_chinh(Man::Dem);
        h.run();
        h.get_by_label("Chức năng").click();
        h.run();
        for ten in ["Đếm trang A4", "Tách văn bản", "Ký văn bản"] {
            h.get_by_label_contains(ten);
        }
        h.get_by_label_contains("Tách văn bản").click();
        h.run();
        assert_eq!(h.state().man, Man::Tach);
        h.get_by_label("Thư mục hồ sơ PDF:");
        h.key_press(egui::Key::F1);
        h.run();
        assert!(matches!(h.state().tro_giup, Some(crate::tro_giup::HopTroGiup::HuongDan(crate::tro_giup::TabHuongDan::Tach))));
        h.get_by_label("Đóng").click();
        h.run();
        assert!(h.state().tro_giup.is_none());
        h.get_by_label("Chức năng").click();
        h.run();
        h.get_by_label_contains("Sinh mục lục").click();
        h.run();
        assert_eq!(h.state().man, Man::MucLuc);
        h.get_by_label("File biên mục:");
        h.key_press(egui::Key::F1);
        h.run();
        assert!(matches!(h.state().tro_giup, Some(crate::tro_giup::HopTroGiup::HuongDan(crate::tro_giup::TabHuongDan::MucLuc))));
        h.get_by_label("Đóng").click();
        h.run();
        h.get_by_label("Chức năng").click();
        h.run();
        h.get_by_label_contains("Ký văn bản").click();
        h.run();
        assert_eq!(h.state().man, Man::Ky);
        h.get_by_label_contains("Chức năng đang phát triển");
        h.key_press(egui::Key::F1);
        h.run();
        assert!(matches!(h.state().tro_giup, Some(crate::tro_giup::HopTroGiup::HuongDan(crate::tro_giup::TabHuongDan::Dem))));
    }

    /// Đang phân tích: khoá menu Chức năng + Cấu hình; nút Dừng vẫn bấm được.
    #[test]
    fn menu_khoa_khi_dang_phan_tich_nut_dung_van_bam_duoc() {
        use egui_kittest::kittest::{NodeT, Queryable};
        let mut h = harness_chinh(Man::Tach);
        h.state_mut().tach.thu_muc = "/x".into();
        h.run();
        assert!(!h.get_by_label("Chức năng").accesskit_node().is_disabled());
        h.state_mut().tach.gia_dang_chay();
        h.run_steps(4); // vạch đang đọc chạy liên tục, không "lặng"
        assert!(h.get_by_label("Chức năng").accesskit_node().is_disabled());
        assert!(h.get_by_label("Cấu hình").accesskit_node().is_disabled());
        assert!(!h.get_by_label("Dừng").accesskit_node().is_disabled());
        assert!(h.query_by_label("Phân tích").is_none());
    }

    /// Trang Cấu hình: mở đúng chức năng của màn; thay đổi → chấm / nhãn chưa lưu; ô sai khoá Lưu; Huỷ thay đổi trả
    /// bản cũ; Quay lại đóng không đổi cấu hình.
    #[test]
    fn cau_hinh_huy_va_o_sai_khoa_luu() {
        use crate::gui_tach::hop_cau_hinh::TabCauHinh;
        use egui_kittest::kittest::{NodeT, Queryable};
        let mut h = harness_chinh(Man::Tach);
        h.run();
        h.get_by_label("Cấu hình").click();
        h.run();
        assert_eq!(h.state().hop_cau_hinh.as_ref().map(|x| x.tab), Some(TabCauHinh::Tach));
        assert!(h.get_by_label("Lưu").accesskit_node().is_disabled(), "chưa đổi gì → Lưu mờ");
        h.state_mut().hop_cau_hinh.as_mut().unwrap().nhap.mau_ten = "{hoso}".into();
        h.run();
        assert_eq!(h.state().hop_cau_hinh.as_ref().unwrap().ds_doi(), [TabCauHinh::Tach]);
        h.get_by_label("1 chức năng chưa lưu");
        assert!(h.get_by_label("Lưu").accesskit_node().is_disabled(), "mẫu tên thiếu {{n}} → khoá Lưu");
        h.get_by_label_contains("Mẫu phải có");
        h.get_by_label("Huỷ thay đổi").click();
        h.run();
        assert!(h.state().hop_cau_hinh.as_ref().unwrap().ds_doi().is_empty());
        h.get_by_label("Quay lại").click();
        h.run();
        assert!(h.state().hop_cau_hinh.is_none());
        assert_eq!(h.state().cfg.mau_ten, "{hoso}.{n}");
    }

    /// Còn thay đổi mà rời trang (Esc / Quay lại) → hỏi; Ở lại giữ trang; Không lưu đóng, cấu hình không đổi; Lưu ở lại trang.
    #[test]
    fn cau_hinh_hoi_khi_roi_va_luu_o_lai_trang() {
        use egui_kittest::kittest::Queryable;
        let mut h = harness_chinh(Man::Dem);
        h.run();
        h.get_by_label("Cấu hình").click();
        h.run();
        h.state_mut().hop_cau_hinh.as_mut().unwrap().nhap.xoa_ghim.lo_10 = false;
        h.run();
        h.key_press(egui::Key::Escape);
        h.run();
        h.get_by_label("Ở lại").click();
        h.run();
        assert!(h.state().hop_cau_hinh.is_some());
        h.get_by_label("Lưu").click();
        h.run();
        assert!(h.state().hop_cau_hinh.as_ref().is_some_and(|x| x.ds_doi().is_empty()), "Lưu không đóng trang");
        assert!(!h.state().cfg.xoa_ghim.lo_10);
        h.state_mut().hop_cau_hinh.as_mut().unwrap().nhap.xoa_ghim.lo_10 = true;
        h.run();
        h.get_by_label("Quay lại").click();
        h.run();
        h.get_by_label("Không lưu").click();
        h.run();
        assert!(h.state().hop_cau_hinh.is_none());
        assert!(!h.state().cfg.xoa_ghim.lo_10, "Không lưu → giữ bản đã lưu");
    }

    /// Chỉ xem từng mục (không sửa gì) → không mục nào báo chưa lưu; Quay lại đóng ngay, không hỏi.
    #[test]
    fn cau_hinh_xem_khong_sua_quay_lai_khong_hoi() {
        use crate::gui_tach::hop_cau_hinh::TabCauHinh;
        use egui_kittest::kittest::Queryable;
        for man in [Man::Tach, Man::XoaGhim, Man::BocTach] {
            let mut h = harness_chinh(man);
            h.run();
            h.get_by_label("Cấu hình").click();
            h.run();
            for t in TabCauHinh::CHUC_NANG.into_iter().chain([TabCauHinh::DuLieu]) {
                h.get_by_role_and_label(egui::accesskit::Role::Tab, t.ten()).click();
                h.run_steps(3);
                let ds = h.state().hop_cau_hinh.as_ref().unwrap().ds_doi();
                assert!(ds.is_empty(), "{man:?}: xem mục {} → báo đổi {ds:?}", t.ten());
            }
            h.get_by_label("Quay lại").click();
            h.run();
            assert!(h.state().hop_cau_hinh.is_none(), "{man:?}: không đổi gì → đóng ngay");
        }
    }

    /// Mở từ từng màn → đúng chức năng; "Quay lại <màn>".
    #[test]
    fn cau_hinh_mo_dung_chuc_nang_cua_man() {
        use crate::gui_tach::hop_cau_hinh::TabCauHinh;
        use egui_kittest::kittest::Queryable;
        for (man, tab) in [(Man::TrangChu, TabCauHinh::Dem), (Man::Dem, TabCauHinh::Dem), (Man::Tach, TabCauHinh::Tach), (Man::MucLuc, TabCauHinh::MucLuc), (Man::BocTach, TabCauHinh::BocTach), (Man::XoaGhim, TabCauHinh::XoaGhim)] {
            let mut h = harness_chinh(man);
            h.run();
            h.get_by_label("Cấu hình").click();
            h.run();
            let hop = h.state().hop_cau_hinh.as_ref().expect("mở Cấu hình");
            assert_eq!((hop.tab, hop.tu), (tab, man.ten_ngan()), "{man:?}");
        }
    }

    /// Ctrl+M / Ctrl+B đổi dạng hiển thị và nhớ vào cấu hình ngay; ✕ của cửa sổ thu nhỏ đóng trang.
    #[test]
    fn cau_hinh_cua_so_nho_va_thu_sidebar_nho_vao_cau_hinh() {
        use egui_kittest::kittest::Queryable;
        let mut h = harness_chinh(Man::Tach);
        h.run();
        h.get_by_label("Cấu hình").click();
        h.run();
        h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::M);
        h.run();
        assert!(h.state().hop_cau_hinh.as_ref().unwrap().cua_so_nho);
        assert!(h.state().cfg.ch_cua_so_nho, "nhớ ngay, không cần Lưu");
        h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::B);
        h.run();
        assert!(h.state().cfg.ch_thu_ds);
        h.get_by_label("Đóng").click();
        h.run();
        assert!(h.state().hop_cau_hinh.is_none());
    }

    /// Ảnh màn Xóa ghim (thanh menu + màn, đã mở thư mục mẫu) cùng tỉ lệ ảnh prototype chụp ở 1,25×.
    /// Chạy: DEMA4_MAU_XG=<thư mục PDF mẫu> DEMA4_ANH=<thư mục ảnh> cargo test --release -- --ignored chup_xoa_ghim_doi_chieu
    #[test]
    #[ignore = "cần GPU và thư mục mẫu"]
    fn chup_xoa_ghim_doi_chieu() {
        let (Some(mau), Some(anh)) = (std::env::var_os("DEMA4_MAU_XG"), std::env::var_os("DEMA4_ANH")) else { return };
        let mau = PathBuf::from(mau);
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(2061.0, 1076.0)).with_pixels_per_point(1.25).build_eframe(move |cc| {
            cai_giao_dien(&cc.egui_ctx);
            let mut app = UngDungChinh { man: Man::XoaGhim, cfg: crate::cau_hinh::CauHinh::default(), ..Default::default() };
            app.xoa_ghim.mo_thu_muc(mau.clone());
            app
        });
        for _ in 0..90 {
            h.run_steps(1);
            std::thread::sleep(Duration::from_millis(40));
        }
        h.render().unwrap().save(PathBuf::from(anh).join("app-xoa-ghim.png")).unwrap();
    }

    /// Ảnh trang Cấu hình 1600 × 900 để đặt cạnh ảnh prototype (`plans/…prototype-cau-hinh-toan-cua-so/assets/`).
    /// Chạy: DEMA4_ANH=<thư mục ảnh> cargo test --release -- --ignored chup_trang_cau_hinh
    #[test]
    #[ignore = "cần GPU"]
    fn chup_trang_cau_hinh() {
        use crate::gui_tach::hop_cau_hinh::TabCauHinh;
        let thu_muc_anh = PathBuf::from(std::env::var("DEMA4_ANH").expect("DEMA4_ANH"));
        type Sua = fn(&mut crate::gui_tach::hop_cau_hinh::HopCauHinh);
        let chup = |ten: &str, man: Man, tab: TabCauHinh, nho: bool, thu: bool, sua: Option<Sua>| {
            let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1600.0, 900.0)).with_pixels_per_point(1.0).build_eframe(move |cc| {
                cai_giao_dien(&cc.egui_ctx);
                let cfg = crate::cau_hinh::CauHinh { ch_cua_so_nho: nho, ch_thu_ds: thu, ..Default::default() };
                let mut app = UngDungChinh { man, cfg: cfg.clone(), ..Default::default() };
                app.mo_cau_hinh(&cc.egui_ctx, crate::gui_tach::hop_cau_hinh::HopCauHinh::moi(&cfg, tab));
                if let Some(f) = sua {
                    f(app.hop_cau_hinh.as_mut().unwrap());
                }
                app
            });
            for _ in 0..6 {
                h.run_steps(1);
                std::thread::sleep(Duration::from_millis(30));
            }
            h.render().unwrap().save(thu_muc_anh.join(ten)).unwrap();
        };
        // 2 chức năng chưa lưu (Tách, Xóa ghim)
        let sua: Sua = |h| {
            h.nhap.nguong_nghi = 3.5;
            h.nhap.xoa_ghim.lo_10 = false;
        };
        chup("ch-dem.png", Man::Dem, TabCauHinh::Dem, false, false, None);
        chup("ch-tach.png", Man::Tach, TabCauHinh::Tach, false, false, None);
        chup("ch-ml.png", Man::MucLuc, TabCauHinh::MucLuc, false, false, None);
        chup("ch-bt.png", Man::BocTach, TabCauHinh::BocTach, false, false, None);
        chup("ch-bt-gemini.png", Man::BocTach, TabCauHinh::BocTach, false, false, Some(|h| h.bt.ncc = NhaCungCap::Gemini));
        chup("ch-bt-ghi.png", Man::BocTach, TabCauHinh::BocTach, false, false, Some(|h| h.bt.muc = crate::gui_boc_tach::cau_hinh::Muc::Ghi));
        chup("ch-xg.png", Man::XoaGhim, TabCauHinh::XoaGhim, false, false, None);
        chup("ch-dl.png", Man::Tach, TabCauHinh::DuLieu, false, false, None);
        chup("ch-chua-luu.png", Man::Tach, TabCauHinh::Tach, false, false, Some(sua));
        chup("ch-cua-so-nho.png", Man::Tach, TabCauHinh::Tach, true, false, Some(sua));
        chup("ch-thu-nho.png", Man::Tach, TabCauHinh::Tach, false, true, Some(sua));
    }

    /// Cửa sổ thấp (980×600) hay mặc định: nút Lưu / Huỷ thay đổi trên tiêu đề vẫn nằm trong cửa sổ, cả 2 dạng hiển thị.
    #[test]
    fn cau_hinh_khong_tran_cua_so() {
        use egui_kittest::kittest::Queryable;
        for nho in [false, true] {
            for (rong, cao) in [(980.0, 600.0), (1100.0, 720.0), (800.0, 420.0)] {
                let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(rong, cao)).build_eframe(move |cc| {
                    cai_giao_dien(&cc.egui_ctx);
                    UngDungChinh { man: Man::Dem, cfg: crate::cau_hinh::CauHinh { ch_cua_so_nho: nho, ..Default::default() }, ..Default::default() }
                });
                h.run();
                h.get_by_label("Cấu hình").click();
                h.run();
                for tab in ["Đếm trang A4", "Tách văn bản", "Bóc tách dữ liệu"] {
                    h.get_by_role_and_label(egui::accesskit::Role::Tab, tab).click();
                    h.run();
                    for nut in ["Lưu", "Huỷ thay đổi"] {
                        let r = h.get_by_label(nut).rect();
                        assert!(r.min.y >= 0.0 && r.max.y <= cao && r.max.x <= rong, "{rong}×{cao} nhỏ={nho} {tab}: nút {nut} tràn ({r:?})");
                    }
                }
            }
        }
    }

    #[test]
    fn cau_hinh_boc_tach_chon_ncc_mac_dinh_va_kiem_tra_ket_noi() {
        use egui_kittest::kittest::Queryable;
        let ds = serde_json::json!({ "object": "list", "data": [{ "id": "5CD-AI/Vintern-1B-v3_5" }] }).to_string();
        let (dc, _nhan) = crate::boc_tach::mo_hinh::tests::may_chu_gia(vec![(200, vec![], ds)]);
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1100.0, 720.0)).build_eframe(move |cc| {
            cai_giao_dien(&cc.egui_ctx);
            let mut cfg = crate::cau_hinh::CauHinh::default();
            cfg.boc_tach.mo_hinh_mut(NhaCungCap::NoiBo).dia_chi = dc.clone();
            let mut app = UngDungChinh { man: Man::BocTach, cfg: cfg.clone(), khoa_bt: Default::default(), ..Default::default() };
            app.hop_cau_hinh = Some(crate::gui_tach::hop_cau_hinh::HopCauHinh::moi(&cfg, crate::gui_tach::hop_cau_hinh::TabCauHinh::BocTach));
            app
        });
        h.run();
        h.get_by_label("Kiểm tra kết nối").click();
        for _ in 0..50 {
            h.run_steps(1);
            if h.state().hop_cau_hinh.as_ref().unwrap().nhap.boc_tach.mo_hinh(NhaCungCap::NoiBo).model == "5CD-AI/Vintern-1B-v3_5" {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let hop = h.state().hop_cau_hinh.as_ref().unwrap();
        assert_eq!(hop.nhap.boc_tach.mo_hinh(NhaCungCap::NoiBo).model, "5CD-AI/Vintern-1B-v3_5", "máy chủ 1 model → tự điền model");
        h.get_by_label("Gemini").click();
        h.run();
        assert_eq!(h.state().hop_cau_hinh.as_ref().unwrap().bt.ncc, NhaCungCap::Gemini);
        h.get_by_label("Đặt làm mặc định").click();
        h.run();
        assert_eq!(h.state().hop_cau_hinh.as_ref().unwrap().nhap.boc_tach.mac_dinh, Some(NhaCungCap::Gemini));
        h.get_by_label("Lưu").click();
        h.run();
        assert_eq!(h.state().cfg.boc_tach.mac_dinh, Some(NhaCungCap::Gemini));
        assert!(h.state().hop_cau_hinh.as_ref().is_some_and(|x| x.ds_doi().is_empty()), "Lưu ở lại trang, hết thay đổi");
    }

    /// Thư mục 3 PDF tổng hợp + máy chủ giả trả lần lượt `phan_hoi` (nội dung JSON hoặc mã lỗi).
    fn boc_tach_thu(ten: &str, phan_hoi: Vec<Result<&str, u16>>) -> (PathBuf, crate::cau_hinh::CauHinh) {
        // Thư mục nguồn tên "Van_ban" trong thư mục tạm riêng → Excel "Van_ban_boc_tach.xlsx" như dùng thật
        let goc = std::env::temp_dir().join(format!("dema4_bt_{ten}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&goc);
        let d = goc.join("Van_ban");
        std::fs::create_dir_all(&d).unwrap();
        for (f, n) in [("VB01.pdf", 4), ("VB02.pdf", 2), ("VB03.pdf", 3)] {
            crate::tach_vb::tach::tests::tao_pdf(&d.join(f), n);
        }
        let ph = phan_hoi
            .into_iter()
            .map(|p| match p {
                Ok(s) => (200, vec![], serde_json::json!({ "choices": [{ "message": { "content": s }, "finish_reason": "stop" }] }).to_string()),
                Err(ma) => (ma, vec![], serde_json::json!({ "error": { "message": "lỗi máy chủ" } }).to_string()),
            })
            .collect();
        let (dc, _n) = crate::boc_tach::mo_hinh::tests::may_chu_gia(ph);
        let mut cfg = crate::cau_hinh::CauHinh::default();
        (cfg.boc_tach.mo_hinh_mut(NhaCungCap::NoiBo).dia_chi, cfg.boc_tach.mo_hinh_mut(NhaCungCap::NoiBo).model) = (dc, "5CD-AI/Vintern-1B-v3_5".into());
        (d, cfg)
    }

    const BT_DAU: &str = r#"{"loai_van_ban": "Tờ trình", "so_ky_hieu": "15/TTr-TCKH", "ngay_thang": "20/01/2015", "tac_gia": "Phòng A", "trich_yeu": "Dự toán", "nguoi_ky": ""}"#;
    const BT_CUOI: &str = r#"{"nguoi_ky": "Trần Thị B"}"#;

    /// Chờ tối đa ~15 s (chạy cả bộ test song song thì máy giả mô hình trả chậm hơn nhiều so với chạy lẻ).
    fn cho_boc_tach(h: &mut egui_kittest::Harness<'_, UngDungChinh>, xong: impl Fn(&UngDungChinh) -> bool) {
        for _ in 0..750 {
            h.run_steps(1);
            if xong(h.state()) {
                return;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        panic!("quá thời gian chờ");
    }

    #[test]
    fn boc_tach_chay_hang_loat_loi_loc_chay_lai_va_mo_lai() {
        use crate::gui_boc_tach::ket_qua::TrangThai;
        use egui_kittest::kittest::Queryable;
        // VB01: 2 trang đọc; VB02: lỗi 500 ở trang đầu; VB03: 2 trang đọc
        let (d, cfg) = boc_tach_thu("hang_loat", vec![Ok(BT_DAU), Ok(BT_CUOI), Err(500), Ok(BT_DAU), Ok(BT_CUOI)]);
        let goc = d.display().to_string();
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1240.0, 820.0)).build_eframe({
            let cfg = cfg.clone();
            move |cc| {
                cai_giao_dien(&cc.egui_ctx);
                UngDungChinh { man: Man::BocTach, cfg: cfg.clone(), khoa_bt: Default::default(), ..Default::default() }
            }
        });
        let ctx = h.ctx.clone();
        let _ = std::fs::remove_file(crate::boc_tach::luu::file_jsonl(&d));
        h.state_mut().boc_tach.chon_thu_muc(goc.clone(), &ctx);
        cho_boc_tach(&mut h, |s| s.boc_tach.files.len() == 3);
        (h.state_mut().boc_tach.ncc, h.state_mut().boc_tach.loai) = (Some(NhaCungCap::NoiBo), Some(0));
        h.run_steps(2);
        h.get_by_label("Bắt đầu").click();
        cho_boc_tach(&mut h, |s| !s.boc_tach.dang_chay() && s.boc_tach.tt.iter().all(|t| !matches!(t, TrangThai::Cho)));
        h.run_steps(2);
        let bt = &h.state().boc_tach;
        assert!(matches!(&bt.tt[0], TrangThai::Xong(b) if b.gia_tri["nguoi_ky"] == "Trần Thị B" && b.gia_tri["so_ky_hieu"] == "15/TTr-TCKH"));
        assert!(matches!(&bt.tt[1], TrangThai::Loi(e) if e.contains("500")));
        assert!(matches!(&bt.tt[2], TrangThai::Xong(_)));
        assert!(bt.tong_ket.is_some(), "popup Đã bóc tách xong");
        assert_eq!(bt.canh_bao().as_deref(), Some("Kiểm tra: 1 file lỗi (VB02.pdf)"));
        h.get_by_label("Xem file lỗi").click();
        h.run_steps(2);
        assert_eq!(h.state().boc_tach.kq.loc, "lỗi");
        assert_eq!(h.state().boc_tach.hien(), [1]);
        h.get_by_label("Chạy lại (1)");
        // Mở lại (chuyển chức năng rồi quay về): kết quả nạp từ jsonl
        h.state_mut().boc_tach.dat_lai();
        h.state_mut().boc_tach.chon_thu_muc(goc.clone(), &ctx);
        cho_boc_tach(&mut h, |s| s.boc_tach.files.len() == 3);
        h.state_mut().boc_tach.loai = Some(0);
        h.state_mut().boc_tach.nap_ket_qua();
        assert!(matches!(&h.state().boc_tach.tt[0], TrangThai::Xong(_)));
        assert!(matches!(&h.state().boc_tach.tt[1], TrangThai::Loi(_)));
        let _ = std::fs::remove_dir_all(crate::tach_vb::du_lieu_an::thu_muc_an(&d));
        let _ = std::fs::remove_dir_all(d.parent().unwrap());
    }

    #[test]
    fn boc_tach_ghi_excel_va_google_sheet_qua_apps_script() {
        use crate::gui_boc_tach::ket_qua::TrangThai;
        use egui_kittest::kittest::Queryable;
        let (d, mut cfg) = boc_tach_thu("excel_sheet", vec![Ok(BT_DAU), Ok(BT_CUOI), Err(500), Ok(BT_DAU), Ok(BT_CUOI)]);
        let ok = serde_json::json!({ "ok": true }).to_string();
        let (dc_as, nhan_as) = crate::boc_tach::mo_hinh::tests::may_chu_gia((0..6).map(|_| (200, vec![], ok.clone())).collect());
        (cfg.boc_tach.ghi_sheet, cfg.boc_tach.sheet_cach) = (true, crate::cau_hinh::CachGhiSheet::AppsScript);
        let khoa: std::collections::BTreeMap<String, String> = [("apps_script".to_string(), format!("{dc_as}/exec"))].into();
        let goc = d.display().to_string();
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1240.0, 820.0)).build_eframe(move |cc| {
            cai_giao_dien(&cc.egui_ctx);
            UngDungChinh { man: Man::BocTach, cfg: cfg.clone(), khoa_bt: khoa.clone(), ..Default::default() }
        });
        let ctx = h.ctx.clone();
        let _ = std::fs::remove_file(crate::boc_tach::luu::file_jsonl(&d));
        h.state_mut().boc_tach.chon_thu_muc(goc, &ctx);
        // Khoảng ghi lại cả tab rút ngắn cho test (thật: 1 phút)
        h.state_mut().boc_tach.khoang_sheet = std::time::Duration::from_millis(300);
        cho_boc_tach(&mut h, |s| s.boc_tach.files.len() == 3);
        (h.state_mut().boc_tach.ncc, h.state_mut().boc_tach.loai) = (Some(NhaCungCap::NoiBo), Some(0));
        h.run_steps(2);
        h.get_by_label("Bắt đầu").click();
        cho_boc_tach(&mut h, |s| !s.boc_tach.dang_chay() && s.boc_tach.tt.iter().all(|t| !matches!(t, TrangThai::Cho)));
        cho_boc_tach(&mut h, |s| s.boc_tach.sheet.as_ref().is_some_and(|q| q.trang_thai().so_dong == 3 && !q.trang_thai().con_doi));
        // Excel cạnh thư mục nguồn: 3 dòng (1 lỗi), ngày giữ dạng chữ
        let f = crate::boc_tach::excel::duong_dan(&d, "");
        assert!(matches!(&h.state().boc_tach.excel, Some(Ok(p)) if *p == f));
        let bang = crate::muc_luc::doc_bang::doc(&f, None, 1).unwrap();
        assert_eq!(bang.dong.len(), 3);
        assert_eq!((bang.dong[0][0].as_str(), bang.dong[0][5].as_str(), bang.dong[0][8].as_str()), ("VB01.pdf", "20/01/2015", "Trần Thị B"));
        assert!(bang.dong[1][9].contains("500"));
        // Ghi lại cả tab (tab trống ở Cấu hình = tên thư mục nguồn); lần ghi cuối chứa đủ 3 file
        let yc: Vec<String> = nhan_as.try_iter().collect();
        assert!(yc.len() < 6, "gom theo cờ, không gọi API mỗi file");
        let cuoi = yc.last().unwrap();
        let tab = d.file_name().unwrap().to_string_lossy();
        assert!(cuoi.contains(&format!("\"tab\":\"{tab}\"")) && cuoi.contains("\"ghi_lai\":true") && cuoi.contains("VB01.pdf") && cuoi.contains("VB03.pdf") && cuoi.contains("Lỗi bóc tách"));
        let _ = std::fs::remove_file(&f);
        let _ = std::fs::remove_dir_all(crate::tach_vb::du_lieu_an::thu_muc_an(&d));
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Chạy thật đầu-cuối: mô hình + trạm license thật, sao lưu lên Drive.
    /// DEMA4_E2E_THU_MUC=<thư mục PDF> DEMA4_E2E_CFG=<file .dema4_saomai.cfg> (dùng 1 lượt license của máy này).
    #[test]
    #[ignore]
    fn boc_tach_that_dau_cuoi_sao_luu_len_tram() {
        use crate::gui_boc_tach::ket_qua::TrangThai;
        use egui_kittest::kittest::Queryable;
        let (Ok(thu_muc), Ok(f_cfg)) = (std::env::var("DEMA4_E2E_THU_MUC"), std::env::var("DEMA4_E2E_CFG")) else { return };
        let cfg = crate::cau_hinh::CauHinh::phan_tich(&std::fs::read_to_string(f_cfg).unwrap());
        let kt = crate::license::KiemTra::that();
        kt.mo_app();
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1240.0, 820.0)).build_eframe(move |cc| {
            cai_giao_dien(&cc.egui_ctx);
            let mut app = UngDungChinh { man: Man::BocTach, cfg: cfg.clone(), ..Default::default() };
            app.boc_tach.license = kt.clone();
            app
        });
        let ctx = h.ctx.clone();
        let cho = |h: &mut egui_kittest::Harness<'_, UngDungChinh>, giay: u64, xong: &dyn Fn(&UngDungChinh) -> bool| {
            let het = std::time::Instant::now() + Duration::from_secs(giay);
            while std::time::Instant::now() < het {
                h.run_steps(1);
                if xong(h.state()) {
                    return;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            panic!("quá thời gian chờ");
        };
        h.state_mut().boc_tach.chon_thu_muc(thu_muc, &ctx);
        cho(&mut h, 60, &|s| !s.boc_tach.files.is_empty());
        let n = h.state().boc_tach.files.len();
        (h.state_mut().boc_tach.ncc, h.state_mut().boc_tach.loai) = (Some(NhaCungCap::NoiBo), Some(0));
        h.run_steps(2);
        h.get_by_label("Bắt đầu").click();
        cho(&mut h, 900, &|s| !s.boc_tach.dang_chay() && s.boc_tach.tt.iter().all(|t| !matches!(t, TrangThai::Cho)));
        let tt = &h.state().boc_tach.tt;
        eprintln!("bóc xong: {} đọc được, {} lỗi / {n} file", tt.iter().filter(|t| matches!(t, TrangThai::Xong(_))).count(), tt.iter().filter(|t| matches!(t, TrangThai::Loi(_))).count());
        // Sao lưu: lần đầu ghi ngay, các thay đổi sau gom ≤ 1 phút → chờ tới khi hết thay đổi chưa ghi
        cho(&mut h, 300, &|s| s.boc_tach.sao_luu.as_ref().is_some_and(|q| q.trang_thai().so_dong == n && !q.trang_thai().con_doi));
        let tt = h.state().boc_tach.sao_luu.as_ref().unwrap().trang_thai();
        assert!(tt.loi.is_none(), "{:?}", tt.loi);
        eprintln!("sao lưu: {} dòng, mã máy {}", tt.so_dong, crate::license::ma_may());
    }

    /// Màn Bóc tách với license giả hạn mức `han` (đã kiểm tra với trạm giả).
    fn boc_tach_license(ten: &str, han: u32, phan_hoi: Vec<Result<&'static str, u16>>) -> (PathBuf, egui_kittest::Harness<'static, UngDungChinh>, Arc<crate::license::KiemTra>) {
        let (d, cfg) = boc_tach_thu(ten, phan_hoi);
        let kt = crate::license::KiemTra::gia(Arc::new(crate::tram::KhoGia::moi(han)));
        kt.mo_app();
        kt.moc().recv().unwrap();
        let kt2 = kt.clone();
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1240.0, 820.0)).build_eframe(move |cc| {
            cai_giao_dien(&cc.egui_ctx);
            let mut app = UngDungChinh { man: Man::BocTach, cfg: cfg.clone(), khoa_bt: Default::default(), ..Default::default() };
            app.boc_tach.license = kt2.clone();
            app
        });
        let ctx = h.ctx.clone();
        let _ = std::fs::remove_file(crate::boc_tach::luu::file_jsonl(&d));
        h.state_mut().boc_tach.chon_thu_muc(d.display().to_string(), &ctx);
        cho_boc_tach(&mut h, |s| s.boc_tach.files.len() == 3);
        (h.state_mut().boc_tach.ncc, h.state_mut().boc_tach.loai) = (Some(NhaCungCap::NoiBo), Some(0));
        h.run_steps(2);
        (d, h, kt)
    }

    #[test]
    fn boc_tach_het_luot_hien_popup_khong_chay() {
        use egui_kittest::kittest::Queryable;
        let (d, mut h, _) = boc_tach_license("het_luot", 0, vec![]);
        h.get_by_label("Bắt đầu").click();
        h.run_steps(3);
        assert!(h.state().boc_tach.hop_license.is_some(), "hết lượt → popup license");
        assert!(!h.state().boc_tach.dang_chay());
        let _ = std::fs::remove_dir_all(d.parent().unwrap());
    }

    #[test]
    fn boc_tach_tru_1_luot_va_hoan_luot_khi_moi_file_loi() {
        use crate::gui_boc_tach::ket_qua::TrangThai;
        use egui_kittest::kittest::Queryable;
        // Lần 1: có file đọc được → trừ 1 lượt, gửi thống kê
        let (d, mut h, kt) = boc_tach_license("tru_luot", 5, vec![Ok(BT_DAU), Ok(BT_CUOI), Err(500), Err(500), Err(500), Err(500), Err(500)]);
        let truoc = kt.luot().unwrap().0;
        h.get_by_label("Bắt đầu").click();
        cho_boc_tach(&mut h, |s| !s.boc_tach.dang_chay() && s.boc_tach.tt.iter().all(|t| !matches!(t, TrangThai::Cho)));
        h.run_steps(2);
        assert!(h.state().boc_tach.tong_ket.is_some());
        let _ = kt.moc().recv_timeout(Duration::from_secs(5));
        assert_eq!(kt.luot().unwrap().0, truoc + 1, "1 lần Bắt đầu = 1 lượt");
        // Sao lưu kết quả lên trạm luôn chạy (không cần bật Google Sheet ở Cấu hình)
        cho_boc_tach(&mut h, |s| s.boc_tach.sao_luu.as_ref().is_some_and(|q| q.trang_thai().lan_ghi.is_some()));
        assert_eq!(h.state().boc_tach.sao_luu.as_ref().unwrap().trang_thai().so_dong, 3);
        // Lần 2: lọc file lỗi, chạy lại, vẫn lỗi hết → hoàn lượt
        h.get_by_label("Xem file lỗi").click();
        h.run_steps(2);
        h.get_by_label("Chạy lại (2)").click();
        cho_boc_tach(&mut h, |s| !s.boc_tach.dang_chay() && s.boc_tach.tong_ket.is_some());
        let _ = kt.moc().recv_timeout(Duration::from_secs(5));
        assert_eq!(kt.luot().unwrap().0, truoc + 1, "không file nào đọc được → hoàn lượt");
        let _ = std::fs::remove_dir_all(crate::tach_vb::du_lieu_an::thu_muc_an(&d));
        let _ = std::fs::remove_dir_all(d.parent().unwrap());
    }

    #[test]
    fn boc_tach_tiep_tuc_chi_doc_file_chua_co_ket_qua_chay_lai_tat_ca_phai_xac_nhan() {
        use crate::gui_boc_tach::ket_qua::TrangThai;
        use egui_kittest::kittest::Queryable;
        // Lần 1 đọc cả 3 file; lần 2 (Tiếp tục) chỉ được đọc VB03
        let (d, mut h, kt) = boc_tach_license("tiep_tuc", 10, vec![Ok(BT_DAU), Ok(BT_CUOI), Err(500), Ok(BT_DAU), Ok(BT_CUOI), Ok(BT_DAU), Ok(BT_CUOI)]);
        let dem_dong = || std::fs::read_to_string(crate::boc_tach::luu::file_jsonl(&d)).map_or(0, |s| s.lines().count());
        h.get_by_label("Bắt đầu").click();
        cho_boc_tach(&mut h, |s| !s.boc_tach.dang_chay() && s.boc_tach.tt.iter().all(|t| !matches!(t, TrangThai::Cho)));
        h.state_mut().boc_tach.tong_ket = None;
        // Mô phỏng mở lại khi VB03 chưa đọc (tắt app giữa chừng)
        h.state_mut().boc_tach.tt[2] = TrangThai::Cho;
        h.run_steps(2);
        h.get_by_label("Chạy lại tất cả"); // nút phụ có mặt
        // Lượt của lần 1 ghi lên trạm ở luồng nền: chờ xong rồi mới chụp số lượt (không thì lần sau thấy +2)
        let _ = kt.moc().recv_timeout(Duration::from_secs(5));
        let (truoc, luot) = (dem_dong(), kt.luot().unwrap().0);
        h.get_by_label("Tiếp tục (1)").click();
        cho_boc_tach(&mut h, |s| !s.boc_tach.dang_chay() && matches!(s.boc_tach.tt[2], TrangThai::Xong(_)));
        assert_eq!(dem_dong(), truoc + 1, "chỉ đọc 1 file chưa có kết quả, không đọc lại VB01 / VB02");
        h.state_mut().boc_tach.tong_ket = None;
        let _ = kt.moc().recv_timeout(Duration::from_secs(5));
        // Đọc hết → nút chính là Chạy lại tất cả; Huỷ ở hộp xác nhận → không đọc, không trừ lượt
        h.run_steps(2);
        let luot_sau_tiep_tuc = kt.luot().unwrap().0;
        assert_eq!(luot_sau_tiep_tuc, luot + 1, "Tiếp tục = 1 lượt");
        h.get_by_label("Chạy lại tất cả").click();
        h.run_steps(2);
        assert!(matches!(h.state().boc_tach.hop, Some(crate::gui_boc_tach::Hop::XacNhanChayLai)));
        let truoc = dem_dong();
        h.get_by_label("Huỷ").click();
        h.run_steps(3);
        assert!(h.state().boc_tach.hop.is_none() && !h.state().boc_tach.dang_chay());
        assert_eq!((dem_dong(), kt.luot().unwrap().0), (truoc, luot_sau_tiep_tuc), "Huỷ: không gọi mô hình, không trừ lượt");
        let _ = std::fs::remove_dir_all(crate::tach_vb::du_lieu_an::thu_muc_an(&d));
        let _ = std::fs::remove_dir_all(d.parent().unwrap());
    }

    #[test]
    fn dong_app_luc_dang_boc_tach_thi_hoi_khong_dong_ngay() {
        use egui_kittest::kittest::Queryable;
        let (d, mut h, _) = boc_tach_license("dong_app", 10, vec![Ok(BT_DAU), Ok(BT_CUOI), Ok(BT_DAU), Ok(BT_CUOI), Ok(BT_DAU), Ok(BT_CUOI)]);
        h.get_by_label("Bắt đầu").click();
        h.run_steps(1);
        assert!(h.state().boc_tach.dang_chay(), "đã bắt đầu chạy");
        h.input_mut().viewports.entry(egui::ViewportId::ROOT).or_default().events.push(egui::ViewportEvent::Close);
        h.run_steps(1);
        assert!(h.state().hoi_dong_chay, "đóng app lúc đang bóc tách → hỏi Thoát luôn / Huỷ");
        assert!(!h.state().cho_dong, "chưa đóng");
        h.run_steps(2);
        h.get_by_label("Thoát luôn");
        h.get_by_label("Huỷ").click();
        h.run_steps(2);
        // Không chờ lần chạy xong (máy chạy test song song có thể chậm): chỉ cần hộp đóng và app vẫn mở
        assert!(!h.state().hoi_dong_chay && !h.state().cho_dong, "Huỷ: app vẫn mở, lần chạy tiếp tục");
        let _ = std::fs::remove_dir_all(crate::tach_vb::du_lieu_an::thu_muc_an(&d));
        let _ = std::fs::remove_dir_all(d.parent().unwrap());
    }

    #[test]
    fn boc_tach_reocr_doc_lai_1_file_cap_nhat_bang_va_excel() {
        use crate::gui_boc_tach::ket_qua::TrangThai;
        use egui_kittest::kittest::Queryable;
        // Chạy: VB01 đọc được, VB02 lỗi 500, VB03 đọc được; ReOCR VB02 (2 trang) đọc được
        let (d, mut h, _) = boc_tach_license("reocr", 10, vec![Ok(BT_DAU), Ok(BT_CUOI), Err(500), Ok(BT_DAU), Ok(BT_CUOI), Ok(BT_DAU), Ok(BT_CUOI)]);
        h.get_by_label("Bắt đầu").click();
        cho_boc_tach(&mut h, |s| !s.boc_tach.dang_chay() && s.boc_tach.tt.iter().all(|t| !matches!(t, TrangThai::Cho)));
        h.state_mut().boc_tach.tong_ket = None;
        h.state_mut().boc_tach.kq.i_xem = 1;
        h.run_steps(3);
        assert!(matches!(h.state().boc_tach.tt[1], TrangThai::Loi(_)));
        h.get_by_label("ReOCR").click();
        cho_boc_tach(&mut h, |s| s.boc_tach.kq.doc_lai.is_none() && matches!(s.boc_tach.tt[1], TrangThai::Xong(_)));
        assert!(matches!(&h.state().boc_tach.tt[1], TrangThai::Xong(b) if b.gia_tri["so_ky_hieu"] == "15/TTr-TCKH"));
        let ds = crate::boc_tach::luu::doc(&crate::boc_tach::luu::file_jsonl(&d), "Văn bản hành chính");
        assert!(ds["VB02.pdf"].loi.is_none(), "jsonl ghi bản đọc lại");
        let bang = crate::muc_luc::doc_bang::doc(&crate::boc_tach::excel::duong_dan(&d, ""), None, 1).unwrap();
        assert_eq!(bang.dong[1][4], "15/TTr-TCKH", "Excel cập nhật dòng VB02");
        let _ = std::fs::remove_dir_all(crate::tach_vb::du_lieu_an::thu_muc_an(&d));
        let _ = std::fs::remove_dir_all(d.parent().unwrap());
    }

    #[test]
    fn boc_tach_xoa_hoac_sua_loai_giua_chung_khong_treo_khong_lech_cot() {
        use crate::gui_boc_tach::ket_qua::TrangThai;
        use egui_kittest::kittest::Queryable;
        let (d, mut h, _) = boc_tach_license("doi_loai", 10, vec![Ok(BT_DAU), Ok(BT_CUOI), Ok(BT_DAU), Ok(BT_CUOI), Ok(BT_DAU), Ok(BT_CUOI)]);
        h.get_by_label("Bắt đầu").click();
        h.run_steps(1);
        // Giữa lúc chạy: đảo thứ tự trường của loại đang dùng rồi bỏ chọn loại (như xoá loại)
        h.state_mut().boc_tach.ds_loai[0].truong.reverse();
        h.state_mut().boc_tach.loai = None;
        cho_boc_tach(&mut h, |s| !s.boc_tach.dang_chay());
        let bt = &h.state().boc_tach;
        assert!(bt.tong_ket.is_some(), "lần chạy vẫn kết thúc (không treo)");
        assert!(bt.tt.iter().all(|t| matches!(t, TrangThai::Xong(b) if b.gia_tri["so_ky_hieu"] == "15/TTr-TCKH" && b.gia_tri["nguoi_ky"] == "Trần Thị B")), "đúng cột theo loại lúc bấm Bắt đầu");
        let _ = std::fs::remove_dir_all(crate::tach_vb::du_lieu_an::thu_muc_an(&d));
        let _ = std::fs::remove_dir_all(d.parent().unwrap());
    }

    #[test]
    fn luong_dem_chet_khong_lam_sap_giao_dien() {
        let mut app = UngDung::default();
        let (gui, nhan) = mpsc::channel::<SuKien>();
        app.dang_dem = Some(DangDem { nhan, dung: Arc::new(AtomicBool::new(false)), thu_muc: "x".into(), bat_dau: Instant::now(), lan: app.license.bat_dau(crate::license::ChucNang::Dem).unwrap() });
        drop(gui); // luồng đếm panic/chết: đầu gửi bị huỷ mà chưa có Xong
        assert!(app.nhan_su_kien().is_none());
        assert!(app.dang_dem.is_none());
        assert!(app.trang_thai.starts_with("Lỗi"), "{}", app.trang_thai);
    }

    #[test]
    fn them_dong_du_lieu_di_dang_khong_panic() {
        let mut app = UngDung::default();
        for dong in [
            "",
            "\t",
            "STT\tTrang",
            "1/2",
            "a\tb\tc\td\te\tf\tg\th",       // thiếu cột
            "a\tb\tc\td\te\tf\tg\th\ti\tj", // thừa cột
            "abc/5\t/a/x.pdf => trang: 1\t595\t842\tDọc\tA4\t300\t\tCó",
            "0/5\t/a/x.pdf => trang: 2\t595\t842\tDọc\tA4\t300\t\tCó",
            "18446744073709551615/18446744073709551615\t/a/y.pdf => trang: 1\t\t\t\tZZ\t\t\t",
            "5/0\t/a/z.pdf\t-\t-\t-\t-\t-\t-\t-",
            "Lỗi mở tệp: ",
        ] {
            app.them_dong(dong.to_string());
        }
        // 4 dòng 9 cột + 1 dòng lỗi được nhận, các dòng khác bị bỏ qua; mọi bộ lọc chạy không panic
        assert_eq!(app.dong.len(), 5);
        assert_eq!(app.kho_cua_file.len(), 3, "x.pdf, y.pdf, z.pdf là 3 file");
        for loc in [BoLoc::CanhBao, BoLoc::Loi, BoLoc::Kho(0), BoLoc::Kho(4), BoLoc::TatCa] {
            app.bo_loc = loc;
            let _ = app.dong_hien();
        }
        app.loc_ky_so = LocKySo::Co;
        assert_eq!(app.dong_hien().unwrap(), &[0, 1]);
    }

    #[test]
    fn nut_copy_chi_co_ket_qua_sau_khi_dem_xong() {
        let mut app = UngDung::default();
        assert!(app.ket_qua_chep.is_none());
        let kq = KetQuaDem { dong_tong_hop: vec![], dong_chi_tiet: vec![], tong_hop: "\nKẾT QUẢ ĐẾM\n===\n".into(), so_file_loi: 0, tong_so_trang: 0, quy_a4: None, so_trang_canh_bao: 0 };
        app.thu_muc = std::env::temp_dir().display().to_string();
        let xong = DaXong { thu_muc: std::env::temp_dir().join("dema4_kiem_thu_copy").display().to_string(), thoi_gian: Duration::from_secs(1), da_dung: false };
        std::fs::create_dir_all(&xong.thu_muc).unwrap();
        app.luu_va_thong_bao(&kq, xong);
        assert_eq!(app.ket_qua_chep.as_deref(), Some("KẾT QUẢ ĐẾM\n===\n"));
        let _ = std::fs::remove_dir_all(std::env::temp_dir().join("dema4_kiem_thu_copy"));
    }

    /// Chụp màn Đếm sau khi đếm xong thư mục mẫu 1 (cùng biến môi trường như `chup_man_tach`).
    #[test]
    #[ignore = "cần GPU và thư mục mẫu"]
    fn chup_man_dem() {
        let mau = crate::tach_vb::thu_muc_mau().expect("DEMA4_MAU_TACH");
        let thu_muc_anh = PathBuf::from(std::env::var("DEMA4_ANH").expect("DEMA4_ANH"));
        let mut harness = egui_kittest::Harness::builder().with_size(egui::vec2(1200.0, 760.0)).with_pixels_per_point(1.5).build_eframe(|cc| {
            cai_giao_dien(&cc.egui_ctx);
            let mut app = UngDungChinh { man: Man::Dem, ..Default::default() };
            app.cfg = crate::cau_hinh::CauHinh::default();
            app.dem.thu_muc = mau.join("pdf_goc").display().to_string();
            app
        });
        harness.run_steps(2);
        harness.render().unwrap().save(thu_muc_anh.join("dem_mo_dau.png")).unwrap();
        let ctx = harness.ctx.clone();
        harness.state_mut().dem.bat_dau_dem(&ctx);
        let bat_dau = Instant::now();
        while harness.state().dem.dang_dem.is_some() && bat_dau.elapsed() < Duration::from_secs(120) {
            harness.run_steps(1);
            std::thread::sleep(Duration::from_millis(50));
        }
        harness.run_steps(3);
        harness.render().unwrap().save(thu_muc_anh.join("dem_ket_qua.png")).unwrap();
    }

    /// Chụp màn Tách sau khi phân tích thư mục mẫu 1.
    /// Chạy: DEMA4_MAU_TACH=<thư mục mẫu> DEMA4_ANH=<thư mục ảnh> cargo test --release -- --ignored chup_man_tach
    #[test]
    #[ignore = "cần GPU và thư mục mẫu"]
    fn chup_man_tach() {
        let mau = crate::tach_vb::thu_muc_mau().expect("DEMA4_MAU_TACH");
        let thu_muc_anh = PathBuf::from(std::env::var("DEMA4_ANH").expect("DEMA4_ANH"));
        let mut harness = egui_kittest::Harness::builder().with_size(egui::vec2(1200.0, 760.0)).with_pixels_per_point(1.5).build_eframe(|cc| {
            cai_giao_dien(&cc.egui_ctx);
            let mut app = UngDungChinh { man: Man::Tach, ..Default::default() };
            app.cfg = crate::cau_hinh::CauHinh::default();
            app.tach.thu_muc = mau.join("pdf_goc").display().to_string();
            app
        });
        // Vừa chọn thư mục, chưa Phân tích: cột trái hiện ngay tên các PDF
        for _ in 0..30 {
            harness.run_steps(1);
            std::thread::sleep(Duration::from_millis(50));
        }
        harness.render().unwrap().save(thu_muc_anh.join("tach_0_xem_truoc.png")).unwrap();
        let ch = harness.state().cfg.cau_hinh_phan_tich();
        harness.state_mut().tach.bam_phan_tich(&ch);
        let bat_dau = Instant::now();
        while harness.state().tach.dang_chay() && bat_dau.elapsed() < Duration::from_secs(120) {
            harness.run_steps(1);
            std::thread::sleep(Duration::from_millis(50));
        }
        // Chờ luồng ảnh nhỏ render các ô đang hiện
        for _ in 0..40 {
            harness.run_steps(1);
            std::thread::sleep(Duration::from_millis(50));
        }
        harness.render().unwrap().save(thu_muc_anh.join("tach_1_tat_ca.png")).unwrap();
        // Chọn 1 trang ở cuối danh sách → cột trái đánh dấu + tự cuộn tới hồ sơ; rồi thu gọn cột, rồi tìm
        let cuoi = harness.state().tach.thu_tu_hien().last().copied();
        if let Some(k) = cuoi {
            harness.state_mut().tach.chon.chon_rieng(k);
        }
        harness.run_steps(3);
        harness.render().unwrap().save(thu_muc_anh.join("tach_1b_dang_xem.png")).unwrap();
        harness.state_mut().tach.trai_gon = true;
        harness.run_steps(3);
        harness.render().unwrap().save(thu_muc_anh.join("tach_1c_gon.png")).unwrap();
        harness.state_mut().tach.trai_gon = false;
        harness.state_mut().tach.tim_hs = "2".into();
        harness.run_steps(3);
        harness.render().unwrap().save(thu_muc_anh.join("tach_1d_tim.png")).unwrap();
        harness.state_mut().tach.tim_hs.clear();
        harness.state_mut().tach.chon.bo_het();
        harness.state_mut().tach.loc = crate::gui_tach::bang_trang::Loc::NghiTrang;
        harness.run_steps(2);
        let dau = harness.state().tach.thu_tu_hien().first().copied();
        if let Some(k) = dau {
            harness.state_mut().tach.chon.chon_rieng(k);
        }
        for _ in 0..20 {
            harness.run_steps(1);
            std::thread::sleep(Duration::from_millis(50));
        }
        harness.render().unwrap().save(thu_muc_anh.join("tach_2_nghi_trang.png")).unwrap();
        let cfg = harness.state().cfg.clone();
        harness.state_mut().hop_cau_hinh = Some(crate::gui_tach::hop_cau_hinh::HopCauHinh::moi(&cfg, crate::gui_tach::hop_cau_hinh::TabCauHinh::Tach));
        harness.run_steps(3);
        harness.render().unwrap().save(thu_muc_anh.join("tach_3_cau_hinh.png")).unwrap();
        let mut cfg_dem = cfg.clone();
        cfg_dem.ranh_gioi[3] = 380.0;
        let mut hop = crate::gui_tach::hop_cau_hinh::HopCauHinh::moi(&cfg_dem, crate::gui_tach::hop_cau_hinh::TabCauHinh::Dem);
        hop.dat_o_thu("370");
        harness.state_mut().hop_cau_hinh = Some(hop);
        harness.run_steps(3);
        harness.render().unwrap().save(thu_muc_anh.join("tach_4_cau_hinh_dem.png")).unwrap();
        // Hộp Cấu hình với giá trị mặc định, đủ 3 tab (ảnh README)
        for (ten, tab) in [("cau_hinh_dem", crate::gui_tach::hop_cau_hinh::TabCauHinh::Dem), ("cau_hinh_tach", crate::gui_tach::hop_cau_hinh::TabCauHinh::Tach), ("cau_hinh_muc_luc", crate::gui_tach::hop_cau_hinh::TabCauHinh::MucLuc)] {
            harness.state_mut().hop_cau_hinh = Some(crate::gui_tach::hop_cau_hinh::HopCauHinh::moi(&cfg, tab));
            harness.run_steps(3);
            harness.render().unwrap().save(thu_muc_anh.join(format!("{ten}.png"))).unwrap();
        }
        harness.state_mut().hop_cau_hinh = None;
        harness.state_mut().tro_giup = Some(crate::tro_giup::HopTroGiup::HuongDan(crate::tro_giup::TabHuongDan::Tach));
        harness.run_steps(3);
        harness.render().unwrap().save(thu_muc_anh.join("tach_5_huong_dan.png")).unwrap();
        // Tab Văn bản: Lưới, 1 trang 100 %, 2 trang 75 %, hộp phóng to
        harness.state_mut().tro_giup = None;
        harness.state_mut().tach.tab = crate::gui_tach::Tab::VanBan;
        harness.state_mut().tach.vb = std::env::var("DEMA4_VB").ok().and_then(|v| v.parse().ok()).unwrap_or(1);
        for (ten, che_do, ty_le) in [("tach_6_vb_luoi", crate::cau_hinh::CheDoVb::Luoi, 100), ("tach_7_vb_1trang", crate::cau_hinh::CheDoVb::MotTrang, 100), ("tach_8_vb_2trang", crate::cau_hinh::CheDoVb::HaiTrang, 75)] {
            harness.state_mut().cfg.che_do_vb = che_do;
            harness.state_mut().cfg.ty_le_vb = ty_le;
            for _ in 0..30 {
                harness.run_steps(1);
                std::thread::sleep(Duration::from_millis(50));
            }
            harness.render().unwrap().save(thu_muc_anh.join(format!("{ten}.png"))).unwrap();
        }
        let ds = harness.state().tach.thu_tu_hien().to_vec();
        harness.state_mut().tach.phong_to = Some(crate::gui_tach::phong_to::PhongTo::moi(ds.clone(), ds[0]));
        for _ in 0..30 {
            harness.run_steps(1);
            std::thread::sleep(Duration::from_millis(50));
        }
        harness.render().unwrap().save(thu_muc_anh.join("tach_9_phong_to.png")).unwrap();
        // Hộp phóng to ở tab Hồ sơ (có S I B)
        harness.state_mut().tach.phong_to = None;
        harness.state_mut().tach.tab = crate::gui_tach::Tab::HoSo;
        harness.state_mut().tach.loc = crate::gui_tach::bang_trang::Loc::TatCa;
        harness.run_steps(2);
        let ds = harness.state().tach.thu_tu_hien().to_vec();
        harness.state_mut().tach.phong_to = Some(crate::gui_tach::phong_to::PhongTo::moi(ds.clone(), ds[ds.len().min(10) - 1]));
        for _ in 0..20 {
            harness.run_steps(1);
            std::thread::sleep(Duration::from_millis(50));
        }
        harness.render().unwrap().save(thu_muc_anh.join("tach_9b_phong_to_hs.png")).unwrap();
        // Hộp phóng to trong bộ lọc Nghi trắng: có thanh hỏi duyệt như lưới
        harness.state_mut().tach.phong_to = None;
        harness.state_mut().tach.loc = crate::gui_tach::bang_trang::Loc::NghiTrang;
        harness.run_steps(2);
        let ds = harness.state().tach.thu_tu_hien().to_vec();
        if let Some(&k) = ds.first() {
            harness.state_mut().tach.phong_to = Some(crate::gui_tach::phong_to::PhongTo::moi(ds.clone(), k));
            for _ in 0..30 {
                harness.run_steps(1);
                std::thread::sleep(Duration::from_millis(50));
            }
            harness.render().unwrap().save(thu_muc_anh.join("tach_9c_phong_to_nghi.png")).unwrap();
        }
    }

    /// Chụp lúc đang Phân tích (bản sao thư mục mẫu không có cache): vạch tiến độ hồ sơ ở cột trái.
    /// Chạy: DEMA4_MAU_TACH=<thư mục mẫu> DEMA4_ANH=<thư mục ảnh> cargo test -- --ignored chup_dang_phan_tich
    #[test]
    #[ignore = "cần GPU và thư mục mẫu"]
    fn chup_dang_phan_tich() {
        let mau = crate::tach_vb::thu_muc_mau().expect("DEMA4_MAU_TACH");
        let thu_muc_anh = PathBuf::from(std::env::var("DEMA4_ANH").expect("DEMA4_ANH"));
        let ban_sao = std::env::temp_dir().join(format!("dema4_dang_pt_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&ban_sao);
        std::fs::create_dir_all(&ban_sao).unwrap();
        for f in std::fs::read_dir(mau.join("pdf_goc")).unwrap().flatten() {
            if f.path().extension().is_some_and(|e| e == "pdf") {
                std::fs::copy(f.path(), ban_sao.join(f.file_name())).unwrap();
            }
        }
        let tm = ban_sao.display().to_string();
        let mut harness = egui_kittest::Harness::builder().with_size(egui::vec2(1200.0, 760.0)).with_pixels_per_point(1.5).build_eframe(move |cc| {
            cai_giao_dien(&cc.egui_ctx);
            let mut app = UngDungChinh { man: Man::Tach, ..Default::default() };
            app.cfg = crate::cau_hinh::CauHinh::default();
            app.tach.thu_muc = tm.clone();
            let ch = app.cfg.cau_hinh_phan_tich();
            app.tach.bam_phan_tich(&ch);
            app
        });
        let bat_dau = Instant::now();
        let mut lan = 0;
        while harness.state().tach.dang_chay() && bat_dau.elapsed() < Duration::from_secs(120) {
            harness.run_steps(1);
            std::thread::sleep(Duration::from_millis(50));
            lan += 1;
            if lan % 40 == 0 && lan <= 160 {
                harness.render().unwrap().save(thu_muc_anh.join(format!("dang_pt_{lan}.png"))).unwrap();
            }
        }
        let _ = std::fs::remove_dir_all(&ban_sao);
    }

    /// Vẽ giao diện ra ảnh PNG (không mở cửa sổ) từ một file chi tiết thật để xem bố cục.
    /// Chạy: DEMA4_MAU=<..._dem_chitiet.txt> DEMA4_ANH=<thư mục ảnh> cargo test -- --ignored chup_giao_dien
    /// Chụp hộp Cấu hình (2 tab) và Hướng dẫn để so với prototype. Chạy: DEMA4_ANH=<thư mục ảnh> cargo test -- --ignored chup_hop
    #[test]
    #[ignore = "cần GPU, chỉ chạy tay khi chỉnh giao diện"]
    fn chup_hop() {
        use egui_kittest::kittest::Queryable;
        let thu_muc_anh = PathBuf::from(std::env::var("DEMA4_ANH").expect("DEMA4_ANH"));
        for (ten, tab) in [("ch_dem", "Đếm trang A4"), ("ch_tach", "Tách PDF")] {
            let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1100.0, 720.0)).with_pixels_per_point(1.5).build_eframe(|cc| {
                cai_giao_dien(&cc.egui_ctx);
                UngDungChinh { man: Man::Dem, cfg: crate::cau_hinh::CauHinh::default(), ..Default::default() }
            });
            h.run();
            h.get_by_label("Cấu hình").click();
            h.run();
            h.get_by_label(tab).click();
            h.run_steps(4);
            h.render().unwrap().save(thu_muc_anh.join(format!("{ten}.png"))).unwrap();
        }
        use crate::tro_giup::{HopTroGiup, TabHuongDan};
        let hop_mau = |ten: &str| match ten {
            "hd_dem" => HopTroGiup::HuongDan(TabHuongDan::Dem),
            "hd_tach" => HopTroGiup::HuongDan(TabHuongDan::Tach),
            "thong_tin" => HopTroGiup::ThongTin,
            _ => {
                let (gui, nhan) = mpsc::channel();
                gui.send(Ok("v9.9.9".to_string())).unwrap();
                HopTroGiup::CapNhat { nhan, kq: None }
            }
        };
        for ten in ["hd_dem", "hd_tach", "thong_tin", "cap_nhat"] {
            let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1100.0, 720.0)).with_pixels_per_point(1.5).build_eframe(|cc| {
                cai_giao_dien(&cc.egui_ctx);
                UngDungChinh { man: Man::Dem, cfg: crate::cau_hinh::CauHinh::default(), tro_giup: Some(hop_mau(ten)), ..Default::default() }
            });
            h.run_steps(4);
            h.render().unwrap().save(thu_muc_anh.join(format!("{ten}.png"))).unwrap();
        }
        {
            let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1100.0, 720.0)).with_pixels_per_point(1.5).build_eframe(|cc| {
                cai_giao_dien(&cc.egui_ctx);
                UngDungChinh { man: Man::Ky, cfg: crate::cau_hinh::CauHinh::default(), ..Default::default() }
            });
            h.run_steps(4);
            h.render().unwrap().save(thu_muc_anh.join("ky_mo_dau.png")).unwrap();
        }
        for ten in ["chua_tach", "phan_tich_lai", "dang_tach", "tach_xong", "het_luot", "het_luot_offline"] {
            let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1100.0, 720.0)).with_pixels_per_point(1.5).build_eframe(|cc| {
                cai_giao_dien(&cc.egui_ctx);
                let mut app = UngDungChinh { man: Man::Tach, cfg: crate::cau_hinh::CauHinh::default(), ..Default::default() };
                app.tach.mo_popup_mau(ten);
                app
            });
            h.run_steps(4);
            h.render().unwrap().save(thu_muc_anh.join(format!("{ten}.png"))).unwrap();
        }
    }

    /// Chụp màn Sinh mục lục (fixture trong repo): mở đầu, tab Mẫu, đang sửa nguồn, tab Kết quả, popup đã sinh.
    /// Mở app vào Trang chủ; bấm ô chức năng vào màn đó; bấm logo góc dưới phải màn giới thiệu → về Trang chủ.
    #[test]
    fn trang_chu_mo_mac_dinh_va_logo_goc_ve_trang_chu() {
        use egui_kittest::kittest::Queryable;
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1240.0, 820.0)).build_eframe(|cc| {
            cai_giao_dien(&cc.egui_ctx);
            UngDungChinh { cfg: crate::cau_hinh::CauHinh::default(), muc_luc: crate::gui_muc_luc::ManMucLuc::tu_cau_hinh(&Default::default()), ..Default::default() }
        });
        h.run();
        assert_eq!(h.state().man, Man::TrangChu);
        h.get_by_label("Ký văn bản").click();
        h.run();
        assert_eq!(h.state().man, Man::Ky);
        h.get_by_label("Trang chủ").click();
        h.run();
        h.run();
        assert_eq!(h.state().man, Man::TrangChu, "logo góc dưới phải → Trang chủ");
    }

    /// Màn giới thiệu 4 chức năng (logo lớn trên tiêu đề).
    /// Chạy: DEMA4_ANH=<thư mục ảnh> cargo test --release -- --ignored chup_gioi_thieu
    #[test]
    #[ignore = "cần GPU"]
    fn chup_gioi_thieu() {
        let thu_muc_anh = PathBuf::from(std::env::var("DEMA4_ANH").expect("DEMA4_ANH"));
        for (man, ten) in [(Man::TrangChu, "gt_trang_chu.png"), (Man::Dem, "gt_dem.png"), (Man::Tach, "gt_tach.png"), (Man::MucLuc, "gt_muc_luc.png"), (Man::BocTach, "gt_boc_tach.png"), (Man::ChuanTen, "gt_chuan_ten.png"), (Man::Ky, "gt_ky.png"), (Man::Aip, "gt_aip.png")] {
            // DEMA4_RONG / DEMA4_CAO: thử cỡ cửa sổ khác (mặc định app 1100 × 720)
            let rong = std::env::var("DEMA4_RONG").ok().and_then(|v| v.parse().ok()).unwrap_or(1240.0);
            let cao = std::env::var("DEMA4_CAO").ok().and_then(|v| v.parse().ok()).unwrap_or(820.0);
            let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(rong, cao)).with_pixels_per_point(1.5).build_eframe(move |cc| {
                cai_giao_dien(&cc.egui_ctx);
                UngDungChinh { man, cfg: crate::cau_hinh::CauHinh::default(), muc_luc: crate::gui_muc_luc::ManMucLuc::tu_cau_hinh(&Default::default()), trang_chu: crate::trang_chu::TrangChu::thu("192.168.1.5"), ..Default::default() }
            });
            h.run_steps(3);
            h.render().unwrap().save(thu_muc_anh.join(ten)).unwrap();
        }
    }

    /// Trang chủ có Làm tiếp gần đây (5 dòng mẫu, 1 dòng thư mục không còn) cho `docs/anh/trang-chu.png`.
    /// Chạy: DEMA4_ANH=<thư mục ảnh> cargo test --release -- --ignored chup_trang_chu_gan_day
    #[test]
    #[ignore = "cần GPU"]
    fn chup_trang_chu_gan_day() {
        use crate::gan_day::{ChucNang, MucGanDay, TinhTrang};
        let thu_muc_anh = PathBuf::from(std::env::var("DEMA4_ANH").expect("DEMA4_ANH"));
        let gio = crate::gan_day::bay_gio_ms();
        let muc = |cn, p: &str, chu: &str, xong, tong, loi, truoc_phut: u64| MucGanDay { luc: gio - truoc_phut * 60_000, ..MucGanDay::moi(cn, p, TinhTrang { chu: chu.into(), xong, tong, loi }) };
        let mut bt = muc(ChucNang::BocTach, r"D:\SoHoa\Phong_Noi_vu\VB_2023", "60/100 file · 2 lỗi", 62, 100, true, 12);
        bt.loai = Some("Văn bản hành chính".into());
        let mut ml = muc(ChucNang::MucLuc, r"D:\SoHoa\Bien_muc\bien_muc_2024.xlsx", "Đã sinh 35 mục lục", 0, 0, false, 60 * 26);
        ml.mau = Some("1".into());
        let ds = vec![
            muc(ChucNang::Tach, r"D:\SoHoa\Phong_Noi_vu\HS_2024", "42/120 hồ sơ đã duyệt · 3 nghi trắng, 1 xoay", 42, 120, false, 3),
            bt,
            muc(ChucNang::XoaGhim, r"D:\SoHoa\Phong_Noi_vu\HS_2025", "Đã xoá ghim 86/86 file", 86, 86, false, 40),
            ml,
            muc(ChucNang::Dem, r"E:\USB\Ho_so_ban_giao", "1.234 trang A4 · 87 file", 0, 0, false, 60 * 24 * 3),
        ];
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1200.0, 800.0)).with_pixels_per_point(1.5).build_eframe(move |cc| {
            cai_giao_dien(&cc.egui_ctx);
            let mut app = UngDungChinh { cfg: crate::cau_hinh::CauHinh::default(), muc_luc: crate::gui_muc_luc::ManMucLuc::tu_cau_hinh(&Default::default()), trang_chu: crate::trang_chu::TrangChu::thu("192.168.1.5"), ..Default::default() };
            app.gan_day.ds = ds.clone();
            app.gan_day.mat = vec![false, false, false, false, true];
            app
        });
        h.run_steps(3);
        h.render().unwrap().save(thu_muc_anh.join("trang-chu.png")).unwrap();
    }

    /// Cấu hình › Bóc tách: Mô hình đọc (Nội bộ, Gemini có khoá, Nâng cao), Nguồn văn bản, Ghi kết quả.
    /// Chạy: DEMA4_ANH=<thư mục ảnh> cargo test --release -- --ignored chup_cau_hinh_boc_tach
    #[test]
    #[ignore = "cần GPU"]
    fn chup_cau_hinh_boc_tach() {
        use crate::gui_boc_tach::cau_hinh::Muc;
        let thu_muc_anh = PathBuf::from(std::env::var("DEMA4_ANH").expect("DEMA4_ANH"));
        let mut cfg = crate::cau_hinh::CauHinh::default();
        let b = &mut cfg.boc_tach;
        (b.mo_hinh_mut(NhaCungCap::NoiBo).dia_chi, b.mo_hinh_mut(NhaCungCap::NoiBo).model) = ("http://192.168.1.5:8001/v1".into(), "5CD-AI/Vintern-1B-v3_5".into());
        b.mo_hinh_mut(NhaCungCap::Gemini).model = "gemini-2.5-flash".into();
        b.mac_dinh = Some(NhaCungCap::NoiBo);
        b.sheet_link = "https://docs.google.com/spreadsheets/d/1AbC/edit".into();
        let khoa: std::collections::BTreeMap<String, String> = [("gemini".to_string(), "khoa-minh-hoa".to_string())].into();
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1240.0, 860.0)).with_pixels_per_point(1.5).build_eframe({
            let cfg = cfg.clone();
            move |cc| {
                cai_giao_dien(&cc.egui_ctx);
                UngDungChinh { man: Man::BocTach, cfg: cfg.clone(), ..Default::default() }
            }
        });
        for (ten, muc, ncc, nang_cao) in [("cau_hinh_bt_noi_bo", Muc::MoHinh, NhaCungCap::NoiBo, false), ("cau_hinh_bt_gemini", Muc::MoHinh, NhaCungCap::Gemini, true), ("cau_hinh_bt_nguon", Muc::Nguon, NhaCungCap::NoiBo, false), ("cau_hinh_bt_ghi", Muc::Ghi, NhaCungCap::NoiBo, false)] {
            let mut hop = crate::gui_tach::hop_cau_hinh::HopCauHinh::moi(&cfg, crate::gui_tach::hop_cau_hinh::TabCauHinh::BocTach);
            hop.khoa = khoa.clone();
            (hop.bt.muc, hop.bt.ncc) = (muc, ncc);
            if nang_cao {
                hop.bt.mo_nang_cao();
            }
            h.state_mut().hop_cau_hinh = Some(hop);
            h.run_steps(3);
            h.render().unwrap().save(thu_muc_anh.join(format!("{ten}.png"))).unwrap();
        }
    }

    /// Màn Bóc tách với 3 PDF tổng hợp + máy chủ giả: giới thiệu, tab Trường dữ liệu, sau Thử đọc, popup Câu lệnh / Chỉnh sửa loại.
    /// Chạy: DEMA4_ANH=<thư mục ảnh> cargo test --release -- --ignored chup_man_boc_tach
    #[test]
    #[ignore = "cần GPU"]
    fn chup_man_boc_tach() {
        let thu_muc_anh = PathBuf::from(std::env::var("DEMA4_ANH").expect("DEMA4_ANH"));
        let d = std::env::temp_dir().join(format!("dema4_chup_bt_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("HS-01")).unwrap();
        for (f, n) in [("HS-01/HS01_VB01.pdf", 4), ("HS-01/HS01_VB02.pdf", 2), ("HS-01/HS01_VB03.pdf", 3)] {
            crate::tach_vb::tach::tests::tao_pdf(&d.join(f), n);
        }
        let tl = |s: &str| serde_json::json!({ "choices": [{ "message": { "content": s }, "finish_reason": "stop" }] }).to_string();
        let dau = r#"{"loai_van_ban": "Tờ trình", "so_ky_hieu": "Số 15/TTr-TCKH", "ngay_thang": "20 tháng 01 năm 2015", "tac_gia": "Phòng Tài chính - Kế hoạch", "trich_yeu": "Phê duyệt dự toán kinh phí", "nguoi_ky": ""}"#;
        let cuoi = r#"{"loai_van_ban": "", "so_ky_hieu": "", "ngay_thang": "", "tac_gia": "", "trich_yeu": "", "nguoi_ky": "Trần Thị B"}"#;
        let (dc, _n) = crate::boc_tach::mo_hinh::tests::may_chu_gia(vec![(200, vec![], tl(dau)), (200, vec![], tl(cuoi))]);
        let mut cfg = crate::cau_hinh::CauHinh::default();
        (cfg.boc_tach.mo_hinh_mut(NhaCungCap::NoiBo).dia_chi, cfg.boc_tach.mo_hinh_mut(NhaCungCap::NoiBo).model) = (dc, "5CD-AI/Vintern-1B-v3_5".into());
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1240.0, 820.0)).with_pixels_per_point(1.5).build_eframe(move |cc| {
            cai_giao_dien(&cc.egui_ctx);
            UngDungChinh { man: Man::BocTach, cfg: cfg.clone(), khoa_bt: Default::default(), ..Default::default() }
        });
        h.run_steps(3);
        h.render().unwrap().save(thu_muc_anh.join("bt_gioi_thieu.png")).unwrap();
        let ctx = h.ctx.clone();
        h.state_mut().boc_tach.chon_thu_muc(r"/tmp/SoHoa/Van_ban".into(), &ctx);
        h.state_mut().boc_tach.chon_thu_muc(d.display().to_string(), &ctx);
        for _ in 0..40 {
            h.run_steps(1);
            if !h.state().boc_tach.files.is_empty() {
                break;
            }
            std::thread::sleep(Duration::from_millis(30));
        }
        h.state_mut().boc_tach.ncc = Some(NhaCungCap::NoiBo);
        h.state_mut().boc_tach.thu_muc = r"D:\SoHoa\Van_ban".into();
        h.run_steps(3);
        h.render().unwrap().save(thu_muc_anh.join("bt_gioi_thieu_2_buoc.png")).unwrap();
        h.state_mut().boc_tach.loai = Some(0);
        h.state_mut().boc_tach.truong.i_file = 2;
        h.state_mut().boc_tach.truong.chon = 1;
        for _ in 0..20 {
            h.run_steps(1);
            std::thread::sleep(Duration::from_millis(30));
        }
        h.render().unwrap().save(thu_muc_anh.join("bt_truong.png")).unwrap();
        use egui_kittest::kittest::Queryable;
        h.get_by_label("Thử đọc").click();
        for _ in 0..60 {
            h.run_steps(1);
            std::thread::sleep(Duration::from_millis(30));
        }
        h.render().unwrap().save(thu_muc_anh.join("bt_truong_thu.png")).unwrap();
        h.get_by_label("Câu lệnh").click();
        h.run_steps(3);
        h.render().unwrap().save(thu_muc_anh.join("bt_cau_lenh.png")).unwrap();
        h.state_mut().boc_tach.hop = None;
        h.get_by_label("Chỉnh sửa loại tài liệu").click();
        h.run_steps(3);
        h.render().unwrap().save(thu_muc_anh.join("bt_sua_loai.png")).unwrap();
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Tab Kết quả bóc: popup xong, sau khi đóng, lọc "lỗi", file đang bóc (vòng xoay).
    /// Chạy: DEMA4_ANH=<thư mục ảnh> cargo test --release -- --ignored chup_ket_qua_boc_tach
    #[test]
    #[ignore = "cần GPU"]
    fn chup_ket_qua_boc_tach() {
        use crate::gui_boc_tach::ket_qua::TrangThai;
        use egui_kittest::kittest::Queryable;
        let thu_muc_anh = PathBuf::from(std::env::var("DEMA4_ANH").expect("DEMA4_ANH"));
        let (d, cfg) = boc_tach_thu("chup_kq", vec![Ok(BT_DAU), Ok(BT_CUOI), Err(500), Ok(BT_DAU), Ok(BT_CUOI)]);
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1240.0, 820.0)).with_pixels_per_point(1.5).build_eframe(move |cc| {
            cai_giao_dien(&cc.egui_ctx);
            UngDungChinh { man: Man::BocTach, cfg: cfg.clone(), khoa_bt: Default::default(), ..Default::default() }
        });
        let ctx = h.ctx.clone();
        let _ = std::fs::remove_file(crate::boc_tach::luu::file_jsonl(&d));
        h.state_mut().boc_tach.chon_thu_muc(d.display().to_string(), &ctx);
        cho_boc_tach(&mut h, |s| s.boc_tach.files.len() == 3);
        (h.state_mut().boc_tach.ncc, h.state_mut().boc_tach.loai) = (Some(NhaCungCap::NoiBo), Some(0));
        h.run_steps(2);
        h.get_by_label("Bắt đầu").click();
        cho_boc_tach(&mut h, |s| !s.boc_tach.dang_chay() && s.boc_tach.tt.iter().all(|t| !matches!(t, TrangThai::Cho)));
        h.state_mut().boc_tach.kq.i_xem = 0;
        for _ in 0..20 {
            h.run_steps(1);
            std::thread::sleep(Duration::from_millis(30));
        }
        h.render().unwrap().save(thu_muc_anh.join("bt_xong.png")).unwrap();
        h.state_mut().boc_tach.tong_ket = None;
        // Ảnh tài liệu: đường dẫn trung tính (chỉ đổi chữ hiển thị, không chạy gì thêm)
        let that = std::mem::replace(&mut h.state_mut().boc_tach.thu_muc, r"D:\SoHoa\Van_ban".into());
        h.run_steps(3);
        h.render().unwrap().save(thu_muc_anh.join("bt_ket_qua.png")).unwrap();
        h.state_mut().boc_tach.thu_muc = that;
        h.state_mut().boc_tach.kq.xem.hai_trang = true;
        h.run_steps(5);
        h.render().unwrap().save(thu_muc_anh.join("bt_hai_trang.png")).unwrap();
        h.state_mut().boc_tach.kq.xem.hai_trang = false;
        h.state_mut().boc_tach.kq.loc = "lỗi".into();
        h.state_mut().boc_tach.kq.i_xem = 1;
        h.run_steps(5);
        h.render().unwrap().save(thu_muc_anh.join("bt_loc_loi.png")).unwrap();
        h.state_mut().boc_tach.kq.loc.clear();
        h.state_mut().boc_tach.tt[2] = TrangThai::Dang;
        h.state_mut().boc_tach.kq.i_xem = 2;
        h.run_steps(5);
        h.render().unwrap().save(thu_muc_anh.join("bt_dang_boc.png")).unwrap();
        let _ = std::fs::remove_dir_all(crate::tach_vb::du_lieu_an::thu_muc_an(&d));
        let _ = std::fs::remove_dir_all(d.parent().unwrap());
    }

    /// Ô thư mục có nút ⓧ ở màn Đếm và Tách (đường dẫn giả, không cần dữ liệu mẫu).
    /// Chạy: DEMA4_ANH=<thư mục ảnh> cargo test --release -- --ignored chup_o_thu_muc
    #[test]
    #[ignore = "cần GPU"]
    fn chup_o_thu_muc() {
        let thu_muc_anh = PathBuf::from(std::env::var("DEMA4_ANH").expect("DEMA4_ANH"));
        for (man, ten) in [(Man::Dem, "o_dem.png"), (Man::Tach, "o_tach.png")] {
            let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1240.0, 300.0)).with_pixels_per_point(1.5).build_eframe(move |cc| {
                cai_giao_dien(&cc.egui_ctx);
                let mut app = UngDungChinh { man, cfg: crate::cau_hinh::CauHinh::default(), ..Default::default() };
                app.dem.thu_muc = r"D:\SoHoa\Ho_so_PDF".into();
                app.dem.so_pdf = Some(48);
                app.tach.thu_muc = r"D:\SoHoa\Ho_so_PDF".into();
                app
            });
            h.run_steps(3);
            h.render().unwrap().save(thu_muc_anh.join(ten)).unwrap();
        }
    }

    /// Chạy: DEMA4_ANH=<thư mục ảnh> cargo test --release -- --ignored chup_man_muc_luc
    #[test]
    #[ignore = "cần GPU"]
    fn chup_man_muc_luc() {
        let thu_muc_anh = PathBuf::from(std::env::var("DEMA4_ANH").expect("DEMA4_ANH"));
        let tao = |nap: bool| {
            // DEMA4_RONG / DEMA4_PPP: thử bề rộng cửa sổ và tỉ lệ điểm ảnh khác (kiểm tra thẳng hàng)
            let rong = std::env::var("DEMA4_RONG").ok().and_then(|v| v.parse().ok()).unwrap_or(1240.0);
            let ppp = std::env::var("DEMA4_PPP").ok().and_then(|v| v.parse().ok()).unwrap_or(1.5);
            let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(rong, 820.0)).with_pixels_per_point(ppp).build_eframe(move |cc| {
                cai_giao_dien(&cc.egui_ctx);
                let mut app = UngDungChinh { man: Man::MucLuc, cfg: crate::cau_hinh::CauHinh::default(), ..Default::default() };
                app.muc_luc = if nap { crate::gui_muc_luc::tests::man_thu(5) } else { crate::gui_muc_luc::ManMucLuc::tu_cau_hinh(&Default::default()) };
                if nap {
                    // Ảnh dùng cho README (repo công khai): đường dẫn hiển thị trung tính, không lộ thư mục máy dev
                    app.muc_luc.file = r"D:\SoHoa\Bien_muc\Bien_muc_tong_hop.xlsx".into();
                }
                app
            });
            h.run_steps(3);
            h
        };
        let mut h = tao(false);
        h.render().unwrap().save(thu_muc_anh.join("ml_1_mo_dau.png")).unwrap();
        let mut h = tao(true);
        h.render().unwrap().save(thu_muc_anh.join("ml_2_mau.png")).unwrap();
        h.state_mut().muc_luc.mo_xem_dong_thu();
        h.run_steps(3);
        h.render().unwrap().save(thu_muc_anh.join("ml_7_xem_dong.png")).unwrap();
        let mut h = tao(true);
        h.state_mut().muc_luc.mo = Some("nguoi_lap".into());
        h.run_steps(3);
        h.render().unwrap().save(thu_muc_anh.join("ml_3_sua_nguon.png")).unwrap();
        h.state_mut().muc_luc.mo = None;
        h.state_mut().muc_luc.tab = crate::gui_muc_luc::Tab::KetQua;
        h.run_steps(3);
        h.render().unwrap().save(thu_muc_anh.join("ml_4_ket_qua.png")).unwrap();
        h.state_mut().muc_luc.mo_hop_ghep_thu();
        h.run_steps(3);
        h.render().unwrap().save(thu_muc_anh.join("ml_5_hop_ghep.png")).unwrap();
        let mut h = tao(true);
        let cfg = h.state().cfg.clone();
        h.state_mut().hop_cau_hinh = Some(crate::gui_tach::hop_cau_hinh::HopCauHinh::moi(&cfg, crate::gui_tach::hop_cau_hinh::TabCauHinh::MucLuc));
        h.run_steps(3);
        h.render().unwrap().save(thu_muc_anh.join("ml_6_cau_hinh.png")).unwrap();
        // Mẫu riêng (đường dẫn + ⓧ), mẫu sai yêu cầu (vẫn xem nội dung), bỏ mẫu (nổi bước 2)
        let rieng = std::env::temp_dir().join("Mau_rieng_don_vi.docx");
        std::fs::write(&rieng, crate::muc_luc::mau::MAU_CO_SAN[1].1).unwrap();
        let mut h = tao(true);
        h.state_mut().muc_luc.dat_mau_thu(&rieng.display().to_string());
        h.run_steps(3);
        h.render().unwrap().save(thu_muc_anh.join("ml_8_mau_rieng.png")).unwrap();
        let sai = std::env::temp_dir().join("Mau_sai.docx");
        std::fs::write(&sai, crate::gui_muc_luc::tests::docx_khong_bang()).unwrap();
        h.state_mut().muc_luc.dat_mau_thu(&sai.display().to_string());
        h.run_steps(3);
        h.render().unwrap().save(thu_muc_anh.join("ml_9_mau_sai.png")).unwrap();
        h.state_mut().muc_luc.bo_mau_thu();
        h.run_steps(3);
        h.render().unwrap().save(thu_muc_anh.join("ml_10_bo_mau.png")).unwrap();
        // Chọn mẫu trước file biên mục: tab Mẫu xem ngay
        let mut h = tao(false);
        h.state_mut().muc_luc.dat_mau_thu("1");
        h.run_steps(3);
        h.render().unwrap().save(thu_muc_anh.join("ml_11_chi_mau.png")).unwrap();
        // Mẫu 04 – Vĩnh Phúc: tab Mẫu và tab Kết quả sau khi ghép biến (ảnh README)
        let mut h = tao(true);
        // Dữ liệu minh hoạ tổng hợp (đủ cột cho mọi biến của mẫu 04), đường dẫn hiển thị trung tính
        h.state_mut().muc_luc.nap_thu(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests_data/muc_luc/bien_muc_minh_hoa.xlsx"), "Bien muc", 1);
        h.state_mut().muc_luc.file = r"D:\SoHoa\Bien_muc\Bien_muc_tong_hop.xlsx".into();
        h.state_mut().muc_luc.dat_mau_thu("4");
        h.run_steps(3);
        h.render().unwrap().save(thu_muc_anh.join("ml_12_mau04_mau.png")).unwrap();
        h.state_mut().muc_luc.tab = crate::gui_muc_luc::Tab::KetQua;
        h.run_steps(3);
        h.render().unwrap().save(thu_muc_anh.join("ml_13_mau04_ket_qua.png")).unwrap();
        let _ = std::fs::remove_file(&rieng);
        let _ = std::fs::remove_file(&sai);
    }

    #[test]
    #[ignore = "cần GPU và file mẫu, chỉ chạy tay khi chỉnh giao diện"]
    fn chup_giao_dien() {
        let mau = std::env::var("DEMA4_MAU").expect("DEMA4_MAU");
        let thu_muc_anh = PathBuf::from(std::env::var("DEMA4_ANH").expect("DEMA4_ANH"));
        let noi_dung = std::fs::read_to_string(&mau).unwrap();

        let tao_app = |dang_dem: bool, bo_loc: BoLoc, popup: bool| {
            let mut app = app_mau(&noi_dung);
            app.thu_muc = Path::new(&mau).parent().unwrap().display().to_string();
            app.them_dong(format!("Lỗi mở tệp: {}/loi/file_hong.pdf", app.thu_muc));
            app.bo_loc = bo_loc;
            if dang_dem {
                let (gui, nhan) = mpsc::channel();
                std::mem::forget(gui); // giữ kênh mở để app coi như đang đếm
                app.dang_dem = Some(DangDem { nhan, dung: Arc::new(AtomicBool::new(false)), thu_muc: app.thu_muc.clone(), bat_dau: Instant::now(), lan: app.license.bat_dau(crate::license::ChucNang::Dem).unwrap() });
                app.tien_do = Some((48, 121));
            } else {
                app.tien_do = Some((121, 121));
                app.ket_qua_chep = Some("KẾT QUẢ ĐẾM".into());
            }
            if popup {
                app.co_telegram = true;
                app.thong_bao = Some(ThongBaoXong {
                    ten_thu_muc: "appt".into(),
                    so_file_dem: 115,
                    so_file_loi: 6,
                    so_trang: 849,
                    quy_a4: 885.0,
                    thoi_gian: Duration::from_millis(65_400),
                    da_dung: false,
                    ket_qua: Ok(PathBuf::from("appt_dem.txt")),
                });
            }
            app
        };

        for (ten, dang_dem, bo_loc, popup) in [
            ("1_xong", false, BoLoc::TatCa, false),
            ("2_loc_a0", false, BoLoc::Kho(0), false),
            ("3_loc_canh_bao", false, BoLoc::CanhBao, false),
            ("4_dang_dem", true, BoLoc::TatCa, false),
            ("5_popup_xong", false, BoLoc::TatCa, true),
        ] {
            let mut harness = egui_kittest::Harness::builder().with_size(egui::vec2(980.0, 600.0)).with_pixels_per_point(2.0).build_eframe(|cc| {
                cai_giao_dien(&cc.egui_ctx);
                tao_app(dang_dem, bo_loc, popup)
            });
            harness.run_steps(4);
            harness.render().unwrap().save(thu_muc_anh.join(format!("{ten}.png"))).unwrap();
        }
    }
}
