//! Lọc hồ sơ ở cột trái tab Hồ sơ: khối "Lọc nâng cao" kiểu "Lọc chữ ký" của Ký số (bấm tiêu đề mở / thu gọn, link Reset
//! khi đang lọc) với hai nhóm ô tick **Khổ trang** và **Chiều trang**. Chỉ liệt kê khổ / chiều có trong thư mục đang mở,
//! mặc định tick hết (= không lọc), tick / bỏ tick áp ngay. Dùng lõi khớp điều kiện của `giao_dien::loc_nang_cao`; khối
//! vẽ riêng vì khối dùng chung của Xóa ghim có ô bật / tắt, dải trang và nút Áp dụng.
//!
//! Lọc theo **từng trang**: lưới tab Hồ sơ, tab Văn bản và hộp Xem lớn chỉ hiện trang khớp khổ ∧ chiều; cột hồ sơ chỉ
//! còn hồ sơ có ít nhất 1 trang khớp. Chiều tính sau xoay (góc xoay thêm), trang đã xoá không tính; tính lại mỗi khi
//! bảng trang đổi. Lọc **chỉ là hiển thị**: nhãn, thứ tự trang và kết quả Tách không đổi (nút Tách vẫn tách toàn bộ
//! thư mục). Khổ trang lấy từ `TrangMeta.rong / cao` (điểm PDF) của dữ liệu đã phân tích — không đọc / render thêm.

use eframe::egui::{self, Color32, Rect, Sense, Stroke};

use crate::chuc_nang::xoa_ghim::gui::thiet_ke as tk;
use crate::chuc_nang::xoa_ghim::gui::widget::{self, font, font_dam};
use crate::chung::pdf::dem::QuyTac;
use crate::giao_dien::loc_nang_cao::LocNangCao;

use super::bang_trang::{BangTrang, HienThiTrang, KhoiVanBan, Loc, Sap, TrangMeta};
use super::ManTach;

const KHO: [&str; 8] = ["A0", "A1", "A2", "A3", "A4", "A5", "A6", "A7"];

/// Khổ A0..A7, có trang ngang, có trang dọc có mặt trong thư mục đang mở.
type CoMat = ([bool; 8], bool, bool);

/// Điều kiện đang chọn của khối (mặc định tick hết) và trạng thái mở / thu gọn.
#[derive(Clone, Debug, Default)]
pub(crate) struct LocKhoChieu {
    pub dk: LocNangCao,
    pub mo: bool,
}

impl LocKhoChieu {
    /// Chọn lại hết (hết lọc), giữ trạng thái mở / thu gọn.
    pub fn dat_lai(&mut self) {
        self.dk = LocNangCao::default();
    }

    /// Khổ / chiều không còn trang nào thì coi như đã tick (bỏ khỏi điều kiện).
    fn chuan_hoa(&mut self, (co_kho, co_ngang, co_doc): CoMat) {
        for (k, c) in self.dk.kho.iter_mut().zip(co_kho) {
            *k |= !c;
        }
        self.dk.ngang |= !co_ngang;
        self.dk.doc |= !co_doc;
    }

    /// Điều kiện đang lọc thật: có ít nhất 1 khổ / chiều **có mặt** bị bỏ tick. `None` = hiện hết.
    fn hieu_luc(&self, (co_kho, co_ngang, co_doc): CoMat) -> Option<LocNangCao> {
        let d = &self.dk;
        let loc = co_kho.iter().zip(d.kho).any(|(&c, k)| c && !k) || (co_ngang && !d.ngang) || (co_doc && !d.doc);
        loc.then(|| d.clone())
    }
}

/// Dữ liệu quyết định kết quả lọc: đổi 1 trong các mục này thì tính lại.
#[derive(Clone, PartialEq)]
struct KhoaLoc {
    /// Bảng trang: `phien_ban` + địa chỉ / số phần tử của mảng trang (bảng mới thay bảng cũ thì khác).
    bang: (u64, usize, usize),
    nang_cao: LocNangCao,
    quy_tac: QuyTac,
}

/// Khổ (A0..A7) và chiều (ngang?) **hiện tại** của 1 trang chưa xoá: khổ theo cạnh dài (không đổi khi xoay),
/// chiều tính sau xoay (/Rotate gốc đã nằm trong kích thước, cộng góc xoay thêm `sua.goc`).
type KhoChieu = (usize, bool);

