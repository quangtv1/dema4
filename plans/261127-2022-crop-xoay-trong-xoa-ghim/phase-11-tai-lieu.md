---
phase: 11
title: "Tài liệu"
status: pending
priority: P3
dependencies: [10]
---

# Phase 11 — Tài liệu [2h]

## Tổng quan

Cập nhật tài liệu kiến trúc + hướng dẫn người dùng theo hành vi mới; không tạo markdown mới ngoài `plans/`.

## Nội dung

- `docs/system-architecture.md`:
  - cây `chung/`: `huong_trang`, `chi_so_trang`; cây `giao_dien/`: `bo_chon`, `anh_nho`, `tab_loc`, `thanh_hoi`, `hop_phong_to`;
  - dòng `xoa_ghim/`: thêm cắt / xoay / nghiêng, Scan hướng;
  - bảng ngoại lệ: dòng `chung/kho.rs, cache_trang.rs → tach_van_ban::loi` thu hẹp (không còn kiểu kết quả phân tích, chỉ còn nhãn `Nhan` / `Xoay` nếu vẫn dùng);
  - mục Kiểm tra: số test mới.
- `docs/huong-dan/tao-huong-dan.js`: dòng Xóa ghim (`:151`) + phần Xóa ghim: Xóa ghim / Crop (Tab), phạm vi (vùng áp file đã tick; Trang chọn), nhóm Xoay (chung Mọi / Lẻ / Chẵn hoặc Trang chọn) + R / Shift+R, `[ ]`, `0`, Alt+← / Alt+→, Frame, Scan hướng + Nghi trắng / Nghi xoay, hộp Thực hiện, thứ tự xử lý, khổ trang đổi khi cắt / xoay (Đếm A4 kết quả khác), chỉ trang người duyệt gán Trắng bị bỏ; trang chỉ cắt giữ nội dung ngoài khung (ẩn bằng CropBox). Sinh lại nếu file có lệnh sinh.

## Kiểm thử

- Grep tên module trong tài liệu khớp code; số test khớp `cargo test --release`.

## Rủi ro

| Rủi ro | K × A | Giảm thiểu |
|---|---|---|
| Tài liệu lệch hành vi | TB × Thấp | Viết sau khi 10 qua |
