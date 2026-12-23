//! Dòng Thông tin + nút Tách ở chân màn Tách: kiểm trang Nghi còn chờ duyệt → nhãn chưa lưu → tách nền
//! (phase 4), ghi `ketqua_tach.txt`, popup "Đã tách xong", gửi thống kê Telegram.

mod hop_rh;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use eframe::egui::{self, Align, Color32};

use super::bang_trang::{BangTrang, Loc};
use crate::giao_dien::khung_hop;
use super::van_ban::{self, TongVanBan};
use super::{ManTach, Tab};
use crate::chung::cau_hinh::{CauHinh, LuuNhan};
use crate::chung::pdf::dem::QuyTac;
use crate::giao_dien::chon_thu_muc::mo_bang_he_dieu_hanh;
use crate::giao_dien::chu_de::{self, CHU, CHU_PHU, DO, XANH_LA};
use crate::giao_dien::dinh_dang::{so_nguyen, so_thuc, thoi_gian_phut_giay};
use crate::giao_dien::widget::nut_mau;
use crate::chuc_nang::tach_van_ban::core::nhan::{Nhan, Xoay};
use crate::chung::du_lieu_an::thu_muc_an;
use crate::chuc_nang::tach_van_ban::core::phien::PhienPhanTich;
use crate::chung::phan_tich::chi_so_trang::phan_loai;
use crate::chuc_nang::tach_van_ban::core::tach::{self, HoSoTach, KetQuaTach, SuKienTach};
use crate::chuc_nang::tach_van_ban::core::thong_ke_nguong::{self, MauTrang, MauXoay, ThongKeNguong};
use crate::chung::telegram;

/// Bộ đếm tiến độ tách, luồng nền ghi – giao diện đọc mỗi khung hình.
#[derive(Default)]
pub(super) struct TienDoTach {
    hs_xong: AtomicUsize,
    vb_xong: AtomicUsize,
    loi: AtomicUsize,
    /// Trang đã xử lý (báo từng trang, kể cả văn bản đang ghi dở) — phần trăm và ước thời gian còn lại.
    trang_xu_ly: AtomicUsize,
    /// Mọi văn bản đã ghi (kể cả hồ sơ đang dở).
    trang_ghi: AtomicUsize,
    byte_ghi: AtomicU64,
    /// Chỉ các hồ sơ đã tách trọn — dòng "Đã xong".
    trang_tron: AtomicUsize,
    byte_tron: AtomicU64,
    /// Văn bản đang ghi (mới nhất khi nhiều luồng).
    ten_dang: Mutex<String>,
}

impl TienDoTach {
    fn nhan(&self, sk: SuKienTach) {
        match sk {
            SuKienTach::BatDauVanBan { ten, .. } => *self.ten_dang.lock().unwrap_or_else(|e| e.into_inner()) = ten,
            SuKienTach::XongTrang { so, .. } => {
                self.trang_xu_ly.fetch_add(so, Ordering::Relaxed);
            }
            SuKienTach::XongVanBan { so_trang, dung_luong, .. } => {
                self.vb_xong.fetch_add(1, Ordering::Relaxed);
                self.trang_ghi.fetch_add(so_trang, Ordering::Relaxed);
                self.byte_ghi.fetch_add(dung_luong, Ordering::Relaxed);
            }
            SuKienTach::XongHoSo { so_trang, dung_luong, loi, .. } => {
                self.hs_xong.fetch_add(1, Ordering::Relaxed);
                self.trang_tron.fetch_add(so_trang, Ordering::Relaxed);
                self.byte_tron.fetch_add(dung_luong, Ordering::Relaxed);
                if loi {
                    self.loi.fetch_add(1, Ordering::Relaxed);
                }
            }
        }
    }
}

impl DangTach {
    /// Phần đã xong (0..1): theo trang đã xử lý khi biết tổng trang, không thì theo văn bản / hồ sơ.
    pub(super) fn phan_xong(&self) -> f32 {
        let td = &self.tien_do;
        if self.tong_trang > 0 {
            (td.trang_xu_ly.load(Ordering::Relaxed) as f32 / self.tong_trang as f32).min(1.0)
        } else if self.tong_vb > 0 {
            td.vb_xong.load(Ordering::Relaxed) as f32 / self.tong_vb as f32
        } else {
            td.hs_xong.load(Ordering::Relaxed) as f32 / self.tong.max(1) as f32
        }
    }

    /// Thời gian còn lại ước theo tốc độ trang đã xử lý; chưa xong trang nào → `None`.
    pub(super) fn con_lai(&self) -> Option<(Duration, f64)> {
        let xong = self.tien_do.trang_xu_ly.load(Ordering::Relaxed);
        if xong == 0 || self.tong_trang == 0 {
            return None;
        }
        let giay = self.bat_dau.elapsed().as_secs_f64().max(0.001);
        Some((Duration::from_secs_f64(giay / xong as f64 * self.tong_trang.saturating_sub(xong) as f64), xong as f64 / giay))
    }
}

pub(super) struct DangTach {
    nhan: Receiver<Result<KetQuaTach, String>>,
    pub(super) tien_do: Arc<TienDoTach>,
    /// Tổng hồ sơ / văn bản / trang sẽ ghi (biết trước từ bảng trang).
    pub(super) tong: usize,
    tong_vb: usize,
    tong_trang: usize,
    ten_thu_muc: String,
    dung: Arc<AtomicBool>,
    bat_dau: Instant,
    ra: PathBuf,
    so_lieu: telegram::SoLieuTach,
    /// Thống kê ngưỡng trắng chụp lúc bấm Tách (None khi tắt quét trắng).
    thong_ke: Option<ThongKeNguong>,
    nguong: (f32, f32),
    lan: crate::chung::license::LanChay,
}

pub(super) struct XongTach {
    ten_thu_muc: String,
    so_lieu: telegram::SoLieuTach,
    ra: PathBuf,
    log: PathBuf,
    thoi_gian: Duration,
    da_dung: bool,
    khong_xoa: Vec<PathBuf>,
    loi: Vec<String>,
    /// Số cảnh báo (trang không xoá được ghim, dải chỉ có trang trắng, hồ sơ 0 trang) — chi tiết trong log.
    so_canh_bao: usize,
    co_telegram: bool,
}

