//! Giao diện Scan Canon: màn đầu (máy, hồ sơ, lô chưa lưu, đã lưu gần đây) và màn quét trực tiếp
//! (lưới trang theo lần nạp giấy, đếm, tờ / phút, lỗi máy).
//!
//! Việc nặng (liệt kê máy, đọc lô tạm, xử lý ảnh trang, xoá lô) chạy ở luồng nền; giao diện chỉ nhận kết quả
//! qua kênh. Xem `loi/` cho phần không dùng egui.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui::{self, Color32};

use super::loi::gia;
use super::loi::ho_so::{ChiaFile, HoSoQuet};
use super::loi::lo::{self, Lo, LoaiMay, MucHoanTac, TomTatLo, TrangLo};
use super::loi::may_quet::{so_tu_ten_tep, LoiQuet, Mat, MatTrang, MayQuet, Mau, ThietBi};
use super::loi::sane::{self, MayQuetSane};
use super::loi::tien_trinh::{HanCho, PhienQuet, SuKien};
use super::loi::trang::{xu_ly_trang, NguongTrang};
use super::loi::twain::MayQuetTwain;
use super::loi::xuat::{self, DA_DUNG, KetQuaXuat, SuKienXuat, TienDoXuat, XuatNen};
use crate::chung::cau_hinh::CauHinhScanCanon;
use crate::chung::license::{ChucNang, KiemTra, QuyetDinh};
use crate::chung::pdf::anh::Anh;
use crate::giao_dien::bo_chon::BoChon;
use crate::giao_dien::chu_de::{HO_FONT_DAM, MD_CHU};
use crate::giao_dien::gan_day::MucGanDay;
use crate::giao_dien::hop_license::{HopLicense, KetQuaHop};
use crate::giao_dien::man_dau::{self, BamManDau};

mod d1;
mod duyet;
mod hop_luu;
pub(crate) mod luoi;
pub(crate) mod man_quet;
mod nut;
mod phong_to;
#[cfg(test)]
pub(crate) mod tests;

/// Tiêu đề cửa sổ khi ở màn Scan Canon.
pub const TIEU_DE: &str = "Scan Canon (Giải pháp số Sao Mai)";

/// Tên nhãn nút ở màn đầu.
pub(crate) const NUT_QUET: &str = "Quét";

pub(crate) const VIEN: Color32 = Color32::from_rgb(0xdc, 0xdf, 0xe3);
pub(crate) const XANH_NUT: Color32 = Color32::from_rgb(0x25, 0x63, 0xeb);

pub(crate) fn font(co: f32, dam: bool) -> egui::FontId {
    if dam { egui::FontId::new(co, egui::FontFamily::Name(HO_FONT_DAM.into())) } else { egui::FontId::proportional(co) }
}

/// Máy quét trong lần liệt kê gần nhất.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum DsMay {
    ChuaDo,
    DangDo,
    Co(Vec<ThietBi>),
    Loi(LoiQuet),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tab {
    TatCa,
    NghiTrang,
}

/// Kết quả lần "Kiểm tra kết nối" gần nhất của máy đang chọn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct KetQuaKiemTra {
    /// Mã máy đã kiểm.
    pub ma: String,
    pub ket_qua: Result<(), LoiQuet>,
    /// "HH:MM" lúc có kết quả.
    pub gio: String,
}

/// Lô chưa lưu của lần chạy trước, để hiện băng vàng ở màn đầu.
#[derive(Debug, Clone)]
pub(crate) struct LoChuaLuu {
    pub tom_tat: TomTatLo,
    pub so_to: usize,
    pub ho_so: String,
    /// Số lô chưa lưu khác.
    pub con_lai: usize,
}

/// Thống kê lượt quét hiện tại, để tính tờ / phút.
#[derive(Debug, Default, Clone, Copy)]
struct ThongKeLuot {
    dau: Option<Instant>,
    cuoi: Option<Instant>,
    so_trang: usize,
}

/// Hộp hỏi trước khi bỏ lô.
#[derive(Debug, Clone)]
pub(crate) struct HoiBo {
    pub thu_muc: PathBuf,
    pub so_trang: usize,
    /// Bỏ lô đang mở (màn quét) hay lô chưa lưu ở màn đầu.
    pub dang_mo: bool,
}

/// Việc xuất PDF đang chạy nền.
pub(crate) struct DangXuat {
    nen: XuatNen,
    tien_do: TienDoXuat,
    thu_muc: String,
}

pub struct ManScanCanon {
    may: Option<Arc<dyn MayQuet>>,
    ten_backend: &'static str,
    goc: PathBuf,
    pub(crate) license: Arc<KiemTra>,
    hop_license: Option<HopLicense>,
    ds_may: DsMay,
    nhan_ds_may: Option<Receiver<Result<Vec<ThietBi>, LoiQuet>>>,
    /// Đang kiểm tra kết nối ở luồng nền: (mã máy, nơi nhận kết quả).
    nhan_kiem_tra: Option<(String, Receiver<Result<(), LoiQuet>>)>,
    ket_qua_kiem_tra: Option<KetQuaKiemTra>,
    duong_scanimage: Option<PathBuf>,
    ho_so: Vec<HoSoQuet>,
    ho_so_nguon: Option<String>,
    chon: usize,
    chon_doi: bool,
    nguong: NguongTrang,
    lo_chua_luu: Option<Vec<LoChuaLuu>>,
    nhan_lo_chua_luu: Option<Receiver<Vec<LoChuaLuu>>>,
    pub(crate) lo: Option<Lo>,
    phien: Option<PhienQuet>,
    da_bam_dung: bool,
    loi: Option<LoiQuet>,
    canh_bao: Option<String>,
    lan_nap: u32,
    luot: ThongKeLuot,
    hang_doi: usize,
    /// Ảnh nhỏ xám của trang, theo số thứ tự file.
    anh: HashMap<u32, Anh>,
    nhan_anh: Option<Receiver<(u32, Anh)>>,
    /// Giờ bắt đầu từng lần nạp ("14:04").
    gio_lan: HashMap<u32, String>,
    pub(crate) luoi: luoi::TrangThaiLuoi,
    chon_trang: BoChon,
    tab: Tab,
    co_anh: usize,
    phong_to: Option<phong_to::PhongTo>,
    hoi_bo: Option<HoiBo>,
    cho_trong: Option<u64>,
    thong_bao: Option<(String, Instant)>,
    /// Bấm Lưu ở màn quét: bước lưu PDF lấy cờ này (`take`).
    pub(crate) yeu_cau_luu: bool,
    /// Bấm "Tùy chỉnh…" / "Sửa hồ sơ…": cửa sổ chính mở Cấu hình › Scan Canon.
    pub mo_cau_hinh: bool,
    /// Dòng "Gần đây" (thư mục đích vừa lưu).
    pub(crate) gan_nhat: Option<MucGanDay>,
    /// Nhãn B / C đã gán, để Ctrl+Z (tối đa 50 bước).
    hoan_tac: Vec<MucHoanTac>,
    hop_luu: Option<hop_luu::HopLuu>,
    /// Hộp hỏi: còn trang nghi trắng chưa duyệt.
    hoi_nghi: bool,
    xuat: Option<DangXuat>,
    hop_loi: Option<String>,
    /// Hết lượt lúc lưu: sau khi hộp license cho chạy thì lưu tiếp.
    cho_luu: bool,
    /// Lưu xong và hồ sơ bật "Chuyển sang Bóc tách": app lấy (`take`) thư mục và các PDF vừa ghi.
    pub mo_boc_tach: Option<(PathBuf, Vec<PathBuf>)>,
    /// Hồ sơ đổi thư mục / tiền tố / cách chia khi lưu: cần ghi lại vào cấu hình.
    ghi_ho_so: bool,
    /// Chọn máy khác ở ô Máy: cần ghi lại danh sách hồ sơ vào cấu hình.
    ghi_thiet_bi: bool,
}

