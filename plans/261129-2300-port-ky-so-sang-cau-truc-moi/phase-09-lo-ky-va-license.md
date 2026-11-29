# Phase 09 — Lô ký nền + license / trạm (14h)

## Overview
Viết lại `B:crates/smks-sign/src/job.rs` (2.677 dòng, 14 test) thành lõi lô ký không egui, chạy ở luồng nền theo mẫu Xóa ghim (`chuc_nang/xoa_ghim/gui/chay.rs:242-313`: `license.bat_dau` → thread + kênh → `license.ket_thuc(lan, ok > 0)` → `thong_ke`). Thêm Ký số vào license và trạm.

## Requirements
### Lô
- Liệt kê PDF (`list_pdf_files`): đệ quy, thứ tự tự nhiên, bỏ thư mục ra (`*_DaKySo`) và tên đã ký kiểu cũ (`is_legacy_signed_name`).
- Đường ra (`plan_outputs`, `reserve_output`): `<nguồn>_DaKySo/<đường dẫn con>/<tên>.pdf`, giữ cấu trúc; trùng tên → hỏi ghi đè / giữ cả hai (hành vi nhánh); không bao giờ ghi vào file gốc (`same_path` chặn). Ghi nguyên tử (`write_atomic`: file tạm cùng thư mục → rename).
- Song song: chuẩn bị PDF (đọc, appearance, băm) song song tối đa `ky_so.song_song`; `sign_digest` + TSA tuần tự qua `Mutex` của khoá.
- Điều khiển `JobControl`: dừng, tạm dừng / tiếp tục; theo dõi token (`NguonKhoa::con_cam` mỗi ≤ 2 s ở luồng riêng) → rút token: tạm dừng lô, báo "Cắm lại token để tiếp tục hoặc Dừng". **Hết thời gian chờ** cho mỗi `sign_digest` (30 s) để không treo khi middleware không trả lời (lỗi mở #72 của nhánh).
- Giờ ký (`BatchClock`): lấy giờ TSA; TSA không trả lời → hỏi người dùng "ký không dấu thời gian?" (hành vi nhánh) — mặc định không.
- Sự kiện ra giao diện: `SuKien { BatDau(n), Xong{i, ra, kq}, Loi{i, chu}, TamDung(lyDo), KetThuc(TongKet) }`.
- Tự xác minh từng file vừa ký (`check_just_signed`); hỏng → xoá file ra, ghi lỗi.
- PIN: chọn theo `NguonKhoa::cach_nhap_pin` + `KhoPin` (phase 07):
  1. Có PIN lưu → `mo(thumbprint, Some(pin))` → `kiem_tra_truoc`; `PinSai` → `kho_pin().xoa`, hỏi lại.
  2. Không có, cần PIN app (macOS, hoặc Windows khi bật "Nhớ") → giao diện hỏi PIN → `mo` → `kiem_tra_truoc` ok → nếu bật "Nhớ" thì `luu`.
  3. Windows không bật "Nhớ" → `mo(thumbprint, None)`, middleware hỏi.
  `kiem_tra_truoc` chạy **trước** `license.bat_dau` (không tốn lượt khi PIN sai / token không dùng được).

### License + trạm (quyết định 4)
- `chung/license.rs`: `ChucNang::KySo` mã `"ky_so"` (`ma`, `tu_ma`). Lô có ≥ 1 file ra = 1 lượt: `ket_thuc(&lan, ok > 0)`. Chỉ lô ký gọi license; Kiểm tra chữ ký (phase 12) không gọi.
- `chung/tram.rs`: `so_lieu_ky_so(so_file, ok, loi, bo_qua, co_tsa, nen_tang, thoi_gian)` — không có tên chủ chứng thư, thumbprint, đường dẫn đầy đủ, PIN. Thống kê `thong_ke_ky_so`.
- `apps-script/loi.js`: `TEN_CN.ky_so = 'Ký số'`; thêm `'thong_ke_ky_so'` vào danh sách hành động (dòng 123); `tinKySo(...)`. Test Node trong `apps-script/test/loi.test.js` (ghi lượt `cn: 'ky_so'` được nhận; thống kê ra tin).
- **Thứ tự triển khai:** deploy trạm (Apps Script) **trước** khi phát hành app. Trạm cũ trả `loi: 'lan'` cho cả lô `ghi_lan` khi gặp `cn` lạ (`apps-script/loi.js:139`).
- `app/viec_nen.rs`: `ViecDangChay.ky_so: bool` + câu hỏi khi đóng "ký số — file đang ký dở không ghi".

## File (nhánh → main)
| Nhánh | Main | Cách | Test |
|---|---|---|---|
| `B:smks-sign/src/job.rs` liệt kê / đặt tên (dòng 40–210, 459–662) | `KS/loi/lo/liet_ke.rs`, `KS/loi/lo/duong_ra.rs` | ADAPT | phần của 14 |
| `job.rs` bố trí / xem trước (744–1026) | `KS/loi/lo/bo_tri_file.rs` (gọi `bo_tri.rs`) | ADAPT | phần của 14 |
| `job.rs` `build_request`/`validate`/`run`/`sign_one`/`JobControl` (1026–1586) | `KS/loi/lo.rs` + `KS/loi/lo/chay.rs` | REWRITE (kênh `mpsc` thay IPC; hết thời gian chờ token) | phần của 14 + mới |
| `B:app/src-tauri/src/commands/sign.rs` (813) | phần không UI vào `lo.rs` (dựng `JobRequest` từ `CauHinhKySo`) | REWRITE | — |
| — | `chung/license.rs`, `chung/tram.rs`, `app/viec_nen.rs`, `apps-script/loi.js`, `apps-script/test/loi.test.js` | sửa | mới |

## Steps
1. Port 14 test `job.rs` (tách theo file đích), sửa API → đỏ.
2. `liet_ke`, `duong_ra` (test: bỏ `_DaKySo`, tên cũ, trùng tên, giữ cấu trúc, không ghi vào nguồn).
3. `bo_tri_file`, `lo.rs`/`chay.rs` với `SoftwareKey` (`#[cfg(test)]`) + nguồn khoá giả (`NguonKhoaGia`: đếm lệnh ký, giả rút token, giả treo).
4. Test mới: lô 50 file trong thư mục tạm (cách test hiện có của main, `std::env::temp_dir()` + tên ngẫu nhiên; không thêm crate `tempfile`) tạo từ fixture → 50 file ra, gốc không đổi (SHA-256), `TongKet.ok = 50`; nguồn giả rút token ở file 10 → `TamDung` trong ≤ 3 s; giả treo `sign_digest` → lỗi hết thời gian, lô không treo; dừng giữa chừng → file dở không còn file tạm.
5. License: test `ChucNang::KySo` round-trip mã; lô 0 file ra → `ket_thuc(.., false)`; Node test trạm.
6. Kiểm thật Windows (token bit4id, lô 50 file, rút token giữa lô) → ghi `reports/`.

## Tests
- Port 14; mới ≥ 10 (bước 4–5); Node ≥ 2.
- `cargo test --release -- chuc_nang::ky_so::loi::lo chung::license` xanh hai HĐH; `node --test apps-script/test/loi.test.js` xanh.

## Success criteria
- Lô 50 file thật trên Windows: ra đủ, Adobe mở được ngẫu nhiên 5 file hợp lệ; rút token → báo trong ≤ 10 s, cắm lại → tiếp tục được; 1 lượt license.

## Risks
- Hồi quy hành vi so với nhánh (tên file, thư mục, trùng tên) → bộ test port là chuẩn; TEST_REPORT #63–81 của nhánh làm kịch bản thủ công.
- Middleware hiện hộp PIN trên luồng nền (Windows) → cửa sổ cha đã đặt ở 05; kiểm hộp không bị che sau cửa sổ app.
- Hết thời gian chờ 30 s có thể ngắn khi middleware chờ người nhập PIN → chỉ áp hết thời gian sau khi `kiem_tra_truoc` thành công (PIN đã nhập).
- Rollback: `ChucNang::KySo` vô hại khi không dùng; trạm thay đổi cộng thêm.
