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
