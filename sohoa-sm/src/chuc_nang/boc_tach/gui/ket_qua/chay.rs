//! Tab Kết quả bóc — phần chạy: nạp kết quả cũ, chạy cả profile (hàng đợi các nguồn, mỗi nguồn là 1 thư mục làm việc
//! chạy bằng luồng 1-thư-mục), đọc lại 1 file, ghi Excel / Google Sheet, dòng trạng thái và cảnh báo.
//!
//! Một lần bấm chạy = MỘT lần chạy profile (`LanChayProfile`): đúng 1 lượt license (trừ sau khi đã nạp / đồng bộ nguồn),
//! 1 tin trạm, 1 Excel gộp, 1 tổng kết. Luồng 1-thư-mục bên trong chỉ đọc file + ghi kết quả của thư mục đó + sao lưu
//! thư mục đó; việc chung của cả lần chạy làm ở `ket_thuc_lan`.

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{self, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui;

use super::{khop_loc, so_lieu_tu_bang, tao_dich_sheet_kho, DangChay, TongKet, TrangThai};
use crate::chuc_nang::boc_tach::core::chay::SuKien;
use crate::chuc_nang::boc_tach::core::excel::{self, DongExcel};
use crate::chuc_nang::boc_tach::core::lan_chay::{self, BanGhiLanChay, MauThanhVien};
use crate::chuc_nang::boc_tach::core::loai_tai_lieu::LoaiTaiLieu;
use crate::chuc_nang::boc_tach::core::luu::{self, BanGhi};
use crate::chuc_nang::boc_tach::core::nhom_mo_hinh::{chay_nhom, ThanhVien};
use crate::chuc_nang::boc_tach::core::profile::ProfileBocTach;
use crate::chuc_nang::boc_tach::core::sheet::{DongBoSheet, TrangThaiGui};
use crate::chuc_nang::boc_tach::core::tron_sheet::{self, BangGhi};
use crate::chuc_nang::boc_tach::gui::chon_profile::TinhTrangNguon;
use crate::chuc_nang::boc_tach::gui::{FilePdf, ManBocTach, Tab};
use crate::chung::cau_hinh::CauHinhBocTach;
use crate::giao_dien::dinh_dang::so_nguyen;

/// Cách chọn file của một nguồn trong hàng đợi.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum DsChay {
    /// Đúng các file này (nguồn đang xem lúc bấm nút).
    Chi(Vec<usize>),
    /// File chưa có kết quả.
    ChuaDoc,
    TatCa,
    /// File đang lỗi.
    Loi,
    /// Theo trạng thái trên Google Sheet đích (khoá = đường dẫn đầy đủ, `true` = OK), chọn theo `chon`.
    TheoSheet { ok: Arc<HashMap<String, bool>>, chon: ChonSheet },
}

/// Chọn file theo trạng thái trên Sheet / Excel đích.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ChonSheet {
    /// Chưa OK (trống, Lỗi, Cần kiểm…) hoặc chưa có dòng.
    ChuaOkHoacMoi,
    /// Chỉ file chưa có dòng.
    ChiMoi,
    /// Chỉ dòng đã có mà chưa OK (đọc lại bằng Pro: không đọc file mới bằng mô hình đắt).
    ChiChuaOk,
}

/// Điều người dùng chọn lúc bấm chạy, ngoài danh sách file của nguồn đang xem.
#[derive(Debug, Clone, Default)]
pub(crate) struct KeHoach {
    /// Cách chọn file của các nguồn còn lại của profile; `None` = chỉ chạy nguồn đang xem.
    pub nguon_khac: Option<DsChay>,
    /// Chạy lại file lỗi của lần trước: không trừ thêm lượt license, ghi vào cùng file Excel.
    pub chay_lai_loi: bool,
    /// Đọc bằng mô hình Pro (cùng kết nối Gemini của profile), không theo lô.
    pub pro: bool,
}

struct ViecNguon {
    i_nguon: usize,
    ds: DsChay,
}

/// Số liệu cộng dồn qua các nguồn của lần chạy (cho tổng kết và tin trạm).
#[derive(Default)]
struct CongDon {
    tong: usize,
    ok: usize,
    loi: usize,
    trang: usize,
    truong_co: usize,
    truong_tong: usize,
    thieu: usize,
    so_file_chay: usize,
    so_file_ds: usize,
    ok_chay: usize,
}

use crate::chuc_nang::boc_tach::core::lo_vertex::KetQuaLo;

/// Một lần chạy cả profile (bao quanh các lần chạy từng thư mục nguồn).
pub(crate) struct LanChayProfile {
    bat_dau: Instant,
    /// Mã lần chạy (`yyyymmdd-HHMMSS` lúc bấm chạy), ghi vào mọi bản ghi của lần này.
    ma: String,
    /// Lượt license của lần chạy; `None` khi chạy lại file lỗi (dùng lượt của lần trước).
    license: Option<crate::chung::license::LanChay>,
    hang_doi: VecDeque<ViecNguon>,
    mau: Vec<MauThanhVien>,
    /// Kết quả lô đã tải, chờ chạy bằng mô hình "trả sẵn" (chỉ nguồn đang xem).
    lo: Option<(String, KetQuaLo)>,
    lo_job: Option<String>,
    cong: CongDon,
    dung_som: Option<String>,
    loai_mo_hinh: Vec<String>,
    ten_mo_hinh: String,
    loai: LoaiTaiLieu,
    /// Số nguồn trong lần chạy và số nguồn đã chạy xong.
    n_nguon: usize,
    da_xong: usize,
    thu_muc_dau: String,
    /// Lần đọc bằng mô hình Pro: tên model (báo lỗi 404 rõ ràng).
    model_pro: Option<String>,
}

impl LanChayProfile {
    /// Nguồn đang chạy là nguồn thứ mấy (từ 1) / tổng, khi lần chạy có nhiều nguồn.
    pub(crate) fn thu_tu_nguon(&self) -> Option<(usize, usize)> {
        (self.n_nguon > 1).then(|| ((self.da_xong + 1).min(self.n_nguon), self.n_nguon))
    }
}

/// Một Google Sheet đang đồng bộ của lần chạy: tab đích + hàng đợi ghi.
pub(crate) struct SheetLam {
    /// Tên hiện (Sheet tạo mới: tên Sheet; Sheet có sẵn: trống — lấy theo link).
    pub ten: String,
    pub tab: String,
    pub ds: DongBoSheet,
    /// Link Sheet (Sheet tạo mới: có sau lần ghi đầu) — nút "Mở GSheet".
    pub link: Arc<std::sync::Mutex<String>>,
    /// Tiến độ tô màu của luồng ghi (phần đã gửi, tổng); None = cách ghi không báo.
    pub tien_do: Option<Arc<std::sync::Mutex<(usize, usize)>>>,
}

/// Sheet có sẵn chọn lúc chạy (Sheet lần trước / dán link).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct SheetChon {
    pub ten: String,
    pub link: String,
    /// Tab chọn trong hộp chọn Sheet; trống = tab của profile / tab mặc định.
    pub tab: String,
}

/// Nguồn trạng thái OK dùng để chọn file khi bấm chạy.
pub(crate) enum NguonOk {
    Dang,
    Loi(String),
    San { nguon: &'static str, ok: Arc<HashMap<String, bool>> },
}

/// Đọc trạng thái từng file trên Sheet đích (nền): khoá đường dẫn → OK hay chưa.
pub(crate) struct DocTrangThaiSheet {
    pub link: String,
    pub tab: String,
    /// Lúc bắt đầu đọc: Sheet ghi xong sau mốc này thì đọc lại.
    luc: std::time::SystemTime,
    nhan: Option<mpsc::Receiver<(Result<HashMap<String, bool>, String>, bool)>>,
    /// Trạng thái lấy từ Excel (không dùng Sheet: không tick, hoặc không đọc được Sheet).
    pub tu_excel: bool,
    pub kq: Option<Result<Arc<HashMap<String, bool>>, String>>,
}

impl DocTrangThaiSheet {
    pub fn dang(&self) -> bool {
        self.nhan.is_some()
    }
}

/// Đích Sheet ghi bằng tài khoản Google / khoá service account chung (Cấu hình › Kho đám mây › Tài khoản Google).
pub(crate) fn dich_sa(cfg: &CauHinhBocTach, link: &str, tab: &str) -> Result<crate::chuc_nang::boc_tach::core::sheet::DichSheet, String> {
    crate::chuc_nang::boc_tach::core::sheet::DichSheet::moi(cfg.cach_ghi_drive()?, link, tab)
}

/// Dòng Excel / Sheet của 1 file (đã đọc xong hoặc lỗi); `goc` = thư mục nguồn chứa file.
fn dong_tu_trang_thai(f: &FilePdf, goc: &Path, loai: &LoaiTaiLieu, tt: &TrangThai) -> Option<DongExcel> {
    // Hồ sơ = thư mục chứa file (file ở ngay thư mục nguồn → tên thư mục nguồn)
    let ho_so = Path::new(&f.ten).parent().and_then(|p| p.file_name()).or_else(|| goc.file_name()).map_or_else(String::new, |s| s.to_string_lossy().into_owned());
    let (gia_tri, loi, diem) = match tt {
        TrangThai::Xong(b) => (b.theo_truong(loai), None, b.diem_theo_truong(loai)),
        TrangThai::Loi(e) => (vec![String::new(); loai.truong.len()], Some(e.clone()), Vec::new()),
        _ => return None,
    };
    Some(DongExcel { ten_file: f.ten.clone(), ho_so, so_trang: f.so_trang, gia_tri, loi, diem })
}

impl ManBocTach {
    /// Nạp kết quả đã đọc trước đó (jsonl) cho danh sách file + loại đang chọn.
    pub(crate) fn nap_ket_qua(&mut self) {
        self.tt = vec![TrangThai::Cho; self.files.len()];
        self.kq.sua = None;
        self.nap_lo();
        let Some(loai) = self.loai_chon() else { return };
        if self.thu_muc.trim().is_empty() {
            return;
        }
        let ds = luu::doc(&luu::file_jsonl(Path::new(self.thu_muc.trim())), &loai.ten);
        self.excel = None;
        for (i, f) in self.files.iter().enumerate() {
            if let Some(b) = ds.get(&f.ten) {
                self.tt[i] = match &b.loi {
                    Some(e) => TrangThai::Loi(e.clone()),
                    None => TrangThai::Xong(b.clone()),
                };
            }
        }
    }

    /// File đang hiện theo ô lọc (trong lúc chạy: danh sách cố định của lần chạy, vẫn áp lọc tên).
    pub(crate) fn hien(&self) -> Vec<usize> {
        if let Some(c) = self.chay.as_ref().filter(|_| !self.kq.loc.trim().is_empty()) {
            return c.ds.clone();
        }
        let n = self.loai_chon().map_or(0, |l| l.truong.len());
        (0..self.files.len()).filter(|&i| khop_loc(&self.files[i].ten, self.tt.get(i).unwrap_or(&TrangThai::Cho), &self.kq.loc, n)).collect()
    }

    /// Đang chạy: (số file đã xong, tổng file của lần chạy); đang đọc lại 1 file = (0, 1). Cho hộp hỏi khi đóng app.
    pub(crate) fn tien_do_chay(&self) -> Option<(usize, usize)> {
        self.chay.as_ref().map(|c| (c.xong, c.ds.len())).or(self.kq.doc_lai.is_some().then_some((0, 1))).or(self.lan.is_some().then_some((0, 1)))
    }

    /// Mô hình dùng cho lần chạy: nhận kết quả lô → mô hình "trả sẵn" theo mô hình lô trong Kho; không thì các mô hình đang
    /// bật của profile. Trả (các thành viên, tên hiển thị) hoặc câu báo lỗi.
    fn mau_thanh_vien(&self, p: &ProfileBocTach, cfg: &CauHinhBocTach, khoa: &BTreeMap<String, String>, nhan_lo: bool, pro: bool) -> Result<(Vec<MauThanhVien>, String), String> {
        if pro {
            let m = self.mo_hinh_pro(cfg, khoa)?;
            let ten = m.ten.clone();
            return Ok((vec![m], ten));
        }
        if nhan_lo {
            let job = self.lo.nhap.as_ref().map(|(j, _)| j.clone()).unwrap_or_default();
            let (k, gh) = self.mo_hinh_lo(cfg).ok_or("Không còn mô hình Gemini theo lô trong Kho để nhận kết quả")?;
            let model = self.lo.ds.iter().find(|l| l.job == job).map_or_else(|| k.model_dung(), |l| l.model.clone());
            let ten = format!("Gemini theo lô · {model}");
            return Ok((vec![MauThanhVien { ten: ten.clone(), ket_noi: k.ket_noi(&gh, ""), gioi_han: gh, trong_so: 1 }], ten));
        }
        let ds = lan_chay::mo_hinh_chay(p, &cfg.ds_mo_hinh, khoa);
        if ds.is_empty() {
            return Err("Profile chưa có mô hình đọc nào dùng được — kiểm tra mô hình đang bật và khoá ở Cấu hình › Kho đám mây".into());
        }
        let nhieu = ds.len() > 1;
        let ten = ds.iter().map(|m| if nhieu { format!("{} ×{}", m.kho.ten, m.ct.trong_so) } else { m.kho.ten.clone() }).collect::<Vec<_>>().join(" · ");
        Ok((ds.iter().map(MauThanhVien::tu_profile).collect(), ten))
    }

