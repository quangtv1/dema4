//! Hộp Xem lớn 1 trang (bấm đúp / Enter ở tab Hồ sơ và tab Văn bản).
//!
//! Bố cục: hàng đầu 1 hàng (‹ tên › · S│I│B · ↶│↷ · Xoay phải 90° · Xoá / Bỏ khỏi văn bản · nhóm Xóa ghim · zoom ·
//! Hiển thị ▾ · ✕) · cột ảnh nhỏ bên trái (mọi trang đang hiện của danh sách đang xem) · vùng ảnh lớn có nền hoạ tiết
//! theo loại trang · dải đáy 1 dòng ("Đang xem: x/y" + "Gán nhãn: …" căn giữa).
//!
//! [Esc]: đang mở menu nổi / hộp hỏi Xoá vẽ / menu Hiển thị / popover độ to bút thì chỉ đóng cái đó; ngoài ra đóng cả hộp
//! (nhãn xem trước, bút, nét dở, vùng bảo vệ đang chọn tự huỷ theo).
//!
//! Gán nhãn: S / I / B / C hoặc Tab / Shift+Tab chỉ *chọn* nhãn (nền xem trước đổi ngay), Enter áp rồi sang trang kế
//! (toast chỉ khi nhãn đổi). Tab Văn bản cũng gán được: Split giữa văn bản → tách đôi, Trắng / Index → bỏ trang khỏi
//! văn bản, hộp bám theo văn bản chứa trang đang xem. Bộ lọc Nghi trắng / Nghi xoay giữ thanh hỏi duyệt riêng.

mod cot_anh_nho;
pub(super) mod lop_chu_xem;
pub mod nen_loai_trang;
mod phim;
pub(super) mod xoa_ghim;
mod ve_xoa_ghim;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_xoa_ghim;

use std::time::Instant;

use eframe::egui::{self, Align, Align2, Color32, Margin, Rect, RichText, Stroke, StrokeKind};

use self::nen_loai_trang::LoaiNen;
use super::bang_trang::{ten_nhan, BangTrang};
use super::bang_trang::{HienThiTrang, LoaiAn};
use self::ve_xoa_ghim::{DauVaoLop, DauVaoNhom, LenhXg};
use crate::chuc_nang::tach_van_ban::core::xoa_ghim_trang::VungBaoVe;
use super::{nhom_nut, ngan_nho, nut_nhom, ten_loc, Loc, ManTach, NoiDungNut, Tab, Viec, MAU_S};
use crate::chung::cau_hinh::{CauHinh, LuuNhan};
use crate::chuc_nang::tach_van_ban::core::nhan::Nhan;
use super::anh_da_sua::{lay_anh, ve_dau_xoa, UU_TIEN_DANG_XEM, UU_TIEN_LAN_CAN};
use crate::giao_dien::anh_nho::{self, bac_cho, YeuCau};
use crate::giao_dien::bieu_tuong::{self, BieuTuong};
use crate::giao_dien::chu_de::{self, CHU_PHU};
use crate::giao_dien::icon_svg;
pub use crate::giao_dien::bo_chon::PhongTo;

pub const TY_LE: [u16; 9] = [50, 75, 100, 125, 150, 175, 200, 225, 250];
/// Thông báo nổi: hiện nhanh (mờ → rõ trong `BAO_NOI_VAO`), giữ rõ tới `BAO_NOI_GIU`, rồi mờ chậm trong `BAO_NOI_MO` giây.
const BAO_NOI_VAO: f32 = 0.2;
const BAO_NOI_GIU: f32 = 2.0;
const BAO_NOI_MO: f32 = 1.4;
/// Chuyển trang trong hộp: thời gian trượt + mờ (giây) và độ lệch ngang tối đa của ảnh (px).
const TG_CHUYEN: f32 = 0.3;
const LECH_CHUYEN: f32 = 24.0;
/// Chỗ giữ cho dải đáy (1 dòng) trong chiều cao hộp.
const CAO_DAY: f32 = 34.0;

/// Chữ thông báo nổi khi nhãn của 1 trang vừa đổi.
pub(super) fn chu_bao_gan(ten_trang: &str, nhan: Nhan) -> String {
    format!("Trang {ten_trang} vừa được gán {}", ten_nhan(nhan))
}

/// Chữ trái của dải đáy: vị trí trong các trang đang hiện + nhãn (xem trước nếu chưa áp).
pub(super) fn chu_dang_xem(vi_tri: usize, tong: usize) -> String {
    format!("Đang xem: {vi_tri}/{tong}")
}

/// Con lăn chuột trên vùng ảnh lật trang như ← / →: mỗi nấc chuột (đơn vị dòng) = 1 trang ngay; trackpad / Magic Mouse
/// (đơn vị điểm, có quán tính) gom đủ `NGUONG_VUOT` điểm → 1 trang, rồi khoá tới khi ngừng cuộn `NGHI_VUOT` giây (1 lần
/// vuốt = 1 trang). Giữ ⌥ Option thì con lăn cuộn ảnh (ảnh zoom to hơn khung).
const NGUONG_VUOT: f32 = 20.0;
const NGHI_VUOT: f64 = 0.15;
const ID_VUNG_CUON: &str = "phong_to_vung_anh_cuon";

