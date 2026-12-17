//! Cắt nâng cao trên màn Tách: ô nổi chip dải trang (kiểu Gmail), huy hiệu trên lưới, chuỗi trạng thái.
//! Chip chỉ sống trong `BangTrang` của thư mục đang mở (mở / đổi thư mục dựng bảng mới → rỗng), không lưu.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, Margin, Rect, RichText, Sense, Stroke};

use crate::chuc_nang::tach_van_ban::core::cat_nang_cao::{them_chip, DaiChip};
use crate::giao_dien::chu_de::{self, CHU, CHU_MO, CHU_PHU, DO};

use super::{ManTach, Tab, Viec};

/// Màu của Cắt nâng cao: viền / huy hiệu trên lưới, chip.
pub(super) const TIM: Color32 = Color32::from_rgb(0x7B, 0x3F, 0xC4);
const NEN_TIM: Color32 = Color32::from_rgb(0xF0, 0xE8, 0xFA);
const NEN_CHIP_LOI: Color32 = Color32::from_rgb(0xFD, 0xE8, 0xE6);
/// Nền dòng văn bản đang nháy ở tab Văn bản.
pub(super) const NEN_NHAY_DONG: Color32 = Color32::from_rgb(0xFF, 0xF0, 0xB8);
const NEN_NHAY: Color32 = Color32::from_rgb(0xFF, 0xE0, 0x82);
const RONG_O: f32 = 330.0;
/// Ký tự đóng chip đang gõ.
const NGAN: [char; 6] = [',', ';', ' ', '\n', '\r', '\t'];
/// Nháy chip trùng / dòng văn bản đổi: nửa chu kỳ và tổng thời gian.
const NHAY_NUA: f32 = 0.25;
const NHAY_CHIP: f32 = 1.5;
pub(super) const NHAY_VB: f32 = 1.5;

/// Trạng thái ô nổi (chip chính nằm trong `BangTrang`).
#[derive(Default)]
pub(super) struct OChip {
    pub(super) mo: bool,
    /// Khung nút "Cắt nâng cao" ở khung trước: ô nổi mọc ngay dưới nút.
    pub(super) neo: Option<Rect>,
    /// Phần đang gõ dở.
    pub(super) go: String,
    /// Backspace ở ô trống đã tô chip cuối (lần 2 mới xoá).
    pub(super) to_cuoi: bool,
    /// Chip trùng đang nháy: (chỉ số chip cũ, lúc bắt đầu).
    nhay: Option<(usize, Instant)>,
    dat_tieu_diem: bool,
}

impl OChip {
    pub(super) fn mo_ra(&mut self) {
        self.mo = true;
        self.dat_tieu_diem = true;
    }

    /// Đóng phần đang gõ thành chip. `het` = đóng cả đoạn cuối chưa có dấu ngăn (Enter / Tab / rời ô / dán);
    /// không thì đoạn cuối còn gõ tiếp. Trùng chip cũ → không thêm, nháy chip cũ.
    pub(super) fn dong_go(&mut self, chip: &mut Vec<String>, het: bool) {
        let go = std::mem::take(&mut self.go);
        let mut manh: Vec<String> = go.split(NGAN).map(str::to_string).collect();
        let con_lai = if het { String::new() } else { manh.pop().unwrap_or_default() };
        for m in manh.iter().filter(|m| !m.is_empty()) {
            if let Err(i) = them_chip(chip, m) {
                self.nhay = Some((i, Instant::now()));
            }
        }
        if manh.iter().any(|m| !m.is_empty()) {
            self.to_cuoi = false;
        }
        self.go = con_lai;
    }

    /// Backspace ở ô trống: lần 1 tô chip cuối, lần 2 xoá nó.
    pub(super) fn backspace(&mut self, chip: &mut Vec<String>) {
        if !self.go.is_empty() {
            return;
        }
        if chip.is_empty() {
            self.to_cuoi = false;
        } else if self.to_cuoi {
            chip.pop();
            self.to_cuoi = false;
        } else {
            self.to_cuoi = true;
        }
    }

    /// Bấm chip = sửa lại: lấy chữ gốc về ô gõ (phần đang gõ dở được đóng trước).
    pub(super) fn sua(&mut self, chip: &mut Vec<String>, i: usize) {
        self.dong_go(chip, true);
        if i < chip.len() {
            self.go = chip.remove(i);
            self.dat_tieu_diem = true;
        }
        self.to_cuoi = false;
    }

