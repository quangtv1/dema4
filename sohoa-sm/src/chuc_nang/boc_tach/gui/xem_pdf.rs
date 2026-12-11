//! Khung xem PDF của màn Bóc tách: các trang xếp dọc, rộng theo khung × thu phóng; trang render ở luồng nền
//! (1 luồng, giữ PDF đang mở), chỉ trang đang thấy mới render, ảnh theo bậc bề rộng để không render lại khi kéo nhẹ.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};

use eframe::egui::{self, Color32, Rect, Sense, Stroke, TextureHandle};

use crate::giao_dien::chu_de;
use crate::giao_dien::chu_de::{CHU_PHU, VIEN_NHAT};

/// Nấc thu phóng (%).
pub const NAC: [u16; 8] = [50, 67, 75, 100, 125, 150, 200, 300];
const KHE: f32 = 8.0;
const LE: f32 = 10.0;
const NEN_KHUNG: Color32 = Color32::from_rgb(0xE9, 0xE9, 0xE9);

enum Tin {
    Mo(u64, PathBuf),
    Ve(u64, usize, u32),
}

enum Ve {
    KichThuoc(u64, Vec<(f32, f32)>),
    Anh(u64, usize, u32, egui::ColorImage),
    Loi(u64, String),
}

pub struct XemPdf {
    pdf: Option<PathBuf>,
    /// Kích thước trang (pt); trống = đang mở.
    kich_thuoc: Vec<(f32, f32)>,
    anh: HashMap<(usize, u32), TextureHandle>,
    cho: HashSet<(usize, u32)>,
    loi: Option<String>,
    the_he: u64,
    gui: Sender<Tin>,
    nhan: Receiver<Ve>,
    pub nac: usize,
    /// 2 trang cạnh nhau (100% = 2 trang vừa khít bề ngang khung); tắt = 1 trang mỗi hàng.
    pub hai_trang: bool,
    /// Trang vừa chiều cao khung (bỏ qua `nac`); bấm + / − thì về nấc gần nhất.
    vua_cao: bool,
    /// Tỉ lệ (%) đang dùng khi vừa chiều cao, so với 100% = vừa bề ngang (tính lúc vẽ).
    ty_le_vua: u16,
    /// Trang đang nằm giữa khung (theo vị trí cuộn lần vẽ trước).
    trang_giua: usize,
    /// Lần vẽ tới: cuộn để trang này nằm giữa khung.
    cuon_toi_trang: Option<usize>,
    /// PDF trên kho (URL public) đang tải về bộ đệm xem.
    dang_tai: bool,
}

impl Default for XemPdf {
    fn default() -> Self {
        Self::moi()
    }
}

impl XemPdf {
    pub fn moi() -> Self {
        let (gui, nhan_tin) = mpsc::channel::<Tin>();
        let (gui_ve, nhan) = mpsc::channel::<Ve>();
        std::thread::spawn(move || luong_ve(nhan_tin, gui_ve));
        Self { pdf: None, kich_thuoc: vec![], anh: HashMap::new(), cho: HashSet::new(), loi: None, the_he: 0, gui, nhan, nac: 3, hai_trang: false, vua_cao: false, ty_le_vua: 100, trang_giua: 0, cuon_toi_trang: None, dang_tai: false }
    }

    pub fn ty_le(&self) -> u16 {
        if self.vua_cao { self.ty_le_vua } else { NAC[self.nac] }
    }

    /// Nấc gần tỉ lệ đang hiện nhất (khi đang vừa chiều cao).
    fn nac_gan(&self) -> usize {
        (0..NAC.len()).min_by_key(|&i| NAC[i].abs_diff(self.ty_le())).unwrap_or(3)
    }

    pub fn co_the_to(&self) -> bool {
        if self.vua_cao { NAC.iter().any(|n| *n > self.ty_le_vua) } else { self.nac + 1 < NAC.len() }
    }

    pub fn co_the_nho(&self) -> bool {
        if self.vua_cao { NAC.iter().any(|n| *n < self.ty_le_vua) } else { self.nac > 0 }
    }

