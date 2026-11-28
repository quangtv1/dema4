---
phase: 6
title: "Scan hướng phân tích lại từ đầu + hỏi + dừng"
status: pending
priority: P1
dependencies: [3]
---

# Phase 06 — Scan hướng = Phân tích lại của Tách

## Overview
Nút "Scan hướng" (giữ tên) chạy như `TA/gui/du_lieu.rs:59-111` (`bam_phan_tich` / `bat_dau(lam_lai)`): đang chạy → dừng; đã quét + có sửa tay → hỏi; mỗi lần bấm chạy lại mô hình cho mọi trang của file đã tick. Chia 2 phần: **06a lõi** (`loi/`, song song được với 01–05) và **06b GUI** (sau 03).

## Requirements
- 06a — `PhienQuet` (`XG/loi/quet.rs:148-298`):
  - Không đọc `PHAN_TICH` của kho Tách nữa và không dùng lại `QUET` cũ: mọi trang của mọi file vào hàng đợi (`can_quet = tong_trang`, `dung_lai = 0`). Kho Tách **không mở** trong phiên (bỏ tham số `kho_tach` của `bat_dau`, câu hỏi 2).
  - Đầu phiên ghi QUET mới cho từng file: đúng số trang (`doc_thong_tin_file`), `ket_qua = None` mọi trang → dừng giữa chừng không lẫn kết quả cũ; trang chưa tới = `chua_quet` (không chặn Thực hiện, như hiện tại).
  - Ghi mỗi ~1 s và khi kết thúc như cũ (`CHU_KY_GHI`, `ghi_xuong_kho`).
  - Nghi chỉ từ QUET: `lo::doc_nghi_chi_tiet` (`XG/loi/lo.rs:176-199`) đọc `kho_xg::doc_quet` thay `quet::ket_qua_da_co` (gộp Tách); `gop`, `gop_ket_qua`, `gop_huong`, `doc_hai_nguon`, `ket_qua_da_co`, `viec_can_chay` hết dùng → xoá (YAGNI).
  - `bo_lam_lai(kho_xg, ids)`: xoá `DUYET_FILE` các id (nhãn B/C + xác nhận xoay). **Giữ** thao tác xoay riêng (câu hỏi 3).
- 06b — GUI (`XG/gui/scan_huong.rs` mới, chuyển `bat_dau_quet` / `nhan_chuan_bi_quet` / `theo_doi_quet` / `hop_quet` / `vi_tri_quet` từ `loc_nghi.rs:564-780`):
  - `bam_scan_huong()`: đang chuẩn bị / đang quét → `phien.dung()` (nút luôn bật, đang chạy hiện trạng thái nhấn + tip "Dừng"; `thanh_tren.rs:424-430`, `thanh_mini.rs:203-205` hiện tắt khi quét); có file tick đã quét **và** `bang.co_sua_tay(tick)` → mở hộp hỏi; còn lại → chạy.
  - Hộp hỏi (khung `hop::hop_xg`, nút `nut_hop`): "Scan hướng lại từ đầu?" · "Nhãn Trắng / Nội dung và xác nhận xoay của các file đã tick sẽ mất; trang được phân tích lại theo Cấu hình." · Huỷ · **Phân tích lại** (xanh). Chép ý `TA/gui/ve.rs:290-315`.
  - Đồng ý: `bo_lam_lai` → xoá lịch sử hoàn tác nhóm lưới + bước duyệt của BoVung (`bo_buoc_duyet_cuoi` lặp / thêm `bo_moi_buoc_duyet`) → dựng lại mô hình → chạy.
  - Chưa quét lần nào: không hỏi, giữ nhãn tay đã gán (B ở Tất cả trước khi Scan vẫn còn), chạy.
  - Hộp tiến độ: bỏ dòng "dùng lại từ bộ nhớ" (`loc_nghi.rs:721-724`); còn file i/N · trang j, số Nghi, Dừng; xong → tự sang bộ lọc Nghi đầu tiên còn trang (giữ `ap_du_lieu_nghi` `loc_nghi.rs:527-535`).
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
- Create (06b): `XG/gui/scan_huong.rs`. Modify: `XG/gui/loc_nghi.rs` (xoá phần chuyển), `XG/gui/thanh_tren.rs:424-430`, `XG/gui/thanh_mini.rs:203-205`, `XG/gui.rs` (`hop_quet` → `hop_scan_huong`, hộp hỏi trong `hop_phu_mo` `gui.rs:835`), `XG/gui/tests.rs`.

## Implementation Steps
1. 06a: viết test lõi → đỏ; đổi `chay_phien`, `bat_dau`, `doc_nghi_chi_tiet`; xoá hàm gộp; sửa `kiem_thu_tai.rs`.
2. 06b: viết test GUI → đỏ; tạo `scan_huong.rs`; nút bật khi đang chạy; hộp hỏi; `bo_lam_lai`.
3. Chạy `xoa_ghim` + `kiem_thu_tai` biên dịch (`cargo test --no-run`).

