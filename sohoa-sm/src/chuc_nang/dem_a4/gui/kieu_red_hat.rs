//! Màn làm việc Đếm ở mẫu Red Hat Console: nền xám, các khối là tấm trắng bo góc cách nhau `khe` (hàng thư mục, hàng số
//! liệu, khối bảng có hàng tab lọc theo khổ và dòng chân), nút viên thuốc, phông Red Hat. Việc đếm và bộ lọc giống bản Cổ
//! điển (`ve`); chỉ phần vẽ khác. Bảng chi tiết dùng lại `bang_chi_tiet`.

use std::path::Path;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;

use eframe::egui::{self, Align, Color32, Layout, Margin, Rect, RichText, Sense, Stroke, StrokeKind, TextStyle};

use super::bang::tron_pixel;
use super::{BoLoc, LocKySo, UngDung};
use crate::chung::pdf::dem::KHO;
use crate::giao_dien::bang_kieu;
use crate::giao_dien::chon_thu_muc::{chon_thu_muc_nen, mo_bang_he_dieu_hanh};
use crate::giao_dien::chu_de;
use crate::giao_dien::dinh_dang::{so_nguyen, so_thuc};
use crate::giao_dien::hop_thuc_hien::nut_do;
use crate::giao_dien::icon_svg;
use crate::giao_dien::rh::{self, KieuNut};

/// Việc khi bấm một ô số liệu: lọc theo cảnh báo / file lỗi / file đã ký số (bấm lại thì bỏ lọc).
#[derive(Clone, Copy, PartialEq)]
enum BamO {
    Loc(BoLoc),
    KySo,
}

/// Bề rộng ô tích: hộp vuông + khoảng cách + chữ.
fn rong_o_tich(p: &egui::Painter, nhan: &str) -> f32 {
    chu_de::khung(16.0) + 7.0 + p.layout_no_wrap(nhan.into(), rh::chu(13.5), rh::CHU).size().x
}

/// Ô tích kiểu Red Hat: hộp vuông bo 4, bật = nền màu nhấn + dấu tích trắng. Tự cấp chỗ; `ui` bị khoá thì mờ.
fn o_tich_rh(ui: &mut egui::Ui, bat: &mut bool, nhan: &str) -> egui::Response {
    let duoc = ui.is_enabled();
    let mau_chu = if duoc { rh::CHU } else { rh::CHU_MO };
    let g = ui.painter().layout_no_wrap(nhan.into(), rh::chu(13.5), mau_chu);
    let co = chu_de::khung(16.0);
    let (r, mut ph) = ui.allocate_exact_size(egui::vec2(co + 7.0 + g.size().x, chu_de::khung(32.0)), Sense::click());
    if ph.clicked() {
        *bat = !*bat;
        ph.mark_changed();
    }
    let gt = *bat;
    ph.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, duoc, gt, nhan));
    let xanh = chu_de::nhan(ui.ctx()).chinh;
    let hop = Rect::from_min_size(egui::pos2(r.left(), r.center().y - co / 2.0), egui::vec2(co, co));
    let p = ui.painter().clone();
    if gt {
        p.rect_filled(hop, 4.0, if duoc { xanh } else { rh::tron(xanh, Color32::WHITE, 0.45) });
        icon_svg::ve_net(ui, hop.shrink(3.0), "rh_tick", Some(Color32::WHITE), 2.4);
    } else {
        p.rect(hop, 4.0, Color32::WHITE, Stroke::new(1.5, if duoc { rh::CHU_MO } else { rh::VIEN }), StrokeKind::Inside);
    }
    p.galley(egui::pos2(hop.right() + 7.0, r.center().y - g.size().y / 2.0), g, mau_chu);
    if ph.has_focus() {
        p.rect_stroke(hop.expand(2.0), 6.0, Stroke::new(2.0, xanh), StrokeKind::Outside);
    }
    if duoc { ph.on_hover_cursor(egui::CursorIcon::PointingHand) } else { ph }
}

