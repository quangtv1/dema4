//! Khung trang Cấu hình kiểu Cổ điển: cột trái xám nhạt (Quay lại · nhóm Chức năng · nhóm Ứng dụng, mục đang chọn nền xanh
//! nhạt + vạch trái, icon nét xám), nền trang xám rất nhạt; đầu trang có icon + tên + mô tả bên trái, cụm Khôi phục mặc
//! định · trạng thái · Huỷ thay đổi · Lưu · nút cửa sổ bên phải (hẹp thì cụm này xuống hàng riêng); thân là các thẻ trắng
//! viền mảnh trong cột nội dung cố định. Cửa sổ thu nhỏ có thanh tiêu đề riêng. Dữ liệu và việc bấm dùng chung với Red Hat.

use eframe::egui::{self, Color32, FontFamily, FontId, Rect, RichText, Sense, Stroke};

use super::super::hop_cau_hinh::{HopCauHinh, TabCauHinh};
use super::{chu_trang_thai, KetQuaTrang, CUA_SO};
use crate::giao_dien::bieu_tuong::{self, BieuTuong};
use crate::giao_dien::chu_de::{co, khung, nhan, ChuDam, HO_FONT_DAM, MD_CHU as CHU, MD_CHU_PHU as CHU_PHU, MD_VIEN as VIEN};
use crate::giao_dien::icon_svg;
use crate::giao_dien::rh::tron;

const RONG_COT_TRAI: f32 = 240.0;
const RONG_COT_TRAI_THU: f32 = 56.0;
/// Bề rộng cột nội dung (cửa sổ thu nhỏ: hết bề ngang trừ lề 20).
const RONG_NOI_DUNG: f32 = 880.0;
const NEN_COT: Color32 = Color32::from_rgb(0xF7, 0xF8, 0xFA);
const NEN_TRANG: Color32 = Color32::from_rgb(0xF3, 0xF4, 0xF6);
const KE: Color32 = Color32::from_rgb(0xE3, 0xE5, 0xE8);
const NEN_RE: Color32 = Color32::from_rgb(0xEC, 0xEE, 0xF1);
/// Chấm "còn thay đổi chưa lưu" ở mục cột trái.
const CAM: Color32 = Color32::from_rgb(0xF5, 0x9E, 0x0B);
/// Màu nét icon khi mục không được chọn.
const NET_XAM: Color32 = Color32::from_rgb(0x4B, 0x55, 0x63);
const CAO_DAU: f32 = 78.0;
const CAO_HANG_NUT: f32 = 40.0;
const CAO_NUT: f32 = 26.0;

/// Icon nét mảnh 16 px của từng tab ở cột trái và đầu trang.
fn icon_cd(t: TabCauHinh) -> &'static str {
    match t {
        TabCauHinh::Dem => "cdch_dem",
        TabCauHinh::Tach => "cdch_tach",
        TabCauHinh::MucLuc => "cdch_muc_luc",
        TabCauHinh::BocTach => "cdch_boc",
        TabCauHinh::XoaGhim => "cdch_ghim",
        TabCauHinh::KySo => "cdch_ky",
        TabCauHinh::ScanCanon => "cdch_scan",
        TabCauHinh::GiaoDien => "cdch_giao_dien",
        TabCauHinh::DuLieu | TabCauHinh::KhoDamMay => "cdch_du_lieu",
    }
}

fn chu_thuong(x: f32) -> FontId {
    FontId::proportional(co(x))
}

fn chu_dam(x: f32) -> FontId {
    FontId::new(co(x), FontFamily::Name(HO_FONT_DAM.into()))
}

/// Nút icon vuông `r` (nền xám nhạt khi rê chuột) vẽ icon bộ `BieuTuong` hoặc bộ nét tròn `khoa`.
enum Hinh<'a> {
    Bt(BieuTuong),
    Net(&'a str),
}

