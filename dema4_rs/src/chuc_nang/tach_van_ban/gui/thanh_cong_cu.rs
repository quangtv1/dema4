//! Thanh công cụ lưới, thanh hỏi duyệt Nghi trắng / Nghi xoay và các nút nhỏ trên thanh.

use eframe::egui::{self, Align, Color32, Margin, Rect, RichText, Sense, Stroke, StrokeKind};

use crate::chuc_nang::tach_van_ban::loi::nhan::Nhan;
use crate::chung::cau_hinh::CauHinh;
use crate::giao_dien::bieu_tuong::{self, atom, muc_menu_icon, nut_phang, BieuTuong};
use crate::giao_dien::chu_de::{CHU, CHU_PHU, NEN_TAB, NEN_TAB_CHON, VIEN_NHAT, VIEN_TAB_CHON, XANH_LA};
use crate::giao_dien::dinh_dang::so_nguyen;
use crate::giao_dien::widget::{nut, nut_mau};

use super::{phan_tram_nac, ten_loc, ManTach, NAC_ANH, Viec, XANH_NUT};
use super::bang_trang::{BangTrang, Loc, Sap};

impl ManTach {
    pub(super) fn thanh_cong_cu(&mut self, ui: &mut egui::Ui, cfg: &CauHinh, viec: &mut Vec<Viec>) {
        let Some(b) = &self.bang else { return };
        let ds = self.chon.theo_thu_tu(&self.thu_tu);
        let dem = match self.ho_so_loc {
            Some(h) => b.dem_ho_so(h),
            None => b.tong,
        };
        let thanh = egui::Frame::new().fill(NEN_TAB).inner_margin(Margin { left: 0, right: 8, top: 0, bottom: 0 }).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().interact_size.y = 22.0;
            ui.spacing_mut().button_padding.x = 6.0;
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.horizontal(|ui| {
                ui.set_height(30.0);
                ui.spacing_mut().item_spacing.x = 0.0;
                // Bộ lọc: 5 mục gom vào 1 tab thả xuống (mang tên mục đang chọn); Điểm cắt là tab riêng
                let muc = self.loc_menu;
                let r = tab_loc(ui, &format!("{} ({})", ten_loc(muc), so_nguyen(dem.theo_loc(muc) as usize)), self.loc != Loc::DiemCat, true);
                if r.clicked() && self.loc == Loc::DiemCat {
                    viec.push(Viec::DatLoc(muc));
                }
                egui::Popup::menu(&r).show(|ui| {
                    for (i, (l, icon)) in [(Loc::TatCa, BieuTuong::ChongTrang), (Loc::Index, BieuTuong::MaVach), (Loc::Trang, BieuTuong::TrangTrong), (Loc::NghiTrang, BieuTuong::TrangHoi), (Loc::NghiXoay, BieuTuong::XoayMenu)].into_iter().enumerate() {
                        if i == 3 {
                            ui.separator();
                        }
                        if muc_menu_icon(ui, icon, format!("{} ({})", ten_loc(l), so_nguyen(dem.theo_loc(l) as usize)), muc == l, RONG_MENU_LOC).clicked() {
                            viec.push(Viec::DatLoc(l));
                            ui.close();
                        }
                    }
                });
                let cat = tab_loc(ui, &format!("Điểm cắt ({})", so_nguyen(dem.split as usize)), self.loc == Loc::DiemCat, false).on_hover_text("Các trang Split (S) · bấm lại để về bộ lọc trước");
                if cat.clicked() {
                    viec.push(Viec::DatLoc(if self.loc == Loc::DiemCat { muc } else { Loc::DiemCat }));
                }
                // Ngay sau tab Điểm cắt: nhóm gắn nhãn (S│I│B) và nhóm sửa (Hoàn tác│Làm lại│Xoá trang)
                ui.add_space(4.0);
                ngan(ui);
                ui.add_space(4.0);
                let co_chon = !ds.is_empty();
                let co_noi_dung = ds.iter().any(|&k| matches!(b.trang[k as usize].nhan(), Nhan::NoiDung | Nhan::Split));
                let trang_thai = |n: Nhan| {
                    let co = ds.iter().filter(|&&k| b.trang[k as usize].nhan() == n).count();
                    (co_chon && co == ds.len(), co > 0 && co < ds.len())
                };
                nhom_nut(ui, |ui| {
                    if nut_nhom(ui, NoiDungNut::Chu("S", Some(MAU_S)), trang_thai(Nhan::Split), co_noi_dung, "Split — văn bản mới bắt đầu từ trang này, trang được giữ (S, bấm lại để huỷ)").clicked() {
                        viec.push(Viec::Gan(Nhan::Split));
                    }
                    ngan_nho(ui);
                    if nut_nhom(ui, NoiDungNut::Chu("I", None), trang_thai(Nhan::Index), co_chon, "Index — tờ mã vạch, điểm cắt và bị bỏ khi tách (I, bấm lại để huỷ) · C bỏ mọi nhãn").clicked() {
                        viec.push(if self.loc == Loc::NghiTrang { Viec::DuyetNghiTrang(Nhan::Index) } else { Viec::Gan(Nhan::Index) });
                    }
                    ngan_nho(ui);
                    if nut_nhom(ui, NoiDungNut::Chu("B", None), trang_thai(Nhan::Trang), co_chon, "Trắng — trang trắng/bìa, bỏ khi tách (B, bấm lại để huỷ) · C bỏ mọi nhãn").clicked() {
                        viec.push(if self.loc == Loc::NghiTrang { Viec::DuyetNghiTrang(Nhan::Trang) } else { Viec::Gan(Nhan::Trang) });
                    }
                });
                ui.add_space(8.0);
                nhom_nut(ui, |ui| {
                    let nhom = self.nhom();
                    let ten = ten_loc(self.loc);
                    for (bt, lam_lai, phim) in [(BieuTuong::HoanTac, false, "Ctrl+Z"), (BieuTuong::LamLai, true, "Ctrl+Y")] {
                        let buoc = b.buoc_ke(nhom, lam_lai);
                        let goi_y = match buoc {
                            Some(m) => format!("{} trong nhóm {ten}: {m} ({phim})", if lam_lai { "Làm lại" } else { "Hoàn tác" }),
                            None => format!("Nhóm {ten}: không còn thao tác để {} ({phim})", if lam_lai { "làm lại" } else { "hoàn tác" }),
                        };
                        if nut_nhom(ui, NoiDungNut::Icon(bt), (false, false), buoc.is_some(), &goi_y).clicked() {
                            viec.push(if lam_lai { Viec::LamLai } else { Viec::HoanTac });
                        }
                        ngan_nho(ui);
                    }
                    if nut_nhom(ui, NoiDungNut::Icon(BieuTuong::ThungRac), (false, false), co_chon, "Xoá khỏi lưới: trang đang chọn thành nội dung và ẩn đi; vẫn có trong file tách (Del) · Ctrl+Z hoàn tác").clicked() {
                        viec.push(Viec::Xoa);
                    }
                });
                // Dồn phải: xoay · cỡ ảnh · sắp xếp
                ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    let ten_sap = match self.sap {
                        Sap::ThuTu => "Sắp xếp",
                        Sap::DungLuongTang => "Nhỏ → lớn",
                        Sap::DungLuongGiam => "Lớn → nhỏ",
                    };
                    let r = ui.add(nut_phang((atom(BieuTuong::SapXep, 15.0), ten_sap, atom(BieuTuong::ChevronXuong, 11.0)), false)).on_hover_text("Sắp xếp");
                    egui::Popup::menu(&r).show(|ui| {
                        for (s, icon, ten) in [(Sap::ThuTu, BieuTuong::DanhSachSo, "Thứ tự trang"), (Sap::DungLuongTang, BieuTuong::TangDan, "Dung lượng: nhỏ → lớn"), (Sap::DungLuongGiam, BieuTuong::GiamDan, "Dung lượng: lớn → nhỏ")] {
                            if muc_menu_icon(ui, icon, ten, self.sap == s, 200.0).clicked() {
                                viec.push(Viec::DatSap(s));
                                ui.close();
                            }
                        }
                    });
                    ngan(ui);
                    nut_thu_phong(ui, phan_tram_nac(cfg.co_anh_hs), cfg.co_anh_hs > 0, (cfg.co_anh_hs as usize) < NAC_ANH.len() - 1, "ảnh", viec, Viec::CoAnh(-1), Viec::CoAnh(1));
                    ngan(ui);
                    nut_xoay(ui, co_chon, viec);
                });
            });
        });
        ui.painter().hline(thanh.response.rect.x_range(), thanh.response.rect.bottom() - 0.5, Stroke::new(1.0, VIEN_NHAT));
        self.thanh_hoi(ui, &ds, viec);
    }

    /// Thanh hỏi duyệt trong bộ lọc Nghi trắng / Nghi xoay (dưới thanh công cụ lưới).
    pub(super) fn thanh_hoi(&self, ui: &mut egui::Ui, ds: &[u32], viec: &mut Vec<Viec>) {
        if let Some(b) = &self.bang {
            Self::thanh_hoi_cua(ui, b, &self.ten_hien, self.loc, ds, self.nhan_duyet_cua(self.chon.tieu_diem), false, viec);
        }
    }

    /// Nhãn đang chọn để duyệt trang Nghi trắng `k` (I / C / S / B chọn, Enter áp); chưa chọn = Trắng.
    pub(super) fn nhan_duyet_cua(&self, k: Option<u32>) -> Nhan {
        match (self.chon_nghi, k) {
            (Some((kc, n)), Some(k)) if kc == k => n,
            _ => Nhan::Trang,
        }
    }

    /// Thanh hỏi duyệt dùng chung cho lưới và hộp phóng to (`trong_hop`: căn giữa, không nhắc tên trang vì tiêu đề đã có).
    /// Nghi trắng: nút nhãn chỉ chọn (nút đang chọn màu xanh), *Xong / Enter* mới áp và sang trang nghi kế.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn thanh_hoi_cua(ui: &mut egui::Ui, b: &BangTrang, ten_hien: &[String], loc: Loc, ds: &[u32], nhan_chon: Nhan, trong_hop: bool, viec: &mut Vec<Viec>) {
        let ten = |k: u32| {
            let t = &b.trang[k as usize];
            format!("{}.{}", ten_hien[t.ho_so as usize], t.so)
        };
        let (co, nen): (Vec<u32>, Color32) = match loc {
            Loc::NghiTrang => (ds.iter().copied().filter(|&k| b.trang[k as usize].nghi_trang()).collect(), Color32::from_rgb(0xFF, 0xF4, 0xCC)),
            Loc::NghiXoay => (ds.iter().copied().filter(|&k| b.trang[k as usize].nghi_xoay().is_some()).collect(), Color32::from_rgb(0xFD, 0xEB, 0xD8)),
            // Nhóm thường: thanh xác nhận chỉ có trong hộp phóng to (lưới vẫn áp ngay)
            _ if trong_hop => (ds.to_vec(), Color32::from_rgb(0xEA, 0xF2, 0xFC)),
            _ => return,
        };
        if co.is_empty() {
            return;
        }
        // Nền trải hết bề ngang; nội dung căn giữa theo bề rộng hàng đo ở khung hình trước (egui không biết trước bề rộng)
        let id = ui.scope_id().with("thanh_hoi_rong");
        let rong_truoc: Option<f32> = ui.data(|d| d.get_temp(id));
        egui::Frame::new().fill(nen).inner_margin(Margin::symmetric(8, 4)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                if let Some(w) = rong_truoc {
                    ui.add_space(((ui.available_width() - w) / 2.0).max(0.0));
                }
                let x0 = ui.cursor().left();
                match loc {
                Loc::NghiTrang => {
                    let chu = if trong_hop || co.len() == 1 { format!("Trang {} gán nhãn:", ten(co[0])) } else { format!("{} trang gán nhãn:", co.len()) };
                    ui.label(chu);
                    for (n, chu) in [(Nhan::Trang, "Trắng (B)"), (Nhan::NoiDung, "Nội dung (C)"), (Nhan::Index, "Index (I)"), (Nhan::Split, "Split (S)")] {
                        let r = if n == nhan_chon { ui.add(nut_mau(chu, XANH_LA)) } else { ui.add(nut(chu)) };
                        if r.on_hover_text("Chọn nhãn thật của trang, rồi Xong / Enter").clicked() {
                            viec.push(Viec::ChonNghi(n));
                        }
                    }
                    if ui.add(nut("Xong (Enter)")).on_hover_text("Áp nhãn đang chọn, bỏ cờ nghi, sang trang nghi kế").clicked() {
                        viec.push(Viec::DuyetNghiTrang(nhan_chon));
                    }
                    ui.label(RichText::new(format!("còn {} trang", so_nguyen(b.tong.nghi_trang as usize))).color(CHU_PHU));
                }
                Loc::NghiXoay => {
                    let da_chinh = co.iter().all(|&k| b.trang[k as usize].da_chinh());
                    let chu = if trong_hop || co.len() == 1 {
                        format!("Trang {} xoay {}°:", ten(co[0]), b.trang[co[0] as usize].nghi_xoay().unwrap_or(0))
                    } else {
                        format!("{} trang xoay:", co.len())
                    };
                    ui.label(chu);
                    let (n1, n2) = if da_chinh { (nut("1. Xoay thử"), nut_mau("2. Đúng rồi, tiếp (Enter)", XANH_LA)) } else { (nut_mau("1. Xoay thử (Enter)", XANH_LA), nut("2. Đúng rồi, tiếp")) };
                    if ui.add(n1).clicked() {
                        viec.push(Viec::XoayDeXuat);
                    }
                    ui.label("→");
                    if ui.add(n2).clicked() {
                        viec.push(Viec::XacNhanXoay);
                    }
                    ui.label(RichText::new(format!("R xoay tay · C về như cũ · còn {} trang", so_nguyen(b.tong.nghi_xoay as usize))).color(CHU_PHU));
                }
                _ => {
                    // Hộp phóng to, nhóm Tất cả / Index / Trắng / Điểm cắt: chọn nhãn rồi Xong / Enter mới áp
                    ui.label(format!("Trang {} gán nhãn:", ten(co[0])));
                    for (n, chu) in [(Nhan::Trang, "Trắng (B)"), (Nhan::NoiDung, "Nội dung (C)"), (Nhan::Index, "Index (I)"), (Nhan::Split, "Split (S)")] {
                        let r = if n == nhan_chon { ui.add(nut_mau(chu, XANH_LA)) } else { ui.add(nut(chu)) };
                        if r.on_hover_text("Chọn nhãn của trang, rồi Xong / Enter").clicked() {
                            viec.push(Viec::ChonNghi(n));
                        }
                    }
                    if ui.add(nut("Xong (Enter)")).on_hover_text("Áp nhãn đang chọn, sang trang kế").clicked() {
                        viec.push(Viec::ApNhanHop(nhan_chon));
                    }
                }
                }
                let rong = ui.min_rect().right() - x0;
                if rong_truoc.is_none_or(|w| (w - rong).abs() > 0.5) {
                    ui.data_mut(|d| d.insert_temp(id, rong));
                    ui.ctx().request_repaint();
                }
            });
        });
    }
}

