---
phase: 3
title: "Mô hình + kho Xóa ghim (PHIEN_BAN 3, chuyển vùng riêng cũ)"
status: pending
priority: P1
dependencies: []
---

# Phase 03 — Mô hình + kho [Mới, 10h — +2h cho xoay / nghiêng chung]

## Tổng quan

Kiểu dữ liệu cho vùng cắt, thao tác xoay / nghiêng (chung + riêng), trang bỏ (người duyệt gán Trắng), cờ Tự chỉnh nghiêng; lưu kho Xóa ghim không làm bản cũ mất vùng xoá, không làm kết quả cũ thành "đổi cấu hình"; chuyển vùng riêng file cũ sang mô hình "Trang chọn".

## Yêu cầu

- Phạm vi: Mọi / Lẻ / Chẵn → **chung** (mọi file tick); **Trang chọn** → riêng file, mỗi trang 1 vùng `ApTrang::MotTrang(t)` (prototype `phamViDs` / `capMoi` ~dòng 792–809). Không cần kiểu phạm vi mới.
- Xoay 90° / nghiêng tay: **cùng mô hình phạm vi với vùng** — Mọi / Lẻ / Chẵn = chung (mọi file tick), Trang chọn = riêng file từng trang; ưu tiên Trang chọn > Lẻ / Chẵn > Mọi trang. **Mở rộng** so với prototype (prototype `datTT` chỉ gắn `file:S.sel`).
- Mép cắt mặc định **0 %** (không có dải nào); 3 % chỉ là cỡ khởi đầu khi người dùng bật 1 mép trong Crop. Không đổi kết quả thư mục cũ.
- Mỗi trang ≤ 1 khung giữ thắng theo mức: Trang chọn > Lẻ / Chẵn > Mọi trang; khung giữ thắng dải mép.
- `PHIEN_BAN` = 3; đọc 1, 2, 3.

## Kiến trúc

### Kiểu

- `loi/vung.rs:68 LoaiVung`: thêm `Cat` (dải mép, `ViTri::Canh*`, sâu theo tỉ lệ, mặc định 0,03) và `Giu` (khung giữ, `ViTri::Tay`); `LoaiVung::la_cat()`; `co_san_cat(vi_tri)`.
- `loi/thao_tac.rs` (mới):
  - `ThaoTac { loai: Xoay | Nghieng, ap_trang, gia_tri: i16 }` — xoay 0/90/180/270 theo kim; nghiêng đơn vị 0,1°, −450…450, dương = theo kim.
  - `BienDoiTrang { bo: bool, xoay: u16, nghieng: i16, khung: Option<KhungCat> }`; `KhungCat { x, y, rong, cao }` tỉ lệ trang **gốc**, cạnh ≥ 0,02.
  - `giai_trang(chung, rieng, thao_tac_chung, thao_tac_rieng, bo_trang, trang, nghieng_tu_dong) -> BienDoiTrang`: thao tác mỗi loại 1 cái thắng — gộp chung (chỉ Mọi / Lẻ / Chẵn) + riêng (chỉ `MotTrang`), Trang chọn > Lẻ/Chẵn > Mọi, cùng mức sau thắng (prototype `hieuLuc`); xoay **không cộng dồn** giữa mức (mức thắng quyết định góc); khung = trang trừ dải mép sâu nhất mỗi phía, **thay bằng** khung giữ thắng nếu có (prototype `catTrang` ~dòng 421).
  - `goc_tu_thanh(t) = 45·sign(t)·t²`, `thanh_tu_goc` nghịch đảo (dùng cho thanh trượt).
- `loi/xu_ly.rs:17 TuyChon`: thêm `tu_nghieng: bool` (mặc định tắt). Không có cờ tự xoay: hướng đi qua Scan hướng + duyệt (prototype `tuX = 0`).

### Kho (`loi/kho.rs`)

