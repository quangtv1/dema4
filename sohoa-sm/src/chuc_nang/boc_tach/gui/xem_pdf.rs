//! Khung xem PDF của màn Bóc tách: các trang xếp dọc, rộng theo khung × thu phóng; trang render ở luồng nền
//! (1 luồng, giữ PDF đang mở), chỉ trang đang thấy mới render, ảnh theo bậc bề rộng để không render lại khi kéo nhẹ.
//! Tô vùng giá trị của 1 ô (bấm ô ở bảng Kết quả bóc): viền theo màu bậc tin cậy, làm mờ nhẹ phần còn lại của trang,
//! cuộn cho vùng nằm giữa khung; bấm ra ngoài vùng hoặc Esc thì bỏ tô.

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
/// Phần trang ngoài vùng tô: phủ mờ nhẹ.
/// Nền vùng giá trị đang tô (vàng trong, không viền).
const NEN_VUNG: Color32 = Color32::from_rgba_unmultiplied_const(255, 226, 92, 110);
/// Phủ tối phần trang ngoài vùng đang tô, để vùng giá trị nổi lên.
const PHU_TOI: Color32 = Color32::from_black_alpha(50);
/// Nền nhãn tên trường dưới vùng tô (xám, góc vuông) và chữ phụ trên nền đó.
const NEN_NHAN: Color32 = Color32::from_rgb(0x5F, 0x63, 0x68);
const CHU_NHAN_PHU: Color32 = Color32::from_rgb(0xDD, 0xDD, 0xDD);
/// Lời báo khi ô không có vùng.
pub const GOI_Y_KHONG_VUNG: &str = "Không xác định được vùng (OCR không thấy giá trị / chỉ đối chiếu trang 1)";

/// Kiểu nét viền vùng tô.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NetVung {
    /// Khớp OCR: nét liền.
    Lien,
    /// OCR khớp gần đúng: nét đứt.
    Dut,
    /// Mô hình tự ước lượng: nét chấm.
    Cham,
}

/// Vùng đang tô trên 1 trang.
#[derive(Debug, Clone, PartialEq)]
pub struct ToVung {
    /// Trang (từ 0).
    pub trang: usize,
    /// Khung từng dòng [trái, trên, phải, dưới], 0–1 theo trang như hiển thị.
    pub khung: Vec<[f32; 4]>,
    pub mau: Color32,
    pub net: NetVung,
    /// Nhãn nhỏ cạnh vùng (trống = không).
    pub nhan: String,
    /// Tên trường, hiện ngay dưới vùng tô.
    pub tieu_de: String,
}

/// Khung 0–1 trên trang → Rect màn hình, theo Rect của trang đang vẽ (đã gồm thu phóng / vị trí cuộn).
pub fn khung_sang_rect(trang: Rect, k: [f32; 4]) -> Rect {
    let x = |t: f32| trang.left() + t.clamp(0.0, 1.0) * trang.width();
    let y = |t: f32| trang.top() + t.clamp(0.0, 1.0) * trang.height();
    Rect::from_min_max(egui::pos2(x(k[0].min(k[2])), y(k[1].min(k[3]))), egui::pos2(x(k[0].max(k[2])), y(k[1].max(k[3]))))
}