/// Vạch đứng ngăn nhóm nút trên thanh công cụ.
pub(super) fn ngan(ui: &mut egui::Ui) {
    let (r, _) = ui.allocate_exact_size(egui::vec2(9.0, 18.0), Sense::hover());
    ui.painter().vline(r.center().x, r.y_range(), Stroke::new(1.0, VIEN_NHAT));
}

/// Nút nhỏ có viền (`.nut.nho`): S / I / B / Xoá trang.
pub(super) fn nut_nho(chu: impl Into<egui::WidgetText>) -> egui::Button<'static> {
    egui::Button::new(chu).min_size(egui::vec2(24.0, 22.0))
}

/// Tab lọc phẳng trên thanh công cụ: đang chọn = nền xanh nhạt + gạch dưới 2 px + chữ đậm; `mui` = có ▾ (mở menu).
pub(super) fn tab_loc(ui: &mut egui::Ui, chu: &str, chon: bool, mui: bool) -> egui::Response {
    let font = if chon { egui::FontId::new(13.0, egui::FontFamily::Name(crate::giao_dien::chu_de::HO_FONT_DAM.into())) } else { egui::FontId::proportional(13.0) };
    let rong_chu = ui.fonts_mut(|f| f.layout_no_wrap(chu.to_owned(), font.clone(), CHU).size().x);
    let rong = if mui { (rong_chu + 40.0).max(128.0) } else { rong_chu + 20.0 };
    let (r, ph) = ui.allocate_exact_size(egui::vec2(rong, ui.available_height()), Sense::click());
    ph.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, chon, chu));
    if chon {
        ui.painter().rect_filled(r, 0.0, NEN_TAB_CHON);
        ui.painter().hline(r.x_range(), r.bottom() - 1.0, Stroke::new(2.0, VIEN_TAB_CHON));
    } else if ph.hovered() {
        ui.painter().rect_filled(r, 0.0, crate::giao_dien::chu_de::NUT_HOVER);
    }
    let x_chu = if mui { r.left() + 14.0 } else { r.left() + 10.0 };
    ui.painter().text(egui::pos2(x_chu, r.center().y), egui::Align2::LEFT_CENTER, chu, font, CHU);
    if mui {
        bieu_tuong::ve(ui.painter(), Rect::from_center_size(egui::pos2(r.right() - 16.0, r.center().y), egui::vec2(11.0, 11.0)), BieuTuong::ChevronXuong, CHU_PHU);
    }
    ph
}

