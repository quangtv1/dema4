---
phase: 6
title: "Thanh công cụ 1 hàng, Trang chọn, phím, Cấu hình, sửa test gãy"
status: pending
priority: P1
release: R1
dependencies: [2, 3]
---

# Phase 06 — Thanh công cụ + trạng thái + Trang chọn [Chuyển + Mới, 24h, R1]

## Tổng quan

Thay thanh 2 nửa (`gui/thanh_tren.rs:1-5`) bằng **1 hàng** theo prototype; Crop, nhóm Xoay, Trang chọn; mở rộng `BoVung`; chuyển File đích vào Cấu hình. Khai báo trạng thái màn cần cho 07 trong `gui.rs`. 07 chạy **sau** 06 (không song song) nên tự sửa điểm gọi trong `gui.rs` khi đổi chữ ký — không cần hàm rỗng. Điểm gọi cho R2 (08 ∥ 09) do 08 giữ `gui.rs`, 09 gọi hộp từ `chay.rs:263 cac_hop`. Sửa ngay các test bị gãy để `cargo test` xanh.

## Yêu cầu

Hàng công cụ (prototype `toolsHtml()`):
1. Radio `◉ Xóa ghim ○ Crop` (Tab).
2. Xóa ghim: Góc TT / TP / DT / DP · 4 Mép · Vùng xoá (−) / Bảo vệ (+). Crop: 4 Mép (dải cắt, bật → 3 %) · Khung giữ · `Frame ▾` (Tự do, A4 / A3 / A5 dọc · ngang, Letter, Legal, Theo nội dung).
3. Phạm vi: Mọi trang / Trang lẻ / Trang chẵn / Trang chọn (huy hiệu số trang chọn); + Vô đối khi vẽ / chọn vùng xoá vẽ. Mỗi công cụ nhớ phạm vi; Crop mặc định Trang chọn.
4. AI layout (biểu tượng nhận diện layout) · ☐ Nền trắng.
5. Trái 90° · Phải 90° · Nghiêng `[−] ━●━ [+] 0,0°` (±45°, `goc_tu_thanh`, vạch ±5 ±15 ±45, bước 0,1° — Shift 1°, Alt 5°, ô số, `↺ 0°`, bấm đúp = 0). Xoay / nghiêng áp **theo phạm vi như vùng**: Mọi / Lẻ / Chẵn → chung (mọi file tick), Trang chọn → từng trang chọn (mở rộng so với prototype).
6. Xoá vẽ · Hoàn tác · ⚙ Cấu hình (`self.mo_cau_hinh = true`, đã nối `app/mod.rs:455`). Nút Scan hướng thêm ở R2 (phase 08).
- Bề rộng (`ctx.content_rect().width()`): ≥ 1840 nhãn dưới biểu tượng; < 1840 chỉ biểu tượng; ≤ 1549 gọn; ≤ 1345 chặt nhất (prototype `@media` dòng 166, 199, 203).
- Gỡ: Đầu vào / File đích (`thanh_tren.rs:339-399`), khối Vùng / Mức xoá (`:233 khoi_vung`), ⊕/⊖ trên trang, thanh xoay khi rê chuột, chỉ báo Ghi ra.
- Phím (`gui.rs:685 phim`, chặn ô chữ `:686`): Tab đổi công cụ (`consume_key`); **R** = xoay phải 90°, **Shift+R** = 180° theo phạm vi / lựa chọn hiện tại; `[ ]` nghiêng (thay chuyển file `:692-693, 708-713`); **Alt+← / Alt+→** file trước / sau; `0` nghiêng về 0; Ctrl+A theo tiêu điểm (cột ảnh nhỏ → trang, còn lại → vùng).
- Chạy ở R1: giữ hộp hỏi cũ (`chay.rs:167`); nhãn nút → "Thực hiện (N)" (`chay.rs:95,108`); `da_sua` (`:146`) tính cả thao tác riêng.

### Trang chọn

`gui/chon_trang.rs` (mới) bọc `giao_dien::bo_chon::BoChon` (phase 02): bấm = chỉ trang đó · Ctrl/Cmd = thêm / bỏ · Shift = dải từ neo · Ctrl+A (tiêu điểm cột ảnh nhỏ) = mọi trang · Esc = về trang đang xem; trang đang xem luôn trong lựa chọn (prototype `chonTrang` ~dòng 800).

## Kiến trúc

### `gui.rs` (`ManXoaGhim :186`)

- Trạng thái mới: `cong_cu`, `pham_vi: [LocTrang; 2]`, `chon_trang`, `bam_dup: Option<(u32, Instant)>` (400 ms), `keo_crop` (giữ khung trước khi kéo để Esc trả về). `LocTrang::TungTrang` → `TrangChon`.
- `them_ve :780-786`: Mọi / Lẻ / Chẵn → `PhamVi::ThuMuc`; Trang chọn / Vô đối → mỗi trang chọn 1 vùng riêng. Bỏ `PhamVi::File`.
- Mở file → `kho::chuyen_vung_rieng_cu` (phase 03).
- Mã xem trước (`:544`) gồm `BienDoiTrang` của trang.

### `gui/sua_vung.rs` (`BoVung`)

