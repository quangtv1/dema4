---
phase: 10
title: "Test giao diện, ảnh chụp, kiểm thử tải"
status: pending
priority: P1
dependencies: [7, 8, 9]
---

# Phase 10 — Kiểm thử tổng [6h]

## Tổng quan

Test màn bằng `egui_kittest` (như `xoa_ghim/gui/tests.rs:92`), ảnh chụp đối chiếu prototype (kiểu `app/tests/chup.rs` — `#[ignore]`, `DEMA4_MAU_XG` + `DEMA4_ANH`), kiểm thử tải đường xuất trên kho 10 000 file (`$S/kho/pdf_10k`).

## Yêu cầu / nội dung

### `xoa_ghim/gui/tests.rs` (kittest)

- Tab đổi công cụ; vùng công cụ kia ẩn.
- Radio Mọi trang + vẽ → vùng chung; Trang chọn 3 trang (Ctrl+bấm ảnh nhỏ) + bật mép → 3 vùng riêng; huy hiệu "Trang chọn (3)".
- `[ ]` `0` đổi nghiêng; R / Shift+R / Trái 90° cập nhật dòng trạng thái "Tr.N: 270°"; Alt+← / Alt+→ đổi file.
- Xoay chung: phạm vi Mọi trang + R ở file A → file B (đã tick) cũng hiện 90°; Trang chọn 1 trang của B + Shift+R → trang đó 180°, còn lại 90°; Trang lẻ nghiêng 1° chỉ trang lẻ mọi file.
- Scan hướng trên PDF mẫu → tab lọc có số; duyệt Nghi trắng bằng phím; còn Nghi → hộp "Chưa thực hiện được".
- Hộp Thực hiện: Enter chạy, Esc huỷ; Ghi đè → nạp lại file đang xem.
- × tiêu đề Gốc về màn đầu.
- Ảnh Đích của luồng xem trước = ảnh trang ra (trước nén) cùng cấu hình xoay + nghiêng + cắt.
- 4 bề rộng 1900 / 1700 / 1500 / 1300 px: các nút thanh công cụ nằm trong 1 hàng, không chồng (so `rect` trong `ctx`).

### `app/tests/chup.rs` (chạy tay)

- `chup_xoa_ghim_doi_chieu` (có, `:9`) cập nhật; thêm `chup_xoa_ghim_crop`, `chup_xoa_ghim_loc_nghi_xoay`, `chup_xoa_ghim_hop_thuc_hien`, `chup_xoa_ghim_hep` (1500 và 1300 px). Ảnh đặt cạnh ảnh prototype trong `plans/261126-0727-prototype-man-xoa-ghim/assets/` để so mắt.
- Lệnh: `DEMA4_MAU_XG=<mẫu> DEMA4_ANH=<ra> cargo test --release -- --ignored chup_xoa_ghim`.

### `kiem_thu_tai.rs` (kho 10 000 file `$S/kho/pdf_10k`)

- Mốc: chạy `xoa_ghim` và `tach` trên `$S/kho/pdf_10k` ở `main` **trước** khi bắt đầu phase 01 (lưu TSV ngoài repo). Sau khi xong: `xoa_ghim` (`:180`, không thao tác mới) và `tach` chạy lại → TSV **trùng byte** với mốc (băm từng file ra = đầu ra trùng byte).
- Thêm `xoa_ghim_crop_xoay`: góc + 4 mép cắt 3 % + nghiêng tay 1,5° Mọi trang + Tự chỉnh nghiêng → TSV (số trang, trang vẽ, xoay / nghiêng / cắt / bỏ, cỡ, băm) + `_tong.txt` (thời gian, trang/s, RSS đỉnh, lỗi, panic).
- Thêm `xoa_ghim_chi_xoay`: xoay 90° Mọi trang (thao tác chung) → trang vẽ = 0, cỡ ≈ nguồn (± 2 %).
- Thêm `xoa_ghim_chi_cat`: 2 mép cắt 3 %, không vùng xoá → trang vẽ = 0, mọi trang có CropBox mới.
- Thêm `xoa_ghim_quet`: Scan hướng 2 lượt với kho Tách **trống** (không mượn kết quả) → lượt 1 thời gian ≤ thời gian phân tích của `tach` trên cùng file (ghi cả 2 số vào `_tong.txt`); lượt 2: 0 lần chạy mô hình, 0 lần vẽ; ghi số trang Nghi trắng / Nghi xoay.
- `tach` chạy lại (sau 01 / 02) → trùng mốc.
- Lệnh: `DEMA4_TAI=$S/kho/pdf_10k DEMA4_TAI_RA=<ra> cargo test --release kiem_thu_tai -- --ignored --test-threads 1` (lọc `kiem_thu_tai::xoa_ghim` để chạy riêng).

## File liên quan

- Sửa: `xoa_ghim/gui/tests.rs`, `app/tests/chup.rs`, `kiem_thu_tai.rs`.

## Tiêu chí đạt

- `cargo test --release` + clippy sạch; trên kho 10k: TSV `xoa_ghim`, `tach` trùng byte với mốc trước thay đổi; Scan hướng lần đầu ≤ Phân tích Tách; `trang/s` lệch ≤ 5 %; 0 panic; lỗi không tăng.
- Số đo `xoa_ghim_crop_xoay` ghi vào báo cáo phase (không đặt ngưỡng cứng).

## Rủi ro

| Rủi ro | K × A | Giảm thiểu |
|---|---|---|
| kittest cần GPU cho ảnh | Chắc × Thấp | Test logic không render; ảnh chụp `#[ignore]` |
| Kho 10k chạy lâu | Chắc × Thấp | `DEMA4_TAI_GIOI_HAN` để thử nhanh, chạy đủ 1 lần trước khi gộp |
