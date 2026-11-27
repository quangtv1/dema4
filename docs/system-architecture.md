# Kiến trúc mã nguồn dema4_rs

Ứng dụng desktop Rust / egui. Mã nguồn chia theo **chức năng**, mỗi chức năng tự chứa phần xử lý và màn hình; phần dùng chung tách thành hai tầng riêng. Quy chuẩn đặt tên: `docs/code-standards.md`.

## Cây thư mục `dema4_rs/src/`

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
  tach_van_ban/      loi/ (phân tích, nhãn, tách PDF) + gui/ (màn Tách)
  xoa_ghim/          loi/ (vùng, xử lý ảnh, AI, kho vùng) + gui/
  boc_tach/          loi/ (mô hình AI, Excel, Sheet) + gui/
  muc_luc/           loi/ (đọc bảng, sinh DOCX) + gui/
  cau_hinh/gui/      màn Cấu hình (hop_cau_hinh: thân từng chức năng)
giao_dien/           UI dùng chung: chu_de (màu, phông), widget, bang, cot_trai, khung_hop,
                     bieu_tuong, dinh_dang, doan_van, gan_day, gioi_thieu, logo_*, hop_license
chung/               lõi dùng chung, không UI: pdf/ (dem, cat, anh, cache_trang, render), kho,
                     du_lieu_an, moc_sua, duong_dan, duyet_thu_muc, cau_hinh, license, tram,
                     telegram, ghi_file, thu_nghiem (chỉ test)
```

## Quy tắc phụ thuộc

```
app  →  chuc_nang/*  →  giao_dien  →  chung
```

- Chức năng không `use` chức năng khác; thứ hai chức năng cùng cần → đưa xuống `giao_dien` (có egui) hoặc `chung` (không egui).
- `chung/` và `chuc_nang/*/loi/` không dùng giao diện.

### Ngoại lệ còn lại (đã biết, chưa gỡ)

| Chỗ | Lý do | Hướng gỡ khi cần |
|---|---|---|
| `chuc_nang/cau_hinh` ↔ từng chức năng | Màn Cấu hình vẽ thân cấu hình của từng chức năng; Xóa ghim, Bóc tách nhúng thẻ cấu hình | Có chủ đích |
| `chung/cau_hinh.rs` → boc_tach / tach_van_ban / muc_luc | Hàm đổi cấu hình sang kiểu riêng của chức năng (`ket_noi`, `cau_hinh_phan_tich`…) | Chuyển các hàm đổi vào từng chức năng |
| `chung/kho.rs`, `chung/pdf/cache_trang.rs`, `chung/moc_sua.rs` → `tach_van_ban::loi` (nhãn, kết quả phân tích) | Kho dữ liệu chung lưu cả bản ghi Tách; định dạng lưu không được đổi | Chuyển các kiểu dữ liệu đó xuống `chung` |
| `chung/tram.rs` → muc_luc / tach_van_ban | Gói số liệu thống kê theo kiểu của chức năng | Chuyển `so_lieu_muc_luc`, `so_lieu_tach` vào chức năng |
| `giao_dien::chu_de::cai_giao_dien` → đăng ký biểu tượng Xóa ghim, Cấu hình | Nạp một lần lúc mở app | Để từng màn tự đăng ký |
| `boc_tach` → `tach_van_ban::loi::nhan`, `muc_luc::loi::{khop, doc_bang}` | Dùng hàm chuẩn hoá tên / đọc bảng | Chuyển các hàm chuỗi thuần xuống `chung` |
| `boc_tach/loi/sheet.rs` dùng `egui::Context` | Luồng đồng bộ nền yêu cầu vẽ lại màn | Truyền callback thay cho Context |

## Thêm chức năng mới

1. Tạo `chuc_nang/<ten>.rs` (`pub(crate) mod loi; pub(crate) mod gui;`) và thư mục `chuc_nang/<ten>/{loi,gui}/`; khai báo trong `chuc_nang.rs`.
2. Xử lý trong `loi/` (không egui, có test); màn hình trong `gui/` dùng `giao_dien::*` cho màu, nút, bảng.
3. Đăng ký màn trong `app/mod.rs` (`Man`, menu) và ô trên trang chủ (`app/trang_chu.rs`).
4. Cấu hình riêng: kiểu ở `chung/cau_hinh.rs`, thân màn Cấu hình ở `chuc_nang/cau_hinh/gui/hop_cau_hinh/`.

## Kiểm tra

- `cargo test --release` (440 test; 55 bỏ qua cần dữ liệu mẫu qua biến môi trường).
- `cargo clippy --release` không cảnh báo.
- Mục chưa dùng ghi `#[allow(dead_code)] // chưa dùng` hoặc `// chỉ test dùng, chưa nối vào giao diện` tại chỗ — không đặt cho cả module.