#[cfg(test)]
impl DangTach {
    /// Trạng thái mẫu (hồ sơ 1 xong, đang ghi văn bản 8 của hồ sơ 2) cho ảnh chụp so prototype.
    pub(super) fn mau() -> Self {
        let td = TienDoTach::default();
        td.nhan(SuKienTach::XongHoSo { ho_so: 0, so_trang: 491, dung_luong: 268 << 20, loi: false });
        td.vb_xong.store(115, Ordering::Relaxed);
        td.trang_ghi.store(524, Ordering::Relaxed);
        td.byte_ghi.store(284 << 20, Ordering::Relaxed);
        td.nhan(SuKienTach::BatDauVanBan { ho_so: 1, ten: "L1_06_14.8.pdf".into() });
        let (gui, nhan) = mpsc::channel();
        std::mem::forget(gui); // giữ kênh mở để popup không tự đóng trong ảnh chụp
        DangTach { nhan, tien_do: Arc::new(td), tong: 2, tong_vb: 211, tong_trang: 896, ten_thu_muc: "pdf_goc".into(), dung: Arc::new(AtomicBool::new(false)), bat_dau: Instant::now() - Duration::from_secs(21), ra: PathBuf::new(), so_lieu: Default::default(), thong_ke: None, nguong: (1.0, 3.2), lan: crate::chung::license::LanChay { ma: String::new(), cn: crate::chung::license::ChucNang::Tach, luc: String::new(), trang_thai: crate::chung::license::TrangThaiLan::DatCho } }
    }
}

#[cfg(test)]
impl XongTach {
    /// Số liệu mẫu cho ảnh chụp so prototype.
    pub(super) fn mau() -> Self {
        let so_lieu = telegram::SoLieuTach { ho_so: 2, van_ban: 7, so_trang: 41, bo_index: 5, bo_trang: 3, split: 1, sao_nguyen: 0, ho_so_loi: 0 };
        let ra = PathBuf::from("/Users/a/pdf_goc_vanban");
        XongTach { ten_thu_muc: "pdf_goc".into(), so_lieu, log: ra.join("log.txt"), ra, thoi_gian: Duration::from_secs(21), da_dung: false, khong_xoa: Vec::new(), loi: Vec::new(), so_canh_bao: 0, co_telegram: true }
    }
}

/// Hồ sơ cần tách từ bảng trang hiện tại: nhãn dùng (khác nội dung) + góc xoay ≠ 0 + thứ tự trang đã đổi.
pub fn ho_so_tach(phien: &PhienPhanTich, b: &BangTrang) -> Vec<HoSoTach> {
    let mut ds: Vec<HoSoTach> = phien.ho_so.iter().enumerate().map(|(i, h)| HoSoTach { pdf: h.pdf.clone(), nhan: Default::default(), xoay: Default::default(), thu_tu: b.thu_tu_luu(i).into_iter().map(|p| p as usize).collect(), id: h.id }).collect();
    for t in &b.trang {
        let hs = &mut ds[t.ho_so as usize];
        let n = t.nhan_khi_tach();
        if n != Nhan::NoiDung {
            hs.nhan.insert(t.so as usize, n);
        }
        if t.sua.goc != 0 {
            hs.xoay.insert(t.so as usize, Xoay { goc: t.sua.goc, xac_nhan: false });
        }
    }
    ds
}

/// Thống kê ngưỡng của lô: nhãn cuối (sau duyệt) của mọi trang có chỉ số trắng + trang đã được đề xuất xoay.
pub fn thong_ke_lo(phien: &PhienPhanTich, b: &BangTrang, cfg: &CauHinh) -> Option<ThongKeNguong> {
    if !cfg.quet_trang {
        return None;
    }
    let ch = cfg.cau_hinh_phan_tich();
    let (mut trang, mut xoay) = (Vec::new(), Vec::new());
    for t in &b.trang {
        let Some(kq) = phien.ho_so[t.ho_so as usize].trang[t.so as usize - 1].ket_qua.as_ref() else { continue };
        if let Some(cs) = kq.chi_so {
            trang.push(MauTrang { v: cs.gia_tri(), tu_dong: phan_loai(cs, ch.nguong_trang, ch.nguong_nghi), nhan_cuoi: t.nhan() });
        }
        if let Some(g) = t.tu_dong.and_then(|td| td.nghi_xoay) {
            xoay.push(MauXoay { de_xuat: g, goc: t.sua.goc, xac_nhan: t.sua.co & super::bang_trang::CO_XAC_NHAN != 0 });
        }
    }
    Some(thong_ke_nguong::thong_ke(&trang, &xoay))
}

/// Vì sao nút Tách đang khoá (`None` = bấm được). Lỗi thư mục ra viết hoa chữ đầu để hiện thành câu.
pub(super) fn ly_do_khoa_tach(da_phan_tich: bool, dang_phan_tich: bool, ra: &Result<PathBuf, String>) -> Option<String> {
    if !da_phan_tich {
        return Some("Phân tích thư mục trước".into());
    }
    if dang_phan_tich {
        return Some("Đang phân tích — chờ xong mới tách được".into());
    }
    let e = ra.as_ref().err()?;
    let mut c = e.chars();
    Some(c.next().map(|d| d.to_uppercase().chain(c).collect()).unwrap_or_default())
}

impl ManTach {
    /// Tổng cho dòng Thông tin (tính lại khi nhãn hoặc quy tắc quy A4 đổi).
    pub(super) fn tong_thong_tin(&mut self, quy_tac: &QuyTac) -> Option<TongVanBan> {
        let b = self.bang.as_ref()?;
        match &self.tong_tt {
            Some((pb, q, t)) if *pb == self.khoa_ds_vb.unwrap_or(u64::MAX) && q == quy_tac => Some(*t),
            _ => {
                let t = van_ban::tong(b, &self.ds_vb, quy_tac);
                self.tong_tt = Some((self.khoa_ds_vb.unwrap_or(u64::MAX), *quy_tac, t));
                Some(t)
            }
        }
    }

