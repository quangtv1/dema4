# Nghiên cứu: Đầu ra nâng cao cho Tách văn bản (popup khi bấm nút Đầu ra)

Mã nguồn đọc: bản 2.15.17 (`dema4/sohoa-sm`). Chưa sửa code.

## 1. Hiện trạng

| Điểm | Vị trí | Hành vi |
|---|---|---|
| Đường dẫn ra | `core/tach.rs:300-303`, `chung/duong_dan.rs:7` | `<cha>/<gốc>_vanban/<thư mục con>/<hồ sơ>/<mẫu tên>.pdf`; `cha` trống = cạnh thư mục gốc; chặn ra nằm trong nguồn |
| Mẫu tên | `tach.rs:37` `ten_van_ban` | thẻ `{hoso}`, `{n}`, `{n1}..{n9}` (đệm 0); bắt buộc có `{n}`; ký tự cấm → `_` |
| Hồ sơ không nhãn, không xoay | `tach.rs:225` | chép nguyên byte → `<hoso>.1.pdf` |
| Dọn file cũ | `tach.rs:236-247` | xoá file trong thư mục hồ sơ **khớp mẫu tên** mà lần này không sinh ra |
| Cấu hình | `cau_hinh.rs:252` `thu_muc_ra`, `mau_ten` | chỉ sửa trong hộp Cấu hình › 2. Kết quả tách (`than_tach.rs:193`) |
| Hiện ở màn Tách | `kieu_red_hat.rs:259`, `nut_tach/hop_rh.rs:44` | chỉ tooltip "Ghi ra: …" và dòng "Lưu vào" trong hộp xác nhận; **không có nút Đầu ra** |
| Mẫu UI dùng lại được | `xoa_ghim/gui/hop_thuc_hien/hop_rh.rs:15` | thẻ chọn `the_luu` (Thư mục riêng / Cạnh file gốc / Ghi đè — thẻ Ghi đè tô đỏ, có "Đổi…") |

## 2. Đề xuất: popup "Đầu ra"

Nút/chip **Đầu ra: <tóm tắt>** ở thanh dưới, cạnh nút Tách (và link "Đổi…" ở dòng "Lưu vào" của hộp xác nhận) → mở popup 3 phần: **Bố cục**, **Tên file**, **Xem trước**. Lưu vào `CauHinhTach`; mặc định = hành vi hiện tại (tương thích ngược).

### 2.1 Bố cục (thẻ chọn kiểu `the_luu`)

| # | Bố cục | Đường dẫn ví dụ (nguồn `mau2/HOP 462/4766.pdf`) | Ghi chú |
|---|---|---|---|
| A | **Giữ cấu trúc + thư mục hồ sơ** (hiện tại) | `<cha>/mau2_vanban/HOP 462/4766/4766.1.pdf` | "Đổi…" chọn `cha` = yêu cầu "để ở thư mục khác" (đã có, chỉ đưa lên popup) |
| B | Giữ cấu trúc, **không** tạo thư mục hồ sơ | `<cha>/mau2_vanban/HOP 462/4766.1.pdf` | ít tầng hơn |
| C | **Dồn tất cả vào 1 thư mục** | `<cha>/mau2_vanban/4766.1.pdf` | dễ trùng tên → bắt buộc kiểm trùng (mục 3) |
| D | **Cạnh file gốc** (không thư mục con) | `mau2/HOP 462/4766.1.pdf` | ghi vào trong nguồn → xem rủi ro R1–R3 |
| E | Cạnh file gốc, trong thư mục hồ sơ | `mau2/HOP 462/4766/4766.1.pdf` | biến thể D, gọn hơn khi nhiều hồ sơ cùng thư mục |

Tuỳ chọn phụ (checkbox):
- **Hồ sơ chỉ có 1 văn bản → giữ tên gốc** (`4766.pdf`, bỏ `{n}`). Ở D/E: tên trùng file gốc ⇒ đây chính là **ghi đè file gốc** → tô đỏ, chỉ bật khi người dùng tick riêng "Cho phép ghi đè file gốc".
- Hồ sơ không nhãn, không xoay (chép nguyên): ở D + giữ tên gốc → **bỏ qua** (không ghi gì, báo "không đổi").

### 2.2 Tên file

Giữ `{hoso}`, `{n}`, `{nK}`; ký tự bất kỳ khác vẫn được (đã hỗ trợ, ký tự cấm → `_`). Thêm:

| Thẻ / ô | Ý nghĩa | Ví dụ |
|---|---|---|
| Ô **Số bắt đầu** | `{n}` bắt đầu từ k (mặc định 1; cho 0) | `4766.0`, `4766.1`… |
| `{thumuc}` | tên thư mục chứa hồ sơ | `HOP 462_4766.1` |
| `{duongdan}` | đường dẫn tương đối nối bằng `_` | `HOP 462_4766.1` — cách chống trùng ở bố cục C |
| `{tong}` | số văn bản của hồ sơ | `4766.1-3` |
| `{sotrang}` | số trang văn bản | `4766.1_(5tr)` |

Ô mẫu có gợi ý Vd trực tiếp (đã có ở `than_tach.rs:228`). YAGNI: chưa thêm bước nhảy, ngày giờ, đếm liên tục toàn lô — chỉ thêm khi có nhu cầu thật.

### 2.3 Xem trước (đúng yêu cầu "preview unique số file và số thư mục")

Một hàm thuần duy nhất `du_kien_dau_ra(cấu hình, hồ sơ, dải văn bản) -> KeHoachDauRa`, dùng **cho cả preview lẫn lúc tách** (như `tao_trang_xem_truoc` của Xóa ghim) để preview luôn đúng với file thật. Tính từ nhãn đã có, không đọc/ghi PDF → tức thì.

