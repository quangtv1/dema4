# Phase 13 — Nghiệm thu phần cứng, đo ppm, tài liệu, phát hành (12h)

## Overview
Phase này gồm:
- chạy toàn bộ tiêu chí nghiệm thu trong `plan.md` trên máy thật;
- đo ppm có đối chứng;
- chỉnh ngưỡng trắng mặc định bằng ảnh thật;
- viết hướng dẫn, deploy trạm, nâng phiên bản, phát hành.

## Requirements
- Phần cứng: PC Windows 11 + DR-G1130 (thêm G1100 nếu có), Mac + G1130 (nếu macOS go). Có 200 tờ thử cố định, dùng lại cho mọi lần đo.
- Phiên bản: **v2.11.0** nếu Ký số đã phát hành v2.10.0. Nếu Scan đi trước thì v2.10.0 (xem `plan.md`).
- Trạm Apps Script đã deploy mã `scan_canon` **trước** khi đăng bản app.

## Files
| File | Việc |
|---|---|
| `dema4_rs/Cargo.toml` | `version` |
| Thông tin / Giới thiệu (chỗ hiện phiên bản, grep `CARGO_PKG_VERSION`) | tự theo `Cargo.toml`; kiểm |
| `R/app/tro_giup.rs` | `HD_SCAN_CANON` đầy đủ: cài driver Canon + TWAIN DSM (Windows); `brew install sane-backends` (macOS, thử nghiệm); hồ sơ quét; duyệt Nghi trắng; Lưu; Bóc tách; lô chưa lưu; xử lý nạp chồng, kẹt giấy; số ppm đã đo |
| `docs/huong-dan/` | trang Scan Canon + ảnh chụp (`app/tests/chup.rs` thêm cảnh Scan Canon dùng `MayQuetGia`) |
| `docs/system-architecture.md` | mục Scan Canon: tiến trình con, giao thức, lô tạm |
| `SC/loi/ho_so.rs` / `R/chung/cau_hinh.rs` | ngưỡng trắng mặc định (nếu đo thấy cần chỉnh) |
| `plans/261129-2320-scan-canon/reports/` | báo cáo nghiệm thu + số đo |

## Steps
1. **Đo ppm** (Windows, 300 dpi, 200 tờ, mỗi cấu hình 3 lần): Màu một mặt, Màu hai mặt, Xám hai mặt.
   - DEMA4 so với CaptureOnTouch / CapturePerfect, cùng thiết lập.
   - Ghi tờ / phút, ảnh / phút, CPU, RAM tối đa, độ dài hàng đợi lớn nhất, cỡ file trung bình.
   - Đạt khi ≥ 90 % đối chứng và hàng đợi không tăng dần.
   - Nếu không đạt, xem nút nghẽn nằm ở cách truyền, xử lý trang hay ghi đĩa, rồi sửa trước khi phát hành.
2. **Duyệt trắng:** bộ 50 tờ có chủ đích (mục "Duyệt trắng" của `plan.md`). Ghi bảng chỉ số trắng của từng trang thật, chỉnh `nguong_trang` / `nguong_nghi` mặc định sao cho không trang nội dung nào bị nghi là `Trang` (chắc). Trang chỉ có số trang được phép rơi vào `NghiTrang`.
3. **Bóc tách, quota, khôi phục, hủy / lỗi, macOS:** chạy đúng các mục trong `plan.md`, ghi kết quả từng mục.
4. **Clean-room:** `grep -rniE "naps2|twain-dotnet|sane_open|sane_start" dema4_rs/src` → rỗng. Kiểm comment nguồn ở đầu `ffi.rs` chỉ trỏ tới đặc tả.
5. **Trạm:** `node --test apps-script/test/loi.test.js` → deploy → gọi thử `ghi_lan` với `cn: scan_canon` từ app bản dev → trạm nhận.
6. Tài liệu + ảnh chụp, nâng phiên bản. Commit `chore: v2.11.0 — Scan Canon ...` (không nhắc plan / phase).
7. CI hai HĐH xanh → Release.

## Tests
- `cargo test --release` toàn bộ xanh. CI Windows + macOS xanh, gồm bước "Test scan canon" và bước DS mẫu (nếu có).
- Báo cáo nghiệm thu: mỗi tiêu chí trong `plan.md` có Đạt / Không, kèm số đo hoặc ảnh.

## Success criteria
- Mọi tiêu chí nghiệm thu của `plan.md` đạt. Riêng macOS: đạt theo nhánh go hoặc nhánh no-go.
- Trạm đã deploy trước khi đăng Release.

## Risks
- ppm không đạt vì USB 2.0 nghẽn ở chế độ Màu: ghi số đo và khuyến nghị Xám cho tài liệu không có màu. Không đổi mặc định khi chưa hỏi người dùng.
- Ngưỡng trắng chỉnh theo một loại giấy: ghi loại giấy đã đo; ngưỡng sửa được trong Cấu hình.
- Rollback phát hành: gỡ Release, revert commit phiên bản. Trạm giữ `scan_canon`, vô hại.

## Kết quả (tự quyết)
- Trạng thái: **hoàn tất phần không cần phần cứng; nghiệm thu thiết bị thật chờ kiểm trên thiết bị thật** (checklist ở `reports/nghiem-thu-scan-canon-report.md`).
- Merge `origin/main` (Ký số v2.10.0) vào nhánh: giữ cả hai chức năng. `la_ma_moi` gồm `ky_so` và `scan_canon` (cùng đi lô riêng); `TOI_DA_LUU` 70; `TabCauHinh::CHUC_NANG` 7 tab, `MOI_TAB` 8; Cấu hình tab Ký số trước Scan Canon.
- Xung đột thiết kế `giao_dien/man_dau.rs`: Scan Canon dùng `PhanRieng`, Ký số dùng `KhoiPhu`. Hợp nhất thành `ve_voi(ui, md, rieng, khoi)`; `ve` gọi với `None, None`.
- Phiên bản 2.11.0 (`Cargo.toml`, `Cargo.lock`, `tao-huong-dan.js`); README có mục "Nâng cấp lên v2.11.0"; chương 9 Scan Canon trong hướng dẫn (docx tạo lại), Xử lý sự cố thành chương 10; trạm README, kiến trúc, quy ước mã đã thêm mục Scan Canon.
- Hướng dẫn chưa có ảnh chụp màn Scan Canon (chưa thêm cảnh vào `chup.rs`); ghi cho lần sau.
- Không tag, không merge vào main (người điều phối làm).
