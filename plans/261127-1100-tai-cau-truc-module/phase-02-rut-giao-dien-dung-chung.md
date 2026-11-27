---
phase: 2
title: "Rút giao diện dùng chung"
status: completed
priority: P1
effort: "45m"
dependencies: [1]
parallelWith: [3]
---

# Phase 2 (Đợt 1, agent G): Rút giao diện dùng chung

## Overview
Điền `giao_dien/` bằng các hằng, hàm UI mà ≥2 màn dùng, cắt từ `app/mod.rs` (cũ `gui.rs`) và `chuc_nang/tach_van_ban/gui.rs` (cũ `gui_tach.rs`). Chạy song song với agent C (phase 3).

## Quyền sở hữu file (chỉ được sửa các file này)
- `src/app/mod.rs`
- `src/chuc_nang/tach_van_ban/gui.rs` (chỉ cắt khối liệt kê dưới + khai báo mod)
- `src/chuc_nang/tach_van_ban/gui/{bieu_tuong,khung_hop,hop_cau_hinh,thanh_nguong,thuoc_kho}.rs` (chỉ `git mv`)
- `src/chuc_nang/xoa_ghim/gui/thiet_ke.rs`
- `src/giao_dien/**`, `src/chuc_nang/cau_hinh/gui.rs` (thêm khai báo mod cho file nhận về)

## Bảng việc

| Nguồn | Đích |
|---|---|
| `app/mod.rs`: hằng màu 25–38 và 1242–1246, `HO_FONT_*`, `ChuDam`, `cai_giao_dien` (927–1050) | `giao_dien/chu_de.rs` |
| `app/mod.rs`: `nut`, `nut_mau`, `nut_xoa_trong_o`, `nut_xoa_tai`, `LE_O_CO_NUT_XOA` | `giao_dien/widget.rs` |
| `tach_van_ban/gui.rs`: `chu_dong` | `giao_dien/widget.rs` |
| `app/mod.rs`: `so_nguyen`, `so_thuc`, `thoi_gian_phut_giay`; `tach_van_ban/gui.rs`: `gio_phut_giay` (+ test `gio_phut_giay_theo_mau`) | `giao_dien/dinh_dang.rs` — không gộp 2 hàm nếu định dạng khác nhau |
| `app/mod.rs`: `mo_bang_he_dieu_hanh`; `tach_van_ban/gui.rs`: `chon_thu_muc_nen` | `giao_dien/chon_thu_muc.rs` |
| `tach_van_ban/gui/bieu_tuong.rs`, `khung_hop.rs` | `giao_dien/` (`git mv`) |
| `tach_van_ban/gui/hop_cau_hinh.rs`, `thanh_nguong.rs`, `thuoc_kho.rs` | `chuc_nang/cau_hinh/gui/` (`git mv`) — đây là trạng thái trang Cấu hình |
| `xoa_ghim/gui/thiet_ke.rs`: hằng trùng giá trị với `chu_de.rs` | `pub(crate) use` từ `chu_de`; hằng riêng giữ nguyên |

## Implementation Steps
1. Worktree `refactor/giao-dien` (xem plan.md “Môi trường”).
2. Cắt nguyên văn từng khối sang file đích; **tại chỗ cũ để lại `pub(crate) use crate::giao_dien::<file>::<ten>;`** để mọi người dùng (ở file mình không sở hữu) vẫn biên dịch. Với file `git mv` khỏi `gui_tach/`: trong `tach_van_ban/gui.rs` thay `pub mod bieu_tuong;` bằng `pub(crate) use crate::giao_dien::bieu_tuong;` (tương tự khung_hop, hop_cau_hinh…).
3. Sửa `use` bên trong các file vừa chuyển (`super::` → đường dẫn mới) — được phép vì nay mình sở hữu chúng.
4. `cargo check`; `cargo test --release gio_phut_giay` + test của `tach_van_ban::gui`, `xoa_ghim::gui`.
5. Commit `refactor(giao-dien): rút chủ đề, widget, định dạng, biểu tượng dùng chung`.
6. Báo cáo `reports/from-agent-g-to-lead-giao-dien-report.md`: danh sách re-export tạm đã để lại (lead gỡ ở đợt 3), hằng nào trong thiet_ke.rs đã gộp/giữ.

## Success Criteria
- [ ] `git diff --stat main...HEAD` chỉ chạm file trong danh sách sở hữu.
- [ ] check xanh; test lọc pass; giá trị màu/font không đổi (so nguyên văn).

## Risk Assessment
- `pub(super)` (vd `chu_dong`) → `pub(crate)`.
- Re-export trùng tên với item cục bộ → đổi tên import cục bộ, không đổi tên item công khai.
