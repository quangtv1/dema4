# Phase 4 — Gắn D1 vào 5 chức năng, ẩn thanh công cụ + nút ^ Xóa ghim, bỏ logo nổi

**Trạng thái: hoàn thành (đã gộp nhánh Đếm / Tách / Mục lục và nhánh Bóc tách / Xóa ghim).**

## Overview
Mỗi chức năng có `man_dau()` dựa trên **trạng thái đã chốt**, không dựa vào chữ đang gõ. Mỗi chức năng tự bọc khung làm việc của mình. App luôn gọi `ve(ui)` trên `ui` gốc, như Đếm và Xóa ghim đang làm. Trong `ve`: chạy phần nhận việc nền → rẽ nhánh **chỉ phần vẽ** (D1 hoặc khung làm việc) → phần đuôi (hộp, toast) luôn chạy. Logo nổi và cờ `id_ve_trang_chu` bỏ cùng lúc ở phase này. Ưu tiên P1 trong plan, effort 6h.

## Requirements

### Điều kiện màn đầu (trạng thái đã chốt)
Mỗi chức năng lưu cờ `dang_go: bool` = ô đường dẫn của màn làm việc đang có focus (gán `r.has_focus()` ngay sau `TextEdit`, như `dang_go_tm` của Tách ở `tach_van_ban/gui/ve.rs:130`). Ô đang focus thì **không bao giờ** về D1. Vì vậy xoá hết chữ để dán đường dẫn mới vẫn ở màn làm việc.

| Chức năng | `man_dau()` | Ô nhập cần cờ `dang_go` |
|---|---|---|
| Đếm | `thu_muc.trim().is_empty() && !dang_go && dong.is_empty() && so_pdf.is_none() && dang_dem.is_none() && quet_pdf.is_none() && hop_license.is_none()` (trường ở `dem_a4/gui.rs:103,139,142`). Không sửa `chua_mo()`, vì `tha_vao` (`app/mod.rs:370`) đang dùng hàm đó. | `dem_a4/gui/ve.rs:43` |
| Tách | `thu_muc.trim().is_empty() && !dang_go_tm && bang.is_none() && chay.is_none() && xem_truoc.thu_muc.is_empty()` | đã có (`ve.rs:122,130`) |
| Mục lục | `file.trim().is_empty() && !dang_go && du_lieu.is_none() && doc_nen.is_none()` (trường ở `muc_luc/gui.rs:138,141,147`) | `muc_luc/gui/dau_vao.rs:114` |
| Bóc tách | `thu_muc.trim().is_empty() && !dang_go && files.is_empty() && quet.is_none() && !dang_chay()` (trường `files`, `quet` ở `boc_tach/gui.rs:74-75`) | `boc_tach/gui.rs:399` |
| Xóa ghim | `!dang_mo()` (`xoa_ghim/gui.rs:458-460`), không có ô gõ ở màn đầu | — |

Nút × "Xoá đường dẫn" trong ô (vd Bóc tách `gui.rs:400-402` gọi `chon_thu_muc("")`) là thao tác đóng đầu vào có chủ ý. Về D1 sau đó là đúng.

### Mở đầu vào: một hàm cho kéo thả, dán, nút D1
Mỗi chức năng có `pub(crate) fn mo_duong_dan(&mut self, p: PathBuf, ctx) -> bool`. Hàm này nhận đúng loại, trả `false` nếu sai loại. Thân hàm chuyển từ `UngDungChinh::tha_vao` (`app/mod.rs:365-377`); với Xóa ghim là `ManXoaGhim::tha_vao` (`gui.rs:925-932`).
- Đếm: thư mục → `chon_thu_muc`.
- Tách: thư mục → `thu_muc = p` (như hiện nay).
- Mục lục: file `DUOI_BIEN_MUC` → `chon_file_du_lieu`.
- Bóc tách: thư mục → `chon_thu_muc`.
- Xóa ghim: thư mục → `mo_thu_muc`; PDF → `mo_pdf`.

`UngDungChinh::tha_vao` gọi `mo_duong_dan` của màn đang mở (hành vi không đổi: vẫn chỉ khi chưa có đầu vào). D1 trả `BamManDau::Dan(PathBuf)` (phase 2) → chức năng gọi `mo_duong_dan`.

