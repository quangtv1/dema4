//! Duyệt trang nghi trắng: gán nhãn B (Trắng, bỏ) / C (Nội dung, giữ) cho trang đang chọn, xác nhận hàng loạt các trang
//! máy chắc là trắng, hoàn tác (50 bước) và thanh thao tác của tab Nghi trắng. Nhãn nằm trong `lo.json`.

use eframe::egui::{self, Color32, Stroke};

use super::nut::{self, KieuNut, Nut};
use super::{font, ManScanCanon, Tab, VIEN};
use crate::chuc_nang::scan_canon::core::lo::{LoaiMay, MucHoanTac, Nhan};
use crate::chuc_nang::scan_canon::core::may_quet::so_tu_ten_tep;
use crate::giao_dien::chu_de::{khung, MD_CHU, MD_CHU_PHU};

/// Số bước hoàn tác tối đa.
pub(crate) const HOAN_TAC_TOI_DA: usize = 50;
const CAO_THANH_DUYET: f32 = 38.0; // viết theo cỡ Vừa, dùng qua `khung`

/// Việc người dùng yêu cầu ở bước duyệt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ViecDuyet {
    /// Gán B / C cho các trang đang chọn.
    Gan(Nhan),
    /// Enter: xong nhóm đang chọn, chuyển tới trang chưa duyệt kế tiếp.
    Xong,
    /// Gán B cho mọi trang máy chắc là trắng chưa có nhãn.
    XacNhanChac,
    /// Gán C cho mọi trang nghi chưa có nhãn.
    GiuHet,
    /// Gán B cho mọi trang chưa có nhãn mà máy cho là trắng hoặc nghi trắng (hộp hỏi khi lưu).
    BoHet,
    HoanTac,
}

impl ManScanCanon {
    /// Không có hộp hay thao tác nào đang chiếm bàn phím.
    pub(super) fn ban_phim_tu_do(&self) -> bool {
        self.phong_to.is_none() && self.hoi_bo.is_none() && self.hop_license.is_none() && self.hop_luu.is_none() && !self.hoi_nghi && self.xuat.is_none() && self.hop_loi.is_none()
    }

    /// B / C / Delete gán nhãn, Enter xong, Ctrl+Z hoàn tác.
    pub(super) fn phim_duyet(&self, ctx: &egui::Context) -> Vec<ViecDuyet> {
        if !self.ban_phim_tu_do() || ctx.text_edit_focused() {
            return Vec::new();
        }
        use egui::Key;
        ctx.input(|i| {
            let m = i.modifiers;
            let mut v = Vec::new();
            if !m.command && !m.alt {
                if i.key_pressed(Key::B) || i.key_pressed(Key::Delete) {
                    v.push(ViecDuyet::Gan(Nhan::Trang));
                }
                if i.key_pressed(Key::C) {
                    v.push(ViecDuyet::Gan(Nhan::NoiDung));
                }
                if i.key_pressed(Key::Enter) {
                    v.push(ViecDuyet::Xong);
                }
            }
            if m.command && !m.shift && i.key_pressed(Key::Z) {
                v.push(ViecDuyet::HoanTac);
            }
            v
        })
    }

    pub(crate) fn dem_chon(&self) -> usize {
        self.lo.as_ref().map_or(0, |lo| lo.trang.iter().filter(|t| so_tu_ten_tep(&t.tep).is_some_and(|s| self.chon_trang.co(s))).count())
    }

    fn day_hoan_tac(&mut self, m: MucHoanTac) {
        if m.is_empty() {
            return;
        }
        self.hoan_tac.push(m);
        if self.hoan_tac.len() > HOAN_TAC_TOI_DA {
            self.hoan_tac.remove(0);
        }
    }

    /// Thực hiện một việc duyệt. Trả về số trang đã đổi nhãn (hoàn tác thì số trang được khôi phục).
    pub(crate) fn lam_duyet(&mut self, v: ViecDuyet) -> usize {
        let Some(lo) = &mut self.lo else { return 0 };
        match v {
            ViecDuyet::Gan(nhan) => {
                let chon = &self.chon_trang;
                let m = lo.gan_nhan(Some(nhan), |t| so_tu_ten_tep(&t.tep).is_some_and(|s| chon.co(s)));
                let n = m.len();
                self.day_hoan_tac(m);
                n
            }
            ViecDuyet::XacNhanChac => {
                let m = lo.gan_nhan(Some(Nhan::Trang), |t| t.chua_xac_nhan() && t.loai_may == LoaiMay::Trang);
                let n = m.len();
                self.day_hoan_tac(m);
                n
            }
            ViecDuyet::GiuHet => {
                let m = lo.gan_nhan(Some(Nhan::NoiDung), |t| t.chua_xac_nhan());
                let n = m.len();
                self.day_hoan_tac(m);
                n
            }
            ViecDuyet::BoHet => {
                let m = lo.gan_nhan(Some(Nhan::Trang), |t| t.chua_xac_nhan());
                let n = m.len();
                self.day_hoan_tac(m);
                n
            }
            ViecDuyet::HoanTac => match self.hoan_tac.pop() {
                Some(m) => {
                    lo.khoi_phuc_nhan(&m);
                    m.len()
                }
                None => 0,
            },
            ViecDuyet::Xong => {
                self.chon_trang_ke_tiep();
                0
            }
        }
    }

