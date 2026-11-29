# Phase 10 — Màn Ký số: D1, chọn chứng thư, hộp PIN, chạy lô (16h)

## Overview
Thay màn "đang phát triển" của `Man::Ky` bằng màn thật: màn đầu D1 (`man_dau::KY_SO`) → màn làm việc (danh sách file, chứng thư, tuỳ chọn, Ký) → tiến trình lô → kết quả. Viết lại từ Angular (`B:app/ui/src/app/ky-so/ky-so.store.ts` 1.568, `ky-so.component.ts` 467) theo mẫu egui của main; không copy store.
Dòng code dưới đây trích từ worktree `feat/man-dau-d1` (chưa xong phase 3–5 của D1); **re-grep sau khi D1 merge** trước khi sửa.

## Requirements
- `ManKySo` (`KS/gui.rs`): `ve(ui)`, `man_dau() -> bool` (chưa có thư mục / chưa chạy), `mo_duong_dan(p)` (chỉ thư mục, hoặc file PDF lẻ nếu nhánh cho — giữ "Chọn thư mục" như prototype), `tha_vao`, `dang_chay()`, `license: Arc<KiemTra>` (gán như `xoa_ghim.license`, `app/mod.rs:141`).
- Thứ tự trong `ve`: nhận sự kiện lô → `if man_dau() { man_dau::ve(ui, &KY_SO) } else { man làm việc }` → hộp (PIN, trùng tên, hỏi TSA) / toast (luôn chạy). Đúng hợp đồng D1 (plan D1, "Màn đầu ↔ màn làm việc").
- Màn làm việc:
  - Trái: danh sách PDF (tên, thư mục con, trạng thái: chờ / đã ký / lỗi / bỏ qua), ô chọn bỏ qua từng file.
  - Phải trên: **chứng thư** (`chon_chung_thu.rs`): danh sách từ `nguon_mac_dinh().liet_ke()` chạy **ở luồng nền** (liệt kê có thể chậm); mỗi dòng: tên, đơn vị cấp, hạn, nguồn (token / kho); dòng không dùng được thì mờ + lý do (`reason`). Nút "Làm mới". Không có chứng thư → chỉ dẫn: Windows = trạng thái driver (`win::driver`); macOS = module PKCS#11 tìm thấy / không, hoặc thông điệp no-go.
  - Phải giữa: kiểu hiển thị, lý do, nơi ký, ký chính / nháy, nút "Vị trí chữ ký…" (phase 11).
  - Dưới: nút **Ký số** (tắt khi chưa có chứng thư / file); thư mục ra; tiến trình + Tạm dừng / Tiếp tục / Dừng; kết quả + "Mở thư mục kết quả".
- **Hộp PIN** (`hop_pin.rs`): `TextEdit::singleline(..).password(true)`, bộ đệm `Zeroizing<String>`, xoá trắng khi đóng / gửi; ô **"Nhớ mã PIN"** (mặc định = `ky_so.nho_pin`, lần đầu tắt) kèm chữ nhỏ "Chỉ bật trên máy riêng; xoá ở Cấu hình › Ký số"; báo số lần còn lại nếu token cho biết. Enter = OK, Esc = huỷ. Không có trong ảnh chụp / log.
- Trước khi chạy: `license.quyet_dinh(ChucNang::KySo)` → hết lượt thì `hop_license` như chức năng khác.
- Gần đây: thêm `ChucNang::KySo` vào `giao_dien/gan_day.rs` (mã JSON `ky_so`), `TOI_DA_LUU` 50 → 60; mở từ Gần đây → `Man::Ky` + `mo_duong_dan`.
- Ghép vào app:
  - `giao_dien/chu_de.rs`: `NHAN_KY_SO = MauNhan::moi(0xbe123c, 0x9f1239)`.
  - `giao_dien/man_dau.rs:223` `KY_SO`: `mau: NHAN_KY_SO`, `cn: Some(ChucNang::KySo)`, `goi_y` dán đường dẫn như chức năng khác, `dang_phat_trien: false`, `cung_dang_phat_trien: &[]`; bỏ "Ký số" khỏi `cung_dang_phat_trien` của `DOI_TEN` (`:220`) và `AIP`.
  - `app/mod.rs`: trường `ky_so`, khởi tạo (~`:140`), nhánh `Man::Ky` thay placeholder (`:525-530`, tách `Man::Ky` khỏi `Man::ChuanTen | Man::Aip`), `tieu_de` (`:85`) "Ký số (Giải pháp số Sao Mai)", mở Gần đây (`:328`, `:354`), thả file, `viec_dang_chay` (`app/viec_nen.rs`), `TabHuongDan` cho F1.
  - `app/trang_chu.rs:74`: ô Ký số `dang_phat_trien: false`, tóm tắt mới. `app/menu.rs`: mục Ký số không còn đánh dấu đang phát triển (nếu D1 dựng menu từ `CAC_O` thì tự theo).
  - `giao_dien/gioi_thieu.rs:86` `KY`: xoá nếu không còn chỗ dùng.
  - `app/tro_giup.rs`: tab Hướng dẫn "Ký số" (viết mới, ngắn; không chép nguyên văn `help-content.ts`).

