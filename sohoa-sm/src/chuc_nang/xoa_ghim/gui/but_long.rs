//! Bút lông xoá: tô tự do trên trang Gốc, chỗ tô được xoá như vùng xoá vẽ tay. Nút ngay sau "+" (thanh đầy đủ và mini),
//! phím P bật / tắt, `[` `]` đổi độ to khi bút bật (Shift bước lớn), Esc thôi. Chọn nét (bấm lên nét khi bút tắt) → thanh
//! nổi sửa độ to / mức xoá của riêng nét đó, Delete xoá. Kéo thanh độ to thì hiện vòng tròn xem trước đúng cỡ trên trang.

use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, Pos2, Rect, Shape, Stroke};

use super::bien_hinh::BienHinh;
use super::sua_vung::{keo_vung, Canh, ChonVung, CongCu};
use crate::chuc_nang::xoa_ghim::core::vung::{ViTri, Vung};
use super::thiet_ke as tk;
use super::ManXoaGhim;
use crate::chuc_nang::xoa_ghim::core::net_but::{DauBut, NetBut, BE_DAY_MAX, BE_DAY_MIN, MUC_MAC_DINH};
use crate::chuc_nang::xoa_ghim::core::vung::DPI_GOC;

/// Thời gian hiện vòng tròn xem trước sau lần đổi độ to cuối.
const XEM_CO: Duration = Duration::from_millis(900);
/// Bắt nét khi bấm: nới thêm (điểm màn) quanh bề dày.
const BAT_NET: f32 = 3.0;

/// Lượt kéo nét bút (như kéo vùng chữ nhật).
#[derive(Clone, Debug)]
pub enum KeoNet {
    /// Dời cả lựa chọn: nét + vùng vẽ đang chọn (bản lúc bắt đầu), điểm màn lúc bắt đầu.
    Doi { trang: u32, net: Vec<(ChonVung, NetBut)>, vung: Vec<(ChonVung, Vung)>, dau: Pos2 },
    /// Co giãn các nét đang chọn theo hộp bao chung: cạnh đang kéo, hộp lúc bắt đầu [x1, y1, x2, y2] (tỉ lệ trang).
    CoGian { trang: u32, canh: Canh, hop: [f32; 4], net: Vec<(ChonVung, NetBut)>, dau: Pos2 },
}

/// Trạng thái bút lông của màn.
#[derive(Debug)]
pub struct ButLong {
    pub bat: bool,
    /// Độ to nét mới (điểm ảnh @120 dpi).
    pub be_day: u32,
    /// Nét đang tô: (trang, điểm tỉ lệ trang gốc).
    dang: Option<(u32, Vec<(f32, f32)>)>,
    /// Loại đầu bút của nét mới.
    pub dau: DauBut,
    /// Đang kéo dời nét: (trang, nét, điểm lúc bắt đầu, điểm màn lúc bắt đầu).
    keo: Option<KeoNet>,
    /// Đầu bút xem trước cỡ giữa trang: (lúc đổi, bề dày, loại đầu) — kéo thanh độ to / đổi đầu bút.
    xem: Option<(Instant, u32, DauBut)>,
}

impl Default for ButLong {
    fn default() -> Self {
        ButLong { bat: true, be_day: super::super::core::net_but::BE_DAY_MAC_DINH, dau: DauBut::ChoiDay, keo: None, dang: None, xem: None }
    }
}

/// Hình mẫu đầu bút `dau` trong ô `o` (1 đoạn ngang ngắn, màu chữ).
fn ve_mau_dau(p: &egui::Painter, o: Rect, dau: DauBut, mau: Color32) {
    let r = o.height() * 0.42;
    let c = o.center();
    let dx = o.width() / 2.0 - r;
    ve_net(p, &[c - egui::vec2(dx, 0.0), c + egui::vec2(dx, 0.0)], r, (egui::Vec2::X, egui::Vec2::Y), dau, 7, mau);
}

