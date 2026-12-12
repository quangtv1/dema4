# Trạm license dema4 (Google Apps Script)

Trạm là bên **duy nhất** ghi Google Sheet: đăng ký máy, đếm lượt (chống trùng theo mã lần chạy), ký RSA câu trả lời,
xếp và gửi tin Telegram (token ở Script Properties), ghi tab `2_nguong_trang`. App chỉ giữ khoá **công khai**.

| File | Vai trò |
|---|---|
| `loi.js` | Logic thuần (kiểm đầu vào, đếm lượt, soạn tin, chọn tin gửi). Dán vào Apps Script thành file `loi`. |
| `license.gs` | Lớp nối Sheet / Drive / Cache / Lock / UrlFetch; `doPost`, `guiHangDoi`, `caiTrigger`, `caiSaoLuu`, `tuKiemKhoa`. |
| `nhip.gs` | Nhịp "app đang mở": hành động `nhip`, tab `nhip`, hàm cài `nhipCaiDat`. Dán thành file `nhip`. Xem `docs/tram-nhip.md`. |
| `danh_muc_model.gs` | Danh mục model cho Bóc tách: hành động `danh_muc_model` (chỉ đọc, không cần mã máy), tab `4_danh_muc_model` (quản trị sửa tay), tab tự tạo ở lần gọi đầu. Dán thành file `danh_muc_model`. |
| `google_oauth.gs` | Hành động `google_oauth` (chỉ đọc, không cần mã máy): trả client_id / client_secret OAuth Desktop cho nút Đăng nhập Google, đọc từ Script Properties `GOOGLE_OAUTH_CLIENT_ID`, `GOOGLE_OAUTH_CLIENT_SECRET`. Dán thành file `google_oauth`. |
| `appsscript.json` | Múi giờ, quyền, web app Anyone. |
| `test/` | Test Node: `node --test sohoa-sm/apps-script/test/loi.test.js`. |

## Triển khai (chủ Sheet)
0. **Trước hết** đổi token bot Telegram (BotFather › `/revoke`) và vô hiệu khoá service account cũ (Google Cloud Console), gỡ email service account khỏi chia sẻ spreadsheet.
1. Thử quyền: deploy 1 web app chỉ có `doGet` → `curl -L <url>` từ máy ngoài tên miền phải ra `{"ok":true…}`.
2. Tạo khoá: `openssl genpkey -algorithm RSA -pkeyopt rsa_keygen_bits:2048 -out license_priv.pem` và `openssl pkey -in license_priv.pem -pubout -out license_pub.pem`.
3. Spreadsheet › Tiện ích mở rộng › Apps Script: tạo file `loi` (dán `loi.js`), `license` (dán `license.gs`), bật hiện `appsscript.json` (Project Settings) rồi dán nội dung.
4. Project Settings › Script Properties: `KHOA_BI_MAT` = toàn bộ `license_priv.pem` (dán nguyên, có thể thay xuống dòng bằng `\n`). Chạy `tuKiemKhoa` → Execution log có `chu_ky=…`. Xoá `license_priv.pem` khỏi máy.
5. Deploy › New deployment › Web app (Execute as **Me**, Who has access **Anyone**) → chép URL. Sửa script sau này: Manage deployments › Edit › **New version** (giữ nguyên URL).
6. Script Properties: `TELEGRAM_TOKEN` = token bot, `TELEGRAM_CHAT_ID` = id nhóm (đổi token / nhóm: sửa ở đây, không cần cài lại app).
7. Chạy `caiTrigger` 1 lần, cấp quyền khi Google hỏi.
8. Gửi `license_pub.pem` + URL cho người build app (khoá công khai không phải bí mật).
9. Chạy `caiSaoLuu` 1 lần, cấp quyền Drive khi Google hỏi (tạo thư mục `Bóc tách dữ liệu` cùng cấp Sheet). **Đổi quyền (scope) trong `appsscript.json` thì phải chạy lại 1 hàm và cấp quyền TRƯỚC khi update-deployment**, nếu không web app báo lỗi quyền với mọi máy (license dừng).

