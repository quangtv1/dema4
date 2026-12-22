//! Vẽ khung màn Tách: hàng thư mục, hàng tab, gợi ý Phân tích, dòng trạng thái, hộp hỏi Phân tích lại.

use std::time::{Duration, Instant};

use eframe::egui::{self, Align, Color32, Margin, Rect, RichText, Sense, Stroke, StrokeKind};

use crate::chung::phan_tich::phan_tich_trang::CauHinhPhanTich;
use crate::chung::cau_hinh::{CauHinh, LuuNhan};
use crate::giao_dien::bieu_tuong::{self, BieuTuong};
use crate::giao_dien::chon_thu_muc::chon_thu_muc_nen;
use crate::giao_dien::chu_de::{self, CHU, CHU_MO, CHU_PHU, DO, NEN, NEN_TIEU_DE, VIEN, VIEN_NHAT, VIEN_TAB_CHON, XAM_TIEN_DO, XANH_LA};
use crate::giao_dien::dinh_dang::{gio_phut_giay, so_nguyen};
use crate::giao_dien::bang_kieu;
use crate::giao_dien::khung_hop;
use crate::giao_dien::rh;
use crate::giao_dien::widget::{chu_dong, nut, nut_mau};

use crate::chuc_nang::tach_van_ban::core::dem_thao_tac;

use super::{Chay, ManTach, Tab, Viec, XANH_NUT};
use super::anh_nho::AnhNho;
use super::bang_ho_so::cot_trai_panel;
use super::thanh_cong_cu::nut_nho;

impl ManTach {
    // ---- Vẽ ----

    pub fn ve(&mut self, ui: &mut egui::Ui, cfg: &mut CauHinh) {
        let t0 = Instant::now();
        self.quy_tac = cfg.quy_tac();
        self.ve_noi_dung(ui, cfg);
        if self.do_nhip.bat() {
            self.do_nhip.ghi(t0.elapsed());
            let ctx = ui.ctx().clone();
            let ms_dung = self.anh_sua.as_ref().and_then(|a| a.dung_ms_cuoi);
            self.do_nhip.ve(&ctx, &[("thả→in", self.xg.do_tha_in_ms), ("mở hộp", self.xg.do_mo_ms), ("dựng ảnh sửa", ms_dung)]);
        }
    }

    fn ve_noi_dung(&mut self, ui: &mut egui::Ui, cfg: &mut CauHinh) {
        if self.cho_mo_lai && self.chay.is_none() && self.tach.is_none() {
            self.cho_mo_lai = false;
            self.bat_dau(&cfg.cau_hinh_phan_tich(), false);
        }
        let ctx = ui.ctx().clone();
        let ch = cfg.cau_hinh_phan_tich();
        self.nhan_su_kien(&ch, Some(&ctx));
        self.nhan_ket_qua_tach();
        if let (None, Some(p)) = (&self.anh, &self.phien) {
            self.anh = Some(AnhNho::moi(p.duong_dan_pdf(), 2, ctx.clone()));
            self.anh_sua = Some(super::anh_da_sua::AnhSua::moi(p.duong_dan_pdf(), 2, ctx.clone()));
            self.ai_trang = Some(super::anh_ai::AiTrang::moi(p.duong_dan_pdf(), ctx.clone()));
        }
        if let Some(a) = &mut self.anh {
            a.nhan_anh(&ctx);
        }
        if let Some(a) = &mut self.anh_sua {
            a.nhan_anh(&ctx);
        }
        self.luu_gom(&ctx, cfg);
        if self.dang_chay() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        // Đang chờ hộp chọn thư mục / đọc danh sách PDF + số trang ở luồng nền: tự vẽ lại để kết quả hiện ngay
        if self.chon_tm.is_some() || self.xem_truoc.nhan.is_some() {
            ctx.request_repaint_after(Duration::from_millis(50));
        }
        if self.bao.as_ref().is_some_and(|(_, t)| t.elapsed() > Duration::from_secs(3)) {
            self.bao = None;
        }
        self.cap_nhat_xem_truoc();
        self.cap_nhat_thu_tu();
        self.nhay_trang_cuoi();
        self.cap_nhat_ds_vb();
        self.cap_nhat_huy_hieu();
        let mut viec = self.phim_tat(&ctx);
        viec.extend(self.phim_tat_vb(&ctx));

        if self.man_dau() {
            use crate::giao_dien::man_dau::{self, BamManDau};
            match man_dau::ve(ui, &man_dau::TACH) {
                Some(BamManDau::MoThuMuc) if self.chon_tm.is_none() => self.chon_tm = Some(chon_thu_muc_nen(&self.thu_muc, &ctx)),
                Some(BamManDau::Dan(p)) => {
                    self.mo_duong_dan(p);
                }
                _ => {}
            }
        } else {
            let bk = bang_kieu::bang(&ctx);
            let khung = if bk.la_red_hat { egui::Frame::new().fill(bk.nen).inner_margin(Margin::same(bk.khe as i8)) } else { egui::Frame::new().fill(NEN).inner_margin(Margin { left: 12, right: 12, top: 8, bottom: 0 }) };
            egui::CentralPanel::default().frame(khung).show(ui, |ui| self.ve_lam_viec(ui, cfg, &ch, &ctx, &mut viec));
        }
        for v in viec {
            self.lam(v, cfg);
        }
        self.hop_phien_dang_do(&ctx);
        self.hop_phan_tich_lai(&ctx, &ch);
        self.hop_hoi_luu(&ctx, &ch);
        self.hop_phong_to(&ctx, cfg);
        // Gửi yêu cầu ảnh sau khi hộp đã xếp phần của nó (cùng khung, không trễ 1 khung)
        if let Some(a) = &mut self.anh {
            a.yeu_cau(std::mem::take(&mut self.yeu_cau_anh));
        }
        if let Some(a) = &mut self.anh_sua {
            a.gui_yeu_cau();
        }
        self.hop_cat_nang_cao(&ctx);
        self.ve_bao_noi(&ctx);
        self.hop_tach(&ctx, cfg);
        self.hop_dau_ra_ve(&ctx, cfg);
    }

