//! Màn quét trực tiếp: thanh trên (Dừng / Quét tiếp, trạng thái, số đếm, Bỏ lô / Lưu), đầu lưới (tab, chip hồ sơ,
//! chia file, cỡ ảnh), băng lỗi, lưới trang và thanh dưới.

use eframe::egui::{self, Color32, Rect, Sense, Stroke, StrokeKind};

use super::luoi::{self, ViecLuoi, CO_ANH};
use super::nut::{self, KieuNut, Nut};
use super::phong_to::PhongTo;
use super::{chi_so_to, font, la_loi_ket_noi, to_ke_tiep, DsMay, ManScanCanon, Tab, VIEN};
use crate::chuc_nang::scan_canon::core::ho_so::ChiaFile;
use crate::chuc_nang::scan_canon::core::may_quet::{LoiQuet, Mat};
use crate::giao_dien::chu_de::{self, MD_CHU, MD_CHU_PHU, MD_LINK, MD_XANH, NEN_TAB, NEN_TAB_CHON, VIEN_TAB_CHON};
use crate::giao_dien::icon_svg;

/// Chiều cao thanh trên / đầu lưới / thanh dưới (viết theo cỡ Vừa, nhân theo cỡ chữ đang chọn).
fn cao_thanh() -> f32 {
    chu_de::khung(58.0)
}
fn cao_dau_luoi() -> f32 {
    chu_de::khung(34.0)
}
fn cao_chan() -> f32 {
    chu_de::khung(30.0)
}
const XANH_LA: Color32 = Color32::from_rgb(0x16, 0xa3, 0x4a);
const CAM: Color32 = Color32::from_rgb(0xd9, 0x77, 0x06);
const DO: Color32 = Color32::from_rgb(0xdc, 0x26, 0x26);

/// Tờ / phút của lượt quét hiện tại: cần ít nhất 3 trang và 1 giây để số có nghĩa. Trang đầu chỉ đánh dấu mốc nên
/// chỉ `so_trang - 1` trang nằm trong khoảng `giay`.
pub(crate) fn to_tren_phut(so_trang: usize, hai_mat: bool, giay: f32) -> Option<u32> {
    if so_trang < 3 || giay < 1.0 {
        return None;
    }
    let to = (so_trang - 1) as f32 / if hai_mat { 2.0 } else { 1.0 };
    Some((to * 60.0 / giay).round() as u32)
}

fn gb(byte: u64) -> String {
    format!("{:.0} GB", byte as f64 / (1u64 << 30) as f64)
}

/// "Ổ D:" trên Windows, "Ổ đĩa" nơi khác.
fn ten_o_dia(p: &std::path::Path) -> String {
    let s = p.display().to_string();
    match s.as_bytes() {
        [c, b':', ..] if c.is_ascii_alphabetic() => format!("Ổ {}:", (*c as char).to_ascii_uppercase()),
        _ => "Ổ đĩa".into(),
    }
}

/// Mức nghiêm trọng của băng lỗi.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Muc {
    Vang,
    Do,
}

struct BangLoi {
    muc: Muc,
    icon: &'static str,
    tieu_de: String,
    noi_dung: String,
    /// Lỗi kết nối: nút chính là "Cập nhật máy".
    ket_noi: bool,
}

fn bang_loi(loi: &LoiQuet, to_thieu: u32, so_trang: usize) -> BangLoi {
    let giu = format!("{so_trang} trang đã quét vẫn giữ");
    match loi {
        LoiQuet::NapChong => BangLoi {
            muc: Muc::Vang,
            icon: "nap_chong",
            tieu_de: format!("Nạp chồng ở tờ {to_thieu} — máy đã dừng"),
            noi_dung: format!("Hai tờ dính nhau đi qua cùng lúc. {giu}. Lấy tờ {to_thieu} và các tờ còn trên khay ra, tách rời, đặt lại vào khay rồi bấm Quét tiếp — trang mới nối vào cùng lô."),
            ket_noi: false,
        },
        LoiQuet::KetGiay => BangLoi {
            muc: Muc::Vang,
            icon: "ket_giay",
            tieu_de: format!("Kẹt giấy ở tờ {to_thieu} — máy đã dừng"),
            noi_dung: format!("Mở nắp máy, lấy tờ giấy kẹt ra, kiểm tra tờ có bị rách hay gấp, đặt lại vào khay rồi bấm Quét tiếp. {giu}."),
            ket_noi: false,
        },
        LoiQuet::HetGiay => BangLoi {
            muc: Muc::Vang,
            icon: "canh_bao_net",
            tieu_de: "Khay giấy trống".into(),
            noi_dung: "Đặt giấy vào khay rồi bấm Quét tiếp, hoặc lưu phần đã quét.".into(),
            ket_noi: false,
        },
        LoiQuet::MatKetNoi | LoiQuet::Treo | LoiQuet::KhongThayMay | LoiQuet::KhongCoDsm => BangLoi {
            muc: Muc::Do,
            icon: "mat_ket_noi",
            tieu_de: if *loi == LoiQuet::Treo { "Máy quét không phản hồi".into() } else { "Mất kết nối với máy quét".into() },
            noi_dung: format!("Cáp USB, nguồn hoặc trình điều khiển của máy có vấn đề. {giu} và nằm an toàn trong lô tạm. Cắm lại cáp, bật máy rồi bấm Cập nhật máy."),
            ket_noi: true,
        },
        LoiQuet::Khac(s) => BangLoi { muc: Muc::Do, icon: "canh_bao_net", tieu_de: "Lỗi khi quét".into(), noi_dung: s.clone(), ket_noi: false },
    }
}

