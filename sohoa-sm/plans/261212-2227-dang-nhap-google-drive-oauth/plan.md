# Đăng nhập Google Drive qua trình duyệt (kiểu Cyberduck)

Trạng thái: **đã code giai đoạn 1, 2, 4** (test máy chủ giả qua) — chờ Client ID / secret trên trạm để thử thật.

Điều chỉnh khi làm (KISS): **không** thêm loại kho `GoogleDrive` vào Kho lưu trữ (giai đoạn 3 thu gọn). Đăng nhập +
duyệt thư mục Drive (Huỷ / Lưu) nằm ngay trong hộp "Thư mục Drive mặc định" của thẻ Tài khoản Google; tài khoản lưu ở
`ThuMucDrive.email`, refresh token trong kho bí mật (`google_oauth:<email>`). Đọc PDF nguồn từ Drive: chưa làm.

## Mục tiêu
- Kho lưu trữ thêm loại **Google Drive**: Đăng nhập qua trình duyệt → hộp duyệt kho sẵn có (My Drive / Drive dùng chung / thư mục con) → Huỷ / Lưu.
- Google Sheet kết quả Bóc tách tạo / ghi trong thư mục Drive đã Lưu bằng tài khoản người dùng — bỏ file khoá JSON + chia sẻ email service account cho Sheet.
- Excel vẫn ghi trên máy (không tải lên Drive).
- File khoá JSON chỉ còn cho Gemini gửi theo lô.

## Quyết định đã chốt
- OAuth client **Desktop app**, consent **External**, **Testing** (≤ 100 test user; thêm / bớt ở Console › Audience › Test users bất kỳ lúc nào, không cần build lại app).
- Phạm vi: `https://www.googleapis.com/auth/drive` + `userinfo.email` (`drive` dùng được cho Sheets API).
- Testing: refresh token hết hạn sau 7 ngày → app báo "Phiên Google hết hạn — đăng nhập lại", giữ thư mục đã chọn.
- Client ID / secret phát qua trạm license (hành động mới), không ghi vào mã nguồn.

## Giai đoạn
| # | Việc | File | Phụ thuộc |
|---|------|------|-----------|
| 1 | [Lõi OAuth: loopback + PKCE, làm mới, thu hồi](phase-01-loi-oauth.md) | `chung/google_oauth.rs` (mới), `chung/tram.rs`, `apps-script/` | Client ID |
| 2 | [Token chung cho Sheet / Drive](phase-02-nguon-token-sheet.md) | `chuc_nang/boc_tach/core/sheet.rs`, `gui/ket_qua.rs`, `gui/dau_vao.rs` | 1 |
| 3 | [Kho loại Google Drive + hộp duyệt](phase-03-kho-google-drive.md) | `chung/luu_tru_s3/{luu_tru,kho_dang_nhap,bi_mat}.rs`, `chung/google_drive.rs` (mới), `giao_dien/kho_dam_may/{dang_nhap,duyet}.rs` | 1 |
| 4 | [Thẻ Tài khoản Google + thư mục Sheet](phase-04-the-tai-khoan-google.md) | `giao_dien/kho_dam_may/{sheet,thu_muc_drive}.rs`, `chung/cau_hinh.rs`, `core/profile.rs` | 2, 3 |
| 5 | [Kiểm thử + thử thật](phase-05-kiem-thu.md) | tests trong các file trên | 1–4 |

## Tiêu chí xong
- Người dùng mới: Kết nối kho › Google Drive › Đăng nhập (trình duyệt) › chọn thư mục › Lưu → chạy Bóc tách tick Google Sheet → Sheet mới nằm trong thư mục đó, không cần file JSON.
- Đăng xuất xoá token khỏi kho bí mật + thu hồi ở Google.
- Hết hạn 7 ngày: báo rõ, Đăng nhập lại xong chạy tiếp được, thư mục giữ nguyên.
- Cấu hình cũ (service account + link thư mục) vẫn chạy cho tới khi người dùng đổi.
- `cargo test` không thêm lỗi mới; build release chạy.

## Rủi ro
- Màn "Ứng dụng chưa được xác minh" cho tới khi Google duyệt (`drive` là phạm vi restricted).
- Cổng loopback bị firewall chặn (máy cơ quan): dùng `127.0.0.1` cổng ngẫu nhiên; lỗi thì báo + cho dán mã thủ công.
- Drive định danh thư mục bằng ID, không phải đường dẫn → `ViTriKho` cần thêm ID thư mục (giai đoạn 3).