    /// Mô hình Pro để đọc lại dòng chưa OK: kết nối Gemini (gọi trực tiếp) đầu tiên của profile — profile chỉ có lô thì
    /// mô hình Gemini đầu tiên trong Kho — với model đổi thành model Pro trong cấu hình. Không có → lý do.
    pub(crate) fn mo_hinh_pro(&self, cfg: &CauHinhBocTach, khoa: &BTreeMap<String, String>) -> Result<MauThanhVien, String> {
        use crate::chuc_nang::boc_tach::core::profile::{khoa_mo_hinh, GioiHan, LoaiMoHinh};
        let p = self.profile_hien_tai(cfg).ok_or("Chưa chọn profile")?;
        let (kho, gh, k) = match lan_chay::mo_hinh_chay(p, &cfg.ds_mo_hinh, khoa).into_iter().find(|m| m.kho.loai == LoaiMoHinh::Gemini) {
            Some(m) => (m.kho, m.ct.gioi_han, m.khoa),
            None => {
                let k = cfg.ds_mo_hinh.iter().find(|k| k.loai == LoaiMoHinh::Gemini && p.mo_hinh.iter().any(|m| m.bat && m.ma == k.ma) && k.da_cai(khoa_mo_hinh(khoa, k))).ok_or("Profile chưa có mô hình Gemini dùng được — đọc bằng Pro cần kết nối Gemini (khoá API hoặc file khoá JSON) trong profile")?;
                (k, GioiHan::tu_mau(&cfg.nang_cao, LoaiMoHinh::Gemini), khoa_mo_hinh(khoa, k))
            }
        };
        let mut kn = kho.ket_noi(&gh, k);
        kn.model = cfg.model_pro_dung();
        // Pro luôn suy nghĩ: token suy nghĩ tính vào giới hạn trả lời
        kn.max_tokens = kn.max_tokens.max(16384);
        Ok(MauThanhVien { ten: format!("{} · {}", kho.ten, kn.model), ket_noi: kn, gioi_han: gh, trong_so: 1 })
    }

    /// Bắt đầu / Chạy lại các file `ds` của nguồn đang xem; các nguồn còn lại của profile chạy theo `ke_hoach`.
    pub(crate) fn bat_dau(&mut self, mut ds: Vec<usize>, cfg: &CauHinhBocTach, khoa: &BTreeMap<String, String>, ctx: &egui::Context) {
        let Some(loai) = self.loai_chon().cloned() else { return };
        let Some(p) = self.profile_hien_tai(cfg).cloned() else { return };
        // Danh sách có thể lập từ trước (popup license / xác nhận) mà thư mục đã đổi: bỏ chỉ số không còn, trước khi trừ lượt
        ds.retain(|&i| i < self.files.len());
        let kh = self.ke_hoach.clone();
        if (ds.is_empty() && kh.nguon_khac.is_none()) || self.dang_chay() || self.dang_nap() {
            return;
        }
        // Đọc bằng Pro: gọi trực tiếp, không gửi / nhận lô
        let nhan_lo = self.lo.nhap.is_some() && !kh.pro;
        // Profile có Gemini theo lô: gửi lô thay vì đọc ngay (lượt license trừ khi nhận kết quả)
        if !nhan_lo && !kh.pro && self.lo_bat(cfg) {
            self.gui_lo(ds, cfg, khoa, ctx);
            return;
        }
        let (mau, ten_mo_hinh) = match self.mau_thanh_vien(&p, cfg, khoa, nhan_lo, kh.pro) {
            Ok(m) => m,
            Err(e) => {
                self.thong_bao_ngan(&e);
                return;
            }
        };
        // 1 lượt cho cả lần chạy profile; hết lượt → popup license, bấm chạy được thì chạy lại đúng danh sách này.
        // Chạy lại file lỗi không trừ thêm lượt.
        let license = if kh.chay_lai_loi {
            None
        } else {
            match self.license.bat_dau(crate::chung::license::ChucNang::BocTach) {
                Ok(lan) => Some(lan),
                Err(qd) => {
                    self.hop_license = Some(crate::giao_dien::hop_license::HopLicense::moi(qd));
                    self.cho_chay = Some(ds);
                    return;
                }
            }
        };
        self.ke_hoach = KeHoach::default();
        // Nhiều nguồn: chốt tên file Excel 1 lần lúc bắt đầu để đọc lại / sửa tay / chạy lại file lỗi ghi đúng file đó
        if self.nhieu_nguon() {
            self.chot_excel_nhieu(cfg, &p, &chrono::Local::now(), kh.chay_lai_loi);
        }
        let lo = if nhan_lo { self.lo.nhap.take() } else { None };
        let mut hang = VecDeque::from([ViecNguon { i_nguon: self.i_nguon, ds: DsChay::Chi(ds) }]);
        if let Some(che_do) = kh.nguon_khac {
            hang.extend((0..self.nguon_lam.len()).filter(|&j| j != self.i_nguon && self.nguon_lam[j].tinh_trang == TinhTrangNguon::San).map(|j| ViecNguon { i_nguon: j, ds: che_do.clone() }));
        }
        let n_nguon = hang.len();
        let ten_hien = if self.nhieu_nguon() { format!("{} — {ten_mo_hinh}", p.ten.trim()) } else { ten_mo_hinh };
        self.lan = Some(LanChayProfile {
            bat_dau: Instant::now(),
            ma: chrono::Local::now().format("%Y%m%d-%H%M%S").to_string(),
            license,
            hang_doi: hang,
            mau,
            lo_job: lo.as_ref().map(|(j, _)| j.clone()),
            lo,
            cong: CongDon::default(),
            dung_som: None,
            loai_mo_hinh: Vec::new(),
            ten_mo_hinh: ten_hien,
            loai,
            n_nguon,
            da_xong: 0,
            thu_muc_dau: self.thu_muc.trim().to_string(),
            model_pro: kh.pro.then(|| cfg.model_pro_dung()),
        });
        self.tao_sheet(cfg, khoa, ctx);
        self.tong_ket = None;
        self.an_hop_chay = false;
        self.tab = Tab::KetQua;
        self.tiep_nguon(cfg, ctx);
        if self.chay.is_none() {
            // Không có file nào cần đọc ở mọi nguồn: hoàn lượt
            if let Some(l) = self.lan.take().and_then(|l| l.license) {
                self.license.ket_thuc(&l, false);
            }
        }
    }

    /// Lấy nguồn kế trong hàng đợi có file cần đọc và chạy nó; hết hàng đợi → `self.chay` vẫn `None`.
    fn tiep_nguon(&mut self, cfg: &CauHinhBocTach, ctx: &egui::Context) {
        while let Some(v) = self.lan.as_mut().and_then(|l| l.hang_doi.pop_front()) {
            if v.i_nguon != self.i_nguon {
                self.chuyen_nguon(v.i_nguon);
            }
            let ds = match v.ds {
                DsChay::Chi(d) => d,
                DsChay::ChuaDoc => super::chi_so_chua_doc(&self.tt),
                DsChay::TatCa => (0..self.files.len()).collect(),
                DsChay::Loi => super::chi_so_loi(&self.tt),
                DsChay::TheoSheet { ok, chon } => self.chi_so_theo_sheet(&ok, chon),
            };
            if !ds.is_empty() {
                self.chay_nguon(ds, cfg, ctx);
                return;
            }
        }
    }

    /// Chạy các file `ds` của nguồn đang xem trên luồng nền (nhiều mô hình theo trọng số; 1 mô hình = như trước).
    fn chay_nguon(&mut self, ds: Vec<usize>, cfg: &CauHinhBocTach, ctx: &egui::Context) {
        // Trang + cách gửi (PDF / ảnh) theo Nâng cao của đầu vào đang chạy, áp cho mọi mô hình
        let anh = self.anh_nguon(cfg);
        let Some(lan) = &mut self.lan else { return };
        let tv: Vec<ThanhVien> = match lan.lo.take() {
            // Chỉ render lại ảnh + tra kết quả: chạy nhiều luồng hơn
            Some((job, kq)) => {
                let m = &lan.mau[0];
                // Câu lệnh dựng lại đúng như lúc gửi (có / không xin khung); đối chiếu OCR theo cấu hình mô hình hiện tại
                let xin_khung = self.lo.ds.iter().find(|l| l.job == job).is_some_and(|l| l.xin_khung);
                let ts = crate::chuc_nang::boc_tach::core::lo_vertex::TraSan::moi(kq, m.ket_noi.dem.clone()).voi(xin_khung, m.ket_noi.ocr.clone());
                if m.ket_noi.ocr.is_some() {
                    lan.ten_mo_hinh = format!("{} · kèm đối chiếu OCR", lan.ten_mo_hinh);
                }
                vec![ThanhVien { ten: m.ten.clone(), mo_hinh: Box::new(ts), anh: m.gioi_han.anh(), song_song: m.gioi_han.song_song_chay().max(4), trong_so: 1 }]
            }
            None => lan.mau.iter().map(MauThanhVien::thanh_vien).collect(),
        };
        let tv: Vec<ThanhVien> = tv.into_iter().map(|t| ThanhVien { anh: anh.clone(), ..t }).collect();
        let dem = lan_chay::bo_dem(&lan.mau);
        let nhip = if lan.lo_job.is_some() { Vec::new() } else { lan_chay::bo_nhip(&lan.mau) };
        let (loai, ten_mo_hinh, lo_job) = (lan.loai.clone(), lan.ten_mo_hinh.clone(), lan.lo_job.clone());
        let files: Vec<(usize, PathBuf)> = ds.iter().map(|&i| (i, self.files[i].duong_dan.clone())).collect();
        let loai_chay = loai.clone();
        self.tao_sao_luu(cfg, ctx, &ten_mo_hinh);
        let dung = Arc::new(AtomicBool::new(false));
        let (gui, nhan) = mpsc::channel();
        let (d2, ctx2) = (dung.clone(), ctx.clone());
        std::thread::spawn(move || {
            chay_nhom(&files, &loai, &tv, &d2, &gui);
            ctx2.request_repaint();
        });
        self.kq.sua = None;
        self.chay = Some(DangChay { nhan, dung, bat_dau: Instant::now(), chua_xong: ds.iter().copied().collect(), ds, xong: 0, truong_boc: 0, bat_dau_file: HashMap::new(), dung_som: None, mo_hinh: ten_mo_hinh, ok: 0, loai: loai_chay, truoc: HashMap::new(), dem, nhip, lo: lo_job, loai_mo_hinh: Vec::new() });
    }

    pub(crate) fn nhan_chay(&mut self, ctx: &egui::Context, cfg: &CauHinhBocTach) {
        let Some(loai) = self.chay.as_ref().map(|c| c.loai.clone()) else { return };
        let goc = PathBuf::from(self.thu_muc.trim());
        // Con trỏ id của các kết quả trong khung hình này đẩy xuống kho 1 lần khi ra khỏi vòng (không ép đĩa từng file)
        struct DayKho;
        impl Drop for DayKho {
            fn drop(&mut self) {
                let _ = crate::chung::kho::kho().day();
            }
        }
        let _day = DayKho;
        // Kết quả về dồn dập (nhận lô: trả sẵn cả chục nghìn file) → mỗi khung hình xử lý tối đa ~40 ms rồi nhường vẽ,
        // giao diện không đơ
        let han = Instant::now() + Duration::from_millis(40);
        // Nhận lô: kết quả có sẵn cả, không đẩy Sheet giữa chừng (mỗi lần ghi lại cả tab vài chục nghìn dòng) — hết lần
        // chạy `ket_thuc_lan` ghi Excel + Sheet 1 lần
        let nhan_lo = self.chay.as_ref().is_some_and(|c| c.lo.is_some());
        let ma_lan = self.lan.as_ref().map_or_else(String::new, |l| l.ma.clone());

        loop {
            let Some(c) = &mut self.chay else { return };
            if Instant::now() >= han {
                ctx.request_repaint();
                return;
            }
            let sk = match c.nhan.try_recv() {
                Ok(sk) => sk,
                Err(TryRecvError::Empty) => {
                    ctx.request_repaint_after(Duration::from_millis(100));
                    return;
                }
                Err(TryRecvError::Disconnected) => SuKien::HetHang,
            };
            match sk {
                SuKien::BatDau(i) => {
                    c.bat_dau_file.insert(i, Instant::now());
                    c.truoc.insert(i, std::mem::replace(&mut self.tt[i], TrangThai::Dang));
                    // Chi tiết + 2 bảng đi theo file đang bóc — trừ khi người dùng đang sửa dở 1 file (không mất bản sửa)
                    if !self.kq.dang_sua() {
                        self.kq.i_xem = i;
                        self.kq.cuon_toi = true;
                    }
                }
                SuKien::Xong(i, kq) => {
                    let mo_hinh = if kq.mo_hinh.is_empty() { c.mo_hinh.clone() } else { kq.mo_hinh.clone() };
                    let b = BanGhi { id: self.files[i].id, lan: ma_lan.clone(), mo_hinh, ..BanGhi::tu_ket_qua(&self.files[i].ten, &loai, &kq) };
                    let _ = crate::chuc_nang::boc_tach::core::theo_id::ghi_chua_day(&goc, &b);
                    c.xong += 1;
                    c.chua_xong.remove(&i);
                    c.ok += 1;
                    c.truong_boc += kq.so_co();
                    self.tt[i] = TrangThai::Xong(b);
                    self.da_doc(i);
                    if !nhan_lo {
                        self.danh_dau_sheet();
                    }
                }
                SuKien::Loi(i, e) => {
                    // Model Pro không có trên dự án / khoá này: nói rõ chỗ đổi tên model
                    let e = match self.lan.as_ref().and_then(|l| l.model_pro.as_ref()) {
                        Some(m) if e.contains("lỗi 404") => format!("Model Pro «{m}» không gọi được (404: không có trên dự án hoặc khoá này) — ghi tên model Pro khác ở menu Kết quả › Đọc bằng Pro"),
                        _ => e,
                    };
                    let Some(c) = &mut self.chay else { return };
                    let _ = crate::chuc_nang::boc_tach::core::theo_id::ghi_chua_day(&goc, &BanGhi { id: self.files[i].id, lan: ma_lan.clone(), mo_hinh: c.mo_hinh.clone(), ..BanGhi::loi(&self.files[i].ten, &loai, self.files[i].so_trang, &e) });
                    c.xong += 1;
                    c.chua_xong.remove(&i);
                    // Đọc lại bị lỗi: giữ kết quả tốt cũ (jsonl cũng giữ bản tốt), không đẩy dòng lỗi lên Sheet
                    match c.truoc.remove(&i) {
                        Some(cu @ TrangThai::Xong(_)) => self.tt[i] = cu,
                        _ => {
                            self.tt[i] = TrangThai::Loi(e);
                            self.da_doc(i);
                            if !nhan_lo {
                                self.danh_dau_sheet();
                            }
                        }
                    }
                }
                SuKien::DungSom(l) => c.dung_som = Some(l),
                SuKien::LoaiMoHinh(l) => c.loai_mo_hinh.push(l),
                SuKien::HetHang => {
                    self.xong_nguon(cfg, ctx);
                    return;
                }
            }
        }
    }

