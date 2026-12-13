//! Cấu hình › Bóc tách: thẻ "Profile bóc tách" (bảng ★ · icon · Tên · Đầu vào · Mô hình đọc · Đầu ra · Trạng thái · Xoá,
//! nút "Thêm profile") và thẻ "Nâng cao" (mẫu áp cho mọi profile: tên file Excel, yêu cầu / phút, chờ tối đa, ảnh gửi đi).

use std::collections::BTreeMap;

use eframe::egui::{self, RichText};

use super::hop_profile::{self, HopProfile};
use super::kiem_tra_profile::TrangThai;
use crate::chuc_nang::boc_tach::core::profile::{self as pf, ProfileBocTach};
use crate::chuc_nang::cau_hinh::gui as gc;
use crate::chung::cau_hinh::{CauHinhBocTach, CHO_KHOANG, YEU_CAU_PHUT_KHOANG};
use crate::giao_dien::hang_ds::{self as hd, cot, cot_gian, KieuPill};
use crate::giao_dien::rh;

#[derive(Default)]
pub struct TrangThaiDs {
    /// Mã profile đang hỏi xoá.
    hoi_xoa: Option<String>,
    /// Mã profile đang hỏi đặt làm mặc định (bấm ★).
    hoi_mac_dinh: Option<String>,
    /// Kiểm tra Nguồn → Mô hình → Lưu theo profile.
    kiem: super::kiem_tra_profile::KiemTraProfile,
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
        0 => ("Chưa có nguồn".into(), "Bấm tên để sửa".into()),
        1 => ("1 nguồn".into(), hop_profile::mo_ta_nguon(ch, bat[0]).1.replace("Thư mục: ", "").replace("Thư mục gốc: ", "")),
        n => (format!("{n} nguồn"), loai.join(" · ")),
    }
}

fn tom_tat_mo_hinh(ch: &CauHinhBocTach, p: &ProfileBocTach) -> (String, String) {
    if p.la_lo(&ch.ds_mo_hinh) {
        return ("Gửi theo lô".into(), "Gemini · kết quả trả sau".into());
    }
    let bat: Vec<_> = p.mo_hinh.iter().filter(|m| m.bat).collect();
    let ten: Vec<String> = bat.iter().map(|m| pf::tim(&ch.ds_mo_hinh, &m.ma).map_or_else(|| "?".to_string(), |k| k.ten.clone())).collect();
    match bat.len() {
        0 => ("Chưa có mô hình".into(), String::new()),
        1 => (ten[0].clone(), pf::tim(&ch.ds_mo_hinh, &bat[0].ma).map_or_else(String::new, |k| k.model_dung())),
        n => (format!("{n} mô hình"), format!("{} · {}", ten.join(", "), bat.iter().map(|m| m.trong_so.max(1).to_string()).collect::<Vec<_>>().join(":"))),
    }
}

