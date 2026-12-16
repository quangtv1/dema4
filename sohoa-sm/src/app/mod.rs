//! Vỏ ứng dụng: cửa sổ chính, chuyển màn giữa các chức năng, hộp dùng chung (phiên, Cấu hình, Trợ giúp).

pub(crate) mod phien;
pub(crate) mod phien_lam_viec;
pub(crate) mod trang_chu;
pub(crate) mod tro_giup;
mod dai_tieu_de;
mod menu;
#[cfg(test)]
mod tests;
mod viec_nen;
mod wgpu;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use eframe::egui::{self, Align, Layout};

use crate::chuc_nang::dem_a4::gui::{UngDung, TIEU_DE};
use dai_tieu_de::TIEU_DE_RIENG;
use wgpu::cau_hinh_wgpu;

use crate::chung::cau_hinh::CuaSoNho;
use crate::giao_dien::chu_de::{self, cai_giao_dien, ChuDe};

pub fn chay() -> eframe::Result {
    // Cỡ tạm lúc tạo cửa sổ; chưa lưu kích thước thì khung hình đầu đặt lại bằng 2/3 màn hình (xem `theo_doi_giao_dien`).
    let mut viewport = egui::ViewportBuilder::default().with_inner_size([1100.0, 780.0]).with_min_inner_size([800.0, 420.0]).with_title(Man::TrangChu.tieu_de());
    // Nhớ kích thước cửa sổ: mở lại đúng cỡ và chỗ lần trước (chỉ nhận bản ghi còn hợp lệ, xem `CuaSoNho::hop_le`)
    let cua_so_cu = Some(crate::chung::cau_hinh::doc().giao_dien).filter(|g| g.nho_cua_so).and_then(|g| g.cua_so).filter(CuaSoNho::hop_le);
    if let Some(c) = cua_so_cu {
        viewport = viewport.with_inner_size([c.rong, c.cao]).with_position([c.x, c.y]);
    }
    // macOS: chữ tiêu đề hệ thống in đậm → ẩn đi, nội dung tràn lên dưới thanh tiêu đề trong suốt, app tự vẽ dải tiêu
    // đề chữ thường (giữ 3 nút cửa sổ của hệ thống)
    if TIEU_DE_RIENG {
        viewport = viewport.with_fullsize_content_view(true).with_title_shown(false).with_titlebar_shown(false);
    }
    if let Ok(icon) = eframe::icon_data::from_png_bytes(include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../icon.png"))) {
        viewport = viewport.with_icon(Arc::new(icon));
    }
    let options = eframe::NativeOptions { viewport, centered: cua_so_cu.is_none(), wgpu_options: cau_hinh_wgpu(), ..Default::default() };
    eframe::run_native(
        TIEU_DE,
        options,
        Box::new(|cc| {
            let mut app = UngDungChinh { tieu_de_rieng: TIEU_DE_RIENG, da_dat_lai_vi_tri: cua_so_cu.is_none(), can_dat_co_theo_man: cua_so_cu.is_none(), ..Default::default() };
            // Chủ đề lấy từ cấu hình trước khi cài phông và kiểu lần đầu
            chu_de::dat(&cc.egui_ctx, ChuDe::tu_cau_hinh(&app.cfg.giao_dien));
            cai_giao_dien(&cc.egui_ctx);
            app.dem.license.mo_app();
            if app.cfg.tu_kiem_cap_nhat {
                app.kiem_ban_moi = Some(crate::app::tro_giup::hoi_ban_moi_nen());
            }
            crate::chung::nhip::bat_dau(app.dem.license.ma_may(), app.dem.license.ten_pc());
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
    ScanCanon,
}

/// Màn của chức năng bấm ở Trang chủ / menu Chức năng.
fn man_cua(cn: crate::app::trang_chu::ChonChucNang) -> Man {
    use crate::app::trang_chu::ChonChucNang;
    match cn {
        ChonChucNang::Dem => Man::Dem,
        ChonChucNang::Tach => Man::Tach,
        ChonChucNang::MucLuc => Man::MucLuc,
        ChonChucNang::BocTach => Man::BocTach,
        ChonChucNang::ChuanTen => Man::ChuanTen,
        ChonChucNang::Ky => Man::Ky,
        ChonChucNang::Aip => Man::Aip,
        ChonChucNang::XoaGhim => Man::XoaGhim,
        ChonChucNang::ScanCanon => Man::ScanCanon,
    }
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
            Man::ChuanTen => "Đổi tên (Bàn giao)",
            Man::Ky => "Ký số",
            Man::Aip => "Đóng gói SIP",
            Man::ScanCanon => "Scan Canon",
        }
    }

    /// Tiêu đề cửa sổ: Trang chủ "sohoa-sm (Sao Mai)", màn chức năng "sohoa-sm — <tên chức năng>".
    fn tieu_de(self) -> &'static str {
        match self {
            Man::TrangChu => "sohoa-sm (Sao Mai)",
            Man::Dem => "sohoa-sm — Đếm trang A4",
            Man::Tach => "sohoa-sm — Tách văn bản",
            Man::MucLuc => "sohoa-sm — Sinh mục lục",
            Man::BocTach => "sohoa-sm — Bóc tách dữ liệu",
            Man::ChuanTen => "sohoa-sm — Đổi tên (Bàn giao)",
            Man::Ky => "sohoa-sm — Ký số",
            Man::Aip => "sohoa-sm — Đóng gói SIP",
            Man::XoaGhim => "sohoa-sm — Xóa ghim",
            Man::ScanCanon => "sohoa-sm — Scan Canon",
        }
    }
}

