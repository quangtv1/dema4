# Phase 07 — Lưu PIN: DPAPI (Windows) / Keychain (macOS) (5h)

## Overview
Lưu mã PIN theo chứng thư, chỉ khi người dùng bật "Nhớ mã PIN". Một trait, hai cài đặt theo HĐH. Port `B:crates/smks-crypto/src/pin_vault.rs` (123, 2 test) + `pin_vault/ffi.rs` (70) cho Windows; Keychain là code mới.

## Requirements
- `KS/loi/pin.rs`:
  ```rust
  pub trait KhoPin: Send + Sync {
      fn doc(&self, thumbprint: &str) -> Option<Zeroizing<String>>;   // lỗi giải mã → None + xoá mục hỏng
      fn luu(&self, thumbprint: &str, pin: &str) -> Result<(), LoiKy>; // check_pin trước
      fn xoa(&self, thumbprint: &str) -> Result<(), LoiKy>;
      fn xoa_het(&self) -> Result<usize, LoiKy>;                       // nút "Xoá PIN đã lưu"
      fn co(&self, thumbprint: &str) -> bool;
  }
  pub fn kho_pin() -> Box<dyn KhoPin>;
  ```
- Khoá = thumbprint chuẩn hoá (trim, hex hoa). PIN 4–32 ký tự, không ký tự điều khiển (giữ `check_pin` của nhánh).
- **Windows:** DPAPI `CryptProtectData` phạm vi người dùng hiện tại, entropy `"SaoMai-KySo/pin/<THUMBPRINT>"` (giữ như nhánh để PIN lưu bởi bản Ký số 1.5 trên cùng máy không bị đổi định dạng — không cần đọc lại file của bản kia). Bản mã base64 lưu ở `<goc_du_lieu>/ky_so_pin.json` (`{"<thumbprint>": "<base64>"}`), **không** trong `.dema4_saomai.cfg` (cấu hình có thể bị chép / gửi khi hỗ trợ).
- **macOS:** Keychain generic password qua `security-framework` (`set_generic_password` / `get_generic_password` / `delete_generic_password`), service `vn.saomai.dema4.ky-so.pin`, account = thumbprint. Không file nào trên đĩa của app.
- Không bao giờ: ghi PIN vào log / `eprintln!` / thông báo lỗi / `Debug` (struct chứa PIN tự cài `Debug` che), cấu hình, phiên, Gần đây, thống kê trạm.
- PIN sai khi dùng PIN đã lưu → gọi `xoa(thumbprint)` ngay, báo "Mã PIN đã lưu không đúng, đã xoá; hãy nhập lại". Không tự thử lại (tránh khoá token).
- Không bật "Nhớ mã PIN" → không gọi `luu`; PIN chỉ sống trong bộ nhớ (`Zeroizing`) tới hết lô.
- Windows chỉ cần PIN do app nhập khi "Nhớ mã PIN" bật (để có PIN mà lưu); tắt thì để middleware hỏi như nhánh. `KhoWindows::cach_nhap_pin` trả `App` khi `KhoPin::co` hoặc ô "Nhớ" bật — logic này đặt ở lô (09), không sửa `kho.rs` của 05.

## File
| Nhánh | Main | Cách | Test |
|---|---|---|---|
| `B:crates/smks-crypto/src/pin_vault.rs` | `KS/loi/mat_ma/win/pin_dpapi.rs` (`seal`/`open`/`check_pin`; bỏ `seal_secret`/`open_secret` của Telegram) | ADAPT | 2 (bỏ phần secret) |
| `B:crates/smks-crypto/src/pin_vault/ffi.rs` | `KS/loi/mat_ma/win/ffi_dpapi.rs` | COPY | — |
| — | `KS/loi/mat_ma/mac/keychain.rs` | mới | mới |
| — | `KS/loi/pin.rs` (trait, `kho_pin()`, kho JSON Windows, kho trong bộ nhớ cho test) | mới | mới |

## Steps
1. Test trait trước bằng `KhoPinBoNho` (`#[cfg(test)]`): lưu / đọc / xoá / xoá hết / PIN không hợp lệ / thumbprint thường-hoa.
2. Windows: port `pin_dpapi` + 2 test; kho JSON ghi nguyên tử (`chung/ghi_file.rs` nếu có hàm phù hợp — kiểm khi làm); test vòng: lưu → file không chứa chuỗi PIN → đọc lại đúng → thumbprint khác không giải được.
3. macOS: `keychain.rs`; test `#[ignore]` (Keychain trên CI có thể hỏi quyền) chạy tay: lưu → `security find-generic-password -s vn.saomai.dema4.ky-so.pin` thấy mục → xoá.
4. Test "không lộ PIN": format `Debug` của mọi struct có PIN không chứa PIN mẫu.

