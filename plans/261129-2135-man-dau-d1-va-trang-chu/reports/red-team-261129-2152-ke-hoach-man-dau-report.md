# Red-team kế hoạch "Màn đầu D1 + Trang chủ mới" (2026-11-29)

Phạm vi: `plan.md` + `phase-01..06`, đối chiếu code `main` (v2.8.1), egui 0.37.0 trong `~/.cargo/registry`, prototype + ghi chú thiết kế. Không sửa code, không sửa plan.
Quyết định người dùng đã chốt thì chỉ kiểm plan có làm đúng không. Kết quả: plan làm đúng hết. Không có phát hiện nào đòi đổi các quyết định đó.

## Critical

### C1. Điều kiện `man_dau()` gắn vào ô chữ đang gõ: xoá hết đường dẫn là màn nhảy về D1 giữa lúc gõ
- Bằng chứng: cả bốn chức năng đều có `TextEdit` gắn thẳng vào trường mà điều kiện D1 đọc:
  - Đếm `dem_a4/gui/ve.rs:43` (`self.thu_muc`)
  - Tách `tach_van_ban/gui/ve.rs:122` (`self.thu_muc`, có `dang_go_tm` ở :130)
  - Mục lục `muc_luc/gui/dau_vao.rs:114` (`self.file`)
  - Bóc tách `boc_tach/gui.rs:399` (`self.thu_muc`)
  
  Điều kiện trong plan (phase 4) lại đọc đúng các trường đó: `thu_muc.trim().is_empty() && …`; Đếm thì `chua_mo()` (`trang_thai.rs:8-10`).
- Ảnh hưởng: ở màn làm việc, người dùng Ctrl+A rồi Backspace để dán đường dẫn mới. Khung hình sau là D1: ô nhập biến mất, mất focus, không dán được. Điều này trái với câu "Ở màn làm việc vẫn gõ được" ở Risks của phase 4.
  - Đếm nặng nhất: đã có bảng kết quả (`dong` không rỗng) mà xoá ô thì cũng rơi về D1, bảng bị che.
  - Bóc tách: đã có `files` hay kết quả thì cũng rơi về D1.
- Sửa plan: D1 chỉ dựa vào trạng thái đã chốt, không dựa vào chữ đang gõ.
  - Tách: `thu_muc.trim().is_empty() && !dang_go_tm && bang.is_none() && chay.is_none() && xem_truoc.thu_muc.is_empty()`.
  - Đếm: thêm `self.dong.is_empty() && self.so_pdf.is_none()`. Không dùng lại nguyên `chua_mo()`, vì `tha_vao` đang dùng hàm đó.
  - Bóc tách: thêm `self.files.is_empty() && self.quet.is_none()`.
  - Mục lục: thêm `self.doc_nen.is_none()`.
  - Cả bốn: thêm điều kiện "ô nhập không có focus" (lưu cờ `dang_go` như Tách).
  - Thêm test kittest: ở màn làm việc, focus ô, xoá hết chữ → vẫn còn ô nhập, không thấy "Đầu vào:".

## High

### H1. Phím ← → của egui 0.37 tự chuyển focus, nên sắp xếp ô bằng phím sẽ chạy loạn
- Bằng chứng: `egui-0.37.0/src/memory/mod.rs:585-593`. Khi phím mũi tên không bị `EventFilter` của widget đang focus chặn lại, `begin_pass` đặt `FocusDirection::Left/Right`. Cuối khung hình, focus nhảy sang widget nằm bên trái / phải theo **vị trí cũ**.
- Ảnh hưởng: nhấn ← lúc đang ở "Xóa ghim": ô đổi chỗ, nhưng focus lại nhảy sang ô bên cạnh (Bóc tách). Lần nhấn sau đổi chỗ nhầm ô. Test `doi_thu_tu_o_thi_menu_chuc_nang_doi_theo` (nhấn ← 4 lần, mong `tc_thu_tu[0] == "xoa_ghim"`) sẽ đỏ.
- Sửa plan: ở chế độ sửa, mỗi ô gọi `ui.memory_mut(|m| m.set_focus_lock_filter(id, EventFilter { horizontal_arrows: true, ..Default::default() }))`, theo cùng cách `TextEdit` của egui. Thêm unit / kittest kiểm focus vẫn ở ô vừa dời.

