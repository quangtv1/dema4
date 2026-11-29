# Nghiên cứu: Scan Canon cho Canon imageFORMULA DR-G1130 / DR-G1100

Ngày: 2026-11-29 · Chỉ nghiên cứu, không sửa code · Tiếng Việt

## Khuyến nghị chốt

**Kiến trúc: một trait `MayQuet` với hai backend.**
- **Windows:** TWAIN 2.x (FFI tự viết, DSM + DS Canon ISIS/TWAIN). Đây là backend chính thức, dùng driver Canon.
- **macOS (Apple Silicon):** SANE `canon_dr` qua `scanimage` (tiến trình ngoài, libusb). Đây là backend duy nhất có tên hai model này trên Mac. **Trạng thái: thử nghiệm, chưa kiểm chứng.** Cổng chấp nhận: spike trên Mac thật phải quét được 300 dpi, duplex, blank-skip đúng. Nếu không đạt, Mac hiển thị "Scan Canon chưa hỗ trợ trên macOS" và không mở chức năng.
- **Không chọn:** WIA (không có driver WIA cho G1130), ICA/ImageCaptureCore (không có bằng chứng), Canon DR SDK (không liệt kê hai model), VueScan (thương mại, dịch ngược), gọi CaptureOnTouch (không điều khiển được).

**Giới hạn trung thực:** Canon không công bố driver macOS cho DR-G1100/G1130 trong các trang đã đọc (Canon Europe chỉ có Windows và Linux; Canon USA không hiện driver Mac cho hai model). Trang "Installing the Driver" và "System Requirements" trong manual Canon không thuộc họ DR-G (không nêu model, chỉ có MF Scan Utility), nên không dùng làm bằng chứng. Vì vậy **không có đường Canon-driver trên Mac**; mọi hỗ trợ Mac phụ thuộc SANE.

**Mặc định:** 300 dpi, màu, blank-skip BẬT, duplex theo hồ sơ, xuất PDF nhiều trang (JPEG nén bên trong).

**Tích hợp Bóc tách:** "Scan → Bóc tách" là một nút nối luồng: sau khi ghi PDF xong, gọi hàm chạy hàng đợi của Bóc tách với danh sách đường dẫn. Đã kiểm tra mã: `chuc_nang/boc_tach/loi/chay.rs` có `chay_hang(files: &[(usize, PathBuf)], loai, anh, mo_hinh, song_song, dung, gui)` và `doc_file(pdf: &Path, ...)`. Input là danh sách file PDF, nên handoff chỉ cần truyền đường dẫn PDF vừa ghi, không cần định dạng mới.

**Rủi ro lớn nhất:** (a) DS Canon có bản 64-bit không (chưa kiểm chứng; nếu chỉ 32-bit, cần helper 32-bit trên Windows); (b) máy đã ngừng bán (G1130 ngừng ~2019, G1100 ~2020 theo retailer), mua cũ, driver có thể không còn cập nhật; (c) không có máy thật để test trong CI.

## 1. Xác minh driver và nền tảng

### 1.1 Windows
- Canon Europe, G1130: ISIS/TWAIN **1.2.11407.01001 SP9 (12/2017)**, ghi tương thích Windows 32-bit và 64-bit; hệ điều hành liệt kê Windows 10 và 7. Nguồn: https://canon-europe.com/support/products/document-scanners/dr-series/imageformula-dr-g1130.html
- Citrix Ready, G1130 ISIS/TWAIN (Windows 7/8/10 64-bit, Server 2008/2012 R2): https://citrixready.citrix.com/canon-europe-ltd/imageformula-dr-g1130-isis-twain-driver.html
- Canon Latin America, G1100: liệt kê Windows 11, kèm ISIS/TWAIN, CapturePerfect, Kofax VRS: https://www.cla.canon.com/en/p/imageformula-dr-g1100
- Canon USA, G1130: có mục Windows 11 nhưng không hiện file driver (0 kết quả). Chưa xác nhận Windows 11 chính thức.
- Forum Canon USA (2023): "Canon won't be supplying a driver" cho Windows 11, là ý kiến người dùng, không phải chính thức. https://community.usa.canon.com/t5/Scanners/DR-G1130-Document-Scanner-windows-11-drivers/m-p/425433 (không tải được)

