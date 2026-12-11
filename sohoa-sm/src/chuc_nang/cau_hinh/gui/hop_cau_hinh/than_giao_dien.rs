//! Phần Giao diện của mục Cấu hình chung: phông, cỡ chữ, màu nhấn, mật độ, màu riêng chức năng, bo góc, hiệu ứng, thu
//! phóng, cửa sổ — một thẻ, các dòng xếp lưới 2 cột (hẹp thì 1 cột), giải thích ở ⓘ cạnh nhãn.
//! Chọn là áp ngay và ghi cấu hình ngay (không qua nút Lưu); đổi mẫu thì phông về mặc định của mẫu.

use eframe::egui::{self, Color32, CornerRadius, Rect, Sense, Stroke, StrokeKind};

use super::super::{cong_tac, the, CHU};
use super::HopCauHinh;
use crate::chung::cau_hinh::{CauHinhGiaoDien, DS_BO_TAM, DS_CO_CHU, DS_THU_PHONG};
use crate::giao_dien::bieu_tuong::thong_tin;
use crate::giao_dien::chu_de::{self, Phong, MAU_NHAN};
use crate::giao_dien::khung_hop as kh;
use crate::giao_dien::rh;

const VIEN_NHOM: Color32 = Color32::from_rgb(0xc7, 0xc7, 0xc7);
/// Bề rộng (cỡ chữ Vừa) từ đó lưới xếp 2 / 3 cặp `nhãn | ô` mỗi hàng.
const RONG_HAI_COT: f32 = 700.0;
const RONG_BA_COT: f32 = 1100.0;
/// Khoảng trống trước cặp thứ hai, thứ ba của hàng.
const KHE_CAP: f32 = 20.0;

/// Một dòng của lưới: nhãn, giải thích (ⓘ), phần chọn.
struct Dong<'a> {
    nhan: &'static str,
    giai_thich: &'static str,
    ve: Box<dyn FnOnce(&mut egui::Ui) + 'a>,
}

fn dong_gd<'a>(nhan: &'static str, giai_thich: &'static str, ve: impl FnOnce(&mut egui::Ui) + 'a) -> Dong<'a> {
    Dong { nhan, giai_thich, ve: Box::new(ve) }
}

/// Xếp các dòng thành lưới `nhãn ⓘ | ô`: 2 cặp mỗi hàng khi đủ rộng, không thì 1.
fn luoi(ui: &mut egui::Ui, ds: Vec<Dong<'_>>) {
    let w = ui.available_width();
    let so_cap = if w >= chu_de::khung(RONG_BA_COT) { 3 } else if w >= chu_de::khung(RONG_HAI_COT) { 2 } else { 1 };
    let khe_hang = rh::cao(ui.ctx(), 8.0);
    ui.add_space(khe_hang);
    egui::Grid::new("gd_luoi").num_columns(so_cap * 2).spacing([10.0, khe_hang]).min_row_height(rh::cao(ui.ctx(), 28.0)).show(ui, |ui| {
        for (i, d) in ds.into_iter().enumerate() {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if i % so_cap != 0 {
                    ui.add_space(KHE_CAP);
                }
                ui.label(egui::RichText::new(d.nhan).color(rh::CHU_VUA));
                thong_tin(ui, d.giai_thich);
            });
            ui.horizontal(|ui| (d.ve)(ui));
            if i % so_cap == so_cap - 1 {
                ui.end_row();
            }
        }
    });
    ui.add_space(khe_hang);
}

/// Nhóm nút bo tròn: một nút đang chọn (nền màu nhấn, chữ trắng); bấm nút khác thì đổi `gt`. Cổ điển: hàng ô chọn tròn.
fn nhom_nut<T: PartialEq + Copy>(ui: &mut egui::Ui, id: &str, gt: &mut T, ds: &[(T, &str)]) {
    if chu_de::la_co_dien(ui.ctx()) {
        ui.spacing_mut().item_spacing.x = 18.0;
        for (v, t) in ds {
            kh::o_radio(ui, gt, *v, t);
        }
        return;
    }
    let ctx = ui.ctx().clone();
    let (f, nhan, cao) = (rh::chu(12.5), chu_de::nhan(&ctx).chinh, rh::cao(&ctx, 26.0));
    let rong: Vec<f32> = ds.iter().map(|(_, t)| ui.painter().layout_no_wrap((*t).to_string(), f.clone(), CHU).size().x + 20.0).collect();
    let (o, _) = ui.allocate_exact_size(egui::vec2(rong.iter().sum(), cao), Sense::hover());
    let p = ui.painter().clone();
    p.rect(o, cao / 2.0, Color32::WHITE, Stroke::new(1.0, VIEN_NHOM), StrokeKind::Inside);
    let goc_tron = (cao / 2.0 - 1.0) as u8;
    let mut x = o.left();
    for (i, (v, t)) in ds.iter().enumerate() {
        let r = Rect::from_min_size(egui::pos2(x, o.top()), egui::vec2(rong[i], cao));
        x += rong[i];
        let ph = ui.interact(r, ui.scope_id().with(("gd_nhom", id, i)), Sense::click());
        let chon = *v == *gt;
        ph.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, chon, *t));
        let trong = r.shrink(1.0);
        let bo = |dau: bool, cuoi: bool| CornerRadius { nw: if dau { goc_tron } else { 0 }, sw: if dau { goc_tron } else { 0 }, ne: if cuoi { goc_tron } else { 0 }, se: if cuoi { goc_tron } else { 0 } };
        let cr = bo(i == 0, i + 1 == ds.len());
        if chon {
            p.rect_filled(trong, cr, nhan);
        } else if ph.hovered() {
            p.rect_filled(trong, cr, rh::XAM);
        }
        let mau = if chon { Color32::WHITE } else { CHU };
        let g = p.layout_no_wrap((*t).to_string(), f.clone(), mau);
        p.galley(egui::pos2(r.center().x - g.size().x / 2.0, r.center().y - g.size().y / 2.0), g, mau);
        if ph.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            *gt = *v;
        }
    }
}