### H2. Xóa ghim: `phim()` vẫn chạy ở D1, nuốt Tab và bỏ focus, nên D1 Xóa ghim không dùng được bàn phím
- Bằng chứng:
  - `xoa_ghim/gui.rs:864-867`: `phim` chạy trước chỗ rẽ nhánh. Plan giữ nguyên ("các hộp + `phim` + `tha_vao`").
  - `gui.rs:971` `consume_key(NONE, Tab)`.
  - `gui.rs:1016-1023`: khi có Tab thì `surrender_focus`, kể cả lúc `!dang_mo()`. Mũi tên, Home/End, R, `[` `]` cũng được xử lý.
- Ảnh hưởng: không Tab tới dòng Gần đây, nút Đầu vào hay link Hướng dẫn được. Prototype ghi rõ "dòng là button, Tab tới được, × hiện khi focus". Màn Xóa ghim không đạt yêu cầu này.
- Sửa plan: ở D1 (`!dang_mo()`) chỉ xử lý Ctrl+O, Ctrl+Shift+O và F1 (tách hàm `phim_man_dau`). Hoặc gọi `phim` chỉ khi `dang_mo()`. Thêm kittest: D1 Xóa ghim, nhấn Tab → focus vào nút "Mở thư mục".

### H3. Plan sót test đang có sẽ đỏ, nên cổng "test xanh" của từng phase sai
- `giao_dien/gan_day.rs:324` `them_giu_5_moi_nhat_gop_trung_dua_len_dau`: đang assert Tách giữ đúng 5 mục. Với 10 / chức năng thì đỏ ở **phase 1**. Plan chỉ thay test ở :341 và :355.
- `xoa_ghim/gui/tests.rs:1139-1142` (`nut_thuc_hien_hien_so_file_can_chay`): khi chưa mở thì cần thấy nút thanh công cụ "Thực hiện (0)". D1 ẩn thanh công cụ nên đỏ ở **phase 4**.
- `app/tests.rs:203,229` (menu có "Ký văn bản") và `:403` (ô "Ký văn bản"): phase 3 đã dựng menu và ô từ `CAC_O` với tên mới, nên đỏ **từ phase 3**. Plan lại xếp việc sửa vào phase 5.
- `app/tests.rs:183` `get_by_label("Duyệt nhãn")`: chỉ xanh khi tên bước trong Cách làm là label có accesskit. Nhưng nếu tên bước là label thì ở Đếm, bước 1 "Chọn thư mục" trùng nhãn với nút "Chọn thư mục" (bảng chữ trong ghi chú thiết kế), và `get_by_label` sẽ panic vì nhiều kết quả.
- Sửa plan:
  - Phase 1: thêm test :324 vào danh sách sửa.
  - Phase 4: thêm test :1139 (đổi sang assert D1).
  - Đưa việc sửa tên ở `app/tests.rs` lên phase 3.
  - Phase 2: chốt rõ chỗ nào có nhãn accesskit (bước = Label, nút = Button) và test dùng `get_by_role_and_label`.

### H4. Phase 2 và phase 4 cùng sửa khối `id_ve_trang_chu`, nên giữa hai phase logo nổi bấm không còn tác dụng
- Bằng chứng:
  - Phase 2: "Sau khi vẽ (thay khối `id_ve_trang_chu`, dòng 542-545) xử lý `chan_trang::lay_viec`".
  - Phase 4 mới xoá `logo_goc` (`gioi_thieu.rs:329-348`).
  - Test `app/tests.rs:394-411` bấm logo "Trang chủ" để về Trang chủ.
- Ảnh hưởng: sau phase 2, logo vẫn vẽ và vẫn đặt cờ, nhưng app không đọc cờ nữa. Test đỏ ở phase 2 và phase 3.
- Sửa plan: phase 2 **thêm** xử lý `chan_trang::lay_viec` và giữ khối `id_ve_trang_chu`. Phase 4 xoá cả hai thứ cũ cùng lúc.

## Medium

### M1. App chọn có bọc `CentralPanel` hay không **trước khi** `ve()` nhận việc nền, nên khi trạng thái đổi sẽ có một khung hình vẽ sai lớp
- Bằng chứng:
  - Phase 4: `if self.tach.man_dau() { ve(ui) } else { CentralPanel… }`.
  - Nhưng `chon_tm` / `chon_file` chỉ được nhận **bên trong** `ve`: Tách `du_lieu.rs:252-262` gọi ở `ve.rs:49`; Mục lục `gui.rs:486-494` gọi ở `gui.rs:569`.
