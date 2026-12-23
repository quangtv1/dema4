//! Quét nền đọc chữ trang scan khi Cấu hình Tách bật "Tạo PDF 2 lớp": phân tích xong là đọc lần lượt từng file (các
//! trang của file chạy song song trên `pool_quet_nen`, nửa số lõi), ghi kết quả vào `nho_lop_chu` để lệnh Tách dùng lại
//! không đọc lại. Bỏ trang Trắng / Index (không vào file tách) và trang đã có lớp chữ do app ghi. Đang Tách thì tạm
//! dừng; đổi bộ hồ sơ / tắt ô thì dừng.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;

use eframe::egui;

/// Số trang đọc xong giữa 2 lần ghi bộ nhớ ra đĩa.
const GHI_MOI: usize = 8;

/// Việc của 1 file: đường dẫn + các trang cần xét (số 1-based, góc xoay thêm).
pub type ViecFile = (PathBuf, Vec<(usize, u16)>);

#[derive(Default)]
pub struct QuetNen {
    /// Bộ file đang quét (để biết bộ hồ sơ đổi).
    pdf: Vec<PathBuf>,
    /// Mỗi file: (số trang đã xét, tổng trang cần xét).
    tien_do: Arc<Vec<(AtomicUsize, usize)>>,
    dung: Arc<AtomicBool>,
    xong: Arc<AtomicBool>,
}

impl QuetNen {
    pub fn dang_quet(&self) -> bool {
        !self.pdf.is_empty() && !self.xong.load(Ordering::Relaxed)
    }

    /// Có lượt quét cho đúng bộ file `pdf` (đang chạy hoặc đã xong).
    pub fn cung_bo(&self, pdf: &[PathBuf]) -> bool {
        !self.pdf.is_empty() && self.pdf == pdf
    }

    /// Dừng lượt đang chạy (trang đang đọc dở vẫn xong).
    pub fn dung(&mut self) {
        self.dung.store(true, Ordering::Relaxed);
        self.pdf.clear();
    }

    /// Bắt đầu quét `viec` bằng gói `ma` (dừng lượt cũ).
    pub fn bat_dau(&mut self, viec: Vec<ViecFile>, ma: String, ctx: &egui::Context) {
        self.dung();
        self.pdf = viec.iter().map(|(p, _)| p.clone()).collect();
        self.dung = Arc::new(AtomicBool::new(false));
        self.xong = Arc::new(AtomicBool::new(false));
        // Trang đã có trong bộ nhớ (lần mở trước) tính là đã xét ngay
        self.tien_do = Arc::new(viec.iter().map(|(p, ds)| (AtomicUsize::new(crate::chung::pdf::nho_lop_chu::so_da_co(p, &ma, ds)), ds.len())).collect());
        let (tien_do, dung, xong, ctx) = (self.tien_do.clone(), self.dung.clone(), self.xong.clone(), ctx.clone());
        std::thread::Builder::new()
            .name("quet-nen".into())
            .spawn(move || {
                // Báo xong cả khi luồng panic (thanh đáy không treo "đang quét nền")
                struct BaoXong(Arc<AtomicBool>, egui::Context);
                impl Drop for BaoXong {
                    fn drop(&mut self) {
                        self.0.store(true, Ordering::Relaxed);
                        self.1.request_repaint();
                    }
                }
                let _bao = BaoXong(xong, ctx.clone());
                chay(&viec, &ma, &tien_do, &dung, &ctx);
            })
            .ok();
    }

    /// (đã xét, tổng) của file thứ `i` trong bộ đang quét.
    pub fn file(&self, i: usize) -> Option<(usize, usize)> {
        self.tien_do.get(i).map(|(d, t)| (d.load(Ordering::Relaxed), *t))
    }

    /// Số file đã xét xong hết trang.
    pub fn so_file_xong(&self) -> usize {
        self.tien_do.iter().filter(|(d, t)| d.load(Ordering::Relaxed) >= *t).count()
    }
}

