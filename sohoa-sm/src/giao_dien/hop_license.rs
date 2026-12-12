//! Popup "Liên hệ Sao Mai" khi bị chặn chạy (hết lượt, mất mạng quá số lần offline, máy chưa kích hoạt mà không có mạng).
//! Mọi trường hợp hiện cùng 1 thông báo chung (không nói rõ hết lượt): "Cần cập nhật trước khi tiếp tục" + hướng dẫn
//! kết nối mạng rồi bấm Kiểm tra lại; kèm mã máy / điện thoại / email (có nút chép), website.
//! Hai kiểu theo giao diện: Cổ điển (dải tiêu đề xám, nút vuông) và Hiện đại (khung `rh::hop`, nút viên thuốc).
//! Bị chặn vì hết lượt thì báo trạm 1 lần mỗi lần popup mở (trạm nhắn Telegram, có giới hạn số tin mỗi giờ).

use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::{Duration, Instant};

use eframe::egui::{self, Align, Color32, Layout, Margin, RichText, Sense, Stroke};

use crate::giao_dien::chu_de::{co, khung, CHU, CHU_PHU, DO, XANH_COBALT, XANH_LA};
use crate::giao_dien::khung_hop as kh;
use crate::giao_dien::rh::{self, KieuNut};
use crate::chung::license::{ChucNang, KiemTra, QuyetDinh};

pub const DIEN_THOAI: &str = "0979824615";
pub const EMAIL: &str = "hotro@saomaiso.com";
/// Thông báo chung khi bị chặn chạy.
pub const TIEU_DE_CHAN: &str = "Cần cập nhật trước khi tiếp tục";
pub const HUONG_DAN: &str = "Cần kết nối mạng để cập nhật rồi bấm Kiểm tra lại.";
const RONG: f32 = 380.0;
const RONG_HIEN_DAI: f32 = 440.0;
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

/// Lý do cho dòng lệnh khi máy chưa được trạm kích hoạt mà không có mạng.
pub const LY_DO_CAN_MANG_DONG_LENH: &str = "Lần đầu dùng trên máy này cần kết nối mạng để kích hoạt — kết nối rồi chạy lại lệnh.";

pub struct HopLicense {
    pub qd: QuyetDinh,
    dang_kiem: Option<(Receiver<()>, Instant)>,
    da_chep: Option<(&'static str, Instant)>,
    da_bao_tram: bool,
}

/// 1 dòng liên hệ: nhãn, giá trị, liên kết (nếu có), có nút chép.
type DongLienHe<'a> = (&'static str, &'a str, Option<&'a str>, bool);

impl HopLicense {
    pub fn moi(qd: QuyetDinh) -> Self {
        HopLicense { qd, dang_kiem: None, da_chep: None, da_bao_tram: false }
    }

    fn chuc_nang(&self) -> ChucNang {
        match self.qd {
            QuyetDinh::HetLuot(cn) | QuyetDinh::HetLuotOffline(cn) | QuyetDinh::CanMangLanDau(cn) => cn,
            QuyetDinh::Cho => ChucNang::Dem,
        }
    }

    /// Bị chặn vì hết lượt: báo trạm (trạm nhắn Telegram). Mất mạng thì luồng gửi bỏ qua — không chặn giao diện.
    fn bao_tram(&mut self, kt: &KiemTra) {
        if std::mem::replace(&mut self.da_bao_tram, true) {
            return;
        }
        if let QuyetDinh::HetLuot(cn) | QuyetDinh::HetLuotOffline(cn) = self.qd {
            let offline = matches!(self.qd, QuyetDinh::HetLuotOffline(_));
            kt.thong_ke("thong_ke_het_luot", move |_| serde_json::json!({ "so_lieu": { "cn": cn.ma(), "offline": offline } }));
        }
    }

