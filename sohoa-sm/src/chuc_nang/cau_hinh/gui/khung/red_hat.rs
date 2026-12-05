//! Khung trang Cấu hình kiểu Red Hat: nền xám, các tấm trắng bo 16 cách nhau 8. Cột trái (264 px, thu gọn 68 px) liệt kê
//! chức năng với icon chấm màu + nước dâng như Trang chủ; tấm đầu có tên, mô tả và cụm Khôi phục mặc định · trạng thái ·
//! Huỷ thay đổi · Lưu · nút cửa sổ (hẹp thì cụm này xuống hàng riêng); thân cuộn, trải hết bề ngang.

use eframe::egui::{self, Color32, Rect, Sense};

use super::super::hop_cau_hinh::{HopCauHinh, TabCauHinh};
use super::super::CHU;
use super::{chu_trang_thai, KetQuaTrang, CUA_SO};
use crate::giao_dien::chu_de::khung as khung_chu;
use crate::giao_dien::rh;

const RONG_COT_TRAI: f32 = 264.0;
const RONG_COT_TRAI_THU: f32 = 68.0;
/// Chấm "còn thay đổi chưa lưu" ở mục cột trái.
const VANG: Color32 = Color32::from_rgb(0xF0, 0xAB, 0x00);
/// Chiều cao một hàng của tấm đầu và hàng nút khi phải xuống hàng.
const CAO_DAU: f32 = 70.0;
const CAO_HANG_NUT: f32 = 40.0;

/// (icon bộ nét tròn, màu riêng) của một mục Cấu hình — cùng màu với ô chức năng ở Trang chủ.
pub(super) fn kieu_rh(t: TabCauHinh) -> (&'static str, rh::Mau) {
    match t {
        TabCauHinh::Dem => ("rh_dem", rh::M_DEM),
        TabCauHinh::Tach => ("rh_tach", rh::M_TACH),
        TabCauHinh::MucLuc => ("rh_muc_luc", rh::M_MUC_LUC),
        TabCauHinh::BocTach => ("rh_boc", rh::M_BOC),
        TabCauHinh::XoaGhim => ("rh_ghim", rh::M_GHIM),
        TabCauHinh::KySo => ("rh_ky", rh::M_KY),
        TabCauHinh::ScanCanon => ("rh_scan", rh::M_SCAN),
        TabCauHinh::GiaoDien => ("rh_cau_hinh", rh::M_DANG_PHAT_TRIEN),
        TabCauHinh::DuLieu | TabCauHinh::KhoDamMay => ("rh_du_lieu", rh::M_DANG_PHAT_TRIEN),
    }
}

impl HopCauHinh {
    /// Toàn cửa sổ: nền xám, cột trái + nội dung chiếm vùng `ui`.
    pub(super) fn trang_red_hat(&mut self, ui: &mut egui::Ui, kq: &mut KetQuaTrang) {
        egui::CentralPanel::default().frame(egui::Frame::new().fill(rh::NEN)).show(ui, |ui| {
            let v = ui.max_rect();
            let vung = Rect::from_min_max(v.min + egui::vec2(rh::KHE_TAM, rh::KHE_TAM), egui::pos2(v.right() - rh::KHE_TAM, v.bottom()));
            self.khung(ui, vung, kq);
            ui.allocate_rect(v, Sense::hover());
        });
    }

    /// Cửa sổ thu nhỏ nổi trên màn chức năng.
    pub(super) fn cua_so_red_hat(&mut self, ctx: &egui::Context, kq: &mut KetQuaTrang) -> egui::ModalResponse<()> {
        let man = ctx.content_rect();
        let co = egui::vec2(CUA_SO.x.min(man.width() - 40.0), CUA_SO.y.min(man.height() - 40.0));
        egui::Modal::new(egui::Id::unique("ch_cua_so"))
            .frame(egui::Frame::new().fill(rh::NEN).corner_radius(20).shadow(egui::Shadow { offset: [0, 20], blur: 60, spread: 0, color: Color32::from_black_alpha(102) }))
            .backdrop_color(Color32::from_rgba_unmultiplied(21, 21, 21, 115))
            .show(ctx, |ui| {
                ui.set_min_size(co);
                ui.set_max_size(co);
                let v = Rect::from_min_size(ui.max_rect().min, co);
                self.khung(ui, v.shrink(rh::KHE_TAM), kq);
                ui.allocate_rect(v, Sense::hover());
            })
    }

