//! Khung màn làm việc Tách ở mẫu Red Hat Console: nền xám, các khối là tấm trắng bo góc cách nhau (hàng thư mục, cột
//! trái với hàng tab, vùng duyệt, thanh dưới), nút viên thuốc, phông Red Hat. Bố cục và việc xử lý giống bản Cổ điển
//! (`ve_lam_viec`); chỉ phần vẽ khung khác. Nội dung cột trái và vùng duyệt dùng lại hàm sẵn có.

use std::path::Path;

use eframe::egui::{self, Align, Color32, Margin, Rect, RichText, Sense, Stroke, StrokeKind};

use super::{ManTach, Tab, Viec};
use crate::chung::cau_hinh::CauHinh;
use crate::chung::phan_tich::phan_tich_trang::CauHinhPhanTich;
use crate::giao_dien::bang_kieu;
use crate::giao_dien::chon_thu_muc::chon_thu_muc_nen;
use crate::giao_dien::chu_de;
use crate::giao_dien::cot_trai;
use crate::giao_dien::dinh_dang::{so_nguyen, so_thuc};
use crate::giao_dien::hop_thuc_hien::nut_do;
use crate::giao_dien::icon_svg;
use crate::giao_dien::rh::{self, KieuNut};

/// Chiều cao hàng tiêu đề (tab Hồ sơ | Văn bản ở cột trái, thanh công cụ / điều hướng ở vùng duyệt): hai bên bằng nhau.
pub(super) const CAO_TIEU_DE: f32 = 36.0;

/// Nút mở popup Đầu ra khi tách (bên phải nút Phân tích).
const NHAN_KET_QUA: &str = "Vị trí lưu";
/// Rộng ô Kiểu lưu ở hàng thư mục.
const RONG_KIEU_LUU: f32 = 170.0;

/// Che bốn góc ngoài của một khối bằng màu nền: nội dung vẽ tràn góc vuông (chân cột trái, lưới trang, thanh trạng thái)
/// bị cắt theo cung bo `bo` của khối.
fn che_goc(p: &egui::Painter, r: Rect, bo: f32, mau: Color32) {
    const DOAN: usize = 12;
    let mut mesh = egui::Mesh::default();
    // (góc vuông, tâm cung, góc bắt đầu của cung)
    let cac_goc = [
        (r.left_top(), egui::pos2(r.left() + bo, r.top() + bo), std::f32::consts::PI),
        (r.right_top(), egui::pos2(r.right() - bo, r.top() + bo), std::f32::consts::PI * 1.5),
        (r.right_bottom(), egui::pos2(r.right() - bo, r.bottom() - bo), 0.0),
        (r.left_bottom(), egui::pos2(r.left() + bo, r.bottom() - bo), std::f32::consts::FRAC_PI_2),
    ];
    for (goc, tam, bd) in cac_goc {
        let dau = mesh.vertices.len() as u32;
        mesh.colored_vertex(goc, mau);
        for i in 0..=DOAN {
            let a = bd + std::f32::consts::FRAC_PI_2 * i as f32 / DOAN as f32;
            mesh.colored_vertex(tam + bo * egui::vec2(a.cos(), a.sin()), mau);
        }
        for i in 0..DOAN as u32 {
            mesh.add_triangle(dau, dau + 1 + i, dau + 2 + i);
        }
    }
    p.add(egui::Shape::mesh(mesh));
}

/// Panel cột trái: mở rộng = kéo đổi bề rộng 160–520 px; thu gọn = cố định. `khe` = khoảng cách tới vùng duyệt, nằm trong
/// panel nên mép kéo rơi đúng vào khe giữa hai khối.
fn cot_trai_panel_rh(id: &'static str, gon: bool, rong: f32, khe: f32) -> egui::Panel {
    let khung = egui::Frame::new().inner_margin(Margin { right: khe as i8, ..Margin::ZERO });
    if gon {
        egui::Panel::left(egui::Id::unique(id).with("gon")).resizable(false).show_separator_line(false).exact_size(cot_trai::RONG_GON + khe).frame(khung)
    } else {
        egui::Panel::left(id).resizable(true).show_separator_line(false).default_size(rong + khe).size_range(160.0 + khe..=520.0 + khe).frame(khung)
    }
}

