---
phase: 1
title: "Khoá hành vi hiện có + tái hiện nháy"
status: completed
priority: P1
dependencies: []
---

# Phase 01 — Khoá hành vi + tái hiện nháy

## Overview
Trước khi đụng code: khoá bằng test những hành vi phải sống sót qua lần làm lại, và viết test tái hiện lỗi nháy lưới Nghi trắng (đỏ trên code cũ) để chứng minh nguyên nhân. Không sửa code sản phẩm (người dùng đã chốt: không vá sớm).

## Requirements
- Test khoá (xanh ngay) cho: trang B bị bỏ khi xuất; Nghi còn lại chặn Thực hiện; R / Shift+R ở Gốc|Đích; phím B / X / C của menu chuột phải chỉ khi menu mở; ô gõ chữ nuốt phím.
- Test nháy (đỏ trên code cũ) đo được: ảnh lưới bị xin lại giữa các khung hình rảnh.
- Ghi kết quả chạy (đỏ / xanh, số liệu) vào báo cáo phase dưới `plans/261128-2158-xoa-ghim-luoi-trang-nhu-tach/reports/`.

## Architecture
Nguyên nhân nháy đã truy vết (cần test xác nhận):
- `XG/gui/loc_nghi.rs:1381` `let bac = bac_cho(co * ppp).min(3);` — `co_anh` mặc định 200 (`loc_nghi.rs:292`), trên Retina ppp = 2 → 400 px → `bac_cho` = 2 (`GD/anh_nho.rs:39-41`).
- Bậc ≥ 2 vào `lru_lon` giới hạn `SO_ANH_LON_TOI_DA = 24` (`GD/anh_nho.rs:13`, `:107-109`). **Điều kiện cần**: lưới thấy > 24 ô. Ở cỡ mặc định 200 trên màn 1440×900 điểm có thể chỉ ~20 ô (< 24 → không thrash) — nên test thứ 4 dưới đây đo số ô thấy ở cấu hình thật của người dùng; nếu ≤ 24 thì nguyên nhân nháy người dùng thấy **chưa được chứng minh** và phải tìm tiếp trước phase 04. Lưới thấy > 24 ô → nạp ô mới đẩy ô cũ ra → khung sau ô cũ thiếu → `yeu.push` (`loc_nghi.rs:1440-1444`) → render lại → vòng lặp vô tận; `lay` (`anh_nho.rs:118-123`) chỉ lùi về bậc thấp hơn **đã có** — bậc 0/1 chưa từng xin nên rơi về ô xám (`loc_nghi.rs:1456-1460`) = nháy.
- Tách tránh đúng lỗi này: `TA/gui/luoi.rs:59-60` "tối đa bậc 240 px (ảnh lớn có LRU nhỏ…)" `.min(if co > 230.0 { 3 } else { 1 })`.
- Nghi ngờ trong brainstorm (`loc_nghi.rs:513` request_repaint vô điều kiện) **sai**: dòng đó nằm trong luồng nền, gọi 1 lần sau khi gửi kết quả. Đọc lại nền sau mỗi quyết định (`hoan_tat_duyet` `loc_nghi.rs:931-932`, `dat_loc` `:557`) là phụ — dựng lại `ds` nhưng không xoá ảnh. Test vẫn đo cả hai.

## Related Code Files
- Modify: `XG/gui/tests.rs` (thêm `mod khoa_luoi` cuối file; dùng lại helper `nghi::thu_muc_da_quet`, `khung_nhanh`, `cho_den`, `phim`).
- Read: `XG/gui/loc_nghi.rs`, `GD/anh_nho.rs`, `XG/gui.rs:927-1053` (`phim`), `XG/gui/ve_vung.rs:1020-1125` (menu chuột phải).
- Create: `plans/261128-2158-xoa-ghim-luoi-trang-nhu-tach/reports/` (báo cáo kết quả chạy).

## Implementation Steps
1. Thêm hook đếm chỉ cho test trong `XG` (không đụng `GD`): `LocNghi` thêm `#[cfg(test)] pub so_yeu_cau_cuoi: usize` = `yeu.len()` của khung vừa vẽ (gán ở cuối `luoi_nghi`, cạnh `cho_yeu_cau.extend(yeu)` `loc_nghi.rs:1498`). Đây là thay đổi duy nhất ngoài test, chỉ biên dịch khi test. `o_man` (`loc_nghi.rs:275`, đã `pub`) cho số ô thấy.
   Helper mới `khung_ppp(man, rong, cao, ppp)` cạnh `khung_nhanh` (`tests.rs:2128`; `khung_nhanh` không đặt ppp).
2. Viết các test ở mục dưới; chạy `cargo test xoa_ghim::gui::tests::khoa_luoi`.
3. Ghi kết quả vào báo cáo (test nào đỏ, số yêu cầu ảnh / khung).

## Tests First
Khoá hành vi (phải xanh trên code hiện tại, giữ xanh tới hết kế hoạch):
- `trang_gan_trang_bi_bo_khi_thuc_hien_va_doi_ma_cau_hinh` — đã có ở `XG/loi/lo.rs` (`trang_trang_da_duyet_bi_bo_khi_chay_va_doi_ma_cau_hinh`); chỉ xác nhận còn chạy, không chép.
- `menu_chuot_phai_dong_thi_phim_b_c_x_khong_doi_vung` — Gốc|Đích, không mở menu, bấm B / C / X: không thêm / đổi vùng, không mở Crop (khoá: B / C rảnh để gán nhãn ở phase 03).
- `menu_chuot_phai_mo_phim_b_doi_vung_bao_ve` — mở menu trên vùng xoá, bấm B → vùng thành Bảo vệ (không bị phím nhãn cướp).
- `go_chu_o_loc_ten_khong_kich_hoat_phim_tat` — tiêu điểm ô lọc tên Danh sách, gõ "bcr": không xoay, không đổi DUYET_FILE.
- Đã có, giữ: `phim_r_shift_r_xoay_theo_pham_vi_va_trang_chon`, `con_nghi_chua_duyet_chan_thuc_hien_duyet_xong_thi_chay_va_bo_trang_trang`, `chi_chan_thuc_hien_khi_file_da_scan_huong_o_xoa_ghim`.

