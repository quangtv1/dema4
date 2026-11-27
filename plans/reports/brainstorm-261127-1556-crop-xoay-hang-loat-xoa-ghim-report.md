# Brainstorm: Cắt & xoay hàng loạt trong Xóa ghim

Ngày 27/11/2026 · Prototype: `plans/261127-1556-prototype-crop-xoay-xoa-ghim/prototype-crop-xoay.html`

## Vấn đề

Trang scan thường có viền đen máy scan, trang ngược / nằm ngang, trang lệch vài độ. Hiện phải dùng công cụ khác sau Xóa ghim. Muốn làm ngay trong Xóa ghim, áp hàng loạt như vùng xoá.

## Yêu cầu đã chốt

| Mục | Quyết định |
|---|---|
| Xoay | 90/180/270 tay + **Tự nhận hướng** (dùng lại mô hình ONNX `huong_trang` của Tách) + **chỉnh nghiêng** vài độ (tự đo / kéo tay) |
| Cắt | Cắt hẳn: trang ra = khung cắt, khổ đổi theo (Đếm A4 quy đổi có thể khác) |
| Hàng loạt | Như vùng hiện có: phạm vi trang (tất cả / lẻ / chẵn / từng trang) × cấp (chung thư mục / riêng file); riêng thắng chung, từng trang thắng lẻ/chẵn thắng tất cả |
| Bố trí | Vẽ 2 phương án để so (prototype) |

Ngoài phạm vi: tự dò mép giấy, xoá trang trắng, đổi thứ tự trang.

## Hai phương án bố trí

**A — Nhóm "Trang" trên thanh công cụ** (cạnh Góc · Cạnh · Tùy biến)
- + Không thêm bước chuyển; một lần chạy làm cả xoá ghim lẫn cắt xoay.
- − Thanh công cụ dài thêm ~330 px; nửa trái đã kín, màn 1366 px phải thu gọn nhãn.
- − Dễ nhầm khung cắt với vùng xoá (prototype tách màu: viền xanh lá + phủ tối ngoài khung).

**B — Chế độ riêng "Xoá ghim | Cắt & xoay"** (công tắc + phím Tab)
- + Thanh công cụ giữ độ rộng hiện tại; mỗi chế độ ít nút, không lẫn khung cắt với vùng xoá.
- + Mở rộng về sau dễ (xoá trang trắng, đổi thứ tự) mà không làm chật thanh công cụ.
- − Thêm 1 bước chuyển; phải làm nổi trạng thái để không ai quên thao tác ở chế độ kia (Đích luôn hiện kết quả cuối, trang nhỏ có huy hiệu ⟳ ∠ ✂).

**Khuyến nghị: B.** Thanh công cụ Xóa ghim đã dày (2 nửa, cột lọc trang, khối thuộc tính); cắt/xoay là việc làm 1 lần / hồ sơ, không xen kẽ liên tục với vẽ vùng xoá. Dùng chung cột "Áp cho" và khối thuộc tính nên gần như không tốn thêm code giao diện so với A.

## Thiết kế chung (cả A và B)

- **Mô hình**: "thao tác trang" = loại (xoay / nghiêng / cắt) + giá trị + phạm vi trang + cấp — lưu cạnh vùng trong kho Xóa ghim (`ThuMuc` / `VungFile`), tăng `PHIEN_BAN` lên 3, đọc được dữ liệu cũ (không có thao tác).
- **Thứ tự khi chạy** (mỗi trang): xoá ghim trên ảnh gốc (toạ độ vùng giữ nguyên) → xoay 90° → chỉnh nghiêng (nội suy, tô trắng phần thừa) → cắt (đặt MediaBox mới).
- **Khung cắt** vẽ trên trang đã xoay + chỉnh nghiêng (người thấy đúng cái sẽ cắt); lưu theo tỉ lệ trang.
- **AI / tự đo** tạo thao tác riêng từng trang, gắn nhãn "AI" để duyệt; sửa tay thì bỏ nhãn.
- **Trạng thái chạy** (`ma_cau_hinh`) phải gồm thao tác trang → đổi thao tác thì file thành "đổi cấu hình", chạy lại.
- **Danh sách file**: chấm màu khi file có thao tác riêng; tóm tắt cuối màn "N trang xoay · N nghiêng · N cắt".

## Rủi ro / cân nhắc

| Rủi ro | Giảm thiểu |
|---|---|
| Cắt làm đổi khổ → số A4 quy đổi khác khi Đếm kết quả | Ghi rõ ở khối thuộc tính + hộp kết quả; Đếm thư mục gốc vẫn như cũ |
| Hiện Xóa ghim chỉ vẽ lại trang có vùng (`trang_xu_ly`); cắt / xoay buộc vẽ lại mọi trang bị áp → chậm hơn | Xoay 90° không kèm việc khác: đặt `/Rotate` (không vẽ lại); chỉ vẽ lại khi có nghiêng / cắt / vùng |
| Tự đo nghiêng sai trên trang ít chữ / bảng | Ngưỡng tối thiểu 0,3°, tối đa ±5°; nhãn AI để duyệt; projection-profile trên ảnh nhị phân (không cần mô hình mới) |
| Mô hình hướng trang chạy thêm thời gian trên thư mục lớn | Chạy khi bấm "Tự nhận hướng" (nền, có tiến độ), cache theo id nội dung như Tách |

## Ước lượng

| Phần | Công |
|---|---|
| Mô hình + kho (PHIEN_BAN 3, chuyển đổi) + test | ~0,5 ngày |
| Xử lý: xoay / nghiêng / cắt trong `xuat.rs`, `/Rotate` nhanh | ~1 ngày |
| Tự nhận hướng (dùng lại `huong_trang`) + tự đo nghiêng | ~1 ngày |
| Giao diện (B): công tắc chế độ, công cụ, khung cắt kéo / co, thuộc tính, huy hiệu | ~1,5 ngày |
| Test + kiểm thử tải trên kho 100k | ~0,5 ngày |

## Câu hỏi mở

- Chọn A hay B (khuyến nghị B)?
- Cắt có cần nhập kích thước theo mm / chọn sẵn khổ (A4, A3) ngoài kéo khung theo %?
