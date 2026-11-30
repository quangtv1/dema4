# Quy chuẩn mã nguồn sohoa-sm

## Cấu trúc thư mục `src/`

| Thư mục | Chứa | Được dùng |
|---|---|---|
| `app/` | vỏ ứng dụng: cửa sổ, chuyển màn, trang chủ, giới thiệu, trợ giúp | mọi thứ |
| `chuc_nang/<ten>/core/` | xử lý của 1 chức năng — không dùng egui | `chung` |
| `chuc_nang/<ten>/gui/` | màn hình của 1 chức năng | `core` của chính nó, `giao_dien`, `chung` |
| `giao_dien/` | UI dùng chung (≥ 2 chức năng dùng): chủ đề, widget, biểu tượng | `chung` |
| `chung/` | lõi dùng chung: PDF, kho, cấu hình, license — không dùng egui | crate ngoài |

Phụ thuộc một chiều: `app → chuc_nang/* → giao_dien → chung`. Chức năng không `use` chức năng khác
(ngoại lệ: `chuc_nang/cau_hinh` đọc kiểu cấu hình của từng chức năng). Thứ hai chức năng cùng cần → đưa xuống `giao_dien` / `chung`.
Các ngoại lệ còn lại và hướng gỡ: `docs/system-architecture.md`.

## Đặt tên

- Tiếng Việt không dấu, `snake_case`; không tiền tố `gui_` (thư mục `gui/` đã nói lên).
- Tiền tố thành phần UI: `hop_` hộp thoại · `thanh_` thanh công cụ · `khung_` vùng hiển thị · `nut_` nút · `the_` thẻ · `bang_` bảng.
- Module kiểu 2018: `ten.rs` + thư mục `ten/`; `mod.rs` chỉ cho `app/`.
- Test lớn ở `tests.rs` cạnh module; test nhỏ để `mod tests` trong file.
- File > ~800 dòng → chia theo trách nhiệm.
- Tài nguyên nhúng: `include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/…"))` (không phụ thuộc vị trí file nguồn).

## Riêng `chuc_nang/ky_so`

- Lint cấp module: `#![deny(unsafe_code, clippy::unwrap_used, clippy::expect_used, clippy::panic)]`; test được phép `unwrap`.
- `unsafe` chỉ trong file `ffi_*.rs` (Windows: `core/mat_ma/win/`), mỗi khối có chú thích `// SAFETY:`.
- Lõi mật mã / PDF giữ tên định danh tiếng Anh (gần nguồn tham chiếu); phần ghép nối và giao diện đặt tên tiếng Việt.
- Không ghi PIN vào log, cấu hình, thông báo lỗi hay phiên. Không nhúng font Times New Roman vào binary.
- Test cần token / mạng / Keychain / SoftHSM đánh `#[ignore]` kèm lý do; đối chiếu độc lập bằng `tools/pyhanko_validate.py`.

## Riêng `chuc_nang/scan_canon`

- Mọi thứ chạm máy quét nằm sau trait `MayQuet`; test dùng máy quét giả (`core/gia.rs`), không cần phần cứng.
- `unsafe` chỉ trong FFI TWAIN (`core/twain/`, `#[cfg(windows)]`), mỗi khối có chú thích `// SAFETY:`; phần FFI chỉ dựa vào đặc tả TWAIN công khai, không chép mã của dự án khác.
- Trang trắng không bị loại ngầm: chỉ trang đã xác nhận mới bị bỏ khỏi PDF; ghi PDF không ghi đè file có sẵn.
- Test cần máy quét / DSM thật đánh `#[ignore]` kèm lý do; CI Windows chạy với DS mẫu của TWAIN Working Group (chỉ dùng trong CI, không đóng gói).
