//! Lõi dùng chung giữa các chức năng: PDF, lưu trữ, cấu hình, license, trạm thống kê — không dùng egui.

pub(crate) mod cau_hinh;
pub(crate) mod chan_panic;
pub(crate) mod chuyen_khoa;
pub(crate) mod du_lieu_an;
pub(crate) mod duong_dan;
pub(crate) mod duyet_thu_muc;
pub(crate) mod ghi_file;
#[cfg(windows)]
#[allow(unsafe_code)]
pub(crate) mod ffi_dpapi;
pub(crate) mod gioi_han;
pub(crate) mod khoa_cache;
pub(crate) mod google_drive;
pub(crate) mod google_oauth;
pub(crate) mod kho;
pub(crate) mod license;
pub(crate) mod luu_tru_s3;
pub(crate) mod may_tinh;
pub(crate) mod moc_sua;
pub(crate) mod pdf;
pub(crate) mod phan_tich;
pub(crate) mod tai_mo_hinh;
pub(crate) mod telegram;
#[cfg(test)]
pub(crate) mod thu_nghiem;
pub(crate) mod nhip;
pub(crate) mod nhat_ky_sap;
pub(crate) mod tram;
