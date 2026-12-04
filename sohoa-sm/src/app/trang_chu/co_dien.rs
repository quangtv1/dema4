//! Trang chủ mẫu Cổ điển: dải đầu xám trơn cao 84 (logo Sao Mai + tiêu đề cân trái), dòng "Chức năng" + nút bút chì, lưới
//! 5 cột giữ sẵn 4 hàng (20 ô; ô ngang nhỏ: icon nét đen bên trái + tên; ô chưa dùng là khung đứt), đường kẻ rồi khối thông
//! tin 3 cột chữ thường; thanh đáy Cổ điển (`chan_trang`). Không có khối "Làm tiếp gần đây" (lịch sử nằm ở trang chính từng
//! chức năng).
//!
//! Sắp xếp: bút chì → kéo một ô thả lên vị trí khác (hoặc chọn ô rồi ← →); thứ tự lưu chung `tc_thu_tu` với mẫu Red Hat.

use eframe::egui::{self, Color32, Pos2, Rect, Sense, Stroke, StrokeKind};

use super::red_hat::cat;
use super::{chuan_thu_tu, ChonTrangChu, TrangChu, CAC_O, O};
use crate::giao_dien::chu_de::{khung, MD_CHU, MD_XANH};
use crate::giao_dien::{icon_svg, logo_sao_mai, rh};

const CHU_PHU: Color32 = Color32::from_rgb(0x5b, 0x62, 0x6b);
const VIEN: Color32 = Color32::from_rgb(0xc9, 0xcd, 0xd3);
const NEN_DAI: Color32 = Color32::from_rgb(0xf1, 0xf2, 0xf4);
const VIEN_DAI: Color32 = Color32::from_rgb(0xdf, 0xe2, 0xe6);
const VIEN_TRONG: Color32 = Color32::from_rgb(0xd9, 0xdc, 0xe1);
const NEN_TRONG: Color32 = Color32::from_rgb(0xfa, 0xfb, 0xfc);
const NEN_RE: Color32 = Color32::from_rgb(0xf7, 0xfa, 0xff);
const NEN_THA: Color32 = Color32::from_rgb(0xee, 0xf4, 0xfc);
const CAM: Color32 = Color32::from_rgb(0xd9, 0x82, 0x2b);
const CHU_DEV: Color32 = Color32::from_rgb(0x9a, 0xa0, 0xa8);
const ICON_DEV: Color32 = Color32::from_rgb(0xb9, 0xbe, 0xc6);
const ICON_TIN: Color32 = Color32::from_rgb(0x4b, 0x55, 0x63);

const CAO_DAI: f32 = 84.0;
/// Bề rộng tối đa của khối nội dung; hai bên chừa 32.
const RONG_TOI_DA: f32 = 1180.0;
const LE: f32 = 32.0;
const CAO_O: f32 = 58.0;
const KHE: f32 = 10.0;
const RONG_O_MIN: f32 = 150.0;
const BO: f32 = 6.0;
const CAO_TIN: f32 = 37.0;

const TIN: [(&str, &str); 6] = [
    ("Xử lý ngay trên máy", "Riêng Bóc tách gửi ảnh tới mô hình đọc đã chọn"),
    ("Giữ nguyên file gốc", "Kết quả ghi ra thư mục riêng"),
    ("Lượt chạy", "Dùng chung mọi chức năng"),
    ("Định dạng hỗ trợ", "PDF scan · Excel · CSV · DOCX"),
    ("Hướng dẫn sử dụng", "Nhấn F1 hoặc Trợ giúp › Hướng dẫn"),
    ("Chạy hàng loạt", "Đếm / Tách bằng dòng lệnh"),
];

/// Icon nét đen của từng ô.
fn icon_o(khoa: &str) -> &'static str {
    match khoa {
        "dem" => "dem",
        "tach" => "keo",
        "muc_luc" => "muc_luc",
        "boc_tach" => "boc",
        "xoa_ghim" => "tab_xoa",
        "doi_ten" => "ten",
        "ky_so" => "ky",
        "aip" => "goi",
        "scan_canon" => "may_quet",
        _ => "web",
    }
}

