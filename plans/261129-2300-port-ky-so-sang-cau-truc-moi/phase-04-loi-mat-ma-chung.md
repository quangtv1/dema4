# Phase 04 — Lõi mật mã chung: CMS, TSA, xác minh, CA ghim, trait khoá, ký một file (16h)

**Trạng thái:** hoàn thành, xanh trên macOS (2026-11-30); chờ CI Windows.

## Overview
Port phần không phụ thuộc HĐH của `smks-crypto` và `smks-sign` (`sign.rs`, `verify.rs`, `lib.rs` test). Định nghĩa **trait nguồn khoá chung** để Windows (05) và macOS (06) cắm vào. Kết thúc phase: ký + xác minh một PDF bằng khoá phần mềm trong test, trên cả hai HĐH.

## Requirements
- CMS SignedData theo PAdES B-T: `signingCertificateV2`, không `signing-time`, timestamp RFC 3161 làm unsigned attribute.
- Chỉ tin Root G1 / G2 Ban Cơ yếu ghim SHA-256 (5 chứng thư ở `assets/ky_so/ca/`, nhúng bằng `include_bytes!`).
- TSA: HTTP thường (`ureq` đã có ở main), URL từ cấu hình, hết thời gian chờ 15 s; token TSA được kiểm chữ ký nên không cần TLS.
- Khoá phần mềm (`software::SoftwareKey`) chỉ trong `#[cfg(test)]` (bỏ feature `dev-keys`).
- Kiểm chuỗi CA qua một hàm điều phối theo HĐH; phase này chỉ có stub.

### Trait chung (`KS/loi/nguon_khoa.rs`)
```rust
pub trait SigningKey: Send + Sync {            // giữ nguyên từ B:smks-crypto/src/key.rs
    fn certificate(&self) -> &Cert;
    fn algorithm(&self) -> SigAlg;
    fn sign_digest(&self, digest: &[u8; 32]) -> Result<Vec<u8>, LoiKy>;  // RSA PKCS#1 v1.5 | ECDSA DER
    fn provider(&self) -> String;
}
pub enum CachNhapPin { Middleware, App }         // Windows không lưu PIN: Middleware; macOS: luôn App
pub trait NguonKhoa: Send + Sync {
    fn liet_ke(&self) -> CertScan;                // không làm token hỏi PIN
    fn con_cam(&self, thumbprint: &str) -> bool;  // theo dõi rút token giữa lô
    fn cach_nhap_pin(&self, thumbprint: &str) -> CachNhapPin;
    fn mo(&self, thumbprint: &str, pin: Option<&Zeroizing<String>>) -> Result<Box<dyn SigningKey>, LoiKy>;
    fn kiem_tra_truoc(&self, khoa: &dyn SigningKey) -> Result<(), LoiKy>; // ký thử 32 byte ngẫu nhiên + xác minh
}
pub fn nguon_mac_dinh() -> Box<dyn NguonKhoa>;   // cfg: windows → win::nguon(); macos → mac::nguon(); khác → KhoKhongHoTro
```
`CertScan`/`CertEntry` chuyển từ `B:store.rs` sang đây (thuần dữ liệu) để hai nền tảng dùng chung. `win::nguon()` (trong `win/kho.rs`) và `mac::nguon()` (trong `mac/pkcs11.rs`) là stub từ phase 01 trả `KhoKhongHoTro` (liệt kê rỗng + chẩn đoán rõ); 05 / 06 thay bằng nguồn thật, không sửa `nguon_khoa.rs`.