| Bản ghi | Khoá | Nội dung | Phiên bản |
|---|---|---|---|
| `VUNG_THU_MUC`, `VUNG_FILE` (có) | thư mục / id | **chỉ vùng xoá** (lọc `!la_cat()`) | 2, byte như cũ |
| `THAO_TAC_THU_MUC` = `KHAC_TU+4` | thư mục | vùng cắt chung + `ThaoTac` chung (Mọi / Lẻ / Chẵn) | 3 |
| `THAO_TAC_FILE` = `KHAC_TU+5` | id PDF | vùng cắt riêng + `ThaoTac` | 3 |
| `QUET` = `KHAC_TU+6` | id PDF | đệm Scan hướng (codec ở `kho_quet.rs`, phase 05) | 3 |
| `DUYET_FILE` = `KHAC_TU+7` | id PDF | nhãn duyệt từng trang (Trắng / Nội dung) + cờ "đã xác nhận xoay" (codec phase 05); chỉ nhãn Trắng mới làm bỏ trang | 3 |

- `kho.rs:26 PHIEN_BAN` → 3; `Ghi::moi(luc)` (`:151`) → `Ghi::moi(pb, luc)`, bố cục cũ truyền 2; `Doc::dau` (`:223`) nhận `1..=3`; mã loại vùng 3/4 chỉ hợp lệ khi phiên bản ≥ 3.
- Cờ (`:317 co_tuy_chon`): bit 5 `tu_nghieng` (bản cũ chỉ đọc bit 0–4).
- Bộ nhớ: `ThuMuc.vung` / `VungFile.vung` chứa cả vùng xoá + cắt; tách khi ghi, gộp khi đọc (`doc_thu_muc :408`, `ghi_thu_muc :416`, `doc_vung_file :422`, `ghi_vung_file :427`). `ThuMuc` và `VungFile` cùng thêm `thao_tac` (kiểm khi giải mã: chung chỉ Mọi / Lẻ / Chẵn, riêng chỉ `MotTrang`).
- `ma_cau_hinh` (`:393`) → `(vung, thao_tac /* chung rồi riêng */, bo_trang: &[u32], tc, xuat)`: tiền tố cố định byte 2, `g.vung` như cũ, **chỉ khi** có thao tác / trang bỏ thì nối thêm. Chỗ gọi: `loi/lo.rs:110`, `loi/xuat.rs:449`, `gui.rs:544`, test `xuat.rs:622,659`, `kho.rs:593-594`.
- `don` (`:462`): `THAO_TAC_THU_MUC` theo mốc; `THAO_TAC_FILE`, `QUET`, `DUYET_FILE` theo `con_song`.
- Gói phiên `app/phien_lam_viec/xoa_ghim.rs`: `dong_goi` (`:19`, vòng `:31`) + `kiem` (`:60`) + `nhap` (`:94`) thêm `THAO_TAC_THU_MUC` (khoá `KHOA_THU_MUC`), `THAO_TAC_FILE`, `DUYET_FILE`; không gói `QUET` (đo lại được). `PHIEN_BAN_GOI` giữ 2.

### Mép cắt mặc định

Không tạo dải `Cat` nào khi mở thư mục (mặc định 0 %). Bật 1 mép trong Crop → tạo dải sâu 3 % (`co_san_cat`) theo phạm vi đang chọn. Thư mục cũ mở lại: không đổi cấu hình, kết quả vẫn "đã xoá".

### Chuyển vùng riêng file cũ

Hiện vùng vẽ Mọi / Lẻ / Chẵn rơi vào riêng file (`gui.rs:783 PhamVi::File`). Mô hình mới không còn cấp File.
- Lõi chạy (`lo.rs`) **không đổi**: vùng riêng `TatCa/Le/Chan` vẫn áp đúng các trang của file → file chưa mở lại vẫn ra kết quả như cũ.
- Khi màn mở 1 file có vùng riêng kiểu cũ (lúc này biết số trang): `chuyen_vung_rieng_cu(vf, so_trang)` thay mỗi vùng bằng các vùng `MotTrang(t)` cho đúng các trang nó áp; ghi lại `VUNG_FILE`; nếu nhật ký file đang "đúng cấu hình" theo mã cũ thì ghi lại `NhatKy.ma_cau_hinh` = mã mới (kết quả thật không đổi vì cùng vùng, cùng trang) → không hiện "đổi cấu hình" oan.
- Giới hạn `TOI_DA_VUNG` (500 / bản ghi): file nhiều trang × nhiều vùng có thể vượt → không chuyển file đó, giữ kiểu cũ, gắn nhãn "riêng file (cũ)" trên vùng (sửa phạm vi thì chuyển từng vùng).

