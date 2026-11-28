//! Hộp **Thực hiện** (bấm "Thực hiện (n)"): nơi lưu kết quả (Thư mục riêng / Cạnh file gốc / Ghi đè file gốc), phạm vi
//! xử lý (Chỉ file có sửa / Tất cả file đã tick — chỉ hiện khi có cả hai loại file), Nhớ lựa chọn (chỉ chọn sẵn lần
//! sau, hộp vẫn luôn hiện); hộp chặn **Chưa thực hiện được** khi file đã tick còn trang Nghi chưa duyệt; báo nhỏ
//! "xong" góc dưới phải.
//!
//! "Có sửa" = cần chạy: chưa chạy, cấu hình (vùng / xoay / nghiêng / cắt / trang bỏ / tuỳ chọn) đã đổi từ lần chạy trước,
//! hoặc file kết quả mất (`xuat::TrangThai`). "Không sửa" = đã chạy đúng cấu hình hiện tại.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::{Duration, Instant};

use eframe::egui::{self, Align};

use super::thiet_ke as tk;
use super::ManXoaGhim;
use crate::chuc_nang::xoa_ghim::loi::kho::{CauHinhGhi, KieuGhi};
use crate::chuc_nang::xoa_ghim::loi::{lo, quet};
use crate::giao_dien::chu_de::{CHU, CHU_PHU, DO};
use crate::giao_dien::dinh_dang::so_nguyen;
use crate::giao_dien::khung_hop;

/// Báo nhỏ "xong" tự ẩn sau chừng này.
pub const THOI_BAO_XONG: Duration = Duration::from_secs(4);

/// Việc màn Duyệt Nghi (bộ lọc Nghi trắng / Nghi xoay) cần làm sau khi người dùng bấm nút ở hộp "Chưa thực hiện được".
/// Hộp chỉ đặt `ManXoaGhim::yeu_cau_duyet`; màn Duyệt lấy bằng `take()` rồi đặt bộ lọc tương ứng.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum YeuCauDuyet {
    /// Mở bộ lọc Nghi trắng.
    NghiTrang,
    /// Mở bộ lọc Nghi xoay.
    NghiXoay,
}

/// Số trang Nghi còn lại trên mọi file đã tick (hộp "Chưa thực hiện được").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ConNghi {
    pub trang: usize,
    pub xoay: usize,
}

/// Hộp đang mở trước khi chạy.
#[derive(Clone, Debug)]
pub enum Hop {
    ThucHien(HoiThucHien),
    ChuaThucHien(ConNghi),
}

/// Lượt bấm Thực hiện đang đợi đọc xong trang Nghi của các file đã tick (đọc kho + giải mã ở luồng nền: thư mục vài chục
/// nghìn file mà đọc ở luồng giao diện thì màn đứng hình).
pub struct ChoNghi {
    tat_ca: bool,
    /// Chỉ số các file đã tick lúc bấm — đổi ô tick trong lúc đợi thì bỏ lượt này.
    da_tick: Vec<usize>,
    nhan: Receiver<Vec<quet::NhomTrang>>,
}

/// Ba cách lưu kết quả ở hộp (gộp `kieu` + `ghi_de` của `CauHinhGhi`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheDoLuu {
    ThuMucRieng,
    CanhFileGoc,
    GhiDe,
}

impl CheDoLuu {
    pub fn tu(kieu: KieuGhi, ghi_de: bool) -> Self {
        match (ghi_de, kieu) {
            (true, _) => CheDoLuu::GhiDe,
            (false, KieuGhi::CanhFile) => CheDoLuu::CanhFileGoc,
            (false, KieuGhi::NhanBan) => CheDoLuu::ThuMucRieng,
        }
    }

    pub fn ten(self) -> &'static str {
        match self {
            CheDoLuu::ThuMucRieng => "Thư mục riêng",
            CheDoLuu::CanhFileGoc => "Cạnh file gốc",
            CheDoLuu::GhiDe => "Ghi đè file gốc",
        }
    }
}

