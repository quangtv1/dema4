---
phase: 4
title: "Lưới trang chép từ Tách (hết nháy)"
status: pending
priority: P1
dependencies: [3]
---

# Phase 04 — Lưới trang chép từ Tách

## Overview
Thay `luoi_nghi` / `phim_nghi` / `phim_duyet` / `ap_viec_nghi` / `thanh_hoi_xg` (`XG/gui/loc_nghi.rs:995-1508`) bằng bản chép từ Tách: `TA/gui/luoi.rs` (lưới + `menu_phai`), `TA/gui/xu_ly_viec.rs` (`lam`, `phim_tat`), `TA/gui/thanh_cong_cu.rs:123-206` (`thanh_hoi_cua`), đổi sang `BangNhanXg` + khoá (file, trang). Giữ hình ảnh prototype (hằng / màu / bố cục của `luoi_nghi` hiện tại). Áp quy tắc bậc ảnh của Tách → hết nháy; commit test nháy từ phase 01.

## Requirements
- Viec (chép `TA/gui/mod.rs` `Viec`, rút gọn): `Gan(NhanDuyet)`, `ChonNghi(NhanDuyet)`, `DuyetNghiTrang(NhanDuyet)`, `Xoay(i16)`, `XoayDeXuat`, `VeGoc`, `XacNhanXoay`, `HoanTac`, `LamLai`, `PhongTo(KhoaTrang)`, `ChonTat`, `BoChon`, `CoAnh(i8)`.
- Phím như `TA/gui/xu_ly_viec.rs:246-345` trừ I / S / Del / Ctrl+S / Backspace: mũi tên / Home / End / PgUp / PgDn, Ctrl+A, Ctrl+Space, Ctrl+Z, Ctrl+Shift+Z / Ctrl+Y, Esc, R / Shift+R; Nghi trắng: B / C chỉ chọn, Enter áp + sang trang kế (mặc định chọn Trắng — `nhan_duyet_cua` `thanh_cong_cu.rs:130-135`); bộ lọc khác: B / C gán ngay; Nghi xoay: C = về chiều gốc, Enter = xoay đề xuất → xác nhận; Trắng: Enter = phóng to. Space = phóng to (Xóa ghim hiện có, giữ). + / − cỡ ảnh, F1, Ctrl+O / Ctrl+Shift+O (giữ từ `phim_nghi`).
- Menu chuột phải lưới: chép `menu_phai` (`TA/gui/luoi.rs:213-262`) bỏ Split / Index / Xoá khỏi lưới / Khôi phục; kiểu menu Xóa ghim (`widget::kieu_drop`, `muc_loc`-style, icon `icon_svg` nếu có, không thì không icon).
- Bậc ảnh lưới: `bac_cho(co * ppp).min(if co > 230.0 { 3 } else { 1 })` (`TA/gui/luoi.rs:60`). Cỡ ảnh `CO_ANH_MAX = 360` (`loc_nghi.rs:89`) > 230 → ở cỡ lớn bậc 3 vào LRU 24: chỉ chấp nhận khi số ô thấy ≤ 24, không thì hạ bậc 1 — hoặc giảm `CO_ANH_MAX` ≤ 230 (chọn khi làm, test nháy quyết).
- Sau duyệt: tự chọn trang còn cờ kế tiếp theo thứ tự đang hiện (Tách `sang_ke`, `xu_ly_viec.rs:112-135`; Xóa ghim `chon_ke` `loc_nghi.rs:379`).
- Không đọc lại nền, không dựng `AnhNho` lại khi duyệt; `bao_dam_anh` chỉ dựng lại khi danh sách file đổi.

## Architecture
- `XG/gui/luoi_trang.rs` (vẽ): `luoi_trang(ui, vung, viec)`, `menu_phai_xg`, `thanh_hoi_xg(trong_hop)`, `tieu_de_luoi`; dùng `BoChon`, `BoCucLuoi`, `chuot_luoi` (`GD/bo_chon.rs`, `GD/luoi_chon.rs` — dùng chung, không sửa). Khoá ô lưới `u32` = `khoa(vao, trang)` (giữ `BUOC_FILE` `loc_nghi.rs:50,104-110`, chuyển sang file này).
- `XG/gui/viec_luoi.rs` (hành vi): `enum ViecLuoi`, `phim_luoi(ctx) -> Vec<ViecLuoi>`, `lam_viec_luoi(v)` → `BangNhanXg::*` → `ghi_sua` (phase 03) → toast.
- Thứ tự hiện lưới cache theo `(loc, phien_ban, tick)` như `cap_nhat_thu_tu` (`TA/gui/xu_ly_viec.rs:18-29`) — không dựng lại mỗi khung.
- `cho_yeu_cau` / `day_yeu_cau_anh` (`loc_nghi.rs:1165-1173`) giữ; thêm hook `#[cfg(test)] so_yeu_cau_cuoi`.

