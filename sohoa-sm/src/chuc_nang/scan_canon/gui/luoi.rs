//! Lưới ảnh nhỏ của màn quét: ô trang theo lần nạp giấy, ô đang xử lý, ô tờ chưa nhận. Viết riêng cho Scan Canon
//! (lưới Xóa ghim gắn với màn của nó). Chỉ vẽ các hàng đang nhìn thấy nên lô nghìn trang vẫn nhẹ.

use std::collections::HashMap;
use std::ops::Range;

use eframe::egui::{self, Color32, Pos2, Rect, Sense, Stroke, StrokeKind};

use super::font;
use crate::chuc_nang::scan_canon::core::lo::{LoaiMay, Nhan, TrangLo};
use crate::chuc_nang::scan_canon::core::may_quet::{so_tu_ten_tep, MatTrang};
use crate::chung::pdf::anh::Anh;
use crate::giao_dien::bo_chon::{BoChon, PhimPhu};

/// Cỡ ảnh nhỏ (chiều rộng khung ảnh, điểm) theo nút − / +.
pub(crate) const CO_ANH: [f32; 4] = [80.0, 112.0, 150.0, 200.0];
pub(crate) const CO_MAC_DINH: usize = 1;
const KHE_X: f32 = 14.0;
const KHE_Y: f32 = 12.0;
const LE: f32 = 16.0;
const CAO_NGAN: f32 = 34.0;
/// Số texture tối đa giữ lại; vượt thì bỏ các texture không vẽ ở khung hình này.
const TEXTURE_TOI_DA: usize = 300;
pub(crate) const NEN: Color32 = Color32::from_rgb(0xe4, 0xe6, 0xea);

/// Mục của lưới theo thứ tự hiện.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Muc {
    /// Dòng ngăn một lần nạp: lần, giờ, trang từ–đến, số tờ, PDF dự kiến.
    Ngan { lan: u32, gio: String, tu: u32, den: u32, so_to: u32, pdf: String },
    /// Chỉ số trong `lo.trang`.
    Trang(usize),
    /// Trang đã nhận, đang xử lý (số file dự kiến).
    ChoXuLy(u32),
    /// Tờ chưa nhận vì máy dừng giữa chừng.
    ThieuTo(u32),
}

/// Một hàng của lưới: dòng ngăn hoặc một dãy ô.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Hang {
    pub y: f32,
    pub cao: f32,
    /// Chỉ số trong danh sách mục.
    pub muc: Range<usize>,
    pub ngan: bool,
}

pub(crate) fn rong_o(co: f32) -> f32 {
    co + 12.0
}

pub(crate) fn cao_o(co: f32) -> f32 {
    6.0 + co * 1.3 + 5.0 + crate::giao_dien::chu_de::khung(15.0) + 6.0
}

pub(crate) fn so_cot(rong: f32, co: f32) -> usize {
    (((rong + KHE_X) / (rong_o(co) + KHE_X)).floor() as usize).max(1)
}

/// Chia mục thành hàng: mỗi dòng ngăn một hàng riêng, các ô còn lại xếp `so_cot` ô một hàng.
pub(crate) fn chia_hang(muc: &[Muc], so_cot: usize, cao_o: f32) -> (Vec<Hang>, f32) {
    let so_cot = so_cot.max(1);
    let (mut hang, mut y, mut i) = (Vec::new(), 0.0, 0);
    while i < muc.len() {
        if matches!(muc[i], Muc::Ngan { .. }) {
            let cao_ngan = crate::giao_dien::chu_de::khung(CAO_NGAN);
            hang.push(Hang { y, cao: cao_ngan, muc: i..i + 1, ngan: true });
            y += cao_ngan;
            i += 1;
        } else {
            let mut j = i;
            while j < muc.len() && j - i < so_cot && !matches!(muc[j], Muc::Ngan { .. }) {
                j += 1;
            }
            hang.push(Hang { y, cao: cao_o, muc: i..j, ngan: false });
            y += cao_o + KHE_Y;
            i = j;
        }
    }
    (hang, y)
}

