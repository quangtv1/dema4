//! Khối "Gần đây" ở màn đầu của từng chức năng (chưa mở đầu vào): tối đa 10 thư mục / file mở gần nhất của đúng
//! chức năng đó, một danh sách gộp mới nhất trước; chức năng có cả hai loại thì có bộ lọc Tất cả / Thư mục / File.
//! Dữ liệu là danh sách `gan_day` của cửa sổ chính, đặt vào `ctx` mỗi khung hình (`dat_du_lieu`); việc bấm (mở /
//! bỏ khỏi lịch sử) để lại ở `ctx` cho cửa sổ chính lấy bằng `lay_viec` — màn chức năng chỉ gọi `ve`.

use std::sync::Arc;

use eframe::egui::{self, Color32, Rect, RichText, Sense, Stroke, StrokeKind};

use crate::giao_dien::chu_de::{ChuDam, HO_FONT_DAM, MD_CHU, MD_CHU_PHU, MD_NEN_RE, MD_VIEN, MD_XANH};
use crate::giao_dien::gan_day::{self, dem_loai, dong_cua, loc_loai, ChucNang, DongGan, Loai, MucGanDay, TinhTrang};

const CAO_DONG: f32 = 42.0;
const RONG_LUC: f32 = 84.0;
const RONG_X: f32 = 24.0;
const XANH_TIEN_DO: Color32 = Color32::from_rgb(0x3b, 0x82, 0xf6);
const CAM: Color32 = Color32::from_rgb(0xd9, 0x82, 0x2b);
const VANG_THU_MUC: Color32 = Color32::from_rgb(0xE5, 0xA8, 0x2B);
const NEN_LOC_CHON: Color32 = Color32::from_rgb(0xe8, 0xea, 0xed);

/// Việc người dùng bấm ở khối "Gần đây" (chỉ số trong danh sách chung).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Viec {
    Mo(usize),
    Xoa(usize),
}

/// Bộ lọc loại dòng ở đầu khối.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Loc {
    #[default]
    TatCa,
    ThuMuc,
    File,
}

/// Cách vẽ cột tình trạng của một dòng.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum KieuTinh {
    /// Xong hết, không lỗi: dấu ✓ + chữ, không vẽ thanh.
    Xong,
    /// Có tiến độ mà chưa xong (hoặc xong mà có lỗi): chữ + thanh mảnh, tô cam khi có lỗi.
    TienDo { ty_le: f32, loi: bool },
    Chu,
}

pub fn trang_thai_dong(t: &TinhTrang) -> KieuTinh {
    if t.tong == 0 {
        KieuTinh::Chu
    } else if t.xong >= t.tong && !t.loi {
        KieuTinh::Xong
    } else {
        KieuTinh::TienDo { ty_le: (t.xong as f32 / t.tong as f32).clamp(0.0, 1.0), loi: t.loi }
    }
}

/// Chỉ cần bộ lọc khi chức năng có cả thư mục lẫn file.
pub fn can_bo_loc(n_thu_muc: usize, n_file: usize) -> bool {
    n_thu_muc > 0 && n_file > 0
}

/// Bộ lọc đang nhớ → bộ lọc thực dùng: không cần bộ lọc, hoặc loại đang lọc không còn mục nào, thì về "Tất cả"
/// (không để danh sách rỗng mà không có lối thoát).
pub fn loc_hieu_luc(nho: Loc, n_thu_muc: usize, n_file: usize) -> Loc {
    match nho {
        _ if !can_bo_loc(n_thu_muc, n_file) => Loc::TatCa,
        Loc::ThuMuc if n_thu_muc == 0 => Loc::TatCa,
        Loc::File if n_file == 0 => Loc::TatCa,
        l => l,
    }
}

struct DuLieu {
    ds: Vec<MucGanDay>,
    mat: Vec<bool>,
}

fn id_du_lieu() -> egui::Id {
    egui::Id::NULL.with("lich_su_mo_du_lieu")
}

fn id_viec() -> egui::Id {
    egui::Id::NULL.with("lich_su_mo_viec")
}

fn id_loc(cn: ChucNang) -> egui::Id {
    egui::Id::NULL.with(("lich_su_mo_loc", cn as u8))
}

/// Cửa sổ chính gọi mỗi khung hình trước khi vẽ màn chức năng.
pub fn dat_du_lieu(ctx: &egui::Context, ds: &[MucGanDay], mat: &[bool]) {
    let dl = Arc::new(DuLieu { ds: ds.to_vec(), mat: mat.to_vec() });
    ctx.data_mut(|d| d.insert_temp(id_du_lieu(), dl));
}

