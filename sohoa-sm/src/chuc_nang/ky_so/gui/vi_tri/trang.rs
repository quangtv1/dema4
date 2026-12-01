//! Luồng nền của vùng xem trang: mở PDF bằng MuPDF, render trang lớn và ảnh nhỏ theo yêu cầu, tìm dòng chữ làm
//! mốc đặt chữ ký. MuPDF chỉ chạm ở luồng này; giao diện chỉ nhận ảnh và số đo qua kênh.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};

use eframe::egui::{self, ColorImage};

use crate::chung::pdf::render::render_rgb_kem_chu_thich;

/// Yêu cầu gửi cho luồng render.
pub(super) enum Yeu {
    /// Trang `so` (từ 1), cạnh dài `canh_dai` điểm ảnh.
    Trang { so: u32, canh_dai: u32 },
    Nho { so: u32 },
}

/// Kết quả từ luồng render.
pub(super) enum Tin {
    /// Kích thước (pt, theo chiều người xem thấy) từng trang.
    Mo(Result<Vec<(f64, f64)>, String>),
    Trang { so: u32, anh: ColorImage },
    Nho { so: u32, anh: ColorImage },
    Loi { so: u32, loi: String },
    /// Yêu cầu trang lớn `so` bị bỏ vì có quá nhiều yêu cầu mới hơn; trang còn hiện thì giao diện xin lại.
    Bo { so: u32 },
}

/// Luồng render của một file đang xem. Thả đối tượng này thì luồng tự dừng.
pub(super) struct NenXem {
    pub gui: Sender<Yeu>,
    pub nhan: Receiver<Tin>,
}

/// Cạnh dài ảnh nhỏ (điểm ảnh).
pub(super) const CANH_NHO: u32 = 200;
/// Số yêu cầu trang lớn giữ trong hàng chờ (các trang đang hiện cùng lúc ở chế độ liên tiếp / lưới).
const TRANG_CHO_TOI_DA: usize = 6;

impl NenXem {
    pub(super) fn mo(duong_dan: PathBuf, ctx: egui::Context) -> Self {
        let (gui, nhan_yeu) = mpsc::channel();
        let (gui_tin, nhan) = mpsc::channel();
        std::thread::spawn(move || chay(&duong_dan, &nhan_yeu, &gui_tin, &ctx));
        Self { gui, nhan }
    }
}

/// File tới cỡ này được đọc hẳn vào bộ nhớ để xem; lớn hơn thì mở theo đường dẫn.
const XEM_TU_BO_NHO_TOI_DA: u64 = 300 * 1024 * 1024;

fn mo_tai_lieu(duong_dan: &Path) -> Result<(mupdf::Document, Vec<(f64, f64)>), String> {
    // Xem từ bản sao trong bộ nhớ để không giữ file mở: trên Windows, file đang mở thì không ghi đè / đổi tên được,
    // nên chế độ "Ghi đè" sẽ lỗi với chính file đang xem.
    let nho = std::fs::metadata(duong_dan).is_ok_and(|m| m.len() <= XEM_TU_BO_NHO_TOI_DA);
    let tl = match nho.then(|| std::fs::read(duong_dan)) {
        Some(Ok(du_lieu)) => mupdf::Document::from_bytes(&du_lieu, "application/pdf"),
        _ => mupdf::Document::open(duong_dan.to_string_lossy().as_ref()),
    }
    .map_err(|e| e.to_string())?;
    let n = tl.page_count().map_err(|e| e.to_string())?;
    let mut cac = Vec::with_capacity(n.max(0) as usize);
    for i in 0..n {
        let b = tl.load_page(i).and_then(|t| t.bounds()).map_err(|e| e.to_string())?;
        cac.push((f64::from(b.x1 - b.x0), f64::from(b.y1 - b.y0)));
    }
    if cac.is_empty() {
        return Err("File PDF không có trang nào.".into());
    }
    Ok((tl, cac))
}

fn ve_trang(tl: &mupdf::Document, so: u32, kich: (f64, f64), canh_dai: u32, nho: bool) -> Result<ColorImage, String> {
    let trang = tl.load_page(so as i32 - 1).map_err(|e| e.to_string())?;
    let dpi = (f64::from(canh_dai) * 72.0 / kich.0.max(kich.1).max(1.0)).clamp(10.0, 400.0) as f32;
    let mut anh = render_rgb_kem_chu_thich(&trang, dpi)?;
    if nho {
        // Ảnh nhỏ của bản scan: nét chữ mảnh bị nhạt khi thu nhỏ, làm đậm lại (gamma 2) cho dễ nhận trang
        for v in &mut anh.du_lieu {
            *v = ((u16::from(*v) * u16::from(*v)) / 255) as u8;
        }
    }
    Ok(ColorImage::from_rgb([anh.rong, anh.cao], &anh.du_lieu))
}

fn chay(duong_dan: &Path, nhan_yeu: &Receiver<Yeu>, gui: &Sender<Tin>, ctx: &egui::Context) {
    let (tl, kich) = match mo_tai_lieu(duong_dan) {
        Ok(x) => x,
        Err(e) => {
            let _ = gui.send(Tin::Mo(Err(e)));
            ctx.request_repaint();
            return;
        }
    };
    if gui.send(Tin::Mo(Ok(kich.clone()))).is_err() {
        return;
    }
    ctx.request_repaint();
    let mut cho: VecDeque<Yeu> = VecDeque::new();
    loop {
        // Lấy hết yêu cầu đang chờ; nếu hết việc thì đợi yêu cầu kế
        loop {
            match nhan_yeu.try_recv() {
                Ok(y) => cho.push_back(y),
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => return,
            }
        }
        if cho.is_empty() {
            match nhan_yeu.recv() {
                Ok(y) => cho.push_back(y),
                Err(_) => return,
            }
            continue;
        }
        // Trang lớn đi trước ảnh nhỏ, cái mới nhất làm trước. Hàng chờ trang lớn quá dài (cuộn nhanh) thì bỏ các
        // yêu cầu cũ nhất và báo lại, để trang nào còn hiện được xin lại chứ không kẹt ở ảnh nhỏ phóng to.
        let lon: Vec<usize> = cho.iter().enumerate().filter(|(_, y)| matches!(y, Yeu::Trang { .. })).map(|(i, _)| i).collect();
        for &i in lon.iter().rev().skip(TRANG_CHO_TOI_DA) {
            if let Some(Yeu::Trang { so, .. }) = cho.remove(i) {
                let _ = gui.send(Tin::Bo { so });
            }
        }
        let vi_tri = cho.iter().rposition(|y| matches!(y, Yeu::Trang { .. })).or(cho.len().checked_sub(1));
        let Some(y) = vi_tri.and_then(|i| cho.remove(i)) else { continue };
        let (so, canh, nho) = match y {
            Yeu::Trang { so, canh_dai } => (so, canh_dai, false),
            Yeu::Nho { so } => (so, CANH_NHO, true),
        };
        let Some(k) = kich.get((so as usize).wrapping_sub(1)).copied() else { continue };
        let tin = match ve_trang(&tl, so, k, canh, nho) {
            Ok(anh) if nho => Tin::Nho { so, anh },
            Ok(anh) => Tin::Trang { so, anh },
            Err(loi) => Tin::Loi { so, loi },
        };
        if gui.send(tin).is_err() {
            return;
        }
        ctx.request_repaint();
    }
}
