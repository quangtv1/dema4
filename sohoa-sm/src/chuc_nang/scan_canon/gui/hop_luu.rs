//! Hộp "Lưu PDF" (thư mục, tiền tố, cách chia file, chuyển sang Bóc tách, tóm tắt số trang / số PDF / số lượt) và hộp
//! hỏi khi còn trang nghi trắng chưa duyệt.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError};

use eframe::egui::{self, Color32, Margin, RichText};

use crate::chuc_nang::scan_canon::core::ho_so::{ChiaFile, HoSoQuet};
use crate::chuc_nang::scan_canon::core::xuat;
use crate::chung::luu_tru_s3::kho_dang_nhap::KhoDangNhap;
use crate::giao_dien::chu_de::{la_co_dien, MD_CHU, MD_CHU_PHU, MD_XANH};
use crate::giao_dien::kho_dam_may::{self, LuaChonNoi};
use crate::giao_dien::chon_thu_muc::chon_thu_muc_nen;
use crate::giao_dien::hop_thuc_hien::{self as ht, KetQuaHop, KieuBao, KieuNutHop, NutHop};
use crate::giao_dien::khung_hop as kh;
use crate::giao_dien::rh::{self, KieuNut};

/// Con số hiển thị trong hộp Lưu (tính từ lô và cách chia đang chọn).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct TomTatLuu {
    pub so_trang: usize,
    /// Trang đã gán B (bỏ).
    pub bo_b: usize,
    /// Trang đã gán C (giữ có chủ ý).
    pub giu_c: usize,
    pub so_trang_pdf: usize,
    /// Số PDF nếu lưu theo "mỗi lần nạp".
    pub so_pdf_moi_lan: usize,
    /// Số PDF nếu gộp cả lô.
    pub so_pdf_gop: usize,
    pub so_lan_nap: usize,
}

impl TomTatLuu {
    pub fn so_pdf(&self, chia: ChiaFile) -> usize {
        match chia {
            ChiaFile::MoiLanNap => self.so_pdf_moi_lan,
            ChiaFile::GopToiKhiLuu => self.so_pdf_gop,
        }
    }
}

pub(crate) fn tom_tat(lo: &crate::chuc_nang::scan_canon::core::lo::Lo) -> TomTatLuu {
    use crate::chuc_nang::scan_canon::core::lo::Nhan;
    let theo = |chia| xuat::chia(lo, &HoSoQuet { chia, ..lo.ho_so.clone() }).len();
    let mut lan: Vec<u32> = lo.trang.iter().map(|t| t.lan_nap).collect();
    lan.sort_unstable();
    lan.dedup();
    TomTatLuu {
        so_trang: lo.trang.len(),
        bo_b: lo.trang.iter().filter(|t| t.nhan == Some(Nhan::Trang)).count(),
        giu_c: lo.trang.iter().filter(|t| t.nhan == Some(Nhan::NoiDung)).count(),
        so_trang_pdf: lo.chon_trang_xuat().len(),
        so_pdf_moi_lan: theo(ChiaFile::MoiLanNap),
        so_pdf_gop: theo(ChiaFile::GopToiKhiLuu),
        so_lan_nap: lan.len(),
    }
}

/// Tên PDF dự kiến: "scan_0001.pdf" hoặc "scan_0001.pdf … scan_0003.pdf".
pub(crate) fn ten_du_kien(thu_muc: &str, tien_to: &str, so_pdf: usize) -> String {
    let dau: PathBuf = xuat::ten_tiep(Path::new(thu_muc.trim()), tien_to);
    let ten = dau.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    if so_pdf <= 1 {
        return ten;
    }
    // "<tiền tố>_0007.pdf": số là bốn chữ số trước ".pdf"
    let cuoi = ten.strip_suffix(".pdf").and_then(|g| g.rsplit_once('_')).and_then(|(tt, so)| so.parse::<u32>().ok().map(|n| format!("{tt}_{:04}.pdf", n + so_pdf as u32 - 1)));
    match cuoi {
        Some(c) => format!("{ten} … {c}"),
        None => ten,
    }
}

pub(crate) enum KetQuaLuu {
    Mo,
    Huy,
    Luu,
    /// Chọn nơi lưu khác ở menu "Đổi…" (hộp vẫn mở).
    DoiNoiLuu(LuaChonNoi),
}

