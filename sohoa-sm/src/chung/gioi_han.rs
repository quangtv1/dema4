//! Giới hạn bộ nhớ ảnh của các trang nghiêng đang xử lý cùng lúc trên **cả pool** (mọi file chạy song song).
//!
//! Trang nghiêng giữ cùng lúc ảnh gốc, ảnh đã xoay 90° và ảnh đã nghiêng (A4 600 dpi ~ 100 MB mỗi ảnh). Hạ cỡ lô trong
//! 1 file không đổi đỉnh RAM khi nhiều file chạy song song (số trang đang vẽ vẫn bằng số luồng), nên mỗi trang xin
//! phần bộ nhớ ước tính trước khi vẽ và đợi khi tổng đang dùng vượt ngân sách. Mỗi luồng chỉ giữ 1 phần nên không
//! khoá chéo; trang quá lớn so với cả ngân sách vẫn chạy khi không còn trang nghiêng nào khác.

use std::sync::{Condvar, Mutex, OnceLock};

/// Ngân sách mặc định khi không đọc được RAM của máy (byte).
const NGAN_SACH_MAC_DINH: u64 = 1536 << 20;
/// Cận dưới / trên của ngân sách (byte).
const NGAN_SACH_TOI_THIEU: u64 = 512 << 20;
const NGAN_SACH_TOI_DA: u64 = 4096 << 20;
/// Số ảnh cỡ trang giữ cùng lúc khi 1 trang nghiêng (gốc + xoay 90° + nghiêng).
const SO_ANH_MOI_TRANG: u64 = 3;

/// Bộ đếm byte đang giữ, có đợi.
pub struct GioiHan {
    toi_da: u64,
    dang_dung: Mutex<u64>,
    cho: Condvar,
}

/// Phần bộ nhớ đã xin; trả lại khi bỏ.
pub struct Phan<'a> {
    gioi_han: &'a GioiHan,
    byte: u64,
}

impl GioiHan {
    pub fn moi(toi_da: u64) -> Self {
        GioiHan { toi_da, dang_dung: Mutex::new(0), cho: Condvar::new() }
    }

    /// Xin `byte` byte: đợi tới khi tổng đang dùng + `byte` không vượt ngân sách. Không còn ai giữ thì cho qua dù
    /// `byte` lớn hơn cả ngân sách (không thì trang lớn không bao giờ chạy được).
    pub fn xin(&self, byte: u64) -> Phan<'_> {
        let mut dung = self.dang_dung.lock().unwrap_or_else(|e| e.into_inner());
        while *dung > 0 && dung.saturating_add(byte) > self.toi_da {
            dung = self.cho.wait(dung).unwrap_or_else(|e| e.into_inner());
        }
        *dung = dung.saturating_add(byte);
        Phan { gioi_han: self, byte }
    }

    /// Số byte đang giữ.
    #[cfg(test)]
    pub fn dang_dung(&self) -> u64 {
        *self.dang_dung.lock().unwrap_or_else(|e| e.into_inner())
    }
}

impl Drop for Phan<'_> {
    fn drop(&mut self) {
        let mut dung = self.gioi_han.dang_dung.lock().unwrap_or_else(|e| e.into_inner());
        *dung = dung.saturating_sub(self.byte);
        self.gioi_han.cho.notify_all();
    }
}

/// Bộ nhớ ước tính 1 trang nghiêng cần khi vẽ ảnh `rong × cao` điểm ảnh (RGB).
pub fn byte_trang_nghieng(rong: usize, cao: usize) -> u64 {
    (rong as u64).saturating_mul(cao as u64).saturating_mul(3).saturating_mul(SO_ANH_MOI_TRANG)
}

/// Ngân sách theo RAM: 1/3 RAM còn dùng được (Linux: `MemAvailable`; Windows: RAM trống; macOS: tổng RAM), kẹp trong khoảng
/// [`NGAN_SACH_TOI_THIEU`, `NGAN_SACH_TOI_DA`]; không đọc được thì `NGAN_SACH_MAC_DINH`.
pub fn ngan_sach() -> u64 {
    ram_kha_dung().map_or(NGAN_SACH_MAC_DINH, |b| (b / 3).clamp(NGAN_SACH_TOI_THIEU, NGAN_SACH_TOI_DA))
}

#[cfg(target_os = "linux")]
fn ram_kha_dung() -> Option<u64> {
    let ds = std::fs::read_to_string("/proc/meminfo").ok()?;
    let kb: u64 = ds.lines().find_map(|l| l.strip_prefix("MemAvailable:"))?.trim().trim_end_matches("kB").trim().parse().ok()?;
    Some(kb * 1024)
}

