# Phase 04 — Backend TWAIN chạy trong tiến trình con (24h; +6h nếu DS chỉ 32-bit)

## Overview
Phase này dựng toàn bộ đường TWAIN trên Windows:
- máy trạng thái TWAIN (state 1→7→1);
- đặt CAP theo `CauHinhQuet`;
- truyền ảnh theo cách đã chọn ở spike 02;
- ánh xạ lỗi;
- hủy giữa chừng;
- tiến trình con `--quet-twain` in sự kiện theo `giao_thuc`.

Máy trạng thái viết generic trên `trait Dsm`. Nhờ đó nó compile và test được trên mọi HĐH bằng DSM giả. Chỉ `dsm_windows.rs` gọi DLL thật.

## Requirements
- Đầu vào: báo cáo spike 02 (bảng CAP, cách truyền, mã lỗi). `ffi.rs` lấy từ spike.
- Không chạy TWAIN trên luồng UI. Tiến trình con có luồng chính riêng, cửa sổ ẩn và vòng thông điệp.
- Tiến trình con **không** gọi `giu_khoa_ung_dung()` vì app đang giữ khoá (`R/main.rs:24-27`). Nó cũng không mở kho, license, giao diện.
- Ghi từng trang ra `<thư mục lô>/p%06d.jpg` (đánh số liên tục qua các lần "Quét tiếp"; số bắt đầu do app truyền vào). Nếu ghi qua file tạm thì đổi tên xong rồi mới in sự kiện `trang`.

## Files
| File | Việc |
|---|---|
| `SC/loi/twain/may_trang_thai.rs` | `trait Dsm { fn goi(&mut self, dg: u32, dat: u16, msg: u16, du_lieu: DuLieu<'_>) -> (u16 /*TWRC*/, Option<u16> /*TWCC*/); fn cho_su_kien(&mut self, het_han: Duration) -> Option<SuKienDs>; }` + `PhienTwain<D: Dsm>`: `mo_dsm`, `liet_ke`, `mo_ds`, `dat_cap(&CauHinhQuet) -> BaoCaoCap`, `quet(&mut self, ra: &Path, so_dau: u32, dung: &AtomicBool, phat: &mut dyn FnMut(SuKienQuet))`, `dong` (luôn về state 1, kể cả khi lỗi) |
| `SC/loi/twain/ffi.rs` | lấy từ spike + test kích thước |
| `SC/loi/twain/dsm_windows.rs` (cfg windows) | `DsmWindows: Dsm`: LoadLibrary, cửa sổ ẩn, vòng `PeekMessageW` + `MSG_PROCESSEVENT` → `MSG_XFERREADY` / `MSG_CLOSEDSREQ` / `MSG_DEVICEEVENT`; cấp phát `DAT_ENTRYPOINT` |
| `SC/loi/twain/con.rs` | `pub fn chay(args) -> i32`: đọc cấu hình JSON từ đối số, luồng đọc stdin (`dung` → đặt `AtomicBool`), chạy `PhienTwain<DsmWindows>`, in `giao_thuc` ra stdout (flush từng dòng). Không phải Windows: trả mã lỗi "chỉ có trên Windows" |
| `SC/loi/twain.rs` | `MayQuetTwain: MayQuet`: `lenh_con` = `current_exe() --quet-twain <json>`, `doc_dong` = `giao_thuc::giai`, `liet_ke` = chạy `--quet-twain --liet-ke` |
| `R/main.rs` | trước `dong_lenh::chay`: `Some("--quet-twain") => exit(chuc_nang::scan_canon::loi::twain::con::chay(..))`. Đây là dòng sửa duy nhất ngoài `SC/` |
| `Cargo.toml` | feature `windows-sys` theo spike (ví dụ `Win32_Foundation`, `Win32_System_LibraryLoader`, `Win32_System_Memory`, `Win32_Graphics_Gdi`) |
| (nếu DS 32-bit) `dema4_rs/src/bin/dema4_quet32.rs` + bước build i686 trong CI release | bin nhỏ chỉ gọi `con::chay`. App 64-bit gọi bin này thay cho `current_exe` khi `liet_ke` 64-bit rỗng mà có DS trong `twain_32` |

## Steps
1. **Test trước** với `DsmGia` (bảng kịch bản: lời gọi mong đợi → TWRC / TWCC trả về):
   - Thứ tự chuẩn: `OPENDSM` → `OPENDS` → đặt `CAP_FEEDERENABLED` trước `CAP_DUPLEXENABLED` / `CAP_AUTOSCAN` → `ICAP_XFERMECH` → `ENABLEDS(ShowUI=0)` → `XFERREADY` → vòng `SETUPFILEXFER` / `IMAGEFILEXFER` / `ENDXFER` (đọc `TW_PENDINGXFERS.Count`) → `DISABLEDS` → `CLOSEDS` → `CLOSEDSM`.
   - CAP không hỗ trợ (`TWRC_FAILURE` / `TWCC_CAPUNSUPPORTED`): bỏ qua, ghi vào `BaoCaoCap`, không dừng.
   - `ICAP_AUTODISCARDBLANKPAGES`: luôn đặt `TWBP_DISABLE` (quyết định 9).
   - Nạp chồng, kẹt giấy, hết giấy, mất kết nối: ánh xạ sang `LoiQuet` theo bảng từ spike.
   - `dung` giữa chừng: `MSG_STOPFEEDER` nếu DS hỗ trợ, ngược lại `MSG_RESET` của PENDINGXFERS; không mất trang đã nhận.
   - Lỗi ở bất kỳ state nào: `dong()` vẫn về state 1 (test ghi lại lời gọi).
   - Đánh số trang liên tục với `so_dau`.
