//! Thanh menu đầu cửa sổ: Tệp tin, Chức năng, Cấu hình, Trợ giúp.

use eframe::egui::{self, Color32, CornerRadius, Margin, Rect, Sense, Shadow, Stroke, TextStyle};

use super::{Man, UngDungChinh};
use crate::giao_dien::chon_thu_muc::mo_bang_he_dieu_hanh;
use crate::giao_dien::chu_de::{CHU, HO_FONT_DAM};

/// Nền nút menu khi rê chuột / đang mở menu thả.
const NEN_NUT_MO: Color32 = crate::giao_dien::rh::DEN_RE;
const VIEN_THA: Color32 = Color32::from_rgb(0xD5, 0xD8, 0xDC);
const VACH_THA: Color32 = Color32::from_rgb(0xEC, 0xEE, 0xF1);
const NEN_RE_MUC: Color32 = Color32::from_rgb(0xEE, 0xF3, 0xFB);
const CHU_PHIM: Color32 = Color32::from_rgb(0x8A, 0x8F, 0x96);
const CHU_MUC_MO: Color32 = Color32::from_rgb(0xA3, 0xA8, 0xAE);
const CHU_MUC_DANG: Color32 = Color32::from_rgb(0x1F, 0x5F, 0xBF);
/// Thanh menu nền đen cao 38; nút menu phủ hết chiều cao.
const CAO_THANH: f32 = 38.0;
/// Menu thả rộng tối thiểu 230 (gồm viền), mỗi mục cao 28: đệm 6 trên dưới, 14 hai bên.
const RONG_THA: f32 = 228.0;
const CAO_MUC: f32 = 28.0;
const CO_CHU: f32 = 13.0;

/// Kiểu nút trên thanh menu: nền trong, chữ trắng; rê / mở nền #292929 góc vuông (thanh đỏ ở chân nút vẽ riêng).
fn kieu_thanh(s: &mut egui::Style) {
    egui::containers::menu::menu_style(s);
    for w in [&mut s.visuals.widgets.hovered, &mut s.visuals.widgets.active, &mut s.visuals.widgets.open] {
        w.weak_bg_fill = NEN_NUT_MO;
        w.bg_fill = NEN_NUT_MO;
        w.bg_stroke = Stroke::NONE;
        w.corner_radius = CornerRadius::ZERO;
        w.expansion = 0.0;
    }
    s.visuals.widgets.inactive.corner_radius = CornerRadius::ZERO;
    s.visuals.override_text_color = Some(Color32::WHITE);
    s.visuals.selection.bg_fill = NEN_NUT_MO;
    s.spacing.button_padding = egui::vec2(12.0, 0.0);
}

/// Phông của thanh menu và menu thả: màn Xóa ghim dùng phông của màn (như prototype), màn khác phông giao diện chung.
fn phong(xg: bool, co: f32, dam: bool) -> egui::FontId {
    match (xg, dam) {
        (true, _) => crate::chuc_nang::xoa_ghim::gui::font_xg(co, dam),
        (false, false) => egui::FontId::proportional(co),
        (false, true) => egui::FontId::new(co, egui::FontFamily::Name(HO_FONT_DAM.into())),
    }
}

/// Kiểu chữ mục đang dùng của menu thả (đậm), đặt cạnh `Body` để `muc` lấy đúng phông của màn.
fn kieu_dam() -> TextStyle {
    TextStyle::Name("menu_dam".into())
}

