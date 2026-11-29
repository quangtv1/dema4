---
title: "Xóa ghim: lưới trang + nhãn B/C + Scan hướng phân tích lại như Tách"
description: "Chép lưới trang / nhãn / duyệt của Tách sang Xóa ghim (chỉ B, C, xoay), bộ lọc Tất cả · Trắng · Nghi trắng · Nghi xoay, B/C mọi nơi, Scan hướng chạy lại từ đầu, hết nháy"
status: pending
priority: P2
effort: 54h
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
Mở thư mục / Scan (mỗi ~1 s khi đang quét + lúc xong) / đổi ngưỡng / ghi đè        (đổi tick: KHÔNG đọc đĩa, chỉ lọc lại)
  └► luồng nền lo::doc_nghi_chi_tiet (QUET + DUYET_FILE mọi file có id, gắn thế hệ ds) ─► BangNhanXg (bộ nhớ, nguồn đúng duy nhất)
Phím B / C / R / Enter ở Tất cả (trang chọn file đang xem) hoặc lưới (Trắng / Nghi trắng / Nghi xoay) / hộp phóng to
  └► BangNhanXg::sua (bước hoàn tác theo nhóm) ─► ghi đồng bộ DUYET_FILE + thao tác xoay riêng (VUNG_FILE / BoVung)
      ─► 1 lần khoá kho + 1 lần `day()` cho cả lô
      ─► cập nhật tinh_trang[vao].trang_trang ngay (huy hiệu B, mã cấu hình) — KHÔNG đọc lại nền (Nghi lẫn `doc_trang_thai`) sau mỗi quyết định;
         `nhan_trang_thai` về muộn: `trang_trang` lấy từ mô hình, không lấy từ kết quả nền
Scan hướng (bấm) ─► đang chạy: Dừng trong hộp tiến độ (hộp là Modal) │ file tick đã quét có sửa tay: hỏi
  ─► (đồng ý) DUYET_FILE của file tick ĐÃ QUÉT ghi bản rỗng có mốc `luc` (không xoá bản ghi — nhập gói phiên cũ không hồi sinh nhãn)
  └► PhienQuet: chạy mô hình MỌI trang (không đọc PHAN_TICH Tách, không dùng QUET cũ); QUET của 1 file chỉ được THAY khi
     file đó xong hết trang (nguyên khối theo file) — dừng giữa chừng: file xong có QUET mới, file chưa xong giữ QUET cũ