impl ManScanCanon {
    pub(super) fn ve_man_quet(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let dang_quet = self.phien.is_some();
        let so_trang = self.lo.as_ref().map_or(0, |l| l.trang.len());
        let loi_ket_noi = self.loi.as_ref().is_some_and(la_loi_ket_noi);
        let bat_tiep = !dang_quet && matches!(self.ds_may, DsMay::Co(_)) && !loi_ket_noi;
        self.ve_chan(ui);
        self.ve_thanh_tren(ui, bat_tiep, loi_ket_noi);
        self.ve_dau_luoi(ui);
        let mut viec_duyet = if self.tab == Tab::NghiTrang { self.ve_thanh_duyet(ui) } else { Vec::new() };
        viec_duyet.extend(self.phim_duyet(&ctx));
        if let Some(loi) = self.loi.clone().filter(|_| !dang_quet) {
            let to_thieu = self.lo.as_ref().map_or(1, |l| to_ke_tiep(&l.trang));
            self.ve_bang_loi(ui, &bang_loi(&loi, to_thieu, so_trang), bat_tiep);
        }
        let viec = egui::CentralPanel::default().frame(luoi::khung_nen()).show(ui, |ui| self.ve_luoi(ui)).inner;
        let khong_hop = self.phong_to.is_none() && self.hoi_bo.is_none() && self.hop_license.is_none();
        let mo_to = match viec {
            Some(ViecLuoi::PhongTo(so)) => Some(so),
            None if khong_hop && !ctx.text_edit_focused() && ctx.input(|i| i.key_pressed(egui::Key::Space)) => self.chon_trang.tieu_diem,
            None => None,
        };
        if let Some(so) = mo_to {
            self.phong_to = Some(PhongTo::moi(so));
        }
        for v in viec_duyet {
            self.lam_duyet(v);
        }
    }

    fn ve_luoi(&mut self, ui: &mut egui::Ui) -> Option<ViecLuoi> {
        let Some(lo) = &self.lo else { return None };
        if lo.trang.is_empty() && self.hang_doi == 0 {
            let chu = if self.phien.is_some() { "Đang chờ trang đầu tiên từ máy quét…" } else { "Lô chưa có trang nào." };
            ui.painter().text(ui.max_rect().center(), egui::Align2::CENTER_CENTER, chu, font(13.0, false), MD_CHU_PHU);
            return None;
        }
        let to = chi_so_to(&lo.trang);
        let thieu = matches!(self.loi, Some(LoiQuet::NapChong | LoiQuet::KetGiay)).then(|| to_ke_tiep(&lo.trang));
        let chi_nghi = self.tab == Tab::NghiTrang;
        let muc = luoi::dung_muc(&lo.trang, &to, chi_nghi, if chi_nghi { 0 } else { self.hang_doi }, if chi_nghi { None } else { thieu }, lo.ho_so.chia == ChiaFile::GopToiKhiLuu, &self.gio_lan);
        let d = luoi::DuLieu { trang: &lo.trang, to: &to, muc: &muc, anh: &self.anh, co: CO_ANH[self.co_anh] };
        luoi::ve(ui, &d, &mut self.luoi, &mut self.chon_trang)
    }

    // ---- Thanh dưới ----

