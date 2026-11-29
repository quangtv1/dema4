---
phase: 4
title: "Lưới trang chép từ Tách (hết nháy)"
status: completed
priority: P1
dependencies: [3]
---

# Phase 04 — Lưới trang chép từ Tách

## Overview
Thay `luoi_nghi` / `phim_nghi` / `phim_duyet` / `ap_viec_nghi` / `thanh_hoi_xg` (`XG/gui/loc_nghi.rs:995-1508`) bằng bản chép từ Tách: `TA/gui/luoi.rs` (lưới + `menu_phai`), `TA/gui/xu_ly_viec.rs` (`lam`, `phim_tat`), `TA/gui/thanh_cong_cu.rs:123-206` (`thanh_hoi_cua`), đổi sang `BangNhanXg` + khoá (file, trang). Giữ hình ảnh prototype (hằng / màu / bố cục của `luoi_nghi` hiện tại). Áp quy tắc bậc ảnh của Tách → hết nháy; commit test nháy từ phase 01.

## Requirements
- Viec (chép `enum Viec` ở `TA/gui.rs:95`, rút gọn — `TA/gui/mod.rs` không tồn tại): `Gan(NhanDuyet)`, `ChonNghi(NhanDuyet)`, `DuyetNghiTrang(NhanDuyet)`, `Xoay(i16)`, `XoayDeXuat`, `VeGoc`, `XacNhanXoay`, `HoanTac`, `LamLai`, `PhongTo(KhoaTrang)`, `ChonTat`, `BoChon`, `CoAnh(i8)`.
- Phím như `TA/gui/xu_ly_viec.rs:246-345` trừ I / S / Del / Ctrl+S / Backspace: mũi tên / Home / End / PgUp / PgDn, Ctrl+A, Ctrl+Space, Ctrl+Z, Ctrl+Shift+Z / Ctrl+Y, Esc, R / Shift+R; Nghi trắng: B / C chỉ chọn, Enter áp + sang trang kế (mặc định chọn Trắng — `nhan_duyet_cua` `thanh_cong_cu.rs:130-135`); bộ lọc khác: B / C gán ngay; Nghi xoay: C = về chiều gốc, Enter = xoay đề xuất → xác nhận; Trắng: Enter = phóng to. Space = phóng to (Xóa ghim hiện có, giữ). + / − cỡ ảnh, F1, Ctrl+O / Ctrl+Shift+O (giữ từ `phim_nghi`).
- Menu chuột phải lưới: chép `menu_phai` (`TA/gui/luoi.rs:213-262`) bỏ Split / Index / Xoá khỏi lưới / Khôi phục; kiểu menu Xóa ghim (`widget::kieu_drop`, `muc_loc`-style, icon `icon_svg` nếu có, không thì không icon).
- Bậc ảnh lưới: nền là quy tắc Tách `bac_cho(co * ppp).min(if co > 230.0 { 3 } else { 1 })` (`TA/gui/luoi.rs:60`), **cộng** chặn theo số ô: bậc ≥ 2 chỉ khi `so_cot × (so_hang_nhin + 1) ≤ 20` (chừa 4 chỗ trong `SO_ANH_LON_TOI_DA = 24` cho hộp phóng to), không thì bậc 1. Lý do: quy tắc Tách một mình vẫn thrash ở cỡ > 230 trên màn lớn (2560×1440 ppp 2, cỡ 240 → ~9 cột × 5 hàng = 45 ô bậc 3). Số ô tính từ bố cục (không phụ thuộc ảnh) nên không dao động. `CO_ANH_MAX = 360` (`loc_nghi.rs:95`) giữ.
- Sau duyệt: tự chọn trang còn cờ kế tiếp theo thứ tự đang hiện (Tách `sang_ke`, `xu_ly_viec.rs:112-135`; Xóa ghim `chon_ke` `loc_nghi.rs:379`).
- Không đọc lại nền, không dựng `AnhNho` lại khi duyệt; `bao_dam_anh` chỉ dựng lại khi danh sách file đổi.

## Architecture
- `XG/gui/luoi_trang.rs` (vẽ): `luoi_trang(ui, vung, viec)`, `menu_phai_xg`, `thanh_hoi_xg(trong_hop)`, `tieu_de_luoi`; dùng `BoChon`, `BoCucLuoi`, `chuot_luoi` (`GD/bo_chon.rs`, `GD/luoi_chon.rs` — dùng chung, không sửa). Khoá ô lưới `u32` = `khoa(vao, trang)` (giữ `BUOC_FILE` `loc_nghi.rs:53,104-110`, chuyển sang file này).
- `XG/gui/viec_luoi.rs` (hành vi): `enum ViecLuoi`, `phim_luoi(ctx) -> Vec<ViecLuoi>`, `lam_viec_luoi(v)` → `BangNhanXg::*` → `ghi_sua` (phase 03) → toast.
- Thứ tự hiện lưới cache theo `(loc, phien_ban, tick)` như `cap_nhat_thu_tu` (`TA/gui/xu_ly_viec.rs:18-29`) — không dựng lại mỗi khung.
- `cho_yeu_cau` / `day_yeu_cau_anh` (`loc_nghi.rs:1165-1173`) giữ; thêm hook `#[cfg(test)] so_yeu_cau_cuoi`.

