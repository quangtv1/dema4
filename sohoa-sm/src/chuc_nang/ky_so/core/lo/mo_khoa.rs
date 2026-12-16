//! Mở khoá ký và luồng mã PIN trước khi chạy lô, và bộ bọc khoá có hạn chờ cho lệnh ký.
//!
//! Luồng PIN (không bao giờ ghi PIN ra log / cấu hình / thông báo):
//! 1. Có PIN đã lưu: mở khoá + ký thử; PIN sai hoặc token khoá thì xoá PIN đã lưu và báo lỗi, không tự thử lại.
//! 2. Không có mà app cần PIN (macOS, hoặc Windows khi bật "Nhớ"): hỏi PIN → mở khoá → ký thử → nếu bật "Nhớ" và
//!    ký thử đạt thì mới lưu.
//! 3. Windows không bật "Nhớ": middleware của token tự hỏi PIN.
//!
//! Ký thử chạy ở đây, trước khi lô lấy lượt license, nên PIN sai hay token không dùng được thì không tốn lượt.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex, PoisonError, RwLock};
use std::time::Duration;

use zeroize::Zeroizing;

use crate::chuc_nang::ky_so::core::loi_ky::{ErrorCode, LoiKy, Result};
use crate::chuc_nang::ky_so::core::mat_ma::chung_thu::Cert;
use crate::chuc_nang::ky_so::core::mat_ma::khoa::SigAlg;
use crate::chuc_nang::ky_so::core::nguon_khoa::{CachNhapPin, NguonKhoa, SigningKey};
use crate::chuc_nang::ky_so::core::pin::{check_pin, sau_loi_pin_da_luu, KhoPin};

/// Hỏi người dùng nhập PIN; `None` là người dùng huỷ.
pub type HoiPin<'a> = &'a dyn Fn() -> Option<Zeroizing<String>>;

pub struct YeuCauMoKhoa<'a> {
    pub nguon: &'a dyn NguonKhoa,
    pub kho_pin: &'a dyn KhoPin,
    pub thumbprint: &'a str,
    /// Ô "Nhớ mã PIN".
    pub nho_pin: bool,
    pub hoi_pin: HoiPin<'a>,
}

pub struct KhoaDaMo {
    pub khoa: Arc<dyn SigningKey>,
    /// Lưu ý không chặn việc ký (ví dụ không lưu được PIN).
    pub canh_bao: Option<String>,
}

fn mo_va_thu(nguon: &dyn NguonKhoa, thumbprint: &str, pin: Option<&Zeroizing<String>>) -> Result<Arc<dyn SigningKey>> {
    let khoa = nguon.mo(thumbprint, pin)?;
    nguon.kiem_tra_truoc(khoa.as_ref())?;
    Ok(Arc::from(khoa))
}

pub fn mo_khoa(y: &YeuCauMoKhoa) -> Result<KhoaDaMo> {
    let ok = |khoa, canh_bao| Ok(KhoaDaMo { khoa, canh_bao });
    if let Some(pin) = y.kho_pin.doc(y.thumbprint) {
        return match mo_va_thu(y.nguon, y.thumbprint, Some(&pin)) {
            Ok(khoa) => ok(khoa, None),
            Err(e) => Err(sau_loi_pin_da_luu(y.kho_pin, y.thumbprint, e)),
        };
    }
    let app_hoi = y.nguon.cach_nhap_pin(y.thumbprint) == CachNhapPin::App || y.nho_pin;
    if !app_hoi {
        return ok(mo_va_thu(y.nguon, y.thumbprint, None)?, None);
    }
    let pin = (y.hoi_pin)().ok_or_else(|| LoiKy::new(ErrorCode::SignFailed, "Chưa nhập mã PIN nên không ký được."))?;
    check_pin(&pin)?;
    let khoa = mo_va_thu(y.nguon, y.thumbprint, Some(&pin))?;
    let canh_bao = if y.nho_pin {
        y.kho_pin.luu(y.thumbprint, &pin).err().map(|e| format!("Không lưu được mã PIN: {}", e.message))
    } else {
        None
    };
    ok(khoa, canh_bao)
}

/// Khoá dùng trong lô: lệnh ký chạy tuần tự (token chỉ nhận một lệnh một lúc) và có hạn chờ, quá hạn thì báo lỗi
/// thay vì treo lô. Sau khi quá hạn khoá bị đánh dấu treo: các lệnh sau báo lỗi ngay cho tới khi thay khoá.
pub struct KhoaCoHan {
    hien_tai: RwLock<Arc<dyn SigningKey>>,
    cert: Cert,
    thuat_toan: SigAlg,
    ten: String,
    tuan_tu: Mutex<()>,
    treo: AtomicBool,
    han: Duration,
    /// Thời gian từng lệnh ký trên token (không gồm lúc chờ tới lượt).
    dem: crate::chuc_nang::ky_so::core::mat_ma::tsa::DemGio,
}

impl KhoaCoHan {
    pub fn moi(khoa: Arc<dyn SigningKey>, han: Duration) -> Self {
        Self {
            cert: khoa.certificate().clone(),
            thuat_toan: khoa.algorithm(),
            ten: khoa.provider(),
            hien_tai: RwLock::new(khoa),
            tuan_tu: Mutex::new(()),
            treo: AtomicBool::new(false),
            han,
            dem: Default::default(),
        }
    }

    /// Số đo các lệnh ký trên token trong lô.
    pub fn so_do(&self) -> crate::chuc_nang::ky_so::core::mat_ma::tsa::SoDo {
        self.dem.doc()
    }

    /// Thay khoá (sau khi cắm lại token) và xoá dấu treo.
    pub fn thay(&self, khoa: Arc<dyn SigningKey>) {
        *self.hien_tai.write().unwrap_or_else(PoisonError::into_inner) = khoa;
        self.treo.store(false, Ordering::SeqCst);
    }

    fn loi_het_han(&self) -> LoiKy {
        LoiKy::new(
            ErrorCode::SignTimeout,
            format!("Token không trả lời sau {} giây. Kiểm tra token và phần mềm của token rồi ký lại.", self.han.as_secs().max(1)),
        )
    }
}

impl SigningKey for KhoaCoHan {
    fn certificate(&self) -> &Cert {
        &self.cert
    }

    fn algorithm(&self) -> SigAlg {
        self.thuat_toan
    }

    fn sign_digest(&self, digest: &[u8; 32]) -> Result<Vec<u8>> {
        let _luot = self.tuan_tu.lock().unwrap_or_else(PoisonError::into_inner);
        if self.treo.load(Ordering::SeqCst) {
            return Err(self.loi_het_han());
        }
        let khoa = self.hien_tai.read().unwrap_or_else(PoisonError::into_inner).clone();
        let (gui, nhan) = mpsc::channel();
        let d = *digest;
        // Luồng riêng để quá hạn thì bỏ rơi lệnh đang treo (middleware không trả lời) mà không treo lô.
        std::thread::spawn(move || {
            let _ = gui.send(khoa.sign_digest(&d));
        });
        let tu = std::time::Instant::now();
        let kq = nhan.recv_timeout(self.han);
        self.dem.ghi(tu.elapsed());
        match kq {
            Ok(kq) => kq,
            Err(mpsc::RecvTimeoutError::Timeout) => {
                self.treo.store(true, Ordering::SeqCst);
                Err(self.loi_het_han())
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                Err(LoiKy::new(ErrorCode::SignFailed, "Lệnh ký trên token bị ngắt giữa chừng."))
            }
        }
    }

    fn provider(&self) -> String {
        self.ten.clone()
    }
}
