//! Thanh đáy chung của Trang chủ và mọi màn đầu: trái = dấu Sao Mai (bấm = về Trang chủ; ở Trang chủ thì không
//! bấm được), Site, Email; phải = Tên PC · MAC · IP · Phiên bản. Thông tin máy do cửa sổ chính đặt vào `ctx` mỗi
//! khung hình (`dat_thong_tin`); việc người dùng bấm ("Trang chủ", "Hướng dẫn", link sang chức năng khác) để lại ở
//! `ctx` cho cửa sổ chính lấy bằng `lay_viec` sau khi vẽ.

use eframe::egui::{self, Color32, Rect, Sense, Stroke};

use crate::app::trang_chu::ChonChucNang;
use crate::giao_dien::rh;

/// Cao thanh đáy (cỡ chữ Vừa); chỗ bố cục dùng `cao()` để theo cỡ chữ đang chọn.
pub const CAO: f32 = 34.0;
const VACH: Color32 = rh::VIEN;
const NEN_DANG_O: Color32 = rh::VIEN_NHAT;
const CO_CHU: f32 = 12.5;
/// Mỗi mục đệm 14 hai bên, vạch ngăn ở giữa.
const KHE: f32 = 29.0;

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
    /// Mở hộp Cấu hình (nút ở tấm đầu Trang chủ).
    CauHinh,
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

/// Chữ chân trang: cỡ thường, không đậm.
fn font() -> egui::FontId {
    rh::chu(CO_CHU)
}

/// Cao thanh đáy Red Hat theo cỡ chữ đang chọn (khung đổi chậm hơn chữ).
pub fn cao() -> f32 {
    crate::giao_dien::chu_de::khung(CAO)
}

/// Cao thanh đáy mẫu Cổ điển.
const CAO_CO_DIEN: f32 = 28.0;
const CO_CHU_CO_DIEN: f32 = 11.5;
const NEN_CO_DIEN: Color32 = Color32::from_rgb(0xf3, 0xf4, 0xf6);
const VIEN_CO_DIEN: Color32 = Color32::from_rgb(0xdf, 0xe2, 0xe6);

/// Màu và cỡ chữ của một cụm mục.
#[derive(Clone, Copy)]
struct KieuCum {
    font: fn() -> egui::FontId,
    nhan: Color32,
    gia_tri: Color32,
    lien_ket: Color32,
    vach: Color32,
}

fn font_co_dien() -> egui::FontId {
    rh::chu(CO_CHU_CO_DIEN)
}

const KIEU_RED_HAT: KieuCum = KieuCum { font, nhan: rh::CHU_PHU, gia_tri: rh::CHU, lien_ket: rh::XANH, vach: VACH };
const KIEU_CO_DIEN: KieuCum = KieuCum { font: font_co_dien, nhan: crate::giao_dien::chu_de::MD_CHU_PHU, gia_tri: crate::giao_dien::chu_de::MD_CHU, lien_ket: crate::giao_dien::chu_de::MD_CHU, vach: Color32::from_rgb(0xd1, 0xd5, 0xdb) };

/// Vẽ thanh đáy ở đáy `ui` (tạo panel; phải gọi trước panel giữa). `dang_o` = đang ở Trang chủ.
pub fn ve(ui: &mut egui::Ui, dang_o: bool) {
    let tt = ui.ctx().data(|d| d.get_temp::<ThongTinMay>(id_thong_tin())).unwrap_or_default();
    if crate::giao_dien::chu_de::la_co_dien(ui.ctx()) {
        egui::Panel::bottom("chan_trang").exact_size(crate::giao_dien::chu_de::khung(CAO_CO_DIEN)).show_separator_line(false).frame(egui::Frame::new().fill(NEN_CO_DIEN)).show(ui, |ui| ve_co_dien(ui, &tt));
        return;
    }
    egui::Panel::bottom("chan_trang").exact_size(cao()).show_separator_line(false).frame(egui::Frame::new().fill(rh::NEN)).show(ui, |ui| ve_noi_dung(ui, dang_o, &tt));
}

fn ve_noi_dung(ui: &mut egui::Ui, dang_o: bool, tt: &ThongTinMay) {
    let r = ui.max_rect();
    let mut x = r.left() + 18.0;
    x = nut_trang_chu(ui, r, x, dang_o);
    // Các mục ngăn bằng vạch dọc mảnh: trái = liên hệ (bấm mở web / thư), phải = thông tin máy
    let web = crate::giao_dien::logo_sao_mai::WEBSITE;
    let email = crate::giao_dien::hop_license::EMAIL;
    ve_cum(ui, r, x, false, KIEU_RED_HAT, &[("Site:", web.trim_start_matches("https://").into(), Some(web.into())), ("Email:", email.into(), Some(format!("mailto:{email}")))]);
    ve_cum(ui, r, 0.0, true, KIEU_RED_HAT, &[("Tên PC:", tt.ten_pc.clone(), None), ("MAC:", tt.mac.to_lowercase(), None), ("IP:", tt.ip.clone(), None), ("Phiên bản:", crate::app::tro_giup::PHIEN_BAN.into(), None)]);
}

