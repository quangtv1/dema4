//! Vùng giữa của màn làm việc: xem trang PDF và đặt khung chữ ký (kéo, đổi cỡ, các vị trí có sẵn, trang nào, áp cho
//! mọi file hay riêng file này). Khung riêng từng file chỉ giữ trong bộ nhớ của thư mục đang mở; vị trí theo mẫu
//! nằm trong cấu hình (`ky_so.mau`).

pub(crate) mod khung;
mod trang;
#[cfg(test)]
pub(crate) mod tests;

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};

use eframe::egui::{self, Color32, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, TextureHandle, TextureOptions, Vec2};

use self::khung::{Goc, HinhChuNhat};
use self::trang::{NenXem, Tin, ViTriChu, Yeu};
use super::kieu::{self, font};
use super::MucFile;
use crate::chuc_nang::ky_so::core::cau_hinh::{CauHinhKySo, PagePick, SignKind, SignatureMode};
use crate::chuc_nang::ky_so::core::lo::bo_tri_file::{khoi_anh_pt, khung_theo_mau};
use crate::chuc_nang::ky_so::core::pdf::doc::Rect as RectPdf;
use crate::chuc_nang::ky_so::core::pdf::hinh_hoc::{page_scale, to_placement, Placement};

/// Dòng chữ làm mốc cho vị trí "Dưới chữ …".
const CHU_MOC: &str = "CHỦ TỊCH";
const PT_PER_MM: f64 = 72.0 / 25.4;
const CAO_DAU: f32 = 34.0;
const RONG_NHO: f32 = 112.0;
/// Cột ảnh nhỏ khi vùng giữa hẹp.
const RONG_NHO_HEP: f32 = 92.0;
/// Cạnh dài ảnh trang lớn (điểm ảnh).
const CANH_TRANG: u32 = 1400;
/// Số trang tối đa có ảnh nhỏ; file dài hơn vẫn chọn trang bằng ô số / phím mũi tên.
const NHO_TOI_DA: u32 = 120;

/// Vị trí đang chọn ở ô "Vị trí".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ViTriChon {
    TheoMau,
    GocPhai,
    GocTrai,
    DuoiChu,
    TuyChinh,
}

/// Trang đặt chữ ký của các vị trí có sẵn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ChonTrang {
    Cuoi,
    Dau,
    Moi,
    So(u32),
}

/// Phạm vi áp của vị trí vừa đặt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ApCho {
    MoiFile,
    RiengFile,
}

/// Dữ liệu màn truyền cho mỗi lần vẽ.
pub(crate) struct DauVao<'a> {
    pub(crate) cfg: &'a mut CauHinhKySo,
    pub(crate) ds: &'a [MucFile],
    pub(crate) xem: Option<usize>,
    pub(crate) ho_ten: &'a str,
    pub(crate) khoa: bool,
}

/// Điều vùng xem trang báo lại cho màn.
#[derive(Default)]
pub(super) struct KetQua {
    pub cfg_doi: bool,
    pub toast: Option<String>,
}

struct Keo {
    chi_so: usize,
    goc: Option<Goc>,
    ban_dau: Placement,
    tong: Vec2,
}

struct TimChuDangChay {
    nhan: Receiver<(PathBuf, Option<Placement>)>,
    khong_thay: usize,
    thay: usize,
}

/// Trạng thái vùng xem trang.
pub(crate) struct ViTri {
    file: Option<PathBuf>,
    nen: Option<NenXem>,
    kich: Vec<(f64, f64)>,
    loi: Option<String>,
    trang: u32,
    lon: Option<(u32, TextureHandle)>,
    lon_da_yeu_cau: Option<u32>,
    nho: HashMap<u32, TextureHandle>,
    chon: Option<usize>,
    /// Khung riêng từng file, chỉ trong bộ nhớ.
    pub(crate) rieng: HashMap<PathBuf, Vec<Placement>>,
    /// Khung chung cho các file không có khung riêng; `None` = theo mẫu của cấu hình.
    pub(crate) chung: Option<Vec<Placement>>,
    pub(crate) ap_cho: ApCho,
    pub(crate) trang_chon: ChonTrang,
    pub(crate) vi_tri_chon: ViTriChon,
    tim_chu: Option<TimChuDangChay>,
    keo: Option<Keo>,
    diem_menu: Option<Pos2>,
    /// Mới mở file: nhảy tới trang có khung chữ ký đầu tiên khi đã biết số trang.
    chua_nhay: bool,
}

/// Mục của thanh đầu.
#[derive(Clone, Copy)]
enum Muc {
    Ten,
    ViTri,
    Trang,
    ApCho,
    Mau,
    TrangThai,
}

/// Vị trí các mục của thanh đầu: (mục, hàng, x trong hàng, bề rộng) và chiều cao tổng.
struct BoTriDau {
    muc: Vec<(Muc, usize, f32, f32)>,
    cao: f32,
    le: f32,
    ten_ngan: String,
    ten: String,
}

const CAO_HANG: f32 = 26.0;
const KHOANG: f32 = 6.0;
const KHOANG_MUC: f32 = 14.0;
const RONG_O_VI_TRI: f32 = 172.0;
const RONG_O_TRANG: f32 = 104.0;
const RONG_O_AP: f32 = 104.0;

fn ten_ngan(ten: &str) -> String {
    if ten.chars().count() > 22 {
        format!("{}…", ten.chars().take(21).collect::<String>())
    } else {
        ten.to_owned()
    }
}

impl Default for ViTri {
    fn default() -> Self {
        Self {
            file: None,
            nen: None,
            kich: Vec::new(),
            loi: None,
            trang: 1,
            lon: None,
            lon_da_yeu_cau: None,
            nho: HashMap::new(),
            chon: None,
            rieng: HashMap::new(),
            chung: None,
            ap_cho: ApCho::MoiFile,
            trang_chon: ChonTrang::Cuoi,
            vi_tri_chon: ViTriChon::TheoMau,
            tim_chu: None,
            keo: None,
            diem_menu: None,
            chua_nhay: true,
        }
    }
}

