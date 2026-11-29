# Phase 08 — Cấu hình Ký số + bố trí chữ ký (8h)

## Overview
Đưa cấu hình Ký số vào `.dema4_saomai.cfg` (quyết định 5) và port lõi bố trí vị trí chữ ký `B:crates/smks-core/src/stamp_plan.rs` (647, 16 test). Thêm tab "Ký số" trong hộp Cấu hình.

## Requirements
- `CauHinh.ky_so: CauHinhKySo` trong `chung/cau_hinh.rs` (cùng mẫu `CauHinhXoaGhim`, dòng ~97). Khoá (tiền tố `ky_so.`), mặc định theo `B:config.rs`:
  | Khoá | Ý nghĩa | Mặc định |
  |---|---|---|
  | `ky_so.hien_thi` | không hiển thị / chữ / ảnh / ảnh + chữ (`SignatureMode`) | như nhánh |
  | `ky_so.ly_do`, `ky_so.noi_ky` | Reason / Location | rỗng |
  | `ky_so.anh` | đường dẫn ảnh chữ ký | rỗng |
  | `ky_so.bo_cuc`, `ky_so.ty_le_anh`, `ky_so.khoang` | bố cục ảnh / chữ (`ImageLayout`, share, gap) | như nhánh |
  | `ky_so.font`, `ky_so.co_chu`, `ky_so.mau_chu` | font (5 tên), cỡ, màu | `Times New Roman`, theo nhánh |
  | `ky_so.anh_dam`, `ky_so.anh_net`, `ky_so.anh_muc` | xử lý ảnh chữ ký (`ImageConfig`) | như nhánh |
  | `ky_so.kieu` | ký chính / ký nháy (`SignKind`) | ký chính |
  | `ky_so.mau` | danh sách mẫu vị trí (`SignatureProfile`), **một dòng JSON** | mẫu mặc định "dưới phải trang cuối, lề 15/20 mm" |
  | `ky_so.ra` | chế độ ra (`OutputMode`: thư mục `_DaKySo` / cạnh file gốc với hậu tố) | `_DaKySo` |
  | `ky_so.tsa` | URL TSA | `http://tsa.ca.gov.vn/` |
  | `ky_so.song_song` | số file chuẩn bị song song (1–8) | `parallelism()` của nhánh |
  | `ky_so.nho_pin` | trạng thái ô "Nhớ mã PIN" (chỉ cờ, không PIN) | `0` |
  | `ky_so.pkcs11_them` | (macOS) đường dẫn module PKCS#11 thêm, `;` ngăn | rỗng |
- Làm sạch giá trị (port hàm sanitize của `B:config.rs`): URL TSA phải `http(s)://`, cỡ chữ trong khoảng, JSON mẫu hỏng → mặc định (không panic). Bỏ đọc JSON riêng và nâng version của nhánh.
- Mặc định thì không ghi khoá (giữ file gọn, như `tc_thu_tu`).
- Vị trí riêng từng file (`file_positions`, `skip_files`…): **không** vào cấu hình; là trạng thái của màn (phase 11).
- Lưu Cấu hình (`app/mod.rs::sau_cau_hinh`, dòng ~557) phải giữ `ky_so.*` do màn Ký số ghi (ví dụ `ky_so.nho_pin`, mẫu vừa sửa) — kiểm cách hộp Cấu hình giữ `ch_cua_so_nho` và làm giống.
- Tab Cấu hình › "Ký số": TSA (ô + nút "Mặc định"), font (5 lựa chọn, báo "không có trên máy" nếu thiếu), lý do / nơi ký, số song song, nút **"Xoá PIN đã lưu"** (gọi `kho_pin().xoa_het()`, báo số mục đã xoá), (macOS) module PKCS#11 thêm.

