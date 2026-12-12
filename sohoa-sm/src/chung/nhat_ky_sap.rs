//! Nhật ký sập: ghi `crash.log` trong thư mục dữ liệu của app để người dùng gửi lại khi app tắt bất thường.
//!
//! - Panic (mọi luồng): ghi thông điệp, vị trí, tên luồng và backtrace.
//! - Windows: lỗi hệ thống không bắt được bằng panic (truy cập sai vùng nhớ, tràn ngăn xếp) → ghi mã lỗi.
//! - Hết RAM / `abort` không để lại dấu vết nào trong tiến trình, nên lúc mở app ghi file đánh dấu "đang chạy"
//!   (kèm việc đang làm, ví dụ Tách bao nhiêu hồ sơ) và xoá khi đóng bình thường; lần mở sau còn file này nghĩa là
//!   lần trước tắt ngang → ghi vào nhật ký.

use std::io::Write;
use std::path::PathBuf;

const TEN_NHAT_KY: &str = "crash.log";
const TEN_DANH_DAU: &str = "dang_chay.txt";
/// Nhật ký lớn hơn chừng này thì bắt đầu file mới (giữ 1 bản cũ `.1`).
const TOI_DA_BYTE: u64 = 1 << 20;

fn thu_muc() -> Option<PathBuf> {
    let d = crate::chung::cau_hinh::thu_muc_nguoi_dung()?;
    std::fs::create_dir_all(&d).ok()?;
    Some(d)
}

/// Đường dẫn `crash.log` (để chỉ cho người dùng).
pub fn duong_dan() -> Option<PathBuf> {
    thu_muc().map(|d| d.join(TEN_NHAT_KY))
}

fn luc() -> String {
    chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string()
}

/// Thêm 1 mục vào nhật ký (bỏ qua mọi lỗi ghi: nhật ký không được làm hỏng thêm).
pub fn ghi(noi_dung: &str) {
    let Some(f) = duong_dan() else { return };
    if std::fs::metadata(&f).is_ok_and(|m| m.len() > TOI_DA_BYTE) {
        let _ = std::fs::rename(&f, f.with_extension("log.1"));
    }
    if let Ok(mut t) = std::fs::OpenOptions::new().create(true).append(true).open(&f) {
        let _ = writeln!(t, "===== {} · sohoa-sm {} · {} =====\n{}\n", luc(), env!("CARGO_PKG_VERSION"), std::env::consts::OS, noi_dung.trim_end());
    }
}

/// Cài bắt panic + lỗi hệ thống (gọi đầu `main`).
pub fn cai_dat() {
    let cu = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let luong = std::thread::current().name().unwrap_or("không tên").to_string();
        let chu = info.payload().downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| info.payload().downcast_ref::<String>().cloned()).unwrap_or_else(|| "(không rõ)".into());
        let cho = info.location().map_or_else(String::new, |l| format!("{}:{}", l.file(), l.line()));
        ghi(&format!("PANIC ở luồng «{luong}»: {chu}\nVị trí: {cho}\n{}", std::backtrace::Backtrace::force_capture()));
        cu(info);
    }));
    #[cfg(windows)]
    loi_win::cai_bat_loi_he_thong();
}

fn danh_dau() -> Option<PathBuf> {
    thu_muc().map(|d| d.join(TEN_DANH_DAU))
}

/// Lúc mở giao diện: lần trước tắt ngang (còn file đánh dấu) → ghi nhật ký; rồi đánh dấu lần này đang chạy.
pub fn bat_dau_phien() {
    let Some(f) = danh_dau() else { return };
    if let Ok(cu) = std::fs::read_to_string(&f) {
        ghi(&format!("Lần chạy trước kết thúc bất thường (không đóng app bình thường: có thể hết RAM, lỗi thư viện PDF, hoặc bị tắt máy / tắt tiến trình).\n{}", cu.trim()));
    }
    let _ = std::fs::write(&f, format!("Bắt đầu: {} · bản {}\n", luc(), env!("CARGO_PKG_VERSION")));
}

/// Ghi việc đang làm vào file đánh dấu (để biết app tắt ngang lúc làm gì); `None` = xong việc.
pub fn dang_lam(viec: Option<&str>) {
    let Some(f) = danh_dau() else { return };
    let Ok(cu) = std::fs::read_to_string(&f) else { return };
    let dau = cu.lines().next().unwrap_or_default().to_string();
    let moi = match viec {
        Some(v) => format!("{dau}\nĐang: {v} (từ {})\n", luc()),
        None => format!("{dau}\n"),
    };
    let _ = std::fs::write(&f, moi);
}

/// Đóng app bình thường: bỏ đánh dấu.
pub fn ket_thuc_phien() {
    if let Some(f) = danh_dau() {
        let _ = std::fs::remove_file(f);
    }
}

#[cfg(windows)]
mod loi_win {
    use windows_sys::Win32::System::Diagnostics::Debug::{SetUnhandledExceptionFilter, EXCEPTION_POINTERS};

    /// Lỗi hệ thống chưa ai bắt (truy cập sai vùng nhớ trong thư viện C…): ghi mã lỗi rồi để Windows tắt app như cũ.
    unsafe extern "system" fn bat(p: *const EXCEPTION_POINTERS) -> i32 {
        // SAFETY: Windows truyền con trỏ hợp lệ (hoặc null) trong suốt lời gọi
        let (ma, dia_chi) = unsafe { p.as_ref().and_then(|e| e.ExceptionRecord.as_ref()).map_or((0, 0), |r| (r.ExceptionCode as u32, r.ExceptionAddress as usize)) };
        let ten = match ma {
            0xC000_0005 => "truy cập sai vùng nhớ (access violation)",
            0xC000_00FD => "tràn ngăn xếp (stack overflow)",
            0xC000_0017 => "hết bộ nhớ",
            _ => "lỗi hệ thống",
        };
        super::ghi(&format!("LỖI HỆ THỐNG: {ten} · mã 0x{ma:08X} · địa chỉ 0x{dia_chi:X}"));
        0 // EXCEPTION_CONTINUE_SEARCH: Windows xử lý tiếp (tắt app)
    }

    pub fn cai_bat_loi_he_thong() {
        // SAFETY: hàm bắt có chữ ký đúng, sống suốt tiến trình
        unsafe {
            SetUnhandledExceptionFilter(Some(bat));
        }
    }
}
