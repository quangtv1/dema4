//! Biểu tượng + nút dùng chung của thanh công cụ, và thanh công cụ **mini** (bấm ^ thu gọn): 1 hàng biểu tượng —
//! công cụ · 4 góc / 4 mép · vẽ vùng / khung giữ · phạm vi trang · xoay · Xóa vùng vẽ · AI (nhận diện layout).
//! Cùng hành vi với thanh đầy đủ; nút đang bật nền xanh nhạt.

use eframe::egui::{self, Rect, Sense, Stroke, StrokeKind};

use super::sua_vung::CongCu;
use super::icon_svg;
use super::thiet_ke as tk;
use super::widget::{self, font};
use super::{LocTrang, ManXoaGhim};
use crate::chuc_nang::xoa_ghim::core::vung::{LoaiVung, ViTri};

/// Cao hàng mini.
pub(super) const CAO_MINI: f32 = 44.0;
/// Cỡ nút chỉ có biểu tượng ở hàng mini.
const NUT_MINI: KieuNut = KieuNut { min_rong: 32.0, cao: 30.0, icon: 22.0 };

/// Khoá icon (`icon_svg`) của góc / mép.
pub(super) fn icon_vi_tri(v: ViTri) -> &'static str {
    match v {
        ViTri::GocTrenTrai => "goc_tt",
        ViTri::GocTrenPhai => "goc_tp",
        ViTri::GocDuoiTrai => "goc_dt",
        ViTri::GocDuoiPhai => "goc_dp",
        ViTri::CanhTren => "mep_tren",
        ViTri::CanhDuoi => "mep_duoi",
        ViTri::CanhTrai => "mep_trai",
        _ => "mep_phai",
    }
}

/// Cỡ nút biểu tượng `.ib`: bề rộng tối thiểu (nở theo chữ nhãn), cao, cỡ icon.
#[derive(Clone, Copy)]
pub(super) struct KieuNut {
    pub min_rong: f32,
    pub cao: f32,
    pub icon: f32,
}

/// Màu nút đang bật: xanh (mặc định) hoặc đỏ (mép cắt ở Crop).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum MauBat {
    Xanh,
    Do,
}

/// Bề rộng nút `.ib`: tối thiểu `min_rong`, nở theo chữ nhãn (đệm 4 + viền 1 mỗi bên).
pub(super) fn rong_nut(ui: &egui::Ui, k: KieuNut, nhan: Option<&str>) -> f32 {
    let noi = nhan.map_or(0.0, |t| ui.painter().layout_no_wrap(t.to_string(), font(tk::IB_CHU), tk::IB_NHAN).size().x);
    k.min_rong.max(k.icon.max(noi) + if nhan.is_some() { 10.0 } else { 2.0 })
}

/// Vẽ + tương tác nút `.ib` trong khung `o` (đã tính chỗ): icon `icon` (khoá `icon_svg`), nhãn nhỏ dưới icon nếu có.
/// Nhãn: icon ở đỉnh nội dung, khe 6, dòng chữ 12 (cỡ 10); cả khối canh giữa nút như flex cột của prototype.
#[allow(clippy::too_many_arguments)]
pub(super) fn ve_nut(ui: &mut egui::Ui, o: Rect, icon: &str, nhan: Option<&str>, k: KieuNut, bat: Option<MauBat>, duoc: bool, ten: &str, tip: &str) -> egui::Response {
    let id = ui.make_persistent_id(("xg_ib", ten));
    let ph = ui.interact(o, id, if duoc { Sense::click() } else { Sense::hover() });
    let p = ui.painter();
    match bat {
        Some(MauBat::Xanh) => {
            p.rect(o, super::widget::bo_o(5.0), tk::IB_BAT_NEN, Stroke::new(1.0, tk::IB_BAT_VIEN), StrokeKind::Inside);
        }
        Some(MauBat::Do) => {
            p.rect(o, super::widget::bo_o(5.0), tk::IB_DO_NEN, Stroke::new(1.0, tk::IB_DO_VIEN), StrokeKind::Inside);
        }
        None if duoc && ph.hovered() => {
            p.rect_filled(o, super::widget::bo_o(5.0), tk::IB_HOVER);
        }
        None => {}
    }
    let (mau_icon, mau_chu) = match (duoc, bat) {
        (false, _) => (tk::IB_MO, tk::IB_MO),
        (_, Some(MauBat::Xanh)) => (tk::XANH, tk::XANH),
        (_, Some(MauBat::Do)) => (tk::DO_NUT, tk::DO_NUT),
        (_, None) => (tk::IB_NET, tk::IB_NHAN),
    };
    let x = o.center().x;
    match nhan {
        Some(chu) => {
            // Nội dung: icon + 6 + dòng 12 (nhân theo cỡ chữ); canh giữa phần trong (viền 1, đệm trên 3 / dưới 4)
            let noi = k.icon + 6.0 + tk::cc(12.0);
            // Đỉnh nút đã làm tròn lên nửa điểm; nội dung theo toạ độ bố cục gốc (làm tròn xuống) như trình duyệt
            let y0 = (o.top() + 4.0 + ((o.height() - 9.0 - noi) / 2.0)).floor();
            icon_svg::ve(ui, Rect::from_min_size(egui::pos2(x - k.icon / 2.0, y0), egui::vec2(k.icon, k.icon)), icon, Some(mau_icon));
            let g = ui.painter().layout_no_wrap(chu.to_string(), font(tk::IB_CHU), mau_chu);
            let dong = y0 + k.icon + 6.0 + tk::cc(6.0);
            ui.painter().galley(egui::pos2(x - g.size().x / 2.0, dong - g.size().y / 2.0 + tk::IB_CHU_LECH), g, mau_chu);
        }
        None => icon_svg::ve(ui, Rect::from_center_size(o.center(), egui::vec2(k.icon, k.icon)), icon, Some(mau_icon)),
    }
    ph.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, duoc, bat.is_some(), ten));
    // Mô tả hiện ngay khi rê chuột (kể cả nút mờ) — nút chỉ có hình nên cần biết chức năng
    widget::tooltip_ngay(ui, &ph, tip);
    ph
}

