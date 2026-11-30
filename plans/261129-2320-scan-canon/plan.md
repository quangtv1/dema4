---
title: "Scan Canon: quét DR-G1130 / DR-G1100 ra PDF trong DEMA4"
description: "Chức năng Scan Canon: TWAIN 2.x (Windows, tiến trình con) + SANE scanimage (macOS, thử nghiệm có cổng spike); 300 dpi, duyệt Nghi trắng trước khi bỏ, xuất PDF, tuỳ chọn chuyển sang Bóc tách, quota theo file PDF."
status: pending
priority: P2
effort: 151h
branch: main
tags: [scan-canon, twain, sane, ffi, pdf, egui, license]
created: 2026-11-29
---

# Scan Canon

**Đầu vào:** `plans/reports/nghien-cuu-261129-2305-scan-canon-dr-g1130-g1100-report.md` (trait `MayQuet`, TWAIN Windows + SANE macOS; loại WIA / ICA / Canon SDK / VueScan / CaptureOnTouch / NAPS2).
Viết tắt: `SC/` = `dema4_rs/src/chuc_nang/scan_canon/`; `R/` = `dema4_rs/src/`.

## Bắt đầu khi nào, quan hệ với Ký số

- **Code bắt đầu khi `feat/man-dau-d1` (v2.9.0) đã merge vào `main`.** Nhánh `feat/scan-canon` tạo từ `main` sau merge. Lý do: cần `giao_dien/man_dau.rs`, `chan_trang.rs`, `gan_day` 10 mục, ô "scan_canon" ở Trang chủ.
- **Spike phần cứng (02, 03) chạy được ngay**, song song với D1 và Ký số. Code spike nằm trên nhánh tạm, chỉ phần FFI đạt mới mang sang `feat/scan-canon`.
- **Ký số (v2.10.0) và Scan Canon cùng sửa các file đăng ký chức năng:** `chung/license.rs` (`ChucNang`), `giao_dien/gan_day.rs` (`ChucNang`, `TOI_DA_LUU`), `cau_hinh/gui/hop_cau_hinh.rs` (`TabCauHinh`), `app/mod.rs` (`Man`), `app/trang_chu.rs`, `giao_dien/man_dau.rs`, `chung/cau_hinh.rs`, `apps-script/loi.js`, `.github/workflows/build.yml`, `Cargo.toml`. Mọi chỗ sửa này dồn vào **một phase (07)** để rebase gọn.
- **Khuyến nghị phiên bản:** Scan Canon phát hành **v2.11.0, sau Ký số**. Phase 01–06 chỉ thêm file mới nên chạy song song với Ký số. Phase 07 chờ Ký số merge. Nếu Ký số còn chưa merge khi 06 xong, ai merge trước lấy v2.10.0, bên kia rebase phase ghép nối và lấy số sau. Phiên bản chỉ ghi lúc phát hành (phase 13), không ghi sớm.
- `TOI_DA_LUU` của Gần đây: 50 (v2.9.0) → 60 (Ký số) → **70** (Scan Canon). Nếu Scan đi trước: 60.

## Quyết định

Người dùng chốt:
1. **Nền tảng:** Windows (chính) + macOS (thử nghiệm, SANE). Phase 03 là spike có tiêu chí go / no-go. No-go thì màn Scan Canon trên macOS báo "Scan Canon chưa hỗ trợ trên macOS" và không quét.
2. **Bóc tách là tuỳ chọn:** có ô "Sau khi lưu, mở Bóc tách với các file vừa quét" (mặc định tắt, nhớ theo hồ sơ quét). Không bắt buộc.
3. **Trang trắng:** mặc định 300 dpi, dò trang trắng BẬT. Trang trắng **không bị bỏ ngầm**: vào tab **Nghi trắng**, người dùng gán nhãn B / C và xác nhận (như Tách / Xóa ghim). Chỉ trang đã xác nhận B mới bị loại khỏi PDF.
4. **Chỉ xuất PDF.** Không TIFF, không OCR.
5. **Không có patch code.** Chia lô: xem quyết định 13.
6. **Phát hành công khai, clean-room:** không chép code GPL (NAPS2, SANE…). FFI TWAIN viết theo đặc tả TWAIN 2.x. SANE chỉ gọi `scanimage` có sẵn trên máy, không nhúng, không link.
7. **Quota tính theo mỗi file PDF ghi ra:** mỗi PDF = 1 lượt (`bat_dau` trước khi ghi, `ket_thuc(true)` sau khi ghi xong). Quét mà chưa lưu thì không tính.
8. **Có máy thật** (DR-G1130 / G1100, PC Windows 11, Mac). Các phase 02, 03, 04, 05, 10, 13 có checklist chạy trên máy thật.

