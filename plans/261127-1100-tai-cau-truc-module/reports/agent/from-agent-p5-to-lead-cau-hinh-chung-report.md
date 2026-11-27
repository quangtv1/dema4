# P5 → lead: Cấu hình + lớp chung (`chung/**`, `giao_dien/**`, `chuc_nang/cau_hinh/**`)

Nhánh `refactor/p5-cau-hinh-chung`, 4 commit trên `main`:

| Commit | Nội dung |
|---|---|
| `0422af8 refactor(chung): đổi use sang đường dẫn mới` | Mọi `crate::{tach_vb,boc_tach,muc_luc,xoa_ghim,dem_pdf,gui,gui_tach,gui_boc_tach,gui_xoa_ghim,gui_cau_hinh,tro_giup,license,tram,telegram,cau_hinh,logo_sao_mai}::` trong cây → đường dẫn thật (`crate::chung::…`, `crate::giao_dien::…`, `crate::chuc_nang::<x>::{loi,gui}::…`, `super::hop_cau_hinh`). Re-export tạm `tach_vb::{kho,cache_trang,du_lieu_an,moc_sua}` → `crate::chung::…`; `gui::{ChuDam,DO,…}` → `giao_dien::chu_de`; `gui::mo_bang_he_dieu_hanh` → `giao_dien::chon_thu_muc`. Trong cây không còn đường dẫn cũ nào (đã grep). |
| `2ddda69 refactor(cau-hinh): chia hop_cau_hinh theo chức năng` | Xem bên dưới |
| `284784d refactor(chung): tách test của kho và license ra file riêng` | `mod tests { … }` → `kho/tests.rs`, `license/tests.rs` (chỉ bỏ 4 dấu cách thụt đầu dòng; đã kiểm không có chuỗi nhiều dòng / raw string) |
| `af216b0 refactor(chung): sửa cảnh báo clippy …` | Xem phần Clippy |

## Chia file (số dòng)

`chuc_nang/cau_hinh/gui/hop_cau_hinh.rs` 1099 → module cha + 3 module con (thân Bóc tách / Xóa ghim đã nằm ở cây của chúng, không có gì để tách):

| File | Dòng | Nội dung |
|---|---|---|
| `hop_cau_hinh.rs` | 458 | `TabCauHinh`, `Keo`, `HopCauHinh` (trạng thái, nháp/gốc, `loi`, `ve_than`), `mac_dinh_*`, `uoc_toc_do`, hàm đọc số, test |
| `hop_cau_hinh/than_tach.rs` | 361 | `tab_tach`, `thanh_khoang`, ô loại mã, caro, chú thích vùng |
| `hop_cau_hinh/than_dem.rs` | 248 | `tab_dem`, `thuoc_kho`, gạch chéo, chú thích thước |
| `hop_cau_hinh/than_muc_luc.rs` | 82 | `tab_muc_luc` |

- Thân hàm giữ nguyên từng ký tự: so sánh tập dòng trước/sau (bỏ `use`, `//!`, dòng trống) chỉ khác ở `impl HopCauHinh {`/`}` bọc thêm, khai báo `mod`, và 1 chú thích tài liệu (`gui_cau_hinh::bieu_tuong` → `cau_hinh::gui::bieu_tuong`). `tab_dem`/`tab_tach`/`tab_muc_luc` thành `pub(super)` (để `ve_than` và test của cha gọi được); không đổi tầm nhìn nào khác.
- `HopCauHinh`, `TabCauHinh` và mọi trường/hàm công khai vẫn ở `chuc_nang::cau_hinh::gui::hop_cau_hinh::…`, nên `app/mod.rs`, `xoa_ghim/gui/tests.rs` và re-export tạm trong `tach_van_ban/gui.rs` không cần sửa.

`chung/kho.rs` 1206 → **880** + `kho/tests.rs` 325. `chung/license.rs` 980 → **596** + `license/tests.rs` 383.
- Không chia thêm phần mã chính. Kho: mã hoá `BanTach`, đọc/ghi bản ghi và chỉ mục cùng dùng hằng loại bản ghi và các trường riêng của `Kho`, nên tách phải đổi tầm nhìn. License: `SoLuot`, `Chung` và `KiemTra` gọi lẫn trường riêng của nhau. Không có ranh giới sạch nếu không sửa thân hàm hoặc tầm nhìn; sau khi tách test thì cả hai đã dưới 1200 dòng.

Không file nào trong cây còn > 1200 dòng (lớn nhất: `chung/cau_hinh.rs` 905, `chung/kho.rs` 880, `chung/pdf/dem.rs` 827).

## Vi phạm quy tắc phụ thuộc (chưa sửa: mỗi cách sửa đều chạm file ngoài cây)

Quy tắc: `chung`/`giao_dien` không được phụ thuộc `chuc_nang`/`app`.

