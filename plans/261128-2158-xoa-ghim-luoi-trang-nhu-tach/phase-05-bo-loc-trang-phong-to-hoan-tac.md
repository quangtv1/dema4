---
phase: 5
title: "Bộ lọc Trắng, tab lọc, phóng to, hoàn tác"
status: completed
priority: P2
dependencies: [4]
---

# Phase 05 — Bộ lọc Trắng + tab lọc + phóng to + hoàn tác

## Overview
Tab lọc thành `Tất cả (x/y) · Trắng (n) · ── · Nghi trắng (n) · Nghi xoay (n)`; bộ lọc Trắng hiện lưới các trang B của file đã tick; hộp phóng to (`XG/gui/phong_to.rs`) chạy với mô hình mới ở mọi bộ lọc; định tuyến Ctrl+Z đúng nơi.

## Requirements
- Tab lọc (`tab_loc_xg` hiện ở `loc_nghi.rs:1192-1244`, chuyển sang `loc_trang.rs`): mục Trắng bật khi ≥ 1 trang B ở file tick (gán tay hay sau phân tích); Nghi trắng / Nghi xoay bật khi có file tick đã Scan (như cũ, tip "Bấm Scan hướng để quét"); vạch ngăn giữa Trắng và Nghi trắng (`widget::vach_drop`). Ký hiệu cột: Tất cả "▤", Trắng "□" (hoặc icon B — theo prototype nếu có, không thì "□"), Nghi "□?" / "⟳?".
- `dang_nghi()` → `dang_luoi()` = `loc != TatCa` và bộ lọc có dữ liệu để hiện (Trắng: luôn hiện lưới, rỗng thì "Không còn trang Trắng").
- Trắng rỗng sau khi C hết trang → ở lại lưới với thông báo trống như Nghi (`luoi_nghi` `loc_nghi.rs:1356-1366`), không tự nhảy.
- Phóng to (`phong_to.rs:40-210`): danh sách điều hướng = thứ tự lưới đang hiện (Trắng / Nghi) hoặc mọi trang file đang xem (Tất cả); thanh hỏi trong hộp: Nghi như cũ; Trắng & Tất cả: "Trang X gán nhãn: Trắng (B) · Nội dung (C) · Xong (Enter)" như Tách nhóm thường trong hộp (`thanh_cong_cu.rs:192-202`, `Viec::ApNhanHop`); R / Shift+R xoay; ← → trang; Esc đóng. B / C trong hộp ở Tất cả ghi qua cùng `ghi_sua` (bước hoàn tác màn chính).
- Hoàn tác: ở lưới → `BangNhanXg::hoan_tac(nhóm bộ lọc)`; ở Tất cả → `hoan_tac_chinh` (BoVung, gồm B/C ở Tất cả); trong hộp phóng to → theo bộ lọc dưới hộp.
- Đổi bộ lọc không đọc lại nền (bỏ `can_doc = true` ở `dat_loc` `loc_nghi.rs:557`).
- `yeu_cau_duyet` từ hộp "Chưa thực hiện được" (`gui.rs` `YeuCauDuyet`) giữ.

## Architecture
- `BoLoc { TatCa, Trang, NghiTrang, NghiXoay }` ánh xạ 1-1 `LocXg`; nhóm hoàn tác = bộ lọc.
- `PhongToXg { k, i, ti_le, rong_hoi }` giữ; thêm `chon_nhan: Option<(u32, NhanDuyet)>` cho thanh hỏi trong hộp (như `chon_nghi` Tách).
- Số đếm tab lấy `bang.dem(loc)` = tổng `dem_file` của file tick (cache theo `tick`, xem phase 02), không quét lại.

## Related Code Files
- Modify: `XG/gui/loc_trang.rs` (tab lọc, `dat_loc`), `XG/gui/phong_to.rs`, `XG/gui/viec_luoi.rs` (Viec trong hộp, định tuyến hoàn tác), `XG/gui/khung_trang.rs` (tiêu đề khi ở lưới), `XG/gui/tests.rs`.
- Read: `TA/gui/phong_to.rs:57-456` (hành vi hộp Tách), `TA/gui/thanh_cong_cu.rs:140-206`.

## Implementation Steps
1. Viết test → đỏ.
2. Mở rộng tab lọc + `BoLoc::Trang`.
3. Phóng to: thanh hỏi B/C cho Trắng / Tất cả, Enter áp + sang trang kế (Trắng: trang vừa C rời danh sách → đứng vị trí cũ, `phong_to.rs:80-83` đã có).
4. Định tuyến Ctrl+Z.
5. Chạy toàn bộ test Xóa ghim.

