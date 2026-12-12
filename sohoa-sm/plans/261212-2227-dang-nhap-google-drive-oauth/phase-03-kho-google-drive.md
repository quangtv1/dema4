# Giai đoạn 3 — Kho lưu trữ loại Google Drive

## Yêu cầu
- `LoaiLuuTru::GoogleDrive` (khoá `gdrive`), tên "Google Drive", mô tả = email.
- `KhoaTruyCap`: `access = "oauth:<email>"`, `bi_mat` = refresh token (kho bí mật mã hoá như khoá HMAC).
- Hộp Kết nối kho: chọn Google Drive → nút **Đăng nhập Google** (thay ô Access key / Secret) → chờ trình duyệt (nút Huỷ) → hiện email → Lưu kho.
- Duyệt: "bucket" = `My Drive` + từng Drive dùng chung (`drives.list`); thư mục con = `files.list` (`mimeType = folder`, `trashed=false`, `supportsAllDrives`, `includeItemsFromAllDrives`), hiện thêm số PDF / file khác như kho S3.
- `ViTriKho` thêm `id_thu_muc: String` (serde default, rỗng = gốc); `tien_to` giữ đường dẫn tên để hiện.
- Hộp duyệt: Huỷ / Lưu (đã làm cho chế độ Xem); Lưu → `lan_cuoi`.
- Tạo thư mục mới (chế độ Nơi lưu): `files.create` folder.
- Kho Google Drive **không** hiện ở menu nguồn Bóc tách / nơi lưu Scan Canon (chưa hỗ trợ đọc PDF từ Drive — để sau nếu cần).
- Hết phiên (`HetPhien`) → dòng kho báo "Phiên Google hết hạn" + nút Đăng nhập lại.

## File
- `src/chung/luu_tru_s3/luu_tru.rs`, `kho_dang_nhap.rs` (rẽ nhánh `liet_ke_bucket`, `liet_ke_muc`, `tao_thu_muc`, `kiem_quyen_ghi`, `kiem_tra_ket_noi`).
- Mới `src/chung/google_drive.rs`: liệt kê drive / thư mục, tạo thư mục, kiểm quyền ghi (`capabilities.canAddChildren`).
- `src/giao_dien/kho_dam_may/dang_nhap.rs`, `duyet.rs`; lọc ở `chuc_nang/boc_tach/gui/nguon_kho.rs`, `cau_hinh/hop_profile.rs` (menu Thêm nguồn), Scan Canon nơi lưu.

## Kiểm thử
- Máy chủ Drive giả: liệt kê phân trang, Drive dùng chung, thư mục rỗng, không quyền.
- `doc_ds_json` cấu hình cũ (không có `id_thu_muc`) vẫn đọc được.
