//! Hộp Xem lớn 1 trang (bấm đúp / Enter ở tab Hồ sơ và tab Văn bản).
//!
//! Bố cục: hàng đầu 1 hàng (‹ tên › · S│I│B · ↶│↷ · Xoay phải 90° · Xoá / Bỏ khỏi văn bản · nhóm Xóa ghim · zoom ·
//! Hiển thị ▾ · ✕) · cột ảnh nhỏ bên trái (mọi trang đang hiện của danh sách đang xem) · vùng ảnh lớn có nền hoạ tiết
//! theo loại trang · dải đáy 1 dòng ("Trang đang xem: x/y (gán …)" + "Gán nhãn: …").
//!
//! Gán nhãn: S / I / B / C hoặc Tab / Shift+Tab chỉ *chọn* nhãn (nền xem trước đổi ngay), Enter áp rồi sang trang kế
//! (toast chỉ khi nhãn đổi). Tab Văn bản cũng gán được: Split giữa văn bản → tách đôi, Trắng / Index → bỏ trang khỏi
//! văn bản, hộp bám theo văn bản chứa trang đang xem. Bộ lọc Nghi trắng / Nghi xoay giữ thanh hỏi duyệt riêng.

mod cot_anh_nho;
pub mod nen_loai_trang;
mod phim;
#[cfg(test)]
mod tests;

use std::time::Instant;

use eframe::egui::{self, Align, Align2, Color32, Margin, Rect, RichText, Stroke, StrokeKind};

use self::nen_loai_trang::LoaiNen;
use super::bang_trang::{ten_nhan, BangTrang};
use super::bang_trang::{HienThiTrang, LoaiAn};
use super::{nhom_nut, ngan_nho, nut_nhom, ten_loc, ve_net_dut, Loc, ManTach, NoiDungNut, Tab, Viec, CAM, MAU_S};
use crate::chung::cau_hinh::{CauHinh, LuuNhan};
use crate::chuc_nang::tach_van_ban::core::nhan::Nhan;
use crate::giao_dien::anh_nho::{self, bac_cho, KhoaAnh, YeuCau};
use crate::giao_dien::bieu_tuong::{self, BieuTuong};
use crate::giao_dien::chu_de::{self, CHU_PHU, VIEN_NHAT, XANH_COBALT};
use crate::giao_dien::icon_svg;
pub use crate::giao_dien::bo_chon::PhongTo;

pub const TY_LE: [u16; 9] = [50, 75, 100, 125, 150, 175, 200, 225, 250];
/// Thông báo nổi: hiện nhanh (mờ → rõ trong `BAO_NOI_VAO`), giữ rõ tới `BAO_NOI_GIU`, rồi mờ chậm trong `BAO_NOI_MO` giây.
const BAO_NOI_VAO: f32 = 0.2;
const BAO_NOI_GIU: f32 = 2.0;
const BAO_NOI_MO: f32 = 1.4;
/// Chỗ giữ cho dải đáy (1 dòng) trong chiều cao hộp.
const CAO_DAY: f32 = 34.0;

/// Chữ thông báo nổi khi nhãn của 1 trang vừa đổi.
pub(super) fn chu_bao_gan(ten_trang: &str, nhan: Nhan) -> String {
    format!("Trang {ten_trang} vừa được gán {}", ten_nhan(nhan))
}

/// Chữ trái của dải đáy: vị trí trong các trang đang hiện + nhãn (xem trước nếu chưa áp).
pub(super) fn chu_dang_xem(vi_tri: usize, tong: usize, loai: LoaiNen, chua_ap: bool) -> String {
    let them = if chua_ap { " — chưa áp, Enter để áp" } else { "" };
    format!("Trang đang xem: {vi_tri}/{tong} (gán {}{them})", loai.ten())
}

/// ← / →: sang trang đang hiện kế trước / sau (bỏ qua trang ẩn theo Hiển thị), đứng yên ở đầu / cuối.
fn di_hien(pt: &mut PhongTo, hien: &[usize], toi: bool) {
    let j = if toi { hien.iter().copied().find(|&j| j > pt.i) } else { hien.iter().rev().copied().find(|&j| j < pt.i) };
    if let Some(j) = j {
        pt.i = j;
        pt.cuon_cot = true;
    }
}

/// Khung dành cho nhóm Xóa ghim (vẽ / xoá / in ảnh): nhóm này được gắn vào đây, giữa nút Xoá và nhóm zoom.
fn ve_nhom_xoa_ghim(_ui: &mut egui::Ui, _trang: u32) {}