/// Cửa sổ chính: menu Chức năng + các màn chức năng.
struct UngDungChinh {
    man: Man,
    tieu_de_da_dat: &'static str,
    dem: UngDung,
    tach: crate::chuc_nang::tach_van_ban::gui::ManTach,
    muc_luc: crate::chuc_nang::muc_luc::gui::ManMucLuc,
    boc_tach: crate::chuc_nang::boc_tach::gui::ManBocTach,
    xoa_ghim: crate::chuc_nang::xoa_ghim::gui::ManXoaGhim,
    scan_canon: crate::chuc_nang::scan_canon::gui::ManScanCanon,
    ky_so: crate::chuc_nang::ky_so::gui::ManKySo,
    dong_goi: crate::chuc_nang::dong_goi_sip::gui::ManDongGoi,
    /// Đã đặt cửa sổ chính làm cha cho hộp PIN của middleware token (Windows).
    #[cfg(windows)]
    da_dat_cua_so_cha: bool,
    trang_chu: crate::app::trang_chu::TrangChu,
    cfg: crate::chung::cau_hinh::CauHinh,
    hop_cau_hinh: Option<crate::chuc_nang::cau_hinh::gui::hop_cau_hinh::HopCauHinh>,
    /// Khoá API / bí mật Bóc tách: nạp từ cache mã hoá khi mở app, ghi lại khi Lưu Cấu hình.
    khoa_bt: std::collections::BTreeMap<String, String>,
    tro_giup: Option<crate::app::tro_giup::HopTroGiup>,
    /// Lần tự hỏi bản mới lúc mở app (chỉ bản chạy thật khởi động; `None` khi tắt ô tick hoặc đã có kết quả).
    kiem_ban_moi: Option<std::sync::mpsc::Receiver<Result<String, String>>>,
    /// Bản mới hơn vừa thấy, chờ lúc không có hộp nào mở để báo (một lần mỗi phiên).
    ban_moi_cho: Option<String>,
    /// Đóng app khi nhãn chưa lưu (lưu bằng tay): đang hỏi Lưu / Bỏ / Huỷ; `cho_dong` = đã trả lời, cho đóng.
    hoi_dong: bool,
    /// Đóng app khi đang phân tích / tách: hỏi Thoát luôn / Huỷ (thoát giữa chừng mất kết quả đang ghi dở).
    hoi_dong_chay: bool,
    /// Thư mục người dùng không ghi được → dữ liệu đang lưu ở thư mục tạm: báo 1 lần lúc mở app.
    bao_goc_tam: bool,
    /// Xuất / Nhập phiên làm việc (menu Chức năng).
    hop_phien: crate::app::phien::HopPhien,
    /// Lúc nhập, màn Tách đang mở đúng thư mục → nhập xong mở lại từ đĩa.
    mo_lai_tach_sau_nhap: bool,
    /// Làm tiếp gần đây (Trang chủ, menu Tệp tin › Gần đây).
    gan_day: crate::giao_dien::gan_day::DanhSach,
    /// "Chọn lại…" dòng gần đây đang mở hộp chọn: (dòng, kết quả).
    chon_lai: Option<(crate::giao_dien::gan_day::MucGanDay, std::sync::mpsc::Receiver<Option<PathBuf>>)>,
    cho_dong: bool,
    /// Tự vẽ dải tiêu đề (macOS, cửa sổ thật — test không bật).
    tieu_de_rieng: bool,
    /// (màn, đường dẫn) vừa ghi vào "Gần đây" lúc mở đầu vào, và lần kiểm gần nhất.
    da_ghi_khi_mo: Option<(Man, String, String)>,
    lan_kiem_ghi: std::time::Instant,
    /// Vị trí + kích thước cửa sổ ở khung hình gần nhất (không tính lúc thu nhỏ / phóng to / toàn màn hình): ghi khi đóng app.
    cua_so_cuoi: Option<CuaSoNho>,
    /// Đã kiểm vị trí cửa sổ khôi phục còn nằm trên một màn hình (làm ở khung hình đầu).
    da_dat_lai_vi_tri: bool,
    /// Chưa có kích thước cửa sổ đã lưu: khung hình đầu tiên biết cỡ màn hình thì đặt cửa sổ bằng 2/3 màn và canh giữa.
    can_dat_co_theo_man: bool,
    /// Màn sẽ chuyển tới sau khi rời Cấu hình (bấm Trang chủ / Chức năng lúc Cấu hình còn thay đổi chưa lưu).
    man_sau_cau_hinh: Option<Man>,
}