/// Nơi tải lên hiện tại và các kho có thể đổi sang.
pub(crate) struct NoiLuuHien<'a> {
    /// "Tên kho · s3://bucket/thư-mục"; `None` khi chỉ lưu ở ổ cứng.
    pub dich_may: Option<&'a str>,
    pub ds_kho: &'a [KhoDangNhap],
    pub ma_dang_chon: Option<&'a str>,
    /// Kho khoá truy cập (để hiện trạng thái khoá từng kho trong menu).
    pub bm: &'a dyn crate::chung::luu_tru_s3::bi_mat::KhoBiMat,
}

/// Nút "Đổi…" và menu chọn nơi lưu ở hàng "Tải lên" của hộp.
fn nut_doi_noi_luu(ui: &mut egui::Ui, noi: &NoiLuuHien, nut: impl FnOnce(&mut egui::Ui) -> egui::Response) -> Option<LuaChonNoi> {
    let r = nut(ui);
    kho_dam_may::menu_noi_luu(&r, Some(("Ổ cứng (không tải lên)", noi.dich_may.is_none())), noi.ds_kho, noi.ma_dang_chon, noi.bm)
}

pub(crate) struct HopLuu {
    pub thu_muc: String,
    pub tien_to: String,
    pub chia: ChiaFile,
    pub mo_boc_tach: bool,
    chon_tm: Option<Receiver<Option<PathBuf>>>,
}

impl HopLuu {
    pub fn tu_ho_so(h: &HoSoQuet, thu_muc: &str) -> Self {
        Self { thu_muc: thu_muc.to_string(), tien_to: h.tien_to.clone(), chia: h.chia, mo_boc_tach: h.mo_boc_tach, chon_tm: None }
    }

    pub fn hop_le(&self, t: &TomTatLuu) -> bool {
        !self.thu_muc.trim().is_empty() && t.so_pdf(self.chia) > 0
    }

    /// `noi`: nơi tải lên sau khi lưu (kho · bucket/thư mục) và các kho có thể đổi sang.
    pub fn ve(&mut self, ctx: &egui::Context, t: &TomTatLuu, luot: Option<(u32, u32)>, noi: &NoiLuuHien) -> KetQuaLuu {
        self.nhan_thu_muc();
        if !la_co_dien(ctx) {
            return self.ve_red_hat(ctx, t, luot, noi);
        }
        self.ve_co_dien(ctx, t, luot, noi)
    }