impl ManTach {
    /// Thông báo nổi: 1 dòng nền vàng nhạt "Trang L1_05_13.2 vừa được gán Trắng" góc dưới phải (ngay phía trên dòng
    /// "Tự động lưu index_and_blank.txt", căn phải theo dòng đó), nổi trên cả hộp; hiện nhanh, giữ ~2 s rồi mờ chậm.
    pub(super) fn ve_bao_noi(&mut self, ctx: &egui::Context) {
        let Some((chu, luc)) = &self.bao_noi else { return };
        let da = luc.elapsed().as_secs_f32();
        if da >= BAO_NOI_GIU + BAO_NOI_MO {
            self.bao_noi = None;
            return;
        }
        // Vào: ease-out (nhanh rồi chậm dần tới rõ hẳn); ra: ease-in-out chậm
        let vao = (da / BAO_NOI_VAO).min(1.0);
        let ra = ((da - BAO_NOI_GIU).max(0.0) / BAO_NOI_MO).min(1.0);
        let do_ro = (1.0 - (1.0 - vao).powi(2)) * (1.0 - ra * ra * (3.0 - 2.0 * ra));
        let man = ctx.content_rect();
        let goc = self.o_luu_nhan.map_or(man.right_bottom() - egui::vec2(16.0, 16.0), |r| egui::pos2(r.right(), r.top() - 6.0));
        egui::Area::new(egui::Id::unique("bao_noi_phong_to")).order(egui::Order::Tooltip).interactable(false).pivot(Align2::RIGHT_BOTTOM).fixed_pos(goc).show(ctx, |ui| {
            egui::Frame::new()
                .fill(Color32::from_rgb(0xFF, 0xF4, 0xCC).gamma_multiply(do_ro))
                .stroke(Stroke::new(1.0, Color32::from_rgb(0xE6, 0xC8, 0x5C).gamma_multiply(do_ro)))
                .corner_radius(3.0)
                .inner_margin(Margin::symmetric(12, 5))
                .show(ui, |ui| {
                    ui.add(egui::Label::new(RichText::new(chu.as_str()).color(Color32::from_rgb(0x5A, 0x46, 0x00).gamma_multiply(do_ro)).size(chu_de::co(12.5))).extend());
                });
        });
        ctx.request_repaint_after(std::time::Duration::from_millis(50));
    }

    /// Trang đang xem đang bị ẩn (Hiển thị) → sang trang hiện kế sau, không có thì kế trước.
    pub(super) fn chinh_trang_hien(&mut self) {
        let (Some(pt), Some(b)) = (&mut self.phong_to, &self.bang) else { return };
        let hien = self.an.chi_so_hien(b, &pt.ds);
        if hien.is_empty() || hien.contains(&pt.i) {
            return;
        }
        if let Some(&j) = hien.iter().find(|&&j| j > pt.i).or(hien.last()) {
            pt.i = j;
            pt.cuon_cot = true;
        }
    }

    /// Trang đang hiện đầu tiên sau vị trí `i` của `ds` (theo nhãn hiện tại).
    fn trang_ke_hien(&self, ds: &[u32], i: usize) -> Option<u32> {
        let b = self.bang.as_ref()?;
        ds.iter().skip(i + 1).copied().find(|&k| !self.an.an(b.trang[k as usize].nhan()))
    }

    /// Tab Văn bản: sau khi cấu trúc đổi (gán nhãn, bỏ trang, hoàn tác), tính lại danh sách văn bản và đưa hộp về văn
    /// bản chứa `muc_tieu`; trang đó đã rời mọi văn bản thì thử các trang kế sau, rồi kế trước, rồi văn bản kế
    /// (đã dồn lên đúng chỗ cũ). Hết văn bản thì đóng hộp.
    pub(super) fn dong_bo_vb_hop(&mut self, muc_tieu: u32, ds_cu: &[u32]) {
        self.cap_nhat_ds_vb();
        let mut ung_vien = vec![muc_tieu];
        if let Some(p) = ds_cu.iter().position(|&x| x == muc_tieu) {
            ung_vien.extend(ds_cu[p + 1..].iter().copied());
            ung_vien.extend(ds_cu[..p].iter().rev().copied());
        }
        let tim = |k: u32| self.ds_vb.iter().position(|v| v.trang.contains(&k)).map(|vi| (vi, k));
        let chon = ung_vien.iter().find_map(|&k| tim(k)).or_else(|| {
            let vi = self.vb.min(self.ds_vb.len().saturating_sub(1));
            self.ds_vb.get(vi).and_then(|v| v.trang.first().map(|&k| (vi, k)))
        });
        let Some((vi, k)) = chon else {
            self.phong_to = None;
            return;
        };
        self.doi_vb(vi);
        let ds = self.trang_vb_hien();
        self.chon_vb.chon_rieng(k);
        if let Some(pt) = &mut self.phong_to {
            pt.i = ds.iter().position(|&x| x == k).unwrap_or(0);
            pt.ds = ds;
            pt.cuon_cot = true;
        }
    }

