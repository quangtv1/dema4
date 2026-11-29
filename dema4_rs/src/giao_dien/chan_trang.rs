//! Thanh đáy chung của Trang chủ và mọi màn đầu: trái = dấu Sao Mai + "Trang chủ" (ở Trang chủ thì "đang ở đây", không
//! bấm được), Website, Email; phải = Tên PC · MAC · IP · Phiên bản. Thông tin máy do cửa sổ chính đặt vào `ctx` mỗi
//! khung hình (`dat_thong_tin`); việc người dùng bấm ("Trang chủ", "Hướng dẫn", link sang chức năng khác) để lại ở
//! `ctx` cho cửa sổ chính lấy bằng `lay_viec` sau khi vẽ.

use eframe::egui::{self, Color32, Rect, Sense, Stroke};

use crate::app::trang_chu::ChonChucNang;
use crate::giao_dien::chu_de::{HO_FONT_DAM, MD_CHU, MD_CHU_PHU, MD_LINK, MD_NEN_DAY};

/// Cao thanh đáy.
pub const CAO: f32 = 28.0;
const VIEN_TREN: Color32 = Color32::from_rgb(0xdc, 0xdf, 0xe3);
const VACH: Color32 = Color32::from_rgb(0xd5, 0xd8, 0xdc);
const NEN_DANG_O: Color32 = Color32::from_rgb(0xe8, 0xea, 0xed);
const CO_CHU: f32 = 11.5;
const KHE: f32 = 25.0;

/// Thông tin máy hiện ở nửa phải thanh đáy.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ThongTinMay {
    pub ten_pc: String,
    pub mac: String,
    pub ip: String,
}

/// Việc người dùng bấm ở thanh đáy / màn đầu mà cửa sổ chính xử lý.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViecChung {
    VeTrangChu,
    HuongDan,
    MoChucNang(ChonChucNang),
}

fn id_thong_tin() -> egui::Id {
    egui::Id::NULL.with("chan_trang_thong_tin")
}

fn id_viec() -> egui::Id {
    egui::Id::NULL.with("chan_trang_viec")
}

/// Cửa sổ chính gọi mỗi khung hình trước khi vẽ màn. Chưa đặt thì nửa phải thanh đáy để trống.
pub fn dat_thong_tin(ctx: &egui::Context, tt: ThongTinMay) {
    ctx.data_mut(|d| d.insert_temp(id_thong_tin(), tt));
}

pub fn dat_viec(ctx: &egui::Context, viec: ViecChung) {
    ctx.data_mut(|d| d.insert_temp(id_viec(), Some(viec)));
}

/// Cửa sổ chính gọi sau khi vẽ màn; việc đã lấy thì xoá.
pub fn lay_viec(ctx: &egui::Context) -> Option<ViecChung> {
    ctx.data_mut(|d| d.remove_temp::<Option<ViecChung>>(id_viec())).flatten()
}

fn font(dam: bool) -> egui::FontId {
    if dam { egui::FontId::new(CO_CHU, egui::FontFamily::Name(HO_FONT_DAM.into())) } else { egui::FontId::proportional(CO_CHU) }
}

/// Vẽ thanh đáy ở đáy `ui` (tạo panel; phải gọi trước panel giữa). `dang_o` = đang ở Trang chủ.
pub fn ve(ui: &mut egui::Ui, dang_o: bool) {
    let tt = ui.ctx().data(|d| d.get_temp::<ThongTinMay>(id_thong_tin())).unwrap_or_default();
    egui::Panel::bottom("chan_trang").exact_size(CAO).frame(egui::Frame::new().fill(MD_NEN_DAY)).show(ui, |ui| ve_noi_dung(ui, dang_o, &tt));
}

fn ve_noi_dung(ui: &mut egui::Ui, dang_o: bool, tt: &ThongTinMay) {
    let r = ui.max_rect();
    ui.painter().hline(r.x_range(), r.top() + 0.5, Stroke::new(1.0, VIEN_TREN));
    let mut x = r.left() + 14.0;
    x = nut_trang_chu(ui, r, x, dang_o);
    // Các mục ngăn bằng vạch dọc mảnh: trái = liên hệ (bấm mở web / thư), phải = thông tin máy
    let web = crate::giao_dien::logo_sao_mai::WEBSITE;
    let email = crate::giao_dien::hop_license::EMAIL;
    ve_cum(ui, r, x, false, &[("Website:", web.trim_start_matches("https://").into(), Some(web.into())), ("Email:", email.into(), Some(format!("mailto:{email}")))]);
    ve_cum(ui, r, 0.0, true, &[("Tên PC:", tt.ten_pc.clone(), None), ("MAC:", tt.mac.to_lowercase(), None), ("IP:", tt.ip.clone(), None), ("Phiên bản:", crate::app::tro_giup::PHIEN_BAN.into(), None)]);
}

