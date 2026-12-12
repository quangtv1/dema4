//! Cấu hình › Kho đám mây › Tài khoản Google: một dòng — tài khoản Google đăng nhập qua trình duyệt và thư mục Drive nơi
//! tạo Sheet mới mỗi lần chạy (chọn / đổi / đăng xuất trong hộp chọn thư mục). Kho không giữ danh sách Sheet: Sheet ghi vào
//! đâu chọn ở bước 3 của profile hoặc ở màn Bóc tách lúc chạy.

use std::collections::BTreeMap;

use eframe::egui::{self, RichText};

use crate::chung::cau_hinh::CauHinhBocTach;

/// Cột bảng Tài khoản Google: icon · tên · trạng thái · hành động.
pub(super) const COT_SHEET: [crate::giao_dien::hang_ds::Cot; 4] = {
    use crate::giao_dien::hang_ds as hd;
    [hd::cot(32.0, true, ""), hd::cot_gian("Tên"), hd::cot(200.0, false, "Trạng thái"), hd::cot(120.0, false, "Hành động")]
};

#[derive(Default)]
pub struct TrangThaiSheet {
    /// Hộp đặt thư mục Drive mặc định.
    drive: Option<super::thu_muc_drive::HopDrive>,
    /// (email, còn phiên trên máy) — nhớ để không đọc kho bí mật mỗi khung hình.
    phien: Option<(String, bool)>,
}

/// Thẻ "Tài khoản Google" trong Cấu hình › Kho đám mây: 1 dòng tài khoản + thư mục lưu Sheet; hành động Đăng nhập /
/// Chọn thư mục / Đổi thư mục mở hộp duyệt Drive (Đăng xuất ở trong hộp).
pub fn ve_the(ui: &mut egui::Ui, st: &mut TrangThaiSheet, ch: &mut CauHinhBocTach, _khoa: &mut BTreeMap<String, String>) {
    use crate::giao_dien::hang_ds as hd;
    use crate::giao_dien::rh;
    if let Some(hop) = &mut st.drive {
        if super::thu_muc_drive::ve_hop(ui.ctx(), hop, ch) {
            st.drive = None;
            st.phien = None;
        }
    }
    let mut mo_drive = false;
    let email_gg = ch.drive_sheet.email.trim().to_string();
    if st.phien.as_ref().is_none_or(|(e, _)| *e != email_gg) {
        let co = crate::chung::google_oauth::phien_da_luu(&email_gg).is_some();
        st.phien = Some((email_gg.clone(), co));
    }
    let con_phien = st.phien.as_ref().is_some_and(|(_, c)| *c);
    crate::chuc_nang::cau_hinh::gui::the_tuy_bien(
        ui,
        |ui| {
            ui.label(RichText::new("Tài khoản Google").font(rh::dam(16.0)).color(rh::CHU));
            ui.label(RichText::new("đăng nhập để ghi kết quả lên Google Sheet trong Drive của bạn").font(rh::chu(13.0)).color(rh::CHU_PHU));
        },
        |ui| {
            let cot = COT_SHEET;
            hd::dau_cot(ui, &cot);
            // Một dòng: tài khoản + thư mục Drive đang lưu Sheet; Đăng xuất nằm trong hộp chọn thư mục
            let d = &ch.drive_sheet;
            let thu_muc = (!d.link.trim().is_empty() && !d.email.trim().is_empty()).then(|| if d.ten.trim().is_empty() { "Thư mục Drive".to_string() } else { d.ten.trim().to_string() });
            hd::dong(ui, &cot, false, |c, ui| match c {
                0 => hd::o_icon_xam(ui, "pf_sheet"),
                1 => {
                    let ten = if email_gg.is_empty() { "Tài khoản Google: chưa đăng nhập".to_string() } else { format!("Tài khoản Google: {email_gg}") };
                    let phu = match (&thu_muc, email_gg.is_empty(), con_phien) {
                        (_, true, _) => "Đăng nhập qua trình duyệt rồi chọn thư mục lưu Google Sheet kết quả".to_string(),
                        (_, false, false) => "Đã đăng xuất hoặc phiên hết hạn — đăng nhập lại".to_string(),
                        (Some(t), false, true) => format!("Lưu Sheet tại: {t}"),
                        (None, false, true) => "Chưa chọn thư mục lưu Sheet".to_string(),
                    };
                    let r = hd::ten2(ui, &ten, &phu, None, false);
                    if let Some(t) = &thu_muc {
                        r.on_hover_text(format!("Lưu Sheet tại: {t}\n{}", d.link.trim()));
                    }
                }
                2 => {
                    match (email_gg.is_empty(), con_phien, thu_muc.is_some()) {
                        (true, _, _) => hd::cham(ui, "Chưa đăng nhập", None),
                        (false, false, _) => hd::cham(ui, "Cần đăng nhập lại", Some(false)),
                        (false, true, true) => hd::cham(ui, "Sẵn sàng", Some(true)),
                        (false, true, false) => hd::cham(ui, "Chưa chọn thư mục", None),
                    };
                }
                _ => {
                    let chu = if !con_phien { "Đăng nhập" } else if thu_muc.is_some() { "Đổi thư mục" } else { "Chọn thư mục" };
                    if hd::link(ui, chu).clicked() {
                        mo_drive = true;
                    }
                }
            });
            ui.add_space(4.0);
        },
    );
    if mo_drive {
        st.drive = Some(super::thu_muc_drive::HopDrive::moi(ui.ctx(), ch));
    }
}