Nút D1 → hàm sẵn có:
- Đếm MoThuMuc → **đổi sang `chon_thu_muc_nen`** (luồng nền, như 3 chức năng kia; tránh đứng giao diện Windows của `rfd` đồng bộ ở `bang.rs:95`). Đếm thêm trường `chon_tm: Option<Receiver<..>>`, nhận ở đầu `ve`.
- Tách MoThuMuc → `chon_tm = Some(chon_thu_muc_nen(..))` nếu `chon_tm.is_none()`.
- Mục lục MoFile → `chon_file = Some(chon_file_nen(.., "Chọn file biên mục", DUOI_BIEN_MUC))`.
- Bóc tách MoThuMuc → `chon_tm = Some(chon_thu_muc_nen(..))`.
- Xóa ghim MoThuMuc → `chon_thu_muc()`; MoFile → `chon_file_pdf()` (`gui.rs:658-669`).

### Cấu trúc `ve` của mỗi chức năng
`[nhận việc nền, như cũ] → if self.man_dau() { man_dau::ve(ui, &MAN_DAU_X) → xử lý } else { [khung làm việc] } → [đuôi: hộp / toast, như cũ]`

| Chức năng | Nhận việc nền (giữ trước nhánh) | Khung làm việc (vào nhánh `else`) | Đuôi (luôn chạy) |
|---|---|---|---|
| Đếm | `ve.rs:287-303` (+ nhận `chon_tm` mới) | `ve.rs:305-312` (2 panel) | `popup_xong` `ve.rs:314` |
| Tách | `ve.rs:25-54` (gồm `cap_nhat_xem_truoc` → nhận `chon_tm` ở `du_lieu.rs:252`) | `ve.rs:56-93` + `CentralPanel` lề trái/phải 12, trên 8, nền `NEN`, **chuyển từ `app/mod.rs:499` vào**; tách thành `fn ve_lam_viec` (chuyển nguyên đoạn code, không đổi logic) | `ve.rs:94-103` (`ve_bao_noi`, `hop_phan_tich_lai`, `hop_tach`) |
| Mục lục | `gui.rs:568-569` (`nhan_nen`, nhận `chon_file` ở 486-494) | `gui.rs:570-626` + `CentralPanel` lề chuyển từ `app/mod.rs:506` | `gui.rs:627-631` (`bam_sinh`, `cac_hop`) |
| Bóc tách | `gui.rs:296-304` (`nhan_nen` nhận `chon_tm` ở 261) | `gui.rs:305-322` + `CentralPanel` lề chuyển từ `app/mod.rs:515` | `gui.rs:323-341` (`yeu_cau_chay`, `cac_hop`, hộp license) |
| Xóa ghim | `gui.rs:841-864` (hộp, ghi trễ) | `danh_sach`, `xg_duoi`, `thanh_tren` / `thanh_mini` + `khung_trang` (`gui.rs:869-883`) | toast + `request_repaint` (`gui.rs:884-900`), trả `cfg_doi` |

Vì vậy, khi một khung hình nhận kết quả hộp chọn rồi đổi trạng thái, khung đó vẽ đúng lớp ngay: không còn chuyện app quyết định trước khi `ve` nhận việc nền.

### Bàn phím ở D1 Xóa ghim
`phim()` (`gui.rs:866`) nuốt Tab và bỏ focus (`gui.rs:971`, `1016-1023`). Ở D1 (`!dang_mo()`) **không gọi `phim()`**. Gọi `fn phim_man_dau(ctx)` mới, chỉ xử lý Ctrl+O, Ctrl+Shift+O và F1. Đọc phím bằng đúng các biến `mo_file`, `mo_tm`, `f1` như `phim` (`gui.rs:969`, `1096-1104`). Tab, Shift+Tab, Enter, Space để egui xử lý. `tha_vao` vẫn chạy.

### Xóa ghim: ẩn nút ^ trên thanh menu
`app/menu.rs:232-236`: điều kiện thành `self.man == Man::XoaGhim && self.xoa_ghim.dang_mo()`. `an_cong_cu` giữ nguyên.

### Thay giới thiệu cũ trong màn làm việc bằng dòng nhắc (không để trống)
- Đếm `bang.rs:90-99`: nhánh `nhac == None` (thư mục gõ sai / không đọc được, `chay.rs:16-22` → `so_pdf = None`) → "Không đọc được thư mục — kiểm tra đường dẫn hoặc bấm Chọn". Dùng cùng kiểu chữ `CHU_PHU` căn giữa như các `nhac` khác.
- Tách `luoi.rs:31-35`: khi `xem_truoc.thu_muc` rỗng → "Chưa đọc được thư mục — kiểm tra đường dẫn hoặc bấm Chọn". Chỉ sửa giao diện.