    fn ve_chan(&mut self, ui: &mut egui::Ui) {
        let ten_may = self.ten_may().unwrap_or("chưa thấy máy").to_string();
        let backend = self.ten_backend;
        let (thu_muc, trong) = self.lo.as_ref().map_or((String::new(), None), |l| (l.thu_muc.display().to_string(), Some(ten_o_dia(&l.thu_muc))));
        let cho_trong = self.cho_trong;
        egui::Panel::bottom("sc_chan").exact_size(cao_chan()).show_separator_line(false).frame(egui::Frame::new().fill(Color32::from_rgb(0xf7, 0xf7, 0xf7))).show(ui, |ui| {
            let r = ui.max_rect();
            let p = ui.painter().clone();
            p.hline(r.x_range(), r.top() + 0.5, Stroke::new(1.0, VIEN));
            let mut x = r.left() + 12.0;
            let y = r.center().y;
            let doan = |x: &mut f32, nhan: &str, gia_tri: &str, dam: bool| {
                let g1 = p.layout_no_wrap(nhan.into(), font(11.5, false), MD_CHU_PHU);
                p.galley(egui::pos2(*x, y - g1.size().y / 2.0), g1.clone(), Color32::PLACEHOLDER);
                *x += g1.size().x + 4.0;
                let g2 = p.layout_no_wrap(gia_tri.into(), font(11.5, dam), MD_CHU);
                p.galley(egui::pos2(*x, y - g2.size().y / 2.0), g2.clone(), Color32::PLACEHOLDER);
                *x += g2.size().x + 10.0;
                p.vline(*x - 5.0, egui::Rangef::new(y - 7.0, y + 7.0), Stroke::new(1.0, VIEN));
                *x += 5.0;
            };
            doan(&mut x, "Máy:", &ten_may, false);
            if !backend.is_empty() {
                let g = p.layout_no_wrap(format!("({backend})"), font(11.5, false), MD_CHU_PHU);
                p.galley(egui::pos2(x - 7.0 - 5.0, y - g.size().y / 2.0), g, Color32::PLACEHOLDER);
                x += 54.0;
            }
            doan(&mut x, "Lô tạm:", &thu_muc, false);
            if let (Some(o), Some(n)) = (&trong, cho_trong) {
                doan(&mut x, &o.clone(), &format!("còn {}", gb(n)), false);
            }
            p.text(egui::pos2(r.right() - 12.0, y), egui::Align2::RIGHT_CENTER, "Space / bấm đúp: xem lớn · trang mới tự cuộn tới", font(11.5, false), MD_CHU_PHU);
        });
    }

    // ---- Thanh trên ----