/// Việc người dùng bấm ở dòng tiêu đề lưới.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Viec {
    Khong,
    VaoSua,
    MacDinh,
    Xong,
    /// Đổi số ô mỗi hàng.
    SoCot(usize),
}

#[derive(Clone, Copy, Default)]
struct TrangThaiO {
    re: bool,
    focus: bool,
    sua: bool,
    /// Chỗ của ô đang kéo (nội dung ẩn).
    cho_trong: bool,
    bong: bool,
}

/// Số hàng ô cố định của Cổ điển (Hiện đại 2 hàng): ô thứ 4 × số cột trở đi ẩn khỏi Trang chủ; khe còn trống trong
/// 4 hàng là khung đứt.
const SO_HANG: usize = 4;
/// Dải chữ ngăn ô hiện và ô ẩn (chỉ ở chế độ sắp xếp).
const CAO_DAI_AN: f32 = 28.0;

/// `toi_da` cột (người dùng chọn) khi đủ chỗ, bớt dần tới 2 khi ô hẹp hơn `RONG_O_MIN`.
fn so_cot(rong: f32, toi_da: usize) -> usize {
    (2..=toi_da.max(2)).rev().find(|&n| (rong - (n - 1) as f32 * KHE) / n as f32 >= RONG_O_MIN).unwrap_or(2)
}

/// Khe của `n` ô theo lưới `cot` cột từ góc trên trái (`x0`, `y0`). Ô từ thứ `hien` trở đi (ô ẩn) bắt đầu hàng mới,
/// lùi xuống thêm `CAO_DAI_AN` cho dải ngăn.
fn vi_tri(x0: f32, y0: f32, rong: f32, cot: usize, n: usize, hien: usize) -> Vec<Rect> {
    let w = (rong - (cot - 1) as f32 * KHE) / cot as f32;
    let hang_hien = hien.div_ceil(cot);
    (0..n)
        .map(|i| {
            let (hang, c, them) = if i < hien { (i / cot, i % cot, 0.0) } else { (hang_hien + (i - hien) / cot, (i - hien) % cot, khung(CAO_DAI_AN)) };
            Rect::from_min_size(egui::pos2(x0 + c as f32 * (w + KHE), y0 + them + hang as f32 * (CAO_O + KHE)), egui::vec2(w, CAO_O))
        })
        .collect()
}

