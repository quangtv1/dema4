# Ghi chú thiết kế — Ký số + Scan Canon (prototype)

File: `prototype-ky-so-scan-canon.html` (một file, không cần mạng; logo Sao Mai nhúng base64). Ảnh 1600×900: `anh/<hash>.png`.
Thanh "Ký số: … / Scan: …" ở thanh tiêu đề chỉ để xem mẫu, app không có. `?menu=cn` (hoặc `tep`, `tg`) mở sẵn menu để chụp.
Khung chữ ký trên trang kéo / đổi cỡ được thật (pointer events, kẹp trong nửa dưới trang, Shift giữ tỉ lệ).

| Hash | Màn | Ảnh |
|---|---|---|
| `#trang-chu` | Trang chủ: ô Ký số, Scan Canon dùng được (nhãn xanh "Mới") | `trang-chu.png` |
| `#ky-so` | D1 Ký số | `ky-so.png`, `ky-so-menu-chuc-nang.png` |
| `#ky-so-lam` | Màn làm việc tab Ký số | `ky-so-lam.png` |
| `#ky-so-pin`, `#ky-so-pin-sai` | Hộp PIN; PIN sai | `ky-so-pin.png`, `ky-so-pin-sai.png` |
| `#ky-so-tien-do-chay`, `#ky-so-tien-do` | Tiến độ lô; lỗi rút token | `ky-so-tien-do-chay.png`, `ky-so-tien-do.png` |
| `#ky-so-kiem-tra` | Tab Kiểm tra chữ ký | `ky-so-kiem-tra.png` |
| `#ky-so-mac-chua-ho-tro` | D1 khi macOS không nạp được token | `ky-so-mac-chua-ho-tro.png` |
| `#scan`, `#scan-khong-thay-may` | D1 Scan Canon (có Lô chưa lưu); không thấy máy | `scan.png`, `scan-khong-thay-may.png` |
| `#scan-lam` | Đang quét trực tiếp | `scan-lam.png` |
| `#scan-nghi-trang` | Tab Nghi trắng (đã dừng) | `scan-nghi-trang.png` |
| `#scan-luu`, `#scan-luu-hoi` | Hộp Lưu PDF; hỏi khi còn Nghi trắng | `scan-luu.png`, `scan-luu-hoi.png` |
| `#scan-loi`, `#scan-loi-ket-giay`, `#scan-loi-mat-ket-noi` | Nạp chồng · kẹt giấy · mất kết nối | `scan-loi*.png` |
| `#scan-mac-thu-nghiem` | D1 trên macOS (SANE, thử nghiệm) | `scan-mac-thu-nghiem.png` |
| `#cau-hinh-scan` | Cấu hình › Scan Canon | `cau-hinh-scan.png` |

## Quyết định chung
- Giữ nguyên ngôn ngữ đã chốt: chữ #1f2328 / #6b7280, viền #dcdfe3 / #e3e6ea, xanh chính #2563eb, Segoe UI 12,5px, nút `.btn` / `.run` bo 3px, thanh menu `Tệp tin · Chức năng · Cấu hình · Trợ giúp`, không gradient, không emoji.
- Màn đầu dùng **D1**: dải lưới chấm, ô icon 60px tô màu nhấn (nền 16 %, viền 28 %, nét đậm), cột Cách làm, Gần đây ≤ 10, thanh đáy có **Trang chủ** ở đầu trái.
- **Màu nhấn**: Ký số `#be123c` / đậm `#9f1239` (theo plan Ký số, quyết định 11). Scan Canon **`#a21caf` / đậm `#86198f`** (tím cà, mới; khác hẳn 6 màu đã có). Gợi ý tên hằng: `NHAN_SCAN_CANON = MauNhan::moi(0xa21caf, 0x86198f)`. Nét đậm trên nền 16 % đạt ≥ 3:1.
- Màu nhấn chỉ dùng cho ô icon (D1, Trang chủ, dòng "Làm tiếp"). Nút chính, chọn, khung chữ ký đang chọn vẫn **xanh #2563eb** để mọi chức năng cùng một kiểu bấm.
- Màn làm việc giống Xóa ghim: không có thanh đáy Website / MAC, thay bằng **thanh dưới 44px** (trạng thái trái, nút chính phải).
- Trang chủ: hai ô mới có nhãn xanh lá **"Mới"** ở mép ô (cùng chỗ nhãn "Đang phát triển"); bỏ nhãn này sau 1–2 phiên bản. Menu Chức năng: hai mục không còn "đang phát triển".
- Phiên bản ở thanh đáy ghi 2.11.0 (sau khi cả hai chức năng phát hành).