### Dọn `gioi_thieu.rs` + cờ logo (cùng phase, vì bỏ cả hai cùng lúc)
- Xoá `logo_goc`, `id_ve_trang_chu` (`gioi_thieu.rs:329-348`) **và** khối đọc cờ ở `app/mod.rs:542-545`. Từ phase này, chỉ còn đường về Trang chủ qua thanh đáy (`chan_trang::lay_viec`, đã nối ở phase 2).
- `ve_trang_thai` (169-180) bỏ khối Gần đây và `chuc_nang_cua` (182-192).
- Xoá hằng `DEM`, `TACH`, `XOA_GHIM`, trường `kho` + dãy A0–A7 (246-258). Giữ `MUC_LUC`, `BOC_TACH` (trạng thái trung gian, quyết định 9). `KY` / `CHUAN_TEN` / `AIP` xoá ở phase 5.
- Xóa ghim: xoá `khung_trang.rs:229-233` + `man_trong` (845-858).

### App (`app/mod.rs:473-534`)
Mọi màn gọi `ve` trên `ui` gốc, bỏ `CentralPanel` lề ở 499 / 506 / 515 (đã chuyển vào chức năng). Các cờ sau đó (`cfg_doi`, `mo_cau_hinh`, `ve_trang_chu`, `mo_o_tach`) xử lý như cũ.

## Related code files
Sửa:
- `dema4_rs/src/chuc_nang/dem_a4/gui/ve.rs`, `dem_a4/gui.rs` (cờ `dang_go`, `chon_tm`, `man_dau`, `mo_duong_dan`), `dem_a4/gui/bang.rs:90-99`.
- `dema4_rs/src/chuc_nang/tach_van_ban/gui/ve.rs` (rẽ nhánh, `ve_lam_viec`, bọc panel), `tach_van_ban/gui.rs` (`man_dau`, `mo_duong_dan`), `tach_van_ban/gui/luoi.rs:31-35`.
- `dema4_rs/src/chuc_nang/muc_luc/gui.rs`, `muc_luc/gui/dau_vao.rs:114` (cờ `dang_go`).
- `dema4_rs/src/chuc_nang/boc_tach/gui.rs` (`dang_go` ở ~399, `man_dau`, `mo_duong_dan`, bọc panel).
- `dema4_rs/src/chuc_nang/xoa_ghim/gui.rs` (rẽ nhánh, `phim_man_dau`, `tha_vao` → `mo_duong_dan`), `xoa_ghim/gui/khung_trang.rs`.
- `dema4_rs/src/giao_dien/gioi_thieu.rs`.
- `dema4_rs/src/app/mod.rs` (365-377, 473-534, 542-545), `dema4_rs/src/app/menu.rs:232-236`.

## Implementation steps
1. Viết / sửa test trước (mục Tests). Chạy, thấy đỏ.
2. Theo thứ tự Xóa ghim → Đếm → Mục lục → Bóc tách → Tách: thêm `dang_go`, `man_dau()`, `mo_duong_dan`; tách `ve` thành nhận nền / nhánh vẽ / đuôi; chuyển `CentralPanel` lề từ app vào. Xong mỗi chức năng thì build và chạy test của chức năng đó.
3. Sửa `app/mod.rs` (`tha_vao` dùng `mo_duong_dan`, bỏ bọc panel, bỏ cờ logo), `menu.rs` (^), dọn `gioi_thieu.rs`.
4. Chạy bộ test Tách như CI. Bắt buộc xanh trước khi sang phase 5.