fn kho_chieu(t: &TrangMeta, qt: &QuyTac) -> KhoChieu {
    let (w, h) = (t.rong as f64, t.cao as f64);
    (qt.kho(w, h), (w > h) != (t.sua.goc % 180 == 90))
}

/// Khổ / chiều từng trang (`None` = đã xoá) và các giá trị có mặt, kèm khoá bảng trang + quy tắc đã tính ra chúng.
struct DuLieuTrang {
    khoa: ((u64, usize, usize), QuyTac),
    kc: Vec<Option<KhoChieu>>,
    co_mat: CoMat,
}

fn tinh_du_lieu(b: &BangTrang, qt: &QuyTac) -> DuLieuTrang {
    let kc: Vec<Option<KhoChieu>> = b.trang.iter().map(|t| (!t.da_xoa()).then(|| kho_chieu(t, qt))).collect();
    let mut co_mat: CoMat = ([false; 8], false, false);
    for &(kho, ngang) in kc.iter().flatten() {
        co_mat.0[kho] = true;
        if ngang {
            co_mat.1 = true;
        } else {
            co_mat.2 = true;
        }
    }
    DuLieuTrang { khoa: (khoa_bang(b), *qt), kc, co_mat }
}

/// Bộ nhớ đệm lọc: khổ / chiều từng trang (tính lại khi bảng trang đổi — xoay, xoá, khôi phục) và kết quả khớp.
#[derive(Default)]
pub(super) struct BoLocHoSo {
    du_lieu: Option<DuLieuTrang>,
    khoa: Option<KhoaLoc>,
    /// `None` = không lọc; `Some(v)`: `v[k]` = trang k hiện (trang đã xoá luôn `true`: không bị lọc ở đây).
    khop: Option<Vec<bool>>,
    /// Số trang khớp của từng hồ sơ (chỉ khi đang lọc).
    so_khop: Vec<u32>,
    /// Tăng mỗi lần kết quả lọc đổi (khoá thứ tự lưới).
    pub phien: u64,
}

fn khoa_bang(b: &BangTrang) -> (u64, usize, usize) {
    (b.phien_ban, b.trang.as_ptr() as usize, b.trang.len())
}

impl BoLocHoSo {
    /// Hồ sơ `h` còn hiện trong cột (có ít nhất 1 trang khớp); không lọc = hiện hết.
    fn hien(&self, h: u32) -> bool {
        self.khop.is_none() || self.so_khop.get(h as usize).is_none_or(|&n| n > 0)
    }

    /// Trang `k` có hiện không (không lọc = hiện hết).
    pub(super) fn trang_hien(&self, k: u32) -> bool {
        self.khop.as_ref().is_none_or(|v| v.get(k as usize).copied().unwrap_or(true))
    }

    /// Số trang khớp của hồ sơ `h` (`None` = không lọc).
    pub(super) fn so_khop(&self, h: u32) -> Option<u32> {
        self.khop.as_ref().and_then(|_| self.so_khop.get(h as usize).copied())
    }

    /// Làm mới khổ / chiều từng trang khi bảng trang hoặc quy tắc xếp khổ đổi; trả về khổ / chiều có mặt.
    fn lam_moi(&mut self, b: &BangTrang, qt: &QuyTac) -> CoMat {
        let khoa = (khoa_bang(b), *qt);
        if self.du_lieu.as_ref().is_none_or(|d| d.khoa != khoa) {
            self.du_lieu = Some(tinh_du_lieu(b, qt));
        }
        self.du_lieu.as_ref().expect("vừa đặt").co_mat
    }
}

/// Thứ tự hiện của lưới với bộ lọc `l`, đã bỏ trang không khớp Lọc nâng cao.
pub(super) fn thu_tu_hien_da_loc(b: &BangTrang, bo: &BoLocHoSo, ho_so_loc: Option<u32>, l: Loc, sap: Sap, an: HienThiTrang) -> (Vec<u32>, Vec<KhoiVanBan>) {
    b.thu_tu_hien_loc(l, ho_so_loc, sap, an, &|k| bo.trang_hien(k))
}

impl ManTach {
    /// Đang lọc (Lọc nâng cao có khổ / chiều bị bỏ tick).
    pub(super) fn dang_loc_ho_so(&self) -> bool {
        self.bo_loc_hs.khop.is_some()
    }

