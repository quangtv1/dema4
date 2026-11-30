//! Luồng nền của vùng xem trang: mở PDF bằng MuPDF, render trang lớn và ảnh nhỏ theo yêu cầu, tìm dòng chữ làm
//! mốc đặt chữ ký. MuPDF chỉ chạm ở luồng này; giao diện chỉ nhận ảnh và số đo qua kênh.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};

use eframe::egui::{self, ColorImage};

use crate::chung::pdf::render::render_rgb;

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
}

/// Luồng render của một file đang xem. Thả đối tượng này thì luồng tự dừng.
pub(super) struct NenXem {
    pub gui: Sender<Yeu>,
    pub nhan: Receiver<Tin>,
}

/// Cạnh dài ảnh nhỏ (điểm ảnh).
pub(super) const CANH_NHO: u32 = 160;

impl NenXem {
    pub(super) fn mo(duong_dan: PathBuf, ctx: egui::Context) -> Self {
        let (gui, nhan_yeu) = mpsc::channel();
        let (gui_tin, nhan) = mpsc::channel();
        std::thread::spawn(move || chay(&duong_dan, &nhan_yeu, &gui_tin, &ctx));
        Self { gui, nhan }
    }
}

fn mo_tai_lieu(duong_dan: &Path) -> Result<(mupdf::Document, Vec<(f64, f64)>), String> {
    let tl = mupdf::Document::open(duong_dan.to_string_lossy().as_ref()).map_err(|e| e.to_string())?;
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

fn ve_trang(tl: &mupdf::Document, so: u32, kich: (f64, f64), canh_dai: u32) -> Result<ColorImage, String> {
    let trang = tl.load_page(so as i32 - 1).map_err(|e| e.to_string())?;
    let dpi = (f64::from(canh_dai) * 72.0 / kich.0.max(kich.1).max(1.0)).clamp(10.0, 400.0) as f32;
    let anh = render_rgb(&trang, dpi)?;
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
        // Trang lớn đi trước ảnh nhỏ; trang lớn mới nhất thay các yêu cầu trang lớn cũ
        let vi_tri = cho.iter().rposition(|y| matches!(y, Yeu::Trang { .. })).or(Some(0));
        let Some(y) = vi_tri.and_then(|i| cho.remove(i)) else { continue };
        if matches!(y, Yeu::Trang { .. }) {
            cho.retain(|k| !matches!(k, Yeu::Trang { .. }));
        }
        let (so, canh, nho) = match y {
            Yeu::Trang { so, canh_dai } => (so, canh_dai, false),
            Yeu::Nho { so } => (so, CANH_NHO, true),
        };
        let Some(k) = kich.get((so as usize).wrapping_sub(1)).copied() else { continue };
        let tin = match ve_trang(&tl, so, k, canh) {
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

/// Vị trí dòng chữ tìm được: số trang, kích thước trang (pt) và hộp chữ (pt, gốc trên trái: x0, y0, x1, y1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ViTriChu {
    pub trang: u32,
    pub kich: (f64, f64),
    pub hop: (f64, f64, f64, f64),
}

/// Tìm `chu` (không phân biệt hoa thường) từ trang cuối lên; lấy lần xuất hiện thấp nhất của trang đầu tiên có chữ.
pub(crate) fn tim_chu(duong_dan: &Path, chu: &str) -> Result<Option<ViTriChu>, String> {
    let (tl, kich) = mo_tai_lieu(duong_dan)?;
    for so in (1..=kich.len() as u32).rev() {
        let trang = tl.load_page(so as i32 - 1).map_err(|e| e.to_string())?;
        let b = trang.bounds().map_err(|e| e.to_string())?;
        let quads = trang.search(chu, 32).map_err(|e| e.to_string())?;
        let hop = quads
            .iter()
            .map(|q| {
                let xs = [q.ul.x, q.ur.x, q.ll.x, q.lr.x];
                let ys = [q.ul.y, q.ur.y, q.ll.y, q.lr.y];
                let cuc = |v: [f32; 4], max: bool| v.into_iter().fold(if max { f32::MIN } else { f32::MAX }, |a, x| if max { a.max(x) } else { a.min(x) });
                (f64::from(cuc(xs, false) - b.x0), f64::from(cuc(ys, false) - b.y0), f64::from(cuc(xs, true) - b.x0), f64::from(cuc(ys, true) - b.y0))
            })
            .max_by(|a, c| a.3.total_cmp(&c.3));
        if let Some(hop) = hop {
            return Ok(Some(ViTriChu { trang: so, kich: kich[so as usize - 1], hop }));
        }
    }
    Ok(None)
}
