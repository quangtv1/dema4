//! Trang chủ mẫu Red Hat Console: dải đầu nền xanh nhạt có lưới chấm (logo Sao Mai động bên trái, tên bộ công cụ, lời mời
//! chọn chức năng) cố định; phần dưới cuộn dọc: dòng "Chức năng" + nút bút chì (sắp xếp), lưới 10 ô (icon màu nhấn + tên + tóm
//! tắt; chức năng đang phát triển nền xám, nhãn vàng trên mép ô), khối "Làm tiếp gần đây" (≤ 5 dòng) hoặc — khi chưa có
//! lịch sử — lưới 6 thông tin ngắn. Thanh đáy chung (`chan_trang`).

use eframe::egui::{self, Color32, Rect, Sense, Stroke, StrokeKind};

use super::{ChonChucNang, ChonTrangChu, TrangChu, CAC_O, O};
use crate::giao_dien::chu_de::{co, khung};
use crate::giao_dien::gan_day::{self, MucGanDay};
use crate::giao_dien::icon_svg;
use crate::giao_dien::rh;
use super::{chuan_thu_tu, luu_thu_tu};

const TIEU_DE: &str = "[sohoa-sm] bộ công cụ số hóa toàn trình";
/// Phần tên trong ngoặc của `TIEU_DE`, tô xanh.
const TIEU_DE_XANH: &str = "[sohoa-sm]";
const LOI_MOI: &str = "Chọn chức năng để bắt đầu, hoặc làm tiếp một việc gần đây.";
/// Cao tấm đầu: logo 64 + đệm 2 × 12.
const CAO_DAU: f32 = 88.0;
/// Khoảng từ mép cửa sổ tới các tấm nội dung (trái / phải).
const LE_NGANG: f32 = 14.0;
/// Đệm ngang bên trong tấm "Chức năng" và "Làm tiếp gần đây".
const DEM_TAM: f32 = 24.0;
const CAO_LOGO: f32 = 64.0;
const KHE_NGANG: f32 = 12.0;
const KHE_DOC: f32 = 12.0;
const CAO_O: f32 = 80.0;
/// Ô ngang (≤ 5 cột) hẹp hơn mức này thì bớt cột.
const RONG_O_MIN: f32 = 170.0;
/// Ô dọc (6–7 cột) hẹp hơn mức này thì bớt cột.
const RONG_O_DOC_MIN: f32 = 110.0;
/// Dòng tiêu đề của một tấm (cao bằng nút viên 34).
const CAO_TIEU_DE_LUOI: f32 = 34.0;
const CAO_DONG: f32 = 45.0;
/// Bề rộng lưới ô ở cửa sổ 1366 (dùng trong test bố cục).
#[cfg(test)]
const RONG_KHOI: f32 = 1262.0;

/// Số hàng ô cố định của lưới "Chức năng": ô thứ 2 × số cột trở đi ẩn khỏi Trang chủ.
const SO_HANG: usize = 2;
/// Dải chữ "Ẩn khỏi Trang chủ…" ngăn ô hiện và ô ẩn (chỉ ở chế độ Sắp xếp).
const CAO_DAI_AN: f32 = 30.0;

/// `toi_da` cột (người dùng chọn) khi đủ chỗ, bớt dần tới 2 khi ô hẹp hơn `RONG_O_MIN`.
fn so_cot(rong: f32, toi_da: usize) -> usize {
    (2..=toi_da.max(2)).rev().find(|&n| (rong - (n - 1) as f32 * KHE_NGANG) / n as f32 >= if n >= COT_O_DOC { RONG_O_DOC_MIN } else { RONG_O_MIN }).unwrap_or(2)
}

/// Từ số ô mỗi hàng này trở lên thì vẽ ô dọc: icon ở trên, tên ở dưới (bỏ dòng mô tả) để 6–7 ô vẫn vừa.
/// 5 ô trở xuống giữ ô ngang như prototype.
const COT_O_DOC: usize = 6;

/// Khe của `n` ô theo lưới `cot` cột, ô chia đều bề rộng `rong`, từ góc trên trái (`x0`, `y0`). Ô từ thứ `hien` trở
/// đi (ô ẩn) bắt đầu hàng mới, lùi xuống thêm `CAO_DAI_AN` để chừa chỗ cho dải ngăn.
fn vi_tri_o(x0: f32, y0: f32, rong: f32, cot: usize, n: usize, hien: usize) -> Vec<Rect> {
    let rong_o = (rong - (cot - 1) as f32 * KHE_NGANG) / cot as f32;
    let hang_hien = hien.div_ceil(cot);
    (0..n)
        .map(|i| {
            let (hang, cot_i, them) = if i < hien { (i / cot, i % cot, 0.0) } else { (hang_hien + (i - hien) / cot, (i - hien) % cot, khung(CAO_DAI_AN)) };
            Rect::from_min_size(egui::pos2(x0 + cot_i as f32 * (rong_o + KHE_NGANG), y0 + them + hang as f32 * (CAO_O + KHE_DOC)), egui::vec2(rong_o, CAO_O))
        })
        .collect()
}

/// Việc người dùng bấm ở dòng tiêu đề lưới.
#[derive(Clone, Copy, PartialEq, Eq)]
enum ViecTieuDe {
    Khong,
    VaoSua,
    MacDinh,
    Xong,
    /// Đổi số ô mỗi hàng.
    SoCot(usize),
}

/// Trạng thái vẽ một ô.
#[derive(Clone, Copy, Default)]
struct TrangThaiO {
    /// Ô dọc (icon trên, tên dưới) khi lưới từ `COT_O_DOC` cột.
    doc: bool,
    re: bool,
    focus: bool,
    sua: bool,
    /// Chỗ trống của ô đang kéo (nội dung ẩn).
    cho_trong: bool,
    /// Bóng đi theo con trỏ.
    bong: bool,
}