fn nut_icon(ui: &egui::Ui, r: Rect, id: egui::Id, hinh: Hinh, tip: &str) -> egui::Response {
    let ph = ui.interact(r, id, Sense::click());
    let ten = tip.split(" (").next().unwrap_or(tip).to_string();
    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, ten.clone()));
    if ph.hovered() {
        ui.painter().rect_filled(r, 4.0, NEN_RE);
    }
    let mau = if ph.hovered() { CHU } else { NET_XAM };
    match hinh {
        Hinh::Bt(bt) => bieu_tuong::ve(ui.painter(), Rect::from_center_size(r.center(), egui::vec2(16.0, 16.0)), bt, mau),
        Hinh::Net(khoa) => icon_svg::ve_net(ui, Rect::from_center_size(r.center(), egui::vec2(18.0, 18.0)), khoa, Some(mau), 1.7),
    }
    ph.on_hover_text(tip).on_hover_cursor(egui::CursorIcon::PointingHand)
}

impl HopCauHinh {
    /// Toàn cửa sổ: cột trái + nội dung chiếm vùng `ui`.
    pub(super) fn trang_co_dien(&mut self, ui: &mut egui::Ui, kq: &mut KetQuaTrang) {
        self.cd_cot_trai_khung(ui, kq);
        egui::CentralPanel::default().frame(egui::Frame::new().fill(NEN_TRANG)).show(ui, |ui| self.cd_noi_dung(ui, false, kq));
    }

    /// Cửa sổ thu nhỏ nổi trên màn chức năng: thanh tiêu đề "Cấu hình" + ✕, dưới là cột trái và nội dung.
    pub(super) fn cua_so_co_dien(&mut self, ctx: &egui::Context, kq: &mut KetQuaTrang) -> egui::ModalResponse<()> {
        let man = ctx.content_rect();
        let cs = egui::vec2(CUA_SO.x.min(man.width() - 40.0), (CUA_SO.y + 20.0).min(man.height() - 40.0));
        egui::Modal::new(egui::Id::unique("ch_cua_so"))
            .frame(egui::Frame::new().fill(Color32::WHITE).corner_radius(8).shadow(egui::Shadow { offset: [0, 12], blur: 40, spread: 0, color: Color32::from_black_alpha(64) }))
            .backdrop_color(Color32::from_rgba_unmultiplied(17, 24, 39, 82))
            .show(ctx, |ui| {
                ui.set_min_size(cs);
                ui.set_max_size(cs);
                ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
                let cao_tieu_de = khung(36.0);
                let (o, _) = ui.allocate_exact_size(egui::vec2(cs.x, cao_tieu_de), Sense::hover());
                ui.painter().rect_filled(o, egui::CornerRadius { nw: 8, ne: 8, sw: 0, se: 0 }, NEN_COT);
                ui.painter().hline(o.x_range(), o.bottom() - 0.5, Stroke::new(1.0, VIEN));
                bieu_tuong::ve(ui.painter(), Rect::from_center_size(egui::pos2(o.left() + 22.0, o.center().y), egui::vec2(14.0, 14.0)), BieuTuong::BanhRang, NET_XAM);
                ui.painter().text(egui::pos2(o.left() + 36.0, o.center().y), egui::Align2::LEFT_CENTER, "Cấu hình", chu_thuong(13.0), CHU);
                let o_dong = Rect::from_center_size(egui::pos2(o.right() - 22.0, o.center().y), egui::vec2(28.0, 26.0));
                if nut_icon(ui, o_dong, ui.scope_id().with("ch_dong"), Hinh::Bt(BieuTuong::Dong), "Đóng (Esc)").clicked() {
                    self.yeu_cau_roi(kq);
                }
                let than = Rect::from_min_max(egui::pos2(o.left(), o.bottom()), egui::pos2(o.right(), o.top() + cs.y));
                let mut con = ui.new_child(egui::UiBuilder::new().max_rect(than));
                con.set_clip_rect(than);
                self.cd_cot_trai_khung(&mut con, kq);
                egui::CentralPanel::default().frame(egui::Frame::new().fill(NEN_TRANG)).show(&mut con, |ui| self.cd_noi_dung(ui, true, kq));
                ui.allocate_rect(than, Sense::hover());
            })
    }

