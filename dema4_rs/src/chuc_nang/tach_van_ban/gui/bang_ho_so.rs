//! Cột trái tab Hồ sơ: bảng hồ sơ / bảng xem trước và các mẩu bảng dùng chung.

use std::time::{Duration, Instant};

use eframe::egui::{self, Align, Color32, Rect, RichText, Sense, Stroke};
use egui_extras::{Column, TableBuilder};

use crate::giao_dien::chu_de::{ChuDam, CHU, CHU_PHU, DO, NEN_TAB_CHON, NEN_TIEU_DE, VIEN_NHAT};
use crate::giao_dien::dinh_dang::so_nguyen;
use crate::giao_dien::widget::chu_dong;

use super::{cot_trai, Chay, ManTach, CAM};

impl ManTach {
    pub(super) fn bang_ho_so(&mut self, ui: &mut egui::Ui) {
        let gon_truoc = self.trai_gon;
        cot_trai::day(ui, "day_trai_hs", &mut self.tim_hs, "Tìm hồ sơ", &mut self.trai_gon);
        if self.trai_gon != gon_truoc {
            self.hs_dang_cuon = None;
        }
        let Some(b) = &self.bang else {
            let khung = ui.max_rect();
            self.bang_xem_truoc(ui);
            // Đang đọc danh sách: vạch chạy dưới tiêu đề bảng
            let x = &self.xem_truoc;
            if (x.nhan.is_some() && !x.da_duyet) || matches!(self.chay, Some(Chay::Mo { .. })) {
                cot_trai::vach_dang_tai(ui, khung.left(), khung.width(), khung.top() + CAO_DAU_BANG);
            }
            return;
        };
        let tong_vb = self.ds_vb.len();
        let ho_so_loc = self.ho_so_loc;
        // Hồ sơ hiện trong cột: khớp ô tìm (dòng "Tất cả" luôn ở đầu)
        let hien: Vec<u32> = (0..b.ho_so.len() as u32).filter(|&h| cot_trai::khop_tim(&self.ten_cot[h as usize], &self.tim_hs)).collect();
        let khong_thay = hien.is_empty() && !self.tim_hs.trim().is_empty();
        // Hồ sơ chứa trang đang xem (khi xem Tất cả): tự cuộn tới 1 lần mỗi khi đổi hồ sơ, tô nền xanh nhạt để biết trang
        // đang chọn ở file nào (ở mọi nhóm lọc: Trắng, Index, Nghi trắng, Nghi xoay, Điểm cắt…)
        let dang = if ho_so_loc.is_none() && self.chon.so_luong() > 0 { self.chon.tieu_diem.map(|k| b.trang[k as usize].ho_so) } else { None };
        let cuon = match dang {
            Some(h) if self.hs_dang_cuon != Some(h) => hien.iter().position(|&x| x == h).map(|i| i + 1),
            _ => None,
        };
        self.hs_dang_cuon = dang;
        if cot_trai::vua_cham(ui, ui.max_rect()) {
            self.trai_cham = Some(Instant::now());
        }
        let tam_dung = self.trai_cham.is_some_and(|t| t.elapsed() < Duration::from_secs(5));
        let cuon = match self.tien_do_hs.dang() {
            Some(h) if self.hs_pt_cuon != Some(h) && !tam_dung => {
                self.hs_pt_cuon = Some(h);
                hien.iter().position(|&x| x == h).map(|i| i + 1).or(cuon)
            }
            _ => cuon,
        };
        let td = &self.tien_do_hs;
        let mut chon_hs: Option<Option<u32>> = None;
        if self.trai_gon {
            let ten_hien = &self.ten_cot;
            let bam = cot_trai::cot_so_gon(
                ui,
                "cot_so_hs",
                1 + hien.len(),
                CAO_DONG_BANG,
                CAO_DAU_BANG,
                |i| if i == 0 { "∑".into() } else { (hien[i - 1] + 1).to_string() },
                |i| if i == 0 { "Tất cả hồ sơ".into() } else { ten_hien[hien[i - 1] as usize].clone() },
                |i| (if i == 0 { None } else { Some(hien[i - 1]) }) == ho_so_loc,
                |i| if i == 0 { None } else { td.phan(hien[i - 1]) },
                cuon,
            );
            if let Some(i) = bam {
                chon_hs = Some(if i == 0 { None } else { Some(hien[i - 1]) });
            }
        } else {
            bat_dau_bang(ui);
            let (x_trai, rong_bang) = (ui.max_rect().left(), ui.max_rect().width());
            let mut bang = TableBuilder::new(ui)
                .sense(Sense::click())
                .cell_layout(egui::Layout::left_to_right(Align::Center))
                .column(Column::exact(28.0))
                .column(Column::remainder().at_least(60.0).clip(true))
                .columns(Column::exact(44.0), 3)
                .column(Column::exact(40.0));
            if let Some(i) = cuon {
                bang = bang.scroll_to_row(i, Some(Align::Center));
            }
            bang.header(CAO_DAU_BANG, |mut h| {
                for (i, t) in ["#", "Hồ sơ", "Trang", "Index", "Trắng", "VB"].into_iter().enumerate() {
                    h.col(|ui| o_so(ui, RichText::new(t).color(CHU_PHU), i != 1));
                }
            })
            .body(|body| {
                body.rows(CAO_DONG_BANG, 1 + hien.len().max(khong_thay as usize), |mut row| {
                    let i = row.index();
                    if khong_thay && i == 1 {
                        row.col(|ui| cot_trai::bao_khong_thay(ui, &format!("Không có hồ sơ nào chứa “{}”", self.tim_hs.trim())));
                        return;
                    }
                    let h = i.checked_sub(1).map(|i| hien[i]);
                    row.set_selected(h == ho_so_loc);
                    let f_td = h.and_then(|h| td.phan(h));
                    let chua_trang = h.is_some() && h == dang;
                    let ke_duoi = |ui: &egui::Ui, mau: Color32| {
                        if chua_trang {
                            ui.painter().rect_filled(ui.max_rect().expand2(egui::vec2(ui.spacing().item_spacing.x / 2.0, 0.0)), 0.0, NEN_FILE_DANG_XEM);
                        }
                        ke_duoi(ui, mau);
                        if let Some(f) = f_td {
                            cot_trai::vach_tien_do(ui, f, x_trai, rong_bang);
                        }
                    };
                    let (dem, so_trang, vb, ten) = match h {
                        None => (b.tong, b.trang.len(), tong_vb, "Tất cả".to_string()),
                        Some(h) => (b.dem_ho_so(h), b.so_trang(h as usize), b.van_ban(h as usize).van_ban.len(), self.ten_cot[h as usize].clone()),
                    };
                    let dam = |s: String| if h.is_none() { RichText::new(s).dam() } else { RichText::new(s) };
                    // Dòng "Tất cả" ngăn với các hồ sơ bằng vạch đậm hơn
                    let vach = if h.is_none() { VIEN_NHAT } else { VACH_DONG };
                    row.col(|ui| {
                        ke_duoi(ui, vach);
                        o_so(ui, RichText::new(h.map(|h| (h + 1).to_string()).unwrap_or_default()).color(CHU_PHU), true);
                    });
                    row.col(|ui| {
                        ke_duoi(ui, vach);
                        ui.add_space(LE_O_BANG);
                        // Hồ sơ không mở được lúc phân tích: tên đỏ, lý do khi di chuột
                        let loi_hs = h.and_then(|h| self.phien.as_ref()?.ho_so.get(h as usize)?.loi.as_deref());
                        let ten = if loi_hs.is_some() { dam(ten).color(DO) } else { dam(ten) };
                        let r = ui.add(egui::Label::new(ten).truncate());
                        if let Some(h) = h {
                            r.on_hover_text(match loi_hs {
                                Some(e) => format!("{}\n⚠ Không mở được: {e}", b.ho_so[h as usize]),
                                None => b.ho_so[h as usize].clone(),
                            });
                        }
                    });
                    row.col(|ui| {
                        ke_duoi(ui, vach);
                        o_so(ui, dam(so_nguyen(so_trang)), true);
                    });
                    row.col(|ui| {
                        ke_duoi(ui, vach);
                        let mut job = egui::text::LayoutJob::default();
                        job.append(&so_nguyen(dem.index as usize), 0.0, chu_dong(CHU, h.is_none()));
                        if dem.split > 0 {
                            job.append(&format!(" +{}", dem.split), 0.0, chu_dong(CAM, false));
                        }
                        ui.centered_and_justified(|ui| ui.add(egui::Label::new(job).truncate()));
                    });
                    row.col(|ui| {
                        ke_duoi(ui, vach);
                        o_so(ui, dam(so_nguyen(dem.trang as usize)), true);
                    });
                    row.col(|ui| {
                        ke_duoi(ui, vach);
                        o_so(ui, dam(so_nguyen(vb)), true);
                    });
                    if row.response().clicked() {
                        chon_hs = Some(h);
                    }
                });
            });
        }
        if let Some(h) = chon_hs {
            self.ho_so_loc = h;
            self.chon.bo_het();
        }
    }

