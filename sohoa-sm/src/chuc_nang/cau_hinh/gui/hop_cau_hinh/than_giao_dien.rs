//! Thân mục Giao diện của trang Cấu hình: mẫu, phông, cỡ chữ, màu nhấn, mật độ, hiệu ứng, thu phóng, cửa sổ.
//! Chọn là áp ngay và ghi cấu hình ngay (không qua nút Lưu); đổi mẫu thì phông về mặc định của mẫu.

use eframe::egui::{self, Color32, CornerRadius, Rect, Sense, Stroke, StrokeKind};

use super::super::{dong, goi_y, the, CHU};
use super::HopCauHinh;
use crate::chung::cau_hinh::{CauHinhGiaoDien, DS_BO_TAM, DS_CO_CHU, DS_THU_PHONG};
use crate::giao_dien::chu_de::{self, MauGiaoDien, Phong, MAU_NHAN};
use crate::giao_dien::khung_hop as kh;
use crate::giao_dien::rh;

const VIEN_NHOM: Color32 = Color32::from_rgb(0xc7, 0xc7, 0xc7);
const RONG_O_THA: f32 = 260.0;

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
    let (f, nhan, cao) = (rh::dam(13.0), chu_de::nhan(&ctx).chinh, rh::cao(&ctx, 32.0));
    let rong: Vec<f32> = ds.iter().map(|(_, t)| ui.painter().layout_no_wrap((*t).to_string(), f.clone(), CHU).size().x + 28.0).collect();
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
        o_tha(ui, "gd_mau_nhan", "Màu nhấn", gt, &ds);
        return;
    }
    ui.spacing_mut().item_spacing.x = 4.0;
    for (i, (ten, sac)) in MAU_NHAN.iter().enumerate() {
        let (o, ph) = ui.allocate_exact_size(egui::vec2(38.0, 38.0), Sense::click());
        let chon = usize::from(*gt) == i;
        let nhan = if i == 0 { format!("{ten} (mặc định)") } else { (*ten).to_string() };
        ph.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, chon, nhan.clone()));
        let p = ui.painter();
        p.circle_filled(o.center(), 14.0, sac.chinh);
        if chon {
            p.circle_stroke(o.center(), 15.0, Stroke::new(2.0, Color32::WHITE));
            p.circle_stroke(o.center(), 17.0, Stroke::new(2.0, sac.chinh));
        }
        if ph.on_hover_text(&nhan).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            *gt = i as u8;
        }
    }
}