    fn ve_thanh_tren(&mut self, ui: &mut egui::Ui, bat_tiep: bool, loi_ket_noi: bool) {
        let ctx = ui.ctx().clone();
        let dang_quet = self.phien.is_some();
        let (so_trang, so_to) = self.lo.as_ref().map_or((0, 0), |l| (l.trang.len(), chi_so_to(&l.trang).last().copied().unwrap_or(0) as usize));
        let hai_mat = self.lo.as_ref().is_some_and(|l| l.ho_so.mat == Mat::HaiMat);
        let ppm = self.luot.dau.zip(self.luot.cuoi).and_then(|(d, c)| to_tren_phut(self.luot.so_trang, hai_mat, c.duration_since(d).as_secs_f32())).filter(|_| dang_quet);
        let so_pdf = if dang_quet { 0 } else { self.so_pdf_se_ra() };
        let thu_muc_lo = self.lo.as_ref().map(|l| l.thu_muc.clone());
        let (tt_chu, tt_phu, tt_mau) = self.trang_thai_chu(so_trang);
        egui::Panel::top("sc_thanh").exact_size(cao_thanh()).show_separator_line(false).frame(egui::Frame::new().fill(Color32::WHITE)).show(ui, |ui| {
            let r = ui.max_rect();
            ui.painter().hline(r.x_range(), r.bottom() - 0.5, Stroke::new(1.0, VIEN));
            let cd = chu_de::la_co_dien(&ctx);
            // Nút lớn giữa thanh theo chiều cao của chính nút (Red Hat cao 40, Cổ điển cao 28)
            let giua = |n: &Nut| r.top() + (cao_thanh() - n.cao) / 2.0;
            let mut x = r.left() + 12.0;
            let dung = Nut::moi("Dừng").icon("dung").kieu(KieuNut::Dung).lon(cd).bat(dang_quet && !self.da_bam_dung);
            if nut::ve(ui, egui::pos2(x, giua(&dung)), &dung, "sc_dung").clicked() {
                self.bam_dung();
            }
            x += nut::rong(ui, &dung) + 10.0;
            let tiep = Nut::moi("Quét tiếp").icon("chay_net").kieu(if bat_tiep { KieuNut::Chinh } else { KieuNut::Thuong }).lon(cd).bat(bat_tiep);
            if nut::ve(ui, egui::pos2(x, giua(&tiep)), &tiep, "sc_quet_tiep").clicked() {
                self.khoi_dong_phien(&ctx);
            }
            x += nut::rong(ui, &tiep) + 14.0;
            // Trạng thái: chấm (nháy khi đang quét) + dòng chính + dòng phụ
            let p = ui.painter().clone();
            let tam = egui::pos2(x + 5.0, r.center().y - 9.0);
            if dang_quet && !self.da_bam_dung && ui.style().animation_time > 0.0 {
                let t = ctx.input(|i| i.time);
                let k = ((t % 1.2) / 1.2) as f32;
                p.circle_filled(tam, 4.5 + 5.0 * k, tt_mau.gamma_multiply(0.45 * (1.0 - k)));
            }
            p.circle_filled(tam, 4.5, tt_mau);
            let g1 = p.layout_no_wrap(tt_chu.clone(), font(13.0, false), MD_CHU);
            let g2 = p.layout_no_wrap(tt_phu.clone(), font(11.5, false), MD_CHU_PHU);
            let rong_tt = g1.size().x.max(g2.size().x).max(130.0);
            // Hai dòng là Label để công cụ đọc màn hình (và kiểm thử) thấy trạng thái
            ui.scope_builder(egui::UiBuilder::new().max_rect(Rect::from_min_size(egui::pos2(x + 16.0, r.top() + 10.0), egui::vec2(rong_tt + 4.0, cao_thanh() - 14.0))), |ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                ui.add(egui::Label::new(egui::RichText::new(&tt_chu).font(font(13.0, false)).color(MD_CHU)).extend());
                ui.add(egui::Label::new(egui::RichText::new(&tt_phu).font(font(11.5, false)).color(MD_CHU_PHU)).extend());
            });
            x += 16.0 + rong_tt + 16.0;
            // Ô đếm
            let o = [(so_trang.to_string(), "trang"), (so_to.to_string(), "tờ"), (ppm.map_or("—".into(), |v| v.to_string()), "tờ / phút"), (self.hang_doi.to_string(), "đang xử lý")];
            ve_dem(ui, egui::pos2(x, r.center().y - chu_de::co(42.0) / 2.0), &o);
            // Phải: Bỏ lô…, Lưu… (n PDF)
            let nhan_luu = format!("Lưu… ({so_pdf} PDF)");
            let luu = Nut::moi(&nhan_luu).icon("luu").kieu(KieuNut::Chinh).lon(cd).bat(!dang_quet && so_pdf > 0 && !loi_ket_noi);
            let bo = Nut::moi("Bỏ lô…").icon("thung_rac").lon(cd).bat(!dang_quet);
            let x_luu = r.right() - 12.0 - nut::rong(ui, &luu);
            if nut::ve(ui, egui::pos2(x_luu, giua(&luu)), &luu, "sc_luu").clicked() {
                self.yeu_cau_luu = true;
            }
            if nut::ve(ui, egui::pos2(x_luu - 10.0 - nut::rong(ui, &bo), giua(&bo)), &bo, "sc_bo_lo").clicked() {
                if let Some(d) = thu_muc_lo {
                    self.hoi_bo_lo(d, so_trang, true);
                }
            }
        });
    }

    /// (dòng chính, dòng phụ, màu chấm) của trạng thái quét.
    fn trang_thai_chu(&self, so_trang: usize) -> (String, String, Color32) {
        let dang_quet = self.phien.is_some();
        let lan = if dang_quet { self.lan_nap } else { self.lo.as_ref().map_or(1, |l| l.trang.last().map_or(1, |t| t.lan_nap)) };
        let to = self.lo.as_ref().map_or(1, |l| to_ke_tiep(&l.trang));
        let phu_loi = |s: &str| self.canh_bao.clone().unwrap_or_else(|| s.to_string());
        if dang_quet && self.da_bam_dung {
            return ("Đang dừng…".into(), phu_loi(&format!("Lần nạp {lan} · chờ máy nhả tờ cuối")), CAM);
        }
        if dang_quet {
            return ("Đang quét…".into(), phu_loi(&format!("Lần nạp {lan} · {so_trang} trang")), XANH_LA);
        }
        match &self.loi {
            Some(LoiQuet::NapChong) => ("Dừng: nạp chồng".into(), format!("tờ {to} · lần nạp {lan}"), DO),
            Some(LoiQuet::KetGiay) => ("Dừng: kẹt giấy".into(), format!("tờ {to} · lần nạp {lan}"), DO),
            Some(LoiQuet::HetGiay) => ("Hết giấy".into(), format!("lần nạp {lan}"), CAM),
            Some(LoiQuet::Treo) => ("Máy không phản hồi".into(), format!("lần nạp {lan}"), DO),
            Some(LoiQuet::Khac(_)) => ("Lỗi khi quét".into(), format!("lần nạp {lan}"), DO),
            Some(_) => ("Mất kết nối".into(), format!("lần nạp {lan}"), DO),
            None => ("Đã dừng".into(), if so_trang == 0 { "Chưa có trang".to_string() } else { phu_loi(&format!("Lần nạp {lan} · {so_trang} trang")) }, CAM),
        }
    }

    // ---- Đầu lưới ----

    fn ve_dau_luoi(&mut self, ui: &mut egui::Ui) {
        let dang_quet = self.phien.is_some();
        let (tong, nghi) = self.lo.as_ref().map_or((0, 0), |l| (l.trang.len(), l.chua_xac_nhan()));
        let ho_so = self.lo.as_ref().map(|l| l.ho_so.clone());
        egui::Panel::top("sc_dau_luoi").exact_size(cao_dau_luoi()).show_separator_line(false).frame(egui::Frame::new().fill(NEN_TAB)).show(ui, |ui| {
            let r = ui.max_rect();
            ui.painter().hline(r.x_range(), r.bottom() - 0.5, Stroke::new(1.0, VIEN));
            let mut x = r.left();
            for (tab, chu, so, vang) in [(Tab::TatCa, "Tất cả", tong, false), (Tab::NghiTrang, "Nghi trắng", nghi, true)] {
                let w = ve_tab(ui, Rect::from_min_size(egui::pos2(x, r.top()), egui::vec2(0.0, cao_dau_luoi())), chu, so, vang, self.tab == tab, &mut self.tab, tab);
                x += w;
            }
            x += 16.0;
            if let Some(h) = &ho_so {
                let chips = [format!("{} dpi", h.dpi), super::ten_mau(h.mau).to_string(), if h.mat == Mat::HaiMat { "2 mặt".into() } else { "1 mặt".into() }, format!("JPEG {}", h.jpeg_q), format!("Bỏ trắng: {}", if h.do_trang { "duyệt" } else { "tắt" })];
                for c in &chips {
                    x += ve_chip(ui, egui::pos2(x, r.center().y), c) + 6.0;
                }
                x += 4.0;
                let g = ui.painter().layout_no_wrap("Sửa hồ sơ…".into(), font(12.0, false), MD_LINK);
                let rl = Rect::from_min_size(egui::pos2(x, r.center().y - chu_de::khung(20.0) / 2.0), egui::vec2(g.size().x, chu_de::khung(20.0)));
                let ph = ui.interact(rl, ui.scope_id().with("sc_sua_ho_so"), Sense::click());
                ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, "Sửa hồ sơ…"));
                ui.painter().galley(egui::pos2(rl.left(), rl.center().y - g.size().y / 2.0), g.clone(), Color32::PLACEHOLDER);
                if ph.hovered() {
                    ui.painter().hline(rl.x_range(), rl.center().y + g.size().y / 2.0, Stroke::new(1.0, MD_LINK));
                }
                if ph.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    self.mo_cau_hinh = true;
                }
                x = rl.right() + 14.0;
                // Chia file: hai ô liền nhau, khoá khi đang quét
                ui.painter().vline(x - 7.0, egui::Rangef::new(r.center().y - 9.0, r.center().y + 9.0), Stroke::new(1.0, VIEN));
                let nhan = ui.painter().layout_no_wrap("Chia file:".into(), font(12.5, false), MD_CHU);
                ui.painter().galley(egui::pos2(x, r.center().y - nhan.size().y / 2.0), nhan.clone(), Color32::PLACEHOLDER);
                x += nhan.size().x + 8.0;
                let mut doi = None;
                for (k, chu) in [(ChiaFile::MoiLanNap, "Mỗi lần nạp = 1 PDF"), (ChiaFile::GopToiKhiLuu, "Gộp đến khi Lưu")] {
                    let w = ve_phan_doan(ui, egui::pos2(x, r.center().y - chu_de::khung(24.0) / 2.0), chu, h.chia == k, !dang_quet, k == ChiaFile::GopToiKhiLuu);
                    if w.1 {
                        doi = Some(k);
                    }
                    x += w.0;
                }
                if let Some(k) = doi {
                    self.dat_chia(k);
                }
            }
            // Cỡ ảnh − +
            let mut xp = r.right() - 14.0;
            for (dau, icon, buoc) in [("+", "cong", 1i32), ("−", "tru", -1)] {
                let rn = Rect::from_min_size(egui::pos2(xp - 24.0, r.center().y - 12.0), egui::vec2(24.0, 24.0));
                xp -= 30.0;
                let bat = (buoc > 0 && self.co_anh + 1 < CO_ANH.len()) || (buoc < 0 && self.co_anh > 0);
                let ph = ui.interact(rn, ui.scope_id().with(("sc_co_anh", buoc)), if bat { Sense::click() } else { Sense::hover() });
                ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, bat, if buoc > 0 { "Ảnh lớn hơn" } else { "Ảnh nhỏ hơn" }));
                let mau = |c: Color32| if bat { c } else { c.gamma_multiply(0.4) };
                ui.painter().rect(rn, 3.0, mau(if ph.hovered() { Color32::from_rgb(0xec, 0xee, 0xf0) } else { Color32::WHITE }), Stroke::new(1.0, mau(Color32::from_rgb(0xc9, 0xcc, 0xd1))), StrokeKind::Inside);
                icon_svg::ve_net(ui, Rect::from_center_size(rn.center(), egui::vec2(12.0, 12.0)), icon, Some(mau(MD_CHU)), 1.8);
                let _ = dau;
                if bat && ph.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    self.co_anh = (self.co_anh as i32 + buoc) as usize;
                }
            }
            ui.painter().text(egui::pos2(xp - 2.0, r.center().y), egui::Align2::RIGHT_CENTER, "cỡ ảnh", font(12.0, false), MD_CHU_PHU);
        });
    }

    // ---- Băng lỗi ----

    fn ve_bang_loi(&mut self, ui: &mut egui::Ui, b: &BangLoi, bat_tiep: bool) {
        let ctx = ui.ctx().clone();
        let (nen, vien, mau_icon) = match b.muc {
            Muc::Vang => (Color32::from_rgb(0xff, 0xfb, 0xeb), Color32::from_rgb(0xfd, 0xe6, 0x8a), Color32::from_rgb(0xb4, 0x53, 0x09)),
            Muc::Do => (Color32::from_rgb(0xfe, 0xf2, 0xf2), Color32::from_rgb(0xfe, 0xca, 0xca), DO),
        };
        let co_trang = self.lo.as_ref().is_some_and(|l| !l.trang.is_empty());
        let thu_muc_lo = self.lo.as_ref().map(|l| l.thu_muc.clone());
        let nut_chinh = if b.ket_noi { Nut::moi("Cập nhật máy").icon("lam_moi").kieu(KieuNut::Chinh).bat(!matches!(self.ds_may, DsMay::DangDo)) } else { Nut::moi("Quét tiếp").icon("chay_net").kieu(KieuNut::Chinh).bat(bat_tiep) };
        let nut_luu = Nut::moi("Lưu phần đã quét…").bat(co_trang);
        let rong_nut = nut::rong(ui, &nut_chinh) + 8.0 + nut::rong(ui, &nut_luu);
        let rong_chu = (ui.available_width() - 46.0 - rong_nut - 40.0).max(200.0);
        let p = ui.painter().clone();
        let g_nd = p.layout(b.noi_dung.clone(), font(12.5, false), MD_CHU_PHU, rong_chu);
        let cao = (10.0 + chu_de::co(19.0) + 3.0 + g_nd.size().y + 10.0).max(cao_thanh());
        egui::Panel::top("sc_loi").exact_size(cao).show_separator_line(false).frame(egui::Frame::new().fill(nen)).show(ui, |ui| {
            let r = ui.max_rect();
            let p = ui.painter().clone();
            p.hline(r.x_range(), r.bottom() - 0.5, Stroke::new(1.0, vien));
            icon_svg::ve_net(ui, Rect::from_center_size(egui::pos2(r.left() + 30.0, r.top() + 22.0), egui::vec2(20.0, 20.0)), b.icon, Some(mau_icon), 1.4);
            ui.scope_builder(egui::UiBuilder::new().max_rect(Rect::from_min_size(egui::pos2(r.left() + 46.0, r.top() + 8.0), egui::vec2(rong_chu, cao - 12.0))), |ui| {
                ui.spacing_mut().item_spacing.y = 3.0;
                ui.add(egui::Label::new(egui::RichText::new(&b.tieu_de).size(crate::giao_dien::chu_de::co(13.5)).color(MD_CHU).strong()));
                ui.add(egui::Label::new(egui::RichText::new(&b.noi_dung).size(crate::giao_dien::chu_de::co(12.5)).color(MD_CHU_PHU)).wrap());
            });
            let y = r.center().y - 14.0;
            let x_luu = r.right() - 16.0 - nut::rong(ui, &nut_luu);
            if nut::ve(ui, egui::pos2(x_luu, y), &nut_luu, "sc_loi_luu").clicked() {
                self.yeu_cau_luu = true;
            }
            let x_chinh = x_luu - 8.0 - nut::rong(ui, &nut_chinh);
            if nut::ve(ui, egui::pos2(x_chinh, y), &nut_chinh, "sc_loi_chinh").clicked() {
                if b.ket_noi {
                    self.tim_may(&ctx);
                } else {
                    self.khoi_dong_phien(&ctx);
                }
            }
            let _ = thu_muc_lo;
        });
    }
}

