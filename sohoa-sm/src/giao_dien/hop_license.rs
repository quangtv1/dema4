//! Popup "Liên hệ Sao Mai" khi bị chặn chạy (hết lượt, mất mạng quá số lần offline, máy chưa kích hoạt mà không có mạng)
//! — theo prototype `#het-luot`: logo, ổ khoá đỏ + lý do,
//! mã máy / điện thoại / email (mỗi dòng có Copy), website; nút Đóng, Kiểm tra lại (hỏi trạm, chờ tối đa 15 s).

use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::{Duration, Instant};

use eframe::egui::{self, Align, Color32, Layout, Margin, RichText, Sense, Stroke};

use crate::giao_dien::chu_de::{co, khung, ChuDam, CHU, CHU_PHU, DO, XANH_COBALT, XANH_LA};
use crate::giao_dien::khung_hop as kh;
use crate::chung::license::{ChucNang, KiemTra, QuyetDinh};

pub const DIEN_THOAI: &str = "0979824615";
pub const EMAIL: &str = "hotro@saomaiso.com";
const RONG: f32 = 380.0;
/// Lề trái + cột nhãn (prototype: 18 + 70 + 8) — dòng lý do canh theo cột giá trị.
const LE: f32 = 18.0;
const COT_NHAN: f32 = 70.0;
const KHOANG: f32 = 8.0;
const CHO_TOI_DA: Duration = Duration::from_secs(15);

pub enum KetQuaHop {
    Mo,
    Dong,
    /// Kiểm tra lại xong và đã có lượt: nơi gọi chạy luôn.
    DuocChay,
}

/// Lý do khi máy chưa được trạm kích hoạt mà không có mạng (popup + dòng lệnh dùng chung).
pub const LY_DO_CAN_MANG: &str = "Lần đầu dùng trên máy này cần kết nối mạng để kích hoạt — kết nối rồi bấm Kiểm tra lại.";
/// Cùng lý do cho dòng lệnh (không có nút Kiểm tra lại).
pub const LY_DO_CAN_MANG_DONG_LENH: &str = "Lần đầu dùng trên máy này cần kết nối mạng để kích hoạt — kết nối rồi chạy lại lệnh.";

pub struct HopLicense {
    pub qd: QuyetDinh,
    dang_kiem: Option<(Receiver<()>, Instant)>,
    da_chep: Option<(&'static str, Instant)>,
}

impl HopLicense {
    pub fn moi(qd: QuyetDinh) -> Self {
        HopLicense { qd, dang_kiem: None, da_chep: None }
    }

    fn chuc_nang(&self) -> ChucNang {
        match self.qd {
            QuyetDinh::HetLuot(cn) | QuyetDinh::HetLuotOffline(cn) | QuyetDinh::CanMangLanDau(cn) => cn,
            QuyetDinh::Cho => ChucNang::Dem,
        }
    }

