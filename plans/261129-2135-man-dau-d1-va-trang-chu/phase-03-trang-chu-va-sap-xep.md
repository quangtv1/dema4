# Phase 3 — Trang chủ mới + chế độ sắp xếp + lưu cấu hình + menu theo thứ tự ô

**Trạng thái: completed (2026-11-29).** Thanh đáy chung đã gắn vào Trang chủ khi gộp nhánh (`chan_trang::ve(ui, true)`); thanh đáy riêng và `CAO_DAY` đã xoá, `TrangChu::ip()` giữ lại để cửa sổ chính đặt IP vào thanh đáy chung.

## Overview
Vẽ lại `app/trang_chu.rs` theo `anh/trang-chu.png` và `anh/trang-chu-sap-xep.png`. Thêm sắp xếp ô, lưu thứ tự vào `CauHinh`, cho menu Chức năng đi theo thứ tự ô, đổi tiêu đề dải đầu. Trang chủ cuộn dọc khi cửa sổ nhỏ. Tên ô mới có từ phase này, nên menu (dựng từ `CAC_O`) cũng đổi tên từ phase này; các test dựa vào tên cũ sửa luôn ở đây. Ưu tiên P2, effort 7h.

## Requirements

### Dải đầu (`homeBand`)
- Nền `#eef4ff` + chấm `#c7d7f5` cách 14 px, viền dưới `#dce5f5`, đệm dọc 26.
- Khối rộng 1100 px, căn giữa:
  - Logo Sao Mai động **bên trái** (giữ `logo_sao_mai::ve` và bấm mở website).
  - Cạnh logo: tiêu đề 22 px đậm `#1e3a8a`, **chữ mới "Bộ công cụ SaoMai-SoHoa hỗ trợ nghiệp vụ số hóa"**.
  - Dưới tiêu đề: "Chọn chức năng để bắt đầu", 13 px `#5b626b` (không đổi).
- Chuỗi cũ "Hỗ trợ nghiệp vụ số hóa tài liệu" chỉ có ở `app/trang_chu.rs:39` (`const TIEU_DE`). Thay ở đúng chỗ đó.
- **Không đổi tiêu đề cửa sổ.** `Man::tieu_de` của Trang chủ là chuỗi khác ("dema4-saomai (Giải pháp số Sao Mai)", `app/mod.rs:79`).
- README.md:3 và `docs/huong-dan/tao-huong-dan.js:108` có câu mô tả "Ứng dụng hỗ trợ nghiệp vụ số hoá tài liệu". Đó không phải tiêu đề Trang chủ nên giữ nguyên.
- Thêm `widget_info` (`Role::Label`) mang chữ tiêu đề mới để test kiểm được.

### Cuộn dọc
- Phần dưới dải đầu nằm trong `ScrollArea::vertical` (`auto_shrink([false, false])`): dòng tiêu đề lưới, lưới ô, Làm tiếp gần đây.
- Dải đầu cố định; thanh đáy là `Panel::bottom`.
- Cửa sổ nhỏ nhất 800×420 giữ nguyên.
- Vị trí ô tính theo toạ độ trong vùng cuộn. Lớp "bóng" khi kéo vẽ theo toạ độ màn hình.

### Lưới ô
- Dòng tiêu đề lưới cao 30:
  - Trái: "Chức năng", 13 px đậm `#374151`.
  - Góc phải: nút bút chì 16 px (`ten.svg`), `Role::Button`, nhãn "Sắp xếp chức năng".
- 10 ô, 5 cột:
  - Khe ngang 12, khe dọc 22.
  - Ô bo 8, viền `#e3e6ea`, cao tối thiểu 92, đệm 14.
  - Ô icon 40 bo 8 ở bên trái; bên phải là tên (13,5 đậm) và 1–2 dòng tóm tắt (11,5 `#6b7280`).
- Ô dùng được:
  - Ô icon nền 16 %, viền 28 % màu nhấn, nét bản đậm.
  - Rê chuột → viền `#2563eb` + bóng nhẹ.