/// Mô tả PDF dự kiến của một lần nạp (tên thật chỉ có khi chọn thư mục lúc lưu).
fn mo_ta_pdf(gop: bool, lan_thu: usize) -> String {
    if gop {
        "gộp vào một PDF cho tới khi Lưu".into()
    } else {
        format!("PDF thứ {lan_thu}")
    }
}

/// Dựng danh sách mục. `chi_nghi` = tab Nghi trắng (chỉ trang máy cho là trắng / nghi, không có dòng ngăn).
#[allow(clippy::too_many_arguments)]
pub(crate) fn dung_muc(trang: &[TrangLo], to: &[u32], chi_nghi: bool, cho_xu_ly: usize, thieu_to: Option<u32>, gop: bool, gio: &HashMap<u32, String>) -> Vec<Muc> {
    let mut ra = Vec::with_capacity(trang.len() + 8);
    if chi_nghi {
        ra.extend(trang.iter().enumerate().filter(|(_, t)| t.loai_may != LoaiMay::NoiDung).map(|(i, _)| Muc::Trang(i)));
        return ra;
    }
    let so_cua = |i: usize| so_tu_ten_tep(&trang[i].tep).unwrap_or(0);
    let mut lan_thu = 0;
    let mut i = 0;
    while i < trang.len() {
        let lan = trang[i].lan_nap;
        let mut j = i;
        while j < trang.len() && trang[j].lan_nap == lan {
            j += 1;
        }
        lan_thu += 1;
        let (to_dau, to_cuoi) = (to[i], to[j - 1]);
        ra.push(Muc::Ngan { lan, gio: gio.get(&lan).cloned().unwrap_or_default(), tu: so_cua(i), den: so_cua(j - 1), so_to: to_cuoi - to_dau + 1, pdf: mo_ta_pdf(gop, lan_thu) });
        ra.extend((i..j).map(Muc::Trang));
        i = j;
    }
    let tiep = trang.last().and_then(|t| so_tu_ten_tep(&t.tep)).map_or(1, |s| s + 1);
    ra.extend((0..cho_xu_ly as u32).map(|k| Muc::ChoXuLy(tiep + k)));
    if let Some(t) = thieu_to {
        ra.push(Muc::ThieuTo(t));
    }
    ra
}

/// Texture ảnh nhỏ, tạo khi ô hiện ra và bỏ bớt khi quá nhiều.
#[derive(Default)]
pub(crate) struct KhoTexture {
    ds: HashMap<u32, (egui::TextureHandle, u64)>,
}

impl KhoTexture {
    fn lay(&mut self, ctx: &egui::Context, so: u32, anh: &Anh, khung: u64) -> egui::TextureHandle {
        let e = self.ds.entry(so).or_insert_with(|| {
            let mau = if anh.kenh == 1 { egui::ColorImage::from_gray([anh.rong, anh.cao], &anh.du_lieu) } else { egui::ColorImage::from_rgb([anh.rong, anh.cao], &anh.du_lieu) };
            (ctx.load_texture(format!("sc_trang_{so}"), mau, egui::TextureOptions::LINEAR), khung)
        });
        e.1 = khung;
        e.0.clone()
    }

    fn don(&mut self, khung: u64) {
        if self.ds.len() > TEXTURE_TOI_DA {
            self.ds.retain(|_, (_, k)| *k == khung);
        }
    }

    #[cfg(test)]
    pub(crate) fn so_luong(&self) -> usize {
        self.ds.len()
    }
}

#[derive(Default)]
pub(crate) struct TrangThaiLuoi {
    pub tex: KhoTexture,
    khung: u64,
}

/// Việc người dùng làm trên lưới.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ViecLuoi {
    PhongTo(u32),
}

pub(crate) struct DuLieu<'a> {
    pub trang: &'a [TrangLo],
    pub to: &'a [u32],
    pub muc: &'a [Muc],
    pub anh: &'a HashMap<u32, Anh>,
    pub co: f32,
}

