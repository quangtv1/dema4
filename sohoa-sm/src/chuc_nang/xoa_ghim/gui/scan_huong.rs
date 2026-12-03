//! Nút **Scan hướng** của màn Xóa ghim = Phân tích lại của Tách: mỗi lần bấm chạy mô hình cho mọi trang của các file đã
//! tick (chỉ dùng kết quả của chính Xóa ghim, không đọc kho Tách).
//!
//! - Đang chuẩn bị / đang quét: bấm lại = dừng. Hộp tiến độ là modal nên đường dừng thực tế là nút Dừng / Esc trong hộp.
//! - File tick đã Scan có nhãn Trắng / Nội dung hay xác nhận xoay do người dùng: hỏi trước. Đồng ý → nhãn và xác nhận
//!   xoay của các file đó bị bỏ (bản duyệt rỗng có mốc, lịch sử hoàn tác bỏ); xoay / nghiêng / crop làm bằng thanh
//!   công cụ giữ nguyên. File chưa Scan lần nào giữ nhãn tay đã gán.
//! - Dừng giữa chừng: file xong hết trang có kết quả mới, file chưa xong giữ kết quả lần trước.

use std::path::PathBuf;
use std::sync::mpsc::{self, TryRecvError};
use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, Rect, Sense};

use super::hop::{chan_xg, chu_tieu_de, hop_xg, nut_hop, CAO_TIEU_DE_HOP};
use super::loc_trang::BoLoc;
use super::thiet_ke::{self as tk, XANH_XONG};
use super::widget::{font, font_dam};
use super::ManXoaGhim;
use crate::chuc_nang::xoa_ghim::core::kho as kho_xg;
use crate::chuc_nang::xoa_ghim::core::lo;
use crate::chuc_nang::xoa_ghim::core::quet::{self, FileQuet, GiaiDoan, PhienQuet, TienDo};
use crate::chung::kho::Id;
use crate::giao_dien::chu_de::{CHU, CHU_PHU};
use crate::giao_dien::dinh_dang::so_nguyen;

/// Hộp Scan hướng: tiêu đề khi chạy; nền tiêu đề khi xong; thanh tiến độ (nền, chạy, xong).
const TIEU_DE_QUET: &str = "Scan hướng: đang phân tích trang (hướng, trang trắng)…";
const NEN_QUET_XONG: Color32 = Color32::from_rgb(0xF0, 0xFD, 0xF4);
const NEN_TIEN_DO: Color32 = Color32::from_rgb(0xE5, 0xE7, 0xEB);
const XANH_TIEN_DO: Color32 = Color32::from_rgb(0x0D, 0x94, 0x88);
const XANH_TIEN_DO_XONG: Color32 = Color32::from_rgb(0x16, 0xA3, 0x4A);
/// Quét đang chạy: đọc lại dữ liệu Nghi chừng này một lần để số trang nghi cập nhật.
const NHIP_DOC_KHI_QUET: Duration = Duration::from_millis(700);

/// Hộp tiến độ Scan hướng.
pub(super) struct HopQuet {
    pub(super) phien: PhienQuet,
    pub(super) bat_dau: Instant,
    pub(super) tien: TienDo,
    /// Chỉ số file (trong `ds`) đưa vào quét, theo thứ tự.
    pub(super) vao: Vec<usize>,
    /// Quét đã kết thúc (xong / dừng) và đang chờ đọc lại dữ liệu Nghi lần cuối.
    pub(super) cho_doc: bool,
    /// Đã có dữ liệu cuối: hiện "Xong: …".
    pub(super) ket_thuc: Option<Duration>,
    pub(super) lan_doc: Instant,
    pub(super) da_quet_lan_doc: usize,
}

/// Kết quả chuẩn bị quét ở luồng nền: chỉ số file (trong `ds`) đã tick, cặp (nguồn, đích) tương ứng, id nội dung.
pub(super) type ChuanBiQuet = (Vec<usize>, Vec<(PathBuf, PathBuf)>, Vec<Option<Id>>);