/// Hộp chọn loại đầu bút, mỗi dòng có hình mẫu trước chữ.
fn chon_dau(ui: &mut egui::Ui, id: &str, dau: &mut DauBut) -> bool {
    const RONG_MAU: f32 = 34.0;
    let truoc = *dau;
    let mau_chu = ui.visuals().text_color();
    // Chữ đệm khoảng trống cho hình mẫu (số dấu cách theo phông đang dùng)
    let rong_cach = ui.painter().layout_no_wrap(" ".into(), egui::TextStyle::Button.resolve(ui.style()), mau_chu).size().x.max(1.0);
    let dem = " ".repeat(((RONG_MAU + 6.0) / rong_cach).ceil() as usize);
    let r = egui::ComboBox::from_id_salt(id).selected_text(format!("{dem}{}", dau.ten())).width(170.0).show_ui(ui, |ui| {
        for d in DauBut::TAT_CA {
            let h = ui.selectable_value(dau, d, format!("{dem}{}", d.ten()));
            let o = Rect::from_min_size(egui::pos2(h.rect.left() + 4.0, h.rect.center().y - 7.0), egui::vec2(RONG_MAU, 14.0));
            ve_mau_dau(ui.painter(), o, d, mau_chu);
        }
    });
    r.response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, "Đầu bút"));
    let o = Rect::from_min_size(egui::pos2(r.response.rect.left() + 6.0, r.response.rect.center().y - 7.0), egui::vec2(RONG_MAU, 14.0));
    ve_mau_dau(ui.painter(), o, *dau, mau_chu);
    *dau != truoc
}

/// Bán kính trên màn (điểm) của nét bề dày `be_day` ở ảnh `dpi`, `ty` = điểm màn / điểm ảnh.
fn ban_kinh_man(be_day: u32, dpi: f64, ty: f32) -> f32 {
    ((be_day as f64 * dpi / DPI_GOC / 2.0).max(1.0) as f32 * ty).max(1.0)
}

/// Màu nét trên trang Gốc: xanh trong suốt như vùng vẽ hình chữ nhật.
const MAU_NET: Color32 = tk::VUNG_VE_NEN;
const MAU_NET_CHON: Color32 = tk::VUNG_VE_NEN_CHON;

/// Vẽ 1 nét (điểm màn, nửa bề rộng màn `r`, trục trang `u`, `v` trên màn) đúng hình mặt nạ xoá: đầu tròn là 1 dải
/// đều; đầu chổi là từng sợi lông lệch tâm, đoạn đứt mực bỏ trống (chia đoạn ≤ 0,2·r để khớp chỗ đứt).
fn ve_net(p: &egui::Painter, diem: &[Pos2], r: f32, (u, v): (egui::Vec2, egui::Vec2), dau: DauBut, hat: u64, mau: Color32) {
    let soi = dau.soi(hat);
    if soi.is_empty() {
        if diem.len() > 1 {
            p.add(Shape::line(diem.to_vec(), Stroke::new(2.0 * r, mau)));
        }
        for q in [diem.first(), diem.last()].into_iter().flatten() {
            p.circle_filled(*q, r, mau);
        }
        return;
    }
    for (i, s) in soi.iter().enumerate() {
        let lech = u * (s.ox * r) + v * (s.oy * r);
        let day = (2.0 * s.r * r).max(0.8);
        if diem.len() == 1 {
            if s.co_muc(i, 0.0, hat) {
                p.circle_filled(diem[0] + lech, day / 2.0, mau);
            }
            continue;
        }
        let mut chay: Vec<Pos2> = Vec::new();
        let mut quang = 0.0f32;
        for w in diem.windows(2) {
            let (a, b) = (w[0] + lech, w[1] + lech);
            let dai = a.distance(b);
            let n = ((dai / (0.2 * r).max(1.0)).ceil() as usize).max(1);
            for j in 0..n {
                let (q0, q1) = (a + (b - a) * (j as f32 / n as f32), a + (b - a) * ((j + 1) as f32 / n as f32));
                let giua = (quang + dai * (j as f32 + 0.5) / n as f32) / r;
                if s.co_muc(i, giua, hat) {
                    if chay.is_empty() {
                        chay.push(q0);
                    }
                    chay.push(q1);
                } else if !chay.is_empty() {
                    p.add(Shape::line(std::mem::take(&mut chay), Stroke::new(day, mau)));
                }
            }
            quang += dai;
        }
        if chay.len() > 1 {
            p.add(Shape::line(chay, Stroke::new(day, mau)));
        }
    }
}

