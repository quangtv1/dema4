# Phase 6 – Ô "Tạo PDF 2 lớp" khi Tách

## Bối cảnh

- `chuc_nang/tach_van_ban/core/tach.rs::tach_ho_so`: trang không sửa → ghép thẳng (`cat_bang_ghep_nen`, giữ nguyên lớp chữ
  cũ); trang có Xoá ghim → vẽ lại ảnh (`cat_bang_ghep_sua` + `BoSuaTrang`), lớp chữ cũ giữ qua `lop_chu.rs`.
- Hồ sơ 1 văn bản nguyên vẹn đang được **chép nguyên** file (commit 2b88df1).
- Cấu hình Tách: `chung/cau_hinh.rs` + `chuc_nang/cau_hinh/gui/hop_cau_hinh/than_tach.rs`.

## Yêu cầu

- Cấu hình Tách: ô **[x] Tạo PDF 2 lớp** (mặc định tắt). Tooltip: "Trang scan: bỏ lớp chữ cũ, đọc lại bằng mô hình tiếng Việt
  (PP-OCRv5 mobile tiếng Việt); trang sinh từ máy giữ nguyên. Chậm hơn ~2 giây/trang scan/lõi".
- **Hộp xác nhận Tách** (`nut_tach/hop_rh.rs::hop_xac_nhan_tach_rh`, mở khi bấm Tách): thêm ô **[ ] Tạo PDF 2 lớp**
  ngay trên hàng nút, **liên kết 2 chiều** với ô trong Cấu hình Tách (cùng trường `CauHinh.tao_pdf_2_lop`, đổi ở đâu
  cũng lưu cấu hình và nơi kia thấy ngay).
  - Bật: hàng tóm tắt thêm "PDF 2 lớp: *xoá lớp chữ cũ, đọc lại toàn bộ trang scan* bằng mô hình tiếng Việt (~2 giây/trang
    scan/lõi)"; chưa có gói → nút Tách đổi thành "Tải mô hình (8,1 MB) rồi tách" (tải xong tự bắt đầu tách), kèm Chọn file….
  - Bỏ: tách như hiện tại (giữ lớp chữ cũ như bản 2.15.18).
  - Hộp chỉ nhận `&CauHinh` → trả yêu cầu đổi (`Option<bool>`) cho nơi gọi đang giữ `&mut CauHinh` áp + lưu.
  - Giao diện Cổ điển hiện không có hộp xác nhận (bấm Tách là chạy) → chỉ ô trong Cấu hình.
- Bật mà chưa có gói `GOI_PDF_2_LOP` → ngay dưới ô hiện "Cần tải mô hình tiếng Việt (8,1 MB)" + Tải / Chọn file / tiến độ
  (cùng kiểu thẻ Xoá ghim). Bấm Tách khi chưa có gói → hỏi tải, không tách dở.
- Chỉ áp cho **trang scan**: trang có 1 ảnh phủ ≥ 90 % khổ trang và chữ nhìn thấy được chiếm < 2 % diện tích (chữ
  ẩn `3 Tr` của lớp OCR cũ không tính). Hàm `la_trang_scan(doc, so)` đặt cạnh `lop_chu::co_chu`.
- **Trang sinh từ máy** (có chữ / nét vẽ nhìn thấy, không phải ảnh phủ kín) → **bỏ qua**: xử lý y như khi tắt ô (ghép thẳng
  hoặc vẽ lại theo Xoá ghim như hiện nay), không đọc chữ. Nhật ký ghi số trang bỏ qua.
- Với trang scan:
  1. Lấy ảnh trang: có Xoá ghim / xoay / nghiêng → ảnh đã sửa như hiện nay; còn lại → ảnh gốc nhúng (giữ luồng JPEG, không nén lại).
  2. Bỏ lớp chữ cũ (không gọi `lop_chu::tach`).
  3. `doc_ca_trang` trên ảnh đúng chiều hiển thị → `tao_form_ocr` → `them_trang_anh_chu`.
- Hồ sơ 1 văn bản nguyên vẹn có trang scan → không chép nguyên file (phải tạo lớp chữ mới); toàn trang sinh từ máy → chép nguyên như cũ.
- Chạy song song trên `pool_tach()`, mỗi luồng 1 `MoHinhChu` gói tiếng Việt; tiến độ hiện "Đang đọc chữ trang x/y".
- Nhật ký `ketqua_tach.txt`: ghi "PDF 2 lớp: <mã gói>"; trang đọc lỗi → cảnh báo, vẫn ghi trang ảnh không chữ.

## File

- `chung/cau_hinh.rs` (+ đọc/ghi): `tao_pdf_2_lop: bool`.
- `chuc_nang/tach_van_ban/core/tach.rs`: `TuyChonTach.pdf_2_lop`; nhánh ghi mới.
- `chung/pdf/cat.rs`: `cat_bang_ghep_ocr(nguon, trang, dich, bo_sua, nen, doc_chu)` — dùng lại phần vẽ ảnh của `cat_bang_ghep_sua`, thay lớp chữ.
- `chuc_nang/cau_hinh/gui/hop_cau_hinh/than_tach.rs`: ô + khối tải gói.
- `chuc_nang/tach_van_ban/gui/xu_ly_viec.rs`: chặn bấm Tách khi chưa có gói.
- `chuc_nang/tach_van_ban/gui/nut_tach/hop_rh.rs`: ô Tạo PDF 2 lớp + dòng tóm tắt + nút tải-rồi-tách; nơi gọi `hop_tach` áp đổi vào cấu hình và lưu.

## Kiểm

- Unit: file PDF mẫu có lớp chữ cũ "ABC" → bật 2 lớp → trích chữ file ra không còn "ABC", có chữ mới; số trang, khổ trang, góc xoay giữ đúng.
- Unit: PDF có 1 trang scan + 1 trang chữ thật → trang scan có lớp chữ mới, trang chữ thật giữ nguyên nội dung và chữ.
- Unit: bật / tắt ô ở hộp xác nhận → `CauHinh.tao_pdf_2_lop` đổi theo và được lưu; mở Cấu hình thấy cùng giá trị.
- Unit: tắt ô → file ra byte-giống luồng cũ (so với test hiện có của `tach.rs`).
- Thủ công (`--profile thu`): tách 1 hồ sơ thật, mở file ra bằng trình đọc PDF, Ctrl+F "Cộng hòa" tìm thấy.

## Rủi ro

- Thời gian: 800 trang / 8 lõi ≈ 3–4 phút thêm → tiến độ rõ, huỷ được giữa chừng (dừng ở trang kế, xoá file dở).
- Nhận nhầm trang scan có chèn chữ thật (vd số trang đóng dấu bằng phần mềm) thành trang máy → ngưỡng: chữ nhìn thấy
  chiếm < 2 % diện tích vẫn coi là scan; thử trên bộ mẫu 377/610/bo1.1.