impl TrangChu {
    /// Vẽ Trang chủ Red Hat vào `ui` (đã có thanh menu phía trên).
    pub(super) fn ve_red_hat(&mut self, ui: &mut egui::Ui, gan: &[MucGanDay], mat: &[bool], thu_tu: &[String], so_cot_chon: usize) -> Option<ChonTrangChu> {
        crate::giao_dien::chan_trang::ve(ui, true);
        let mut chon = None;
        egui::CentralPanel::default().frame(egui::Frame::new().fill(rh::NEN)).show(ui, |ui| {
            let cao_nhin = ui.max_rect().height();
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| chon = self.noi_dung(ui, cao_nhin, gan, mat, thu_tu, so_cot_chon));
        });
        chon
    }

    /// Phần cuộn: tấm đầu, tấm "Chức năng" (dòng tiêu đề + lưới ô), tấm "Làm tiếp gần đây" kéo tới đáy khung nhìn.
    fn noi_dung(&mut self, ui: &mut egui::Ui, cao_nhin: f32, gan: &[MucGanDay], mat: &[bool], thu_tu: &[String], so_cot_chon: usize) -> Option<ChonTrangChu> {
        let ctx = ui.ctx().clone();
        let chuan = chuan_thu_tu(thu_tu);
        let vung = ui.max_rect();
        let rong_tam = (vung.width() - 2.0 * LE_NGANG).max(288.0);
        let x_tam = vung.center().x - rong_tam / 2.0;
        let top = ui.cursor().min.y;
        let mut chon = None;

        // Tấm đầu
        let o_dau = Rect::from_min_size(egui::pos2(x_tam, top + rh::KHE_TAM), egui::vec2(rong_tam, CAO_DAU));
        tam_dau(ui, o_dau);

        // Esc: đang kéo → huỷ lần kéo, ở lại chế độ sửa; không thì thoát chế độ sửa
        let esc = self.thu_tu_tam.is_some() && ctx.input(|i| i.key_pressed(egui::Key::Escape)) && !egui::Popup::is_any_open(&ctx);
        if esc {
            if let Some(k) = self.keo.take() {
                self.thu_tu_tam = Some(k.truoc);
                ctx.stop_dragging();
            } else {
                chon = self.thoat_sua_gui(&chuan);
            }
        }

        // Tấm "Chức năng": đệm trên 7, dòng tiêu đề 34, khe 12, lưới ô, đệm dưới 18
        let rong = rong_tam - 2.0 * DEM_TAM;
        let x0 = x_tam + DEM_TAM;
        let cot = so_cot(rong, so_cot_chon);
        let sua = self.thu_tu_tam.is_some();
        // Lưới cố định 2 hàng: ngoài chế độ Sắp xếp chỉ vẽ ô hiện; khi Sắp xếp vẽ cả ô ẩn (mờ, dưới dải ngăn) để kéo lên
        let hien = (SO_HANG * cot).min(CAC_O.len());
        let n_ve = if sua { CAC_O.len() } else { hien };
        let so_hang = n_ve.div_ceil(cot).max(1);
        let co_an = sua && hien < CAC_O.len();
        let cao_luoi = so_hang as f32 * CAO_O + (so_hang - 1) as f32 * KHE_DOC + if co_an { khung(CAO_DAI_AN) } else { 0.0 };
        let o_cn = Rect::from_min_size(egui::pos2(x_tam, o_dau.bottom() + rh::KHE_TAM), egui::vec2(rong_tam, 7.0 + khung(CAO_TIEU_DE_LUOI) + 12.0 + cao_luoi + 18.0));
        rh::tam(ui.painter(), o_cn);
        let mut y = o_cn.top() + 7.0;
        match self.dong_tieu_de(ui, x0, y, rong, so_cot_chon) {
            ViecTieuDe::SoCot(n) => chon = Some(ChonTrangChu::DoiSoCot(n as u8)),
            ViecTieuDe::VaoSua => self.thu_tu_tam = Some(chuan.clone()),
            ViecTieuDe::MacDinh => {
                self.thu_tu_tam = Some((0..CAC_O.len()).collect());
                self.keo = None;
                chon = Some(ChonTrangChu::MacDinh);
            }
            ViecTieuDe::Xong => chon = self.thoat_sua_gui(&chuan),
            ViecTieuDe::Khong => {}
        }
        y += khung(CAO_TIEU_DE_LUOI) + 12.0;

        // Lưới ô
        let mut thu_tu_ve = self.thu_tu_tam.clone().unwrap_or_else(|| chuan.clone());
        let khe = vi_tri_o(x0, y, rong, cot, CAC_O.len(), hien);
        if co_an {
            let y_dai = khe[hien - 1].bottom() + KHE_DOC;
            let g = ui.painter().layout_no_wrap(format!("Ẩn khỏi Trang chủ ({}) · vẫn mở được ở menu Chức năng · kéo lên trên để hiện", CAC_O.len() - hien), rh::chu(12.5), rh::CHU_PHU);
            let giua = y_dai + (khung(CAO_DAI_AN) - KHE_DOC) / 2.0;
            ui.painter().hline(egui::Rangef::new(x0 + g.size().x + 12.0, x0 + rong), giua, Stroke::new(1.0, rh::VIEN_NHAT));
            ui.painter().galley(egui::pos2(x0, giua - g.size().y / 2.0), g, rh::CHU_PHU);
        }
        let mut tra_loi: Vec<(usize, usize, egui::Response)> = Vec::new();
        for (vt, &oi) in thu_tu_ve.iter().enumerate().take(n_ve) {
            let o = &CAC_O[oi];
            let r = khe[vt];
            let id = ui.scope_id().with(("tc_o", o.khoa));
            let sense = if sua {
                Sense::click_and_drag()
            } else if o.cn.is_some() {
                Sense::click()
            } else {
                Sense::hover()
            };
            let ph = ui.interact(r, id, sense);
            ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, o.ten));
            if sua {
                // Mũi tên ← → là lệnh đổi chỗ của ô, không để egui dời focus sang ô bên cạnh
                ui.memory_mut(|m| m.set_focus_lock_filter(id, egui::EventFilter { horizontal_arrows: true, ..Default::default() }));
            }
            let tt = TrangThaiO { doc: cot >= COT_O_DOC, re: ph.hovered(), focus: ph.has_focus(), sua, cho_trong: self.keo.as_ref().is_some_and(|k| k.khoa == o.khoa), bong: false };
            ve_o(ui, r, o, tt);
            if vt >= hien {
                // Ô ẩn khỏi Trang chủ: phủ mờ
                ui.painter().rect_filled(r, 14.0, Color32::from_rgba_unmultiplied(255, 255, 255, 150));
            }
            if sua {
                if ph.hovered() {
                    ctx.set_cursor_icon(if ph.dragged() { egui::CursorIcon::Grabbing } else { egui::CursorIcon::Grab });
                }
            } else if let Some(cn) = o.cn {
                if ph.clone().on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    chon = Some(ChonTrangChu::ChucNang(cn));
                }
            } else {
                ph.clone().on_hover_text(format!("{} đang phát triển", o.ten));
            }
            tra_loi.push((vt, oi, ph));
        }
        if sua {
            if let Some(c) = self.sua_o(ui, &khe, &mut thu_tu_ve, &tra_loi) {
                chon = Some(c);
            }
            if self.thu_tu_tam.is_some() {
                self.thu_tu_tam = Some(thu_tu_ve);
            }
            self.ve_bong(&ctx, ui.scope_id().with("tc_bong"), khe.first().map_or(egui::Vec2::ZERO, |r| r.size()), cot >= COT_O_DOC);
        }

        // Tấm "Làm tiếp gần đây": đệm 12 / 24 / 8, kéo tới đáy khung nhìn (ít nhất đủ các dòng)
        let y_gd = o_cn.bottom() + rh::KHE_TAM;
        let cao_trong = 12.0 + khung(24.0) + 8.0 + if gan.is_empty() { khung(58.0) } else { gan.len() as f32 * khung(CAO_DONG) } + 8.0;
        let o_gd = Rect::from_min_size(egui::pos2(x_tam, y_gd), egui::vec2(rong_tam, cao_trong.max(top + cao_nhin - y_gd)));
        rh::tam(ui.painter(), o_gd);
        if let Some(c) = khoi_gan_day(ui, o_gd, gan, mat) {
            chon = Some(c);
        }
        ui.allocate_space(egui::vec2(vung.width(), o_gd.bottom() - top));
        chon
    }

    /// Bóng của ô đang kéo, đi theo con trỏ (lớp nổi).
    fn ve_bong(&self, ctx: &egui::Context, id: egui::Id, kich: egui::Vec2, doc: bool) {
        let (Some(k), Some(p)) = (&self.keo, ctx.pointer_interact_pos()) else { return };
        let Some(o) = CAC_O.iter().find(|o| o.khoa == k.khoa) else { return };
        egui::Area::new(id).order(egui::Order::Tooltip).fixed_pos(p - k.lech).interactable(false).show(ctx, |ui| {
            let (r, _) = ui.allocate_exact_size(kich, Sense::hover());
            ui.painter().add(egui::Shadow { offset: [0, 8], blur: 20, spread: 0, color: Color32::from_rgba_unmultiplied(16, 24, 40, 46) }.as_shape(r, 14.0));
            ve_o(ui, r, o, TrangThaiO { doc, sua: true, bong: true, ..Default::default() });
        });
    }

    /// Dòng "Chức năng" + nút viên "Sắp xếp"; ở chế độ sửa: hướng dẫn + "Về mặc định" + nút viên xanh "Xong".
    fn dong_tieu_de(&self, ui: &mut egui::Ui, x0: f32, y: f32, rong: f32, so_cot_chon: usize) -> ViecTieuDe {
        let p = ui.painter().clone();
        let giua = y + khung(CAO_TIEU_DE_LUOI) / 2.0;
        let phai = x0 + rong;
        let mut viec = ViecTieuDe::Khong;
        let g = p.layout_no_wrap("Chức năng".into(), rh::dam(17.0), rh::CHU);
        let x_goi_y = x0 + g.size().x + 10.0;
        p.galley(egui::pos2(x0, giua - g.size().y / 2.0), g, rh::CHU);
        let f_nut = rh::chu(13.5);
        if self.thu_tu_tam.is_none() {
            // Chỉ icon bút chì, không viền; rê chuột: nền xám nhạt tròn
            let r = Rect::from_center_size(egui::pos2(phai - 16.0, giua), egui::vec2(32.0, 32.0));
            let id = ui.scope_id().with("tc_but_chi");
            let ph = ui.interact(r, id.with("nhan"), Sense::hover());
            ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, "Sắp xếp"));
            let ph = ui.interact(r, id, Sense::click());
            ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Sắp xếp chức năng"));
            if ph.hovered() {
                p.circle_filled(r.center(), 16.0, rh::XAM_NEN);
            }
            icon_svg::ve_net(ui, Rect::from_center_size(r.center(), egui::vec2(18.0, 18.0)), "rh_ten", Some(if ph.hovered() { rh::CHU } else { rh::CHU_VUA }), 1.7);
            if ph.on_hover_text("Sắp xếp chức năng").on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                viec = ViecTieuDe::VaoSua;
            }
        } else {
            let b = p.layout_no_wrap("Kéo thả để sắp xếp · ← → · Esc để thoát".into(), rh::chu(13.0), rh::CHU_PHU);
            p.galley(egui::pos2(x_goi_y, giua - b.size().y / 2.0), b, rh::CHU_PHU);
            let w = rh::rong_nut(&p, "Xong", &f_nut, Some(15.0), 16.0);
            let xong = Rect::from_min_size(egui::pos2(phai - w, y), egui::vec2(w, khung(CAO_TIEU_DE_LUOI)));
            if rh::nut(ui, xong, ui.scope_id().with("tc_xong"), "Xong", Some(("rh_ten", 15.0)), f_nut, rh::KieuNut::Chinh, true).clicked() {
                viec = ViecTieuDe::Xong;
            }
            let g = p.layout_no_wrap("Về mặc định".into(), rh::chu(13.0), rh::XANH);
            let goc = egui::pos2(xong.left() - 8.0 - 4.0 - g.size().x, giua - g.size().y / 2.0);
            if rh::link(ui, goc, ui.scope_id().with("tc_mac_dinh"), "Về mặc định", rh::chu(13.0)).clicked() {
                viec = ViecTieuDe::MacDinh;
            }
            // "Ô mỗi hàng  − 5 +": ít ô thì ô to, các chức năng cuối bị ẩn; nhiều ô thì ô nhỏ, hiện đủ
            let (min, max) = (crate::chung::cau_hinh::TC_SO_COT.0 as usize, crate::chung::cau_hinh::TC_SO_COT.2 as usize);
            let cao = khung(28.0);
            let o_cong = Rect::from_min_size(egui::pos2(goc.x - 20.0 - cao, giua - cao / 2.0), egui::vec2(cao, cao));
            let so = p.layout_no_wrap(so_cot_chon.to_string(), rh::dam(14.0), rh::CHU);
            let o_so = Rect::from_center_size(egui::pos2(o_cong.left() - 6.0 - so.size().x.max(10.0) / 2.0, giua), egui::vec2(so.size().x.max(10.0), cao));
            let o_tru = Rect::from_min_size(egui::pos2(o_so.left() - 6.0 - cao, giua - cao / 2.0), egui::vec2(cao, cao));
            let nhan = p.layout_no_wrap("Ô mỗi hàng".into(), rh::chu(13.0), rh::CHU_VUA);
            let x_nhan = o_tru.left() - 8.0 - nhan.size().x;
            if x_nhan > x_goi_y + 8.0 {
                p.galley(egui::pos2(x_nhan, giua - nhan.size().y / 2.0), nhan, rh::CHU_VUA);
            }
            p.galley(egui::pos2(o_so.center().x - so.size().x / 2.0, giua - so.size().y / 2.0), so, rh::CHU);
            let nut_tron = |o: Rect, chu: &str, ten: &str, bat: bool| -> bool {
                let ph = ui.interact(o, ui.scope_id().with(("tc_so_cot", chu)), if bat { Sense::click() } else { Sense::hover() });
                ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, bat, ten));
                let vien = if bat && ph.hovered() { rh::XANH } else { Color32::from_rgb(0xc7, 0xc7, 0xc7) };
                p.circle(o.center(), o.width() / 2.0, Color32::WHITE, Stroke::new(1.0, vien));
                p.text(o.center(), egui::Align2::CENTER_CENTER, chu, rh::dam(15.0), if bat { rh::CHU } else { rh::CHU_MO });
                bat && ph.on_hover_text(ten).on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
            };
            if nut_tron(o_tru, "−", "Bớt ô mỗi hàng (ô to hơn)", so_cot_chon > min) {
                viec = ViecTieuDe::SoCot(so_cot_chon - 1);
            }
            if nut_tron(o_cong, "+", "Thêm ô mỗi hàng (ô nhỏ hơn)", so_cot_chon < max) {
                viec = ViecTieuDe::SoCot(so_cot_chon + 1);
            }
        }
        viec
    }
}