## Related Code Files
- Create: `XG/gui/luoi_trang.rs`, `XG/gui/viec_luoi.rs`.
- Modify: `XG/gui/loc_nghi.rs` (xoá phần đã chuyển; còn lại Scan hướng + BamDup → phase 06/07), `XG/gui.rs` (mod, `phim` gọi `phim_luoi` khi đang ở lưới — thay `phim_nghi` `gui.rs:931-934`), `XG/gui/khung_trang.rs:258` (`khung_nghi` → `khung_luoi`), `XG/gui/tests.rs`.
- Read (chép): `TA/gui/luoi.rs`, `TA/gui/xu_ly_viec.rs`, `TA/gui/thanh_cong_cu.rs`, `TA/gui/bang_trang.rs:286-430`.

## Implementation Steps
1. Bỏ `#[ignore]` 3 test nháy đã commit ở phase 01 (đỏ).
2. Viết test hành vi lưới mới (mục dưới) → đỏ.
3. Chép + đổi kiểu `luoi.rs` → `luoi_trang.rs`; thay phần vẽ ô bằng phần vẽ ô của `luoi_nghi` hiện tại (nền chọn / hover / vòng duyệt, viền đứt vàng / cam, nhãn góc "Trắng?" / "270°?", tên "HS_001 · tr.3", nút ⤢) — giữ đúng prototype.
4. Ô ở bộ lọc Trắng: viền liền / nhãn góc "B" màu `HH_BO` (`khung_trang.rs` huy hiệu) — chi tiết hình ở phase 07.
5. Chép `phim_tat` + `lam` → `viec_luoi.rs`.
6. Chép `thanh_hoi_cua` (chỉ B / C), giữ nút / màu `nut_hoi`, `NEN_HOI_NGHI_*`.
7. Đổi quy tắc bậc ảnh; chạy test nháy → xanh.
8. Xoá code cũ không còn gọi trong `loc_nghi.rs`; `cargo clippy`.

## Tests First
Mới (đỏ trước):
- 3 test nháy từ phase 01 (`luoi_nghi_trang_retina_khong_xin_lai_anh_khi_ranh`, `luoi_nghi_trang_sau_quyet_dinh_khong_xin_lai_anh_cu`, `luoi_nghi_trang_ranh_khong_ve_lai_lien_tuc`) — bỏ `#[ignore]` + `luoi_nghi_xoay_retina_khong_xin_lai_anh_khi_ranh` + `luoi_man_lon_co_anh_lon_nhat_khong_xin_lai_anh` (2560×1440, ppp 2, `co_anh = CO_ANH_MAX`, 200 ô; cùng tiêu chí 20 khung liên tiếp).
- `luoi_nghi_trang_b_c_chi_chon_enter_ap_va_sang_trang_ke_mac_dinh_trang`.
- `luoi_nghi_xoay_enter_xoay_de_xuat_roi_xac_nhan_c_ve_chieu_goc_r_xoay_tay`.
- `luoi_ctrl_z_va_ctrl_shift_z_hoan_tac_lam_lai_theo_bo_loc`.
- `luoi_mui_ten_home_end_page_chon_va_cuon_toi` (chép ý từ test Tách tương ứng).
- `menu_chuot_phai_luoi_khong_co_index_split_xoa`.
- `luoi_shift_r_xoay_180_trang_chon_ghi_xoay_rieng_file_khong_dang_xem`.

Giữ (sửa gọi API, giữ khẳng định): `scan_tu_chon_…` (phần duyệt), `chon_nhieu_trang_ap_tat_ca_cung_luc_va_hoan_tac_ca_loat`, `bam_dup_…`, `bam_cham_…`, `sua_theo_review::ctrl_z_man_chinh_…`.

## Success Criteria
- [x] Test nháy xanh ở ppp 2 (và ppp 1); toàn bộ `xoa_ghim` test xanh.
- [x] `loc_nghi.rs` không còn `luoi_nghi`, `phim_nghi`, `ap_viec_nghi`, `ap_lenh`, `BuocDuyet`.
- [ ] (để phase 07) So ảnh chụp `mo-nghi-trang`, `mo-nghi-xoay` trước / sau (harness `chup_xoa_ghim_trang_thai`) không lệch bố cục (chụp chính thức ở phase 07).

