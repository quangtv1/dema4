---
phase: 3
title: "Nối mô hình vào màn + phím B/C ở Tất cả"
status: completed
priority: P1
dependencies: [1, 2]
---

# Phase 03 — Nối BangNhanXg vào màn, B/C ở Gốc|Đích

## Overview
Thay dữ liệu Nghi của `LocNghi` (`files / ds / thu_tu / xay_ds`, `XG/gui/loc_nghi.rs:155-400`) bằng `BangNhanXg`; tách phần dữ liệu + bộ lọc sang file mới `XG/gui/loc_trang.rs`. Lưới cũ (`luoi_nghi`) tạm đọc danh sách từ mô hình (thay `xay_ds`) để mỗi phase vẫn chạy được. Thêm B / C ở Tất cả.

## Requirements
- Mô hình gồm **mọi file có id** trong `ds` (không chỉ file đã Scan, khác `ap_du_lieu_nghi` `loc_nghi.rs:520-522` hiện lọc `da_quet`; và không chỉ file tick — `chay_doc_nghi` `loc_nghi.rs:505` hiện chỉ đọc file tick); lưới / số đếm chỉ tính file đã tick. Vì vậy **đổi tick không đọc đĩa** (bỏ `can_doc = true` ở `loc_nghi.rs:486-488`), chỉ `bang.dat_tick(&chon_chay)`.
- Kết quả đọc nền gắn **thế hệ `ds`** (tăng khi mở thư mục / đổi danh sách file): khác thế hệ hiện tại → bỏ. `KhoaTrang.vao` là chỉ số trong `ds`, áp nhầm thế hệ = gán nhãn sai file.
- Ở Tất cả (không popup, không ô gõ): B = gán Trắng, C = gán Nội dung cho `chon_trang.ds(self.trang, n)` của file đang xem (nhiều trang chọn ở cột thu nhỏ, không thì trang đang xem). Không phụ thuộc phạm vi Mọi / Lẻ / Chẵn (câu hỏi 4).
- Gán ở Tất cả: ghi DUYET_FILE ngay, cập nhật `tinh_trang[chon].trang_trang` ngay (huy hiệu B `khung_trang.rs:602-606`, đếm "n trang trắng bỏ" `hop_thuc_hien.rs:403`), Ctrl+Z màn chính hoàn tác được (dùng `BoVung::ghi_buoc_duyet` `sua_vung.rs:166`, như duyệt Nghi hiện tại `loc_nghi.rs:893-897`).
- Toast như Tách: "a.3 được gán nhãn: Trắng — bỏ khi xuất" / "n trang …".
- Bỏ đọc lại nền sau mỗi quyết định (`hoan_tat_duyet` `loc_nghi.rs:931-932`): bộ nhớ là nguồn đúng. Đọc lại chỉ khi: mở thư mục, Scan (định kỳ `NHIP_DOC_KHI_QUET` `loc_nghi.rs:618-622` + lúc xong), đổi ngưỡng (`ch` khác), ghi đè xong (`lam_moi_nghi`, gọi từ `chay.rs:318`).
- Bỏ luôn `self.doc_trang_thai()` sau mỗi quyết định (`hoan_tat_duyet` `loc_nghi.rs:930`): nó đọc 64 KB đầu + cuối file đích của **mọi** file trong `ds` (`lo::doc_tinh_trang`, `chay.rs:156-163`) — 10k file ≈ 1,3 GB đọc đĩa mỗi phím B. Thay bằng vá tại chỗ `tinh_trang[vao].trang_trang = bang.trang_b(vao)` (+ `.thao_tac`).
- `nhan_trang_thai` (`chay.rs:165-172`) thay nguyên `tinh_trang` bằng kết quả nền: kết quả gửi trước một lần B sẽ xoá huy hiệu B vừa gán (đua). Sau khi nhận: đè `trang_trang` của mọi file bằng `bang.trang_b(vao)` (mô hình là nguồn đúng của nhãn).
- File đã ghi đè (`bo.da_ghi_de` cho file đang xem, `tinh_trang[vao].da_ghi_de` cho file khác): **B chặn** như hình học (`chan_hinh_hoc_da_ghi_de` `gui.rs:582-588`, cùng thông báo) — vì `lo::chay_lai_duoc` (`lo.rs:94-96`) trả `false` khi có trang bỏ → Thực hiện bỏ qua file với `DA_GHI_DE_TRUOC` (`lo.rs:83-86`), nhãn B ghi vào kho nhưng không bao giờ áp. C (về Nội dung) vẫn cho.
- Ghi lô: `ghi_sua` gom mọi file trong 1 lần khoá kho và **1 lần `day()`** (hiện `luu_duyet` gọi `day()` mỗi file, `loc_nghi.rs:906`) — Ctrl+A + C ở lưới Trắng 2 000 file không được đứng giao diện.
- Hoàn tác màn chính theo **trang**, không theo cả file: hiện `BoVung::ghi_buoc_duyet(duyet_cu: DuyetFile)` (`sua_vung.rs:166`) lưu ảnh chụp cả `DuyetFile` và `khoi_phuc_duyet` (`loc_nghi.rs:946-961`) đặt lại nguyên file → Ctrl+Z bước B ở trang 3 sẽ xoá luôn các sửa ở lưới sau đó trên trang 5, 7 cùng file. Đổi bước duyệt của `BoVung` thành `Vec<(trang, DuyetTrang cũ, DuyetTrang mới)>`; hoàn tác chỉ trả trang mà giá trị hiện tại == `mới` (trang đã bị sửa tiếp → bỏ qua + toast, như `KetQuaDao::bo_qua` của Tách). `sua_vung.rs` thuộc `XG` — được sửa.
- `nhom_da_doc` (`loc_nghi.rs:331`, dùng ở `hop_thuc_hien.rs:362`) lấy số Nghi từ mô hình.