    /// Xong 1 thư mục nguồn: đẩy kết quả của thư mục này, cộng số liệu vào lần chạy rồi sang nguồn kế. Hết hàng đợi, bấm
    /// Dừng hoặc mọi mô hình hỏng → kết thúc cả lần chạy (không trừ lượt / gửi tin / ghi Excel riêng từng nguồn).
    fn xong_nguon(&mut self, cfg: &CauHinhBocTach, ctx: &egui::Context) {
        let Some(c) = self.chay.take() else { return };
        self.ms_chay_sao_luu.store(c.bat_dau.elapsed().as_millis() as u64, std::sync::atomic::Ordering::Relaxed);
        self.len_bucket_ngay();
        self.cong_don(&c);
        if let Some(job) = &c.lo {
            self.xong_nhan_lo(job);
        }
        let dung = c.dung.load(std::sync::atomic::Ordering::Relaxed);
        if let Some(l) = &mut self.lan {
            l.da_xong += 1;
            l.loai_mo_hinh.extend(c.loai_mo_hinh.iter().cloned());
            if c.dung_som.is_some() {
                l.dung_som = c.dung_som.clone();
            }
            if dung || c.dung_som.is_some() {
                l.hang_doi.clear();
            }
            // Người dùng bấm Dừng: tổng kết ghi "Đã dừng bóc tách" (không phải "xong"), nhắc cách đọc nốt
            if dung && l.dung_som.is_none() {
                l.dung_som = Some("Đã bấm Dừng — file chưa đọc giữ nguyên, bấm Tiếp tục để đọc nốt".into());
            }
        }
        // Nguồn kế đổi thư mục đang xem: sao lưu trạm của thư mục này ghi nốt ngay
        self.chot_sao_luu();
        self.tiep_nguon(cfg, ctx);
        if self.chay.is_none() {
            self.ket_thuc_lan(cfg);
        } else {
            ctx.request_repaint();
        }
    }

    /// Cộng số liệu của nguồn vừa chạy xong vào lần chạy.
    fn cong_don(&mut self, c: &DangChay) {
        let loai = &c.loai;
        let (mut ok, mut loi, mut co, mut thieu) = (0, 0, 0, 0);
        for t in &self.tt {
            match t {
                TrangThai::Xong(b) => {
                    ok += 1;
                    let n = b.gia_tri.values().filter(|g| !g.is_empty()).count();
                    co += n;
                    thieu += usize::from(n < loai.truong.len());
                }
                TrangThai::Loi(_) => loi += 1,
                _ => {}
            }
        }
        let trang: usize = c.ds.iter().filter(|&&i| matches!(self.tt[i], TrangThai::Xong(_))).map(|&i| self.so_trang_se_doc(self.files[i].so_trang)).sum();
        let tong_file = self.files.len();
        let Some(l) = &mut self.lan else { return };
        let k = &mut l.cong;
        k.tong += tong_file;
        k.ok += ok;
        k.loi += loi;
        k.trang += trang;
        k.truong_co += co;
        k.truong_tong += ok * loai.truong.len();
        k.thieu += thieu;
        k.so_file_chay += c.xong;
        k.so_file_ds += c.ds.len();
        k.ok_chay += c.ok;
    }

    /// Hết lần chạy profile: ghi Excel gộp, tính lượt license, gửi 1 tin trạm, mở tổng kết.
    fn ket_thuc_lan(&mut self, cfg: &CauHinhBocTach) {
        let Some(l) = self.lan.take() else { return };
        self.thoi_gian_chay = Some(l.bat_dau.elapsed());
        self.ghi_excel(cfg);
        // Sheet có ngay các dòng cuối, không đợi hết khoảng 1 phút
        for ds in self.sheet.iter().map(|s| &s.ds).chain(self.sao_luu.iter()) {
            ds.ghi_ngay();
        }
        self.len_bucket_ngay();
        if let Some(lic) = &l.license {
            self.license.ket_thuc(lic, l.cong.ok_chay > 0);
        }
        let ten_nguon = if self.nhieu_nguon() {
            self.profile_hien_tai(cfg).map_or_else(|| "Profile".to_string(), |p| p.ten.clone())
        } else {
            Path::new(self.thu_muc.trim()).file_name().map_or_else(|| self.thu_muc.clone(), |s| s.to_string_lossy().into_owned())
        };
        let k = &l.cong;
        let token = lan_chay::tong_token(&lan_chay::bo_dem(&l.mau));
        let tab_sheet = (!self.sheet.is_empty()).then(|| self.tab_sheet.clone());
        let mut tk = TongKet {
            ten_nguon,
            tong: k.tong,
            ok: k.ok,
            loi: k.loi,
            trang: k.trang,
            loai: l.loai.ten.clone(),
            truong_co: k.truong_co,
            truong_tong: k.truong_tong,
            thieu: k.thieu,
            mo_hinh: l.ten_mo_hinh.clone(),
            thoi_gian: l.bat_dau.elapsed(),
            so_file_chay: k.so_file_chay,
            dung_som: l.dung_som.clone(),
            loai_mo_hinh: l.loai_mo_hinh.clone(),
            excel: self.excel.clone(),
            tab_sheet,
            co_telegram: false,
            token,
            luc: chrono::Local::now().format("%d/%m/%Y %H:%M").to_string(),
        };
        tk.co_telegram = k.ok_chay > 0 && {
            let (thu_muc, ten_loai, mo_hinh) = (l.thu_muc_dau.clone(), l.loai.ten.clone(), l.ten_mo_hinh.clone());
            let (van_ban, ok, loi, trang, truong, tg) = (k.so_file_ds, k.ok_chay, k.so_file_chay.saturating_sub(k.ok_chay), tk.trang, (tk.truong_co, tk.truong_tong), tk.thoi_gian);
            self.license.thong_ke("thong_ke_boc_tach", move |_| crate::chung::tram::so_lieu_boc_tach(&thu_muc, &ten_loai, &mo_hinh, van_ban, ok, loi, trang, truong, tg))
        };
        self.tong_ket = Some(tk);
    }

    /// Dữ liệu đổi → bật cờ; luồng đồng bộ ghi lại cả tab tối đa 1 lần / phút (không gọi API ở đây).
    fn danh_dau_sheet(&self) {
        for ds in self.sheet.iter().map(|s| &s.ds).chain(self.sao_luu.iter()) {
            ds.danh_dau();
        }
    }

    /// Bảng ghi lên Google Sheet: profile nhiều nguồn nhận dòng của MỌI nguồn (cột đầu "Nguồn"), 1 nguồn = như file Excel.
    /// Bảng nộp cho Sheet người dùng: cột Đường dẫn (khoá) + Trạng thái đứng đầu; dòng đọc / sửa trong phiên này
    /// đứng trước (thay dòng trên Sheet), kết quả cũ trên máy sau (chỉ thêm nếu Sheet chưa có).
    fn bang_sheet(&self, loai: &LoaiTaiLieu) -> BangGhi {
        let nhieu = self.nhieu_nguon();
        use crate::chuc_nang::boc_tach::core::diem_tin_cay;
        // Đường dẫn (khoá) · Trạng thái · Độ tin cậy · các cột như Excel (ô cần kiểm: tô nền theo điểm, không có cột riêng)
        let mut tieu_de = [tron_sheet::COT_DUONG_DAN, tron_sheet::COT_TRANG_THAI, tron_sheet::COT_DO_TIN_CAY].map(String::from).to_vec();
        tieu_de.extend(if nhieu { excel::tieu_de_nhieu_nguon(loai, true) } else { excel::tieu_de(loai, true) });
        let nguon: Vec<usize> = if nhieu { (0..self.nguon_lam.len()).collect() } else { vec![self.i_nguon] };
        let (mut thay, mut them) = (Vec::new(), Vec::new());
        let mut to_o = HashMap::new();
        for j in nguon {
            let nhan = self.nguon_lam.get(j).map_or_else(String::new, |n| n.nhan.clone());
            for d in self.dong_cua_nguon(j, loai) {
                let khoa = self.khoa_file(j, &d.ten_file);
                let dtc = d.do_tin_cay().filter(|_| d.loi.is_none());
                let tt = diem_tin_cay::trang_thai(d.loi.is_some(), dtc).to_string();
                let mut dong = vec![khoa.clone(), tt, dtc.map_or_else(String::new, |x| x.to_string())];
                dong.extend(if nhieu { excel::dong_chu_nhieu_nguon(&nhan, &d, true) } else { excel::dong_chu(&d, true) });
                let o: Vec<tron_sheet::ToO> = loai.truong.iter().zip(&d.gia_tri).zip(&d.diem).filter_map(|((t, g), x)| x.clone().map(|diem| tron_sheet::ToO { cot: t.ten_cot.clone(), gia_tri: g.clone(), diem })).collect();
                if !o.is_empty() {
                    to_o.insert(khoa.clone(), o);
                }
                if self.doc_lan_nay.contains(&khoa) { thay.push(dong) } else { them.push(dong) }
            }
        }
        let so_thay = thay.len();
        thay.extend(them);
        BangGhi { tieu_de, dong: thay, so_thay, to_o, thay_het: false }
    }

    /// Đường dẫn đầy đủ của file `ten` (tương đối trong nguồn `j`): thư mục máy → đường dẫn trên máy; kho →
    /// `bucket/thư-mục/tên` (không phụ thuộc thư mục đệm tải về).
    pub(crate) fn khoa_file(&self, j: usize, ten: &str) -> String {
        use crate::chuc_nang::boc_tach::core::profile::ViTriNguon;
        match self.nguon_lam.get(j).map(|n| &n.vi_tri) {
            Some(ViTriNguon::Kho(k)) => {
                let tt = k.tien_to.trim().trim_matches('/');
                if tt.is_empty() { format!("{}/{ten}", k.bucket.trim()) } else { format!("{}/{tt}/{ten}", k.bucket.trim()) }
            }
            Some(ViTriNguon::May { thu_muc }) => Path::new(thu_muc.trim()).join(ten).display().to_string(),
            None => Path::new(self.thu_muc.trim()).join(ten).display().to_string(),
        }
    }

    /// Sheet có sẵn sẽ ghi lần chạy này (chọn lúc chạy, hoặc Sheet chỉ định của profile) kèm tab; `None` = tạo Sheet
    /// mới / không ghi Sheet.
    pub(crate) fn sheet_co_san(&self, cfg: &CauHinhBocTach) -> Option<(String, String)> {
        if self.khong_sheet {
            return None;
        }
        let p = self.profile_hien_tai(cfg)?;
        let chinh = p.sheet.iter().find(|s| s.bat && !s.la_cu());
        let link = match &self.sheet_dich {
            Some(c) => c.link.clone(),
            None => chinh.filter(|s| !s.tao_moi).map(|s| s.link.trim().to_string())?,
        };
        let tab = self.sheet_dich.as_ref().map(|c| c.tab.trim().to_string()).filter(|t| !t.is_empty()).or_else(|| chinh.map(|s| s.tab.trim().to_string()).filter(|t| !t.is_empty())).unwrap_or_else(|| self.tab_mac_dinh(cfg));
        Some((link, tab))
    }

    /// Tab ghi khi không đặt tên: tên thư mục nguồn (1 nguồn) / tên profile (nhiều nguồn).
    pub(crate) fn tab_mac_dinh(&self, cfg: &CauHinhBocTach) -> String {
        if self.nhieu_nguon() {
            return self.profile_hien_tai(cfg).map_or_else(String::new, |p| p.ten.trim().to_string());
        }
        self.nguon_lam.get(self.i_nguon).map_or_else(|| Path::new(self.thu_muc.trim()).file_name().map_or_else(|| excel::TAB.to_string(), |s| s.to_string_lossy().into_owned()), |n| n.nhan.clone())
    }

    /// Nơi đọc trạng thái hàng đợi: Sheet đích (link, tab); không có Sheet mà Excel đã có → ("", tab Excel).
    fn dich_trang_thai(&self, cfg: &CauHinhBocTach) -> Option<(String, String)> {
        self.sheet_co_san(cfg).or_else(|| self.duong_dan_excel(cfg).filter(|f| f.exists()).map(|_| (String::new(), self.tab_excel_ghi())))
    }

