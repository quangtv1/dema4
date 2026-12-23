# Phase 4 – Danh sách gói trên GitHub + gói tiếng Việt đầu tiên

## Yêu cầu

- Kho công khai `quangtv1/xoaghim`, thư mục `resources/models/chu/` (tải qua raw.githubusercontent.com như mô hình Xoá ghim).
- `resources/models/chu/danh_sach_goi_chu.json`: mỗi gói = `mo_ta` (như phase 2) + `url` từng file. App chỉ đọc khi cần
  (bấm `Tải…`, hoặc bật Tạo PDF 2 lớp / nút PDF/A mà chưa có gói) — không đọc ngầm lúc mở app.
- Không ký danh sách (đã chốt). Mỗi file vẫn kiểm cỡ + SHA-256 ghi trong danh sách; nạp xong phải qua tự thử (phase 2).
- Phát hành gói mới = thêm file + một mục vào danh sách, không phát hành bản app.
- Gói đầu tiên: `vi-v5-mobile-dekthedev` (8.068.048 byte, từ điển 3 KB, `bgr: true`, `dau_cach_cuoi: true`, cao 48).
- Hằng `GOI_PDF_2_LOP = "vi-v5-mobile-dekthedev"`: gói mà Tạo PDF 2 lớp và nút PDF/A dùng (phase 5–7).

## File

- `tools/goi_mo_hinh_chu.py`: nhận `.onnx` + từ điển + thông số → tạo thư mục gói, `mo_ta.json` (tự tính cỡ + SHA-256), `.zip` để nhập tay, và in mục cho danh sách.
- Kho `quangtv1/xoaghim`: `resources/models/chu/vi-v5-mobile-dekthedev/{doc.onnx, tu_dien.txt, LICENSE}`, `danh_sach_goi_chu.json`.
- `sohoa-sm/src/chung/phan_tich/goi_mo_hinh_chu.rs`: hằng `DIA_CHI_DANH_SACH`, `GOI_PDF_2_LOP`, `tai_danh_sach()`,
  `tai_goi(ma)` (dùng `TaiMoHinh` của phase 1 cho từng file, xong mới đổi tên thư mục gói).
- Trợ giúp (`app/tro_giup.rs`): ghi nguồn + giấy phép mô hình.

## Kiểm

- Unit: phân tích danh sách; danh sách hỏng / thiếu gói → lỗi rõ.
- Ignored (cần mạng): tải gói tiếng Việt thật từ `DIA_CHI_DANH_SACH`, kiểm SHA, tự thử đạt.

## Rủi ro

- GitHub raw bị chặn ở mạng cơ quan → luôn có `Nhập gói…` từ file zip.
- Không ký: ai có quyền ghi kho sửa được danh sách; chấp nhận vì kho do mình quản, file vẫn phải qua SHA + tự thử.
- Giấy phép: Apache-2.0 cho phân phối lại, giữ LICENSE + ghi nguồn.