Planner chốt (kỹ thuật, có lý do):
9. **Tắt bỏ trang trắng ở driver** (`ICAP_AUTODISCARDBLANKPAGES`, `swskip`), vì driver bỏ trang thì app không còn trang để đưa vào tab duyệt (trái quyết định 3). App tự dò bằng `chung/phan_tich/chi_so_trang.rs` (`tinh_chi_so`, `phan_loai`; cùng ngưỡng mặc định với Tách: 0.01 / 0.032). Tốc độ không giảm: máy scan vẫn phải nạp và chụp tờ đó. Ảnh trắng JPEG chỉ vài chục KB. Dò ở ảnh thu nhỏ tốn khoảng 30–50 ms một trang trên pool rayon, nên ở 260 ảnh / phút chỉ chiếm chưa tới 0,3 nhân CPU.
10. **Vẫn dùng xử lý phía driver cho tốc độ và chất lượng:** chỉnh nghiêng (`ICAP_AUTOMATICDESKEW` / `rollerdeskew` hoặc `swdeskew`), tự cắt khổ (`ICAP_AUTOSIZE` / `ICAP_AUTOMATICBORDERDETECTION` / `swcrop`), nén JPEG ở driver, truyền file (`DAT_IMAGEFILEXFER` + `TWFF_JFIF`) và stream từng trang ra đĩa. Chỉ bật những CAP mà DS báo hỗ trợ (`MSG_QUERYSUPPORT`).
11. **Chế độ màu mặc định: Màu 24-bit, JPEG chất lượng 80.** Lý do: tài liệu lưu trữ có dấu đỏ, chữ ký xanh; xám làm mất thông tin. Có thêm **Xám** trong hồ sơ. **Đen trắng (1-bit) ngoài phạm vi**, vì đường JPEG không chở được ảnh 1-bit. Phase 13 đo ppm cả Màu lẫn Xám. Nếu Màu bị nghẽn USB nặng, chỉ ghi số đo vào hướng dẫn, không đổi mặc định.
12. **TWAIN chạy trong tiến trình con** của chính binary (`dema4_saomai --quet-twain`). SANE cũng là tiến trình con (`scanimage`). Một bộ chạy tiến trình và một giao thức sự kiện dùng cho cả hai (DRY). Có 3 lợi ích:
    - Driver Canon crash hay treo thì không kéo app chết: hết thời gian chờ là kill.
    - Nếu spike cho thấy DS chỉ có bản 32-bit, chỉ cần build thêm một bin `i686` nhỏ, không phải sửa kiến trúc.
    - Fake backend dùng đúng giao thức đó.
13. **Chia file:** hồ sơ chọn "Mỗi lần nạp giấy = 1 file PDF" (mặc định) hoặc "Gộp các lần nạp tới khi bấm Lưu". Còn tách theo tờ index (mã vạch) thì làm ở chức năng Tách sau khi quét. Không làm patch code, không đọc barcode lúc quét.
14. **Không nhúng TWAIN DSM, không nhúng SANE.** Windows nạp `TWAINDSM.dll` (driver Canon / twain.org cài sẵn) bằng `LoadLibraryW` lúc chạy. Thiếu DLL thì báo cách cài. macOS tìm `scanimage` theo thứ tự `/opt/homebrew/bin`, `/usr/local/bin`, rồi `PATH`. Thiếu thì hướng dẫn `brew install sane-backends`.
15. **Lô tạm bền vững:** trang ghi vào `<gốc dữ liệu>/scan_canon/<mã lô>/p000001.jpg` kèm `lo.json` (nhãn, hướng, thứ tự). App crash hay mất điện thì lần mở sau D1 hiện "Lô chưa lưu (N trang): Mở lại / Bỏ". Lưu xong thì xoá lô tạm.
16. Cấu hình gộp vào `chung/cau_hinh.rs`, khoá tiền tố `sc_` (như `xg_`). Hồ sơ quét lưu một khoá JSON `sc_ho_so=`.
17. Không thêm `thong_ke_scan_canon` trên trạm (YAGNI). Chỉ thêm mã `scan_canon` vào `TEN_CN`.
18. `unsafe` chỉ ở `SC/loi/twain/ffi.rs` và `SC/loi/twain/dsm_windows.rs`, mỗi khối có `// SAFETY:`. Phần còn lại của `SC` dùng `#![deny(unsafe_code)]`.

## Các phase