fn tom_tat_dau_ra(ch: &CauHinhBocTach, p: &ProfileBocTach) -> (String, String) {
    let sheet: Vec<String> = p
        .sheet
        .iter()
        .filter(|s| s.bat)
        .filter_map(|s| match (s.la_cu(), s.tao_moi) {
            (true, _) => ch.ds_sheet.iter().find(|x| x.ma == s.ma).map(|x| x.ten.clone()),
            (false, true) => Some("mới mỗi lần chạy".to_string()),
            (false, false) => Some("chỉ định".to_string()),
        })
        .collect();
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
    HoiMacDinh(String),
    KiemTra(String),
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
    hoi_mac_dinh(ui.ctx(), st, ch);
    st.kiem.nhan(ui.ctx());
    let mut them = false;
    let mut viec: Option<Viec> = None;
    gc::the_tuy_bien(
        ui,
        |ui| {
            ui.label(RichText::new("Profile bóc tách").font(rh::dam(16.0)).color(rh::CHU));
            ui.label(RichText::new("mỗi profile: Đầu vào → Mô hình đọc → Đầu ra").font(rh::chu(13.0)).color(rh::CHU_PHU));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                them = hd::pill(ui, "Thêm profile", Some("pf_cong"), false, KieuPill::VienXanh, true, hop.is_none()).clicked();
            });
        },
        |ui| {
            if ch.ds_profile.is_empty() {
                hd::trong(ui, "Chưa có profile nào — bấm Thêm profile.");
                return;
            }
            // Ba cột chữ chia phần còn lại theo tỉ lệ 190 : 190 : 220 của prototype
            let con = (ui.available_width() - (20.0 + 32.0 + 180.0 + 150.0 + 56.0) - 7.0 * hd::KHE).max(360.0);
            let (w1, w2) = (con * 190.0 / 600.0, con * 190.0 / 600.0);
            let cot = [cot(20.0, true, ""), cot(32.0, true, ""), cot(180.0, false, "Tên"), cot(w1, false, "Đầu vào"), cot(w2, false, "Mô hình đọc"), cot_gian("Đầu ra"), cot(150.0, false, "Trạng thái"), cot(56.0, true, "Xoá")];
            hd::dau_cot(ui, &cot);
            for (i, p) in ch.ds_profile.clone().iter().enumerate() {
                let mac_dinh = ch.profile_mac_dinh == p.ma;
                let tat = false;
                let (n1, n2) = tom_tat_nguon(ch, p);
                let (m1, m2) = tom_tat_mo_hinh(ch, p);
                let (r1, r2) = tom_tat_dau_ra(ch, p);
                let tt = st.kiem.trang_thai(&p.ma);
                // Không còn cột Dùng (profile luôn dùng được): chỉ số cột từ 3 trở đi lùi một
                let lo = p.la_lo(&ch.ds_mo_hinh);
                hd::dong(ui, &cot, i == 0, |c, ui| match if c >= 3 { c + 1 } else { c } {
                    // ★ vàng = mặc định; xám = bấm để đặt làm mặc định (có hỏi lại)
                    0 => {
                        let mau = if mac_dinh { hd::MAU_SAO } else { rh::CHU_MO };
                        let (o, r) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), egui::Sense::click());
                        super::sao(ui.painter(), o.shrink(1.0), mau);
                        if mac_dinh {
                            r.on_hover_text("Profile mặc định");
                        } else if r.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Đặt làm profile mặc định").clicked() {
                            viec = Some(Viec::HoiMacDinh(p.ma.clone()));
                        }
                    }
                    // Bấm icon / tên = mở sửa
                    1 => {
                        // Gửi theo lô: đồng hồ thay icon (chậm hơn gọi trực tiếp)
                        if lo {
                            hd::o_icon_lo(ui);
                        } else {
                            hd::o_icon_xam(ui, "pf_bt");
                        }
                        if hd::bam_sua(ui, ui.min_rect(), ("pf_ic", &p.ma), "Sửa profile") {
                            viec = Some(Viec::Sua(p.ma.clone()));
                        }
                    }
                    2 => {
                        let r = hd::ten2(ui, &p.ten, if mac_dinh { "Chọn sẵn ở màn Bóc tách" } else { "" }, None, tat);
                        if hd::bam_sua(ui, r.rect, ("pf_ten", &p.ma), "Sửa profile") {
                            viec = Some(Viec::Sua(p.ma.clone()));
                        }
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
                    // Trạng thái: kết quả lần Kiểm tra gần nhất + link Kiểm tra (thử Nguồn → Mô hình → Lưu)
                    7 => {
                        ui.vertical(|ui| {
                            match tt {
                                TrangThai::ChuaTest => {
                                    hd::cham(ui, "Chưa test", None);
                                }
                                TrangThai::Dang => {
                                    hd::cham(ui, "Đang kiểm tra…", None);
                                }
                                TrangThai::SanSang => {
                                    hd::cham(ui, "Sẵn sàng", Some(true)).on_hover_text("Đọc được nguồn, gọi được mô hình, ghi được nơi lưu");
                                }
                                TrangThai::Loi(e) => {
                                    hd::cham(ui, "Lỗi", Some(false)).on_hover_text(e);
                                }
                            }
                            let dang = matches!(tt, TrangThai::Dang);
                            if !dang && hd::link(ui, "Kiểm tra").on_hover_text("Thử đọc nguồn, gọi mô hình và ghi nơi lưu").clicked() {
                                viec = Some(Viec::KiemTra(p.ma.clone()));
                            }
                        });
                    }
                    _ => {
                        if hd::nut_ic(ui, "pf_rac", "Xoá profile", true).clicked() {
                            viec = Some(Viec::HoiXoa(p.ma.clone()));
                        }
                    }
                });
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
        Some(Viec::HoiMacDinh(ma)) => st.hoi_mac_dinh = Some(ma),
        Some(Viec::KiemTra(ma)) => {
            if let Some(p) = ch.ds_profile.iter().find(|p| p.ma == ma).cloned() {
                st.kiem.chay(ui.ctx(), ch, &p, khoa);
            }
        }
        None => {}
    }
}

