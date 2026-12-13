//! Hộp của nút hành động chính (Tách, Thực hiện, Đếm, Sinh mục lục…) ở màn làm việc kiểu Red Hat: xác nhận → đang chạy
//! → xong. Ba trạng thái dùng chung một hàm `hop` (tấm trắng bo 20 của `rh::hop`, chân hộp có nút viên thuốc); mỗi chức
//! năng truyền thân hộp bằng `kv` (bảng khoá – giá trị), `bao` (ô báo màu) và `tien_do` (phần trăm + thanh).
//!
//! Chữ trong `kv` và `bao` hiểu dấu `*` bao quanh đoạn cần đậm: `"giữ *69* · bỏ *17*"`.

use eframe::egui::{self, text::LayoutJob, Color32, Margin, Rect, RichText, Sense, Stroke, StrokeKind, TextFormat};

use crate::giao_dien::chu_de::khung;
use crate::giao_dien::icon_svg;
use crate::giao_dien::rh::{self, KieuNut};

/// Rộng chuẩn của hộp.
pub(crate) const RONG_HOP: f32 = 560.0;

/// Kiểu nút ở chân hộp (`Do` = viền đỏ chữ đỏ: Dừng, việc không hoàn tác được).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum KieuNutHop {
    Chinh,
    VienXanh,
    Vien,
    Do,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct NutHop<'a> {
    pub nhan: &'a str,
    pub icon: Option<&'a str>,
    pub kieu: KieuNutHop,
}

impl<'a> NutHop<'a> {
    pub(crate) fn moi(nhan: &'a str, kieu: KieuNutHop) -> Self {
        Self { nhan, icon: None, kieu }
    }

    pub(crate) fn icon(mut self, khoa: &'a str) -> Self {
        self.icon = Some(khoa);
        self
    }
}

/// Điều người dùng chọn trên hộp.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum KetQuaHop {
    /// Nút thứ `i` (theo thứ tự trái → phải đã truyền vào).
    Nut(usize),
    /// ✕ hoặc Esc.
    Dong,
}

/// Mức nhấn của ô báo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum KieuBao {
    Vang,
    Do,
    Xanh,
}

const fn rgb(c: u32) -> Color32 {
    Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

/// Vẽ hộp: `than` là phần thân; `ghi_chu` (có thể rỗng) là chữ nhỏ bên trái chân hộp; `nut` liệt kê từ trái sang phải.
pub(crate) fn hop(ctx: &egui::Context, id: &'static str, tieu_de: &str, than: impl FnOnce(&mut egui::Ui), ghi_chu: &str, nut: &[NutHop]) -> Option<KetQuaHop> {
    hop_chung(ctx, id, tieu_de, than, ghi_chu, nut, true)
}

/// Như `hop` nhưng không chặn app: bấm ra ngoài (menu, chức năng khác…) thì hộp đóng và cú bấm vẫn có tác dụng.
/// Dùng cho hộp chỉ để xem (kết quả sau khi chạy xong), không dùng cho hộp cần trả lời.
pub(crate) fn hop_noi(ctx: &egui::Context, id: &'static str, tieu_de: &str, than: impl FnOnce(&mut egui::Ui), ghi_chu: &str, nut: &[NutHop]) -> Option<KetQuaHop> {
    hop_chung(ctx, id, tieu_de, than, ghi_chu, nut, false)
}

fn hop_chung(ctx: &egui::Context, id: &'static str, tieu_de: &str, than: impl FnOnce(&mut egui::Ui), ghi_chu: &str, nut: &[NutHop], chan: bool) -> Option<KetQuaHop> {
    let mut dong = false;
    let mut bam = None;
    let ve = |ui: &mut egui::Ui| {
        egui::Frame::new().inner_margin(Margin { left: 24, right: 24, top: 0, bottom: 18 }).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 12.0;
            than(ui);
        });
        rh::chan_hop(
            ui,
            |ui| {
                if !ghi_chu.is_empty() {
                    ui.label(RichText::new(ghi_chu).font(rh::chu(12.5)).color(rh::CHU_PHU));
                }
            },
            |ui| {
                for (i, n) in nut.iter().enumerate().rev() {
                    let phan_hoi = match n.kieu {
                        KieuNutHop::Chinh => rh::nut_xep(ui, n.nhan, n.icon, KieuNut::Chinh, true, 32.0),
                        KieuNutHop::VienXanh => rh::nut_xep(ui, n.nhan, n.icon, KieuNut::VienXanh, true, 32.0),
                        KieuNutHop::Vien => rh::nut_xep(ui, n.nhan, n.icon, KieuNut::Vien, true, 32.0),
                        KieuNutHop::Do => nut_do(ui, n.nhan, n.icon, true, 32.0),
                    };
                    if phan_hoi.clicked() {
                        bam = Some(i);
                    }
                }
            },
        );
    };
    let ngoai = if chan { rh::hop(ctx, id, egui::vec2(RONG_HOP, 0.0), tieu_de, &mut dong, ve).should_close() } else { rh::hop_noi(ctx, id, egui::vec2(RONG_HOP, 0.0), tieu_de, &mut dong, ve).1 };
    if let Some(i) = bam {
        return Some(KetQuaHop::Nut(i));
    }
    (dong || ngoai).then_some(KetQuaHop::Dong)
}