impl UngDung {
    /// Khung làm việc Red Hat: hàng thư mục | hàng số liệu | khối bảng, mỗi khối một tấm.
    pub(super) fn ve_lam_viec_rh(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        self.nhan_so_pdf();
        let bk = bang_kieu::bang(&ctx);
        let khe = bk.khe;
        // Khoảng cách giữa các khối do `khe` quyết định; trong mỗi khối giữ khoảng cách mặc định của giao diện
        let sp = ui.spacing().item_spacing;
        let nen = egui::Frame::new().fill(bk.nen).inner_margin(Margin::same(khe as i8));
        egui::CentralPanel::default().frame(nen).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            // Chữ trong màn dùng phông Red Hat
            for kieu in [TextStyle::Body, TextStyle::Button] {
                ui.style_mut().text_styles.insert(kieu, rh::chu(13.5));
            }
            ui.style_mut().text_styles.insert(TextStyle::Small, rh::chu(12.5));
            bang_kieu::tam(ui, bk, Margin::symmetric(16, 10), false, |ui| {
                ui.spacing_mut().item_spacing = sp;
                self.hang_thu_muc_rh(ui, &ctx);
            });
            ui.add_space(khe);
            self.hang_so_lieu_rh(ui, khe);
            ui.add_space(khe);
            bang_kieu::tam(ui, bk, Margin::ZERO, true, |ui| {
                ui.spacing_mut().item_spacing = sp;
                self.khung_bang_rh(ui);
            });
        });
    }

    /// Hàng "Thư mục PDF:": ô đường dẫn (có nút ✕ xoá), Chọn, hai ô tích Check, Đếm / Dừng.
    fn hang_thu_muc_rh(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let dung = self.dang_dem.as_ref().map(|d| Arc::clone(&d.dung));
        let ranh = dung.is_none();
        let da_bam_dung = dung.as_ref().is_some_and(|d| d.load(Ordering::Relaxed));
        let co_thu_muc = !self.thu_muc.trim().is_empty();
        let nhan_dem = if da_bam_dung { "Đang dừng" } else if ranh { "Đếm" } else { "Dừng" };
        ui.horizontal(|ui| {
            ui.set_min_height(chu_de::khung(34.0));
            ui.spacing_mut().item_spacing.x = 10.0;
            let nhan = ui.label(RichText::new("Thư mục PDF:").font(rh::chu(13.5)).color(rh::CHU));
            let f = rh::dam(13.0);
            let p = ui.painter();
            let rong_phai = rh::rong_nut(p, "Chọn", &f, Some(15.0), 14.0)
                + rh::rong_nut(p, nhan_dem, &f, Some(15.0), 14.0)
                + rong_o_tich(p, "Check ký số")
                + rong_o_tich(p, "Check DPI")
                + 1.0
                + 6.0 * 10.0;
            let rong_o = (ui.available_width() - rong_phai).max(120.0);
            let (r, _) = ui.allocate_exact_size(egui::vec2(rong_o, chu_de::khung(34.0)), Sense::hover());
            let p = ui.painter();
            p.rect(r, 6.0, Color32::WHITE, Stroke::new(1.0, Color32::from_rgb(0xc7, 0xc7, 0xc7)), StrokeKind::Inside);
            p.hline(r.x_range().shrink(5.0), r.bottom() - 0.5, Stroke::new(1.0, rh::CHU_MO));
            let co_x = ranh && !self.thu_muc.is_empty();
            let vung_go = Rect::from_min_max(r.min + egui::vec2(10.0, 0.0), egui::pos2(r.right() - if co_x { 34.0 } else { 10.0 }, r.bottom()));
            let o = egui::TextEdit::singleline(&mut self.thu_muc).frame(egui::Frame::NONE).font(rh::chu(13.5)).align(egui::Align2::LEFT_CENTER);
            let phan_hoi = ui.add_enabled_ui(ranh, |ui| ui.put(vung_go, o)).inner.labelled_by(nhan.id);
            self.dang_go = phan_hoi.has_focus();
            // ✕: bỏ thư mục, xoá kết quả — như lúc mới mở chức năng
            if co_x {
                let o_x = Rect::from_center_size(egui::pos2(r.right() - 18.0, r.center().y), egui::vec2(18.0, 18.0));
                let ph_x = ui.interact(o_x, ui.scope_id().with("dem_xoa_tm"), Sense::click());
                ph_x.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Xoá thư mục"));
                ui.painter().circle_filled(o_x.center(), 9.0, if ph_x.hovered() { rh::DO } else { rh::CHU_MO });
                icon_svg::ve_net(ui, Rect::from_center_size(o_x.center(), egui::vec2(10.0, 10.0)), "rh_x", Some(Color32::WHITE), 2.4);
                if ph_x.on_hover_text("Xoá thư mục").on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    self.thu_muc.clear();
                    self.xoa_ket_qua();
                    ctx.request_repaint();
                    return;
                }
            }
            if ranh && phan_hoi.lost_focus() {
                if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    self.bam_dem_rh(ctx);
                } else if self.dong.is_empty() {
                    // Gõ / dán đường dẫn rồi rời ô: quét số PDF như khi bấm Chọn
                    self.chon_thu_muc(self.thu_muc.clone(), ctx);
                }
            }
            if rh::nut_xep(ui, "Chọn", Some("rh_thu_muc"), KieuNut::Vien, ranh && self.chon_tm.is_none(), 32.0).clicked() {
                self.chon_tm = Some(chon_thu_muc_nen(&self.thu_muc, ctx));
            }
            let (v, _) = ui.allocate_exact_size(egui::vec2(1.0, chu_de::khung(22.0)), Sense::hover());
            ui.painter().rect_filled(v, 0.0, rh::VIEN_NHAT);
            ui.add_enabled_ui(ranh, |ui| {
                o_tich_rh(ui, &mut self.kiem_tra_ky, "Check ký số").on_hover_text("Kiểm tra từng file PDF đã ký số hay chưa (đọc AcroForm, một lần mỗi file).\nNhẹ hơn Check DPI nhiều.");
                o_tich_rh(ui, &mut self.kiem_tra_dpi, "Check DPI")
                    .on_hover_text("Tính DPI ảnh scan và cảnh báo trang có DPI khác 300.\nChạy nội dung từng trang nên chậm với tài liệu văn bản nhiều trang; tắt để đếm nhanh.");
            });
            match dung {
                None => {
                    let ph = rh::nut_xep(ui, nhan_dem, Some("chay_net"), KieuNut::Chinh, co_thu_muc, 32.0);
                    if (if co_thu_muc { ph } else { ph.on_hover_text("Chọn thư mục chứa PDF trước") }).clicked() {
                        self.bam_dem_rh(ctx);
                    }
                }
                Some(_) if da_bam_dung => {
                    rh::nut_xep(ui, nhan_dem, None, KieuNut::Vien, false, 32.0);
                }
                Some(d) => {
                    if nut_do(ui, nhan_dem, Some("dung"), true, 32.0).clicked() {
                        d.store(true, Ordering::Relaxed);
                    }
                }
            }
        });
    }

    /// Hàng ô số liệu: File PDF, Số trang, Quy ra A4, Cảnh báo, File lỗi, Ký số (ba ô cuối bấm để lọc) và ô sao chép kết quả.
    fn hang_so_lieu_rh(&mut self, ui: &mut egui::Ui, khe: f32) {
        let tk = self.thong_ke.clone();
        let so_file = self.tien_do.map(|(d, _)| d).or(self.so_pdf).unwrap_or(0);
        let cao = chu_de::khung(62.0);
        let (hang, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), cao), Sense::hover());
        let rong_chep = chu_de::khung(64.0);
        let rong_o = ((hang.width() - 6.0 * khe - rong_chep) / 6.0).max(40.0);
        let quy = self.quy_a4_hien_tai();
        let do_neu = |so: usize| if so > 0 { rh::DO } else { rh::CHU };
        let muc: [(String, &str, Color32, Option<BamO>, bool); 6] = [
            (so_nguyen(so_file), "File PDF", rh::CHU, None, false),
            (so_nguyen(tk.trang), "Số trang", rh::CHU, None, false),
            match quy {
                Some(q) => (so_thuc(q), "Quy ra A4", rh::CHU, None, false),
                None => ("?".into(), "Quy ra A4", rh::DO, None, false),
            },
            (so_nguyen(tk.canh_bao), "Cảnh báo", do_neu(tk.canh_bao), (tk.canh_bao > 0).then_some(BamO::Loc(BoLoc::CanhBao)), self.bo_loc == BoLoc::CanhBao),
            (so_nguyen(tk.loi), "File lỗi", do_neu(tk.loi), (tk.loi > 0).then_some(BamO::Loc(BoLoc::Loi)), self.bo_loc == BoLoc::Loi),
            (so_nguyen(tk.da_ky), "Ký số", rh::CHU, (tk.da_ky > 0).then_some(BamO::KySo), self.loc_ky_so == LocKySo::Co),
        ];
        let xanh = chu_de::nhan(ui.ctx()).chinh;
        let bo = chu_de::bo_tam();
        let mut bam = None;
        for (i, (so, nhan, mau, viec, chon)) in muc.into_iter().enumerate() {
            let r = Rect::from_min_size(hang.min + egui::vec2(i as f32 * (rong_o + khe), 0.0), egui::vec2(rong_o, cao));
            let ph = ui.interact(r, ui.scope_id().with(("dem_o_so_lieu", i)), if viec.is_some() { Sense::click() } else { Sense::hover() });
            if viec.is_some() {
                ph.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, chon, nhan));
            }
            let p = ui.painter();
            rh::tam(p, r);
            if chon {
                p.rect_stroke(r, bo, Stroke::new(1.5, xanh), StrokeKind::Inside);
            } else if viec.is_some() && ph.hovered() {
                p.rect_stroke(r, bo, Stroke::new(1.0, rh::VIEN), StrokeKind::Inside);
            }
            let g_so = p.layout_no_wrap(so, rh::dam(22.0), mau);
            let g_nhan = p.layout_no_wrap(nhan.into(), rh::chu(12.5), rh::CHU_PHU);
            let y = r.center().y - (g_so.size().y + g_nhan.size().y) / 2.0;
            let cao_so = g_so.size().y;
            p.galley(egui::pos2(r.left() + 16.0, y), g_so, mau);
            p.galley(egui::pos2(r.left() + 16.0, y + cao_so), g_nhan, rh::CHU_PHU);
            if let Some(v) = viec {
                if ph.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    bam = Some(v);
                }
            } else if quy.is_none() && i == 2 {
                ph.on_hover_text("Có ô hệ số không phải là số");
            }
        }
        match bam {
            Some(BamO::Loc(loc)) => self.bam_loc(loc),
            Some(BamO::KySo) => self.loc_ky_so = if self.loc_ky_so == LocKySo::Co { LocKySo::TatCa } else { LocKySo::Co },
            None => {}
        }
        self.o_sao_chep_rh(ui, Rect::from_min_size(egui::pos2(hang.right() - rong_chep, hang.top()), egui::vec2(rong_chep, cao)));
    }

    /// Ô sao chép khối "KẾT QUẢ ĐẾM": chỉ bấm được sau khi đếm xong; 2 giây sau khi chép hiện dấu tích.
    fn o_sao_chep_rh(&mut self, ui: &mut egui::Ui, r: Rect) {
        let co_ket_qua = self.dang_dem.is_none() && self.ket_qua_chep.is_some();
        let ph = ui.interact(r, ui.scope_id().with("dem_chep"), if co_ket_qua { Sense::click() } else { Sense::hover() });
        ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, co_ket_qua, "Sao chép kết quả đếm"));
        let vua_chep = self.da_chep_luc.is_some_and(|luc| luc.elapsed() < Duration::from_secs(2));
        if vua_chep {
            ui.ctx().request_repaint_after(Duration::from_millis(200));
        } else {
            self.da_chep_luc = None;
        }
        let p = ui.painter();
        rh::tam(p, r);
        if co_ket_qua && ph.hovered() {
            p.rect_stroke(r, chu_de::bo_tam(), Stroke::new(1.0, rh::VIEN), StrokeKind::Inside);
        }
        if vua_chep {
            icon_svg::ve_net(ui, Rect::from_center_size(r.center(), egui::vec2(20.0, 20.0)), "rh_tick", Some(rh::XANH_LA), 2.2);
        } else {
            let mau = if co_ket_qua { rh::CHU_VUA } else { rh::CHU_MO };
            let net = Stroke::new(1.6, mau);
            let c = r.center();
            p.rect_stroke(Rect::from_center_size(c + egui::vec2(-2.5, -2.5), egui::vec2(11.0, 13.0)), 2.5, net, StrokeKind::Middle);
            p.rect(Rect::from_center_size(c + egui::vec2(2.5, 2.5), egui::vec2(11.0, 13.0)), 2.5, Color32::WHITE, net, StrokeKind::Middle);
        }
        let tip = if vua_chep { "Đã sao chép" } else if co_ket_qua { "Sao chép kết quả đếm" } else { "Chỉ sao chép được sau khi đếm xong" };
        let ph = ph.on_hover_text(tip);
        if co_ket_qua && ph.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            if let Some(chu) = &self.ket_qua_chep {
                ui.ctx().copy_text(chu.clone());
                self.da_chep_luc = Some(std::time::Instant::now());
            }
        }
    }

    /// Khối bảng: hàng tab lọc theo khổ, bảng chi tiết (hoặc lời nhắc khi chưa có dòng), dòng chân.
    fn khung_bang_rh(&mut self, ui: &mut egui::Ui) {
        self.hang_tab_loc_rh(ui);
        let loc: Option<Vec<usize>> = self.dong_hien().map(<[usize]>::to_vec);
        let so_dong = loc.as_ref().map_or(self.dong.len(), Vec::len);
        let so_file = self.so_file_hien(loc.as_deref());
        let cao_chan = chu_de::khung(40.0);
        let rong = ui.available_width();
        let cao_bang = (ui.available_height() - cao_chan).max(60.0);
        if self.dong.is_empty() {
            let nhac = self.nhac_bang_trong();
            ui.allocate_ui_with_layout(egui::vec2(rong, cao_bang), Layout::centered_and_justified(egui::Direction::TopDown), |ui| {
                ui.label(RichText::new(nhac).font(rh::chu(13.5)).color(rh::CHU_PHU));
            });
        } else {
            let cao_dong = tron_pixel(ui, chu_de::khung(34.0));
            let file_can_mo = ui
                .allocate_ui_with_layout(egui::vec2(rong, cao_bang), Layout::top_down(Align::Min), |ui| {
                    ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
                    self.bang_chi_tiet(ui, loc.as_deref(), so_dong, cao_dong, cao_dong, true)
                })
                .inner;
            self.so_dong_da_cuon = self.dong.len();
            if let Some(p) = file_can_mo {
                mo_bang_he_dieu_hanh(Path::new(&p));
            }
        }
        self.chan_bang_rh(ui, cao_chan, so_dong, so_file);
    }

    /// Hàng tab đầu khối bảng: Tất cả, A0..A7 kèm số trang, gạch chân màu chức năng ở tab đang chọn; bên phải nhãn trạng
    /// thái (đang đếm / đã đếm xong / cấu hình đã đổi) nếu còn chỗ. Bấm lại tab đang chọn thì về Tất cả.
    fn hang_tab_loc_rh(&mut self, ui: &mut egui::Ui) {
        let cao = chu_de::khung(42.0);
        let bk = bang_kieu::bang(ui.ctx());
        let cn = rh::mau_cn(ui.ctx(), rh::M_DEM);
        let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), cao), Sense::hover());
        ui.painter().hline(rect.x_range(), rect.bottom() - 0.5, Stroke::new(1.0, bk.vien_nhat));
        let muc = std::iter::once((BoLoc::TatCa, "Tất cả", self.dong.len())).chain((0..8).map(|k| (BoLoc::Kho(k), KHO[k], self.thong_ke.theo_kho[k])));
        let mut bam = None;
        let mut x = rect.left() + 6.0;
        for (i, (loc, ten, so)) in muc.enumerate() {
            let bat = loc == BoLoc::TatCa || so > 0;
            let chon = self.bo_loc == loc;
            let mau_ten = if !bat { rh::CHU_MO } else if chon { rh::CHU } else { rh::CHU_VUA };
            let g_ten = ui.painter().layout_no_wrap(ten.into(), rh::chu(13.5), mau_ten);
            let g_so = ui.painter().layout_no_wrap(so_nguyen(so), rh::chu(12.0), if bat { rh::CHU_PHU } else { rh::CHU_MO });
            let rong = g_ten.size().x + 5.0 + g_so.size().x + 24.0;
            let r = Rect::from_min_size(egui::pos2(x, rect.top()), egui::vec2(rong, cao));
            let ph = ui.interact(r, ui.scope_id().with(("dem_tab_rh", i)), if bat { Sense::click() } else { Sense::hover() });
            ph.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, bat, chon, ten));
            let p = ui.painter();
            if chon {
                p.rect_filled(Rect::from_min_max(egui::pos2(r.left() + 8.0, r.bottom() - 3.0), egui::pos2(r.right() - 8.0, r.bottom())), egui::CornerRadius { nw: 3, ne: 3, sw: 0, se: 0 }, cn.m);
            }
            let y = r.center().y;
            let cao_ten = g_ten.size().y;
            let rong_ten = g_ten.size().x;
            let cao_so = g_so.size().y;
            p.galley(egui::pos2(r.left() + 12.0, y - cao_ten / 2.0), g_ten, mau_ten);
            p.galley(egui::pos2(r.left() + 12.0 + rong_ten + 5.0, y - cao_so / 2.0 + 1.0), g_so, rh::CHU_PHU);
            if bat && ph.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                bam = Some(loc);
            }
            x += rong + 8.0;
        }
        match bam {
            Some(BoLoc::TatCa) => self.bo_loc = BoLoc::TatCa,
            Some(loc) => self.bam_loc(loc),
            None => {}
        }
        self.nhan_trang_thai_rh(ui, rect, x);
    }

    /// Nhãn viên trạng thái căn phải hàng tab; chỉ vẽ khi không đè lên các tab (`x_tab` = mép phải tab cuối).
    fn nhan_trang_thai_rh(&self, ui: &egui::Ui, rect: Rect, x_tab: f32) {
        let cn = rh::mau_cn(ui.ctx(), rh::M_DEM);
        let phut_giay = |t: Duration| format!("{}:{:02}", t.as_secs() / 60, t.as_secs() % 60);
        let quy_tac_doi = self.quy_tac_da_dung.is_some_and(|cu| cu != self.quy_tac);
        let (chu, nen, mau) = if let Some(d) = &self.dang_dem {
            let dang_dung = d.dung.load(Ordering::Relaxed);
            (format!("{} · {}", if dang_dung { "Đang dừng" } else { "Đang đếm" }, phut_giay(d.bat_dau.elapsed())), cn.n, cn.m)
        } else if quy_tac_doi {
            ("Cấu hình quy A4 đã đổi · bấm Đếm để đếm lại".to_string(), Color32::from_rgb(0xff, 0xf4, 0xcc), Color32::from_rgb(0x73, 0x48, 0x0b))
        } else if let (Some(t), false) = (self.thoi_gian_dem, self.dong.is_empty()) {
            let ten = if self.da_dung_lan_cuoi { "Đã dừng" } else { "Đã đếm xong" };
            let (nen, mau) = if self.da_dung_lan_cuoi { (Color32::from_rgb(0xff, 0xf4, 0xcc), Color32::from_rgb(0x73, 0x48, 0x0b)) } else { (Color32::from_rgb(0xe9, 0xf7, 0xdf), Color32::from_rgb(0x3d, 0x73, 0x17)) };
            (format!("{ten} · {}", phut_giay(t)), nen, mau)
        } else {
            return;
        };
        let f = rh::chu(12.5);
        let rong = rh::rong_nut(ui.painter(), &chu, &f, None, 10.0);
        let x = rect.right() - 16.0 - rong;
        if x < x_tab + 12.0 {
            return;
        }
        let cao = chu_de::khung(24.0);
        rh::nhan_vien(ui.painter(), egui::pos2(x, rect.center().y - cao / 2.0), &chu, f, mau, nen, cao, 10.0);
    }

    /// Dòng chân khối bảng: trái "Hiển thị n dòng · m file PDF", giữa thanh tiến độ mảnh, phải "100% (d/t file)" hoặc
    /// trạng thái / lỗi. Chữ thường, không đậm.
    fn chan_bang_rh(&self, ui: &mut egui::Ui, cao: f32, so_dong: usize, so_file: usize) {
        let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), cao), Sense::hover());
        let p = ui.painter().clone();
        p.hline(r.x_range(), r.top() + 0.5, Stroke::new(1.0, rh::VIEN_NHAT));
        let f = rh::chu(12.5);
        let (mut trai, phai) = (r.left() + 16.0, r.right() - 16.0);
        if !self.dong.is_empty() {
            let g = p.layout_no_wrap(format!("Hiển thị {} dòng · {} file PDF", so_nguyen(so_dong), so_nguyen(so_file)), f.clone(), rh::CHU_PHU);
            p.galley(egui::pos2(trai, r.center().y - g.size().y / 2.0), g.clone(), rh::CHU_PHU);
            trai += g.size().x + 14.0;
        }
        // Phải: phần trăm / trạng thái; lỗi thì thay thanh tiến độ bằng dòng lỗi màu đỏ
        let (ty_le, chu, mau) = if self.trang_thai.starts_with("Lỗi") {
            (None, self.trang_thai.clone(), rh::DO)
        } else {
            match self.tien_do {
                Some((d, t)) if t > 0 => (Some(d as f32 / t as f32), format!("{}% ({d}/{t} file)", d * 100 / t), rh::CHU_PHU),
                Some(_) => (Some(1.0), "Không có file PDF nào".to_string(), rh::CHU_PHU),
                None => (None, self.trang_thai.clone(), rh::CHU_PHU),
            }
        };
        let mut het = phai;
        if !chu.is_empty() {
            let g = rh::cat(&p, &chu, f, mau, (phai - trai).max(0.0), false);
            het = phai - g.size().x;
            p.galley(egui::pos2(het, r.center().y - g.size().y / 2.0), g, mau);
        }
        if let Some(ty_le) = ty_le {
            let thanh = Rect::from_min_max(egui::pos2(trai, r.center().y - 3.0), egui::pos2(het - 14.0, r.center().y + 3.0));
            if thanh.width() >= 40.0 {
                p.rect_filled(thanh, 3.0, rh::VIEN_NHAT);
                let mau_cn = rh::mau_cn(ui.ctx(), rh::M_DEM).m;
                p.rect_filled(Rect::from_min_size(thanh.min, egui::vec2((thanh.width() * ty_le.clamp(0.0, 1.0)).max(if ty_le > 0.0 { 6.0 } else { 0.0 }), thanh.height())), 3.0, mau_cn);
            }
        }
    }
}