## Tests (test đỏ ở phase này phải sửa ở phase này)
Sửa test sẵn có:
- `app/tests.rs` `menu_chuc_nang_doi_man_va_f1_mo_huong_dan` (196-238): Tách assert `"Thư mục hồ sơ PDF:"` (~209), Mục lục assert `"File biên mục:"` (~220) → đổi sang assert D1: `get_by_role_and_label(Role::Label, "Đầu vào:")`, "Cách làm", và `query_by_label("Thư mục hồ sơ PDF:").is_none()`. Bấm mục menu bằng `get_by_role_and_label(Role::MenuItem, …)` (tránh trùng nhãn "Trang chủ" với thanh đáy).
- `app/tests.rs` `chon_thu_muc_tach_bo_gioi_thieu` (171-194): bước "Duyệt nhãn" trong Cách làm là Label (phase 2), nên `get_by_role_and_label(Role::Label, "Duyệt nhãn")`. Sau khi gán `thu_muc` → hết "Đầu vào:", có "Thư mục hồ sơ PDF:".
- `app/tests.rs` `trang_chu_mo_mac_dinh_va_logo_goc_ve_trang_chu` (394-411) → **đổi thành** `thanh_day_trang_chu_ve_trang_chu_tu_man_dau`: bấm ô "Ký số" → `Man::Ky`; bấm `get_by_role_and_label(Role::Link, "Trang chủ")` ở thanh đáy → `Man::TrangChu`.
- `xoa_ghim/gui/tests.rs` `nut_thuc_hien_hien_so_file_can_chay` (1139-1142): khi chưa mở thì `query_by_label("Thực hiện (0)").is_none()` và có "Mở thư mục" (D1).
- `xoa_ghim/gui/tests.rs` `dau_x_o_tieu_de_goc_dong_dau_vao_ve_man_dau_co_goi_y_dong` (2197-2215): giữ assert "Mở thư mục" / "Mở file PDF" (đổi sang `get_by_role_and_label(Role::Button, …)`). Thêm: không có "Crop", có "Cách làm".

Test mới:
- `man_dau_moi_chuc_nang_roi_vao_man_lam_viec_khi_co_dau_vao` (`app/tests.rs`): mỗi `Man` ∈ {Dem, Tach, MucLuc, BocTach, XoaGhim} → có "Đầu vào:" + Link "Trang chủ". Gán đầu vào thật qua `mo_duong_dan` (thư mục tạm có 1 PDF, `thu_nghiem::tao_pdf`; CSV tạm cho Mục lục) → hết "Đầu vào:".
- `xoa_het_o_duong_dan_o_man_lam_viec_khong_ve_man_dau` (**C1**): với Đếm, Tách, Mục lục, Bóc tách: mở đầu vào. Focus ô đường dẫn (`get_by_label(<nhãn ô>).focus()`), gửi Ctrl+A + Backspace, `run_steps(3)` → vẫn còn ô (`"Thư mục hồ sơ PDF:"` / `"File biên mục:"` / ô Đếm / ô Bóc tách), không có "Đầu vào:". Gõ đường dẫn khác, Enter → mở đường dẫn mới.
- `dan_duong_dan_o_man_dau_mo_dung_loai`: `Man::Dem`, gửi `Event::Paste(<thư mục tạm>)` → mở. `Man::MucLuc`, dán đường dẫn thư mục → không mở, hiện báo sai loại. `Man::XoaGhim`, dán `"<pdf>"` có ngoặc kép → mở đúng file.
- `xoa_ghim_man_dau_tab_toi_nut_va_ctrl_o` (**H2**): `ManXoaGhim::default()` chưa mở. Nhấn Tab → widget có focus là một nút của D1 (assert `h.get_by_role_and_label(Role::Button, "Mở thư mục")` hoặc nút trước đó có focus, theo thứ tự Tab). Nhấn Tab thêm → focus đổi (không bị bỏ). F1 → `tro_giup == true`.
- `nut_thu_gon_cong_cu_xoa_ghim_an_khi_chua_mo`: `Man::XoaGhim` chưa mở → `query_by_label("Thu gọn / mở thanh công cụ").is_none()` (nhãn ở `xoa_ghim/gui.rs:909`). `mo_thu_muc(thư mục tạm có 1 PDF)` → có nút. Đóng → ẩn.
- `gan_day_o_man_dau_mo_dung_thu_muc`: thêm mục Đếm vào `gan_day`, mở `Man::Dem`, bấm dòng → `dem` mở đúng thư mục.
- Đếm / Tách: dòng nhắc "Không đọc được thư mục…" / "Chưa đọc được thư mục…" hiện khi `thu_muc` trỏ tới thư mục không có (M3).
- Test Đếm (`dem_a4/gui/tests.rs`), Tách (`tach_van_ban/gui/tests.rs`): chạy lại, sửa nếu có assert dựa vào màn giới thiệu cũ (grep hiện không thấy).