1. **`chung` → `tach_van_ban::loi::nhan`**: `nfc` (duong_dan.rs:23, du_lieu_an.rs:61, kho.rs:174), `chuan_duong_dan` (moc_sua.rs:59), `Nhan`, `Xoay` (kho.rs:19, dùng trong `BanTach`/`chu_ky_tach`/`ma_nhan`), `BangNhan` (moc_sua.rs:99), module `nhan` (phien_lam_viec.rs:26, tests.rs:4).
   - Sửa: chuyển `nfc` + `chuan_duong_dan` (2 hàm thuần, 8 dòng) sang `chung/duong_dan.rs`. Chuyển 2 kiểu dữ liệu `Nhan` + `Xoay` (cùng các derive/impl của chúng) sang file mới `chung/nhan_trang.rs` (hoặc vào `chung/kho.rs`). `tach_van_ban/loi/nhan.rs` giữ `pub use crate::chung::{duong_dan::{nfc, chuan_duong_dan}, nhan_trang::{Nhan, Xoay}};` để nơi gọi khỏi phải đổi. Sửa ở P2 (nhan.rs) và P5 (thêm vào chung).
   - `moc_sua::chu_ky_tu_nhan(&BangNhan)` **không có nơi gọi nào** (module mang `allow(dead_code)`): xoá đi, hoặc chuyển sang `tach_van_ban::loi::nhan`. Tôi chưa xoá vì cần lead quyết định.
2. **`chung/pdf/cache_trang.rs` → kiểu phân tích của Tách**: `ChiSoTrang`, `MaDoc`, `ThongTinTrang`, `PhanBoHuong`, `KetQuaTrang` (dòng 8–12). `chung/kho.rs` phụ thuộc gián tiếp qua `cache_trang` (bản ghi `PHAN_TICH`).
   - Sửa: chuyển 5 struct dữ liệu này (định nghĩa + derive, không kèm hàm phân tích) sang `chung/pdf/ket_qua_trang.rs`. Các module Tách giữ `pub use` tên cũ. Bố cục serde/bincode không đổi vì chỉ đổi đường dẫn module. Sửa ở P2 + P5.
3. **`chung/cau_hinh.rs` → các chức năng**: `boc_tach::loi::mo_hinh::{NhaCungCap, KetNoi, DIA_CHI_VERTEX}`, `boc_tach::loi::anh::CauHinhAnh`, `tach_van_ban::loi::tach::{MAU_TEN_MAC_DINH, kiem_mau_ten}`, `tach_van_ban::loi::phan_tich::CauHinhPhanTich`, `muc_luc::loi::{ten_file::MAU_MAC_DINH, RangBuoc, Nguon}` (2 cái cuối chỉ có trong test).
   - Sửa: chuyển các hàm đổi kiểu `CauHinhBocTach::{anh, ket_noi}` và `CauHinh::cau_hinh_phan_tich` sang chức năng tương ứng (`impl From<&CauHinhBocTach> for CauHinhAnh` trong boc_tach…). Hằng mặc định (`MAU_TEN_MAC_DINH`, `MAU_MAC_DINH`) và enum lưu trữ `NhaCungCap` chuyển vào `chung::cau_hinh`, chức năng `pub use` lại. `kiem_mau_ten` là hàm thuần, có thể chuyển cùng. Phải đổi chỗ gọi ở P2/P3/P4: nên làm ở đợt sau.
4. **`chung/tram.rs` → `muc_luc::loi::sinh::TongKet` (186), `tach_van_ban::loi::thong_ke_nguong::{ThongKeNguong, *}` (252–253)**.
   - Sửa: chuyển `so_lieu_muc_luc` và `so_lieu_tach` sang chức năng của chúng (chỉ dựng `serde_json::Value`). Hoặc cho hai hàm này nhận tham số kiểu thô.
5. **`chung/phien_lam_viec*` → cả 3 chức năng**: `boc_tach::loi::{loai_tai_lieu, luu::BanGhi}`, `tach_van_ban::loi::{phien::duyet_pdf_theo_cay, dung_luong::doc_thong_tin_file, nhan}`, `xoa_ghim::loi::kho`.
   - Module này gom phiên của mọi chức năng, tức là việc điều phối, nên thuộc tầng `app`. Sửa: chuyển `chung/phien_lam_viec.rs` + `phien_lam_viec/` sang `app/phien_lam_viec/` (cạnh `app/phien.rs`, phần giao diện của nó), chỉ đổi đường dẫn. Riêng `duyet_pdf_theo_cay` là hàm duyệt cây thuần, nên chuyển sang `chung/duyet_thu_muc.rs`. Sửa ở P1 + P5.
6. **Chỉ trong test**: `chung/pdf/cat.rs:131` gọi `tach_van_ban::loi::thu_muc_mau()`. `chung/kho/tests.rs` và `phien_lam_viec/tests.rs` gọi `tach_van_ban::loi::phien::phan_tich_thu_muc`.
   - Sửa: chuyển `thu_muc_mau` (hàm lấy thư mục mẫu từ biến môi trường) sang `chung/thu_nghiem.rs`. Hai test dùng `phan_tich_thu_muc` là test tích hợp, nên chuyển sang test của Tách hoặc chấp nhận vì chỉ có trong test.
