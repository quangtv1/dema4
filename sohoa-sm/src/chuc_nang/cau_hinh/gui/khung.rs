//! Khung trang Cấu hình: toàn cửa sổ (`ve_trang`) hoặc cửa sổ thu nhỏ nổi trên màn chức năng (`ve_cua_so`). Việc chung
//! (phím tắt, Lưu, Huỷ, Khôi phục mặc định, hỏi trước khi rời, thông báo) ở đây; hình vẽ theo mẫu giao diện đang chọn:
//! `red_hat` (các tấm trắng bo trên nền xám) hoặc `co_dien` (cột trái xám nhạt, thẻ trắng viền mảnh). Đổi mẫu ở mục
//! Cấu hình chung thì khung đổi theo ngay, vẫn đúng mục đang xem.
//!
//! Phím: Esc = quay lại (còn thay đổi → hỏi), Ctrl+S = Lưu, Ctrl+M = đổi kiểu cửa sổ, Ctrl+B = thu / mở cột trái.

use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, RichText};

use super::hop_cau_hinh::{HopCauHinh, TabCauHinh};
use super::CHU;
use crate::chung::cau_hinh::CauHinh;
use crate::giao_dien::chu_de::{co as co_chu, khung as khung_chu, la_co_dien};
use crate::giao_dien::khung_hop as kh;

mod co_dien;
mod red_hat;

const CUA_SO: egui::Vec2 = egui::vec2(1120.0, 700.0);
const THOI_TOAST: Duration = Duration::from_millis(2400);

/// Kết quả 1 khung hình của trang.
pub enum KetQuaTrang {
    Mo,
    /// Rời trang (không lưu gì thêm).
    Dong,
    /// Lưu bản nháp, ở lại trang.
    Luu(CauHinh),
    /// Lưu rồi rời trang ("Lưu và quay lại").
    LuuDong(CauHinh),
}

/// Chữ trạng thái ở đầu trang: "Đã lưu", "Chưa lưu" (mục đang xem còn thay đổi), kèm số chức năng chưa lưu nếu nhiều hơn.
fn chu_trang_thai(so_doi: usize, co_tab: bool) -> String {
    let mut chu = if co_tab { "Chưa lưu".to_string() } else { "Đã lưu".to_string() };
    if so_doi > 1 || (so_doi > 0 && !co_tab) {
        chu += &format!(" · {so_doi} chức năng chưa lưu");
    }
    chu
}

impl HopCauHinh {
    /// Toàn cửa sổ: cột trái + nội dung chiếm vùng `ui` (màn chức năng không vẽ).
    pub fn ve_trang(&mut self, ui: &mut egui::Ui) -> KetQuaTrang {
        let mut kq = KetQuaTrang::Mo;
        let ctx = ui.ctx().clone();
        self.phim(&ctx, &mut kq);
        if la_co_dien(&ctx) {
            self.trang_co_dien(ui, &mut kq);
        } else {
            self.trang_red_hat(ui, &mut kq);
        }
        self.hop_roi(&ctx, &mut kq);
        self.ve_toast(&ctx);
        kq
    }

