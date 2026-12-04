//! Vẽ màn Đếm: hàng thư mục, dòng tóm tắt, thanh tiến độ, popup "Đã đếm xong".

use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use eframe::egui::{self, Align, Color32, CornerRadius, Layout, Margin, RichText, Stroke, TextStyle};

use super::loc::lien_ket;
use super::{BoLoc, LocKySo, UngDung, DO_SAM, THONG_BAO_THONG_KE};
use crate::giao_dien::bang_kieu;
use crate::giao_dien::chon_thu_muc::mo_bang_he_dieu_hanh;
use crate::giao_dien::chu_de;
use crate::giao_dien::chu_de::{CHU, CHU_MO, CHU_PHU, DO, HO_FONT_DAM, NEN, NEN_TIEU_DE, NUT_HOVER, VIEN, VIEN_NHAT, XAM_TIEN_DO, XANH_COBALT, XANH_LA};
use crate::giao_dien::dinh_dang::{so_nguyen, so_thuc, thoi_gian_phut_giay};
use crate::giao_dien::widget::{nut, nut_mau, nut_xoa_trong_o, LE_O_CO_NUT_XOA, RONG_NUT};

/// Nút copy vẽ bằng hình (hai tờ giấy chồng nhau), không phụ thuộc font có ký tự biểu tượng
fn nut_copy(ui: &mut egui::Ui, bat: bool) -> egui::Response {
    let (rect, phan_hoi) = ui.allocate_exact_size(egui::vec2(24.0, 24.0), if bat { egui::Sense::click() } else { egui::Sense::hover() });
    let painter = ui.painter();
    if bat && phan_hoi.hovered() {
        painter.rect_filled(rect, 4.0, NUT_HOVER);
    }
    let mau = if bat { CHU } else { CHU_MO };
    let net = Stroke::new(1.3, mau);
    let sau = egui::Rect::from_min_size(rect.min + egui::vec2(6.0, 5.0), egui::vec2(9.0, 11.0));
    let truoc = sau.translate(egui::vec2(3.5, 3.5));
    painter.rect_stroke(sau, 1.5, net, egui::StrokeKind::Middle);
    painter.rect(truoc, 1.5, if bat && phan_hoi.hovered() { NUT_HOVER } else { NEN }, net, egui::StrokeKind::Middle);
    if bat {
        phan_hoi.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        phan_hoi
    }
}