    /// Chọn trang chưa duyệt kế tiếp sau trang chọn cuối (vòng về đầu danh sách); hết trang chưa duyệt thì bỏ chọn.
    fn chon_trang_ke_tiep(&mut self) {
        let Some(lo) = &self.lo else { return };
        let hien: Vec<(u32, bool)> = lo.trang.iter().filter(|t| self.tab == Tab::TatCa || t.loai_may != LoaiMay::NoiDung).filter_map(|t| Some((so_tu_ten_tep(&t.tep)?, t.chua_xac_nhan()))).collect();
        let cuoi = hien.iter().rposition(|(s, _)| self.chon_trang.co(*s)).map_or(0, |i| i + 1);
        let ke = hien[cuoi.min(hien.len())..].iter().chain(hien[..cuoi.min(hien.len())].iter()).find(|(_, chua)| *chua).map(|(s, _)| *s);
        match ke {
            Some(s) => self.chon_trang.chon_rieng(s),
            None => self.chon_trang.bo_het(),
        }
    }

    /// Thanh thao tác của tab Nghi trắng: nhãn cho trang đang chọn, xác nhận hàng loạt, số trang còn lại.
    pub(super) fn ve_thanh_duyet(&mut self, ui: &mut egui::Ui) -> Vec<ViecDuyet> {
        let (chua, chac) = self.lo.as_ref().map_or((0, 0), |l| (l.chua_xac_nhan(), l.chac_trang_chua_xac_nhan()));
        let chon = self.dem_chon();
        let mut viec = Vec::new();
        let rh = crate::giao_dien::bang_kieu::bang(ui.ctx()).la_red_hat;
        // Red Hat: ô báo vàng phẳng, chữ nâu, nút viên thuốc; Cổ điển giữ băng vàng viền
        let (nen, vien, mau_chu, mau_phu) = if rh { (Color32::from_rgb(0xff, 0xf4, 0xcc), Color32::TRANSPARENT, Color32::from_rgb(0x73, 0x48, 0x0b), Color32::from_rgb(0x73, 0x48, 0x0b)) } else { (Color32::from_rgb(0xff, 0xfb, 0xeb), Color32::from_rgb(0xfd, 0xe6, 0x8a), MD_CHU, MD_CHU_PHU) };
        egui::Panel::top("sc_duyet").exact_size(khung(CAO_THANH_DUYET)).show_separator_line(false).frame(egui::Frame::new().fill(nen)).show(ui, |ui| {
            let r = ui.max_rect();
            ui.painter().hline(r.x_range(), r.bottom() - 0.5, Stroke::new(1.0, vien));
            let mut x = r.left() + 16.0;
            let chu = if chon > 0 { format!("{chon} trang đang chọn gán nhãn:") } else { format!("{chua} trang nghi trắng chưa duyệt") };
            let f = if rh { crate::giao_dien::rh::chu(13.0) } else { font(12.5, chon > 0) };
            let g = ui.painter().layout_no_wrap(chu.clone(), f.clone(), mau_chu);
            // Dòng chữ là Label để kiểm thử và công cụ đọc màn hình thấy được
            let rc = egui::Rect::from_min_size(egui::pos2(x, r.center().y - g.size().y / 2.0), g.size() + egui::vec2(4.0, 0.0));
            ui.scope_builder(egui::UiBuilder::new().max_rect(rc), |ui| {
                ui.add(egui::Label::new(egui::RichText::new(&chu).font(f).color(mau_chu)).extend());
            });
            x += g.size().x + 10.0;
            let mut nut_ve = |ui: &mut egui::Ui, x: &mut f32, n: Nut, id: &str, v: ViecDuyet| {
                let n = n.thuoc_neu(rh);
                let y = r.center().y - n.cao / 2.0;
                if nut::ve(ui, egui::pos2(*x, y), &n, id).clicked() {
                    viec.push(v);
                }
                *x += nut::rong(ui, &n) + 6.0;
            };
            if chon > 0 {
                nut_ve(ui, &mut x, Nut::moi("Trắng (B)").kieu(KieuNut::Chinh), "sc_duyet_b", ViecDuyet::Gan(Nhan::Trang));
                nut_ve(ui, &mut x, Nut::moi("Nội dung (C)"), "sc_duyet_c", ViecDuyet::Gan(Nhan::NoiDung));
                nut_ve(ui, &mut x, Nut::moi("Xong (Enter)"), "sc_duyet_xong", ViecDuyet::Xong);
                ui.painter().vline(x + 2.0, egui::Rangef::new(r.center().y - 9.0, r.center().y + 9.0), Stroke::new(1.0, if rh { mau_chu.gamma_multiply(0.4) } else { VIEN }));
                x += 12.0;
            }
            nut_ve(ui, &mut x, Nut::moi(&format!("Xác nhận {chac} trang máy chắc là Trắng")).bat(chac > 0), "sc_duyet_chac", ViecDuyet::XacNhanChac);
            nut_ve(ui, &mut x, Nut::moi(&format!("Giữ hết {chua} trang còn lại")).bat(chua > 0), "sc_duyet_giu", ViecDuyet::GiuHet);
            let _ = x;
            let phai = format!("còn {chua} trang · Ctrl+Z hoàn tác · Space xem lớn");
            ui.painter().text(egui::pos2(r.right() - 16.0, r.center().y), egui::Align2::RIGHT_CENTER, phai, if rh { crate::giao_dien::rh::chu(12.0) } else { font(11.5, false) }, mau_phu);
        });
        viec
    }
}
