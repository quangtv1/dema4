//! Ba hộp Trợ giúp kiểu Cổ điển: khung trắng viền mảnh góc gần vuông, dải tiêu đề xám, (Hướng dẫn) hàng tab theo chức
//! năng gạch chân xanh, thân trắng cuộn, chân xám có nút. Nội dung chữ và việc bấm giống bản Red Hat (`HopTroGiup`).

use eframe::egui::{self, Align, Color32, CornerRadius, Margin, Rect, RichText, Sense, Stroke};

use super::{huy_hieu, noi_dung, thong_tin_ban_moi, HopTroGiup, Khoi, Kieu, TabHuongDan, The, DS_HUONG_DAN, PHIEN_BAN, TRANG_TAI};
use crate::giao_dien::chu_de::{co, khung as khung_chu, MD_LINK};
use crate::giao_dien::doan_van::ve_doan;
use crate::giao_dien::logo_sao_mai::{self, WEBSITE};
use crate::giao_dien::rh;

const NEN_DAI: Color32 = Color32::from_rgb(0xf3, 0xf3, 0xf3);
const VIEN_DAI: Color32 = Color32::from_rgb(0xe3, 0xe5, 0xe8);
const NEN_CHAN: Color32 = Color32::from_rgb(0xf6, 0xf7, 0xf8);
const VIEN_KHUNG: Color32 = Color32::from_rgb(0xc9, 0xcd, 0xd3);
const XANH_TAB: Color32 = Color32::from_rgb(0x2f, 0x7b, 0xd9);
const KE_NHE: Color32 = Color32::from_rgb(0xe6, 0xe6, 0xe6);
const KE_DONG: Color32 = Color32::from_rgb(0xf2, 0xf2, 0xf2);
const NEN_GHI: Color32 = Color32::from_rgb(0xf6, 0xf8, 0xfb);
const CHU: Color32 = Color32::from_rgb(0x1f, 0x23, 0x28);
const CHU_DONG: Color32 = Color32::from_rgb(0x44, 0x44, 0x44);
const CHU_PHU: Color32 = Color32::from_rgb(0x6b, 0x72, 0x80);

const RONG_HD: f32 = 760.0;
const RONG_GON: f32 = 340.0;
const CAO_THAN_HD: f32 = 430.0;
const CAO_DAI: f32 = 36.0;
const CAO_TAB: f32 = 31.0;
const CAO_CHAN: f32 = 42.0;
const CO_CHU: f32 = 12.5;

/// Kiểu nút ở chân hộp.
#[derive(Clone, Copy, PartialEq)]
enum KieuNut {
    Thuong,
    /// Hành động chính: nền xanh lá chữ trắng.
    Chinh,
}