| # | Phase | Giờ | Phụ thuộc | Máy thật | Trạng thái |
|---|---|---|---|---|---|
| 01 | [Nền: khung module, trait, giao thức sự kiện, fake backend, cfg-gating](phase-01-nen-trait-giao-thuc.md) | 6 | v2.9.0 merge | — | pending |
| 02 | [Spike Windows TWAIN (go/no-go + số đo)](phase-02-spike-windows-twain.md) | 14 | — (FFI tối thiểu, nhánh tạm) | Win 11 + G1130 | pending |
| 03 | [Spike macOS SANE (go/no-go)](phase-03-spike-macos-sane.md) | 6 | — | Mac + G1130 | pending |
| 04 | [Backend TWAIN tiến trình con](phase-04-backend-twain.md) | 24 | 01, 02 | có (checklist) | pending |
| 05 | [Backend SANE scanimage](phase-05-backend-sane.md) | 10 (no-go: 2) | 01, 03 | có (nếu go) | pending |
| 06 | [Lõi lô: chạy tiến trình, xử lý trang, dò trắng, lô tạm + khôi phục](phase-06-loi-lo-va-xu-ly-trang.md) | 14 | 01 | — | pending |
| 07 | [Ghép nối: license, Gần đây, màn, Trang chủ, Cấu hình, trạm, CI](phase-07-ghep-noi-dang-ky.md) | 8 | 01, Ký số merge (khuyến nghị) | — | pending |
| 08 | [Xuất PDF + chia file + quota mỗi PDF](phase-08-xuat-pdf-va-quota.md) | 10 | 06, 07 | — | pending |
| 09 | [Màn Scan Canon: D1 (hồ sơ, Gần đây) + màn quét trực tiếp](phase-09-man-quet-d1.md) | 18 | 04 hoặc 05, 06, 07 | — | pending |
| 10 | [Duyệt Nghi trắng + Lưu + chuyển Bóc tách](phase-10-duyet-trang-luu-boc-tach.md) | 16 | 08, 09 | có (đầu-cuối) | pending |
| 11 | [Cấu hình › Scan Canon + sửa hồ sơ quét](phase-11-cau-hinh-ho-so.md) | 8 | 07, 09 | — | pending |
| 12 | [CI: DS mẫu TWAIN trên Windows runner](phase-12-ci-ds-mau-twain.md) | 5 | 04, 07 | — | chờ CI xác nhận |
| 13 | [Nghiệm thu phần cứng, đo ppm, tài liệu, phát hành](phase-13-nghiem-thu-phat-hanh.md) | 12 | 01–12 | có | pending |

**Tổng:** 151 h (macOS no-go: ~143 h). Chưa tính thời gian chờ phần cứng, chờ Ký số merge, chờ duyệt.

**Song song (file riêng):**
- 02 ∥ 03.
- 04 ∥ 05 ∥ 06: mỗi phase sở hữu file riêng trong `SC/loi/`. `SC/loi.rs` (khai báo mod) do 01 tạo sẵn đủ dòng `mod`, kèm file stub.
- 11 ∥ 12 sau 09.

Còn lại tuần tự: 09 và 10 cùng sửa `SC/gui/man_quet.rs`. 07 là phase duy nhất sửa file đăng ký chung.

**Đường găng:** 02 → 04 → 09 → 10 → 13. Nếu 02 kết luận DS chỉ 32-bit: +6 h ở phase 04 cho bin `dema4_quet32` (i686).

**Cổng mỗi phase:**
- `cargo build --release` không thêm cảnh báo mới.
- `cargo test --release` xanh trên macOS.
- Phase có `#[cfg(windows)]` phải xanh CI Windows trước khi đóng.

## Luồng dữ liệu

