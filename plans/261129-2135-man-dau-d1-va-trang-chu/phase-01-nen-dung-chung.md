# Phase 1 — Nền dùng chung: icon SVG, màu nhấn, dấu Sao Mai, Gần đây 10 mục

**Trạng thái: completed (2026-11-29).**

## Overview
Chuẩn bị mọi thứ phase sau cần, chưa đổi giao diện người dùng thấy (trừ việc Gần đây giữ 10 mục / chức năng). Ưu tiên P2, effort 4h.

## Requirements
- Loader SVG dùng chung cho toàn app. Thêm icon mới của prototype.
- Bảng màu nhấn 5 chức năng + xám cho chức năng đang phát triển (nét, nền 16 %, viền 28 %, nét đậm).
- Dấu Sao Mai nhỏ (chữ S + sao) cho thanh đáy.
- `gan_day`: mỗi chức năng giữ ≤ 10 mục gộp thư mục + file. Có hàm lọc cho D1. Trang chủ và menu Tệp tin › Gần đây vẫn 5 dòng.

## Related code files
Sửa:
- `dema4_rs/src/chuc_nang/xoa_ghim/gui/icon_svg.rs` → **chuyển** sang `dema4_rs/src/giao_dien/icon_svg.rs` (`git mv`). Trong `xoa_ghim/gui.rs` (khai báo `mod icon_svg`) thay bằng `pub(crate) use crate::giao_dien::icon_svg;` để các `use super::icon_svg` / `gui::icon_svg` của 11 file Xóa ghim vẫn chạy (`gui.rs`, `chay.rs`, `danh_sach.rs`, `hop.rs`, `khung_trang.rs`, `tab_loc.rs`, `thanh_mini.rs`, `thanh_tren.rs`, `the_cau_hinh.rs`, `ve_vung.rs`, `widget.rs`). Sửa `app/menu.rs:143` dùng `crate::giao_dien::icon_svg`.
- `dema4_rs/src/giao_dien.rs`: thêm `pub(crate) mod icon_svg;`.
- `dema4_rs/src/giao_dien/icon_svg.rs`: thêm khoá mới vào `DS` (macro `ds_icon!`, đầu file); comment đầu file đổi thành "icon dùng chung".
- `dema4_rs/assets/icon_xg/LICENSE.md`: thêm các icon mới vào mục Lucide (ISC).
- `dema4_rs/src/giao_dien/chu_de.rs`: thêm `MauNhan { net, dam }` + hàm `nen_16()` / `vien_28()` (alpha `0x29` / `0x47`) và 6 hằng: Đếm `#0e7490`/`#0b5c71`, Tách `#5b4bc4`/`#45379f`, Mục lục `#15803d`/`#11652f`, Bóc tách `#b45309`/`#8a4006`, Xóa ghim `#1f5fbf`/`#174a96`, đang phát triển `#6b7280`/`#6b7280`. Thêm token chữ / viền của prototype mà D1 và Trang chủ dùng (`#1f2328`, `#6b7280`, `#dcdfe3`, `#e3e6ea`, `#2563eb`, link `#1f5fbf`, nền rê dòng `#eef4fc`, nền dải `#f3f7fe` + chấm `#d6e2f6`, nền đáy `#f7f7f7`). Không đụng `xoa_ghim/gui/thiet_ke.rs`.
- `dema4_rs/src/giao_dien/logo_sao_mai.rs`: thêm `pub fn ve_dau(p, r)` vẽ dấu S + sao từ asset mới. Thêm `kich_dau(cao)`.
- `dema4_rs/src/giao_dien/gan_day.rs`.
Tạo:
- `dema4_rs/assets/icon_xg/{thu_muc,trang,dem,bang,file_xuong,keo,duyet,muc_luc,bang_tinh,noi,boc,chay_net,ten,ngoac,ky,goi,quet,web,dong_ho}.svg`: chép nguyên văn path trong object `L` của `prototype-man-dau.html` (dòng ~293-322), bọc `<svg xmlns viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.25" stroke-linecap="round" stroke-linejoin="round">` như `tab_xoa.svg`. Bỏ `sach`, `may` nếu không dùng (YAGNI: chỉ thêm icon có chỗ dùng; `may` dùng cho mục "Nguồn khác" của Bóc tách thì giữ).
- `dema4_rs/assets/logo-sao-mai-dau.png` (giữ asset riêng: cắt UV từ texture 300 px ra ô 17 px thì mờ): cắt vùng chữ S + sao từ `assets/logo-sao-mai.png` (300×246). Đo toạ độ ở bước làm, ghi vào comment hàm `ve_dau`.