- Ô đang phát triển:
  - Nền `#fbfbfc`; ô icon `#f3f4f6`, nét `#9aa0a6`; tên `#6b7280`.
  - Nhãn vàng "Đang phát triển" ở mép trên phải.
  - Rê chuột không đổi viền.
- Bấm ô:
  - Đổi tên (Bàn giao), Ký số, Đóng gói AIP: mở màn đang phát triển.
  - Scan Canon, Nhaplieu.com: không mở; rê hiện "<tên> đang phát triển".
- Bỏ bong bóng tóm tắt (`bong_bong`, trang_chu.rs:419-429).
- Số cột `so_cot(rong)`: 5 khi đủ chỗ, giảm dần tới 2 khi ô hẹp hơn 170.

### Chế độ sắp xếp
- Bấm bút chì → dòng tiêu đề đổi thành: "**Kéo thả để sắp xếp** hoặc chọn một ô rồi dùng ← → · Esc để thoát" + nút [Mặc định] (viền) + nút [Xong] (xanh, chỗ xanh duy nhất).
- Ô viền đứt `#b6bcc4`, tay nắm 6 chấm `#9aa0a6` ở mép trái. Bấm ô không mở chức năng.
- **Sense:** ở chế độ sửa, **mọi ô** (cả Scan Canon và Nhaplieu.com) dùng `Sense::click_and_drag()`. Chế độ thường giữ như cũ: có màn → `click`, không có màn → `hover` (`trang_chu.rs:118`).
- **Thứ tự tạm:** `TrangChu.thu_tu_tam: Option<Vec<usize>>` (sống cùng `UngDungChinh`, một bản duy nhất, `app/mod.rs:101`).
- **Kéo bằng chuột:**
  - `drag_started` → ghi `keo = Some(KeoO { khoa, truoc: thu_tu_hien_tai })`. Lưu theo **khoá ô**, không theo chỉ số.
  - Trong lúc kéo: ô gần con trỏ nhất (`o_tha`) là chỗ thả, `thu_tu_tam` đổi ngay.
  - Ô đang kéo vẽ thành chỗ trống viền đứt `#7ea2d8`, nền `#f3f6fb`; "bóng" ô đi theo con trỏ ở lớp Tooltip.
  - `drag_stopped` → gửi `DoiThuTu`.
  - **Esc khi đang kéo** → trả về `truoc`, huỷ lần kéo, vẫn ở chế độ sửa.
- **Bàn phím:**
  - Tab tới ô. ← → đổi chỗ với ô bên cạnh (ở biên thì không làm gì), mỗi lần đổi gửi `DoiThuTu`.
  - **Khoá focus:** mỗi ô ở chế độ sửa gọi `ui.memory_mut(|m| m.set_focus_lock_filter(id, EventFilter { horizontal_arrows: true, ..Default::default() }))`, như `TextEdit` của egui. Thiếu bước này thì egui 0.37 tự dời focus theo mũi tên (`egui-0.37.0/src/memory/mod.rs:580-595`) và lần nhấn sau đổi chỗ nhầm ô.
  - Id ô gắn với khoá chức năng, nên focus đi theo ô vừa dời.
- **Thoát:**
  - Esc (khi không kéo) hoặc Xong → thoát; nếu còn thứ tự chưa gửi thì gửi `DoiThuTu`.
  - Mặc định → thứ tự gốc, gửi `DoiThuTu(vec![])`, vẫn ở chế độ sửa.
  - Rời Trang chủ (`chuyen_man`) → tắt chế độ sửa, bỏ `keo`.
- **Không ghi cấu hình trong lúc kéo.** Chỉ ghi khi `drag_stopped`, khi nhấn phím, khi bấm Mặc định, khi bấm Xong.
- **Chuẩn hoá trước khi gửi:** `luu_thu_tu(&[usize]) -> Vec<String>` trả vec rỗng nếu thứ tự bằng mặc định.

