# Kết quả test ghi Google Sheet (1-1 và profile)

Nguồn gs://saomai/610 (51 PDF), gemini-2.5 flash, thư mục Drive sohoa-sm. Kiểm Sheet bằng Sheets API sau mỗi lần chạy.

| Kịch bản | Kết quả | Ghi chú |
|---|---|---|
| A0 1-1 Sheet mới, từ đầu | Đạt | 51 dòng OK, không trùng khoá |
| A0r chạy lại dòng chưa OK | Đạt | "Đọc 4 file chưa OK", 610.13 thêm lại, ghi chú 610.14 giữ |
| A1 1-1 Sheet có sẵn (TEST_A) | Đạt | tab cũ giữ, tab 610 51 dòng |
| A2 chạy lại trên TEST_A | Đạt (sau sửa) | trước sửa app báo "Sheet đã OK hết" vì không đọc lại Sheet |
| B1 profile tạo mới | Đạt | Sheet tạo trong sohoa-sm |
| B2 chạy lại Sheet B1 | Đạt | 4 file đọc lại, ghi chú giữ |
| C1 profile Sheet chỉ định (TEST_C) | Đạt | tab cũ giữ, thêm tab 610 51 dòng |
| C2 chạy lại TEST_C | Đạt | 4 file đọc lại, ghi chú giữ |
| C3 trộn tab 610 có sẵn (TEST_C3), chọn qua hộp "Chọn Google Sheet và tab" | Đạt | 2 dòng OK giữ nguyên cả dữ liệu cũ; 3 dòng Lỗi/trống/Kém thay; 46 file mới thêm; cột "Ghi chú người duyệt" giữ |

## Lỗi tìm thấy và đã sửa
- Hộp tổng kết chặn app → không chặn, bấm ngoài / Esc đóng (giao diện Red Hat).
- Số "file chưa OK" cũ khi Sheet sửa bên ngoài → đọc lại khi mở menu Kết quả, F5/Cập nhật, quay lại cửa sổ.
- Đổi profile vẫn giữ Sheet chọn của profile trước (Kết quả hiện Sheet B1 khi sang profile Mặc định) → đổi profile bỏ Sheet đã chọn và trạng thái Sheet cũ.

## Chưa sửa
- Sheet mới còn tab trống "Trang tính1".
- Hộp xác nhận nhắc file Excel dù chỉ ghi Sheet.
- Tổng kết "Trang đã đọc 0 trang"; cột Số trang = 0.
- Menu Kết quả hiện "Mở thư mục Excel" ở chế độ Sheet.
- Giao diện Cổ điển: hộp tổng kết vẫn chặn.

## Câu hỏi mở
- Không.
