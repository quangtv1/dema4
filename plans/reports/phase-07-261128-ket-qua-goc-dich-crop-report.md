# Phase 07 — Gốc / Đích biến hình, Crop, khung giữ, thanh đáy: kết quả

## Đã làm (dưới `dema4_rs/src/chuc_nang/xoa_ghim/`)

- `gui/bien_hinh.rs` (mới, thuần + test): `BienHinh { o, xoay, nghieng_rad, k }` — `ra_man` (trang gốc → màn: xoay 90° → nghiêng quanh tâm → thu `k`), `tu_man` (ngược), `ra_man_khung` / `tu_man_khung` (trang đã xoay, không nghiêng — lớp Crop), `khung_man`, `goc_trang`, `man_tren_anh`, `ve_goc` (mesh 4 đỉnh UV, xoay + nghiêng ở GPU), `he_so_thu` (`k = min(1, FW/(FW·cos+FH·sin), FH/(FW·sin+FH·cos))`), `kho_xoay`, `xoay_khung`; khung giữ: `ve_khung`, `keo_khung` (di chuyển / đổi cỡ / khoá tỉ lệ, cạnh ≥ `KHUNG_TOI_THIEU`), `ty_le_khung`, `khung_ra_mm`, `ten_kho_giay` (±1 mm); lớp phủ: `phan_bi_cat`, `luoi_o`, `caro_cheo`; `vi_tri_gan` / `canh_gan` (chuột phải).
- `gui/xem_truoc.rs`: `YeuCau::Trang` thêm `bd: BienDoiTrang`; ảnh Đích đi qua `bien_doi::xu_ly_anh` (đúng chuỗi lõi xuất: xoá ghim → xoay 90° → nghiêng → cắt; ảnh nghiêng tô nền trung bình trang, trắng khi Nền trắng); Gốc giữ ảnh gốc (xoay / nghiêng ở GPU). `KetQua::Trang` thêm `noi_dung: Option<KhungCat>` (`khung_noi_dung`, quét thưa, đã xoay theo `bd.xoay`) cho Frame "Theo nội dung trang".
- `gui/khung_trang.rs`: ô trang theo khổ đã xoay (`kho_hien`), `bd_hien` tính 1 lần / khung hình, đổi chiều ô khi xoay → neo lại cuộn dọc; Gốc vẽ mesh (bóng / viền theo hình trang nghiêng, thu `k`); Đích vẽ cùng tỉ lệ: trang cắt đặt đúng chỗ phần giữ trong viền đứt mờ khổ gốc + nhãn "khổ gốc W×H"; debounce 150 ms xin ảnh Đích khi đang giữ thanh nghiêng (`nghieng_moi_keo`); cột thu nhỏ như Đích (xoay / nghiêng / cắt, ô theo khổ ra), huy hiệu xoay · nghiêng · cắt (thao tác chung mờ hơn riêng), ✓ khi chọn nhiều trang; tiêu đề Gốc: chừa bề rộng cột thu nhỏ bên trái (chỗ tab lọc), × tròn đóng đầu vào (`dong()` → màn đầu); tiêu đề Đích chỉ đường dẫn; màn đầu có dòng gợi ý (kéo thả, Ctrl+O, × để đóng); thanh đáy 1 dòng "Tr.N: X° · nghiêng Y° · W×H mm | a vùng chung · b riêng | Chạy: c xoay · d nghiêng · e cắt" (c / d / e tính trên mọi file tick, file đang xem lấy bản đang sửa; tính lại khi dữ liệu đổi, cách 250 ms nếu 1 lần tính > 8 ms).
- `gui/ve_vung.rs` (viết lại): lớp **Xóa ghim** qua `BienHinh` (vẽ đa giác quay theo trang, bắt chuột = con trỏ → trang gốc, vẽ trên trang nghiêng = hình chữ nhật trục trang gốc, con trỏ đổi cỡ theo hướng thật trên màn); lớp **Crop** (một lớp phủ hồng + lưới ô 5 px / caro chéo 6 px theo `cfg.kieu_bo` cho dải mép + ngoài khung giữ, viền trắng mép phần giữ, khung giữ viền đứt xanh + 8 nút, vẽ → tự sang chế độ sửa, kéo trong = dời, mép / nút = đổi cỡ, Frame ▾ khoá tỉ lệ khổ giấy, Shift bỏ khoá, gợi ý "W×H mm · A4 dọc" cạnh con trỏ khi ±1 mm, Esc giữa kéo trả về, Trang chọn: các khung riêng của trang chọn kéo cùng độ dời); chỉ hiện / bắt vùng của công cụ đang chọn (`vung_hien`, `tim_hien`); thanh nổi (tên · phạm vi [· N trang chọn] · "Khổ ra ≈ W×H mm [· tên khổ]" hoặc Mức xoá · ✕); đổi Frame ▾ áp ngay vào khung đang có (`ap_kho_cat`), "Theo nội dung trang" tạo khung từ vùng dò được; menu chuột phải theo vị trí (xoá ghim / bảo vệ / cắt mép gần con trỏ, X B C R khi menu mở, Xoay · nghiêng ▸, Áp cho ▸, Xoá hết vùng vẽ…).
- `gui.rs` (điểm gọi): `mod bien_hinh`, trường `bd_hien / chu_ky_xoay / o_goc_man / kho_cat_da_ap / ma_cuoi / tom_tat / menu_vi_tri`, `Keo::Khung`, `AnhTrang.noi_dung`, `TomTat`, nhận `noi_dung`, Esc → `huy_keo()` trước, reset khi nạp file.
- `gui/tests.rs`: khối cuối file (từ dòng "Gốc / Đích biến hình, Crop, …"), 13 test mới.