impl UngDung {
    fn hang_thu_muc(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        self.nhan_so_pdf();
        ui.horizontal(|ui| {
            let ranh = self.dang_dem.is_none();
            let nhan = ui.label("Thư mục PDF:");
            let rong_o = ui.available_width() - 2.0 * (RONG_NUT + ui.spacing().item_spacing.x);
            let o = egui::TextEdit::singleline(&mut self.thu_muc).desired_width(rong_o).margin(LE_O_CO_NUT_XOA);
            let phan_hoi = ui.add_enabled(ranh, o).labelled_by(nhan.id);
            // ⓧ: bỏ thư mục, xoá kết quả — như lúc mới mở chức năng
            self.dang_go = phan_hoi.has_focus();
            if ranh && !self.thu_muc.is_empty() && nut_xoa_trong_o(ui, phan_hoi.rect, "Xoá thư mục") {
                self.thu_muc.clear();
                self.xoa_ket_qua();
            }
            if ranh && phan_hoi.lost_focus() {
                if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    self.bat_dau_dem(&ctx);
                } else if self.dong.is_empty() {
                    // Gõ / dán đường dẫn rồi rời ô: quét số PDF như khi bấm Chọn
                    self.chon_thu_muc(self.thu_muc.clone(), &ctx);
                }
            }
            if ui.add_enabled(ranh, nut("Chọn")).clicked() {
                if let Some(p) = rfd::FileDialog::new().set_title("Chọn thư mục chứa PDF").pick_folder() {
                    // Chọn thư mục mới: xoá bảng kết quả cũ, quét số file PDF
                    self.chon_thu_muc(p.display().to_string(), &ctx);
                }
            }
            match &self.dang_dem {
                None => {
                    if ui.add(nut_mau("Đếm", XANH_LA)).clicked() {
                        self.bat_dau_dem(&ctx);
                    }
                }
                Some(d) if d.dung.load(Ordering::Relaxed) => {
                    ui.add_enabled(false, nut("Đang dừng"));
                }
                Some(d) => {
                    if ui.add(nut_mau("Dừng", DO)).clicked() {
                        d.dung.store(true, Ordering::Relaxed);
                    }
                }
            }
        });
    }

    fn dong_tom_tat(&mut self, ui: &mut egui::Ui) {
        let tk = self.thong_ke.clone();
        let so_file = self.tien_do.map(|(d, _)| d).or(self.so_pdf).unwrap_or(0);
        ui.horizontal(|ui| {
            let muc = |ui: &mut egui::Ui, nhan: &str, gia_tri: String| {
                ui.label(RichText::new(nhan).color(CHU_PHU));
                ui.label(RichText::new(gia_tri));
                ui.add_space(14.0);
            };
            muc(ui, "File PDF:", so_nguyen(so_file));
            muc(ui, "Số trang:", so_nguyen(tk.trang));
            match self.quy_a4_hien_tai() {
                Some(q) => muc(ui, "Quy ra A4:", so_thuc(q)),
                None => {
                    ui.label(RichText::new("Quy ra A4:").color(CHU_PHU));
                    ui.label(RichText::new("?").color(DO)).on_hover_text("Có ô hệ số không phải là số");
                    ui.add_space(14.0);
                }
            }
            // Cảnh báo và File lỗi là liên kết lọc như hàng Chi tiết
            for (nhan, so, loc) in [("Cảnh báo:", tk.canh_bao, BoLoc::CanhBao), ("File lỗi:", tk.loi, BoLoc::Loi)] {
                ui.label(RichText::new(nhan).color(CHU_PHU));
                let mau = if so > 0 { DO_SAM } else { CHU };
                if lien_ket(ui, RichText::new(so_nguyen(so)).color(mau), self.bo_loc == loc, so > 0) {
                    self.bam_loc(loc);
                }
                ui.add_space(14.0);
            }
            // Ký số: liên kết lọc nhanh các file đã ký số
            ui.label(RichText::new("Ký số:").color(CHU_PHU));
            let dang_loc_ky = self.loc_ky_so == LocKySo::Co;
            let mau_ky = if tk.da_ky > 0 { XANH_COBALT } else { CHU };
            if lien_ket(ui, RichText::new(so_nguyen(tk.da_ky)).color(mau_ky), dang_loc_ky, tk.da_ky > 0) {
                self.loc_ky_so = if dang_loc_ky { LocKySo::TatCa } else { LocKySo::Co };
            }
            ui.add_space(14.0);

            // Nút copy ngay sau "File lỗi": chép khối "KẾT QUẢ ĐẾM", chỉ bấm được sau khi đếm xong
            let co_ket_qua = self.dang_dem.is_none() && self.ket_qua_chep.is_some();
            let nut = nut_copy(ui, co_ket_qua);
            let nut = if co_ket_qua { nut.on_hover_text("Sao chép kết quả đếm") } else { nut.on_hover_text("Chỉ sao chép được sau khi đếm xong") };
            if co_ket_qua && nut.clicked() {
                if let Some(chu) = &self.ket_qua_chep {
                    ui.ctx().copy_text(chu.clone());
                    self.da_chep_luc = Some(Instant::now());
                }
            }
            if let Some(luc) = self.da_chep_luc {
                if luc.elapsed() < Duration::from_secs(2) {
                    ui.add_space(6.0);
                    ui.label(RichText::new("Đã sao chép").color(CHU_PHU));
                    ui.ctx().request_repaint_after(Duration::from_millis(200));
                } else {
                    self.da_chep_luc = None;
                }
            }

            let quy_tac_doi = self.quy_tac_da_dung.is_some_and(|cu| cu != self.quy_tac);
            if quy_tac_doi && self.dang_dem.is_none() {
                ui.add_space(14.0);
                ui.label(RichText::new("Cấu hình quy A4 đã đổi – bấm Đếm để đếm và ghi lại file kết quả").italics().color(CHU_PHU));
            }

            // Bên phải: Check ký số, Check DPI, liên kết Hệ số
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_enabled(self.dang_dem.is_none(), egui::Checkbox::new(&mut self.kiem_tra_dpi, "Check DPI")).on_hover_text(
                    "Tính DPI ảnh scan và cảnh báo trang có DPI khác 300.\nChạy nội dung từng trang nên chậm với tài liệu văn bản nhiều trang; tắt để đếm nhanh.",
                );
                ui.add_space(6.0);
                ui.add_enabled(self.dang_dem.is_none(), egui::Checkbox::new(&mut self.kiem_tra_ky, "Check ký số")).on_hover_text(
                    "Kiểm tra từng file PDF đã ký số hay chưa (đọc AcroForm, một lần mỗi file).\nNhẹ hơn Check DPI nhiều.",
                );
            });
        });
    }

    fn thanh_trang_thai(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| self.thanh_tien_do(ui));
    }

    /// Thanh tiến độ xám kiểu bản Python: "100% (48/48 files)"; khi có lỗi thì hiện lỗi thay thế
    fn thanh_tien_do(&self, ui: &mut egui::Ui) {
        if self.trang_thai.starts_with("Lỗi") {
            ui.label(RichText::new(&self.trang_thai).color(DO_SAM));
            return;
        }
        let (ty_le, chu) = match self.tien_do {
            Some((d, t)) if t > 0 => (d as f32 / t as f32, format!("{}% ({d}/{t} files)", d * 100 / t)),
            Some(_) => (1.0, "Không có file PDF nào".to_string()),
            None => (0.0, self.trang_thai.clone()),
        };
        // Chữ "% (x/y files)" vẽ vào chính giữa thanh (mặc định egui đặt chữ lệch trái)
        let thanh = ui.add(egui::ProgressBar::new(ty_le).desired_width(ui.available_width()).desired_height(20.0).fill(XAM_TIEN_DO).corner_radius(3));
        ui.painter().text(thanh.rect.center(), egui::Align2::CENTER_CENTER, chu, TextStyle::Body.resolve(ui.style()), CHU);
    }

    /// Popup kiểu hộp thoại: phần đầu (tiêu đề, thư mục), phần thông tin 2 cột, phần nút căn phải
    fn popup_xong(&mut self, ctx: &egui::Context) {
        let co_telegram = self.co_telegram;
        let chep = self.ket_qua_chep.clone();
        let Some(tb) = &self.thong_bao else {
            return;
        };
        const RONG: f32 = 420.0;
        const BO_GOC: u8 = 6;
        let (mut mo, mut dong) = (false, false);
        let khung = egui::Frame::popup(&ctx.global_style()).fill(Color32::WHITE).stroke(Stroke::new(1.0, VIEN)).inner_margin(Margin::ZERO).corner_radius(BO_GOC);
        let phan_hoi = egui::Modal::new(egui::Id::unique("popup_xong")).frame(khung).show(ctx, |ui| {
            ui.set_width(RONG);
            ui.spacing_mut().item_spacing.y = 0.0;
            // Chữ trong popup nhỏ hơn cửa sổ chính một chút cho cân đối với khung 420px
            ui.style_mut().text_styles.insert(TextStyle::Body, egui::FontId::proportional(chu_de::co(12.0)));

            // Phần đầu: nền xám nhạt, tiêu đề và tên thư mục
            let dau = CornerRadius { nw: BO_GOC, ne: BO_GOC, sw: 0, se: 0 };
            egui::Frame::new().fill(NEN_TIEU_DE).corner_radius(dau).inner_margin(Margin { left: 20, right: 20, top: 14, bottom: 12 }).show(ui, |ui| {
                ui.set_width(RONG - 40.0);
                ui.spacing_mut().item_spacing.y = 4.0;
                // Một dòng: "Đã đếm xong" + tên thư mục in đậm
                let tieu_de = if tb.da_dung { "Đã dừng đếm " } else { "Đã đếm xong " };
                let mut dong_tieu_de = egui::text::LayoutJob::default();
                let co_chu = egui::FontId::proportional(chu_de::co(14.0));
                dong_tieu_de.append(tieu_de, 0.0, egui::TextFormat { font_id: co_chu, color: CHU, ..Default::default() });
                dong_tieu_de.append(&tb.ten_thu_muc, 0.0, egui::TextFormat { font_id: egui::FontId::new(chu_de::co(14.0), egui::FontFamily::Name(HO_FONT_DAM.into())), color: CHU, ..Default::default() });
                ui.add(egui::Label::new(dong_tieu_de).truncate());
            });
            ui.painter().hline(ui.max_rect().x_range(), ui.cursor().top(), Stroke::new(1.0, VIEN_NHAT));

            // Phần thông tin: nhãn xám bên trái, giá trị đậm bên phải, thẳng hàng
            egui::Frame::new().inner_margin(Margin { left: 20, right: 20, top: 16, bottom: 16 }).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                egui::Grid::new("thong_tin_xong").num_columns(2).spacing([18.0, 10.0]).show(ui, |ui| {
                    ui.label(RichText::new("Số file pdf:").color(CHU_PHU));
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        ui.label(RichText::new(format!("{} (đếm),", so_nguyen(tb.so_file_dem))));
                        ui.label(RichText::new(format!("{} (lỗi)", so_nguyen(tb.so_file_loi))).color(if tb.so_file_loi > 0 { DO_SAM } else { CHU }));
                    });
                    ui.end_row();
                    ui.label(RichText::new("Số trang:").color(CHU_PHU));
                    ui.label(RichText::new(format!("{} (không quy) / {} (quy A4)", so_nguyen(tb.so_trang), so_thuc(tb.quy_a4))));
                    ui.end_row();
                    ui.label(RichText::new("Thời gian đếm:").color(CHU_PHU));
                    ui.label(RichText::new(thoi_gian_phut_giay(tb.thoi_gian)));
                    ui.end_row();
                });
                if let Err(e) = &tb.ket_qua {
                    ui.add_space(10.0);
                    ui.colored_label(DO_SAM, e.as_str());
                }
                if co_telegram {
                    // Báo công khai cho người dùng: app gửi thống kê sử dụng về quản trị viên
                    ui.add_space(10.0);
                    ui.add(egui::Label::new(RichText::new(THONG_BAO_THONG_KE).small().color(CHU_PHU)).truncate())
                        .on_hover_text("Sau mỗi lần đếm xong, app gửi tên người dùng, tên máy, địa chỉ MAC, thư mục và số trang đã đếm về nhóm Telegram của quản trị viên");
                }
            });
            ui.painter().hline(ui.max_rect().x_range(), ui.cursor().top(), Stroke::new(1.0, VIEN_NHAT));

            // Phần nút: nền xám như cửa sổ chính.
            // Trái: Mở kết quả (nền như nút thường) · Giữa: Copy dữ liệu · Phải: Đóng
            let cuoi = CornerRadius { nw: 0, ne: 0, sw: BO_GOC, se: BO_GOC };
            egui::Frame::new().fill(NEN).corner_radius(cuoi).inner_margin(Margin { left: 20, right: 20, top: 12, bottom: 12 }).show(ui, |ui| {
                ui.set_width(RONG - 40.0);
                // Ba nút cùng độ rộng, căn giữa mỗi cột đều nhau → khoảng cách giữa các nút bằng nhau
                let rong_nut = egui::vec2(chu_de::khung(104.0), chu_de::khung(28.0));
                ui.columns(3, |c| {
                    c[0].with_layout(Layout::top_down(Align::Center), |ui| {
                        if tb.ket_qua.is_ok() {
                            mo = ui.add(nut("Mở kết quả").min_size(rong_nut)).clicked();
                        }
                    });
                    c[1].with_layout(Layout::top_down(Align::Center), |ui| {
                        if ui.add_enabled(chep.is_some(), nut("Copy dữ liệu").min_size(rong_nut)).clicked() {
                            if let Some(s) = &chep {
                                ui.ctx().copy_text(s.clone());
                            }
                        }
                    });
                    c[2].with_layout(Layout::top_down(Align::Center), |ui| {
                        dong = ui.add(nut("Đóng").min_size(rong_nut)).clicked();
                    });
                });
            });
        });
        if mo {
            if let Ok(p) = &tb.ket_qua {
                mo_bang_he_dieu_hanh(p);
            }
        }
        if mo || dong || phan_hoi.should_close() {
            self.thong_bao = None;
        }
    }
}

