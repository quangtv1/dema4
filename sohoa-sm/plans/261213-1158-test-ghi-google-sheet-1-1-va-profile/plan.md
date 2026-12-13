# Kế hoạch test: Bóc tách ghi Google Sheet (1-1 và profile), chạy từ đầu và chạy lại

Trạng thái: chờ duyệt · Ngày: 2026-12-13

## Dữ liệu chung
- Nguồn: `gs://saomai/610` (kho, mô hình đọc thẳng URL, không tải về)
- Mô hình: Gemini 2.5 (cần chốt flash hay pro)
- Thư mục Drive cho Sheet mới: Shared Drives/SaoMaiV2/sohoa-sm (Cấu hình › Kho đám mây › Tài khoản Google)
- Ghi bằng tài khoản Google đã đăng nhập trong app

## Cách app chạy (đọc từ code)
- Khoá dòng trên Sheet = cột **Đường dẫn** (`gs://saomai/610/<file>.pdf`). Ghi lại = trộn với tab hiện có: dòng cùng khoá
  thay tại chỗ, dòng không đổi giữ nguyên, file chưa có thêm cuối, cột người dùng tự thêm giữ nguyên (`core/tron_sheet.rs`).
- Trạng thái chỉ `OK` là xong; trống / Lỗi / Kém… = cần đọc lại.
- Tab mặc định = tên thư mục nguồn (`610`), trừ khi profile khai tab.
- Sheet tạo mới: tên `{profile}_{ngaygio}`, tìm theo tên trong thư mục Drive, có rồi thì ghi tiếp, chưa có thì tạo.
  Mỗi lần chạy (khác phút) tạo Sheet mới; muốn ghi tiếp Sheet cũ thì chọn "Ghi tiếp vào Sheet lần trước" trong ô Kết quả.
- Lệnh **"Đọc n file chưa OK trên Sheet"** chỉ có ở ô Kết quả chế độ profile.

## Điểm vướng phát hiện khi rà code
1. Chế độ 1-1: ô Kết quả › Google Sheet… chỉ dán link Sheet có sẵn, **chưa có tạo Sheet mới**.
2. Chế độ 1-1: **chưa có lệnh chạy lại dòng chưa OK theo Sheet**. Bấm chạy lại sẽ chạy theo kết quả trên máy, không theo cột Trạng thái.
→ Cần quyết: bổ sung hai việc này cho 1-1 trước khi test, hay test 1-1 ở phạm vi hiện có.

## Ma trận test

| Mã | Chế độ | Sheet đích | Lần chạy | Kỳ vọng chính |
|---|---|---|---|---|
| A1 | 1-1 | Sheet có sẵn S1 (1 tab cũ tên khác) | Từ đầu | Thêm tab `610`, tab cũ không đổi, đủ N dòng |
| A2 | 1-1 | S1 | Chạy lại sau khi sửa vài dòng thành Lỗi | Theo vướng (2): ghi rõ hành vi thực tế |
| B1 | Profile, tạo mới (mặc định) | Sheet mới trong sohoa-sm | Từ đầu | Tạo 1 file `{profile}_{ngaygio}` đúng thư mục, tab `610`, N dòng OK |
| B2 | Profile, tạo mới | Ghi tiếp Sheet của B1 | Chạy lại dòng chưa OK | Chỉ đọc file chưa OK, không tạo Sheet thứ 2 |
| C1 | Profile, chỉ định | Sheet có sẵn S2 (1 tab cũ) | Từ đầu | Thêm tab `610`, tab cũ không đổi |
| C2 | Profile, chỉ định | S2 | Chạy lại dòng chưa OK | Như B2 trên S2 |
| C3 | Profile, chỉ định | S2 có sẵn tab `610` (dữ liệu cũ + cột ghi chú tự thêm) | Từ đầu | Trộn: không mất cột ghi chú, không trùng dòng |

Chuẩn bị dữ liệu cho "chạy lại" (B2, C2, A2) trên Sheet trước khi chạy:
- 2 dòng: Trạng thái → `Lỗi`
- 1 dòng: Trạng thái → trống
- 1 dòng: xoá hẳn khỏi tab
- 1 dòng OK: thêm chữ vào cột ghi chú tự thêm (kiểm giữ nguyên)
→ Kỳ vọng menu báo "Đọc 4 file chưa OK", chạy đúng 4 file.

## Kiểm sau mỗi bước (đọc Sheet bằng Google Sheets / Drive)
- Số dòng dữ liệu = số PDF trong `gs://saomai/610`, không trùng Đường dẫn
- Đường dẫn dạng `gs://saomai/610/...`, Trạng thái OK ở file đọc tốt
- Chạy lại: dòng OK giữ nguyên từng ô (kể cả ghi chú), 4 dòng được thay đúng chỗ, dòng bị xoá thêm cuối
- Drive: đúng 1 Sheet mới mỗi lần chạy từ đầu (B1), không sinh Sheet thừa ở B2
- Tab cũ của Sheet có sẵn không bị đổi
- Định dạng tab: tiêu đề đậm nền xám, bộ lọc

## Cách chạy
- Bấm trong app (bạn hoặc tôi hướng dẫn từng bước), tôi đọc Sheet / Drive sau mỗi bước để đối chiếu, ghi kết quả vào
  `reports/`.
- Chi phí: khoảng 7 lần chạy, mỗi lần N file (lần chạy lại chỉ 4 file). Cần biết N để ước tính.

## Câu hỏi còn mở
1. Gemini 2.5 flash hay pro? Gửi trực tiếp hay theo lô?
2. Hai vướng ở chế độ 1-1: bổ sung trước khi test, hay test như hiện tại?
3. Sheet có sẵn S1 / S2: dùng file nào (link)? Hay để tôi tạo sẵn trong sohoa-sm?
