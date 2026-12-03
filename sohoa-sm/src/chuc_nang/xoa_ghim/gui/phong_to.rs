//! Hộp phóng to 1 trang của Xóa ghim, dựng theo hộp phóng to của Tách: khung ~90 % cửa sổ nền xám nhạt, hàng đầu
//! ‹ tên.trang › · trạng thái (i/n) · nhóm nhãn B C · Hoàn tác / Làm lại · Xoay · ✕ Đóng · − % +, thanh hỏi duyệt bên dưới,
//! cột ảnh nhỏ 104 px bên trái (trang đang xem tô nền, bấm để nhảy tới trang đó) và vùng ảnh lớn có cuộn.
//!
//! - Tất cả (Gốc | Đích): danh sách = mọi trang của file đang xem; mở từ Gốc → trang gốc xoay theo trang, mở từ Đích →
//!   ảnh Đích đúng như khung Đích đang vẽ (đã xoá vùng, xoay, nghiêng, cắt). B / C chọn nhãn rồi Enter áp; R / Shift+R
//!   xoay riêng trang đang xem (cùng thao tác và bước hoàn tác với R của màn chính).
//! - Trắng / Nghi trắng / Nghi xoay: danh sách = các trang của lưới, phím và thanh hỏi như lưới; duyệt xong tự sang
//!   trang kế.
//! - Thông báo nổi "tên.trang được gán nhãn: …" góc dưới phải, mờ dần.

use std::time::Instant;

use eframe::egui::{self, Align, Color32, Margin, Rect, RichText, Sense, Stroke, StrokeKind, TextureHandle};

use super::loc_trang::BoLoc;
use super::luoi_trang::{khoa, tach_khoa, ve_net_dut, CAM_NGHI, VANG};
use super::viec_luoi::ViecLuoi;
use super::ManXoaGhim;
use crate::chuc_nang::xoa_ghim::core::bang_nhan::{KhoaTrang, TrangXg};
use crate::chuc_nang::xoa_ghim::core::kho::NhanDuyet;
use crate::giao_dien::anh_nho::{self, bac_cho, KhoaAnh, YeuCau};
use crate::giao_dien::bieu_tuong::{self, BieuTuong};
use crate::giao_dien::chu_de::{CHU, CHU_PHU, VIEN_NHAT, XANH_COBALT};
use crate::giao_dien::luoi_chon::XANH_NUT;
use crate::giao_dien::widget::chu_dong;

/// Các nấc phóng to (%), 100 % = cả trang vừa chiều cao vùng ảnh.
const TY_LE: [u16; 9] = [50, 75, 100, 125, 150, 175, 200, 225, 250];
const NAC_100: usize = 2;
/// Cột ảnh nhỏ bên trái hộp.
const RONG_COT: f32 = 104.0;
/// Thông báo nổi: hiện nhanh (mờ → rõ trong `BAO_NOI_VAO`), giữ rõ tới `BAO_NOI_GIU`, rồi mờ chậm trong `BAO_NOI_MO` giây.
const BAO_NOI_VAO: f32 = 0.2;
const BAO_NOI_GIU: f32 = 2.0;
const BAO_NOI_MO: f32 = 1.4;
/// Nền nhóm nút cùng loại (xanh xám nhạt) và nền khi rê chuột, như thanh công cụ lưới của Tách.
const NEN_NHOM_NUT: Color32 = Color32::from_rgb(0xED, 0xF1, 0xF6);
const NEN_NHOM_HOVER: Color32 = Color32::from_rgb(0xD9, 0xE4, 0xF1);

/// Trang đang xem ở hộp phóng to.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct PhongToXg {
    /// Khoá trang (`luoi_trang::khoa`): file trong `ds` × 100 000 + trang.
    pub k: u32,
    /// Vị trí cuối cùng trong danh sách (để đứng yên gần chỗ cũ khi trang rời bộ lọc).
    pub i: usize,
    /// Chỉ số nấc phóng to trong `TY_LE`.
    pub nac: usize,
    /// Mở từ khung Đích (Tất cả): ảnh lớn là trang Đích.
    pub dich: bool,
    /// Trang mà cột ảnh nhỏ vừa cuộn tới (cuộn lại khi trang đang xem đổi).
    k_da_cuon: Option<u32>,
    /// Nhãn chọn cho trang đang xem ở Tất cả / Trắng (áp khi Xong / Enter); `None` = giữ nhãn hiện có.
    pub chon_nhan: Option<(u32, NhanDuyet)>,
}