/// Vẽ lưới trong vùng còn lại của `ui`; tự cuộn theo trang mới tới khi người dùng đang ở cuối.
pub(crate) fn ve(ui: &mut egui::Ui, d: &DuLieu, tt: &mut TrangThaiLuoi, chon: &mut BoChon) -> Option<ViecLuoi> {
    tt.khung += 1;
    let khung = tt.khung;
    let rong = (ui.available_width() - 2.0 * LE - 8.0).max(rong_o(d.co));
    let n_cot = so_cot(rong, d.co);
    let cot = ((rong - KHE_X * (n_cot - 1) as f32) / n_cot as f32).max(rong_o(d.co));
    let (hang, tong) = chia_hang(d.muc, n_cot, cao_o(d.co));
    let thu_tu: Vec<u32> = d.muc.iter().filter_map(|m| if let Muc::Trang(i) = m { so_tu_ten_tep(&d.trang[*i].tep) } else { None }).collect();
    chon.giu_trong(&thu_tu);
    let mut viec = None;
    let phu = ui.input(|i| PhimPhu { ctrl: i.modifiers.command, shift: i.modifiers.shift });
    egui::ScrollArea::vertical().id_salt("sc_luoi").auto_shrink([false, false]).stick_to_bottom(true).show_viewport(ui, |ui, vung_nhin| {
        ui.set_height(tong + 20.0);
        let goc = ui.min_rect().min + egui::vec2(LE, 6.0);
        let (tu, den) = (vung_nhin.top() - 6.0, vung_nhin.bottom() + 6.0);
        for h in hang.iter().filter(|h| h.y + h.cao + KHE_Y >= tu && h.y <= den) {
            if h.ngan {
                if let Muc::Ngan { lan, gio, tu, den, so_to, pdf } = &d.muc[h.muc.start] {
                    ve_ngan(ui, Rect::from_min_size(goc + egui::vec2(0.0, h.y), egui::vec2(rong, h.cao)), *lan, gio, (*tu, *den), *so_to, pdf);
                }
                continue;
            }
            for (c, mi) in h.muc.clone().enumerate() {
                let r = Rect::from_min_size(goc + egui::vec2(c as f32 * (cot + KHE_X), h.y), egui::vec2(cot, h.cao));
                match &d.muc[mi] {
                    Muc::Trang(i) => {
                        let t = &d.trang[*i];
                        let so = so_tu_ten_tep(&t.tep).unwrap_or(0);
                        let ten = ten_o(so, d.to[*i], t.mat);
                        let ph = ui.interact(r, ui.scope_id().with(("sc_o", so)), Sense::click());
                        ph.widget_info(|| egui::WidgetInfo::selected(egui::Role::ListItem, true, chon.co(so), &ten));
                        ve_o_trang(ui, r, t, d.anh.get(&so), &ten, so, d.co, &ph, chon.co(so), chon.tieu_diem == Some(so), tt, khung);
                        if ph.clicked() {
                            chon.nhan(Some(so), phu, &thu_tu);
                        }
                        if ph.double_clicked() {
                            viec = Some(ViecLuoi::PhongTo(so));
                        }
                    }
                    Muc::ChoXuLy(so) => ve_o_cho(ui, r, *so, d.co),
                    Muc::ThieuTo(to) => ve_o_thieu(ui, r, *to, d.co),
                    Muc::Ngan { .. } => {}
                }
            }
        }
    });
    tt.tex.don(khung);
    viec
}

/// "49 · tờ 25 trước".
pub(crate) fn ten_o(so: u32, to: u32, mat: MatTrang) -> String {
    format!("{so} · tờ {to} {}", if mat == MatTrang::Truoc { "trước" } else { "sau" })
}