    /// Hồ sơ `h` có hiện không: còn ít nhất 1 trang khớp (không lọc = hiện hết).
    pub(super) fn ho_so_hien(&self, h: u32) -> bool {
        self.bo_loc_hs.hien(h)
    }

    /// Trang `k` có hiện không (không lọc = hiện hết).
    pub(super) fn trang_loc_hien(&self, k: u32) -> bool {
        self.bo_loc_hs.trang_hien(k)
    }

    /// Số trang khớp của hồ sơ `h` khi đang lọc.
    pub(super) fn so_trang_khop(&self, h: u32) -> Option<u32> {
        self.bo_loc_hs.so_khop(h)
    }

    /// Tính lại trang khớp khi điều kiện, quy tắc xếp khổ hoặc bảng trang đổi (rẻ khi không đổi). Khổ / chiều không
    /// còn trang nào (xoá, xoay) thì bỏ khỏi điều kiện: ô tick biến mất cũng không còn lọc ngầm.
    pub(super) fn cap_nhat_loc_hs(&mut self) {
        let phien = self.bo_loc_hs.phien;
        self.tinh_loc_hs();
        if self.bo_loc_hs.phien != phien {
            // Trang vừa bị lọc ra không còn nằm trong vùng chọn của tab Văn bản (thao tác chỉ áp trang đang hiện)
            let hien = self.trang_vb_hien();
            self.chon_vb.giu_trong(&hien);
        }
    }

    fn tinh_loc_hs(&mut self) {
        let loc = &mut self.bo_loc_hs;
        let Some(b) = &self.bang else {
            loc.khop = None;
            loc.khoa = None;
            return;
        };
        let cm = loc.lam_moi(b, &self.quy_tac);
        self.loc_hs.chuan_hoa(cm);
        let Some(nang_cao) = self.loc_hs.hieu_luc(cm) else {
            if loc.khop.take().is_some() {
                loc.phien += 1;
            }
            loc.khoa = None;
            return;
        };
        let khoa = KhoaLoc { bang: khoa_bang(b), nang_cao, quy_tac: self.quy_tac };
        if loc.khoa.as_ref() == Some(&khoa) {
            return;
        }
        let nc = &khoa.nang_cao;
        let kc = &loc.du_lieu.as_ref().expect("vừa làm mới").kc;
        let khop: Vec<bool> = kc.iter().map(|t| t.is_none_or(|(kho, ngang)| nc.kho[kho] && if ngang { nc.ngang } else { nc.doc })).collect();
        let mut so_khop = vec![0u32; b.ho_so.len()];
        for (t, (k, _)) in b.trang.iter().zip(kc.iter().enumerate()) {
            if kc[k].is_some() && khop[k] {
                so_khop[t.ho_so as usize] += 1;
            }
        }
        loc.khoa = Some(khoa);
        loc.khop = Some(khop);
        loc.so_khop = so_khop;
        loc.phien += 1;
    }

    /// Bỏ trang không khớp Lọc nâng cao khỏi danh sách.
    pub(super) fn loc_trang_theo_ho_so(&self, ds: &mut Vec<u32>) {
        ds.retain(|&k| self.bo_loc_hs.trang_hien(k));
    }

    /// Khối Lọc nâng cao ở đáy cột trái. Chưa Phân tích (chưa có khổ trang) thì không có khối.
    pub(super) fn khoi_loc_ho_so(&mut self, ui: &mut egui::Ui) {
        let Some(b) = &self.bang else { return };
        let phien = self.bo_loc_hs.phien;
        let cm = self.bo_loc_hs.lam_moi(b, &self.quy_tac);
        let dang_loc = self.loc_hs.hieu_luc(cm).is_some();
        let khung = egui::Frame::new().fill(Color32::WHITE);
        egui::Panel::bottom("tach_loc_ho_so").resizable(false).show_separator_line(false).frame(khung).show(ui, |ui| {
            ui.scope(|ui| {
                widget::ap_kieu(ui);
                ve_khoi(ui, &mut self.loc_hs, cm, dang_loc);
            });
        });
        // Tick / Reset xảy ra sau khi lưới đã tính thứ tự của khung này → tính lại và vẽ lại ngay để lưới theo kịp
        self.cap_nhat_loc_hs();
        if self.bo_loc_hs.phien != phien {
            ui.ctx().request_repaint();
        }
    }
}

