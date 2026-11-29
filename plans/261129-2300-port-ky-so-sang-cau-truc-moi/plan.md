---
title: "Port Ký số từ nhánh dema4_kyso sang cấu trúc module mới (egui)"
description: "Port lõi ký PAdES B-T (PDF, CMS, TSA, xác minh) từ origin/dema4_kyso vào chuc_nang/ky_so; ký bằng USB token qua CNG/CAPI (Windows) và PKCS#11 (macOS); màn D1, lô ký, vị trí chữ ký, kiểm tra chữ ký, lưu PIN bằng kho bí mật của HĐH."
status: pending
priority: P2
effort: 139h
branch: main
tags: [ky-so, pades, cms, pkcs11, cng, egui, license]
created: 2026-11-29
---

# Port Ký số sang cấu trúc mới

**Đầu vào:** `plans/reports/nghien-cuu-261129-2245-tich-hop-ky-so-tu-nhanh-dema4-kyso-report.md` (bảng ánh xạ file mục 3; phương án A: port, không merge).
**Nguồn code:** `git show origin/dema4_kyso:kyso/<path>` (merge-base `f5bc540`). Không checkout vào cây chính; cần cây đọc thì `git worktree add --detach <scratchpad>/kyso origin/dema4_kyso`, xong thì `git worktree remove`.
**Bắt đầu khi:** `feat/man-dau-d1` (v2.9.0) đã merge vào `main` (cần `giao_dien/man_dau.rs`, `giao_dien/chan_trang.rs`, `man_dau::KY_SO`, `gan_day` 10 mục). Nhánh làm việc: `feat/ky-so` tạo từ `main` sau merge.
Viết tắt: `KS/` = `dema4_rs/src/chuc_nang/ky_so/`; `B:` = `origin/dema4_kyso:kyso/`.

## Quyết định

Người dùng chốt:
1. **Nguồn chứng thư:** USB token qua kho chứng thư Windows (`CurrentUser\My`, CNG `NCryptSignHash` / CAPI `CryptSignHashW`; bit4id, SafeNet), như nhánh. Không có nguồn file `.p12/.pfx` (khoá phần mềm chỉ có trong `#[cfg(test)]`).
2. **macOS cũng phải ký:** PKCS#11 (`cryptoki`) cho cùng token, sau trait chung. Windows giữ CNG/CAPI. Phase 02 là spike có tiêu chí go/no-go. No-go thì macOS chỉ kiểm tra chữ ký, màn Ký số báo rõ lý do. Bắt buộc kiểm bằng token thật trên macOS.
3. **Lưu PIN** như nhánh (TD-41), nhưng vào kho bí mật của HĐH: Windows DPAPI (`CryptProtectData`, phạm vi người dùng, entropy = thumbprint; port `pin_vault`), macOS Keychain (`security-framework`, đã có trong cây phụ thuộc). Có ô **"Nhớ mã PIN"** (mặc định tắt), nút **"Xoá PIN đã lưu"**. PIN không vào log, cấu hình, thông báo, phiên. PIN sai → tự xoá PIN đã lưu, không tự thử lại.
4. **Quota:** Ký số tính lượt như chức năng khác: lô có ≥ 1 file ra = 1 lượt, chung hạn mức.

Controller chốt (mặc định):
5. Cấu hình gộp vào `chung/cau_hinh.rs` (`.dema4_saomai.cfg`), khoá tiền tố `ky_so.`. Mẫu chữ ký (danh sách hồ sơ) lưu một khoá giá trị JSON (`ky_so.mau=`). Vị trí riêng từng file chỉ giữ trong bộ nhớ của thư mục đang mở (không ghi cấu hình).
6. Font chữ ký hiển thị: Times New Roman của hệ thống (Windows `%WINDIR%\Fonts\times.ttf`; macOS `/System/Library/Fonts/Supplemental/Times New Roman.ttf`). **Không nhúng font vào binary** (bản quyền Monotype). Thiếu font → báo lỗi trước khi chạy lô, không ký.
7. TSA mặc định `http://tsa.ca.gov.vn/` (Ban Cơ yếu), sửa được ở Cấu hình › Ký số.
8. PAdES **B-T**. B-LT (nhúng OCSP/CRL vào `/DSS`) ngoài phạm vi; vẫn port `ltv.rs` vì bộ xác minh đọc `/DSS` của file B-LT.
9. Báo cáo Kiểm tra chữ ký xuất **PDF** (dựng bằng `pdf-writer`, không WebView2).
10. **Bỏ hẳn** Telegram của nhánh (`smks-notify`, `smks-gateway`, `notify.rs`). Người dùng tự thu hồi Bot Token đã lộ (BotFather `/revoke`, phase 01).
11. Màn đầu dùng widget D1 (`man_dau::KY_SO`), tên "Ký số", màu nhấn mới `NHAN_KY_SO` (đỏ son `#be123c` / `#9f1239`, khác 5 màu hiện có). Tên biến thể nội bộ `Man::Ky`, `ChonChucNang::Ky` giữ nguyên.

