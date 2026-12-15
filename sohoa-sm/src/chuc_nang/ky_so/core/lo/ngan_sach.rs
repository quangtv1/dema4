//! Hạn mức dung lượng file ký đồng thời, để file lớn (hàng trăm MB tới vài GB) không làm hết RAM.
//!
//! Ký một file cần giữ cả file trong bộ nhớ cùng vài bản sao (bản sửa trang, bản đã ký, bản thêm dữ liệu kiểm tra dài
//! hạn), tức khoảng 3–4 lần dung lượng file. Các luồng ký song song chỉ nhận thêm file khi tổng dung lượng các file
//! đang ký chưa vượt hạn mức; file lớn hơn cả hạn mức vẫn được ký nhưng một mình. File nhỏ vẫn chạy đủ số luồng.

use std::sync::{Condvar, Mutex, PoisonError};
use std::time::Duration;

/// Hạn mức nhỏ nhất / lớn nhất (byte dung lượng file).
const TOI_THIEU: u64 = 256 * 1024 * 1024;
const TOI_DA: u64 = 4 * 1024 * 1024 * 1024;
/// Hạn mức = RAM máy / hệ số này (mỗi byte file tốn khoảng 3–4 byte RAM khi ký, chừa phần cho app và hệ điều hành).
const CHIA_RAM: u64 = 8;
/// Không đọc được RAM máy thì dùng hạn mức này.
const MAC_DINH: u64 = 1024 * 1024 * 1024;

pub struct NganSach {
    toi_da: u64,
    dang: Mutex<u64>,
    cv: Condvar,
}

/// Phần hạn mức đang giữ cho một file; trả lại khi bỏ.
pub struct PhanGiu<'a> {
    ns: &'a NganSach,
    n: u64,
}

impl Drop for PhanGiu<'_> {
    fn drop(&mut self) {
        let mut dang = self.ns.dang.lock().unwrap_or_else(PoisonError::into_inner);
        *dang = dang.saturating_sub(self.n);
        self.ns.cv.notify_all();
    }
}

impl NganSach {
    pub fn moi(toi_da: u64) -> Self {
        Self { toi_da: toi_da.max(1), dang: Mutex::new(0), cv: Condvar::new() }
    }

    /// Hạn mức theo RAM của máy.
    pub fn theo_may() -> Self {
        Self::moi(han_muc(ram_may()))
    }

    /// Chờ tới khi giữ được `n` byte. Khi chưa có file nào đang giữ thì luôn được (file lớn hơn hạn mức chạy một mình).
    /// `thoi`: trả `true` thì thôi chờ (lô dừng) và trả `None`.
    pub fn giu(&self, n: u64, thoi: &dyn Fn() -> bool) -> Option<PhanGiu<'_>> {
        let mut dang = self.dang.lock().unwrap_or_else(PoisonError::into_inner);
        while *dang > 0 && dang.saturating_add(n) > self.toi_da {
            if thoi() {
                return None;
            }
            dang = self.cv.wait_timeout(dang, Duration::from_millis(50)).unwrap_or_else(PoisonError::into_inner).0;
        }
        *dang += n;
        Some(PhanGiu { ns: self, n })
    }
}

/// Hạn mức từ dung lượng RAM (byte).
fn han_muc(ram: Option<u64>) -> u64 {
    ram.map_or(MAC_DINH, |r| (r / CHIA_RAM).clamp(TOI_THIEU, TOI_DA))
}

/// Dung lượng RAM của máy (byte).
#[cfg(target_os = "macos")]
#[allow(unsafe_code)]
fn ram_may() -> Option<u64> {
    use std::ffi::{c_char, c_int, c_void};
    extern "C" {
        fn sysctlbyname(name: *const c_char, oldp: *mut c_void, oldlenp: *mut usize, newp: *mut c_void, newlen: usize) -> c_int;
    }
    let mut ram: u64 = 0;
    let mut dai = std::mem::size_of::<u64>();
    // SAFETY: tên là chuỗi C kết thúc bằng 0; vùng nhận đủ 8 byte cho `hw.memsize` (uint64).
    let rc = unsafe { sysctlbyname(c"hw.memsize".as_ptr(), (&raw mut ram).cast(), &mut dai, std::ptr::null_mut(), 0) };
    (rc == 0 && ram > 0).then_some(ram)
}

#[cfg(windows)]
#[allow(unsafe_code)]
fn ram_may() -> Option<u64> {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    // SAFETY: cấu trúc khởi tạo toàn 0 và có `dwLength` đúng như API yêu cầu.
    let mut tt: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    tt.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
    let ok = unsafe { GlobalMemoryStatusEx(&mut tt) };
    (ok != 0 && tt.ullTotalPhys > 0).then_some(tt.ullTotalPhys)
}

#[cfg(not(any(target_os = "macos", windows)))]
fn ram_may() -> Option<u64> {
    let s = std::fs::read_to_string("/proc/meminfo").ok()?;
    let kb: u64 = s.lines().find(|l| l.starts_with("MemTotal:"))?.split_whitespace().nth(1)?.parse().ok()?;
    Some(kb * 1024)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};

    const MB: u64 = 1024 * 1024;

    #[test]
    fn han_muc_theo_ram_trong_khoang() {
        assert_eq!(han_muc(None), MAC_DINH);
        assert_eq!(han_muc(Some(16 * 1024 * MB)), 2 * 1024 * MB);
        assert_eq!(han_muc(Some(1024 * MB)), TOI_THIEU);
        assert_eq!(han_muc(Some(256 * 1024 * MB)), TOI_DA);
        assert!(ram_may().is_some_and(|r| r > 0));
    }

    #[test]
    fn file_lon_hon_han_muc_van_chay_mot_minh() {
        let ns = NganSach::moi(100 * MB);
        let lon = ns.giu(1024 * MB, &|| false).expect("chưa ai giữ thì được");
        // Đang có file lớn: file khác phải chờ; lô dừng thì thôi chờ.
        let dung = AtomicBool::new(true);
        assert!(ns.giu(MB, &|| dung.load(Ordering::SeqCst)).is_none());
        drop(lon);
        assert!(ns.giu(MB, &|| false).is_some());
    }

    #[test]
    fn file_nho_chay_cung_luc_trong_han_muc() {
        let ns = NganSach::moi(100 * MB);
        let a = ns.giu(40 * MB, &|| false).unwrap();
        let b = ns.giu(40 * MB, &|| false).unwrap();
        assert!(ns.giu(40 * MB, &|| true).is_none(), "vượt hạn mức thì chờ");
        drop((a, b));
        assert!(ns.giu(40 * MB, &|| false).is_some());
    }
}
