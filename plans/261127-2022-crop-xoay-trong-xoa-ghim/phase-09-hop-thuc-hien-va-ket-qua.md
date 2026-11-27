---
phase: 9
title: "Hộp Thực hiện, chặn khi còn Nghi, kết quả, Danh sách"
status: pending
priority: P1
dependencies: [4, 5, 6]
---

# Phase 09 — Thực hiện [Chuyển 5h + Mới 3h = 8h]

## Tổng quan

Nút "▶ Thực hiện (N)" mở hộp chọn cách lưu + phạm vi xử lý (thay hộp Hủy | Xử lý hết | Chỉ file sửa hiện tại `chay.rs:167`); chặn khi còn trang Nghi; tiến độ; kết quả "✓ Đã xong N file (…)" + báo nhỏ; Ghi đè tự nạp lại. Nối nghiêng tự động + trang bỏ vào lượt chạy.

## Yêu cầu (prototype `hoiChayHtml` ~dòng 1301, `runHtml` ~1325, `chuaTHHtml`)

- Nút (`chay.rs:95,108`): "Thực hiện (N)" (N = file đã tick cần chạy), ▾ "Chạy lại mọi file đã tick (k)".
- Bấm: còn trang Nghi trong file đã tick → hộp **"Chưa thực hiện được"** ("Còn a trang Nghi trắng và b trang Nghi xoay chưa duyệt…" + nút Duyệt Nghi trắng / Duyệt Nghi xoay → chuyển bộ lọc) — như "Chưa tách được" của Tách (`tach_van_ban/gui/nut_tach.rs`).
- Hộp "Thực hiện xoá ghim / crop / xoay": tóm tắt "n file đã tick · m file có chỉnh sửa · k file không sửa"; **Lưu kết quả**: Thư mục riêng (đường dẫn, Đổi…) / Cạnh file gốc / Ghi đè file gốc (chữ đỏ "Thay thẳng file nguồn, không hoàn tác được"; nút chính đỏ "Ghi đè & thực hiện"); **Xử lý** (chỉ khi có cả 2 loại): Chỉ file có sửa (m) / Tất cả file đã tick (n); ☐ Nhớ lựa chọn này (lần sau **chỉ chọn sẵn**, hộp vẫn luôn hiện); Enter = thực hiện, Esc = huỷ. Chọn lưu ghi vào `CauHinhGhi` của thư mục.
- "Có sửa" = chưa chạy / cấu hình đổi / mất kết quả (theo `TrangThai`), như prototype tooltip — thay định nghĩa cũ `da_sua` (`chay.rs:146`, vùng riêng).
- Tiến độ: "Đang thực hiện…"; xong: tiêu đề xanh "✓ Đã xong N file (x trang xoá ghim · y crop · z xoay · w trang trắng bỏ) · t giây" + báo nhỏ góc dưới phải "Thực hiện xong — N file" 4 s; Ghi đè và file đang xem nằm trong lượt → nạp lại (đã có `chay.rs:254`).

## Kiến trúc

- `gui/hop_thuc_hien.rs` (mới): `HoiThucHien { kieu: KieuGhi, ghi_de, tat_ca, nho }`, `hop_thuc_hien(ctx)`, `hop_chua_thuc_hien(ctx)`; dùng `giao_dien::khung_hop` như các hộp hiện có.
- `gui/chay.rs`: `bam_chay :128` → kiểm Nghi → hộp; bỏ `hop_hoi_chay :167`; `bat_dau :196` truyền `VungChay` đủ (thao tác chung từ `tm`, riêng, thao tác riêng, trang bỏ = nhãn Trắng) + `tu_nghieng`; `hop_da_chay :318` theo mẫu mới; `trang_thai_file :58-62` lấy bản đang sửa (vùng riêng + thao tác + duyệt).
- `loi/lo.rs` + `loi/xuat.rs` (04 đã xong): `tu_nghieng` → trang cần đo vẽ, `nghieng::do_nghieng`, ghi `QUET.nghieng`; trang đo xong không cần đổi → **chép nguyên** (không ghi ảnh); `bo_trang` từ `quet::bo_trang`.
- `gui/danh_sach.rs` (`cac_dong :248`): chấm màu khi file có xoay / nghiêng tay (prototype `MAU_TT`), huy hiệu số trang bỏ.

## File liên quan

- Tạo `gui/hop_thuc_hien.rs` (+ `mod`). Sửa `gui/{chay, danh_sach}.rs`, `loi/{lo, xuat}.rs`.

## Các bước

1. Nối `tu_nghieng` + trang bỏ vào lõi + test. 2. Hộp chặn Nghi. 3. Hộp Thực hiện + nhớ lựa chọn. 4. Tiến độ / kết quả / báo nhỏ. 5. Danh sách.

## Kiểm thử

- Lõi: `tu_nghieng` với đệm có sẵn → không vẽ trang không cần đổi; trang đo 0° → băm ảnh trang = nguồn; trang bỏ không có trong file ra; `ma_cau_hinh` đổi khi đổi nhãn Trắng / Nội dung.
- Màn (không GPU): còn Nghi (kể cả trang dưới ngưỡng trắng chưa duyệt) → `hoi_thuc_hien = None`, hộp chặn bật; đã tick Nhớ → mở lại hộp có sẵn lựa chọn cũ; chọn Cạnh file gốc → `CauHinhGhi` thư mục đổi, danh sách đích dựng lại; "Chỉ file có sửa" chạy đúng tập.
- kittest + ảnh chụp: phase 10.

## Rủi ro

| Rủi ro | K × A | Giảm thiểu |
|---|---|---|
| Ghi đè nhầm | Thấp × Cao | Nút đỏ, chữ cảnh báo, không nhớ Ghi đè nếu chưa tick Nhớ |
| Bật Tự chỉnh nghiêng làm lượt đầu chậm (vẽ mọi trang) | Cao × TB | Ghi ở dòng Cấu hình; đệm cho lượt sau |
| Đổi nghĩa "có sửa" làm người dùng quen hộp cũ bối rối | TB × Thấp | Tooltip như prototype |
