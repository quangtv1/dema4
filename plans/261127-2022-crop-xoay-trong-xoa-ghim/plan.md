---
title: "Xóa ghim theo prototype chốt: Crop, xoay / nghiêng, Trang chọn, Scan hướng + Nghi trắng / Nghi xoay"
description: "Chuyển màn Xóa ghim (dema4_rs, egui 0.37) sang thiết kế prototype đã chốt (5fecdc4) và thêm Crop, xoay 90°, chỉnh nghiêng, chọn trang tuỳ ý, Scan hướng, bộ lọc Nghi, hộp Thực hiện — dùng lại phần Tách"
status: pending
priority: P2
effort: 106h
branch: main
tags: [xoa-ghim, crop, xoay, nghieng, scan-huong, egui, kho, tai-su-dung-tach]
created: 2026-11-27
---

# Xóa ghim theo prototype chốt

**Chuẩn UX**: `plans/261126-0727-prototype-man-xoa-ghim/prototype-xoa-ghim.html` (commit 5fecdc4) — bảng phím `helpHtml()` (~dòng 1489), thanh công cụ `toolsHtml()`, Scan hướng / Nghi (~dòng 507–700), hộp Thực hiện `hoiChayHtml()` (~1301). Một vài dòng help còn sót ý cũ (⊕ trên trang, thanh xoay nổi khi rê chuột) — **bỏ theo quyết định mới**, không làm.
Brainstorm cũ (`plans/reports/brainstorm-261127-1556-…`) chỉ còn giá trị ở phần rủi ro.

## Luồng dữ liệu

```
Scan hướng (bấm)  ─► mỗi trang file đã tick: kho Tách PHAN_TICH (id nội dung) có sẵn? dùng : vẽ 150 dpi → chỉ số mực + huong_trang
                     → đệm kho Xóa ghim (id nội dung, không ghi ngược kho Tách) → danh sách Nghi trắng (gồm cả trang dưới ngưỡng trắng) / Nghi xoay
Duyệt Nghi (lưới / phóng to) ─► nhãn trang (Trắng / Nội dung) + xoay đã xác nhận → kho Xóa ghim theo file
Sửa trên Gốc ─► vùng xoá / bảo vệ (toạ độ trang gốc), vùng cắt (mép, khung giữ), thao tác xoay 90° / nghiêng — cùng 1 mô hình phạm vi:
                Mọi / Lẻ / Chẵn = chung (mọi file tick) · Trang chọn = riêng file, mỗi trang 1 mục (ApTrang::MotTrang)
                ưu tiên Trang chọn > Lẻ / Chẵn > Mọi trang (xoay / nghiêng chung là phần MỞ RỘNG so với prototype, prototype chỉ có riêng file)
Thực hiện ─► mỗi trang: bỏ trang người duyệt gán Trắng │ chỉ xoay 90° → chép + /Rotate │ chỉ cắt (± xoay 90°) → chép + CropBox / MediaBox │ còn lại: vẽ → xoá ghim → 90° → nghiêng (tâm, 100 %)
             → cắt → tô phần hở (màu nền viền / trắng) → ảnh trang mới → nhật ký (ma_cau_hinh gồm mọi thao tác)
```

## Phase

Loại: **[Mới]** = chức năng / logic mới, nhiều rủi ro · **[Chuyển]** = chuyển giao diện theo prototype · **[Rút]** = tách phần dùng chung khỏi Tách, không đổi hành vi.

| # | Phase | Loại | Công | Phụ thuộc | Đợt |
|---|---|---|---|---|---|
| 01 | [Rút lõi phân tích trang xuống `chung`](phase-01-rut-loi-phan-tich-xuong-chung.md) | Rút | 4h | — | 1 |
| 02 | [Rút thành phần giao diện Tách xuống `giao_dien`](phase-02-rut-thanh-phan-giao-dien-tach.md) | Rút | 10h | 01 | 1b |
| 03 | [Mô hình + kho Xóa ghim (PHIEN_BAN 3, chuyển vùng riêng cũ)](phase-03-mo-hinh-va-kho.md) | Mới | 10h | — | 1 |
| 04 | [Xử lý lõi: xoay / nghiêng / cắt / bỏ trang, /Rotate + CropBox nhanh](phase-04-xu-ly-loi-xuat.md) | Mới | 10h | 03 | 2 |
| 05 | [Scan hướng + đo nghiêng + đệm theo id nội dung](phase-05-scan-huong-va-nghieng.md) | Mới | 10h | 01, 03 | 2 |
| 06 | [Thanh công cụ 1 hàng, trạng thái màn, chọn trang, Cấu hình](phase-06-thanh-cong-cu-va-trang-thai.md) | Chuyển + Mới (Trang chọn, xoay chung) | 15h | 02, 03 | 2 |
| 07 | [Khung Gốc / Đích: biến đổi, Crop, thanh đáy](phase-07-khung-goc-dich-va-crop.md) | Chuyển + Mới (biến đổi, khung giữ) | 17h | 04, 05, 06 | 3 |
| 08 | [Bộ lọc Nghi trắng / Nghi xoay, thanh hỏi, phóng to](phase-08-loc-nghi-va-phong-to.md) | Mới (dùng lại Tách) | 14h | 02, 05, 06 | 3 |
| 09 | [Hộp Thực hiện, chặn khi còn Nghi, kết quả, Danh sách](phase-09-hop-thuc-hien-va-ket-qua.md) | Chuyển + Mới | 8h | 04, 05, 06 | 3 |
| 10 | [Test giao diện, ảnh chụp, kiểm thử tải](phase-10-kiem-thu-tong-va-tai.md) | Kiểm thử | 6h | 07, 08, 09 | 4 |
| 11 | [Tài liệu](phase-11-tai-lieu.md) | Tài liệu | 2h | 10 | 4 |