/// Hộp "Đặt … làm profile mặc định?" khi bấm ★ xám.
fn hoi_mac_dinh(ctx: &egui::Context, st: &mut TrangThaiDs, ch: &mut CauHinhBocTach) {
    let Some(ma) = st.hoi_mac_dinh.clone() else { return };
    let Some(p) = ch.ds_profile.iter().find(|p| p.ma == ma).cloned() else {
        st.hoi_mac_dinh = None;
        return;
    };
    let (mut dong, mut dat, mut huy) = (false, false, false);
    let ph = rh::hop(ctx, "bt_hoi_mac_dinh_profile", egui::vec2(460.0, 0.0), &format!("Đặt “{}” làm mặc định?", p.ten), &mut dong, |ui| {
        egui::Frame::new().inner_margin(egui::Margin { left: 24, right: 24, top: 0, bottom: 18 }).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.add(egui::Label::new(RichText::new("Profile mặc định được chọn sẵn ở màn Bóc tách.").font(rh::chu(13.5)).color(rh::CHU)).wrap());
        });
        rh::chan_hop(
            ui,
            |_| {},
            |ui| {
                if hd::pill(ui, "Đặt mặc định", None, false, KieuPill::Xanh, false, true).clicked() {
                    dat = true;
                }
                if hd::pill(ui, "Huỷ", None, false, KieuPill::Vien, false, true).clicked() {
                    huy = true;
                }
            },
        );
    });
    if dat {
        ch.profile_mac_dinh = ma;
        st.hoi_mac_dinh = None;
    } else if dong || huy || ph.should_close() {
        st.hoi_mac_dinh = None;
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
pub fn ve_nang_cao(ui: &mut egui::Ui, ch: &mut CauHinhBocTach, drive: &mut Option<crate::giao_dien::kho_dam_may::thu_muc_drive::HopDrive>) {
    use crate::giao_dien::kho_dam_may::thu_muc_drive as tmd;
    if let Some(h) = drive {
        if tmd::ve_hop(ui.ctx(), h, ch) {
            *drive = None;
        }
    }
    let phu = |ui: &mut egui::Ui, s: &str| {
        ui.label(RichText::new(s).font(rh::chu(13.0)).color(rh::CHU_PHU));
    };
    // Nhãn cột trái (giải thích dài để ở tooltip, không chiếm chỗ)
    let nhan = |ui: &mut egui::Ui, s: &str, tip: &str| {
        ui.label(RichText::new(s).font(rh::chu(13.5)).color(rh::CHU)).on_hover_text(tip);
    };
    let mut mo_drive = false;
    // Tên thư mục Drive kiểu cũ (chỉ thư mục cuối) → hỏi Drive đủ thư mục cha; trạng thái giữ trong bộ nhớ egui
    {
        type O = std::sync::Arc<std::sync::Mutex<crate::giao_dien::kho_dam_may::thu_muc_drive::LamDayDuong>>;
        let id = egui::Id::new("bt_lam_day_duong_drive");
        let o: O = ui.ctx().data_mut(|m| m.get_temp_mut_or_default::<O>(id).clone());
        if let Ok(mut l) = o.lock() {
            l.ve(ui.ctx(), &mut ch.drive_sheet);
        };
    }
    gc::the_tuy_bien(
        ui,
        |ui| {
            ui.label(RichText::new("Cấu hình mặc định").font(rh::dam(16.0)).color(rh::CHU));
            ui.label(RichText::new("áp cho mọi profile").font(rh::chu(13.0)).color(rh::CHU_PHU));
        },
        |ui| {
            hd::kieu_o(ui);
            let rong_duong = (ui.available_width() - RONG_NHAN_MAC_DINH - 240.0).clamp(240.0, 640.0);
            // Nút cao bằng ô nhập, dễ bấm
            let nut = |ui: &mut egui::Ui, chu: &str| ui.add(egui::Button::new(RichText::new(chu).font(rh::chu(13.5))).min_size(egui::vec2(84.0, 32.0))).clicked();
            egui::Grid::new("bt_cau_hinh_mac_dinh").num_columns(2).min_col_width(RONG_NHAN_MAC_DINH).spacing([20.0, 14.0]).show(ui, |ui| {
                nhan(ui, "Thư mục mặc định", "Nơi ghi file Excel khi profile không chọn thư mục riêng");
                ui.horizontal(|ui| {
                    // Ô nhập đủ đường dẫn, chữ canh trái; trống = ghi cạnh thư mục nguồn
                    ui.add_sized(egui::vec2(rong_duong, 32.0), hd::o_nhap(&mut ch.thu_muc_mac_dinh).hint_text("Cạnh thư mục nguồn"));
                    let tm = ch.thu_muc_mac_dinh.trim().to_string();
                    if nut(ui, "Chọn…") {
                        if let Some(p) = rfd::FileDialog::new().pick_folder() {
                            ch.thu_muc_mac_dinh = p.display().to_string();
                        }
                    }
                    if !tm.is_empty() && nut(ui, "Bỏ") {
                        ch.thu_muc_mac_dinh.clear();
                    }
                });
                ui.end_row();

                nhan(ui, "Thư mục Drive", "Google Sheet tạo mới mỗi lần chạy nằm trong thư mục này (chọn sau khi Đăng nhập Google)");
                ui.horizontal(|ui| {
                    let d = &ch.drive_sheet;
                    // Ô chỉ đọc hiện đủ đường dẫn (My Drive\… / Shared Drive\…), chữ canh trái, chép được; đổi qua nút Đặt / Sửa vì
                    // cần chọn kèm tài khoản. Chưa có tên đọc được thì hiện link.
                    let duong = if d.link.trim().is_empty() {
                        String::new()
                    } else if d.ten.trim().is_empty() {
                        d.link.trim().to_string()
                    } else {
                        crate::giao_dien::kho_dam_may::sheet::duong_drive_tu_ten(&d.ten)
                    };
                    let mut chu = duong.as_str();
                    let o = ui.add_sized(egui::vec2(rong_duong, 32.0), hd::o_nhap_chi_doc(&mut chu).hint_text("Chưa đặt"));
                    if !d.link.trim().is_empty() {
                        o.on_hover_text(d.link.trim());
                    }
                    if nut(ui, if d.link.trim().is_empty() { "Đặt…" } else { "Sửa…" }) {
                        mo_drive = true;
                    }
                });
                ui.end_row();

                nhan(ui, "Tên file Excel", "Ghép được {nguon}, {profile}, {ngay}. Profile nhiều nguồn luôn ghi <tên profile>_<ngày giờ>.xlsx");
                ui.horizontal(|ui| {
                    ui.add_sized(egui::vec2(168.0, 30.0), hd::o_nhap(&mut ch.mau_ten_excel).hint_text(crate::chung::cau_hinh::MAU_TEN_EXCEL_MAC_DINH));
                    phu(ui, ".xlsx");
                });
                ui.end_row();

                let n = &mut ch.nang_cao;
                nhan(ui, "Yêu cầu / phút", "Áp khi thêm mô hình vào profile; mỗi profile sửa riêng ở bước 2. 0 = không giới hạn");
                ui.horizontal(|ui| {
                    hd::o_so(ui, &mut n.yeu_cau_phut, YEU_CAU_PHUT_KHOANG, 70.0, "Yêu cầu / phút");
                    phu(ui, "mỗi mô hình");
                });
                ui.end_row();

                nhan(ui, "Chờ tối đa", "Thời gian chờ mô hình trả lời mỗi trang");
                ui.horizontal(|ui| {
                    hd::o_so(ui, &mut n.cho_s, CHO_KHOANG, 70.0, "Chờ tối đa (giây)");
                    phu(ui, "giây / trang");
                });
                ui.end_row();
            });
        },
    );
    if mo_drive {
        *drive = Some(tmd::HopDrive::moi(ui.ctx(), ch));
    }
}

/// Bề rộng cột nhãn của thẻ Cấu hình mặc định.
const RONG_NHAN_MAC_DINH: f32 = 150.0;
