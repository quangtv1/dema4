//! Cấu hình › Bóc tách: thẻ "Profile bóc tách" (bảng ★ · icon · Tên · Dùng · Đầu vào · Mô hình đọc · Đầu ra · Hành động,
//! nút "Thêm profile") và thẻ "Nâng cao" (mẫu áp cho mọi profile: tên file Excel, yêu cầu / phút, chờ tối đa, ảnh gửi đi).

use std::collections::BTreeMap;

use eframe::egui::{self, RichText};

use super::hop_profile::{self, HopProfile};
use crate::chuc_nang::boc_tach::core::profile::{self as pf, ProfileBocTach};
use crate::chuc_nang::cau_hinh::gui as gc;
use crate::chung::cau_hinh::{CauHinhBocTach, CANH_KHOANG, CHO_KHOANG, DPI_KHOANG, JPEG_KHOANG, YEU_CAU_PHUT_KHOANG};
use crate::giao_dien::hang_ds::{self as hd, cot, cot_gian, KieuPill};
use crate::giao_dien::rh;

#[derive(Default)]
pub struct TrangThaiDs {
    /// Mã profile đang hỏi xoá.
    hoi_xoa: Option<String>,
}

fn tom_tat_nguon(ch: &CauHinhBocTach, p: &ProfileBocTach) -> (String, String) {
    let bat: Vec<_> = p.nguon.iter().filter(|n| n.bat).collect();
    let loai: Vec<String> = bat
        .iter()
        .map(|n| match &n.vi_tri {
            pf::ViTriNguon::May { .. } => "Ổ cứng".to_string(),
            pf::ViTriNguon::Kho(_) => hop_profile::ten_ngan_nguon(ch, n),
        })
        .collect();
    match bat.len() {
        0 => ("Chưa có nguồn".into(), "⋯ › Sửa profile".into()),
        1 => ("1 nguồn".into(), hop_profile::mo_ta_nguon(ch, bat[0]).1.replace("Thư mục: ", "").replace("Thư mục gốc: ", "")),
        n => (format!("{n} nguồn"), loai.join(" · ")),
    }
}

fn tom_tat_mo_hinh(ch: &CauHinhBocTach, p: &ProfileBocTach) -> (String, String) {
    let bat: Vec<_> = p.mo_hinh.iter().filter(|m| m.bat).collect();
    let ten: Vec<String> = bat.iter().map(|m| pf::tim(&ch.ds_mo_hinh, &m.ma).map_or_else(|| "?".to_string(), |k| k.ten.clone())).collect();
    match bat.len() {
        0 => ("Chưa có mô hình".into(), String::new()),
        1 => (ten[0].clone(), pf::tim(&ch.ds_mo_hinh, &bat[0].ma).map_or_else(String::new, |k| k.model_dung())),
        n => (format!("{n} mô hình"), format!("{} · {}", ten.join(", "), bat.iter().map(|m| m.trong_so.max(1).to_string()).collect::<Vec<_>>().join(":"))),
    }
}

fn tom_tat_dau_ra(ch: &CauHinhBocTach, p: &ProfileBocTach) -> (String, String) {
    let sheet: Vec<String> = p.sheet.iter().filter(|s| s.bat).filter_map(|s| ch.ds_sheet.iter().find(|x| x.ma == s.ma).map(|x| x.ten.clone())).collect();
    let ten = if sheet.is_empty() { "Excel".to_string() } else { "Excel + Sheet".to_string() };
    let mut duong = if p.thu_muc_excel.trim().is_empty() { "Cạnh thư mục nguồn".to_string() } else { p.thu_muc_excel.clone() };
    if !sheet.is_empty() {
        duong += &format!(" · Sheet: {}", sheet.join(", "));
    }
    (ten, duong)
}

enum Viec {
    Sua(String),
    HoiXoa(String),
    MacDinh(String),
}

