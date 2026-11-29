# Phase 03 — Lõi PDF: ghi nối bản, khối chữ ký, quét / so revision (14h)

**Trạng thái:** hoàn thành, xanh trên macOS (2026-11-30); chờ CI Windows.

## Overview
Port `B:crates/smks-pdf/src/` (~3.5k dòng, 14 test) sang `KS/loi/pdf/`. Thuần Rust, không egui, chạy trên cả hai HĐH. Thêm `KS/loi/loi_ky.rs` (kiểu lỗi có mã) và `KS/loi/hang_so.rs` vì mọi lõi dùng chung.

## Requirements
- Ghi nối bản (incremental update), 3 kiểu xref (bảng, stream, lai). Không đổi byte nào của bản gốc.
- Appearance: font TrueType hệ thống nhúng subset Type0/CIDFontType2/Identity-H + `/ToUnicode`; chuỗi NFC; 4 bố cục ảnh + chữ.
- Font: thay `fonts_dir()` (chỉ `%WINDIR%\Fonts`) bằng hàm tìm theo HĐH. Danh sách 5 font giữ nguyên tên; mặc định Times New Roman (quyết định 6). Đường dẫn:
  - Windows: `%WINDIR%\Fonts\{times,arial,verdana,georgia,cour}.ttf`.
  - macOS: `/System/Library/Fonts/Supplemental/{Times New Roman,Arial,Verdana,Georgia,Courier New}.ttf`, rồi `/Library/Fonts/`, `~/Library/Fonts/`.
  - Thiếu → `LoiKy { ma: FontThieu }`, chữ "Không tìm thấy font Times New Roman trên máy".
- Font thiếu glyph tiếng Việt (Georgia) → dùng Times New Roman cho cả khối (hành vi của nhánh).
- Không phụ thuộc `serde` (bỏ `Serialize` dùng cho IPC).

## File (nhánh → main)
| Nhánh `B:crates/` | Main | Cách |
|---|---|---|
| `smks-core/src/error.rs` (222, 5 test) | `KS/loi/loi_ky.rs` | ADAPT: giữ `ErrorCode` chỉ các mã được dùng (grep sau khi port xong 03–09), bỏ mã IPC/Telegram/merge; bỏ `thiserror` (impl `Display` tay) |
| `smks-core/src/consts.rs` (260, 4 test) | `KS/loi/hang_so.rs` | COPY phần OID, kích thước placeholder, tên thư mục `_DaKySo` |
| `smks-pdf/src/incremental.rs` (867, 4) | `KS/loi/pdf/ghi_noi_ban.rs` | COPY |
| `smks-pdf/src/appearance.rs` (1020, 3) | `KS/loi/pdf/khoi_chu_ky.rs` | ADAPT: tìm font theo HĐH; `image` decode PNG/JPEG giữ |
| `smks-pdf/src/reader.rs` (288) + `object.rs` (148, 2) | `KS/loi/pdf/doc.rs` | COPY (lopdf, quyết định 13) |
| `smks-pdf/src/revdiff.rs` (570) | `KS/loi/pdf/doi_ban.rs` | COPY |
| `smks-pdf/src/sigscan.rs` (303) | `KS/loi/pdf/quet_chu_ky.rs` | COPY |
| `smks-pdf/src/geometry.rs` (341, 5) | `KS/loi/pdf/hinh_hoc.rs` | COPY; không gộp với `chung/pdf/dem.rs` (đơn vị và mục đích khác; gộp là rủi ro cho Đếm) |
| `smks-pdf/src/lib.rs` | `KS/loi/pdf.rs` (đã tạo ở 01) | chỉ re-export |

Sửa thêm khi port mọi file: `smks_core::X` → `crate::chuc_nang::ky_so::loi::X`; `sha2` → alias `sha2_011`; bỏ let-chain (edition 2021); bỏ tham chiếu kế hoạch / TD trong comment.

## Steps
1. Port test trước (TDD): copy các `#[test]` của 6 file, sửa import, chạy → đỏ vì chưa có code.
2. Port `loi_ky.rs`, `hang_so.rs` → xanh 9 test.
3. Port `doc.rs` (reader + object) → 2 test.
4. Port `ghi_noi_ban.rs` → 4 test.
5. Port `hinh_hoc.rs` → 5 test.
6. Port `khoi_chu_ky.rs` + hàm tìm font → 3 test. Test cần font hệ thống: nếu không có font thì `return` sớm kèm `eprintln!` (không fail CI khi runner thiếu font); thêm test riêng cho hàm tìm font dùng thư mục giả.
7. Port `doi_ban.rs`, `quet_chu_ky.rs`; thêm test mới: đọc `KS/tests/fixtures/word.signed2.pdf` → thấy 1 chữ ký, ByteRange phủ đúng file trừ `/Contents`; sửa 1 byte trong vùng phủ → `doi_ban` báo thay đổi.

## Tests
- Port: error 5, consts 4, object 2, incremental 4, geometry 5, appearance 3 = **23 test**.
- Mới: tìm font (Windows/macOS/thiếu), quét chữ ký fixture, phát hiện sửa 1 byte, ghi nối bản giữ nguyên tiền tố byte của file gốc (so `&out[..goc.len()] == goc`) cho 3 fixture xref khác nhau.
- `cargo test --release -- chuc_nang::ky_so::loi::pdf` xanh macOS + Windows CI.

