# Phase 08 — Xuất PDF + chia file + quota mỗi PDF (10h)

## Overview
Phase này đi từ `Lo` (trang + nhãn) tới một hoặc nhiều PDF trong thư mục đích. JPEG được ghép nguyên khối, không nén lại, nên nhanh và không giảm chất lượng. Có chia file theo hồ sơ, đặt tên không ghi đè, ghi an toàn. Mỗi PDF trừ 1 lượt license. Xuất chạy ở luồng nền, có tiến độ và nút hủy.

## Requirements
- **DRY:** chuyển `them_trang_anh` (`R/chuc_nang/xoa_ghim/loi/xuat.rs:140-160`, hiện là `fn` riêng) sang `R/chung/pdf/ghi_anh.rs` dạng `pub fn them_trang_anh(...)`. Xóa ghim gọi lại bằng `use`. Thân hàm giữ nguyên, test Xóa ghim là lưới an toàn.
- Ảnh vào PDF: `mupdf::Image::from_bytes(jpeg)` (như `xuat.rs:124`). MuPDF giữ luồng DCT, không giải nén. Test kiểm cỡ PDF ≈ tổng cỡ JPEG (+ ≤ 2 %).
- Khổ trang (pt) = px / dpi × 72, dpi lấy từ sự kiện `trang` (DS báo) hoặc mật độ JFIF. Nếu cả hai không có thì dùng dpi của hồ sơ.
- Chia file:
  - `MoiLanNap`: mỗi `lan_nap` (một lần bấm Quét / Quét tiếp) ra một PDF.
  - `GopToiKhiLuu`: cả lô ra một PDF.
  - Lần nạp mà mọi trang đều bị loại (B) thì không tạo PDF và không trừ lượt.
- Tên: `<tiền tố>_<NNNN>.pdf`. `NNNN` là số nhỏ nhất ≥ (số lớn nhất đang có trong thư mục + 1), nên **không ghi đè** file có sẵn. Tiền tố mặc định `scan_<yyyyMMdd>`. Lọc ký tự cấm trên Windows.
- Ghi: `chung::ghi_file::ghi_an_toan` (`R/chung/ghi_file.rs:7`): file tạm rồi đổi tên.
- **Quota (quyết định 7)**, mỗi PDF:
  1. `license.bat_dau(ChucNang::ScanCanon)` (`R/chung/license.rs:513`).
  2. Ghi.
  3. `license.ket_thuc(&lan, true)`. Ghi lỗi thì `ket_thuc(&lan, false)` (hoàn lượt).
  - `bat_dau` trả `Err(qd)` thì dừng xuất, trả danh sách PDF đã ghi + `qd` để UI hiện `HopLicense`. Lô tạm **giữ nguyên** các trang chưa xuất.
  - `bat_dau` có thể chờ trạm tới 20 s (`:518-521`), nên gọi trên luồng xuất, không gọi trên UI.
- Sau khi xuất xong hết: xoá lô tạm; thêm Gần đây (thư mục đích, `TinhTrang` "N file · M trang"). Xuất xong một phần: xoá khỏi lô những trang đã xuất, lô còn lại để lần sau.

## Files
| File | Việc |
|---|---|
| `R/chung/pdf/ghi_anh.rs` | **tạo**: `them_trang_anh` chuyển từ Xóa ghim |
| `R/chung/pdf.rs` | `pub mod ghi_anh;` |
| `R/chuc_nang/xoa_ghim/loi/xuat.rs` | bỏ thân `them_trang_anh`, `use crate::chung::pdf::ghi_anh::them_trang_anh` |
| `SC/loi/xuat.rs` | `chia(lo, ho_so) -> Vec<NhomFile>`; `ten_tiep(thu_muc, tien_to) -> PathBuf`; `ghi_pdf(nhom, ra, dung) -> Result<ThongKe, String>`; `xuat_lo(lo, ho_so, cap_luot: &dyn Fn() -> Result<LanChay, QuyetDinh>, xong_luot: &dyn Fn(&LanChay, bool), dung, gui) -> KetQuaXuat { da_ghi: Vec<PathBuf>, dung_vi: Option<QuyetDinh>, loi: Option<String> }` |

`cap_luot` / `xong_luot` là closure, để test không cần dựng `KiemTra` (app truyền `|| license.bat_dau(ScanCanon)`).

## Steps
1. **Test trước:**
   - `chia`: 3 lần nạp, `MoiLanNap` → 3 nhóm; lần 2 toàn trang B → 2 nhóm; `GopToiKhiLuu` → 1; trang B bị loại; trang Nghi chưa xác nhận **không** vào được `xuat_lo` (UI chặn trước, test khẳng định `xuat_lo` trả lỗi nếu còn `chua_xac_nhan > 0`).
   - `ten_tiep`: thư mục rỗng → `_0001`; có `_0001`, `_0007` → `_0008`; tiền tố có `:` / `?` → thay bằng `_`.
   - `ghi_pdf`: 3 JPEG → PDF 3 trang, mupdf đọc lại được, khổ trang đúng theo dpi, cỡ file ≈ tổng JPEG.
   - Quota: 3 nhóm → `cap_luot` gọi 3 lần, `xong_luot(true)` 3 lần; `cap_luot` lần 2 trả `Err(HetLuot)` → 1 file ghi, `dung_vi = Some`, lô còn trang của nhóm 2–3; ghi lỗi (thư mục chỉ đọc) → `xong_luot(false)`.
   - Test Xóa ghim hiện có (`xoa_ghim::loi::xuat::tests`) xanh sau khi chuyển hàm.
2. Code.

## Tests
- `chuc_nang::scan_canon::loi::xuat::tests::*` (≥ 10) + `chung::pdf::ghi_anh::tests` + bộ Xóa ghim.

## Success criteria
- Test xanh. 500 trang JPEG (~300 KB mỗi trang) ghép ≤ 5 s trên máy dev.
- Không còn bản thứ hai của `them_trang_anh` (`grep -rn "fn them_trang_anh" dema4_rs/src` ra đúng 1 kết quả).

## Risks
- Chuyển hàm làm hỏng Xóa ghim: thân giữ nguyên + bộ test Xóa ghim. Rollback: trả hàm về chỗ cũ.
- JPEG CMYK hoặc progressive từ DS: mupdf vẫn nhúng được (DCTDecode). Test với một ảnh progressive.
- Hai app cùng ghi một thư mục đích: `ten_tiep` + đổi tên kiểu nguyên tử. Nếu file đích đã xuất hiện lúc đổi tên thì thử số kế tiếp (không ghi đè).