/// Kiểu menu thả: nền trắng, viền #D5D8DC, bo 4, bóng 0 6 18 α .16, đệm dọc 4, mục sát nhau.
fn kieu_tha(s: &mut egui::Style, xg: bool) {
    egui::containers::menu::menu_style(s);
    s.spacing.menu_margin = Margin::symmetric(0, 4);
    s.spacing.item_spacing = egui::vec2(0.0, 0.0);
    s.spacing.button_padding = egui::vec2(14.0, 0.0);
    s.spacing.interact_size.y = CAO_MUC;
    s.visuals.menu_corner_radius = CornerRadius::same(4);
    s.visuals.popup_shadow = Shadow { offset: [0, 6], blur: 18, spread: 0, color: Color32::from_black_alpha(41) };
    s.visuals.window_stroke = Stroke::new(1.0, VIEN_THA);
    s.visuals.window_fill = Color32::WHITE;
    s.visuals.widgets.hovered.weak_bg_fill = NEN_RE_MUC;
    s.visuals.widgets.hovered.corner_radius = CornerRadius::ZERO;
    s.visuals.widgets.open.weak_bg_fill = NEN_RE_MUC;
    s.visuals.widgets.open.corner_radius = CornerRadius::ZERO;
    for kieu in [TextStyle::Body, TextStyle::Button] {
        s.text_styles.insert(kieu, phong(xg, CO_CHU, false));
    }
    s.text_styles.insert(kieu_dam(), phong(xg, CO_CHU, true));
}

/// 1 mục menu thả (không icon): chữ 13 px đệm trái 14, phím tắt 12 px #8A8F96 canh phải (giữ màu cả khi mục tắt);
/// `dang` = mục đang dùng (đậm, xanh); chữ mờ khi `ui` đang tắt.
fn muc(ui: &mut egui::Ui, chu: &str, phim: Option<&str>, dang: bool) -> egui::Response {
    muc_icon(ui, None, chu, phim, dang)
}

/// Icon mini đầu mục menu Chức năng: logo nét mảnh của chức năng; Trang chủ = ngôi nhà.
#[derive(Clone, Copy)]
enum IconMuc {
    TrangChu,
    Logo(crate::giao_dien::logo_chuc_nang::Logo),
}

/// Cỡ icon mini và khoảng từ icon tới chữ.
const CO_ICON_MUC: f32 = 16.0;
const CACH_ICON_MUC: f32 = 8.0;

/// Như `muc`, thêm icon mini 16 px ở đầu (đệm trái 14), chữ lùi sau icon.
fn muc_icon(ui: &mut egui::Ui, icon: Option<IconMuc>, chu: &str, phim: Option<&str>, dang: bool) -> egui::Response {
    let (o, r) = ui.allocate_exact_size(egui::vec2(RONG_THA, CAO_MUC), Sense::click());
    let bat = ui.is_enabled();
    let p = ui.painter();
    if bat && r.hovered() {
        p.rect_filled(o, 0.0, NEN_RE_MUC);
    }
    let thuong = TextStyle::Body.resolve(ui.style());
    let (font, mau) = if !bat {
        (thuong.clone(), CHU_MUC_MO)
    } else if dang {
        (ui.style().text_styles.get(&kieu_dam()).cloned().unwrap_or_else(|| thuong.clone()), CHU_MUC_DANG)
    } else {
        (thuong.clone(), CHU)
    };
    let mut trai = o.left() + 14.0;
    if let Some(ic) = icon {
        let oi = Rect::from_center_size(egui::pos2(trai + CO_ICON_MUC / 2.0, o.center().y), egui::vec2(CO_ICON_MUC, CO_ICON_MUC));
        match ic {
            IconMuc::Logo(l) => crate::giao_dien::logo_chuc_nang::ve_mau(p, oi, l, mau),
            IconMuc::TrangChu => {
                // Ngôi nhà: mái tam giác + thân + cửa
                let net = Stroke::new(1.3, mau);
                let q = |x: f32, y: f32| egui::pos2(oi.left() + x * CO_ICON_MUC, oi.top() + y * CO_ICON_MUC);
                p.add(egui::Shape::line(vec![q(0.08, 0.5), q(0.5, 0.12), q(0.92, 0.5)], net));
                p.add(egui::Shape::line(vec![q(0.22, 0.4), q(0.22, 0.9), q(0.78, 0.9), q(0.78, 0.4)], net));
                p.add(egui::Shape::line(vec![q(0.42, 0.9), q(0.42, 0.64), q(0.58, 0.64), q(0.58, 0.9)], net));
            }
        }
        trai += CO_ICON_MUC + CACH_ICON_MUC;
    }
    p.text(egui::pos2(trai, o.center().y), egui::Align2::LEFT_CENTER, chu, font, mau);
    if let Some(k) = phim {
        p.text(egui::pos2(o.right() - 14.0, o.center().y), egui::Align2::RIGHT_CENTER, k, egui::FontId::new(12.0, thuong.family), CHU_PHIM);
    }
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::MenuItem, bat, chu));
    if bat {
        r.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        r
    }
}