impl eframe::App for UngDung {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.ve(ui);
    }
}

impl UngDung {
    /// Nhận thư mục từ hộp chọn chạy nền (nút ở màn đầu).
    fn nhan_chon_thu_muc(&mut self, ctx: &egui::Context) {
        let Some(n) = &self.chon_tm else { return };
        match n.try_recv() {
            Ok(p) => {
                self.chon_tm = None;
                if let Some(p) = p {
                    self.mo_duong_dan(p, ctx);
                }
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => self.chon_tm = None,
            Err(std::sync::mpsc::TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(50)),
        }
    }

    /// Màn Đếm trang A4.
    pub(crate) fn ve(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        if let Some((kq, xong)) = self.nhan_su_kien() {
            self.luu_va_thong_bao(&kq, xong);
        }
        if let Some(h) = &mut self.hop_license {
            use crate::giao_dien::hop_license::KetQuaHop;
            match h.ve(&ctx, &self.license) {
                KetQuaHop::Mo => {}
                KetQuaHop::Dong => self.hop_license = None,
                KetQuaHop::DuocChay => {
                    self.hop_license = None;
                    self.bat_dau_dem(&ctx);
                }
            }
        }
        if self.dang_dem.is_some() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        self.nhan_chon_thu_muc(&ctx);

        if self.man_dau() {
            use crate::giao_dien::man_dau::{self, BamManDau};
            match man_dau::ve(ui, &man_dau::DEM) {
                Some(BamManDau::MoThuMuc) if self.chon_tm.is_none() => self.chon_tm = Some(crate::giao_dien::chon_thu_muc::chon_thu_muc_nen(&self.thu_muc, &ctx)),
                Some(BamManDau::Dan(p)) => {
                    self.mo_duong_dan(p, &ctx);
                }
                _ => {}
            }
        } else if bang_kieu::bang(&ctx).la_red_hat {
            self.ve_lam_viec_rh(ui);
        } else {
            egui::Panel::bottom("trang_thai").frame(egui::Frame::new().fill(NEN).inner_margin(Margin { left: 12, right: 12, top: 4, bottom: 8 })).show(ui, |ui| self.thanh_trang_thai(ui));
            egui::CentralPanel::default().frame(egui::Frame::new().fill(NEN).inner_margin(Margin { left: 12, right: 12, top: 10, bottom: 4 })).show(ui, |ui| {
                self.hang_thu_muc(ui);
                ui.add_space(2.0);
                self.dong_tom_tat(ui);
                ui.add_space(4.0);
                self.bang_ket_qua(ui);
            });
        }

        if bang_kieu::bang(&ctx).la_red_hat {
            self.hop_dem_rh(&ctx);
        } else {
            self.popup_xong(&ctx);
        }
    }
}
