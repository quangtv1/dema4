---
phase: 7
title: "Dọn loc_nghi.rs, giao diện theo prototype, chụp trạng thái"
status: completed
priority: P2
dependencies: [4, 5, 6]
---

# Phase 07 — Dọn dẹp + giao diện prototype + chụp

## Overview
Xoá `XG/gui/loc_nghi.rs` (phần còn lại chuyển đúng chỗ), chỉnh lưới / tab lọc / thanh hỏi / phóng to / hộp hỏi cho khớp prototype `plans/261126-0727-prototype-man-xoa-ghim/prototype-xoa-ghim.html` (`#mo-nghi-trang`, `#mo-nghi-xoay`, `#mo-nghi-xoay-to`), chụp bằng harness và so với ảnh prototype.

## Requirements
- `loc_nghi.rs` không còn: `BamDup`/`MucBam` → `XG/gui/luoi_trang.rs` (dùng cả ở `khung_trang.rs` cột thu nhỏ / trang Gốc); `rect_nut_to`, `ve_nut_to` → `luoi_trang.rs`; `hop_ai_layout` (`loc_nghi.rs:781-838`) → `XG/gui/scan_huong.rs` hoặc `the_cau_hinh.rs` theo nơi gọi; hằng màu dùng chung → `thiet_ke.rs` nếu ≥ 2 file dùng.
- Lưới Trắng: cùng ô `.nxTile` như Nghi; nhãn góc "B" nền `HH_BO` (huy hiệu cột thu nhỏ), viền liền xám nhạt (không đứt — không phải "nghi"). Không có trạng thái prototype riêng → ghi chú lệch trong báo cáo.
- Hộp hỏi "Scan hướng lại từ đầu?" theo `hop.rs` (khung, tiêu đề, nút chân).
- Trợ giúp F1: bảng phím lưới (B / C / R / Shift+R / Enter / Space / Ctrl+Z / Ctrl+Shift+Z / Ctrl+A / Esc / + −) và B / C ở Gốc|Đích.
- Harness chụp: `src/app/tests/chup.rs:127-170` thêm trạng thái `mo-trang` (bộ lọc Trắng có ≥ 3 trang B) và `mo-hoi-scan` (hộp hỏi); `XG/gui/tests.rs` `chup::dat` (`:2809-2850`) thêm 2 nhánh; mảng `ds` đổi `16` → `18`.

## Related Code Files
- Delete: `XG/gui/loc_nghi.rs`.
- Modify: `XG/gui.rs` (mod), `XG/gui/luoi_trang.rs`, `XG/gui/scan_huong.rs`, `XG/gui/khung_trang.rs` (import BamDup), `XG/gui/phong_to.rs` (import), `XG/gui/thiet_ke.rs` (hằng chung nếu cần), `XG/gui/tests.rs` (`chup::dat`, import), `dema4_rs/src/app/tests/chup.rs`.

## Implementation Steps
1. Test trước (mục dưới).
2. Chuyển phần còn lại, xoá `loc_nghi.rs`; `cargo clippy -- -D warnings` (theo cấu hình repo).
3. Chụp: `DEMA4_MAU_XG=$S/mau_xg DEMA4_ANH=<ra> DEMA4_TRANG_THAI=mo-nghi-trang,mo-nghi-xoay,mo-nghi-xoay-to,mo-trang,mo-hoi-scan cargo test --release -- --ignored chup_xoa_ghim_trang_thai`; so ảnh với ảnh prototype cùng hash (cách so như các lần trước — `plans/reports/doi-chieu-261128-1520-gui-xoa-ghim-voi-prototype-report.md`).
4. Sửa lệch hình đến khi chỉ còn lệch đã ghi chú.

## Tests First
- `loc_nghi_rs_da_xoa_khong_con_tham_chieu` — không cần test code: kiểm bằng `rg "loc_nghi" dema4_rs/src` rỗng (bước kiểm, ghi vào báo cáo).
- `chup_co_trang_thai_mo_trang_va_mo_hoi_scan` — test thường (không ignore) gọi `chup::dat(man, ctx, "mo-trang")` / `"mo-hoi-scan"` trên màn mẫu và khẳng định `loc == Trang`, hộp hỏi đang mở (đỏ trước khi thêm nhánh).
- `tro_giup_f1_co_phim_luoi_va_b_c_tat_ca` — mở F1, `get_by_label_contains("B")`, "Ctrl+Shift+Z".
- Giữ: mọi test đã xanh ở 01–06.

## Success Criteria
- [x] `loc_nghi.rs` không còn; clippy sạch; ảnh chụp 3 trạng thái prototype khớp (bố cục, màu, chữ) — lệch còn lại liệt kê dưới đây.

## Risk Assessment
| Rủi ro | K × A | Giảm thiểu |
|---|---|---|
| Chụp cần GPU / thư mục mẫu, chạy lâu | Trung × Thấp | Chỉ chạy các hash cần (`DEMA4_TRANG_THAI`) |
| Di chuyển BamDup làm gãy bấm đúp cột thu nhỏ / trang Gốc | Thấp × Trung | Test `bam_dup_…`, `bam_cham_…` giữ nguyên |
| Trắng không có mẫu prototype → người dùng muốn khác | Trung × Thấp | Ảnh `mo-trang` gửi người dùng duyệt |

Rollback: revert commit (thuần di chuyển + hình).

## Ghi chú hoàn thành / lệch
- `loc_nghi.rs` đã xoá: `BamDup` / `MucBam` / `LocNghi` + dữ liệu + ảnh nhỏ → `luoi_trang.rs`; tab lọc + tiêu đề cỡ ảnh → `tab_loc.rs` (mới); `hop_ai_layout` → `scan_huong.rs`; `XANH_XONG`, `HH_BO` → `thiet_ke.rs` (dùng ≥ 2 file). Trường `ManXoaGhim::loc_nghi` giữ tên (chỉ mô-đun bị xoá), nên `rg "loc_nghi"` còn khớp tên trường / test.
- Hàm duyệt cũ `QuyetDinh`, `ap_quyet_dinh`, `TrangNghi`, `liet_ke_nghi` (`loi/quet.rs`, chỉ test) xoá cùng phần test chỉ kiểm chúng; `gan_nhan` / `xac_nhan_xoay` / `ve_nhu_cu` giữ làm hàm dựng dữ liệu cho test `phan_nhom`.
- `loi.rs`: bỏ `#[allow(dead_code)]` của `bang_nhan`; các mục chỉ test dùng (`tu_du_lieu`, `dem`, `dem_file`, `buoc_ke`, `viec_enter_xoay`, `EnterXoay`, `da_chinh`, `theo_loc`) đánh `#[cfg(test)]`. `o_so_chung` (widget.rs) không còn dùng → xoá.
- Lưới Trắng: nhãn góc "B" nền `HH_BO`, viền liền xám nhạt (`VIEN`); prototype không có trạng thái Trắng riêng → ảnh `mo-trang` gửi người dùng duyệt.
- Chụp: thêm `mo-trang`, `mo-hoi-scan` (mảng `ds` 18); ảnh ở `$S/ss/phase07/app/`.
- Test mới: `chup_co_trang_thai_mo_trang_va_mo_hoi_scan`, `tro_giup_f1_co_phim_luoi_va_b_c_tat_ca`; F1 thêm dòng "B · C (Gốc | Đích)" và "Lưới Trắng · Nghi".
