# Agent G → lead: phase 2 (rút giao diện dùng chung)

Commit `e1ff30b` trên `refactor/giao-dien`. `cargo check --release --tests` và `cargo check --release`: 0 lỗi, 0 cảnh báo.
Toàn bộ test: **440 passed / 0 failed / 55 ignored**. Mốc cũ là 439; thêm 1 vì test `gio_phut_giay_theo_mau` đã tách làm 2, xem bên dưới.
Lần chạy đầu có 1 test hỏng chập chờn: `app::tests::trang_chu_mo_mac_dinh_va_logo_goc_ve_trang_chu`, lúc máy đang bận biên dịch song song. Chạy riêng test đó thì qua, chạy lại cả bộ 2 lần đều xanh.

## File mới / chuyển
- `giao_dien/chu_de.rs`: các hằng màu NEN, VIEN, VIEN_NHAT, NUT, NUT_HOVER, CHU, CHU_PHU, XANH_LA, DO, CHU_MO, XAM_TIEN_DO, XANH_COBALT, NEN_TIEU_DE, NEN_TAB, NEN_TAB_CHON, VIEN_TAB_CHON, NEN_XEN_KE; HO_FONT_DAM/TRANG/TRANG_DAM; `ChuDam` + impl; `cai_giao_dien`.
  - `DO_SAM` giữ lại ở `app/mod.rs` (chỉ màn Đếm A4 dùng, vẫn private).
- `giao_dien/widget.rs`: RONG_NUT (chuyển theo `nut`/`nut_mau` vì 2 hàm này dùng nó), LE_O_CO_NUT_XOA, nut_xoa_trong_o, nut_xoa_tai, nut, nut_mau, chu_dong.
- `giao_dien/dinh_dang.rs`: so_nguyen, so_thuc, thoi_gian_phut_giay, gio_phut_giay. Hai hàm thời gian cho kết quả khác nhau ("1 phút, 5,4 giây" và "00:01:05") nên không gộp.
  - Test cũ `gio_phut_giay_theo_mau` trộn assert của `phan_tram_nac`/`co_vua_khung`. Phần gio_phut_giay chuyển sang `giao_dien::dinh_dang::tests::gio_phut_giay_theo_mau`; phần còn lại ở tach_van_ban/gui.rs đổi tên thành `nac_anh_theo_mau`. Không bỏ assert nào.
- `giao_dien/chon_thu_muc.rs`: mo_bang_he_dieu_hanh, chon_thu_muc_nen.
- `git mv`: `bieu_tuong.rs`, `khung_hop.rs` → `giao_dien/`; `hop_cau_hinh.rs`, `thanh_nguong.rs`, `thuoc_kho.rs` → `chuc_nang/cau_hinh/gui/` (đã khai báo `pub mod` trong `cau_hinh/gui.rs`).

## Re-export tạm còn để lại (đợt 3 gỡ)
- `src/app/mod.rs` (khối ngay sau `SO_COT`):
  - `giao_dien::chon_thu_muc::mo_bang_he_dieu_hanh`
  - `giao_dien::chu_de::{cai_giao_dien, ChuDam, CHU, CHU_MO, CHU_PHU, DO, HO_FONT_DAM, HO_FONT_TRANG, HO_FONT_TRANG_DAM, NEN, NEN_TAB, NEN_TAB_CHON, NEN_TIEU_DE, NEN_XEN_KE, NUT_HOVER, VIEN, VIEN_NHAT, VIEN_TAB_CHON, XAM_TIEN_DO, XANH_COBALT, XANH_LA}`
  - `giao_dien::dinh_dang::{so_nguyen, so_thuc, thoi_gian_phut_giay}`
  - `giao_dien::widget::{nut, nut_mau, nut_xoa_trong_o, LE_O_CO_NUT_XOA, RONG_NUT}`
  - `nut_xoa_tai` và `NUT` không re-export vì không ai gọi qua `crate::gui`. `NEN_XEN_KE` vẫn re-export vì app/mod.rs còn dùng.
- `src/chuc_nang/tach_van_ban/gui.rs`:
  - `pub(crate) use crate::giao_dien::bieu_tuong;`
  - `pub(crate) use crate::giao_dien::khung_hop;`
  - `pub(crate) use crate::chuc_nang::cau_hinh::gui::hop_cau_hinh;`
  - `pub(crate) use crate::giao_dien::chon_thu_muc::chon_thu_muc_nen;`
  - `pub(crate) use crate::giao_dien::dinh_dang::gio_phut_giay;`
  - `pub(crate) use crate::giao_dien::widget::chu_dong;`
  - `thanh_nguong`, `thuoc_kho` không re-export vì ngoài hop_cau_hinh không ai dùng; để lại thì sinh cảnh báo unused.
