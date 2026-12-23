# Phase 7 – Nút PDF/A ở hộp Xem lớn: khung dòng + chọn / chép chữ

## Bối cảnh

- Hộp Xem lớn 1 trang: `chuc_nang/tach_van_ban/gui/phong_to.rs` (hàng đầu: … nhóm Xoá ghim · zoom `− x% +` · Hiển thị ▾ · ✕,
  vẽ bằng `right_to_left` ở ~dòng 501–515). Mở hộp → bút Xoá ghim bật sẵn (`xoa_ghim::CongCu`, mặc định `But`).
- Ảnh trang: `anh_da_sua::lay_anh` (ảnh đã sửa nếu có Xoá ghim), vẽ xoay theo `t.sua.goc` (`anh_nho::ve_xoay`).
- Lớp chữ sẵn có: MuPDF `Page::to_text_page()` → `blocks/lines` có `bounds` (toạ độ trang).

## Yêu cầu

1. Nút **PDF/A** (nút bật/tắt, cùng kiểu `nut_svg`) đặt ngay bên trái nút `−` của nhóm zoom. Tooltip: "Lớp chữ: xem khung dòng,
   chọn và chép chữ (Ctrl+C)".
2. Bật:
   - Lưu công cụ Xoá ghim đang dùng, chuyển `CongCu::Tat` → chuột là **chọn chữ**, không vẽ / xoá. Nhóm Xoá ghim mờ đi.
   - Trang có lớp chữ (`lop_chu::co_chu`) → lấy dòng từ `to_text_page`, đổi toạ độ trang → điểm ảnh hiển thị.
   - Không có → chạy `doc_ca_trang` (phase 5) ở **luồng nền** trên ảnh trang đang xem; trong lúc chờ hiện "Đang đọc chữ…"
     ở góc vùng ảnh. Chưa có gói → xem mục 2a.
   - Vẽ khung từng dòng: viền mảnh 1 px, xanh nhạt (vd `#7CB7F0`, alpha ~180), không tô nền.
2a. **Chưa có mô hình tiếng Việt** (độc lập với ô "Tạo PDF 2 lớp" — nút PDF/A không cần ô này bật):
   - Trang **có** lớp chữ → chạy bình thường, không báo gì (không cần mô hình).
   - Trang **không có** lớp chữ → dải thông báo ở mép trên vùng ảnh (không phải hộp thoại, không chặn xem / gán nhãn):
     "Trang này chưa có lớp chữ. Cần tải mô hình đọc chữ tiếng Việt (8,1 MB) — tải 1 lần, sau dùng ngoại tuyến."
     + nút **Tải** · **Chọn file…** (nhập gói zip).
   - Không tự tải khi chưa bấm. Không tải thì chế độ chọn vẫn bật, trang không có khung; sang trang có lớp chữ vẫn chạy.
   - Đang tải: thanh tiến độ "x,x / 8,1 MB" + **Huỷ** trong dải đó; vẫn xem / đổi trang được. Tải xong → tự đọc trang
     đang xem, dải biến mất, toast "Đã tải mô hình đọc chữ".
   - Lỗi mạng / sai SHA / tự thử trượt → dải chuyển đỏ, nêu lý do + **Thử lại** · **Chọn file…**.
   - Tooltip nút PDF/A khi chưa có mô hình: thêm dòng "Trang chưa có lớp chữ cần tải mô hình tiếng Việt (8,1 MB)".
   - Trạng thái tải **dùng chung toàn app** (một `TaiMoHinh` cho gói `GOI_PDF_2_LOP`, giữ ở `goi_mo_hinh_chu`): tải ở
     hộp Xem lớn thì Cấu hình Tách thấy "đã có", và ngược lại; không bao giờ 2 lượt tải cùng lúc. Đóng hộp khi đang tải →
     vẫn tải tiếp ở nền.
3. Chọn:
   - Bấm 1 dòng → chọn dòng đó; kéo chuột → chọn mọi dòng từ dòng bắt đầu tới dòng đang trỏ theo thứ tự đọc;
     Shift+bấm → mở rộng; Ctrl+A → cả trang.
   - Dòng đã chọn tô nền xanh trong suốt (kiểu bôi đen văn bản).
   - Ctrl+C / chuột phải "Chép" → chữ các dòng chọn, nối `\n`, vào clipboard (`ctx.copy_text`). Toast "Đã chép n dòng".
4. Sang trang khác (‹ ›, phím, cột ảnh nhỏ) khi đang bật → bỏ chọn, lấy / đọc lại khung cho trang mới. Kết quả đọc cache
   theo (trang, mã sửa, góc) trong phiên hộp, quay lại trang cũ hiện ngay. Đọc sẵn trang kế khi rảnh (ưu tiên thấp).
5. Tắt nút / đóng hộp / Esc (khi không còn gì khác để đóng) → khôi phục công cụ Xoá ghim cũ, bỏ khung.
6. Đúng ở mọi mức zoom và góc xoay 0/90/180/270 (khung xoay cùng ảnh).

## File

- Tạo `chuc_nang/tach_van_ban/gui/phong_to/lop_chu_xem.rs`: trạng thái (`bat`, `cong_cu_cu`, cache dòng, việc nền, vùng chọn),
  lấy dòng từ lớp chữ sẵn có / chạy OCR nền, vẽ khung + vùng chọn, xử lý chuột / phím / chép.
- Sửa `phong_to.rs`: nút PDF/A cạnh zoom, gọi vẽ lớp sau `ve_xoa_ghim::ve_lop` (khi bật thì không gọi phần vẽ / nhận chuột của Xoá ghim), đổi trang → báo lớp.
- Sửa `phong_to/phim.rs`: Ctrl+C, Ctrl+A khi bật.
- Thêm icon `pdfa` vào bộ icon SVG (`giao_dien/icon_svg.rs`) hoặc nút chữ "PDF/A" nếu icon không rõ.

## Kiểm

- Unit: đổi toạ độ trang → hiển thị với 4 góc xoay; chọn theo kéo (dòng đầu > dòng cuối vẫn đúng); chuỗi chép nối `\n`.
- Unit: chưa có gói + trang có lớp chữ → không báo; chưa có gói + trang không có lớp chữ → trạng thái `CanTaiGoi`; 2 nơi gọi tải → 1 việc nền.
- Thủ công: xoá thư mục gói, mở Xem lớn, bật PDF/A trên trang scan → hiện dải thông báo; Tải → khung hiện; Cấu hình Tách thấy đã có mô hình.
- Thủ công: trang có lớp chữ (PDF OCRmyPDF) → khung khớp chữ; trang không có → "Đang đọc chữ…" rồi hiện khung; chép dán vào Notepad đúng dấu.

## Rủi ro

- Đọc cả trang ~2 s → luôn ở luồng nền, đổi trang giữa chừng thì bỏ kết quả cũ (so khoá trang).
- Lớp chữ sẵn có lệch so với ảnh (OCR cũ, trang đã xoay) → dùng cùng phép biến đổi với `lop_chu::ma_tran`.
- Xung đột phím với Xoá ghim / gán nhãn (Ctrl+A, Del) → khi bật, phím chọn chữ được ưu tiên, các phím nhãn S/I/B vẫn chạy.