- Ảnh hưởng: khung hình nhận kết quả hộp chọn, app đã quyết định "D1, không bọc", nhưng `ve` lại vẽ màn làm việc thẳng lên `ui` gốc (không lề, không nền `NEN`). Màn nháy một khung. Ở kittest dễ thành test chập chờn.
- Sửa plan: chọn một trong hai cách.
  - Tách phần nhận nền thành `pub fn nhan_nen(&mut self, ctx)` cho app gọi trước khi xét `man_dau()`.
  - Hoặc để mỗi chức năng tự bọc `CentralPanel` của mình, và app luôn gọi `ve(ui)` trên `ui` gốc, như Đếm và Xóa ghim đang làm.

### M2. Rẽ nhánh sớm bỏ qua hộp thoại / toast ở cuối `ve`
- Bằng chứng:
  - Tách `ve.rs:94-103`: `ve_bao_noi`, `hop_phan_tich_lai`, `hop_tach`. Toast "Đã xoá cache" (`du_lieu.rs:577`) có thể bật lúc Tách đang ở D1 qua Cấu hình cửa sổ nhỏ.
  - Mục lục `gui.rs:628-631` (`cac_hop`).
  - Bóc tách `gui.rs:323-341` (`cac_hop`, `hop_license`).
  - Đếm `popup_xong`.
- Sửa plan: rẽ nhánh chỉ bọc **phần vẽ khung làm việc**, phần đuôi vẫn chạy. Ghi rõ điều này ở bảng "Chỗ rẽ nhánh".

### M3. Bỏ giới thiệu ở `bang.rs:90-99` / `luoi.rs:31-35` để lại màn trắng **lâu dài**, không phải "thoáng qua"
- Bằng chứng:
  - Đếm `chay.rs:16-22`: thư mục không tồn tại thì `return`, `so_pdf = None`, nên `nhac = None` và không vẽ gì.
  - Tách: đường dẫn gõ sai thì `xem_truoc.thu_muc` rỗng mãi.
- Sửa plan: thay giới thiệu bằng một dòng nhắc, theo kiểu `nhac` sẵn có. Ví dụ "Thư mục không tồn tại — chọn lại" (Đếm) / "Chưa đọc được thư mục" (Tách). Không để trống.

### M4. Bộ lọc Gần đây nhớ "File" trong egui memory sẽ thành danh sách rỗng khi số file về 0
- Bằng chứng: phase 2 lưu bộ lọc ở memory temp theo `cn`, và chỉ vẽ bộ lọc khi `can_bo_loc(n_tm, n_file)`.
- Ảnh hưởng: × hết dòng file khi đang lọc "File" thì bộ lọc ẩn đi nhưng lọc vẫn áp, nên danh sách trống mà không có lối thoát.
- Sửa plan: khi `!can_bo_loc` hoặc nhóm đang lọc có 0 mục thì coi như "Tất cả". Thêm vào test `gan_day_10_dong_moi_nhat_bo_loc_va_dong_mat`.

### M5. Ô Trang chủ: `Sense` hiện tại không cho kéo / focus ở chế độ sửa
- Bằng chứng: `trang_chu.rs:118` dùng `Sense::click()`; Scan Canon / Nhaplieu dùng `Sense::hover()` nên không nhận focus được. `drag_started` cần `Sense::drag`.
- Sửa plan: ở chế độ sửa, mọi ô (cả 2 ô không có màn) dùng `Sense::click_and_drag()`. Lưu `keo` theo **khoá ô** chứ không theo chỉ số. Thêm kittest kéo chuột (pointer down / move / up) cho `o_tha`: hiện chỉ có test phím.

### M6. Trang chủ không cuộn được, cửa sổ nhỏ nhất bị mất ô / Gần đây
- Bằng chứng: `trang_chu.rs:107-139` vẽ bằng painter, không có `ScrollArea`. Phase 6 kiểm 800×420. Lưới 2–3 cột × 92 + 22 với 10 ô đã vượt chiều cao, trước khi tính tới Gần đây.
- Sửa plan: bọc phần dưới dải đầu trong `ScrollArea::vertical`. Hoặc ghi rõ chấp nhận và nêu cỡ tối thiểu.

