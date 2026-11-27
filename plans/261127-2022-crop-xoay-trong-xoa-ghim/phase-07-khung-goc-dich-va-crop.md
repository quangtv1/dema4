---
phase: 7
title: "Khung Gốc / Đích: biến đổi hiển thị, lớp Crop, tiêu đề, thanh đáy"
status: pending
priority: P1
dependencies: [4, 5, 6]
---

# Phase 07 — Gốc / Đích + Crop [Mới 11h (biến đổi, khung giữ, hiển thị xoay chung) + Chuyển 6h = 17h]

## Tổng quan

Gốc và Đích **cùng** hiện trang đã xoay 90° + nghiêng; vùng lưu toạ độ trang gốc, chỉ biến đổi khi vẽ / bắt chuột. Lớp Crop theo xoay 90°, không theo nghiêng. Đích = ảnh ra thật (luồng xem trước chạy `bien_doi::xu_ly_anh`), đặt **cùng tỉ lệ** với Gốc trong viền đứt mờ khổ gốc ("khổ gốc 210×297", prototype ~dòng 1161).

## Yêu cầu

- Gốc: ảnh gốc vẽ bằng `egui::Mesh` UV quay (như `tach_van_ban/gui/anh_nho.rs:218` dùng `Mesh::with_texture`); nghiêng lớn → thu cả khung vừa ô (prototype: `k = min(1, FW/(FW·cos+FH·sin), FH/(FW·sin+FH·cos))`).
- Vùng xoá / bảo vệ quay cùng trang (tứ giác); vẽ vùng trên trang nghiêng: 2 góc kéo đổi về toạ độ gốc → hình chữ nhật trục gốc. Chỉ hiện vùng của công cụ đang chọn.
- `BienDoiTrang` mỗi trang lấy từ `giai_trang` với thao tác **chung + riêng** (xoay chung đổi mọi file → bố cục mọi file đang mở dựng lại).
- Crop: không có dải nào lúc đầu (mép mặc định 0 %); bật mép → dải 3 %. Phần bị cắt phủ **hồng + lưới ô 5 px** (hoặc **caro chéo ±45° 6 px** theo `cfg.kieu_bo`), viền trắng là mép phần giữ; không tự tạo khung giữ; Khung giữ: bấm rồi kéo → chế độ sửa (kéo trong = dời, mép / 8 nút = đổi cỡ, Frame khoá tỉ lệ, Shift bỏ khoá; Trang chọn: áp cùng độ dời cho các trang chọn); Esc giữa kéo → trả về; chip / thanh vùng ghi "Khổ ra ≈ W×H mm".
- Thanh nổi nhỏ cạnh vùng đang chọn (prototype `thanhVungHtml` ~dòng 834): tên · phạm vi · Mức xoá (vùng xoá) / khổ ra (vùng cắt) · ✕.
- Chuột phải gần góc / mép: xoá ghim / bảo vệ / cắt bỏ mép này (phím X B C R), Xoay · nghiêng ▸ (gồm Quét hướng trang…, Tự chỉnh nghiêng), Áp cho, Xoá hết vùng vẽ (`ve_vung.rs:343 menu_vung` mở rộng).
- Trang thu nhỏ: như Đích, huy hiệu B (đã gán Trắng) / ⟳ / ∠ / ✂ (huy hiệu xoay / nghiêng chung mờ hơn riêng), viền xanh + ✓ khi được chọn; chọn qua `chon_trang` (06).
- Bấm đúp (tự nhận 400 ms) / ⤢ / Space trên trang Gốc (chỗ trống), trang thu nhỏ → mở phóng to (phase 08 cấp hàm).
- Tiêu đề Gốc: **tab lọc** (phase 08 cấp hàm, rộng = cột trang thu nhỏ, bên trái ◂ ▸) · "Gốc: <đường dẫn>" · nút tròn × (đóng đầu vào → màn đầu; màn đầu có dòng gợi ý đóng dưới nút mở). Tiêu đề Đích chỉ đường dẫn.
- Thanh đáy 1 dòng trạng thái: "Tr.N: 0° · nghiêng 0,0° · W×H mm | 6 vùng chung · 0 riêng (vùng + thao tác) | Chạy: x xoay · y nghiêng · z cắt · N trang trắng bỏ" + nút chạy (09 cấp `nut_chay`).
- Lọc Nghi đang chọn → vùng Gốc | Đích thay bằng lưới Nghi (phase 08 `khung_nghi`).

