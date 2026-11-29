# Phase 06 — Ký trên macOS: PKCS#11 + chuỗi CA thuần Rust (12h; no-go: 5h)

## Overview
Code mới (nhánh không có macOS). Hai phần:
- **A. Chuỗi CA thuần Rust** (`mac/chuoi_rust.rs`): làm **cả khi no-go**, vì Kiểm tra chữ ký trên macOS cần nó (bản nhánh trả "chỉ có trên Windows").
- **B. `KhoPkcs11: NguonKhoa`** (`mac/pkcs11.rs`): chỉ khi spike 02 go cho ít nhất một token.

## Requirements
### A. Chuỗi CA (5h)
- Dựng chuỗi: lá → CA trung gian (từ chữ ký nhúng + 3 CA trung gian ghim) → Root G1/G2 ghim. Không dùng kho hệ thống macOS (giữ nguyên tắc "chỉ tin gốc đã ghim").
- Kiểm mỗi cạnh: chữ ký (RSA PKCS#1 / ECDSA bằng `rsa010`/`p256`/`p384`), hiệu lực tại thời điểm `at` (giờ TSA nếu có, không thì giờ hiện tại), `basicConstraints cA` cho cấp trên, `keyUsage` (`keyCertSign` cho CA; `digitalSignature`/`nonRepudiation` cho lá).
- Thu hồi: nếu file có `/DSS` → dùng `ltv::find_embedded` (đã port). Không có → gọi OCSP qua `ltv` (pure Rust, `ureq`) khi `check_revocation`; mất mạng → `Revocation::Unknown` ("chưa kiểm tra được thu hồi"), như Windows.
- Kết quả cùng kiểu `ChainCheck` với Windows để `kiem_tra.rs` không phân nhánh.

### B. PKCS#11 (7h, nếu go)
- Danh sách module dò theo thứ tự (bit4id đã kiểm ở spike; SafeNet giữ đường dẫn, chưa kiểm — lỗi nạp SafeNet chỉ ghi chẩn đoán, không chặn bit4id); người dùng thêm đường dẫn khác ở Cấu hình (`ky_so.pkcs11_them`):
  - `/Applications/PKIManager-bit4id.app/Contents/Resources/etc/libbit4xpki.dylib`, `/usr/local/lib/libbit4xpki.dylib`
  - `/usr/local/lib/libeTPkcs11.dylib`, `/Library/Frameworks/eToken.framework/Versions/Current/libeToken.dylib`
- Kiểm kiến trúc trước khi nạp (đọc Mach-O header: có `arm64` / universal) → báo "Driver token chỉ có bản Intel, cần bản cho Apple Silicon" thay vì lỗi `dlopen` khó hiểu.
- `liet_ke`: mỗi slot có token → `CKO_CERTIFICATE` → `CertEntry` (thumbprint SHA-1 hex hoa như Windows, `key_provider` = tên module + nhãn token, `source = Pkcs11`). Không login.
- `cach_nhap_pin` = `App` (PKCS#11 cần PIN từ app). Nếu token có `CKF_PROTECTED_AUTHENTICATION_PATH` → login với PIN rỗng (PIN pad).
- `mo(thumbprint, pin)`: mở session, `C_Login(CKU_USER)`, tìm private key cùng `CKA_ID` → `Pkcs11Key: SigningKey`.
- `sign_digest`: RSA `CKM_RSA_PKCS` trên `DigestInfo(SHA-256)‖digest`; ECDSA `CKM_ECDSA` → `ecdsa_raw_to_der`. (Nếu spike thấy token chỉ nhận `CKM_SHA256_RSA_PKCS` thì không dùng được — vì app chỉ có băm; ghi no-go cho token đó.)
- Một `Mutex` cho session (token 1 lệnh / lúc). `con_cam`: `get_slots_with_token` có thumbprint.
- Mã lỗi: `CKR_PIN_INCORRECT` → `PinSai`; `CKR_PIN_LOCKED` → `TokenBiKhoa`; `CKR_DEVICE_REMOVED`/`CKR_TOKEN_NOT_PRESENT`/`CKR_SESSION_HANDLE_INVALID` → `TokenRutRa`.
- PIN giữ trong `Zeroizing<String>`, không ghi log; `C_Logout` + đóng session khi xong lô hoặc lỗi.
- Gọi `C_Finalize` khi thoát app (Drop của nguồn).

### No-go
- `nguon_mac_dinh` macOS = `KhoKhongHoTro` với thông điệp quyết định 2. Bỏ phần B, `cryptoki` gỡ khỏi `Cargo.toml` (một dòng, sửa ở phase này).

## File
- `KS/loi/mat_ma/mac/chuoi_rust.rs` (thay stub).
- `KS/loi/mat_ma/mac/pkcs11.rs` (mới, nếu go). Không `unsafe` (cryptoki đã bọc).
- `KS/loi/nguon_khoa.rs`: **không sửa** (đã trỏ `#[cfg(target_os = "macos")]` vào hàm `mac::nguon()` do 04 khai báo; phase này cài `mac::nguon()` trong `mac/pkcs11.rs`). Nếu không go: `mac::nguon()` trả `KhoKhongHoTro`.
- Không file nào của 05 / 08.

## Steps
1. TDD chuỗi: dùng `thu_pki` dựng gốc giả + trung gian + lá; test với bộ gốc ghim thay bằng gốc giả (hàm nhận danh sách gốc làm tham số; hàm công khai dùng `tin_cay::PINNED_CAS`).
2. Cài `chuoi_rust::validate`; test fixture `word.signed2.pdf` (chứng thư thật về Root G2): chuỗi tin cậy, `at` = giờ TSA.
3. (go) TDD `pkcs11.rs` với **SoftHSM2** trên máy dev (`brew install softhsm`, tạo token, nhập khoá thử của `thu_pki`): test `#[ignore]` đọc `SOFTHSM2_LIB` từ biến môi trường → liệt kê, login, ký, xác minh, PIN sai. Không chạy trên CI (runner không có SoftHSM; có thể thêm sau).
4. (go) Kiểm token thật theo kịch bản spike bước 5–9, nhưng qua `KhoPkcs11` + `ky::sign_pdf`.
5. (go) Adobe Reader macOS + Windows mở file ký trên macOS → hợp lệ; ảnh vào `reports/adobe-macos-token-that/`.

## Tests
- Chuỗi: tin cậy, gốc lạ (không ghim) → không tin, lá hết hạn tại `at`, chữ ký CA sai, thiếu trung gian, vòng lặp. ≥ 7 test, chạy trên macOS CI (module macOS) — các hàm thuần đặt ngoài `cfg` để Windows CI cũng chạy được (chỉ `nguon()` gắn cfg).
- PKCS#11: ≥ 5 test `#[ignore]` SoftHSM; thủ công token thật.

## Success criteria
- Kiểm tra chữ ký trên macOS cho fixture về Root G2 báo "tin cậy" (go hay no-go đều phải đạt).
- (go) File ký trên macOS bằng token thật: Adobe hợp lệ, pyHanko hợp lệ; rút token → lỗi ≤ 10 s.

## Risks
- Driver trả lỗi lạ / `C_Initialize` treo → gọi trong luồng nền có hết thời gian chờ ở tầng lô (phase 09), không gọi trên luồng giao diện.
- Hai module cùng nạp (bit4id + SafeNet) xung đột thư viện PC/SC → nạp lười, chỉ module có slot có token.
- SafeNet macOS chưa kiểm bằng token thật → giới hạn đã biết.
- Tự viết chuỗi CA là code mật mã mới: review riêng (code-reviewer) trước khi đóng phase; so kết quả với Windows CryptoAPI trên cùng bộ file (≥ 5 file thật).
- Rollback: `mac::nguon()` trả `KhoKhongHoTro`.
