# sohoa-sm — tính năng chi tiết

Chuyển từ README; hướng dẫn thao tác có hình: [huong-dan-su-dung-sohoa-sm.docx](huong-dan/huong-dan-su-dung-sohoa-sm.docx).

## Trang chủ

Mở app vào Trang chủ: bấm ô chức năng để bắt đầu (rê chuột xem tóm tắt). Về Trang chủ: menu **Chức năng › Trang chủ** hoặc bấm logo Sao Mai góc dưới phải màn giới thiệu.

**Làm tiếp gần đây**: 5 thư mục / file vừa làm (Đếm, Tách, Mục lục, Bóc tách, Xóa ghim) kèm tình trạng lúc rời màn — bấm 1 dòng là mở lại đúng chức năng, đúng thư mục (Bóc tách: cả loại tài liệu; Mục lục: cả sheet, dòng tiêu đề, mẫu). Thư mục đã đổi chỗ → **Chọn lại…**; × bỏ 1 dòng, **Xoá lịch sử** bỏ hết. Cùng danh sách ở **Tệp tin › Gần đây**.

![Trang chủ](anh/trang-chu.png)

## Đếm trang A4

Chọn thư mục (gồm cả thư mục con) → **Đếm**. Lọc theo khổ (tab A0–A7), bấm tên file để mở. Tuỳ chọn **Check ký số**, **Check DPI**. Xong tự lưu `<thư mục>_dem.txt` và `_dem_chitiet.txt`; popup có **Mở kết quả** · **Copy dữ liệu** (dán vào Excel).

![Đếm trang A4](anh/dem-trang-a4.png)

## Tách văn bản

1. **Chọn thư mục → Phân tích**: nhãn tự động (Index, Trắng, Nghi trắng, Nghi xoay, Nghi cắt) hiện dần theo từng hồ sơ; có thể Dừng và phân tích tiếp lần sau.
2. **Tab Hồ sơ**: sửa nhãn bằng phím **S** (Split, điểm cắt) · **D** (Điểm đầu: bỏ phần đứng trước) · **I** (Index) · **B** (Trắng) · **C** (bỏ nhãn) · **90 / 180** (xoay); bấm đúp để phóng to.
3. **Duyệt Nghi trắng / Nghi xoay / Nghi cắt** (bắt buộc trước khi tách). Nghi cắt: trang có chữ đầu trang khớp biểu thức trong Cấu hình (`;` hoặc, `+` và, `{…}` nhóm); Enter xác nhận điểm cắt, S / Cách đổi về Nội dung, Ctrl+A rồi Enter áp cả loạt.
4. **Tab Văn bản**: xem trước từng văn bản sẽ sinh ra.
5. **Tách** → `<thư mục gốc>_vanban/…/<hồ sơ>/<hồ sơ>.1.pdf …`, giữ cấu trúc thư mục con; file PDF gốc không bị sửa.

![Tab Hồ sơ](anh/tach-ho-so.png)

![Tab Văn bản](anh/tach-van-ban.png)