    /// Ctrl/Cmd + mũi tên: hồ sơ (tab Hồ sơ, theo bộ lọc đang xem) hoặc văn bản (tab Văn bản) trước / tiếp, bỏ qua
    /// nơi mọi trang đều đang ẩn.
    fn doi_nhom_hop(&mut self, toi: bool) {
        let (Some(b), Some(k)) = (&self.bang, self.phong_to.as_ref().and_then(|p| p.trang())) else { return };
        let ht = self.an;
        let dau_tien_hien = |ds: &[u32]| ds.iter().position(|&x| !ht.an(b.trang[x as usize].nhan()));
        let buoc: i64 = if toi { 1 } else { -1 };
        let (moi, vb_moi): (Option<(Vec<u32>, usize)>, Option<usize>) = if self.tab == Tab::VanBan {
            let mut vi = self.vb as i64 + buoc;
            let mut kq = (None, None);
            while vi >= 0 && (vi as usize) < self.ds_vb.len() {
                let ds = &self.ds_vb[vi as usize].trang;
                if let Some(p) = dau_tien_hien(ds) {
                    kq = (Some((ds.clone(), p)), Some(vi as usize));
                    break;
                }
                vi += buoc;
            }
            kq
        } else {
            let mut h = b.trang[k as usize].ho_so as i64 + buoc;
            let mut kq = None;
            while h >= 0 && (h as usize) < b.ho_so.len() {
                let ds = b.thu_tu(self.loc, Some(h as u32), self.sap);
                if let Some(p) = dau_tien_hien(&ds) {
                    kq = Some((ds, p));
                    break;
                }
                h += buoc;
            }
            (kq, None)
        };
        let Some((ds, p)) = moi else { return };
        let k2 = ds[p];
        if let Some(vi) = vb_moi {
            self.doi_vb(vi);
            self.chon_vb.chon_rieng(k2);
        } else {
            self.chon.chon_rieng(k2);
            self.cuon_toi = Some(k2);
        }
        self.chon_nghi = None;
        if let Some(pt) = &mut self.phong_to {
            pt.ds = ds;
            pt.i = p;
            pt.cuon_cot = true;
        }
    }

    /// Enter / Xong: áp nhãn `n` cho trang `k` (chỉ khi khác nhãn hiện tại), toast khi đổi, rồi sang trang kế.
    fn ap_nhan_hop(&mut self, k: u32, n: Nhan, loc: Loc, cfg: &CauHinh) {
        let la_vb = self.tab == Tab::VanBan;
        let nhom = self.nhom();
        if la_vb {
            self.chon_vb.chon_rieng(k);
        } else {
            self.chon.chon_rieng(k);
        }
        let Some(pt) = &self.phong_to else { return };
        let (ds_cu, i_cu) = (pt.ds.clone(), pt.i);
        let Some(b) = self.bang.as_mut() else { return };
        let doi = if b.trang[k as usize].nhan() != n { b.dat_nhan(nhom, &[k], &[k], n) } else { 0 };
        if doi > 0 {
            let ten = format!("{}.{}", self.ten_hien[b.trang[k as usize].ho_so as usize], b.vi_tri_trang(k));
            self.bao_noi = Some((chu_bao_gan(&ten, n), Instant::now()));
            if cfg.luu_nhan == LuuNhan::TuDong {
                self.luu_nhan();
            }
        }
        self.chon_nghi = None;
        if la_vb {
            let muc_tieu = self.trang_ke_hien(&ds_cu, i_cu).unwrap_or(k);
            self.dong_bo_vb_hop(muc_tieu, &ds_cu);
            return;
        }
        // Trang không còn thuộc bộ lọc thì rời cột ảnh nhỏ; hết cuối danh sách thì về đầu
        if let (Some(pt), Some(b)) = (&mut self.phong_to, &self.bang) {
            let con = b.thuoc_loc(k, loc);
            pt.ds.retain(|&x| b.thuoc_loc(x, loc));
            let i = if con { i_cu + 1 } else { i_cu };
            pt.i = if i < pt.ds.len() { i } else { 0 };
            pt.cuon_cot = true;
            match pt.ds.get(pt.i) {
                Some(&k2) => self.chon.chon_rieng(k2),
                None => self.phong_to = None,
            }
        }
    }

    /// Toast cho trang `k` (đã đổi nhãn) sau khi áp thẳng bằng `lam`.
    fn bao_da_gan(&mut self, k: u32) {
        let Some(b) = &self.bang else { return };
        let t = &b.trang[k as usize];
        let ten = format!("{}.{}", self.ten_hien[t.ho_so as usize], b.vi_tri_trang(k));
        self.bao_noi = Some((chu_bao_gan(&ten, t.nhan()), Instant::now()));
    }

