---
phase: 4
title: "Lõi xuất: xoay / nghiêng / cắt, /Rotate + CropBox, hạ lô khi nghiêng"
status: pending
priority: P1
release: R1
dependencies: [3]
---

# Phase 04 — Lõi xuất trong `xuat.rs` [Mới, 18h, R1]

## Tổng quan

Mỗi trang: xoá ghim trên ảnh gốc → xoay 90° → nghiêng quanh tâm 100 % → cắt → tô phần hở. Chỉ xoay → chép + `/Rotate`; chỉ cắt (± xoay, không xoá, không nghiêng) → chép + `CropBox` / `MediaBox`. Một hàm xử lý ảnh dùng chung cho xuất và xem trước. Bỏ trang (nhãn Trắng) và Tự chỉnh nghiêng nối ở R2 (phase 05 / 09).

## Yêu cầu

- Khung giữ / dải mép lưu theo toạ độ **trang gốc chưa xoay** (như vùng xoá); `giai_trang` đổi sang trang đã xoay 90° (`xoay_khung`) nên đổi góc xoay sau đó vẫn cắt đúng phần nội dung đã chọn.
- Khổ ra = khung cắt **đã đổi sang trang đã xoay** × khổ đã xoay 90°; không cắt = khổ đã xoay.
- Phần hở: màu nền trung bình dải viền; `nen_trang` → trắng.
- Không thao tác mới → byte như cũ (kiểm thử tải trùng byte).
- **Lô 10 tự hạ còn 4 trang** khi file có trang nghiêng (bộ nhớ: A4 600 dpi ~100 MB / ảnh `xuat.rs:23`, nghiêng cần ảnh thứ 2).

## Kiến trúc

### `loi/bien_doi.rs` (mới)

`xoay_90` · `xoay_nghieng(Anh, do_01, nen)` (song tuyến; dương = theo kim; đích lấy mẫu R(−θ)) · `mau_nen_vien` (trung vị viền 2 %, bỏ điểm xám < 80) · `khung_sau_xoay` · `cat` · `kho_ra` · `xu_ly_anh(anh, dpi, vung_xoa, trang, bd, tc, ai)`.

### `loi/xuat.rs`

- `VungChay { chung, rieng, tt_chung, tt_rieng }` + `tat_ca()` / `thao_tac()` (chung rồi riêng — cùng thứ tự `ma_cau_hinh`). `xoa_ghim_pdf_voi` (`:198`) nhận `&VungChay`; vỏ `xoa_ghim_pdf` (`:191`) giữ → không đổi `kiem_thu_tai.rs:191`, `doi_chieu.rs:139`, test `:518,533`.
- Vòng trang (thay `co_vung :209`): `bd = giai_trang(..)`; `ve = co_vung_xoa || bd.nghieng != 0`;
  - `!ve && bd.khung` → `ghep_trang_cat(&src, so, &mut dst, &mut ghep, thu_tu, xoay, khung)`;
  - `!ve && xoay != 0` → `ghep_trang(.., xoay)` (`chung/pdf/cat.rs:36`, `dat_goc :85`);
  - còn lại chép như cũ (`:237`); `ve` → vẽ, cắt trên ảnh.
  - `thu_tu` (chỉ số đích) tách khỏi `so` để R2 bỏ trang được.
- Lô (`:212-231`): `buoc = if co_nghieng_trong_file { 4 } else if lo_10 { LO_TRANG } else { 1 }` (hằng `LO_TRANG_NGHIENG = 4`).
- `KetQuaFile` (`:160`): thêm `so_xoay, so_nghieng, so_cat`, `so_trang_ra`.
- `xoa_ghim_file_voi` (`:423`): `ma_cau_hinh(&vc.tat_ca(), &vc.thao_tac(), tc, xuat)`.

### `chung/pdf/cat.rs` — `ghep_trang_cat` (mới, cạnh `ghep_trang`)

