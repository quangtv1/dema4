//! Phần riêng của màn đầu Scan Canon: hàng Máy scan, hàng Tùy chỉnh + nút Quét, hàng Lưu vào, băng "Lô chưa lưu", ô ghi chú theo tình trạng máy.

use eframe::egui::{self, Color32, Rect, RichText, Sense, Stroke, StrokeKind};

use super::nut::{self, Nut};
use super::{font, DsMay, LoChuaLuu, ManScanCanon, NUT_QUET, XANH_NUT};
use crate::chuc_nang::scan_canon::core::ho_so::{DPI_HOP_LE, JPEG_Q_LON_NHAT, JPEG_Q_NHO_NHAT};
use crate::chuc_nang::scan_canon::core::luu_tru::LoaiLuuTru;
use crate::giao_dien::kho_dam_may::{self, LuaChonNoi};
use crate::chuc_nang::scan_canon::core::may_quet::{KhoGiay, LoiQuet, Mat, Mau};
use crate::giao_dien::chu_de::{khung, MD_CHU, MD_CHU_PHU, MD_VIEN, MD_XANH};
use crate::giao_dien::icon_svg;
use crate::giao_dien::khung_hop as kh;
use crate::giao_dien::o_dieu_khien as odk;
use crate::giao_dien::man_dau::{BamManDau, PhanRieng};

const CAO_HANG_MAY: f32 = 30.0;
const KHE_HANG: f32 = 10.0;
/// Cổ điển: cao hàng Hồ sơ (ô hồ sơ, Tùy chỉnh…, Quét) và khe giữa các hàng.
const CAO_HANG_HO_SO: f32 = 32.0;
const KHE_HANG_CO_DIEN: f32 = 12.0;
/// Rộng tối đa của một ô hồ sơ; tên dài hơn thì cắt "…".
const RONG_O_HO_SO_TOI_DA: f32 = 260.0;
const CAO_NUT_QUET: f32 = 44.0;
const CAO_NUT_QUET_CO_DIEN: f32 = 32.0;
/// Rộng ô chọn nơi lưu và ô tóm tắt nơi lưu.
const RONG_O_LUU: f32 = 200.0;
/// Dòng đường dẫn nơi lưu, ngay dưới ô "Lưu vào".
const CAO_DUONG_LUU: f32 = 20.0;
/// Dòng kết quả kiểm tra nơi lưu dưới hàng Lưu vào (chỉ có chỗ khi đang kiểm hoặc đã có kết quả).
const CAO_KET_QUA_LUU: f32 = 22.0;
const CAO_BANG: f32 = 50.0;
const KHE_KHOI: f32 = 12.0;
/// Đệm trong thẻ cài đặt bên trái.
const DEM_THE: f32 = 14.0;
const CAO_GHI_CHU_VANG: f32 = 74.0;
/// Lề trái của hàng (nhãn "Máy scan:", "Tùy chỉnh:", "Lưu vào:") tới ô đầu tiên.
const LE_NHAN: f32 = 76.0;
const RONG_NHAN: f32 = 70.0;
/// Tên máy dài hơn mức này thì cắt "…" để hàng máy vẫn vừa.
const RONG_TEN_TOI_DA: f32 = 260.0;
/// Màu ô hồ sơ và nút Cổ điển.
const CHU_CD: Color32 = Color32::from_rgb(0x1f, 0x23, 0x28);
const CHU_PHU_CD: Color32 = Color32::from_rgb(0x6b, 0x72, 0x80);
const VIEN_O_CD: Color32 = Color32::from_rgb(0xc4, 0xc9, 0xd0);
const VIEN_O_CHON: Color32 = Color32::from_rgb(0x9a, 0xa0, 0xa8);
const NEN_O_CHON: Color32 = Color32::from_rgb(0xf1, 0xf2, 0xf4);
const XAM_DAM: Color32 = Color32::from_rgb(0x37, 0x41, 0x51);
const XAM_NHAT: Color32 = Color32::from_rgb(0x8a, 0x8f, 0x96);
const VANG_NEN: Color32 = Color32::from_rgb(0xff, 0xfb, 0xeb);
const VANG_VIEN: Color32 = Color32::from_rgb(0xfd, 0xe6, 0x8a);
const VANG_DAM: Color32 = Color32::from_rgb(0xb4, 0x53, 0x09);
pub(super) const XANH_LA: Color32 = Color32::from_rgb(0x16, 0xa3, 0x4a);
pub(super) const DO: Color32 = Color32::from_rgb(0xdc, 0x26, 0x26);

pub(super) struct D1<'a> {
    /// Đang ở giao diện Cổ điển: nút Quét thấp, xanh lá, "F5" cạnh chữ.
    pub co_dien: bool,
    pub man: &'a mut ManScanCanon,
}

/// Loại ô ghi chú trước "Đã lưu gần đây".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum GhiChu {
    KhongHoTro,
    KhongThayMay,
}

impl D1<'_> {
    fn cao_ket_qua_luu(&self) -> f32 {
        if self.man.dang_kiem_tra_luu() || self.man.ket_qua_kiem_tra_luu_hien().is_some() { khung(CAO_KET_QUA_LUU) } else { 0.0 }
    }

    /// Bề cao hàng "Tùy chỉnh": một dòng, hoặc nhiều dòng khi thẻ hẹp (đo ở khung hình trước).
    fn cao_tuy_chinh(&self) -> f32 {
        self.man.cao_tuy_chinh.max(khung(CAO_HANG_MAY))
    }

    fn ghi_chu(&self) -> Option<GhiChu> {
        let m = &*self.man;
        if m.may.is_none() {
            Some(GhiChu::KhongHoTro)
        } else if matches!(m.ds_may, DsMay::Loi(_)) {
            Some(GhiChu::KhongThayMay)
        } else {
            None
        }
    }


    fn lo_chua_luu(&self) -> Option<&LoChuaLuu> {
        self.man.lo_chua_luu.as_ref().and_then(|v| v.first())
    }
}

