# P1 → lead: app + Đếm A4 + dòng lệnh

Nhánh `refactor/p1-app`, 4 commit:
- `d604ab5 refactor(app): trỏ use về nơi định nghĩa thật, bỏ bí danh cũ`
- `0564aa4 refactor(app): tách màn Đếm A4 ra chuc_nang/dem_a4, chia vỏ ứng dụng theo trách nhiệm`
- `0998ca7 refactor: rút chế độ dòng lệnh ra dong_lenh.rs`
- `56eb452 style(app): sửa cảnh báo clippy trong vỏ ứng dụng`

Kiểm tra: `cargo check --release` và `--tests` không lỗi, không cảnh báo · bộ test đầy đủ **440 pass / 0 fail / 55 ignored** (đúng mốc) · clippy không còn cảnh báo nào trong các file thuộc cây P1 · `git diff --name-only main...HEAD` chỉ có file thuộc cây P1.

## File (số dòng)
| File | Dòng | Nội dung |
|---|---|---|
| app/mod.rs | 565 | UngDungChinh, Man, chay, Default, phiên/gần đây/chuyển màn, eframe::App, sau_cau_hinh, khối re-export tạm |
| app/dai_tieu_de.rs (mới) | 30 | TIEU_DE_RIENG, CAO_DAI_TIEU_DE, dai_tieu_de |
| app/wgpu.rs (mới) | 21 | backend_wgpu, cau_hinh_wgpu |
| app/viec_nen.rs (mới) | 123 | ViecDangChay, viec_dang_chay, dang_chay, hop_hoi_dong_chay, hop_hoi_dong |
| app/menu.rs (mới) | 210 | thanh_menu, mo_cau_hinh, menu_tep_tin |
| app/tests.rs (mới) | 449 | test vỏ + hàm hỗ trợ (harness_chinh, boc_tach_thu, cho_boc_tach, BT_DAU/BT_CUOI) |
| app/tests/boc_tach.rs (mới) | 333 | test Bóc tách trong cửa sổ chính |
| app/tests/chup.rs (mới) | 616 | test chụp màn (ignored) |
| chuc_nang/dem_a4.rs (mới) | 3 | `pub(crate) mod gui;` |
| chuc_nang/dem_a4/gui.rs (mới) | 176 | hằng, DongBang/ThongKe/DangDem/DaXong/ThongBaoXong/LocKySo/BoLoc, UngDung + Default |
| dem_a4/gui/trang_thai.rs | 93 | xoa_ket_qua, muc_gan_day, them_dong, quy_a4_hien_tai |
| dem_a4/gui/chay.rs | 150 | chon_thu_muc, nhan_so_pdf, bat_dau_dem, nhan_su_kien, luu_va_thong_bao |
| dem_a4/gui/loc.rs | 115 | lien_ket, dong_hien, bam_loc, thanh_tab_loc |
| dem_a4/gui/bang.rs | 258 | CanLe, LE_O, CAO_*, tron_pixel, COT_BANG, o_bang, bang_ket_qua |
| dem_a4/gui/ve.rs | 317 | nut_copy, hang_thu_muc, dong_tom_tat, tiến độ, popup_xong, eframe::App, ve |
| dem_a4/gui/tests.rs | 190 | test màn Đếm (cả `chup_giao_dien`) |
| dong_lenh.rs (mới) | 308 | `pub(crate) fn chay(&str) -> i32`, bat_dau_luot, chay_dong_lenh, chay_tach + test CLI |
| main.rs | 79 | `mod dong_lenh;`; nhánh CLI = `std::process::exit(dong_lenh::chay(&thu_muc))` |

Không file nào quá 800 dòng.

## Thay đổi hành vi
Không có. Có 2 chỗ viết lại tương đương:
- `UngDung { quy_tac, ..Default::default() }` → `let mut dem = UngDung::default(); dem.quy_tac = …`. Lý do: các field riêng của UngDung không dựng được kiểu struct literal từ `app`.
- Sửa theo clippy: `UngDungChinh { tieu_de_rieng: TIEU_DE_RIENG, ..Default::default() }`; `gan_day.rs` dùng `.is_multiple_of(3)`.

Mã thoát và thứ tự của CLI giữ nguyên: AttachConsole → license → chạy → chờ `moc` 20 s → exit.

