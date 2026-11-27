---
phase: 6
title: "Thanh công cụ 1 hàng, trạng thái màn, chọn trang, Cấu hình"
status: pending
priority: P1
dependencies: [2, 3]
---

# Phase 06 — Thanh công cụ + trạng thái + Trang chọn [Chuyển 10h + Mới 5h = 15h — +1h xoay / nghiêng chung]

## Tổng quan

Thay thanh 2 nửa hiện tại (`gui/thanh_tren.rs:1-5`: Góc / Cạnh / Tùy biến + cột lọc + khối Vùng / Rộng / Cao / Mức xoá ‖ Đầu vào / File đích / tuỳ chọn) bằng **1 hàng** theo prototype; thêm công cụ Crop, nhóm Xoay, chọn trang tuỳ ý ("Trang chọn"), nút Scan hướng / ⚙; mở rộng `BoVung`. Đây là chủ của `gui.rs` (trạng thái cho 07 / 08 / 09 khai báo ở đây).

## Yêu cầu

Hàng công cụ (trái → phải, prototype `toolsHtml()`):
1. Radio `◉ Xóa ghim ○ Crop` (Tab).
2. Xóa ghim: Góc TT / TP / DT / DP · Mép trên / dưới / trái / phải · Vùng xoá (−) / Bảo vệ (+). Crop: 4 Mép (dải cắt) · Khung giữ · `Frame ▾` (Tự do, A4 / A3 / A5 dọc · ngang, Letter, Legal, Theo nội dung).
3. Radio phạm vi: Mọi trang / Trang lẻ / Trang chẵn / **Trang chọn** (huy hiệu số trang đang chọn); + Vô đối khi vẽ / chọn vùng xoá vẽ. **Mỗi công cụ nhớ phạm vi riêng**; Crop mặc định Trang chọn.
4. AI layout (biểu tượng nhận diện layout mới) · ☐ Nền trắng.
5. Trái 90° · Phải 90° · Nghiêng `[−] ━●━ [+] 0,0°` (±45°, phi tuyến `thao_tac::goc_tu_thanh`, vạch ±5 ±15 ±45, bước 0,1° — Shift 1°, Alt 5°, ô số gõ được, `↺ 0°`, bấm đúp thanh = 0; phím `[ ]` `0`). Xoay / nghiêng áp theo **phạm vi đang chọn như vùng**: Mọi / Lẻ / Chẵn → thao tác chung (mọi file tick), Trang chọn → từng trang chọn của file đang xem (mở rộng so với prototype).
6. Xoá vẽ · **Scan hướng** · Hoàn tác · **⚙ Cấu hình** (đặt `self.mo_cau_hinh = true` — đã nối ở `app/mod.rs:455`).
- Bề rộng (`ctx.content_rect().width()`, như `gui/widget.rs:325`): ≥ 1840 nhãn dưới biểu tượng; < 1840 chỉ biểu tượng; ≤ 1549 gọn (radio bỏ biểu tượng, thanh nghiêng bỏ −/+, rãnh 60, ô số 44); ≤ 1345 chặt nhất (nút 24 px, biểu tượng 20 px) — prototype `@media` dòng 166, 199, 203.
- **Gỡ** khỏi màn chính: Đầu vào, File đích (`thanh_tren.rs:339-399`), khối Vùng / Mức xoá (`:233 khoi_vung`), thanh mini kiểu cũ nếu không còn trong prototype (giữ `thanh_mini.rs` chỉ khi prototype còn nút thu gọn — kiểm lại khi làm), điểm ⊕/⊖ trên trang, thanh xoay nổi khi rê chuột, chỉ báo "Ghi ra".
- Mở file: menu Tệp tin / kéo thả / Ctrl+O, Ctrl+Shift+O (đã có `gui.rs:703-704`).

### Chọn trang (Mới)

- `gui/chon_trang.rs` (mới) bọc `giao_dien::bo_chon::BoChon` (phase 02) cho trang của file đang xem: bấm = chỉ trang đó · Ctrl/Cmd + bấm = thêm / bỏ · Shift + bấm = dải từ neo · Ctrl+A (khi tiêu điểm ở cột trang thu nhỏ) = mọi trang · Esc = về trang đang xem; trang đang xem luôn trong lựa chọn (prototype `chonTrang` ~dòng 800). Dùng ở trang thu nhỏ và chỗ trống trang Gốc (phase 07 gọi).
- Mọi thao tác với phạm vi Trang chọn áp **từng trang đang chọn** (góc / mép, vùng vẽ, dải cắt, khung giữ — kéo / đổi cỡ áp cùng độ dời, xoay, nghiêng, menu chuột phải).