fn ve_ngan(ui: &mut egui::Ui, r: Rect, lan: u32, gio: &str, (tu, den): (u32, u32), so_to: u32, pdf: &str) {
    let p = ui.painter().clone();
    let y = r.center().y + 3.0;
    let g1 = p.layout_no_wrap(format!("Lần nạp {lan}"), font(11.5, false), Color32::from_rgb(0x1f, 0x23, 0x28));
    let mut x = r.left();
    let rong1 = g1.size().x;
    p.galley(Pos2::new(x, y - g1.size().y / 2.0), g1, Color32::PLACEHOLDER);
    x += rong1 + 10.0;
    let gio = if gio.is_empty() { String::new() } else { format!("{gio} · ") };
    let g2 = p.layout_no_wrap(format!("{gio}trang {tu}–{den} ({so_to} tờ)"), font(11.5, false), Color32::from_rgb(0x4b, 0x55, 0x63));
    let rong2 = g2.size().x;
    p.galley(Pos2::new(x, y - g2.size().y / 2.0), g2, Color32::PLACEHOLDER);
    x += rong2 + 10.0;
    let g3 = p.layout_no_wrap(format!("→ {pdf}"), font(11.5, false), Color32::from_rgb(0x1f, 0x5f, 0xbf));
    let rong3 = g3.size().x;
    p.galley(Pos2::new(x, y - g3.size().y / 2.0), g3, Color32::PLACEHOLDER);
    x += rong3 + 10.0;
    if x < r.right() {
        p.hline(x..=r.right(), y, Stroke::new(1.0, Color32::from_rgb(0xc9, 0xcd, 0xd3)));
    }
    // Nhãn cho đọc màn hình / kiểm thử: một dòng mô tả cả lần nạp
    let ph = ui.interact(r, ui.scope_id().with(("sc_ngan", lan)), Sense::hover());
    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Heading, true, format!("Lần nạp {lan}")));
}

#[allow(clippy::too_many_arguments)]
fn ve_o_trang(ui: &mut egui::Ui, r: Rect, t: &TrangLo, anh: Option<&Anh>, ten: &str, so: u32, co: f32, ph: &egui::Response, chon: bool, tieu_diem: bool, tt: &mut TrangThaiLuoi, khung: u64) {
    let p = ui.painter().clone();
    if chon {
        p.rect_filled(r, 6.0, Color32::from_rgb(0xcf, 0xe3, 0xfb));
    } else if ph.hovered() {
        p.rect_filled(r, 6.0, Color32::from_white_alpha(140));
    }
    if tieu_diem {
        p.rect_stroke(r, 6.0, Stroke::new(2.0, Color32::from_rgb(0x2f, 0x7b, 0xd9)), StrokeKind::Inside);
    }
    let hop = Rect::from_min_size(egui::pos2(r.center().x - co / 2.0, r.top() + 6.0), egui::vec2(co, co * 1.3));
    let (rong_trang, cao_trang) = (co * 0.9, co * 1.27);
    let mut trang = Rect::from_center_size(hop.center(), egui::vec2(rong_trang, cao_trang));
    let bi_b = t.nhan == Some(Nhan::Trang);
    let mo = |c: Color32| if bi_b { c.gamma_multiply(0.35) } else { c };
    match anh.filter(|a| a.rong > 0 && a.cao > 0) {
        Some(a) => {
            // Vừa khung trang, giữ tỉ lệ ảnh (trang ngang nằm gọn trong khung)
            let ty_le = (rong_trang / a.rong as f32).min(cao_trang / a.cao as f32);
            trang = Rect::from_center_size(hop.center(), egui::vec2(a.rong as f32 * ty_le, a.cao as f32 * ty_le));
            p.rect_filled(trang.translate(egui::vec2(0.0, 1.0)).expand(0.5), 1.0, Color32::from_black_alpha(60));
            let tex = tt.tex.lay(ui.ctx(), so, a, khung);
            p.image(tex.id(), trang, Rect::from_min_max(Pos2::ZERO, egui::pos2(1.0, 1.0)), mo(Color32::WHITE));
        }
        None => {
            p.rect_filled(trang, 1.0, mo(Color32::from_rgb(0xfb, 0xfa, 0xf6)));
        }
    }
    // Nhãn máy: Trắng (chắc) xám, Trắng? (nghi) vàng; người dùng đã gán C thì nhãn xanh
    let (chu, nen) = match (t.nhan, t.loai_may) {
        (Some(Nhan::NoiDung), _) => (Some("C"), Color32::from_rgb(0x15, 0x80, 0x3d)),
        (Some(Nhan::Trang), _) => (None, Color32::TRANSPARENT),
        (None, LoaiMay::Trang) => (Some("Trắng"), Color32::from_rgb(0x6b, 0x72, 0x80)),
        (None, LoaiMay::Nghi) => (Some("Trắng?"), Color32::from_rgb(0xd4, 0xa0, 0x00)),
        (None, LoaiMay::NoiDung) => (None, Color32::TRANSPARENT),
    };
    if let Some(chu) = chu {
        let g = p.layout_no_wrap(chu.into(), font(11.0, false), Color32::WHITE);
        let nhan = Rect::from_min_size(egui::pos2(trang.right() - g.size().x - 8.0 + 2.0, trang.top()), egui::vec2(g.size().x + 8.0, crate::giao_dien::chu_de::khung(15.0)));
        p.rect_filled(nhan, 2.0, nen);
        p.galley(egui::pos2(nhan.left() + 4.0, nhan.center().y - g.size().y / 2.0), g, Color32::PLACEHOLDER);
    }
    if bi_b {
        let g = p.layout_no_wrap("B".into(), font(16.0, false), Color32::from_rgb(0x4b, 0x55, 0x63));
        let tem = Rect::from_center_size(trang.center(), egui::vec2(g.size().x + 20.0, g.size().y + 4.0));
        p.rect(tem, 5.0, Color32::from_white_alpha(205), Stroke::new(2.0, Color32::from_rgb(0x6b, 0x72, 0x80)), StrokeKind::Inside);
        p.galley(egui::pos2(tem.center().x - g.size().x / 2.0, tem.center().y - g.size().y / 2.0), g, Color32::PLACEHOLDER);
    }
    chu_duoi(&p, r, ten, Color32::from_rgb(0x37, 0x41, 0x51));
}

