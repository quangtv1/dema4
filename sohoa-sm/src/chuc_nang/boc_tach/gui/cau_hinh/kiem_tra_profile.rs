//! "Kiểm tra" một profile ở bảng Profile bóc tách: thử đủ 3 khâu trước khi chạy thật — đọc được Nguồn (thư mục trên máy
//! có PDF / kho liệt kê được thư mục), gọi được Mô hình (liệt kê model), ghi được nơi Lưu (thư mục Excel ghi được, Google
//! Sheet đọc + ghi được, thư mục Drive tạo được Sheet). Chạy ở luồng nền; kết quả theo mã profile.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::Arc;
use std::time::Duration;

use eframe::egui;

use crate::chuc_nang::boc_tach::core::profile::{self as pf, ProfileBocTach, ViTriNguon};
use crate::chung::cau_hinh::{CachGhiSheet, CauHinhBocTach};
use crate::chung::luu_tru_s3::bi_mat::KhoBiMat;
use crate::chung::luu_tru_s3::kho_dang_nhap as kdn;
use crate::chung::luu_tru_s3::s3::{KhachS3, NGHI_THU_LAI};

/// Kết quả kiểm tra theo mã profile.
#[derive(Default)]
pub struct KiemTraProfile {
    cho: Vec<(String, Receiver<Result<(), String>>)>,
    kq: HashMap<String, Result<(), String>>,
    bm: Option<Arc<dyn KhoBiMat>>,
}

/// Trạng thái hiện ở cột Trạng thái.
pub enum TrangThai<'a> {
    ChuaTest,
    Dang,
    SanSang,
    Loi(&'a str),
}

impl KiemTraProfile {
    pub fn trang_thai(&self, ma: &str) -> TrangThai<'_> {
        if self.cho.iter().any(|(m, _)| m == ma) {
            return TrangThai::Dang;
        }
        match self.kq.get(ma) {
            None => TrangThai::ChuaTest,
            Some(Ok(())) => TrangThai::SanSang,
            Some(Err(e)) => TrangThai::Loi(e),
        }
    }

    /// Bắt đầu kiểm tra profile `p` với cấu hình (bản nháp) `ch`.
    pub fn chay(&mut self, ctx: &egui::Context, ch: &CauHinhBocTach, p: &ProfileBocTach, khoa: &BTreeMap<String, String>) {
        let bm = Arc::clone(self.bm.get_or_insert_with(crate::chung::luu_tru_s3::bi_mat::kho_he_thong));
        let (ch, p, khoa, ctx) = (ch.clone(), p.clone(), khoa.clone(), ctx.clone());
        let ma = p.ma.clone();
        let (gui, nhan) = mpsc::channel();
        std::thread::spawn(move || {
            let kq = kiem_tra(&ch, &p, &khoa, &*bm);
            let _ = gui.send(kq);
            ctx.request_repaint();
        });
        self.kq.remove(&ma);
        self.cho.retain(|(m, _)| *m != ma);
        self.cho.push((ma, nhan));
    }

    pub fn nhan(&mut self, ctx: &egui::Context) {
        let mut con = Vec::new();
        for (ma, n) in self.cho.drain(..) {
            match n.try_recv() {
                Ok(kq) => {
                    self.kq.insert(ma, kq);
                }
                Err(TryRecvError::Empty) => con.push((ma, n)),
                Err(TryRecvError::Disconnected) => {}
            }
        }
        if !con.is_empty() {
            ctx.request_repaint_after(Duration::from_millis(150));
        }
        self.cho = con;
    }
}