impl TrangChu {
    /// Vẽ Trang chủ Cổ điển vào `ui` (đã có thanh menu phía trên).
    pub(super) fn ve_co_dien(&mut self, ui: &mut egui::Ui, thu_tu: &[String], so_cot_chon: usize) -> Option<ChonTrangChu> {
        crate::giao_dien::chan_trang::ve(ui, true);
        let mut chon = None;
        egui::CentralPanel::default().frame(egui::Frame::new().fill(Color32::WHITE)).show(ui, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| chon = self.noi_dung_co_dien(ui, thu_tu, so_cot_chon));
        });
        chon
    }

    fn noi_dung_co_dien(&mut self, ui: &mut egui::Ui, thu_tu: &[String], so_cot_chon: usize) -> Option<ChonTrangChu> {
        let ctx = ui.ctx().clone();
        let chuan = chuan_thu_tu(thu_tu);
        let vung = ui.max_rect();
        let top = ui.cursor().min.y;
        let rong = (vung.width() - 2.0 * LE).clamp(300.0, RONG_TOI_DA);
        let x0 = vung.center().x - rong / 2.0;
        let mut chon = None;

        // Esc: đang kéo → huỷ lần kéo, ở lại chế độ sửa; không thì thoát chế độ sửa
        if self.thu_tu_tam.is_some() && ctx.input(|i| i.key_pressed(egui::Key::Escape)) && !egui::Popup::is_any_open(&ctx) {
            if let Some(k) = self.keo.take() {
                self.thu_tu_tam = Some(k.truoc);
                ctx.stop_dragging();
            } else {
                chon = self.thoat_sua_gui(&chuan);
            }
        }

        let dai = Rect::from_min_size(egui::pos2(vung.left(), top), egui::vec2(vung.width(), CAO_DAI));
        dai_dau(ui, dai, x0);

        // Dòng "Chức năng"
        let y_dong = dai.bottom() + 11.0;
        match self.dong_tieu_de_co_dien(ui, x0, y_dong, rong, so_cot_chon) {
            Viec::SoCot(n) => chon = Some(ChonTrangChu::DoiSoCot(n as u8)),
            Viec::VaoSua => self.thu_tu_tam = Some(chuan.clone()),
            Viec::MacDinh => {
                self.thu_tu_tam = Some((0..CAC_O.len()).collect());
                self.keo = None;
                chon = Some(ChonTrangChu::MacDinh);
            }
            Viec::Xong => chon = self.thoat_sua_gui(&chuan),
            Viec::Khong => {}
        }

        // Lưới cố định 4 hàng: ô ngoài 4 × số cột ẩn (khi sắp xếp hiện mờ dưới dải ngăn); chỗ trống trong 4 hàng là khung đứt
        let y_luoi = y_dong + khung(28.0) + 10.0;
        let cot = so_cot(rong, so_cot_chon);
        let sua = self.thu_tu_tam.is_some();
        let hien = (SO_HANG * cot).min(CAC_O.len());
        let n_ve = if sua { CAC_O.len() } else { hien };
        let co_an = sua && hien < CAC_O.len();
        let khe = vi_tri(x0, y_luoi, rong, cot, CAC_O.len(), hien);
        for r in vi_tri(x0, y_luoi, rong, cot, SO_HANG * cot, SO_HANG * cot).iter().skip(hien) {
            ui.painter().rect_filled(*r, BO, NEN_TRONG);
            rh::vien_dut(ui.painter(), *r, BO, Stroke::new(1.0, VIEN_TRONG), 4.0, 3.0);
        }
        if co_an {
            let giua = khe[hien - 1].bottom() + KHE + (khung(CAO_DAI_AN) - KHE) / 2.0;
            let g = ui.painter().layout_no_wrap(format!("Ẩn khỏi Trang chủ ({}) · vẫn mở được ở menu Chức năng · kéo lên trên để hiện", CAC_O.len() - hien), rh::chu(12.0), ICON_TIN);
            ui.painter().hline(egui::Rangef::new(x0 + g.size().x + 10.0, x0 + rong), giua, Stroke::new(1.0, VIEN_TRONG));
            ui.painter().galley(egui::pos2(x0, giua - g.size().y / 2.0), g, ICON_TIN);
        }
        let mut thu_tu_ve = self.thu_tu_tam.clone().unwrap_or_else(|| chuan.clone());
        let khe_o = &khe[..CAC_O.len()];
        let mut tra_loi: Vec<(usize, usize, egui::Response)> = Vec::new();
        for (vt, &oi) in thu_tu_ve.iter().enumerate().take(n_ve) {
            let o = &CAC_O[oi];
            let r = khe_o[vt];
            let id = ui.scope_id().with(("tc_o", o.khoa));
            let sense = if sua {
                Sense::click_and_drag()
            } else if o.cn.is_some() {
                Sense::click()
            } else {
                Sense::hover()
            };
            let ph = ui.interact(r, id, sense);
            ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, o.ten));
            if sua {
                // Mũi tên ← → là lệnh đổi chỗ của ô, không để egui dời focus sang ô bên cạnh
                ui.memory_mut(|m| m.set_focus_lock_filter(id, egui::EventFilter { horizontal_arrows: true, ..Default::default() }));
            }
            ve_o(ui, r, o, TrangThaiO { re: ph.hovered(), focus: ph.has_focus(), sua, cho_trong: self.keo.as_ref().is_some_and(|k| k.khoa == o.khoa), bong: false });
            if vt >= hien {
                ui.painter().rect_filled(r, BO, Color32::from_rgba_unmultiplied(255, 255, 255, 150));
            }
            if sua {
                if ph.hovered() {
                    ctx.set_cursor_icon(if ph.dragged() { egui::CursorIcon::Grabbing } else { egui::CursorIcon::Grab });
                }
            } else if let Some(cn) = o.cn {
                if ph.clone().on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    chon = Some(ChonTrangChu::ChucNang(cn));
                }
            } else {
                ph.clone().on_hover_text(format!("{} đang phát triển", o.ten));
            }
            tra_loi.push((vt, oi, ph));
        }
        if sua {
            if let Some(c) = self.sua_o(ui, khe_o, &mut thu_tu_ve, &tra_loi) {
                chon = Some(c);
            }
            if self.thu_tu_tam.is_some() {
                self.thu_tu_tam = Some(thu_tu_ve);
            }
            self.ve_bong_co_dien(&ctx, ui.scope_id().with("tc_bong"), khe_o[0].size());
        }

        // Đường kẻ + khối thông tin
        let y_ke = khe[..n_ve].iter().map(|r| r.bottom()).fold(khe[0].top() + SO_HANG as f32 * (CAO_O + KHE) - KHE, f32::max) + 22.0;
        ui.painter().hline(x0..=x0 + rong, y_ke + 0.5, Stroke::new(1.0, VIEN_TRONG));
        let y_tin = y_ke + 1.0 + 20.0;
        khoi_tin(ui, x0, y_tin, rong);
        let day = y_tin + 2.0 * khung(CAO_TIN) + 20.0 + 30.0;
        ui.allocate_space(egui::vec2(vung.width(), day - top));
        chon
    }

    /// Bóng của ô đang kéo, đi theo con trỏ (lớp nổi).
    fn ve_bong_co_dien(&self, ctx: &egui::Context, id: egui::Id, kich: egui::Vec2) {
        let (Some(k), Some(p)) = (&self.keo, ctx.pointer_interact_pos()) else { return };
        let Some(o) = CAC_O.iter().find(|o| o.khoa == k.khoa) else { return };
        egui::Area::new(id).order(egui::Order::Tooltip).fixed_pos(p - k.lech).interactable(false).show(ctx, |ui| {
            let (r, _) = ui.allocate_exact_size(kich, Sense::hover());
            ui.painter().add(egui::Shadow { offset: [0, 4], blur: 12, spread: 0, color: Color32::from_black_alpha(40) }.as_shape(r, BO));
            ve_o(ui, r, o, TrangThaiO { sua: true, bong: true, ..Default::default() });
        });
    }

    /// Dòng "Chức năng" + nút bút chì ở cuối dòng; ở chế độ sửa: hướng dẫn + "Mặc định" + "Xong".
    fn dong_tieu_de_co_dien(&self, ui: &mut egui::Ui, x0: f32, y: f32, rong: f32, so_cot_chon: usize) -> Viec {
        let p = ui.painter().clone();
        let giua = y + khung(14.0);
        let phai = x0 + rong;
        let mut viec = Viec::Khong;
        let sua = self.thu_tu_tam.is_some();
        let g = p.layout_no_wrap(if sua { "Kéo thả để sắp xếp" } else { "Chức năng" }.into(), rh::dam(15.0), MD_CHU);
        let x_goi_y = x0 + g.size().x + 10.0;
        p.galley(egui::pos2(x0, giua - g.size().y / 2.0), g, MD_CHU);
        if !sua {
            let r = Rect::from_center_size(egui::pos2(phai - 14.0, giua), egui::vec2(28.0, 28.0));
            let ph = ui.interact(r, ui.scope_id().with("tc_but_chi"), Sense::click());
            ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Sắp xếp chức năng"));
            if ph.hovered() {
                p.rect_filled(r, 4.0, Color32::from_rgb(0xe8, 0xea, 0xed));
            }
            icon_svg::ve_net(ui, Rect::from_center_size(r.center(), egui::vec2(17.0, 17.0)), "ten", Some(if ph.hovered() { MD_CHU } else { ICON_TIN }), 1.6);
            if ph.on_hover_text("Sắp xếp lại vị trí các ô").on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                viec = Viec::VaoSua;
            }
        } else {
            let b = p.layout_no_wrap("thả một ô lên ô khác để đổi vị trí · Esc để thoát".into(), rh::chu(12.5), Color32::from_rgb(0x6b, 0x72, 0x80));
            p.galley(egui::pos2(x_goi_y, giua - b.size().y / 2.0), b, Color32::from_rgb(0x6b, 0x72, 0x80));
            let xong = nut(ui, "tc_xong", "Xong", phai, giua, true);
            let mac_dinh = nut(ui, "tc_mac_dinh", "Mặc định", phai - xong.1 - 8.0, giua, false);
            if xong.0 {
                viec = Viec::Xong;
            } else if mac_dinh.0 {
                viec = Viec::MacDinh;
            }
            // "Ô mỗi hàng  − 5 +"
            let (min, max) = (crate::chung::cau_hinh::TC_SO_COT.0 as usize, crate::chung::cau_hinh::TC_SO_COT.2 as usize);
            let phai_so = phai - xong.1 - 8.0 - mac_dinh.1 - 18.0;
            let cong = nut(ui, "tc_so_cot_cong", "+", phai_so, giua, false);
            let so = p.layout_no_wrap(so_cot_chon.to_string(), rh::dam(13.5), MD_CHU);
            let x_so = phai_so - cong.1 - 8.0 - so.size().x.max(10.0);
            p.galley(egui::pos2(x_so + (so.size().x.max(10.0) - so.size().x) / 2.0, giua - so.size().y / 2.0), so, MD_CHU);
            let tru = nut(ui, "tc_so_cot_tru", "−", x_so - 8.0, giua, false);
            let nhan = p.layout_no_wrap("Ô mỗi hàng".into(), rh::chu(12.5), ICON_TIN);
            let x_nhan = x_so - 8.0 - tru.1 - 8.0 - nhan.size().x;
            if x_nhan > x_goi_y + 330.0 {
                p.galley(egui::pos2(x_nhan, giua - nhan.size().y / 2.0), nhan, ICON_TIN);
            }
            if tru.0 && so_cot_chon > min {
                viec = Viec::SoCot(so_cot_chon - 1);
            } else if cong.0 && so_cot_chon < max {
                viec = Viec::SoCot(so_cot_chon + 1);
            }
        }
        viec
    }
}