    /// Khung làm việc: hàng thư mục, hàng tab, cột trái + vùng duyệt, dòng Thông tin + nút Tách.
    fn ve_lam_viec(&mut self, ui: &mut egui::Ui, cfg: &mut CauHinh, ch: &CauHinhPhanTich, ctx: &egui::Context, viec: &mut Vec<Viec>) {
        self.khung_luoi = None;
        if bang_kieu::bang(ctx).la_red_hat {
            self.ve_lam_viec_rh(ui, cfg, ch, ctx, viec);
            return;
        }
        if !cfg.an_dong_thu_muc {
            self.hang_thu_muc(ui, ch, cfg);
            ui.add_space(8.0);
        }
        // Dòng Thông tin + nút Tách: ngoài khung, sát đáy cửa sổ
        egui::Panel::bottom("tach_day").frame(egui::Frame::new().fill(NEN).inner_margin(Margin { left: 0, right: 0, top: 8, bottom: 8 })).show(ui, |ui| self.dong_thong_tin_tach(ui, cfg));
        // Khung trắng viền xám: hàng tab | cột trái + vùng duyệt (thanh công cụ, lưới, dòng trạng thái)
        egui::CentralPanel::default().frame(egui::Frame::new().fill(Color32::WHITE).stroke(Stroke::new(1.0, VIEN)).inner_margin(1)).show(ui, |ui| {
            self.khung_view = Some(ui.max_rect());
            self.hang_tab(ui, cfg);
            ui.add_space(-ui.spacing().item_spacing.y);
            if self.tab == Tab::VanBan {
                self.tab_van_ban(ui, cfg, viec);
                return;
            }
            let du = !self.thu_muc.trim().is_empty();
            if self.du_truoc != Some(du) {
                self.trai_gon = !du;
                self.du_truoc = Some(du);
            }
            let rong_cu = cfg.rong_cot_trai;
            let gon = self.trai_gon;
            let trai = cot_trai_panel("tach_ho_so", gon, cfg.rong_cot_trai).show(ui, |ui| self.bang_ho_so(ui));
            self.phai_cot_trai = Some(trai.response.rect.right());
            let rong = trai.response.rect.width().round();
            if !gon && !self.trai_gon && (rong - rong_cu).abs() >= 1.0 && !ctx.input(|i| i.pointer.any_down()) {
                cfg.rong_cot_trai = rong;
                self.cfg_doi = true;
            }
            egui::CentralPanel::default().frame(egui::Frame::new().fill(Color32::WHITE)).show(ui, |ui| self.noi_dung_ho_so(ui, cfg, viec));
        });
    }