    /// Nhận thư mục người dùng vừa chọn ở hộp chọn thư mục của hệ điều hành (chạy nền).
    fn nhan_thu_muc(&mut self) {
        if let Some(n) = &self.chon_tm {
            match n.try_recv() {
                Ok(p) => {
                    self.chon_tm = None;
                    if let Some(p) = p {
                        self.thu_muc = p.display().to_string();
                    }
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => self.chon_tm = None,
            }
        }
    }

    fn ve_co_dien(&mut self, ctx: &egui::Context, t: &TomTatLuu, luot: Option<(u32, u32)>, noi: &NoiLuuHien) -> KetQuaLuu {
        let mut ket = KetQuaLuu::Mo;
        let dich_may = noi.dich_may;
        let so_pdf = t.so_pdf(self.chia);
        let hop_le = self.hop_le(t);
        let ph = kh::hop(ctx, "sc_hop_luu", 560.0, "Lưu PDF", |ui| {
            egui::Frame::new().inner_margin(Margin::symmetric(16, 12)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
                let nhan = |ui: &mut egui::Ui, chu: &str| {
                    ui.add_sized([crate::giao_dien::chu_de::co(86.0), crate::giao_dien::chu_de::khung(24.0)], egui::Label::new(RichText::new(chu).size(crate::giao_dien::chu_de::co(12.0)).color(MD_CHU_PHU)));
                };
                ui.horizontal(|ui| {
                    nhan(ui, if dich_may.is_some() { "Trên máy" } else { "Thư mục" });
                    let rong = ui.available_width() - crate::giao_dien::chu_de::co(78.0);
                    ui.add_sized([rong, crate::giao_dien::chu_de::khung(24.0)], kh::o_nhap(&mut self.thu_muc).hint_text("Chọn thư mục lưu PDF"));
                    if ui.add(kh::nut_chan("Chọn…")).clicked() && self.chon_tm.is_none() {
                        self.chon_tm = Some(chon_thu_muc_nen(&self.thu_muc, ui.ctx()));
                    }
                });
                ui.horizontal(|ui| {
                    nhan(ui, "Tải lên");
                    let chu = match dich_may {
                        Some(d) => format!("{d} — tải sau khi lưu xong; lỗi mạng không làm mất file trên máy"),
                        None => "Không tải lên: chỉ lưu ở ổ cứng".to_string(),
                    };
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if let Some(l) = nut_doi_noi_luu(ui, noi, |ui| ui.add(kh::nut_chan("Đổi…")).on_hover_text("Chọn Ổ cứng hoặc một kho đã đăng nhập")) {
                            ket = KetQuaLuu::DoiNoiLuu(l);
                        }
                        ui.add(egui::Label::new(RichText::new(chu).size(crate::giao_dien::chu_de::co(11.5)).color(MD_CHU)).wrap());
                    });
                });
                ui.horizontal(|ui| {
                    nhan(ui, "Tiền tố");
                    let rong = ui.available_width();
                    ui.add_sized([rong, crate::giao_dien::chu_de::khung(24.0)], kh::o_nhap(&mut self.tien_to));
                });
                ui.horizontal(|ui| {
                    nhan(ui, "");
                    let ten = if self.thu_muc.trim().is_empty() { String::new() } else { ten_du_kien(&self.thu_muc, &self.tien_to, so_pdf) };
                    let chu = if ten.is_empty() { "Tên file: <tiền tố>_NNNN.pdf — trùng tên thì tăng số, không ghi đè".to_string() } else { format!("Ra: {ten} · trùng tên thì tăng số, không ghi đè") };
                    ui.add(egui::Label::new(RichText::new(chu).size(crate::giao_dien::chu_de::co(11.5)).color(MD_CHU_PHU)).wrap());
                });
                ui.horizontal_top(|ui| {
                    nhan(ui, "Chia file");
                    ui.vertical(|ui| {
                        kh::o_radio(ui, &mut self.chia, ChiaFile::MoiLanNap, &format!("Mỗi lần nạp giấy = 1 PDF ({} file, {} lần nạp)", t.so_pdf_moi_lan, t.so_lan_nap));
                        kh::o_radio(ui, &mut self.chia, ChiaFile::GopToiKhiLuu, "Gộp tất cả thành 1 PDF");
                        ui.label(RichText::new("Muốn tách theo tờ index thì dùng chức năng Tách văn bản sau khi lưu.").size(crate::giao_dien::chu_de::co(11.5)).color(MD_CHU_PHU));
                    });
                });
                ui.horizontal(|ui| {
                    nhan(ui, "Định dạng");
                    ui.label(RichText::new("PDF — ảnh JPEG giữ nguyên chất lượng quét, không nén lại").size(crate::giao_dien::chu_de::co(11.5)).color(MD_CHU_PHU));
                });
                egui::Frame::new().fill(Color32::from_rgb(0xf5, 0xf6, 0xf7)).corner_radius(4).inner_margin(Margin::symmetric(10, 7)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let mut s = format!("{} trang quét", t.so_trang);
                    if t.bo_b > 0 {
                        s += &format!(" · bỏ {} trang Trắng (B)", t.bo_b);
                    }
                    if t.giu_c > 0 {
                        s += &format!(" · giữ {} (C)", t.giu_c);
                    }
                    s += &format!(" → {} trang trong {} PDF", t.so_trang_pdf, so_pdf);
                    ui.label(RichText::new(s).size(crate::giao_dien::chu_de::co(12.0)).color(MD_CHU));
                });
                let mut mo = self.mo_boc_tach;
                ui.horizontal(|ui| {
                    nhan(ui, "");
                    kh::o_tick(ui, &mut mo, "Chuyển sang Bóc tách sau khi lưu");
                });
                self.mo_boc_tach = mo;
                ui.horizontal(|ui| {
                    nhan(ui, "");
                    ui.add(egui::Label::new(RichText::new("Bóc tách chạy với các PDF vừa lưu (nếu đã chọn loại tài liệu và mô hình) và tự tính lượt của Bóc tách.").size(crate::giao_dien::chu_de::co(11.5)).color(MD_CHU_PHU)).wrap());
                });
                egui::Frame::new().fill(Color32::from_rgb(0xff, 0xfb, 0xeb)).stroke(egui::Stroke::new(1.0, Color32::from_rgb(0xfd, 0xe6, 0x8a))).corner_radius(4).inner_margin(Margin::symmetric(10, 7)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let con = luot.map(|(da, han)| format!(" (còn {})", han.saturating_sub(da)));
                    let s = format!("Mỗi PDF tính 1 lượt. Lần lưu này dùng {so_pdf} lượt{}. Quét mà chưa lưu, hay bỏ lô, thì không tính.", con.unwrap_or_default());
                    ui.add(egui::Label::new(RichText::new(s).size(crate::giao_dien::chu_de::co(12.0)).color(Color32::from_rgb(0x78, 0x35, 0x0f))).wrap());
                });
            });
            kh::chan(ui, |ui| {
                ui.label(RichText::new("Enter = Lưu · Esc = Huỷ").size(crate::giao_dien::chu_de::co(11.5)).color(MD_CHU_PHU));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let nhan = format!("Lưu {so_pdf} PDF");
                    if ui.add_enabled(hop_le, kh::nut_chan_mau(&nhan, mau_chinh(ui))).clicked() {
                        ket = KetQuaLuu::Luu;
                    }
                    if ui.add(kh::nut_chan("Huỷ")).clicked() {
                        ket = KetQuaLuu::Huy;
                    }
                });
            });
        });
        if matches!(ket, KetQuaLuu::Mo) {
            if ph.should_close() {
                ket = KetQuaLuu::Huy;
            } else if hop_le && ctx.input(|i| i.key_pressed(egui::Key::Enter)) {
                ket = KetQuaLuu::Luu;
            }
        }
        ket
    }
}

