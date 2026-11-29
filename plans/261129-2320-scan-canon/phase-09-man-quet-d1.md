# Phase 09 — Màn Scan Canon: D1 (hồ sơ, Gần đây, lô chưa lưu) + màn quét trực tiếp (18h)

## Overview
- **D1:** dải đầu "Scan Canon", hàng "Hồ sơ quét: [chọn ▾] · Máy: [tên / Chưa thấy máy] [Tìm lại]", nút **Quét**, Gần đây (thư mục đích đã lưu) và mục "Lô chưa lưu" ở đầu danh sách.
- **Màn quét:** thanh trên (Quét tiếp / Dừng / Lưu / Bỏ lô), số trang, tờ / phút trực tiếp, hàng đợi xử lý, lưới ảnh nhỏ cập nhật trực tiếp, thông báo lỗi (nạp chồng, hết giấy, treo) có nút "Quét tiếp".

Phần duyệt Nghi trắng + Lưu ở phase 10.

## Requirements
- Theo luồng D1 của v2.9.0: trong `ve`, theo thứ tự nhận việc nền → `if man_dau() { D1 } else { màn quét }` → hộp / toast. `man_dau()` = không có lô đang mở và không đang quét.
- Backend theo HĐH:
  - Windows: `MayQuetTwain`.
  - macOS: `MayQuetSane` nếu `sane::ho_tro()`, ngược lại D1 hiện ô ghi chú "Scan Canon chưa hỗ trợ trên macOS" và không có nút Quét.
  - Bản debug có thêm "Máy giả (thử)" (`MayQuetGia`) để thử giao diện không cần phần cứng.
- `liet_ke` chạy ở luồng nền khi mở màn và khi bấm "Tìm lại" (TWAIN mở DSM tốn ~1 s). UI không đứng.
- Bấm Quét:
  1. `license.quyet_dinh(ScanCanon)` (`R/chung/license.rs:506`). Không phải `Cho` thì hiện `HopLicense` ngay, để không quét xong rồi mới bị chặn.
  2. Kiểm chỗ trống.
  3. `Lo::moi` → `ChayTienTrinh::bat_dau`.
- Lưới: dùng `giao_dien::bo_chon::BoChon` (chọn kiểu Explorer, `R/giao_dien/bo_chon.rs:41`) và `giao_dien::anh_nho::AnhNho` (`:88`, đẩy ảnh bằng `them_anh_xam` `:149`). Ảnh bị LRU đẩy ra thì đẩy lại từ ảnh nhỏ trong RAM. Ô ảnh vẽ theo mẫu ô `.nxTile` của Xóa ghim nhưng **viết riêng** trong `SC/gui/luoi.rs`. Lưới Xóa ghim gắn chặt với `ManXoaGhim` (`R/chuc_nang/xoa_ghim/gui/luoi_trang.rs:67-148` là `pub(super)` method), nên không tổng quát hoá nó (tránh hồi quy Xóa ghim).
- Phóng to một trang (Space hoặc nhấp đúp): nạp JPEG gốc vào texture bậc lớn (giới hạn `SO_ANH_LON_TOI_DA` `:13`).
- Khôi phục: mục "Lô chưa lưu (N trang, <thời gian>)" có hai nút "Mở lại" và "Bỏ" (bỏ thì hỏi lại).
- Đóng app khi đang quét hoặc lô chưa lưu: hỏi (hook đã có từ phase 07).
- Gần đây: bấm dòng thì mở thư mục đích bằng `giao_dien::chon_thu_muc::mo_bang_he_dieu_hanh` (`R/giao_dien/chon_thu_muc.rs:9`).

## Files
| File | Việc |
|---|---|
| `SC/gui.rs` | `ManScanCanon` đầy đủ: trạng thái (`Option<Lo>`, `Option<ChayTienTrinh>`, `ds_thiet_bi`, `ho_so_chon`), `ve`, `man_dau`, `muc_gan_day`, `dang_ban` |
| `SC/gui/man_quet.rs` | thanh trên, thống kê trực tiếp, vùng thông báo lỗi |
| `SC/gui/luoi.rs` | lưới ảnh nhỏ, nhãn B / C trên ô (dùng ở phase 10), phóng to |
| `SC/gui/tests.rs` | kittest |

## Steps
1. **Test trước (kittest, `MayQuetGia`):**
   - D1 có "Hồ sơ quét", nút "Quét", "Cách làm", "Trang chủ" ở thanh đáy.
   - macOS no-go (giả lập `ho_tro = false`): có "chưa hỗ trợ trên macOS", không có nút Quét.
   - Quét giả 20 trang: lưới có 20 ô theo đúng thứ tự, bộ đếm 20, có hiện tờ / phút.
   - Sự kiện `NapChong` ở trang 12: dừng, có thông báo "Nạp chồng", 11 trang còn; "Quét tiếp" nối vào cùng lô thành 20 trang với `lan_nap` thứ 2.
   - Dừng: không thêm trang sau khi đã nhận `Xong`.
   - Có lô tạm trên đĩa: D1 hiện "Lô chưa lưu"; Mở lại thì lưới đủ trang; Bỏ thì hỏi rồi xoá thư mục.
   - Hết lượt (license giả trả `HetLuot`): bấm Quét hiện hộp license, không spawn tiến trình con.
2. Code UI. Mọi việc nặng (liệt kê, xử lý trang, xoá lô) chạy ở luồng nền.
3. Thử tay trên Windows và Mac với máy giả, sau đó với máy thật (chưa cần duyệt và lưu).

## Tests
- `chuc_nang::scan_canon::gui::tests::*` (≥ 8 kittest).

## Success criteria
- Kittest xanh. Quét giả 1.000 trang: khung hình ≤ 16 ms ở cửa sổ 1600×870 (đo bằng thời gian `ve` trong test `#[ignore]`), RAM tăng ≤ 60 MB.
- Máy thật (Windows): 200 tờ, lưới cập nhật trực tiếp, UI không đứng khi kéo cuộn.

## Risks
- Nhiều ảnh nhỏ làm RAM tăng: chỉ giữ ảnh xám 165 px (~20 KB / trang); texture có LRU.
- Thứ tự sự kiện lệch do rayon: chèn theo số trang, không theo thứ tự đến (test).
- Rollback: phase 07 đã có `ManScanCanon` tối thiểu; revert phase này thì về bản đó.