    /// Cột trái + tấm đầu + thân trong `vung`.
    fn khung(&mut self, ui: &mut egui::Ui, vung: Rect, kq: &mut KetQuaTrang) {
        let rong_trai = if self.thu_ds { RONG_COT_TRAI_THU } else { RONG_COT_TRAI };
        let o_trai = Rect::from_min_size(vung.min, egui::vec2(rong_trai, vung.height() - if self.cua_so_nho { 0.0 } else { rh::KHE_TAM }));
        rh::tam(ui.painter(), o_trai);
        let trong = Rect::from_min_max(o_trai.min + egui::vec2(12.0, 14.0), o_trai.max - egui::vec2(12.0, 14.0));
        let mut con = ui.new_child(egui::UiBuilder::new().max_rect(trong).layout(egui::Layout::top_down(egui::Align::Min)));
        con.set_clip_rect(o_trai.intersect(ui.clip_rect()));
        self.cot_trai(&mut con, trong, kq);
        let chinh = Rect::from_min_max(egui::pos2(o_trai.right() + rh::KHE_TAM, vung.top()), vung.max);
        let cao_dau = self.tieu_de(ui, chinh, kq);
        let o_than = Rect::from_min_max(egui::pos2(chinh.left(), chinh.top() + cao_dau + rh::KHE_TAM), chinh.max);
        let mut than = ui.new_child(egui::UiBuilder::new().max_rect(o_than).layout(egui::Layout::top_down(egui::Align::Min)));
        than.set_clip_rect(o_than.intersect(ui.clip_rect()));
        for kieu in [egui::TextStyle::Body, egui::TextStyle::Button] {
            than.style_mut().text_styles.insert(kieu, rh::chu(13.5));
        }
        egui::ScrollArea::vertical().id_salt(("ch_than", self.tab as u8)).auto_shrink([false, false]).show(&mut than, |ui| {
            ui.set_width(o_than.width());
            ui.spacing_mut().item_spacing.y = 0.0;
            self.ve_than(ui);
        });
    }

