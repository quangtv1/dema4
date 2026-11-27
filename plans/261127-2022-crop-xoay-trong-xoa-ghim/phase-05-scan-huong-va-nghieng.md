---
phase: 5
title: "Scan hướng + đo nghiêng + đệm theo id nội dung"
status: pending
priority: P1
dependencies: [1, 3]
---

# Phase 05 — Scan hướng, trang trắng, đo nghiêng [Mới, 10h]

## Tổng quan

"Scan hướng" = bước Phân tích như Tách, chạy 1 lần khi bấm: mọi trang các file đã tick → hướng đề xuất (mô hình `chung::huong_trang`) + độ phủ mực (`chung::chi_so_trang`, ngưỡng của Tách). Kết quả đệm theo id nội dung PDF; quét lại chỉ dùng lại. Không tự sửa gì: sinh danh sách Nghi trắng / Nghi xoay để duyệt (phase 08); trang dưới ngưỡng trắng **cũng vào Nghi trắng** (nhãn chọn sẵn Trắng), chỉ bỏ khi người duyệt áp Trắng. Không ghi ngược kho Tách. Kèm đo nghiêng ±5° cho "Tự chỉnh nghiêng" (Cấu hình).

## Yêu cầu

- Nguồn theo thứ tự: (1) đệm Xóa ghim `QUET`; (2) kho Tách `Kho::phan_tich(id)` → `TrangCache.ket_qua { chi_so, huong }` (`chung/kho.rs:445`, kiểu đã ở `chung` sau phase 01); (3) vẽ 150 dpi như `tach_van_ban/loi/phan_tich.rs:111` và tính.
- Phân loại như Tách: `phan_loai(cs, nguong_trang, nguong_nghi)` (mặc định 1,0 / 3,2 — `chung/cau_hinh.rs:279-280`, đọc từ `CauHinh.tach`, là cấu hình chung): Trắng và Nghi → đều vào Nghi trắng (Trắng: chọn sẵn nhãn Trắng). Hướng chỉ chạy cho trang không Trắng; `ket_luan(pb, nguong_huong)` khác 0° → Nghi xoay. `nguong_huong` (mặc định 0,80) thêm vào `CauHinhXoaGhim` (phase 06 sửa `chung/cau_hinh.rs`; phase này nhận qua tham số).
- Dừng được giữa chừng; giữ phần đã quét. Chưa có mô hình hướng → báo (mô hình nhúng sẵn trong exe nên thực tế luôn có; nhánh lỗi nạp ONNX vẫn phải xử lý).
- Đo nghiêng: ±5°, < 0,3° → 0, mực < 0,5 % → 0.

## Kiến trúc

### `loi/kho_quet.rs` (mới) — codec 2 bản ghi khai báo ở phase 03

- `QUET`: theo trang `{ co: u8 (bit0 có chỉ số, bit1 có hướng, bit2 có nghiêng), dam: f32, mau: f32, tang_1: [f32;4], tang_2: Option<[f32;4]>, nghieng: i16 }`; phiên bản 3, giới hạn số trang 100 000.
- `DUYET_FILE`: danh sách thưa `(trang, nhan: 0 không / 1 Trắng / 2 Nội dung, xac_nhan_xoay: bool)`.
- `doc_quet / ghi_quet / doc_duyet / ghi_duyet`.

### `loi/quet.rs` (mới)

- `quet_thu_muc(kho_tach, kho_xg, viec: &[(PathBuf, Id)], ng: NguongQuet, dung, bao: impl Fn(TienDoQuet))` — song song theo file trên `xuat::pool()`, mô hình giữ theo luồng (`thread_local!` `RefCell<Option<MoHinhHuong>>`); đếm `dung_lai` (trang lấy từ đệm / kho Tách) để hộp tiến độ hiện "dùng lại từ bộ nhớ: N trang" (prototype `quetHtml`; bỏ dòng "Trắng (tự bỏ)" của prototype).
- **Tốc độ**: lần đầu không chậm hơn Phân tích Tách trên cùng file — cùng dpi 150, cùng thu 100 dpi cho chỉ số, hướng chỉ cho trang không trắng, cùng số luồng (`xuat::pool()` so với hàng đợi Tách `tach_van_ban/loi/hang_doi.rs`); đo ở phase 10.
- `phan_nhom(quet, duyet, thao_tac, ng) -> NhomTrang { nghi_trang: Vec<u32>, nghi_xoay: Vec<(u32, u16)>, bo: Vec<u32> }`:
  - `bo` = trang có nhãn Trắng (chỉ do người duyệt áp);
  - `nghi_trang` = (dưới ngưỡng trắng hoặc giữa 2 ngưỡng) và chưa có nhãn; kèm `goi_y_trang` (dưới ngưỡng trắng) để chọn sẵn nhãn;
  - `nghi_xoay` = hướng đề xuất ≠ 0 và chưa `xac_nhan_xoay`.
