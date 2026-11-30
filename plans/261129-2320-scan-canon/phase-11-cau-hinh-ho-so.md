# Phase 11 — Cấu hình › Scan Canon + sửa hồ sơ quét (8h)

## Overview
Tab Cấu hình › Scan Canon gồm 3 khu vực:
- danh sách hồ sơ quét (thêm / nhân bản / đổi tên / xoá / đặt mặc định);
- form sửa hồ sơ;
- ngưỡng Trắng / Nghi trắng (thanh trượt như Tách).

Ngoài ra màn quét có nút "Sửa hồ sơ…" mở đúng tab này (mẫu `mo_cau_hinh(.., TabCauHinh::X)` `R/app/mod.rs:488`).

## Requirements
- Trường của form: Tên; Máy (chọn từ `liet_ke`, hoặc "Máy đầu tiên tìm thấy"); dpi (150 / 200 / 300 / 400 / 600); Màu / Xám; Một mặt / Hai mặt; Chất lượng JPEG (50–95); Chỉnh nghiêng; Tự cắt khổ; Phát hiện nạp chồng; Dò trang trắng; Thư mục đích (chọn thư mục ở luồng nền, `chon_thu_muc_nen` `R/giao_dien/chon_thu_muc.rs:16`); Tiền tố tên; Chia file; Mở Bóc tách sau khi lưu.
- Tuỳ chọn mà máy đang chọn không hỗ trợ (theo `BaoCaoCap` của lần liệt kê gần nhất) thì hiện mờ, kèm ghi chú "Máy không hỗ trợ".
- Mỗi tuỳ chọn có dòng gợi ý ngắn. Riêng "Dò trang trắng": "Trang trắng không bị bỏ ngay, mà vào tab Nghi trắng để bạn xác nhận".
- Ngưỡng dùng thanh `R/chuc_nang/cau_hinh/gui/thanh_nguong.rs` (đã có cho Tách).
- Có Lưu / Huỷ thay đổi / Khôi phục mặc định và chấm "còn thay đổi" như các tab khác (`hop_cau_hinh.rs:222`).
- Không cho xoá hồ sơ cuối cùng.

## Files
| File | Việc |
|---|---|
| `R/chuc_nang/cau_hinh/gui/hop_cau_hinh/than_scan.rs` | thân tab (stub từ phase 07) |
| `R/chuc_nang/cau_hinh/gui/hop_cau_hinh.rs` | chỉ nối trạng thái sửa của tab (`HopCauHinh` có bản sao `CauHinhScanCanon`), nếu phase 07 chưa làm |
| `SC/loi/ho_so.rs` | `nhan_ban`, `doi_ten` (tên không trùng), `xoa` (giữ ≥ 1) |

## Steps
1. **Test trước:**
   - `ho_so`: nhân bản thì tên thành "… (2)"; xoá hồ sơ cuối cùng bị từ chối; đổi tên trùng bị từ chối.
   - kittest:
     - mở Cấu hình › Scan Canon, đổi dpi rồi Lưu thì `cfg.scan_canon.ho_so_json` đổi;
     - Huỷ thì giữ nguyên;
     - "Khôi phục mặc định" về hồ sơ mặc định;
     - chấm cam hiện khi còn thay đổi chưa lưu;
     - tuỳ chọn không hỗ trợ thì mờ (`BaoCaoCap` giả).
2. Code.

## Tests
- `chuc_nang::cau_hinh` + `chuc_nang::scan_canon::loi::ho_so` (≥ 8 mới). Test Cấu hình hiện có xanh.

## Success criteria
- Test xanh. Đổi hồ sơ ở Cấu hình thì lần Quét sau dùng giá trị mới (kittest bằng `MayQuetGia` ghi lại `CauHinhQuet` nhận được).

## Risks
- Phình tab Cấu hình: chỉ đưa vào trường đã liệt kê. "Nâng cao" (ví dụ độ nhạy nạp chồng) không làm (YAGNI).
- Rollback: `than_scan.rs` về stub.

## Trạng thái: completed (30/11/2026)
- [x] Test mới: 6 test thuần `ho_so` (nhân bản, đổi tên, xoá, thêm, dịch chỉ số mặc định, `KhaNangMay` từ `BaoCaoCap`), 6 kittest tab Cấu hình › Scan Canon (khu vực và tuỳ chọn, nhân bản → JSON + chấm cam + Huỷ trả về, đặt mặc định và dịch khi xoá, khoá xoá hồ sơ cuối, đổi tên trùng bị từ chối, Khôi phục mặc định, tuỳ chọn máy không hỗ trợ mờ), 1 kittest màn quét (đổi hồ sơ thì lần Quét sau dùng giá trị mới). Ảnh chụp: `ss/scan/cau-hinh-scan.png` so với prototype.
- Nút "Sửa hồ sơ…" / "Tùy chỉnh…" của màn quét đã mở đúng tab từ phase trước.

Quyết định / sai khác:
- Thanh ngưỡng của Tách tách thành hàm dùng chung `ve_thanh_khoang` (`than_tach.rs`, Tách gọi qua bản bọc, hành vi giữ nguyên, test Tách xanh); tab Scan Canon dùng lại với ngưỡng riêng `sc_nguong_*` (mặc định 1,0 / 3,2 %). Không thêm ô gõ số cho ngưỡng.
- Ngưỡng là chung cho mọi hồ sơ (nằm trong `CauHinhScanCanon`), không theo hồ sơ.
- Ô Máy lấy danh sách từ lần liệt kê gần nhất của màn Scan Canon (`ManScanCanon::thiet_bi`), nạp khi mở Cấu hình; chưa liệt kê thì chỉ có "Máy đầu tiên tìm thấy" (và mã máy đã lưu, ghi "chưa thấy").
- **Mờ tuỳ chọn máy không hỗ trợ:** `KhaNangMay` + `tu_bao_cao(&BaoCaoCap)` đã có và có test, nhưng chưa có nguồn báo cáo thật (CAP chỉ biết khi đã quét trên máy thật), nên app luôn truyền "hỗ trợ hết". Nối nguồn khi kiểm thiết bị.
- Chất lượng JPEG dùng thanh trượt 50–95; thư mục đích sửa tay hoặc nút Chọn… (hộp chọn chạy luồng nền).
- Khôi phục mặc định về hai hồ sơ có sẵn (Màu, Xám) và ngưỡng mặc định; chấm "còn thay đổi" so JSON thô nên sửa rồi sửa lại về cũ vẫn còn chấm tới khi Huỷ / Lưu.
