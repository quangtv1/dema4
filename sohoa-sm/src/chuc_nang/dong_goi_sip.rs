//! Đóng gói SIP theo Thông tư 05/2025/TT-BNV (Phụ lục III `SIP_hoso`, Phụ lục IV `SIP_tailieu`, chuẩn E-ARK CSIP):
//! thư mục PDF + file Excel biên mục → mỗi hồ sơ một gói ZIP (METS hai tầng + EAD + schema), kèm báo cáo Excel.
//! Lõi ở `core` (không dùng egui), màn hình ở `gui`.

pub(crate) mod core;
pub(crate) mod gui;
