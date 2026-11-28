//! Bộ lọc trang **Nghi trắng / Nghi xoay** của màn Xóa ghim và Scan hướng.
//!
//! - Nút **Scan hướng** (thanh công cụ) chạy `quet::PhienQuet` ở nền; hộp tiến độ "Đang quét hướng trang…" (file i/N ·
//!   trang j, số trang nghi, dùng lại từ bộ nhớ, Dừng); xong thì tự chuyển sang bộ lọc Nghi đầu tiên còn trang.
//! - Tab lọc ở đầu trái tiêu đề Gốc (rộng đúng cột trang thu nhỏ): "Tất cả (x/y)" · "Nghi trắng (N)" · "Nghi xoay (N)".
//!   Hai mục Nghi mờ khi chưa file đã tick nào được Scan hướng ở Xóa ghim.
//! - Bộ lọc Nghi thay Gốc | Đích bằng lưới các trang còn cờ của mọi file đã tick, kèm thanh hỏi duyệt như Tách:
//!   Nghi trắng chọn nhãn (B Trắng · C Nội dung, mặc định Trắng) rồi Xong / Enter; Nghi xoay 1. Xoay thử → 2. Đúng rồi,
//!   tiếp (R xoay tay · C về như cũ). Quyết định ghi vào kho (`DUYET_FILE`, thao tác xoay riêng của file) và có lịch
//!   sử hoàn tác riêng (Ctrl+Z) trong bộ lọc.
//! - Bấm đúp (tự nhận) / ⤢ / Space mở hộp phóng to (`phong_to.rs`).
//!
//! Dữ liệu Nghi đọc ở luồng nền (`lo::doc_nghi_chi_tiet`) rồi giữ trong bộ nhớ; mỗi quyết định cập nhật bộ nhớ ngay,
//! ghi kho, rồi để luồng nền xác nhận lại.

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, Pos2, Rect, Sense, Stroke, StrokeKind};

use super::hop::{chan_xg, chu_tieu_de, hop_xg, nut_hop, CAO_TIEU_DE_HOP};
use super::loc_trang::{BoLoc, MucNghi};
use super::luoi_trang::tach_khoa;
use super::viec_luoi::ViecLuoi;
use super::thiet_ke as tk;
use super::widget::{font, font_dam};
use super::ManXoaGhim;
use crate::chuc_nang::xoa_ghim::loi::kho::NhanDuyet;
use crate::chuc_nang::xoa_ghim::loi::lo;
use crate::chuc_nang::xoa_ghim::loi::quet::{FileQuet, GiaiDoan, PhienQuet, TienDo};
use crate::chuc_nang::xoa_ghim::loi::thao_tac::{giai_trang, LoaiThaoTac};
use crate::chuc_nang::xoa_ghim::loi::vung::ApTrang;
use crate::chuc_nang::xoa_ghim::loi::kho as kho_xg;
use crate::chung::kho::Id;
use crate::giao_dien::anh_nho::{AnhNho, YeuCau};
use crate::giao_dien::bo_chon::BoChon;
use crate::giao_dien::chu_de::{CHU, CHU_PHU, NEN_TAB_CHON, VIEN_TAB_CHON};
use crate::giao_dien::dinh_dang::so_nguyen;

/// Nút − + cỡ ảnh (`.ibtn.sm`).
const NEN_NUT_SM: Color32 = Color32::from_rgb(0xF6, 0xF7, 0xF8);
const NEN_NUT_SM_HOVER: Color32 = Color32::from_rgb(0xE9, 0xEC, 0xEF);
const VIEN_NUT_SM: Color32 = Color32::from_rgb(0xC9, 0xCC, 0xD1);
/// Chữ mục menu tắt (`.dit:disabled`).
const MAU_MUC_TAT: Color32 = Color32::from_rgb(0xA3, 0xA8, 0xAE);
/// Hộp Scan hướng: tiêu đề khi chạy; nền tiêu đề khi xong; thanh tiến độ (nền, chạy, xong).
const TIEU_DE_QUET: &str = "Scan hướng: đang phân tích trang (hướng, trang trắng)…";
const NEN_QUET_XONG: Color32 = Color32::from_rgb(0xF0, 0xFD, 0xF4);
const NEN_TIEN_DO: Color32 = Color32::from_rgb(0xE5, 0xE7, 0xEB);
const XANH_TIEN_DO: Color32 = Color32::from_rgb(0x0D, 0x94, 0x88);
const XANH_TIEN_DO_XONG: Color32 = Color32::from_rgb(0x16, 0xA3, 0x4A);
/// "Không còn trang …" khi lưới trống; tiêu đề "Xong" của hộp Scan hướng.
pub(super) const XANH_XONG: Color32 = Color32::from_rgb(0x15, 0x80, 0x3D);
pub(super) const CO_ANH_MIN: f32 = 120.0;
pub(super) const CO_ANH_MAX: f32 = 360.0;
pub(super) const BUOC_CO_ANH: f32 = 20.0;
/// Quét đang chạy: đọc lại dữ liệu Nghi chừng này một lần để số trang nghi cập nhật.
const NHIP_DOC_KHI_QUET: Duration = Duration::from_millis(700);
/// Bấm đúp: 2 lần nhấn trái trên cùng 1 đối tượng trong chừng này và không lệch quá `DUNG_SAI_BAM_DUP` điểm.
const THOI_BAM_DUP: f64 = 0.4;
const DUNG_SAI_BAM_DUP: f32 = 6.0;