impl Default for ManScanCanon {
    fn default() -> Self {
        Self::moi_voi_license(KiemTra::mac_dinh())
    }
}

/// Backend theo hệ điều hành: TWAIN (Windows), SANE (macOS / Linux nếu hỗ trợ), máy giả khi chạy `--quet-gia`.
pub(crate) fn chon_may() -> (Option<Arc<dyn MayQuet>>, &'static str) {
    if let Some(g) = gia::may_demo() {
        return (Some(Arc::new(g)), "máy giả");
    }
    if cfg!(windows) {
        (Some(Arc::new(MayQuetTwain)), "TWAIN")
    } else if sane::ho_tro() {
        (Some(Arc::new(MayQuetSane::moi())), "SANE")
    } else {
        (None, "")
    }
}

/// Danh sách hồ sơ từ JSON của cấu hình (mảng đối tượng); rỗng hoặc hỏng thì dùng hồ sơ có sẵn.
pub(crate) fn doc_ds_ho_so(json: &str) -> Vec<HoSoQuet> {
    let ds: Vec<HoSoQuet> = serde_json::from_str::<Vec<serde_json::Value>>(json).unwrap_or_default().iter().filter_map(|v| HoSoQuet::doc_json(&v.to_string())).collect();
    if ds.is_empty() {
        ho_so_co_san()
    } else {
        ds
    }
}

pub(crate) fn ho_so_co_san() -> Vec<HoSoQuet> {
    vec![HoSoQuet::mac_dinh(), HoSoQuet { ten: "Xám".into(), mau: Mau::Xam, ..HoSoQuet::mac_dinh() }]
}

/// "Màu 300 dpi · 2 mặt".
pub(crate) fn ten_the(h: &HoSoQuet) -> String {
    format!("{} {} dpi · {}", if h.mau == Mau::Mau { "Màu" } else { "Xám" }, h.dpi, if h.mat == Mat::HaiMat { "2 mặt" } else { "1 mặt" })
}

pub(crate) fn mo_ta_the(h: &HoSoQuet) -> String {
    let trang = if h.do_trang { "duyệt trang trắng" } else { "không dò trang trắng" };
    match h.mau {
        Mau::Mau => format!("JPEG {} · {trang}", h.jpeg_q),
        Mau::Xam => format!("JPEG {} · file nhỏ hơn, hợp văn bản không dấu màu", h.jpeg_q),
    }
}

/// Số thứ tự tờ của từng trang: trang "trước" mở tờ mới, trang "sau" cùng tờ với trang trước nó trong cùng lần nạp.
pub(crate) fn chi_so_to(trang: &[TrangLo]) -> Vec<u32> {
    let mut ra = Vec::with_capacity(trang.len());
    let (mut to, mut truoc): (u32, Option<(MatTrang, u32)>) = (0, None);
    for t in trang {
        let moi = t.mat == MatTrang::Truoc || truoc.is_none_or(|(m, lan)| lan != t.lan_nap || m == MatTrang::Sau);
        if moi {
            to += 1;
        }
        ra.push(to);
        truoc = Some((t.mat, t.lan_nap));
    }
    ra
}

/// Tờ nằm ở trang kế tiếp chưa nhận: cùng tờ nếu mặt sau của tờ cuối chưa tới, ngược lại tờ kế.
pub(crate) fn to_ke_tiep(trang: &[TrangLo]) -> u32 {
    match (trang.last(), chi_so_to(trang).last()) {
        (Some(t), Some(&to)) if t.mat == MatTrang::Truoc && trang.iter().any(|x| x.mat == MatTrang::Sau) => to,
        (_, Some(&to)) => to + 1,
        _ => 1,
    }
}

/// Giờ ("14:04") của thời điểm `t`.
fn gio_cua(t: std::time::SystemTime) -> String {
    chrono::DateTime::<chrono::Local>::from(t).format("%H:%M").to_string()
}

/// Quét 1 lô chưa lưu: đọc thư mục (luồng nền gọi).
fn doc_lo_chua_luu(goc: &std::path::Path) -> Vec<LoChuaLuu> {
    let ds = Lo::tim_lo_chua_luu(goc);
    let con_lai = ds.len().saturating_sub(1);
    ds.into_iter()
        .take(1)
        .map(|tom_tat| {
            let (so_to, ho_so) = match Lo::doc(&tom_tat.thu_muc) {
                Ok(lo) => (chi_so_to(&lo.trang).last().copied().unwrap_or(0) as usize, ten_the(&lo.ho_so)),
                Err(_) => (0, String::new()),
            };
            LoChuaLuu { tom_tat, so_to, ho_so, con_lai }
        })
        .collect()
}

impl ManScanCanon {
    /// Màn của app: backend theo hệ điều hành, lô tạm trong gốc dữ liệu của app, dùng chung license với các màn khác.
    pub fn moi_voi_license(license: Arc<KiemTra>) -> Self {
        let (may, ten) = chon_may();
        Self::moi(may, ten, crate::chung::du_lieu_an::goc_du_lieu().to_path_buf(), license)
    }