impl ManXoaGhim {
    /// Bấm Scan hướng. Đang chuẩn bị / quét → dừng; file tick đã Scan có sửa tay → mở hộp hỏi; còn lại → chạy ngay.
    pub(super) fn bam_scan_huong(&mut self, ctx: &egui::Context) {
        if self.loc_nghi.dang_quet() {
            self.dung_quet();
            return;
        }
        if self.thu_muc.is_none() || self.chay.is_some() {
            return;
        }
        if self.loc_nhan.bang.co_sua_tay(&self.chon_chay) {
            self.loc_nghi.hoi_lam_lai = true;
            return;
        }
        self.chay_quet(ctx);
    }

    /// Dừng phiên đang quét (file chưa xong giữ kết quả lần trước) hoặc huỷ bước chuẩn bị.
    pub(super) fn dung_quet(&mut self) {
        if let Some(q) = &self.loc_nghi.quet {
            q.phien.dung();
        }
        self.loc_nghi.cho_quet = None;
    }

    /// Đồng ý phân tích lại: bỏ nhãn / xác nhận xoay của file tick đã Scan (ghi kho, bảng nhãn, lịch sử hoàn tác) rồi chạy.
    fn dong_y_lam_lai(&mut self, ctx: &egui::Context) {
        let ds = self.loc_nhan.id_da_quet_tick(&self.chon_chay);
        let ids: Vec<Id> = ds.iter().map(|d| d.1).collect();
        if let Err(e) = quet::bo_lam_lai(kho_xg::chung(), &ids, crate::chung::moc_sua::bay_gio_ms()) {
            self.loi = Some(format!("Chưa bỏ được nhãn cũ để phân tích lại: {e}"));
            return;
        }
        for (vao, _) in ds {
            let tt = self.thao_tac_rieng_hien(vao).to_vec();
            self.loc_nhan.bo_nhan(vao, &tt);
            if let Some(t) = self.tinh_trang.get_mut(vao) {
                t.trang_trang = self.loc_nhan.bang.trang_b(vao as u32);
            }
        }
        self.loc_nhan.bang.bo_lich_su();
        self.bo.bo_moi_buoc_duyet();
        self.lam_moi_ds();
        self.chay_quet(ctx);
    }