/// Đối tượng của 1 lần nhấn (để nhận bấm đúp: 2 lần nhấn liên tiếp phải trùng đối tượng).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum MucBam {
    /// Ô lưới Nghi (khoá trang).
    O(u32),
    /// Ảnh nhỏ ở cột trang thu nhỏ (khoá trang).
    Nho(u32),
    /// Trang ở khung Gốc (khoá trang).
    Goc(u32),
}

/// Nhận bấm đúp **tự tính**: egui chỉ báo `double_clicked` khi 2 lần nhấn rơi vào cùng 1 widget, mà lần nhấn đầu đã làm
/// màn vẽ lại (chọn trang / ô) nên lần 2 mất widget. Ở đây: 2 lần nhấn trái không phím phụ, cùng đối tượng, trong
/// `THOI_BAM_DUP` giây và `DUNG_SAI_BAM_DUP` điểm.
#[derive(Debug, Default)]
pub(super) struct BamDup {
    cuoi: Option<(f64, Pos2, MucBam)>,
}

impl BamDup {
    /// Gọi khi vừa nhấn chuột trái trên `muc`; `true` khi đây là lần nhấn thứ 2 của 1 cú bấm đúp.
    pub fn bam(&mut self, ctx: &egui::Context, muc: MucBam) -> bool {
        let (luc, vi_tri, phu) = ctx.input(|i| (i.time, i.pointer.interact_pos(), i.modifiers));
        let Some(vi_tri) = vi_tri else { return false };
        if phu.alt || phu.ctrl || phu.shift || phu.command || phu.mac_cmd {
            self.cuoi = None;
            return false;
        }
        if let Some((t0, p0, m0)) = self.cuoi {
            if m0 == muc && luc - t0 <= THOI_BAM_DUP && p0.distance(vi_tri) <= DUNG_SAI_BAM_DUP {
                self.cuoi = None;
                return true;
            }
        }
        self.cuoi = Some((luc, vi_tri, muc));
        false
    }
}


/// Hộp tiến độ Scan hướng.
pub(super) struct HopQuet {
    phien: PhienQuet,
    bat_dau: Instant,
    tien: TienDo,
    /// Chỉ số file (trong `ds`) đưa vào quét, theo thứ tự.
    vao: Vec<usize>,
    /// Quét đã kết thúc (xong / dừng) và đang chờ đọc lại dữ liệu Nghi lần cuối.
    cho_doc: bool,
    /// Đã có dữ liệu cuối: hiện "Xong: …".
    ket_thuc: Option<Duration>,
    lan_doc: Instant,
    da_quet_lan_doc: usize,
}

/// Kết quả chuẩn bị quét ở luồng nền: chỉ số file (trong `ds`) đã tick, cặp (nguồn, đích) tương ứng, id nội dung.
type ChuanBiQuet = (Vec<usize>, Vec<(PathBuf, PathBuf)>, Vec<Option<Id>>);

/// Trạng thái lưới Nghi, hộp tiến độ Scan hướng của màn (dữ liệu nhãn nằm ở `LocTrangXg`).
pub(super) struct LocNghi {
    pub(super) chon: BoChon,
    pub(super) keo_tu: Option<Pos2>,
    pub(super) so_cot: usize,
    pub(super) so_hang_nhin: usize,
    pub co_anh: f32,
    pub(super) cuon_toi: Option<u32>,
    pub(super) chon_nhan: NhanDuyet,
    pub(super) anh: Option<AnhNho>,
    pub(super) anh_so_file: usize,
    pub(super) cho_yeu_cau: Vec<YeuCau>,
    pub(super) quet: Option<HopQuet>,
    /// Đang đọc id nội dung các file đã tick ở luồng nền trước khi bắt đầu quét: (chỉ số file, cặp việc, id).
    pub(super) cho_quet: Option<Receiver<ChuanBiQuet>>,
    pub bam_dup: BamDup,
    /// Hộp "AI layout" báo cần tải mô hình đang mở.
    pub hop_ai: bool,
    /// Ô lưới đang thấy trên màn ở khung hình vừa vẽ (khoá trang, ô).
    pub o_man: Vec<(u32, Rect)>,
    /// Số ô lưới thiếu ảnh (phải xin render) ở khung hình vừa vẽ; chỉ test đọc.
    #[cfg(test)]
    pub so_yeu_cau_cuoi: usize,
    /// Bậc ảnh lưới dùng ở khung vừa vẽ; chỉ test đọc.
    #[cfg(test)]
    pub bac_cuoi: u8,
}

impl Default for LocNghi {
    fn default() -> Self {
        LocNghi {
            chon: BoChon::default(),
            keo_tu: None,
            so_cot: 1,
            so_hang_nhin: 1,
            co_anh: 200.0,
            cuon_toi: None,
            chon_nhan: NhanDuyet::Trang,
            anh: None,
            anh_so_file: 0,
            cho_yeu_cau: Vec::new(),
            #[cfg(test)]
            so_yeu_cau_cuoi: 0,
            #[cfg(test)]
            bac_cuoi: 0,
            quet: None,
            cho_quet: None,
            bam_dup: BamDup::default(),
            hop_ai: false,
            o_man: Vec::new(),
        }
    }
}

impl LocNghi {
    /// Phiên quét đã kết thúc, dữ liệu cuối đã đọc và hộp đang báo "Xong: …" / "Đã dừng …".
    #[cfg(test)]
    pub fn quet_xong(&self) -> bool {
        self.quet.as_ref().is_some_and(|q| q.ket_thuc.is_some())
    }

    pub fn dang_quet(&self) -> bool {
        self.quet.is_some() || self.cho_quet.is_some()
    }

