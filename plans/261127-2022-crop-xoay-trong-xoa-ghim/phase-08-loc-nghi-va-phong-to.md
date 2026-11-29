---
phase: 8
title: "Lọc Nghi trắng / Nghi xoay, lưới, thanh hỏi, phóng to mỏng, hộp Scan hướng"
status: completed
priority: P1
release: R2
dependencies: [2, 5]
---

# Phase 08 — Lọc Nghi + phóng to [Mới, 15h, R2]

## Tổng quan

Nút **Scan hướng** trên thanh công cụ, hộp tiến độ, tab lọc đầu trái khung Gốc ("Tất cả (x/y)" · vạch · "Nghi trắng (N)" · "Nghi xoay (N)"), lưới các trang còn cờ của mọi file đã tick thay Gốc | Đích, thanh hỏi duyệt như Tách, hộp phóng to **mỏng riêng** của Xóa ghim. Dựng trên `giao_dien::{tab_loc, thanh_hoi, bo_chon (BoChon, BoCucLuoi, PhongTo), luoi_chon (chuot_luoi), anh_nho}` (phase 02) — không đụng vỏ phóng to của Tách. Là chủ `gui.rs` ở R2 (điểm gọi `phim_nghi`, `hop_quet`, `hop_phong_to`).

## Yêu cầu (prototype `tabLocHtml`, `nghiHtml`, `thanhHoiHtml`, `nxToHtml`, `quetHtml` ~dòng 600–700)

- Tab lọc (`tab_loc` + `menu_loc`), rộng = cột ảnh nhỏ, bên trái ◂ ▸ (chỗ đã chừa ở 07); mục Nghi mờ khi chưa quét. Xong quét → tự chuyển bộ lọc Nghi đầu tiên còn trang (Nghi trắng trước).
- Hộp Scan hướng: tiến độ (file i/n · trang), "Nghi trắng · Nghi xoay · dùng lại từ bộ nhớ: N", Dừng / Đóng; xong "✓ Xong: a trang Nghi trắng · b trang Nghi xoay".
- Lưới: ô vuông (ảnh đã xoay theo trạng thái hiện tại, viền đứt vàng / cam, nhãn "Trắng?" / "90°?", "file · tr.N", ⤢), cỡ ảnh − / + (Ctrl + cuộn), chuột qua `chuot_luoi` (bấm / Ctrl / Shift / quét khung / bấm đúp), phím ← → ↑ ↓ Home End, rỗng → "Không còn trang … ✓".
- Thanh hỏi (`thanh_hoi`, `#FFF4CC` / `#FDEBD8`):
  - Nghi trắng: [Trắng (B)] [Nội dung (C)] [Xong (Enter)] · "còn N trang"; B / C chỉ chọn (trang dưới ngưỡng chọn sẵn Trắng), Enter áp → trang kế; chỉ trang áp Trắng bị bỏ khi xuất.
  - Nghi xoay: [1. Xoay thử (Enter)] → [2. Đúng rồi, tiếp]; R / Shift+R (+90 / 180, cùng phím màn chính), C = về như cũ, "còn N trang".
- Phóng to (`gui/phong_to.rs` ~150 dòng trên `PhongTo` + `AnhNho` bậc 2–4): ← → (Tất cả: trong file; Nghi: trong bộ lọc), + − phóng, Esc / ✕ / bấm nền đóng; trong bộ lọc Nghi có thanh hỏi + phím như lưới; ở Tất cả R / Shift+R xoay; trang bỏ ghi "Trắng — bỏ khi xuất". Mở từ lưới, ảnh nhỏ, Gốc (bấm đúp 400 ms tự nhận, ⤢, Space — 07 đã có sự kiện).
- Duyệt đi qua `BoVung` (Ctrl+Z) + hàm thuần `loi/quet.rs` (phase 05). `Buoc` của `BoVung` thêm phần duyệt (sửa `sua_vung.rs`).
- Trợ giúp: thêm dòng Scan hướng, Bộ lọc trang, Nghi trắng (theo QĐ 2: "dưới ngưỡng vào Nghi trắng, chọn sẵn Trắng"), Nghi xoay, Xem lớn.

## Kiến trúc

- `gui/loc_nghi.rs` (mới): `tab_loc_nghi`, `khung_nghi`, `thanh_hoi_xg`, `phim_nghi`, `hop_quet`, `bat_quet` — quét chạy qua `loi::quet::quet` (Receiver như lượt chạy hiện có).
- `gui/phong_to.rs` (mới, mỏng): `mo_phong_to(nguon)`, `hop_phong_to(ctx)`.
- Sửa: `gui.rs` (điểm gọi `ve` / `phim`, trạng thái `loc_nghi`, `phong_to`, `quet`), `gui/thanh_tren.rs` (nút Scan hướng sau Xoá vẽ), `gui/khung_trang.rs` (tab lọc trong `tieu_de_goc`; lọc Nghi → `khung_nghi` thay Gốc | Đích; bấm đúp → `mo_phong_to`), `gui/sua_vung.rs` (`Buoc` + duyệt), `gui/hop.rs` (trợ giúp).

## Các bước

1. Bảng phẳng trang Nghi từ `NhomTrang` + tab lọc. 2. Nút + hộp Scan + luồng nền. 3. Lưới (`chuot_luoi`) + phím. 4. Thanh hỏi + duyệt + sang trang kế + hoàn tác. 5. Phóng to mỏng. 6. Trợ giúp.

## Kiểm thử

- Trạng thái màn (không GPU, `loc_nghi.rs mod tests`; bê kịch bản `tach_van_ban/gui/phong_to.rs:502-645`): Enter ở Nghi trắng áp Trắng → trang kế; C rồi Enter → Nội dung, rời lưới; dưới ngưỡng chọn sẵn Trắng; Xoay thử → Đúng rồi → rời Nghi xoay; C về như cũ; Ctrl+Z; hết trang → thông báo; phóng to ← → đúng thứ tự bộ lọc.
- `cargo test --release` xanh.

## Rủi ro

| Rủi ro | K × A | Giảm thiểu |
|---|---|---|
| Lưới nhiều trang | TB × TB | Chỉ trang còn cờ; `AnhNho` chỉ ô đang thấy, LRU |
| Duyệt lệch Tách | TB × TB | Dùng chung thành phần + bê kịch bản test Tách |