/// Tấm đầu: tấm trắng bo 16 có quầng xanh nhạt ở góc trên phải; logo Sao Mai động cao 64, tên bộ công cụ (phần trong
/// ngoặc tô xanh) và lời mời; bên phải hai nút viên "Hướng dẫn", "Cấu hình".
fn tam_dau(ui: &egui::Ui, r: Rect) {
    let p = ui.painter_at(r);
    rh::tam(&p, r);
    // Quầng sáng: elip 420 × 300, tâm lệch ra ngoài góc trên phải; phần tràn ra ngoài góc bo được tô lại màu nền trang
    let tam = egui::pos2(r.right() - 150.0, r.top() + 60.0);
    let mut luoi = egui::Mesh::default();
    luoi.colored_vertex(tam, rh::XANH_NHAT);
    const N: usize = 48;
    for i in 0..=N {
        let a = i as f32 / N as f32 * std::f32::consts::TAU;
        luoi.colored_vertex(egui::pos2(tam.x + 210.0 * a.cos(), tam.y + 150.0 * a.sin()), Color32::from_rgba_unmultiplied(0xe0, 0xf0, 0xff, 0));
    }
    for i in 0..N as u32 {
        luoi.add_triangle(0, i + 1, i + 2);
    }
    p.add(luoi);
    goc_ngoai(&p, r, rh::bo_tam(), rh::NEN);

    let kich = crate::giao_dien::logo_sao_mai::kich(CAO_LOGO * crate::giao_dien::logo_sao_mai::KICH[0] / crate::giao_dien::logo_sao_mai::KICH[1]);
    let o_logo = Rect::from_min_size(egui::pos2(r.left() + 28.0, r.center().y - kich.y / 2.0), kich);
    crate::giao_dien::logo_sao_mai::ve(&p, o_logo);
    let ph = ui.interact(o_logo, ui.scope_id().with("tc_logo"), Sense::click()).on_hover_text("saomaiso.com");
    if ph.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
        ui.ctx().open_url(egui::OpenUrl::new_tab(crate::giao_dien::logo_sao_mai::WEBSITE));
    }
    // Tên: "[sohoa-sm]" xanh, phần còn lại đen
    let mut job = egui::text::LayoutJob::default();
    let dinh = |mau: Color32| egui::TextFormat { font_id: rh::dam(26.0), color: mau, ..Default::default() };
    job.append(TIEU_DE_XANH, 0.0, dinh(rh::XANH));
    job.append(TIEU_DE.trim_start_matches(TIEU_DE_XANH), 0.0, dinh(rh::CHU));
    let ten = p.layout_job(job);
    let moi = p.layout_no_wrap(LOI_MOI.into(), rh::chu(14.5), rh::CHU_VUA);
    let x_chu = o_logo.right() + 20.0;
    let y_chu = r.center().y - (ten.size().y + 4.0 + moi.size().y) / 2.0;
    let o_ten = Rect::from_min_size(egui::pos2(x_chu, y_chu), ten.size());
    let o_moi = Rect::from_min_size(egui::pos2(x_chu, y_chu + ten.size().y + 4.0), moi.size());
    ui.interact(o_ten, ui.scope_id().with("tc_ten"), Sense::hover()).widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, TIEU_DE));
    ui.interact(o_moi, ui.scope_id().with("tc_moi"), Sense::hover()).widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, LOI_MOI));
    p.galley(o_ten.min, ten, Color32::PLACEHOLDER);
    p.galley(o_moi.min, moi, rh::CHU_VUA);
    // Hai nút viên bên phải (ẩn khi tấm quá hẹp để không đè lên tên)
    let f = rh::chu(13.5);
    let w_ch = rh::rong_nut(&p, "Cấu hình", &f, Some(15.0), 16.0);
    let w_hd = rh::rong_nut(&p, "Hướng dẫn", &f, Some(15.0), 16.0);
    let o_ch = Rect::from_min_size(egui::pos2(r.right() - 28.0 - w_ch, r.center().y - khung(34.0) / 2.0), egui::vec2(w_ch, khung(34.0)));
    let o_hd = Rect::from_min_size(egui::pos2(o_ch.left() - 8.0 - w_hd, o_ch.top()), egui::vec2(w_hd, khung(34.0)));
    if o_hd.left() > o_ten.right().max(o_moi.right()) + 16.0 {
        use crate::giao_dien::chan_trang::{dat_viec, ViecChung};
        if rh::nut(ui, o_hd, ui.scope_id().with("tc_huong_dan"), "Hướng dẫn", Some(("rh_hoi", 15.0)), f.clone(), rh::KieuNut::Vien, true).clicked() {
            dat_viec(ui.ctx(), ViecChung::HuongDan);
        }
        if rh::nut(ui, o_ch, ui.scope_id().with("tc_cau_hinh"), "Cấu hình", Some(("rh_cau_hinh", 15.0)), f, rh::KieuNut::Vien, true).clicked() {
            dat_viec(ui.ctx(), ViecChung::CauHinh);
        }
    }
}

/// Tô `mau` vào bốn góc của `r` nằm ngoài cung bo `bo` (che phần hình vẽ tràn ra ngoài góc bo của tấm).
fn goc_ngoai(p: &egui::Painter, r: Rect, bo: f32, mau: Color32) {
    for (goc, sx, sy) in [(r.left_top(), 1.0, 1.0), (r.right_top(), -1.0, 1.0), (r.right_bottom(), -1.0, -1.0), (r.left_bottom(), 1.0, -1.0)] {
        let tam = goc + egui::vec2(sx * bo, sy * bo);
        let mut luoi = egui::Mesh::default();
        luoi.colored_vertex(goc, mau);
        const N: u32 = 8;
        for i in 0..=N {
            let a = (i as f32 / N as f32) * std::f32::consts::FRAC_PI_2;
            luoi.colored_vertex(egui::pos2(tam.x - sx * bo * a.cos(), tam.y - sy * bo * a.sin()), mau);
        }
        for i in 0..N {
            luoi.add_triangle(0, i + 1, i + 2);
        }
        p.add(luoi);
    }
}

