//! Ký trên Windows: kho chứng thư, CNG / CAPI, chuỗi CA, DPAPI. `ffi_*` là nơi duy nhất được dùng `unsafe`.

pub(crate) mod chuoi;
pub(crate) mod driver;
#[allow(unsafe_code)]
pub(crate) mod ffi_chuoi;
#[allow(unsafe_code)]
pub(crate) mod ffi_dpapi;
#[allow(unsafe_code)]
pub(crate) mod ffi_kho;
#[allow(unsafe_code)]
pub(crate) mod ffi_registry;
pub(crate) mod kho;
pub(crate) mod pin_dpapi;
