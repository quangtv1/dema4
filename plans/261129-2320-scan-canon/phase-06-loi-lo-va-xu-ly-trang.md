# Phase 06 — Lõi lô: chạy tiến trình con, xử lý trang, dò trắng, lô tạm + khôi phục (14h)

## Overview
Phần nằm giữa backend và giao diện:
- `ChayTienTrinh` spawn con, đọc stdout từng dòng, gửi `dung`, có hết thời gian chờ và kill.
- `xu_ly_trang` giải JPEG, tạo ảnh nhỏ, dò trắng.
- `Lo` là lô tạm bền vững: `lo.json` + thư mục trang, khôi phục sau crash.

Theo mẫu luồng nền có sẵn (`Sender<SuKien>` + `AtomicBool` + `ctx.request_repaint()`, như `R/chung/pdf/dem.rs`).

## Requirements
- Dò trắng dùng `chung::phan_tich::chi_so_trang::{tinh_chi_so, phan_loai, LoaiTrang}` (`R/chung/phan_tich/chi_so_trang.rs:43,55`). Ngưỡng lấy từ `HoSoQuet`, mặc định bằng `CauHinhPhanTich::default()` (`nguong_trang 0.01`, `nguong_nghi 0.032`; `R/chung/phan_tich/phan_tich_trang.rs:27-28`). Ảnh đưa vào dò là ảnh đã thu nhỏ về ~100 dpi, như `phan_tich_trang` (`:108-111`).
- Giải JPEG: ưu tiên `mupdf::Image::from_bytes` + chuyển pixmap (không thêm crate). Nếu API không có hoặc chậm hơn 60 ms / trang ở 300 dpi Màu thì thêm `zune-jpeg = "0.5"` (đã có trong `Cargo.lock` qua `tiff`). Chốt bằng đo trong phase này.
- Ảnh nhỏ: xám, cạnh dài `CANH_ANH_NHO = 165` (`phan_tich_trang.rs:35`), giữ trong RAM (~20 KB / trang), đẩy vào `giao_dien::anh_nho::AnhNho::them_anh_xam` (`R/giao_dien/anh_nho.rs:149`).
- Thứ tự trang: theo số trong tên file (`p%06d`), **không** theo thứ tự xử lý xong. Rayon xử lý song song nên có thể xong lệch thứ tự.
- Hàng đợi xử lý có giới hạn: rayon `ThreadPool` riêng, số luồng = min(4, số nhân − 1). Đo độ dài hàng đợi để hiện ở UI (chứng minh app không phải nút nghẽn).
- Hết thời gian chờ: không có sự kiện trong 60 s khi đang nạp → kill con, `LoiQuet::Treo`. Sau `dung` 10 s mà con chưa thoát → kill.
- Lô tạm ở `<goc_du_lieu()>/scan_canon/<mã lô>/` (`R/chung/du_lieu_an.rs:75`). `lo.json` ghi bằng `chung::ghi_file::ghi_an_toan` (`R/chung/ghi_file.rs:7`), gộp ghi tối đa 1 lần / giây.
- Kiểm chỗ trống ≥ 2 GB trước khi quét. Repo chưa có hàm hỏi chỗ trống ổ đĩa (`R/chung/phan_tich/dung_luong.rs` chỉ đọc dung lượng ảnh trong PDF, `:60`), nên viết hàm nhỏ `cho_trong(p)` trong `SC/loi/lo.rs`: macOS dùng `statvfs` qua lệnh `df -k` (không thêm crate), Windows dùng `GetDiskFreeSpaceExW` (`windows-sys`).
- Tab Dữ liệu của Cấu hình không được xoá lô chưa lưu. "Dọn dữ liệu cũ" chỉ bỏ bản ghi trong kho (`R/chuc_nang/cau_hinh/gui/du_lieu.rs:128`), không xoá thư mục. Riêng "Xoá cache phân tích" phải kiểm xem có xoá cả thư mục con của gốc dữ liệu không; nếu có thì loại `scan_canon/` ra (sửa ở phase 07).