/// Lựa chọn trong hộp Thực hiện.
#[derive(Clone, Debug)]
pub struct HoiThucHien {
    pub kieu: KieuGhi,
    pub ghi_de: bool,
    /// Xử lý mọi file đã tick (không chỉ file có sửa).
    pub tat_ca: bool,
    /// Nhớ lựa chọn nơi lưu để chọn sẵn lần sau.
    pub nho: bool,
    /// Thư mục riêng đang đặt (`None` = `<nguồn>_xoaghim` cạnh nguồn).
    pub thu_muc: Option<PathBuf>,
    /// File đã tick cần chạy (chỉ số trong danh sách file), tăng dần.
    pub sua: Vec<usize>,
    /// File đã tick đã chạy đúng cấu hình hiện tại, tăng dần.
    pub khong_sua: Vec<usize>,
}

impl HoiThucHien {
    /// Chọn sẵn theo lựa chọn đã nhớ (`nho_cu`) hoặc theo nơi lưu đang đặt của thư mục. `tat_ca`: người dùng bấm
    /// "Chạy lại mọi file đã tick"; không file nào có sửa thì cũng xử lý tất cả đã tick.
    pub fn moi(sua: Vec<usize>, khong_sua: Vec<usize>, ghi: &CauHinhGhi, nho_cu: Option<(KieuGhi, bool)>, tat_ca: bool) -> Self {
        let (kieu, ghi_de) = nho_cu.unwrap_or((ghi.kieu, ghi.ghi_de));
        HoiThucHien { kieu, ghi_de, tat_ca: tat_ca || sua.is_empty(), nho: nho_cu.is_some(), thu_muc: ghi.thu_muc.clone(), sua, khong_sua }
    }

    pub fn che_do(&self) -> CheDoLuu {
        CheDoLuu::tu(self.kieu, self.ghi_de)
    }

    /// Ghi đè giữ nguyên kiểu + thư mục đã chọn (bỏ ghi đè thì về như trước).
    pub fn dat_che_do(&mut self, c: CheDoLuu) {
        match c {
            CheDoLuu::ThuMucRieng => (self.ghi_de, self.kieu) = (false, KieuGhi::NhanBan),
            CheDoLuu::CanhFileGoc => (self.ghi_de, self.kieu) = (false, KieuGhi::CanhFile),
            CheDoLuu::GhiDe => self.ghi_de = true,
        }
    }

    /// Số file đã tick.
    pub fn so_tick(&self) -> usize {
        self.sua.len() + self.khong_sua.len()
    }

    /// Có cả file cần chạy lẫn file không sửa → hộp hỏi phạm vi xử lý.
    pub fn co_ca_hai(&self) -> bool {
        !self.sua.is_empty() && !self.khong_sua.is_empty()
    }

    /// Các file sẽ chạy (chỉ số, tăng dần).
    pub fn viec(&self) -> Vec<usize> {
        if self.co_ca_hai() && !self.tat_ca {
            return self.sua.clone();
        }
        let mut v: Vec<usize> = self.sua.iter().chain(&self.khong_sua).copied().collect();
        v.sort_unstable();
        v
    }

    /// Nơi lưu sau khi áp lựa chọn lên `goc`.
    pub fn ghi(&self) -> CauHinhGhi {
        CauHinhGhi { kieu: self.kieu, thu_muc: self.thu_muc.clone(), ghi_de: self.ghi_de }
    }

    /// Lựa chọn cần nhớ (`None` khi không tick Nhớ — xoá lựa chọn đã nhớ trước đó).
    pub fn lua_chon_nho(&self) -> Option<(KieuGhi, bool)> {
        self.nho.then_some((self.kieu, self.ghi_de))
    }
}

/// Kết quả 1 khung hình của hộp Thực hiện.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Chon {
    DangMo,
    Huy,
    Ok,
    DoiThuMuc,
}

/// Mô tả dòng thư mục riêng ở hộp: đường dẫn đã chọn, hoặc mặc định cạnh nguồn.
fn mo_ta_thu_muc(thu_muc: &Option<PathBuf>, goc: &str) -> String {
    match thu_muc {
        Some(p) => p.display().to_string(),
        None => format!("{goc}_xoaghim (mặc định, cạnh thư mục nguồn)"),
    }
}

