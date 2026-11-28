---
phase: 3
title: "Nối mô hình vào màn + phím B/C ở Tất cả"
status: pending
priority: P1
dependencies: [1, 2]
---

# Phase 03 — Nối BangNhanXg vào màn, B/C ở Gốc|Đích

## Overview
Thay dữ liệu Nghi của `LocNghi` (`files / ds / thu_tu / xay_ds`, `XG/gui/loc_nghi.rs:155-400`) bằng `BangNhanXg`; tách phần dữ liệu + bộ lọc sang file mới `XG/gui/loc_trang.rs`. Lưới cũ (`luoi_nghi`) tạm đọc danh sách từ mô hình (thay `xay_ds`) để mỗi phase vẫn chạy được. Thêm B / C ở Tất cả.

## Requirements
- Mô hình gồm **mọi file có id** trong `ds` (không chỉ file đã Scan, khác `ap_du_lieu_nghi` `loc_nghi.rs:520-522` hiện lọc `da_quet`); lưới / số đếm chỉ tính file đã tick.
- Ở Tất cả (không popup, không ô gõ): B = gán Trắng, C = gán Nội dung cho `chon_trang.ds(self.trang, n)` của file đang xem (nhiều trang chọn ở cột thu nhỏ, không thì trang đang xem). Không phụ thuộc phạm vi Mọi / Lẻ / Chẵn (câu hỏi 4).
- Gán ở Tất cả: ghi DUYET_FILE ngay, cập nhật `tinh_trang[chon].trang_trang` ngay (huy hiệu B `khung_trang.rs:602-606`, đếm "n trang trắng bỏ" `hop_thuc_hien.rs:403`), Ctrl+Z màn chính hoàn tác được (dùng `BoVung::ghi_buoc_duyet` `sua_vung.rs:166`, như duyệt Nghi hiện tại `loc_nghi.rs:893-897`).
- Toast như Tách: "a.3 được gán nhãn: Trắng — bỏ khi xuất" / "n trang …".
- Bỏ đọc lại nền sau mỗi quyết định (`hoan_tat_duyet` `loc_nghi.rs:932-934`): bộ nhớ là nguồn đúng. Đọc lại chỉ khi: mở thư mục, đổi tick (`loc_nghi.rs:487`), Scan xong, đổi ngưỡng (`ch` khác), ghi đè xong (`lam_moi_nghi`, gọi từ `chay.rs:318`).
- `nhom_da_doc` (`loc_nghi.rs:331`, dùng ở `hop_thuc_hien.rs:362`) lấy số Nghi từ mô hình.

## Architecture
- `XG/gui/loc_trang.rs`: `pub(super) struct LocTrangXg { loc: BoLoc, bang: Option<BangNhanXg>, ket_qua: HashMap<u32 vao, (Id, Vec<TrangCache>)>, ch, tick_cu, nhan, can_doc, … }` + `cap_nhat_nghi`, `chay_doc_nghi`, `ap_du_lieu_nghi`, `dat_loc`, `nhom_da_doc`, `trang_bo` — chuyển nguyên từ `loc_nghi.rs` rồi sửa nguồn dữ liệu. `BoLoc` thêm `Trang` (chưa hiện ở tab — phase 05).
- Đồng bộ đọc nền ↔ sửa tay: kết quả đọc nền mang `phien_ban` của mô hình lúc gửi; về muộn mà mô hình đã sửa sau đó → áp phần gợi ý (ket_qua) nhưng giữ `sua` đang có trong bộ nhớ (như Tách "kết quả tới muộn chỉ ghi nhãn tự động", `bang_trang.rs:3-4`).
- Hàm ghi chung `ghi_sua(doi: Vec<(KhoaTrang, SuaXg, SuaXg)>, buoc_chinh: bool)`: gom theo file → `DuyetFile` từ mô hình → `kho_xg::ghi_duyet` + thao tác xoay riêng (file đang xem qua `BoVung::thay_thao_tac_rieng`, file khác qua `ghi_vung_file`) — tách từ `luu_duyet` `loc_nghi.rs:888-917`; cập nhật `tinh_trang[vao].trang_trang`, `.thao_tac`.
- Phím: chèn vào `ManXoaGhim::phim` (`XG/gui.rs:927`) sau kiểm `egui_wants_keyboard_input() || Popup::is_any_open` (`gui.rs:928`) và nhánh Nghi (`:931`): `B`/`C` với `!command && !alt && !shift`. Menu chuột phải tự xử lý B / C khi mở (`ve_vung.rs:1034,1043`) — không đụng.
- Nhãn hiện ở file chưa tick vẫn ghi (gán ở bất kỳ đâu); lưới chỉ hiện file tick.

## Related Code Files
- Create: `XG/gui/loc_trang.rs`.
- Modify: `XG/gui.rs` (mod, trường `loc_nghi` → `loc_trang`, phím B/C, `hoan_tac_chinh` đồng bộ mô hình), `XG/gui/loc_nghi.rs` (bỏ phần dữ liệu; `luoi_nghi`/`ap_lenh` gọi mô hình), `XG/gui/khung_trang.rs` (`huy_hieu_nho` đọc mô hình hoặc `tinh_trang` đã cập nhật), `XG/gui/hop_thuc_hien.rs:362` (`nhom_da_doc`), `XG/gui/phong_to.rs` (đổi tên trường, `trang_bo`), `XG/gui/thanh_tren.rs`, `thanh_mini.rs` (đổi tên trường), `XG/gui/tests.rs`.
- Read: `XG/loi/lo.rs:164-199` (`DuLieuNghi` đã có `duyet` cho mọi file có id — không sửa lo.rs ở phase này).