## File
| Nhánh | Main | Cách | Test |
|---|---|---|---|
| `B:crates/smks-core/src/stamp_plan.rs` | `KS/loi/bo_tri.rs` | COPY | 16 |
| `B:crates/smks-core/src/config.rs` (kiểu + mặc định + sanitize) | `KS/loi/cau_hinh.rs` (kiểu enum/struct, `mac_dinh`, `lam_sach`, đổi qua lại khoá ↔ giá trị) | REWRITE | port ca áp được của 12 |
| `B:app/src-tauri/src/commands/config.rs` (159) | gộp vào trên | REWRITE | — |
| `B:app/ui/src/app/shell/config-dialog.component.ts` (480, phần Ký số) | `chuc_nang/cau_hinh/gui/hop_cau_hinh/than_ky_so.rs` | REWRITE egui | kittest |
| — | `chung/cau_hinh.rs`: trường `ky_so`, nhánh `k.starts_with("ky_so.")` trong `phan_tich` gọi `KS::loi::cau_hinh::doc_khoa`, `noi_dung` gọi `ghi_khoa` | sửa | mới |
| — | `chuc_nang/cau_hinh/gui/hop_cau_hinh.rs`: `TabCauHinh::KySo`, `CHUC_NANG: [_; 6]`, nhãn "Ký số" | sửa | sửa test có sẵn nếu đếm số tab |
| — | `app/mod.rs` `sau_cau_hinh` (chỉ nếu cần giữ khoá) | sửa nhỏ | — |

Phần phân tích khoá đặt ở `KS/loi/cau_hinh.rs` để `chung/cau_hinh.rs` chỉ thêm vài dòng (giữ file chung gọn).

## Steps
1. Port 16 test `stamp_plan` → `bo_tri.rs` → xanh.
2. Test cấu hình trước: mặc định không ghi khoá; ghi → đọc lại bằng nhau; JSON mẫu hỏng → mặc định; URL TSA sai → mặc định; file cấu hình 2.9.0 (không có `ky_so.*`) → mặc định; khoá lạ `ky_so.xyz` bỏ qua.
3. Cài `CauHinhKySo` + nối `phan_tich`/`noi_dung`.
4. Tab Cấu hình + kittest: tab "Ký số" có ô TSA, nút "Xoá PIN đã lưu"; bấm "Mặc định" TSA → về URL Ban Cơ yếu.
5. Chạy toàn bộ test `chuc_nang::cau_hinh` và `chung::cau_hinh` (có thể có test đếm tab / ảnh chụp hộp cấu hình cần cập nhật — sửa trong phase này).

## Tests
- Port 16 (`stamp_plan`) + ca áp được của 12 test `config` (mặc định, làm sạch; bỏ ca JSON version / migrate) → ước ~8.
- Mới ≥ 6 (bước 2) + 2 kittest.

## Success criteria
- `cargo test --release` toàn bộ xanh (không làm đỏ test Cấu hình có sẵn).
- Ghi cấu hình rồi mở lại app: giá trị Ký số còn; file không có khoá mặc định.

## Risks
- Hộp Cấu hình làm việc trên bản sao `CauHinh` rồi ghi đè → có thể ghi đè `ky_so.*` vừa đổi ở màn Ký số. Giảm: test "đổi ở màn rồi lưu Cấu hình vẫn giữ".
- Một dòng JSON dài cho `ky_so.mau` → vẫn đọc được bằng parser khoá=giá trị (tách ở `=` đầu tiên — đúng như `split_once('=')` hiện tại, `chung/cau_hinh.rs:439`). Test có `=` trong JSON.
- Rollback: bỏ trường `ky_so` + tab; khoá `ky_so.*` trong file cũ sẽ bị bỏ qua.