fn nhan_trai(ui: &mut egui::Ui, r: Rect, chu: impl Into<egui::WidgetText>) {
    ui.scope_builder(egui::UiBuilder::new().max_rect(r).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
        ui.add(egui::Label::new(chu));
    });
}

/// "hôm nay" hoặc "ngày dd/mm" của thời điểm `t`.
fn ngay_cua(t: std::time::SystemTime) -> String {
    let t = chrono::DateTime::<chrono::Local>::from(t);
    if t.date_naive() == chrono::Local::now().date_naive() {
        "hôm nay".into()
    } else {
        t.format("ngày %d/%m").to_string()
    }
}

impl PhanRieng for D1<'_> {
    fn cao_dau_vao(&self) -> f32 {
        if self.man.may.is_some() && self.co_dien {
            khung(CAO_HANG_MAY) + khung(CAO_HANG_HO_SO) + khung(CAO_HANG_MAY) + 2.0 * KHE_HANG_CO_DIEN + khung(CAO_DUONG_LUU) + self.cao_ket_qua_luu()
        } else if self.man.may.is_some() {
            2.0 * khung(CAO_HANG_MAY) + self.cao_tuy_chinh() + 2.0 * KHE_HANG + khung(CAO_DUONG_LUU) + self.cao_ket_qua_luu() + 2.0 * DEM_THE
        } else {
            0.0
        }
    }

    fn ve_dau_vao(&mut self, ui: &mut egui::Ui, vung: Rect) -> Option<BamManDau> {
        self.man.may.as_ref()?;
        if self.co_dien {
            return self.ve_dau_vao_co_dien(ui, vung);
        }
        let the = Rect::from_min_max(vung.min, vung.max);
        ui.painter().rect(the, 8.0, Color32::from_rgb(0xfc, 0xfc, 0xfd), Stroke::new(1.0, MD_VIEN), StrokeKind::Inside);
        let trong = the.shrink(DEM_THE);
        self.ve_hang_may(ui, trong, "Máy scan:");
        self.ve_hang_tuy_chinh(ui, trong);
        self.ve_hang_luu(ui, trong, trong.top() + khung(CAO_HANG_MAY) + self.cao_tuy_chinh() + 2.0 * KHE_HANG);
        None
    }

    fn cao_dau_cot_phai(&self) -> f32 {
        // Cổ điển: nút Quét nằm cuối hàng Hồ sơ, cột phải không có nút riêng
        if self.man.may.is_some() && !self.co_dien { khung(if self.co_dien { CAO_NUT_QUET_CO_DIEN } else { CAO_NUT_QUET }) } else { 0.0 }
    }

    fn ve_dau_cot_phai(&mut self, ui: &mut egui::Ui, vung: Rect) -> Option<BamManDau> {
        self.ve_nut_quet(ui, vung).then_some(BamManDau::Lenh(NUT_QUET))
    }

    fn cao_khoi(&self) -> f32 {
        let banh = if self.lo_chua_luu().is_some() { khung(CAO_BANG) } else { 0.0 };
        let ghi = match self.ghi_chu() {
            Some(_) => khung(CAO_GHI_CHU_VANG),
            None => 0.0,
        };
        banh + ghi + if banh > 0.0 && ghi > 0.0 { KHE_KHOI } else { 0.0 }
    }

    fn ve_khoi(&mut self, ui: &mut egui::Ui, vung: Rect) {
        let mut y = vung.top();
        if let Some(lo) = self.lo_chua_luu().cloned() {
            self.ve_bang_lo(ui, Rect::from_min_size(egui::pos2(vung.left(), y), egui::vec2(vung.width(), khung(CAO_BANG))), &lo);
            y += khung(CAO_BANG) + KHE_KHOI;
        }
        if let Some(k) = self.ghi_chu() {
            self.ve_ghi_chu_vang(ui, Rect::from_min_size(egui::pos2(vung.left(), y), egui::vec2(vung.width(), khung(CAO_GHI_CHU_VANG))), k);
        }
    }

    fn tieu_de_gan_day(&self) -> (&'static str, &'static str) {
        ("Đã lưu gần đây", "bấm một dòng để mở thư mục")
    }

    fn nhan_phu(&self) -> Option<&'static str> {
        None
    }
}