fn rect_man(r: &HinhChuNhat) -> Rect {
    Rect::from_min_size(egui::pos2(r.x as f32, r.y as f32), egui::vec2(r.rong as f32, r.cao as f32))
}

fn hcn(r: Rect) -> HinhChuNhat {
    HinhChuNhat { x: f64::from(r.left()), y: f64::from(r.top()), rong: f64::from(r.width()), cao: f64::from(r.height()) }
}

fn khung_pdf(k: (f64, f64)) -> RectPdf {
    RectPdf::new(0.0, 0.0, k.0, k.1)
}

/// Cỡ khối chữ ký theo tỉ lệ trang `kich` (pt) với cấu hình hiện tại.
fn co_ti_le(cfg: &CauHinhKySo, kich: (f64, f64)) -> (f64, f64) {
    let che_do = cfg.hien_thi_hieu_luc();
    let (bw, bh) = khoi_anh_pt(cfg, che_do);
    let d = khung_pdf(kich);
    let he_so = cfg.mau_cho(crate::chuc_nang::ky_so::core::pdf::hinh_hoc::paper_of(&d), d.width > d.height).scale;
    let s = page_scale(&d) * f64::from(he_so) / 100.0;
    (bw * s / kich.0, bh * s / kich.1)
}

/// Khung ngay dưới dòng chữ đã tìm thấy, theo cỡ khối của cấu hình.
pub(crate) fn dat_duoi_chu(chu: &ViTriChu, cfg: &CauHinhKySo) -> Placement {
    let (w, h) = co_ti_le(cfg, chu.kich);
    let (x0, y0, x1, y1) = chu.hop;
    let (pw, ph) = chu.kich;
    khung::duoi_chu(chu.trang, (x0 / pw, y0 / ph, x1 / pw, y1 / ph), w, h, 4.0 / ph)
}

fn trang_trong(p: ChonTrang, so_trang: u32) -> Vec<u32> {
    match p {
        ChonTrang::Cuoi => vec![so_trang],
        ChonTrang::Dau => vec![1],
        ChonTrang::Moi => (1..=so_trang).collect(),
        ChonTrang::So(k) => vec![k.clamp(1, so_trang)],
    }
}

impl ViTri {
    /// Bỏ mọi trạng thái khi đóng / mở thư mục khác.
    pub(super) fn dat_lai(&mut self) {
        *self = Self::default();
    }

    /// Khung riêng / chung gửi cho lô, theo từng file.
    pub(super) fn yeu_cau_cho(&self, files: &[PathBuf]) -> HashMap<PathBuf, Vec<Placement>> {
        files.iter().filter_map(|f| self.rieng.get(f).or(self.chung.as_ref()).map(|v| (f.clone(), v.clone()))).collect()
    }

    /// Test: ảnh trang lớn của trang `so` đã về.
    #[cfg(test)]
    pub(crate) fn lon_da_co(&self, so: u32) -> bool {
        self.lon.as_ref().is_some_and(|l| l.0 == so)
    }

    #[cfg(test)]
    pub(crate) fn trang_dang_xem(&self) -> u32 {
        self.trang
    }

    pub(crate) fn so_trang(&self) -> u32 {
        self.kich.len() as u32
    }

    /// Khung đang áp cho file: riêng, chung, hoặc theo mẫu của cấu hình.
    pub(crate) fn khung_hien(&self, cfg: &CauHinhKySo, file: &Path) -> Vec<Placement> {
        if let Some(v) = self.rieng.get(file).or(self.chung.as_ref()) {
            let n = self.so_trang();
            return v.iter().map(|p| Placement { page: p.page_in(n.max(1)), ..*p }).collect();
        }
        let n = self.so_trang();
        let Some(d1) = self.kich.first().map(|k| khung_pdf(*k)) else { return Vec::new() };
        (1..=n)
            .filter_map(|t| {
                let d = khung_pdf(self.kich[t as usize - 1]);
                khung_theo_mau(cfg, &d1, &d, t, n).map(|r| to_placement(&d, t, &r))
            })
            .collect()
    }

    /// Ghi danh sách khung theo phạm vi áp. Danh sách rỗng = bỏ khung riêng, về mẫu.
    fn luu(&mut self, file: &Path, ds: Vec<Placement>) {
        match self.ap_cho {
            ApCho::RiengFile => {
                if ds.is_empty() {
                    self.rieng.remove(file);
                } else {
                    self.rieng.insert(file.to_owned(), ds);
                }
            }
            ApCho::MoiFile => {
                let n = self.so_trang();
                let cuoi = self.trang_chon == ChonTrang::Cuoi;
                self.rieng.remove(file);
                self.chung = (!ds.is_empty()).then(|| ds.into_iter().map(|p| if cuoi && p.page == n { Placement { page: 0, ..p } } else { p }).collect());
            }
        }
        self.vi_tri_chon = ViTriChon::TuyChinh;
    }

    fn dat_khung(&mut self, cfg: &CauHinhKySo, file: &Path, chi_so: usize, moi: Placement) {
        let mut ds = self.khung_hien(cfg, file);
        if let Some(k) = ds.get_mut(chi_so) {
            *k = moi;
            self.luu(file, ds);
        }
    }

    /// Xoá một khung; khung cuối cùng của file không xoá được (file phải có ít nhất một khung) và trả lời báo.
    fn xoa_khung(&mut self, cfg: &CauHinhKySo, file: &Path, chi_so: usize) -> Option<String> {
        let mut ds = self.khung_hien(cfg, file);
        if chi_so >= ds.len() {
            return None;
        }
        if ds.len() == 1 {
            return Some("Cần ít nhất một khung chữ ký. Kéo khung đến chỗ khác, hoặc chọn Ẩn ở kiểu hiển thị.".into());
        }
        ds.remove(chi_so);
        self.luu(file, ds);
        self.chon = None;
        None
    }

