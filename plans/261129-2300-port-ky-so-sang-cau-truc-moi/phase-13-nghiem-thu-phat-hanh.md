# Phase 13 — Nghiệm thu: Adobe, pyHanko, token thật, CI, tài liệu, phát hành (10h)

## Overview
Nghiệm thu toàn bộ theo tiêu chí ở `plan.md`, cập nhật tài liệu, nâng phiên bản. Không push / tag khi chưa có người dùng đồng ý.

## Requirements
### Ma trận nghiệm thu (ghi kết quả vào `reports/nghiem-thu-ky-so-report.md`, ảnh vào `reports/anh/`)
| # | Kịch bản | Windows 10/11 sạch | macOS arm64 |
|---|---|---|---|
| 1 | Ký 1 file bằng bit4id TokenME EVO v2 → Adobe Reader "valid", có timestamp | bắt buộc | nếu go |
| 2 | Như 1 với SafeNet | hoãn (chưa có token; giới hạn đã biết, không chặn phát hành) | hoãn |
| 3 | Lô 50 file có thư mục con → `_DaKySo` giữ cấu trúc, gốc không đổi (SHA-256), 1 lượt license | bắt buộc | nếu go |
| 4 | Rút token giữa lô → báo ≤ 10 s, không treo; cắm lại → tiếp tục | bắt buộc | nếu go |
| 5 | PIN: bật Nhớ → lần sau không hỏi; Xoá PIN đã lưu → hỏi lại; PIN sai → PIN đã lưu bị xoá | bắt buộc | nếu go |
| 6 | Không lộ PIN: tìm PIN mẫu trong thư mục dữ liệu app, log, cấu hình, `gan_day.json`, file phiên | bắt buộc | bắt buộc |
| 7 | Sửa 1 byte file đã ký → Adobe và app báo hỏng | bắt buộc | bắt buộc |
| 8 | Kiểm tra chữ ký 10 file: khớp pyHanko 10/10; báo cáo PDF mở được Adobe | bắt buộc | bắt buộc |
| 9 | No-go macOS: màn Ký số báo đúng thông điệp, Kiểm tra vẫn chạy | — | nếu no-go |
| 10 | Thiếu font Times New Roman (đổi tên tạm) → báo trước khi chạy, không ký | bắt buộc | bắt buộc |
| 11 | Hết lượt license → hộp license như chức năng khác; Kiểm tra vẫn dùng được và không đổi số lượt | bắt buộc | bắt buộc |
| 12 | Trạm: lần chạy `ky_so` được xác nhận, thống kê tới | bắt buộc (1 lần) | — |
| 13 | Ký lại file đã ký (chữ ký thứ hai) → cả hai chữ ký hợp lệ trong Adobe | bắt buộc | nếu go |
- Adobe: Acrobat Reader bản mới nhất; ghi phiên bản; tin Root G2 bằng cách thêm tay vào Trusted Certificates. **Người nghiệm thu: người dùng** (ký nhận ma trận).
- pyHanko: `~/.claude/skills/.venv/bin/python3 -I tools/pyhanko_validate.py <file>` (pyHanko cài trong venv đó, không cài toàn cục).

### CI
- Job macOS + Windows xanh trên nhánh; bước "Test ký số" khớp ≥ 1 test mỗi HĐH.
- `cargo tree` xác nhận cfg-gating (như phase 01 bước 4).
- `node --test apps-script/test/loi.test.js` xanh.

### Tài liệu
- `docs/huong-dan/`: mục Ký số (chọn thư mục, chứng thư, PIN và "Nhớ mã PIN" + cảnh báo, vị trí chữ ký, kiểm tra — không tính lượt, báo cáo, cài driver bit4id Windows / macOS). Ảnh từ test `chup`.
- Mục ngắn **"Tin chứng thư gốc Ban Cơ yếu trong Adobe Reader"**: (1) tải chứng thư Root G2 Ban Cơ yếu từ ca.gov.vn (app là một file chạy, không kèm file `.crt` riêng; SHA-256 để đối chiếu ghi trong hướng dẫn, lấy từ `assets/ky_so/ca/NOTICE.md`); (2) Adobe › Edit (macOS: Acrobat Reader) › Preferences › Signatures › Identities & Trusted Certificates › More…; (3) Trusted Certificates › Import → chọn file → Import; (4) chọn chứng thư vừa nhập › Edit Trust → bật "Use this certificate as a trusted root" → OK; (5) mở lại PDF, bảng chữ ký báo hợp lệ. Có ảnh từng bước (chụp khi nghiệm thu).
- Ghi chú phát hành: giới hạn đã biết "SafeNet chưa kiểm bằng token thật"; nếu macOS no-go thì "macOS chỉ kiểm tra chữ ký".
- `docs/system-architecture.md`: module `ky_so` (loi / gui, trait `NguonKhoa`, `KhoPin`, cfg theo HĐH, ghi nối bản không qua `chung/pdf/cat.rs`).
- `docs/code-standards.md`: lint riêng của `ky_so`, quy tắc `unsafe` trong `ffi_*`.
- Đọc từng tài liệu trước khi sửa; sau khi sửa kiểm ngày, link, tên chức năng.

