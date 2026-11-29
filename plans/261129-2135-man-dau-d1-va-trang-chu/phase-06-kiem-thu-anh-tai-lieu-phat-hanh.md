# Phase 6 — Kiểm thử tích hợp, ảnh đối chiếu, tài liệu, phát hành

**Trạng thái: chờ phát hành.** Đã xong (2026-11-29): `cargo test --release` 743 xanh, tập con CI Tách 119 xanh, clippy sạch, ảnh màn đầu / Trang chủ chụp lại, README "Nâng cấp lên v2.9.0", nâng phiên bản 2.9.0 (Cargo.toml / Cargo.lock). Chưa làm: gắn thẻ, đẩy, gộp vào main, bản phát hành.

## Overview
Chạy toàn bộ test, chụp ảnh so với prototype, cập nhật tài liệu, chuẩn bị phát hành. Ưu tiên P2, effort 4h.

## Requirements
- Ảnh app đặt cạnh ảnh prototype cùng cỡ (1600×870 + thanh menu; ảnh prototype 1600×900 gồm 30 px thanh tiêu đề giả).
- README + Hướng dẫn trong app phản ánh hành vi mới.
- Phát hành **v2.9.0** (người dùng chốt), build Windows + macOS.

## Related code files
Sửa / tạo:
- `dema4_rs/src/app/tests/chup.rs`: thêm `chup_man_dau_d1` (`#[ignore = "cần GPU"]`). Duyệt `Man` ∈ {TrangChu, Dem, Tach, MucLuc, BocTach, XoaGhim, ChuanTen}, dữ liệu Gần đây mẫu đúng như prototype (10 dòng, 1 dòng mất, Xóa ghim có cả thư mục + file). Lưu `<DEMA4_ANH>/{trang-chu,dem-d1,tach-d1,muc-luc-d1,boc-tach-d1,xoa-ghim-d1,dang-phat-trien-d1}.png`. Thêm `trang-chu-sap-xep.png` (bật `trang_chu.sua`). `TrangChu::thu("192.168.1.25")` để không lộ IP máy.
- Sửa `chup_gioi_thieu` (505-521) và `chup_trang_chu_gan_day` (524-552): hoặc gộp vào `chup_man_dau_d1`, hoặc sửa cho biên dịch được. Không để test chụp ảnh chết.
- `README.md`:
  - Dòng 10: tên mới.
  - Mục "Trang chủ" (34-40): tiêu đề mới; về Trang chủ bằng **thanh đáy › Trang chủ** hoặc menu Chức năng › Trang chủ; nút bút chì sắp xếp ô (menu Chức năng theo cùng thứ tự); Gần đây ở màn chức năng 10 mục; ở màn đầu dán đường dẫn bằng Ctrl+V (macOS ⌘V; Finder dùng ⌥⌘C để chép đường dẫn).
  - Ghi chú nâng cấp v2.9.0: hạ về bản cũ thì Gần đây cắt về 5 + 5, thứ tự ô về gốc.
- `docs/anh/trang-chu.png` (và ảnh màn chức năng trong `docs/anh/` nếu có màn đầu): chụp lại.
- `dema4_rs/src/app/tro_giup.rs:197-198`: chữ "Trang chủ giữ 5 thư mục / file…" → ghi rõ Trang chủ 5 dòng, màn đầu từng chức năng 10 mục; thêm ý sắp xếp ô (menu Chức năng theo cùng thứ tự).
- `docs/huong-dan/tao-huong-dan.js`: tên mới. Ảnh / mục Trang chủ + màn đầu: **để sau** (người dùng nói "guide later"). Chỉ đổi chữ tên, ghi việc còn lại vào TODO của plan.
- `docs/system-architecture.md`: thêm 1 đoạn về `giao_dien/man_dau.rs`, `chan_trang.rs`, `icon_svg.rs` (chuyển từ Xóa ghim) và khoá cấu hình `tc_thu_tu`.
- `dema4_rs/Cargo.toml` `version = "2.9.0"`, commit cả `Cargo.lock`. Nếu `app/tro_giup.rs` có `PHIEN_BAN` viết cứng thì đổi theo, còn lấy từ `CARGO_PKG_VERSION` thì không cần. Kiểm khi làm. Commit riêng `chore: v2.9.0 — …` như `a066564`.