## Kết quả thực hiện (2026-11-30)
- [x] `KS/loi/bo_tri.rs`: bộ lập kế hoạch dấu đỏ / chữ ký tươi theo trang (`build_rules`, `plan`, `parse_custom_pages`); 16 test (15 port + 1 viết lại không qua JSON). Lỗi dùng `StampImageInvalid` (mã `MergeStampInvalid` đã bỏ ở lõi PDF); bỏ `serde` (không còn đường JSON từ giao diện web).
- [x] `KS/loi/cau_hinh.rs`: `CauHinhKySo` (đủ 20 khoá `ky_so.*` như bảng, gồm `pkcs11_them`), `doc_khoa` / `ghi_khoa` / `lam_sach`, mẫu vị trí `SignatureProfile` + `default_profiles` + `pick_profile`, `hien_thi_hieu_luc`, `pkcs11_them_duong_dan()` (cho `nguon_voi_them`), `tsa_hop_le`. Mặc định không ghi khoá; `ky_so.mau` là một dòng JSON (tự viết bằng `serde_json::Value`, không đụng kiểu của lõi PDF). TSA mặc định `http://tsa.ca.gov.vn/`.
- [x] `chung/cau_hinh.rs`: trường `ky_so`, nhánh `ky_so.` trong `phan_tich`, `lam_sach` sau vòng đọc, `ghi_khoa` trong `noi_dung` (3 dòng sửa + 1 import).
- [x] Tab Cấu hình › Ký số (`than_ky_so.rs`): TSA + nút "Mặc định" (báo đỏ nếu sai), font (combobox 5 font, báo "không có trên máy"), lý do / nơi ký, số file song song, (macOS) module PKCS#11 thêm, nút "Xoá PIN đã lưu" (`HopCauHinh::kho_pin`, báo số mục đã xoá). `TabCauHinh::KySo`, `CHUC_NANG` 6 tab, icon `ky_so`.
- [x] Giữ `ky_so.*` do màn Ký số ghi: tab chỉ sửa 6 trường (tsa, font, lý do, nơi ký, song song, pkcs11_them); `sau_cau_hinh` lấy 6 trường đó từ bản nháp, phần còn lại (nhớ PIN, mẫu, ảnh, kiểu…) giữ bản đang chạy; chấm cam của tab chỉ so 6 trường này (`chi_phan_cau_hinh`).
- Test mới: cau_hinh 14 (mặc định không ghi, ghi-đọc bằng nhau, JSON có `=` / hỏng, TSA sai, ngoài khoảng, khoá lạ, xuống dòng, mẫu trùng / nhiều mặc định, mẫu mặc định, chọn mẫu, kiểu ảnh, pkcs11, phần trang Cấu hình, không lộ PIN), `chung::cau_hinh` 2 (file 2.9.0, khoá lạ, JSON có `=`), kittest 2 (tab có ô / nút, Mặc định, Xoá PIN dùng kho trong bộ nhớ; chấm cam chỉ theo 6 trường), `phan.rs` thêm tab vào bảng kiểm.
- Kết quả macOS: `cargo test --release` 867 passed, 0 failed, 79 ignored; tập Tách của CI + `chuc_nang::ky_so` xanh; `cargo clippy --release --bin dema4_saomai` không cảnh báo; crate kiểm kiểu Windows (`clippy --tests --target x86_64-pc-windows-msvc`) sạch.
- [ ] CI Windows xanh (controller).

Lệch / quyết định:
- `stamp_plan` thực chất là bộ lập kế hoạch dấu đỏ / chữ ký tươi (không phải bố trí khung chữ ký, phần đó nằm ở `pdf/hinh_hoc.rs`); vẫn port nguyên theo bảng. Chưa có nơi gọi (dấu đỏ ngoài phạm vi các quyết định hiện tại): giữ vì đã chốt port; có thể gỡ nếu phase giao diện không dùng.
- `ky_so.ly_do` / `ky_so.noi_ky` mặc định rỗng (theo bảng), khác hằng `DEFAULT_REASON` / `DEFAULT_LOCATION` của nhánh; phase lô quyết định có dùng hằng đó khi rỗng hay không ghi trường.
- Chưa có khoá cho loại ảnh (dấu / chữ ký tươi) và hậu tố tên file của chế độ "cạnh file gốc" (bảng không liệt kê); thêm khi phase giao diện / lô cần.
- Bỏ các phần của config nhánh không thuộc kế hoạch: vị trí riêng từng file, `skip_files`, thiết lập token ẩn, nâng version JSON.
- `lam_sach` không đổi kiểu hiển thị có ảnh thành chữ khi chưa chọn ảnh (tránh làm mất lựa chọn lúc người dùng đang chỉnh); dùng `hien_thi_hieu_luc()` khi ký.
- Thêm `font_co_tren_may` vào `pdf/khoi_chu_ky.rs` (chỉ tìm file font, không nạp) cho báo "không có trên máy".
- Chưa chụp ảnh đối chiếu prototype tab Cấu hình › Ký số (yêu cầu bỏ chụp màn hình khi chỉnh UI nhanh); hộp Cấu hình chưa thêm cột như prototype 1060 px, dùng thân tab một cột như các tab có sẵn.