/// Cửa sổ chính gọi sau khi vẽ màn chức năng.
pub fn lay_viec(ctx: &egui::Context) -> Option<Viec> {
    ctx.data_mut(|d| d.remove_temp::<Option<Viec>>(id_viec())).flatten()
}

/// Chức năng `cn` có ít nhất một dòng để hiện không.
pub fn co_dong(ctx: &egui::Context, cn: ChucNang) -> bool {
    ctx.data(|d| d.get_temp::<Arc<DuLieu>>(id_du_lieu())).is_some_and(|dl| !dong_cua(&dl.ds, &dl.mat, cn).is_empty())
}

fn font(co: f32, dam: bool) -> egui::FontId {
    if dam { egui::FontId::new(co, egui::FontFamily::Name(HO_FONT_DAM.into())) } else { egui::FontId::proportional(co) }
}

/// Đường viền đứt bao `r` (khung trống, lớp phủ kéo thả).
pub(crate) fn khung_net_dut(p: &egui::Painter, r: Rect, net: Stroke) {
    let duong = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()];
    p.extend(egui::Shape::dashed_line(&duong, net, 5.0, 4.0));
}

/// Vẽ khối trong vùng còn trống của `ui`: tiêu đề + bộ lọc, rồi danh sách (cuộn khi thiếu chỗ) hoặc khung trống.
/// `ten_cn` chỉ để ghi vào câu hướng dẫn khi chưa có dòng nào.
pub fn ve(ui: &mut egui::Ui, cn: ChucNang, ten_cn: &str) {
    let dl = ui.ctx().data(|d| d.get_temp::<Arc<DuLieu>>(id_du_lieu())).unwrap_or_else(|| Arc::new(DuLieu { ds: vec![], mat: vec![] }));
    let dong = dong_cua(&dl.ds, &dl.mat, cn);
    let (n_tm, n_file) = dem_loai(&dong, &dl.ds);
    let nho = ui.ctx().data(|d| d.get_temp::<Loc>(id_loc(cn))).unwrap_or_default();
    let loc = loc_hieu_luc(nho, n_tm, n_file);
    let hien = match loc {
        Loc::TatCa => dong.clone(),
        Loc::ThuMuc => loc_loai(&dong, &dl.ds, Some(Loai::ThuMuc)),
        Loc::File => loc_loai(&dong, &dl.ds, Some(Loai::File)),
    };
    let moi = ve_tieu_de(ui, dong.len(), can_bo_loc(n_tm, n_file).then_some((n_tm, n_file)), loc);
    if let Some(l) = moi {
        ui.ctx().data_mut(|d| d.insert_temp(id_loc(cn), l));
    }
    ui.add_space(6.0);
    if dong.is_empty() {
        ve_trong(ui, ten_cn);
        return;
    }
    let bay_gio = gan_day::bay_gio_ms();
    let cao = ui.available_height().max(CAO_DONG * 2.0);
    egui::ScrollArea::vertical().id_salt(("lich_su_mo_ds", cn as u8)).max_height(cao).auto_shrink([false, true]).show(ui, |ui| {
        for d in &hien {
            if let Some(v) = ve_dong(ui, &dl.ds[d.i], *d, bay_gio) {
                ui.ctx().data_mut(|dt| dt.insert_temp(id_viec(), Some(v)));
            }
        }
    });
}

/// Tiêu đề "Gần đây" + số mục + bộ lọc (khi `bo_loc = Some((số thư mục, số file))`). Trả về bộ lọc vừa được bấm.
fn ve_tieu_de(ui: &mut egui::Ui, n: usize, bo_loc: Option<(usize, usize)>, loc: Loc) -> Option<Loc> {
    let mut chon = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        ui.label(RichText::new("Gần đây").size(14.5).color(MD_CHU).dam());
        if n > 0 {
            ui.label(RichText::new(format!("{n} mục · bấm một dòng để làm tiếp")).size(12.0).color(MD_CHU_PHU));
        }
        if let Some((n_tm, n_file)) = bo_loc {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                // Thêm từ phải sang trái: File, Thư mục, Tất cả
                for (l, ten, so) in [(Loc::File, "File", n_file), (Loc::ThuMuc, "Thư mục", n_tm), (Loc::TatCa, "Tất cả", n_tm + n_file)] {
                    if nut_loc(ui, format!("{ten} {so}"), l == loc, l == Loc::TatCa) {
                        chon = Some(l);
                    }
                }
            });
        }
    });
    chon
}

