//! Cột trái chung của tab Hồ sơ và Văn bản: dải đáy (ô tìm theo tên + nút thu gọn) và chế độ thu gọn chỉ còn cột #
//! (không cuộn tay, tự cuộn tới hồ sơ / văn bản đang xem). Mở app cột trái luôn mở rộng (không lưu cfg).

use eframe::egui::{self, Align, Color32, Rect, RichText, Sense, Stroke, StrokeKind};

use crate::giao_dien::bieu_tuong::{self, BieuTuong};
use crate::giao_dien::chu_de::{co, khung, CHU, CHU_PHU, VIEN, VIEN_NHAT, VIEN_TAB_CHON};

/// Bề ngang cột trái khi thu gọn.
pub const RONG_GON: f32 = 36.0;
pub const CAO_DAY: f32 = 30.0;
const NEN_DAY: Color32 = Color32::from_rgb(0xFA, 0xFA, 0xFA);

/// Tiến độ từng hồ sơ trong lúc Phân tích. Nhiều luồng chạy song song nên trang của 2 hồ sơ kề nhau có thể xong
/// xen kẽ; "hồ sơ đang xử lý" vì vậy là hồ sơ đầu tiên (theo thứ tự cột trái) chưa xong — chỉ tiến, không nhảy lùi —
/// và hồ sơ "vừa xong" được báo đúng thứ tự khi mốc này đi qua (để lưới nhảy lần lượt tới trang cuối từng hồ sơ).
#[derive(Debug, Default, Clone, PartialEq)]
pub struct TienDoHoSo {
    can: Vec<u32>,
    xong: Vec<u32>,
    /// Hồ sơ đầu tiên chưa xong (mốc tiến độ).
    moc: usize,
    vua_xong: Vec<u32>,
}

impl TienDoHoSo {
    /// `file_can` = hồ sơ của từng trang trong hàng đợi phân tích.
    pub fn moi(so_ho_so: usize, file_can: impl IntoIterator<Item = usize>) -> Self {
        let mut can = vec![0; so_ho_so];
        for f in file_can {
            if let Some(c) = can.get_mut(f) {
                *c += 1;
            }
        }
        let mut t = Self { xong: vec![0; so_ho_so], can, moc: 0, vua_xong: Vec::new() };
        t.day_moc();
        t.vua_xong.clear(); // hồ sơ không cần phân tích (đã có cache) không tính là "vừa xong"
        t
    }

    fn day_moc(&mut self) {
        while self.moc < self.can.len() && self.xong[self.moc] >= self.can[self.moc] {
            if self.can[self.moc] > 0 {
                self.vua_xong.push(self.moc as u32);
            }
            self.moc += 1;
        }
    }

    /// 1 trang của hồ sơ `f` vừa xong (kết quả hoặc lỗi).
    pub fn nhan(&mut self, f: usize) {
        if let Some(x) = self.xong.get_mut(f) {
            *x += 1;
            self.day_moc();
        }
    }

    /// Hồ sơ đang xử lý: hồ sơ đầu tiên chưa xong; None khi xong hết.
    pub fn dang(&self) -> Option<u32> {
        (self.moc < self.can.len()).then_some(self.moc as u32)
    }

    /// Phần đã xong (0..1) của hồ sơ đang dở; None = chưa bắt đầu / đã xong / không cần phân tích.
    pub fn phan(&self, h: u32) -> Option<f32> {
        let (x, c) = (*self.xong.get(h as usize)?, *self.can.get(h as usize)?);
        (x > 0 && x < c).then(|| x as f32 / c as f32)
    }

    /// Hồ sơ vừa xong (đúng thứ tự cột trái) từ lần gọi trước.
    pub fn lay_vua_xong(&mut self) -> Vec<u32> {
        std::mem::take(&mut self.vua_xong)
    }

    /// Kết thúc / dừng: bỏ mốc (hết vạch, hết tự cuộn).
    pub fn ket_thuc(&mut self) {
        // Giữ danh sách vừa xong: hồ sơ cuối xong cùng khung với sự kiện kết thúc vẫn được nhảy tới
        *self = Self { vua_xong: std::mem::take(&mut self.vua_xong), ..Self::default() };
    }
}

/// Vạch tiến độ 2 px dưới chân ô (`f` = phần của cả dòng, `x_trai`..`x_trai + rong` = bề ngang dòng).
pub fn vach_tien_do(ui: &egui::Ui, f: f32, x_trai: f32, rong: f32) {
    let r = ui.max_rect();
    let cuoi = (x_trai + f * rong).min(r.right());
    if cuoi > r.left() {
        ui.painter().rect_filled(Rect::from_min_max(egui::pos2(r.left(), r.bottom() - 2.0), egui::pos2(cuoi, r.bottom())), 0.0, VIEN_TAB_CHON);
    }
}