#[cfg(target_os = "macos")]
fn ram_kha_dung() -> Option<u64> {
    let ra = std::process::Command::new("sysctl").args(["-n", "hw.memsize"]).output().ok()?;
    String::from_utf8(ra.stdout).ok()?.trim().parse().ok()
}

/// Windows: RAM vật lý còn trống lúc gọi (`GlobalMemoryStatusEx`).
#[cfg(windows)]
fn ram_kha_dung() -> Option<u64> {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    // SAFETY: cấu trúc khởi tạo 0 với dwLength đúng cỡ, sống tới hết lời gọi
    unsafe {
        let mut m: MEMORYSTATUSEX = std::mem::zeroed();
        m.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
        (GlobalMemoryStatusEx(&mut m) != 0).then_some(m.ullAvailPhys)
    }
}

#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
fn ram_kha_dung() -> Option<u64> {
    None
}

/// Bộ giới hạn dùng chung của mọi lượt xuất trong tiến trình.
pub fn toan_cuc() -> &'static GioiHan {
    static GH: OnceLock<GioiHan> = OnceLock::new();
    GH.get_or_init(|| GioiHan::moi(ngan_sach()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::Duration;

    #[test]
    fn trong_ngan_sach_khong_doi_va_tra_lai_khi_bo() {
        let gh = GioiHan::moi(100);
        let (a, b) = (gh.xin(60), gh.xin(40));
        assert_eq!(gh.dang_dung(), 100);
        drop(a);
        assert_eq!(gh.dang_dung(), 40);
        drop(b);
        assert_eq!(gh.dang_dung(), 0);
    }

    #[test]
    fn vuot_ngan_sach_phai_doi_den_khi_co_phan_duoc_tra() {
        let gh = std::sync::Arc::new(GioiHan::moi(100));
        let giu = gh.xin(70);
        let da_qua = std::sync::Arc::new(AtomicU64::new(0));
        let (gh2, qua2) = (gh.clone(), da_qua.clone());
        let t = std::thread::spawn(move || {
            let _p = gh2.xin(50);
            qua2.store(1, Ordering::SeqCst);
        });
        std::thread::sleep(Duration::from_millis(150));
        assert_eq!(da_qua.load(Ordering::SeqCst), 0, "70 + 50 > 100: phải đợi");
        drop(giu);
        t.join().unwrap();
        assert_eq!(da_qua.load(Ordering::SeqCst), 1);
        assert_eq!(gh.dang_dung(), 0);
    }

    #[test]
    fn phan_lon_hon_ca_ngan_sach_van_chay_khi_khong_ai_giu() {
        let gh = GioiHan::moi(100);
        let p = gh.xin(500);
        assert_eq!(gh.dang_dung(), 500);
        drop(p);
        assert_eq!(gh.dang_dung(), 0);
    }

    /// Nhiều luồng cùng xin: tổng đang giữ không bao giờ vượt ngân sách (mỗi phần nhỏ hơn ngân sách).
    #[test]
    fn nhieu_luong_khong_bao_gio_vuot_ngan_sach() {
        let gh = std::sync::Arc::new(GioiHan::moi(100));
        let cao_nhat = std::sync::Arc::new(AtomicU64::new(0));
        let hang: Vec<_> = (0..12)
            .map(|i| {
                let (gh, cao) = (gh.clone(), cao_nhat.clone());
                std::thread::spawn(move || {
                    for _ in 0..20 {
                        let _p = gh.xin(30 + (i % 3) * 10);
                        cao.fetch_max(gh.dang_dung(), Ordering::SeqCst);
                        std::thread::sleep(Duration::from_micros(200));
                    }
                })
            })
            .collect();
        for t in hang {
            t.join().unwrap();
        }
        assert!(cao_nhat.load(Ordering::SeqCst) <= 100, "đỉnh {}", cao_nhat.load(Ordering::SeqCst));
        assert_eq!(gh.dang_dung(), 0);
    }

    #[test]
    fn uoc_tinh_va_ngan_sach_nam_trong_khoang() {
        // A4 600 dpi ≈ 4960 × 7016 điểm ảnh: 3 ảnh RGB ~ 313 MB
        let b = byte_trang_nghieng(4960, 7016);
        assert!((300_000_000..330_000_000).contains(&b), "{b}");
        let n = ngan_sach();
        assert!((NGAN_SACH_TOI_THIEU..=NGAN_SACH_TOI_DA).contains(&n), "{n}");
        assert!(std::ptr::eq(toan_cuc(), toan_cuc()));
    }
}