    /// Cột trái: Quay lại + nút thu gọn, danh sách chức năng (cuộn khi cửa sổ thấp), ô ghi chú ở chân.
    fn cot_trai(&mut self, ui: &mut egui::Ui, vung: Rect, kq: &mut KetQuaTrang) {
        let thu = self.thu_ds;
        ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
        let w = vung.width();
        let ten_lai = if self.tu.is_empty() { "Quay lại".to_string() } else { format!("Quay lại {}", self.tu) };
        let (tip_thu, id) = (if thu { "Mở rộng cột (Ctrl+B)" } else { "Thu gọn cột (Ctrl+B)" }, ui.scope_id());
        let (lai, doi_thu) = if thu {
            let (o, _) = ui.allocate_exact_size(egui::vec2(w, 70.0), Sense::hover());
            let ph = rh::nut_icon(ui, Rect::from_center_size(egui::pos2(o.center().x, o.top() + 16.0), egui::vec2(32.0, 32.0)), id.with("ch_quay_lai"), "rh_trai", &format!("{ten_lai} (Esc)"));
            ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Quay lại"));
            let lai = ph.clicked();
            (lai, rh::nut_icon(ui, Rect::from_center_size(egui::pos2(o.center().x, o.top() + 52.0), egui::vec2(32.0, 32.0)), id.with("ch_thu"), "rh_cot", tip_thu).clicked())
        } else {
            let (o, _) = ui.allocate_exact_size(egui::vec2(w, khung_chu(38.0)), Sense::hover());
            let f = rh::dam(13.0);
            let rong = rh::rong_nut(ui.painter(), &ten_lai, &f, Some(14.0), 12.0).min(w - 40.0);
            let r = Rect::from_min_size(egui::pos2(o.left(), o.top() + 2.0), egui::vec2(rong, khung_chu(28.0)));
            let ph = rh::nut(ui, r, id.with("ch_quay_lai"), &ten_lai, Some(("rh_trai", 14.0)), f, rh::KieuNut::Vien, true);
            // Tên trợ năng cố định "Quay lại" (như mẫu Cổ điển); chữ trên nút kèm tên màn để người nhìn biết quay về đâu
            ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Quay lại"));
            let lai = ph.on_hover_text(format!("{ten_lai} (Esc)")).clicked();
            (lai, rh::nut_icon(ui, Rect::from_center_size(egui::pos2(o.right() - 16.0, o.top() + 16.0), egui::vec2(32.0, 32.0)), id.with("ch_thu"), "rh_cot", tip_thu).clicked())
        };
        if lai {
            self.yeu_cau_roi(kq);
        }
        if doi_thu {
            self.doi_thu_ds();
        }
        // Ô ghi chú ở chân (ẩn khi thu gọn hoặc cột quá thấp)
        let ghi = "Lưu ở file .sohoa-sm.cfg trong thư mục dữ liệu. Tuỳ chọn theo thư mục của Xóa ghim lưu cùng vùng của thư mục đang mở.";
        let g = ui.painter().layout(ghi.to_string(), rh::chu(12.5), rh::CHU_VUA, w - 24.0);
        let cao_ghi = g.size().y + 24.0;
        let co_ghi = !thu && vung.bottom() - ui.cursor().top() > cao_ghi + 240.0;
        let cao_ds = vung.bottom() - ui.cursor().top() - if co_ghi { cao_ghi + 10.0 } else { 0.0 };
        egui::ScrollArea::vertical().id_salt("ch_ds").max_height(cao_ds).auto_shrink([false, false]).show(ui, |ui| {
            ui.set_width(w);
            self.nhom(ui, "CHỨC NĂNG");
            for t in TabCauHinh::CHUC_NANG {
                self.muc(ui, t);
            }
            self.nhom(ui, "ỨNG DỤNG");
            self.muc(ui, TabCauHinh::GiaoDien);
            self.muc(ui, TabCauHinh::KhoDamMay);
            self.muc(ui, TabCauHinh::DuLieu);
        });
        if co_ghi {
            let o = Rect::from_min_max(egui::pos2(vung.left(), vung.bottom() - cao_ghi), vung.max);
            ui.painter().rect_filled(o, 12.0, rh::XAM);
            ui.painter().galley(o.min + egui::vec2(12.0, 12.0), g, rh::CHU_VUA);
        }
    }

    /// Tên nhóm ở cột trái (thu gọn: một vạch ngăn).
    fn nhom(&self, ui: &mut egui::Ui, ten: &str) {
        let w = ui.available_width();
        if self.thu_ds {
            let (o, _) = ui.allocate_exact_size(egui::vec2(w, 21.0), Sense::hover());
            ui.painter().hline(o.x_range().shrink(8.0), o.center().y, egui::Stroke::new(1.0, rh::VIEN_NHAT));
        } else {
            let (o, _) = ui.allocate_exact_size(egui::vec2(w, 36.0), Sense::hover());
            ui.painter().text(egui::pos2(o.left() + 12.0, o.bottom() - 14.0), egui::Align2::LEFT_CENTER, ten, rh::dam(11.5), rh::CHU_PHU);
        }
    }

