---
phase: 10
title: "Kiểm thử từng bản: kittest, ảnh chụp, tải kho 10k"
status: pending
priority: P1
release: "R1 (10a) + R2 (10b)"
dependencies: ["10a: 07", "10b: 08, 09"]
---

# Phase 10 — Kiểm thử [10a 6h · 10b 4h]

## Tổng quan

Test được sửa theo từng phase (giữ `cargo test` xanh); phase này thêm test cả màn bằng `egui_kittest` (`xoa_ghim/gui/tests.rs:92`), ảnh chụp đối chiếu prototype (`app/tests/chup.rs`, `#[ignore]`, `DEMA4_MAU_XG` + `DEMA4_ANH`) và kiểm thử tải trên kho 10 000 file `$S/kho/pdf_10k`.

## Mốc (làm trước phase đầu tiên của R1)

Trên `main` hiện tại, **gốc dữ liệu trống** mỗi lượt (`kiem_thu_tai::tach` dùng kho toàn cục — `kiem_thu_tai.rs:134`, `phien.rs:83` — lượt sau sẽ lấy cache, thời gian không so được): chạy `kiem_thu_tai::xoa_ghim` và `kiem_thu_tai::tach`, giữ TSV + `_tong.txt` ngoài repo.

`DEMA4_TAI=$S/kho/pdf_10k DEMA4_TAI_RA=<ra> cargo test --release kiem_thu_tai -- --ignored --test-threads 1`

## 10a — R1

- kittest: Tab đổi công cụ / ẩn vùng công cụ kia; Mọi trang + vẽ → chung; Trang chọn 3 trang (Ctrl+bấm ảnh nhỏ) + bật mép → 3 vùng riêng, huy hiệu (3); Ctrl+A 200 trang + 4 mép → 800 vùng, lưu / mở lại; R / Shift+R / Trái 90° → "Tr.N: 270°"; xoay chung ở file A hiện ở file B; Trang chọn đè chung; `[ ]` `0`; Alt+← / Alt+→; × về màn đầu; ảnh Đích xem trước = ảnh trang ra (trước nén); 4 bề rộng 1900 / 1700 / 1500 / 1300 px không chồng nút.
- Ảnh chụp: cập nhật `chup_xoa_ghim_doi_chieu` (`app/tests/chup.rs:9`), thêm `chup_xoa_ghim_crop`, `chup_xoa_ghim_hep` (1500, 1300).
- Tải: `xoa_ghim` trùng byte mốc, `trang/s` lệch ≤ 5 %; thêm `xoa_ghim_crop_xoay` (góc + 4 mép 3 % + nghiêng tay 1,5° Mọi trang; ghi thời gian, RSS đỉnh, số trang vẽ), `xoa_ghim_chi_xoay` (xoay chung 90° → trang vẽ = 0, cỡ ± 2 %), `xoa_ghim_chi_cat` (2 mép 3 % → trang vẽ = 0, CropBox mới).

## 10b — R2

- kittest: Scan hướng trên PDF mẫu → tab lọc có số; duyệt Nghi trắng / Nghi xoay bằng phím; còn Nghi → "Chưa thực hiện được"; hộp Thực hiện Enter / Esc, Nhớ chọn sẵn, Ghi đè nạp lại.
- Ảnh chụp: `chup_xoa_ghim_loc_nghi_xoay`, `chup_xoa_ghim_hop_thuc_hien`.
- Tải: `xoa_ghim` + `tach` lại trùng byte mốc (sau 01); `xoa_ghim_quet` — kho Tách trống, 1 lượt đo thời gian cạnh Phân tích `tach` (cùng động cơ nên chỉ ghi số, không chỉnh tốc độ); lượt 2 → 0 vẽ, 0 mô hình; kho Tách có sẵn kết quả → 0 / 0.

## File liên quan

- `xoa_ghim/gui/tests.rs`, `app/tests/chup.rs`, `kiem_thu_tai.rs`.

## Tiêu chí đạt

- `cargo test --release` + clippy sạch; TSV `xoa_ghim`, `tach` trùng byte mốc ở cả 10a và 10b; 0 panic; lỗi không tăng; Scan lần đầu ≤ Phân tích Tách.

## Rủi ro

| Rủi ro | K × A | Giảm thiểu |
|---|---|---|
| Cache làm lệch số đo | TB × TB | Gốc dữ liệu trống mỗi lượt |
| Kho 10k chạy lâu | Chắc × Thấp | `DEMA4_TAI_GIOI_HAN` khi thử nhanh, chạy đủ trước khi gộp |
| kittest cần GPU cho ảnh | Chắc × Thấp | Test logic không render; ảnh chụp `#[ignore]` |