    /// Nút +: nấc kế tiếp lớn hơn tỉ lệ đang hiện; giữ trang đang xem ở giữa.
    pub fn phong_to(&mut self) {
        if self.vua_cao {
            self.nac = NAC.iter().position(|n| *n > self.ty_le_vua).unwrap_or(self.nac_gan());
            self.vua_cao = false;
        } else if self.nac + 1 < NAC.len() {
            self.nac += 1;
        }
        self.cuon_toi_trang = Some(self.trang_giua);
    }

    /// Nút −: nấc kế tiếp nhỏ hơn tỉ lệ đang hiện.
    pub fn thu_nho(&mut self) {
        if self.vua_cao {
            self.nac = NAC.iter().rposition(|n| *n < self.ty_le_vua).unwrap_or(self.nac_gan());
            self.vua_cao = false;
        } else if self.nac > 0 {
            self.nac -= 1;
        }
        self.cuon_toi_trang = Some(self.trang_giua);
    }

    /// Nút "Vừa chiều cao": trang đang xem cao vừa khung, trục giữa trang trùng trục giữa khung.
    pub fn vua_chieu_cao(&mut self) {
        self.vua_cao = true;
        self.cuon_toi_trang = Some(self.trang_giua);
    }

    pub fn dang_vua_cao(&self) -> bool {
        self.vua_cao
    }

    /// Mở file khác (cùng file → không làm gì).
    pub fn mo(&mut self, pdf: Option<&Path>) {
        if self.pdf.as_deref() == pdf {
            return;
        }
        self.the_he += 1;
        self.pdf = pdf.map(Path::to_path_buf);
        self.kich_thuoc.clear();
        self.anh.clear();
        self.cho.clear();
        self.loi = None;
        self.trang_giua = 0;
        self.cuon_toi_trang = None;
        self.dang_tai = self.pdf.as_deref().is_some_and(|p| la_url(p).is_some());
        if let Some(p) = &self.pdf {
            let _ = self.gui.send(Tin::Mo(self.the_he, p.clone()));
        }
    }

    fn nhan_anh(&mut self, ctx: &egui::Context) {
        while let Ok(v) = self.nhan.try_recv() {
            match v {
                Ve::KichThuoc(t, k) if t == self.the_he => {
                    self.kich_thuoc = k;
                    self.dang_tai = false;
                }
                Ve::Anh(t, i, bac, anh) if t == self.the_he => {
                    self.cho.remove(&(i, bac));
                    let tex = ctx.load_texture(format!("bt_trang_{t}_{i}_{bac}"), anh, egui::TextureOptions::LINEAR);
                    self.anh.insert((i, bac), tex);
                }
                Ve::Loi(t, e) if t == self.the_he => {
                    self.loi = Some(e);
                    self.dang_tai = false;
                }
                _ => {}
            }
        }
    }