    pub(crate) fn moi(may: Option<Arc<dyn MayQuet>>, ten_backend: &'static str, goc: PathBuf, license: Arc<KiemTra>) -> Self {
        Self {
            may,
            ten_backend,
            goc,
            license,
            hop_license: None,
            ds_may: DsMay::ChuaDo,
            nhan_ds_may: None,
            nhan_kiem_tra: None,
            ket_qua_kiem_tra: None,
            duong_scanimage: if ten_backend == "SANE" { sane::tim_scanimage() } else { None },
            ho_so: ho_so_co_san(),
            ho_so_nguon: None,
            chon: 0,
            chon_doi: false,
            nguong: NguongTrang::default(),
            lo_chua_luu: None,
            nhan_lo_chua_luu: None,
            lo: None,
            phien: None,
            da_bam_dung: false,
            loi: None,
            canh_bao: None,
            lan_nap: 1,
            luot: ThongKeLuot::default(),
            hang_doi: 0,
            anh: HashMap::new(),
            nhan_anh: None,
            gio_lan: HashMap::new(),
            luoi: Default::default(),
            chon_trang: BoChon::default(),
            tab: Tab::TatCa,
            co_anh: luoi::CO_MAC_DINH,
            phong_to: None,
            hoi_bo: None,
            cho_trong: None,
            thong_bao: None,
            yeu_cau_luu: false,
            mo_cau_hinh: false,
            gan_nhat: None,
            hoan_tac: Vec::new(),
            hop_luu: None,
            hoi_nghi: false,
            xuat: None,
            hop_loi: None,
            cho_luu: false,
            mo_boc_tach: None,
            ghi_ho_so: false,
            ghi_thiet_bi: false,
        }
    }

    /// Không có lô đang mở và không đang quét: hiện màn đầu.
    pub(crate) fn man_dau(&self) -> bool {
        self.lo.is_none() && self.phien.is_none()
    }

    /// Đang quét (khoá chuyển màn, hỏi khi đóng app). Lô chưa lưu mà không quét thì an toàn: trang nằm trên đĩa.
    pub fn dang_ban(&self) -> bool {
        self.phien.is_some() || self.xuat.is_some()
    }

    /// Dòng "Gần đây" của màn (thư mục đích vừa lưu).
    pub fn muc_gan_day(&self) -> Option<MucGanDay> {
        self.gan_nhat.clone()
    }

    /// Máy thấy ở lần liệt kê gần nhất (cho ô Máy trong Cấu hình).
    pub fn thiet_bi(&self) -> Vec<ThietBi> {
        match &self.ds_may {
            DsMay::Co(ds) => ds.clone(),
            _ => Vec::new(),
        }
    }

    pub(crate) fn chon_ho_so(&self) -> usize {
        self.chon
    }

    pub(crate) fn bao(&mut self, chu: impl Into<String>) {
        self.thong_bao = Some((chu.into(), Instant::now()));
    }

    /// Vẽ cả màn. Trả về `true` khi cấu hình đổi (chọn hồ sơ khác, hoặc lưu đổi thư mục / tiền tố của hồ sơ) để nơi
    /// gọi ghi lại.
    pub fn ve(&mut self, ui: &mut egui::Ui, cfg: &mut CauHinhScanCanon) -> bool {
        let ctx = ui.ctx().clone();
        self.dong_bo_cau_hinh(cfg);
        if self.may.is_some() && self.ds_may == DsMay::ChuaDo {
            self.tim_may(&ctx);
        }
        if self.lo_chua_luu.is_none() && self.nhan_lo_chua_luu.is_none() {
            self.tai_lo_chua_luu(&ctx);
        }
        self.nhan_nen(&ctx);
        self.nhan_xuat(&ctx);
        if std::mem::take(&mut self.yeu_cau_luu) {
            self.mo_luu();
        }
        if self.man_dau() {
            self.ve_man_dau(ui);
        } else {
            self.ve_man_quet(ui);
        }
        self.ve_hop(&ctx);
        self.ve_hop_luu(&ctx);
        self.ve_thong_bao(&ctx);
        if let Some(lo) = &mut self.lo {
            // Nhãn đổi liên tục (ghi tối đa 1 lần / giây): còn thay đổi chưa ghi thì hẹn khung hình sau để ghi nốt
            if lo.con_cho_ghi() {
                if let Err(e) = lo.ghi_neu_can(Instant::now(), false) {
                    self.canh_bao = Some(format!("Không ghi được thông tin lô tạm: {e}"));
                }
                ctx.request_repaint_after(Duration::from_millis(1100));
            }
        }
        if std::mem::take(&mut self.ghi_thiet_bi) {
            if let Ok(j) = serde_json::to_string(&self.ho_so) {
                cfg.ho_so_json = j.clone();
                self.ho_so_nguon = Some(j);
            }
            self.chon_doi = true;
        }
        if std::mem::take(&mut self.ghi_ho_so) {
            self.chep_ho_so_vao_cau_hinh(cfg);
            self.chon_doi = true;
        }
        std::mem::take(&mut self.chon_doi)
    }

    /// Hồ sơ của lô vừa lưu nhớ thư mục, tiền tố, cách chia và ô Bóc tách vào danh sách hồ sơ trong cấu hình.
    fn chep_ho_so_vao_cau_hinh(&mut self, cfg: &mut CauHinhScanCanon) {
        let Some(lo) = &self.lo else { return };
        let ten = lo.ho_so.ten.clone();
        let Some(h) = self.ho_so.iter_mut().find(|h| h.ten == ten) else { return };
        (h.thu_muc_dich, h.tien_to, h.chia, h.mo_boc_tach) = (lo.ho_so.thu_muc_dich.clone(), lo.ho_so.tien_to.clone(), lo.ho_so.chia, lo.ho_so.mo_boc_tach);
        if let Ok(j) = serde_json::to_string(&self.ho_so) {
            cfg.ho_so_json = j.clone();
            self.ho_so_nguon = Some(j);
        }
    }

    fn dong_bo_cau_hinh(&mut self, cfg: &CauHinhScanCanon) {
        self.nguong = NguongTrang { trang: cfg.nguong_trang / 100.0, nghi: cfg.nguong_nghi / 100.0 };
        if self.ho_so_nguon.as_deref() != Some(cfg.ho_so_json.as_str()) {
            self.ho_so = doc_ds_ho_so(&cfg.ho_so_json);
            self.ho_so_nguon = Some(cfg.ho_so_json.clone());
            self.chon = cfg.ho_so_chon.min(self.ho_so.len() - 1);
        }
    }