    /// Mỗi khung hình: Sheet đích có sẵn đổi → đọc lại trạng thái từng file ở luồng nền; nhận kết quả khi xong.
    pub(crate) fn theo_doi_sheet_tt(&mut self, cfg: &CauHinhBocTach, ctx: &egui::Context) {
        let dich = self.dich_trang_thai(cfg);
        match (&dich, &self.sheet_tt) {
            (None, _) => self.sheet_tt = None,
            // Cùng Sheet: đọc lại khi app vừa ghi xong lên Sheet (sau lần đọc trước)
            (Some((l, t)), Some(d)) if d.link == *l && d.tab == *t => {
                let moi_ghi = !d.dang() && self.sheet.iter().any(|s| !s.ds.con_cho() && s.ds.trang_thai().lan_ghi.is_some_and(|g| g > d.luc));
                if moi_ghi {
                    self.doc_sheet_tt(cfg, l.clone(), t.clone(), ctx);
                }
            }
            (Some((l, t)), _) => self.doc_sheet_tt(cfg, l.clone(), t.clone(), ctx),
        }
        if let Some(d) = &mut self.sheet_tt {
            if let Some(n) = &d.nhan {
                match n.try_recv() {
                    Ok((kq, tu_excel)) => {
                        d.tu_excel = tu_excel;
                        d.kq = Some(kq.map(Arc::new));
                        d.nhan = None;
                    }
                    Err(TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(200)),
                    Err(TryRecvError::Disconnected) => d.nhan = None,
                }
            }
        }
    }

    /// Đọc (lại) trạng thái từng file trên Sheet `link` › `tab` ở luồng nền.
    pub(crate) fn doc_sheet_tt(&mut self, cfg: &CauHinhBocTach, link: String, tab: String, ctx: &egui::Context) {
        let (gui, nhan) = mpsc::channel();
        // Có Sheet: đọc Sheet; Sheet không đọc được (mất mạng, lỗi quyền…) hoặc không tick Sheet → đọc Excel
        let co_sheet = !link.is_empty();
        let d = if link.is_empty() { Err(String::new()) } else { dich_sa(cfg, &link, &tab) };
        let excel_f = self.duong_dan_excel(cfg).filter(|f| f.exists());
        let tab_excel = self.tab_excel_ghi();
        let ctx2 = ctx.clone();
        std::thread::spawn(move || {
            let tu_sheet = d.and_then(|d| d.doc_bang()).map(|b| tron_sheet::trang_thai_theo_khoa(&b));
            // Đã gán Sheet mà đọc lỗi: báo lỗi, không chuyển sang Excel (Excel có thể cũ hơn → gửi đọc thừa file đã OK)
            let kq = match (tu_sheet, excel_f) {
                (Ok(m), _) => (Ok(m), false),
                (Err(e), _) if co_sheet => (Err(format!("Không đọc được Google Sheet: {e}")), false),
                (Err(_), Some(f)) => (excel::doc_bang_tab(&f, &tab_excel).map(|b| tron_sheet::trang_thai_theo_khoa(&b)).map_err(|e| format!("Không đọc được file Excel: {e}")), true),
                (Err(e), None) => (Err(e), false),
            };
            let _ = gui.send(kq);
            ctx2.request_repaint();
        });
        let kq = self.sheet_tt.as_ref().filter(|d| d.link == link && d.tab == tab).and_then(|d| d.kq.clone());
        self.sheet_tt = Some(DocTrangThaiSheet { link, tab, luc: std::time::SystemTime::now(), nhan: Some(nhan), tu_excel: false, kq });
    }

    /// Đọc lại trạng thái trên Sheet đích (người duyệt vừa sửa cột Trạng thái / xoá dòng ngoài app), trừ khi đang đọc.
    pub(crate) fn doc_lai_sheet_tt(&mut self, cfg: &CauHinhBocTach, ctx: &egui::Context) {
        if self.sheet_tt.as_ref().is_some_and(DocTrangThaiSheet::dang) {
            return;
        }
        match self.dich_trang_thai(cfg) {
            Some((link, tab)) => self.doc_sheet_tt(cfg, link, tab, ctx),
            // Không còn Sheet / Excel (bỏ tick, file Excel bị xoá): bỏ trạng thái cũ, dùng kết quả trên máy
            None => self.sheet_tt = None,
        }
    }

    /// Chạy theo trạng thái trên Sheet đích ở mọi nguồn của profile; `pro` = đọc bằng mô hình Pro (kết quả thay cả dòng,
    /// chấm lại điểm).
    pub(crate) fn chay_theo_sheet(&mut self, chon: ChonSheet, pro: bool, cfg: &CauHinhBocTach, khoa: &BTreeMap<String, String>, ctx: &egui::Context) {
        let Some(Ok(ok)) = self.sheet_tt.as_ref().and_then(|d| d.kq.clone()) else { return };
        let ds = self.chi_so_theo_sheet(&ok, chon);
        self.ke_hoach.nguon_khac = self.nhieu_nguon().then(|| DsChay::TheoSheet { ok: ok.clone(), chon });
        self.ke_hoach.chay_lai_loi = false;
        self.ke_hoach.pro = pro;
        self.bat_dau(ds, cfg, khoa, ctx);
        // Không bắt đầu được (hết lượt, lỗi…): lần bấm chạy thường sau không bị dính Pro
        if self.lan.is_none() && self.cho_chay.is_none() {
            self.ke_hoach.pro = false;
        }
    }

    /// Trạng thái OK từng file để chọn file khi bấm chạy, theo thứ tự ưu tiên: Google Sheet đích → file Excel → kết quả
    /// đã lưu trên máy (không có Sheet lẫn Excel). Sheet / Excel đang đọc → `Dang`; đọc lỗi → `Loi` (không tự chuyển nguồn).
    pub(crate) fn nguon_ok(&self) -> NguonOk {
        match &self.sheet_tt {
            Some(d) if d.dang() => NguonOk::Dang,
            Some(d) => match &d.kq {
                Some(Ok(ok)) => NguonOk::San { nguon: if d.tu_excel { "file Excel kết quả" } else { "Google Sheet" }, ok: ok.clone() },
                Some(Err(e)) => NguonOk::Loi(e.clone()),
                None => NguonOk::Dang,
            },
            None => NguonOk::San { nguon: "kết quả đã lưu trên máy", ok: Arc::new(self.ok_tren_may()) },
        }
    }

    /// Khoá đường dẫn → OK theo kết quả trên máy (cùng cách tính cột Trạng thái ghi ra Sheet), mọi nguồn của profile.
    fn ok_tren_may(&self) -> HashMap<String, bool> {
        use crate::chuc_nang::boc_tach::core::diem_tin_cay;
        let Some(loai) = self.loai_chon() else { return HashMap::new() };
        let nguon: Vec<usize> = if self.nhieu_nguon() { (0..self.nguon_lam.len()).collect() } else { vec![self.i_nguon] };
        let mut ok = HashMap::new();
        for j in nguon {
            for d in self.dong_cua_nguon(j, loai) {
                let tt = diem_tin_cay::trang_thai(d.loi.is_some(), d.do_tin_cay().filter(|_| d.loi.is_none()));
                ok.insert(self.khoa_file(j, &d.ten_file), tt == tron_sheet::TT_OK);
            }
        }
        ok
    }

    /// File của nguồn đang xem cần đọc theo trạng thái trên Sheet.
    pub(crate) fn chi_so_theo_sheet(&self, ok: &HashMap<String, bool>, chon: ChonSheet) -> Vec<usize> {
        (0..self.files.len())
            .filter(|&i| match (ok.get(&self.khoa_file(self.i_nguon, &self.files[i].ten)), chon) {
                (None, ChonSheet::ChiChuaOk) => false,
                (None, _) => true,
                (Some(da_ok), ChonSheet::ChuaOkHoacMoi | ChonSheet::ChiChuaOk) => !da_ok,
                (Some(_), ChonSheet::ChiMoi) => false,
            })
            .collect()
    }

    /// File `i` của nguồn đang xem vừa đọc / sửa: dòng của nó thay dòng cùng khoá trên Sheet.
    fn da_doc(&mut self, i: usize) {
        if let Some(f) = self.files.get(i) {
            let k = self.khoa_file(self.i_nguon, &f.ten);
            self.doc_lan_nay.insert(k);
        }
    }

    /// Dòng của thư mục đang xem (bản sao lưu trạm theo thư mục).
    fn dong_thu_muc(&self, loai: &LoaiTaiLieu) -> Vec<Vec<String>> {
        (0..self.files.len()).filter_map(|i| self.dong_excel(i, loai)).map(|d| excel::dong_chu(&d, true)).collect()
    }

    /// Mỗi khung hình: luồng đồng bộ xin bảng → nộp toàn bộ dòng hiện có (giống file Excel) rồi luồng ghi lại cả tab.
    pub(crate) fn nop_sheet(&self) {
        let Some(loai) = self.loai_chon() else { return };
        let xin_sheet: Vec<&DongBoSheet> = self.sheet.iter().map(|s| &s.ds).filter(|ds| ds.xin_bang()).collect();
        if !xin_sheet.is_empty() {
            let mut b = self.bang_sheet(loai);
            b.thay_het = self.day_thay_het.take();
            for ds in xin_sheet {
                ds.nop(b.clone());
            }
        }
        if let Some(ds) = self.sao_luu.as_ref().filter(|ds| ds.xin_bang()) {
            ds.nop(BangGhi::moi(excel::tieu_de(loai, true), self.dong_thu_muc(loai)));
        }
    }

    /// Sắp bỏ các đồng bộ (đóng app / lần chạy mới): nộp bảng cuối cho đồng bộ còn thay đổi chưa ghi, để không mất các
    /// dòng của phút cuối. `cho` = chờ ghi xong tối đa chừng đó (đóng app: tiến trình thoát là luồng nền dừng).
    pub(crate) fn chot_sheet(&self, cho: Option<Duration>) {
        let Some(loai) = self.loai_chon() else { return };
        let con: Vec<&DongBoSheet> = self.sheet.iter().map(|s| &s.ds).filter(|ds| ds.con_cho()).collect();
        if !con.is_empty() {
            let b = self.bang_sheet(loai);
            for ds in &con {
                ds.chot(b.clone());
            }
        }
        self.chot_sao_luu();
        if let Some(han) = cho {
            let het = Instant::now() + han;
            for ds in self.sheet.iter().map(|s| &s.ds).chain(self.sao_luu.iter()) {
                ds.cho_ghi_xong(het.saturating_duration_since(Instant::now()));
            }
        }
    }

    /// Bản sao lưu trạm của thư mục đang xem: nộp bảng cuối trước khi sang thư mục khác.
    fn chot_sao_luu(&self) {
        let (Some(loai), Some(ds)) = (self.loai_chon(), self.sao_luu.as_ref().filter(|ds| ds.con_cho())) else { return };
        ds.chot(BangGhi::moi(excel::tieu_de(loai, true), self.dong_thu_muc(loai)));
    }

    /// Trạng thái gộp của các Sheet đang ghi (bảng đáy): lần ghi sớm nhất, có thay đổi chờ ghi nếu Sheet nào còn chờ.
    pub(crate) fn trang_thai_sheet(&self) -> Option<TrangThaiGui> {
        let ds: Vec<TrangThaiGui> = self.sheet.iter().map(|s| s.ds.trang_thai()).collect();
        if ds.is_empty() {
            return None;
        }
        Some(TrangThaiGui {
            so_dong: ds.iter().map(|t| t.so_dong).max().unwrap_or(0),
            lan_ghi: if ds.iter().any(|t| t.lan_ghi.is_none()) { None } else { ds.iter().filter_map(|t| t.lan_ghi).min() },
            con_doi: ds.iter().any(|t| t.con_doi),
            loi: ds.iter().find_map(|t| t.loi.clone()),
        })
    }

    /// ReOCR: đọc lại file `i` bằng mô hình đầu tiên của profile (luồng nền); kết quả thay vào bảng + chi tiết.
    pub(super) fn doc_lai(&mut self, i: usize, cfg: &CauHinhBocTach, khoa: &BTreeMap<String, String>, ctx: &egui::Context) {
        let (Some(loai), true) = (self.loai_chon().cloned(), i < self.files.len()) else { return };
        let Some((ten_mh, kn, anh)) = self.mo_hinh_don(cfg, khoa) else {
            self.thong_bao_ngan("Profile chưa có mô hình đọc thường nào dùng được (profile chỉ có Gemini theo lô: thêm 1 mô hình Gemini vào Kho)");
            return;
        };
        self.kq.mo_hinh_doc_lai = format!("{ten_mh} · {}", kn.model);
        let Some(f) = self.files.get(i) else { return };
        let (pdf, ctx2) = (f.duong_dan.clone(), ctx.clone());
        let (gui, nhan) = mpsc::channel();
        std::thread::spawn(move || {
            let kq = crate::chuc_nang::boc_tach::core::chay::doc_file(&pdf, &loai, &anh, &kn, &AtomicBool::new(false)).map_err(|e| e.to_string());
            let _ = gui.send(kq);
            ctx2.request_repaint();
        });
        self.kq.truoc_doc_lai = Some(std::mem::replace(&mut self.tt[i], TrangThai::Dang));
        self.kq.loi_doc_lai = None;
        self.kq.sua = None;
        self.kq.doc_lai = Some((i, nhan));
    }