/// Vạch 2px chạy qua lại (không biết trước tổng) ở độ cao `y` — báo đang đọc danh sách.
pub fn vach_dang_tai(ui: &egui::Ui, x_trai: f32, rong: f32, y: f32) {
    let t = ui.input(|i| i.time) as f32;
    let dai = rong * 0.3;
    let dau = x_trai - dai + (t * 0.8).fract() * (rong + dai);
    let r = Rect::from_min_max(egui::pos2(dau.max(x_trai), y - 2.0), egui::pos2((dau + dai).min(x_trai + rong), y));
    ui.painter().rect_filled(r, 0.0, VIEN_TAB_CHON);
    ui.ctx().request_repaint();
}

/// Người dùng vừa cuộn / bấm trong vùng `r` (để tạm dừng tự cuộn).
pub fn vua_cham(ui: &egui::Ui, r: Rect) -> bool {
    ui.rect_contains_pointer(r) && ui.input(|i| i.smooth_scroll_delta != egui::Vec2::ZERO || i.pointer.any_pressed())
}

/// Tên khớp chuỗi tìm (không dấu, không phân biệt hoa thường); chuỗi trống = khớp hết.
pub fn khop_tim(ten: &str, tim: &str) -> bool {
    crate::giao_dien::loc_nang_cao::khop_ten(ten, tim)
}

/// Dải đáy cột trái: ô tìm (chìm khi không dùng, nổi khi bấm vào / đang có chữ) + nút thu gọn / mở rộng.
pub fn day(ui: &mut egui::Ui, id: &str, tim: &mut String, goi_y: &str, gon: &mut bool) {
    day_tuy_chon(ui, id, Some((tim, goi_y)), Some(gon));
}

/// Dải đáy chỉ có nút thu gọn / mở rộng (cột trái không có gì để tìm, vd. danh sách "Gần đây").
pub fn day_chi_thu_gon(ui: &mut egui::Ui, id: &str, gon: &mut bool) {
    day_tuy_chon(ui, id, None, Some(gon));
}

/// Dải đáy chỉ có ô tìm (nút thu gọn / mở rộng nằm nơi khác, vd. hàng tab).
pub fn day_tim(ui: &mut egui::Ui, id: &str, tim: &mut String, goi_y: &str) {
    day_tuy_chon(ui, id, Some((tim, goi_y)), None);
}

/// Nút thu gọn / mở rộng cột trái đặt vừa trong `o` (24 × 24, giữa theo chiều dọc); trả về true khi vừa đổi.
pub fn nut_thu_gon(ui: &mut egui::Ui, o: Rect, gon: &mut bool) -> bool {
    let chu = if *gon { "Mở rộng cột trái" } else { "Thu gọn cột trái — mở rộng vùng xem" };
    let vung = Rect::from_center_size(o.center(), egui::vec2(26.0, 24.0));
    let ph = ui.interact(vung, ui.id().with("nut_thu_gon_cot_trai"), Sense::click());
    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, chu));
    if ph.hovered() {
        ui.painter().rect_filled(vung, 4.0, crate::giao_dien::chu_de::NUT_HOVER);
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    // Icon SVG khung bo tròn có vạch dọc trái (cột bên)
    let o_icon = Rect::from_center_size(vung.center(), egui::vec2(18.0, 18.0));
    crate::giao_dien::icon_svg::anh(ui.ctx(), "cot_trai", Some(Color32::from_gray(0x3C)), o_icon.size()).paint_at(ui, o_icon);
    let bam = ph.on_hover_text(chu).clicked();
    if bam {
        *gon = !*gon;
    }
    bam
}

