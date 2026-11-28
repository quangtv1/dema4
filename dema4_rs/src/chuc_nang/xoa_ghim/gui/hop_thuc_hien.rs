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

use eframe::egui;

use super::hop::{chan_xg, chu_tieu_de, doan_dam, hop_xg, nut_hop, CAO_TIEU_DE_HOP};
use super::thiet_ke as tk;
use super::widget::{font, font_dam};
use super::ManXoaGhim;
use crate::chuc_nang::xoa_ghim::loi::kho::{CauHinhGhi, KieuGhi};
use crate::chuc_nang::xoa_ghim::loi::{lo, quet};
use crate::giao_dien::chu_de::{CHU, CHU_PHU};
use crate::giao_dien::dinh_dang::so_nguyen;
use crate::giao_dien::khung_hop;

/// Thẻ cách lưu: thường / đang chọn / Ghi đè đang chọn; vòng radio chưa chọn; mô tả đỏ của Ghi đè.
const VIEN_THE: egui::Color32 = egui::Color32::from_rgb(0xE5, 0xE7, 0xEB);
const VIEN_THE_CHON: egui::Color32 = egui::Color32::from_rgb(0x93, 0xC5, 0xFD);
const NEN_THE_CHON: egui::Color32 = egui::Color32::from_rgb(0xEF, 0xF6, 0xFF);
const VIEN_THE_DO: egui::Color32 = egui::Color32::from_rgb(0xFC, 0xA5, 0xA5);
const NEN_THE_DO: egui::Color32 = egui::Color32::from_rgb(0xFE, 0xF2, 0xF2);
const VIEN_RADIO: egui::Color32 = egui::Color32::from_rgb(0x76, 0x76, 0x76);
const DO_MO_TA: egui::Color32 = egui::Color32::from_rgb(0xB9, 0x1C, 0x1C);
/// Nút "Duyệt Nghi trắng" xanh lá như thanh hỏi.
const XANH_DUYET: egui::Color32 = egui::Color32::from_rgb(0x00, 0x80, 0x00);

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
    let ph = hop_xg(ctx, "xg_thuc_hien", 480.0, CAO_TIEU_DE_HOP, egui::Color32::WHITE, |ui| chu_tieu_de(ui, "Thực hiện xoá ghim / crop / xoay", CHU), |ui| {
        egui::Frame::new().inner_margin(egui::Margin { left: 18, right: 18, top: 14, bottom: 14 }).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 12.0;
            // "**18** file đã tick · **13** file có chỉnh sửa · **5** file không sửa"
            let mut job = egui::text::LayoutJob::default();
            for (i, (so, chu)) in [(n, " file đã tick"), (m, " file có chỉnh sửa"), (k, " file không sửa")].into_iter().enumerate() {
                if i > 0 {
                    job.append(" · ", 0.0, egui::TextFormat::simple(font(tk::CHU_CO), CHU));
                }
                job.append(&so_nguyen(so), 0.0, egui::TextFormat::simple(font_dam(tk::CHU_CO), CHU));
                job.append(chu, 0.0, egui::TextFormat::simple(font(tk::CHU_CO), CHU));
            }
            ui.label(job).on_hover_text("Có chỉnh sửa = chưa chạy, vùng / xoay / cắt / trang bỏ đã đổi từ lần chạy trước, hoặc mất kết quả.\nKhông sửa = đã chạy đúng cấu hình hiện tại.");
            let mut luu = h.che_do();
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                ui.label(egui::RichText::new("Lưu kết quả").font(font_dam(12.0)).color(CHU_PHU));
                if the_luu(ui, &mut luu, CheDoLuu::ThuMucRieng, thu_muc_ra, CHU_PHU, true) {
                    chon = Chon::DoiThuMuc;
                }
                the_luu(ui, &mut luu, CheDoLuu::CanhFileGoc, &format!("ghi {ten_goc}_xoaghim.pdf cạnh từng file gốc"), CHU_PHU, false);
                the_luu(ui, &mut luu, CheDoLuu::GhiDe, "Thay thẳng file nguồn, không hoàn tác được", DO_MO_TA, false);
            });
            h.dat_che_do(luu);
            if h.co_ca_hai() {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 14.0;
                    ui.label(egui::RichText::new("Xử lý:").font(font_dam(12.0)).color(CHU_PHU));
                    khung_hop::o_radio(ui, &mut h.tat_ca, false, &format!("Chỉ file có sửa ({})", so_nguyen(m)));
                    khung_hop::o_radio(ui, &mut h.tat_ca, true, &format!("Tất cả file đã tick ({})", so_nguyen(n)));
                });
            }
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                khung_hop::o_tick(ui, &mut h.nho, "Nhớ lựa chọn này");
                ui.label(egui::RichText::new("(chỉ chọn sẵn lần sau, hộp vẫn hiện)").font(font(tk::CHU_CO)).color(CHU_PHU));
            });
        });
        chan_xg(ui, |ui| {
            let so = so_nguyen(h.viec().len());
            let (chu, mau) = if h.ghi_de { (format!("Ghi đè & thực hiện ({so})"), tk::DO_NUT) } else { (format!("Thực hiện ({so})"), tk::XANH) };
            if nut_hop(ui, &chu, Some(mau)).clicked() {
                chon = Chon::Ok;
            }
            if nut_hop(ui, "Huỷ", None).clicked() {
                chon = Chon::Huy;
            }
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

/// Thẻ chọn cách lưu (`.hcR`): viền xám bo 6, đệm 7 10; đang chọn viền + nền xanh nhạt (Ghi đè: đỏ nhạt). Radio, tên
/// đậm, mô tả 11.5 một dòng; `doi` = thêm liên kết "Đổi…" canh phải. Bấm cả thẻ để chọn. `true` khi bấm "Đổi…".
fn the_luu(ui: &mut egui::Ui, luu: &mut CheDoLuu, gia_tri: CheDoLuu, mo_ta: &str, mau_mo_ta: egui::Color32, doi: bool) -> bool {
    let rong = ui.available_width();
    let on = *luu == gia_tri;
    let p = ui.painter().clone();
    let g_ten = p.layout_no_wrap(gia_tri.ten().to_owned(), font_dam(tk::CHU_CO), CHU);
    let g_doi = doi.then(|| p.layout_no_wrap("Đổi…".to_owned(), font(12.0), tk::XANH));
    let rong_doi = g_doi.as_ref().map_or(0.0, |g| g.size().x + 8.0);
    let mut job = egui::text::LayoutJob::simple_singleline(mo_ta.to_owned(), font(11.5), mau_mo_ta);
    job.wrap = egui::text::TextWrapping::truncate_at_width((rong - 2.0 - 20.0 - 13.0 - 8.0 - rong_doi).max(10.0));
    let g_mo_ta = p.layout_job(job);
    let cao = 1.0 + 7.0 + g_ten.size().y + 2.0 + g_mo_ta.size().y + 7.0 + 1.0;
    let (r, ph) = ui.allocate_exact_size(egui::vec2(rong, cao), egui::Sense::click());
    ph.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, on, gia_tri.ten()));
    let (vien, nen) = match (on, gia_tri) {
        (true, CheDoLuu::GhiDe) => (VIEN_THE_DO, NEN_THE_DO),
        (true, _) => (VIEN_THE_CHON, NEN_THE_CHON),
        (false, _) => (VIEN_THE, egui::Color32::WHITE),
    };
    p.rect(r, 6.0, nen, egui::Stroke::new(1.0, vien), egui::StrokeKind::Inside);
    // Radio 13 px, lệch xuống 2 px như prototype
    let c = egui::pos2(r.left() + 11.0 + 6.5, r.top() + 8.0 + 2.0 + 6.5);
    p.circle_filled(c, 6.5, egui::Color32::WHITE);
    if on {
        p.circle_stroke(c, 6.0, egui::Stroke::new(1.5, tk::XANH));
        p.circle_filled(c, 3.5, tk::XANH);
    } else {
        p.circle_stroke(c, 6.0, egui::Stroke::new(1.0, if ph.hovered() { CHU } else { VIEN_RADIO }));
    }
    let x = r.left() + 11.0 + 13.0 + 8.0;
    p.galley(egui::pos2(x, r.top() + 8.0), g_ten.clone(), CHU);
    p.galley(egui::pos2(x, r.top() + 8.0 + g_ten.size().y + 2.0), g_mo_ta, mau_mo_ta);
    let mut bam_doi = false;
    if let Some(g) = g_doi {
        let o = egui::Rect::from_min_size(egui::pos2(r.right() - 11.0 - g.size().x, r.top() + 8.0 + (g_ten.size().y - g.size().y) / 2.0), g.size());
        let pd = ui.interact(o, ui.scope_id().with(("xg_doi_thu_muc", gia_tri.ten())), egui::Sense::click());
        pd.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, "Đổi…"));
        let pd = pd.on_hover_text("Chọn thư mục kết quả khác").on_hover_cursor(egui::CursorIcon::PointingHand);
        p.galley(o.min, g, tk::XANH);
        if pd.hovered() {
            p.hline(o.x_range(), o.bottom() - 1.0, egui::Stroke::new(1.0, tk::XANH));
        }
        bam_doi = pd.clicked();
    }
    if ph.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if ph.clicked() && !bam_doi {
        *luu = gia_tri;
    }
    bam_doi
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
    let ph = hop_xg(ctx, "xg_chua_thuc_hien", 360.0, 40.0, egui::Color32::WHITE, |ui| chu_tieu_de(ui, "Chưa thực hiện được", CHU), |ui| {
        egui::Frame::new().inner_margin(egui::Margin::symmetric(16, 14)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            doan_dam(ui, &noi_dung);
        });
        chan_xg(ui, |ui| {
            if c.trang > 0 && nut_hop(ui, "Duyệt Nghi trắng", Some(XANH_DUYET)).clicked() {
                chon = ChonChua::Duyet(YeuCauDuyet::NghiTrang);
            }
            if c.xoay > 0 && nut_hop(ui, "Duyệt Nghi xoay", None).clicked() {
                chon = ChonChua::Duyet(YeuCauDuyet::NghiXoay);
            }
            if nut_hop(ui, "Đóng", None).clicked() {
                chon = ChonChua::Dong;
            }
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
            let ph = hop_xg(ctx, "xg_kiem_nghi", 360.0, 40.0, egui::Color32::WHITE, |ui| chu_tieu_de(ui, "Đang kiểm tra…", CHU), |ui| {
                egui::Frame::new().inner_margin(egui::Margin::symmetric(16, 14)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    doan_dam(ui, "Đang kiểm tra các trang Nghi trắng / Nghi xoay của file đã tick…");
                });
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
            egui::Frame::new().fill(egui::Color32::from_rgb(0x15, 0x80, 0x3D)).corner_radius(6).shadow(egui::Shadow { offset: [0, 4], blur: 14, spread: 0, color: egui::Color32::from_black_alpha(51) }).inner_margin(egui::Margin::symmetric(14, 8)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    dau_tich(ui, egui::Color32::WHITE);
                    ui.label(egui::RichText::new(chu).size(12.5).color(egui::Color32::WHITE));
                });
            });
        });
        ctx.request_repaint_after(Duration::from_millis(200));
    }
}