    /// Thêm khung giống khung `chi_so` vào mọi trang chưa có khung ở đúng chỗ đó.
    pub(super) fn sao_moi_trang(&mut self, cfg: &CauHinhKySo, file: &Path, chi_so: usize) {
        let mut ds = self.khung_hien(cfg, file);
        let Some(mau) = ds.get(chi_so).copied() else { return };
        for t in 1..=self.so_trang() {
            if !ds.iter().any(|p| p.page == t && (p.x_ratio - mau.x_ratio).abs() < 1e-6 && (p.y_ratio - mau.y_ratio).abs() < 1e-6) {
                ds.push(khung::ep_vao_trang(&Placement { page: t, ..mau }));
            }
        }
        self.luu(file, ds);
    }

    fn them_khung(&mut self, cfg: &CauHinhKySo, file: &Path, tai: (f64, f64)) {
        let Some(&kich) = self.kich.get(self.trang as usize - 1) else { return };
        let (w, h) = co_ti_le(cfg, kich);
        let mut ds = self.khung_hien(cfg, file);
        ds.push(khung::ep_vao_trang(&Placement { page: self.trang, x_ratio: tai.0 - w / 2.0, y_ratio: tai.1 - h / 2.0, width_ratio: w, height_ratio: h }));
        self.chon = Some(ds.len() - 1);
        self.luu(file, ds);
    }

    /// Về vị trí mẫu của cấu hình: bỏ khung riêng của file (hoặc của mọi file) và khung chung.
    fn ve_mau(&mut self, file: &Path) {
        match self.ap_cho {
            ApCho::RiengFile => {
                self.rieng.remove(file);
            }
            ApCho::MoiFile => {
                self.rieng.clear();
                self.chung = None;
            }
        }
        self.chon = None;
        self.vi_tri_chon = ViTriChon::TheoMau;
    }

    /// Đặt vị trí có sẵn ở góc dưới. Mọi file + trang cuối / đầu / mọi trang = sửa mẫu của cấu hình; còn lại là khung.
    pub(crate) fn ap_goc(&mut self, vao: &mut DauVao, file: &Path, phai: bool) -> bool {
        let che = if phai { ViTriChon::GocPhai } else { ViTriChon::GocTrai };
        if self.ap_cho == ApCho::MoiFile && !matches!(self.trang_chon, ChonTrang::So(_)) {
            let trang = match self.trang_chon {
                ChonTrang::Dau => PagePick::First,
                ChonTrang::Moi => PagePick::All,
                _ => PagePick::Last,
            };
            for m in &mut vao.cfg.mau {
                m.anchor = if phai { crate::chuc_nang::ky_so::core::pdf::hinh_hoc::Anchor::Br } else { crate::chuc_nang::ky_so::core::pdf::hinh_hoc::Anchor::Bl };
                m.page = trang;
            }
            self.chung = None;
            self.vi_tri_chon = che;
            return true;
        }
        let n = self.so_trang();
        let mut ds = Vec::new();
        for t in trang_trong(self.trang_chon, n) {
            let k = self.kich[t as usize - 1];
            let (w, h) = co_ti_le(vao.cfg, k);
            let d = khung_pdf(k);
            let mau = vao.cfg.mau_cho(crate::chuc_nang::ky_so::core::pdf::hinh_hoc::paper_of(&d), d.width > d.height);
            let le = (mau.margin_mm.x * PT_PER_MM / k.0, mau.margin_mm.y * PT_PER_MM / k.1);
            ds.push(khung::goc_duoi(t, w, h, phai, le));
        }
        self.luu(file, ds);
        self.vi_tri_chon = che;
        false
    }