fn day_tuy_chon(ui: &mut egui::Ui, id: &str, mut tim: Option<(&mut String, &str)>, gon: Option<&mut bool>) {
    let bk = crate::giao_dien::bang_kieu::bang(ui.ctx());
    // Red Hat: nền trắng như khối chứa nó (không lộ góc dưới bo tròn), đường kẻ nhạt, nút thu gọn tròn
    let (nen, vien, le) = if bk.la_red_hat { (bk.tam, bk.vien_nhat, egui::Margin { left: 12, right: 8, top: 0, bottom: 0 }) } else { (NEN_DAY, VIEN_NHAT, egui::Margin::symmetric(6, 0)) };
    let cao = khung(if bk.la_red_hat { CAO_DAY + 10.0 } else { CAO_DAY });
    egui::Panel::bottom(egui::Id::unique(id)).exact_size(cao).show_separator_line(!bk.la_red_hat).frame(egui::Frame::new().fill(nen).inner_margin(le)).show(ui, |ui| {
        let vung = ui.max_rect();
        ui.painter().hline(vung.expand2(egui::vec2(le.left as f32, 0.0)).x_range(), vung.top() + 0.5, Stroke::new(1.0, vien));
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let da_gon = gon.as_deref().copied().unwrap_or(false);
            if let (false, Some((tim, goi_y))) = (da_gon, tim.as_mut()) {
                o_tim(ui, id, tim, goi_y, ui.available_width() - if gon.is_some() { 30.0 } else { 0.0 });
            }
            let Some(gon) = gon else { return };
            let (bt, chu) = if *gon { (BieuTuong::MoRong, "Mở rộng cột trái") } else { (BieuTuong::ThuGon, "Thu gọn cột trái — mở rộng vùng xem") };
            if *gon {
                ui.add_space(((ui.available_width() - 24.0) / 2.0).max(0.0));
            }
            if bieu_tuong::nut(ui, bt, chu, true).clicked() {
                *gon = !*gon;
            }
        });
    });
}

fn o_tim(ui: &mut egui::Ui, id: &str, tim: &mut String, goi_y: &str, rong: f32) {
    let (vung, ph) = ui.allocate_exact_size(egui::vec2(rong.max(40.0), khung(22.0)), Sense::click());
    let id_o = egui::Id::unique(id).with("o_tim");
    let dang_go = ui.memory(|m| m.has_focus(id_o));
    let co_chu = !tim.is_empty();
    let p = ui.painter();
    if dang_go {
        p.rect(vung, 3.0, Color32::WHITE, Stroke::new(1.0, VIEN_TAB_CHON), StrokeKind::Inside);
        p.rect_stroke(vung.expand(2.0), 4.0, Stroke::new(2.0, VIEN_TAB_CHON.gamma_multiply(0.18)), StrokeKind::Inside);
    } else if co_chu {
        p.rect(vung, 3.0, Color32::WHITE, Stroke::new(1.0, VIEN), StrokeKind::Inside);
    } else if ui.rect_contains_pointer(vung) {
        p.rect_stroke(vung, 3.0, Stroke::new(1.0, Color32::from_gray(0xE2)), StrokeKind::Inside);
    }
    let mau_icon = if dang_go || co_chu { Color32::from_gray(0x66) } else { Color32::from_gray(0xB0) };
    bieu_tuong::ve(p, Rect::from_center_size(egui::pos2(vung.left() + 12.0, vung.center().y), egui::vec2(13.0, 13.0)), BieuTuong::KinhLup, mau_icon);
    let o = egui::TextEdit::singleline(tim)
        .id(id_o)
        .frame(egui::Frame::NONE)
        .font(egui::FontId::proportional(co(12.0)))
        .hint_text(RichText::new(goi_y).color(Color32::from_gray(0xB5)))
        .desired_width(vung.width() - 28.0)
        .align(egui::Align2::LEFT_CENTER);
    let r_o = ui.put(Rect::from_min_max(egui::pos2(vung.left() + 22.0, vung.top()), vung.max - egui::vec2(4.0, 0.0)), o);
    if ph.clicked() {
        r_o.request_focus();
    }
    // Esc xoá chuỗi tìm
    if r_o.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        tim.clear();
    }
    r_o.widget_info(|| egui::WidgetInfo::labeled(egui::Role::SearchInput, true, goi_y));
}