## Risk Assessment
| Rủi ro | K × A | Giảm thiểu |
|---|---|---|
| Chép kéo theo kiểu Tách (`PhienPhanTich`, `Nhan`, `BieuTuong`) | Trung × Trung | Quy tắc: `rg "tach_van_ban" XG/gui/luoi_trang.rs XG/gui/viec_luoi.rs` phải rỗng |
| Đổi hành vi phím đang quen (Enter ở Trắng, Space) | Trung × Trung | Test từng phím; ghi bảng phím vào trợ giúp F1 (phase 07) |
| Quy tắc bậc ảnh làm ảnh mờ ở cỡ lớn | Thấp × Thấp | Bậc 1 = 240 px rộng, đủ cho ô ≤ 230 điểm ở ppp 1; cỡ lớn hơn theo bước 7 |
| `ctrl+space`, `Ctrl+Y` đụng phím app | Thấp × Thấp | Grep phím toàn `src/app` trước khi thêm; Ctrl+Space là phím đổi bộ gõ của macOS — giữ như Tách nhưng ghi chú |
| Phím lưới khi hộp khác mở | Thấp × Trung | `phim_luoi` chỉ gọi qua `ManXoaGhim::phim` (đã chặn ở `gui.rs:836-837` khi có hộp / Scan / phóng to và `gui.rs:928` khi gõ chữ / popup) — không gọi từ chỗ khác |

Rollback: revert commit phase (03 vẫn chạy với lưới cũ).

## Kết quả (hoàn thành)
- Hết nháy: nguyên nhân là lưới Nghi dùng `bac_cho(co × ppp).min(3)` nên ở ppp 2 mọi ô ≥ bậc 2 → > 24 ô thấy vượt `SO_ANH_LON_TOI_DA` (LRU ảnh lớn) → ảnh bị đẩy ra rồi xin lại mỗi khung. Nay `luoi_trang::bac_luoi`: quy tắc Tách (`min(co > 230 ? 3 : 1)`) cộng hạ về bậc 1 khi `so_cot × (so_hang_nhin + 1) > 20`.
- Ba test nháy bỏ `#[ignore]`; thêm `luoi_man_lon_moi_co_anh_khong_xin_lai_anh_khi_ranh` (2056×1138 và 2560×1440, ppp 2, cỡ 120 / 160 / 200 / 240 / 360, 100 file = 200 ô, 20 khung liên tiếp không xin ảnh) và `bac_anh_luoi_ha_xuong_khi_nhieu_o`.
- Tách file: `gui/luoi_trang.rs` (thanh hỏi, lưới, menu chuột phải `menu_phai_xg`, bậc ảnh, khoá ô, hằng ô), `gui/viec_luoi.rs` (`ViecLuoi`, `lam_viec_luoi`, `phim_luoi`, `phim_duyet`, hoàn tác / làm lại). `loc_nghi.rs` còn trạng thái lưới (`LocNghi`), Scan hướng, tab lọc, tiêu đề, ảnh nhỏ.
- Tên: `ViecNghi` → `ViecLuoi`, `ap_viec_nghi` → `lam_viec_luoi`, `phim_nghi` → `phim_luoi`, `khung_nghi` → `khung_luoi`, `luoi_nghi` → `luoi_trang`.
- Phím mới: Ctrl+Shift+Z / Ctrl+Y làm lại (`ViecLuoi::LamLai`), Ctrl+Space bật / tắt ô tiêu điểm (Space không còn phóng to khi giữ Ctrl), R / Shift+R ở cả Nghi trắng (trước chỉ Nghi xoay), nhóm lịch sử theo bộ lọc hiện hành cho thao tác xoay. Menu chuột phải lưới (Xem lớn, Gán nhãn Trắng / Giữ nội dung, xoay, Chọn tất cả, Bỏ chọn): kiểu `kieu_drop`, không có icon.
- Test mới (mod `luoi_phim`): `luoi_nghi_trang_b_c_chi_chon_enter_ap_va_sang_trang_ke_mac_dinh_trang`, `luoi_nghi_xoay_enter_xoay_de_xuat_roi_xac_nhan_c_ve_chieu_goc_r_xoay_tay`, `luoi_ctrl_z_va_ctrl_shift_z_hoan_tac_lam_lai_theo_bo_loc`, `luoi_mui_ten_home_end_page_chon_va_cuon_toi`, `menu_chuot_phai_luoi_khong_co_index_split_xoa`, `luoi_shift_r_xoay_180_trang_chon_ghi_xoay_rieng_file_khong_dang_xem`.

### Lệch so với thiết kế
- Chưa có bộ lọc Trắng (`BoLoc::Trang`) nên các nhánh "bộ lọc khác: B / C gán ngay" và Enter = phóng to ở Trắng để phase 05; `phim_duyet` / `menu_phai_xg` đã tách theo `BoLoc` nên thêm nhánh là đủ.
- Không chép nguyên `phim_tat` / `lam` của Tách: lưới Xóa ghim đã có phím và việc tương đương (phase 03), chỉ bổ sung phần thiếu; không còn tham chiếu `tach_van_ban`.
- Menu chuột phải không có icon (`icon_svg` chưa có biểu tượng tương ứng); mục dùng `widget::dong_drop`.
- Test nháy ở màn người dùng có mặc định cỡ 200: bậc 1 (240 px) cho ô 200 điểm ở ppp 2, ảnh mờ như Tách (rủi ro đã nêu ở plan).
- Cho phase 05: `ViecLuoi`, `phim_duyet` (`viec_luoi.rs`), `menu_phai_xg` (`luoi_trang.rs`) là chỗ thêm bộ lọc Trắng; `bac_luoi` dùng chung cho lưới Trắng.
