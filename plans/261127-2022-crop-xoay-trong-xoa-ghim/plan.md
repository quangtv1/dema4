---
title: "Xóa ghim theo prototype chốt: Crop, xoay / nghiêng, Trang chọn, Scan hướng + Nghi trắng / Nghi xoay"
description: "Chuyển màn Xóa ghim (dema4_rs, egui 0.37) sang thiết kế prototype đã chốt (5fecdc4), thêm Crop, xoay 90°, nghiêng, chọn trang tuỳ ý, Scan hướng trên động cơ phân tích của Tách, bộ lọc Nghi, hộp Thực hiện — 2 bản phát hành"
status: pending
priority: P2
effort: 141h
branch: main
tags: [xoa-ghim, crop, xoay, nghieng, scan-huong, egui, kho, tai-su-dung-tach]
created: 2026-11-27
---

# Xóa ghim theo prototype chốt

**Chuẩn UX**: `plans/261126-0727-prototype-man-xoa-ghim/prototype-xoa-ghim.html` (commit 5fecdc4). Các dòng trợ giúp prototype trái quyết định (⊕ trên trang, thanh xoay khi rê chuột, "Crop mặc định cắt 4 dải 3 %", "trang dưới ngưỡng tự gán Trắng… bỏ khi xuất") **không làm**, sửa lời ở phase 06 / 08.
**Đánh giá độc lập** đã áp dụng: `plans/reports/danh-gia-261127-2330-kha-thi-va-dung-lai-tach-report.md`.

## Luồng dữ liệu

```
Sửa trên Gốc ─► vùng xoá / bảo vệ, vùng cắt (mép, khung giữ), xoay 90° / nghiêng — 1 mô hình phạm vi:
                Mọi / Lẻ / Chẵn = chung (mọi file tick) · Trang chọn = riêng file, mỗi trang 1 mục ApTrang::MotTrang
                ưu tiên Trang chọn > Lẻ / Chẵn > Mọi trang (xoay / nghiêng chung = mở rộng so với prototype)
Scan hướng (R2) ─► PHAN_TICH kho Tách (chỉ đọc) + QUET kho Xóa ghim → viec_con_thieu → hang_doi::chay (động cơ Tách,
                   cfg.cau_hinh_phan_tich() bỏ quét mã, N−1 luồng) → ghi QUET (định dạng cache_trang) — không ghi kho Tách
                   → Nghi trắng (gồm trang dưới ngưỡng trắng) / Nghi xoay → duyệt → nhãn + xoay xác nhận (DUYET_FILE)
Thực hiện ─► mỗi trang: bỏ trang gán Trắng │ chỉ xoay → chép + /Rotate │ chỉ cắt (± xoay) → chép + CropBox / MediaBox
             │ còn lại: vẽ → xoá ghim (toạ độ gốc) → 90° → nghiêng (tâm, 100 %) → cắt → tô phần hở → ảnh trang
             → nhật ký (ma_cau_hinh gồm mọi thao tác)
```

## Phase và bản phát hành

Loại: **[Mới]** logic mới · **[Chuyển]** chuyển giao diện theo prototype · **[Rút]** tách phần dùng chung khỏi Tách, không đổi hành vi.

| # | Phase | Bản | Loại | Công | Phụ thuộc |
|---|---|---|---|---|---|
| 02 | [Rút thành phần giao diện Tách (không vỏ phóng to)](phase-02-rut-thanh-phan-giao-dien-tach.md) | R1 | Rút | 5h | — |
| 03 | [Mô hình + kho (PHIEN_BAN 3, bỏ giới hạn 500 vùng, chuyển vùng riêng cũ)](phase-03-mo-hinh-va-kho.md) | R1 | Mới | 13h | — |
| 04 | [Lõi xuất: xoay / nghiêng / cắt, /Rotate + CropBox, hạ lô khi nghiêng](phase-04-xu-ly-loi-xuat.md) | R1 | Mới | 18h | 03 |
| 06 | [Thanh công cụ, Trang chọn, phím, Cấu hình, sửa test gãy](phase-06-thanh-cong-cu-va-trang-thai.md) | R1 | Chuyển + Mới | 24h | 02, 03 |
| 07 | [Gốc / Đích biến hình, Crop, khung giữ, xem trước, thanh đáy](phase-07-khung-goc-dich-va-crop.md) | R1 | Mới + Chuyển | 30h | 04, 06 |
| 10a | [Kiểm thử R1](phase-10-kiem-thu-tong-va-tai.md) | R1 | Kiểm thử | 6h | 07 |
| 11a | [Tài liệu R1](phase-11-tai-lieu.md) | R1 | Tài liệu | 1h | 10a |
| 01 | [Rút động cơ phân tích Tách xuống `chung`](phase-01-rut-loi-phan-tich-xuong-chung.md) | R2 | Rút | 7h | R1 xong (cùng sửa `tach_van_ban/gui.rs` với 02) |
| 05 | [Scan hướng trên `hang_doi::chay`, đo nghiêng, duyệt](phase-05-scan-huong-va-nghieng.md) | R2 | Mới (dùng lại) | 7h | 01, 03 |
| 08 | [Lọc Nghi, lưới, thanh hỏi, phóng to mỏng, hộp Scan](phase-08-loc-nghi-va-phong-to.md) | R2 | Mới | 15h | 02, 05 |
| 09 | [Hộp Thực hiện, chặn khi còn Nghi, kết quả](phase-09-hop-thuc-hien-va-ket-qua.md) | R2 | Chuyển + Mới | 10h | 05 |
| 10b | [Kiểm thử R2](phase-10-kiem-thu-tong-va-tai.md) | R2 | Kiểm thử | 4h | 08, 09 |
| 11b | [Tài liệu R2](phase-11-tai-lieu.md) | R2 | Tài liệu | 1h | 10b |