/// Nội dung 1 nút trong nhóm: chữ đậm hoặc icon nét mảnh.
enum NoiDungNut {
    Chu(&'static str),
    Icon(BieuTuong),
}

/// Nhóm nút cùng loại: nền xanh xám nhạt bo 4, nút không viền sát nhau.
fn nhom_nut(ui: &mut egui::Ui, f: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new().fill(NEN_NHOM_NUT).corner_radius(4).inner_margin(Margin::symmetric(2, 1)).show(ui, |ui| {
        ui.spacing_mut().item_spacing.x = 1.0;
        ui.horizontal(f);
    });
}

/// Vạch ngăn mảnh giữa các nút trong nhóm.
fn ngan_nho(ui: &mut egui::Ui) {
    let (r, _) = ui.allocate_exact_size(egui::vec2(5.0, 14.0), Sense::hover());
    ui.painter().vline(r.center().x, r.y_range(), Stroke::new(1.0, Color32::from_rgb(0xC9, 0xD2, 0xDD)));
}

/// Nút 26 × 20 (nhân khung) trong nhóm; `dang` = nhãn hiện có của trang (nền xanh đậm chữ trắng). Vô hiệu thì mờ, tooltip hiện cả khi
/// vô hiệu.
fn nut_nhom(ui: &mut egui::Ui, nd: NoiDungNut, dang: bool, bat: bool, goi_y: &str) -> egui::Response {
    let (r, ph) = ui.allocate_exact_size(egui::vec2(crate::giao_dien::chu_de::khung(26.0), crate::giao_dien::chu_de::khung(20.0)), if bat { Sense::click() } else { Sense::hover() });
    let ten = match &nd {
        NoiDungNut::Chu(c) => c.to_string(),
        NoiDungNut::Icon(_) => goi_y.split([' ', '(']).next().unwrap_or_default().to_string(),
    };
    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, bat, &ten));
    let mo = if bat { 1.0 } else { 0.4 };
    let p = ui.painter();
    if bat && dang {
        p.rect_filled(r, 3.0, XANH_NUT);
    } else if bat && ph.hovered() {
        p.rect_filled(r, 3.0, NEN_NHOM_HOVER);
    }
    match nd {
        NoiDungNut::Chu(c) => {
            let mau = if bat && dang { Color32::WHITE } else { CHU };
            p.text(r.center(), egui::Align2::CENTER_CENTER, c, egui::FontId::proportional(crate::giao_dien::chu_de::co(12.0)), mau.gamma_multiply(mo));
        }
        NoiDungNut::Icon(bt) => bieu_tuong::ve(p, Rect::from_center_size(r.center(), egui::vec2(16.0, 16.0)), bt, Color32::from_gray(0x2B).gamma_multiply(mo)),
    }
    if bat && ph.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    ph.on_hover_text(goi_y)
}

/// Viền theo trạng thái trang như ô lưới: Trắng viền đứt xanh, Nghi trắng viền đứt vàng, Nghi xoay viền đứt cam, còn lại
/// viền liền nhạt. `lon` = ảnh lớn (nét dày hơn, Trắng có phủ xanh nhạt).
fn ve_vien(p: &egui::Painter, r: Rect, t: &TrangXg, lon: bool) {
    let (day, dai, ra) = if lon { (2.5, 8.0, 1.5) } else { (1.2, 4.0, 1.0) };
    if t.nhan() == NhanDuyet::Trang {
        if lon {
            p.rect_filled(r, 0.0, Color32::from_rgba_unmultiplied(0xEA, 0xF3, 0xFC, 110));
        }
        ve_net_dut(p, r.expand(ra), Stroke::new(day, XANH_COBALT), dai);
    } else if t.nghi_trang() {
        ve_net_dut(p, r.expand(ra), Stroke::new(day, VANG), dai);
    } else if t.nghi_xoay().is_some() {
        ve_net_dut(p, r.expand(ra), Stroke::new(day, CAM_NGHI), dai);
    } else {
        p.rect_stroke(r, 0.0, Stroke::new(1.0, VIEN_NHAT), StrokeKind::Outside);
    }
}