impl HopLuu {
    /// Hộp xác nhận kiểu Red Hat: ô thư mục, tiền tố, cách chia, bảng tóm tắt và ô báo lượt; nút Huỷ / Lưu n PDF.
    fn ve_red_hat(&mut self, ctx: &egui::Context, t: &TomTatLuu, luot: Option<(u32, u32)>, noi: &NoiLuuHien) -> KetQuaLuu {
        let dich_may = noi.dich_may;
        let mut doi_noi = None;
        let so_pdf = t.so_pdf(self.chia);
        let hop_le = self.hop_le(t);
        let nhan_luu = format!("Lưu {so_pdf} PDF");
        let ten = if self.thu_muc.trim().is_empty() { String::new() } else { ten_du_kien(&self.thu_muc, &self.tien_to, so_pdf) };
        let mut mo_chon = false;
        let kq = ht::hop(
            ctx,
            "sc_hop_luu",
            "Lưu PDF",
            |ui| {
                ten_hop(ui, "Lưu PDF");
                truong(ui, if dich_may.is_some() { "Trên máy" } else { "Thư mục" }, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let rong = (ui.available_width() - rh::rong_nut(ui.painter(), "Chọn…", &rh::dam(13.0), None, 14.0) - 8.0).max(80.0);
                        ui.add_sized([rong, rh::cao(ui.ctx(), 32.0)], o_nhap_rh(&mut self.thu_muc).hint_text("Chọn thư mục lưu PDF"));
                        mo_chon = rh::nut_xep(ui, "Chọn…", None, KieuNut::Vien, true, 32.0).clicked();
                    });
                });
                truong(ui, "Tải lên", |ui| {
                    let chu = match dich_may {
                        Some(d) => format!("{d} — tải sau khi lưu xong; lỗi mạng không làm mất file trên máy"),
                        None => "Không tải lên: chỉ lưu ở ổ cứng".to_string(),
                    };
                    ht::ghi_chu(ui, &chu, rh::CHU_PHU);
                    if let Some(l) = nut_doi_noi_luu(ui, noi, |ui| rh::nut_xep(ui, "Đổi…", None, KieuNut::Vien, true, 28.0).on_hover_text("Chọn Ổ cứng hoặc một kho đã đăng nhập")) {
                        doi_noi = Some(l);
                    }
                });
                truong(ui, "Tiền tố", |ui| {
                    ui.add_sized([ui.available_width(), rh::cao(ui.ctx(), 32.0)], o_nhap_rh(&mut self.tien_to));
                });
                let ra = if ten.is_empty() { "Tên file: <tiền tố>_NNNN.pdf — trùng tên thì tăng số, không ghi đè".to_string() } else { format!("Ra: {ten} · trùng tên thì tăng số, không ghi đè") };
                truong(ui, "", |ui| ht::ghi_chu(ui, &ra, rh::CHU_PHU));
                truong(ui, "Chia file", |ui| {
                    ui.spacing_mut().item_spacing.y = 6.0;
                    kh::o_radio(ui, &mut self.chia, ChiaFile::MoiLanNap, &format!("Mỗi lần nạp giấy = 1 PDF ({} file, {} lần nạp)", t.so_pdf_moi_lan, t.so_lan_nap));
                    kh::o_radio(ui, &mut self.chia, ChiaFile::GopToiKhiLuu, "Gộp tất cả thành 1 PDF");
                    ht::ghi_chu(ui, "Muốn tách theo tờ index thì dùng chức năng Tách văn bản sau khi lưu.", rh::CHU_PHU);
                });
                let mut trang = format!("*{}* quét", t.so_trang);
                if t.bo_b > 0 {
                    trang += &format!(" · bỏ *{}* trắng (B)", t.bo_b);
                }
                if t.giu_c > 0 {
                    trang += &format!(" · giữ *{}* (C)", t.giu_c);
                }
                trang += &format!(" · ghi *{}* trang", t.so_trang_pdf);
                ht::kv(ui, &[("File tạo ra", format!("*{so_pdf}* PDF{}", if ten.is_empty() { String::new() } else { format!(": {ten}") })), ("Trang", trang), ("Định dạng", "PDF, ảnh JPEG giữ nguyên chất lượng quét".to_string())]);
                let mut mo = self.mo_boc_tach;
                kh::o_tick(ui, &mut mo, "Chuyển sang Bóc tách sau khi lưu");
                self.mo_boc_tach = mo;
                ht::ghi_chu(ui, "Bóc tách chạy với các PDF vừa lưu (nếu đã chọn loại tài liệu và mô hình) và tự tính lượt của Bóc tách.", rh::CHU_PHU);
                let con = luot.map(|(da, han)| format!(" (còn {})", han.saturating_sub(da)));
                ht::bao(ui, KieuBao::Vang, &format!("Mỗi PDF tính 1 lượt. Lần lưu này dùng *{so_pdf}* lượt{}. Quét mà chưa lưu, hay bỏ lô, thì không tính.", con.unwrap_or_default()));
                if !hop_le {
                    ht::bao(ui, KieuBao::Do, if self.thu_muc.trim().is_empty() { "Chọn thư mục lưu PDF trước khi lưu." } else { "Không có PDF nào để lưu." });
                }
            },
            "Enter = Lưu · Esc = Huỷ",
            &[NutHop::moi("Huỷ", KieuNutHop::Vien), NutHop::moi(&nhan_luu, KieuNutHop::Chinh).icon("luu")],
        );
        if mo_chon && self.chon_tm.is_none() {
            self.chon_tm = Some(chon_thu_muc_nen(&self.thu_muc, ctx));
        }
        if let Some(l) = doi_noi {
            return KetQuaLuu::DoiNoiLuu(l);
        }
        match kq {
            Some(KetQuaHop::Nut(1)) if hop_le => KetQuaLuu::Luu,
            Some(KetQuaHop::Nut(0) | KetQuaHop::Dong) => KetQuaLuu::Huy,
            _ if hop_le && ctx.input(|i| i.key_pressed(egui::Key::Enter)) => KetQuaLuu::Luu,
            _ => KetQuaLuu::Mo,
        }
    }
}