/// Hàng tiêu đề (mũi ▸ / ▾, "Lọc nâng cao", link Reset khi đang lọc) rồi, khi mở, hai nhóm ô tick.
fn ve_khoi(ui: &mut egui::Ui, loc: &mut LocKhoChieu, (co_kho, co_ngang, co_doc): CoMat, dang_loc: bool) {
    let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), tk::kh(30.0)), Sense::hover());
    ui.painter().hline(r.x_range(), r.top() + 0.5, Stroke::new(1.0, tk::VIEN_KHUNG));
    let y = r.center().y;
    // Reset cùng dòng tiêu đề, chỉ hiện khi đang lọc: tick lại hết
    let mut mep_phai = r.right() - 4.0;
    if dang_loc {
        let g = ui.painter().layout_no_wrap("↺ Reset".to_owned(), font(tk::CHU_CO), widget::xanh());
        let o = egui::Align2::RIGHT_CENTER.anchor_size(egui::pos2(r.right() - 12.0, y), g.size());
        let ph = ui.interact(o.expand(4.0), ui.scope_id().with("nc_reset"), Sense::click());
        ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Reset"));
        ui.painter().galley(o.min, g, widget::xanh());
        mep_phai = o.left() - 8.0;
        if ph.on_hover_text("Chọn lại mọi khổ và chiều trang — hết lọc").on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            loc.dat_lai();
        }
    }
    // Tiêu đề: bấm để mở ra / thu lại
    let o_td = Rect::from_min_max(egui::pos2(r.left() + 4.0, r.top() + 2.0), egui::pos2(mep_phai, r.bottom() - 2.0));
    let ph_td = ui.interact(o_td, ui.scope_id().with("nc_tieu_de"), Sense::click());
    let mo = loc.mo;
    ph_td.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, mo, "Lọc nâng cao"));
    if ph_td.hovered() {
        ui.painter().rect_filled(o_td, 4.0, tk::NEN_HANG_SAP);
    }
    let c = egui::pos2(r.left() + 16.0, y);
    let tam = if mo { [egui::vec2(-4.0, -2.5), egui::vec2(4.0, -2.5), egui::vec2(0.0, 3.0)] } else { [egui::vec2(-2.5, -4.0), egui::vec2(-2.5, 4.0), egui::vec2(3.0, 0.0)] };
    ui.painter().add(egui::Shape::convex_polygon(tam.iter().map(|v| c + *v).collect(), tk::CHU_PHU, Stroke::NONE));
    let mut job = egui::text::LayoutJob::default();
    job.append("Lọc nâng cao", 0.0, egui::TextFormat::simple(font_dam(tk::CHU_CO), tk::CHU));
    if dang_loc && !mo {
        job.append(" · đang lọc", 0.0, egui::TextFormat::simple(font(tk::CHU_CO), tk::XANH_DAM_CHU));
    }
    let g = ui.painter().layout_job(job);
    ui.painter().galley(egui::pos2(r.left() + 28.0, y - g.size().y / 2.0), g, tk::CHU);
    if ph_td.on_hover_text(if mo { "Thu gọn" } else { "Mở rộng" }).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
        loc.mo = !mo;
    }
    if !mo {
        return;
    }
    egui::Frame::new().inner_margin(egui::Margin { left: 12, right: 12, top: 2, bottom: 10 }).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 6.0;
        let phu = |ui: &mut egui::Ui, t: &str| ui.label(egui::RichText::new(t).font(font(tk::CHU_CO)).color(tk::CHU_PHU));
        phu(ui, "Khổ trang");
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(12.0, 4.0);
            for (i, ten) in KHO.iter().enumerate().filter(|&(i, _)| co_kho[i]) {
                tick(ui, &mut loc.dk.kho[i], ten);
            }
        });
        phu(ui, "Chiều trang");
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(12.0, 4.0);
            if co_doc {
                tick(ui, &mut loc.dk.doc, "Dọc");
            }
            if co_ngang {
                tick(ui, &mut loc.dk.ngang, "Ngang");
            }
        });
    });
}

fn tick(ui: &mut egui::Ui, gia_tri: &mut bool, ten: &str) {
    widget::tick(ui, gia_tri, egui::RichText::new(ten).font(font(tk::CHU_CO)));
}
