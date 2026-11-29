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