/// Nhãn viên trạng thái (nền nhạt, chữ đậm hơn) đặt tại chỗ tự cấp trong bố cục.
fn nhan_trang_thai(ui: &mut egui::Ui, chu: &str) {
    let (nen, mau) = if chu.starts_with("Đã dừng") {
        (Color32::from_rgb(0xff, 0xf4, 0xcc), Color32::from_rgb(0x73, 0x48, 0x0b))
    } else if chu.starts_with("Phân tích xong") || chu.starts_with("Đã tách xong") {
        (Color32::from_rgb(0xe9, 0xf7, 0xdf), Color32::from_rgb(0x3d, 0x73, 0x17))
    } else if chu.starts_with("Không") {
        (Color32::from_rgb(0xfc, 0xe3, 0xe3), Color32::from_rgb(0xa3, 0x00, 0x00))
    } else {
        (rh::NEN, rh::CHU_VUA)
    };
    let f = rh::chu(12.5);
    let rong = rh::rong_nut(ui.painter(), chu, &f, None, 10.0);
    let cao = chu_de::khung(24.0);
    let (r, _) = ui.allocate_exact_size(egui::vec2(rong, cao), Sense::hover());
    rh::nhan_vien(ui.painter(), r.min, chu, f, mau, nen, cao, 10.0);
}

impl ManTach {
    /// Khung làm việc Red Hat: hàng thư mục | cột trái (hàng tab + danh sách) và vùng duyệt | thanh dưới.
    pub(super) fn ve_lam_viec_rh(&mut self, ui: &mut egui::Ui, cfg: &mut CauHinh, ch: &CauHinhPhanTich, ctx: &egui::Context, viec: &mut Vec<Viec>) {
        let bk = bang_kieu::bang(ctx);
        let khe = bk.khe;
        // Khoảng cách giữa các khối do `khe` quyết định; trong mỗi khối giữ khoảng cách mặc định của giao diện
        let sp = ui.spacing().item_spacing;
        ui.spacing_mut().item_spacing.y = 0.0;
        if !cfg.an_dong_thu_muc {
            bang_kieu::tam(ui, bk, Margin::symmetric(16, 10), false, |ui| {
                ui.spacing_mut().item_spacing = sp;
                self.hang_thu_muc_rh(ui, ch, cfg);
            });
            ui.add_space(khe);
        }
        egui::Panel::bottom("tach_day").show_separator_line(false).frame(egui::Frame::new().inner_margin(Margin { top: khe as i8, ..Margin::ZERO })).show(ui, |ui| {
            bang_kieu::tam(ui, bk, Margin::symmetric(20, 0), false, |ui| {
                ui.spacing_mut().item_spacing = sp;
                self.dong_thong_tin_tach_rh(ui, cfg);
            });
        });
        egui::CentralPanel::default().frame(egui::Frame::new()).show(ui, |ui| {
            let du = !self.thu_muc.trim().is_empty();
            if self.du_truoc != Some(du) {
                self.trai_gon = !du;
                self.du_truoc = Some(du);
            }
            let rong_cu = cfg.rong_cot_trai;
            let gon = self.trai_gon;
            let trai = cot_trai_panel_rh("tach_ho_so_rh", gon, rong_cu, khe).show(ui, |ui| {
                bang_kieu::tam(ui, bk, Margin::ZERO, true, |ui| {
                    ui.spacing_mut().item_spacing = sp;
                    self.hang_tab_rh(ui, gon);
                    match self.tab {
                        Tab::HoSo => self.bang_ho_so(ui),
                        Tab::VanBan => self.bang_van_ban(ui, cfg, viec),
                    }
                });
            });
            let rong = (trai.response.rect.width() - khe).round();
            if !gon && !self.trai_gon && (rong - rong_cu).abs() >= 1.0 && !ctx.input(|i| i.pointer.any_down()) {
                cfg.rong_cot_trai = rong;
                self.cfg_doi = true;
            }
            let phai = egui::CentralPanel::default().frame(egui::Frame::new()).show(ui, |ui| {
                bang_kieu::tam(ui, bk, Margin::ZERO, true, |ui| {
                    ui.spacing_mut().item_spacing = sp;
                    match self.tab {
                        Tab::HoSo => self.noi_dung_ho_so(ui, cfg, viec),
                        Tab::VanBan => self.noi_dung_van_ban(ui, cfg, viec),
                    }
                });
            });
            // Chân cột trái, lưới và thanh trạng thái tô góc vuông: che bằng màu nền để khối giữ bo góc đúng kiểu
            let bo = chu_de::bo_tam();
            let khoi_trai = Rect::from_min_max(trai.response.rect.min, egui::pos2(trai.response.rect.right() - khe, trai.response.rect.bottom()));
            che_goc(ui.painter(), khoi_trai, bo, bk.nen);
            che_goc(ui.painter(), phai.response.rect, bo, bk.nen);
        });
    }

