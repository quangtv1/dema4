//! Thanh công cụ màn Xóa ghim: **1 hàng** đúng prototype (`.tools.dai`) —
//! công cụ (Xóa ghim | Crop, phím Tab) · 4 góc (chỉ Xóa ghim) · 4 mép · Vùng xoá / Bảo vệ (hoặc Khung giữ + Frame ▾ ở Crop) ·
//! phạm vi trang (Mọi trang / Trang lẻ / Trang chẵn / Trang chọn + huy hiệu số trang) · AI layout · Nền trắng ·
//! Trái / Phải 90° · Nghiêng · Xoá vẽ · Scan hướng ‖ Hoàn tác · Cấu hình.
//!
//! Hình học chép từ CSS của prototype: thanh cao 64 (< 1840: 52) gồm vạch đáy, đệm trái 6 / phải 3, khe 1 giữa mọi mục; nút
//! biểu tượng nở theo chữ nhãn; vạch ngăn 1 × 22 lề 2. Bề rộng cửa sổ quyết định cách hiện: ≥ 1840 nhãn dưới
//! biểu tượng; < 1840 chỉ biểu tượng; ≤ 1549 gọn (bỏ icon trong nút chọn, bỏ nút ± nghiêng, thanh nghiêng 60); ≤ 1345 chặt
//! nhất (nút 24, icon 20). Mỗi mục chiếm trọn chiều cao hàng rồi tự vẽ phần nhìn thấy đúng toạ độ của prototype; hẹp hơn
//! nữa thì hàng cuộn ngang, Hoàn tác / Cấu hình luôn nằm ở mép phải.

use eframe::egui::{self, Color32, Rect, Sense, Stroke, StrokeKind};

use super::icon_svg;
use super::sua_vung::CongCu;
use super::thanh_mini::{icon_vi_tri, rong_nut, ve_nut, KieuNut, MauBat, GOC, MEP};
use super::thiet_ke as tk;
use super::widget::{self, font};
use super::{LocTrang, ManXoaGhim};
use crate::chuc_nang::xoa_ghim::core::vung::{ApTrang, LoaiVung, ViTri};

/// Cách hiện của thanh công cụ theo bề rộng cửa sổ.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Che {
    /// ≥ 1840: biểu tượng có nhãn bên dưới.
    Day,
    /// 1550 … 1839: chỉ biểu tượng.
    Icon,
    /// 1346 … 1549: gọn.
    Gon,
    /// ≤ 1345: chặt nhất.
    Chat,
}

/// Chế độ hiện theo bề rộng nội dung cửa sổ (điểm màn).
pub(super) fn che_theo_rong(w: f32) -> Che {
    if w >= 1840.0 {
        Che::Day
    } else if w > 1549.0 {
        Che::Icon
    } else if w > 1345.0 {
        Che::Gon
    } else {
        Che::Chat
    }
}

/// Khe giữa mọi mục của hàng (`gap:1px`).
const KHE: f32 = 1.0;
/// Lề hai bên vạch ngăn nhóm (quy tắc `margin:0 1px` cho ≤ 1549 của prototype bị `.dai .vl{margin:0 2px}` khai báo sau
/// đè, nên mọi bề rộng đều 2).
const LE_VACH: f32 = 2.0;
/// Đệm trái / phải của hàng.
const DEM_TRAI: f32 = 6.0;
const DEM_PHAI: f32 = 3.0;

impl Che {
    fn co_nhan(self) -> bool {
        self == Che::Day
    }
    /// Nút chọn công cụ có icon (Xóa ghim / Crop).
    fn co_icon_chon(self) -> bool {
        matches!(self, Che::Day | Che::Icon)
    }
    /// Nút − / + của thanh nghiêng.
    fn co_buoc(self) -> bool {
        matches!(self, Che::Day | Che::Icon)
    }
    fn nut(self) -> KieuNut {
        match self {
            Che::Day => KieuNut { min_rong: tk::kh(44.0), cao: tk::kh(56.0), icon: 26.0 },
            Che::Icon => KieuNut { min_rong: tk::kh(33.0), cao: tk::kh(40.0), icon: 24.0 },
            Che::Gon => KieuNut { min_rong: tk::kh(28.0), cao: tk::kh(40.0), icon: 24.0 },
            Che::Chat => KieuNut { min_rong: tk::kh(24.0), cao: tk::kh(40.0), icon: 20.0 },
        }
    }
    /// Cao hàng gồm vạch đáy 1 px.
    fn cao_hang(self) -> f32 {
        tk::kh(if self == Che::Day { 64.0 } else { 52.0 })
    }
    fn rong_thanh(self) -> f32 {
        if self.co_buoc() {
            94.0
        } else {
            60.0
        }
    }
}

/// Toạ độ dọc làm tròn như trình duyệt đặt nền / viền (nửa điểm làm tròn lên).
fn tron(y: f32) -> f32 {
    (y + 0.001).round()
}

/// Ô trọn chiều cao hàng, rộng `w`, tại con trỏ.
fn o_muc(ui: &mut egui::Ui, w: f32) -> Rect {
    let h = ui.available_height();
    ui.allocate_exact_size(egui::vec2(w, h), Sense::hover()).0
}

/// Nút biểu tượng `.ib` cao `k.cao` canh giữa hàng.
#[allow(clippy::too_many_arguments)]
/// Gợi ý nút Bút lông (thanh đầy đủ và mini).
pub(super) const TIP_BUT: &str = "Bút lông xoá — tô trên trang Gốc, chỗ tô được xoá như vùng xoá · P bật / tắt · [ ] đổi độ to · bấm lên nét để sửa / xoá · Esc để thôi";

fn ib(ui: &mut egui::Ui, che: Che, icon: &str, nhan: &str, bat: Option<MauBat>, duoc: bool, ten: &str, tip: &str) -> egui::Response {
    let k = che.nut();
    let nhan = che.co_nhan().then_some(nhan);
    let w = rong_nut(ui, k, nhan);
    let s = o_muc(ui, w);
    let o = Rect::from_min_size(egui::pos2(s.left(), tron(s.top() + (s.height() - k.cao) / 2.0)), egui::vec2(w, k.cao));
    ve_nut(ui, o, icon, nhan, k, bat, duoc, ten, tip)
}