fn nut_loc(ui: &mut egui::Ui, chu: String, chon: bool, dau: bool) -> bool {
    let g = ui.painter().layout_no_wrap(chu.clone(), font(12.0, chon), MD_CHU);
    let (r, ph) = ui.allocate_exact_size(egui::vec2(g.size().x + 20.0, 26.0), Sense::click());
    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &chu));
    let p = ui.painter();
    if chon {
        p.rect_filled(r, 0.0, NEN_LOC_CHON);
    } else if ph.hovered() {
        p.rect_filled(r, 0.0, MD_NEN_RE);
    }
    let net = Stroke::new(1.0, MD_VIEN);
    p.hline(r.x_range(), r.top() + 0.5, net);
    p.hline(r.x_range(), r.bottom() - 0.5, net);
    if dau {
        p.vline(r.left() + 0.5, r.y_range(), net);
    }
    p.vline(r.right() - 0.5, r.y_range(), net);
    p.galley(egui::pos2(r.center().x - g.size().x / 2.0, r.center().y - g.size().y / 2.0), g, MD_CHU);
    if ph.has_focus() {
        p.rect_stroke(r, 2.0, Stroke::new(2.0, MD_XANH), StrokeKind::Inside);
    }
    ph.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// Chưa có dòng nào: khung viền đứt, đồng hồ, câu hướng dẫn.
fn ve_trong(ui: &mut egui::Ui, ten_cn: &str) {
    let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 150.0), Sense::hover());
    khung_net_dut(ui.painter(), r, Stroke::new(1.0, Color32::from_rgb(0xc9, 0xcc, 0xd1)));
    crate::giao_dien::icon_svg::ve(ui, Rect::from_center_size(egui::pos2(r.center().x, r.top() + 36.0), egui::vec2(28.0, 28.0)), "dong_ho", Some(Color32::from_rgb(0x9c, 0xa3, 0xaf)));
    let tieu = Rect::from_center_size(egui::pos2(r.center().x, r.top() + 76.0), egui::vec2(r.width() - 24.0, 20.0));
    ui.put(tieu, egui::Label::new(RichText::new("Chưa có thư mục hay file nào").size(13.5).color(MD_CHU).dam()));
    let phu = Rect::from_center_size(egui::pos2(r.center().x, r.top() + 102.0), egui::vec2(r.width() - 24.0, 36.0));
    ui.put(phu, egui::Label::new(RichText::new(format!("Thư mục, file bạn mở ở {ten_cn} sẽ hiện ở đây (tối đa 10 mục gần nhất).")).size(12.0).color(MD_CHU_PHU)));
}

