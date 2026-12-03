//! Màn Đóng gói SIP: màn đầu chung (`man_dau::AIP`) → mở thư mục là quét ngay (luồng nền) → màn làm việc kiểu Ký số:
//! danh sách hồ sơ (chấm trạng thái, lọc Đạt / Cảnh báo / Lỗi) | chi tiết hồ sơ (văn bản, siêu dữ liệu, lỗi) | cột
//! "Thông tin gói" (loại gói, mã phông, người đóng gói, tên ZIP) và thanh đáy có nút Đóng gói.

mod kieu;
mod man_lam_viec;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui;

use super::core::chuan::LoaiGoi;
use super::core::goi::{self, CachDatTen, KetQuaGoi, LoiGoi, ThongTinGoi};
use super::core::kiem_tra::{self, HoSo, KetQuaQuet, MucDo, TienDoQuet};
use crate::giao_dien::gan_day::{ChucNang, MucGanDay, TinhTrang};
use crate::giao_dien::man_dau::{self, BamManDau, KhoiPhu};

const THOI_TOAST: Duration = Duration::from_millis(3200);
const TEN_FILE_CAI_DAT: &str = "dong_goi_sip.json";

/// Cài đặt nhớ giữa các lần mở app (file JSON riêng trong thư mục dữ liệu app).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub(crate) struct CaiDat {
    pub loai: LoaiGoi,
    pub ma_phong: String,
    pub nguoi_dong_goi: String,
    pub cach_dat_ten: CachDatTen,
    /// Đóng cả hồ sơ chỉ có cảnh báo (chưa ký số, không PDF/A, lệch số trang…).
    pub dong_ca_canh_bao: bool,
}

impl Default for CaiDat {
    fn default() -> Self {
        CaiDat { loai: LoaiGoi::HoSo, ma_phong: String::new(), nguoi_dong_goi: whoami::username().unwrap_or_default(), cach_dat_ten: CachDatTen::Objid, dong_ca_canh_bao: true }
    }
}

impl CaiDat {
    fn duong_dan() -> PathBuf {
        crate::chung::du_lieu_an::goc_du_lieu().join(TEN_FILE_CAI_DAT)
    }

    fn doc() -> Self {
        if cfg!(test) {
            return Self::default();
        }
        std::fs::read(Self::duong_dan()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    fn ghi(&self) {
        if cfg!(test) {
            return;
        }
        if let Ok(b) = serde_json::to_vec_pretty(self) {
            let _ = crate::chung::ghi_file::ghi_an_toan(&Self::duong_dan(), b);
        }
    }
}

/// Bộ lọc danh sách hồ sơ.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Loc {
    Dat,
    CanhBao,
    Loi,
}

/// Mục đang xem ở giữa: một hồ sơ, hoặc nhóm "Chưa ghép được" (file lạc + lỗi chung).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Xem {
    HoSo(usize),
    ChuaGhep,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TabGiua {
    VanBan,
    SieuDuLieu,
}

struct ViecQuet {
    rx: Receiver<KetQuaQuet>,
    dung: Arc<AtomicBool>,
    tien_do: Arc<TienDoQuet>,
}

enum TinGoi {
    BatDau(String),
    Xong(String, Result<KetQuaGoi, String>),
    BaoCao(Result<PathBuf, String>),
    KetThuc { da_dung: bool },
}

struct ViecGoi {
    rx: Receiver<TinGoi>,
    dung: Arc<AtomicBool>,
    da_xu_ly: Arc<AtomicU64>,
    tong_byte: u64,
    tong: usize,
    xong: usize,
    dang: String,
}

pub struct ManDongGoi {
    pub(super) goc: Option<PathBuf>,
    /// `None` = mặc định `<nguồn>_SIP` cạnh thư mục nguồn.
    pub(super) thu_muc_ra_rieng: Option<PathBuf>,
    pub(super) cd: CaiDat,
    cd_da_ghi: CaiDat,
    pub(super) kq: Option<KetQuaQuet>,
    quet: Option<ViecQuet>,
    goi: Option<ViecGoi>,
    pub(super) xem: Option<Xem>,
    pub(super) loc: Option<Loc>,
    pub(super) tab: TabGiua,
    /// Mã hồ sơ người dùng bỏ tick (mặc định mọi hồ sơ đủ điều kiện đều được đóng).
    pub(super) bo_chon: BTreeSet<String>,
    /// Kết quả lần đóng gói gần nhất (mã hồ sơ → kết quả / lỗi).
    pub(super) da_goi: Vec<KetQuaGoi>,
    pub(super) loi_goi: Vec<(String, String)>,
    pub(super) bao_cao: Option<PathBuf>,
    pub(super) loi_mo: Option<String>,
    toast: Option<(String, Instant)>,
    /// Cuộn danh sách tới dòng đang xem (sau khi đổi bằng phím).
    pub(super) cuon_ds: bool,
    pub(super) rong_trai: Option<f32>,
    pub mo_huong_dan: bool,
}

impl Default for ManDongGoi {
    fn default() -> Self {
        let cd = CaiDat::doc();
        ManDongGoi {
            goc: None,
            thu_muc_ra_rieng: None,
            cd_da_ghi: cd.clone(),
            cd,
            kq: None,
            quet: None,
            goi: None,
            xem: None,
            loc: None,
            tab: TabGiua::VanBan,
            bo_chon: BTreeSet::new(),
            da_goi: Vec::new(),
            loi_goi: Vec::new(),
            bao_cao: None,
            loi_mo: None,
            toast: None,
            cuon_ds: false,
            rong_trai: None,
            mo_huong_dan: false,
        }
    }
}

impl ManDongGoi {
    pub fn dang_chay(&self) -> bool {
        self.quet.is_some() || self.goi.is_some()
    }

