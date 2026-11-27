---
phase: 4
title: "Xử lý lõi: xoay / nghiêng / cắt / bỏ trang, /Rotate + CropBox nhanh"
status: pending
priority: P1
dependencies: [3]
---

# Phase 04 — Xử lý lõi trong `xuat.rs` [Mới, 10h — +2h đường CropBox + thao tác chung]

## Tổng quan

Mỗi trang: bỏ nếu người duyệt gán Trắng → xoá ghim trên ảnh gốc → xoay 90° → nghiêng quanh tâm 100 % → cắt → tô phần hở. Trang chỉ xoay 90° → chép trang + `/Rotate`; trang chỉ cắt (± xoay 90°, không vùng xoá, không nghiêng) → chép trang + đặt `CropBox` / `MediaBox` (không vẽ lại, giữ chữ vector). Một hàm xử lý ảnh dùng chung cho xuất và xem trước (Đích = file ra).

## Yêu cầu

- Khổ ra = khung cắt × khổ đã xoay 90° (điểm); không cắt = khổ đã xoay.
- Phần hở: màu nền trung bình đo ở dải viền; `TuyChon.nen_trang` → trắng.
- Không thao tác mới → đường xử lý giữ nguyên byte (kiểm thử tải so khớp).
- Nghiêng tự động (`tu_nghieng`) nhận từ ngoài (phase 05 / 09 nối); phase này nhận `0`.

## Kiến trúc

### `loi/bien_doi.rs` (mới, không egui)

- `xoay_90(Anh, goc) -> Anh` (không mất mát) · `xoay_nghieng(Anh, do_01, nen) -> Anh` (cùng cỡ, song tuyến; dương = theo kim trên màn: điểm đích lấy mẫu tại R(−θ)) · `mau_nen_vien(&Anh)` (trung vị dải viền 2 %, bỏ điểm xám < 80 — viền đen máy scan; rỗng → trắng; khác `xu_ly.rs:63 mau_nen` dùng cho vết ghim) · `khung_sau_xoay(KhungCat, xoay)` (= `xoayKhung` prototype) · `cat(Anh, KhungCat)` · `kho_ra(kho_goc, &BienDoiTrang)` · `xu_ly_anh(anh, dpi, vung_xoa, trang, bd, tc, ai) -> Anh`.

### `loi/xuat.rs`

- `VungChay { chung, rieng, thao_tac_chung, thao_tac_rieng, bo_trang: Vec<u32> }` + `tat_ca()` / `thao_tac()` (chung rồi riêng — cùng thứ tự với `ma_cau_hinh`). `xoa_ghim_pdf_voi` (`:198`) nhận `&VungChay`; giữ vỏ `xoa_ghim_pdf(nguon, vung, …)` (`:191`) → không đổi chỗ gọi `kiem_thu_tai.rs:191`, `doi_chieu.rs:139`, test `xuat.rs:518,533`.
- Vòng trang (thay `co_vung` `:209`): `bd = giai_trang(..)`; `bd.bo` → không chép trang; `ve = co_vung_xoa || nghieng != 0 || khung` ; `ve = co_vung_xoa || nghieng != 0`; `!ve && khung.is_some()` → `ghep_trang_cat(&src, so, &mut dst, &mut ghep, thu_tu, xoay, khung)` — hàm mới cạnh `ghep_trang` (`chung/pdf/cat.rs:36`): chép trang, đặt `CropBox` = `MediaBox` = khung đổi về toạ độ hộp trang **trước `/Rotate`** (tính ngược `/Rotate` sẵn có + xoay mới), rồi `dat_goc` (`:85`); `!ve && xoay != 0` → `ghep_trang(.., xoay)`; còn lại chép như cũ (`:237`). Chỉ số đích `thu_tu` tách khỏi `so` (vì có trang bỏ). Đã phải vẽ (vùng xoá / nghiêng) thì cắt trên ảnh.
- `xu_ly_trang` (`:182`): vẽ → `khung_ai` + `xoa_ghim_trang` (chỉ vùng xoá) → `xu_ly_anh` → mã hoá; khổ = `kho_ra`.
- `KetQuaFile` (`:160`): thêm `so_xoay, so_nghieng, so_cat, so_bo`; `so_trang` = số trang nguồn, thêm `so_trang_ra`. `trang_xu_ly` = trang đã đổi (vẽ lại / `/Rotate`).
- `xoa_ghim_file_voi` (`:423`): `NhatKy.ma_cau_hinh = ma_cau_hinh(&vc.tat_ca(), &vc.thao_tac, &vc.bo_trang, tc, xuat)`.