/// Con trỏ bút theo hình đầu bút (không viền tròn bao): tròn = đĩa trong suốt, chổi = các sợi lông.
fn ve_con_tro(p: &egui::Painter, q: Pos2, r: f32, (u, v): (egui::Vec2, egui::Vec2), dau: DauBut) {
    let soi = dau.soi(7);
    if soi.is_empty() {
        p.circle_filled(q, r, tk::VUNG_VE_NEN_CHON);
        return;
    }
    for s in &soi {
        p.circle_filled(q + u * (s.ox * r) + v * (s.oy * r), (s.r * r).max(0.7), tk::VUNG_VE_VIEN.gamma_multiply(0.55));
    }
}

/// Nét trên trang Gốc vẽ như vùng chọn: dải trong suốt bản rộng 2·`r` (nhìn xuyên thấy nội dung bên dưới) + viền mảnh
/// 2 mép và 2 đầu tròn. Hình chổi chi tiết chỉ thấy ở kết quả (Đích).
fn ve_vung_net(p: &egui::Painter, diem: &[Pos2], r: f32, nen: Color32, vien: Stroke) {
    if diem.len() == 1 {
        p.circle(diem[0], r, nen, vien);
        return;
    }
    p.add(Shape::line(diem.to_vec(), Stroke::new(2.0 * r, nen)));
    // Pháp tuyến tại từng điểm (trung bình 2 đoạn kề) → 2 mép
    let n = diem.len();
    let phap = |i: usize| {
        let a = diem[i.saturating_sub(1)];
        let b = diem[(i + 1).min(n - 1)];
        let d = (b - a).normalized();
        egui::vec2(-d.y, d.x)
    };
    let trai: Vec<Pos2> = (0..n).map(|i| diem[i] + phap(i) * r).collect();
    let phai: Vec<Pos2> = (0..n).map(|i| diem[i] - phap(i) * r).collect();
    p.add(Shape::line(trai, vien));
    p.add(Shape::line(phai, vien));
    // 2 đầu: nửa vòng tròn
    for (q, huong) in [(diem[0], diem[0] - diem[1.min(n - 1)]), (diem[n - 1], diem[n - 1] - diem[n - 2])] {
        let h = huong.normalized();
        let g0 = h.y.atan2(h.x) - std::f32::consts::FRAC_PI_2;
        let cung: Vec<Pos2> = (0..=16).map(|k| {
            let g = g0 + std::f32::consts::PI * k as f32 / 16.0;
            q + egui::vec2(g.cos(), g.sin()) * r
        }).collect();
        p.add(Shape::convex_polygon(cung.clone(), nen, Stroke::NONE));
        p.add(Shape::line(cung, vien));
    }
}

/// Véc-tơ đơn vị trên màn của trục x / y trang gốc (trang xoay / nghiêng thì ô vuông quay theo).
fn truc(bh: &BienHinh) -> (egui::Vec2, egui::Vec2) {
    let (a, b, c) = (bh.ra_man(Pos2::new(0.5, 0.5)), bh.ra_man(Pos2::new(0.6, 0.5)), bh.ra_man(Pos2::new(0.5, 0.6)));
    ((b - a).normalized(), (c - a).normalized())
}