## Files
| File | Việc |
|---|---|
| `SC/loi/tien_trinh.rs` | `ChayTienTrinh::bat_dau(may: &dyn MayQuet, tb, ch, lo: &Path, so_dau) -> Result<Self, LoiQuet>`; luồng đọc stdout; `dung()`; `Drop` = kill nếu còn sống (không để tiến trình mồ côi); hết thời gian chờ |
| `SC/loi/trang.rs` | `xu_ly_trang(jpeg: &Path, nguong) -> Result<KetQuaTrang { anh_nho, chi_so, loai, rong, cao, dpi }, String>` |
| `SC/loi/lo.rs` | `Lo { ma, thu_muc, trang: Vec<TrangLo { tep, mat, loai_may, nhan: Option<Nhan>, lan_nap }>, ho_so }`, `Nhan {Trang, NoiDung}`; `moi`, `ghi`, `doc`, `tim_lo_chua_luu() -> Vec<TomTatLo>`, `xoa`; `chon_trang_xuat()`; `chua_xac_nhan()` |
| `SC/loi/may_quet.rs` | thêm `SuKien` cho UI (`Trang(idx, KetQuaTrang)`, `Loi`, `Xong`, `HangDoi(n)`) nếu 01 chưa có |

## Steps
1. **Test trước:**
   - `trang`: JPEG trắng tinh → `Trang`; trang chỉ có số trang nhỏ ở góc → `NghiTrang` hoặc `NoiDung` theo ngưỡng (chốt bằng ảnh mẫu tạo trong test); trang chữ → `NoiDung`.
   - `lo`: ghi rồi đọc khớp nhau; `lo.json` hỏng một nửa → bỏ, trang lấy theo file `p*.jpg` có trên đĩa (khôi phục tối đa); `chon_trang_xuat` bỏ đúng trang `Nhan::Trang`, giữ trang `None` + loại máy `NoiDung`; `chua_xac_nhan` đếm trang máy nghi mà chưa gán nhãn.
   - `tien_trinh`: dùng chính binary test làm tiến trình con. `current_exe()` + `--exact <test trợ giúp> --ignored --nocapture` + biến môi trường `SC_CON_GIA=1`, để test trợ giúp in dòng giao thức từ `MayQuetGia`. Kiểm: nhận đủ N trang theo đúng thứ tự; `dung` dừng; con im lặng quá hết thời gian chờ (rút xuống 1 s trong test) → `Treo` + con bị kill; `Drop` kill con.
2. Code cho tới khi xanh.
3. Đo `xu_ly_trang` trên JPEG 300 dpi A4 Màu (ảnh sinh trong test `#[ignore]` đo): ghi ms / trang vào báo cáo phase, chốt mupdf hay zune-jpeg.

## Tests
- `chuc_nang::scan_canon::loi::{trang,lo,tien_trinh}::tests::*` (≥ 14), chạy trên macOS và Windows CI.

## Success criteria
- Test xanh trên hai HĐH.
- Xử lý trang ≤ 60 ms / trang (300 dpi Màu, một luồng, máy dev). Với 4 luồng, mức này đủ cho > 260 ảnh / phút.
- Test kill xác nhận không còn tiến trình con sau `Drop`.

## Risks
- Test dùng chính binary test làm tiến trình con không ổn định trên Windows CI: dự phòng tách giao thức ra (đọc từ `impl BufRead`) rồi test bằng dữ liệu trong bộ nhớ, giữ một test tiến trình thật `#[ignore]` chạy tay.
- Ngưỡng dò trắng của Tách (PDF render 100 dpi) khác ảnh JPEG trực tiếp từ máy scan, vì nhiễu nền giấy: chỉnh ngưỡng mặc định ở phase 13 bằng ảnh thật. Ngưỡng cho sửa trong Cấu hình (phase 11).
- Rollback: file riêng của `SC/`.