    pub fn dang_goi(&self) -> bool {
        self.goi.is_some()
    }

    pub fn dang_mo(&self) -> bool {
        self.goc.is_some()
    }

    pub(super) fn bao(&mut self, chu: impl Into<String>) {
        self.toast = Some((chu.into(), Instant::now()));
    }

    /// Thư mục ghi gói: chọn riêng, không thì `<nguồn>_SIP` cạnh nguồn.
    pub(super) fn thu_muc_ra(&self) -> Option<PathBuf> {
        if let Some(p) = &self.thu_muc_ra_rieng {
            return Some(p.clone());
        }
        let goc = self.goc.as_ref()?;
        crate::chung::duong_dan::thu_muc_ra_hau_to(goc, None, "_SIP").ok()
    }

    pub fn chon_thu_muc(&mut self) {
        if let Some(p) = rfd::FileDialog::new().set_title("Chọn thư mục hồ sơ cần đóng gói (PDF + file Excel biên mục)").pick_folder() {
            self.mo_duong_dan(p);
        }
    }

    /// Mở thư mục nguồn và quét ngay; `false` nếu không phải thư mục hoặc đang chạy.
    pub fn mo_duong_dan(&mut self, p: PathBuf) -> bool {
        if self.dang_chay() || !p.is_dir() {
            return false;
        }
        let p = std::path::absolute(&p).unwrap_or(p);
        if self.goc.as_ref() != Some(&p) {
            self.thu_muc_ra_rieng = None;
            self.bo_chon.clear();
            self.da_goi.clear();
            self.loi_goi.clear();
            self.bao_cao = None;
        }
        self.goc = Some(p);
        self.quet_lai();
        true
    }

    pub fn mo_tu_gan_day(&mut self, duong_dan: &str) {
        let p = PathBuf::from(duong_dan.trim());
        if self.goc.as_ref() == Some(&p) {
            return;
        }
        self.mo_duong_dan(p);
    }

    /// Đóng thư mục: về màn đầu.
    pub(super) fn dong(&mut self) {
        if self.dang_chay() {
            return;
        }
        *self = ManDongGoi { cd: self.cd.clone(), cd_da_ghi: self.cd_da_ghi.clone(), rong_trai: self.rong_trai, ..ManDongGoi::default() };
    }

