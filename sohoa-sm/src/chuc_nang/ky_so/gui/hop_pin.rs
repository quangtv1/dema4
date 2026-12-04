//! Hộp nhập mã PIN của token (420 px): thẻ chứng thư thu gọn, ô PIN dạng dấu chấm, ô "Nhớ mã PIN trên máy này",
//! biến thể PIN sai. Bộ đệm PIN là `Zeroizing`, xoá trắng khi hộp đóng; không có nút hiện PIN (cố ý).

use std::sync::mpsc::Sender;

use eframe::egui::{self, Color32, RichText, Sense, Stroke};
use zeroize::Zeroizing;

use super::chay_lo::TomTatChungThu;
use super::kieu::{self, font, KieuNut};
use crate::chuc_nang::ky_so::core::pin::check_pin;
use crate::giao_dien::icon_svg;
use crate::giao_dien::khung_hop as kh;
use crate::giao_dien::chu_de::NHAN_KY_SO;

/// Hộp PIN đang mở: kênh trả lời cho luồng mở khoá đang chờ.
pub(super) struct HopPin {
    pub tra_loi: Sender<Option<Zeroizing<String>>>,
    pub buf: Zeroizing<String>,
    pub nho: bool,
    /// (lý do, do token báo PIN sai). Sai độ dài / ký tự thì không có lời nhắc về số lần thử.
    loi: Option<(String, bool)>,
    tom_tat: TomTatChungThu,
    so_file: usize,
    /// Hộp mở từ nút "Kết nối" (không kèm lô ký): nút chính ghi "Kết nối" thay cho "Ký".
    chi_ket_noi: bool,
}

pub(super) enum KetQuaPin {
    Mo,
    Huy,
    Ky,
}

impl HopPin {
    pub(super) fn moi(tra_loi: Sender<Option<Zeroizing<String>>>, tom_tat: TomTatChungThu, so_file: usize, nho: bool, loi: Option<String>, chi_ket_noi: bool) -> Self {
        Self { tra_loi, buf: Zeroizing::new(String::with_capacity(64)), nho, loi: loi.map(|l| (l, true)), tom_tat, so_file, chi_ket_noi }
    }
}