## Tests
- Port 2 (DPAPI round-trip gắn thumbprint; PIN ngắn / ký tự điều khiển). Bỏ test `secrets_round_trip…` (Telegram).
- Mới ≥ 6 (trait bộ nhớ, file JSON không chứa PIN, mục hỏng tự xoá, `Debug` che PIN, Keychain `#[ignore]`).

## Success criteria
- Windows CI: test DPAPI xanh. macOS: test trait xanh, Keychain chạy tay đạt.
- `grep -r "<PIN mẫu>"` trong thư mục dữ liệu app sau một lần ký thử: không thấy (kiểm ở phase 13).

## Risks
- **Rủi ro chấp nhận (người dùng chốt):** ai đăng nhập được tài khoản HĐH của người dùng thì ký được không cần PIN (DPAPI / Keychain mở theo phiên đăng nhập). Giảm: mặc định tắt, gắn theo thumbprint, nút xoá, hướng dẫn ghi rõ "chỉ bật trên máy riêng".
- Keychain hỏi "cho phép truy cập" mỗi lần nếu binary không ký code (đổi chữ ký mỗi bản build) → người dùng bấm "Luôn cho phép"; ghi hướng dẫn.
- Rollback: `kho_pin()` trả kho rỗng (không lưu gì), ẩn ô "Nhớ mã PIN".

## Kết quả thực hiện (2026-11-30)
- [x] `KS/loi/pin.rs`: trait `KhoPin`, `kho_pin()`, `check_pin`, `chuan_hoa_thumbprint`, `sau_loi_pin_da_luu` (PIN sai / token khoá → `xoa`, đổi thông báo thành "Mã PIN đã lưu không đúng, đã xoá; hãy nhập lại."; lỗi khác giữ nguyên PIN và lỗi). `KhoPinTep<M: MaHoaPin>` (file JSON `ky_so_pin.json` ở `du_lieu_an::goc_du_lieu()`, ghi nguyên tử bằng `chung::ghi_file::ghi_an_toan`, mutex nội bộ), `KhoPinBoNho` (`#[cfg(test)]`), kho rỗng cho HĐH khác.
- [x] Windows: `win/ffi_dpapi.rs` (DPAPI, `unsafe` có SAFETY) + `win/pin_dpapi.rs` (`PinDpapi: MaHoaPin`, entropy `SaoMai-KySo/pin/<THUMBPRINT>` như bản cũ, Base64). `KhoWindows::cach_nhap_pin` trả `App` khi `kho_pin().co(thumbprint)`, ngược lại `Middleware`.
- [x] macOS: `mac/keychain.rs` (`KhoKeychain`, service `vn.saomai.dema4.ky-so.pin`, account = thumbprint hoa). Chạy tay đạt trên máy này (`cargo test --release keychain -- --include-ignored`): lưu / đọc / xoá / xoá hết.
- Test: 8 trong `pin.rs` (bộ nhớ, chuẩn hoá thumbprint, PIN không hợp lệ, file không chứa PIN rõ + khoá theo thumbprint, mục hỏng tự xoá + file hỏng, xoá hết, PIN sai xoá PIN đã lưu, `Debug` không lộ PIN); 2 DPAPI (Windows CI); 2 Keychain (1 `#[ignore]`).
- [x] Kiểm kiểu code Windows bằng crate tạm ngoài repo: `cargo clippy --tests --target x86_64-pc-windows-msvc` sạch.
- [ ] CI Windows xanh: test DPAPI (controller).

Quyết định / lệch:
- Mã hoá tách khỏi lưu file (trait `MaHoaPin`) để kho JSON kiểm được trên macOS bằng bộ mã hoá giả; chỉ `PinDpapi` là Windows.
- `check_pin` ở `pin.rs` (dùng chung hai HĐH), lỗi mang mã `PinIncorrect`. Bỏ `seal_secret` / `open_secret` (Telegram). Lỗi DPAPI chỉ ghi mã HRESULT, không kèm dữ liệu.
- Keychain `co()` tra danh sách account bằng `ItemSearchOptions` (chỉ thuộc tính, không đọc nội dung PIN) nên không bật hộp hỏi quyền chỉ để biết có hay không; `xoa_het` xoá từng account của service.
- Việc đổi `cach_nhap_pin` làm ở `kho.rs` (brief), không ở lô. Ô "Nhớ mã PIN" bật mà chưa có PIN đã lưu: lô (phase lô ký) quyết định nhập PIN bằng app lần đầu để có PIN mà `luu`.
- Việc còn cho phase lô ký: gọi `sau_loi_pin_da_luu` khi dùng PIN đã lưu mà `mo` / `kiem_tra_truoc` lỗi; chỉ `luu` khi ô "Nhớ" bật và `kiem_tra_truoc` thành công; kiểm `grep` PIN mẫu trong log / cấu hình / phiên.
- Chờ kiểm trên thiết bị thật: Windows (DPAPI với token bit4id: bật nhớ, ký lần hai không hỏi; xoá PIN → hỏi lại); Keychain với bản chưa ký mã (có hộp hỏi quyền).
