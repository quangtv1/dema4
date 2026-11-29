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

## Kết quả thực hiện (2026-11-30)
- [x] `KS/loi/bao_cao.rs`: báo cáo PDF A4 nhiều trang bằng `pdf-writer`, font Times New Roman của máy nhúng subset bằng đúng bộ nhúng của khối chữ ký (`embed_font`, `single` chuyển `pub(crate)`); ngắt dòng theo từ có đo font (từ dài hơn dòng thì cắt theo ký tự), kẻ ngang, chân trang "Trang x/y", màu theo nhóm kết luận. Nội dung: tiêu đề, thời điểm kiểm, phạm vi (chỉ tên cuối), máy / phiên bản, có kiểm thu hồi hay không, tổng theo 4 nhóm, bảng file × số chữ ký × kết luận, chi tiết từng chữ ký (đơn vị, nơi cấp, thời điểm + nguồn thời gian, hiệu lực, chuỗi, phạm vi, từng mức kiểm, thu hồi, lý do, lưu ý). Cũng chứa `NhomKq` / `nhom_cua` (Hợp lệ, Không hợp lệ, Chưa xác định, Không có chữ ký; "chưa kiểm được thu hồi" vẫn là Hợp lệ).
- [x] `KS/gui/kiem_tra.rs`: tab Kiểm tra: tự kiểm đường dẫn đang mở (file hoặc thư mục, đệ quy, **kể cả thư mục `*_DaKySo`**) ở luồng nền có Dừng; trái = 4 nhãn tóm tắt bấm để lọc + danh sách (khiên theo nhóm); giữa = đầu file + mỗi chữ ký một thẻ (kết luận, người ký, đơn vị cấp, thời điểm + nguồn thời gian, hiệu lực chứng thư, phạm vi bản, kiểu PAdES; bên phải từng mức kiểm, thu hồi, chuỗi; hộp đỏ lý do, hộp vàng lưu ý); dưới = "Kiểm tra không tính lượt", ô "Kiểm tra thu hồi (cần mạng)", ô "Mở báo cáo sau khi lưu", [Kiểm tra thư mục kết quả] (khi vừa ký xong), [Kiểm tra lại] / [Dừng], [Xuất báo cáo PDF…] (hộp lưu: Windows luồng riêng, macOS luồng chính như các hộp chọn khác; ghi file tạm rồi đổi tên).
- [x] Gần đây: sau khi kiểm xong và chưa ký file nào (hoặc đang ở tab Kiểm tra) dòng là "Kiểm tra: a hợp lệ · b không hợp lệ", không thanh tiến độ.
- [x] Kiểm tra **không** dùng lượt license: không gọi `bat_dau` / `ket_thuc`; test: số lượt dùng = 0, và vẫn kiểm được khi hạn mức = 0.
- [x] `giao_dien/chan_trang.rs`: thêm `lay_thong_tin` (đọc tên máy cho báo cáo).
- `#[allow(dead_code)]` trên `mod loi` **giữ lại**, nhưng comment mô tả đúng: ~69 mục chưa có đường gọi (kế hoạch dấu đỏ / chữ ký tươi `bo_tri.rs`, nhúng dữ liệu dài hạn vào `/DSS` `ltv.rs` + `add_ltv`, trường chỉ đọc của kết quả kiểm tra, `nguon_mac_dinh` và các mục chỉ dùng trên Windows). Không xoá vì nằm trong phạm vi đã port có test và có mã dùng trên Windows mà Mac không biên dịch được.

Quyết định:
- Nhóm: ModifiedAfterSigning / InvalidSignature / UntrustedSigner = Không hợp lệ; TimeMismatch / NoTimestamp / UntrustedTsa / Unsupported = Chưa xác định.
- Mặc định bật kiểm thu hồi (cần mạng); không có mạng thì từng chữ ký ghi "chưa kiểm tra được thu hồi (không phải lỗi)".
- Kiểm tuần tự một luồng (kiểm thu hồi qua mạng đã chậm; chưa cần song song).
- Không có icon `bao_cao` mới: nút Xuất dùng `file_xuong`.

Chờ / chưa làm: đối chiếu pyHanko 10 file (cần pyHanko trên máy, thuộc nghiệm thu), mở báo cáo ở Adobe, chạy trên Windows (hộp lưu ở luồng riêng, `mo_bang_he_dieu_hanh`).

Kiểm thử: 5 test `bao_cao` (mở được bằng MuPDF, chữ tiếng Việt NFC, > 1 trang với 60 file, tên dài không dấu cách, phân nhóm), 8 kittest / đơn vị (thư mục đệ quy + không tính lượt, hết lượt vẫn kiểm, file sửa 1 byte = Không hợp lệ + lọc + không chữ ký, Gần đây, xuất báo cáo không chứa đường dẫn tuyệt đối, Kiểm tra lại, liệt kê). Ảnh `$S/ss/kyso/ky-so-kiem-tra.png`.
