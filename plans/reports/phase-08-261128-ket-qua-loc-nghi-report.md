# Phase 08 — Lọc Nghi + phóng to + 3 sửa kèm theo: kết quả

Nhánh `xg-p08`. `cargo test --release`: 566 passed, 0 failed, 60 ignored (có sẵn). `cargo clippy --release --all-targets`: không cảnh báo mới ở file đã sửa.

## Đã làm (dưới `dema4_rs/src/chuc_nang/xoa_ghim/`)

- `gui/loc_nghi.rs` (mới): `LocNghi` (bộ lọc Tất cả / Nghi trắng / Nghi xoay, dữ liệu Nghi đọc nền, lưới, thanh hỏi, phím, hoàn tác riêng), `BamDup` (tự nhận bấm đúp), hộp Scan hướng, hộp AI layout, tab lọc `tab_loc_xg`, tiêu đề Nghi.
- `gui/phong_to.rs` (mới, ~200 dòng): hộp phóng to mỏng của Xóa ghim (không đụng vỏ của Tách).
- Sửa: `gui.rs` (trạng thái `loc_nghi`, `phong_to`; điểm gọi `cap_nhat_nghi`, `hop_quet`, `hop_ai_layout`, `hop_phong_to`, `day_yeu_cau_anh`; Space; chặn phím chính khi hộp mở), `gui/khung_trang.rs` (tab lọc đầu trái Gốc rộng đúng cột ảnh nhỏ, bỏ bộ đếm (x/y) riêng, lưới Nghi thay Gốc | Đích, bấm đúp ảnh nhỏ / trang Gốc, ⤢ trên trang Gốc), `gui/thanh_tren.rs` + `gui/thanh_mini.rs` (nút Scan hướng sau Xoá vẽ + biểu tượng `Hinh::Quet`; AI layout chưa có mô hình → hộp tải tại chỗ), `gui/sua_vung.rs` (`BoVung::thay_thao_tac_rieng`), `gui/hop.rs` (5 dòng trợ giúp), `gui/chay.rs` (`bo_qua`), `gui/ve_vung.rs` (sửa 3).
- Lõi: `loi/lo.rs` (`doc_nghi_chi_tiet`, `ids_nguon_goc`, `DuLieuNghi`, `DA_GHI_DE_TRUOC`), `loi/quet.rs` (ghi `QUET` cho mọi file đã quét trọn lượt).

## Hành vi

- Scan hướng: luôn chạy `PhienQuet`. Hộp "Đang quét hướng trang…": thanh tiến độ, "file i/N · trang j" (ước từ số trang đã xử lý + số trang từng file), "Nghi trắng: a · Nghi xoay: b", "dùng lại từ bộ nhớ: K trang", Dừng. Xong: tiêu đề "Xong: a trang Nghi trắng · b trang Nghi xoay", tự chọn bộ lọc Nghi đầu tiên còn trang (trắng trước), nút Đóng. Dữ liệu cuối được đọc lại trước khi báo Xong.
- Mô hình: mô hình hướng **nhúng sẵn trong exe** nên Scan hướng không bao giờ thiếu mô hình; phần "tải ngay trong hộp, không nhảy Cấu hình" áp cho AI layout (hộp "AI layout — nhận diện khối chữ, bảng": Tải mô hình (37,5 MB), tiến độ, Huỷ; có mô hình thì tự bật AI layout).
- Tab lọc: "Tất cả (x/y)" · vạch · "Nghi trắng (N)" · "Nghi xoay (N)"; mục Nghi mờ + tooltip "Bấm Scan hướng để quét" khi chưa file đã tick nào có `QUET`.
- Lưới: ô vuông, ảnh theo xoay hiện tại, viền đứt vàng / cam, nhãn "Trắng?" / "90°?", "HS_002 · tr.2", ⤢ khi rê, Ctrl+cuộn và − + đổi cỡ, chọn kiểu Explorer qua `chuot_luoi`, ← → ↑ ↓ Home End PageUp PageDown, Ctrl+A, Esc, rỗng → "Không còn trang … ".
- Thanh hỏi (`thanh_hoi`): Nghi trắng "Trang X gán nhãn: [Trắng (B)] [Nội dung (C)] [Xong (Enter)] còn N trang" (mặc định Trắng, B / C chỉ chọn, Enter áp + sang trang kế, nhãn về Trắng); Nghi xoay "[1. Xoay thử (Enter)] → [2. Đúng rồi, tiếp]" với nút xanh đổi theo trang đã chỉnh, "R xoay tay · C về như cũ · còn N trang". Chọn nhiều trang áp cả nhóm. Ctrl+Z hoàn tác (lịch sử riêng, 200 bước).
- Duyệt ghi `DUYET_FILE` và thao tác xoay riêng của file (file đang xem qua `BoVung::thay_thao_tac_rieng`, file khác ghi thẳng `VungFile`), rồi `doc_trang_thai()`.
- Phóng to: bấm đúp tự nhận (2 lần nhấn trái không phím phụ, cùng ô / ảnh nhỏ / trang Gốc, ≤ 400 ms, ≤ 6 px; không đang vẽ vùng), ⤢ hiện khi rê (ô lưới và trang Gốc), Space. Tiêu đề "HS_001.5" (Nghi: "… · Nghi xoay i/n"); ← → (Tất cả: trong file, màn chính theo trang; Nghi: trong bộ lọc); + − 60–200 %; Esc / nền / nút đóng; trong Nghi có thanh hỏi + phím như lưới và tự sang trang kế (hết → đóng); Tất cả: R / Shift+R; trang Trắng ghi "Trắng — bỏ khi xuất".
- `YeuCauDuyet`: `cap_nhat_nghi` lấy `take()` mỗi khung hình → `dat_loc`.

