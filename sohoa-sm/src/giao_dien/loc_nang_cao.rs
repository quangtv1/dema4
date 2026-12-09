//! Lọc nâng cao dùng chung (Xóa ghim: danh sách file; Tách văn bản: danh sách hồ sơ): điều kiện (khổ A0–A7, chiều, dải
//! trang), hàm khớp, tìm tên không dấu và khối vẽ ở đáy cột trái.
//!
//! Khối vẽ theo kiểu Xóa ghim (prototype đã chốt): hàng 30 px gồm ô bật / tắt · "Lọc nâng cao" đậm (+ "· đang lọc") ·
//! mũi thu / mở; mở ra: khổ (lưới 4 cột), chiều, dải trang, ghi chú, nút Bỏ lọc / Áp dụng. Chỉ áp khi bấm Áp dụng;
//! tắt ô thì giữ điều kiện đã áp nhưng không lọc. Ô Tìm kiếm (tuỳ màn) nằm ở đầu khối.

use eframe::egui::{self, Color32, Rect, Sense, Stroke};
use unicode_normalization::UnicodeNormalization;

use crate::chuc_nang::xoa_ghim::gui::thiet_ke as tk;
use crate::chuc_nang::xoa_ghim::gui::widget::{self, font, font_dam};
use crate::chung::pdf::dem::QuyTac;
use crate::giao_dien::icon_svg;

const KHO: [&str; 8] = ["A0", "A1", "A2", "A3", "A4", "A5", "A6", "A7"];
/// Hàng ô tick trong Lọc nâng cao (hộp 13–14 px + chữ 12,5); viết theo cỡ Vừa, dùng qua `tk::kh`.
const CAO_O_TICK: f32 = 18.0;

/// Điều kiện Lọc nâng cao: có trang khổ A0–A7 (đúng chiều) trong dải trang.
#[derive(Clone, Debug, PartialEq)]
pub struct LocNangCao {
    pub kho: [bool; 8],
    pub ngang: bool,
    pub doc: bool,
    pub dai: String,
}

impl Default for LocNangCao {
    fn default() -> Self {
        // Chọn hết: ô nào có trang trong các mục đang mở thì đều được tick (ô không có trang hiện mờ, bỏ tick)
        LocNangCao { kho: [true; 8], ngang: true, doc: true, dai: String::new() }
    }
}

/// Trạng thái khối Lọc nâng cao của 1 màn: điều kiện đang nhập, điều kiện đã áp, ô bật / tắt, thu / mở, cao đo được.
#[derive(Clone, Debug)]
pub struct TrangThaiLoc {
    pub nhap: LocNangCao,
    pub ap: Option<LocNangCao>,
    /// Ô bật / tắt: tắt thì giữ điều kiện đã áp nhưng không lọc.
    pub bat: bool,
    /// Khối đang mở rộng (mặc định thu gọn).
    pub mo: bool,
    /// Cao khối đo ở khung trước (danh sách chừa chỗ đúng bằng nó).
    pub cao: f32,
}

impl Default for TrangThaiLoc {
    fn default() -> Self {
        Self { nhap: LocNangCao::default(), ap: None, bat: true, mo: false, cao: 31.0 }
    }
}

impl TrangThaiLoc {
    /// Điều kiện đang có hiệu lực (đã áp và ô bật).
    pub fn dang_loc(&self) -> Option<&LocNangCao> {
        self.ap.as_ref().filter(|_| self.bat)
    }

    /// Về mặc định: bỏ điều kiện đang nhập và đã áp (giữ trạng thái thu / mở và ô bật).
    pub fn dat_lai(&mut self) {
        self.nhap = LocNangCao::default();
        self.ap = None;
    }

    /// Áp điều kiện đang nhập và bật lọc; trùng mặc định (chọn hết, không dải trang) = không lọc.
    fn ap_dung(&mut self) {
        self.bat = true;
        self.ap = (self.nhap != LocNangCao::default()).then(|| self.nhap.clone());
    }
}

