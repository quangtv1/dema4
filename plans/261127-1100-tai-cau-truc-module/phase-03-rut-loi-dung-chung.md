---
phase: 3
title: "Rút lõi dùng chung"
status: completed
priority: P1
effort: "45m"
dependencies: [1]
parallelWith: [2]
---

# Phase 3 (Đợt 1, agent C): Rút lõi dùng chung

## Overview
Điền `chung/` bằng phần lõi mà Xóa ghim, Bóc tách, phiên làm việc đang mượn của `tach_van_ban/loi`. Chạy song song với agent G.

## Quyền sở hữu file
- `src/chuc_nang/tach_van_ban/loi.rs`, `src/chuc_nang/tach_van_ban/loi/**`
- `src/chung/**` (trừ những file chuyển nguyên ở đợt 0 — được sửa `use` bên trong nếu cần, không đổi logic)

## Bảng việc (dựa trên grep thực tế những gì module khác gọi)

| Nguồn (`tach_van_ban/loi/…`) | Đích | Người dùng ngoài |
|---|---|---|
| `cat_pdf.rs` (`hash_anh_trang`, `ghep_trang`) | `chung/pdf/cat.rs` (nguyên file) | xoa_ghim |
| `anh.rs` (`Anh`) | `chung/pdf/anh.rs` (nguyên file) | xoa_ghim |
| `cache_trang.rs` (`TrangCache`, `van_tay_file`) | `chung/pdf/cache_trang.rs` (nguyên file) | xoa_ghim |
| `phan_tich.rs::render_rgb` | `chung/pdf/render.rs` (chỉ hàm render) | xoa_ghim |
| `kho.rs` phần chung: `Kho`, `Id`, `chung`, `khoa_duong_dan`, `giu_khoa_that`, `giu_khoa_ung_dung` | `chung/kho.rs`; phần riêng tách văn bản ở lại | xoa_ghim, phien_lam_viec, main |
| `du_lieu_an.rs`, `moc_sua.rs` | `chung/` (nguyên file) | xoa_ghim, boc_tach |
| `phien.rs::duyet_pdf_theo_cay`, `so_ten_tu_nhien` | `chung/duyet_thu_muc.rs` | xoa_ghim |
| `tach.rs::nam_trong`, `thu_muc_ra_hau_to` | `chung/duong_dan.rs` | xoa_ghim |
| `tach.rs::tests` (helper test, xoa_ghim dùng 12 lần) | `chung/thu_nghiem.rs` (`#[cfg(test)]`) | xoa_ghim tests |

## Implementation Steps
1. Worktree `refactor/loi-chung`.
2. Chuyển nguyên file trước (cat_pdf, anh, cache_trang, du_lieu_an, moc_sua). Trong `loi.rs` thay `pub mod anh;` bằng `pub(crate) use crate::chung::pdf::anh;` để `crate::tach_vb::anh::…` vẫn chạy.
3. Rút hàm lẻ; tại chỗ cũ `pub(crate) use crate::chung::…::<ten>;`.
4. Tách `kho.rs` (1206 dòng): đọc hết, liệt kê item → chung / riêng. **Ranh giới mơ hồ → chuyển nguyên `kho.rs` sang `chung/kho.rs`** và re-export, không tách. Không sửa thân hàm, không đổi hằng phiên bản / tên file lưu.
5. `grep -rln egui src/chung` phải rỗng.
6. `cargo check`; `cargo test --release kho` + `phien_lam_viec` + `xoa_ghim` + `tach`.
7. Commit (a) chuyển nguyên file, (b) tách kho + hàm lẻ.
8. Báo cáo `reports/from-agent-c-to-lead-loi-chung-report.md`: re-export tạm, quyết định tách/không tách kho, item nào đổi tầm nhìn.

## Success Criteria
- [ ] Diff chỉ trong file sở hữu.
- [ ] check xanh; test lọc pass; không đổi định dạng lưu (diff không chạm hằng phiên bản, tên file, serde).

## Risk Assessment
- Tách kho là bước rủi ro nhất (khoá ứng dụng chạy 1 bản) → ưu tiên chuyển nguyên.
- Helper `#[cfg(test)]` dùng xuyên module → `pub(crate)`.