## Success criteria
- `cargo test --release` (không `--ignored`) xanh. Bộ test Tách như CI xanh.
- `git diff main -- dema4_rs/src/chuc_nang/tach_van_ban/loi` rỗng.
- Chạy app tay:
  - Mỗi chức năng có D1.
  - Chọn, kéo thả, dán, bấm dòng Gần đây đều vào màn làm việc.
  - Ở màn làm việc xoá hết ô đường dẫn vẫn ở màn làm việc.
  - Đóng thư mục Xóa ghim → D1, không có thanh công cụ, không có nút ^.
  - Tab đi được qua nút / dòng ở D1 Xóa ghim.

## Risks
- **Rẽ nhánh nhầm chỗ** → không nhận việc nền hoặc mất hộp / toast. Đã ghi bảng 3 phần cho từng chức năng; test `man_dau_moi_chuc_nang_…` và `dan_duong_dan_…` bắt được. Trung bình × cao → đã giảm.
- **Chuyển `CentralPanel` lề từ app vào Tách:** chỉ chuyển code vẽ, không đổi logic. Diff `loi/` rỗng, bộ test CI kiểm. Thấp.
- **Mục lục mất lối "chọn mẫu trước file"** ở màn đầu. Đúng luồng prototype (bước 1 file, bước 2 mẫu). Chấp nhận, ghi Hướng dẫn.
- **Màn đầu không có ô gõ đường dẫn** (theo prototype). Bù lại có dán bằng Ctrl+V (⌘V trên macOS). Màn làm việc vẫn gõ được (C1).
- **Phím tắt Xóa ghim ở D1** chỉ còn Ctrl+O / Ctrl+Shift+O / F1. Các phím khác vốn không có tác dụng khi chưa mở gì. Thấp.
- Rollback: revert commit phase này (gồm cả việc bỏ logo nổi). Phase 2 / 3 giữ được.

## Ghi chú thực hiện / lệch so với kế hoạch (Đếm, Tách, Mục lục, logo nổi)
- Xong: D1 cho Đếm / Tách / Mục lục (`man_dau()` theo trạng thái đã chốt + cờ `dang_go`, `mo_duong_dan` cho nút, kéo thả, dán; hộp / toast chạy luôn); app luôn gọi `ve(ui)` trên `ui` gốc, `CentralPanel` lề chuyển vào Tách và Mục lục; Đếm nút D1 chọn thư mục qua `chon_thu_muc_nen` (trường `chon_tm`, nhận ở đầu `ve`). Nút "Chọn" ở màn làm việc của Đếm vẫn dùng `rfd` đồng bộ như cũ (ngoài phạm vi).
- Bỏ logo nổi: xoá `logo_goc`, `id_ve_trang_chu`, khối đọc cờ ở `app/mod.rs`, hằng `RONG_LOGO`. Xoá thêm: `gioi_thieu::{DEM, TACH}`, `Bam::PhanTich`, khối Gần đây trong `ve_trang_thai`, `chuc_nang_cua`, `lich_su_mo::co_dong` (không còn ai dùng).
- Chưa xoá (để nhánh song song gộp dễ): trường `kho` + dãy A0–A7 trong `gioi_thieu` (không còn hằng nào đặt `kho: true`), hằng `XOA_GHIM`, `BOC_TACH`; `#[allow(dead_code)]` trên `mod man_dau` giữ lại vì `BOC_TACH`, `XOA_GHIM`, `DOI_TEN`, `KY_SO`, `AIP` chưa ai dùng.
- Dòng nhắc thay giới thiệu: Đếm ("Không đọc được thư mục…", cả khi ô trống đang focus); Tách: gộp vào `goi_y_phan_tich` (đường dẫn không phải thư mục thì luồng đọc không chạy, `xem_truoc.thu_muc` vẫn được đặt, nên nhánh `thu_muc` rỗng ở `luoi.rs` chỉ gặp khi đang gõ). Điều kiện: `pdf` rỗng và chưa `da_duyet`. Không đổi logic xử lý, `git diff main -- tach_van_ban/loi` rỗng.
- Mục lục: màn làm việc vẫn dùng `gioi_thieu::MUC_LUC` ở trạng thái trung gian (đã chọn file nhưng chưa đủ mẫu).
- `tha_vao` của app gọi `mo_duong_dan` (Đếm giữ điều kiện `chua_mo()`; Tách / Mục lục giữ điều kiện ô rỗng).
- Test mới (`app/tests.rs`): `man_dau_moi_chuc_nang_roi_vao_man_lam_viec_khi_co_dau_vao`, `xoa_het_o_duong_dan_o_man_lam_viec_khong_ve_man_dau`, `dan_duong_dan_o_man_dau_mo_dung_loai`, `gan_day_o_man_dau_mo_dung_thu_muc`, `duong_dan_sai_o_dem_va_tach_hien_dong_nhac` (cả 3 chức năng của nhánh này; nhánh song song thêm Bóc tách / Xóa ghim vào cùng test). Sửa: `chon_thu_muc_tach_bo_gioi_thieu`, `menu_chuc_nang_doi_man_va_f1_mo_huong_dan` (bấm mục menu bằng role MenuItem: nhãn "Đếm trang A4" trùng một Label), `trang_chu_mo_mac_dinh_va_logo_goc_ve_trang_chu` → `thanh_day_trang_chu_ve_trang_chu_tu_man_dau` (đi qua màn đầu Đếm vì màn đang phát triển Ký chưa có thanh đáy cho tới phase 5).
- Hằng `O_DUONG_DAN` và các hàm `dau_vao_tam`, `mo_dau_vao` trong `app/tests.rs` chỉ có Đếm / Tách / Mục lục; khi gộp với nhánh song song thêm Bóc tách / Xóa ghim vào đó.