/// Khoảng cách từ `q` tới đường gấp khúc `diem` (cùng hệ toạ độ).
fn kc_toi_net(q: Pos2, diem: &[Pos2]) -> f32 {
    if diem.len() == 1 {
        return q.distance(diem[0]);
    }
    diem.windows(2)
        .map(|s| {
            let (a, b) = (s[0], s[1]);
            let ab = b - a;
            let t = if ab.length_sq() > 0.0 { ((q - a).dot(ab) / ab.length_sq()).clamp(0.0, 1.0) } else { 0.0 };
            q.distance(a + ab * t)
        })
        .fold(f32::MAX, f32::min)
}

impl ManXoaGhim {
    /// Bật / tắt bút (tắt vẽ − / +, bỏ chọn vùng / nét).
    pub(super) fn bat_but(&mut self) {
        self.but.bat = !self.but.bat;
        self.but.dang = None;
        if self.but.bat {
            self.ve = None;
            self.bo.chon.clear();
            self.bo.net_chon.clear();
            // Bút tô theo từng trang: đang Mọi trang thì chuyển sang Trang chọn (xem trước chỉ vẽ lại trang đang tô)
            if self.loc_trang == super::LocTrang::TatCa {
                self.loc_trang = super::LocTrang::TrangChon;
            }
        }
    }