/// Thẻ Profile bóc tách + popup đang mở + hộp hỏi xoá.
pub fn ve(ui: &mut egui::Ui, st: &mut TrangThaiDs, hop: &mut Option<HopProfile>, ch: &mut CauHinhBocTach, khoa: &mut BTreeMap<String, String>) {
    if let Some(h) = hop {
        match h.ve(ui.ctx(), ch, khoa) {
            hop_profile::KetQua::Mo => {}
            hop_profile::KetQua::Luu | hop_profile::KetQua::Huy => *hop = None,
        }
    }
    hoi_xoa(ui.ctx(), st, ch);
    let mut them = false;
    let mut viec: Option<Viec> = None;
    gc::the_tuy_bien(
        ui,
        |ui| {
            ui.label(RichText::new("Profile bóc tách").font(rh::dam(16.0)).color(rh::CHU));
            ui.label(RichText::new("mỗi profile: Đầu vào → Mô hình đọc → Đầu ra").font(rh::chu(13.0)).color(rh::CHU_PHU));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                them = hd::pill(ui, "Thêm profile", Some("pf_cong"), false, KieuPill::Xanh, true, hop.is_none()).clicked();
            });
        },
        |ui| {
            if ch.ds_profile.is_empty() {
                hd::trong(ui, "Chưa có profile nào — bấm Thêm profile.");
                return;
            }
            // Ba cột chữ chia phần còn lại theo tỉ lệ 190 : 190 : 220 của prototype
            let con = (ui.available_width() - (14.0 + 32.0 + 200.0 + 52.0 + 72.0) - 7.0 * hd::KHE).max(360.0);
            let (w1, w2, w3) = (con * 190.0 / 600.0, con * 190.0 / 600.0, con * 220.0 / 600.0);
            let cot = [cot(14.0, true, ""), cot(32.0, true, ""), cot(200.0, false, "Tên"), cot(52.0, true, "Dùng"), cot(w1, false, "Đầu vào"), cot(w2, false, "Mô hình đọc"), cot_gian("Đầu ra"), cot(72.0, true, "Hành động")];
            let _ = w3;
            hd::dau_cot(ui, &cot);
            for (i, p) in ch.ds_profile.clone().iter().enumerate() {
                let mac_dinh = ch.profile_mac_dinh == p.ma;
                let tat = !p.dung;
                let (n1, n2) = tom_tat_nguon(ch, p);
                let (m1, m2) = tom_tat_mo_hinh(ch, p);
                let (r1, r2) = tom_tat_dau_ra(ch, p);
                let mut dung = p.dung;
                hd::dong(ui, &cot, i == 0, |c, ui| match c {
                    0 => {
                        if mac_dinh {
                            ui.label(RichText::new("★").font(rh::chu(14.0)).color(hd::MAU_SAO)).on_hover_text("Profile mặc định");
                        }
                    }
                    1 => hd::o_icon_xam(ui, "pf_bt"),
                    2 => {
                        hd::ten2(ui, &p.ten, if mac_dinh { "Chọn sẵn ở màn Bóc tách" } else { "" }, None, tat);
                    }
                    3 => {
                        hd::o_tick(ui, &mut dung, false, "Dùng profile này").on_hover_text("Hiện ở danh sách chọn của màn Bóc tách");
                    }
                    4 => {
                        hd::cot_chu(ui, &n1, &n2, tat);
                    }
                    5 => {
                        hd::cot_chu(ui, &m1, &m2, tat);
                    }
                    6 => {
                        hd::cot_chu(ui, &r1, &r2, tat);
                    }
                    _ => {
                        let ba = hd::nut_ic(ui, "pf_ba", "Sửa · Xoá", true);
                        hd::menu(&ba, 190.0).show(|ui| {
                            if hd::menu_muc(ui, Some(("pf_ten", rh::CHU_VUA)), "Sửa profile", "", false, None) {
                                viec = Some(Viec::Sua(p.ma.clone()));
                            }
                            if hd::menu_muc(ui, Some(("pf_rac", hd::CHU_LOI)), "Xoá profile…", "", false, Some(hd::CHU_LOI)) {
                                viec = Some(Viec::HoiXoa(p.ma.clone()));
                            }
                            hd::menu_vach(ui);
                            let nhan = if mac_dinh { "Đang là mặc định" } else { "Đặt mặc định" };
                            if hd::menu_muc(ui, None, &format!("★  {nhan}"), "", mac_dinh, Some(hd::MAU_SAO)) {
                                viec = Some(Viec::MacDinh(p.ma.clone()));
                            }
                        });
                    }
                });
                if dung != p.dung {
                    if let Some(x) = ch.ds_profile.iter_mut().find(|x| x.ma == p.ma) {
                        x.dung = dung;
                    }
                }
            }
            ui.add_space(4.0);
        },
    );
    if them {
        *hop = Some(HopProfile::them());
    }
    match viec {
        Some(Viec::Sua(ma)) => {
            if let Some(p) = ch.ds_profile.iter().find(|p| p.ma == ma) {
                *hop = Some(HopProfile::sua(p));
            }
        }
        Some(Viec::HoiXoa(ma)) => st.hoi_xoa = Some(ma),
        Some(Viec::MacDinh(ma)) => ch.profile_mac_dinh = ma,
        None => {}
    }
}