Người dùng trả lời câu hỏi mở (2026-11-29):
17. **Phần cứng kiểm thử:** hiện chỉ có **token bit4id** (TokenME EVO v2) + máy Mac của người dùng. Spike 02 và nghiệm thu 13 chạy với bit4id trên Windows và macOS. SafeNet: code giữ đường CNG/CAPI như nhánh (Windows) và đường dẫn module (macOS), nhưng **chưa kiểm bằng token thật** — hoãn tới khi có token SafeNet; không chặn phát hành, ghi là giới hạn đã biết.
18. **Adobe:** tin Root G2 bằng cách **thêm tay vào Adobe Trusted Certificates**; tài liệu hướng dẫn có mục ngắn các bước (phase 13). Người nghiệm thu Adobe = **người dùng**.
19. **Phát hành v2.10.0.** Kiểm tra chữ ký (không ký) **không** tính lượt license.

Planner chốt (kỹ thuật):
12. Code lõi COPY giữ tên định danh tiếng Anh của nhánh (giảm diff, giữ test); tên file/module theo tiếng Việt (bảng ánh xạ). Code mới (gui, ghép nối, trait nguồn khoá) đặt tên tiếng Việt như main.
13. Giữ `lopdf 0.47` cho bộ đọc ghi nối bản (đã kiểm trên nhánh). Không viết lại bằng mupdf. mupdf chỉ dùng để render xem trước.
14. Giữ kiểu lỗi có mã (port `error.rs` rút gọn → `KS/loi/loi_ky.rs`), vì giao diện cần phân biệt PIN sai / token bị khoá / token rút ra. Ra tới `gui` thì đổi thành `String`.
15. Edition 2021 và `rust-version 1.89` của main giữ nguyên. Code port bỏ let-chain và API chỉ có ở edition 2024.
16. `#![deny(unsafe_code, clippy::unwrap_used, clippy::expect_used, clippy::panic)]` chỉ trong `KS`. `unsafe` chỉ trong file `ffi*.rs` có `// SAFETY:`.

## Các phase