/// Số trang + cỡ (rộng, cao — điểm PDF, như màn Đếm) từng trang của 1 mục (file / hồ sơ). Khổ tính lúc lọc theo quy tắc
/// Cấu hình › Đếm trang A4 đang dùng (đổi ranh giới không phải đọc lại).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ThongTinFile {
    pub so_trang: u32,
    pub trang: Vec<(f64, f64)>,
}

impl ThongTinFile {
    /// (khổ A0..A7, ngang?) từng trang theo quy tắc `qt` — như màn Đếm: khổ theo cạnh dài, ngang khi rộng > cao.
    pub fn kho_chieu<'a>(&'a self, qt: &'a QuyTac) -> impl Iterator<Item = (usize, bool)> + 'a {
        self.trang.iter().map(move |&(w, h)| (qt.kho(w, h), w > h))
    }
}

/// "1-3, 7, >10, <=5" → bộ kiểm số (`None` = chuỗi trống / không hiểu).
pub fn khop_so(txt: &str) -> Option<Box<dyn Fn(u32) -> bool>> {
    let mut ds: Vec<Box<dyn Fn(u32) -> bool>> = Vec::new();
    for p in txt.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        let so = |s: &str| s.trim().parse::<u32>().ok();
        if let Some((a, b)) = p.split_once('-') {
            if let (Some(a), Some(b)) = (so(a), so(b)) {
                ds.push(Box::new(move |n| n >= a && n <= b));
            }
        } else if let Some(r) = p.strip_prefix(">=") {
            if let Some(a) = so(r) {
                ds.push(Box::new(move |n| n >= a));
            }
        } else if let Some(r) = p.strip_prefix("<=") {
            if let Some(a) = so(r) {
                ds.push(Box::new(move |n| n <= a));
            }
        } else if let Some(r) = p.strip_prefix('>') {
            if let Some(a) = so(r) {
                ds.push(Box::new(move |n| n > a));
            }
        } else if let Some(r) = p.strip_prefix('<') {
            if let Some(a) = so(r) {
                ds.push(Box::new(move |n| n < a));
            }
        } else if let Some(a) = so(p) {
            ds.push(Box::new(move |n| n == a));
        }
    }
    if ds.is_empty() {
        None
    } else {
        Some(Box::new(move |n| ds.iter().any(|f| f(n))))
    }
}

/// Mục có ≥ 1 trang (trong dải) khớp khổ + chiều đã chọn; khổ theo quy tắc Đếm trang A4 `qt`.
pub fn khop_nang_cao(tt: &ThongTinFile, l: &LocNangCao, qt: &QuyTac) -> bool {
    let trong = khop_so(&l.dai);
    tt.kho_chieu(qt).enumerate().any(|(i, (kho, ngang))| trong.as_ref().is_none_or(|f| f(i as u32 + 1)) && l.kho.get(kho).copied().unwrap_or(false) && if ngang { l.ngang } else { l.doc })
}

/// Khổ (A0..A7) và chiều (ngang, dọc) **có mặt** trong các mục đã đọc — ô lọc không có trang nào thì mờ.
pub fn co_mat(ds: &[Option<ThongTinFile>], qt: &QuyTac) -> ([bool; 8], bool, bool) {
    let (kho, ngang, doc) = dem_file(ds, qt);
    (kho.map(|n| n > 0), ngang > 0, doc > 0)
}

/// Số mục có ít nhất 1 trang mỗi khổ (A0..A7), có trang ngang, có trang dọc — hiện cạnh từng ô lọc.
pub fn dem_file(ds: &[Option<ThongTinFile>], qt: &QuyTac) -> ([usize; 8], usize, usize) {
    let (mut kho, mut ngang, mut doc) = ([0usize; 8], 0, 0);
    for t in ds.iter().flatten() {
        let (mut k1, mut n1, mut d1) = ([false; 8], false, false);
        for (k, n) in t.kho_chieu(qt) {
            k1[k] = true;
            if n {
                n1 = true;
            } else {
                d1 = true;
            }
        }
        for (a, b) in kho.iter_mut().zip(k1) {
            *a += b as usize;
        }
        ngang += n1 as usize;
        doc += d1 as usize;
    }
    (kho, ngang, doc)
}