    // ---- Việc nền ----

    /// Liệt kê máy ở luồng nền (TWAIN mở DSM tốn khoảng 1 giây).
    pub(crate) fn tim_may(&mut self, ctx: &egui::Context) {
        let Some(may) = self.may.clone() else { return };
        let (gui, nhan) = channel();
        self.nhan_ds_may = Some(nhan);
        self.ds_may = DsMay::DangDo;
        self.ket_qua_kiem_tra = None;
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = gui.send(may.liet_ke());
            ctx.request_repaint();
        });
    }

    /// Chọn máy cho hồ sơ đang chọn; ghi lại vào cấu hình ở khung hình này.
    pub(crate) fn chon_may_cho_ho_so(&mut self, ma: &str) {
        let Some(h) = self.ho_so.get_mut(self.chon) else { return };
        if h.thiet_bi == ma {
            return;
        }
        h.thiet_bi = ma.to_string();
        self.ghi_thiet_bi = true;
        self.ket_qua_kiem_tra = None;
    }

    pub(crate) fn dang_kiem_tra(&self) -> bool {
        self.nhan_kiem_tra.is_some()
    }

    /// Kiểm tra thật kết nối tới máy đang chọn ở luồng nền (mở phiên với driver rồi đóng, không quét giấy).
    pub(crate) fn kiem_tra_ket_noi(&mut self, ctx: &egui::Context) {
        let (Some(may), Some(tb)) = (self.may.clone(), self.thiet_bi_chon()) else { return };
        if self.dang_kiem_tra() || !matches!(self.ds_may, DsMay::Co(_)) {
            return;
        }
        let (gui, nhan) = channel();
        self.nhan_kiem_tra = Some((tb.ma.clone(), nhan));
        self.ket_qua_kiem_tra = None;
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = gui.send(may.kiem_tra_ket_noi(&tb));
            ctx.request_repaint();
        });
    }

    fn tai_lo_chua_luu(&mut self, ctx: &egui::Context) {
        let (gui, nhan) = channel();
        self.nhan_lo_chua_luu = Some(nhan);
        let (goc, ctx) = (self.goc.clone(), ctx.clone());
        std::thread::spawn(move || {
            let _ = gui.send(doc_lo_chua_luu(&goc));
            ctx.request_repaint();
        });
    }

    /// Nhận kết quả các luồng nền và sự kiện của lượt quét.
    fn nhan_nen(&mut self, ctx: &egui::Context) {
        if let Some(n) = &self.nhan_ds_may {
            match n.try_recv() {
                Ok(kq) => {
                    self.nhan_ds_may = None;
                    self.ds_may = match kq {
                        Ok(ds) if ds.is_empty() => DsMay::Loi(LoiQuet::KhongThayMay),
                        Ok(ds) => DsMay::Co(ds),
                        Err(e) => DsMay::Loi(e),
                    };
                    // Thấy máy lại sau lỗi kết nối: bỏ băng đỏ để quét tiếp
                    if matches!(self.ds_may, DsMay::Co(_)) && self.loi.as_ref().is_some_and(la_loi_ket_noi) {
                        self.loi = None;
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.nhan_ds_may = None;
                    self.ds_may = DsMay::Loi(LoiQuet::Khac("không liệt kê được máy quét".into()));
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
            }
        }
        if let Some((ma, n)) = &self.nhan_kiem_tra {
            let kq = match n.try_recv() {
                Ok(kq) => Some(kq),
                Err(std::sync::mpsc::TryRecvError::Disconnected) => Some(Err(LoiQuet::Khac("không kiểm tra được kết nối".into()))),
                Err(std::sync::mpsc::TryRecvError::Empty) => None,
            };
            if let Some(ket_qua) = kq {
                let ma = ma.clone();
                self.nhan_kiem_tra = None;
                // Máy trả lời được thì băng đỏ "mất kết nối" của lượt trước không còn đúng
                if ket_qua.is_ok() && self.loi.as_ref().is_some_and(la_loi_ket_noi) {
                    self.loi = None;
                }
                self.ket_qua_kiem_tra = Some(KetQuaKiemTra { ma, ket_qua, gio: gio_cua(std::time::SystemTime::now()) });
            }
        }
        if let Some(n) = &self.nhan_lo_chua_luu {
            if let Ok(ds) = n.try_recv() {
                self.nhan_lo_chua_luu = None;
                self.lo_chua_luu = Some(ds);
            }
        }
        if let Some(n) = &self.nhan_anh {
            let moi: Vec<(u32, Anh)> = n.try_iter().take(128).collect();
            for (so, a) in moi {
                self.anh.insert(so, a);
            }
        }
        if let Some(p) = &mut self.phong_to {
            p.nhan(ctx);
        }
        self.nhan_su_kien(ctx);
        if self.phien.is_some() {
            // Cập nhật tờ / phút và chấm nháy
            ctx.request_repaint_after(Duration::from_millis(250));
        }
    }

    fn nhan_su_kien(&mut self, _ctx: &egui::Context) {
        let Some(p) = &self.phien else { return };
        let sk: Vec<SuKien> = p.nhan.try_iter().collect();
        if sk.is_empty() {
            return;
        }
        let mut ket_thuc = false;
        for s in sk {
            match s {
                SuKien::Trang { so, tep, mat, ket_qua } => self.them_trang(so, &tep, mat, ket_qua),
                SuKien::HangDoi(n) => self.hang_doi = n,
                SuKien::CanhBao(c) => self.canh_bao = Some(c),
                SuKien::Loi(l) => {
                    self.loi = Some(l);
                    ket_thuc = true;
                }
                SuKien::Xong => ket_thuc = true,
            }
        }
        if ket_thuc {
            self.phien = None;
            self.da_bam_dung = false;
            self.hang_doi = 0;
        }
        if let Some(lo) = &mut self.lo {
            if let Err(e) = lo.ghi_neu_can(Instant::now(), ket_thuc) {
                self.canh_bao = Some(format!("Không ghi được thông tin lô tạm: {e}"));
            }
        }
    }

    fn them_trang(&mut self, so: u32, tep: &std::path::Path, mat: MatTrang, ket_qua: Result<super::loi::trang::KetQuaTrang, String>) {
        let Some(lo) = &mut self.lo else { return };
        let ten = tep.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if lo.trang.iter().any(|t| t.tep == ten) {
            return;
        }
        // Trang đã nằm trên đĩa dù ảnh nhỏ lỗi: vẫn giữ (loại nội dung) để không mất trang
        let (loai, anh) = match ket_qua {
            Ok(kq) => (LoaiMay::from(kq.loai), Some(kq.anh_nho)),
            Err(e) => {
                self.canh_bao = Some(format!("Không xử lý được ảnh trang {so}: {e}"));
                (LoaiMay::NoiDung, None)
            }
        };
        lo.them_trang(TrangLo::moi(ten, mat, loai, self.lan_nap));
        // Trang xử lý xong lệch thứ tự: xếp lại theo số file
        if lo.trang.len() > 1 && lo.trang[lo.trang.len() - 2].tep > lo.trang[lo.trang.len() - 1].tep {
            lo.trang.sort_by(|a, b| a.tep.cmp(&b.tep));
        }
        if let Some(a) = anh {
            self.anh.insert(so, a);
        }
        let bay_gio = Instant::now();
        self.luot.dau.get_or_insert(bay_gio);
        self.luot.cuoi = Some(bay_gio);
        self.luot.so_trang += 1;
    }

    /// Ảnh nhỏ của các trang chưa có (lô mở lại từ đĩa) tính ở luồng nền.
    fn nap_anh_lo_nen(&mut self, ctx: &egui::Context) {
        let Some(lo) = &self.lo else { return };
        let viec: Vec<(u32, PathBuf)> = lo.trang.iter().filter_map(|t| Some((so_tu_ten_tep(&t.tep)?, lo.duong_dan_trang(t)))).filter(|(so, _)| !self.anh.contains_key(so)).collect();
        if viec.is_empty() {
            return;
        }
        let (dpi, nguong, ctx) = (lo.ho_so.dpi, self.nguong, ctx.clone());
        let (gui, nhan) = channel();
        self.nhan_anh = Some(nhan);
        std::thread::spawn(move || {
            use rayon::prelude::*;
            let Ok(pool) = rayon::ThreadPoolBuilder::new().num_threads(2).build() else { return };
            pool.install(|| {
                viec.par_iter().for_each_with(gui, |g, (so, p)| {
                    if let Ok(kq) = xu_ly_trang(p, dpi, nguong) {
                        let _ = g.send((*so, kq.anh_nho));
                        ctx.request_repaint();
                    }
                });
            });
        });
    }

    // ---- Việc người dùng ----

    fn thiet_bi_chon(&self) -> Option<ThietBi> {
        let DsMay::Co(ds) = &self.ds_may else { return None };
        let ma = self.ho_so.get(self.chon).map(|h| h.thiet_bi.as_str()).unwrap_or_default();
        ds.iter().find(|t| !ma.is_empty() && t.ma == ma).or_else(|| ds.first()).cloned()
    }

    /// Mã máy đang chọn (theo hồ sơ, rơi về máy đầu danh sách).
    pub(crate) fn thiet_bi_chon_ma(&self) -> Option<String> {
        self.thiet_bi_chon().map(|t| t.ma)
    }

    /// Kết quả kiểm tra của máy đang chọn: (màu, chữ) cho dòng bên phải nút.
    pub(crate) fn ket_qua_kiem_tra_hien(&self) -> Option<(Color32, String)> {
        let kq = self.ket_qua_kiem_tra.as_ref().filter(|k| Some(&k.ma) == self.thiet_bi_chon_ma().as_ref())?;
        Some(match &kq.ket_qua {
            Ok(()) => (d1::XANH_LA, format!("Kết nối tốt · {}", kq.gio)),
            Err(l) => (d1::DO, l.chu()),
        })
    }

    /// Bấm Quét ở màn đầu: license → chỗ trống → lô mới → tiến trình con.
    pub(crate) fn bam_quet(&mut self, ctx: &egui::Context) {
        if !self.man_dau() || self.thiet_bi_chon().is_none() || self.dang_kiem_tra() {
            return;
        }
        match self.license.quyet_dinh(ChucNang::ScanCanon) {
            QuyetDinh::Cho => self.chay_sau_license(ctx),
            qd => self.hop_license = Some(HopLicense::moi(qd)),
        }
    }

    fn chay_sau_license(&mut self, ctx: &egui::Context) {
        if let Some(n) = lo::cho_trong(&self.goc) {
            if n < lo::CHO_TRONG_TOI_THIEU {
                self.bao(format!("Ổ đĩa chỉ còn {:.1} GB trống — cần ít nhất {} GB để quét.", n as f64 / (1u64 << 30) as f64, lo::CHO_TRONG_TOI_THIEU >> 30));
                return;
            }
        }
        let Some(ho_so) = self.ho_so.get(self.chon).cloned() else { return };
        match Lo::moi_trong(&self.goc, ho_so) {
            Ok(lo) => {
                self.dat_lai_man_quet();
                self.gio_lan.insert(1, gio_cua(std::time::SystemTime::now()));
                self.lo = Some(lo);
                self.khoi_dong_phien(ctx);
                if self.phien.is_none() && self.lo.as_ref().is_some_and(|l| l.trang.is_empty()) {
                    // Không chạy được tiến trình quét: không để lại lô rỗng
                    let loi = self.loi.take();
                    self.bo_lo_dang_mo();
                    if let Some(l) = loi {
                        self.bao(l.chu());
                    }
                }
            }
            Err(e) => self.bao(format!("Không tạo được lô tạm: {e}")),
        }
    }

    fn dat_lai_man_quet(&mut self) {
        self.anh.clear();
        self.luoi = Default::default();
        self.chon_trang = BoChon::default();
        self.tab = Tab::TatCa;
        self.loi = None;
        self.canh_bao = None;
        self.da_bam_dung = false;
        self.hang_doi = 0;
        self.luot = ThongKeLuot::default();
        self.gio_lan.clear();
        self.phong_to = None;
        self.hoan_tac.clear();
    }

    /// Bắt đầu một lần nạp giấy vào lô đang mở (lần đầu hoặc "Quét tiếp").
    pub(crate) fn khoi_dong_phien(&mut self, ctx: &egui::Context) {
        let (Some(may), Some(tb), Some(lo)) = (self.may.clone(), self.thiet_bi_chon(), &self.lo) else { return };
        let (ch, thu_muc, so_dau, lan) = (lo.ho_so.cau_hinh_quet(), lo.thu_muc.clone(), lo.so_ke_tiep(), lo.lan_nap_ke_tiep());
        let ctx2 = ctx.clone();
        let danh_thuc: Arc<dyn Fn() + Send + Sync> = Arc::new(move || ctx2.request_repaint());
        match PhienQuet::bat_dau(may, &tb, &ch, &thu_muc, so_dau, self.nguong, HanCho::default(), danh_thuc) {
            Ok(p) => {
                self.phien = Some(p);
                self.da_bam_dung = false;
                self.loi = None;
                self.canh_bao = None;
                self.lan_nap = lan;
                self.luot = ThongKeLuot::default();
                self.gio_lan.entry(lan).or_insert_with(|| gio_cua(std::time::SystemTime::now()));
                self.cho_trong = lo::cho_trong(&thu_muc);
            }
            Err(e) => self.loi = Some(e),
        }
    }

    pub(crate) fn bam_dung(&mut self) {
        if let Some(p) = &self.phien {
            p.tien_trinh.dung();
            self.da_bam_dung = true;
        }
    }

    /// Mở lại lô chưa lưu từ đĩa.
    pub(crate) fn mo_lai_lo(&mut self, thu_muc: &std::path::Path, ctx: &egui::Context) {
        match Lo::doc(thu_muc) {
            Ok(lo) => {
                self.dat_lai_man_quet();
                for t in &lo.trang {
                    if let std::collections::hash_map::Entry::Vacant(cho) = self.gio_lan.entry(t.lan_nap) {
                        if let Some(g) = std::fs::metadata(lo.duong_dan_trang(t)).and_then(|m| m.modified()).ok().map(gio_cua) {
                            cho.insert(g);
                        }
                    }
                }
                self.cho_trong = lo::cho_trong(&lo.thu_muc);
                self.lo = Some(lo);
                self.nap_anh_lo_nen(ctx);
            }
            Err(e) => self.bao(format!("Không mở lại được lô: {e}")),
        }
    }

    /// Bỏ lô đang mở: quay về màn đầu, xoá thư mục lô ở luồng nền.
    pub(crate) fn bo_lo_dang_mo(&mut self) {
        if let Some(lo) = self.lo.take() {
            self.xoa_nen(lo.thu_muc);
        }
        self.dat_lai_man_quet();
    }

    pub(crate) fn xoa_nen(&mut self, thu_muc: PathBuf) {
        let (gui, nhan) = channel();
        // Danh sách lô chưa lưu tải lại khi xoá xong
        self.nhan_lo_chua_luu = None;
        self.lo_chua_luu = Some(Vec::new());
        let goc = self.goc.clone();
        std::thread::spawn(move || {
            let _ = Lo::xoa(&thu_muc);
            let _ = gui.send(doc_lo_chua_luu(&goc));
        });
        self.nhan_lo_chua_luu = Some(nhan);
    }

    /// Hỏi trước khi bỏ lô có trang; lô rỗng bỏ luôn.
    pub(crate) fn hoi_bo_lo(&mut self, thu_muc: PathBuf, so_trang: usize, dang_mo: bool) {
        if so_trang == 0 && dang_mo {
            self.bo_lo_dang_mo();
        } else {
            self.hoi_bo = Some(HoiBo { thu_muc, so_trang, dang_mo });
        }
    }

    /// Số PDF sẽ ra nếu lưu ngay (theo hồ sơ của lô).
    pub(crate) fn so_pdf_se_ra(&self) -> usize {
        self.lo.as_ref().map_or(0, |lo| xuat::chia(lo, &lo.ho_so).len())
    }

    /// Đổi cách chia file của lô đang mở.
    pub(crate) fn dat_chia(&mut self, chia: ChiaFile) {
        if let Some(lo) = &mut self.lo {
            if lo.ho_so.chia != chia {
                lo.ho_so.chia = chia;
                lo.danh_dau_da_doi();
                let _ = lo.ghi_neu_can(Instant::now(), true);
            }
        }
    }

    // ---- Lưu PDF ----

    /// Bấm Lưu: còn trang nghi trắng chưa duyệt thì hỏi trước, không tự bỏ trang nào.
    pub(crate) fn mo_luu(&mut self) {
        let Some(lo) = &self.lo else { return };
        if self.phien.is_some() || self.xuat.is_some() || self.hop_luu.is_some() || self.hoi_nghi {
            return;
        }
        if lo.chua_xac_nhan() > 0 {
            self.hoi_nghi = true;
        } else {
            self.hop_luu = Some(hop_luu::HopLuu::tu_ho_so(&lo.ho_so));
        }
    }

    /// Xác nhận ở hộp Lưu: nhớ lựa chọn vào lô và hồ sơ, kiểm lượt license rồi xuất ở luồng nền.
    fn xac_nhan_luu(&mut self, ctx: &egui::Context) {
        let Some(h) = self.hop_luu.take() else { return };
        let Some(lo) = &mut self.lo else { return };
        let dich = h.thu_muc.trim().to_string();
        if let Err(e) = std::fs::create_dir_all(&dich) {
            self.hop_loi = Some(format!("Không tạo được thư mục {dich}: {e}"));
            self.hop_luu = Some(h);
            return;
        }
        lo.ho_so.thu_muc_dich = dich;
        lo.ho_so.tien_to = h.tien_to.trim().to_string();
        lo.ho_so.chia = h.chia;
        lo.ho_so.mo_boc_tach = h.mo_boc_tach;
        lo.danh_dau_da_doi();
        self.ghi_ho_so = true;
        self.bat_dau_xuat(ctx);
    }

    /// Hết lượt thì hiện hộp license ngay, không đợi tới lúc ghi.
    fn bat_dau_xuat(&mut self, ctx: &egui::Context) {
        match self.license.quyet_dinh(ChucNang::ScanCanon) {
            QuyetDinh::Cho => self.chay_xuat(ctx),
            qd => {
                self.cho_luu = true;
                self.hop_license = Some(HopLicense::moi(qd));
            }
        }
    }

    /// Mỗi PDF xin một lượt (`bat_dau`) trước khi ghi và báo xong sau khi ghi; việc chờ trạm nằm ở luồng xuất.
    fn chay_xuat(&mut self, ctx: &egui::Context) {
        let Some(lo) = &self.lo else { return };
        let ho_so = lo.ho_so.clone();
        let (kt1, kt2, ctx2) = (self.license.clone(), self.license.clone(), ctx.clone());
        let cap: xuat::CapLuot = Arc::new(move || kt1.bat_dau(ChucNang::ScanCanon));
        let xong: xuat::XongLuot = Arc::new(move |lan, ok| kt2.ket_thuc(lan, ok));
        let nen = xuat::xuat_nen(lo, &ho_so, cap, xong, Arc::new(move || ctx2.request_repaint()));
        self.xuat = Some(DangXuat { nen, tien_do: TienDoXuat { xong: 0, tong: 0 }, thu_muc: ho_so.thu_muc_dich });
    }

    fn nhan_xuat(&mut self, ctx: &egui::Context) {
        let Some(x) = &mut self.xuat else { return };
        let mut ket = None;
        for sk in x.nen.nhan.try_iter() {
            match sk {
                SuKienXuat::TienDo(t) => x.tien_do = t,
                SuKienXuat::Xong(kq) => ket = Some(kq),
            }
        }
        if ket.is_none() {
            ctx.request_repaint_after(Duration::from_millis(200));
        }
        if let Some(kq) = ket {
            self.ket_thuc_xuat(kq);
        }
    }

    fn ket_thuc_xuat(&mut self, kq: KetQuaXuat) {
        let Some(dang) = self.xuat.take() else { return };
        if !kq.da_ghi.is_empty() {
            self.gan_nhat = Some(MucGanDay::moi(crate::giao_dien::gan_day::ChucNang::ScanCanon, dang.thu_muc.clone(), kq.tinh_trang()));
        }
        let mo_bt = self.lo.as_ref().is_some_and(|l| l.ho_so.mo_boc_tach);
        let xoa = match &mut self.lo {
            Some(lo) => xuat::ap_ket_qua_vao_lo(lo, &kq),
            None => Ok(false),
        };
        let con_lai = self.lo.as_ref().map_or(0, |l| l.trang.len());
        match xoa {
            Err(e) => {
                self.hop_loi = Some(format!("Đã ghi {} PDF nhưng không cập nhật được lô tạm: {e}", kq.da_ghi.len()));
                return;
            }
            Ok(true) => {
                // Lô đã lưu hết và đã xoá: về màn đầu, danh sách lô chưa lưu đọc lại
                self.lo = None;
                self.dat_lai_man_quet();
                self.lo_chua_luu = None;
                self.nhan_lo_chua_luu = None;
                self.bao(format!("Đã lưu {} PDF ({} trang) vào {}", kq.da_ghi.len(), kq.so_trang, dang.thu_muc));
                if mo_bt && !kq.da_ghi.is_empty() {
                    self.mo_boc_tach = Some((PathBuf::from(&dang.thu_muc), kq.da_ghi.clone()));
                }
                return;
            }
            Ok(false) => {}
        }
        // Dừng giữa chừng: các PDF đã ghi giữ nguyên, lô tạm còn phần chưa lưu
        let da = if kq.da_ghi.is_empty() { String::new() } else { format!("Đã lưu {} PDF; ", kq.da_ghi.len()) };
        if let Some(qd) = kq.dung_vi {
            self.cho_luu = true;
            self.hop_license = Some(HopLicense::moi(qd));
            self.bao(format!("{da}còn {con_lai} trang chưa lưu."));
        } else if kq.loi.as_deref() == Some(DA_DUNG) {
            self.bao(format!("{da}đã dừng lưu, còn {con_lai} trang trong lô."));
        } else if let Some(e) = kq.loi {
            self.hop_loi = Some(format!("{da}không lưu tiếp được: {e}. Còn {con_lai} trang trong lô."));
        }
    }

    fn ve_hop_luu(&mut self, ctx: &egui::Context) {
        use crate::giao_dien::khung_hop as kh;
        if self.hoi_nghi {
            let (chua, chac) = self.lo.as_ref().map_or((0, 0), |l| (l.chua_xac_nhan(), l.chac_trang_chua_xac_nhan()));
            match hop_luu::hop_hoi_nghi(ctx, chac, chua.saturating_sub(chac)) {
                hop_luu::LuaChonNghi::Mo => {}
                hop_luu::LuaChonNghi::Huy => self.hoi_nghi = false,
                hop_luu::LuaChonNghi::Xem => {
                    self.hoi_nghi = false;
                    self.tab = Tab::NghiTrang;
                }
                hop_luu::LuaChonNghi::GiuHet => {
                    self.hoi_nghi = false;
                    self.lam_duyet(duyet::ViecDuyet::GiuHet);
                    self.mo_luu();
                }
                hop_luu::LuaChonNghi::BoHet => {
                    self.hoi_nghi = false;
                    self.lam_duyet(duyet::ViecDuyet::BoHet);
                    self.mo_luu();
                }
            }
        }
        if let Some(h) = &mut self.hop_luu {
            let (tt, luot) = (self.lo.as_ref().map(hop_luu::tom_tat).unwrap_or_default(), self.license.luot());
            match h.ve(ctx, &tt, luot) {
                hop_luu::KetQuaLuu::Mo => {}
                hop_luu::KetQuaLuu::Huy => self.hop_luu = None,
                hop_luu::KetQuaLuu::Luu => self.xac_nhan_luu(ctx),
            }
        }
        if let Some(x) = &self.xuat {
            let (xong, tong) = (x.tien_do.xong, x.tien_do.tong);
            let mut huy = false;
            kh::hop(ctx, "sc_dang_luu", 380.0, "Đang lưu PDF", |ui| {
                egui::Frame::new().inner_margin(egui::Margin::symmetric(16, 14)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().item_spacing.y = 8.0;
                    ui.label(egui::RichText::new(format!("Đã ghi {xong} / {tong} PDF")).size(13.0).color(MD_CHU));
                    ui.add(egui::ProgressBar::new(if tong == 0 { 0.0 } else { xong as f32 / tong as f32 }).desired_height(8.0));
                });
                kh::chan(ui, |ui| {
                    if ui.add(kh::nut_chan("Dừng lưu")).clicked() {
                        huy = true;
                    }
                });
            });
            if huy {
                x.nen.huy();
            }
        }
        if let Some(e) = self.hop_loi.clone() {
            let mut dong = false;
            let ph = kh::hop(ctx, "sc_hop_loi", 440.0, "Không lưu được", |ui| {
                egui::Frame::new().inner_margin(egui::Margin::symmetric(16, 14)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.add(egui::Label::new(egui::RichText::new(&e).size(13.0).color(MD_CHU)).wrap());
                });
                kh::chan(ui, |ui| {
                    if ui.add(kh::nut_chan("Đóng")).clicked() {
                        dong = true;
                    }
                });
            });
            if dong || ph.should_close() {
                self.hop_loi = None;
            }
        }
    }

    // ---- Hộp thoại ----

    fn ve_hop(&mut self, ctx: &egui::Context) {
        if let Some(h) = &mut self.hop_license {
            match h.ve(ctx, &self.license) {
                KetQuaHop::Mo => {}
                KetQuaHop::Dong => {
                    self.hop_license = None;
                    self.cho_luu = false;
                }
                KetQuaHop::DuocChay => {
                    self.hop_license = None;
                    if std::mem::take(&mut self.cho_luu) {
                        self.chay_xuat(ctx);
                    } else {
                        self.chay_sau_license(ctx);
                    }
                }
            }
        }
        if let Some(h) = self.hoi_bo.clone() {
            use crate::giao_dien::khung_hop as kh;
            let mut quyet = None;
            let ph = kh::hop(ctx, "sc_hoi_bo", 420.0, "Bỏ lô này?", |ui| {
                egui::Frame::new().inner_margin(egui::Margin::symmetric(16, 14)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.add(egui::Label::new(egui::RichText::new(format!("Lô có {} trang chưa lưu sẽ bị xoá khỏi máy. Không thể khôi phục.", h.so_trang)).size(13.0).color(MD_CHU)).wrap());
                });
                kh::chan(ui, |ui| {
                    if ui.add(egui::Button::new(egui::RichText::new("Bỏ lô").size(12.0).color(Color32::WHITE)).fill(Color32::from_rgb(0xb9, 0x1c, 0x1c)).min_size(egui::vec2(64.0, 24.0))).clicked() {
                        quyet = Some(true);
                    }
                    if ui.add(kh::nut_chan("Huỷ")).clicked() {
                        quyet = Some(false);
                    }
                });
            });
            if ph.should_close() && quyet.is_none() {
                quyet = Some(false);
            }
            match quyet {
                Some(true) => {
                    self.hoi_bo = None;
                    if h.dang_mo {
                        self.bo_lo_dang_mo();
                    } else {
                        self.xoa_nen(h.thu_muc);
                    }
                }
                Some(false) => self.hoi_bo = None,
                None => {}
            }
        }
        if let Some(p) = &mut self.phong_to {
            let tt = self.lo.as_ref().map(|lo| (lo.thu_muc.clone(), lo.trang.iter().filter_map(|t| so_tu_ten_tep(&t.tep)).collect::<Vec<u32>>()));
            if let Some(tt) = tt {
                if p.ve(ctx, &tt.0, &tt.1) {
                    self.phong_to = None;
                }
            } else {
                self.phong_to = None;
            }
        }
    }

    fn ve_thong_bao(&mut self, ctx: &egui::Context) {
        let Some((chu, luc)) = &self.thong_bao else { return };
        if luc.elapsed() > Duration::from_secs(5) {
            self.thong_bao = None;
            return;
        }
        ctx.request_repaint_after(Duration::from_millis(500));
        egui::Area::new(egui::Id::NULL.with("sc_thong_bao")).anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, -64.0)).order(egui::Order::Foreground).show(ctx, |ui| {
            egui::Frame::new().fill(Color32::from_rgb(0x1f, 0x29, 0x37)).corner_radius(4).inner_margin(egui::Margin::symmetric(14, 7)).show(ui, |ui| {
                ui.label(egui::RichText::new(chu.as_str()).size(12.0).color(Color32::WHITE));
            });
        });
    }

    // ---- Màn đầu ----

    fn ve_man_dau(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        // F5 = Quét (khi không gõ vào ô chữ nào)
        if self.may.is_some() && self.hop_license.is_none() && !ctx.text_edit_focused() && ctx.input(|i| i.key_pressed(egui::Key::F5)) {
            self.bam_quet(&ctx);
        }
        let bam = man_dau::ve_voi(ui, &man_dau::SCAN_CANON, Some(&mut d1::D1 { man: self }), None);
        if let Some(BamManDau::Lenh(NUT_QUET)) = bam {
            self.bam_quet(&ctx);
        }
    }

    pub(crate) fn ten_may(&self) -> Option<&str> {
        match &self.ds_may {
            DsMay::Co(ds) => self.thiet_bi_chon().and_then(|t| ds.iter().find(|x| x.ma == t.ma)).map(|t| t.ten.as_str()),
            _ => None,
        }
    }
}

