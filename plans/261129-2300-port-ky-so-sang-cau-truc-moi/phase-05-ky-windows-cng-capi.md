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

## Kết quả thực hiện (2026-11-30)
- [x] `win/ffi_kho.rs` (kho + CNG/CAPI + khoá tạm cho test), `win/kho.rs` (`KhoWindows: NguonKhoa`, `StoreKey: SigningKey`, `set_window_handle`), `win/ffi_chuoi.rs` + `win/chuoi.rs` (`validate`, kho gốc độc quyền Root G1/G2, thu hồi 3 trạng thái), `win/driver.rs` + `win/ffi_registry.rs` (nhận diện bit4id / eToken). `nguon()` trả `KhoWindows`; `chuoi::kiem` đã gọi `win::chuoi::validate` từ trước.
- [x] Kiểm kiểu thật cho code Windows ngay trên macOS: crate tạm (ngoài repo) trỏ symlink vào `chuc_nang/` với `cargo check --tests` / `cargo clippy --tests --target x86_64-pc-windows-msvc` (toolchain đã có target msvc, bỏ crate C như ring / mupdf): **sạch lỗi và cảnh báo**. Chưa chạy test (cần Windows).
- [x] macOS: không biên dịch file nào trong `win/` (`cfg(windows)` ở `mat_ma.rs`).
- [ ] CI Windows: chạy `cargo test --release -- chuc_nang::ky_so`; chạy thêm một lần `-- --ignored khoa_kho_ky_duoc` (khoá phần mềm Microsoft tạm trong kho người dùng, CNG RSA / ECDSA / CAPI) để kiểm ký thật qua `NCryptSignHash` / `CryptSignHashW`.
- [ ] Chờ kiểm trên thiết bị thật: danh sách ở "Kiểm bằng token thật" dưới đây.

Test mới / port (chỉ chạy trên Windows): `kho` 6 (+1 `#[ignore]`), `chuoi` 5 (+1 `#[ignore]` cần mạng), `driver` 6. Phần thuần của `driver` tách thành `thu_thap` (đọc registry) và `danh_gia` (hàm thuần, thử bằng `DauVet` giả).

Lệch / quyết định:
- Không port `smks-sign/src/ffi.rs` (Thùng rác khi "Xoá file gốc"): kế hoạch mới không xoá / ghi đè file gốc. `win/ffi_file.rs` (stub trống) đã xoá và bỏ khỏi `win.rs`.
- Thêm `win/ffi_registry.rs` (khai báo trong `win.rs`) vì đọc registry bằng `windows-sys` cần `unsafe`, mà `unsafe` chỉ được ở `ffi_*`. Không thêm `windows-registry`.
- Let-chain của `chain/ffi.rs` viết lại cho edition 2021 (hàm `revocation_date`).
- Không ghi đè `kiem_tra_truoc`: mặc định của trait đã ký thử 32 byte và xác minh bằng chứng thư; lỗi PIN vẫn ra `PinIncorrect` / `PinBlocked` vì `sign_digest` đổi mã `SCARD_W_WRONG_CHV` / `SCARD_E_INVALID_CHV` / `SCARD_W_CHV_BLOCKED`.
- `NguonKhoa::mo(thumbprint, Some(pin))` gọi `StoreKey::set_pin` (NCRYPT_PIN_PROPERTY / PP_SIGNATURE_PIN); provider không nhận thì bỏ qua, middleware tự hỏi. `cach_nhap_pin` luôn `Middleware`; phase lưu PIN đổi thành `App` khi có PIN đã lưu.
- HWND của eframe: phase này chỉ cung cấp `win::kho::set_window_handle(hwnd: isize)`; việc lấy HWND từ `Frame` (`raw-window-handle`) và gọi hàm một lần thuộc phase màn Ký số.
- Các hàm thuần `format_vietnam_time`, `is_hardware_provider`, `merge` ở `win/kho.rs` nên chỉ được kiểm trên Windows CI.
- Test khoá tạm (`khoa_kho_ky_duoc_bang_cng_rsa_ecdsa_va_capi`) để `#[ignore]` như nhánh (đụng kho khoá người dùng); chưa rõ runner CI có đủ quyền, controller chạy `--ignored` một lần.
- `driver`: chuyển thành `DriverStatus` / `DriverItem` thuần (không `serde`); `DRIVER_DOWNLOAD_URL` giữ như nhánh. Phần mở trang web (`open_link`) của nhánh thuộc UI, chưa port.

## Kiểm bằng token thật (bit4id TokenME EVO v2, Windows 10/11) — chờ kiểm trên thiết bị thật
Chuẩn bị: cài bit4id Universal Middleware, cắm token, nạp Root G2 vào Adobe (bước 5). Fixture: `src/chuc_nang/ky_so/tests/fixtures/word.signed2.pdf` (dùng bản gốc chưa ký nếu có). Không để PIN vào log / ảnh chụp; che tên chủ chứng thư.

1. **Nhận diện driver:** trên máy có middleware, `driver::kiem_tra()` báo bit4id `installed = true` (có `evidence`, có `version`); gỡ middleware thì `installed = false`.
2. **Liệt kê không hỏi PIN:** `KhoWindows.liet_ke()` thấy chứng thư của token, `source = UsbToken`, `key_provider` chứa "bit4id", `can_sign = true`, `is_trusted = true`; **không** hiện hộp PIN của middleware.
3. **Ký:** `mo(thumbprint, None)` rồi `kiem_tra_truoc` → middleware hiện hộp PIN → nhập đúng → ký thử qua; ký fixture ra file `.pdf` (RSA, `sign_digest` PKCS#1 v1.5).
4. **PIN sai:** nhập PIN sai đúng 1 lần (cẩn thận token khoá sau vài lần) → lỗi `PinIncorrect`, thông báo tiếng Việt; không tự thử lại.
5. **Rút token:** rút trước `mo` → `CertificateNotFound` rõ ràng; rút giữa chừng → `con_cam` trả `false` trong ≤ 10 s.
6. **Chuỗi:** `chuoi::kiem` với chứng thư người ký: `trusted = true`, `root = "Root G2"`, `time_valid = true`; bật kiểm thu hồi (có mạng) → `Good` hoặc `Unknown`, không `Revoked`.
7. **Adobe Acrobat Reader (bản mới nhất, Windows):** mở file ký → ban đầu "Signature validity is unknown" (chưa tin Root G2). Edit › Preferences › Signatures › Identities & Trusted Certificates › More › Trusted Certificates › Import Root G2 Ban Cơ yếu (`assets/ky_so/ca/rootcag2.crt`), tích "Use this certificate as a trusted root", mở lại file → **"Signature is valid"**, có dấu thời gian. Chụp bảng chữ ký (che tên) lưu vào `reports/adobe-windows-token-that/`. Nếu Adobe báo lỗi: dừng, mở việc sửa CMS / appearance trước khi sang phase lô ký (điểm go/no-go thứ hai).
8. **pyHanko:** `tools/pyhanko_validate.py` trên file ra: hợp lệ, có timestamp.
9. **Sửa 1 byte** trong vùng ByteRange: Adobe và bộ xác minh của app đều báo hỏng.
10. **SafeNet / eToken (CAPI):** chưa kiểm (không có token), giới hạn đã biết.
