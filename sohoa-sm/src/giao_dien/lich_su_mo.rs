//! Khối "Gần đây" ở màn đầu của từng chức năng (chưa mở đầu vào): tối đa 10 thư mục / file mở gần nhất của đúng
//! chức năng đó, một danh sách gộp mới nhất trước; chức năng có cả hai loại thì có bộ lọc Tất cả / Thư mục / File.
//! Dữ liệu là danh sách `gan_day` của cửa sổ chính, đặt vào `ctx` mỗi khung hình (`dat_du_lieu`); việc bấm (mở /
//! bỏ khỏi lịch sử) để lại ở `ctx` cho cửa sổ chính lấy bằng `lay_viec` — màn chức năng chỉ gọi `ve`.

use std::sync::Arc;

use eframe::egui::{self, Color32, Rect, RichText, Sense, Stroke, StrokeKind};

use crate::giao_dien::rh;
use crate::giao_dien::gan_day::{self, dem_loai, dong_cua, loc_loai, ChucNang, DongGan, Loai, MucGanDay, TinhTrang};

const CAO_DONG: f32 = 51.0;
const RONG_X: f32 = 26.0;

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

/// Đường viền đứt bao `r` (khung trống, lớp phủ kéo thả).
pub(crate) fn khung_net_dut(p: &egui::Painter, r: Rect, net: Stroke) {
    let duong = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()];
    p.extend(egui::Shape::dashed_line(&duong, net, 5.0, 4.0));
}

/// Vẽ khối trong vùng còn trống của `ui`: tiêu đề + số mục + bộ lọc, rồi danh sách (cuộn khi thiếu chỗ) hoặc khung
/// trống. `ten_cn` chỉ để ghi vào câu hướng dẫn khi chưa có dòng nào. `tieu` đổi tiêu đề (`None` = "Gần đây"). `mau` =
/// màu riêng của chức năng (ô icon của dòng đang rê chuột).
pub fn ve(ui: &mut egui::Ui, cn: ChucNang, ten_cn: &str, tieu: Option<(&'static str, &'static str)>, mau: rh::Mau) {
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
    let moi = ve_tieu_de(ui, dong.len(), can_bo_loc(n_tm, n_file).then_some((n_tm, n_file)), loc, tieu.map_or("Gần đây", |t| t.0));
    if let Some(l) = moi {
        ui.ctx().data_mut(|d| d.insert_temp(id_loc(cn), l));
    }
    if dong.is_empty() {
        ve_trong(ui, ten_cn);
        return;
    }
    let bay_gio = gan_day::bay_gio_ms();
    let cao = ui.available_height().max(CAO_DONG * 2.0);
    egui::ScrollArea::vertical().id_salt(("lich_su_mo_ds", cn as u8)).max_height(cao).auto_shrink([false, true]).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        for d in &hien {
            if let Some(v) = ve_dong(ui, &dl.ds[d.i], *d, bay_gio, mau) {
                ui.ctx().data_mut(|dt| dt.insert_temp(id_viec(), Some(v)));
            }
        }
    });
}

/// Tiêu đề (cỡ 16) + số mục trong viên xám + bộ lọc dạng viên ở bên phải (khi `bo_loc = Some((số thư mục, số file))`).
/// Chiếm 36 điểm chiều cao. Trả về bộ lọc vừa được bấm.
fn ve_tieu_de(ui: &mut egui::Ui, n: usize, bo_loc: Option<(usize, usize)>, loc: Loc, tieu: &str) -> Option<Loc> {
    let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 36.0), Sense::hover());
    crate::giao_dien::man_dau::tieu_de_khoi(ui, r.min, tieu, (n > 0).then_some(n));
    let mut chon = None;
    if let Some((n_tm, n_file)) = bo_loc {
        // Từ phải sang trái: File, Thư mục, Tất cả
        let mut x = r.right();
        for (l, ten, so) in [(Loc::File, "File", n_file), (Loc::ThuMuc, "Thư mục", n_tm), (Loc::TatCa, "Tất cả", n_tm + n_file)] {
            let chu = format!("{ten} {so}");
            let f = rh::chu(12.5);
            let w = rh::rong_nut(ui.painter(), &chu, &f, None, 12.0);
            let o = Rect::from_min_size(egui::pos2(x - w, r.top() - 1.0), egui::vec2(w, 26.0));
            x = o.left() - 6.0;
            let kieu = if l == loc { rh::KieuNut::VienXanh } else { rh::KieuNut::Vien };
            if rh::nut(ui, o, ui.scope_id().with(("lsm_loc", l as u8)), &chu, None, f, kieu, true).clicked() {
                chon = Some(l);
            }
        }
    }
    chon
}

