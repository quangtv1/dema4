//! Lõi dùng chung giữa các chức năng: PDF, lưu trữ, cấu hình, license, trạm thống kê — không dùng egui.

#[allow(dead_code)] // nối dần vào màn Đếm / Tách
pub(crate) mod cau_hinh;
pub(crate) mod du_lieu_an;
pub(crate) mod duong_dan;
pub(crate) mod duyet_thu_muc;
pub(crate) mod ghi_file;
#[allow(dead_code)] // giữ như lúc còn trong tach_van_ban::loi (allow cấp module ở đó)
pub(crate) mod kho;
pub(crate) mod license;
#[allow(dead_code)] // giữ như lúc còn trong tach_van_ban::loi (allow cấp module ở đó)
pub(crate) mod moc_sua;
pub(crate) mod pdf;
pub(crate) mod phien_lam_viec;
pub(crate) mod telegram;
#[cfg(test)]
pub(crate) mod thu_nghiem;
pub(crate) mod tram;