    /// Hộp hỏi "Scan hướng lại từ đầu?" khi file tick đã Scan có nhãn do người dùng gán.
    fn hop_hoi_lam_lai(&mut self, ctx: &egui::Context) {
        if !self.loc_nghi.hoi_lam_lai {
            return;
        }
        let (mut dong_y, mut huy) = (false, false);
        let ph = hop_xg(ctx, "xg_hoi_lam_lai", 440.0, CAO_TIEU_DE_HOP, Color32::WHITE, |ui| chu_tieu_de(ui, "Scan hướng lại từ đầu?", tk::CHU), |ui| {
            egui::Frame::new().inner_margin(egui::Margin { left: 18, right: 18, top: 14, bottom: 12 }).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.add(egui::Label::new(egui::RichText::new("Nhãn Trắng / Nội dung và xác nhận xoay của các file đã tick sẽ mất; trang được phân tích lại theo Cấu hình.").font(font(tk::CHU_CO)).color(tk::CHU)).wrap());
            });
            chan_xg(ui, |ui| {
                dong_y = nut_hop(ui, "Phân tích lại", Some(tk::XANH)).clicked();
                huy = nut_hop(ui, "Huỷ", None).clicked();
            });
        });
        if dong_y || huy || ph.should_close() {
            self.loc_nghi.hoi_lam_lai = false;
        }
        if dong_y {
            self.dong_y_lam_lai(ctx);
        }
    }

    /// Hộp của Scan hướng: hộp hỏi làm lại và hộp tiến độ.
    pub(super) fn hop_scan_huong(&mut self, ctx: &egui::Context) {
        self.hop_hoi_lam_lai(ctx);
        self.hop_tien_do_quet(ctx);
    }

    /// Chạy phân tích lại mọi trang của các file đã tick (mô hình hướng nhúng sẵn trong app, không cần tải). Id nội dung
    /// các file (đọc / băm đầu file khi chưa có trong bảng) lấy ở luồng nền; `nhan_chuan_bi_quet` bắt đầu quét khi có.
    fn chay_quet(&mut self, ctx: &egui::Context) {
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
    pub(super) fn nhan_chuan_bi_quet(&mut self, ctx: &egui::Context) {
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
        let phien = PhienQuet::bat_dau(kho_xg::chung(), file, &ch, Box::new(move |_| c.request_repaint()));
        let tien = phien.tien_do();
        let bay_gio = Instant::now();
        self.loc_nghi.quet = Some(HopQuet { phien, bat_dau: bay_gio, tien, vao, cho_doc: false, ket_thuc: None, lan_doc: bay_gio, da_quet_lan_doc: 0 });
    }

    pub(super) fn theo_doi_quet(&mut self, ctx: &egui::Context) {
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

    /// (file thứ i trong số n, trang j của file đó) đang quét, ước theo số trang đã xử lý.
    fn vi_tri_quet(&self, q: &HopQuet) -> Option<(usize, usize, usize)> {
        let mut con = q.tien.da_quet;
        for (i, &v) in q.vao.iter().enumerate() {
            let n = self.thong_tin.get(v)?.as_ref()?.so_trang as usize;
            if con < n {
                return Some((i + 1, q.vao.len(), con + 1));
            }
            con -= n;
        }
        None
    }

    /// Hộp tiến độ Scan hướng: đang quét (file i/N · trang j, số trang nghi, Dừng) rồi "✓ Xong: …" / "Đã dừng …".
    pub(super) fn hop_tien_do_quet(&mut self, ctx: &egui::Context) {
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
        let xong = q.tien.da_quet.min(tong);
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
        let chua_lam_lai = q.tien.tong_file.saturating_sub(q.tien.file_xong);
        let tong_file = q.tien.tong_file;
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
                // "Nghi trắng: **2** · Nghi xoay: **3** · Trắng (tự bỏ khi xuất): **1**" 
                let mut job = egui::text::LayoutJob::default();
                let thuong = |m: Color32| egui::TextFormat::simple(font(tk::CHU_CO), m);
                let dam = |m: Color32| egui::TextFormat::simple(font(tk::CHU_CO), m);
                for (i, (chu, so)) in [("Nghi trắng: ", n_trang), ("Nghi xoay: ", n_xoay), ("Trắng (tự bỏ khi xuất): ", n_bo)].into_iter().enumerate() {
                    if i > 0 {
                        job.append(" · ", 0.0, thuong(CHU));
                    }
                    job.append(chu, 0.0, thuong(CHU));
                    job.append(&so_nguyen(so), 0.0, dam(CHU));
                }
                ui.label(job);
                match (&ten_file, dang) {
                    (Some(t), true) => {
                        ui.label(egui::RichText::new(t).font(font(12.0)).color(CHU_PHU));
                    }
                    (_, false) => {
                        let mut chu = String::new();
                        if da_dung {
                            chu += &format!("{} / {} file chưa phân tích lại — giữ kết quả lần trước. ", so_nguyen(chua_lam_lai), so_nguyen(tong_file));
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
}

// ---------------------------------------------------------------- AI layout

impl ManXoaGhim {
    /// Hộp "AI layout" khi chưa có mô hình: tải ngay tại chỗ (không nhảy sang Cấu hình); có mô hình thì bật AI layout.
    pub(super) fn hop_ai_layout(&mut self, ctx: &egui::Context) {
        use crate::chuc_nang::xoa_ghim::core::mo_hinh::{self, TaiMoHinh, TrangThaiMoHinh};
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
                        ui.label(egui::RichText::new(format!("{}% · xong sẽ tự bật AI layout", (phan * 100.0).round() as u32)).size(crate::giao_dien::chu_de::co(12.0)).color(CHU_PHU));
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
}
