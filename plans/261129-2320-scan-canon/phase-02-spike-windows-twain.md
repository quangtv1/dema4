# Phase 02 — Spike Windows TWAIN, go/no-go + số đo (14h)

## Overview
Trên PC Windows 11 thật nối DR-G1130 (và G1100 nếu có), chứng minh app 64-bit điều khiển được DS Canon qua TWAIN DSM 2.x bằng FFI tự viết. Spike cũng đo các thông số quyết định thiết kế phase 04. Kết quả là báo cáo `reports/spike-windows-twain-ket-qua-report.md`. Phần FFI đạt yêu cầu (`ffi.rs`) mang sang `feat/scan-canon`. Lệnh dò tạm thì không merge.

## Requirements
- Phần cứng: PC Windows 11 x64, DR-G1130, cáp USB 2.0, 200 tờ A4 thử (có trang trắng, ghim cũ, giấy mỏng), 2 tờ dính để thử nạp chồng.
- Phần mềm:
  - Canon ISIS/TWAIN driver bản mới nhất cho G1130 (Canon Europe 1.2.11407.01001 SP9).
  - TWAIN DSM 2.x 64-bit (`TWAINDSM.dll` từ twain.org, nếu driver không cài).
  - CaptureOnTouch hoặc CapturePerfect để đo đối chứng.
- Nguồn tham khảo: **chỉ đặc tả TWAIN 2.x** (TWAIN Specification 2.4/2.5 PDF, twain.org). Không đọc mã NAPS2 / twain-dotnet.

## Files (nhánh tạm `spike/twain`, chỉ `ffi.rs` sang nhánh chính)
- `SC/loi/twain/ffi.rs`:
  - `#[repr(C, packed(2))]` cho mọi struct TW_*, vì đặc tả quy định pack 2 trên Windows.
  - Các struct: `TW_IDENTITY`, `TW_VERSION`, `TW_CAPABILITY`, `TW_ONEVALUE`, `TW_ENUMERATION`, `TW_USERINTERFACE`, `TW_PENDINGXFERS`, `TW_SETUPFILEXFER`, `TW_IMAGEINFO`, `TW_EVENT`, `TW_ENTRYPOINT`, `TW_STATUS`.
  - Hằng DG / DAT / MSG / CAP / ICAP / TWRC / TWCC theo bảng đặc tả.
  - Kiểu `DSM_Entry`.
- `SC/loi/twain/dsm_windows.rs`:
  - `LoadLibraryW("TWAINDSM.dll")` + `GetProcAddress("DSM_Entry")`.
  - Cửa sổ ẩn (`CreateWindowExW` lớp riêng) và vòng `PeekMessageW` → `DAT_EVENT/MSG_PROCESSEVENT`.
  - Nếu DSM hỗ trợ `DF_DSM2`, cấp phát bộ nhớ qua `DAT_ENTRYPOINT`.
- `Cargo.toml` (nhánh tạm): thêm feature `windows-sys`: `Win32_Foundation`, `Win32_System_LibraryLoader`, `Win32_System_Memory`, `Win32_Graphics_Gdi`.
- Lệnh dò tạm `dema4_saomai --quet-do` (nhánh tạm): in báo cáo văn bản.