    /// Nhận kết quả ReOCR: ghi jsonl, Excel, ghi đè dòng Sheet của file đó.
    pub(crate) fn nhan_doc_lai(&mut self, ctx: &egui::Context, cfg: &CauHinhBocTach, khoa: &BTreeMap<String, String>) {
        let Some((i, nhan)) = &self.kq.doc_lai else { return };
        let i = *i;
        let kq = match nhan.try_recv() {
            Ok(kq) => kq,
            Err(TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(100));
                return;
            }
            Err(TryRecvError::Disconnected) => Err("Đọc lại dừng bất thường".into()),
        };
        self.kq.doc_lai = None;
        let Some(loai) = self.loai_chon().cloned() else { return };
        let ten = self.files[i].ten.clone();
        let truoc = self.kq.truoc_doc_lai.take();
        let b = match kq {
            Ok(kq) => BanGhi { lan: format!("ReOCR {}", chrono::Local::now().format("%Y%m%d-%H%M%S")), mo_hinh: self.kq.mo_hinh_doc_lai.clone(), ..BanGhi::tu_ket_qua(&ten, &loai, &kq) },
            Err(e) => {
                // ReOCR lỗi: giữ kết quả tốt cũ, báo lỗi ở thanh chi tiết
                if let Some(cu @ TrangThai::Xong(_)) = truoc {
                    self.tt[i] = cu;
                    self.kq.loi_doc_lai = Some((i, e));
                    return;
                }
                BanGhi::loi(&ten, &loai, self.files[i].so_trang, &e)
            }
        };
        let b = BanGhi { id: self.files[i].id, ..b };
        let _ = crate::chuc_nang::boc_tach::core::theo_id::ghi(Path::new(self.thu_muc.trim()), &b);
        self.tt[i] = match &b.loi {
            Some(e) => TrangThai::Loi(e.clone()),
            None => TrangThai::Xong(b),
        };
        self.kq.sua = None;
        self.ghi_excel(cfg);
        self.sua_sheet(i, cfg, khoa, ctx);
    }

    /// Sửa 1 file (Lưu / ReOCR) ngoài lượt chạy: chưa có đồng bộ Sheet thì tạo, rồi bật cờ.
    pub(super) fn sua_sheet(&mut self, i: usize, cfg: &CauHinhBocTach, khoa: &BTreeMap<String, String>, ctx: &egui::Context) {
        if self.sheet.is_empty() && self.loi_sheet.is_none() {
            self.tao_sheet(cfg, khoa, ctx);
        }
        self.da_doc(i);
        if self.sao_luu.is_none() {
            let mo_hinh = self.ten_mo_hinh_profile(cfg);
            self.tao_sao_luu(cfg, ctx, &mo_hinh);
        }
        self.danh_dau_sheet();
    }

    /// Dòng Excel / Sheet của file `i` của nguồn đang xem (đã đọc xong hoặc lỗi).
    fn dong_excel(&self, i: usize, loai: &LoaiTaiLieu) -> Option<DongExcel> {
        dong_tu_trang_thai(&self.files[i], Path::new(self.thu_muc.trim()), loai, self.tt.get(i)?)
    }

    /// Dòng của nguồn `j`: nguồn đang xem lấy từ bảng trạng thái, nguồn khác đọc từ kết quả đã lưu trong thư mục đó
    /// (kết quả ghi xuống đĩa ngay sau từng file nên luôn đủ).
    fn dong_cua_nguon(&self, j: usize, loai: &LoaiTaiLieu) -> Vec<DongExcel> {
        if j == self.i_nguon {
            return (0..self.files.len()).filter_map(|i| self.dong_excel(i, loai)).collect();
        }
        let Some(n) = self.nguon_lam.get(j) else { return Vec::new() };
        let goc = Path::new(n.thu_muc.trim());
        let da_luu = luu::doc(&luu::file_jsonl(goc), &loai.ten);
        n.files
            .iter()
            .filter_map(|f| {
                let b = da_luu.get(&f.ten)?;
                let tt = match &b.loi {
                    Some(e) => TrangThai::Loi(e.clone()),
                    None => TrangThai::Xong(b.clone()),
                };
                dong_tu_trang_thai(f, goc, loai, &tt)
            })
            .collect()
    }

    /// Dòng của mọi nguồn của profile, kèm tên nguồn (cột "Nguồn").
    fn tat_ca_dong(&self, loai: &LoaiTaiLieu) -> Vec<(String, DongExcel)> {
        (0..self.nguon_lam.len()).flat_map(|j| self.dong_cua_nguon(j, loai).into_iter().map(move |d| (self.nguon_lam[j].nhan.clone(), d))).collect()
    }

    // ----- Excel -----

    /// Thư mục ghi Excel của profile; trống → Desktop (nhiều nguồn / nguồn kho không có "cạnh thư mục nguồn" để dùng).
    pub(crate) fn thu_muc_excel(&self, cfg: &CauHinhBocTach) -> PathBuf {
        let khai = self.profile_hien_tai(cfg).map(|p| p.thu_muc_excel.trim().to_string()).unwrap_or_default();
        if !khai.is_empty() {
            return PathBuf::from(khai);
        }
        if !cfg.thu_muc_mac_dinh.trim().is_empty() {
            return PathBuf::from(cfg.thu_muc_mac_dinh.trim());
        }
        match crate::chuc_nang::scan_canon::core::ho_so::thu_muc_desktop() {
            d if !d.is_empty() => PathBuf::from(d),
            _ => Path::new(self.thu_muc.trim()).parent().map_or_else(|| PathBuf::from("."), Path::to_path_buf),
        }
    }

    /// Excel của profile 1 nguồn theo mẫu tên ở Nâng cao; thư mục Excel trống → cạnh thư mục nguồn (nguồn kho → Desktop).
    pub(crate) fn duong_dan_excel_mot_nguon(&self, cfg: &CauHinhBocTach) -> Option<PathBuf> {
        let p = self.profile_hien_tai(cfg)?;
        if self.thu_muc.trim().is_empty() {
            return None;
        }
        let goc = Path::new(self.thu_muc.trim());
        let ten_nguon = self.nguon_lam.get(self.i_nguon).map_or_else(|| goc.file_name().map_or_else(String::new, |s| s.to_string_lossy().into_owned()), |n| n.nhan.clone());
        let thu_muc_excel = if p.thu_muc_excel.trim().is_empty() && (self.nguon.is_some() || !cfg.thu_muc_mac_dinh.trim().is_empty()) { self.thu_muc_excel(cfg).display().to_string() } else { p.thu_muc_excel.clone() };
        Some(lan_chay::duong_dan_mot_nguon(goc, &ten_nguon, &thu_muc_excel, p.mau_excel(&cfg.mau_ten_excel), &p.ten, &chrono::Local::now()))
    }

    /// File Excel gộp của lần chạy nhiều nguồn gần nhất của profile (bản ghi `.boc_tach_lan_chay.json`); chưa có → tên mới theo
    /// giờ hiện tại.
    fn excel_nhieu(&self, cfg: &CauHinhBocTach, p: &ProfileBocTach) -> PathBuf {
        let thu_muc = self.thu_muc_excel(cfg);
        match lan_chay::doc_lan_chay(&thu_muc, &p.ma) {
            Some(b) => PathBuf::from(b.excel),
            None => lan_chay::duong_dan_nhieu_nguon(&thu_muc, &p.ten, &p.ten_excel, &chrono::Local::now()),
        }
    }

    /// Chốt file Excel của lần chạy nhiều nguồn lúc bắt đầu: tên `<profile>_<yyyymmdd_HHMM>`; chạy lại file lỗi giữ file cũ.
    fn chot_excel_nhieu(&mut self, cfg: &CauHinhBocTach, p: &ProfileBocTach, luc: &chrono::DateTime<chrono::Local>, giu_cu: bool) {
        let thu_muc = self.thu_muc_excel(cfg);
        if giu_cu && lan_chay::doc_lan_chay(&thu_muc, &p.ma).is_some() {
            return;
        }
        let f = lan_chay::duong_dan_nhieu_nguon(&thu_muc, &p.ten, &p.ten_excel, luc);
        let b = BanGhiLanChay { excel: f.display().to_string(), bat_dau: luc.format("%d/%m/%Y %H:%M:%S").to_string() };
        if let Err(e) = lan_chay::ghi_lan_chay(&thu_muc, &p.ma, &b) {
            self.thong_bao_ngan(&format!("Không ghi được bản ghi lần chạy: {e}"));
        }
    }

    /// Ghi lại toàn bộ Excel từ kết quả hiện có (chạy xong / Lưu sửa tay / đọc lại). 1 nguồn: file theo mẫu tên; nhiều nguồn:
    /// 1 file 1 sheet gộp mọi nguồn (cột đầu "Nguồn"), đúng file đã chốt lúc bắt đầu chạy.
    pub(crate) fn ghi_excel(&mut self, cfg: &CauHinhBocTach) {
        let Some(loai) = self.loai_chon().cloned() else { return };
        let Some(f) = self.duong_dan_excel(cfg) else { return };
        let b = self.bang_sheet(&loai);
        if b.dong.is_empty() {
            return;
        }
        self.excel = Some(excel::ghi_tron_tab(&f, &self.tab_excel_ghi(), &b));
    }

    /// Tab Excel ghi lần chạy này: tab người dùng chọn ở hộp Kết quả, mặc định `Boc_tach` (chưa có thì tự tạo).
    pub(crate) fn tab_excel_ghi(&self) -> String {
        self.tab_excel.as_deref().map(str::trim).filter(|t| !t.is_empty()).unwrap_or(excel::TAB).to_string()
    }

    /// File Excel của lần chạy: nhiều nguồn → file gộp đã chốt; 1 nguồn → file theo mẫu tên.
    pub(crate) fn duong_dan_excel(&self, cfg: &CauHinhBocTach) -> Option<PathBuf> {
        if let Some(f) = &self.excel_chon {
            return Some(f.clone());
        }
        let p = self.profile_hien_tai(cfg)?;
        if self.nhieu_nguon() { Some(self.excel_nhieu(cfg, p)) } else { self.duong_dan_excel_mot_nguon(cfg) }
    }

    /// File Excel để hiện ở hộp chọn nơi ghi: như `duong_dan_excel`; chưa có nguồn thì đường dẫn dự kiến (thư mục ghi + tên theo
    /// mẫu của profile) để người dùng thấy file sẽ được tạo ở đâu.
    pub(crate) fn duong_dan_excel_hien(&self, cfg: &CauHinhBocTach) -> Option<PathBuf> {
        self.duong_dan_excel(cfg).or_else(|| {
            let p = self.profile_hien_tai(cfg)?;
            Some(lan_chay::duong_dan_nhieu_nguon(&self.thu_muc_excel(cfg), &p.ten, &p.ten_excel, &chrono::Local::now()))
        })
    }

    // ----- Google Sheet / sao lưu -----

    /// Mỗi Google Sheet đang bật của profile có 1 đồng bộ riêng. Tab: tab khai ở profile; trống → tên thư mục nguồn (1 nguồn)
    /// / tên profile (nhiều nguồn). Lỗi cấu hình → ghi vào `loi_sheet`.
    fn tao_sheet(&mut self, cfg: &CauHinhBocTach, khoa: &BTreeMap<String, String>, ctx: &egui::Context) {
        self.chot_sheet(None);
        self.sheet.clear();
        self.doc_lan_nay.clear();
        self.tab_sheet.clear();
        self.loi_sheet = None;
        let Some(p) = self.profile_hien_tai(cfg) else { return };
        if self.loai_chon().is_none() {
            return;
        }
        let nhieu = self.nhieu_nguon();
        let ten_nguon = self.nguon_lam.get(self.i_nguon).map_or_else(|| Path::new(self.thu_muc.trim()).file_name().map_or_else(|| excel::TAB.to_string(), |s| s.to_string_lossy().into_owned()), |n| n.nhan.clone());
        let (mut loi, mut tab_ds) = (Vec::new(), Vec::new());
        let bay_gio = chrono::Local::now().naive_local();
        let tab_mac_dinh = if nhieu { p.ten.trim().to_string() } else { ten_nguon.clone() };
        let tab_cua = |s: &crate::chuc_nang::boc_tach::core::profile::SheetProfile| if s.tab.trim().is_empty() { tab_mac_dinh.clone() } else { s.tab.trim().to_string() };
        // Sheet chọn lúc chạy thay cho Sheet tạo mới / chỉ định của profile (Sheet cũ trong Kho vẫn ghi)
        let mut ds_ghi: Vec<crate::chuc_nang::boc_tach::core::profile::SheetProfile> = p.sheet.iter().filter(|s| s.bat).cloned().collect();
        if self.khong_sheet {
            ds_ghi.clear();
        }
        if let (Some(c), false) = (&self.sheet_dich, self.khong_sheet) {
            let tab = Some(c.tab.clone()).filter(|t| !t.trim().is_empty()).or_else(|| ds_ghi.iter().find(|s| !s.la_cu()).map(|s| s.tab.clone())).unwrap_or_default();
            ds_ghi.retain(|s| s.la_cu());
            ds_ghi.insert(0, crate::chuc_nang::boc_tach::core::profile::SheetProfile { link: c.link.clone(), tab, ..crate::chuc_nang::boc_tach::core::profile::SheetProfile::co_san(String::new()) });
        }
        for s in &ds_ghi {
            if s.tao_moi {
                let tab = tab_cua(s);
                let ten = s.ten_sheet_moi(p.ten.trim(), &ten_nguon, bay_gio);
                match sheet_tao_moi(cfg, &ten, &tab) {
                    Ok((ghi, link)) => {
                        tab_ds.push(format!("{ten} › {tab}"));
                        self.sheet.push(SheetLam { ten: ten.clone(), tab, ds: DongBoSheet::moi(ghi, Some(ctx.clone()), self.khoang_sheet), link, tien_do: None });
                    }
                    Err(e) => loi.push(format!("Sheet mới «{ten}»: {e}")),
                }
                continue;
            }
            if !s.la_cu() {
                if s.link.trim().is_empty() {
                    loi.push("Sheet chỉ định chưa có link (sửa profile, bước 3)".into());
                    continue;
                }
                let tab = tab_cua(s);
                match dich_sa(cfg, &s.link, &tab) {
                    Ok(d) => {
                        tab_ds.push(tab.clone());
                        let link = Arc::new(std::sync::Mutex::new(s.link.trim().to_string()));
                        let ten = self.sheet_dich.as_ref().map_or_else(String::new, |c| c.ten.clone());
                        let tien_do = Some(d.tien_do.clone());
                        self.sheet.push(SheetLam { ten, tab, ds: DongBoSheet::moi(move |b| d.ghi_tron(b), Some(ctx.clone()), self.khoang_sheet), link, tien_do });
                    }
                    Err(e) => loi.push(format!("Sheet chỉ định: {e}")),
                }
                continue;
            }
            let Some(kho) = cfg.ds_sheet.iter().find(|k| k.ma == s.ma) else {
                loi.push(format!("Sheet «{}» không còn trong Kho đám mây", s.ma));
                continue;
            };
            let tab = kho.tab_ghi(&s.tab, &tab_mac_dinh);
            match tao_dich_sheet_kho(kho, khoa, &tab) {
                Ok(d) => {
                    tab_ds.push(tab.clone());
                    let link = Arc::new(std::sync::Mutex::new(kho.link.trim().to_string()));
                    let tien_do = Some(d.tien_do.clone());
                    self.sheet.push(SheetLam { ten: kho.ten.clone(), tab, ds: DongBoSheet::moi(move |b| d.ghi_tron(b), Some(ctx.clone()), self.khoang_sheet), link, tien_do });
                }
                Err(e) => loi.push(e),
            }
        }
        self.tab_sheet = tab_ds.join(", ");
        self.loi_sheet = (!loi.is_empty()).then(|| loi.join("; "));
    }