/// (icon bộ nét tròn, màu riêng) của một ô.
fn kieu_rh(khoa: &str) -> (&'static str, rh::Mau) {
    match khoa {
        "dem" => ("rh_dem", rh::M_DEM),
        "tach" => ("rh_tach", rh::M_TACH),
        "muc_luc" => ("rh_muc_luc", rh::M_MUC_LUC),
        "boc_tach" => ("rh_boc", rh::M_BOC),
        "xoa_ghim" => ("rh_ghim", rh::M_GHIM),
        "doi_ten" => ("rh_ten", rh::M_DANG_PHAT_TRIEN),
        "ky_so" => ("rh_ky", rh::M_KY),
        "aip" => ("rh_goi", rh::M_GOI),
        "scan_canon" => ("rh_scan", rh::M_SCAN),
        _ => ("rh_web", rh::M_DANG_PHAT_TRIEN),
    }
}

/// Icon của một chức năng trong khung vuông `o`: nét đen cỡ `co`, phía sau là chấm tròn màu nhạt lệch góc dưới phải.
/// Rê chuột (`re`): chấm nở thành ô bo góc phủ quá khung 3 px, nước màu của chức năng dâng từ đáy lên, mặt nước lượn
/// sóng. Hiệu ứng có điểm dừng: nước dâng xong thì đứng yên và không xin vẽ lại (rút xuống nhanh 0,3 s), nên rê chuột không giữ app vẽ mãi.
/// `tinh` = mục đang chọn (menu, cột Cấu hình, hộp Hướng dẫn): hiện ngay trạng thái nước đầy, không chạy hiệu ứng nào.
/// `xam` = chức năng đang phát triển: chấm và nét xám, không có hiệu ứng. Tắt hiệu ứng (`chu_de::co_hieu_ung`) → chỉ chấm
/// tròn, không nước.
pub(crate) fn ve_icon_nuoc(ui: &egui::Ui, o: Rect, id: egui::Id, khoa_icon: &str, mau: rh::Mau, co: f32, re: bool, tinh: bool, xam: bool) {
    let ctx = ui.ctx();
    let hieu_ung = !xam && crate::giao_dien::chu_de::co_hieu_ung(ctx);
    let re = re && hieu_ung;
    let p = ui.painter();
    let d = 0.62 * o.width();
    let cham = Rect::from_min_size(egui::pos2(o.right() - 2.0 - d, o.bottom() - 2.0 - d), egui::vec2(d, d));
    let (no, dang) = if !hieu_ung {
        (0.0, 0.0)
    } else if tinh && re {
        (1.0, 1.0)
    } else {
        (ctx.animate_bool_with_time(id.with("no"), re, 0.3), ctx.animate_bool_with_time_and_easing(id.with("dang"), re, if re { 1.3 } else { 0.3 }, egui::emath::easing::cubic_out))
    };
    if no <= 0.0 {
        p.circle_filled(cham.center(), d / 2.0, if xam { rh::VIEN_NHAT } else { mau.n });
    } else {
        let dich = o.expand(3.0);
        let khung = Rect::from_min_max(cham.min.lerp(dich.min, no), cham.max.lerp(dich.max, no));
        let bo = egui::lerp(d / 2.0..=14.0, no).min(khung.width() / 2.0);
        p.rect_filled(khung, bo, mau.n);
        // Mặt nước: từ dưới đáy (112 %) dâng tới cách đỉnh 8 %; hai sóng sin chồng nhau trôi ngang
        let muc = khung.top() + khung.height() * egui::lerp(1.12..=0.08, dang);
        if muc < khung.bottom() {
            let t = ctx.input(|i| i.time) as f32;
            let mut luoi = egui::Mesh::default();
            let nuoc = mau.nuoc();
            const N: u32 = 28;
            for i in 0..=N {
                let k = i as f32 / N as f32;
                let x = khung.left() + k * khung.width();
                // Biên trên / dưới của ô bo góc tại x
                let lech = (bo - (x - khung.left()).min(khung.right() - x)).max(0.0);
                let dy = bo - (bo * bo - lech * lech).max(0.0).sqrt();
                let (tren, duoi) = (khung.top() + dy, khung.bottom() - dy);
                let song = 1.8 * (k * 7.0 + t * 2.2).sin() + 1.0 * (k * 13.0 - t * 1.5).sin();
                luoi.colored_vertex(egui::pos2(x, (muc + song).clamp(tren, duoi)), nuoc);
                luoi.colored_vertex(egui::pos2(x, duoi), nuoc);
            }
            for i in 0..N {
                let a = 2 * i;
                luoi.add_triangle(a, a + 1, a + 2);
                luoi.add_triangle(a + 1, a + 3, a + 2);
            }
            p.add(luoi);
        }
    }
    icon_svg::ve_net(ui, Rect::from_center_size(o.center(), egui::vec2(co, co)), khoa_icon, Some(if xam { rh::CHU_MO } else { rh::CHU }), 1.8);
}

/// 1 ô chức năng: viền #e0e0e0 bo 14; icon 44 (nét đen trên chấm màu của chức năng) bên trái, tên + tóm tắt bên phải. Rê
/// chuột (ô dùng được) → viền màu của chức năng, bóng nhẹ, nước dâng trong ô icon. Đang phát triển: nền xám nhạt, viền
/// đứt, nhãn vàng trên mép ô. Chế độ sửa: viền đứt xanh.
fn ve_o(ui: &egui::Ui, r: Rect, o: &O, tt: TrangThaiO) {
    let p = ui.painter();
    const BO: f32 = 14.0;
    if tt.cho_trong {
        p.rect_filled(r, BO, rh::tron(rh::XANH_NHAT, Color32::WHITE, 0.5));
        rh::vien_dut(p, r, BO, Stroke::new(1.5, rh::XANH), 4.0, 3.0);
        return;
    }
    let (khoa_icon, mau) = kieu_rh(o.khoa);
    let re_mau = tt.re && !tt.sua && !o.dang_phat_trien;
    let r = if re_mau { r.translate(egui::vec2(0.0, -1.0)) } else { r };
    if re_mau {
        p.add(egui::Shadow { offset: [0, 4], blur: 14, spread: 0, color: Color32::from_rgba_unmultiplied(21, 21, 21, 20) }.as_shape(r, BO));
    }
    let nen = if o.dang_phat_trien { rh::XAM_NEN } else { Color32::WHITE };
    if tt.sua {
        p.rect_filled(r, BO, nen);
        rh::vien_dut(p, r, BO, Stroke::new(1.0, rh::XANH), 4.0, 3.0);
    } else if o.dang_phat_trien {
        p.rect_filled(r, BO, nen);
        rh::vien_dut(p, r, BO, Stroke::new(1.0, if tt.re { rh::VIEN_DUT } else { rh::VIEN_NHAT }), 4.0, 3.0);
    } else {
        p.rect(r, BO, nen, Stroke::new(1.0, if re_mau { mau.m } else { rh::VIEN_NHAT }), StrokeKind::Inside);
    }
    if tt.focus {
        p.rect_stroke(r.expand(2.0), BO + 2.0, Stroke::new(2.0, rh::XANH), StrokeKind::Outside);
    }
    if tt.doc {
        // Ô hẹp: icon 36 giữa phía trên, tên căn giữa phía dưới (thu chữ cho vừa, tối thiểu 11 px)
        let o_icon = Rect::from_center_size(egui::pos2(r.center().x, r.top() + 8.0 + 18.0), egui::vec2(36.0, 36.0));
        ve_icon_nuoc(ui, o_icon, ui.scope_id().with(("tc_nuoc", o.khoa, tt.bong)), khoa_icon, mau, 22.0, re_mau, false, o.dang_phat_trien);
        let mau_ten = if o.dang_phat_trien { rh::CHU_VUA } else { rh::CHU };
        let rong_chu = (r.width() - 16.0).max(20.0);
        let mut f_ten = rh::dam(14.0);
        let rong_ten = p.layout_no_wrap(o.ten.into(), f_ten.clone(), mau_ten).size().x;
        if rong_ten > rong_chu {
            f_ten.size = (f_ten.size * rong_chu / rong_ten).max(11.0);
        }
        let ten = cat(p, o.ten, f_ten, mau_ten, rong_chu, false);
        p.galley(egui::pos2(r.center().x - ten.size().x / 2.0, o_icon.bottom() + 6.0), ten, mau_ten);
        if o.dang_phat_trien {
            // Chấm vàng thay nhãn "Đang phát triển" (không đủ chỗ)
            p.circle(egui::pos2(r.right() - 12.0, r.top() + 12.0), 4.5, rh::CAM_NEN, Stroke::new(1.0, rh::VANG_VIEN));
        }
        return;
    }
    let o_icon = Rect::from_min_size(egui::pos2(r.left() + 16.0, r.center().y - 22.0), egui::vec2(44.0, 44.0));
    ve_icon_nuoc(ui, o_icon, ui.scope_id().with(("tc_nuoc", o.khoa, tt.bong)), khoa_icon, mau, 28.0, re_mau, false, o.dang_phat_trien);
    let x = o_icon.right() + 14.0;
    let rong_chu = (r.right() - 16.0 - x).max(20.0);
    let mau_ten = if o.dang_phat_trien { rh::CHU_VUA } else { rh::CHU };
    // Tên ô: cỡ chữ lớn (Lớn / Rất lớn) mà tên dài hơn ô thì thu nhỏ vừa ô (tối thiểu 11 px) thay vì cắt "…"
    let mut f_ten = rh::dam(15.5);
    let rong_ten = p.layout_no_wrap(o.ten.into(), f_ten.clone(), mau_ten).size().x;
    if rong_ten > rong_chu && rong_chu > 0.0 {
        f_ten.size = (f_ten.size * rong_chu / rong_ten).max(11.0);
    }
    let ten = cat(p, o.ten, f_ten, mau_ten, rong_chu, false);
    let cao_ten = ten.size().y;
    let mut job = egui::text::LayoutJob::single_section(o.tom.into(), egui::TextFormat { font_id: rh::chu(12.5), color: rh::CHU_PHU, line_height: Some(co(17.5)), ..Default::default() });
    job.wrap.max_width = rong_chu;
    job.wrap.max_rows = 2;
    let tom = ui.fonts_mut(|f| f.layout_job(job));
    let y = r.center().y - (cao_ten + 3.0 + tom.size().y) / 2.0;
    p.galley(egui::pos2(x, y), ten, mau_ten);
    p.galley(egui::pos2(x, y + cao_ten + 3.0), tom, rh::CHU_PHU);
    if o.dang_phat_trien {
        let g = p.layout_no_wrap("Đang phát triển".into(), rh::chu(11.0), rh::VANG_CHU);
        let cao_n = khung(19.0);
        let n = Rect::from_min_size(egui::pos2(r.right() - 10.0 - g.size().x - 16.0, r.top() - cao_n / 2.0), egui::vec2(g.size().x + 16.0, cao_n));
        p.rect(n, cao_n / 2.0, rh::CAM_NEN, Stroke::new(1.0, rh::VANG_VIEN), StrokeKind::Inside);
        p.galley(n.center() - g.size() / 2.0, g, rh::VANG_CHU);
    }
}