### M7. Ghi cấu hình mỗi lần đổi chỗ khi đang kéo; thứ tự trùng mặc định vẫn ghi khoá
- Bằng chứng: phase 3 gửi `DoiThuTu` mỗi lần đổi, app gọi `cau_hinh::ghi` (`cau_hinh.rs:697-708`: rename + bỏ / đặt Hidden trên Windows) nhiều lần cho một lần kéo. Esc không huỷ được lần kéo.
- Sửa plan:
  - Thứ tự tạm lưu trong `TrangChu`. Chỉ gửi `DoiThuTu` lúc `drag_stopped`, lúc nhấn phím, Mặc định hoặc Xong.
  - Esc khi đang kéo thì trả về thứ tự trước lúc kéo.
  - Sau `chuan_thu_tu`, nếu thứ tự bằng mặc định thì lưu vec rỗng.

### M8. "Không còn trên máy" chỉ vẽ bằng painter, test không tìm được
- Bằng chứng: hiện chữ này chỉ là tooltip (`lich_su_mo.rs:131`). Plan test "Dòng mất có 'Không còn trên máy'".
- Sửa plan: `widget_info` của dòng mất đặt nhãn "<tên> — Không còn trên máy" (hoặc một Label riêng). Ghi rõ trong phase 2.

### M9. `ChonTrangChu` derive `Copy` nên thêm `DoiThuTu(Vec<String>)` không biên dịch được
- Bằng chứng: `trang_chu.rs:27`.
- Sửa plan: bỏ `Copy` (các chỗ dùng `Cell<Option<_>>` vẫn chạy với `take`). Hoặc dùng `DoiThuTu(Vec<u8>)` chứa chỉ số `CAC_O`.

## Low

- **L1. Nét icon:** SVG cố định `stroke-width="1.25"`, trong khi prototype gọi `ic(k, s, sw)` với 1.2–1.6 (`ic('thu_muc',15,1.6)`, `ic(b.ic,15,1.4)`). Icon 15–16 px sẽ mảnh hơn ảnh. Sửa: cho `svg_mau` nhận tham số độ dày nét (thay chuỗi), hoặc chấp nhận và ghi lại.
- **L2. Dấu Sao Mai:** có thể vẽ bằng `Painter::image(tex, rect, uv)` cắt UV từ texture `logo-sao-mai.png` đã nạp, không cần asset mới (YAGNI). Nếu muốn nét sắc ở 17 px thì giữ PNG riêng, cũng được.
- **L3. Kiểm "mất" 50 đường dẫn tuần tự:** `gan_day.rs:288-300` kiểm tuần tự. Ổ mạng UNC chết trên Windows có thể treo lâu, trong lúc đó `mat` rỗng nên dòng mất vẫn bấm được và chức năng báo lỗi. Đề xuất: kiểm trước các dòng của chức năng đang mở, hoặc kiểm song song.
- **L4. Test dùng chung file cấu hình tạm:** `cau_hinh.rs:666-669` dùng một file cho cả tiến trình test. Test mới ghi `tc_thu_tu` có thể làm test khác (dùng `UngDungChinh::default()`, cấu hình đọc từ file) thấy thứ tự lạ. Sửa: test thứ tự tự đặt `cfg` và xoá khoá khi xong, hoặc chỉ assert trên `cfg` trong bộ nhớ.
- **L5. Nhãn trùng "Trang chủ":** link thanh đáy và mục menu cùng nhãn khi menu mở trên Trang chủ. Test menu dùng `get_by_role_and_label(Role::MenuItem, …)`.
- **L6. Lớp phủ "Thả để mở":** bật cả ở màn đang phát triển và ở Mục lục khi kéo thư mục (app không nhận). Chỉ bật khi chức năng nhận được loại đó, và đổi chữ theo chức năng.
- **L7. Đếm D1 dùng `rfd::pick_folder` đồng bộ** (như `bang.rs:95`), nên trên Windows giao diện đứng trong lúc chọn. Ba chức năng kia dùng `chon_thu_muc_nen`. Nên dùng cùng cách.
- **L8. Hướng dẫn ở màn đang phát triển:** link mở tab Đếm (`tab_huong_dan`, `mod.rs:154`). Chấp nhận hoặc ghi rõ.
- **L9. Tiêu đề cửa sổ:** "Đổi tên (Bàn giao) (Giải pháp số Sao Mai)" có hai cặp ngoặc liền nhau. Nên viết "Đổi tên (Bàn giao) — Giải pháp số Sao Mai", hoặc hỏi người dùng.
- **L10. Số dòng / chú thích trong plan lệch nhẹ:**
  - Bóc tách `gui.rs:73` là trường struct, không phải điều kiện.
  - "Nguồn khác" là ComboBox ở `gui.rs:~389-397`, không ở 384-395.
  - Mục lục 138-141 là trường struct.
  - Không sai về ý.