    pub fn ve(&mut self, ui: &mut egui::Ui) {
        self.nhan_anh(ui.ctx());
        let khung = ui.available_rect_before_wrap();
        ui.painter().rect_filled(khung, 0.0, NEN_KHUNG);
        if self.pdf.is_none() {
            return;
        }
        if let Some(e) = &self.loi {
            ui.painter().text(khung.center(), egui::Align2::CENTER_CENTER, e, egui::FontId::proportional(chu_de::co(12.0)), CHU_PHU);
            return;
        }
        if self.kich_thuoc.is_empty() {
            if self.dang_tai {
                ui.painter().text(khung.center(), egui::Align2::CENTER_CENTER, "Đang tải PDF từ kho…", egui::FontId::proportional(chu_de::co(12.0)), CHU_PHU);
            }
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(50));
            return;
        }
        let ppp = ui.ctx().pixels_per_point();
        // Bố cục: mỗi hàng 1 hoặc 2 trang, trang rộng bằng nhau; hàng cao bằng trang cao nhất của hàng
        let cot = if self.hai_trang { 2 } else { 1 };
        let rong_100 = (khung.width() - 2.0 * LE - (cot - 1) as f32 * KHE) / cot as f32;
        let rong = if self.vua_cao {
            // Trang đang xem (hoặc trang cao nhất của hàng) vừa chiều cao khung
            let dau_hang = self.trang_giua.min(self.kich_thuoc.len() - 1) / cot * cot;
            let ti = self.kich_thuoc[dau_hang..(dau_hang + cot).min(self.kich_thuoc.len())].iter().map(|(w, h)| h / w).fold(0.0, f32::max);
            let r = ((khung.height() - 2.0 * LE) / ti.max(0.01)).max(40.0);
            self.ty_le_vua = (r / rong_100.max(1.0) * 100.0).round().clamp(1.0, 999.0) as u16;
            r
        } else {
            (rong_100 * self.ty_le() as f32 / 100.0).max(40.0)
        };
        let rong_hang = cot as f32 * rong + (cot - 1) as f32 * KHE;
        let mut vi_tri = Vec::with_capacity(self.kich_thuoc.len());
        let mut y = LE;
        for hang in self.kich_thuoc.chunks(cot) {
            let cao = hang.iter().map(|(w, h)| rong * h / w).fold(0.0, f32::max);
            for (k, (w, h)) in hang.iter().enumerate() {
                vi_tri.push(Rect::from_min_size(egui::pos2(k as f32 * (rong + KHE), y), egui::vec2(rong, rong * h / w)));
            }
            y += cao + KHE;
        }
        let tong_cao = y + LE - KHE;
        let so = self.kich_thuoc.len();
        let mut sa = egui::ScrollArea::both().id_salt(("bt_xem_pdf", self.the_he)).auto_shrink([false, false]);
        if let Some(i) = self.cuon_toi_trang.take().filter(|i| *i < vi_tri.len()) {
            // Trục giữa trang trùng trục giữa khung (dọc); ngang: giữa vùng nội dung
            let o = vi_tri[i];
            let rong_noi_dung = (rong_hang + 2.0 * LE).max(khung.width());
            sa = sa.scroll_offset(egui::vec2(((rong_noi_dung - khung.width()) / 2.0).max(0.0), (o.center().y - khung.height() / 2.0).max(0.0)));
        }
        let ra = sa.show(ui, |ui| {
            let (r, _) = ui.allocate_exact_size(egui::vec2((rong_hang + 2.0 * LE).max(khung.width()), tong_cao), Sense::hover());
            let goc = egui::vec2(r.left() + ((r.width() - rong_hang) / 2.0).max(LE), r.top());
            let mut can = Vec::new();
            for (i, o) in vi_tri.iter().enumerate() {
                let o = o.translate(goc);
                if !ui.is_rect_visible(o) {
                    continue;
                }
                let p = ui.painter();
                p.rect_filled(o.translate(egui::vec2(0.0, 1.0)), 0.0, Color32::from_black_alpha(20));
                p.rect_filled(o, 0.0, Color32::WHITE);
                // Bậc ảnh: bề rộng px làm tròn lên bội 256 → kéo khung nhẹ không render lại
                let bac = ((o.width() * ppp / 256.0).ceil() as u32 * 256).clamp(256, 4096);
                if let Some(tex) = self.anh.get(&(i, bac)).or_else(|| self.anh.iter().find(|((t, _), _)| *t == i).map(|(_, tex)| tex)) {
                    p.image(tex.id(), o, Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
                }
                if !self.anh.contains_key(&(i, bac)) && !self.cho.contains(&(i, bac)) {
                    can.push((i, bac));
                }
                p.rect_stroke(o, 0.0, Stroke::new(1.0, VIEN_NHAT), egui::StrokeKind::Outside);
                p.text(o.right_top() + egui::vec2(-8.0, 6.0), egui::Align2::RIGHT_TOP, format!("{}/{so}", i + 1), egui::FontId::proportional(chu_de::co(10.5)), CHU_PHU);
            }
            for (i, bac) in can {
                self.cho.insert((i, bac));
                let _ = self.gui.send(Tin::Ve(self.the_he, i, bac));
            }
        });
        // Trang đang ở giữa khung: giữ đúng trang khi đổi tỉ lệ
        let giua = ra.state.clamped_offset().y + ra.inner_rect.height() / 2.0;
        self.trang_giua = vi_tri.iter().position(|o| o.bottom() + KHE / 2.0 >= giua).unwrap_or(vi_tri.len().saturating_sub(1));
        if !self.cho.is_empty() {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(30));
        }
    }
}

