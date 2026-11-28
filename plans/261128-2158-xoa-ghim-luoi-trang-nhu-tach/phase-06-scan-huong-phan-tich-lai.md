---
phase: 6
title: "Scan hướng phân tích lại từ đầu + hỏi + dừng"
status: completed
priority: P1
dependencies: [3]
---

# Phase 06 — Scan hướng = Phân tích lại của Tách

## Overview
Nút "Scan hướng" (giữ tên) chạy như `TA/gui/du_lieu.rs:59-111` (`bam_phan_tich` / `bat_dau(lam_lai)`): đang chạy → dừng; đã quét + có sửa tay → hỏi; mỗi lần bấm chạy lại mô hình cho mọi trang của file đã tick. Chia 2 phần: **06a lõi** (`loi/`, viết song song được với 01–05 nhưng **merge sau 05**: đổi chữ ký buộc sửa người gọi `XG/gui/loc_nghi.rs:606` và khẳng định cuối `scan_tu_chon_…` `XG/gui/tests.rs:2280-2286` — không thì nhánh không biên dịch / đỏ) và **06b GUI** (sau 06a).

## Requirements
- 06a — `PhienQuet` (`XG/loi/quet.rs:148-298`):
  - Không đọc `PHAN_TICH` của kho Tách nữa và không dùng lại `QUET` cũ: mọi trang của mọi file vào hàng đợi (`can_quet = tong_trang`, `dung_lai = 0`). Kho Tách **không mở** trong phiên (bỏ tham số `kho_tach` của `bat_dau`, câu hỏi 2).
  - QUET thay **nguyên khối theo file**: kết quả mới giữ trong bộ nhớ; file chỉ được ghi QUET mới khi **mọi trang** của nó đã có sự kiện `Trang` hoặc `Loi` (đếm theo file). Ghi mỗi ~1 s các file vừa xong. Dừng giữa chừng: file xong → QUET mới; file đang dở / chưa tới → **giữ nguyên QUET cũ** (hoặc không có, nếu chưa từng quét). Không ghi QUET trống lúc đầu phiên.
    Lý do (đã kiểm): bản ghi QUET tồn tại = "file đã Scan" → Nghi của file mới chặn Thực hiện (`quet.rs:292-296`, `lo.rs:177-181`), còn trang `ket_qua = None` chỉ là `chua_quet` và **không** chặn (`quet.rs:350-353`, `con_lai` không tính; GUI không hiện `chua_quet` ở đâu). Ghi QUET trống cho mọi file lúc đầu rồi dừng ở 30 % ⇒ 70 % file mất Nghi cũ, Thực hiện chạy qua mà không duyệt — lỗi im lặng.
    `doc_thong_tin_file` chỉ dùng cho file chưa có QUET (như hiện `quet.rs:237-251`).
  - Ghi mỗi ~1 s và khi kết thúc như cũ (`CHU_KY_GHI`, `ghi_xuong_kho`).
  - Nghi chỉ từ QUET: `lo::doc_nghi_chi_tiet` (`XG/loi/lo.rs:176-199`) đọc `kho_xg::doc_quet` thay `quet::ket_qua_da_co` (gộp Tách); `gop`, `gop_ket_qua`, `gop_huong`, `doc_hai_nguon`, `ket_qua_da_co`, `viec_can_chay` hết dùng → xoá (YAGNI).
  - `bo_lam_lai(kho_xg, ids, luc)`: bỏ nhãn B/C + xác nhận xoay của các id bằng cách ghi **DuyetFile rỗng có mốc `luc`** (hàm mới `kho_xg::ghi_duyet_rong(k, id, luc)` — `DuyetFile::giai_ma` đã nhận `n = 0`, `kho.rs:686-708`; không đổi `PHIEN_BAN`). Không dùng `ghi_duyet` (bản ghi rỗng bị **xoá**, `kho.rs:772-776`) vì nhập gói phiên gộp theo `luc` và chỉ giữ bản máy khi `luc_may >= luc` (`app/phien_lam_viec/xoa_ghim.rs:127-129`): bản ghi đã xoá → gói cũ hồi sinh nhãn đã bỏ. (Tách dùng bia mộ vì cùng lý do, `chung/kho.rs:821-833`.) **Giữ** thao tác xoay riêng (quyết định 3). Bản cũ của app đọc DuyetFile rỗng = không nhãn → tương thích.
  - `ids` = file tick **đã từng Scan** (có QUET) — B gán trước khi Scan ở file chưa quét lần nào được giữ.
