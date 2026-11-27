---
phase: 5
title: "Scan hướng trên động cơ Tách, đo nghiêng, duyệt, bỏ trang"
status: pending
priority: P1
release: R2
dependencies: [1, 3]
---

# Phase 05 — Scan hướng (dùng lại động cơ Tách) + nghiêng + duyệt [Mới, 7h, R2]

## Tổng quan

"Scan hướng" = Phân tích của Tách chạy cho các file đã tick, **bỏ quét mã**, kết quả lưu **riêng** ở kho Xóa ghim (phương án B — không ghi kho Tách). Không viết pipeline mới: lập việc → `chung::phan_tich::hang_doi::chay` → ghi bản ghi `QUET` bằng `cache_trang::ma_hoa`. Thêm đo nghiêng (Tự chỉnh nghiêng), nhóm Nghi trắng / Nghi xoay, thao tác duyệt, bỏ trang gán Trắng.

## Yêu cầu

- Cấu hình phân tích = `cfg.cau_hinh_phan_tich()` (`chung/cau_hinh.rs:579`, ngưỡng % đã đổi ra tỷ lệ) với `quet_ma = false`: dùng **chung** ngưỡng trắng / nghi và `tin_cay_xoay` của Cấu hình Tách; không có `nguong_huong` riêng.
- Hướng chỉ chạy ở trang mà Tách chạy (trang Nội dung — `la_noi_dung`, phase 01); tầng 2 theo `can_tang_2` như Tách.
- Số luồng = `hang_doi::so_luong_mac_dinh()` (N−1, như Tách) → lần đầu không chậm hơn Phân tích Tách (cùng code).
- Nguồn kết quả theo thứ tự (chỉ đọc kho Tách): `PHAN_TICH` của kho Tách (`Kho::phan_tich(id)`, `chung/kho.rs:445`) → `QUET` của kho Xóa ghim → còn thiếu thì chạy.
- Trang dưới ngưỡng trắng **và** giữa 2 ngưỡng → Nghi trắng (dưới ngưỡng: chọn sẵn nhãn Trắng). Không tự bỏ trang nào.

## Kiến trúc

### Bản ghi (thêm vào `loi/kho.rs`, mã đã để dành ở phase 03)

| Bản ghi | Khoá | Nội dung |
|---|---|---|
| `QUET` = `KHAC_TU+6` | id PDF | đúng định dạng `cache_trang::ma_hoa(khoa, &[TrangCache])` (`cache_trang.rs:127,168`) — khỏi codec mới; `khoa` = `KhoaFile` của đường dẫn lúc quét (chỉ để giữ định dạng, tra theo id) |
| `NGHIENG` = `KHAC_TU+7` | id PDF | thưa `(trang, nghieng_01: i16)`, phiên bản 3 |
| `DUYET_FILE` = `KHAC_TU+8` | id PDF | thưa `(trang, nhan: Trắng / Nội dung, xac_nhan_xoay)`, phiên bản 3 |

- `don`: cả 3 theo `con_song`. Gói phiên: thêm `DUYET_FILE` (nhãn người dùng); không gói `QUET` / `NGHIENG` (đo lại được).
- Giải mã: kiểm số mục × cỡ ≤ byte còn lại (như phase 03), không giới hạn cố định.

### `loi/quet.rs` (mới)

- `ket_qua_da_co(kho_tach, kho_xg, ids) -> Vec<Vec<TrangCache>>` — gộp `PHAN_TICH` Tách (trang đã có) với `QUET`.
- `quet(kho_tach, kho_xg, viec: &[(PathBuf, Id)], ch, dung) -> Receiver<SuKienPhanTich>` — `viec_con_thieu(&da_co, &ch)` (phase 01) → `HangDoi` + `hang_doi::chay(hang, pdf, ch, so_luong_mac_dinh(), gui)` (`hang_doi.rs:83`) → bên nhận gộp `TrangCache` theo file, ghi `QUET` theo lô (`ghi_khac` + `day` ~1 s). Đếm `dung_lai` để hộp tiến độ hiện "dùng lại từ bộ nhớ: N trang".
- `phan_nhom(ket_qua, duyet, thao_tac, ch) -> NhomTrang { nghi_trang: Vec<(u32, goi_y_trang: bool)>, nghi_xoay: Vec<(u32, u16)>, bo: Vec<u32> }`:
  - `nghi_trang` = `phan_loai` ra Trắng hoặc Nghi, chưa có nhãn;
  - `nghi_xoay` = `ket_luan(huong, ch.tin_cay_xoay)` ≠ 0° và chưa `xac_nhan_xoay`;
  - `bo` = trang có nhãn Trắng.