## Kiến trúc

- `gui/bien_hinh.rs` (mới, thuần, test được — làm sớm được, không cần 06): `BienHinh { o, xoay, nghieng_rad, k }`, `ra_man(u,v)`, `ve_goc(p)`, `ra_man_khung` / `ve_goc_khung` (chỉ 90°), `ty_le_o(kho, xoay)`.
- `gui/khung_trang.rs`: bố cục ô theo khổ đã xoay (`:178-190`); `khung_xem :295` (vẽ ảnh `:344-347`) Gốc qua mesh, Đích cùng tỉ lệ + viền khổ gốc; `tieu_de_goc :368` (tab lọc, ×), `tieu_de_dich :404`, `thanh_duoi :36` (dòng trạng thái, gọi `nut_chay`), `cot_anh_nho :418` (quay, huy hiệu, chọn), `man_trong :470` (gợi ý đóng).
- `gui/ve_vung.rs`: `vung_tren_trang :62` theo `BienHinh`; `canh_tai` / `keo_vung` (`sua_vung.rs:163,180`) giữ toạ độ gốc, chỉ đổi điểm chuột; lớp Crop + hoa văn (tô bằng `Shape::line_segment` lưới cắt vào clip rect, hoặc texture lặp nhỏ); thanh nổi; menu.
- `gui/xem_truoc.rs`: `YeuCau::Trang :40` thêm `bd`, `tu_nghieng`; `KetQua::Trang :47` thêm `nghieng_do`, `noi_dung: Option<KhungCat>` (Frame "Theo nội dung"); luồng `:81` (xoá ở `:182`): vẽ → (cần) `nghieng::do_nghieng` → xoá → `xu_ly_anh` → Đích. Trong lúc kéo thanh nghiêng: Gốc quay GPU tức thì, Đích xin ảnh khi dừng 150 ms (`the_he` bỏ kết quả cũ).

## File liên quan

- Tạo `gui/bien_hinh.rs` (+ dòng `mod`). Sửa `gui/{khung_trang, ve_vung, xem_truoc}.rs`.
- Gọi sang 08: `self.tab_loc_nghi(ui, rect)`, `self.khung_nghi(ui, rect)`, `self.mo_phong_to(nguon)`; sang 09: `self.nut_chay(ui)` (đã có `chay.rs:89`).

## Các bước

1. `bien_hinh.rs` + test. 2. Bố cục + mesh Gốc + Đích cùng tỉ lệ. 3. Vùng theo biến hình, ẩn vùng công cụ kia. 4. Lớp Crop, khung giữ, Frame, Esc. 5. Thanh nổi, menu chuột phải. 6. Trang thu nhỏ + chọn trang + bấm đúp. 7. Xem trước. 8. Tiêu đề, ×, thanh đáy.

## Kiểm thử

- `bien_hinh`: khứ hồi < 1e-4 cho 0/90/180/270 × −45, −3, 0, 7,5, 45°; góc trên trái gốc ở 90° → trên phải; `ty_le_o` đổi chiều.
- Khung giữ khoá A4 dọc giữ 210:297 (± 0,5 %), trang xoay 90° đổi chiều; Trang chọn 3 trang dời cùng độ.
- Dòng trạng thái: số liệu khớp `giai_trang` trên file mẫu (unit trên hàm tính chuỗi), gồm ca xoay chung Mọi trang + Trang chọn đè 1 trang.
- Ảnh chụp + so Đích với file ra: phase 10.

## Rủi ro

| Rủi ro | K × A | Giảm thiểu |
|---|---|---|
| Bắt chuột lệch trên trang nghiêng / phóng | TB × Cao | 1 nguồn biến hình cho vẽ + bắt; test khứ hồi |
| Vẽ lại Đích liên tục khi kéo (300 dpi) | Cao × TB | Debounce 150 ms, `the_he` |
| Cuộn đồng bộ vỡ khi khổ ô đổi theo trang | TB × TB | Khổ ô tính 1 chỗ; dựng lại `neo_doc` / `bo_cuc_cu` (`gui.rs:273-275`) khi xoay đổi |
| Hoa văn lưới tốn vẽ ở nhiều trang | Thấp × Thấp | Chỉ vẽ trang đang thấy; clip |