/// Luồng render: giữ PDF đang mở; bỏ yêu cầu của file cũ (thế hệ nhỏ hơn).
fn luong_ve(nhan: Receiver<Tin>, gui: Sender<Ve>) {
    let mut dang: Option<(u64, mupdf::Document)> = None;
    while let Ok(tin) = nhan.recv() {
        match tin {
            Tin::Mo(t, p) => {
                // PDF trên kho: tải qua URL public về bộ đệm xem rồi mở như file trên máy
                let p = match la_url(&p) {
                    Some(url) => match tep_xem(url) {
                        Ok(f) => f,
                        Err(e) => {
                            let _ = gui.send(Ve::Loi(t, format!("Không tải được PDF từ kho: {e}")));
                            dang = None;
                            continue;
                        }
                    },
                    None => p,
                };
                match mupdf::Document::open(p.to_string_lossy().as_ref()) {
                Ok(doc) => {
                    let n = doc.page_count().unwrap_or(0).max(0) as usize;
                    let k = (0..n)
                        .map(|i| doc.load_page(i as i32).and_then(|pg| pg.bounds()).map(|b| ((b.x1 - b.x0).max(1.0), (b.y1 - b.y0).max(1.0))).unwrap_or((595.0, 842.0)))
                        .collect();
                    let _ = gui.send(Ve::KichThuoc(t, k));
                    dang = Some((t, doc));
                }
                Err(e) => {
                    let _ = gui.send(Ve::Loi(t, format!("Không mở được PDF: {e}")));
                    dang = None;
                }
            }
            }
            Tin::Ve(t, i, bac) => {
                let Some((td, doc)) = &dang else { continue };
                if *td != t {
                    continue;
                }
                let Ok(pg) = doc.load_page(i as i32) else { continue };
                let Ok(b) = pg.bounds() else { continue };
                let s = bac as f32 / (b.x1 - b.x0).max(1.0);
                let Ok(pix) = pg.to_pixmap(&mupdf::Matrix::new_scale(s, s), &mupdf::Colorspace::device_rgb(), false, false) else { continue };
                let (w, h, n) = (pix.width() as usize, pix.height() as usize, pix.n() as usize);
                let rgb: Vec<u8> = if n == 3 { pix.samples()[..w * h * 3].to_vec() } else { pix.samples().chunks_exact(n).flat_map(|c| [c[0], c[1], c[2]]).collect() };
                let _ = gui.send(Ve::Anh(t, i, bac, egui::ColorImage::from_rgb([w, h], &rgb)));
            }
        }
    }
}

use crate::chuc_nang::boc_tach::core::chay::la_url;

/// Số file đầu của nguồn trên kho được tải sẵn để xem ngay.
pub const SO_TAI_TRUOC: usize = 5;

/// File bộ đệm xem của 1 URL (thư mục tạm của máy, tên theo băm URL).
fn duong_dan_dem(url: &str) -> PathBuf {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    url.hash(&mut h);
    std::env::temp_dir().join("sohoa-sm-xem-pdf").join(format!("{:016x}.pdf", h.finish()))
}

/// PDF của `url` trên máy: có sẵn trong bộ đệm thì dùng luôn, chưa có thì tải (ghi file tạm rồi đổi tên — tải dở không
/// thành file hỏng).
pub fn tep_xem(url: &str) -> Result<PathBuf, String> {
    let f = duong_dan_dem(url);
    if std::fs::metadata(&f).is_ok_and(|m| m.len() > 0) {
        return Ok(f);
    }
    if let Some(d) = f.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(std::time::Duration::from_secs(120))).build().into();
    let mut tl = agent.get(url).call().map_err(|e| e.to_string())?;
    // Tên tạm riêng mỗi lần tải: tải sẵn và khung xem có thể cùng tải 1 file
    static DEM: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let tam = f.with_extension(format!("tai{}_{}", std::process::id(), DEM.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    let mut ra = std::fs::File::create(&tam).map_err(|e| e.to_string())?;
    std::io::copy(&mut tl.body_mut().with_config().limit(500 * 1024 * 1024).reader(), &mut ra).map_err(|e| {
        let _ = std::fs::remove_file(&tam);
        e.to_string()
    })?;
    drop(ra);
    std::fs::rename(&tam, &f).map_err(|e| e.to_string())?;
    Ok(f)
}

/// Tải sẵn (luồng nền, lần lượt) các PDF trên kho để mở xem không phải chờ.
pub fn tai_truoc(urls: Vec<String>) {
    if urls.is_empty() {
        return;
    }
    std::thread::spawn(move || {
        for u in urls {
            let _ = tep_xem(&u);
        }
    });
}
