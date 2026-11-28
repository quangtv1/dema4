//! Thanh công cụ màn Xóa ghim: **1 hàng** theo prototype —
//! công cụ (Xóa ghim | Crop, phím Tab) · 4 góc (chỉ Xóa ghim) · 4 mép · Vùng xoá / Bảo vệ (hoặc Khung giữ + Frame ▾ ở Crop) ·
//! phạm vi trang (Mọi trang / Trang lẻ / Trang chẵn / Trang chọn + huy hiệu số trang) · AI layout · Nền trắng ·
//! Trái / Phải 90° · Nghiêng · Xoá vẽ ‖ Hoàn tác · ⚙ Cấu hình.
//!
//! Bề rộng cửa sổ quyết định cách hiện: ≥ 1840 nhãn dưới biểu tượng; < 1840 chỉ biểu tượng; ≤ 1549 gọn (bỏ chấm tròn
//! của nút chọn, bỏ nút ± nghiêng, thanh nghiêng ngắn); ≤ 1345 chặt nhất (nút nhỏ nhất). Công cụ và phạm vi trang xếp
//! 2 dòng nhỏ như prototype để cả hàng vừa bề rộng cột bên phải Danh sách; hẹp hơn nữa thì hàng cuộn ngang, Hoàn tác /
//! Cấu hình luôn nằm ở mép phải.

use eframe::egui::{self, Rect, Sense, Stroke};

use super::sua_vung::CongCu;
use super::thanh_mini::{nut_kich, vach, Hinh, GOC, MEP};
use super::thiet_ke as tk;
use super::widget::{self, font};
use super::{LocTrang, ManXoaGhim};
use crate::chuc_nang::xoa_ghim::loi::vung::{ApTrang, LoaiVung, ViTri};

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

impl Che {
    fn co_nhan(self) -> bool {
        self == Che::Day
    }
    /// Nút chọn có chấm tròn (kiểu radio) hay chỉ chữ tô nền.
    fn co_cham(self) -> bool {
        matches!(self, Che::Day | Che::Icon)
    }
    /// Nút − / + của thanh nghiêng.
    fn co_buoc(self) -> bool {
        matches!(self, Che::Day | Che::Icon)
    }
    fn kich_nut(self) -> egui::Vec2 {
        match self {
            Che::Day => egui::vec2(44.0, 50.0),
            Che::Icon => egui::vec2(33.0, 36.0),
            Che::Gon => egui::vec2(26.0, 36.0),
            Che::Chat => egui::vec2(22.0, 36.0),
        }
    }
    fn cao_hang(self) -> f32 {
        if self == Che::Day {
            60.0
        } else {
            44.0
        }
    }
    fn rong_thanh(self) -> f32 {
        match self {
            Che::Day => 140.0,
            Che::Icon => 66.0,
            Che::Gon => 46.0,
            Che::Chat => 40.0,
        }
    }
    fn khoang(self) -> f32 {
        match self {
            Che::Day => 5.0,
            Che::Icon | Che::Gon => 4.0,
            Che::Chat => 3.0,
        }
    }
    /// Bề rộng ô số của thanh nghiêng.
    fn rong_o_so(self) -> f32 {
        if matches!(self, Che::Day | Che::Icon) {
            58.0
        } else {
            44.0
        }
    }
}

/// Khổ giấy của Frame ▾ ở Crop (mm, rộng × cao như prototype); khung giữ vẽ theo đúng tỉ lệ khổ đã chọn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum KhoCat {
    #[default]
    TuDo,
    A4Doc,
    A4Ngang,
    A3Doc,
    A3Ngang,
    A5Doc,
    A5Ngang,
    Letter,
    Legal,
    TheoNoiDung,
}

impl KhoCat {
    pub const DS: [KhoCat; 10] = [KhoCat::TuDo, KhoCat::A4Doc, KhoCat::A4Ngang, KhoCat::A3Doc, KhoCat::A3Ngang, KhoCat::A5Doc, KhoCat::A5Ngang, KhoCat::Letter, KhoCat::Legal, KhoCat::TheoNoiDung];