/// Thanh đáy mẫu Cổ điển: kẻ trên, không có dấu Sao Mai (về Trang chủ đã có ở thanh menu); trái = Website, Email; phải =
/// Tên PC · MAC · IP · Phiên bản.
fn ve_co_dien(ui: &mut egui::Ui, tt: &ThongTinMay) {
    let r = ui.max_rect();
    ui.painter().hline(r.x_range(), r.top() + 0.5, Stroke::new(1.0, VIEN_CO_DIEN));
    let web = crate::giao_dien::logo_sao_mai::WEBSITE;
    let email = crate::giao_dien::hop_license::EMAIL;
    ve_cum(ui, r, r.left() + 16.0, false, KIEU_CO_DIEN, &[("Website:", web.trim_start_matches("https://").into(), Some(web.into())), ("Email:", email.into(), Some(format!("mailto:{email}")))]);
    ve_cum(ui, r, 0.0, true, KIEU_CO_DIEN, &[("Tên PC:", tt.ten_pc.clone(), None), ("MAC:", tt.mac.to_lowercase(), None), ("IP:", tt.ip.clone(), None), ("Phiên bản:", crate::app::tro_giup::PHIEN_BAN.into(), None)]);
}

/// Dấu Sao Mai (bấm = về Trang chủ, không kèm chữ); trả về x của mục kế tiếp.
fn nut_trang_chu(ui: &egui::Ui, r: Rect, x: f32, dang_o: bool) -> f32 {
    let p = ui.painter();
    let dau = crate::giao_dien::logo_sao_mai::kich_dau(16.0);
    let rong = 8.0 + dau.x + 8.0;
    let o = Rect::from_min_size(egui::pos2(x - 8.0, r.center().y - 12.0), egui::vec2(rong, 24.0));
    let ph = ui.interact(o, ui.scope_id().with("cc_trang_chu"), if dang_o { Sense::hover() } else { Sense::click() });
    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, !dang_o, "Trang chủ"));
    if !dang_o && ph.hovered() {
        p.rect_filled(o, 12.0, NEN_DANG_O);
    }
    crate::giao_dien::logo_sao_mai::ve_dau(p, Rect::from_min_size(egui::pos2(x, r.center().y - dau.y / 2.0), dau));
    if !dang_o && ph.on_hover_text("Trang chủ").on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
        dat_viec(ui.ctx(), ViecChung::VeTrangChu);
    }
    x - 8.0 + rong + 10.0
}

/// Cụm mục "nhãn giá trị" ngăn bằng vạch; `tu_phai` = căn mép phải thanh, không thì bắt đầu ở `x_dau`.
fn ve_cum(ui: &egui::Ui, r: Rect, x_dau: f32, tu_phai: bool, kieu: KieuCum, muc: &[(&str, String, Option<String>)]) {
    let p = ui.painter();
    let mut gal: Vec<_> = muc.iter().map(|(nhan, gt, lk)| (p.layout_no_wrap(format!("{nhan} "), (kieu.font)(), kieu.nhan), p.layout_no_wrap(gt.clone(), (kieu.font)(), if lk.is_some() { kieu.lien_ket } else { kieu.gia_tri }))).collect();
    let rong: Vec<f32> = gal.iter().map(|(a, b)| a.size().x + b.size().x).collect();
    let tong = rong.iter().sum::<f32>() + KHE * (muc.len() as f32 - 1.0);
    let mut x = if tu_phai { r.right() - 24.0 - tong } else { x_dau };
    for (i, ((a, b), w)) in gal.drain(..).zip(&rong).enumerate() {
        if i > 0 {
            p.vline(x + 14.0, egui::Rangef::new(r.center().y - 8.0, r.center().y + 8.0), Stroke::new(1.0, kieu.vach));
            x += KHE;
        }
        let y = r.center().y - a.size().y / 2.0;
        let wa = a.size().x;
        let o_gt = Rect::from_min_size(egui::pos2(x + wa, y), b.size());
        p.galley(egui::pos2(x, y), a, kieu.nhan);
        p.galley(o_gt.min, b, Color32::PLACEHOLDER);
        if let Some(url) = &muc[i].2 {
            let ph = ui.interact(o_gt, ui.scope_id().with(("cc_lk", i)), Sense::click());
            ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, &muc[i].1));
            if ph.hovered() {
                p.hline(o_gt.x_range(), o_gt.bottom() - 1.0, Stroke::new(1.0, kieu.lien_ket));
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
