# Đối chiếu giao diện màn Xóa ghim (egui 0.37) với prototype đã chốt

Ngày: 2026-11-28 · Nhánh: `feat/xoa-ghim-crop-xoay` (worktree `wt/tich`) · Commit harness: `464272a`

Prototype: `plans/261126-0727-prototype-man-xoa-ghim/prototype-xoa-ghim.html` (gọi tắt **PT**, số dòng = dòng trong file này).
Code app: `dema4_rs/src/chuc_nang/xoa_ghim/gui/…` (gọi tắt **gui/**), `gui.rs` = `chuc_nang/xoa_ghim/gui.rs`.
Bộ icon mặc định PT = `lucide_manh` (PT:446 `boIcon:'lucide_manh'`) → lớp `.tools.mong` có hiệu lực.

## 0. Ảnh đặt cạnh nhau

`S=/private/tmp/claude-501/-Users-quangtv-Library-CloudStorage-GoogleDrive-quangtv-huce-edu-vn-Shared-drives-SaoMaiV2-App-0--App-SoHoa-App-h--tr--S--ho---script-54-dema4/04ce1495-321c-400d-9fce-a12efe88d787/scratchpad`

| Trạng thái | Prototype | App |
|---|---|---|
| 1600×900, 16 hash | `$S/ss/pt/<hash>.png` | `$S/ss/app/<hash>.png` |
| 1900×900 (#trong, #mo, #mo-cat-giu; + #mo-cat) | `$S/ss/pt1900/<hash>.png` | `$S/ss/app1900/<hash>.png` |
| Hẹp 1500 / 1300 (#mo, #mo-cat), PT thêm 1355 | `$S/ss/pt1900/mo-1500.png`, `mo-1300.png`, `mo-1355.png`, `mo-cat-1500.png`, `mo-cat-1300.png` | `$S/ss/appw/xg-xoa-ghim-1500.png`, `xg-xoa-ghim-1300.png`, `xg-crop-1500.png`, `xg-crop-1300.png` |
| Ghép cạnh nhau (PT trái, app phải, 60 %) | `$S/ss/cmp/sbs-<hash>.png` | |
| Cắt phóng to từng vùng (PT trên / app dưới) | `$S/ss/cmp/tb1.png`, `tb2.png` (thanh công cụ 1900), `tb1600.png`, `tb1500.png`, `tb1300.png`, `tbcat1500.png`, `tbcat1900.png`, `head.png`, `foot.png`, `menubar.png`, `list_top.png`, `list_bot.png`, `chon_thumbs.png`, `catgiu_ov.png`, `cat_ov.png`, `mo_ov.png`, `nghi_x_head.png`, `nghi_t_head.png`, `dlg_th.png`, `dlg_cd.png`, `menu.png`, `tep.png` | |

Hash: `trong mo mo-chon mo-cat mo-cat-giu mo-nghieng mo-quet mo-nghi-trang mo-nghi-xoay mo-nghi-xoay-to mo-to mo-chua-duyet mo-thuc-hien mo-menu mo-tep mo-cfg`.

Chụp lại app: `DEMA4_MAU_XG=$S/mau_xg DEMA4_ANH=$S/ss cargo test --release --bin dema4_saomai chup_xoa_ghim_trang_thai -- --ignored` (lọc bằng `DEMA4_TRANG_THAI=mo,mo-cat`). Trạng thái dựng bằng `chuc_nang::xoa_ghim::gui::tests::chup::dat`. Không có hash nào bỏ qua. Lưu ý:
- Dữ liệu khác nhau (PT 18 file giả, app 3 file mẫu; các trạng thái Nghi dùng 3 PDF trắng 4 trang có kết quả Scan bơm sẵn), nên chỉ so khung giao diện.
- `#mo-quet` chụp lúc tiến độ còn ~0 %.
- `#mo-cfg` ở app là **trang Cấu hình toàn cửa sổ**, làm theo một prototype khác (`prototype-cau-hinh-toan-cua-so`). Báo cáo này không liệt kê chi tiết phần đó (mục 14).
- PT có thanh tiêu đề giả 30 px (PT:16, PT:1624); app dùng thanh tiêu đề của hệ điều hành, nên mọi toạ độ y của PT lệch +30 px.

---

## 1. Thanh menu chung (Tệp tin · Chức năng · Cấu hình · Trợ giúp)

| # | Mục | PT | App | File sửa |
|---|---|---|---|---|
| 1.1 | Cao | 30 px gồm viền, nền `#f7f7f7`, viền dưới 1 px `#dcdfe3` (PT:45) | 28 px + vạch `#d4d4d4` (`VIEN_NHAT`, giao_dien/chu_de.rs:10), `Margin::symmetric(6,1)`, interact 26 (app/menu.rs:16-21, :88) | `app/menu.rs` |
| 1.2 | Mũi tên sau "Tệp tin / Chức năng / Trợ giúp" | Mũi `⌄` nét: `<path d="M1 2.5l3 3 3-3" stroke="#444" stroke-width="1.3">` 8×8 (PT:1365 `IC.caret`) | Tam giác đặc ▾ `BieuTuong::MuiTenXuong` 13 px (menu.rs:28,31,~58) | `app/menu.rs` |
| 1.3 | Icon "Cấu hình" | Mặt trời: vòng r 2.2 + 8 tia (PT:1363 `IC.ch`) | Bánh răng `BieuTuong::BanhRang` | `app/menu.rs` |
| 1.4 | Nút đang mở | nền `#e8eaed` (PT:48 `.mbtn.open`) | "Tệp tin" đang mở không có nền (ảnh `cmp/tep.png`) | `app/menu.rs` |
| 1.5 | Menu thả xuống | min-width 230, viền `#d5d8dc`, bo 4, bóng `0 6 18 rgba(0,0,0,.16)`, đệm 4 0; mục đệm 6×14, **không có icon**, phím tắt ở `.k` cỡ 12 px `#8a8f96` canh phải; vạch `.dsep` 1 px `#eceef1` lề 4 0 (PT:49-55, PT:1373) | Mỗi mục có icon trước chữ (`muc_menu_day`), mục cao hơn (~31 px so với ~29), bo góc lớn hơn | `app/menu.rs` (+ `giao_dien/bieu_tuong.rs::muc_menu_day` nếu đổi chung) |
| 1.6 | Gần đây | Bật, có `▸` | Mờ khi chưa có mục (khác dữ liệu, chấp nhận được) | — |

## 2. Thanh công cụ (`thanh_tren.rs`, `thanh_mini.rs`, `widget.rs`)

### 2.1 Khung chung

| # | Mục | PT | App | File sửa |
|---|---|---|---|---|
| 2.1.1 | Cao thanh | ≥1840: **64 px** (`.tools.dai{height:64px}` PT:150); <1840: **52 px** (PT:166) — đo ảnh: PT 1900 y60→123, PT 1600 y60→111 | `cao_hang` 60 / 44 (thanh_tren.rs:66-72) — đo: app 1900 = 60, app 1600 = 44 | thanh_tren.rs |
| 2.1.2 | Khoảng hở dưới thanh | Không có, khung tiêu đề Gốc nằm sát ngay dưới | **Dải trắng 6 px** giữa thanh công cụ và tiêu đề Gốc/Đích (đo: app 1600 y73-79, 1900 y89-95). Nguyên nhân: `ui.allocate_rect(o)` (thanh_tren.rs:215) cộng thêm `item_spacing.y` của CentralPanel (gui.rs:840-846) | thanh_tren.rs / gui.rs |
| 2.1.3 | Đệm và khe | `padding:0 3px 0 6px`, **khe 1 px** giữa mọi nút (`gap:1px` PT:150) | Lề trái 10 (thanh_tren.rs:208), khe `khoang()` 5/4/4/3 (thanh_tren.rs:81-87), lề phải 10 (:193) | thanh_tren.rs |
| 2.1.4 | Vạch ngăn nhóm | `.vl` 1×22 `#e2e4e8`, lề 0 2 px (≤1549: 0 1 px) (PT:213, PT:199). Vạch nằm sau: Công cụ │ 4 góc │ 4 mép │ Vùng xoá+Bảo vệ (hoặc Khung giữ+Frame) │ phạm vi trang │ AI+Nền trắng │ Xoay+Nghiêng │ Xoá vẽ+Scan … (khoảng giãn) … Hoàn tác, Cấu hình (PT:977-989) | **Có** vạch, cùng màu (`vach_doc`, widget.rs:295; `vach` thanh_mini.rs:192-196). Nhưng mỗi bên vạch có 4 px + khe 5 px ≈ 9-10 px, so với PT ≈ 3 px. Ở 1900, chữ đè lên nhau làm vạch khó thấy (người dùng nói "không có vạch" là do vậy) | thanh_mini.rs:192 |
| 2.1.5 | Hoàn tác / Cấu hình | Dồn phải bằng `<span class="grow">` (PT:988), đệm phải 3 px | Vùng phải riêng cố định `rong_phai` + 10 px lề (thanh_tren.rs:188-193) | thanh_tren.rs |

### 2.2 Nút biểu tượng `.ib` (Góc/Mép/Vùng xoá/Bảo vệ/Khung giữ/AI/Xoay/Xoá vẽ/Scan/Hoàn tác/Cấu hình)

| # | Mục | PT | App (`nut_kich` thanh_mini.rs:169-190) |
|---|---|---|---|
| 2.2.1 | Cỡ nút ≥1840 | `min-width:44px; height:56px; padding:3px 4px 4px`; **bề rộng nở theo chữ** (vd "Scan hướng" rộng hơn 44); `flex-direction:column; gap:6px` (PT:152) | Cố định 44×50 (thanh_tren.rs:60). Chữ dài hơn 44 tràn ra hai bên, nên dính nhau: **"Mép trênMép dưới"**, **"Xoá vẽScan hướng"**, **"Hoàn tác Cấu hình"** (cmp/tb1.png, tb2.png) |
| 2.2.2 | Icon | SVG 24×24 viewBox, hiển thị **26×26** ở ≥1840 (`.tools.mong .ib svg` PT:208), 24 ở <1840 (PT:209), **20** ở ≤1345 (PT:203); nét 1.25, `stroke-linecap/linejoin:round` | Vẽ bằng painter, trang giấy 11×14 có ô đặc (thanh_mini.rs:41-44, 67-81), nét 1.2 |
| 2.2.3 | Màu icon thường | `#374151` (`.tools.mong .ib:not(.on)…` PT:207) | `#555555` (`NET` thanh_mini.rs:17) |
| 2.2.4 | Chữ dưới icon | 10 px / line-height 12, `#6b7280`, không xuống dòng (PT:152, 154) | `CHU_NHO` **11.5 px** (thiet_ke.rs:69), đặt tại `o.bottom()-10` (thanh_mini.rs:182), màu `CHU_PHU #6B7280` |
| 2.2.5 | Nút đang bật | nền `#dbeafe`, viền 1 px `#93c5fd`, bo **5**, icon + chữ `#2563eb` (PT:205, 155) | nền `#DBE7FB` (`NEN_NUT_VUA_DANG` thiet_ke.rs:38), viền `#93B4EA` (:39), bo 4, màu `#1F5FBF` (`XANH_DAM_CHU`) (thanh_mini.rs:172-177) |
| 2.2.6 | Mép đang bật ở **Crop** (`.ib.on.do`) | nền `#fee2e2`, viền `#fca5a5`, icon + chữ `#dc2626` (PT:210, 155) | Không có kiểu đỏ: vẫn dùng kiểu xanh |
| 2.2.7 | Nút mờ | icon + chữ `#c4c7cc`, nền trong (PT:211, 155) | `CHU_MO #9AA0A6` (thanh_mini.rs:177, 182) |
| 2.2.8 | Rê chuột | nền `#f1f3f5`, bo 5 (PT:204) | `NEN_NUT_HOVER #ECEEF1`, bo 4 |
| 2.2.9 | 1550–1839 | `min-width:33px; height:40px; padding:0`, ẩn chữ, icon 24 (PT:166, 209) | 33×36 (thanh_tren.rs:61) |
| 2.2.10 | 1346–1549 | `min-width:28px` (PT:199), icon 24 | 26×36 (thanh_tren.rs:62) |
| 2.2.11 | ≤1345 | `min-width:24px`, icon 20 (PT:203) | 22×36 (thanh_tren.rs:63) |

File sửa: `thanh_mini.rs` (`ve_hinh`, `nut_kich`, `NET`), `thanh_tren.rs` (`Che::kich_nut`, `cao_hang`), `thiet_ke.rs` (thêm hằng `#dbeafe/#93c5fd/#2563eb/#fee2e2/#fca5a5/#dc2626/#374151/#c4c7cc/#f1f3f5`). Nên vẽ icon bằng SVG đăng ký trong `bieu_tuong.rs` (đã có cơ chế `bytes://xg/*.svg`) với `stroke="currentColor"` thay bằng màu theo trạng thái, hoặc đăng ký nhiều bản màu.

### 2.3 Từng nút: chữ, icon (PT so với app)

Chữ dưới icon (PT:960 `NHAN` + các `ib(...)` PT:977-989): "Góc TT", "Góc TP", "Góc DT", "Góc DP", "Mép trên", "Mép dưới", "Mép trái", "Mép phải", "Vùng xoá", "Bảo vệ", (Crop) "Khung giữ", "AI layout", "Trái 90°", "Phải 90°", "Nghiêng" (dưới thanh nghiêng), "Xoá vẽ", "Scan hướng", "Hoàn tác", "Cấu hình". Chữ trong app khớp, **trừ "Nghiêng" bị thiếu**.

| Nút | Icon PT | Icon app hiện tại (thanh_mini.rs) | Khác |
|---|---|---|---|
| Góc TT/TP/DT/DP | Lucide: khung `rect 18×18 x3 y3 rx2` + ô góc `rect 8×8 rx1` tô `currentColor` **fill-opacity .18** | Trang 11×14 + ô đặc 5×5 (67-81) | Hình, tỉ lệ (vuông, không phải trang dọc), độ đậm phần tô |
| Mép trên/dưới/trái/phải | Khung 18×18 rx2 + **một vạch** `M3 9h18` / `M3 15h18` / `M9 3v18` / `M15 3v18` (không tô) | Trang + dải đặc 4 px (75-78) | Dùng vạch, không tô đặc |
| Vùng xoá | `TRU_CONG('tru')`: `M5 12h14`, nét 1.25 (PT:956) | Vạch 14 px nét 1.6 (82-84) | Nét dày hơn, ngắn hơn |
| Bảo vệ | `M5 12h14` + `M12 5v14` (PT:956) | + 14 px nét 1.6 (85-88) | như trên |
| Khung giữ | 4 góc ngoặc (Lucide `scan`) | Khung nét đứt + 4 chấm (112-121) | Khác hình |
| AI layout | Ngoặc 3 góc + 3 khối layout + sao lấp lánh (Lucide ghép) | **Chữ "AI"** đậm 12 px (106-108) | Khác hẳn |
| Trái 90° | Lucide `rotate-ccw` (PT:957): `M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8` + `M3 3v5h5`, mũi tên ở **trên trái** | Cung 5.34→0.54 rad, mũi tên ở **dưới phải** (111) | Nhìn như chiều ngược lại; đây là lý do người dùng thấy icon "bị đổi chỗ" |
| Phải 90° | `rotate-cw`: `M21 12a9 9 0 1 1-9-9c2.52 0 4.93 1 6.74 2.74L21 8` + `M21 3v5h-5`, mũi tên **trên phải** | Cung −2.2→2.6 rad, mũi tên **dưới trái** (109) | như trên |
| Xoá vẽ | Lucide `trash-2` | Cái chổi (99-105) | Khác hình |
| Scan hướng | Trang + mũi tên vòng + sao (`IC_HUONG`, PT:930-931) | Trang + vạch quét (135-142) | Khác hình. Khi đang quét app tô nền xanh "đang bật" (thanh_tren.rs:325 `dang_quet` → `dang`); PT không tô |
| Hoàn tác | Lucide `undo-2`: `M9 14 4 9l5-5` + `M4 9h10.5a5.5 5.5 0 0 1 5.5 5.5a5.5 5.5 0 0 1-5.5 5.5H11` | Gấp khúc tự vẽ (122-125) | Khác hình |
| Cấu hình | Lucide `settings` (`IC_GEAR`, PT:927-928) | Vòng + 8 tia (126-134) | Khác hình (trông như mặt trời) |
| Công cụ Xóa ghim / Crop (icon trong nút chọn) | `tab_xoa` Lucide `eraser`, `tab_crop` Lucide `crop`, **16×16**, `#6b7280`; đang chọn `#2563eb` (PT:176, 200) | **Không có icon** (thanh_tren.rs:239-246 chỉ có chữ) | Thiếu |
| Frame (trong ô chọn Crop) | Lucide `frame` (# 4 vạch) 16×16 (PT:156, 974) | Không có icon (thanh_tren.rs:378-395) | Thiếu |

### 2.4 Nút chọn Công cụ (Xóa ghim / Crop) và Phạm vi trang (Mọi / Lẻ / Chẵn / Trang chọn)

| # | Mục | PT (`.rg/.rd` PT:168-176, 200, 355) | App (`tron_huy_hieu` widget.rs:169-216, `khoi_hai_dong` thanh_tren.rs:150-158) |
|---|---|---|---|
| 2.4.1 | Lưới | `display:grid; gap:4px 12px`; mỗi mục cao 20; nhóm Phạm vi 2 cột (`.c2`) | Hai dòng 21 px trong khối 42, khe ngang 8 |
| 2.4.2 | Chữ | 13 px, `#4b5563`; đang chọn **`#111827` đậm 600** | 12.5 px `#1F2328` cho mọi mục, không đậm |
| 2.4.3 | Vòng tròn | 15 px, viền 1.5 `#9aa0a6`, nền trắng; chọn: viền `#2563eb` + chấm `#2563eb` thụt vào 2.5 (đường kính 10 px); rê: viền `#2563eb` | Chưa chọn: r 6.5 viền 1 px `#767676`; chọn: đĩa xanh r 7 + vòng trắng r 5 + chấm r 3.3 |
| 2.4.4 | Khe vòng → chữ | 6 px (vòng → icon → chữ) | lề chữ 20 px |
| 2.4.5 | Huy hiệu số trang chọn | `.dem` **nổi ở góc trên phải** nhãn (`right:-9px; top:-5px`), 14 px cao, bo 7, `#2563eb`, chữ 600 9.5 px, không làm rộng thanh (PT:355, 305) | Huy hiệu nằm trong hàng sau chữ, cao 15, cỡ chữ 10.5, cộng thêm 26 px vào bề rộng cột (thanh_tren.rs:352, widget.rs:207-211) |
| 2.4.6 | ≤1549 | **Vẫn giữ vòng tròn**, chỉ ẩn icon Xóa ghim/Crop (`.rd svg{display:none}` PT:199) | Bỏ vòng tròn, mục chọn thành viên thuốc nền `#DBE7FB` (`co_cham()==false`, thanh_tren.rs:51-53; widget.rs:186-191). Sai so với PT (cmp/tb1500.png, tb1300.png) |
| 2.4.7 | Vô đối | Thêm mục thứ 5 trong lưới 2 cột (PT:981) | Cột thứ 3 ở dòng đầu (thanh_tren.rs:349, 364-368) — vị trí khác |

File sửa: `widget.rs::tron_huy_hieu`, `thanh_tren.rs` (bỏ nhánh `co_cham`, thêm icon công cụ, chỉnh huy hiệu).

### 2.5 Ô "Nền trắng"

PT `.ckb`: hộp kiểm gốc 13 px màu nhấn `#2563eb`, chữ 12.5 px, khe 5, lề 0 4 px (≤1360: 0 2 px) (PT:164, 201). App `widget::tick`: hộp 14 px, viền `#767676`, bo 2.5, khe 6 (widget.rs:134-166). Gần giống. Chỉ cần chỉnh lề ≤1360 và màu viền (PT dùng viền mặc định của trình duyệt, ~`#767676`, nên có thể giữ).

### 2.6 Nhóm Nghiêng (`nhom_nghieng` thanh_tren.rs:399-452, `thanh_nghieng` widget.rs:219-264)

| # | Mục | PT (`.stp` PT:177-197, 985) | App |
|---|---|---|---|
| 2.6.1 | Bố cục | Cột: hàng `[−] ━━●━━ [+] [0,0°] [↺0°]` + **chữ "Nghiêng"** bên dưới (10 px `#6b7280`, khe 6, cao 52) | Một hàng, **thiếu chữ "Nghiêng"** |
| 2.6.2 | Nút − / + | Chữ trơn `−` `+` 15 px `#374151`, ô 20×22, **viền trong suốt**; rê chuột: nền `#eceef1` viền `#d5d8dc` bo 4 | Ô **có viền** 20×24, nền `NEN_NUT`, viền `VIEN #C9CCD1`, bo 3, chữ 13.5 (thanh_tren.rs:403-413) |
| 2.6.3 | Rãnh | Rộng **94 px** (≥1550), **60 px** (≤1549); rãnh 4 px bo 2 `#dfe3e8`, đoạn từ giữa tới núm `#3b82f6` | `rong_thanh` **140** / 66 / 46 / 40 (thanh_tren.rs:73-80), rãnh 4 px `#DFE3E8` |
| 2.6.4 | Vạch | Vạch 0 ở giữa **1.5×14 `#9aa0a6`**; vạch ±5/±15/±45 cỡ **1×8 `#cfd4da`** (PT:183-184) | Không có vạch 0; 6 vạch 1×10 `#B3B7BD` (widget.rs:244-247) |
| 2.6.5 | Núm | 14 px trắng, viền 2 `#3b82f6`, bóng `0 1 3 rgba(0,0,0,.25)` | r 6 viền 2 `#3B82F6` + bóng lệch 1 px: tương đương |
| 2.6.6 | Ô số | `.so` **44×24**, viền `#c9ccd1` bo 4, nền trắng, chữ 12.5 **canh giữa**, hiển thị "**0,0°**" (dấu ° liền số); focus: viền `#3b82f6` nền `#eff6ff` | 58 (≥1550) / 44, nền `#F8F9FA`, viền `#D0D4D9`, số **canh phải**, "°" tách riêng 11 px xám → "0,0 °" (widget.rs:95-132, thanh_tren.rs:89-95, 435) |
| 2.6.7 | Nút về 0 | `.r0` cao 24, đệm 0 6, viền `#d5d8dc` bo 4, nền trắng, chữ 11.5 `#374151`, nội dung **"↺0°"**; mờ: chữ `#c4c7cc` viền `#e5e7eb`; ≤1549 chỉ còn "↺" | 30×24, nền `NEN_NUT`, viền `VIEN` bo 3, chữ **"0°"**, không có ↺ (thanh_tren.rs:438-445) |
| 2.6.8 | ≤1549 | Ẩn −/+ (khớp app), rãnh 60 | Rãnh 46/40 |

### 2.7 Crop: Khung giữ và ô chọn Frame (`chon_frame` thanh_tren.rs:376-396)

| Mục | PT (`.cbNut` PT:158-162, 974) | App |
|---|---|---|
| Ô chọn Frame | Cao **32**, đệm 0 9, khe 6, viền `#c9ccd1` bo **5**, **nền trắng**, 12.5 px; nội dung: icon frame 16 + "Frame: " + **"Tự do" đậm** + caret `⌄` 8 px | ComboBox cao ~24, nền `#F6F7F8` (kiểu chung), không icon, không đậm, rộng 124 |
| Danh sách | Mục `✓ Tên` + kích thước mm canh phải `.k` (`210×297`), min-width 190 | "A4 dọc  210×297" trong cùng một chuỗi (thanh_tren.rs:384-387) |
| Mép mặc định khi vào Crop | PT bật sẵn 4 dải mép 3 % (PT:2120-2121), nên 4 nút Mép đỏ đang bật | App không bật sẵn. Đây là khác về **hành vi/mặc định**, cần hỏi người dùng |

---

## 3. Cột Danh sách (`danh_sach.rs`)

| # | Mục | PT (`listHtml` PT:1023-1081) | App | File |
|---|---|---|---|---|
| 3.1 | Màn trống | Cột **mở rộng** 282 px: tiêu đề "Danh sách" + nút thu, thân "Chưa mở file hoặc thư mục." (PT:1028-1030) | **Thu thành dải dọc** 34 px (`ds_mo.unwrap_or(thu_muc.is_some())` danh_sach.rs:19), xem `app1900/trong.png` | danh_sach.rs:19 |
| 3.2 | Tiêu đề | 32 px, nền `#f3f4f6`, viền dưới `#e3e5e8`, đệm 0 6 0 10, "Danh sách (n/m)" + "đang hiện k" xám | Khớp | — |
| 3.3 | Hàng sắp xếp, ô lọc, dòng file | 28 px `#fafbfc`; dòng file 24 px, viền đứt `#e6e8eb`; chọn `#dcebfa` chữ `#1f5fbf` | Khớp (cmp/list_top.png) | — |
| 3.4 | Lọc nâng cao: mặc định | **Thu gọn**: một hàng 30 px gồm **ô tick bật/tắt** + "Lọc nâng cao" đậm (+ "· đang lọc" xanh) + chevron (PT:1060-1063) | **Mở sẵn**, không có ô tick, tiêu đề "Lọc nâng cao (3)" + liên kết **"Reset"** gạch chân (danh_sach.rs:328-365). Chú thích code (danh_sach.rs:4) ghi "mở mặc định", nên **cần người dùng chốt** | danh_sach.rs |
| 3.5 | Lọc nâng cao: nội dung | "Có trang khổ:" lưới 4 cột A0–A7; "Chiều trang:" **Ngang, Dọc**; "Trong dải trang:"; ghi chú "Giữ file có ít nhất 1 trang khớp các điều kiện trên." (11.5); nút **"Bỏ lọc"** + **"Áp dụng"** (xanh, cao 24) (PT:1064-1073) | "Khổ giấy:", "Hướng trang:" **Dọc, Ngang**, không ghi chú, tự áp, không có nút (danh_sach.rs:382…). Tự áp là quyết định đã có test `loc_nang_cao_tu_ap_va_reset`, nên **cần chốt** trước khi đổi | danh_sach.rs |
| 3.6 | Dải thu nhỏ | 34 px nền `#f3f4f6`, icon mở 12 px, chữ dọc 12.5 `#374151`, huy hiệu số file `#2563eb` 10.5 bo 8 (PT:61-64, 1025-1026) | Tương đương (danh_sach.rs:105-133) | — |

## 4. Cột trang thu nhỏ + tab lọc (`khung_trang.rs::cot_anh_nho`, `loc_nghi.rs::tab_loc_xg`)

| # | Mục | PT | App | File |
|---|---|---|---|---|
| 4.1 | Tab lọc "Tất cả (x/y)" | **Luôn** nền `#dcebfa` + gạch dưới trong 2 px `#2f7bd9`, **đậm 600 12.5 px**, rộng 150, đệm 0 8 0 10, caret `⌄` 8 px `#444` (PT:311, 659-666) | Ở "Tất cả": không nền, chữ **13 px phông proportional** (không phải phông XG), không đậm; chỉ tô nền + đậm khi đang ở Nghi (loc_nghi.rs:1149-1156). Chevron 11 px `CHU_PHU` (:1157) | loc_nghi.rs:1132-1182 |
| 4.2 | Menu tab | Mục: glyph `▤` / `□?` / `⟳?` rộng 24 `#6b7280` + chữ, vạch sau "Tất cả", min-width 176 | Icon SVG chung, rộng 156 (:1159-1176) | loc_nghi.rs |
| 4.3 | Tiêu đề "Trang thu nhỏ" | 28 px, viền dưới `#eceef1`, đệm 0 10 | Khớp | — |
| 4.4 | Ô ảnh | 96×136, đệm 9, viền ngoài 1 px `#cfd3d8`; trang đang xem: viền **2 px `#2563eb`** | Khớp | — |
| 4.5 | Trang chọn (khi chọn nhiều) | `.thumb.chon`: viền 2 px `#2563eb` **nền `#eff6ff`**; trang đang xem và cũng đang chọn thêm **vòng 5 px `#bfdbfe`** (PT:356-357); dấu ✓ tròn 15 px `#2563eb` đặt **ngoài góc** (left/top −6) (PT:358) | Viền 2 px `#3B82F6` (khác màu); không vòng `#bfdbfe`; dấu ✓ đặt **trong** ô (+8,+8) (khung_trang.rs:~700-704, `ve_dau_chon` :854) | khung_trang.rs |
| 4.6 | Số trang | 11 px `#666`; đang xem: nền `#2563eb` chữ trắng, đệm 0 6 bo 2 | Ô 24×15 bo 3 cố định; tương đương | — |
| 4.7 | Huy hiệu thao tác | Cột `.bdg` ở `right:-12px; top:-5px` (thò ra ngoài ô), chữ 600 9.5/13, `⟳90`, `∠-0,8`, icon crop (PT:369-370, 1186) | Vẽ trong góc ô (`huy_hieu_nho` khung_trang.rs:576) | khung_trang.rs |
| 4.8 | Nút xoay khi rê | `.rot` ⟲ ⟳ 24×22 nền `#1f2937` ở đáy ô (PT:363-366) | Không có | khung_trang.rs |

## 5. Tiêu đề khung Gốc / Đích (`khung_trang.rs::tieu_de_goc` 604-644, `tieu_de_dich` 646-656)

| # | Mục | PT (`.paneHead` PT:78-85, `viewsHtml` PT:1232-1263) | App |
|---|---|---|---|
| 5.1 | Cao, nền | 30 px `#f2f3f5`, viền dưới `#dcdfe3` | Khớp (nhưng có dải trắng 6 px phía trên, xem 2.1.2) |
| 5.2 | Chữ khung Đích | **"Đích: " + đường dẫn**, kể cả ở màn trống ("Đích:") | **Thiếu chữ "Đích: "**: chỉ hiện đường dẫn; màn trống để trống (khung_trang.rs:651 `tieu_de_giua(ui, o, &ra…)`) |
| 5.3 | ◂ ▸ văn bản | `.ibtn.sm` 44×22, khe 4 | Khớp (RONG_NUT_VB 44 × CAO_NUT_NHO 22) |
| 5.4 | Nút × đóng | Tròn 20 px nền `#c4c8ce`, chữ × trắng 14 px, `right:8 top:5`; rê: `#ef4444` | Tương đương (`nut_dong` :862) |
| 5.5 | Nút thu/mở Đích | `.ibtn.sm` 22×22 có viền, icon 8×10 | 26×22 (`nut_mui_ten`) |
| 5.6 | Khe giữa 2 khung | 4 px `#f5f6f8`, viền 2 bên `#dcdfe3` | Khớp |

## 6. Lớp phủ trên trang (`ve_vung.rs`, `bien_hinh.rs`)

| # | Mục | PT | App | File |
|---|---|---|---|---|
| 6.1 | Vùng góc/cạnh, vùng vẽ, bảo vệ, vô đối | `.z.xoa` `rgba(76,175,80,.26)` viền `#43a047`; vẽ `rgba(37,99,235,.18)`/`#2563eb`; bảo vệ `rgba(217,70,239,.20)` đứt 1.5 `#c026d3`; vô đối `rgba(249,115,22,.22)` 1.5 `#ea580c`; chọn: viền 2 px (PT:247-257) | Hằng đúng (thiet_ke.rs:48-58) | — |
| 6.2 | Nhãn vùng (`.tag`) | Đặt **trên** vùng (`top:-15px`), chữ 600 10/14, đệm 0 4, bo 2; **chỉ hiện khi rê hoặc chọn** (PT:253, 258) | Vẽ **bên trong** góc trên trái vùng ("Góc trên trái" trong ô xanh, cmp/mo_ov.png) | ve_vung.rs `lop_xoa_ghim` |
| 6.3 | Nút kéo | 9×9 trắng, viền 1.5 `#1f5fbf` | Khớp (TAY_NAM 9) | — |
| 6.4 | Gợi ý vị trí khi rê chuột / chuột phải | `.goiY` đứt 2 px `#2563eb` nền `rgba(37,99,235,.08)` + nhãn "Góc trên phải · chuột phải" 11 px trắng trên `#2563eb` (PT:221-223, 1553-1561) | Không thấy khung gợi ý trong ảnh chụp | ve_vung.rs |
| 6.5 | Thanh nổi của vùng | `.thanhVung` cao 30, đệm 0 6 0 9, bo 5, viền `#cfd4da`, bóng `0 3 10 rgba(0,0,0,.16)`, chữ 12 px; tên đậm; **"Mức" + thanh 1..20 rộng 64 + ô số 34** cho **mọi vùng xoá kể cả góc/cạnh**; nút ✕ là ô 22×24 viền `#d5d8dc` nền `#f6f7f8` bo 3 (rê: `#fee2e2/#fca5a5/#b91c1c`) (PT:232-236, 834-847) | Bo 6, viền `#C9CCD1`, bóng 0 2 6; **chỉ vùng vẽ tay có "Mức"** (thanh 0..100, `co_muc` chỉ khi `ViTri::Tay`); ✕ không có ô viền (ve_vung.rs:733-800) | ve_vung.rs:733 |
| 6.6 | Thanh nổi Khung giữ | "Khung giữ · trang 3 Khổ ra ≈ **168×244 mm**" (số đậm, màu chữ thường) | "Khổ ra ≈ 168×244 mm" màu xanh lá `#17663A`, không đậm (ve_vung.rs:771) | ve_vung.rs:771 |
| 6.7 | Thanh nổi đè lên hộp phóng to | — | **Lỗi lớp**: thanh nổi (`Order::Foreground`) vẽ đè lên hộp phóng to (`$S/ss/cmp/sbs-mo-to.png` ở lần chụp đầu, khi còn vùng chọn) | ve_vung.rs:750 |
| 6.8 | Crop: phần bị cắt | Nền `rgba(252,165,165,.4)` + lưới 5 px `rgba(220,38,38,.34)` 1 px; mép phần giữ: viền trắng 1.5 **+ vòng đỏ 2.5 `#dc2626`** (`.lopcat .vien` PT:142-144) | Hồng + lưới; mép phần giữ chỉ viền trắng 1.5, **thiếu vòng đỏ `#dc2626`** (ve_vung.rs:710-729) | ve_vung.rs:728 |
| 6.9 | Crop: khung giữ | Đứt 1.5 `#1a73e8`, thụt vào 3 px; 8 nút 8×8 `#1a73e8` viền trắng; nhãn "Giữ 1" `#1a73e8` (PT:114-127) | Đứt xanh + nút vuông xanh; không có nhãn | ve_vung.rs `lop_crop` |
| 6.10 | Gốc: trang chọn khi chọn nhiều | `.goc .pz.chon .khg{outline:2px solid #2563eb; outline-offset:4px}` (PT:360) | Không có viền quanh trang Gốc đang chọn (cmp/chon_thumbs.png) | khung_trang.rs |
| 6.11 | Đích: khổ gốc khi trang bị cắt | Viền đứt `rgba(100,116,139,.45)` nền `.04` + nhãn "khổ gốc 210×297" 10 px | Có (khung_trang.rs:557-570) | — |

## 7. Thanh dưới (`khung_trang.rs::thanh_duoi` 52-141)

| # | Mục | PT (`footHtml` PT:1340-1358, `.foot` PT:301, `.ttDong` PT:344-346) | App |
|---|---|---|---|
| 7.1 | Dòng trạng thái | 12 px / 13, `#4b5563`; **số đậm 600 `#1f2937`** (`<b>`); vạch `|` màu `#c7cbd1` lề 0 7 px; nhiều trang chọn thì thêm " · **n** trang chọn" màu `#2563eb`; dài 600 px rồi `…` | Một chuỗi phẳng 12.5 px `#6B7280`, không đậm, `|` cùng màu (khung_trang.rs:63-66, 143-…) |
| 7.2 | Vị trí nhóm điều hướng | `[trạng thái] <giãn> [nhóm] <giãn> [Thực hiện]`: nhóm nằm giữa khoảng trống còn lại (1900: x≈1055) | Canh giữa **cả thanh** `o.center().x` (khung_trang.rs:61), nên lệch trái (1900: x≈840) |
| 7.3 | ◂ ▸ trang | `.ibtn` **28×26** viền `#c9ccd1` nền `#f6f7f8` bo 3 | 26×24 (:69-74) |
| 7.4 | Ô số trang | rộng 54, cao 26, lề trái 6, canh giữa | 58×24 (`o_so_canh`) |
| 7.5 | Kiểu xem | select 108×26, lề trái 10 | ComboBox 110 + cách 8 |
| 7.6 | Vừa ngang / Vừa cao | `.ibtn` 28×26; chỉ tô `#dbe7fb/#93b4ea` khi `S.zoom==='fitW'/'fitH'` | 28×24; ở màn trống vẫn tô "Vừa ngang" |
| 7.7 | Tỉ lệ | select 84, lề 10; −/+ `.ibtn` 28×26 | 84; 26×24 |
| 7.8 | Thực hiện | `.run` cao 28, đệm 0 16, khe 8, đậm 600, `#2563eb`, mờ `#9db7e6`; nút ▾ đệm 0 8, khe 1 px | Khớp |

## 8. Màn trống (`khung_trang.rs::man_trong` 737-781)

| # | Mục | PT (`viewsHtml` PT:1239-1242, `.empty/.big` PT:297-300, 138) | App |
|---|---|---|---|
| 8.1 | Chữ nút | "Mở file pdf" / "Mở thư mục" 12.5 px `#8a8f96`, rê `#555` + nền `rgba(0,0,0,.05)` | 13 px (:759) |
| 8.2 | Bố cục | flex-wrap, khe cột 56, khe dòng 10; nút đệm 14 18, icon → chữ 10 | Ô cố định 100×106, khe 56: gần giống |
| 8.3 | Dòng gợi ý | **12.5 px `#8a8f96`**: "Kéo thả thư mục / file PDF vào đây · Ctrl+O: mở file · Ctrl+Shift+O: mở thư mục" | 11.5 px `#9AA0A6`, chuỗi **thêm** " · đang mở: bấm × ở tiêu đề Gốc để đóng" (:769) |
| 8.4 | Logo | ảnh 74×61 + "Trang chủ" 11 px `#6b7280`, right 18 bottom 14, opacity .85 (PT:35-37, 1260) | Logo 64 (:771) |
| 8.5 | Cột Danh sách | Mở rộng (mục 3.1) | Thu nhỏ |
| 8.6 | Tiêu đề Đích | "Đích:" | Trống (mục 5.2) |

## 9. Bộ lọc Nghi trắng / Nghi xoay (`loc_nghi.rs`)

| # | Mục | PT (`nghiHtml` PT:667-677, `thanhHoiHtml` PT:624-636, CSS PT:308-338) | App |
|---|---|---|---|
| 9.1 | Tiêu đề | `.paneHead` 30: tab lọc + **khoảng giãn** + "cỡ ảnh" 11.5 `#6b7280` (+ "n trang đang chọn · ") + nút `.ibtn.sm` **22×22 có viền** `−` rồi `+` | Thêm câu mô tả **"Nghi xoay: còn 3 trang của các file đã tick"** ở giữa (PT không có); − + **không viền** 15 px (loc_nghi.rs:1184-1218) |
| 9.2 | Thanh hỏi | căn giữa, đệm 4 8, khe 8, 13 px; Nghi trắng `#fff4cc`, Nghi xoay `#fdebd8`; nút `.hoiNut` cao 24 đệm 0 10 viền `#c9ccd1` bo 3 nền trắng 12.5; nút màu `#008000` chữ trắng **đậm 600**; chữ phụ `#606060` | Màu nền khớp (giao_dien/thanh_hoi.rs:6-8); nút màu `XANH_LA` (kiểm tra = `#008000`), **chữ không đậm** (`giao_dien/widget.rs:32 nut_mau`) |
| 9.3 | Lưới | `padding:16px; gap:18px 14px`; ô rộng tối thiểu `--o` giãn đều (`1fr`) | LE 12, KHE_X 12, KHE_Y 14, DEM_O 22 (loc_nghi.rs:62-65) |
| 9.4 | Ô: chọn | `.nxTile` đệm 8 bo **6**; chọn nền `#cfe3fb`, **không viền** | Nền `#CCE8FF` + viền 1 px `#99D1FF`, bo 2 (loc_nghi.rs:58, giao_dien/luoi_chon.rs:9, loc_nghi.rs:1356-1358) |
| 9.5 | Ô: đang duyệt | **Vòng liền 2 px `#2f7bd9`** (`.nxTile.fx`) | Nét đứt 1 px `CHU_PHU` (:1361-1363) |
| 9.6 | Ô: rê chuột | `rgba(255,255,255,.55)` | `#E5F3FF` (:59) |
| 9.7 | Nút xem lớn ⤢ | **Góc trên trái** (3,3), 24×24, nền `rgba(31,41,55,.78)`, ⤢ trắng 16 px, bo 4; rê `#2563eb`; hiện khi rê / chọn / đang duyệt (PT:334-336) | **Góc dưới phải**, 22×22, nền trắng viền `#B0B0B0` (loc_nghi.rs:1417-1431) |
| 9.8 | Nhãn góc ("270°?", "Trắng?") | `.nxGoc` ở góc **hộp ô** (right 3 top 3), 600 11/15, đệm 0 4, bo 2; nền `#e07a10` / `#d4a000` | Đặt ở góc **ảnh trang**, chữ thường 11.5 (:1385-1388) |
| 9.9 | Viền trang | đứt 1.5, thụt ra ngoài 2 px, màu như nhãn | đứt 1.5 sát ảnh (:1383) |
| 9.10 | Tên ô | 11.5 px `#374151` | 11.5 `CHU #1F2328` (:1390) |
| 9.11 | Không còn trang | "Không còn trang … ✓" 15 px **600 `#15803d`**, dòng phụ 12 px, đệm 80 0 | 15 px `CHU` + dấu tích, ở 35 % chiều cao (:1276-1288) |

## 10. Hộp phóng to (`phong_to.rs::hop_phong_to` 70-…)

| # | Mục | PT (`nxToHtml` PT:678-687, `.nxTo .hop` PT:339-341) | App |
|---|---|---|---|
| 10.1 | Cỡ | **Vuông** `min(72vh,780px)` (648 px ở cao 900) + tiêu đề 38 | Rộng ~1100 px, thấp hơn |
| 10.2 | Tiêu đề | **Tên đậm** + "Nghi xoay 1/4" / "trang 3/7" xám lề 8; bên phải "100% · ← → trang trước / sau · Esc đóng" 12 px | "HS_001.3   Nghi xoay 1/3" không đậm; không có chữ bên phải; ở Tất cả **thiếu "trang 3/7"** |
| 10.3 | Thanh dưới | **Không có** | Có thêm thanh ‹ › 🔍 100% 🔍 … 1/3 × |
| 10.4 | Thanh hỏi ở Tất cả | `#eaf2fc` "R xoay phải 90° · Shift+R 180° · + − phóng to · ← → trang trước / sau · Esc đóng" | Khớp |

## 11. Hộp Thực hiện (`hop_thuc_hien.rs::ve_hop_thuc_hien` 172-232; khung chung `giao_dien/khung_hop.rs::hop` 16)

| # | Mục | PT (`hoiChayHtml` PT:1302-1324, `.hcR` PT:348-353) | App |
|---|---|---|---|
| 11.1 | Tiêu đề | 42 px, **nền trắng, đậm 600**, viền dưới `#e3e5e8` | Nền xám, không đậm (kiểu chung `khung_hop`). Nếu sửa khung chung thì mọi hộp của app đều đổi theo, **cần chốt phạm vi** |
| 11.2 | Câu tóm tắt | "**18** file đã tick · **13** file có chỉnh sửa · **5** file không sửa" (số đậm) | "3 file đã tick · 3 có chỉnh sửa · 0 không sửa": thiếu chữ "file", không đậm (:180) |
| 11.3 | "Lưu kết quả" | 12 px 600 `#6b7280` | Khớp (:182) |
| 11.4 | 3 lựa chọn | **Thẻ có viền** `.hcR`: đệm 7 10, viền `#e5e7eb` bo 6; đang chọn viền `#93c5fd` nền `#eff6ff`; Ghi đè đang chọn `#fca5a5/#fef2f2`; tiêu đề **đậm**, mô tả 11.5 `#6b7280` một dòng; **"Đổi…" là liên kết xanh 12 px** canh phải | Radio trơn, mô tả thụt 18 px ở dòng riêng, "Đổi…" là **nút có viền** (:184-197, 236) |
| 11.5 | Nhớ lựa chọn | "Nhớ lựa chọn này **(đổi File đích trong Cấu hình)**" | "(chỉ chọn sẵn lần sau, hộp vẫn hiện)" (:214). Chữ khác: **cần chốt** (hành vi "hộp vẫn hiện" là quyết định đã có test) |
| 11.6 | Chân hộp | **nền trắng**, viền trên `#e3e5e8`, đệm 10 16; nút chính `#2563eb` (ghi đè `#dc2626`) chữ trắng **đậm 600** | Nền xám; nút chính không đậm (`khung_hop::nut_chan_mau`) |
| 11.7 | Khung | bo 6, bóng `0 12 40 rgba(0,0,0,.3)`; nền mờ `rgba(0,0,0,.28)` | Bóng 0 8 28 α56 (khung_hop.rs:17) |

## 12. Hộp "Chưa thực hiện được" (`hop_thuc_hien.rs`, PT `chuaTHHtml` 688-697)

Rộng 360, tiêu đề 40 **trắng đậm**, thân đệm 14 16 line-height 1.5, nút "Duyệt Nghi trắng" `#008000` **đậm**. App: tiêu đề xám không đậm; nút xanh lá nhạt hơn (≈`#16A34A`), không đậm (cmp/dlg_cd.png). Câu chữ khớp.

## 13. Hộp Scan hướng (`loc_nghi.rs::hop_quet` 613-…, PT `quetHtml` 637-658)

| Mục | PT | App |
|---|---|---|
| Tiêu đề | "Scan hướng: đang phân tích trang (hướng, trang trắng)…" **đậm**; xong: "✓ Xong: …" chữ `#15803d` nền `#f0fdf4` | "Đang quét hướng trang…", nền xám không đậm (:615, 637) |
| Thanh tiến độ | 8 px bo 4, nền `#e5e7eb`, màu **`#0d9488`** (xong `#16a34a`) | Mảnh, xanh dương |
| Dòng số liệu | "Nghi trắng: **2** · Nghi xoay: **3** · Trắng (tự bỏ khi xuất): **1**" (+ "dùng lại từ bộ nhớ") | "Nghi trắng: 0 · Nghi xoay: 0": **thiếu "Trắng (tự bỏ khi xuất)"**, không đậm |
| Nền mờ | `.modal` rgba(0,0,0,.28) phủ cả cửa sổ | Không làm mờ nền (sbs-mo-quet.png) |

## 14. Cấu hình (#mo-cfg)

PT: hộp nổi 2 cột có tab (PT `cfgHtml` 1440-1488). App: trang Cấu hình toàn cửa sổ, làm theo prototype riêng `prototype-cau-hinh-toan-cua-so` (xem `app/tests/chup.rs::chup_trang_cau_hinh`). Đây là **quyết định đã chốt riêng**, không liệt kê chênh lệch. Nếu muốn theo hộp của PT này thì cần người dùng xác nhận.

## 15. Menu chuột phải trên trang (`ve_vung.rs::menu_vung` 833-969; PT `ctxHtml` 1563-1598, `.ctx` PT:224-229, 295-296)

| # | Mục | PT | App |
|---|---|---|---|
| 15.1 | Khung | min-width 220, viền `#d5d8dc` bo 4, bóng `0 6 18 rgba(0,0,0,.18)`, đệm 4 0 | min 230, bo lớn hơn |
| 15.2 | Tiêu đề | "Trang 1 · góc trên phải" **11 px thường `#8a8f96`**, đệm 4 14 2 | 12.5 **đậm** `CHU_PHU` (:844) |
| 15.3 | Icon mục | Glyph đơn sắc `▣ ✚ ⟳ ⟲ ⇅ ∠ ↺` rộng 16 `#4b5563` + icon crop Lucide 14 px | SVG màu (vuông xanh, cộng hồng đứt) (`m_ve_xoa`, `m_ve_bao`…) |
| 15.4 | Phím tắt | Ở cột phải `.k` `#8a8f96` ("X", "B", "C", "Ctrl+Z") | Viết liền trong chữ "(X)", "(B)", "(Ctrl+Z)" |
| 15.5 | Chữ mục cắt | "Cắt bỏ mép này (góc trên phải)" | "Bật cắt mép cạnh trên (C)" (:868) |
| 15.6 | Menu con | "Xoay · nghiêng **0° · 0,0°**", "Áp cho: **mọi trang**" (giá trị đậm), mũi `▸` nhỏ xám ở cột `.k`; menu con có thêm mục "Chỉnh nghiêng…", "Scan hướng…", "Tự chỉnh nghiêng (mọi file)" | Không đậm, mũi ▶ đen; menu con thiếu các mục trên (:882-917) |
| 15.7 | Phần cuối | Hoàn tác (Ctrl+Z) rồi "Xoá hết vùng vẽ…" | Thêm **"Chọn tất cả (Ctrl+A)"**; thứ tự: Xoá hết → vạch → Hoàn tác (:911-967) |
| 15.8 | Vạch | `.dsep` 1 px `#eceef1` lề 4 0 | `ui.separator()` mặc định (đậm hơn) |

## 16. Thông báo nhanh

- Toast thường: PT `bottom:56px`, giữa, `#1f2937`, đệm 7 14, bo 6, 12.5 px (PT:1629). App `widget::toast` (widget.rs:285) khớp.
- Toast "xong": PT phải 18 dưới 56, `#15803d`, đệm 8 14, bo 6, bóng `0 4 14 rgba(0,0,0,.2)`, "✓ …" (PT:354). App `ve_bao_xong` (hop_thuc_hien.rs:434-450) khớp, chỉ thiếu bóng.

---

## 17. SVG icon thanh công cụ của PT để chép sang app

Nguồn: `BO_ICON.lucide_manh` (PT:**950**, một dòng JSON; khoá theo `KHOA_BO` PT:**952-953**). Riêng Vùng xoá/Bảo vệ lấy từ `TRU_CONG` (PT:**956**), Trái/Phải 90° từ `XOAY_IC` (PT:**957**), Cấu hình từ `IC_GEAR` (PT:**927-928**), Scan hướng từ `IC_HUONG` (PT:**930-931**). Chọn bộ icon ở `icon()` PT:**958**. Thuộc tính chung: `viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.25" stroke-linecap="round" stroke-linejoin="round"`. Bộ "Cổ điển" (giống app cũ) ở `IC_CONG` PT:921-925 và `IC_DAI` PT:935-948. Các bộ đó **không** phải mặc định.

```
tab_xoa (Xóa ghim):  <path d="M21 21H8a2 2 0 0 1-1.42-.587l-3.994-3.999a2 2 0 0 1 0-2.828l10-10a2 2 0 0 1 2.829 0l5.999 6a2 2 0 0 1 0 2.828L12.834 21"/><path d="m5.082 11.09 8.828 8.828"/>
tab_crop (Crop):     <path d="M6 2v14a2 2 0 0 0 2 2h14"/><path d="M18 22V8a2 2 0 0 0-2-2H2"/>
goc_tt:  <rect width="18" height="18" x="3" y="3" rx="2"/><rect x="3"  y="3"  width="8" height="8" rx="1" fill="currentColor" fill-opacity="0.18"/>
goc_tp:  <rect width="18" height="18" x="3" y="3" rx="2"/><rect x="13" y="3"  width="8" height="8" rx="1" fill="currentColor" fill-opacity="0.18"/>
goc_dt:  <rect width="18" height="18" x="3" y="3" rx="2"/><rect x="3"  y="13" width="8" height="8" rx="1" fill="currentColor" fill-opacity="0.18"/>
goc_dp:  <rect width="18" height="18" x="3" y="3" rx="2"/><rect x="13" y="13" width="8" height="8" rx="1" fill="currentColor" fill-opacity="0.18"/>
mep_tren: <rect width="18" height="18" x="3" y="3" rx="2"/><path d="M3 9h18"/>
mep_duoi: <rect width="18" height="18" x="3" y="3" rx="2"/><path d="M3 15h18"/>
mep_trai: <rect width="18" height="18" x="3" y="3" rx="2"/><path d="M9 3v18"/>
mep_phai: <rect width="18" height="18" x="3" y="3" rx="2"/><path d="M15 3v18"/>
vung_xoa (TRU_CONG, PT:956):  <path d="M5 12h14"/>
bao_ve   (TRU_CONG, PT:956):  <path d="M5 12h14"/><path d="M12 5v14"/>
khung_giu: <path d="M3 7V5a2 2 0 0 1 2-2h2"/><path d="M17 3h2a2 2 0 0 1 2 2v2"/><path d="M21 17v2a2 2 0 0 1-2 2h-2"/><path d="M7 21H5a2 2 0 0 1-2-2v-2"/>
frame (ô Frame): <line x1="22" x2="2" y1="6" y2="6"/><line x1="22" x2="2" y1="18" y2="18"/><line x1="6" x2="6" y1="2" y2="22"/><line x1="18" x2="18" y1="2" y2="22"/>
ai (AI layout): <path d="M3 7V5a2 2 0 0 1 2-2h2"/><path d="M21 17v2a2 2 0 0 1-2 2h-2"/><path d="M7 21H5a2 2 0 0 1-2-2v-2"/><rect x="7" y="7" width="7" height="3" rx=".6"/><rect x="7" y="12" width="4" height="5" rx=".6"/><rect x="13" y="12" width="4" height="5" rx=".6"/><path d="M19 2.2l.75 1.55l1.55.75l-1.55.75L19 6.8l-.75-1.55L16.7 4.5l1.55-.75z"/>
xoay_trai (XOAY_IC, PT:957): <path d="M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8"/><path d="M3 3v5h5"/>
xoay_phai (XOAY_IC, PT:957): <path d="M21 12a9 9 0 1 1-9-9c2.52 0 4.93 1 6.74 2.74L21 8"/><path d="M21 3v5h-5"/>
xoa_ve: <path d="M10 11v6"/><path d="M14 11v6"/><path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6"/><path d="M3 6h18"/><path d="M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"/>
scan_huong (IC_HUONG, PT:930-931): <path d="M13 3H7a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2v-8"/><path d="M15.2 15.4a3.3 3.3 0 1 1-.9-3.6"/><path d="M14.6 9.6l-.3 2.3l2.3.2"/><path d="M19 2.2l.75 1.55l1.55.75l-1.55.75L19 6.8l-.75-1.55L16.7 4.5l1.55-.75z"/>
hoan_tac: <path d="M9 14 4 9l5-5"/><path d="M4 9h10.5a5.5 5.5 0 0 1 5.5 5.5a5.5 5.5 0 0 1-5.5 5.5H11"/>
cau_hinh (IC_GEAR, PT:927-928): <path d="M12.22 2h-.44a2 2 0 0 0-2 2v.18a2 2 0 0 1-1 1.73l-.43.25a2 2 0 0 1-2 0l-.15-.08a2 2 0 0 0-2.73.73l-.22.38a2 2 0 0 0 .73 2.73l.15.1a2 2 0 0 1 1 1.72v.51a2 2 0 0 1-1 1.74l-.15.09a2 2 0 0 0-.73 2.73l.22.38a2 2 0 0 0 2.73.73l.15-.08a2 2 0 0 1 2 0l.43.25a2 2 0 0 1 1 1.73V20a2 2 0 0 0 2 2h.44a2 2 0 0 0 2-2v-.18a2 2 0 0 1 1-1.73l.43-.25a2 2 0 0 1 2 0l.15.08a2 2 0 0 0 2.73-.73l.22-.39a2 2 0 0 0-.73-2.73l-.15-.08a2 2 0 0 1-1-1.74v-.5a2 2 0 0 1 1-1.74l.15-.09a2 2 0 0 0 .73-2.73l-.22-.38a2 2 0 0 0-2.73-.73l-.15.08a2 2 0 0 1-2 0l-.43-.25a2 2 0 0 1-1-1.73V4a2 2 0 0 0-2-2z"/><circle cx="12" cy="12" r="3"/>
(Mini: trang_le / trang_chan / trang_nay / moi_trang cũng ở BO_ICON.lucide_manh PT:950, nếu muốn đồng bộ thanh mini.)
```

Lưu ý khi chép:
- `bieu_tuong.rs` dùng màu cố định trong SVG. Icon thanh công cụ cần 4 màu theo trạng thái: thường `#374151`, bật `#2563eb`, bật ở Crop `#dc2626`, mờ `#c4c7cc`. Có hai cách: đăng ký 4 bản SVG cho mỗi icon, hoặc vẽ trắng rồi `tint`. Dùng `tint` thì phần `fill-opacity .18` vẫn giữ đúng.
- Bộ đọc SVG (resvg) xử lý được cung `a`.
- Icon khác ở PT: menu bar `IC` PT:1360-1366 (app đã chép, bieu_tuong.rs:10-17); thanh dưới PT:1347-1348 (đã có `vua_ngang/vua_cao`); màn trống PT:1239-1241 (đã có `lon_pdf/lon_thu_muc`).

## 18. Thứ tự sửa đề xuất (theo mức người dùng thấy rõ)

1. Thanh công cụ: icon SVG Lucide; bề rộng nút nở theo chữ; chữ 10 px; thanh cao 64/52; khe 1 px; vạch lề 2; màu bật/mờ; Crop đỏ (`thanh_mini.rs`, `thanh_tren.rs`, `thiet_ke.rs`, `bieu_tuong.rs`).
2. Nhóm Nghiêng: −/+ không viền, rãnh 94/60, vạch 0, ô số 44 "0,0°" canh giữa, nút "↺0°", chữ "Nghiêng" (`thanh_tren.rs`, `widget.rs`).
3. Nút chọn: vòng 15 px, chữ chọn đậm, icon công cụ, giữ vòng ở ≤1549, huy hiệu nổi (`widget.rs::tron_huy_hieu`, `thanh_tren.rs`).
4. Dải trắng 6 px dưới thanh; chữ "Đích: "; tab lọc luôn tô nền và đậm (`thanh_tren.rs:215`, `khung_trang.rs:651`, `loc_nghi.rs:1149`).
5. Thanh dưới: số đậm và vạch `#c7cbd1`, vị trí nhóm giữa, nút 28×26 (`khung_trang.rs`).
6. Lưới Nghi, hộp phóng to, các hộp thoại, menu chuột phải, thanh nổi (mục 6, 9-13, 15).
7. Cần người dùng chốt trước khi sửa: 3.1/3.4/3.5 (Danh sách khi trống, Lọc nâng cao), 2.7 (bật sẵn mép Crop), 11.1 (tiêu đề hộp chung toàn app), 11.5 (chữ "Nhớ lựa chọn"), 14 (Cấu hình).

## Câu hỏi còn mở

- Lọc nâng cao: theo PT (thu gọn, có ô tick, nút Áp dụng) hay giữ tự áp + Reset như hiện tại (có test)?
- Kiểu tiêu đề và chân hộp trắng/đậm: chỉ đổi cho màn Xóa ghim hay đổi `giao_dien/khung_hop.rs` cho cả app?
- Crop có bật sẵn 4 dải mép 3 % như PT không?
