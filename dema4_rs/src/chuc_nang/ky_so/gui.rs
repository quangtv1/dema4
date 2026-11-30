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
#[cfg(test)]
pub(crate) mod tests;
pub(crate) mod vi_tri;

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui;

use crate::chung::license::KiemTra;
use crate::chuc_nang::ky_so::core::cau_hinh::{CauHinhKySo, OutputMode};
use crate::chuc_nang::ky_so::core::lo::duong_ra::{thu_muc_ra_tren_cung, TuyChonRa, XuLyTrung};
use crate::chuc_nang::ky_so::core::lo::liet_ke::{liet_ke_pdf, FileNguon};
use crate::chuc_nang::ky_so::core::nguon_khoa::{NguonKhoa};
use crate::chuc_nang::ky_so::core::pin::{kho_pin, KhoPin};
use crate::giao_dien::gan_day::{ChucNang, MucGanDay, TinhTrang};
use crate::giao_dien::man_dau::{self, BamManDau, KhoiPhu};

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

/// Lọc trạng thái của danh sách.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LocTrangThai {
    TatCa,
    Mot(Loai),
}

impl LocTrangThai {
    pub(crate) const DS: [LocTrangThai; 5] = [LocTrangThai::TatCa, LocTrangThai::Mot(Loai::Chua), LocTrangThai::Mot(Loai::Xong), LocTrangThai::Mot(Loai::Loi), LocTrangThai::Mot(Loai::DaCoChuKy)];

    pub(crate) fn ten(self) -> &'static str {
        match self {
            LocTrangThai::TatCa => "Tất cả",
            LocTrangThai::Mot(Loai::Chua) => "Chưa ký",
            LocTrangThai::Mot(Loai::Xong) => "Đã ký",
            LocTrangThai::Mot(Loai::Loi) => "Lỗi",
            LocTrangThai::Mot(Loai::DaCoChuKy) => "Đã có chữ ký",
        }
    }
}

/// Một dòng của danh sách file.
pub(crate) struct MucFile {
    pub f: FileNguon,
    pub chon: bool,
    pub tt: TrangThaiFile,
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
    nhan_ds: Option<Receiver<Result<Vec<FileNguon>, String>>>,
    loi_mo: Option<String>,
    pub(crate) tab: Tab,
    loc_ten: String,
    loc_tt: LocTrangThai,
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
    /// Màn Cấu hình › Ký số được yêu cầu mở (nút "Đổi…").
    pub mo_cau_hinh: bool,
    /// Hướng dẫn Ký số được yêu cầu mở (nút "Cách cài driver token").
    pub mo_huong_dan: bool,
    cfg_doi: bool,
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
            loi_mo: None,
            tab: Tab::Ky,
            loc_ten: String::new(),
            loc_tt: LocTrangThai::TatCa,
            chung_thu: Default::default(),
            chay: Default::default(),
            vt: Default::default(),
            kt: Default::default(),
            font_da_kiem: None,
            che_do_ra: OutputMode::Folder,
            mo_cau_hinh: false,
            mo_huong_dan: false,
            cfg_doi: false,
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

    /// Có hộp thoại đang mở (không nhận kéo thả).
    pub fn co_hop(&self) -> bool {
        self.chay.co_hop()
    }

    /// Chỉ kiểm tra chữ ký được: hệ điều hành không phải Windows và không thấy chứng thư nào trên token.
    pub(crate) fn chi_kiem_tra(&self) -> bool {
        !cfg!(windows) && self.chung_thu.quet.as_ref().is_some_and(|q| q.certificates.is_empty())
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
        let (tx, rx) = std::sync::mpsc::channel();
        let nguon = p.clone();
        std::thread::spawn(move || {
            let _ = tx.send(liet_ke_pdf(std::slice::from_ref(&nguon)).map_err(|e| e.message));
        });
        self.nhan_ds = Some(rx);
        (self.goc, self.mot_file) = if la_pdf { (None, Some(p)) } else { (Some(std::path::absolute(&p).unwrap_or(p)), None) };
        self.ds.clear();
        self.loi_mo = None;
        self.loc_ten.clear();
        self.loc_tt = LocTrangThai::TatCa;
        self.chay.dat_lai();
        self.vt.dat_lai();
        self.kt.dat_lai();
        // Chỉ kiểm tra chữ ký được thì vào thẳng tab Kiểm tra
        self.tab = if self.chi_kiem_tra() { Tab::KiemTra } else { Tab::Ky };
        true
    }

    /// Mở lại dòng "Gần đây": file PDF hoặc thư mục.
    pub fn mo_tu_gan_day(&mut self, duong_dan: &str) {
        let p = PathBuf::from(duong_dan.trim());
        if self.mot_file.as_ref().or(self.goc.as_ref()) == Some(&p) && self.dang_mo() {
            return;
        }
        self.mo_duong_dan(p);
    }

