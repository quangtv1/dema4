// Trên Windows chạy như ứng dụng cửa sổ (không bật cửa sổ đen console)
#![cfg_attr(windows, windows_subsystem = "windows")]

//! Đếm số trang A4 trong thư mục PDF.
//! - Không tham số: mở giao diện.
//! - `sohoa-sm <thư mục>`: đếm không cần giao diện, ghi <thư mục>/<tên>_dem.txt và <tên>_dem_chitiet.txt.
//! - Thêm `--dpi` để kiểm tra DPI ảnh scan, `--kyso` để kiểm tra chữ ký số (mặc định tắt).
//! - `sohoa-sm <thư mục> --khong-ghi`: chỉ đếm và in kết quả (không ghi file, không gửi thống kê), dùng để đo tốc độ.
//! - `sohoa-sm --tach <thư mục pdf> [--nhan <index_and_blank.txt>] [--ra <thư mục cha>]`: tách văn bản theo nhãn,
//!   ghi `<cha>/<tên>_vanban/…` và `ketqua_tach.txt` trong thư mục dữ liệu làm dở của thư mục pdf (thư mục người dùng của app); chưa có nhãn thì phân tích tự động trước.
//!   Thứ tự trang đã đổi (kéo thả / đảo ngược): lấy từ kho; với `--nhan` thì đọc `thu_tu_trang.txt` cạnh file nhãn.

mod app;
mod chuc_nang;
mod chung;
mod dong_lenh;
mod giao_dien;
#[cfg(test)]
mod kiem_thu_hieu_nang_tach;
#[cfg(test)]
mod kiem_tang;
#[cfg(test)]
mod kiem_thu_doc_hai;
#[cfg(test)]
mod kiem_thu_lo_lon;
#[cfg(test)]
mod kiem_thu_tai;

fn main() {
    chung::nhat_ky_sap::cai_dat();
    match std::env::args().nth(1) {
        // Tiến trình con của Scan Canon: không giữ khoá ứng dụng, không mở kho / license / giao diện
        Some(co) if co == chuc_nang::scan_canon::core::twain::CO_QUET_TWAIN => {
            let doi_so: Vec<String> = std::env::args().skip(2).collect();
            std::process::exit(chuc_nang::scan_canon::core::twain::tien_trinh_con::chay(&doi_so))
        }
        Some(co) if co == chuc_nang::scan_canon::core::gia::CO_QUET_GIA && chuc_nang::scan_canon::core::gia::la_tien_trinh_con() => std::process::exit(chuc_nang::scan_canon::core::gia::chay_dong_lenh()),
        // Mở app với máy quét giả để thử giao diện Scan Canon không cần phần cứng
        Some(co) if co == chuc_nang::scan_canon::core::gia::CO_QUET_GIA => {
            let doi_so: Vec<String> = std::env::args().skip(2).collect();
            chuc_nang::scan_canon::core::gia::bat_demo(&doi_so);
            chay_giao_dien();
        }
        Some(thu_muc) => std::process::exit(dong_lenh::chay(&thu_muc)),
        None => chay_giao_dien(),
    }
}

fn chay_giao_dien() {
    // Chỉ 1 cửa sổ app (1 tiến trình ghi kho dữ liệu)
    if !chung::kho::giu_khoa_ung_dung() {
        rfd::MessageDialog::new().set_title("Sao Mai").set_description("Ứng dụng đang mở ở cửa sổ khác.").set_level(rfd::MessageLevel::Info).show();
        return;
    }
    chung::nhat_ky_sap::bat_dau_phien();
    // Dọn kho (bỏ bản ghi cũ đã bị thay) khi cần — ở luồng nền, không chậm lúc mở
    std::thread::spawn(|| {
        for kho in [chung::kho::chung(), chuc_nang::xoa_ghim::core::kho::chung()] {
            let mut k = kho.lock().unwrap_or_else(|e| e.into_inner());
            if k.nen_don() {
                let _ = k.nen();
            }
        }
    });
    if let Err(e) = app::chay() {
        let chu = format!("Không mở được giao diện: {e}\n\nThử cập nhật driver card đồ hoạ, hoặc chạy với biến môi trường WGPU_BACKEND=gl.");
        eprintln!("{chu}");
        hop_loi_windows(&chu);
        std::process::exit(1);
    }
}

/// Lỗi mở giao diện: app cửa sổ trên Windows không có console nên `eprintln!` không ai thấy → hiện hộp thông báo.
#[cfg(windows)]
fn hop_loi_windows(chu: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};
    let w = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let (noi_dung, tieu_de) = (w(chu), w("sohoa-sm – Sao Mai"));
    // SAFETY: 2 chuỗi UTF-16 kết thúc bằng 0, sống tới hết lời gọi; không có cửa sổ cha
    unsafe {
        MessageBoxW(std::ptr::null_mut(), noi_dung.as_ptr(), tieu_de.as_ptr(), MB_OK | MB_ICONERROR);
    }
}

#[cfg(not(windows))]
fn hop_loi_windows(_chu: &str) {}
