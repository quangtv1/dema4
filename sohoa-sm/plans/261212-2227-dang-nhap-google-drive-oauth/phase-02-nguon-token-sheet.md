# Giai đoạn 2 — Token chung cho Sheet / Drive

## Yêu cầu
- `sheet.rs` hiện lấy token bằng `token_sa(file_khoa, phạm vi)`. Thêm `NguonToken { ServiceAccount(path), Google(ma_kho) }` → `fn token(&self) -> Result<String, String>`.
- `tim_hoac_tao_sheet`, `kiem_tra_thu_muc`, đồng bộ Sheet (`luong_dong_bo`) nhận `NguonToken` thay `file_khoa`.
- Thư mục đích: ID thư mục Drive (đã có `id_thu_muc(link)`); với kho Google Drive lấy thẳng ID từ vị trí đã Lưu.
- Thông báo lỗi theo nguồn: tài khoản Google → "không có quyền ghi thư mục này" (không nhắc email service account).
- Service account giữ nguyên đường cũ (tương thích cấu hình cũ).

## File
- `src/chuc_nang/boc_tach/core/sheet.rs`, `src/chuc_nang/boc_tach/gui/ket_qua.rs` (~311–335), `gui/dau_vao.rs` (~304).

## Kiểm thử
- Test sẵn có của sheet.rs vẫn qua với nguồn service account.
- Test nguồn Google bằng máy chủ giả (Drive files.create + Sheets values).