impl Default for UngDungChinh {
    fn default() -> Self {
        let cfg = crate::chung::cau_hinh::doc();
        let mut dem = UngDung::default();
        dem.quy_tac = cfg.quy_tac();
        let mut tach = crate::chuc_nang::tach_van_ban::gui::ManTach::default();
        tach.license = dem.license.clone();
        let mut muc_luc = crate::chuc_nang::muc_luc::gui::ManMucLuc::moi(&cfg.muc_luc);
        muc_luc.license = dem.license.clone();
        let mut boc_tach = crate::chuc_nang::boc_tach::gui::ManBocTach::default();
        boc_tach.license = dem.license.clone();
        let mut xoa_ghim = crate::chuc_nang::xoa_ghim::gui::ManXoaGhim::default();
        xoa_ghim.license = dem.license.clone();
        let mut ky_so = crate::chuc_nang::ky_so::gui::ManKySo::default();
        ky_so.license = dem.license.clone();
        let dem_license = dem.license.clone();
        // Mở app vào Trang chủ (chọn chức năng); tiêu đề cửa sổ ban đầu là của Đếm → khung đầu tiên đặt lại
        Self { man: Man::TrangChu, tieu_de_da_dat: "", dem, tach, muc_luc, boc_tach, xoa_ghim, ky_so, dong_goi: Default::default(), scan_canon: crate::chuc_nang::scan_canon::gui::ManScanCanon::moi_voi_license(dem_license), #[cfg(windows)] da_dat_cua_so_cha: false, trang_chu: Default::default(), cfg, hop_cau_hinh: None, khoa_bt: crate::chuc_nang::boc_tach::core::khoa_cache::doc(), tro_giup: None, kiem_ban_moi: None, ban_moi_cho: None, hoi_dong: false, hoi_dong_chay: false, bao_goc_tam: crate::chung::du_lieu_an::goc_la_tam(), hop_phien: Default::default(), mo_lai_tach_sau_nhap: false, gan_day: crate::giao_dien::gan_day::DanhSach::mac_dinh(), chon_lai: None, cho_dong: false, tieu_de_rieng: false, da_ghi_khi_mo: None, lan_kiem_ghi: std::time::Instant::now(), cua_so_cuoi: None, da_dat_lai_vi_tri: true, can_dat_co_theo_man: false, man_sau_cau_hinh: None }
    }
}

impl UngDungChinh {
    /// Nhận kết quả lần tự kiểm lúc mở app; có bản mới hơn thì mở hộp cập nhật khi không có hộp nào khác và không có
    /// việc gì đang chạy. Lỗi mạng hoặc đang dùng bản mới nhất thì im lặng.
    fn bao_ban_moi(&mut self) {
        if let Some(nhan) = &self.kiem_ban_moi {
            match nhan.try_recv() {
                Ok(kq) => {
                    self.kiem_ban_moi = None;
                    self.ban_moi_cho = kq.ok().filter(|tag| crate::app::tro_giup::so_phien_ban(tag, crate::app::tro_giup::PHIEN_BAN) == std::cmp::Ordering::Greater);
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.kiem_ban_moi = None,
            }
        }
        if self.ban_moi_cho.is_some() && self.tro_giup.is_none() && self.hop_cau_hinh.is_none() && !self.hop_phien.dang_mo() && !self.dang_chay() {
            self.tro_giup = self.ban_moi_cho.take().map(crate::app::tro_giup::HopTroGiup::co_ban_moi);
        }
    }

    fn tab_huong_dan(&self) -> crate::app::tro_giup::TabHuongDan {
        match self.man {
            Man::Tach => crate::app::tro_giup::TabHuongDan::Tach,
            Man::MucLuc => crate::app::tro_giup::TabHuongDan::MucLuc,
            Man::BocTach => crate::app::tro_giup::TabHuongDan::BocTach,
            Man::XoaGhim => crate::app::tro_giup::TabHuongDan::XoaGhim,
            Man::ScanCanon => crate::app::tro_giup::TabHuongDan::ScanCanon,
            Man::Ky => crate::app::tro_giup::TabHuongDan::KySo,
            Man::Aip => crate::app::tro_giup::TabHuongDan::DongGoi,
            _ => crate::app::tro_giup::TabHuongDan::Dem,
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
        use crate::app::phien::HanhDong;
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
                self.boc_tach.ds_loai = crate::chuc_nang::boc_tach::core::loai_tai_lieu::doc(&crate::chuc_nang::boc_tach::core::loai_tai_lieu::file_mac_dinh());
                let an = crate::chung::du_lieu_an::thu_muc_an;
                if !self.boc_tach.thu_muc.trim().is_empty() && an(Path::new(self.boc_tach.thu_muc.trim())) == an(&goc) {
                    self.boc_tach.nap_ket_qua();
                }
                // Màn Xóa ghim đang mở đúng thư mục vừa nhập → nạp lại vùng chung / riêng từ kho
                if let Some(tm) = self.xoa_ghim.thu_muc.clone().filter(|tm| crate::chung::duong_dan::nam_trong(tm, &goc) && crate::chung::duong_dan::nam_trong(&goc, tm)) {
                    self.xoa_ghim.mo_thu_muc(tm);
                }
            }
            None => {}
        }
    }