fn cuon_lat_trang(ctx: &egui::Context) -> i32 {
    let id = egui::Id::unique(ID_VUNG_CUON);
    let Some(vung) = ctx.data(|d| d.get_temp::<Rect>(id)) else { return 0 };
    // (tổng đơn vị dòng, tổng điểm) của khung
    let (tro, dong, diem, giu, luc) = ctx.input(|i| {
        let (mut dong, mut diem) = (0.0f32, 0.0f32);
        for e in &i.events {
            if let egui::Event::MouseWheel { unit, delta, .. } = e {
                match unit {
                    egui::MouseWheelUnit::Point => diem += delta.y,
                    _ => dong += delta.y,
                }
            }
        }
        (i.pointer.hover_pos(), dong, diem, i.modifiers.alt || i.modifiers.command, i.time)
    });
    if giu || !tro.is_some_and(|p| vung.contains(p)) {
        return 0;
    }
    let huong = |y: f32| if y < 0.0 { 1 } else { -1 };
    if dong != 0.0 {
        return huong(dong);
    }
    // Trackpad: (điểm đang gom, lúc cuộn cuối, đã lật trong lần vuốt này)
    let id_dem = id.with("dem");
    let (mut don, cuoi, mut da_lat) = ctx.data(|d| d.get_temp::<(f32, f64, bool)>(id_dem)).unwrap_or((0.0, f64::NEG_INFINITY, false));
    if diem == 0.0 {
        return 0;
    }
    if luc - cuoi > NGHI_VUOT {
        (don, da_lat) = (0.0, false);
    }
    don += diem;
    let buoc = if !da_lat && don.abs() >= NGUONG_VUOT { huong(don) } else { 0 };
    da_lat |= buoc != 0;
    ctx.data_mut(|d| d.insert_temp(id_dem, (don, luc, da_lat)));
    buoc
}

/// ← / →: sang trang đang hiện kế trước / sau (bỏ qua trang ẩn theo Hiển thị), đứng yên ở đầu / cuối.
fn di_hien(pt: &mut PhongTo, hien: &[usize], toi: bool) {
    let j = if toi { hien.iter().copied().find(|&j| j > pt.i) } else { hien.iter().rev().copied().find(|&j| j < pt.i) };
    if let Some(j) = j {
        pt.i = j;
        pt.cuon_cot = true;
    }
}

impl ManTach {
    /// Thông báo nổi cho 1 thay đổi vừa làm (gán nhãn, xoay, xoá trang, đổi thứ tự, xoá ghim…).
    pub(super) fn bao_thay_doi(&mut self, chu: String) {
        self.bao_noi = Some((chu, Instant::now()));
    }