impl D1<'_> {
    /// Cổ điển: ba hàng liền nhau, không khung: "Máy:", "Hồ sơ:" (ô hồ sơ, Tùy chỉnh…, Quét F5 cùng một dòng) và "Lưu vào:".
    fn ve_dau_vao_co_dien(&mut self, ui: &mut egui::Ui, vung: Rect) -> Option<BamManDau> {
        self.ve_hang_may(ui, vung, "Máy:");
        let y_ho_so = vung.top() + khung(CAO_HANG_MAY) + KHE_HANG_CO_DIEN;
        let quet = self.ve_hang_ho_so(ui, vung, y_ho_so);
        self.ve_hang_luu(ui, vung, y_ho_so + khung(CAO_HANG_HO_SO) + KHE_HANG_CO_DIEN);
        quet.then_some(BamManDau::Lenh(NUT_QUET))
    }

    /// Bề rộng nút Quét Cổ điển: biểu tượng, chữ, "F5".
    fn rong_nut_quet_co_dien(ui: &egui::Ui) -> f32 {
        let p = ui.painter();
        let g = p.layout_no_wrap(NUT_QUET.into(), font(13.0, true), Color32::WHITE);
        let f5 = p.layout_no_wrap("F5".into(), font(11.0, false), Color32::WHITE);
        2.0 * 16.0 + crate::giao_dien::chu_de::co(16.0) + 7.0 + g.size().x + 7.0 + f5.size().x
    }

    /// "Hồ sơ:" + ô hồ sơ quét (đang chọn nền xám, nút tròn chọn) + "Tùy chỉnh…" + nút Quét ở mép phải. Hồ sơ không đủ
    /// chỗ thì gom vào một ô "Khác" (hồ sơ đang chọn nằm ở ô đó nếu bị gom). Trả về `true` khi bấm Quét.
    fn ve_hang_ho_so(&mut self, ui: &mut egui::Ui, vung: Rect, y: f32) -> bool {
        let cao = khung(CAO_HANG_HO_SO);
        nhan_trai(ui, Rect::from_min_size(egui::pos2(vung.left(), y), egui::vec2(crate::giao_dien::chu_de::co(RONG_NHAN), cao)), RichText::new("Hồ sơ:").size(crate::giao_dien::chu_de::co(12.5)).color(Color32::from_gray(0x33)));
        let rong_quet = Self::rong_nut_quet_co_dien(ui);
        let quet = self.ve_nut_quet(ui, Rect::from_min_size(egui::pos2(vung.right() - rong_quet, y), egui::vec2(rong_quet, cao)));
        let x0 = vung.left() + crate::giao_dien::chu_de::co(LE_NHAN);
        let x_het = vung.right() - rong_quet - 10.0;
        let p = ui.painter().clone();
        let chon = self.man.chon_ho_so().min(self.man.ho_so.len().saturating_sub(1));
        let toi_da = crate::giao_dien::chu_de::co(RONG_O_HO_SO_TOI_DA);
        // Tên hồ sơ; thêm cấu hình tóm tắt (nhạt) khi tên chưa nói rõ độ phân giải
        let o: Vec<_> = self
            .man
            .ho_so
            .iter()
            .map(|h| {
                let phu = (!h.ten.contains("dpi")).then(|| super::ten_the(h));
                let g_phu = phu.as_ref().map(|t| p.layout_no_wrap(t.clone(), font(11.5, false), CHU_PHU_CD));
                let con = toi_da - g_phu.as_ref().map_or(0.0, |g| g.size().x + 8.0);
                let g_ten = crate::app::trang_chu::cat(&p, &h.ten, font(12.5, false), CHU_CD, con.max(40.0), false);
                let rong = 10.0 + 14.0 + 8.0 + g_ten.size().x + g_phu.as_ref().map_or(0.0, |g| g.size().x + 8.0) + 12.0;
                (h.ten.clone(), super::ten_the(h), g_ten, g_phu, rong)
            })
            .collect();
        let g_tc = p.layout_no_wrap("Tùy chỉnh…".into(), font(12.5, false), CHU_CD);
        let rong_tc = 10.0 + 14.0 + 6.0 + g_tc.size().x + 12.0;
        let khe = 8.0;
        let con_lai = (x_het - x0 - rong_tc - khe).max(0.0);
        let rong_khac = crate::giao_dien::chu_de::co(150.0);
        let n_hien = if o.iter().map(|d| d.4 + khe).sum::<f32>() <= con_lai {
            o.len()
        } else {
            let (mut n, mut dung) = (0, 0.0);
            while n < o.len() && dung + o[n].4 + khe <= con_lai - rong_khac - khe {
                dung += o[n].4 + khe;
                n += 1;
            }
            n
        };
        let mut x = x0;
        let mut doi = None;
        for (i, (ten, mo_ta, g_ten, g_phu, rong)) in o.iter().enumerate().take(n_hien) {
            let ph = ve_o_ho_so(ui, egui::pos2(x, y), *rong, cao, Some(g_ten), g_phu.as_ref(), i == chon, ten, ("sc_ho_so", i));
            if ph.on_hover_text(mo_ta).clicked() {
                doi = Some(i);
            }
            x += rong + khe;
        }
        if n_hien < o.len() {
            let da_chon = chon >= n_hien;
            let chu = if da_chon { o[chon].0.clone() } else { format!("Khác ({})", o.len() - n_hien) };
            let g = crate::app::trang_chu::cat(&p, &chu, font(12.5, false), CHU_CD, rong_khac - 10.0 - 8.0 - 8.0 - 12.0, false);
            let ph = ve_o_ho_so(ui, egui::pos2(x, y), rong_khac, cao, Some(&g), None, da_chon, "Hồ sơ khác", "sc_ho_so_khac");
            icon_svg::ve(ui, Rect::from_center_size(egui::pos2(x + rong_khac - 18.0, y + cao / 2.0), egui::vec2(8.0, 8.0)), "caret", Some(Color32::from_rgb(0x4b, 0x55, 0x63)));
            let rong_ds = rong_khac;
            egui::Popup::menu(&ph).style(odk::kieu).show(|ui| {
                ui.set_min_width(rong_ds - 16.0);
                for (i, d) in o.iter().enumerate().skip(n_hien) {
                    if ui.selectable_label(i == chon, &d.0).clicked() {
                        doi = Some(i);
                    }
                }
            });
            x += rong_khac + khe;
        }
        // Tùy chỉnh…: viền đứt; mở Cấu hình › Scan Canon
        let r_tc = Rect::from_min_size(egui::pos2(x, y), egui::vec2(rong_tc, cao));
        let ph = ui.interact(r_tc, ui.scope_id().with("sc_tuy_chinh"), Sense::click());
        ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Tùy chỉnh…"));
        let re = ph.hovered();
        p.rect_filled(r_tc, 3.0, if re { Color32::from_rgb(0xe5, 0xf1, 0xfb) } else { Color32::from_rgb(0xfa, 0xfb, 0xfc) });
        crate::giao_dien::rh::vien_dut(&p, r_tc, 3.0, Stroke::new(1.0, if re { Color32::from_rgb(0x00, 0x78, 0xd7) } else { VIEN_O_CD }), 4.0, 3.0);
        icon_svg::ve_net(ui, Rect::from_center_size(egui::pos2(r_tc.left() + 10.0 + 7.0, r_tc.center().y), egui::vec2(14.0, 14.0)), "ho_so", Some(CHU_CD), 1.6);
        p.galley(egui::pos2(r_tc.left() + 10.0 + 14.0 + 6.0, r_tc.center().y - g_tc.size().y / 2.0), g_tc, Color32::PLACEHOLDER);
        if ph.has_focus() {
            p.rect_stroke(r_tc, 3.0, Stroke::new(2.0, MD_XANH), StrokeKind::Inside);
        }
        if ph.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            self.man.mo_cau_hinh = true;
        }
        if let Some(i) = doi {
            self.man.chon_ho_so_khac(i);
        }
        quet
    }
}

