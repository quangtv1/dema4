# Bóc tách: gọi Gemini theo lô (Vertex AI batch prediction)

Status: done (chờ người dùng thử trên app) · 2026-12-11

## Đã kiểm chứng (service account dongda-428507, bucket `saomai`)
- Token OAuth từ file JSON SA (scope cloud-platform) → tạo job `batchPredictionJobs` ở `global` (gemini-3.7-flash, ~7 phút) và `us-central1` (gemini-2.5-flash, ~3 phút): SUCCEEDED.
- Model mới (3.5/3.7) chỉ có ở `global` → mặc định vùng `global`.
- Kết quả: `<outputUriPrefix>/prediction-model-<thời điểm>/predictions.jsonl`, mỗi dòng `{key, request, status, response, processed_time}`; `key` giữ nguyên; `response` = GenerateContentResponse (có `usageMetadata`).
- Quyền đủ: Vertex AI User + Storage Object Admin trên bucket. Không cần vai trò "Batch Prediction Service Agent".

## Thiết kế (dùng lại tối đa luồng chạy hiện có)
1. **Gửi lô**: chạy `chay_hang` với mô hình "thu thập" → mỗi trang tạo 1 dòng JSONL `{key = sha256(câu lệnh + ảnh), request = than_vertex(...)}` (bỏ trùng) → tải lên `gs://<bucket>/sohoa-sm/lo-<thời điểm>/dau_vao.jsonl` → tạo job → lưu bản ghi lô vào thư mục dữ liệu ẩn của thư mục nguồn (`lo_vertex.json`). Không tốn lượt license.
2. **Theo dõi**: mỗi 60 s hỏi trạng thái lô chưa xong; dòng đáy hiện trạng thái; nút Huỷ lô / Bỏ lô.
3. **Nhận**: job xong → tải `predictions.jsonl` → mô hình "trả sẵn" (tra theo key) → chạy `bat_dau` bình thường (render lại ảnh, gộp trang, chuẩn hoá, ghi JSONL/Excel/Sheet, token, tổng kết, 1 lượt license) → xong thì xoá file lô trên bucket + bản ghi.
4. **Cấu hình** (Cấu hình › Bóc tách › Gemini): ô "Gọi theo lô", file khoá SA (mặc định dùng file khoá Sheet), bucket, vùng; nút Kiểm tra lô (token + bucket + quyền batch).

## File
- mới `src/chuc_nang/boc_tach/core/lo_vertex.rs` (Google API, bản ghi lô, 2 mô hình thu thập / trả sẵn, test)
- mới `src/chuc_nang/boc_tach/gui/ket_qua/lo.rs` (gửi / theo dõi / nhận trong màn)
- sửa `core/mo_hinh.rs` (`than_vertex`, `noi_dung_vertex`, `DemToken::cong` dùng chung), `core/sheet.rs` (token SA theo scope), `chung/cau_hinh.rs` (cấu hình lô), `gui/ket_qua/chay.rs` (`bat_dau` nhận mô hình trả sẵn), `gui/cau_hinh.rs`, dòng đáy 2 kiểu giao diện.

## Rủi ro
- Ảnh render lại phải giống lúc gửi (cùng DPI/JPEG): đổi cấu hình ảnh giữa chừng → trang không khớp key → file báo lỗi, chạy lại trực tiếp.
- File rất nhiều: JSONL ghi ra file tạm rồi tải lên dạng luồng (không giữ hết trong RAM).
- Đổi loại tài liệu trước khi lô xong: chỉ nhận khi loại đang chọn trùng loại của lô.
