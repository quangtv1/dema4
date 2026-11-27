---
phase: 7
title: "Gốc / Đích biến hình, Crop, khung giữ, xem trước, tiêu đề, thanh đáy"
status: pending
priority: P1
release: R1
dependencies: [4, 6]
---

# Phase 07 — Gốc / Đích + Crop [Mới + Chuyển, 30h, R1]

## Tổng quan

Gốc và Đích cùng hiện trang đã xoay + nghiêng; vùng lưu toạ độ trang gốc, chỉ biến đổi khi vẽ / bắt chuột. Lớp Crop theo xoay 90°, không theo nghiêng. Đích = ảnh ra thật (`bien_doi::xu_ly_anh`), cùng tỉ lệ Gốc, trong viền đứt mờ khổ gốc ("khổ gốc 210×297"). Chạy sau 06 (một mình trong đợt) nên được sửa điểm gọi trong `gui.rs` khi đổi chữ ký.

## Yêu cầu

- Gốc: mesh UV 4 đỉnh (mẫu bội 90° ở `giao_dien/anh_nho.rs` `ve_xoay`, mở rộng cho góc bất kỳ); nghiêng lớn → thu khung vừa ô (`k = min(1, FW/(FW·cos+FH·sin), FH/(FW·sin+FH·cos))`).
- `BienDoiTrang` mỗi trang từ `giai_trang` (thao tác chung + riêng); xoay chung đổi → dựng lại bố cục.
- Vùng xoá / bảo vệ quay cùng trang; vẽ trên trang nghiêng → hình chữ nhật trục gốc; chỉ hiện vùng của công cụ đang chọn.
- Crop: lúc đầu không có dải (0 %); phần bị cắt phủ hồng + lưới ô 5 px / caro chéo 6 px (`cfg.kieu_bo`), viền trắng mép phần giữ; Khung giữ: kéo → chế độ sửa (dời, 8 nút, Frame khoá tỉ lệ, Shift bỏ khoá; Trang chọn: cùng độ dời cho các trang chọn); Esc giữa kéo trả về; "Khổ ra ≈ W×H mm".
- Thanh nổi nhỏ cạnh vùng chọn (prototype `thanhVungHtml` ~834): tên · phạm vi · Mức xoá / khổ ra · ✕.
- Chuột phải gần góc / mép: xoá ghim / bảo vệ / cắt mép (X B C R khi menu mở), Xoay · nghiêng ▸, Áp cho, Xoá hết vùng vẽ (`ve_vung.rs:343`).
- Trang thu nhỏ: như Đích, huy hiệu ⟳ / ∠ / ✂ (chung mờ hơn riêng), viền xanh + ✓ khi chọn (qua `chon_trang`); bấm đúp / ⤢ / Space → phóng to (R2, phase 08 nối).
- Tiêu đề Gốc: ◂ ▸ · "Gốc: <đường dẫn>" · × tròn (đóng đầu vào → màn đầu, gợi ý đóng dưới nút mở). Chỗ tab lọc chừa sẵn bề rộng cột ảnh nhỏ (R2 thêm tab). Tiêu đề Đích chỉ đường dẫn.
- Thanh đáy 1 dòng: "Tr.N: 0° · nghiêng 0,0° · W×H mm | 6 vùng chung · 0 riêng | Chạy: x xoay · y nghiêng · z cắt" (+ "· N trang trắng bỏ" ở R2) + `nut_chay`.

## Kiến trúc

- `gui/bien_hinh.rs` (mới, thuần): `BienHinh { o, xoay, nghieng_rad, k }`, `ra_man`, `ve_goc`, `ra_man_khung` / `ve_goc_khung` (chỉ 90°), `ty_le_o`.
- `gui/khung_trang.rs`: bố cục theo khổ đã xoay (`:178-190`); `khung_xem :295` (ảnh `:344-347`); `tieu_de_goc :368`, `tieu_de_dich :404`, `thanh_duoi :36`, `cot_anh_nho :418`, `man_trong :470`.
- `gui/ve_vung.rs`: `vung_tren_trang :62` theo `BienHinh`; `canh_tai` / `keo_vung` (`sua_vung.rs:163,180`) giữ toạ độ gốc; lớp Crop; thanh nổi; menu. Lọc vùng theo trang 1 lần / khung hình (800 vùng không chậm).
- `gui/xem_truoc.rs`: `YeuCau::Trang :40` thêm `bd`; `KetQua::Trang :47` thêm `noi_dung: Option<KhungCat>` (Frame Theo nội dung); luồng `:81` (xoá `:182`) → `xu_ly_anh`; kéo nghiêng: Gốc quay GPU, Đích xin khi dừng 150 ms (`the_he`).

## File liên quan

- Tạo `gui/bien_hinh.rs` (+ `mod bien_hinh;`). Sửa `gui/{khung_trang, ve_vung, xem_truoc}.rs`, điểm gọi trong `xoa_ghim/gui.rs`.

## Các bước

1. `bien_hinh.rs` + test (làm sớm được). 2. Bố cục + mesh Gốc + Đích cùng tỉ lệ. 3. Vùng theo biến hình, ẩn vùng công cụ kia. 4. Lớp Crop, khung giữ, Frame, Esc. 5. Thanh nổi, menu. 6. Ảnh nhỏ + chọn trang + bấm đúp. 7. Xem trước. 8. Tiêu đề, ×, thanh đáy.

## Kiểm thử

- `bien_hinh`: khứ hồi < 1e-4 cho 0/90/180/270 × −45, −3, 0, 7,5, 45°; góc trên trái gốc ở 90° → trên phải; `ty_le_o`.
- Khung giữ khoá A4 dọc giữ 210:297 (± 0,5 %), đổi chiều khi xoay 90°; Trang chọn 3 trang dời cùng độ.
- Dòng trạng thái: hàm tạo chuỗi khớp `giai_trang` (gồm xoay chung + Trang chọn đè 1 trang).
- Thời gian khung hình với 800 vùng trên file 200 trang: < 16 ms (đo trong kittest không GPU).
- `cargo test --release` xanh.

## Rủi ro

| Rủi ro | K × A | Giảm thiểu |
|---|---|---|
| Phase lớn nhất, dễ vượt giờ | TB × TB | 30h theo đánh giá; `bien_hinh` làm trước |
| Bắt chuột lệch trên trang nghiêng / phóng | TB × Cao | 1 nguồn biến hình; test khứ hồi |
| Vẽ lại Đích liên tục khi kéo | Cao × TB | Debounce 150 ms, `the_he` |
| Cuộn đồng bộ vỡ khi khổ ô đổi | TB × TB | Khổ ô tính 1 chỗ; dựng lại `neo_doc` / `bo_cuc_cu` (`gui.rs:273-275`) |