/// Vạch ngăn 1 px #ECEEF1, lề trên dưới 4.
fn vach(ui: &mut egui::Ui) {
    let (o, _) = ui.allocate_exact_size(egui::vec2(RONG_THA, 9.0), Sense::hover());
    ui.painter().hline(o.x_range(), o.center().y, Stroke::new(1.0, VACH_THA));
}

/// Thanh đỏ 2 px ở chân nút menu đang rê chuột / đang mở.
fn thanh_do(ui: &egui::Ui, r: egui::Rect) {
    ui.painter().rect_filled(egui::Rect::from_min_max(egui::pos2(r.left(), r.bottom() - 2.0), r.max), 0.0, crate::giao_dien::rh::DO_RH);
}

/// (tên, icon, màu) của chức năng đang mở, cho nhãn ở mép phải thanh menu. Trang chủ và Ký số không có nhãn.
fn nhan_chuc_nang(man: Man) -> Option<(&'static str, &'static str, crate::giao_dien::rh::Mau)> {
    use crate::giao_dien::rh;
    Some(match man {
        Man::Dem => ("Đếm trang A4", "rh_dem", rh::M_DEM),
        Man::Tach => ("Tách văn bản", "rh_tach", rh::M_TACH),
        Man::MucLuc => ("Sinh mục lục", "rh_muc_luc", rh::M_MUC_LUC),
        Man::BocTach => ("Bóc tách dữ liệu", "rh_boc", rh::M_BOC),
        Man::XoaGhim => ("Xóa ghim", "rh_ghim", rh::M_GHIM),
        Man::ScanCanon => ("Scan Canon", "rh_scan", rh::M_SCAN),
        Man::ChuanTen => ("Đổi tên (Bàn giao)", "rh_ten", rh::M_DANG_PHAT_TRIEN),
        Man::Aip => ("Đóng gói SIP", "rh_goi", rh::M_GOI),
        Man::NhapLieu => ("Nhaplieu.com", "rh_web", rh::M_NHAP_LIEU),
        _ => return None,
    })
}

/// Nhãn tên chức năng ở mép phải thanh menu: viên cao 26, nền màu nhạt của chức năng, icon màu nhấn, chữ đen.
fn ve_nhan_chuc_nang(ui: &mut egui::Ui, ten: &str, khoa_icon: &str, mau: crate::giao_dien::rh::Mau) {
    use crate::giao_dien::{icon_svg, rh};
    let g = ui.painter().layout_no_wrap(ten.into(), rh::dam(13.0), rh::CHU);
    let rong = 8.0 + 16.0 + 8.0 + g.size().x + 12.0;
    let vung = ui.available_rect_before_wrap();
    let r = egui::Rect::from_min_size(egui::pos2(vung.right() - rong, vung.center().y - 13.0), egui::vec2(rong, 26.0));
    if r.left() < vung.left() + 8.0 {
        return;
    }
    let p = ui.painter();
    p.rect_filled(r, 13.0, mau.n);
    icon_svg::ve_net(ui, egui::Rect::from_center_size(egui::pos2(r.left() + 16.0, r.center().y), egui::vec2(16.0, 16.0)), khoa_icon, Some(mau.m), 1.8);
    p.galley(egui::pos2(r.left() + 32.0, r.center().y - g.size().y / 2.0), g, rh::CHU);
}