## Steps (spike)
1. Cài driver, chạy CaptureOnTouch quét 10 tờ để chắc phần cứng tốt.
2. Kiểm DSM:
   - `TWAINDSM.dll` có ở `C:\Windows\System32`?
   - `C:\Windows\twain_64\` có DS Canon (`*.ds`)? So với `C:\Windows\twain_32\`.
   - **Ghi bitness DS.** Nếu chỉ có bản 32-bit thì làm thử bước 3–5 bằng build `i686-pc-windows-msvc` của lệnh dò.
3. `MSG_OPENDSM` → `MSG_GETFIRST/GETNEXT` để liệt kê DS → `MSG_OPENDS` Canon.
4. Probe từng CAP bằng `MSG_QUERYSUPPORT` + `MSG_GET`, ghi bảng (hỗ trợ, giá trị mặc định, giá trị đặt được):
   - `CAP_FEEDERENABLED`, `CAP_DUPLEXENABLED`, `CAP_AUTOSCAN`, `CAP_XFERCOUNT`.
   - `ICAP_XRESOLUTION`, `ICAP_PIXELTYPE`, `ICAP_COMPRESSION` (TWCP_JPEG?), `ICAP_IMAGEFILEFORMAT` (TWFF_JFIF?), `ICAP_XFERMECH` (FILE / MEMORY / NATIVE).
   - `ICAP_JPEGQUALITY`, `ICAP_AUTOMATICDESKEW`, `ICAP_AUTOSIZE`, `ICAP_AUTOMATICBORDERDETECTION`, `ICAP_AUTOMATICROTATE`, `ICAP_AUTODISCARDBLANKPAGES`.
   - `CAP_DOUBLEFEEDDETECTION` (+ `_LENGTH` / `_SENSITIVITY` / `_RESPONSE`), `CAP_INDICATORS`, `CAP_UICONTROLLABLE`, `CAP_DEVICEEVENT`, `CAP_PAPERDETECTABLE`, `CAP_FEEDERLOADED`.
5. Truyền ảnh ở 300 dpi, Màu, hai mặt, `ShowUI = FALSE`:
   - (a) `TWSX_FILE` + `TWFF_JFIF`.
   - (b) `TWSX_NATIVE`, rồi app nén JPEG bằng `jpeg-encoder` trên rayon.
   - (c) `TWSX_MEMORY` + `TWCP_JPEG`, chỉ khi (a) không được.
   - Mỗi cách: 200 tờ, đo tờ / phút, ảnh / phút, CPU, RAM, cỡ file trung bình.
6. Đối chứng CaptureOnTouch: cùng 200 tờ, cùng thiết lập.
7. Thử lỗi, ghi mã TWRC / TWCC + `TW_STATUS` + sự kiện:
   - hai tờ dính (nạp chồng);
   - khay rỗng lúc bấm quét;
   - kẹt giấy;
   - rút USB giữa chừng;
   - `MSG_RESET` / `MSG_ENDXFER` để hủy giữa chừng (đo thời gian máy ngừng nạp).
8. Hỏi: DS có tôn trọng `ShowUI = FALSE` không, có hộp thoại riêng nào hiện ra không (ví dụ hỏi khi nạp chồng)?
9. Tiến trình con: chạy lệnh dò như tiến trình con của một app egui nhỏ (stdout là pipe, `CREATE_NO_WINDOW`) để chắc DS vẫn hoạt động khi không có console và cửa sổ cha là cửa sổ ẩn của tiến trình con.

## Tiêu chí go / no-go
**Go** khi đủ cả 5:
1. DS 64-bit nạp được trong tiến trình 64-bit. Nếu chỉ có 32-bit thì bản build i686 nạp được; khi đó go có điều kiện, phase 04 cộng +6 h.
2. Quét hai mặt 300 dpi Màu, 200 tờ, không có hộp thoại của driver, không lỗi.
3. Có ít nhất một cách truyền đạt ≥ 90 % ppm của CaptureOnTouch.
4. Hủy giữa chừng dừng nạp trong ≤ 5 s.
5. Nạp chồng có mã lỗi hoặc sự kiện phân biệt được.

**No-go** (ví dụ driver không chạy trên Win 11): dừng plan, báo người dùng kèm số liệu. Các phương án lúc đó là Windows 10, máy khác, hoặc hoãn.

## Tests
- Test đơn vị `ffi.rs` (cfg windows): `size_of` / `align_of` các struct khớp số tính tay theo pack 2 ghi trong đặc tả. Mỗi giá trị có comment nguồn (mục / bảng của đặc tả).
- Báo cáo có bảng CAP, bảng ppm, bảng mã lỗi.

## Success criteria
- Báo cáo kết luận go / no-go và chọn cách truyền (FILE / NATIVE / MEMORY) cho phase 04, kèm số đo.
- `ffi.rs` có test kích thước, xanh trên CI Windows.

## Risks
- Driver hiện UI dù `ShowUI = FALSE`: ghi lại. Phase 04 xử lý bằng cách cho tiến trình con có cửa sổ thật nếu cần.
- Spec không tải được: dùng bản 2.4 PDF lưu sẵn trong `docs/` ngoài repo (không commit tài liệu bản quyền).
- Rollback: nhánh tạm, không merge.

## Trạng thái: chờ kiểm thiết bị (29/11/2026)
Spike cần máy thật (DR-G1130 / G1100), chưa chạy. Phase phụ thuộc dùng mặc định của plan: TWAIN tiến trình con `--quet-twain` (Windows), SANE `scanimage` (macOS). Mọi mục go / no-go và số đo chưa có.
