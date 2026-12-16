# Kiến trúc mã nguồn sohoa-sm

Ứng dụng desktop Rust / egui. Mã nguồn chia theo **chức năng**, mỗi chức năng tự chứa phần xử lý và màn hình; phần dùng chung tách thành hai tầng riêng. Quy chuẩn đặt tên: `docs/code-standards.md`.

## Cây thư mục `sohoa-sm/src/`

```
main.rs              khai báo module, mở app hoặc chuyển sang dòng lệnh
dong_lenh.rs         chế độ dòng lệnh: đếm không giao diện, --tach
app/                 vỏ ứng dụng
  mod.rs             UngDungChinh, chuyển màn (Man), chay()
  dai_tieu_de.rs     dải tiêu đề tự vẽ trên macOS
  menu.rs  wgpu.rs  viec_nen.rs  trang_chu.rs  tro_giup.rs
  phien.rs           hộp Xuất / Nhập phiên
  phien_lam_viec/    đóng gói / nhập dữ liệu làm dở của mọi chức năng (zip)
chuc_nang/
  dem_a4/gui/        màn Đếm trang A4
  tach_van_ban/      core/ (nhãn, gán nhãn tự động, tách PDF, phiên phân tích theo thư mục, chuyển kho) + gui/ (màn Tách)
  xoa_ghim/          core/ (vùng, thao tác xoay / nghiêng / cắt, biến đổi trang, xử lý ảnh, AI, đo nghiêng, Scan hướng,
                     kho vùng + kết quả quét + duyệt, lõi xuất) + gui/ (màn Xóa ghim / Crop: Gốc | Đích, lưới Nghi,
                     phóng to, hộp Thực hiện)
  boc_tach/          core/ (mô hình AI, Excel, Sheet) + gui/
  muc_luc/           core/ (đọc bảng, sinh DOCX) + gui/
  ky_so/             core/ (pdf/: ghi nối bản + khối chữ ký + so revision, không đi qua chung/pdf/cat.rs; mat_ma/: CMS, TSA,
                     xác minh, CA Ban Cơ yếu ghim; trait `SigningKey` + `NguonKhoa` (nguon_khoa.rs): Windows `mat_ma/win` CNG/CAPI,
                     macOS `mat_ma/mac` PKCS#11 + chuỗi CA thuần Rust; trait `KhoPin` (pin.rs): DPAPI / Keychain; lo/: lô ký nền,
                     kiem_tra / bao_cao: kiểm tra chữ ký + báo cáo PDF) + gui/ (màn Ký số, vị trí chữ ký, Kiểm tra chữ ký).
                     Mã theo HĐH nằm sau `#[cfg(windows)]` / `#[cfg(target_os = "macos")]`
  scan_canon/        core/ (trait `MayQuet` + máy quét giả; giao_thuc: thông điệp JSON dòng giữa app và tiến trình con quét;
                     tien_trinh: chạy / dừng tiến trình con, hàng đợi xử lý trang; twain/ (Windows, `#[cfg(windows)]`): TWAIN 2.x qua DSM;
                     sane (macOS): bọc `scanimage` có sẵn trên máy, ghi PNG rồi nén JPEG đúng chất lượng của hồ sơ; trang: dò trắng + Nghi trắng + nhị phân hoá Đen trắng; lo: lô tạm trên đĩa, khôi phục sau khi đóng app; xuat: PDF; ho_so;
                     luu_tru + s3 + tai_len + bi_mat: nơi lưu (ổ cứng / MinIO / S3 / GCS), máy khách S3 dùng chung `rusty-s3` (URL ký sẵn SigV4) + `ureq`,
                     tải PDF đã ghi lên nền với thử lại, khoá truy cập trong Keychain / DPAPI)
                     + gui/ (màn Scan Canon: hồ sơ quét, lưới trang, tab Nghi trắng, Lưu, mở Bóc tách).
                     Quét chạy trong tiến trình con để driver hỏng hoặc treo không kéo sập app (app gửi `dung`, quá hạn thì kill)
  cau_hinh/gui/      màn Cấu hình (hop_cau_hinh: thân từng chức năng)
