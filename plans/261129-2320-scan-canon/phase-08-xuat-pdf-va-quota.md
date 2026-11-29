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

## Trạng thái: completed (30/11/2026)
- [x] 16 test mới (`xuat` 15 + 1 đo tốc độ `#[ignore]`, `ghi_anh` 1); `cargo test --release` đủ: 865 xanh (71 ignored) trên macOS; tập con CI Tách 120 xanh (gồm `chung::pdf::ghi_anh` và bộ Xóa ghim); `chuc_nang::scan_canon` 111 xanh; clippy sạch.
- [x] 500 trang JPEG ~247 KB (PDF 123 MB) ghép trong 0,12 s trên máy dev (ngưỡng ≤ 5 s).
- [x] `grep -rn "fn them_trang_anh" dema4_rs/src` ra đúng 1 kết quả (`chung/pdf/ghi_anh.rs`); thân hàm giữ nguyên, Xóa ghim gọi lại bằng `use`, bộ test Xóa ghim xanh.
- [x] Cỡ PDF ≈ tổng JPEG (≤ +2 % + 3 KB khung PDF) và đọc lại đúng số trang, đúng khổ.

Quyết định / sai khác:
- **Chữ ký:** `chia(lo, ho_so) -> Vec<NhomFile { giu: Vec<PathBuf>, thuoc: Vec<String> }>` (`thuoc` gồm cả trang B của nhóm để xoá khỏi lô); `ghi_pdf(nhom, thu_muc, tien_to, dpi_ho_so, dung) -> Result<(PathBuf, ThongKe), String>` (thêm thư mục, tiền tố, dpi vì không có `ho_so` trong tham số của brief); `xuat_lo(lo, ho_so, cap_luot, xong_luot, dung, gui) -> KetQuaXuat` đúng theo phase, thêm `so_trang`, `tep_da_xuat`, `xong_het`, `tinh_trang()` ("N file · M trang") để màn Gần đây dùng.
- **Hàm bọc cho UI:** `xuat_nen(lo, ho_so, cap_luot: Arc<..>, xong_luot: Arc<..>, danh_thuc) -> XuatNen { nhan: Receiver<SuKienXuat>, huy() }` chạy ghi PDF và xin lượt ở luồng nền; kiểm nghi trắng và chia nhóm ở luồng gọi. `ap_ket_qua_vao_lo(&mut Lo, &KetQuaXuat)`: xuất hết thì xoá lô tạm, xuất dở thì bỏ trang đã xuất (cả file ảnh) rồi ghi lại `lo.json`.
- **dpi trang:** lô không lưu dpi do máy báo (sự kiện trang chỉ dùng lúc quét), nên lấy mật độ JFIF khi hợp lý (đơn vị dpi, hai trục bằng nhau, 100..=1200; 72 bị loại vì là mặc định của nhiều thư viện), không thì dpi hồ sơ.
- **Không ghi đè:** `ghi_an_toan` đổi tên đè nên không dùng; viết `ghi_khong_de` (file tạm `.scan.tmp` → `hard_link` chỉ thành công khi đích chưa có; ổ không hỗ trợ liên kết cứng thì kiểm tồn tại rồi đổi tên). Đích đã có thì thử số kế tiếp (tối đa 50 lần). So tên không phân biệt hoa thường (`SCAN_0008.pdf` cũng chiếm số 8) vì ổ Windows / macOS mặc định không phân biệt.
- Tiền tố trống → `scan_<yyyyMMdd>`; hồ sơ mặc định vẫn là `scan` nên tên thường là `scan_0001.pdf`.
- Nhóm toàn trang B bỏ qua (không PDF, không lượt); trang của nhóm đó ở lại trong lô cho tới khi lô bị xoá (không ảnh hưởng PDF).
- Hủy: kiểm giữa các trang của PDF đang dựng và trước mỗi nhóm; PDF đang dựng dở bỏ (chưa xin lượt thì không có gì để hoàn; đã xin thì `xong_luot(false)`).
- Thử với trạm thật (quota 3 PDF ra +3 trong `license_so_luot.json`) chưa làm: test đơn vị dùng closure; việc của nghiệm thu.
- Việc cho phase sau: màn quét gọi `xuat_nen` với `cap_luot = || license.bat_dau(ChucNang::ScanCanon)` và `xong_luot = |l, ok| license.ket_thuc(l, ok)`, sau đó `ap_ket_qua_vao_lo`, thêm dòng Gần đây từ `tinh_trang()`, hiện `HopLicense` khi `dung_vi` có; bỏ `#[allow(dead_code)]` trên `mod loi`.
