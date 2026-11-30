# Phase 01 — Nền: khung module, trait, giao thức sự kiện, fake backend, cfg-gating (6h)

## Overview
Dựng `SC/` với kiểu dữ liệu chung, trait `MayQuet`, giao thức sự kiện JSON dòng giữa app và tiến trình con, fake backend và file stub cho mọi phase sau. Mục đích là để 04 ∥ 05 ∥ 06 không chạm file chung. Phase này chưa đăng ký chức năng vào app (việc của phase 07).

## Requirements
- Nhánh `feat/scan-canon` từ `main` sau khi v2.9.0 merge.
- Compile được trên macOS và Windows. Code chỉ cho Windows / macOS đặt sau `#[cfg]`, CI hai HĐH đều xanh.
- `#![deny(unsafe_code)]` ở `SC.rs`. Riêng `ffi.rs` và `dsm_windows.rs` có `#[allow(unsafe_code)]`.

## Files
| File | Việc |
|---|---|
| `R/chuc_nang.rs` | thêm `pub mod scan_canon;` |
| `SC.rs` (= `R/chuc_nang/scan_canon.rs`) | `pub mod loi; pub mod gui;` + `deny(unsafe_code)` |
| `SC/loi.rs` | khai báo đủ: `may_quet`, `giao_thuc`, `gia`, `ho_so`, `tien_trinh`, `trang`, `lo`, `xuat`, `twain` (mod con `may_trang_thai`, `ffi` + `dsm_windows` cfg windows, `con`), `sane` |
| `SC/loi/may_quet.rs` | **tạo**: `CauHinhQuet`, `Mau {Mau, Xam}`, `Mat {MotMat, HaiMat}`, `ThietBi {ma, ten}`, `SuKienQuet`, `LoiQuet` (mã: `KhongCoDsm`, `KhongThayMay`, `NapChong`, `KetGiay`, `HetGiay`, `MatKetNoi`, `Treo`, `Khac(String)`), `trait MayQuet { fn liet_ke(&self) -> Result<Vec<ThietBi>, LoiQuet>; fn lenh_con(&self, tb: &ThietBi, ch: &CauHinhQuet, thu_muc: &Path) -> Result<LenhCon, LoiQuet>; fn doc_dong(&self, dong: &str) -> Option<SuKienQuet>; }` |
| `SC/loi/giao_thuc.rs` | **tạo**: mã hoá / giải mã `SuKienQuet` ↔ một dòng JSON (`serde`). Lệnh vào stdin: `dung` |
| `SC/loi/gia.rs` | **tạo**: `MayQuetGia` (dùng cho test, và hiện trong app khi build debug). Sinh N trang JPEG (`jpeg-encoder`, có trang trắng và trang có chữ theo mẫu cố định), có thể chèn sự kiện `NapChong` ở trang k |
| `SC/loi/ho_so.rs` | **tạo**: `HoSoQuet {ten, thiet_bi, dpi, mau, mat, jpeg_q, nghieng, tu_kho, trung_nap, do_trang, thu_muc_dich, tien_to, chia, mo_boc_tach}`, `ChiaFile {MoiLanNap, GopToiKhiLuu}`, `mac_dinh()` (300, Mau, HaiMat, 80, bật, bật, bật, bật, MoiLanNap, false), `doc_json`, `ghi_json` (khoá lạ thì bỏ, thiếu khoá thì lấy mặc định) |
| `SC/loi/{tien_trinh,trang,lo,xuat,sane}.rs`, `SC/loi/twain/{may_trang_thai,ffi,dsm_windows,con}.rs`, `SC/gui.rs`, `SC/gui/man_quet.rs` | **stub**: chữ ký hàm + `todo!()` không được phép. Dùng `unimplemented` trả `Err(LoiQuet::Khac("chưa có"))` hoặc thân rỗng |
| `.github/workflows/build.yml` | **không** sửa ở phase này (bước test thêm ở phase 07) |

## Steps
1. Viết test trước: `giao_thuc` round-trip mọi biến thể `SuKienQuet`. Dòng rác hoặc dòng thiếu trường thì `None`, không panic. Đường dẫn có dấu tiếng Việt (NFC) và dấu cách vẫn giữ nguyên.
2. `ho_so`: test JSON mặc định ↔ struct, JSON cũ thiếu trường, `dpi` ngoài {150, 200, 300, 400, 600} thì về 300, `jpeg_q` kẹp trong 50–95.
3. `MayQuetGia` sinh trang vào thư mục tạm và in sự kiện theo đúng giao thức (dùng lại encoder của `giao_thuc`).
4. Stub còn lại. `cargo build` cả hai HĐH (Windows qua CI).

## Tests
- `chuc_nang::scan_canon::loi::giao_thuc::tests::*`, `ho_so::tests::*`, `gia::tests::sinh_dung_so_trang_va_trang_trang`.
- Kiểm cfg: `cargo check --target x86_64-pc-windows-msvc` từ macOS (nếu có toolchain), nếu không thì đợi CI Windows.

## Success criteria
- `cargo test --release -- chuc_nang::scan_canon` khớp ≥ 6 test và xanh trên macOS.
- CI Windows build xanh.
- Không có `todo!()` / `unwrap()` ở code không phải test.

## Risks
- Stub làm lộ API sớm, phase sau phải đổi chữ ký. Giảm thiểu: chữ ký theo luồng dữ liệu ở `plan.md`; phase sau được đổi chữ ký trong file mình sở hữu.
- Rollback: xoá `SC/` và dòng `mod` trong `chuc_nang.rs`.

## Trạng thái: completed (29/11/2026)
- [x] `cargo test --release -- chuc_nang::scan_canon`: 19 test xanh trên macOS (giao_thuc 5, ho_so 8, gia 5, may_quet 1). `cargo clippy --release --bin dema4_saomai` không cảnh báo.
- [x] Không có `todo!()` / `unwrap()` ngoài test.
- [ ] CI Windows: chờ controller chạy (file `ffi.rs`, `dsm_windows.rs` chỉ có comment, `#[cfg(windows)]`).

Quyết định / sai khác:
- `lenh_con` thêm tham số `so_dau: u32` (đánh số `p%06d.jpg` nối tiếp lô khi "Quét tiếp"); thêm `LenhCon { chuong_trinh, doi_so, moi_truong }`.
- Sự kiện `trang` mang `mat: MatTrang {Truoc, Sau}` (khác `Mat {MotMat, HaiMat}` của hồ sơ); `canh_bao` chỉ có `chu`.
- `SC.rs` có `#![allow(dead_code)]` vì chưa gắn vào app; bỏ khi ghép nối. `main.rs` chưa nhận `--quet-twain` / con giả (việc của phase backend).
- Con giả: `gia::chay_con()` đọc `ThamSoGia` JSON từ biến môi trường `SC_CON_GIA`; `MayQuetGia.lenh` do bên dùng cấp (test dùng chính binary test).
- Ảnh giả là A4 ở dpi đã chọn (test dùng 100 dpi): 4 mẫu lặp theo số trang (chữ, trắng, chữ, dấu nhỏ ≈ 1,5 % → Nghi trắng).
- `doc_json` của hồ sơ: sai kiểu từng khoá thì lấy mặc định khoá đó; không phải JSON đối tượng → `None`.
- Stub `sane.rs` / `twain/con.rs` có sẵn `MayQuetSane` / `MayQuetTwain` trả `Err(Khac("chưa có"))`.
