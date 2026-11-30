//! Phần xử lý của Scan Canon (không dùng egui).

pub(crate) mod bi_mat;
pub(crate) mod gia;
pub(crate) mod giao_thuc;
pub(crate) mod ho_so;
pub(crate) mod lo;
pub(crate) mod luu_tru;
pub(crate) mod may_quet;
pub(crate) mod s3;
pub(crate) mod sane;
pub(crate) mod tai_len;
pub(crate) mod tien_trinh;
pub(crate) mod trang;
pub(crate) mod twain;
// Lưu PDF từ lô do bước Lưu của màn quét gọi; chưa có chỗ gọi nên đánh dấu tạm.
#[allow(dead_code)]
pub(crate) mod xuat;