fn chu_duoi(p: &egui::Painter, r: Rect, chu: &str, mau: Color32) {
    p.text(egui::pos2(r.center().x, r.bottom() - 5.5 - crate::giao_dien::chu_de::khung(15.0) / 2.0), egui::Align2::CENTER_CENTER, chu, font(11.0, false), mau);
}

fn khung_trang(r: Rect, co: f32) -> Rect {
    Rect::from_center_size(egui::pos2(r.center().x, r.top() + 6.0 + co * 1.3 / 2.0), egui::vec2(co * 0.9, co * 1.27))
}

fn ve_o_cho(ui: &mut egui::Ui, r: Rect, so: u32, co: f32) {
    let p = ui.painter().clone();
    let trang = khung_trang(r, co);
    p.rect_filled(trang, 1.0, Color32::from_rgb(0xee, 0xf0, 0xf3));
    crate::giao_dien::lich_su_mo::khung_net_dut(&p, trang, Stroke::new(1.5, Color32::from_rgb(0xb6, 0xbc, 0xc4)));
    let ten = format!("{so} · đang xử lý…");
    chu_duoi(&p, r, &ten, Color32::from_rgb(0x6b, 0x72, 0x80));
    let ph = ui.interact(r, ui.scope_id().with(("sc_cho", so)), Sense::hover());
    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ListItem, true, &ten));
}

fn ve_o_thieu(ui: &mut egui::Ui, r: Rect, to: u32, co: f32) {
    let p = ui.painter().clone();
    let trang = khung_trang(r, co);
    let do_dam = Color32::from_rgb(0xb9, 0x1c, 0x1c);
    p.rect_filled(trang, 1.0, Color32::from_rgb(0xff, 0xf5, 0xf5));
    crate::giao_dien::lich_su_mo::khung_net_dut(&p, trang, Stroke::new(1.5, Color32::from_rgb(0xf8, 0x71, 0x71)));
    p.text(trang.center() - egui::vec2(0.0, crate::giao_dien::chu_de::co(7.0)), egui::Align2::CENTER_CENTER, format!("Tờ {to}"), font(11.0, false), do_dam);
    p.text(trang.center() + egui::vec2(0.0, crate::giao_dien::chu_de::co(7.0)), egui::Align2::CENTER_CENTER, "chưa nhận", font(11.0, false), do_dam);
    let ten = format!("tờ {to} · nạp lại");
    chu_duoi(&p, r, &ten, do_dam);
    let ph = ui.interact(r, ui.scope_id().with(("sc_thieu", to)), Sense::hover());
    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ListItem, true, format!("Tờ {to} chưa nhận")));
}