/// Vạch ngăn nhóm `.vl`: 1 × 22 `#e2e4e8`.
fn vach(ui: &mut egui::Ui) {
    ui.add_space(LE_VACH);
    let s = o_muc(ui, 1.0);
    let y = tron(s.center().y - 11.0);
    ui.painter().rect_filled(Rect::from_min_size(egui::pos2(s.left(), y), egui::vec2(1.0, 22.0)), 0.0, tk::VIEN_NHAT);
    ui.add_space(LE_VACH);
}

/// 1 mục của nhóm nút chọn (`.rd`).
struct MucChon<'a> {
    chon: bool,
    ten: &'a str,
    icon: Option<&'static str>,
    huy_hieu: Option<usize>,
    tip: String,
}

/// Nhóm nút chọn `.rg`: lưới `cot` cột (khe 4 dọc × 12 ngang), mỗi mục cao 20 = vòng 15 · 6 · [icon 16 · 6] · chữ 13;
/// mục đang chọn chữ đậm `#111827`, vòng viền xanh + chấm xanh. Lề 4 hai bên. Trả chỉ số mục được bấm và hình huy hiệu số
/// trang (nổi trên các mục sau, như phần tử `position:absolute` của prototype: nơi gọi vẽ sau vạch ngăn kế tiếp).
fn nhom_chon(ui: &mut egui::Ui, che: Che, cot: usize, ds: &[MucChon]) -> (Option<usize>, Vec<egui::Shape>) {
    let rong_muc = |ui: &egui::Ui, m: &MucChon| {
        let f = if m.chon { font(tk::RD_CHU_CO) } else { font(tk::RD_CHU_CO) };
        let chu = ui.painter().layout_no_wrap(m.ten.to_string(), f, tk::RD_CHU).size().x;
        15.0 + 6.0 + if m.icon.is_some() && che.co_icon_chon() { 22.0 } else { 0.0 } + chu
    };
    let mut rong_cot = vec![0.0f32; cot];
    for (i, m) in ds.iter().enumerate() {
        rong_cot[i % cot] = rong_cot[i % cot].max(rong_muc(ui, m));
    }
    let dong = ds.len().div_ceil(cot);
    let cao = dong as f32 * tk::kh(20.0) + (dong.saturating_sub(1)) as f32 * 4.0;
    ui.add_space(4.0);
    let s = o_muc(ui, rong_cot.iter().sum::<f32>() + 12.0 * (cot - 1) as f32);
    ui.add_space(4.0);
    let y0 = s.top() + (s.height() - cao) / 2.0;
    let mut bam = None;
    let mut huy = Vec::new();
    for (i, m) in ds.iter().enumerate() {
        let (r, c) = (i / cot, i % cot);
        let x = s.left() + rong_cot[..c].iter().sum::<f32>() + 12.0 * c as f32;
        let o = Rect::from_min_size(egui::pos2(x, y0 + tk::kh(24.0) * r as f32), egui::vec2(rong_cot[c], tk::kh(20.0)));
        let ph = ui.interact(o, ui.make_persistent_id(("xg_rd", m.ten)), Sense::click());
        let p = ui.painter();
        // Vòng (hộp 15 px) bám điểm ảnh như trình duyệt vẽ viền
        let tam = egui::pos2(o.left().round() + 7.5, tron(o.center().y - 7.5) + 7.5);
        let vien = if m.chon || ph.hovered() { tk::XANH } else { tk::RD_VIEN };
        p.circle(tam, 7.0, Color32::WHITE, Stroke::new(1.0, vien));
        if m.chon {
            p.circle_filled(tam, 3.5, tk::XANH);
        }
        let mut x_chu = o.left() + 21.0;
        if let (Some(icon), true) = (m.icon, che.co_icon_chon()) {
            icon_svg::ve(ui, Rect::from_min_size(egui::pos2(x_chu.round(), tron(o.center().y - 8.0)), egui::vec2(16.0, 16.0)), icon, Some(if m.chon { tk::XANH } else { tk::IB_NHAN }));
            x_chu += 22.0;
        }
        let (f, mau) = if m.chon { (font(tk::RD_CHU_CO), tk::RD_CHU_CHON) } else { (font(tk::RD_CHU_CO), tk::RD_CHU) };
        let g = ui.painter().layout_no_wrap(m.ten.to_string(), f, mau);
        ui.painter().galley(egui::pos2(x_chu, o.center().y - g.size().y / 2.0), g, mau);
        // Huy hiệu số trang: nổi ở góc trên phải mục (phải −9, trên −5), không nới rộng hàng
        if let Some(n) = m.huy_hieu {
            let g = ui.painter().layout_no_wrap(n.to_string(), font(9.5), Color32::WHITE);
            let w = (g.size().x + 6.0).max(14.0);
            let r = Rect::from_min_size(egui::pos2(o.right() + 9.0 - w, o.top() - 5.0), egui::vec2(w, tk::kh(14.0)));
            huy.push(egui::Shape::rect_filled(r, 7.0, tk::XANH));
            huy.push(egui::Shape::galley(r.center() - g.size() / 2.0, g, Color32::WHITE));
        }
        ph.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, m.chon, m.ten));
        if ph.on_hover_text(m.tip.clone()).clicked() {
            bam = Some(i);
        }
    }
    (bam, huy)
}

/// Bước nghiêng của nút ± (đơn vị 0,1°): 0,1° · Shift 1° · Alt 5°.
fn buoc_nghieng(shift: bool, alt: bool) -> i16 {
    if alt {
        50
    } else if shift {
        10
    } else {
        1
    }
}