## Ghi chú thực hiện / lệch so với kế hoạch (Bóc tách + Xóa ghim)
- Bóc tách: `man_dau()`, cờ `dang_go` (gán ngay sau `TextEdit`, nút × gán lại `false` và nhả focus), `mo_duong_dan`, `xu_ly_man_dau`, `ve_lam_viec`; `CentralPanel` lề chuyển từ app vào `ve`. Dòng `yeu_cau_chay` nằm ở đuôi `ve` (sau nhánh), cùng hộp / license. Thêm `dang_quet()` chỉ cho test (`#[cfg(test)]`).
- Xóa ghim: `ve` tách `ve_lam_viec` / `ve_man_dau`; phím ở màn đầu là `phim_man_dau` (Ctrl+O, Ctrl+Shift+O, F1). `man_trong` và nhánh chưa mở trong `khung_trang` bỏ; `khung_trang` giữ một đường thoát sớm khi chưa mở. `gioi_thieu::XOA_GHIM` và `Bam::MoFile` hết chỗ dùng nên xoá. `mo_duong_dan` nhận thư mục hoặc file `.pdf`; `tha_vao` gọi nó.
- Nút ^ ẩn khi `!dang_mo()` (`app/menu.rs`). Nút trên thanh menu và toàn bộ thanh công cụ vẫn nhớ trạng thái `an_cong_cu`.
- Sửa `man_dau::xu_ly_dan` (và `phim_man_dau`): dùng `text_edit_focused()` thay `egui_wants_keyboard_input()`. Cái sau đúng khi **bất kỳ** widget có focus, nên sau khi Tab tới một nút thì Ctrl+V / Ctrl+O bị chặn.
- `app/mod.rs`: nhánh `Man::BocTach` bỏ `CentralPanel`; `tha_vao` của Bóc tách gọi `mo_duong_dan` (vẫn chỉ khi `thu_muc` rỗng). `mod man_dau` vẫn mang `#[allow(dead_code)]` (nhánh kia gỡ khi nối xong Đếm / Tách / Mục lục).
- Test mới: `app/tests/man_dau_boc_tach_xoa_ghim.rs` (`man_dau_boc_tach_va_xoa_ghim_roi_vao_man_lam_viec_khi_co_dau_vao`, `xoa_het_o_duong_dan_o_man_lam_viec_boc_tach_khong_ve_man_dau`, `dan_duong_dan_o_man_dau_boc_tach_va_xoa_ghim_mo_dung_loai`, `nut_thu_gon_cong_cu_xoa_ghim_an_khi_chua_mo`); `xoa_ghim/gui/tests.rs` (`man_dau_khong_thanh_cong_cu_danh_sach_va_thanh_day_rieng`, `man_dau_tab_di_qua_cac_nut_va_f1_mo_huong_dan`, `man_dau_mo_duong_dan_nhan_thu_muc_va_pdf_tu_choi_loai_khac`). Sửa `nut_thuc_hien_hien_so_file_can_chay` và `dau_x_o_tieu_de_goc_dong_dau_vao_ve_man_dau_co_goi_y_dong`.
- Test `boc_tach_tru_1_luot_va_hoan_luot_khi_moi_file_loi` đỏ một lần trong lượt chạy cả bộ (đợi sao lưu `so_dong == 3`, phụ thuộc thời gian), chạy riêng thì xanh.
