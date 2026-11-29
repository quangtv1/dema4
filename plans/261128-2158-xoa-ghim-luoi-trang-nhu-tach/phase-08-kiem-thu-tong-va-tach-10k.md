---
phase: 8
title: "Kiểm thử tổng + Tách 10k trùng byte + tải"
status: pending
priority: P1
dependencies: [7]
---

# Phase 08 — Kiểm thử tổng, Tách 10k trùng byte, tải

## Overview
Không viết tính năng. Chạy toàn bộ cửa kiểm chất lượng, so byte kết quả tải 10k của Tách (và Xóa ghim xuất) với mốc, kiểm tay trên máy Retina.

## Requirements
- `cargo test` (debug) toàn crate xanh; `cargo clippy` không cảnh báo mới (so `$S/clippy.txt` mốc nếu có).
- Test Tách: `cargo test tach_van_ban` xanh, số test bằng trước (`TA/gui/tests.rs`, `TA/gui/phong_to.rs` mod tests, `TA/loi/*`).
- `git diff d64d7ae..HEAD --stat -- dema4_rs/src/chuc_nang/tach_van_ban dema4_rs/src/giao_dien dema4_rs/src/chung` **rỗng** (mốc = commit chốt kế hoạch, không phải `main` — nhánh đã có commit khác sửa các thư mục này trước kế hoạch). `src/kiem_thu_tai.rs`: diff chỉ trong `xoa_ghim_quet`.
- Tải 10k: `$S/moc_10k.sh tich $S/tai/moc_10k_luoi_trang` (tham số 1 = **tên** worktree dưới `$S/wt/`, không phải đường dẫn); rồi `cmp $S/tai/moc_10k/tach.tsv $S/tai/moc_10k_luoi_trang/tach.tsv` và `cmp …/xoa_ghim.tsv` — cả hai trùng byte (Xóa ghim xuất không đổi khi không có nhãn B). So `*_tong.txt`: thời gian lệch ≤ 10 %, `loi`, `panic` bằng mốc.
- Tuỳ chọn (không so byte): `kiem_thu_tai::xoa_ghim_quet` với kho mẫu nhỏ — lượt 2 `da_quet == tong_trang`, kho Tách không đổi.
- Kiểm tay (macOS Retina): mở thư mục ≥ 30 trang Nghi trắng, để yên 10 s và duyệt 5 trang — không nháy (ở cỡ mặc định **và** cỡ lớn nhất, cửa sổ toàn màn); B / C ở Gốc|Đích; Scan 2 lần; hỏi; dừng ở ~30 % rồi kiểm file chưa tới vẫn còn Nghi cũ và Thực hiện bị chặn; B ở file đã ghi đè bị chặn.
- Chạy test `#[ignore]` `gan_c_ca_loat_2000_file_mot_lan_day` (phase 03) bản release: < 1 s.

## Related Code Files
- Không sửa code. Ghi báo cáo vào `plans/261128-2158-xoa-ghim-luoi-trang-nhu-tach/reports/`.

## Implementation Steps
1. `cd $S/wt/tich/dema4_rs && cargo test 2>&1 | tail` ; `cargo clippy --all-targets`.
2. Chạy `moc_10k.sh` (≈ 27 phút: Xóa ghim 296 s + Tách 1 291 s theo `$S/tai/moc_10k/nhat_ky.txt`), `cmp` 2 file tsv.
3. Kiểm tay, ghi kết quả.
4. Cập nhật `docs/` nếu repo có tài liệu chức năng Xóa ghim (phím, Scan hướng) — chỉ khi file tồn tại.

## Tests First
Phase kiểm thử: "test trước" = mốc. Đã kiểm: `$S/tai/moc_10k/nhat_ky.txt` **không** ghi commit (chỉ giờ chạy) → không chứng minh được mốc tạo từ commit nào. Trước phase 01 (hoặc song song, máy rảnh): tạo worktree tạm ở `d64d7ae`, chạy `moc_10k.sh <tên> $S/tai/moc_10k_d64d7ae`, ghi `git rev-parse HEAD` vào `nhat_ky.txt`; so với mốc đó. Nếu bỏ qua bước này, lệch byte không phân biệt được do kế hoạch hay do commit trước.

## Success Criteria
- Mọi lệnh trên xanh; `cmp` không in gì; báo cáo có bảng thời gian mới / mốc.

## Risk Assessment
| Rủi ro | K × A | Giảm thiểu |
|---|---|---|
| Lệch byte Tách do sửa nhầm `chung/` hay `giao_dien/` | Thấp × Cao | Kế hoạch cấm sửa `TA/`, `GD/`; nếu lệch: `git diff` thư mục chung, bisect theo commit phase |
| Lệch `xoa_ghim.tsv` do `lo.rs` / mã cấu hình | Thấp × Cao | `ma_cau_hinh` không đổi khi không có B (`xuat.rs:238-242`); bisect |
| Máy bận làm thời gian lệch > 10 % | Trung × Thấp | Chạy lại lúc rảnh; byte mới là tiêu chí cứng |

Rollback: không áp dụng (không sửa code); lỗi → quay lại phase gây lệch.