impl UngDungChinh {
    pub(super) fn thanh_menu(&mut self, ui: &mut egui::Ui) {
        let khoa = self.dang_chay();
        use crate::giao_dien::icon_svg;
        let xg = self.man == Man::XoaGhim;
        let ctx = ui.ctx().clone();
        // Icon của prototype (thư mục · lưới · nắng · dấu hỏi 14 px #555, mũi 8 px #444); nút tắt: mờ
        let mo = if khoa { 0.45 } else { 1.0 };
        let icon = |khoa_icon: &str, co: f32| egui::Atom::from(icon_svg::anh(&ctx, khoa_icon, Some(Color32::WHITE), egui::vec2(co, co)).tint(Color32::WHITE.gamma_multiply(mo)));
        // Thanh menu như prototype: cao 38, nền đen #151515, lề 10 hai bên; mỗi nút đệm 12 px hai bên, icon / chữ / mũi
        // cách 7 px, chữ trắng 14 px; rê hoặc đang mở: nền #292929 và thanh đỏ 2 px ở chân nút
        egui::Panel::top("menu").exact_size(CAO_THANH).show_separator_line(false).frame(egui::Frame::new().fill(crate::giao_dien::rh::DEN).inner_margin(Margin { left: 10, right: 10, top: 0, bottom: 0 })).show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.spacing_mut().icon_spacing = 7.0;
            ui.spacing_mut().interact_size.y = CAO_THANH;
            for kieu in [TextStyle::Body, TextStyle::Button] {
                ui.style_mut().text_styles.insert(kieu, crate::giao_dien::rh::chu(14.0));
            }
            let cau_hinh_tha = egui::containers::menu::MenuConfig::new().style(move |s: &mut egui::Style| kieu_tha(s, xg));
            egui::MenuBar::new().style(kieu_thanh).config(cau_hinh_tha).ui(ui, |ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                // Nút đang mở menu thả: tô nền dưới chữ (MenuButton không tự đánh dấu)
                let nen_mo = |ui: &egui::Ui, idx: egui::layers::ShapeIdx, r: &egui::Response, mo: bool| {
                    if mo {
                        ui.painter().set(idx, egui::Shape::rect_filled(r.rect, 0.0, NEN_NUT_MO));
                    }
                    if mo || (r.hovered() && r.enabled()) {
                        thanh_do(ui, r.rect);
                    }
                };
                let nut_menu = |ten: &'static str, khoa_icon: &str| egui::Button::new((icon(khoa_icon, 14.0), ten, icon("caret", 8.0))).min_size(egui::vec2(0.0, CAO_THANH));
                ui.add_enabled_ui(!khoa, |ui| {
                    let idx = ui.painter().add(egui::Shape::Noop);
                    let (r, mo) = egui::containers::menu::MenuButton::from_button(nut_menu("Tệp tin", "menu_tep")).ui(ui, |ui| self.menu_tep_tin(ui));
                    nen_mo(ui, idx, &r, mo.is_some());
                })
                .response
                .on_disabled_hover_text("Đang chạy — dừng hoặc chờ xong");
                ui.add_enabled_ui(!khoa, |ui| {
                    let idx = ui.painter().add(egui::Shape::Noop);
                    let (r, mo) = egui::containers::menu::MenuButton::from_button(nut_menu("Chức năng", "menu_chuc_nang")).ui(ui, |ui| {
                        use crate::app::trang_chu::ChonChucNang;
                        use crate::giao_dien::logo_chuc_nang::Logo;
                        // "Trang chủ" đứng đầu, rồi các chức năng có màn theo thứ tự ô ở Trang chủ (tên cũng từ đó)
                        let logo = |cn: ChonChucNang| match cn {
                            ChonChucNang::Dem => Logo::Dem,
                            ChonChucNang::Tach => Logo::Tach,
                            ChonChucNang::MucLuc => Logo::MucLuc,
                            ChonChucNang::BocTach => Logo::BocTach,
                            ChonChucNang::XoaGhim => Logo::XoaGhim,
                            ChonChucNang::ChuanTen => Logo::ChuanTen,
                            ChonChucNang::Ky => Logo::Ky,
                            ChonChucNang::Aip => Logo::Aip,
                            ChonChucNang::ScanCanon => Logo::ScanCanon,
                            ChonChucNang::NhapLieu => Logo::NhapLieu,
                        };
                        let mut ds = vec![(Man::TrangChu, IconMuc::TrangChu, "Trang chủ")];
                        ds.extend(crate::app::trang_chu::ds_menu(&self.cfg.tc_thu_tu).into_iter().map(|(ten, cn)| (super::man_cua(cn), IconMuc::Logo(logo(cn)), ten)));
                        for (man, ic, ten) in ds {
                            if muc_icon(ui, Some(ic), ten, None, self.man == man).clicked() {
                                self.chuyen_man(man);
                                ui.close();
                            }
                        }
                    });
                    nen_mo(ui, idx, &r, mo.is_some());
                })
                .response
                .on_disabled_hover_text("Đang chạy — dừng hoặc chờ xong để đổi chức năng");
                let dang_mo = self.hop_cau_hinh.is_some();
                let cau_hinh = ui.add_enabled(!khoa, egui::Button::new((icon("menu_cau_hinh", 14.0), "Cấu hình")).min_size(egui::vec2(0.0, CAO_THANH)).selected(dang_mo)).on_disabled_hover_text("Đang chạy — dừng hoặc chờ xong để sửa Cấu hình");
                if dang_mo || (cau_hinh.hovered() && cau_hinh.enabled()) {
                    thanh_do(ui, cau_hinh.rect);
                }
                if cau_hinh.clicked() && !dang_mo {
                    use crate::chuc_nang::cau_hinh::gui::hop_cau_hinh::{HopCauHinh, TabCauHinh};
                    let tab = match self.man {
                        Man::Tach => TabCauHinh::Tach,
                        Man::MucLuc => TabCauHinh::MucLuc,
                        Man::BocTach => TabCauHinh::BocTach,
                        Man::XoaGhim => TabCauHinh::XoaGhim,
                        Man::ScanCanon => TabCauHinh::ScanCanon,
                        Man::Ky => TabCauHinh::KySo,
                        _ => TabCauHinh::Dem,
                    };
                    self.mo_cau_hinh(&ui.ctx().clone(), HopCauHinh::moi(&self.cfg, tab));
                }
                let idx = ui.painter().add(egui::Shape::Noop);
                let (r, mo) = egui::containers::menu::MenuButton::from_button(nut_menu("Trợ giúp", "menu_tro_giup")).ui(ui, |ui| {
                    use crate::app::tro_giup::HopTroGiup;
                    if muc(ui, "Kiểm tra cập nhật…", None, false).clicked() {
                        self.tro_giup = Some(HopTroGiup::cap_nhat(self.cfg.tu_kiem_cap_nhat));
                        ui.close();
                    }
                    if muc(ui, "Hướng dẫn sử dụng", Some("F1"), false).clicked() {
                        self.tro_giup = Some(HopTroGiup::HuongDan(self.tab_huong_dan()));
                        ui.close();
                    }
                    if muc(ui, "Thông tin", None, false).clicked() {
                        self.tro_giup = Some(HopTroGiup::ThongTin);
                        ui.close();
                    }
                });
                nen_mo(ui, idx, &r, mo.is_some());
                // Màn Xóa ghim: ^ thu gọn / mở thanh công cụ ở góc phải (ẩn khi chưa mở gì, vì màn đầu không có thanh công cụ)
                if self.man == Man::XoaGhim && self.xoa_ghim.dang_mo() {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        self.xoa_ghim.nut_thu_gon_cong_cu(ui);
                    });
                } else if let Some((ten, khoa_icon, mau)) = nhan_chuc_nang(self.man) {
                    ve_nhan_chuc_nang(ui, ten, khoa_icon, mau);
                }
            });
        });
    }

    /// Mở trang Cấu hình: nạp cache Tách, khoá Bóc tách, tuỳ chọn thư mục + việc tải mô hình của màn Xóa ghim; nhớ
    /// màn để "Quay lại".
    pub(super) fn mo_cau_hinh(&mut self, ctx: &egui::Context, mut hop: crate::chuc_nang::cau_hinh::gui::hop_cau_hinh::HopCauHinh) {
        hop.co_cache = self.tach.co_cache();
        hop.khoa = self.khoa_bt.clone();
        hop.xg.thu_muc = self.xoa_ghim.cau_hinh_thu_muc();
        hop.xg.mo_hinh = self.xoa_ghim.mo_hinh.take();
        hop.du_lieu = Some(crate::chuc_nang::cau_hinh::gui::du_lieu::TrangDuLieu::moi(ctx, crate::chung::du_lieu_an::goc_du_lieu().to_path_buf(), self.tach.cache_dang_mo()));
        hop.scan.dat_may(self.scan_canon.thiet_bi());
        hop.tu = self.man.ten_ngan();
        hop.chot_goc();
        self.hop_cau_hinh = Some(hop);
    }

    /// Menu **Tệp tin** (đầu mọi màn): mở file / thư mục theo màn đang mở, Gần đây, thư mục kết quả, Xuất / Nhập phiên,
    /// đóng thư mục. Mục màn hiện tại chưa hỗ trợ: mờ + lý do khi rê.
    fn menu_tep_tin(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let man = self.man;
        let (ten_file, duoc_file) = match man {
            Man::XoaGhim | Man::Ky => ("Mở file PDF…", true),
            Man::MucLuc => ("Mở file dữ liệu…", true),
            _ => ("Mở file PDF…", false),
        };
        let ly_do = "Chức năng này làm việc theo thư mục / chưa hỗ trợ mở file";
        if ui.add_enabled_ui(duoc_file, |ui| muc(ui, ten_file, Some("Ctrl+O"), false)).inner.on_disabled_hover_text(ly_do).clicked() {
            ui.close();
            match man {
                Man::XoaGhim => self.xoa_ghim.chon_file_pdf(),
                Man::Ky => self.ky_so.chon_file_pdf(),
                Man::MucLuc => {
                    if let Some(p) = rfd::FileDialog::new().set_title("Chọn file dữ liệu").add_filter("Bảng tính", &["xlsx", "xls", "csv", "ods"]).pick_file() {
                        self.muc_luc.mo_tu_gan_day(&p.display().to_string(), None, None, None, &ctx);
                    }
                }
                _ => {}
            }
        }
        let duoc_tm = matches!(man, Man::Dem | Man::Tach | Man::BocTach | Man::XoaGhim | Man::Ky);
        if ui.add_enabled_ui(duoc_tm, |ui| muc(ui, "Mở thư mục…", Some("Ctrl+Shift+O"), false)).inner.on_disabled_hover_text("Chọn chức năng làm việc theo thư mục trước").clicked() {
            ui.close();
            if man == Man::XoaGhim {
                self.xoa_ghim.chon_thu_muc();
            } else if man == Man::Ky {
                self.ky_so.chon_thu_muc();
            } else if let Some(p) = rfd::FileDialog::new().set_title("Chọn thư mục chứa PDF").pick_folder() {
                let p = p.display().to_string();
                match man {
                    Man::Dem => self.dem.chon_thu_muc(p, &ctx),
                    Man::Tach => {
                        self.tach.mo_tu_gan_day(&p);
                    }
                    Man::BocTach => self.boc_tach.chon_thu_muc(p, &ctx),
                    _ => {}
                }
            }
        }
        // Làm tiếp gần đây: cùng danh sách Trang chủ
        let mut chon_gd = None;
        ui.add_enabled_ui(!self.gan_day.ds.is_empty(), |ui| {
            // Mũi menu con: chữ "▸" 12 px #8A8F96 ở cột phím tắt (như prototype)
            let mui = egui::RichText::new("▸").font(egui::FontId::new(12.0, TextStyle::Body.resolve(ui.style()).family)).color(CHU_PHIM);
            let nut = egui::Button::new("Gần đây").right_text(mui).min_size(egui::vec2(RONG_THA, CAO_MUC));
            egui::containers::menu::SubMenuButton::from_button(nut).ui(ui, |ui| {
                for (i, m) in self.gan_day.ds.iter().enumerate().take(crate::giao_dien::gan_day::TOI_DA_TOM) {
                    let cn = match m.cn {
                        crate::giao_dien::gan_day::ChucNang::Dem => "Đếm",
                        crate::giao_dien::gan_day::ChucNang::Tach => "Tách",
                        crate::giao_dien::gan_day::ChucNang::MucLuc => "Mục lục",
                        crate::giao_dien::gan_day::ChucNang::BocTach => "Bóc tách",
                        crate::giao_dien::gan_day::ChucNang::XoaGhim => "Xóa ghim",
                        crate::giao_dien::gan_day::ChucNang::ScanCanon => "Scan Canon",
                        crate::giao_dien::gan_day::ChucNang::KySo => "Ký số",
                        crate::giao_dien::gan_day::ChucNang::DongGoi => "Đóng gói SIP",
                    };
                    let nut = ui.add_enabled_ui(!self.gan_day.mat(i), |ui| muc(ui, &format!("{cn} · {}", m.ten()), None, false)).inner.on_hover_text(&m.duong_dan).on_disabled_hover_text("Không tìm thấy — chọn lại ở Trang chủ");
                    if nut.clicked() {
                        chon_gd = Some(crate::app::trang_chu::ChonTrangChu::GanDay(i));
                        ui.close();
                    }
                }
                vach(ui);
                if muc(ui, "Xoá lịch sử", None, false).clicked() {
                    chon_gd = Some(crate::app::trang_chu::ChonTrangChu::XoaHet);
                    ui.close();
                }
            });
        })
        .response
        .on_disabled_hover_text("Chưa có thư mục / file nào làm gần đây");
        if let Some(c) = chon_gd {
            self.chon_trang_chu(c, &ctx);
        }
        vach(ui);
        let ra = match man {
            Man::XoaGhim => self.xoa_ghim.thu_muc_ket_qua_hien_tai().filter(|p| p.is_dir()),
            Man::Ky => self.ky_so.thu_muc_ket_qua().filter(|p| p.is_dir()),
            _ => None,
        };
        if ui.add_enabled_ui(ra.is_some(), |ui| muc(ui, "Mở thư mục kết quả", None, false)).inner.on_disabled_hover_text("Chưa có thư mục kết quả").clicked() {
            ui.close();
            if let Some(p) = &ra {
                mo_bang_he_dieu_hanh(p);
            }
        }
        vach(ui);
        // Mang phần đang làm dở của thư mục đang mở (Tách / Bóc tách / Xóa ghim) sang máy khác
        let goc = self.thu_muc_phien();
        let ly_do_phien = "Mở thư mục ở màn Tách văn bản, Bóc tách dữ liệu hoặc Xóa ghim trước";
        ui.add_enabled_ui(goc.is_some(), |ui| {
            if muc(ui, "Xuất phiên làm việc…", None, false).on_disabled_hover_text(ly_do_phien).clicked() {
                if let Some(g) = goc.clone() {
                    if self.ghi_xuong_dia_neu_dang_mo(&g) {
                        self.hop_phien.xuat(g, ui.ctx());
                    } else {
                        self.hop_phien.bao_loi(format!("Không lưu được nhãn đang sửa ({}) — chưa xuất. Sửa lỗi ghi rồi xuất lại.", self.tach.trang_thai));
                    }
                }
                ui.close();
            }
            if muc(ui, "Nhập phiên làm việc…", None, false).on_disabled_hover_text(ly_do_phien).clicked() {
                if let Some(g) = goc.clone() {
                    self.hop_phien.chon_goi(g, ui.ctx());
                }
                ui.close();
            }
        });
        vach(ui);
        let mo = (man == Man::XoaGhim && self.xoa_ghim.dang_mo()) || (man == Man::Ky && self.ky_so.dang_mo() && !self.ky_so.dang_chay());
        if ui.add_enabled_ui(mo, |ui| muc(ui, "Đóng thư mục", None, false)).inner.on_disabled_hover_text("Chưa mở thư mục").clicked() {
            ui.close();
            if man == Man::Ky {
                self.ky_so.dong();
            } else {
                self.xoa_ghim.dong();
            }
        }
    }
}