## File
- Tạo/điền: `KS/gui.rs`, `KS/gui/man_ky.rs`, `KS/gui/chon_chung_thu.rs`, `KS/gui/hop_pin.rs`, `KS/gui/chay_lo.rs`, `KS/gui/tests.rs`.
- Sửa: `app/mod.rs`, `app/trang_chu.rs`, `app/menu.rs` (nếu cần), `app/viec_nen.rs` (đã thêm cờ ở 09, chỉ nối), `app/tro_giup.rs`, `giao_dien/man_dau.rs`, `giao_dien/chu_de.rs`, `giao_dien/gan_day.rs`, `giao_dien/gioi_thieu.rs`.
- Không sửa: `KS/loi/**` (nếu cần API mới → thêm ở file `loi` tương ứng, ghi rõ trong commit).

## Steps
1. kittest trước (`KS/gui/tests.rs`, theo `xoa_ghim/gui/tests.rs`): mở Ký số khi chưa có đầu vào → thấy "Đầu vào:", "Chọn thư mục", "Cách làm", "Trang chủ"; không thấy "Đang phát triển".
2. `ManKySo` + D1; `mo_duong_dan` → màn làm việc, danh sách file (lõi `lo::liet_ke` ở luồng nền).
3. Chứng thư với `NguonKhoaGia` (test) / `nguon_mac_dinh` (thật).
4. Hộp PIN + luồng PIN (09) + nút Ký → `chay_lo`.
5. Ghép app, Gần đây, Trang chủ, menu, F1.
6. Chạy toàn bộ test: test Trang chủ / menu / D1 có sẵn có thể assert Ký số "đang phát triển" → cập nhật trong phase này.

## Tests (kittest + đơn vị)
- D1 Ký số đúng nút, màu nhấn mới; dán đường dẫn thư mục mở được, file không phải thư mục → báo.
- Có thư mục 3 PDF (fixture) → 3 dòng; nguồn giả 2 chứng thư (1 hết hạn) → dòng hết hạn mờ + lý do; nút Ký tắt khi chưa chọn.
- Hộp PIN: chữ hiển thị là dấu chấm; Esc huỷ không chạy lô; bật "Nhớ" + PIN đúng (nguồn giả) → `KhoPinBoNho` có mục; PIN sai → không lưu, báo lỗi.
- Chạy lô với nguồn giả → tiến trình → kết quả "3 / 3 đã ký"; Dừng giữa chừng → kết quả có số đã ký.
- Gần đây: 12 mục Ký số → hiện 10; `gan_day.json` 2.9.0 đọc đủ; JSON có `ky_so` đọc bởi hàm phân tích → không mất mục khác.
- Trang chủ: ô "Ký số" bấm mở màn thật; menu Chức năng có "Ký số".
- Ảnh `chup` màn Ký số (D1 + làm việc) cho tài liệu (theo `app/tests/chup.rs`).

## Success criteria
- Tất cả test trên xanh; `cargo test --release` toàn bộ xanh.
- Chạy app thật trên Windows: chọn thư mục → chọn chứng thư token → PIN → ký 5 file → mở Adobe hợp lệ.

## Risks
- Liệt kê chứng thư / nạp PKCS#11 chậm hoặc treo → luôn ở luồng nền, có trạng thái "Đang tìm chứng thư…", không chặn khung hình.
- Xung đột với thay đổi D1 đến sau (phase 3–5 D1 chưa xong lúc viết plan) → bắt đầu chỉ sau khi D1 merge, re-grep mọi dòng trích ở trên.
- Rollback: revert commit ghép app → `Man::Ky` quay về placeholder D1; lõi giữ nguyên.