- Thao tác duyệt thuần (bê ngữ nghĩa + kịch bản test của `bang_trang.rs:201-420` `xoay_de_xuat` / `xac_nhan_xoay`, `phong_to.rs:502-645`): `xoay_thu(vf, trang, goc)` (thêm `ThaoTac Xoay MotTrang`), `ve_nhu_cu(vf, trang)`, `xac_nhan_xoay`, `gan_nhan`.

### `loi/nghieng.rs` (mới) + nối Tự chỉnh nghiêng

- `do_nghieng(&Anh) -> i16`: xám, thu ~1000 px, bỏ viền 3 %, nhị phân (tối hơn nền > 40), projection profile ±5° (thô 0,5°, tinh 0,1°), tỉ số đỉnh < 1,05 hoặc |θ| < 0,3° hoặc mực < 0,5 % → 0. Đo trên ảnh gốc.
- Nối: `loi/xuat.rs` / `lo.rs` — `tc.tu_nghieng` → trang chưa có `NGHIENG` thì vẽ, đo, ghi; đo 0 và không việc khác → chép nguyên trang. `gui/xem_truoc.rs` (`:40,:47,:182`) đo trang đang xem khi bật. `gui/the_cau_hinh.rs` thẻ Tự động: ô "Tự chỉnh nghiêng".
- `VungChay` thêm `bo_trang`; `ma_cau_hinh` nối thêm danh sách bỏ khi có (phase 09 bật bỏ trang khi chạy).

## File liên quan

- Tạo `xoa_ghim/loi/{quet, nghieng}.rs`. Sửa `xoa_ghim/loi/{kho, lo, xuat}.rs`, `xoa_ghim/gui/{xem_truoc, the_cau_hinh}.rs`, `app/phien_lam_viec/xoa_ghim.rs` (gói `DUYET_FILE`).

## Các bước

1. Bản ghi + test. 2. `quet.rs` trên `hang_doi`. 3. `phan_nhom` + thao tác duyệt + test. 4. `nghieng.rs` + nối xuất / xem trước / Cấu hình.

## Kiểm thử

- Kho Tách có kết quả đủ cho file → `quet` không gửi việc nào (0 vẽ, 0 mô hình); quét lần 2 → `dung_lai` = tổng; dừng giữa chừng giữ phần đã quét; kho Tách **không bị ghi** (so `dung_luong()` kho Tách trước / sau).
- `phan_nhom`: trang dưới ngưỡng trắng vào Nghi trắng, chưa bỏ; áp Trắng → bỏ; nhãn C → không bỏ; đổi ngưỡng Cấu hình Tách → nhóm đổi, không quét lại; `tin_cay_xoay` đổi → Nghi xoay đổi.
- Duyệt: xoay thử → xác nhận → rời Nghi xoay, thao tác còn; về như cũ → mất.
- `nghieng`: dòng tổng hợp ±0,5 / ±1,5 / ±3 / ±5° → sai ≤ 0,2°; 0,2° → 0; trắng → 0; viền đen 4 % + 2° → ≈ 2°.
- Xuất: `tu_nghieng` + đệm → không vẽ trang không đổi; trang bỏ không có trong file ra; `ma_cau_hinh` đổi theo nhãn.
- Tải (10b): `xoa_ghim_quet`.

## Rủi ro

| Rủi ro | K × A | Giảm thiểu |
|---|---|---|
| 2 bản kết quả (Tách và Xóa ghim) lệch nhau | TB × Thấp | Đọc Tách trước; cùng động cơ + cùng cấu hình nên kết quả như nhau |
| Trang Nghi trắng không có hướng (Tách không chạy) | Chắc × Thấp | Đúng như Tách; gán Nội dung xong, Scan lại chạy hướng trang đó (`viec_con_thieu` thấy thiếu) |
| Đo nghiêng sai trên bảng / ít chữ | TB × TB | Ngưỡng, chặn ±5°, người dùng chỉnh tay |

Rollback: revert; bản ghi mới bị bản cũ bỏ qua.