/// Dấu "↺" (cỡ chữ 11,5, bề rộng chữ 7; phông giao diện không có ký tự này): vòng tròn nhỏ hở ở đỉnh, đầu mũi tên ở
/// trên phải. `x` = mép trái ô chữ, `cy` = tâm dòng.
fn ve_mui_vong(p: &egui::Painter, x: f32, cy: f32, mau: Color32) {
    let (c, r) = (egui::pos2(x + 3.3, cy + 0.6), 2.7);
    let (a0, a1) = ((-50f32).to_radians(), 235f32.to_radians());
    let diem: Vec<egui::Pos2> = (0..=16).map(|i| a0 + (a1 - a0) * i as f32 / 16.0).map(|a| c + r * egui::vec2(a.cos(), a.sin())).collect();
    p.add(egui::Shape::line(diem, Stroke::new(1.1, mau)));
    let dau = c + r * egui::vec2(a0.cos(), a0.sin());
    let huong = -egui::vec2(-a0.sin(), a0.cos());
    let ngang = egui::vec2(-huong.y, huong.x);
    p.add(egui::Shape::convex_polygon(vec![dau + huong * 1.8, dau - ngang * 1.6, dau + ngang * 1.6], mau, Stroke::NONE));
}

/// Thanh nghiêng ngắn nhất khi hàng công cụ hẹp.
const THANH_TOI_THIEU: f32 = 24.0;

/// Khổ giấy của Frame ▾ ở Crop (mm, rộng × cao theo chiều dọc); khung giữ tự xoay dọc / ngang theo hướng trang nên không
/// cần mục ngang riêng.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum KhoCat {
    #[default]
    TuDo,
    A4Doc,
    A3Doc,
    A5Doc,
    Letter,
    Legal,
    TheoNoiDung,
}

impl KhoCat {
    pub const DS: [KhoCat; 7] = [KhoCat::TuDo, KhoCat::A4Doc, KhoCat::A3Doc, KhoCat::A5Doc, KhoCat::Letter, KhoCat::Legal, KhoCat::TheoNoiDung];

    pub fn ten(self) -> &'static str {
        match self {
            KhoCat::TuDo => "Tự do",
            KhoCat::A4Doc => "A4",
            KhoCat::A3Doc => "A3",
            KhoCat::A5Doc => "A5",
            KhoCat::Letter => "Letter",
            KhoCat::Legal => "Legal",
            KhoCat::TheoNoiDung => "Theo nội dung trang",
        }
    }

    /// Cỡ khổ (rộng, cao) mm; `None` = không ràng buộc tỉ lệ (Tự do, Theo nội dung).
    pub fn mm(self) -> Option<(f32, f32)> {
        Some(match self {
            KhoCat::A4Doc => (210.0, 297.0),
            KhoCat::A3Doc => (297.0, 420.0),
            KhoCat::A5Doc => (148.0, 210.0),
            KhoCat::Letter => (215.9, 279.4),
            KhoCat::Legal => (215.9, 355.6),
            KhoCat::TuDo | KhoCat::TheoNoiDung => return None,
        })
    }
}

impl ManXoaGhim {
    /// Bề rộng cột trang thu nhỏ (+ viền) đang chiếm trong khung Gốc.
    pub(super) fn rong_nho(&self) -> f32 {
        if self.cfg.thu_nho && self.thu_muc.is_some() && !self.ds.is_empty() {
            tk::RONG_COT_NHO + 1.0
        } else {
            0.0
        }
    }

