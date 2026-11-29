//! Khối "Gần đây" ở màn đầu của từng chức năng (chưa mở đầu vào): tối đa 5 thư mục + 5 file mở gần nhất của đúng
//! chức năng đó. Dữ liệu là danh sách `gan_day` của cửa sổ chính, đặt vào `ctx` mỗi khung hình (`dat_du_lieu`);
//! việc bấm (mở / bỏ khỏi lịch sử) để lại ở `ctx` cho cửa sổ chính lấy bằng `lay_viec` — màn chức năng chỉ gọi `ve`.

use std::sync::Arc;

use eframe::egui::{self, Color32, Rect, Sense, Stroke, StrokeKind};

use crate::giao_dien::chu_de::{CHU, CHU_PHU, VIEN_NHAT, XANH_COBALT};
use crate::giao_dien::gan_day::{self, nhom_theo_chuc_nang, ChucNang, DongGan, Loai, MucGanDay};

const RONG_TOI_DA: f32 = 640.0;
const CAO_DONG: f32 = 38.0;
const CAO_NHOM: f32 = 26.0;
const CAO_TIEU_DE: f32 = 30.0;
const RONG_TINH: f32 = 140.0;
const RONG_LUC: f32 = 78.0;

/// Việc người dùng bấm ở khối "Gần đây" (chỉ số trong danh sách chung).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Viec {
    Mo(usize),
    Xoa(usize),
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

/// Cửa sổ chính gọi mỗi khung hình trước khi vẽ màn chức năng.
pub fn dat_du_lieu(ctx: &egui::Context, ds: &[MucGanDay], mat: &[bool]) {
    let dl = Arc::new(DuLieu { ds: ds.to_vec(), mat: mat.to_vec() });
    ctx.data_mut(|d| d.insert_temp(id_du_lieu(), dl));
}

/// Cửa sổ chính gọi sau khi vẽ màn chức năng.
pub fn lay_viec(ctx: &egui::Context) -> Option<Viec> {
    ctx.data_mut(|d| d.remove_temp::<Option<Viec>>(id_viec())).flatten()
}

fn font(co: f32, dam: bool) -> egui::FontId {
    if dam { egui::FontId::new(co, egui::FontFamily::Name(crate::giao_dien::chu_de::HO_FONT_DAM.into())) } else { egui::FontId::proportional(co) }
}

/// Vẽ khối ở giữa vùng trống của `ui`, rộng ≤ 640. Không có dòng nào của chức năng `cn` → không vẽ gì.
pub fn ve(ui: &mut egui::Ui, cn: ChucNang) {
    let Some(dl) = ui.ctx().data(|d| d.get_temp::<Arc<DuLieu>>(id_du_lieu())) else { return };
    let nhom = nhom_theo_chuc_nang(&dl.ds, &dl.mat, cn);
    let nhoms: Vec<(&str, &[DongGan])> = [("Thư mục", &nhom.thu_muc[..]), ("File", &nhom.file[..])].into_iter().filter(|(_, v)| !v.is_empty()).collect();
    if nhoms.is_empty() {
        return;
    }
    let vung = ui.available_rect_before_wrap();
    let rong = (vung.width() - 24.0).clamp(240.0, RONG_TOI_DA);
    let cao = CAO_TIEU_DE + nhoms.iter().map(|(_, v)| CAO_NHOM + v.len() as f32 * CAO_DONG).sum::<f32>();
    let goc = egui::pos2(vung.center().x - rong / 2.0, vung.top());
    let khung = Rect::from_min_size(goc, egui::vec2(rong, cao));
    ui.allocate_rect(khung, Sense::hover());
    let p = ui.painter().clone();
    p.text(egui::pos2(khung.left() + 2.0, khung.top() + 4.0), egui::Align2::LEFT_TOP, "Gần đây", font(13.5, true), CHU);
    let bay_gio = gan_day::bay_gio_ms();
    let mut y = khung.top() + CAO_TIEU_DE;
    for (ten, dong) in nhoms {
        p.text(egui::pos2(khung.left() + 2.0, y + 6.0), egui::Align2::LEFT_TOP, ten, font(11.5, true), CHU_PHU);
        p.hline(egui::Rangef::new(khung.left(), khung.right()), y + CAO_NHOM - 1.0, Stroke::new(1.0, VIEN_NHAT));
        y += CAO_NHOM;
        for d in dong {
            let r = Rect::from_min_size(egui::pos2(khung.left(), y), egui::vec2(rong, CAO_DONG));
            y += CAO_DONG;
            if let Some(v) = ve_dong(ui, &p, r, &dl.ds[d.i], *d, bay_gio) {
                ui.ctx().data_mut(|dt| dt.insert_temp(id_viec(), Some(v)));
            }
        }
    }
}