2. Code `may_trang_thai.rs` cho tới khi test xanh (chạy trên macOS).
3. `dsm_windows.rs` + `con.rs`. Sự kiện `trang` chỉ in sau khi file đã đổi tên xong.
4. Cách truyền:
   - FILE + JFIF, có `ICAP_JPEGQUALITY` thì đặt theo hồ sơ.
   - Dự phòng NATIVE: DIB → `Anh` → `jpeg-encoder` trên luồng phụ (hàng đợi giới hạn 8 ảnh để RAM không phình).
   - MEMORY chỉ khi spike bắt buộc.
5. `main.rs` rẽ nhánh. Spawn với `CREATE_NO_WINDOW` (`std::os::windows::process::CommandExt`).
6. (Nếu 32-bit) bin i686 + đường tìm bin cạnh exe; release CI build thêm target i686 cho bin này.

## Tests
- Đơn vị, mọi HĐH: `may_trang_thai::tests::*`, ≥ 12 kịch bản ở bước 1.
- Windows CI: test `ffi` kích thước. Test DS mẫu ở phase 12.
- **Checklist máy thật** (Win 11 + G1130, ghi vào `reports/`):
  - `--quet-twain --liet-ke` thấy máy.
  - 100 tờ hai mặt 300 dpi Màu: đủ 200 sự kiện `trang`, file JPEG mở được.
  - Bấm `dung` ở tờ 50: ngừng nạp ≤ 5 s.
  - Hai tờ dính: sự kiện `loi{NapChong}`, các trang trước vẫn còn.
  - Khay rỗng: `loi{HetGiay}`.
  - Rút USB: tiến trình con thoát hoặc bị app kill (phase 06); không còn tiến trình mồ côi (Task Manager).
  - Bật / tắt `nghieng`, `tu_kho` thấy khác biệt trên ảnh.

## Success criteria
- Test máy trạng thái xanh trên macOS và Windows. Checklist máy thật đạt đủ.
- Không có hộp thoại driver nào hiện ra khi quét bình thường.

## Risks
- DS bỏ qua `ShowUI = FALSE` hoặc hiện hộp hỏi khi nạp chồng: cho cửa sổ ẩn của tiến trình con làm cửa sổ cha (hộp hiện lên trên app). Ghi trong hướng dẫn.
- DS gửi `XFERREADY` qua callback thay vì vòng thông điệp: hỗ trợ cả `MSG_REGISTER_CALLBACK` khi DSM2. Spike quyết định.
- Đếm `PENDINGXFERS` sai ở DS cũ: dừng khi `Count == 0` hoặc nhận `TWRC_XFERDONE` + `CAP_FEEDERLOADED == false`.
- Rollback: gỡ nhánh `--quet-twain` trong `main.rs` + file `twain/`. Không ảnh hưởng chức năng khác.

## Trạng thái: completed phần code (30/11/2026); chờ kiểm thiết bị
- [x] Máy trạng thái trên `trait Dsm` + `DsmGia` (mô phỏng trạng thái 1/3/4/5/6/7, báo SEQERROR khi gọi sai thứ tự): 17 test `may_trang_thai` + 5 `con` + 3 `twain` + 3 `ffi` + 1 `may_quet`, xanh trên macOS. Chạy trên mọi HĐH.
- [x] `ffi.rs` (hằng số + cấu trúc pack(2), test kích thước), `dsm_windows.rs` (`#[cfg(windows)]`), `con.rs`, `MayQuetTwain`, `main.rs` rẽ `--quet-twain` và `--quet-gia`.
- [x] Kiểm kiểu Windows từ macOS: `cargo clippy --target x86_64-pc-windows-msvc` và `i686-pc-windows-msvc` trên một crate tạm gom `ffi` / `may_trang_thai` / `dsm_windows` / `con` / `giao_thuc` / `may_quet`: sạch cảnh báo. Controller vẫn nên chạy CI Windows (`cargo test`) để thấy test `ffi` kích thước chạy trên Windows.
- [ ] Chờ kiểm thiết bị (Win 11 + DR-G1130): toàn bộ checklist "Máy thật" ở trên (liệt kê máy, 100 tờ hai mặt, `dung` ở tờ 50, nạp chồng, khay rỗng, rút USB, nghiêng / tự khổ). Kèm các điểm mà hành vi thật có thể khác đặc tả, xem mục "Giả định chờ kiểm".