fn ve_hop_thuc_hien(ctx: &egui::Context, h: &mut HoiThucHien, thu_muc_ra: &str, ten_goc: &str) -> Chon {
    let (n, m, k) = (h.so_tick(), h.sua.len(), h.khong_sua.len());
    let mut chon = Chon::DangMo;
    let tieu_de = if h.ghi_de { "Thực hiện xoá ghim / crop / xoay — ghi đè file gốc" } else { "Thực hiện xoá ghim / crop / xoay" };
    let ph = khung_hop::hop(ctx, "xg_thuc_hien", 480.0, tieu_de, |ui| {
        egui::Frame::new().inner_margin(egui::Margin { left: 18, right: 18, top: 14, bottom: 10 }).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 8.0;
            let tom = format!("{} file đã tick · {} có chỉnh sửa · {} không sửa", so_nguyen(n), so_nguyen(m), so_nguyen(k));
            ui.label(egui::RichText::new(tom).size(12.5).color(CHU)).on_hover_text("Có chỉnh sửa = chưa chạy, vùng / xoay / cắt / trang bỏ đã đổi từ lần chạy trước, hoặc mất kết quả.\nKhông sửa = đã chạy đúng cấu hình hiện tại.");
            ui.label(egui::RichText::new("Lưu kết quả").size(12.0).strong().color(CHU_PHU));
            let mut luu = h.che_do();
            ui.horizontal(|ui| {
                khung_hop::o_radio(ui, &mut luu, CheDoLuu::ThuMucRieng, CheDoLuu::ThuMucRieng.ten());
                ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                    if luu == CheDoLuu::ThuMucRieng && ui.add(khung_hop::nut_chan("Đổi…")).on_hover_text("Chọn thư mục kết quả khác").clicked() {
                        chon = Chon::DoiThuMuc;
                    }
                });
            });
            chu_phu(ui, thu_muc_ra, CHU_PHU);
            khung_hop::o_radio(ui, &mut luu, CheDoLuu::CanhFileGoc, CheDoLuu::CanhFileGoc.ten());
            chu_phu(ui, &format!("Ghi {ten_goc}_xoaghim.pdf cạnh từng file gốc"), CHU_PHU);
            khung_hop::o_radio(ui, &mut luu, CheDoLuu::GhiDe, CheDoLuu::GhiDe.ten());
            chu_phu(ui, "Thay thẳng file nguồn, không hoàn tác được", DO);
            h.dat_che_do(luu);
            if h.co_ca_hai() {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Xử lý:").size(12.0).strong().color(CHU_PHU));
                    khung_hop::o_radio(ui, &mut h.tat_ca, false, &format!("Chỉ file có sửa ({})", so_nguyen(m)));
                    khung_hop::o_radio(ui, &mut h.tat_ca, true, &format!("Tất cả file đã tick ({})", so_nguyen(n)));
                });
            }
            ui.horizontal(|ui| {
                khung_hop::o_tick(ui, &mut h.nho, "Nhớ lựa chọn này");
                ui.label(egui::RichText::new("(chỉ chọn sẵn lần sau, hộp vẫn hiện)").size(11.0).color(CHU_PHU));
            });
        });
        khung_hop::chan(ui, |ui| {
            ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                let so = so_nguyen(h.viec().len());
                let ok = if h.ghi_de { khung_hop::nut_chan_mau(&format!("Ghi đè & thực hiện ({so})"), tk::DO_NUT) } else { khung_hop::nut_chan_mau(&format!("Thực hiện ({so})"), tk::XANH) };
                if ui.add(ok).clicked() {
                    chon = Chon::Ok;
                }
                if ui.add(khung_hop::nut_chan("Huỷ")).clicked() {
                    chon = Chon::Huy;
                }
            });
        });
    });
    if chon == Chon::DangMo {
        // Enter = Thực hiện, Esc / bấm nền = Huỷ
        if ctx.input(|i| i.key_pressed(egui::Key::Enter)) {
            chon = Chon::Ok;
        } else if ph.should_close() {
            chon = Chon::Huy;
        }
    }
    chon
}

/// Dòng mô tả nhỏ, thụt dưới nút radio.
fn chu_phu(ui: &mut egui::Ui, chu: &str, mau: egui::Color32) {
    ui.horizontal(|ui| {
        ui.add_space(18.0);
        ui.add(egui::Label::new(egui::RichText::new(chu).size(11.5).color(mau)).truncate());
    });
}