Nhãn, cache và log nằm trong [thư mục dữ liệu](#dữ-liệu-làm-việc-và-làm-tiếp-trên-máy-khác), không ghi vào thư mục đầu vào.

**Cắt nâng cao** (ô chip trên thanh Tách): gõ dải trang rồi Enter — `3`, `3-4`, `5-last`, `last-2`, `đầu`, `cuối`. Chip áp cho mọi hồ sơ của thư mục; trong từng văn bản chỉ giữ các trang theo chip, đánh số lại liên tục. Chip đỏ (sai cú pháp) chặn tách. Chip không lưu: mở lại hoặc đổi thư mục thì ô trống.

**Xóa ghim theo trang** (hộp Xem lớn, nhóm Xóa ghim, bút bật sẵn): kéo vùng hoặc tô nét; phạm vi Mọi trang / Lẻ / Chẵn / Trang chọn; áp ngay khi thả chuột, Ctrl+Z hoàn tác. Khi tách, ảnh scan của trang có lần xoá được sửa thật, file ra không còn ảnh gốc chứa vết; trang không có lần xoá chép nguyên. Lớp chữ OCR ẩn trong vùng xoá được giữ. JPEG 2000, ảnh nội tuyến và trang không có ảnh không xoá được: tách vẫn chạy, cảnh báo ghi vào log. Lần xoá lưu theo hồ sơ, Xuất / Nhập phiên làm việc mang theo.

**Sắp xếp và Hiển thị**: *Sắp xếp ▾ › Lát văn bản* xếp trang theo từng văn bản; *Hiển thị* ẩn trang trắng / index / nội dung để duyệt gọn — chỉ đổi trang đang thấy, không đổi nhãn hay kết quả tách.

**PDF 2 lớp** (Cấu hình › Tách văn bản › mục 4, tắt sẵn; ô cùng tên ở hộp xác nhận Tách): trang scan đọc lại bằng gói mô hình tiếng Việt tải về khi cần, ghi lớp chữ ẩn thay lớp cũ; trang chữ máy và trang đã có lớp chữ do app ghi giữ nguyên. Ô bật thì phân tích xong app quét nền từng file (nửa số lõi, tạm dừng khi Tách), kết quả lưu ở `<dữ liệu app>/lop_chu/` để Tách dùng lại. Thanh đáy: *PDF/A: x/y file* / *x/y trang*. Hộp Xem lớn: nút *PDF/A* hiện khung dòng chữ (xanh: phần mềm khác, cam: do app), chọn và chép chữ; giữ trạng thái cho mọi trang, mọi file. Con lăn chuột lật trang (giữ ⌥ Option để cuộn ảnh).

**Nén ảnh scan khi tách** (Cấu hình › Tách văn bản › mục 3): giữ nguyên số điểm ảnh và dpi, chỉ đổi cách lưu ảnh JPEG của trang. Hồ sơ chép nguyên (không nhãn, không xoay) vẫn chép từng byte và không qua bước này.
- **Tối ưu không mất** (bật sẵn): mã lại bảng Huffman của JPEG như `jpegtran -optimize`, điểm ảnh giống hệt từng bit, dung lượng chỉ giảm hoặc giữ nguyên (thường −5–15 %). Ảnh không phải JPEG (JPX, JBIG2, Flate…) giữ nguyên.
- **Tự nhận xám / đen trắng** (tắt sẵn, **có mất**): trang scan màu mà thực chất không có màu → trang xám đổi sang JPEG xám (bỏ kênh màu, −20–35 %), trang chữ đen trắng đổi sang CCITT G4 (nét chữ nhị phân hoá theo Otsu, −80–95 %). Trang có dấu đỏ, chữ ký xanh hoặc nét màu mảnh giữ màu; nghi ngờ thì giữ nguyên. Giấy ngả vàng nhẹ mà chữ xám trung tính có thể bị xếp là trang màu (an toàn, chỉ mất cơ hội nén). Nên thử trên vài hồ sơ rồi so mắt trước khi dùng cho cả lô.
- Chưa làm: nén lại JPEG chất lượng thấp hơn (mozjpeg, vướng trùng ký hiệu `jpeg_*` với MuPDF) và tách nền / chữ (MRC, phải hạ dpi nền).

## Sinh mục lục hồ sơ

1. **File biên mục**: Excel (.xlsx .xlsb .xls) hoặc CSV, mỗi văn bản một dòng, các dòng cùng hồ sơ liền nhau; chọn sheet và **Dòng tiêu đề** (nút ⌄ xem 10 dòng đầu).
2. **Mẫu mục lục**: 4 mẫu có sẵn hoặc mẫu DOCX riêng (biến dạng `{ten_bien}`).
3. **Tab Mẫu**: biến tự khớp cột cùng tên; bấm ô **Lấy từ** để chọn cột khác hoặc gõ giá trị cố định. **Nhóm theo** = cột tách hồ sơ.
4. **Tab Kết quả**: xem trước mục lục từng hồ sơ.
5. **Sinh mục lục** → mỗi hồ sơ một file DOCX (tên mặc định `MLHS_{so_ho_so}`).

Ví dụ **Mẫu 04 – Vĩnh Phúc** với file biên mục có đủ cột (Số hồ sơ, Tên hồ sơ, STT, Số ký hiệu, Ngày tháng, Trích yếu, Tác giả, Tờ số, Ghi chú): 11/11 biến tự ghép, tab Kết quả ra mục lục từng hồ sơ.

![Mẫu 04 – Vĩnh Phúc: tab Mẫu đã ghép đủ biến](anh/muc-luc-mau-04-mau.png)

![Mẫu 04 – Vĩnh Phúc: tab Kết quả](anh/muc-luc-mau-04-ket-qua.png)

## Bóc tách dữ liệu

1. **Nguồn văn bản**: chọn thư mục PDF (gồm thư mục con).
2. **Mô hình đọc**: mô hình đã khai ở **Cấu hình › Bóc tách** — máy chủ nội bộ (vLLM / Ollama / LM Studio, địa chỉ chuẩn OpenAI `http://<máy>:<cổng>/v1`), Gemini (Vertex AI express mode hoặc AI Studio), Claude, GPT, OpenRouter. Dịch vụ đám mây có sẵn địa chỉ và danh sách model: chỉ cần dán khoá API (Gemini mặc định `gemini-3.7-flash` qua Vertex AI); địa chỉ sửa được khi đi qua proxy riêng (bắt buộc `https://`).
3. **Loại tài liệu**: Văn bản hành chính, Hồ sơ đất đai, Hợp đồng hoặc loại riêng. Tab **Trường dữ liệu** xem các trường và câu lệnh gửi mô hình, sửa tên cột / mô tả / chuẩn hoá; **Thử đọc** file đang xem (không trừ lượt chạy).
4. **Bắt đầu**: tab **Kết quả bóc** hiện từng file (PDF bên trái, các trường bên phải), sửa tay rồi **Lưu**; lọc `lỗi` / `5/6` rồi **Chạy lại (n)** chỉ đọc lại các file đang hiện. Tắt app giữa chừng (app hỏi trước khi tắt) → mở lại qua **Làm tiếp gần đây**: kết quả đã đọc còn nguyên, nút **Tiếp tục (n)** chỉ đọc n file còn lại.
5. Kết quả: `<thư mục>_boc_tach.xlsx` cạnh thư mục nguồn — mỗi file 1 dòng, nạp thẳng vào **Sinh mục lục** làm file biên mục; bật **Google Sheet** để có tab bản sao kết quả (tab trống = tên thư mục nguồn): có thay đổi thì tự ghi lại cả tab, tối đa 1 lần mỗi phút (khoá service account hoặc Apps Script — script mẫu `sohoa-sm/apps-script-mau/boc_tach.gs`; bản trước v2.1.2 cần dán lại script mới). Kết quả (cả phần sửa tay) còn được gửi về trạm Sao Mai để sao lưu, nâng chất lượng bóc tách — mỗi máy 1 thư mục theo mã máy.

Mỗi trang cần đọc được gửi tới mô hình đọc đã chọn: máy chủ nội bộ thì ảnh không ra khỏi mạng đơn vị; dịch vụ đám mây thì ảnh gửi tới máy chủ của hãng (không dùng cho tài liệu mật). Khoá API lưu mã hoá trên máy.

![Bóc tách: tab Trường dữ liệu sau Thử đọc](anh/boc-tach-truong.png)

![Bóc tách: tab Kết quả bóc](anh/boc-tach-ket-qua.png)

## Xóa ghim

Mở 1 file PDF hoặc cả thư mục (nút giữa màn, **Tệp tin › Mở…**, ô **Đầu vào** hoặc kéo thả) → bấm góc / cạnh trên biểu tượng **Góc**, **Cạnh**, hoặc vẽ vùng bằng **Tùy biến** (− xoá, + bảo vệ) trên trang **Gốc** → xem khung **Đích** → **Xóa ghim (n)** góc dưới phải.

- **Danh sách** (trái): kéo mép đổi rộng, thu nhỏ thành dải dọc; sắp **Tên file** / **Trang**; lọc tên, lọc gộp theo trạng thái hoặc số trang (`1-3, 7, >10`); **Lọc nâng cao** theo khổ A0–A7 (xếp khổ như Đếm A4), chiều, dải trang — mặc định chọn hết, ô không có trang mờ; tick là lọc ngay, dải trang áp sau 2 giây; **Reset** để bỏ lọc. Tick file để chạy.
- **Vùng**: góc / cạnh có sẵn (xanh lá; cạnh luôn hết chiều dài trang), vẽ tay xoá (xanh lam), **Bảo vệ** (hồng, nét đứt), **Vô đối** (cam, xoá cả trong vùng bảo vệ). Phạm vi **Tất cả / Trang lẻ / Trang chẵn / Từng trang** theo vùng đang chọn. Chỉnh **Rộng / Cao** (% trang), **Mức xoá** (0–100, cao = mạnh: tới 60 nhận vết nhạy dần, trên 60 phủ dần cả vùng về màu giấy, 100 = đặc; mép chỗ xoá chuyển dần) bằng thanh trượt hoặc ô số; kéo cạnh / thân để đổi cỡ / di chuyển. Chọn nhiều kiểu AutoCAD (kéo sang phải = nằm trọn, sang trái = chạm), `Shift`, `Ctrl+A`; `Delete` xoá vùng vẽ, chuột phải đổi loại / nhân bản / phạm vi; **Xóa vùng vẽ** (có hỏi lại); `Ctrl+Z` hoàn tác. `F1`: bảng thao tác nhanh.
- **Chế độ mini**: nút **^** góc phải thanh menu thu thanh công cụ thành 1 hàng biểu tượng (4 góc · 4 cạnh · − / + vẽ vùng · phạm vi trang · Xóa vùng vẽ · AI) để có thêm chỗ xem trang; bấm lại để mở đầy đủ.
- **Xem trước = file xuất**: Gốc | Đích rộng bằng nhau, cuộn cùng nhau; ảnh Đích vẽ ở đúng DPI sẽ xuất bằng đúng bước xoá (chỉ khác ở nén JPEG). Liên tiếp / Từng trang, vừa ngang / vừa cao (tính theo từng trang), 25–150 %; phóng / thu giữ trang đang xem ở giữa khung.
- **Tô nền trắng**: tô trắng đặc toàn bộ mọi vùng xoá (chỉ chừa vùng Bảo vệ và khối nhận diện layout).
- **File đích**: **Thư mục mới** (`<nguồn>_xoaghim/` hoặc thư mục chọn bằng nút **Chọn**, giữ thư mục con và tên file), **Cạnh gốc** (`<tên>_xoaghim.pdf`), hoặc **Ghi đè file gốc** (Cấu hình, không hoàn tác được).
- **Nhận diện layout** (AI, YOLOv12s-DocLayNet): không xoá vào khối chữ / bảng; tải mô hình 37,5 MB một lần ở **Cấu hình › Xóa ghim** (kiểm SHA-256), sau đó chạy ngoại tuyến.
- **Trạng thái** cạnh từng file: ✓ đã xoá, ↻ đã đổi vùng / tuỳ chọn, ! kết quả mất, ○ chưa xoá; **Xóa ghim (n)** chỉ chạy file đã tick cần chạy, ▾ › **Chạy lại mọi file đã tick**. Hộp kết quả: **Mở thư mục**, **Mở ở Tách**.
- **PDF 2 lớp**: trang vẽ lại (xoá ghim, nghiêng) giữ lớp chữ OCR ẩn của trang gốc, đặt theo đúng xoay / nghiêng / cắt; trang chỉ xoay / cắt hoặc không có vùng chép nguyên. Chỉ trang bị bỏ (Trắng) mất chữ. Chữ thật (trang chữ / vector) bị vẽ thành ảnh thì lớp chữ chuyển thành ẩn.
- Vùng / tuỳ chọn theo thư mục lưu tự động (chung theo thư mục, riêng theo nội dung từng PDF); mang sang máy khác bằng **Tệp tin › Xuất / Nhập phiên làm việc**. Nên **Xóa ghim trước** rồi mới gắn nhãn ở Tách. Xóa ghim không phải công cụ che thông tin (ảnh trang gốc vẫn có thể còn trong bản lưu khác).

![Xóa ghim](anh/xoa-ghim.png)

## Ký số

Ký hàng loạt PDF bằng **chứng thư số trên USB token** (Ban Cơ yếu: bit4id, SafeNet; CA công cộng dưới Root CA quốc gia: VNPT-CA, Viettel-CA, FPT-CA, BKAV-CA, MISA-CA, CA2, EasyCA, SmartSign… — đã ghim toàn bộ danh mục rootca.gov.vn: các gốc quốc gia G2, G3, USBTOKEN, RS, MOBILEPKI, TSA, EMA, MIC cũ và mọi CA trung gian, kể cả CA dấu thời gian; cài driver token của hãng trước; token có nhiều chứng thư thì tự chọn chứng thư còn hạn mới nhất; chứng thư hết hạn vẫn ký được, chỉ cảnh báo), chuẩn **PAdES B-T** (kèm dấu thời gian Ban Cơ yếu; không kết nối được máy chủ dấu thời gian thì vẫn ký theo giờ máy tính và cảnh báo). Chọn thư mục PDF → chọn **chứng thư** → đặt **vị trí chữ ký** trên trang xem trước (kéo thả; góc dưới phải / trái hoặc dưới chữ CHỦ TỊCH; áp cho mọi file hoặc riêng file) → **Ký số (n)** và nhập PIN (tuỳ chọn **Nhớ mã PIN**). Kết quả ghi vào `<nguồn>_DaKySo` (giữ thư mục con, file gốc không đổi). Tab **Kiểm tra chữ ký** kiểm từng chữ ký (toàn vẹn, chứng thư, chuỗi tới Root G1/G2 Ban Cơ yếu hoặc Root CA quốc gia, dấu thời gian của TSA Ban Cơ yếu hoặc TSA các CA công cộng, thu hồi) và xuất báo cáo PDF; kiểm tra không tính lượt.


- **Ký tiếp sau khi tắt ngang**: trạng thái từng file được ghi ngay khi ký xong. App tắt đột ngột / mất điện / treo, lần vào Ký số sau hiện hộp *Lần ký trước chưa xong* → **Ký tiếp n file** mở lại thư mục, dọn file tạm còn sót, chọn sẵn các file còn lại (giữ vị trí dấu như lần trước, không tính thêm lượt) rồi bấm Ký số. Lô xong mà còn file lỗi cũng được nhớ, nên ký vét được cả sau khi tắt app.
- **Kiểm dung lượng trước khi ký**: bấm Ký số thì app cộng dung lượng các file sẽ ký (kèm phần chữ ký nối thêm, dự phòng 10%) và so với chỗ trống của ổ lưu kết quả; thiếu hoặc sát nút thì hiện cảnh báo nêu số file còn đủ chỗ, chọn *Vẫn ký* hoặc *Huỷ*. Ghi đè file gốc chỉ tính phần nối thêm. Ổ mạng / Drive không hỏi được chỗ trống thì bỏ qua.
- **Chữ trong dấu**: mặc định in "Người ký", "Chức vụ", "Email", "Cơ quan", "Thời gian ký" (email lấy từ chứng thư; trường trống tự bỏ; tick "Ẩn tiêu đề" để chỉ in thông tin); di chuột vào trường hiện tay nắm ⋮, kéo thả để đổi thứ tự in; Thời gian ký chọn định dạng (mặc định `30.12.2022 10:32:34 +07:00`) và múi giờ (`+07:00`, `(GMT+7)`, `GMT+7`, `(UTC+07:00)` hoặc không ghi); thanh A · B · I · AA (in hoa) áp cho đoạn đang chọn hoặc cả cụm; phông mặc định Times New Roman 10 pt, nhúng vào PDF.
- **Thời gian ký**: hộp tiến độ hiện *đã chạy* và *còn khoảng* (giờ:phút:giây khi quá 1 giờ), không tính lúc tạm dừng; kết thúc hiện thời gian lượt này và *tổng cả lần ký* (cộng các lượt ký lại / ký tiếp, kể cả sau khi tắt app).
- **Rút token / ổ đĩa đầy**: lô tạm dừng, file đang ký không bị ghi dở; cắm lại token hoặc giải phóng chỗ trống rồi Tiếp tục.
- **File PDF hỏng** (mã hoá, bị khoá ký thêm, cấu trúc lỗi): không đưa vào *Ký lại file lỗi*; hộp kết quả nêu riêng và có nút **Chép danh sách file hỏng** để kiểm tra. File không đọc được như PDF bị bỏ tick ngay khi mở thư mục.
- **File lớn** (tới vài GB): file trên 64 MB được ánh xạ bộ nhớ thay vì đọc trọn vào RAM; số file ký song song tự giảm khi tổng dung lượng vượt hạn mức theo RAM máy (file lớn hơn hạn mức ký một mình).
- **Ký thêm vào file đã có chữ ký**: ký nối bản (incremental), chữ ký cũ giữ nguyên và vẫn hợp lệ. Không ký file có chữ ký chứng nhận P=1 (cấm mọi thay đổi) hoặc P=2 (chỉ cho điền biểu mẫu): ký thêm sẽ làm chữ ký chứng nhận bị báo vi phạm; các file này vào danh sách file hỏng. Xoay / bỏ trang trên file đã ký sẽ làm chữ ký cũ bị báo "đã sửa sau khi ký" (app hỏi trước).

![Ký số](anh/ky-so.png)

## Scan Canon

Quét từ máy Canon DR-G1130 / DR-G1100 ra PDF (Windows: TWAIN; macOS: SANE). Màn đầu: **Máy scan** (ô thả xuống, **Cập nhật**, **Kiểm tra kết nối**), **Tùy chỉnh** (dpi, JPEG %, **2 mặt**, **Màu** / **Đen trắng**, khổ giấy) và **Lưu vào** (ổ cứng, MinIO, S3, GCS + **Kiểm tra nơi lưu**); nút **Quét** ở đầu cột phải, chỉ chạy khi máy và nơi lưu đều đạt (chưa đạt thì hộp **Chưa sẵn sàng quét** nêu lý do). Trang hiện dần; trang **Nghi trắng** chờ bạn gán nhãn rồi **Lưu**. Mỗi file PDF tính 1 lượt.

![Scan Canon](anh/scan-canon.png)

![Scan Canon: duyệt Nghi trắng](anh/scan-canon-nghi-trang.png)

## Cấu hình

Menu **Cấu hình** mở **trang Cấu hình** thay màn đang làm (mở sẵn mục của màn đó), lưu ở file `.sohoa-sm.cfg` trong thư mục dữ liệu.

- **Sidebar trái**: Đếm trang A4 · Tách văn bản · Sinh mục lục · Bóc tách dữ liệu · Xóa ghim, và **Dữ liệu ứng dụng** (thư mục dữ liệu + Mở thư mục, Xoá cache phân tích của thư mục Tách đang mở, Dọn dữ liệu cũ — có hỏi lại). Mục còn thay đổi chưa lưu có chấm cam. Nút cạnh **Quay lại** (Ctrl+B) thu sidebar thành dải biểu tượng.
- **Hàng tiêu đề**: Khôi phục mặc định (chỉ mục đang xem) · nhãn "n chức năng chưa lưu" · **Huỷ thay đổi** · **Lưu** (Ctrl+S, ở lại trang; ô báo đỏ thì khoá) · nút cửa sổ: ⧉ thu thành **cửa sổ 1120 × 720** nổi trên màn đang làm, □ trở lại toàn cửa sổ (Ctrl+M). Dạng hiển thị được nhớ.
- **Quay lại <màn>** / Esc (cửa sổ thu nhỏ: ✕, bấm ra ngoài): còn thay đổi thì hỏi **Không lưu · Ở lại · Lưu và quay lại**.
- Mọi mục cùng cột nội dung cố định — đổi mục không nhảy bố cục.

![Cấu hình Tách văn bản](anh/cau-hinh-tach.png)

![Cấu hình dạng cửa sổ thu nhỏ](anh/cau-hinh-cua-so-nho.png)

![Cấu hình Đếm trang A4](anh/cau-hinh-dem.png)

![Cấu hình Bóc tách](anh/cau-hinh-boc-tach.png)

## Dữ liệu làm việc và làm tiếp trên máy khác

Mọi dữ liệu làm việc (cấu hình, khoá API mã hoá, license, nhãn / cache / log Tách, kết quả Bóc tách, lịch sử gần đây) nằm ở **một chỗ cố định theo người dùng**, không phụ thuộc chỗ đặt file chạy — dời / chép file chạy sang thư mục khác vẫn làm tiếp được:

- Windows: `%LOCALAPPDATA%\sohoa-sm`
- macOS: `~/Library/Application Support/sohoa-sm`

**Từ bản đổi tên sohoa-sm**: lần chạy đầu, nếu thư mục trên chưa có mà thư mục bản trước (`sm-dema4` cùng cấp) có thì dữ liệu được **chép** sang (bản cũ giữ nguyên; file cấu hình `.dema4_saomai.cfg` thành `.sohoa-sm.cfg`) — giữ lại cấu hình, license, danh sách gần đây, cache. Mã PIN Ký số và khoá Scan Canon trong Keychain macOS được chuyển sang tên mới khi đọc lần đầu.

Phần Tách (nhãn, góc xoay, cờ duyệt, kết quả phân tích) nằm trong **1 file kho** `kho_tach.bin`, khoá theo **nội dung từng PDF** (64 KB đầu + 64 KB cuối + kích thước) chứ không theo đường dẫn: đổi tên / di chuyển thư mục, mở thư mục cha hay con, chép sang ổ khác vẫn thấy lại phần đã làm của từng file, không phân tích lại. Cùng 1 PDF ở nhiều chỗ dùng chung nhãn. Trước khi **Tách**, app đọc lại nội dung từng file: file đã bị thay bản khác (cùng tên) không bị tách theo nhãn cũ. Vùng + nhật ký Xóa ghim ở file kho riêng `kho_xoa_ghim.bin` (cùng cách ghi). Kết quả Bóc tách vẫn ở `viec/<thư mục>/boc_tach.jsonl`, mỗi kết quả kèm id nội dung nên cũng tìm lại được khi đổi tên / di chuyển. Kho ghi nối từng thay đổi nhỏ (sửa 1 nhãn ghi vài chục byte), tắt máy giữa chừng không hỏng; **Cấu hình › Dữ liệu ứng dụng › Dọn dữ liệu cũ** bỏ phần đã làm của PDF không mở lại quá 12 tháng. Chỉ mở được 1 cửa sổ app (1 nơi ghi kho).

**Làm tiếp trên máy khác** (màn Tách, Bóc tách hoặc Xóa ghim, đã mở thư mục): **Tệp tin › Xuất phiên làm việc…** đóng gói nhãn, góc xoay, cache phân tích, kết quả bóc tách và vùng Xóa ghim của thư mục đó thành `<tên>.sohoa-sm.zip` (mặc định vào thư mục Tải về; không có khoá API, license, cấu hình). Ở máy kia mở thư mục chứa các PDF đó — **cấp nào, tên gì cũng được**: khớp theo nội dung file — rồi **Tệp tin › Nhập phiên làm việc…**: hộp xác nhận cho biết % PDF khớp, loại tài liệu mới; mỗi hồ sơ giữ **bản sửa sau cùng** (máy này hoặc gói), kết quả bóc tách đọc được không bị bản lỗi đè; báo cáo liệt kê hồ sơ hai máy cùng sửa. Nên chia hồ sơ cho từng người, không đổi ngưỡng / Phân tích lại giữa chừng, và để đồng hồ máy đúng giờ.

## Dòng lệnh

```
sohoa-sm <thư mục> [--dpi] [--kyso] [--khong-ghi]                        # Đếm
sohoa-sm --tach <thư mục pdf> [--nhan <file nhãn>] [--xuat-nhan <file>] [--ra <thư mục cha>]
                                     # nhãn lấy từ kho (chưa có → phân tích tự động); --nhan: file nhãn dạng chữ ngoài;
                                     # --xuat-nhan: ghi nhãn trong kho ra file chữ rồi dừng; ứng dụng đang mở → báo, không chạy
```

## Trợ giúp

**Trợ giúp › Hướng dẫn sử dụng** (F1) mở đúng tab của màn đang dùng; **Thông tin** có phiên bản và website.

![Hướng dẫn sử dụng](anh/huong-dan.png)

Sau mỗi lần chạy xong, app gửi số liệu thống kê (không gửi nội dung tài liệu) về Sao Mai và báo trong popup kết quả. Riêng **Bóc tách** gửi ảnh trang PDF tới mô hình đọc do người dùng chọn để lấy dữ liệu; thống kê gửi về Sao Mai chỉ gồm số file / trang / trường và tên mô hình.

## Cài đặt và mở lần đầu

- **macOS**: **System Settings › Privacy & Security › Open Anyway**, hoặc `xattr -d com.apple.quarantine ~/Downloads/sohoa-sm && chmod +x ~/Downloads/sohoa-sm`.
- **Windows** (SmartScreen): **More info › Run anyway**.
- **Windows, mở không lên cửa sổ** (máy card Intel driver cũ): từ v2.2.2 app không còn dò Vulkan nên không còn crash ở `igvk64.dll`. Vẫn không lên → cập nhật driver card đồ hoạ, hoặc thử chạy trong PowerShell: `$env:WGPU_BACKEND="gl"; .\sohoa-sm.exe`.