### Làm tiếp gần đây (≤ 5 dòng, gộp mọi chức năng)
- Giữ logic `khoi_gan_day` (trang_chu.rs:298-416). Đổi:
  - Ô 30 px dùng icon SVG + màu nhấn của chức năng (thay `logo_cn`).
  - Thêm nhãn xám tên chức năng trước đường dẫn.
- Dòng mất **giữ** chữ đỏ "Không tìm thấy … · Chọn lại…", theo ghi chú thiết kế (Trang chủ giữ cách cũ).
- Lịch sử trống: giữ lưới 6 thông tin.

### Thứ tự lưu
- `CauHinh.tc_thu_tu: Vec<String>`.
- Khoá ô: `dem, tach, muc_luc, boc_tach, xoa_ghim, doi_ten, ky_so, aip, scan_canon, nhaplieu`.

### Menu Chức năng theo thứ tự ô
- "Trang chủ" (icon nhà) luôn đứng đầu.
- Sau đó là các ô có màn, theo `chuan_thu_tu(&cfg.tc_thu_tu)`: 8 mục như hiện nay.
- Scan Canon và Nhaplieu.com không có trong menu.
- Tên lấy từ `CAC_O` (tên mới). Icon giữ `logo_chuc_nang::Logo` như hiện tại.
- Menu đọc `cfg`, nên thứ tự tạm lúc đang kéo không làm menu đổi.

## Related code files
Sửa:
- `dema4_rs/src/app/trang_chu.rs`
  - `TIEU_DE` (dòng 39): đổi chữ.
  - `dai_dau` (188-217): vẽ lại, logo bên trái.
  - `O` (59-66): thêm `khoa`, `icon`, `mau`, `tom` ngắn (chữ theo `O_TC` trong prototype).
  - `CAC_O` (68-79): **tên mới** ở phase này.
  - `vi_tri_o` (221-225): lưới theo `so_cot`.
  - `o_chuc_nang` (240-267): vẽ lại.
  - `TrangChu`: thêm `sua`, `keo: Option<KeoO>`, `thu_tu_tam`.
  - **`ChonTrangChu` (dòng 27):** bỏ `Copy` trong derive, giữ `Clone`, rồi thêm `DoiThuTu(Vec<String>)`. Chỗ dùng `Cell<Option<_>>::take` / `set` và `chon.or(...)` vẫn biên dịch. Các chỗ trong `menu.rs:312,318` và `app/mod.rs:379` nhận theo giá trị.
  - `ve` nhận thêm `thu_tu: &[String]`.
  - Thêm `pub(crate) fn chuan_thu_tu` và `pub(crate) fn ds_menu() -> impl Iterator<(khoa, ten, ChonChucNang)>` cho menu.
- `dema4_rs/src/chung/cau_hinh.rs`
  - Thêm trường `tc_thu_tu` (struct ở dòng 58-91, default ở ~318).
  - Đọc khoá `tc_thu_tu` trong `match k` (~447): tách dấu phẩy, trim, bỏ chuỗi rỗng.
  - Ghi trong `noi_dung` (~583) chỉ khi vec không rỗng.
  - Module này không kiểm khoá nào hợp lệ.
- `dema4_rs/src/app/mod.rs`
  - `Man::TrangChu` (473-481): truyền `&self.cfg.tc_thu_tu`. Nhận `DoiThuTu(v)` → `self.cfg.tc_thu_tu = v; cau_hinh::ghi`.
  - `chuyen_man` (257-275): tắt chế độ sửa.
  - `sau_cau_hinh` (593-602): khi Lưu, giữ `moi.tc_thu_tu = self.cfg.tc_thu_tu.clone()`.
  - `chon_trang_chu` (379-408): thêm nhánh `DoiThuTu`; tách `man_cua(ChonChucNang) -> Man` (382-391) dùng chung với menu.
- `dema4_rs/src/app/menu.rs:179-195`
  - Bỏ mảng `ds` cố định.
  - Dựng danh sách: `(Man::TrangChu, IconMuc::TrangChu, "Trang chủ")`, rồi `trang_chu::ds_menu()` → `(man_cua(cn), IconMuc::Logo(logo_menu(cn)), ten)`.
  - Map Logo giữ như dòng 181-188 cũ.

