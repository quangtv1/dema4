---
title: "Xóa ghim: lưới trang + nhãn B/C + Scan hướng phân tích lại như Tách"
description: "Chép lưới trang / nhãn / duyệt của Tách sang Xóa ghim (chỉ B, C, xoay), bộ lọc Tất cả · Trắng · Nghi trắng · Nghi xoay, B/C mọi nơi, Scan hướng chạy lại từ đầu, hết nháy"
status: pending
priority: P2
effort: 46h
branch: feat/xoa-ghim-crop-xoay
tags: [xoa-ghim, luoi-trang, nhan, scan-huong, egui, tdd]
created: 2026-11-28
---

# Xóa ghim: lưới trang + nhãn B/C + Scan hướng như Tách

Nguồn quyết định: `plans/reports/brainstorm-261128-2148-xoa-ghim-luoi-trang-nhu-tach-report.md` (cách B = chép, không dùng chung).
Viết tắt: `XG` = `dema4_rs/src/chuc_nang/xoa_ghim`, `TA` = `dema4_rs/src/chuc_nang/tach_van_ban`, `GD` = `dema4_rs/src/giao_dien`.

## Quy tắc cho người làm
- TDD: mỗi phase viết test ở mục *Tests First* trước, chạy thấy đỏ (hoặc xanh nếu là test khoá hành vi), rồi mới sửa code.
- **Không** ghi mã kế hoạch / số phase / nhãn review vào code, comment, tên test, commit. Tên test mô tả hành vi.
- Không sửa file nào dưới `TA/` và `GD/` (chỉ đọc để chép). Chép = copy code vào file mới trong `XG/`, đổi kiểu sang dữ liệu Xóa ghim.
- Giữ giao diện prototype của nhánh: `XG/gui/thiet_ke.rs`, `icon_svg.rs`, `hop.rs`, `phong.rs`, màu / hằng của `loc_nghi.rs` hiện tại.
- Commit conventional, tiếng Việt, không nhắc AI.

## Luồng dữ liệu (sau khi xong)
```
Mở thư mục / đổi tick / Scan xong / đổi ngưỡng / ghi đè
  └► luồng nền lo::doc_nghi_chi_tiet (QUET + DUYET_FILE mọi file có id) ─► BangNhanXg (bộ nhớ, nguồn đúng duy nhất)
Phím B / C / R / Enter ở Tất cả (trang chọn file đang xem) hoặc lưới (Trắng / Nghi trắng / Nghi xoay) / hộp phóng to
  └► BangNhanXg::sua (bước hoàn tác theo nhóm) ─► ghi đồng bộ DUYET_FILE + thao tác xoay riêng (VUNG_FILE / BoVung)
      ─► cập nhật tinh_trang[vao].trang_trang ngay (huy hiệu B, mã cấu hình) — KHÔNG đọc lại nền sau mỗi quyết định
Scan hướng (bấm) ─► đang chạy: dừng │ đã quét + có sửa tay: hỏi ─► (đồng ý) xoá DUYET_FILE file tick
  └► PhienQuet: ghi QUET trống cho mọi trang trước, chạy mô hình MỌI trang (không đọc PHAN_TICH Tách), ghi QUET mỗi ~1 s
Thực hiện ─► trang B (DUYET_FILE) bị bỏ (xuat.rs, không đổi); còn Nghi ở file đã Scan → hộp "Chưa thực hiện được"
```

## Phases