/// Nút viên thuốc viền đỏ chữ đỏ (rê chuột: nền đỏ nhạt), tự cấp chỗ trong bố cục.
pub(crate) fn nut_do(ui: &mut egui::Ui, nhan: &str, icon: Option<&str>, bat: bool, cao: f32) -> egui::Response {
    let cao = rh::cao(ui.ctx(), cao);
    let f = rh::chu(13.0);
    let rong = rh::rong_nut(ui.painter(), nhan, &f, icon.map(|_| 15.0), 14.0);
    let (r, _) = ui.allocate_exact_size(egui::vec2(rong, cao), Sense::hover());
    let ph = ui.interact(r, ui.next_auto_id().with(("hop_nut_do", nhan)), if bat { Sense::click() } else { Sense::hover() });
    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, bat, nhan));
    let mo = |c: Color32| if bat { c } else { rh::tron(c, Color32::WHITE, 0.45) };
    let nen = if bat && ph.hovered() { rgb(0xfce3e3) } else { Color32::WHITE };
    let p = ui.painter();
    p.rect(r, cao / 2.0, mo(nen), Stroke::new(1.0, mo(rh::DO)), StrokeKind::Inside);
    let g = p.layout_no_wrap(nhan.into(), f, mo(rh::DO));
    let rong_noi_dung = g.size().x + icon.map_or(0.0, |_| 15.0 + 8.0);
    let mut x = r.center().x - rong_noi_dung / 2.0;
    if let Some(khoa) = icon {
        icon_svg::ve_net(ui, Rect::from_center_size(egui::pos2(x + 7.5, r.center().y), egui::vec2(15.0, 15.0)), khoa, Some(mo(rh::DO)), 1.7);
        x += 23.0;
    }
    ui.painter().galley(egui::pos2(x, r.center().y - g.size().y / 2.0), g, mo(rh::DO));
    if ph.has_focus() {
        ui.painter().rect_stroke(r.expand(2.0), cao / 2.0 + 2.0, Stroke::new(2.0, rh::XANH), StrokeKind::Outside);
    }
    if bat { ph.on_hover_cursor(egui::CursorIcon::PointingHand) } else { ph }
}

/// Chữ có dấu `*` quanh đoạn đậm → một `LayoutJob` (cỡ `co`, màu `mau`, tự xuống dòng ở bề ngang còn lại).
fn chu_dam_nhat(chu: &str, co: f32, mau: Color32) -> LayoutJob {
    let mut job = LayoutJob::default();
    for (i, doan) in chu.split('*').enumerate() {
        if doan.is_empty() {
            continue;
        }
        let font = if i % 2 == 1 { rh::dam(co) } else { rh::chu(co) };
        job.append(doan, 0.0, TextFormat { font_id: font, color: mau, ..Default::default() });
    }
    job
}

/// Một đoạn chữ thường của thân hộp (hiểu dấu `*`).
pub(crate) fn doan(ui: &mut egui::Ui, chu: &str) {
    ui.add(egui::Label::new(chu_dam_nhat(chu, 13.5, rh::CHU)).wrap());
}

/// Ghi chú nhỏ màu xám dưới thân hộp.
pub(crate) fn ghi_chu(ui: &mut egui::Ui, chu: &str, mau: Color32) {
    ui.add(egui::Label::new(chu_dam_nhat(chu, 12.5, mau)).wrap());
}