7. **`giao_dien::chu_de::cai_giao_dien` → Xóa ghim / Cấu hình**: `xoa_ghim::gui::{HO_FONT_XG, HO_FONT_XG_DAM}` (95–96), `xoa_ghim::gui::dang_ky_bieu_tuong` (107), `cau_hinh::gui::bieu_tuong::dang_ky` (108).
   - Font: `HO_FONT_XG`/`_DAM` chỉ là tên họ font (`"xoa_ghim"`…). Chuyển 2 hằng này vào `giao_dien::chu_de`, `xoa_ghim/gui/widget.rs` `pub use` lại; phần nạp Segoe UI là dữ liệu font chung nên để nguyên. Sửa ở P3 + P5.
   - Biểu tượng: `cai_giao_dien` có ~52 nơi gọi (27 ở app/mod.rs, 12 ở xoa_ghim/gui/tests.rs…), nên không nên rút 2 lệnh đăng ký ra ngoài từng nơi gọi. Cách nhỏ nhất: chuyển `cai_giao_dien` (bản đầy đủ) sang `app` (`app::cai_giao_dien` gọi `giao_dien::chu_de::cai_chung` rồi đăng ký biểu tượng Xóa ghim và Cấu hình). Nhưng test của chức năng lúc đó lại gọi `app` (vi phạm chỉ trong test). Cách thay thế: mỗi chức năng tự đăng ký biểu tượng lúc vẽ màn lần đầu, việc này lặp lại vô hại vì `include_bytes`/SVG theo URI. Cần lead chọn.
8. **`giao_dien` → `app::tro_giup`**: `khung_hop.rs:205` gọi `ve_doan`; `hop_license.rs:79,119` dùng `WEBSITE`.
   - Sửa: chuyển `ve_doan` + `tach_doan` + `KieuDoan` (hàm vẽ đoạn có `*đậm*`/phím/mã, chỉ phụ thuộc `chu_de`) và `const WEBSITE` sang `giao_dien` (vd `giao_dien/doan_chu.rs`, `WEBSITE` vào `hop_license.rs` hoặc `chu_de`). `tro_giup` `use` lại. Hiện `ve_doan` còn dùng bí danh `crate::gui::HO_FONT_DAM`, và `app/trang_chu.rs` dùng `crate::tro_giup::WEBSITE`. Sửa ở P1 + P5.

## Clippy (`cargo clippy --release`): 0 cảnh báo trong cây (trước: 5)
- `chung/pdf/dem.rs:484` `% 100 == 0` → `.is_multiple_of(100)`
- `chung/pdf/dem.rs:530` vòng `for k in 0..8 { dem_tong[k] += kq.dem[k] }` → `iter_mut().zip(kq.dem)` (cả hai `[usize; 8]`)
- `giao_dien/dinh_dang.rs:10` `% 3 == 0` → `.is_multiple_of(3)`
- `cau_hinh/gui/du_lieu.rs::dong_don_dep` → `#[allow(clippy::too_many_arguments)]`
- `hop_cau_hinh/than_dem.rs::thuoc_kho` `needless_range_loop` → `#[allow]` kèm chú thích, vì `i` vừa chọn tay kéo (7 = ngưỡng A0) vừa chọn giá trị mặc định nên viết bằng iterator sẽ sai nghĩa
- Còn lại, chỉ hiện khi chạy `--tests` (không sửa vì ngoài phạm vi lệnh): `license/tests.rs:109,371` `cloned_ref_to_slice_refs`, `pdf/anh.rs:73` `chunks_exact_to_as_chunks`.

## Kiểm tra
- `cargo check --release --tests`: 0 lỗi, 0 cảnh báo.
- `cargo test --release` đủ bộ: **440 passed, 0 failed, 55 ignored** (đúng mốc).
- `git diff --name-only main...HEAD`: 24 file, tất cả trong `chung/`, `giao_dien/`, `chuc_nang/cau_hinh/`.

## Cần làm ngoài cây
- Các mục 1–8 ở trên (cần phối hợp P1/P2/P3).
- Gợi ý cho cây khác (không bắt buộc): `app/mod.rs` và `xoa_ghim/gui/tests.rs` vẫn gọi `crate::gui_tach::hop_cau_hinh::…`, đường đúng là `crate::chuc_nang::cau_hinh::gui::hop_cau_hinh::…`. `xoa_ghim/gui/the_cau_hinh.rs` dùng `crate::gui_cau_hinh`. Re-export `tach_van_ban/gui.rs:9` có thể bỏ khi các nơi đó đã đổi.

Status: DONE_WITH_CONCERNS
Summary: Đã đổi use, chia hop_cau_hinh (1099 → 458 + 361 + 248 + 82), tách test của kho/license, cây sạch clippy; test đủ 440/0/55, diff chỉ trong cây.
Concerns/Blockers: 8 nhóm vi phạm phụ thuộc chung/giao_dien → chuc_nang/app cần sửa chéo cây (mục 1–8); mục 7 (đăng ký biểu tượng trong cai_giao_dien) cần lead chọn hướng.