| # | Phase | Giờ | Phụ thuộc | Trạng thái |
|---|---|---|---|---|
| 01 | [Nền: khung module, dependency, cfg-gating, CI, thu hồi token](phase-01-nen-va-khung-module.md) | 4 | D1 đã merge | code xong, chờ CI Windows + xác nhận thu hồi token |
| 02 | [Spike macOS PKCS#11 (go/no-go, bit4id)](phase-02-spike-macos-pkcs11.md) | 6 | 01 (+ token bit4id, Mac của người dùng) | pending |
| 03 | [Lõi PDF: ghi nối bản, khối chữ ký, quét / so revision](phase-03-loi-pdf.md) | 14 | 01 | xong trên macOS, chờ CI Windows |
| 04 | [Lõi mật mã chung: CMS, TSA, xác minh, CA ghim, trait khoá, ký một file](phase-04-loi-mat-ma-chung.md) | 16 | 03 | xong trên macOS, chờ CI Windows |
| 05 | [Ký trên Windows: kho chứng thư, CNG/CAPI, chuỗi CA](phase-05-ky-windows-cng-capi.md) | 10 | 04 | pending |
| 06 | [Ký trên macOS: PKCS#11 + chuỗi CA thuần Rust](phase-06-ky-macos-pkcs11.md) | 12 (no-go: 5) | 02, 04 | code xong, chờ kiểm token bit4id trên Mac |
| 07 | [Lưu PIN: DPAPI / Keychain](phase-07-luu-pin.md) | 5 | 05, 06 | xong trên macOS, chờ CI Windows (DPAPI) |
| 08 | [Cấu hình Ký số + bố trí chữ ký](phase-08-cau-hinh-va-bo-tri.md) | 8 | 03, 07 (nút Xoá PIN) | xong trên macOS, chờ CI Windows |
| 09 | [Lô ký nền + license / trạm](phase-09-lo-ky-va-license.md) | 14 | 03, 04, 05 hoặc 06, 07, 08 | xong trên macOS, chờ CI Windows + kiểm thiết bị thật |
| 10 | [Màn Ký số: D1, chọn chứng thư, hộp PIN, chạy lô](phase-10-man-ky-so.md) | 16 | 09 | xong trên macOS, chờ CI Windows + kiểm thiết bị thật |
| 11 | [Vị trí chữ ký: xem trước, kéo thả](phase-11-vi-tri-chu-ky.md) | 14 | 08, 10 | xong trên macOS (không có mã riêng Windows) |
| 12 | [Kiểm tra chữ ký (giao diện) + báo cáo PDF](phase-12-kiem-tra-chu-ky.md) | 10 | 04, 05, 06, 11 | xong trên macOS, chờ CI Windows + đối chiếu pyHanko |
| 13 | [Nghiệm thu: Adobe, pyHanko, token thật, CI, tài liệu, phát hành](phase-13-nghiem-thu-phat-hanh.md) | 10 | 01–12 | tự động + tài liệu xong; chờ kiểm thiết bị thật, phát hành do controller |

**Tổng:** 139 h (no-go macOS: ~132 h). Chưa gồm thời gian chờ token, Adobe, duyệt.

**Song song được (file riêng, xem "File" từng phase):** 02 ∥ 03; 02 ∥ 04; 05 ∥ 06. Còn lại tuần tự (07 cần 05 + 06; 08 cần 07). `Cargo.toml` và khai báo `mod` cấp trên chỉ phase 01 sửa (tạo sẵn file stub có chữ ký hàm), nên phase song song không chạm chung file (ngoại lệ: 06 no-go gỡ dòng `cryptoki`). 10, 11, 12 cùng sửa `KS/gui/man_ky.rs` nên tuần tự.

Đường găng: 01 → 03 → 04 → 05/06 → 07 → 08 → 09 → 10 → 11 → 12 → 13. Spike 02 phải xong trước khi bắt đầu 06; thiếu token thì 06 lùi, 05 → 07 vẫn chạy (07 phần macOS làm sau).
**Cổng mỗi phase:** `cargo build --release` sạch cảnh báo mới; `cargo test --release` xanh trên macOS; phase có code `#[cfg(windows)]` phải xanh CI Windows trước khi đóng.

## Luồng dữ liệu (ký)

```
Thư mục nguồn ─► lo::liet_ke_pdf (bỏ *_DaKySo, tên đã ký cũ) ─► [FileItem]
NguonKhoa::liet_ke() ─► [CertEntry] ─► lọc tin_cay (Root G1/G2 ghim) ─► người dùng chọn
PIN: KhoPin::doc(thumbprint) | hộp PIN egui | (Windows) hộp PIN của middleware
NguonKhoa::mo(thumbprint, pin?) ─► Box<dyn SigningKey> ─► kiem_tra_truoc (ký thử 32 byte)
license.bat_dau(KySo) ─► LanChay
viec_nen: mỗi file ─► doc (lopdf) ─► bo_tri (stamp_plan) ─► khoi_chu_ky (font subset + ảnh)
   ─► ghi_noi_ban (placeholder /Contents, ByteRange) ─► SHA-256 ─► cms SignedAttrs
   ─► SigningKey::sign_digest (Mutex: token 1 lệnh / lúc) ─► tsa (HTTP RFC 3161) ─► nhúng CMS
   ─► ghi_atomic `<nguồn>_DaKySo/<đường dẫn con>` ─► tự xác minh ─► SuKien → gui
Kết thúc ─► license.ket_thuc(lan, ok > 0) ─► thong_ke_ky_so ─► Gần đây (ky_so)
```
Không bao giờ ghi file đã ký qua `chung/pdf/cat.rs` (`save_with_options` viết lại cả file, phá chữ ký). Không ghi đè file gốc.

## Tiêu chí nghiệm thu (đo được)

- File ký bằng token thật bit4id TokenME EVO v2 trên Windows: **Adobe Acrobat Reader** (bản mới nhất, Windows) báo "Signature is valid" sau khi thêm tay Root G2 Ban Cơ yếu vào Trusted Certificates; người dùng nghiệm thu; có dấu thời gian TSA; ảnh chụp lưu vào `reports/`. Cùng file qua pyHanko (`tools/pyhanko_validate.py`): hợp lệ, có timestamp. Sửa 1 byte trong vùng ByteRange → cả Adobe và bộ xác minh của app báo hỏng.
- macOS (nếu go): như trên với file ký trên macOS arm64, kiểm Adobe trên macOS và Windows. Nếu no-go: màn Ký số trên macOS báo "Ký số trên macOS chưa hỗ trợ token này; vẫn kiểm tra chữ ký được", Kiểm tra chữ ký chạy đủ.
- Lô 50 file (có thư mục con): ra `<nguồn>_DaKySo` giữ cấu trúc; file gốc không đổi (so SHA-256 trước / sau); 1 lượt license; rút token giữa lô → lô dừng, báo lỗi trong ≤ 10 s, app không treo.
- PIN: bật "Nhớ mã PIN" → lần ký sau không hỏi; "Xoá PIN đã lưu" → hỏi lại; PIN sai → PIN đã lưu bị xoá; `grep` PIN mẫu trong log, `.dema4_saomai.cfg`, `gan_day.json`, file phiên: không thấy.
- Test: ~104 test lõi của nhánh trong phạm vi được port và xanh (danh sách theo phase); test mới cho trait, PIN, cấu hình, license, gui (kittest).
- CI: job macOS và Windows xanh; bước "Test ký số" (`cargo test --release -- chuc_nang::ky_so`) khớp ≥ 1 test trên mỗi HĐH; macOS không link `windows` crate, Windows không link `cryptoki`.
- `node --test apps-script/test/loi.test.js` xanh với mã `ky_so`; trạm đã deploy trước khi phát hành app.
- Phiên bản v2.10.0 ở `Cargo.toml`, Thông tin, hướng dẫn.
- Kiểm tra chữ ký không làm đổi số lượt license (test).
- Giới hạn đã biết ghi trong ghi chú phát hành: SafeNet chưa kiểm bằng token thật.

## Tương thích ngược / phát hành

- Mọi code mới nằm trong `KS/`; điểm đăng ký ít (xem phase 10). Gỡ = revert commit ghép nối, màn D1 "đang phát triển" quay lại.
- Trạm license: thêm `ky_so` vào `TEN_CN` và `thong_ke_ky_so` là thay đổi cộng thêm. **Phải deploy trạm trước khi phát hành app**: trạm hiện trả `loi: 'lan'` cho cả lô `ghi_lan` nếu có một `cn` lạ (`apps-script/loi.js:139`), làm các lần chạy chức năng khác cũng không được xác nhận.
- App cũ đọc `license_so_luot.json` có `cn: "ky_so"`: giữ nguyên mục lạ (`chung/license.rs:203`). App cũ đọc cấu hình có `ky_so.*`: bỏ qua khoá lạ (`chung/cau_hinh.rs:435` vòng `match k`); nhưng app cũ ghi lại cấu hình sẽ mất `ky_so.*` (chấp nhận).
- `gan_day.json`: thêm chức năng `ky_so`, `TOI_DA_LUU` 50 → 60 (6 chức năng × 10).

## Quy ước

- **Không** ghi mã plan / số phase / TD-xx / nhãn audit vào code, comment, tên test, commit. Comment mô tả hành vi. Khi port, xoá các tham chiếu "kế hoạch 6.2", "TD-41", "spike S6"… trong doc comment của nhánh.
- Commit conventional, tiếng Việt, không nhắc AI. Không commit token, PIN, khoá riêng, chứng thư cá nhân.
- TDD: lõi thuần viết / port test trước rồi mới code. UI dùng `egui_kittest`.
- Không copy giá trị bí mật nào từ nhánh (đặc biệt `docs/PROJECT_STATUS.md`).

## Rủi ro lớn (chi tiết ở từng phase)

| Rủi ro | Khả năng × Tác động | Giảm thiểu |
|---|---|---|
| Driver token macOS không có / chỉ x86_64 (app arm64 không nạp được) | Cao × Cao | Spike 02 trước; no-go → verify-only |
| Adobe không nhận chữ ký (M0 của nhánh chưa đạt) | Trung bình × Cao | Kiểm Adobe ngay sau phase 05 bằng token bit4id, không đợi 13; người dùng nghiệm thu |
| Trạm license từ chối `ky_so` | Cao nếu quên × Cao | Deploy trạm trước; test Node |
| Crate RC (`cms`, `x509-tsp`, `x509-ocsp`) đổi API | Trung bình × Trung bình | Ghim `=` phiên bản trong `Cargo.toml` |
| Treo khi rút token giữa lô | Trung bình × Cao | Hết thời gian chờ + theo dõi token; test token thật |
| SafeNet chưa kiểm bằng token thật | Trung bình × Trung bình | Giữ code đường CNG/CAPI + module macOS của nhánh; giới hạn đã biết; kiểm khi có token |
| Lưu PIN: lộ PIN nếu máy bị chiếm tài khoản | Thấp × Cao | Opt-in, kho HĐH, gắn thumbprint, xoá khi sai; ghi trong hướng dẫn |

## Câu hỏi mở

Không còn (đã trả lời, xem quyết định 17–19).
