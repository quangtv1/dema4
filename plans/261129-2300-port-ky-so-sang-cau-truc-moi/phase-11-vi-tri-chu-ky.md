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

## Kết quả thực hiện (2026-11-30)
- [x] `KS/gui/vi_tri.rs` thay chỗ giữ: dải ảnh nhỏ trang bên trái (112 px, ô đỏ son nhỏ = trang có khung), trang lớn ở giữa (MuPDF render ở luồng nền `vi_tri/trang.rs`, cạnh dài 1400 px, ảnh nhỏ 160 px cho tối đa 120 trang đầu), khung chữ ký viền đứt xanh + 4 nút góc, thanh tên · cỡ mm · nút ×, xem trước chữ "Ký bởi / Ngày ký" gần đúng.
- [x] Thanh đầu của vùng xem (theo prototype): **Vị trí** (Góc dưới phải / Góc dưới trái / Dưới chữ "CHỦ TỊCH" / Tùy chỉnh / Theo mẫu), **Trang** (Trang cuối / Mọi trang / Trang đầu / Trang số…), **Áp cho** (Mọi file / Riêng file này), **Về vị trí mẫu**.
- [x] Khung riêng từng file → `ManKySo.vt.rieng` (bộ nhớ, mất khi đóng thư mục); khung chung cho file không có khung riêng → `vt.chung`; `bam_ky` đưa vào `YeuCauLo.vi_tri` (`ViTri::yeu_cau_cho`). File không có khung nào theo mẫu cấu hình (`ky_so.mau`).
- [x] `vi_tri/khung.rs`: hình học thuần (không egui): đổi toạ độ màn ↔ tỉ lệ trang, kéo, đổi cỡ (góc đối diện đứng yên, không dưới 4 % trang, kẹp trong trang, Shift giữ tỉ lệ theo điểm ảnh), góc dưới, dưới dòng chữ.
- [x] Phím ← → đổi trang, Delete xoá khung đang chọn, Esc bỏ chọn; chuột phải trang "Thêm chữ ký ở đây", chuột phải khung "Xoá".
- Lõi: thêm `bo_tri_file::khung_theo_mau` (khung mà mẫu của cấu hình đặt ở một trang, dùng cho xem trước) và đưa `khoi_anh_pt` ra `pub`; không đổi hành vi ký.

Quyết định / lệch so với kế hoạch:
- Vị trí có sẵn và phạm vi: **Mọi file + (trang cuối | đầu | mọi trang)** + Góc dưới phải / trái = sửa **mẫu** trong cấu hình (lưu luôn, nên không có nút "Lưu làm mẫu…" riêng); mọi trường hợp còn lại (Riêng file này, Trang số k, kéo thả, chuột phải thêm khung, Dưới chữ) = khung theo tỉ lệ trang. Khung tuỳ ý không có dạng hồ sơ mẫu (mẫu chỉ có 6 điểm neo) nên không lưu thành `SignatureProfile`.
- "Dưới chữ "CHỦ TỊCH"": MuPDF tìm chữ (không phân biệt hoa thường) từ trang cuối lên, lấy dòng thấp nhất của trang đầu tiên có chữ, đặt khung cách 4 pt dưới và căn giữa theo dòng chữ. Chạy ở luồng nền; "Mọi file" tìm lần lượt từng file và ghi khung riêng cho file thấy chữ; file không thấy → toast số file, giữ vị trí cũ.
- Khung chung có "Trang cuối" thì ghi `page = 0` (trang cuối của từng file); khung chung ở chế độ "Mọi trang" chỉ phủ số trang của file đang xem (giới hạn: file dài hơn không có khung ở các trang thừa; dùng Góc dưới + Mọi trang để phủ mọi trang).
- Khung cuối cùng của file không xoá được (toast "Cần ít nhất một khung chữ ký"): danh sách khung rỗng nghĩa là "theo mẫu" nên không biểu diễn được "không khung"; muốn không hiện chữ ký thì chọn kiểu Ẩn.
- Mở file thì nhảy tới trang có khung đầu tiên.
- Không có thu phóng (vừa khung nhìn); không có nút "Lưu làm mẫu…" (xem trên).

Kiểm thử: 10 test hình học (`khung.rs`), 7 test `vi_tri/tests.rs` (tìm chữ, khung dưới chữ, vị trí có sẵn theo phạm vi, khung gửi cho lô, về mẫu, khung theo mẫu / ký nháy, **khung đặt ở trang 2 → ký thật → đọc khung trong file đã ký, sai số ≤ 1 mm trên trang dọc / ngang / xoay 90 / xoay 270**), 5 kittest (mở file 3 trang → 1 khung ở trang cuối, kéo khung, kéo góc không ra ngoài trang, chuột phải thêm / Delete xoá / khung cuối không xoá, phím mũi tên + khung vào lô). Ảnh chụp `$S/ss/kyso/ky-so-lam.png`.
