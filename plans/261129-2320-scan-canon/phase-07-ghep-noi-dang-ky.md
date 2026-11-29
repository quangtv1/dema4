# Phase 07 — Ghép nối: license, Gần đây, màn, Trang chủ, Cấu hình, trạm, CI (8h)

## Overview
Đây là phase **duy nhất** sửa file đăng ký dùng chung với các chức năng khác và với Ký số. Tất cả nằm trong một commit để rebase và revert gọn. Sau phase này, ô Scan Canon mở được màn (tạm thời là D1 với ô "Chưa có máy quét"), tab Cấu hình › Scan Canon có khung rỗng, và trạm biết mã `scan_canon`.

## Requirements
- Làm **sau khi Ký số merge** (khuyến nghị). Nếu chưa merge thì làm trên `main` hiện tại và ghi chú trong PR để Ký số rebase.
- Số dòng trích dưới đây là của `main` v2.8.1. Sau v2.9.0 và Ký số, dòng sẽ dời: **grep lại** trước khi sửa (`grep -n "XoaGhim" <file>`), không theo số dòng.
- Tên hiển thị: "Scan Canon". Mã: `scan_canon`. Biến thể: `ScanCanon`.

## Files (liệt kê đủ chỗ sửa; mẫu là mọi chỗ có `XoaGhim` của từng file)
| File | Sửa |
|---|---|
| `R/chung/license.rs` | `ChucNang::ScanCanon` (enum `:11-17`), `ma()` `:75-83` → `"scan_canon"`, `tu_ma()` `:84-93` |
| `R/giao_dien/gan_day.rs` | `ChucNang::ScanCanon` (`:16-22`). `TOI_DA_LUU` (`:12`) → 70 nếu sau Ký số, 60 nếu trước. Sửa comment `:11`. `loai()` (`:77-90`): Scan Canon = `ThuMuc` (thư mục đích) |
| `R/app/mod.rs` | `Man::ScanCanon` (`:49-59` sau v2.9.0). Các match `ten_ngan` `:70`, `TIEU_DE` `:87`, trợ giúp `:153`, thư mục hiện `:165`, `muc_gan_day` `:284`, `:304`, `ChucNang → Man` `:328`, mở từ Gần đây `:354`, `ChonChucNang → Man` `:390`, vẽ màn `:483`. Thêm field `scan_canon: ManScanCanon`. Hỏi trước khi đóng app nếu đang quét hoặc lô chưa lưu (cùng chỗ hỏi của Bóc tách / Xóa ghim) |
| `R/app/trang_chu.rs` | `ChonChucNang::ScanCanon` (`:15-24`). Ô `scan_canon` (bản v2.9.0, md3 `:91`): `cn: Some(ChonChucNang::ScanCanon)`, `mau: NHAN_SCAN_CANON`, `dang_phat_trien: false`. Sửa test đang khẳng định Scan Canon là "đang phát triển" (md3 `:912`, `:1114`) |
| `R/app/menu.rs` | mục menu Chức năng (`:179-189`, dựng từ `CAC_O` sau v2.9.0), Cấu hình theo màn (`:209`) |
| `R/app/tro_giup.rs` | `TabHuongDan::ScanCanon` (`:57`, `:108`, `:117`) + `HD_SCAN_CANON` (nội dung viết ở phase 13; ở đây để một đoạn ngắn) |
| `R/giao_dien/man_dau.rs` | `pub const SCAN_CANON: ManDau` (icon `quet`, `cn: Some(ChucNang::ScanCanon)`, 3 bước: "Chọn hồ sơ quét", "Đặt giấy, bấm Quét", "Duyệt trang trắng, Lưu PDF"). Thêm `NutVao::Lenh(&'static str)` → `BamManDau::Lenh` (nút lệnh chung, không phải chọn thư mục). Bỏ Scan Canon khỏi `cung_dang_phat_trien` của các màn đang phát triển |
| `R/giao_dien/chu_de.rs` | `NHAN_SCAN_CANON` (màu nhấn mới, khác 6 màu hiện có kể cả `NHAN_KY_SO` `#be123c`; đề xuất teal `#0f766e` / `#115e59`) |
| `R/chuc_nang/cau_hinh/gui/hop_cau_hinh.rs` | `TabCauHinh::ScanCanon` (`:14-22`), `CHUC_NANG` (`:26`) thêm phần tử, `ten` `:34`, `:45`, `:57`, kiểm thay đổi `:222`; thân tab gọi `than_scan::ve` (file tạo ở 11, ở đây là stub) |
| `R/chuc_nang/cau_hinh/gui/hop_cau_hinh/than_scan.rs` | **tạo** stub `ve()` |
| `R/chung/cau_hinh.rs` | `CauHinhScanCanon { ho_so_json: String, ho_so_chon: usize, nguong_trang: f32, nguong_nghi: f32 }` + đọc / ghi khoá `sc_ho_so`, `sc_chon`, `sc_nguong_trang`, `sc_nguong_nghi` (cùng vòng `match k` như `xg_*` `:499-503`) |
| `R/app/tests.rs`, `R/app/tests/chup.rs` | thêm `(Man::ScanCanon, TabCauHinh::ScanCanon)` vào test ánh xạ `:337` |
| `R/chuc_nang/cau_hinh/gui/du_lieu.rs` | chỉ khi "Xoá cache" xoá thư mục con của gốc dữ liệu: loại `scan_canon/` (kiểm trước, xem phase 06) |
| `dema4_rs/apps-script/loi.js` | `TEN_CN` (`:18`) thêm `scan_canon: 'Scan Canon'` |
| `dema4_rs/apps-script/test/loi.test.js` | test `ghi_lan` với `cn: 'scan_canon'` được nhận; `cn` lạ vẫn bị từ chối |
| `.github/workflows/build.yml` | bước "Test scan canon": `cargo test --release -- chuc_nang::scan_canon 2>&1 \| tee test.log`, rồi kiểm "0 passed" thì báo lỗi (cùng mẫu bước "Test tách văn bản" `:68-74`) |
| `R/chuc_nang/scan_canon/gui.rs` | `ManScanCanon { ve(), dang_ban(), muc_gan_day() }` tối thiểu (D1 `SCAN_CANON` + dòng "Chưa có máy quét") |