Quyết định / sai khác:
- Spike 02 bỏ qua (không có máy): dùng mặc định kế hoạch, giả định DS 64-bit. Nếu DS chỉ 32-bit: thêm bin i686 chỉ gọi `con::chay`, đổi `chuong_trinh_con()` trong `twain.rs` (một chỗ). Code đã kiểm kiểu được cho `i686-pc-windows-msvc`.
- `ffi.rs` không cfg windows (chỉ kiểu và hằng, không `unsafe`) để test kích thước và `DsmGia` chạy mọi HĐH. `unsafe` chỉ ở `dsm_windows.rs`, mỗi khối có `// SAFETY:`. Hằng số lấy từ `twain.h` chính thức của TWAIN Working Group (twain.org, BSD), không từ mã GPL.
- `trait Dsm` ở mức bộ ba (DG, DAT, MSG) nhưng dữ liệu đã gõ kiểu (`DuLieu`: `DinhDanh`, `Cap`, `GiaoDien`, `TepXfer`, `Cho`, `ThongTinAnh`); lớp thật đổi sang cấu trúc `ffi`. Sự kiện `XFERREADY` / `CLOSEDSREQ` qua `cho_su_kien` (vòng thông điệp + `MSG_PROCESSEVENT`); không dùng callback DSM2.
- Chỉ truyền FILE + JFIF. Dự phòng NATIVE (DIB → JPEG) và MEMORY **chưa làm** (YAGNI, chưa có số liệu spike): thiếu FILE hoặc JFIF thì báo lỗi "Driver không hỗ trợ truyền ảnh…". Thêm NATIVE nếu kiểm thiết bị cho thấy cần.
- CAP không hỏi `MSG_QUERYSUPPORT`: đặt thử `MSG_SET`, DS từ chối thì bỏ qua và ghi `BaoCaoCap.bo_qua` (in ra stderr của con). Bắt buộc: `CAP_FEEDERENABLED`, `ICAP_XFERMECH`, `ICAP_IMAGEFILEFORMAT`. Phát hiện nạp chồng: `CAP_DOUBLEFEEDDETECTION` = siêu âm + `RESPONSE` = dừng (khi hồ sơ bật `trung_nap`); mã `PAPERDOUBLEFEED` ánh xạ `NapChong`.
- Tên file driver ghi chỉ ANSI (`TW_STR255`): đường dẫn lô có ký tự ngoài ASCII (tên Việt) thì driver ghi vào `%PUBLIC%\dema4_scan_tmp` rồi con đổi chỗ (rename, khác ổ thì copy + xoá) vào lô. Sự kiện `trang` chỉ in sau khi file ở đúng chỗ.
- Trước khi bật DS hỏi `CAP_FEEDERLOADED`: khay rỗng → `HetGiay` ngay, không bật DS.
- Dừng: sau trang đang nhận, `MSG_STOPFEEDER` (ảnh đã quét sẵn trong máy vẫn nhận); DS không hỗ trợ thì `MSG_RESET` của PENDINGXFERS. `dong()` luôn đưa về trạng thái 1 (ENDXFER → RESET → DISABLEDS → CLOSEDS → CLOSEDSM).
- Chờ `XFERREADY` tối đa 30 s (`HAN_CHO_XFERREADY`), quá thì `Treo`; app mẹ vẫn có hạn 60 s im lặng ở `tien_trinh`.
- Mặt trước / sau: xen kẽ theo thứ tự nhận trong lần nạp (hai mặt: lẻ = trước, chẵn = sau), IMAGEINFO không cho biết mặt.
- Thêm `may_quet::doc_kich_thuoc_jpeg` (đọc SOFn từ header JPEG) làm dự phòng khi IMAGEINFO lỗi; dùng chung với backend SANE.
- Con giả chạy được từ chính binary: `dema4_saomai --quet-gia` (tham số qua `SC_CON_GIA`); `main.rs` rẽ trước khi giữ khoá ứng dụng.
- `Cargo.toml`: `windows-sys` thêm `Win32_Foundation`, `Win32_System_LibraryLoader`.

Giả định chờ kiểm (đánh dấu cho phase nghiệm thu):
- Hành vi `STOPFEEDER` sau `ENDXFER` (số trang còn chờ và trạng thái 6 / 5) khác nhau giữa DS; kiểm trên G1130.
- `ShowUI = FALSE` có thật sự không hiện hộp thoại; hộp "nạp chồng" của driver có xuất hiện không (cửa sổ ẩn là cửa sổ cha).
- `ICAP_AUTOSIZE` / `AUTOMATICBORDERDETECTION` / `AUTOMATICDESKEW` / `ICAP_JPEGQUALITY` có được driver Canon nhận; giá trị `TWBP_DISABLE` cho bỏ trang trắng.
- DSM chọn DS theo `ProductName`; hai máy trùng tên thì chỉ mở được máy đầu.
- Mã TWCC thật khi nạp chồng / kẹt giấy / hết giấy / rút cáp (bảng ánh xạ `loi_tu_ma`).