/// 1 nút mini (đặt theo layout): nền xanh nhạt khi `dang`, xám khi rê chuột; mờ khi `!duoc`. Tên trợ năng = `ten`.
pub(super) fn nut(ui: &mut egui::Ui, icon: &str, dang: bool, duoc: bool, ten: &str, tip: &str) -> egui::Response {
    let k_nut = KieuNut { min_rong: tk::kh(NUT_MINI.min_rong), cao: tk::kh(NUT_MINI.cao), ..NUT_MINI };
    let (o, _) = ui.allocate_exact_size(egui::vec2(k_nut.min_rong, k_nut.cao), Sense::hover());
    let ph = ve_nut(ui, o, icon, None, k_nut, dang.then_some(MauBat::Xanh), duoc, ten, tip);
    // Icon Trang lẻ / chẵn có chữ trong SVG (bộ đọc không vẽ chữ) → in bằng painter
    let chu = match icon {
        "trang_le" => Some("1·3"),
        "trang_chan" => Some("2·4"),
        _ => None,
    };
    if let Some(chu) = chu {
        let k = NUT_MINI.icon / 24.0;
        let mau = if !duoc { tk::IB_MO } else if dang { tk::XANH } else { tk::IB_NET };
        let goc = o.center() - egui::vec2(12.0, 12.0) * k;
        ui.painter().text(goc + egui::vec2(12.0, 18.0) * k, egui::Align2::CENTER_BOTTOM, chu, font(6.5 * k * 1.1), mau);
    }
    ph
}

pub(super) fn vach(ui: &mut egui::Ui) {
    ui.add_space(4.0);
    widget::vach_doc(ui, 22.0);
    ui.add_space(4.0);
}

/// Biểu tượng 4 góc theo thứ tự trên trái, trên phải, dưới trái, dưới phải: (vị trí, tên).
pub(super) const GOC: [(ViTri, &str); 4] = [(ViTri::GocTrenTrai, "Góc trên trái"), (ViTri::GocTrenPhai, "Góc trên phải"), (ViTri::GocDuoiTrai, "Góc dưới trái"), (ViTri::GocDuoiPhai, "Góc dưới phải")];
/// 4 mép: trên, dưới, trái, phải.
pub(super) const MEP: [(ViTri, &str); 4] = [(ViTri::CanhTren, "Mép trên"), (ViTri::CanhDuoi, "Mép dưới"), (ViTri::CanhTrai, "Mép trái"), (ViTri::CanhPhai, "Mép phải")];

