//! Hộp "Lưu PDF" (thư mục, tiền tố, cách chia file, chuyển sang Bóc tách, tóm tắt số trang / số PDF / số lượt) và hộp
//! hỏi khi còn trang nghi trắng chưa duyệt.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError};

use eframe::egui::{self, Color32, Margin, RichText};

use crate::chuc_nang::scan_canon::core::ho_so::{ChiaFile, HoSoQuet};
use crate::chuc_nang::scan_canon::core::xuat;
use crate::giao_dien::chu_de::{la_co_dien, MD_CHU, MD_CHU_PHU, MD_XANH};
use crate::giao_dien::chon_thu_muc::chon_thu_muc_nen;
use crate::giao_dien::khung_hop as kh;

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

    /// `dich_may`: nơi tải lên sau khi lưu ("Amazon S3 · bucket/tiền-tố"); `None` khi chỉ lưu ở ổ cứng.
    pub fn ve(&mut self, ctx: &egui::Context, t: &TomTatLuu, luot: Option<(u32, u32)>, dich_may: Option<&str>) -> KetQuaLuu {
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
        let mut ket = KetQuaLuu::Mo;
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
                if let Some(d) = dich_may {
                    ui.horizontal(|ui| {
                        nhan(ui, "Tải lên");
                        ui.add(egui::Label::new(RichText::new(format!("{d} — tải sau khi lưu xong; lỗi mạng không làm mất file trên máy")).size(crate::giao_dien::chu_de::co(11.5)).color(MD_CHU)).wrap());
                    });
                }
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

pub(crate) enum LuaChonNghi {
    Mo,
    Huy,
    GiuHet,
    BoHet,
    Xem,
}

/// Hộp hỏi khi bấm Lưu mà còn trang nghi trắng chưa duyệt. `chac` = trang máy chắc là trắng, `nghi` = trang chỉ nghi.
pub(crate) fn hop_hoi_nghi(ctx: &egui::Context, chac: usize, nghi: usize) -> LuaChonNghi {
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
