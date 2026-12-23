# Phase 3 – Chọn mô hình trong Cấu hình Tách

## Bối cảnh

- Cấu hình: `sohoa-sm/src/chung/cau_hinh.rs` (`quet_tach`, `tu_nghi_tach`; `cau_hinh_phan_tich()` ở ~dòng 1318 đổ sang `CauHinhPhanTich`).
- Giao diện: `sohoa-sm/src/chuc_nang/cau_hinh/gui/hop_cau_hinh/than_tach.rs` (ô "Đọc chữ đầu trang" + ô từ khoá, dòng ~138–170).
- Mẫu giao diện tải: thẻ Xoá ghim `xoa_ghim/gui/the_cau_hinh.rs` (thanh tiến độ, Tải / Chọn file / Huỷ, lỗi đỏ).

## Yêu cầu

- Dưới ô từ khoá: dòng "Mô hình đọc chữ" = combo `Có sẵn (nhanh)` + các gói đã cài, kèm nút `Tải…` và `Nhập gói…`.
- `Tải…` mở danh sách gói từ máy chủ (phase 4): tên, dung lượng, giấy phép, đã cài / có bản mới; bấm Tải → tiến độ, huỷ được.
- `Nhập gói…`: chọn file `.zip` (chứa `mo_ta.json` + file) → giải nén vào thư mục tạm, kiểm như phase 2, đạt mới chuyển vào `mo_hinh/chu/<ma>/`.
- Gói đang chọn bị xoá / hỏng → combo hiện "Có sẵn" + dòng cảnh báo; không chặn Tách.
- Tooltip nêu đánh đổi: mô hình tiếng Việt đúng dấu hơn nhưng Tách chậm hơn (~0,9 s so với 0,2 s/trang/lõi), kết quả Nghi cắt như nhau.

## File

- `chung/cau_hinh.rs`: thêm `mo_hinh_chu: String` ("" = nhúng) vào `CauHinh`, `CauHinhPhanTich`, đọc/ghi cấu hình (thiếu khoá = "").
- `phan_tich_trang.rs`: thêm trường vào `CauHinhPhanTich` + `Default`.
- `than_tach.rs`: combo + nút; trạng thái tải giữ trong struct hộp cấu hình (như `mo_hinh: Option<TaiMoHinh>` của Xoá ghim).
- Dùng `zip` (đã có trong Cargo.toml) để giải nén.

## Kiểm

- Unit: đọc cấu hình cũ không có khoá → ""; giải nén zip thiếu `mo_ta.json` / có đường dẫn `../` → từ chối.
- Build `--profile thu`, mở Cấu hình Tách: combo, tải, huỷ, nhập gói hỏng.

## Rủi ro

Zip độc (zip-slip, quá lớn): chỉ nhận tên file phẳng có trong `mo_ta.json`, giới hạn tổng ≤ 200 MB.
