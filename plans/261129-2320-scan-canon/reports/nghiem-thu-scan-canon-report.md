# Nghiệm thu Scan Canon v2.11.0 (phần làm được không cần phần cứng)

Ngày: 2026-11-30. Nhánh `feat/scan-canon`, đã merge `origin/main` (Ký số v2.10.0).

## Đã kiểm tự động
| Mục | Kết quả |
|---|---|
| `cargo test --release` (macOS) | xanh (số liệu ở báo cáo cuối của phase) |
| Tập con Tách của CI | xanh |
| `cargo clippy --release --bin dema4_saomai` | sạch |
| `node --test apps-script/test/loi.test.js` | xanh (cả `ky_so` và `scan_canon`) |
| Clean-room: grep `naps2|twain-dotnet|sane_open|sane_start` trong `dema4_rs/src` | rỗng |
| CI Windows + macOS (workflow_dispatch) | xem id chạy CI trong báo cáo giao việc |
| Merge với Ký số | `la_ma_moi` gồm cả `ky_so` và `scan_canon`; `TOI_DA_LUU` = 70 (7 chức năng × 10); Cấu hình có 7 tab chức năng; màn đầu hỗ trợ cả `PhanRieng` (Scan Canon) lẫn khối phụ (Ký số) |

## Checklist nghiệm thu phần cứng — chờ kiểm trên thiết bị thật
Windows 11 + Canon DR-G1130 (thêm DR-G1100 nếu có), bộ 200 tờ cố định, 300 dpi.

- [ ] Cài driver Canon + TWAIN DSM; app liệt kê được máy, mở / đóng phiên không để lại tiến trình mồ côi. — chờ kiểm trên thiết bị thật
- [ ] 50 tờ hai mặt liên tục: đủ 100 ảnh, đúng thứ tự, không mất / trùng trang, RAM không tăng dần. — chờ kiểm trên thiết bị thật
- [ ] Nạp chồng (double-feed) và kẹt giấy: lô tạm dừng, trang đã quét được giữ, quét tiếp phần còn lại không mất trang. — chờ kiểm trên thiết bị thật
- [ ] Rút cáp / tắt máy giữa lô: báo lỗi rõ, lô tạm khôi phục được ở lần mở sau. — chờ kiểm trên thiết bị thật
- [ ] Duyệt trắng: bộ 50 tờ có chủ đích (trang trắng thật, mặt sau chỉ có số trang, giấy mỏng lộ chữ mặt kia, nội dung thưa); ghi chỉ số trắng từng trang, chỉnh `nguong_trang` / `nguong_nghi` sao cho không trang nội dung nào bị coi là trắng chắc; trang chỉ có số trang được phép vào Nghi trắng. Ghi loại giấy đã đo. — chờ kiểm trên thiết bị thật
- [ ] Đo tốc độ (200 tờ, 3 lần mỗi cấu hình): Màu một mặt, Màu hai mặt, Xám hai mặt; so với CaptureOnTouch / CapturePerfect cùng thiết lập; ghi tờ/phút, ảnh/phút, CPU, RAM, hàng đợi lớn nhất, cỡ file; đạt khi ≥ 90 % đối chứng. — chờ kiểm trên thiết bị thật
- [ ] Bóc tách handoff: bật "Sau khi lưu, mở Bóc tách", file vừa quét được nạp đúng vào Bóc tách và chạy với mô hình thật. — chờ kiểm trên thiết bị thật
- [ ] Quota: mỗi PDF xuất ra = 1 lượt; hết lượt thì chặn trước khi quét; hủy / lỗi không tính lượt. — chờ kiểm trên thiết bị thật
- [ ] Khôi phục lô tạm sau khi kill app giữa lô. — chờ kiểm trên thiết bị thật
- [ ] Trạm: deploy `loi.js` có `scan_canon` rồi quét thử 1 PDF, tab `1_license` tăng 1 và Telegram nhận. — chờ kiểm trên thiết bị thật

macOS (SANE, thử nghiệm): `brew install sane-backends`, `scanimage -L` thấy máy, quét 20 tờ hai mặt, dừng giữa chừng không để `scanimage` mồ côi, so sánh với kết luận go / no-go của spike. — chờ kiểm trên thiết bị thật

## Giới hạn đã biết khi phát hành
- Chưa kiểm trên máy Canon DR thật.
- Báo cáo tuỳ chọn bị làm mờ theo khả năng của máy chưa nối vào màn.
- Bước CI TWAIN với DS mẫu chưa chặn build (`continue-on-error`).
- Trạm phải deploy mã `scan_canon` trước khi đăng Release.
- Rollback: gỡ Release, revert commit phiên bản; trạm giữ `scan_canon`, vô hại.
