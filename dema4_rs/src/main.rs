// Trên Windows chạy như ứng dụng cửa sổ (không bật cửa sổ đen console)
#![cfg_attr(windows, windows_subsystem = "windows")]

//! Đếm số trang A4 trong thư mục PDF.
//! - Không tham số: mở giao diện.
//! - `dema4_rs <thư mục>`: đếm không cần giao diện, ghi <thư mục>/<tên>_dem.txt và <tên>_dem_chitiet.txt.
//! - Thêm `--dpi` để kiểm tra DPI ảnh scan, `--kyso` để kiểm tra chữ ký số (mặc định tắt).
//! - `dema4_rs <thư mục> --khong-ghi`: chỉ đếm và in kết quả (không ghi file, không gửi thống kê), dùng để đo tốc độ.
//! - `dema4_rs --tach <thư mục pdf> [--nhan <index_and_blank.txt>] [--ra <thư mục cha>]`: tách văn bản theo nhãn,
//!   ghi `<cha>/<tên>_vanban/…` và `ketqua_tach.txt` trong thư mục dữ liệu làm dở của thư mục pdf (thư mục người dùng của app); chưa có nhãn thì phân tích tự động trước.

mod app;
mod chuc_nang;
mod chung;
mod dong_lenh;
mod giao_dien;

// Bí danh tạm trong lúc tái cấu trúc — giữ đường dẫn cũ `crate::<tên>` chạy được; gỡ ở bước cuối.
#[allow(unused_imports)]
pub(crate) use app::{self as gui, gan_day, gioi_thieu, logo_chuc_nang, phien as gui_phien, trang_chu, tro_giup};
#[allow(unused_imports)]
pub(crate) use chuc_nang::boc_tach::{gui as gui_boc_tach, loi as boc_tach};
#[allow(unused_imports)]
pub(crate) use chuc_nang::cau_hinh::gui as gui_cau_hinh;
#[allow(unused_imports)]
pub(crate) use chuc_nang::muc_luc::{gui as gui_muc_luc, loi as muc_luc};
#[allow(unused_imports)]
pub(crate) use chuc_nang::tach_van_ban::{gui as gui_tach, loi as tach_vb};
#[allow(unused_imports)]
pub(crate) use chuc_nang::xoa_ghim::{gui as gui_xoa_ghim, loi as xoa_ghim};
#[allow(unused_imports)]
pub(crate) use chung::pdf::dem as dem_pdf;
#[allow(unused_imports)]
pub(crate) use chung::{cau_hinh, ghi_file, license, phien_lam_viec, telegram, tram};
#[allow(unused_imports)]
pub(crate) use giao_dien::{hop_license, logo_sao_mai};

fn main() {
    match std::env::args().nth(1) {
        Some(thu_muc) => std::process::exit(dong_lenh::chay(&thu_muc)),
        None => {
            // Chỉ 1 cửa sổ app (1 tiến trình ghi kho dữ liệu)
            if !tach_vb::kho::giu_khoa_ung_dung() {
                rfd::MessageDialog::new().set_title("Sao Mai").set_description("Ứng dụng đang mở ở cửa sổ khác.").set_level(rfd::MessageLevel::Info).show();
                return;
            }
            // Dọn kho (bỏ bản ghi cũ đã bị thay) khi cần — ở luồng nền, không chậm lúc mở
            std::thread::spawn(|| {
                for kho in [tach_vb::kho::chung(), xoa_ghim::kho::chung()] {
                    let mut k = kho.lock().unwrap_or_else(|e| e.into_inner());
                    if k.nen_don() {
                        let _ = k.nen();
                    }
                }
            });
            if let Err(e) = gui::chay() {
                let chu = format!("Không mở được giao diện: {e}\n\nThử cập nhật driver card đồ hoạ, hoặc chạy với biến môi trường WGPU_BACKEND=gl.");
                eprintln!("{chu}");
                hop_loi_windows(&chu);
                std::process::exit(1);
            }
        }
    }
}

/// Lỗi mở giao diện: app cửa sổ trên Windows không có console nên `eprintln!` không ai thấy → hiện hộp thông báo.
#[cfg(windows)]
fn hop_loi_windows(chu: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};
    let w = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let (noi_dung, tieu_de) = (w(chu), w("dema4 – Sao Mai"));
    // SAFETY: 2 chuỗi UTF-16 kết thúc bằng 0, sống tới hết lời gọi; không có cửa sổ cha
    unsafe {
        MessageBoxW(std::ptr::null_mut(), noi_dung.as_ptr(), tieu_de.as_ptr(), MB_OK | MB_ICONERROR);
    }
}

#[cfg(not(windows))]
fn hop_loi_windows(_chu: &str) {}