/// Tên trạng thái của trang theo bảng nhãn (cho tiêu đề hộp).
fn ten_trang_thai(t: &TrangXg) -> &'static str {
    if t.nhan() == NhanDuyet::Trang {
        "Trang trắng"
    } else if t.nghi_trang() {
        "Nghi trắng"
    } else if t.nghi_xoay().is_some() {
        "Nghi xoay"
    } else {
        "Nội dung"
    }
}

fn ten_loc(loc: BoLoc) -> &'static str {
    match loc {
        BoLoc::TatCa => "Tất cả",
        BoLoc::Trang => "Trắng",
        BoLoc::NghiTrang => "Nghi trắng",
        BoLoc::NghiXoay => "Nghi xoay",
    }
}

impl ManXoaGhim {
    /// Mở hộp phóng to ở trang khoá `k` (ảnh gốc).
    pub(super) fn mo_phong_to(&mut self, k: u32) {
        self.mo_phong_to_tu(k, false);
    }

    fn mo_phong_to_tu(&mut self, k: u32, dich: bool) {
        let ds = self.ds_phong_to();
        let Some(i) = ds.iter().position(|&x| x == k) else { return };
        self.phong_to = Some(PhongToXg { k, i, nac: NAC_100, dich, k_da_cuon: None, chon_nhan: None });
    }

    /// Mở hộp phóng to ở trang `trang` của file đang xem, ảnh gốc (Space / ⤢ / bấm đúp ở Gốc và cột ảnh nhỏ).
    pub(super) fn mo_phong_to_trang(&mut self, trang: u32) {
        self.trang = trang;
        self.mo_phong_to_tu(khoa(self.chon, trang), false);
    }

    /// Mở hộp phóng to ở trang `trang` của file đang xem, ảnh Đích (bấm đúp ở khung Đích).
    pub(super) fn mo_phong_to_dich(&mut self, trang: u32) {
        self.trang = trang;
        self.mo_phong_to_tu(khoa(self.chon, trang), true);
    }

    /// Danh sách điều hướng: lưới (Trắng / Nghi) → các trang của lưới; Tất cả → mọi trang của file đang xem.
    pub(super) fn ds_phong_to(&self) -> Vec<u32> {
        if self.loc_nhan.dang_luoi() {
            self.loc_nhan.thu_tu().to_vec()
        } else {
            (0..self.so_trang_xem()).map(|t| khoa(self.chon, t)).collect()
        }
    }

    /// Nhảy tới vị trí `i` trong danh sách; lưới: chọn luôn ô đó, Tất cả: màn chính cuộn tới trang.
    fn phong_to_den(&mut self, ds: &[u32], i: usize) {
        let Some(p) = &mut self.phong_to else { return };
        let i = i.min(ds.len().saturating_sub(1));
        let Some(&k) = ds.get(i) else { return };
        (p.i, p.k) = (i, k);
        if self.loc_nhan.dang_luoi() {
            self.chon_o_nghi(k);
        } else {
            self.sang_trang(tach_khoa(k).1);
        }
    }

    /// Sang trang trước / sau trong danh sách.
    pub(super) fn phong_to_di(&mut self, ds: &[u32], toi: bool) {
        let Some(p) = &self.phong_to else { return };
        let i = if toi { p.i + 1 } else { p.i.saturating_sub(1) };
        self.phong_to_den(ds, i);
    }

    /// Nhãn đang chọn cho trang `k` ở hộp (Tất cả / Trắng): nhãn vừa bấm B / C, chưa thì nhãn hiện có của trang.
    pub(super) fn nhan_hop_dang_chon(&self, k: u32) -> NhanDuyet {
        match self.phong_to.as_ref().and_then(|p| p.chon_nhan) {
            Some((kc, n)) if kc == k => n,
            _ => {
                let (vao, trang) = tach_khoa(k);
                if self.loc_nhan.trang_bo(vao, trang) { NhanDuyet::Trang } else { NhanDuyet::NoiDung }
            }
        }
    }

