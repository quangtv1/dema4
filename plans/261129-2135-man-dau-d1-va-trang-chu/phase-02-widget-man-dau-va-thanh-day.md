# Phase 2 — Widget màn đầu D1 + thanh đáy

**Trạng thái: completed** (xem mục Ghi chú thực hiện ở cuối)

## Overview
Hai widget dùng chung. Phase 4 mới gắn vào chức năng.
- `chan_trang`: thanh đáy.
- `man_dau`: màn đầu D1.

Phase này chỉ nối thanh đáy vào Trang chủ hiện tại và **thêm** đường xử lý việc của thanh đáy ở app. Cờ logo nổi cũ (`id_ve_trang_chu`) vẫn giữ: phase 4 bỏ logo và cờ cùng lúc. Ưu tiên P2, effort 7h.

## Requirements

### Thanh đáy (`.foot` của prototype)
- Cao 28. Viền trên `#dcdfe3`, nền `#f7f7f7`. Chữ 11,5 `#6b7280`, giá trị đậm `#1f2328`. Vạch ngăn 1×12 `#d5d8dc`.
- Trái:
  - Dấu Sao Mai 17×14 + "Trang chủ". Accesskit: `Role::Link`, nhãn "Trang chủ".
  - Tham số `dang_o: bool`. Ở Trang chủ thì nền xám nhạt, không bấm được, không đặt việc.
  - Sau đó là Website (link) và Email (mailto).
- Phải: Tên PC · MAC · IP · Phiên bản.
- **Chuyển** logic từ `TrangChu::thanh_day` (`app/trang_chu.rs:143-185`) sang đây, rồi xoá bản cũ (DRY).

### Màn đầu D1
Một hàm `ve` vẽ cả vùng: `Panel::bottom` cho thanh đáy + `CentralPanel` nền trắng, giống `TrangChu::ve` (`trang_chu.rs:104-107`).

**1. Dải đầu**
- Hết bề ngang. Nền `#f3f7fe` + chấm `#d6e2f6` cách 14 px. Viền dưới `#dce5f5`. Khối giữa rộng 1040, đệm dọc 20.
- Ô icon 60×60, bo 12. Nền 16 % / viền 28 % màu nhấn. Icon 34 px nét bản đậm. Đang phát triển: nền trắng, nét xám.
- Tên 23 px đậm, vẽ bằng painter, không có nhãn accesskit (tránh trùng nhãn menu). Đang phát triển: cạnh tên có nhãn "ĐANG PHÁT TRIỂN" (Label).
- Mô tả ≤ 2 dòng `#5b626b`.
- Bên phải: link "Hướng dẫn" (Link) với icon `menu_tro_giup` màu link.

**2. Hàng "Đầu vào:"** (Label, ngay dưới dải)
- Ô giả trông như ô nhập: cao 30, viền `#c9ccd1`, icon thư mục vàng, chữ gợi ý xám. Đây là `Role::Button`, nhãn = chữ gợi ý; bấm = nút mở thứ nhất.
- Sau ô là các nút `.btn` (`Role::Button`): cao 28, nền `#f6f7f8`, bo 3, icon thư mục vàng / tờ PDF.
  - Đếm, Tách: [Chọn thư mục].
  - Mục lục: [Mở file biên mục] (icon `bang_tinh`).
  - Bóc tách: [Chọn thư mục] [Nguồn khác ▾]. Popup có 3 mục tắt: Google Drive, Google Cloud Storage, Kho S3; rê hiện "Có ở bản sau". Giống ComboBox `bt_nguon` ở `boc_tach/gui.rs:~389-397`.
  - Xóa ghim: [Mở thư mục] [Mở file PDF].
  - Đang phát triển: ô "Chưa mở được — chức năng đang phát triển" và nút đều tắt.
- **Dòng nhắc dán** dưới hàng: "Ctrl+V để dán đường dẫn" (macOS: "⌘V để dán đường dẫn"), 11,5 px `#6b7280`.
  - Khi `!ctx.egui_wants_keyboard_input()` và trong khung hình có `Event::Paste(chu)`: gọi `duong_dan_dan(&chu, md.vao)`.
    - Hợp lệ → trả `BamManDau::Dan(PathBuf)`.
    - Không hợp lệ → dòng nhắc thành chữ cam "Không phải <loại nhận> có trên máy: <chu rút gọn>" trong 4 giây.
  - egui-winit phát `Event::Paste` cả khi không ô nào có focus (`egui-winit-0.37/src/lib.rs:1136-1140`).
  - Đang phát triển: không có dòng nhắc, không nhận dán.

