---
phase: 9
title: "Hộp Thực hiện, chặn khi còn Nghi, kết quả, Danh sách"
status: pending
priority: P1
release: R2
dependencies: [5]
---

# Phase 09 — Thực hiện [Chuyển + Mới, 10h, R2]

## Tổng quan

Thay hộp hỏi cũ (`chay.rs:167 hop_hoi_chay`, giữ ở R1) bằng hộp Thực hiện: cách lưu + phạm vi xử lý + Nhớ lựa chọn (chỉ chọn sẵn); chặn khi còn Nghi; tiến độ; "✓ Đã xong N file (…)" + báo nhỏ; bỏ trang gán Trắng khi chạy. Mọi hộp gọi từ `chay.rs:263 cac_hop` — không sửa `gui.rs` (08 giữ ở đợt này).

## Yêu cầu (prototype `hoiChayHtml` ~1301, `runHtml` ~1325, `chuaTHHtml`)

- Bấm "Thực hiện (N)": còn trang Nghi (kể cả dưới ngưỡng trắng chưa duyệt) trong file đã tick → **"Chưa thực hiện được"** + nút Duyệt Nghi trắng / Duyệt Nghi xoay (đặt bộ lọc của 08 qua trạng thái màn) — như "Chưa tách được" của Tách (`tach_van_ban/gui/nut_tach.rs`).
- Hộp "Thực hiện xoá ghim / crop / xoay": "n file đã tick · m có chỉnh sửa · k không sửa"; Lưu kết quả: Thư mục riêng (Đổi…) / Cạnh file gốc / Ghi đè file gốc (chữ đỏ, nút đỏ "Ghi đè & thực hiện"); Xử lý (khi có cả 2 loại): Chỉ file có sửa (m) / Tất cả file đã tick (n); ☐ Nhớ lựa chọn này → **lần sau chọn sẵn**, hộp **luôn hiện**; Enter / Esc.
- "Có sửa" = chưa chạy / đổi cấu hình / mất kết quả (theo `TrangThai`) — đổi nghĩa `da_sua` (`chay.rs:146`).
- Xong: "✓ Đã xong N file (x trang xoá ghim · y crop · z xoay · w trang trắng bỏ) · t giây", báo nhỏ 4 s; Ghi đè + file đang xem → nạp lại (`chay.rs:254`).
- Thanh đáy thêm "· N trang trắng bỏ"; Danh sách: chấm màu file có xoay / nghiêng, huy hiệu số trang bỏ.

## Kiến trúc

- `gui/hop_thuc_hien.rs` (mới): `HoiThucHien { kieu, ghi_de, tat_ca, nho }`, `hop_thuc_hien(ctx)`, `hop_chua_thuc_hien(ctx)` (`giao_dien::khung_hop`).
- `gui/chay.rs`: `bam_chay :128` → kiểm Nghi → hộp; bỏ `hop_hoi_chay`; `bat_dau :196` truyền `VungChay` đủ (thao tác chung + riêng + `bo_trang`) + `tu_nghieng`; `hop_da_chay :318` mẫu mới; `trang_thai_file :58-62` bản đang sửa.
- `chung/cau_hinh.rs:97`: `nho_thuc_hien: Option<(KieuGhi, bool)>` (chọn sẵn).
- `gui/danh_sach.rs :248`: chấm / huy hiệu.

## File liên quan

- Tạo `gui/hop_thuc_hien.rs` (+ `mod` — dòng duy nhất trong `gui.rs`, gộp đầu đợt trước 08). Sửa `gui/{chay, danh_sach}.rs`, `chung/cau_hinh.rs`.

## Các bước

1. Hộp chặn Nghi. 2. Hộp Thực hiện + Nhớ. 3. Truyền bỏ trang + tự nghiêng vào lượt chạy. 4. Tiến độ / kết quả / báo nhỏ. 5. Danh sách, thanh đáy (dòng nhỏ trong `khung_trang.rs` do 08 làm cùng đợt → 09 trả số qua hàm `so_trang_bo()` trong `chay.rs`, 08 gọi).

## Kiểm thử

- Màn (không GPU): còn Nghi → hộp chặn; Nhớ → mở lại có sẵn lựa chọn cũ, hộp vẫn hiện; chọn Cạnh file gốc → `CauHinhGhi` thư mục đổi, danh sách đích dựng lại; Chỉ file có sửa chạy đúng tập.
- Lõi: trang bỏ không có trong file ra; `ma_cau_hinh` đổi theo nhãn.
- `cargo test --release` xanh.

## Rủi ro

| Rủi ro | K × A | Giảm thiểu |
|---|---|---|
| Ghi đè nhầm | Thấp × Cao | Nút đỏ, chữ cảnh báo, hộp luôn hiện |
| Đổi nghĩa "có sửa" | TB × Thấp | Tooltip như prototype |
| Tự chỉnh nghiêng làm lượt đầu chậm | Cao × TB | Ghi ở Cấu hình; đệm `NGHIENG` cho lượt sau |
