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

## Kết quả thực hiện (2026-11-30)
Trạng thái: **code xong; phần B chờ kiểm trên thiết bị thật (token bit4id, Apple Silicon)**. Phần A (chuỗi CA) xong và xanh.

- [x] A. `mac/chuoi_rust.rs`: `validate` / `validate_with` (nhận bộ gốc ghim và hàm lấy thu hồi làm tham số, test không cần mạng). Dựng chuỗi lá → CA (ưu tiên CA ghim, rồi chứng thư kèm trong chữ ký), mỗi cạnh kiểm chữ ký thật (`ltv::issued_and_signed_by`: RSA PKCS#1 / PSS, ECDSA), cấp trên phải có `basicConstraints cA` và (nếu có `keyUsage`) `keyCertSign`, chặn vòng lặp (không lặp chứng thư, tối đa 8 cấp), hiệu lực mọi chứng thư tại `at`. Tin cậy khi dừng ở gốc tự ký trùng DER với Root G1 / G2 ghim; gốc lạ vẫn dựng chuỗi nhưng `trusted = false` (kiem_tra cần chuỗi để đọc dữ liệu thu hồi nhúng `/DSS`). Thu hồi (khi `check_revocation` và chuỗi tin cậy): `ltv::fetch` (OCSP rồi CRL) cho từng chứng thư trừ gốc; bị thu hồi → `Revoked`; không lấy được → `Unknown`.
- [x] Khôi phục đủ chặt ba test mà phase mật mã nới (bỏ `kiem_duoc_chuoi`): ký + xác minh, mẫu pyHanko, dữ liệu thu hồi nhúng.
- [x] B. `mac/pkcs11.rs`: `KhoPkcs11: NguonKhoa`, `KhoaPkcs11: SigningKey`, `nguon()` / `nguon_voi_them(&[PathBuf])`. Danh sách module: đường dẫn người dùng thêm, bit4id (2 đường dẫn), SafeNet (2 đường dẫn, ghi chú "chưa kiểm bằng token thật" trong chẩn đoán khi nạp lỗi). Kiểm kiến trúc Mach-O (thin / fat / fat64) trước `dlopen`: driver chỉ Intel → "Driver token chỉ có bản Intel, cần bản cho Apple Silicon". `liet_ke` không đăng nhập, chỉ duyệt slot đã khởi tạo token, bỏ chứng thư CA lưu trên token; `mo` đăng nhập (PIN pad nếu `CKF_PROTECTED_AUTHENTICATION_PATH`), tìm khoá riêng theo `CKA_ID`, kiểm token có `CKM_RSA_PKCS` / `CKM_ECDSA`. Ký RSA = `CKM_RSA_PKCS` trên `DigestInfo(SHA-256)`; ECDSA = `CKM_ECDSA` + `ecdsa_raw_to_der`. Một `Mutex` quanh phiên. Mã lỗi: `PIN_INCORRECT`→`PinIncorrect`, `PIN_LOCKED`→`PinBlocked`, `DEVICE_REMOVED` / `TOKEN_NOT_PRESENT` / `SESSION_*` / `DEVICE_ERROR`→`TokenRemoved`. `C_Finalize` khi bỏ nguồn (`Drop`), phiên tự logout khi `Drop`.
- [x] Dự phòng chạy: không nạp được module nào, hoặc không có token / chứng thư → `liet_ke` rỗng, chẩn đoán có `mac::pkcs11::CHI_KIEM_TRA_CHU_KY` ("... vẫn kiểm tra chữ ký được"). Màn Ký số (phase giao diện) hiểu danh sách rỗng này là trạng thái "chỉ kiểm tra chữ ký". Kiểm tra chữ ký không phụ thuộc PKCS#11.
- [x] `cryptoki 0.12` thêm vào `[target.'cfg(target_os = "macos")'.dependencies]` (một dòng; Windows không link).
- Test: chuỗi 12 (gồm chứng thư TSA thật về Root G2, dấu thời gian tài liệu thật qua `verify_pdf`), PKCS#11 thuần 7 (module list, Mach-O, ánh xạ lỗi, DigestInfo, không driver, thư viện hỏng, mục chứng thư) + 5 test SoftHSM2 `#[ignore]` (liệt kê, ký ECDSA + xác minh bằng chứng thư + `kiem_tra_truoc`, PIN sai, thiếu PIN, thumbprint lạ). Chạy SoftHSM: `brew install softhsm`, `SOFTHSM2_LIB=/opt/homebrew/lib/softhsm/libsofthsm2.so SOFTHSM2_UTIL=/opt/homebrew/bin/softhsm2-util cargo test --release pkcs11 -- --include-ignored --test-threads=1`.

Quyết định / lệch:
- Giả định spike **go** (không chạy được: thiếu thiết bị). Nếu kiểm thật thấy no-go thì `mac::nguon()` trả `KhoKhongHoTro` (một dòng) và gỡ `cryptoki`; chuỗi CA vẫn giữ.
- Không kiểm `keyUsage` của chứng thư lá trong `validate` (kiem_tra đã chặn bằng `allows_signing` với thông báo riêng; chứng thư TSA có KU khác).
- `nguon()` chưa đọc `ky_so.pkcs11_them` (cấu hình thuộc phase cấu hình): phase đó gọi `nguon_voi_them`. `nguon_khoa.rs` không sửa.
- Không dùng `CKA_ALWAYS_AUTHENTICATE` (đăng nhập theo ngữ cảnh mỗi lần ký): chưa hỗ trợ, nếu token yêu cầu thì lỗi ký hiện thông báo của driver; ghi vào danh mục kiểm.
- Fixture `word.signed2.pdf` ký bằng CA thử của nhánh, không phải chứng thư thật về Root G2; kiểm "tin cậy" thật dùng chứng thư TSA Ban Cơ yếu và `verify/dau-thoi-gian-tai-lieu.pdf`. Chưa có file ký bằng chứng thư người dùng thật về Root G2 trong repo: **so sánh với CryptoAPI trên ≥ 5 file thật** và review mật mã riêng vẫn là việc còn lại.
- Test SoftHSM chỉ dùng một nguồn dùng chung cả tiến trình: nạp lại SoftHSM sau `C_Finalize` trong cùng tiến trình làm sập tiến trình (đặc thù SoftHSM; app chỉ nạp một lần).

### Danh mục kiểm trên thiết bị thật (người dùng: token bit4id TokenME EVO v2, Mac Apple Silicon) — chờ kiểm trên thiết bị thật
1. Cài PKI Manager / driver bit4id bản Apple Silicon. Kiểm: `file /Applications/PKIManager-bit4id.app/Contents/Resources/etc/libbit4xpki.dylib` có `arm64`. Nếu chỉ `x86_64`: app báo "chỉ có bản Intel" (đúng thiết kế) và macOS ở chế độ chỉ kiểm tra chữ ký; ghi lại để quyết định no-go.
2. Cắm token, mở Ký số: danh sách có chứng thư của token (không hỏi PIN lúc liệt kê); `key_provider` ghi "bit4id · <nhãn token>". Rút token: `con_cam` = sai trong ≤ 10 s.
3. Chọn chứng thư, nhập PIN đúng: ký thử (`kiem_tra_truoc`) qua. PIN sai: báo "PIN không đúng", không khoá; (cẩn thận số lần thử còn lại của token). Token trả `CKR_PIN_LOCKED`: báo khoá.
4. Ký một PDF mẫu: `bit4id` có nhận `CKM_RSA_PKCS` trên `DigestInfo` không (nếu báo "Token không hỗ trợ ký trực tiếp trên giá trị băm" thì no-go cho token này). Token có đòi nhập PIN lại cho mỗi lần ký (always-authenticate) không.
5. Ký lô nhiều file một phiên; rút token giữa lô: lô dừng, báo `TokenRemoved` ≤ 10 s, app không treo.
6. File ký: Adobe Reader (macOS và Windows) và `tools/pyhanko_validate.py`: chữ ký hợp lệ, có dấu thời gian TSA (cần thêm tay Root G2 vào Adobe Trusted Certificates).
7. Kiểm tra chữ ký trên macOS cho file thật (Root G2): "chuỗi về Root G2 đã ghim"; so kết quả với Windows trên ≥ 5 file.
8. Nếu có token SafeNet: lặp 2–6 (chưa kiểm; đường dẫn `libeTPkcs11.dylib` giữ từ danh sách mặc định).