## Architecture
- `XG/gui/loc_trang.rs`: `pub(super) struct LocTrangXg { loc: BoLoc, bang: Option<BangNhanXg>, ket_qua: HashMap<u32 vao, (Id, Vec<TrangCache>)>, ch, tick_cu, nhan, can_doc, … }` + `cap_nhat_nghi`, `chay_doc_nghi`, `ap_du_lieu_nghi`, `dat_loc`, `nhom_da_doc`, `trang_bo` — chuyển nguyên từ `loc_nghi.rs` rồi sửa nguồn dữ liệu. `BoLoc` thêm `Trang` (chưa hiện ở tab — phase 05).
- Đồng bộ đọc nền ↔ sửa tay: kết quả đọc nền mang `phien_ban` của mô hình lúc gửi; với **từng file** có `sua_tu[vao] > phien_ban_gui` → áp gợi ý (ket_qua) nhưng giữ `sua` trong bộ nhớ; file khác lấy nguyên từ đĩa (để nhập gói phiên / Ghi đè / máy khác đổi nhãn vẫn được nhận). Như Tách "kết quả tới muộn chỉ ghi nhãn tự động", `bang_trang.rs:3-4`. Ghi đè xong: file đổi id → `bang.bo_lich_su_file(vao)` + bỏ bước duyệt BoVung của id cũ.
- Hàm ghi chung `ghi_sua(doi: Vec<(KhoaTrang, SuaXg, SuaXg)>, buoc_chinh: bool)`: gom theo file → `DuyetFile` từ mô hình → `kho_xg::ghi_duyet` + thao tác xoay riêng (file đang xem qua `BoVung::thay_thao_tac_rieng`, file khác qua `ghi_vung_file`) — tách từ `luu_duyet` `loc_nghi.rs:888-917`; cập nhật `tinh_trang[vao].trang_trang`, `.thao_tac`.
- Phím: chèn vào `ManXoaGhim::phim` (`XG/gui.rs:927`) sau kiểm `egui_wants_keyboard_input() || Popup::is_any_open` (`gui.rs:928`) và nhánh Nghi (`:931`): `B`/`C` với `!command && !alt && !shift`. Menu chuột phải tự xử lý B / C khi mở (`ve_vung.rs:1034,1043`) — không đụng.
- Nhãn hiện ở file chưa tick vẫn ghi (gán ở bất kỳ đâu); lưới chỉ hiện file tick.

## Related Code Files
- Create: `XG/gui/loc_trang.rs`.
- Modify: `XG/gui.rs` (mod, trường `loc_nghi` → `loc_trang`, phím B/C, `hoan_tac_chinh` đồng bộ mô hình), `XG/gui/loc_nghi.rs` (bỏ phần dữ liệu; `luoi_nghi`/`ap_lenh` gọi mô hình), `XG/gui/khung_trang.rs` (`huy_hieu_nho` đọc mô hình hoặc `tinh_trang` đã cập nhật), `XG/gui/hop_thuc_hien.rs:362` (`nhom_da_doc`), `XG/gui/phong_to.rs` (đổi tên trường, `trang_bo`), `XG/gui/thanh_tren.rs`, `thanh_mini.rs` (đổi tên trường), `XG/gui/sua_vung.rs` (bước duyệt theo trang), `XG/gui/chay.rs` (`nhan_trang_thai` đè `trang_trang` từ mô hình), `XG/gui/tests.rs`.
- Read: `XG/loi/lo.rs:164-199` (`DuLieuNghi` đã có `duyet` cho mọi file có id — không sửa lo.rs ở phase này).

