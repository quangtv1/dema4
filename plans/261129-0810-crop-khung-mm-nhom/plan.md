# Crop: khung giữ theo mm, kéo theo nhóm, tách khung riêng

Trạng thái: đã làm (một lượt). Mã lõi: `xoa_ghim/loi/khung_giu.rs`; bộ vùng: `gui/sua_vung.rs`; kéo / menu / huy hiệu: `gui/ve_vung.rs`, `gui/khung_trang.rs`.

## Quyết định
- Khung giữ lưu trong `Vung` cũ, kiểu khung nằm ở `muc` (khung giữ không dùng mức xoá): 0 = tỉ lệ trang (bản ghi cũ, đọc / chạy như trước), 1 = khổ giấy (`rong × cao` mm, `x, y` = lệch tâm so với tâm trang), 2 = lề mm (`x, y, rong, cao` = trái, trên, phải, dưới). Định dạng bản ghi nhị phân không đổi nên bản cũ đọc được nguyên vẹn.
- Một hàm `KhungGiu::giai(khổ trang mm)` đổi sang tỉ lệ trang gốc; `giai_trang_kho` dùng chung cho hình vẽ trên màn (`BoVung::bien_doi_voi`) và xuất file (`VungChay::bien_doi`, khổ trang lấy từ `bounds()` khi có khung mm).
- Khổ giấy: đúng mm quanh tâm trang (+ lệch); trang khác chiều thì đổi rộng ↔ cao; lớn hơn trang thì kẹp từng chiều theo trang và báo `khung_kep`. Frame ▾ khổ giấy (bấm hoặc kéo vẽ) → kiểu 1; Tự do / Theo nội dung → kiểu 2.
- Nhóm (thay cho quy tắc kéo cũ): Mọi / Lẻ / Chẵn là một nhóm liên kết — khung chung, khung chung nhỏ hơn và mọi khung riêng của trang trong nhóm cùng nhận độ dời mm, trang ngoài nhóm đứng yên (sửa ở Chẵn khi trang dùng khung Mọi thì lập khung Chẵn). Trang chọn chỉ sửa trang đang sửa: lần đầu tách bản riêng, sau đó sửa thẳng bản riêng.
- Cột trang thu nhỏ ở Crop vẽ cả trang gốc kèm khung giữ (ngoài khung tối, viền đỏ), theo khung từng khung hình; ⚠ đỏ khi khung cắt mất nội dung đã dò; thanh nổi có ô số mm (Rộng × Cao hoặc 4 lề); mũi tên dời khung 1 mm (Shift 5 mm), Alt + mũi tên dời cạnh phải / dưới.
- Kéo: độ dời 4 cạnh của khung đang kéo (đã kẹp, khoá tỉ lệ như trước) đổi ra mm theo khổ trang đang xem, rồi `BoVung::dich_giu` áp cùng mm cho khung chung và mọi khung riêng trong phạm vi; mỗi khung kẹp theo trang của nó; có khung nhỏ hơn tối thiểu của trang mình thì cả nhóm đứng ở bước trước.
- Trang chọn: kéo khung chung → `tach_giu_rieng` tạo bản riêng cho các trang chọn đang dùng khung đó (khung chung giữ nguyên); khung riêng sửa thẳng. Esc bỏ các bản vừa tách. Một bước hoàn tác cho cả lượt kéo.
- Menu chuột phải (Crop) có "Về khung chung" khi trang có khung riêng (các trang chọn cùng làm); hoàn tác được.
- Cột trang thu nhỏ (Crop): huy hiệu "riêng"; biểu tượng cảnh báo khi khung bị kẹp.

## Lệch so với yêu cầu / giới hạn
- Độ lệch tâm của khung khổ giấy không đổi chiều khi khung tự đổi rộng ↔ cao theo trang ngang / dọc.
- Độ dời cạnh áp lên khung của trang khác theo toạ độ trang gốc, không xét trang kia xoay khác (xoay khác nhau giữa các trang trong cùng nhóm hiếm).
- Khung giữ của Mọi / Lẻ / Chẵn còn lại ở phạm vi con cũng dời theo khi kéo ở phạm vi cha (Mọi kéo cả Lẻ / Chẵn).
- Huy hiệu cảnh báo vẽ bằng icon `canh_bao` trên nền trắng viền xanh, đặt dưới các huy hiệu khác.

## Test
- Lõi: `khung_giu::tests` (A4 / A3 / trang ngang / lớn hơn trang / lề / bản cũ tỉ lệ / vào-ra `Vung` / dịch cạnh).
- Bộ vùng: `sua_vung::tests` (khổ giấy mỗi trang, tự đổi chiều, kẹp + báo, kéo nhóm, dừng nhóm, kẹp theo trang, tách khung riêng + hoàn tác, về khung chung, ghi / đọc kho).
