---
phase: 3
title: "Mô hình + kho Xóa ghim (PHIEN_BAN 3, bỏ giới hạn 500 vùng, chuyển vùng riêng cũ)"
status: pending
priority: P1
release: R1
dependencies: []
---

# Phase 03 — Mô hình + kho [Mới, 13h, R1]

## Tổng quan

Kiểu dữ liệu cho vùng cắt, xoay / nghiêng (chung + riêng), cờ Tự chỉnh nghiêng; lưu kho Xóa ghim không làm bản cũ mất vùng xoá, không làm kết quả cũ thành "đổi cấu hình"; bỏ giới hạn 500 vùng; chuyển vùng riêng file cũ sang Trang chọn. Bản ghi Scan (QUET / NGHIENG / DUYET_FILE) để R2 (phase 05).

## Yêu cầu

- Phạm vi chung cho vùng **và** xoay / nghiêng: Mọi / Lẻ / Chẵn = chung (mọi file tick); Trang chọn = riêng file, mỗi trang 1 mục `ApTrang::MotTrang(t)`; ưu tiên Trang chọn > Lẻ / Chẵn > Mọi trang. Xoay / nghiêng chung là **mở rộng** so với prototype (prototype `datTT` chỉ gắn `file:S.sel`).
- Mép cắt mặc định 0 %: không tự tạo dải nào; bật 1 mép trong Crop → dải 3 % (`co_san_cat`).
- **Không giới hạn số vùng / thao tác** (bỏ `TOI_DA_VUNG`). Giải mã chỉ kiểm số khai báo × cỡ tối thiểu 1 mục ≤ số byte còn lại.
- `PHIEN_BAN` = 3 cho loại bản ghi mới; bố cục cũ vẫn ghi 2; đọc 1…3.

## Kiến trúc

### Kiểu

- `loi/vung.rs:68 LoaiVung`: thêm `Cat` (dải mép, `ViTri::Canh*`, sâu theo tỉ lệ) và `Giu` (khung giữ, `ViTri::Tay`); `la_cat()`; `co_san_cat(vi_tri)` (0,03).
- `loi/thao_tac.rs` (mới):
  - `ThaoTac { loai: Xoay | Nghieng, ap_trang, gia_tri: i16 }` — xoay 0/90/180/270 theo kim; nghiêng 0,1°, −450…450, dương = theo kim.
  - `BienDoiTrang { xoay: u16, nghieng: i16, khung: Option<KhungCat> }`; `KhungCat` tỉ lệ trang gốc, cạnh ≥ 0,02.
  - `giai_trang(vung_chung, vung_rieng, tt_chung, tt_rieng, trang, nghieng_tu_dong) -> BienDoiTrang`: mỗi loại thao tác 1 mục thắng (Trang chọn > Lẻ/Chẵn > Mọi; cùng mức sau thắng; mức thắng quyết định góc, **không cộng dồn**); khung = trang trừ dải mép sâu nhất mỗi phía, thay bằng khung giữ thắng nếu có (prototype `catTrang`).
  - `goc_tu_thanh(t) = 45·sign(t)·t²`, `thanh_tu_goc`.
  - Hiệu năng: `giai_trang` lọc theo trang; với 800 vùng × 200 trang chạy ≤ 5 ms tổng (đo ở test).
- `loi/xu_ly.rs:17 TuyChon`: `tu_nghieng: bool` (mặc định tắt; giao diện bật ở R2).

### Kho (`loi/kho.rs`)

| Bản ghi | Khoá | Nội dung | Phiên bản |
|---|---|---|---|
| `VUNG_THU_MUC`, `VUNG_FILE` (có) | thư mục / id | chỉ vùng xoá (lọc `!la_cat()`) | 2, byte như cũ |
| `THAO_TAC_THU_MUC` = `KHAC_TU+4` | thư mục | vùng cắt chung + `ThaoTac` chung (chỉ Mọi / Lẻ / Chẵn) | 3 |
| `THAO_TAC_FILE` = `KHAC_TU+5` | id PDF | vùng cắt riêng + `ThaoTac` riêng (chỉ `MotTrang`) | 3 |
| `KHAC_TU+6…+8` | — | để dành cho phase 05 (QUET, NGHIENG, DUYET_FILE) | 3 |

- `kho.rs:26 PHIEN_BAN` → 3; `Ghi::moi(luc)` (`:151`) → `Ghi::moi(pb, luc)`; `Doc::dau` (`:223`) nhận 1…3; mã loại vùng 3/4 chỉ hợp lệ ở bản ≥ 3.
- **Bỏ `TOI_DA_VUNG`** (`kho.rs:28`): `Doc::vung` (`:231`) thay `n > TOI_DA_VUNG` bằng `n.checked_mul(CO_VUNG)? <= còn lại` với `CO_VUNG = 48` byte (1+1+1+4+4×8+4+4+1); tương tự cho danh sách `ThaoTac`. Gỡ kiểm `sua_vung.rs:148,281`; test `kho.rs:509` đổi thành "khai số vùng lớn hơn số byte → `None`, không cấp bộ nhớ".
- Cờ (`:317 co_tuy_chon`): bit 5 `tu_nghieng`.
- Bộ nhớ: `ThuMuc.vung` / `VungFile.vung` chứa vùng xoá + cắt; `ThuMuc` / `VungFile` thêm `thao_tac`; tách khi ghi, gộp khi đọc (`:408, :416, :422, :427`).
- `ma_cau_hinh` (`:393`) → `(vung, thao_tac, tc, xuat)`; tiền tố cố định byte 2; phần mới chỉ nối khi có. Chỗ gọi: `loi/lo.rs:110`, `loi/xuat.rs:449`, `gui.rs:544`, test `xuat.rs:622,659`, `kho.rs:593-594`.
- `don` (`:462`): `THAO_TAC_THU_MUC` theo mốc, `THAO_TAC_FILE` theo `con_song`.
- Gói phiên `app/phien_lam_viec/xoa_ghim.rs` (`dong_goi :19`, vòng `:31`, `kiem :60`, `nhap :94`): thêm 2 loại mới; `PHIEN_BAN_GOI` giữ 2.