## Steps
1. Test trước:
   - license: `ChucNang::ScanCanon` mã đi rồi về khớp. Sổ lượt có `cn: "scan_canon"` đọc ra đúng.
   - gan_day: JSON có `ScanCanon` đọc / ghi đúng. Bản cũ đọc JSON mới: giữ mục lạ (`doc_la` `:122-130`).
   - cau_hinh: khoá `sc_*` đi rồi về khớp, khoá thiếu lấy mặc định.
   - kittest: bấm ô "Scan Canon" ở Trang chủ thì thấy D1 "Scan Canon", không có "đang phát triển".
   - Node: `TEN_CN`.
2. Sửa theo bảng. `cargo test --release` toàn bộ.
3. **Trạm:** chạy `node --test apps-script/test/loi.test.js`; deploy Apps Script lên trạm **trước** khi phát hành (bước kiểm ở phase 13).

## Tests
- Như bước 1, cộng toàn bộ test hiện có xanh (test Trang chủ / menu đổi kỳ vọng cho Scan Canon).

## Success criteria
- `cargo test --release` xanh trên macOS. CI hai HĐH xanh. Bước "Test scan canon" khớp ≥ 1 test.
- `grep -rn "Scan Canon" dema4_rs/src/app/trang_chu.rs` không còn ở danh sách "đang phát triển".

## Risks
- Xung đột với Ký số ở cùng chỗ match / enum: cùng một kiểu thêm biến thể nên dễ gộp. Làm sau Ký số merge để chỉ một bên phải rebase.
- Quên deploy trạm: mọi lần chạy (mọi chức năng) không được xác nhận trên máy dùng bản mới. Giảm thiểu: checklist phát hành phase 13 + test Node.
- Rollback: revert commit của phase này. Ô Trang chủ quay lại "đang phát triển"; `SC/` còn nhưng không còn chỗ nào gọi tới.
