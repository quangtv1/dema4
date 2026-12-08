//! Khối nhận diện layout (AI) của 1 trang cho lần xoá ghim: tính ở luồng nền khi hộp Xem lớn mở trang với AI bật, đệm
//! theo (hồ sơ, trang). Lúc thả chuột mà chưa có thì tính thẳng (chặn ~0,3 s) để lần xoá luôn chụp đúng khối.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex};

use eframe::egui;

use crate::chuc_nang::tach_van_ban::core::xoa_ghim_trang::{chan_tu_khung_diem, VungBaoVe};
use crate::chuc_nang::xoa_ghim::core::{mo_hinh, xu_ly};

/// Số trang giữ lại trong đệm.
const DEM_TOI_DA: usize = 64;
/// Dpi render để nhận diện (như màn Xóa ghim).
const DPI_AI: f32 = 120.0;

#[derive(Default)]
struct Hang {
    cho: VecDeque<(usize, usize)>,
    dang: HashSet<(usize, usize)>,
    xong: HashMap<(usize, usize), Arc<Vec<VungBaoVe>>>,
    /// Thứ tự vào đệm (bỏ cái cũ nhất khi đầy).
    thu_tu: VecDeque<(usize, usize)>,
    dung: bool,
}

pub struct AiTrang {
    hang: Arc<(Mutex<Hang>, Condvar)>,
    pdf: Arc<Vec<PathBuf>>,
}

/// Khối bảo vệ (tỉ lệ trang) của trang `so` (1-based) trong `pdf`; không có mô hình / lỗi → rỗng.
pub fn tinh(pdf: &std::path::Path, so: usize) -> Vec<VungBaoVe> {
    if !mo_hinh::co_san() {
        return Vec::new();
    }
    let Ok(doc) = mupdf::Document::open(pdf.to_string_lossy().as_ref()) else { return Vec::new() };
    let Ok(trang) = doc.load_page(so as i32 - 1) else { return Vec::new() };
    let Ok(anh) = crate::chung::pdf::render::render_rgb(&trang, DPI_AI) else { return Vec::new() };
    chan_tu_khung_diem(&xu_ly::khung_ai_anh(&anh), anh.rong as i64, anh.cao as i64)
}

impl AiTrang {
    pub fn moi(pdf: Vec<PathBuf>, ctx: egui::Context) -> Self {
        let hang = Arc::new((Mutex::new(Hang::default()), Condvar::new()));
        let pdf = Arc::new(pdf);
        let (h, p) = (hang.clone(), pdf.clone());
        std::thread::spawn(move || lam_viec(&h, &p, &ctx));
        Self { hang, pdf }
    }

    pub fn lay(&self, file: usize, so: usize) -> Option<Arc<Vec<VungBaoVe>>> {
        self.hang.0.lock().unwrap_or_else(|e| e.into_inner()).xong.get(&(file, so)).cloned()
    }

    /// Xếp tính nền nếu chưa có / chưa xếp. Không mô hình thì không làm gì.
    pub fn yeu(&self, file: usize, so: usize) {
        if !mo_hinh::co_san() {
            return;
        }
        let (m, cv) = &*self.hang;
        let mut h = m.lock().unwrap_or_else(|e| e.into_inner());
        let k = (file, so);
        if h.xong.contains_key(&k) || h.dang.contains(&k) || h.cho.contains(&k) {
            return;
        }
        h.cho.push_back(k);
        cv.notify_all();
    }

    /// Có sẵn thì lấy; chưa có thì tính ngay (chặn) và đệm.
    pub fn lay_hoac_tinh(&self, file: usize, so: usize) -> Arc<Vec<VungBaoVe>> {
        if let Some(v) = self.lay(file, so) {
            return v;
        }
        let v = Arc::new(self.pdf.get(file).map(|p| tinh(p, so)).unwrap_or_default());
        cat_vao(&mut self.hang.0.lock().unwrap_or_else(|e| e.into_inner()), (file, so), v.clone());
        v
    }
}

fn cat_vao(h: &mut Hang, k: (usize, usize), v: Arc<Vec<VungBaoVe>>) {
    if h.xong.insert(k, v).is_none() {
        h.thu_tu.push_back(k);
    }
    while h.thu_tu.len() > DEM_TOI_DA {
        if let Some(cu) = h.thu_tu.pop_front() {
            h.xong.remove(&cu);
        }
    }
}

impl Drop for AiTrang {
    fn drop(&mut self) {
        let (m, cv) = &*self.hang;
        m.lock().unwrap_or_else(|e| e.into_inner()).dung = true;
        cv.notify_all();
    }
}

fn lam_viec(hang: &(Mutex<Hang>, Condvar), pdf: &[PathBuf], ctx: &egui::Context) {
    loop {
        let k = {
            let (m, cv) = hang;
            let mut h = m.lock().unwrap_or_else(|e| e.into_inner());
            loop {
                if h.dung {
                    return;
                }
                if let Some(k) = h.cho.pop_front() {
                    h.dang.insert(k);
                    break k;
                }
                h = cv.wait(h).unwrap_or_else(|e| e.into_inner());
            }
        };
        let v = Arc::new(pdf.get(k.0).map(|p| tinh(p, k.1)).unwrap_or_default());
        {
            let mut h = hang.0.lock().unwrap_or_else(|e| e.into_inner());
            h.dang.remove(&k);
            cat_vao(&mut h, k, v);
        }
        ctx.request_repaint();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn khong_mo_hinh_thi_khong_khoi_nao_va_khong_xep_hang() {
        if mo_hinh::co_san() {
            return; // máy đã có mô hình: không kiểm nhánh này
        }
        let a = AiTrang::moi(vec![PathBuf::from("khong_ton_tai.pdf")], egui::Context::default());
        a.yeu(0, 1);
        assert!(a.lay(0, 1).is_none(), "không xếp hàng khi không có mô hình");
        assert!(a.lay_hoac_tinh(0, 1).is_empty());
        assert!(a.lay(0, 1).is_some(), "kết quả rỗng vẫn được đệm");
    }

    #[test]
    fn dem_bo_muc_cu_nhat_khi_day() {
        let mut h = Hang::default();
        for i in 0..DEM_TOI_DA + 5 {
            cat_vao(&mut h, (0, i), Arc::new(Vec::new()));
        }
        assert_eq!(h.xong.len(), DEM_TOI_DA);
        assert!(!h.xong.contains_key(&(0, 0)) && h.xong.contains_key(&(0, DEM_TOI_DA + 4)));
    }
}
