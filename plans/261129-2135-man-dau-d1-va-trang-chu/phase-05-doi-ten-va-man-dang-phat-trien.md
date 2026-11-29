# Phase 5 — Đổi tên + màn đang phát triển D1

**Trạng thái: completed (2026-11-29).** Ba màn đang phát triển dùng `man_dau::ve` (`DOI_TEN` / `KY_SO` / `AIP`); đã xoá `KY`, `CHUAN_TEN`, `AIP`, `dang_phat_trien`, `nhan_dang_phat_trien`, trường `kho` và dãy A0–A7 khỏi `gioi_thieu.rs` (còn `MUC_LUC`, `BOC_TACH` cho trạng thái trung gian), bỏ `allow(dead_code)` của `mod man_dau`.

## Overview
Tên ô Trang chủ và menu đã đổi ở phase 3 (dựng từ `CAC_O`). Phase này đổi tên ở các chỗ còn lại (tiêu đề cửa sổ, nút "Quay lại" Cấu hình, màn đang phát triển) và cho ba màn đang phát triển (Đổi tên, Ký số, Đóng gói AIP) dùng D1. Dọn phần "đang phát triển" cũ. Ưu tiên P2, effort 2h.

## Requirements
- "Chuẩn hoá tên" → **Đổi tên (Bàn giao)**; "Ký văn bản" → **Ký số**; "Scan tài liệu" → **Scan Canon**; "Nghiệm thu DA" → **Nhaplieu.com**. Tóm tắt, mô tả, các bước viết lại theo prototype (`O_TC`, `CN` trong HTML; bảng "Chữ từng chức năng").
- Màn đang phát triển = `man_dau::ve(ui, &DOI_TEN | &KY_SO | &AIP)`: icon `ten` / `ky` / `goi`, nhãn "ĐANG PHÁT TRIỂN", Đầu vào tắt, Cách làm mờ, ô ghi chú có link sang 2 chức năng đang phát triển còn lại + "Bóc tách dữ liệu" (→ `ViecChung::MoChucNang`).
- Menu Chức năng: tên lấy từ `CAC_O` (phase 3 đã dựng menu từ thứ tự ô), nên đổi tên ở `CAC_O` là menu tự đổi. Icon giữ nguyên.

## Related code files (liệt kê đủ chỗ có chữ cũ, grep ngày 2026-11-29)
Sửa:
- `dema4_rs/src/app/menu.rs`: không còn chữ cứng tên chức năng sau phase 3. Chỉ kiểm bằng grep.
- `dema4_rs/src/app/mod.rs`:
  - `71-72` (`ten_ngan`).
  - `84-85` (`tieu_de`): "Đổi tên (Bàn giao) — Giải pháp số Sao Mai", "Ký số (Giải pháp số Sao Mai)". Riêng Đổi tên dùng gạch ngang thay cặp ngoặc thứ hai, để không thành hai cặp ngoặc liền nhau.
  - `524-533`: màn đang phát triển gọi `man_dau::ve` trên `ui` gốc, bỏ `CentralPanel`.
- `dema4_rs/src/app/trang_chu.rs`: tên ô đã đổi ở phase 3. Chỉ kiểm bằng grep.
- `dema4_rs/src/giao_dien/gioi_thieu.rs`: xoá `KY` (86-97), `CHUAN_TEN` (112-123), `AIP` (125-136), trường `dang_phat_trien`, `nhan_dang_phat_trien` (267-274) và nhánh làm mờ trong `ve_than` (201-219). Lúc này chỉ còn `MUC_LUC`, `BOC_TACH`.
- `dema4_rs/src/giao_dien/logo_chuc_nang.rs`: comment đầu file (1-5) đổi tên. Xoá `Logo::Scan`, `Logo::NghiemThu` (enum 10-21, nhánh 169-190) vì không còn chỗ dùng (ô Trang chủ đã dùng SVG `quet` / `web`).
- `dema4_rs/src/giao_dien/bieu_tuong.rs:20`: comment.
- `dema4_rs/src/giao_dien/man_dau.rs`: thêm chữ cho `DOI_TEN`, `KY_SO`, `AIP`.
Tài liệu (phase 6): `README.md:10`, `docs/huong-dan/tao-huong-dan.js` (grep thấy chữ cũ).

## Implementation steps
1. Sửa test trước (tên mới + test màn đang phát triển). Thấy đỏ.
2. Đổi chữ, nối `man_dau` cho 3 màn, dọn `gioi_thieu.rs` / `logo_chuc_nang.rs`.
3. `grep -rn -e "Chuẩn hoá tên" -e "Ký văn bản" -e "Scan tài liệu" -e "Nghiệm thu DA" dema4_rs/src` → rỗng.

## Tests
- `man_dau.rs` `man_dang_phat_trien_nut_tat_va_link_chuc_nang`: `DOI_TEN` có "ĐANG PHÁT TRIỂN" (label), nút "Chọn thư mục" tắt. Bấm link "Ký số" → `lay_viec == Some(MoChucNang(Ky))`.
- `app/tests.rs` `menu_chuc_nang_doi_man_va_f1_mo_huong_dan` (tên mới từ phase 3): màn Ký số giờ là D1. Phải vẫn tìm thấy "Chức năng đang phát triển" (giữ chuỗi này trong ô ghi chú để `get_by_label_contains` ở dòng 232 chạy). F1 → tab Đếm như cũ.
- `app/tests.rs` `thanh_day_trang_chu_ve_trang_chu_tu_man_dau` (phase 4): chạy lại với màn Ký số mới (D1 có thanh đáy).
- Không còn test nào đỏ vì đổi tên ở phase này: tên ô / menu đã đổi ở phase 3.

## Success criteria
- Grep chữ cũ trong `dema4_rs/src` rỗng. `cargo build --release` không có cảnh báo dead code mới. Test xanh.

## Risks
- Sót chỗ có chữ cũ trong tài liệu: phase 6 grep cả `README.md`, `docs/`. Thấp.
- Xoá biến thể `Logo` gây lỗi biên dịch ở nơi chưa thấy: compiler báo. Thấp.
- Rollback: revert commit (chỉ đổi chữ + gọi widget).

## Ghi chú thực hiện (phần đổi tên đã làm)
- Chữ mới: Đổi tên (Bàn giao), Ký số, Scan Canon, Nhaplieu.com ở `app/mod.rs` (`ten_ngan`, `tieu_de`: "Đổi tên (Bàn giao) — Giải pháp số Sao Mai", "Ký số (Giải pháp số Sao Mai)"), `gioi_thieu.rs` (tiêu đề `KY`, `CHUAN_TEN`, comment đầu file), `bieu_tuong.rs`, `logo_chuc_nang.rs`; menu lấy tên từ `CAC_O` (phase 3).
- Xoá `Logo::Scan`, `Logo::NghiemThu` (ô Trang chủ dùng icon SVG `quet`, `web`).
- Test dùng tên cũ đã sửa: `app/tests.rs` (`menu_chuc_nang_doi_man_va_f1_mo_huong_dan`, `trang_chu_mo_mac_dinh_va_logo_goc_ve_trang_chu`), test Trang chủ.
- Còn chữ cũ trong tài liệu (phase 6): `README.md:10`, `docs/huong-dan/tao-huong-dan.js:152, 208`.