/// Vẽ hộp đang mở; trả true khi đóng (nút Đóng, Esc, bấm ra ngoài).
pub(super) fn ve(hop: &mut HopTroGiup, ctx: &egui::Context) -> bool {
    let (tieu_de, rong) = match hop {
        HopTroGiup::CapNhat { .. } => ("Kiểm tra cập nhật", khung_chu(RONG_GON)),
        HopTroGiup::HuongDan(_) => ("Hướng dẫn sử dụng", khung_chu(RONG_HD)),
        HopTroGiup::ThongTin => ("Thông tin", khung_chu(RONG_GON)),
    };
    let mut dong = false;
    let khung = egui::Frame::new()
        .fill(Color32::WHITE)
        .stroke(Stroke::new(1.0, VIEN_KHUNG))
        .corner_radius(4)
        .shadow(egui::Shadow { offset: [0, 8], blur: 28, spread: 0, color: Color32::from_black_alpha(56) });
    let ph = egui::Modal::new(egui::Id::unique("hop_tro_giup")).frame(khung).backdrop_color(Color32::from_black_alpha(64)).show(ctx, |ui| {
        let man = ui.ctx().content_rect();
        ui.set_width(rong.min(man.width() - 40.0));
        ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
        for kieu in [egui::TextStyle::Body, egui::TextStyle::Button] {
            ui.style_mut().text_styles.insert(kieu, rh::chu(CO_CHU));
        }
        ui.visuals_mut().override_text_color = Some(CHU);
        dai_tieu_de(ui, tieu_de);
        match hop {
            HopTroGiup::CapNhat { kq, tu_kiem, .. } => {
                let (moi_nhat, the, co_moi) = thong_tin_ban_moi(kq);
                // Nhãn "Có bản mới" / "Mới nhất" nối vào sau số bản thay cho viên màu của Red Hat
                let gia_tri = match the {
                    The::Nhan(chu, _) => format!("{moi_nhat} — {}", chu.to_lowercase()),
                    _ => moi_nhat,
                };
                bang(ui, &[("Đang dùng", PHIEN_BAN, Kieu::Dam, The::Khong), ("Mới nhất", &gia_tri, Kieu::Dam, The::Khong)]);
                egui::Frame::new().inner_margin(Margin { left: 16, right: 16, top: 0, bottom: 6 }).show(ui, |ui| {
                    ui.checkbox(tu_kiem, RichText::new("Tự kiểm tra bản mới khi mở app").font(rh::chu(CO_CHU)));
                });
                ghi_nho(ui, "Có bản mới thì app báo ở hộp này; việc tải và cài vẫn do bạn bấm. Chỉ hỏi trang phát hành của sohoa-sm (GitHub), không gửi dữ liệu nào khác.");
                match chan(ui, &[("Tải bản mới", KieuNut::Chinh, co_moi), ("Đóng", KieuNut::Thuong, true)]) {
                    Some(0) => ctx.open_url(egui::OpenUrl::new_tab(TRANG_TAI)),
                    Some(_) => dong = true,
                    None => {}
                }
            }
            HopTroGiup::HuongDan(tab) => {
                hang_tab(ui, tab);
                let cao = CAO_THAN_HD.min(man.height() - 40.0 - khung_chu(CAO_DAI) - khung_chu(CAO_TAB) - khung_chu(CAO_CHAN) - 3.0).max(120.0);
                let (o, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), cao), Sense::hover());
                let mut nd = ui.new_child(egui::UiBuilder::new().max_rect(o).layout(egui::Layout::top_down(Align::Min)));
                nd.set_clip_rect(o);
                egui::ScrollArea::vertical().id_salt(("hd_nd_cd", *tab as u8)).auto_shrink([false, false]).show(&mut nd, |ui| {
                    egui::Frame::new().inner_margin(Margin { left: 22, right: 22, top: 4, bottom: 16 }).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ve_khoi(ui, noi_dung(*tab));
                    });
                });
                dong = chan(ui, &[("Đóng", KieuNut::Thuong, true)]).is_some();
            }
            HopTroGiup::ThongTin => {
                ui.add_space(16.0);
                let kich = logo_sao_mai::kich(150.0);
                let (o, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), kich.y), Sense::hover());
                logo_sao_mai::ve_tinh(ui.painter(), Rect::from_center_size(o.center(), kich));
                let ma_may = crate::chung::license::ma_may();
                let chep = bang(
                    ui,
                    &[
                        ("Ứng dụng", "sohoa-sm", Kieu::Dam, The::Khong),
                        ("Phiên bản", PHIEN_BAN, Kieu::Dam, The::Khong),
                        ("Mã máy", &ma_may, Kieu::Ma, The::SaoChep),
                        ("Đơn vị", "Giải pháp số Sao Mai · bộ công cụ hỗ trợ số hoá tài liệu", Kieu::Thuong, The::Khong),
                        ("Website", WEBSITE, Kieu::Thuong, The::Khong),
                        ("Thư viện", "MuPDF (AGPL) · zxing-cpp (Apache 2.0) · ONNX Runtime (MIT) · mô hình PP-LCNet_x1_0_doc_ori (Apache 2.0) · egui", Kieu::Nho, The::Khong),
                    ],
                );
                if chep {
                    ui.ctx().copy_text(ma_may.clone());
                }
                ghi_nho(ui, "Ứng dụng gửi thống kê đếm/tách (tên máy, thư mục, số liệu) về nhóm quản lý.");
                dong = chan(ui, &[("Đóng", KieuNut::Thuong, true)]).is_some();
            }
        }
    });
    dong || ph.should_close()
}