    /// Chưa Phân tích: chỉ tên các PDF (và số trang nếu có cache); các cột còn lại điền dần khi Phân tích.
    pub(super) fn bang_xem_truoc(&mut self, ui: &mut egui::Ui) {
        let x = &self.xem_truoc;
        if x.ten.is_empty() {
            if !self.trai_gon {
                ui.add_space(12.0);
                let chu = if x.nhan.is_some() { "Đang đọc danh sách PDF…" } else if x.thu_muc.is_empty() { "Chọn thư mục rồi bấm Phân tích" } else { "Không có file PDF nào" };
                ui.vertical_centered(|ui| ui.label(RichText::new(chu).color(CHU_PHU)));
            }
            return;
        }
        let hien: Vec<usize> = (0..x.ten.len()).filter(|&i| cot_trai::khop_tim(&x.ten[i], &self.tim_hs)).collect();
        if self.trai_gon {
            cot_trai::cot_so_gon(ui, "cot_so_hs", 1 + hien.len(), CAO_DONG_BANG, CAO_DAU_BANG, |i| if i == 0 { "∑".into() } else { (hien[i - 1] + 1).to_string() }, |i| if i == 0 { "Tất cả hồ sơ".into() } else { x.ten[hien[i - 1]].clone() }, |i| i == 0, |_| None, None);
            return;
        }
        let tong_trang: usize = x.so_trang.iter().flatten().sum();
        bat_dau_bang(ui);
        TableBuilder::new(ui)
            .cell_layout(egui::Layout::left_to_right(Align::Center))
            .column(Column::exact(28.0))
            .column(Column::remainder().at_least(60.0).clip(true))
            .columns(Column::exact(44.0), 3)
            .column(Column::exact(40.0))
            .header(CAO_DAU_BANG, |mut h| {
                for (i, t) in ["#", "Hồ sơ", "Trang", "Index", "Trắng", "VB"].into_iter().enumerate() {
                    h.col(|ui| o_so(ui, RichText::new(t).color(CHU_PHU), i != 1));
                }
            })
            .body(|body| {
                body.rows(CAO_DONG_BANG, 1 + hien.len(), |mut row| {
                    let i = row.index();
                    let (so, ten, trang) = if i == 0 {
                        (String::new(), RichText::new("Tất cả").dam(), (tong_trang > 0).then(|| RichText::new(so_nguyen(tong_trang)).dam()))
                    } else {
                        let f = hien[i - 1];
                        ((f + 1).to_string(), RichText::new(&x.ten[f]), x.so_trang[f].map(|n| RichText::new(so_nguyen(n))))
                    };
                    let vach = if i == 0 { VIEN_NHAT } else { VACH_DONG };
                    row.col(|ui| {
                        ke_duoi(ui, vach);
                        o_so(ui, RichText::new(so).color(CHU_PHU), true);
                    });
                    row.col(|ui| {
                        ke_duoi(ui, vach);
                        ui.add_space(LE_O_BANG);
                        ui.add(egui::Label::new(ten).truncate());
                    });
                    row.col(|ui| {
                        ke_duoi(ui, vach);
                        if let Some(t) = trang {
                            o_so(ui, t, true);
                        }
                    });
                    for _ in 0..3 {
                        row.col(|ui| ke_duoi(ui, vach));
                    }
                });
            });
    }
}