    /// × xoá đúng 1 chip, không đụng phần đang gõ dở.
    pub(super) fn xoa(&mut self, chip: &mut Vec<String>, i: usize) {
        if i < chip.len() {
            chip.remove(i);
        }
        self.to_cuoi = false;
    }

    /// Chip `i` đang ở nhịp sáng của lần nháy.
    fn nhay_sang(&self, i: usize) -> bool {
        self.nhay.is_some_and(|(k, t)| k == i && t.elapsed().as_secs_f32() < NHAY_CHIP && ((t.elapsed().as_secs_f32() / NHAY_NUA) as u32).is_multiple_of(2))
    }
}

/// Bảng "trang gốc → (số file, nhãn chip lấy trang)" của cả thư mục theo `phien_ban` của bảng trang.
pub(super) struct HuyHieu {
    phien_ban: u64,
    /// Chỉ số trang trong bảng → (số file trong hồ sơ, nhãn ngắn chip).
    pub(super) trang: HashMap<u32, (usize, String)>,
    /// Số văn bản theo nhãn (trước khi áp chip).
    pub(super) so_vb_goc: usize,
}

/// Nhịp nháy của dòng văn bản đổi: đang sáng không?
pub(super) fn nhay_vb_sang(luc: Instant) -> bool {
    luc.elapsed().as_secs_f32() < NHAY_VB && ((luc.elapsed().as_secs_f32() / NHAY_NUA) as u32).is_multiple_of(2)
}

impl ManTach {
    /// Mở / đổi thư mục: bảng trang mới không có chip, nên bỏ cả ô nổi, huy hiệu và nháy cũ.
    pub(super) fn dat_lai_cat(&mut self) {
        self.o_chip = OChip::default();
        self.huy_hieu = None;
        self.nhay_vb = None;
    }

    /// Lý do chip đang chặn nút Tách (chip lỗi); `None` = không chặn.
    pub(super) fn ly_do_chip_loi(&self) -> Option<String> {
        self.bang.as_ref()?.cat().loi().map(|e| format!("Cắt nâng cao còn chip lỗi: {e}"))
    }

    /// Dựng lại bảng huy hiệu khi bảng trang đổi; xoá khi không có chip. Gọi mỗi khung.
    pub(super) fn cap_nhat_huy_hieu(&mut self) {
        if self.nhay_vb.as_ref().is_some_and(|(_, t)| t.elapsed().as_secs_f32() >= NHAY_VB) {
            self.nhay_vb = None;
        }
        let Some(b) = self.bang.as_ref().filter(|b| b.cat().co_chip()) else {
            self.huy_hieu = None;
            return;
        };
        if self.huy_hieu.as_ref().is_some_and(|h| h.phien_ban == b.phien_ban) {
            return;
        }
        let mut trang = HashMap::new();
        let mut so_vb_goc = 0;
        for h in 0..b.ho_so.len() {
            let goc = b.van_ban_theo_nhan(h);
            so_vb_goc += goc.van_ban.len();
            for (p, so, nhan) in b.cat().huy_hieu(&goc) {
                trang.insert(b.chi_so(h, p), (so, nhan));
            }
        }
        self.huy_hieu = Some(HuyHieu { phien_ban: b.phien_ban, trang, so_vb_goc });
    }

    /// Sang tab Văn bản, nháy các dòng khác với kết quả tách theo nhãn thuần.
    pub(super) fn xem_file_cat(&mut self) {
        let Some(b) = &self.bang else { return };
        let goc = super::van_ban::tinh_theo_nhan(b);
        let doi = super::van_ban::dong_doi(&self.ds_vb, &goc);
        self.tab = Tab::VanBan;
        if let Some(&i) = doi.first() {
            self.doi_vb(i);
            self.cuon_ds_vb = true;
        }
        self.nhay_vb = Some((doi, Instant::now()));
    }

