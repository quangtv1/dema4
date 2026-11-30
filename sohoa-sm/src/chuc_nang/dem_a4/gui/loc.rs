//! Bộ lọc bảng: theo khổ / cảnh báo / lỗi / ký số, thanh tab lọc và liên kết lọc.

use eframe::egui::{self, RichText, Stroke, TextStyle};

use super::{BoLoc, DongBang, LocKySo, UngDung};
use crate::chung::pdf::dem::KHO;
use crate::giao_dien::chu_de::{ChuDam, CHU, CHU_MO, NEN_TAB, NEN_TAB_CHON, NUT_HOVER, VIEN, VIEN_TAB_CHON};
use crate::giao_dien::dinh_dang::so_nguyen;

/// Liên kết chữ kiểu web: rê chuột hiện gạch chân và con trỏ bàn tay; đang chọn thì in đậm, gạch chân;
/// không có dữ liệu thì chữ mờ, không bấm được. Trả về true khi được bấm.
pub(super) fn lien_ket(ui: &mut egui::Ui, chu: RichText, dang_chon: bool, bat: bool) -> bool {
    let chu = if dang_chon { chu.dam() } else if bat { chu } else { chu.color(CHU_MO) };
    let phan_hoi = ui.add(egui::Label::new(chu).selectable(false).sense(if bat { egui::Sense::click() } else { egui::Sense::hover() }));
    if bat && (phan_hoi.hovered() || dang_chon) {
        let r = phan_hoi.rect;
        let mau = ui.style().visuals.override_text_color.unwrap_or(CHU);
        ui.painter().hline(r.x_range(), r.bottom(), Stroke::new(1.0, mau));
    }
    bat && phan_hoi.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

impl UngDung {
    /// Chỉ số các dòng hiện theo bộ lọc; tính lại khi đổi bộ lọc hoặc có thêm dòng
    pub(super) fn dong_hien(&mut self) -> Option<&[usize]> {
        // Không lọc gì cả thì hiện toàn bộ (None)
        if self.bo_loc == BoLoc::TatCa && self.loc_ky_so == LocKySo::TatCa {
            return None;
        }
        let khoa = (self.bo_loc, self.loc_ky_so, self.dong.len());
        let can_tinh = !matches!(&self.da_loc, Some((k, _)) if *k == khoa);
        if can_tinh {
            let (bo_loc, loc_ky) = (self.bo_loc, self.loc_ky_so);
            let chon: Vec<usize> = self
                .dong
                .iter()
                .enumerate()
                .filter(|(_, d)| {
                    let hop_bo_loc = match (bo_loc, d) {
                        (BoLoc::TatCa, _) => true,
                        (BoLoc::CanhBao, DongBang::Trang { canh_bao, .. }) => *canh_bao,
                        (BoLoc::Loi, DongBang::Loi(_)) => true,
                        (BoLoc::Kho(k), DongBang::Trang { file, .. }) => self.kho_cua_file[*file] & (1 << k) != 0,
                        _ => false,
                    };
                    let hop_ky = match loc_ky {
                        LocKySo::TatCa => true,
                        LocKySo::Co => matches!(d, DongBang::Trang { o, .. } if o[8] == "Có"),
                    };
                    hop_bo_loc && hop_ky
                })
                .map(|(i, _)| i)
                .collect();
            self.da_loc = Some((khoa, chon));
        }
        self.da_loc.as_ref().map(|(_, v)| v.as_slice())
    }

    /// Hàng hệ số A0..A7, chỉ hiện khi bấm nút "Hệ số"; giá trị màu xám, căn giữa ô
    /// Bấm vào một liên kết lọc: chọn bộ lọc đó, bấm lại bộ lọc đang chọn thì bỏ lọc
    pub(super) fn bam_loc(&mut self, loc: BoLoc) {
        self.bo_loc = if self.bo_loc == loc { BoLoc::TatCa } else { loc };
    }

    /// Thanh tab lọc liền khối ở đầu bảng: Tất cả, A0..A7 chia đều, không có khe.
    /// Tab đang chọn nền xanh nhạt + gạch xanh ở đáy; bấm lại tab đang chọn thì về Tất cả.
    pub(super) fn thanh_tab_loc(&mut self, ui: &mut egui::Ui) {
        const CAO_TAB: f32 = 30.0;
        // Trải hết bề ngang khung bảng (kể cả lề trong 2px mỗi bên)
        let (vung, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), CAO_TAB), egui::Sense::hover());
        let vung = vung.expand2(egui::vec2(2.0, 0.0));
        let rong = vung.width() / 9.0;
        let painter = ui.painter().clone();
        let mut bam: Option<BoLoc> = None;

        let muc: Vec<(BoLoc, String, bool)> = std::iter::once((BoLoc::TatCa, format!("Tất cả ({})", so_nguyen(self.dong.len())), true))
            .chain((0..8).map(|k| {
                let n = self.thong_ke.theo_kho[k];
                (BoLoc::Kho(k), format!("{} ({})", KHO[k], so_nguyen(n)), n > 0)
            }))
            .collect();

        for (i, (loc, chu, bat)) in muc.into_iter().enumerate() {
            let o = egui::Rect::from_min_size(vung.min + egui::vec2(i as f32 * rong, 0.0), egui::vec2(rong, CAO_TAB));
            let phan_hoi = ui.interact(o, ui.scope_id().with(("tab_loc", i)), if bat { egui::Sense::click() } else { egui::Sense::hover() });
            let dang_chon = self.bo_loc == loc;
            let nen = if dang_chon {
                NEN_TAB_CHON
            } else if bat && phan_hoi.hovered() {
                NUT_HOVER
            } else {
                NEN_TAB
            };
            painter.rect_filled(o, 0.0, nen);
            if dang_chon {
                let day = egui::Rect::from_min_max(egui::pos2(o.left(), o.bottom() - 2.0), o.max);
                painter.rect_filled(day, 0.0, VIEN_TAB_CHON);
            }
            let mut chu = RichText::new(chu);
            chu = if dang_chon { chu.dam() } else if bat { chu } else { chu.color(CHU_MO) };
            let galley = egui::WidgetText::from(chu).into_galley(ui, Some(egui::TextWrapMode::Truncate), o.width() - 8.0, TextStyle::Button);
            painter.galley(o.center() - galley.size() / 2.0, galley, CHU);
            if bat && phan_hoi.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                bam = Some(loc);
            }
        }
        painter.hline(vung.x_range(), vung.bottom(), Stroke::new(1.0, VIEN));

        match bam {
            Some(BoLoc::TatCa) => self.bo_loc = BoLoc::TatCa,
            Some(loc) => self.bam_loc(loc),
            None => {}
        }
    }
}