/// Bốn ô đếm trong một khung bo góc. Trả về chiều rộng khung.
fn ve_dem(ui: &mut egui::Ui, goc: egui::Pos2, o: &[(String, &str)]) -> f32 {
    let p = ui.painter().clone();
    let gs: Vec<_> = o.iter().map(|(so, nhan)| (p.layout_no_wrap(so.clone(), font(17.0, true), MD_CHU), p.layout_no_wrap((*nhan).into(), font(11.0, false), MD_CHU_PHU))).collect();
    let rong: Vec<f32> = gs.iter().map(|(a, b)| a.size().x.max(b.size().x) + 28.0).collect();
    let tong: f32 = rong.iter().sum();
    let cao_dem = chu_de::co(42.0);
    let khung = Rect::from_min_size(goc, egui::vec2(tong, cao_dem));
    p.rect(khung, 6.0, Color32::WHITE, Stroke::new(1.0, Color32::from_rgb(0xe5, 0xe7, 0xeb)), StrokeKind::Inside);
    let mut x = goc.x;
    for (i, ((so, nhan), w)) in gs.into_iter().zip(&rong).enumerate() {
        if i > 0 {
            p.vline(x, egui::Rangef::new(goc.y, goc.y + cao_dem), Stroke::new(1.0, Color32::from_rgb(0xee, 0xf0, 0xf2)));
        }
        p.galley(egui::pos2(x + 14.0, goc.y + 3.0), so, Color32::PLACEHOLDER);
        p.galley(egui::pos2(x + 14.0, goc.y + chu_de::co(24.0)), nhan, Color32::PLACEHOLDER);
        x += w;
    }
    // Nhãn cho đọc màn hình: một dòng tóm tắt số đếm
    let tom_tat = o.iter().map(|(so, nhan)| format!("{so} {nhan}")).collect::<Vec<_>>().join(", ");
    ui.interact(khung, ui.scope_id().with("sc_dem"), Sense::hover()).widget_info(|| egui::WidgetInfo::labeled(egui::Role::Status, true, &tom_tat));
    tong
}

