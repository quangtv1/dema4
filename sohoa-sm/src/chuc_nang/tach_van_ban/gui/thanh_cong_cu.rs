//! Thanh công cụ lưới, thanh hỏi duyệt Nghi trắng / Nghi xoay và các nút nhỏ trên thanh.

use eframe::egui::{self, Align, Color32, Margin, Rect, RichText, Sense, Stroke, StrokeKind};

use crate::chuc_nang::tach_van_ban::core::nhan::Nhan;
use crate::chung::cau_hinh::CauHinh;
use crate::giao_dien::bieu_tuong::{self, atom, muc_menu_icon, nut_phang, BieuTuong};
use crate::giao_dien::chu_de::{self, CHU, CHU_PHU, NEN_TAB, VIEN_NHAT, XANH_LA};
use crate::giao_dien::tab_loc::{menu_loc, tab_loc, MucLoc};
use crate::giao_dien::thanh_hoi::{thanh_hoi, NEN_HOI_NGHI_TRANG, NEN_HOI_NGHI_XOAY, NEN_HOI_XAC_NHAN};
use crate::giao_dien::dinh_dang::so_nguyen;
use crate::giao_dien::widget::{nut, nut_mau};

use super::{phan_tram_nac, ten_loc, ManTach, NAC_ANH, Viec, XANH_NUT};
use super::bang_trang::{BangTrang, HienThiTrang, Loc, Sap, SoLoai};