/// Dải tiêu đề xám: chữ cỡ 13 cách trái 16, kẻ dưới.
fn dai_tieu_de(ui: &mut egui::Ui, chu: &str) {
    let (o, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), khung_chu(CAO_DAI)), Sense::hover());
    let p = ui.painter();
    p.rect_filled(o, CornerRadius { nw: 3, ne: 3, sw: 0, se: 0 }, NEN_DAI);
    p.hline(o.x_range(), o.bottom() - 0.5, Stroke::new(1.0, VIEN_DAI));
    p.text(egui::pos2(o.left() + 16.0, o.center().y), egui::Align2::LEFT_CENTER, chu, rh::chu(13.0), CHU);
}

/// Hàng tab theo chức năng của hộp Hướng dẫn: nền xám, tab đang chọn đậm + gạch chân xanh 2.
fn hang_tab(ui: &mut egui::Ui, tab: &mut TabHuongDan) {
    let (o, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), khung_chu(CAO_TAB)), Sense::hover());
    let p = ui.painter().clone();
    p.rect_filled(o, 0.0, NEN_DAI);
    p.hline(o.x_range(), o.bottom() - 0.5, Stroke::new(1.0, VIEN_DAI));
    let mut x = o.left() + 16.0;
    for (t, ten, ..) in DS_HUONG_DAN {
        let chon = *tab == t;
        let g = p.layout_no_wrap(ten.into(), if chon { rh::dam(CO_CHU) } else { rh::chu(CO_CHU) }, CHU);
        let ob = Rect::from_min_size(egui::pos2(x, o.top()), egui::vec2(g.size().x + 28.0, khung_chu(CAO_TAB) - 1.0));
        x = ob.right() + 2.0;
        let ph = ui.interact(ob, ui.scope_id().with(("hd_tab_cd", t as u8)), Sense::click());
        ph.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, chon, ten));
        if ph.hovered() && !chon {
            p.rect_filled(ob, 0.0, Color32::from_black_alpha(10));
        }
        p.galley(egui::pos2(ob.left() + 14.0, ob.center().y - g.size().y / 2.0), g, CHU);
        if chon {
            p.rect_filled(Rect::from_min_max(egui::pos2(ob.left(), ob.bottom() - 1.0), egui::pos2(ob.right(), ob.bottom() + 1.0)), 0.0, XANH_TAB);
        }
        if ph.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            *tab = t;
        }
    }
}

/// Chân hộp: nền xám nhạt kẻ trên, nút (trái sang phải theo thứ tự cho trước) dồn sát phải. Trả chỉ số nút được bấm.
fn chan(ui: &mut egui::Ui, nut: &[(&str, KieuNut, bool)]) -> Option<usize> {
    let (o, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), khung_chu(CAO_CHAN)), Sense::hover());
    let p = ui.painter().clone();
    p.rect_filled(o, CornerRadius { nw: 0, ne: 0, sw: 3, se: 3 }, NEN_CHAN);
    p.hline(o.x_range(), o.top() + 0.5, Stroke::new(1.0, VIEN_DAI));
    let f = rh::chu(12.0);
    let rong: Vec<f32> = nut.iter().map(|(t, ..)| (p.layout_no_wrap((*t).into(), f.clone(), CHU).size().x + 24.0).max(64.0)).collect();
    let mut x = o.right() - 16.0 - rong.iter().sum::<f32>() - 6.0 * nut.len().saturating_sub(1) as f32;
    let mut bam = None;
    for (i, ((ten, kieu, bat), w)) in nut.iter().zip(&rong).enumerate() {
        let ob = Rect::from_min_size(egui::pos2(x, o.center().y - khung_chu(24.0) / 2.0), egui::vec2(*w, khung_chu(24.0)));
        x += w + 6.0;
        let ph = ui.interact(ob, ui.scope_id().with(("hop_cd_nut", i)), if *bat { Sense::click() } else { Sense::hover() });
        ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, *bat, *ten));
        let re = *bat && ph.hovered();
        let (nen, vien, mau) = match (kieu, re) {
            (KieuNut::Thuong, false) => (Color32::from_rgb(0xe1, 0xe1, 0xe1), Color32::from_rgb(0xad, 0xad, 0xad), CHU),
            (KieuNut::Thuong, true) => (Color32::from_rgb(0xe5, 0xf1, 0xfb), Color32::from_rgb(0x00, 0x78, 0xd7), CHU),
            (KieuNut::Chinh, false) => (Color32::from_rgb(0x15, 0x80, 0x3d), Color32::from_rgb(0x11, 0x64, 0x30), Color32::WHITE),
            (KieuNut::Chinh, true) => (Color32::from_rgb(0x11, 0x64, 0x30), Color32::from_rgb(0x0d, 0x50, 0x26), Color32::WHITE),
        };
        let mo = |c: Color32| if *bat { c } else { rh::tron(c, Color32::WHITE, 0.45) };
        p.rect(ob, 3.0, mo(nen), Stroke::new(1.0, mo(vien)), egui::StrokeKind::Inside);
        p.text(ob.center(), egui::Align2::CENTER_CENTER, *ten, f.clone(), mo(mau));
        if *bat && ph.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            bam = Some(i);
        }
    }
    bam
}