fn ve_dong(ui: &mut egui::Ui, m: &MucGanDay, d: DongGan, bay_gio: u64) -> Option<Viec> {
    let (r, ph) = ui.allocate_exact_size(egui::vec2(ui.available_width(), CAO_DONG), Sense::click());
    let ten_day_du = m.ten();
    ph.widget_info(|| {
        let nhan = if d.mat { format!("{ten_day_du} — Không còn trên máy") } else { ten_day_du.clone() };
        egui::WidgetInfo::labeled(egui::Role::Button, !d.mat, nhan)
    });
    let p = ui.painter().clone();
    let re = ph.hovered() && !d.mat;
    if re {
        p.rect_filled(r, 5.0, MD_NEN_RE);
    }
    let mo = |c: Color32| if d.mat { c.gamma_multiply(0.45) } else { c };
    let mut x = r.left() + 6.0;
    ve_bieu_tuong(&p, Rect::from_center_size(egui::pos2(x + 11.0, r.center().y), egui::vec2(22.0, 22.0)), m, mo);
    x += 22.0 + 10.0;
    let rong_tinh = (r.width() * 0.3).clamp(120.0, 220.0);
    let rong_ten = (r.right() - x - 6.0 - rong_tinh - RONG_LUC - RONG_X - 3.0 * 8.0).max(60.0);
    let mau_ten = mo(if re { crate::giao_dien::chu_de::XANH_COBALT } else { MD_CHU });
    let ten = crate::app::trang_chu::cat(&p, &ten_day_du, font(13.0, true), mau_ten, rong_ten, false);
    let duong = crate::app::trang_chu::cat(&p, &m.duong_dan, font(11.0, false), mo(MD_CHU_PHU), rong_ten, true);
    let cao_ten = ten.size().y;
    let y_ten = r.center().y - (cao_ten + 1.0 + duong.size().y) / 2.0;
    p.galley(egui::pos2(x, y_ten), ten, mau_ten);
    p.galley(egui::pos2(x, y_ten + cao_ten + 1.0), duong, mo(MD_CHU_PHU));
    x += rong_ten + 8.0;
    ve_tinh_trang(ui, &p, egui::pos2(x, r.center().y), rong_tinh, m, d.mat, &mo);
    x += rong_tinh + 8.0;
    let luc = p.layout_no_wrap(gan_day::thoi_gian_tuong_doi(m.luc, bay_gio), font(11.5, false), mo(MD_CHU_PHU));
    p.galley(egui::pos2(x + RONG_LUC - luc.size().x, r.center().y - luc.size().y / 2.0), luc, Color32::PLACEHOLDER);
    x += RONG_LUC + 8.0;
    // ✕ chỉ hiện khi rê / focus dòng; tạo sau dòng nên nhận bấm trước dòng
    let o_x = Rect::from_center_size(egui::pos2(x + RONG_X / 2.0, r.center().y), egui::vec2(RONG_X, RONG_X));
    let px = ui.interact(o_x, ph.id.with("xoa"), Sense::click());
    px.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Bỏ {ten_day_du} khỏi lịch sử")));
    if ph.hovered() || ph.has_focus() || px.hovered() || px.has_focus() {
        if px.hovered() {
            p.rect_filled(o_x, 3.0, Color32::from_rgb(0xDD, 0xE3, 0xEA));
        }
        let net = Stroke::new(1.4, if px.hovered() { MD_CHU } else { Color32::from_gray(0x88) });
        let (c, k) = (o_x.center(), 4.0);
        p.line_segment([c + egui::vec2(-k, -k), c + egui::vec2(k, k)], net);
        p.line_segment([c + egui::vec2(k, -k), c + egui::vec2(-k, k)], net);
    }
    if ph.has_focus() {
        p.rect_stroke(r, 4.0, Stroke::new(2.0, MD_XANH), StrokeKind::Inside);
    }
    if px.on_hover_text("Bỏ khỏi lịch sử").clicked() {
        Some(Viec::Xoa(d.i))
    } else if d.mat {
        ph.on_hover_text("Không còn trên máy");
        None
    } else if ph.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(&m.duong_dan).clicked() {
        Some(Viec::Mo(d.i))
    } else {
        None
    }
}

/// Cột tình trạng, căn giữa theo dòng ở `goc` (trái, giữa dọc).
fn ve_tinh_trang(ui: &egui::Ui, p: &egui::Painter, goc: egui::Pos2, rong: f32, m: &MucGanDay, mat: bool, mo: &dyn Fn(Color32) -> Color32) {
    if mat {
        let mut job = egui::text::LayoutJob::default();
        job.append("Không còn trên máy", 0.0, egui::TextFormat { font_id: font(12.0, false), color: mo(MD_CHU_PHU), italics: true, ..Default::default() });
        let g = p.layout_job(job);
        p.galley(egui::pos2(goc.x, goc.y - g.size().y / 2.0), g, Color32::PLACEHOLDER);
        return;
    }
    let chu_xam = mo(Color32::from_gray(0x33));
    let chu = |rong_chu: f32| crate::app::trang_chu::cat(p, m.tinh.chu.trim(), font(12.0, false), chu_xam, rong_chu, false);
    match trang_thai_dong(&m.tinh) {
        KieuTinh::Xong => {
            ve_xong(ui, goc, rong, &chu);
        }
        KieuTinh::TienDo { ty_le, loi } => {
            let g = chu(rong);
            let cao = g.size().y + 5.0 + 3.0;
            let y = goc.y - cao / 2.0;
            let hg = g.size().y;
            p.galley(egui::pos2(goc.x, y), g, chu_xam);
            let thanh = Rect::from_min_size(egui::pos2(goc.x, y + hg + 5.0), egui::vec2(rong.min(220.0), 3.0));
            p.rect_filled(thanh, 1.5, Color32::from_rgb(0xe6, 0xe9, 0xed));
            if ty_le > 0.0 {
                p.rect_filled(Rect::from_min_size(thanh.min, egui::vec2(thanh.width() * ty_le, 3.0)), 1.5, if loi { CAM } else { XANH_TIEN_DO });
            }
        }
        KieuTinh::Chu => {
            let g = chu(rong);
            p.galley(egui::pos2(goc.x, goc.y - g.size().y / 2.0), g, chu_xam);
        }
    }
}

fn ve_xong(ui: &egui::Ui, goc: egui::Pos2, rong: f32, chu: &dyn Fn(f32) -> Arc<egui::Galley>) {
    crate::giao_dien::icon_svg::ve(ui, Rect::from_center_size(egui::pos2(goc.x + 7.0, goc.y), egui::vec2(14.0, 14.0)), "tt_xong", None);
    let g = chu((rong - 22.0).max(40.0));
    ui.painter().galley(egui::pos2(goc.x + 22.0, goc.y - g.size().y / 2.0), g, Color32::from_gray(0x33));
}

