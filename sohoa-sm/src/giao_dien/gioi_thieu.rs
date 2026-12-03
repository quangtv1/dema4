//! Màn mở mặc định (chưa có dữ liệu) của từng chức năng (trạng thái trung gian của Sinh mục lục, Bóc tách): tên chức năng, mô tả ngắn,
//! 3 bước trong 3 thẻ vuông (vạch xanh mảnh mép trên, số thứ tự ô xám).
//! Link trong lời giới thiệu ("Chọn", "Mô hình đọc"…) trả về `Bam` để màn gọi đúng việc như bấm nút.

use eframe::egui::{self, Align, Color32, Margin, Rect, RichText, Sense, Stroke, StrokeKind};

use crate::giao_dien::logo_chuc_nang::{self, Logo};
use crate::giao_dien::chu_de::{co, khung, ChuDam, CHU, CHU_PHU, NEN, VIEN, XANH_COBALT};

/// Link người dùng bấm trong lời giới thiệu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bam {
    Chon,
    /// Bóc tách: tới ô Mô hình đọc / Loại tài liệu / tab Trường dữ liệu.
    MoHinh,
    LoaiTaiLieu,
    TruongDuLieu,
}

/// Một đoạn chữ trong thân thẻ bước: chữ thường hoặc link.
pub enum Doan {
    Chu(&'static str),
    Dam(&'static str),
    Link(&'static str, Bam),
}

pub struct Buoc {
    pub ten: &'static str,
    pub than: &'static [Doan],
}

pub struct GioiThieu {
    pub tieu_de: &'static str,
    pub mo_ta: &'static str,
    pub buoc: [Buoc; 3],
    /// Logo lớn trên tiêu đề — nhìn là biết đang ở chức năng nào.
    pub logo: Logo,
}

pub const MUC_LUC: GioiThieu = GioiThieu {
    tieu_de: "Sinh mục lục hồ sơ",
    mo_ta: "Sinh mục lục văn bản cho từng hồ sơ từ file biên mục Excel/CSV theo mẫu DOCX của đơn vị; xem mẫu, xem trước từng hồ sơ, xuất DOCX hàng loạt.",
    buoc: [
        Buoc { ten: "Chọn file biên mục", than: &[Doan::Chu("Bấm "), Doan::Link("Chọn", Bam::Chon), Doan::Chu("; mỗi văn bản một dòng, các dòng cùng hồ sơ nằm liền nhau.")] },
        Buoc { ten: "Chọn mẫu, ghép biến", than: &[Doan::Chu("Tab Mẫu xem biến của mẫu; biến tự khớp tên cột, bấm ô Lấy từ để sửa.")] },
        Buoc { ten: "Sinh mục lục", than: &[Doan::Chu("Tab Kết quả xem từng hồ sơ; mỗi hồ sơ một file DOCX.")] },
    ],
    logo: Logo::MucLuc,
};

pub const BOC_TACH: GioiThieu = GioiThieu {
    tieu_de: "Bóc tách dữ liệu",
    mo_ta: "Đọc văn bản PDF bằng AI để lấy số ký hiệu, ngày tháng, trích yếu, cơ quan ban hành, người ký…; kết quả ghi ra Excel và Google Sheet, dùng làm file biên mục cho Sinh mục lục.",
    buoc: [
        Buoc { ten: "Chọn nguồn văn bản", than: &[Doan::Chu("Thư mục trên máy, Google Drive, Google Cloud Storage hoặc kho S3; bấm "), Doan::Link("Chọn", Bam::Chon), Doan::Chu(".")] },
        Buoc { ten: "Chọn mô hình đọc", than: &[Doan::Chu("Máy chủ nội bộ, Gemini, Claude, GPT… ở ô "), Doan::Link("Mô hình đọc", Bam::MoHinh), Doan::Chu("; khai khoá ở Cấu hình.")] },
        Buoc { ten: "Chọn loại tài liệu", than: &[Doan::Chu("Chọn ở ô "), Doan::Link("Loại tài liệu", Bam::LoaiTaiLieu), Doan::Chu("; tab "), Doan::Link("Trường dữ liệu", Bam::TruongDuLieu), Doan::Chu(" xem, thử đọc, rồi bấm "), Doan::Dam("Bắt đầu"), Doan::Chu(".")] },
    ],
    logo: Logo::BocTach,
};

const RONG_MO_TA: f32 = 560.0;
const KICH_LOGO: f32 = 68.0;
const RONG_THE: f32 = 160.0;
const KHE_THE: f32 = 14.0;
const CAO_THE: f32 = 96.0;

/// Vẽ vào vùng còn trống của `ui`, làm nổi thẻ bước `noi_bat` (1-based) — bước người dùng cần làm tiếp.
pub fn ve_noi_bat(ui: &mut egui::Ui, gt: &GioiThieu, noi_bat: Option<usize>) -> Option<Bam> {
    ve_trang_thai(ui, gt, noi_bat, [false; 3])
}

/// Như `ve_noi_bat`, bước đã xong (`xong[i]`) hiện dấu ✓ nền xanh ở ô số.
pub fn ve_trang_thai(ui: &mut egui::Ui, gt: &GioiThieu, noi_bat: Option<usize>, xong: [bool; 3]) -> Option<Bam> {
    ve_than(ui, gt, noi_bat, xong)
}

/// Khối giới thiệu thuần (không kèm "Gần đây").
pub fn ve_than(ui: &mut egui::Ui, gt: &GioiThieu, noi_bat: Option<usize>, xong: [bool; 3]) -> Option<Bam> {
    let mut bam = None;
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        ui.add_space(36.0);
        ui.vertical_centered(|ui| {
            let (o, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), KICH_LOGO + 4.0), Sense::hover());
            logo_chuc_nang::ve(ui.painter(), Rect::from_center_size(egui::pos2(o.center().x, o.top() + KICH_LOGO / 2.0), egui::vec2(KICH_LOGO, KICH_LOGO)), gt.logo);
            ui.add_space(14.0);
            // Tiêu đề vẽ thẳng (không phải widget) để không trùng nhãn menu / tab cùng tên khi tìm theo accessibility
            let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), khung(22.0)), Sense::hover());
            ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, gt.tieu_de, egui::FontId::new(co(17.0), egui::FontFamily::Name(crate::giao_dien::chu_de::HO_FONT_DAM.into())), CHU);
            ui.add_space(4.0);
            ui.allocate_ui_with_layout(egui::vec2(RONG_MO_TA.min(ui.available_width()), 0.0), egui::Layout::top_down(Align::Center), |ui| {
                ui.add(egui::Label::new(RichText::new(gt.mo_ta).size(co(12.0)).color(CHU_PHU)).halign(Align::Center).wrap());
            });
            ui.add_space(16.0);
        });
        // 3 thẻ bước, căn giữa theo bề rộng
        let rong_hang = 3.0 * khung(RONG_THE) + 2.0 * KHE_THE;
        // 3 thẻ cao bằng nhau: lấy chiều cao thẻ cao nhất của khung hình trước
        let id_cao = egui::Id::unique("gt_cao_the").with(gt.tieu_de);
        let cao = ui.ctx().data(|d| d.get_temp::<f32>(id_cao)).unwrap_or(CAO_THE);
        let mut cao_moi = CAO_THE;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = KHE_THE;
            ui.add_space(((ui.available_width() - rong_hang) / 2.0).max(0.0));
            for (i, b) in gt.buoc.iter().enumerate() {
                let (x, h) = the_buoc(ui, i + 1, b, noi_bat == Some(i + 1), xong[i], cao);
                cao_moi = cao_moi.max(h);
                if x.is_some() {
                    bam = x;
                }
            }
        });
        if (cao_moi - cao).abs() > 0.5 {
            ui.ctx().data_mut(|d| d.insert_temp(id_cao, cao_moi));
            ui.ctx().request_repaint();
        }
    });
    bam
}