/// Tên hộp cho trình đọc màn hình (tiêu đề của hộp Red Hat được vẽ thẳng, không phải widget).
pub(crate) fn ten_hop(ui: &mut egui::Ui, tieu_de: &str) {
    let r = egui::Rect::from_min_size(ui.cursor().min, egui::vec2(1.0, 1.0));
    ui.interact(r, ui.scope_id().with(("sc_ten_hop", tieu_de)), egui::Sense::hover()).widget_info(|| egui::WidgetInfo::labeled(egui::Role::Heading, true, tieu_de));
}

/// Một hàng của hộp: nhãn xám bên trái (rộng cố định), nội dung bên phải.
fn truong(ui: &mut egui::Ui, nhan: &str, noi_dung: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 12.0;
        let w = crate::giao_dien::chu_de::khung(96.0);
        ui.allocate_ui(egui::vec2(w, 0.0), |ui| {
            ui.set_width(w);
            if !nhan.is_empty() {
                ui.label(RichText::new(nhan).font(rh::chu(13.5)).color(rh::CHU_PHU));
            }
        });
        ui.vertical(|ui| {
            ui.set_width(ui.available_width());
            noi_dung(ui);
        });
    });
}

/// Ô nhập một dòng kiểu Red Hat: chữ 13,5, cao 32.
fn o_nhap_rh(s: &mut String) -> egui::TextEdit<'_> {
    egui::TextEdit::singleline(s).font(rh::chu(13.5)).margin(Margin::symmetric(10, 6)).align(egui::Align2::LEFT_CENTER)
}