    pub(super) fn hop_phong_to(&mut self, ctx: &egui::Context, cfg: &mut CauHinh) {
        if self.phong_to.is_none() {
            return;
        }
        let la_vb = self.tab == Tab::VanBan;
        let loc = if la_vb { Loc::TatCa } else { self.loc };
        let duyet = matches!(loc, Loc::NghiTrang | Loc::NghiXoay);
        let thuong = !duyet;
        let mut viec: Vec<Viec> = Vec::new();
        let nhom = self.nhom();
        let xoa_bs = self.backspace_xoa(ctx);
        self.chinh_trang_hien();
        // Esc theo tầng: menu Hiển thị → nhãn đang chọn chưa áp → đóng hộp
        let esc = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        let phim = ctx.input(phim::doc);
        let Some(pt) = &mut self.phong_to else { return };
        let (Some(b), Some(k)) = (&self.bang, pt.trang()) else {
            self.phong_to = None;
            return;
        };
        let t = b.trang[k as usize];
        let enter_xoay = b.viec_enter_xoay(&[k]);
        let nhan_duyet = match self.chon_nghi {
            Some((kc, n)) if kc == k => n,
            _ if loc == Loc::NghiTrang => Nhan::Trang,
            _ => t.nhan(),
        };
        let xem_truoc = match self.chon_nghi {
            Some((kc, n)) if kc == k && n != t.nhan() => Some(n),
            _ => None,
        };
        let co_chon_nghi = self.chon_nghi.is_some_and(|(kc, _)| kc == k);
        let loai = xem_truoc.map_or_else(|| LoaiNen::tu_trang(&t), LoaiNen::tu_nhan);
        let hien = self.an.chi_so_hien(b, &pt.ds);
        let mut dong = false;
        if esc {
            if self.hien_thi_mo {
                self.hien_thi_mo = false;
            } else if co_chon_nghi {
                self.chon_nghi = None;
            } else {
                dong = true;
            }
        }
        // Nghi xoay: S / I / B áp ngay, C về chiều gốc; còn lại chỉ chọn nhãn, Enter / Xong mới áp
        let gan = |n: Nhan| match (loc, n) {
            (Loc::NghiXoay, Nhan::NoiDung) => Viec::VeGoc,
            (Loc::NghiXoay, n) => Viec::Gan(n),
            (_, n) => Viec::ChonNghi(n),
        };
        if xoa_bs || phim.xoa {
            viec.push(if la_vb { Viec::BoKhoiVb } else { Viec::Xoa });
        }
        if phim.trang != 0 {
            di_hien(pt, &hien, phim.trang > 0);
        }
        if phim.zoom > 0 {
            pt.nac = (pt.nac + 1).min(TY_LE.len() - 1);
        } else if phim.zoom < 0 {
            pt.nac = pt.nac.saturating_sub(1);
        }
        if let Some(n) = phim.nhan {
            viec.push(gan(n));
        }
        if let (Some(lui), true) = (phim.vong, loc != Loc::NghiXoay) {
            viec.push(Viec::ChonNghi(phim::nhan_ke(nhan_duyet, lui)));
        }
        // Enter: nhóm thường (cả tab Văn bản) áp nhãn đang chọn; Nghi trắng áp nhãn duyệt; Nghi xoay xoay thử → xác nhận
        if phim.enter {
            match (loc, enter_xoay) {
                (Loc::NghiTrang, _) => viec.push(Viec::DuyetNghiTrang(nhan_duyet)),
                _ if thuong => viec.push(Viec::ApNhanHop(nhan_duyet)),
                (Loc::NghiXoay, super::bang_trang::EnterXoay::XoayDeXuat) => viec.push(Viec::XoayDeXuat),
                (Loc::NghiXoay, super::bang_trang::EnterXoay::XacNhan) => viec.push(Viec::XacNhanXoay),
                _ => {}
            }
        }
        if phim.hoan_tac {
            viec.push(Viec::HoanTac);
        }
        if phim.lam_lai {
            viec.push(Viec::LamLai);
        }
        if let Some(g) = phim.xoay {
            viec.push(Viec::Xoay(g));
        }
        let man = ctx.content_rect();
        let rong_hop = (man.width() * 0.9).max(400.0);
        let cao_hop = (man.height() * 0.9).max(300.0);
        let khung = egui::Frame::popup(&ctx.global_style()).inner_margin(Margin::same(8)).fill(Color32::from_gray(245));
        let mut bam_cot_ngoai: Option<usize> = None;
        let sink = egui::Id::unique("phong_to_tieu_diem_phim");
        let (mut ht, mut ht_mo) = (self.an, self.hien_thi_mo);
        let ph = egui::Modal::new(egui::Id::unique("phong_to")).frame(khung).show(ctx, |ui| {
            ui.set_width(rong_hop);
            // Widget nhận tiêu điểm cố định: Tab / mũi tên không dời tiêu điểm sang nút nào (Enter không bấm nhầm nút)
            ui.interact(Rect::from_min_size(ui.min_rect().min, egui::vec2(1.0, 1.0)), sink, egui::Sense::focusable_noninteractive());
            let red_hat = crate::giao_dien::bang_kieu::bang(ctx).la_red_hat;
            if red_hat {
                // Nút viên thuốc như các nút Red Hat khác
                let w = &mut ui.visuals_mut().widgets;
                for kieu in [&mut w.noninteractive, &mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
                    kieu.corner_radius = egui::CornerRadius::same(255);
                }
            }
            let so_an = pt.ds.len() - hien.len();
            let mut nut_hien = Rect::NOTHING;
            ui.horizontal(|ui| {
                let (truoc_duoc, sau_duoc) = (hien.iter().any(|&j| j < pt.i), hien.iter().any(|&j| j > pt.i));
                if nut_icon_hop(ui, red_hat, BieuTuong::TraiChevron, if la_vb { "Trang trước (← ↑) · Ctrl+←: văn bản trước" } else { "Trang trước (← ↑) · Ctrl+←: hồ sơ trước" }, truoc_duoc).clicked() {
                    di_hien(pt, &hien, false);
                }
                ui.label(RichText::new(format!("{}.{}", self.ten_hien[t.ho_so as usize], b.vi_tri_trang(k))));
                if nut_icon_hop(ui, red_hat, BieuTuong::PhaiChevron, if la_vb { "Trang sau (→ ↓) · Ctrl+→: văn bản tiếp" } else { "Trang sau (→ ↓) · Ctrl+→: hồ sơ tiếp" }, sau_duoc).clicked() {
                    di_hien(pt, &hien, true);
                }
                ui.add_space(10.0);
                let nhan_t = t.nhan();
                nhom_nut(ui, |ui| {
                    if nut_nhom(ui, NoiDungNut::Chu("S", Some(MAU_S)), (nhan_t == Nhan::Split, false), true, "Split — văn bản mới bắt đầu từ trang này (S, Enter để áp)").clicked() {
                        viec.push(gan(Nhan::Split));
                    }
                    ngan_nho(ui);
                    if nut_nhom(ui, NoiDungNut::Chu("I", None), (nhan_t == Nhan::Index, false), true, "Index — tờ mã vạch, bỏ khi tách (I, Enter để áp)").clicked() {
                        viec.push(gan(Nhan::Index));
                    }
                    ngan_nho(ui);
                    if nut_nhom(ui, NoiDungNut::Chu("B", None), (nhan_t == Nhan::Trang, false), true, "Trắng — bỏ khi tách (B, Enter để áp)").clicked() {
                        viec.push(gan(Nhan::Trang));
                    }
                });
                ui.add_space(8.0);
                // Hoàn tác / Làm lại của nhóm đang xem (bộ lọc hoặc Văn bản), như thanh công cụ lưới
                let ten_nhom = if la_vb { "Văn bản" } else { ten_loc(loc) };
                nhom_nut(ui, |ui| {
                    for (khoa, lam_lai, phim_tat) in [("hoan_tac", false, "Ctrl+Z"), ("hoan_tac", true, "Ctrl+Y")] {
                        let buoc = b.buoc_ke(nhom, lam_lai);
                        let goi_y = match &buoc {
                            Some(m) => format!("{} trong nhóm {ten_nhom}: {m} ({phim_tat})", if lam_lai { "Làm lại" } else { "Hoàn tác" }),
                            None => format!("Không còn thao tác để {} ({phim_tat})", if lam_lai { "làm lại" } else { "hoàn tác" }),
                        };
                        if nut_svg(ui, khoa, lam_lai, buoc.is_some(), &goi_y).clicked() {
                            viec.push(if lam_lai { Viec::LamLai } else { Viec::HoanTac });
                        }
                        if !lam_lai {
                            ngan_nho(ui);
                        }
                    }
                });
                ui.add_space(8.0);
                nhom_nut(ui, |ui| {
                    if nut_svg(ui, "xoay_phai", false, true, "Xoay phải 90° (R · Shift+R: 180°)").clicked() {
                        viec.push(Viec::Xoay(90));
                    }
                    ngan_nho(ui);
                    let (bt, goi_y) = if la_vb { (BieuTuong::TrangGach, "Bỏ khỏi văn bản (Del)") } else { (BieuTuong::ThungRac, "Xoá khỏi lưới (Del)") };
                    if nut_nhom(ui, NoiDungNut::Icon(bt), (false, false), true, goi_y).clicked() {
                        viec.push(if la_vb { Viec::BoKhoiVb } else { Viec::Xoa });
                    }
                });
                ve_nhom_xoa_ghim(ui, k);
                ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                    if nut_icon_hop(ui, red_hat, BieuTuong::Dong, "Đóng (Esc)", true).clicked() {
                        dong = true;
                    }
                    ui.add_space(4.0);
                    nut_hien = nut_hien_thi(ui, &mut ht_mo, so_an);
                    ui.add_space(12.0);
                    if ui.add_enabled(pt.nac + 1 < TY_LE.len(), egui::Button::new("+")).on_hover_text("Phóng to (+)").clicked() {
                        pt.nac += 1;
                    }
                    ui.label(format!("{}%", TY_LE[pt.nac]));
                    if ui.add_enabled(pt.nac > 0, egui::Button::new("−")).on_hover_text("Thu nhỏ (−)").clicked() {
                        pt.nac -= 1;
                    }
                });
            });
            ve_menu_hien_thi(ctx, &mut ht, &mut ht_mo, b, &pt.ds, nut_hien);
            if hien.is_empty() {
                ui.add_space(chu_de::khung(40.0));
                ui.vertical_centered(|ui| ui.label(RichText::new("Mọi trang đang ẩn — bỏ tick trong Hiển thị").color(CHU_PHU)));
                ui.add_space(chu_de::khung(40.0));
                giu_tieu_diem(ctx, sink);
                return;
            }
            // Bộ lọc Nghi: thanh hỏi duyệt y như dưới thanh công cụ lưới, áp cho trang đang xem
            let cao_hoi = if duyet {
                let tren = ui.cursor().top();
                ManTach::thanh_hoi_cua(ui, b, &self.ten_hien, loc, &[k], nhan_duyet, true, &mut viec);
                ui.cursor().top() - tren
            } else {
                0.0
            };
            let cao_vung = cao_hop - chu_de::khung(50.0) - cao_hoi - chu_de::khung(CAO_DAY);
            ui.horizontal_top(|ui| {
                if let Some(i) = cot_anh_nho::ve(
                    ui,
                    cot_anh_nho::DauVao { ctx, b, ten_hien: &self.ten_hien, ds: &pt.ds, hien: &hien, i_dang: pt.i, cao: cao_vung, cuon: std::mem::take(&mut pt.cuon_cot) },
                    &mut self.anh,
                    &mut self.yeu_cau_anh,
                ) {
                    bam_cot_ngoai = Some(i);
                }
                ui.add_space(8.0);
                ui.vertical(|ui| {
                    // Nền vùng ảnh theo loại trang (xem trước nhãn đang chọn)
                    let vung_nen = Rect::from_min_size(ui.cursor().min, egui::vec2(ui.available_width(), cao_vung));
                    nen_loai_trang::ve_nen(ui.painter(), vung_nen, loai, 1.0);
                    // 100 % = cả trang vừa chiều cao vùng ảnh
                    let (w, h) = if t.sua.goc % 180 == 90 { (t.cao, t.rong) } else { (t.rong, t.cao) };
                    let cao_100 = cao_vung;
                    let k_ty = TY_LE[pt.nac] as f32 / 100.0;
                    let kich = egui::vec2(cao_100 * w / h.max(1.0) * k_ty, cao_100 * k_ty);
                    let px = (if t.sua.goc % 180 == 90 { kich.y } else { kich.x }) * ctx.pixels_per_point();
                    let bac = bac_cho(px);
                    let khoa = KhoaAnh { trang: k, bac };
                    let tex = self.anh.as_mut().and_then(|a| {
                        if !a.co(&khoa) {
                            self.yeu_cau_anh.push(YeuCau { khoa, file: t.ho_so as usize, so: t.so as usize });
                        }
                        a.lay(k, bac)
                    });
                    egui::ScrollArea::both().id_salt("phong_to_cuon").max_height(cao_100).min_scrolled_height(cao_100).auto_shrink([false, false]).show(ui, |ui| {
                        let rong_vung = ui.available_width().max(kich.x);
                        let (vung, _) = ui.allocate_exact_size(egui::vec2(rong_vung, kich.y.max(cao_100)), egui::Sense::hover());
                        let hop = Rect::from_center_size(vung.center(), kich);
                        let anh = match &tex {
                            Some(tex) => anh_nho::ve_xoay(ui.painter(), hop, tex, t.sua.goc),
                            None => {
                                ui.painter().rect_filled(hop, 0.0, Color32::from_gray(225));
                                ui.painter().text(hop.center(), Align2::CENTER_CENTER, "Đang tải…", egui::FontId::proportional(chu_de::co(13.0)), CHU_PHU);
                                hop
                            }
                        };
                        // Viền theo nhãn thật như ô lưới (nét dày hơn cho ảnh lớn)
                        let p = ui.painter();
                        match t.nhan() {
                            Nhan::Index => {
                                p.rect_stroke(anh, 0.0, Stroke::new(3.0, XANH_COBALT), StrokeKind::Outside);
                            }
                            Nhan::Trang => ve_net_dut(p, anh.expand(1.5), Stroke::new(2.5, XANH_COBALT), 8.0),
                            Nhan::Split => {
                                p.rect_stroke(anh, 0.0, Stroke::new(2.5, CAM), StrokeKind::Outside);
                            }
                            Nhan::NoiDung if t.nghi_trang() => ve_net_dut(p, anh.expand(1.5), Stroke::new(2.5, Color32::from_rgb(0xD4, 0xA0, 0x00)), 8.0),
                            Nhan::NoiDung if t.nghi_xoay().is_some() => ve_net_dut(p, anh.expand(1.5), Stroke::new(2.5, CAM), 8.0),
                            Nhan::NoiDung => {
                                p.rect_stroke(anh, 0.0, Stroke::new(1.0, VIEN_NHAT), StrokeKind::Outside);
                            }
                        }
                        // Split (thật hoặc đang xem trước): vạch cam bên trái ảnh
                        if nen_loai_trang::kieu(loai).vach_cam_trai {
                            p.rect_filled(Rect::from_min_size(anh.min - egui::vec2(9.0, 0.0), egui::vec2(5.0, anh.height())), 0.0, CAM);
                        }
                    });
                });
            });
            // Dải đáy 1 dòng, chữ thường, căn giữa dọc
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.set_min_height(chu_de::khung(CAO_DAY - 8.0));
                let vi_tri = hien.iter().position(|&j| j == pt.i).map_or(0, |p| p + 1);
                ui.label(RichText::new(chu_dang_xem(vi_tri, hien.len(), loai, xem_truoc.is_some())).size(chu_de::co(12.5)));
                if thuong {
                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        if ui.add(egui::Button::new("Xong (Enter)")).on_hover_text("Áp nhãn đang chọn, sang trang kế").clicked() {
                            viec.push(Viec::ApNhanHop(nhan_duyet));
                        }
                        for (n, chu) in [(Nhan::Split, "Split (S)"), (Nhan::Index, "Index (I)"), (Nhan::NoiDung, "Nội dung (C)"), (Nhan::Trang, "Trắng (B)")] {
                            ui.label(RichText::new("·").color(CHU_PHU));
                            if ui.add(egui::Button::new(chu).selected(nhan_duyet == n)).on_hover_text("Chọn nhãn của trang (S I B C, hoặc Tab / Shift+Tab: nhãn kế), rồi Xong / Enter").clicked() {
                                viec.push(Viec::ChonNghi(n));
                            }
                        }
                        ui.label(RichText::new("Gán nhãn:").color(CHU_PHU));
                    });
                }
            });
            giu_tieu_diem(ctx, sink);
        });
        if let (Some(i), Some(pt)) = (bam_cot_ngoai, &mut self.phong_to) {
            pt.i = i;
            pt.cuon_cot = true;
        }
        // Tick Hiển thị trong hộp ghi vào trạng thái ẩn dùng chung với lưới (lưới tự lọc lại ở khung sau)
        self.an = ht;
        self.hien_thi_mo = ht_mo;
        if dong || ph.should_close() {
            self.phong_to = None;
            ctx.memory_mut(|m| m.surrender_focus(sink));
            return;
        }
        // Đổi trang bằng phím / bấm cột ảnh thì nhãn xem trước của trang cũ không còn nghĩa
        if self.phong_to.as_ref().and_then(|p| p.trang()) != Some(k) {
            self.chon_nghi = None;
        }
        if phim.nhom != 0 {
            self.doi_nhom_hop(phim.nhom > 0);
        }
        // Thao tác áp cho đúng trang đang xem trong hộp (chọn riêng trang đó rồi làm như trên lưới)
        for v in viec {
            if self.phong_to.is_none() {
                break;
            }
            match v {
                Viec::ChonNghi(n) => {
                    self.chon_nghi = Some((k, n));
                    continue;
                }
                Viec::ApNhanHop(n) => {
                    self.ap_nhan_hop(k, n, loc, cfg);
                    continue;
                }
                _ => {}
            }
            if la_vb {
                self.chon_vb.chon_rieng(k);
            } else {
                self.chon.chon_rieng(k);
            }
            let truoc = self.bang.as_ref().map(|b| (b.trang[k as usize].nhan(), b.trang[k as usize].nghi_trang()));
            let ds_cu = self.phong_to.as_ref().map(|p| (p.ds.clone(), p.i));
            self.lam(v, cfg);
            // Nhãn của trang vừa đổi (Nghi xoay gán thẳng, Nghi trắng duyệt xong): toast như lúc Enter
            let sau = self.bang.as_ref().map(|b| (b.trang[k as usize].nhan(), b.trang[k as usize].nghi_trang()));
            match v {
                Viec::Gan(_) if truoc.zip(sau).is_some_and(|(a, b)| a.0 != b.0) => self.bao_da_gan(k),
                Viec::DuyetNghiTrang(_) if truoc.is_some_and(|a| a.1) => self.bao_da_gan(k),
                _ => {}
            }
            // Duyệt xong: trang hết cờ Nghi rời danh sách, hộp sang trang nghi kế (lưới vừa chọn); hết thì đóng
            if !la_vb && ((loc == Loc::NghiTrang && matches!(v, Viec::DuyetNghiTrang(_))) || (loc == Loc::NghiXoay && matches!(v, Viec::XacNhanXoay))) {
                if let (Some(pt), Some(b)) = (&mut self.phong_to, &self.bang) {
                    let i_cu = pt.i;
                    pt.ds.retain(|&x| b.thuoc_loc(x, loc));
                    pt.i = if i_cu < pt.ds.len() { i_cu } else { 0 };
                    pt.cuon_cot = true;
                    match pt.ds.get(pt.i) {
                        Some(&k2) => self.chon.chon_rieng(k2),
                        None => self.phong_to = None,
                    }
                }
                continue;
            }
            // Hoàn tác / làm lại: trang về / rời bộ lọc → nạp lại thứ tự lưới (hoặc danh sách văn bản), hộp đứng ở trang vừa chọn
            if matches!(v, Viec::HoanTac | Viec::LamLai) {
                if la_vb {
                    let muc_tieu = self.chon_vb.tieu_diem.unwrap_or(k);
                    let ds = ds_cu.map(|d| d.0).unwrap_or_default();
                    self.dong_bo_vb_hop(muc_tieu, &ds);
                } else {
                    self.cap_nhat_thu_tu();
                    let ke = self.chon.tieu_diem;
                    let ds_moi = self.ds_cho_hop();
                    if let Some(pt) = &mut self.phong_to {
                        pt.ds = ds_moi;
                        pt.i = ke.and_then(|k2| pt.ds.iter().position(|&x| x == k2)).unwrap_or(pt.i.min(pt.ds.len().saturating_sub(1)));
                        pt.cuon_cot = true;
                        if pt.ds.is_empty() {
                            self.phong_to = None;
                        }
                    }
                }
                continue;
            }
            // Xoá / bỏ khỏi văn bản: trang ra khỏi danh sách → hộp sang trang kế
            if matches!(v, Viec::Xoa | Viec::BoKhoiVb) {
                if la_vb {
                    let (ds, i) = ds_cu.unwrap_or_default();
                    let muc_tieu = self.trang_ke_hien(&ds, i).unwrap_or(k);
                    self.dong_bo_vb_hop(muc_tieu, &ds);
                } else if let Some(pt) = &mut self.phong_to {
                    pt.ds.retain(|&x| x != k);
                    pt.i = pt.i.min(pt.ds.len().saturating_sub(1));
                    pt.cuon_cot = true;
                    if pt.ds.is_empty() {
                        self.phong_to = None;
                    }
                }
            }
        }
        self.chinh_trang_hien();
        if self.phong_to.is_none() {
            ctx.memory_mut(|m| m.surrender_focus(sink));
        }
    }
}