    fn cd_cot_trai_khung(&mut self, ui: &mut egui::Ui, kq: &mut KetQuaTrang) {
        let rong = if self.thu_ds { RONG_COT_TRAI_THU } else { khung(RONG_COT_TRAI) };
        egui::Panel::left("ch_cot_trai_co_dien").resizable(false).exact_size(rong).frame(egui::Frame::new().fill(NEN_COT).stroke(Stroke::new(1.0, VIEN))).show(ui, |ui| self.cd_cot_trai(ui, kq));
    }

    /// Cột trái: hàng "Quay lại <nơi vừa đứng>" + nút thu gọn, danh sách chức năng (cuộn khi cửa sổ thấp), ghi chú ở chân.
    fn cd_cot_trai(&mut self, ui: &mut egui::Ui, kq: &mut KetQuaTrang) {
        let thu = self.thu_ds;
        let ma = nhan(ui.ctx());
        ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
        let w = ui.available_width();
        // Đầu: Quay lại + nút thu gọn (thu gọn: xếp dọc)
        let (o_lai, o_thu) = if thu {
            let (o, _) = ui.allocate_exact_size(egui::vec2(w, khung(76.0)), Sense::hover());
            (Rect::from_min_size(o.min, egui::vec2(w, khung(40.0))), Rect::from_min_size(o.min + egui::vec2(0.0, khung(40.0)), egui::vec2(w, khung(36.0))))
        } else {
            let (o, _) = ui.allocate_exact_size(egui::vec2(w, khung(44.0)), Sense::hover());
            (Rect::from_min_max(o.min, egui::pos2(o.right() - 40.0, o.bottom())), Rect::from_min_max(egui::pos2(o.right() - 40.0, o.top()), o.max))
        };
        let p = ui.painter().clone();
        p.hline(ui.max_rect().x_range(), o_thu.bottom().max(o_lai.bottom()) - 0.5, Stroke::new(1.0, KE));
        if thu {
            p.hline(o_thu.x_range(), o_thu.top(), Stroke::new(1.0, KE));
        }
        let ten_lai = if self.tu.is_empty() { "Quay lại".to_string() } else { format!("Quay lại {}", self.tu) };
        let ph = ui.interact(o_lai, ui.scope_id().with("ch_quay_lai"), Sense::click());
        if ph.hovered() {
            p.rect_filled(o_lai, 0.0, NEN_RE);
        }
        if thu {
            bieu_tuong::ve(&p, Rect::from_center_size(o_lai.center(), egui::vec2(16.0, 16.0)), BieuTuong::TraiChevron, ma.chinh);
        } else {
            bieu_tuong::ve(&p, Rect::from_center_size(egui::pos2(o_lai.left() + 22.0, o_lai.center().y), egui::vec2(16.0, 16.0)), BieuTuong::TraiChevron, ma.chinh);
            let mut job = egui::text::LayoutJob::default();
            job.append("Quay lại ", 0.0, egui::TextFormat::simple(chu_thuong(12.5), ma.chinh));
            job.append(self.tu, 0.0, egui::TextFormat::simple(chu_dam(12.5), ma.chinh));
            job.wrap.max_width = o_lai.width() - 44.0;
            job.wrap.max_rows = 1;
            let g = p.layout_job(job);
            p.galley(egui::pos2(o_lai.left() + 38.0, o_lai.center().y - g.size().y / 2.0), g, ma.chinh);
        }
        ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Quay lại"));
        if ph.on_hover_text(format!("{ten_lai} (Esc)")).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            self.yeu_cau_roi(kq);
        }
        let (bt, tip) = if thu { (BieuTuong::MoRong, "Mở rộng danh sách (Ctrl+B)") } else { (BieuTuong::ThuGon, "Thu nhỏ danh sách (Ctrl+B)") };
        if nut_icon(ui, Rect::from_center_size(o_thu.center(), egui::vec2(28.0, 26.0)), ui.scope_id().with("ch_thu"), Hinh::Bt(bt), tip).clicked() {
            self.doi_thu_ds();
        }
        // Ghi chú ở chân (ẩn khi thu gọn hoặc cột quá thấp)
        let ghi = "Lưu ở file .sohoa-sm.cfg trong thư mục dữ liệu. Tuỳ chọn theo thư mục của Xóa ghim lưu cùng vùng của thư mục đang mở.";
        let g = p.layout(ghi.to_string(), chu_thuong(11.5), CHU_PHU, w - 32.0);
        let cao_ghi = g.size().y + 24.0;
        let vung = ui.max_rect();
        let co_ghi = !thu && vung.bottom() - ui.cursor().top() > cao_ghi + khung(240.0);
        let cao_ds = vung.bottom() - ui.cursor().top() - if co_ghi { cao_ghi } else { 0.0 };
        egui::ScrollArea::vertical().id_salt("ch_ds_co_dien").max_height(cao_ds).auto_shrink([false, false]).show(ui, |ui| {
            ui.set_width(w);
            self.cd_nhom(ui, "CHỨC NĂNG");
            for t in TabCauHinh::CHUC_NANG {
                self.cd_muc(ui, t);
            }
            self.cd_nhom(ui, "ỨNG DỤNG");
            self.cd_muc(ui, TabCauHinh::GiaoDien);
            self.cd_muc(ui, TabCauHinh::KhoDamMay);
            self.cd_muc(ui, TabCauHinh::DuLieu);
        });
        if co_ghi {
            p.hline(vung.x_range(), vung.bottom() - cao_ghi, Stroke::new(1.0, KE));
            p.galley(egui::pos2(vung.left() + 16.0, vung.bottom() - cao_ghi + 12.0), g, CHU_PHU);
        }
    }

    /// Tên nhóm ở cột trái (thu gọn: một vạch ngăn).
    fn cd_nhom(&self, ui: &mut egui::Ui, ten: &str) {
        let w = ui.available_width();
        if self.thu_ds {
            let (o, _) = ui.allocate_exact_size(egui::vec2(w, 21.0), Sense::hover());
            ui.painter().hline(o.x_range().shrink(12.0), o.center().y, Stroke::new(1.0, KE));
        } else {
            let (o, _) = ui.allocate_exact_size(egui::vec2(w, khung(36.0)), Sense::hover());
            ui.painter().text(egui::pos2(o.left() + 16.0, o.bottom() - 10.0), egui::Align2::LEFT_CENTER, ten, chu_dam(11.0), CHU_PHU);
        }
    }

    /// 1 mục cột trái: cao 40, lề 8, bo 5; đang chọn = nền màu nhấn nhạt + vạch trái 3 px + chữ đậm; chấm cam khi còn thay
    /// đổi chưa lưu.
    fn cd_muc(&mut self, ui: &mut egui::Ui, t: TabCauHinh) {
        let thu = self.thu_ds;
        let ma = nhan(ui.ctx());
        let w = ui.available_width();
        let (hang, _) = ui.allocate_exact_size(egui::vec2(w, khung(42.0)), Sense::hover());
        let o = Rect::from_min_max(egui::pos2(hang.left() + 8.0, hang.top() + 1.0), egui::pos2(hang.right() - 8.0, hang.bottom() - 1.0));
        let ph = ui.interact(o, ui.scope_id().with(("ch_muc_co_dien", t as u8)), Sense::click());
        let chon = self.tab == t;
        let p = ui.painter().clone();
        if chon {
            p.rect_filled(o, 5.0, ma.nhat);
            p.rect_filled(Rect::from_min_max(egui::pos2(hang.left(), o.top() + 8.0), egui::pos2(hang.left() + 3.0, o.bottom() - 8.0)), 2.0, ma.chinh);
        } else if ph.hovered() {
            p.rect_filled(o, 5.0, NEN_RE);
        }
        let x_bt = if thu { o.center().x } else { o.left() + 18.0 };
        icon_svg::ve(ui, Rect::from_center_size(egui::pos2(x_bt, o.center().y), egui::vec2(16.0, 16.0)), icon_cd(t), Some(if chon { ma.chinh } else { NET_XAM }));
        let doi = !matches!(t, TabCauHinh::DuLieu | TabCauHinh::GiaoDien) && self.doi(t);
        if !thu {
            let mau = if chon { ma.dam } else { CHU };
            let rong_chu = o.width() - 40.0 - if doi { 24.0 } else { 8.0 };
            let g = crate::giao_dien::rh::cat(&p, t.ten(), if chon { chu_dam(13.0) } else { chu_thuong(13.0) }, mau, rong_chu, false);
            p.galley(egui::pos2(o.left() + 36.0, o.center().y - g.size().y / 2.0), g, mau);
        }
        if doi {
            let c = if thu { egui::pos2(o.right() - 8.0, o.top() + 8.0) } else { egui::pos2(o.right() - 12.0, o.center().y) };
            p.circle_filled(c, 3.5, CAM);
        }
        ph.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, chon, t.ten()));
        let ph = if thu { ph.on_hover_text(t.ten()) } else { ph };
        if ph.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            self.tab = t;
        }
    }

    /// Đầu trang + thân cuộn trong cột nội dung cố định (cửa sổ thu nhỏ: hết bề ngang trừ lề 20).
    fn cd_noi_dung(&mut self, ui: &mut egui::Ui, cua_so: bool, kq: &mut KetQuaTrang) {
        let vung = ui.max_rect();
        let rong = if cua_so { vung.width() - 40.0 } else { khung(RONG_NOI_DUNG).min(vung.width() - 40.0) };
        let x0 = if cua_so { vung.left() + 20.0 } else { vung.center().x - rong / 2.0 };
        let cot = Rect::from_min_max(egui::pos2(x0, vung.top()), egui::pos2(x0 + rong, vung.bottom()));
        let cao_dau = self.cd_tieu_de(ui, cot, kq);
        let y_than = cot.top() + cao_dau;
        ui.painter().hline(cot.x_range(), y_than - 0.5, Stroke::new(1.0, KE));
        let o_than = Rect::from_min_max(egui::pos2(cot.left(), y_than), egui::pos2(cot.right() + if cua_so { 14.0 } else { 0.0 }, cot.bottom()));
        let mut than = ui.new_child(egui::UiBuilder::new().max_rect(o_than).layout(egui::Layout::top_down(egui::Align::Min)));
        than.set_clip_rect(o_than.intersect(ui.clip_rect()));
        egui::ScrollArea::vertical().id_salt(("ch_than_co_dien", self.tab as u8)).auto_shrink([false, false]).show(&mut than, |ui| {
            ui.set_width(rong - 8.0);
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.add_space(16.0);
            ui.horizontal(|ui| {
                ui.add_space(4.0);
                ui.vertical(|ui| {
                    ui.set_width(rong - 16.0);
                    self.ve_than(ui);
                });
            });
            ui.add_space(24.0);
        });
        ui.allocate_rect(vung, Sense::hover());
    }

    /// Đầu trang trong `cot` (mép trên): icon + tên 18 đậm + mô tả (≤ 2 dòng) bên trái, cụm nút bên phải; không đủ chỗ thì
    /// cụm nút xuống hàng riêng. Trả chiều cao đầu trang.
    fn cd_tieu_de(&mut self, ui: &mut egui::Ui, cot: Rect, kq: &mut KetQuaTrang) -> f32 {
        let t = self.tab;
        let ma = nhan(ui.ctx());
        let ds = self.ds_doi();
        let (n, co_tab) = (ds.len(), self.doi(t));
        let co_nut = !(matches!(t, TabCauHinh::DuLieu | TabCauHinh::GiaoDien) && n == 0);
        let co_md = !matches!(t, TabCauHinh::DuLieu | TabCauHinh::KhoDamMay);
        let sai = !self.loi().is_empty();
        let p = ui.painter().clone();
        // Nhãn trạng thái: tính trước bề rộng để biết cụm nút chiếm bao nhiêu
        let chu_tt = chu_trang_thai(n, co_tab);
        let (nen_tt, mau_tt, vien_tt) = if n > 0 {
            (Color32::from_rgb(0xFF, 0xF7, 0xED), Color32::from_rgb(0xB4, 0x53, 0x09), Color32::from_rgb(0xFE, 0xD7, 0xAA))
        } else {
            (Color32::from_rgb(0xF0, 0xFD, 0xF4), Color32::from_rgb(0x15, 0x80, 0x3D), Color32::from_rgb(0xBB, 0xF7, 0xD0))
        };
        let g_tt = p.layout_no_wrap(chu_tt.clone(), chu_thuong(11.5), mau_tt);
        let dem_nut = 2.0 * ui.spacing().button_padding.x + 2.0;
        let rong_chu = |chu: &str, f: FontId| p.layout_no_wrap(chu.to_string(), f, CHU).size().x;
        let (w_luu, w_huy) = (khung(48.0).max(rong_chu("Lưu", chu_dam(14.0)) + dem_nut), rong_chu("Huỷ thay đổi", chu_thuong(14.0)) + dem_nut);
        let (w_md, w_tt) = (rong_chu("Khôi phục mặc định", chu_thuong(12.0)) + 8.0, g_tt.size().x + 32.0);
        let rong_cum = 28.0 + if co_nut { 8.0 + w_luu + 8.0 + w_huy + 8.0 + w_tt + if co_md { 8.0 + w_md } else { 0.0 } } else { 0.0 };
        let hai_hang = cot.width() - rong_cum - 24.0 < 240.0;
        let (cao_dau, cao_hang_nut) = (khung(CAO_DAU), khung(CAO_HANG_NUT));
        let cao = cao_dau + if hai_hang { cao_hang_nut } else { 0.0 };
        // Icon + tên + mô tả
        let rong_trai = if hai_hang { cot.width() - 8.0 } else { cot.width() - rong_cum - 16.0 } - 28.0;
        let g_ten = p.layout_no_wrap(t.ten().to_string(), chu_dam(18.0), CHU);
        let co_mo_ta = !t.mo_ta().is_empty();
        let mut job = egui::text::LayoutJob::simple(t.mo_ta().to_string(), chu_thuong(12.0), CHU_PHU, rong_trai.max(120.0));
        job.wrap.max_rows = 2;
        job.wrap.break_anywhere = false;
        job.wrap.overflow_character = Some('…');
        let g_mo = p.layout_job(job);
        let cao_chu = g_ten.size().y + if co_mo_ta { 3.0 + g_mo.size().y } else { 0.0 };
        let y_ten = cot.top() + ((cao_dau - cao_chu) / 2.0).max(10.0);
        let o_icon = Rect::from_center_size(egui::pos2(cot.left() + 4.0 + 9.0, y_ten + g_ten.size().y / 2.0), egui::vec2(18.0, 18.0));
        icon_svg::ve(ui, Rect::from_center_size(o_icon.center(), egui::vec2(16.0, 16.0)), icon_cd(t), Some(ma.chinh));
        let cao_ten = g_ten.size().y;
        p.galley(egui::pos2(cot.left() + 4.0 + 28.0, y_ten), g_ten, CHU);
        if co_mo_ta {
            let o = Rect::from_min_size(egui::pos2(cot.left() + 4.0, y_ten + cao_ten + 3.0), g_mo.size());
            p.galley(o.min, g_mo, CHU_PHU);
            ui.interact(o, ui.scope_id().with("ch_mo_ta"), Sense::hover()).on_hover_text(t.mo_ta());
        }
        // Cụm nút, xếp từ mép phải vào
        let cy = if hai_hang { cot.top() + cao_dau + cao_hang_nut / 2.0 - 8.0 } else { cot.top() + cao_dau / 2.0 + 2.0 };
        let o_cum = Rect::from_min_max(egui::pos2(cot.left(), cy - khung(16.0)), egui::pos2(cot.right() - 4.0, cy + khung(16.0)));
        let mut cum = ui.new_child(egui::UiBuilder::new().max_rect(o_cum).layout(egui::Layout::right_to_left(egui::Align::Center)));
        cum.spacing_mut().item_spacing.x = 8.0;
        let (bt, tip) = if self.cua_so_nho { ("rh_toan_cua_so", "Mở toàn cửa sổ (Ctrl+M)") } else { ("rh_cua_so", "Thu thành cửa sổ nhỏ (Ctrl+M)") };
        let (o_bt, _) = cum.allocate_exact_size(egui::vec2(28.0, khung(CAO_NUT)), Sense::hover());
        if nut_icon(&cum, o_bt, cum.scope_id().with("ch_cua_so"), Hinh::Net(bt), tip).clicked() {
            self.doi_kieu_cua_so();
        }
        if !co_nut {
            return cao;
        }
        let co_doi = n > 0;
        let nut_luu = egui::Button::new(RichText::new("Lưu").color(Color32::WHITE).dam()).fill(if co_doi && !sai { ma.chinh } else { tron(ma.chinh, Color32::WHITE, 0.45) }).min_size(egui::vec2(khung(48.0), khung(CAO_NUT)));
        let r = cum.add_enabled(co_doi && !sai, nut_luu).on_hover_text("Lưu thay đổi của mọi chức năng (Ctrl+S)").on_disabled_hover_text(if sai { "Sửa ô đang báo đỏ trước" } else { "Chưa có thay đổi" });
        if r.clicked() {
            self.luu(kq, false);
        }
        if cum.add_enabled(co_doi, egui::Button::new("Huỷ thay đổi").min_size(egui::vec2(0.0, khung(CAO_NUT)))).on_hover_text("Bỏ mọi thay đổi chưa lưu").on_disabled_hover_text("Chưa có thay đổi").clicked() {
            self.huy_thay_doi();
        }
        // Nhãn trạng thái: viên bo tròn, chấm (chưa lưu) / dấu tích (đã lưu) vẽ bằng nét — phông chữ app không có ● ✓
        let (o, ph) = cum.allocate_exact_size(egui::vec2(w_tt, khung(22.0)), Sense::hover());
        p.rect(o, o.height() / 2.0, nen_tt, Stroke::new(1.0, vien_tt), egui::StrokeKind::Inside);
        let c = egui::pos2(o.left() + 14.0, o.center().y);
        if co_doi {
            p.circle_filled(c, 3.5, mau_tt);
        } else {
            p.line_segment([c + egui::vec2(-4.0, 0.0), c + egui::vec2(-1.2, 2.8)], Stroke::new(1.5, mau_tt));
            p.line_segment([c + egui::vec2(-1.2, 2.8), c + egui::vec2(4.0, -3.0)], Stroke::new(1.5, mau_tt));
        }
        p.galley(egui::pos2(o.left() + 23.0, o.center().y - g_tt.size().y / 2.0), g_tt, mau_tt);
        ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, chu_tt.clone()));
        if co_doi {
            ph.on_hover_text(ds.iter().map(|t| t.ten()).collect::<Vec<_>>().join(", "));
        }
        if co_md {
            let r = cum.add(egui::Button::new(RichText::new("Khôi phục mặc định").size(co(12.0)).color(ma.chinh)).frame(false));
            if r.on_hover_text(format!("Chỉ đưa {} về mặc định", t.ten())).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                self.bam_mac_dinh();
            }
        }
        cao
    }
}