/// Một tab lọc của đầu lưới (nền xanh nhạt + gạch dưới khi chọn); số Nghi trắng nằm trên nhãn vàng. Trả về bề rộng.
#[allow(clippy::too_many_arguments)]
fn ve_tab(ui: &mut egui::Ui, o: Rect, chu: &str, so: usize, vang: bool, chon: bool, ra: &mut Tab, tab: Tab) -> f32 {
    let p = ui.painter().clone();
    let hien = if vang { chu.to_string() } else { format!("{chu} ({so})") };
    let g = p.layout_no_wrap(hien.clone(), font(12.5, chon), MD_CHU);
    let g_so = vang.then(|| p.layout_no_wrap(so.to_string(), font(11.0, false), Color32::from_rgb(0x92, 0x40, 0x0e)));
    let w = 28.0 + g.size().x + g_so.as_ref().map_or(0.0, |g| g.size().x + 8.0 + 8.0);
    let r = Rect::from_min_size(o.min, egui::vec2(w, o.height()));
    let ph = ui.interact(r, ui.scope_id().with(("sc_tab", tab as u8)), Sense::click());
    let nhan = if vang { format!("{chu} ({so})") } else { hien };
    ph.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, chon, &nhan));
    if chon {
        p.rect_filled(r, 0.0, NEN_TAB_CHON);
        p.hline(r.x_range(), r.bottom() - 1.0, Stroke::new(2.0, VIEN_TAB_CHON));
    } else if ph.hovered() {
        p.rect_filled(r, 0.0, Color32::from_rgb(0xe8, 0xea, 0xed));
    }
    p.galley(egui::pos2(r.left() + 14.0, r.center().y - g.size().y / 2.0), g.clone(), Color32::PLACEHOLDER);
    if let Some(gs) = g_so {
        let nhan = Rect::from_min_size(egui::pos2(r.left() + 14.0 + g.size().x + 6.0, r.center().y - chu_de::khung(16.0) / 2.0), egui::vec2(gs.size().x + 12.0, chu_de::khung(16.0)));
        p.rect_filled(nhan, 8.0, Color32::from_rgb(0xfe, 0xf3, 0xc7));
        p.galley(egui::pos2(nhan.left() + 6.0, nhan.center().y - gs.size().y / 2.0), gs, Color32::PLACEHOLDER);
    }
    if ph.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
        *ra = tab;
    }
    w
}