## Quyết định

- Toạ độ: vùng xoá / bảo vệ = trang gốc (chưa xoay); dải mép, khung giữ = trang đã xoay 90° (đúng `KhungCat` của lõi); nghiêng không ảnh hưởng toạ độ lưu.
- Frame "A4 dọc" khoá **khổ vật lý** 210:297 mm trên trang đã xoay (không đảo chiều theo xoay): trang xoay 90° thì tỉ lệ khung theo trang đổi (≈ 0,5 thay vì 1,0) nhưng khung vẫn ra 210:297. Nếu muốn "A4 dọc" tự đổi thành ngang khi xoay (như prototype `tiLeKho`), chỉ cần đổi `ty_khoa`.
- Đích dùng cùng hệ số thu `k` với Gốc khi trang có khung cắt (để khung cắt trùng chỗ giữa 2 bên); trang không cắt vẽ vừa ô (tilt giữ khổ nên không cần thu).
- "Mức xoá" nay sửa ở thanh nổi (thanh công cụ đã gỡ ở phase 06).
- Đóng đầu vào dùng `dong()` có sẵn (ghi kho, dừng lô đang chạy).

## Kiểm thử

- `cargo test --release -j 4`: xem Status cuối; `xoa_ghim::gui` 73 test xanh (gồm 13 mới), `bien_hinh` 12 test xanh.
- Test mới: khứ hồi 0/90/180/270 × −45/−3/0/7,5/45°; góc trên trái gốc → trên phải ở 90°; `k` lọt ô; kittest kéo chuột vẽ vùng xoá trên trang xoay 90° + nghiêng 10° ra đúng toạ độ trang gốc; vẽ khung giữ → dời → đổi cỡ → Esc trả về → vẽ lại thay khung cũ; 1 khung / trang / mức (khung riêng thắng chung, đúng khung lõi dùng); Trang chọn 3 trang dời cùng độ; Frame A4 dọc ±0,5 % (trang dọc và xoay 90°), Shift bỏ khoá, tên "A4 dọc" khi phủ cả trang; lớp phủ hồng chỉ ở Crop (đếm hình trong `output().shapes`), vùng công cụ kia ẩn và không bắt chuột; dòng trạng thái khớp `giai_trang` (xoay chung 90° + Trang chọn đè 180° + nghiêng + khung), hiện thật ở thanh đáy; × đóng đầu vào + gợi ý; tiêu đề Đích chỉ đường dẫn; ảnh nhỏ thấp đi khi xoay / cắt; debounce kéo nghiêng; thanh nổi (khổ ra, Mức xoá, ✕); khung hình 800 vùng × 200 trang < 16 ms (khung nhanh nhất / 30, không GPU).
- clippy `--all-targets`: không cảnh báo mới ở file đã sửa (còn các cảnh báo cũ ở `tests.rs:88,89,200`…).
- Không chụp màn hình, không chạy tay (theo yêu cầu).

## Lưu ý / rủi ro cho các phase sau

1. **Chạy thật chưa nối xoay / nghiêng / cắt chung**: `gui/chay.rs` (agent khác sở hữu) vẫn gọi `lo::chay_voi(.., &bo.tm.vung, ..)` không thao tác chung (xem báo cáo phase 04). Màn Đích đã hiện đúng kết quả nhưng nút Thực hiện chỉ xuất đúng sau khi `chay.rs` nối `lo::chay_thao_tac` / `trang_thai_thao_tac`.
2. Test cũ `vua_ngang_theo_trang_dang_xem` có sẵn 1 đua dữ liệu (đặt `kho_trang` giả rồi luồng nền ghi đè khổ thật) — có thể đỏ khi cả bộ chạy song song và máy bận; chạy riêng xanh 6/6. Không sửa vì ngoài phần sở hữu.
3. Kéo dải mép đã bật (đổi độ sâu dải) chưa làm trên lớp Crop — dải mép chỉ bật / tắt ở thanh công cụ như phase 06; khung giữ mới sửa được bằng chuột.
4. Bấm đúp trang Gốc: không gắn gì (chừa cho hộp phóng to ở bản sau); không dùng `double_clicked` gốc.
5. `ty_le_o` trong kế hoạch không cần (thừa) — thay bằng `kho_xoay`.
6. Bảng đo khung hình: 1 khung nhanh nhất < 16 ms trong test; trên máy chậm / chạy song song có thể sát ngưỡng (test lấy min của 30 khung).