    fn chu_chep(&self, nhan: &'static str, mac_dinh: &'static str) -> &'static str {
        if self.da_chep.is_some_and(|(n, _)| n == nhan) { "Đã chép" } else { mac_dinh }
    }

    pub fn ve(&mut self, ctx: &egui::Context, kt: &KiemTra) -> KetQuaHop {
        self.bao_tram(kt);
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
        let mailto = format!("mailto:{EMAIL}?subject={}", ma_url(&format!("Hỗ trợ sohoa-sm - {ma}")));
        let dong: [DongLienHe; 4] = [
            ("Mã máy", &ma, None, true),
            ("Điện thoại", DIEN_THOAI, None, true),
            ("Email", EMAIL, Some(&mailto), true),
            ("Website", "saomaiso.com", Some(crate::giao_dien::logo_sao_mai::WEBSITE), false),
        ];
        let (kq, dong_hop) = if crate::giao_dien::chu_de::la_co_dien(ctx) { self.ve_co_dien(ctx, kt, &dong) } else { self.ve_hien_dai(ctx, kt, &dong) };
        if dong_hop { KetQuaHop::Dong } else { kq }
    }

    /// Bấm Kiểm tra lại: hỏi trạm ở nền, chờ tối đa `CHO_TOI_DA`.
    fn kiem_tra_lai(&mut self, kt: &KiemTra) {
        self.dang_kiem = Some((kt.kiem_tra_lai(), Instant::now()));
    }

    fn chep(&mut self, ctx: &egui::Context, nhan: &'static str, gia_tri: &str) {
        ctx.copy_text(gia_tri.to_string());
        self.da_chep = Some((nhan, Instant::now()));
    }

    /// Kiểu Cổ điển: dải tiêu đề xám, logo giữa, ổ khoá + thông báo, bảng liên hệ, chân xám nút vuông.
    fn ve_co_dien(&mut self, ctx: &egui::Context, kt: &KiemTra, dong: &[DongLienHe]) -> (KetQuaHop, bool) {
        let mut kq = KetQuaHop::Mo;
        let phan_hoi = kh::hop(ctx, "hop_license", khung(RONG), "Liên hệ Sao Mai", |ui| {
            egui::Frame::new().inner_margin(Margin { left: 16, right: 16, top: 14, bottom: 0 }).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.vertical_centered(|ui| logo(ui, 64.0));
            });
            egui::Frame::new().inner_margin(Margin { left: LE as i8, right: LE as i8, top: 16, bottom: 6 }).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    let (o, _) = ui.allocate_exact_size(egui::vec2(khung(COT_NHAN) + KHOANG, 40.0), Sense::hover());
                    o_khoa(ui, egui::Rect::from_min_size(o.left_center() - egui::vec2(0.0, 15.0), egui::vec2(30.0, 30.0)), DO);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 4.0;
                        ui.label(RichText::new(format!("{TIEU_DE_CHAN}.")).size(co(13.0)).color(CHU));
                        ui.add(egui::Label::new(RichText::new(HUONG_DAN).size(co(13.0)).color(CHU)).wrap());
                    });
                });
            });
            egui::Frame::new().inner_margin(Margin { left: LE as i8, right: LE as i8, top: 8, bottom: 14 }).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 7.0;
                for &(nhan, gia_tri, lien_ket, co_chep) in dong {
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
                                ui.label(RichText::new(gia_tri).size(co(12.0)).color(CHU));
                            }
                        }
                        if co_chep {
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let chu = self.chu_chep(nhan, "Copy");
                                if ui.add(egui::Button::new(RichText::new(chu).size(co(11.0))).min_size(egui::vec2(0.0, khung(20.0)))).clicked() {
                                    self.chep(ctx, nhan, gia_tri);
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
                        self.kiem_tra_lai(kt);
                    }
                    if ui.add(kh::nut_chan("Đóng")).clicked() {
                        kq = KetQuaHop::Dong;
                    }
                });
            });
        });
        (kq, phan_hoi.should_close())
    }

    /// Kiểu Hiện đại: khung `rh::hop` (bo 20, tiêu đề đậm + ✕), khung báo đỏ, thẻ liên hệ bo 12 có logo, nút viên thuốc.
    fn ve_hien_dai(&mut self, ctx: &egui::Context, kt: &KiemTra, dong: &[DongLienHe]) -> (KetQuaHop, bool) {
        let mut kq = KetQuaHop::Mo;
        let mut dong_x = false;
        let phan_hoi = rh::hop(ctx, "hop_license", egui::vec2(RONG_HIEN_DAI, 0.0), "Liên hệ Sao Mai", &mut dong_x, |ui| {
            egui::Frame::new().inner_margin(Margin { left: 24, right: 24, top: 4, bottom: 20 }).show(ui, |ui| {
                ui.set_width(ui.available_width());
                khung_bao(ui);
                ui.add_space(16.0);
                self.the_lien_he(ui, ctx, dong);
            });
            rh::chan_hop(
                ui,
                |ui| {
                    ui.label(RichText::new("Đã kết nối mạng? Bấm Kiểm tra lại.").font(rh::chu(12.0)).color(rh::CHU_PHU));
                },
                |ui| {
                    let dang = self.dang_kiem.is_some();
                    if rh::nut_xep(ui, if dang { "Đang kiểm tra…" } else { "Kiểm tra lại" }, None, KieuNut::Chinh, !dang, 36.0).clicked() {
                        self.kiem_tra_lai(kt);
                    }
                    if rh::nut_xep(ui, "Đóng", None, KieuNut::Vien, true, 36.0).clicked() {
                        kq = KetQuaHop::Dong;
                    }
                },
            );
        });
        (kq, dong_x || phan_hoi.should_close())
    }

    /// Thẻ liên hệ: đầu thẻ nền xám nhạt có logo, rồi các dòng nhãn / giá trị / nút Sao chép.
    fn the_lien_he(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, dong: &[DongLienHe]) {
        egui::Frame::new().stroke(Stroke::new(1.0, rh::VIEN)).corner_radius(12).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 0.0;
            egui::Frame::new().fill(rh::XAM_NEN).corner_radius(egui::CornerRadius { nw: 12, ne: 12, sw: 0, se: 0 }).inner_margin(Margin::symmetric(16, 12)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    logo(ui, 34.0);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui.label(RichText::new("Sao Mai — hỗ trợ").font(rh::dam(13.5)).color(rh::CHU));
                        ui.label(RichText::new("Cần hỗ trợ thêm? Gửi mã máy cho Sao Mai").font(rh::chu(12.0)).color(rh::CHU_PHU));
                    });
                });
            });
            for &(nhan, gia_tri, lien_ket, co_chep) in dong {
                let (k, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), Sense::hover());
                ui.painter().rect_filled(k, 0.0, rh::VIEN_NHAT);
                egui::Frame::new().inner_margin(Margin::symmetric(16, 8)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        ui.allocate_ui_with_layout(egui::vec2(84.0, khung(28.0)), Layout::left_to_right(Align::Center), |ui| {
                            ui.set_min_width(84.0);
                            ui.label(RichText::new(nhan).font(rh::chu(12.5)).color(rh::CHU_PHU));
                        });
                        match lien_ket {
                            Some(url) => {
                                ui.hyperlink_to(RichText::new(gia_tri).font(rh::chu(13.5)).color(rh::XANH), url);
                            }
                            None if nhan == "Mã máy" => {
                                egui::Frame::new().fill(rh::XAM).corner_radius(6).inner_margin(Margin::symmetric(8, 2)).show(ui, |ui| {
                                    ui.label(RichText::new(gia_tri).font(egui::FontId::monospace(12.5)).color(rh::CHU));
                                });
                            }
                            None => {
                                ui.label(RichText::new(gia_tri).font(rh::chu(13.5)).color(rh::CHU));
                            }
                        }
                        if co_chep {
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let chu = self.chu_chep(nhan, "Sao chép");
                                if rh::nut_xep(ui, chu, None, KieuNut::Vien, true, 28.0).clicked() {
                                    self.chep(ctx, nhan, gia_tri);
                                }
                            });
                        }
                    });
                });
            }
        });
    }
}