pub(crate) enum LuaChonNghi {
    Mo,
    Huy,
    GiuHet,
    BoHet,
    Xem,
}

/// Hộp hỏi khi bấm Lưu mà còn trang nghi trắng chưa duyệt. `chac` = trang máy chắc là trắng, `nghi` = trang chỉ nghi.
pub(crate) fn hop_hoi_nghi(ctx: &egui::Context, chac: usize, nghi: usize) -> LuaChonNghi {
    if !la_co_dien(ctx) {
        return hop_hoi_nghi_red_hat(ctx, chac, nghi);
    }
    let mut ket = LuaChonNghi::Mo;
    let ph = kh::hop(ctx, "sc_hoi_nghi", 460.0, format!("Còn {} trang nghi trắng chưa duyệt", chac + nghi), |ui| {
        egui::Frame::new().inner_margin(Margin::symmetric(16, 14)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 8.0;
            ui.add(egui::Label::new(RichText::new("Trang nghi trắng không bị bỏ khi chưa có nhãn. Chọn cách xử lý trước khi lưu:").size(crate::giao_dien::chu_de::co(13.0)).color(MD_CHU)).wrap());
            ui.label(RichText::new(format!("{chac} trang máy chắc là trắng · {nghi} trang chỉ có số trang hoặc dấu mờ.")).size(crate::giao_dien::chu_de::co(11.5)).color(MD_CHU_PHU));
        });
        kh::chan(ui, |ui| {
            if ui.add(kh::nut_chan("Huỷ")).clicked() {
                ket = LuaChonNghi::Huy;
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add(kh::nut_chan_mau("Xem từng trang", mau_chinh(ui))).clicked() {
                    ket = LuaChonNghi::Xem;
                }
                if ui.add(kh::nut_chan("Bỏ hết (B)")).clicked() {
                    ket = LuaChonNghi::BoHet;
                }
                if ui.add(kh::nut_chan("Giữ hết (C)")).clicked() {
                    ket = LuaChonNghi::GiuHet;
                }
            });
        });
    });
    if matches!(ket, LuaChonNghi::Mo) && ph.should_close() {
        ket = LuaChonNghi::Huy;
    }
    ket
}

fn hop_hoi_nghi_red_hat(ctx: &egui::Context, chac: usize, nghi: usize) -> LuaChonNghi {
    let tieu_de = format!("Còn {} trang nghi trắng chưa duyệt", chac + nghi);
    let kq = ht::hop(
        ctx,
        "sc_hoi_nghi",
        &tieu_de,
        |ui| {
            ten_hop(ui, &tieu_de);
            ht::doan(ui, "Trang nghi trắng không bị bỏ khi chưa có nhãn. Chọn cách xử lý trước khi lưu:");
            ht::bao(ui, KieuBao::Vang, &format!("*{chac}* trang máy chắc là trắng · *{nghi}* trang chỉ có số trang hoặc dấu mờ."));
        },
        "",
        &[NutHop::moi("Huỷ", KieuNutHop::Vien), NutHop::moi("Giữ hết (C)", KieuNutHop::Vien), NutHop::moi("Bỏ hết (B)", KieuNutHop::Vien), NutHop::moi("Xem từng trang", KieuNutHop::Chinh)],
    );
    match kq {
        Some(KetQuaHop::Nut(1)) => LuaChonNghi::GiuHet,
        Some(KetQuaHop::Nut(2)) => LuaChonNghi::BoHet,
        Some(KetQuaHop::Nut(3)) => LuaChonNghi::Xem,
        Some(KetQuaHop::Nut(_) | KetQuaHop::Dong) => LuaChonNghi::Huy,
        None => LuaChonNghi::Mo,
    }
}

