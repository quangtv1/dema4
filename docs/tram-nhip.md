# Nhịp: theo dõi app đang mở

Mỗi app đang mở gửi hành động `nhip` mỗi 5 phút tới trạm license, và một tin "đã tắt" khi đóng cửa sổ. Cột **●** của tab
`1_license` (cột B, ngay sau Mã máy) **xanh** cho máy còn nhịp, **xám** cho máy đã im quá 11 phút (2 nhịp) hoặc đã báo tắt.

| Thành phần | Vị trí |
|---|---|
| Mã trạm | `sohoa-sm/apps-script/nhip.gs` + một dòng rẽ nhánh trong `doPost` (`license.gs`) |
| Phía app | `sohoa-sm/src/chung/nhip.rs` (gửi tới `URL_TRAM`) |

## Cách chạy
- Nhịp đi đường riêng trong trạm: không lấy khoá trạm license (dùng khoá tài liệu riêng), không ghi vào tab `1_license`.
- Thời điểm nhịp ghi ở tab ẩn `nhip` (Mã máy · Tên PC · Phiên bản · Nhịp gần nhất · Tắt lúc · Đang mở), mỗi máy một dòng.
- Cột ● ở `1_license` là một công thức mảng đặt ở ô tiêu đề B1, tra mã máy sang tab `nhip`. Máy đang mở cho `●`, máy đã
  tắt cho `● ` (thêm dấu cách); luật tô màu của cột dựa vào đó. Bảng tính được đặt tính lại mỗi phút.
- Vì cột ● chen sau Mã máy, các cột trạm ghi (Tên máy … Mã lần gần đây) nằm ở C–O. `loi.js` vẫn tính theo 14 cột liền
  nhau; `khoSheet` (`license.gs`) dịch vị trí, nhận biết bố cục bằng vị trí tiêu đề `Tên máy` (cột B hoặc C), bố cục lạ thì
  dừng lời gọi thay vì ghi lệch. Trước khi dời cột, trạm sao tab ra bản ẩn `1_license_truoc_cot_cham_<ngày>`.
- Trạm tự cài tab `nhip` và cột ● ở nhịp đầu tiên sau khi triển khai (`nhipCaiDat`, chạy lại không hỏng gì). Muốn cài lại
  sau khi sửa `nhipCaiDat`: đổi `NHIP.DA_CAI` sang tên khác rồi triển khai.
- App bỏ qua mọi lỗi của nhịp, nên nhịp hỏng không chặn chức năng và không tính vào số lần chưa xác nhận.

## Triển khai
Như mọi lần sửa trạm (README `apps-script`): `clasp push --force` rồi `clasp update-deployment <deploymentId>`, sau đó chạy
`sh apps-script/kiem-tra-tram-da-trien-khai.sh` (phải có `ok     nhip`). Quay lại bản trước:
`clasp update-deployment <deploymentId> -V <số phiên bản cũ>`.

## Không được làm trên bảng tính
- Không xoá hay sửa ô B1 của `1_license` và ô F1 của tab `nhip` (công thức mảng); không gõ gì vào cột B.
- Không đổi tiêu đề `Tên máy`, không chèn / xoá / dời cột của `1_license`, không đổi thứ tự cột của tab `nhip`.
- Sắp xếp, lọc `1_license` thì được: công thức nằm ở dòng tiêu đề nên không bị cuốn theo.

## Giới hạn
- App bản cũ hơn bản có nhịp không gửi gì: chấm luôn xám.
- App bị tắt ngang hoặc máy ngủ: chấm chuyển xám sau tối đa khoảng 11 phút.
- Tải: 1000 máy ≈ 12.000 lời gọi / giờ, dùng chung giới hạn chạy đồng thời của Apps Script (khoảng 30 mỗi tài khoản) với
  các lời gọi license; chưa đo ở quy mô này. Theo dõi trang Executions của dự án khi số máy tăng; nếu lời gọi license bắt
  đầu chậm hoặc lỗi thì giãn chu kỳ (`CHU_KY` trong `nhip.rs`, `NHIP.PHUT_CON_SONG` trong `nhip.gs`).
- Ai biết URL cũng gửi được nhịp với mã máy đúng mẫu; trạm chỉ nhận tối đa 5000 máy và không trả về dữ liệu nào.
