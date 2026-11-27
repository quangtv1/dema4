---
phase: 2
title: "Rút thành phần giao diện Tách xuống giao_dien"
status: pending
priority: P1
dependencies: [1]
---

# Phase 02 — Rút thành phần giao diện Tách xuống `giao_dien` [Rút, 10h]

## Tổng quan

Bộ lọc Nghi, thanh hỏi duyệt, hộp phóng to, chọn trang kiểu Explorer, ảnh nhỏ nền của Xóa ghim phải **giống hệt Tách** → dùng chung code thay vì chép. Rút các phần không phụ thuộc `BangTrang` / `Viec` / `ManTach` xuống `giao_dien`; Tách gọi lại chúng, hành vi không đổi.

## Yêu cầu

- Tách: không đổi hành vi, mọi test `tach_van_ban::gui` (vd `phong_to.rs:502-660`) qua không sửa kỳ vọng.
- Thành phần mới không biết gì về nhãn Tách (`Nhan`), chỉ nhận dữ liệu / closure.

## Kiến trúc

| Thành phần | Nguồn (Tách) | Đích | Cách tổng quát hoá |
|---|---|---|---|
| Bộ chọn Explorer | `tach_van_ban/gui/chon.rs` (`BoChon`, `PhimPhu`, `PhimDiChuyen` — thuần dữ liệu, chỉ `HashSet`) | `giao_dien/bo_chon.rs` | Chuyển nguyên |
| Ảnh nhỏ nền + LRU | `tach_van_ban/gui/anh_nho.rs` (`AnhNho::moi(pdf: Vec<PathBuf>, so_luong, ctx)` `:98`, `KhoaAnh`, `YeuCau`, `Lru`, `bac_cho`) | `giao_dien/anh_nho.rs` | Chuyển nguyên (khoá đã là chỉ số trang + bậc, file theo chỉ số) |
| Tab lọc "Tất cả ▾" | `thanh_cong_cu.rs:234 tab_loc`, `:255 RONG_MENU_LOC` | `giao_dien/tab_loc.rs` | Thêm `menu_loc(ui, &[(chu, bt, duoc)], chon) -> Option<usize>` (mục, vạch ngăn, mục mờ khi chưa phân tích) |
| Khung thanh hỏi | `thanh_cong_cu.rs:140 thanh_hoi_cua` (nền trải ngang, nội dung căn giữa theo bề rộng đo khung trước, màu `#FFF4CC` / `#FDEBD8` / `#EAF2FC`) | `giao_dien/thanh_hoi.rs` | `thanh_hoi(ui, nen: Color32, noi: impl FnOnce(&mut Ui))` + 3 hằng màu; `thanh_hoi_cua` của Tách giữ phần nút, bọc bằng hàm mới |
| Vỏ hộp phóng to | `phong_to.rs:37-64 PhongTo` (danh sách, đi trước / sau) + phần khung của `hop_phong_to` `:96` (tiêu đề, ‹ ›, − / + 50–250 %, Esc / ✕ / bấm nền đóng, ảnh tạm trong lúc chờ) | `giao_dien/hop_phong_to.rs` | `PhongTo` chuyển nguyên; `ve_hop(ctx, &mut PhongTo, &mut phan_tram, tieu_de, thanh: impl FnOnce(&mut Ui), anh: impl FnOnce(&mut Ui, Rect)) -> SuKienHop` (đóng / trước / sau); phím nhãn (B / C / I / S / R / Enter / Ctrl+Z) **ở lại** nơi gọi |

Không rút (gắn chặt nhãn Tách, Xóa ghim tự viết phần nhỏ của mình): `luoi.rs` vẽ ô (Xóa ghim chỉ cần ô ảnh + huy hiệu, dùng `anh_nho` + `bo_chon`), `bang_trang.rs`, `xu_ly_viec.rs`.

## File liên quan

- Tạo: `giao_dien/{bo_chon, anh_nho, tab_loc, thanh_hoi, hop_phong_to}.rs`, khai báo ở `giao_dien.rs`.
- Xoá: `tach_van_ban/gui/{chon, anh_nho}.rs` (chuyển). Sửa: `tach_van_ban/gui.rs` (`:42-44 use`), `gui/{thanh_cong_cu, phong_to, luoi, tab_van_ban, xu_ly_viec}.rs`.

## Các bước

1. Chuyển `bo_chon`, `anh_nho` (git mv), sửa `use`.
2. `tab_loc` + `menu_loc`; Tách dùng.
3. `thanh_hoi` khung; `thanh_hoi_cua` bọc lại.
4. `hop_phong_to` vỏ; `hop_phong_to` của Tách viết lại trên vỏ (giữ phím, cột Nghi trắng trong closure).
5. Test + ảnh chụp Tách.

## Kiểm thử

- Toàn bộ `cargo test --release tach_van_ban` không sửa kỳ vọng.
- Unit mới: `bo_chon` (test cũ đi theo file), `PhongTo::di` đầu / cuối (`phong_to.rs:645` đi theo).
- Ảnh chụp tay trước / sau của Tách (lưới Nghi trắng + hộp phóng to) bằng `app/tests/chup.rs` (thêm `chup_tach_loc_nghi` nếu chưa có — file thuộc phase 10, nên ở đây chỉ chạy ảnh có sẵn và so mắt).
- `kiem_thu_tai::tach` không liên quan giao diện — không cần chạy lại.

## Rủi ro

| Rủi ro | K × A | Giảm thiểu |
|---|---|---|
| Viết lại `hop_phong_to` (660 dòng) làm lệch hành vi Tách | TB × Cao | Chỉ rút vỏ, giữ logic phím trong Tách; 5 test hộp phóng to có sẵn; so ảnh trước / sau |
| Tổng quát hoá quá mức (YAGNI) | TB × Thấp | Chỉ tham số hoá chỗ Xóa ghim khác thật (danh sách nút, màu, tiêu đề) |

Rollback: revert; Xóa ghim chưa dùng tới cho tới phase 08.