## Implementation steps
1. Viết test thuần trước, trong `trang_chu.rs`:
   - `chuan_thu_tu`: bỏ khoá lạ / trùng, thêm khoá thiếu vào cuối.
   - `luu_thu_tu`: trả rỗng khi bằng mặc định.
   - `doi_cho_ke`, `di_chuyen`, `o_tha`, `so_cot`.
2. `cau_hinh.rs`: test đọc / ghi, rồi sửa.
3. Bỏ `Copy` của `ChonTrangChu`, build cho sạch.
4. Vẽ dải đầu (chữ mới), vùng cuộn, dòng tiêu đề, lưới ô, chế độ sửa (Sense, khoá focus, kéo, Esc).
5. Sửa khối gần đây.
6. Nối vào `app/mod.rs`, dựng menu từ thứ tự ô.
7. Sửa các test sẵn có đỏ vì tên mới (mục Tests).

## Tests (viết trước; test đỏ ở phase này phải sửa ở phase này)
**Unit**
- `trang_chu.rs`:
  - `chuan_thu_tu_bo_khoa_la_trung_va_them_khoa_thieu`
  - `luu_thu_tu_bang_mac_dinh_thi_rong`
  - `doi_cho_ke_o_bien_khong_doi`
  - `di_chuyen_giu_du_10_o`
  - `o_tha_chon_o_gan_con_tro`
  - `so_cot_5_khi_rong_va_giam_khi_hep`
  - Sửa `o_can_trai_day_hang_moi_xuong_hang` (dòng 475) theo lưới mới.
- `cau_hinh.rs`:
  - `tc_thu_tu_ghi_doc_lai_va_mac_dinh_khong_ghi_khoa`
  - `file_cu_khong_co_tc_thu_tu_la_rong`
  - Test `mac_dinh_hop_le_va_khu_hoi_moi_khoa` (dòng 761): thêm trường mới vào struct literal.

**kittest trong `trang_chu.rs`** (harness 486-503, thêm tham số `thu_tu`)
- `bam_o_tra_dung_chuc_nang` (515-531):
  - Đổi danh sách ô sang tên mới ("Đổi tên (Bàn giao)", "Ký số", "Scan Canon", "Nhaplieu.com").
  - Thêm `get_by_role_and_label(Role::Label, "Bộ công cụ SaoMai-SoHoa hỗ trợ nghiệp vụ số hóa")` và `query_by_label("Hỗ trợ nghiệp vụ số hóa tài liệu").is_none()`.
- `sap_xep_phim_mui_ten_giu_focus_va_doi_cho` (H1):
  - Bấm "Sắp xếp chức năng".
  - Bấm ô "Đếm trang A4" → không có `ChucNang`.
  - Focus "Xóa ghim", nhấn ← **4 lần**, mỗi lần `run_steps(2)`.
  - Lần cuối `DoiThuTu` có `"xoa_ghim"` đứng đầu; ô "Xóa ghim" vẫn có focus (`h.get_by_label("Xóa ghim").is_focused()`).
  - Esc → chế độ thường, bấm ô mở được.
- `sap_xep_keo_chuot_doi_cho_va_esc_huy` (M5/M7):
  - Ở chế độ sửa, gửi `PointerButton` down tại tâm ô "Xóa ghim", `PointerMoved` qua tâm ô "Đếm trang A4", rồi up.
  - Chỉ có **một** `DoiThuTu` (lúc thả), trong đó xoa_ghim đứng đầu.
  - Kéo lần nữa, nhấn Esc trước khi thả → thứ tự trở lại như trước, không có `DoiThuTu` mới.
  - Kéo được cả ô "Scan Canon".
