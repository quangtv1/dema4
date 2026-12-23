//! Đếm trang có lớp chữ (PDF 2 lớp / chữ thật) của các hồ sơ đang mở — mục "PDF/A" ở thanh đáy. Chạy nền 1 lần cho mỗi
//! bộ hồ sơ; chỉ đọc cấu trúc trang (font trong tài nguyên), không dựng hình.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use eframe::egui;

/// Mỗi hồ sơ: `(số trang có lớp chữ, tổng trang)`; `None` = chưa đếm xong / không mở được.
type KetQua = Arc<Mutex<Vec<Option<(usize, usize)>>>>;

#[derive(Default)]
pub struct DemLopChu {
    pdf: Vec<PathBuf>,
    kq: KetQua,
    dung: Arc<AtomicBool>,
}

impl DemLopChu {
    /// Đặt bộ hồ sơ; khác bộ đang đếm thì bỏ lượt cũ, đếm lại ở nền.
    pub fn dat(&mut self, pdf: Vec<PathBuf>, ctx: &egui::Context) {
        if pdf == self.pdf {
            return;
        }
        self.dung.store(true, Ordering::Relaxed);
        self.dung = Arc::new(AtomicBool::new(false));
        self.kq = Arc::new(Mutex::new(vec![None; pdf.len()]));
        self.pdf = pdf.clone();
        let (kq, dung, ctx) = (self.kq.clone(), self.dung.clone(), ctx.clone());
        std::thread::spawn(move || {
            for (i, p) in pdf.iter().enumerate() {
                if dung.load(Ordering::Relaxed) {
                    return;
                }
                if let Some(d) = dem_file(p) {
                    if let Ok(mut v) = kq.lock() {
                        v[i] = Some(d);
                    }
                }
            }
            ctx.request_repaint();
        });
    }

    /// Chữ của mục PDF/A: cả bộ → `x/y file` (file mọi trang có lớp chữ); 1 hồ sơ → `x/y trang`. Chưa đếm xong → `None`.
    pub fn chu(&self, ho_so: Option<u32>) -> Option<String> {
        let v = self.kq.lock().ok()?;
        match ho_so {
            Some(h) => v.get(h as usize).copied().flatten().map(|(co, tong)| format!("{co}/{tong} trang")),
            None => {
                if v.iter().any(Option::is_none) && v.len() > 0 {
                    return None;
                }
                let du = v.iter().flatten().filter(|(co, tong)| *tong > 0 && co == tong).count();
                Some(format!("{du}/{} file", v.len()))
            }
        }
    }
}

impl DemLopChu {
    /// File thứ `i` đã đếm xong và mọi trang có lớp chữ.
    pub fn du_lop(&self, i: usize) -> bool {
        self.kq.lock().ok().and_then(|v| v.get(i).copied().flatten()).is_some_and(|(co, tong)| tong > 0 && co == tong)
    }
}

fn dem_file(p: &std::path::Path) -> Option<(usize, usize)> {
    let doc = mupdf::pdf::PdfDocument::open(p.to_str()?).ok()?;
    let n = doc.page_count().ok()?.max(0) as usize;
    Some(((0..n).filter(|&so| crate::chung::pdf::lop_chu::co_chu(&doc, so)).count(), n))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dem_trang_co_lop_chu_theo_file_va_ca_bo() {
        let goc = std::env::temp_dir().join(format!("dema4_dem_lop_chu_{}", std::process::id()));
        std::fs::create_dir_all(&goc).unwrap();
        let (a, b) = (goc.join("a.pdf"), goc.join("b.pdf"));
        crate::chung::thu_nghiem::tao_pdf(&a, 3);
        std::fs::write(&b, b"khong phai pdf").unwrap();
        assert_eq!(dem_file(&a), Some((3, 3)));
        assert_eq!(dem_file(&b), None);
        let mut d = DemLopChu::default();
        d.dat(vec![a.clone()], &egui::Context::default());
        for _ in 0..200 {
            if d.chu(None).is_some() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_eq!(d.chu(None).as_deref(), Some("1/1 file"));
        assert_eq!(d.chu(Some(0)).as_deref(), Some("3/3 trang"));
        let _ = std::fs::remove_dir_all(&goc);
    }
}