| # | Phase | Công | Phụ thuộc | File sở hữu chính |
|---|---|---|---|---|
| 01 | [Khoá hành vi + tái hiện nháy](phase-01-khoa-hanh-vi-va-tai-hien-nhay.md) | 3h | — | `XG/gui/tests.rs` (mod mới `khoa_luoi`) |
| 02 | [Mô hình nhãn BangNhanXg (chép BangTrang)](phase-02-mo-hinh-nhan-bang-nhan-xg.md) | 6h | — | `XG/loi/bang_nhan.rs` (mới), `XG/loi.rs` |
| 03 | [Nối mô hình vào màn + B/C ở Tất cả](phase-03-noi-mo-hinh-va-phim-b-c-o-tat-ca.md) | 6h | 01, 02 | `XG/gui/loc_trang.rs` (mới), `XG/gui.rs`, `XG/gui/loc_nghi.rs`, `XG/gui/khung_trang.rs`, `XG/gui/hop_thuc_hien.rs` |
| 04 | [Lưới trang chép từ Tách (hết nháy)](phase-04-luoi-trang-chep-tu-tach.md) | 10h | 03 | `XG/gui/luoi_trang.rs` (mới), `XG/gui/viec_luoi.rs` (mới), `XG/gui/loc_nghi.rs` |
| 05 | [Bộ lọc Trắng, tab lọc, phóng to, hoàn tác](phase-05-bo-loc-trang-phong-to-hoan-tac.md) | 6h | 04 | `XG/gui/loc_trang.rs`, `XG/gui/phong_to.rs`, `XG/gui/viec_luoi.rs` |
| 06 | [Scan hướng phân tích lại từ đầu + hỏi + dừng](phase-06-scan-huong-phan-tich-lai.md) | 7h | 03 (lõi `quet.rs`: không) | `XG/loi/quet.rs`, `XG/loi/lo.rs`, `XG/gui/scan_huong.rs` (mới), `thanh_tren.rs`, `thanh_mini.rs`, `src/kiem_thu_tai.rs` |
| 07 | [Dọn loc_nghi.rs, chỉnh giao diện theo prototype, chụp](phase-07-don-dep-giao-dien-prototype-chup.md) | 5h | 04, 05, 06 | xoá `XG/gui/loc_nghi.rs`; `src/app/tests/chup.rs` |
| 08 | [Kiểm thử tổng + Tách 10k trùng byte + tải](phase-08-kiem-thu-tong-va-tach-10k.md) | 3h | 07 | (không sửa code) |

Tổng ≈ **46h** (+ ~10–15 phút máy cho 10k).

## Phụ thuộc / song song
```
01 ─┐
02 ─┼─► 03 ─► 04 ─► 05 ─┐
06a (lõi quet.rs, lo.rs, kiem_thu_tai.rs) ──────────┼─► 06b (GUI scan_huong.rs, cần 03) ─► 07 ─► 08
```
- Song song an toàn: **01 ∥ 02 ∥ 06a** (không chung file). 06b sau 03 (đọc mô hình để biết "có sửa tay").
- 04 và 05 tuần tự (chung `viec_luoi.rs`). 07 phải đợi mọi phase GUI.

## Tiêu chí xong (đo được)
1. Bấm Scan hướng 2 lần liên tiếp (không sửa tay) → lượt 2 `TienDo.da_quet == tong_trang`, `dung_lai == 0`; `kho Tách dung_luong()` không đổi.
2. Có nhãn tay + bấm Scan → hộp "Scan hướng lại từ đầu?"; Huỷ giữ nguyên DUYET_FILE; đồng ý → DUYET_FILE file tick rỗng, chạy lại.
3. Đang quét bấm Scan hướng → dừng < 1 s, `GiaiDoan::DaDung`, QUET không lẫn kết quả cũ.
4. Chưa Scan: B ở Gốc|Đích (trang đang xem / trang chọn ở cột thu nhỏ) ghi `NhanDuyet::Trang`, huy hiệu B hiện ngay, mục Trắng (n) bật; Thực hiện bỏ trang đó.
5. Lưới Trắng / Nghi trắng / Nghi xoay: B / C / R / Shift+R / Enter / Space / Ctrl+Z / Ctrl+Shift+Z như Tách (trừ I / S / Del / tab Văn bản).
6. Hết nháy: ở `pixels_per_point = 2`, ≥ 30 ô lưới, sau khi ảnh về, 20 khung hình rảnh không gửi yêu cầu ảnh nào và `Harness::try_run()` dừng được; sau 1 quyết định cũng vậy.
7. `cargo test` (debug) xanh, `cargo clippy` không cảnh báo mới; `tach.tsv` và `xoa_ghim.tsv` 10k trùng byte với `$S/tai/moc_10k/`.

## Câu hỏi mở (cần người dùng chốt — xem cuối mỗi phase liên quan)
1. Nháy: nguyên nhân gần như chắc là `loc_nghi.rs:1381` cho lưới dùng bậc ảnh lớn (LRU 24 ảnh) — sửa 1 dòng. Giữ quyết định "gộp vào lần làm lại" (sửa ở 04) hay vá sớm ở 01?
2. Scan hướng mọi lần đều chạy lại mọi trang, **kể cả lần đầu** (bỏ dùng lại kết quả Phân tích của Tách) — đồng ý?
3. Đồng ý "làm lại" bỏ nhãn B/C + xác nhận xoay; **giữ** thao tác xoay riêng từng trang (là hình học, có Ctrl+Z) — hay bỏ luôn?
4. B/C ở Tất cả áp cho trang chọn của **file đang xem** (không theo phạm vi Mọi / Lẻ / Chẵn trên mọi file tick) — đồng ý?
