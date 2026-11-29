# Phase 11 — Vị trí chữ ký: xem trước, kéo thả (14h)

## Overview
Hộp / màn "Vị trí chữ ký" để xem trang và đặt khung chữ ký. Viết lại từ `B:app/ui/src/app/vi-tri/` (store 679, component 482) và `page-thumbs.component.ts` (111). Lõi đã có: `KS/loi/bo_tri.rs` (08), `KS/loi/lo/bo_tri_file.rs` (`preview_positions`, `preview_layout`, `initial_anchor`) (09).

## Requirements
- Render trang bằng `chung/pdf/render.rs` + cache `chung/pdf/cache_trang.rs` (không thêm renderer). Dải ảnh nhỏ trang bên trái (dùng lại cách của `xoa_ghim/gui/luoi_trang.rs` / `giao_dien/anh_nho.rs` nếu hợp).
- Trên trang: khung chữ ký theo mẫu (`ky_so.mau`) → kéo để dời, kéo 4 góc để đổi cỡ (giữ tỉ lệ khi giữ Shift), không ra ngoài trang (kẹp trong `bo_tri`).
- Nhiều khung, nhiều trang: chuột phải trang → "Thêm chữ ký ở đây"; chuột phải khung → "Xoá". Ký nháy: mỗi trang một khung nhỏ theo mẫu nháy.
- Áp cho: tất cả file (theo mẫu) / riêng file này (ghi vào `HashMap<PathBuf, Vec<Placement>>` của màn, **trong bộ nhớ**, mất khi đóng thư mục — quyết định 5). Nút "Về vị trí mẫu".
- Xem trước nội dung khung: ảnh + chữ theo bố cục đang chọn (vẽ bằng egui gần đúng; bản chính xác là appearance khi ký). Font hiển thị egui có tiếng Việt (font app đang dùng).
- Lưu mẫu: "Lưu làm mẫu…" → thêm / sửa `SignatureProfile` → `ky_so.mau` → `cau_hinh::ghi`.
- Phím: ← → đổi trang, Delete xoá khung đang chọn, Esc bỏ chọn.
- Toạ độ: egui điểm màn ↔ tỉ lệ trang (`x_ratio`… của `Placement`) ↔ pt PDF (xoay trang `/Rotate` xử lý trong `hinh_hoc`). Một hàm đổi duy nhất, có test.

## File
- Tạo: `KS/gui/vi_tri.rs` (+ `KS/gui/vi_tri/khung.rs` nếu > 400 dòng: kéo / đổi cỡ thuần hình học, test được không cần egui).
- Sửa: `KS/gui/man_ky.rs` (nút mở), `KS/gui/tests.rs`.
- Tham khảo (không sửa): `xoa_ghim/gui/sua_vung.rs`, `ve_vung.rs`, `khung_trang.rs` (kéo vùng trên trang).

## Steps
1. Test thuần trước: đổi toạ độ màn ↔ tỉ lệ ↔ pt cho trang dọc / ngang / `/Rotate 90`; kéo góc không âm cỡ, kẹp trong trang; Shift giữ tỉ lệ.
2. Hiển thị trang + khung theo mẫu; kéo / đổi cỡ.
3. Nhiều khung, chuột phải, ký nháy, riêng file.
4. Lưu mẫu vào cấu hình.
5. kittest: mở hộp với fixture 3 trang → thấy 1 khung ở trang cuối (mẫu mặc định); kéo khung (mô phỏng kéo chuột) → `Placement` đổi; chuột phải → Thêm → 2 khung; Delete → 1.
6. Đối chiếu: ký thật một file sau khi đặt vị trí → mở bằng mupdf render, so vị trí khung (sai số ≤ 1 mm).

## Tests
- ≥ 8 test hình học thuần + ≥ 4 kittest + 1 test vị trí sau ký (render trang đã ký, tìm vùng appearance bằng `quet_chu_ky` → so `Rect`).

## Success criteria
- Đặt khung ở trang 2 góc trên trái → file ký có appearance đúng chỗ đó (test bước 6) trên trang dọc, ngang, xoay.

## Risks
- Kéo thả egui phức tạp, hiệu năng render trang lớn → dùng cache trang, render DPI vừa màn.
- Lệch giữa xem trước egui và appearance PDF (font metric) → ghi chú "xem trước gần đúng"; vị trí khung (không phải chữ bên trong) phải chính xác.
- Rollback: ẩn nút "Vị trí chữ ký…" → dùng mẫu mặc định.