```
Hồ sơ quét (cfg sc_ho_so) ─► CauHinhQuet {dpi, mau, mat, nghieng, tu_kho, trung_nap, jpeg_q}
App: license.quyet_dinh(ScanCanon) == Cho? (chỉ báo trước, chưa trừ lượt) ─► kiểm chỗ trống đĩa (≥ 2 GB)
ChayTienTrinh::moi(backend) ─► spawn con:
   Windows: dema4_saomai --quet-twain <json cấu hình>  (DSM → DS Canon, FILEXFER JFIF → thư mục lô)
   macOS:   scanimage -d <dev> --batch=<lô>/p%06d.jpg --batch-print --format=jpeg ...
con ─stdout JSON dòng─► {thiet_bi|trang{duong_dan,mat,dpi,rong,cao}|canh_bao{trung_nap}|loi{ma,chu}|xong}
   (SANE: dòng tên file từ --batch-print → đổi sang cùng SuKien)
luồng đọc ─► SuKienQuet::Trang ─► rayon: giải JPEG → thu nhỏ → tinh_chi_so → phan_loai (Trắng/Nghi/Nội dung)
         ─► ảnh nhỏ xám 165 px (RAM) + cập nhật lo.json (ghi an toàn) ─► Sender<SuKien> → UI (ctx.request_repaint)
UI: lưới trang + đếm + ppm trực tiếp; tab Tất cả / Nghi trắng (B/C, xác nhận)
Hủy: stdin "dung\n" → con dừng nạp; 10 s không dừng → kill. 60 s không có sự kiện lúc đang nạp → kill + báo treo.
Lưu: chia file theo hồ sơ ─► mỗi PDF: license.bat_dau(ScanCanon) ─► ghép JPEG nguyên khối (mupdf, không nén lại)
     ─► ghi_an_toan <thư mục đích>/<tiền tố>_<số>.pdf (không ghi đè) ─► license.ket_thuc(true)
     ─► Gần đây (scan_canon, thư mục đích) ─► xoá lô tạm
(tuỳ chọn) Bóc tách: app → Man::BocTach.nhan_tu_scan(thu_muc_dich, [pdf vừa ghi])
     → Bóc tách quét thư mục → nếu đã chọn loại + mô hình thì bat_dau(chỉ số các PDF đó) → chay_hang (Bóc tách tự trừ lượt của nó)
```

## Tiêu chí nghiệm thu (đo được)

- **ppm trên DR-G1130 thật, Windows 11, 300 dpi:** chạy 200 tờ A4 (giấy 80 g, có lẫn trang trắng). Mỗi cấu hình 3 lần:
  - Màu một mặt, Màu hai mặt, Xám hai mặt.
  - Ghi tờ / phút và ảnh / phút (tính từ lúc tờ đầu vào tới khi file cuối ghi xong), CPU, RAM tối đa.
  - **Đạt** khi DEMA4 ≥ 90 % thông lượng của CaptureOnTouch hoặc CapturePerfect (cùng dpi, màu, mặt, JPEG) đo trên cùng máy, và hàng đợi xử lý trang của app không tăng dần (app không phải nút nghẽn).
  - Số đo lưu ở `reports/`. Đo tương tự trên G1100 nếu có máy.
- **macOS (nếu go):** quét 100 tờ hai mặt 300 dpi Màu không lỗi; ppm ghi lại. Không có ngưỡng, vì đây là chức năng thử nghiệm. **No-go:** màn báo "Scan Canon chưa hỗ trợ trên macOS", nút Quét không có, test kittest xác nhận.
- **Duyệt trắng:** quét 50 tờ hai mặt, trong đó 20 mặt sau trắng và 3 trang chỉ có số trang hoặc dấu mờ:
  - Mọi mặt trắng hiện trong tab Nghi trắng. Không trang nào biến mất trước khi xác nhận (số ảnh nhận = số mặt quét).
  - Xác nhận B rồi Lưu: PDF có đúng (tổng − số B) trang.
  - Lưu khi còn Nghi chưa xác nhận: hiện hộp hỏi, không tự bỏ.
- **Bóc tách:** bật ô chuyển Bóc tách, lưu 3 PDF vào một thư mục đã có 5 PDF cũ. Nếu Bóc tách đã chọn loại + mô hình, chỉ 3 file mới chạy. Nếu chưa chọn, màn Bóc tách mở đúng thư mục và báo "Chọn loại tài liệu và mô hình rồi bấm Bắt đầu". Tắt ô thì ở lại Scan Canon.
- **Quota:** một phiên lưu ra 3 PDF thì sổ lượt tăng đúng 3 (`license_so_luot.json`). Quét rồi Bỏ lô thì không tăng. Hết lượt giữa chừng: các PDF đã ghi giữ nguyên, lô tạm vẫn còn, hiện hộp license. Test đơn vị và một lần thử với trạm thật.
- **Khôi phục:** kill app giữa lúc quét 100 tờ. Mở lại, D1 có "Lô chưa lưu". Mở lại lô, số trang khớp số file JPEG đã ghi xong.
- **Hủy và lỗi:** bấm Dừng thì máy ngừng nạp trong ≤ 5 s. Nạp chồng (2 tờ dính) thì quét dừng, báo "Nạp chồng", trang trước đó giữ nguyên, "Quét tiếp" nối vào cùng lô. Rút cáp USB giữa chừng thì báo lỗi trong ≤ 60 s, app không treo.
- **CI xanh:** job macOS và Windows. Bước "Test scan canon" (`cargo test --release -- chuc_nang::scan_canon`) khớp ≥ 1 test trên mỗi HĐH. Windows chạy thêm test TWAIN với DS mẫu (phase 12). `node --test apps-script/test/loi.test.js` xanh với mã `scan_canon`.
- **Trạm đã deploy** mã `scan_canon` trước khi phát hành app. Trạm hiện từ chối cả lô `ghi_lan` nếu gặp `cn` lạ (`apps-script/loi.js:139`).
- `grep -rniE "naps2|sane_|twain-dotnet" dema4_rs/src` không thấy code chép. Mọi tham chiếu chỉ nằm trong comment trích đặc tả.