/// Dấu Sao Mai + "Trang chủ"; trả về x của mục kế tiếp (đã gồm vạch ngăn).
fn nut_trang_chu(ui: &egui::Ui, r: Rect, x: f32, dang_o: bool) -> f32 {
    let p = ui.painter();
    let chu = p.layout_no_wrap("Trang chủ".into(), font(false), MD_CHU_PHU);
    let dau = crate::giao_dien::logo_sao_mai::kich_dau(14.0);
    let rong = 6.0 + dau.x + 6.0 + chu.size().x + 8.0;
    let o = Rect::from_min_size(egui::pos2(x - 6.0, r.center().y - 10.0), egui::vec2(rong, 20.0));
    let ph = ui.interact(o, ui.scope_id().with("cc_trang_chu"), if dang_o { Sense::hover() } else { Sense::click() });
    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, !dang_o, "Trang chủ"));
    if dang_o || ph.hovered() {
        p.rect_filled(o, 3.0, NEN_DANG_O);
    }
    crate::giao_dien::logo_sao_mai::ve_dau(p, Rect::from_min_size(egui::pos2(x, r.center().y - dau.y / 2.0), dau));
    let mau = if dang_o { MD_CHU } else { MD_CHU_PHU };
    p.galley(egui::pos2(x + dau.x + 6.0, r.center().y - chu.size().y / 2.0), chu.clone(), mau);
    if !dang_o && ph.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
        dat_viec(ui.ctx(), ViecChung::VeTrangChu);
    }
    let x_het = x - 6.0 + rong;
    p.vline(x_het + 12.0, egui::Rangef::new(r.center().y - 6.0, r.center().y + 6.0), Stroke::new(1.0, VACH));
    x_het + KHE
}

/// Cụm mục "nhãn giá trị" ngăn bằng vạch; `tu_phai` = căn mép phải thanh, không thì bắt đầu ở `x_dau`.
fn ve_cum(ui: &egui::Ui, r: Rect, x_dau: f32, tu_phai: bool, muc: &[(&str, String, Option<String>)]) {
    let p = ui.painter();
    let mut gal: Vec<_> = muc.iter().map(|(nhan, gt, _)| (p.layout_no_wrap(format!("{nhan} "), font(false), MD_CHU_PHU), p.layout_no_wrap(gt.clone(), font(true), MD_CHU))).collect();
    let rong: Vec<f32> = gal.iter().map(|(a, b)| a.size().x + b.size().x).collect();
    let tong = rong.iter().sum::<f32>() + KHE * (muc.len() as f32 - 1.0);
    let mut x = if tu_phai { r.right() - 28.0 - tong } else { x_dau };
    for (i, ((a, b), w)) in gal.drain(..).zip(&rong).enumerate() {
        if i > 0 {
            p.vline(x + 12.0, egui::Rangef::new(r.center().y - 6.0, r.center().y + 6.0), Stroke::new(1.0, VACH));
            x += KHE;
        }
        let y = r.center().y - a.size().y / 2.0;
        let wa = a.size().x;
        let o_gt = Rect::from_min_size(egui::pos2(x + wa, y), b.size());
        p.galley(egui::pos2(x, y), a, MD_CHU_PHU);
        p.galley(o_gt.min, b, MD_CHU);
        if let Some(url) = &muc[i].2 {
            let ph = ui.interact(o_gt, ui.scope_id().with(("cc_lk", i)), Sense::click());
            ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, &muc[i].1));
            if ph.hovered() {
                p.hline(o_gt.x_range(), o_gt.bottom() - 1.0, Stroke::new(1.0, MD_LINK));
            }
            if ph.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                ui.ctx().open_url(egui::OpenUrl::new_tab(url));
            }
        }
        x += w;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::kittest::Queryable;

    fn harness(dang_o: bool) -> egui_kittest::Harness<'static> {
        let mut da_cai = false;
        egui_kittest::Harness::builder().with_size(egui::vec2(900.0, 300.0)).build_ui(move |ui| {
            if !std::mem::replace(&mut da_cai, true) {
                crate::giao_dien::chu_de::cai_giao_dien(ui.ctx());
            }
            dat_thong_tin(ui.ctx(), ThongTinMay { ten_pc: "PC-01".into(), mac: "AA:BB:CC:00:11:22".into(), ip: "10.0.0.5".into() });
            ve(ui, dang_o);
        })
    }

    #[test]
    fn chan_trang_trang_chu_dat_viec_va_trang_thai_dang_o() {
        use egui::accesskit::Role;
        let mut h = harness(false);
        h.run();
        h.get_by_role_and_label(Role::Link, "Trang chủ").click();
        h.run();
        assert_eq!(lay_viec(&h.ctx), Some(ViecChung::VeTrangChu));
        assert_eq!(lay_viec(&h.ctx), None, "lấy một lần là hết");
        // Đang ở Trang chủ: bấm không đặt việc
        let mut h = harness(true);
        h.run();
        h.get_by_role_and_label(Role::Link, "Trang chủ").click();
        h.run();
        assert_eq!(lay_viec(&h.ctx), None);
        // Thông tin hai phía đủ
        assert!(h.get_all_by_label("saomaiso.com").next().is_some());
        h.get_by_label(crate::giao_dien::hop_license::EMAIL);
    }
}

/// Thông tin máy cửa sổ chính đã đặt (tên máy, MAC, IP); `None` khi chưa đặt.
pub fn lay_thong_tin(ctx: &egui::Context) -> Option<ThongTinMay> {
    ctx.data(|d| d.get_temp::<ThongTinMay>(id_thong_tin()))
}
