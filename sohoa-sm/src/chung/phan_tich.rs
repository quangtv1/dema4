//! Động cơ phân tích trang PDF dùng chung (Tách, Xóa ghim): vẽ 150 dpi → mã vạch / chỉ số trắng / hướng trang,
//! hàng đợi nhiều luồng. Kết quả thô lưu cache; nhãn do từng chức năng tự suy ra từ kết quả.

pub(crate) mod chi_so_trang;
pub(crate) mod doc_chu;
pub(crate) mod doc_ma;
pub(crate) mod goi_mo_hinh_chu;
pub(crate) mod dung_luong;
pub(crate) mod hang_doi;
pub(crate) mod huong_trang;
pub(crate) mod khop_tu;
pub(crate) mod lop_chu_trang;
pub(crate) mod phan_tich_trang;
