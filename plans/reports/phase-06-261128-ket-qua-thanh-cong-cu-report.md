# Phase 06 — thanh công cụ 1 hàng, Trang chọn, phím, Cấu hình: kết quả

## Đã làm
- `xoa_ghim/gui/sua_vung.rs`: `CongCu {XoaGhim, Crop}`, `Muc {Chung(ApTrang), Rieng(Vec<u32>)}`, `hien_trong`. `BoVung`: `bat_tat(v, cat, muc, trang_xem)`, `co_vung`, `them_ve(khung, loai, &Muc)` (Giu thay khung cùng mức, mỗi trang chọn 1 vùng), `dat_thao_tac / xoay / dat_nghieng / nghieng_ve_0 / bien_doi / thao_tac()`, `doi_ap_trang` chuyển chung <-> riêng, `chi_vung_ve_cua / moi_vung_ve_cua(cong_cu)`; hoàn tác gồm cả thao tác xoay / nghiêng. Bỏ `PhamVi`.
- `gui/chon_trang.rs` (mới): bọc `giao_dien::bo_chon::BoChon` — bấm / Ctrl / Shift / Ctrl+A / Esc. Chọn >= 2 trang thì thao tác áp cả lựa chọn, ngược lại áp trang đang xem (trang xem đổi theo cuộn nên không buộc phải nằm trong lựa chọn). `ds_ve(t)` cho vùng vẽ.
- `gui/thanh_tren.rs`: thanh 1 hàng (công cụ 2 dòng, góc/mép, Vùng xoá/Bảo vệ hoặc Khung giữ + Frame ▾, phạm vi 2×2 + huy hiệu, AI layout, Nền trắng, Trái/Phải 90°, Nghiêng [−] thanh [+] ô số 0°, Xoá vẽ ‖ Hoàn tác, Cấu hình). 4 chế độ theo `content_rect().width()`: >=1840 nhãn, <=1839 icon, <=1549 gọn (bỏ ±), <=1345 chặt; cuộn ngang khi quá hẹp. `KhoCat` (bảng mm Frame). Gỡ Đầu vào / File đích / khối Vùng·Mức xoá / ⊕⊖ / thanh xoay rê chuột.
- `gui/thanh_mini.rs`: icon dùng chung (`Hinh`, `nut_kich`) + hàng mini theo công cụ.
- `gui/widget.rs`: `tron_huy_hieu`, `thanh_nghieng` (phi tuyến, vạch ±5 ±15 ±45, Shift 1° / Alt 5°, bấm đúp = 0), `o_so_thap_phan`; xoá widget không còn dùng.
- `gui.rs`: trạng thái (`cong_cu`, `pham_vi_nho` mỗi công cụ nhớ phạm vi — Crop mặc định Trang chọn, `chon_trang`, `kho_cat`…), phím: Tab, R / Shift+R, `[ ]`, `0`, Alt+←/→, Ctrl+A theo tiêu điểm, Esc 3 tầng. Khi biết số trang file: `kho::chuyen_vung_rieng_file` (vùng riêng cũ -> MotTrang) + `giu_trong`. `cau_hinh_xem` đưa thao tác vào mã.
- `the_cau_hinh.rs`: `CauHinhThuMuc.ghi: CauHinhGhi` — "Lưu kết quả" (Thư mục riêng + Chọn…/Mặc định, Cạnh file gốc, Ghi đè); thư mục đích trong nguồn bị từ chối. `chung/cau_hinh.rs`: `KieuBo {LuoiO, CaroCheo}` (`xg_kieu_bo`, file cũ -> LuoiO) + combo ở Hiển thị.
- `hop.rs` trợ giúp viết lại (bỏ ⊕, thanh xoay rê chuột; Crop = "bật mép: cắt 3 %"; thêm R, Alt+←/→, Trang chọn). `chay.rs`: nhãn "Thực hiện (N)", `da_sua` tính cả thao tác riêng.

## Lệch phạm vi sở hữu (nhỏ, cần để đạt yêu cầu / không thêm cảnh báo)
- `khung_trang.rs`: 3 chỗ trong `cot_anh_nho` (viền trang chọn, bấm kèm phím phụ -> `bam_trang`).
- `ve_vung.rs`: nhánh bấm chỗ trống trên trang Gốc -> `bam_trang`.
- `thiet_ke.rs`: xoá hằng không còn dùng.
- `dat_nghieng` lưu thẳng tổng (không tách "tay = tổng − tự động") vì `giai_trang` cho tay thắng tự động; phase tự chỉnh nghiêng tính lại hiển thị.
- `dat_khung` không tạo hàm riêng: `them_ve(.., Giu, muc)` làm việc đó.

## Điểm gọi để lại
- 07: Gốc / Đích vẽ trang đã xoay/nghiêng/cắt dùng `BoVung::bien_doi(trang) -> BienDoiTrang`; lọc vùng hiện theo công cụ `sua_vung::hien_trong(cong_cu, &Vung)` (Gốc hiện cả dải cắt kiểu vùng xoá tới lúc đó); `CauHinhXem` chưa có `thao_tac` (mã xem trước đã gồm `bo.thao_tac()`); tỉ lệ khung giữ theo `ManXoaGhim::kho_cat` + `KhoCat::mm()`; khớp ±1 mm -> tên khổ; thanh nổi Mức xoá dùng `bo.lay_mut(bo.chinh())`; Delete khung giữ qua `chi_vung_ve_cua(.., CongCu::Crop)`; kiểu tô `cfg.kieu_bo`; dòng trạng thái đáy.
- 04 / lõi: `chay.rs::bat_dau` vẫn gọi `lo::chay_voi(.., &bo.tm.vung, ..)` — chưa truyền `bo.tm.thao_tac`; `TinhTrangFile` chưa có thao tác riêng (nên `da_sua` file khác chưa tính xoay riêng).
- 08: Scan hướng / lọc Nghi chưa có; trợ giúp chưa có dòng Nghi.
- 09: hộp hỏi cũ giữ nguyên (`chay.rs hop_hoi_chay`); nút chạy `nut_chay` đổi nhãn.

## Kiểm thử
- Mới: `sua_vung` (bật/tắt theo mức, mép cắt, khung giữ, xoay chung/riêng, nghiêng, 200 trang × 4 mép = 800 vùng, chuyển chung↔riêng), `chon_trang`, `cau_hinh::kieu_bo`, GUI kittest: thanh 1 hàng ở 9 bề rộng, nút phạm vi, Ctrl/Shift trên cột trang thu nhỏ, R / Shift+R, `[ ]` + nút ± + 0, Alt+←/→, Tab nhớ phạm vi, "Thực hiện (N)", Cấu hình nơi lưu, chuyển vùng riêng cũ khi mở file.
- Sửa test gãy: `TungTrang`, `PhamVi::File`, khối Vùng, dropdown Ghi đè, mini.
- Kết quả cuối: xem Status.