**3. "Gần đây"** (cột trái ~780)
- Tiêu đề (Label) + "N mục · bấm một dòng để làm tiếp".
- Bộ lọc "Tất cả N · Thư mục n · File n" khi chức năng có cả hai loại. Nút đang chọn nền `#e8eaed`, không dùng xanh.
  - Bộ lọc nhớ ở egui memory temp, khoá theo `cn`.
  - **Khi không cần bộ lọc** (`!can_bo_loc`) **hoặc loại đang lọc có 0 mục → coi như "Tất cả"**. Tránh danh sách rỗng mà không có lối thoát (M4).
- Danh sách cuộn khi thiếu chỗ (`ScrollArea`).
- Dòng cao 42 (`Role::Button`, nhãn = tên):
  - Icon loại: thư mục vàng / tờ giấy có đuôi file. Giữ `ve_bieu_tuong` ở `lich_su_mo.rs:140-157`.
  - Tên đậm; đường dẫn đầy đủ mờ, cắt đầu "…".
  - Cột tình trạng 220; thời gian tương đối 84 căn phải.
  - × 24 hiện khi rê / focus. `Role::Button`, nhãn "Bỏ <tên> khỏi lịch sử".
- Tình trạng:
  - `tong > 0 && xong >= tong && !loi` → icon `tt_xong` + chữ, không vẽ thanh.
  - `0 < tong`, chưa xong → chữ + thanh 3 px (xanh `#3b82f6`, có lỗi thì cam).
  - Còn lại: chỉ chữ.
- **Dòng mất:**
  - Mờ 45 %. Chữ nghiêng "Không còn trên máy" ở cột tình trạng.
  - Nhãn accesskit của dòng = "<tên> — Không còn trên máy" (M8).
  - Không bấm mở được; × vẫn dùng được.
- **Trống:** khung viền đứt, icon `dong_ho` 28, "Chưa có thư mục hay file nào" + "Thư mục, file bạn mở ở <tên> sẽ hiện ở đây (tối đa 10 mục gần nhất)."
- **Đang phát triển:** thay Gần đây bằng ô ghi chú (icon `dong_ho` cam):
  - "Chức năng đang phát triển. Các bước là cách làm khi ra mắt; hiện chưa mở được thư mục."
  - Link (`Role::Link`) sang 2 chức năng đang phát triển còn lại và "Bóc tách dữ liệu".

**4. Cột phải "Cách làm"** (~230, kẻ dọc trái `#eceef1`)
- 3 bước dọc. Mỗi bước: số tròn 20, icon 14, **tên bước là `Role::Label`**, gợi ý ≤ 2 dòng. Đường nối dọc giữa các số.
- Đang phát triển: cả cột mờ 50 %.
- Khối hẹp hơn 900 → ẩn cột.
- Tên bước có thể trùng nhãn nút (Đếm: bước "Chọn thư mục" và nút "Chọn thư mục"). Test luôn dùng `get_by_role_and_label` (kittest 0.5 có sẵn).

**5. Lớp phủ kéo thả**
- Bật khi `ctx.input(|i| !i.raw.hovered_files.is_empty())` **và** chức năng nhận đầu vào (không bật ở màn đang phát triển).
- Viền đứt xanh quanh vùng giữa + chữ theo chức năng: "Thả thư mục để mở" (Đếm, Tách, Bóc tách), "Thả file Excel / CSV để mở" (Mục lục), "Thả thư mục hoặc file PDF để mở" (Xóa ghim).
- Việc mở khi thả vẫn do `tha_vao` làm (phase 4 nối qua `mo_duong_dan`).

Chữ và dữ liệu từng chức năng: chép từ `const CN` của `prototype-man-dau.html` (mô tả, bước, gợi ý) và bảng "Chữ từng chức năng" trong `ghi-chu-thiet-ke.md`.