/// Chip chỉ đọc (cấu hình của lô). Trả về bề rộng.
fn ve_chip(ui: &mut egui::Ui, trai_giua: egui::Pos2, chu: &str) -> f32 {
    let p = ui.painter().clone();
    let g = p.layout_no_wrap(chu.into(), font(11.5, false), Color32::from_rgb(0x37, 0x41, 0x51));
    let r = Rect::from_min_size(egui::pos2(trai_giua.x, trai_giua.y - chu_de::khung(22.0) / 2.0), egui::vec2(g.size().x + 16.0, chu_de::khung(22.0)));
    p.rect(r, 11.0, Color32::WHITE, Stroke::new(1.0, Color32::from_rgb(0xd5, 0xd8, 0xdc)), StrokeKind::Inside);
    p.galley(egui::pos2(r.left() + 8.0, r.center().y - g.size().y / 2.0), g, Color32::PLACEHOLDER);
    ui.interact(r, ui.scope_id().with(("sc_chip", chu)), Sense::hover()).widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, chu));
    r.width()
}

/// Một ô của nhóm chọn (segmented). Trả về (bề rộng, vừa bấm).
fn ve_phan_doan(ui: &mut egui::Ui, goc: egui::Pos2, chu: &str, chon: bool, bat: bool, cuoi: bool) -> (f32, bool) {
    let p = ui.painter().clone();
    let g = p.layout_no_wrap(chu.into(), font(12.0, chon), if bat { MD_CHU } else { Color32::from_rgb(0x9a, 0xa0, 0xa6) });
    let r = Rect::from_min_size(goc, egui::vec2(g.size().x + 20.0, chu_de::khung(24.0)));
    let ph = ui.interact(r, ui.scope_id().with(("sc_chia", chu)), if bat { Sense::click() } else { Sense::hover() });
    ph.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, bat, chon, chu));
    p.rect_filled(r, 0.0, if chon { Color32::from_rgb(0xe8, 0xea, 0xed) } else { Color32::WHITE });
    let vien = Stroke::new(1.0, Color32::from_rgb(0xc9, 0xcc, 0xd1));
    p.hline(r.x_range(), r.top() + 0.5, vien);
    p.hline(r.x_range(), r.bottom() - 0.5, vien);
    p.vline(r.right() - 0.5, r.y_range(), vien);
    if !cuoi {
        p.vline(r.left() + 0.5, r.y_range(), vien);
    }
    p.galley(egui::pos2(r.left() + 10.0, r.center().y - g.size().y / 2.0), g, Color32::PLACEHOLDER);
    if ph.has_focus() {
        p.rect_stroke(r, 0.0, Stroke::new(2.0, MD_XANH), StrokeKind::Inside);
    }
    (r.width(), bat && ph.on_hover_cursor(egui::CursorIcon::PointingHand).clicked())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn to_tren_phut_can_du_trang_va_thoi_gian() {
        assert_eq!(to_tren_phut(2, true, 10.0), None, "chưa đủ trang");
        assert_eq!(to_tren_phut(30, true, 0.5), None, "chưa đủ thời gian");
        // 61 trang: 60 trang sau trang đầu trong 60 giây = 30 tờ hai mặt / phút
        assert_eq!(to_tren_phut(61, true, 60.0), Some(30));
        assert_eq!(to_tren_phut(61, false, 60.0), Some(60));
    }

    #[test]
    fn ten_o_dia_theo_duong_dan() {
        assert_eq!(ten_o_dia(std::path::Path::new(r"d:\DEMA4\scan_canon")), "Ổ D:");
        assert_eq!(ten_o_dia(std::path::Path::new("/Users/x/scan_canon")), "Ổ đĩa");
    }

    #[test]
    fn bang_loi_theo_loai_va_dem_dung_so() {
        let b = bang_loi(&LoiQuet::NapChong, 44, 86);
        assert_eq!(b.muc, Muc::Vang);
        assert!(b.tieu_de.contains("tờ 44") && b.noi_dung.contains("86 trang"));
        assert_eq!(bang_loi(&LoiQuet::KetGiay, 3, 5).icon, "ket_giay");
        let kn = bang_loi(&LoiQuet::MatKetNoi, 1, 10);
        assert!(kn.ket_noi && kn.muc == Muc::Do && kn.noi_dung.contains("an toàn"));
        assert!(!bang_loi(&LoiQuet::Khac("x".into()), 1, 0).ket_noi);
    }
}