### Chuyển vùng riêng file cũ

- Lõi (`lo.rs`) không đổi: vùng riêng `TatCa/Le/Chan` vẫn áp đúng trang của file → file chưa mở lại vẫn ra như cũ.
- Màn mở file có vùng riêng kiểu cũ (biết số trang): `chuyen_vung_rieng_cu(vf, so_trang)` → mỗi vùng thành các vùng `MotTrang(t)`; ghi lại `VUNG_FILE`; nhật ký đang "đúng cấu hình" theo mã cũ → ghi `NhatKy.ma_cau_hinh` = mã mới (kết quả thật không đổi). Không còn giới hạn nên mọi file đều chuyển được.

## File liên quan

- Tạo `xoa_ghim/loi/thao_tac.rs`. Sửa `xoa_ghim/loi/{vung, kho}.rs`, `loi.rs`, `loi/xu_ly.rs` (struct), `app/phien_lam_viec/{xoa_ghim.rs, tests.rs}`.
- Để biên dịch / giữ test xanh: nhánh `match` `Cat` / `Giu` ở `gui/sua_vung.rs:294`, `gui.rs:797`, `gui/hop.rs:48`, `gui/ve_vung.rs:26`; gỡ `TOI_DA_VUNG` ở `sua_vung.rs:148,281`; test gãy do đổi chữ ký trong `xoa_ghim/gui/tests.rs` sửa ngay.

## Các bước

1. Kiểu + `giai_trang` + test. 2. Kho: phiên bản, tách / gộp, loại mới, cờ, bỏ giới hạn, `ma_cau_hinh`, `don`. 3. Chuyển vùng cũ + nhật ký. 4. Gói phiên. 5. Nhánh `match`, test xanh.

## Kiểm thử

- `kho.rs` (mở rộng `:582`): không dữ liệu mới → đúng byte `ban_cu::ma_hoa`; có vùng cắt + thao tác → `ban_cu::giai_ma` vẫn đủ vùng xoá; `ma_cau_hinh` không thao tác = `ban_cu::ma_cau_hinh`, thêm thao tác / `tu_nghieng` → khác; 800 vùng khứ hồi được; khai `u32::MAX` vùng với 10 byte → `None` không cấp bộ nhớ; cụt / thừa / loại 3 ở bản 2 / nghiêng > 450 → `None`; `don`.
- `thao_tac.rs`: thứ tự thắng (xoay chung Mọi 90° + Trang chọn 180° ở 1 trang của 1 file; nghiêng Lẻ + Mọi); khung giữ thắng mép; khung ≥ 0,02; `goc_tu_thanh`; đo thời gian 800 vùng × 200 trang.
- Thư mục cũ mở lại: không dải cắt, `ma_cau_hinh` không đổi.
- Chuyển vùng cũ: file 5 trang, vùng Lẻ → `MotTrang(0,2,4)`; `xoa_ghim_pdf_voi` cùng byte trước / sau; nhật ký vẫn "đã xoá".
- Gói phiên 2 loại mới (`app/phien_lam_viec/tests.rs`).

## Rủi ro

| Rủi ro | K × A | Giảm thiểu |
|---|---|---|
| Đổi tiền tố băm → mọi kết quả cũ "đổi cấu hình" | TB × Cao | Tiền tố cố định 2; test so `ban_cu` |
| Bản cũ gặp loại vùng 3/4 → bỏ cả bản ghi | Thấp × Cao | Vùng cắt không nằm trong `VUNG_*`; test `ban_cu::giai_ma` |
| Bản cũ (giới hạn 500) đọc `VUNG_*` có > 500 vùng → bỏ cả bản ghi | TB × Thấp | Chấp nhận (user chốt); ghi hướng dẫn: mở bằng bản cũ sẽ thấy như chưa có vùng |
| Bỏ giới hạn → gói lạ / hỏng làm phình bộ nhớ | Thấp × TB | Kiểm số × cỡ ≤ byte còn lại trước khi cấp; nội dung bản ghi đã chặn 64 MB (`chung/kho.rs:24`) |
| Xoay chung + Trang chọn cùng trang khó hiểu | TB × TB | Quy tắc mức thắng 1 chỗ; dòng trạng thái hiện góc cuối |

Rollback: revert; loại bản ghi mới bị bản cũ bỏ qua.