## Tests First
Mới:
- `tab_loc_co_trang_va_vach_ngan_trang_mo_khi_chua_co_b` (thay `tab_loc_tat_ca_x_y_va_nghi_mo_truoc_khi_quet` — viết lại: thêm Trắng (0) mờ, vạch ngăn).
- `gan_b_o_tat_ca_bat_muc_trang_va_luoi_trang_hien_trang_do_chua_scan`.
- `luoi_trang_c_tra_trang_ve_noi_dung_roi_khoi_luoi_hoan_tac_tra_lai`.
- `luoi_trang_enter_va_space_mo_phong_to`.
- `phong_to_tat_ca_b_enter_gan_trang_sang_trang_ke_ctrl_z_man_chinh_tra_lai`.
- `phong_to_luoi_trang_c_enter_bo_trang_khoi_danh_sach_dung_vi_tri_cu`.
- `doi_bo_loc_khong_doc_lai_nen`.
- `ctrl_z_o_luoi_chi_hoan_tac_nhom_bo_loc_do`.

Giữ: `phong_to_o_tat_ca_xoay_r_va_hop_nghi_duyet_trong_hop_sang_trang_ke`, `yeu_cau_duyet_tu_hop_chan_chuyen_bo_loc`, `bam_dup_…` (bấm đúp ô lưới Trắng cũng mở hộp — thêm 1 khẳng định).

## Success Criteria
- [x] Test xanh; tab lọc đúng 4 mục + vạch; Trắng hoạt động khi chưa Scan.

## Risk Assessment
| Rủi ro | K × A | Giảm thiểu |
|---|---|---|
| Nhầm nơi hoàn tác (lưới vs màn chính) gây mất sửa | Trung × Cao | Test riêng từng đường; toast mô tả bước hoàn tác như Tách (`KetQuaDao::mo_ta`) |
| Hộp phóng to ở Tất cả xin ảnh lớn đẩy ảnh lưới khỏi LRU | Thấp × Thấp | Hộp chỉ 1–2 ảnh bậc ≥ 2; lưới bậc ≤ 1 (LRU 600) |

Rollback: revert commit phase; phase 04 vẫn chạy (không có Trắng).

## Kết quả (hoàn thành)
- `BoLoc::Trang`; `LocTrangXg::dang_luoi()` thay `dang_nghi()` (Trắng luôn có lưới, Nghi cần dữ liệu Scan), `mat_du_lieu_nghi()` chỉ ép về Tất cả với bộ lọc Nghi.
- Tab lọc: Tất cả · Trắng (n) · vạch · Nghi trắng · Nghi xoay; Trắng bật khi có trang B (kể cả chưa Scan).
- Lưới Trắng: B / C gán ngay (`ViecLuoi::Gan`), Enter / Space / bấm đúp mở phóng to, menu chuột phải "Giữ nội dung", viền xám + nhãn "Trắng", rỗng thì "Không còn trang Trắng".
- Hộp phóng to ở Tất cả / Trắng: thanh "Trang X gán nhãn: Trắng (B) · Nội dung (C) · Xong (Enter)" (`ChonNhanHop` / `ApNhanHop`, `PhongToXg.chon_nhan`); Enter áp rồi sang trang kế (Trắng: trang rời lưới, đứng vị trí cũ). Ctrl+Z trong hộp: Tất cả → `hoan_tac_chinh`, lưới → nhóm bộ lọc.
- Test mới (mod `loc_trang_b` + tab viết lại): 7 test tên trong mục Tests First, trừ `bam_dup` gộp vào `luoi_trang_enter_va_space_mo_phong_to`.

### Lệch so với thiết kế
- Không đổi `dat_loc`: nó chỉ đặt `can_doc` khi ngưỡng phân tích đổi (đã đúng); test `doi_bo_loc_khong_doc_lai_nen` khoá hành vi.
- Không viết lại test giữ (`phong_to_o_tat_ca_xoay_r…`, `yeu_cau_duyet…`) — vẫn xanh. Vạch ngăn Trắng / Nghi trắng không có test (chỉ kiểm thứ tự mục).
- Lưu `thanh_hoi_nhan_hop` ở `luoi_trang.rs` (cạnh `nut_hoi`), không ở `phong_to.rs`.
- Làm lại (Ctrl+Shift+Z) ở hộp Tất cả: bỏ qua (màn chính không có làm lại nhãn).
