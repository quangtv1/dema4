//! Lõi mật mã: chứng thư, khoá, CMS, dấu thời gian, xác minh, CA tin cậy, chuỗi CA; phần theo hệ điều hành ở `win` / `mac`.

pub(crate) mod chung_thu;
pub(crate) mod chuoi;
pub(crate) mod cms;
pub(crate) mod khoa;
pub(crate) mod ltv;
pub(crate) mod tin_cay;
pub(crate) mod tsa;
pub(crate) mod xac_minh;

#[cfg(target_os = "macos")]
pub(crate) mod mac;
#[cfg(test)]
pub(crate) mod thu_pki;
#[cfg(windows)]
pub(crate) mod win;