    /// Vùng phải của tab Hồ sơ: thanh công cụ, dòng trạng thái đáy, lưới trang.
    pub(super) fn noi_dung_ho_so(&mut self, ui: &mut egui::Ui, cfg: &CauHinh, viec: &mut Vec<Viec>) {
        self.thanh_cong_cu(ui, cfg, viec);
        if self.bang.is_some() {
            let rh = bang_kieu::bang(ui.ctx()).la_red_hat;
            egui::Panel::bottom("tach_trang_thai").show_separator_line(!rh).frame(egui::Frame::new().fill(Color32::WHITE).inner_margin(if rh { Margin::symmetric(16, 7) } else { Margin::symmetric(12, 3) })).show(ui, |ui| {
                let (le, y) = if rh { (16.0, 7.5) } else { (12.0, 3.5) };
                let mau_ke = bang_kieu::bang(ui.ctx()).vien_nhat;
                ui.painter().hline(ui.max_rect().expand2(egui::vec2(le, 0.0)).x_range(), ui.max_rect().top() - y, Stroke::new(1.0, mau_ke));
                self.dong_trang_thai(ui, cfg, viec);
            });
        }
        let bk = bang_kieu::bang(ui.ctx());
        self.khung_luoi = Some(ui.available_rect_before_wrap());
        if bk.la_red_hat && self.bang.is_some() {
            egui::Frame::new().fill(bk.nen_luoi).show(ui, |ui| self.luoi(ui, cfg, viec));
        } else {
            self.luoi(ui, cfg, viec);
        }
    }

    /// ⓧ ở ô thư mục: lưu nhãn + cache của thư mục đang mở (như khi đổi thư mục) rồi trở về trạng thái lúc mới mở chức năng.
    pub(crate) fn dat_lai(&mut self) {
        if self.phien.is_some() {
            if self.hoi_truoc_khi_roi(super::ViecChoLuu::DatLai) {
                return;
            }
            self.ghi_cache();
        }
        *self = ManTach { license: self.license.clone(), ..Default::default() };
    }

    pub(super) fn hang_thu_muc(&mut self, ui: &mut egui::Ui, ch: &CauHinhPhanTich, cfg: &mut CauHinh) {
        let dang_chay = self.chay.is_some();
        ui.horizontal(|ui| {
            let nhan = ui.label("Thư mục:");
            let khoa = dang_chay || self.tach.is_some();
            let o = egui::TextEdit::singleline(&mut self.thu_muc).desired_width((ui.available_width() - 2.0 * chu_de::co(86.0) - chu_de::co(100.0) - chu_de::co(230.0) - 30.0).max(120.0)).margin(crate::giao_dien::widget::LE_O_CO_NUT_XOA);
            let r = ui.add_enabled(!khoa, o).labelled_by(nhan.id);
            if !khoa && !self.thu_muc.is_empty() && crate::giao_dien::widget::nut_xoa_trong_o(ui, r.rect, "Xoá thư mục") {
                self.dat_lai();
                ui.ctx().request_repaint();
                return;
            }
            // Gõ xong (rời ô / Enter) mới quét, tránh quét cả ổ khi đang gõ dở "G:\"
            self.dang_go_tm = r.has_focus();
            if !self.thu_muc.trim().is_empty() {
                if ui.add_enabled(!khoa, nut("Cập nhật")).on_hover_text("Quét lại thư mục: thêm file mới, bỏ file đã xoá, giữ kết quả đã làm. Muốn chọn thư mục khác thì bấm ×").clicked() {
                    self.bam_cap_nhat(ch);
                }
            } else if ui.add_enabled(!khoa && self.chon_tm.is_none(), nut("Chọn")).clicked() {
                self.chon_tm = Some(chon_thu_muc_nen(&self.thu_muc, ui.ctx()));
            }
            let (chu, mau) = if dang_chay {
                ("Dừng", DO)
            } else if self.da_phan_tich() && self.pt_do_dang {
                ("Phân tích tiếp", XANH_LA)
            } else if self.da_phan_tich() {
                ("Phân tích lại", XANH_LA)
            } else {
                ("Phân tích", XANH_LA)
            };
            let bat = (dang_chay || !self.thu_muc.trim().is_empty()) && self.tach.is_none();
            if ui.add_enabled(bat, nut_mau(chu, mau)).on_disabled_hover_text("Chọn thư mục hồ sơ PDF trước").clicked() {
                self.bam_phan_tich(ch);
            }
            let nhan_kl = ui.label("Kiểu lưu");
            let mut ghi_ra = cfg.ghi_ra;
            ui.add_enabled_ui(!khoa, |ui| {
                egui::ComboBox::from_id_salt("tach_kieu_luu").width(chu_de::co(160.0)).selected_text(ghi_ra.ten()).show_ui(ui, |ui| {
                    for g in crate::chuc_nang::tach_van_ban::core::dau_ra::GhiRa::TAT_CA {
                        ui.selectable_value(&mut ghi_ra, g, g.ten()).on_hover_text(g.mo_ta());
                    }
                })
                .response
                .labelled_by(nhan_kl.id);
            });
            if ghi_ra != cfg.ghi_ra {
                cfg.giu_ten_1vb = ghi_ra == crate::chuc_nang::tach_van_ban::core::dau_ra::GhiRa::GhiDe;
                cfg.da_chon_dau_ra = true;
                cfg.ghi_ra = ghi_ra;
                self.cfg_doi = true;
            }
            if ui.add_enabled(!self.thu_muc.trim().is_empty() && !khoa, nut("Vị trí lưu")).on_hover_text("Thư mục đích, mẫu tên file; xem trước kết quả tách").clicked() {
                self.mo_dau_ra = true;
            }
        });
    }