## Related code files
**Tạo `dema4_rs/src/giao_dien/chan_trang.rs`:**
- `pub struct ThongTinMay { ten_pc, mac, ip }`.
- `pub fn dat_thong_tin(ctx, ThongTinMay)`: lưu temp data; thiếu thì để trống phần phải.
- `pub fn ve(ui, dang_o: bool)`.
- `pub enum ViecChung { VeTrangChu, HuongDan, MoChucNang(ChonChucNang) }`.
- `pub fn dat_viec(ctx, ViecChung)` và `pub fn lay_viec(ctx) -> Option<ViecChung>`: cùng kiểu `lich_su_mo::dat_du_lieu` / `lay_viec` (`lich_su_mo.rs:39-48`).

**Tạo `dema4_rs/src/giao_dien/man_dau.rs`:**
- `pub struct ManDau { ten, mo_ta, icon: &'static str, mau: MauNhan, cn: Option<gan_day::ChucNang>, vao: &'static [NutVao], nhan: NhanVao, goi_y: &'static str, buoc: [BuocDau; 3], dang_phat_trien: bool }`.
- `pub enum NutVao { ThuMuc(&'static str), FilePdf, FileBienMuc, NguonKhac }`.
- `pub struct NhanVao { thu_muc: bool, pdf: bool, bien_muc: bool }`: loại đầu vào chức năng nhận, dùng chung cho dán và lớp phủ.
- `pub struct BuocDau { icon, ten, goi_y }`.
- `pub enum BamManDau { MoThuMuc, MoFile, Dan(PathBuf) }`.
- `pub fn ve(ui: &mut egui::Ui, md: &ManDau) -> Option<BamManDau>`.
- `pub(crate) fn duong_dan_dan(chu: &str, nhan: NhanVao) -> Result<PathBuf, ()>`:
  - Lấy dòng đầu, trim.
  - Bỏ ngoặc kép / đơn bao quanh (Windows "Copy as path").
  - Kiểm tồn tại + đúng loại: thư mục → `is_dir`; PDF → `is_file` + đuôi pdf; biên mục → đuôi trong `DUOI_BIEN_MUC`.
- Hằng: `DEM`, `TACH`, `MUC_LUC`, `BOC_TACH`, `XOA_GHIM`, `DOI_TEN`, `KY_SO`, `AIP`. Ba hằng cuối dùng ở phase 5.

**Sửa:**
- `dema4_rs/src/giao_dien.rs`: khai báo 2 module.
- `dema4_rs/src/giao_dien/lich_su_mo.rs`:
  - Viết lại thành phần "Gần đây" kiểu D1 (dòng, bộ lọc, trống, dòng mất); `man_dau::ve` gọi phần này.
  - Giữ API `dat_du_lieu` / `lay_viec` / `Viec`.
- `dema4_rs/src/giao_dien/logo_sao_mai.rs`: `ve_dau(p, r)` dùng asset từ phase 1.
- `dema4_rs/src/app/trang_chu.rs`: bỏ `thanh_day`, gọi `chan_trang::ve(ui, true)`. `TrangChu` vẫn giữ `ip` để app đặt `ThongTinMay`.
- `dema4_rs/src/app/mod.rs`:
  - Mỗi khung hình (cạnh `lich_su_mo::dat_du_lieu`, dòng 472) gọi `chan_trang::dat_thong_tin`.
  - Sau khi vẽ, **thêm** xử lý `chan_trang::lay_viec` ngay trước khối `id_ve_trang_chu` (542-545). Khối đó **giữ nguyên** tới phase 4.
    - `VeTrangChu` → `chuyen_man(TrangChu)` nếu `!dang_chay()`.
    - `HuongDan` → `tro_giup = HuongDan(tab_huong_dan())`. Màn đang phát triển mở tab Đếm như F1 hiện nay (`mod.rs:154`); chấp nhận.
    - `MoChucNang` → như `chon_trang_chu`.

## Implementation steps
1. Viết test thuần trước:
   - `trang_thai_dong(&TinhTrang) -> KieuTinh { Xong, TienDo { ty_le, loi }, Chu }`.
   - `bo_cuc(rong) -> (rong_khoi, co_cot_cach_lam)`.
   - `can_bo_loc(n_tm, n_file) -> bool`.
   - `loc_hieu_luc(loc_nho, n_tm, n_file) -> Loc`: về "Tất cả" khi cần.
   - `duong_dan_dan`.