/// Chuẩn hoá để so tên: bỏ dấu (đ → d), không phân biệt hoa thường.
pub fn chuan_tim(s: &str) -> String {
    s.nfd().filter(|c| !('\u{300}'..='\u{36F}').contains(c)).flat_map(char::to_lowercase).map(|c| if c == 'đ' { 'd' } else { c }).collect()
}

/// Tên khớp chuỗi tìm (không dấu, không phân biệt hoa thường); chuỗi tìm trống = khớp hết.
pub fn khop_ten(ten: &str, tim: &str) -> bool {
    let q = chuan_tim(tim.trim());
    q.is_empty() || chuan_tim(ten).contains(&q)
}

/// Tham số 1 lần vẽ khối.
pub struct ThongSoKhoi<'a> {
    /// Tên mục đang lọc, viết thường ("file", "hồ sơ") — dùng trong chú thích.
    pub don_vi: &'a str,
    /// Khổ / chiều có mặt trong các mục đang mở; `None` = chưa có dữ liệu trang → chỉ vẽ ô Tìm kiếm.
    pub co_mat: Option<([bool; 8], bool, bool)>,
    /// Ô Tìm kiếm ở đầu khối: (chuỗi tìm, nhãn). `None` = màn không dùng ô này trong khối.
    pub tim: Option<(&'a mut String, &'a str)>,
    /// "x / y" mục khớp (chỉ truyền khi đang lọc).
    pub dem: Option<(usize, usize)>,
}

/// Vẽ khối ở đáy cột (đo cao vào `tt.cao`): Tìm kiếm (nếu có) rồi hàng Lọc nâng cao và phần mở rộng.
pub fn ve(ui: &mut egui::Ui, tt: &mut TrangThaiLoc, ts: ThongSoKhoi<'_>) {
    let cao = ui
        .scope(|ui| {
            widget::ap_kieu(ui);
            ve_khoi(ui, tt, ts);
        })
        .response
        .rect
        .height();
    if (cao - tt.cao).abs() > 0.5 {
        tt.cao = cao;
        ui.ctx().request_repaint();
    }
}

