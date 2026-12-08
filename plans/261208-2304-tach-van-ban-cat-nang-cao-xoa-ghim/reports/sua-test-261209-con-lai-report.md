# Sửa test còn lại (cargo test sohoa-sm)

Nền: main 4a41bda. Nhánh `worktree-agent-a8eed1f81858c4f57`, 3 commit, chưa push.

## Nguyên nhân từng test

| Test | Loại | Gốc | Sửa |
|---|---|---|---|
| `giao_dien_hai_mau::boc_tach_..._nut_dong_bo`, `..._thanh_day_..._doi_noi_day_ket_qua` | Bug thật | `boc_tach/gui/kieu_red_hat.rs:243` dùng icon `rh_dong_bo` nhưng `icon_svg.rs` không có SVG (`debug_assert` ở `svg_cua`; release rơi về `DS[0]` = icon sai). Thêm từ commit 7f8aa6f | Thêm `assets/icon_xg/rh_dong_bo.svg` (2 mũi tên lên/xuống, nét 1,25 như bộ `rh_*`) và đăng ký sau `rh_tai` |
| `app::tests::boc_tach::boc_tach_tru_1_luot_...` (`tests/boc_tach.rs:250`, `so_dong` 1 thay vì 3) | Test lỗi thời | `DongBoSheet` ghi lần đầu ngay khi có dữ liệu, thay đổi sau gom theo `khoang_sheet` (60 s). Lần ghi đầu xảy ra sau file đầu tiên → 1 dòng. Test chờ `lan_ghi.is_some()` rồi đòi 3 dòng. Test Sheet cùng file đã rút `khoang_sheet` 300 ms và chờ `so_dong == 3 && !con_doi` | Helper `boc_tach_license` đặt `khoang_sheet` 300 ms; chờ `so_dong == 3 && !con_doi` |
| `scan_canon::...kiem_tra_ket_noi_khoa_nut_va_doi_chu...` (tests.rs:418) | Flaky đồng hồ | Máy giả `sleep(300 ms)` khi liệt kê. Chạy song song, dựng harness > 300 ms → máy đã hiện trước khi test kiểm "Đang tìm máy quét…" | Máy giả có cổng `AtomicBool` do test mở: liệt kê / kiểm kết nối chờ cổng, không phụ thuộc thời gian |
| `scan_canon::...chon_noi_luu_menu...` (tests.rs:1222) | Không còn tái hiện | Sau khi rebase lên main và cô lập trạng thái toàn cục, không thấy fail trong 9 lượt cả bộ | không đổi |
| `app::tests::het_luot_dem_hien_popup...` (`app/tests.rs:121`) | Flaky tải | Sau "Kiểm tra lại" luồng đếm nền chạy, bảng đếm `request_repaint` mỗi khung (`dem_a4/gui/bang.rs:126`) → `h.run()` vượt 4 bước khi đếm chưa xong. Tái hiện 4/4 lượt `cargo test app::tests` | Vòng chờ dùng `h.step()` mỗi khung (đã có timeout 20 s) |
| `than_scan_noi_luu_la_o_cung_...` (`hop_cau_hinh.rs` ~706) | Flaky | `chon_luu_vao` bấm ô chọn không rê trước (egui xác định đích bấm theo vùng widget của khung trước) → thỉnh thoảng menu không mở, "RustFS thu" không thấy. Chọn kho còn mở hộp duyệt kho tải nền (`kho_dam_may/duyet.rs:277` repaint liên tục) → `h.run()` vượt bước | Rê → step → bấm; chạy số khung cố định (`run_steps(3)`), chờ điều kiện đã có ở `cho_hop` |
| Chập chờn chỉ khi chạy cả bộ: `cau_hinh_xem_khong_sua...`, `menu_chuc_nang_doi_man...` (`h.run()` vượt bước), `than_ky_so...`, `man_lam_viec_hai_mau...` | Trạng thái toàn cục dùng chung | `giao_dien/chu_de.rs`: `HE_SO_CO` / `BO_TAM` là `static` do `chu_de::dat` ghi mỗi khung của mọi harness. Test `cau_hinh_hai_mau_moi_muc...` và `harness(.., co)` đặt cỡ chữ 18 → test chạy song song vẽ với hệ số 1,29 (kích thước khung, bố cục, số bước ổn định đổi). Tương tự `ky_so/gui/kieu.rs::CO_DIEN` | `cfg(test)`: hai nhóm này là `thread_local` (mỗi test một luồng một bản); bản thật vẫn atomic, hành vi release không đổi |
| `ky_so::core::lo::tests::rut_token_tam_dung_trong_vai_giay_cam_lai_tiep_tuc_du_file` (lo/tests.rs:412) | Race trong mã (suy từ mã, không tái hiện được riêng) | `core/lo/chay.rs:199`: file lỗi vì rút token chỉ được nhận ra qua cờ `da_rut_token()` / `con_cam()`. Khi tải nặng, luồng thứ 2 xét sau khi test đã `tiep_tuc` (xoá cờ) và cắm lại → lỗi bị tính là lỗi file (`Loi{chua_ky:false}`) | Thêm điều kiện mã lỗi `TokenRemoved` → luôn xếp lại hàng chờ + tạm dừng |
| `scan_canon::gui::tests::quet_gia_20_trang_...` ("hết thời gian chờ", tests.rs:145) | Tải máy (load average 50–60 khi nhiều agent cùng build) | Chốt chặn treo `cho()` 60 s | Nới chốt chặn 180 s (chỉ chống treo, không phải ngưỡng hiệu năng) |