/// Nút chữ nhật nhỏ (cao 26 theo cỡ Vừa, bo 3) căn mép phải tại `phai`; trả (đã bấm, bề rộng).
fn nut(ui: &egui::Ui, khoa: &'static str, chu: &str, phai: f32, giua: f32, chinh: bool) -> (bool, f32) {
    let p = ui.painter();
    let g = p.layout_no_wrap(chu.into(), rh::chu(12.5), if chinh { Color32::WHITE } else { MD_CHU });
    let w = g.size().x + 24.0;
    let cao = khung(26.0);
    let r = Rect::from_min_size(egui::pos2(phai - w, giua - cao / 2.0), egui::vec2(w, cao));
    let ph = ui.interact(r, ui.scope_id().with(khoa), Sense::click());
    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, chu));
    let nen = match (chinh, ph.hovered()) {
        (true, false) => MD_XANH,
        (true, true) => Color32::from_rgb(0x1d, 0x4e, 0xd8),
        (false, false) => Color32::from_rgb(0xf6, 0xf7, 0xf8),
        (false, true) => Color32::from_rgb(0xea, 0xec, 0xef),
    };
    p.rect(r, 3.0, nen, Stroke::new(1.0, if chinh { MD_XANH } else { VIEN }), StrokeKind::Inside);
    p.galley(r.center() - g.size() / 2.0, g, Color32::PLACEHOLDER);
    (ph.on_hover_cursor(egui::CursorIcon::PointingHand).clicked(), w)
}