```
đợt 1:  01 ─► 02            03
đợt 2:        04 (03)   05 (01,03)   06 (02,03)
đợt 3:        07 (04,05,06)   08 (02,05,06)   09 (04,05,06)
đợt 4:        10 ─► 11
```

## Sở hữu file (phase cùng đợt không chung file)

| Phase | File (đường dẫn dưới `dema4_rs/src/`) |
|---|---|
| 01 | `chung/{huong_trang.rs, chi_so_trang.rs}` (chuyển), `chung.rs`, `chung/pdf/cache_trang.rs`, `chung/kho.rs` (chỉ `use`), `chuc_nang/tach_van_ban/loi.rs`, `tach_van_ban/loi/{doc_ma, phan_tich, hang_doi, phien, thong_ke_nguong}.rs`, `tach_van_ban/gui.rs` + `gui/{nut_tach.rs, bang_trang/tests.rs}` (chỉ dòng `use`) |
| 02 | `giao_dien/{bo_chon, anh_nho, thanh_hoi, tab_loc, hop_phong_to}.rs` (mới), `giao_dien.rs`, `tach_van_ban/gui.rs`, `tach_van_ban/gui/{chon, anh_nho, thanh_cong_cu, phong_to, luoi, tab_van_ban, xu_ly_viec}.rs` |
| 03 | `xoa_ghim/loi/{vung, kho, thao_tac(mới)}.rs`, `xoa_ghim/loi.rs`, `xoa_ghim/loi/xu_ly.rs` (chỉ struct `TuyChon`), `app/phien_lam_viec/{xoa_ghim.rs, tests.rs}`; thêm nhánh `match` (chỉ để biên dịch) ở `xoa_ghim/gui.rs`, `gui/{sua_vung, hop, ve_vung}.rs` |
| 04 | `xoa_ghim/loi/{bien_doi(mới), xuat, xu_ly, lo}.rs`, `chung/pdf/cat.rs` (thêm biến thể chép trang có đặt CropBox / MediaBox) |
| 05 | `xoa_ghim/loi/{quet(mới), nghieng(mới), kho_quet(mới)}.rs` |
| 06 | `xoa_ghim/gui.rs`, `xoa_ghim/gui/{thanh_tren, thanh_mini, bieu_tuong, widget, sua_vung, chon_trang(mới), the_cau_hinh, hop}.rs`, `chung/cau_hinh.rs` (chỉ `CauHinhXoaGhim`) |
| 07 | `xoa_ghim/gui/{khung_trang, ve_vung, xem_truoc, bien_hinh(mới)}.rs` |
| 08 | `xoa_ghim/gui/{loc_nghi(mới), phong_to(mới)}.rs` |
| 09 | `xoa_ghim/gui/{chay, hop_thuc_hien(mới), danh_sach}.rs`; nối thêm `xoa_ghim/loi/{lo, xuat}.rs` (04 đã xong) |
| 10 | `xoa_ghim/gui/tests.rs`, `app/tests/chup.rs`, `kiem_thu_tai.rs` |
| 11 | `docs/system-architecture.md`, `docs/huong-dan/tao-huong-dan.js` |

Ngoại lệ có chủ đích: mỗi phase 04/05 thêm đúng 1 dòng `pub mod` trong `xoa_ghim/loi.rs`; 07/08/09 thêm dòng `mod` trong `xoa_ghim/gui.rs` (06 đã xong). Lời gọi chéo 07 → 08 (lưới Nghi thay Gốc | Đích) theo chữ ký ghi trong phase 08.

## Quy tắc chung

- **Không** đưa mã plan / số phase / mã audit vào code, chú thích, tên test, tên migration, commit. Chú thích nói bất biến / hành vi.
- Không commit trong plan này; khi user yêu cầu: conventional commit tiếng Việt, không nhắc AI.
- Phụ thuộc 1 chiều `app → chuc_nang → giao_dien → chung`; Xóa ghim **không** `use` Tách — phần dùng chung rút xuống trước (01, 02).
- Không mock / dữ liệu giả để qua test; PDF thử từ `chung::thu_nghiem`.
- Giai đoạn chỉnh giao diện lặp nhanh: build + chạy app; test / ảnh chụp dồn về phase 10 (theo thói quen dự án).