/// Ghi chú nhỏ xám 11 dưới bảng.
fn ghi_nho(ui: &mut egui::Ui, chu: &str) {
    egui::Frame::new().inner_margin(Margin { left: 16, right: 16, top: 0, bottom: 10 }).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.add(egui::Label::new(RichText::new(chu).font(rh::chu(11.0)).color(CHU_PHU)).wrap());
    });
}

/// Bảng nhãn xám 96 | giá trị, hàng cách nhau 9 (không viền). Trả true khi bấm "Sao chép".
fn bang(ui: &mut egui::Ui, dong: &[(&str, &str, Kieu, The)]) -> bool {
    let mut chep = false;
    egui::Frame::new().inner_margin(Margin::symmetric(16, 14)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        for (i, &(nhan, gia_tri, kieu, the)) in dong.iter().enumerate() {
            if i > 0 {
                ui.add_space(9.0);
            }
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(egui::vec2(khung_chu(96.0), khung_chu(18.0)), egui::Layout::left_to_right(Align::Center), |ui| {
                    ui.set_min_width(khung_chu(96.0));
                    ui.label(RichText::new(nhan).font(rh::chu(CO_CHU)).color(CHU_PHU));
                });
                ui.add_space(10.0);
                ui.vertical(|ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        if let Some(hien) = gia_tri.strip_prefix("https://") {
                            ui.hyperlink_to(RichText::new(hien).font(rh::chu(CO_CHU)).color(MD_LINK), gia_tri);
                        } else {
                            let chu = match kieu {
                                Kieu::Dam => RichText::new(gia_tri).font(rh::dam(CO_CHU)).color(CHU),
                                Kieu::Ma => RichText::new(gia_tri).font(egui::FontId::monospace(co(12.0))).color(CHU).background_color(NEN_DAI),
                                Kieu::Nho => RichText::new(gia_tri).font(rh::chu(11.5)).color(CHU_PHU),
                                Kieu::Thuong => RichText::new(gia_tri).font(rh::chu(CO_CHU)).color(CHU),
                            };
                            ui.add(egui::Label::new(chu).wrap());
                        }
                        if the == The::SaoChep {
                            let ph = ui.add(egui::Label::new(RichText::new("Sao chép").font(rh::chu(CO_CHU)).color(MD_LINK)).sense(Sense::click()));
                            chep |= ph.on_hover_cursor(egui::CursorIcon::PointingHand).clicked();
                        }
                    });
                });
            });
        }
    });
    chep
}