/// Thử Nguồn → Mô hình → Lưu; lỗi đầu tiên dừng lại, báo rõ khâu nào.
fn kiem_tra(ch: &CauHinhBocTach, p: &ProfileBocTach, khoa: &BTreeMap<String, String>, bm: &dyn KhoBiMat) -> Result<(), String> {
    // 1 · Nguồn
    let nguon: Vec<_> = p.nguon.iter().filter(|n| n.bat).collect();
    if nguon.is_empty() {
        return Err("Nguồn: chưa có đầu vào nào đang dùng".into());
    }
    for n in nguon {
        match &n.vi_tri {
            ViTriNguon::May { thu_muc } => {
                let d = Path::new(thu_muc.trim());
                if !d.is_dir() {
                    return Err(format!("Nguồn: không thấy thư mục {}", thu_muc.trim()));
                }
                if !co_pdf(d, 3) {
                    return Err(format!("Nguồn: thư mục {} không có file PDF", thu_muc.trim()));
                }
            }
            ViTriNguon::Kho(nk) => {
                let kho = ch.kho.iter().find(|k| k.ma == nk.ma_kho).ok_or("Nguồn: kho không còn trong Kho đám mây")?;
                let k = kdn::doc_khoa(bm, kho).ok_or_else(|| format!("Nguồn: kho {} chưa có khoá — bấm Kết nối ở Kho đám mây", kho.ten))?;
                let kh = KhachS3::tu_cau_hinh(kho.loai, &kho.dich(&nk.vi_tri()), &k, true).map_err(|e| format!("Nguồn {}: {}", kho.ten, e.chu()))?;
                kh.liet_ke_muc(kh.tien_to(), None, 1, NGHI_THU_LAI).map_err(|e| format!("Nguồn {}: {}", kho.ten, e.chu()))?;
            }
        }
    }
    // 2 · Mô hình
    let mo_hinh: Vec<_> = p.mo_hinh.iter().filter(|m| m.bat).collect();
    if mo_hinh.is_empty() {
        return Err("Mô hình: chưa bật mô hình nào".into());
    }
    for m in mo_hinh {
        let k = pf::tim(&ch.ds_mo_hinh, &m.ma).ok_or("Mô hình: không còn trong Kho đám mây")?;
        k.ket_noi(&m.gioi_han, pf::khoa_mo_hinh(khoa, k)).liet_ke_model().map_err(|e| format!("Mô hình {}: {e}", k.ten))?;
    }
    // 3 · Lưu
    if p.excel && !p.thu_muc_excel.trim().is_empty() {
        let d = Path::new(p.thu_muc_excel.trim());
        let thu = d.join(".sohoa-sm-kiem-tra-ghi");
        std::fs::write(&thu, b"ok").map_err(|e| format!("Lưu: không ghi được vào thư mục Excel {} ({e})", d.display()))?;
        let _ = std::fs::remove_file(&thu);
    }
    for s in p.sheet.iter().filter(|s| s.bat) {
        if s.tao_moi {
            let dr = &ch.drive_sheet;
            if dr.link.trim().is_empty() {
                return Err("Lưu: Sheet tạo mới chưa có thư mục Drive (Kho đám mây › Google Sheet)".into());
            }
            let f = Some(dr.file_khoa.trim().to_string()).filter(|f| !f.is_empty()).or_else(|| ch.khoa_sa_co_san()).ok_or("Lưu: chưa có khoá service account cho thư mục Drive")?;
            crate::chuc_nang::boc_tach::core::sheet::kiem_tra_thu_muc(&f, &dr.link).map_err(|e| format!("Lưu (Drive): {e}"))?;
            continue;
        }
        if !s.la_cu() {
            let f = Some(ch.drive_sheet.file_khoa.trim().to_string()).filter(|f| !f.is_empty()).or_else(|| ch.khoa_sa_co_san()).ok_or("Lưu: chưa có khoá service account (Kho đám mây › Tài khoản Google)")?;
            if s.link.trim().is_empty() {
                return Err("Lưu: Sheet chỉ định chưa có link".into());
            }
            crate::chuc_nang::boc_tach::core::sheet::kiem_tra_sa(&f, &s.link).map_err(|e| format!("Lưu (Sheet chỉ định): {e}"))?;
            continue;
        }
        let k = ch.ds_sheet.iter().find(|x| x.ma == s.ma).ok_or("Lưu: Google Sheet không còn trong Kho đám mây")?;
        match k.cach {
            CachGhiSheet::ServiceAccount => {
                crate::chuc_nang::boc_tach::core::sheet::kiem_tra_sa(&k.file_khoa, &k.link).map_err(|e| format!("Lưu ({}): {e}", k.ten))?;
            }
            CachGhiSheet::AppsScript => {
                if pf::khoa_sheet(khoa, &k.ma).0.trim().is_empty() {
                    return Err(format!("Lưu ({}): chưa có URL Apps Script", k.ten));
                }
            }
        }
    }
    Ok(())
}

/// Có ít nhất 1 file PDF trong `d` (xuống tối đa `sau` cấp thư mục con).
fn co_pdf(d: &Path, sau: u32) -> bool {
    let Ok(rd) = std::fs::read_dir(d) else { return false };
    let mut con = Vec::new();
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            con.push(p);
        } else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("pdf")) {
            return true;
        }
    }
    sau > 0 && con.iter().any(|c| co_pdf(c, sau - 1))
}