## Kiến trúc

### `gui.rs` (`ManXoaGhim` `:186`)

- Thêm: `cong_cu: CongCu`, `pham_vi: [LocTrang; 2]` (theo công cụ), `chon_trang: ChonTrang`, `loc_trang_nghi: LocNghi { TatCa, NghiTrang, NghiXoay }` (08 dùng), `quet: Option<DangQuet>` (05/08), `nhom: NhomTrang` (05), `phong_to: Option<giao_dien::hop_phong_to::PhongTo>` (08), `hoi_thuc_hien: Option<HoiThucHien>` (09), `bam_dup: Option<(u32, Instant)>` (tự nhận bấm đúp 400 ms).
- `LocTrang` (`:59`): `TungTrang` → `TrangChon`.
- `them_ve` (`:780-786`): Mọi / Lẻ / Chẵn → `PhamVi::ThuMuc`; Trang chọn / Vô đối → mỗi trang chọn 1 vùng riêng. Bỏ `PhamVi::File`.
- Mở file: gọi `kho::chuyen_vung_rieng_cu` (phase 03) khi biết số trang.
- Mã xem trước (`:544`) gồm `BienDoiTrang` của trang → đổi xoay / nghiêng / cắt là Đích vẽ lại.
- Phím (`:685 phim`): Tab (`consume_key` khi không ô chữ / hộp — chặn đã có `:686`) đổi công cụ; `R` = xoay phải 90°, `Shift+R` = 180° (như Tách) theo phạm vi / lựa chọn hiện tại — cả ngoài bộ lọc Nghi; `[ ]` → nghiêng (**thay** chuyển file `:692-693, 708-713`); **Alt+← / Alt+→** = file trước / sau (cùng hành vi `chon_file` cũ); `0`; Ctrl+A theo tiêu điểm (cột ảnh nhỏ → trang; còn lại → vùng như cũ).
- Chú thích đầu `gui.rs:1-9`, `thanh_tren.rs:1-5` viết lại đúng bố cục mới.

### `gui/sua_vung.rs` (`BoVung`)

- `Buoc` gồm `thao_tac` + duyệt; `bat_tat(v, cat, trang_ds)` (`:116`) theo `(vi_tri, la_cat)` và danh sách trang (Trang chọn: bỏ / thêm ở các trang chọn — prototype `batTatGoc`); chỗ gọi `thanh_tren.rs:120`, `thanh_mini.rs:116,123`, `gui.rs:772`.
- `them_ve` (`:137`) nhận `Giu`, nhiều trang; khung giữ: 1 khung / trang / mức — vẽ lại thay khung cùng mức; vẽ xong → chế độ sửa.
- `doi_ap_trang` (`:291`): đổi phạm vi chuyển vùng giữa chung ↔ riêng.
- Mới: `xoay(pham_vi, ds_trang, delta)` — Mọi / Lẻ / Chẵn ghi `tm.thao_tac` (chung), Trang chọn ghi `vf.thao_tac` từng trang; cùng loại + cùng phạm vi thì thay (không thêm mục); góc mới = góc **đang hiệu lực** ở trang đang xem + delta; `dat_nghieng(pham_vi, ds, tong, tu_dong)` (thanh hiện tổng hiệu lực, lưu phần tay), `nghieng_ve_0`, `dat_khung(c, KhungCat)`, `hien_trong(cong_cu)`.
- Frame: bảng mm như prototype `KHO`; khoá tỉ lệ chỉ trong phiên; mở lại → khớp khổ ± 1 mm thì hiện tên khổ.

### Widget / biểu tượng

- `gui/widget.rs`: `radio_nhom(.., huy_hieu: Option<usize>)`, `thanh_nghieng(ui, &mut do_01, gon)`.
- `gui/bieu_tuong.rs`: tab Xóa ghim / Crop, Khung giữ, Frame, Xoay trái / phải, Trang chọn, AI layout (nhận diện layout), Scan hướng, ⚙ — theo bộ icon mặc định của prototype; đăng ký ở `dang_ky`.