/// Khung báo kiểu Hiện đại: nền đỏ rất nhạt, viền trái đỏ 4 px, ổ khoá trong vòng trắng, tiêu đề + hướng dẫn.
fn khung_bao(ui: &mut egui::Ui) {
    let vien = Color32::from_rgb(0xf4, 0xc4, 0xbf);
    let ph = egui::Frame::new().fill(Color32::from_rgb(0xfd, 0xf1, 0xf0)).stroke(Stroke::new(1.0, vien)).corner_radius(12).inner_margin(Margin { left: 18, right: 16, top: 14, bottom: 14 }).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 14.0;
            let (o, _) = ui.allocate_exact_size(egui::vec2(40.0, 40.0), Sense::hover());
            ui.painter().circle(o.center(), 20.0, Color32::WHITE, Stroke::new(1.0, vien));
            o_khoa(ui, egui::Rect::from_center_size(o.center(), egui::vec2(22.0, 22.0)), rh::DO);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 3.0;
                ui.label(RichText::new(TIEU_DE_CHAN).font(rh::dam(14.5)).color(Color32::from_rgb(0xa3, 0x00, 0x00)));
                ui.add(egui::Label::new(RichText::new(HUONG_DAN).font(rh::chu(13.5)).color(rh::CHU_VUA)).wrap());
            });
        });
    });
    let r = ph.response.rect;
    ui.painter().rect_filled(egui::Rect::from_min_max(r.min, egui::pos2(r.min.x + 4.0, r.max.y)), egui::CornerRadius { nw: 12, sw: 12, ne: 0, se: 0 }, rh::DO);
}

