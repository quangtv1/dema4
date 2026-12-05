//! Phần xử lý của Scan Canon (không dùng egui).

// Máy khách S3, cấu hình đích và kho bí mật nay nằm ở phần dùng chung; giữ tên cũ cho đường dẫn của Scan Canon.
pub(crate) use crate::chung::luu_tru_s3::{bi_mat, luu_tru, s3};
pub(crate) mod gia;
pub(crate) mod giao_thuc;
pub(crate) mod ho_so;
pub(crate) mod lo;
pub(crate) mod may_quet;
pub(crate) mod sane;
pub(crate) mod tai_len;
pub(crate) mod tien_trinh;
pub(crate) mod trang;
pub(crate) mod twain;
// Lưu PDF từ lô do bước Lưu của màn quét gọi; chưa có chỗ gọi nên đánh dấu tạm.
#[allow(dead_code)]
pub(crate) mod xuat;