- `Buoc` gồm thao tác chung + riêng (và để chỗ cho duyệt ở R2); `bat_tat(v, cat, ds_trang)` (`:116`) theo `(vi_tri, la_cat)`; chỗ gọi `thanh_tren.rs:120`, `thanh_mini.rs:116,123`, `gui.rs:772`.
- `them_ve` (`:137`): `Giu`, nhiều trang; 1 khung / trang / mức, vẽ lại thay khung cùng mức, vẽ xong → chế độ sửa.
- `doi_ap_trang` (`:291`): đổi phạm vi chuyển vùng chung ↔ riêng.
- `xoay(pham_vi, ds_trang, delta)`: Mọi / Lẻ / Chẵn → `tm.thao_tac`; Trang chọn → `vf.thao_tac` từng trang; cùng loại + cùng phạm vi thì thay; góc mới = góc hiệu lực ở trang đang xem + delta. `dat_nghieng(pham_vi, ds, tong, tu_dong)`, `nghieng_ve_0`, `dat_khung`, `hien_trong(cong_cu)`.
- Frame: bảng mm như prototype `KHO`; khoá tỉ lệ trong phiên; mở lại khớp ± 1 mm → hiện tên khổ.

### Widget / biểu tượng / Cấu hình / trợ giúp

- `gui/widget.rs`: `radio_nhom(.., huy_hieu)`, `thanh_nghieng`. `gui/bieu_tuong.rs`: biểu tượng mới, đăng ký `dang_ky`.
- `gui/the_cau_hinh.rs`: `CauHinhThuMuc` (`:39-60`) `ghi_de` → `ghi: CauHinhGhi` (Thư mục riêng / Cạnh file gốc / Ghi đè + Chọn… / Mặc định) trong Xuất file (`:277`).
- `chung/cau_hinh.rs:97 CauHinhXoaGhim`: `kieu_bo: LuoiO | CaroCheo` (Hiển thị → Kiểu phần bỏ). Không thêm ngưỡng hướng (dùng `tin_cay_xoay` của Tách ở R2).
- `gui/hop.rs:100`: bảng phím theo `helpHtml()`, **bỏ / sửa 4 dòng trái quyết định**: ⊕ trên trang, thanh xoay khi rê chuột, "Crop mặc định cắt 4 dải 3 %" (→ "bật mép: cắt 3 %"), "trang dưới ngưỡng tự gán Trắng… bỏ khi xuất" (dòng Nghi thêm ở R2). Thêm R / Shift+R, Alt+← / Alt+→.

### Test gãy — sửa ngay trong phase này

`xoa_ghim/gui/tests.rs:56` (`LocTrang::TungTrang`), `:106` (`PhamVi::File`), `:355` (`khoi_vung`), `:707-733` (dropdown Ghi đè trên thanh) → viết lại theo hành vi mới (Trang chọn, vùng chung, thanh nổi ở 07 thì tạm kiểm Mức xoá qua `BoVung`, Ghi đè ở Cấu hình).

## File liên quan

- Sửa: `xoa_ghim/gui.rs`, `gui/{thanh_tren, thanh_mini, bieu_tuong, widget, sua_vung, the_cau_hinh, hop, chay, tests}.rs`, `chung/cau_hinh.rs`. Tạo: `gui/chon_trang.rs` (+ `gui/thanh_xoay.rs` nếu `thanh_tren.rs` > 800 dòng).

## Các bước

1. `BoVung` + Trang chọn + test. 2. Widget. 3. Thanh 1 hàng + 4 mức. 4. Phím. 5. Cấu hình. 6. Trợ giúp. 7. Sửa test gãy, `cargo test` xanh. 8. Chạy app.

## Kiểm thử

- `sua_vung` / `chon_trang`: Mọi trang → chung kể cả `id_file = None`; Trang chọn 3 trang → 3 vùng `MotTrang`; Ctrl+A 200 trang × 4 mép cắt = 800 vùng tạo / lưu / hoàn tác được; bật mép 2 lần → bỏ đúng trang chọn; đổi phạm vi chuyển danh sách + hoàn tác; Ctrl / Shift / Ctrl+A / Esc; R Mọi trang ×2 → 1 mục chung 180°; R ở Trang chọn 2 trang → 2 mục riêng; Shift+R +180; `dat_nghieng` tự động 1,2° tổng 2,0° → tay 0,8°; mỗi công cụ nhớ phạm vi; Alt+→ đổi file.
- `chung/cau_hinh.rs`: `kieu_bo` đọc / ghi, file cũ → mặc định.
- `cargo test --release` xanh (test gãy đã sửa).

## Rủi ro

| Rủi ro | K × A | Giảm thiểu |
|---|---|---|
| Vượt giờ (thanh × 4 mức + Trang chọn + phím + Cấu hình) | TB × TB | 24h theo đánh giá; tách `thanh_xoay.rs` |
| Tab bị egui dùng chuyển focus | TB × TB | `consume_key` đầu khung hình |
| Xoay chung vs Trang chọn cùng trang khó hiểu | TB × TB | Dòng trạng thái / huy hiệu (07) hiện góc cuối; tooltip ghi phạm vi |
| Phím R đụng X B C R của menu chuột phải | Thấp × Thấp | Menu mở thì phím thuộc menu |
