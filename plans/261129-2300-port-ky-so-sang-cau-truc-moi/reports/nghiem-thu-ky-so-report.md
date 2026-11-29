# Nghiệm thu Ký số v2.10.0 (ngày 30/11/2026)

## Tự động (đã làm)
- macOS: `cargo test --release` 953 passed / 0 failed / 81 ignored (lần đầu 1 lỗi giờ-đồng-hồ `thanh_day_trang_chu_ve_trang_chu_tu_man_dau` khi máy tải nặng; chạy riêng và chạy lại cả bộ đều xanh). Tập con Tách 119 passed. `cargo clippy --release --bin dema4_saomai` sạch.
- pyHanko (venv trong scratchpad, `pip install pyhanko pyhanko-certvalidator`): app ký 4 PDF mẫu bằng khoá thử + TSA Ban Cơ yếu thật (`xuat_mau_cho_pyhanko`, `#[ignore]`, cần mạng), mỗi file ký 1 lần và 2 lần; 8 file qua `tools/pyhanko_validate.py`: mọi chữ ký do app tạo đạt đủ 10 điều kiện (nguyên vẹn, đúng, tin cậy khi gốc là CA thử, phạm vi, SubFilter `ETSI.CAdES.detached`, signingCertificateV2, không có signing-time, có dấu thời gian, dấu thời gian đúng, TSA tin cậy về Root G2). Chữ ký thứ nhất của `anh-va-chu.pdf` là chữ ký có sẵn trong fixture bởi CA khác nên pyHanko báo "không tin cậy" (đã loại khỏi phép tính; không do app tạo).
- Các test kiểm tra chữ ký của app đối chiếu fixture do pyHanko ký (`verify_fixtures_signed_by_pyhanko`): xanh.
- Cấu hình / PIN / lô / quota: test đơn vị và kittest xanh (xem các phase 07-12).

## Ma trận (cần thiết bị thật)
| # | Kịch bản | Windows | macOS | Trạng thái |
|---|---|---|---|---|
| 1 | Ký 1 file bằng bit4id → Adobe "valid" + timestamp | bắt buộc | nếu go | chờ kiểm trên thiết bị thật |
| 2 | SafeNet | hoãn | hoãn | hoãn, giới hạn đã biết |
| 3 | Lô 50 file có thư mục con, SHA-256 gốc không đổi, 1 lượt | bắt buộc | nếu go | chờ kiểm trên thiết bị thật  |
| 4 | Rút token giữa lô ≤ 10 s | bắt buộc | nếu go | chờ kiểm trên thiết bị thật |
| 5 | PIN: Nhớ / Xoá / sai | bắt buộc | nếu go | chờ kiểm trên thiết bị thật (DPAPI, Keychain có test `#[ignore]`) |
| 6 | Không lộ PIN | bắt buộc | bắt buộc | chờ kiểm trên thiết bị thật (chưa quét tự động) |
| 7 | Sửa 1 byte → báo hỏng | bắt buộc | bắt buộc | app: test tự động xanh; Adobe: chờ kiểm trên thiết bị thật |
| 8 | Kiểm tra 10 file khớp pyHanko; báo cáo PDF mở Adobe | bắt buộc | bắt buộc | pyHanko đạt (8 file mẫu); mở Adobe: chờ kiểm trên thiết bị thật |
| 9 | macOS no-go | — | nếu no-go | không áp dụng khi go; nếu không có driver arm64 thì màn Ký số báo chỉ kiểm tra |
| 10 | Thiếu font Times New Roman | bắt buộc | bắt buộc | chờ kiểm trên thiết bị thật |
| 11 | Hết lượt: Kiểm tra vẫn dùng, số lượt không đổi | bắt buộc | bắt buộc | Kiểm tra không tính lượt: test tự động xanh (phase 12); hộp license: chờ kiểm trên bản chạy thật |
| 12 | Trạm: lần chạy `ky_so` được xác nhận | 1 lần | — | chờ deploy trạm (xem `dema4_rs/apps-script/README.md`) |
| 13 | Ký lại (chữ ký thứ hai) → cả hai hợp lệ trong Adobe | bắt buộc | nếu go | pyHanko đạt (`ky2-*`); Adobe: chờ kiểm trên thiết bị thật |

## Danh sách kiểm cho người dùng (thiết bị thật)
1. Cài driver bit4id; trong Adobe Reader thêm tay Root G2 vào Trusted Certificates (hướng dẫn mục 8.5; SHA-256 `f04ba4b4…fdb8`).
2. Windows: ký 1 file (hàng 1), mở bằng Adobe: dấu tích xanh + thời điểm dấu thời gian. Ký lại file đó (hàng 13).
3. Lô 50 file có thư mục con (hàng 3): so SHA-256 file gốc trước / sau; Gần đây / license tăng đúng 1 lượt.
4. Rút token giữa lô, cắm lại, chạy tiếp (hàng 4). Bật Nhớ PIN, chạy lại không hỏi; Xoá PIN đã lưu hỏi lại; nhập PIN sai làm PIN đã lưu mất (hàng 5).
5. Tìm chuỗi PIN trong `%LOCALAPPDATA%\sm-dema4` / `~/Library/Application Support/sm-dema4`, log, `.dema4_saomai.cfg`, `gan_day.json` (hàng 6).
6. Sửa 1 byte file đã ký bằng hex editor → Adobe và app báo hỏng (hàng 7).
7. Kiểm tra chữ ký 10 file + mở báo cáo PDF trong Adobe (hàng 8).
8. Đổi tên tạm font Times New Roman → app báo trước, không ký (hàng 10).
9. macOS arm64 (nếu có driver): lặp hàng 1, 3, 5, 13.
10. Sau khi deploy trạm có `ky_so`: 1 lần chạy thật, kiểm tab `1_license` và tin Telegram (hàng 12).
Ảnh chụp từng bước Adobe (hướng dẫn 8.5) thêm vào `docs/huong-dan/anh/` khi nghiệm thu.

## CI
Xem phase file (id lần chạy cuối).
