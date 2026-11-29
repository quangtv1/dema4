# Phase 05 — Ký trên Windows: kho chứng thư, CNG/CAPI, chuỗi CA (10h)

## Overview
Port `store`, `chain`, các `ffi` dưới `#[cfg(windows)]`, cài `KhoWindows: NguonKhoa`. Kiểm bằng token thật và **Adobe Reader ngay ở phase này** (M0 của nhánh chưa đạt; không đợi phase 13).

## Requirements
- Liệt kê `CurrentUser\My` (và `LocalMachine\My` như nhánh) không làm middleware hỏi PIN.
- Khoá qua CNG `NCryptSignHash` (KSP) hoặc CAPI `CryptSignHashW` (CSP), như nhánh. ECDSA CNG trả `r‖s` → `ecdsa_raw_to_der`.
- Token xử lý một lệnh một lúc → `Mutex` quanh `sign_digest` (đã có ở nhánh).
- Hộp PIN của middleware gắn cửa sổ chính: lấy HWND từ eframe (`raw-window-handle` của `Frame`) gọi `set_window_handle` một lần.
- `set_pin` (NCRYPT_PIN_PROPERTY / PP_SIGNATURE_PIN) để đưa PIN đã lưu; provider không nhận → `PinHandoff::NotSupported` → middleware tự hỏi.
- Lỗi PIN (`SCARD_W_WRONG_CHV`, `SCARD_W_CHV_BLOCKED`) → `LoiKy` mã `PinSai` / `TokenBiKhoa`.
- Chuỗi CA bằng CryptoAPI với kho gốc riêng chỉ gồm Root G1/G2; thu hồi chia 3 trạng thái (còn hiệu lực / thu hồi / không kiểm được).
- `unsafe` chỉ trong `win/ffi*.rs`, mỗi khối có `// SAFETY:`.
- Kiểm driver token (registry) cho màn Ký số: port phần đọc registry của `B:app/src-tauri/src/commands/driver.rs` bằng `windows-sys` `Win32_System_Registry` (đã có ở main), không thêm `windows-registry`.

## File (nhánh → main), chỉ phase này sửa
| Nhánh | Main | Cách | Test |
|---|---|---|---|
| `B:crates/smks-crypto/src/store.rs` (523) | `KS/loi/mat_ma/win/kho.rs` (+ `impl NguonKhoa for KhoWindows`) | ADAPT | 4 |
| `B:crates/smks-crypto/src/store/ffi.rs` (659) | `KS/loi/mat_ma/win/ffi_kho.rs` | COPY | — |
| `B:crates/smks-crypto/src/chain.rs` (248) | `KS/loi/mat_ma/win/chuoi.rs` | COPY | 4 |
| `B:crates/smks-crypto/src/chain/ffi.rs` (192) | `KS/loi/mat_ma/win/ffi_chuoi.rs` | COPY | — |
| `B:crates/smks-sign/src/ffi.rs` (69) | `KS/loi/mat_ma/win/ffi_file.rs` (ghi file nguyên tử / thùng rác nếu nhánh dùng) | ADAPT | — |
| `B:app/src-tauri/src/commands/driver.rs` (203) | `KS/loi/mat_ma/win/driver.rs` | REWRITE (không Tauri) | mới |
| — | `KS/loi/mat_ma/win.rs` | đã khai báo đủ mod ở 01, không sửa | — |

`nguon_khoa::nguon_mac_dinh` (04) đã gọi `win::nguon()`; phase này thay stub trong `win/kho.rs` bằng `KhoWindows` thật.

## Steps
1. Port 8 test (`store` 4, `chain` 4). Test `store_key_signs_with_cng_rsa_ecdsa_and_capi` tạo khoá phần mềm Microsoft trong kho người dùng → chạy được trên runner Windows; nếu cần quyền đặc biệt → `#[ignore]` và chạy tay.
2. Port `ffi_*`, `kho.rs`, `chuoi.rs`; nối `chuoi::validate` vào điều phối `mat_ma/chuoi.rs`.
3. `KhoWindows`: `liet_ke`, `con_cam` (= `is_present`), `cach_nhap_pin` = `Middleware` (đổi thành `App` khi có PIN lưu, phase 07), `mo`, `kiem_tra_truoc` (= `preflight`).
4. `driver.rs`: phát hiện bit4id / SafeNet đã cài (khoá registry nhánh dùng) → thông điệp cho màn Ký số.
5. **Kiểm thật (thủ công, Windows 10/11 sạch, có middleware):** chương trình thử `cargo test --release -- --ignored ky_that_bang_token` (test `#[ignore]` đọc thumbprint từ biến môi trường, PIN do middleware hỏi) ký fixture `word.signed2.pdf`-gốc → file ra.
6. Mở file ra bằng **Adobe Acrobat Reader** (bản mới nhất): thêm tay Root G2 vào Trusted Certificates (Edit › Preferences › Signatures › Identities & Trusted Certificates › Trusted Certificates › Import, bật "Use this certificate as a trusted root") → chụp bảng chữ ký; pyHanko. Lưu vào `reports/adobe-windows-token-that/` (che tên chủ chứng thư).

## Tests
- Port 8 test; mới: `driver` đọc registry giả (tách hàm thuần nhận danh sách khoá); `KhoWindows::liet_ke` không lỗi khi không có chứng thư (CI).
- Thủ công (bit4id, RSA): PIN sai 1 lần → `PinSai`; rút token trước `mo` → lỗi rõ. SafeNet: hoãn tới khi có token (giới hạn đã biết).

## Success criteria
- CI Windows xanh, macOS không biên dịch file nào trong `win/`.
- Adobe Reader báo hợp lệ cho file ký bằng token thật. Nếu Adobe báo lỗi: dừng, mở việc sửa CMS/appearance trước khi sang 09 (đây là điểm go/no-go thứ hai của toàn plan).

## Risks
- Middleware khác nhau (bit4id KSP vs SafeNet CSP) xử lý PIN khác → giữ cả hai đường CNG/CAPI như nhánh; đường SafeNet chưa kiểm bằng token thật trong plan này.
- `windows 0.62` và `windows-sys 0.61` cùng có → chỉ dùng `windows` trong `KS/loi/mat_ma/win/`.
- Adobe không hợp lệ → dừng trước 09 (điểm go/no-go thứ hai). Người dùng nghiệm thu ảnh Adobe.
- Rollback: file `win/*`; `nguon_mac_dinh` quay về `KhoKhongHoTro`.