**R1 = 97h** (lõi + hiển thị: xoá ghim, Crop, xoay / nghiêng tay, Trang chọn, Gốc / Đích; chạy bằng hộp hỏi cũ, nhãn "Thực hiện (N)").
**R2 = 44h** (Scan hướng, Nghi trắng / Nghi xoay, phóng to, Tự chỉnh nghiêng, hộp Thực hiện mới, bỏ trang Trắng).
**Tổng 141h** (đánh giá đề xuất ~142h; −1h vì bỏ mã hoá dải trang).

```
R1  đợt 1:  02 ∥ 03      đợt 2:  04 ∥ 06      đợt 3:  07      đợt 4:  10a → 11a
R2  đợt 1:  01           đợt 2:  05           đợt 3:  08 ∥ 09  đợt 4:  10b → 11b
```

## Sở hữu file (phase cùng đợt không chung file; khác đợt thì tuần tự)

| Phase | File (dưới `dema4_rs/src/`) |
|---|---|
| 02 | `giao_dien/{bo_chon, anh_nho, luoi_chon, tab_loc, thanh_hoi}.rs` (mới), `giao_dien.rs`, `tach_van_ban/gui.rs`, `tach_van_ban/gui/{chon, anh_nho, luoi, thanh_cong_cu, phong_to, tab_van_ban, xu_ly_viec}.rs` |
| 03 | `xoa_ghim/loi/{vung, kho, thao_tac(mới)}.rs`, `xoa_ghim/loi.rs`, `xoa_ghim/loi/xu_ly.rs` (struct `TuyChon`), `app/phien_lam_viec/{xoa_ghim.rs, tests.rs}`; nhánh `match` + bỏ kiểm `TOI_DA_VUNG` ở `xoa_ghim/gui.rs`, `gui/{sua_vung, hop, ve_vung}.rs`; sửa test gãy liên quan trong `xoa_ghim/gui/tests.rs` |
| 04 | `xoa_ghim/loi/{bien_doi(mới), xuat, xu_ly, lo}.rs`, `chung/pdf/cat.rs` |
| 06 | `xoa_ghim/gui.rs`, `xoa_ghim/gui/{thanh_tren, thanh_mini, bieu_tuong, widget, sua_vung, chon_trang(mới), the_cau_hinh, hop, chay, tests}.rs`, `chung/cau_hinh.rs` (`CauHinhXoaGhim`) |
| 07 | `xoa_ghim/gui/{khung_trang, ve_vung, xem_truoc, bien_hinh(mới)}.rs`; điểm gọi trong `xoa_ghim/gui.rs` (sau 06, một mình trong đợt) |
| 10a / 10b | `xoa_ghim/gui/tests.rs`, `app/tests/chup.rs`, `kiem_thu_tai.rs` |
| 01 | `chung/phan_tich/{mod, huong_trang, chi_so_trang, doc_ma, phan_tich_trang, hang_doi, dung_luong}.rs` (chuyển), `chung.rs`, `chung/{kho, cau_hinh}.rs` + `chung/pdf/cache_trang.rs` (chỉ `use`), `tach_van_ban/loi.rs` + `loi/{phan_tich, phien, thong_ke_nguong, nhan}.rs`, `tach_van_ban/gui.rs` + `gui/{du_lieu, nut_tach, bang_trang/tests}.rs` (chỉ `use`) |
| 05 | `xoa_ghim/loi/{quet(mới), nghieng(mới)}.rs`, `xoa_ghim/loi/{kho, lo, xuat}.rs` (bản ghi QUET / NGHIENG / DUYET_FILE, nối Tự chỉnh nghiêng, bỏ trang), `xoa_ghim/gui/{xem_truoc, the_cau_hinh}.rs`, `app/phien_lam_viec/xoa_ghim.rs` (gói DUYET_FILE) |
| 08 | `xoa_ghim/gui/{loc_nghi(mới), phong_to(mới)}.rs`, `xoa_ghim/gui.rs` (điểm gọi R2), `gui/{thanh_tren, khung_trang, sua_vung, hop}.rs` (nút Scan hướng, tab lọc, lưới thay Gốc / Đích, duyệt trong `BoVung`, trợ giúp) |
| 09 | `xoa_ghim/gui/{chay, hop_thuc_hien(mới), danh_sach}.rs` (gọi hộp từ `chay.rs:263 cac_hop`, không cần `gui.rs`), `chung/cau_hinh.rs` (`nho_thuc_hien`) |
| 11a / 11b | `docs/system-architecture.md`, `docs/huong-dan/tao-huong-dan.js` |