fn ve_khoi(ui: &mut egui::Ui, tt: &mut TrangThaiLoc, ts: ThongSoKhoi<'_>) {
    let o = ui.available_rect_before_wrap();
    if !widget::la_red_hat() {
        ui.painter().rect_filled(o, 0.0, tk::NEN_HANG_SAP);
    }
    ui.painter().hline(o.x_range(), o.top() + 0.5, Stroke::new(1.0, tk::VIEN_KHUNG));
    let ThongSoKhoi { don_vi, co_mat, tim, dem } = ts;
    if let Some((chuoi, nhan)) = tim {
        o_tim(ui, chuoi, nhan);
    }
    if let Some((x, y)) = dem {
        ui.horizontal(|ui| {
            ui.add_space(10.0);
            ui.label(egui::RichText::new(format!("{x} / {y} {don_vi}")).font(font(tk::CHU_NHO)).color(tk::CHU_PHU));
        });
        ui.add_space(2.0);
    }
    let Some((co_kho, co_ngang, co_doc)) = co_mat else { return };
    let (o_hang, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), tk::kh(30.0)), Sense::hover());
    let mut hang = ui.new_child(egui::UiBuilder::new().max_rect(o_hang.shrink2(egui::vec2(10.0, 0.0))).layout(egui::Layout::left_to_right(egui::Align::Center)));
    hang.spacing_mut().item_spacing.x = 0.0;
    let mut bat = tt.bat;
    let r = widget::tick(&mut hang, &mut bat, "");
    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, bat, "Bật / tắt lọc nâng cao"));
    if r.on_hover_text("Bật / tắt lọc nâng cao").changed() {
        tt.bat = bat;
    }
    hang.add_space(8.0);
    let mut job = egui::text::LayoutJob::default();
    job.append("Lọc nâng cao", 0.0, egui::TextFormat::simple(font_dam(tk::CHU_CO), tk::CHU));
    if tt.dang_loc().is_some() {
        job.append(" · đang lọc", 0.0, egui::TextFormat::simple(font(tk::CHU_CO), tk::XANH_DAM_CHU));
    }
    let o_mui = Rect::from_center_size(egui::pos2(o_hang.right() - 6.0 - 11.0, o_hang.center().y), egui::vec2(22.0, 22.0));
    let o_chu = Rect::from_min_max(egui::pos2(hang.cursor().min.x, o_hang.top()), egui::pos2(o_mui.left(), o_hang.bottom()));
    let ph_chu = hang.interact(o_chu, hang.scope_id().with("nc_chu"), Sense::click());
    let g = hang.painter().layout_job(job);
    hang.painter().galley(egui::pos2(o_chu.left(), o_hang.center().y - g.size().y / 2.0), g, tk::CHU);
    let ph_mui = hang.interact(o_mui, hang.scope_id().with("nc_mui"), Sense::click());
    // Mũi ⌄ 12 px #444; thu gọn: xoay 180°
    let anh = icon_svg::anh(hang.ctx(), "chev_xuong", None, egui::vec2(12.0, 12.0));
    let anh = if tt.mo { anh } else { anh.rotate(std::f32::consts::PI, egui::vec2(0.5, 0.5)) };
    anh.paint_at(&hang, Rect::from_center_size(o_mui.center(), egui::vec2(12.0, 12.0)));
    ph_mui.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, if tt.mo { "Thu gọn lọc nâng cao" } else { "Mở lọc nâng cao" }));
    if ph_mui.on_hover_text(if tt.mo { "Thu gọn" } else { "Mở rộng" }).clicked() || ph_chu.clicked() {
        tt.mo = !tt.mo;
    }
    if !tt.mo {
        return;
    }
    // Khổ / chiều không có trang nào trong các mục đang mở → ô mờ, không bấm được (khổ xếp theo quy tắc Đếm trang A4)
    let mut ap = false;
    let mut bo = false;
    let bat_loc = tt.bat;
    egui::Frame::new().inner_margin(egui::Margin { left: 12, right: 12, top: 2, bottom: 10 }).show(ui, |ui| {
        if !bat_loc {
            ui.disable();
            ui.multiply_opacity(0.5);
        }
        ui.spacing_mut().item_spacing.y = 6.0;
        let phu = |ui: &mut egui::Ui, t: &str, co: f32| ui.label(egui::RichText::new(t).font(font(co)).color(tk::CHU_PHU));
        phu(ui, "Có trang khổ:", tk::CHU_CO);
        // Lưới 4 cột, khe 4 × 8
        let rong_cot = ((ui.available_width() - 3.0 * 8.0) / 4.0).floor();
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            ui.spacing_mut().interact_size.y = tk::kh(CAO_O_TICK);
            for dong in KHO.chunks(4).enumerate() {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    for (j, k) in dong.1.iter().enumerate() {
                        let i = dong.0 * 4 + j;
                        let mut b = tt.nhap.kho[i] && co_kho[i];
                        let mau = if b { tk::CHU } else { tk::CHU_MO };
                        let (o, _) = ui.allocate_exact_size(egui::vec2(rong_cot, tk::kh(CAO_O_TICK)), Sense::hover());
                        let mut o_ui = ui.new_child(egui::UiBuilder::new().max_rect(o).layout(egui::Layout::left_to_right(egui::Align::Center)));
                        if !co_kho[i] {
                            o_ui.disable();
                        }
                        let r = widget::tick(&mut o_ui, &mut b, egui::RichText::new(*k).font(font(tk::CHU_CO)).color(mau));
                        if !co_kho[i] {
                            r.on_disabled_hover_text(format!("Không có trang {k} trong các {don_vi} đang mở"));
                        } else if r.changed() {
                            tt.nhap.kho[i] = b;
                        }
                    }
                });
            }
        });
        phu(ui, "Chiều trang:", tk::CHU_CO);
        ui.horizontal(|ui| {
            ui.spacing_mut().interact_size.y = tk::kh(CAO_O_TICK);
            ui.spacing_mut().item_spacing.x = 16.0;
            for (co, gt, ten) in [(co_ngang, &mut tt.nhap.ngang, "Ngang"), (co_doc, &mut tt.nhap.doc, "Dọc")] {
                let mut b = *gt && co;
                let r = o_tick(ui, co, ten, |ui| widget::tick(ui, &mut b, egui::RichText::new(ten).font(font(tk::CHU_CO))));
                if !co {
                    r.on_disabled_hover_text(format!("Không có trang {} trong các {don_vi} đang mở", ten.to_lowercase()));
                } else if r.changed() {
                    *gt = b;
                }
            }
        });
        phu(ui, "Trong dải trang:", tk::CHU_CO);
        let o = ui.add(egui::TextEdit::singleline(&mut tt.nhap.dai).hint_text("tất cả (vd: 1-5, 7, 10-15)").desired_width(f32::INFINITY).min_size(egui::vec2(0.0, tk::kh(tk::CAO_NUT))).margin(egui::Margin::symmetric(8, 0)).align(egui::Align2::LEFT_CENTER));
        o.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Trong dải trang"));
        // Enter trong ô dải trang = Áp dụng
        if o.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            ap = true;
        }
        phu(ui, &format!("Giữ {don_vi} có ít nhất 1 trang khớp các điều kiện trên."), tk::CHU_NHO);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let r = ui.add(egui::Button::new(egui::RichText::new("Áp dụng").font(font(tk::CHU_CO)).color(Color32::WHITE)).fill(widget::xanh()).stroke(Stroke::new(1.0, widget::xanh())).corner_radius(widget::bo_nut(tk::kh(24.0))).min_size(egui::vec2(0.0, tk::kh(24.0))));
            if r.clicked() {
                ap = true;
            }
            if tt.ap.is_some() && ui.add(egui::Button::new(egui::RichText::new("Bỏ lọc").font(font(tk::CHU_CO))).corner_radius(widget::bo_nut(tk::kh(24.0))).min_size(egui::vec2(0.0, tk::kh(24.0)))).clicked() {
                bo = true;
            }
        });
    });
    if ap {
        tt.ap_dung();
    } else if bo {
        tt.ap = None;
    }
}