## Implementation Steps
1. Viết test (mục dưới) → đỏ.
2. Tạo `loc_trang.rs`, chuyển phần dữ liệu khỏi `loc_nghi.rs`; dựng `BangNhanXg::tu_du_lieu` trong `ap_du_lieu_nghi` từ mọi `DuLieuNghi` có id.
3. `xay_ds` cũ → `bang.thu_tu(loc, &chon_chay)` + chuyển sang `MucNghi` để lưới cũ chạy.
4. `ap_lenh` cũ → gọi API mô hình (`duyet_nghi_trang`, `xoay_de_xuat`, `xac_nhan_xoay`, `ve_chieu_goc`, `xoay`) rồi `ghi_sua`; bỏ `can_doc = true`.
5. Phím B / C ở Tất cả + toast + bước hoàn tác màn chính.
6. `hoan_tac_chinh` (`loc_nghi.rs:937`): duyệt khôi phục → `bang.dat_duyet(vao, DuyetFile)` (không ghi bước nhóm).
7. Chạy toàn bộ `xoa_ghim::gui::tests` + test phase 01.

## Tests First
Mới (đỏ trước):
- `phim_b_o_goc_dich_gan_trang_trang_dang_xem_chua_scan_huy_hieu_b_ngay` — chưa Scan, B → DUYET_FILE trang = Trắng, `tinh_trang[0].trang_trang == [t]` cùng khung, `so_trang_bo() == 1`.
- `phim_b_c_ap_cho_trang_chon_cot_thu_nho` — Ctrl-chọn 3 trang ở cột thu nhỏ, B → cả 3 Trắng; C → cả 3 Nội dung.
- `ctrl_z_man_chinh_hoan_tac_phim_b_o_tat_ca`.
- `phim_b_o_tat_ca_roi_thuc_hien_bo_trang_khoi_file_ra` — file ra ít hơn 1 trang (dùng `thuc_hien::man_chay_duoc`, `chay_xong`).
- `quyet_dinh_o_luoi_khong_doc_lai_nen` — sau Enter ở Nghi trắng, `loc_trang.nhan.is_none()` và không có lượt đọc mới trong 10 khung.
- `doc_nen_ve_muon_khong_de_nhan_vua_sua` — giả kết quả đọc nền cũ (phien_ban nhỏ) về sau khi gán B → B còn.
- `go_b_o_o_so_trang_khong_gan_nhan`.

Giữ (sửa đường dẫn trường nếu cần, không đổi khẳng định): toàn bộ `mod nghi` (`scan_tu_chon_…`, `chon_nhieu_trang_ap_tat_ca_cung_luc_va_hoan_tac_ca_loat`, `bam_dup_…`, `bam_cham_…`, `phong_to_o_tat_ca_…`, `yeu_cau_duyet_tu_hop_chan_chuyen_bo_loc`, `tab_loc_tat_ca_x_y_va_nghi_mo_truoc_khi_quet`), `sua_theo_review::ctrl_z_man_chinh_hoan_tac_xac_nhan_nghi_xoay_va_nhan_trang_nhat_quan`, `bam_thuc_hien_kiem_nghi_o_nen_khong_chan_luong_giao_dien`, `thuc_hien::con_nghi_…`, `chi_chan_…`.
Viết lại: `sua_theo_review::hoan_tac_buoc_duyet_tra_lai_duyet_va_xoay_rieng_theo_thu_tu` (dùng `BuocDuyet` nội bộ → chuyển sang khẳng định qua mô hình: hoàn tác nhóm trả DUYET_FILE + xoay riêng theo thứ tự).

## Success Criteria
- Test mới + test giữ xanh; lưới cũ vẫn duyệt được (e2e `scan_tu_chon_…` xanh trừ đoạn cuối "dùng lại từ bộ nhớ" — đoạn đó đổi ở phase 06, chưa đổi ở đây).
- `rg "can_doc = true" XG/gui` chỉ còn ở: tick đổi, đổi bộ lọc? (không — bỏ), Scan xong, ghi đè, mở thư mục.

## Risk Assessment
| Rủi ro | K × A | Giảm thiểu |
|---|---|---|
| Hai đường hoàn tác (màn chính / nhóm lưới) làm DUYET_FILE lệch mô hình | Trung × Cao | Mọi ghi đi qua `ghi_sua`; test Ctrl+Z hai đường; khôi phục từ màn chính cập nhật mô hình |
| Đọc nền về muộn đè sửa tay | Trung × Cao | `phien_ban` + chỉ áp gợi ý (test riêng) |
| B ở Tất cả đụng phím hiện có | Thấp × Trung | Test phase 01 (menu đóng / mở, ô gõ) |
| File đang xem chưa có id (PDF hỏng) | Thấp × Thấp | Như `co_the_ap`: báo lỗi, không gán |

Rollback: revert commit; dữ liệu kho cùng định dạng DUYET_FILE (không đổi `PHIEN_BAN`) → không cần di chuyển dữ liệu.