R1 đợt 2: 04 chỉ `loi/` + `chung/pdf/cat.rs`, 06 chỉ `gui/` + `chung/cau_hinh.rs` → không giao. R2 đợt 3: 08 giữ `gui.rs`, 09 chỉ `chay.rs` / `danh_sach.rs` / file mới → không giao.

## Quyết định đã chốt (user)

1. Mép cắt mặc định 0 %; 3 % chỉ khi người dùng bật 1 mép trong Crop. Không đổi kết quả thư mục cũ.
2. Trang dưới ngưỡng trắng vào Nghi trắng để duyệt (không tự bỏ).
3. PHIEN_BAN 3 chỉ cho loại bản ghi mới; bản ghi cũ vẫn ghi bản 2.
4. Xoay 90° / nghiêng có mức chung (Mọi / Lẻ / Chẵn, mọi file tick) như vùng — mở rộng so với prototype.
5. Kết quả Scan hướng lưu **riêng** trong kho Xóa ghim (phương án B); không ghi kho Tách; đọc kết quả Tách sẵn có (chỉ đọc). Ngưỡng trắng / nghi và `tin_cay_xoay` dùng chung Cấu hình Tách qua `cfg.cau_hinh_phan_tich()`; không có `nguong_huong` riêng.
6. Phím: R xoay 90° (Shift+R 180°) theo phạm vi / lựa chọn hiện tại, cả ngoài bộ lọc Nghi; `[ ]` nghiêng; Alt+← / Alt+→ file trước / sau.
7. "Nhớ lựa chọn này" chỉ chọn sẵn; hộp Thực hiện luôn hiện.
8. Trang chỉ cắt (không xoá, không nghiêng): CropBox / MediaBox, không vẽ lại.
9. Scan hướng lần đầu không chậm hơn Phân tích của Tách (dùng chung động cơ + số luồng nên đạt theo cấu trúc).
10. Kiểm thử tải trên kho 10 000 file `$S/kho/pdf_10k`.
11. **Bỏ giới hạn 500 vùng** (`TOI_DA_VUNG`): không còn giới hạn sản phẩm; khi giải mã chỉ kiểm số khai báo × cỡ tối thiểu ≤ số byte còn lại. Giữ mã hoá `ApTrang` / mỗi trang 1 vùng (không mã hoá dải — YAGNI).
12. Dùng lại **động cơ** phân tích Tách (rút `phan_tich_trang`, `hang_doi`, `doc_ma`, `ThongTinTrang`, `viec_con_thieu` xuống `chung`), không viết pipeline quét mới.
13. (Mặc định theo đánh giá) Không viết lại vỏ phóng to 660 dòng của Tách; Xóa ghim có hộp mỏng riêng; rút `chuot_luoi` + `BoCucLuoi`. Lô 10 tự hạ còn 4 trang khi có nghiêng. Chia 2 bản phát hành R1 / R2. Test gãy sửa ngay trong phase gây gãy; phase cùng đợt không chung file, điểm gọi R2 do 08 giữ `gui.rs`, 09 gọi từ `chay.rs`.

## Quy tắc chung

- **Không** đưa mã plan / số phase / mã audit vào code, chú thích, tên test, migration, commit.
- Không commit trong plan này; khi user yêu cầu: conventional commit tiếng Việt, không nhắc AI.
- Phụ thuộc 1 chiều `app → chuc_nang → giao_dien → chung`; Xóa ghim không `use` Tách.
- `cargo test --release` **xanh sau mỗi phase** (test bị gãy sửa trong phase gây gãy, không dồn về 10).
- Không mock / dữ liệu giả; PDF thử từ `chung::thu_nghiem`; hàm gọi chỉ thêm khi có thân thật.