impl ManTach {
    pub(super) fn thanh_cong_cu(&mut self, ui: &mut egui::Ui, cfg: &CauHinh, viec: &mut Vec<Viec>) {
        let Some(b) = &self.bang else { return };
        let ds = self.chon.theo_thu_tu(&self.thu_tu);
        let dem = match self.ho_so_loc {
            Some(h) => b.dem_ho_so(h),
            None => b.tong,
        };
        let bk = crate::giao_dien::bang_kieu::bang(ui.ctx());
        let mut neo_cat = None;
        let thanh = egui::Frame::new().fill(if bk.la_red_hat { bk.tam } else { NEN_TAB }).inner_margin(Margin { left: 0, right: 8, top: 0, bottom: 0 }).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().interact_size.y = chu_de::khung(22.0);
            ui.spacing_mut().button_padding.x = 6.0;
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.horizontal(|ui| {
                ui.set_height(chu_de::khung(if bk.la_red_hat { super::kieu_red_hat::CAO_TIEU_DE } else { 30.0 }));
                ui.spacing_mut().item_spacing.x = 0.0;
                // Bộ lọc: 6 mục gom vào 1 tab thả xuống (mang tên mục đang chọn); Điểm cắt là tab riêng
                let muc = self.loc_menu;
                let r = tab_loc(ui, &format!("{} ({})", ten_loc(muc), so_nguyen(dem.theo_loc(muc) as usize)), self.loc != Loc::DiemCat, true);
                if r.clicked() && self.loc == Loc::DiemCat {
                    viec.push(Viec::DatLoc(muc));
                }
                let nhom = [(Loc::TatCa, BieuTuong::ChongTrang), (Loc::Index, BieuTuong::MaVach), (Loc::Trang, BieuTuong::TrangTrong), (Loc::NghiTrang, BieuTuong::TrangHoi), (Loc::NghiXoay, BieuTuong::XoayMenu), (Loc::NghiTach, BieuTuong::CatHoi)];
                let muc_loc: Vec<MucLoc> = nhom
                    .iter()
                    .enumerate()
                    .map(|(i, &(l, icon))| MucLoc { icon, chu: format!("{} ({})", ten_loc(l), so_nguyen(dem.theo_loc(l) as usize)), dang_chon: muc == l, ngan_truoc: i == 3 })
                    .collect();
                if let Some(i) = menu_loc(&r, &muc_loc) {
                    viec.push(Viec::DatLoc(nhom[i].0));
                }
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
                ui.add_space(8.0);
                neo_cat = Some(super::cat_nang_cao::nut_cat_nang_cao(ui, b.cat().chip().len(), self.o_chip.mo, viec));
                // Dồn phải: xoay · cỡ ảnh · sắp xếp
                ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    let ten_sap = match self.sap {
                        Sap::ThuTu => "Sắp xếp",
                        Sap::LatVanBan => "Lát văn bản",
                        Sap::DungLuongTang => "Nhỏ → lớn",
                        Sap::DungLuongGiam => "Lớn → nhỏ",
                    };
                    let r = ui.scope(|ui| {
                        // Red Hat: icon cách chữ 8 px (mặc định 4)
                        if bk.la_red_hat {
                            ui.spacing_mut().icon_spacing = 8.0;
                        }
                        ui.add(nut_phang((atom(BieuTuong::SapXep, 15.0), ten_sap, atom(BieuTuong::ChevronXuong, 11.0)), self.sap != Sap::ThuTu || self.an.co_an())).on_hover_text("Sắp xếp · Hiển thị")
                    })
                    .inner;
                    egui::Popup::menu(&r).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| menu_sap_xep(ui, self.sap, self.an, dem, viec));
                    let chu_an = self.an.chu_dem(dem);
                    if !chu_an.is_empty() {
                        ui.label(RichText::new(chu_an).size(chu_de::co(12.0)).color(CHU_PHU)).on_hover_text("Chỉ ẩn trên lưới, vẫn tính khi tách");
                    }
                    ngan(ui);
                    nut_thu_phong(ui, phan_tram_nac(cfg.co_anh_hs), cfg.co_anh_hs > 0, (cfg.co_anh_hs as usize) < NAC_ANH.len() - 1, "ảnh", viec, Viec::CoAnh(-1), Viec::CoAnh(1));
                    ngan(ui);
                    nut_xoay(ui, co_chon, viec);
                });
            });
        });
        ui.painter().hline(thanh.response.rect.x_range(), thanh.response.rect.bottom() - 0.5, Stroke::new(1.0, bk.vien_nhat));
        self.o_chip.neo = neo_cat;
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
            // Nghi cắt chọn sẵn Điểm cắt, Nghi trắng chọn sẵn Trắng
            _ if self.loc == Loc::NghiTach => Nhan::Split,
            _ => Nhan::Trang,
        }
    }

    /// Thanh hỏi duyệt dùng chung cho lưới và hộp phóng to (`trong_hop`: căn giữa, không nhắc tên trang vì tiêu đề đã có).
    /// Nghi trắng: nút nhãn chỉ chọn (nút đang chọn màu xanh), *Xong / Enter* mới áp và sang trang nghi kế.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn thanh_hoi_cua(ui: &mut egui::Ui, b: &BangTrang, ten_hien: &[String], loc: Loc, ds: &[u32], nhan_chon: Nhan, trong_hop: bool, viec: &mut Vec<Viec>) {
        let ten = |k: u32| {
            let t = &b.trang[k as usize];
            format!("{}.{}", ten_hien[t.ho_so as usize], b.vi_tri_trang(k))
        };
        let (co, nen): (Vec<u32>, Color32) = match loc {
            Loc::NghiTrang => (ds.iter().copied().filter(|&k| b.trang[k as usize].nghi_trang()).collect(), NEN_HOI_NGHI_TRANG),
            Loc::NghiXoay => (ds.iter().copied().filter(|&k| b.trang[k as usize].nghi_xoay().is_some()).collect(), NEN_HOI_NGHI_XOAY),
            Loc::NghiTach => (ds.iter().copied().filter(|&k| b.trang[k as usize].nghi_tach()).collect(), NEN_HOI_NGHI_XOAY),
            // Nhóm thường: thanh xác nhận chỉ có trong hộp phóng to (lưới vẫn áp ngay)
            _ if trong_hop => (ds.to_vec(), NEN_HOI_XAC_NHAN),
            _ => return,
        };
        if co.is_empty() {
            return;
        }
        thanh_hoi(ui, nen, |ui| {
                match loc {
                Loc::NghiTrang => {
                    let chu = if trong_hop || co.len() == 1 { format!("Trang {} gán nhãn:", ten(co[0])) } else { format!("{} trang gán nhãn:", co.len()) };
                    ui.label(chu);
                    for (n, chu) in [(Nhan::NoiDung, "Nội dung (C)"), (Nhan::Trang, "Trắng (B)"), (Nhan::Index, "Index (I)"), (Nhan::Split, "Split (S)")] {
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
                // Nghi cắt (lưới và hộp phóng to): trang vẫn chỉ là Nội dung / Trắng / Index, Điểm cắt = Nội dung có cắt.
                // Chọn sẵn Điểm cắt, S / Cách đổi qua lại với Nội dung, Enter / Xong mới áp cho các trang đang chọn
                Loc::NghiTach => {
                    ui.label(if trong_hop || co.len() == 1 { format!("Trang {} gán nhãn:", ten(co[0])) } else { format!("{} trang gán nhãn:", co.len()) });
                    for (n, chu) in [(Nhan::Split, "Điểm cắt (S / Cách)"), (Nhan::NoiDung, "Nội dung (C)"), (Nhan::Trang, "Trắng (B)"), (Nhan::Index, "Index (I)")] {
                        let r = if n == nhan_chon { ui.add(nut_mau(chu, XANH_LA)) } else { ui.add(nut(chu)) };
                        if r.on_hover_text("Chọn nhãn của trang, rồi Xong / Enter. S / Cách: bật tắt Điểm cắt").clicked() {
                            viec.push(Viec::ChonNghi(n));
                        }
                    }
                    if ui.add(nut("Xong (Enter)")).on_hover_text("Áp nhãn đang chọn, sang trang nghi cắt kế").clicked() {
                        viec.push(Viec::Gan(nhan_chon));
                    }
                    ui.label(RichText::new(format!("còn {} trang", so_nguyen(b.tong.nghi_tach as usize))).color(CHU_PHU));
                }
                _ => {
                    // Hộp phóng to, nhóm Tất cả / Index / Trắng / Điểm cắt: chọn nhãn rồi Xong / Enter mới áp
                    ui.label(format!("Trang {} gán nhãn:", ten(co[0])));
                    for (n, chu) in [(Nhan::NoiDung, "Nội dung (C)"), (Nhan::Trang, "Trắng (B)"), (Nhan::Index, "Index (I)"), (Nhan::Split, "Split (S)")] {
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
        });
    }
}

/// Vạch đứng ngăn nhóm nút trên thanh công cụ.
pub(super) fn ngan(ui: &mut egui::Ui) {
    let (r, _) = ui.allocate_exact_size(egui::vec2(9.0, chu_de::khung(18.0)), Sense::hover());
    ui.painter().vline(r.center().x, r.y_range(), Stroke::new(1.0, VIEN_NHAT));
}

/// Nút nhỏ có viền (`.nut.nho`): S / I / B / Xoá trang.
pub(super) fn nut_nho(chu: impl Into<egui::WidgetText>) -> egui::Button<'static> {
    egui::Button::new(chu).min_size(egui::vec2(chu_de::khung(24.0), chu_de::khung(22.0)))
}

/// Chữ nút S (cam nâu như prototype).
pub(super) const MAU_S: Color32 = super::XANH_CAT;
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
    let bo = if crate::giao_dien::bang_kieu::bang(ui.ctx()).la_red_hat { 255 } else { 4 };
    egui::Frame::new().fill(NEN_NHOM_NUT).corner_radius(bo).inner_margin(Margin::symmetric(2, 1)).show(ui, |ui| {
        ui.spacing_mut().item_spacing.x = 1.0;
        ui.horizontal(f);
    });
}

/// Vạch ngăn mảnh giữa các nút trong nhóm.
pub(super) fn ngan_nho(ui: &mut egui::Ui) {
    let (r, _) = ui.allocate_exact_size(egui::vec2(5.0, chu_de::khung(14.0)), Sense::hover());
    ui.painter().vline(r.center().x, r.y_range(), Stroke::new(1.0, Color32::from_rgb(0xC9, 0xD2, 0xDD)));
}

/// Nút 26 × 20 trong nhóm. `(het, mot_phan)`: mọi trang chọn mang nhãn này = nền xanh đậm chữ trắng; chỉ một phần = viền
/// xanh trong. Vô hiệu thì mờ; tooltip hiện cả khi vô hiệu.
pub(super) fn nut_nhom(ui: &mut egui::Ui, nd: NoiDungNut, (het, mot_phan): (bool, bool), bat: bool, goi_y: &str) -> egui::Response {
    let (r, ph) = ui.allocate_exact_size(egui::vec2(chu_de::khung(26.0), chu_de::khung(20.0)), if bat { Sense::click() } else { Sense::hover() });
    let ten = match &nd {
        NoiDungNut::Chu(c, _) => c.to_string(),
        NoiDungNut::Icon(_) => goi_y.split([' ', '(']).next().unwrap_or_default().to_string(),
    };
    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, bat, &ten));
    let mo = if bat { 1.0 } else { 0.4 };
    let bo = if crate::giao_dien::bang_kieu::bang(ui.ctx()).la_red_hat { r.height() / 2.0 } else { 3.0 };
    let p = ui.painter();
    if bat && het {
        p.rect_filled(r, bo, XANH_NUT);
    } else if bat && mot_phan {
        p.rect(r, bo, Color32::WHITE, Stroke::new(2.0, XANH_NUT), StrokeKind::Inside);
    } else if bat && ph.hovered() {
        p.rect_filled(r, bo, NEN_NHOM_HOVER);
    }
    match nd {
        NoiDungNut::Chu(c, mau) => {
            let mau = if bat && het { Color32::WHITE } else if bat && mot_phan { XANH_NUT } else { mau.unwrap_or(CHU) };
            p.text(r.center(), egui::Align2::CENTER_CENTER, c, egui::FontId::proportional(chu_de::co(12.0)), mau.gamma_multiply(mo));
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
    ui.add_sized(egui::vec2(chu_de::khung(38.0), chu_de::khung(22.0)), egui::Label::new(RichText::new(format!("{phan_tram}%")).size(chu_de::co(12.0)).color(CHU_PHU)));
    if ui.add_enabled(nho_duoc, nut_phang(atom(BieuTuong::KinhTru, 15.0), false)).on_hover_text(format!("Thu nhỏ{vat} (Ctrl + cuộn xuống)")).clicked() {
        viec.push(nho);
    }
}

/// Xoay phải 90° / 180° các trang đang chọn (trong layout phải → trái: 180 nằm sau 90).
pub(super) fn nut_xoay(ui: &mut egui::Ui, co_chon: bool, viec: &mut Vec<Viec>) {
    if ui.add_enabled(co_chon, nut_phang((atom(BieuTuong::Xoay180, 14.0), RichText::new("180").size(chu_de::co(10.0))), false)).on_hover_text("Xoay 180° các trang đang chọn (Shift+R)").on_disabled_hover_text("Chọn trang trước (Shift+R)").clicked() {
        viec.push(Viec::Xoay(180));
    }
    if ui.add_enabled(co_chon, nut_phang(atom(BieuTuong::XoayPhai, 15.0), false)).on_hover_text("Xoay phải 90° các trang đang chọn (R) — chỉ áp khi tách, không sửa file gốc").on_disabled_hover_text("Chọn trang trước (R)").clicked() {
        viec.push(Viec::Xoay(90));
    }
}

/// Rộng menu Sắp xếp và cao mỗi dòng (kiểu PatternFly).
const RONG_MENU_SAP: f32 = 210.0;
const CAO_DONG_AN: f32 = 32.0;
/// Ô tick PatternFly: viền xám, bật = nền xanh #0066cc + ✓ trắng.
const VIEN_O_AN: Color32 = Color32::from_rgb(0x8A, 0x8D, 0x90);
const NEN_O_AN: Color32 = Color32::from_rgb(0x00, 0x66, 0xCC);

/// Menu Sắp xếp: chọn cách sắp (chọn xong đóng menu), rồi 3 ô tick Hiển thị (đổi ngay, menu giữ mở).
/// `dem` = số đếm phạm vi đang xem, cho số trang từng loại ở mép phải.
fn menu_sap_xep(ui: &mut egui::Ui, sap: Sap, an: HienThiTrang, dem: super::bang_trang::Dem, viec: &mut Vec<Viec>) {
    ui.set_width(RONG_MENU_SAP);
    let muc = [(Sap::ThuTu, BieuTuong::DanhSachSo, "Thứ tự trang"), (Sap::LatVanBan, BieuTuong::Luoi, "Lát văn bản"), (Sap::DungLuongTang, BieuTuong::TangDan, "Dung lượng: nhỏ → lớn"), (Sap::DungLuongGiam, BieuTuong::GiamDan, "Dung lượng: lớn → nhỏ")];
    for (i, (s, icon, ten)) in muc.into_iter().enumerate() {
        if i == 2 {
            ui.separator();
        }
        let r = muc_menu_icon(ui, icon, ten, sap == s, RONG_MENU_SAP);
        let r = if s == Sap::LatVanBan { r.on_hover_text("Mỗi văn bản một khối có nhãn — chỉ ở bộ lọc Tất cả") } else { r };
        if r.clicked() {
            viec.push(Viec::DatSap(s));
            ui.close();
        }
    }
    ui.separator();
    ui.add_space(2.0);
    ui.horizontal(|ui| {
        ui.add_space(12.0);
        ui.label(RichText::new("Hiển thị").size(chu_de::co(12.0)).color(CHU_PHU));
    });
    let so = SoLoai::cua(dem);
    let dong = [("Ẩn trang trắng", an.an_trang, so.trang, "Trang gán nhãn Trắng"), ("Ẩn trang index", an.an_index, so.index, "Trang gán nhãn Index"), ("Ẩn nội dung", an.an_noi_dung, so.noi_dung, "Trang nội dung, gồm cả trang Split")];
    let mut moi = an;
    for (i, (ten, bat, n, goi_y)) in dong.into_iter().enumerate() {
        if dong_an(ui, ten, bat, n, goi_y).clicked() {
            match i {
                0 => moi.an_trang = !bat,
                1 => moi.an_index = !bat,
                _ => moi.an_noi_dung = !bat,
            }
        }
    }
    if moi != an {
        viec.push(Viec::DatAn(moi));
    }
}

/// Một dòng Hiển thị: ô tick 16 × 16 bo 3 · chữ · số trang ở mép phải. Chỉ có ô tick, chữ, số (không icon).
fn dong_an(ui: &mut egui::Ui, ten: &str, bat: bool, so: u32, goi_y: &str) -> egui::Response {
    let (o, r) = ui.allocate_exact_size(egui::vec2(RONG_MENU_SAP, chu_de::khung(CAO_DONG_AN)), Sense::click());
    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, bat, ten));
    let p = ui.painter();
    if r.hovered() {
        p.rect_filled(o, ui.visuals().widgets.hovered.corner_radius, ui.visuals().widgets.hovered.weak_bg_fill);
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let tick = Rect::from_center_size(egui::pos2(o.left() + 12.0 + 8.0, o.center().y), egui::vec2(16.0, 16.0));
    if bat {
        p.rect_filled(tick, 3.0, NEN_O_AN);
        let d = |x: f32, y: f32| tick.min + egui::vec2(x, y);
        p.add(egui::Shape::line(vec![d(3.6, 8.4), d(6.6, 11.4), d(12.4, 4.8)], Stroke::new(2.0, Color32::WHITE)));
    } else {
        p.rect(tick, 3.0, Color32::WHITE, Stroke::new(1.0, VIEN_O_AN), StrokeKind::Inside);
    }
    let mau = ui.visuals().widgets.inactive.text_color();
    p.text(egui::pos2(tick.right() + 10.0, o.center().y), egui::Align2::LEFT_CENTER, ten, egui::TextStyle::Button.resolve(ui.style()), mau);
    p.text(egui::pos2(o.right() - 12.0, o.center().y), egui::Align2::RIGHT_CENTER, so_nguyen(so as usize), egui::FontId::proportional(chu_de::co(12.0)), CHU_PHU);
    r.on_hover_text(goi_y)
}