    /// Dòng chữ ở thanh trạng thái: `Cắt nâng cao: đầu + 3–4 + cuối · 15 VB → 15 file`.
    pub(super) fn chu_cat_nang_cao(&self) -> Option<String> {
        let b = self.bang.as_ref().filter(|b| b.cat().co_chip())?;
        let so_vb = self.huy_hieu.as_ref().map_or(self.ds_vb.len(), |h| h.so_vb_goc);
        Some(format!("Cắt nâng cao: {} · {so_vb} VB → {} file", b.cat().tom_tat(), self.ds_vb.len()))
    }

    /// Ô nổi Cắt nâng cao (4 hàng, ~330 px) dưới nút trên thanh công cụ.
    pub(super) fn hop_cat_nang_cao(&mut self, ctx: &egui::Context) {
        if !self.o_chip.mo {
            return;
        }
        let Some(b) = self.bang.as_ref() else {
            self.o_chip = OChip::default();
            return;
        };
        let goc: Vec<String> = b.cat().chip().to_vec();
        let mut chip = goc.clone();
        let doc: Vec<Result<DaiChip, String>> = b.cat().doc().to_vec();
        let co_b = b.tong.trang > 0;
        let co_si = b.tong.index + b.tong.split > 0;
        let n_file = self.ds_vb.len();
        let o = &mut self.o_chip;
        let (mut dong, mut xem_file, mut mac_dinh) = (false, false, false);
        let vi_tri = o.neo.map_or(ctx.content_rect().center_top() + egui::vec2(0.0, 80.0), |r| r.left_bottom() + egui::vec2(0.0, 4.0));
        let id_go = egui::Id::NULL.with("o_chip_cat_nang_cao_go");
        let vung = egui::Area::new(egui::Id::NULL.with("o_chip_cat_nang_cao")).order(egui::Order::Foreground).fixed_pos(vi_tri).constrain(true).show(ctx, |ui| {
            egui::Frame::popup(ui.style()).inner_margin(Margin::same(10)).show(ui, |ui| {
                ui.set_width(RONG_O - 20.0);
                ui.spacing_mut().item_spacing = egui::vec2(4.0, 6.0);
                // Hàng 1: sơ đồ luồng 1 dòng; bước không có trang mang nhãn đó thì mờ
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 3.0;
                    let chu = |ui: &mut egui::Ui, s: &str, sang: bool| {
                        ui.label(RichText::new(s).size(chu_de::co(11.0)).color(if sang { CHU } else { CHU_MO }));
                    };
                    chu(ui, "Bỏ B", co_b);
                    chu(ui, "→", true);
                    chu(ui, "Cắt S/I", co_si);
                    chu(ui, "→", true);
                    chu(ui, "Lấy", !chip.is_empty());
                    let hop_le: Vec<&DaiChip> = doc.iter().filter_map(|d| d.as_ref().ok()).collect();
                    if hop_le.is_empty() {
                        chu(ui, "mọi trang", false);
                    }
                    for c in hop_le.iter().take(2) {
                        ui.label(RichText::new(c.nhan_ngan()).size(chu_de::co(11.0)).color(TIM).background_color(NEN_TIM));
                    }
                    if hop_le.len() > 2 {
                        ui.label(RichText::new(format!("…+{}", hop_le.len() - 2)).size(chu_de::co(11.0)).color(TIM).background_color(NEN_TIM));
                    }
                    chu(ui, "→", true);
                    chu(ui, "File", true);
                });
                // Hàng 2: ô chip
                let nhan_phim = ui.input(|i| (i.key_pressed(egui::Key::Backspace), i.key_pressed(egui::Key::Enter), i.key_pressed(egui::Key::Tab), i.events.iter().any(|e| matches!(e, egui::Event::Paste(_)))));
                let co_focus = ui.memory(|m| m.has_focus(id_go));
                let go_rong_truoc = o.go.is_empty();
                let go_truoc = o.go.clone();
                let (mut sua, mut xoa) = (None, None);
                let mut lost = false;
                let mut da_sua = false;
                egui::Frame::new().fill(Color32::WHITE).stroke(Stroke::new(1.0, TIM)).corner_radius(4.0).inner_margin(Margin::symmetric(6, 4)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
                        for (i, (raw, d)) in chip.iter().zip(&doc).enumerate() {
                            let (nhan, loi) = match d {
                                Ok(c) => (c.nhan(), None),
                                Err(e) => (raw.clone(), Some(e.as_str())),
                            };
                            let to = o.to_cuoi && i + 1 == chip.len();
                            let (s, x) = ve_chip(ui, &nhan, loi, to, o.nhay_sang(i));
                            if s {
                                sua = Some(i);
                            }
                            if x {
                                xoa = Some(i);
                            }
                        }
                        let goi_y = if chip.is_empty() { "VD: đầu, 3-4, cuối" } else { "" };
                        let r = ui.add(egui::TextEdit::singleline(&mut o.go).id(id_go).frame(egui::Frame::NONE).desired_width(90.0).hint_text(RichText::new(goi_y).color(CHU_MO)).lock_focus(true));
                        // TextEdit báo `changed` cả khi Backspace ở ô trống: chỉ tính khi chữ thật sự đổi
                        if o.go != go_truoc {
                            o.to_cuoi = false;
                        }
                        if r.lost_focus() {
                            lost = true;
                        }
                    });
                });
                let (bs, enter, tab, dan) = nhan_phim;
                if let Some(i) = sua {
                    o.sua(&mut chip, i);
                    da_sua = true;
                } else if let Some(i) = xoa {
                    o.xoa(&mut chip, i);
                }
                if co_focus && bs && go_rong_truoc && !da_sua {
                    o.backspace(&mut chip);
                }
                if co_focus && (enter || tab) || dan || (lost && !da_sua) {
                    o.dong_go(&mut chip, true);
                } else if o.go.contains(NGAN) {
                    o.dong_go(&mut chip, false);
                }
                if enter && co_focus || o.dat_tieu_diem {
                    ui.memory_mut(|m| m.request_focus(id_go));
                    o.dat_tieu_diem = false;
                }
                // Hàng 3: lỗi (đỏ) hoặc gợi ý thêm nhanh
                let loi = doc.iter().find_map(|d| d.as_ref().err());
                if let Some(e) = loi {
                    ui.add(egui::Label::new(RichText::new(e).size(chu_de::co(11.5)).color(DO)).truncate()).on_hover_text(e);
                } else {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        let khoa: Vec<String> = chip.iter().map(|c| crate::chuc_nang::tach_van_ban::core::cat_nang_cao::khoa_chip(c)).collect();
                        let (co_dau, co_cuoi) = (khoa.iter().any(|k| k == "1"), khoa.iter().any(|k| k == "last"));
                        for (k, chu, co) in [("1", "+ Trang đầu", co_dau), ("last", "+ Trang cuối", co_cuoi)] {
                            if !co && ui.small_button(chu).clicked() {
                                let _ = them_chip(&mut chip, k);
                            }
                        }
                        if co_dau && co_cuoi {
                            ui.label(RichText::new("Gõ số trang, dải (3-4), last-2, 5-last").size(chu_de::co(11.0)).color(CHU_MO));
                        }
                    });
                }
                // Hàng 4: Mặc định (trái) · N file → · Đóng (phải)
                ui.horizontal(|ui| {
                    if ui.add_enabled(!chip.is_empty() || !o.go.is_empty(), egui::Button::new("Mặc định")).on_hover_text("Xoá hết chip: tách theo nhãn như thường").clicked() {
                        mac_dinh = true;
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Đóng").clicked() {
                            dong = true;
                        }
                        if ui.button(RichText::new(format!("{n_file} file →")).color(TIM)).on_hover_text("Xem các file sẽ tạo ở tab Văn bản").clicked() {
                            xem_file = true;
                        }
                    });
                });
            });
        });
        // Esc, hoặc bấm ra ngoài ô nổi (không phải nút mở) thì đóng
        let ngoai = ctx.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|p| !vung.response.rect.contains(p) && !o.neo.is_some_and(|r| r.contains(p))));
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) || ngoai {
            dong = true;
        }
        if mac_dinh {
            chip.clear();
            o.go.clear();
            o.to_cuoi = false;
        }
        if dong || xem_file {
            o.dong_go(&mut chip, true);
            o.mo = false;
        }
        if chip != goc {
            if let Some(b) = self.bang.as_mut() {
                b.dat_cat(chip);
            }
            ctx.request_repaint();
        }
        if self.o_chip.nhay.is_some() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        if xem_file {
            self.cap_nhat_ds_vb();
            self.xem_file_cat();
        }
    }
}

