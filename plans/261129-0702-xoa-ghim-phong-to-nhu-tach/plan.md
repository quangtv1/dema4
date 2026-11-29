# Xóa ghim: hộp phóng to như Tách

Trạng thái: đã cài, biên dịch sạch (cargo check --tests). Chưa chạy bộ test, chưa chụp ảnh, chưa chạy clippy (theo yêu cầu bỏ qua).

## Đã làm
- `gui/phong_to.rs` viết lại theo hộp phóng to của Tách (copy nhóm nút / viền, code Tách không đổi).
- Bấm đúp ở khung Đích mở hộp ảnh Đích (`o_dich_man`, `MucBam::Dich`); bấm đúp Gốc bỏ qua khi con trỏ trên vùng đã vẽ.
- Thông báo nổi `bao_noi`; `ViecLuoi::XoayHop` xoay riêng 1 trang (Muc::Rieng); `buoc_ke` bỏ cfg(test).
- Test mới: mod `phong_to_nhu_tach` trong `gui/tests.rs` (chưa chạy).

## Lệch so với yêu cầu
- Ảnh Đích dùng texture Đích của khung Đích (chưa tải thì hiện ảnh gốc tạm); trang cắt chỉ hiện phần giữ.
- Cột ảnh nhỏ luôn là ảnh gốc xoay theo trang, kể cả khi mở từ Đích.
- R trong hộp ở Tất cả chỉ xoay trang đang xem, không theo phạm vi trang của thanh công cụ.
- Nghi xoay: B gán Trắng ngay (như Tách), có chặn file đã ghi đè.
- Tiêu đề hộp vẽ bằng painter nên test không truy vấn được chữ trạng thái.