    /// Thông báo nổi: 1 dòng bo tròn nền xanh lá (trong suốt ít), chữ trắng, ví dụ "Trang L1_05_13.2 vừa được gán Trắng", góc trên phải
    /// (ngoài hộp: góc trên phải trong khung vùng làm việc; trong hộp Xem lớn: dưới hàng công cụ, căn phải), nổi trên cả hộp; hiện nhanh,
    /// giữ ~2 s rồi mờ chậm.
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
        // Góc trên phải, nằm trong khung: hộp Xem lớn thì dưới hàng công cụ, căn mép phải nội dung hộp;
        // ngoài hộp thì trong khung vùng làm việc (dưới hàng tab), cách mép phải 12
        let trong_hop = self.phong_to.is_some().then_some(self.khung_phong_to).flatten().filter(|r| r.is_positive());
        let (goc, rong_toi_da) = match (trong_hop, self.khung_luoi.filter(|r| r.is_positive()), self.khung_view.filter(|r| r.is_positive())) {
            (Some(r), ..) => (egui::pos2(r.right() - 8.0, r.top() + chu_de::khung(34.0)), (r.width() - 16.0).max(80.0)),
            (None, Some(l), _) => (egui::pos2(l.right() - 12.0, l.top() + 12.0), (l.width() - 24.0).max(80.0)),
            (None, None, Some(v)) => (egui::pos2(v.right() - 12.0, v.top() + chu_de::khung(44.0)), (v.width() - 24.0).max(80.0)),
            (None, None, None) => (man.right_top() + egui::vec2(-16.0, chu_de::khung(56.0)), (man.width() - 32.0).max(80.0)),
        };
        // Nền xanh lá như chữ "Phân tích xong" ở chân, trong suốt ít; chữ trắng
        let (nen, vien, mau_chu) = (Color32::from_rgba_unmultiplied(0x00, 0x80, 0x00, 215), Color32::TRANSPARENT, Color32::WHITE);
        egui::Area::new(egui::Id::unique("bao_noi_phong_to")).order(egui::Order::Tooltip).interactable(false).pivot(Align2::RIGHT_TOP).fixed_pos(goc).show(ctx, |ui| {
            egui::Frame::new()
                .fill(nen.gamma_multiply(do_ro))
                .stroke(Stroke::new(1.0, vien.gamma_multiply(do_ro)))
                .corner_radius(10.0)
                .inner_margin(Margin::symmetric(14, 6))
                .show(ui, |ui| {
                    // Chữ dài xuống dòng trong bề rộng tối đa của vùng (trừ lề khung)
                    ui.set_max_width((rong_toi_da - 28.0).max(40.0));
                    ui.add(egui::Label::new(RichText::new(chu.as_str()).color(mau_chu.gamma_multiply(do_ro)).size(chu_de::co(12.5))).wrap());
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
                let mut ds = self.ds_vb[vi as usize].trang.clone();
                self.loc_trang_theo_ho_so(&mut ds);
                if let Some(p) = dau_tien_hien(&ds) {
                    kq = (Some((ds, p)), Some(vi as usize));
                    break;
                }
                vi += buoc;
            }
            kq
        } else {
            let mut h = b.trang[k as usize].ho_so as i64 + buoc;
            let mut kq = None;
            while h >= 0 && (h as usize) < b.ho_so.len() {
                let mut ds = b.thu_tu(self.loc, Some(h as u32), self.sap);
                self.loc_trang_theo_ho_so(&mut ds);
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
            self.dem_them();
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
            // Hộp vừa đóng: ghi ngay các lần xoá đang chờ gom, rồi bỏ trạng thái dở dang của công cụ
            self.lop_chu.tat();
            if self.xg.dang_mo {
                self.xg.dong_hop();
                if self.luu_cho.take().is_some() {
                    self.luu_nhan();
                }
            }
            return;
        }
        // Hộp vừa mở: bút Xóa ghim bật sẵn, phạm vi Trang chọn — trừ khi PDF/A đang bật (chế độ chọn chữ)
        self.lop_chu.bat = cfg.xem_pdfa;
        if !self.xg.dang_mo {
            self.xg.mo_hop();
            if self.lop_chu.bat {
                self.xg.cong_cu = xoa_ghim::CongCu::Tat;
            }
        }
        let la_vb = self.tab == Tab::VanBan;
        let loc = if la_vb { Loc::TatCa } else { self.loc };
        let duyet = matches!(loc, Loc::NghiTrang | Loc::NghiXoay);
        let thuong = !duyet;
        // Ba bộ lọc Nghi có thanh gán nhãn riêng ở đáy (thay cho cụm "Gán nhãn" của nhóm thường)
        let co_thanh_hoi = duyet || loc == Loc::NghiTach;
        let mut viec: Vec<Viec> = Vec::new();
        let nhom = self.nhom();
        let xoa_bs = self.backspace_xoa(ctx);
        self.chinh_trang_hien();
        // Esc: menu / hộp hỏi đang mở thì chỉ đóng nó, không thì đóng hộp
        let esc = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        let phim = ctx.input(phim::doc);
        let Some(pt) = &mut self.phong_to else { return };
        let (Some(b), Some(k)) = (&self.bang, pt.trang()) else {
            self.phong_to = None;
            return;
        };
        let t = b.trang[k as usize];
        // Hồ sơ đang xem có vùng vẽ (lần xoá ghim hoặc vùng bảo vệ) → nút cục tẩy bật
        let co_ve_hs = !b.xoa_ghim(t.ho_so as usize).is_empty() || self.xg.bao_ve.iter().any(|v| v.ho_so == t.ho_so as usize);
        let enter_xoay = b.viec_enter_xoay(&[k]);
        let nhan_duyet = match self.chon_nghi {
            Some((kc, n)) if kc == k => n,
            _ if loc == Loc::NghiTrang => Nhan::Trang,
            // Nghi cắt: chọn sẵn Điểm cắt, Enter là cắt
            _ if loc == Loc::NghiTach => Nhan::Split,
            _ => t.nhan(),
        };
        let xem_truoc = match self.chon_nghi {
            Some((kc, n)) if kc == k && n != t.nhan() => Some(n),
            _ => None,
        };
        // Vừa áp một thay đổi (nhãn mới, chiều xoay mới): dấu tích hiện thoáng giữa vùng ảnh rồi mờ đi; thay đổi áp ngay
        // và hộp sang trang kế ngay, không chờ. Lưu lúc áp theo khung.
        let id_vua_ap = egui::Id::unique("phong_to_vua_ap_thay_doi");
        let luc_nay = ctx.input(|i| i.time);
        let vua_ap = ctx.data(|d| d.get_temp::<Option<f64>>(id_vua_ap)).flatten().filter(|t0| luc_nay - t0 < super::HIEN_DAU_TICH);
        if vua_ap.is_some() {
            ctx.request_repaint();
        }
        let loai = if loc == Loc::NghiTach && LoaiNen::tu_trang(&t) == LoaiNen::NghiCat {
            // Nền đi theo nhãn đang chọn: còn chọn Điểm cắt thì vẫn là Nghi cắt (chưa xác nhận)
            if nhan_duyet == Nhan::Split { LoaiNen::NghiCat } else { LoaiNen::tu_nhan(nhan_duyet) }
        } else {
            xem_truoc.map_or_else(|| LoaiNen::tu_trang(&t), LoaiNen::tu_nhan)
        };
        let hien = self.an.chi_so_hien(b, &pt.ds);
        let mut dong = false;
        if esc {
            if self.xg.dong_menu() {
            } else if self.hien_thi_mo {
                self.hien_thi_mo = false;
            } else {
                // Nét đang kéo dở, nhãn xem trước, bút, vùng bảo vệ đang chọn: huỷ theo khi đóng hộp
                self.chon_nghi = None;
                self.xg.keo = None;
                dong = true;
            }
        }
        if phim.but {
            self.xg.bat_tat_but();
        }
        if phim.co_but != 0 && self.xg.cong_cu == xoa_ghim::CongCu::But {
            self.xg.doi_co(phim.co_but > 0, phim.co_but_lon);
        }
        let mut lenh_xg: Vec<LenhXg> = Vec::new();
        let mut lenh_lop: Option<lop_chu_xem::LenhLop> = None;
        // Kết quả quét nền vẫn nhận khi lớp chữ đang ẩn
        self.lop_chu.nhan_ket_qua();
        // Nghi xoay: S / I / B áp ngay, C về chiều gốc. Còn lại chỉ chọn nhãn, Enter / Xong mới áp.
        // Nghi cắt: S (và phím cách) bật / tắt lựa chọn Điểm cắt — đang chọn Điểm cắt thì về Nội dung.
        let gan = |n: Nhan| match (loc, n) {
            (Loc::NghiXoay, Nhan::NoiDung) => Viec::VeGoc,
            (Loc::NghiXoay, n) => Viec::Gan(n),
            (Loc::NghiTach, Nhan::Split) if nhan_duyet == Nhan::Split => Viec::ChonNghi(Nhan::NoiDung),
            (_, n) => Viec::ChonNghi(n),
        };
        if xoa_bs || phim.xoa {
            // Đang chọn vùng bảo vệ: Delete xoá vùng đó, không xoá trang
            if self.xg.chon_bv.is_empty() {
                viec.push(if la_vb { Viec::BoKhoiVb } else { Viec::Xoa });
            } else {
                lenh_xg.push(LenhXg::XoaBaoVeChon);
            }
        }
        let buoc = if phim.trang != 0 { phim.trang } else { cuon_lat_trang(ctx) };
        if buoc != 0 {
            di_hien(pt, &hien, buoc > 0);
        }
        if phim.zoom > 0 {
            pt.nac = (pt.nac + 1).min(TY_LE.len() - 1);
        } else if phim.zoom < 0 {
            pt.nac = pt.nac.saturating_sub(1);
        }
        if let Some(n) = phim.nhan {
            viec.push(gan(n));
        }
        if phim.cach && loc == Loc::NghiTach {
            viec.push(gan(Nhan::Split));
        }
        if let (Some(lui), true) = (phim.vong, loc != Loc::NghiXoay) {
            viec.push(Viec::ChonNghi(phim::nhan_ke(nhan_duyet, lui)));
        }
        // Enter: nhóm thường (cả tab Văn bản) áp nhãn đang chọn; Nghi trắng áp nhãn duyệt; Nghi xoay xoay thử → xác nhận
        if phim.enter {
            match (loc, enter_xoay) {
                (Loc::NghiTrang, _) => viec.push(Viec::DuyetNghiTrang(nhan_duyet)),
                // Nghi cắt: áp nhãn đang chọn (mặc định Điểm cắt), sang trang nghi kế
                (Loc::NghiTach, _) => viec.push(Viec::Gan(nhan_duyet)),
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
        let mut khung_noi = Rect::NOTHING;
        let (mut ht, mut ht_mo) = (self.an, self.hien_thi_mo);
        // Xóa ghim: khối AI của trang (tính nền khi AI bật), lý do trang không sửa được, số trang đang chọn
        let (h_k, so_k) = (t.ho_so as usize, t.so);
        let ma_k = b.ma_xoa(k);
        let co_mo_hinh = crate::chuc_nang::xoa_ghim::core::mo_hinh::co_san();
        let ai_chan: std::sync::Arc<Vec<VungBaoVe>> = match (&self.ai_trang, self.xg.ai && co_mo_hinh) {
            (Some(a), true) => {
                a.yeu(h_k, so_k as usize);
                a.lay(h_k, so_k as usize).unwrap_or_default()
            }
            _ => Default::default(),
        };
        let ly_do_k: Option<String> = self.anh_sua.as_ref().filter(|_| ma_k != 0).map(|a| a.ly_do(k, ma_k).join("; ")).filter(|s| !s.is_empty());
        let so_chon = {
            let chon = if la_vb { &self.chon_vb } else { &self.chon };
            let mut ds_chon = chon.theo_thu_tu(&pt.ds);
            if !ds_chon.contains(&k) {
                ds_chon.push(k);
            }
            ds_chon.len()
        };
        let hep = ctx.content_rect().width() <= ve_xoa_ghim::MAN_HEP;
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
                ve_xoa_ghim::ve_nhom(ui, ctx, &mut self.xg, &DauVaoNhom { so_chon, co_ve_ho_so: co_ve_hs, hep, co_mo_hinh }, &mut lenh_xg);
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
                    ui.add_space(8.0);
                    let goi_y = "Lớp chữ: hiện khung các dòng chữ của trang (lớp chữ có sẵn, không có thì quét bằng mô hình tiếng Việt); bấm / kéo chọn dòng, Ctrl/Cmd+C chép";
                    if ui.add(egui::Button::selectable(self.lop_chu.bat, "PDF/A")).on_hover_text(goi_y).clicked() {
                        // Bật / tắt cho mọi trang, mọi file; lưu vào cấu hình
                        if self.lop_chu.bat {
                            self.lop_chu.tat();
                        } else {
                            // Chế độ chọn chữ: bỏ công cụ Xóa ghim đang cầm
                            self.lop_chu.bat = true;
                            self.xg.cong_cu = xoa_ghim::CongCu::Tat;
                            self.xg.keo = None;
                        }
                        cfg.xem_pdfa = self.lop_chu.bat;
                        let _ = crate::chung::cau_hinh::ghi(cfg);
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
            // Bộ lọc Nghi: thanh gán nhãn nằm ở đáy hộp như các nhóm khác. Nó vẽ sau vùng ảnh nên chiều cao lấy từ khung
            // trước (khung đầu lệch nhẹ, khung sau đúng).
            let id_cao_hoi = egui::Id::unique("phong_to_cao_thanh_hoi");
            let cao_hoi = if co_thanh_hoi { ctx.data(|d| d.get_temp::<f32>(id_cao_hoi)).unwrap_or(chu_de::khung(38.0)) } else { 0.0 };
            let cao_vung = cao_hop - chu_de::khung(50.0) - cao_hoi - chu_de::khung(CAO_DAY);
            ui.horizontal_top(|ui| {
                if let Some(i) = cot_anh_nho::ve(
                    ui,
                    cot_anh_nho::DauVao { ctx, b, ten_hien: &self.ten_hien, ds: &pt.ds, hien: &hien, i_dang: pt.i, cao: cao_vung, cuon: std::mem::take(&mut pt.cuon_cot) },
                    &mut self.anh,
                    &mut self.yeu_cau_anh,
                    &mut self.anh_sua,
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
                    // Vùng ảnh cho con lăn lật trang ở khung sau
                    ctx.data_mut(|d| d.insert_temp(egui::Id::unique(ID_VUNG_CUON), vung_nen));
                    let bac = bac_cho(px);
                    // Ảnh lớn của trang đang xem lên đầu hàng đợi; ±2 trang lân cận (theo hướng duyệt) xếp sau cùng
                    let dau_hang = self.yeu_cau_anh.len();
                    let at = lay_anh(&mut self.anh, &mut self.yeu_cau_anh, &mut self.anh_sua, b, k, bac, UU_TIEN_DANG_XEM);
                    let hien_nay: Vec<YeuCau> = self.yeu_cau_anh.drain(dau_hang..).collect();
                    self.yeu_cau_anh.splice(0..0, hien_nay);
                    if let Some(vt) = hien.iter().position(|&j| j == pt.i) {
                        let huong: i64 = if self.xg.huong < 0 { -1 } else { 1 };
                        for d in [huong, 2 * huong, -huong] {
                            let Some(&j) = usize::try_from(vt as i64 + d).ok().and_then(|x| hien.get(x)) else { continue };
                            let kn = pt.ds[j];
                            let tn = &b.trang[kn as usize];
                            let (wn, hn) = if tn.sua.goc % 180 == 90 { (tn.cao, tn.rong) } else { (tn.rong, tn.cao) };
                            let px_n = (if tn.sua.goc % 180 == 90 { cao_100 * k_ty } else { cao_100 * wn / hn.max(1.0) * k_ty }) * ctx.pixels_per_point();
                            let _ = lay_anh(&mut self.anh, &mut self.yeu_cau_anh, &mut self.anh_sua, b, kn, bac_cho(px_n), UU_TIEN_LAN_CAN);
                        }
                    }
                    if !at.cu {
                        if let Some((kt, t0)) = self.xg.tha_luc {
                            if kt == k {
                                self.xg.do_tha_in_ms = Some(t0.elapsed().as_secs_f32() * 1000.0);
                                self.xg.tha_luc = None;
                            }
                        }
                    }
                    if at.tex.is_some() {
                        if let Some(t0) = self.xg.mo_luc.take() {
                            self.xg.do_mo_ms = Some(t0.elapsed().as_secs_f32() * 1000.0);
                        }
                    }
                    let tex = at.tex.clone();
                    // Chuyển trang: ảnh mới trượt nhẹ + mờ vào theo hướng đi, ảnh cũ mờ ra (không chặn thao tác)
                    let p_chuyen = ctx.animate_value_with_time(egui::Id::NULL.with(("phong_to_chuyen", self.xg.so_chuyen)), 1.0, TG_CHUYEN);
                    let dang_chuyen = p_chuyen < 0.999;
                    let e_chuyen = 1.0 - (1.0 - p_chuyen).powi(2);
                    let anh_cu = if dang_chuyen { self.xg.anh_cu.clone() } else { None };
                    if dang_chuyen {
                        ctx.request_repaint();
                    } else {
                        self.xg.anh_cu = None;
                    }
                    let lech = if self.xg.huong < 0 { -LECH_CHUYEN } else { LECH_CHUYEN };
                    let (lech_moi, lech_cu) = if dang_chuyen { (lech * (1.0 - e_chuyen), -lech * e_chuyen) } else { (0.0, 0.0) };
                    egui::ScrollArea::both().id_salt("phong_to_cuon").scroll_source(egui::containers::scroll_area::ScrollSource { mouse_wheel: ctx.input(|i| i.modifiers.alt), ..Default::default() }).max_height(cao_100).min_scrolled_height(cao_100).auto_shrink([false, false]).show(ui, |ui| {
                        let rong_vung = ui.available_width().max(kich.x);
                        let (vung, _) = ui.allocate_exact_size(egui::vec2(rong_vung, kich.y.max(cao_100)), egui::Sense::hover());
                        let hop = Rect::from_center_size(vung.center(), kich).translate(egui::vec2(lech_moi, 0.0));
                        if let Some(cu) = &anh_cu {
                            let hop_cu = Rect::from_center_size(vung.center(), cu.kich).translate(egui::vec2(lech_cu, 0.0));
                            anh_nho::ve_xoay_mau(ui.painter(), hop_cu, &cu.tex, cu.goc, Color32::from_white_alpha((255.0 * (1.0 - e_chuyen)) as u8));
                        }
                        let anh = match &tex {
                            Some(tex) if dang_chuyen => anh_nho::ve_xoay_mau(ui.painter(), hop, tex, t.sua.goc, Color32::from_white_alpha((255.0 * e_chuyen) as u8)),
                            Some(tex) => anh_nho::ve_xoay(ui.painter(), hop, tex, t.sua.goc),
                            None => {
                                ui.painter().rect_filled(hop, 0.0, Color32::from_gray(225));
                                ui.painter().text(hop.center(), Align2::CENTER_CENTER, "Đang tải…", egui::FontId::proportional(chu_de::co(13.0)), CHU_PHU);
                                hop
                            }
                        };
                        // Viền theo nhãn thật như ô lưới: nét liền 1 px, cùng màu (mọi loại trang)
                        let p = ui.painter();
                        let (mau_vien, _) = super::vien_trang(&t);
                        p.rect_stroke(anh, 0.0, Stroke::new(1.0, mau_vien), StrokeKind::Outside);
                        // Vừa áp thay đổi cho trang trước: dấu tích thoáng hiện giữa vùng ảnh rồi mờ đi
                        if let Some(t0) = vua_ap {
                            super::ve_dau_tich(p, anh.center(), 38.0, ((luc_nay - t0) / super::HIEN_DAU_TICH) as f32);
                        }
                        ve_dau_xoa(p, anh, &at);
                        // Đang cầm công cụ Xóa ghim: lớp chữ tạm ẩn (PDF/A vẫn bật), bỏ công cụ là hiện lại
                        let hien_lop = self.lop_chu.bat && self.xg.cong_cu == xoa_ghim::CongCu::Tat;
                        let pdf_k = if hien_lop { self.phien.as_ref().and_then(|p| p.duong_dan_pdf().get(t.ho_so as usize).cloned()) } else { None };
                        if let Some(pdf) = pdf_k {
                            let ca_file = || b.trang.iter().filter(|x| x.ho_so == t.ho_so).map(|x| (pdf.clone(), x.so, x.sua.goc)).collect();
                            lenh_lop = self.lop_chu.ve(ui, anh, (pdf.clone(), t.so, t.sua.goc), ca_file);
                        } else {
                            ve_xoa_ghim::ve_lop(ui, &mut self.xg, DauVaoLop { b, k, anh, goc: t.sua.goc, rong_pt: t.rong, cu: at.cu, ly_do: ly_do_k.clone(), ai_chan: &ai_chan }, &mut lenh_xg);
                        }
                    });
                    self.xg.anh_hien = tex.map(|tex| xoa_ghim::AnhChuyen { tex, goc: t.sua.goc, kich });
                });
            });
            if co_thanh_hoi {
                let tren = ui.cursor().top();
                ManTach::thanh_hoi_cua(ui, b, &self.ten_hien, loc, &[k], nhan_duyet, true, &mut viec);
                let cao = ui.cursor().top() - tren;
                if (cao - cao_hoi).abs() > 0.5 {
                    ctx.data_mut(|d| d.insert_temp(id_cao_hoi, cao));
                    ctx.request_repaint();
                }
            }
            // Dải đáy 1 dòng, chữ thường, căn giữa dọc
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.set_min_height(chu_de::khung(CAO_DAY - 8.0));
                let vi_tri = hien.iter().position(|&j| j == pt.i).map_or(0, |p| p + 1);
                ui.label(RichText::new(chu_dang_xem(vi_tri, hien.len())).size(chu_de::co(12.5)));
                if thuong && !co_thanh_hoi {
                    // "Gán nhãn: …" căn giữa dải đáy; thứ tự nút trùng vòng Tab (Nội dung → Trắng → Index → Split), rồi Xong.
                    // Bề rộng cụm lấy từ khung trước để đặt giữa (khung đầu lệch nhẹ, khung sau đúng).
                    let id_rong = egui::Id::unique("phong_to_hang_gan_nhan_rong");
                    let rong = ctx.data(|d| d.get_temp::<f32>(id_rong)).unwrap_or(420.0);
                    let hang = ui.max_rect();
                    let x0 = (hang.center().x - rong / 2.0).max(ui.cursor().left() + 12.0);
                    let o = Rect::from_min_max(egui::pos2(x0, hang.top()), egui::pos2(hang.right(), hang.bottom()));
                    let cum = ui.scope_builder(egui::UiBuilder::new().max_rect(o).layout(egui::Layout::left_to_right(Align::Center)), |ui| {
                        ui.label(RichText::new("Gán nhãn:").color(CHU_PHU));
                        for (i, (n, chu)) in [(Nhan::NoiDung, "Nội dung (C)"), (Nhan::Trang, "Trắng (B)"), (Nhan::Index, "Index (I)"), (Nhan::Split, "Split (S)")].into_iter().enumerate() {
                            if i > 0 {
                                ui.label(RichText::new("·").color(CHU_PHU));
                            }
                            let chon = nhan_duyet == n;
                            // Nút đang chọn: nền xanh lá đặc, chữ trắng cho nổi
                            let nut = if chon { egui::Button::new(RichText::new(chu).color(Color32::WHITE)).fill(chu_de::XANH_LA) } else { egui::Button::new(chu) };
                            if ui.add(nut).on_hover_text("Tab hoặc Shift+Tab để chuyển, Enter để xác nhận (phím tắt: C B I S)").clicked() {
                                viec.push(Viec::ChonNghi(n));
                            }
                        }
                        ui.add_space(6.0);
                        if ui.add(egui::Button::new("Xong (Enter)")).on_hover_text("Tab hoặc Shift+Tab để chuyển, Enter để xác nhận").clicked() {
                            viec.push(Viec::ApNhanHop(nhan_duyet));
                        }
                    });
                    let w = cum.response.rect.width();
                    if (w - rong).abs() > 0.5 {
                        ctx.data_mut(|d| d.insert_temp(id_rong, w));
                        ctx.request_repaint();
                    }
                }
            });
            giu_tieu_diem(ctx, sink);
            khung_noi = ui.min_rect();
        });
        self.khung_phong_to = Some(khung_noi);
        if let (Some(i), Some(pt)) = (bam_cot_ngoai, &mut self.phong_to) {
            pt.i = i;
            pt.cuon_cot = true;
        }
        // Tick Hiển thị trong hộp ghi vào trạng thái ẩn dùng chung với lưới (lưới tự lọc lại ở khung sau)
        self.an = ht;
        self.hien_thi_mo = ht_mo;
        if dong || ph.should_close() {
            self.phong_to = None;
            self.xg.dong_hop();
            if self.luu_cho.take().is_some() {
                self.luu_nhan();
            }
            ctx.memory_mut(|m| m.surrender_focus(sink));
            return;
        }
        if let Some(lop_chu_xem::LenhLop::DaChep(n)) = lenh_lop {
            self.bao_thay_doi(format!("Đã chép {n} dòng chữ"));
        }
        for l in lenh_xg {
            self.ap_lenh_xg(l, k, cfg);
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
            // Việc xác nhận có làm đổi giá trị của trang không (đổi thì hiện thoáng dấu tích)
            let doi = match v {
                Viec::Gan(n) => loc == Loc::NghiTach && !la_vb && n != Nhan::NoiDung,
                Viec::DuyetNghiTrang(n) | Viec::ApNhanHop(n) => n != t.nhan(),
                Viec::XacNhanXoay => t.da_chinh(),
                _ => false,
            };
            if doi {
                ctx.data_mut(|d| d.insert_temp(id_vua_ap, Some(luc_nay)));
                ctx.request_repaint();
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
            if !la_vb && ((loc == Loc::NghiTrang && matches!(v, Viec::DuyetNghiTrang(_))) || (loc == Loc::NghiXoay && matches!(v, Viec::XacNhanXoay)) || (loc == Loc::NghiTach && matches!(v, Viec::Gan(_)))) {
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
                // Lớp phủ tạm của lần xoá vừa gỡ / làm lại không còn đúng: bỏ, ảnh cũ + "đang cập nhật" tới khi ảnh đúng về
                self.xg.phu_tam.clear();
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
        // Hướng duyệt gần nhất (cho prefetch)
        if let Some(pt) = &self.phong_to {
            if pt.i != self.xg.i_truoc {
                self.xg.huong = if pt.i > self.xg.i_truoc { 1 } else { -1 };
                self.xg.i_truoc = pt.i;
                // Bắt đầu hiệu ứng chuyển trang: giá trị chuyển động của lượt mới khởi từ 0, khung sau chạy tới 1
                self.xg.so_chuyen = self.xg.so_chuyen.wrapping_add(1);
                ctx.animate_value_with_time(egui::Id::NULL.with(("phong_to_chuyen", self.xg.so_chuyen)), 0.0, TG_CHUYEN);
                self.xg.anh_cu = self.xg.anh_hien.take();
                ctx.request_repaint();
            }
        }
        if self.phong_to.is_none() {
            ctx.memory_mut(|m| m.surrender_focus(sink));
        }
    }

    /// Áp việc của nhóm Xóa ghim cho trang `k` đang xem: thả chuột → lần xoá (phạm vi lúc thả, vùng bảo vệ + khối AI chụp
    /// lúc này) vào bảng trang thành 1 bước hoàn tác; vẽ / xoá vùng bảo vệ; bỏ lần xoá của trang.
    fn ap_lenh_xg(&mut self, lenh: LenhXg, k: u32, cfg: &CauHinh) {
        let nhom = self.nhom();
        let la_vb = self.tab == Tab::VanBan;
        let (Some(pt), Some(b)) = (&self.phong_to, &self.bang) else { return };
        let (h, so) = (b.trang[k as usize].ho_so as usize, b.trang[k as usize].so);
        let ten_k = format!("{}.{}", self.ten_hien[h], b.vi_tri_trang(k));
        // Trang đang hiện (đã bỏ trang ẩn theo Hiển thị) và trang đang chọn
        let hien: Vec<u32> = self.an.chi_so_hien(b, &pt.ds).iter().map(|&j| pt.ds[j]).collect();
        let chon: Vec<u32> = if la_vb { self.chon_vb.theo_thu_tu(&pt.ds) } else { self.chon.theo_thu_tu(&pt.ds) };
        let tap = xoa_ghim::tap_theo_pham_vi(self.xg.pham, b, &hien, &chon, k);
        match lenh {
            LenhXg::Xoa(hinh) => {
                let ai: Vec<VungBaoVe> = match (&self.ai_trang, self.xg.ai && crate::chuc_nang::xoa_ghim::core::mo_hinh::co_san()) {
                    (Some(a), true) => a.lay_hoac_tinh(h, so as usize).to_vec(),
                    _ => Vec::new(),
                };
                let lan = xoa_ghim::dung_lan_xoa(&hinh, &tap, &self.xg.bao_ve, &ai, (h, so), self.xg.nen_trang);
                if lan.is_empty() {
                    self.bao = Some(("Phạm vi đã chọn không có trang nào đang hiện — chưa xoá gì".to_string(), Instant::now()));
                    return;
                }
                let ap_vao_k = lan.iter().any(|(hh, l)| *hh == h && l.trang.ap_dung(so));
                let phu = xoa_ghim::hinh_phu(&hinh, self.xg.be_day);
                let nen_trang = self.xg.nen_trang;
                let Some(b) = self.bang.as_mut() else { return };
                if b.them_xoa_ghim_nhieu(nhom, &lan, &[k]) == 0 {
                    return;
                }
                self.dem_them();
                let so_trang = tap.len();
                self.bao_thay_doi(if so_trang > 1 { format!("Đã xoá ghim {so_trang} trang (đang xem {ten_k})") } else { format!("Đã xoá ghim {ten_k}") });
                if let (true, Some(hinh)) = (ap_vao_k, phu) {
                    self.xg.phu_tam.entry(k).or_default().push(xoa_ghim::PhuTam { hinh, nen_trang });
                    self.xg.tha_luc = Some((k, Instant::now()));
                }
                if cfg.luu_nhan == LuuNhan::TuDong {
                    self.luu_cho = Some(Instant::now());
                }
            }
            LenhXg::BaoVe(x, y, rong, cao) => {
                let mut ids = Vec::new();
                for (hh, t) in tap {
                    let id = self.xg.cap_id();
                    ids.push(id);
                    self.xg.bao_ve.push(xoa_ghim::VungBv { id, ho_so: hh, trang: t, x, y, rong, cao });
                }
                self.xg.chon_bv = ids;
            }
            LenhXg::XoaBaoVeChon => {
                self.xg.xoa_bao_ve_chon();
            }
            LenhXg::XoaVeHoSo => {
                // Xoá hết vùng vẽ của hồ sơ đang mở: mọi lần xoá ghim (vùng xoá, nét bút) + vùng bảo vệ — 1 bước hoàn tác
                let Some(b) = self.bang.as_mut() else { return };
                let co_bv = self.xg.bao_ve.iter().any(|v| v.ho_so == h);
                let bo_lan = b.sua_xoa_ghim_h(nhom, "xoá hết vùng vẽ của hồ sơ", &[h], &[k], |_, d| d.clear()) > 0;
                if bo_lan || co_bv {
                    self.xg.bao_ve.retain(|v| v.ho_so != h);
                    self.xg.chon_bv.clear();
                    self.xg.phu_tam.clear();
                    self.dem_them();
                    self.bao_thay_doi(format!("Đã xoá hết vùng vẽ của hồ sơ {}", self.ten_hien[h]));
                    if cfg.luu_nhan == LuuNhan::TuDong {
                        self.luu_cho = Some(Instant::now());
                    }
                }
            }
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
            // Rộng cố định vừa phải: dòng căn phải số trang không kéo khung giãn theo cả màn hình
            ui.set_width(190.0);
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