    /// Cửa sổ thu nhỏ nổi trên màn chức năng (gọi **trước** khi vẽ màn: phím đã dùng ở đây bị lấy khỏi hàng sự kiện để
    /// màn phía sau không nhận).
    pub fn ve_cua_so(&mut self, ctx: &egui::Context) -> KetQuaTrang {
        let mut kq = KetQuaTrang::Mo;
        self.phim(ctx, &mut kq);
        let ph = if la_co_dien(ctx) { self.cua_so_co_dien(ctx, &mut kq) } else { self.cua_so_red_hat(ctx, &mut kq) };
        if ph.should_close() && !self.hoi_roi {
            self.yeu_cau_roi(&mut kq);
        }
        self.hop_roi(ctx, &mut kq);
        self.ve_toast(ctx);
        // Màn phía sau không nhận phím khi Cấu hình đang mở (vd phím B gán nhãn ở Tách)
        ctx.input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Key { .. } | egui::Event::Text(_))));
        kq
    }

    fn phim(&mut self, ctx: &egui::Context, kq: &mut KetQuaTrang) {
        if std::mem::take(&mut self.xin_roi) && !self.hoi_roi {
            self.yeu_cau_roi(kq);
        }
        if self.hoi_roi {
            return;
        }
        let dang_go = ctx.egui_wants_keyboard_input();
        let (esc, luu, cua_so, thu) = ctx.input(|i| {
            let c = i.modifiers.command;
            (i.key_pressed(egui::Key::Escape), c && i.key_pressed(egui::Key::S), c && i.key_pressed(egui::Key::M), c && i.key_pressed(egui::Key::B))
        });
        if luu {
            self.luu(kq, false);
        }
        if dang_go {
            return;
        }
        if esc {
            self.yeu_cau_roi(kq);
        }
        if cua_so {
            self.doi_kieu_cua_so();
        }
        if thu {
            self.doi_thu_ds();
        }
    }

    /// Rời Cấu hình từ ngoài trang (bấm Trang chủ / Chức năng trên thanh menu): `true` = không còn thay đổi, rời được
    /// ngay; `false` = còn thay đổi, đã mở hộp hỏi "Lưu thay đổi trước khi quay lại?".
    pub fn xin_roi(&mut self) -> bool {
        if self.ds_doi().is_empty() {
            return true;
        }
        self.hoi_roi = true;
        false
    }

    /// Đang hiện hộp hỏi lưu trước khi rời.
    pub fn dang_hoi_roi(&self) -> bool {
        self.hoi_roi
    }

    /// Quay lại / Esc / ✕: còn thay đổi → hỏi, không thì rời.
    fn yeu_cau_roi(&mut self, kq: &mut KetQuaTrang) {
        if self.ds_doi().is_empty() {
            *kq = KetQuaTrang::Dong;
        } else {
            self.hoi_roi = true;
        }
    }

    fn luu(&mut self, kq: &mut KetQuaTrang, dong: bool) {
        let n = self.ds_doi().len();
        if n == 0 && !dong {
            return;
        }
        if !self.loi().is_empty() {
            self.bao("Sửa ô đang báo đỏ trước khi lưu");
            return;
        }
        if n > 0 {
            self.bao(format!("Đã lưu {n} chức năng"));
        }
        *kq = if dong { KetQuaTrang::LuuDong(self.nhap.clone()) } else { KetQuaTrang::Luu(self.nhap.clone()) };
    }

    pub(crate) fn bao(&mut self, chu: impl Into<String>) {
        self.toast = Some((chu.into(), Instant::now()));
    }

    /// "Khôi phục mặc định": đưa mục đang xem về mặc định (Giao diện áp ngay, mục khác chờ Lưu).
    fn bam_mac_dinh(&mut self) {
        let t = self.tab;
        self.mac_dinh_tab();
        if t == TabCauHinh::Chung {
            self.bao("Giao diện: đã về mặc định");
        } else {
            self.bao(format!("{}: đã về mặc định — bấm Lưu để giữ", t.ten()));
        }
    }

    /// Đổi kiểu cửa sổ (toàn cửa sổ ↔ thu nhỏ); app ghi nhớ ngay.
    fn doi_kieu_cua_so(&mut self) {
        self.cua_so_nho = !self.cua_so_nho;
        self.doi_giao_dien = true;
    }

    /// Thu / mở cột trái; app ghi nhớ ngay.
    fn doi_thu_ds(&mut self) {
        self.thu_ds = !self.thu_ds;
        self.doi_giao_dien = true;
    }

    /// Hộp "Lưu thay đổi trước khi quay lại?".
    fn hop_roi(&mut self, ctx: &egui::Context, kq: &mut KetQuaTrang) {
        if !self.hoi_roi {
            return;
        }
        let ds = self.ds_doi().iter().map(|t| t.ten()).collect::<Vec<_>>().join(", ");
        let co_loi = !self.loi().is_empty();
        let (mut khong, mut o_lai, mut luu) = (false, false, false);
        let ph = kh::hop(ctx, "ch_hoi_roi", khung_chu(440.0), "Lưu thay đổi trước khi quay lại?", |ui| {
            egui::Frame::new().inner_margin(egui::Margin { left: 18, right: 18, top: 12, bottom: 14 }).show(ui, |ui| {
                let mut job = egui::text::LayoutJob::default();
                job.append("Có thay đổi chưa lưu ở: ", 0.0, egui::TextFormat::simple(egui::FontId::proportional(co_chu(12.5)), CHU));
                job.append(&ds, 0.0, egui::TextFormat::simple(egui::FontId::new(co_chu(12.5), egui::FontFamily::Name(crate::giao_dien::chu_de::HO_FONT_DAM.into())), CHU));
                job.append(".", 0.0, egui::TextFormat::simple(egui::FontId::proportional(co_chu(12.5)), CHU));
                ui.label(job);
                if co_loi {
                    ui.label(RichText::new("Có ô đang báo đỏ — sửa trước khi lưu, hoặc Không lưu.").size(co_chu(11.5)).color(crate::giao_dien::chu_de::DO));
                }
            });
            kh::chan(ui, |ui| {
                khong = ui.add(kh::nut_chan("Không lưu")).clicked();
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    luu = ui.add_enabled(!co_loi, kh::nut_chan_mau("Lưu và quay lại", crate::giao_dien::chu_de::nhan(ctx).chinh)).clicked();
                    o_lai = ui.add(kh::nut_chan("Ở lại")).clicked();
                });
            });
        });
        if khong {
            self.hoi_roi = false;
            self.huy_thay_doi();
            *kq = KetQuaTrang::Dong;
        } else if luu {
            self.hoi_roi = false;
            self.luu(kq, true);
        } else if o_lai || ph.should_close() {
            self.hoi_roi = false;
        }
    }

    fn ve_toast(&mut self, ctx: &egui::Context) {
        let Some((chu, t)) = &self.toast else { return };
        if t.elapsed() > THOI_TOAST {
            self.toast = None;
            return;
        }
        let man = ctx.content_rect();
        egui::Area::new(egui::Id::unique("ch_toast")).order(egui::Order::Tooltip).pivot(egui::Align2::CENTER_BOTTOM).fixed_pos(egui::pos2(man.center().x, man.bottom() - 40.0)).interactable(false).show(ctx, |ui| {
            egui::Frame::new().fill(Color32::from_rgb(0x1F, 0x29, 0x37)).corner_radius(6).inner_margin(egui::Margin::symmetric(14, 7)).show(ui, |ui| {
                ui.label(RichText::new(chu.as_str()).size(co_chu(12.5)).color(Color32::WHITE));
            });
        });
        ctx.request_repaint_after(Duration::from_millis(200));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::rc::Rc;

    /// Cửa sổ thu nhỏ vẽ trước màn chức năng và lấy hết phím: màn vẽ sau (vd Tách — phím B gán nhãn) không thấy phím.
    #[test]
    fn cua_so_nho_lay_het_phim_truoc_man_phia_sau() {
        let thay_b = Rc::new(Cell::new(false));
        let t = thay_b.clone();
        let mut hop = HopCauHinh::moi(&CauHinh::default(), TabCauHinh::Dem);
        hop.cua_so_nho = true;
        let mut da_cai = false;
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1400.0, 900.0)).build_ui(move |ui| {
            if !std::mem::replace(&mut da_cai, true) {
                crate::giao_dien::chu_de::cai_giao_dien(ui.ctx());
            }
            let _ = hop.ve_cua_so(ui.ctx());
            if ui.ctx().input(|i| i.key_pressed(egui::Key::B)) {
                t.set(true);
            }
        });
        h.run();
        h.key_press(egui::Key::B);
        h.run();
        assert!(!thay_b.get());
    }
}
