---
phase: 4
title: "Hoàn thiện từng chức năng"
status: completed
priority: P2
effort: "60-90m (song song)"
dependencies: [2, 3]
---

# Phase 4 (Đợt 2, 5 agent song song): Hoàn thiện từng chức năng

## Overview
Bắt đầu sau khi lead đã gộp G và C vào `main` (check + test đủ xanh). Mỗi agent sở hữu **một cây** và làm 3 việc trong cây đó:
1. Đổi mọi `use crate::<bí danh cũ>::…` sang đường dẫn mới (`crate::chung::…`, `crate::giao_dien::…`, `crate::chuc_nang::<chính mình>::…`).
2. Chia file > 1000 dòng theo trách nhiệm (khối `impl` chia được sang nhiều file con; hàm dùng chéo → `pub(super)`; giữ đường dẫn công khai bằng `pub(crate) use` ở file cha).
3. Sửa clippy trong cây: `--fix` an toàn + chỗ đơn giản; `too_many_arguments` của hàm vẽ UI → `#[allow]` tại hàm.

## Gói việc và quyền sở hữu

| Agent | Cây sở hữu | Việc chính |
|---|---|---|
| **P1** app + Đếm A4 | `src/app/**`, `src/chuc_nang/dem_a4/**`, `src/dong_lenh.rs`, `src/main.rs` **chỉ phần CLI** | Chia `app/mod.rs`: vỏ (1–926) giữ ở `app/` → `mod.rs` + `dai_tieu_de.rs` + `wgpu.rs` + `viec_nen.rs`; phần `UngDung` (1051–3705) → `chuc_nang/dem_a4/gui/{trang_thai,bang,loc,chay,ve,tests}.rs`. Rút CLI khỏi `main.rs` → `dong_lenh.rs` (để nguyên khối bí danh + `mod` cho lead). |
| **P2** Tách văn bản | `src/chuc_nang/tach_van_ban/**` | Chia `gui.rs` (~3200): `trang_thai.rs` (ManTach, Viec, NAC_ANH, Default) · `luoi.rs` (ChuotLuoi, chuot_luoi, menu_phai) · `thanh_loc.rs` (tab_loc, nut_thu_phong, nut_xoay) · `ve.rs`/`xu_ly_viec.rs` (impl 397–2205 theo vùng màn) · `tests.rs`. Phần còn lại `loi/kho.rs` nếu > 800. |
| **P3** Xóa ghim | `src/chuc_nang/xoa_ghim/**` | Đổi `use` (nặng nhất: 32 chỗ tach_vb, 16 gui, 9 gui_tach); clippy 6 chỗ ở `loi/xu_ly.rs` (`chunks_exact` → chạy lại `tests_muc_xoa`). Không file nào cần chia. |
| **P4** Bóc tách + Mục lục | `src/chuc_nang/boc_tach/**`, `src/chuc_nang/muc_luc/**` | Đổi `use`; gỡ phụ thuộc chéo boc_tach → muc_luc (5 chỗ) và boc_tach → tach_van_ban::gui (40 chỗ): phần thật sự dùng chung ghi vào báo cáo để lead đưa xuống `giao_dien`/`chung`, phần còn lại ghi ngoại lệ. Chia `boc_tach/gui/ket_qua.rs` (1173). |
| **P5** Cấu hình + lớp chung | `src/chuc_nang/cau_hinh/**`, `src/chung/**`, `src/giao_dien/**` | Đổi `use`; chia `cau_hinh/gui/hop_cau_hinh.rs` (1099) thành 1 file con / chức năng; `chung/license.rs` (980) chỉ chia nếu ranh giới rõ. |

**Cấm:** sửa file ngoài cây; đổi tên/tầm nhìn item công khai mà cây khác đang dùng (nếu buộc phải, ghi báo cáo). Không đụng khối bí danh trong `main.rs`.

## Implementation Steps (mỗi agent)
1. Worktree `refactor/<p1-app|p2-tach-van-ban|p3-xoa-ghim|p4-boc-tach-muc-luc|p5-cau-hinh-chung>` từ `main` sau gộp đợt 1.
2. Đổi `use` → check. Chia từng file, mỗi file 1 commit → check + test lọc module mình.
3. Clippy: `cargo clippy --release 2>&1 | grep <đường dẫn cây>` chỉ sửa cảnh báo trong cây.
4. Commit `refactor(<ten>): …`. Báo cáo `reports/from-agent-<px>-to-lead-<ten>-report.md` kết thúc bằng:
   `Status: DONE | DONE_WITH_CONCERNS | BLOCKED` · Summary · việc cần lead làm (file ngoài cây).

## Gộp (lead)
Thứ tự: P5 → P3 → P4 → P2 → P1 (P1 cuối vì chạm `main.rs`). Mỗi lần: kiểm `git diff --stat main...<nhánh>` chỉ trong cây → merge → check + test đủ. Xung đột → nhánh sau rebase lên `main`.

## Success Criteria
- [ ] Trong mỗi cây: không còn `crate::(gui|gui_tach|gui_xoa_ghim|gui_boc_tach|gui_muc_luc|gui_cau_hinh|gui_phien|tach_vb|xoa_ghim|boc_tach|muc_luc|dem_pdf|…)::` đường dẫn cũ.
- [ ] Không file > 1200 dòng trong cây.
- [ ] Sau gộp đủ 5 nhánh: test đủ pass = mốc; app mở 7 màn.

## Risk Assessment
- Máy chậm khi 5 bản release cùng chạy → chạy 2 nhóm (P1‖P2‖P3 rồi P4‖P5).
- P2 và P1 tốn nhất (chia ~3000 dòng mỗi bên) → có thể dừng giữa chừng; mỗi file chia là commit độc lập, phần chưa xong để lại cho lần sau.