Bằng chứng trạng thái toàn cục: `cau_hinh_xem_khong_sua` chạy riêng 3 lần pass, 20 tiến trình song song pass → không do CPU thuần mà do chạy chung một tiến trình. Sau cô lập, các test trên (trừ xoa_ghim) không còn fail trong 6 lượt cả bộ gần nhất.

## Không sửa (thuộc vùng người khác, chỉ báo)
- `chuc_nang/xoa_ghim/gui/tests.rs:3877 nhan_trang::phim_b_o_file_da_ghi_de_bi_chan_c_van_duoc`: fail 5/9 lượt cả bộ gần nhất, không fail khi chạy `app::tests`. Assert toast `DA_GHI_DE_THONG_BAO` sau `phim(B)` ra `None`. Toast hết hạn bằng `Instant` 2,4 s (`xoa_ghim/gui.rs:63`), chưa tìm ra vì sao B không đặt toast khi tải nặng (nghi phím B không tới đúng widget hoặc `bao` chạy trước khi khung vẽ). Cần người sửa Xoá ghim tái hiện. `xoa_ghim/gui/widget.rs::DANG_RED_HAT` cũng là `static` toàn cục cùng họ với `CO_DIEN`: nên cô lập theo luồng test tương tự.
- `chuc_nang/xoa_ghim/core/thao_tac.rs:353 giai_800_vung_200_trang_du_nhanh`: ngưỡng đồng hồ 5 ms trên bản debug (đo 5,15 ms khi máy tải). Nên đo tỉ lệ hoặc nới ngưỡng.

## Kết quả test
Lượt cả bộ sau commit cuối (`cargo test`, 1630 test, 121 ignored sẵn có):
- Lượt 1: 1630 pass, 0 fail.
- Lượt 2: 1 fail (`xoa_ghim ... phim_b_...`).
- Lượt 3: 1 fail (cùng test).
Chưa đạt 3 lượt liên tiếp 0 fail vì test xoa_ghim ở trên.

`cargo clippy --all-targets`: 66 cảnh báo, giữ nguyên số trước khi sửa lượt cuối; không có cảnh báo mới ở dòng đã sửa (các cảnh báo trong `than_scan.rs:63`, `giao_dien_hai_mau.rs:620`, `ky_so_app.rs:78`, `scan_canon/gui/tests.rs:648` có sẵn, không thuộc phần đổi).