## Implementation Steps
1. Viết test (mục dưới) → đỏ.
2. Tạo `loc_trang.rs`, chuyển phần dữ liệu khỏi `loc_nghi.rs`; dựng `BangNhanXg::tu_du_lieu` trong `ap_du_lieu_nghi` từ mọi `DuLieuNghi` có id.
3. `xay_ds` cũ → `bang.thu_tu(loc, &chon_chay)` + chuyển sang `MucNghi` để lưới cũ chạy.
4. `ap_lenh` cũ → gọi API mô hình (`duyet_nghi_trang`, `xoay_de_xuat`, `xac_nhan_xoay`, `ve_chieu_goc`, `xoay`) rồi `ghi_sua`; bỏ `can_doc = true`.
5. Phím B / C ở Tất cả + toast + bước hoàn tác màn chính.
6. `hoan_tac_chinh` (`loc_nghi.rs:937`): bước duyệt theo trang → `bang` đặt lại đúng các trang của bước (không ghi bước nhóm), trang đã bị sửa tiếp thì bỏ qua.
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
- `phim_b_c_co_modifier_khong_gan_nhan` — Cmd+C, Ctrl+B, Alt+B, Shift+B: DUYET_FILE không đổi.
- `phim_b_o_file_da_ghi_de_bi_chan_c_van_duoc` — `CauHinhGhi{ghi_de:true}`, chạy 1 lần, bấm B: thông báo đã ghi đè, DUYET_FILE (id mới) không có Trắng.
- `ctrl_z_man_chinh_chi_tra_trang_cua_buoc_khong_xoa_sua_luoi_sau_do` — B trang 1 ở Tất cả, rồi ở lưới (hoặc gọi thẳng API mô hình) C trang 3 cùng file, Ctrl+Z ở Tất cả: trang 1 về mặc định, trang 3 vẫn Nội dung.
- `nhan_trang_thai_ve_muon_khong_xoa_huy_hieu_b` — gửi `doc_trang_thai`, bấm B trước khi kết quả về, chạy khung tới khi về: `tinh_trang[0].trang_trang` vẫn chứa trang.
- `doc_nen_the_he_ds_cu_bi_bo` — mở thư mục A, gửi đọc, mở thư mục B trước khi về: mô hình không có nhãn của A.
- `doi_tick_khong_doc_dia` — bỏ tick 1 file: `loc_trang.nhan.is_none()` sau 5 khung, số đếm tab giảm đúng.
- `gan_c_ca_loat_2000_file_mot_lan_day` (`#[ignore]`, chạy tay ở phase 08) — 2 000 file × 1 trang B, Ctrl+A ở Trắng + C: < 1 s.

Giữ (sửa đường dẫn trường nếu cần, không đổi khẳng định): toàn bộ `mod nghi` (`scan_tu_chon_…`, `chon_nhieu_trang_ap_tat_ca_cung_luc_va_hoan_tac_ca_loat`, `bam_dup_…`, `bam_cham_…`, `phong_to_o_tat_ca_…`, `yeu_cau_duyet_tu_hop_chan_chuyen_bo_loc`, `tab_loc_tat_ca_x_y_va_nghi_mo_truoc_khi_quet`), `sua_theo_review::ctrl_z_man_chinh_hoan_tac_xac_nhan_nghi_xoay_va_nhan_trang_nhat_quan`, `bam_thuc_hien_kiem_nghi_o_nen_khong_chan_luong_giao_dien`, `thuc_hien::con_nghi_…`, `chi_chan_…`.
Viết lại: `sua_theo_review::hoan_tac_buoc_duyet_tra_lai_duyet_va_xoay_rieng_theo_thu_tu` (dùng `BuocDuyet` nội bộ → chuyển sang khẳng định qua mô hình: hoàn tác nhóm trả DUYET_FILE + xoay riêng theo thứ tự).

## Success Criteria
- [x] Test mới + test giữ xanh; lưới cũ vẫn duyệt được (e2e `scan_tu_chon_…` xanh trừ đoạn cuối "dùng lại từ bộ nhớ" — đoạn đó đổi ở phase 06, chưa đổi ở đây).
- [x] `rg "can_doc = true" XG/gui`: chỉ còn ở mở thư mục (mặc định), Scan (định kỳ + xong), ghi đè xong, đổi ngưỡng (`dat_loc`), thế hệ lệch.