    /// Chọn trang đầu tiên còn cờ sau trang `sau` trong danh sách cũ `truoc` (không có thì trang đầu danh sách `moi`).
    pub(super) fn chon_ke(&mut self, moi: &[u32], truoc: &[u32], sau: &[u32]) -> Option<u32> {
        let cuoi = sau.iter().filter_map(|k| truoc.iter().position(|x| x == k)).max();
        let ke = cuoi.and_then(|c| truoc[c + 1..].iter().copied().find(|k| moi.contains(k))).or_else(|| moi.first().copied());
        if let Some(k) = ke {
            self.chon.chon_rieng(k);
            self.cuon_toi = Some(k);
        } else {
            self.chon.bo_het();
        }
        self.chon_nhan = NhanDuyet::Trang;
        ke
    }

    /// Mượn bộ ảnh nhỏ ra ngoài lúc vẽ (trả lại bằng `tra_anh`).
    pub fn lay_anh(&mut self) -> Option<AnhNho> {
        self.anh.take()
    }

    pub fn tra_anh(&mut self, a: Option<AnhNho>) {
        self.anh = a;
    }

    /// Yêu cầu ảnh của hộp phóng to đi trước yêu cầu của lưới.
    pub fn them_yeu_cau_dau(&mut self, y: Vec<YeuCau>) {
        self.cho_yeu_cau.splice(0..0, y);
    }
}

/// Đặt tên trang như Tách: "HS_002.2" (tên file không đuôi + số trang từ 1).
fn ten_trang(duong_dan: &std::path::Path, trang: u32) -> String {
    format!("{}.{}", duong_dan.file_stem().map_or(String::new(), |t| t.to_string_lossy().into_owned()), trang + 1)
}

impl ManXoaGhim {
    pub(super) fn ten_trang_nghi(&self, vao: usize, trang: u32) -> String {
        self.ds.get(vao).map_or_else(String::new, |(n, _)| ten_trang(n, trang))
    }

    /// Góc xoay (0 / 90 / 180 / 270) đang áp cho trang: chung của thư mục + riêng của file.
    pub(super) fn xoay_hien(&self, vao: usize, trang: u32) -> u16 {
        giai_trang(&[], &[], &self.bo.tm.thao_tac, self.thao_tac_rieng_hien(vao), trang, None).xoay
    }

    /// Trang đã xoay thử / xoay tay riêng (có thao tác xoay riêng của trang) → bước "Xoay thử" đã làm.
    pub(super) fn da_chinh(&self, vao: usize, trang: u32) -> bool {
        self.thao_tac_rieng_hien(vao).iter().any(|t| t.loai == LoaiThaoTac::Xoay && t.ap_trang == ApTrang::MotTrang(trang))
    }

    /// Các trang bộ lọc đang duyệt: trang của hộp phóng to khi `trong_hop`, không thì các trang đang chọn (không chọn
    /// gì thì trang tiêu điểm).
    pub(super) fn muc_dang_duyet(&self, trong_hop: bool) -> Vec<MucNghi> {
        let (l, n) = (&self.loc_nghi, &self.loc_nhan);
        if !n.dang_luoi() {
            return Vec::new();
        }
        if trong_hop {
            return self.phong_to.as_ref().and_then(|p| n.muc(p.k)).copied().into_iter().collect();
        }
        let mut ks = l.chon.theo_thu_tu(n.thu_tu());
        if ks.is_empty() {
            ks.extend(l.chon.tieu_diem.filter(|k| n.thu_tu().contains(k)));
        }
        ks.iter().filter_map(|&k| n.muc(k)).copied().collect()
    }

    /// Dựng lại danh sách lưới từ bảng nhãn; giữ phần chọn còn hiện, chưa chọn gì thì chọn trang đầu.
    pub(super) fn lam_moi_ds(&mut self) {
        self.loc_nhan.xay_ds(&self.chon_chay);
        let l = &mut self.loc_nghi;
        let thu_tu = self.loc_nhan.thu_tu();
        l.chon.giu_trong(thu_tu);
        if self.loc_nhan.loc != BoLoc::TatCa && l.chon.so_luong() == 0 {
            if let Some(&k) = thu_tu.first() {
                l.chon.chon_rieng(k);
                l.cuon_toi = Some(k);
            }
        }
    }

    // ---------------------------------------------------------------- dữ liệu

    /// Mỗi khung hình: nhận dữ liệu nhãn từ luồng nền, theo dõi phiên quét, nhận yêu cầu duyệt từ hộp "Chưa thực hiện
    /// được".
    pub(super) fn cap_nhat_nghi(&mut self, ctx: &egui::Context) {
        if self.cap_nhat_nhan(ctx) {
            self.sau_nap_du_lieu();
        }
        self.nhan_chuan_bi_quet(ctx);
        self.theo_doi_quet(ctx);
        if let Some(y) = self.yeu_cau_duyet.take() {
            use super::hop_thuc_hien::YeuCauDuyet;
            self.dat_loc(match y {
                YeuCauDuyet::NghiTrang => BoLoc::NghiTrang,
                YeuCauDuyet::NghiXoay => BoLoc::NghiXoay,
            });
        }
    }

