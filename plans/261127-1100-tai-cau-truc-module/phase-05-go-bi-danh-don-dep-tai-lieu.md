---
phase: 5
title: "Gỡ bí danh, dọn dẹp, tài liệu"
status: completed
priority: P2
effort: "30m"
dependencies: [4]
---

# Phase 5 (Đợt 3, lead): Gỡ bí danh, dọn dẹp, tài liệu

## Overview
Lead làm tuần tự trên `main` sau khi gộp đủ 5 nhánh. Xoá mọi đường dẫn tạm, lộ code thừa, chốt tài liệu.

## Implementation Steps
1. Xoá khối bí danh tạm trong `main.rs` → `cargo check`; mỗi lỗi là 1 chỗ còn dùng đường dẫn cũ → sửa sang đường dẫn mới.
2. Xoá các `pub(crate) use` re-export tạm mà agent G, C, P* đã liệt kê trong báo cáo (giữ lại re-export nào là API có chủ đích của module cha, vd `chuc_nang/dem_a4/gui.rs` re-export `UngDung`).
3. Xử lý mục “việc cần lead” trong 7 báo cáo agent (đưa phần dùng chung boc_tach ↔ muc_luc / tach_van_ban xuống `giao_dien`/`chung`, hoặc ghi ngoại lệ vào `docs/code-standards.md`).
4. Bỏ `#[allow(dead_code)]` cấp module trong `main.rs`. Mỗi cảnh báo: không dùng → xoá; dùng theo plan pending (`261027-1736`, `261125-1750`) → `#[allow]` sát item kèm lý do; không chắc → liệt kê, hỏi user.
5. Clippy còn lại toàn crate → mục tiêu ≤ số `#[allow]` có chủ đích.
6. Kiểm acceptance trong `plan.md` bằng lệnh grep; đo lại số dòng file.
7. Sửa tham chiếu ngoài `src/`: `dema4_rs/scripts/tong-hop-nguong.py:11` (`src/tach_vb/thong_ke_nguong.rs` → `src/chuc_nang/tach_van_ban/loi/thong_ke_nguong.rs`), docs, README nếu có.
8. Viết `docs/system-architecture.md` (cây, quy tắc phụ thuộc, “thêm chức năng mới cần làm gì”); cập nhật `docs/code-standards.md`.
9. Bảng “đường dẫn cũ → mới” ở `reports/doi-duong-dan-tai-cau-truc-report.md`; thêm 1 dòng trỏ tới nó ở 2 plan pending.
10. Test đủ + build release + mở 7 màn + mở thư mục có dữ liệu làm dở của 2.7.0.
11. Commit `refactor: gỡ đường dẫn tạm, dọn code thừa` và `docs: kiến trúc module và quy tắc đặt tên`. `git worktree prune`, xoá nhánh `refactor/*` đã gộp. Không push/tag trừ khi user yêu cầu.

## Success Criteria
- [ ] Toàn bộ Acceptance trong `plan.md` đạt.
- [ ] Không còn bí danh tạm, không còn `allow(dead_code)` cấp module.
- [ ] Tài liệu khớp cây thực tế.

## Risk Assessment
- Xoá code “thừa” mà plan pending định dùng → luôn kiểm 2 plan đó trước, hỏi khi nghi ngờ.
- Phát hành bản mới sau tái cấu trúc chỉ khi user yêu cầu; nên chạy CI Windows trước khi tag.