## Implementation steps
1. Viết test (đỏ) cho `gan_day` (mục Tests), rồi sửa:
   - `TOI_DA` (gan_day.rs:10) → tách thành `TOI_DA_CHUC_NANG = 10` (mỗi chức năng, gộp loại) và `TOI_DA_TOM = 5` (Trang chủ, menu Tệp tin › Gần đây). Sửa nơi dùng: `app/mod.rs:476` và `app/menu.rs:302` → `TOI_DA_TOM`. `TOI_DA_LUU = 50` giữ nguyên, sửa comment (5 × 10).
   - `them` (gan_day.rs:140-157): đếm theo `cn` thay vì `(cn, loai)`, giữ ≤ `TOI_DA_CHUC_NANG`.
   - Thay `NhomGan` + `nhom_theo_chuc_nang` (gan_day.rs:166-183) bằng `pub fn dong_cua(ds, mat, cn) -> Vec<DongGan>` (≤ 10, mới nhất trước) và `pub fn loc_loai(dong, ds, Option<Loai>)`. Hàm D1 đếm số thư mục / file để vẽ bộ lọc.
   - Cập nhật comment đầu file (gan_day.rs:1-3).
2. Chuyển `icon_svg.rs`, thêm khoá mới, chạy test sẵn có của module (`moi_icon_la_svg_va_khoa_khong_trung`, `moi_icon_doc_duoc_bang_bo_doc_svg`). Hai test này tự phủ icon mới.
3. Thêm `MauNhan` + token vào `chu_de.rs` (chỉ hằng + 2 hàm thuần).
4. Tạo `logo-sao-mai-dau.png`, thêm `ve_dau`.
5. `lich_su_mo.rs` tạm sửa để vẫn biên dịch với `dong_cua` (vẽ danh sách gộp, không còn nhóm). Phase 2 viết lại hẳn.

## Tests (viết trước)
- `gan_day.rs`:
  - `them_giu_5_moi_nhat_gop_trung_dua_len_dau` (gan_day.rs:324) **sẽ đỏ**, vì đang assert Tách giữ đúng 5. Đổi tên thành `them_giu_10_moi_nhat_gop_trung_dua_len_dau`: thêm 11 mục Tách → còn 10 (`/a/10` … `/a/1`). Các assert gộp trùng, hoa / thường trên Windows, khác chức năng giữ nguyên ý, đổi số 5 → 10 và 6 → 11.
  - `them_giu_10_moi_nhat_moi_chuc_nang_gop_thu_muc_va_file` (thay `them_giu_5_thu_muc_va_5_file_rieng_cho_tung_chuc_nang`, gan_day.rs:341): 7 thư mục + 6 file Xóa ghim → còn 10 mới nhất, chức năng khác không bị cắt.
  - `file_cu_5_thu_muc_5_file_doc_du_khong_mat`: JSON kiểu 2.8.1 (5 + 5 Xóa ghim + 5 Đếm) → `doc` đủ 15 mục. `them` 1 mục mới → Xóa ghim còn 10.
  - `dong_cua_loc_theo_chuc_nang_va_loai` (thay test gan_day.rs:355): đúng thứ tự, ≤ 10, cờ `mat` đúng chỉ số, lọc `Some(Loai::File)`.
  - Giữ nguyên `muc_chuc_nang_la_cua_ban_moi_bi_bo_qua_khi_doc_va_giu_nguyen_khi_ghi`.