/// Chữ một dòng cắt cho vừa `rong`: `dau` = cắt đầu (giữ đuôi đường dẫn), không thì cắt cuối; thêm "…".
pub(crate) fn cat(p: &egui::Painter, chu: &str, f: egui::FontId, mau: Color32, rong: f32, dau: bool) -> std::sync::Arc<egui::Galley> {
    let g = p.layout_no_wrap(chu.into(), f.clone(), mau);
    if g.size().x <= rong {
        return g;
    }
    let ky: Vec<char> = chu.chars().collect();
    for bo in 1..ky.len() {
        let s: String = if dau { std::iter::once('…').chain(ky[bo..].iter().copied()).collect() } else { ky[..ky.len() - bo].iter().copied().chain(std::iter::once('…')).collect() };
        let g = p.layout_no_wrap(s, f.clone(), mau);
        if g.size().x <= rong {
            return g;
        }
    }
    p.layout_no_wrap("…".into(), f, mau)
}
/// Ô trong `CAC_O` của một chức năng có lịch sử (icon, màu, tên).
fn o_cua(cn: gan_day::ChucNang) -> &'static O {
    let khoa = match cn {
        gan_day::ChucNang::Dem => "dem",
        gan_day::ChucNang::Tach => "tach",
        gan_day::ChucNang::MucLuc => "muc_luc",
        gan_day::ChucNang::BocTach => "boc_tach",
        gan_day::ChucNang::XoaGhim => "xoa_ghim",
        gan_day::ChucNang::ScanCanon => "scan_canon",
        gan_day::ChucNang::KySo => "ky_so",
        gan_day::ChucNang::DongGoi => "aip",
    };
    CAC_O.iter().find(|o| o.khoa == khoa).unwrap_or(&CAC_O[0])
}