/// 1 chip: bấm chữ = sửa, bấm × = xoá. Trả (bấm sửa, bấm xoá).
fn ve_chip(ui: &mut egui::Ui, nhan: &str, loi: Option<&str>, to: bool, nhay: bool) -> (bool, bool) {
    let (nen, vien, chu) = if loi.is_some() {
        (NEN_CHIP_LOI, DO, DO)
    } else if nhay {
        (NEN_NHAY, TIM, CHU)
    } else if to {
        (Color32::from_rgb(0xD9, 0xC6, 0xF2), TIM, CHU)
    } else {
        (NEN_TIM, Color32::from_rgb(0xD5, 0xC2, 0xEE), CHU)
    };
    let (mut sua, mut xoa) = (false, false);
    egui::Frame::new().fill(nen).stroke(Stroke::new(1.0, vien)).corner_radius(10.0).inner_margin(Margin::symmetric(7, 1)).show(ui, |ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        ui.horizontal(|ui| {
            let a = ui.add(egui::Label::new(RichText::new(nhan).size(chu_de::co(12.0)).color(chu)).sense(Sense::click()));
            if a.clicked() {
                sua = true;
            }
            match loi {
                Some(e) => a.on_hover_text(e),
                None => a.on_hover_text("Bấm để sửa"),
            };
            let x = ui.add(egui::Label::new(RichText::new("×").size(chu_de::co(13.0)).color(CHU_PHU)).sense(Sense::click()));
            if x.clicked() {
                xoa = true;
            }
            x.on_hover_text("Xoá chip");
        });
    });
    (sua, xoa)
}