    /// Sao lưu kết quả thư mục này lên trạm (cùng nhịp cờ + 1 phút như Sheet); không có trạm thì thôi.
    fn tao_sao_luu(&mut self, _cfg: &CauHinhBocTach, ctx: &egui::Context, mo_hinh: &str) {
        self.sao_luu = None;
        let Some(loai) = self.loai_chon() else { return };
        if !self.license.co_tram() {
            return;
        }
        let (lic, thu_muc, loai, ms, mo_hinh) = (self.license.clone(), self.thu_muc.trim().to_string(), loai.clone(), self.ms_chay_sao_luu.clone(), mo_hinh.to_string());
        let chon_trang = self.chon_trang.clone();
        let ghi = move |b: &BangGhi| {
            let (td, dong) = (&b.tieu_de, &b.dong);
            let sl = so_lieu_tu_bang(&loai, &chon_trang, dong, Duration::from_millis(ms.load(std::sync::atomic::Ordering::Relaxed)));
            lic.gui_ngay("sao_luu_boc_tach", crate::chung::tram::sao_luu_boc_tach(&thu_muc, &loai.ten, &mo_hinh, td, dong, sl))
        };
        self.sao_luu = Some(DongBoSheet::moi(ghi, Some(ctx.clone()), self.khoang_sheet));
    }

    /// Dòng đáy khi đang chạy / sau khi chạy (None = chưa chạy lần nào trong danh sách này).
    pub(in crate::chuc_nang::boc_tach::gui) fn dong_trang_thai(&self, job: &mut egui::text::LayoutJob, c: &crate::chuc_nang::boc_tach::gui::kieu_red_hat::ChuDay) -> bool {
        let (thuong, dam, c_loi) = (c.thuong.clone(), c.dam.clone(), c.loi.clone());
        let n = self.loai_chon().map_or(0, |l| l.truong.len());
        let (ok, loi, co) = self.tt.iter().fold((0, 0, 0), |(o, l, c), t| match t {
            TrangThai::Xong(b) => (o + 1, l, c + b.gia_tri.values().filter(|g| !g.is_empty()).count()),
            TrangThai::Loi(_) => (o, l + 1, c),
            _ => (o, l, c),
        });
        if ok + loi == 0 {
            return false;
        }
        job.append("Đã bóc tách ", 0.0, thuong.clone());
        job.append(&format!("{}/{}", so_nguyen(ok), so_nguyen(self.files.len())), 0.0, dam.clone());
        job.append(&format!(" file{} · ", if loi > 0 { format!(" ({loi} lỗi)") } else { String::new() }), 0.0, thuong.clone());
        job.append(&format!("{}/{}", so_nguyen(co), so_nguyen(ok * n)), 0.0, dam.clone());
        job.append(" trường", 0.0, thuong.clone());
        if let Some(t) = self.thoi_gian_chay {
            job.append(" · thời gian đã bóc ", 0.0, thuong.clone());
            job.append(&crate::giao_dien::dinh_dang::gio_phut_giay(t), 0.0, dam.clone());
        }
        let _ = c_loi;
        true
    }

    /// Chip thanh đáy (bên phải đoạn "Đã bóc tách …"): Đẩy lên / Kéo về, đang bóc tách, lô. Tin đồng bộ xong tự ẩn sau
    /// 6 giây; tin lỗi giữ tới khi bấm ✕ (`dong_chip`).
    pub(crate) fn chip_day(&mut self) -> Vec<crate::chuc_nang::boc_tach::gui::chip_trang_thai::Chip> {
        use crate::chuc_nang::boc_tach::gui::chip_trang_thai::{Chip, KieuChip};
        const AN_SAU: Duration = Duration::from_secs(6);
        let mut v = Vec::new();
        if let Some((len, chu)) = self.dong_bo_hien() {
            v.push(Chip::moi(if len { KieuChip::DayLen } else { KieuChip::KeoVe }, chu));
        }
        let bay_gio = Instant::now();
        match &self.kq.tin_dong_bo {
            Some((tin, loi)) => {
                if self.kq.tin_moc.as_ref().is_none_or(|(t, _)| t != tin) {
                    self.kq.tin_moc = Some((tin.clone(), bay_gio));
                }
                if !loi && self.kq.tin_moc.as_ref().is_some_and(|(_, l)| bay_gio - *l >= AN_SAU) {
                    self.kq.tin_dong_bo = None;
                }
            }
            None => self.kq.tin_moc = None,
        }
        if let Some((tin, loi)) = &self.kq.tin_dong_bo {
            if *loi {
                v.push(Chip { chu: tin.clone(), kieu: KieuChip::Loi, dong_duoc: true });
            } else {
                v.push(Chip::moi(KieuChip::Xong, tin.clone()));
            }
        }
        if let Some(c) = &self.chay {
            // Nhiều nguồn: "Nguồn 2/3 · " đứng đầu; đã bóc · lỗi · thời gian đã chạy · tốc độ · còn lại dự tính · token
            let nguon = self.lan.as_ref().and_then(LanChayProfile::thu_tu_nguon).map_or_else(String::new, |(k, tong)| format!("Nguồn {k}/{tong} · "));
            let (tong, loi) = (c.ds.len(), c.xong - c.ok);
            let da_chay = c.bat_dau.elapsed();
            let (toc_do, con) = toc_do_va_con_lai(c.xong, tong, da_chay);
            let toc_do = toc_do.map_or_else(|| "–".to_string(), |v| format!("{v:.1}").replace('.', ","));
            let con = con.map_or_else(|| "đang tính".to_string(), |t| format!("~{}", crate::giao_dien::dinh_dang::gio_phut_giay(t)));
            let (vao, ra, _) = lan_chay::tong_token(&c.dem);
            let token = if vao + ra > 0 { format!(" · token {} vào / {} ra", so_nguyen(vao as usize), so_nguyen(ra as usize)) } else { String::new() };
            v.push(Chip::moi(
                KieuChip::Dang,
                format!("{nguon}Đang bóc {}/{} file · lỗi {} · đã chạy {} · {toc_do} file/phút · còn lại {con}{token}", so_nguyen(c.ok), so_nguyen(tong), so_nguyen(loi), crate::giao_dien::dinh_dang::gio_phut_giay(da_chay)),
            ));
        }
        v.extend(self.chip_lo());
        v
    }

    /// Cảnh báo đầu khung (tab bar): file lỗi · thiếu trường bắt buộc.
    pub(crate) fn canh_bao(&self) -> Option<String> {
        let loai = self.loai_chon()?;
        let loi: Vec<&str> = self.tt.iter().enumerate().filter(|(_, t)| matches!(t, TrangThai::Loi(_))).map(|(i, _)| self.files[i].ten.as_str()).collect();
        let thieu = self.tt.iter().filter(|t| matches!(t, TrangThai::Xong(b) if loai.truong.iter().any(|tr| tr.bat_buoc && b.gia_tri.get(&tr.bien).is_none_or(|g| g.is_empty())))).count();
        let mut phan = vec![];
        if !loi.is_empty() {
            let ten: Vec<&str> = loi.iter().take(2).map(|t| Path::new(t).file_name().and_then(|s| s.to_str()).unwrap_or(t)).collect();
            phan.push(format!("{} file lỗi ({}{})", loi.len(), ten.join(", "), if loi.len() > 2 { ", …" } else { "" }));
        }
        if thieu > 0 {
            phan.push(format!("{thieu} file thiếu trường bắt buộc"));
        }
        let can_xem = self.tt.iter().filter(|t| matches!(t, TrangThai::Xong(b) if b.canh_bao.is_some())).count();
        if can_xem > 0 {
            phan.push(format!("{can_xem} file có trang đọc lỗi"));
        }
        (!phan.is_empty()).then(|| format!("Kiểm tra: {}", phan.join(" · ")))
    }
}

/// Tốc độ (file / phút) và thời gian còn lại dự tính sau `xong` / `tong` file trong `da_chay`. Chưa xong file nào → chưa tính.
pub(crate) fn toc_do_va_con_lai(xong: usize, tong: usize, da_chay: Duration) -> (Option<f64>, Option<Duration>) {
    if xong == 0 || da_chay.is_zero() {
        return (None, None);
    }
    let phut = da_chay.as_secs_f64() / 60.0;
    let con = da_chay.mul_f64(tong.saturating_sub(xong) as f64 / xong as f64);
    (Some(xong as f64 / phut), Some(con))
}

/// Hàm ghi cho Sheet tạo mới trong thư mục Drive của Kho: lần ghi đầu tìm Sheet cùng tên trong thư mục (có → ghi tiếp,
/// chưa có → tạo) ở luồng nền, không chặn giao diện; lỗi (mạng, quyền) → đồng bộ thử lại sau. Trả kèm ô link để hiện nút mở.
#[allow(clippy::type_complexity)]
fn sheet_tao_moi(cfg: &CauHinhBocTach, ten: &str, tab: &str) -> Result<(Box<dyn Fn(&BangGhi) -> Result<(), String> + Send>, Arc<std::sync::Mutex<String>>), String> {
    use crate::chuc_nang::boc_tach::core::sheet::{self, DichSheet};
    let dr = &cfg.drive_sheet;
    if dr.link.trim().is_empty() {
        return Err("chưa chọn thư mục Drive (Cấu hình › Kho đám mây › Tài khoản Google)".into());
    }
    let cach = cfg.cach_ghi_drive()?;
    let (thu_muc, ten, tab) = (dr.link.trim().to_string(), ten.to_string(), tab.to_string());
    let link = Arc::new(std::sync::Mutex::new(String::new()));
    let o_link = link.clone();
    let dich: std::sync::OnceLock<DichSheet> = std::sync::OnceLock::new();
    let ghi = move |b: &BangGhi| {
        if dich.get().is_none() {
            let id = sheet::tim_hoac_tao_sheet(&cach, &thu_muc, &ten)?;
            let d = DichSheet::moi(cach.clone(), &id, &tab)?;
            *o_link.lock().unwrap() = format!("https://docs.google.com/spreadsheets/d/{id}/edit");
            let _ = dich.set(d);
        }
        dich.get().ok_or("Chưa mở được Sheet")?.ghi_tron(b)
    };
    Ok((Box::new(ghi), link))
}

#[cfg(test)]
mod tests_toc_do {
    use super::*;

    #[test]
    fn toc_do_va_con_lai_theo_file_da_xong() {
        assert_eq!(toc_do_va_con_lai(0, 10, Duration::from_secs(30)), (None, None));
        let (v, con) = toc_do_va_con_lai(4, 10, Duration::from_secs(120));
        assert_eq!(v, Some(2.0));
        assert_eq!(con, Some(Duration::from_secs(180)));
    }
}

// ----- Đồng bộ tay: Đẩy lên / Kéo về -----

/// Hướng đồng bộ tay.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HuongDongBo {
    /// Sửa đã Lưu trên máy → Excel + Google Sheet.
    Day,
    /// Google Sheet → app + Excel.
    Keo,
}