- 06b — GUI (`XG/gui/scan_huong.rs` mới, chuyển `bat_dau_quet` / `nhan_chuan_bi_quet` / `theo_doi_quet` / `hop_quet` / `vi_tri_quet` từ `loc_nghi.rs:564-780`):
  - `bam_scan_huong()`: đang chuẩn bị / đang quét → `phien.dung()`; có file tick đã quét **có** sửa tay (`bang.co_sua_tay(tick đã quét)`) → mở hộp hỏi; còn lại → chạy. Lưu ý: khi quét, hộp tiến độ là `egui::Modal` (`hop.rs:171`) che nút thanh công cụ → đường dừng thực tế là nút **Dừng** / Esc trong hộp (`loc_nghi.rs:759-770`, giữ). Không đổi trạng thái nút ở `thanh_tren.rs:425-430` / `thanh_mini.rs:203` (YAGNI — không bấm được khi Modal mở); nhánh dừng của `bam_scan_huong` chỉ để API nhất quán + test.
  - Hộp hỏi phải nằm trong `hop_phu_mo` (`gui.rs:835`) để B / C / R không lọt xuống màn khi hộp mở.
  - Hộp hỏi (khung `hop::hop_xg`, nút `nut_hop`): "Scan hướng lại từ đầu?" · "Nhãn Trắng / Nội dung và xác nhận xoay của các file đã tick sẽ mất; trang được phân tích lại theo Cấu hình." · Huỷ · **Phân tích lại** (xanh). Chép ý `TA/gui/ve.rs:290-315`.
  - Đồng ý: `bo_lam_lai` → `bang.bo_lich_su()` + bỏ mọi bước duyệt của BoVung (thêm `bo_moi_buoc_duyet`; `bo_buoc_duyet_cuoi` `sua_vung.rs:173` chỉ bỏ bước cuối của file đang xem) → dựng lại mô hình → chạy.
  - Chưa quét lần nào: không hỏi, giữ nhãn tay đã gán (B ở Tất cả trước khi Scan vẫn còn), chạy.
  - Hộp tiến độ: bỏ dòng "dùng lại từ bộ nhớ" (`loc_nghi.rs:721-724`); còn file i/N · trang j, số Nghi, Dừng; xong → tự sang bộ lọc Nghi đầu tiên còn trang (giữ `ap_du_lieu_nghi` `loc_nghi.rs:527-535`). Đã dừng → thêm dòng "k / N file chưa phân tích lại — giữ kết quả lần trước" (k từ `TienDo`, thêm trường `file_xong`).
- Không ghi gì vào kho Tách (`kho Tách dung_luong()` không đổi).

## Architecture
```
bam_scan_huong ─ dang_quet? ─► dung()
               ─ da_quet(tick) && co_sua_tay(tick)? ─► hoi_lam_lai = true ─► [Phân tích lại] ─► bo_lam_lai ─┐
               ─ còn lại ────────────────────────────────────────────────────────────────────────────────┴► ids nền ─► PhienQuet::bat_dau(kho_xg, file, ch)
chay_phien: QUET trống (đủ trang) cho mọi file ─► hang_doi::chay(mọi ViecTrang) ─► ghi QUET ~1 s ─► Xong / DaDung
```
- Chữ ký mới: `PhienQuet::bat_dau(kho_xg: &'static Mutex<Kho>, file: Vec<FileQuet>, ch, bao)`. Người gọi: `XG/gui/loc_nghi.rs:606` (→ `scan_huong.rs`), `src/kiem_thu_tai.rs:480,487`, test `quet.rs`.
- `lo::doc_nghi_chi_tiet(kho_tach, kho, …)` vẫn cần `kho_tach` cho `ids_file` (bảng id, `lo.rs:158`) — chỉ bỏ phần đọc kết quả.

