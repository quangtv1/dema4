//! Tab Kết quả bóc — phần chạy: nạp kết quả cũ, chạy hàng loạt ở luồng nền, đọc lại 1 file, ghi Excel / Google Sheet,
//! dòng trạng thái và cảnh báo.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{self, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui;

use super::{khop_loc, so_lieu_tu_bang, tao_dich_sheet, DangChay, TongKet, TrangThai};
use crate::chuc_nang::boc_tach::gui::ManBocTach;
use crate::chuc_nang::boc_tach::core::chay::{chay_hang, SuKien};
use crate::chuc_nang::boc_tach::core::excel::{self, DongExcel};
use crate::chuc_nang::boc_tach::core::sheet::DongBoSheet;
use crate::chuc_nang::boc_tach::core::loai_tai_lieu::LoaiTaiLieu;
use crate::chuc_nang::boc_tach::core::luu::{self, BanGhi};
use crate::chung::cau_hinh::CauHinhBocTach;
use crate::giao_dien::dinh_dang::so_nguyen;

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
        self.chay.as_ref().map(|c| (c.xong, c.ds.len())).or(self.kq.doc_lai.is_some().then_some((0, 1)))
    }

    /// Bắt đầu / Chạy lại các file `ds` trên luồng nền.
    pub(crate) fn bat_dau(&mut self, mut ds: Vec<usize>, cfg: &CauHinhBocTach, khoa: &BTreeMap<String, String>, ctx: &egui::Context) {
        // Nhận kết quả lô: luôn là Gemini (mô hình "trả sẵn", không gọi mạng), không phụ thuộc mô hình đang chọn
        let nhan_lo = self.lo.nhap.is_some();
        let n = if nhan_lo { Some(crate::chuc_nang::boc_tach::core::mo_hinh::NhaCungCap::Gemini) } else { self.ncc };
        let (Some(loai), Some(n)) = (self.loai_chon().cloned(), n) else { return };
        // Danh sách có thể lập từ trước (popup license / xác nhận) mà thư mục đã đổi: bỏ chỉ số không còn, trước khi trừ lượt
        ds.retain(|&i| i < self.files.len());
        if ds.is_empty() || self.chay.is_some() {
            return;
        }
        // Bật gọi theo lô: gửi lô thay vì đọc ngay (lượt license trừ khi nhận kết quả)
        if !nhan_lo && self.lo_bat() {
            self.gui_lo(ds, cfg, khoa, ctx);
            return;
        }
        // 1 lượt cho mỗi lần Bắt đầu / Chạy lại; hết lượt → popup license, bấm chạy được thì chạy lại đúng danh sách này
        let lan = match self.license.bat_dau(crate::chung::license::ChucNang::BocTach) {
            Ok(lan) => lan,
            Err(qd) => {
                self.hop_license = Some(crate::giao_dien::hop_license::HopLicense::moi(qd));
                self.cho_chay = Some(ds);
                return;
            }
        };
        let kn = cfg.ket_noi(n, khoa.get(n.ma()).map_or("", String::as_str));
        let (dem, nhip) = (kn.dem.clone(), kn.nhip.clone());
        let mut song_song = cfg.song_song_chay(n);
        let mut ten_mo_hinh = crate::chuc_nang::boc_tach::gui::cau_hinh::ten_mo_hinh(cfg, crate::chuc_nang::boc_tach::core::mo_hinh::LuaChon::ngay(n));
        let (mo_hinh, lo): (Box<dyn crate::chuc_nang::boc_tach::core::mo_hinh::MoHinhDoc>, Option<String>) = match self.lo.nhap.take() {
            Some((job, kq)) => {
                // Chỉ render lại ảnh + tra kết quả: chạy nhiều luồng hơn
                song_song = song_song.max(4);
                let model = self.lo.ds.iter().find(|l| l.job == job).map_or_else(|| cfg.model_lo(), |l| l.model.clone());
                ten_mo_hinh = format!("Gemini theo lô · {model}");
                (Box::new(crate::chuc_nang::boc_tach::core::lo_vertex::TraSan::moi(kq, dem.clone())), Some(job))
            }
            None => (Box::new(kn), None),
        };
        let anh = cfg.anh();
        let files: Vec<(usize, PathBuf)> = ds.iter().map(|&i| (i, self.files[i].duong_dan.clone())).collect();
        let loai_chay = loai.clone();
        self.tao_sheet(cfg, khoa, ctx);
        self.tao_sao_luu(cfg, ctx);
        let dung = Arc::new(AtomicBool::new(false));
        let (gui, nhan) = mpsc::channel();
        let (d2, ctx2) = (dung.clone(), ctx.clone());
        std::thread::spawn(move || {
            chay_hang(&files, &loai, &anh, &*mo_hinh, song_song, &d2, &gui);
            ctx2.request_repaint();
        });
        self.kq.sua = None;
        self.tong_ket = None;
        self.an_hop_chay = false;
        self.tab = crate::chuc_nang::boc_tach::gui::Tab::KetQua;
        self.chay = Some(DangChay { nhan, dung, bat_dau: Instant::now(), ds, xong: 0, truong_boc: 0, bat_dau_file: HashMap::new(), dung_som: None, mo_hinh: ten_mo_hinh, lan, ok: 0, loai: loai_chay, truoc: HashMap::new(), dem, nhip, lo, loai_mo_hinh: Vec::new() });
    }

    pub(crate) fn nhan_chay(&mut self, ctx: &egui::Context, cfg: &CauHinhBocTach) {
        let Some(loai) = self.chay.as_ref().map(|c| c.loai.clone()) else { return };
        let goc = PathBuf::from(self.thu_muc.trim());

        loop {
            let Some(c) = &mut self.chay else { return };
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
                    let b = BanGhi { id: self.files[i].id, ..BanGhi::tu_ket_qua(&self.files[i].ten, &loai, &kq) };
                    let _ = crate::chuc_nang::boc_tach::core::theo_id::ghi(&goc, &b);
                    c.xong += 1;
                    c.ok += 1;
                    c.truong_boc += kq.so_co();
                    self.tt[i] = TrangThai::Xong(b);
                    self.danh_dau_sheet();
                }
                SuKien::Loi(i, e) => {
                    let _ = crate::chuc_nang::boc_tach::core::theo_id::ghi(&goc, &BanGhi { id: self.files[i].id, ..BanGhi::loi(&self.files[i].ten, &loai, self.files[i].so_trang, &e) });
                    c.xong += 1;
                    // Đọc lại bị lỗi: giữ kết quả tốt cũ (jsonl cũng giữ bản tốt), không đẩy dòng lỗi lên Sheet
                    match c.truoc.remove(&i) {
                        Some(cu @ TrangThai::Xong(_)) => self.tt[i] = cu,
                        _ => {
                            self.tt[i] = TrangThai::Loi(e);
                            self.danh_dau_sheet();
                        }
                    }
                }
                SuKien::DungSom(l) => c.dung_som = Some(l),
                SuKien::LoaiMoHinh(l) => c.loai_mo_hinh.push(l),
                SuKien::HetHang => {
                    let c = self.chay.take().unwrap();
                    self.thoi_gian_chay = Some(c.bat_dau.elapsed());
                    self.ms_chay_sao_luu.store(c.bat_dau.elapsed().as_millis() as u64, std::sync::atomic::Ordering::Relaxed);
                    self.ghi_excel(cfg);
                    self.len_bucket_ngay();
                    self.license.ket_thuc(&c.lan, c.ok > 0);
                    let mut tk = self.tinh_tong_ket(&c, &loai);
                    tk.co_telegram = c.ok > 0 && {
                        let (thu_muc, ten_loai, mo_hinh) = (self.thu_muc.trim().to_string(), loai.ten.clone(), c.mo_hinh.clone());
                        let (van_ban, ok, loi, trang, truong, tg) = (c.ds.len(), c.ok, c.xong - c.ok, tk.trang, (tk.truong_co, tk.truong_tong), tk.thoi_gian);
                        self.license.thong_ke("thong_ke_boc_tach", move |_| crate::chung::tram::so_lieu_boc_tach(&thu_muc, &ten_loai, &mo_hinh, van_ban, ok, loi, trang, truong, tg))
                    };
                    self.tong_ket = Some(tk);
                    if let Some(job) = &c.lo {
                        self.xong_nhan_lo(job);
                    }
                    return;
                }
            }
        }
    }

    /// Dữ liệu đổi → bật cờ; luồng đồng bộ ghi lại cả tab tối đa 1 lần / phút (không gọi API ở đây).
    fn danh_dau_sheet(&self) {
        for ds in [&self.sheet, &self.sao_luu].into_iter().flatten() {
            ds.danh_dau();
        }
    }

    /// Mỗi khung hình: luồng đồng bộ xin bảng → nộp toàn bộ dòng hiện có (giống file Excel).
    pub(crate) fn nop_sheet(&self) {
        let Some(loai) = self.loai_chon() else { return };
        let xin: Vec<_> = [&self.sheet, &self.sao_luu].into_iter().flatten().filter(|ds| ds.xin_bang()).collect();
        if xin.is_empty() {
            return;
        }
        let dong: Vec<Vec<String>> = (0..self.files.len()).filter_map(|i| self.dong_excel(i, loai)).map(|d| excel::dong_chu(&d, true)).collect();
        for ds in xin {
            ds.nop(excel::tieu_de(loai, true), dong.clone());
        }
    }

    fn tinh_tong_ket(&self, c: &DangChay, loai: &LoaiTaiLieu) -> TongKet {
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
        let trang = c.ds.iter().filter(|&&i| matches!(self.tt[i], TrangThai::Xong(_))).map(|&i| loai.trang_doc.cac_trang(self.files[i].so_trang).len()).sum();
        let ten_nguon = Path::new(self.thu_muc.trim()).file_name().map_or_else(|| self.thu_muc.clone(), |s| s.to_string_lossy().into_owned());
        TongKet {
            ten_nguon,
            tong: self.files.len(),
            ok,
            loi,
            trang,
            loai: loai.ten.clone(),
            truong_co: co,
            truong_tong: ok * loai.truong.len(),
            thieu,
            mo_hinh: c.mo_hinh.clone(),
            thoi_gian: c.bat_dau.elapsed(),
            so_file_chay: c.xong,
            dung_som: c.dung_som.clone(),
            loai_mo_hinh: c.loai_mo_hinh.clone(),
            excel: self.excel.clone(),
            tab_sheet: self.sheet.as_ref().map(|_| self.tab_sheet.clone()),
            co_telegram: false,
            token: c.dem.doc(),
            luc: chrono::Local::now().format("%d/%m/%Y %H:%M").to_string(),
        }
    }

    /// ReOCR: đọc lại file `i` bằng mô hình đang chọn (luồng nền); kết quả thay vào bảng + chi tiết.
    pub(super) fn doc_lai(&mut self, i: usize, cfg: &CauHinhBocTach, khoa: &BTreeMap<String, String>, ctx: &egui::Context) {
        let (Some(loai), Some(n), Some(f)) = (self.loai_chon().cloned(), self.ncc, self.files.get(i)) else { return };
        let kn = cfg.ket_noi(n, khoa.get(n.ma()).map_or("", String::as_str));
        let (pdf, anh, ctx2) = (f.duong_dan.clone(), cfg.anh(), ctx.clone());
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
            Ok(kq) => BanGhi::tu_ket_qua(&ten, &loai, &kq),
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
        self.sua_sheet(cfg, khoa, ctx);
    }

    /// Sửa 1 file (Lưu / ReOCR) ngoài lượt chạy: chưa có đồng bộ Sheet thì tạo, rồi bật cờ.
    pub(super) fn sua_sheet(&mut self, cfg: &CauHinhBocTach, khoa: &BTreeMap<String, String>, ctx: &egui::Context) {
        if self.sheet.is_none() {
            self.tao_sheet(cfg, khoa, ctx);
        }
        if self.sao_luu.is_none() {
            self.tao_sao_luu(cfg, ctx);
        }
        self.danh_dau_sheet();
    }

    /// Dòng Excel / Sheet của file `i` (đã đọc xong hoặc lỗi).
    fn dong_excel(&self, i: usize, loai: &LoaiTaiLieu) -> Option<DongExcel> {
        let f = &self.files[i];
        let goc = Path::new(self.thu_muc.trim());
        // Hồ sơ = thư mục chứa file (file ở ngay thư mục nguồn → tên thư mục nguồn)
        let ho_so = Path::new(&f.ten).parent().and_then(|p| p.file_name()).or_else(|| goc.file_name()).map_or_else(String::new, |s| s.to_string_lossy().into_owned());
        let (gia_tri, loi) = match self.tt.get(i)? {
            TrangThai::Xong(b) => (b.theo_truong(loai), None),
            TrangThai::Loi(e) => (vec![String::new(); loai.truong.len()], Some(e.clone())),
            _ => return None,
        };
        Some(DongExcel { ten_file: f.ten.clone(), ho_so, so_trang: f.so_trang, gia_tri, loi })
    }

    /// Ghi lại toàn bộ Excel từ kết quả hiện có (chạy xong / Lưu sửa tay).
    pub(crate) fn ghi_excel(&mut self, cfg: &CauHinhBocTach) {
        let Some(loai) = self.loai_chon().cloned() else { return };
        let dong: Vec<DongExcel> = (0..self.files.len()).filter_map(|i| self.dong_excel(i, &loai)).collect();
        if dong.is_empty() {
            return;
        }
        let f = excel::duong_dan(Path::new(self.thu_muc.trim()), &cfg.thu_muc_excel);
        self.excel = Some(excel::ghi(&f, &loai, &dong));
    }

    /// Đồng bộ Google Sheet theo Cấu hình (ô Google Sheet đang bật); lỗi cấu hình → ghi vào `loi_sheet`.
    /// Tab trống ở Cấu hình = tên thư mục nguồn (mỗi thư mục 1 tab, ghi lại không đè thư mục khác).
    fn tao_sheet(&mut self, cfg: &CauHinhBocTach, khoa: &BTreeMap<String, String>, ctx: &egui::Context) {
        self.sheet = None;
        self.loi_sheet = None;
        if !cfg.ghi_sheet || self.loai_chon().is_none() {
            return;
        }
        let nguon = Path::new(self.thu_muc.trim()).file_name().map_or_else(|| excel::TAB.to_string(), |s| s.to_string_lossy().into_owned());
        match tao_dich_sheet(cfg, khoa, &nguon) {
            Ok(d) => {
                self.tab_sheet = if cfg.sheet_tab.trim().is_empty() { nguon } else { cfg.sheet_tab.trim().into() };
                self.sheet = Some(DongBoSheet::moi(move |td, dong| d.ghi_lai(td, dong), Some(ctx.clone()), self.khoang_sheet));
            }
            Err(e) => self.loi_sheet = Some(e),
        }
    }

    /// Sao lưu kết quả thư mục này lên trạm (cùng nhịp cờ + 1 phút như Sheet); không có trạm thì thôi.
    fn tao_sao_luu(&mut self, cfg: &CauHinhBocTach, ctx: &egui::Context) {
        self.sao_luu = None;
        let Some(loai) = self.loai_chon() else { return };
        if !self.license.co_tram() {
            return;
        }
        let (lic, thu_muc, loai, ms) = (self.license.clone(), self.thu_muc.trim().to_string(), loai.clone(), self.ms_chay_sao_luu.clone());
        let mo_hinh = self.lua_chon().map(|c| crate::chuc_nang::boc_tach::gui::cau_hinh::ten_mo_hinh(cfg, c)).unwrap_or_default();
        let ghi = move |td: &[String], dong: &[Vec<String>]| {
            let sl = so_lieu_tu_bang(&loai, dong, Duration::from_millis(ms.load(std::sync::atomic::Ordering::Relaxed)));
            lic.gui_ngay("sao_luu_boc_tach", crate::chung::tram::sao_luu_boc_tach(&thu_muc, &loai.ten, &mo_hinh, td, dong, sl))
        };
        self.sao_luu = Some(DongBoSheet::moi(ghi, Some(ctx.clone()), self.khoang_sheet));
    }

    /// Dòng đáy khi đang chạy / sau khi chạy (None = chưa chạy lần nào trong danh sách này).
    pub(in crate::chuc_nang::boc_tach::gui) fn dong_trang_thai(&self, job: &mut egui::text::LayoutJob, c: &crate::chuc_nang::boc_tach::gui::kieu_red_hat::ChuDay) -> bool {
        let (thuong, dam, c_loi) = (c.thuong.clone(), c.dam.clone(), c.loi.clone());
        let n = self.loai_chon().map_or(0, |l| l.truong.len());
        if let Some(c) = &self.chay {
            // Đang chạy: đã bóc · lỗi · thời gian đã chạy · tốc độ · còn lại dự tính · token
            let (tong, loi) = (c.ds.len(), c.xong - c.ok);
            let da_chay = c.bat_dau.elapsed();
            job.append("Đã bóc ", 0.0, thuong.clone());
            job.append(&format!("{}/{}", so_nguyen(c.ok), so_nguyen(tong)), 0.0, dam.clone());
            job.append(" file · lỗi ", 0.0, thuong.clone());
            job.append(&so_nguyen(loi), 0.0, if loi > 0 { c_loi.clone() } else { dam.clone() });
            job.append(" · đã chạy ", 0.0, thuong.clone());
            job.append(&crate::giao_dien::dinh_dang::gio_phut_giay(da_chay), 0.0, dam.clone());
            let (toc_do, con) = toc_do_va_con_lai(c.xong, tong, da_chay);
            job.append(" · ", 0.0, thuong.clone());
            match toc_do {
                Some(v) => job.append(&format!("{v:.1}").replace('.', ","), 0.0, dam.clone()),
                None => job.append("–", 0.0, thuong.clone()),
            }
            job.append(" file/phút · còn lại ", 0.0, thuong.clone());
            match con {
                Some(t) => job.append(&format!("~{}", crate::giao_dien::dinh_dang::gio_phut_giay(t)), 0.0, dam.clone()),
                None => job.append("đang tính…", 0.0, thuong.clone()),
            }
            let (vao, ra, _) = c.dem.doc();
            if vao + ra > 0 {
                job.append(" · token ", 0.0, thuong.clone());
                job.append(&format!("{} vào / {} ra", so_nguyen(vao as usize), so_nguyen(ra as usize)), 0.0, dam.clone());
            }
            return true;
        }
        let (ok, loi, co) = self.tt.iter().fold((0, 0, 0), |(o, l, c), t| match t {
            TrangThai::Xong(b) => (o + 1, l, c + b.gia_tri.values().filter(|g| !g.is_empty()).count()),
            TrangThai::Loi(_) => (o, l + 1, c),
            _ => (o, l, c),
        });
        if ok + loi == 0 {
            return self.chu_lo(job, &thuong, &dam, &c_loi);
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
        self.chu_lo(job, &thuong, &dam, &c_loi);
        true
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
