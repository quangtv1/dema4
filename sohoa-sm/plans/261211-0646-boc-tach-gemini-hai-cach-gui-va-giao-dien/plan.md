# Bóc tách: Gemini 2 cách gửi + sửa giao diện

Status: done (chưa commit) · 2026-12-11 · trạm @25

## Việc
1. Gemini tách 2 lựa chọn "Gemini gửi luôn" / "Gemini theo lô" (ô nhà cung cấp ở Cấu hình + ô Mô hình đọc). Lô có model riêng (`bt_lo_model`), mặc định riêng (`bt_mac_dinh_lo`; `bt_lo_bat` cũ đọc thành mặc định lô). Lô không cần khoá API.
2. Bảng kết quả đáy: cột Thời gian · Token vào · Token ra sau Tên file; ô "Xuống dòng" (mặc định tắt). Token mỗi file đếm qua bộ đếm theo luồng, lưu vào `BanGhi` (`token_vao`, `token_ra`).
3. Nguồn kho: nút "Đổi…" ở cuối ô đường dẫn (chỉ khi đã có đường dẫn) mở duyệt thư mục kho; ô gõ tay `s3://` / `gs://bucket/thư-mục` (Enter → đồng bộ); sai dạng / không có PDF → chữ đỏ ở đáy. Bỏ "Đổi…" nơi đẩy kết quả khỏi thanh đáy (vẫn còn ở Cấu hình › Ghi kết quả).
4. Xem PDF: nút "Vừa chiều cao" cạnh nút +, trang vừa chiều cao khung, căn giữa, giữ trang đang xem.
5. Lô: ảnh trang lên bucket theo băm (`sohoa-sm/anh/<sha>.jpg`, có rồi thì bỏ qua), JSONL dùng `fileData`; không xoá file trên bucket khi xong / huỷ. Bucket chọn từ danh sách bucket của khoá JSON hoặc kho GCS đã đăng nhập. Telegram BẮT ĐẦU / KẾT THÚC lô (`thong_ke_lo_boc_tach`, trạm triển khai lại).
6. Gemini gửi luôn: 1 ô "Yêu cầu / phút (quota Google)", số luồng tự suy; chạy: gặp 429 thì hạ 20% (gộp các 429 sát nhau), ổn định thì giữ.
7. Cấu hình › Bóc tách › Nguồn: liệt kê từng kho một dòng, tên đầy đủ; thẻ kho ở Kho đám mây không cắt tên.

## Kiểm
- `cargo check`, build release, chạy app. Lô thật 1 lần (đổi sang `fileData` cần xác nhận với Google). Trạm: test node + `kiem-tra-tram-da-trien-khai.sh`.