## Kết quả thực hiện (2026-11-30)
- [x] `KS/gui.rs` (`ManKySo`: mở thư mục / file PDF ở luồng nền, danh sách theo nhóm thư mục con, lọc tên + trạng thái, dòng Gần đây, kéo thả, nguồn khoá và kho PIN tiêm được cho test), `gui/man_ky.rs` (thanh tab + "Đầu vào:", danh sách trái, thẻ Hiển thị chữ ký, thẻ PIN và dấu thời gian, thanh dưới "Ký số (n)"), `gui/chon_chung_thu.rs` (liệt kê chứng thư ở luồng nền, thẻ chọn, chứng thư không ký được mờ + lý do, ô vàng "chưa hỗ trợ token"), `gui/hop_pin.rs`, `gui/chay_lo.rs` (trùng tên, kiểm lượt, mở khoá + PIN qua kênh, lô, tạm dừng / rút token / ký tiếp, hỏi ký không dấu thời gian), `gui/kieu.rs` (màu, nút, thẻ, hộp theo prototype). `gui/vi_tri.rs` và `gui/kiem_tra.rs` là chỗ giữ cho phần vị trí chữ ký và Kiểm tra chữ ký.
- [x] Ghép app: `man_dau::KY_SO` thật (`NHAN_KY_SO`, `cn: Some(KySo)`, nút Mở thư mục / Mở file PDF, bước "Chọn chứng thư" icon `token`), `man_dau::ve_voi` + `KhoiPhu` (khối giữa "Đầu vào:" và "Gần đây"), gỡ Ký số khỏi `cung_dang_phat_trien` của Đổi tên / AIP, `gan_day::ChucNang::KySo` (mã JSON `ky_so`, `TOI_DA_LUU` 60), Trang chủ ô Ký số không còn "đang phát triển", menu Chức năng / Tệp tin (mở file, mở thư mục, thư mục kết quả, Đóng thư mục) / Cấu hình › Ký số / F1 tab "Ký số" (`HD_KY_SO`), `ViecDangChay.ky_so` thật (mở khoá hoặc lô đang chạy → khoá menu, hỏi khi đóng app), kéo thả, HWND cho Windows (`dat_cua_so_cha`, gọi mỗi khung cho tới khi lấy được, thêm `raw-window-handle` cho Windows).
- [x] Bỏ `#![allow(dead_code)]` ở `ky_so.rs`: phần `gui` không còn mã chết; `#[allow(dead_code)]` chuyển xuống `mod loi` vì lõi còn hàm cho Kiểm tra chữ ký / vị trí chữ ký / `bo_tri` (dấu đỏ) chưa nối vào giao diện (~70 cảnh báo nếu bỏ hẳn; không sửa `KS/loi/**` ở phase này).
- Test mới: 21 trong `chuc_nang::ky_so::gui` (D1, dán đường dẫn, danh sách + nhóm, chứng thư hết hạn mờ + lý do, nút Ký tắt, làm mới ở luồng nền, hộp PIN Esc / không lộ PIN ra cây giao diện, PIN sai → hộp lỗi + không lưu + không tốn lượt, Nhớ PIN lưu / PIN đã lưu không hỏi / Xoá PIN đã lưu, lô 3 file ra `_DaKySo` + file gốc không đổi (SHA-256) + 1 lượt, Dừng giữa chừng, rút token → hộp đỏ → ký tiếp đủ file, TSA chết → hỏi ký không dấu thời gian, trùng tên, hết lượt, trạng thái đang chạy, tab Kiểm tra, máy chỉ kiểm tra chữ ký (macOS)), 3 trong `chon_chung_thu` (ngày, dòng phụ, máy chủ TSA), 2 ở cấp app (`ky_so_app.rs`: Trang chủ → màn thật + Gần đây, `ViecDangChay.ky_so`), 2 trong `man_dau` (D1 Ký số, khối phụ), 1 `gan_day` (Ký số 10 dòng, mã JSON, file 2.9.0), `chu_de` (màu nhấn khác 5 màu). Cập nhật test cũ: danh sách "cũng đang phát triển" của Đổi tên, menu Ký số + F1.
- Ảnh chụp (`$S/ss/kyso/`, test `chup_ky_so`, bỏ qua mặc định): `ky-so`, `ky-so-lam`, `ky-so-pin`, `ky-so-pin-sai`, `ky-so-tien-do-chay`, `ky-so-tien-do`, `ky-so-mac-chua-ho-tro` — đối chiếu với `anh/*.png` của prototype: cùng bố cục (thanh 40 px, danh sách 292, cột phải 372, thanh dưới 44, hộp PIN 420, hộp tiến độ 540, ô vàng ở D1).
- [ ] Chạy thật trên Windows: chọn thư mục → chứng thư token → PIN → ký 5 file → Adobe hợp lệ — **chờ kiểm trên thiết bị thật** (cùng hạng mục 09). Hộp PIN của middleware khi "Nhớ" tắt: cửa sổ cha đã đặt, cần xác nhận không bị che.
- [ ] CI Windows xanh (controller): mã `#[cfg(windows)]` mới chỉ có `dat_cua_so_cha` (gui.rs) và chẩn đoán driver trong `quet_nen` (chon_chung_thu.rs), không biên dịch được trên Mac.