    /// Quét lại thư mục nguồn (giữ hồ sơ đang xem nếu còn).
    pub(super) fn quet_lai(&mut self) {
        let Some(goc) = self.goc.clone() else { return };
        if self.dang_chay() {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let dung = Arc::new(AtomicBool::new(false));
        let tien_do = Arc::new(TienDoQuet::default());
        let (d, t) = (dung.clone(), tien_do.clone());
        let loai = self.cd.loai;
        let bo_qua = self.thu_muc_ra();
        std::thread::spawn(move || {
            let _ = tx.send(kiem_tra::quet(&goc, loai, bo_qua.as_deref(), &d, &t));
        });
        self.loi_mo = None;
        self.quet = Some(ViecQuet { rx, dung, tien_do });
    }

    pub(super) fn tien_do_quet(&self) -> Option<(usize, usize)> {
        self.quet.as_ref().map(|q| (q.tien_do.xong.load(Ordering::Relaxed), q.tien_do.tong.load(Ordering::Relaxed)))
    }

    /// (hồ sơ xong, tổng, byte đã đọc, tổng byte, hồ sơ đang đóng).
    pub(super) fn tien_do_goi(&self) -> Option<(usize, usize, u64, u64, &str)> {
        self.goi.as_ref().map(|g| (g.xong, g.tong, g.da_xu_ly.load(Ordering::Relaxed), g.tong_byte, g.dang.as_str()))
    }

    pub(super) fn dung(&mut self) {
        if let Some(q) = &self.quet {
            q.dung.store(true, Ordering::Relaxed);
        }
        if let Some(g) = &self.goi {
            g.dung.store(true, Ordering::Relaxed);
        }
    }

    fn nhan_quet(&mut self) {
        let Some(q) = &self.quet else { return };
        match q.rx.try_recv() {
            Ok(kq) => {
                self.quet = None;
                if kq.dung_giua_chung {
                    self.bao("Đã dừng kiểm tra — kết quả chưa đầy đủ");
                }
                if kq.ho_so.is_empty() && kq.le.is_empty() && kq.so_excel == 0 && kq.loi_chung.is_empty() {
                    self.loi_mo = Some("Thư mục không có file PDF hay file Excel biên mục nào.".into());
                }
                let giu = match self.xem {
                    Some(Xem::HoSo(i)) => self.kq.as_ref().and_then(|k| k.ho_so.get(i)).map(|h| h.ma.clone()),
                    _ => None,
                };
                self.xem = giu.and_then(|m| kq.ho_so.iter().position(|h| h.ma == m)).map(Xem::HoSo).or_else(|| (!kq.ho_so.is_empty()).then_some(Xem::HoSo(0))).or_else(|| (!kq.le.is_empty() || !kq.loi_chung.is_empty()).then_some(Xem::ChuaGhep));
                self.kq = Some(kq);
            }
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => {
                self.quet = None;
                self.loi_mo = Some("Kiểm tra bị gián đoạn (lỗi không mong muốn) — bấm Kiểm tra lại".into());
            }
        }
    }

    /// Hồ sơ đủ điều kiện đóng: không lỗi; có cảnh báo thì theo tuỳ chọn.
    pub(super) fn du_dieu_kien(&self, hs: &HoSo) -> bool {
        match hs.muc_do() {
            MucDo::Dat => true,
            MucDo::CanhBao => self.cd.dong_ca_canh_bao,
            MucDo::Loi => false,
        }
    }

    pub(super) fn duoc_chon(&self, hs: &HoSo) -> bool {
        self.du_dieu_kien(hs) && !self.bo_chon.contains(&hs.ma)
    }

    /// Các hồ sơ sẽ đóng khi bấm nút.
    pub(super) fn ho_so_se_dong(&self) -> Vec<&HoSo> {
        self.kq.as_ref().map(|k| k.ho_so.iter().filter(|h| self.duoc_chon(h)).collect()).unwrap_or_default()
    }

    /// Lý do nút Đóng gói tắt (`None` = bấm được).
    pub(super) fn ly_do_tat(&self) -> Option<String> {
        if self.quet.is_some() {
            return Some("Đang kiểm tra thư mục…".into());
        }
        if self.cd.ma_phong.trim().is_empty() {
            return Some("Nhập Mã phông ở cột phải (ghi vào METS của gói)".into());
        }
        if self.cd.nguoi_dong_goi.trim().is_empty() {
            return Some("Nhập Người đóng gói ở cột phải".into());
        }
        if self.ho_so_se_dong().is_empty() {
            return Some("Chưa có hồ sơ nào đủ điều kiện đóng gói".into());
        }
        if self.thu_muc_ra().is_none() {
            return Some("Chưa chọn được thư mục ghi gói".into());
        }
        None
    }

    pub(super) fn bat_dau_goi(&mut self) {
        if self.ly_do_tat().is_some() || self.dang_chay() {
            return;
        }
        let Some(ra) = self.thu_muc_ra() else { return };
        let ds: Vec<HoSo> = self.ho_so_se_dong().into_iter().cloned().collect();
        let tong_byte: u64 = ds.iter().flat_map(|h| &h.van_ban).map(|v| v.kich_thuoc()).sum();
        let tt = ThongTinGoi { loai: self.cd.loai, ma_phong: self.cd.ma_phong.trim().to_string(), nguoi_dong_goi: self.cd.nguoi_dong_goi.trim().to_string(), cach_dat_ten: self.cd.cach_dat_ten };
        let (tx, rx) = std::sync::mpsc::channel();
        let dung = Arc::new(AtomicBool::new(false));
        let da_xu_ly = Arc::new(AtomicU64::new(0));
        let (d, x) = (dung.clone(), da_xu_ly.clone());
        let tong = ds.len();
        std::thread::spawn(move || {
            let mut ket_qua = Vec::new();
            let mut loi = Vec::new();
            let mut da_dung = false;
            for (i, hs) in ds.iter().enumerate() {
                let _ = tx.send(TinGoi::BatDau(hs.ma.clone()));
                match goi::dong_goi(hs, i + 1, &tt, &ra, &d, &x) {
                    Ok(k) => {
                        ket_qua.push(k.clone());
                        let _ = tx.send(TinGoi::Xong(hs.ma.clone(), Ok(k)));
                    }
                    Err(LoiGoi::Dung) => {
                        da_dung = true;
                        break;
                    }
                    Err(LoiGoi::Loi(e)) => {
                        loi.push((hs.ma.clone(), e.clone()));
                        let _ = tx.send(TinGoi::Xong(hs.ma.clone(), Err(e)));
                    }
                }
            }
            if !ket_qua.is_empty() || !loi.is_empty() {
                let _ = tx.send(TinGoi::BaoCao(goi::ghi_bao_cao(&ra, &tt, &ket_qua, &loi)));
            }
            let _ = tx.send(TinGoi::KetThuc { da_dung });
        });
        self.da_goi.clear();
        self.loi_goi.clear();
        self.bao_cao = None;
        self.goi = Some(ViecGoi { rx, dung, da_xu_ly, tong_byte, tong, xong: 0, dang: String::new() });
    }

    fn nhan_goi(&mut self) {
        loop {
            let Some(g) = &mut self.goi else { return };
            match g.rx.try_recv() {
                Ok(TinGoi::BatDau(m)) => g.dang = m,
                Ok(TinGoi::Xong(m, r)) => {
                    g.xong += 1;
                    match r {
                        Ok(k) => self.da_goi.push(k),
                        Err(e) => self.loi_goi.push((m, e)),
                    }
                }
                Ok(TinGoi::BaoCao(r)) => match r {
                    Ok(p) => self.bao_cao = Some(p),
                    Err(e) => self.loi_goi.push(("(báo cáo)".into(), e)),
                },
                Ok(TinGoi::KetThuc { da_dung }) => {
                    self.goi = None;
                    let (n, l) = (self.da_goi.len(), self.loi_goi.iter().filter(|(m, _)| m != "(báo cáo)").count());
                    let chu = match (da_dung, l) {
                        (true, _) => format!("Đã dừng — đã đóng {n} gói"),
                        (false, 0) => format!("Đã đóng {n} gói SIP"),
                        (false, l) => format!("Đã đóng {n} gói · {l} hồ sơ lỗi khi ghi"),
                    };
                    self.bao(chu);
                    return;
                }
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => {
                    self.goi = None;
                    self.bao("Đóng gói bị gián đoạn (lỗi không mong muốn)");
                    return;
                }
            }
        }
    }

    /// Kết quả đóng gói của hồ sơ `ma` ở lần chạy gần nhất.
    pub(super) fn ket_qua_cua(&self, ma: &str) -> Option<Result<&KetQuaGoi, &str>> {
        self.da_goi.iter().find(|k| k.ma_ho_so == ma).map(Ok).or_else(|| self.loi_goi.iter().find(|(m, _)| m == ma).map(|(_, e)| Err(e.as_str())))
    }

    /// Lưu file Excel mẫu (hộp chọn nơi lưu).
    pub(super) fn luu_excel_mau(&mut self) {
        let ten = match self.cd.loai {
            LoaiGoi::HoSo => "Mau_bien_muc_SIP_ho_so.xlsx",
            LoaiGoi::TaiLieuRoiLe => "Mau_bien_muc_SIP_tai_lieu_roi_le.xlsx",
        };
        let mut hop = rfd::FileDialog::new().set_title("Lưu file Excel mẫu biên mục SIP").set_file_name(ten).add_filter("Excel", &["xlsx"]);
        if let Some(g) = &self.goc {
            hop = hop.set_directory(g);
        }
        let Some(p) = hop.save_file() else { return };
        match super::core::excel::ghi_mau(&p, self.cd.loai) {
            Ok(()) => {
                self.bao(format!("Đã lưu {}", p.file_name().map_or_else(String::new, |s| s.to_string_lossy().into_owned())));
                crate::giao_dien::chon_thu_muc::mo_bang_he_dieu_hanh(&p);
            }
            Err(e) => self.bao(format!("Không lưu được file mẫu: {e}")),
        }
    }

    /// Dòng "Gần đây" khi rời màn.
    pub fn muc_gan_day(&self) -> Option<MucGanDay> {
        let goc = self.goc.as_ref()?;
        let tinh = match &self.kq {
            Some(kq) => {
                let tong = kq.ho_so.len() as u32;
                let loi = kq.ho_so.iter().filter(|h| h.muc_do() == MucDo::Loi).count() as u32;
                if !self.da_goi.is_empty() {
                    TinhTrang { chu: format!("Đã đóng {}/{tong} hồ sơ", self.da_goi.len()), xong: self.da_goi.len() as u32, tong, loi: !self.loi_goi.is_empty() }
                } else if loi > 0 {
                    TinhTrang { chu: format!("{tong} hồ sơ · {loi} lỗi"), xong: 0, tong, loi: true }
                } else {
                    TinhTrang { chu: format!("{tong} hồ sơ"), ..Default::default() }
                }
            }
            None => TinhTrang::default(),
        };
        Some(MucGanDay::moi(ChucNang::DongGoi, goc.display().to_string(), tinh))
    }

    /// Vẽ cả màn.
    pub fn ve(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        self.nhan_quet();
        self.nhan_goi();
        if self.dang_chay() {
            ctx.request_repaint_after(Duration::from_millis(80));
        }
        if !self.dang_chay() {
            if let Some(p) = ctx.input(|i| i.raw.dropped_files.first().map(|f| f.path().to_path_buf())) {
                if !self.mo_duong_dan(p) {
                    self.bao("Chỉ nhận thư mục (chứa PDF và file Excel biên mục)");
                }
            }
            if !ctx.text_edit_focused() && !egui::Popup::is_any_open(&ctx) && ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::O)) {
                self.chon_thu_muc();
            }
        }
        if self.dang_mo() {
            self.ve_lam_viec(ui);
        } else {
            self.ve_man_dau(ui);
        }
        if self.cd != self.cd_da_ghi && !ctx.text_edit_focused() {
            self.cd.ghi();
            self.cd_da_ghi = self.cd.clone();
        }
        if let Some((chu, t)) = &self.toast {
            if t.elapsed() < THOI_TOAST {
                kieu::toast(&ctx, chu);
                ctx.request_repaint_after(Duration::from_millis(200));
            } else {
                self.toast = None;
            }
        }
    }