    /// Sau mỗi lượt nạp dữ liệu: quét vừa xong và dữ liệu cuối đã về thì báo "Xong: …" và tự chuyển sang bộ lọc Nghi đầu
    /// tiên còn trang (Nghi trắng trước); không còn file nào đã quét thì về Tất cả.
    fn sau_nap_du_lieu(&mut self) {
        let (n_trang, n_xoay) = self.loc_nhan.dem();
        let chuyen = self.loc_nghi.quet.as_mut().filter(|q| q.cho_doc).map(|q| {
            q.cho_doc = false;
            q.ket_thuc = Some(q.bat_dau.elapsed());
        });
        if chuyen.is_some() {
            let loc = if n_trang > 0 { BoLoc::NghiTrang } else if n_xoay > 0 { BoLoc::NghiXoay } else { BoLoc::TatCa };
            self.dat_loc(loc);
        } else if self.loc_nhan.mat_du_lieu_nghi() {
            self.loc_nhan.loc = BoLoc::TatCa;
        }
    }

    /// Đổi bộ lọc trang. Rời bộ lọc Nghi: file / trang tiêu điểm của lưới thành file / trang đang xem. Đổi ngưỡng phân
    /// tích từ lần đọc trước thì đọc lại.
    pub(super) fn dat_loc(&mut self, loc: BoLoc) {
        if self.loc_nhan.loc == loc {
            return;
        }
        self.phong_to = None;
        if loc == BoLoc::TatCa {
            if let Some((vao, trang)) = self.loc_nghi.chon.tieu_diem.map(tach_khoa).filter(|(v, _)| *v < self.ds.len()) {
                self.chon_file(vao);
                self.trang = trang;
                self.cuon_toi = Some(trang);
            }
        }
        self.loc_nhan.loc = loc;
        self.loc_nghi.chon_nhan = NhanDuyet::Trang;
        self.loc_nghi.chon.bo_het();
        self.lam_moi_ds();
        if self.loc_nhan.ch != crate::chung::cau_hinh::doc().cau_hinh_phan_tich() {
            self.loc_nhan.can_doc = true;
        }
    }

    // ---------------------------------------------------------------- Scan hướng

    /// Bấm Scan hướng: quét các file đã tick (luôn chạy — mô hình hướng nhúng sẵn trong app, không cần tải). Id nội dung
    /// các file (đọc / băm đầu file khi chưa có trong bảng) lấy ở luồng nền; `nhan_chuan_bi_quet` bắt đầu quét khi có.
    pub(super) fn bat_dau_quet(&mut self, ctx: &egui::Context) {
        if self.loc_nghi.dang_quet() || self.thu_muc.is_none() || self.chay.is_some() {
            return;
        }
        let vao: Vec<usize> = (0..self.ds.len()).filter(|&i| self.chon_chay.get(i).copied().unwrap_or(false)).collect();
        if vao.is_empty() {
            self.bao("Chưa tick file nào để quét");
            return;
        }
        let viec: Vec<(PathBuf, PathBuf)> = vao.iter().map(|&i| self.ds[i].clone()).collect();
        let (gui, nhan) = mpsc::channel();
        let c = ctx.clone();
        std::thread::spawn(move || {
            let ids = lo::ids_file(crate::chung::kho::chung(), &viec);
            let _ = gui.send((vao, viec, ids));
            c.request_repaint();
        });
        self.loc_nghi.cho_quet = Some(nhan);
    }