    pub(super) fn thanh_tren(&mut self, ui: &mut egui::Ui) {
        let rong_cua_so = ui.ctx().content_rect().width();
        let che = che_theo_rong(rong_cua_so);
        let tong = ui.available_rect_before_wrap();
        let o = Rect::from_min_size(tong.min, egui::vec2(tong.width(), che.cao_hang()));
        // Phần trong (trừ vạch đáy): mọi mục chiếm trọn chiều cao này
        let noi = Rect::from_min_max(o.min, egui::pos2(o.right(), o.bottom() - 1.0));
        // Phải: Hoàn tác · Cấu hình (luôn thấy), đệm phải 3
        let k = che.nut();
        let nhan = |t| che.co_nhan().then_some(t);
        let w_ch = rong_nut(ui, k, nhan("Cấu hình"));
        let w_ht = rong_nut(ui, k, nhan("Hoàn tác"));
        let y_nut = tron(noi.top() + (noi.height() - k.cao) / 2.0);
        let o_ch = Rect::from_min_size(egui::pos2(noi.right() - DEM_PHAI - w_ch, y_nut), egui::vec2(w_ch, k.cao));
        let o_ht = Rect::from_min_size(egui::pos2(o_ch.left() - KHE - w_ht, y_nut), egui::vec2(w_ht, k.cao));
        if ve_nut(ui, o_ch, "cau_hinh", nhan("Cấu hình"), k, None, true, "Cấu hình Xóa ghim", "Cấu hình Xóa ghim").clicked() {
            self.mo_cau_hinh = true;
        }
        if ve_nut(ui, o_ht, "hoan_tac", nhan("Hoàn tác"), k, None, self.bo.co_hoan_tac(), "Hoàn tác", "Hoàn tác (Ctrl+Z)").clicked() {
            self.hoan_tac_chinh();
        }
        // Trái: các nhóm công cụ, cuộn ngang khi cửa sổ quá hẹp
        let o_trai = Rect::from_min_max(noi.min, egui::pos2((o_ht.left() - KHE).max(noi.left()), noi.bottom()));
        let mut trai = ui.new_child(egui::UiBuilder::new().max_rect(o_trai).layout(egui::Layout::left_to_right(egui::Align::Min)));
        trai.set_clip_rect(o_trai.intersect(ui.clip_rect()));
        egui::ScrollArea::horizontal().id_salt("xg_thanh_cuon").scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).auto_shrink([false, false]).show(&mut trai, |ui| {
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Min), |ui| {
                ui.spacing_mut().item_spacing = egui::vec2(KHE, 0.0);
                ui.set_min_height(noi.height());
                ui.add_space(DEM_TRAI);
                self.hang_cong_cu(ui, che, rong_cua_so, o_trai.width() - DEM_TRAI);
            });
        });
        // Red Hat: thanh công cụ là một tấm riêng, không kẻ vạch đáy
        if !widget::la_red_hat() {
            ui.painter().hline(o.x_range(), o.bottom() - 0.5, Stroke::new(1.0, tk::VIEN_KHUNG));
        }
        // Không chừa khe dọc dưới hàng: khung Gốc / Đích nằm sát vạch đáy như prototype
        let khe = std::mem::replace(&mut ui.spacing_mut().item_spacing.y, 0.0);
        ui.allocate_rect(o, Sense::hover());
        ui.spacing_mut().item_spacing.y = khe;
    }

    /// `kha_dung` = bề rộng còn cho nhóm công cụ (bên trái nhóm Hoàn tác / Cấu hình). Hàng quá dài thì thanh nghiêng co lại
    /// (tới `THANH_TOI_THIEU`) trước khi phải cuộn ngang.
    fn hang_cong_cu(&mut self, ui: &mut egui::Ui, che: Che, rong_cua_so: f32, kha_dung: f32) {
        let id_giam = ui.scope_id().with("xg_thanh_nghieng_giam");
        let giam: f32 = ui.data(|d| d.get_temp(id_giam)).unwrap_or(0.0);
        let x0 = ui.cursor().left();
        self.cac_nhom_cong_cu(ui, che, rong_cua_so, giam);
        // Bề rộng hàng nếu thanh nghiêng đủ dài, trừ phần được phép co → mức co cần ở khung hình sau
        let tu_nhien = ui.cursor().left() - x0 - KHE + giam;
        let can = (tu_nhien - kha_dung).clamp(0.0, (che.rong_thanh() - THANH_TOI_THIEU).max(0.0));
        if (can - giam).abs() > 0.5 {
            ui.data_mut(|d| d.insert_temp(id_giam, can));
            ui.ctx().request_repaint();
        }
    }

    fn cac_nhom_cong_cu(&mut self, ui: &mut egui::Ui, che: Che, rong_cua_so: f32, giam_thanh: f32) {
        let (cat, trang) = (self.cong_cu == CongCu::Crop, self.trang);
        // Công cụ: Xóa ghim / Crop (1 cột 2 dòng)
        let cong_cu = [
            MucChon { chon: !cat, ten: "Xóa ghim", icon: Some("tab_xoa"), huy_hieu: None, tip: "Xóa ghim: góc / mép / vẽ vùng xoá, bảo vệ (phím Tab để đổi)".into() },
            MucChon { chon: cat, ten: "Crop", icon: Some("tab_crop"), huy_hieu: None, tip: "Crop: mép bị cắt · khung giữ phần giữ lại · Frame (phím Tab để đổi)".into() },
        ];
        if let (Some(i), _) = nhom_chon(ui, che, 1, &cong_cu) {
            self.chon_cong_cu(if i == 0 { CongCu::XoaGhim } else { CongCu::Crop });
        }
        vach(ui);
        // 4 góc (Xóa ghim) · 4 mép (Crop: mép cắt đang bật màu đỏ)
        if !cat {
            for ((v, ten), ngan) in GOC.into_iter().zip(["Góc TT", "Góc TP", "Góc DT", "Góc DP"]) {
                let bat = self.bo.co_vung(v, false, trang);
                let tip = format!("{ten} — {} vùng xoá ghim, theo phạm vi trang đang chọn", if bat { "bỏ" } else { "thêm" });
                if ib(ui, che, icon_vi_tri(v), ngan, bat.then_some(MauBat::Xanh), true, ten, &tip).clicked() {
                    self.bat_tat_co_san(v);
                }
            }
            vach(ui);
        }
        for (v, ten) in MEP {
            let bat = self.bo.co_vung(v, cat, trang);
            let tip = format!("{ten} — {} vùng {}, theo phạm vi trang đang chọn", if bat { "bỏ" } else { "thêm" }, if cat { "cắt bỏ mép (3 %)" } else { "xoá ghim" });
            let mau = if cat { MauBat::Do } else { MauBat::Xanh };
            if ib(ui, che, icon_vi_tri(v), ten, bat.then_some(mau), true, ten, &tip).clicked() {
                self.bat_tat_co_san(v);
            }
        }
        vach(ui);
        // Vùng vẽ: Vùng xoá (−) / Bảo vệ (+) hoặc Khung giữ + Frame ▾
        let ve = self.ve;
        let dang_ve = |l| (ve == Some(l)).then_some(MauBat::Xanh);
        if cat {
            let tip = "Khung giữ — Frame khổ giấy: đặt khung đúng khổ vào tâm trang; Frame Tự do: kéo trên trang Gốc để vẽ · áp theo phạm vi trang đang chọn (thay khung cùng phạm vi) · chọn khung: gõ số mm ở thanh nổi hoặc phím mũi tên dời 1 mm (Shift 5 mm, Alt dời cạnh phải / dưới) · Esc để thôi";
            if ib(ui, che, "khung_giu", "Khung giữ", dang_ve(LoaiVung::Giu), true, "Khung giữ", tip).clicked() {
                self.bam_khung_giu();
            }
            self.chon_frame(ui);
        } else {
            if ib(ui, che, "tru", "Vùng xoá", dang_ve(LoaiVung::Xoa), true, "Vẽ vùng xoá", "Vẽ vùng xoá — kéo trên trang Gốc · Esc để thôi").clicked() {
                self.bat_ve(LoaiVung::Xoa);
            }
            if ib(ui, che, "cong", "Bảo vệ", dang_ve(LoaiVung::BaoVe), true, "Vẽ vùng bảo vệ", "Vẽ vùng bảo vệ — không xoá vào; kéo trên trang Gốc · Esc để thôi").clicked() {
                self.bat_ve(LoaiVung::BaoVe);
            }
            if ib(ui, che, "but_long", "Bút lông", self.but.bat.then_some(MauBat::Xanh), true, "Bút lông xoá", TIP_BUT).clicked() {
                self.bat_but();
            }
            self.o_be_day_but(ui);
        }
        vach(ui);
        let huy_hieu = self.radio_pham_vi(ui, che);
        vach(ui);
        ui.painter().extend(huy_hieu);
        // AI layout · Nền trắng
        let co_mo_hinh = crate::chuc_nang::xoa_ghim::core::mo_hinh::co_san();
        let nd = self.bo.tm.tuy_chon.nhan_dien && co_mo_hinh;
        let tip = if co_mo_hinh { "Nhận diện layout (AI) — bảo vệ khối chữ, bảng" } else { "Nhận diện layout (AI) — chưa có mô hình: bấm để tải ngay (37,5 MB)" };
        if ib(ui, che, "ai", "AI layout", nd.then_some(MauBat::Xanh), true, "Nhận diện layout", tip).clicked() {
            if co_mo_hinh {
                self.bo.tm.tuy_chon.nhan_dien = !nd;
                self.bo.doi_chung();
            } else {
                // Chưa có mô hình: hộp tải ngay tại chỗ (không nhảy sang Cấu hình)
                self.loc_nghi.hop_ai = true;
            }
        }
        let le = if rong_cua_so <= 1360.0 { 2.0 } else { 4.0 };
        ui.add_space(le);
        let mut nt = self.bo.tm.tuy_chon.nen_trang;
        if widget::o_tick(ui, &mut nt, "Nền trắng", true, "Nền trắng: tô vết bằng màu trắng thay màu nền đo được (cùng tuỳ chọn trong Cấu hình)") {
            self.bo.tm.tuy_chon.nen_trang = nt;
            self.bo.doi_chung();
        }
        ui.add_space(le);
        vach(ui);
        // Xoay 90° · Nghiêng
        if ib(ui, che, "xoay_trai", "Trái 90°", None, true, "Trái 90°", "Xoay trái 90° (Shift+R: 180°) — theo phạm vi trang đang chọn").clicked() {
            self.xoay_chon(-90);
        }
        if ib(ui, che, "xoay_phai", "Phải 90°", None, true, "Phải 90°", "Xoay phải 90° (R; Shift+R: 180°) — theo phạm vi trang đang chọn").clicked() {
            self.xoay_chon(90);
        }
        self.nhom_nghieng(ui, che, giam_thanh);
        vach(ui);
        // Xoá vẽ
        let co_ve = !self.bo.moi_vung_cua(self.cong_cu).is_empty() || (!cat && self.bo.so_net() > 0);
        let tip = if cat { "Xóa hết Crop — bỏ mọi khung giữ và dải mép cắt, như chưa vẽ gì (có hỏi lại, Ctrl+Z hoàn tác)" } else { "Xóa hết Xóa ghim — bỏ mọi vùng vẽ, cạnh, góc và nét bút lông, như chưa vẽ gì (có hỏi lại, Ctrl+Z hoàn tác). Xoá riêng vùng đang chọn: phím Delete" };
        if ib(ui, che, "xoa_ve", "Xoá vẽ", None, co_ve, "Xóa vùng vẽ", tip).clicked() {
            self.xac_nhan_xoa = Some(self.bo.moi_vung_cua(self.cong_cu));
        }
        // Scan hướng: quét hướng trang + trang trắng các file đã tick (luôn chạy), duyệt ở bộ lọc Nghi; đang quét thì mờ
        let dang_quet = self.loc_nghi.dang_quet();
        let tip = "Scan hướng — phân tích lại từ đầu hướng trang và trang trắng của các file đã tick (có hỏi nếu sẽ bỏ nhãn đã gán), rồi duyệt ở bộ lọc Nghi trắng / Nghi xoay (tab lọc đầu khung Gốc)";
        if ib(ui, che, "scan_huong", "Scan hướng", None, !dang_quet, "Scan hướng", tip).clicked() {
            let ctx = ui.ctx().clone();
            self.bam_scan_huong(&ctx);
        }
    }

    /// Nút chọn phạm vi trang (lưới 2 cột): Mọi trang · Trang lẻ / Trang chẵn · Trang chọn (huy hiệu số trang) / Vô đối.
    /// Trả hình huy hiệu để vẽ sau vạch ngăn kế tiếp.
    fn radio_pham_vi(&mut self, ui: &mut egui::Ui, che: Che) -> Vec<egui::Shape> {
        let hien = self.loc_hien();
        let n = self.so_trang_chon();
        let mut ds = vec![
            (LocTrang::TatCa, "Mọi trang", "Áp cho: mọi trang (mọi file đã tick)".to_string()),
            (LocTrang::Le, "Trang lẻ", "Áp cho: trang lẻ (1, 3, 5…) của mọi file đã tick".to_string()),
            (LocTrang::Chan, "Trang chẵn", "Áp cho: trang chẵn (2, 4, 6…) của mọi file đã tick".to_string()),
            (
                LocTrang::TrangChon,
                "Trang chọn",
                format!("Áp cho: các trang đang chọn ({}) của file đang xem — bấm trang thu nhỏ / trang Gốc để chọn, Ctrl/Cmd + bấm: thêm / bỏ, Shift + bấm: chọn dải, Ctrl+A: mọi trang", if n > 1 { format!("{n} trang") } else { "trang đang xem".to_string() }),
            ),
        ];
        if self.co_vo_doi() {
            ds.push((LocTrang::VoDoi, "Vô đối", "Vô đối: xoá không xét vùng bảo vệ (riêng các trang chọn)".to_string()));
        }
        let muc: Vec<MucChon> = ds.iter().map(|(l, ten, tip)| MucChon { chon: hien == *l, ten, icon: None, huy_hieu: (*l == LocTrang::TrangChon && n > 1).then_some(n), tip: tip.clone() }).collect();
        let (bam, huy_hieu) = nhom_chon(ui, che, 2, &muc);
        if let Some(i) = bam {
            self.chon_loc_trang(ds[i].0);
        }
        huy_hieu
    }

    /// Frame ▾ của Crop (`.cbNut`): cao 32, đệm 9, viền bo 5, nền trắng; icon frame 16 · "Frame:" · tên khổ đậm · caret (khe 6).
    /// Bấm mở danh sách khổ (✓ khổ đang chọn, cỡ mm canh phải) để khung giữ đúng tỉ lệ (áp khi vẽ khung giữ).
    fn chon_frame(&mut self, ui: &mut egui::Ui) {
        let hien = self.kho_cat;
        let p = ui.painter();
        // Nút là flex khe 6: "Frame:" (dấu cách cuối bị bỏ) và tên khổ đậm là hai mục riêng, cách nhau 6
        let w_cach = 6.0;
        let g1 = p.layout_no_wrap("Frame:".to_string(), font(tk::CHU_CO), tk::CHU);
        let g2 = p.layout_no_wrap(hien.ten().to_string(), font(tk::CHU_CO), tk::CHU);
        let w_chu = g1.size().x + w_cach + g2.size().x;
        let w = 1.0 + 9.0 + 16.0 + 6.0 + w_chu + 6.0 + 8.0 + 9.0 + 1.0;
        let s = o_muc(ui, w);
        let o = Rect::from_min_size(egui::pos2(s.left(), tron(s.center().y - tk::kh(32.0) / 2.0)), egui::vec2(w, tk::kh(32.0)));
        let ph = ui.interact(o, ui.make_persistent_id("xg_frame"), Sense::click());
        let mo = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&ph));
        let p = ui.painter();
        p.rect(o, widget::bo_o(5.0), if mo || ph.hovered() { tk::CB_HOVER } else { Color32::WHITE }, Stroke::new(1.0, tk::VIEN), StrokeKind::Inside);
        let cy = o.center().y;
        let mut x = o.left() + 10.0;
        icon_svg::ve(ui, Rect::from_min_size(egui::pos2(x, cy - 8.0), egui::vec2(16.0, 16.0)), "frame", Some(tk::CHU));
        x += 22.0;
        let (h1, h2) = (g1.size(), g2.size());
        ui.painter().galley(egui::pos2(x, cy - h1.y / 2.0), g1, tk::CHU);
        ui.painter().galley(egui::pos2(x + h1.x + w_cach, cy - h2.y / 2.0), g2, tk::CHU);
        x += w_chu + 6.0;
        icon_svg::ve(ui, Rect::from_min_size(egui::pos2(x, cy - 4.0), egui::vec2(8.0, 8.0)), "caret", None);
        let ph = ph.on_hover_text("Frame: khổ giấy của khung giữ — chọn rồi vẽ khung, khung giữ đúng tỉ lệ khổ (Shift: tự do)");
        ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, "Frame"));
        let khung = egui::Frame::new()
            .fill(Color32::WHITE)
            .stroke(Stroke::new(1.0, tk::NG_VIEN))
            .corner_radius(4)
            .inner_margin(egui::Margin::symmetric(0, 4))
            .shadow(egui::Shadow { offset: [0, 6], blur: 18, spread: 0, color: Color32::from_black_alpha(41) });
        egui::Popup::menu(&ph).align(egui::RectAlign::BOTTOM_START).gap(3.0).frame(khung).show(|ui| {
            ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
            let muc: Vec<_> = KhoCat::DS
                .iter()
                .map(|&k| {
                    let cur = hien == k;
                    let chu = k.ten().to_string();
                    let g = ui.painter().layout_no_wrap(chu, if cur { font(tk::CHU_CO) } else { font(tk::CHU_CO) }, if cur { tk::XANH_DAM_CHU } else { tk::CHU });
                    let gk = k.mm().map(|(w, h)| ui.painter().layout_no_wrap(format!("{w}×{h}"), font(12.0), tk::DIT_K));
                    (k, g, gk)
                })
                .collect();
            let rong = muc.iter().map(|(k, g, gk)| 28.0 + g.size().x + if hien == *k { 13.0 } else { 0.0 } + gk.as_ref().map_or(0.0, |k| 18.0 + k.size().x)).fold(tk::cc(188.0), f32::max);
            for (k, g, gk) in muc {
                let (o, ph) = ui.allocate_exact_size(egui::vec2(rong, g.size().y.max(15.0) + 12.0), Sense::click());
                if ph.hovered() {
                    ui.painter().rect_filled(o, 0.0, tk::DIT_HOVER);
                }
                let mau = if hien == k { tk::XANH_DAM_CHU } else { tk::CHU };
                let mut x = o.left() + 14.0;
                if hien == k {
                    // "✓ " (phông giao diện không có ✓): dấu tích nét
                    let c = egui::pos2(x + 4.5, o.center().y);
                    ui.painter().add(egui::Shape::line(vec![c + egui::vec2(-3.5, 0.0), c + egui::vec2(-1.0, 2.8), c + egui::vec2(3.8, -3.2)], Stroke::new(1.5, mau)));
                    x += 9.0 + ui.painter().layout_no_wrap(" ".into(), font(tk::CHU_CO), mau).size().x;
                }
                ui.painter().galley(egui::pos2(x, o.center().y - g.size().y / 2.0), g, mau);
                if let Some(gk) = gk {
                    ui.painter().galley(egui::pos2(o.right() - 14.0 - gk.size().x, o.center().y - gk.size().y / 2.0), gk, tk::DIT_K);
                }
                ph.widget_info(|| egui::WidgetInfo::selected(egui::Role::MenuItem, true, hien == k, k.ten()));
                if ph.clicked() {
                    self.kho_cat = k;
                }
            }
        });
    }

    /// Nghiêng (`.stp`): hàng [−] thanh ±45° phi tuyến [+] ô số "0,0°" [↺0°], chữ "Nghiêng" bên dưới (≥ 1840); áp theo
    /// phạm vi trang đang chọn. Lề 3 hai bên.
    fn nhom_nghieng(&mut self, ui: &mut egui::Ui, che: Che, giam_thanh: f32) {
        let muc = self.muc();
        // Giá trị của đúng mức đang áp (Mọi / Lẻ / Chẵn / Trang chọn), không phải góc đang thắng ở trang đang xem
        let g = self.bo.gia_tri_hien(crate::chuc_nang::xoa_ghim::core::thao_tac::LoaiThaoTac::Nghieng, &muc, self.trang);
        let rong_thanh = (che.rong_thanh() - giam_thanh).max(THANH_TOI_THIEU);
        // Nút về 0: "↺" + 2 + "0°" (≤ 1549 chỉ "↺"), đệm ngang 6 (5)
        let rong_chu = |t: &str| ui.painter().layout_no_wrap(t.to_string(), font(11.5), tk::IB_NET).size().x;
        let w_mui = 7.0;
        let w_so0 = if che.co_buoc() { 2.0 + rong_chu("0°") } else { 0.0 };
        let w_r0 = w_mui + w_so0 + 2.0 * if che.co_buoc() { 6.0 } else { 5.0 } + 2.0;
        let w_so = tk::cc(44.0);
        let w_hang = if che.co_buoc() { 20.0 + 2.0 + rong_thanh + 2.0 + 20.0 + 2.0 } else { rong_thanh + 2.0 } + 3.0 + w_so + 2.0 + 3.0 + w_r0;
        let g_nhan = che.co_nhan().then(|| ui.painter().layout_no_wrap("Nghiêng".to_string(), font(tk::IB_CHU), tk::IB_NHAN));
        let w = w_hang.max(g_nhan.as_ref().map_or(0.0, |g| g.size().x));
        ui.add_space(3.0);
        let s = o_muc(ui, w);
        ui.add_space(3.0);
        // Dòng hàng cao 24: ≥ 1840 khối (hàng 24 · 6 · chữ 12) canh giữa khung cao 52 đệm 3 / 4; còn lại canh giữa hàng
        let y_hang = if che.co_nhan() { s.top() + (s.height() - tk::kh(52.0)) / 2.0 + 3.0 + (tk::kh(45.0) - tk::kh(42.0)) / 2.0 } else { s.top() + (s.height() - tk::kh(24.0)) / 2.0 };
        let hang = Rect::from_min_size(egui::pos2(s.center().x - w_hang / 2.0, y_hang), egui::vec2(w_hang, tk::kh(24.0)));
        let mut x = hang.left();
        let cy = hang.center().y;
        let mut moi: Option<(i16, bool)> = None;
        let buoc_nut = |ui: &mut egui::Ui, x: f32, chu: &str, dau: i16, ten: &str| -> Option<i16> {
            let o = Rect::from_min_size(egui::pos2(x, tron(cy - tk::kh(22.0) / 2.0)), egui::vec2(20.0, tk::kh(22.0)));
            let ph = ui.interact(o, ui.make_persistent_id(("xg_ng_buoc", dau)), Sense::click());
            if ph.hovered() {
                ui.painter().rect(o, 4.0, tk::NEN_NUT_HOVER, Stroke::new(1.0, tk::NG_VIEN), StrokeKind::Inside);
            }
            ui.painter().text(o.center() + egui::vec2(0.0, 1.0), egui::Align2::CENTER_CENTER, chu, font(15.0), tk::IB_NET);
            ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, ten));
            let ph = ph.on_hover_text(format!("{ten} (Shift: 1°, Alt: 5°) — phím [ ]"));
            let (shift, alt) = ui.input(|i| (i.modifiers.shift, i.modifiers.alt));
            ph.clicked().then(|| dau * buoc_nghieng(shift, alt))
        };
        if che.co_buoc() {
            if let Some(d) = buoc_nut(ui, x, "−", -1, "Nghiêng −0,1°") {
                moi = Some((g + d, true));
            }
            x += 22.0;
        }
        let kq = widget::thanh_nghieng(ui, Rect::from_min_size(egui::pos2(x, cy - 11.0), egui::vec2(rong_thanh, 22.0)), g, true);
        x += rong_thanh + 2.0;
        if kq.bat_dau {
            self.nghieng_moi_keo = true;
        }
        if kq.bam_dup {
            self.bo.nghieng_ve_0(&muc);
        } else if let Some(v) = kq.moi {
            moi = Some((v, std::mem::take(&mut self.nghieng_moi_keo)));
        }
        if che.co_buoc() {
            if let Some(d) = buoc_nut(ui, x, "+", 1, "Nghiêng +0,1°") {
                moi = Some((g + d, true));
            }
            x += 22.0;
        }
        x += 3.0;
        let mut do_hien = g as f32 / 10.0;
        if widget::o_so_nghieng(ui, Rect::from_min_size(egui::pos2(x, tron(cy - tk::kh(24.0) / 2.0)), egui::vec2(w_so, tk::kh(24.0))), &mut do_hien, "Nghiêng (số)") {
            moi = Some(((do_hien.clamp(-45.0, 45.0) * 10.0).round() as i16, true));
        }
        x += w_so + 2.0 + 3.0;
        // Về 0°: mờ khi đã 0
        let o = Rect::from_min_size(egui::pos2(x, tron(cy - tk::kh(24.0) / 2.0)), egui::vec2(w_r0, tk::kh(24.0)));
        let duoc = g != 0;
        let ph = ui.interact(o, ui.make_persistent_id("xg_ng_ve0"), if duoc { Sense::click() } else { Sense::hover() });
        let ro = duoc && ph.hovered();
        let (nen, vien, mau) = if !duoc { (Color32::WHITE, tk::NG_VIEN_MO, tk::IB_MO) } else if ro { (tk::NEN_XANH_NHAT, tk::IB_BAT_VIEN, tk::XANH) } else { (Color32::WHITE, tk::NG_VIEN, tk::IB_NET) };
        ui.painter().rect(o, 4.0, nen, Stroke::new(1.0, vien), StrokeKind::Inside);
        let x_chu = o.center().x - (w_mui + w_so0) / 2.0;
        ve_mui_vong(ui.painter(), x_chu, o.center().y, mau);
        if che.co_buoc() {
            ui.painter().text(egui::pos2(x_chu + w_mui + 2.0, o.center().y), egui::Align2::LEFT_CENTER, "0°", font(11.5), mau);
        }
        ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, duoc, "Nghiêng về 0°"));
        if ph.on_hover_text("Đưa góc nghiêng về 0° (phím 0, hoặc bấm đúp thanh kéo)").clicked() {
            self.bo.nghieng_ve_0(&muc);
        }
        if let Some(g) = g_nhan {
            let dong = hang.bottom() + 6.0 + tk::cc(6.0);
            ui.painter().galley(egui::pos2(s.center().x - g.size().x / 2.0, dong - g.size().y / 2.0 + tk::IB_CHU_LECH), g, tk::IB_NHAN);
        }
        if let Some((v, ghi)) = moi {
            self.bo.dat_nghieng(&muc, v, ghi);
        }
        if ui.input(|i| !i.pointer.any_down()) {
            self.nghieng_moi_keo = false;
        }
    }

    /// Bật / tắt chế độ vẽ: bỏ chọn vùng; phạm vi theo công cụ đang dùng (mỗi công cụ nhớ phạm vi riêng).
    pub(super) fn bat_ve(&mut self, loai: LoaiVung) {
        if self.ve == Some(loai) {
            self.ve = None;
            return;
        }
        self.ve = Some(loai);
        self.bo.chon.clear();
        self.bo.net_chon.clear();
        if self.but.bat {
            self.bat_but();
        }
    }

    /// Lựa chọn đang hiện ở nhóm phạm vi trang: đang vẽ → phạm vi sắp vẽ; chọn đúng 1 vùng → phạm vi vùng đó.
    pub(super) fn loc_hien(&self) -> LocTrang {
        if self.ve.is_some() {
            return self.loc_trang;
        }
        match (self.bo.chon.len(), self.bo.vung_chon()) {
            // Khung giữ: nút phạm vi là chế độ sửa (nhóm Mọi / Lẻ / Chẵn hay riêng Trang chọn), không theo khung đang chọn
            (1, Some(z)) if z.loai == LoaiVung::Giu => self.loc_trang,
            (1, Some(z)) => LocTrang::cua_vung(z),
            _ => self.loc_trang,
        }
    }

    /// Có lựa chọn "Vô đối": đang vẽ vùng xoá, hoặc chọn đúng 1 vùng vẽ xoá / vô đối.
    pub(super) fn co_vo_doi(&self) -> bool {
        let chon1 = (self.bo.chon.len() == 1).then(|| self.bo.chinh()).flatten();
        let vung_ve_xoa = chon1.and_then(|c| self.bo.lay(c)).is_some_and(|z| z.vi_tri == ViTri::Tay && !z.loai.la_cat() && z.loai != LoaiVung::BaoVe);
        self.cong_cu == CongCu::XoaGhim && (self.ve == Some(LoaiVung::Xoa) || (self.ve.is_none() && vung_ve_xoa))
    }

    /// Bấm 1 lựa chọn phạm vi: nhớ cho công cụ đang dùng; đang chọn đúng 1 vùng (không vẽ) → đổi phạm vi / loại vùng
    /// đó (hoàn tác được).
    pub(super) fn chon_loc_trang(&mut self, l: LocTrang) {
        self.loc_trang = l;
        self.pham_vi_nho[self.cong_cu.chi_so()] = l;
        if self.ve.is_some() {
            return;
        }
        let Some(c) = (self.bo.chon.len() == 1).then(|| self.bo.chinh()).flatten() else { return };
        let Some(z) = self.bo.lay(c) else { return };
        // Khung giữ không đổi phạm vi khi bấm nút: chỉ đổi chế độ sửa (Trang chọn = tách riêng trang đang sửa khi kéo,
        // Mọi / Lẻ / Chẵn = gom các khung của nhóm cho kéo cùng nhau)
        if z.loai == LoaiVung::Giu {
            return;
        }
        let ap = match l {
            LocTrang::TatCa => ApTrang::TatCa,
            LocTrang::Le => ApTrang::Le,
            LocTrang::Chan => ApTrang::Chan,
            LocTrang::TrangChon | LocTrang::VoDoi => match z.ap_trang {
                ApTrang::MotTrang(t) => ApTrang::MotTrang(t),
                _ => ApTrang::MotTrang(self.trang),
            },
        };
        self.bo.doi_ap_trang(c, ap, l == LocTrang::VoDoi);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn che_hien_theo_diem_gay_cua_prototype() {
        assert_eq!(che_theo_rong(1920.0), Che::Day);
        assert_eq!(che_theo_rong(1840.0), Che::Day);
        assert_eq!(che_theo_rong(1839.0), Che::Icon);
        assert_eq!(che_theo_rong(1550.0), Che::Icon);
        assert_eq!(che_theo_rong(1549.0), Che::Gon);
        assert_eq!(che_theo_rong(1346.0), Che::Gon);
        assert_eq!(che_theo_rong(1345.0), Che::Chat);
        assert!(Che::Day.co_nhan() && !Che::Icon.co_nhan());
        assert!(Che::Icon.co_icon_chon() && !Che::Gon.co_icon_chon());
        assert!(Che::Icon.co_buoc() && !Che::Gon.co_buoc() && !Che::Chat.co_buoc());
        assert_eq!((Che::Day.cao_hang(), Che::Icon.cao_hang()), (64.0, 52.0));
        assert_eq!((Che::Icon.rong_thanh(), Che::Gon.rong_thanh()), (94.0, 60.0));
        assert_eq!([Che::Day, Che::Icon, Che::Gon, Che::Chat].map(|c| c.nut().min_rong), [44.0, 33.0, 28.0, 24.0]);
    }

    #[test]
    fn buoc_nghieng_shift_alt() {
        assert_eq!((buoc_nghieng(false, false), buoc_nghieng(true, false), buoc_nghieng(false, true), buoc_nghieng(true, true)), (1, 10, 50, 50));
    }

    #[test]
    fn kho_cat_ten_va_mm() {
        assert_eq!(KhoCat::A4Doc.mm(), Some((210.0, 297.0)));
        assert_eq!(KhoCat::A3Doc.mm(), Some((297.0, 420.0)));
        assert!(KhoCat::TuDo.mm().is_none() && KhoCat::TheoNoiDung.mm().is_none());
        assert_eq!(KhoCat::DS.len(), 7);
        assert!(KhoCat::DS.iter().all(|k| !k.ten().is_empty()));
    }
}