## Tests First
06a (trong `XG/loi/quet.rs`, `XG/loi/lo.rs`):
- `quet_hai_lan_lan_hai_chay_lai_mo_hinh_moi_trang` (viết lại `quet_lan_dau_ghi_quet_lan_hai_dung_lai_het`): lượt 2 `(can_quet, da_quet, dung_lai) == (4, 4, 0)`.
- `co_ket_qua_tach_van_chay_mo_hinh_va_khong_mo_kho_tach` (viết lại `co_san_ket_qua_tach_thi_khong_ve_khong_chay_mo_hinh_va_khong_ghi_kho_tach`): kho Tách có PHAN_TICH đủ → vẫn `da_quet == 4`; bytes kho Tách (`dung_luong()` + `phan_tich(id)`) không đổi.
- `dung_giua_chung_quet_khong_lan_ket_qua_cu` (viết lại `dung_giua_chung_giu_phan_da_quet_va_lan_sau_quet_tiep`): QUET cũ đủ 4 trang, quét lại rồi dừng ngay → QUET mới có ≤ phần đã quét, còn lại `None`; lượt sau chạy lại 4.
- `nghi_chi_tu_quet_khong_gop_tach` (viết lại `lo::doc_nghi_theo_ket_qua_quet_va_duyet_da_luu` nếu nó dựa vào gộp Tách; nếu không thì giữ + thêm khẳng định).
- `bo_lam_lai_xoa_duyet_giu_xoay_rieng`.
- Xoá: `gop_tach_va_quet_uu_tien_tach_va_tang_2` (hàm bị xoá). Giữ: `nhom_trang_duoi_nguong_khong_bi_bo`, `doi_cau_hinh_doi_nhom_khong_quet_lai`, `trang_chua_quet_duoc_dem`, `duyet_xoay_xac_nhan_va_ve_nhu_cu`, `liet_ke_va_dem_nhieu_file`, `file_khong_doc_duoc_bao_loi_khong_lam_hong_file_khac`.

06b (trong `XG/gui/tests.rs`):
- `scan_huong_lan_hai_khong_sua_tay_chay_lai_khong_hoi`.
- `scan_huong_co_nhan_tay_hoi_huy_giu_nguyen` / `…_dong_y_bo_nhan_va_chay_lai`.
- `scan_huong_dang_chay_bam_lai_la_dung` — `GiaiDoan::DaDung` < 1 s, hộp báo "Đã dừng".
- `gan_b_truoc_khi_scan_lan_dau_khong_hoi_va_giu_nhan`.
- `scan_huong_dong_y_lam_lai_xoa_lich_su_hoan_tac` — Ctrl+Z sau làm lại không trả nhãn cũ.
- Viết lại đoạn cuối `scan_tu_chon_nghi_trang_duyet_het_roi_nghi_xoay_xac_nhan_dem_giam_hoan_tac`: thay "dùng lại từ bộ nhớ: 8 trang" bằng: bấm Scan → hộp hỏi (đã có nhãn) → Phân tích lại → xong, `da_quet == 8`, `dem == (4, 2)`.

## Success Criteria
- Tiêu chí 1–3 của plan.md đạt; `rg "ket_qua_da_co|gop_huong|doc_hai_nguon" dema4_rs/src` rỗng; `TA/` không đổi.

## Risk Assessment
| Rủi ro | K × A | Giảm thiểu |
|---|---|---|
| Mất lợi thế dùng lại: 1 000 file ≈ 50 s mỗi lần | Cao × Trung | Đúng yêu cầu; hộp tiến độ + Dừng; ghi rõ ở tip nút |
| Dừng giữa chừng để kho nửa vời | Trung × Cao | QUET trống ghi trước, kết quả ghi theo trang; test dừng |
| Xoá DUYET_FILE nhầm file không tick | Thấp × Cao | `bo_lam_lai` nhận đúng id file tick; test 2 file (1 tick) |
| Bước duyệt cũ trong hoàn tác BoVung khôi phục nhãn đã bỏ | Trung × Trung | Xoá bước duyệt khi làm lại; test riêng |
| Trang index (Tách đã đọc mã) nay được chạy hướng → có thể thêm Nghi xoay ở tờ index | Thấp × Thấp | Chấp nhận (Xóa ghim không biết index); ghi trong báo cáo |

Rollback: 06a/06b commit riêng; revert 06b giữ được nút cũ trên lõi mới chỉ khi sửa lại chữ ký gọi — nên revert cả hai cùng lúc. QUET cùng định dạng, không cần chuyển dữ liệu.