/// Trang được lấy trên lưới: viền tím + huy hiệu `số file·nhãn chip` ở góc dưới trái ảnh.
pub(super) fn ve_huy_hieu(painter: &egui::Painter, anh: Rect, chu: &str, font: egui::FontId) {
    painter.rect_stroke(anh, 0.0, Stroke::new(2.5, TIM), egui::StrokeKind::Outside);
    let r = painter.text(anh.left_bottom() + egui::vec2(3.0, -3.0), egui::Align2::LEFT_BOTTOM, chu, font.clone(), Color32::WHITE);
    painter.rect_filled(r.expand2(egui::vec2(3.0, 1.0)), 3.0, TIM);
    painter.text(anh.left_bottom() + egui::vec2(3.0, -3.0), egui::Align2::LEFT_BOTTOM, chu, font, Color32::WHITE);
}

/// Nút "Cắt nâng cao ▾" trên thanh công cụ: sáng khi đang có chip hoặc đang mở ô nổi.
pub(super) fn nut_cat_nang_cao(ui: &mut egui::Ui, so_chip: usize, mo: bool, viec: &mut Vec<Viec>) -> Rect {
    use crate::giao_dien::bieu_tuong::{atom, nut_phang, BieuTuong};
    let chu = if so_chip > 0 { format!("Cắt nâng cao ({so_chip})") } else { "Cắt nâng cao".to_string() };
    let r = ui.add(nut_phang((atom(BieuTuong::Keo, 15.0), chu, atom(BieuTuong::ChevronXuong, 11.0)), so_chip > 0 || mo)).on_hover_text("Cắt nâng cao: trong mỗi văn bản chỉ lấy các trang theo chip (đầu, 3-4, cuối…), áp cho cả thư mục. Không lưu — mở lại thư mục là về mặc định");
    if r.clicked() {
        viec.push(Viec::MoCatNangCao);
    }
    r.rect
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chung::cau_hinh::CauHinh;
    use crate::chuc_nang::tach_van_ban::core::nhan::Nhan;
    use crate::chuc_nang::tach_van_ban::core::phan_tich::NhanTuDong;
    use crate::chuc_nang::tach_van_ban::gui::bang_trang::{BangTrang, Sua, TrangMeta};

    fn dat(o: &mut OChip, go: &str) {
        o.go = go.to_string();
    }

    #[test]
    fn go_nhieu_chip_dau_ngan_dong_chip_tru_doan_cuoi() {
        let (mut o, mut chip) = (OChip::default(), Vec::new());
        dat(&mut o, "1, 3-4,last");
        o.dong_go(&mut chip, false);
        assert_eq!(chip, ["1", "3-4"]);
        assert_eq!(o.go, "last", "đoạn cuối chưa có dấu ngăn: còn gõ tiếp");
        o.dong_go(&mut chip, true);
        assert_eq!(chip, ["1", "3-4", "last"]);
        assert!(o.go.is_empty());
        dat(&mut o, "5 ");
        o.dong_go(&mut chip, false);
        assert_eq!(chip, ["1", "3-4", "last", "5"], "dấu cách đóng chip");
    }

    #[test]
    fn dan_nhieu_dong_het_va_chip_trung_nhay_chip_cu() {
        let (mut o, mut chip) = (OChip::default(), Vec::new());
        dat(&mut o, "đầu;3-4\nFIRST, last");
        o.dong_go(&mut chip, true);
        assert_eq!(chip, ["đầu", "3-4", "last"], "FIRST trùng đầu → không thêm");
        assert!(o.nhay.is_some_and(|(i, _)| i == 0));
        assert!(o.nhay_sang(0));
    }

    #[test]
    fn backspace_hai_lan_xoa_chip_cuoi_chi_khi_o_trong() {
        let (mut o, mut chip) = (OChip::default(), vec!["1".to_string(), "last".to_string()]);
        dat(&mut o, "3");
        o.backspace(&mut chip);
        assert!(!o.to_cuoi && chip.len() == 2, "ô đang có chữ: không động tới chip");
        o.go.clear();
        o.backspace(&mut chip);
        assert!(o.to_cuoi && chip.len() == 2, "lần 1 chỉ tô");
        o.backspace(&mut chip);
        assert_eq!(chip, ["1"]);
        assert!(!o.to_cuoi);
    }

    #[test]
    fn bam_chip_sua_va_x_khong_an_phan_go_do() {
        let (mut o, mut chip) = (OChip::default(), vec!["1".to_string(), "3-4".to_string(), "last".to_string()]);
        dat(&mut o, "7");
        o.xoa(&mut chip, 0);
        assert_eq!(chip, ["3-4", "last"]);
        assert_eq!(o.go, "7", "× không ăn phần gõ dở");
        o.sua(&mut chip, 0);
        assert_eq!(chip, ["last", "7"], "phần gõ dở đóng thành chip trước khi sửa");
        assert_eq!(o.go, "3-4");
    }

    fn man_mau() -> ManTach {
        // 1 hồ sơ 6 trang: Index tr.3 → văn bản [1,2] và [4,5,6]
        let trang: Vec<TrangMeta> = (1..=6)
            .map(|so| TrangMeta { ho_so: 0, so, dung_luong: 1, rong: 595.0, cao: 842.0, dau_dai: false, tu_dong: Some(NhanTuDong { nhan: if so == 3 { Nhan::Index } else { Nhan::NoiDung }, nghi_trang: false, nghi_xoay: None, nghi_tach: false }), sua: Sua::default() })
            .collect();
        ManTach { bang: Some(BangTrang::moi(vec!["a.pdf".into()], trang)), ten_hien: vec!["a".into()], ten_cot: vec!["a".into()], thu_muc: "/x".into(), ..Default::default() }
    }

    #[test]
    fn ket_qua_doi_theo_chip_huy_hieu_va_chuoi_trang_thai() {
        let mut m = man_mau();
        m.bang.as_mut().unwrap().dat_cat(vec!["đầu".into(), "cuối".into()]);
        m.cap_nhat_ds_vb();
        m.cap_nhat_huy_hieu();
        assert_eq!(m.ds_vb.iter().map(|v| v.trang.clone()).collect::<Vec<_>>(), [vec![0, 1], vec![3, 5]]);
        let hh = m.huy_hieu.as_ref().unwrap();
        assert_eq!(hh.trang.get(&0), Some(&(1, "đầu".to_string())));
        assert_eq!(hh.trang.get(&1), Some(&(1, "cuối".to_string())));
        assert_eq!(hh.trang.get(&3), Some(&(2, "đầu".to_string())));
        assert!(!hh.trang.contains_key(&4), "trang giữa văn bản 2 không lấy");
        assert_eq!(m.chu_cat_nang_cao().unwrap(), "Cắt nâng cao: đầu + cuối · 2 VB → 2 file");
        // Bỏ chip: huy hiệu và chuỗi trạng thái biến mất
        m.bang.as_mut().unwrap().dat_cat(Vec::new());
        m.cap_nhat_huy_hieu();
        assert!(m.huy_hieu.is_none() && m.chu_cat_nang_cao().is_none());
    }

    #[test]
    fn xem_file_sang_tab_van_ban_nhay_dong_doi() {
        let mut m = man_mau();
        m.cap_nhat_ds_vb();
        m.bang.as_mut().unwrap().dat_cat(vec!["2".into()]);
        m.cap_nhat_ds_vb();
        m.xem_file_cat();
        assert_eq!(m.tab, Tab::VanBan);
        assert_eq!(m.nhay_vb.as_ref().map(|(d, _)| d.clone()), Some(vec![0, 1]), "cả 2 văn bản chỉ còn 1 trang");
        assert!(nhay_vb_sang(m.nhay_vb.as_ref().unwrap().1));
    }

    #[test]
    fn chip_loi_chan_nut_tach_voi_ly_do() {
        let mut m = man_mau();
        assert!(m.ly_do_chip_loi().is_none());
        m.bang.as_mut().unwrap().dat_cat(vec!["1".into(), "5-3".into()]);
        let ly_do = m.ly_do_chip_loi().unwrap();
        assert!(ly_do.contains("Dải ngược") && ly_do.contains("3-5"), "{ly_do}");
        m.bam_tach(&CauHinh::default());
        assert!(m.tach.is_none() && !m.hop_xn_tach, "chip lỗi: không bắt đầu tách");
    }

    #[test]
    fn mo_lai_thu_muc_xoa_chip_va_o_noi() {
        let d = std::env::temp_dir().join(format!("dema4_chip_mo_lai_{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let mut m = man_mau();
        m.thu_muc = d.to_string_lossy().into_owned();
        m.bang.as_mut().unwrap().dat_cat(vec!["1".into()]);
        m.o_chip.mo_ra();
        dat(&mut m.o_chip, "3-");
        m.bat_dau(&Default::default(), false);
        assert!(m.bang.is_none(), "bảng trang (giữ chip) bị bỏ khi mở lại");
        assert!(!m.o_chip.mo && m.o_chip.go.is_empty());
        assert!(m.huy_hieu.is_none() && m.nhay_vb.is_none());
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Cả màn: gõ "1, 3-4,last" + Enter → 3 chip; Backspace 2 lần xoá chip cuối; Esc đóng ô nổi.
    #[test]
    fn o_noi_go_enter_backspace_esc_qua_man() {
        let mut m = man_mau();
        m.tab = Tab::HoSo;
        m.o_chip.mo_ra();
        let man = std::rc::Rc::new(std::cell::RefCell::new(m));
        let m2 = man.clone();
        let mut cfg = CauHinh::default();
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1100.0, 700.0)).build_ui(move |ui| {
            crate::giao_dien::chu_de::cai_giao_dien(ui.ctx());
            m2.borrow_mut().ve(ui, &mut cfg);
        });
        h.run_steps(4);
        h.event(egui::Event::Text("1, 3-4,last".into()));
        h.run_steps(2);
        h.key_press(egui::Key::Enter);
        h.run_steps(3);
        let chip = |m: &ManTach| m.bang.as_ref().unwrap().cat().chip().to_vec();
        assert_eq!(chip(&man.borrow()), ["1", "3-4", "last"]);
        assert!(man.borrow().o_chip.mo, "ô nổi vẫn mở sau Enter");
        h.key_press(egui::Key::Backspace);
        h.run_steps(3);
        assert_eq!(chip(&man.borrow()).len(), 3, "Backspace lần 1 chỉ tô chip cuối");
        h.key_press(egui::Key::Backspace);
        h.run_steps(3);
        assert_eq!(chip(&man.borrow()), ["1", "3-4"]);
        // Dán nhiều chip
        h.event(egui::Event::Paste("5; last-2".into()));
        h.run_steps(3);
        assert_eq!(chip(&man.borrow()), ["1", "3-4", "5", "last-2"]);
        h.key_press(egui::Key::Escape);
        h.run_steps(3);
        assert!(!man.borrow().o_chip.mo);
        assert_eq!(man.borrow().bang.as_ref().unwrap().cat().chip().len(), 4, "đóng ô nổi giữ chip");
    }
}