/// Một ô hồ sơ Cổ điển: nút tròn chọn, tên, mô tả nhạt. Đang chọn: nền xám nhạt, viền xám đậm, nút tròn đặc.
#[allow(clippy::too_many_arguments)]
fn ve_o_ho_so(ui: &mut egui::Ui, goc: egui::Pos2, rong: f32, cao: f32, ten: Option<&std::sync::Arc<egui::Galley>>, phu: Option<&std::sync::Arc<egui::Galley>>, chon: bool, ten_ax: &str, id: impl std::hash::Hash + std::fmt::Debug) -> egui::Response {
    let r = Rect::from_min_size(goc, egui::vec2(rong, cao));
    let ph = ui.interact(r, ui.scope_id().with(id), Sense::click());
    ph.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, chon, ten_ax));
    let p = ui.painter().clone();
    let (nen, vien) = if chon { (NEN_O_CHON, VIEN_O_CHON) } else { (Color32::WHITE, if ph.hovered() { VIEN_O_CHON } else { VIEN_O_CD }) };
    p.rect(r, 3.0, nen, Stroke::new(1.0, vien), StrokeKind::Inside);
    let tam = egui::pos2(r.left() + 10.0 + 7.0, r.center().y);
    let net = if chon { XAM_DAM } else { Color32::from_rgb(0x9a, 0xa0, 0xa6) };
    p.circle_stroke(tam, 6.25, Stroke::new(1.5, net));
    if chon {
        p.circle_filled(tam, 3.5, XAM_DAM);
    }
    let mut x = r.left() + 10.0 + 14.0 + 8.0;
    if let Some(g) = ten {
        p.galley(egui::pos2(x, r.center().y - g.size().y / 2.0), g.clone(), Color32::PLACEHOLDER);
        x += g.size().x + 8.0;
    }
    if let Some(g) = phu {
        p.galley(egui::pos2(x, r.center().y - g.size().y / 2.0), g.clone(), Color32::PLACEHOLDER);
    }
    if ph.has_focus() {
        p.rect_stroke(r, 3.0, Stroke::new(2.0, MD_XANH), StrokeKind::Inside);
    }
    ph.on_hover_cursor(egui::CursorIcon::PointingHand)
}

