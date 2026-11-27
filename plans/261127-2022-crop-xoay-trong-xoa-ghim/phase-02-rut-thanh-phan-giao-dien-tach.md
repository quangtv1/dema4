---
phase: 2
title: "Rút thành phần giao diện Tách xuống giao_dien (không vỏ phóng to)"
status: pending
priority: P1
release: R1
dependencies: []
---

# Phase 02 — Rút thành phần giao diện Tách [Rút, 5h, R1]

## Tổng quan

Chỉ chuyển những phần **không phụ thuộc** `ManTach` / `BangTrang` / `Viec` / `Nhan`, để Trang chọn (R1) và lưới Nghi (R2) dùng đúng code của Tách. **Không** viết lại vỏ `hop_phong_to` của Tách (`phong_to.rs:96-500`, đan với `ManTach`, `Viec`, `Nhan`) — Xóa ghim có hộp mỏng riêng ở phase 08.

## Kiến trúc

| Thành phần | Nguồn | Đích | Cách |
|---|---|---|---|
| `BoChon`, `PhimPhu`, `PhimDiChuyen`, **`BoCucLuoi`** | `tach_van_ban/gui/chon.rs:8-300` (chỉ `HashSet`) | `giao_dien/bo_chon.rs` | Chuyển nguyên |
| `AnhNho` (nhiều file, 5 bậc, LRU, luồng nền) + `ve_xoay` | `tach_van_ban/gui/anh_nho.rs:88-227` | `giao_dien/anh_nho.rs` | Chuyển nguyên |
| **`chuot_luoi`** (hover, bấm, Ctrl / Shift, quét khung, bấm đúp) + `dao_tieu_diem_k` | `tach_van_ban/gui/luoi.rs:211-272` (chỉ cần `BoCucLuoi` + `BoChon`) | `giao_dien/luoi_chon.rs` | Chuyển nguyên, trả sự kiện thay vì đẩy `Viec` (Tách đổi sự kiện → `Viec` tại chỗ) |
| `tab_loc` + `RONG_MENU_LOC` | `thanh_cong_cu.rs:234,255` | `giao_dien/tab_loc.rs` | Chuyển + `menu_loc(ui, &[(chu, duoc)], chon)` |
| Khung `thanh_hoi_cua` (nền trải ngang, căn giữa theo bề rộng khung trước, 3 màu) | `thanh_cong_cu.rs:140-220` | `giao_dien/thanh_hoi.rs` | `thanh_hoi(ui, nen, noi)`; nút của Tách giữ trong `thanh_hoi_cua` |
| `PhongTo` (danh sách, đi trước / sau) | `phong_to.rs:27-64` | `giao_dien/bo_chon.rs` (cùng chỗ với bộ chọn — đều là điều hướng danh sách trang) | Chuyển struct + test `:645`; vỏ hộp ở lại Tách |

## File liên quan

- Tạo: `giao_dien/{bo_chon, anh_nho, luoi_chon, tab_loc, thanh_hoi}.rs`, khai báo ở `giao_dien.rs`.
- Chuyển / sửa: `tach_van_ban/gui/{chon, anh_nho}.rs` (git mv), `tach_van_ban/gui.rs` (`:42-44`), `gui/{luoi, thanh_cong_cu, phong_to, tab_van_ban, xu_ly_viec}.rs`.

## Các bước

1. Chuyển `bo_chon`, `anh_nho`. 2. `chuot_luoi` → `luoi_chon` (sự kiện). 3. `tab_loc`, khung `thanh_hoi`, `PhongTo`. 4. Test + chạy app Tách.

## Kiểm thử

- `cargo test --release tach_van_ban` không đổi kỳ vọng (gồm 5 test hộp phóng to `phong_to.rs:502-645`, test chọn trong `chon.rs`).
- Chạy app Tách: lưới (Ctrl / Shift / quét khung / bấm đúp), Nghi trắng, phóng to.

## Rủi ro

| Rủi ro | K × A | Giảm thiểu |
|---|---|---|
| Đổi `chuot_luoi` sang trả sự kiện làm lệch thứ tự xử lý | Thấp × TB | Ánh xạ 1-1 sang `Viec` cũ; test lưới Tách |

Rollback: revert; Xóa ghim chỉ dùng tới từ phase 06.