/// Hộp xác nhận Đẩy lên / Kéo về: số file, số trường sẽ đổi (đã so với Google Sheet).
pub(crate) struct XacNhanDongBo {
    pub huong: HuongDongBo,
    pub so_file: usize,
    /// `None` = không so được với Sheet (chưa có Sheet).
    pub so_truong: Option<usize>,
    /// Kéo về: file người kiểm sửa Trạng thái thành OK trên Sheet (xác nhận các ô còn tô).
    pub so_xac_nhan: usize,
    /// Kéo về: file khác Sheet nhưng đang có sửa chưa Đẩy lên (giữ bản trên máy).
    pub so_giu: usize,
    /// Bảng tab đã đọc (Kéo về áp thẳng, không đọc lại).
    pub bang: Vec<Vec<String>>,
}

/// Một file của app so với dòng cùng Đường dẫn trên Sheet.
struct KhacFile {
    i: usize,
    /// (biến, giá trị trên Sheet) của các trường khác app.
    truong: Vec<(String, String)>,
    /// Sheet ghi OK mà app còn ô cam.
    xac_nhan: bool,
    tren_sheet: bool,
}

impl ManBocTach {
    /// Số file đã Lưu có trường sửa trên máy nhưng chưa Đẩy lên Excel / Google Sheet.
    pub(crate) fn so_chua_day(&self) -> usize {
        self.tt.iter().filter(|t| matches!(t, TrangThai::Xong(b) if b.chua_day)).count()
    }

    /// Google Sheet để so / Kéo về: Sheet có sẵn của lần này / profile, không thì Sheet đang đồng bộ đã có link.
    fn sheet_keo(&self, cfg: &CauHinhBocTach) -> Option<(String, String)> {
        self.sheet_co_san(cfg).or_else(|| {
            self.sheet.iter().find_map(|s| {
                let link = s.link.lock().ok()?.trim().to_string();
                (!link.is_empty()).then(|| (link, s.tab.clone()))
            })
        })
    }

    /// Bấm Đẩy lên / Kéo về: đọc tab Google Sheet ở luồng nền để so; chưa có Sheet thì Đẩy lên chỉ đếm file (Excel).
    pub(crate) fn so_sanh_sheet(&mut self, huong: HuongDongBo, cfg: &CauHinhBocTach, ctx: &egui::Context) {
        if self.kq.doc_sheet.is_some() {
            return;
        }
        // Đẩy lên ghi lại cả tab theo bảng: không cần so với Sheet
        if huong == HuongDongBo::Day {
            self.kq.xac_nhan = Some(XacNhanDongBo { huong, so_file: self.files.len(), so_truong: None, so_xac_nhan: 0, so_giu: 0, bang: Vec::new() });
            return;
        }
        let dich = self.sheet_keo(cfg).ok_or_else(|| "Chưa có Google Sheet".to_string()).and_then(|(link, tab)| dich_sa(cfg, &link, &tab));
        let d = match dich {
            Ok(d) => d,
            Err(e) if huong == HuongDongBo::Day => {
                let _ = e;
                self.kq.xac_nhan = Some(XacNhanDongBo { huong, so_file: self.so_chua_day(), so_truong: None, so_xac_nhan: 0, so_giu: 0, bang: Vec::new() });
                return;
            }
            Err(e) => {
                self.kq.tin_dong_bo = Some((format!("Không kéo về được: {e}"), true));
                return;
            }
        };
        let (gui, nhan) = mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = gui.send(d.doc_bang());
            ctx.request_repaint();
        });
        self.kq.doc_sheet = Some((huong, nhan));
        self.kq.tin_dong_bo = None;
    }

    /// Đọc xong tab: so với app → mở hộp xác nhận.
    pub(crate) fn nhan_doc_sheet(&mut self) {
        let Some((huong, nhan)) = &self.kq.doc_sheet else { return };
        let huong = *huong;
        let bang = match nhan.try_recv() {
            Ok(b) => b,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err("luồng đọc Sheet dừng".into()),
        };
        self.kq.doc_sheet = None;
        self.kq.tin_dong_bo = None;
        let bang = match bang {
            Ok(b) => b,
            Err(e) => {
                self.kq.tin_dong_bo = Some((format!("Không đọc được Google Sheet: {e}"), true));
                return;
            }
        };
        let khac = match self.khac_sheet(&bang) {
            Ok(k) => k,
            Err(e) => {
                self.kq.tin_dong_bo = Some((e, true));
                return;
            }
        };
        let chua_day = |i: usize| matches!(self.tt.get(i), Some(TrangThai::Xong(b)) if b.chua_day);
        let x = match huong {
            HuongDongBo::Day => {
                let ds: Vec<&KhacFile> = khac.iter().filter(|k| chua_day(k.i)).collect();
                XacNhanDongBo { huong, so_file: self.so_chua_day(), so_truong: Some(ds.iter().map(|k| k.truong.len()).sum()), so_xac_nhan: 0, so_giu: 0, bang }
            }
            HuongDongBo::Keo => {
                let co = |k: &&KhacFile| k.tren_sheet && (!k.truong.is_empty() || k.xac_nhan);
                let ds: Vec<&KhacFile> = khac.iter().filter(co).filter(|k| !chua_day(k.i)).collect();
                let so_giu = khac.iter().filter(co).filter(|k| chua_day(k.i)).count();
                XacNhanDongBo { huong, so_file: ds.len(), so_truong: Some(ds.iter().map(|k| k.truong.len()).sum()), so_xac_nhan: ds.iter().filter(|k| k.xac_nhan).count(), so_giu, bang }
            }
        };
        self.kq.xac_nhan = Some(x);
    }

    /// So từng file đã đọc với dòng cùng Đường dẫn trên tab. File chưa có trên Sheet: mọi trường có giá trị là khác.
    fn khac_sheet(&self, bang: &[Vec<String>]) -> Result<Vec<KhacFile>, String> {
        use crate::chuc_nang::boc_tach::core::diem_tin_cay::MOC_OK;
        let loai = self.loai_chon().ok_or("Chưa chọn loại tài liệu")?;
        let td = bang.first().map(Vec::as_slice).unwrap_or(&[]);
        let k_dd = tron_sheet::vi_tri_cot(td, tron_sheet::COT_DUONG_DAN);
        if k_dd.is_none() && !bang.is_empty() {
            return Err("Tab Google Sheet không có cột Đường dẫn".into());
        }
        let k_tt = tron_sheet::vi_tri_cot(td, tron_sheet::COT_TRANG_THAI);
        let cot: Vec<Option<usize>> = loai.truong.iter().map(|t| tron_sheet::vi_tri_cot(td, &t.ten_cot)).collect();
        let dong: HashMap<&str, &Vec<String>> = bang.iter().skip(1).filter_map(|d| Some((d.get(k_dd?)?.trim(), d))).collect();
        let mut kq = Vec::new();
        for (i, f) in self.files.iter().enumerate() {
            let Some(TrangThai::Xong(b)) = self.tt.get(i) else { continue };
            let app = |bien: &str| b.gia_tri.get(bien).map_or("", |s| s.trim()).to_string();
            let Some(d) = dong.get(self.khoa_file(self.i_nguon, &f.ten).as_str()) else {
                let truong = loai.truong.iter().filter(|t| !app(&t.bien).is_empty()).map(|t| (t.bien.clone(), String::new())).collect();
                kq.push(KhacFile { i, truong, xac_nhan: false, tren_sheet: false });
                continue;
            };
            let o = |k: Option<usize>| k.map(|k| d.get(k).map_or("", |s| s.trim()).to_string());
            let truong = loai.truong.iter().zip(&cot).filter_map(|(t, k)| o(*k).filter(|v| *v != app(&t.bien)).map(|v| (t.bien.clone(), v))).collect();
            let xac_nhan = o(k_tt).is_some_and(|s| tron_sheet::la_ok(&s)) && b.diem.values().any(|x| x.diem < MOC_OK);
            kq.push(KhacFile { i, truong, xac_nhan, tren_sheet: true });
        }
        Ok(kq)
    }

    /// Đẩy lên (đã xác nhận): Google Sheet chỉ còn đúng bảng đang hiện — xoá sạch tab rồi ghi lại mọi dòng kèm tô màu độ
    /// tin cậy; Excel ghi lại theo bảng. Sửa tay chờ đẩy được lưu trên máy và bỏ dấu chờ.
    pub(crate) fn day_len(&mut self, cfg: &CauHinhBocTach, khoa: &BTreeMap<String, String>, ctx: &egui::Context) {
        if self.chay.is_some() || self.files.is_empty() {
            return;
        }
        let goc = PathBuf::from(self.thu_muc.trim());
        for b in self.tt.iter_mut().filter_map(|t| match t {
            TrangThai::Xong(b) if b.chua_day => Some(b),
            _ => None,
        }) {
            b.chua_day = false;
            let _ = crate::chuc_nang::boc_tach::core::theo_id::ghi(&goc, b);
        }
        if self.sheet.is_empty() && self.loi_sheet.is_none() {
            self.tao_sheet(cfg, khoa, ctx);
        }
        self.day_thay_het.set(true);
        self.danh_dau_sheet();
        self.ghi_excel(cfg);
        for ds in self.sheet.iter().map(|s| &s.ds).chain(self.sao_luu.iter()) {
            ds.ghi_ngay();
        }
        let excel = match &self.excel {
            Some(Err(e)) => format!(" · Excel lỗi: {e}"),
            _ => String::new(),
        };
        // Có Sheet: thanh đồng bộ báo tiến độ tới khi luồng nền ghi xong (`dong_bo_hien`); không có: báo ngay
        if !self.sheet.is_empty() && excel.is_empty() {
            self.kq.dang_day = Some(self.files.len());
            self.kq.tin_dong_bo = None;
            return;
        }
        let sheet = if self.sheet.is_empty() { self.loi_sheet.as_ref().map_or_else(|| " · không có Google Sheet".to_string(), |e| format!(" · Sheet lỗi: {e}")) } else { " · đang ghi lại Google Sheet".to_string() };
        // Chỉ tô đỏ khi có lỗi thật; chưa cấu hình Google Sheet không phải lỗi
        let loi = !excel.is_empty() || (self.sheet.is_empty() && self.loi_sheet.is_some());
        self.kq.tin_dong_bo = Some((format!("Đã ghi Excel {} dòng{sheet}{excel}", self.files.len()), loi));
    }

    /// Thanh đồng bộ trên tiêu đề bảng Kết quả bóc: đang Kéo về (đọc Sheet) / đang Đẩy lên (luồng nền ghi, tô màu) →
    /// chữ + sóng; Đẩy lên ghi xong → chuyển thành tin xong / lỗi (`tin_dong_bo`). None = không có việc đang chạy.
    pub(crate) fn dong_bo_hien(&mut self) -> Option<(bool, String)> {
        if let Some((HuongDongBo::Keo, _)) = &self.kq.doc_sheet {
            return Some((false, "Đang kéo về: so sánh với Google Sheet".into()));
        }
        let n = self.kq.dang_day?;
        let loi = self.trang_thai_sheet().and_then(|t| t.loi);
        if loi.is_none() && self.sheet.iter().any(|s| s.ds.con_cho()) {
            let to = self.sheet.iter().filter_map(|s| s.tien_do.as_ref()).map(|t| *t.lock().unwrap()).find(|t| t.1 > 0);
            let chu = match to {
                Some((x, t)) => format!("Đang đẩy lên Google Sheet · tô màu độ tin cậy: phần {x}/{t}"),
                None => format!("Đang đẩy lên Google Sheet · ghi {} dòng", so_nguyen(n)),
            };
            return Some((true, chu));
        }
        self.kq.dang_day = None;
        self.kq.tin_dong_bo = Some(match loi {
            Some(e) => (format!("Không đẩy lên được Google Sheet: {e} · Excel đã ghi"), true),
            None => (format!("Đã đẩy lên Excel và Google Sheet: {} dòng, tô màu xong · {}", so_nguyen(n), chrono::Local::now().format("%H:%M")), false),
        });
        None
    }

    /// Kéo về (đã xác nhận): giá trị khác trên Sheet thay vào app (coi như sửa tay, 100%); Trạng thái sửa thành OK trên
    /// Sheet → xác nhận các ô còn tô. File đang có sửa chưa Đẩy lên giữ bản trên máy. Có đổi → ghi Excel.
    pub(crate) fn keo_ve(&mut self, bang: &[Vec<String>], cfg: &CauHinhBocTach) {
        use crate::chuc_nang::boc_tach::core::diem_tin_cay::{DiemO, MOC_TRANG};
        let khac = match self.khac_sheet(bang) {
            Ok(k) => k,
            Err(e) => {
                self.kq.tin_dong_bo = Some((e, true));
                return;
            }
        };
        let goc = PathBuf::from(self.thu_muc.trim());
        let mut doi = 0usize;
        for k in khac.into_iter().filter(|k| k.tren_sheet && (!k.truong.is_empty() || k.xac_nhan)) {
            let Some(TrangThai::Xong(b)) = self.tt.get_mut(k.i) else { continue };
            if b.chua_day {
                continue;
            }
            for (bien, v) in k.truong {
                if !b.sua.contains(&bien) {
                    b.sua.push(bien.clone());
                }
                b.diem.insert(bien.clone(), DiemO { diem: 100, ly_do: "Sửa trên Google Sheet".into() });
                b.gia_tri.insert(bien, v);
            }
            if k.xac_nhan {
                for x in b.diem.values_mut().filter(|x| x.diem < MOC_TRANG) {
                    *x = DiemO { diem: 100, ly_do: "Đã xác nhận trên Google Sheet".into() };
                }
                b.canh_bao = None;
            }
            b.luc = crate::chung::moc_sua::bay_gio_ms();
            let _ = crate::chuc_nang::boc_tach::core::theo_id::ghi(&goc, b);
            doi += 1;
        }
        if doi > 0 {
            // Form đang mở nạp lại giá trị mới
            self.kq.bo_sua();
            self.ghi_excel(cfg);
        }
        self.kq.tin_dong_bo = Some((if doi > 0 { format!("Đã kéo về {doi} file vào app và Excel") } else { "Dữ liệu trên Google Sheet giống app".into() }, false));
    }
}