    fn ve_man_dau(&mut self, ui: &mut egui::Ui) {
        let mut tai_mau = false;
        let mut ve = |ui: &mut egui::Ui, r: egui::Rect| ghi_chu_man_dau(ui, r, &mut tai_mau);
        let khoi = KhoiPhu { cao: 64.0, ve: &mut ve };
        match man_dau::ve_voi(ui, &man_dau::AIP, None, Some(khoi)) {
            Some(BamManDau::MoThuMuc) => self.chon_thu_muc(),
            Some(BamManDau::Dan(p)) => {
                self.mo_duong_dan(p);
            }
            Some(BamManDau::MoFile) | Some(BamManDau::Lenh(_)) | None => {}
        }
        if tai_mau {
            self.luu_excel_mau();
        }
    }
}

/// Ô ghi chú ở màn đầu: cần gì để đóng gói + link tải Excel mẫu.
fn ghi_chu_man_dau(ui: &mut egui::Ui, r: egui::Rect, tai_mau: &mut bool) {
    use crate::giao_dien::chu_de::{MD_CHU, MD_CHU_PHU, MD_LINK};
    let p = ui.painter().clone();
    p.rect(r, 6.0, egui::Color32::from_rgb(0xF5, 0xF8, 0xFF), egui::Stroke::new(1.0, egui::Color32::from_rgb(0xDC, 0xE5, 0xF5)), egui::StrokeKind::Inside);
    crate::giao_dien::icon_svg::ve(ui, egui::Rect::from_center_size(egui::pos2(r.left() + 24.0, r.center().y), egui::vec2(18.0, 18.0)), "bang_tinh", Some(MD_LINK));
    let trong = egui::Rect::from_min_max(egui::pos2(r.left() + 44.0, r.top() + 10.0), egui::pos2(r.right() - 12.0, r.bottom() - 6.0));
    ui.scope_builder(egui::UiBuilder::new().max_rect(trong), |ui| {
        ui.spacing_mut().item_spacing.y = 3.0;
        ui.label(egui::RichText::new("Thư mục cần có file PDF (tên file = mã định danh văn bản) và file Excel biên mục gồm sheet \"Hồ sơ\" + \"Văn bản\" (TT 05/2025).").size(12.5).color(MD_CHU));
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.label(egui::RichText::new("Chưa có file biên mục? ").size(12.0).color(MD_CHU_PHU));
            if ui.add(egui::Link::new(egui::RichText::new("Tải file Excel mẫu").size(12.0).color(MD_LINK))).clicked() {
                *tai_mau = true;
            }
        });
    });
}

/// Rút gọn dung lượng byte → "12,3 MB".
pub(super) fn dung_luong(b: u64) -> String {
    let (gt, dv) = if b >= 1 << 30 {
        (b as f64 / (1u64 << 30) as f64, "GB")
    } else if b >= 1 << 20 {
        (b as f64 / (1u64 << 20) as f64, "MB")
    } else if b >= 1 << 10 {
        (b as f64 / 1024.0, "KB")
    } else {
        return format!("{b} B");
    };
    format!("{gt:.1} {dv}").replace('.', ",")
}

/// Đường dẫn hiển thị gọn.
pub(super) fn hien_duong_dan(p: &Path) -> String {
    p.display().to_string()
}

#[cfg(test)]
mod tests;
