# Tách văn bản – Đầu ra nâng cao (popup)

- Trạng thái: prototype đã chốt (21/12/2026), chưa code
- Phiên bản nền: sohoa-sm 2.15.17
- Prototype mở thẳng: `prototype-tach-dau-ra-nang-cao.html` (ảnh: `.png` cùng tên)
- Artifact: https://claude.ai/artifact/BUdjDLT9RrrHdddNEWB8hN (nguồn: `nguon-artifact/Main.dc.html`)
- Nghiên cứu: `reports/research-261221-2049-tach-dau-ra-nang-cao-report.md`

## Hiện tại (2.15.17)

`<cha>/<gốc>_vanban/<thư mục tương đối>/<hồ sơ>/<mẫu tên>.pdf`, mẫu `{hoso}`, `{n}`, `{n1..9}` (`src/chuc_nang/tach_van_ban/core/tach.rs`). Dọn file cũ theo khớp mẫu tên.

## Thiết kế đã chốt

Popup "Đầu ra khi tách", mở từ nút `Đầu ra: <đích>` cạnh nút Tách ở thanh đáy.

**Hàng trên** (học hàng Đầu vào/Ghi ra của Ký số):
- Thư mục gốc: chỉ xem (đã chọn ở màn Tách), kèm số PDF.
- Thư mục đích: ô nhập + nút Chọn; thư mục con (vd `mau2_vanban`) gõ luôn trong đường dẫn. Khoá khi ghi cạnh gốc.
- Ghi ra (2 nhóm, tooltip mô tả đầy đủ):

| Nhóm | Mục | Cấu trúc |
|---|---|---|
| Vào thư mục đích | Theo hồ sơ | phông/hộp/hồ sơ/file (như hiện tại) |
| | Theo hộp | phông/hộp/file |
| | Dồn chung | tất cả file một thư mục |
| Cạnh file gốc | Cạnh gốc | file ngay cạnh file gốc |
| | Cạnh gốc + thư mục | mỗi hồ sơ một thư mục con cạnh gốc |
| | Ghi đè | hồ sơ 1 văn bản ghi đè file gốc, giữ tên gốc |

**Cột trái**:
- Hay dùng: 4 thẻ (Như hiện tại, Dồn một thư mục, Cạnh file gốc, Cạnh gốc ghi đè); thẻ khớp cấu hình viền xanh, không khớp → "tuỳ chỉnh".
- Mẫu tên: ô gõ thẳng + ▾ gợi ý (`{hoso}.{n}`, `{hoso}_{n7}`, `{thumuc}_{hoso}.{n}`). Chip biến: bấm tên → làm nổi hộp/hồ sơ/văn bản trong Kết quả; bấm `+` → chèn biến.
- Số bắt đầu; ô "Hồ sơ 1 văn bản giữ tên gốc".
- Bỏ "File đã có": ghi đè chỉ qua Ghi ra = Ghi đè; còn lại hỏi khi trùng.

**Kết quả** (bên phải): chip số file, thư mục mới, "N cần xem" (bấm = lọc, bấm lại = đủ); nút đổi Đầy đủ (cây Gốc ↔ Đích cùng cấp) / Rút gọn (mỗi file một dòng). Cảnh báo kèm nút sửa nhanh; còn lỗi thì khoá nút Tách:
- mẫu thiếu `{n}` → "Dùng 4766.1"
- trùng tên khi Dồn chung (hồ sơ cùng tên ở 2 hộp) → "Dùng tên kèm hộp"
- thư mục đích nằm trong thư mục nguồn

## Việc khi code

1. Thêm biến `{thumuc}` (tên thư mục chứa hồ sơ) vào bộ thay mẫu trong `tach.rs`.
2. Thêm cấu hình Ghi ra (6 kiểu) + thư mục đích vào cấu hình Tách, lưu cho lần sau.
3. Tính trước danh sách đường dẫn đích (dùng chung cho preview và lúc tách) để đếm file/thư mục mới và phát hiện trùng.
4. Popup egui theo theme Red Hat (`giao_dien/rh.rs`, `ky_so/gui/kieu.rs`).

## Câu hỏi còn mở

- Trùng file đã có khi tách: hộp hỏi hay tự thêm hậu tố?
- Dọn file cũ khi tách lại: chuyển sang manifest (ghi danh sách file đã tạo) thay vì khớp mẫu tên?
- Giữ hay bỏ khối Hay dùng (gần trùng Ghi ra + mẫu tên)?
- Ghi đè: chỉ áp cho hồ sơ 1 văn bản (giả định hiện tại) – xác nhận.
