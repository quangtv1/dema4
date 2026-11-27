---
phase: 8
title: "Bộ lọc Nghi trắng / Nghi xoay, thanh hỏi duyệt, hộp phóng to, hộp Scan hướng"
status: pending
priority: P1
dependencies: [2, 5, 6]
---

# Phase 08 — Lọc Nghi + phóng to [Mới, dùng lại Tách — 14h]

## Tổng quan

Sau Scan hướng, tab lọc ở đầu trái khung Gốc: "Tất cả (x/y)" · vạch · "Nghi trắng (N)" · "Nghi xoay (N)". Bộ lọc Nghi thay Gốc | Đích bằng lưới các trang còn cờ của mọi file đã tick, có thanh hỏi duyệt như Tách. Phóng to 1 trang từ mọi nơi. Dựng trên thành phần đã rút ở phase 02 — không chép code Tách.

## Yêu cầu (prototype `tabLocHtml`, `nghiHtml`, `thanhHoiHtml`, `nxToHtml`, `quetHtml` ~dòng 600–700)

- Tab lọc: `giao_dien::tab_loc` + `menu_loc`; rộng = cột trang thu nhỏ; mục Nghi mờ khi chưa quét ("Bấm Scan hướng để phân tích"). Xong quét → tự chuyển sang bộ lọc Nghi đầu tiên còn trang (Nghi trắng trước).
- Hộp Scan hướng: tiến độ (file i/n · trang), "Nghi trắng · Nghi xoay · dùng lại từ bộ nhớ: N" (không có "Trắng tự bỏ": trang dưới ngưỡng trắng vào Nghi trắng), Dừng / Đóng; xong: "✓ Xong: a trang Nghi trắng · b trang Nghi xoay".
- Lưới: ô vuông (ảnh đã xoay theo trạng thái hiện tại, viền đứt vàng / cam, nhãn "Trắng?" / "90°?", tên "file · tr.N", nút ⤢), cỡ ảnh − / + (Ctrl + cuộn), chọn Explorer (bấm / Ctrl / Shift — `giao_dien::bo_chon`), phím ← → ↑ ↓ Home End, rỗng → "Không còn trang … ✓".
- Thanh hỏi (`giao_dien::thanh_hoi`, nền `#FFF4CC` / `#FDEBD8`):
  - Nghi trắng: "Trang X gán nhãn:" / "N trang gán nhãn:" [Trắng (B)] [Nội dung (C)] [Xong (Enter)] · "còn N trang" — B / C chỉ chọn (mặc định Trắng), Enter áp → sang trang nghi kế. Chỉ trang được áp Trắng mới bị bỏ khi xuất.
  - Nghi xoay: [1. Xoay thử (Enter)] → [2. Đúng rồi, tiếp] (đổi nút chính sau khi xoay thử), "R xoay tay · C về như cũ · còn N trang"; R / Shift+R = +90 / 180 (cùng phím với màn chính, ở đây áp cho trang đang duyệt), C = bỏ thao tác xoay riêng của trang.
- Phóng to (`giao_dien::hop_phong_to`): ← → trang trước / sau (Tất cả: trong file đang xem; Nghi: trong bộ lọc), + − phóng, Esc đóng; trong bộ lọc Nghi có thanh hỏi và duyệt như lưới; ở Tất cả: R / Shift+R xoay trang; trang bỏ ghi "Trắng — bỏ khi xuất".
- Mọi duyệt đi qua `BoVung` (hoàn tác Ctrl+Z) và hàm thuần ở `loi/quet.rs` (`xoay_thu`, `ve_nhu_cu`, `xac_nhan_xoay`, `gan_nhan`).

## Kiến trúc

- `gui/loc_nghi.rs` (mới): `impl ManXoaGhim { pub(super) fn tab_loc_nghi(&mut self, ui, o: Rect); pub(super) fn khung_nghi(&mut self, ui, o: Rect); fn thanh_hoi_xg(..); fn phim_nghi(..); pub(super) fn hop_quet(&mut self, ctx); pub(super) fn bat_quet(&mut self) }`. Ảnh lưới: `giao_dien::anh_nho::AnhNho` (khoá = chỉ số trang trong bảng phẳng mọi file đã tick).
- `gui/phong_to.rs` (mới, mỏng): `pub(super) fn mo_phong_to(&mut self, nguon: NguonPhongTo)`, `pub(super) fn hop_phong_to(&mut self, ctx)` — gọi `giao_dien::hop_phong_to::ve_hop`, ảnh lớn từ `AnhNho` bậc 2–4.
- Chữ ký trên **commit đầu tiên** của phase (hàm rỗng không được — làm xong `tab_loc_nghi` + `mo_phong_to` trước) để phase 07 nối cùng đợt.
- Quét chạy luồng nền như lượt chạy hiện có (`chay.rs` dùng `Receiver`), gọi `loi::quet::quet_thu_muc`.

## File liên quan

- Tạo: `xoa_ghim/gui/{loc_nghi, phong_to}.rs` (+ dòng `mod` trong `gui.rs`). Dùng: `giao_dien/{tab_loc, thanh_hoi, hop_phong_to, anh_nho, bo_chon}.rs` (phase 02).

## Các bước

1. Bảng phẳng trang Nghi từ `NhomTrang` (05) + tab lọc. 2. Hộp Scan hướng + luồng nền. 3. Lưới + chọn + phím. 4. Thanh hỏi + duyệt + tự sang trang kế. 5. Phóng to (3 nguồn: lưới, ảnh nhỏ, Gốc). 6. Hoàn tác.

## Kiểm thử

- Unit trên hàm thuần (`loi/quet.rs`, đã có ở 05) + trạng thái màn trong `loc_nghi.rs mod tests` (không cần GPU): Enter ở Nghi trắng áp Trắng và sang trang kế; C rồi Enter → Nội dung, trang rời lưới; Xoay thử → Đúng rồi → rời Nghi xoay; C về như cũ; Ctrl+Z trả lại; hết trang → thông báo.
- kittest (phase 10): tab lọc, lưới, hộp phóng to bằng phím như test Tách `phong_to.rs:502-645`.

## Rủi ro

| Rủi ro | K × A | Giảm thiểu |
|---|---|---|
| Lưới mọi file đã tick rất lớn (hàng chục nghìn trang) | TB × TB | Chỉ trang **còn cờ**; `AnhNho` chỉ render ô đang thấy, LRU |
| Hành vi duyệt lệch Tách | TB × TB | Dùng chung thành phần + đối chiếu test phím Tách |
| 07 và 08 cùng đợt gọi chéo | TB × Thấp | Chữ ký cố định, 08 đẩy trước |