    pub fn ten(self) -> &'static str {
        match self {
            KhoCat::TuDo => "Tự do",
            KhoCat::A4Doc => "A4 dọc",
            KhoCat::A4Ngang => "A4 ngang",
            KhoCat::A3Doc => "A3 dọc",
            KhoCat::A3Ngang => "A3 ngang",
            KhoCat::A5Doc => "A5 dọc",
            KhoCat::A5Ngang => "A5 ngang",
            KhoCat::Letter => "Letter",
            KhoCat::Legal => "Legal",
            KhoCat::TheoNoiDung => "Theo nội dung trang",
        }
    }

    /// Cỡ khổ (rộng, cao) mm; `None` = không ràng buộc tỉ lệ (Tự do, Theo nội dung).
    pub fn mm(self) -> Option<(f32, f32)> {
        Some(match self {
            KhoCat::A4Doc => (210.0, 297.0),
            KhoCat::A4Ngang => (297.0, 210.0),
            KhoCat::A3Doc => (297.0, 420.0),
            KhoCat::A3Ngang => (420.0, 297.0),
            KhoCat::A5Doc => (148.0, 210.0),
            KhoCat::A5Ngang => (210.0, 148.0),
            KhoCat::Letter => (215.9, 279.4),
            KhoCat::Legal => (215.9, 355.6),
            KhoCat::TuDo | KhoCat::TheoNoiDung => return None,
        })
    }
}

/// Khối 2 dòng nút chọn (cao 42, rộng `rong`) xếp giữa hàng như các nút biểu tượng; `noi(ui, i)` vẽ dòng `i` (0 / 1)
/// trong ô riêng cao 21 đặt đúng vị trí.
fn khoi_hai_dong(ui: &mut egui::Ui, rong: f32, mut noi: impl FnMut(&mut egui::Ui, usize)) {
    let (o, _) = ui.allocate_exact_size(egui::vec2(rong, 42.0), Sense::hover());
    for i in 0..2 {
        let dong = Rect::from_min_size(o.min + egui::vec2(0.0, 21.0 * i as f32), egui::vec2(rong, 21.0));
        let mut con = ui.new_child(egui::UiBuilder::new().max_rect(dong).layout(egui::Layout::left_to_right(egui::Align::Center)));
        con.spacing_mut().item_spacing.x = 8.0;
        noi(&mut con, i);
    }
}