Hiển thị:
- **N file** sẽ tạo (số đường dẫn **duy nhất**), **M thư mục mới** (chưa có trên đĩa), K thư mục đã có.
- **Trùng trong lô**: X đường dẫn bị 2+ văn bản cùng ghi → **chặn nút Tách**, liệt kê, gợi ý thêm `{duongdan}`.
- **Ghi đè file đã có**: Y file (lần tách trước hoặc file khác) — vàng; **ghi đè file gốc**: Z — đỏ.
- **File cũ sẽ bị dọn**: W.
- Cây/bảng 5–10 đường dẫn mẫu + nút "Xem tất cả".

So trùng phải theo khoá **NFC + chữ thường** (macOS/Windows không phân biệt hoa thường; Drive macOS dùng NFD) — `nam_trong` đã làm đúng kiểu này, dùng lại.

## 3. Các trường hợp / rủi ro

| # | Trường hợp | Xử lý đề xuất |
|---|---|---|
| R1 | D/E ghi vào trong nguồn → lần mở/Phân tích sau quét lẫn file tách thành hồ sơ mới | Ghi danh sách file đã tạo (manifest, vd `ketqua_tach.txt` đã có) và loại khỏi lần quét; hoặc cảnh báo rõ |
| R2 | D: file tách `4766.1.pdf` trùng tên **một hồ sơ nguồn khác** cùng thư mục | Preview phát hiện, chặn |
| R3 | Ghi đè file gốc: mất bản gốc, mất chữ ký số, nhãn/kho theo nội dung file mất khớp | Mặc định tắt, tick riêng, ghi qua file tạm rồi đổi tên (đã làm), hộp xác nhận đỏ |
| R4 | **Dọn file cũ** hiện xoá mọi file khớp mẫu trong thư mục hồ sơ. Ở B/C/D thư mục dùng chung → có thể **xoá văn bản của hồ sơ khác hoặc file người dùng** | Bắt buộc đổi: chỉ dọn file mà lần tách trước ghi trong manifest. Đây là thay đổi quan trọng nhất |
| R5 | C: hai hồ sơ cùng tên ở hai thư mục con | trùng → chặn, gợi ý `{duongdan}`/`{thumuc}` |
| R6 | Mẫu cho cùng tên với 2 số khác nhau (vd thiếu `{n}` khi tắt "giữ tên gốc") | `kiem_mau_ten` giữ nguyên quy tắc; "giữ tên gốc" chỉ áp khi hồ sơ đúng 1 văn bản |
| R7 | Hoa/thường, NFC/NFD (`A.pdf` vs `a.pdf`) | khoá so NFC + lowercase |
| R8 | Windows đường dẫn > 260 ký tự (`{duongdan}` dài) | preview cảnh báo |
| R9 | Thư mục ra là thư mục Google Drive đang đồng bộ: ghi đè/đổi tên dồn dập dễ sinh bản "… 2" (đã gặp ở `dema4-hong-261217`) | khuyến nghị ghi ra ổ cục bộ; ghi chú trong popup |
| R10 | Dừng giữa chừng / chạy lại | idempotent: cùng cấu hình → cùng đường dẫn; manifest cập nhật theo từng hồ sơ |
| R11 | Dòng lệnh `--tach` | thêm `--bo-cuc a|b|c|d|e`, mặc định a |
| R12 | Log `ketqua_tach.txt` ở D/E | đặt ở thư mục gốc nguồn hoặc thư mục `cha` |

## 4. Điểm chạm khi làm

- `chung/cau_hinh.rs`: thêm `bo_cuc_ra`, `so_bat_dau`, `giu_ten_mot_vb`, `cho_ghi_de_goc` (+ đọc/ghi khoá cfg như dòng ~901, mặc định = A).
- `core/tach.rs`: tách phần dựng đường dẫn (`tach.rs:300-303`, `ten_van_ban`) thành `du_kien_dau_ra`; sửa dọn file cũ theo manifest (R4); `kiem_mau_ten` cho thẻ mới.
- `gui/nut_tach.rs`, `kieu_red_hat.rs`, `nut_tach/hop_rh.rs`: nút Đầu ra + popup + preview; `ly_do_khoa_tach` thêm lý do "trùng đường dẫn".
- `cau_hinh/gui/hop_cau_hinh/than_tach.rs`: đổi phần 2 thành tóm tắt + mở cùng popup (tránh 2 nơi sửa).
- `dong_lenh.rs`: cờ `--bo-cuc`.
- Test: mỗi bố cục × (trùng tên, hoa/thường, chạy lại, dọn file cũ không xoá nhầm, ghi đè gốc).

Ước lượng: lõi + test 1–1,5 ngày; popup + preview 1 ngày.

## Câu hỏi chưa rõ

1. "Ghi đè nếu không có văn bản tách" nghĩa là: (a) hồ sơ chỉ 1 văn bản → đặt đúng tên gốc, không `.1`; hay (b) ghi đè luôn file gốc trong thư mục nguồn (đã bỏ trang trắng/xoay)? Đề xuất trên hỗ trợ cả hai, (b) phải tick riêng.
2. Bố cục C khi trùng tên: chặn và bắt sửa mẫu, hay tự thêm hậu tố `_2`? (Đề xuất chặn — tự đổi tên làm khó đối chiếu.)
3. Có cần đếm `{n}` liên tục cho toàn lô (vd đánh số 1..N mọi văn bản) không?
4. Popup thay hẳn phần "2. Kết quả tách" trong Cấu hình, hay giữ cả hai?