- Re-export `app/mod.rs` chưa gỡ được vì những file mình không sở hữu còn gọi `crate::gui::{màu, nut…}`; dùng nhiều nhất ở `chuc_nang/*/gui/**`, `app/*.rs`, `chuc_nang/cau_hinh/gui.rs`.

## thiet_ke.rs (Xóa ghim)
- Gộp: `NEN_DONG_CHON` (#DCEBFA) = `chu_de::NEN_TAB_CHON`, thay bằng `pub(crate) use crate::giao_dien::chu_de::NEN_TAB_CHON as NEN_DONG_CHON;`.
- Giữ nguyên các hằng còn lại vì giá trị đều khác chu_de. Ví dụ CHU 1F2328 ≠ 1A1A1A, VIEN C9CCD1 ≠ ADADAD, CHU_PHU 6B7280 ≠ 606060.

## Đổi visibility / thuộc tính
- `NUT`: private → `pub(crate)` (trong chu_de, cai_giao_dien dùng).
- Không đổi visibility nào khác; `chu_dong` vốn đã là `pub(crate)`.
- `giao_dien/bieu_tuong.rs::muc_menu` thêm `#[allow(dead_code)]`. Hàm này vốn không ai dùng; trước đây cảnh báo bị che bởi `#[allow(dead_code)]` trên mod `gui` ở `chuc_nang/tach_van_ban.rs`, ra khỏi đó thì cảnh báo hiện lên. Đợt sau nên cân nhắc xoá hàm.

## Đường dẫn đã sửa trong file mình sở hữu
- Trong file đã chuyển và `giao_dien/hop_license.rs`: `crate::gui::X` → `crate::giao_dien::chu_de::X`.
- `hop_cau_hinh.rs`:
  - `super::bieu_tuong` → `crate::giao_dien::bieu_tuong`. Bắt buộc, vì `cau_hinh::gui` có `bieu_tuong` riêng.
  - `super::khung_hop` → `crate::giao_dien::khung_hop`.
  - `crate::gui_cau_hinh::…` → `super::…`; riêng trong `mod tests` dùng `crate::chuc_nang::cau_hinh::gui::…`.
- `cai_giao_dien` trỏ thẳng đường dẫn mới: `crate::giao_dien::bieu_tuong`, `crate::chuc_nang::xoa_ghim::gui::…`, `crate::chuc_nang::cau_hinh::gui::bieu_tuong`.
- Các bí danh khác (`crate::tach_vb`, `crate::dem_pdf`, `crate::gui_boc_tach`…) trong file đã chuyển giữ nguyên.

## Cần xử lý ngoài phạm vi sở hữu / lưu ý kiến trúc
- `giao_dien` vẫn phụ thuộc ngược lên tầng trên, trái quy tắc `app → chuc_nang → giao_dien → chung`. Cần quyết định ở đợt sau:
  - `chu_de::cai_giao_dien` gọi `chuc_nang::xoa_ghim::gui::{HO_FONT_XG, HO_FONT_XG_DAM, dang_ky_bieu_tuong}` và `chuc_nang::cau_hinh::gui::bieu_tuong::dang_ky`. Có thể đưa họ font XG + đăng ký biểu tượng xuống giao_dien, hoặc để app gọi đăng ký.
  - `giao_dien/khung_hop.rs` gọi `crate::tro_giup::ve_doan` (thuộc app).
- Test `app::tests::{so_nguyen…}` (kiểm so_nguyen/so_thuc/thoi_gian_phut_giay) vẫn nằm ở app/mod.rs, chạy qua re-export; có thể chuyển sang `dinh_dang.rs` khi gỡ re-export.
- Không sửa `src/main.rs`.

Status: DONE_WITH_CONCERNS
Summary: Đã rút chủ đề, widget, định dạng, chọn thư mục vào giao_dien, chuyển 5 file con và để lại re-export tạm. Check sạch, 440/0/55.
Concerns/Blockers: Số test thành 440 (tách 1 test). Test trang_chu_mo_mac_dinh… có lúc hỏng khi máy bận. giao_dien vẫn phụ thuộc ngược vào chuc_nang/app ở cai_giao_dien và khung_hop.