## Related Code Files
- Modify (06a): `XG/loi/quet.rs`, `XG/loi/lo.rs`, `dema4_rs/src/kiem_thu_tai.rs` (`xoa_ghim_quet` `:461-515`: lượt 2 nay chạy lại hết — đổi khẳng định `can_quet == da_quet == tong_trang`, giữ "kho Tách chỉ đọc"; không nằm trong `moc_10k.sh` nên không ảnh hưởng mốc so byte).
- Modify (06a, thêm): `XG/loi/kho.rs` (`ghi_duyet_rong`), `XG/gui/loc_nghi.rs:606` (1 dòng người gọi), `XG/gui/tests.rs:2280-2286` (khẳng định cuối `scan_tu_chon_…`).
- Create (06b): `XG/gui/scan_huong.rs`. Modify: `XG/gui/loc_nghi.rs` (xoá phần chuyển), `XG/gui/sua_vung.rs` (`bo_moi_buoc_duyet`), `XG/gui.rs` (`hop_quet` → `hop_scan_huong`, hộp hỏi trong `hop_phu_mo` `gui.rs:835`), `XG/gui/tests.rs`.

## Implementation Steps
1. 06a: viết test lõi → đỏ; đổi `chay_phien`, `bat_dau`, `doc_nghi_chi_tiet`; xoá hàm gộp; sửa `kiem_thu_tai.rs`.
2. 06b: viết test GUI → đỏ; tạo `scan_huong.rs`; nút bật khi đang chạy; hộp hỏi; `bo_lam_lai`.
3. Chạy `xoa_ghim` + `kiem_thu_tai` biên dịch (`cargo test --no-run`).

## Tests First
06a (trong `XG/loi/quet.rs`, `XG/loi/lo.rs`):
- `quet_hai_lan_lan_hai_chay_lai_mo_hinh_moi_trang` (viết lại `quet_lan_dau_ghi_quet_lan_hai_dung_lai_het`): lượt 2 `(can_quet, da_quet, dung_lai) == (4, 4, 0)`.
- `co_ket_qua_tach_van_chay_mo_hinh_va_khong_mo_kho_tach` (viết lại `co_san_ket_qua_tach_thi_khong_ve_khong_chay_mo_hinh_va_khong_ghi_kho_tach`): kho Tách có PHAN_TICH đủ → vẫn `da_quet == 4`; bytes kho Tách (`dung_luong()` + `phan_tich(id)`) không đổi.
- `dung_giua_chung_file_chua_xong_giu_quet_cu_nguyen_ven` (viết lại `dung_giua_chung_giu_phan_da_quet_va_lan_sau_quet_tiep`): 3 file có QUET cũ (đánh dấu bằng `chi_so.dam` lạ, vd. 0.777), quét lại, dừng sau khi file 1 xong → file 1: QUET mới (không còn 0.777), file 2, 3: QUET **byte y như cũ**; không file nào vừa có 0.777 vừa có kết quả mới.
- `dung_truoc_khi_file_dau_xong_khong_tao_quet_cho_file_chua_quet` — thư mục chưa từng Scan, dừng ngay: `doc_quet` của mọi file vẫn `None` (Thực hiện không bị chặn sai, không thành "đã Scan").
- `nghi_chi_tu_quet_khong_gop_tach` (viết lại `lo::doc_nghi_theo_ket_qua_quet_va_duyet_da_luu` nếu nó dựa vào gộp Tách; nếu không thì giữ + thêm khẳng định).
- `bo_lam_lai_bo_nhan_giu_xoay_rieng_va_co_moc` — sau `bo_lam_lai`: `doc_duyet` rỗng, `luc_cua` = luc; `VUNG_FILE`/thao tác xoay riêng không đổi.
- `nhap_goi_phien_cu_khong_hoi_sinh_nhan_da_bo` (trong `app/phien_lam_viec/tests.rs`, chỉ thêm test): đóng gói khi có B, `bo_lam_lai`, nhập lại gói cũ → vẫn không có B.
- Xoá: `gop_tach_va_quet_uu_tien_tach_va_tang_2` (hàm bị xoá). Giữ: `nhom_trang_duoi_nguong_khong_bi_bo`, `doi_cau_hinh_doi_nhom_khong_quet_lai`, `trang_chua_quet_duoc_dem`, `duyet_xoay_xac_nhan_va_ve_nhu_cu`, `liet_ke_va_dem_nhieu_file`, `file_khong_doc_duoc_bao_loi_khong_lam_hong_file_khac`.