pub(crate) const CAO_DAU_BANG: f32 = 28.0;
pub(crate) const CAO_DONG_BANG: f32 = 28.0;
/// Vạch mảnh giữa các dòng bảng (#F0F0F0).
pub(crate) const VACH_DONG: Color32 = Color32::from_rgb(0xF0, 0xF0, 0xF0);

/// Trước `TableBuilder` của cột trái: nền xám dải tiêu đề + viền dưới, dòng chọn nền xanh nhạt, bỏ khoảng cách dọc.
pub(crate) fn bat_dau_bang(ui: &mut egui::Ui) {
    let dau = Rect::from_min_size(ui.cursor().min, egui::vec2(ui.available_width(), CAO_DAU_BANG));
    ui.painter().rect_filled(dau, 0.0, NEN_TIEU_DE);
    ui.painter().hline(dau.x_range(), dau.bottom() - 0.5, Stroke::new(1.0, VIEN_NHAT));
    ui.visuals_mut().selection.bg_fill = NEN_TAB_CHON;
    // Cột sát nhau (lề chữ nằm trong ô) để vạch dòng và nền dòng chọn liền một dải
    ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
    // Chữ trong ô không bắt chuột (mặc định egui cho bôi chọn chữ) → bấm chỗ nào trên dòng cũng chọn dòng
    ui.style_mut().interaction.selectable_labels = false;
}

