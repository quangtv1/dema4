//! Nút PDF/A trong hộp Xem lớn: bật thì bỏ công cụ Xóa ghim, hiện khung các dòng chữ của trang đang xem (lớp chữ có
//! sẵn của PDF, không có thì đọc ảnh bằng gói mô hình tiếng Việt); bấm / kéo để chọn dòng, Ctrl/Cmd+C hoặc chuột phải →
//! Chép để chép chữ.
//!
//! Nút giữ trạng thái cho mọi trang, mọi file (lưu ở cấu hình), chỉ tắt khi bấm lại. Đang bật thì mỗi file được xem
//! quét nền **cả file** (trang đang xem trước); kết quả giữ trong bộ nhớ theo (file, trang, góc xoay) nên quay lại là
//! hiện ngay. Chưa có gói mô hình: dải báo không chặn trên ảnh với Tải / Chọn file…, tiến độ, Huỷ, Thử lại — dùng chung
//! lượt tải của cả app.

use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Condvar, Mutex};

use eframe::egui::{self, Color32, Rect, RichText, Stroke, StrokeKind};

use crate::chung::phan_tich::lop_chu_trang::{dong_cua_trang, DongHien, KetQuaLop};
use crate::giao_dien::chu_de;

/// Trang: (file PDF, số trang 1-based, góc xoay hiển thị).
pub type Khoa = (PathBuf, u32, u16);

/// Số luồng quét nền (mỗi luồng giữ 1 mô hình; chừa lõi cho giao diện).
const SO_LUONG: usize = 2;
/// Khung dòng: xanh nhạt = lớp chữ sẵn có của PDF; cam = chữ do mô hình của app đọc (quét ngay lúc xem, hoặc lớp chữ
/// app đã ghi khi Tách PDF 2 lớp).
const MAU_KHUNG: Color32 = Color32::from_rgb(110, 175, 235);
const MAU_KHUNG_APP: Color32 = Color32::from_rgb(240, 140, 40);

type HangDoi = Arc<(Mutex<VecDeque<Khoa>>, Condvar)>;
type KetQua = (Khoa, Result<KetQuaLop, String>);

#[derive(Default)]
pub struct LopChuXem {
    pub bat: bool,
    hang: Option<HangDoi>,
    nhan: Option<Receiver<KetQua>>,
    nho: HashMap<Khoa, Result<KetQuaLop, String>>,
    /// Đã xếp hàng, chưa có kết quả.
    cho: HashSet<Khoa>,
    /// Các trang của file đang quét (tiến độ, xếp lại sau khi tải gói).
    quet: Vec<Khoa>,
    chon: BTreeSet<usize>,
    keo_tu: Option<egui::Pos2>,
    /// Trang đang vẽ (đổi trang thì bỏ chọn dòng).
    dang: Option<Khoa>,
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

    /// Quét nền cả file `ca_file` của trang đang xem `hien` (trang đang xem trước; bỏ trang đã có kết quả).
    fn quet_file(&mut self, ctx: &egui::Context, hien: Khoa, ca_file: Vec<Khoa>) {
        self.quet = ca_file;
        let mut ds = vec![hien];
        ds.extend(self.quet.iter().cloned());
        self.xep(ctx, ds, true);
    }

    /// Xếp `ds` vào hàng quét (bỏ trang đã có / đang chờ); `thay` = bỏ việc cũ chưa làm (đổi file).
    fn xep(&mut self, ctx: &egui::Context, ds: Vec<Khoa>, thay: bool) {
        let hang = self.hang_doi(ctx).clone();
        let mut q = hang.0.lock().unwrap_or_else(|e| e.into_inner());
        if thay {
            for k in q.drain(..) {
                self.cho.remove(&k);
            }
        }
        for k in ds {
            if !self.nho.contains_key(&k) && self.cho.insert(k.clone()) {
                q.push_back(k);
            }
        }
        hang.1.notify_all();
    }

    /// Đưa trang `k` lên đầu hàng đợi quét (chưa có trong hàng thì thêm).
    fn uu_tien(&mut self, ctx: &egui::Context, k: &Khoa) {
        let hang = self.hang_doi(ctx).clone();
        let mut q = hang.0.lock().unwrap_or_else(|e| e.into_inner());
        if q.front() == Some(k) {
            return;
        }
        if let Some(i) = q.iter().position(|x| x == k) {
            q.remove(i);
        } else if !self.cho.insert(k.clone()) {
            return; // đang đọc dở ở luồng quét
        }
        q.push_front(k.clone());
        hang.1.notify_all();
    }