/// Dấu tích ✓ vẽ bằng nét (phông của app không có glyph ✓ — chữ ✓ sẽ hiện ô trống hoặc báo thiếu glyph).
pub(super) fn dau_tich(ui: &mut egui::Ui, mau: egui::Color32) {
    let (o, _) = ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::hover());
    let d = |x: f32, y: f32| o.min + egui::vec2(x, y);
    ui.painter().add(egui::Shape::line(vec![d(2.0, 7.5), d(5.5, 11.0), d(12.0, 3.5)], egui::Stroke::new(2.0, mau)));
}

/// Nút đã bấm ở hộp "Chưa thực hiện được".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ChonChua {
    DangMo,
    Dong,
    Duyet(YeuCauDuyet),
}

fn ve_hop_chua(ctx: &egui::Context, c: ConNghi) -> ChonChua {
    let mut chon = ChonChua::DangMo;
    let mut con = Vec::new();
    if c.trang > 0 {
        con.push(format!("*{}* trang *Nghi trắng*", so_nguyen(c.trang)));
    }
    if c.xoay > 0 {
        con.push(format!("*{}* trang *Nghi xoay*", so_nguyen(c.xoay)));
    }
    let noi_dung = format!("Còn {} chưa duyệt. Duyệt hết (Nghi trắng: Enter / B / C · Nghi xoay: Xoay thử → Đúng rồi, tiếp) rồi bấm Thực hiện lại.", con.join(" và "));
    let ph = khung_hop::hop(ctx, "xg_chua_thuc_hien", 360.0, "Chưa thực hiện được", |ui| {
        khung_hop::than_chu(ui, &noi_dung);
        khung_hop::chan(ui, |ui| {
            ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                if c.trang > 0 && ui.add(khung_hop::nut_chan_mau("Duyệt Nghi trắng", tk::XANH_LA_OK)).clicked() {
                    chon = ChonChua::Duyet(YeuCauDuyet::NghiTrang);
                }
                if c.xoay > 0 && ui.add(khung_hop::nut_chan("Duyệt Nghi xoay")).clicked() {
                    chon = ChonChua::Duyet(YeuCauDuyet::NghiXoay);
                }
                if ui.add(khung_hop::nut_chan("Đóng")).clicked() {
                    chon = ChonChua::Dong;
                }
            });
        });
    });
    if chon == ChonChua::DangMo && ph.should_close() {
        chon = ChonChua::Dong;
    }
    chon
}

impl ManXoaGhim {
    /// Bấm Thực hiện: kiểm Nghi (chặn nếu còn) rồi mở hộp Thực hiện. `tat_ca` = "Chạy lại mọi file đã tick".
    pub(super) fn bam_chay(&mut self, tat_ca: bool) {
        let ch = crate::chung::cau_hinh::doc().cau_hinh_phan_tich();
        self.bam_chay_voi(tat_ca, &ch);
    }

