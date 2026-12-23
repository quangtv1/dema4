# Phase 5 – Đọc cả trang + ghi lớp chữ ẩn tiếng Việt

Lõi dùng chung cho phase 6 (ghi file) và phase 7 (hiện khung, chọn chữ).

## Bối cảnh

- `doc_chu.rs` chỉ đọc dải 30 % đầu, tối đa 80 dòng, trả chuỗi đã bỏ dấu → không dùng được cho PDF 2 lớp.
- Đo ở bộ thử: tìm dòng tiny cả trang ~0,37 s, đọc tiếng Việt ~46 ms/dòng → ~2 s/trang/lõi (trang A4 ~30–40 dòng).
- Ghi trang ảnh: `chung/pdf/ghi_anh.rs::them_trang_anh_chu(dst, thu_tu, rong, cao, anh, chu: Option<(Form, Ma6)>)` đã
  nhận một Form XObject chữ (đang dùng cho lớp chữ giữ lại của Xoá ghim, `lop_chu.rs`).
- MuPDF: `PdfDocument::add_font(&Font)` tạo font CID Identity-H kèm ToUnicode; `Font::from_bytes` + `encode_character`
  cho mã glyph. App đã nhúng `assets/fonts/GoogleSansFlex-Regular.ttf` (107 KB, đủ chữ tiếng Việt).

## Yêu cầu

1. `MoHinhChu::doc_ca_trang(rgb, rong, cao) -> Vec<DongChu>`; `DongChu { hop: [f32; 4] (điểm ảnh), chu: String (NFC, giữ dấu), tin_cay: f32 }`.
   - Cả trang, không giới hạn 80 dòng (trần an toàn 400). Ảnh tìm dòng rộng 1600 (chữ nhỏ trang A4 ở 150 dpi), cao theo tỷ lệ.
   - Thứ tự đọc: gom theo hàng (chồng ≥ 50 % chiều cao), trên xuống, trái sang phải.
   - Bỏ dòng tin cậy thấp / rỗng.
2. `chung/pdf/lop_chu_ocr.rs`: `tao_form_ocr(dst, dong: &[DongChu], anh_px: (w, h), trang_pt: (w, h)) -> PdfObject (Form)`.
   - Font CID từ GoogleSansFlex, thêm 1 lần mỗi file ra (cache theo tài liệu).
   - Mỗi dòng: `BT 3 Tr /F 1 Tf <cỡ> ... Tz <giãn ngang để vừa bề rộng hộp> Td <hex glyph> Tj ET`; cỡ = chiều cao hộp × 0,8.
   - Chữ ẩn (`3 Tr`) → không đổi hình trang, chỉ để tìm / chọn / chép.
3. Gói chưa có → `Err(CanTaiGoi)` để giao diện mời tải (không tự tải ngầm).

## File

- Sửa `sohoa-sm/src/chung/phan_tich/doc_chu.rs` (thêm `doc_ca_trang`, `DongChu`; tách phần cắt + đọc dòng dùng chung với `doc_dai_dau`).
- Tạo `sohoa-sm/src/chung/pdf/lop_chu_ocr.rs`; khai báo trong `chung/pdf/mod.rs`.

## Kiểm

- Unit: thứ tự đọc với hộp giả; `tao_form_ocr` cho Form mà MuPDF trích lại (`to_text_page`) đúng chuỗi "Cộng hòa xã hội chủ nghĩa Việt Nam" có dấu, hộp chữ nằm trong hộp dòng.
- Ignored (cần gói + mẫu): 87 dòng thật của bộ thử qua `doc_ca_trang` trên trang gốc → CER ≈ 0,6 % như báo cáo; đo giây/trang.

## Rủi ro

- Chữ nhỏ / bảng biểu bị sót dòng ở mô hình tìm dòng tiny → so thử độ rộng 1600 vs 2048 trên mẫu, chọn theo số dòng sót.
- Ký tự ngoài font → bỏ ký tự đó trong lớp chữ (không làm hỏng dòng).
