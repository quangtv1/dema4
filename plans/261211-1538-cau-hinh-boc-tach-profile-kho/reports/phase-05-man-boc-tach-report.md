# Phase 5 — Màn Bóc tách chạy theo Profile

Branch: `worktree-agent-ae2a6aeeaf0b1f298`. Build `cargo build --release`: 0 lỗi. Không chạy test, không chụp màn hình (theo yêu cầu).

## Theo từng yêu cầu

1. Ô Profile liệt kê profile `dung=true`, ★ mặc định đứng đầu; nhớ lựa chọn qua `profile_chon` (`bt_profile_chon`, chỉ thêm 1 trường ở `chung/cau_hinh.rs`). "Kiểm tra" thử mọi mô hình đang bật của profile (kết quả "Đã kết nối / Lỗi kết nối (k/n)" trong ô, rê chuột xem từng mô hình). DONE.
2. Không còn chọn thư mục lúc chạy. Nguồn máy mở thẳng; nguồn kho đồng bộ bằng `DongBoNen` hiện có, nạp lần lượt, không xoá danh sách nguồn khác. Thư mục trống → "Profile chưa có thư mục — Sửa profile" + nút mở Cấu hình (`mo_cau_hinh`). DONE.
3. Profile có mô hình `la_lo` → luồng lô cũ (`gui_lo`, dùng `cau_hinh_lo()/model_dung()` của mô hình đó). Còn lại → `chay_nhom` với 1 `ThanhVien` cho mỗi mô hình bật (ket_noi/anh/song_song/trọng số), xử lý `SuKien::LoaiMoHinh`. Thanh đáy cộng token; nút +/- chỉnh mô hình đầu; Dừng đặt cờ chung và huỷ nhịp mọi thành viên. DONE.
4. Nhiều nguồn = hàng đợi chạy từng thư mục bằng luồng 1-thư-mục (kết quả theo id, sao lưu, Gần đây vẫn theo thư mục). `LanChayProfile` bao ngoài: đúng 1 lượt license (trừ sau khi nạp nguồn), 1 tin trạm, 1 Excel gộp, 1 tổng kết; luồng trong không trừ lượt / gửi tin / ghi Excel. DONE.
5. Excel: 1 nguồn dùng `mau_ten_excel` (`{nguon}`,`{profile}`,`{ngay}`) trong `thu_muc_excel` (trống → cạnh thư mục nguồn; nguồn kho → Desktop). ≥2 nguồn: `<thu_muc_excel>/<tên profile>_<yyyymmdd_HHMM>.xlsx`, 1 sheet, cột đầu "Nguồn"; tên chốt lúc bắt đầu, lưu ở `.boc_tach_lan_chay.json` trong thư mục Excel nên chạy lại file lỗi / sửa tay / đọc lại ghi cùng file. Ký tự cấm → `_`. DONE.
6. Mỗi SheetProfile bật có 1 writer. 1 nguồn: tab = tab khai hoặc tên thư mục. ≥2 nguồn: 1 tab (tab khai hoặc tên profile) có cột "Nguồn"; mỗi lần ghi định kỳ/cuối dựng lại toàn bộ dòng mọi nguồn rồi ghi cả tab. Giao thức Apps Script giữ nguyên. DONE.
7. "Chạy lại file lỗi": `KeHoach.chay_lai_loi` → không lấy lượt license, ghi lại đúng file Excel đã ghi. DONE.
8. Lô nhiều nguồn: PARTIAL. Lô gửi / nhận theo từng nguồn đang xem (đổi nguồn rồi gửi lô tiếp); Excel/Sheet vẫn gộp mọi nguồn. KHÔNG gộp nhiều nguồn vào một lô Gemini (chưa làm, không làm giả).
9. Mở từ Gần đây / kéo thả / menu / Scan: chạy bằng profile mặc định. LỆCH nhẹ: thư mục đó là NGUỒN DUY NHẤT của lần mở (không giữ các nguồn khác của profile), profile không bị sửa. Scan Canon không đổi. PARTIAL (theo hướng đơn giản hơn).
10. Kết quả theo file, ReOCR, Thử đọc (mô hình thường đầu tiên của profile; profile chỉ lô → Gemini thường đầu tiên trong Kho; không có thì nút tắt), nhập lô, sao lưu: giữ cho profile 1 nguồn. DONE theo thiết kế, chưa kiểm bằng chạy thật.

## Tệp
Mới: `core/lan_chay.rs`, `gui/chon_profile.rs`. Sửa: `chung/cau_hinh.rs`, `core.rs`, `core/excel.rs`, `gui.rs`, `gui/nguon_kho.rs`, `gui/kieu_red_hat.rs`, `gui/truong.rs`, `gui/ket_qua.rs`, `gui/ket_qua/{chay,lo,bang_day,bo_cuc_rh,hop_rh}.rs`.

## Còn lại / lưu ý
- Test cũ tham chiếu `ncc`/`chon_thu_muc`/menu nguồn (gui.rs, nguon_kho.rs, `app/tests/*`) chưa sửa; không nằm trong build release, cần dọn khi chạy test.
- Mã chết còn lại ở `nguon_kho.rs` (menu_nguon, o_duong_dan_kho, doc_duong_dan_kho…) và `rong_nguon`, `nut_x`; chỉ cảnh báo dead-code.
- Kéo thả (`app/mod.rs`) chỉ mở khi `thu_muc` trống — file đó không thuộc phạm vi.
- Chưa kiểm chạy thật (không mở app theo yêu cầu).