    pub fn ve(&mut self, ctx: &egui::Context, kt: &KiemTra) -> KetQuaHop {
        if let Some((nhan, tu)) = &self.dang_kiem {
            let xong = !matches!(nhan.try_recv(), Err(TryRecvError::Empty)) || tu.elapsed() > CHO_TOI_DA;
            if !xong {
                ctx.request_repaint_after(Duration::from_millis(100));
            } else {
                self.dang_kiem = None;
                match kt.quyet_dinh(self.chuc_nang()) {
                    QuyetDinh::Cho => return KetQuaHop::DuocChay,
                    qd => self.qd = qd,
                }
            }
        }
        if self.da_chep.is_some_and(|(_, t)| t.elapsed() > Duration::from_secs(1)) {
            self.da_chep = None;
        }
        let ma = kt.ma_may().to_string();
        let mut kq = KetQuaHop::Mo;
        let phan_hoi = kh::hop(ctx, "hop_license", khung(RONG), "Liên hệ Sao Mai", |ui| {
            egui::Frame::new().inner_margin(Margin { left: 16, right: 16, top: 14, bottom: 0 }).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.vertical_centered(|ui| {
                    let (o, ph) = ui.allocate_exact_size(crate::giao_dien::logo_sao_mai::kich(64.0), Sense::click());
                    crate::giao_dien::logo_sao_mai::ve_tinh(ui.painter(), o);
                    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, "saomaiso.com"));
                    if ph.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("saomaiso.com").clicked() {
                        ctx.open_url(egui::OpenUrl::new_tab(crate::giao_dien::logo_sao_mai::WEBSITE));
                    }
                });
            });
            egui::Frame::new().inner_margin(Margin { left: LE as i8, right: LE as i8, top: 16, bottom: 6 }).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    let (o, _) = ui.allocate_exact_size(egui::vec2(khung(COT_NHAN) + KHOANG, 40.0), Sense::hover());
                    o_khoa(ui, egui::Rect::from_min_size(o.left_center() - egui::vec2(0.0, 15.0), egui::vec2(30.0, 30.0)), DO);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 4.0;
                        if matches!(self.qd, QuyetDinh::CanMangLanDau(_)) {
                            ui.add(egui::Label::new(RichText::new(LY_DO_CAN_MANG).size(co(13.0)).color(CHU)).wrap());
                        } else {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 0.0;
                                ui.label(RichText::new("Lý do: Số lần dùng còn lại (").size(co(13.0)).color(CHU));
                                ui.label(RichText::new("0").size(co(13.0)).color(DO).dam());
                                ui.label(RichText::new(")").size(co(13.0)).color(CHU));
                            });
                            ui.label(RichText::new("Liên hệ với Sao Mai để được hỗ trợ.").size(co(13.0)).color(CHU));
                        }
                    });
                });
            });
            if matches!(self.qd, QuyetDinh::HetLuotOffline(_)) {
                egui::Frame::new().inner_margin(Margin { left: (LE + khung(COT_NHAN) + KHOANG) as i8, right: LE as i8, top: 0, bottom: 6 }).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.add(egui::Label::new(RichText::new("Chưa kết nối được máy chủ — kết nối mạng rồi bấm Kiểm tra lại.").size(co(11.5)).color(CHU_PHU)).wrap());
                });
            }
            egui::Frame::new().inner_margin(Margin { left: LE as i8, right: LE as i8, top: 8, bottom: 14 }).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 7.0;
                let mailto = format!("mailto:{EMAIL}?subject={}", ma_url(&format!("Cấp lượt chạy sohoa-sm - {ma}")));
                let dong: [(&'static str, &str, Option<&str>, bool); 4] = [
                    ("Mã máy", &ma, None, true),
                    ("Điện thoại", DIEN_THOAI, None, true),
                    ("Email", EMAIL, Some(&mailto), true),
                    ("Website", "saomaiso.com", Some(crate::giao_dien::logo_sao_mai::WEBSITE), false),
                ];
                for (nhan, gia_tri, lien_ket, co_chep) in dong {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = KHOANG;
                        ui.allocate_ui_with_layout(egui::vec2(khung(COT_NHAN), khung(20.0)), Layout::left_to_right(Align::Center), |ui| {
                            ui.set_min_width(khung(COT_NHAN));
                            ui.label(RichText::new(nhan).size(co(12.0)).color(CHU_PHU));
                        });
                        match lien_ket {
                            Some(url) => {
                                ui.hyperlink_to(RichText::new(gia_tri).size(co(12.0)).color(XANH_COBALT), url);
                            }
                            None => {
                                ui.label(RichText::new(gia_tri).size(co(12.0)).color(CHU).dam());
                            }
                        }
                        if co_chep {
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let chu = if self.da_chep.is_some_and(|(n, _)| n == nhan) { "Đã chép" } else { "Copy" };
                                if ui.add(egui::Button::new(RichText::new(chu).size(co(11.0))).min_size(egui::vec2(0.0, khung(20.0)))).clicked() {
                                    ctx.copy_text(gia_tri.to_string());
                                    self.da_chep = Some((nhan, Instant::now()));
                                }
                            });
                        }
                    });
                }
            });
            kh::chan(ui, |ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let dang = self.dang_kiem.is_some();
                    let nut = kh::nut_chan_mau(if dang { "Đang kiểm tra…" } else { "Kiểm tra lại" }, XANH_LA);
                    if ui.add_enabled(!dang, nut).clicked() {
                        self.dang_kiem = Some((kt.kiem_tra_lai(), Instant::now()));
                    }
                    if ui.add(kh::nut_chan("Đóng")).clicked() {
                        kq = KetQuaHop::Dong;
                    }
                });
            });
        });
        if phan_hoi.should_close() {
            kq = KetQuaHop::Dong;
        }
        kq
    }
}

/// Ổ khoá nét mảnh (như icon prototype): thân bo góc, quai, khe khoá.
fn o_khoa(ui: &egui::Ui, r: egui::Rect, mau: Color32) {
    let p = ui.painter();
    let s = r.width() / 24.0;
    let net = Stroke::new(1.75 * s, mau);
    let diem = |x: f32, y: f32| r.min + egui::vec2(x * s, y * s);
    p.rect_stroke(egui::Rect::from_min_max(diem(4.5, 10.5), diem(19.5, 20.5)), 1.5 * s, net, egui::StrokeKind::Middle);
    let quai: Vec<egui::Pos2> = (0..=16).map(|i| {
        let g = std::f32::consts::PI * i as f32 / 16.0;
        diem(12.0 - 4.0 * g.cos(), 7.5 - 4.0 * g.sin())
    }).collect();
    p.line_segment([diem(8.0, 10.5), diem(8.0, 7.5)], net);
    p.line_segment([diem(16.0, 10.5), diem(16.0, 7.5)], net);
    p.add(egui::Shape::line(quai, net));
    p.line_segment([diem(12.0, 14.5), diem(12.0, 17.0)], net);
}

/// Mã hoá phần trăm cho tiêu đề mailto (UTF-8, giữ chữ / số / `-._~`).
fn ma_url(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn may_chua_kich_hoat_popup_bao_can_mang_khong_bao_het_luot() {
        use egui_kittest::kittest::Queryable;
        let kt = KiemTra::gia(std::sync::Arc::new(crate::chung::tram::KhoGia::moi(10)));
        let mut hop = HopLicense::moi(QuyetDinh::CanMangLanDau(ChucNang::Dem));
        let mut da_cai = false;
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(700.0, 600.0)).build_ui(move |ui| {
            if !da_cai {
                crate::giao_dien::chu_de::cai_giao_dien(ui.ctx()); // phông tiếng Việt như app thật
                da_cai = true;
            }
            hop.ve(ui.ctx(), &kt);
        });
        h.run_steps(2);
        h.get_by_label(LY_DO_CAN_MANG);
        assert!(h.query_by_label("Lý do: Số lần dùng còn lại (").is_none(), "không báo nhầm là hết lượt");
        h.get_by_label("Kiểm tra lại");
    }

    #[test]
    fn mailto_ma_hoa_tieng_viet() {
        assert_eq!(ma_url("Cấp lượt - SM-1A"), "C%E1%BA%A5p%20l%C6%B0%E1%BB%A3t%20-%20SM-1A");
    }
}