    /// Như `bam_chay` với ngưỡng Nghi `ch` (Cấu hình › Phân tích trang). Số trang Nghi lấy từ dữ liệu bộ lọc Nghi đã
    /// đọc nền khi còn mới; không thì đọc ở luồng nền (hiện "đang kiểm tra…") và mở hộp khi có kết quả.
    pub(super) fn bam_chay_voi(&mut self, tat_ca: bool, ch: &crate::chung::phan_tich::phan_tich_trang::CauHinhPhanTich) {
        let da_tick: Vec<usize> = (0..self.ds.len()).filter(|&i| self.chon_chay.get(i).copied().unwrap_or(false)).collect();
        if self.chay.is_some() || self.hoi_chay.is_some() || self.cho_nghi.is_some() || da_tick.is_empty() || (!tat_ca && !da_tick.iter().any(|&i| self.da_sua(i))) {
            return;
        }
        if self.thu_muc.is_some() && self.ds.len() > 1 && self.nhan_tt.is_some() {
            self.bao("Đang đọc trạng thái các file — bấm lại sau giây lát");
            return;
        }
        if let Some(nhom) = self.loc_nghi.nhom_da_doc(&da_tick, &self.chon_chay, ch) {
            self.mo_hop_sau_kiem_nghi(tat_ca, &da_tick, &nhom);
            return;
        }
        let viec: Vec<(PathBuf, PathBuf)> = da_tick.iter().map(|&i| self.ds[i].clone()).collect();
        let ch = ch.clone();
        let (gui, nhan) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = gui.send(lo::doc_nghi(crate::chung::kho::chung(), crate::chuc_nang::xoa_ghim::loi::kho::chung(), &viec, &ch));
        });
        self.cho_nghi = Some(ChoNghi { tat_ca, da_tick, nhan });
    }

    /// Nhận kết quả kiểm Nghi từ luồng nền (mỗi khung hình) rồi mở hộp.
    pub(super) fn nhan_kiem_nghi(&mut self, ctx: &egui::Context) {
        let Some(c) = &self.cho_nghi else { return };
        match c.nhan.try_recv() {
            Ok(nhom) => {
                let Some(c) = self.cho_nghi.take() else { return };
                let tick_nay: Vec<usize> = (0..self.ds.len()).filter(|&i| self.chon_chay.get(i).copied().unwrap_or(false)).collect();
                if tick_nay == c.da_tick && self.chay.is_none() {
                    self.mo_hop_sau_kiem_nghi(c.tat_ca, &c.da_tick, &nhom);
                }
            }
            Err(TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(60)),
            Err(TryRecvError::Disconnected) => self.cho_nghi = None,
        }
    }

    /// Còn trang Nghi (kể cả dưới ngưỡng Trắng chưa duyệt) trong file đã tick → hộp chặn; không thì hộp Thực hiện.
    fn mo_hop_sau_kiem_nghi(&mut self, tat_ca: bool, da_tick: &[usize], nhom: &[quet::NhomTrang]) {
        if quet::con_lai_tat_ca(nhom) > 0 {
            let (trang, xoay) = quet::con_lai_tung_loai(nhom);
            self.hoi_chay = Some(Hop::ChuaThucHien(ConNghi { trang, xoay }));
            return;
        }
        let (sua, khong_sua): (Vec<usize>, Vec<usize>) = da_tick.iter().partition(|&&i| self.da_sua(i));
        self.hoi_chay = Some(Hop::ThucHien(HoiThucHien::moi(sua, khong_sua, &self.bo.tm.ghi, self.cfg.nho_thuc_hien, tat_ca)));
    }

    /// Số trang gán Trắng (bỏ khi thực hiện) của file đang xem — thanh đáy hiện "· N trang trắng bỏ".
    pub(super) fn so_trang_bo(&self) -> usize {
        self.tinh_trang.get(self.chon).map_or(0, |t| t.trang_trang.len())
    }

    /// File `i` có xoay / nghiêng khác 0 (chung của thư mục hoặc riêng của file) — chấm màu ở Danh sách.
    pub(super) fn co_xoay_nghieng(&self, i: usize) -> bool {
        let rieng = self.tinh_trang.get(i).map_or(&[][..], |t| t.thao_tac.as_slice());
        self.bo.tm.thao_tac.iter().chain(rieng).any(|t| t.gia_tri != 0)
    }

    /// Đặt nơi lưu của thư mục theo `ghi` (đích từng file dựng lại); giữ nguyên các ô tick. `true` khi nơi lưu đổi.
    fn ap_noi_luu(&mut self, ghi: CauHinhGhi) -> bool {
        if ghi == self.bo.tm.ghi {
            return false;
        }
        let Some(mut c) = self.cau_hinh_thu_muc() else { return false };
        let tick: HashMap<PathBuf, bool> = self.ds.iter().map(|(n, _)| n.clone()).zip(self.chon_chay.iter().copied()).collect();
        c.ghi = ghi;
        self.ap_cau_hinh_thu_muc(c);
        for ((n, _), t) in self.ds.iter().zip(self.chon_chay.iter_mut()) {
            *t = tick.get(n).copied().unwrap_or(true);
        }
        true
    }

    /// Bấm nút chính ở hộp Thực hiện: áp nơi lưu, nhớ lựa chọn (nếu tick) rồi chạy. Nơi lưu đổi → kết quả của từng
    /// file ở đích mới chưa biết nên xử lý mọi file đã tick.
    pub(super) fn xac_nhan_thuc_hien(&mut self, h: HoiThucHien) {
        let doi = self.ap_noi_luu(h.ghi());
        let nho = h.lua_chon_nho();
        if self.cfg.nho_thuc_hien != nho {
            self.doi_cfg(|c| c.nho_thuc_hien = nho);
        }
        let viec = if doi { (0..self.ds.len()).filter(|&i| self.chon_chay.get(i).copied().unwrap_or(false)).collect() } else { h.viec() };
        if !viec.is_empty() {
            self.chay_viec(viec);
        }
    }

    /// Vẽ hộp Thực hiện / hộp chặn đang mở và xử lý nút bấm; vẽ báo nhỏ "xong".
    pub(super) fn cac_hop_thuc_hien(&mut self, ctx: &egui::Context) {
        self.nhan_kiem_nghi(ctx);
        if self.cho_nghi.is_some() {
            let ph = khung_hop::hop(ctx, "xg_kiem_nghi", 360.0, "Đang kiểm tra…", |ui| {
                khung_hop::than_chu(ui, "Đang kiểm tra các trang Nghi trắng / Nghi xoay của file đã tick…");
            });
            if ph.should_close() {
                self.cho_nghi = None;
            }
        }
        match self.hoi_chay.take() {
            None => {}
            Some(Hop::ThucHien(mut h)) => {
                let goc = self.thu_muc.clone().unwrap_or_default();
                let ten_goc = self.mot_file.as_ref().or(self.thu_muc.as_ref()).and_then(|p| p.file_stem()).map(|t| t.to_string_lossy().into_owned()).unwrap_or_default();
                let ra = mo_ta_thu_muc(&h.thu_muc, &goc.display().to_string());
                match ve_hop_thuc_hien(ctx, &mut h, &ra, &ten_goc) {
                    Chon::DangMo => self.hoi_chay = Some(Hop::ThucHien(h)),
                    Chon::Huy => {}
                    Chon::DoiThuMuc => {
                        if let Some(p) = rfd::FileDialog::new().set_title("Chọn thư mục ghi kết quả").pick_folder() {
                            if crate::chung::duong_dan::nam_trong(&p, &goc) {
                                self.bao("Thư mục đích nằm trong thư mục nguồn — lần quét sau sẽ lẫn kết quả. Chọn thư mục khác.");
                            } else {
                                h.thu_muc = Some(p);
                            }
                        }
                        self.hoi_chay = Some(Hop::ThucHien(h));
                    }
                    Chon::Ok => self.xac_nhan_thuc_hien(h),
                }
            }
            Some(Hop::ChuaThucHien(c)) => match ve_hop_chua(ctx, c) {
                ChonChua::DangMo => self.hoi_chay = Some(Hop::ChuaThucHien(c)),
                ChonChua::Dong => {}
                ChonChua::Duyet(y) => self.yeu_cau_duyet = Some(y),
            },
        }
        self.ve_bao_xong(ctx);
    }

    /// Đặt báo nhỏ "xong" (góc dưới phải, 4 giây).
    pub(super) fn bao_xong(&mut self, chu: impl Into<String>) {
        self.toast_xong = Some((chu.into(), Instant::now()));
    }

    fn ve_bao_xong(&mut self, ctx: &egui::Context) {
        let Some((chu, t)) = &self.toast_xong else { return };
        if t.elapsed() >= THOI_BAO_XONG {
            self.toast_xong = None;
            return;
        }
        let man = ctx.content_rect();
        egui::Area::new(egui::Id::unique("xg_bao_xong")).order(egui::Order::Foreground).pivot(egui::Align2::RIGHT_BOTTOM).fixed_pos(egui::pos2(man.right() - 18.0, man.bottom() - 56.0)).interactable(false).show(ctx, |ui| {
            egui::Frame::new().fill(egui::Color32::from_rgb(0x15, 0x80, 0x3D)).corner_radius(6).inner_margin(egui::Margin::symmetric(14, 8)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    dau_tich(ui, egui::Color32::WHITE);
                    ui.label(egui::RichText::new(chu).size(12.5).color(egui::Color32::WHITE));
                });
            });
        });
        ctx.request_repaint_after(Duration::from_millis(200));
    }
}
