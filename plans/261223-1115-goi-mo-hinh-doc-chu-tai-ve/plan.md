# Gói mô hình đọc chữ tải về + PDF 2 lớp trong Tách văn bản

- Trạng thái: phase 1, 2, 4, 5, 6, 7 xong (23/12/2026); còn phase 3 (chọn mô hình trong Cấu hình Tách)
- Phiên bản nền: sohoa-sm 2.15.18
- Nghiên cứu: `reports/so-sanh-mo-hinh-ocr-tieng-viet-261223-0926-pdf-2-lop-report.md` (bộ thử: `plans/reports/ocr-tieng-viet-bo-thu/`)

## Quyết định đã chốt

- Exe chỉ nhúng mô hình tiny hiện tại (tìm dòng 1,8 MB + đọc chữ 4,5 MB) → Tách chạy ngay, ngoại tuyến, dung lượng như cũ.
- Mô hình tiếng Việt (dekthedev PP-OCRv5-mobile-rec-vi, 8,1 MB, Apache-2.0) **không nhúng**: tải khi cần, như mô hình Xoá ghim.
- Mô hình đọc chữ là "gói" có file mô tả thông số → đổi / cập nhật mô hình cùng họ PaddleOCR (DB + CTC) không cần build lại.
- Gói đặt ở **kho GitHub công khai** (dùng lại `quangtv1/xoaghim`, đã phục vụ mô hình Xoá ghim: `resources/models/chu/`).
- **Không ký** danh sách gói; an toàn dựa vào HTTPS + SHA-256 từng file + tự thử đọc lúc nạp.
- Gói lỗi / sai → từ chối, quay về mô hình nhúng, báo rõ (không im lặng như `MoHinhChu::nap().ok()` hiện nay).
- Tách có ô **[x] Tạo PDF 2 lớp**: bật thì với **trang scan**: bỏ lớp chữ cũ, chỉ lấy ảnh + lớp chữ mới đọc bằng mô hình tiếng Việt.
  Trang sinh từ máy (chữ thật) bỏ qua, giữ nguyên. Ô này có cả ở hộp xác nhận Tách, liên kết với Cấu hình;
  bỏ chọn = tách như hiện tại (giữ lớp chữ cũ).
- Hộp Xem lớn 1 trang có nút **PDF/A** (ngay trái nhóm zoom): bật → chế độ chọn chữ, hiện khung dòng xanh nhạt
  (lớp chữ sẵn có, không có thì đọc bằng mô hình tiếng Việt), chọn dòng → chép được; sang trang khác làm lại.

## Các phase

| # | Phase | Phụ thuộc | Trạng thái |
|---|---|---|---|
| 1 | [Tách phần tải + kiểm file ra `chung/`](phase-01-tai-kiem-dung-chung.md) | — | xong |
| 2 | [Gói mô hình + thông số trong `doc_chu.rs`](phase-02-goi-mo-hinh-doc-chu.md) | 1 | xong |
| 3 | [Chọn mô hình trong Cấu hình Tách](phase-03-chon-mo-hinh-cau-hinh-tach.md) | 2 | chưa làm |
| 4 | [Danh sách gói trên GitHub + gói tiếng Việt đầu tiên](phase-04-danh-sach-goi-phat-hanh.md) | 2 | xong |
| 5 | [Đọc cả trang + ghi lớp chữ ẩn tiếng Việt](phase-05-doc-ca-trang-ghi-lop-chu.md) | 2, 4 | xong |
| 6 | [Ô "Tạo PDF 2 lớp" khi Tách](phase-06-tach-tao-pdf-2-lop.md) | 5 | xong |
| 7 | [Nút PDF/A ở hộp Xem lớn: khung dòng + chọn / chép chữ](phase-07-xem-lon-pdfa-chon-chu.md) | 5 | xong |

Thứ tự đề xuất: 1 → 2 → 4 → 5 → 7 → 6 → 3 (7 trước 6 để soát chất lượng đọc bằng mắt trước khi ghi ra file; 3 cuối vì
chỉ là lựa chọn thêm cho Nghi cắt).

## Tiêu chí xong

- Không bật gì mới: Tách cho kết quả y hệt 2.15.18 (cùng mô hình nhúng, cùng thông số, cùng file ra).
- Tải / nhập gói tiếng Việt: kiểm SHA-256, tự thử đọc, dùng ngay không khởi động lại.
- Gói sai số lớp / sai SHA / không đọc được dòng thử → bị từ chối, báo rõ.
- Tạo PDF 2 lớp: mọi trang scan của file ra là ảnh + chữ ẩn tiếng Việt có dấu, tìm (Ctrl+F) / chọn / chép được trong
  trình đọc PDF thông thường; lớp chữ cũ không còn.
- Nút PDF/A: khung dòng khớp chữ trên ảnh ở mọi góc xoay và mức zoom; chọn → Ctrl+C chép đúng chữ; sang trang khác
  tự làm lại; tắt → về công cụ Xoá ghim trước đó.
- Xoá ghim tải mô hình như cũ (chỉ đổi chỗ code). Exe không tăng dung lượng mô hình.

## Ngoài phạm vi

- File chuẩn PDF/A (ISO 19005): nút chỉ mang tên "PDF/A" theo yêu cầu, file ra không cam kết đạt chuẩn này.
- Mô hình khác họ (VietOCR, AsterNet…), giao diện đổi mô hình tìm dòng.
- Chọn chữ từng ký tự (bản đầu chọn theo dòng).

## Câu hỏi còn mở

Không còn (đã chốt 23/12: trang sinh từ máy bỏ qua, chỉ làm PDF scan tài liệu).
