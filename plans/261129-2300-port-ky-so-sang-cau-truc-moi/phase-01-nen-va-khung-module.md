# Phase 01 — Nền: khung module, dependency, cfg-gating, CI, thu hồi token (4h)

**Trạng thái:** hoàn thành phần code (2026-11-30); chờ CI Windows + người dùng xác nhận thu hồi token.

## Overview
Tạo khung `KS/` rỗng nhưng biên dịch được trên cả hai HĐH, thêm mọi dependency một lần (để phase sau không chạm `Cargo.toml`), thêm bước CI "Test ký số". Kèm việc của người dùng: thu hồi Bot Token đã lộ.

## Requirements
- **Việc người dùng (người dùng tự làm; chặn phát hành, không chặn code):** thu hồi Bot Token Telegram của nhánh. Telegram vẫn bỏ hẳn. `B:docs/PROJECT_STATUS.md` ghi token đã bị dán vào hội thoại và nhúng vào exe. Vào BotFather → `/revoke` → cấp token mới cho hệ thống nào còn dùng. **Không** copy giá trị token vào plan, code, issue, commit.
- Nhánh `feat/ky-so` từ `main` sau khi `feat/man-dau-d1` merge.
- macOS build không kéo `windows` vào link; Windows build không kéo `cryptoki`.
- `cargo tree -d` ghi lại các crate trùng phiên bản mới phát sinh.

## File
Tạo (rỗng, chỉ doc comment + `mod`):
- `src/chuc_nang/ky_so.rs` — `#![deny(...)]` (quyết định 16), `pub(crate) mod loi; pub(crate) mod gui;`.
- `KS/loi.rs`: `mod loi_ky; mod hang_so; mod pdf; mod mat_ma; mod nguon_khoa; mod ky; mod pin; mod cau_hinh; mod bo_tri; mod lo; mod kiem_tra; mod bao_cao;`.
- `KS/loi/pdf.rs`: `ghi_noi_ban, khoi_chu_ky, doc, doi_ban, quet_chu_ky, hinh_hoc`.
- `KS/loi/mat_ma.rs`: `chung_thu, khoa, cms, tsa, xac_minh, tin_cay, ltv, chuoi`, `#[cfg(test)] thu_pki`, `#[cfg(windows)] win`, `#[cfg(target_os = "macos")] mac`.
- `KS/loi/nguon_khoa.rs`: trait chung (phase 04 điền), `KS/loi/pin.rs` (phase 07).
- `KS/loi/mat_ma/win.rs` (`kho, chuoi, driver, pin_dpapi, ffi_kho, ffi_chuoi, ffi_file, ffi_dpapi`; `ffi_*` có `#[allow(unsafe_code)]`), `KS/loi/mat_ma/mac.rs` (`pkcs11, chuoi_rust, keychain`). Stub `win/kho.rs` và `mac/pkcs11.rs` có `pub fn nguon() -> Box<dyn NguonKhoa>` trả `KhoKhongHoTro`; stub `win/chuoi.rs` và `mac/chuoi_rust.rs` có sẵn chữ ký `validate(..) -> Result<ChainCheck, LoiKy>` trả lỗi "chưa có".
- `KS/gui.rs` + `KS/gui/{man_ky,chon_chung_thu,hop_pin,chay_lo,vi_tri,kiem_tra,tests}.rs`.
- `src/chuc_nang/cau_hinh/gui/hop_cau_hinh/than_ky_so.rs` (rỗng, phase 08 điền).
- `assets/ky_so/ca/` (5 file `.crt` từ `B:certs/`, kèm `NOTICE.md` ghi nguồn ca.gov.vn và SHA-256).
- `tools/pyhanko_validate.py` ← `B:tools/pyhanko_validate.py` (COPY).
- `KS/tests/fixtures/` ← `B:docs/spikes/evidence/S2/{word,xrefstream}.signed2.pdf`, `B:docs/implementation/evidence/ky-so/*.pdf`, `B:fixtures/certs/tsa-ban-co-yeu-02.cer`.

Sửa:
- `src/chuc_nang.rs`: thêm `pub(crate) mod ky_so;`.
- `src/chuc_nang/cau_hinh/gui/hop_cau_hinh.rs`: `mod than_ky_so;` (chưa thêm tab).
- `dema4_rs/Cargo.toml`:
  - chung: `cms = "=0.3.0-rc.2"`, `der = { version = "0.8", features = ["std","oid"] }`, `x509-cert = { version = "0.3", default-features = false, features = ["std"] }`, `x509-tsp = "=0.2.0-rc.0"`, `x509-ocsp = "=0.3.0-rc.1"`, `spki = "0.8"`, `ecdsa = { version = "0.17", features = ["der","digest"] }`, `p256`/`p384 = { version = "0.14", default-features = false, features = ["ecdsa","pkcs8","std"] }`, `sha1 = "0.11"`, `zeroize = "1"`, `base64ct = { version = "1", features = ["alloc"] }`, `lopdf = { version = "0.47", default-features = false }`, `pdf-writer = "0.15"`, `subsetter = "0.2"`, `ttf-parser = "0.25"`, `miniz_oxide = "0.8"`, `image = { version = "0.25", default-features = false, features = ["png","jpeg"] }`.
  - `rsa` / `sha2`: lõi ký cần `rsa 0.10` + `sha2 0.11`; main dùng `rsa 0.9` + `sha2 0.10` cho trạm license. **Không** nâng trạm license trong plan này. Thêm alias `rsa010 = { package = "rsa", version = "0.10", ... }`, `sha2_011 = { package = "sha2", version = "0.11" }` và chỉ dùng trong `KS/`. Ghi lý do ở comment Cargo.
  - `[target.'cfg(windows)'.dependencies]`: `windows = { version = "0.62", features = ["Win32_Foundation","Win32_Security_Cryptography","Win32_Storage_FileSystem","Win32_UI_Shell"] }` (đã có 0.62.2 trong `Cargo.lock`).
  - `[target.'cfg(target_os = "macos")'.dependencies]`: `cryptoki` (bản ổn định mới nhất lúc spike; ghi phiên bản từ phase 02), `security-framework = "3"` (đã có 3.7 trong lock).
  - `[dev-dependencies]`: `x509-cert` features `builder` (dựng PKI thử).