## Success criteria
- 23 test port + ≥ 6 test mới xanh trên hai HĐH.
- Không `unwrap/expect/panic` ngoài test (lint module bật).

## Risks
- `lopdf` không đọc được PDF lạ (scan cũ, xref hỏng) → lỗi từng file, lô vẫn chạy tiếp; ghi vào báo cáo lô. Không tự sửa file.
- Font macOS khác bản Windows (metric) → chữ ký hiển thị lệch nhẹ giữa hai HĐH. Chấp nhận; ảnh đối chiếu ở phase 13.
- Rollback: chỉ file mới trong `KS/loi/pdf/`.

## Kết quả thực hiện (2026-11-30)
- [x] Port 23 test: lỗi 5, hằng số 4, object/doc 2, ghi nối bản 4 (đổi `dss_is_appended…`, `hidden_signature_on_every_xref_kind…`, `several_widgets_and_stamps`, `rejects_missing_page…`), hình học 5, khối chữ ký 3.
- [x] Test mới: tìm font (2: thứ tự thư mục / thiếu font / file hỏng / tên ngoài danh sách; bảng tên file hai HĐH), quét 5 file mẫu đã ký (số chữ ký, ByteRange ôm đúng `/Contents`), sửa 1 byte vùng ký đổi băm còn byte trong `/Contents` thì không, file chưa ký / rác, `changes_after` phân biệt không đổi / thêm DSS / sửa trang. Ghi nối bản giữ nguyên tiền tố byte của file gốc kiểm trên 3 kiểu xref (bảng, stream, hybrid) bằng test ghi nối bản sẵn có.
- [x] Không `unwrap/expect/panic` ngoài test (lint của module bật, clippy sạch).
- [x] Kết quả macOS: `cargo test --release` 773 passed, 0 failed, 68 ignored (có sẵn); `chuc_nang::ky_so` 30 test xanh; tập Tách của CI 119 passed; `cargo clippy --release --bin dema4_saomai` không cảnh báo.
- [ ] CI Windows xanh (controller).

Lệch / quyết định:
- `ErrorCode` giữ tên tiếng Anh của nhánh; kiểu lỗi đổi tên `LoiKy { code, message }` (không phải `ma`). Mã mới `FontMissing = 1064`. Bỏ mã Merge*, Docx, Html, Table, Update, Notify, FileUpload, BadRequest, NotFound; giữ số của mã còn lại. Test "mã mới liền mạch 1049..1063" đổi thành "không trùng số" vì có mã bỏ.
- Các kiểu config mà lõi PDF dùng (`Placement`, `Anchor`, `Paper` ở `hinh_hoc.rs`; `ImageLayout`, `ImageSplit`, `PartBox` ở `khoi_chu_ky.rs`) được định nghĩa tại đây, không có `serde`, không có `clean_boxes` / `is_valid` / `clamped` (thuộc phần cấu hình). Phase cấu hình import từ `loi::pdf`, tự thêm (de)serialize nếu cần.
- `hang_so.rs`: chỉ giữ OID, CA ghim, ký, khối hiển thị, ảnh dấu, nhận diện token, múi giờ; thêm `output::SIGNED_FOLDER_SUFFIX = "_DaKySo"`. Bỏ phần cửa sổ, tạo văn bản, tên thư mục `SaoMai-KySo`.
- `object.rs` gộp vào `doc.rs` (hàm `write`, `text`, `real`, `hex_upper`, `pdf_date_vietnam`).
- `sha2` → `sha2_011` (bí danh); let-chain viết lại bằng `if let … .filter(…)` / `match` cho edition 2021.
- Font: `fonts_dirs()` theo HĐH (Windows `%WINDIR%\Fonts`; macOS `/System/Library/Fonts/Supplemental`, `/Library/Fonts`, `~/Library/Fonts`), `find_font_file`, `FontData::load_from(family, dirs, windows)` để test bằng thư mục giả. Thiếu font → `FontMissing`, thông báo "Không tìm thấy font <tên> trên máy.".
- Test cần font hệ thống bỏ qua (kèm `eprintln!`) khi máy thiếu font. Georgia: trên macOS Georgia đủ glyph tiếng Việt nên không đổi sang Times New Roman (Windows thì đổi); test chấp nhận cả hai.
- `rustfmt` chưa cài trên máy này nên file port chưa chạy `cargo fmt`; chạy khi có công cụ.
- Hàm lõi chưa có nơi gọi (cho phase sau): `ghi_noi_ban::{prepare, append_dss, read_dss}`, `quet_chu_ky::{scan, count, none_found, decode_text}`, `doi_ban::changes_after`, `khoi_chu_ky::{FontData, build_text, build_image, build_image_and_text, StampImage}`, `hinh_hoc::{anchor_rect, to_placement, paper_of, to_user_space, page_scale}`.
- Chữ ký hiển thị lệch nhẹ metric giữa Times New Roman Windows / macOS: kiểm ảnh đối chiếu ở nghiệm thu.