/// Panel cột trái: mở rộng = kéo đổi độ rộng 160–520 px; thu gọn = cố định 36 px (id riêng để không đè độ rộng đã nhớ).
pub(super) fn cot_trai_panel(id: &'static str, gon: bool, rong: f32) -> egui::Panel {
    let khung = egui::Frame::new().fill(Color32::WHITE);
    if gon {
        egui::Panel::left(egui::Id::unique(id).with("gon")).resizable(false).exact_size(cot_trai::RONG_GON).frame(khung)
    } else {
        egui::Panel::left(id).resizable(true).default_size(rong).size_range(160.0..=520.0).frame(khung)
    }
}

/// Nền dòng hồ sơ (cột trái) chứa trang đang chọn ở lưới — nhạt hơn nền dòng đang lọc.
pub(super) const NEN_FILE_DANG_XEM: Color32 = Color32::from_rgb(0xE3, 0xEE, 0xFB);

/// Lề chữ hai bên trong ô bảng.
pub(super) const LE_O_BANG: f32 = 5.0;

/// Ô bảng cột trái: số canh giữa (`giua`), chữ canh trái.
pub(crate) fn o_so(ui: &mut egui::Ui, chu: RichText, giua: bool) {
    if giua {
        ui.centered_and_justified(|ui| {
            ui.add(egui::Label::new(chu).truncate());
        });
    } else {
        ui.add_space(LE_O_BANG);
        ui.add(egui::Label::new(chu).truncate());
    }
}

/// Vạch dưới ô.
pub(crate) fn ke_duoi(ui: &egui::Ui, mau: Color32) {
    let r = ui.max_rect();
    ui.painter().hline(r.x_range(), r.bottom() - 0.5, Stroke::new(1.0, mau));
}