fn ve_dong(ui: &egui::Ui, p: &egui::Painter, r: Rect, m: &MucGanDay, d: DongGan, bay_gio: u64) -> Option<Viec> {
    let ph = ui.interact(r, ui.scope_id().with(("lich_su_mo", d.i)), Sense::click());
    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, !d.mat, m.ten()));
    let re = ph.hovered() && !d.mat;
    if re {
        p.rect_filled(r, 5.0, Color32::from_rgb(0xEE, 0xF4, 0xFC));
    }
    let mo = |c: Color32| if d.mat { c.gamma_multiply(0.45) } else { c };
    let mut x = r.left() + 6.0;
    ve_bieu_tuong(p, Rect::from_center_size(egui::pos2(x + 11.0, r.center().y), egui::vec2(22.0, 22.0)), m, mo);
    x += 22.0 + 10.0;
    // Cột phải: tình trạng · thời gian · ✕
    let rong_ten = (r.right() - x - 6.0 - RONG_TINH - RONG_LUC - 22.0 - 3.0 * 8.0).max(60.0);
    let mau_ten = mo(if re { XANH_COBALT } else { CHU });
    let ten = crate::app::trang_chu::cat(p, &m.ten(), font(13.0, true), mau_ten, rong_ten, false);
    let duong = crate::app::trang_chu::cat(p, &m.cha(), font(11.0, false), mo(CHU_PHU), rong_ten, true);
    let y_ten = r.center().y - (ten.size().y + 1.0 + duong.size().y) / 2.0;
    let cao_ten = ten.size().y;
    p.galley(egui::pos2(x, y_ten), ten, mau_ten);
    p.galley(egui::pos2(x, y_ten + cao_ten + 1.0), duong, mo(CHU_PHU));
    x += rong_ten + 8.0;
    if !m.tinh.chu.trim().is_empty() {
        let g = crate::app::trang_chu::cat(p, &m.tinh.chu, font(11.5, false), mo(Color32::from_gray(0x44)), RONG_TINH, false);
        p.galley(egui::pos2(x, r.center().y - g.size().y / 2.0), g, Color32::PLACEHOLDER);
    }
    x += RONG_TINH + 8.0;
    let luc = p.layout_no_wrap(gan_day::thoi_gian_tuong_doi(m.luc, bay_gio), font(11.5, false), mo(CHU_PHU));
    p.galley(egui::pos2(x + RONG_LUC - luc.size().x, r.center().y - luc.size().y / 2.0), luc, Color32::PLACEHOLDER);
    x += RONG_LUC + 8.0;
    // ✕ chỉ hiện khi rê dòng; vẽ sau dòng nên nhận bấm trước dòng
    let o_x = Rect::from_center_size(egui::pos2(x + 11.0, r.center().y), egui::vec2(22.0, 22.0));
    let px = ui.interact(o_x, ui.scope_id().with(("lich_su_mo_xoa", d.i)), Sense::click());
    px.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Bỏ {} khỏi lịch sử", m.ten())));
    if ph.hovered() || px.hovered() {
        if px.hovered() {
            p.rect_filled(o_x, 3.0, Color32::from_rgb(0xDD, 0xE3, 0xEA));
        }
        let net = Stroke::new(1.4, if px.hovered() { CHU } else { Color32::from_gray(0x88) });
        let (c, k) = (o_x.center(), 4.0);
        p.line_segment([c + egui::vec2(-k, -k), c + egui::vec2(k, k)], net);
        p.line_segment([c + egui::vec2(k, -k), c + egui::vec2(-k, k)], net);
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

/// Thư mục: hình thư mục vàng; file: tờ giấy gập góc kèm đuôi file (PDF, XLSX…).
fn ve_bieu_tuong(p: &egui::Painter, o: Rect, m: &MucGanDay, mo: impl Fn(Color32) -> Color32) {
    match m.loai() {
        Loai::ThuMuc => {
            let mau = mo(Color32::from_rgb(0xE5, 0xA8, 0x2B));
            let tho = Rect::from_min_size(o.left_top() + egui::vec2(1.0, 3.0), egui::vec2(9.0, 4.0));
            p.rect_filled(tho, 1.5, mau);
            p.rect_filled(Rect::from_min_max(o.left_top() + egui::vec2(1.0, 6.0), o.right_bottom() - egui::vec2(1.0, 3.0)), 2.0, mau);
        }
        Loai::File => {
            let giay = Rect::from_min_max(o.left_top() + egui::vec2(3.0, 1.0), o.right_bottom() - egui::vec2(3.0, 1.0));
            p.rect(giay, 2.0, mo(Color32::WHITE), Stroke::new(1.2, mo(Color32::from_rgb(0x8A, 0x93, 0xA0))), StrokeKind::Inside);
            let duoi = std::path::Path::new(m.duong_dan.trim()).extension().map_or_else(String::new, |e| e.to_string_lossy().to_uppercase());
            let duoi: String = duoi.chars().take(4).collect();
            p.text(giay.center() + egui::vec2(0.0, 2.0), egui::Align2::CENTER_CENTER, duoi, egui::FontId::proportional(6.5), mo(Color32::from_rgb(0xC0, 0x39, 0x2B)));
        }
    }
}
