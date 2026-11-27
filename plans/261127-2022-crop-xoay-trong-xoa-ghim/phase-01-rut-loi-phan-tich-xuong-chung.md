---
phase: 1
title: "Rút động cơ phân tích Tách xuống chung"
status: pending
priority: P1
release: R2
dependencies: ["R1 xong"]
---

# Phase 01 — Rút động cơ phân tích xuống `chung/phan_tich/` [Rút, 7h, R2]

## Tổng quan

Scan hướng của Xóa ghim chạy **đúng động cơ** Phân tích của Tách (vẽ 150 dpi → chỉ số 100 dpi → hướng chỉ cho trang Nội dung, hàng đợi N−1 luồng, mỗi luồng 1 phiên mô hình, dừng < 1 s). Chức năng không `use` chức năng khác → chuyển động cơ xuống `chung`. Đồng thời gỡ phần lớn ngoại lệ kiến trúc `chung/kho.rs, cache_trang.rs, cau_hinh.rs → tach_van_ban::loi` (`docs/system-architecture.md`).

## Yêu cầu

- Không đổi hành vi, không đổi định dạng `cache_trang` / kho Tách; không bí danh / re-export tạm.
- Làm sau R1 (02 và 01 cùng sửa dòng `use` ở `tach_van_ban/gui.rs`).

## Kiến trúc

| Từ (`chuc_nang/tach_van_ban/loi/`) | Sang `chung/phan_tich/` | Ghi chú |
|---|---|---|
| `huong_trang.rs` | `huong_trang.rs` | `include_bytes!` theo `CARGO_MANIFEST_DIR`, không phụ thuộc chỗ |
| `chi_so_trang.rs` | `chi_so_trang.rs` | `ChiSoTrang`, `tinh_chi_so`, `phan_loai` |
| `doc_ma.rs` (cả file) | `doc_ma.rs` | `phan_tich_trang` gọi `doc_ma_code128` |
| `dung_luong.rs` (`ThongTinTrang`) | `dung_luong.rs` | `cache_trang.rs:10` đang `use` |
| `phan_tich.rs`: `KetQuaTrang` (`:38`), `CauHinhPhanTich`, `phan_tich_trang` (`:104`) | `phan_tich_trang.rs` | `gan_nhan` / `Nhan` thay bằng hàm thuần `la_noi_dung(kq, ch)` (`la_index` + `phan_loai`) — đúng điều kiện `phan_tich.rs:120-123`; `gan_nhan`, `NhanTuDong` ở lại Tách |
| `hang_doi.rs` (`HangDoi`, `ViecTrang`, `chay` `:83`, `lam_viec`, `XepThuTu`, `SuKienPhanTich`) | `hang_doi.rs` | Bỏ trường `nhan` trong `SuKienPhanTich::Trang` (`:22`; bên nhận bỏ qua bằng `..` ở `tach_van_ban/gui/du_lieu.rs:193`); test `hang_doi.rs:244,280` tự tính `gan_nhan` trong test (ở lại Tách nếu cần `Nhan`) |
| `phien.rs:119-145 PhienPhanTich::viec_con_thieu` | `phan_tich_trang.rs::viec_con_thieu(&[Vec<TrangCache>], &CauHinhPhanTich)` | Phương thức cũ gọi hàm mới (bỏ trang đã xoá khỏi lưới vẫn ở Tách) |
| `du_lieu.rs:166` số luồng `available_parallelism − 1` | `hang_doi::so_luong_mac_dinh()` | Tách và Xóa ghim dùng chung |

Sửa `use`: `chung/pdf/cache_trang.rs:8-12`, `chung/kho.rs`, `chung/cau_hinh.rs:579 cau_hinh_phan_tich` (kiểu trả về đổi chỗ), `tach_van_ban/loi.rs`, `loi/{phan_tich, phien, thong_ke_nguong, nhan}.rs`, `tach_van_ban/gui.rs`, `gui/{du_lieu, nut_tach, bang_trang/tests}.rs`.

## Các bước

1. Mốc: dùng TSV `kiem_thu_tai::tach` + `xoa_ghim` chụp trên `$S/kho/pdf_10k` ở `main` trước R1 (phase 10a).
2. `git mv` các file, tạo `chung/phan_tich.rs` (module 2018), sửa `use`.
3. `la_noi_dung`, `viec_con_thieu` dạng hàm, `so_luong_mac_dinh`, bỏ `nhan` trong sự kiện.
4. `cargo test --release` + clippy; chạy lại `kiem_thu_tai::tach`.

## Kiểm thử

- Toàn bộ test Tách, `huong_trang`, `chi_so_trang`, `hang_doi`, `phien` (vd `phien.rs:213-235` tăng dần loại quét) qua, không đổi kỳ vọng.
- Unit mới: `la_noi_dung` = `gan_nhan(..).nhan == NoiDung && !nghi_trang` trên bộ mẫu bảng nhãn có sẵn; `viec_con_thieu` hàm = phương thức cũ trên cùng phiên.
- Tải: `DEMA4_TAI=$S/kho/pdf_10k DEMA4_TAI_RA=<ra> cargo test --release kiem_thu_tai::tach -- --ignored --test-threads 1` với gốc dữ liệu **trống** → `tach.tsv` trùng byte mốc.

## Rủi ro

| Rủi ro | K × A | Giảm thiểu |
|---|---|---|
| `la_noi_dung` lệch `gan_nhan` → Tách chạy hướng ở trang khác | Thấp × Cao | Test so 2 hàm trên mọi tổ hợp ngưỡng / mã; TSV `tach` trùng byte |
| Bỏ `nhan` trong sự kiện làm vỡ bên nhận | Thấp × TB | Bên nhận không đọc (`du_lieu.rs:193`); trình biên dịch bắt chỗ còn lại |

Rollback: revert 1 commit.
