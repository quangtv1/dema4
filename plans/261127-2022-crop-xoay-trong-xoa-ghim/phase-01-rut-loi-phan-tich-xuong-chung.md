---
phase: 1
title: "Rút lõi phân tích trang xuống chung"
status: pending
priority: P1
dependencies: []
---

# Phase 01 — Rút lõi phân tích trang xuống `chung` [Rút, 4h]

## Tổng quan

Scan hướng của Xóa ghim cần đúng 3 thứ Tách đang có: mô hình hướng trang, chỉ số mực (trang trắng) và kiểu kết quả phân tích lưu trong kho theo id nội dung. Chức năng không được `use` chức năng khác → chuyển xuống `chung`. Cũng là "hướng gỡ" đã ghi ở `docs/system-architecture.md` (dòng ngoại lệ `chung/kho.rs, cache_trang.rs → tach_van_ban::loi`).

## Yêu cầu

- Không đổi hành vi, không đổi định dạng `cache_trang` / kho Tách.
- Không để bí danh / re-export tạm (repo đã gỡ hết ở commit 94c136c).

## Kiến trúc

| Từ | Sang | Ghi chú |
|---|---|---|
| `chuc_nang/tach_van_ban/loi/huong_trang.rs` | `chung/huong_trang.rs` | `include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/doc_ori_b1.onnx"))` không phụ thuộc chỗ file |
| `chuc_nang/tach_van_ban/loi/chi_so_trang.rs` | `chung/chi_so_trang.rs` | `ChiSoTrang`, `tinh_chi_so`, `phan_loai`, `LoaiTrang` |
| `struct KetQuaTrang` (`tach_van_ban/loi/phan_tich.rs:38`) + `struct MaDoc` (`tach_van_ban/loi/doc_ma.rs:16`) | `chung/pdf/cache_trang.rs` | chỉ **kiểu**; hàm đọc mã / phân tích ở lại Tách |

Sửa `use` (đã grep): `chung/pdf/cache_trang.rs:8-12`, `chung/kho.rs` (nếu dùng kiểu), `tach_van_ban/loi.rs` (bỏ 2 `pub mod`), `tach_van_ban/loi/{doc_ma, phan_tich, hang_doi:5, phien:9, thong_ke_nguong}.rs`, `phan_tich.rs:202` (đường dẫn đầy đủ), `tach_van_ban/gui.rs`, `tach_van_ban/gui/nut_tach.rs`, `tach_van_ban/gui/bang_trang/tests.rs`.

## File liên quan

- Chuyển (git mv): 2 file trên. Sửa: các file liệt kê. Tạo: không.

## Các bước

1. Chụp mốc trên `$S/kho/pdf_10k` ở `main`: `kiem_thu_tai::tach` **và** `kiem_thu_tai::xoa_ghim` (mốc chung cho cả plan), giữ TSV ngoài repo.
2. `git mv` + sửa `use`; chuyển 2 struct, `doc_ma` / `phan_tich` `use` lại từ `chung`.
3. `cargo test --release` + clippy.
4. Chạy lại `kiem_thu_tai::tach`, so TSV.

## Kiểm thử

- Toàn bộ test Tách + `huong_trang` + `chi_so_trang` chạy ở chỗ mới (không sửa nội dung test).
- Kiểm thử tải: `DEMA4_TAI=$S/kho/pdf_10k DEMA4_TAI_RA=<ra> cargo test --release kiem_thu_tai::tach -- --ignored --test-threads 1` → `tach.tsv` trùng mốc.

## Rủi ro

| Rủi ro | K × A | Giảm thiểu |
|---|---|---|
| Sót đường dẫn, lỗi biên dịch lan | Thấp × Thấp | Trình biên dịch bắt hết; grep `tach_van_ban::loi::{huong_trang,chi_so_trang}` = 0 |
| Gói phiên / cache đọc khác | Thấp × Cao | Không đổi kiểu, chỉ đổi chỗ; test gói phiên + `cache_trang` có sẵn |

Rollback: revert 1 commit.