/// Giữ tiêu điểm bàn phím ở widget cố định của hộp (bấm nút bằng chuột có thể dời tiêu điểm sang nút đó).
fn giu_tieu_diem(ctx: &egui::Context, sink: egui::Id) {
    ctx.memory_mut(|m| {
        if m.focused() != Some(sink) {
            m.request_focus(sink);
        }
        m.set_focus_lock_filter(sink, egui::EventFilter { tab: true, horizontal_arrows: true, vertical_arrows: true, escape: true });
    });
}

/// Nút "Hiển thị" + mũi tên xuống; trả về khung nút để đặt menu.
fn nut_hien_thi(ui: &mut egui::Ui, mo: &mut bool, so_an: usize) -> Rect {
    let chu = if so_an > 0 { format!("Hiển thị · ẩn {so_an}") } else { "Hiển thị".to_string() };
    let r = ui
        .add(bieu_tuong::nut_phang((RichText::new(chu), bieu_tuong::atom(BieuTuong::ChevronXuong, 12.0)), *mo))
        .on_hover_text("Ẩn trang trắng / index / nội dung trong hộp — chỉ ảnh hưởng hiển thị, không đổi kết quả tách");
    if r.clicked() {
        *mo = !*mo;
    }
    r.rect
}

/// Menu Hiển thị: 3 ô tick + số trang mỗi loại trong danh sách đang xem; bấm ra ngoài thì đóng.
fn ve_menu_hien_thi(ctx: &egui::Context, ht: &mut HienThiTrang, mo: &mut bool, b: &BangTrang, ds: &[u32], nut: Rect) {
    if !*mo {
        return;
    }
    let ar = egui::Area::new(egui::Id::unique("phong_to_hien_thi")).order(egui::Order::Tooltip).pivot(Align2::RIGHT_TOP).fixed_pos(nut.right_bottom() + egui::vec2(0.0, 4.0)).show(ctx, |ui| {
        egui::Frame::popup(ui.style()).show(ui, |ui| {
            ui.set_min_width(240.0);
            for l in LoaiAn::TAT_CA {
                ui.horizontal(|ui| {
                    let mut on = ht.dang_an(l);
                    if ui.checkbox(&mut on, l.ten()).changed() {
                        ht.dao(l);
                    }
                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| ui.label(RichText::new(HienThiTrang::so_trang_loai(b, ds, l).to_string()).color(CHU_PHU)));
                });
            }
        });
    });
    let (bam, vi_tri) = ctx.input(|i| (i.pointer.any_pressed(), i.pointer.interact_pos()));
    if bam && vi_tri.is_some_and(|p| !ar.response.rect.contains(p) && !nut.contains(p)) {
        *mo = false;
    }
}