/// Chưa có dòng nào: khung viền đứt bo 12, đồng hồ, câu hướng dẫn.
fn ve_trong(ui: &mut egui::Ui, ten_cn: &str) {
    let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 150.0), Sense::hover());
    rh::vien_dut(ui.painter(), r.shrink(0.5), 12.0, Stroke::new(1.0, rh::VIEN), 5.0, 4.0);
    crate::giao_dien::icon_svg::ve(ui, Rect::from_center_size(egui::pos2(r.center().x, r.top() + 36.0), egui::vec2(28.0, 28.0)), "dong_ho", Some(rh::CHU_MO));
    let tieu = Rect::from_center_size(egui::pos2(r.center().x, r.top() + 76.0), egui::vec2(r.width() - 24.0, 22.0));
    ui.put(tieu, egui::Label::new(RichText::new("Chưa có thư mục hay file nào").font(rh::dam(14.5)).color(rh::CHU)));
    let phu = Rect::from_center_size(egui::pos2(r.center().x, r.top() + 104.0), egui::vec2(r.width() - 24.0, 38.0));
    ui.put(phu, egui::Label::new(RichText::new(format!("Thư mục, file bạn mở ở {ten_cn} sẽ hiện ở đây (tối đa 10 mục gần nhất).")).font(rh::chu(13.0)).color(rh::CHU_PHU)));
}

