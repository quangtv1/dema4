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

## Kết quả thực hiện (2026-11-30)
- [x] `KS/loi/lo/liet_ke.rs` (`liet_ke_pdf`, `FileNguon`, thứ tự tự nhiên, bỏ `*_DaKySo` và tên `_daky_…` cũ, gộp trùng), `lo/duong_ra.rs` (thư mục song song `<nguồn>_DaKySo` giữ cấu trúc, chế độ cạnh file `_signed`, `GiuCho` chống trùng tên / ghi đè / không bao giờ là file nguồn, `ghi_nguyen_tu`, `ke_hoach` cho hộp trùng tên), `lo/bo_tri_file.rs` (dựng khối chữ ký từ `CauHinhKySo`: khung tự đặt, mẫu theo khổ giấy, ký nháy, chữ / ảnh / ảnh + chữ), `lo/mo_khoa.rs` (luồng PIN + `KhoaCoHan`), `lo/chay.rs` (`chay_lo`, `chay_nen`, `GioLo`), `lo.rs` (`YeuCauLo`, `SuKien`, `TongKet`, `DieuKhien`).
- [x] Luồng PIN `mo_khoa`: PIN đã lưu → `mo` + `kiem_tra_truoc`, lỗi PIN thì `sau_loi_pin_da_luu` (xoá, báo "đã xoá", không tự thử lại); không có và app cần PIN (macOS, hoặc Windows bật "Nhớ") → hỏi PIN → `mo` → `kiem_tra_truoc` → chỉ khi bật "Nhớ" và ký thử đạt mới `luu`; Windows không bật "Nhớ" → middleware hỏi. `kiem_tra_truoc` chạy trước `license.bat_dau` (nơi gọi giữ thứ tự này; `chay_nen` nhận `LanChay` đã đặt chỗ).
- [x] Token: `KhoaCoHan` tuần tự hoá lệnh ký bằng `Mutex`, hạn 30 s (`ErrorCode::SignTimeout`, mã 1065); quá hạn → khoá bị đánh dấu treo (lệnh sau báo lỗi ngay), lô dừng, không treo. Luồng theo dõi gọi `con_cam` mỗi `chu_ky_kiem_token` (2 s); rút token → `SuKien::TamDung(RutToken)`, file ký dở được đưa lại hàng chờ (không tính lỗi); `DieuKhien::tiep_tuc_voi_khoa` thay khoá đã mở lại sau khi cắm lại token.
- [x] License: `ChucNang::KySo` (`ky_so`, `la_ma_moi() = true`); lô ≥ 1 file ra = 1 lượt, 0 file → hoàn lượt (`chay_nen` gọi `ket_thuc(&lan, ok > 0)` trước khi gửi `KetThuc` cho giao diện); chỉ lô ký gọi license, kiểm tra chữ ký không gọi. **Lượt mã mới gửi trạm ở lô riêng sau lượt mã cũ** (port nguyên `Chung::dong_bo_trong`, `la_ma_moi`, `KhoGia::tu_choi_ma_moi` / `cac_lo` và hai test từ nhánh Scan Canon; thêm test mã `ky_so`).
- [x] Trạm: `chung/tram.rs::so_lieu_ky_so` (chỉ số đếm); `apps-script/loi.js`: `TEN_CN.ky_so`, `thong_ke_ky_so`, `tinKySo`, kiểm `cn` bằng `hasOwnProperty` (từ chối `constructor`, `__proto__`, `toString`).
- [x] `app/viec_nen.rs`: `ViecDangChay.ky_so` + câu hỏi khi đóng "ký số — file đang ký dở không ghi" (cờ hiện `false`, màn Ký số nối ở phase giao diện).
- Test: 26 trong `chuc_nang::ky_so::loi::lo` (liệt kê 2, đường ra 3, giờ ký 1, lô 50 file giữ cấu trúc + SHA-256 gốc không đổi + 1 lượt, 0 file hoàn lượt, dừng giữa chừng không file tạm, rút token → tạm dừng → cắm lại ký đủ 20 file, rút token rồi dừng, token treo hết hạn không treo lô, khoá có hạn, TSA chết hỏi trước khi ký, cấu hình sai báo trước, chữ ký hiển thị, PIN 6); license 3 (`luot_ma_moi_gui_lo_rieng…`, `tram_cu_tu_choi_ma_moi…`, `ma_ky_so_di_roi_ve…`); tram 1; app 1 dòng; Node 2 (`ky_so_dem_luot…`, `…ma_la_van_bi_tu_choi`).
- Kết quả macOS: xem báo cáo cuối phase.
- [ ] CI Windows xanh (controller).
- [ ] Kiểm thật: bit4id Windows (lô 50 file, rút token giữa lô báo ≤ 10 s, Adobe mở ngẫu nhiên 5 file), macOS với token — **chờ kiểm trên thiết bị thật**.
- [ ] Deploy trạm Apps Script (người dùng) **trước** khi phát hành app.