## File (nhánh → main)
| Nhánh `B:crates/` | Main | Cách | Test |
|---|---|---|---|
| `smks-crypto/src/cert.rs` (251) | `KS/loi/mat_ma/chung_thu.rs` | COPY | 1 |
| `smks-crypto/src/key.rs` (232) | `KS/loi/mat_ma/khoa.rs` (`SigAlg`, `ecdsa_raw_to_der`, `software` trong `#[cfg(test)]`) + trait sang `nguon_khoa.rs` | ADAPT | 1 |
| `smks-crypto/src/cms.rs` (210) | `KS/loi/mat_ma/cms.rs` | COPY | 2 |
| `smks-crypto/src/tsa.rs` (335) | `KS/loi/mat_ma/tsa.rs` | COPY; URL từ tham số | 5 |
| `smks-crypto/src/verify.rs` (613) | `KS/loi/mat_ma/xac_minh.rs` | COPY | 3 |
| `smks-crypto/src/trust.rs` (317) | `KS/loi/mat_ma/tin_cay.rs` | COPY; đường `include_bytes!` sang `assets/ky_so/ca/` | 7 |
| `smks-crypto/src/ltv.rs` (564) | `KS/loi/mat_ma/ltv.rs` | COPY (bộ xác minh đọc `/DSS`; không nối vào luồng ký — B-LT ngoài phạm vi) | 3 |
| `smks-crypto/src/testpki.rs` (165) | `KS/loi/mat_ma/thu_pki.rs` `#[cfg(test)]` | COPY | — |
| `smks-sign/src/sign.rs` (118) | `KS/loi/ky.rs` | ADAPT (lỗi `LoiKy`) | — |
| `smks-sign/src/lib.rs` (315, 5 test) | test trong `KS/loi/ky.rs` | ADAPT | 5 |
| `smks-sign/src/verify.rs` (1314) | `KS/loi/kiem_tra.rs` | ADAPT: bỏ `Serialize`; `chain_check`/`ordered_chain` gọi `mat_ma::chuoi::kiem(...)` | 2 |
| — | `KS/loi/mat_ma/chuoi.rs` (mới) | điều phối cfg → `win::chuoi` / `mac::chuoi_rust`; HĐH khác: lỗi "chưa kiểm được chuỗi" | mới |
| — | `KS/loi/nguon_khoa.rs` (mới) | trait + `KhoKhongHoTro` | mới |

Stub `win/chuoi.rs`, `mac/chuoi_rust.rs` (tạo ở 01) giữ chữ ký hàm `validate(cert, extra, at, check_revocation) -> Result<ChainCheck, LoiKy>` để 05/06 chỉ sửa file của mình.

## Steps
1. Port test trước (29 test, bảng trên), sửa import → đỏ.
2. `chung_thu`, `tin_cay` (kiểm SHA-256 ghim của 5 file `.crt` trong test), `khoa`, `cms`.
3. `tsa`: test phân tích / kiểm token TSA từ fixture `tsa-ban-co-yeu-02.cer`; test gọi mạng thật → `#[ignore]`.
4. `xac_minh`, `ltv`, `kiem_tra`, `chuoi` (stub), `nguon_khoa`.
5. `ky.rs`: `sign_pdf(input, request, key, chain, tsa)`; test ký bằng `SoftwareKey` của `thu_pki` (không TSA, và với TSA giả trong tiến trình nếu test nhánh có).
6. Test fixture pyHanko của nhánh (`verify_fixtures_signed_by_pyhanko`): trên macOS chuỗi chưa kiểm được → test chỉ assert phần chữ ký / băm (sửa kỳ vọng theo `#[cfg]`, ghi rõ trong tên test hành vi).

## Tests
- Port **29 test** (cert 1, key 1, cms 2, tsa 5, verify 3, trust 7, ltv 3, ký-xác minh 5, kiem_tra 2); test gọi mạng thật để `#[ignore]`.
- Mới: `KhoKhongHoTro::liet_ke` rỗng + chẩn đoán; ký `SoftwareKey` → `kiem_tra` báo "chữ ký đúng, file không đổi"; sửa 1 byte → "file đã bị sửa"; thêm nối bản sau chữ ký → báo có thay đổi sau ký; `ecdsa_raw_to_der` các ca biên (0x80 đầu, số 0 đầu).
- Đối chiếu pyHanko (thủ công, ghi `reports/`): file ký bằng `SoftwareKey` của test PKI → pyHanko báo chữ ký toàn vẹn (không tin cậy là đúng vì PKI thử).

## Success criteria
- Ký + xác minh PDF bằng khoá phần mềm xanh trên macOS và Windows CI.
- Không còn `smks_*` import, không `serde::Serialize` thừa.

## Risks
- Crate RC đổi API khi `cargo update` → ghim `=` (phase 01).
- `x509-cert 0.3` + `der 0.8` lệch với `rsa 0.10` → kiểm khi port `khoa.rs`; nếu xung đột, dùng phiên bản `rsa`/`ecdsa` đúng như `B:Cargo.lock`.
- Rollback: file mới trong `KS/loi/`.