/// Ô báo bo 12: vàng (cần chú ý), đỏ (nguy hiểm / lỗi), xanh lá (đã ổn).
pub(crate) fn bao(ui: &mut egui::Ui, kieu: KieuBao, chu: &str) {
    let (nen, mau) = match kieu {
        KieuBao::Vang => (rgb(0xfff4cc), rgb(0x73480b)),
        KieuBao::Do => (rgb(0xfce3e3), rgb(0xa30000)),
        KieuBao::Xanh => (rgb(0xe9f7df), rgb(0x3d7317)),
    };
    egui::Frame::new().fill(nen).corner_radius(12).inner_margin(Margin::symmetric(14, 11)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.add(egui::Label::new(chu_dam_nhat(chu, 13.5, mau)).wrap());
    });
}

/// Bảng khoá – giá trị trong khung bo 12, hàng cách nhau bằng đường kẻ nhạt. Cột khoá rộng 150.
pub(crate) fn kv(ui: &mut egui::Ui, hang: &[(&str, String)]) {
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        let goc = ui.cursor().min;
        let mut duoi = goc.y;
        let mut kes = Vec::new();
        for (i, (khoa, gia_tri)) in hang.iter().enumerate() {
            let phan_hoi = egui::Frame::new().inner_margin(Margin::symmetric(14, 9)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing = egui::vec2(12.0, 0.0);
                ui.horizontal_top(|ui| {
                    ui.allocate_ui(egui::vec2(khung(150.0), 0.0), |ui| {
                        ui.set_width(khung(150.0));
                        ui.label(RichText::new(*khoa).font(rh::chu(13.5)).color(rh::CHU_PHU));
                    });
                    ui.add(egui::Label::new(chu_dam_nhat(gia_tri, 13.5, rh::CHU)).wrap());
                });
            });
            if i > 0 {
                kes.push(phan_hoi.response.rect.top());
            }
            duoi = phan_hoi.response.rect.bottom();
        }
        let khung = Rect::from_min_max(goc, egui::pos2(goc.x + ui.available_width().max(0.0), duoi));
        let p = ui.painter();
        for y in kes {
            p.hline(khung.x_range(), y, Stroke::new(1.0, rh::VIEN_NHAT));
        }
        p.rect_stroke(khung, 12.0, Stroke::new(1.0, rh::VIEN_NHAT), StrokeKind::Inside);
    });
}

/// Trạng thái đang chạy: phần trăm lớn bên trái, `so_phu` (vd "3/15 văn bản") bên phải, thanh 10 px màu `mau`, rồi tên việc
/// đang làm (cắt đầu cho vừa).
pub(crate) fn tien_do(ui: &mut egui::Ui, phan: f32, mau: Color32, so_phu: &str, dang_lam: &str) {
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        let phan = phan.clamp(0.0, 1.0);
        let rong = ui.available_width();
        let (hang, _) = ui.allocate_exact_size(egui::vec2(rong, khung(34.0)), Sense::hover());
        let p = ui.painter();
        p.text(egui::pos2(hang.left(), hang.bottom() - 2.0), egui::Align2::LEFT_BOTTOM, format!("{}%", (phan * 100.0).floor() as u32), rh::dam(26.0), rh::CHU);
        p.text(egui::pos2(hang.right(), hang.bottom() - 4.0), egui::Align2::RIGHT_BOTTOM, so_phu, rh::chu(12.5), rh::CHU_PHU);
        ui.add_space(6.0);
        let (thanh, _) = ui.allocate_exact_size(egui::vec2(rong, 10.0), Sense::hover());
        let p = ui.painter();
        p.rect_filled(thanh, 5.0, rh::VIEN_NHAT);
        if phan > 0.0 {
            p.rect_filled(Rect::from_min_size(thanh.min, egui::vec2((thanh.width() * phan).max(10.0), thanh.height())), 5.0, mau);
        }
        ui.add_space(8.0);
        let (dong, _) = ui.allocate_exact_size(egui::vec2(rong, khung(18.0)), Sense::hover());
        let g = rh::cat(ui.painter(), dang_lam, rh::chu(12.5), rh::CHU_PHU, rong, true);
        ui.painter().galley(egui::pos2(dong.left(), dong.center().y - g.size().y / 2.0), g, rh::CHU_PHU);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dau_sao_tach_doan_dam() {
        let job = chu_dam_nhat("giữ *69* · bỏ *17*", 13.0, Color32::BLACK);
        let so_doan_dam = job.sections.iter().filter(|s| s.format.font_id == rh::dam(13.0)).count();
        assert_eq!(job.text, "giữ 69 · bỏ 17");
        assert_eq!(so_doan_dam, 2);
    }
}
