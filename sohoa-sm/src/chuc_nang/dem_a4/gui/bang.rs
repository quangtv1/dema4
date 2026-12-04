//! Bảng chi tiết từng trang: cột, ô căn lề, dòng chân (thời gian đếm, số dòng / số file).

use std::path::Path;
use std::time::Duration;

use eframe::egui::{self, Align, Color32, Layout, Margin, RichText, Stroke};
use egui_extras::{Column, TableBuilder, TableRow};

use super::{DongBang, UngDung, DO_SAM, SO_COT};
use crate::giao_dien::chon_thu_muc::mo_bang_he_dieu_hanh;
use crate::giao_dien::chu_de;
use crate::giao_dien::bang::{ke_duoi, VACH_DONG};
use crate::giao_dien::chu_de::{CHU, CHU_PHU, NEN_TIEU_DE, NEN_XEN_KE, VIEN, VIEN_NHAT, XANH_COBALT};
use crate::giao_dien::dinh_dang::so_nguyen;
use crate::giao_dien::rh;

#[derive(Clone, Copy, PartialEq)]
enum CanLe {
    Trai,
    Giua,
    Phai,
}

/// Lề trái/phải trong mỗi ô để chữ không sát mép
const LE_O: f32 = 8.0;
fn cao_tieu_de() -> f32 { chu_de::khung(26.0) }
fn cao_dong() -> f32 { chu_de::khung(22.0) }

/// Làm tròn một kích thước (điểm) về số pixel nguyên theo tỷ lệ màn hình.
/// Windows phóng 125%/175% làm 22pt = 27,5px → các hàng bị vẽ luân phiên 27/28px, nhìn to bé không đều.
pub(super) fn tron_pixel(ui: &egui::Ui, diem: f32) -> f32 {
    let ppp = ui.ctx().pixels_per_point();
    (diem * ppp).round() / ppp
}
/// Các cột bảng chi tiết: tên, căn lề, độ rộng (None = cột File giãn theo cửa sổ)
const COT_BANG: [(&str, CanLe, Option<f32>); SO_COT] = [
    ("STT", CanLe::Giua, Some(76.0)),
    ("File (bấm để mở)", CanLe::Trai, None),
    ("Trang", CanLe::Phai, Some(48.0)),
    ("Chiều rộng", CanLe::Phai, Some(78.0)),
    ("Chiều cao", CanLe::Phai, Some(78.0)),
    ("Hướng", CanLe::Giua, Some(68.0)),
    ("Khổ", CanLe::Giua, Some(52.0)),
    ("Ký số", CanLe::Giua, Some(84.0)),
    ("DPI", CanLe::Giua, Some(58.0)),
    ("Cảnh báo", CanLe::Trai, Some(176.0)),
];

/// Một ô bảng có lề hai bên và căn trái / giữa / phải
fn o_bang(ui: &mut egui::Ui, chu: RichText, can: CanLe) {
    let nhan = egui::Label::new(chu).truncate();
    match can {
        CanLe::Trai => {
            ui.add_space(LE_O);
            ui.add(nhan);
        }
        CanLe::Giua => {
            ui.with_layout(Layout::centered_and_justified(egui::Direction::LeftToRight), |ui| ui.add(nhan));
        }
        CanLe::Phai => {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(LE_O);
                ui.add(nhan);
            });
        }
    }
}

/// Cell của một dòng bảng; mẫu Red Hat kẻ vạch mảnh dưới mỗi ô để các dòng liền một dải
fn cot(row: &mut TableRow<'_, '_>, rh: bool, noi_dung: impl FnOnce(&mut egui::Ui)) {
    row.col(|ui| {
        noi_dung(ui);
        if rh {
            ke_duoi(ui, VACH_DONG);
        }
    });
}