impl ManBocTach {
    /// Kiểm nền Google Sheet đang dùng còn hay đã xoá / mất kết nối: khi link đổi và mỗi 5 phút (nút Mở GSheet đổi màu).
    pub(crate) fn kiem_sheet_con(&mut self, cfg: &CauHinhBocTach, ctx: &egui::Context) {
        if let Some((link, nhan)) = &self.kq.ktra_sheet {
            match nhan.try_recv() {
                Ok(kq) => {
                    self.kq.sheet_song = Some((link.clone(), kq, Instant::now()));
                    self.kq.ktra_sheet = None;
                }
                Err(TryRecvError::Disconnected) => self.kq.ktra_sheet = None,
                Err(TryRecvError::Empty) => {}
            }
            return;
        }
        let link = self.link_sheet(cfg);
        if link.trim().is_empty() {
            return;
        }
        let cu = self.kq.sheet_song.as_ref().is_some_and(|(l, _, luc)| *l == link && luc.elapsed() < Duration::from_secs(300));
        if cu {
            return;
        }
        let cach = match cfg.cach_ghi_drive() {
            Ok(c) => c,
            Err(e) => {
                self.kq.sheet_song = Some((link, Err(e), Instant::now()));
                return;
            }
        };
        let (gui, nhan) = mpsc::channel();
        let (l2, ctx) = (link.clone(), ctx.clone());
        std::thread::spawn(move || {
            let _ = gui.send(crate::chuc_nang::boc_tach::core::sheet::sheet_con_dung(&cach, &l2));
            ctx.request_repaint();
        });
        self.kq.ktra_sheet = Some((link, nhan));
    }
}

#[cfg(test)]
mod tests_dong_bo_tay {
    use super::*;
    use crate::chuc_nang::boc_tach::core::diem_tin_cay::DiemO;
    use crate::chuc_nang::boc_tach::core::loai_tai_lieu;

    /// Màn Bóc tách có 2 file đã đọc (loại Văn bản hành chính), Excel ghi vào file tạm.
    fn man(ten_thu: &str) -> (ManBocTach, PathBuf) {
        let d = std::env::temp_dir().join(format!("dema4_dong_bo_tay_{ten_thu}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let mut m = ManBocTach { ds_loai: loai_tai_lieu::co_san(), ..Default::default() };
        m.loai = m.ds_loai.iter().position(|l| l.ten == "Văn bản hành chính");
        let loai = m.loai_chon().unwrap().clone();
        m.thu_muc = d.display().to_string();
        m.excel_chon = Some(d.join("kq.xlsx"));
        for (k, ten) in ["a.pdf", "b.pdf"].iter().enumerate() {
            m.files.push(FilePdf { duong_dan: d.join(ten), ten: ten.to_string(), so_trang: 1, id: None });
            let mut b = BanGhi::loi(ten, &loai, 1, "x");
            b.loi = None;
            for t in &loai.truong {
                b.gia_tri.insert(t.bien.clone(), format!("{} {k}", t.ten_cot));
                b.diem.insert(t.bien.clone(), DiemO { diem: 99, ly_do: String::new() });
            }
            m.tt.push(TrangThai::Xong(b));
        }
        (m, d)
    }

    /// Bảng tab Sheet như app ghi: Đường dẫn · Trạng thái · các cột trường; `sua` = (dòng, cột, giá trị mới).
    fn bang(m: &ManBocTach, sua: &[(usize, &str, &str)], trang_thai: &[&str]) -> Vec<Vec<String>> {
        let loai = m.loai_chon().unwrap();
        let mut td = vec![tron_sheet::COT_DUONG_DAN.to_string(), tron_sheet::COT_TRANG_THAI.to_string()];
        td.extend(loai.truong.iter().map(|t| t.ten_cot.clone()));
        let mut ds = vec![td.clone()];
        for (i, f) in m.files.iter().enumerate() {
            let TrangThai::Xong(b) = &m.tt[i] else { unreachable!() };
            let mut d = vec![m.khoa_file(m.i_nguon, &f.ten), trang_thai.get(i).unwrap_or(&"OK").to_string()];
            d.extend(b.theo_truong(loai));
            for (_, cot, v) in sua.iter().filter(|s| s.0 == i) {
                let k = td.iter().position(|c| c == cot).unwrap();
                d[k] = v.to_string();
            }
            ds.push(d);
        }
        ds
    }

    fn xong(m: &ManBocTach, i: usize) -> &BanGhi {
        match &m.tt[i] {
            TrangThai::Xong(b) => b,
            _ => panic!("file {i} chưa đọc"),
        }
    }

    /// Đọc tab Sheet (giả) xong → hộp xác nhận đếm đúng số file / số trường; Kéo về áp giá trị Sheet vào app (100%, coi
    /// như sửa tay), ghi Excel; file đang có sửa chưa Đẩy lên giữ bản trên máy.
    #[test]
    fn keo_ve_dem_dung_va_ap_gia_tri_sheet() {
        let (mut m, d) = man("keo");
        let loai = m.loai_chon().unwrap().clone();
        let (c1, c2) = (loai.truong[0].ten_cot.clone(), loai.truong[4].ten_cot.clone());
        // File 1 có sửa chưa đẩy: Sheet khác cũng không đè
        if let TrangThai::Xong(b) = &mut m.tt[1] {
            b.chua_day = true;
        }
        let bang = bang(&m, &[(0, &c1, "Quyết định"), (0, &c2, "Trích yếu mới"), (1, &c1, "Khác")], &[]);
        let (gui, nhan) = mpsc::channel();
        gui.send(Ok(bang.clone())).unwrap();
        m.kq.doc_sheet = Some((HuongDongBo::Keo, nhan));
        m.nhan_doc_sheet();
        let x = m.kq.xac_nhan.take().expect("mở hộp xác nhận");
        assert_eq!((x.huong, x.so_file, x.so_truong, x.so_giu), (HuongDongBo::Keo, 1, Some(2), 1));

        m.keo_ve(&x.bang, &CauHinhBocTach::default());
        let b = xong(&m, 0);
        assert_eq!(b.gia_tri[&loai.truong[0].bien], "Quyết định");
        assert_eq!(b.gia_tri[&loai.truong[4].bien], "Trích yếu mới");
        assert_eq!(b.diem[&loai.truong[0].bien].diem, 100);
        assert!(b.sua.contains(&loai.truong[4].bien) && !b.chua_day);
        assert_eq!(xong(&m, 1).gia_tri[&loai.truong[0].bien], format!("{c1} 1"), "file chưa đẩy giữ bản trên máy");
        // Ghi lại Excel và kết quả trên máy (mở lại vẫn thấy)
        assert!(matches!(&m.excel, Some(Ok(p)) if p.exists()));
        let tren_may = luu::doc(&luu::file_jsonl(&d), &loai.ten);
        assert_eq!(tren_may["a.pdf"].gia_tri[&loai.truong[4].bien], "Trích yếu mới");
        // Kéo lại lần nữa: đã giống, không còn gì đổi
        let bang2 = self::bang(&m, &[], &[]);
        assert_eq!(m.khac_sheet(&bang2).unwrap().iter().filter(|k| k.tren_sheet && !k.truong.is_empty()).count(), 0, "Sheet đã giống app");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Sheet sửa Trạng thái thành OK trong khi app còn ô cam = người kiểm xác nhận trên Sheet → ô còn tô thành 100%.
    #[test]
    fn keo_ve_trang_thai_ok_tren_sheet_xac_nhan_o_cam() {
        let (mut m, d) = man("ok");
        let loai = m.loai_chon().unwrap().clone();
        if let TrangThai::Xong(b) = &mut m.tt[0] {
            b.diem.insert(loai.truong[2].bien.clone(), DiemO { diem: 40, ly_do: "lệch".into() });
        }
        let bang = bang(&m, &[], &["OK", "Cần kiểm"]);
        m.keo_ve(&bang, &CauHinhBocTach::default());
        assert!(xong(&m, 0).diem.values().all(|x| x.diem >= 98));
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Đẩy lên: file đã Lưu sửa (chưa đẩy) ghi Excel ngay, bỏ dấu chưa đẩy cả trên máy; hộp xác nhận đếm số trường
    /// khác Sheet của đúng file chờ đẩy.
    #[test]
    fn day_len_ghi_excel_va_bo_dau_chua_day() {
        let (mut m, d) = man("day");
        let loai = m.loai_chon().unwrap().clone();
        let bang_cu = bang(&m, &[], &[]);
        if let TrangThai::Xong(b) = &mut m.tt[0] {
            b.gia_tri.insert(loai.truong[1].bien.clone(), "123/QĐ-UBND".into());
            b.chua_day = true;
        }
        assert_eq!(m.so_chua_day(), 1);
        let (gui, nhan) = mpsc::channel();
        gui.send(Ok(bang_cu)).unwrap();
        m.kq.doc_sheet = Some((HuongDongBo::Day, nhan));
        m.nhan_doc_sheet();
        let x = m.kq.xac_nhan.take().expect("mở hộp xác nhận");
        assert_eq!((x.huong, x.so_file, x.so_truong), (HuongDongBo::Day, 1, Some(1)));

        let ctx = egui::Context::default();
        m.day_len(&CauHinhBocTach::default(), &BTreeMap::new(), &ctx);
        assert_eq!(m.so_chua_day(), 0);
        let f = d.join("kq.xlsx");
        assert!(matches!(&m.excel, Some(Ok(p)) if *p == f), "ghi Excel: {:?}", m.excel);
        let mut wb: calamine::Xlsx<_> = calamine::open_workbook(&f).unwrap();
        let ten_tab = calamine::Reader::sheet_names(&wb)[0].clone();
        let r = calamine::Reader::worksheet_range(&mut wb, &ten_tab).unwrap();
        assert!(r.rows().any(|d| d.iter().any(|o| o.to_string() == "123/QĐ-UBND")), "Excel có giá trị vừa sửa");
        assert!(!luu::doc(&luu::file_jsonl(&d), &loai.ten)["a.pdf"].chua_day, "trên máy bỏ dấu chưa đẩy");
        let _ = std::fs::remove_dir_all(&d);
    }
}

#[cfg(test)]
mod tests_dong_bo_that {
    use super::*;

    /// Chạy tay (chỉ đọc, không ghi Sheet): SOHOA_SA=<khoá SA> SOHOA_SHEET=<link> SOHOA_TAB=<tab> SOHOA_THU_MUC=<thư mục>
    /// SOHOA_JSONL=<boc_tach.jsonl của thư mục> SOHOA_LOAI=<loại> — so tab Google Sheet thật với kết quả trên máy bằng đúng code Kéo về / Đẩy lên.
    #[test]
    #[ignore]
    fn so_sanh_sheet_that_chi_doc() {
        let bien = |k: &str| std::env::var(k).unwrap_or_else(|_| panic!("thiếu {k}"));
        let cach = crate::chuc_nang::boc_tach::core::sheet::cach_sa(&bien("SOHOA_SA")).unwrap();
        let d = crate::chuc_nang::boc_tach::core::sheet::DichSheet::moi(cach.clone(), &bien("SOHOA_SHEET"), &bien("SOHOA_TAB")).unwrap();
        println!("Sheet còn dùng được: {:?}", crate::chuc_nang::boc_tach::core::sheet::sheet_con_dung(&cach, &bien("SOHOA_SHEET")));
        let bang = d.doc_bang().unwrap();
        let mut m = ManBocTach::default();
        m.loai = m.ds_loai.iter().position(|l| l.ten == bien("SOHOA_LOAI"));
        m.thu_muc = bien("SOHOA_THU_MUC");
        // Test dùng thư mục dữ liệu tạm: chỉ file kết quả thật (SOHOA_JSONL) qua biến môi trường
        let ds = luu::doc(Path::new(&bien("SOHOA_JSONL")), &bien("SOHOA_LOAI"));
        let mut ten: Vec<&String> = ds.keys().collect();
        ten.sort();
        for t in ten {
            m.files.push(FilePdf { duong_dan: Path::new(&m.thu_muc).join(t), ten: t.clone(), so_trang: ds[t].so_trang, id: None });
            m.tt.push(TrangThai::Xong(ds[t].clone()));
        }
        for huong in [HuongDongBo::Keo, HuongDongBo::Day] {
            let (gui, nhan) = mpsc::channel();
            gui.send(Ok(bang.clone())).unwrap();
            m.kq.doc_sheet = Some((huong, nhan));
            m.nhan_doc_sheet();
            let x = m.kq.xac_nhan.take().expect("hộp xác nhận");
            println!("{huong:?}: {} dòng trên Sheet, {} file trên máy · file đổi {} · trường đổi {:?} · xác nhận OK {} · giữ {}", bang.len().saturating_sub(1), m.files.len(), x.so_file, x.so_truong, x.so_xac_nhan, x.so_giu);
        }
        let khac = m.khac_sheet(&bang).unwrap();
        for k in khac.iter().filter(|k| !k.truong.is_empty() || !k.tren_sheet).take(5) {
            println!("  {} tren_sheet={} khác: {:?}", m.files[k.i].ten, k.tren_sheet, k.truong.iter().map(|t| &t.0).collect::<Vec<_>>());
        }
    }
}