/// Rộng menu lọc "Tất cả ▾".
pub(super) const RONG_MENU_LOC: f32 = 156.0;
/// Chữ nút S (cam nâu như prototype).
pub(super) const MAU_S: Color32 = Color32::from_rgb(0xB8, 0x5F, 0x00);
/// Nền nhóm nút cùng loại trên thanh công cụ (xanh xám nhạt) và nền khi rê chuột.
pub(super) const NEN_NHOM_NUT: Color32 = Color32::from_rgb(0xED, 0xF1, 0xF6);
pub(super) const NEN_NHOM_HOVER: Color32 = Color32::from_rgb(0xD9, 0xE4, 0xF1);

/// Nội dung 1 nút trong nhóm: chữ đậm (màu riêng nếu có) hoặc icon nét mảnh.
pub(super) enum NoiDungNut {
    Chu(&'static str, Option<Color32>),
    Icon(BieuTuong),
}

/// Nhóm nút cùng loại: nền #EDF1F6 bo 4, nút không viền sát nhau.
pub(super) fn nhom_nut(ui: &mut egui::Ui, f: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new().fill(NEN_NHOM_NUT).corner_radius(4).inner_margin(Margin::symmetric(2, 1)).show(ui, |ui| {
        ui.spacing_mut().item_spacing.x = 1.0;
        ui.horizontal(f);
    });
}

/// Vạch ngăn mảnh giữa các nút trong nhóm.
pub(super) fn ngan_nho(ui: &mut egui::Ui) {
    let (r, _) = ui.allocate_exact_size(egui::vec2(5.0, 14.0), Sense::hover());
    ui.painter().vline(r.center().x, r.y_range(), Stroke::new(1.0, Color32::from_rgb(0xC9, 0xD2, 0xDD)));
}

/// Nút 26 × 20 trong nhóm. `(het, mot_phan)`: mọi trang chọn mang nhãn này = nền xanh đậm chữ trắng; chỉ một phần = viền
/// xanh trong. Vô hiệu thì mờ; tooltip hiện cả khi vô hiệu.
pub(super) fn nut_nhom(ui: &mut egui::Ui, nd: NoiDungNut, (het, mot_phan): (bool, bool), bat: bool, goi_y: &str) -> egui::Response {
    let (r, ph) = ui.allocate_exact_size(egui::vec2(26.0, 20.0), if bat { Sense::click() } else { Sense::hover() });
    let ten = match &nd {
        NoiDungNut::Chu(c, _) => c.to_string(),
        NoiDungNut::Icon(_) => goi_y.split([' ', '(']).next().unwrap_or_default().to_string(),
    };
    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, bat, &ten));
    let mo = if bat { 1.0 } else { 0.4 };
    let p = ui.painter();
    if bat && het {
        p.rect_filled(r, 3.0, XANH_NUT);
    } else if bat && mot_phan {
        p.rect(r, 3.0, Color32::WHITE, Stroke::new(2.0, XANH_NUT), StrokeKind::Inside);
    } else if bat && ph.hovered() {
        p.rect_filled(r, 3.0, NEN_NHOM_HOVER);
    }
    match nd {
        NoiDungNut::Chu(c, mau) => {
            let mau = if bat && het { Color32::WHITE } else if bat && mot_phan { XANH_NUT } else { mau.unwrap_or(CHU) };
            p.text(r.center(), egui::Align2::CENTER_CENTER, c, egui::FontId::new(12.0, egui::FontFamily::Name(crate::giao_dien::chu_de::HO_FONT_DAM.into())), mau.gamma_multiply(mo));
        }
        NoiDungNut::Icon(bt) => bieu_tuong::ve(p, Rect::from_center_size(r.center(), egui::vec2(16.0, 16.0)), bt, Color32::from_gray(0x2B).gamma_multiply(mo)),
    }
    if bat && ph.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    ph.on_hover_text(goi_y)
}