    /// Nhận id nội dung từ luồng nền rồi bắt đầu phiên quét.
    fn nhan_chuan_bi_quet(&mut self, ctx: &egui::Context) {
        let Some(n) = &self.loc_nghi.cho_quet else { return };
        let (vao, viec, ids) = match n.try_recv() {
            Ok(kq) => kq,
            Err(TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(60));
                return;
            }
            Err(TryRecvError::Disconnected) => {
                self.loc_nghi.cho_quet = None;
                return;
            }
        };
        self.loc_nghi.cho_quet = None;
        let (vao, file): (Vec<usize>, Vec<FileQuet>) = vao.into_iter().zip(&viec).zip(ids).filter_map(|((v, (n, _)), id)| id.map(|id| (v, FileQuet { pdf: n.clone(), id }))).unzip();
        if file.is_empty() {
            self.bao("Chưa tick file nào để quét");
            return;
        }
        let ch = crate::chung::cau_hinh::doc().cau_hinh_phan_tich();
        let c = ctx.clone();
        let phien = PhienQuet::bat_dau(crate::chung::kho::chung(), kho_xg::chung(), file, &ch, Box::new(move |_| c.request_repaint()));
        let tien = phien.tien_do();
        let bay_gio = Instant::now();
        self.loc_nghi.quet = Some(HopQuet { phien, bat_dau: bay_gio, tien, vao, cho_doc: false, ket_thuc: None, lan_doc: bay_gio, da_quet_lan_doc: 0 });
    }

    fn theo_doi_quet(&mut self, ctx: &egui::Context) {
        let Some(q) = &mut self.loc_nghi.quet else { return };
        q.tien = q.phien.tien_do();
        let dang = matches!(q.tien.giai_doan, GiaiDoan::ChuanBi | GiaiDoan::DangQuet) && !q.phien.da_ket_thuc();
        if dang {
            ctx.request_repaint_after(Duration::from_millis(150));
            if q.tien.da_quet != q.da_quet_lan_doc && q.lan_doc.elapsed() >= NHIP_DOC_KHI_QUET {
                q.lan_doc = Instant::now();
                q.da_quet_lan_doc = q.tien.da_quet;
                self.loc_nhan.can_doc = true;
            }
        } else if q.ket_thuc.is_none() && !q.cho_doc {
            // Xong / dừng: đọc dữ liệu lần cuối rồi mới báo "Xong: …" và chuyển bộ lọc
            q.cho_doc = true;
            self.loc_nhan.can_doc = true;
            self.loc_nhan.nhan = None;
        }
    }

    /// (file thứ i trong số n, trang j của file đó) đang quét, ước theo số trang đã xử lý + dùng lại.
    fn vi_tri_quet(&self, q: &HopQuet) -> Option<(usize, usize, usize)> {
        let xong = q.tien.da_quet + q.tien.dung_lai;
        let mut con = xong;
        for (i, &v) in q.vao.iter().enumerate() {
            let n = self.thong_tin.get(v)?.as_ref()?.so_trang as usize;
            if con < n {
                return Some((i + 1, q.vao.len(), con + 1));
            }
            con -= n;
        }
        None
    }

    /// Hộp tiến độ Scan hướng: đang quét (file i/N · trang j, số trang nghi, dùng lại từ bộ nhớ, Dừng) rồi "✓ Xong: …".
    pub(super) fn hop_quet(&mut self, ctx: &egui::Context) {
        if self.loc_nghi.cho_quet.is_some() {
            let ph = hop_xg(ctx, "xg_quet_huong", 460.0, CAO_TIEU_DE_HOP, Color32::WHITE, |ui| chu_tieu_de(ui, TIEU_DE_QUET, CHU), |ui| {
                egui::Frame::new().inner_margin(egui::Margin::symmetric(18, 16)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(egui::RichText::new("Đang kiểm tra các file đã tick…").font(font(12.0)).color(CHU_PHU));
                });
            });
            if ph.should_close() {
                self.loc_nghi.cho_quet = None;
            }
            return;
        }
        let Some(q) = &self.loc_nghi.quet else { return };
        let (n_trang, n_xoay) = self.loc_nhan.dem();
        let n_bo = self.loc_nhan.dem_bo();
        let ket_thuc = q.ket_thuc;
        let dang = ket_thuc.is_none();
        let da_dung = q.tien.giai_doan == GiaiDoan::DaDung;
        let xong_het = !dang && !da_dung;
        let tong = q.tien.tong_trang.max(1);
        let xong = (q.tien.da_quet + q.tien.dung_lai).min(tong);
        let phan = xong as f32 / tong as f32;
        let vi_tri = if dang && q.tien.tong_trang > 0 { self.vi_tri_quet(q) } else { None };
        let dong_tien = match (dang, vi_tri) {
            (true, Some((i, n, j))) => format!("file {i}/{n} · trang {j}"),
            _ => format!("{} / {} trang", so_nguyen(xong), so_nguyen(q.tien.tong_trang)),
        };
        let tieu_de = if dang {
            TIEU_DE_QUET.to_string()
        } else if da_dung {
            "Đã dừng Scan hướng".to_string()
        } else {
            format!("Xong: {} trang Nghi trắng · {} trang Nghi xoay", so_nguyen(n_trang), so_nguyen(n_xoay))
        };
        let dung_lai = q.tien.dung_lai;
        let loi: Vec<String> = q.tien.thong_bao_loi.iter().take(3).cloned().collect();
        let so_loi = q.tien.so_loi;
        let ten_file = vi_tri.and_then(|(i, _, _)| q.vao.get(i - 1)).and_then(|&v| self.ds.get(v)).and_then(|(n, _)| n.file_name()).map(|t| t.to_string_lossy().into_owned());
        let loc_moi = match self.loc_nhan.loc {
            BoLoc::NghiTrang => "Nghi trắng",
            BoLoc::NghiXoay => "Nghi xoay",
            BoLoc::Trang => "Trắng",
            BoLoc::TatCa => "",
        };
        let giay = ket_thuc.map(|d| d.as_secs_f32());
        let (mut dung, mut dong) = (false, false);
        let (nen_td, chu_td) = if xong_het { (NEN_QUET_XONG, XANH_XONG) } else { (Color32::WHITE, CHU) };
        let tieu_de = if xong_het { format!("✓ {tieu_de}") } else { tieu_de };
        let td = |ui: &mut egui::Ui| chu_tieu_de(ui, &tieu_de, chu_td);
        let ph = hop_xg(ctx, "xg_quet_huong", 460.0, CAO_TIEU_DE_HOP, nen_td, td, |ui| {
            egui::Frame::new().inner_margin(egui::Margin::symmetric(18, 16)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 9.0;
                // Thanh tiến độ 8 px bo 4: nền xám, xanh ngọc khi chạy, xanh lá khi xong
                let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 8.0), Sense::hover());
                ui.painter().rect_filled(r, 4.0, NEN_TIEN_DO);
                if phan > 0.0 {
                    let cat = ui.painter().with_clip_rect(Rect::from_min_size(r.min, egui::vec2(r.width() * phan, r.height())));
                    cat.rect_filled(r, 4.0, if xong_het { XANH_TIEN_DO_XONG } else { XANH_TIEN_DO });
                }
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(&dong_tien).font(font(tk::CHU_CO)).color(CHU));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.label(egui::RichText::new(format!("{}%", (phan * 100.0).round() as u32)).font(font(tk::CHU_CO)).color(CHU_PHU)));
                });
                // "Nghi trắng: **2** · Nghi xoay: **3** · Trắng (tự bỏ khi xuất): **1**" (+ dùng lại từ bộ nhớ)
                let mut job = egui::text::LayoutJob::default();
                let thuong = |m: Color32| egui::TextFormat::simple(font(tk::CHU_CO), m);
                let dam = |m: Color32| egui::TextFormat::simple(font_dam(tk::CHU_CO), m);
                for (i, (chu, so)) in [("Nghi trắng: ", n_trang), ("Nghi xoay: ", n_xoay), ("Trắng (tự bỏ khi xuất): ", n_bo)].into_iter().enumerate() {
                    if i > 0 {
                        job.append(" · ", 0.0, thuong(CHU));
                    }
                    job.append(chu, 0.0, thuong(CHU));
                    job.append(&so_nguyen(so), 0.0, dam(CHU));
                }
                if dung_lai > 0 {
                    job.append(" · ", 0.0, thuong(CHU));
                    job.append("dùng lại từ bộ nhớ: ", 0.0, thuong(CHU_PHU));
                    job.append(&so_nguyen(dung_lai), 0.0, dam(CHU_PHU));
                    job.append(" trang", 0.0, thuong(CHU_PHU));
                }
                ui.label(job);
                match (&ten_file, dang) {
                    (Some(t), true) => {
                        ui.label(egui::RichText::new(t).font(font(12.0)).color(CHU_PHU));
                    }
                    (_, false) => {
                        let mut chu = String::new();
                        if da_dung {
                            chu += "Giữ kết quả các trang đã quét. ";
                        }
                        if n_trang + n_xoay == 0 {
                            chu += "Không có trang nào cần duyệt. ";
                        } else if !loc_moi.is_empty() {
                            chu += &format!("Đã chuyển sang bộ lọc *{loc_moi}*. ");
                        }
                        if let Some(g) = giay {
                            chu += &format!("{} giây", format!("{g:.1}").replace('.', ","));
                        }
                        let mut job = egui::text::LayoutJob::default();
                        for (i, d) in chu.split('*').enumerate() {
                            job.append(d, 0.0, egui::TextFormat::simple(if i % 2 == 1 { font_dam(12.0) } else { font(12.0) }, CHU_PHU));
                        }
                        ui.label(job);
                    }
                    _ => {}
                }
                if so_loi > 0 {
                    ui.label(egui::RichText::new(format!("{} lỗi: {}", so_nguyen(so_loi), loi.join(" · "))).font(font(11.5)).color(tk::DO_NUT));
                }
            });
            chan_xg(ui, |ui| {
                if dang {
                    dung = nut_hop(ui, "Dừng", None).clicked();
                } else {
                    dong = nut_hop(ui, "Đóng", Some(tk::XANH)).clicked();
                }
            });
        });
        if ph.should_close() && !dang {
            dong = true;
        }
        if dang && (dung || ph.should_close()) {
            if let Some(q) = &self.loc_nghi.quet {
                q.phien.dung();
            }
        }
        if dong || (!dang && ctx.input(|i| i.key_pressed(egui::Key::Enter))) {
            self.loc_nghi.quet = None;
        }
    }

    // ---------------------------------------------------------------- AI layout

    /// Hộp "AI layout" khi chưa có mô hình: tải ngay tại chỗ (không nhảy sang Cấu hình); có mô hình thì bật AI layout.
    pub(super) fn hop_ai_layout(&mut self, ctx: &egui::Context) {
        use crate::chuc_nang::xoa_ghim::loi::mo_hinh::{self, TaiMoHinh, TrangThaiMoHinh};
        if !self.loc_nghi.hop_ai {
            return;
        }
        if mo_hinh::co_san() {
            self.bo.tm.tuy_chon.nhan_dien = true;
            self.bo.doi_chung();
            self.loc_nghi.hop_ai = false;
            self.mo_hinh = None;
            self.bao("Đã bật AI layout");
            return;
        }
        let tt = self.mo_hinh.as_ref().map_or(TrangThaiMoHinh::ChuaCo, |m| m.trang_thai());
        let (mut tai, mut huy) = (false, false);
        let ph = hop_xg(ctx, "xg_ai_layout", 440.0, CAO_TIEU_DE_HOP, Color32::WHITE, |ui| chu_tieu_de(ui, "AI layout — nhận diện khối chữ, bảng", CHU), |ui| {
            egui::Frame::new().inner_margin(egui::Margin { left: 18, right: 18, top: 16, bottom: 12 }).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                match &tt {
                    TrangThaiMoHinh::DangTai { da, tong } => {
                        let phan = *da as f32 / (*tong).max(1) as f32;
                        ui.label("Đang tải mô hình AI…");
                        ui.add(egui::ProgressBar::new(phan).desired_width(ui.available_width()).desired_height(8.0).fill(tk::XANH).corner_radius(4));
                        ui.label(egui::RichText::new(format!("{}% · xong sẽ tự bật AI layout", (phan * 100.0).round() as u32)).size(12.0).color(CHU_PHU));
                    }
                    TrangThaiMoHinh::KiemTra => {
                        ui.label("Đang kiểm tra tệp mô hình (SHA-256)…");
                    }
                    TrangThaiMoHinh::Loi(e) => {
                        ui.label(egui::RichText::new(e.as_str()).color(tk::DO_NUT));
                        tai = nut_hop(ui, "Tải lại mô hình (37,5 MB)", Some(tk::XANH)).clicked();
                    }
                    TrangThaiMoHinh::ChuaCo | TrangThaiMoHinh::SanSang => {
                        ui.label("Chưa có mô hình AI trên máy — cần tải 1 lần.");
                        tai = nut_hop(ui, "Tải mô hình (37,5 MB)", Some(tk::XANH)).clicked();
                    }
                }
            });
            chan_xg(ui, |ui| {
                huy = nut_hop(ui, "Huỷ", None).clicked();
            });
        });
        if tai {
            let c = ctx.clone();
            self.mo_hinh = Some(TaiMoHinh::tai(move || c.request_repaint()));
        }
        if huy || ph.should_close() {
            if let Some(m) = &self.mo_hinh {
                m.huy();
            }
            self.loc_nghi.hop_ai = false;
        }
        if self.mo_hinh.as_ref().is_some_and(|m| !m.xong()) {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
    }

    // ---------------------------------------------------------------- ảnh nhỏ cho lưới / hộp phóng to

    /// Đảm bảo có bộ vẽ ảnh nhỏ cho các file hiện có (dựng lại khi danh sách file đổi).
    pub(super) fn bao_dam_anh(&mut self, ctx: &egui::Context) {
        if self.loc_nghi.anh.is_none() || self.loc_nghi.anh_so_file != self.ds.len() {
            let pdf: Vec<PathBuf> = self.ds.iter().map(|(n, _)| n.clone()).collect();
            self.loc_nghi.anh_so_file = pdf.len();
            self.loc_nghi.anh = Some(AnhNho::moi(pdf, 2, ctx.clone()));
        }
    }

    /// Cuối mỗi khung hình: nhận ảnh về và gửi 1 lần danh sách ô đang cần (lưới + hộp phóng to), hộp phóng to trước.
    pub(super) fn day_yeu_cau_anh(&mut self, ctx: &egui::Context) {
        let yeu = std::mem::take(&mut self.loc_nghi.cho_yeu_cau);
        if let Some(a) = &mut self.loc_nghi.anh {
            a.nhan_anh(ctx);
            if !yeu.is_empty() || self.loc_nhan.loc == BoLoc::TatCa {
                a.yeu_cau(yeu);
            }
        }
    }

    /// Chọn riêng ô `k` ở lưới Nghi và cuộn tới đó.
    pub(super) fn chon_o_nghi(&mut self, k: u32) {
        self.loc_nghi.chon.chon_rieng(k);
        self.loc_nghi.cuon_toi = Some(k);
        self.loc_nghi.chon_nhan = NhanDuyet::Trang;
    }

    /// Chạy xong: bỏ ảnh đã nạp và đọc lại nhãn. `ghi_de` = các file vừa bị ghi đè (đổi nội dung → đổi id): lịch sử hoàn
    /// tác nhãn của chúng trỏ sai trang nên bỏ.
    pub(super) fn lam_moi_nghi(&mut self, ghi_de: &[usize]) {
        self.loc_nghi.anh = None;
        self.loc_nhan.can_doc = true;
        for &v in ghi_de {
            self.loc_nhan.bang.bo_lich_su_file(v as u32);
        }
    }

    // ---------------------------------------------------------------- tab lọc + tiêu đề

    /// Tab lọc rộng đúng `o` (bằng cột trang thu nhỏ): tên bộ lọc đang chọn + ▾; menu: Tất cả (x/y) · Trắng (n) · vạch ·
    /// Nghi trắng (N) · Nghi xoay (N) — Trắng mờ khi chưa có trang B, Nghi mờ khi chưa Scan hướng.
    pub(super) fn tab_loc_xg(&mut self, ui: &mut egui::Ui, o: Rect) {
        if self.ds.is_empty() {
            return;
        }
        let xy = format!("Tất cả ({}/{})", self.chon + 1, self.ds.len());
        let (n_trang, n_xoay) = self.loc_nhan.dem();
        let da_quet = self.loc_nhan.da_quet;
        let n_bo = self.loc_nhan.dem_bo();
        let loc = if self.loc_nhan.dang_luoi() { self.loc_nhan.loc } else { BoLoc::TatCa };
        let chu = match loc {
            BoLoc::TatCa => xy.clone(),
            BoLoc::Trang => format!("Trắng ({})", so_nguyen(n_bo)),
            BoLoc::NghiTrang => format!("Nghi trắng ({})", so_nguyen(n_trang)),
            BoLoc::NghiXoay => format!("Nghi xoay ({})", so_nguyen(n_xoay)),
        };
        // `.tabLocNut` rộng 150, cao hết phần trong của tiêu đề (trừ viền dưới 1 px)
        let o = o.with_max_y(o.bottom() - 1.0);
        let ph = ui.interact(o, ui.scope_id().with("xg_tab_loc"), Sense::click());
        ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, chu.clone()));
        // Như prototype: luôn nền xanh nhạt + gạch dưới trong 2 px, chữ đậm 12.5, đệm 0 8 0 10, caret 8 px
        let p = ui.painter();
        p.rect_filled(o, 0.0, NEN_TAB_CHON);
        p.rect_filled(Rect::from_min_max(egui::pos2(o.left(), o.bottom() - 2.0), o.max), 0.0, VIEN_TAB_CHON);
        let rong_chu = (o.width() - 10.0 - 8.0 - 8.0 - 6.0).max(0.0);
        let mut job = egui::text::LayoutJob::simple_singleline(chu.clone(), font_dam(tk::CHU_CO), CHU);
        job.wrap = egui::text::TextWrapping::truncate_at_width(rong_chu);
        let g = p.layout_job(job);
        p.galley(egui::pos2(o.left() + 10.0, o.center().y - g.size().y / 2.0), g, CHU);
        super::icon_svg::ve(ui, Rect::from_center_size(egui::pos2(o.right() - 8.0 - 4.0, o.center().y), egui::vec2(8.0, 8.0)), "caret", None);
        let mut chon_moi = None;
        egui::Popup::menu(&ph).style(super::widget::kieu_drop).show(|ui| {
            // Như prototype: cột ký hiệu 24 px #6b7280 (▤ · □? · ⟳?), mục đang chọn đậm xanh
            let muc = [
                (BoLoc::TatCa, "▤", xy.clone(), true, false, ""),
                (BoLoc::Trang, "□", format!("Trắng ({})", so_nguyen(n_bo)), n_bo > 0 || loc == BoLoc::Trang, false, "Chưa có trang nào gán Trắng (phím B)"),
                (BoLoc::NghiTrang, "□?", format!("Nghi trắng ({})", so_nguyen(n_trang)), da_quet, true, "Bấm Scan hướng để quét"),
                (BoLoc::NghiXoay, "⟳?", format!("Nghi xoay ({})", so_nguyen(n_xoay)), da_quet, false, "Bấm Scan hướng để quét"),
            ];
            for (l, ky_hieu, ten, bat, ngan, tip) in muc {
                if ngan {
                    super::widget::vach_drop(ui);
                }
                let r = muc_loc(ui, ky_hieu, &ten, loc == l, bat);
                if !bat {
                    r.on_disabled_hover_text(tip);
                } else if r.clicked() {
                    chon_moi = Some(l);
                    ui.close();
                }
            }
        });
        if let Some(l) = chon_moi {
            self.dat_loc(l);
        }
    }

    /// Tiêu đề khi ở bộ lọc Nghi: tab lọc · khoảng giãn · ("n trang đang chọn · ") "cỡ ảnh" · − +.
    pub(super) fn tieu_de_nghi(&mut self, ui: &mut egui::Ui, o: Rect) {
        let p = ui.painter();
        p.rect_filled(o, 0.0, tk::NEN_TIEU_DE_KHUNG);
        p.hline(o.x_range(), o.bottom() - 0.5, Stroke::new(1.0, tk::VIEN_KHUNG));
        let rong_tab = tk::RONG_COT_NHO;
        self.tab_loc_xg(ui, Rect::from_min_size(o.min, egui::vec2(rong_tab, o.height())));
        let so_chon = self.loc_nghi.chon.so_luong();
        let mut doi = None;
        // Nút `.ibtn.sm` 22×22 có viền, cách nhau 6, lề phải 8
        let x_phai = o.right() - 8.0;
        for (i, (chu, d, tip)) in [("+", 1i8, "Ảnh lớn hơn (Ctrl + cuộn)"), ("−", -1i8, "Ảnh nhỏ hơn (Ctrl + cuộn)")].into_iter().enumerate() {
            let r = Rect::from_min_size(egui::pos2(x_phai - 22.0 - i as f32 * 28.0, o.center().y - 11.0), egui::vec2(22.0, 22.0));
            let bat = if d > 0 { self.loc_nghi.co_anh < CO_ANH_MAX } else { self.loc_nghi.co_anh > CO_ANH_MIN };
            let ph = ui.interact(r, ui.scope_id().with(("xg_co_anh", d)), if bat { Sense::click() } else { Sense::hover() });
            ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, bat, if d > 0 { "Ảnh lớn hơn" } else { "Ảnh nhỏ hơn" }));
            let mo = if bat { 1.0 } else { 0.45 };
            let nen = if bat && ph.hovered() { NEN_NUT_SM_HOVER } else { NEN_NUT_SM };
            ui.painter().rect(r, 3.0, nen.gamma_multiply(mo), Stroke::new(1.0, VIEN_NUT_SM.gamma_multiply(mo)), StrokeKind::Inside);
            ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, chu, font(tk::CHU_CO), CHU.gamma_multiply(mo));
            if ph.on_hover_text(tip).clicked() {
                doi = Some(d);
            }
        }
        let mut chu = String::new();
        if so_chon > 1 {
            chu += &format!("{} trang đang chọn · ", so_nguyen(so_chon));
        }
        chu += "cỡ ảnh";
        ui.painter().text(egui::pos2(x_phai - 2.0 * 22.0 - 6.0 - 6.0, o.center().y), egui::Align2::RIGHT_CENTER, chu, font(tk::CHU_NHO), CHU_PHU);
        if let Some(d) = doi {
            self.lam_viec_luoi(ViecLuoi::DoiCoAnh(d));
        }
    }

}