/// Cột # khi thu gọn: số thứ tự canh giữa, không cuộn tay (chỉ tự cuộn tới `cuon_toi`). Trả hàng vừa bấm.
/// `chu(i)` = số hiển thị, `chon(i)` = hàng đang chọn (nền xanh).
#[allow(clippy::too_many_arguments)]
pub fn cot_so_gon(ui: &mut egui::Ui, id: &str, so_dong: usize, cao: f32, cao_dau: f32, chu: impl Fn(usize) -> String, goi_y: impl Fn(usize) -> String, chon: impl Fn(usize) -> bool, tien_do: impl Fn(usize) -> Option<f32>, cuon_toi: Option<usize>) -> Option<usize> {
    let mut bam = None;
    ui.style_mut().interaction.selectable_labels = false;
    // Tiêu đề "#"
    let (dau, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), cao_dau), Sense::hover());
    ui.painter().rect_filled(dau, 0.0, crate::giao_dien::chu_de::NEN_TIEU_DE);
    ui.painter().hline(dau.x_range(), dau.bottom() - 0.5, Stroke::new(1.0, VIEN_NHAT));
    ui.painter().text(dau.center(), egui::Align2::CENTER_CENTER, "#", egui::FontId::proportional(co(12.5)), CHU_PHU);
    egui::ScrollArea::vertical()
        .id_salt(id)
        .scroll_source(egui::scroll_area::ScrollSource::NONE)
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
        .auto_shrink(false)
        .show_viewport(ui, |ui, vp| {
            let rong = ui.available_width();
            ui.set_min_size(egui::vec2(rong, so_dong as f32 * cao));
            let goc = ui.max_rect().min;
            if let Some(i) = cuon_toi {
                ui.scroll_to_rect(Rect::from_min_size(goc + egui::vec2(0.0, i as f32 * cao), egui::vec2(rong, cao)), Some(Align::Center));
            }
            let dau_hang = (vp.min.y / cao).floor().max(0.0) as usize;
            let cuoi_hang = ((vp.max.y / cao).ceil() as usize).min(so_dong);
            for i in dau_hang..cuoi_hang {
                let r = Rect::from_min_size(goc + egui::vec2(0.0, i as f32 * cao), egui::vec2(rong, cao));
                let ph = ui.interact(r, egui::Id::unique(id).with(i), Sense::click()).on_hover_text(goi_y(i));
                let p = ui.painter();
                if chon(i) {
                    p.rect_filled(r, 0.0, crate::giao_dien::chu_de::NEN_TAB_CHON);
                } else if ph.hovered() {
                    p.rect_filled(r, 0.0, Color32::from_rgb(0xF2, 0xF7, 0xFC));
                }
                p.hline(r.x_range(), r.bottom() - 0.5, Stroke::new(1.0, crate::giao_dien::bang::VACH_DONG));
                if let Some(f) = tien_do(i) {
                    p.rect_filled(Rect::from_min_size(egui::pos2(r.left(), r.bottom() - 2.0), egui::vec2(f * r.width(), 2.0)), 0.0, VIEN_TAB_CHON);
                }
                let dam = chon(i);
                let font = egui::FontId::proportional(co(12.0));
                p.text(r.center(), egui::Align2::CENTER_CENTER, chu(i), font, if dam { CHU } else { CHU_PHU });
                if ph.clicked() {
                    bam = Some(i);
                }
            }
        });
    bam
}

/// Dòng báo "không có kết quả" vẽ tràn qua các cột của hàng (ô bảng bị cắt theo bề ngang cột).
pub fn bao_khong_thay(ui: &egui::Ui, chu: &str) {
    let r = ui.max_rect();
    ui.ctx().layer_painter(ui.layer_id()).text(egui::pos2(r.left() + 8.0, r.center().y), egui::Align2::LEFT_CENTER, chu, egui::FontId::proportional(co(12.0)), CHU_PHU);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tien_do_ho_so_moc_chi_tien_va_bao_xong_dung_thu_tu() {
        // hồ sơ 0: 3 trang, 1: 2 trang, 2: đã có cache (0 trang cần), 3: 1 trang
        let mut t = TienDoHoSo::moi(4, [0, 0, 0, 1, 1, 3]);
        assert_eq!((t.dang(), t.phan(0)), (Some(0), None), "chưa bắt đầu");
        t.nhan(1);
        t.nhan(1);
        assert_eq!(t.dang(), Some(0), "hồ sơ 1 xong trước nhưng mốc vẫn ở hồ sơ 0");
        assert!(t.lay_vua_xong().is_empty(), "chưa báo hồ sơ 1 khi hồ sơ 0 chưa xong");
        t.nhan(0);
        assert_eq!(t.phan(0), Some(1.0 / 3.0));
        t.nhan(0);
        t.nhan(0);
        assert_eq!(t.lay_vua_xong(), [0, 1], "báo lần lượt, bỏ qua hồ sơ 2 đã có cache");
        assert_eq!(t.dang(), Some(3));
        t.nhan(3);
        assert_eq!((t.dang(), t.lay_vua_xong()), (None, vec![3]));
    }

    #[test]
    fn tim_khong_phan_biet_hoa_thuong() {
        assert!(khop_tim("L3_10_18", ""));
        assert!(khop_tim("L3_10_18", " l3_1 "));
        assert!(!khop_tim("L2_10_18", "L3_1"));
        assert!(khop_tim("Hồ Sơ Đất", "sơ đ"));
        assert!(khop_tim("Hồ Sơ Đất", "ho so dat"), "không dấu");
    }
}
