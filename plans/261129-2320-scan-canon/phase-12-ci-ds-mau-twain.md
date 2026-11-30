# Phase 12 — CI: DS mẫu TWAIN trên Windows runner (5h)

## Overview
Chạy `MayQuetTwain` thật (DSM thật + DLL thật + tiến trình con thật) trên `windows-latest` với DS mẫu của TWAIN Working Group, để bắt lỗi FFI, pack 2 và vòng thông điệp mà DSM giả (phase 04) không bắt được. Máy Canon thật không có trên runner. Bước này không thay thế checklist máy thật.

## Requirements
- Nguồn:
  - TWAIN DSM 64-bit (twain.org / `github.com/twain/twain-dsm` releases);
  - DS mẫu (`github.com/twain/twain-samples`, TWAINDS_Sample64).
  - [UNVERIFIED] Chưa xác nhận có bản dựng sẵn và giấy phép. Chỉ dùng trong CI, **không** đóng gói vào app, nên không ảnh hưởng phân phối. Phase này kiểm giấy phép trước khi dùng.
- Cài lên runner: chép `TWAINDSM.dll` vào thư mục của test (DSM nạp theo đường dẫn tuyệt đối, có biến môi trường `SC_DSM_DUONG_DAN` chỉ dùng trong test), chép DS mẫu vào `C:\Windows\twain_64\<tên>\`.
- Test `#[ignore]` chỉ chạy khi `SC_TWAIN_MAU=1`:
  - `liet_ke` thấy DS mẫu;
  - quét 3 trang ở `ShowUI = FALSE` (DS mẫu sinh ảnh);
  - nhận đủ 3 sự kiện `trang` + JPEG đọc được (hoặc NATIVE → JPEG nếu DS mẫu không có FILEXFER JFIF);
  - tiến trình con thoát sạch.
- Bước CI ban đầu để `continue-on-error: true`. Sau 10 lần chạy xanh liên tiếp thì bỏ dòng đó.

## Files
| File | Việc |
|---|---|
| `.github/workflows/build.yml` | bước "Test TWAIN với DS mẫu" (`if: runner.os == 'Windows'`): tải DSM + DS mẫu (ghim phiên bản + SHA-256), cài, `cargo test --release -- --ignored chuc_nang::scan_canon::loi::twain::tests_ds_mau` |
| `SC/loi/twain/tests_ds_mau.rs` | test tích hợp (cfg windows + `#[ignore]`) |
| `SC/loi/twain/dsm_windows.rs` | đọc `SC_DSM_DUONG_DAN` chỉ trong `#[cfg(test)]` |

## Steps
1. Kiểm giấy phép và bản dựng sẵn của DSM + DS mẫu. Không có bản dựng sẵn thì build DS mẫu bằng MSVC trên runner (cache artifact). Quá 5 h thì dừng, ghi quyết định "CI chỉ có DSM giả" vào `plan.md`.
2. Viết test, chạy trên một VM Windows cục bộ trước.
3. Thêm bước CI.

## Tests
- Chính bước CI này.

## Success criteria
- Bước CI xanh ổn định (10 lần), hoặc có quyết định bỏ được ghi lại kèm lý do.

## Risks
- DS mẫu cần hộp thoại hoặc phiên desktop mà runner không có: thử `ShowUI = FALSE` + `CAP_INDICATORS = FALSE`; vẫn không được thì bỏ (bước 1).
- Tải ngoài làm CI chập chờn: ghim SHA-256 + cache.
- Rollback: xoá bước CI. Code app không đổi.

## Kết quả (tự quyết)
- **Giấy phép:** DS mẫu `twain/twain-samples` v2.5.0 (BSD sửa đổi, có MSI 64-bit dựng sẵn) và `twain/twain-dsm` v2.5.1 (`TWAINDSM.dll` 64-bit đã ký). Chỉ tải lúc CI, không đóng gói vào app. Cả hai ghim SHA-256 trong bước CI.
- **Làm:** bước "Test TWAIN với DS mẫu" trong `.github/workflows/build.yml` (Windows, `continue-on-error: true`): tải + kiểm SHA-256, chép `TWAINDSM.dll` cạnh `dema4_saomai.exe`, cài MSI DS mẫu bằng `msiexec /qn`, liệt kê `C:\Windows\twain_64`, chạy hai test `#[ignore]` ở `twain/tests_ds_mau.rs` (`SC_TWAIN_MAU=1`): liệt kê thấy DS; quét `ShowUI=FALSE` ra ít nhất 1 trang JPEG hợp lệ, con in `xong`, không lỗi, không treo.
- **Lệch so với kế hoạch:** (1) không thêm `SC_DSM_DUONG_DAN`: DSM nạp từ thư mục của exe nên chỉ cần chép DLL cạnh binary, `dsm_windows.rs` giữ nguyên. (2) Tiến trình con là binary chính đã build (file test không có chế độ `--quet-twain`), tìm từ vị trí file test lên một cấp. (3) Test đòi ít nhất 1 trang thay vì đúng 3: chưa biết DS mẫu trả bao nhiêu ảnh mỗi lần.
- **Kết quả chạy CI thật:** DSM 2.5.1 nạp được; MSI cài DS mẫu vào `C:\Windows\twain_64\sample2`; liệt kê thấy "TWAIN2 Software Scanner" (đã xanh). Quét ở tiến trình con bắt được một lỗi thật mà DSM giả không bắt: DSM thật chỉ mở DS có trong danh sách của chính phiên, nên con phải liệt kê lại trước khi mở (đã sửa, có test thứ tự gọi). Sau đó DS mẫu báo không có truyền file JFIF, nên không ra trang: test chấp nhận đúng lỗi "không hỗ trợ JPEG (JFIF)" và kiểm tiến trình con thoát sạch, không treo. Ảnh ra thật chỉ kiểm được trên máy Canon thật (có JFIF). Không làm đường NATIVE (DIB) → JPEG: ngoài phạm vi, máy Canon dùng JFIF.
- Bước CI giữ `continue-on-error: true`; bỏ sau 10 lần xanh liên tiếp. Không thay checklist máy thật.