## Implementation steps
1. `cargo build --release` (macOS). Kiểm không có cảnh báo mới.
2. `cargo test --release` (đủ, không `--ignored`).
3. Bộ CI Tách: `cargo test --release -- tach_van_ban chung::kho chung::pdf chung::du_lieu_an chung::moc_sua chung::duyet_thu_muc`.
4. Chụp ảnh `DEMA4_ANH=<thư mục> cargo test --release -- --ignored chup_man_dau_d1`. So từng ảnh với `plans/261129-2030-prototype-man-dau-chuc-nang/anh/` bằng mắt: dải đầu, ô icon màu nhấn, hàng Đầu vào, 10 dòng, cột Cách làm, thanh đáy, Trang chủ 5 × 2, tiêu đề mới. Lệch thì sửa, ghi lệch còn lại (nếu chấp nhận) vào plan.
5. Chạy app thật (macOS): kéo thả thư mục / PDF / xlsx; dán đường dẫn bằng ⌘V ở màn đầu (cả đường dẫn có ngoặc kép); ở màn làm việc xoá hết ô đường dẫn rồi dán đường dẫn mới; cửa sổ nhỏ nhất 800×420 (cột Cách làm ẩn, danh sách cuộn, lưới ô giảm cột, Trang chủ cuộn dọc); Tab qua nút / dòng ở D1 Xóa ghim; sắp xếp bằng chuột + phím, menu Chức năng đổi theo, tắt rồi mở lại app thấy thứ tự còn; Xóa ghim chưa mở gì không có nút ^.
6. Đẩy nhánh, chờ CI (Windows + macOS) xanh. Trên Windows kiểm tay 1 lần: thanh đáy, kéo thả, dán đường dẫn "Copy as path" (có ngoặc kép) bằng Ctrl+V, chữ tiếng Việt ở ô, chọn thư mục ở Đếm không đứng giao diện.
7. Cập nhật tài liệu. `plan.md` → `completed`.

## Tests (ma trận)
| Lớp | Nội dung | Chỗ |
|---|---|---|
| Unit | gan_day 10 / chức năng, đọc file cũ, lọc; màu nhấn; nét icon; thứ tự ô (chuẩn hoá, lưu rỗng khi mặc định, đổi chỗ, di chuyển, ô thả, số cột); cấu hình `tc_thu_tu`; kiểu tình trạng dòng; bộ lọc hiệu lực; `duong_dan_dan` | `gan_day.rs`, `chu_de.rs`, `trang_chu.rs`, `cau_hinh.rs`, `lich_su_mo.rs` / `man_dau.rs` |
| kittest widget | D1: nút, dán đường dẫn, bộ lọc (kể cả về "Tất cả"), dòng mất, trống, đang phát triển; thanh đáy; Trang chủ: ô, tiêu đề mới, sắp xếp bằng phím (giữ focus) và chuột (một lần ghi, Esc huỷ), cuộn ở 800×420 | `man_dau.rs`, `chan_trang.rs`, `trang_chu.rs` |
| kittest app | màn đầu → màn làm việc của 5 chức năng; xoá hết ô đường dẫn ở màn làm việc không về D1; dán đường dẫn; Tab / Ctrl+O ở D1 Xóa ghim; thanh đáy về Trang chủ; menu tên mới + theo thứ tự ô; nút ^ Xóa ghim ẩn khi chưa mở; Lưu Cấu hình giữ thứ tự; Gần đây mở đúng chỗ | `app/tests.rs`, `xoa_ghim/gui/tests.rs` |
| E2E tay | kéo thả, cửa sổ nhỏ, Windows, khởi động lại giữ thứ tự | phase 6 bước 5–6 |
| Ảnh | so với prototype | `app/tests/chup.rs` |

## Success criteria
- Mọi lệnh ở bước 1–3 xanh; CI xanh cả hai hệ.
- Ảnh khớp bố cục prototype (đánh giá bằng mắt, ghi lệch còn lại nếu có).
- README / Hướng dẫn trong app không còn tên cũ, không còn "logo góc dưới phải".
- `Cargo.toml` = 2.9.0; hộp Thông tin và thanh đáy hiện "2.9.0".

## Risks
- Ảnh kittest khác trình duyệt (phông, khử răng cưa): so bố cục, không so từng pixel.
- CI chỉ chạy bộ test Tách: test UI mới chỉ chạy máy dev. Bắt buộc bước 2 trước khi đẩy.
- Rollback phát hành: giữ bản 2.8.1 trong `dist/`. Dữ liệu người dùng tương thích ngược, xem rủi ro phase 1 và 3.

- **Đã biết, chấp nhận:**
  - Kiểm "dòng mất" tuần tự 50 đường dẫn (`gan_day.rs:288-300`). Ổ mạng chết có thể làm chậm cờ mất; bấm dòng đó thì chức năng tự báo lỗi như hiện nay. Hành vi có từ trước, không đổi trong plan này.
  - Link "Hướng dẫn" ở màn đang phát triển mở tab Đếm, như F1 hiện nay.

## Câu hỏi mở
Không còn. Đã chốt:
- v2.9.0.
- Ẩn nút ^ khi Xóa ghim chưa mở gì.
- Menu Chức năng theo thứ tự ô Trang chủ.
- Màn đầu theo prototype (không có ô gõ đường dẫn) + Ctrl+V (⌘V) dán đường dẫn.
- Trang chủ cuộn dọc ở cửa sổ nhỏ, không đổi cỡ tối thiểu.