impl ManXoaGhim {
    pub(super) fn thanh_mini(&mut self, ui: &mut egui::Ui) {
        // Không chừa khe dọc dưới hàng: khung trang nằm sát vạch đáy
        let khe = std::mem::replace(&mut ui.spacing_mut().item_spacing.y, 0.0);
        let (o, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), tk::kh(CAO_MINI)), Sense::hover());
        ui.spacing_mut().item_spacing.y = khe;
        if !super::widget::la_red_hat() {
            ui.painter().hline(o.x_range(), o.bottom() - 0.5, Stroke::new(1.0, tk::VIEN_KHUNG));
        }
        let mut h = ui.new_child(egui::UiBuilder::new().max_rect(o.shrink2(egui::vec2(10.0, 0.0))).layout(egui::Layout::left_to_right(egui::Align::Center)));
        h.spacing_mut().item_spacing.x = 4.0;
        let ui = &mut h;
        let (cat, trang) = (self.cong_cu == CongCu::Crop, self.trang);
        // Công cụ
        for (cc, ten) in [(CongCu::XoaGhim, "Xóa ghim"), (CongCu::Crop, "Crop")] {
            if nut(ui, if cc == CongCu::Crop { "tab_crop" } else { "tab_xoa" }, self.cong_cu == cc, true, ten, &format!("Công cụ {ten} (Tab đổi công cụ)")).clicked() {
                self.chon_cong_cu(cc);
            }
        }
        vach(ui);
        // 4 góc (chỉ Xóa ghim) · 4 mép
        if !cat {
            for (v, ten) in GOC {
                let bat = self.bo.co_vung(v, false, trang);
                if nut(ui, icon_vi_tri(v), bat, true, ten, &format!("{ten} — bấm để {}", if bat { "bỏ" } else { "thêm" })).clicked() {
                    self.bat_tat_co_san(v);
                }
            }
            vach(ui);
        }
        for (v, ten) in MEP {
            let bat = self.bo.co_vung(v, cat, trang);
            if nut(ui, icon_vi_tri(v), bat, true, ten, &format!("{ten} — bấm để {}", if bat { "bỏ" } else if cat { "cắt" } else { "thêm" })).clicked() {
                self.bat_tat_co_san(v);
            }
        }
        vach(ui);
        // Vẽ vùng / khung giữ
        if cat {
            if nut(ui, "khung_giu", self.ve == Some(LoaiVung::Giu), true, "Khung giữ", "Khung giữ — Frame khổ giấy: đặt vào tâm trang; Tự do: kéo trên trang Gốc · chọn khung: gõ số mm hoặc phím mũi tên dời 1 mm (Shift 5 mm) · Esc để thôi").clicked() {
                self.bam_khung_giu();
            }
        } else {
            if nut(ui, "tru", self.ve == Some(LoaiVung::Xoa), true, "Vẽ vùng xoá", "Vẽ vùng xoá — kéo trên trang Gốc · Esc để thôi").clicked() {
                self.bat_ve(LoaiVung::Xoa);
            }
            if nut(ui, "cong", self.ve == Some(LoaiVung::BaoVe), true, "Vẽ vùng bảo vệ", "Vẽ vùng bảo vệ — kéo trên trang Gốc · Esc để thôi").clicked() {
                self.bat_ve(LoaiVung::BaoVe);
            }
            if nut(ui, "but_long", self.but.bat, true, "Bút lông xoá", super::thanh_tren::TIP_BUT).clicked() {
                self.bat_but();
            }
            self.o_be_day_but(ui);
        }
        vach(ui);
        // Phạm vi trang
        let hien = self.loc_hien();
        let n = self.so_trang_chon();
        let mut ds = vec![(LocTrang::TatCa, "moi_trang", "Mọi trang"), (LocTrang::Le, "trang_le", "Trang lẻ"), (LocTrang::Chan, "trang_chan", "Trang chẵn"), (LocTrang::TrangChon, "trang_nay", "Trang chọn")];
        if self.co_vo_doi() {
            ds.push((LocTrang::VoDoi, "vung_xoa", "Vô đối"));
        }
        for (l, hinh, ten) in ds {
            let tip = if l == LocTrang::TrangChon { format!("Phạm vi: {ten} ({n} trang)") } else { format!("Phạm vi: {ten}") };
            if nut(ui, hinh, hien == l, true, ten, &tip).clicked() {
                self.chon_loc_trang(l);
            }
        }
        vach(ui);
        if nut(ui, "xoay_trai", false, true, "Trái 90°", "Xoay trái 90° (Shift+R: 180°) theo phạm vi trang").clicked() {
            self.xoay_chon(-90);
        }
        if nut(ui, "xoay_phai", false, true, "Phải 90°", "Xoay phải 90° (R) theo phạm vi trang").clicked() {
            self.xoay_chon(90);
        }
        vach(ui);
        let co_ve = !self.bo.moi_vung_cua(self.cong_cu).is_empty() || (self.cong_cu == super::sua_vung::CongCu::XoaGhim && self.bo.so_net() > 0);
        if nut(ui, "xoa_ve", false, co_ve, "Xóa vùng vẽ", "Xoá hết mọi vùng của công cụ đang dùng (vẽ tay, cạnh, góc; Xóa ghim gồm cả nét bút lông), như chưa vẽ gì (có hỏi lại).").clicked() {
            self.xac_nhan_xoa = Some(self.bo.moi_vung_cua(self.cong_cu));
        }
        if nut(ui, "scan_huong", self.loc_nghi.dang_quet(), !self.loc_nghi.dang_quet(), "Scan hướng", "Scan hướng — phân tích lại từ đầu hướng trang và trang trắng của các file đã tick (có hỏi nếu sẽ bỏ nhãn đã gán), rồi duyệt ở bộ lọc Nghi trắng / Nghi xoay").clicked() {
            let ctx = ui.ctx().clone();
            self.bam_scan_huong(&ctx);
        }
        vach(ui);
        let co_mo_hinh = crate::chuc_nang::xoa_ghim::core::mo_hinh::co_san();
        let nd = self.bo.tm.tuy_chon.nhan_dien && co_mo_hinh;
        let tip = if co_mo_hinh { "Nhận diện layout — bảo vệ khối chữ, bảng" } else { "Nhận diện layout — chưa có mô hình: bấm để tải ngay (37,5 MB)" };
        if nut(ui, "ai", nd, true, "Nhận diện layout", tip).clicked() {
            if co_mo_hinh {
                self.bo.tm.tuy_chon.nhan_dien = !nd;
                self.bo.doi_chung();
            } else {
                self.loc_nghi.hop_ai = true;
            }
        }
    }
}