impl D1<'_> {
    /// "Máy scan:" + ô chọn máy (chip trạng thái, bấm mở danh sách) + "Cập nhật" + "Kiểm tra kết nối" + kết quả kiểm.
    fn ve_hang_may(&mut self, ui: &mut egui::Ui, vung: Rect, nhan: &str) {
        let y = vung.top();
        nhan_trai(ui, Rect::from_min_size(egui::pos2(vung.left(), y), egui::vec2(crate::giao_dien::chu_de::co(RONG_NHAN), khung(CAO_HANG_MAY))), RichText::new(nhan).size(crate::giao_dien::chu_de::co(12.5)).color(Color32::from_gray(0x33)));
        let (cham, ten, phu) = match &self.man.ds_may {
            DsMay::ChuaDo | DsMay::DangDo => (XAM_NHAT, "Đang tìm máy quét…".to_string(), String::new()),
            DsMay::Co(_) => {
                let ten = self.man.ten_may().unwrap_or("Máy quét").to_string();
                (XANH_LA, ten, " · sẵn sàng".to_string())
            }
            DsMay::Loi(LoiQuet::KhongCoDsm) => (DO, "Chưa có trình điều khiển quét".to_string(), String::new()),
            DsMay::Loi(_) => (DO, "Chưa thấy máy scan".to_string(), String::new()),
        };
        let ds: Vec<_> = match &self.man.ds_may {
            DsMay::Co(ds) => ds.clone(),
            _ => Vec::new(),
        };
        let ma_chon = self.man.thiet_bi_chon_ma();
        let p = ui.painter().clone();
        let ten_cat = crate::app::trang_chu::cat(&p, &ten, font(12.5, false), MD_CHU, RONG_TEN_TOI_DA, false);
        let g2 = p.layout_no_wrap(phu.clone(), font(12.5, false), MD_CHU_PHU);
        let rong_chip = 12.0 + 8.0 + 7.0 + ten_cat.size().x + g2.size().x + 10.0 + 8.0 + 12.0;
        let chip = Rect::from_min_size(egui::pos2(vung.left() + crate::giao_dien::chu_de::co(LE_NHAN), y), egui::vec2(rong_chip, khung(CAO_HANG_MAY)));
        let bat_ds = !ds.is_empty();
        let ph = ui.interact(chip, ui.scope_id().with("sc_chon_may"), if bat_ds { Sense::click() } else { Sense::hover() });
        ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, bat_ds, "Máy quét"));
        let vien = if bat_ds && ph.hovered() { Color32::from_rgb(0x9a, 0xa0, 0xa6) } else { Color32::from_rgb(0xc9, 0xcc, 0xd1) };
        p.rect(chip, 4.0, Color32::WHITE, Stroke::new(1.0, vien), StrokeKind::Inside);
        let tam = egui::pos2(chip.left() + 16.0, chip.center().y);
        p.circle_filled(tam, 7.0, cham.gamma_multiply(0.18));
        p.circle_filled(tam, 4.0, cham);
        let mau_chu = |c: Color32| if bat_ds { c } else { c.gamma_multiply(0.8) };
        ui.scope_builder(egui::UiBuilder::new().max_rect(Rect::from_min_size(egui::pos2(chip.left() + 27.0, y), egui::vec2(rong_chip - 27.0 - 22.0, khung(CAO_HANG_MAY)))).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
            let mut job = egui::text::LayoutJob::default();
            job.append(ten_cat.text(), 0.0, egui::TextFormat { font_id: font(12.5, false), color: mau_chu(MD_CHU), ..Default::default() });
            job.append(&phu, 0.0, egui::TextFormat { font_id: font(12.5, false), color: MD_CHU_PHU, ..Default::default() });
            ui.add(egui::Label::new(job).selectable(false));
        });
        if bat_ds {
            icon_svg::ve(ui, Rect::from_center_size(egui::pos2(chip.right() - 18.0, chip.center().y), egui::vec2(8.0, 8.0)), "caret", Some(Color32::from_rgb(0x4b, 0x55, 0x63)));
        }
        if ph.has_focus() {
            p.rect_stroke(chip, 4.0, Stroke::new(2.0, MD_XANH), StrokeKind::Inside);
        }
        let ph = if bat_ds { ph.on_hover_cursor(egui::CursorIcon::PointingHand) } else { ph };
        // Chi tiết kỹ thuật (trình điều khiển, mã máy, cách cài) chỉ hiện khi rê chuột vào ô máy
        let ph = ph.on_hover_text(chi_tiet_may(self.man));
        let mut chon = None;
        if bat_ds {
            let rong_ds = chip.width();
            egui::Popup::menu(&ph).style(odk::kieu).show(|ui| {
                ui.set_min_width(rong_ds - 16.0);
                for t in &ds {
                    if ui.selectable_label(Some(&t.ma) == ma_chon.as_ref(), &t.ten).clicked() {
                        chon = Some(t.ma.clone());
                    }
                }
            });
        }
        if let Some(ma) = chon {
            self.man.chon_may_cho_ho_so(&ma);
        }

        let dang_ban = matches!(self.man.ds_may, DsMay::ChuaDo | DsMay::DangDo) || self.man.dang_kiem_tra();
        let tim_lai = Nut::moi("Cập nhật").icon("lam_moi").bat(!dang_ban);
        let x_tim = chip.right() + 8.0;
        let y_nut = y + (khung(CAO_HANG_MAY) - tim_lai.cao) / 2.0;
        if nut::ve(ui, egui::pos2(x_tim, y_nut), &tim_lai, "sc_tim_lai").clicked() {
            self.man.tim_may(ui.ctx());
        }
        let kiem = Nut::moi(if self.man.dang_kiem_tra() { "Đang kiểm…" } else { "Kiểm tra kết nối" }).icon("ket_noi").bat(!dang_ban && bat_ds);
        let x_kiem = x_tim + nut::rong(ui, &tim_lai) + 8.0;
        if nut::ve(ui, egui::pos2(x_kiem, y_nut), &kiem, "sc_kiem_tra").clicked() {
            self.man.kiem_tra_ket_noi(ui.ctx());
        }
        let x_het_nut = x_kiem + nut::rong(ui, &kiem);

        if let Some((mau, chu)) = self.man.ket_qua_kiem_tra_hien() {
            let x_kq = x_het_nut + 12.0;
            let rong_kq = p.layout_no_wrap(chu.clone(), font(12.0, false), mau).size().x + 14.0;
            let toi_da = (vung.right() - x_kq).min(rong_kq);
            p.circle_filled(egui::pos2(x_kq + 4.0, y + khung(CAO_HANG_MAY) / 2.0), 3.5, mau);
            ui.scope_builder(egui::UiBuilder::new().max_rect(Rect::from_min_size(egui::pos2(x_kq + 14.0, y), egui::vec2((toi_da - 14.0).max(20.0), khung(CAO_HANG_MAY)))).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
                ui.add(egui::Label::new(RichText::new(&chu).size(crate::giao_dien::chu_de::co(12.0)).color(mau)).truncate()).on_hover_text(&chu);
            });
        }
    }

    /// "Tùy chỉnh:" + độ phân giải, chất lượng JPEG, 2 mặt, màu. Sửa trực tiếp hồ sơ đang chọn và ghi vào cấu hình.
    fn ve_hang_tuy_chinh(&mut self, ui: &mut egui::Ui, vung: Rect) {
        let y = vung.top() + khung(CAO_HANG_MAY) + KHE_HANG;
        nhan_trai(ui, Rect::from_min_size(egui::pos2(vung.left(), y), egui::vec2(crate::giao_dien::chu_de::co(RONG_NHAN), khung(CAO_HANG_MAY))), RichText::new("Tùy chỉnh:").size(crate::giao_dien::chu_de::co(12.5)).color(Color32::from_gray(0x33)));
        let h = self.man.ho_so_chon().clone();
        let may_hai_mat = self.man.may_hai_mat();
        let co_hai_mat = may_hai_mat != Some(false);
        let (mut dpi, mut q, mut hai_mat, mut mau, mut kho) = (h.dpi, h.jpeg_q, h.mat == Mat::HaiMat && co_hai_mat, h.mau, h.kho_giay);
        let ho_tro_a3 = self.man.ho_tro_a3();
        let r = Rect::from_min_max(egui::pos2(vung.left() + crate::giao_dien::chu_de::co(LE_NHAN), y), egui::pos2(vung.right(), y + khung(CAO_HANG_MAY)));
        // Thẻ hẹp (cửa sổ nhỏ, có cột Hướng dẫn) thì các cụm ô tự xuống dòng thay vì tràn ra ngoài thẻ
        let cao = ui
            .scope_builder(egui::UiBuilder::new().max_rect(r).layout(egui::Layout::left_to_right(egui::Align::Center).with_main_wrap(true)), |ui| {
                ui.spacing_mut().item_spacing = egui::vec2(12.0, KHE_HANG);
                // `rong` là bề ngang ước lượng của cụm: bố cục dựa vào đó để quyết định xuống dòng trước khi vẽ
                let cum = |ui: &mut egui::Ui, rong: f32, ve: &mut dyn FnMut(&mut egui::Ui)| {
                    ui.allocate_ui_with_layout(egui::vec2(crate::giao_dien::chu_de::co(rong), khung(CAO_HANG_MAY)), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        ve(ui);
                    });
                };
                let chu = |t: &str| RichText::new(t.to_string()).size(crate::giao_dien::chu_de::co(12.0)).color(MD_CHU_PHU);
                let ds_dpi: Vec<(u32, String)> = DPI_HOP_LE.iter().map(|d| (*d, format!("{d} dpi"))).collect();
                cum(ui, 80.0, &mut |ui| {
                    odk::combo(ui, "sc_dpi", &mut dpi, &ds_dpi, "Độ phân giải", 78.0);
                });
                let ds_kho: Vec<(KhoGiay, String, Option<&str>)> = KhoGiay::TAT_CA.iter().map(|k| (*k, k.ten().to_string(), (*k == KhoGiay::A3 && !ho_tro_a3).then_some("Máy không hỗ trợ khổ A3"))).collect();
                cum(ui, 195.0, &mut |ui| {
                    ui.label(chu("Khổ giấy"));
                    odk::combo_khoa(ui, "sc_kho_giay", &mut kho, &ds_kho, "Khổ giấy", 132.0);
                });
                cum(ui, 170.0, &mut |ui| {
                    let nhan_q = ui.label(chu("Chất lượng JPEG"));
                    odk::o_so(ui, &mut q, JPEG_Q_NHO_NHAT..=JPEG_Q_LON_NHAT, "%", 62.0).labelled_by(nhan_q.id);
                });
                cum(ui, 185.0, &mut |ui| {
                    let p = ui.add_enabled_ui(co_hai_mat, |ui| kh::o_tick(ui, &mut hai_mat, "2 mặt")).response;
                    if !co_hai_mat {
                        p.on_disabled_hover_text("Máy này không quét được 2 mặt");
                    }
                    kh::o_radio(ui, &mut mau, Mau::Mau, "Màu");
                    kh::o_radio(ui, &mut mau, Mau::DenTrang, "Đen trắng");
                });
            })
            .response
            .rect
            .height()
            .max(khung(CAO_HANG_MAY));
        if (cao - self.man.cao_tuy_chinh).abs() > 0.5 {
            self.man.cao_tuy_chinh = cao;
            ui.ctx().request_repaint();
        }
        self.man.sua_ho_so(|h| {
            h.dpi = dpi;
            h.jpeg_q = q;
            h.kho_giay = kho;
            // Máy không có hai mặt thì ô bị khoá ở trạng thái tắt: không ghi đè lựa chọn đã lưu
            if co_hai_mat {
                h.mat = if hai_mat { Mat::HaiMat } else { Mat::MotMat };
            }
            if mau != Mau::Xam {
                h.mau = mau;
            }
        });
    }

    /// "Lưu vào:" + ô chọn nơi lưu + thư mục / tóm tắt đích + "Kiểm tra nơi lưu" + kết quả kiểm.
    fn ve_hang_luu(&mut self, ui: &mut egui::Ui, vung: Rect, y: f32) {
        nhan_trai(ui, Rect::from_min_size(egui::pos2(vung.left(), y), egui::vec2(crate::giao_dien::chu_de::co(RONG_NHAN), khung(CAO_HANG_MAY))), RichText::new("Lưu vào:").size(crate::giao_dien::chu_de::co(12.5)).color(Color32::from_gray(0x33)));
        let loai = self.man.luu_tru.loai;
        let x0 = vung.left() + crate::giao_dien::chu_de::co(LE_NHAN);
        // Ô chọn: Ổ cứng, các kho đã đăng nhập (chọn là mở hộp chọn nơi lưu), "+ Đăng nhập kho…"
        let ma_chon = self.man.kho_dang_chon().map(|k| k.ma.clone());
        let (khoa_hien, ds) = kho_dam_may::muc_noi_luu(&self.man.kho_ds, loai == LoaiLuuTru::OCung, &self.man.luu_tru.kho_ma, &*self.man.kho_bi_mat);
        let mut chon = khoa_hien.clone();
        ui.scope_builder(egui::UiBuilder::new().max_rect(Rect::from_min_size(egui::pos2(x0, y), egui::vec2(RONG_O_LUU, khung(CAO_HANG_MAY)))).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
            odk::combo(ui, "sc_luu_vao", &mut chon, &ds, "Lưu vào", RONG_O_LUU - 22.0);
        });
        if chon != khoa_hien {
            match kho_dam_may::lua_chon_tu_khoa(&chon) {
                Some(LuaChonNoi::MucDau) => self.man.chon_o_cung(),
                Some(LuaChonNoi::DangNhap) => self.man.mo_dang_nhap_kho(),
                Some(LuaChonNoi::Kho(ma)) => self.man.chon_kho_luu(&ma),
                None => {}
            }
        }

        // Đường dẫn đầy đủ nằm riêng một dòng dưới ô chọn, thẳng mép trái ô
        let (chu, mau_chu) = if loai == LoaiLuuTru::OCung {
            let t = self.man.luu_tru.thu_muc.trim().to_string();
            if t.is_empty() { ("Chưa chọn thư mục".to_string(), XAM_NHAT) } else { (t, MD_CHU) }
        } else {
            match (self.man.kho_dang_chon(), self.man.duong_dan_noi_luu()) {
                (Some(k), Some(d)) => (format!("{} · {d}", k.ten), MD_CHU),
                (Some(_), None) => ("Chưa chọn bucket và thư mục trên kho".to_string(), VANG_DAM),
                (None, _) => ("Kho này đã đăng xuất: chọn kho khác hoặc đăng nhập lại".to_string(), VANG_DAM),
            }
        };
        ui.scope_builder(egui::UiBuilder::new().max_rect(Rect::from_min_size(egui::pos2(x0, y + khung(CAO_HANG_MAY)), egui::vec2(vung.right() - x0, khung(CAO_DUONG_LUU)))).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
            ui.add(egui::Label::new(RichText::new(&chu).size(crate::giao_dien::chu_de::co(12.0)).color(mau_chu)).truncate()).on_hover_text(&chu);
        });
        let x_nut = x0 + RONG_O_LUU + 8.0;
        let y_nut = y + (khung(CAO_HANG_MAY) - khung(28.0)) / 2.0;
        let nhan_sua = match (loai == LoaiLuuTru::OCung, &ma_chon) {
            (true, _) => "Chọn…",
            (false, Some(_)) => "Chọn thư mục…",
            (false, None) => "Đăng nhập kho…",
        };
        let sua = Nut::moi(nhan_sua);
        if nut::ve(ui, egui::pos2(x_nut, y_nut), &sua, "sc_sua_noi_luu").clicked() {
            match (loai == LoaiLuuTru::OCung, ma_chon) {
                (true, _) => {
                    let ctx = ui.ctx().clone();
                    self.man.chon_thu_muc_luu(&ctx);
                }
                (false, Some(ma)) => self.man.chon_kho_luu(&ma),
                (false, None) => self.man.mo_dang_nhap_kho(),
            }
        }
        let dang_kiem = self.man.dang_kiem_tra_luu();
        let kiem = Nut::moi(if dang_kiem { "Đang kiểm…" } else { "Kiểm tra" }).ten_ax(if dang_kiem { "Đang kiểm…" } else { "Kiểm tra nơi lưu" }).icon("ket_noi").bat(!dang_kiem);
        let x_kiem = x_nut + nut::rong(ui, &sua) + 8.0;
        if nut::ve(ui, egui::pos2(x_kiem, y_nut), &kiem, "sc_kiem_tra_luu").clicked() {
            let ctx = ui.ctx().clone();
            self.man.kiem_tra_noi_luu(&ctx);
        }
        // Kết quả kiểm tra: một dòng riêng dưới hàng, để đủ chỗ cho lý do dài
        let ket_qua = match (dang_kiem, self.man.ket_qua_kiem_tra_luu_hien()) {
            (true, _) => Some((XAM_NHAT, "Đang kiểm tra nơi lưu…".to_string())),
            (false, k) => k,
        };
        if let Some((mau, chu)) = ket_qua {
            let y_kq = y + khung(CAO_HANG_MAY) + khung(CAO_DUONG_LUU);
            let toi_da = vung.right() - x0;
            ui.painter().circle_filled(egui::pos2(x0 + 4.0, y_kq + khung(CAO_KET_QUA_LUU) / 2.0), 3.5, mau);
            ui.scope_builder(egui::UiBuilder::new().max_rect(Rect::from_min_size(egui::pos2(x0 + 14.0, y_kq), egui::vec2(toi_da - 14.0, khung(CAO_KET_QUA_LUU)))).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
                ui.add(egui::Label::new(RichText::new(&chu).size(crate::giao_dien::chu_de::co(12.0)).color(mau)).truncate()).on_hover_text(&chu);
            });
        }
    }