    /// Báo vừa gán nhãn: ở hộp phóng to là thông báo nổi "tên được gán nhãn: …", ngoài hộp là báo thường của màn.
    pub(super) fn bao_da_gan(&mut self, chu: &str, n: NhanDuyet) {
        if self.phong_to.is_some() {
            let ten = if n == NhanDuyet::Trang { "Trắng" } else { "Nội dung" };
            self.bao_noi = Some((format!("{chu} được gán nhãn: {ten}"), Instant::now()));
        } else {
            self.bao(format!("{chu}: {}", if n == NhanDuyet::Trang { "Trắng — bỏ khi xuất" } else { "Nội dung — giữ" }));
        }
    }

    /// Xoay riêng trang đang xem ở hộp (Tất cả): cùng thao tác và bước hoàn tác với R của màn chính, nhưng chỉ cho 1 trang.
    pub(super) fn xoay_trang_hop(&mut self, delta: i16) {
        let Some(k) = self.phong_to.as_ref().map(|p| p.k) else { return };
        let (vao, trang) = tach_khoa(k);
        if vao != self.chon || !self.dang_mo() || self.chan_hinh_hoc_da_ghi_de() {
            return;
        }
        let muc = super::sua_vung::Muc::Rieng(vec![trang]);
        if self.co_the_ap(&muc) {
            self.bo.xoay(&muc, trang, delta);
        }
    }

    /// Thông báo nổi: 1 dòng nền vàng nhạt góc dưới phải, nổi trên cả hộp phóng to; hiện nhanh, giữ một lúc rồi mờ chậm.
    pub(super) fn ve_bao_noi(&mut self, ctx: &egui::Context) {
        let Some((chu, luc)) = &self.bao_noi else { return };
        let da = luc.elapsed().as_secs_f32();
        if da >= BAO_NOI_GIU + BAO_NOI_MO {
            self.bao_noi = None;
            return;
        }
        let vao = (da / BAO_NOI_VAO).min(1.0);
        let ra = ((da - BAO_NOI_GIU).max(0.0) / BAO_NOI_MO).min(1.0);
        let do_ro = (1.0 - (1.0 - vao).powi(2)) * (1.0 - ra * ra * (3.0 - 2.0 * ra));
        let goc = ctx.content_rect().right_bottom() - egui::vec2(16.0, 52.0);
        egui::Area::new(egui::Id::unique("xg_bao_noi_phong_to")).order(egui::Order::Tooltip).interactable(false).pivot(egui::Align2::RIGHT_BOTTOM).fixed_pos(goc).show(ctx, |ui| {
            egui::Frame::new()
                .fill(Color32::from_rgb(0xFF, 0xF4, 0xCC).gamma_multiply(do_ro))
                .stroke(Stroke::new(1.0, Color32::from_rgb(0xE6, 0xC8, 0x5C).gamma_multiply(do_ro)))
                .corner_radius(3.0)
                .inner_margin(Margin::symmetric(12, 5))
                .show(ui, |ui| {
                    ui.add(egui::Label::new(RichText::new(chu.as_str()).color(Color32::from_rgb(0x5A, 0x46, 0x00).gamma_multiply(do_ro)).size(crate::giao_dien::chu_de::co(12.5))).extend());
                });
        });
        ctx.request_repaint_after(std::time::Duration::from_millis(50));
    }