/// Hàng chấm màu nhấn: chấm đang chọn có vòng viền màu cách một nét trắng. Cổ điển: ô thả chọn tên màu.
fn cham_mau(ui: &mut egui::Ui, gt: &mut u8) {
    if chu_de::la_co_dien(ui.ctx()) {
        let ds: Vec<(u8, String)> = MAU_NHAN.iter().enumerate().map(|(i, (ten, _))| (i as u8, if i == 0 { format!("{ten} (mặc định)") } else { (*ten).to_string() })).collect();
        o_tha(ui, "gd_mau_nhan", "Màu nhấn", gt, &ds, 160.0);
        return;
    }
    ui.spacing_mut().item_spacing.x = 2.0;
    for (i, (ten, sac)) in MAU_NHAN.iter().enumerate() {
        let (o, ph) = ui.allocate_exact_size(egui::vec2(26.0, 26.0), Sense::click());
        let chon = usize::from(*gt) == i;
        let nhan = if i == 0 { format!("{ten} (mặc định)") } else { (*ten).to_string() };
        ph.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, chon, nhan.clone()));
        let p = ui.painter();
        p.circle_filled(o.center(), 9.0, sac.chinh);
        if chon {
            p.circle_stroke(o.center(), 10.0, Stroke::new(1.5, Color32::WHITE));
            p.circle_stroke(o.center(), 11.5, Stroke::new(1.5, sac.chinh));
        }
        if ph.on_hover_text(&nhan).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            *gt = i as u8;
        }
    }
}

/// Ô thả rộng `rong` (cỡ chữ Vừa) chọn một trong `ds` (giá trị, chữ hiện); trả true khi đổi.
fn o_tha<T: PartialEq + Copy>(ui: &mut egui::Ui, id: &str, ten: &str, gt: &mut T, ds: &[(T, String)], rong: f32) -> bool {
    let hien = ds.iter().find(|(v, _)| v == gt).map_or("", |(_, t)| t.as_str());
    let truoc = *gt;
    if !chu_de::la_co_dien(ui.ctx()) {
        crate::giao_dien::hang_ds::kieu_o(ui);
        ui.spacing_mut().interact_size.y = rh::cao(ui.ctx(), 26.0);
    }
    egui::ComboBox::from_id_salt(id)
        .icon(crate::giao_dien::widget::mui_ten_chon)
        .selected_text(hien)
        .width(chu_de::khung(rong))
        .show_ui(ui, |ui| {
            for (v, t) in ds {
                ui.selectable_value(gt, *v, t.as_str());
            }
        })
        .response
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, ten));
    *gt != truoc
}

