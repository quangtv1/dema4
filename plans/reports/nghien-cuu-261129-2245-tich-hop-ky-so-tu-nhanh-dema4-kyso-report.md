# Tích hợp Ký số từ nhánh `origin/dema4_kyso` vào main

**Ngày:** 2026-11-29 · **Chế độ:** chỉ đọc (không sửa code, nhánh, worktree; không push)
**Quyết định của người dùng:** PORT tính năng Ký số sang cấu trúc module mới của main (phương án A). Không merge nhánh.

## 1. Nhánh kyso có gì

**Bản chất:** không phải module egui. Đây là sản phẩm riêng "Sao Mai Ký số 1.5.0" (Rust + Tauri 2 + Angular 21), viết lại từ bản .NET 1.4.0 (`KE_HOACH_SAO_MAI_KY_SO_RUST.md`, `docs/MIGRATION_MAP.md`). Nằm trong thư mục `kyso/` của nhánh.

**Commit:**
- `1c7849e update kyso`: chuyển cây cũ `dema4_rs/` thành `dema4/dema4_rs/` (rename, nội dung giữ nguyên tại f5bc540) và thêm toàn bộ `kyso/` (~860 file, ~92k dòng).
- `c59a758 update`: 27 file trong `kyso/` (sign job +636 dòng, màn Ký số, IPC, test .mjs, docs).

**Quy mô (dòng code, không tính test UI):**

| Khối | Đường dẫn | Dòng |
|---|---|---|
| Lõi mật mã | `kyso/crates/smks-crypto/src/` | ~4.5k |
| Lõi PDF | `kyso/crates/smks-pdf/src/` | ~3.5k |
| Ký / lô ký / xác minh | `kyso/crates/smks-sign/src/` | ~4.5k (job.rs 2.677, verify.rs 1.314) |
| Hằng số, cấu hình, vị trí chữ ký | `kyso/crates/smks-core/src/` | ~2.4k |
| Vỏ Tauri + command | `kyso/app/src-tauri/src/commands/` | ~2.6k (sign.rs 813) |
| UI Angular | `kyso/app/ui/src/app/` | 30 file .ts (ky-so.store 1.568, vi-tri.store 679, kiem-tra 216+232) |
| Test | `#[test]` trong crate | 187 |

**Crate ngoài phạm vi ký số (không port):** `smks-merge` (Tạo văn bản, Word COM), `smks-notify` và `smks-gateway` (Telegram), `smks-cli` (công cụ dòng lệnh kiểm thử).

**Dependency chính (`Cargo.toml`):**
- Mật mã/ASN.1: `cms 0.3.0-rc.2`, `der 0.8`, `x509-cert 0.3`, `x509-tsp 0.2.0-rc.0`, `x509-ocsp 0.3.0-rc.1`, `p256/p384 0.14`, `rsa 0.10`, `ecdsa 0.17`, `spki 0.8`, `sha1 0.11`, `sha2 0.11`, `zeroize 1`, `ureq 3` (không TLS).
- PDF: `lopdf 0.47`, `pdf-writer 0.15`, `subsetter 0.2`, `ttf-parser 0.25`, `image 0.25`, `miniz_oxide 0.8`.
- Windows: `windows 0.62` (`Win32_Security_Cryptography`, `Win32_Foundation`, `Win32_Storage_FileSystem`, `Win32_UI_Shell`), `windows-registry 0.6`, `webview2-com 0.39` (chỉ để in báo cáo PDF, bỏ khi port).
- Vỏ: `tauri 2`, `tauri-plugin-dialog`, `tauri-plugin-single-instance`.
- Native: không có thư viện C ngoài. Phụ thuộc vào CAPI/CNG của Windows, middleware token trên máy người dùng (bit4id Universal MW 1.4.10, SafeNet), và Microsoft Word (chỉ cho Tạo văn bản).

**Chứng thư và tin cậy:**
- 5 chứng thư CA Ban Cơ yếu nhúng trong binary (`kyso/certs/`), ghim SHA-256 (`smks-crypto/src/trust.rs`). Chỉ tin Root G1/G2 (TD-57, TD-58).
- TSA: `http://tsa.ca.gov.vn/` (`tsa.rs`). URL công khai, không phải bí mật.
- Không có khoá ký phần mềm trong bản phát hành. Khoá đọc từ PKCS#8 chỉ bật bằng feature `dev-keys` (test/CI).