## Tầm nhìn đã đổi
- `dem_a4::gui`:
  - `pub(crate)`: `TIEU_DE`, `UngDung`, `DangDem`, `ThongBaoXong`; các field `thu_muc, dang_dem, quy_tac, thong_bao, license, hop_license, so_pdf`; các method `muc_gan_day, chon_thu_muc, bat_dau_dem, quy_a4_hien_tai, ve`; `tests` + `tests::app_mau` (test của app dùng).
  - `pub(super)` (dùng giữa các file con): các method và hàm còn lại.
- `app`: `pub(super)` cho ViecDangChay và các field của nó, cho các method trong file con, cho `TIEU_DE_RIENG`, `backend_wgpu`, `cau_hinh_wgpu`.

## Re-export tạm còn lại (để lead gỡ ở bước cuối)
- `app/mod.rs`: khối `pub(crate) use crate::giao_dien::{chon_thu_muc::mo_bang_he_dieu_hanh, chu_de::{…}, dinh_dang::{…}, widget::{…}}`, giữ nguyên để `crate::gui::X` vẫn chạy cho các cây khác. Đã bỏ `NEN_XEN_KE` khỏi khối vì không cây nào dùng `crate::gui::NEN_XEN_KE` nữa (nếu giữ thì báo unused). Vỏ app cũng đang dùng tên trần qua khối này (NEN, DO, XANH_LA, cai_giao_dien, …). Khi gỡ khối cần thêm `use crate::giao_dien::chu_de::{…}` riêng cho `app/mod.rs`; tests.rs và chup.rs đang lấy qua `use super::*`, compiler sẽ chỉ ra tên nào còn thiếu.
- Không còn item nào của màn Đếm cần re-export: cây khác không dùng `crate::gui::` cho item riêng của màn Đếm.

## Cần lead làm (ngoài cây P1)
1. Nhánh GUI của `main.rs` (`None =>`) vẫn dùng bí danh `tach_vb::kho`, `xoa_ghim::kho`, `gui::chay`. Theo phạm vi giao, P1 không sửa nhánh này. Khi gỡ khối bí danh, thay bằng `chung::kho`, `chuc_nang::xoa_ghim::loi::kho`, `app::chay`.
2. Code của P1 đang trỏ thẳng vào các đường dẫn dưới đây của cây khác. Nếu P2/P4 chuyển item mà không re-export từ chỗ cũ thì phải sửa lúc gộp:
   - `chuc_nang::tach_van_ban::gui::{ManTach, Tab, bang_trang::Loc, phong_to::PhongTo}`
   - `chuc_nang::tach_van_ban::loi::{nhan, tach, phien, phan_tich, chuyen_kho, thu_muc_mau}`
   - `chuc_nang::muc_luc::gui::{ManMucLuc, TIEU_DE, Tab, chon_file_nen, ten_mau, tests::{man_thu, docx_khong_bang}}`
   - `chuc_nang::boc_tach::gui::{ManBocTach, TIEU_DE, Tab, Hop, cau_hinh::Muc, ket_qua::TrangThai}`
   - `chuc_nang::boc_tach::loi::{excel, khoa_cache, loai_tai_lieu, luu, mo_hinh::{NhaCungCap, tests::may_chu_gia}}`
   - `chuc_nang::cau_hinh::gui::{hop_cau_hinh, du_lieu, khung}`
3. Trong `dong_lenh.rs` có bí danh cục bộ `use crate::chuc_nang::tach_van_ban::loi as loi_tach;`. Đây không phải bí danh `crate::tach_vb` cũ, nên lệnh grep tìm đường dẫn cũ sẽ không bắt nhầm.

Status: DONE
Summary: Đã chia `app/mod.rs` thành vỏ app (mod, dai_tieu_de, wgpu, viec_nen, menu, tests) và màn Đếm A4 (`chuc_nang/dem_a4/gui/*`), rút CLI ra `dong_lenh.rs`, trỏ mọi `use` trong cây về nơi định nghĩa thật. check/clippy sạch, test 440/0/55.
Concerns/Blockers: Lúc gộp có thể vỡ đường dẫn nếu P2/P4 chuyển các item kể ở mục "Cần lead làm" (2). Nhánh GUI của `main.rs` vẫn dùng bí danh cũ.