## Risk Assessment
| Rủi ro | K × A | Giảm thiểu |
|---|---|---|
| Hai đường hoàn tác (màn chính / nhóm lưới) làm DUYET_FILE lệch mô hình | Trung × Cao | Mọi ghi đi qua `ghi_sua`; test Ctrl+Z hai đường; khôi phục từ màn chính cập nhật mô hình |
| Đọc nền về muộn đè sửa tay | Trung × Cao | `phien_ban` + chỉ áp gợi ý (test riêng) |
| B ở Tất cả đụng phím hiện có | Thấp × Trung | Test phase 01 (menu đóng / mở, ô gõ) |
| File đang xem chưa có id (PDF hỏng) | Thấp × Thấp | Như `co_the_ap`: báo lỗi, không gán |
| B gán ở file chưa tick: không vào Trắng (n), không xuất | Trung × Thấp | Toast "… (file chưa tick — không thực hiện)" |
| Khoá lưới `khoa(vao, trang)` = `vao × 100 000` bão hoà u32 khi `vao ≥ 42 950` (`loc_nghi.rs:104-106`) → trùng khoá | Thấp × Trung | Thư mục > 42 949 file chưa gặp — kiểm `ds.len()` và báo nếu vượt |

Rollback: revert commit; dữ liệu kho cùng định dạng DUYET_FILE (không đổi `PHIEN_BAN = 3`, `kho.rs:41`) → không cần di chuyển dữ liệu. Tương thích bản cũ: B gán ở file chưa Scan là `DuyetTrang{Trang}` thường — bản cũ vẫn bỏ trang khi xuất (`lo::trang_bo` đọc DUYET_FILE, không cần QUET); bản cũ chỉ không hiện mục Trắng.

## Kết quả (hoàn thành)
- File mới `XG/gui/loc_trang.rs` (`LocTrangXg`: bảng nhãn, đọc nền theo thế hệ, `ghi_sua`, B / C ở Tất cả, hoàn tác màn chính theo trang). `LocNghi` (`loc_nghi.rs`) chỉ còn trạng thái lưới + hộp Scan + ảnh; lưới cũ đọc danh sách từ `loc_trang::LocTrangXg`.
- Test mới trong `gui/tests.rs` mod `nhan_trang` (14 test, kể cả `gan_c_ca_loat_2000_file_mot_lan_day` `#[ignore]`) + 2 test bảng nhãn (`dat_lai_…`, `dong_bo_goc_…`); `hoan_tac_buoc_duyet_…` viết lại theo bước duyệt theo trang.

### Lệch so với thiết kế
- Tên trường trên `ManXoaGhim`: `loc_nhan` (không phải `loc_trang` — trùng với phạm vi Mọi / Lẻ / Chẵn `LocTrang` đã có). Struct vẫn là `LocTrangXg`.
- `BoLoc` chưa có biến thể `Trang` (chưa dùng → cảnh báo dead code); phase 05 thêm cùng tab.
- `nhan_trang_thai`: chỉ đè `trang_trang` bằng bảng ở file **đã sửa trong phiên** (`bang.sua_tu(vao) > 0`), không phải mọi file — file chưa sửa vẫn lấy kết quả đọc đĩa (test `thuc_hien::con_nghi_…` ghi kho trực tiếp rồi đọc lại); chặn đúng cuộc đua cần chặn.
- `bang_nhan.rs` thêm 2 hàm cho phase này: `dat_lai` (đặt lại 1 trang, không ghi bước nhóm — hoàn tác màn chính) và `dong_bo_goc` (góc xoay riêng theo thao tác thực tế: xoay bằng thanh công cụ / hoàn tác màn chính đổi thao tác mà không qua bảng).
- Góc xoay riêng không đọc từ đĩa lúc nạp (lo.rs không đổi): `ap_du_lieu` truyền thao tác hiện có của màn (`tinh_trang[vao].thao_tac` / `bo.vf`), và `ap_viec_nghi` gọi `dong_bo_goc_file` trước các lệnh xoay. Nghi xoay vẫn đọc `da_chinh` / `xoay_hien` từ thao tác như trước.
- Nghi xoay: "C về như cũ" nay là `ve_chieu_goc` (góc riêng = 0°, giữ cờ) thay vì bỏ xoay riêng + bỏ xác nhận; "R" cộng dồn góc riêng (không cộng xoay chung của thư mục).
- B ở Tất cả khi dữ liệu file chưa về / id lệch (vd. vừa ghi đè): đọc riêng file đó đồng bộ (`bao_dam_file_nhan`) rồi mới gán, để `DUYET_FILE` ghi từ bảng không làm mất nhãn các trang khác.
- `#[allow(dead_code)]` ở `loi.rs` đổi chỗ: bỏ khỏi cả `bang_nhan` không được (còn hàm cho lưới: Enter xoay, `lam_lai`, `buoc_ke`, …), thêm cho `quet` (`ap_quyet_dinh`, `liet_ke_nghi`, … không còn dùng ở màn). Phase 06 / 07 gỡ khi dọn.
- Ghi đè xong: lịch sử bảng của các file bị ghi đè được bỏ (`lam_moi_nghi(ghi_de)`); bước màn chính của id cũ tự bị bỏ qua vì `id_file` đổi.
- Test nháy lưới (phase 01) vẫn `#[ignore]` — phase 04 xử lý.
