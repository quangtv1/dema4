# sohoa-sm

**sohoa-sm** là bộ công cụ hỗ trợ nghiệp vụ số hoá tài liệu của Giải pháp số Sao Mai, phát triển từ chức năng tiền thân *dema4-saomai* (đếm trang A4, tách văn bản). Một file chạy duy nhất, không cần cài đặt, chạy trên Windows x64 và macOS Apple Silicon.

![Trang chủ](docs/anh/trang-chu.png)

## Chức năng

- **Đếm trang A4** — đếm trang mọi PDF trong thư mục, phân loại khổ A0–A7, quy đổi ra trang A4.
- **Tách văn bản** — tách hồ sơ PDF scan thành từng văn bản theo tờ index (mã vạch), bỏ trang trắng, gợi ý trang xoay.
- **Sinh mục lục hồ sơ** — từ file biên mục Excel / CSV và mẫu DOCX.
- **Bóc tách dữ liệu** — đọc văn bản PDF bằng mô hình AI, ghi Excel và Google Sheet.
- **Xóa ghim** — xoá vết ghim, kẹp, lỗ bấm, bóng mép; Crop, xoay, bỏ trang trắng.
- **Ký số** — ký hàng loạt PDF bằng chứng thư trên USB token (PAdES B-T), kiểm tra chữ ký.
- **Scan Canon** — quét từ máy Canon DR-G1130 / DR-G1100 ra PDF, duyệt trang trắng.
- **Nhaplieu.com** — mở nền tảng nhập liệu [v2.nhaplieu.com](https://v2.nhaplieu.com/) ngay trong cửa sổ app (WebView2 trên Windows, WKWebView trên macOS).
- **Đóng gói SIP** — đóng gói hồ sơ thành gói SIP theo Thông tư 05/2025/TT-BNV (E-ARK CSIP: METS hai tầng, EAD, schema, SHA-256) từ thư mục PDF + file Excel biên mục; kiểm tra trước khi đóng, có file Excel mẫu và báo cáo.
- Đang phát triển: **Đổi tên (Bàn giao)**.

## Tải về

Tải ở [Releases](https://github.com/quangtv1/dema4/releases): `sohoa-sm.exe` (Windows x64) · `sohoa-sm` (macOS Apple Silicon). Trong app: **Trợ giúp › Kiểm tra cập nhật**.

Lần đầu mở trên macOS (file chưa ký số với Apple): `xattr -d com.apple.quarantine ~/Downloads/sohoa-sm && chmod +x ~/Downloads/sohoa-sm`. Trên Windows: **More info › Run anyway**. Các cách khác: [docs/tinh-nang-chi-tiet.md](docs/tinh-nang-chi-tiet.md#cài-đặt-và-mở-lần-đầu).

## Hướng dẫn sử dụng

Mọi thao tác từng chức năng, có hình minh hoạ: [huong-dan-su-dung-sohoa-sm.docx](docs/huong-dan/huong-dan-su-dung-sohoa-sm.docx). Trong app: **Trợ giúp › Hướng dẫn sử dụng** (F1).

Tài liệu thêm: [tính năng chi tiết và dòng lệnh](docs/tinh-nang-chi-tiet.md) · [lịch sử phiên bản](docs/project-changelog.md) (v2.11.0: đổi tên sohoa-sm, Scan Canon) · [kiến trúc](docs/system-architecture.md) · [quy ước mã](docs/code-standards.md).

## Dữ liệu và license

- Dữ liệu làm việc (cấu hình, license, lịch sử gần đây, cache) nằm ở `%LOCALAPPDATA%\sohoa-sm` (Windows) hoặc `~/Library/Application Support/sohoa-sm` (macOS). Từ bản đổi tên sohoa-sm, lần chạy đầu tự **chép** dữ liệu từ thư mục bản trước sang; xem [Dữ liệu làm việc](docs/tinh-nang-chi-tiet.md#dữ-liệu-làm-việc-và-làm-tiếp-trên-máy-khác).
- Số lượt chạy lấy từ trạm Apps Script của Sao Mai (`sohoa-sm/apps-script/README.md`); trạm phải có mã chức năng `ky_so` và `scan_canon` thì lượt Ký số và Scan Canon mới được tính.

## Dành cho nhà phát triển

Cần Rust (Windows: thêm Visual Studio Build Tools C++ và LLVM).

```
cd sohoa-sm
cargo build --release
```

GitHub Actions tự dựng macOS (arm64) và Windows (x64); tag `vX.Y.Z` tạo Release kèm file chạy.

## Giấy phép thành phần

MuPDF (AGPL) · zxing-cpp (Apache 2.0) · ONNX Runtime (MIT) · PP-LCNet_x1_0_doc_ori của PaddleOCR (Apache 2.0, `sohoa-sm/assets/NOTICE-doc_ori.txt`) · egui (MIT / Apache 2.0) · rust_xlsxwriter, aes-gcm (MIT / Apache 2.0) · jpeg-encoder (MIT / Apache 2.0; *this software is based in part on the work of the Independent JPEG Group*).