Thực hiện ─► trang B (DUYET_FILE) bị bỏ (xuat.rs, không đổi); còn Nghi ở file đã Scan → hộp "Chưa thực hiện được"
```

## Phases

| # | Phase | Công | Phụ thuộc | File sở hữu chính |
|---|---|---|---|---|
| 01 | [Khoá hành vi + tái hiện nháy](phase-01-khoa-hanh-vi-va-tai-hien-nhay.md) | 3h | — | `XG/gui/tests.rs` (mod mới `khoa_luoi`) |
| 02 | [Mô hình nhãn BangNhanXg (chép BangTrang)](phase-02-mo-hinh-nhan-bang-nhan-xg.md) | 7h | — | `XG/loi/bang_nhan.rs` (mới), `XG/loi.rs` |
| 03 | [Nối mô hình vào màn + B/C ở Tất cả](phase-03-noi-mo-hinh-va-phim-b-c-o-tat-ca.md) | 10h | 01, 02 | `XG/gui/loc_trang.rs` (mới), `XG/gui.rs`, `XG/gui/loc_nghi.rs`, `XG/gui/khung_trang.rs`, `XG/gui/hop_thuc_hien.rs` |
| 04 | [Lưới trang chép từ Tách (hết nháy)](phase-04-luoi-trang-chep-tu-tach.md) | 11h | 03 | `XG/gui/luoi_trang.rs` (mới), `XG/gui/viec_luoi.rs` (mới), `XG/gui/loc_nghi.rs` |
| 05 | [Bộ lọc Trắng, tab lọc, phóng to, hoàn tác](phase-05-bo-loc-trang-phong-to-hoan-tac.md) | 6h | 04 | `XG/gui/loc_trang.rs`, `XG/gui/phong_to.rs`, `XG/gui/viec_luoi.rs` |
| 06 | [Scan hướng phân tích lại từ đầu + hỏi + dừng](phase-06-scan-huong-phan-tich-lai.md) | 9h | 05 (06a viết song song, merge sau 05) | `XG/loi/quet.rs`, `XG/loi/lo.rs`, `XG/loi/kho.rs`, `XG/gui/scan_huong.rs` (mới), `XG/gui/sua_vung.rs`, `src/kiem_thu_tai.rs` (+1 dòng `loc_nghi.rs:606`, khẳng định `tests.rs:2280-2286`) |
| 07 | [Dọn loc_nghi.rs, chỉnh giao diện theo prototype, chụp](phase-07-don-dep-giao-dien-prototype-chup.md) | 5h | 04, 05, 06 | xoá `XG/gui/loc_nghi.rs`; `src/app/tests/chup.rs` |
| 08 | [Kiểm thử tổng + Tách 10k trùng byte + tải](phase-08-kiem-thu-tong-va-tach-10k.md) | 3h | 07 | (không sửa code) |

Tổng ≈ **54h** (46h ban đầu + ~8h cho các mục sửa sau red-team: hoàn tác theo trang ở màn chính, ghi nguyên khối theo file, chặn B ở file đã ghi đè, ghi lô 1 lần `day()`, quy tắc bậc ảnh theo số ô) + ~27 phút máy cho 10k (mốc: Xóa ghim 296 s + Tách 1 291 s). Ước lượng thực tế có thể tới 60h vì chép + đổi kiểu ~2 000 dòng Tách.

## Phụ thuộc / song song
```
01 ─┐
02 ─┼─► 03 ─► 04 ─► 05 ─► 06a (merge) ─► 06b ─► 07 ─► 08
06a (viết song song được) ┘
```
- Song song: **01 ∥ 02**; 06a **viết** song song được nhưng **không** độc lập file: đổi chữ ký `PhienQuet::bat_dau` buộc sửa người gọi `XG/gui/loc_nghi.rs:606` và đổi khẳng định cuối `scan_tu_chon_…` (`XG/gui/tests.rs:2280-2286`, "dùng lại từ bộ nhớ: 8 trang") — hai file mà 03/04/05 sửa nặng → merge 06a sau 05, rebase, chạy lại toàn bộ test Xóa ghim. 06b sau 06a.
- 04 và 05 tuần tự (chung `viec_luoi.rs`). 07 phải đợi mọi phase GUI.

## Tiêu chí xong (đo được)
1. Bấm Scan hướng 2 lần liên tiếp (không sửa tay) → lượt 2 `TienDo.da_quet == tong_trang`, `dung_lai == 0`; `kho Tách dung_luong()` không đổi.
2. File tick đã quét có nhãn tay + bấm Scan → hộp "Scan hướng lại từ đầu?"; Huỷ giữ nguyên DUYET_FILE; đồng ý → DUYET_FILE của file tick đã quét thành bản rỗng có mốc `luc` (file chưa quét giữ nhãn), lịch sử hoàn tác nhãn bị bỏ, chạy lại.
3. Đang quét bấm Dừng → dừng < 1 s, `GiaiDoan::DaDung`; mỗi file hoặc có QUET mới đủ trang hoặc giữ nguyên QUET cũ (không file nào lẫn cũ/mới, không file nào mất kết quả cũ mà chưa có kết quả mới); hộp báo số file chưa phân tích lại.
4. Chưa Scan: B ở Gốc|Đích (trang đang xem / trang chọn ở cột thu nhỏ) ghi `NhanDuyet::Trang`, huy hiệu B hiện ngay, mục Trắng (n) bật; Thực hiện bỏ trang đó.
5. Lưới Trắng / Nghi trắng / Nghi xoay: B / C / R / Shift+R / Enter / Space / Ctrl+Z / Ctrl+Shift+Z như Tách (trừ I / S / Del / tab Văn bản).
6. Hết nháy: ở `pixels_per_point = 2`, > 24 ô thấy (khẳng định điều kiện trước), trong 15 s có 20 khung liên tiếp (cách 50 ms, ảnh render thật) không gửi yêu cầu ảnh nào; sau 1 quyết định cũng vậy; cả ở 2560×1440 ppp 2 với cỡ ảnh lớn nhất.
7. `cargo test` (debug) xanh, `cargo clippy` không cảnh báo mới; `tach.tsv` và `xoa_ghim.tsv` 10k trùng byte với mốc (mốc phải tạo từ commit `d64d7ae` — `nhat_ky.txt` của `$S/tai/moc_10k/` không ghi commit, xem phase 08).
8. B / C / R ở file đã ghi đè (`bo.da_ghi_de` / `tinh_trang[vao].da_ghi_de`): bị chặn với thông báo `DA_GHI_DE_THONG_BAO`, không ghi DUYET_FILE (nếu không, Thực hiện bỏ qua file với "đã ghi đè trước" và nhãn B không bao giờ áp).

## Quyết định đã chốt (2026-11-28)
1. Lỗi nháy: KHÔNG sửa sớm; để bước 04 (lưới mới) sửa. Test nháy ở bước 01 giữ ở trạng thái bỏ qua / kỳ vọng thất bại tới bước 04.
2. Scan hướng: mọi lần bấm (kể cả lần đầu) chạy mô hình lại cho mọi trang; chỉ đọc kết quả của chính Xóa ghim, không dùng kết quả Tách.
3. Phân tích lại (sau khi đồng ý ở hộp hỏi): bỏ nhãn B/C và xác nhận Nghi xoay; GIỮ thao tác xoay / nghiêng / crop làm bằng thanh công cụ.
4. Phím B/C ở Gốc|Đích: áp trang đang chọn ở cột thu nhỏ của file đang xem (không có thì trang đang xem); không theo phạm vi Mọi/Lẻ/Chẵn.

Không còn câu hỏi mở.

## Rủi ro cần người dùng biết (từ red-team, không đổi quyết định đã chốt)
1. **"Đang chạy bấm Scan hướng = dừng"**: hộp tiến độ Scan là `egui::Modal` (`XG/gui/hop.rs:171`) — khi quét, nút Scan hướng trên thanh công cụ bị nền mờ che, không bấm được. Kế hoạch giữ Modal và dùng nút **Dừng** / Esc trong hộp (đã có, `loc_nghi.rs:759-770`) làm "bấm lại = dừng"; không đổi trạng thái nút thanh công cụ. Khác Tách: Tách không chặn màn khi phân tích. Muốn duyệt lưới trong lúc quét như Tách → phải bỏ Modal (thêm ~4h + rủi ro sửa tay đè bởi đọc nền định kỳ). Chọn: (a) giữ Modal [mặc định], (b) bỏ Modal như Tách.
2. **Dừng giữa chừng sau khi đã đồng ý "Phân tích lại"**: nhãn tay của file tick đã quét đã bỏ ngay lúc đồng ý; file chưa tới lượt giữ QUET cũ nên Nghi cũ hiện lại và chặn Thực hiện tới khi duyệt lại. Không mất an toàn, nhưng phải duyệt lại các file đó.
3. **Phạm vi "bỏ nhãn tay"**: chỉ file tick **đã từng Scan** mất nhãn; B gán trước khi Scan ở file chưa quét lần nào được giữ (khớp ý "chưa quét lần nào: giữ nhãn tay"). Nếu muốn bỏ cả nhãn file chưa quét → đổi 1 dòng ở `bo_lam_lai`.
4. **Ảnh lưới mờ trên Retina ở cỡ ≤ 230**: quy tắc bậc của Tách lấy ảnh 240 px cho ô 200 điểm ở ppp 2 (≈ 400 px thật) → mờ như Tách hiện nay. Đây là giá của "hết nháy, y nguyên Tách".
5. **1 000 file ≈ 50 s mỗi lần Scan** (không còn dùng lại kết quả), đúng yêu cầu.
