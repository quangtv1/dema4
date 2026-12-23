# Phase 2 – Gói mô hình + thông số trong `doc_chu.rs`

## Bối cảnh

`sohoa-sm/src/chung/phan_tich/doc_chu.rs` nhúng `chu_do_v6_tiny.onnx`, `chu_doc_v6_tiny.onnx`, `chu_tu_dien_v6.txt` (dòng 12–14) và cứng các thông số: RGB, cao dòng 48, rộng tối đa 1280, chuẩn hoá (x/255−0,5)/0,5, lớp cuối = dấu cách. Gọi nạp ở `phan_tich/hang_doi.rs:106` (`.ok()` → lỗi bị nuốt) và test `tach_van_ban/core/phan_tich.rs:229`.

Khác biệt đo được giữa các mô hình cùng họ (bộ thử): thứ tự màu (Paddle gốc BGR, mô hình nhúng đang chạy RGB), từ điển, có/không lớp dấu cách, cao dòng (48; vài mô hình 32), rộng tối đa.

## Gói trên đĩa

`<goc_du_lieu>/mo_hinh/chu/<ma_goi>/`:

```
mo_ta.json   { "ma": "vi-v5-mobile-dekthedev", "ten": "...", "phien_ban": 1, "giay_phep": "Apache-2.0", "nguon": "https://huggingface.co/...",
               "doc": { "file": "doc.onnx", "co": 8068048, "sha256": "...", "tu_dien": "tu_dien.txt", "tu_dien_sha256": "...",
                        "bgr": true, "cao": 48, "rong_toi_da": 1280, "dau_cach_cuoi": true },
               "tim": null }          // null = dùng mô hình tìm dòng nhúng
doc.onnx, tu_dien.txt
```

## File

- Tạo `sohoa-sm/src/chung/phan_tich/goi_mo_hinh_chu.rs`: struct `MoTaGoi` (serde), `liet_ke() -> Vec<MoTaGoi>`, `nap_goi(ma) -> (bytes doc, từ điển, ThongSoDoc)`, kiểm SHA từng file khi nạp lần đầu trong phiên (cache kết quả theo đường dẫn + mtime).
- Sửa `doc_chu.rs`:
  - `ThongSoDoc { bgr, cao, rong_toi_da, dau_cach_cuoi }`, `ThongSoDoc::NHUNG` = giá trị hiện nay.
  - `MoHinhChu::nap()` giữ nguyên (mô hình nhúng); thêm `MoHinhChu::nap_goi(ma)`; `lay_mau` / cắt dòng nhận thông số.
  - Kiểm lúc nạp: số lớp đầu ra = số ký tự từ điển (+2), và **tự thử**: đọc ảnh dòng mẫu nhúng "CỘNG HÒA XÃ HỘI CHỦ NGHĨA VIỆT NAM" (PNG xám tự vẽ, vài KB), `chuan()` phải chứa `CONGHOAXAHOICHUNGHIAVIETNAM` (cho sai ≤ len/4 như `tim_mo`). Trượt → `Err` có lý do.
  - `nap_theo_cau_hinh(ma) -> (MoHinhChu, Option<String> cảnh báo)`: gói lỗi → mô hình nhúng + cảnh báo.
- Sửa `hang_doi.rs`: dùng `nap_theo_cau_hinh`, gửi cảnh báo qua `SuKienPhanTich` (thêm biến thể) thay cho `.ok()` im lặng; ghi tên mô hình vào nhật ký phân tích.
- Thêm `sohoa-sm/assets/chu_dong_thu.png`.

## Kiểm

- Unit: đọc `mo_ta.json` hợp lệ / thiếu trường; sai SHA → từ chối; từ điển lệch số lớp → từ chối; tự thử với mô hình nhúng đạt; `ThongSoDoc::NHUNG` cho kết quả `doc_dai_dau` như trước (so trên ảnh mẫu có sẵn trong test).
- Ignored (cần bộ mẫu): `nghi_cat_tren_mau` thêm biến `DEMA4_GOI_CHU` để chạy với gói; với gói tiếng Việt kỳ vọng 342/348 như đo ở báo cáo.

## Rủi ro

- Đổi `lay_mau` có thể làm lệch kết quả mô hình nhúng → test so khớp đầu ra trước/sau.
- Tự thử phụ thuộc ảnh mẫu: vẽ ảnh rõ, chữ in, 48 px; không dùng ảnh hồ sơ thật.