/// Ô Tìm kiếm (kính lúp trong ô) ở đầu khối; Esc xoá chuỗi tìm.
fn o_tim(ui: &mut egui::Ui, chuoi: &mut String, nhan: &str) {
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.add_space(8.0);
        let rong = (ui.available_width() - 8.0).max(60.0);
        let te = ui.add(
            egui::TextEdit::singleline(chuoi)
                .hint_text(format!("{nhan}…"))
                .desired_width(rong)
                .min_size(egui::vec2(rong, tk::kh(tk::CAO_NUT)))
                .align(egui::Align2::LEFT_CENTER)
                .margin(egui::Margin { left: 24, right: 6, top: 0, bottom: 0 }),
        );
        icon_svg::ve(ui, Rect::from_min_size(egui::pos2(te.rect.left() + 7.0, te.rect.center().y - 6.0), egui::vec2(12.0, 12.0)), "kinh_lup", None);
        te.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, nhan));
        if te.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            chuoi.clear();
        }
    });
    ui.add_space(4.0);
}

/// 1 ô tick trong hàng tự xuống dòng: xin trước đúng bề rộng ô (hộp 14 + 6 + chữ) để hết chỗ thì xuống dòng
/// (ô con không biết cỡ trước thì `horizontal_wrapped` không xuống dòng được); `duoc` = false → mờ.
fn o_tick(ui: &mut egui::Ui, duoc: bool, chu: &str, ve: impl FnOnce(&mut egui::Ui) -> egui::Response) -> egui::Response {
    let rong = 20.0 + ui.painter().layout_no_wrap(chu.to_owned(), font(tk::CHU_CO), Color32::BLACK).size().x;
    ui.allocate_ui(egui::vec2(rong, tk::kh(20.0)), |ui| {
        if !duoc {
            ui.disable();
        }
        ve(ui)
    })
    .inner
}