2. `chan_trang.rs`: chuyển code `thanh_day`, thêm phần Trang chủ đầu trái.
3. `lich_su_mo.rs`: viết lại theo D1.
4. `man_dau.rs`: dải đầu → Đầu vào + dòng nhắc dán → 2 cột → lớp phủ.
5. Nối thanh đáy vào Trang chủ hiện tại; thêm xử lý `lay_viec` ở app.

## Tests
**Unit (viết trước):** 5 hàm ở bước 1, đủ biên:
- Tình trạng: `tong = 0`; `xong > tong`; có lỗi.
- Bộ lọc nhớ "File" mà `n_file = 0` → "Tất cả".
- Dán:
  - `"\"C:\\a b\\x.pdf\""` → bỏ ngoặc.
  - Nhiều dòng → lấy dòng đầu.
  - Thư mục khi chỉ nhận biên mục → `Err`.
  - Đường dẫn không có → `Err`.
  - Dùng thư mục tạm thật.

**kittest** (`man_dau.rs`, harness `build_ui` như `trang_chu.rs:486-503`):
- `man_dau_co_dau_vao_nut_va_cach_lam`: với `XOA_GHIM` thấy Label "Đầu vào:", Button "Mở thư mục", Button "Mở file PDF", Label "Cách làm".
  - Bấm "Mở file PDF" → `Some(MoFile)`.
  - Bấm ô giả → `Some(MoThuMuc)`.
- `dan_duong_dan_tra_dan_hoac_bao_sai_loai`:
  - Gửi `Event::Paste(<thư mục tạm>)` với `DEM` → `Some(Dan(p))`.
  - Với `MUC_LUC` → `None` + thấy chữ "Không phải".
- `gan_day_10_dong_moi_nhat_bo_loc_va_dong_mat`: 12 mục Xóa ghim (7 thư mục, 5 file, 1 mất), đặt bằng `lich_su_mo::dat_du_lieu`.
  - Đúng 10 dòng; có "Tất cả"; bấm "File" → chỉ dòng file.
  - Dòng mất tìm được bằng nhãn "<tên> — Không còn trên máy"; bấm → không có việc; × của nó → `Viec::Xoa(i)`.
  - Nhớ "File" rồi đặt lại dữ liệu chỉ còn thư mục → vẫn đủ dòng (về "Tất cả").
- `gan_day_trong_hien_khung_huong_dan`: không có mục → "Chưa có thư mục hay file nào".
- `chan_trang_trang_chu_dat_viec_va_trang_thai_dang_o`:
  - `dang_o = false`: bấm `get_by_role_and_label(Role::Link, "Trang chủ")` → `lay_viec == Some(VeTrangChu)`.
  - `dang_o = true`: bấm không đặt việc.
- `man_dang_phat_trien_nut_tat_va_link_chuc_nang`: viết ở phase 5 (dùng `DOI_TEN`).

**App:** test sẵn có `trang_chu_mo_mac_dinh_va_logo_goc_ve_trang_chu` (`app/tests.rs:394-411`) **phải vẫn xanh**, vì cờ logo còn được đọc.

## Success criteria
- [x] Test trên xanh. Mọi test sẵn có xanh.
- [x] Trang chủ (`bam_o_tra_dung_chuc_nang`, `trang_chu.rs:515-531`) thấy link website + email ở thanh đáy mới.

## Risks
- **Nhãn trùng** (tên bước / nút "Chọn thư mục"; "Trang chủ" ở thanh đáy và trong menu): role đã chốt như trên, test dùng `get_by_role_and_label`. Trung bình × thấp.
- **Dán khi đang ở ô nhập khác** (vd hộp Cấu hình cửa sổ nhỏ): chặn bằng `egui_wants_keyboard_input()`. Thấp.
- **Clipboard trên macOS:** Finder ⌘C chép tên file, không chép đường dẫn. Hướng dẫn ghi: dùng ⌥⌘C ("Sao chép … dưới dạng tên đường dẫn"). Tiền tố `file://` không hỗ trợ (YAGNI). Thấp.
- **`hovered_files` không có** trên một số nền tảng: chỉ mất lớp phủ. Thấp.
- **Dấu Sao Mai:** dùng PNG riêng (phase 1) cho nét sắc ở 17 px. Có thể cắt UV từ texture sẵn có thay asset mới, nhưng 17 px cắt từ ảnh 300 px trông mờ, nên giữ asset riêng.
- Rollback: revert commit. Khối logo cũ còn nguyên, nên app vẫn về Trang chủ được.

