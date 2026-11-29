# Phase 02 — Spike macOS PKCS#11, go/no-go (6h)

## Overview
Chứng minh ký được bằng token thật trên macOS qua PKCS#11 trước khi đầu tư phase 06. Code spike là chương trình tạm trong scratchpad, **không** vào repo. Kết quả: báo cáo `reports/spike-macos-pkcs11-ket-qua-report.md` + quyết định go / no-go.

## Requirements
- **Phần cứng (có sẵn):** token Ban Cơ yếu **bit4id TokenME EVO v2** (chứng thư về Root G2) + máy Mac của người dùng (cần arm64 — bản phát hành là arm64; ghi kiến trúc máy vào báo cáo). Spike chỉ chạy với bit4id. **SafeNet hoãn** tới khi có token SafeNet: không chặn phát hành; module SafeNet giữ trong danh sách dò nhưng ghi "chưa kiểm".
- Driver: bit4id Universal Middleware cho macOS; SafeNet Authentication Client (SAC) cho macOS. Đường dẫn module đã biết (cần xác nhận trên máy thật):
  - bit4id: `/Applications/PKIManager-bit4id.app/Contents/Resources/etc/libbit4xpki.dylib` (và có thể `/usr/local/lib/libbit4xpki.dylib`).
  - SafeNet: `/usr/local/lib/libeTPkcs11.dylib` (thường là symlink tới `/Library/Frameworks/eToken.framework/Versions/Current/libeToken.dylib`).
- Thư viện: `cryptoki` (Rust, nạp module bằng `libloading`).

## Steps (spike)
1. `file <dylib>`: kiến trúc phải có `arm64` (universal hoặc arm64). Chỉ `x86_64` → app arm64 **không nạp được** (Rosetta không trộn kiến trúc trong một tiến trình) → no-go cho loại token đó.
2. `Pkcs11::new(path)` + `initialize(CInitializeArgs::OsThreads)`; `get_slots_with_token()`; in `TokenInfo` (nhãn, hãng, cờ `CKF_PROTECTED_AUTHENTICATION_PATH`, `CKF_LOGIN_REQUIRED`).
3. Session đọc, không login: `find_objects([Class(CERTIFICATE)])` → lấy `CKA_VALUE` (DER), `CKA_ID`. Dựng thumbprint SHA-1 như Windows để khớp khoá PIN đã lưu.
4. Login `CKU_USER` với PIN (nhập từ stdin, không in). Tìm `CKO_PRIVATE_KEY` cùng `CKA_ID`.
5. Ký băm:
   - RSA: `CKM_RSA_PKCS` trên `DigestInfo(SHA-256) ‖ hash` (19 byte tiền tố DER + 32 byte) → chữ ký PKCS#1 v1.5. Đối chiếu: thử cả `CKM_SHA256_RSA_PKCS` trên dữ liệu thô (để biết token hỗ trợ cách nào).
   - ECDSA (nếu có): `CKM_ECDSA` trên 32 byte băm → `r‖s` → `ecdsa_raw_to_der` (đã có trong `B:crates/smks-crypto/src/key.rs`).
6. Xác minh chữ ký bằng khoá công khai trong chứng thư (crate `rsa`/`p256`).
7. Ký một PDF thật end-to-end bằng lõi của nhánh (`git worktree` detached của `origin/dema4_kyso`, thay `StoreKey` bằng khoá PKCS#11 tạm trong spike) → kiểm pyHanko + Adobe Reader macOS.
8. Rút token giữa hai lần `C_Sign`: đo thời gian trả lỗi (`CKR_DEVICE_REMOVED`, `CKR_SESSION_HANDLE_INVALID`…) và xem có treo không.
9. Sai PIN một lần: mã lỗi `CKR_PIN_INCORRECT`; đọc `CKF_USER_PIN_COUNT_LOW` (không thử tới mức khoá token).
10. Ghi nhận: macOS có tự thấy token qua CryptoTokenKit không (`security list-smartcards`, `sc_auth identities`). Chỉ ghi lại làm phương án dự phòng (Security.framework `SecKeyCreateSignature`), không làm trong plan này.

## Tiêu chí go / no-go
**Go** (với token bit4id) khi đủ cả 6:
1. Module nạp được trong tiến trình arm64.
2. Liệt kê được chứng thư không cần PIN.
3. Login bằng PIN do app đưa vào (không cần hộp PIN của hãng).
4. Ký RSA (hoặc ECDSA) băm SHA-256 và xác minh đúng.
5. PDF ký trên macOS qua pyHanko hợp lệ và Adobe Reader báo hợp lệ.
6. Rút token → lỗi trong ≤ 10 s, không treo tiến trình.

**Kết luận:**
- bit4id go → phase 06 đủ (12h). SafeNet: giữ đường dẫn module, chưa kiểm (giới hạn đã biết).
- bit4id no-go → **no-go**: phase 06 chỉ làm chuỗi CA thuần Rust (cần cho Kiểm tra chữ ký trên macOS) + `NguonKhoaKhongHoTro` (5h). Màn Ký số macOS: "Ký số trên macOS chưa hỗ trợ token này. Vẫn kiểm tra chữ ký được ở tab Kiểm tra."

## Files
- Không sửa repo. Code spike trong `<scratchpad>/spike-pkcs11/` (Cargo riêng). Worktree đọc nhánh tạo ở scratchpad, xoá sau khi xong (`git worktree remove`).
- Tạo: `plans/261129-2300-port-ky-so-sang-cau-truc-moi/reports/spike-macos-pkcs11-ket-qua-report.md` (đường dẫn module, kiến trúc, cơ chế ký hỗ trợ, mã lỗi, ảnh Adobe, kết luận). **Không** ghi PIN, số serial đầy đủ, tên chủ chứng thư (che bớt).

## Tests
Thủ công theo bước. pyHanko: `~/.claude/skills/.venv/bin/python3 -I tools/pyhanko_validate.py <file>`.

## Success criteria
Báo cáo có bảng 6 tiêu chí cho bit4id trên máy Mac của người dùng (và Windows làm đối chứng), kết luận go / no-go do người dùng duyệt.

## Risks
- Mac của người dùng là Intel → không chứng minh được arm64; cần mượn máy Apple Silicon trước khi kết luận go cho bản phát hành arm64.
- SafeNet chưa kiểm → có thể lỗi ở máy khách dùng SafeNet; ghi giới hạn đã biết trong ghi chú phát hành.
- Driver Ban Cơ yếu bản macOS không phát hành chính thức (chưa tìm thấy trên ca.gov.vn); driver bit4id chung có thể không nhận profile của TokenME EVO v2 cấp bởi Ban Cơ yếu. Đây chính là điều spike phải trả lời.
- Nếu sau này bản macOS được ký + notarize với hardened runtime: phải thêm entitlement `com.apple.security.cs.disable-library-validation` để nạp dylib của hãng. Bản hiện tại CI chỉ `cargo build`, không hardened runtime.