## 3 sửa kèm theo

1. **Chặn Thực hiện chỉ với file đã Scan ở Xóa ghim**: `lo::doc_nghi_chi_tiet` chỉ tính nhóm Nghi khi có bản ghi `QUET`. Để "đã quét" luôn thành bản ghi dù mọi trang lấy từ Tách, `PhienQuet` giờ ghi `QUET` (chỉ thông tin trang, không chép kết quả Tách) cho mọi file có trang khi quét trọn lượt (dừng giữa chừng chỉ ghi file đã có kết quả mới). Test: `chi_chan_thuc_hien_khi_file_da_scan_huong_o_xoa_ghim`, `doc_nghi_theo_ket_qua_quet…` (Tách có kết quả, không `QUET` → không chặn), test quét sửa kỳ vọng.
2. **Ghi đè cộng dồn**: `lo::chay_thao_tac`: đích = nguồn và id nội dung nằm trong bảng kết quả của nhật ký (= kết quả lần chạy trước) → `Err(DA_GHI_DE_TRUOC)`, file không bị đụng. `chay.rs` xếp vào `bo_qua` (không phải lỗi, không tính lượt); hộp kết quả có dòng "N file: a.pdf … — đã ghi đè trước đó — bỏ qua để tránh xoay / bỏ trang lần nữa"; chạy toàn bỏ qua thì tiêu đề "Không có file nào được xử lý — N file đã ghi đè trước đó, bỏ qua". Test `lo`: `ghi_de_file_da_ghi_de_truoc_bi_bo_qua_khong_xoay_lan_nua` (byte không đổi, 90° không thành 180°, file thay nội dung thì chạy lại, không ghi đè thì chạy lại bình thường) + GUI `ghi_de_lan_hai_bo_qua_…`.
3. **Frame ▾ trên trang xoay 90°**: `ve_vung::kho_cat_mm(t)` đổi rộng ↔ cao khi trang xoay lẻ; dùng ở `ty_khoa` và `ap_kho_cat`. Test `frame_a4_doc_theo_chieu_hien_thi_khi_trang_xoay_90` (A4 dọc trên trang A4 xoay 90° → khung ≈ 1 : 1 theo trang, 297 × 210 mm, "A4 ngang" khi phủ cả trang) + `bien_hinh::ty_le_khung_…` cập nhật.

## Kiểm thử mới (kittest, không GPU, không chụp màn hình)

`gui::tests::nghi`: scan thật (PDF thật 2 file × 4 trang) → hộp tiến độ → "Xong: 4 trang Nghi trắng · 2 trang Nghi xoay" → tự vào Nghi trắng → B+Enter → trang kế → C+Enter → Enter ×2 → đếm 0 → "Không còn trang Nghi trắng" → tab lọc chọn Nghi xoay → Enter (xoay thử, ghi 270°) → Enter (xác nhận) → … đếm 0 (file khác ghi vào kho) → Ctrl+Z → quét lại báo "dùng lại từ bộ nhớ: 8 trang"; Ctrl+A + Enter áp cả loạt + Ctrl+Z hoàn tác cả loạt; bấm đúp mở phóng to ở ảnh nhỏ / trang Gốc / ô lưới, ⤢ ở trang Gốc và ô, Space, Esc, ← → theo bộ lọc, lệch > 6 px và quá 400 ms không mở; hộp phóng to ở Tất cả (R xoay) và Nghi (Enter sang trang kế, hết → đóng); `YeuCauDuyet` đổi bộ lọc; tab lọc "Tất cả (1/2)", không còn "(x/y)" riêng, mục Nghi không chọn được trước khi quét. Test cũ sửa: `con_nghi_chua_duyet…` (màn lấy `yeu_cau_duyet` ngay → kiểm bộ lọc), `thanh_cong_cu_mot_hang…` (thêm nút Scan hướng, gom lỗi thay vì dừng ở lỗi đầu).

## Lệch / lưu ý

- Thanh công cụ vừa khít ở mọi chế độ nên thêm nút Scan hướng làm tràn ~32 px ở 1840: thanh nghiêng co lại tự động (tối thiểu 24 px, đo hàng ở khung trước) thay vì đổi ngưỡng chế độ; chưa nhìn bằng mắt.
- Hoàn tác duyệt có lịch sử riêng trong bộ lọc, **không** thêm phần duyệt vào `Buoc` của `BoVung` như phase file ghi (duyệt trải nhiều file; `BoVung` chỉ giữ 1 file). Ctrl+Z ở Tất cả vẫn là `BoVung`.
- ⤢ vẽ bằng nét (phông không có glyph); không dùng ✓ / ✕ trong chữ.
- Không chạy tay app, không chụp màn hình (theo yêu cầu). Chưa chạy `kiem_thu_tai`.
- Ngưỡng Nghi lấy từ `chung::cau_hinh::doc()` mỗi lần đọc nền (như `bam_chay`); test kittest dựa vào cấu hình mặc định của máy chạy.