/// Ô thả chọn một trong `ds` (giá trị, chữ hiện); trả true khi đổi.
fn o_tha<T: PartialEq + Copy>(ui: &mut egui::Ui, id: &str, ten: &str, gt: &mut T, ds: &[(T, String)]) -> bool {
    let hien = ds.iter().find(|(v, _)| v == gt).map_or("", |(_, t)| t.as_str());
    let truoc = *gt;
    egui::ComboBox::from_id_salt(id)
        .selected_text(hien)
        .width(crate::giao_dien::chu_de::khung(RONG_O_THA))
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
        the(ui, "Mẫu và chữ", Some("Chọn là cả ứng dụng đổi ngay; mẫu mặc định là Red Hat Console."), None, |ui| {
            let mut mau = gd.mau;
            dong(
                ui,
                true,
                |ui| {
                    ui.label("Mẫu giao diện");
                },
                |ui| {
                    let ds = [(MauGiaoDien::RedHat, "Red Hat Console (mặc định)".to_string()), (MauGiaoDien::CoDien, "Cổ điển".to_string())];
                    o_tha(ui, "gd_mau", "Mẫu giao diện", &mut mau, &ds);
                },
            );
            goi_y(
                ui,
                if mau == MauGiaoDien::CoDien {
                    "Giao diện của bản 2.11 trở về trước: tông xám trắng, menu sáng, các khối sát nhau, viền mảnh góc vuông."
                } else {
                    "Nền xám, tấm trắng bo góc cách nhau, menu đen, mỗi chức năng một màu."
                },
                None,
            );
            if mau != gd.mau {
                // Đổi mẫu: phông về mặc định của mẫu mới
                gd.mau = mau;
                gd.phong.clear();
            }
            let mac_dinh = Phong::mac_dinh(gd.mau);
            let mut phong = Phong::tu_ten(&gd.phong).unwrap_or(mac_dinh);
            dong(
                ui,
                false,
                |ui| {
                    ui.label("Phông chữ");
                },
                |ui| {
                    let ds: Vec<(Phong, String)> = Phong::TAT_CA
                        .into_iter()
                        .map(|p| {
                            let he_thong = if p == Phong::SegoeUi { " (hệ thống)" } else { "" };
                            (p, format!("{}{he_thong}{}", p.ten(), if p == mac_dinh { " (mặc định)" } else { "" }))
                        })
                        .collect();
                    o_tha(ui, "gd_phong", "Phông chữ", &mut phong, &ds);
                },
            );
            gd.phong = if phong == mac_dinh { String::new() } else { phong.ten().to_string() };
            goi_y(ui, "Đổi là cả ứng dụng đổi theo. Mặc định theo mẫu: Red Hat Console dùng Red Hat Text, Cổ điển dùng Google Sans Flex. Phông chưa cài trên máy thì dùng phông giao diện hiện tại.", None);
            dong(
                ui,
                false,
                |ui| {
                    ui.label("Cỡ chữ");
                },
                |ui| nhom_nut(ui, "co_chu", &mut gd.co_chu, &[(DS_CO_CHU[0], "Nhỏ"), (DS_CO_CHU[1], "Vừa"), (DS_CO_CHU[2], "Lớn"), (DS_CO_CHU[3], "Rất lớn")]),
            );
            goi_y(ui, "Nhỏ 12 px · Vừa 14 px (mặc định) · Lớn 16 px · Rất lớn 18 px. Cỡ chữ đổi kéo theo chiều cao ô nhập và dòng bảng.", None);
        });
        the(ui, "Màu và hình khối", None, None, |ui| {
            dong(
                ui,
                true,
                |ui| {
                    ui.label("Màu nhấn");
                },
                |ui| cham_mau(ui, &mut gd.mau_nhan),
            );
            goi_y(ui, "Màu của nút chính, liên kết và ô đang chọn.", None);
            if !co_dien {
                dong(
                    ui,
                    false,
                    |ui| {
                        ui.label("Màu riêng từng chức năng");
                    },
                    |ui| {
                        super::super::cong_tac(ui, &mut gd.mau_chuc_nang, "Màu riêng từng chức năng");
                    },
                );
                goi_y(ui, "Mỗi chức năng một màu ở icon, nhãn trên thanh menu và mục đang chọn (Đếm xanh dương, Tách tím, Ký số đỏ…). Tắt: tất cả dùng một màu xám.", None);
                dong(
                    ui,
                    false,
                    |ui| {
                        ui.label("Bo góc tấm");
                    },
                    |ui| nhom_nut(ui, "bo_tam", &mut gd.bo_tam, &[(DS_BO_TAM[0], "Tròn (16)"), (DS_BO_TAM[1], "Vừa (8)"), (DS_BO_TAM[2], "Vuông")]),
                );
                goi_y(ui, "Độ bo góc của các khối trắng ở Trang chủ, trang chính và màn làm việc. Cổ điển luôn góc vuông.", None);
            }
            dong(
                ui,
                false,
                |ui| {
                    ui.label("Mật độ");
                },
                |ui| nhom_nut(ui, "mat_do", &mut gd.gon, &[(false, "Thoáng"), (true, "Gọn")]),
            );
            goi_y(ui, "Gọn: dòng bảng và ô nhập thấp hơn, hiện được nhiều dòng hơn trên màn hình nhỏ.", None);
            dong(
                ui,
                false,
                |ui| {
                    ui.label("Hiệu ứng khi rê chuột");
                },
                |ui| {
                    super::super::cong_tac(ui, &mut gd.hieu_ung, "Hiệu ứng khi rê chuột");
                },
            );
            goi_y(ui, "Nước dâng trong icon chức năng, chuyển động khi mở menu. Tắt nếu máy yếu.", None);
        });
        the(ui, "Cửa sổ", None, None, |ui| {
            dong(
                ui,
                true,
                |ui| {
                    ui.label("Thu phóng giao diện");
                },
                |ui| {
                    // Mức đặt bằng Ctrl +/− có thể nằm ngoài danh sách: vẫn hiện đúng giá trị đang dùng
                    let mut ds: Vec<(u16, String)> = DS_THU_PHONG.iter().map(|t| (*t, format!("{t}%"))).collect();
                    if !DS_THU_PHONG.contains(&gd.thu_phong) {
                        ds.push((gd.thu_phong, format!("{}%", gd.thu_phong)));
                    }
                    o_tha(ui, "gd_thu_phong", "Thu phóng giao diện", &mut gd.thu_phong, &ds);
                },
            );
            goi_y(ui, "Phóng to toàn bộ giao diện trên màn hình độ phân giải cao (cũng đổi được bằng Ctrl và +/−).", None);
            dong(
                ui,
                false,
                |ui| {
                    ui.label("Nhớ kích thước cửa sổ");
                },
                |ui| {
                    super::super::cong_tac(ui, &mut gd.nho_cua_so, "Nhớ kích thước cửa sổ");
                },
            );
            goi_y(ui, "Lần mở sau giữ kích thước và vị trí cửa sổ của lần trước.", None);
            dong(
                ui,
                false,
                |ui| {
                    ui.label("Mở Cấu hình dạng");
                },
                |ui| {
                    ui.spacing_mut().item_spacing.x = 18.0;
                    kh::o_radio(ui, &mut cua_so_nho, false, "Toàn cửa sổ");
                    kh::o_radio(ui, &mut cua_so_nho, true, "Cửa sổ nhỏ");
                },
            );
        });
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