## Ghi chú thực hiện / lệch so với kế hoạch
- Gỡ `allow(dead_code)` phase 1 ở `chu_de`, `gan_day`, `icon_svg`, `logo_sao_mai`. Xoá token `MD_VIEN_NHAT` chưa ai dùng (thêm lại khi cần). Module `man_dau` gắn `#[allow(dead_code)]` tạm vì chưa chức năng nào gọi; phase 4 gỡ khi nối.
- `chan_trang::ve(ui, dang_o)` tự tạo `Panel::bottom` (gọi trước panel giữa), nên Trang chủ và `man_dau::ve` chỉ gọi một dòng. Test: `chan_trang_trang_chu_dat_viec_va_trang_thai_dang_o`. Thông tin máy (tên PC, MAC, IP) app đặt mỗi khung hình; harness Trang chủ không qua app nên nửa phải thanh đáy trống ở test đó. `TrangChu::ip()` thêm mới.
- Dòng nhắc dán macOS ghi "Cmd+V" thay "⌘V": font của app không có glyph ⌘ (egui panic "No glyph"). Đừng dùng ký hiệu ⌘ ở nơi khác.
- `lich_su_mo::ve(ui, cn, ten_cn)` thêm tham số tên chức năng (câu trạng thái trống). Màn trung gian `gioi_thieu` vẫn gọi nó nhưng chỉ khi `lich_su_mo::co_dong` (giữ hành vi cũ: không có dòng thì không vẽ gì, nên khung trống không lọt vào màn đó). Phase 4 bỏ lời gọi này cùng `co_dong` nếu không còn ai dùng.
- Bộ lọc nhãn accesskit là "Tất cả N" / "Thư mục n" / "File n" (có số), test tìm theo role + nhãn đó. Số tính trên ≤ 10 dòng đang hiện.
- Dòng "Không còn trên máy" chỉ vẽ bằng painter (nhãn accesskit của dòng đã là "<tên> — Không còn trên máy"), không thêm Label riêng.
- `ManDau` thêm trường `cung_dang_phat_trien` (link của ô ghi chú màn đang phát triển); ba hằng `DOI_TEN`, `KY_SO`, `AIP` đã có sẵn dữ liệu, test màn đang phát triển (`man_dang_phat_trien_nut_tat_va_link_chuc_nang`) viết luôn ở phase này.
- Test mới (giao_dien/man_dau.rs): `bo_cuc_an_cot_cach_lam_khi_hep`, `duong_dan_dan_bo_ngoac_dong_dau_va_kiem_dung_loai`, `man_dau_co_dau_vao_nut_va_cach_lam`, `nut_dung_voi_tung_chuc_nang`, `dan_duong_dan_tra_dan_hoac_bao_sai_loai`, `gan_day_10_dong_moi_nhat_bo_loc_va_dong_mat`, `gan_day_chi_hien_dong_cua_chuc_nang_va_khong_loc_khi_mot_loai`, `gan_day_trong_hien_khung_huong_dan`, `man_dang_phat_trien_nut_tat_va_link_chuc_nang`, `man_dau_vua_cua_so_nho_khong_cot_cach_lam`. Trong `lich_su_mo.rs`: `trang_thai_dong_xong_tien_do_chu_va_bien`, `bo_loc_chi_khi_co_ca_hai_loai_va_ve_tat_ca_khi_loai_rong`.
- Chưa làm (không thuộc phase): đối chiếu ảnh chụp 1600×870 với `anh/*-d1.png`; Tab chuyển focus và phím tắt Ctrl+O / Ctrl+Shift+O / F1 thuộc phần nối vào Xóa ghim ở phase 4 (widget đã có focus ring cho ô giả, nút, dòng, ×).
- Việc mở khi thả file và `mo_duong_dan` để phase 4; `ve_lop_phu` chỉ vẽ lớp phủ.