/// 1 thẻ bước: ô số xám, tên đậm, thân chữ (có thể chứa link). `noi` = bước cần làm tiếp: viền xanh, ô số xanh.
/// Trả (link vừa bấm, chiều cao nội dung thẻ) — `cao_min` = chiều cao chung của hàng thẻ.
fn the_buoc(ui: &mut egui::Ui, so: usize, b: &Buoc, noi: bool, xong: bool, cao_min: f32) -> (Option<Bam>, f32) {
    let mut bam = None;
    let mut cao_noi_dung = CAO_THE;
    let khung_the = egui::Frame::new().fill(Color32::WHITE).stroke(if noi { Stroke::new(1.5, XANH_COBALT) } else { Stroke::new(1.0, VIEN) }).inner_margin(Margin { left: 10, right: 10, top: 10, bottom: 12 });
    let r = khung_the.show(ui, |ui| {
        // Thẻ nằm trong hàng ngang: nội dung bên trong phải xếp dọc
        ui.vertical(|ui| {
        let tren = ui.cursor().top();
        ui.set_width(khung(RONG_THE) - 22.0);
        ui.set_min_height(cao_min);
        ui.spacing_mut().item_spacing.y = 0.0;
        let (o, _) = ui.allocate_exact_size(egui::Vec2::splat(khung(22.0)), Sense::hover());
        let (nen, vien, chu) = if xong { (crate::giao_dien::chu_de::XANH_LA, crate::giao_dien::chu_de::XANH_LA, Color32::WHITE) } else if noi { (XANH_COBALT, XANH_COBALT, Color32::WHITE) } else { (NEN, VIEN, CHU_PHU) };
        ui.painter().rect(o, 0.0, nen, Stroke::new(1.0, vien), StrokeKind::Inside);
        if xong {
            // Dấu ✓ vẽ nét (font giao diện không có ký tự ✓)
            let c = o.center();
            ui.painter().line(vec![c + egui::vec2(-5.0, 0.0), c + egui::vec2(-1.5, 3.5), c + egui::vec2(5.0, -4.0)], Stroke::new(1.8, Color32::WHITE));
        } else {
            ui.painter().text(o.center(), egui::Align2::CENTER_CENTER, so.to_string(), egui::FontId::proportional(co(12.0)), chu);
        }
        ui.add_space(6.0);
        ui.label(RichText::new(b.ten).size(co(12.0)).color(CHU).dam());
        ui.add_space(2.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            for d in b.than {
                match d {
                    Doan::Chu(c) => {
                        ui.label(RichText::new(*c).size(co(12.0)).color(CHU));
                    }
                    Doan::Dam(c) => {
                        ui.label(RichText::new(*c).size(co(12.0)).color(CHU).dam());
                    }
                    Doan::Link(c, x) => {
                        if ui.add(egui::Link::new(RichText::new(*c).size(co(12.0)).color(XANH_COBALT).underline())).clicked() {
                            bam = Some(*x);
                        }
                    }
                }
            }
        });
        cao_noi_dung = ui.cursor().top() - tren;
        });
    });
    // Vạch xanh mảnh mép trên thẻ
    let rect = r.response.rect;
    ui.painter().rect_filled(Rect::from_min_size(rect.min, egui::vec2(rect.width(), if noi { 3.0 } else { 2.0 })), 0.0, XANH_COBALT);
    (bam, cao_noi_dung)
}