- `ghep_trang` chép cả `CropBox` / `MediaBox` / `Rotate` kế thừa (`cat.rs:11,49-55`); toạ độ vùng là toạ độ **sau** `/Rotate` + `CropBox` (`ve_trang` lấy `bounds()` — `xuat.rs:149-155`).
- Đổi khung (tỉ lệ trang đã hiện) → hộp trong toạ độ trang: bỏ `/Rotate` sẵn có, cộng gốc `CropBox` (hoặc `MediaBox`), nhân `UserUnit` nếu có; đặt `CropBox` = `MediaBox` = hộp mới; **kẹp `TrimBox` / `BleedBox` / `ArtBox`** vào hộp mới (bỏ nếu rỗng); rồi `dat_goc` cộng xoay mới.

### `loi/xu_ly.rs`, `loi/lo.rs`

- `xoa_ghim_trang :254`, `khung_ai :236` bỏ qua vùng `la_cat()`.
- `lo.rs chay_voi :41` dựng `VungChay` (thao tác chung truyền vào cùng vùng chung; riêng từ kho); `TinhTrangFile :77` thêm `thao_tac`; `trang_thai :108`.

## File liên quan

- Tạo `loi/bien_doi.rs`. Sửa `loi/{xuat, xu_ly, lo}.rs`, `chung/pdf/cat.rs` (thêm hàm, không đổi `ghep_trang`).

## Các bước

0. Dùng mốc TSV chụp trên `$S/kho/pdf_10k` ở `main` trước R1 (10a).
1. `bien_doi.rs` + test. 2. `VungChay`, vỏ. 3. Vòng trang + `/Rotate`. 4. `ghep_trang_cat` + test hộp. 5. Hạ lô. 6. `xu_ly.rs`, `lo.rs`.

## Kiểm thử

- `bien_doi`: `xoay_90` ×4 = gốc; +2° đúng ± 0,1°, góc = `nen`; `mau_nen_vien` bỏ viền đen; `xoay_khung` / `khung_ve_goc` khứ hồi 4 góc; khung lưu theo trang gốc → khổ ra = khung đã đổi × khổ đã xoay.
- `xuat` (PDF `chung::thu_nghiem`):
  - chỉ xoay → `/Rotate` mới, `hash_anh_trang` (`cat.rs:96`) = nguồn, `dpi = 0`;
  - chỉ cắt → `CropBox` / `MediaBox` mới, băm ảnh = nguồn, chữ vector trích được; với nguồn `/Rotate 0/90/180/270`, MediaBox gốc ≠ 0, có `TrimBox` / `ArtBox` / `BleedBox`, có `UserUnit 2` → `bounds()` MuPDF khớp khung mong đợi ± 0,5 pt, hộp phụ nằm trong;
  - nghiêng + cắt → khổ đúng, Nền trắng không viền tối;
  - xoay chung Mọi 90° + Trang chọn 180° trang 2 file A → đúng từng trang của 2 file;
  - không thao tác → byte = trước; Lô 10 + file có nghiêng → số trang vẽ đồng thời ≤ 4 (kiểm hàm chọn cỡ lô); RSS đỉnh đo thật ở kiểm thử tải 10a.
- `lo.rs` (`:126`): thêm thao tác → `DaXoa { dung_cau_hinh: false }`.
- Tải: `DEMA4_TAI=$S/kho/pdf_10k DEMA4_TAI_RA=<ra> cargo test --release kiem_thu_tai::xoa_ghim -- --ignored --test-threads 1` → trùng byte mốc, `trang/s` lệch ≤ 5 %.

## Rủi ro

| Rủi ro | K × A | Giảm thiểu |
|---|---|---|
| Hộp trang sai với `/Rotate`, gốc lệch, hộp phụ, `UserUnit` | TB × Cao | 1 hàm đổi toạ độ; ma trận test trên |
| Bộ nhớ khi nghiêng | TB × Cao | Hạ lô còn 4; nhận `Anh` theo giá trị, nhả ngay; đo RSS ở 10a |
| Nội suy làm ảnh đen trắng thành xám | Cao × Thấp | Chấp nhận, ghi hướng dẫn |
| Cắt bằng CropBox: phần ngoài vẫn trong file | Chắc × Thấp | Đúng ý (giữ vector); ghi hướng dẫn |

Rollback: revert; vỏ `xoa_ghim_pdf` giữ đường cũ.