pub(super) fn ve(ctx: &egui::Context, h: &mut HopPin) -> KetQuaPin {
    let mut kq = KetQuaPin::Mo;
    let id_o = egui::Id::NULL.with("ks_pin_o");
    let sai = h.loi.is_some();
    kieu::hop_ks(ctx, "ks_pin", 420.0, "chia_khoa", "Nhập mã PIN của token", kh::NEN_DAU_HOP, kieu::chu(), |ui| {
        egui::Frame::new().inner_margin(egui::Margin { left: 16, right: 16, top: 14, bottom: 12 }).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 8.0;
            // Thẻ chứng thư thu gọn
            egui::Frame::new().fill(kieu::NEN_DAY).stroke(Stroke::new(1.0, kieu::vien_khung())).corner_radius(kieu::goc(5, 3)).inner_margin(egui::Margin::symmetric(10, 8)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    let (o, _) = ui.allocate_exact_size(egui::vec2(34.0, 34.0), Sense::hover());
                    ui.painter().rect_filled(o, f32::from(kieu::goc(6, 3)), NHAN_KY_SO.nen_16());
                    icon_svg::ve_net(ui, egui::Rect::from_center_size(o.center(), egui::vec2(20.0, 20.0)), "token", Some(NHAN_KY_SO.dam), 1.5);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        ui.add(egui::Label::new(RichText::new(&h.tom_tat.ten).font(font(13.0, false)).color(kieu::chu())).truncate());
                        ui.add(egui::Label::new(RichText::new(&h.tom_tat.dong_phu).font(font(11.5, false)).color(kieu::CHU_PHU)).truncate());
                    });
                });
            });
            ui.label(RichText::new("Mã PIN").font(font(13.5, false)).color(kieu::chu()));
            let co_focus = ui.memory(|m| m.has_focus(id_o));
            let vien = if sai { kieu::DO } else if co_focus { kieu::nhan() } else { kieu::vien_o() };
            egui::Frame::new().fill(Color32::WHITE).stroke(Stroke::new(if sai || co_focus { 1.5 } else { 1.0 }, vien)).corner_radius(kieu::goc(4, 3)).show(ui, |ui| {
                // Ô nhập thật vẫn nhận phím nhưng chữ, con trỏ và vùng bôi đen của nó trong suốt; phần nhìn thấy là hàng
                // chấm to vẽ đè lên, chạy từ trái sang phải (mỗi ký tự một chấm).
                const CAO_O: f32 = 50.0;
                let r = ui
                    .scope(|ui| {
                        let v = ui.visuals_mut();
                        v.text_cursor.stroke.color = Color32::TRANSPARENT;
                        v.selection.bg_fill = Color32::TRANSPARENT;
                        v.selection.stroke.color = Color32::TRANSPARENT;
                        ui.add(
                            egui::TextEdit::singleline(&mut *h.buf)
                                .password(true)
                                .id(id_o)
                                .frame(egui::Frame::NONE)
                                .font(font(14.0, false))
                                .text_color(Color32::TRANSPARENT)
                                .margin(egui::Margin::symmetric(10, 8))
                                .min_size(egui::vec2(ui.available_width(), CAO_O))
                                .desired_width(f32::INFINITY),
                        )
                    })
                    .inner;
                let so = h.buf.chars().count();
                let o = r.rect;
                let pt = ui.painter().with_clip_rect(o);
                // Chấm bán kính 7, cách nhau 22; PIN dài thì thu khoảng cách và chấm để vẫn nằm gọn trong ô
                let buoc = if so > 1 { ((o.width() - 40.0) / (so as f32 - 1.0)).min(22.0) } else { 22.0 };
                let ban_kinh = (buoc * 0.32).clamp(2.5, 7.0);
                let rong = buoc * so.saturating_sub(1) as f32;
                // Chấm đầu tiên nằm sát mép trái ô, các chấm sau nối dần sang phải
                let x0 = o.left() + 20.0;
                for i in 0..so {
                    pt.circle_filled(egui::pos2(x0 + buoc * i as f32, o.center().y), ban_kinh, kieu::chu());
                }
                if co_focus {
                    // Con trỏ nhấp nháy ngay sau chấm cuối (ô trống thì ở chỗ chấm đầu tiên)
                    let x = if so == 0 { x0 - ban_kinh } else { x0 + rong + ban_kinh + 6.0 };
                    if ui.input(|i| i.time).fract() < 0.55 {
                        pt.line_segment([egui::pos2(x, o.center().y - 11.0), egui::pos2(x, o.center().y + 11.0)], Stroke::new(1.6, kieu::nhan()));
                    }
                    ui.ctx().request_repaint_after(std::time::Duration::from_millis(250));
                }
                r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::PasswordInput, true, "Mã PIN"));
                if !co_focus {
                    r.request_focus();
                }
            });
            if let Some((l, tu_token)) = &h.loi {
                let them = if *tu_token { ". Hết số lần thử thì token bị khoá, phải nhờ nơi cấp mở khoá. PIN đã lưu (nếu có) đã được xoá." } else { "" };
                kieu::hop_bao(ui, "canh_bao", kieu::DO_NEN, kieu::DO_VIEN, kieu::DO, kieu::doan(&[(if *tu_token { l.trim_end_matches('.') } else { l }, true), (them, false)], kieu::DO_DAM));
            } else {
                ui.label(RichText::new("Token bị khoá khi nhập sai nhiều lần; PIN không ghi vào log.").font(font(11.5, false)).color(kieu::CHU_PHU));
            }
            kieu::tick_chu(ui, &mut h.nho, "Nhớ mã PIN trên máy này");
            ui.add(egui::Label::new(RichText::new("Chỉ bật trên máy riêng. Xoá ở Cấu hình › Ký số hoặc nút Xoá PIN đã lưu.").font(font(11.5, false)).color(kieu::CHU_PHU)).wrap());
        });
        kieu::chan_hop(ui, |ui| {
            ui.label(RichText::new(if h.chi_ket_noi { "Enter = Kết nối · Esc = Huỷ" } else { "Enter = Ký · Esc = Huỷ" }).font(font(11.5, false)).color(kieu::CHU_PHU));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let nhan = if h.chi_ket_noi { "Kết nối".to_owned() } else if h.so_file > 0 { format!("Ký {} file", h.so_file) } else { "Ký".to_owned() };
                if kieu::nut(ui, if h.chi_ket_noi { None } else { Some("ky") }, &nhan, KieuNut::Chinh, true).clicked() || ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    kq = KetQuaPin::Ky;
                }
                if kieu::nut(ui, None, "Huỷ", KieuNut::Thuong, true).clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    kq = KetQuaPin::Huy;
                }
            });
        });
    });
    // Hộp đóng: xoá trạng thái ô nhập (lịch sử hoàn tác của egui giữ bản sao chữ đã gõ)
    if !matches!(kq, KetQuaPin::Mo) {
        xoa_vet(ctx);
    }
    // PIN không hợp lệ (độ dài / ký tự): báo ngay ở hộp, không gửi cho luồng mở khoá
    if matches!(kq, KetQuaPin::Ky) {
        if let Err(e) = check_pin(&h.buf) {
            h.loi = Some((e.message, false));
            return KetQuaPin::Mo;
        }
    }
    kq
}

/// Xoá trạng thái của ô PIN trong bộ nhớ egui (con trỏ, lịch sử hoàn tác chứa bản sao chữ đã gõ).
fn xoa_vet(ctx: &egui::Context) {
    let id = egui::Id::NULL.with("ks_pin_o");
    if let Some(mut st) = egui::TextEdit::load_state(ctx, id) {
        st.clear_undoer();
        egui::TextEdit::store_state(ctx, id, st);
    }
}
