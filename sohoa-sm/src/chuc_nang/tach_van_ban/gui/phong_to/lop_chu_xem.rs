//! Nút PDF/A trong hộp Xem lớn: bật thì bỏ công cụ Xóa ghim, hiện khung các dòng chữ của trang đang xem (lớp chữ có
//! sẵn của PDF, không có thì đọc ảnh bằng gói mô hình tiếng Việt) bằng nét mảnh xanh nhạt; bấm / kéo để chọn dòng,
//! Ctrl/Cmd+C hoặc chuột phải → Chép để chép chữ. Sang trang khác thì làm lại cho trang đó.
//!
//! Đọc chữ chạy ở 1 luồng nền (giữ mô hình đã nạp); chỉ trả kết quả cho yêu cầu mới nhất. Chưa có gói mô hình: dải
//! báo không chặn trên ảnh với Tải / Chọn file…, tiến độ, Huỷ, Thử lại — dùng chung lượt tải của cả app.

use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};

use eframe::egui::{self, Color32, Rect, RichText, Stroke, StrokeKind};

use crate::chung::phan_tich::goi_mo_hinh_chu::{self, GOI_PDF_2_LOP};
use crate::chung::phan_tich::lop_chu_trang::{dong_cua_trang, DongHien, KetQuaLop};
use crate::chung::tai_mo_hinh::TrangThaiMoHinh;
use crate::giao_dien::chu_de;

/// Trang: (hồ sơ, số trang 1-based, góc xoay hiển thị).
type Khoa = (usize, u32, u16);

const SO_NHO: usize = 64;
const MAU_KHUNG: Color32 = Color32::from_rgb(110, 175, 235);

struct YeuCau {
    khoa: Khoa,
    pdf: PathBuf,
}

type KetQua = (Khoa, Result<KetQuaLop, String>);

#[derive(Default)]
pub struct LopChuXem {
    pub bat: bool,
    gui: Option<Sender<YeuCau>>,
    nhan: Option<Receiver<KetQua>>,
    nho: HashMap<Khoa, KetQuaLop>,
    thu_tu_nho: Vec<Khoa>,
    /// Trang đang hiện + kết quả của nó (`None` = đang đọc).
    dang: Option<(Khoa, Option<Result<KetQuaLop, String>>)>,
    chon: BTreeSet<usize>,
    keo_tu: Option<egui::Pos2>,
}

/// Lệnh trả về cho hộp (chép xong → thông báo nổi).
pub enum LenhLop {
    DaChep(usize),
}

impl LopChuXem {
    pub fn tat(&mut self) {
        self.bat = false;
        self.chon.clear();
        self.keo_tu = None;
    }