## Tương thích ngược / chuyển dữ liệu

- `VUNG_THU_MUC` / `VUNG_FILE` / `NHAT_KY` / `GHI_THU_MUC` không có dữ liệu mới → **giữ nguyên byte** (bản cũ đọc được). Dữ liệu mới ở loại bản ghi mới, phiên bản 3 (`PHIEN_BAN` = 3, đọc 1…3).
- `ma_cau_hinh` không đổi khi không có thao tác mới → kết quả cũ vẫn "đúng cấu hình".
- Vùng **riêng file** cũ (Mọi / Lẻ / Chẵn của 1 file): lõi vẫn chạy đúng như cũ; màn chuyển sang "Trang chọn" (mỗi trang 1 vùng) khi mở file đó và cập nhật mã nhật ký tương đương (chi tiết phase 03).
- Tách: 01/02 chỉ chuyển chỗ + tổng quát hoá, không đổi định dạng cache / kho Tách, kiểm thử tải Tách so khớp.

## Rollback

- 01, 02: revert từng commit (chỉ đổi chỗ); kiểm thử tải Tách là chốt chặn.
- 03–05: thêm mã + loại bản ghi mới; revert không hỏng dữ liệu cũ (bản cũ bỏ qua loại lạ, `Kho::nen` giữ nguyên — `chung/kho.rs:11-12`).
- 06–09: phát hành **cùng 1 bản** (06 gỡ khối thuộc tính / Đầu vào / File đích trước khi 07, 09 thay thế). Làm trên nhánh `feat/xoa-ghim-crop-xoay`, gộp khi 10 qua.

## Tiêu chí hoàn thành (đo được)

1. `cargo test --release` qua; `cargo clippy --release` không cảnh báo.
2. Kho: dữ liệu bản 1/2 đọc được; bản ghi không dữ liệu mới **đúng byte** bản cũ; `ma_cau_hinh` không thao tác = mã bản cũ.
3. `kiem_thu_tai::xoa_ghim` và `kiem_thu_tai::tach` trên kho 10 000 file (`$S/kho/pdf_10k`): mốc chụp trước thay đổi, sau thay đổi TSV **trùng byte** (đầu ra trùng byte); `trang/s` lệch ≤ 5 %.
3b. Thư mục cũ: mở lại không thêm dải cắt (mặc định mép cắt 0 %), kết quả cũ vẫn "đã xoá".
4. Trang chỉ xoay 90°: `/Rotate` mới, băm ảnh nhúng = nguồn. Trang chỉ cắt: `CropBox` / `MediaBox` mới, băm ảnh nhúng = nguồn. Trang gán Trắng không có trong file ra.
4b. Xoay / nghiêng chung (Mọi / Lẻ / Chẵn) áp đúng mọi file đã tick; Trang chọn của 1 file thắng chung.
5. Scan hướng lần 2 cùng thư mục: 0 lần chạy mô hình, 0 lần vẽ trang. Lần đầu: thời gian ≤ Phân tích của Tách trên cùng các file (đo trên kho 10k).
6. Còn trang Nghi trong file đã tick → không chạy được, hiện "Chưa thực hiện được".
7. Ảnh chụp `chup_xoa_ghim_*` ở 1920 / 1700 / 1500 / 1300 px khớp bố cục prototype (so mắt, đặt cạnh ảnh prototype).

## Quyết định đã chốt (user, 27/11/2026)

1. Mép cắt mặc định 0 %; 3 % chỉ là cỡ khi người dùng bật 1 mép trong Crop. Không đổi kết quả thư mục cũ.
2. Trang dưới ngưỡng trắng vào Nghi trắng để duyệt (không tự bỏ).
3. PHIEN_BAN 3 chỉ cho loại bản ghi mới; bản ghi cũ vẫn ghi bản 2.
4. Xoay 90° / nghiêng có cả mức chung (Mọi / Lẻ / Chẵn, mọi file tick) như vùng — mở rộng so với prototype.
5. Scan hướng không ghi ngược kho Tách; ngưỡng trắng / nghi dùng chung Cấu hình Tách.
6. Phím: R xoay 90° (Shift+R 180°) theo phạm vi / lựa chọn hiện tại, cả ngoài bộ lọc Nghi; `[ ]` nghiêng; Alt+← / Alt+→ file trước / sau.
7. "Nhớ lựa chọn này" chỉ chọn sẵn lần sau; hộp Thực hiện luôn hiện.
8. Trang chỉ cắt (không xoá, không nghiêng): đặt CropBox / MediaBox, không vẽ lại.
9. Scan hướng lần đầu không chậm hơn Phân tích của Tách trên cùng file.
10. Kiểm thử tải trên kho 10 000 file `$S/kho/pdf_10k` (không phải 100k).

## Câu hỏi mở

Không còn câu hỏi chặn. Chi tiết nhỏ ghi ở từng phase nếu có.
