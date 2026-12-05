//! Kho đối tượng kiểu S3 dùng chung (RustFS, MinIO, Amazon S3, Google Cloud Storage qua khoá HMAC): cấu hình đích,
//! kho khoá mã hoá của app cho khoá truy cập, máy khách tải lên / liệt kê / tải về. Scan Canon và Bóc tách cùng dùng.

pub(crate) mod bi_mat;
pub(crate) mod kho_dang_nhap;
pub(crate) mod luu_tru;
pub(crate) mod s3;