/// Logo Sao Mai cao `cao`, bấm mở website.
fn logo(ui: &mut egui::Ui, cao: f32) {
    let (o, ph) = ui.allocate_exact_size(crate::giao_dien::logo_sao_mai::kich(cao), Sense::click());
    crate::giao_dien::logo_sao_mai::ve_tinh(ui.painter(), o);
    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, "saomaiso.com"));
    if ph.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("saomaiso.com").clicked() {
        ui.ctx().open_url(egui::OpenUrl::new_tab(crate::giao_dien::logo_sao_mai::WEBSITE));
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

    /// Thông báo chung ở cả hai mẫu giao diện: Hiện đại (mặc định) ghi tiêu đề trơn, Cổ điển thêm dấu chấm.
    #[test]
    fn may_chua_kich_hoat_popup_hien_thong_bao_chung() {
        use crate::chung::cau_hinh::{CauHinhGiaoDien, MauGiaoDien};
        use egui_kittest::kittest::Queryable;
        for (mau, tieu_de) in [(MauGiaoDien::RedHat, TIEU_DE_CHAN.to_string()), (MauGiaoDien::CoDien, format!("{TIEU_DE_CHAN}."))] {
            let kt = KiemTra::gia(std::sync::Arc::new(crate::chung::tram::KhoGia::moi(10)));
            let mut hop = HopLicense::moi(QuyetDinh::CanMangLanDau(ChucNang::Dem));
            let mut da_cai = false;
            let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(700.0, 600.0)).build_ui(move |ui| {
                if !da_cai {
                    crate::giao_dien::chu_de::dat(ui.ctx(), crate::giao_dien::chu_de::ChuDe::tu_cau_hinh(&CauHinhGiaoDien { mau, ..Default::default() }));
                    crate::giao_dien::chu_de::cai_giao_dien(ui.ctx()); // phông tiếng Việt như app thật
                    da_cai = true;
                }
                hop.ve(ui.ctx(), &kt);
            });
            h.run_steps(2);
            h.get_by_label(&tieu_de);
            h.get_by_label(HUONG_DAN);
            h.get_by_label("Kiểm tra lại");
        }
    }

    #[test]
    fn mailto_ma_hoa_tieng_viet() {
        assert_eq!(ma_url("Cấp lượt - SM-1A"), "C%E1%BA%A5p%20l%C6%B0%E1%BB%A3t%20-%20SM-1A");
    }
}