giao_dien/           UI dùng chung: chu_de (màu, phông), widget, bang, cot_trai, khung_hop,
                     bieu_tuong, dinh_dang, doan_van, gan_day, gioi_thieu, logo_*, hop_license,
                     chon_thu_muc; thành phần lưới / chọn trang dùng chung Tách + Xóa ghim:
                     bo_chon (chọn kiểu Explorer + bố cục lưới), anh_nho (ảnh thu nhỏ, luồng vẽ + LRU),
                     luoi_chon (chuột trên lưới), tab_loc (tab lọc), thanh_hoi (khung thanh hỏi duyệt)
chung/               lõi dùng chung, không UI: pdf/ (dem, cat, anh, cache_trang, render), kho,
                     phan_tich/ (động cơ phân tích trang: huong_trang, chi_so_trang, doc_ma,
                     phan_tich_trang, hang_doi, dung_luong), du_lieu_an, moc_sua, duong_dan,
                     duyet_thu_muc, cau_hinh, license, tram, telegram, ghi_file,
                     gioi_han (ngân sách RAM ảnh trang dùng chung Tách + Xóa ghim + phân tích),
                     khoa_cache (kho khoá API / bí mật mã hoá), ffi_dpapi (Windows DPAPI),
                     chan_panic (lỗi bất ngờ của 1 file trong lô thành lỗi thường),
                     thu_nghiem (chỉ test)