impl UngDung {
    /// Lời nhắc bước tiếp theo khi bảng chưa có dòng nào
    pub(super) fn nhac_bang_trong(&self) -> &'static str {
        if self.dang_dem.is_some() {
            "Đang đọc file…"
        } else if self.quet_pdf.is_some() {
            "Đang tìm file PDF…"
        } else {
            match self.so_pdf {
                Some(0) => "Thư mục không có file PDF nào — chọn thư mục khác",
                Some(_) => "Bấm nút Đếm để thực hiện tiếp",
                None => "Không đọc được thư mục — kiểm tra đường dẫn hoặc bấm Chọn",
            }
        }
    }

    /// Số file pdf trong phần đang hiển thị: không lọc thì lấy tổng (O(1)),
    /// có lọc thì đếm file khác nhau trong danh sách đã lọc (nhỏ)
    pub(super) fn so_file_hien(&self, loc: Option<&[usize]>) -> usize {
        match loc {
            None => self.tien_do.map_or(0, |(d, _)| d),
            Some(v) => {
                let mut files = std::collections::HashSet::new();
                let mut loi = 0usize;
                for &i in v {
                    match &self.dong[i] {
                        DongBang::Trang { file, .. } => {
                            files.insert(*file);
                        }
                        DongBang::Loi(_) => loi += 1,
                    }
                }
                files.len() + loi
            }
        }
    }

    /// Bảng chi tiết từng trang trong `ui` (tiêu đề cột + các dòng, cuộn theo dòng mới). `rh` = mẫu Red Hat: không tô xen kẽ,
    /// vạch mảnh giữa các dòng, tên file màu nhấn. Trả về file vừa được bấm để mở.
    pub(super) fn bang_chi_tiet(&self, ui: &mut egui::Ui, loc: Option<&[usize]>, so_dong: usize, cao_tieu_de: f32, cao_dong: f32, rh: bool) -> Option<String> {
        let mut file_can_mo: Option<String> = None;
        let mau_nhan = chu_de::nhan(ui.ctx()).chinh;
        // resizable: kéo mép cột để đổi độ rộng; dùng Column::initial để cột co giãn được
        // Có dòng mới (đang đếm, hoặc đợt cuối tới cùng khung hình với "Xong"): cuộn theo dòng mới nhất.
        // Vẽ thêm một khung để bảng biết kích thước nội dung mới rồi mới cuộn chắc chắn
        let cuon_cuoi = so_dong > 0 && (self.dang_dem.is_some() || self.dong.len() != self.so_dong_da_cuon);
        if cuon_cuoi {
            ui.ctx().request_repaint();
        }
        if rh {
            // Red Hat: không vạch dọc giữa các cột (vạch hiện lại khi rê / kéo mép cột để đổi độ rộng)
            ui.visuals_mut().widgets.noninteractive.bg_stroke = Stroke::NONE;
        }
        // striped: bảng tự tô xen kẽ theo đúng bước dòng (tự vẽ theo ô sẽ lệch trên Windows)
        let cao_con = ui.available_height();
        let mut bang = TableBuilder::new(ui).striped(!rh).resizable(true).stick_to_bottom(true).auto_shrink(false).cell_layout(Layout::left_to_right(Align::Center));
        if cuon_cuoi {
            bang = bang.scroll_to_row(so_dong - 1, Some(Align::BOTTOM));
        }
        if rh {
            // Red Hat: bảng phủ hết chỗ còn lại của khối (kể cả khi ít dòng)
            bang = bang.min_scrolled_height((cao_con - cao_tieu_de).max(0.0));
        }
        for (c, (_, _, rong)) in COT_BANG.iter().enumerate() {
            bang = bang.column(match rong {
                // Red Hat: cột số không co dưới độ rộng nội dung; phần dư dồn cho cột File và cột Cảnh báo (cột cuối giãn)
                Some(_) if rh && c == SO_COT - 1 => Column::remainder().at_least(150.0).clip(true),
                Some(w) if rh => Column::initial(*w).at_least(*w).clip(true),
                Some(w) => Column::initial(*w).at_least(36.0).clip(true),
                None => Column::remainder().at_least(120.0).clip(true),
            });
        }
        let (mau_loi, mau_canh_bao) = if rh { (rh::DO, rh::DO) } else { (DO_SAM, DO_SAM) };
        bang.header(cao_tieu_de, |mut h| {
            for (ten, can, _) in COT_BANG.iter() {
                h.col(|ui| {
                    o_bang(ui, if rh { RichText::new(*ten).color(rh::CHU_PHU) } else { RichText::new(*ten) }, *can);
                    if rh {
                        ke_duoi(ui, VIEN_NHAT);
                    }
                });
            }
        })
        .body(|body| {
            body.rows(cao_dong, so_dong, |mut row| {
                let i = loc.map_or(row.index(), |v| v[row.index()]);
                match &self.dong[i] {
                    DongBang::Loi(duong_dan) => {
                        let ten = Path::new(duong_dan).file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| duong_dan.clone());
                        cot(&mut row, rh, |ui| o_bang(ui, RichText::new("—").color(CHU_PHU), CanLe::Giua));
                        cot(&mut row, rh, |ui| {
                            ui.add_space(LE_O);
                            ui.add(egui::Label::new(RichText::new(&ten).color(mau_loi)).truncate()).on_hover_text(duong_dan);
                        });
                        for _ in 2..SO_COT - 1 {
                            cot(&mut row, rh, |_| {});
                        }
                        cot(&mut row, rh, |ui| o_bang(ui, RichText::new("Không mở được file").color(mau_loi), CanLe::Trai));
                    }
                    DongBang::Trang { o, .. } => {
                        let (duong_dan, so_trang) = o[1].rsplit_once(" => trang: ").unwrap_or((&o[1], ""));
                        let ten = Path::new(duong_dan).file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                        let chu = |s: &str| RichText::new(s);
                        cot(&mut row, rh, |ui| o_bang(ui, chu(&o[0]).color(CHU_PHU), CanLe::Giua));
                        cot(&mut row, rh, |ui| {
                            ui.add_space(LE_O);
                            let ten_chu = if rh { chu(&ten).color(mau_nhan) } else { chu(&ten) };
                            let lien_ket = ui.add(egui::Label::new(ten_chu).truncate().sense(egui::Sense::click())).on_hover_text(format!("{duong_dan}\nBấm để mở file PDF"));
                            let lien_ket = lien_ket.on_hover_cursor(egui::CursorIcon::PointingHand);
                            if lien_ket.hovered() {
                                let r = lien_ket.rect;
                                ui.painter().hline(r.x_range(), r.bottom() - 1.0, Stroke::new(1.0, if rh { mau_nhan } else { CHU }));
                            }
                            if lien_ket.clicked() {
                                file_can_mo = Some(duong_dan.to_string());
                            }
                        });
                        // Cột 2..6: Trang, Chiều rộng, Chiều cao, Hướng, Khổ
                        let gia_tri = [so_trang, &o[2], &o[3], &o[4], &o[5]];
                        for (c, gt) in gia_tri.into_iter().enumerate() {
                            // Khổ (c = 4) chữ đậm ở mẫu Red Hat
                            let chu_o = if rh && c == 4 { chu(gt).font(rh::dam(13.5)) } else { chu(gt) };
                            cot(&mut row, rh, |ui| o_bang(ui, chu_o, COT_BANG[c + 2].1));
                        }
                        // Ký số (o[8]) đứng trước DPI: "Có" tô xanh cobalt (Cổ điển); còn lại ("Không"/"-") để đen
                        let mau_ky = if o[8] == "Có" && !rh { XANH_COBALT } else { CHU };
                        cot(&mut row, rh, |ui| o_bang(ui, RichText::new(&o[8]).color(mau_ky), CanLe::Giua));
                        cot(&mut row, rh, |ui| o_bang(ui, chu(&o[6]), CanLe::Giua)); // DPI
                        cot(&mut row, rh, |ui| o_bang(ui, RichText::new(&o[7]).color(mau_canh_bao), CanLe::Trai)); // Cảnh báo
                    }
                }
            });
        });
        file_can_mo
    }

    pub(super) fn bang_ket_qua(&mut self, ui: &mut egui::Ui) {
        let khung = egui::Frame::new().fill(Color32::WHITE).inner_margin(Margin::symmetric(2, 0));
        let khung_bang = khung.show(ui, |ui| {
            // Thanh tab lọc là phần trên cùng của bảng, ngay sau là tiêu đề cột
            self.thanh_tab_loc(ui);
            ui.add_space(-ui.spacing().item_spacing.y);
            if self.dong.is_empty() {
                // Đã chọn thư mục (chưa đếm): lời nhắc bước tiếp theo
                let nhac = self.nhac_bang_trong();
                ui.allocate_ui_with_layout(ui.available_size(), Layout::centered_and_justified(egui::Direction::TopDown), |ui| {
                    ui.label(RichText::new(nhac).color(CHU_PHU));
                });
                return;
            }
            let loc: Option<Vec<usize>> = self.dong_hien().map(<[usize]>::to_vec);
            let so_dong = loc.as_ref().map_or(self.dong.len(), Vec::len);
            let so_file = self.so_file_hien(loc.as_deref());
            // Chừa chỗ cho dòng chân (số dòng / số file) ở đáy bảng: bảng chiếm phần còn lại
            fn cao_chan() -> f32 { chu_de::khung(28.0) }
            // Khe giữa các dòng và chiều cao dòng/tiêu đề/chân làm tròn về pixel nguyên để mọi hàng cao bằng nhau
            let khe = tron_pixel(ui, ui.spacing().item_spacing.y);
            ui.spacing_mut().item_spacing.y = khe;
            let cao_tieu_de = tron_pixel(ui, cao_tieu_de());
            let cao_dong = tron_pixel(ui, cao_dong() + khe) - khe;
            let cao_chan = tron_pixel(ui, cao_chan());
            let cao_bang = (ui.available_height() - cao_chan).max(60.0);
            let rong_bang = ui.available_width();
            let file_can_mo = ui.allocate_ui_with_layout(egui::vec2(rong_bang, cao_bang), Layout::top_down(Align::Min), |ui| {
                // Nền xám nhạt và đường kẻ dưới cho hàng tiêu đề
                let khe = ui.spacing().item_spacing.y;
                let vung_dau = egui::Rect::from_min_size(ui.cursor().min - egui::vec2(2.0, 0.0), egui::vec2(ui.available_width() + 4.0, cao_tieu_de + khe / 2.0));
                ui.painter().rect_filled(vung_dau, 0.0, NEN_TIEU_DE);
                ui.painter().hline(vung_dau.x_range(), vung_dau.bottom(), Stroke::new(1.0, VIEN_NHAT));
                self.bang_chi_tiet(ui, loc.as_deref(), so_dong, cao_tieu_de, cao_dong, false)
            })
            .inner;

            self.so_dong_da_cuon = self.dong.len();
            if let Some(p) = file_can_mo {
                mo_bang_he_dieu_hanh(Path::new(&p));
            }

            // Dòng chân: nền xám mờ, canh giữa theo chiều dọc.
            // Trái: thời gian đếm (chạy khi đang đếm, giữ lại khi xong) · Phải: số dòng / số file đang hiển thị
            egui::Frame::new().fill(NEN_XEN_KE).inner_margin(Margin { left: 10, right: 12, top: 0, bottom: 0 }).show(ui, |ui| {
                let rong = ui.available_width();
                ui.allocate_ui_with_layout(egui::vec2(rong, cao_chan), Layout::left_to_right(Align::Center), |ui| {
                    // Đồng hồ: khi đang đếm thì chạy; đếm xong vẫn hiện nếu bảng có kết quả
                    let giay = match &self.dang_dem {
                        Some(d) => Some(d.bat_dau.elapsed().as_secs()),
                        None if !self.dong.is_empty() => self.thoi_gian_dem.map(|t| t.as_secs()),
                        None => None,
                    };
                    if let Some(s) = giay {
                        // Không xuống dòng: dòng chân chỉ cao một dòng, chữ bị gói sẽ mất phần sau
                        ui.add(egui::Label::new(RichText::new(format!("Thời gian đếm: {}:{:02}", s / 60, s % 60)).small().color(CHU_PHU)).extend());
                        if self.dang_dem.is_some() {
                            // Ép vẽ lại đều đặn để đồng hồ chạy ngay cả khi chưa có dòng mới
                            ui.ctx().request_repaint_after(Duration::from_millis(250));
                        }
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let chan = format!("Hiển thị: {} dòng ; {} file pdf", so_nguyen(so_dong), so_nguyen(so_file));
                        ui.add(egui::Label::new(RichText::new(chan).small().color(CHU_PHU)).extend());
                    });
                });
            });
        });
        // Vẽ viền sau cùng, nằm trên nền tiêu đề và nền dòng xen kẽ, để viền liền ở mọi dòng
        ui.painter().rect_stroke(khung_bang.response.rect, 0.0, Stroke::new(1.0, VIEN), egui::StrokeKind::Inside);
    }
}