### 1.2 macOS
- Canon Europe G1130: chỉ Windows và Linux. Không có driver Mac.
- Canon USA G1130/G1100: dropdown có macOS (Tahoe 26 đến OS X 10.1) nhưng danh sách driver rỗng (0 kết quả). Không xác nhận.
- Không tìm thấy bằng chứng ICA/ImageCaptureCore cho G1130.
- Canon ghi driver Mac TWAIN cho các model khác (ví dụ DR-S150, DR-M160 II, DR-C225 II): https://asia.canon/en/support/0100992131 . Không có cho G1100/G1130.
- CaptureOnTouch for Mac V4.18.26.0309 (macOS 14/15/26), bản cập nhật không nêu G1100/G1130: https://asia.canon/en/support/0200668324
- VueScan công bố hỗ trợ G1130 trên Windows, macOS, Linux; đây là dịch ngược driver, không phải Canon: https://www.hamrick.com/vuescan/canon_dr_g1130.html
- SANE `canon_dr`: `init_model()` nhận diện "DR-G1100" và "DR-G1130": https://gitlab.com/sane-project/backends/-/raw/master/backend/canon_dr.c . Tùy chọn: `df-length`, `df-thickness` (trùng nạp), `swskip` (bỏ trang trắng theo %), `swdeskew`, `rollerdeskew`, `mode`, `dropout-front/back`.

### 1.3 Canon DR SDK và ScanServer
- ScanServer 4.9.1 (Nhật, 11/2025) liệt kê model: DR-G2110, DR-G2140 (không có G1100/G1130): https://canon.jp/support/software/os/select/dr/ScanServer_Ver491forWindows
- DR Scanner SDK: free, cần đăng ký DSP, hỗ trợ email 3 tháng, không nêu model: https://canon.jp/business/solution/imageformula/developers/dr-scanner-sdk
- **Kết luận:** loại khi chưa có xác nhận từ Canon.