    /// Hàng "Thư mục": ô đường dẫn (có nút ✕ xoá, giãn hết phần còn lại của hàng), Chọn, Phân tích / Phân tích lại /
    /// Dừng, Kiểu lưu, Vị trí lưu.
    fn hang_thu_muc_rh(&mut self, ui: &mut egui::Ui, ch: &CauHinhPhanTich, cfg: &mut CauHinh) {
        let dang_chay = self.chay.is_some();
        let khoa = dang_chay || self.tach.is_some();
        let da_pt = self.da_phan_tich();
        let nhan_pt = if dang_chay { "Dừng" } else if da_pt && self.pt_do_dang { "Phân tích tiếp" } else if da_pt { "Phân tích lại" } else { "Phân tích" };
        ui.horizontal(|ui| {
            ui.set_min_height(chu_de::khung(34.0));
            ui.spacing_mut().item_spacing.x = 10.0;
            let nhan = ui.label(RichText::new("Thư mục:").font(rh::chu(13.5)).color(rh::CHU));
            let f = rh::dam(13.0);
            let rong_nut = |chu: &str, p: &egui::Painter| rh::rong_nut(p, chu, &f, Some(15.0), 14.0);
            // Đã có thư mục: Chọn → Cập nhật (quét lại cây); muốn chọn thư mục khác thì bấm ✕ trong ô
            let cap_nhat = !self.thu_muc.trim().is_empty();
            let nhan_chon = if cap_nhat { "Cập nhật" } else { "Chọn" };
            let rong_nhan_kl = ui.painter().layout_no_wrap("Kiểu lưu".into(), rh::chu(13.5), rh::CHU).size().x;
            let rong_o = (ui.available_width() - rong_nut(nhan_chon, ui.painter()) - rong_nut(nhan_pt, ui.painter()) - rong_nut(NHAN_KET_QUA, ui.painter()) - rong_nhan_kl - RONG_KIEU_LUU - 6.0 * 10.0 - 8.0).max(120.0);
            let (r, _) = ui.allocate_exact_size(egui::vec2(rong_o, chu_de::khung(34.0)), Sense::hover());
            let p = ui.painter();
            p.rect(r, 6.0, Color32::WHITE, Stroke::new(1.0, Color32::from_rgb(0xc7, 0xc7, 0xc7)), StrokeKind::Inside);
            p.hline(r.x_range().shrink(5.0), r.bottom() - 0.5, Stroke::new(1.0, rh::CHU_MO));
            let co_x = !khoa && !self.thu_muc.is_empty();
            let vung_go = Rect::from_min_max(r.min + egui::vec2(10.0, 0.0), egui::pos2(r.right() - if co_x { 34.0 } else { 10.0 }, r.bottom()));
            let o = egui::TextEdit::singleline(&mut self.thu_muc).frame(egui::Frame::NONE).font(rh::chu(13.5)).align(egui::Align2::LEFT_CENTER);
            let phan_hoi = ui.add_enabled_ui(!khoa, |ui| ui.put(vung_go, o)).inner.labelled_by(nhan.id);
            // Gõ xong (rời ô / Enter) mới quét, tránh quét cả ổ khi đang gõ dở "G:\"
            self.dang_go_tm = phan_hoi.has_focus();
            if co_x {
                let o_x = Rect::from_center_size(egui::pos2(r.right() - 18.0, r.center().y), egui::vec2(18.0, 18.0));
                let ph_x = ui.interact(o_x, ui.scope_id().with("tm_xoa"), Sense::click());
                ph_x.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Xoá thư mục"));
                ui.painter().circle_filled(o_x.center(), 9.0, if ph_x.hovered() { rh::DO } else { rh::CHU_MO });
                icon_svg::ve_net(ui, Rect::from_center_size(o_x.center(), egui::vec2(10.0, 10.0)), "rh_x", Some(Color32::WHITE), 2.4);
                if ph_x.on_hover_text("Xoá thư mục").on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    self.dat_lai();
                    ui.ctx().request_repaint();
                    return;
                }
            }
            if cap_nhat {
                let ph = rh::nut_xep(ui, nhan_chon, Some("lam_moi"), KieuNut::Vien, !khoa && self.chon_tm.is_none(), 32.0);
                let goi_y = if da_pt { "Quét lại thư mục: phân tích thêm file mới, bỏ file đã xoá, giữ kết quả đã làm" } else { "Quét lại danh sách PDF trong thư mục" };
                if ph.on_hover_text(format!("{goi_y}. Muốn chọn thư mục khác thì bấm × trong ô đường dẫn")).clicked() {
                    self.bam_cap_nhat(ch);
                }
            } else if rh::nut_xep(ui, nhan_chon, Some("rh_thu_muc"), KieuNut::Vien, !khoa && self.chon_tm.is_none(), 32.0).clicked() {
                self.chon_tm = Some(chon_thu_muc_nen(&self.thu_muc, ui.ctx()));
            }
            let bam = if dang_chay {
                nut_do(ui, nhan_pt, Some("dung"), self.tach.is_none(), 32.0).clicked()
            } else {
                let bat = !self.thu_muc.trim().is_empty() && self.tach.is_none();
                let (icon, kieu) = if da_pt { ("lam_moi", KieuNut::VienXanh) } else { ("chay_net", KieuNut::Chinh) };
                let ph = rh::nut_xep(ui, nhan_pt, Some(icon), kieu, bat, 32.0);
                (if bat { ph } else { ph.on_hover_text("Chọn thư mục hồ sơ PDF trước") }).clicked()
            };
            if bam {
                self.bam_phan_tich(ch);
            }
            ui.add_space(8.0);
            ui.label(RichText::new("Kiểu lưu").font(rh::chu(13.5)).color(rh::CHU));
            let (o, _) = ui.allocate_exact_size(egui::vec2(RONG_KIEU_LUU, chu_de::khung(32.0)), Sense::hover());
            if super::hop_dau_ra::o_kieu_luu(ui, o, &mut cfg.ghi_ra, &mut cfg.giu_ten_1vb, !khoa) {
                cfg.da_chon_dau_ra = true;
                self.cfg_doi = true;
            }
            let bat = !self.thu_muc.trim().is_empty() && !khoa;
            let ph = rh::nut_xep(ui, NHAN_KET_QUA, Some("file_xuong"), KieuNut::VienXanh, bat, 32.0);
            if (if bat { ph.on_hover_text("Thư mục đích, mẫu tên file; xem trước kết quả tách") } else { ph }).clicked() {
                self.mo_dau_ra = true;
            }
        });
    }

    /// Hàng tab đầu cột trái: Hồ sơ (n) | Văn bản (n), gạch chân tím màu chức năng ở tab đang chọn.
    fn hang_tab_rh(&mut self, ui: &mut egui::Ui, gon: bool) {
        let cao = chu_de::khung(CAO_TIEU_DE);
        let bk = bang_kieu::bang(ui.ctx());
        let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), cao), Sense::hover());
        ui.painter().hline(rect.x_range(), rect.bottom() - 0.5, Stroke::new(1.0, bk.vien_nhat));
        // Cột thu gọn: không đủ chỗ cho hai tab, chỉ còn nút mở rộng
        if gon {
            if cot_trai::nut_thu_gon(ui, Rect::from_center_size(rect.center(), egui::vec2(24.0, cao)), &mut self.trai_gon) {
                self.hs_dang_cuon = None;
                self.cuon_ds_vb = true;
            }
            return;
        }
        let so_hs = self.bang.as_ref().map_or(self.xem_truoc.ten.len(), |b| b.ho_so.len());
        let so_vb = self.tong_van_ban();
        let da_pt = self.da_phan_tich();
        let mut x = rect.left() + 6.0;
        for (tab, ten, so, bat) in [(Tab::HoSo, "Hồ sơ", so_hs, true), (Tab::VanBan, "Văn bản", so_vb, da_pt)] {
            let chon = self.tab == tab;
            let mau_ten = if !bat { rh::CHU_MO } else if chon { rh::CHU } else { rh::CHU_VUA };
            let g_ten = ui.painter().layout_no_wrap(ten.into(), rh::chu(13.5), mau_ten);
            let g_so = ui.painter().layout_no_wrap(so_nguyen(so), rh::chu(12.0), if bat { rh::CHU_PHU } else { rh::CHU_MO });
            let rong = g_ten.size().x + 5.0 + g_so.size().x + 24.0;
            let r = Rect::from_min_size(egui::pos2(x, rect.top()), egui::vec2(rong, cao));
            let ph = ui.interact(r, ui.scope_id().with(("tab_rh", tab == Tab::HoSo)), if bat { Sense::click() } else { Sense::hover() });
            ph.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, bat, chon, ten));
            let p = ui.painter();
            if chon {
                p.rect_filled(Rect::from_min_max(egui::pos2(r.left() + 8.0, r.bottom() - 3.0), egui::pos2(r.right() - 8.0, r.bottom())), egui::CornerRadius { nw: 3, ne: 3, sw: 0, se: 0 }, rh::M_TACH.m);
            }
            let y = r.center().y;
            p.galley(egui::pos2(r.left() + 12.0, y - g_ten.size().y / 2.0), g_ten.clone(), mau_ten);
            p.galley(egui::pos2(r.left() + 12.0 + g_ten.size().x + 5.0, y - g_so.size().y / 2.0 + 1.0), g_so, rh::CHU_PHU);
            if ph.clicked() {
                self.tab = tab;
            }
            if !bat {
                ph.on_hover_text("Phân tích thư mục trước");
            }
            x += rong;
        }
        // Ngay bên phải tab Văn bản (không tràn khỏi cột hẹp)
        // Hàng tab nằm trong cột trái: nút căn thẳng mép phải cột (không tràn khi cột hẹp)
        let x_nut = if self.trai_gon { x + 6.0 } else { (rect.right() - 30.0).max(x + 6.0) }.min(rect.right() - 28.0);
        if cot_trai::nut_thu_gon(ui, Rect::from_min_size(egui::pos2(x_nut, rect.top()), egui::vec2(24.0, cao)), &mut self.trai_gon) {
            self.hs_dang_cuon = None;
            self.cuon_ds_vb = true;
        }
    }

    /// Thanh dưới: nút ẩn / hiện hàng thư mục, số hồ sơ · văn bản · trang, nhãn trạng thái, nút Tách (đang tách: Dừng).
    /// Chữ thường không đậm; số liệu chỉ khác màu.
    fn dong_thong_tin_tach_rh(&mut self, ui: &mut egui::Ui, cfg: &mut CauHinh) {
        let tong = self.tong_thong_tin(&cfg.quy_tac());
        let so_hs = self.bang.as_ref().map_or(0, |b| b.ho_so.len());
        let (nghi_trang, nghi_xoay, nghi_cat) = self.bang.as_ref().map_or((0, 0, 0), |b| b.con_nghi());
        let ra = cfg.thu_muc_dich_tach(Path::new(self.thu_muc.trim()));
        let khoa_dau_ra = if self.da_phan_tich() { self.ly_do_khoa_dau_ra(cfg) } else { None };
        let (chu_tt, _) = self.chu_trang_thai();
        let pdfa = self.chu_pdfa(ui.ctx(), cfg);
        ui.horizontal(|ui| {
            ui.set_min_height(chu_de::khung(44.0));
            ui.spacing_mut().item_spacing.x = 18.0;
            let (o, _) = ui.allocate_exact_size(egui::vec2(32.0, 32.0), Sense::hover());
            let an = cfg.an_dong_thu_muc;
            if rh::nut_icon(ui, o, ui.scope_id().with("an_dong_tm"), "hang_tren", if an { "Hiện thanh Đầu vào (Thư mục · Chọn · Phân tích · Vị trí lưu)" } else { "Ẩn thanh Đầu vào — mở rộng vùng duyệt" }).clicked() {
                cfg.an_dong_thu_muc = !an;
                self.cfg_doi = true;
            }
            if let Some(t) = tong {
                let dinh_dang = |mau: Color32| egui::TextFormat { font_id: rh::chu(13.5), color: mau, ..Default::default() };
                let mut job = egui::text::LayoutJob::default();
                let muc = [("Số hồ sơ", so_nguyen(so_hs)), ("Số văn bản", so_nguyen(t.so_van_ban)), ("Tổng số trang", so_nguyen(t.so_trang)), ("Quy A4", so_thuc(t.quy_a4)), ("PDF/A", pdfa.clone())];
                for (i, (ten, gia_tri)) in muc.into_iter().enumerate() {
                    job.append(&format!("{}{ten}: ", if i == 0 { "" } else { "     " }), 0.0, dinh_dang(rh::CHU_VUA));
                    job.append(&gia_tri, 0.0, dinh_dang(rh::CHU));
                }
                ui.label(job);
            }
            ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                if self.tach.is_some() {
                    if nut_do(ui, "Dừng", Some("dung"), true, 32.0).on_hover_text("Dừng tách (hồ sơ đang làm vẫn xong)").clicked() {
                        self.dung_tach();
                    }
                    nhan_trang_thai(ui, &chu_tt);
                    return;
                }
                let mut goi_y = match &ra {
                    Ok(_) if cfg.ghi_ra.canh_goc() => format!("Ghi ra: cạnh file gốc ({})", cfg.ghi_ra.mo_ta().to_lowercase()),
                    Ok(p) => format!("Ghi ra: {} ({})", p.display(), cfg.ghi_ra.mo_ta().to_lowercase()),
                    Err(e) => e.clone(),
                };
                if nghi_trang + nghi_xoay + nghi_cat > 0 {
                    goi_y += &format!(" · Phải duyệt hết Nghi trắng ({nghi_trang}), Nghi xoay ({nghi_xoay}) và Nghi cắt ({nghi_cat}) trước khi tách");
                }
                let khoa = super::nut_tach::ly_do_khoa_tach(self.da_phan_tich(), self.chay.is_some(), &ra).or_else(|| self.ly_do_chip_loi()).or(khoa_dau_ra);
                let bat = khoa.is_none();
                let f = rh::dam(14.5);
                let rong = rh::rong_nut(ui.painter(), "Tách", &f, Some(16.0), 26.0);
                let (r, _) = ui.allocate_exact_size(egui::vec2(rong, chu_de::khung(32.0)), Sense::hover());
                let ph = rh::nut(ui, r, ui.scope_id().with("nut_tach_rh"), "Tách", Some(("chay_net", 16.0)), f, KieuNut::Chinh, bat);
                if ph.on_hover_text(khoa.as_deref().unwrap_or(&goi_y)).clicked() {
                    self.bam_nut_tach_rh(cfg);
                }
                if !chu_tt.is_empty() {
                    nhan_trang_thai(ui, &chu_tt);
                }
                // Lý do khoá hiện thẳng cạnh nút — người dùng không phải rê chuột mới biết vì sao không tách được
                if let Some(ly_do) = &khoa {
                    ui.add(egui::Label::new(RichText::new(ly_do).font(rh::chu(12.5)).color(rh::DO)).truncate()).on_hover_text(ly_do);
                }
            });
        });
    }
}