Tái hiện nháy (đỏ trên code cũ):
- `luoi_nghi_trang_retina_khong_xin_lai_anh_khi_ranh` — 20 file × 4 trang (`thu_muc_da_quet`, 2 trang nghi trắng / file = 40 ô), harness 1600×900 `with_pixels_per_point(2.0)` (có ở egui_kittest 0.37 `builder.rs:106`), `co_anh = 140` (140 × 2 = 280 px > 264 → bậc 2). **Khẳng định điều kiện trước**: `o_man.len() > 24` (không thì test vô nghĩa). Vòng: `sleep 50 ms; run_steps(1)` tối đa 15 s, đạt khi có 20 khung **liên tiếp** `so_yeu_cau_cuoi == 0`; hết giờ → đỏ, in số yêu cầu / khung. (Không "chờ mọi ô có ảnh" rồi mới đo — khi thrash điều kiện đó không bao giờ đúng.) Mong đợi hiện tại: **đỏ**.
- `luoi_nghi_trang_sau_quyet_dinh_khong_xin_lai_anh_cu` — như trên, bấm Enter 1 lần, đợi dữ liệu nền (nếu có), 20 khung rảnh: chỉ được xin ảnh các ô mới lộ ra (≤ số cột), không xin lại ô đã có.
- `luoi_nghi_trang_ranh_khong_ve_lai_lien_tuc` — đã kiểm egui_kittest 0.37 `lib.rs:491`: `try_run` chỉ tính vẽ lại **ngay** (`repaint_delay == 0`), `request_repaint_after` coi là đã yên. Nhưng `try_run` không ngủ giữa các bước nên có thể "yên" trước khi luồng render gửi ảnh → xanh giả. Dùng: sau khi đạt điều kiện test 1, `sleep 300 ms` rồi `try_run()` phải `Ok`; lặp 3 lần.
- `luoi_nghi_trang_co_mac_dinh_dem_o_thay_man_nguoi_dung` — `co_anh` mặc định 200, ppp 2, cỡ 1440×900 và 1728×1117 (MacBook 14/16): **chỉ ghi số ô thấy + bậc** vào báo cáo (không khẳng định). Dùng để biết thrash có phải là nguyên nhân ở máy người dùng (xem Architecture).

Theo quyết định đã chốt 1: test nháy **commit ở phase này** với `#[ignore = "lưới Nghi xin lại ảnh khi rảnh ở màn Retina"]` (lý do mô tả hành vi, không ghi mã kế hoạch); phase 04 bỏ `#[ignore]`. Không dùng stash (dễ mất, không ai review được).

## Success Criteria
- [x] 3 test khoá mới xanh (`menu_…_dong…`, `menu_…_mo…`, `go_chu_…`); 4 test có sẵn xanh (gồm `lo.rs:334`).
- [x] Test nháy đỏ trên code cũ với số liệu ghi trong báo cáo (vd. ≥ 1 yêu cầu ảnh / khung lúc rảnh); đổi tạm dòng 1381 sang quy tắc Tách thì xanh → nguyên nhân được chứng minh.

## Risk Assessment
| Rủi ro | Khả năng × Ảnh hưởng | Giảm thiểu |
|---|---|---|
| Ảnh luồng render chậm trong test → chờ lâu / lúc có lúc không | Trung × Trung | Chờ có điều kiện (`cho_den`), giới hạn 15 s, PDF mẫu nhỏ 4 trang |
| `try_run` của kittest không phân biệt repaint_after | Trung × Thấp | Phương án đếm pass đã ghi ở trên |
| Hook `#[cfg(test)]` lọt vào bản build | Thấp × Thấp | `cfg(test)` + clippy release |

Rollback: chỉ thêm test + 1 trường `cfg(test)` → revert commit.

## Kết quả (hoàn thành)
- Test nháy `#[ignore]` đỏ trên code cũ (32 ô thấy, bậc 2: 8 ô bị xin lại MỖI khung, không bao giờ yên); đổi tạm `bac_cho(..).min(3)` sang quy tắc Tách → cả 3 xanh; đã hoàn lại dòng cũ. Nguyên nhân thrash LRU 24 được chứng minh.
- Số ô thấy ở cỡ mặc định 200, ppp 2 (cửa sổ = kích thước màn): 1440x900 → 15; 1512x982 → 20; 1728x1117 → 24; 1920x1080 → 28; 2560x1440 → 50. Chỉ ≥ 1920x1080 điểm (hoặc thu nhỏ ảnh còn 160 từ 1728x1117) mới > 24 và nháy. Laptop Retina cỡ mặc định KHÔNG nháy bằng cơ chế này.
- Lệch so với bản kế hoạch: `luoi_nghi_trang_ranh_khong_ve_lai_lien_tuc` cũng `#[ignore]` (cùng nguyên nhân); test đo số ô không khẳng định nên không `#[ignore]`. Test khoá có sẵn không chép lại.
