# P3 → lead: Xóa ghim (`src/chuc_nang/xoa_ghim/**`)

Nhánh `refactor/p3-xoa-ghim`, 2 commit:
- `a7d49e7 refactor(xoa-ghim): đổi use sang đường dẫn mới`
- `9efef8f refactor(xoa-ghim): sửa gợi ý clippy`

`git diff --name-only main...HEAD` chỉ có file trong cây (21 file). Không chia file (lớn nhất: gui.rs 893 dòng).

## 1. Đổi đường dẫn
Không còn `crate::(gui|gui_tach|tach_vb|xoa_ghim|gui_xoa_ghim|gui_cau_hinh|dem_pdf|license|hop_license|logo_sao_mai|cau_hinh|tram|gan_day)::` trong cây.
- `crate::xoa_ghim::` → `crate::chuc_nang::xoa_ghim::loi::`
- `tach_vb::{anh, kho, cat_pdf, cache_trang, moc_sua, du_lieu_an}` → `chung::{pdf::anh, kho, pdf::cat, pdf::cache_trang, moc_sua, du_lieu_an}`
- `tach_vb::tach::{nam_trong, thu_muc_ra_hau_to}` → `chung::duong_dan`; `tach_vb::tach::tests::tao_pdf` → `chung::thu_nghiem::tao_pdf`
- `tach_vb::phan_tich::render_rgb` → `chung::pdf::render`; `tach_vb::phien::{so_ten_tu_nhien, duyet_pdf_theo_cay}` → `chung::duyet_thu_muc`
- `cau_hinh/dem_pdf/license/tram` → `chung::{cau_hinh, pdf::dem, license, tram}`; `hop_license/logo_sao_mai` → `giao_dien::…`
- `gui::{cai_giao_dien, CHU, CHU_PHU, DO, XAM_TIEN_DO, VIEN_NHAT}` → `giao_dien::chu_de`; `gui::{so_nguyen, thoi_gian_phut_giay}`, `gui_tach::gio_phut_giay` → `giao_dien::dinh_dang`; `gui::mo_bang_he_dieu_hanh` → `giao_dien::chon_thu_muc`; `gui_tach::khung_hop` → `giao_dien::khung_hop`

Đường dẫn mà cây khác dùng (`gui::{ManXoaGhim, TIEU_DE, TabXoaGhim, CauHinhThuMuc, HO_FONT_XG*, dang_ky_bieu_tuong}`, `loi::{kho, vung, …}`) giữ nguyên.

## 2. Phụ thuộc chéo còn lại (lead quyết định)
- `crate::chuc_nang::tach_van_ban::loi::nhan::nfc`: gui/danh_sach.rs:26,30 (lọc tên). Có thể đưa xuống `chung`.
- `crate::chuc_nang::cau_hinh::gui::{self as gc, Pham}`: gui/the_cau_hinh.rs:12.
- `crate::chuc_nang::cau_hinh::gui::hop_cau_hinh::{HopCauHinh, TabCauHinh}`: chỉ trong gui/tests.rs.
- `crate::app::gan_day::{ChucNang, MucGanDay, TinhTrang}`: gui.rs:785-786 (`muc_gan_day`), tầng chức năng phụ thuộc tầng app.

## 3. Sửa clippy (cây hiện không còn cảnh báo clippy)
- loi/xu_ly.rs: bỏ ép kiểu thừa `as i32` (`xam`); `h < 10 || h > 170` → `!(10..=170).contains(&h)` (h là i32); 3 chỗ `chunks_exact(3)/chunks_exact_mut(3)` → `as_chunks::<3>().0` / `as_chunks_mut::<3>().0.iter_mut()` (cùng bỏ phần dư); vòng `for x in 0..(r+1).min(w)` → `dong.iter().take(...)` (dong dài đúng w).
- loi/xuat.rs: 2 chỗ `chunks_exact(3)` → `as_chunks::<3>().0.iter()`.
- loi/vung.rs: `trang % 2 == 0` → `trang.is_multiple_of(2)` (u32).
- gui/widget.rs: `#[allow(clippy::too_many_arguments)]` cho `nut_bt`, `o_duong_dan`.
- gui/thanh_tren.rs:110: `#[allow(clippy::type_complexity)]` trên lệnh `let`.
- Kiểm: `cargo test --release xoa_ghim` 72 pass / 0 fail / 9 ignored (có `tests_muc_xoa`).

## 4. Kiểm tra
- `cargo test --release` đủ bộ: 440 pass, 0 fail, 55 ignored (bằng mốc).
- `cargo check --release --tests`: 0 lỗi, **1 cảnh báo ngoài cây** (xem dưới).

## 5. Cần làm ngoài cây
- `src/chuc_nang/tach_van_ban/loi/phien.rs:18`: re-export tạm `so_ten_tu_nhien` giờ thành `unused import`, vì Xóa ghim là nơi duy nhất dùng nó qua đường dẫn cũ. Bỏ `so_ten_tu_nhien` khỏi dòng `pub(crate) use` đó (P2 làm hoặc lead làm khi gỡ re-export). Tôi không sửa vì file nằm ngoài cây.

Status: DONE_WITH_CONCERNS
Summary: Đã đổi hết đường dẫn cũ trong cây Xóa ghim sang vị trí thật và sửa toàn bộ clippy trong cây; đủ bộ test 440/0/55.
Concerns/Blockers: check còn 1 cảnh báo unused import ở tach_van_ban/loi/phien.rs:18 (ngoài cây, do re-export tạm không còn ai dùng); còn 4 phụ thuộc chéo ở mục 2.