    fn hang_doi(&mut self, ctx: &egui::Context) -> &HangDoi {
        if self.hang.is_none() {
            let hang: HangDoi = Arc::new((Mutex::new(VecDeque::new()), Condvar::new()));
            let (gui, nhan) = channel::<KetQua>();
            for i in 0..SO_LUONG {
                let (hang, gui, ctx) = (hang.clone(), gui.clone(), ctx.clone());
                let _ = std::thread::Builder::new().name(format!("pdfa-{i}")).spawn(move || {
                    let mut mo_hinh = None;
                    loop {
                        let khoa = {
                            let mut q = hang.0.lock().unwrap_or_else(|e| e.into_inner());
                            loop {
                                if let Some(k) = q.pop_front() {
                                    break k;
                                }
                                q = hang.1.wait(q).unwrap_or_else(|e| e.into_inner());
                            }
                        };
                        // Trang làm mô hình / MuPDF panic: báo lỗi trang đó, luồng đọc vẫn sống (bỏ mô hình có thể hỏng)
                        let kq = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| dong_cua_trang(&khoa.0, khoa.1, khoa.2, &mut mo_hinh))).unwrap_or_else(|_| {
                            mo_hinh = None;
                            Err("lỗi bất thường khi đọc trang này".into())
                        });
                        // Chưa có gói: trang khác cũng vậy → bỏ phần còn lại, tải xong xếp lại
                        if matches!(kq, Ok(KetQuaLop::CanTaiGoi)) {
                            let bo: Vec<Khoa> = hang.0.lock().unwrap_or_else(|e| e.into_inner()).drain(..).collect();
                            for k in bo {
                                let _ = gui.send((k, Ok(KetQuaLop::CanTaiGoi)));
                            }
                        }
                        if gui.send((khoa, kq)).is_err() {
                            break;
                        }
                        ctx.request_repaint();
                    }
                });
            }
            self.hang = Some(hang);
            self.nhan = Some(nhan);
        }
        self.hang.as_ref().expect("vừa tạo")
    }

    /// Nhận kết quả quét nền (gọi mỗi khung, kể cả khi nút đang tắt).
    pub fn nhan_ket_qua(&mut self) {
        let Some(nhan) = &self.nhan else { return };
        while let Ok((khoa, kq)) = nhan.try_recv() {
            self.cho.remove(&khoa);
            // Chưa có gói: không giữ (tải xong quét lại)
            if !matches!(kq, Ok(KetQuaLop::CanTaiGoi)) || self.dang.as_ref() == Some(&khoa) {
                self.nho.insert(khoa, kq);
            }
        }
    }

    /// Vẽ lớp chữ lên khung ảnh `anh` của trang `khoa` và xử lý chọn / chép. Trang thuộc file chưa quét → quét nền cả
    /// file (`ca_file` = mọi trang của file đó, chỉ gọi khi đổi file).
    pub fn ve(&mut self, ui: &mut egui::Ui, anh: Rect, khoa: Khoa, ca_file: impl FnOnce() -> Vec<Khoa>) -> Option<LenhLop> {
        let ctx = ui.ctx().clone();
        self.nhan_ket_qua();
        if self.dang.as_ref() != Some(&khoa) {
            self.chon.clear();
            self.keo_tu = None;
            self.dang = Some(khoa.clone());
            if self.quet.first().is_none_or(|k| k.0 != khoa.0) {
                self.quet_file(&ctx, khoa.clone(), ca_file());
            }
        }
        let mut lenh = None;
        match self.nho.get(&khoa).cloned() {
            None => {
                // Trang đang xem chưa có kết quả → lên đầu hàng đợi (kể cả góc xoay vừa đổi)
                self.uu_tien(&ctx, &khoa);
                nhan_goc(ui, anh, &format!("Đang đọc chữ…{}", self.chu_tien_do()));
            }
            Some(Err(e)) => nhan_goc(ui, anh, &format!("Không đọc được chữ: {e}")),
            Some(Ok(KetQuaLop::CanTaiGoi)) => {
                if self.dai_tai_goi(ui, anh) {
                    // Gói vừa sẵn sàng: quét lại trang này rồi cả file
                    self.nho.retain(|_, v| !matches!(v, Ok(KetQuaLop::CanTaiGoi)));
                    let mut ds = vec![khoa.clone()];
                    ds.extend(self.quet.iter().cloned());
                    self.xep(&ctx, ds, true);
                    ctx.request_repaint();
                }
            }
            Some(Ok(KetQuaLop::CoSan { dong, cua_app })) => {
                lenh = self.ve_dong(ui, anh, &dong, if cua_app { MAU_KHUNG_APP } else { MAU_KHUNG });
                self.nhan_tien_do(ui, anh);
            }
            Some(Ok(KetQuaLop::DocMoi(d))) => {
                if d.is_empty() {
                    nhan_goc(ui, anh, &format!("Trang không có dòng chữ{}", self.chu_tien_do()));
                } else {
                    self.nhan_tien_do(ui, anh);
                }
                lenh = self.ve_dong(ui, anh, &d, MAU_KHUNG_APP);
            }
        }
        lenh
    }

    /// `· quét file x/y trang` khi file còn trang chưa quét xong; xong hết → rỗng.
    fn chu_tien_do(&self) -> String {
        let xong = self.quet.iter().filter(|k| self.nho.contains_key(*k)).count();
        if self.quet.is_empty() || xong == self.quet.len() { String::new() } else { format!(" · quét file {xong}/{} trang", self.quet.len()) }
    }

    fn nhan_tien_do(&self, ui: &egui::Ui, anh: Rect) {
        let c = self.chu_tien_do();
        if !c.is_empty() {
            nhan_goc(ui, anh, c.trim_start_matches(" · "));
        }
    }

    fn ve_dong(&mut self, ui: &mut egui::Ui, anh: Rect, dong: &[DongHien], mau: Color32) -> Option<LenhLop> {
        let hop: Vec<Rect> = dong
            .iter()
            .map(|d| Rect::from_min_max(egui::pos2(anh.left() + d.hop[0] * anh.width(), anh.top() + d.hop[1] * anh.height()), egui::pos2(anh.left() + d.hop[2] * anh.width(), anh.top() + d.hop[3] * anh.height())))
            .collect();
        let r = ui.interact(anh, egui::Id::unique("phong_to_lop_chu_xem"), egui::Sense::click_and_drag());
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
                ui.painter().rect_stroke(vung, 0.0, Stroke::new(1.0, mau), StrokeKind::Inside);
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
                p.rect_filled(*h, 1.0, Color32::from_rgba_unmultiplied(mau.r(), mau.g(), mau.b(), 70));
            }
            p.rect_stroke(*h, 1.0, Stroke::new(1.0, mau), StrokeKind::Outside);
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
        let rong = (anh.width() - 24.0).clamp(200.0, 520.0);
        let o = Rect::from_min_size(egui::pos2(anh.center().x - rong / 2.0, anh.top() + 12.0), egui::vec2(rong, chu_de::khung(64.0)));
        let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(o));
        egui::Frame::new()
            .fill(Color32::from_rgb(0xFF, 0xF8, 0xE1))
            .stroke(Stroke::new(1.0, Color32::from_rgb(0xE0, 0xB0, 0x40)))
            .corner_radius(6.0)
            .inner_margin(8.0)
            .show(&mut ui, |ui| {
                ui.set_width(rong - 16.0);
                ui.label(RichText::new("Trang chưa có lớp chữ. Cần gói đọc chữ tiếng Việt (~8 MB) để quét dòng.").size(chu_de::co(12.5)));
                crate::giao_dien::goi_doc_chu::hang_tai(ui, rong - 110.0)
            })
            .inner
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quet_nen_ca_file_va_quay_lai_dung_ket_qua_cu() {
        let p = std::env::temp_dir().join(format!("dema4_pdfa_ca_file_{}.pdf", std::process::id()));
        crate::chung::thu_nghiem::tao_pdf(&p, 3);
        let ctx = egui::Context::default();
        let ca_file: Vec<Khoa> = (1..=3).map(|so| (p.clone(), so, 0)).collect();
        let mut l = LopChuXem::default();
        l.quet_file(&ctx, ca_file[0].clone(), ca_file.clone());
        for _ in 0..300 {
            l.nhan_ket_qua();
            if ca_file.iter().all(|k| l.nho.contains_key(k)) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        for (i, k) in ca_file.iter().enumerate() {
            match l.nho.get(k) {
                Some(Ok(KetQuaLop::CoSan { dong, cua_app: false })) => assert_eq!(dong[0].chu, format!("Trang {}", i + 1)),
                x => panic!("trang {}: {x:?}", i + 1),
            }
        }
        assert!(l.cho.is_empty() && l.chu_tien_do().is_empty());
        // Quay lại file (vd sau khi xem file khác): đã có hết → không xếp quét lại
        l.quet_file(&ctx, ca_file[1].clone(), ca_file.clone());
        assert!(l.cho.is_empty());
        let _ = std::fs::remove_file(&p);
    }
}