/// Thư mục: hình thư mục vàng; file: tờ giấy gập góc kèm đuôi file (PDF, XLSX…).
fn ve_bieu_tuong(p: &egui::Painter, o: Rect, m: &MucGanDay, mo: impl Fn(Color32) -> Color32) {
    match m.loai() {
        Loai::ThuMuc => {
            let mau = mo(VANG_THU_MUC);
            let tho = Rect::from_min_size(o.left_top() + egui::vec2(1.0, 3.0), egui::vec2(9.0, 4.0));
            p.rect_filled(tho, 1.5, mau);
            p.rect_filled(Rect::from_min_max(o.left_top() + egui::vec2(1.0, 6.0), o.right_bottom() - egui::vec2(1.0, 3.0)), 2.0, mau);
        }
        Loai::File => {
            let duoi = std::path::Path::new(m.duong_dan.trim()).extension().map_or_else(String::new, |e| e.to_string_lossy().to_uppercase());
            ve_to_giay(p, o, &duoi, Color32::from_rgb(0xC0, 0x39, 0x2B), mo);
        }
    }
}

/// Tờ giấy trắng viền xám kèm đuôi file (≤ 4 chữ) bằng màu `mau_duoi`.
pub(crate) fn ve_to_giay(p: &egui::Painter, o: Rect, duoi: &str, mau_duoi: Color32, mo: impl Fn(Color32) -> Color32) {
    let giay = Rect::from_min_max(o.left_top() + egui::vec2(3.0, 1.0), o.right_bottom() - egui::vec2(3.0, 1.0));
    p.rect(giay, 2.0, mo(Color32::WHITE), Stroke::new(1.2, mo(Color32::from_rgb(0x8A, 0x93, 0xA0))), StrokeKind::Inside);
    let duoi: String = duoi.chars().take(4).collect();
    p.text(giay.center() + egui::vec2(0.0, 2.0), egui::Align2::CENTER_CENTER, duoi, egui::FontId::proportional(6.5), mo(mau_duoi));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(chu: &str, xong: u32, tong: u32, loi: bool) -> TinhTrang {
        TinhTrang { chu: chu.into(), xong, tong, loi }
    }

    #[test]
    fn trang_thai_dong_xong_tien_do_chu_va_bien() {
        assert_eq!(trang_thai_dong(&t("18 file", 0, 0, false)), KieuTinh::Chu, "tong = 0: chỉ chữ");
        assert_eq!(trang_thai_dong(&t("", 64, 64, false)), KieuTinh::Xong);
        assert_eq!(trang_thai_dong(&t("", 9, 3, false)), KieuTinh::Xong, "xong > tong vẫn là xong");
        assert_eq!(trang_thai_dong(&t("", 5, 7, false)), KieuTinh::TienDo { ty_le: 5.0 / 7.0, loi: false });
        assert_eq!(trang_thai_dong(&t("", 5, 7, true)), KieuTinh::TienDo { ty_le: 5.0 / 7.0, loi: true });
        assert_eq!(trang_thai_dong(&t("", 7, 7, true)), KieuTinh::TienDo { ty_le: 1.0, loi: true }, "xong hết mà có lỗi: vẫn vẽ thanh cam");
        assert_eq!(trang_thai_dong(&t("", 0, 4, false)), KieuTinh::TienDo { ty_le: 0.0, loi: false });
    }

    #[test]
    fn bo_loc_chi_khi_co_ca_hai_loai_va_ve_tat_ca_khi_loai_rong() {
        assert!(can_bo_loc(3, 2));
        assert!(!can_bo_loc(3, 0) && !can_bo_loc(0, 2) && !can_bo_loc(0, 0));
        assert_eq!(loc_hieu_luc(Loc::File, 4, 3), Loc::File);
        assert_eq!(loc_hieu_luc(Loc::ThuMuc, 4, 3), Loc::ThuMuc);
        assert_eq!(loc_hieu_luc(Loc::File, 4, 0), Loc::TatCa, "nhớ File mà không còn file");
        assert_eq!(loc_hieu_luc(Loc::ThuMuc, 0, 3), Loc::TatCa);
        assert_eq!(loc_hieu_luc(Loc::File, 0, 0), Loc::TatCa);
        assert_eq!(loc_hieu_luc(Loc::TatCa, 4, 3), Loc::TatCa);
    }
}