/// Nội dung tấm "Làm tiếp gần đây" `tam`: tiêu đề + số việc + "Xoá lịch sử"; mỗi dòng: icon chức năng · tên + loại /
/// mẫu, dưới là nhãn tên chức năng + thư mục cha · tình trạng (chữ + thanh tiến độ) · thời gian · ✕ khi rê chuột. Chưa
/// có việc nào: một câu hướng dẫn.
fn khoi_gan_day(ui: &egui::Ui, tam: Rect, gan: &[MucGanDay], mat: &[bool]) -> Option<ChonTrangChu> {
    let p = ui.painter();
    let mut chon = None;
    let (x0, rong) = (tam.left() + DEM_TAM, tam.width() - 2.0 * DEM_TAM);
    let y_td = tam.top() + 12.0;
    let tieu_de = p.layout_no_wrap("Làm tiếp gần đây".into(), rh::dam(17.0), rh::CHU);
    let h_td = khung(24.0);
    let w_td = tieu_de.size().x;
    ui.interact(Rect::from_min_size(egui::pos2(x0, y_td), egui::vec2(w_td, h_td)), ui.scope_id().with("tc_gd_tieu_de"), Sense::hover()).widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, "Làm tiếp gần đây"));
    p.galley(egui::pos2(x0, y_td + (h_td - tieu_de.size().y) / 2.0), tieu_de, rh::CHU);
    if gan.is_empty() {
        let g = p.layout_no_wrap("Chưa có việc nào. Mở một chức năng ở trên để bắt đầu; lần sau app nhớ chỗ bạn đang làm dở.".into(), rh::chu(14.0), rh::CHU_PHU);
        p.galley(egui::pos2(x0, y_td + h_td + 8.0 + khung(18.0)), g, rh::CHU_PHU);
        return None;
    }
    let dem = p.layout_no_wrap(format!("{} việc", gan.len()), rh::chu(13.0), rh::CHU_PHU);
    p.galley(egui::pos2(x0 + w_td + 10.0, y_td + (h_td - dem.size().y) / 2.0), dem, rh::CHU_PHU);
    let f_lk = rh::chu(13.0);
    let w_xoa = p.layout_no_wrap("Xoá lịch sử".into(), f_lk.clone(), rh::XANH).size();
    if rh::link(ui, egui::pos2(x0 + rong - 4.0 - w_xoa.x, y_td + (h_td - w_xoa.y) / 2.0), ui.scope_id().with("tc_xoa_het"), "Xoá lịch sử", f_lk).clicked() {
        chon = Some(ChonTrangChu::XoaHet);
    }
    // Cột: icon 38 · tên (1,5 phần) · tình trạng (1 phần) · thời gian 86 · ✕ 28, khe 14; dòng rộng hơn phần chữ của tấm 10 mỗi bên
    const KHE: f32 = 14.0;
    let (x_dong, rong_dong) = (x0 - 10.0, rong + 20.0);
    let w_luc = khung(86.0);
    let con = (rong_dong - 20.0 - 38.0 - w_luc - 28.0 - 4.0 * KHE).max(160.0);
    let (rong_ten, rong_tinh) = (con * 0.6, con * 0.4);
    let bay_gio = gan_day::bay_gio_ms();
    let mut y_dong = y_td + h_td + 8.0;
    for (i, m) in gan.iter().enumerate() {
        let mat_tm = mat.get(i).copied().unwrap_or(false);
        let r = Rect::from_min_size(egui::pos2(x_dong, y_dong), egui::vec2(rong_dong, khung(CAO_DONG)));
        y_dong += khung(CAO_DONG);
        let ph = ui.interact(r, ui.scope_id().with(("tc_gd", i)), Sense::click());
        ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, !mat_tm, m.ten()));
        let re = ph.hovered();
        if re {
            p.rect_filled(r, 10.0, rh::XAM);
        }
        let mut x = r.left() + 10.0;
        let o_cn = o_cua(m.cn);
        let (khoa_icon, mau) = kieu_rh(o_cn.khoa);
        let o_icon = Rect::from_min_size(egui::pos2(x, r.center().y - 17.0), egui::vec2(34.0, 34.0));
        ve_icon_nuoc(ui, o_icon, ui.scope_id().with(("tc_gd_nuoc", i)), khoa_icon, mau, 17.0, re && !mat_tm, false, false);
        x += 38.0 + KHE;
        // Tên + loại / mẫu nhỏ, dưới là nhãn tên chức năng + thư mục cha
        let mau_ten = if mat_tm { rh::CHU_PHU } else { rh::CHU };
        let ten = cat(p, &m.ten(), rh::dam(14.0), mau_ten, rong_ten, false);
        let (wt, ht) = (ten.size().x, ten.size().y);
        let nhan = p.layout_no_wrap(o_cn.ten.into(), rh::chu(11.5), rh::CHU_VUA);
        let rong_nhan = nhan.size().x + 16.0;
        let duong = cat(p, &m.cha(), rh::chu(12.5), rh::CHU_PHU, (rong_ten - rong_nhan - 8.0).max(40.0), true);
        let cao_nhan = khung(18.0);
        let y_ten = r.center().y - (ht + 1.0 + cao_nhan) / 2.0;
        p.galley(egui::pos2(x, y_ten), ten, mau_ten);
        if let Some(phu) = m.loai.clone().or_else(|| m.mau.as_deref().map(crate::chuc_nang::muc_luc::gui::ten_mau)) {
            let con = rong_ten - wt - 8.0;
            if con > 20.0 {
                let g = cat(p, &phu, rh::chu(12.5), rh::CHU_PHU, con, false);
                p.galley(egui::pos2(x + wt + 8.0, y_ten + ht - g.size().y - 1.0), g, rh::CHU_PHU);
            }
        }
        let o_nhan = Rect::from_min_size(egui::pos2(x, y_ten + ht + 1.0), egui::vec2(rong_nhan, cao_nhan));
        p.rect_filled(o_nhan, cao_nhan / 2.0, rh::NEN);
        p.galley(egui::pos2(o_nhan.left() + 8.0, o_nhan.center().y - nhan.size().y / 2.0), nhan, rh::CHU_VUA);
        p.galley(egui::pos2(o_nhan.right() + 8.0, o_nhan.center().y - duong.size().y / 2.0), duong, rh::CHU_PHU);
        x += rong_ten + KHE;
        // Tình trạng: thư mục không còn → chữ đỏ + "Chọn lại…"; không thì chữ + thanh tiến độ
        if mat_tm {
            let a = p.layout_no_wrap(format!("Không tìm thấy {} · ", if m.loai() == gan_day::Loai::File { "file" } else { "thư mục" }), rh::chu(13.0), rh::DO);
            let b = p.layout_no_wrap("Chọn lại…".into(), rh::chu(13.0), rh::XANH);
            let y_c = r.center().y - a.size().y / 2.0;
            let o_lai = Rect::from_min_size(egui::pos2(x + a.size().x, y_c), b.size());
            p.galley(egui::pos2(x, y_c), a, rh::DO);
            p.hline(o_lai.x_range(), o_lai.bottom() - 1.0, Stroke::new(1.0, rh::XANH));
            p.galley(o_lai.min, b, rh::XANH);
            let ph = ui.interact(o_lai, ui.scope_id().with(("tc_gd_lai", i)), Sense::click());
            ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, "Chọn lại…"));
            if ph.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                chon = Some(ChonTrangChu::ChonLai(i));
            }
        } else {
            let t = &m.tinh;
            let g = cat(p, &t.chu, rh::chu(13.0), rh::CHU_VUA, rong_tinh, false);
            let co_thanh = t.tong > 0;
            let cao = g.size().y + if co_thanh { 11.0 } else { 0.0 };
            let y_c = r.center().y - cao / 2.0;
            let hg = g.size().y;
            p.galley(egui::pos2(x, y_c), g, rh::CHU_VUA);
            if co_thanh {
                let thanh = Rect::from_min_size(egui::pos2(x, y_c + hg + 5.0), egui::vec2(rong_tinh, 6.0));
                p.rect_filled(thanh, 3.0, Color32::from_rgb(0xed, 0xed, 0xed));
                let ty_le = (t.xong as f32 / t.tong as f32).clamp(0.0, 1.0);
                if ty_le > 0.0 {
                    let mau_thanh = if t.loi { rh::CAM } else if t.xong >= t.tong { rh::XANH_LA } else { rh::XANH };
                    p.rect_filled(Rect::from_min_size(thanh.min, egui::vec2(rong_tinh * ty_le, 6.0)), 3.0, mau_thanh);
                }
            }
        }
        x += rong_tinh + KHE;
        let luc = p.layout_no_wrap(gan_day::thoi_gian_tuong_doi(m.luc, bay_gio), rh::chu(12.5), rh::CHU_PHU);
        p.galley(egui::pos2(x + w_luc - luc.size().x, r.center().y - luc.size().y / 2.0), luc, rh::CHU_PHU);
        x += w_luc + KHE;
        // ✕ chỉ hiện khi rê dòng (vẽ sau dòng → nhận bấm trước dòng)
        let o_x = Rect::from_center_size(egui::pos2(x + 13.0, r.center().y), egui::vec2(26.0, 26.0));
        let px = ui.interact(o_x, ui.scope_id().with(("tc_gd_xoa", i)), Sense::click());
        px.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Bỏ {} khỏi danh sách", m.ten())));
        if re || px.hovered() {
            if px.hovered() {
                p.circle_filled(o_x.center(), 13.0, rh::VIEN_NHAT);
            }
            let net = Stroke::new(1.6, if px.hovered() { rh::CHU } else { rh::CHU_MO });
            let (c, k) = (o_x.center(), 4.0);
            p.line_segment([c + egui::vec2(-k, -k), c + egui::vec2(k, k)], net);
            p.line_segment([c + egui::vec2(k, -k), c + egui::vec2(-k, k)], net);
        }
        if px.clicked() {
            chon = Some(ChonTrangChu::XoaGanDay(i));
        } else if !mat_tm && ph.clone().on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(&m.duong_dan).clicked() {
            chon = chon.or(Some(ChonTrangChu::GanDay(i)));
        } else if mat_tm {
            ph.on_hover_text(&m.duong_dan);
        }
    }
    chon
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::trang_chu::{di_chuyen, doi_cho_ke, ds_menu, o_tha};

    use crate::giao_dien::gan_day::{ChucNang, MucGanDay, TinhTrang};

    fn luu(ds: &[&str]) -> Vec<String> {
        ds.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn chuan_thu_tu_bo_khoa_la_trung_va_them_khoa_thieu() {
        assert_eq!(chuan_thu_tu(&[]), (0..10).collect::<Vec<_>>());
        let t = chuan_thu_tu(&luu(&["xoa_ghim", "khong_co", "dem", "xoa_ghim"]));
        assert_eq!(t, [4, 0, 1, 2, 3, 5, 6, 7, 8, 9], "khoá lạ / trùng bỏ, khoá thiếu thêm cuối theo thứ tự gốc");
        assert_eq!(chuan_thu_tu(&luu(&["nhaplieu", "scan_canon"]))[..2], [9, 8]);
    }

    #[test]
    fn luu_thu_tu_bang_mac_dinh_thi_rong() {
        assert!(luu_thu_tu(&(0..10).collect::<Vec<_>>()).is_empty());
        let t = luu_thu_tu(&chuan_thu_tu(&luu(&["xoa_ghim"])));
        assert_eq!(t.len(), 10);
        assert_eq!(&t[..2], ["xoa_ghim", "dem"]);
        assert_eq!(chuan_thu_tu(&t), chuan_thu_tu(&luu(&["xoa_ghim"])), "ghi rồi đọc lại ra cùng thứ tự");
    }

    #[test]
    fn doi_cho_ke_o_bien_khong_doi() {
        let mut t: Vec<usize> = (0..10).collect();
        assert_eq!(doi_cho_ke(&mut t, 0, -1), None);
        assert_eq!(doi_cho_ke(&mut t, 9, 1), None);
        assert_eq!(t, (0..10).collect::<Vec<_>>());
        assert_eq!(doi_cho_ke(&mut t, 4, -1), Some(3));
        assert_eq!(t[3], 4);
        assert_eq!(t[4], 3);
    }

    #[test]
    fn di_chuyen_giu_du_10_o() {
        let mut t: Vec<usize> = (0..10).collect();
        di_chuyen(&mut t, 4, 0);
        assert_eq!(t, [4, 0, 1, 2, 3, 5, 6, 7, 8, 9]);
        di_chuyen(&mut t, 0, 9);
        assert_eq!(t, [0, 1, 2, 3, 5, 6, 7, 8, 9, 4]);
        let mut s = t.clone();
        s.sort();
        assert_eq!(s, (0..10).collect::<Vec<_>>());
        di_chuyen(&mut t, 3, 30);
        assert_eq!(t.len(), 10, "vị trí ngoài phạm vi: không đổi");
    }

    #[test]
    fn o_tha_chon_o_gan_con_tro() {
        let khe = vi_tri_o(0.0, 0.0, 1100.0, 5, 10, 10);
        assert_eq!(o_tha(&khe, khe[7].center()), 7);
        assert_eq!(o_tha(&khe, khe[2].center() + egui::vec2(30.0, -10.0)), 2);
        assert_eq!(o_tha(&khe, egui::pos2(-500.0, -500.0)), 0);
    }

    #[test]
    fn so_cot_5_khi_rong_va_giam_khi_hep() {
        assert_eq!(so_cot(1100.0, 5), 5);
        assert_eq!(so_cot(1100.0, 7), 7);
        assert_eq!(so_cot(760.0, 5), 4);
        assert_eq!(so_cot(540.0, 5), 3);
        assert_eq!(so_cot(100.0, 5), 2);
    }

    #[test]
    fn o_xep_theo_luoi_5_cot_hang_moi_xuong_hang() {
        let o = vi_tri_o(100.0, 50.0, RONG_KHOI, 5, 10, 10);
        assert_eq!(o.len(), 10);
        assert!(o[..5].iter().all(|r| r.top() == 50.0) && o[5..].iter().all(|r| (r.top() - (50.0 + CAO_O + KHE_DOC)).abs() < 0.01));
        assert_eq!((o[0].left(), o[5].left()), (100.0, 100.0));
        assert!((o[4].right() - (100.0 + RONG_KHOI)).abs() < 0.01, "hàng đầu vừa khít bề ngang khối");
        assert!((o[1].left() - o[0].right() - KHE_NGANG).abs() < 0.01);
    }

    /// Mọi việc Trang chủ trả ra (giữ cả chuỗi, để đếm số lần gửi).
    #[derive(Clone, Default)]
    struct Nhat(std::rc::Rc<std::cell::RefCell<Vec<ChonTrangChu>>>);

    impl Nhat {
        /// Việc gần nhất; xoá hết.
        fn take(&self) -> Option<ChonTrangChu> {
            self.tat_ca().pop()
        }

        fn tat_ca(&self) -> Vec<ChonTrangChu> {
            std::mem::take(&mut *self.0.borrow_mut())
        }
    }

    fn harness_co(gan: Vec<MucGanDay>, mat: Vec<bool>, thu_tu: Vec<String>, kich: egui::Vec2) -> (egui_kittest::Harness<'static>, Nhat) {
        let kt = crate::chung::license::KiemTra::gia(std::sync::Arc::new(crate::chung::tram::KhoGia::moi(10)));
        let mut tc = TrangChu::thu("192.168.1.5");
        let chon = Nhat::default();
        let c2 = chon.clone();
        let mut da_cai = false;
        let mut h = egui_kittest::Harness::builder().with_size(kich).build_ui(move |ui| {
            if !std::mem::replace(&mut da_cai, true) {
                crate::giao_dien::chu_de::cai_giao_dien(ui.ctx());
            }
            if let Some(c) = tc.ve(ui, &kt, &gan, &mat, &thu_tu, 5) {
                c2.0.borrow_mut().push(c);
            }
        });
        // Logo Sao Mai động luôn xin vẽ lại → chạy số bước cố định thay vì chờ giao diện đứng yên
        h.run_steps(3);
        (h, chon)
    }

    fn harness(gan: Vec<MucGanDay>, mat: Vec<bool>) -> (egui_kittest::Harness<'static>, Nhat) {
        harness_co(gan, mat, Vec::new(), egui::vec2(1200.0, 742.0))
    }

    /// Chụp Trang chủ ra PNG để xem bằng mắt: `DEMA4_ANH=<file.png> cargo test chup_trang_chu -- --ignored`
    /// (thêm `DEMA4_SUA=1` để chụp chế độ sắp xếp).
    #[test]
    #[ignore]
    fn chup_trang_chu() {
        use egui_kittest::kittest::Queryable;
        let Some(f) = std::env::var_os("DEMA4_ANH") else { return };
        // `DEMA4_GD=1`: có 5 dòng "Làm tiếp gần đây" (dòng thứ 3 không còn trên máy); `DEMA4_RE=<tên ô>`: rê chuột vào ô đó
        let co_gd = std::env::var_os("DEMA4_GD").is_some();
        let mut gan = if co_gd { nam_dong() } else { vec![] };
        for (i, m) in gan.iter_mut().enumerate() {
            m.tinh = TinhTrang { chu: format!("Đã làm {}/10 file", 2 * i + 2), xong: 2 * i as u32 + 2, tong: 10, loi: false };
        }
        let mat = if co_gd { vec![false, false, true, false, false] } else { vec![] };
        let (mut h, _) = harness_co(gan, mat, Vec::new(), egui::vec2(1366.0, 726.0));
        if let Some(ten) = std::env::var_os("DEMA4_RE") {
            let tam = h.get_by_label(&ten.to_string_lossy()).rect().center();
            h.hover_at(tam);
            h.run_steps(90);
        }
        if std::env::var_os("DEMA4_SUA").is_some() {
            h.get_by_label("Sắp xếp chức năng").click();
            h.run_steps(3);
        }
        h.render().unwrap().save(f).unwrap();
    }

    fn nam_dong() -> Vec<MucGanDay> {
        let tt = |chu: &str| TinhTrang { chu: chu.into(), ..Default::default() };
        vec![
            MucGanDay::moi(ChucNang::Dem, "/a/HS_1", tt("Chưa đếm")),
            MucGanDay::moi(ChucNang::Tach, "/a/HS_2", tt("Chưa tách")),
            MucGanDay::moi(ChucNang::MucLuc, "/a/HS_3.xlsx", tt("Chưa sinh")),
            MucGanDay::moi(ChucNang::BocTach, "/a/HS_4", tt("Chưa bóc")),
            MucGanDay::moi(ChucNang::XoaGhim, "/a/HS_5", tt("Chưa xoá")),
        ]
    }

    #[test]
    fn bam_o_tra_dung_chuc_nang() {
        use egui_kittest::kittest::Queryable;
        let (mut h, chon) = harness(vec![], vec![]);
        for (ten, cn) in [
            ("Đếm trang A4", ChonChucNang::Dem),
            ("Tách văn bản", ChonChucNang::Tach),
            ("Sinh mục lục", ChonChucNang::MucLuc),
            ("Bóc tách dữ liệu", ChonChucNang::BocTach),
            ("Đổi tên (Bàn giao)", ChonChucNang::ChuanTen),
            ("Ký số", ChonChucNang::Ky),
            ("Đóng gói SIP", ChonChucNang::Aip),
            ("Xóa ghim", ChonChucNang::XoaGhim),
            ("Scan Canon", ChonChucNang::ScanCanon),
        ] {
            h.get_by_label(ten).click();
            h.run_steps(3);
            assert_eq!(chon.take(), Some(ChonTrangChu::ChucNang(cn)), "{ten}");
        }
        for ten in ["Nhaplieu.com"] {
            h.get_by_label(ten).click();
            h.run_steps(3);
            assert_eq!(chon.take(), None, "{ten}: đang phát triển, bấm không mở");
        }
        h.get_by_role_and_label(egui::Role::Label, "[sohoa-sm] bộ công cụ số hóa toàn trình");
        assert!(h.query_by_label("Hỗ trợ nghiệp vụ số hóa tài liệu").is_none());
        assert!(h.query_by_label("Chuẩn hoá tên").is_none() && h.query_by_label("Ký văn bản").is_none() && h.query_by_label("Scan tài liệu").is_none() && h.query_by_label("Nghiệm thu DA").is_none());
        assert!(h.query_by_label("Xoá lịch sử").is_none(), "chưa có lịch sử → lưới 6 ô thông tin, không có khối gần đây");
        assert!(h.get_all_by_label("saomaiso.com").next().is_some(), "link website ở thanh đáy");
        h.get_by_label(crate::giao_dien::hop_license::EMAIL);
    }

    /// Bấm bút chì → chế độ sửa; chọn ô "Xóa ghim", nhấn ← 4 lần (mỗi lần một ô, focus ở lại ô đó); Esc thoát.
    #[test]
    fn sap_xep_phim_mui_ten_giu_focus_va_doi_cho() {
        use egui_kittest::kittest::Queryable;
        let (mut h, chon) = harness(vec![], vec![]);
        h.get_by_label("Sắp xếp chức năng").click();
        h.run_steps(3);
        h.get_by_label("Đếm trang A4").click();
        h.run_steps(3);
        assert_eq!(chon.take(), None, "chế độ sửa: bấm ô không mở chức năng");
        h.get_by_label("Xóa ghim").focus();
        h.run_steps(3);
        for lan in 1..=4 {
            h.key_press(egui::Key::ArrowLeft);
            h.run_steps(2);
            let vt = chon.take();
            assert!(matches!(vt, Some(ChonTrangChu::DoiThuTu(_))), "lần {lan}: {vt:?}");
            assert!(h.get_by_label("Xóa ghim").is_focused(), "lần {lan}: focus phải ở ô vừa dời");
        }
        h.key_press(egui::Key::ArrowLeft);
        h.run_steps(2);
        assert_eq!(chon.take(), None, "đã ở đầu hàng: không đổi");
        // Lần dời thứ tư: Xóa ghim lên đầu
        let xg = h.get_by_label("Xóa ghim").rect();
        let dem = h.get_by_label("Đếm trang A4").rect();
        assert!(xg.left() < dem.left() && xg.top() == dem.top(), "Xóa ghim đứng trước Đếm trang A4");
        h.key_press(egui::Key::Escape);
        h.run_steps(3);
        let gui = chon.take();
        assert!(matches!(&gui, Some(ChonTrangChu::DoiThuTu(v)) if v[0] == "xoa_ghim"), "Esc thoát: gửi thứ tự còn lại: {gui:?}");
        assert!(h.query_by_label("Về mặc định").is_none(), "đã về chế độ thường");
        h.get_by_label("Đếm trang A4").click();
        h.run_steps(3);
        assert_eq!(chon.take(), Some(ChonTrangChu::ChucNang(ChonChucNang::Dem)));
    }

    #[test]
    fn phim_mui_ten_gui_thu_tu_co_xoa_ghim_dau() {
        use egui_kittest::kittest::Queryable;
        let (mut h, chon) = harness(vec![], vec![]);
        h.get_by_label("Sắp xếp chức năng").click();
        h.run_steps(3);
        h.get_by_label("Xóa ghim").focus();
        h.run_steps(3);
        let mut cuoi = None;
        for _ in 0..4 {
            h.key_press(egui::Key::ArrowLeft);
            h.run_steps(2);
            cuoi = chon.take();
        }
        let Some(ChonTrangChu::DoiThuTu(v)) = cuoi else { panic!("không có DoiThuTu: {cuoi:?}") };
        assert_eq!(v[0], "xoa_ghim");
        assert_eq!(chuan_thu_tu(&v), [4, 0, 1, 2, 3, 5, 6, 7, 8, 9]);
    }

    #[test]
    fn sap_xep_keo_chuot_doi_cho_va_esc_huy() {
        use egui_kittest::kittest::Queryable;
        let (mut h, chon) = harness(vec![], vec![]);
        h.get_by_label("Sắp xếp chức năng").click();
        h.run_steps(3);
        let tam = |h: &egui_kittest::Harness<'static>, ten: &str| h.get_by_label(ten).rect().center();
        // Kéo "Xóa ghim" thả lên "Đếm trang A4"
        let (tu, den) = (tam(&h, "Xóa ghim"), tam(&h, "Đếm trang A4"));
        h.drag_at(tu);
        h.run_steps(2);
        h.hover_at(tu + egui::vec2(-30.0, 0.0));
        h.run_steps(2);
        h.hover_at(den);
        h.run_steps(3);
        assert!(chon.tat_ca().is_empty(), "đang kéo: chưa ghi cấu hình");
        h.drop_at(den);
        h.run_steps(3);
        let gui = chon.tat_ca();
        assert_eq!(gui.len(), 1, "chỉ gửi một lần, lúc thả: {gui:?}");
        assert!(matches!(&gui[0], ChonTrangChu::DoiThuTu(v) if v[0] == "xoa_ghim" && v[1] == "dem"), "{gui:?}");
        // Kéo lần nữa rồi Esc trước khi thả → thứ tự trở lại như trước, không gửi gì
        let (tu, den) = (tam(&h, "Xóa ghim"), tam(&h, "Sinh mục lục"));
        let truoc = h.get_by_label("Xóa ghim").rect();
        h.drag_at(tu);
        h.run_steps(2);
        h.hover_at(tu + egui::vec2(30.0, 0.0));
        h.run_steps(2);
        h.hover_at(den);
        h.run_steps(3);
        assert_ne!(h.get_by_label("Xóa ghim").rect(), truoc, "đang kéo: ô đã dời theo con trỏ");
        h.key_press(egui::Key::Escape);
        h.run_steps(3);
        h.drop_at(den);
        h.run_steps(3);
        assert_eq!(h.get_by_label("Xóa ghim").rect(), truoc, "Esc huỷ lần kéo");
        assert!(chon.tat_ca().is_empty(), "huỷ: không gửi thứ tự mới");
        assert!(h.query_by_label("Về mặc định").is_some(), "Esc khi đang kéo vẫn ở chế độ sửa");
        // Ô đang phát triển kéo được như ô khác
        let (tu, den) = (tam(&h, "Nhaplieu.com"), tam(&h, "Đếm trang A4"));
        h.drag_at(tu);
        h.run_steps(2);
        h.hover_at(tu + egui::vec2(-30.0, 0.0));
        h.run_steps(2);
        h.hover_at(den);
        h.run_steps(3);
        h.drop_at(den);
        h.run_steps(3);
        let gui = chon.tat_ca();
        assert!(matches!(gui.last(), Some(ChonTrangChu::DoiThuTu(v)) if v.iter().position(|k| k == "nhaplieu") < v.iter().position(|k| k == "dem")), "{gui:?}");
    }

    #[test]
    fn sap_xep_mac_dinh_tra_thu_tu_rong() {
        use egui_kittest::kittest::Queryable;
        let (mut h, chon) = harness_co(vec![], vec![], luu(&["xoa_ghim"]), egui::vec2(1200.0, 742.0));
        h.get_by_label("Sắp xếp chức năng").click();
        h.run_steps(3);
        h.get_by_label("Về mặc định").click();
        h.run_steps(3);
        assert_eq!(chon.take(), Some(ChonTrangChu::MacDinh));
        assert!(h.query_by_label("Xong").is_some(), "vẫn ở chế độ sửa");
        let xg = h.get_by_label("Xóa ghim").rect();
        let dem = h.get_by_label("Đếm trang A4").rect();
        assert!(dem.left() < xg.left(), "về thứ tự gốc");
        h.get_by_label("Xong").click();
        h.run_steps(3);
        assert!(h.query_by_label("Xong").is_none());
    }

    #[test]
    fn thu_tu_tu_cau_hinh_ap_vao_vi_tri_o() {
        use egui_kittest::kittest::Queryable;
        let (h, _) = harness_co(vec![], vec![], luu(&["xoa_ghim"]), egui::vec2(1200.0, 742.0));
        let xg = h.get_by_label("Xóa ghim").rect();
        for ten in ["Đếm trang A4", "Tách văn bản", "Sinh mục lục", "Bóc tách dữ liệu", "Đổi tên (Bàn giao)", "Nhaplieu.com"] {
            let r = h.get_by_label(ten).rect();
            assert!(xg.left() < r.left() || xg.top() < r.top(), "Xóa ghim trước {ten}");
        }
        assert_eq!(xg.top(), h.get_by_label("Đếm trang A4").rect().top(), "ô trái nhất ở hàng 1");
        assert!(xg.left() < h.get_by_label("Đếm trang A4").rect().left());
    }

    #[test]
    fn trang_chu_cuon_khi_cua_so_thap() {
        use egui_kittest::kittest::Queryable;
        let (mut h, _) = harness_co(nam_dong(), vec![false; 5], Vec::new(), egui::vec2(800.0, 420.0));
        let vung_duoi = 420.0 - crate::giao_dien::chan_trang::CAO;
        let truoc = h.query_by_label("Bỏ HS_5 khỏi danh sách").map(|n| n.rect().bottom());
        assert!(truoc.is_none_or(|b| b > vung_duoi - 10.0), "chưa cuộn: dòng cuối nằm dưới khung nhìn: {truoc:?}");
        h.hover_at(egui::pos2(400.0, 250.0));
        h.run_steps(2);
        h.event(egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: egui::vec2(0.0, -900.0), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel, modifiers: egui::Modifiers::NONE });
        h.run_steps(4);
        h.get_by_role_and_label(egui::Role::Label, "Làm tiếp gần đây");
        let sau = h.get_by_label("Bỏ HS_5 khỏi danh sách").rect();
        assert!(sau.bottom() <= vung_duoi + 1.0 && sau.top() >= CAO_DAU, "cuộn xuống: dòng cuối trong khung nhìn: {sau:?}");
    }

    #[test]
    fn khoi_gan_day_bam_dong_xoa_chon_lai() {
        use egui_kittest::kittest::Queryable;
        let mut bt = MucGanDay::moi(ChucNang::BocTach, "/a/HS_Boc", TinhTrang { chu: "60/100 file · 2 lỗi".into(), xong: 62, tong: 100, loi: true });
        bt.loai = Some("Văn bản".into());
        let gan = vec![bt, MucGanDay::moi(ChucNang::Tach, "/a/HS_Tach", TinhTrang { chu: "42/120 hồ sơ đã duyệt".into(), xong: 42, tong: 120, loi: false }), MucGanDay::moi(ChucNang::Dem, "/mat/HS_Dem", TinhTrang { chu: "Chưa đếm".into(), ..Default::default() })];
        let (mut h, chon) = harness(gan, vec![false, false, true]);
        for (ten, i) in [("HS_Boc", 0), ("HS_Tach", 1)] {
            h.get_by_label(ten).click();
            h.run_steps(3);
            assert_eq!(chon.take(), Some(ChonTrangChu::GanDay(i)), "{ten}");
        }
        h.get_by_label("HS_Dem").click();
        h.run_steps(3);
        assert_eq!(chon.take(), None, "thư mục không còn → bấm dòng không mở");
        h.get_by_label("Chọn lại…").click();
        h.run_steps(3);
        assert_eq!(chon.take(), Some(ChonTrangChu::ChonLai(2)));
        h.get_by_label("Bỏ HS_Tach khỏi danh sách").click();
        h.run_steps(3);
        assert_eq!(chon.take(), Some(ChonTrangChu::XoaGanDay(1)));
        h.get_by_label("Xoá lịch sử").click();
        h.run_steps(3);
        assert_eq!(chon.take(), Some(ChonTrangChu::XoaHet));
        // 5 dòng vừa cửa sổ 1200×742 không cần cuộn
        let r = h.get_by_label("Xoá lịch sử").rect();
        assert!(r.top() + 30.0 + 5.0 * CAO_DONG < 742.0 - crate::giao_dien::chan_trang::CAO, "khối gần đây 5 dòng nằm trong màn: đầu khối y = {}", r.top());
    }

    #[test]
    fn ds_menu_theo_thu_tu_o_va_bo_o_khong_co_man() {
        let ten = |luu_: &[&str]| ds_menu(&luu(luu_)).into_iter().map(|(t, _)| t).collect::<Vec<_>>();
        let mac_dinh = ten(&[]);
        assert_eq!(mac_dinh, ["Đếm trang A4", "Tách văn bản", "Sinh mục lục", "Bóc tách dữ liệu", "Xóa ghim", "Đổi tên (Bàn giao)", "Ký số", "Đóng gói SIP", "Scan Canon"]);
        assert_eq!(ten(&["xoa_ghim"])[..2], ["Xóa ghim", "Đếm trang A4"]);
        assert_eq!(ten(&["scan_canon", "nhaplieu"])[0], "Scan Canon");
        assert!(!ten(&["scan_canon", "nhaplieu"]).iter().any(|t| *t == "Nhaplieu.com"));
    }
}