## Tương thích ngược / rollback

- Code mới nằm trong `SC/`. Điểm đăng ký gói trong một commit của phase 07. Gỡ chức năng = revert commit đó, ô Trang chủ trở lại "đang phát triển".
- Trạm: thêm `scan_canon` vào `TEN_CN` là thay đổi cộng thêm. App cũ không bị ảnh hưởng.
- App cũ đọc `license_so_luot.json` có `cn: "scan_canon"`: giữ mục lạ (`chung/license.rs:203`). App cũ đọc cấu hình có `sc_*`: bỏ qua. Nhưng app cũ ghi lại cấu hình thì mất `sc_*` (chấp nhận, giống Ký số).
- `gan_day.json`: thêm chức năng `scan_canon`. App cũ bỏ qua mục không biết (kiểm ở phase 07).
- Thư mục lô tạm `scan_canon/` trong gốc dữ liệu: app cũ không đọc tới. "Dọn dữ liệu cũ" của tab Dữ liệu phải không xoá lô chưa lưu (phase 06).

## Quy ước

- **Không** ghi mã plan, số phase, nhãn audit vào code, comment, tên test, commit. Comment mô tả hành vi.
- Commit conventional, tiếng Việt, không nhắc AI.
- TDD: lõi thuần (giao thức, máy trạng thái TWAIN với DSM giả, tham số SANE, dò trắng, chia file, quota, lô tạm) viết test trước. UI dùng `egui_kittest`.
- Clean-room: chỉ đọc đặc tả TWAIN 2.x (twain.org), trang man `scanimage(1)` / `sane-canon_dr(5)`. Không mở mã nguồn NAPS2, twain-dotnet, VueScan. Hằng số TWAIN lấy từ bảng của đặc tả, ghi nguồn ở đầu `ffi.rs`.

## Rủi ro lớn (chi tiết ở từng phase)

| Rủi ro | Khả năng × Tác động | Giảm thiểu |
|---|---|---|
| DS Canon chỉ có bản 32-bit | Trung bình × Cao | Spike 02 kết luận sớm. Kiến trúc tiến trình con nên chỉ cần thêm bin i686 (+6 h) |
| Driver không chạy trên Windows 11 | Trung bình × Cao | Spike 02 trên PC Win 11 thật. No-go thì dừng plan, báo người dùng |
| DS không hỗ trợ FILEXFER / JFIF | Trung bình × Trung bình | Dự phòng NATIVE (DIB) và app nén JPEG song song. Đo ppm cả hai |
| SANE `canon_dr` không chạy trên Apple Silicon | Cao × Trung bình | Cổng spike 03. No-go thì "chưa hỗ trợ" |
| Quota theo PDF + `TOI_DA_OFFLINE = 2` (`chung/license.rs:97`): offline chỉ lưu được 2 PDF | Cao nếu phòng scan không có mạng × Trung bình | Không mất dữ liệu, vì lô tạm giữ tới khi có mạng. Đã chốt: giữ luật chung |
| Trạm chưa deploy `scan_canon` | Cao nếu quên × Cao | Bước bắt buộc trong phase 13; test Node |
| Ổ đĩa đầy giữa lô (A4 màu ~0,5–1,5 MB / trang) | Trung bình × Trung bình | Kiểm ≥ 2 GB trước khi quét. Ghi lỗi thì dừng nạp, giữ trang đã có |
| Hành vi DS khác đặc tả (ShowUI=false vẫn hiện hộp, mã lỗi nạp chồng riêng) | Cao × Thấp | Probe ở 02. Bảng ánh xạ mã lỗi kiểm trên máy thật ở 04 |

## Câu hỏi mở

Không còn. Đã chốt (29/11/2026): offline giữ luật chung `TOI_DA_OFFLINE = 2` cho Scan Canon, không nâng riêng; lô tạm giữ tới khi có mạng.