/// Hộp "Xoá profile …?" (chỉ xoá profile; kho, mô hình, Sheet giữ nguyên). Xoá profile mặc định: profile đầu còn lại thành mặc định.
fn hoi_xoa(ctx: &egui::Context, st: &mut TrangThaiDs, ch: &mut CauHinhBocTach) {
    let Some(ma) = st.hoi_xoa.clone() else { return };
    let Some(p) = ch.ds_profile.iter().find(|p| p.ma == ma).cloned() else {
        st.hoi_xoa = None;
        return;
    };
    let ke_tiep = ch.ds_profile.iter().find(|x| x.ma != ma).map(|x| x.ten.clone());
    let mut dong = false;
    let mut xoa = false;
    let mut huy = false;
    let ph = rh::hop(ctx, "bt_hoi_xoa_profile", egui::vec2(460.0, 0.0), &format!("Xoá profile “{}”?", p.ten), &mut dong, |ui| {
        egui::Frame::new().inner_margin(egui::Margin { left: 24, right: 24, top: 0, bottom: 18 }).show(ui, |ui| {
            ui.set_width(ui.available_width());
            let mut chu = "Chỉ xoá profile; kho, mô hình và Google Sheet vẫn giữ trong Kho đám mây. Kết quả đã ghi không bị ảnh hưởng.".to_string();
            if ch.profile_mac_dinh == ma {
                if let Some(t) = &ke_tiep {
                    chu += &format!(" Profile này đang là mặc định: “{t}” sẽ thành mặc định.");
                }
            }
            ui.add(egui::Label::new(RichText::new(chu).font(rh::chu(13.5)).color(rh::CHU)).wrap());
        });
        rh::chan_hop(
            ui,
            |_| {},
            |ui| {
                if hd::pill(ui, "Xoá profile", Some("pf_rac"), false, KieuPill::Do, false, true).clicked() {
                    xoa = true;
                }
                if hd::pill(ui, "Huỷ", None, false, KieuPill::Vien, false, true).clicked() {
                    huy = true;
                }
            },
        );
    });
    if xoa {
        ch.ds_profile.retain(|p| p.ma != ma);
        if ch.profile_mac_dinh == ma {
            ch.profile_mac_dinh = ch.ds_profile.first().map_or_else(String::new, |p| p.ma.clone());
        }
        st.hoi_xoa = None;
    } else if dong || huy || ph.should_close() {
        st.hoi_xoa = None;
    }
}

/// Thẻ Nâng cao: mẫu áp cho mô hình khi thêm vào profile; profile đã có giữ giới hạn riêng (sửa ở bước 2 của profile).
pub fn ve_nang_cao(ui: &mut egui::Ui, ch: &mut CauHinhBocTach) {
    let g = |ui: &mut egui::Ui, s: &str| {
        ui.label(RichText::new(s).font(rh::chu(13.5)).color(rh::CHU_PHU));
    };
    gc::the_tuy_bien(
        ui,
        |ui| {
            ui.label(RichText::new("Nâng cao").font(rh::dam(16.0)).color(rh::CHU));
            ui.label(RichText::new("áp cho mọi profile").font(rh::chu(13.0)).color(rh::CHU_PHU));
        },
        |ui| {
            hd::kieu_o(ui);
            let n = &mut ch.nang_cao;
            gc::dong(ui, true, |ui| { ui.label("Tên file Excel"); }, |ui| {
                ui.add_sized(egui::vec2(168.0, 34.0), hd::o_nhap(&mut ch.mau_ten_excel).hint_text(crate::chung::cau_hinh::MAU_TEN_EXCEL_MAC_DINH));
                g(ui, ".xlsx");
            });
            gc::goi_y(ui, "{nguon} · {profile} · {ngay} — profile nhiều nguồn luôn ghi <tên profile>_<ngày giờ>.xlsx", None);
            gc::dong(ui, false, |ui| { ui.label("Yêu cầu / phút"); }, |ui| {
                hd::o_so(ui, &mut n.yeu_cau_phut, YEU_CAU_PHUT_KHOANG, 70.0, "Yêu cầu / phút");
                g(ui, "mỗi mô hình · 0 = không giới hạn");
            });
            gc::goi_y(ui, "Áp khi thêm mô hình vào profile; mỗi profile sửa riêng ở bước 2 (⚙ Giới hạn)", None);
            gc::dong(ui, false, |ui| { ui.label("Chờ tối đa"); }, |ui| {
                hd::o_so(ui, &mut n.cho_s, CHO_KHOANG, 70.0, "Chờ tối đa (giây)");
                g(ui, "giây mỗi trang");
            });
            gc::dong(ui, false, |ui| { ui.label("Ảnh gửi đi"); }, |ui| {
                hd::o_so(ui, &mut n.dpi, DPI_KHOANG, 70.0, "DPI");
                g(ui, "DPI · cạnh tối đa");
                hd::o_so(ui, &mut n.canh_toi_da, CANH_KHOANG, 80.0, "Cạnh tối đa (px)");
                g(ui, "px (A3 dọc / ngang) · JPEG");
                hd::o_so(ui, &mut n.jpeg, JPEG_KHOANG, 60.0, "Chất lượng JPEG");
            });
            gc::dong(ui, false, |ui| { ui.label("Gửi PDF"); }, |ui| {
                crate::giao_dien::khung_hop::o_tick(ui, &mut n.gui_pdf, "Gửi PDF các trang cần đọc thay ảnh");
                g(ui, "chỉ Gemini · 1 yêu cầu mỗi file, ít token hơn");
            });
        },
    );
}
