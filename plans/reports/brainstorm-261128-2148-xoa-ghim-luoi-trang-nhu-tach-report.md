# Brainstorm: Xóa ghim dùng lưới trang + Phân tích kiểu Tách

Ngày: 2026-11-28 · Nhánh: `feat/xoa-ghim-crop-xoay`

## Vấn đề
- Bộ lọc Nghi trắng của Xóa ghim nháy liên tục (nghi: dữ liệu Nghi nạp lại ở nền sau mỗi quyết định → ảnh trang xoá/vẽ lại; chưa chứng minh).
- Scan hướng dùng lại kết quả cũ (lần 2 ≈ 0,07 s), người dùng muốn mỗi lần bấm là phân tích lại từ đầu như nút Phân tích của Tách.
- Muốn lưới trang / nhãn / duyệt y nguyên Tách nhưng chỉ phục vụ xoá (B) và xoay; không I, S, không tab Văn bản.

## Hiện trạng (scout)
- Tách: `tach_van_ban/gui/{bang_trang,luoi,thanh_cong_cu,phong_to,ve}.rs` (~2 000 dòng); `Loc {TatCa, Index, Trang, NghiTrang, NghiXoay, DiemCat}`, nhãn B/C/I/S, R xoay, hoàn tác riêng từng bộ lọc; `du_lieu.rs::bam_phan_tich` — đang chạy = dừng, đã phân tích + sửa tay = hỏi, rồi `bat_dau(lam_lai=true)` bỏ cache + bia mộ nhãn.
- Xóa ghim: `xoa_ghim/gui/loc_nghi.rs` (~1 550 dòng) tự viết, `BoLoc` chỉ Tất cả / Nghi trắng / Nghi xoay; `loi/quet.rs` dùng lại cache phân tích; nhãn lưu kho riêng (`DUYET_FILE`).

## Phương án đã cân nhắc
| | Cách | Ưu | Nhược |
|---|---|---|---|
| A | Tách lưới Tách thành bộ phận dùng chung, cấu hình nhãn/bộ lọc | một bộ code, sửa 1 lần | phải sửa Tách |
| **B (chọn)** | Chép code lưới Tách sang Xóa ghim, bỏ I/S/Văn bản | nhanh, không động Tách | hai bản code, dễ lệch về sau |
| C | Vá `loc_nghi.rs` | ít việc | không y nguyên Tách |

## Quyết định của người dùng
1. **Cách B**: chép lưới trang Tách sang Xóa ghim.
2. Bộ lọc: `Tất cả · Trắng · ── · Nghi trắng · Nghi xoay`. **Tất cả = màn Gốc | Đích như cũ**; Trắng / Nghi trắng / Nghi xoay hiện lưới trang kiểu Tách.
3. Nhãn chỉ **B (Trắng)** và **C (Nội dung)**; R / Shift+R xoay; không Index, Split, tab Văn bản.
4. Nút Scan hướng chạy như Phân tích của Tách: mỗi lần bấm phân tích lại từ đầu (bỏ cache kết quả + nhãn tự động, chạy lại mô hình); đang chạy bấm = dừng; **đã có sửa tay thì hỏi rồi làm lại** (đồng ý = bỏ cả nhãn tay).
5. **Nhãn mặc định**: chưa phân tích thì mọi trang là **C (Nội dung)**. Phím B / C gán được cho **bất kỳ trang nào, ở bất kỳ đâu** (Tất cả = Gốc | Đích + cột thu nhỏ, lưới các bộ lọc), cả khi chưa phân tích. Sau khi phân tích có thêm các bộ lọc Nghi trắng / Nghi xoay; bộ lọc Trắng có trang khi có ít nhất 1 trang B (gán tay hoặc từ phân tích).
6. Lỗi nháy **gộp vào lần làm lại** (lưới mới thay `loc_nghi.rs`); không sửa riêng.

## Giữ nguyên từ trước
- Kho nhãn Xóa ghim tách riêng khỏi Tách; dùng chung động cơ + ngưỡng phân tích (`chung/phan_tich`).
- Trang nhãn B bị bỏ khi xuất.
- Hộp phóng to, thanh hỏi duyệt, giao diện theo prototype đã chốt (style hiện tại của màn Xóa ghim).

## Rủi ro / lưu ý khi lập kế hoạch
- Phím **B / C** ở Gốc | Đích: kiểm tra đụng phím tắt hiện có (B/X trong menu chuột phải chỉ có hiệu lực khi menu mở; ô gõ số phải nuốt phím).
- Phân tích lại từ đầu: 1 000 file ≈ 50 s (mất lợi thế 0,07 s); dừng giữa chừng phải để kho nhất quán.
- Code chép phải đổi sang kiểu dữ liệu Xóa ghim (file + trang, thao tác xoay riêng, `DUYET_FILE`), không kéo theo `PhienPhanTich` / nhãn Tách.
- Giữ test hiện có của bộ lọc Nghi (đổi theo hành vi mới), thêm test: nháy (không nạp lại ảnh khi duyệt), Phân tích lại bỏ cache, hỏi khi có sửa tay.
- Tách không đổi: chạy lại so byte 10k sau khi xong.

## Tiêu chí xong
- Bấm Scan hướng / Phân tích 2 lần liên tiếp → lần 2 chạy lại mô hình (đếm lần chạy mô hình > 0).
- Lưới Trắng / Nghi trắng / Nghi xoay giống Tách (bố cục, phím B/C/R/Enter/Space, hoàn tác, phóng to) trừ I/S/Văn bản.
- Không nháy khi mở và duyệt Nghi trắng (ảnh trang không bị nạp lại giữa các khung hình).
- Toàn bộ test qua; Tách trùng byte trên kho 10k.

## Câu hỏi còn mở
- Tên nút: tạm giữ "Scan hướng" (theo prototype đã chốt), chỉ đổi hành vi — đổi nếu người dùng muốn.