- `chu_de.rs`: `mau_nhan_nen_16_va_vien_28_dung_alpha`.
- `icon_svg.rs`: test sẵn có. Thêm assert khoá `chay_net` khác `chay`.

## Success criteria
- [x] `cargo test --release -- giao_dien::gan_day giao_dien::icon_svg giao_dien::chu_de` xanh. Toàn bộ `cargo test --release` xanh ở cuối phase. Toàn bộ test Xóa ghim vẫn biên dịch (không đổi import).
- [x] Trang chủ và menu Tệp tin › Gần đây vẫn 5 dòng (test `khoi_gan_day_bam_dong_xoa_chon_lai`, trang_chu.rs:534, xanh).

## Risks
- **Nét icon nhỏ:** SVG cố định `stroke-width="1.25"`, prototype vẽ icon 14–16 px với nét 1,4–1,6, nên icon nhỏ sẽ mảnh hơn ảnh. Thêm tham số `net: Option<f32>` cho `svg_mau` / `anh` (thay chuỗi `stroke-width="1.25"` khi có) và dùng 1,5 cho icon ≤ 16 px. Thêm assert vào `to_mau_thay_currentcolor_hoac_mau_co_dinh`.
- **Hạ phiên bản** về 2.8.1: bản cũ đọc ≤ 50 mục, lần ghi đầu cắt về 5 + 5 / chức năng. Chỉ mất mục cũ, không hỏng file. Ghi vào README phần nâng cấp (phase 6). Khả năng thấp × ảnh hưởng thấp.
- **Trùng khoá icon** làm sai hình nút Chạy của Xóa ghim. Đã tránh bằng `chay_net`; test khoá không trùng bắt được.
- Chuyển module làm đổi đường dẫn private. `pub(crate) use` giữ tương thích. Rollback: `git revert` commit phase này (không có dữ liệu người dùng bị đổi).

## Ghi chú thực hiện / lệch so với kế hoạch
- Thêm `svg_mau_net` / `anh_net` / `ve_net` (nét tuỳ chọn) thay vì đổi chữ ký `svg_mau` / `anh` / `ve`: 11 file Xóa ghim không phải sửa. URI ảnh đã đệm có thêm phần nét.
- `lich_su_mo.rs` vẽ một danh sách gộp (không còn tiêu đề nhóm "Thư mục" / "File"); phase 2 viết lại.
- `loc_loai`, `dem_loai` (gan_day), `ve_net`, `kich_dau`, `ve_dau`, `MauNhan` + token `MD_*` / `NHAN_*` chưa có chỗ dùng nên gắn `#[allow(dead_code)]`. **Phase 2/3 phải gỡ `allow` khi dùng** (grep `allow(dead_code)` trong `giao_dien/{chu_de,gan_day,icon_svg,logo_sao_mai}.rs`).
- Token đặt tên `MD_*` (chữ, viền, nền) và `NHAN_*` (6 màu nhấn) trong `chu_de.rs`.
- Icon thêm: 19 icon của prototype (`chay_net` thay `chay`) + `may` (cho "Nguồn khác" của Bóc tách); bỏ `sach`. `LICENSE.md` đã bổ sung. `quet` vẽ theo quy ước Lucide (không phải icon Lucide gốc).
- Dấu Sao Mai: vùng cắt (60,0)-(245,155) của `logo-sao-mai.png`, thu về 76×64 (`logo-sao-mai-dau.png`); `ve_dau(p, r)` + `kich_dau(cao)`.
- Test mới: `them_giu_10_moi_nhat_gop_trung_dua_len_dau`, `them_giu_10_moi_nhat_moi_chuc_nang_gop_thu_muc_va_file`, `file_cu_5_thu_muc_5_file_doc_du_khong_mat`, `dong_cua_loc_theo_chuc_nang_va_loai`, `mau_nhan_nen_16_va_vien_28_dung_alpha`, `nut_chay_net_khac_nut_chay_dac`, `dau_sao_mai_giu_ti_le_anh`; mở rộng `to_mau_thay_currentcolor_hoac_mau_co_dinh`.