/// Dải đầu xám trơn: logo Sao Mai + tiêu đề + lời mời, cân trái theo khối nội dung (`x0`).
fn dai_dau(ui: &egui::Ui, r: Rect, x0: f32) {
    let p = ui.painter();
    p.rect_filled(r, 0.0, NEN_DAI);
    p.hline(r.x_range(), r.bottom() - 0.5, Stroke::new(1.0, VIEN_DAI));
    let kich = logo_sao_mai::kich(62.0);
    logo_sao_mai::ve_tinh(p, Rect::from_min_size(egui::pos2(x0, r.center().y - kich.y / 2.0), kich));
    let ten = p.layout_no_wrap("Hỗ trợ nghiệp vụ số hóa tài liệu".into(), rh::dam(20.0), MD_CHU);
    let moi = p.layout_no_wrap("Chọn chức năng để bắt đầu".into(), rh::chu(13.5), CHU_PHU);
    let x = x0 + kich.x + 18.0;
    let y = r.center().y - (ten.size().y + 3.0 + moi.size().y) / 2.0;
    let o_ten = Rect::from_min_size(egui::pos2(x, y), ten.size());
    let o_moi = Rect::from_min_size(egui::pos2(x, y + ten.size().y + 3.0), moi.size());
    ui.interact(o_ten, ui.scope_id().with("tc_ten"), Sense::hover()).widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, "Hỗ trợ nghiệp vụ số hóa tài liệu"));
    ui.interact(o_moi, ui.scope_id().with("tc_moi"), Sense::hover()).widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, "Chọn chức năng để bắt đầu"));
    p.galley(o_ten.min, ten, MD_CHU);
    p.galley(o_moi.min, moi, CHU_PHU);
}