Quyết định / lệch:
- Một file `lo.rs` + 5 file con thay vì `liet_ke / duong_ra / bo_tri_file / chay` như bảng (thêm `mo_khoa.rs`); hàm `preview_*` / `FileLayout` (xem trước vị trí) để phase vị trí chữ ký; dấu đỏ (`stamps`) không có trong cấu hình hiện tại nên `SignRequest.stamps` rỗng.
- Tên file ra theo bản kế hoạch: `<tên>.pdf` trong `<nguồn>_DaKySo` (không hậu tố); chế độ cạnh file gốc thêm `_signed`. Trùng tên: giữ cả hai (` (1)`) hoặc ghi đè (`XuLyTrung`), kết quả không bao giờ trùng một file nguồn của lô.
- TSA không trả lời: mặc định **không ký** và `TongKet.can_hoi_khong_tsa = true` (giao diện hỏi); `YeuCauLo.cho_phep_khong_tsa = true` mới ký theo giờ máy tính, kèm `ghi_chu_gio`. Khác nhánh (tự rơi về giờ máy tính).
- Kiểm lại sau ký: nhận `ValidTrusted`, `RevocationUnknown`, và `NoTimestamp` khi đã chọn ký theo giờ máy tính; `InvalidSignature` / `NotApplicable` / `ModifiedAfterSigning` luôn bị từ chối và **không ghi file ra** (kiểm trước khi ghi). `yeu_cau_tin_cay` tắt cho test bằng CA thử.
- Không gọi `add_ltv` (B-LT ngoài phạm vi, quyết định 8).
- Hạn 30 s chỉ áp ở lệnh ký trong lô, sau `kiem_tra_truoc` (người dùng còn nhập PIN trong middleware ở ký thử, không bị hạn).
- Đổi README `apps-script` (đoạn "thêm chức năng mới") chưa làm để khỏi xung đột khi gộp nhánh Scan Canon; nên thêm một lần khi gộp, nhớ mã `ky_so`.
- Khi `kiem_tra_truoc` / `mo` sai PIN đã lưu: trả lỗi, giao diện gọi lại `mo_khoa` (lúc đó đã xoá PIN nên sẽ hỏi). Không tự hỏi lại trong cùng một lần gọi.

Cho phase giao diện: `lo::mo_khoa::mo_khoa` (trước `license.bat_dau`) → `lo::chay::chay_nen(yc, khoa, chuoi = intermediates_for(cert), Some(TsaClient::new(&cfg.tsa)), con_cam = nguon.con_cam(thumbprint), license, lan)` → đọc `LoNen.nhan`; nút Tạm dừng / Tiếp tục / Dừng qua `LoNen.dieu_khien`; sau cắm lại token gọi `mo_khoa` rồi `tiep_tuc_voi_khoa`. Hiển thị `TongKet.ghi_chu_gio`, `loi_chung` + hỏi `can_hoi_khong_tsa`. Gọi `YeuCauLo::kiem_tra()` trước (font / ảnh). Nối `ViecDangChay.ky_so` khi màn có lô đang chạy.