**Đã chạy được thật hay chưa (theo `docs/PROJECT_STATUS.md`, cập nhật 23/11):**
- Đã ký thật bằng token bit4id TokenME EVO v2 qua `smks-cli` (#71) và qua app (#72). PDF về Root G2, pyHanko 10/10.
- Đã xong: Telegram gửi thật; ký dài hạn B-LT (TD-58); kiểm tra chữ ký theo NĐ 68/2024 (TD-57); lô ký, ký nháy / ký chính, kéo thả vị trí.
- **Chưa xong:**
  - Mốc M0 (Adobe báo hợp lệ) chưa đạt. Risk R2 ghi "chưa kiểm bằng Adobe".
  - Spike S2b (Adobe, Foxit) và S6 (PIN qua API) chờ.
  - Lỗi mở #72: rút token giữa lô làm app treo tới khi cắm lại (TD-62 đã đổi hành vi, mới kiểm bằng giả lập, chưa token thật).
  - `.github/workflows/ci.yml` được ghi là "chưa chạy trên runner" (B-04), và không có trên nhánh.
- Kết luận: lõi ký chạy được trên Windows với token thật, nhưng chưa nghiệm thu và chưa qua Adobe.

**Bí mật (chỉ ghi nhận sự có mặt, không in giá trị):**
- Không có file khoá (`*.pfx`, `*.p12`, `*.key`, PEM private), `.env`, PIN trong cây tracked. Quét regex khoá riêng và mẫu Bot Token trên toàn bộ file text: không khớp.
- `kyso/mau-tao-van-ban.rar` (35 MB, 226 mục): liệt kê tên mục, không có file khoá hay cấu hình.
- `kyso/installer/gateway.env.example` và `notify.*.example.json`: mẫu, chỉ có tên khoá. `.gitignore` chặn `notify.json`, `gateway.env`.
- **Rủi ro cần người phụ trách xử lý:** `PROJECT_STATUS.md` ghi Bot Token đã bị dán vào hội thoại ngày 24/11 và "lấy lại được từ exe" (TD-59 nhúng token vào exe). Coi token đó đã lộ: `/revoke` ở BotFather rồi cấp mới. Tài liệu cũng mâu thuẫn: mục Telegram ghi "Bot Token không nằm trong EXE", TD-59 ghi ngược lại.

## 2. Cách ký PDF

- **Chuẩn:** PAdES B-T (CMS/PKCS#7 SignedData, `signingCertificateV2`, không `signing-time`, có dấu thời gian RFC 3161). ADR 0006. Bộ xác minh vẫn đọc `signing-time` và xử lý `TimeMismatch`.
- **Dài hạn:** B-LT khi có mạng, nhúng OCSP/CRL vào `/DSS` (`ltv.rs`, TD-58).
- **Ghi file:** ghi nối bản (incremental update, `smks-pdf/src/incremental.rs`, 3 kiểu xref). Không ghi đè file gốc (ADR 0003). Kết quả vào `<thư mục>_DaKySo` giữ cấu trúc (TD-50, TD-61).
- **Chữ ký hiển thị:** appearance do `smks-pdf/src/appearance.rs` tạo (font nhúng subset, khối ảnh + thông tin, 4 kiểu bố cục, kéo thả khung, nhiều khung nhiều trang). Font Georgia thiếu glyph tiếng Việt (S3, R25), fallback Times New Roman (TD-33).
- **Nguồn chứng thư:** Windows `CurrentUser\My` (CertOpenStore), khoá qua CNG `NCryptSignHash` hoặc CAPI `CryptSignHashW`. Token được tiếp cận qua CSP/minidriver của middleware. **Không dùng PKCS#11**.
- **Không hỗ trợ:** file `.p12/.pfx` (chỉ dev), chứng thư CA công cộng (chỉ tin Ban Cơ yếu), macOS, Linux.
- **Xác minh:** `smks-sign/src/verify.rs` (7 mức của bản cũ), pyHanko làm đối chiếu (`kyso/tools/pyhanko_validate.py`, `docs/implementation/evidence/ky-so/`).
- **Mẫu bằng chứng:** `kyso/docs/spikes/evidence/S2/word.signed2.pdf`, `xrefstream.signed2.pdf`, `pyhanko-validate*.txt`.

**Nền tảng:** `KE_HOACH_SAO_MAI_KY_SO_RUST.md` dòng 66: "Bản này chỉ hỗ trợ Windows 10/11 x64, vì phụ thuộc Windows Cert Store, CNG/CAPI và Word COM". Không có đường macOS. Main ship macOS arm64 và Windows x64 (`.github/workflows/build.yml`). Phần Windows phải `#[cfg(windows)]`, macOS dùng stub báo "chỉ hỗ trợ Windows". Nếu cần ký trên macOS, phải làm thêm PKCS#11 (chưa có bằng chứng bit4id/SafeNet hoạt động trên macOS, chưa kiểm).

**CI:** main build hai job. macOS không được vỡ: crate Windows-only không được kéo vào link macOS. Windows: `windows 0.62` và `windows-sys 0.61` cùng tồn tại (khác phiên bản, cần kiểm `cargo tree -d`). Test filter trong CI (`cargo test --release -- tach_van_ban chung::kho ...`) phải thêm `chuc_nang::ky_so` nếu muốn có test ký số chạy trên CI, và filter phải khớp ít nhất một test (main có kiểm trường hợp rỗng).

## 3. Ánh xạ sang cấu trúc main

**Cấu trúc main hiện tại:**
- `src/chuc_nang.rs` khai báo `boc_tach, cau_hinh, dem_a4, muc_luc, tach_van_ban, xoa_ghim`. Mỗi chức năng là `<ten>.rs` + `<ten>/loi.rs` (xử lý, không egui) + `<ten>/gui.rs` (màn).
- `src/app/mod.rs` enum `Man` có `Ky` (dòng 49), render placeholder `giao_dien::gioi_thieu::KY` (dòng 524–530) với `dang_phat_trien: true` (`giao_dien/gioi_thieu.rs:86`).
- `src/app/trang_chu.rs:75`: ô "Ký văn bản" đang phát triển. `src/app/menu.rs:187`: mục menu Chức năng.
- Kế hoạch D1 (`plans/261129-2135-man-dau-d1-va-trang-chu/plan.md`, branch `feat/man-dau-d1`, chưa chạy): đổi "Ký văn bản" → "Ký số", màn đầu D1 cho ba màn đang phát triển (Đổi tên, Ký số, AIP). Phase 5. Plan ghi tên hiển thị đã chốt; không đổi `Man::Ky` thành tên mới trong code bắt buộc.
- Dùng chung có sẵn: `chung/pdf/render.rs` (mupdf, render trang), `chung/pdf/cache_trang.rs` (cache ảnh trang, thay thumbnail), `giao_dien/gan_day.rs` + `lich_su_mo.rs` (Gần đây), `giao_dien/widget.rs`, `khung_hop.rs`, `hop_license.rs`, `chung/cau_hinh.rs` (`.dema4_saomai.cfg` dạng khoá=giá trị), `chuc_nang/cau_hinh/gui/hop_cau_hinh.rs` (tab cấu hình theo chức năng), `app/phien.rs` (xuất/nhập phiên, hiện chỉ cho Tách/Xóa ghim), `app/viec_nen.rs` (job nền), `chung/license*` (quota lượt chạy theo chức năng).
- Đường dẫn chung: `chung/pdf/cat.rs` (`save_with_options`) ghi lại cả file bằng mupdf. **Không được đưa file đã ký qua đường này**, vì sẽ phá chữ ký. Ghi đè bằng code ký riêng.
- Cảnh báo về Telegram: main đã có `chung/tram.rs` + `chung/telegram.rs` theo nguyên tắc "app không giữ token". Không port `smks-notify`/`smks-gateway` (trái nguyên tắc này, xem mục 1).

**Lý do ADR 0001 chọn Tauri thay egui không còn hoàn toàn đúng với main.** ADR nói egui "khó giống prototype, phải tự làm xem trước PDF". Main đã có egui + mupdf render + cache trang + widget kéo thả (xóa ghim). Port UI sang egui là rẻ hơn đánh giá gốc. Đây là lý do chính cho việc viết lại UI thay vì giữ Angular.

**Bảng ánh xạ file (cũ trên nhánh → mới trên main).** Ký hiệu: COPY = copy gần như nguyên (đổi import, edition); ADAPT = sửa vừa (bỏ serde/IPC/Tauri, đổi kiểu lỗi sang `Result<_, String>` như `chung/pdf/cat.rs`); REWRITE = viết lại theo egui/luồng nền của main; SKIP = không port.

Thư mục gốc đích: `dema4_rs/src/chuc_nang/ky_so/` (viết tắt `KS/`).

| Nhánh (dưới `kyso/`) | Đích trên main | Cách |
|---|---|---|
| `crates/smks-pdf/src/incremental.rs` (867) | `KS/loi/pdf/ghi_noi_ban.rs` | COPY |
| `crates/smks-pdf/src/appearance.rs` (1020) | `KS/loi/pdf/khoi_chu_ky.rs` | ADAPT (font: dùng `chung/` đã có hoặc giữ subsetter) |
| `crates/smks-pdf/src/reader.rs` (288), `object.rs` (148) | `KS/loi/pdf/doc.rs` | COPY/ADAPT (xem cảnh báo lopdf bên dưới) |
| `crates/smks-pdf/src/revdiff.rs` (570) | `KS/loi/pdf/doi_ban.rs` | COPY (phục vụ xác minh nhiều revision) |
| `crates/smks-pdf/src/sigscan.rs` (303) | `KS/loi/pdf/quet_chu_ky.rs` | COPY |
| `crates/smks-pdf/src/geometry.rs` (341) | `KS/loi/pdf/hinh_hoc.rs` | ADAPT (so với `chung/pdf/dem.rs` khổ giấy để tránh trùng) |
| `crates/smks-crypto/src/cms.rs` (210) | `KS/loi/mat_ma/cms.rs` | COPY |
| `crates/smks-crypto/src/tsa.rs` (335) | `KS/loi/mat_ma/tsa.rs` | COPY (ureq đã có) |
| `crates/smks-crypto/src/verify.rs` (613) | `KS/loi/mat_ma/xac_minh.rs` | COPY |
| `crates/smks-crypto/src/cert.rs` (251) | `KS/loi/mat_ma/chung_thu.rs` | COPY |
| `crates/smks-crypto/src/key.rs` (232) | `KS/loi/mat_ma/khoa.rs` | ADAPT: giữ trait `SigningKey`; bỏ `SoftwareKey` ngoài `#[cfg(test)]` |
| `crates/smks-crypto/src/trust.rs` (317) + `kyso/certs/*.crt` | `KS/loi/mat_ma/tin_cay.rs` + `assets/ky_so/ca/*.crt` | COPY; ghi NOTICE nguồn |
| `crates/smks-crypto/src/chain.rs` (248) + `chain/ffi.rs` (192) | `KS/loi/mat_ma/chuoi_ca_win.rs` | COPY, `#[cfg(windows)]` |
| `crates/smks-crypto/src/store.rs` (523) + `store/ffi.rs` (659) | `KS/loi/mat_ma/kho_win.rs` + `kho_win/ffi.rs` | COPY, `#[cfg(windows)]`; `unsafe` chỉ trong `ffi` |
| `crates/smks-crypto/src/pin_vault.rs` (123) + `ffi.rs` (70) | Không port ở giai đoạn 1 | SKIP (xem câu hỏi mở 2) |
| `crates/smks-crypto/src/ltv.rs` (564) | Giai đoạn sau | SKIP tạm (YAGNI, chỉ cần khi yêu cầu B-LT) |
| `crates/smks-crypto/src/testpki.rs` (165) | `KS/loi/mat_ma/thu_pki.rs` (`#[cfg(test)]`) | COPY |
| `crates/smks-sign/src/sign.rs` (118) | `KS/loi/ky.rs` | ADAPT |
| `crates/smks-sign/src/job.rs` (2677) | `KS/loi/lo.rs` + `KS/loi/lo/*.rs` | REWRITE logic lô theo `viec_nen.rs`; tách theo: chạy song song, theo dõi token, tạm dừng / tiếp tục, dừng, thư mục song song |
| `crates/smks-sign/src/verify.rs` (1314) | `KS/loi/kiem_tra.rs` | ADAPT (bỏ phần ghép IPC) |
| `crates/smks-sign/src/ffi.rs` (69) | `KS/loi/mat_ma/ffi_win.rs` | ADAPT |
| `crates/smks-core/src/consts.rs` (260) | `KS/loi/hang_so.rs` | COPY phần OID và hằng số ký (bỏ mã lỗi không dùng) |
| `crates/smks-core/src/error.rs` (222) | Không port bảng mã | SKIP; dùng `String` lỗi như main (YAGNI) |
| `crates/smks-core/src/stamp_plan.rs` (647) | `KS/loi/vi_tri.rs` | COPY (lõi thuần, test được) |
| `crates/smks-core/src/config.rs` (1226) | `KS/loi/cau_hinh.rs` | REWRITE: giữ mặc định và làm sạch giá trị; bỏ JSON, bỏ nâng cấp version; lưu vào `.dema4_saomai.cfg` (cần quyết định, câu hỏi mở 4) |
| `app/src-tauri/src/commands/sign.rs` (813) | `KS/gui/*` + `KS/loi/lo.rs` | REWRITE: không có IPC, gọi thẳng lõi |
| `app/src-tauri/src/commands/driver.rs` (203) | `KS/gui/driver.rs` | REWRITE: kiểm driver token (registry) |
| `app/src-tauri/src/commands/config.rs` (159) | Gộp vào `KS/loi/cau_hinh.rs` | REWRITE |
| `app/src-tauri/src/commands/report.rs` (126) | `KS/loi/bao_cao.rs` (giai đoạn 5) | REWRITE: bỏ WebView2 PrintToPdf, dựng PDF bằng `pdf-writer` hoặc xuất txt (câu hỏi mở 6) |
| `app/src-tauri/src/commands/pin.rs` (115) | Không port giai đoạn 1 | SKIP |
| `app/src-tauri/src/commands/merge.rs` (376), `notify.rs` (549), `app.rs`, `logging.rs` | Không port | SKIP (ngoài phạm vi) |
| `app/ui/src/app/ky-so/ky-so.store.ts` (1568) + `ky-so.component.ts` (467) + `page-thumbs.component.ts` (111) | `KS/gui/man_ky.rs`, `KS/gui/anh_trang.rs` | REWRITE theo màn D1 của main (`gui` đọc trạng thái, không copy store) |
| `app/ui/src/app/vi-tri/` (store 679, component 482) | `KS/gui/vi_tri.rs` | REWRITE: kéo khung, kéo góc đổi cỡ, nhiều khung nhiều trang; tham khảo `chuc_nang/xoa_ghim/gui` cho kéo thả |
| `app/ui/src/app/kiem-tra/` (store 216, component 232) | `KS/gui/kiem_tra.rs` | REWRITE |
| `app/ui/src/app/shell/config-dialog.component.ts` (480) | `chuc_nang/cau_hinh/gui/hop_cau_hinh/than_ky_so.rs` | REWRITE: thêm tab "Ký số" vào `TabCauHinh` |
| `app/ui/src/app/shell/help-content.ts` (349) | `giao_dien/gioi_thieu.rs` (KY) + `app/tro_giup.rs` | REWRITE nội dung (không copy văn bản cũ nguyên văn) |
| `app/ui/src/app/core/ipc.service.ts` (850), `app.ts`, `menubar`, `shell-dialogs`, `notify-dialogs`, `home/` | Không port | SKIP (Tauri/Angular) |
| `app/ui/src/styles/*.css`, `shared/icons.ts` | Không port | SKIP (dùng `chu_de.rs`, `icon_svg.rs`) |
| `app/tests/ks-*.mjs` (kịch bản UI) | `KS/gui/tests.rs` (egui_kittest) | REWRITE theo mẫu `app/tests/chup.rs` của main |
| `tools/pyhanko_validate.py` | `tools/` của main (hoặc `scripts/`) | COPY, chỉ dùng cho kiểm thử thủ công qua `~/.claude/skills/.venv/bin/python3` |
| `docs/spikes/evidence/S2/*.pdf` | `KS/tests/fixtures/` | COPY (file mẫu đã ký, không có khoá) |
| `certs/*.crt` | `assets/ky_so/ca/` | COPY |

**Điểm đăng ký trên main (sửa tối thiểu):**
- `src/chuc_nang.rs`: thêm `pub(crate) mod ky_so;`.
- `src/chuc_nang/ky_so.rs`: `pub(crate) mod loi; pub(crate) mod gui;` (đúng mẫu `xoa_ghim.rs`).
- `src/app/mod.rs`: `Man::Ky` thay nhánh placeholder (dòng 524–530) bằng `ky_so::gui` trên D1; `ten_ngan` giữ "Ký số".
- `src/app/menu.rs:187`, `src/app/trang_chu.rs:75`: `dang_phat_trien: false` khi xong.
- `src/giao_dien/gioi_thieu.rs:86`: cập nhật `KY` (bỏ `dang_phat_trien`) hoặc để D1 giữ thông tin.
- `src/chung/cau_hinh.rs`: khoá mới (nếu chọn `.dema4_saomai.cfg`), tiền tố `ky_so.`.
- `src/chung/license*`: đăng ký chức năng Ký số vào quota nếu chính sách yêu cầu (câu hỏi mở 5).
- `src/giao_dien/gan_day.rs`: `Gần đây` cho Ký số (dùng chung `lich_su_mo`).

**Dependency cần thêm vào `dema4_rs/Cargo.toml`:**
- Chung (mọi nền tảng): `cms = "0.3.0-rc.2"`, `der = "0.8"`, `x509-cert = "0.3"` (std), `x509-tsp = "0.2.0-rc.0"`, `spki = "0.8"`, `p256 = "0.14"`, `p384 = "0.14"`, `ecdsa = "0.17"`, `sha1 = "0.11"`, `zeroize = "1"`, `pdf-writer = "0.15"`, `subsetter = "0.2"`, `ttf-parser = "0.25"`, `miniz_oxide = "0.8"`.
- Chung, cần đồng bộ phiên bản: `rsa` (main đang 0.9, kyso 0.10), `sha2` (main 0.10.9, kyso 0.11). Chọn một phiên bản cho cả workspace hoặc chấp nhận hai bản song song (tốn thời gian biên dịch, `cargo tree -d` xác nhận).
- Chỉ Windows: `[target.'cfg(windows)'.dependencies] windows = { version = "0.62", features = ["Win32_Foundation","Win32_Security_Cryptography","Win32_Storage_FileSystem","Win32_UI_Shell"] }`. Main đang có `windows-sys 0.61`; không thay thế, hai bản song song.
- Không thêm: `tauri*`, `webview2-com`, `windows-registry` (dùng `windows-sys` có sẵn cho registry driver), `image` (main đã có decode ảnh qua mupdf/`eframe` nếu đủ; kiểm khi làm), `lopdf`.
- **Cảnh báo `lopdf`:** `smks-pdf` dùng `lopdf 0.47` để đọc. Main đã có mupdf. Ưu tiên đọc bằng mupdf (`chung/pdf`) và chỉ dùng parser riêng cho đường ghi nối bản (`incremental.rs`). Nếu buộc phải thêm `lopdf`, đánh giá lại R4 (`lopdf` không đọc được PDF lạ).
- Toolchain: nhánh ghim `rust 1.100.0`, edition 2024. Main: edition 2021, `rust-version 1.89`. Không nâng edition toàn bộ main; module ký số dùng code tương thích 2021 (kiểm let-chain và một số API 2024).
- Lint: nhánh cấm `unwrap/expect/panic` trong code sản phẩm. Main chưa có lint này. Áp dụng ở module `ky_so` qua `#![deny(...)]` trong `ky_so.rs` (không đổi toàn bộ main).
- Nguyên tắc `unsafe`: chỉ trong `ffi` có `// SAFETY:`. Giữ nguyên.

**Hai thư mục đích tách nhỏ theo `loi`/`gui`:** `loi/` không dùng egui (test được bằng `cargo test`); `gui/` dùng egui. Đúng mẫu main.

## 4. Phương án tích hợp (đã chọn: A, port)

**A. Port có chọn lọc sang main (chọn).**
- Ưu: không đụng cây `dema4_rs/` của main. Không kéo Tauri/Angular/Node vào main. Lõi (pdf, mật mã, xác minh) giữ được nguyên giá trị đã kiểm (pyHanko, token thật). UI theo đúng D1, chung widget, chung cấu hình, chung Gần đây.
- Nhược: viết lại UI (khoảng 3.400 dòng TS/store). Phải kiểm lại mọi hành vi đã kiểm trên nhánh (TEST_REPORT #63–81 làm chuẩn). Rủi ro cao nhất nằm ở `job.rs` (luồng ký nền, token, dừng).
- Rủi ro chính: hồi quy hành vi lô ký khi viết lại; lệch edition/phiên bản crate; macOS build.

**B. Merge hoặc rebase nhánh vào main (loại).**
- `git merge-tree --write-tree main origin/dema4_kyso` (chỉ đọc, merge-base f5bc540): **373 đường dẫn xung đột**. Gồm 276 dưới `dema4/dema4_rs/`, 71 dưới `dema4_rs/src/` (rename/modify), 15 dưới `dema4/plans/`, 11 dưới `dema4/docs/`.
- Nguyên nhân: nhánh đổi layout (`dema4_rs/` → `dema4/dema4_rs/`) trong khi main có 188 commit và 291 file đổi trong `dema4_rs/`. Phải giải tay từng file, dễ mất thay đổi của main.
- `.github/workflows/build.yml` khác main (`working-directory` và bước test). Mất test filter mới của main nếu chọn bản nhánh.
- Kéo cả Tauri/Angular/Node/`installer/`/`spikes/` vào repo sản phẩm, trái ADR 0001 nếu main không dùng Tauri.
- Kết luận: loại.

**Ngoài ra (B2, không chọn):** copy riêng thư mục `kyso/` vào repo như sản phẩm song song. Không xung đột, nhưng là hai sản phẩm, hai CI, hai lint. Chỉ hợp lý nếu sản phẩm Tauri là sản phẩm chính.

## 5. Kế hoạch theo phase (để planner chuyển thành phase files)

Ước lượng giờ là thô (một người, quen Rust, chưa làm lại test). Planner cần làm lại khi chốt câu hỏi mở. Thứ tự: sau phase 1–4 của D1 (để có widget màn đầu và thanh đáy), vì Ký số là màn D1 đầu tiên dùng widget mới.

| Phase | Nội dung | Giờ (ước) | Phụ thuộc | Rủi ro chính |
|---|---|---|---|---|
| P0. Chốt phạm vi và nền | Quyết các câu hỏi mở 1–7; tạo `ky_so.rs`, `loi/`, `gui/`; thêm dependency; `cargo tree -d`; CI macOS xanh với stub | 4 | D1 phase 1–2 | Xung đột phiên bản crate |
| P1. Lõi PDF | Copy/adapt `smks-pdf` (incremental, appearance, reader, sigscan, revdiff, geometry) → `loi/pdf/`; test: ghi nối bản, phát hiện sửa 1 byte | 16 | P0 | R4 (parser), font tiếng Việt |
| P2. Lõi mật mã (không Windows) | `cms`, `tsa`, `verify`, `cert`, `trust` (CA pin), `testpki` + dev-key; test: CMS vs pyHanko | 14 | P0 | R3 (RC crate), ASN.1 |
| P3. Lõi Windows | `store`, `key`, `chain`, `ffi` dưới `#[cfg(windows)]`; test liệt kê chứng thư không mở khoá (TD-35); ký thật bằng token | 12 | P2 | R1 (middleware khác nhau), R19 (ECDSA r‖s) |
| P4. Lô ký | Viết lại `job.rs` theo `viec_nen`: song song giới hạn, theo dõi token, tạm dừng / tiếp tục, dừng, ghi đè / giữ cả hai, thư mục song song; test với lô 50+ file | 14 | P1–P3 | #72 treo khi rút token; hồi quy hành vi |
| P5. Cấu hình vị trí | `stamp_plan` + `cau_hinh` (JSON → khoá `ky_so.*`), tab Cấu hình | 8 | P1 | Quyết định định dạng cấu hình |
| P6. Màn Ký số (D1 + gui) | `man_ky.rs`, `anh_trang.rs`, `driver.rs`; Gần đây; menu; `Man::Ky` thay placeholder | 16 | P4, P5, D1 phase 4 | Hiệu năng ảnh trang, khớp prototype |
| P7. Vị trí chữ ký (xem trước) | `vi_tri.rs`: kéo khung, cỡ, nhiều trang, chuột phải thêm/xoá, bố cục ảnh + thông tin | 14 | P5, P6 | Kéo thả egui phức tạp, chưa có mẫu sẵn |
| P8. Kiểm tra chữ ký | `kiem_tra.rs` + xuất báo cáo (`bao_cao.rs`) | 8 | P2, P3 | Dựng PDF báo cáo không có WebView2 |
| P9. Nghiệm thu | Adobe Reader, pyHanko, token bit4id và SafeNet thật, Windows sạch, CI Windows + macOS, ảnh đối chiếu | 8 | P1–P8 | Q-02 (token thật), Adobe chưa kiểm (R2, M0) |

**Tổng ước lượng:** khoảng 100 giờ. Chưa gồm thời gian chờ token, Adobe và duyệt của người phụ trách.

**Chiến lược kiểm thử:**
- Đơn vị (`cargo test`, không UI): ghi nối bản, CMS, xác minh, `stamp_plan`, cấu hình. Mẫu: `docs/spikes/evidence/S2/*.pdf`, `fixtures/`.
- Mẫu PDF đã ký: ký lại từ bộ test (`testpki`) và từ token thật. Với mỗi file sinh ra, chạy pyHanko (`tools/pyhanko_validate.py` bằng `~/.claude/skills/.venv/bin/python3 -I`) và ghi kết quả; file hỏng một byte phải bị báo.
- Adobe Acrobat/Reader: kiểm thủ công trên Windows, ghi lại ảnh. Không có Adobe thì M0 chưa đạt (theo kế hoạch nhánh).
- Token thật: ít nhất bit4id và SafeNet, gồm rút token giữa lô (không được treo).
- egui: `egui_kittest` theo mẫu `app/tests/chup.rs`, chụp màn Ký số và Vị trí, so ảnh đối chiếu.
- CI: thêm filter `chuc_nang::ky_so` vào `build.yml`, kèm kiểm "không test nào khớp" như main đang làm.

**Rủi ro toàn phase:**
- Hành vi ký trên main khác nhánh (cấu hình, tên file, thư mục) nếu không chốt trước (R16 của nhánh).
- Thư viện RC (`cms`, `x509-tsp`, `x509-ocsp`) có thể đổi API.
- Chứng thư G1 hết hạn 05/03/2030 (R14). Cần nhánh ký mới bằng G2 trước 2030.
- Không hỗ trợ macOS: người dùng macOS không ký được.

## 6. Câu hỏi mở

1. Nguồn chứng thư bắt buộc: chỉ Windows Cert Store (token bit4id/SafeNet) có đủ không, hay cần file `.p12/.pfx`? (Ảnh hưởng: có cần `pin_vault` và luồng nhập mật khẩu.)
2. Lưu mã PIN: nhánh làm (TD-41, người phụ trách chấp nhận R11). Main có nên làm không, hay để middleware hỏi PIN (`pin_vault`, `pin.rs` bỏ ở P0–P9)?
3. MacOS: có cần ký trên macOS không? Nếu có, cần PKCS#11 (chưa kiểm bit4id/SafeNet trên macOS). Nếu không, màn Ký số trên macOS chỉ hiện "chỉ hỗ trợ Windows".
4. Cấu hình: giữ JSON riêng của Ký số (như nhánh) hay gộp vào `.dema4_saomai.cfg` dạng khoá=giá trị (như main)?
5. Quota license: Ký số có tính lượt chạy như Tách/Xóa ghim không?
6. Báo cáo Kiểm tra chữ ký: xuất PDF (cần dựng PDF không WebView2) hay chỉ hiển thị và xuất txt?
7. Visible signature: mẫu mặc định (dưới phải trang cuối, lề 15/20 mm, theo prototype) có giữ như Q-10 của nhánh? Font: Times New Roman cho tiếng Việt (TD-33)?
8. TSA: giữ `http://tsa.ca.gov.vn/` cố định, hay cho cấu hình? Có cần B-LT (OCSP/CRL, `ltv.rs`) ở phase đầu?
9. Bot Token đã lộ (xem mục 1): ai thu hồi và cấp lại? Nhánh có phải bỏ phần Telegram khỏi kế hoạch? (Đề xuất: bỏ hẳn, không port.)
10. Ai chốt Adobe Reader và token thật cho nghiệm thu (Q-02, B-03)?

---

**Status:** DONE. Báo cáo đã ghi đủ; kiểm tra chỉ đọc, không đổi code, nhánh, worktree. Merge dry-run chỉ dùng `git merge-tree --write-tree` (không ghi ref).

**Tóm tắt 5 dòng:**
1. Nhánh kyso là sản phẩm Tauri 2 + Angular riêng (Windows-only), không phải module egui; lõi PDF/mật mã (~12k dòng Rust) đáng giữ.
2. Ký PAdES B-T qua CNG/CAPI (token bit4id/SafeNet), TSA Ban Cơ yếu, chỉ tin Root G1/G2; token thật đã ký được, Adobe và M0 chưa đạt.
3. Merge không khả thi: 373 đường dẫn xung đột; chọn port (A) theo bảng 40+ dòng ở mục 3.
4. Chặn: Bot Token đã lộ (cần thu hồi), macOS không ký được, Windows CI phải giữ xanh với cfg gating.
5. Ước 100 giờ (P0–P9), sau D1 phase 1–4; chờ trả lời 10 câu hỏi mở.

Lưu ý đường dẫn: báo cáo lưu theo đường dẫn người dùng chỉ định (`plans/reports/`), không theo mẫu `researcher-…` của hook.