## Tương thích ngược / chuyển dữ liệu

- `VUNG_*` / `NHAT_KY` / `GHI_THU_MUC` không dữ liệu mới → **đúng byte** bản cũ. Dữ liệu mới ở loại bản ghi mới (bản cũ bỏ qua, `Kho::nen` giữ — `chung/kho.rs:11-12`).
- `ma_cau_hinh` không thao tác mới = mã cũ.
- Vùng riêng file cũ: lõi chạy như cũ; màn chuyển sang Trang chọn khi mở file (biết số trang), cập nhật mã nhật ký tương đương.
- Bản cũ (≤ hiện tại) đọc bản ghi `VUNG_*` có **> 500 vùng** → bỏ cả bản ghi đó (thấy như không có vùng); chấp nhận, ghi hướng dẫn.
- Bản cũ mở thư mục đã có thao tác mới → thấy file "đổi cấu hình" (mã nhật ký gồm thao tác); chấp nhận.

## Rollback

- R1 và R2 phát hành tách: R2 hỏng không kéo R1. Mỗi bản làm trên nhánh riêng (`feat/xoa-ghim-crop-xoay`, `feat/xoa-ghim-scan-huong`), gộp khi 10a / 10b qua.
- 01 / 02 chỉ chuyển chỗ: revert từng commit; `kiem_thu_tai::tach` trùng byte là chốt chặn.
- 03–05: thêm loại bản ghi mới; revert không hỏng dữ liệu cũ.

## Rủi ro chính (chi tiết ở từng phase)

| Rủi ro | K × A | Giảm thiểu |
|---|---|---|
| 07 / 04 / 06 vượt giờ (~1,6–1,8× so bản trước) | TB × TB | Ước lượng đã nâng theo đánh giá; R1 tách R2 |
| Bộ nhớ khi nghiêng (A4 600 dpi ~100 MB / ảnh, Lô 10 ~2 GB) | TB × Cao | Lô tự hạ còn 4 khi file có trang nghiêng; đo RSS ở 10a |
| CropBox sai với `/Rotate`, MediaBox lệch gốc, Trim / Bleed / ArtBox, UserUnit | TB × Cao | 1 hàm đổi toạ độ + test 4 góc + hộp phụ (phase 04) |
| Hồi quy Tách khi rút | Thấp × Cao | Chỉ chuyển chỗ; không viết lại vỏ phóng to; TSV `tach` trùng byte |
| Trang chọn nhiều trang × nhiều vùng làm chậm vẽ / băm | TB × TB | Lọc vùng theo trang 1 lần mỗi khung hình; đo với file 200 trang × 4 mép (800 vùng) ở 10a |
| Bản cũ bỏ bản ghi > 500 vùng | TB × Thấp | Chấp nhận; ghi hướng dẫn |

## Tiêu chí hoàn thành (đo được)

1. Sau **mỗi** phase: `cargo test --release` xanh, `cargo clippy --release` không cảnh báo.
2. Kho: dữ liệu bản 1/2 đọc được; bản ghi không dữ liệu mới đúng byte bản cũ; `ma_cau_hinh` không thao tác = mã cũ; bản ghi khai số vùng vượt số byte → bị bỏ, không cấp bộ nhớ.
3. Kho 10k (`$S/kho/pdf_10k`): mốc `kiem_thu_tai::xoa_ghim` + `kiem_thu_tai::tach` chụp trên `main` trước R1; sau R1 và sau R2 TSV **trùng byte**; `trang/s` lệch ≤ 5 %.
4. Chỉ xoay 90° → `/Rotate` mới, băm ảnh nhúng = nguồn; chỉ cắt → CropBox / MediaBox mới (Trim / Bleed / Art kẹp trong), băm ảnh = nguồn; trang gán Trắng không có trong file ra.
5. Xoay / nghiêng chung áp mọi file đã tick; Trang chọn thắng chung.
6. Thư mục cũ mở lại: không thêm dải cắt, kết quả cũ vẫn "đã xoá".
7. File 200 trang, Ctrl+A + bật 4 mép cắt (800 vùng) → lưu / mở lại / chạy được, không giới hạn.
8. (R2) Scan hướng: trang có sẵn kết quả Tách → 0 lần vẽ, 0 lần chạy mô hình; lượt 2 → 0 / 0; lượt 1 (gốc dữ liệu trống) ≤ thời gian Phân tích Tách cùng file.
9. (R2) Còn trang Nghi trong file đã tick → "Chưa thực hiện được".
10. Ảnh chụp `chup_xoa_ghim_*` ở 1900 / 1700 / 1500 / 1300 px khớp bố cục prototype (so mắt).

## Câu hỏi mở

- Không còn câu hỏi chặn.