- Thao tác duyệt (thuần, test được, giao diện chỉ gọi): `xoay_thu(vf, trang, goc)` (thêm `ThaoTac Xoay MotTrang`), `ve_nhu_cu(vf, trang)` (bỏ thao tác xoay trang đó), `xac_nhan_xoay(duyet, trang)`, `gan_nhan(duyet, trang, Trang|NoiDung)`.
- `bo_trang(file)` → đưa vào `VungChay.bo_trang` (phase 04) và `ma_cau_hinh`.

### `loi/nghieng.rs` (mới)

- `do_nghieng(&Anh) -> i16` (0,1°, góc cần xoay để thẳng, cùng dấu `bien_doi::xoay_nghieng`): xám, thu cạnh dài ~1000 px, bỏ viền 3 %, nhị phân (tối hơn nền > 40), projection profile (phương sai tổng hàng sau dịch cột) quét −5…5 bước 0,5° rồi tinh 0,1°, tỉ số đỉnh < 1,05 → 0. Nghiêng đo trên ảnh gốc (phép quay phẳng giao hoán với xoay 90°). Kết quả ghi vào `QUET.nghieng`.

## File liên quan

- Tạo: `xoa_ghim/loi/{kho_quet, quet, nghieng}.rs` (+ dòng `pub mod`).

## Các bước

1. `kho_quet.rs` + test codec. 2. `nghieng.rs` + test ảnh tổng hợp. 3. `quet.rs`: nguồn, song song, dừng, tiến độ. 4. `phan_nhom` + thao tác duyệt + test. 5. Đo tốc độ.

## Kiểm thử

- `kho_quet`: khứ hồi, cụt / thừa / vượt giới hạn → `None`.
- `nghieng`: dòng chữ tổng hợp nghiêng ±0,5 / ±1,5 / ±3 / ±5° → sai ≤ 0,2°; 0,2° → 0; trang trắng → 0; viền đen 4 % + 2° → ≈ 2°.
- `quet`: kho Tách có `huong` + `chi_so` → 0 lần chạy mô hình, 0 lần vẽ; quét lần 2 → `dung_lai` = tổng; dừng giữa chừng giữ phần đã quét; ngưỡng đổi → `phan_nhom` đổi mà không quét lại.
- `phan_nhom` / duyệt: trang dưới ngưỡng trắng → nằm trong Nghi trắng, **không** bỏ khi chưa duyệt; áp Trắng → bỏ; nhãn C → không bỏ; xoay thử rồi xác nhận → rời Nghi xoay, thao tác còn; về như cũ → thao tác mất.
- Mẫu thật (`#[ignore]`, biến môi trường như `huong_trang.rs:232`): ≥ 200 trang scan lệch → tỉ lệ đúng ± 0,3° ghi vào báo cáo.
- Tải: thêm vào phase 10 bài `xoa_ghim_quet` (2 lượt, lượt 2 không chạy mô hình).

## Rủi ro

| Rủi ro | K × A | Giảm thiểu |
|---|---|---|
| Quét lần đầu chậm hơn Tách | TB × TB | Cùng cách vẽ / thu nhỏ / luồng như Tách; đo `xoa_ghim_quet` vs `tach` phân tích trên kho 10k; dùng kết quả Tách sẵn có; dừng được |
| Đo nghiêng sai trên bảng / ít chữ | TB × TB | Ngưỡng mực, tỉ số đỉnh, chặn ±5°; người dùng chỉnh tay |
| Ngưỡng Tách đổi làm nhóm Nghi đổi giữa chừng | Thấp × Thấp | `phan_nhom` tính lại từ chỉ số thô (không lưu nhóm) |

Rollback: revert; bản ghi `QUET` / `DUYET_FILE` bị bản cũ bỏ qua.

## Câu hỏi mở

- Không còn (user chốt: không ghi ngược kho Tách; ngưỡng trắng / nghi dùng chung Cấu hình Tách; trang dưới ngưỡng vào Nghi trắng).