## Related Code Files
- Create: `XG/gui/luoi_trang.rs`, `XG/gui/viec_luoi.rs`.
- Modify: `XG/gui/loc_nghi.rs` (xoá phần đã chuyển; còn lại Scan hướng + BamDup → phase 06/07), `XG/gui.rs` (mod, `phim` gọi `phim_luoi` khi đang ở lưới — thay `phim_nghi` `gui.rs:931-934`), `XG/gui/khung_trang.rs:258` (`khung_nghi` → `khung_luoi`), `XG/gui/tests.rs`.
- Read (chép): `TA/gui/luoi.rs`, `TA/gui/xu_ly_viec.rs`, `TA/gui/thanh_cong_cu.rs`, `TA/gui/bang_trang.rs:286-430`.

## Implementation Steps
1. Đưa 3 test nháy của phase 01 vào nhánh (đỏ).
2. Viết test hành vi lưới mới (mục dưới) → đỏ.
3. Chép + đổi kiểu `luoi.rs` → `luoi_trang.rs`; thay phần vẽ ô bằng phần vẽ ô của `luoi_nghi` hiện tại (nền chọn / hover / vòng duyệt, viền đứt vàng / cam, nhãn góc "Trắng?" / "270°?", tên "HS_001 · tr.3", nút ⤢) — giữ đúng prototype.
4. Ô ở bộ lọc Trắng: viền liền / nhãn góc "B" màu `HH_BO` (`khung_trang.rs` huy hiệu) — chi tiết hình ở phase 07.
5. Chép `phim_tat` + `lam` → `viec_luoi.rs`.
6. Chép `thanh_hoi_cua` (chỉ B / C), giữ nút / màu `nut_hoi`, `NEN_HOI_NGHI_*`.
7. Đổi quy tắc bậc ảnh; chạy test nháy → xanh.
8. Xoá code cũ không còn gọi trong `loc_nghi.rs`; `cargo clippy`.

## Tests First
Mới (đỏ trước):
- 3 test nháy từ phase 01 (`luoi_nghi_trang_retina_khong_xin_lai_anh_khi_ranh`, `luoi_nghi_trang_sau_quyet_dinh_khong_xin_lai_anh_cu`, `luoi_nghi_trang_ranh_khong_ve_lai_lien_tuc`) + `luoi_nghi_xoay_retina_khong_xin_lai_anh_khi_ranh`.
- `luoi_nghi_trang_b_c_chi_chon_enter_ap_va_sang_trang_ke_mac_dinh_trang`.
- `luoi_nghi_xoay_enter_xoay_de_xuat_roi_xac_nhan_c_ve_chieu_goc_r_xoay_tay`.
- `luoi_ctrl_z_va_ctrl_shift_z_hoan_tac_lam_lai_theo_bo_loc`.
- `luoi_mui_ten_home_end_page_chon_va_cuon_toi` (chép ý từ test Tách tương ứng).
- `menu_chuot_phai_luoi_khong_co_index_split_xoa`.
- `luoi_shift_r_xoay_180_trang_chon_ghi_xoay_rieng_file_khong_dang_xem`.

Giữ (sửa gọi API, giữ khẳng định): `scan_tu_chon_…` (phần duyệt), `chon_nhieu_trang_ap_tat_ca_cung_luc_va_hoan_tac_ca_loat`, `bam_dup_…`, `bam_cham_…`, `sua_theo_review::ctrl_z_man_chinh_…`.

## Success Criteria
- Test nháy xanh ở ppp 2 (và ppp 1); toàn bộ `xoa_ghim` test xanh.
- `loc_nghi.rs` không còn `luoi_nghi`, `phim_nghi`, `ap_viec_nghi`, `ap_lenh`, `BuocDuyet`.
- So ảnh chụp `mo-nghi-trang`, `mo-nghi-xoay` trước / sau (harness `chup_xoa_ghim_trang_thai`) không lệch bố cục (chụp chính thức ở phase 07).

## Risk Assessment
| Rủi ro | K × A | Giảm thiểu |
|---|---|---|
| Chép kéo theo kiểu Tách (`PhienPhanTich`, `Nhan`, `BieuTuong`) | Trung × Trung | Quy tắc: `rg "tach_van_ban" XG/gui/luoi_trang.rs XG/gui/viec_luoi.rs` phải rỗng |
| Đổi hành vi phím đang quen (Enter ở Trắng, Space) | Trung × Trung | Test từng phím; ghi bảng phím vào trợ giúp F1 (phase 07) |
| Quy tắc bậc ảnh làm ảnh mờ ở cỡ lớn | Thấp × Thấp | Bậc 1 = 240 px rộng, đủ cho ô ≤ 230 điểm ở ppp 1; cỡ lớn hơn theo bước 7 |
| `ctrl+space`, `Ctrl+Y` đụng phím app | Thấp × Thấp | Grep phím toàn `src/app` trước khi thêm |

Rollback: revert commit phase (03 vẫn chạy với lưới cũ).
