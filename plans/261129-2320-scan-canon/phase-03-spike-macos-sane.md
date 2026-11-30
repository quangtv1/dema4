# Phase 03 — Spike macOS SANE, go/no-go (6h)

## Overview
Trên Mac Apple Silicon thật nối DR-G1130, kiểm xem `scanimage` (backend `canon_dr`) có quét ổn định ở 300 dpi hai mặt không. Chỉ dùng shell, không viết code vào repo. Kết quả là báo cáo `reports/spike-macos-sane-ket-qua-report.md` + quyết định go / no-go cho phase 05.

## Requirements
- Mac arm64 (ghi model và phiên bản macOS), DR-G1130, 100 tờ A4 thử, 2 tờ dính.
- `brew install sane-backends`. Ghi phiên bản `scanimage --version`, đường dẫn (`/opt/homebrew/bin/scanimage`) và giấy phép của gói (trường `license` trong `brew info --json`).
- Tài liệu: `man scanimage`, `man sane-canon_dr`. Không đọc mã nguồn `canon_dr.c`. Báo cáo nghiên cứu đã ghi tên model trong đó, không cần đọc thêm.

## Steps (spike)
1. `scanimage -L` → thấy `canon_dr:libusb:...`? Không thấy thì thử `sudo` để tách lỗi quyền USB khỏi lỗi không nhận model. App không được yêu cầu sudo.
2. `scanimage -d <dev> -A` → lưu danh sách tuỳ chọn thật. Ghi tên chính xác của các tuỳ chọn: source (`ADF Front` / `ADF Duplex`?), `mode`, `resolution`, `swdeskew`, `rollerdeskew`, `swcrop`, `df-length`, `df-thickness`, `swskip`, `page-width` / `page-height`.
3. Chạy lệnh dưới với 100 tờ và đo thời gian:
   ```
   scanimage -d <dev> --source "<ADF Duplex>" --mode Color --resolution 300 --format=jpeg \
     --batch=<tmp>/p%06d.jpg --batch-print --swdeskew=yes --swcrop=yes --df-length=yes
   ```
   Đo tờ / phút. Kiểm `--batch-print` in tên file ngay sau mỗi trang (stdout có bị đệm không?). Kiểm chất lượng JPEG (`--jpeg-quality` có không?).
4. Nạp chồng: mã thoát + chữ trên stderr. Khay rỗng: mã thoát + stderr. Rút USB: mã thoát và có treo không (đo bằng `time`).
5. Hủy: gửi `SIGINT`, sau đó `SIGTERM`. Đo thời gian máy ngừng nạp. Kiểm lần quét tiếp theo có chạy ngay không (thiết bị có kẹt trạng thái không).
6. App GUI không kế thừa `PATH` của shell: chạy `scanimage` qua `open -a` / launchd (hoặc `env -i`) để chắc đường dẫn tuyệt đối vẫn chạy và không cần biến môi trường lạ.
7. Ghi các điểm khác Windows: có xoay tự động không, auto-size có không.

## Tiêu chí go / no-go
**Go** khi đủ cả 4:
1. `scanimage -L` thấy máy mà không cần sudo.
2. 100 tờ hai mặt 300 dpi Color, `--format=jpeg`, không lỗi.
3. `--batch-print` in từng trang ngay khi xong (để UI chạy trực tiếp).
4. `SIGINT` dừng nạp trong ≤ 5 s, lần quét sau vẫn chạy.

Nạp chồng không báo được: vẫn go, ghi "không phát hiện nạp chồng trên macOS" vào hướng dẫn. ppm ghi lại; thấp hơn 50 % Windows thì vẫn go nhưng ghi rõ trong hướng dẫn.

**No-go:** phase 05 chỉ làm đường "chưa hỗ trợ" (2 h).

## Tests
Không có test code. Báo cáo kèm log lệnh, bảng tuỳ chọn, bảng mã thoát.

## Success criteria
Báo cáo có kết luận và danh sách tuỳ chọn chính xác cho `sane.rs` (phase 05).

## Risks
- libusb trên macOS cần quyền hoặc tháo driver kernel: ghi lại; không đòi người dùng tắt SIP.
- Homebrew không có sẵn trên máy khách: phase 05 hướng dẫn cài; không nhúng SANE vào app (quyết định 14).
- Rollback: không có thay đổi repo.

## Trạng thái: chờ kiểm thiết bị (29/11/2026)
Spike cần máy thật (DR-G1130 / G1100), chưa chạy. Phase phụ thuộc dùng mặc định của plan: TWAIN tiến trình con `--quet-twain` (Windows), SANE `scanimage` (macOS). Mọi mục go / no-go và số đo chưa có.