- `sap_xep_mac_dinh_tra_thu_tu_rong`.
- `thu_tu_tu_cau_hinh_ap_vao_vi_tri_o`: `thu_tu = ["xoa_ghim"]` → ô "Xóa ghim" nằm trái nhất ở hàng 1.
- `trang_chu_cuon_khi_cua_so_thap`: harness 800×420 → khối "Làm tiếp gần đây" có trong cây accesskit; cuộn xuống (`MouseWheel`) thì dòng cuối nằm trong khung nhìn.
- `khoi_gan_day_bam_dong_xoa_chon_lai` (534-560): sửa assert vị trí theo bố cục mới; dòng mất vẫn có "Chọn lại…".

**App (`app/tests.rs`)**
- `menu_chuc_nang_doi_man_va_f1_mo_huong_dan` (196-238):
  - Đổi "Ký văn bản" → "Ký số" (dòng 203, 229).
  - Bấm mục menu bằng `get_by_role_and_label(Role::MenuItem, …)`.
  - Các assert về màn làm việc (dòng ~209, ~220) sửa ở phase 4.
- `trang_chu_mo_mac_dinh_va_logo_goc_ve_trang_chu` (394-411): dòng 403 đổi sang ô "Ký số". Phần logo nổi vẫn còn tới phase 4.
- `luu_cau_hinh_giu_thu_tu_o_trang_chu`: đặt `cfg.tc_thu_tu`, mở Cấu hình, Lưu → thứ tự còn nguyên.
- `doi_thu_tu_o_thi_menu_chuc_nang_doi_theo`:
  - `harness_chinh(Man::TrangChu)`, `cfg` trong bộ nhớ (`harness_chinh` đặt `CauHinh::default()`, `app/tests.rs:77`, nên không phụ thuộc file cấu hình test dùng chung).
  - Mở "Chức năng", lấy thứ tự `rect().top()` các `MenuItem` → mặc định.
  - Sắp xếp: focus "Xóa ghim", nhấn ← 4 lần, Xong.
  - Mở lại menu: "Trang chủ" vẫn đầu, "Xóa ghim" ngay sau; `cfg.tc_thu_tu[0] == "xoa_ghim"`.
  - Không có "Scan Canon" / "Nhaplieu.com".
  - Chỉ assert trên `cfg` trong bộ nhớ.

## Success criteria
- [x] Mọi test trên và mọi test sẵn có đều xanh ở cuối phase.
- [x] Menu Chức năng theo đúng thứ tự ô; icon không đổi.
- [ ] (chờ gộp với phase 2: thanh đáy chung) Ảnh `chup_trang_chu` (`DEMA4_ANH=…`, dòng 505-512) giống `anh/trang-chu.png` về bố cục, màu ô, tiêu đề mới, thanh đáy.

## Risks
- **Lưu Cấu hình ghi đè thứ tự** bằng bản sao cũ trong hộp: đã chặn ở `sau_cau_hinh`, có test. Trung bình → đã giảm.
- **Phím mũi tên egui dời focus:** đã khoá bằng `set_focus_lock_filter`, có test 4 lần nhấn. Cao → đã giảm.
- **Ghi file cấu hình nhiều lần:** chỉ ghi ở các mốc rời rạc, không ghi mỗi khung hình khi kéo. Thấp.
- **Hạ phiên bản:** bản cũ bỏ khoá `tc_thu_tu` khi ghi, thứ tự về gốc. Chấp nhận, ghi vào README.
- **Menu và Trang chủ lệch thứ tự:** cả hai dùng `chuan_thu_tu` trên cùng `cfg.tc_thu_tu`, có test. Thấp.
- **File cấu hình test dùng chung** (`cau_hinh.rs:666-669`): test mới chỉ assert `cfg` trong bộ nhớ; harness app tự đặt `CauHinh::default()`. Thấp.
- **Esc** chỉ xử lý khi không có popup / hộp (`egui::Popup::is_any_open`). Thấp.
- **Logo động** luôn xin vẽ lại: test dùng `run_steps` cố định như cũ.
- **Rollback:** revert commit. Khoá cấu hình thừa bị bản cũ bỏ qua.