fn chay(viec: &[ViecFile], ma: &str, tien_do: &[(AtomicUsize, usize)], dung: &AtomicBool, ctx: &egui::Context) {
    use rayon::prelude::*;
    use crate::chung::pdf::{lop_chu_ocr, nho_lop_chu};
    for (i, (pdf, ds)) in viec.iter().enumerate() {
        // Đếm lại từ bộ nhớ: trang hộp Xem lớn / lệnh Tách đã đọc sau lúc bắt đầu cũng tính là xong
        tien_do[i].0.store(nho_lop_chu::so_da_co(pdf, ma, ds), Ordering::Relaxed);
        ctx.request_repaint();
        let can: Vec<(usize, u16)> = ds.iter().copied().filter(|&(so, goc)| nho_lop_chu::lay(pdf, so, goc, ma).is_none()).collect();
        if can.is_empty() {
            continue;
        }
        let Some(duong) = pdf.to_str() else { continue };
        lop_chu_ocr::pool_quet_nen().install(|| {
            can.par_iter().for_each_init(
                || mupdf::pdf::PdfDocument::open(duong).ok(),
                |doc, &(so, goc)| {
                    // Đang Tách: nhường lõi, chờ Tách xong
                    while lop_chu_ocr::SO_TACH_DANG_CHAY.load(Ordering::Relaxed) > 0 && !dung.load(Ordering::Relaxed) {
                        std::thread::sleep(std::time::Duration::from_millis(300));
                    }
                    if dung.load(Ordering::Relaxed) {
                        return;
                    }
                    if let Some(d) = doc.as_ref() {
                        // Lỗi đọc 1 trang: bỏ qua (Tách sẽ thử lại và báo cảnh báo)
                        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| lop_chu_ocr::doc_trang_scan_nho(d, pdf, so - 1, goc, ma)));
                    }
                    // Ghi đĩa mỗi `GHI_MOI` trang: tắt app giữa chừng chỉ mất vài trang đang đọc
                    if tien_do[i].0.fetch_add(1, Ordering::Relaxed) % GHI_MOI == GHI_MOI - 1 {
                        nho_lop_chu::luu(pdf, ma);
                    }
                    ctx.request_repaint_after(std::time::Duration::from_millis(500));
                },
            )
        });
        nho_lop_chu::luu(pdf, ma);
        if dung.load(Ordering::Relaxed) {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quet_nen_xet_het_trang_ghi_bo_nho_roi_lan_sau_khong_doc_lai() {
        let goc = std::env::temp_dir().join(format!("dema4_quet_nen_{}", std::process::id()));
        std::fs::create_dir_all(&goc).unwrap();
        crate::chung::pdf::nho_lop_chu::dung_thu_muc_thu();
        let pdf = goc.join("a.pdf");
        // Trang chữ máy: không phải scan → nhớ là "không cần lớp chữ mới", không nạp mô hình
        crate::chung::thu_nghiem::tao_pdf(&pdf, 3);
        let viec = vec![(pdf.clone(), vec![(1, 0), (2, 0), (3, 90)])];
        let ctx = egui::Context::default();
        let mut q = QuetNen::default();
        q.bat_dau(viec.clone(), String::new(), &ctx);
        for _ in 0..300 {
            if !q.dang_quet() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(!q.dang_quet() && q.cung_bo(&[pdf.clone()]));
        assert_eq!((q.file(0), q.so_file_xong()), (Some((3, 3)), 1));
        assert_eq!(crate::chung::pdf::nho_lop_chu::lay(&pdf, 3, 90, ""), Some(None));
        // Lần sau (mở lại app): đã có hết → tiến độ đủ ngay từ đầu
        let mut q2 = QuetNen::default();
        q2.bat_dau(viec, String::new(), &ctx);
        assert_eq!(q2.file(0), Some((3, 3)));
        let _ = std::fs::remove_dir_all(&goc);
    }
}
