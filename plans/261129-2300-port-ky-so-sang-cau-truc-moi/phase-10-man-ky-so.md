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
