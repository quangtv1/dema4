# Phase 10 — Duyệt Nghi trắng + Lưu + chuyển sang Bóc tách (16h)

## Overview
- Tab lọc **Tất cả / Nghi trắng (N)** trên màn quét. Trong lưới, gán B (Trắng, bỏ) / C (Nội dung, giữ) cho trang đang chọn hoặc nhiều trang, có "Xác nhận tất cả là trắng" cho trang máy chắc chắn là Trắng.
- Hộp **Lưu**: thư mục đích, tiền tố, cách chia file, ô "Sau khi lưu, mở Bóc tách", tóm tắt số file / trang.
- Lưu chạy `xuat_lo` (phase 08) ở luồng nền.
- Nếu bật ô Bóc tách thì chuyển sang màn Bóc tách với đúng các PDF vừa ghi.

## Requirements
- **Quyết định 3:** trang máy nghi trắng (`LoaiTrang::Trang` hoặc `NghiTrang`) mà chưa có nhãn thì **không** bị bỏ. Lưu khi còn trang chưa xác nhận sẽ hiện hộp: "Còn N trang nghi trắng chưa duyệt", với các lựa chọn:
  - **Xem** (sang tab Nghi trắng);
  - **Bỏ hết các trang này** (gán B rồi lưu);
  - **Giữ hết** (gán C rồi lưu);
  - Huỷ.

  Chỉ là một câu hỏi, không tự làm gì khi người dùng chưa chọn.
- Nhãn giống Tách / Xóa ghim:
  - phím **B** = Trắng, **C** = Nội dung, **Delete** = Trắng;
  - viền / nhãn trên ô như Xóa ghim (`LocXg::{Trang, NghiTrang}`, `R/chuc_nang/xoa_ghim/loi/bang_nhan.rs:85-90`; `nghi_trang()` `:62-64` = máy nghi và người chưa gán);
  - "Trắng" (chắc) và "Nghi trắng" (chưa rõ) khác màu.
- Nhãn và chọn trang dùng kiểu riêng trong `SC/loi/lo.rs` (`Nhan`). Không phụ thuộc kiểu của `xoa_ghim` để hai chức năng không dính nhau. Logic tương đương khoảng 40 dòng, chấp nhận trùng ý tưởng nhưng không trùng code.
- Hoàn tác (Ctrl+Z) cho thao tác gán nhãn, giới hạn 50 bước.
- Nhãn ghi vào `lo.json` (đã gộp ghi 1 lần / giây) để khôi phục được.
- **Bóc tách (quyết định 2):**
  - Ô mặc định tắt, nhớ theo hồ sơ (`HoSoQuet.mo_boc_tach`).
  - Sau khi lưu thành công (≥ 1 PDF), app nhận `ViecChung::MoBocTach { thu_muc, files }` → `Man::BocTach` → `boc_tach.nhan_tu_scan(thu_muc, files, ctx)`.
  - `nhan_tu_scan` gọi `chon_thu_muc` (`R/chuc_nang/boc_tach/gui.rs:227`, bản v2.9.0) và giữ `cho_tu_scan: Vec<PathBuf>`.
  - Khi `nhan_nen` nhận xong danh sách file (`:247-258`):
    - nếu đã có `loai_chon()` + `ncc` thì `bat_dau(ds)` (`R/chuc_nang/boc_tach/gui/ket_qua/chay.rs:60`) với `ds` = chỉ số của đúng các file đó;
    - nếu chưa có thì toast "Chọn loại tài liệu và mô hình rồi bấm Bắt đầu" và bỏ `cho_tu_scan`.
  - Bóc tách đang chạy (`dang_chay()` `:172`) thì không chuyển; toast "Bóc tách đang chạy, mở sau".
  - Bóc tách tự trừ lượt của nó (`chay.rs:66`). Scan không trừ thêm.
- Lưu thành công thì quay về D1 (lô đã xoá), Gần đây có dòng mới. Lưu một phần (hết lượt): ở lại màn quét với các trang còn lại và hộp license.

## Files
| File | Việc |
|---|---|
| `SC/gui/man_quet.rs` | tab lọc, thanh hỏi duyệt ("N trang nghi trắng · Xác nhận tất cả là trắng · Giữ hết"), hộp Lưu, tiến độ xuất |
| `SC/gui/luoi.rs` | gán nhãn, phím tắt, hoàn tác |
| `SC/gui/hop_luu.rs` | **tạo**: hộp Lưu + hộp hỏi còn Nghi trắng |
| `R/chuc_nang/boc_tach/gui.rs` | `pub(crate) fn nhan_tu_scan`, field `cho_tu_scan`, nhánh trong `nhan_nen` (chỗ sửa duy nhất ngoài `SC/` ngoài phần app) |
| `R/app/mod.rs` | xử lý `ViecChung::MoBocTach` (thêm biến thể vào enum việc chung của v2.9.0) |
| `SC/gui/tests.rs` | kittest |

## Steps
1. **Test trước:**
   - kittest: quét giả 30 trang (8 trắng, 3 nghi) → tab "Nghi trắng (11)"; B ở 2 trang → đếm còn 9 chưa duyệt.
   - Lưu khi còn 9: hộp hỏi hiện ra, Huỷ thì không ghi gì; "Bỏ hết" → PDF có 30 − 11 = 19 trang (đọc lại bằng mupdf).
   - Ctrl+Z khôi phục nhãn.
   - Không trang nào biến mất khỏi "Tất cả" trước khi lưu (đếm ô = 30).
   - Bóc tách: thư mục có 5 PDF cũ, lưu 3 PDF mới, Bóc tách giả đã chọn loại + mô hình giả → `bat_dau` nhận đúng 3 chỉ số. Chưa chọn → toast, không chạy. Ô tắt → ở lại Scan Canon (về D1).
   - Đơn vị: `nhan_tu_scan` ánh xạ đường dẫn → chỉ số so khớp cả NFC / NFD (`chung::duong_dan::nfc` `R/chung/duong_dan.rs:30`).
2. Code.
3. **Checklist máy thật** (Windows + G1130, và Mac nếu go):
   - 50 tờ hai mặt (20 mặt sau trắng, 3 trang chỉ có số trang / dấu mờ).
   - Mọi mặt trắng hiện ở Nghi trắng; trang chỉ có số trang thì đúng là Nghi hoặc Nội dung (ghi vào báo cáo để chỉnh ngưỡng).
   - Lưu ra PDF đúng số trang.
   - Bật Bóc tách → chạy với mô hình thật trên 3 PDF.

## Tests
- `chuc_nang::scan_canon::gui::tests::*` mới (≥ 7) + test đơn vị Bóc tách `nhan_tu_scan` + toàn bộ test Bóc tách hiện có (`R/app/tests/boc_tach.rs`) xanh.

## Success criteria
- Test xanh. Checklist máy thật đạt. Số trang PDF = số trang C + số trang chưa nghi.

## Risks
- Duplex một mặt làm ~50 % trang là trắng, duyệt từng trang mệt: có "Xác nhận tất cả là trắng" cho trang máy chắc (`Trang`). Trang "Nghi" vẫn phải xem.
- Sửa Bóc tách gây hồi quy: chỉ thêm field + một nhánh khi `cho_tu_scan` có giá trị; test Bóc tách hiện có là lưới an toàn. Rollback: bỏ nhánh, ô Bóc tách trong hộp Lưu ẩn đi.