    /// Giá trị mục PDF/A ở thanh đáy: chọn "Tất cả" → số file mọi trang có lớp chữ / tổng file; chọn 1 hồ sơ → số trang có
    /// lớp chữ / tổng trang của hồ sơ đó.
    /// Khi quét nền (Tạo PDF 2 lớp) đang có cho bộ hồ sơ: file tính là xong khi mọi trang có lớp chữ hoặc đã quét nền
    /// hết; 1 hồ sơ → số trang đã quét nền / số trang cần xét (bỏ Trắng, Index); kèm "quét nền …" khi còn chạy.
    pub(super) fn chu_pdfa(&mut self, ctx: &egui::Context, cfg: &CauHinh) -> String {
        let Some(pdf) = self.phien.as_ref().map(|p| p.duong_dan_pdf()) else { return "—".into() };
        self.dem_lop_chu.dat(pdf.clone(), ctx);
        self.cap_nhat_quet_nen(&pdf, cfg, ctx);
        let dang = self.quet_nen.dang_quet();
        if !self.quet_nen.cung_bo(&pdf) {
            return self.dem_lop_chu.chu(self.ho_so_loc).unwrap_or_else(|| "đang đếm…".into());
        }
        let duoi = if dang { " · đang quét nền" } else { "" };
        match self.ho_so_loc {
            Some(h) => self.quet_nen.file(h as usize).map_or_else(String::new, |(d, t)| format!("{}/{t} trang{duoi}", d.min(t))),
            None => {
                let xong = (0..pdf.len()).filter(|&i| self.dem_lop_chu.du_lop(i) || self.quet_nen.file(i).is_some_and(|(d, t)| d >= t)).count();
                format!("{xong}/{} file{duoi}", pdf.len())
            }
        }
    }

    /// Bật Tạo PDF 2 lớp + có gói + phân tích xong → quét nền bộ hồ sơ (1 lần mỗi bộ); tắt ô → dừng.
    fn cap_nhat_quet_nen(&mut self, pdf: &[PathBuf], cfg: &CauHinh, ctx: &egui::Context) {
        let can = cfg.tao_pdf_2_lop && self.chay.is_none() && crate::giao_dien::goi_doc_chu::co_goi();
        if !can {
            if !cfg.tao_pdf_2_lop && self.quet_nen.dang_quet() {
                self.quet_nen.dung();
            }
            return;
        }
        let Some(b) = &self.bang else { return };
        if self.quet_nen.cung_bo(pdf) {
            return;
        }
        let viec = pdf
            .iter()
            .enumerate()
            .map(|(h, p)| {
                let ds = b.trang.iter().filter(|t| t.ho_so as usize == h && !matches!(t.nhan_khi_tach(), Nhan::Trang | Nhan::Index)).map(|t| (t.so as usize, t.sua.goc)).collect();
                (p.clone(), ds)
            })
            .collect();
        self.quet_nen.bat_dau(viec, crate::chung::phan_tich::goi_mo_hinh_chu::GOI_PDF_2_LOP.to_string(), ctx);
    }

    pub fn dang_tach(&self) -> bool {
        self.tach.is_some()
    }

    /// Yêu cầu dừng lần tách đang chạy (hồ sơ đang làm vẫn xong).
    pub(super) fn dung_tach(&self) {
        if let Some(t) = &self.tach {
            t.dung.store(true, Ordering::Relaxed);
        }
    }