    /// 1 mục cột trái: cao 40, bo 10; icon nét đen trên chấm màu của chức năng, rê chuột / đang chọn thì nước dâng;
    /// đang chọn = nền màu nhạt của chức năng, chữ đậm; chấm vàng khi còn thay đổi chưa lưu.
    fn muc(&mut self, ui: &mut egui::Ui, t: TabCauHinh) {
        let thu = self.thu_ds;
        let w = ui.available_width();
        let (hang, _) = ui.allocate_exact_size(egui::vec2(w, khung_chu(42.0)), Sense::hover());
        let o = Rect::from_min_size(hang.min, egui::vec2(w, khung_chu(40.0)));
        let ph = ui.interact(o, ui.scope_id().with(("ch_muc", t as u8)), Sense::click());
        let chon = self.tab == t;
        let (khoa, mau) = kieu_rh(t);
        let mau = rh::mau_cn(ui.ctx(), mau);
        if chon {
            ui.painter().rect_filled(o, 10.0, mau.n);
        } else if ph.hovered() {
            ui.painter().rect_filled(o, 10.0, rh::XAM);
        }
        let x_bt = if thu { o.center().x } else { o.left() + 24.0 };
        let o_icon = Rect::from_center_size(egui::pos2(x_bt, o.center().y), egui::vec2(28.0, 28.0));
        let mau_icon = if chon { rh::Mau { m: mau.m, n: Color32::WHITE } } else { mau };
        crate::app::trang_chu::ve_icon_nuoc(ui, o_icon, ui.scope_id().with(("ch_nuoc", t as u8)), khoa, mau_icon, 18.0, chon || ph.hovered(), chon, false);
        let p = ui.painter();
        let doi = !matches!(t, TabCauHinh::DuLieu | TabCauHinh::GiaoDien) && self.doi(t);
        if !thu {
            let f = if chon { rh::dam(14.0) } else { rh::chu(14.0) };
            let g = rh::cat(p, t.ten(), f, CHU, o.width() - 50.0 - if doi { 26.0 } else { 10.0 }, false);
            p.galley(egui::pos2(o.left() + 50.0, o.center().y - g.size().y / 2.0), g, CHU);
        }
        if doi {
            let c = if thu { egui::pos2(o.right() - 10.0, o.top() + 10.0) } else { egui::pos2(o.right() - 14.0, o.center().y) };
            p.circle_filled(c, 4.0, VANG);
        }
        ph.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, chon, t.ten()));
        let ph = if thu { ph.on_hover_text(t.ten()) } else { ph };
        if ph.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            self.tab = t;
        }
    }

    /// Tấm đầu trong `chinh` (mép trên): tên 21 đậm + mô tả (cắt bằng "…"), cụm nút bên phải; không đủ chỗ thì cụm nút
    /// xuống hàng riêng. Trả chiều cao tấm.
    fn tieu_de(&mut self, ui: &mut egui::Ui, chinh: Rect, kq: &mut KetQuaTrang) -> f32 {
        let t = self.tab;
        let ds = self.ds_doi();
        let (n, co_tab) = (ds.len(), self.doi(t));
        let co_nut = !(matches!(t, TabCauHinh::DuLieu | TabCauHinh::GiaoDien) && n == 0);
        let sai = !self.loi().is_empty();
        let f_nut = rh::dam(13.0);
        let p = ui.painter().clone();
        // Bề rộng từng phần của cụm nút (phải → trái), cách nhau 8
        let chu_tt = chu_trang_thai(n, co_tab);
        let (nen_tt, mau_tt) = if co_tab { (Color32::from_rgb(0xFF, 0xF4, 0xCC), Color32::from_rgb(0x73, 0x48, 0x0B)) } else { (Color32::from_rgb(0xE9, 0xF7, 0xDF), Color32::from_rgb(0x3D, 0x73, 0x17)) };
        let g_tt = p.layout_no_wrap(chu_tt.clone(), f_nut.clone(), mau_tt);
        let g_md = p.layout_no_wrap("Khôi phục mặc định".into(), rh::chu(13.5), CHU);
        let (w_luu, w_huy, w_tt) = (rh::rong_nut(&p, "Lưu", &f_nut, None, 16.0), rh::rong_nut(&p, "Huỷ thay đổi", &f_nut, None, 14.0), g_tt.size().x + 35.0);
        let co_md = !matches!(t, TabCauHinh::DuLieu | TabCauHinh::KhoDamMay);
        let rong_cum = 32.0 + if co_nut { 8.0 + w_luu + 8.0 + w_huy + 8.0 + w_tt + if co_md { 12.0 + g_md.size().x } else { 0.0 } } else { 0.0 };
        let trong = chinh.width() - 40.0;
        let hai_hang = trong - rong_cum - 14.0 < 260.0;
        let (cao_dau, cao_hang_nut) = (khung_chu(CAO_DAU), khung_chu(CAO_HANG_NUT));
        let cao = cao_dau + if hai_hang { cao_hang_nut } else { 0.0 };
        let tam = Rect::from_min_size(chinh.min, egui::vec2(chinh.width(), cao));
        rh::tam(&p, tam);
        // Tên + mô tả
        let rong_chu = if hai_hang { trong } else { trong - rong_cum - 14.0 };
        let co_mo_ta = !t.mo_ta().is_empty();
        let g_ten = rh::cat(&p, t.ten(), rh::dam(21.0), CHU, rong_chu, false);
        let y_ten = tam.top() + if co_mo_ta { 13.0 } else { (cao_dau - g_ten.size().y) / 2.0 };
        let cao_ten = g_ten.size().y;
        p.galley(egui::pos2(tam.left() + 20.0, y_ten), g_ten, CHU);
        if co_mo_ta {
            let g = rh::cat(&p, t.mo_ta(), rh::chu(13.0), rh::CHU_VUA, rong_chu, false);
            let o = Rect::from_min_size(egui::pos2(tam.left() + 20.0, y_ten + cao_ten + 1.0), g.size());
            p.galley(o.min, g, rh::CHU_VUA);
            ui.interact(o, ui.scope_id().with("ch_mo_ta"), Sense::hover()).on_hover_text(t.mo_ta());
        }
        // Cụm nút, xếp từ mép phải vào
        let cy = if hai_hang { tam.top() + cao_dau + cao_hang_nut / 2.0 - 8.0 } else { tam.top() + cao_dau / 2.0 };
        let mut x = tam.right() - 20.0;
        let id = ui.scope_id();
        let mut o_ke = |rong: f32, cao: f32, khe: f32| {
            let r = Rect::from_min_size(egui::pos2(x - rong, cy - cao / 2.0), egui::vec2(rong, cao));
            x -= rong + khe;
            r
        };
        let (bt, tip) = if self.cua_so_nho { ("rh_toan_cua_so", "Mở toàn cửa sổ (Ctrl+M)") } else { ("rh_cua_so", "Thu thành cửa sổ nhỏ (Ctrl+M)") };
        if rh::nut_icon(ui, o_ke(32.0, 32.0, 8.0), id.with("ch_cua_so"), bt, tip).clicked() {
            self.doi_kieu_cua_so();
        }
        if !co_nut {
            return cao;
        }
        let co = n > 0;
        let r = rh::nut(ui, o_ke(w_luu, khung_chu(30.0), 8.0), id.with("ch_luu"), "Lưu", None, f_nut.clone(), rh::KieuNut::Chinh, co && !sai);
        if r.on_hover_text(if sai { "Sửa ô đang báo đỏ trước" } else if co { "Lưu thay đổi của mọi chức năng (Ctrl+S)" } else { "Chưa có thay đổi" }).clicked() {
            self.luu(kq, false);
        }
        if rh::nut(ui, o_ke(w_huy, khung_chu(30.0), 8.0), id.with("ch_huy"), "Huỷ thay đổi", None, f_nut, rh::KieuNut::Vien, co).on_hover_text("Bỏ mọi thay đổi chưa lưu").clicked() {
            self.huy_thay_doi();
        }
        // Nhãn trạng thái: chấm màu + chữ
        let o = o_ke(w_tt, khung_chu(26.0), 12.0);
        p.rect_filled(o, o.height() / 2.0, nen_tt);
        p.circle_filled(egui::pos2(o.left() + 14.0, o.center().y), 4.0, mau_tt);
        p.galley(egui::pos2(o.left() + 24.0, o.center().y - g_tt.size().y / 2.0), g_tt, mau_tt);
        let ph = ui.interact(o, id.with("ch_trang_thai"), Sense::hover());
        ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, chu_tt.clone()));
        if co {
            ph.on_hover_text(ds.iter().map(|t| t.ten()).collect::<Vec<_>>().join(", "));
        }
        if co_md {
            let goc = egui::pos2(x - g_md.size().x, cy - g_md.size().y / 2.0);
            if rh::link(ui, goc, id.with("ch_mac_dinh"), "Khôi phục mặc định", rh::chu(13.5)).on_hover_text(format!("Chỉ đưa {} về mặc định", t.ten())).clicked() {
                self.bam_mac_dinh();
            }
        }
        cao
    }
}