/// Khung nền của vùng lưới, tô màu `nen`.
pub(crate) fn khung_nen(nen: Color32) -> egui::Frame {
    egui::Frame::new().fill(nen)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chuc_nang::scan_canon::core::lo::LoaiMay;

    fn trang(so: u32, mat: MatTrang, lan: u32, loai: LoaiMay) -> TrangLo {
        TrangLo::moi(format!("p{so:06}.jpg"), mat, loai, lan)
    }

    fn ds(n: u32, lan: impl Fn(u32) -> u32) -> Vec<TrangLo> {
        (1..=n).map(|s| trang(s, if s % 2 == 1 { MatTrang::Truoc } else { MatTrang::Sau }, lan(s), LoaiMay::NoiDung)).collect()
    }

    #[test]
    fn chia_hang_ngan_mot_hang_rieng_o_xep_theo_cot() {
        let muc = vec![
            Muc::Ngan { lan: 1, gio: String::new(), tu: 1, den: 4, so_to: 2, pdf: String::new() },
            Muc::Trang(0),
            Muc::Trang(1),
            Muc::Trang(2),
            Muc::Trang(3),
            Muc::Ngan { lan: 2, gio: String::new(), tu: 5, den: 5, so_to: 1, pdf: String::new() },
            Muc::Trang(4),
        ];
        let (hang, tong) = chia_hang(&muc, 3, 100.0);
        let phan_tich: Vec<(bool, Range<usize>)> = hang.iter().map(|h| (h.ngan, h.muc.clone())).collect();
        assert_eq!(phan_tich, [(true, 0..1), (false, 1..4), (false, 4..5), (true, 5..6), (false, 6..7)]);
        assert_eq!(hang[1].y, CAO_NGAN);
        assert_eq!(hang[2].y, CAO_NGAN + 100.0 + KHE_Y);
        assert_eq!(tong, hang[4].y + 100.0 + KHE_Y);
        assert_eq!(chia_hang(&[], 3, 100.0).1, 0.0);
    }

    #[test]
    fn so_cot_tang_theo_be_ngang_va_it_nhat_mot() {
        assert_eq!(so_cot(10.0, 112.0), 1);
        let (n_hep, n_rong) = (so_cot(600.0, 112.0), so_cot(1500.0, 112.0));
        assert!(n_hep >= 1 && n_rong > n_hep);
        assert!(so_cot(1500.0, 80.0) > so_cot(1500.0, 200.0), "ảnh nhỏ thì nhiều cột hơn");
    }

    #[test]
    fn dung_muc_ngan_theo_lan_nap_va_o_cho_o_thieu() {
        let t = ds(6, |s| if s <= 4 { 1 } else { 2 });
        let to = crate::chuc_nang::scan_canon::gui::chi_so_to(&t);
        let m = dung_muc(&t, &to, false, 2, Some(4), false, &HashMap::from([(1, "14:00".to_string())]));
        let ngan: Vec<_> = m.iter().filter_map(|x| if let Muc::Ngan { lan, tu, den, so_to, gio, pdf } = x { Some((*lan, *tu, *den, *so_to, gio.clone(), pdf.clone())) } else { None }).collect();
        assert_eq!(ngan, [(1, 1, 4, 2, "14:00".to_string(), "PDF thứ 1".to_string()), (2, 5, 6, 1, String::new(), "PDF thứ 2".to_string())]);
        assert_eq!(m.iter().filter(|x| matches!(x, Muc::Trang(_))).count(), 6);
        assert_eq!(m[m.len() - 3..], [Muc::ChoXuLy(7), Muc::ChoXuLy(8), Muc::ThieuTo(4)]);
        let gop = dung_muc(&t, &to, false, 0, None, true, &HashMap::new());
        assert!(matches!(&gop[0], Muc::Ngan { pdf, .. } if pdf.contains("gộp")));
    }

    #[test]
    fn dung_muc_tab_nghi_trang_chi_giu_trang_trang_va_nghi() {
        let mut t = ds(5, |_| 1);
        t[1].loai_may = LoaiMay::Trang;
        t[3].loai_may = LoaiMay::Nghi;
        let m = dung_muc(&t, &crate::chuc_nang::scan_canon::gui::chi_so_to(&t), true, 3, None, false, &HashMap::new());
        assert_eq!(m, [Muc::Trang(1), Muc::Trang(3)], "không dòng ngăn, không ô chờ");
    }
}