impl HopCauHinh {
    pub(super) fn tab_giao_dien(&mut self, ui: &mut egui::Ui) {
        let mut gd = self.nhap.giao_dien.clone();
        let mut cua_so_nho = self.cua_so_nho;
        // Màu riêng từng chức năng và bo góc tấm chỉ có ở Red Hat (Cổ điển một màu xám, luôn góc vuông)
        let co_dien = chu_de::la_co_dien(ui.ctx());
        let mac_dinh = Phong::mac_dinh(gd.mau);
        let mut phong = Phong::tu_ten(&gd.phong).unwrap_or(mac_dinh);
        let ds_phong: Vec<(Phong, String)> = Phong::TAT_CA
            .into_iter()
            .map(|p| {
                let he_thong = if p == Phong::SegoeUi { " (hệ thống)" } else { "" };
                (p, format!("{}{he_thong}{}", p.ten(), if p == mac_dinh { " (mặc định)" } else { "" }))
            })
            .collect();
        // Mức đặt bằng Ctrl +/− có thể nằm ngoài danh sách: vẫn hiện đúng giá trị đang dùng
        let mut ds_thu_phong: Vec<(u16, String)> = DS_THU_PHONG.iter().map(|t| (*t, format!("{t}%"))).collect();
        if !DS_THU_PHONG.contains(&gd.thu_phong) {
            ds_thu_phong.push((gd.thu_phong, format!("{}%", gd.thu_phong)));
        }
        // Mẫu giao diện (Hiện đại / Cổ điển) đổi bằng nút ở mép phải thanh menu của Trang chủ
        the(ui, "Giao diện", Some("Chọn là cả ứng dụng đổi ngay. Đổi mẫu Hiện đại / Cổ điển bằng nút ở góc phải thanh menu Trang chủ."), None, |ui| {
            let mut ds = vec![
                dong_gd(
                    "Phông chữ",
                    "Đổi là cả ứng dụng đổi theo. Mặc định theo mẫu: Red Hat Console dùng Red Hat Text, Cổ điển dùng Google Sans Flex. Phông chưa cài trên máy thì dùng phông giao diện hiện tại.",
                    |ui| {
                        o_tha(ui, "gd_phong", "Phông chữ", &mut phong, &ds_phong, 190.0);
                    },
                ),
                dong_gd("Cỡ chữ", "Nhỏ 12 px · Vừa 14 px (mặc định) · Lớn 16 px · Rất lớn 18 px. Cỡ chữ đổi kéo theo chiều cao ô nhập và dòng bảng.", |ui| {
                    nhom_nut(ui, "co_chu", &mut gd.co_chu, &[(DS_CO_CHU[0], "Nhỏ"), (DS_CO_CHU[1], "Vừa"), (DS_CO_CHU[2], "Lớn"), (DS_CO_CHU[3], "Rất lớn")]);
                }),
                dong_gd("Màu nhấn", "Màu của nút chính, liên kết và ô đang chọn.", |ui| cham_mau(ui, &mut gd.mau_nhan)),
                dong_gd("Mật độ", "Gọn: dòng bảng và ô nhập thấp hơn, hiện được nhiều dòng hơn trên màn hình nhỏ.", |ui| {
                    nhom_nut(ui, "mat_do", &mut gd.gon, &[(false, "Thoáng"), (true, "Gọn")]);
                }),
            ];
            if !co_dien {
                ds.push(dong_gd("Màu theo chức năng", "Mỗi chức năng một màu ở thanh tiến độ, dòng đang chọn và cột trái trang Cấu hình (Đếm xanh dương, Ký số đỏ…). Tắt: tất cả dùng một màu xám.", |ui| {
                    cong_tac(ui, &mut gd.mau_chuc_nang, "Màu riêng từng chức năng");
                }));
                ds.push(dong_gd("Bo góc", "Độ bo góc của các khối trắng ở Trang chủ, trang chính và màn làm việc. Cổ điển luôn góc vuông.", |ui| {
                    nhom_nut(ui, "bo_tam", &mut gd.bo_tam, &[(DS_BO_TAM[0], "Tròn"), (DS_BO_TAM[1], "Vừa"), (DS_BO_TAM[2], "Vuông")]);
                }));
            }
            ds.push(dong_gd("Hiệu ứng", "Nước dâng trong icon chức năng, chuyển động khi mở menu. Tắt nếu máy yếu.", |ui| {
                cong_tac(ui, &mut gd.hieu_ung, "Hiệu ứng khi rê chuột");
            }));
            ds.push(dong_gd("Thu phóng", "Phóng to toàn bộ giao diện trên màn hình độ phân giải cao (cũng đổi được bằng Ctrl và +/−).", |ui| {
                o_tha(ui, "gd_thu_phong", "Thu phóng giao diện", &mut gd.thu_phong, &ds_thu_phong, 90.0);
            }));
            ds.push(dong_gd("Nhớ cửa sổ", "Lần mở sau giữ kích thước và vị trí cửa sổ của lần trước.", |ui| {
                cong_tac(ui, &mut gd.nho_cua_so, "Nhớ kích thước cửa sổ");
            }));
            ds.push(dong_gd("Cấu hình mở", "Toàn cửa sổ hoặc cửa sổ nhỏ nổi trên màn đang làm (cũng đổi được bằng Ctrl+M).", |ui| {
                nhom_nut(ui, "cua_so_cfg", &mut cua_so_nho, &[(false, "Toàn cửa sổ"), (true, "Cửa sổ nhỏ")]);
            }));
            luoi(ui, ds);
        });
        gd.phong = if phong == mac_dinh { String::new() } else { phong.ten().to_string() };
        if gd != self.nhap.giao_dien {
            self.ap_giao_dien(gd);
        }
        if cua_so_nho != self.cua_so_nho {
            self.cua_so_nho = cua_so_nho;
            self.doi_giao_dien = true;
        }
    }

    /// Giao diện đổi là áp và ghi ngay: nháp và bản gốc cùng nhận (không thành "chưa lưu"), app ghi cấu hình khi thấy `doi_gd`.
    pub(crate) fn ap_giao_dien(&mut self, gd: CauHinhGiaoDien) {
        self.goc.giao_dien = gd.clone();
        self.nhap.giao_dien = gd;
        self.doi_gd = true;
    }
}