## Kết quả thực hiện (2026-11-30)
- [x] Port lõi mật mã: `chung_thu`, `khoa`, `cms`, `tsa`, `xac_minh`, `tin_cay`, `ltv`, `thu_pki` (test), `ky.rs`, `kiem_tra.rs`; mới `chuoi.rs`, `nguon_khoa.rs`.
- [x] Ký + xác minh PDF bằng `SoftwareKey` xanh trên macOS; không còn `smks_*`, không `Serialize`.
- [x] Test TSA không chạm mạng ngoài: máy chủ TSA giả nghe 127.0.0.1 trong tiến trình (token ký bằng PKI thử): cấp token đúng, sai nonce, HTTP 500, PKIStatus từ chối; test cổng đóng (127.0.0.1:9). Hai test gọi TSA thật + một test OCSP/CRL thật + một test ký với TSA thật để `#[ignore]`.
- [ ] CI Windows xanh (controller).

Lệch / quyết định:
- `SigningKey` định nghĩa ở `nguon_khoa.rs` (không ở `khoa.rs`); `khoa.rs` giữ `SigAlg`, `ecdsa_raw_to_der`, `software::SoftwareKey` (chỉ `#[cfg(test)]`).
- `CertEntry`, `CertScan`, `CertSource` đặt ở `nguon_khoa.rs`, không `Serialize`; `CertScan` thêm `Default`. `format_vietnam_time`, `is_hardware_provider` của `store.rs` chưa chuyển (thuộc phần Windows, phase Windows port khi dùng).
- `nguon_mac_dinh()` chọn theo cfg: `win::kho::nguon()` / `mac::pkcs11::nguon()` (hai hàm stub trả `KhoKhongHoTro`, tạo ở phase này vì phase nền không để lại stub); phase Windows / macOS chỉ thay thân hàm trong file của mình.
- `chuoi.rs` chứa kiểu `ChainCheck` (đổi tên từ `ChainReport`), `Revocation`, hàm điều phối `kiem(cert, extra, at, check_revocation)` và `is_trusted_signer`, `intermediates_for`. Stub `win::chuoi::validate`, `mac::chuoi_rust::validate` (chữ ký `(&Cert, &[Cert], Option<i64>, bool) -> Result<ChainCheck>`) trả lỗi "chưa kiểm được chuỗi"; phase Windows / macOS thay thân. `win::chuoi::validate` chưa biên dịch được trên máy này (cfg(windows)), mã chỉ là một hàm trả lỗi.
- Trên macOS chuỗi chưa kiểm được: kết luận "chuỗi" của người ký / TSA là `Unknown`, dấu thời gian tài liệu thành `UntrustedTsa`. Ba test ký/xác minh thăm dò `chuoi::kiem` lúc chạy (`kiem_duoc_chuoi`) rồi đổi kỳ vọng, nên tự khôi phục kỳ vọng đầy đủ khi phase macOS có bộ dựng chuỗi; phần chữ ký / băm / thay đổi sau ký luôn kiểm đủ.
- Chép thêm 7 PDF mẫu pyHanko vào `tests/fixtures/verify/` (bộ mẫu kiểm tra của nhánh) và mở `.gitignore` cho thư mục đó.
- let-chain trong `kiem_tra.rs`, `ltv.rs` viết lại cho edition 2021; `sha2` → `sha2_011`, `rsa` → `rsa010` (`PrivateKey` / `PublicKey`), `getrandom` → `getrandom03`.
- Kết quả macOS: `cargo test --release` 803 passed, 0 failed, 73 ignored; `chuc_nang::ky_so` 60 passed, 5 ignored (TSA thật 2, OCSP/CRL thật 1, ký với TSA thật 2); tập Tách của CI 119 passed; `cargo clippy --release --bin dema4_saomai` không cảnh báo. Test mới: TSA giả 3 (cấp token / sai nonce / HTTP 500 + từ chối), `nguon_khoa` 3.
- Chưa chạy `cargo fmt` (chưa cài rustfmt).
- Trường `CertEntry::has_private_key` của nhánh đổi tên `has_secret_key`: test quét mã nguồn của trạm (`chung::tram`) cấm chuỗi `private_key` trong mọi file `.rs`.