/// 1 dòng: ô icon 34 bo 10 (thư mục / file), tên + dòng nhỏ "đường dẫn · thời gian", nhãn tình trạng bên phải, ✕ khi rê.
fn ve_dong(ui: &mut egui::Ui, m: &MucGanDay, d: DongGan, bay_gio: u64, mau: rh::Mau) -> Option<Viec> {
    let (r, ph) = ui.allocate_exact_size(egui::vec2(ui.available_width(), CAO_DONG), Sense::click());
    let ten_day_du = m.ten();
    ph.widget_info(|| {
        let nhan = if d.mat { format!("{ten_day_du} — Không còn trên máy") } else { ten_day_du.clone() };
        egui::WidgetInfo::labeled(egui::Role::Button, !d.mat, nhan)
    });
    let p = ui.painter().clone();
    let re = ph.hovered() && !d.mat;
    if re {
        p.rect_filled(r, 10.0, rh::XAM);
    }
    let mo = |c: Color32| if d.mat { rh::tron(c, Color32::WHITE, 0.5) } else { c };
    let o_icon = Rect::from_min_size(egui::pos2(r.left() + 12.0, r.center().y - 17.0), egui::vec2(34.0, 34.0));
    let (nen_icon, net_icon) = if re { (mau.n, mau.m) } else { (if ph.hovered() { Color32::WHITE } else { rh::XAM }, mo(rh::CHU_VUA)) };
    p.rect_filled(o_icon, 10.0, nen_icon);
    let khoa = if m.loai() == Loai::File { "rh_file" } else { "rh_thu_muc" };
    crate::giao_dien::icon_svg::ve_net(ui, Rect::from_center_size(o_icon.center(), egui::vec2(17.0, 17.0)), khoa, Some(net_icon), 1.7);
    // ✕ ở mép phải, chỉ hiện khi rê / focus dòng; tạo sau dòng nên nhận bấm trước dòng
    let o_x = Rect::from_center_size(egui::pos2(r.right() - 12.0 - RONG_X / 2.0, r.center().y), egui::vec2(RONG_X, RONG_X));
    let px = ui.interact(o_x, ph.id.with("xoa"), Sense::click());
    px.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Bỏ {ten_day_du} khỏi lịch sử")));
    let hien_x = ph.hovered() || ph.has_focus() || px.hovered() || px.has_focus();
    // Nhãn tình trạng (căn phải, trước ✕)
    let (chu_tt, mau_tt, nen_tt) = if d.mat {
        ("Không còn trên máy".to_string(), rh::CHU_PHU, rh::NEN)
    } else {
        match trang_thai_dong(&m.tinh) {
            KieuTinh::Xong => (m.tinh.chu.trim().to_string(), rh::XANH_LA, rh::XANH_LA_NEN),
            KieuTinh::TienDo { .. } => (m.tinh.chu.trim().to_string(), rh::CAM, rh::CAM_NEN),
            KieuTinh::Chu => (m.tinh.chu.trim().to_string(), rh::CHU_PHU, rh::XAM),
        }
    };
    let phai = o_x.left() - 8.0;
    let rong_tt_toi_da = (r.width() * 0.42).max(80.0);
    let mut x_het_chu = phai;
    if !chu_tt.is_empty() {
        let g = rh::cat(&p, &chu_tt, rh::chu(11.5), mau_tt, rong_tt_toi_da - 18.0, false);
        let o = Rect::from_min_size(egui::pos2(phai - g.size().x - 18.0, r.center().y - 10.0), egui::vec2(g.size().x + 18.0, 20.0));
        p.rect_filled(o, 10.0, nen_tt);
        p.galley(egui::pos2(o.left() + 9.0, o.center().y - g.size().y / 2.0), g, mau_tt);
        x_het_chu = o.left() - 12.0;
    }
    let x = o_icon.right() + 12.0;
    let rong_chu = (x_het_chu - x).max(60.0);
    let mau_ten = mo(rh::CHU);
    let ten = rh::cat(&p, &ten_day_du, rh::dam(14.0), mau_ten, rong_chu, false);
    let luc = gan_day::thoi_gian_tuong_doi(m.luc, bay_gio);
    let g_luc = p.layout_no_wrap(format!(" · {luc}"), rh::chu(12.5), mo(rh::CHU_PHU));
    let duong = rh::cat(&p, &m.duong_dan, rh::chu(12.5), mo(rh::CHU_PHU), (rong_chu - g_luc.size().x).max(40.0), true);
    let cao_ten = ten.size().y;
    let y_ten = r.center().y - (cao_ten + 1.0 + duong.size().y) / 2.0;
    p.galley(egui::pos2(x, y_ten), ten, mau_ten);
    let w_duong = duong.size().x;
    p.galley(egui::pos2(x, y_ten + cao_ten + 1.0), duong, Color32::PLACEHOLDER);
    p.galley(egui::pos2(x + w_duong, y_ten + cao_ten + 1.0), g_luc, Color32::PLACEHOLDER);
    if hien_x {
        if px.hovered() {
            p.circle_filled(o_x.center(), RONG_X / 2.0, rh::VIEN_NHAT);
        }
        let net = Stroke::new(1.6, if px.hovered() { rh::CHU } else { rh::CHU_MO });
        let (c, k) = (o_x.center(), 4.0);
        p.line_segment([c + egui::vec2(-k, -k), c + egui::vec2(k, k)], net);
        p.line_segment([c + egui::vec2(k, -k), c + egui::vec2(-k, k)], net);
    }
    if ph.has_focus() {
        p.rect_stroke(r, 10.0, Stroke::new(2.0, rh::XANH), StrokeKind::Inside);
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