    /// Đóng thư mục: về màn đầu.
    pub fn dong(&mut self) {
        if self.dang_chay() {
            return;
        }
        (self.goc, self.mot_file) = (None, None);
        self.ds.clear();
        self.nhan_ds = None;
        self.loi_mo = None;
        self.chay.dat_lai();
        self.vt.dat_lai();
        self.kt.dat_lai();
    }

    fn nhan_danh_sach(&mut self) {
        let Some(rx) = &self.nhan_ds else { return };
        match rx.try_recv() {
            Ok(Ok(ds)) => {
                self.ds = ds
                    .into_iter()
                    .map(|f| {
                        let hong = f.khong_doc_duoc;
                        MucFile { chon: !hong, tt: if hong { TrangThaiFile::Loi("Không đọc được như một file PDF.".into()) } else { TrangThaiFile::Chua }, f }
                    })
                    .collect();
                self.nhan_ds = None;
                self.chay.xem = self.ds.iter().position(|m| !m.f.khong_doc_duoc);
            }
            Ok(Err(e)) => {
                self.loi_mo = Some(e);
                self.nhan_ds = None;
            }
            Err(TryRecvError::Disconnected) => self.nhan_ds = None,
            Err(TryRecvError::Empty) => {}
        }
    }

    /// Số file (đã tick, chưa ký xong) sẽ ký.
    pub(crate) fn so_se_ky(&self) -> usize {
        self.ds.iter().filter(|m| m.chon && m.tt != TrangThaiFile::Xong && !m.f.khong_doc_duoc).count()
    }

    pub(crate) fn dem(&self, loai: Loai) -> usize {
        self.ds.iter().filter(|m| m.loai() == loai).count()
    }

    /// Chỉ số các dòng đang hiện theo lọc tên + trạng thái.
    pub(crate) fn dong_hien(&self) -> Vec<usize> {
        let loc = crate::chung::duong_dan::nfc(&self.loc_ten.trim().to_lowercase());
        (0..self.ds.len())
            .filter(|&i| loc.is_empty() || crate::chung::duong_dan::nfc(&self.ds[i].f.ten.to_lowercase()).contains(&loc))
            .filter(|&i| match self.loc_tt {
                LocTrangThai::TatCa => true,
                LocTrangThai::Mot(l) => self.ds[i].loai() == l,
            })
            .collect()
    }

    /// Tuỳ chọn ra theo cấu hình và thư mục đã mở.
    pub(crate) fn tuy_chon_ra(&self, che_do: OutputMode, trung: XuLyTrung) -> TuyChonRa {
        let mut goc: Vec<PathBuf> = Vec::new();
        for g in self.ds.iter().filter_map(|m| m.f.goc.clone()) {
            if !goc.contains(&g) {
                goc.push(g);
            }
        }
        TuyChonRa { che_do, trung, thu_muc_goc: goc }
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
        let tong = self.ds.len() as u32;
        let (xong, loi) = (self.dem(Loai::Xong) as u32, self.dem(Loai::Loi) as u32);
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
        self.che_do_ra = cfg.ra;
        let nguon = self.nguon_hien_tai(cfg);
        self.nhan_danh_sach();
        self.nhan_chung_thu(&ctx, &nguon);
        self.nhan_chay(&ctx, &nguon, cfg);
        if self.nhan_ds.is_some() || self.chung_thu.dang_tai() || self.chay.can_ve_lai() {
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

    /// Màn đầu D1; trên máy chỉ kiểm tra chữ ký được thì có ô vàng giải thích dưới hàng "Đầu vào:".
    fn ve_man_dau(&mut self, ui: &mut egui::Ui) {
        let ghi_chu = self.chi_kiem_tra().then(|| self.chung_thu.quet.as_ref().map(|q| q.diagnostics.clone()).unwrap_or_default());
        let mut yeu_cau = None;
        let kq = {
            let mut ve = |ui: &mut egui::Ui, r: egui::Rect| yeu_cau = chon_chung_thu::khoi_chi_kiem_tra(ui, r, ghi_chu.as_deref().unwrap_or(&[]));
            let khoi = ghi_chu.is_some().then_some(KhoiPhu { cao: chon_chung_thu::CAO_KHOI_CHI_KIEM_TRA, ve: &mut ve });
            man_dau::ve_voi(ui, &man_dau::KY_SO, None, khoi)
        };
        match kq {
            Some(BamManDau::MoThuMuc) => self.chon_thu_muc(),
            Some(BamManDau::MoFile) => self.chon_file_pdf(),
            Some(BamManDau::Dan(p)) => {
                self.mo_duong_dan(p);
            }
            Some(BamManDau::Lenh(_)) | None => {}
        }
        match yeu_cau {
            Some(chon_chung_thu::ViecChiKiemTra::TimLai) => self.chung_thu.can_quet = true,
            Some(chon_chung_thu::ViecChiKiemTra::HuongDan) => self.mo_huong_dan = true,
            None => {}
        }
    }

    /// Đường dẫn đang mở để hiện ở ô "Đầu vào:".
    pub(crate) fn duong_dan_mo(&self) -> Option<&Path> {
        self.mot_file.as_deref().or(self.goc.as_deref())
    }
}