pub(crate) fn la_loi_ket_noi(l: &LoiQuet) -> bool {
    matches!(l, LoiQuet::MatKetNoi | LoiQuet::Treo | LoiQuet::KhongThayMay | LoiQuet::KhongCoDsm)
}

/// Đặt trạng thái cho chụp màn hình và kiểm thử ngoài module.
#[cfg(test)]
impl ManScanCanon {
    pub(crate) fn thu_dat_loi(&mut self, l: LoiQuet) {
        self.loi = Some(l);
    }

    pub(crate) fn thu_chon_tab_nghi(&mut self) {
        self.tab = Tab::NghiTrang;
    }

    pub(crate) fn thu_dat_scanimage(&mut self, duong_dan: &str) {
        self.duong_scanimage = Some(PathBuf::from(duong_dan));
    }

    pub(crate) fn thu_so_trang(&self) -> usize {
        self.lo.as_ref().map_or(0, |l| l.trang.len())
    }

    pub(crate) fn thu_phien_dang_chay(&self) -> bool {
        self.phien.is_some()
    }

    pub(crate) fn thu_san_sang_may(&self) -> bool {
        matches!(self.ds_may, DsMay::Co(_) | DsMay::Loi(_))
    }

    pub(crate) fn thu_san_sang(&self) -> bool {
        matches!(self.ds_may, DsMay::Co(_) | DsMay::Loi(_)) && self.lo_chua_luu.is_some()
    }

    pub(crate) fn thu_chon_trang(&mut self, so: &[u32]) {
        self.chon_trang.bo_het();
        for (i, s) in so.iter().enumerate() {
            let phu = crate::giao_dien::bo_chon::PhimPhu { ctrl: i > 0, shift: false };
            self.chon_trang.nhan(Some(*s), phu, so);
        }
    }

    pub(crate) fn thu_bo_het_va_mo_luu(&mut self) {
        self.hoi_nghi = false;
        self.lam_duyet(duyet::ViecDuyet::BoHet);
        self.mo_luu();
    }
}