/// Thu nhỏ · % · phóng to (trong layout phải → trái: + nằm trước). `vat` = "ảnh" hoặc "" cho tooltip.
#[allow(clippy::too_many_arguments)]
pub(super) fn nut_thu_phong(ui: &mut egui::Ui, phan_tram: u32, nho_duoc: bool, lon_duoc: bool, vat: &str, viec: &mut Vec<Viec>, nho: Viec, lon: Viec) {
    let vat = if vat.is_empty() { String::new() } else { format!(" {vat}") };
    if ui.add_enabled(lon_duoc, nut_phang(atom(BieuTuong::KinhCong, 15.0), false)).on_hover_text(format!("Phóng to{vat} (Ctrl + cuộn lên) · tối đa 250 % như khi bấm vào từng trang")).clicked() {
        viec.push(lon);
    }
    ui.add_sized(egui::vec2(38.0, 22.0), egui::Label::new(RichText::new(format!("{phan_tram}%")).size(12.0).color(CHU_PHU)));
    if ui.add_enabled(nho_duoc, nut_phang(atom(BieuTuong::KinhTru, 15.0), false)).on_hover_text(format!("Thu nhỏ{vat} (Ctrl + cuộn xuống)")).clicked() {
        viec.push(nho);
    }
}

/// Xoay phải 90° / 180° các trang đang chọn (trong layout phải → trái: 180 nằm sau 90).
pub(super) fn nut_xoay(ui: &mut egui::Ui, co_chon: bool, viec: &mut Vec<Viec>) {
    if ui.add_enabled(co_chon, nut_phang((atom(BieuTuong::Xoay180, 14.0), RichText::new("180").size(10.0)), false)).on_hover_text("Xoay 180° các trang đang chọn (Shift+R)").on_disabled_hover_text("Chọn trang trước (Shift+R)").clicked() {
        viec.push(Viec::Xoay(180));
    }
    if ui.add_enabled(co_chon, nut_phang(atom(BieuTuong::XoayPhai, 15.0), false)).on_hover_text("Xoay phải 90° các trang đang chọn (R) — chỉ áp khi tách, không sửa file gốc").on_disabled_hover_text("Chọn trang trước (R)").clicked() {
        viec.push(Viec::Xoay(90));
    }
}

/// Viền nét đứt quanh hình chữ nhật.
pub(super) fn ve_net_dut(painter: &egui::Painter, r: Rect, net: Stroke, dai: f32) {
    let diem = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()];
    painter.extend(egui::Shape::dashed_line(&diem, net, dai, dai * 0.75));
}