- `.github/workflows/build.yml`: thêm bước sau "Test tách văn bản":
  ```yaml
  - name: Test ký số
    shell: bash
    run: |
      cargo test --release -- chuc_nang::ky_so 2>&1 | tee test-ky-so.log
      grep -Eq 'test result: ok\. [1-9][0-9]* passed' test-ky-so.log
  ```
  Phase 01 thêm một test khói `chuc_nang::ky_so::loi::tests::khung_bien_dich` để bước này không rỗng.

## Steps
1. Người dùng: thu hồi token (BotFather `/revoke`) (ghi "đã làm, ngày" vào `reports/`, không ghi token).
2. Tạo nhánh; thêm dependency; `cargo build --release` macOS; `cargo tree -d > reports/cargo-tree-trung-lap.txt` (chỉ ghi tên crate + phiên bản).
3. Tạo khung file + test khói; `cargo test --release -- chuc_nang::ky_so`.
4. Kiểm cfg-gating: `cargo tree -e normal --target aarch64-apple-darwin | grep -c "windows v0.62"` = 0; `--target x86_64-pc-windows-msvc | grep -c cryptoki` = 0.
5. Đẩy nhánh, chạy CI bằng `workflow_dispatch` trên `feat/ky-so` (không push main). Hai job xanh.

## Tests
- Test khói biên dịch (1 test). CI hai HĐH.
- Thời gian build release so với main: ghi lại (cảnh báo nếu tăng > 30 %).

## Success criteria
- CI macOS + Windows xanh, bước "Test ký số" khớp ≥ 1 test.
- Không đổi hành vi app (màn Ký số vẫn là D1 đang phát triển).
- Người dùng xác nhận đã thu hồi token.

## Risks
- Trùng `rsa`/`sha2`/`der`/`spki` hai phiên bản → tăng thời gian build, nhầm import. Giảm: alias tên rõ, chỉ dùng trong `KS/`. Nâng trạm license lên `rsa 0.10` để gộp là việc riêng sau.
- Crate RC bị yank → ghim `=` và commit `Cargo.lock`.
- Rollback: revert một commit (chỉ thêm file + dependency).

## Kết quả thực hiện (2026-11-30)
- [x] Khung `KS/` biên dịch được; test khói `chuc_nang::ky_so::loi::tests::khung_bien_dich` xanh (kiểm 5 file CA nhúng là PEM).
- [x] Dependency thêm một lần ở `Cargo.toml`; `Cargo.lock` chỉ thêm, không đổi phiên bản crate sẵn có.
- [x] cfg-gating: `cargo tree -e normal --target aarch64-apple-darwin | grep -c "windows v0.62"` = 0; `--target x86_64-pc-windows-msvc | grep -c cryptoki` = 0 (xem lệch bên dưới).
- [x] Bước CI "Test ký số" thêm vào `.github/workflows/build.yml`.
- [x] `reports/cargo-tree-trung-lap.txt` (crate trùng phiên bản), `reports/thu-hoi-bot-token-telegram.md` (việc của người dùng, chưa xác nhận).
- [ ] CI macOS + Windows xanh trên `feat/ky-so` (controller chạy `workflow_dispatch`).
- [ ] Người dùng xác nhận đã thu hồi token.

Lệch so với kế hoạch / quyết định:
- `cryptoki` chưa thêm vào `Cargo.toml` (phiên bản chốt sau spike macOS); phase 06 thêm đúng một dòng ở khối `cfg(target_os = "macos")`. `security-framework = "3"` đã thêm.
- Thêm `getrandom03` (bí danh của `getrandom 0.3`; main dùng 0.2 cho license) vì lõi mật mã của nhánh gọi `getrandom::fill`.
- Không tạo hàm stub `nguon()` / `validate()` trong `win/kho.rs`, `mac/pkcs11.rs`, `win/chuoi.rs`, `mac/chuoi_rust.rs`: chưa có kiểu `NguonKhoa` / `ChainCheck`, nên file chỉ có doc comment, phase 04/05/06 điền. Mọi khai báo `mod` đã đủ nên các phase sau không sửa file `mod` hay `Cargo.toml` (trừ dòng `cryptoki`).
- Thêm dòng bỏ qua trong `.gitignore` cho `*.pdf` trong `KS/tests/fixtures/` (gốc đang chặn mọi `*.pdf`). Chép thêm `word-hybrid-xref.pdf`, `table-xref.pdf`, `xref-stream.pdf` (mẫu 3 kiểu xref cho test ghi nối bản).
- `ky_so.rs` mở `#![allow(dead_code)]` tới khi màn Ký số được nối vào app (code lõi chưa có nơi gọi nên clippy sẽ báo); gỡ khi ghép nối.
- `assets/ky_so/ca/NOTICE.md` ghi SHA-256 của bản DER (đúng giá trị ghim trong code, đã kiểm bằng openssl).
- Thời gian build: lần đầu thêm dependency ~4 phút 54 giây (biên dịch crate mới + test); chưa so với main sạch.
