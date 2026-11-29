# Phase 12 — Kiểm tra chữ ký + báo cáo PDF (10h)

## Overview
Giao diện kiểm tra chữ ký của PDF (lõi `KS/loi/kiem_tra.rs` đã port ở 04, chuỗi CA ở 05/06) và xuất báo cáo PDF. Viết lại từ `B:app/ui/src/app/kiem-tra/` (store 216, component 232) và `B:app/src-tauri/src/commands/report.rs` (126, bỏ WebView2 PrintToPdf).

## Requirements
- Trong màn Ký số: chuyển chế độ **Ký | Kiểm tra** (thanh tab trên màn làm việc, `giao_dien/tab_loc.rs` nếu hợp). Kiểm tra nhận file PDF hoặc thư mục (đệ quy), chạy ở luồng nền.
- Mỗi file: danh sách chữ ký; mỗi chữ ký: kết luận (Hợp lệ / Không hợp lệ / Chưa xác định) + các mức kiểm của nhánh (toàn vẹn, chứng thư, chuỗi tới Root G1/G2, hiệu lực tại thời điểm ký, thu hồi, dấu thời gian, thay đổi sau ký), người ký, đơn vị cấp, thời điểm ký (TSA hoặc khai báo), `TimeMismatch` nếu có.
- macOS: chạy đủ (chuỗi thuần Rust). Thu hồi không kiểm được → "chưa kiểm tra được thu hồi" (không phải lỗi).
- **Báo cáo PDF** (quyết định 9): `KS/loi/bao_cao.rs` dựng bằng `pdf-writer` + font Times New Roman subset (dùng lại bộ nạp font của `khoi_chu_ky.rs`, DRY). Nội dung: tiêu đề, thời điểm kiểm, máy / phiên bản app, bảng file × chữ ký × kết luận, chi tiết từng mức. Khổ A4, nhiều trang, ngắt dòng tiếng Việt. Không chứa đường dẫn tuyệt đối ngoài thư mục được kiểm (tương đối).
- Nút "Xuất báo cáo PDF…" → hộp lưu (luồng nền như các chức năng khác) → mở file sau khi lưu (tuỳ chọn).
- Kiểm tra **không** tính lượt license (người dùng chốt): không gọi `license.bat_dau` / `ket_thuc`; vẫn dùng được khi hết lượt. Ghi rõ trong hướng dẫn.

## File
| Nhánh | Main | Cách |
|---|---|---|
| `B:app/ui/src/app/kiem-tra/*` | `KS/gui/kiem_tra.rs` | REWRITE |
| `B:app/src-tauri/src/commands/report.rs` | `KS/loi/bao_cao.rs` | REWRITE (pdf-writer) |
| — | `KS/gui/man_ky.rs` (tab Ký / Kiểm tra), `KS/gui/tests.rs` | sửa |

## Steps
1. Test `bao_cao` trước: dựng báo cáo cho 2 kết quả mẫu → PDF mở được bằng mupdf, trích chữ có "Hợp lệ", tiếng Việt đúng (so chuỗi NFC), số trang > 1 khi 60 dòng.
2. Cài `bao_cao.rs`.
3. `kiem_tra.rs` gui + tab; kittest với fixture: `word.signed2.pdf` → "Hợp lệ" (hoặc "Chưa xác định" nếu thiếu mạng cho thu hồi — assert theo trạng thái toàn vẹn + chuỗi); file sửa 1 byte (tạo trong test) → "Không hợp lệ"; PDF không chữ ký → "Không có chữ ký".
4. Đối chiếu pyHanko cho 10 file (mẫu + ký thật): kết luận app khớp pyHanko (ghi bảng vào `reports/`).

## Tests
- ≥ 3 test `bao_cao`, ≥ 4 kittest (gồm: kiểm tra một thư mục với `KiemTra::gia` → số lượt không đổi; hết lượt vẫn kiểm được), đối chiếu pyHanko thủ công.

## Success criteria
- Kết luận khớp pyHanko 10/10 trên cả hai HĐH; báo cáo PDF mở được ở Adobe và hiển thị đúng tiếng Việt.

## Risks
- Thiếu font hệ thống khi xuất báo cáo → báo lỗi rõ (cùng hàm tìm font của 03).
- Kiểm thư mục lớn chậm → luồng nền + tiến trình + Dừng.
- Rollback: ẩn tab Kiểm tra.