```

## Quy tắc phụ thuộc

```
app  →  chuc_nang/*  →  giao_dien  →  chung
```

- Chức năng không `use` chức năng khác; thứ hai chức năng cùng cần → đưa xuống `giao_dien` (có egui) hoặc `chung` (không egui). Tách và Xóa ghim dùng chung động cơ `chung/phan_tich/` (vẽ trang → chỉ số trắng / hướng / mã) và các thành phần lưới ở `giao_dien/`; Xóa ghim không `use` Tách.
- Scan hướng của Xóa ghim chỉ **đọc** kết quả Tách trong `chung/kho` (bản ghi phân tích); kết quả quét riêng ghi ở kho Xóa ghim.
- `chung/` và `chuc_nang/*/core/` không dùng giao diện.

### Ngoại lệ còn lại (đã biết, chưa gỡ)

Test `src/kiem_tang.rs` quét mã nguồn và giữ danh sách đầy đủ từng file đang phạm quy tắc (`CHO_PHEP_PHU_THUOC`, `CHO_PHEP_GIAO_DIEN`): thêm phụ thuộc sai tầng mới thì test hỏng; gỡ được chỗ cũ thì xoá dòng tương ứng. Bảng dưới là các nhóm chính.

| Chỗ | Lý do | Hướng gỡ khi cần |
|---|---|---|
| `chuc_nang/cau_hinh` ↔ từng chức năng | Màn Cấu hình vẽ thân cấu hình của từng chức năng; Xóa ghim, Bóc tách nhúng thẻ cấu hình | Có chủ đích |
| `chung/cau_hinh.rs` → boc_tach / tach_van_ban / muc_luc / xoa_ghim | Hàm đổi cấu hình sang kiểu riêng của chức năng (`ket_noi`, `anh`, kiểm mẫu tên Tách…) và `KieuGhi` của Xóa ghim trong thẻ cấu hình | Chuyển các hàm đổi vào từng chức năng |
| `chung/kho.rs` → `tach_van_ban::core::nhan::{Nhan, Xoay}`, `chung/moc_sua.rs` → `BangNhan` | Kho dữ liệu chung lưu cả bản ghi nhãn của Tách; định dạng lưu không được đổi. (Kết quả phân tích trang đã ở `chung/phan_tich` + `chung/pdf/cache_trang.rs`, không còn phụ thuộc Tách.) | Chuyển `Nhan`, `Xoay`, `BangNhan` xuống `chung` |
| `chung/tram.rs` → muc_luc / tach_van_ban | Gói số liệu thống kê theo kiểu của chức năng | Chuyển `so_lieu_muc_luc`, `so_lieu_tach` vào chức năng |
| `giao_dien::chu_de::cai_giao_dien` → đăng ký biểu tượng Xóa ghim, Cấu hình | Nạp một lần lúc mở app | Để từng màn tự đăng ký |
| `boc_tach` → `tach_van_ban::core::nhan`, `muc_luc::core::{khop, doc_bang}` | Dùng hàm chuẩn hoá tên / đọc bảng | Chuyển các hàm chuỗi thuần xuống `chung` |
| `boc_tach/core/sheet.rs` dùng `egui::Context` | Luồng đồng bộ nền yêu cầu vẽ lại màn | Truyền callback thay cho Context |
| `tach_van_ban` (core + gui, 8 file) → `xoa_ghim` | Xóa ghim từng trang ngay trong Tách, phóng to dùng màn vẽ vùng của Xóa ghim | Chuyển phần lõi xoá ghim / vẽ vùng dùng chung xuống `chung` / `giao_dien` |
| `giao_dien/kho_dam_may/*` → `boc_tach` | Kho đám mây dùng xác thực Google Sheet / Drive, kiểu profile của Bóc tách | Chuyển xác thực Sheet / Drive xuống `chung/google_*` |
| `ky_so`, `dong_goi_sip` `gui/kieu.rs` → `xoa_ghim`; `ky_so`, `boc_tach` → `scan_canon` | Phông chữ `xoa_ghim::gui::font_ks`; hàm tiện ích `scan_canon::core` (`lo::cho_trong`, `ho_so::thu_muc_desktop`) | Chuyển `font_ks` xuống `giao_dien`, hai hàm tiện ích xuống `chung` |

## Thêm chức năng mới

1. Tạo `chuc_nang/<ten>.rs` (`pub(crate) mod core; pub(crate) mod gui;`) và thư mục `chuc_nang/<ten>/{core,gui}/`; khai báo trong `chuc_nang.rs`.
2. Xử lý trong `core/` (không egui, có test); màn hình trong `gui/` dùng `giao_dien::*` cho màu, nút, bảng.
3. Đăng ký màn trong `app/mod.rs` (`Man`, menu) và ô trên trang chủ (`app/trang_chu.rs`).
4. Cấu hình riêng: kiểu ở `chung/cau_hinh.rs`, thân màn Cấu hình ở `chuc_nang/cau_hinh/gui/hop_cau_hinh/`.

## Kiểm tra

- `cargo test --release` (568 test; 66 bỏ qua cần dữ liệu mẫu / GPU qua biến môi trường).
- Kiểm thử tải (chạy tay, `kiem_thu_tai.rs`): `xoa_ghim`, `xoa_ghim_crop_xoay`, `xoa_ghim_chi_cat`, `xoa_ghim_chi_xoay`, `xoa_ghim_quet`, `tach`… trên thư mục PDF lớn (`DEMA4_TAI`), ghi TSV + tổng kết để so byte giữa hai bản.
- `cargo clippy --release` không cảnh báo.
- `kiem_tang`: quy tắc phụ thuộc giữa các tầng (xem trên).
- `kiem_thu_doc_hai`: PDF hỏng / dị dạng (dựng trong test + mọi file trong `sohoa-sm/tests_data/doc_hai/`) chạy qua lõi Đếm, Tách, Xóa ghim, Ký số, Đóng gói SIP, không được panic. Sửa lỗi sập vì một file cụ thể thì chép file đó (đã bỏ dữ liệu riêng tư) vào `doc_hai/`.
- Lô Tách, Xóa ghim, Ký số, Bóc tách, Scan Canon và phân tích trang bọc từng file / trang bằng `chung::chan_panic::chay`: lỗi bất ngờ chỉ thành lỗi của file đó.
- Mục chưa dùng ghi `#[allow(dead_code)] // chưa dùng` hoặc `// chỉ test dùng, chưa nối vào giao diện` tại chỗ — không đặt cho cả module.