### Cấu hình (`gui/the_cau_hinh.rs`, `chung/cau_hinh.rs`)

- `CauHinhThuMuc` (`:39-60`): `ghi_de` → `ghi: CauHinhGhi` (Thư mục riêng / Cạnh file gốc / Ghi đè + Chọn… / Mặc định) trong thẻ Xuất file (`the_xuat :277`) — chuyển từ thanh công cụ.
- Thẻ Tự động (theo thư mục): Tô nền trắng, Tự chỉnh nghiêng (`TuyChon.tu_nghieng`), ngưỡng tin cậy hướng.
- `CauHinhXoaGhim` (`chung/cau_hinh.rs:97`): `kieu_bo: LuoiO | CaroCheo` (Hiển thị → Kiểu phần bỏ), `nguong_huong: f32` (0,80), `nho_thuc_hien: Option<(KieuGhi, bool tat_ca)>` (hộp Thực hiện **chỉ chọn sẵn** lần sau, hộp luôn hiện); đọc / ghi khoá `xg_*` như trường cũ.

### Trợ giúp (`gui/hop.rs:100`)

Bảng phím theo `helpHtml()` (bỏ 2 dòng cũ: ⊕ trên trang, thanh xoay khi rê chuột).

## File liên quan

- Sửa: `xoa_ghim/gui.rs`, `gui/{thanh_tren, thanh_mini, bieu_tuong, widget, sua_vung, the_cau_hinh, hop}.rs`, `chung/cau_hinh.rs`. Tạo: `gui/chon_trang.rs`.
- Không đụng: `khung_trang.rs`, `ve_vung.rs`, `xem_truoc.rs` (07), `chay.rs`, `danh_sach.rs` (09), `tests.rs` (10).

## Các bước

1. `BoVung` + Trang chọn (`chon_trang.rs`) + test. 2. Widget. 3. Viết lại `thanh_tren.rs` + 4 mức bề rộng (tách nhóm Xoay sang `gui/thanh_xoay.rs` nếu file > 800 dòng). 4. Phím. 5. Cấu hình. 6. Trợ giúp. 7. Build + chạy app.

## Kiểm thử

- Unit `sua_vung` / `chon_trang`: Mọi trang → chung kể cả khi `id_file = None`; Trang chọn 3 trang → 3 vùng `MotTrang`; bật mép ở Trang chọn 2 lần → bỏ đúng các trang chọn; đổi phạm vi chuyển danh sách + hoàn tác; Ctrl / Shift / Ctrl+A / Esc; trang đang xem luôn trong lựa chọn; xoay Mọi trang +90 ×2 → 1 mục chung 180° trong `tm.thao_tac`; Trang chọn 2 trang R → 2 mục riêng; Shift+R → +180; Alt+→ đổi file; `dat_nghieng` tự động 1,2° tổng 2,0° → tay 0,8°; mỗi công cụ nhớ phạm vi.
- Unit `chung/cau_hinh.rs`: đọc / ghi 3 trường mới, file cấu hình cũ → mặc định.
- Ảnh chụp 4 mức bề rộng: phase 10.

## Rủi ro

| Rủi ro | K × A | Giảm thiểu |
|---|---|---|
| Gỡ khối thuộc tính / Đầu vào trước khi 07 / 09 thay | Chắc × TB | Cùng nhánh, cùng bản phát hành |
| `[ ]` hết chuyển file | TB × Thấp | Alt+← / Alt+→ + nút ◂ ▸; ghi trợ giúp |
| Xoay chung vs Trang chọn cùng trang khó hiểu | TB × TB | Dòng trạng thái + huy hiệu ảnh nhỏ hiện góc cuối; tooltip nút xoay ghi phạm vi |
| Phím R đụng chữ X B C R của menu chuột phải | Thấp × Thấp | Menu mở thì phím thuộc menu (như prototype) |
| Tab bị egui dùng chuyển focus | TB × TB | `consume_key` đầu khung hình |
| Trang chọn × nhiều vùng vượt `TOI_DA_VUNG` | TB × TB | Báo "quá 500 vùng riêng" thay vì cắt im lặng |

## Câu hỏi mở

- Không còn (user chốt: R / Shift+R xoay, `[ ]` nghiêng, Alt+← / Alt+→ đổi file; Nhớ lựa chọn chỉ chọn sẵn).
