//! Phần riêng của màn đầu Scan Canon: hàng máy, thẻ hồ sơ + nút Quét, băng "Lô chưa lưu", ô ghi chú theo tình trạng máy.

use eframe::egui::{self, Color32, Rect, RichText, Sense, Stroke, StrokeKind};

use super::nut::{self, Nut};
use super::{font, DsMay, LoChuaLuu, ManScanCanon, NUT_QUET, XANH_NUT};
use crate::chuc_nang::scan_canon::loi::may_quet::LoiQuet;
use crate::giao_dien::chu_de::{ChuDam, MD_CHU, MD_CHU_PHU, MD_NEN_RE, MD_XANH};
use crate::giao_dien::icon_svg;
use crate::giao_dien::man_dau::{BamManDau, PhanRieng};

const CAO_HANG_MAY: f32 = 30.0;
const CAO_THE: f32 = 66.0;
const KHE_HANG: f32 = 10.0;
const RONG_NUT_QUET: f32 = 116.0;
const KHE_THE: f32 = 8.0;
const CAO_BANG: f32 = 50.0;
const KHE_KHOI: f32 = 12.0;
const CAO_GHI_CHU_MAC: f32 = 124.0;
const CAO_GHI_CHU_VANG: f32 = 74.0;
/// Lề trái của hàng (nhãn "Máy:", "Hồ sơ:") tới ô đầu tiên.
const LE_NHAN: f32 = 66.0;
/// Tên máy dài hơn mức này thì cắt "…" để hàng máy vẫn vừa.
const RONG_TEN_TOI_DA: f32 = 260.0;
const XAM_NHAT: Color32 = Color32::from_rgb(0x8a, 0x8f, 0x96);
const VANG_NEN: Color32 = Color32::from_rgb(0xff, 0xfb, 0xeb);
const VANG_VIEN: Color32 = Color32::from_rgb(0xfd, 0xe6, 0x8a);
const VANG_DAM: Color32 = Color32::from_rgb(0xb4, 0x53, 0x09);
pub(super) const XANH_LA: Color32 = Color32::from_rgb(0x16, 0xa3, 0x4a);
pub(super) const DO: Color32 = Color32::from_rgb(0xdc, 0x26, 0x26);
const CHAM: Color32 = Color32::from_rgb(0x63, 0x66, 0xf1);

pub(super) struct D1<'a> {
    pub man: &'a mut ManScanCanon,
}

/// Loại ô ghi chú trước "Đã lưu gần đây".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum GhiChu {
    KhongHoTro,
    ThuNghiem,
    KhongThayMay,
}

impl D1<'_> {
    fn ghi_chu(&self) -> Option<GhiChu> {
        let m = &*self.man;
        if m.may.is_none() {
            Some(GhiChu::KhongHoTro)
        } else if m.ten_backend == "SANE" {
            Some(GhiChu::ThuNghiem)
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
        if self.man.may.is_some() {
            CAO_HANG_MAY + KHE_HANG + CAO_THE
        } else {
            0.0
        }
    }

    fn ve_dau_vao(&mut self, ui: &mut egui::Ui, vung: Rect) -> Option<BamManDau> {
        self.man.may.as_ref()?;
        self.ve_hang_may(ui, vung);
        self.ve_hang_ho_so(ui, vung)
    }

    fn cao_khoi(&self) -> f32 {
        let banh = if self.lo_chua_luu().is_some() { CAO_BANG } else { 0.0 };
        let ghi = match self.ghi_chu() {
            Some(GhiChu::ThuNghiem) => CAO_GHI_CHU_MAC,
            Some(_) => CAO_GHI_CHU_VANG,
            None => 0.0,
        };
        banh + ghi + if banh > 0.0 && ghi > 0.0 { KHE_KHOI } else { 0.0 }
    }

    fn ve_khoi(&mut self, ui: &mut egui::Ui, vung: Rect) {
        let mut y = vung.top();
        if let Some(lo) = self.lo_chua_luu().cloned() {
            self.ve_bang_lo(ui, Rect::from_min_size(egui::pos2(vung.left(), y), egui::vec2(vung.width(), CAO_BANG)), &lo);
            y += CAO_BANG + KHE_KHOI;
        }
        match self.ghi_chu() {
            Some(GhiChu::ThuNghiem) => self.ve_ghi_chu_thu_nghiem(ui, Rect::from_min_size(egui::pos2(vung.left(), y), egui::vec2(vung.width(), CAO_GHI_CHU_MAC))),
            Some(k) => self.ve_ghi_chu_vang(ui, Rect::from_min_size(egui::pos2(vung.left(), y), egui::vec2(vung.width(), CAO_GHI_CHU_VANG)), k),
            None => {}
        }
    }

    fn tieu_de_gan_day(&self) -> (&'static str, &'static str) {
        ("Đã lưu gần đây", "bấm một dòng để mở thư mục")
    }

    fn nhan_phu(&self) -> Option<&'static str> {
        (self.man.ten_backend == "SANE").then_some("THỬ NGHIỆM")
    }
}