/// Thanh nghiêng ngắn nhất khi hàng công cụ hẹp.
const THANH_TOI_THIEU: f32 = 24.0;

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
        let che = che_theo_rong(ui.ctx().content_rect().width());
        let tong = ui.available_rect_before_wrap();
        let o = Rect::from_min_size(tong.min, egui::vec2(tong.width(), che.cao_hang()));
        let rong_phai = 2.0 * che.kich_nut().x + 3.0 * che.khoang() + 20.0;
        // Phải: Hoàn tác · Cấu hình (luôn thấy)
        let o_phai = Rect::from_min_max(egui::pos2((o.right() - rong_phai).max(o.left()), o.top()), o.max);
        let mut phai = ui.new_child(egui::UiBuilder::new().max_rect(o_phai).layout(egui::Layout::right_to_left(egui::Align::Center)));
        phai.spacing_mut().item_spacing.x = che.khoang();
        phai.add_space(10.0);
        let kich = che.kich_nut();
        let nhan = |t| che.co_nhan().then_some(t);
        if nut_kich(&mut phai, Hinh::BanhRang, nhan("Cấu hình"), kich, false, true, "Cấu hình Xóa ghim", "Cấu hình Xóa ghim").clicked() {
            self.mo_cau_hinh = true;
        }
        if nut_kich(&mut phai, Hinh::Hoan, nhan("Hoàn tác"), kich, false, self.bo.co_hoan_tac(), "Hoàn tác", "Hoàn tác (Ctrl+Z)").clicked() {
            self.hoan_tac_chinh();
        }
        // Trái: các nhóm công cụ, cuộn ngang khi cửa sổ quá hẹp
        let o_trai = Rect::from_min_max(o.min, egui::pos2(o_phai.left(), o.bottom()));
        let mut trai = ui.new_child(egui::UiBuilder::new().max_rect(o_trai).layout(egui::Layout::left_to_right(egui::Align::Center)));
        trai.set_clip_rect(o_trai.intersect(ui.clip_rect()));
        egui::ScrollArea::horizontal().id_salt("xg_thanh_cuon").scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).auto_shrink([false, false]).show(&mut trai, |ui| {
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.add_space(10.0);
                ui.spacing_mut().item_spacing.x = che.khoang();
                self.hang_cong_cu(ui, che, o_trai.width() - 10.0);
            });
        });
        let p = ui.painter();
        p.hline(o.x_range(), o.bottom() - 0.5, Stroke::new(1.0, tk::VIEN_KHUNG));
        ui.allocate_rect(o, Sense::hover());
    }

    /// `kha_dung` = bề rộng còn cho nhóm công cụ (bên trái nhóm Hoàn tác / Cấu hình). Hàng quá dài thì thanh nghiêng co lại
    /// (tới `THANH_TOI_THIEU`) trước khi phải cuộn ngang.
    fn hang_cong_cu(&mut self, ui: &mut egui::Ui, che: Che, kha_dung: f32) {
        let id_giam = ui.scope_id().with("xg_thanh_nghieng_giam");
        let giam: f32 = ui.data(|d| d.get_temp(id_giam)).unwrap_or(0.0);
        let x0 = ui.cursor().left();
        self.cac_nhom_cong_cu(ui, che, giam);
        // Bề rộng hàng nếu thanh nghiêng đủ dài, trừ phần được phép co → mức co cần ở khung hình sau
        let tu_nhien = ui.cursor().left() - x0 - che.khoang() + giam;
        let can = (tu_nhien - kha_dung).clamp(0.0, (che.rong_thanh() - THANH_TOI_THIEU).max(0.0));
        if (can - giam).abs() > 0.5 {
            ui.data_mut(|d| d.insert_temp(id_giam, can));
            ui.ctx().request_repaint();
        }
    }

    fn cac_nhom_cong_cu(&mut self, ui: &mut egui::Ui, che: Che, giam_thanh: f32) {
        let kich = che.kich_nut();
        let nhan = |t| che.co_nhan().then_some(t);
        let (cat, trang) = (self.cong_cu == CongCu::Crop, self.trang);
        // Công cụ: Xóa ghim / Crop (2 dòng)
        let cong_cu = [(CongCu::XoaGhim, "Xóa ghim", "Xóa ghim: góc / mép / vẽ vùng xoá, bảo vệ (phím Tab để đổi)"), (CongCu::Crop, "Crop", "Crop: mép bị cắt · khung giữ phần giữ lại · Frame (phím Tab để đổi)")];
        let mut chon_moi = None;
        khoi_hai_dong(ui, 76.0, |ui, i| {
            let (cc, ten, tip) = cong_cu[i];
            if widget::tron_huy_hieu(ui, self.cong_cu == cc, ten, None, che.co_cham(), 76.0).on_hover_text(tip).clicked() {
                chon_moi = Some(cc);
            }
        });
        if let Some(cc) = chon_moi {
            self.chon_cong_cu(cc);
        }
        vach(ui);
        // 4 góc (Xóa ghim) · 4 mép
        if !cat {
            for ((v, ten), ngan) in GOC.into_iter().zip(["Góc TT", "Góc TP", "Góc DT", "Góc DP"]) {
                let bat = self.bo.co_vung(v, false, trang);
                let tip = format!("{ten} — {} vùng xoá ghim, theo phạm vi trang đang chọn", if bat { "bỏ" } else { "thêm" });
                if nut_kich(ui, Hinh::Goc(v), nhan(ngan), kich, bat, true, ten, &tip).clicked() {
                    self.bat_tat_co_san(v);
                }
            }
            vach(ui);
        }
        for (v, ten) in MEP {
            let bat = self.bo.co_vung(v, cat, trang);
            let tip = format!("{ten} — {} vùng {}, theo phạm vi trang đang chọn", if bat { "bỏ" } else { "thêm" }, if cat { "cắt bỏ mép (3 %)" } else { "xoá ghim" });
            if nut_kich(ui, Hinh::Canh(v), nhan(ten), kich, bat, true, ten, &tip).clicked() {
                self.bat_tat_co_san(v);
            }
        }
        vach(ui);
        // Vùng vẽ: Vùng xoá (−) / Bảo vệ (+) hoặc Khung giữ + Frame ▾
        if cat {
            let tip = "Khung giữ — kéo trên trang Gốc để vẽ, áp theo phạm vi trang đang chọn (thay khung cùng phạm vi) · Esc để thôi";
            if nut_kich(ui, Hinh::Khung, nhan("Khung giữ"), kich, self.ve == Some(LoaiVung::Giu), true, "Khung giữ", tip).clicked() {
                self.bat_ve(LoaiVung::Giu);
            }
            self.chon_frame(ui);
        } else {
            if nut_kich(ui, Hinh::Tru, nhan("Vùng xoá"), kich, self.ve == Some(LoaiVung::Xoa), true, "Vẽ vùng xoá", "Vẽ vùng xoá — kéo trên trang Gốc · Esc để thôi").clicked() {
                self.bat_ve(LoaiVung::Xoa);
            }
            if nut_kich(ui, Hinh::Cong, nhan("Bảo vệ"), kich, self.ve == Some(LoaiVung::BaoVe), true, "Vẽ vùng bảo vệ", "Vẽ vùng bảo vệ — không xoá vào; kéo trên trang Gốc · Esc để thôi").clicked() {
                self.bat_ve(LoaiVung::BaoVe);
            }
        }
        vach(ui);
        self.radio_pham_vi(ui, che);
        vach(ui);
        // AI layout · Nền trắng
        let co_mo_hinh = crate::chuc_nang::xoa_ghim::loi::mo_hinh::co_san();
        let nd = self.bo.tm.tuy_chon.nhan_dien && co_mo_hinh;
        let tip = if co_mo_hinh { "Nhận diện layout (AI) — bảo vệ khối chữ, bảng" } else { "Nhận diện layout (AI) — chưa có mô hình: bấm để tải ngay (37,5 MB)" };
        if nut_kich(ui, Hinh::Ai, nhan("AI layout"), kich, nd, true, "Nhận diện layout", tip).clicked() {
            if co_mo_hinh {
                self.bo.tm.tuy_chon.nhan_dien = !nd;
                self.bo.doi_chung();
            } else {
                // Chưa có mô hình: hộp tải ngay tại chỗ (không nhảy sang Cấu hình)
                self.loc_nghi.hop_ai = true;
            }
        }
        let mut nt = self.bo.tm.tuy_chon.nen_trang;
        if widget::o_tick(ui, &mut nt, "Nền trắng", true, "Nền trắng: tô vết bằng màu trắng thay màu nền đo được (cùng tuỳ chọn trong Cấu hình)") {
            self.bo.tm.tuy_chon.nen_trang = nt;
            self.bo.doi_chung();
        }
        vach(ui);
        // Xoay 90° · Nghiêng
        if nut_kich(ui, Hinh::XoayTrai, nhan("Trái 90°"), kich, false, true, "Trái 90°", "Xoay trái 90° (Shift+R: 180°) — theo phạm vi trang đang chọn").clicked() {
            self.xoay_chon(-90);
        }
        if nut_kich(ui, Hinh::XoayPhai, nhan("Phải 90°"), kich, false, true, "Phải 90°", "Xoay phải 90° (R; Shift+R: 180°) — theo phạm vi trang đang chọn").clicked() {
            self.xoay_chon(90);
        }
        self.nhom_nghieng(ui, che, giam_thanh);
        vach(ui);
        // Xoá vẽ
        let co_ve = !self.bo.moi_vung_ve_cua(self.cong_cu).is_empty();
        let tip = if cat { "Xóa khung giữ — xoá hết khung giữ đã vẽ (có hỏi lại)" } else { "Xóa vùng vẽ — xoá hết các vùng vẽ (có hỏi lại). Cạnh, góc giữ nguyên. Xoá riêng vùng đang chọn: phím Delete" };
        if nut_kich(ui, Hinh::Choi, nhan("Xoá vẽ"), kich, false, co_ve, "Xóa vùng vẽ", tip).clicked() {
            self.xac_nhan_xoa = Some(self.bo.moi_vung_ve_cua(self.cong_cu));
        }
        // Scan hướng: quét hướng trang + trang trắng các file đã tick (luôn chạy), duyệt ở bộ lọc Nghi
        let dang_quet = self.loc_nghi.dang_quet();
        let tip = "Scan hướng — quét hướng trang và trang trắng của các file đã tick, rồi duyệt ở bộ lọc Nghi trắng / Nghi xoay (tab lọc đầu khung Gốc)";
        if nut_kich(ui, Hinh::Quet, nhan("Scan hướng"), kich, dang_quet, !dang_quet, "Scan hướng", tip).clicked() {
            let ctx = ui.ctx().clone();
            self.bat_dau_quet(&ctx);
        }
    }

    /// Radio phạm vi trang: Mọi trang / Trang lẻ / Trang chẵn / Trang chọn (huy hiệu số trang) (+ Vô đối khi vẽ xoá).
    fn radio_pham_vi(&mut self, ui: &mut egui::Ui, che: Che) {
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
        // 2 cột × 2 dòng: Mọi trang · Trang lẻ / Trang chẵn · Trang chọn; Vô đối (nếu có) ở cột thứ 3 dòng đầu
        let vo_doi = ds.iter().position(|d| d.0 == LocTrang::VoDoi).map(|i| ds.remove(i));
        // Cột thẳng hàng: bề rộng theo mục rộng nhất mỗi cột
        let rong_chu = |ui: &egui::Ui, chu: &str| ui.painter().layout_no_wrap(chu.to_owned(), font(tk::CHU_CO), tk::CHU).size().x + if che.co_cham() { 20.0 } else { 12.0 };
        let rong_cot = [rong_chu(ui, "Trang chẵn").max(rong_chu(ui, "Mọi trang")), rong_chu(ui, "Trang chọn").max(rong_chu(ui, "Trang lẻ")) + if n > 1 { 26.0 } else { 0.0 }];
        let mut bam = None;
        let rong_khoi = rong_cot[0] + 8.0 + rong_cot[1] + if vo_doi.is_some() { 8.0 + rong_chu(ui, "Vô đối") } else { 0.0 };
        let hang_ds: Vec<&[(LocTrang, &str, String)]> = ds.chunks(2).collect();
        khoi_hai_dong(ui, rong_khoi, |ui, hang| {
            let Some(cac) = hang_ds.get(hang) else { return };
            for (cot, (l, ten, tip)) in cac.iter().enumerate() {
                let huy = (*l == LocTrang::TrangChon && n > 1).then_some(n);
                if widget::tron_huy_hieu(ui, hien == *l, *ten, huy, che.co_cham(), rong_cot[cot]).on_hover_text(tip.clone()).clicked() {
                    bam = Some(*l);
                }
            }
            if let (0, Some((l, ten, tip))) = (hang, &vo_doi) {
                if widget::tron_huy_hieu(ui, hien == *l, *ten, None, che.co_cham(), 0.0).on_hover_text(tip.clone()).clicked() {
                    bam = Some(*l);
                }
            }
        });
        if let Some(l) = bam {
            self.chon_loc_trang(l);
        }
    }

    /// Frame ▾ của Crop: chọn khổ để khung giữ đúng tỉ lệ (áp khi vẽ khung giữ).
    fn chon_frame(&mut self, ui: &mut egui::Ui) {
        let hien = self.kho_cat;
        egui::ComboBox::from_id_salt("xg_frame")
            .icon(widget::mui_ten)
            .width(124.0)
            .selected_text(egui::RichText::new(format!("Frame: {}", hien.ten())).font(font(tk::CHU_CO)))
            .show_ui(ui, |ui| {
                for k in KhoCat::DS {
                    let chu = match k.mm() {
                        Some((w, h)) => format!("{}  {}×{}", k.ten(), w, h).replace('.', ","),
                        None => k.ten().to_string(),
                    };
                    if ui.selectable_label(hien == k, egui::RichText::new(chu).font(font(tk::CHU_CO))).clicked() {
                        self.kho_cat = k;
                    }
                }
            })
            .response
            .on_hover_text("Frame: khổ giấy của khung giữ — chọn rồi vẽ khung, khung giữ đúng tỉ lệ khổ (Shift: tự do)")
            .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, "Frame"));
    }

    /// Nghiêng: [−] thanh ±45° phi tuyến [+] ô số (độ) và ↺ 0°; áp theo phạm vi trang đang chọn.
    fn nhom_nghieng(&mut self, ui: &mut egui::Ui, che: Che, giam_thanh: f32) {
        let muc = self.muc();
        // Giá trị của đúng mức đang áp (Mọi / Lẻ / Chẵn / Trang chọn), không phải góc đang thắng ở trang đang xem
        let g = self.bo.gia_tri_hien(crate::chuc_nang::xoa_ghim::loi::thao_tac::LoaiThaoTac::Nghieng, &muc, self.trang);
        let buoc_nut = |ui: &mut egui::Ui, chu: &str, dau: i16, ten: &str| -> Option<i16> {
            let (o, ph) = ui.allocate_exact_size(egui::vec2(20.0, 24.0), Sense::click());
            let p = ui.painter();
            let nen = if ph.hovered() { tk::NEN_NUT_HOVER } else { tk::NEN_NUT };
            p.rect(o, 3.0, nen, Stroke::new(1.0, tk::VIEN), egui::StrokeKind::Inside);
            p.text(o.center(), egui::Align2::CENTER_CENTER, chu, font(tk::CHU_CO + 1.0), tk::CHU);
            ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, ten));
            let ph = ph.on_hover_text(format!("{ten} (Shift: 1°, Alt: 5°) — phím [ ]"));
            let (shift, alt) = ui.input(|i| (i.modifiers.shift, i.modifiers.alt));
            ph.clicked().then(|| dau * buoc_nghieng(shift, alt))
        };
        let mut moi: Option<(i16, bool)> = None;
        if che.co_buoc() {
            if let Some(d) = buoc_nut(ui, "−", -1, "Nghiêng −0,1°") {
                moi = Some((g + d, true));
            }
        }
        let kq = widget::thanh_nghieng(ui, g, che.rong_thanh() - giam_thanh, true);
        if kq.bat_dau {
            self.nghieng_moi_keo = true;
        }
        if kq.bam_dup {
            self.bo.nghieng_ve_0(&muc);
        } else if let Some(v) = kq.moi {
            moi = Some((v, std::mem::take(&mut self.nghieng_moi_keo)));
        }
        if che.co_buoc() {
            if let Some(d) = buoc_nut(ui, "+", 1, "Nghiêng +0,1°") {
                moi = Some((g + d, true));
            }
        }
        let mut do_hien = g as f32 / 10.0;
        if widget::o_so_thap_phan(ui, &mut do_hien, (-45.0, 45.0), che.rong_o_so(), "°", true, "Nghiêng (số)") {
            moi = Some(((do_hien * 10.0).round() as i16, true));
        }
        let (o, ph) = ui.allocate_exact_size(egui::vec2(30.0, 24.0), Sense::click());
        let nen = if ph.hovered() { tk::NEN_NUT_HOVER } else { tk::NEN_NUT };
        ui.painter().rect(o, 3.0, nen, Stroke::new(1.0, tk::VIEN), egui::StrokeKind::Inside);
        ui.painter().text(o.center(), egui::Align2::CENTER_CENTER, "0°", font(tk::CHU_CO), if g == 0 { tk::CHU_MO } else { tk::CHU });
        ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, g != 0, "Nghiêng về 0°"));
        if ph.on_hover_text("Về 0° (phím 0, hoặc bấm đúp thanh)").clicked() {
            self.bo.nghieng_ve_0(&muc);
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
    }

    /// Lựa chọn đang hiện ở nhóm phạm vi trang: đang vẽ → phạm vi sắp vẽ; chọn đúng 1 vùng → phạm vi vùng đó.
    pub(super) fn loc_hien(&self) -> LocTrang {
        if self.ve.is_some() {
            return self.loc_trang;
        }
        match (self.bo.chon.len(), self.bo.vung_chon()) {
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
        assert!(Che::Icon.co_cham() && !Che::Gon.co_cham());
        assert!(Che::Icon.co_buoc() && !Che::Gon.co_buoc() && !Che::Chat.co_buoc());
    }

    #[test]
    fn buoc_nghieng_shift_alt() {
        assert_eq!((buoc_nghieng(false, false), buoc_nghieng(true, false), buoc_nghieng(false, true), buoc_nghieng(true, true)), (1, 10, 50, 50));
    }

    #[test]
    fn kho_cat_ten_va_mm() {
        assert_eq!(KhoCat::A4Doc.mm(), Some((210.0, 297.0)));
        assert_eq!(KhoCat::A3Ngang.mm(), Some((420.0, 297.0)));
        assert!(KhoCat::TuDo.mm().is_none() && KhoCat::TheoNoiDung.mm().is_none());
        assert_eq!(KhoCat::DS.len(), 10);
        assert!(KhoCat::DS.iter().all(|k| !k.ten().is_empty()));
    }
}
