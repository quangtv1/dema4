---
phase: 11
title: "Tài liệu theo từng bản"
status: pending
priority: P3
release: "R1 (11a) + R2 (11b)"
dependencies: ["11a: 10a", "11b: 10b"]
---

# Phase 11 — Tài liệu [11a 1h · 11b 1h]

## 11a — R1

- `docs/system-architecture.md`: `giao_dien/` thêm `bo_chon`, `anh_nho`, `luoi_chon`, `tab_loc`, `thanh_hoi`; dòng `xoa_ghim/` thêm cắt / xoay / nghiêng; số test.
- `docs/huong-dan/tao-huong-dan.js` (dòng Xóa ghim `:151` + phần Xóa ghim): Xóa ghim / Crop (Tab), phạm vi (vùng và xoay / nghiêng áp file đã tick; Trang chọn), R / Shift+R, `[ ]`, `0`, Alt+← / Alt+→, Frame, mép cắt bật → 3 %, thứ tự xử lý, khổ đổi khi cắt / xoay (Đếm A4 kết quả khác), cắt chỉ bằng CropBox giữ nội dung ẩn, bản cũ không đọc được thư mục có > 500 vùng.

## 11b — R2

- `docs/system-architecture.md`: `chung/phan_tich/` (huong_trang, chi_so_trang, doc_ma, phan_tich_trang, hang_doi, dung_luong); bảng ngoại lệ: thu hẹp dòng `chung/kho.rs, cache_trang.rs, cau_hinh.rs → tach_van_ban::loi` (còn `Nhan`, `Xoay`).
- Hướng dẫn: Scan hướng (dùng chung kết quả Tách, ngưỡng Cấu hình Tách), Nghi trắng / Nghi xoay, phóng to, Tự chỉnh nghiêng, hộp Thực hiện, chỉ trang gán Trắng bị bỏ.

## Kiểm thử

- Grep tên module khớp code; số test khớp `cargo test --release`.

## Rủi ro

| Rủi ro | K × A | Giảm thiểu |
|---|---|---|
| Tài liệu lệch hành vi | TB × Thấp | Viết sau khi kiểm thử từng bản qua |
