# Kết quả kiểm thử tổng + tài liệu (nhánh `xg-p10`)

Số liệu thô: `/private/tmp/claude-501/-Users-quangtv-Library-CloudStorage-GoogleDrive-quangtv-huce-edu-vn-Shared-drives-SaoMaiV2-App-0--App-SoHoa-App-h--tr--S--ho---script-54-dema4/04ce1495-321c-400d-9fce-a12efe88d787/scratchpad/tai/r_cuoi/` (TSV, `*_tong.txt`, `tong_hop.md`, `anh/`).

## Tiêu chí hoàn thành

| # | Tiêu chí | Kết quả | Bằng chứng |
|---|---|---|---|
| 1 | `cargo test --release` xanh, clippy không cảnh báo mới | Đạt | 568 passed, 0 failed, 66 ignored. `clippy --release --all-targets`: 16 cảnh báo, tất cả có sẵn ở file không đụng tới (`doi_chieu`, `hinh_thai`, `kho`, `ai`, `license/tests`, `anh`, `mau`, `mo_hinh`) hoặc dòng cũ của `gui/tests.rs:89,200`; cảnh báo `type_complexity` do test mới gây ra đã sửa |
| 2 | Kho: bản 1/2 đọc được; không dữ liệu mới = đúng byte; `ma_cau_hinh` không thao tác = mã cũ; số khai vượt số byte bị bỏ | Đạt | Test có sẵn ở `loi/kho.rs`: `ban_1_van_doc_va_doi_sang_muc_xoa`, `thu_muc_cu_mo_lai_khong_them_dai_cat_va_ma_khong_doi`, `kho_luu_vung_cat_va_thao_tac_ban_cu_van_doc_vung_xoa`, `so_khai_bao_vuot_so_byte_con_lai_bi_bo_khong_cap_bo_nho`, `khong_con_gioi_han_500_vung_800_vung_luu_doc_duoc` — đều xanh |
| 3 | TSV `xoa_ghim` + `tach` trùng byte mốc; trang/s lệch ≤ 5 % | Đạt | `xoa_ghim` 10 000 file: `cmp` với mốc = trùng byte; 325,6 trang/s (mốc 219,8: nhanh hơn do máy rảnh hơn lúc chụp mốc, không chậm). `tach` 10 000 file đã trùng byte ở nhánh tích hợp (theo yêu cầu, không làm lại); thêm: tập con 1 000 file, TSV `tach` bản `main` = nhánh này, phân tích 100,5 s vs 100,7 s |
| 4 | Chỉ xoay → /Rotate mới, băm ảnh nhúng = nguồn; chỉ cắt → CropBox, băm ảnh = nguồn; trang gán Trắng không có trong file ra | Đạt | Tải 10 000 file: `xoa_ghim_chi_xoay` (0 trang vẽ, /Rotate = nguồn + góc, băm ảnh từng trang = nguồn) và `xoa_ghim_chi_cat` (0 trang vẽ, khổ = 97 %, băm ảnh = nguồn) — 0 file sai ngoài 6 file PDF cụt (xem "Còn lại"). Unit: `chi_xoay_chep_trang_giu_anh_nhung…`, `chi_cat_dat_khung_dung…` (4 góc × UserUnit × hộp phụ), `chi_cat_giu_anh_nhung_va_chu_vector`, `trang_gan_trang_bi_bo_thu_tu_trang_ra_dung…`, gui `con_nghi_chua_duyet_chan…bo_trang_trang` |
| 5 | Xoay / nghiêng chung áp mọi file đã tick; Trang chọn thắng chung | Đạt | gui `chay_that_xoay_chung_ap_moi_file_da_tick_trang_chon_thang…` (chạy thật 3 file, 1 bỏ tick); tải `xoa_ghim_chi_xoay` / `crop_xoay`: Trang chọn trang 1 (180° / khung giữ / nghiêng) thắng Mọi trang 90° trên 9 807 file |
| 6 | Thư mục cũ mở lại: không dải cắt, kết quả cũ vẫn "đã xoá" | Đạt | Test mới gui `thu_muc_chi_co_vung_xoa_mo_lai_khong_dai_cat_ket_qua_cu_van_da_xoa` (ghi thư mục chỉ có vùng xoá → chạy → mở lại màn mới: vùng đúng cũ, không Cat / thao tác, `DaXoa{dung_cau_hinh:true}`, `can_chay` rỗng); kho: `thu_muc_cu_mo_lai_khong_them_dai_cat_va_ma_khong_doi` |
| 7 | File 200 trang × 4 mép (800 vùng): lưu / mở lại / chạy, không giới hạn | Đạt | Test mới gui `file_200_trang_chon_het_bat_4_mep_800_vung_luu_mo_lai_va_chay_duoc` (Tab → Crop, Ctrl+A, bấm 4 mép → 800 vùng → `ghi_ngay` → mở lại 800 → chạy → 200 trang, mỗi trang × 0,94); có sẵn: khung hình < 16 ms với 800 vùng, kho 800 khứ hồi |
| 8 | Scan hướng: có sẵn kết quả Tách → 0 vẽ / 0 mô hình; lượt 2 → 0 / 0; lượt 1 ≤ Phân tích Tách | Đạt (phần "có sẵn kết quả Tách" chỉ ở unit test) | Tải `xoa_ghim_quet`, gốc dữ liệu trống: lượt 2 `can_quet=0 da_quet=0` (0,22 s / 2 000 file; 0,07 s / 1 000 file), kho Tách `dung_luong` không đổi (assert). Lượt 1: 49,6 s vs Phân tích Tách `main` 100,5 s cùng 1 000 file (nhanh gấp 2,0×; 128,1 vs 63,2 trang/s). Có sẵn kết quả Tách → 0 / 0: unit `quet.rs` (không chạy lại trên 10k) |
| 9 | Còn Nghi trên file đã Scan → "Chưa thực hiện được"; chưa Scan không chặn | Đạt | gui `chi_chan_thuc_hien_khi_file_da_scan_huong_o_xoa_ghim`, `con_nghi_chua_duyet_chan_thuc_hien_duyet_xong_thi_chay…` |
| 10 | Ảnh chụp 1900 / 1700 / 1500 / 1300 px khớp bố cục | Đạt (xem mắt, có 1 lưu ý) | 8 ảnh `anh/xg-{xoa-ghim,crop}-{1900,1700,1500,1300}.png` (harness GPU chạy được). Thanh 1 hàng, không nút chồng nhau ở cả 4 bề rộng; ở 1900 nhãn "Xoá vẽ" và "Scan hướng" sát nhau (không chồng). Chưa đặt cạnh prototype từng điểm ảnh |

