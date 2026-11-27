//! Bảng chi tiết từng trang: cột, ô căn lề, dòng chân (thời gian đếm, số dòng / số file).

use std::path::Path;
use std::time::Duration;

use eframe::egui::{self, Align, Color32, Layout, Margin, RichText, Stroke};
use egui_extras::{Column, TableBuilder};

use super::{BoLoc, DongBang, UngDung, DO_SAM, SO_COT};
use crate::giao_dien::chon_thu_muc::mo_bang_he_dieu_hanh;
use crate::giao_dien::chu_de::{ChuDam, CHU, CHU_PHU, NEN_TIEU_DE, NEN_XEN_KE, VIEN, VIEN_NHAT, XANH_COBALT};
use crate::giao_dien::dinh_dang::so_nguyen;

#[derive(Clone, Copy, PartialEq)]
enum CanLe {
    Trai,
    Giua,
    Phai,
}

/// Lề trái/phải trong mỗi ô để chữ không sát mép
const LE_O: f32 = 8.0;
const CAO_TIEU_DE: f32 = 26.0;
const CAO_DONG: f32 = 22.0;

/// Làm tròn một kích thước (điểm) về số pixel nguyên theo tỷ lệ màn hình.
/// Windows phóng 125%/175% làm 22pt = 27,5px → các hàng bị vẽ luân phiên 27/28px, nhìn to bé không đều.
fn tron_pixel(ui: &egui::Ui, diem: f32) -> f32 {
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

impl UngDung {
    pub(super) fn bang_ket_qua(&mut self, ui: &mut egui::Ui) {
        let khung = egui::Frame::new().fill(Color32::WHITE).inner_margin(Margin::symmetric(2, 0));
        let khung_bang = khung.show(ui, |ui| {
            // Thanh tab lọc là phần trên cùng của bảng, ngay sau là tiêu đề cột
            self.thanh_tab_loc(ui);
            ui.add_space(-ui.spacing().item_spacing.y);
            if self.dong.is_empty() {
                // Đã chọn thư mục (chưa đếm): thay lời giới thiệu bằng lời nhắc bước tiếp theo
                let nhac = if self.dang_dem.is_some() {
                    Some("Đang đọc file…")
                } else if self.quet_pdf.is_some() {
                    Some("Đang tìm file PDF…")
                } else {
                    match self.so_pdf {
                        Some(0) => Some("Thư mục không có file PDF nào — chọn thư mục khác"),
                        Some(_) => Some("Bấm nút Đếm để thực hiện tiếp"),
                        None => None,
                    }
                };
                if let Some(chu) = nhac {
                    ui.allocate_ui_with_layout(ui.available_size(), Layout::centered_and_justified(egui::Direction::TopDown), |ui| {
                        ui.label(RichText::new(chu).color(CHU_PHU));
                    });
                } else {
                    let bam = crate::giao_dien::gioi_thieu::ve(ui, &crate::giao_dien::gioi_thieu::DEM);
                    // Khung trắng kéo hết chiều cao (như các màn khác), không dừng ngay dưới khối giới thiệu
                    ui.allocate_space(ui.available_size());
                    if bam == Some(crate::giao_dien::gioi_thieu::Bam::Chon) {
                        // Link "Chọn" trong giới thiệu = nút Chọn
                        if let Some(p) = rfd::FileDialog::new().set_title("Chọn thư mục chứa PDF").pick_folder() {
                            self.chon_thu_muc(p.display().to_string(), ui.ctx());
                        }
                    }
                }
                return;
            }
            let bo_loc = self.bo_loc;
            let loc: Option<Vec<usize>> = self.dong_hien().map(<[usize]>::to_vec);
            let so_dong = loc.as_ref().map_or(self.dong.len(), Vec::len);
            // Số file pdf trong phần đang hiển thị: không lọc thì lấy tổng (O(1)),
            // có lọc thì đếm file khác nhau trong danh sách đã lọc (nhỏ)
            let so_file = match &loc {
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
            };
            // Chừa chỗ cho dòng chân (số dòng / số file) ở đáy bảng: bảng chiếm phần còn lại
            const CAO_CHAN: f32 = 28.0;
            // Khe giữa các dòng và chiều cao dòng/tiêu đề/chân làm tròn về pixel nguyên để mọi hàng cao bằng nhau
            let khe = tron_pixel(ui, ui.spacing().item_spacing.y);
            ui.spacing_mut().item_spacing.y = khe;
            let cao_tieu_de = tron_pixel(ui, CAO_TIEU_DE);
            let cao_dong = tron_pixel(ui, CAO_DONG + khe) - khe;
            let cao_chan = tron_pixel(ui, CAO_CHAN);
            let cao_bang = (ui.available_height() - cao_chan).max(60.0);
            let rong_bang = ui.available_width();
            let file_can_mo = ui.allocate_ui_with_layout(egui::vec2(rong_bang, cao_bang), Layout::top_down(Align::Min), |ui| {
                let mut file_can_mo: Option<String> = None;

                // Nền xám nhạt và đường kẻ dưới cho hàng tiêu đề
                let khe = ui.spacing().item_spacing.y;
                let vung_dau = egui::Rect::from_min_size(ui.cursor().min - egui::vec2(2.0, 0.0), egui::vec2(ui.available_width() + 4.0, cao_tieu_de + khe / 2.0));
                ui.painter().rect_filled(vung_dau, 0.0, NEN_TIEU_DE);
                ui.painter().hline(vung_dau.x_range(), vung_dau.bottom(), Stroke::new(1.0, VIEN_NHAT));

                // resizable: kéo mép cột để đổi độ rộng; dùng Column::initial để cột co giãn được
                // Có dòng mới (đang đếm, hoặc đợt cuối tới cùng khung hình với "Xong"): cuộn theo dòng mới nhất.
                // Vẽ thêm một khung để bảng biết kích thước nội dung mới rồi mới cuộn chắc chắn
                let cuon_cuoi = so_dong > 0 && (self.dang_dem.is_some() || self.dong.len() != self.so_dong_da_cuon);
                if cuon_cuoi {
                    ui.ctx().request_repaint();
                }
                // striped: bảng tự tô xen kẽ theo đúng bước dòng (tự vẽ theo ô sẽ lệch trên Windows)
                let mut bang = TableBuilder::new(ui).striped(true).resizable(true).stick_to_bottom(true).auto_shrink(false).cell_layout(Layout::left_to_right(Align::Center));
                if cuon_cuoi {
                    bang = bang.scroll_to_row(so_dong - 1, Some(Align::BOTTOM));
                }
            for (_, _, rong) in COT_BANG {
                bang = bang.column(match rong {
                    Some(w) => Column::initial(w).at_least(36.0).clip(true),
                    None => Column::remainder().at_least(120.0).clip(true),
                });
            }
            bang.header(cao_tieu_de, |mut h| {
                for (ten, can, _) in COT_BANG.iter() {
                    h.col(|ui| o_bang(ui, RichText::new(*ten), *can));
                }
            })
            .body(|body| {
                body.rows(cao_dong, so_dong, |mut row| {
                    let i = loc.as_ref().map_or(row.index(), |v| v[row.index()]);
                    match &self.dong[i] {
                        DongBang::Loi(duong_dan) => {
                            let ten = Path::new(duong_dan).file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| duong_dan.clone());
                            row.col(|ui| {
                                o_bang(ui,RichText::new("—").color(CHU_PHU), CanLe::Giua);
                            });
                            row.col(|ui| {
                                ui.add_space(LE_O);
                                ui.add(egui::Label::new(RichText::new(&ten).color(DO_SAM)).truncate()).on_hover_text(duong_dan);
                            });
                            for _ in 2..SO_COT - 1 {
                                row.col(|_| {});
                            }
                            row.col(|ui| o_bang(ui, RichText::new("Không mở được file").color(DO_SAM), CanLe::Trai));
                        }
                        DongBang::Trang { o, kho, .. } => {
                            let (duong_dan, so_trang) = o[1].rsplit_once(" => trang: ").unwrap_or((&o[1], ""));
                            let ten = Path::new(duong_dan).file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                            // Khi lọc theo khổ: in đậm các trang đúng khổ đó
                            let dam = matches!(bo_loc, BoLoc::Kho(k) if *kho == Some(k));
                            let chu = |s: &str| if dam { RichText::new(s).dam() } else { RichText::new(s) };
                            row.col(|ui| {
                                o_bang(ui,chu(&o[0]).color(CHU_PHU), CanLe::Giua);
                            });
                            row.col(|ui| {
                                ui.add_space(LE_O);
                                let lien_ket = ui.add(egui::Label::new(chu(&ten)).truncate().sense(egui::Sense::click())).on_hover_text(format!("{duong_dan}\nBấm để mở file PDF"));
                                let lien_ket = lien_ket.on_hover_cursor(egui::CursorIcon::PointingHand);
                                if lien_ket.hovered() {
                                    let r = lien_ket.rect;
                                    ui.painter().hline(r.x_range(), r.bottom() - 1.0, Stroke::new(1.0, CHU));
                                }
                                if lien_ket.clicked() {
                                    file_can_mo = Some(duong_dan.to_string());
                                }
                            });
                            // Cột 2..6: Trang, Chiều rộng, Chiều cao, Hướng, Khổ
                            let gia_tri = [so_trang, &o[2], &o[3], &o[4], &o[5]];
                            for (c, gt) in gia_tri.into_iter().enumerate() {
                                row.col(|ui| o_bang(ui, chu(gt), COT_BANG[c + 2].1));
                            }
                            // Ký số (o[8]) đứng trước DPI: "Có" tô xanh cobalt; còn lại ("Không"/"-") để đen
                            let mau_ky = if o[8] == "Có" { XANH_COBALT } else { CHU };
                            row.col(|ui| o_bang(ui, RichText::new(&o[8]).color(mau_ky), CanLe::Giua));
                            row.col(|ui| o_bang(ui, chu(&o[6]), CanLe::Giua)); // DPI
                            row.col(|ui| o_bang(ui, RichText::new(&o[7]).color(DO_SAM), CanLe::Trai)); // Cảnh báo
                        }
                    }
                });
                });

                file_can_mo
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