    fn luong(&mut self, ctx: &egui::Context) -> &Sender<YeuCau> {
        if self.gui.is_none() {
            let (gui, nhan_yc) = channel::<YeuCau>();
            let (gui_kq, nhan) = channel::<KetQua>();
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                let mut mo_hinh = None;
                while let Ok(mut yc) = nhan_yc.recv() {
                    // Chỉ làm yêu cầu mới nhất (lật trang nhanh bỏ qua trang giữa)
                    while let Ok(moi) = nhan_yc.try_recv() {
                        yc = moi;
                    }
                    let (_, so, goc) = yc.khoa;
                    let kq = dong_cua_trang(&yc.pdf, so, goc, &mut mo_hinh);
                    if gui_kq.send((yc.khoa, kq)).is_err() {
                        break;
                    }
                    ctx.request_repaint();
                }
            });
            self.gui = Some(gui);
            self.nhan = Some(nhan);
        }
        self.gui.as_ref().expect("vừa tạo")
    }

    fn nhan_ket_qua(&mut self) {
        let Some(nhan) = &self.nhan else { return };
        while let Ok((khoa, kq)) = nhan.try_recv() {
            if let Ok(k @ (KetQuaLop::CoSan(_) | KetQuaLop::DocMoi(_))) = &kq {
                if self.nho.insert(khoa, k.clone()).is_none() {
                    self.thu_tu_nho.push(khoa);
                    if self.thu_tu_nho.len() > SO_NHO {
                        let cu = self.thu_tu_nho.remove(0);
                        self.nho.remove(&cu);
                    }
                }
            }
            if let Some((k, r)) = &mut self.dang {
                if *k == khoa {
                    *r = Some(kq);
                }
            }
        }
    }

    /// Đặt trang đang xem; trang khác trang trước thì bỏ chọn và xin đọc (có sẵn trong bộ nhớ thì dùng ngay).
    fn dat_trang(&mut self, ctx: &egui::Context, khoa: Khoa, pdf: Option<PathBuf>) {
        self.chon.clear();
        self.keo_tu = None;
        if let Some(k) = self.nho.get(&khoa) {
            self.dang = Some((khoa, Some(Ok(k.clone()))));
            return;
        }
        let Some(pdf) = pdf else {
            self.dang = Some((khoa, Some(Err("không tìm thấy file PDF của trang".into()))));
            return;
        };
        self.dang = Some((khoa, None));
        let _ = self.luong(ctx).send(YeuCau { khoa, pdf });
    }

    /// Vẽ lớp chữ lên khung ảnh `anh` của trang `khoa` (`pdf` = file của trang) và xử lý chọn / chép.
    pub fn ve(&mut self, ui: &mut egui::Ui, anh: Rect, khoa: Khoa, pdf: impl FnOnce() -> Option<PathBuf>) -> Option<LenhLop> {
        let ctx = ui.ctx().clone();
        self.nhan_ket_qua();
        let doi = self.dang.as_ref().is_none_or(|(k, _)| *k != khoa);
        if doi {
            self.dat_trang(&ctx, khoa, pdf());
        }
        let mut lenh = None;
        let ket_qua = self.dang.as_ref().and_then(|(_, r)| r.clone());
        match ket_qua {
            None => nhan_goc(ui, anh, "Đang đọc chữ…"),
            Some(Err(e)) => nhan_goc(ui, anh, &format!("Không đọc được chữ: {e}")),
            Some(Ok(KetQuaLop::CanTaiGoi)) => {
                if self.dai_tai_goi(ui, anh) {
                    // Gói vừa sẵn sàng: khung sau đọc lại trang này
                    self.dang = None;
                    ctx.request_repaint();
                }
            }
            Some(Ok(KetQuaLop::CoSan(d) | KetQuaLop::DocMoi(d))) => {
                if d.is_empty() {
                    nhan_goc(ui, anh, "Trang không có dòng chữ");
                }
                lenh = self.ve_dong(ui, anh, &d);
            }
        }
        lenh
    }

    fn ve_dong(&mut self, ui: &mut egui::Ui, anh: Rect, dong: &[DongHien]) -> Option<LenhLop> {
        let hop: Vec<Rect> = dong
            .iter()
            .map(|d| Rect::from_min_max(egui::pos2(anh.left() + d.hop[0] * anh.width(), anh.top() + d.hop[1] * anh.height()), egui::pos2(anh.left() + d.hop[2] * anh.width(), anh.top() + d.hop[3] * anh.height())))
            .collect();
        let r = ui.interact(anh, egui::Id::new("phong_to_lop_chu_xem"), egui::Sense::click_and_drag());
        let tai = |p: egui::Pos2| hop.iter().position(|h| h.expand(2.0).contains(p));
        if r.hovered() && r.hover_pos().and_then(tai).is_some() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Text);
        }
        let shift = ui.input(|i| i.modifiers.shift || i.modifiers.command);
        if r.drag_started() {
            self.keo_tu = r.interact_pointer_pos();
        }
        if let (Some(a), Some(b)) = (self.keo_tu, r.interact_pointer_pos()) {
            if r.dragged() {
                let vung = Rect::from_two_pos(a, b);
                if !shift {
                    self.chon.clear();
                }
                self.chon.extend(hop.iter().enumerate().filter(|(_, h)| h.intersects(vung)).map(|(i, _)| i));
                ui.painter().rect_stroke(vung, 0.0, Stroke::new(1.0, MAU_KHUNG), StrokeKind::Inside);
            }
        }
        if r.drag_stopped() {
            self.keo_tu = None;
        }
        if r.clicked() {
            match r.interact_pointer_pos().and_then(tai) {
                Some(i) if shift => {
                    if !self.chon.remove(&i) {
                        self.chon.insert(i);
                    }
                }
                Some(i) => {
                    self.chon.clear();
                    self.chon.insert(i);
                }
                None => self.chon.clear(),
            }
        }
        // Cmd/Ctrl+A chọn hết dòng của trang
        if ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::A)) {
            self.chon = (0..hop.len()).collect();
        }
        let p = ui.painter();
        for (i, h) in hop.iter().enumerate() {
            if self.chon.contains(&i) {
                p.rect_filled(*h, 1.0, Color32::from_rgba_unmultiplied(110, 175, 235, 70));
            }
            p.rect_stroke(*h, 1.0, Stroke::new(1.0, MAU_KHUNG), StrokeKind::Outside);
        }
        let chep = |chon: &BTreeSet<usize>| chon.iter().filter_map(|&i| dong.get(i)).map(|d| d.chu.as_str()).collect::<Vec<_>>().join("\n");
        let mut lenh = None;
        let ctrl_c = ui.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Copy)));
        if ctrl_c && !self.chon.is_empty() {
            ui.ctx().copy_text(chep(&self.chon));
            lenh = Some(LenhLop::DaChep(self.chon.len()));
        }
        r.context_menu(|ui| {
            if ui.add_enabled(!self.chon.is_empty(), egui::Button::new("Chép dòng đã chọn")).clicked() {
                ui.ctx().copy_text(chep(&self.chon));
                lenh = Some(LenhLop::DaChep(self.chon.len()));
                ui.close();
            }
            if ui.button("Chép cả trang").clicked() {
                let tat_ca: BTreeSet<usize> = (0..dong.len()).collect();
                ui.ctx().copy_text(chep(&tat_ca));
                lenh = Some(LenhLop::DaChep(dong.len()));
                ui.close();
            }
        });
        lenh
    }

    /// Dải báo chưa có gói mô hình (không chặn). Trả `true` khi gói vừa sẵn sàng.
    fn dai_tai_goi(&mut self, ui: &mut egui::Ui, anh: Rect) -> bool {
        let tt = goi_mo_hinh_chu::trang_thai_goi(GOI_PDF_2_LOP);
        if matches!(tt, TrangThaiMoHinh::SanSang) {
            return true;
        }
        if matches!(tt, TrangThaiMoHinh::DangTai { .. } | TrangThaiMoHinh::KiemTra) {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(200));
        }
        let rong = (anh.width() - 24.0).clamp(200.0, 520.0);
        let o = Rect::from_min_size(egui::pos2(anh.center().x - rong / 2.0, anh.top() + 12.0), egui::vec2(rong, chu_de::khung(64.0)));
        let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(o));
        egui::Frame::new().fill(Color32::from_rgb(0xFF, 0xF8, 0xE1)).stroke(Stroke::new(1.0, Color32::from_rgb(0xE0, 0xB0, 0x40))).corner_radius(6.0).inner_margin(8.0).show(&mut ui, |ui| {
            ui.set_width(rong - 16.0);
            ui.label(RichText::new("Trang chưa có lớp chữ. Cần gói đọc chữ tiếng Việt (~8 MB) để quét dòng.").size(chu_de::co(12.5)));
            ui.horizontal(|ui| match &tt {
                TrangThaiMoHinh::DangTai { da, tong } => {
                    let ti = if *tong > 0 { *da as f32 / *tong as f32 } else { 0.0 };
                    ui.add(egui::ProgressBar::new(ti).desired_width(rong - 110.0).text(format!("{:.1} / {:.1} MB", *da as f64 / 1e6, *tong as f64 / 1e6)));
                    if ui.button("Huỷ").clicked() {
                        goi_mo_hinh_chu::huy_tai();
                    }
                }
                TrangThaiMoHinh::KiemTra => {
                    ui.spinner();
                    ui.label("Đang kiểm tra gói…");
                }
                k => {
                    if let TrangThaiMoHinh::Loi(e) = k {
                        ui.label(RichText::new(e).color(Color32::from_rgb(0xB0, 0x30, 0x20)).size(chu_de::co(12.0)));
                    }
                    let chu_tai = if matches!(k, TrangThaiMoHinh::Loi(_)) { "Thử lại" } else { "Tải" };
                    if ui.button(chu_tai).clicked() {
                        goi_mo_hinh_chu::bat_dau_tai(GOI_PDF_2_LOP);
                    }
                    if ui.button("Chọn file…").on_hover_text("Nhập gói .zip đã tải sẵn").clicked() {
                        if let Some(p) = rfd::FileDialog::new().set_title("Chọn gói đọc chữ (.zip)").add_filter("Gói mô hình", &["zip"]).pick_file() {
                            goi_mo_hinh_chu::bat_dau_nhap(GOI_PDF_2_LOP, p);
                        }
                    }
                }
            });
        });
        false
    }
}

/// Nhãn nhỏ ở góc trên-trái ảnh (đang đọc / lỗi / trang trống).
fn nhan_goc(ui: &egui::Ui, anh: Rect, chu: &str) {
    let p = ui.painter();
    let font = egui::FontId::proportional(chu_de::co(12.0));
    let g = p.layout_no_wrap(chu.to_string(), font, Color32::WHITE);
    let o = Rect::from_min_size(anh.left_top() + egui::vec2(8.0, 8.0), g.size() + egui::vec2(12.0, 6.0));
    p.rect_filled(o, 4.0, Color32::from_rgba_unmultiplied(40, 90, 150, 200));
    p.galley(o.min + egui::vec2(6.0, 3.0), g, Color32::WHITE);
}