    pub(super) fn hang_tab(&mut self, ui: &mut egui::Ui, cfg: &mut CauHinh) {
        let cao = chu_de::khung(32.0);
        let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), cao), Sense::hover());
        ui.painter().rect_filled(rect, 0.0, NEN_TIEU_DE);
        ui.painter().hline(rect.x_range(), rect.bottom() - 0.5, Stroke::new(1.0, VIEN_NHAT));
        let mut x = rect.left();
        let so_hs = self.bang.as_ref().map_or(self.xem_truoc.ten.len(), |b| b.ho_so.len());
        let so_vb = self.tong_van_ban();
        for (tab, chu, bat) in [(Tab::HoSo, format!("Hồ sơ ({})", so_nguyen(so_hs)), true), (Tab::VanBan, format!("Văn bản ({})", so_nguyen(so_vb)), self.da_phan_tich())] {
            let chon = self.tab == tab;
            let font = egui::FontId::proportional(chu_de::co(13.0));
            let rong = ui.fonts_mut(|f| f.layout_no_wrap(chu.clone(), font.clone(), CHU).size().x) + 36.0;
            let r = Rect::from_min_size(egui::pos2(x, rect.top()), egui::vec2(rong, cao));
            let phan_hoi = ui.interact(r, ui.scope_id().with(("tab", tab == Tab::HoSo)), if bat { Sense::click() } else { Sense::hover() });
            phan_hoi.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, bat, chon, &chu));
            if chon {
                ui.painter().rect_filled(r, 0.0, Color32::WHITE);
                ui.painter().hline(r.x_range(), r.bottom() - 1.0, Stroke::new(1.0, VIEN_TAB_CHON));
            } else if bat && phan_hoi.hovered() {
                ui.painter().rect_filled(r, 0.0, crate::giao_dien::chu_de::NUT_HOVER);
            }
            ui.painter().vline(r.right() - 0.5, r.y_range(), Stroke::new(1.0, VIEN_NHAT));
            let mau = if !bat { CHU_MO } else { CHU };
            ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, &chu, font, mau);
            if phan_hoi.clicked() {
                self.tab = tab;
            }
            if !bat {
                phan_hoi.on_hover_text("Phân tích thư mục trước");
            }
            x += rong;
        }
        // Bên phải tab Văn bản: nút thu gọn / mở rộng cột trái (áp cho cả hai tab), căn thẳng mép phải cột trái
        let x_nut = match self.phai_cot_trai {
            Some(p) if !self.trai_gon => (p - 30.0).max(x + 6.0),
            _ => x + 6.0,
        };
        if crate::giao_dien::cot_trai::nut_thu_gon(ui, Rect::from_min_size(egui::pos2(x_nut, rect.top()), egui::vec2(24.0, cao)), &mut self.trai_gon) {
            self.hs_dang_cuon = None;
            self.cuon_ds_vb = true;
        }
        // Bên phải: chữ tiến độ + nút ẩn/hiện dòng thư mục
        let nut_r = Rect::from_min_size(egui::pos2(rect.right() - 30.0, rect.top() + (cao - 24.0) / 2.0), egui::vec2(24.0, 24.0));
        let nut_an = ui.interact(nut_r, ui.scope_id().with("an_dong"), Sense::click());
        let an = cfg.an_dong_thu_muc;
        // Nút icon nét (như .nutgon prototype): nền xanh nhạt khi rê chuột
        if nut_an.hovered() {
            ui.painter().rect(nut_r, 3.0, Color32::from_rgb(0xE5, 0xF3, 0xFF), Stroke::new(1.0, Color32::from_rgb(0xCC, 0xE8, 0xFF)), StrokeKind::Inside);
        }
        bieu_tuong::ve(ui.painter(), Rect::from_center_size(nut_r.center(), egui::vec2(15.0, 15.0)), if an { BieuTuong::HienDong } else { BieuTuong::AnDong }, Color32::from_gray(0x44));
        if nut_an.on_hover_text(if an { "Hiện thanh Đầu vào (Thư mục · Chọn · Phân tích · Vị trí lưu)" } else { "Ẩn thanh Đầu vào — mở rộng vùng duyệt" }).clicked() {
            cfg.an_dong_thu_muc = !an;
            self.cfg_doi = true;
        }
        let (chu, ty_le) = self.chu_trang_thai();
        // Dừng giữa chừng: chữ cam đậm trên nền cam nhạt cho nổi; xong: chữ xanh lá
        let (mau_chu, nen) = if ty_le.is_some() {
            (CHU_PHU, None)
        } else if chu.starts_with("Đã dừng") {
            (Color32::from_rgb(0xB8, 0x5F, 0x00), Some(Color32::from_rgb(0xFF, 0xF1, 0xDC)))
        } else if chu.starts_with("Phân tích xong") || chu.starts_with("Đã tách xong") {
            (XANH_LA, None)
        } else {
            (CHU_PHU, None)
        };
        let font = egui::TextStyle::Small.resolve(ui.style());
        let g = ui.painter().layout_no_wrap(chu, font, mau_chu);
        let o = Rect::from_min_size(egui::pos2(nut_r.left() - 12.0 - g.size().x, rect.center().y - g.size().y / 2.0), g.size());
        if let Some(nen) = nen {
            ui.painter().rect(o.expand2(egui::vec2(8.0, 3.0)), 3.0, nen, Stroke::new(1.0, Color32::from_rgb(0xF0, 0xB9, 0x7A)), StrokeKind::Inside);
        }
        ui.painter().galley(o.min, g, mau_chu);

        if let Some(p) = ty_le {
            let day = Rect::from_min_max(egui::pos2(rect.left(), rect.bottom() - 2.0), egui::pos2(rect.right(), rect.bottom()));
            ui.painter().rect_filled(day, 0.0, XAM_TIEN_DO.gamma_multiply(0.35));
            ui.painter().rect_filled(Rect::from_min_size(day.min, egui::vec2(day.width() * p, 2.0)), 0.0, XANH_NUT);
        }
    }

    /// Chữ trạng thái của lần chạy gần nhất (đang đọc / đang phân tích / kết quả) và tiến độ 0..1 nếu đang chạy.
    pub(super) fn chu_trang_thai(&self) -> (String, Option<f32>) {
        match &self.chay {
            // Bộ đếm thời gian chạy (từ lúc bấm Phân tích, gồm bước đọc thư mục)
            Some(Chay::Mo { .. }) => (format!("Đang đọc thư mục… ({})", gio_phut_giay(self.bat_dau_pt.map_or(Duration::ZERO, |t| t.elapsed()))), Some(0.0)),
            Some(Chay::PhanTich { tong, xong, bat_dau, .. }) => {
                let p = *xong as f32 / (*tong).max(1) as f32;
                (format!("Đang phân tích {}% ({})", (p * 100.0) as u32, gio_phut_giay(bat_dau.elapsed())), Some(p))
            }
            // Đang tách: tiến độ nằm trong popup, header chỉ ghi chữ
            None => (self.trang_thai.clone(), None),
        }
    }

    pub(super) fn tong_van_ban(&mut self) -> usize {
        self.ds_vb.len()
    }

    /// Khung phải khi đã chọn thư mục nhưng chưa Phân tích: số hồ sơ đọc được + nút Phân tích.
    pub(super) fn goi_y_phan_tich(&mut self, ui: &mut egui::Ui, cfg: &CauHinh) {
        let x = &self.xem_truoc;
        let (chu, co_nut) = if x.nhan.is_some() && !x.da_duyet {
            (format!("Đang đọc danh sách PDF… {} hồ sơ", so_nguyen(x.pdf.len())), false)
        } else if x.pdf.is_empty() && !x.da_duyet {
            // Không có luồng đọc (đường dẫn không phải thư mục) hoặc luồng đã dừng mà chưa duyệt xong
            ("Chưa đọc được thư mục — kiểm tra đường dẫn, hoặc bấm × rồi Chọn lại".to_string(), false)
        } else if x.pdf.is_empty() {
            ("Thư mục không có file PDF nào".to_string(), false)
        } else {
            (format!("{} hồ sơ PDF — bấm Phân tích để xem trang và gắn nhãn", so_nguyen(x.pdf.len())), true)
        };
        ui.add_space((ui.available_height() * 0.4).max(24.0));
        ui.vertical_centered(|ui| {
            ui.label(RichText::new(chu).color(CHU_PHU));
            if co_nut {
                ui.add_space(10.0);
                if ui.add(nut_mau("Phân tích", XANH_LA).min_size(egui::vec2(chu_de::khung(110.0), chu_de::khung(28.0)))).clicked() {
                    self.bam_phan_tich(&cfg.cau_hinh_phan_tich());
                }
            }
        });
    }

    /// Dòng trạng thái dưới lưới (trong vùng duyệt): số trang trong lưới / đã xoá / đã chọn, hoàn tác / làm lại, trạng thái lưu nhãn.
    pub(super) fn dong_trang_thai(&mut self, ui: &mut egui::Ui, cfg: &CauHinh, viec: &mut Vec<Viec>) {
        let Some(b) = &self.bang else { return };
        let mut o_luu = None;
        ui.horizontal(|ui| {
            let mut job = egui::text::LayoutJob::default();
            let rh = bang_kieu::bang(ui.ctx()).la_red_hat;
            let chu_an = self.an.chu_dem(self.ho_so_loc.map_or(b.tong, |h| b.dem_ho_so(h)));
            let (n_luoi, n_xoa, n_chon) = (so_nguyen(self.thu_tu.len()), so_nguyen(b.tong.da_xoa as usize), so_nguyen(self.chon.so_luong()));
            if rh {
                // Red Hat: chữ thường không đậm, chỉ số liệu đổi sang màu đậm
                let dinh_dang = |mau: Color32| egui::TextFormat { font_id: rh::chu(12.5), color: mau, ..Default::default() };
                for (i, (ten, gia_tri)) in [("Trong lưới", &n_luoi), ("Đã xoá", &n_xoa), ("Đã chọn", &n_chon)].into_iter().enumerate() {
                    job.append(&format!("{}{ten}: ", if i == 0 { "" } else { " · " }), 0.0, dinh_dang(rh::CHU_PHU));
                    job.append(gia_tri, 0.0, dinh_dang(rh::CHU));
                }
                if !chu_an.is_empty() {
                    job.append(&format!(" · {chu_an}"), 0.0, dinh_dang(rh::CHU_PHU));
                }
            } else {
                job.append(&format!("Trong lưới: {n_luoi} · Đã xoá: {n_xoa} · Đã chọn: {n_chon}{}", if chu_an.is_empty() { String::new() } else { format!(" · {chu_an}") }), 0.0, chu_dong(CHU_PHU, false));
            }
            ui.label(job);
            self.bao_tam(ui);
            // Cắt nâng cao đang áp: nhắc luôn ở đáy, link sang tab Văn bản xem các file sẽ tạo
            if let Some(chu) = self.chu_cat_nang_cao() {
                ui.label(RichText::new(format!(" · {chu}")).color(super::cat_nang_cao::TIM));
                if ui.link(format!("{} file →", so_nguyen(self.ds_vb.len()))).on_hover_text("Xem các file sẽ tạo ở tab Văn bản").clicked() {
                    viec.push(Viec::XemFileCat);
                }
            }
            ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                if cfg.luu_nhan == LuuNhan::BangTay && ui.add_enabled(b.chua_luu, nut_nho("Lưu nhãn")).on_hover_text("Ctrl+S").clicked() {
                    viec.push(Viec::LuuNhan);
                }
                let chu_luu = RichText::new(if cfg.luu_nhan == LuuNhan::TuDong { "Tự động lưu index_and_blank.txt" } else { "Lưu bằng tay index_and_blank.txt" }).color(CHU_PHU);
                let r = ui.label(if rh { chu_luu.font(rh::chu(12.5)) } else { chu_luu.size(chu_de::co(12.0)) });
                o_luu = Some(r.rect);
                let r = if b.chua_luu { r.on_hover_text("Có thay đổi chưa lưu") } else { r.on_hover_text("Đã lưu") };
                if b.chua_luu {
                    ui.painter().circle_filled(r.rect.right_top() + egui::vec2(5.0, 1.0), 3.5, Color32::from_rgb(0xE8, 0x11, 0x23));
                }
            });
        });
        self.o_luu_nhan = o_luu;
    }

    /// Báo tạm (vd "Đã hoàn tác …") ở dòng trạng thái.
    pub(super) fn bao_tam(&self, ui: &mut egui::Ui) {
        if let Some((chu, _)) = &self.bao {
            ui.label(RichText::new(chu).color(VIEN_TAB_CHON));
        }
    }

    /// Nội dung hộp hỏi Phân tích lại (`*…*` = đậm): có bộ đếm thì nêu số thao tác sẽ mất.
    pub(super) fn chu_hoi_phan_tich_lai(&self) -> String {
        match self.dem.tong {
            0 => "Nhãn sửa tay, Split, góc xoay, trang đã duyệt, trang đã xoá và các lần xoá ghim sẽ mất; phân tích và nạp lại từ đầu, nhãn tính lại theo Cấu hình.".to_string(),
            n => format!("*{} thao tác* (xoay, xác nhận, xoá trang, gán nhãn, nét bút, vùng xoá…) sẽ bị xoá sạch, phân tích và nạp lại từ đầu.", so_nguyen(n as usize)),
        }
    }

    /// Hộp "Nhãn chưa lưu" (chế độ lưu tay) trước khi rời thư mục: Lưu / Bỏ thì làm tiếp việc đang chờ, Huỷ thì ở lại.
    pub(super) fn hop_hoi_luu(&mut self, ctx: &egui::Context, ch: &CauHinhPhanTich) {
        let Some(viec) = self.hoi_luu.clone() else { return };
        let chu = "Có thay đổi nhãn chưa lưu. Lưu trước khi rời thư mục này?";
        // 0 = Huỷ, 1 = Bỏ, 2 = Lưu
        let mut chon = None;
        if bang_kieu::bang(ctx).la_red_hat {
            use crate::giao_dien::hop_thuc_hien::{self as ht, KetQuaHop, KieuNutHop, NutHop};
            let nut = [NutHop::moi("Huỷ", KieuNutHop::Vien), NutHop::moi("Bỏ", KieuNutHop::Vien), NutHop::moi("Lưu", KieuNutHop::Chinh).icon("luu")];
            match ht::hop(ctx, "hoi_luu_rh", "Nhãn chưa lưu", |ui| ht::bao(ui, ht::KieuBao::Vang, chu), "", &nut) {
                Some(KetQuaHop::Nut(i)) => chon = Some(i),
                Some(_) => chon = Some(0),
                None => {}
            }
        } else {
            khung_hop::hop(ctx, "hoi_luu", 340.0, "Nhãn chưa lưu", |ui| {
                khung_hop::than_chu(ui, chu);
                khung_hop::chan(ui, |ui| {
                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        if ui.add(khung_hop::nut_chan_mau("Lưu", XANH_LA)).clicked() {
                            chon = Some(2);
                        }
                        if ui.add(khung_hop::nut_chan("Bỏ")).clicked() {
                            chon = Some(1);
                        }
                        if ui.add(khung_hop::nut_chan("Huỷ")).clicked() {
                            chon = Some(0);
                        }
                    });
                });
            });
        }
        let Some(c) = chon else { return };
        self.hoi_luu = None;
        if c == 0 {
            // Huỷ: ở lại thư mục đang mở (ô đường dẫn đã sửa thì trả về đường dẫn cũ)
            if let (super::ViecChoLuu::DoiThuMuc, Some(p)) = (&viec, &self.phien) {
                self.thu_muc = p.goc.display().to_string();
            }
            return;
        }
        if c == 2 {
            self.luu_nhan();
            if self.chua_luu() {
                return; // lưu lỗi: dòng trạng thái đã báo, không rời thư mục
            }
        } else {
            self.bo_luu = true;
        }
        match viec {
            super::ViecChoLuu::DatLai => self.dat_lai(),
            super::ViecChoLuu::DoiThuMuc => {} // khung sau tự đổi thư mục
            super::ViecChoLuu::CapNhat => self.bam_cap_nhat(ch),
            super::ViecChoLuu::GanDay(p) => {
                self.mo_tu_gan_day(&p);
            }
        }
    }

    pub(super) fn hop_phan_tich_lai(&mut self, ctx: &egui::Context, ch: &CauHinhPhanTich) {
        if !self.hoi_phan_tich_lai {
            return;
        }
        let chu = self.chu_hoi_phan_tich_lai();
        let mut chon = None;
        if bang_kieu::bang(ctx).la_red_hat {
            use crate::giao_dien::hop_thuc_hien::{self as ht, KetQuaHop, KieuNutHop, NutHop};
            let nut = [NutHop::moi("Huỷ", KieuNutHop::Vien), NutHop::moi("Phân tích lại", KieuNutHop::Chinh).icon("lam_moi")];
            match ht::hop(ctx, "hoi_phan_tich_lai_rh", "Phân tích lại từ đầu?", |ui| ht::bao(ui, ht::KieuBao::Vang, &chu), "", &nut) {
                Some(KetQuaHop::Nut(1)) => chon = Some(true),
                Some(_) => chon = Some(false),
                None => {}
            }
        } else {
        khung_hop::hop(ctx, "hoi_phan_tich_lai", 340.0, "Phân tích lại từ đầu?", |ui| {
            khung_hop::than_chu(ui, &chu);
            khung_hop::chan(ui, |ui| {
                ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                    if ui.add(khung_hop::nut_chan_mau("Phân tích lại", XANH_LA)).clicked() {
                        chon = Some(true);
                    }
                    if ui.add(khung_hop::nut_chan("Huỷ")).clicked() {
                        chon = Some(false);
                    }
                });
            });
        });
        }
        if let Some(c) = chon {
            self.hoi_phan_tich_lai = false;
            if c {
                // Đang phân tích nền các trang còn thiếu (sau khi mở thư mục): dừng trước khi làm lại
                if let Some(Chay::PhanTich { hang, .. }) = &self.chay {
                    hang.dung();
                }
                self.bat_dau(ch, true);
            }
        }
    }

    /// Popup mở lại thư mục làm dở (bộ đếm đã lưu > 0): "Tiếp tục" (hoặc Esc) đóng; "Phân tích lại từ đầu" đi qua hộp
    /// hỏi Phân tích lại.
    pub(super) fn hop_phien_dang_do(&mut self, ctx: &egui::Context) {
        let Some(d) = self.hoi_phien_dang_do else { return };
        if self.hoi_phan_tich_lai {
            return;
        }
        let (gio, tong) = (dem_thao_tac::chu_gio(d.luc_cuoi), so_nguyen(d.tong as usize));
        let mut chon = None;
        if bang_kieu::bang(ctx).la_red_hat {
            use crate::giao_dien::hop_thuc_hien::{self as ht, KetQuaHop, KieuNutHop, NutHop};
            let nut = [NutHop::moi("Phân tích lại từ đầu", KieuNutHop::Vien), NutHop::moi("Tiếp tục", KieuNutHop::Chinh)];
            let than = |ui: &mut egui::Ui| {
                ui.label(format!("Phiên làm cuối được load: {gio}"));
                ui.label(format!("Tổng số thao tác: {tong}"));
            };
            match ht::hop(ctx, "hoi_phien_dang_do_rh", "Thư mục đang làm dở", than, "", &nut) {
                Some(KetQuaHop::Nut(0)) => chon = Some(true),
                Some(_) => chon = Some(false),
                None => {}
            }
        } else {
            let kq = khung_hop::hop(ctx, "hoi_phien_dang_do", 340.0, "Thư mục đang làm dở", |ui| {
                egui::Frame::new().inner_margin(Margin::symmetric(16, 14)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().item_spacing.y = 4.0;
                    ui.label(format!("Phiên làm cuối được load: {gio}"));
                    ui.label(format!("Tổng số thao tác: {tong}"));
                });
                khung_hop::chan(ui, |ui| {
                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        if ui.add(khung_hop::nut_chan_mau("Tiếp tục", XANH_LA)).clicked() {
                            chon = Some(false);
                        }
                        if ui.add(khung_hop::nut_chan("Phân tích lại từ đầu")).clicked() {
                            chon = Some(true);
                        }
                    });
                });
            });
            if kq.should_close() {
                chon = Some(false);
            }
        }
        if let Some(lam_lai) = chon {
            self.hoi_phien_dang_do = None;
            // Bộ đếm > 0 nên hộp hỏi lại luôn hiện với số thao tác
            self.hoi_phan_tich_lai = lam_lai;
        }
    }
}
