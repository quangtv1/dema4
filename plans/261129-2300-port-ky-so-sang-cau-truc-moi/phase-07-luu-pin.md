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