/// Mục menu tab lọc (`.dit` + `.mic` 24 px): đệm 6 14, ký hiệu #6b7280 (cả khi tắt), cách chữ 10; đang chọn: chữ đậm
/// #1f5fbf; tắt: chữ #a3a8ae. Rộng ít nhất 174 (menu 176 gồm viền).
fn muc_loc(ui: &mut egui::Ui, ky_hieu: &str, chu: &str, dang: bool, bat: bool) -> egui::Response {
    let (f, mau) = if !bat { (font(tk::CHU_CO), MAU_MUC_TAT) } else if dang { (font_dam(tk::CHU_CO), tk::XANH_DAM_CHU) } else { (font(tk::CHU_CO), CHU) };
    let g = ui.painter().layout_no_wrap(chu.to_owned(), f, mau);
    let can = (14.0 + 24.0 + 10.0 + g.size().x + 14.0).max(174.0);
    let rong = if ui.is_sizing_pass() { can } else { can.max(ui.available_width()) };
    let (o, ph) = ui.allocate_exact_size(egui::vec2(rong, 12.0 + g.size().y), if bat { Sense::click() } else { Sense::hover() });
    let p = ui.painter();
    if bat && ph.hovered() {
        p.rect_filled(o, 0.0, tk::NEN_MENU_RE);
    }
    p.text(egui::pos2(o.left() + 14.0, o.center().y), egui::Align2::LEFT_CENTER, ky_hieu, font(tk::CHU_CO), tk::CHU_PHU);
    p.galley(egui::pos2(o.left() + 14.0 + 24.0 + 10.0, o.top() + 6.0), g, mau);
    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::MenuItem, bat, chu));
    ph
}