06b (trong `XG/gui/tests.rs`):
- `scan_huong_lan_hai_khong_sua_tay_chay_lai_khong_hoi`.
- `scan_huong_co_nhan_tay_hoi_huy_giu_nguyen` / `…_dong_y_bo_nhan_va_chay_lai`.
- `scan_huong_dang_chay_bam_dung_trong_hop` — bấm "Dừng" trong hộp tiến độ (và gọi `bam_scan_huong()` lần 2): `GiaiDoan::DaDung` < 1 s, hộp báo "Đã dừng" + số file chưa phân tích lại.
- `scan_huong_dong_y_chi_bo_nhan_file_da_quet` — file a đã quét có C, file b chưa quét có B (cả hai tick) → hỏi, đồng ý → a mất nhãn, b vẫn B.
- `hop_hoi_scan_mo_phim_b_khong_gan_nhan`.
- `gan_b_truoc_khi_scan_lan_dau_khong_hoi_va_giu_nhan`.
- `scan_huong_dong_y_lam_lai_xoa_lich_su_hoan_tac` — Ctrl+Z sau làm lại không trả nhãn cũ.
- Viết lại đoạn cuối `scan_tu_chon_nghi_trang_duyet_het_roi_nghi_xoay_xac_nhan_dem_giam_hoan_tac`: thay "dùng lại từ bộ nhớ: 8 trang" bằng: bấm Scan → hộp hỏi (đã có nhãn) → Phân tích lại → xong, `da_quet == 8`, `dem == (4, 2)`.

## Success Criteria
- [x] Tiêu chí 1–3 của plan.md đạt; `rg "ket_qua_da_co|gop_huong|doc_hai_nguon" dema4_rs/src` rỗng; `TA/` không đổi.
- [x] `cargo test --release --bin dema4_saomai xoa_ghim` xanh; clippy không thêm cảnh báo.

## Risk Assessment
| Rủi ro | K × A | Giảm thiểu |
|---|---|---|
| Mất lợi thế dùng lại: 1 000 file ≈ 50 s mỗi lần | Cao × Trung | Đúng yêu cầu; hộp tiến độ + Dừng; ghi rõ ở tip nút |
| Dừng giữa chừng để kho nửa vời | Trung × Cao | QUET thay nguyên khối theo file; file chưa xong giữ QUET cũ; test dừng 2 kiểu |
| File rất lớn (500 trang) chỉ hiện Nghi khi xong cả file | Thấp × Thấp | Chấp nhận; hộp tiến độ vẫn đếm trang |
| Nhập gói phiên cũ hồi sinh nhãn đã bỏ | Trung × Trung | DuyetFile rỗng có mốc thay vì xoá bản ghi; test nhập |
| Xoá DUYET_FILE nhầm file không tick | Thấp × Cao | `bo_lam_lai` nhận đúng id file tick; test 2 file (1 tick) |
| Bước duyệt cũ trong hoàn tác BoVung khôi phục nhãn đã bỏ | Trung × Trung | Xoá bước duyệt khi làm lại; test riêng |
| Trang index (Tách đã đọc mã) nay được chạy hướng → có thể thêm Nghi xoay ở tờ index | Thấp × Thấp | Chấp nhận (Xóa ghim không biết index); ghi trong báo cáo |