## File liên quan

- Tạo: `xoa_ghim/loi/thao_tac.rs`. Sửa: `xoa_ghim/loi/{vung, kho}.rs`, `loi.rs`, `loi/xu_ly.rs` (struct), `app/phien_lam_viec/{xoa_ghim.rs, tests.rs}`.
- Chỉ để biên dịch (thêm nhánh `match` cho `Cat` / `Giu`, tên "Cắt" / "Khung giữ"): `gui/sua_vung.rs:294`, `gui.rs:797`, `gui/hop.rs:48`, `gui/ve_vung.rs:26` — làm trước khi 06/07 bắt đầu.

## Các bước

1. Kiểu + `giai_trang` + test.
2. Kho: phiên bản, tách / gộp, loại mới, cờ, `ma_cau_hinh`, `don`.
3. `chuyen_vung_rieng_cu` + cập nhật nhật ký tương đương.
4. Gói phiên.
5. Nhánh `match` ở GUI.

## Kiểm thử

- `kho.rs` (mở rộng `thu_muc_doc_duoc_giua_ban_cu_va_moi` `:582`): không dữ liệu mới → đúng byte `ban_cu::ma_hoa`; có vùng cắt + thao tác → `ban_cu::giai_ma` vẫn ra đủ vùng xoá; `ma_cau_hinh` không thao tác = `ban_cu::ma_cau_hinh`, thêm thao tác / trang bỏ / `tu_nghieng` → khác; dữ liệu cụt / thừa / loại 3 trong bản 2 / nghiêng > 450 → `None`; `don` 4 loại mới.
- `thao_tac.rs`: thứ tự thắng (gồm xoay chung Mọi trang 90° + Trang chọn 180° ở 1 trang → 180° trang đó, 90° các trang khác của mọi file; nghiêng chung Lẻ + Mọi trang); khung giữ thắng mép; mép sâu nhất; khung ≥ 0,02; `goc_tu_thanh(±1)=±45`, `(0,1)=0,45`, khứ hồi.
- Chuyển vùng cũ: file 5 trang, vùng Lẻ → 3 vùng `MotTrang(0,2,4)`; `xoa_ghim_pdf_voi` ra **cùng byte** trước / sau chuyển; nhật ký vẫn "đã xoá"; vượt 500 → giữ nguyên.
- Thư mục mới / cũ mở ra: không có dải cắt nào; `ma_cau_hinh` không đổi.
- Gói phiên: xuất / nhập 3 loại mới (`app/phien_lam_viec/tests.rs`).
- `cargo test --release xoa_ghim::loi phien_lam_viec`.

## Rủi ro

| Rủi ro | K × A | Giảm thiểu |
|---|---|---|
| Đổi tiền tố băm → mọi kết quả cũ "đổi cấu hình" | TB × Cao | Tiền tố cố định 2; test so `ban_cu` |
| Bản cũ gặp loại vùng 3/4 → bỏ cả bản ghi | Thấp × Cao | Vùng cắt không bao giờ trong `VUNG_*`; test `ban_cu::giai_ma` |
| Chuyển vùng cũ làm lệch kết quả | Thấp × Cao | Test byte trước / sau; chỉ ghi nhật ký mới khi tương đương |
| Xoay chung + xoay Trang chọn cùng trang gây hiểu nhầm (không cộng dồn) | TB × TB | Quy tắc mức thắng 1 chỗ (`giai_trang`); dòng trạng thái hiện góc cuối; test |

Rollback: revert; bản ghi loại mới bị bản cũ bỏ qua.

## Câu hỏi mở

- Không còn (user đã chốt: mép mặc định 0 %; PHIEN_BAN 3 chỉ cho bản ghi mới; xoay / nghiêng có mức chung).