## Mã chức năng Ký số (`ky_so`)
Từ app 2.10.0 có thêm chức năng **Ký số**: `TEN_CN.ky_so`, hành động `thong_ke_ky_so` (tin báo `tinKySo`) và lượt `ky_so` dùng chung hạn mức như các chức năng khác (Kiểm tra chữ ký không gọi trạm). **Deploy bản `loi.js` / `license.gs` mới (New version) TRƯỚC khi phát hành app 2.10.0**: trạm cũ trả `hanh_dong` cho mã lạ nên lần chạy Ký số không được xác nhận. Bản app cũ không ảnh hưởng. Sau khi deploy, chạy thử 1 lô Ký số và kiểm tab `1_license` (cột Đã dùng tăng 1) + tin Telegram "Ký số".

## Mã chức năng Scan Canon (`scan_canon`)
Từ app 2.11.0 có thêm chức năng **Scan Canon**: `TEN_CN.scan_canon` và lượt `scan_canon` dùng chung hạn mức như các chức năng khác (mỗi file PDF xuất ra = 1 lượt). **Deploy bản `loi.js` / `license.gs` mới (New version) TRƯỚC khi phát hành app 2.11.0**: trạm cũ từ chối cả lô có mã lạ nên lượt Scan Canon không được xác nhận (app giữ lượt trong sổ và gửi lại sau). Bản app cũ không ảnh hưởng. Sau khi deploy, chạy `node --test apps-script/test/loi.test.js`, rồi quét thử 1 PDF và kiểm tab `1_license` (cột Đã dùng tăng 1).

## Bản đang chạy
- Dự án Apps Script gắn Monitor_dema4 (tạo bằng `clasp create --parentId <id Sheet>`); deployment web app `AKfycbyR90…` — URL nằm ở `URL_TRAM` (`src/tram.rs`).
- Sửa script: chép `loi.js`, `license.gs` (đổi tên `license.js`), `appsscript.json` vào thư mục có `.clasp.json` → `clasp push --force` → `clasp update-deployment <deploymentId>` (giữ URL). clasp 3 có thể báo "already up to date" khi chỉ xoá file: sửa 1 file rồi push lại, kiểm bằng `clasp pull` vào thư mục trống.

- **Trước mỗi lần phát hành app:** chạy `sh apps-script/kiem-tra-tram-da-trien-khai.sh` (từ thư mục `sohoa-sm`). Kịch bản gửi yêu cầu trống tới trạm đang chạy cho từng hành động thống kê trong `loi.js`, không ghi gì vào Sheet; báo `THIẾU` và thoát mã 1 nếu trạm đang chạy là bản cũ. Khi đó triển khai trạm (New version) rồi mới phát hành. Lý do: app 2.10.0–2.12.2 đã phát hành khi trạm chưa có `ky_so`, nên mỗi máy bị chặn mọi chức năng sau 2 lần ký (2 lượt chưa được trạm xác nhận). Kịch bản không dò được mã `cn` không có hành động thống kê riêng (ví dụ `scan_canon`).
- **Thêm chức năng mới (mã `cn`):** thêm mã vào `TEN_CN` trong `loi.js`, chạy `node --test apps-script/test/loi.test.js`, **deploy trạm trước khi phát hành app** có chức năng đó. Trạm cũ từ chối cả lô `ghi_lan` có `cn` lạ; app mới gửi lượt của mã mới thành lô riêng (`ChucNang::la_ma_moi`) nên lượt của các chức năng cũ không bị kéo theo, nhưng lượt mã mới chỉ được ghi sau khi trạm nâng cấp. Mã hiện có: `dem`, `tach`, `muc_luc`, `boc_tach`, `xoa_ghim`, `scan_canon`.

