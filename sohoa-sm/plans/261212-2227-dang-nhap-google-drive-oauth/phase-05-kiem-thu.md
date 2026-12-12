# Giai đoạn 5 — Kiểm thử + thử thật

- `cargo test --release` các module đổi; so danh sách lỗi với bản trước (14 test Bóc tách lỗi sẵn).
- Thử thật với 1 email trong Test users:
  1. Kết nối kho › Google Drive › Đăng nhập → email hiện đúng.
  2. Duyệt My Drive + 1 Drive dùng chung, Lưu thư mục.
  3. Chạy Bóc tách 2–3 file, tick Google Sheet → Sheet tạo trong thư mục, dữ liệu đúng.
  4. Đăng xuất → token bị thu hồi (myaccount.google.com › Bảo mật › Ứng dụng bên thứ ba không còn).
  5. Giả lập hết hạn (thu hồi ở Google) → app báo đăng nhập lại.
- Chạy `apps-script/kiem-tra-tram-da-trien-khai.sh` (có dòng `google_oauth`) trước khi gắn tag.