/// Hộp "Đang lưu PDF" kiểu Red Hat: phần trăm, thanh tiến độ thật (số PDF đã ghi / tổng) và nút Dừng lưu.
/// Trả về `true` khi bấm Dừng lưu.
pub(crate) fn hop_dang_luu_red_hat(ctx: &egui::Context, xong: usize, tong: usize) -> bool {
    let phan = if tong == 0 { 0.0 } else { xong as f32 / tong as f32 };
    let kq = ht::hop(
        ctx,
        "sc_dang_luu",
        "Đang lưu PDF",
        |ui| {
            ten_hop(ui, "Đang lưu PDF");
            ht::tien_do(ui, phan, rh::mau_cn(ui.ctx(), rh::M_SCAN).m, &format!("{xong}/{tong} PDF"), &format!("Đã ghi {xong} / {tong} PDF"));
        },
        "",
        &[NutHop::moi("Dừng lưu", KieuNutHop::Do).icon("dung")],
    );
    matches!(kq, Some(KetQuaHop::Nut(0)))
}

/// Hộp báo lỗi kiểu Red Hat: `tieu_de`, nội dung `noi_dung` trong ô báo đỏ, nút Đóng. Trả về `true` khi đóng.
pub(crate) fn hop_loi_red_hat(ctx: &egui::Context, id: &'static str, tieu_de: &str, noi_dung: &str) -> bool {
    let kq = ht::hop(
        ctx,
        id,
        tieu_de,
        |ui| {
            ten_hop(ui, tieu_de);
            ht::bao(ui, KieuBao::Do, noi_dung);
        },
        "",
        &[NutHop::moi("Đóng", KieuNutHop::Chinh)],
    );
    kq.is_some()
}

/// Hộp hỏi bỏ lô kiểu Red Hat: nút Bỏ lô (đỏ, không hoàn tác được) / Huỷ. `Some(true)` = bỏ, `Some(false)` = huỷ.
pub(crate) fn hop_bo_lo_red_hat(ctx: &egui::Context, so_trang: usize) -> Option<bool> {
    let kq = ht::hop(
        ctx,
        "sc_hoi_bo",
        "Bỏ lô này?",
        |ui| {
            ten_hop(ui, "Bỏ lô này?");
            ht::bao(ui, KieuBao::Do, &format!("Lô có *{so_trang}* trang chưa lưu sẽ bị xoá khỏi máy. Không thể khôi phục."));
        },
        "",
        &[NutHop::moi("Huỷ", KieuNutHop::Vien), NutHop::moi("Bỏ lô", KieuNutHop::Do)],
    );
    match kq {
        Some(KetQuaHop::Nut(1)) => Some(true),
        Some(_) => Some(false),
        None => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ten_du_kien_theo_so_pdf_va_khong_de_file_co_san() {
        let d = std::env::temp_dir().join(format!("dema4_sc_hop_luu_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let t = d.display().to_string();
        assert_eq!(ten_du_kien(&t, "scan", 1), "scan_0001.pdf");
        assert_eq!(ten_du_kien(&t, "scan", 3), "scan_0001.pdf … scan_0003.pdf");
        std::fs::write(d.join("scan_0007.pdf"), b"x").unwrap();
        assert_eq!(ten_du_kien(&t, "scan", 2), "scan_0008.pdf … scan_0009.pdf");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn hop_le_can_thu_muc_va_it_nhat_mot_pdf() {
        let h = HopLuu::tu_ho_so(&HoSoQuet::mac_dinh(), "");
        let co_pdf = TomTatLuu { so_pdf_moi_lan: 2, so_pdf_gop: 1, ..Default::default() };
        assert!(!h.hop_le(&co_pdf), "chưa có thư mục");
        let h = HopLuu { thu_muc: "/x".into(), ..h };
        assert!(h.hop_le(&co_pdf));
        assert!(!h.hop_le(&TomTatLuu::default()), "không có PDF nào để lưu");
        assert_eq!(co_pdf.so_pdf(ChiaFile::GopToiKhiLuu), 1);
    }
}

/// Màu nút chính của hộp: xanh lá ở Cổ điển, xanh dương ở Red Hat.
fn mau_chinh(ui: &egui::Ui) -> egui::Color32 {
    if la_co_dien(ui.ctx()) { egui::Color32::from_rgb(0x15, 0x80, 0x3d) } else { MD_XANH }
}