/// Khối nội dung hướng dẫn kiểu Cổ điển: tiêu đề mục kẻ dưới, bước số xanh, bảng dòng kẻ mảnh, ghi chú vạch xanh bên trái.
fn ve_khoi(ui: &mut egui::Ui, khoi: &[Khoi]) {
    ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
    for (i, k) in khoi.iter().enumerate() {
        match k {
            Khoi::Muc(t) => {
                ui.add_space(if i == 0 { 4.0 } else { 14.0 });
                let (ten, phu) = t.split_once('|').unwrap_or((t, ""));
                let (o, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), khung_chu(22.0)), Sense::hover());
                let p = ui.painter().clone();
                let g = p.layout_no_wrap(ten.into(), rh::dam(CO_CHU), CHU);
                let x_phu = o.left() + g.size().x + 6.0;
                p.galley(egui::pos2(o.left(), o.top() + 1.0), g, CHU);
                if !phu.is_empty() {
                    p.text(egui::pos2(x_phu, o.top() + 2.0), egui::Align2::LEFT_TOP, phu, rh::chu(11.5), CHU_PHU);
                }
                p.hline(o.x_range(), o.bottom() - 0.5, Stroke::new(1.0, KE_NHE));
                ui.add_space(8.0);
            }
            Khoi::Buoc(ds) => {
                for (n, b) in ds.iter().enumerate() {
                    ui.horizontal_top(|ui| {
                        let (r, _) = ui.allocate_exact_size(egui::vec2(20.0, 20.0), Sense::hover());
                        ui.painter().circle_filled(r.center(), 10.0, XANH_TAB);
                        ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, (n + 1).to_string(), rh::dam(11.0), Color32::WHITE);
                        ui.add_space(10.0);
                        ui.vertical(|ui| ve_doan(ui, b, CO_CHU, CHU));
                    });
                    ui.add_space(7.0);
                }
            }
            Khoi::Cay(t) => {
                ui.add_space(4.0);
                egui::Frame::new().fill(Color32::from_gray(0xF6)).stroke(Stroke::new(1.0, KE_NHE)).inner_margin(Margin::symmetric(12, 9)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.add(egui::Label::new(RichText::new(*t).font(egui::FontId::monospace(crate::giao_dien::chu_de::co(12.0))).color(CHU)).extend());
                });
                ui.add_space(8.0);
            }
            Khoi::Bang(dong) => {
                for (ten, mo_ta) in dong.iter() {
                    if let Some(nhom) = ten.strip_prefix('#') {
                        ui.add_space(10.0);
                        let (o, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), khung_chu(19.0)), Sense::hover());
                        ui.painter().text(egui::pos2(o.left(), o.top()), egui::Align2::LEFT_TOP, nhom, rh::dam(11.5), CHU_PHU);
                        ui.painter().hline(o.x_range(), o.bottom() - 0.5, Stroke::new(1.0, KE_NHE));
                        continue;
                    }
                    let khung = egui::Frame::new().inner_margin(Margin::symmetric(0, 5)).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal_top(|ui| {
                            ui.allocate_ui_with_layout(egui::vec2(khung_chu(132.0), khung_chu(20.0)), egui::Layout::left_to_right(Align::Center), |ui| {
                                ui.set_min_width(khung_chu(132.0));
                                let ten = match ten.strip_prefix('{').and_then(|s| s.split_once('}')) {
                                    Some((ma, con)) => {
                                        huy_hieu(ui, ma);
                                        ui.add_space(6.0);
                                        con
                                    }
                                    None => ten,
                                };
                                ui.label(RichText::new(ten).font(rh::dam(CO_CHU)).color(CHU));
                            });
                            ui.vertical(|ui| ve_doan(ui, mo_ta, CO_CHU, CHU_DONG));
                        });
                    });
                    let r = khung.response.rect;
                    ui.painter().hline(r.x_range(), r.bottom() - 0.5, Stroke::new(1.0, KE_DONG));
                }
            }
            Khoi::Ghi(t) => {
                ui.add_space(14.0);
                let khung = egui::Frame::new().fill(NEN_GHI).inner_margin(Margin { left: 13, right: 10, top: 8, bottom: 8 }).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ve_doan(ui, t, 11.5, CHU_PHU);
                });
                let r = khung.response.rect;
                ui.painter().rect_filled(Rect::from_min_size(r.min, egui::vec2(3.0, r.height())), 0.0, XANH_TAB);
            }
        }
    }
}