impl D1<'_> {
    /// "Máy:" + ô chọn máy (chip trạng thái, bấm mở danh sách) + "Tìm lại" + "Kiểm tra kết nối" + kết quả kiểm + gợi ý đặt giấy.
    fn ve_hang_may(&mut self, ui: &mut egui::Ui, vung: Rect) {
        let y = vung.top();
        nhan_trai(ui, Rect::from_min_size(egui::pos2(vung.left(), y), egui::vec2(58.0, CAO_HANG_MAY)), RichText::new("Máy:").size(12.5).color(Color32::from_gray(0x33)));
        let (cham, ten, phu) = match &self.man.ds_may {
            DsMay::ChuaDo | DsMay::DangDo => (XAM_NHAT, "Đang tìm máy quét…".to_string(), String::new()),
            DsMay::Co(_) => {
                let ten = self.man.ten_may().unwrap_or("Máy quét").to_string();
                if self.man.ten_backend == "SANE" {
                    (CHAM, ten, " · SANE · thử nghiệm".to_string())
                } else {
                    (XANH_LA, ten, format!(" · {} · sẵn sàng", self.man.ten_backend))
                }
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
        let chip = Rect::from_min_size(egui::pos2(vung.left() + LE_NHAN, y), egui::vec2(rong_chip, CAO_HANG_MAY));
        let bat_ds = !ds.is_empty();
        let ph = ui.interact(chip, ui.scope_id().with("sc_chon_may"), if bat_ds { Sense::click() } else { Sense::hover() });
        ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, bat_ds, "Máy quét"));
        let vien = if bat_ds && ph.hovered() { Color32::from_rgb(0x9a, 0xa0, 0xa6) } else { Color32::from_rgb(0xc9, 0xcc, 0xd1) };
        p.rect(chip, CAO_HANG_MAY / 2.0, Color32::WHITE, Stroke::new(1.0, vien), StrokeKind::Inside);
        let tam = egui::pos2(chip.left() + 16.0, chip.center().y);
        p.circle_filled(tam, 7.0, cham.gamma_multiply(0.18));
        p.circle_filled(tam, 4.0, cham);
        let mau_chu = |c: Color32| if bat_ds { c } else { c.gamma_multiply(0.8) };
        ui.scope_builder(egui::UiBuilder::new().max_rect(Rect::from_min_size(egui::pos2(chip.left() + 27.0, y), egui::vec2(rong_chip - 27.0 - 22.0, CAO_HANG_MAY))).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
            let mut job = egui::text::LayoutJob::default();
            job.append(ten_cat.text(), 0.0, egui::TextFormat { font_id: font(12.5, false), color: mau_chu(MD_CHU), ..Default::default() });
            job.append(&phu, 0.0, egui::TextFormat { font_id: font(12.5, false), color: MD_CHU_PHU, ..Default::default() });
            ui.add(egui::Label::new(job).selectable(false));
        });
        if bat_ds {
            icon_svg::ve(ui, Rect::from_center_size(egui::pos2(chip.right() - 18.0, chip.center().y), egui::vec2(8.0, 8.0)), "caret", Some(Color32::from_rgb(0x4b, 0x55, 0x63)));
        }
        if ph.has_focus() {
            p.rect_stroke(chip, CAO_HANG_MAY / 2.0, Stroke::new(2.0, MD_XANH), StrokeKind::Inside);
        }
        let ph = if bat_ds { ph.on_hover_cursor(egui::CursorIcon::PointingHand) } else { ph };
        let mut chon = None;
        if bat_ds {
            let rong_ds = chip.width();
            egui::Popup::menu(&ph).show(|ui| {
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
        let tim_lai = Nut::moi("Tìm lại").icon("lam_moi").bat(!dang_ban);
        let x_tim = chip.right() + 8.0;
        let y_nut = y + (CAO_HANG_MAY - tim_lai.cao) / 2.0;
        if nut::ve(ui, egui::pos2(x_tim, y_nut), &tim_lai, "sc_tim_lai").clicked() {
            self.man.tim_may(ui.ctx());
        }
        let kiem = Nut::moi(if self.man.dang_kiem_tra() { "Đang kiểm…" } else { "Kiểm tra kết nối" }).icon("ket_noi").bat(!dang_ban && bat_ds);
        let x_kiem = x_tim + nut::rong(ui, &tim_lai) + 8.0;
        if nut::ve(ui, egui::pos2(x_kiem, y_nut), &kiem, "sc_kiem_tra").clicked() {
            self.man.kiem_tra_ket_noi(ui.ctx());
        }
        let x_het_nut = x_kiem + nut::rong(ui, &kiem);

        let goi_y = p.layout_no_wrap("Đặt giấy úp mặt in xuống, đầu trang vào trước".into(), font(12.0, false), MD_CHU_PHU);
        let mut ve_goi_y = true;
        if let Some((mau, chu)) = self.man.ket_qua_kiem_tra_hien() {
            let x_kq = x_het_nut + 12.0;
            let rong_kq = p.layout_no_wrap(chu.clone(), font(12.0, false), mau).size().x + 14.0;
            // Gợi ý đặt giấy nhường chỗ khi hai thứ không vừa một hàng
            ve_goi_y = x_kq + rong_kq + 16.0 <= vung.right() - goi_y.size().x;
            let toi_da = if ve_goi_y { rong_kq } else { (vung.right() - x_kq).min(rong_kq) };
            p.circle_filled(egui::pos2(x_kq + 4.0, y + CAO_HANG_MAY / 2.0), 3.5, mau);
            ui.scope_builder(egui::UiBuilder::new().max_rect(Rect::from_min_size(egui::pos2(x_kq + 14.0, y), egui::vec2((toi_da - 14.0).max(20.0), CAO_HANG_MAY))).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
                ui.add(egui::Label::new(RichText::new(&chu).size(12.0).color(mau)).truncate()).on_hover_text(&chu);
            });
        }
        if ve_goi_y {
            p.galley(egui::pos2(vung.right() - goi_y.size().x, y + CAO_HANG_MAY / 2.0 - goi_y.size().y / 2.0), goi_y, Color32::PLACEHOLDER);
        }
    }

    /// "Hồ sơ:" + hai thẻ hồ sơ + thẻ Tùy chỉnh + nút Quét.
    fn ve_hang_ho_so(&mut self, ui: &mut egui::Ui, vung: Rect) -> Option<BamManDau> {
        let y = vung.top() + CAO_HANG_MAY + KHE_HANG;
        nhan_trai(ui, Rect::from_min_size(egui::pos2(vung.left(), y + 1.0), egui::vec2(58.0, CAO_HANG_MAY)), RichText::new("Hồ sơ:").size(12.5).color(Color32::from_gray(0x33)));
        let x0 = vung.left() + LE_NHAN;
        let rong_the = ((vung.width() - LE_NHAN - RONG_NUT_QUET - 3.0 * KHE_THE) / 3.0).max(60.0);
        // Thẻ hồ sơ: hồ sơ đang chọn + một hồ sơ khác (nếu có), theo thứ tự trong danh sách
        let mut hien: Vec<usize> = vec![self.man.chon];
        if let Some(khac) = (0..self.man.ho_so.len()).find(|&i| i != self.man.chon) {
            hien.push(khac);
        }
        hien.sort_unstable();
        let mut x = x0;
        for &i in &hien {
            let r = Rect::from_min_size(egui::pos2(x, y), egui::vec2(rong_the, CAO_THE));
            x += rong_the + KHE_THE;
            self.ve_the_ho_so(ui, r, i);
        }
        let r_tuy = Rect::from_min_size(egui::pos2(x, y), egui::vec2(rong_the, CAO_THE));
        self.ve_the_tuy_chinh(ui, r_tuy);
        let r_quet = Rect::from_min_size(egui::pos2(vung.right() - RONG_NUT_QUET, y), egui::vec2(RONG_NUT_QUET, CAO_THE));
        self.ve_nut_quet(ui, r_quet).then_some(BamManDau::Lenh(NUT_QUET))
    }

    fn ve_the_ho_so(&mut self, ui: &mut egui::Ui, r: Rect, i: usize) {
        let h = &self.man.ho_so[i];
        let (ten, mo_ta, mac_dinh) = (super::ten_the(h), super::mo_ta_the(h), i == 0);
        let chon = i == self.man.chon;
        let ph = ui.interact(r, ui.scope_id().with(("sc_ho_so", i)), Sense::click());
        ph.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, chon, &ten));
        let p = ui.painter().clone();
        let (nen, vien) = if chon { (Color32::from_rgb(0xef, 0xf6, 0xff), Color32::from_rgb(0x93, 0xc5, 0xfd)) } else { (Color32::WHITE, if ph.hovered() { Color32::from_rgb(0x9a, 0xa0, 0xa6) } else { super::VIEN }) };
        p.rect(r, 6.0, nen, Stroke::new(1.0, vien), StrokeKind::Inside);
        let o = egui::pos2(r.left() + 17.0, r.top() + 17.0);
        p.circle(o, 7.0, Color32::WHITE, Stroke::new(1.5, if chon { XANH_NUT } else { Color32::from_rgb(0x9a, 0xa0, 0xa6) }));
        if chon {
            p.circle_filled(o, 4.0, XANH_NUT);
        }
        let x = r.left() + 30.0;
        let g_ten = p.layout_no_wrap(ten, font(12.5, true), MD_CHU);
        let cao_ten = g_ten.size().y;
        p.galley(egui::pos2(x, r.top() + 8.0), g_ten, Color32::PLACEHOLDER);
        let mut job = egui::text::LayoutJob::single_section(mo_ta, egui::TextFormat { font_id: font(11.0, false), color: MD_CHU_PHU, ..Default::default() });
        job.wrap = egui::text::TextWrapping { max_width: r.width() - 40.0, max_rows: 2, break_anywhere: false, overflow_character: Some('…') };
        let g_mo = p.layout_job(job);
        let y_mo = r.top() + 8.0 + cao_ten + 3.0;
        let cao_mo = g_mo.size().y;
        p.galley(egui::pos2(x, y_mo), g_mo, Color32::PLACEHOLDER);
        if mac_dinh {
            let g = p.layout_no_wrap("mặc định".into(), font(10.5, true), Color32::from_rgb(0x16, 0x65, 0x34));
            let tag = Rect::from_min_size(egui::pos2(x, y_mo + cao_mo + 3.0), egui::vec2(g.size().x + 12.0, 16.0));
            p.rect_filled(tag, 8.0, Color32::from_rgb(0xdc, 0xfc, 0xe7));
            p.galley(egui::pos2(tag.left() + 6.0, tag.center().y - g.size().y / 2.0), g, Color32::PLACEHOLDER);
        }
        if ph.has_focus() {
            p.rect_stroke(r, 6.0, Stroke::new(2.0, MD_XANH), StrokeKind::Inside);
        }
        if ph.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() && !chon {
            self.man.chon = i;
            self.man.chon_doi = true;
        }
    }

    fn ve_the_tuy_chinh(&mut self, ui: &mut egui::Ui, r: Rect) {
        let ph = ui.interact(r, ui.scope_id().with("sc_tuy_chinh"), Sense::click());
        ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Tùy chỉnh…"));
        let p = ui.painter().clone();
        p.rect_filled(r, 6.0, if ph.hovered() { Color32::from_rgb(0xf3, 0xf4, 0xf6) } else { Color32::from_rgb(0xfa, 0xfb, 0xfc) });
        crate::giao_dien::lich_su_mo::khung_net_dut(&p, r.shrink(0.5), Stroke::new(1.0, Color32::from_rgb(0xc9, 0xcc, 0xd1)));
        icon_svg::ve_net(ui, Rect::from_center_size(egui::pos2(r.left() + 17.0, r.top() + 16.0), egui::vec2(14.0, 14.0)), "ho_so", Some(MD_CHU), 1.5);
        p.text(egui::pos2(r.left() + 30.0, r.top() + 9.0), egui::Align2::LEFT_TOP, "Tùy chỉnh…", font(12.5, true), MD_CHU);
        p.text(egui::pos2(r.left() + 10.0, r.top() + 30.0), egui::Align2::LEFT_TOP, "Thêm, sửa hồ sơ ở", font(11.0, false), MD_CHU_PHU);
        p.text(egui::pos2(r.left() + 10.0, r.top() + 45.0), egui::Align2::LEFT_TOP, "Cấu hình › Scan Canon", font(11.0, false), MD_CHU_PHU);
        if ph.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            self.man.mo_cau_hinh = true;
        }
    }

    /// Nút Quét xanh đặc, cao bằng thẻ. Trả về `true` khi bấm (chỉ khi thấy máy).
    fn ve_nut_quet(&mut self, ui: &mut egui::Ui, r: Rect) -> bool {
        let bat = matches!(self.man.ds_may, DsMay::Co(_)) && !self.man.dang_kiem_tra();
        let ph = ui.interact(r, ui.scope_id().with("sc_nut_quet"), if bat { Sense::click() } else { Sense::hover() });
        ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, bat, NUT_QUET));
        let mo = |c: Color32| if bat { c } else { c.gamma_multiply(0.4) };
        let p = ui.painter().clone();
        p.rect_filled(r, 6.0, mo(if ph.hovered() && bat { Color32::from_rgb(0x1d, 0x4f, 0xd7) } else { XANH_NUT }));
        icon_svg::ve_net(ui, Rect::from_center_size(egui::pos2(r.center().x, r.top() + 16.0), egui::vec2(18.0, 18.0)), "quet", Some(mo(Color32::WHITE)), 1.4);
        p.text(egui::pos2(r.center().x, r.top() + 36.0), egui::Align2::CENTER_CENTER, NUT_QUET, font(14.0, true), mo(Color32::WHITE));
        p.text(egui::pos2(r.center().x, r.top() + 53.0), egui::Align2::CENTER_CENTER, "F5", font(11.0, false), mo(Color32::from_white_alpha(0xd9)));
        if ph.has_focus() {
            p.rect_stroke(r, 6.0, Stroke::new(2.0, MD_XANH), StrokeKind::Inside);
        }
        bat && ph.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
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
            ui.add(egui::Label::new(RichText::new(tieu).size(13.0).color(MD_CHU).dam()).truncate());
            ui.add(egui::Label::new(RichText::new(phu).size(11.5).color(MD_CHU_PHU)).truncate());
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
            GhiChu::KhongHoTro => ("Scan Canon chưa hỗ trợ trên macOS".to_string(), "Dùng Scan Canon trên Windows với cùng máy DR-G1130 / DR-G1100.".to_string()),
            _ => {
                let ly_do = match &self.man.ds_may {
                    DsMay::Loi(l) => l.chu(),
                    _ => String::new(),
                };
                ("Chưa kết nối được máy quét".to_string(), format!("{ly_do} Nếu chưa có, cài trình điều khiển Canon (TWAIN) rồi bấm Tìm lại."))
            }
        };
        ui.scope_builder(egui::UiBuilder::new().max_rect(Rect::from_min_max(egui::pos2(r.left() + 46.0, r.top() + 10.0), egui::pos2(r.right() - 14.0, r.bottom() - 6.0))), |ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            ui.add(egui::Label::new(RichText::new(tieu).size(13.0).color(MD_CHU).dam()));
            ui.add(egui::Label::new(RichText::new(noi_dung).size(12.0).color(MD_CHU_PHU)).wrap());
        });
    }

    fn ve_ghi_chu_thu_nghiem(&mut self, ui: &mut egui::Ui, r: Rect) {
        let p = ui.painter().clone();
        p.rect(r, 8.0, MD_NEN_RE, Stroke::new(1.0, Color32::from_rgb(0xbc, 0xd3, 0xf5)), StrokeKind::Inside);
        icon_svg::ve_net(ui, Rect::from_center_size(egui::pos2(r.left() + 24.0, r.top() + 24.0), egui::vec2(20.0, 20.0)), "thong_tin", Some(MD_XANH), 1.4);
        let sa = self.man.duong_scanimage.as_ref().map(|d| d.display().to_string());
        let may = match &self.man.ds_may {
            DsMay::Co(ds) => ds.first().map(|t| format!("{} ({})", t.ma, t.ten)),
            _ => None,
        };
        ui.scope_builder(egui::UiBuilder::new().max_rect(Rect::from_min_max(egui::pos2(r.left() + 46.0, r.top() + 10.0), egui::pos2(r.right() - 14.0, r.bottom() - 6.0))), |ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            ui.add(
                egui::Label::new({
                    let mut job = egui::text::LayoutJob::default();
                    job.append("Scan Canon trên macOS đang thử nghiệm. ", 0.0, egui::TextFormat { font_id: font(12.5, true), color: MD_CHU, ..Default::default() });
                    job.append("App dùng SANE (scanimage) có sẵn trên máy; tốc độ có thể thấp hơn bản Windows.", 0.0, egui::TextFormat { font_id: font(12.5, false), color: MD_CHU, ..Default::default() });
                    job
                })
                .wrap(),
            );
            for (nhan, kq) in [("scanimage", sa), ("Máy", may)] {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let (nhan_o, _) = ui.allocate_exact_size(egui::vec2(70.0, 16.0), Sense::hover());
                    ui.painter().text(nhan_o.left_center(), egui::Align2::LEFT_CENTER, nhan, font(12.0, false), MD_CHU_PHU);
                    match kq {
                        Some(c) => {
                            let (o, _) = ui.allocate_exact_size(egui::vec2(14.0, 14.0), Sense::hover());
                            icon_svg::ve(ui, o, "tt_xong", None);
                            ui.label(RichText::new(c).size(12.0).color(MD_CHU))
                        }
                        None => ui.label(RichText::new("chưa thấy").size(12.0).color(DO)),
                    };
                });
            }
            ui.add(egui::Label::new(RichText::new("Gặp lỗi: gửi log ở Trợ giúp › Thông tin. Thiếu scanimage thì cài bằng: brew install sane-backends").size(12.0).color(MD_CHU_PHU)).wrap());
        });
    }
}