### Phát hành
- Phiên bản **v2.10.0** (người dùng chốt; `Cargo.toml`, Thông tin). Commit `Cargo.lock`.
- Thứ tự: (1) deploy trạm Apps Script có `ky_so`; (2) kiểm #12; (3) người dùng duyệt → merge `feat/ky-so` → `main` → tag. Không tự push / tag.

## File
- Sửa: `dema4_rs/Cargo.toml` (version), `docs/huong-dan/*` (gồm mục tin Root G2 trong Adobe), `docs/system-architecture.md`, `docs/code-standards.md`, nơi hiện phiên bản trong app (re-grep `2.9.0`).
- Tạo: `reports/nghiem-thu-ky-so-report.md`, ảnh.

## Tests
- Toàn bộ `cargo test --release` (trừ `--ignored`) xanh hai HĐH; chạy tay các test `#[ignore]` token thật / SoftHSM / Keychain và ghi kết quả.

## Success criteria
- Mọi dòng "bắt buộc" của ma trận đạt; dòng "nếu go" đạt hoặc ghi no-go có duyệt.
- Người dùng ký nhận ma trận Adobe.

## Risks
- Adobe không hợp lệ ở bước cuối → đã giảm bằng kiểm sớm ở 05/06; nếu vẫn lỗi: chặn phát hành.
- Chỉ có bit4id → SafeNet là giới hạn đã biết. Thiếu Mac arm64 / Windows sạch → phát hành Windows trước, macOS verify-only, ghi rõ trong ghi chú phát hành.
- Rollback phát hành: bản v2.9.x vẫn dùng được; trạm có `ky_so` không ảnh hưởng bản cũ.

## Kết quả thực hiện (2026-11-30)
- [x] Merge `main` (2.9.1 / 2.9.2) vào nhánh: không xung đột; D1 của Ký số dùng chung `man_dau::ve_voi` nên theo kích thước mới (ô 40, tên 17, dải 78).
- [x] Phiên bản 2.10.0 (`Cargo.toml`, `Cargo.lock`; nơi khác lấy từ `CARGO_PKG_VERSION`).
- [x] macOS: `cargo test --release` 953 passed, tập con Tách 119 passed, clippy sạch. CI Windows: xem id lần chạy cuối trong báo cáo bàn giao.
- [x] pyHanko cài được bằng pip trong venv; 8 file do app ký (ký 1 và 2 lần, TSA thật) đạt; thêm test `#[ignore]` `xuat_mau_cho_pyhanko`.
- [x] Tài liệu: README (Nâng cấp lên v2.10.0 + giới hạn), `dema4_rs/apps-script/README.md` (mã chức năng, deploy trạm trước), `docs/system-architecture.md`, `docs/code-standards.md`, hướng dẫn (`tao-huong-dan.js` chương 8 Ký số, mục 8.5 tin Root G2 trong Adobe; docx tạo lại bằng script; chưa có ảnh từng bước Adobe).
- [ ] Ma trận thiết bị thật (bit4id Windows / macOS, Adobe, trạm): "chờ kiểm trên thiết bị thật", danh sách kiểm ở `reports/nghiem-thu-ky-so-report.md`. SafeNet hoãn.
- [ ] Tag / merge `main` / deploy trạm: controller và người dùng.

Lệch: docx hướng dẫn tạo lại từ script (đã cũ ở vài chương trước 2.10; chương Xử lý sự cố đổi số thành 9). Ảnh Ký số trong hướng dẫn chưa có.