## Số đo tải (10 000 file / 64 734 trang trừ khi ghi khác; chi tiết `tong_hop.md`)

| Test | Thời gian | trang/s | Trang vẽ | RSS đỉnh / footprint |
|---|---|---|---|---|
| xoa_ghim (mặc định) | 198,8 s | 325,6 | 64 734 | 3,01 GB / 0,70 GB |
| xoa_ghim_crop_xoay | 379,8 s | 170,4 | 64 734 | 3,22 GB / 0,77 GB (+10 % footprint) |
| xoa_ghim_chi_cat | 94,6 s | 684,5 | 0 | 0,27 GB |
| xoa_ghim_chi_xoay | 90,0 s | 719,4 | 0 | 0,25 GB |
| xoa_ghim_quet 2 000 file (13 052 trang) | lượt 1 115,3 s; lượt 2 0,22 s | 113,2 | — | footprint 1,30 GB |
| xoa_ghim_quet 1 000 file (6 356 trang) | lượt 1 49,6 s; lượt 2 0,07 s | 128,1 | — | 1,19 GB |
| tach `main` 1 000 file | 100,5 s | 63,2 | — | 1,33 GB |
| tach nhánh này 1 000 file | 100,7 s | 63,1 | — | 1,56 GB |

- `crop_xoay`: mọi trang qua đường vẽ lại (có vùng xoá), kiểm từng file ra: số trang, đếm xoay / cắt / nghiêng, khổ ±1 % (≥ 2 pt), /Rotate = 0 — 0 sai, 0 panic, lỗi = 193 (đúng mốc). Nghiêng chỉ 1 trang mỗi file nên lô không hạ; RSS đỉnh gần như không đổi so với `xoa_ghim`. Chưa đo trường hợp nghiêng mọi trang của file lớn.
- Lỗi chép trang 199 so với 193: xem "Còn lại" mục 2.
- Người rà soát chạy song song, RAM đầy + swap 6,6 GB: đợt `tach` 10 000 file trên nhánh bị hủy sau ~1 giờ (không dùng); `DEMA4_TAI_GIOI_HAN` không áp cho `::tach` (phân tích cả thư mục) nên so sánh dùng thư mục con 1 000 file sao bằng `cp -c`.
- Gốc dữ liệu trống: ở `cfg(test)` kho nằm ở `<TMPDIR>/dema4_test_<pid>/sm-dema4`, không phải `$HOME/Library/Application Support` — nên không cần đổi HOME; test khẳng định `ket_qua_da_co` rỗng trước lượt 1.