#[cfg(test)]
mod tests {
    use super::*;

    const A4: (f64, f64) = (595.276, 841.89);
    const A3: (f64, f64) = (841.89, 1190.55);

    fn mot(trang: Vec<(f64, f64)>) -> ThongTinFile {
        ThongTinFile { so_trang: trang.len() as u32, trang }
    }

    #[test]
    fn khop_theo_kho_chieu_va_dai_trang() {
        let qt = QuyTac::default();
        // trang 1 A4 dọc, trang 2 A3 dọc, trang 3 A4 ngang
        let tt = mot(vec![A4, A3, (A4.1, A4.0)]);
        let mut l = LocNangCao::default();
        assert!(khop_nang_cao(&tt, &l, &qt), "chọn hết: khớp");
        l.kho = [false; 8];
        l.kho[3] = true;
        assert!(khop_nang_cao(&tt, &l, &qt), "có A3");
        l.dai = "1".into();
        assert!(!khop_nang_cao(&tt, &l, &qt), "A3 nằm ngoài dải trang 1");
        l.dai = "2-3".into();
        assert!(khop_nang_cao(&tt, &l, &qt));
        l.kho = [false; 8];
        l.kho[4] = true;
        l.ngang = false;
        l.dai = "3".into();
        assert!(!khop_nang_cao(&tt, &l, &qt), "trang 3 là A4 ngang, chỉ chọn dọc");
        l.ngang = true;
        assert!(khop_nang_cao(&tt, &l, &qt));
    }

    #[test]
    fn co_mat_va_dem_bo_qua_muc_chua_doc() {
        let qt = QuyTac::default();
        let (kho, ngang, doc) = co_mat(&[Some(mot(vec![A4, A3])), None], &qt);
        assert!(kho[4] && kho[3] && !kho[0]);
        assert!(!ngang && doc);
        assert_eq!(dem_file(&[Some(mot(vec![A4, A4])), Some(mot(vec![A3]))], &qt).0[4], 1, "đếm mục, không đếm trang");
    }

    #[test]
    fn khop_so_cac_dang() {
        let f = khop_so("1-3, 7, >10").unwrap();
        assert!(f(2) && f(7) && f(11) && !f(5) && !f(10));
        assert!(khop_so("  ").is_none() && khop_so("abc").is_none());
    }

    #[test]
    fn tim_khong_dau_khong_phan_biet_hoa_thuong() {
        assert!(khop_ten("Hồ Sơ Đất Đai 01.pdf", "ho so dat"));
        assert!(khop_ten("Hồ Sơ Đất Đai 01.pdf", "  ĐẤT đai "));
        assert!(khop_ten("ho so dat", "HỒ SƠ ĐẤT"));
        assert!(khop_ten("bất kỳ", ""));
        assert!(!khop_ten("Hồ Sơ Đất Đai", "nhà"));
    }

    #[test]
    fn trang_thai_ap_dung_bat_tat_va_mac_dinh() {
        let mut t = TrangThaiLoc::default();
        t.ap_dung();
        assert!(t.ap.is_none(), "trùng mặc định = không lọc");
        t.nhap.kho[0] = false;
        t.ap_dung();
        assert!(t.dang_loc().is_some());
        t.bat = false;
        assert!(t.dang_loc().is_none() && t.ap.is_some(), "tắt ô: giữ điều kiện nhưng không lọc");
        t.dat_lai();
        assert!(t.ap.is_none() && t.nhap == LocNangCao::default());
    }
}