Rollback: 06a/06b commit riêng; revert 06b giữ được nút cũ trên lõi mới chỉ khi sửa lại chữ ký gọi — nên revert cả hai cùng lúc. QUET cùng định dạng, không cần chuyển dữ liệu.

## Kết quả (hoàn thành)
- 06a: `PhienQuet::bat_dau(kho_xg, file, ch, bao)` (không còn `kho_tach`); chạy mọi trang; `QUET` của file chỉ ghi khi file xong hết trang (mỗi ~1 s + lúc kết thúc); `TienDo` thêm `tong_file`, `file_xong` (`dung_lai` giữ, luôn 0). `kho::ghi_duyet_rong`, `quet::bo_lam_lai`, `lo::doc_nghi_chi_tiet` chỉ đọc `QUET`. Xoá `gop*`, `doc_hai_nguon`, `ket_qua_da_co`, `viec_can_chay`. `kiem_thu_tai::xoa_ghim_quet` đổi khẳng định (lượt 2 chạy lại mọi trang).
- 06b: `gui/scan_huong.rs` (`bam_scan_huong`, `dung_quet`, hộp hỏi, hộp tiến độ); `LocTrangXg::{id_da_quet_tick, bo_nhan}`; `BoVung::bo_moi_buoc_duyet`.
- Test mới: `quet::tests::{quet_hai_lan_lan_hai_chay_lai_mo_hinh_moi_trang, co_ket_qua_tach_van_chay_mo_hinh_va_khong_mo_kho_tach, dung_giua_chung_file_chua_xong_giu_quet_cu_nguyen_ven, dung_truoc_khi_file_dau_xong_khong_tao_quet_cho_file_chua_quet, bo_lam_lai_bo_nhan_giu_xoay_rieng_va_co_moc}`, `lo::tests::nghi_chi_tu_quet_khong_gop_tach`, `phien_lam_viec::tests::nhap_goi_phien_cu_khong_hoi_sinh_nhan_da_bo`, `gui::tests::scan_lai::*` (9 test) và đoạn cuối e2e Scan lại.

### Lệch so với thiết kế
- Dừng: vòng nhận kết quả thoát ngay khi có cờ dừng (không đợi các luồng xong) → dừng < 1 s và xác định: file nào chưa nhận đủ trang trước lúc bấm Dừng giữ `QUET` cũ, kể cả trang đang chạy dở.
- `da_quet` đếm cả trang lỗi (xong trang = có `Trang` hoặc `Loi`); file có trang lỗi vẫn được ghi với trang đó `ket_qua = None`.
- Bỏ nhãn: làm ở bước đồng ý (trước khi chuẩn bị quét), không đợi id từ luồng nền: id lấy từ bảng nhãn (`id_da_quet_tick`), bảng nạp lại bằng `nap_file` với duyệt rỗng (không thì đọc nền về muộn giữ nhãn trong bộ nhớ của file đã sửa).
- `#[allow(dead_code)]` của `quet` đã gỡ; các hàm duyệt cũ không còn dùng ngoài test (`gan_nhan`, `xac_nhan_xoay`, `ve_nhu_cu`, `ap_quyet_dinh`, `liet_ke_nghi`, `QuyetDinh`, `TrangNghi`) chuyển thành `#[cfg(test)]` để giữ test cũ theo kế hoạch.
- Sửa thêm ngoài danh sách file: `loc_trang.rs` (2 hàm), `hop.rs` + tooltip thanh công cụ (chữ trợ giúp Scan hướng), `thanh_tren.rs` / `thanh_mini.rs` / `ve_vung.rs` (người gọi), test cũ `chi_chan_thuc_hien_khi_file_da_scan_huong_o_xoa_ghim` (QUET nay chứa kết quả riêng thay vì dựa Tách).
- Nút Scan hướng không đổi trạng thái khi đang quét (Modal che nút); dừng bằng Dừng / Esc trong hộp.
- Trang index (Tách đã đọc mã) nay chạy hướng như mọi trang: có thể thêm Nghi xoay ở tờ index.