## Ghi chú thực hiện / lệch so với kế hoạch
- **Thanh đáy chưa đổi:** Trang chủ vẫn dùng thanh đáy cũ. Chỗ gắn thanh đáy chung là một lời gọi duy nhất `self.thanh_day(ui, license)` trong `TrangChu::ve` (`app/trang_chu.rs`, comment "CHỖ GẮN THANH ĐÁY CHUNG", panel `tc_day`). Sau khi gộp phase 2: thay lời gọi này (và xoá `thanh_day` cùng `ip` nếu thanh đáy chung tự lấy IP).
- `TrangChu` không có trường `sua`: chế độ sửa = `thu_tu_tam.is_some()` (một nguồn sự thật).
- Dải đầu là `Panel::top` cố định (cao 128), phần dưới trong `ScrollArea`; chiều cao nội dung cấp bằng `allocate_space` (không dùng widget phủ, để không chặn hover của ô).
- Esc chỉ xử lý ở chế độ sửa và khi không có popup mở. Esc đang kéo: trả `truoc`, `ctx.stop_dragging()`, ở lại chế độ sửa.
- Thoát (Xong / Esc) chỉ gửi `DoiThuTu` nếu thứ tự tạm khác thứ tự đã lưu; mỗi lần dời bằng phím / thả chuột đã gửi ngay.
- `ChonTrangChu` bỏ `Copy`; `ChonChucNang`, `man_cua` (app/mod.rs) dùng chung giữa Trang chủ và menu. `ds_menu(&[String])` nhận thứ tự đã lưu, trả (tên, chức năng) các ô có màn.
- Khối Làm tiếp gần đây: thêm nhãn xám tên chức năng; ô icon dùng icon SVG + màu nhấn. Tiêu đề khối có `widget_info` (Label) để test tìm được.
- `chu_de.rs`: gỡ `allow(dead_code)` của `MauNhan`, `NHAN_*`, `MD_CHU / MD_CHU_PHU / MD_VIEN / MD_VIEN_NHAT / MD_XANH / MD_NEN_RE`. Còn `MD_LINK`, `MD_NEN_DAI`, `MD_CHAM_DAI`, `MD_NEN_DAY` (chưa dùng). `icon_svg::ve_net` đã dùng nên gỡ `allow`.
- `cau_hinh/gui/phan.rs`: thêm `tc_thu_tu: _` vào test liệt kê đủ trường `CauHinh` (trường này sửa ở Trang chủ, không nằm trong hộp Cấu hình).
- Test mới: `chuan_thu_tu_bo_khoa_la_trung_va_them_khoa_thieu`, `luu_thu_tu_bang_mac_dinh_thi_rong`, `doi_cho_ke_o_bien_khong_doi`, `di_chuyen_giu_du_10_o`, `o_tha_chon_o_gan_con_tro`, `so_cot_5_khi_rong_va_giam_khi_hep`, `o_xep_theo_luoi_5_cot_hang_moi_xuong_hang`, `ds_menu_theo_thu_tu_o_va_bo_o_khong_co_man`, `sap_xep_phim_mui_ten_giu_focus_va_doi_cho`, `phim_mui_ten_gui_thu_tu_co_xoa_ghim_dau`, `sap_xep_keo_chuot_doi_cho_va_esc_huy`, `sap_xep_mac_dinh_tra_thu_tu_rong`, `thu_tu_tu_cau_hinh_ap_vao_vi_tri_o`, `trang_chu_cuon_khi_cua_so_thap`; `cau_hinh.rs`: `tc_thu_tu_ghi_doc_lai_va_mac_dinh_khong_ghi_khoa`, `file_cu_khong_co_tc_thu_tu_la_rong`; `app/tests.rs`: `luu_cau_hinh_giu_thu_tu_o_trang_chu`, `doi_thu_tu_o_thi_menu_chuc_nang_doi_theo`.
- Tests Trang chủ có logo động nên dùng `run_steps` cố định thay `run()`.