    /// (i) `Số hồ sơ; Số văn bản; Tổng số trang; Số trang (Quy A4)` + nút Tách (đang tách → Dừng).
    pub(super) fn dong_thong_tin_tach(&mut self, ui: &mut egui::Ui, cfg: &CauHinh) {
        let tong = self.tong_thong_tin(&cfg.quy_tac());
        let so_hs = self.bang.as_ref().map_or(0, |b| b.ho_so.len());
        let (nghi_trang, nghi_xoay, nghi_cat) = self.bang.as_ref().map_or((0, 0, 0), |b| b.con_nghi());
        let ra = cfg.thu_muc_dich_tach(Path::new(self.thu_muc.trim()));
        let khoa_dau_ra = if self.da_phan_tich() { self.ly_do_khoa_dau_ra(cfg) } else { None };
        let pdfa = self.chu_pdfa(ui.ctx(), cfg);
        ui.horizontal(|ui| {
            if let Some(t) = tong {
                let (r, _) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), egui::Sense::hover());
                crate::giao_dien::bieu_tuong::ve(ui.painter(), r, crate::giao_dien::bieu_tuong::BieuTuong::ThongTin, CHU_PHU);
                let mut job = egui::text::LayoutJob::default();
                let (thuong, dam) = (crate::giao_dien::widget::chu_dong(CHU_PHU, false), crate::giao_dien::widget::chu_dong(CHU, true));
                let muc = [("Số hồ sơ", so_nguyen(so_hs)), ("Số văn bản", so_nguyen(t.so_van_ban)), ("Tổng số trang", so_nguyen(t.so_trang)), ("Số trang (Quy A4)", so_thuc(t.quy_a4)), ("PDF/A", pdfa.clone())];
                for (i, (ten, gia_tri)) in muc.into_iter().enumerate() {
                    job.append(&format!("{}{ten}: ", if i == 0 { "" } else { "; " }), 0.0, thuong.clone());
                    job.append(&gia_tri, 0.0, dam.clone());
                }
                ui.label(job);
            }
            ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                if self.tach.is_some() {
                    if ui.add(nut_mau("Dừng", DO)).on_hover_text("Dừng tách (hồ sơ đang làm vẫn xong)").clicked() {
                        if let Some(t) = &self.tach {
                            t.dung.store(true, Ordering::Relaxed);
                        }
                    }
                    return;
                }
                let mut goi_y = match &ra {
                    Ok(p) => format!("Ghi ra: {} (giữ cấu trúc thư mục gốc)", p.display()),
                    Err(e) => e.clone(),
                };
                if nghi_trang + nghi_xoay + nghi_cat > 0 {
                    goi_y += &format!(" · Phải duyệt hết Nghi trắng ({nghi_trang}), Nghi xoay ({nghi_xoay}) và Nghi cắt ({nghi_cat}) trước khi tách");
                }
                let khoa = ly_do_khoa_tach(self.da_phan_tich(), self.chay.is_some(), &ra).or_else(|| self.ly_do_chip_loi()).or(khoa_dau_ra);
                let bat = khoa.is_none();
                let nut = nut_mau("Tách", if bat { XANH_LA } else { Color32::from_rgb(0xB8, 0xB8, 0xB8) }).min_size(egui::vec2(chu_de::khung(110.0), chu_de::khung(28.0)));
                if ui.add_enabled(bat, nut).on_hover_text(&goi_y).on_disabled_hover_text(khoa.as_deref().unwrap_or_default()).clicked() {
                    self.bam_tach(cfg);
                }
                // Lý do khoá hiện thẳng cạnh nút — người dùng không phải rê chuột mới biết vì sao không tách được
                if let Some(ly_do) = &khoa {
                    ui.add(egui::Label::new(egui::RichText::new(ly_do).color(DO)).truncate()).on_hover_text(ly_do);
                }
            });
        });
    }

    /// Thứ tự kiểm: còn trang Nghi → hộp "Chưa tách được"; nhãn chưa lưu → hỏi Lưu / Bỏ / Huỷ; rồi tách.
    pub(super) fn bam_tach(&mut self, cfg: &CauHinh) {
        if let Some(ly_do) = self.ly_do_chip_loi() {
            self.trang_thai = ly_do;
            return;
        }
        let Some(b) = &self.bang else { return };
        let (nt, nx, nc) = b.con_nghi();
        if nt + nx + nc > 0 {
            self.chua_tach = Some((nt, nx, nc));
            return;
        }
        let chua_luu = b.chua_luu && cfg.luu_nhan == LuuNhan::BangTay;
        // Văn bản trùng đúng file gốc mà chưa chọn kiểu Ghi đè: hỏi trước (Đầu ra hiện "Sẽ hỏi")
        if !self.dong_y_ghi_de_goc {
            let so = self.ke_hoach_cfg(cfg).map_or(0, |k| k.so_se_hoi);
            if so > 0 {
                self.hoi_ghi_de_goc = Some(so);
                return;
            }
        }
        if chua_luu {
            self.hoi_luu_tach = true;
            return;
        }
        self.bat_dau_tach(cfg);
    }

    fn bat_dau_tach(&mut self, cfg: &CauHinh) {
        let (Some(phien), Some(b)) = (&self.phien, &self.bang) else { return };
        if cfg.tao_pdf_2_lop && !crate::giao_dien::goi_doc_chu::co_goi() {
            self.trang_thai = "PDF 2 lớp cần mô hình tiếng Việt: tải ở Cấu hình Tách → 4. PDF 2 lớp (hoặc tắt ô Tạo PDF 2 lớp) rồi tách lại".into();
            return;
        }
        let nguon = PathBuf::from(self.thu_muc.trim());
        let ghi_de_goc = std::mem::take(&mut self.dong_y_ghi_de_goc);
        let ra = match cfg.thu_muc_dich_tach(&nguon) {
            Ok(r) => r,
            Err(e) => {
                self.trang_thai = e;
                return;
            }
        };
        let lan = match self.license.bat_dau(crate::chung::license::ChucNang::Tach) {
            Ok(l) => l,
            Err(qd) => {
                self.hop_license = Some(crate::giao_dien::hop_license::HopLicense::moi(qd));
                return;
            }
        };
        let ho_so = ho_so_tach(phien, b);
        let tuy_chon = tach::TuyChonTach { xoa_ghim: (0..ho_so.len()).map(|i| b.xoa_ghim(i).to_vec()).collect(), cat: b.cat().clone(), nen: cfg.nen, dau_ra: cfg.dau_ra(), ghi_de_goc, pdf_2_lop: cfg.tao_pdf_2_lop.then(|| crate::chung::phan_tich::goi_mo_hinh_chu::GOI_PDF_2_LOP.to_string()) };
        let so_lieu = telegram::SoLieuTach { ho_so: ho_so.len(), bo_index: b.tong.index as usize, bo_trang: b.tong.trang as usize, split: b.tong.split as usize, ..Default::default() };
        let thong_ke = thong_ke_lo(phien, b, cfg);
        let nguong = (cfg.nguong_trang, cfg.nguong_nghi);
        let (tong_vb, tong_trang) = self.tong_thong_tin(&cfg.quy_tac()).map_or((0, 0), |t| (t.so_van_ban, t.so_trang));
        let ten_thu_muc = Path::new(self.thu_muc.trim().trim_end_matches(['/', '\\'])).file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let (gui, nhan) = mpsc::channel();
        let (tien_do, dung) = (Arc::new(TienDoTach::default()), Arc::new(AtomicBool::new(false)));
        let (td2, dung2, ra2, mau) = (tien_do.clone(), dung.clone(), ra.clone(), cfg.mau_ten.clone());
        let tong = ho_so.len();
        std::thread::spawn(move || {
            // Panic ngoài dự kiến → báo lỗi thường cho người dùng, không sập app
            let kq = crate::chung::chan_panic::chay("tách thư mục", || tach::tach_thu_muc_voi(&nguon, &ra2, &ho_so, &mau, &dung2, &|sk| td2.nhan(sk), &tuy_chon));
            let _ = gui.send(kq);
        });
        self.trang_thai = "Đang tách…".into();
        self.an_hop_dang_tach = false;
        self.tach = Some(DangTach { nhan, tien_do, tong, tong_vb, tong_trang, ten_thu_muc, dung, bat_dau: Instant::now(), ra, so_lieu, thong_ke, nguong, lan });
    }

    /// Nhận kết quả tách: ghi log, gửi thống kê, mở popup.
    pub(super) fn nhan_ket_qua_tach(&mut self) {
        let Some(t) = &self.tach else { return };
        let kq = match t.nhan.try_recv() {
            Err(TryRecvError::Empty) => return,
            Ok(kq) => kq,
            Err(TryRecvError::Disconnected) => Err("luồng tách dừng bất thường".into()),
        };
        let t = self.tach.take().unwrap();
        // Có kết quả là tính lượt (kể cả Dừng giữa chừng); không ghi ra văn bản nào → hoàn lượt
        self.license.ket_thuc(&t.lan, kq.as_ref().is_ok_and(|k| !k.dong.is_empty()));
        let kq = match kq {
            Ok(k) => k,
            Err(e) => {
                self.trang_thai = format!("Không tách được: {e}");
                return;
            }
        };
        // Nhãn trạng thái góc phải thay cho "Phân tích xong": tổng thời gian tách
        let tg = crate::giao_dien::dinh_dang::gio_phut_giay(t.bat_dau.elapsed());
        self.trang_thai = if t.dung.load(Ordering::Relaxed) { format!("Đã dừng tách ({tg})") } else { format!("Đã tách xong ({tg})") };
        let log = thu_muc_an(Path::new(self.thu_muc.trim())).join("ketqua_tach.txt");
        let mut loi: Vec<String> = kq.loi.iter().map(|(p, e)| format!("{}: {e}", p.display())).collect();
        let noi_dung = tach::noi_dung_log(&kq.dong) + &tach::dong_log_khong_xoa(&kq.khong_xoa) + &tach::dong_log_loi(&kq.loi, &kq.canh_bao);
        if let Err(e) = std::fs::create_dir_all(log.parent().unwrap()).and_then(|_| std::fs::write(&log, noi_dung)) {
            loi.push(format!("Không ghi được log {}: {e}", log.display()));
        }
        let mut so_lieu = t.so_lieu;
        so_lieu.van_ban = kq.dong.len();
        so_lieu.so_trang = kq.dong.iter().map(|d| d.so_trang).sum();
        so_lieu.sao_nguyen = kq.sao_nguyen;
        so_lieu.ho_so_loi = kq.loi.len();
        self.da_tach = Some((so_lieu.ho_so, so_lieu.van_ban));
        let thoi_gian = t.bat_dau.elapsed();
        // Gửi trạm ở luồng gửi của license (trạm soạn tin + CSV Telegram, ghi 1 hàng tab "Ngưỡng trắng"); test dùng kho giả
        let (thu_muc, sl, tk, nguong, xong) = (self.thu_muc.trim().to_string(), so_lieu.clone(), t.thong_ke, t.nguong, chrono::Local::now());
        let co_telegram = self.license.thong_ke("thong_ke_tach", move |may| crate::chung::tram::so_lieu_tach(may, &thu_muc, &sl, thoi_gian, tk.as_ref(), nguong, xong));
        let ten_thu_muc = Path::new(self.thu_muc.trim().trim_end_matches(['/', '\\'])).file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        self.xong_tach = Some(XongTach { ten_thu_muc, so_lieu, ra: t.ra, log, thoi_gian, da_dung: t.dung.load(Ordering::Relaxed), khong_xoa: kq.khong_xoa, loi, so_canh_bao: kq.canh_bao.len(), co_telegram });
    }

    /// Popup "Đang tách": thanh tiến độ theo văn bản, văn bản đang tạo, đã xong, lỗi, thời gian / ước còn lại, tốc độ, nút Dừng.
    fn popup_dang_tach(&mut self, ctx: &egui::Context) {
        if crate::giao_dien::bang_kieu::bang(ctx).la_red_hat {
            self.hop_dang_tach_rh(ctx);
            return;
        }
        let Some(t) = &self.tach else { return };
        let td = &t.tien_do;
        let lay = |a: &AtomicUsize| a.load(Ordering::Relaxed);
        let (hs_xong, vb_xong, loi) = (lay(&td.hs_xong), lay(&td.vb_xong), lay(&td.loi));
        let (trang_ghi, byte_ghi) = (lay(&td.trang_ghi), td.byte_ghi.load(Ordering::Relaxed));
        let (trang_tron, byte_tron) = (lay(&td.trang_tron), td.byte_tron.load(Ordering::Relaxed));
        let mb = |b: u64| so_nguyen((b as f64 / 1_048_576.0).round() as usize);
        let phan = t.phan_xong();
        let chu_thanh = format!("{}/{} hồ sơ · {}/{} văn bản · {}%", hs_xong, t.tong, so_nguyen(vb_xong), so_nguyen(t.tong_vb), (phan * 100.0) as u32);
        let ten_dang = td.ten_dang.lock().map(|s| s.clone()).unwrap_or_default();
        let ten_dang = if ten_dang.is_empty() { "…".to_string() } else { ten_dang };
        let da_xong = format!("{} hồ sơ · {} trang · {} MB", hs_xong, so_nguyen(trang_tron), mb(byte_tron));
        let tg = t.bat_dau.elapsed();
        let giay = tg.as_secs_f64().max(0.001);
        let _ = trang_ghi;
        let (thoi_gian, toc_do) = if let Some((con, toc)) = t.con_lai() {
            let xong_luc = (chrono::Local::now() + chrono::Duration::from_std(con).unwrap_or_default()).format("%H:%M");
            (
                format!("Đã chạy {} · còn ~{} (xong {xong_luc})", crate::giao_dien::dinh_dang::gio_phut_giay(tg), crate::giao_dien::dinh_dang::gio_phut_giay(con)),
                format!("{} trang/giây · {} MB/giây", so_thuc(toc), so_thuc(byte_ghi as f64 / 1_048_576.0 / giay)),
            )
        } else {
            (format!("Đã chạy {} · còn: đang tính…", crate::giao_dien::dinh_dang::gio_phut_giay(tg)), "—".to_string())
        };
        let tieu_de = khung_hop::tieu_de_dam("Đang tách ", &t.ten_thu_muc);
        let dung = t.dung.clone();
        khung_hop::hop(ctx, "dang_tach", 460.0, tieu_de, |ui| {
            egui::Frame::new().inner_margin(egui::Margin { left: 20, right: 20, top: 18, bottom: 6 }).show(ui, |ui| {
                let thanh = ui.add(egui::ProgressBar::new(phan).desired_width(ui.available_width()).desired_height(chu_de::khung(28.0)).fill(crate::giao_dien::chu_de::XAM_TIEN_DO).corner_radius(0));
                ui.painter().rect_stroke(thanh.rect, 0.0, egui::Stroke::new(1.0, crate::giao_dien::chu_de::VIEN_NHAT), egui::StrokeKind::Inside);
                ui.painter().text(thanh.rect.center(), egui::Align2::CENTER_CENTER, chu_thanh, egui::FontId::proportional(chu_de::co(12.0)), CHU);
            });
            khung_hop::bang_gon_rong(
                ui,
                chu_de::khung(118.0),
                &[("Văn bản đang tạo", &ten_dang, true, 12.0), ("Đã xong", &da_xong, true, 12.0), ("Lỗi", &loi.to_string(), true, 12.0), ("Thời gian", &thoi_gian, false, 12.0), ("Tốc độ", &toc_do, false, 12.0)],
            );
            khung_hop::chan(ui, |ui| {
                ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                    if ui.add(khung_hop::nut_chan_mau("Dừng", DO)).on_hover_text("Dừng tách (hồ sơ đang làm vẫn xong)").clicked() {
                        dung.store(true, Ordering::Relaxed);
                    }
                });
            });
        });
    }

    /// Hộp "Chưa tách được" (còn trang Nghi) + hỏi lưu trước khi tách + popup "Đang tách" / "Đã tách xong".
    pub(super) fn hop_tach(&mut self, ctx: &egui::Context, cfg: &mut CauHinh) {
        self.popup_dang_tach(ctx);
        if let Some(h) = &mut self.hop_license {
            use crate::giao_dien::hop_license::KetQuaHop;
            match h.ve(ctx, &self.license) {
                KetQuaHop::Mo => {}
                KetQuaHop::Dong => self.hop_license = None,
                KetQuaHop::DuocChay => {
                    self.hop_license = None;
                    self.bat_dau_tach(cfg);
                }
            }
        }
        self.hop_ghi_de_goc(ctx, cfg);
        if crate::giao_dien::bang_kieu::bang(ctx).la_red_hat {
            self.hop_xac_nhan_tach_rh(ctx, cfg);
            self.hop_hoi_tach_rh(ctx, cfg);
        } else {
            self.hop_hoi_tach_co_dien(ctx, cfg);
        }
        self.popup_tach_xong(ctx);
    }

    /// Hỏi trước khi tách khi có văn bản trùng đúng file gốc (ghi cạnh gốc, giữ tên gốc mà chưa chọn kiểu Ghi đè).
    fn hop_ghi_de_goc(&mut self, ctx: &egui::Context, cfg: &CauHinh) {
        use crate::giao_dien::hop_thuc_hien::{self as ht, KetQuaHop, KieuBao, KieuNutHop, NutHop};
        let Some(so) = self.hoi_ghi_de_goc else { return };
        let nut = [NutHop::moi("Huỷ", KieuNutHop::Vien), NutHop::moi("Ghi đè file gốc", KieuNutHop::Do)];
        let noi_dung = format!("*{}* văn bản trùng đúng tên và chỗ của file gốc (hồ sơ 1 văn bản giữ tên gốc, ghi cạnh gốc). Tách sẽ thay file gốc bằng bản đã tách — không hoàn tác được.", so_nguyen(so));
        match ht::hop(ctx, "tach_ghi_de_goc", "Ghi đè file gốc?", |ui| ht::bao(ui, KieuBao::Vang, &noi_dung), "Muốn giữ file gốc: Kết quả tách › bỏ ô Hồ sơ 1 văn bản giữ tên gốc", &nut) {
            Some(KetQuaHop::Nut(1)) => {
                self.hoi_ghi_de_goc = None;
                self.dong_y_ghi_de_goc = true;
                self.bam_tach(cfg);
            }
            Some(_) => self.hoi_ghi_de_goc = None,
            None => {}
        }
    }

    /// Hộp "Chưa tách được" (còn trang Nghi) và hỏi lưu nhãn trước khi tách, kiểu Cổ điển.
    fn hop_hoi_tach_co_dien(&mut self, ctx: &egui::Context, cfg: &CauHinh) {
        if let Some((nt, nx, nc)) = self.chua_tach {
            let mut chon: Option<Option<Loc>> = None;
            let mut con = Vec::new();
            if nt > 0 {
                con.push(format!("*{nt}* trang *Nghi trắng*"));
            }
            if nx > 0 {
                con.push(format!("*{nx}* trang *Nghi xoay*"));
            }
            if nc > 0 {
                con.push(format!("*{nc}* trang *Nghi cắt*"));
            }
            let noi_dung = format!("Còn {} chưa duyệt. Duyệt hết (Nghi trắng: Enter / B / C / I · Nghi xoay: Xác nhận và tiếp · Nghi cắt: Enter / S / C) rồi bấm Tách lại.", con.join(", "));
            khung_hop::hop(ctx, "chua_tach", 340.0, "Chưa tách được", |ui| {
                khung_hop::than_chu(ui, &noi_dung);
                khung_hop::chan(ui, |ui| {
                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        if nt > 0 && ui.add(khung_hop::nut_chan_mau("Duyệt Nghi trắng", XANH_LA)).clicked() {
                            chon = Some(Some(Loc::NghiTrang));
                        }
                        if nx > 0 && ui.add(khung_hop::nut_chan("Duyệt Nghi xoay")).clicked() {
                            chon = Some(Some(Loc::NghiXoay));
                        }
                        if nc > 0 && ui.add(khung_hop::nut_chan("Duyệt Nghi cắt")).clicked() {
                            chon = Some(Some(Loc::NghiTach));
                        }
                        if ui.add(khung_hop::nut_chan("Đóng")).clicked() {
                            chon = Some(None);
                        }
                    });
                });
            });
            if let Some(c) = chon {
                self.chua_tach = None;
                if let Some(l) = c {
                    self.mo_duyet(l);
                }
            }
        }
        if self.hoi_luu_tach {
            let mut chon = None;
            khung_hop::hop(ctx, "hoi_luu_tach", 340.0, "Nhãn chưa lưu", |ui| {
                khung_hop::than_chu(ui, "Có thay đổi nhãn chưa ghi vào index_and_blank.txt. Lưu trước khi tách?");
                khung_hop::chan(ui, |ui| {
                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        if ui.add(khung_hop::nut_chan_mau("Lưu", XANH_LA)).clicked() {
                            chon = Some(1);
                        }
                        if ui.add(khung_hop::nut_chan("Bỏ")).clicked() {
                            chon = Some(2);
                        }
                        if ui.add(khung_hop::nut_chan("Huỷ")).clicked() {
                            chon = Some(0);
                        }
                    });
                });
            });
            if let Some(c) = chon {
                self.hoi_luu_tach = false;
                if c == 1 {
                    self.luu_nhan();
                }
                if c > 0 {
                    self.bat_dau_tach(cfg);
                }
            }
        }
    }

    /// Về tab Hồ sơ, bỏ lọc hồ sơ, bật bộ lọc Nghi tương ứng, chọn sẵn trang đầu.
    pub(super) fn mo_duyet(&mut self, l: Loc) {
        self.tab = Tab::HoSo;
        self.ho_so_loc = None;
        self.loc = l;
        self.loc_menu = l;
        self.chon.bo_het();
        self.khoa_thu_tu = None;
        self.cap_nhat_thu_tu();
        if let Some(&k) = self.thu_tu.first() {
            self.chon.chon_rieng(k);
            self.cuon_toi = Some(k);
        }
    }

    fn popup_tach_xong(&mut self, ctx: &egui::Context) {
        if crate::giao_dien::bang_kieu::bang(ctx).la_red_hat {
            self.hop_tach_xong_rh(ctx);
            return;
        }
        let Some(x) = &self.xong_tach else { return };
        let (mut dong, mut mo_ra, mut mo_log) = (false, false, false);
        let s = &x.so_lieu;
        let ho_so = format!("{}{}", so_nguyen(s.ho_so), if s.ho_so_loi > 0 { format!(" ({} lỗi)", s.ho_so_loi) } else { String::new() });
        let van_ban = format!("{} ({} trang)", so_nguyen(s.van_ban), so_nguyen(s.so_trang));
        let bo = format!("{} index · {} trắng", so_nguyen(s.bo_index), so_nguyen(s.bo_trang));
        let sao = format!("{} hồ sơ (chép nguyên file)", so_nguyen(s.sao_nguyen));
        let ra = x.ra.display().to_string();
        let thoi_gian = thoi_gian_phut_giay(x.thoi_gian);
        let tieu_de = khung_hop::tieu_de_dam(if x.da_dung { "Đã dừng tách " } else { "Đã tách xong " }, &x.ten_thu_muc);
        let ph = khung_hop::hop(ctx, "tach_xong", 340.0, tieu_de, |ui| {
            khung_hop::bang_gon(
                ui,
                &[("Hồ sơ", &ho_so, true, 12.0), ("Văn bản", &van_ban, true, 12.0), ("Trang bỏ", &bo, true, 12.0), ("Sao nguyên", &sao, true, 12.0), ("Ghi ra", &ra, false, 11.5), ("Thời gian", &thoi_gian, true, 12.0)],
            );
            if !x.khong_xoa.is_empty() {
                let ds: Vec<String> = x.khong_xoa.iter().take(3).map(|p| p.display().to_string()).collect();
                let them = if x.khong_xoa.len() > 3 { format!(" … (+{})", x.khong_xoa.len() - 3) } else { String::new() };
                khung_hop::ghi_gon(ui, &format!("Không xoá được {} file cũ (có thể đang mở): {}{them} — đóng file rồi xoá tay hoặc Tách lại.", x.khong_xoa.len(), ds.join("; ")), DO);
            }
            for l in x.loi.iter().take(5) {
                khung_hop::ghi_gon(ui, l, DO);
            }
            if x.loi.len() > 5 {
                khung_hop::ghi_gon(ui, &format!("… và {} lỗi khác — bấm Mở log để xem đủ.", x.loi.len() - 5), DO);
            }
            if x.so_canh_bao > 0 {
                khung_hop::ghi_gon(ui, &format!("{} cảnh báo (trang không xoá được ghim, dải chỉ có trang trắng, hồ sơ 0 trang) — xem trong log.", x.so_canh_bao), CHU_PHU);
            }
            if x.co_telegram {
                khung_hop::ghi_gon(ui, "Thông tin tách thư mục đã được ghi lại", CHU_PHU);
            }
            khung_hop::chan(ui, |ui| {
                ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                    dong = ui.add(khung_hop::nut_chan("Đóng")).clicked();
                    mo_log = ui.add(khung_hop::nut_chan("Mở log")).clicked();
                    mo_ra = ui.add(khung_hop::nut_chan("Mở thư mục")).clicked();
                });
            });
        });
        if mo_ra {
            mo_bang_he_dieu_hanh(&x.ra);
        }
        if mo_log {
            mo_bang_he_dieu_hanh(&x.log);
        }
        if dong || ph.should_close() {
            self.xong_tach = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chuc_nang::tach_van_ban::gui::bang_trang::Nhom;

    #[test]
    fn ly_do_khoa_tach_theo_thu_tu() {
        let ok = Ok(PathBuf::from("ra"));
        let loi = Err("thư mục nguồn không có tên".to_string());
        assert_eq!(ly_do_khoa_tach(false, false, &ok).as_deref(), Some("Phân tích thư mục trước"));
        assert!(ly_do_khoa_tach(true, true, &ok).unwrap().starts_with("Đang phân tích"));
        assert_eq!(ly_do_khoa_tach(true, false, &loi).as_deref(), Some("Thư mục nguồn không có tên"));
        assert_eq!(ly_do_khoa_tach(true, false, &ok), None);
    }

    fn cho_xong(man: &mut ManTach, ch: &crate::chung::phan_tich::phan_tich_trang::CauHinhPhanTich) {
        let bat_dau = Instant::now();
        while man.dang_chay() {
            assert!(bat_dau.elapsed() < Duration::from_secs(30));
            std::thread::sleep(Duration::from_millis(20));
            man.nhan_su_kien(ch, None);
            man.nhan_ket_qua_tach();
        }
    }

    /// Hồ sơ không mở được: dòng trạng thái đếm, tách xong popup có lỗi và log có dòng `# Lỗi`.
    #[test]
    fn ho_so_hong_bao_o_trang_thai_popup_va_log() {
        let goc = std::env::temp_dir().join(format!("dema4_tach_hong_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&goc);
        let nguon = goc.join("nguon");
        std::fs::create_dir_all(&nguon).unwrap();
        crate::chung::thu_nghiem::tao_pdf(&nguon.join("a.pdf"), 3);
        std::fs::write(nguon.join("hong.pdf"), b"%PDF-1.4\nrac").unwrap();
        let cfg = CauHinh { quet_ma: false, quet_xoay: false, ..Default::default() };
        let ch = cfg.cau_hinh_phan_tich();
        let mut man = ManTach { thu_muc: nguon.display().to_string(), ..Default::default() };
        man.bam_phan_tich(&ch);
        cho_xong(&mut man, &ch);
        assert!(man.trang_thai.contains("1 hồ sơ không mở được"), "{}", man.trang_thai);
        assert!(man.phien.as_ref().unwrap().ho_so.iter().any(|h| h.loi.as_deref().is_some_and(|e| !e.is_empty())));
        man.bat_dau_tach(&cfg);
        cho_xong(&mut man, &ch);
        let x = man.xong_tach.as_ref().expect("popup tách xong");
        assert_eq!(x.loi.len(), 1, "{:?}", x.loi);
        assert!(x.loi[0].contains("hong.pdf"), "{:?}", x.loi);
        let log = std::fs::read_to_string(&x.log).unwrap();
        assert!(log.contains("# Lỗi ") && log.contains("hong.pdf"), "{log}");
        let _ = std::fs::remove_dir_all(thu_muc_an(&nguon));
        let _ = std::fs::remove_dir_all(&goc);
    }

    /// Hết lượt Tách: hiện popup Liên hệ Sao Mai, không có luồng tách, không ghi file nào.
    #[test]
    fn het_luot_tach_hien_popup_khong_tach() {
        let goc = std::env::temp_dir().join(format!("dema4_het_luot_tach_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&goc);
        let nguon = goc.join("nguon");
        std::fs::create_dir_all(&nguon).unwrap();
        crate::chung::thu_nghiem::tao_pdf(&nguon.join("a.pdf"), 3);
        let cfg = CauHinh { quet_ma: false, quet_xoay: false, ..Default::default() };
        let ch = cfg.cau_hinh_phan_tich();
        let kt = crate::chung::license::KiemTra::gia(Arc::new(crate::chung::tram::KhoGia::moi(0)));
        kt.mo_app();
        kt.moc().recv().unwrap();
        let mut man = ManTach { thu_muc: nguon.display().to_string(), license: kt, ..Default::default() };
        man.bam_phan_tich(&ch);
        cho_xong(&mut man, &ch);
        man.bat_dau_tach(&cfg);
        use crate::chung::license::{ChucNang, QuyetDinh};
        assert!(man.tach.is_none());
        assert_eq!(man.hop_license.as_ref().map(|h| h.qd), Some(QuyetDinh::HetLuot(ChucNang::Tach)));
        assert!(!goc.join("nguon_vanban").exists(), "hết lượt: không ghi file");
        let _ = std::fs::remove_dir_all(thu_muc_an(&nguon));
        let _ = std::fs::remove_dir_all(&goc);
    }

    /// Còn trang Nghi → không ghi file nào, hộp đúng số; Duyệt → đúng bộ lọc, chọn sẵn trang đầu;
    /// Xoá trang Nghi → hết chặn; tách xong: file part + log + số liệu popup đúng.
    #[test]
    fn chan_khi_con_nghi_roi_tach_ghi_dung_file() {
        let goc = std::env::temp_dir().join(format!("dema4_nut_tach_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&goc);
        let nguon = goc.join("nguon");
        std::fs::create_dir_all(&nguon).unwrap();
        crate::chung::thu_nghiem::tao_pdf(&nguon.join("a.pdf"), 5);
        // Ghi vào thư mục `<nguồn>_vanban` (kiểu Theo hồ sơ) để kiểm đúng đường dẫn file tách
        let cfg = CauHinh { quet_ma: false, quet_xoay: false, ghi_ra: crate::chuc_nang::tach_van_ban::core::dau_ra::GhiRa::TheoHoSo, ..Default::default() };
        let ch = cfg.cau_hinh_phan_tich();
        let mut man = ManTach { thu_muc: nguon.display().to_string(), ..Default::default() };
        man.bam_phan_tich(&ch);
        cho_xong(&mut man, &ch);
        // Trang chữ nhỏ → Trắng; đặt tay: 1,3,4,5 nội dung, 2 Index; trang 4 giả làm Nghi trắng
        let tc = Nhom::Loc(Loc::TatCa);
        let b = man.bang.as_mut().unwrap();
        b.gan(tc, &[0, 2, 4], &[], Nhan::NoiDung);
        b.gan(tc, &[1], &[], Nhan::Index);
        let mut td = b.trang[3].tu_dong.unwrap();
        td.nhan = Nhan::NoiDung;
        td.nghi_trang = true;
        b.dat_tu_dong(3, td);
        man.bam_tach(&cfg);
        assert_eq!(man.chua_tach, Some((1, 0, 0)));
        assert!(man.tach.is_none());
        let ra = goc.join("nguon_vanban");
        assert!(!ra.exists(), "không ghi file nào khi còn trang Nghi");
        man.chua_tach = None;
        man.mo_duyet(Loc::NghiTrang);
        assert_eq!((man.tab, man.loc, man.chon.theo_thu_tu(&man.thu_tu.clone())), (Tab::HoSo, Loc::NghiTrang, vec![3]));
        // Xoá trang Nghi khỏi lưới → không còn chặn, trang cũng không có trong file tách
        man.bang.as_mut().unwrap().xoa(tc, &[3], &[]);
        man.bam_tach(&cfg);
        assert!(man.chua_tach.is_none());
        cho_xong(&mut man, &ch);
        let x = man.xong_tach.as_ref().expect("có popup Đã tách xong");
        assert_eq!((x.so_lieu.ho_so, x.so_lieu.van_ban, x.so_lieu.so_trang, x.so_lieu.bo_index), (1, 2, 3, 1));
        assert!(x.khong_xoa.is_empty() && x.loi.is_empty());
        assert!(man.trang_thai.starts_with("Đã tách xong ("), "nhãn góc phải sau khi tách: {}", man.trang_thai);
        assert!(ra.join("a").join("a.1.pdf").exists() && ra.join("a").join("a.2.pdf").exists());
        // Thống kê ngưỡng của lô: 5 trang có chỉ số; máy cho Trắng 4 trang (trang 4 bị giả làm Nghi), người giữ nội dung / Index hết
        let tk = thong_ke_lo(man.phien.as_ref().unwrap(), man.bang.as_ref().unwrap(), &cfg).unwrap();
        assert_eq!(tk.o.iter().map(|x| x.0 + x.1).sum::<u32>(), 5);
        assert_eq!((tk.trang_tu_dong, tk.trang_tu_dong_sua), (5, 5), "phân loại lại theo chỉ số đã lưu");
        let log = std::fs::read_to_string(thu_muc_an(&nguon).join("ketqua_tach.txt")).unwrap();
        let _ = std::fs::remove_dir_all(thu_muc_an(&nguon));
        assert_eq!(log.lines().count(), 3, "{log}");
        let _ = std::fs::remove_dir_all(&goc);
    }

    #[test]
    fn hoi_luu_truoc_khi_tach_khi_luu_bang_tay() {
        let goc = std::env::temp_dir().join(format!("dema4_nut_tach_luu_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&goc);
        std::fs::create_dir_all(goc.join("n")).unwrap();
        crate::chung::thu_nghiem::tao_pdf(&goc.join("n/a.pdf"), 2);
        let cfg = CauHinh { quet_ma: false, quet_xoay: false, luu_nhan: LuuNhan::BangTay, ..Default::default() };
        let ch = cfg.cau_hinh_phan_tich();
        let mut man = ManTach { thu_muc: goc.join("n").display().to_string(), ..Default::default() };
        man.bam_phan_tich(&ch);
        cho_xong(&mut man, &ch);
        man.bang.as_mut().unwrap().gan(Nhom::Loc(Loc::TatCa), &[0, 1], &[], Nhan::NoiDung);
        man.bam_tach(&cfg);
        assert!(man.hoi_luu_tach && man.tach.is_none());
        let _ = std::fs::remove_dir_all(&goc);
    }
}
