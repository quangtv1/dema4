//! Bóc tách dữ liệu: đọc ảnh trang PDF bằng mô hình đọc ảnh (máy chủ nội bộ hoặc dịch vụ đám mây) → các trường
//! của loại tài liệu (số ký hiệu, ngày, trích yếu…) → ghi Excel / Google Sheet, dùng làm biên mục cho Sinh mục lục.

pub mod anh;
pub mod cau_lenh;
pub mod chay;
pub mod diem_tin_cay;
pub mod chuan_hoa;
pub mod doc_json;
pub mod doi_chieu_ocr;
pub mod excel;
pub mod ket_qua_s3;
pub mod khoa_cache;
pub mod lan_chay;
pub mod lo_vertex;
pub mod loai_tai_lieu;
pub mod luu;
pub mod theo_id;
pub mod mo_hinh;
pub mod nhom_mo_hinh;
pub mod profile;
pub mod nguon_s3;
pub mod ocr_document_ai;
pub mod sheet;
pub mod tron_sheet;
#[cfg(test)]
mod thu_quota;