    /// Phím + vẽ hộp phóng to (gọi mỗi khung hình).
    pub(super) fn hop_phong_to(&mut self, ctx: &egui::Context) {
        let Some(pt) = self.phong_to.clone() else { return };
        let ds = self.ds_phong_to();
        if ds.is_empty() || self.thu_muc.is_none() {
            self.phong_to = None;
            return;
        }
        // Đứng đúng trang; trang đã rời danh sách (vừa duyệt xong) thì đứng ở vị trí cũ
        let i = ds.iter().position(|&x| x == pt.k).unwrap_or(pt.i.min(ds.len() - 1));
        self.phong_to = Some(PhongToXg { k: ds[i], i, ..pt });
        self.bao_dam_anh(ctx);
        let luoi = self.loc_nhan.dang_luoi();
        let loc = self.loc_nhan.loc;
        // Phím: ← → + − (+ R / Shift+R ở Tất cả); phím duyệt: lưới như ngoài lưới, Tất cả chọn nhãn rồi Enter
        let (trai, phai, dau, cuoi, to, nho, xoay) = ctx.input(|inp| {
            use egui::Key;
            let m = inp.modifiers;
            let tron = !m.alt && !m.command;
            (
                tron && (inp.key_pressed(Key::ArrowLeft) || inp.key_pressed(Key::ArrowUp) || inp.key_pressed(Key::PageUp)),
                tron && (inp.key_pressed(Key::ArrowRight) || inp.key_pressed(Key::ArrowDown) || inp.key_pressed(Key::PageDown)),
                tron && inp.key_pressed(Key::Home),
                tron && inp.key_pressed(Key::End),
                (inp.key_pressed(Key::Plus) || inp.key_pressed(Key::Equals)) && !m.command,
                inp.key_pressed(Key::Minus) && !m.command,
                (inp.key_pressed(Key::R) && !m.command && !m.alt).then_some(if m.shift { 180 } else { 90 }),
            )
        });
        let mut viec: Vec<ViecLuoi> = if luoi { self.phim_duyet(ctx, true) } else { self.phim_hop_tat_ca(ctx) };
        if let (Some(d), false) = (xoay, luoi) {
            viec.push(ViecLuoi::XoayHop(d));
        }
        if trai && i > 0 {
            self.phong_to_di(&ds, false);
        }
        if phai && i + 1 < ds.len() {
            self.phong_to_di(&ds, true);
        }
        if dau && i > 0 {
            self.phong_to_den(&ds, 0);
        }
        if cuoi && i + 1 < ds.len() {
            self.phong_to_den(&ds, ds.len() - 1);
        }
        let doi_nac = i32::from(to) - i32::from(nho);
        if let (Some(p), true) = (&mut self.phong_to, doi_nac != 0) {
            p.nac = if doi_nac > 0 { (p.nac + 1).min(TY_LE.len() - 1) } else { p.nac.saturating_sub(1) };
        }
        let Some(pt) = self.phong_to.clone() else { return };
        let (vao, trang) = tach_khoa(pt.k);
        let kt = KhoaTrang { vao: vao as u32, trang };
        let t = self.loc_nhan.bang.trang(kt);
        let ten = self.ten_trang_nghi(vao, trang);
        let nhan_t = t.nhan();
        // Ảnh lớn: mở từ Đích → ảnh Đích đang vẽ ở khung Đích (đã áp mọi thao tác); chưa có thì ảnh gốc làm tạm
        let dich = (pt.dich && !luoi && vao == self.chon).then(|| self.anh.get(&trang).map(|a| a.dich.clone())).flatten();
        let goc_xoay = if dich.is_some() { 0 } else { self.xoay_hien(vao, trang) };
        let ppp = ctx.pixels_per_point();
        let man = ctx.content_rect();
        let (rong_hop, cao_hop) = ((man.width() * 0.9).max(400.0), (man.height() * 0.9).max(300.0));
        let mut anh = self.loc_nghi.lay_anh();
        let mut yeu: Vec<YeuCau> = Vec::new();
        // 100 % = cả trang vừa chiều cao vùng ảnh (cao vùng ảnh = cao hộp − hàng đầu − thanh hỏi, tính khi vẽ); bậc ảnh theo
        // cỡ ước lượng ở 100 % cho nấc đang chọn
        let k_ty = TY_LE[pt.nac] as f32 / 100.0;
        let bac = bac_cho(cao_hop * 0.8 * k_ty * ppp).clamp(2, 4);
        let tex_goc: Option<TextureHandle> = match (&dich, anh.as_mut()) {
            (None, Some(a)) => {
                let khoa_anh = KhoaAnh { trang: pt.k, bac };
                if !a.co(&khoa_anh) {
                    yeu.push(YeuCau { khoa: khoa_anh, file: vao, so: trang as usize + 1 });
                }
                a.lay(pt.k, bac)
            }
            _ => None,
        };
        let tex_chinh = dich.clone().or(tex_goc.clone());
        // Hoàn tác / Làm lại của nhóm lọc đang xem: (bật, gợi ý)
        let nhom = loc.nhom();
        let buoc = |lam_lai: bool| -> (bool, String) {
            let phim = if lam_lai { "Ctrl+Y" } else { "Ctrl+Z" };
            let viec_ten = if lam_lai { "Làm lại" } else { "Hoàn tác" };
            if loc == BoLoc::TatCa {
                return if lam_lai { (false, format!("Không có thao tác để làm lại ở Tất cả ({phim})")) } else { (self.bo.co_hoan_tac(), format!("Hoàn tác thao tác gần nhất ({phim})")) };
            }
            match self.loc_nhan.bang.buoc_ke(nhom, lam_lai) {
                Some(m) => (true, format!("{viec_ten} trong nhóm {}: {m} ({phim})", ten_loc(loc))),
                None => (false, format!("Không còn thao tác để {} ({phim})", if lam_lai { "làm lại" } else { "hoàn tác" })),
            }
        };
        let hoan_tac = buoc(false);
        let lam_lai = buoc(true);
        let nhan_chon = self.nhan_hop_dang_chon(pt.k);
        let (viec_b, viec_c) = match loc {
            BoLoc::NghiXoay if luoi => (ViecLuoi::Gan(NhanDuyet::Trang), ViecLuoi::VeNhuCu),
            BoLoc::NghiTrang if luoi => (ViecLuoi::ChonNhan(NhanDuyet::Trang), ViecLuoi::ChonNhan(NhanDuyet::NoiDung)),
            _ => (ViecLuoi::ChonNhanHop(NhanDuyet::Trang), ViecLuoi::ChonNhanHop(NhanDuyet::NoiDung)),
        };
        let tieu_de = ten_trang_thai(&t);
        let goc_view = (!luoi).then_some(if pt.dich { "Đích" } else { "Gốc" });
        let xoay_viec = |d: i16| if luoi { ViecLuoi::XoayTay(d) } else { ViecLuoi::XoayHop(d) };
        let (mut dong, mut truoc, mut sau, mut bam_cot, mut buoc_nac) = (false, false, false, None::<usize>, 0i32);
        let khung = egui::Frame::popup(&ctx.global_style()).inner_margin(Margin::same(8)).fill(Color32::from_gray(245));
        let ph = egui::Modal::new(egui::Id::unique("xg_phong_to")).frame(khung).show(ctx, |ui| {
            ui.set_width(rong_hop);
            ui.horizontal(|ui| {
                if bieu_tuong::nut(ui, BieuTuong::TraiChevron, "Trang trước (←)", pt.i > 0).clicked() {
                    truoc = true;
                }
                let hang = ui.max_rect();
                ui.label(RichText::new(&ten));
                if bieu_tuong::nut(ui, BieuTuong::PhaiChevron, "Trang sau (→)", pt.i + 1 < ds.len()).clicked() {
                    sau = true;
                }
                // Giữa hàng: trạng thái trang (đậm) + vị trí, vd "Nội dung (12/215)"; Tất cả thêm khung đang xem
                let mut job = egui::text::LayoutJob::default();
                if let Some(v) = goc_view {
                    job.append(&format!("{v} · "), 0.0, chu_dong(CHU_PHU, false));
                }
                job.append(tieu_de, 0.0, chu_dong(CHU, true));
                job.append(&format!(" ({}/{})", pt.i + 1, ds.len()), 0.0, chu_dong(CHU_PHU, false));
                let g = ui.painter().layout_job(job);
                ui.painter().galley(egui::pos2(hang.center().x - g.size().x / 2.0, ui.min_rect().center().y - g.size().y / 2.0), g, CHU);
                ui.add_space(10.0);
                nhom_nut(ui, |ui| {
                    if nut_nhom(ui, NoiDungNut::Chu("B"), nhan_t == NhanDuyet::Trang, true, "Trắng — bỏ khi xuất (B)").clicked() {
                        viec.push(viec_b);
                    }
                    ngan_nho(ui);
                    if nut_nhom(ui, NoiDungNut::Chu("C"), nhan_t == NhanDuyet::NoiDung, true, "Nội dung — giữ (C)").clicked() {
                        viec.push(viec_c);
                    }
                });
                ui.add_space(8.0);
                nhom_nut(ui, |ui| {
                    if nut_nhom(ui, NoiDungNut::Icon(BieuTuong::HoanTac), false, hoan_tac.0, &hoan_tac.1).clicked() {
                        viec.push(ViecLuoi::HoanTac);
                    }
                    ngan_nho(ui);
                    if nut_nhom(ui, NoiDungNut::Icon(BieuTuong::LamLai), false, lam_lai.0, &lam_lai.1).clicked() {
                        viec.push(ViecLuoi::LamLai);
                    }
                });
                ui.add_space(8.0);
                nhom_nut(ui, |ui| {
                    if nut_nhom(ui, NoiDungNut::Icon(BieuTuong::XoayPhai), false, true, "Xoay phải 90° (R)").clicked() {
                        viec.push(xoay_viec(90));
                    }
                    ngan_nho(ui);
                    if nut_nhom(ui, NoiDungNut::Icon(BieuTuong::Xoay180), false, true, "Xoay 180° (Shift+R)").clicked() {
                        viec.push(xoay_viec(180));
                    }
                });
                ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                    let nut_dong = bieu_tuong::nut(ui, BieuTuong::Dong, "Đóng (Esc)", true);
                    // Nút chỉ có icon: đặt nhãn truy cập để trình đọc màn hình / kiểm thử tìm được
                    nut_dong.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Đóng"));
                    if nut_dong.clicked() {
                        dong = true;
                    }
                    ui.add_space(12.0);
                    if ui.add_enabled(pt.nac + 1 < TY_LE.len(), egui::Button::new("+")).on_hover_text("Phóng to (+)").clicked() {
                        buoc_nac += 1;
                    }
                    ui.label(format!("{}%", TY_LE[pt.nac]));
                    if ui.add_enabled(pt.nac > 0, egui::Button::new("−")).on_hover_text("Thu nhỏ (−)").clicked() {
                        buoc_nac -= 1;
                    }
                });
            });
            // Thanh hỏi duyệt: Nghi → như lưới; Tất cả / Trắng → chọn nhãn của trang đang xem rồi Xong / Enter
            let tren = ui.cursor().top();
            if luoi && loc.la_nghi() {
                self.thanh_hoi_xg(ui, true, &mut viec);
            } else {
                self.thanh_hoi_nhan_hop(ui, &ten, nhan_chon, &mut viec);
            }
            let cao_hoi = ui.cursor().top() - tren;
            let cao_vung = cao_hop - crate::giao_dien::chu_de::khung(50.0) - cao_hoi;
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(egui::vec2(RONG_COT, cao_vung), egui::Layout::top_down(Align::Min), |ui| {
                    ui.painter().rect_filled(ui.max_rect(), 3.0, Color32::WHITE);
                    let o_w = RONG_COT - 16.0;
                    let cao_o = o_w * 1.414 + 24.0;
                    let bac_nho = bac_cho(o_w * ppp);
                    let mut cuon = egui::ScrollArea::vertical().id_salt("xg_phong_to_cot").max_height(cao_vung).auto_shrink([false, false]);
                    // Cuộn tới trang đang xem (tính thẳng vị trí: show_rows chỉ dựng các ô đang hiện)
                    if pt.k_da_cuon != Some(pt.k) {
                        let buoc = cao_o + ui.spacing().item_spacing.y;
                        cuon = cuon.vertical_scroll_offset(((pt.i as f32 + 0.5) * buoc - cao_vung / 2.0).max(0.0));
                    }
                    cuon.show_rows(ui, cao_o, ds.len(), |ui, hang| {
                        for idx in hang {
                            let kk = ds[idx];
                            let (v, tr) = tach_khoa(kk);
                            let tk = self.loc_nhan.bang.trang(KhoaTrang { vao: v as u32, trang: tr });
                            let (o, ph) = ui.allocate_exact_size(egui::vec2(RONG_COT - 4.0, cao_o), Sense::click());
                            if idx == pt.i {
                                ui.painter().rect(o.shrink(1.0), 3.0, Color32::from_rgb(0xEA, 0xF2, 0xFC), Stroke::new(2.0, XANH_COBALT), StrokeKind::Inside);
                            }
                            let r_anh = Rect::from_min_size(o.min + egui::vec2(6.0, 4.0), egui::vec2(o_w, o_w * 1.414));
                            let khoa_nho = KhoaAnh { trang: kk, bac: bac_nho };
                            let tex = anh.as_mut().and_then(|a| {
                                if !a.co(&khoa_nho) {
                                    yeu.push(YeuCau { khoa: khoa_nho, file: v, so: tr as usize + 1 });
                                }
                                a.lay(kk, bac_nho)
                            });
                            let ve_r = match &tex {
                                Some(tex) => anh_nho::ve_xoay(ui.painter(), r_anh, tex, self.xoay_hien(v, tr)),
                                None => {
                                    ui.painter().rect_filled(r_anh, 0.0, Color32::from_gray(232));
                                    r_anh
                                }
                            };
                            ve_vien(ui.painter(), ve_r, &tk, false);
                            ui.painter().text(egui::pos2(o.center().x, o.bottom() - 8.0), egui::Align2::CENTER_CENTER, self.ten_trang_nghi(v, tr), egui::FontId::proportional(crate::giao_dien::chu_de::co(10.5)), CHU_PHU);
                            ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Xem trang {}", self.ten_trang_nghi(v, tr))));
                            if ph.on_hover_text("Xem trang này").clicked() {
                                bam_cot = Some(idx);
                            }
                        }
                    });
                });
                ui.add_space(8.0);
                ui.vertical(|ui| {
                    // 100 % = cả trang vừa chiều cao vùng ảnh
                    let (w, h) = match &tex_chinh {
                        Some(t) => {
                            let [w, h] = t.size().map(|x| x as f32);
                            if goc_xoay % 180 == 90 { (h, w) } else { (w, h) }
                        }
                        None => if goc_xoay % 180 == 90 { (842.0, 595.0) } else { (595.0, 842.0) },
                    };
                    let kich = egui::vec2(cao_vung * w / h.max(1.0) * k_ty, cao_vung * k_ty);
                    egui::ScrollArea::both().id_salt("xg_phong_to_cuon").max_height(cao_vung).min_scrolled_height(cao_vung).auto_shrink([false, false]).show(ui, |ui| {
                        let rong_vung = ui.available_width().max(kich.x);
                        let (vung, _) = ui.allocate_exact_size(egui::vec2(rong_vung, kich.y.max(cao_vung)), Sense::hover());
                        let hop = Rect::from_center_size(vung.center(), kich);
                        let anh_r = match &tex_chinh {
                            Some(t) => anh_nho::ve_xoay(ui.painter(), hop, t, goc_xoay),
                            None => {
                                ui.painter().rect_filled(hop, 0.0, Color32::from_gray(225));
                                ui.painter().text(hop.center(), egui::Align2::CENTER_CENTER, "Đang tải…", egui::FontId::proportional(crate::giao_dien::chu_de::co(13.0)), CHU_PHU);
                                hop
                            }
                        };
                        // Mở từ Đích mà ảnh Đích chưa về: đang hiện ảnh gốc tạm
                        if pt.dich && !luoi && dich.is_none() && tex_chinh.is_some() {
                            ui.painter().text(anh_r.right_top() + egui::vec2(-8.0, 8.0), egui::Align2::RIGHT_TOP, "đang vẽ ảnh Đích…", egui::FontId::proportional(crate::giao_dien::chu_de::co(11.0)), CHU_PHU);
                        }
                        ve_vien(ui.painter(), anh_r, &t, true);
                    });
                });
            });
        });
        self.loc_nghi.tra_anh(anh);
        self.loc_nghi.them_yeu_cau_dau(yeu);
        if let Some(p) = &mut self.phong_to {
            p.k_da_cuon = Some(p.k);
            p.nac = (p.nac as i32 + buoc_nac).clamp(0, TY_LE.len() as i32 - 1) as usize;
        }
        if truoc {
            self.phong_to_di(&ds, false);
        }
        if sau {
            self.phong_to_di(&ds, true);
        }
        if let Some(i) = bam_cot {
            self.phong_to_den(&ds, i);
        }
        for v in viec {
            self.lam_viec_luoi(v);
        }
        if dong || ph.should_close() {
            self.phong_to = None;
        }
    }
}