    /// Thanh nổi của bút ở góc trên trái khung Gốc (chỉ khi bút bật): độ to + loại đầu bút. Không đặt trong hàng nút
    /// vì bút bật sẵn lúc mở màn — thêm ~170 điểm vào hàng sẽ đẩy nút Scan hướng… xuống dưới nhóm phải ở mọi bề rộng.
    pub(super) fn thanh_but_noi(&mut self, ui: &egui::Ui, goc: Rect) {
        if !self.but.bat || self.cong_cu != CongCu::XoaGhim || !self.dang_mo() {
            return;
        }
        egui::Area::new(ui.scope_id().with("xg_thanh_but_noi")).order(egui::Order::Middle).fixed_pos(goc.left_top() + egui::vec2(10.0, 8.0)).show(ui.ctx(), |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().slider_width = 90.0;
                    let r = ui
                        .add(egui::Slider::new(&mut self.but.be_day, BE_DAY_MIN..=BE_DAY_MAX).logarithmic(true).suffix(" px"))
                        .on_hover_text("Độ to bút lông (điểm ảnh ở 120 dpi) · [ ] đổi nhanh (Shift: bước lớn)");
                    let truoc = self.but.dau;
                    chon_dau(ui, "xg_dau_but", &mut self.but.dau);
                    if r.changed() || r.dragged() || self.but.dau != truoc {
                        self.but.xem = Some((Instant::now(), self.but.be_day, self.but.dau));
                    }
                });
            });
        });
    }

    /// Phím của bút: P bật / tắt; khi bút bật `[` `]` đổi độ to (thay cho nghiêng). Gọi trước phím chung của màn.
    pub(super) fn phim_but(&mut self, ctx: &egui::Context) {
        if self.cong_cu != CongCu::XoaGhim || !self.dang_mo() {
            return;
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::P)) {
            self.bat_but();
        }
        if !self.but.bat {
            return;
        }
        let doi = ctx.input_mut(|i| {
            let mut d = 0i64;
            for (m, buoc) in [(egui::Modifiers::NONE, 2), (egui::Modifiers::SHIFT, 10)] {
                if i.consume_key(m, egui::Key::OpenBracket) {
                    d -= buoc;
                }
                if i.consume_key(m, egui::Key::CloseBracket) {
                    d += buoc;
                }
            }
            d
        });
        if doi != 0 {
            self.but.be_day = (self.but.be_day as i64 + doi).clamp(BE_DAY_MIN as i64, BE_DAY_MAX as i64) as u32;
            self.but.xem = Some((Instant::now(), self.but.be_day, self.but.dau));
        }
    }

    /// Vẽ các nét áp cho trang `t` (nét đang chọn đậm hơn) + vòng tròn xem trước cỡ ở giữa trang đang xem.
    pub(super) fn ve_net_trang(&self, ui: &egui::Ui, t: u32, bh: &BienHinh, dpi: f64, ty: f32) {
        let p = ui.painter().with_clip_rect(ui.clip_rect().intersect(bh.o));
        let man = |d: &[(f32, f32)]| d.iter().map(|&(x, y)| bh.ra_man(Pos2::new(x, y))).collect::<Vec<_>>();
        let uv = truc(bh);
        for (c, n) in self.bo.net_cua_trang(t) {
            let chon = self.bo.net_chon.contains(&c);
            let diem = man(&n.diem);
            // Viền mờ 2 mép chỉ hiện khi nét đang chọn
            let vien = if chon { Stroke::new(1.0, tk::VUNG_VE_VIEN.gamma_multiply(0.55)) } else { Stroke::NONE };
            ve_vung_net(&p, &diem, ban_kinh_man(n.be_day_px, dpi, ty), if chon { MAU_NET_CHON } else { MAU_NET }, vien);
        }
        if let Some((tr, d)) = &self.but.dang {
            if *tr == t {
                ve_vung_net(&p, &man(d), ban_kinh_man(self.but.be_day, dpi, ty), MAU_NET, Stroke::NONE);
            }
        }
        if let Some((luc, be_day, dau)) = self.but.xem {
            if luc.elapsed() < XEM_CO && t == self.trang {
                let r = ban_kinh_man(be_day, dpi, ty);
                // Mẫu 1 đoạn ngang dài 3 lần bề rộng ở giữa trang, viền tròn đúng cỡ đầu bút
                let c = bh.o.center();
                ve_net(&p, &[c - uv.0 * (3.0 * r), c + uv.0 * (3.0 * r)], r, uv, dau, 7, MAU_NET);
                ve_con_tro(&p, c, r, uv, dau);
                ui.ctx().request_repaint_after(Duration::from_millis(100));
            }
        }
    }

    /// Trang Đích chưa có ảnh mới (đang chờ luồng xem trước): tô tạm các nét của trang bằng màu giấy ngay trên ảnh cũ,
    /// kể cả nét đang tô — thấy kết quả tức thì, ảnh thật thay vào khi xong (nét mức 100 cho ra đúng như vậy).
    pub(super) fn ve_net_cho_dich(&self, ui: &egui::Ui, t: u32, bh: &BienHinh, ma: u64) {
        let Some(a) = self.anh.get(&t) else { return };
        let dang = self.but.dang.as_ref().filter(|(tr, _)| *tr == t);
        if a.ma == ma && dang.is_none() {
            return;
        }
        let dpi = a.dpi as f64;
        let ty = bh.man_tren_anh(a.co_anh.0 as f32, a.co_anh.1 as f32);
        let mau = Color32::from_rgb(a.nen[0], a.nen[1], a.nen[2]);
        let p = ui.painter().with_clip_rect(ui.clip_rect().intersect(bh.o));
        
        let man = |d: &[(f32, f32)]| d.iter().map(|&(x, y)| bh.ra_man(Pos2::new(x, y))).collect::<Vec<_>>();
        if a.ma != ma {
            for (_, n) in self.bo.net_cua_trang(t) {
                ve_vung_net(&p, &man(&n.diem), ban_kinh_man(n.be_day_px, dpi, ty), mau, Stroke::NONE);
            }
        }
        if let Some((_, d)) = dang {
            ve_vung_net(&p, &man(d), ban_kinh_man(self.but.be_day, dpi, ty), mau, Stroke::NONE);
        }
    }

    /// Chế độ bút trên trang `t`: con trỏ tròn đúng cỡ, kéo / bấm để tô, thả chuột → thêm nét theo phạm vi trang.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn lop_but(&mut self, ph: &egui::Response, t: u32, bh: &BienHinh, ctx: &egui::Context, (w, h): (f32, f32), dpi: f64, ty: f32) {
        let r = ban_kinh_man(self.but.be_day, dpi, ty);
        let ti_le = |q: Pos2| {
            let f = bh.tu_man(q);
            (f.x.clamp(0.0, 1.0), f.y.clamp(0.0, 1.0))
        };
        if let Some(q) = ph.hover_pos() {
            ctx.set_cursor_icon(egui::CursorIcon::None);
            let lop = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("xg_con_tro_but")));
            ve_con_tro(&lop, q, r, truc(bh), self.but.dau);
        }
        if ph.drag_started() || ph.clicked() {
            if let Some(q) = ctx.input(|i| i.pointer.press_origin()).or(ph.interact_pointer_pos()) {
                self.but.dang = Some((t, vec![ti_le(q)]));
            }
        }
        if let (Some((tr, d)), Some(q)) = (&mut self.but.dang, ctx.pointer_latest_pos()) {
            if *tr == t && ph.dragged() {
                // Bỏ điểm sát điểm trước (< 1/4 bán kính) cho nét gọn
                let moi = ti_le(q);
                let cuoi = d[d.len() - 1];
                let kc = (((moi.0 - cuoi.0) * w) * ty).hypot(((moi.1 - cuoi.1) * h) * ty);
                if kc >= (r / 4.0).max(1.0) {
                    d.push(moi);
                }
            }
        }
        let xong = ph.clicked() || ph.drag_stopped() || (self.but.dang.is_some() && !ctx.input(|i| i.pointer.primary_down()));
        if xong {
            if let Some((tr, diem)) = self.but.dang.take() {
                if tr == t {
                    let mau = NetBut { ap_trang: crate::chuc_nang::xoa_ghim::core::vung::ApTrang::TatCa, muc: MUC_MAC_DINH, be_day_px: self.but.be_day, dau: self.but.dau, diem };
                    let muc = self.muc_ve(t);
                    if !self.bo.them_net(mau, &muc) && matches!(muc, super::sua_vung::Muc::Rieng(_)) && self.bo.id_file.is_none() {
                        self.loi = Some("Không đọc được PDF này — không tô được nét riêng".into());
                    }
                } else {
                    self.but.dang = Some((tr, diem));
                }
            }
        }
    }

    /// Tên nét như tên vùng: "Nét 1", "Nét 2"… theo thứ tự nét chung rồi riêng.
    pub(super) fn ten_net(&self, c: ChonVung) -> String {
        let k = self.bo.moi_net().iter().position(|x| *x == c).map_or(0, |i| i + 1);
        format!("Nét {k}")
    }

    /// Hộp bao trên màn của nét `n` (gồm bề rộng nét).
    pub(super) fn hop_net_man(&self, n: &NetBut, bh: &BienHinh, dpi: f64, ty: f32) -> Rect {
        let r = ban_kinh_man(n.be_day_px, dpi, ty);
        Rect::from_points(&n.diem.iter().map(|&(x, y)| bh.ra_man(Pos2::new(x, y))).collect::<Vec<_>>()).expand(r)
    }

    /// Hộp bao chung (tỉ lệ trang, đã nới nửa bề rộng) của các nét đang chọn áp trang `t`.
    pub(super) fn hop_net_chon(&self, t: u32, (w, h): (f32, f32), dpi: f64) -> Option<[f32; 4]> {
        let mut hop: Option<[f32; 4]> = None;
        for &c in &self.bo.net_chon {
            let Some(n) = self.bo.lay_net(c).filter(|n| n.ap_trang.ap_dung(t)) else { continue };
            let r = n.ban_kinh(dpi) as f32;
            let (rx, ry) = (r / w.max(1.0), r / h.max(1.0));
            for &(x, y) in &n.diem {
                let k = hop.get_or_insert([x - rx, y - ry, x + rx, y + ry]);
                *k = [k[0].min(x - rx), k[1].min(y - ry), k[2].max(x + rx), k[3].max(y + ry)];
            }
        }
        hop
    }

    /// 8 tay nắm (góc + giữa cạnh) của hộp `hop` trên màn: (vị trí, cạnh kéo).
    fn tay_nam_net(bh: &BienHinh, hop: [f32; 4]) -> Vec<(Pos2, Canh)> {
        let [x1, y1, x2, y2] = hop;
        let (cx, cy) = ((x1 + x2) / 2.0, (y1 + y2) / 2.0);
        let c = |trai, tren, phai, duoi| Canh { trai, tren, phai, duoi };
        [
            (x1, y1, c(true, true, false, false)),
            (x2, y1, c(false, true, true, false)),
            (x2, y2, c(false, false, true, true)),
            (x1, y2, c(true, false, false, true)),
            (cx, y1, c(false, true, false, false)),
            (x2, cy, c(false, false, true, false)),
            (cx, y2, c(false, false, false, true)),
            (x1, cy, c(true, false, false, false)),
        ]
        .into_iter()
        .map(|(x, y, canh)| (bh.ra_man(Pos2::new(x, y)), canh))
        .collect()
    }

    /// Vẽ tay nắm co giãn của các nét đang chọn (như vùng vẽ đang chọn; không viền quanh nét).
    pub(super) fn ve_tay_nam_net(&self, ui: &egui::Ui, t: u32, bh: &BienHinh, wh: (f32, f32), dpi: f64) {
        if self.but.bat {
            return;
        }
        let Some(hop) = self.hop_net_chon(t, wh, dpi) else { return };
        let p = ui.painter();
        for (q, _) in Self::tay_nam_net(bh, hop) {
            let on = Rect::from_center_size(q, egui::vec2(tk::TAY_NAM, tk::TAY_NAM));
            p.rect(on, 0.0, Color32::WHITE, Stroke::new(1.5, tk::TAY_NAM_VIEN), egui::StrokeKind::Inside);
        }
    }

    /// Tay nắm của nét đang chọn dưới điểm màn `q` (cạnh kéo).
    pub(super) fn canh_net_tai(&self, t: u32, q: Pos2, bh: &BienHinh, wh: (f32, f32), dpi: f64) -> Option<Canh> {
        let hop = self.hop_net_chon(t, wh, dpi)?;
        Self::tay_nam_net(bh, hop).into_iter().find(|(p, _)| p.distance(q) <= tk::TAY_NAM * 0.5 + 4.0).map(|(_, c)| c)
    }

    /// Bắt đầu co giãn các nét đang chọn bằng tay nắm `canh` (ghi 1 bước hoàn tác).
    pub(super) fn bat_dau_co_gian_net(&mut self, t: u32, canh: Canh, q: Pos2, wh: (f32, f32), dpi: f64) {
        let Some(hop) = self.hop_net_chon(t, wh, dpi) else { return };
        let net: Vec<(ChonVung, NetBut)> = self.bo.net_chon.iter().filter_map(|&c| self.bo.lay_net(c).filter(|n| n.ap_trang.ap_dung(t)).map(|n| (c, n.clone()))).collect();
        self.bo.ghi_buoc();
        self.but.keo = Some(KeoNet::CoGian { trang: t, canh, hop, net, dau: q });
    }

    /// Bắt đầu dời lựa chọn từ nét `c` (chưa chọn thì chọn riêng nó): dời mọi nét đang chọn cùng các vùng vẽ đang chọn
    /// của trang `t`. Ghi 1 bước hoàn tác.
    pub(super) fn bat_dau_keo_net(&mut self, t: u32, c: Option<ChonVung>, q: Pos2) {
        if let Some(c) = c {
            if !self.bo.net_chon.contains(&c) {
                self.bo.chon.clear();
                self.bo.net_chon = vec![c];
            }
        }
        let net: Vec<(ChonVung, NetBut)> = self.bo.net_chon.iter().filter_map(|&x| self.bo.lay_net(x).map(|n| (x, n.clone()))).collect();
        let vung: Vec<(ChonVung, Vung)> = self.bo.chon.iter().filter_map(|&x| self.bo.lay(x).filter(|v| v.vi_tri == ViTri::Tay && v.ap_trang.ap_dung(t)).map(|v| (x, v.clone()))).collect();
        if net.is_empty() && vung.is_empty() {
            return;
        }
        self.bo.ghi_buoc();
        self.but.keo = Some(KeoNet::Doi { trang: t, net, vung, dau: q });
    }

    /// Lượt kéo nét ở trang `t`; `true` khi đang kéo (lớp vùng bỏ qua thao tác kéo khác).
    pub(super) fn keo_net(&mut self, ph: &egui::Response, t: u32, bh: &BienHinh, ctx: &egui::Context, (w, h): (f32, f32), dpi: f64) -> bool {
        let Some(keo) = self.but.keo.clone() else { return false };
        let (tr, dau) = match &keo {
            KeoNet::Doi { trang, dau, .. } | KeoNet::CoGian { trang, dau, .. } => (*trang, *dau),
        };
        if tr != t {
            return false;
        }
        if let Some(q) = ctx.pointer_latest_pos() {
            let (a, b) = (bh.tu_man(dau), bh.tu_man(q));
            let (dx, dy) = (b.x - a.x, b.y - a.y);
            match &keo {
                KeoNet::Doi { net, vung, .. } => {
                    for (c, n) in net {
                        self.bo.dich_net(*c, &n.diem, (dx, dy));
                    }
                    for (c, g) in vung {
                        let moi = keo_vung(g, Canh::default(), (dx as f64 * w as f64, dy as f64 * h as f64), (w as f64, h as f64), dpi);
                        if let Some(v) = self.bo.lay_mut(*c) {
                            *v = moi;
                        }
                    }
                    if !vung.is_empty() {
                        self.bo.sua_chon();
                    }
                    ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
                }
                KeoNet::CoGian { canh, hop, net, .. } => {
                    let [x1, y1, x2, y2] = *hop;
                    let toi = 0.01;
                    let nx1 = if canh.trai { (x1 + dx).min(x2 - toi) } else { x1 };
                    let nx2 = if canh.phai { (x2 + dx).max(x1 + toi) } else { x2 };
                    let ny1 = if canh.tren { (y1 + dy).min(y2 - toi) } else { y1 };
                    let ny2 = if canh.duoi { (y2 + dy).max(y1 + toi) } else { y2 };
                    let (sx, sy) = ((nx2 - nx1) / (x2 - x1).max(1e-6), (ny2 - ny1) / (y2 - y1).max(1e-6));
                    // Bề rộng nét co giãn theo trung bình nhân 2 chiều (kéo dày ra khi phóng to diện tích)
                    let k = (sx * sy).sqrt();
                    for (c, n) in net {
                        let moi = NetBut {
                            be_day_px: ((n.be_day_px as f32 * k).round() as u32).clamp(BE_DAY_MIN, BE_DAY_MAX),
                            diem: n.diem.iter().map(|&(x, y)| ((nx1 + (x - x1) * sx).clamp(0.0, 1.0), (ny1 + (y - y1) * sy).clamp(0.0, 1.0))).collect(),
                            ..n.clone()
                        };
                        self.bo.thay_net(*c, moi);
                    }
                }
            }
        }
        if ph.drag_stopped() || !ctx.input(|i| i.pointer.primary_down()) {
            self.but.keo = None;
        }
        true
    }

    /// Nét trên cùng tại điểm màn `q` của trang `t` (riêng / vẽ sau ưu tiên).
    pub(super) fn tim_net(&self, t: u32, q: Pos2, bh: &BienHinh, dpi: f64, ty: f32) -> Option<ChonVung> {
        self.bo.net_cua_trang(t).into_iter().rev().find_map(|(c, n)| {
            let diem: Vec<Pos2> = n.diem.iter().map(|&(x, y)| bh.ra_man(Pos2::new(x, y))).collect();
            (kc_toi_net(q, &diem) <= ban_kinh_man(n.be_day_px, dpi, ty) + BAT_NET).then_some(c)
        })
    }

}