    /// Báo dữ liệu đang lưu ở thư mục tạm (thư mục người dùng không ghi được, vd máy bị chặn quyền ghi).
    fn hop_goc_tam(&mut self, ctx: &egui::Context) {
        if !self.bao_goc_tam {
            return;
        }
        use crate::giao_dien::khung_hop as kh;
        let mut dong = false;
        let goc = crate::chung::du_lieu_an::goc_du_lieu().display().to_string();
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

    /// Áp Cấu hình mới cho cả 2 màn (`ghi` = ghi `.sohoa-sm.cfg`).
    fn ap_cau_hinh(&mut self, moi: crate::chung::cau_hinh::CauHinh, ghi: bool) {
        self.tach.ap_cau_hinh(&self.cfg, &moi);
        self.dem.quy_tac = moi.quy_tac();
        self.xoa_ghim.quy_tac = moi.quy_tac();
        self.cfg = moi;
        if ghi {
            let _ = crate::chung::cau_hinh::ghi(&self.cfg);
        }
    }

    /// Đổi màn từ thanh menu (Trang chủ / Chức năng). Đang mở Cấu hình: rời Cấu hình trước — còn thay đổi chưa lưu
    /// thì hỏi lưu, trả lời xong (Lưu / Không lưu) mới chuyển; chọn Ở lại thì thôi.
    pub(super) fn di_toi(&mut self, man: Man) {
        if let Some(hop) = &mut self.hop_cau_hinh {
            if !hop.xin_roi() {
                self.man_sau_cau_hinh = Some(man);
                return;
            }
            self.sau_cau_hinh(crate::chuc_nang::cau_hinh::gui::khung::KetQuaTrang::Dong);
        }
        self.chuyen_man(man);
    }

    /// Đổi mẫu giao diện Hiện đại (Red Hat) ⇄ Cổ điển: phông về mặc định của mẫu mới, ghi cấu hình ngay.
    pub(super) fn doi_mau_giao_dien(&mut self) {
        use crate::giao_dien::chu_de::MauGiaoDien;
        let gd = &mut self.cfg.giao_dien;
        gd.mau = if gd.mau == MauGiaoDien::CoDien { MauGiaoDien::RedHat } else { MauGiaoDien::CoDien };
        gd.phong.clear();
        let _ = crate::chung::cau_hinh::ghi(&self.cfg);
    }

    /// Đổi màn. Sang Sinh mục lục từ màn khác: mở như lần đầu (không giữ file / mẫu cũ).
    fn chuyen_man(&mut self, man: Man) {
        if self.man == Man::XoaGhim && man != Man::XoaGhim {
            self.xoa_ghim.ghi_ngay();
        }
        if man != self.man {
            self.trang_chu.thoat_sua();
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
        self.da_ghi_khi_mo = None;
    }

    /// Rời màn (đổi chức năng, về Trang chủ, đóng app): ghi thư mục / file đang làm + tình trạng vào Làm tiếp gần đây.
    fn ghi_gan_day(&mut self) {
        let m = match self.man {
            Man::Dem => self.dem.muc_gan_day(),
            Man::Tach => self.tach.muc_gan_day(),
            Man::MucLuc => self.muc_luc.muc_gan_day(),
            Man::BocTach => self.boc_tach.muc_gan_day(),
            Man::XoaGhim => self.xoa_ghim.muc_gan_day(),
            Man::ScanCanon => self.scan_canon.muc_gan_day(),
            Man::Ky => self.ky_so.muc_gan_day(),
            Man::Aip => self.dong_goi.muc_gan_day(),
            _ => None,
        };
        if let Some(m) = m {
            self.gan_day.them(m);
        }
    }

    /// Mở đầu vào (thư mục / file) ở màn đang làm → ghi ngay vào "Gần đây", không đợi tới lúc rời màn. Kiểm ≤ 1 lần / giây;
    /// chỉ ghi khi đường dẫn (hoặc loại tài liệu, file Excel / Google Sheet đã ghi) đổi (rời màn vẫn ghi lại tình trạng cuối như cũ).
    fn ghi_khi_mo(&mut self) {
        if self.lan_kiem_ghi.elapsed() < std::time::Duration::from_secs(1) {
            return;
        }
        self.lan_kiem_ghi = std::time::Instant::now();
        let m = match self.man {
            Man::Dem => self.dem.muc_gan_day(),
            Man::Tach => self.tach.muc_gan_day(),
            Man::MucLuc => self.muc_luc.muc_gan_day(),
            Man::BocTach => self.boc_tach.muc_gan_day(),
            Man::XoaGhim => self.xoa_ghim.muc_gan_day(),
            Man::ScanCanon => self.scan_canon.muc_gan_day(),
            Man::Ky => self.ky_so.muc_gan_day(),
            Man::Aip => self.dong_goi.muc_gan_day(),
            _ => None,
        };
        let Some(m) = m else {
            self.da_ghi_khi_mo = None;
            return;
        };
        // Kèm loại tài liệu (Bóc tách): đổi loại sau khi mở cũng ghi lại, để mở lại từ "Gần đây" đúng loại đã dùng
        let khoa = (self.man, m.duong_dan.clone(), format!("{:?}|{:?}|{:?}|{:?}", m.loai, m.excel, m.link_sheet, m.profile));
        if self.da_ghi_khi_mo.as_ref() != Some(&khoa) {
            self.da_ghi_khi_mo = Some(khoa);
            self.gan_day.them(m);
        }
    }

    /// Bấm dòng gần đây thứ `i`: mở đúng chức năng với đúng thư mục / file (Bóc tách: + loại tài liệu, tab Kết quả;
    /// Mục lục: + sheet, dòng tiêu đề, mẫu), đưa dòng lên đầu. Thư mục / file không còn → không làm gì.
    fn mo_gan_day(&mut self, i: usize, ctx: &egui::Context) {
        use crate::giao_dien::gan_day::ChucNang;
        let Some(mut m) = self.gan_day.ds.get(i).cloned().filter(|_| !self.gan_day.mat(i)) else { return };
        let man = match m.cn {
            ChucNang::Dem => Man::Dem,
            ChucNang::Tach => Man::Tach,
            ChucNang::MucLuc => Man::MucLuc,
            ChucNang::BocTach => Man::BocTach,
            ChucNang::XoaGhim => Man::XoaGhim,
            ChucNang::ScanCanon => Man::ScanCanon,
            ChucNang::KySo => Man::Ky,
            ChucNang::DongGoi => Man::Aip,
        };
        if self.man == man {
            // Mở từ menu Gần đây ngay trong màn đó: ghi dòng của việc đang làm rồi đặt lại màn như khi chuyển màn
            self.ghi_gan_day();
            // Dòng vừa ghi có thể chính là dòng đang mở lại: lấy bản mới (vd loại tài liệu vừa đổi)
            if let Some(moi) = self.gan_day.ds.iter().find(|x| x.trung(&m)) {
                m = moi.clone();
            }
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
            ChucNang::BocTach => self.boc_tach.mo_tu_gan_day(&m, &self.cfg.boc_tach, ctx),
            ChucNang::MucLuc => self.muc_luc.mo_tu_gan_day(&m.duong_dan, m.sheet.clone(), m.dong_tieu_de, m.mau.as_deref(), ctx),
            ChucNang::XoaGhim => {
                self.xoa_ghim.mo_tu_gan_day(&m.duong_dan);
            }
            // Dòng gần đây của Scan Canon là thư mục đích các PDF đã lưu: mở thư mục đó trong trình quản lý file
            ChucNang::ScanCanon => {
                if !cfg!(test) {
                    crate::giao_dien::chon_thu_muc::mo_bang_he_dieu_hanh(std::path::Path::new(&m.duong_dan));
                }
            }
            ChucNang::KySo => self.ky_so.mo_tu_gan_day(&m.duong_dan),
            ChucNang::DongGoi => self.dong_goi.mo_tu_gan_day(&m.duong_dan),
        }
        m.luc = crate::giao_dien::gan_day::bay_gio_ms();
        self.gan_day.them(m);
    }

    /// Việc bấm trên Trang chủ.
    /// Kéo thả file / thư mục vào cửa sổ khi màn đang mở chưa có đầu vào = chọn đầu vào đó (như bấm nút chọn):
    /// Đếm, Tách, Bóc tách nhận thư mục; Mục lục nhận file biên mục (Excel / CSV); Ký số nhận thư mục hoặc PDF. Xóa ghim tự xử lý.
    fn tha_vao(&mut self, ctx: &egui::Context) {
        let Some(p) = ctx.input(|i| i.raw.dropped_files.first().map(|f| f.path().to_path_buf())) else { return };
        match self.man {
            Man::Dem if self.dem.chua_mo() => {
                self.dem.mo_duong_dan(p, ctx);
            }
            // Như nút Chọn: điền thư mục, cột trái quét tên PDF; Phân tích do người bấm
            Man::Tach if self.tach.thu_muc.trim().is_empty() => {
                self.tach.mo_duong_dan(p);
            }
            Man::BocTach if self.boc_tach.thu_muc.trim().is_empty() => {
                self.boc_tach.mo_duong_dan(p, ctx);
            }
            Man::MucLuc if self.muc_luc.file.trim().is_empty() => {
                self.muc_luc.mo_duong_dan(p, ctx);
            }
            Man::Ky if !self.ky_so.co_hop() => {
                self.ky_so.mo_duong_dan(p);
            }
            _ => {}
        }
    }

    fn chon_trang_chu(&mut self, chon: crate::app::trang_chu::ChonTrangChu, ctx: &egui::Context) {
        use crate::app::trang_chu::ChonTrangChu;
        match chon {
            ChonTrangChu::ChucNang(cn) => self.chuyen_man(man_cua(cn)),
            ChonTrangChu::DoiThuTu(v) => {
                self.cfg.tc_thu_tu = v;
                let _ = crate::chung::cau_hinh::ghi(&self.cfg);
            }
            ChonTrangChu::MacDinh => {
                self.cfg.tc_thu_tu = Vec::new();
                self.cfg.tc_so_cot = crate::chung::cau_hinh::TC_SO_COT.1;
                let _ = crate::chung::cau_hinh::ghi(&self.cfg);
            }
            ChonTrangChu::DoiSoCot(n) => {
                self.cfg.tc_so_cot = n;
                let _ = crate::chung::cau_hinh::ghi(&self.cfg);
            }
            ChonTrangChu::GanDay(i) => self.mo_gan_day(i, ctx),
            ChonTrangChu::XoaGanDay(i) => self.gan_day.xoa(i),
            ChonTrangChu::XoaHet => self.gan_day.xoa_het(),
            ChonTrangChu::ChonLai(i) => {
                if self.chon_lai.is_none() {
                    if let Some(m) = self.gan_day.ds.get(i) {
                        let nhan = if m.cn == crate::giao_dien::gan_day::ChucNang::MucLuc {
                            crate::chuc_nang::muc_luc::gui::chon_file_nen("", ctx, "Chọn lại file biên mục", &["xlsx", "xlsb", "xls", "xlsm", "csv"])
                        } else {
                            crate::giao_dien::chon_thu_muc::chon_thu_muc_nen("", ctx)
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
}

impl eframe::App for UngDungChinh {
    fn on_exit(&mut self) {
        if self.cfg.giao_dien.nho_cua_so && self.cua_so_cuoi.is_some() && self.cfg.giao_dien.cua_so != self.cua_so_cuoi {
            self.cfg.giao_dien.cua_so = self.cua_so_cuoi;
            let _ = crate::chung::cau_hinh::ghi(&self.cfg);
        }
        crate::chung::nhip::bao_tat();
        crate::chung::nhat_ky_sap::ket_thuc_phien();
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        #[cfg(windows)]
        {
            if !self.da_dat_cua_so_cha {
                self.da_dat_cua_so_cha = crate::chuc_nang::ky_so::gui::dat_cua_so_cha(frame);
            }
        }
        #[cfg(not(windows))]
        let _ = frame;
        self.theo_doi_giao_dien(&ctx);
        let tieu_de = if self.hop_cau_hinh.is_some() { "Cấu hình — sohoa-sm (Sao Mai)" } else { self.man.tieu_de() };
        if self.tieu_de_da_dat != tieu_de {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(tieu_de.into()));
            self.tieu_de_da_dat = tieu_de;
        }
        self.nhan_gan_day(&ctx);
        if ctx.input(|i| i.viewport().close_requested()) {
            if self.cho_dong {
                self.ghi_gan_day();
                self.tach.ghi_cache();
                self.boc_tach.chot_sheet(Some(std::time::Duration::from_secs(10)));
            } else if self.co_viec_do_dang() {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.hoi_dong_chay = true;
            } else if self.tach.chua_luu() {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.hoi_dong = true;
            } else {
                self.ghi_gan_day();
                self.tach.ghi_cache();
                self.boc_tach.chot_sheet(Some(std::time::Duration::from_secs(10)));
            }
        }
        self.hop_hoi_dong(&ctx);
        self.hop_goc_tam(&ctx);
        self.hop_phien(&ctx);
        self.hop_hoi_dong_chay(&ctx);
        if self.tro_giup.is_none() && self.hop_cau_hinh.is_none() && ctx.input(|i| i.key_pressed(egui::Key::F1)) {
            self.tro_giup = Some(crate::app::tro_giup::HopTroGiup::HuongDan(self.tab_huong_dan()));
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
        if self.hop_cau_hinh.is_none() && self.tro_giup.is_none() && !self.hop_phien.dang_mo() && !self.dang_chay() {
            self.tha_vao(&ctx);
        }
        crate::giao_dien::lich_su_mo::dat_du_lieu(&ctx, &self.gan_day.ds, &self.gan_day.mat);
        crate::giao_dien::chan_trang::dat_thong_tin(&ctx, crate::giao_dien::chan_trang::ThongTinMay { ten_pc: self.dem.license.ten_pc().into(), mac: self.dem.license.mac().into(), ip: self.trang_chu.ip().into() });
        match self.man {
            Man::TrangChu => {
                if let Some(c) = {
                    let n = self.gan_day.ds.len().min(crate::giao_dien::gan_day::TOI_DA_TOM);
                    self.trang_chu.ve(ui, &self.dem.license, &self.gan_day.ds[..n], &self.gan_day.mat[..self.gan_day.mat.len().min(n)], &self.cfg.tc_thu_tu, self.cfg.tc_so_cot)
                } {
                    self.chon_trang_chu(c, &ctx);
                }
            }
            Man::Dem => self.dem.ve(ui),
            Man::ScanCanon => {
                if self.scan_canon.ve(ui, &mut self.cfg.scan_canon, &mut self.cfg.boc_tach.kho) {
                    self.cfg.scan_canon.ho_so_chon = self.scan_canon.chon_ho_so();
                    let _ = crate::chung::cau_hinh::ghi(&self.cfg);
                }
                if let Some((thu_muc, files)) = self.scan_canon.mo_boc_tach.take() {
                    if self.boc_tach.dang_chay() {
                        self.scan_canon.bao("Bóc tách đang chạy, mở sau.");
                    } else {
                        self.chuyen_man(Man::BocTach);
                        self.boc_tach.nhan_tu_scan(&thu_muc, files, &ctx);
                    }
                }
                if std::mem::take(&mut self.scan_canon.mo_cau_hinh) {
                    self.mo_cau_hinh(&ctx, crate::chuc_nang::cau_hinh::gui::hop_cau_hinh::HopCauHinh::moi(&self.cfg, crate::chuc_nang::cau_hinh::gui::hop_cau_hinh::TabCauHinh::ScanCanon));
                }
            }
            Man::XoaGhim => {
                if self.xoa_ghim.ve(ui, &mut self.cfg.xoa_ghim) {
                    let _ = crate::chung::cau_hinh::ghi(&self.cfg);
                }
                if std::mem::take(&mut self.xoa_ghim.mo_cau_hinh) {
                    self.mo_cau_hinh(&ctx, crate::chuc_nang::cau_hinh::gui::hop_cau_hinh::HopCauHinh::moi(&self.cfg, crate::chuc_nang::cau_hinh::gui::hop_cau_hinh::TabCauHinh::XoaGhim));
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
                self.tach.ve(ui, &mut self.cfg);
                if std::mem::take(&mut self.tach.cfg_doi) {
                    let _ = crate::chung::cau_hinh::ghi(&self.cfg);
                }
            }
            Man::MucLuc => {
                let cfg_ml = self.cfg.muc_luc.clone();
                self.muc_luc.ve(ui, &cfg_ml);
                if std::mem::take(&mut self.muc_luc.cfg_doi) {
                    self.muc_luc.ghi_vao(&mut self.cfg.muc_luc);
                    let _ = crate::chung::cau_hinh::ghi(&self.cfg);
                }
            }
            Man::BocTach => {
                let khoa = self.khoa_bt.clone();
                if self.boc_tach.ve(ui, &mut self.cfg.boc_tach, &khoa) {
                    let _ = crate::chung::cau_hinh::ghi(&self.cfg);
                }
                if std::mem::take(&mut self.boc_tach.mo_cau_hinh) {
                    self.mo_cau_hinh(&ctx, crate::chuc_nang::cau_hinh::gui::hop_cau_hinh::HopCauHinh::moi(&self.cfg, crate::chuc_nang::cau_hinh::gui::hop_cau_hinh::TabCauHinh::BocTach));
                }
            }
            Man::Ky => {
                use crate::chuc_nang::cau_hinh::gui::hop_cau_hinh::{HopCauHinh, TabCauHinh};
                if self.ky_so.ve(ui, &mut self.cfg.ky_so) {
                    let _ = crate::chung::cau_hinh::ghi(&self.cfg);
                }
                if std::mem::take(&mut self.ky_so.mo_cau_hinh) {
                    self.mo_cau_hinh(&ctx, HopCauHinh::moi(&self.cfg, TabCauHinh::KySo));
                }
                if std::mem::take(&mut self.ky_so.mo_huong_dan) {
                    self.tro_giup = Some(crate::app::tro_giup::HopTroGiup::HuongDan(crate::app::tro_giup::TabHuongDan::KySo));
                }
            }
            Man::Aip => {
                self.dong_goi.ve(ui);
                if std::mem::take(&mut self.dong_goi.mo_huong_dan) {
                    self.tro_giup = Some(crate::app::tro_giup::HopTroGiup::HuongDan(crate::app::tro_giup::TabHuongDan::DongGoi));
                }
            }
            // Chức năng đang phát triển: màn đầu ở trạng thái đang phát triển (Đầu vào tắt, ô ghi chú)
            Man::ChuanTen => {
                crate::giao_dien::man_dau::ve(ui, &crate::giao_dien::man_dau::DOI_TEN);
            }
        }
        }
        match crate::giao_dien::lich_su_mo::lay_viec(&ctx) {
            Some(crate::giao_dien::lich_su_mo::Viec::Mo(i)) => self.mo_gan_day(i, &ctx),
            Some(crate::giao_dien::lich_su_mo::Viec::Xoa(i)) => self.gan_day.xoa(i),
            None => {}
        }
        self.ghi_khi_mo();
        match crate::giao_dien::chan_trang::lay_viec(&ctx) {
            Some(crate::giao_dien::chan_trang::ViecChung::VeTrangChu) => {
                if !self.dang_chay() {
                    self.chuyen_man(Man::TrangChu);
                }
            }
            Some(crate::giao_dien::chan_trang::ViecChung::HuongDan) => self.tro_giup = Some(crate::app::tro_giup::HopTroGiup::HuongDan(self.tab_huong_dan())),
            Some(crate::giao_dien::chan_trang::ViecChung::CauHinh) => {
                use crate::chuc_nang::cau_hinh::gui::hop_cau_hinh::{HopCauHinh, TabCauHinh};
                if self.hop_cau_hinh.is_none() && !self.dang_chay() {
                    self.mo_cau_hinh(&ctx, HopCauHinh::moi(&self.cfg, TabCauHinh::Dem));
                }
            }
            Some(crate::giao_dien::chan_trang::ViecChung::MoChucNang(cn)) => self.chon_trang_chu(crate::app::trang_chu::ChonTrangChu::ChucNang(cn), &ctx),
            None => {}
        }
        self.bao_ban_moi();
        if self.tro_giup.as_mut().is_some_and(|h| h.ve(&ctx)) {
            self.tro_giup = None;
        }
        // Ô tick ở hộp cập nhật đổi thì lưu ngay vào cấu hình
        if let Some(tu_kiem) = self.tro_giup.as_ref().and_then(|h| h.tu_kiem()).filter(|t| *t != self.cfg.tu_kiem_cap_nhat) {
            self.cfg.tu_kiem_cap_nhat = tu_kiem;
            let _ = crate::chung::cau_hinh::ghi(&self.cfg);
        }
        if let Some(kq) = kq_ch {
            self.sau_cau_hinh(kq);
        }
    }
}

impl UngDungChinh {
    /// Mỗi khung hình: đồng bộ thu phóng nếu người dùng bấm Ctrl +/−, đặt chủ đề từ cấu hình (phần đổi mới được áp), và
    /// nhớ vị trí + kích thước cửa sổ để ghi khi đóng.
    fn theo_doi_giao_dien(&mut self, ctx: &egui::Context) {
        if let Some(phan_tram) = chu_de::thu_phong_do_nguoi_dung(ctx) {
            self.cfg.giao_dien.thu_phong = phan_tram;
            if let Some(hop) = &mut self.hop_cau_hinh {
                hop.ap_giao_dien(self.cfg.giao_dien.clone());
            }
            let _ = crate::chung::cau_hinh::ghi(&self.cfg);
        }
        chu_de::dat(ctx, ChuDe::tu_cau_hinh(&self.cfg.giao_dien));
        let (trong, ngoai, che_do_khac, man_hinh) = ctx.input(|i| {
            let v = i.viewport();
            (v.inner_rect, v.outer_rect, v.maximized == Some(true) || v.minimized == Some(true) || v.fullscreen == Some(true), v.monitor_size)
        });
        // Lần đầu mở (chưa lưu kích thước): rộng và cao bằng 2/3 màn hình đang mở, canh giữa màn
        if self.can_dat_co_theo_man {
            if let Some(man) = man_hinh.filter(|m| m.x > 0.0 && m.y > 0.0) {
                self.can_dat_co_theo_man = false;
                let co = egui::vec2((man.x * 2.0 / 3.0).max(800.0).min(man.x), (man.y * 2.0 / 3.0).max(420.0).min(man.y));
                ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(co));
                ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(((man - co) / 2.0).max(egui::Vec2::ZERO).to_pos2()));
            }
        }
        // Cửa sổ khôi phục ở chỗ không còn màn hình nào (đã tháo màn phụ): đưa về góc trên trái màn hình chính
        if !std::mem::replace(&mut self.da_dat_lai_vi_tri, true) && man_hinh.is_none() {
            ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(egui::pos2(40.0, 40.0)));
        }
        if let (Some(trong), Some(ngoai), false) = (trong, ngoai, che_do_khac) {
            // Điểm của egui đã chia cho thu phóng; kích thước / vị trí của cửa sổ tính theo điểm logic của hệ điều hành
            let z = ctx.zoom_factor();
            self.cua_so_cuoi = Some(CuaSoNho { x: ngoai.min.x * z, y: ngoai.min.y * z, rong: trong.width() * z, cao: trong.height() * z }).filter(CuaSoNho::hop_le);
        }
    }

    /// Xử lý sau 1 khung hình của trang Cấu hình: việc Dữ liệu ứng dụng, đổi dạng hiển thị, Lưu, rời trang.
    fn sau_cau_hinh(&mut self, kq: crate::chuc_nang::cau_hinh::gui::khung::KetQuaTrang) {
        use crate::chuc_nang::cau_hinh::gui::khung::KetQuaTrang;
        let Some(hop) = &mut self.hop_cau_hinh else { return };
        // Đang chờ rời Cấu hình để sang màn khác mà người dùng chọn Ở lại: bỏ màn chờ
        if matches!(kq, KetQuaTrang::Mo) && !hop.dang_hoi_roi() {
            self.man_sau_cau_hinh = None;
        }
        let Some(hop) = &mut self.hop_cau_hinh else { return };
        if std::mem::take(&mut hop.don_cu) {
            // Dọn ở luồng nền (kho lớn: vài giây) — không đứng giao diện
            std::thread::spawn(|| {
                let mot_nam = 365 * 86_400_000;
                let truoc = crate::chung::moc_sua::bay_gio_ms().saturating_sub(mot_nam);
                // Tập PDF còn dùng lấy từ kho Tách **trước** khi dọn nó; mỗi lần chỉ giữ 1 khoá kho
                let con_song = crate::chung::kho::kho().id_con_song(truoc);
                let _ = crate::chuc_nang::xoa_ghim::core::kho::don(&mut crate::chuc_nang::xoa_ghim::core::kho::kho(), &con_song, truoc);
                let _ = crate::chung::kho::kho().don(truoc);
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
            let _ = crate::chung::cau_hinh::ghi(&self.cfg);
        }
        // Giao diện: áp vào cấu hình đang dùng và ghi ngay
        if std::mem::take(&mut hop.doi_gd) {
            self.cfg.giao_dien = hop.nhap.giao_dien.clone();
            let _ = crate::chung::cau_hinh::ghi(&self.cfg);
        }
        // Kho đám mây: khoá đã nằm ở kho khoá nên danh sách kho cũng lưu ngay, không phụ thuộc nút Lưu
        if std::mem::take(&mut hop.doi_kho) {
            self.cfg.boc_tach.kho = hop.nhap.boc_tach.kho.clone();
            let _ = crate::chung::cau_hinh::ghi(&self.cfg);
        }
        let (moi, dong) = match kq {
            KetQuaTrang::Mo => return,
            KetQuaTrang::Dong => (None, true),
            KetQuaTrang::Luu(c) => (Some(c), false),
            KetQuaTrang::LuuDong(c) => (Some(c), true),
        };
        if let Some(mut moi) = moi {
            (moi.ch_cua_so_nho, moi.ch_thu_ds) = (hop.cua_so_nho, hop.thu_ds);
            moi.giao_dien = self.cfg.giao_dien.clone();
            // Thứ tự ô Trang chủ sửa ngoài hộp Cấu hình: giữ bản đang có, không ghi đè bằng bản cũ trong hộp
            moi.tc_thu_tu = self.cfg.tc_thu_tu.clone();
            moi.tc_so_cot = self.cfg.tc_so_cot;
            // Cấu hình Ký số: chỉ lấy phần trang Cấu hình sửa; nhớ PIN, mẫu, ảnh… do màn Ký số tự ghi nên giữ bản đang có
            let mut ky_so = self.cfg.ky_so.clone();
            ky_so.ap_phan_cau_hinh(&moi.ky_so);
            moi.ky_so = ky_so;
            if let Some(c) = hop.xg.thu_muc.clone() {
                self.xoa_ghim.ap_cau_hinh_thu_muc(c);
            }
            self.khoa_bt = hop.khoa.clone();
            self.khoa_bt.retain(|_, v| !v.trim().is_empty());
            // Khoá ghi ra đĩa (mã hoá theo máy), giữ tới khi Xoá ở Cấu hình
            let _ = crate::chuc_nang::boc_tach::core::khoa_cache::ghi(&self.khoa_bt);
            self.ap_cau_hinh(moi, true);
            if let Some(hop) = &mut self.hop_cau_hinh {
                hop.da_luu(&self.cfg);
            }
        }
        if dong {
            if let Some(m) = self.hop_cau_hinh.take().and_then(|mut h| h.xg.mo_hinh.take()) {
                self.xoa_ghim.mo_hinh = Some(m);
            }
            if let Some(man) = self.man_sau_cau_hinh.take() {
                self.chuyen_man(man);
            }
        }
    }
}