### 1.4 Ghi chú về model
- Digital Engineering (2013): G1130 130 ppm, G1100 100 ppm, ADF 500 tờ, duplex, phát hiện trùng nạp. Không nêu dpi của tốc độ đó, nên không coi 130 ppm là số ở 300 dpi. https://www.digitalengineering247.com/article/canon-offers-dr-g1130-and-dr-g1100-production-document-scanners/products
- Retailer: G1130 ngừng bán 2019 (https://m.cdwg.com/product/canon-imageformula-dr-g1130/2946371), G1100 ngừng 2020 (https://www.cdw.com/product/canon-imageformula-dr-g1100-600dpi-100ppm-document-scanner/5293497). Canon USA community xác nhận G1100 ra năm 2013 nhưng không có ngày EOL chính thức: https://community.usa.canon.com/t5/Scanners/When-is-the-end-of-life-for-Canon-imageFORMULA-DR-G1100-scanners/m-p/536882

## 2. Thuộc tính TWAIN và tối ưu tốc độ (Windows)

CAP/ICAP theo tên chuẩn TWAIN 2.x (nguồn: https://asprise.com/twain/index.html). Phải probe trên máy thật bằng `MSG_QUERYSUPPORT`, không giả định.

| Mục | Thuộc tính | Ghi chú |
|---|---|---|
| Trùng nạp | `CAP_DOUBLEFEEDDETECTION`, `_LENGTH`, `_SENSITIVITY`, `_RESPONSE` | Dùng cảm biến siêu âm nếu DS báo hỗ trợ |
| Patch code | `ICAP_PATCHCODEDETECTIONENABLED`, `ICAP_SUPPORTEDPATCHCODETYPES` | Có thể cần phụ kiện patch decoder (chưa rõ bản chất) |
| Trang trắng | `ICAP_AUTODISCARDBLANKPAGES` | Ưu tiên driver-side |
| Deskew/xoay | `ICAP_AUTOMATICDESKEW`, `ICAP_AUTOMATICROTATE` | Driver-side, giảm xử lý app |
| Kích thước | `ICAP_AUTOSIZE`, `ICAP_AUTOMATICBORDERDETECTION` | |
| Màu | `ICAP_AUTOMATICCOLORENABLED`, `ICAP_PIXELTYPE` | |
| Nạp/duplex | `CAP_FEEDERENABLED` (bật trước), `CAP_DUPLEXENABLED`, `CAP_AUTOSCAN`, `CAP_XFERCOUNT` | |
| Truyền dữ liệu | `DAT_IMAGEMEMXFER` (RAM), `DAT_IMAGEFILEXFER` (file), `ICAP_COMPRESSION` (JPEG) | Chọn FILEXFER + JPEG để không giữ ảnh thô trong RAM |

**Đường truyền nhanh:** ưu tiên `DAT_IMAGEFILEXFER` ghi thẳng vào thư mục tạm của batch, dùng `ICAP_COMPRESSION_JPEG` nếu DS hỗ trợ. Nếu DS chỉ có `MEMXFER`, ghi từng trang ra đĩa ngay khi nhận, không gom trong RAM.

**Ước lượng dung lượng:** 300 dpi A4 màu thô khoảng 26 MB/trang; gray khoảng 8,7 MB. Với 1.000 trang, thô là 26 GB, nên bắt buộc stream và nén JPEG (vài trăm KB đến 1-2 MB/trang tuỳ nội dung).

**Ppm thực tế:** 130 ppm là số danh nghĩa, chưa rõ dpi. Ở 300 dpi màu, duplex, thông lượng thực tế thấp hơn; phải đo trên máy thật (spike P0). Không hứa con số trong báo cáo.

## 3. Đường macOS (SANE)

- Cài `sane-backends` + `libusb` (Homebrew), gọi `scanimage --device-name <dev> --resolution 300 --mode Color --source Duplex ...`. Dùng tiến trình ngoài, không link libsane vào app, tránh rủi ro giấy phép và FFI.
- Kiểm tra cần làm: nhận diện USB trên Apple Silicon, quyền USB (không cần admin nếu libusb hoạt động), tốc độ, blank-skip (`swskip`), trùng nạp (`df-length`/`df-thickness`).
- Giấy phép SANE: chưa xác minh giấy phép của `libsane` và `backends`; kiểm tra trước khi phân phối. Gọi như tiến trình ngoài giảm rủi ro nhưng không loại bỏ nghĩa vụ phân phối nếu kèm binary.
- Nếu spike thất bại, giữ "không hỗ trợ trên macOS" và ghi rõ giới hạn trên giao diện.

## 4. Kiến trúc và tái dùng trong DEMA4

### 4.1 Giao diện chung
- `trait MayQuet { fn liet_ke(&self)->Vec<Thiet>; fn quet(&mut self, cau_hinh, thu_muc_tam, dung: &AtomicBool, gui: &Sender<SuKien>) -> Result<Lo, Loi>; }`
- Hai impl: `twain` (cfg windows) và `sane` (cfg macos). Dùng mẫu luồng nền có sẵn trong `chung/pdf/dem.rs` (`Sender<SuKien>` + `AtomicBool`), gọi `ctx.request_repaint()`.
- Windows: luồng nền tạo cửa sổ ẩn + vòng `GetMessage` cho `MSG_PROCESSEVENT`. Không chạy TWAIN trên luồng UI.

### 4.2 Tái dùng
- **Ghi PDF:** `chuc_nang/xoa_ghim/loi/xuat.rs` đã dùng `mupdf::pdf::PdfDocument` ghi ảnh thành PDF. Dùng lại mẫu này.
- **Trang trắng (fallback app):** `la_anh_den_trang` trong `xoa_ghim/loi/xuat.rs` (cùng ngưỡng). Chỉ chạy khi driver/SANE không hỗ trợ blank-skip.
- **Hướng trang (fallback):** `chung/phan_tich/huong_trang.rs` (ONNX) khi driver không xoay.
- **Barcode/tờ index:** `zxing-cpp` đã có trong Tách.
- **Render, cache, Gần đây:** `chung/pdf/render.rs`, `chung/pdf/cache_trang.rs`, `giao_dien/gan_day.rs`.
- **License:** `chung/license.rs` (`ChucNang`, `quyet_dinh`) để thêm ChucNang quota cho Scan Canon.
- **Bóc tách:** `boc_tach/loi/chay.rs` (`chay_hang`, `doc_file`) nhận PDF.
- **JPEG:** `jpeg-encoder` (đã có). TIFF cần crate mới.
- **Chưa có:** mã Canon nào trong `src/` (placeholder chỉ ở màn Trang chủ).

### 4.3 Luồng handoff Scan → Bóc tách
1. Hồ sơ quét (profile) chọn: 300 dpi, màu, duplex, blank-skip, xuất PDF, thư mục đích.
2. Quét ghi từng trang JPEG vào `thu_muc_tam/<lo>/` (FILEXFER).
3. Khi xong lô: ghép PDF (mupdf) vào thư mục đích, tên theo quy tắc hồ sơ.
4. Nút "Bóc tách" gửi `Vec<(index, PathBuf)>` (các PDF vừa ghi) vào `chay_hang` với `LoaiTaiLieu` và `CauHinhAnh` do người dùng chọn trong màn Bóc tách (cần xác định: lấy cấu hình hiện hành hay hỏi lại).
5. Chỉ bật nút khi lô có ít nhất một PDF và không còn tác vụ quét.

### 4.4 Luồng UI
Chọn hồ sơ → quét (đếm trang, hủy, cảnh báo trùng nạp) → xem thumbnail (xoá, quét lại trang, chèn trang) → lưu PDF → (tuỳ chọn) Bóc tách → mở lại từ Gần đây.

### 4.5 Bộ nhớ
Stream ra đĩa theo trang; UI chỉ giữ thumbnail. Ghép PDF theo đoạn để không nạp toàn bộ lô vào RAM.

## 5. Trade-off (ngắn)

| Phương án | Chính thức | Mac | Kiểm soát blank/trùng nạp | Độ phức tạp | Xếp hạng |
|---|---|---|---|---|---|
| TWAIN FFI (Windows) + SANE (Mac, thử) | Có (Windows) | Thử nghiệm | Tốt (Windows), vừa (SANE) | Trung bình-cao | **1** |
| NAPS2 console (dự phòng/MVP) | Gián tiếp | Có (apple/SANE) | Hạn chế (không có cờ ultrasonic) | Thấp; GPL-2 khi phân phối | **2** (bản mẫu) |
| Canon DR SDK | Không xác nhận model | Không | Chưa rõ | Cao | Loại |
| WIA / ISIS / ICA / CaptureOnTouch | Không | Không/không rõ | Không | Cao/không kiểm soát | Loại |

## 6. Phân pha và giờ ước tính (thô, chưa đo)

| Pha | Nội dung | Giờ |
|---|---|---|
| P0 Spike Windows | Mua máy cũ, cài driver, probe DS/CAP bằng tool nhỏ, đo ppm 300 dpi, bitness DS, NAPS2 để đối chiếu | 16-20 |
| P0b Spike Mac | `scanimage` trên Apple Silicon, libusb, duplex, blank-skip, đo ppm | 8-12 |
| P1 TWAIN core | FFI DSM 2.x, luồng nền, mở DS, cấu hình CAP, FILEXFER + JPEG, ghi từng trang | 40-56 |
| P2 Xuất & handoff | Ghép PDF (mupdf), đặt tên, thư mục, nút Bóc tách, fallback blank (app) | 20-24 |
| P3 UI | Hồ sơ, màn quét, thumbnail, chèn/quét lại, hủy, Gần đây, license | 40-48 |
| P4 Mac backend | Backend SANE trong trait, UI trạng thái thử nghiệm, kiểm thử trên máy Mac | 16-24 |
| P5 Tách lô (tuỳ chọn) | Barcode (zxing), patch code (nếu máy có) | 16-24 |

**MVP:** P0 + P1 + P2 + P3 (Windows, PDF, blank-skip, Bóc tách) ~ **116-148 giờ**. Mac (P0b + P4) thêm ~24-36 giờ và có thể bị loại sau spike. Đây là ước lượng; phụ thuộc máy thật và driver.

**Phạm vi MVP không gồm:** TIFF, OCR tìm kiếm được, patch code, trùng nạp nâng cao (chỉ dừng và báo người dùng), nhiều máy cùng lúc.

## 7. Rủi ro

| Rủi ro | Mức | Giảm thiểu |
|---|---|---|
| Không có máy G1130/G1100 | Cao | Mua máy cũ trước P0 |
| DS chỉ 32-bit | Trung bình-cao | Helper 32-bit (cùng repo) |
| Driver không có Windows 11 | Trung bình | Kiểm tra trên máy Windows 11 thật ở P0 |
| Mac: không có driver Canon, SANE chưa thử | Cao | Cổng spike P0b; nếu không đạt, ẩn trên Mac |
| Blank-skip driver bỏ nhầm trang | Trung bình | Ghi số trang bỏ, tuỳ chọn giữ lại trang trắng |
| CI không có phần cứng | Cao | Test FFI bằng DS giả; test luồng bằng mock nội bộ chỉ cho logic (không thay thế test máy thật) |
| Giấy phép NAPS2 (GPL-2) / SANE / TWAIN DSM | Chưa xác minh | Kiểm tra trước khi phân phối binary bên thứ ba |
| Driver Canon ngừng cập nhật | Trung bình-cao | Không có roadmap chính thức |

## Câu hỏi chưa giải quyết

1. Mac có bắt buộc không? Nếu có, chấp nhận Mac là "thử nghiệm" hoặc không hỗ trợ?
2. Bóc tách sau khi quét dùng cấu hình nào (cấu hình đang chọn hay hỏi lại)?
3. Blank-skip mặc định BẬT: có cần giữ lại trang trắng để người dùng xem không?
4. Định dạng: chỉ PDF, hay cần TIFF? PDF tìm kiếm được cần OCR (repo chưa có OCR).
5. Patch code: máy khách có phụ kiện patch decoder không?
6. DEMA4 có phát hành công khai không? Ảnh hưởng đến NAPS2 và GPL.
7. Scan Canon nằm trong quota license? Tính theo trang hay theo lần quét?
8. Số máy G1130/G1100 và máy Windows 11 để test có sẵn không?

## Hạn chế nghiên cứu

- Canon USA/Europe (driver, datasheet) trả 401/403; thông số lấy từ bài báo 2013 và nguồn bán lẻ.
- Không đọc được đặc tả TWAIN 2.4 đầy đủ; CAP lấy từ Asprise.
- Không có máy thật, không thử SANE/NAPS2/TWAIN thực tế; mọi nhận định về hành vi là suy luận từ tài liệu.
- Manual Canon đã mở (oip.manual.canon) không thuộc họ DR-G, không dùng làm bằng chứng.
- Ước lượng giờ và ppm chưa đo.

## Nguồn

- Canon Europe, G1130: https://canon-europe.com/support/products/document-scanners/dr-series/imageformula-dr-g1130.html
- Canon USA, G1130 (không tải được): https://www.usa.canon.com/support/p/imageformula-dr-g1130-document-scanner
- Canon LatAm, G1100: https://www.cla.canon.com/en/p/imageformula-dr-g1100
- Citrix Ready, G1130: https://citrixready.citrix.com/canon-europe-ltd/imageformula-dr-g1130-isis-twain-driver.html
- Citrix Ready, G1100: https://citrixready.citrix.com/canon-europe-ltd/isis-twain-driver-for-dr-g1100.html
- Digital Engineering (2013): https://www.digitalengineering247.com/article/canon-offers-dr-g1130-and-dr-g1100-production-document-scanners/products
- Canon Nhật, ScanServer 4.9.1: https://canon.jp/support/software/os/select/dr/ScanServer_Ver491forWindows
- Canon Nhật, DR Scanner SDK: https://canon.jp/business/solution/imageformula/developers/dr-scanner-sdk
- Canon Nhật, DR Scanner SDK tính năng: https://canon.jp/biz/product/office-device/imageformula/developers/dr-scanner-sdk/features
- Canon Asia, Mac TWAIN (DR-S150 ví dụ): https://asia.canon/en/support/0100992131
- Canon Asia, CaptureOnTouch for Mac: https://asia.canon/en/support/0200668324
- Canon manual DR (không thuộc họ G, chỉ tham khảo): https://oip.manual.canon/USRM2-6463-zz-DR-enUV/contents/dmu-inst-drv_inst.html
- Canon USA community, G1130 Windows 11: https://community.usa.canon.com/t5/Scanners/DR-G1130-Document-Scanner-windows-11-drivers/m-p/425433 (không tải được)
- Canon USA community, EOL G1100: https://community.usa.canon.com/t5/Scanners/When-is-the-end-of-life-for-Canon-imageFORMULA-DR-G1100-scanners/m-p/536882
- CDW, G1130: https://m.cdwg.com/product/canon-imageformula-dr-g1130/2946371
- CDW, G1100: https://www.cdw.com/product/canon-imageformula-dr-g1100-600dpi-100ppm-document-scanner/5293497
- Asprise, TWAIN CAP/ICAP: https://asprise.com/twain/index.html
- TWAIN forum, thông điệp Windows: https://twain.org/forums/topic/twain-application-windows-c-callbacks-win-message-loop/
- TWAIN forum, DS 64-bit: https://twain.org/forums/topic/64-bit-twain-only-sees-64-bit-twain-drivers/
- TWAIN self-cert 2.4 (không đọc được nội dung): https://Twain.org/wp-content/uploads/2018/03/TWAIN_Self_Certification_Process_for_Data_Sources_2.4.pdf
- SourceForge, TWAIN DSM 2.3.0: https://sourceforge.net/projects/twain-dsm/files/
- crate `twain` 0.1.0: https://lib.rs/crates/twain
- NAPS2 CLI: https://www.naps2.com/doc/command-line
- NAPS2 LICENSE (GPL-2.0 or later): https://github.com/cyanfish/naps2/blob/master/LICENSE
- SANE canon_dr (mã nguồn): https://gitlab.com/sane-project/backends/-/raw/master/backend/canon_dr.c
- VueScan, G1130: https://www.hamrick.com/vuescan/canon_dr_g1130.html
- Adobe, TWAIN Mac 64-bit: https://helpx.adobe.com/acrobat/kb/acrobat-dc-does-not-support-twain-drivers-on-mac.html
- Microsoft, IWiaDevMgr2: https://learn.microsoft.com/en-us/windows/win32/wia/-wia-iwiadevmgr2

## Trạng thái

Status: DONE_WITH_CONCERNS
Summary: Chốt TWAIN FFI (Windows) + SANE qua scanimage (Mac, thử nghiệm có cổng spike); handoff PDF sang chay_hang của Bóc tách; 300 dpi, blank-skip bật; MVP Windows ~116-148 giờ.
Concerns: Chưa có máy thật; không có driver Canon cho Mac; DS 64-bit, Windows 11 và ppm chưa kiểm chứng.