## Đã làm

- `dema4_rs/src/kiem_thu_tai.rs`: thêm `xoa_ghim_crop_xoay`, `xoa_ghim_chi_cat`, `xoa_ghim_chi_xoay`, `xoa_ghim_quet` (`#[ignore]`, cùng biến môi trường); chú thích đầu file cập nhật.
- `xoa_ghim/gui/tests.rs`: 2 test mới (800 vùng ở mức màn hình; thư mục cũ mở lại).
- `app/tests/chup.rs`: `chup_xoa_ghim_rong` (1900 / 1700), `chup_xoa_ghim_hep` (1500 / 1300), mỗi cái cả Xóa ghim và Crop.
- `docs/system-architecture.md`: cây thư mục (`chung/phan_tich`, 5 thành phần `giao_dien`, nội dung `xoa_ghim`), quy tắc phụ thuộc, bảng ngoại lệ (dòng `cache_trang → tach_van_ban` và `cau_hinh_phan_tich` đã hết; còn `Nhan`, `Xoay`, `BangNhan`; thêm `KieuGhi` trong `cau_hinh.rs`), số test, kiểm thử tải. `code-standards.md` không cần sửa.
- `docs/huong-dan/tao-huong-dan.js` (chương 7): Crop / Tab, thứ tự xử lý, phạm vi + Trang chọn + ưu tiên, phím R / Shift+R / `[ ]` / 0 / Alt+←→, Frame, mép 3 %, khổ đổi (Đếm A4), CropBox giữ nội dung ẩn, > 500 vùng ở bản cũ, Scan hướng, Nghi trắng / Nghi xoay, hộp Thực hiện, trang Trắng; đổi tên nút "Xóa ghim (n)" → "Thực hiện (n)" và dòng "bật sẵn góc" (thư mục mới chưa có vùng); dòng sự cố mới; lịch sử 1.5. `node --check` đạt. **Chưa tạo lại `.docx`** (cần `npm i docx` + ảnh chụp mới) và chưa đổi `PHIEN_BAN`.
- Trợ giúp trong app (`gui/hop.rs` `THAO_TAC`): đối chiếu với code (phím B / C / Enter, Xoay thử → Đúng rồi, Space, `[ ]`, Alt+←→, Thực hiện) — khớp, không sửa.

## Lỗi thật đã sửa

Không có lỗi sản phẩm cần sửa trong phạm vi chạy. Hai sai sót của chính test mới được sửa khi chạy: (a) kỳ vọng "1 trang nghiêng" sai với 48 file 0 trang; (b) `type_complexity`.

## Còn lại / cần quyết định

1. **Tự chỉnh nghiêng chưa có công tắc giao diện.** `TuyChon.tu_nghieng` (lõi xuất, đo nghiêng, kho `NGHIENG`, mã cấu hình) hoàn chỉnh và có test, nhưng không màn / cấu hình nào đặt nó = true → không với tới từ app (chương trình / tài liệu không mô tả tính năng này, đã bỏ khỏi hướng dẫn). Cần quyết: thêm ô trong Cấu hình › Xóa ghim (thẻ theo thư mục) hay bỏ.
2. **6 / 10 000 file PDF cụt** (thiếu object, vd `Công văn 01/Hộp 0030/00151/015171.pdf`): đường vẽ lại cho ra file, đường chép trang (chỉ xoay / chỉ cắt) báo "MuPDF error, code: 4, source object number out of range" (báo lỗi rõ, không im lặng; cùng hành vi file cụt + vùng chỉ trên vài trang ở bản cũ). Tuỳ chọn: giữ nguyên, hoặc dịch lỗi sang thông báo "File PDF hỏng…", hoặc rơi về vẽ lại khi chép lỗi (kết quả thành ảnh).
3. Không đo: nghiêng mọi trang cả file lớn (RSS), Scan khi kho Tách đã có sẵn kết quả trên 10k (chỉ unit), `tach` 10 000 file lại trên nhánh cuối (theo yêu cầu).
4. `.docx` hướng dẫn chưa tái sinh; ảnh `docs/huong-dan/anh` chưa có ảnh Crop / Nghi của Xóa ghim.
5. Mức chồng nhãn ở 1900 px (xem tiêu chí 10) — thẩm mỹ, chưa sửa vì UI đã chốt.
