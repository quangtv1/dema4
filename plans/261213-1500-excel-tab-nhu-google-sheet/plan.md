# Excel chọn tab và đọc/ghi như Google Sheet

Trạng thái: chờ duyệt (chưa code). Phạm vi: Bóc tách, ô Kết quả.

## Yêu cầu (từ người dùng)
1. Hộp Kết quả chỉ có 1 lựa chọn (mở hộp); hai checkbox: Excel (mặc định tick) và Google Sheet (tick tuỳ chọn).
2. Excel đọc/ghi tương tự Google Sheet: chọn tab có sẵn hoặc tạo tab mới; Excel chưa có thì tự tạo theo mặc định.
3. Có cả Sheet và Excel: trạng thái từng file (hàng đợi bóc tách) nạp từ Google Sheet.
4. Có Sheet nhưng không kết nối được mạng lúc bóc tách: ưu tiên Excel.
5. Bỏ "Gần đây" ở dropdown (đã xong).

## Hiện trạng (đã đọc code)
- Sheet: `core/sheet.rs` `DichSheet` (`doc_bang`, `ghi_tron`), `DongBoSheet` (luồng nền ghi lại cả tab, trộn bằng `tron_sheet::tron`: dòng cùng khoá thay, dòng khác giữ, file mới thêm cuối). Trạng thái hàng đợi: `chay.rs` `theo_doi_sheet_tt` / `doc_sheet_tt` -> `tron_sheet::trang_thai_theo_khoa` -> `chi_so_theo_sheet`.
- Excel: `core/excel.rs` `ghi_vao` tạo `Workbook::new()` mỗi lần, một tab `Boc_tach`, ghi đè cả file. Không đọc Excel ở đâu cho hàng đợi. `calamine` (đọc) và `rust_xlsxwriter` (ghi, không sửa file có sẵn) đã có trong Cargo.toml.

## Thiết kế
- `core/dich_excel.rs` (mới): `DichExcel { duong_dan, tab }` có cùng giao diện với `DichSheet`: `doc_ten_va_tab()` (danh sách tab), `doc_bang()` (calamine), `ghi_tron(&BangGhi)` (đọc bảng cũ của tab -> `tron_sheet::tron` -> ghi lại).
- Ghi lại file: đọc giá trị mọi tab khác bằng calamine rồi ghi cả workbook mới (rust_xlsxwriter). Mất định dạng/công thức của tab khác, giữ giá trị. File chưa có thì tạo với tab mặc định (tên thư mục nguồn như Sheet).
- Dùng lại `DongBoSheet` làm luồng ghi nền cho Excel (khoảng ghi riêng), bỏ `ghi_excel` ghi đè.
- Nguồn trạng thái hàng đợi: `trang_thai_hang_doi()`: nếu có Sheet thì đọc Sheet; lỗi mạng/không đọc được -> đọc Excel (nếu có), báo ở thanh đáy "Không kết nối được Google Sheet: dùng Excel". Chỉ có Excel -> đọc Excel.
- Ghi: ghi cả hai; Sheet lỗi mạng không chặn Excel; dòng chưa đẩy được lên Sheet giữ ở hàng chờ như hiện nay.
- Hộp `HopChonSheet` (đã làm lại cho Sheet) thêm: checkbox Excel (khoá tick) + hàng thư mục/file + ô chọn tab; checkbox Google Sheet bật/tắt phần link/tab. Chung một bố cục tab (ô thả xuống + "Tạo tab mới", số dòng/OK/chưa OK, xem trước).
- Ô Kết quả ở màn chính: một nút mở hộp; các việc "Đọc N file chưa OK", "Tạo Sheet mới", mở kết quả chuyển vào hộp/thanh đáy.
- Bỏ tick Sheet khi profile đã khai Sheet: thêm cờ theo lần chạy (`khong_ghi_sheet`) trong `chay.rs`.

## Giai đoạn
1. `dich_excel.rs` + test đơn vị (đọc tab, tạo mới, trộn dòng, giữ giá trị tab khác, file bị khoá).
2. Hàng đợi từ Excel + chọn nguồn Sheet/Excel + fallback offline (+ test dùng máy chủ giả).
3. Ghi Excel bằng `DongBoSheet` thay cho ghi đè; kiểm tra chạy lại/tiếp tục.
4. Hộp Kết quả hai checkbox, ô Kết quả một lựa chọn, dọn mã chết.
5. Test GUI (kittest) cập nhật; chạy cả bộ test.

## Quyết định đã chốt
- Excel chỉ đọc/ghi trong tab được chọn; chấp nhận ghi lại cả file làm mất định dạng/công thức (giữ giá trị các tab khác).
- Nguồn trạng thái hàng đợi: dùng Sheet khi checkbox Sheet bật VÀ đọc được; ngược lại (không tick, hoặc không đọc/ghi được Sheet vì bất kỳ lỗi nào) dùng Excel. Không cần phân loại lỗi mạng/quyền.

## Đánh giá lại
- Bỏ phân loại lỗi mạng: một nhánh `Err(_) => Excel`, đơn giản hơn.
- Bỏ phương án "ghi sang file bên cạnh": luôn ghi đè đúng file (vẫn giữ bản có hậu tố thời gian khi file bị khoá).
- Ghi: Excel luôn ghi; Sheet ghi nếu tick, lỗi ghi Sheet không chặn Excel.
- Rủi ro còn lại: file Excel đang mở (khoá) -> dùng cơ chế bản hậu tố có sẵn; đọc xlsx hỏng -> báo lỗi, không ghi đè.
- Trạng thái: sẵn sàng code theo 5 giai đoạn trên.