### `loi/xu_ly.rs`, `loi/lo.rs`

- `xoa_ghim_trang` (`:254`), `khung_ai` (`:236`) bỏ qua vùng `la_cat()` (phòng thủ — xem trước truyền cả danh sách).
- `lo.rs chay_voi` (`:41`) dựng `VungChay` (thao tác chung truyền vào cùng vùng chung; riêng + thao tác riêng + trang bỏ từ kho); `TinhTrangFile` (`:77`) thêm `thao_tac`, `bo_trang`; `trang_thai` (`:108`) truyền vào `ma_cau_hinh`.

## File liên quan

- Tạo `loi/bien_doi.rs` (+1 dòng `pub mod`). Sửa `loi/{xuat, xu_ly, lo}.rs`, `chung/pdf/cat.rs` (thêm `ghep_trang_cat`, không đổi `ghep_trang`).

## Các bước

0. Dùng mốc `kiem_thu_tai::xoa_ghim` chụp trên `$S/kho/pdf_10k` ở `main` trước phase 01 (phase 10 mô tả), giữ ngoài repo.
1. `bien_doi.rs` + test. 2. `VungChay`, vỏ. 3. Vòng trang: bỏ / `/Rotate` / chép / vẽ. 4. `xu_ly.rs` lọc. 5. `lo.rs`.

## Kiểm thử

- `bien_doi`: `xoay_90` ×4 = gốc; +2° làm đường ngang dốc đúng 2° (± 0,1°), góc ảnh = `nen`; `mau_nen_vien` bỏ viền đen 3 %; `khung_sau_xoay` khứ hồi; `kho_ra` 90° đổi chiều.
- `xuat` (PDF `chung::thu_nghiem::tao_pdf`): chỉ xoay trang 2 → `/Rotate 90`, `hash_anh_trang` (`chung/pdf/cat.rs:96`) = nguồn, `dpi = 0`; trang bỏ → `so_trang_ra = n−1`, thứ tự còn lại đúng; nghiêng 1,5° + khung → khổ đúng (± 0,5 pt), Nền trắng không viền tối; không thao tác → byte = trước; vùng xoá vẫn đúng toạ độ gốc khi trang xoay 90°; trang nguồn có sẵn `/Rotate 90`.
- Thao tác chung: Mọi trang xoay 90° + 1 file có Trang chọn 180° ở trang 2 → trang 2 file đó 180°, mọi trang khác của mọi file 90°.
- Chỉ cắt: trang ra có `CropBox` / `MediaBox` mới, `hash_anh_trang` = nguồn, `dpi = 0`, chữ vector vẫn trích được; cắt + xoay 90° trên trang nguồn `/Rotate 0/90/180/270` → `bounds()` MuPDF khớp khung mong đợi ± 0,5 pt.
- `lo.rs` (mở rộng `:126`): thêm thao tác → `DaXoa { dung_cau_hinh: false }`, bỏ → `true`.
- Tải: `DEMA4_TAI=$S/kho/pdf_10k DEMA4_TAI_RA=<ra> cargo test --release kiem_thu_tai::xoa_ghim -- --ignored --test-threads 1` → TSV trùng mốc bước 0, `trang/s` lệch ≤ 5 %.

## Rủi ro

| Rủi ro | K × A | Giảm thiểu |
|---|---|---|
| Bộ nhớ: A4 600 dpi ~100 MB / ảnh × bộ đệm nghiêng × Lô 10 | TB × Cao | Nhận `Anh` theo giá trị, nhả ngay; đo RSS ở kiểm thử tải |
| Nội suy làm ảnh đen trắng thành xám (Nén đen trắng không còn nhận) | Cao × Thấp | Chấp nhận, ghi hướng dẫn |
| Dấu chiều nghiêng lệch với hiển thị | TB × TB | Quy ước 1 chỗ; phase 07 dùng cùng hằng / test |
| Khổ đổi → Đếm A4 kết quả khác | Cao × Thấp | Đúng ý; ghi ở hộp kết quả |
| CropBox sai khi trang nguồn có `/Rotate` / MediaBox lệch gốc | TB × Cao | Đổi toạ độ 1 hàm; test 4 góc `/Rotate` và MediaBox không bắt đầu ở 0 |
| Cắt bằng CropBox: phần ngoài vẫn nằm trong file (ẩn) | Chắc × Thấp | Đúng ý (giữ vector); ghi hướng dẫn |

Rollback: revert; vỏ `xoa_ghim_pdf` giữ đường cũ.

## Câu hỏi mở

- Không còn (user chốt: trang chỉ cắt dùng CropBox / MediaBox).
