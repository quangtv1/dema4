//! Cấu hình › Kho đám mây › Tài khoản Google: khoá service account (đọc email để chia sẻ Sheet / thư mục) và thư mục
//! Drive mặc định nơi tạo Sheet mới mỗi lần chạy. Kho không giữ danh sách Sheet: Sheet ghi vào đâu chọn ở bước 3 của
//! profile hoặc ở màn Bóc tách lúc chạy (Sheet cũ trong Kho tự chuyển vào profile khi nạp cấu hình).

use std::collections::BTreeMap;

use eframe::egui::{self, RichText};

use crate::chung::cau_hinh::CauHinhBocTach;

/// Cột bảng Tài khoản Google: icon · tên · trạng thái · hành động.
pub(super) const COT_SHEET: [crate::giao_dien::hang_ds::Cot; 4] = {
    use crate::giao_dien::hang_ds as hd;
    [hd::cot(32.0, true, ""), hd::cot_gian("Tên"), hd::cot(200.0, false, "Trạng thái"), hd::cot(100.0, false, "Hành động")]
};

#[derive(Default)]
pub struct TrangThaiSheet {
    /// Hộp đặt thư mục Drive mặc định.
    drive: Option<super::thu_muc_drive::HopDrive>,
}

/// Thẻ "Tài khoản Google" trong Cấu hình › Kho đám mây: khoá service account (email, Chép email, Đổi khoá) và thư mục Drive
/// mặc định. Không có danh sách Sheet: Sheet ghi vào đâu chọn ở bước 3 của profile / màn Bóc tách lúc chạy.
pub fn ve_the(ui: &mut egui::Ui, st: &mut TrangThaiSheet, ch: &mut CauHinhBocTach, _khoa: &mut BTreeMap<String, String>) {
    use crate::giao_dien::hang_ds as hd;
    use crate::giao_dien::rh;
    if let Some(hop) = &mut st.drive {
        if super::thu_muc_drive::ve_hop(ui.ctx(), hop, ch) {
            st.drive = None;
        }
    }
    let mut mo_drive = false;
    crate::chuc_nang::cau_hinh::gui::the_tuy_bien(
        ui,
        |ui| {
            ui.label(RichText::new("Tài khoản Google").font(rh::dam(16.0)).color(rh::CHU));
            ui.label(RichText::new("ghi kết quả lên Google Sheet bằng service account").font(rh::chu(13.0)).color(rh::CHU_PHU));
        },
        |ui| {
            let cot = COT_SHEET;
            hd::dau_cot(ui, &cot);
            // Khoá service account dùng chung cho mọi lần ghi Sheet (tạo mới / chỉ định)
            // Chưa chọn riêng thì lúc ghi app dùng khoá service account đang có ở chỗ khác (mô hình JSON…) — hiện đúng khoá đó
            let file = Some(ch.drive_sheet.file_khoa.trim().to_string()).filter(|f| !f.is_empty()).or_else(|| ch.khoa_sa_co_san()).unwrap_or_default();
            let email = crate::chuc_nang::boc_tach::gui::cau_hinh::email_service_account(&file);
            let mut chon_khoa = false;
            hd::dong(ui, &cot, false, |c, ui| match c {
                0 => hd::o_icon_xam(ui, "pf_kho"),
                1 => {
                    let ten = std::path::Path::new(&file).file_name().map_or_else(|| "chưa chọn file khoá".to_string(), |t| t.to_string_lossy().into_owned());
                    let r = hd::ten2(ui, &format!("Khoá service account: {ten}"), email.as_deref().unwrap_or("Chọn file khoá JSON để ghi Google Sheet"), None, false);
                    if hd::bam_sua(ui, r.rect, "tk_google_khoa", "Chọn / đổi file khoá") {
                        chon_khoa = true;
                    }
                }
                2 => {
                    match (&email, file.is_empty()) {
                        (Some(_), _) => hd::cham(ui, "Sẵn sàng", Some(true)),
                        (None, true) => hd::cham(ui, "Chưa có khoá", None),
                        (None, false) => hd::cham(ui, "Khoá không đọc được", Some(false)),
                    };
                }
                _ => {
                    if let Some(e) = &email {
                        if hd::link(ui, "Chép email").on_hover_text(format!("{e}\nChia sẻ Sheet / thư mục Drive cho email này")).clicked() {
                            ui.ctx().copy_text(e.clone());
                        }
                    } else if hd::link(ui, "Chọn khoá").clicked() {
                        chon_khoa = true;
                    }
                }
            });
            if chon_khoa {
                if let Some(p) = rfd::FileDialog::new().add_filter("Khoá JSON", &["json"]).pick_file() {
                    ch.drive_sheet.file_khoa = p.display().to_string();
                }
            }
            // Thư mục Drive mặc định của máy này: Sheet tạo mới mỗi lần chạy nằm ở đây
            mo_drive = super::thu_muc_drive::dong_the(ui, ch);
            ui.add_space(4.0);
        },
    );
    if mo_drive {
        st.drive = Some(super::thu_muc_drive::HopDrive::moi(ch));
    }
}