/// Nút Quét xanh đặc, cao bằng thẻ. Trả về `true` khi bấm (chỉ khi thấy máy).
    fn ve_nut_quet(&mut self, ui: &mut egui::Ui, r: Rect) -> bool {
        let bat = matches!(self.man.ds_may, DsMay::Co(_));
        let ph = ui.interact(r, ui.scope_id().with("sc_nut_quet"), if bat { Sense::click() } else { Sense::hover() });
        ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, bat, NUT_QUET));
        if self.co_dien {
            return Self::ve_nut_quet_co_dien(ui, r, bat, &ph);
        }
        let mo = |c: Color32| if bat { c } else { c.gamma_multiply(0.4) };
        let p = ui.painter().clone();
        p.rect_filled(r, 6.0, mo(if ph.hovered() && bat { Color32::from_rgb(0x1d, 0x4f, 0xd7) } else { XANH_NUT }));
        let g = p.layout_no_wrap(NUT_QUET.into(), font(14.0, true), mo(Color32::WHITE));
        let tong = 20.0 + 8.0 + g.size().x;
        let x = r.center().x - tong / 2.0 - 12.0;
        icon_svg::ve_net(ui, Rect::from_center_size(egui::pos2(x + 10.0, r.center().y), egui::vec2(20.0, 20.0)), "may_quet", Some(mo(Color32::WHITE)), 1.4);
        p.galley(egui::pos2(x + 28.0, r.center().y - g.size().y / 2.0), g, Color32::PLACEHOLDER);
        p.text(egui::pos2(r.right() - 14.0, r.center().y), egui::Align2::RIGHT_CENTER, "F5", font(11.0, false), mo(Color32::from_white_alpha(0xd9)));
        if ph.has_focus() {
            p.rect_stroke(r, 6.0, Stroke::new(2.0, MD_XANH), StrokeKind::Inside);
        }
        bat && ph.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
    }

    /// Nút Quét kiểu Cổ điển: xanh lá viền đậm góc 3, biểu tượng + chữ + "F5" cùng một dòng.
    fn ve_nut_quet_co_dien(ui: &mut egui::Ui, r: Rect, bat: bool, ph: &egui::Response) -> bool {
        let (nen, vien) = match (bat, ph.hovered()) {
            (false, _) => (Color32::from_rgb(0x9d, 0xb8, 0xa5), Color32::from_rgb(0x9d, 0xb8, 0xa5)),
            (true, true) => (Color32::from_rgb(0x11, 0x64, 0x30), Color32::from_rgb(0x11, 0x64, 0x30)),
            (true, false) => (Color32::from_rgb(0x15, 0x80, 0x3d), Color32::from_rgb(0x11, 0x64, 0x30)),
        };
        let p = ui.painter().clone();
        p.rect(r, 3.0, nen, Stroke::new(1.0, vien), StrokeKind::Inside);
        let g = p.layout_no_wrap(NUT_QUET.into(), font(13.0, true), Color32::WHITE);
        let f5 = p.layout_no_wrap("F5".into(), font(11.0, false), Color32::from_white_alpha(0xd9));
        let ic = crate::giao_dien::chu_de::co(16.0);
        let tong = ic + 7.0 + g.size().x + 7.0 + f5.size().x;
        let mut x = r.center().x - tong / 2.0;
        icon_svg::ve_net(ui, Rect::from_center_size(egui::pos2(x + ic / 2.0, r.center().y), egui::vec2(ic, ic)), "may_quet", Some(Color32::WHITE), 1.4);
        x += ic + 7.0;
        let rong_g = g.size().x;
        p.galley(egui::pos2(x, r.center().y - g.size().y / 2.0), g, Color32::PLACEHOLDER);
        p.galley(egui::pos2(x + rong_g + 7.0, r.center().y - f5.size().y / 2.0), f5, Color32::PLACEHOLDER);
        if ph.has_focus() {
            p.rect_stroke(r, 3.0, Stroke::new(2.0, MD_XANH), StrokeKind::Inside);
        }
        bat && ph.clone().on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
    }

    /// Băng vàng "Lô chưa lưu: N trang (T tờ)" + Mở lại / Bỏ….
    fn ve_bang_lo(&mut self, ui: &mut egui::Ui, r: Rect, lo: &LoChuaLuu) {
        let p = ui.painter().clone();
        p.rect(r, 8.0, VANG_NEN, Stroke::new(1.0, VANG_VIEN), StrokeKind::Inside);
        icon_svg::ve_net(ui, Rect::from_center_size(egui::pos2(r.left() + 24.0, r.center().y), egui::vec2(20.0, 20.0)), "canh_bao_net", Some(VANG_DAM), 1.4);
        let mut tieu = format!("Lô chưa lưu: {} trang", lo.tom_tat.so_trang);
        if lo.so_to > 0 {
            tieu += &format!(" ({} tờ)", lo.so_to);
        }
        if lo.con_lai > 0 {
            tieu += &format!(" · còn {} lô khác", lo.con_lai);
        }
        let luc = lo.tom_tat.sua_luc.map(|t| format!("Quét lúc {} {}", super::gio_cua(t), ngay_cua(t))).unwrap_or_else(|| "Quét lần trước".into());
        let ho_so = if lo.ho_so.is_empty() { String::new() } else { format!(" · {}", lo.ho_so) };
        let phu = format!("{luc}{ho_so} · app đóng khi chưa lưu, các trang vẫn còn trên đĩa");
        let mo_lai = Nut::moi("Mở lại");
        let bo = Nut::moi("Bỏ…");
        let (w_bo, w_mo) = (nut::rong(ui, &bo), nut::rong(ui, &mo_lai));
        let x_bo = r.right() - 14.0 - w_bo;
        let y_nut = r.center().y - mo_lai.cao / 2.0;
        let text_rect = Rect::from_min_max(egui::pos2(r.left() + 46.0, r.top() + 8.0), egui::pos2(x_bo - w_mo - 24.0, r.bottom() - 6.0));
        ui.scope_builder(egui::UiBuilder::new().max_rect(text_rect), |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.add(egui::Label::new(RichText::new(tieu).size(crate::giao_dien::chu_de::co(13.0)).color(MD_CHU)).truncate());
            ui.add(egui::Label::new(RichText::new(phu).size(crate::giao_dien::chu_de::co(11.5)).color(MD_CHU_PHU)).truncate());
        });
        let (thu_muc, so_trang) = (lo.tom_tat.thu_muc.clone(), lo.tom_tat.so_trang);
        if nut::ve(ui, egui::pos2(x_bo - 8.0 - w_mo, y_nut), &mo_lai, "sc_mo_lai").clicked() {
            self.man.mo_lai_lo(&thu_muc, ui.ctx());
        }
        if nut::ve(ui, egui::pos2(x_bo, y_nut), &bo, "sc_bo_lo_cu").clicked() {
            self.man.hoi_bo_lo(thu_muc, so_trang, false);
        }
    }

    fn ve_ghi_chu_vang(&mut self, ui: &mut egui::Ui, r: Rect, loai: GhiChu) {
        let p = ui.painter().clone();
        p.rect(r, 8.0, VANG_NEN, Stroke::new(1.0, VANG_VIEN), StrokeKind::Inside);
        icon_svg::ve_net(ui, Rect::from_center_size(egui::pos2(r.left() + 24.0, r.top() + 24.0), egui::vec2(20.0, 20.0)), "canh_bao_net", Some(VANG_DAM), 1.4);
        let (tieu, noi_dung) = match loai {
            GhiChu::KhongHoTro => ("Scan Canon chưa hỗ trợ trên macOS".to_string(), "Dùng Scan Canon trên Windows với máy scan Canon dòng DR.".to_string()),
            _ => {
                let ly_do = match &self.man.ds_may {
                    DsMay::Loi(l) => l.chu(),
                    _ => String::new(),
                };
                ("Chưa kết nối được máy quét".to_string(), format!("{ly_do} Nếu chưa có, cài trình điều khiển Canon (TWAIN) rồi bấm Cập nhật."))
            }
        };
        ui.scope_builder(egui::UiBuilder::new().max_rect(Rect::from_min_max(egui::pos2(r.left() + 46.0, r.top() + 10.0), egui::pos2(r.right() - 14.0, r.bottom() - 6.0))), |ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            ui.add(egui::Label::new(RichText::new(tieu).size(crate::giao_dien::chu_de::co(13.0)).color(MD_CHU)));
            ui.add(egui::Label::new(RichText::new(noi_dung).size(crate::giao_dien::chu_de::co(12.0)).color(MD_CHU_PHU)).wrap());
        });
    }
}

/// Nội dung tooltip ô máy: trình điều khiển đang dùng, mã từng máy, cách xử lý khi lỗi.
pub(super) fn chi_tiet_may(m: &ManScanCanon) -> String {
    let mut dong = Vec::new();
    if m.ten_backend == "SANE" {
        let sa = m.duong_scanimage.as_ref().map_or_else(|| "chưa thấy scanimage".to_string(), |d| d.display().to_string());
        dong.push(format!("Trình điều khiển: SANE ({sa})"));
    } else {
        dong.push(format!("Trình điều khiển: {}", m.ten_backend));
    }
    if let DsMay::Co(ds) = &m.ds_may {
        dong.extend(ds.iter().map(|t| format!("{} ({})", t.ten, t.ma)));
    }
    if m.ten_backend == "SANE" {
        dong.push("Thiếu scanimage thì cài: brew install sane-backends".into());
    }
    dong.push("Gặp lỗi: gửi log ở Trợ giúp › Thông tin.".into());
    dong.join("\n")
}