    /// Tìm dòng chữ mốc ở luồng nền cho file này hoặc mọi file, rồi đặt khung dưới dòng đó.
    fn bat_dau_tim_chu(&mut self, vao: &DauVao, file: &Path) {
        let files: Vec<PathBuf> = if self.ap_cho == ApCho::RiengFile { vec![file.to_owned()] } else { vao.ds.iter().filter(|m| !m.f.khong_doc_duoc).map(|m| m.f.duong_dan.clone()).collect() };
        let cfg = vao.cfg.clone();
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            for f in files {
                let kq = trang::tim_chu(&f, CHU_MOC).ok().flatten().map(|c| dat_duoi_chu(&c, &cfg));
                if tx.send((f, kq)).is_err() {
                    return;
                }
            }
        });
        self.tim_chu = Some(TimChuDangChay { nhan: rx, khong_thay: 0, thay: 0 });
    }

    fn nhan_tim_chu(&mut self, ctx: &egui::Context) -> Option<String> {
        let t = self.tim_chu.as_mut()?;
        let mut xong = false;
        loop {
            match t.nhan.try_recv() {
                Ok((f, Some(p))) => {
                    t.thay += 1;
                    self.rieng.insert(f, vec![p]);
                    self.vi_tri_chon = ViTriChon::DuoiChu;
                }
                Ok((_, None)) => t.khong_thay += 1,
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => {
                    xong = true;
                    break;
                }
            }
        }
        if !xong {
            ctx.request_repaint_after(std::time::Duration::from_millis(80));
            return None;
        }
        let t = self.tim_chu.take()?;
        (t.khong_thay > 0).then(|| format!("{} file không thấy chữ “{CHU_MOC}”, giữ vị trí hiện có", t.khong_thay))
    }

    /// Mở file đang chọn ở danh sách; trả `true` khi file đổi.
    fn chon_file(&mut self, ctx: &egui::Context, file: Option<&Path>, cfg: &CauHinhKySo) {
        if self.file.as_deref() == file {
            return;
        }
        self.file = file.map(Path::to_owned);
        self.nen = file.map(|f| NenXem::mo(f.to_owned(), ctx.clone()));
        self.kich.clear();
        self.loi = None;
        self.trang = 1;
        self.lon = None;
        self.lon_da_yeu_cau = None;
        self.nho.clear();
        self.chon = None;
        self.keo = None;
        self.chua_nhay = true;
        let co_rieng = file.is_some_and(|f| self.rieng.contains_key(f)) || self.chung.is_some();
        self.vi_tri_chon = if co_rieng { ViTriChon::TuyChinh } else { ViTriChon::TheoMau };
        let mau_trang = match (cfg.kieu, cfg.mau.first().map(|m| m.page)) {
            (SignKind::Initial, _) | (_, Some(PagePick::All)) => ChonTrang::Moi,
            (_, Some(PagePick::First)) => ChonTrang::Dau,
            _ => ChonTrang::Cuoi,
        };
        if !co_rieng {
            self.trang_chon = mau_trang;
        }
    }

    fn nhan_tin(&mut self, ctx: &egui::Context) {
        let Some(nen) = &self.nen else { return };
        while let Ok(t) = nen.nhan.try_recv() {
            match t {
                Tin::Mo(Ok(k)) => {
                    let n = (k.len() as u32).min(NHO_TOI_DA);
                    self.kich = k;
                    for so in 1..=n {
                        let _ = nen.gui.send(Yeu::Nho { so });
                    }
                }
                Tin::Mo(Err(e)) => self.loi = Some(e),
                Tin::Trang { so, anh } => self.lon = Some((so, ctx.load_texture(format!("ks_trang_{so}"), anh, TextureOptions::LINEAR))),
                Tin::Nho { so, anh } => {
                    self.nho.insert(so, ctx.load_texture(format!("ks_nho_{so}"), anh, TextureOptions::LINEAR));
                }
                Tin::Loi { so, loi } if so == self.trang => self.loi = Some(loi),
                Tin::Loi { .. } => {}
            }
        }
        if !self.kich.is_empty() && self.lon.as_ref().map(|l| l.0) != Some(self.trang) && self.lon_da_yeu_cau != Some(self.trang) {
            let _ = nen.gui.send(Yeu::Trang { so: self.trang, canh_dai: CANH_TRANG });
            self.lon_da_yeu_cau = Some(self.trang);
        }
    }

    /// Vẽ vùng xem trang.
    pub(super) fn ve(&mut self, ui: &mut egui::Ui, vao: &mut DauVao) -> KetQua {
        let ctx = ui.ctx().clone();
        let mut kq = KetQua::default();
        let file = vao.xem.and_then(|i| vao.ds.get(i)).map(|m| m.f.duong_dan.clone());
        self.chon_file(&ctx, file.as_deref(), vao.cfg);
        self.nhan_tin(&ctx);
        if self.chua_nhay && !self.kich.is_empty() {
            self.chua_nhay = false;
            if let Some(f) = &file {
                if let Some(p) = self.khung_hien(vao.cfg, f).iter().map(|p| p.page).min() {
                    self.trang = p.clamp(1, self.so_trang());
                }
            }
        }
        kq.toast = self.nhan_tim_chu(&ctx);
        let tong = ui.max_rect();
        let bo_tri = file.as_ref().map(|_| self.bo_tri_thanh_dau(ui, vao, tong.width()));
        let cao_dau = bo_tri.as_ref().map_or(CAO_DAU, |b| b.cao);
        let (r_dau, r_duoi) = (Rect::from_min_max(tong.min, egui::pos2(tong.right(), tong.top() + cao_dau)), Rect::from_min_max(egui::pos2(tong.left(), tong.top() + cao_dau), tong.max));
        ui.painter().rect_filled(r_dau, 0.0, Color32::WHITE);
        ui.painter().hline(r_dau.x_range(), r_dau.bottom() - 0.5, Stroke::new(1.0, kieu::VIEN_KHUNG));
        let Some(file) = file else {
            ui.scope_builder(egui::UiBuilder::new().max_rect(r_duoi), |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space((ui.available_height() / 2.0 - 20.0).max(20.0));
                    ui.label(RichText::new("Chọn một file ở danh sách để xem trang và đặt chữ ký.").font(font(12.5, false)).color(kieu::CHU_PHU));
                });
            });
            return kq;
        };
        if let Some(b) = &bo_tri {
            self.thanh_dau(ui, r_dau, b, vao, &file, &mut kq);
        }
        if let Some(l) = self.loi.clone().filter(|_| self.kich.is_empty()) {
            ui.scope_builder(egui::UiBuilder::new().max_rect(r_duoi), |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space((ui.available_height() / 2.0 - 30.0).max(20.0));
                    ui.label(RichText::new("Không xem được file này").font(font(13.0, true)).color(kieu::DO));
                    ui.label(RichText::new(l).font(font(12.0, false)).color(kieu::CHU_PHU));
                });
            });
            return kq;
        }
        let rong_nho = if r_duoi.width() < 420.0 { RONG_NHO_HEP } else { RONG_NHO };
        let r_nho = Rect::from_min_size(r_duoi.min, egui::vec2(rong_nho, r_duoi.height()));
        let r_trang = Rect::from_min_max(egui::pos2(r_nho.right(), r_duoi.top()), r_duoi.max);
        self.cot_nho(ui, r_nho, vao, &file);
        self.vung_trang(ui, r_trang, vao, &file, &mut kq);
        self.phim_tat(&ctx, vao, &file, &mut kq);
        kq
    }

    fn phim_tat(&mut self, ctx: &egui::Context, vao: &DauVao, file: &Path, kq: &mut KetQua) {
        if vao.khoa || ctx.text_edit_focused() || self.kich.is_empty() || egui::Popup::is_any_open(ctx) {
            return;
        }
        let (trai, phai, xoa, esc) = ctx.input(|i| (i.key_pressed(egui::Key::ArrowLeft), i.key_pressed(egui::Key::ArrowRight), i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace), i.key_pressed(egui::Key::Escape)));
        if trai && self.trang > 1 {
            self.trang -= 1;
        }
        if phai && self.trang < self.so_trang() {
            self.trang += 1;
        }
        if xoa {
            if let Some(c) = self.chon {
                kq.toast = self.xoa_khung(vao.cfg, file, c).or(kq.toast.take());
            }
        }
        if esc {
            self.chon = None;
        }
    }

    /// Xếp các mục của thanh đầu vào các hàng theo bề rộng có sẵn, rồi suy ra chiều cao thanh. Mục không vừa hàng
    /// hiện tại xuống hàng mới nên không điều khiển nào bị cắt hay trượt ra ngoài vùng giữa.
    fn bo_tri_thanh_dau(&self, ui: &egui::Ui, vao: &DauVao, rong: f32) -> BoTriDau {
        let do_rong = |chu: &str, co: f32, dam: bool| ui.painter().layout_no_wrap(chu.to_owned(), font(co, dam), kieu::CHU).size().x;
        let le = 8.0;
        let n = self.so_trang();
        let ten = self.file.as_deref().and_then(Path::file_name).map(|t| t.to_string_lossy().into_owned()).unwrap_or_default();
        let ten_ngan = ten_ngan(&ten);
        let w_trang = do_rong(&format!("Trang {}/{}", self.trang.min(n.max(1)), n.max(1)), 12.0, false);
        let khoang = KHOANG;
        let (w_vt, w_t, w_ap) = (do_rong("Vị trí", 11.5, false), do_rong("Trang", 11.5, false), do_rong("Áp cho", 11.5, false));
        let w_so = if matches!(self.trang_chon, ChonTrang::So(_)) { khoang + 56.0 } else { 0.0 };
        let w_nut = 12.0 + do_rong("Về vị trí mẫu", 12.5, false) + 12.0;
        let w_tt = if vao.cfg.hien_thi_hieu_luc() == SignatureMode::Hidden {
            Some(do_rong("Kiểu hiển thị đang là Ẩn: không có khung chữ ký.", 12.0, false))
        } else if self.tim_chu.is_some() {
            Some(do_rong(&format!("Đang tìm chữ “{CHU_MOC}”…"), 12.0, false))
        } else {
            None
        };
        // Tên file nhường chỗ: tối đa nửa hàng
        let w_ten = do_rong(&ten_ngan, 12.5, true).min((rong - 2.0 * le) * 0.5);
        let rong_hang = (rong - 2.0 * le).max(100.0);
        let mut muc = vec![
            (Muc::Ten, w_ten + khoang + w_trang),
            (Muc::ViTri, w_vt + khoang + RONG_O_VI_TRI),
            (Muc::Trang, w_t + khoang + RONG_O_TRANG + w_so),
            (Muc::ApCho, w_ap + khoang + RONG_O_AP),
            (Muc::Mau, w_nut),
        ];
        if let Some(w) = w_tt {
            muc.push((Muc::TrangThai, w.min(rong_hang)));
        }
        let (mut x, mut hang) = (0.0_f32, 0_usize);
        let mut vi_tri = Vec::with_capacity(muc.len());
        for (m, w) in muc {
            if x > 0.0 && x + w > rong_hang {
                x = 0.0;
                hang += 1;
            }
            vi_tri.push((m, hang, x, w));
            x += w + KHOANG_MUC;
        }
        BoTriDau { muc: vi_tri, cao: (CAO_DAU).max((hang as f32 + 1.0) * CAO_HANG + 8.0), le, ten_ngan, ten }
    }

    /// Thanh đầu: tên file · trang · Vị trí · Trang · Áp cho · Về vị trí mẫu. Vẽ trong khung `r`, không tràn ra ngoài.
    fn thanh_dau(&mut self, ui: &mut egui::Ui, r: Rect, b: &BoTriDau, vao: &mut DauVao, file: &Path, kq: &mut KetQua) {
        let n = self.so_trang();
        let an = vao.cfg.hien_thi_hieu_luc() == SignatureMode::Hidden;
        let bat = !vao.khoa && !an && n > 0 && self.tim_chu.is_none();
        let mut chon_moi = None;
        let truoc = self.trang_chon;
        let goc = egui::pos2(r.left() + b.le, r.top() + 4.0);
        for &(muc, hang, x, w) in &b.muc {
            let o = Rect::from_min_size(goc + egui::vec2(x, hang as f32 * CAO_HANG), egui::vec2(w, CAO_HANG));
            let mut con = ui.new_child(egui::UiBuilder::new().max_rect(o).layout(egui::Layout::left_to_right(egui::Align::Center)));
            con.set_clip_rect(con.clip_rect().intersect(r));
            let ui = &mut con;
            ui.spacing_mut().item_spacing.x = KHOANG;
            let _ = match muc {
                Muc::Ten => {
                    let l = ui.add(egui::Label::new(RichText::new(&b.ten_ngan).font(font(12.5, true)).color(kieu::CHU)).truncate());
                    if b.ten_ngan != b.ten {
                        l.on_hover_text(&b.ten);
                    }
                    ui.label(RichText::new(format!("Trang {}/{}", self.trang.min(n.max(1)), n.max(1))).font(font(12.0, false)).color(kieu::CHU_PHU))
                }
                Muc::ViTri => ui.add_enabled_ui(bat, |ui| {
                    ui.label(RichText::new("Vị trí").font(font(11.5, false)).color(kieu::CHU_PHU));
                    let mau_ten = match vao.cfg.mau.first().map(|m| m.anchor) {
                        Some(crate::chuc_nang::ky_so::core::pdf::hinh_hoc::Anchor::Bl) => "Theo mẫu (góc dưới trái)",
                        Some(crate::chuc_nang::ky_so::core::pdf::hinh_hoc::Anchor::Br) => "Theo mẫu (góc dưới phải)",
                        _ => "Theo mẫu",
                    };
                    let hien_tai = match self.vi_tri_chon {
                        ViTriChon::TheoMau => mau_ten,
                        ViTriChon::GocPhai => "Góc dưới phải",
                        ViTriChon::GocTrai => "Góc dưới trái",
                        ViTriChon::DuoiChu => "Dưới chữ “CHỦ TỊCH”",
                        ViTriChon::TuyChinh => "Tùy chỉnh",
                    };
                    egui::ComboBox::from_id_salt("ks_vt_vitri").width(RONG_O_VI_TRI).selected_text(hien_tai).truncate().show_ui(ui, |ui| {
                        for (v, t) in [(ViTriChon::GocPhai, "Góc dưới phải"), (ViTriChon::GocTrai, "Góc dưới trái"), (ViTriChon::DuoiChu, "Dưới chữ “CHỦ TỊCH”")] {
                            if ui.selectable_label(self.vi_tri_chon == v, t).clicked() {
                                chon_moi = Some(v);
                            }
                        }
                    });
                })
                .response,
                Muc::Trang => ui.add_enabled_ui(bat, |ui| {
                    ui.label(RichText::new("Trang").font(font(11.5, false)).color(kieu::CHU_PHU));
                    let ten_trang = match self.trang_chon {
                        ChonTrang::Cuoi => "Trang cuối".to_owned(),
                        ChonTrang::Dau => "Trang đầu".to_owned(),
                        ChonTrang::Moi => "Mọi trang".to_owned(),
                        ChonTrang::So(k) => format!("Trang số {k}"),
                    };
                    egui::ComboBox::from_id_salt("ks_vt_trang").width(RONG_O_TRANG).selected_text(ten_trang).truncate().show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.trang_chon, ChonTrang::Cuoi, "Trang cuối");
                        ui.selectable_value(&mut self.trang_chon, ChonTrang::Moi, "Mọi trang");
                        ui.selectable_value(&mut self.trang_chon, ChonTrang::Dau, "Trang đầu");
                        if ui.selectable_label(matches!(self.trang_chon, ChonTrang::So(_)), "Trang số…").clicked() && !matches!(self.trang_chon, ChonTrang::So(_)) {
                            self.trang_chon = ChonTrang::So(self.trang);
                        }
                    });
                    if let ChonTrang::So(mut k) = self.trang_chon {
                        if ui.add(egui::DragValue::new(&mut k).range(1..=n.max(1)).speed(0.2)).changed() {
                            self.trang_chon = ChonTrang::So(k);
                        }
                    }
                })
                .response,
                Muc::ApCho => ui.add_enabled_ui(bat, |ui| {
                    ui.label(RichText::new("Áp cho").font(font(11.5, false)).color(kieu::CHU_PHU));
                    egui::ComboBox::from_id_salt("ks_vt_ap").width(RONG_O_AP).selected_text(if self.ap_cho == ApCho::MoiFile { "Mọi file" } else { "Riêng file này" }).truncate().show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.ap_cho, ApCho::MoiFile, "Mọi file");
                        ui.selectable_value(&mut self.ap_cho, ApCho::RiengFile, "Riêng file này");
                    });
                })
                .response,
                Muc::Mau => ui
                    .add_enabled_ui(bat, |ui| {
                        if kieu::nut(ui, None, "Về vị trí mẫu", kieu::KieuNut::Thuong, true).clicked() {
                            self.ve_mau(file);
                        }
                    })
                    .response,
                Muc::TrangThai => {
                    if an {
                        ui.add(egui::Label::new(RichText::new("Kiểu hiển thị đang là Ẩn: không có khung chữ ký.").font(font(12.0, false)).color(kieu::CAM_CHU)).truncate())
                    } else {
                        ui.add(egui::Label::new(RichText::new(format!("Đang tìm chữ “{CHU_MOC}”…")).font(font(12.0, false)).color(kieu::CHU_PHU)).truncate())
                    }
                }
            };
        }
        if self.trang_chon != truoc && chon_moi.is_none() && !matches!(self.vi_tri_chon, ViTriChon::TheoMau | ViTriChon::TuyChinh) {
            chon_moi = Some(self.vi_tri_chon);
        } else if self.trang_chon != truoc && self.vi_tri_chon == ViTriChon::TheoMau && self.ap_cho == ApCho::MoiFile && !matches!(self.trang_chon, ChonTrang::So(_)) {
            // Đổi trang khi đang theo mẫu: đổi trang của mẫu, giữ góc
            let trang = match self.trang_chon {
                ChonTrang::Dau => PagePick::First,
                ChonTrang::Moi => PagePick::All,
                _ => PagePick::Last,
            };
            for m in &mut vao.cfg.mau {
                m.page = trang;
            }
            kq.cfg_doi = true;
        }
        match chon_moi {
            Some(ViTriChon::GocPhai) => kq.cfg_doi |= self.ap_goc(vao, file, true),
            Some(ViTriChon::GocTrai) => kq.cfg_doi |= self.ap_goc(vao, file, false),
            Some(ViTriChon::DuoiChu) => self.bat_dau_tim_chu(vao, file),
            _ => {}
        }
    }

    /// Cột ảnh nhỏ các trang; ô đỏ son nhỏ = trang có khung chữ ký.
    fn cot_nho(&mut self, ui: &mut egui::Ui, r: Rect, vao: &DauVao, file: &Path) {
        ui.painter().rect_filled(r, 0.0, kieu::NEN_DS_TIEU_DE);
        ui.painter().vline(r.right() - 0.5, r.y_range(), Stroke::new(1.0, kieu::VIEN_KHUNG));
        let n = self.so_trang();
        if n == 0 {
            return;
        }
        let co_khung: HashSet<u32> = self.khung_hien(vao.cfg, file).iter().map(|p| p.page).collect();
        let mut con = ui.new_child(egui::UiBuilder::new().max_rect(r.shrink(6.0)).layout(egui::Layout::top_down(egui::Align::Center)));
        let ui = &mut con;
        egui::ScrollArea::vertical().id_salt("ks_vt_nho").auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            for t in 1..=n {
                let k = self.kich[t as usize - 1];
                let rong = (r.width() - 28.0).clamp(40.0, 84.0);
                let cao = (rong * (k.1 / k.0) as f32).clamp(40.0, 150.0);
                let rong = (cao * (k.0 / k.1) as f32).min(rong);
                let (o, ph) = ui.allocate_exact_size(egui::vec2(rong, cao + 14.0), Sense::click());
                ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Trang {t}")));
                let anh = Rect::from_min_size(o.min, egui::vec2(rong, cao));
                let dang = t == self.trang;
                ui.painter().rect_filled(anh, 0.0, Color32::WHITE);
                if let Some(tex) = self.nho.get(&t) {
                    ui.painter().image(tex.id(), anh, Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
                }
                ui.painter().rect_stroke(anh, 0.0, Stroke::new(if dang { 2.0 } else { 1.0 }, if dang { kieu::XANH } else { kieu::VIEN }), StrokeKind::Outside);
                if co_khung.contains(&t) {
                    let o_nho = Rect::from_min_size(egui::pos2(anh.right() - 18.0, anh.bottom() - 9.0), egui::vec2(14.0, 5.0));
                    ui.painter().rect_filled(o_nho.intersect(anh), 1.0, Color32::from_rgb(0xBE, 0x12, 0x3C).gamma_multiply(0.75));
                }
                ui.painter().text(egui::pos2(anh.center().x, anh.bottom() + 7.0), egui::Align2::CENTER_CENTER, t.to_string(), font(11.0, dang), if dang { kieu::XANH_CHU } else { kieu::CHU_PHU });
                if ph.clicked() {
                    self.trang = t;
                    self.chon = None;
                }
                if dang && ph.rect.intersects(ui.clip_rect()) && (self.lon.as_ref().map(|l| l.0) != Some(t)) {
                    ui.scroll_to_rect(ph.rect, None);
                }
            }
        });
    }

    /// Trang lớn ở giữa, các khung chữ ký, chuột phải, gợi ý phím.
    fn vung_trang(&mut self, ui: &mut egui::Ui, r: Rect, vao: &mut DauVao, file: &Path, kq: &mut KetQua) {
        ui.painter().rect_filled(r, 0.0, kieu::NEN_XEM);
        let (Some(&kich), true) = (self.kich.get(self.trang as usize - 1), !self.kich.is_empty()) else {
            ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, "Đang mở file…", font(12.5, false), kieu::CHU_PHU);
            return;
        };
        // Dòng gợi ý xuống dòng trong bề rộng vùng giữa, vùng trang chừa chỗ cho nó
        let hint = ui.painter().layout(
            "Kéo khung để dời · kéo góc để đổi cỡ (giữ Shift giữ tỉ lệ) · ← → đổi trang · Delete xoá khung · chuột phải để thêm hoặc xoá".to_owned(),
            font(11.5, false),
            kieu::CHU_PHU,
            (r.width() - 16.0).max(40.0),
        );
        let vung = Rect::from_min_max(r.min + egui::vec2(16.0, 14.0), egui::pos2(r.right() - 16.0, (r.bottom() - 16.0 - hint.size().y).max(r.top() + 60.0)));
        let ty_le = (kich.0 / kich.1) as f32;
        let (rong, cao) = if vung.width() / vung.height() > ty_le { (vung.height() * ty_le, vung.height()) } else { (vung.width(), vung.width() / ty_le) };
        let o_trang = Rect::from_center_size(vung.center(), egui::vec2(rong.max(40.0), cao.max(40.0)));
        let trang = hcn(o_trang);
        ui.painter().rect_filled(o_trang.translate(egui::vec2(0.0, 1.5)), 0.0, Color32::from_black_alpha(30));
        ui.painter().rect_filled(o_trang, 0.0, Color32::WHITE);
        if let Some((t, tex)) = &self.lon {
            if *t == self.trang {
                ui.painter().image(tex.id(), o_trang, Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
            }
        }
        let ph_trang = ui.interact(o_trang, ui.scope_id().with("ks_vt_trang_xem"), Sense::click_and_drag());
        ph_trang.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, "Trang xem"));
        if ph_trang.clicked() {
            self.chon = None;
        }
        if ph_trang.secondary_clicked() {
            self.diem_menu = ph_trang.interact_pointer_pos();
        }
        if !vao.khoa {
            let diem = self.diem_menu;
            let cfg_an = vao.cfg.hien_thi_hieu_luc() == SignatureMode::Hidden;
            ph_trang.context_menu(|ui| {
                if ui.add_enabled(!cfg_an, egui::Button::new("Thêm chữ ký ở đây")).clicked() {
                    if let Some(d) = diem {
                        let (rx, ry) = khung::man_sang_ti_le((f64::from(d.x), f64::from(d.y)), &trang);
                        self.them_khung(vao.cfg, file, (rx, ry));
                    }
                    ui.close();
                }
            });
        }
        let khung_hien = self.khung_hien(vao.cfg, file);
        let shift = ui.input(|i| i.modifiers.shift);
        let mut xoa: Option<usize> = None;
        let mut sao: Option<usize> = None;
        let trang_so = self.trang;
        for (i, p) in khung_hien.iter().enumerate().filter(|(_, p)| p.page == trang_so) {
            self.ve_khung(ui, vao, file, &trang, i, p, shift, (&mut xoa, &mut sao), kq);
        }
        if let Some(i) = xoa {
            kq.toast = self.xoa_khung(vao.cfg, file, i).or(kq.toast.take());
        } else if let Some(i) = sao {
            self.sao_moi_trang(vao.cfg, file, i);
        }
        let g = hint.clone();
        ui.painter().galley(egui::pos2(r.center().x - g.size().x / 2.0, r.bottom() - 8.0 - g.size().y), g, kieu::CHU_PHU);
    }

    #[allow(clippy::too_many_arguments)]
    fn ve_khung(&mut self, ui: &mut egui::Ui, vao: &DauVao, file: &Path, trang: &HinhChuNhat, i: usize, p: &Placement, shift: bool, (xoa, sao): (&mut Option<usize>, &mut Option<usize>), kq: &mut KetQua) {
        let _ = kq;
        let o = rect_man(&khung::ti_le_sang_man(p, trang));
        let dang_chon = self.chon == Some(i);
        let sense = if vao.khoa { Sense::hover() } else { Sense::click_and_drag() };
        let ph = ui.interact(o, ui.scope_id().with(("ks_vt_khung", i)), sense);
        ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, !vao.khoa, format!("Khung chữ ký {}", i + 1)));
        let vien = Stroke::new(if dang_chon { 2.0 } else { 1.5 }, kieu::XANH);
        ui.painter().rect_filled(o, 0.0, Color32::from_rgba_unmultiplied(0x25, 0x63, 0xEB, 22));
        for canh in egui::Shape::dashed_line(&[o.left_top(), o.right_top(), o.right_bottom(), o.left_bottom(), o.left_top()], vien, 5.0, 3.0) {
            ui.painter().add(canh);
        }
        // Nội dung xem trước gần đúng: chữ trong khung, cỡ theo chiều cao khung
        let co = (o.height() * 0.3).clamp(7.0, 14.0);
        let chu = ui.painter().with_clip_rect(o.shrink(2.0));
        let (ten, x0) = (if vao.ho_ten.is_empty() { "…" } else { vao.ho_ten }, o.left() + 6.0);
        chu.text(egui::pos2(x0, o.top() + o.height() * 0.32), egui::Align2::LEFT_CENTER, format!("Ký bởi: {ten}"), font(co, true), Color32::from_rgb(0xBE, 0x12, 0x3C));
        chu.text(egui::pos2(x0, o.top() + o.height() * 0.68), egui::Align2::LEFT_CENTER, "Ngày ký: (khi ký)", font(co, false), kieu::CHU);
        if vao.khoa {
            return;
        }
        if ph.clicked() || ph.drag_started() {
            self.chon = Some(i);
        }
        ph.context_menu(|ui| {
            if ui.button("Xoá").clicked() {
                *xoa = Some(i);
                ui.close();
            }
            if self.kich.len() > 1 && ui.button("Thêm khung giống thế này vào mọi trang").clicked() {
                *sao = Some(i);
                ui.close();
            }
        });
        if ph.drag_started() {
            self.keo = Some(Keo { chi_so: i, goc: None, ban_dau: *p, tong: Vec2::ZERO });
        }
        if ph.dragged() {
            if let Some(k) = self.keo.as_mut().filter(|k| k.chi_so == i && k.goc.is_none()) {
                k.tong += ph.drag_delta();
                let moi = khung::keo(&k.ban_dau, f64::from(k.tong.x) / trang.rong, f64::from(k.tong.y) / trang.cao);
                self.dat_khung(vao.cfg, file, i, moi);
            }
        }
        if ph.drag_stopped() {
            self.keo = None;
        }
        if !dang_chon {
            return;
        }
        // Thanh nhỏ trên khung: cỡ theo mm và nút ×
        let (w_mm, h_mm) = (p.width_ratio * self.kich[self.trang as usize - 1].0 / PT_PER_MM, p.height_ratio * self.kich[self.trang as usize - 1].1 / PT_PER_MM);
        let ten_mau = if vao.cfg.kieu == SignKind::Initial { "Ký nháy" } else { "Chữ ký" };
        let thanh = Rect::from_min_size(egui::pos2(o.left(), o.top() - 20.0), egui::vec2(150.0, 18.0));
        ui.painter().rect_filled(thanh, 3.0, kieu::XANH);
        ui.painter().text(egui::pos2(thanh.left() + 6.0, thanh.center().y), egui::Align2::LEFT_CENTER, format!("{ten_mau} · {w_mm:.0}×{h_mm:.0} mm"), font(11.0, false), Color32::WHITE);
        let nut_x = Rect::from_min_size(egui::pos2(thanh.right() - 18.0, thanh.top()), egui::vec2(18.0, 18.0));
        let ph_x = ui.interact(nut_x, ui.scope_id().with(("ks_vt_xoa", i)), Sense::click());
        ph_x.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Xoá khung"));
        ui.painter().text(nut_x.center(), egui::Align2::CENTER_CENTER, "×", font(13.0, true), Color32::WHITE);
        if ph_x.clicked() {
            *xoa = Some(i);
        }
        // Bốn nút góc
        for (goc, tam) in [(Goc::TrenTrai, o.left_top()), (Goc::TrenPhai, o.right_top()), (Goc::DuoiTrai, o.left_bottom()), (Goc::DuoiPhai, o.right_bottom())] {
            let vung = Rect::from_center_size(tam, egui::vec2(14.0, 14.0));
            let ph = ui.interact(vung, ui.scope_id().with(("ks_vt_goc", i, goc as u8)), Sense::drag());
            ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Góc khung {}", goc as u8)));
            ui.painter().rect(Rect::from_center_size(tam, egui::vec2(9.0, 9.0)), 1.0, Color32::WHITE, Stroke::new(1.5, kieu::XANH), StrokeKind::Inside);
            if ph.drag_started() {
                self.keo = Some(Keo { chi_so: i, goc: Some(goc), ban_dau: *p, tong: Vec2::ZERO });
            }
            if ph.dragged() {
                if let Some(k) = self.keo.as_mut().filter(|k| k.chi_so == i && k.goc == Some(goc)) {
                    k.tong += ph.drag_delta();
                    let ty_le_trang = self.kich[self.trang as usize - 1];
                    let moi = khung::doi_co(&k.ban_dau, goc, f64::from(k.tong.x) / trang.rong, f64::from(k.tong.y) / trang.cao, shift.then_some(ty_le_trang.0 / ty_le_trang.1));
                    self.dat_khung(vao.cfg, file, i, moi);
                }
            }
            if ph.drag_stopped() {
                self.keo = None;
            }
            ph.on_hover_cursor(match goc {
                Goc::TrenTrai | Goc::DuoiPhai => egui::CursorIcon::ResizeNwSe,
                _ => egui::CursorIcon::ResizeNeSw,
            });
        }
    }
}
