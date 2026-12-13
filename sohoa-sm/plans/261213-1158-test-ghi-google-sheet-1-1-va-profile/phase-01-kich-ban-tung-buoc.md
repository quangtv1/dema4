# Kịch bản test từng bước

Chung cho mọi kịch bản: nguồn `gs://saomai/610` (51 PDF), mô hình Gemini 2.5 flash, Metadata "Văn bản hành chính".
Thư mục Drive: Shared drives/SaoMaiV2/sohoa-sm (Cấu hình › Kho đám mây › Tài khoản Google phải đang chọn thư mục này).
Khoá dòng trên Sheet: cột Đường dẫn = `saomai/610/610.N.pdf`.

## Sheet tạo sẵn (trong sohoa-sm)
| Tên | Dùng cho | Link | Có sẵn |
|---|---|---|---|
| TEST_A_1-1_sheet_co_san | A1, A2 | https://docs.google.com/spreadsheets/d/1DlBzSCQtQqcefgqLJCMK9uo9EnjrXOV9sHPOr9ZrItk/edit | tab "Tab cũ (giữ nguyên)" |
| TEST_C_profile_sheet_chi_dinh | C1, C2 | https://docs.google.com/spreadsheets/d/1gfd_K3EYrC01nJ3vjboArE3bcoh8gfgDttf5yY2cioE/edit | tab "Tab cũ (giữ nguyên)" |
| TEST_C3_profile_tron_tab_610 | C3 | https://docs.google.com/spreadsheets/d/1wBVJeNdChjYYushORJPQS_uHgyHA8tUAWK4zLjQA8hA/edit | tab `610`: 610.1–610.2 OK, 610.3 Lỗi, 610.4 trống, 610.5 Kém, cột "Ghi chú người duyệt" |

## Chuẩn bị "chạy lại" (Claude làm trên Sheet sau mỗi lần chạy từ đầu)
- 610.10, 610.11 → Trạng thái `Lỗi`
- 610.12 → Trạng thái trống
- 610.13 → xoá cả dòng
- 610.14 (OK) → thêm cột "Ghi chú người duyệt" = `GIỮ NGUYÊN`
Kỳ vọng: ô Kết quả báo "Đọc 4 file chưa OK trên Sheet", chạy đúng 4 file.

## Chế độ 1-1 (Chọn mô hình = Mặc định)
Chuẩn bị: mô hình = Gemini 2.5 flash; Thư mục PDF = kho `gs://saomai/610`.

- **A0 — Sheet mới, từ đầu**: Kết quả › "Google Sheet mới" → Bắt đầu.
  Kỳ vọng: 1 Sheet mới `<tên>_<ngày giờ>` trong sohoa-sm, tab `610`, 51 dòng.
- **A0r — Sheet mới, chạy lại**: Claude sửa Sheet của A0 → Kết quả › chọn Sheet A0 trong "Ghi tiếp vào Sheet lần trước"
  → bấm "Đọc 4 file chưa OK trên Sheet". Kỳ vọng: không tạo Sheet mới, chỉ 4 dòng đổi.
- **A1 — Sheet có sẵn, từ đầu**: Kết quả › "Google Sheet có sẵn…" → dán link TEST_A, tab để trống → Lưu → Bắt đầu.
  Kỳ vọng: thêm tab `610` 51 dòng, "Tab cũ (giữ nguyên)" không đổi.
- **A2 — Sheet có sẵn, chạy lại**: Claude sửa tab `610` của TEST_A → ô Kết quả "Đọc 4 file chưa OK" → bấm.

## Chế độ profile
Tạo 2 profile ở Cấu hình › Bóc tách (cùng nguồn kho `gs://saomai/610`, mô hình Gemini 2.5 flash, loại Văn bản hành chính):
- `TEST tạo mới`: bước 3 Google Sheet = "Tạo Sheet mới mỗi lần chạy (mặc định)".
- `TEST chỉ định`: bước 3 Google Sheet = "Ghi vào Sheet chỉ định" = link TEST_C, tab trống.

- **B1 — tạo mới, từ đầu**: chọn `TEST tạo mới` → Bắt đầu. Kỳ vọng như A0.
- **B2 — tạo mới, chạy lại**: Claude sửa Sheet B1 → Kết quả › Sheet B1 (Ghi tiếp vào Sheet lần trước) → "Đọc 4 file chưa OK".
- **C1 — chỉ định, từ đầu**: chọn `TEST chỉ định` → Bắt đầu. Kỳ vọng như A1 trên TEST_C.
- **C2 — chỉ định, chạy lại**: Claude sửa tab `610` TEST_C → "Đọc 4 file chưa OK".
- **C3 — trộn tab có sẵn**: profile `TEST chỉ định` → Kết quả › "Dán link Sheet khác…" = link TEST_C3 → ô báo
  "Đọc 49 file chưa OK" (51 − 2 dòng OK) → bấm.
  Kỳ vọng: 610.1, 610.2 giữ nguyên cả "DỮ LIỆU CŨ" lẫn ghi chú; 610.3–610.5 bị thay (ghi chú giữ); thêm 46 dòng cuối;
  tổng 51 dòng, không trùng.

## Claude kiểm sau mỗi bước
Đọc Sheet / Drive: số dòng, trùng khoá, Trạng thái, tab cũ, số Sheet mới trong sohoa-sm, dòng OK không đổi từng ô.
Ghi kết quả vào `reports/`.