/// 1 ô chức năng: cao 58, viền #c9cdd3 bo 6, icon nét đen 28 bên trái + tên đậm. Rê chuột: viền xanh, nền xanh rất nhạt.
/// Đang phát triển: chữ / icon xám, nhãn cam trên mép phải. Chế độ sửa: viền đứt xanh.
fn ve_o(ui: &egui::Ui, r: Rect, o: &O, tt: TrangThaiO) {
    let p = ui.painter();
    if tt.cho_trong {
        p.rect_filled(r, BO, NEN_THA);
        rh::vien_dut(p, r, BO, Stroke::new(1.0, MD_XANH.gamma_multiply(0.5)), 4.0, 3.0);
        return;
    }
    let re = tt.re && !tt.sua && !o.dang_phat_trien;
    if tt.sua {
        p.rect_filled(r, BO, Color32::WHITE);
        rh::vien_dut(p, r, BO, Stroke::new(1.0, MD_XANH), 4.0, 3.0);
    } else {
        p.rect(r, BO, if re { NEN_RE } else { Color32::WHITE }, Stroke::new(1.0, if re { MD_XANH } else { VIEN }), StrokeKind::Inside);
    }
    if tt.focus {
        p.rect_stroke(r.expand(2.0), BO + 2.0, Stroke::new(2.0, MD_XANH), StrokeKind::Outside);
    }
    let mau_chu = if o.dang_phat_trien { CHU_DEV } else { MD_CHU };
    let o_icon = Rect::from_center_size(egui::pos2(r.left() + 12.0 + 15.0, r.center().y), egui::vec2(28.0, 28.0));
    icon_svg::ve_net(ui, o_icon, icon_o(o.khoa), Some(if o.dang_phat_trien { ICON_DEV } else { MD_CHU }), 1.25);
    let x = r.left() + 12.0 + 30.0 + 12.0;
    let ten = cat(p, o.ten, rh::chu(14.0), mau_chu, (r.right() - 12.0 - x).max(20.0), false);
    p.galley(egui::pos2(x, r.center().y - ten.size().y / 2.0), ten, mau_chu);
    if o.dang_phat_trien && !tt.bong {
        let g = p.layout_no_wrap("Đang phát triển".into(), rh::dam(10.5), Color32::WHITE);
        let cao_n = khung(17.0);
        let n = Rect::from_min_size(egui::pos2(r.right() - 10.0 - g.size().x - 16.0, r.top() - cao_n / 2.0), egui::vec2(g.size().x + 16.0, cao_n));
        p.rect_filled(n, cao_n / 2.0, CAM);
        p.galley(n.center() - g.size() / 2.0, g, Color32::WHITE);
    }
}

