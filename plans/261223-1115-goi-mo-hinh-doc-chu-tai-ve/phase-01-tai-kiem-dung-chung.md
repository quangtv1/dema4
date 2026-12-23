# Phase 1 – Tách phần tải + kiểm file ra `chung/`

## Bối cảnh

`sohoa-sm/src/chuc_nang/xoa_ghim/core/mo_hinh.rs` đã có: tải qua ureq, ghi `.part` rồi đổi tên, kiểm kích thước + SHA-256, nhập file có sẵn, `TaiMoHinh` chạy nền có tiến độ / huỷ, `TrangThaiMoHinh` cho giao diện. Tất cả gắn cứng hằng của YOLO.

## Yêu cầu

- Phần chung không biết gì về YOLO: nhận `url`, `dich`, `co`, `sha`.
- Xoá ghim giữ nguyên hành vi và giao diện.

## File

- Tạo `sohoa-sm/src/chung/tai_mo_hinh.rs`: `ghi_an_toan`, `chep_kiem`, `tai_kiem`, `nhap_kiem`, `TrangThaiMoHinh`, `TaiMoHinh::{tai_tu, nhap_tu, trang_thai, huy, xong}` (pub(crate)).
- Sửa `sohoa-sm/src/chung/mod.rs`: khai báo module.
- Sửa `sohoa-sm/src/chuc_nang/xoa_ghim/core/mo_hinh.rs`: chỉ còn hằng YOLO + `duong_dan`, `co_san`, `tai`, `nhap` gọi sang `chung::tai_mo_hinh`; tests chuyển theo hàm.
- Sửa `sohoa-sm/src/chuc_nang/xoa_ghim/gui/the_cau_hinh.rs`: đổi đường `use`.

## Bước

1. Chuyển nguyên văn các hàm, đổi tham số hằng thành đối số.
2. Thêm `TaiMoHinh::nhap_tu(nguon, dich, co, sha, bao_doi)` (hiện `nhap` dùng `duong_dan()` cố định).
3. Thêm `tai_ve_bo_nho(url, gioi_han) -> Vec<u8>` cho file danh sách nhỏ (phase 4).

## Kiểm

- Tests sẵn có của `mo_hinh.rs` (máy chủ cục bộ 127.0.0.1, sai SHA, huỷ, nhập file) chạy trên module mới.
- Build `--profile thu`, mở thẻ cấu hình Xoá ghim thấy nút tải như cũ.

## Rủi ro

Thấp, chỉ dời code. Lùi lại: revert commit.