/// Khung bao mọi dòng của vùng.
fn bao(khung: &[[f32; 4]]) -> Option<[f32; 4]> {
    khung.iter().copied().reduce(|a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])])
}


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
    /// Trang dùng để tính "vừa chiều cao": chỉ đổi khi bấm Vừa chiều cao / tô vùng, không theo vị trí cuộn (tránh vòng
    /// lặp đổi cỡ ↔ đổi trang giữa khi các trang khác khổ, làm màn hình nháy).
    trang_vua: usize,
    /// Lần vẽ tới: cuộn để trang này nằm giữa khung.
    cuon_toi_trang: Option<usize>,
    /// PDF trên kho (URL public) đang tải về bộ đệm xem.
    dang_tai: bool,
    /// Vùng đang tô; lần vẽ tới cuộn tới vùng khi `cuon_toi_vung`.
    to: Option<ToVung>,
    cuon_toi_vung: bool,
    /// Lời báo ở đầu khung (ô không có vùng).
    goi_y: Option<String>,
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
        Self { pdf: None, kich_thuoc: vec![], anh: HashMap::new(), cho: HashSet::new(), loi: None, the_he: 0, gui, nhan, nac: 3, hai_trang: false, vua_cao: false, ty_le_vua: 100, trang_giua: 0, trang_vua: 0, cuon_toi_trang: None, dang_tai: false, to: None, cuon_toi_vung: false, goi_y: None }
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
        self.trang_vua = self.trang_giua;
        self.cuon_toi_trang = Some(self.trang_giua);
    }

    pub fn dang_vua_cao(&self) -> bool {
        self.vua_cao
    }

    /// Tô vùng `v` (cuộn cho vùng nằm giữa khung); `None` = bỏ tô, hiện lời báo `goi_y` (nếu có).
    pub fn to(&mut self, v: Option<ToVung>, goi_y: Option<String>) {
        // Chọn lại đúng vùng đang tô: giữ nguyên, không cuộn lại
        if v.is_some() && v == self.to {
            self.goi_y = goi_y;
            return;
        }
        if let Some(t) = &v {
            self.trang_vua = t.trang;
        }
        self.cuon_toi_vung = v.is_some();
        self.to = v;
        self.goi_y = goi_y;
    }

    pub fn bo_to(&mut self) {
        self.to(None, None);
    }

    /// Mở file khác (cùng file → không làm gì).
    pub fn mo(&mut self, pdf: Option<&Path>) {
        if self.pdf.as_deref() == pdf {
            return;
        }
        self.bo_to();
        self.the_he += 1;
        self.pdf = pdf.map(Path::to_path_buf);
        self.kich_thuoc.clear();
        self.anh.clear();
        self.cho.clear();
        self.loi = None;
        self.trang_giua = 0;
        self.trang_vua = 0;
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
        // Esc bỏ tô (không lấy phím khi đang gõ chữ)
        if (self.to.is_some() || self.goi_y.is_some()) && !ui.ctx().egui_wants_keyboard_input() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.bo_to();
        }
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
            let dau_hang = self.trang_vua.min(self.kich_thuoc.len() - 1) / cot * cot;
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
        let rong_noi_dung = (rong_hang + 2.0 * LE).max(khung.width());
        if let Some(v) = self.to.as_ref().filter(|v| self.cuon_toi_vung && v.trang < vi_tri.len()) {
            // Tâm vùng tô nằm giữa khung (toạ độ trong vùng cuộn: trang lệch ngang như lúc vẽ)
            self.cuon_toi_vung = false;
            self.cuon_toi_trang = None;
            if let Some(b) = bao(&v.khung) {
                let le_trai = ((rong_noi_dung - rong_hang) / 2.0).max(LE);
                let r = khung_sang_rect(vi_tri[v.trang].translate(egui::vec2(le_trai, 0.0)), b);
                let toi_da = egui::vec2((rong_noi_dung - khung.width()).max(0.0), (tong_cao - khung.height()).max(0.0));
                sa = sa.scroll_offset(egui::vec2((r.center().x - khung.width() / 2.0).clamp(0.0, toi_da.x), (r.center().y - khung.height() / 2.0).clamp(0.0, toi_da.y)));
            }
        }
        if let Some(i) = self.cuon_toi_trang.take().filter(|i| *i < vi_tri.len()) {
            // Trục giữa trang trùng trục giữa khung (dọc); ngang: giữa vùng nội dung
            let o = vi_tri[i];
            sa = sa.scroll_offset(egui::vec2(((rong_noi_dung - khung.width()) / 2.0).max(0.0), (o.center().y - khung.height() / 2.0).max(0.0)));
        }
        let mut bam_ngoai = false;
        let ra = sa.show(ui, |ui| {
            let (r, ph) = ui.allocate_exact_size(egui::vec2(rong_noi_dung, tong_cao), if self.to.is_some() { Sense::click() } else { Sense::hover() });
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
                if let Some(v) = self.to.as_ref().filter(|v| v.trang == i) {
                    // 1 vùng bao mọi dòng / mảnh khớp, tô nền vàng (không viền); tên trường ngay dưới
                    let dong: Vec<Rect> = bao(&v.khung).map(|k| khung_sang_rect(o, k).expand(6.0)).into_iter().collect();
                    if let Some(&b) = dong.first() {
                        // Làm tối cả trang trừ vùng: 4 dải quanh vùng
                        let o2 = o.intersect(ui.clip_rect());
                        let b2 = b.intersect(o);
                        for d in [
                            Rect::from_min_max(o2.min, egui::pos2(o2.right(), b2.top())),
                            Rect::from_min_max(egui::pos2(o2.left(), b2.bottom()), o2.max),
                            Rect::from_min_max(egui::pos2(o2.left(), b2.top()), egui::pos2(b2.left(), b2.bottom())),
                            Rect::from_min_max(egui::pos2(b2.right(), b2.top()), egui::pos2(o2.right(), b2.bottom())),
                        ] {
                            if d.is_positive() {
                                p.rect_filled(d, 0.0, PHU_TOI);
                            }
                        }
                        // Vùng giá trị: nền trắng sáng rồi phủ vàng nhạt (không viền)
                        p.rect_filled(b, 2.0, Color32::from_white_alpha(60));
                        p.rect_filled(b, 2.0, NEN_VUNG);
                        // Nhãn tên trường: chữ nhỏ trắng trên nền xám, góc vuông
                        let f = egui::FontId::proportional(chu_de::co(10.0));
                        let g = p.layout_no_wrap(v.tieu_de.clone(), f, Color32::WHITE);
                        let g2 = (!v.nhan.is_empty()).then(|| p.layout_no_wrap(v.nhan.clone(), egui::FontId::proportional(chu_de::co(9.5)), CHU_NHAN_PHU));
                        let rong_nhan = g.size().x.max(g2.as_ref().map_or(0.0, |g| g.size().x)) + 12.0;
                        let cao_nhan = g.size().y + g2.as_ref().map_or(0.0, |g| g.size().y + 1.0) + 6.0;
                        let duoi = b.bottom() + 6.0 + cao_nhan <= o.bottom();
                        let y0 = if duoi { b.bottom() + 6.0 } else { b.top() - 6.0 - cao_nhan };
                        let x0 = b.center().x - rong_nhan / 2.0;
                        let x0 = x0.clamp(o.left() + 2.0, (o.right() - rong_nhan - 2.0).max(o.left() + 2.0));
                        let the = Rect::from_min_size(egui::pos2(x0, y0), egui::vec2(rong_nhan, cao_nhan));
                        p.rect_filled(the, 0.0, NEN_NHAN);
                        let mut y = the.top() + 3.0;
                        p.galley(egui::pos2(the.center().x - g.size().x / 2.0, y), g.clone(), Color32::WHITE);
                        y += g.size().y + 1.0;
                        if let Some(g2) = g2 {
                            p.galley(egui::pos2(the.center().x - g2.size().x / 2.0, y), g2, CHU_NHAN_PHU);
                        }
                    }
                    // Bấm ra ngoài vùng tô → bỏ tô
                    if ph.clicked() && ph.interact_pointer_pos().is_some_and(|t| !dong.iter().any(|d| d.contains(t))) {
                        bam_ngoai = true;
                    }
                }
            }
            if ph.clicked() && self.to.as_ref().is_some_and(|v| !ui.is_rect_visible(vi_tri.get(v.trang).map_or(Rect::NOTHING, |o| o.translate(goc)))) {
                bam_ngoai = true;
            }
            for (i, bac) in can {
                self.cho.insert((i, bac));
                let _ = self.gui.send(Tin::Ve(self.the_he, i, bac));
            }
        });
        if bam_ngoai {
            self.bo_to();
        }
        if let Some(g) = &self.goi_y {
            let f = egui::FontId::proportional(chu_de::co(11.5));
            let gl = ui.painter().layout(g.clone(), f, Color32::WHITE, (khung.width() - 40.0).max(80.0));
            let nen = Rect::from_center_size(egui::pos2(khung.center().x, khung.top() + 12.0 + gl.size().y / 2.0 + 4.0), gl.size() + egui::vec2(16.0, 8.0));
            ui.painter().rect_filled(nen, 4.0, Color32::from_black_alpha(170));
            ui.painter().galley(nen.min + egui::vec2(8.0, 4.0), gl, Color32::WHITE);
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn khung_sang_rect_theo_thu_phong_va_vi_tri_trang() {
        let k = [0.1, 0.2, 0.5, 0.25];
        // 100%: trang 400 × 600 tại (10, 20)
        let r = khung_sang_rect(Rect::from_min_size(egui::pos2(10.0, 20.0), egui::vec2(400.0, 600.0)), k);
        assert!((r.min - egui::pos2(50.0, 140.0)).length() < 1e-3 && (r.max - egui::pos2(210.0, 170.0)).length() < 1e-3, "{r:?}");
        // 200%: cùng khung → gấp đôi, theo góc trang mới
        let r2 = khung_sang_rect(Rect::from_min_size(egui::pos2(-100.0, 5.0), egui::vec2(800.0, 1200.0)), k);
        assert!((r2.min - egui::pos2(-20.0, 245.0)).length() < 1e-3 && (r2.max - egui::pos2(300.0, 305.0)).length() < 1e-3, "{r2:?}");
        // Ngoài 0–1 bị kẹp trong trang; khung đảo chiều vẫn ra Rect đúng
        let t = Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(100.0, 100.0));
        let gan = |a: Rect, b: Rect| (a.min - b.min).length() < 1e-3 && (a.max - b.max).length() < 1e-3;
        assert!(gan(khung_sang_rect(t, [-0.5, 0.9, 1.5, 1.2]), Rect::from_min_max(egui::pos2(0.0, 90.0), egui::pos2(100.0, 100.0))));
        assert!(gan(khung_sang_rect(t, [0.6, 0.6, 0.2, 0.2]), Rect::from_min_max(egui::pos2(20.0, 20.0), egui::pos2(60.0, 60.0))));
    }

    #[test]
    fn trang_xoay_quy_doi_roi_ra_rect_dung_cho() {
        use crate::chuc_nang::boc_tach::core::doi_chieu_ocr::QuyDoi;
        // Trang hiển thị ngang (PDF /Rotate 90): Document AI trả toạ độ ảnh đứng 100 × 200 kèm phép xoay x' = y,
        // y' = 200 − x. Chữ ở góc trên trái ảnh đứng → mép phải, phía trên của trang ngang trên màn hình
        let m = [[0.0, 1.0, 0.0], [-1.0, 0.0, 200.0], [0.0, 0.0, 1.0]];
        let q = QuyDoi::moi(100.0, 200.0, &[m]);
        let k = q.khung(&[(0.1, 0.1), (0.5, 0.1), (0.5, 0.15), (0.1, 0.15)]).unwrap();
        let trang = Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(400.0, 200.0));
        let r = khung_sang_rect(trang, k);
        assert!((r.left() - 340.0).abs() < 0.5 && (r.right() - 360.0).abs() < 0.5 && (r.top() - 20.0).abs() < 0.5 && (r.bottom() - 100.0).abs() < 0.5, "{r:?}");
    }

    #[test]
    fn bao_cac_dong() {
        assert_eq!(bao(&[[0.1, 0.2, 0.3, 0.25], [0.05, 0.26, 0.2, 0.3]]), Some([0.05, 0.2, 0.3, 0.3]));
        assert_eq!(bao(&[]), None);
    }
}