## Ký số
### D1 (`#ky-so`)
- Đầu vào: ô giả "Chọn hoặc kéo thả thư mục, file PDF…" + [Mở thư mục] [Mở file PDF] (kiểu nút thanh công cụ). Kéo thả cả cửa sổ như các chức năng khác.
- Gần đây: dòng thư mục / file như D1. Tình trạng theo `muc_gan_day`: `Đã ký x/y file`, `· n lỗi` (thanh cam), xong hết = ✓ xanh; lần cuối là kiểm tra thì `Kiểm tra: a hợp lệ · b không hợp lệ` (không thanh).
- Cách làm: Mở thư mục / file → Chọn chứng thư (icon `token`) → Ký số.

### Màn làm việc (`#ky-so-lam`)
Bố cục 3 cột: danh sách 292px | xem trang (co giãn) | tuỳ chọn 372px. Trên cùng **thanh 40px**: tab chế độ `Ký số | Kiểm tra chữ ký` (gạch dưới xanh, nền #f5f8ff), rồi `Đầu vào:` (ô chỉ đọc + nhãn "48 PDF · 4 thư mục"), 2 nút mở, link Hướng dẫn.
- **Danh sách**: nhóm theo thư mục con (dòng nhóm 22px, icon thư mục vàng), dòng 26px: ô chọn, tên, số trang, trạng thái. Trạng thái: chưa ký = vòng xám (`tt_chua`), đã ký = ✓ xanh (`tt_xong`, ô bỏ tick sẵn), lỗi = chấm đỏ + tên đỏ + tooltip lý do, **đã có chữ ký** = khiên tím nhạt (ký thêm sẽ nối bản, không phá chữ ký cũ). Lọc tên + lọc trạng thái. Chân danh sách đếm theo trạng thái.
- **Xem trang**: đầu khung xám 34px: tên file · trang x/y · `Vị trí` (Góc dưới phải / Góc dưới trái / Dưới chữ "CHỦ TỊCH" / Tùy chỉnh) · `Trang` (Trang cuối / Mọi trang / Trang đầu / Trang số…) · `Áp cho` (Mọi file / Riêng file này) · [Về vị trí mẫu] · thu phóng. Cột trang nhỏ 112px (trang có chữ ký vẽ ô đỏ son nhỏ). Trang render (mupdf) trên nền #e4e6ea.
- **Khung chữ ký**: viền đứt xanh + 4 nút góc 9px (như vùng Xóa ghim). Nội dung xem trước gần đúng: ảnh chữ ký trái, chữ Times New Roman phải ("Ký bởi" đỏ đậm). Thanh nổi trên khung: tên mẫu, cỡ theo mm, nút × (Delete). Gợi ý phím ở đáy vùng xem. Chuột phải trang: "Thêm chữ ký ở đây"; chuột phải khung: "Xoá".
- **Cột phải** (thẻ viền như Cấu hình Xóa ghim):
  1. *Chứng thư số*: chip nguồn ("Kho Windows · token" / "PKCS#11 · token"), nút làm mới. Mỗi chứng thư là thẻ radio: tên (CN), nhãn nguồn nhỏ đỏ son (bit4id / SafeNet), dòng chức vụ · đơn vị, dòng "nơi cấp · hạn". Không dùng được → mờ 60 % + lý do đỏ, không chọn được. Đang liệt kê: thay danh sách bằng dòng "Đang tìm chứng thư…" (luồng nền).
  2. *Hiển thị chữ ký*: chọn mẫu (Chữ ký chính / Ký nháy), Họ tên, Chức vụ, Lý do, Nơi ký, ô "Hiện ngày giờ ký (theo dấu thời gian)", Ảnh / logo (chip tên file + × + Chọn ảnh…), Font: "✓ Times New Roman (font của máy)" — thiếu font thì dòng này đỏ và nút Ký tắt. Link "Lưu làm mẫu…".
  3. *PIN và dấu thời gian*: ô **Nhớ mã PIN** (mặc định tắt) + link đỏ **Xoá PIN đã lưu** + gợi ý "Chỉ bật trên máy riêng…"; dòng TSA "Ban Cơ yếu tsa.ca.gov.vn" + "Đổi…" (mở Cấu hình › Ký số).
- **Thanh dưới**: số file chờ ký / đã ký / lỗi · `Ghi ra:` ô thư mục `<nguồn>_DaKySo` (nhãn "mặc định") + Chọn… · gợi ý "giữ thư mục con · không ghi đè file gốc" | [Mở thư mục kết quả] [**Ký số (n)**] (n = số file đã tick chưa ký; tắt khi chưa chọn chứng thư / không có file).

### Hộp PIN (`#ky-so-pin`, `#ky-so-pin-sai`)
420px. Thẻ chứng thư thu gọn (icon token nền đỏ son nhạt). Ô PIN password 34px (viền xanh khi focus, đỏ khi sai). Gợi ý "tối đa 3 lần thử; PIN không ghi vào log". Ô **Nhớ mã PIN trên máy này** + chữ nhỏ. Chân: "Enter = Ký · Esc = Huỷ", [Huỷ] [Ký n file]. PIN sai: hộp đỏ "PIN không đúng — còn 2 lần thử… PIN đã lưu (nếu có) đã được xoá." Không có nút hiện PIN (cố ý).

### Tiến độ lô (`#ky-so-tien-do-chay`, `#ky-so-tien-do`)
540px. Thanh tiến độ 8px, dòng file đang ký + % + thời gian còn lại, ô đếm 4 cột (Đã ký · Lỗi · Còn lại · Dấu thời gian). Đang chạy: [Tạm dừng] [Dừng] (đỏ). **Lỗi rút token / quá 10 giây**: tiêu đề nền đỏ nhạt + icon `mat_ket_noi`, thanh chuyển cam, hộp đỏ nói rõ file đang ký không bị ghi dở, gợi ý cắm lại, bảng file lỗi / chưa ký, [Xem log] … [Đóng] [**Ký tiếp n file**]. Ghi "Lô này đã tính 1 lượt".

### Kiểm tra chữ ký (`#ky-so-kiem-tra`)
- Cùng thanh 40px, tab Kiểm tra bật; Đầu vào mặc định gợi ý thư mục `_DaKySo` vừa ký.
- Trái: tóm tắt 4 nhãn tròn (Hợp lệ xanh · Không hợp lệ đỏ · Chưa xác định cam · Không có chữ ký xám) — bấm để lọc; danh sách file với icon khiên đúng màu.
- Giữa: đầu file (tên, số trang, số chữ ký, giờ kiểm, kết luận chung). Mỗi chữ ký một thẻ: nhãn kết luận + "Chữ ký i/n — TÊN" + "Xem trên trang x"; trái là bảng khoá–giá trị (Người ký, Đơn vị cấp, Thời điểm ký, Nguồn thời gian, Phạm vi bản, Kiểu PAdES); phải là danh sách mức kiểm ✓ / ! / ⚠ kèm dòng giải thích. Thu hồi không kiểm được = ⚠ "không phải lỗi". Thẻ không hợp lệ viền đỏ nhạt.
- Thanh dưới: "Kiểm tra **không tính lượt**" | [Kiểm tra lại] [**Xuất báo cáo PDF…**].

### macOS không hỗ trợ token (`#ky-so-mac-chua-ho-tro`)
D1 giữ nguyên, thêm ô vàng dưới Đầu vào: tiêu đề đúng câu của plan "Ký số trên macOS chưa hỗ trợ token này; vẫn kiểm tra chữ ký được.", lý do kỹ thuật (đường dẫn module PKCS#11, Intel vs Apple Silicon), mở file → vào thẳng tab Kiểm tra, nút [Tìm lại token] [Cách cài driver token]. Tab Ký số trên màn làm việc ẩn trong trạng thái này.

## Scan Canon
### D1 (`#scan`, `#scan-khong-thay-may`)
- Thay hàng Đầu vào bằng 2 hàng:
  - `Máy:` chip tròn trạng thái (chấm xanh "Canon DR-G1130 · USB · sẵn sàng" / chấm đỏ "Chưa thấy máy scan" / chấm chàm "SANE · thử nghiệm") + [Tìm lại] + gợi ý đặt giấy.
  - `Hồ sơ:` 3 thẻ radio cao 58px: **Màu 300 dpi · 2 mặt** (mặc định, nhãn xanh lá) · Xám 300 dpi · 2 mặt · thẻ viền đứt **Tùy chỉnh…** (mở Cấu hình › Scan Canon); cuối hàng nút **Quét** xanh đặc 116px cao bằng thẻ (F5). Đây là chỗ duy nhất ở D1 dùng nút xanh đặc: quét là việc bắt đầu ngay, không phải "mở" một đầu vào.
- **Lô chưa lưu**: băng vàng dưới hồ sơ: "Lô chưa lưu: 86 trang (43 tờ)" + giờ, hồ sơ + [Mở lại] [Bỏ…] (Bỏ hỏi lại).
- Gần đây đổi tên thành **"Đã lưu gần đây"**: thư mục đích, tình trạng "n PDF · m trang", bấm mở thư mục bằng HĐH.
- Không thấy máy: nút Quét tắt (mờ), ô vàng hướng dẫn cáp / driver.

### Màn quét (`#scan-lam`)
- **Thanh 58px**: [■ Dừng] (viền đỏ) [▶ Quét tiếp] (xanh khi đã dừng) · trạng thái có chấm nháy (xanh = đang quét, cam = đã dừng, đỏ = lỗi) + dòng phụ · ô đếm `trang · tờ · tờ/phút · đang xử lý` · bên phải [Bỏ lô…] [**Lưu… (n PDF)**]. Đang quét: Lưu, Bỏ lô, Quét tiếp tắt.
- **Đầu lưới 34px**: tab `Tất cả (86) | Nghi trắng (n)` (kiểu tab lọc của Xóa ghim: nền #dcebfa, gạch #2f7bd9; số Nghi trắng trên nhãn vàng) · chip cấu hình chỉ đọc `300 dpi · Màu · 2 mặt · JPEG 80 · Bỏ trắng: duyệt` + "Sửa hồ sơ…" · **Chia file** segmented `Mỗi lần nạp = 1 PDF | Gộp đến khi Lưu` (khoá khi đang quét) · cỡ ảnh − +.
- **Lưới** nền #e4e6ea như Nghi xoay / Nghi trắng của Xóa ghim. Mỗi lần nạp có **dòng ngăn** "Lần nạp k · giờ · trang a–b (t tờ) → tên PDF sẽ ra" (gộp thì ghi "gộp vào …"). Ô trang: ảnh nhỏ 112px, nhãn "Trắng" xám (máy chắc) / "Trắng?" vàng #d4a000 (nghi), tên "số · tờ t trước/sau". Trang đang xử lý: ô viền đứt có vệt sáng chạy. Lưới tự cuộn theo trang mới; người dùng cuộn lên thì ngừng tự cuộn.
- Thanh dưới 30px: máy, thư mục lô tạm, chỗ trống ổ đĩa | gợi ý phím.

### Nghi trắng (`#scan-nghi-trang`)
Như Xóa ghim / Tách: chỉ các trang máy cho là trắng hoặc nghi trắng, ảnh 150px. Thanh hỏi vàng #fff4cc căn giữa: "n trang đang chọn gán nhãn: [Trắng (B)] [Nội dung (C)] [Xong (Enter)] · [Xác nhận k trang máy chắc là Trắng] còn x trang · Ctrl+Z · Space". Đã gán B: ảnh xám mờ + tem "B" nghiêng; C: nhãn xanh "C". Ô đang focus viền #2f7bd9, ô chọn nền #cfe3fb.

### Lưu (`#scan-luu`, `#scan-luu-hoi`)
- 560px: Thư mục [Chọn…] · Tiền tố · Mẫu tên file `{tien_to}_{so:03}` + chip biến bấm để chèn + dòng "Ra: …" · Chia file (2 thẻ radio như hộp Thực hiện của Xóa ghim, mô tả số file mỗi cách) · Định dạng chỉ đọc "PDF — JPEG giữ nguyên" · ô tóm tắt "86 trang quét · bỏ 33 B, giữ 4 C → 53 trang trong 2 PDF" · ô **Chuyển sang Bóc tách sau khi lưu** (tắt mặc định, nhớ theo hồ sơ) · hộp vàng "**Mỗi PDF tính 1 lượt.** Lần lưu này dùng 2 lượt (còn 148)". Chân: Enter / Esc, [Huỷ] [Lưu n PDF].
- Còn Nghi trắng chưa duyệt → hộp hỏi 440px trước: [Huỷ] … [Giữ hết (C)] [Bỏ hết (B)] [**Xem từng trang**] (nút chính = an toàn nhất). Không tự làm gì khi chưa chọn.

### Lỗi (`#scan-loi*`)
Băng ngang toàn bề rộng ngay trên lưới (không phải hộp thoại, để vẫn nhìn được trang đã quét): icon, tiêu đề đậm, 1–2 câu việc cần làm, nút bên phải.
- Nạp chồng (vàng, `nap_chong`) và kẹt giấy (vàng, `ket_giay`): [Quét tiếp] [Lưu phần đã quét…]; cuối lưới có ô viền đứt đỏ "Tờ 44 chưa nhận · nạp lại".
- Mất kết nối (đỏ, `mat_ket_noi`): [Tìm lại máy] [Lưu phần đã quét…]; Quét tiếp và Lưu ở thanh trên tắt tới khi thấy máy lại. Câu chữ khẳng định trang đã nhận vẫn an toàn trong lô tạm.

### macOS thử nghiệm (`#scan-mac-thu-nghiem`)
Nhãn chàm **"THỬ NGHIỆM"** cạnh tên (cùng dáng nhãn "Đang phát triển"). Ô xanh nhạt: SANE / `scanimage` tìm thấy ở đâu, phiên bản, thiết bị SANE; cách cài khi thiếu (`brew install sane-backends`). Nếu spike no-go: dùng ô vàng "Scan Canon chưa hỗ trợ trên macOS" thay ô này và bỏ nút Quét (như `#scan-khong-thay-may` nhưng không có Tìm lại).

### Cấu hình › Scan Canon (`#cau-hinh-scan`)
Hộp Cấu hình 1060px (thêm 2 tab Ký số, Scan Canon; chấm cam trên tab khi còn thay đổi). 3 cột thẻ:
1. **Hồ sơ quét**: danh sách (đang chọn nền #dcebfa, nhãn "mặc định") + [Thêm] [Nhân bản] [Đổi tên] [Đặt mặc định] [Xoá] (đỏ; tắt khi còn 1).
2. **Máy và ảnh**: Máy, Độ phân giải (150–600), Màu / Xám (segmented), Một / Hai mặt, Chất lượng JPEG (thanh + số, mặc định 80), Chỉnh nghiêng, Tự cắt khổ, Phát hiện nạp chồng. Tuỳ chọn máy không hỗ trợ: mờ + nhãn cam "Máy không hỗ trợ".
3. **Trang trắng**: Dò trang trắng + gợi ý bắt buộc; 2 thanh ngưỡng Trắng 0,010 / Nghi trắng 0,032 (dùng `thanh_nguong.rs`). **Lưu**: thư mục đích, tiền tố, chia file, mở Bóc tách sau khi lưu.
Chân: [Khôi phục mặc định] · chấm cam "còn thay đổi chưa lưu" · [Huỷ thay đổi] [Lưu].

## Icon mới (viewBox 24, nét 1,25, đầu tròn, currentColor; hình Lucide, ISC — ghi vào `icon_xg/LICENSE.md` khi đưa vào app)
| Tên đề xuất (`icon_xg/*.svg`) | Hình | Dùng ở |
|---|---|---|
| `token` | thẻ USB | Cách làm bước 2, hộp PIN |
| `chung_thu` | tờ giấy + huy hiệu | thẻ Chứng thư số |
| `chia_khoa` | chìa khoá (key-round) | hộp PIN, thẻ PIN |
| `khien_dung` / `khien_x` / `khien_hoi` | khiên ✓ / × / ! | tab Kiểm tra, kết luận |
| `khung_ky` | khung có nét ký | thẻ Hiển thị chữ ký |
| `lam_moi` | hai mũi tên vòng | Làm mới, Tìm lại, Kiểm tra lại |
| `bao_cao` | tờ giấy có dòng | Xuất báo cáo PDF |
| `anh` | ảnh | ảnh / logo chữ ký |
| `dung` | ô vuông | nút Dừng |
| `luu` | đĩa lưu | Lưu PDF |
| `thung_rac` | thùng rác | Bỏ lô |
| `nap_chong` | 2 tờ chồng | lỗi nạp chồng |
| `ket_giay` | tờ giấy gợn sóng | lỗi kẹt giấy |
| `mat_ket_noi` | phích rút (unplug) | rút token, mất kết nối máy |
| `ho_so` | thanh trượt | hồ sơ quét |
| `trang_trang` | tờ giấy + ? | Nghi trắng, bước 2 Scan |
| `canh_bao`, `thong_tin` | tam giác !, tròn i | ô ghi chú |
Dùng lại: `ky`, `quet`, `thu_muc`, `trang`, `chay`, `boc`, menu `menu_*`, `caret`, `tt_xong`, `tt_chua` (+ chấm lỗi đỏ đã có ở danh sách Xóa ghim).

## Ghi chú cho người làm egui
- D1: dùng nguyên `giao_dien/man_dau.rs` với `KY_SO` / `SCAN_CANON`; Scan cần thêm khả năng thay hàng Đầu vào bằng widget riêng (closure `ve_dau_vao`) và chèn một khối trước Gần đây (Lô chưa lưu / ghi chú). Đổi tiêu đề Gần đây qua một trường `tieu_de_gan_day`.
- Thanh 40px Ký số: `SidePanel::top`; tab chế độ là 2 `selectable_label` có gạch dưới tự vẽ (`painter.line_segment`), cùng chiều cao.
- 3 cột Ký số: `SidePanel::left` (292, resizable như danh sách Xóa ghim) + `SidePanel::right` (372, `ScrollArea`) + `CentralPanel`. Thanh dưới: `TopBottomPanel::bottom` 44px.
- Khung chữ ký: một `Rect` toạ độ pt PDF; vẽ bằng `painter.rect_stroke` nét đứt + 4 `Rect` nút; `ui.interact` cho thân (di chuyển) và từng góc (đổi cỡ). Đổi toạ độ màn ↔ pt qua một hàm (phase 11). Chữ xem trước vẽ bằng font egui hiện có (có tiếng Việt), không cần Times trong egui.
- Thẻ chứng thư: `Frame` viền 1px, `radio`; mờ bằng `ui.add_enabled(false, …)` + `RichText::color` đỏ cho lý do.
- Lưới quét: viết riêng `SC/gui/luoi.rs` theo mẫu ô `.nxTile`; dòng ngăn lần nạp là một hàng chiếm cả bề rộng (ngắt `Grid`/vẽ tay theo hàng). Ô "đang xử lý" không cần hiệu ứng sáng nếu tốn khung hình — viền đứt + chữ là đủ.
- Băng lỗi Scan: `TopBottomPanel::top` ngay dưới đầu lưới, màu theo mức (vàng #fffbeb / đỏ #fef2f2), không phải `Window`, để lưới vẫn cuộn được.
- Hộp thoại: `egui::Modal` / `Window` như hộp Thực hiện của Xóa ghim; Enter = nút chính, Esc = huỷ. PIN: `TextEdit::singleline(..).password(true)`, bộ đệm `Zeroizing<String>`.
- `prefers-reduced-motion` không có trong egui: chấm nháy và vệt sáng chỉ vẽ khi `ctx.style().animation_time > 0`.

## Khác với yêu cầu / cần chốt
- **Thư mục ra Ký số**: yêu cầu ghi "_kyso", plan Ký số (luồng dữ liệu + tiêu chí nghiệm thu) chốt **`<nguồn>_DaKySo`**. Prototype theo plan. Đổi thì sửa cả bộ lọc `liet_ke_pdf` (bỏ qua `*_DaKySo`).
- Vị trí ký: thêm preset "Dưới chữ "CHỦ TỊCH"" (tìm chữ trên trang) chỉ là gợi ý — plan phase 11 chưa có; bỏ nếu không làm.
- Ô "đã có chữ ký" ở danh sách Ký số (file đã ký trước, ký thêm bằng nối bản) là trạng thái mới so với plan (chờ / đã ký / lỗi / bỏ qua).
- Nhãn "Mới" trên ô Trang chủ là đề xuất; app hiện không có kiểu nhãn này.
- Ký nháy (mỗi trang một khung nhỏ) chỉ thể hiện qua chọn mẫu "Ký nháy"; chưa vẽ màn riêng.

## Chốt của người điều phối (30/11/2026)
- Thư mục đích Ký số: `<nguồn>_DaKySo` (theo kế hoạch).
- Giữ preset vị trí "Dưới chữ CHỦ TỊCH"; giữ trạng thái file "đã có chữ ký".
- Bỏ nhãn "Mới" trên ô Trang chủ (đồng bộ với các ô khác).
- Màu nhấn Scan Canon: magenta `#a21caf` — giữ.
