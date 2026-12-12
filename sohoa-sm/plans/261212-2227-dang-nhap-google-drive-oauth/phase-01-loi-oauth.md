# Giai đoạn 1 — Lõi OAuth

## Yêu cầu
- Đăng nhập: mở trình duyệt mặc định tới `accounts.google.com/o/oauth2/v2/auth` (`response_type=code`, PKCE S256, `state` ngẫu nhiên, `access_type=offline`, `prompt=consent`, `redirect_uri=http://127.0.0.1:<cổng>`).
- Nghe 1 kết nối trên `127.0.0.1:<cổng ngẫu nhiên>` (chờ tối đa 5 phút, huỷ được), kiểm `state`, trả trang HTML "Đã đăng nhập — quay lại Sổ hoá SM".
- Đổi code → `access_token` + `refresh_token` + `id_token`/userinfo để lấy email.
- Làm mới: `grant_type=refresh_token`; nhớ access token trong bộ nhớ tới ~5 phút trước hạn. `invalid_grant` → lỗi riêng `HetPhien`.
- Đăng xuất: `POST oauth2.googleapis.com/revoke` + xoá khỏi kho bí mật.
- Client ID / secret: hành động trạm `google_oauth` (script property `GOOGLE_OAUTH_CLIENT_ID/SECRET`), nhớ 1 giờ; trạm chưa có → báo "Trạm chưa cấu hình đăng nhập Google".

## File
- Mới `src/chung/google_oauth.rs`: `dang_nhap(huy) -> Result<PhienGoogle>`, `token(&PhienGoogle) -> Result<String, LoiGoogle>`, `dang_xuat`.
- `src/chung/tram.rs`: `cau_hinh_oauth()` như `danh_muc_model`.
- `apps-script/`: file `google_oauth.gs` + README + dòng kiểm trong `kiem-tra-tram-da-trien-khai.sh`.

## Kiểm thử
- Máy chủ token giả (tiny_http / TcpListener trong test): đổi code, làm mới, `invalid_grant` → `HetPhien`, sai `state` → từ chối.
- Không log token / code; `Debug` che giá trị.