/// Khối thông tin cuối trang: 3 cột × 2 hàng, icon nét xám 26 + tiêu đề 14 + dòng phụ 13, chữ thường.
fn khoi_tin(ui: &egui::Ui, x0: f32, y0: f32, rong: f32) {
    let p = ui.painter();
    let w = (rong - 80.0) / 3.0;
    for (i, (tieu, phu)) in TIN.iter().enumerate() {
        let (c, h) = (i % 3, i / 3);
        let x = x0 + c as f32 * (w + 40.0);
        let y = y0 + h as f32 * (khung(CAO_TIN) + 20.0);
        ve_icon_tin(p, egui::pos2(x, y + khung(CAO_TIN) / 2.0 - 13.0), i);
        let xc = x + 26.0 + 14.0;
        let rong_chu = (w - 40.0).max(20.0);
        let a = cat(p, tieu, rh::chu(14.0), MD_CHU, rong_chu, false);
        let b = cat(p, phu, rh::chu(13.0), CHU_PHU, rong_chu, false);
        let y_chu = y + khung(CAO_TIN) / 2.0 - (a.size().y + 2.0 + b.size().y) / 2.0;
        let cao_a = a.size().y;
        p.galley(egui::pos2(xc, y_chu), a, MD_CHU);
        p.galley(egui::pos2(xc, y_chu + cao_a + 2.0), b, CHU_PHU);
    }
}

/// Icon nét 26 px của khối thông tin, góc trên trái `g`; hệ toạ độ 24 × 24 như icon SVG.
fn ve_icon_tin(p: &egui::Painter, g: Pos2, kieu: usize) {
    let s = 26.0 / 24.0;
    let pt = |x: f32, y: f32| g + egui::vec2(x, y) * s;
    let net = Stroke::new(1.5, ICON_TIN);
    let duong = |ds: &[(f32, f32)], dong: bool| {
        let v: Vec<Pos2> = ds.iter().map(|&(x, y)| pt(x, y)).collect();
        p.add(if dong { egui::Shape::closed_line(v, net) } else { egui::Shape::line(v, net) });
    };
    let khung = |x1: f32, y1: f32, x2: f32, y2: f32| p.rect_stroke(Rect::from_min_max(pt(x1, y1), pt(x2, y2)), 2.0, net, StrokeKind::Middle);
    match kieu {
        0 => {
            khung(3.0, 4.5, 21.0, 16.5);
            duong(&[(8.5, 20.0), (15.5, 20.0)], false);
            duong(&[(12.0, 16.5), (12.0, 20.0)], false);
        }
        1 => {
            duong(&[(12.0, 3.0), (19.5, 6.0), (19.5, 11.5), (17.5, 16.5), (12.0, 21.0), (6.5, 16.5), (4.5, 11.5), (4.5, 6.0)], true);
            duong(&[(8.8, 11.8), (11.1, 14.1), (15.3, 9.8)], false);
        }
        2 => {
            p.circle_stroke(pt(12.0, 12.0), 8.5 * s, net);
            duong(&[(12.0, 7.5), (12.0, 12.0), (15.0, 14.0)], false);
        }
        3 => {
            duong(&[(6.0, 3.0), (14.0, 3.0), (18.5, 7.5), (18.5, 21.0), (6.0, 21.0)], true);
            duong(&[(14.0, 3.0), (14.0, 7.5), (18.5, 7.5)], false);
            for (y, x2) in [(12.0, 15.0), (15.0, 15.0), (18.0, 13.0)] {
                duong(&[(9.0, y), (x2, y)], false);
            }
        }
        4 => {
            p.circle_stroke(pt(12.0, 12.0), 8.5 * s, net);
            p.text(pt(12.0, 12.5), egui::Align2::CENTER_CENTER, "?", rh::dam(13.0), ICON_TIN);
        }
        _ => {
            khung(3.0, 4.5, 21.0, 19.5);
            duong(&[(7.0, 9.5), (10.0, 12.0), (7.0, 14.5)], false);
            duong(&[(12.5, 15.0), (17.0, 15.0)], false);
        }
    }
}