- **L11. Bản 2.9.0:** nhớ commit cả `Cargo.lock` khi đổi `version`.
- **L12. Prototype và quyết định người dùng (ghi chú, không cần đổi):**
  - Ảnh `trang-chu.png` không có menu Tệp tin, nhưng app hiện có. Plan giữ, đúng quyết định "menu không đổi".
  - Ảnh `xoa-ghim-d1.png` có nút ^. Plan ẩn, đúng quyết định.

## Đã kiểm, không phải vấn đề
- **Chuyển `icon_svg.rs` an toàn:** macro dùng `env!("CARGO_MANIFEST_DIR")` (`icon_svg.rs:19`). Loader cài ở `bieu_tuong.rs:170` (`cai_giao_dien`). Có đúng 13 file dùng `icon_svg`, khớp plan.
- **Khoá icon mới:** không trùng asset cũ, trừ `chay`. Plan đã đổi khoá đó thành `chay_net`.
- **Cấu hình hai chiều:** `phan_tich` bỏ qua khoá lạ (`cau_hinh.rs:447+`). Bản cũ đọc file mới không lỗi, chỉ mất thứ tự ô.
- **`gan_day`:** bản cũ đọc file mới ≤ 50 mục. Bản mới đọc file 2.8.1 đủ mục.
- **Test cách ly:** test không đụng dữ liệu thật (`thu_muc_nguoi_dung` có nhánh `cfg!(test)`, `DanhSach::mac_dinh` chạy trong bộ nhớ).
- **Hiệu năng:** `ghi_khi_mo` kiểm 1 lần / giây và chỉ ghi khi đường dẫn đổi. `muc_gan_day` rẻ. `dat_du_lieu` clone ≤ 50 mục mỗi khung hình, bỏ qua được.
- **`sau_cau_hinh`:** chặn ghi đè `tc_thu_tu` đúng chỗ (`mod.rs:593-602`). `phan::khac` so theo tab nên không coi thứ tự ô là "chưa lưu".

## Status
DONE_WITH_CONCERNS. Plan theo đúng mọi quyết định người dùng, nhưng có 1 lỗi Critical (D1 gắn vào chữ đang gõ) và 4 lỗi High (phím mũi tên egui, Tab của Xóa ghim, test sót, xung đột phase 2/4). Cần sửa plan trước khi làm.

## 5 việc phải sửa trước
1. **C1:** điều kiện `man_dau()` dựa vào trạng thái đã chốt, không dựa vào chữ đang gõ (thêm `dang_go`, `dong` / `files` / `xem_truoc` / `doc_nen`). Thêm test xoá ô ở màn làm việc.
2. **H1:** `set_focus_lock_filter(horizontal_arrows)` cho ô ở chế độ sửa. Nếu thiếu, sắp xếp bằng ← → của egui 0.37 sai.
3. **H2:** D1 Xóa ghim không gọi `phim()` đầy đủ, chỉ nhận Ctrl+O, Ctrl+Shift+O và F1, để Tab / focus chạy được.
4. **H3 + H4:** thêm vào plan các test sẽ đỏ (`gan_day.rs:324`, `xoa_ghim/gui/tests.rs:1139`, `app/tests.rs:203/229/403` ở phase 3). Phase 2 giữ khối `id_ve_trang_chu` tới phase 4.
5. **M1 + M2:** app nhận việc nền trước khi xét `man_dau()` (hoặc chức năng tự bọc panel). Rẽ nhánh chỉ bỏ phần vẽ, giữ hộp thoại / toast ở đuôi `ve`.

## Câu hỏi còn mở
- Ở D1, có cần ô gõ / dán đường dẫn (Đếm / Tách / Bóc tách) không, hay chấp nhận như prototype? Plan đã chấp nhận. Sau khi sửa C1, ô gõ ở màn làm việc vẫn còn.
- Trang chủ ở cửa sổ nhỏ: cuộn (M6) hay đặt cỡ cửa sổ tối thiểu lớn hơn?