Quyết định / lệch so với prototype và kế hoạch:
- Thẻ Hiển thị chữ ký chỉ có các trường lõi hỗ trợ: Mẫu (chính / nháy), Kiểu (chữ / ảnh và chữ / ảnh / ẩn), Họ tên (chỉ đọc, lấy từ chứng thư), Lý do, Nơi ký, Ảnh / logo, Font. **Không có** ô Chức vụ, ô "Hiện ngày giờ ký", link "Lưu làm mẫu…" và dòng "Chữ trong khung là xem trước gần đúng": lõi (`CauHinhKySo`) chưa có các trường đó, phần mẫu / vị trí thuộc phase vị trí chữ ký.
- "Ghi ra → Chọn…" mở menu chọn **chế độ ra** (`<nguồn>_DaKySo` mặc định / cạnh file gốc `_signed`), không chọn thư mục tuỳ ý: lõi chỉ có hai chế độ. Chân hộp trùng tên thêm câu hỏi Giữ cả hai / Ghi đè trước khi chạy.
- Danh sách file không hiện số trang (liệt kê không đọc số trang; tránh mở từng PDF) mà hiện trạng thái. Hàng nhóm thư mục cao bằng hàng file (danh sách ảo hoá theo hàng đều).
- Hộp PIN sai không ghi "còn n lần thử" (token / lõi không báo số lần) mà ghi cảnh báo chung về khoá token; câu "tối đa 3 lần thử" của prototype đổi thành câu không hứa số lần. Hộp tiến độ không có "Xem log" (chưa có log); "Đóng" khi đang tạm dừng vì rút token = dừng lô (file chưa ký vẫn ở danh sách để ký lại).
- Luồng nền mở khoá: `mo_khoa` (hỏi PIN qua kênh) → `license.bat_dau` → `chay_nen`; kiểm lượt (`quyet_dinh`) trước khi hỏi PIN để hết lượt thì không hỏi. PIN sai (người dùng nhập hoặc PIN đã lưu bị xoá) → hộp PIN mở lại kèm lý do; Windows không "Nhớ" (middleware hỏi) thì báo lỗi, không mở hộp PIN.
- Máy chỉ kiểm tra chữ ký: không phải Windows và quét xong không thấy chứng thư nào → D1 có ô vàng (lý do lấy từ chẩn đoán của nguồn khoá), tab "Ký số" ẩn, mở file vào thẳng tab Kiểm tra. Cắm token rồi "Tìm lại token" thì hết trạng thái này. Tiêu đề ô vàng theo hệ điều hành ("macOS" / "hệ điều hành này").
- Cấu hình ghi khi đổi (tick Nhớ PIN, mẫu, kiểu, ảnh, chế độ ra) hoặc gõ xong ô chữ (rời ô), không ghi từng phím.
- Cắm test: `ChayLo.thu_khong_tin_cay` / `chuoi_thu` (`#[cfg(test)]`) để khoá thử không có CA ghim ký được; bản chạy thật không có đường này.

Cho phase sau:
- Vị trí chữ ký: thay `gui/vi_tri.rs::ve` bằng vùng xem trang; `ChayLo.xem` là chỉ số file đang chọn ở danh sách; `YeuCauLo.vi_tri` đưa khung riêng từng file vào `bam_ky` (`chay_lo.rs`).
- Kiểm tra chữ ký: thay `gui/kiem_tra.rs::ve`; tab đã có (`Tab::KiemTra`) và ở chế độ chỉ kiểm tra là tab duy nhất; `muc_gan_day` cần thêm dòng "Kiểm tra: a hợp lệ · b không hợp lệ".