/// Nút icon SVG của app trong nhóm nút (26 × 20): `lat_ngang` lật icon sang phải (Làm lại = Hoàn tác lật ngang).
fn nut_svg(ui: &mut egui::Ui, khoa: &str, lat_ngang: bool, bat: bool, goi_y: &str) -> egui::Response {
    let (r, ph) = ui.allocate_exact_size(egui::vec2(chu_de::khung(26.0), chu_de::khung(20.0)), if bat { egui::Sense::click() } else { egui::Sense::hover() });
    let ten = goi_y.split([' ', '(']).next().unwrap_or_default().to_string();
    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, bat, &ten));
    if bat && ph.hovered() {
        let bo = if crate::giao_dien::bang_kieu::bang(ui.ctx()).la_red_hat { r.height() / 2.0 } else { 3.0 };
        ui.painter().rect_filled(r, bo, super::thanh_cong_cu::NEN_NHOM_HOVER);
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let mau = Color32::from_gray(0x2B).gamma_multiply(if bat { 1.0 } else { 0.4 });
    let o = Rect::from_center_size(r.center(), egui::vec2(16.0, 16.0));
    let anh = icon_svg::anh(ui.ctx(), khoa, Some(mau), o.size());
    let anh = if lat_ngang { anh.uv(Rect::from_min_max(egui::pos2(1.0, 0.0), egui::pos2(0.0, 1.0))) } else { anh };
    anh.paint_at(ui, o);
    ph.on_hover_text(goi_y)
}

/// Nút icon 24 × 24 của hộp: Red Hat nền rê chuột bo tròn hết cỡ; Cổ điển giữ nút chung.
fn nut_icon_hop(ui: &mut egui::Ui, red_hat: bool, bt: BieuTuong, goi_y: &str, bat: bool) -> egui::Response {
    if !red_hat {
        return bieu_tuong::nut(ui, bt, goi_y, bat);
    }
    let (r, ph) = ui.allocate_exact_size(egui::vec2(24.0, 24.0), if bat { egui::Sense::click() } else { egui::Sense::hover() });
    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, bat, goi_y));
    let v = ui.visuals();
    if bat && ph.hovered() {
        ui.painter().rect_filled(r, r.height() / 2.0, v.widgets.hovered.weak_bg_fill);
    }
    let mau = if bat { v.text_color() } else { v.weak_text_color() };
    bieu_tuong::ve(ui.painter(), r.shrink(4.5), bt, mau);
    ph.on_hover_text(goi_y)
}
