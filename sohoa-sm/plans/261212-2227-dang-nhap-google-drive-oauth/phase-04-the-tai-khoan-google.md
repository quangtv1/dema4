# Giai đoạn 4 — Thẻ Tài khoản Google + thư mục Sheet

## Yêu cầu
- Thẻ "Tài khoản Google" (Cấu hình › Kho đám mây): dòng **Thư mục Google Sheet** = kho Google Drive + thư mục đã Lưu; nút **Chọn thư mục…** mở hộp duyệt (Huỷ / Lưu). Chưa có kho Google Drive → nút **Đăng nhập Google** (tạo kho luôn).
- `ThuMucDrive` thêm `ma_kho` + `id_thu_muc`; có `ma_kho` thì dùng tài khoản Google, không thì đường service account cũ.
- File khoá JSON service account chuyển vào mục **Nâng cao** của thẻ (ghi chú: chỉ cần cho Gemini gửi theo lô / cấu hình cũ).
- Bước 3 profile (Ghi kết quả): dòng Google Sheet hiện "Sheet mới trong Drive/<thư mục> (<email>)"; lỗi hết phiên → link Đăng nhập lại.

## File
- `src/giao_dien/kho_dam_may/sheet.rs`, `thu_muc_drive.rs`, `src/chuc_nang/boc_tach/core/profile.rs` (`ThuMucDrive`), `src/chung/cau_hinh.rs` (đọc / ghi), `chuc_nang/boc_tach/gui/cau_hinh/hop_profile.rs` (~826–845).

## Kiểm thử
- Cấu hình cũ (link + file JSON) đọc / ghi không đổi.
- Ảnh chụp `chup_profile_doc` + thẻ Kho đám mây (khi user yêu cầu).