## Cột tab `1_license` theo tiêu đề
Trạm tìm cột theo **tiêu đề hàng 1** (`TIEU_DE_MAY` + tên khác trong `loi.js`, so không phân biệt hoa thường / khoảng trắng), không theo vị trí: đổi chỗ cột, chèn cột riêng, dời cột ● đều được. Mỗi tiêu đề chỉ ghi vào 1 cột (lặp tiêu đề thì cột đầu tiên); cột lạ trạm không ghi. Đổi **tên** tiêu đề thì trạm coi là thiếu và thêm cột mới mang tiêu đề chuẩn ở cuối bảng — muốn đổi tên thì thêm tên vào `TEN_KHAC_MAY` (cột Mã máy nhận cả "ID", "Mã"). Riêng cột Mã máy: tiêu đề lạ mà sheet đã có dữ liệu thì trạm nhận cột theo giá trị `SM-…`, không thấy thì báo lỗi — không bao giờ thêm cột Mã máy mới (sẽ tạo dòng trùng cho mọi máy cũ). Cột `Model máy` (model, SN, CPU, RAM, GPU do app gửi) được thêm tự động ở lời gọi đầu tiên. Cột `Cách đây` (nhip.gs tự thêm sau `Lần dùng cuối` rồi ẩn cột giờ gốc) là công thức: "đang dùng" khi app có nhịp, còn lại "cách đây N phút / tiếng / ngày" — không gõ vào ô dưới tiêu đề. Ô `Đơn vị` hiện trong tin Telegram sau Tên máy; Model máy tách thành 2 dòng Model và Chi tiết (SN, CPU, RAM, GPU).

**Thứ tự nạp file:** Apps Script nạp `license.gs` trước `loi.js` (theo tên) — biến toàn cục của `loi.js` chỉ được dùng bên trong hàm, không gán ở cấp file trong `license.gs` / `nhip.gs`. Thử bản mới bằng `clasp deploy` (deployment riêng, URL riêng) rồi mới `update-deployment` bản chính; lỗi thì `clasp update-deployment <id> -V <bản cũ>`.

## Sao lưu Bóc tách
App gửi `sao_luu_boc_tach` (bảng kết quả 1 thư mục nguồn) khi có thay đổi, tối đa 1 lần/phút. Trạm ghi lại cả file
`Bóc tách dữ liệu/<mã máy>/<tên thư mục>_<băm đường dẫn>` (tab Kết quả + Thông tin), chạy ngoài khoá trạm. Trạm chỉ nhận ghi,
không có lệnh đọc. Giới hạn: 5000 dòng, 60 cột, 5000 ký tự/ô, 120 lần/giờ mỗi máy.

## Bố cục Sheet
`1_license` (mỗi máy 1 dòng; I Đã dùng = tổng mọi chức năng, J Hạn mức chung; cột ẩn N: 20 mã lần gần nhất để chống trùng — bảng cũ theo từng chức năng được trạm tự chuyển ở lời gọi đầu tiên, bản sao lưu ở tab ẩn `1_license_cu_<ngày>`) · `2_nguong_trang` (mỗi lần Tách 1 dòng) · `3_hang_doi_telegram` (ẩn: chuột phải thanh tab › Hiện). Ý nghĩa từng cột: rê chuột vào ô tiêu đề (ghi chú); hướng dẫn cấp lượt ở ghi chú ô A1 tab `1_license`. Tiêu đề vàng = cột Sao Mai sửa. Cột mã / phiên bản / MAC / IP định dạng chữ (tránh Sheets đổi `0.6.0` thành ngày).

## Cấp lượt
Tab `1_license` → tìm mã máy → sửa **Hạn mức** (tổng số lần, dùng chung mọi chức năng) → Trạng thái **Đã cấp** → khách bấm **Kiểm tra lại**. Chi tiết: ghi chú ô A1.

## Đổi mẫu tin Telegram
Sửa `soanTinDem` / `soanTinTach` / `dongNguong` trong `loi.js` + mẫu trong `test/mau-tin/`, chạy test Node, dán lại vào Apps Script (New version).

## Cảnh báo mô hình đọc nội bộ (`canh_bao_mo_hinh`)
Script `/usr/local/bin/vintern-suc-khoe.sh` trên máy chủ mô hình 10.20.0.36 (systemd `vintern-suc-khoe.timer`, mỗi phút) kiểm `vllm-vintern` + `GET 127.0.0.1:8001/v1/models`. Hỏng: tự khởi động lại service (tối đa 10 phút/lần) và gửi `canh_bao_mo_hinh` (`loai: hong`) mỗi phút; chạy lại được: gửi 1 lần `loai: chay_lai`. Trạm tự soạn tin từ các trường đã làm sạch (không nhận nguyên văn tin), giới hạn 3 tin/phút, xếp vào hàng đợi Telegram chung — token bot không nằm trên máy chủ mô hình. Không đụng bảng license.
