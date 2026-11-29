# Ghi chú thiết kế — màn đầu các chức năng (prototype)

File: `prototype-man-dau.html` (một file, không cần mạng; logo Sao Mai nhúng base64). Ảnh 1600×900: `anh/*.png`.
Chuyển màn: `#trang-chu` (mặc định khi không có hash), `#dem` `#tach` `#muc-luc` `#boc-tach` `#xoa-ghim` `#xoa-ghim-trong` `#dang-phat-trien` (+ `#dang-phat-trien-ky`, `#dang-phat-trien-aip`).
Thanh "Prototype:" ở thanh tiêu đề chỉ để xem mẫu, app không có. Bên phải có "Phương án: A B C D"; hoặc thêm hậu tố vào hash: `#xoa-ghim/b`, `#dem/c`… Phương án được nhớ khi chuyển chức năng (link, menu Chức năng, logo). Mặc định A. Trang chủ không đổi theo phương án.
`?keo=1` mở sẵn lớp phủ kéo thả (B, C, D) để chụp ảnh. Thêm `?menu=cn` (hoặc `tep`, `tg`) vào URL để mở sẵn menu khi chụp ảnh.

## Quyết định
- Giữ nguyên bảng màu, chữ, nút, thanh menu của prototype Xóa ghim đã chốt: chữ #1f2328, chữ phụ #6b7280, viền #dcdfe3/#e3e6ea, xanh #2563eb, link #1f5fbf, nền dòng khi rê #eef4fc; Segoe UI/Inter 12,5px; nút `.run`/`.btn` bo 3px. Không dùng gradient, không emoji.
- Bố cục một cột rộng 880px, căn trái trong khối căn giữa: đầu trang (ô icon 52px nền #eef4ff, tên 20px, mô tả ≤ 2 dòng, link "Hướng dẫn" bên phải) → 3 bước → Gần đây. Vừa 1600×900, không cần cuộn với 5 + 5 dòng.
- **3 bước thành một khung ngang** (thay 3 thẻ nhiều chữ): mỗi bước có số tròn, icon nét, tên 2–4 chữ, gợi ý ≤ 10 chữ. Bước 1 rộng hơn (1,5fr), nền xanh rất nhạt, số tô xanh = việc cần làm ngay; chứa nút thật trong ô viền đứt (cũng là vùng kéo thả, sáng lên khi kéo file vào cửa sổ). Mũi tên tròn nhỏ ở mép giữa các bước.
- **Gần đây**: nhóm "Thư mục" / "File" (ẩn nhóm rỗng), tối đa 5 dòng. Dòng cao 42px: icon (thư mục vàng #E5A82B / tờ giấy kèm đuôi file, như `lich_su_mo.rs`), tên đậm, đường dẫn mờ cắt "…", tình trạng, thời gian tương đối căn phải, × hiện khi rê hoặc focus. Đường dẫn đầy đủ ở tooltip.
- Tình trạng: chữ đúng định dạng app sinh ra (`muc_gan_day` của từng chức năng). Có `xong/tong`: đang dở → thanh 3px xanh dương; có lỗi → thanh cam; xong hết → dấu ✓ xanh (tt_xong), không vẽ thanh, cho đỡ rối.
- Dòng mất: mờ 45%, chữ nghiêng "Không còn trên máy", không bấm mở được, vẫn bỏ được bằng ×.
- Trống (`#xoa-ghim-trong`): khung viền đứt, icon đồng hồ, "Chưa có thư mục hay file nào" + một câu giải thích.
- Đang phát triển: nhãn vàng "ĐANG PHÁT TRIỂN" cạnh tên; icon và 3 bước mờ 50%, nút bị tắt; thay Gần đây bằng ô ghi chú, có link sang 2 chức năng đang phát triển còn lại và Bóc tách dữ liệu.
- Truy cập: chữ phụ #6b7280 trên nền trắng đạt 4,8:1; có viền focus 2px #2563eb cho mọi nút/dòng; dòng là `<button>` (Tab tới được, × hiện khi focus); `aria-label` cho × ("Bỏ … khỏi lịch sử"), progressbar có aria; tôn trọng `prefers-reduced-motion`.

## Phương án màn đầu chức năng (A · B · C · D)
Lý do: người dùng thấy khối Mở file ở A "nổi quá". B, C, D không còn nút xanh đặc; nút mở dùng kiểu nút thanh công cụ của Xóa ghim (26px, nền #f6f7f8, icon thư mục vàng / tờ PDF). Xanh chỉ còn ở số "1" viền xanh (B), link Hướng dẫn và mục đang chọn. B, C, D kéo thả vào bất cứ đâu trong cửa sổ; lớp phủ viền đứt xanh chỉ hiện khi đang kéo.

| | Bố cục | Được | Chưa được |
|---|---|---|---|
| **A — Nổi** (cũ) | 3 bước trong khung, bước 1 rộng, nền xanh nhạt, nút xanh đặc, ô kéo thả viền đứt | Người mới thấy ngay việc cần làm | Khối mở chiếm mắt, lấn danh sách Gần đây; lặp lại mỗi lần vào |
| **B — Nhẹ** | 3 bước bằng nhau trên 1 hàng kẻ mảnh, không khung; bước 1 có nút viền nhỏ + chữ kéo thả rất nhỏ | Gần A nhất, đổi ít; vẫn đọc được 3 bước | Nút mở nằm lẫn trong bước; Gần đây chỉ hơi nổi hơn A |
| **C — Danh sách là chính** | Đầu trang → 1 dòng mảnh "1 → 2 → 3" → thanh "Gần đây … [Mở thư mục] [Mở file PDF]" → danh sách | Yên nhất; người làm thường xuyên vào là bấm dòng để làm tiếp; nút mở ở đúng chỗ như thanh công cụ; khi trống thì khung trống chỉ cách mở | Người mới chỉ thấy 3 bước dạng 1 dòng (phải đọc Hướng dẫn nếu cần chi tiết) |
| **D — Ô đầu vào + cột Cách làm** | Hàng "Đầu vào: [ô chọn/kéo thả…] [nút]" giống thanh Đầu vào của Xóa ghim; dưới là Gần đây; cột phải hẹp "Cách làm" 3 bước dọc | Quen với màn làm việc (ô Đầu vào); vừa giữ hướng dẫn đủ chữ vừa không lấn | Rộng hơn (1040px), hai cột; ô đầu vào trông như ô nhập nhưng thực ra là nút; nhiều việc hơn khi làm bằng egui |

**Khuyên dùng: C.** Lý do: phần lớn lượt mở màn đầu là để làm tiếp việc cũ, nên danh sách Gần đây là thứ cần thấy trước. Nút mở vẫn ở ngay trên danh sách, cùng kiểu với thanh công cụ đã chốt. 3 bước rút thành 1 dòng là đủ, vì chi tiết đã có ở Hướng dẫn. Khi lịch sử trống, khung trống ghi rõ cách mở nên người mới vẫn biết làm gì. Nếu muốn giữ hướng dẫn đủ chữ cho người mới, chọn D.
Ảnh: phương án A là `anh/<màn>.png`; B / C / D là `anh/<màn>-b.png`, `-c.png`, `-d.png` (ví dụ `anh/xoa-ghim-c.png`).

## Đã chốt: D1 (mặc định)
- Mở chức năng mà không có hậu tố, hoặc với `/d`, đều ra **D1**. Vẫn xem được các phương án khác bằng `/a`, `/b`, `/c`, `/d2`, `/d3`. Phương án đang chọn được nhớ khi chuyển chức năng.
- **Gần đây:** gộp Thư mục và File thành **một danh sách tối đa 10 mục mỗi chức năng** (người dùng chốt 10), xếp mới nhất lên đầu. Mọi kiểu dòng giữ như cũ: icon, tên, đường dẫn, tình trạng, thời gian, nút ×, dòng mất.
  - Chọn một danh sách gộp thay cho "10 thư mục + 10 file" vì 4/5 chức năng chỉ có một loại; gộp thì không tốn hai tiêu đề nhóm.
  - Chức năng có cả hai loại (Xóa ghim) có thêm bộ lọc nhỏ "Tất cả 10 · Thư mục 5 · File 5". Nút đang chọn dùng nền xám, không dùng xanh.
  - Dữ liệu mẫu đúng 10 dòng (1 dòng mất, mờ). 10 dòng vừa khung 1600×900 nên bỏ kẻ mép dưới; vùng danh sách chỉ cuộn khi cửa sổ thấp hơn. Bấm × thì còn 9 dòng; app chỉ lưu 10 nên không có mục cũ hơn để kéo lên.
  - Trạng thái trống ghi "tối đa 10 mục gần nhất".
- **Thanh đáy:** chép từ Trang chủ (Website · Email | Tên PC · MAC · IP · Phiên bản 2.8.1), có ở mọi màn chức năng D1.
- **Về Trang chủ — ĐÃ CHỐT: footer (đầu trái thanh đáy).** Dấu Sao Mai + "Trang chủ" đứng trước "Website", ngăn bằng vạch như các mục khác của thanh đáy. Đây là mặc định; ở Trang chủ nút ở trạng thái "đang ở đây".
  - Nút menu giữ chữ gốc "Chức năng ▾"; không dùng breadcrumb.
  - Toggle trên thanh prototype vẫn giữ để so sánh; mục "Đáy (chốt)" đứng đầu.
  - Ảnh: `anh/trang-chu.png`, `anh/<màn>-d1.png` (= `-d.png`).
  - Các kiểu dưới đây là lịch sử để so sánh.
- (Lịch sử) **Về Trang chủ:** bỏ ý tưởng một nút logo riêng. Thanh prototype có toggle "Về Trang chủ:", hoặc thêm `&ve=…` vào hash; lựa chọn được nhớ. Lúc đó mặc định là ket-hop; nay đã chốt footer. Áp dụng cho mọi màn và mọi phương án.

| Kiểu | Cách làm | Được | Chưa được |
|---|---|---|---|
| phai (cũ) | Dấu Sao Mai + "Trang chủ" ở đầu phải thanh menu | Luôn thấy | Thêm một nút lẻ; người dùng thấy chưa hợp lý |
| footer (cũ) | Dấu Sao Mai + "Trang chủ" ở đầu trái thanh đáy | Gọn | Dễ bị bỏ qua; màn làm việc không có thanh đáy |
| breadcrumb | Trên tên chức năng: "[S] Trang chủ › Xóa ghim" (12px mờ; "Trang chủ" là link) | Quen thuộc; cho biết đang ở đâu | Chỉ có ở màn đầu; màn làm việc phải dùng menu |
| chuc-nang | Nút "Chức năng ▾" đổi thành "[icon] Xóa ghim ▾" (ở Trang chủ: "[S] Trang chủ ▾"). Danh sách: Trang chủ (dấu Sao Mai), kẻ, 5 chức năng có icon, kẻ, 5 chức năng đang phát triển | Một chỗ vừa cho biết đang ở đâu, vừa chuyển chức năng, vừa về nhà; có ở mọi màn kể cả màn làm việc; không thêm nút | Phải mở menu mới thấy đường về Trang chủ |
| **ket-hop** | breadcrumb + chuc-nang | Màn đầu có link về nhà thấy ngay; màn làm việc vẫn có menu | Hai lối cùng đi một chỗ (chấp nhận được, vì mỗi lối nằm ở một tầng) |

  - Lúc đó khuyên dùng ket-hop; người dùng đã chọn footer. Không thêm nút lẻ nào. Thanh menu thì luôn cho biết "đang ở đâu" và là lối chuyển chức năng, về nhà ở mọi màn. Breadcrumb ở dải đầu làm đường về Trang chủ thấy ngay trên màn đầu, đúng chỗ người dùng nhìn tên chức năng.
  - Ảnh:
    - `anh/trang-chu-ve-{breadcrumb,chuc-nang,ket-hop}.png` và `anh/xoa-ghim-d1-ve-{…}.png`
    - Menu mở: `anh/xoa-ghim-d1-ve-ket-hop-menu.png`, `anh/trang-chu-ve-ket-hop-menu.png`
    - `trang-chu.png`, `xoa-ghim-d1.png`, `dang-phat-trien-d1.png` (= `-d.png`) là kiểu ket-hop
    - Kiểu cũ: `-logo-phai` / `-logo-footer`
  - Hình dấu Sao Mai cắt từ `logo-sao-mai.png` (chữ S + ngôi sao); nếu làm thật thì nên lưu thành asset riêng.
- **Nền ô icon chức năng dùng được đậm hơn:** ở Trang chủ, 5 ô icon chức năng dùng được tô màu nhấn riêng của từng chức năng.
  - Nền ~16% màu nhấn (hex alpha `29`), viền ~28% (`47`), nét icon dùng bản đậm của màu nhấn:
    - Đếm #0b5c71
    - Tách #45379f
    - Mục lục #11652f
    - Bóc tách #8a4006
    - Xóa ghim #174a96
  - 5 ô "Đang phát triển" giữ nền xám nhạt, icon xám, nên khác biệt giữa dùng được và chưa dùng được rõ hơn. Nét icon đậm trên nền 16% đạt tương phản ≥ 3:1 (yêu cầu cho thành phần đồ hoạ).
  - Ô icon 60px ở dải đầu D1 dùng cùng cách tô (thay nền trắng); màn đang phát triển vẫn nền trắng, nét xám.
- **Đổi tên chức năng** (theo người dùng): "Chuẩn hoá tên" → **Đổi tên (Bàn giao)**, "Ký văn bản" → **Ký số**, "Scan tài liệu" → **Scan Canon**, "Nghiệm thu DA" → **Nhaplieu.com**. Đổi ở mọi chỗ: ô Trang chủ, menu Chức năng, màn đang phát triển, chip, ghi chú. Tóm tắt và bước cũng viết lại theo tên mới. Icon mới: `quet` (máy scan), `web` (quả địa cầu). Khối Trang chủ nới ra 1100px để tên "Đổi tên (Bàn giao)" không xuống dòng.
- Bỏ khoảng trống thừa giữa dải đầu và hàng Đầu vào.
- Ảnh D1: `anh/<màn>-d1.png` (= `-d.png`). Ảnh A chụp lại là `anh/<màn>-a.png`. Các ảnh `anh/<màn>.png` không có hậu tố là bản A cũ, chụp khi A còn là mặc định.

## Phương án D — 3 kiểu header (D1 · D2 · D3)
Người dùng chọn D và muốn header nổi hơn. Chỉ đổi D; A, B, C giữ nguyên. Chọn bằng `#<màn>/d1`, `/d2`, `/d3`. Viết `/d` thì ra kiểu khuyên dùng (D2). Thanh prototype: A B C D1 D2 D3.
Mỗi chức năng có một màu nhấn đã làm dịu, dùng cho nét icon, nền nhạt và viền nhạt:
- Đếm: #0e7490
- Tách: #5b4bc4
- Mục lục: #15803d
- Bóc tách: #b45309
- Xóa ghim: #1f5fbf
- Chức năng đang phát triển: xám #6b7280

Ở cả 3 kiểu, tên chức năng 22–23px. Hàng Đầu vào và ≥ 4 dòng Gần đây vẫn thấy ở 1600×900 (xem ảnh).

| Kiểu | Cách làm | Được | Chưa được |
|---|---|---|---|
| **D1 — Dải nền** | Dải lưới chấm xanh nhạt hết bề ngang (như Trang chủ, thấp hơn), ô icon trắng 60px nét màu nhấn, tên 23px, mô tả, Hướng dẫn bên phải | Nối liền với Trang chủ; rõ "đầu trang" | Màu nền giống nhau ở mọi chức năng, khó nhận ra đang ở đâu; dải nền là khối thêm khi vẽ bằng egui |
| **D2 — Vạch màu + chip** | Nền trắng, vạch 4px màu nhấn bên trái, ô icon 56px tô nền màu nhấn, tên 22px, mô tả, 2–3 chip ✓ ý chính, kẻ mảnh dưới | Mỗi chức năng có màu riêng nên nhận ra ngay; chip cho biết điều quan trọng (vd "Không sửa file gốc") mà không phải đọc cả câu; vẫn yên, ít chỗ | Cao hơn D1 khoảng 15px vì có chip |
| **D3 — Thẻ tiêu đề** | Thẻ viền bo 10px, cột trái 96px tô màu nhấn chứa icon 40px, bên phải tên, mô tả và dòng ý chính ✓ ngăn bằng "·" | Nổi nhất, gọn trong một khối | Nặng hơn, dễ bị nhìn như một nút bấm; đẩy danh sách xuống nhiều nhất |

**Khuyên dùng lúc đó: D2. Người dùng đã chọn D1.** Header nổi hơn nhờ màu nhấn riêng và chip, mà vẫn là nền trắng, cùng nhịp với phần dưới. Cách này dễ làm trong egui: một vạch, một ô màu, các chip. D1 hợp nếu muốn đồng bộ với Trang chủ hơn là phân biệt từng chức năng.
Ảnh: `anh/<màn>-d1.png`, `-d2.png`, `-d3.png`; `anh/<màn>-d.png` cũng là D2.

## Trang chủ (`#trang-chu`)
- Dải đầu giữ kiểu `homeBand` của prototype đã chốt (nền #eef4ff lưới chấm, logo trái, "Hỗ trợ nghiệp vụ số hóa tài liệu" 22px #1e3a8a, "Chọn chức năng để bắt đầu").
- 10 ô chức năng, lưới 5 × 2 (khối 1040px): ô icon 40px nền xanh nhạt (cùng icon đầu trang của từng chức năng) + tên đậm + 1 dòng tóm tắt; rê → viền xanh + bóng nhẹ. Hàng 2 là 5 chức năng đang phát triển: nền xám rất nhạt, icon xám, nhãn vàng "Đang phát triển" trên mép ô (Đổi tên (Bàn giao) / Ký / AIP bấm vào xem màn đang phát triển; Scan Canon, Nhaplieu.com chỉ báo).
- "Làm tiếp gần đây" (≤ 5 dòng, gộp mọi chức năng) + số mục + "Xoá lịch sử" (bấm → trạng thái trống). Dòng: ô icon chức năng 30px, tên đậm + phụ đề mờ (loại tài liệu / mẫu), nhãn xám tên chức năng + đường dẫn, tình trạng + thanh tiến độ như màn chức năng, thời gian, × khi rê. Dòng mất giữ cách của app hiện tại: chữ đỏ "Không tìm thấy thư mục · Chọn lại…".
- Thanh đáy: Website · Email | Tên PC · MAC · IP · Phiên bản. Menu Tệp tin ẩn ở Trang chủ (như app).
- **Sắp xếp chức năng:** ở góc phải trên lưới ô có nút bút chì nhỏ, tooltip "Sắp xếp chức năng"; trên lưới có thêm dòng tiêu đề "Chức năng". Bấm bút chì thì vào chế độ sửa:
  - Tiêu đề đổi thành "Kéo thả để sắp xếp · hoặc chọn một ô rồi dùng ← → · Esc để thoát", kèm nút [Mặc định] (viền) và [Xong] (xanh, chỗ xanh duy nhất).
  - Ô có viền đứt và tay nắm ⋮⋮ (6 chấm) ở mép trái. Bấm ô không mở chức năng.
  - Kéo thả HTML5 sắp lại ngay khi đang kéo; ô đang kéo thành chỗ trống viền đứt xanh nhạt. Bàn phím: Tab tới ô, ← → đổi chỗ với ô bên cạnh. Ô dùng được và ô đang phát triển xếp lẫn tuỳ ý.
  - Thứ tự được nhớ (localStorage của bản mock; app thật lưu vào cấu hình người dùng) và áp luôn cho thứ tự danh sách menu "Chức năng ▾" (Trang chủ vẫn đứng đầu). "Mặc định" trả về thứ tự gốc.
  - Thoát bằng Esc hoặc Xong.
  - Ảnh: `anh/trang-chu-sap-xep.png` (đang kéo Xóa ghim lên vị trí 2). Mở `?sua=1` để vào sẵn chế độ sửa, thêm `&demo=keo` để vẽ cảnh đang kéo. `anh/trang-chu.png` giữ thứ tự mặc định.
- Icon mới thêm: `quet` (Scan Canon — máy scan), `web` (Nhaplieu.com — quả địa cầu).

## Icon
Bộ lớn: viewBox 24, nét 1,25, đầu/góc tròn, `currentColor` (như `tab_crop`, `tab_xoa`, `ai` trong `dema4_rs/assets/icon_xg`).
- **Dùng lại nguyên văn**: `tab_xoa` (đầu trang Xóa ghim), `tab_crop`, `ai`, `moi_trang`, `bao_ve`; icon menu `menu_tep`, `menu_chuc_nang`, `menu_cau_hinh`, `menu_tro_giup`, `caret`; `tt_xong` (dấu ✓ ở tình trạng).
- **Mới, cùng quy ước (hình Lucide, ISC)**: `thu_muc` (folder), `trang` (file), `dem` (file + số "01"), `bang` (bảng), `file_xuong` (file + mũi tên xuống), `keo` (kéo — đầu trang Tách, cùng ý với `cfg_tab_tach`), `duyet` (list-checks), `muc_luc` (danh sách thụt lề — cùng ý với `cfg_muc_luc`), `bang_tinh` (file-spreadsheet), `noi` (link), `boc` (scan-text), `chay` (play nét), `may` (cloud), `ten` (pencil-line), `ngoac` (braces), `ky` (signature), `goi` (package), `dong_ho` (clock).
- Nếu đưa vào app: lưu các icon mới thành `icon_xg/*.svg` và ghi vào LICENSE.md mục Lucide.

## Chữ từng chức năng

| Chức năng | Icon đầu | Bước 1 (nút) | Bước 2 | Bước 3 |
|---|---|---|---|---|
| Đếm trang A4 | dem | Chọn thư mục — [Chọn thư mục]; "hoặc kéo thả thư mục vào đây" | bang · Đếm, xem theo khổ — Bảng từng trang, lọc A0–A7, bấm tên file để mở. | file_xuong · Lấy kết quả — Tự lưu _dem.txt; copy dán thẳng vào Excel. |
| Tách văn bản | keo | Chọn thư mục hồ sơ — [Chọn thư mục] | duyet · Duyệt nhãn — Xem Index · Trắng · Split; duyệt Nghi trắng, Nghi xoay. | moi_trang · Tách văn bản — Mỗi hồ sơ một thư mục, kèm log kết quả. |
| Sinh mục lục | muc_luc | Mở file biên mục — [Mở file biên mục]; "kéo thả file .xlsx, .csv" | noi · Chọn mẫu, ghép biến — Biến tự khớp tên cột; sửa ở ô Lấy từ. | file_xuong · Sinh mục lục — Xem từng hồ sơ; mỗi hồ sơ một file DOCX. |
| Bóc tách dữ liệu | boc | Chọn nguồn văn bản — [Chọn thư mục] [Nguồn khác ▾] (Drive, Cloud Storage, S3) | ai · Chọn mô hình đọc — Máy chủ nội bộ, Gemini, Claude, GPT… | chay · Chọn loại, Bắt đầu — Thử đọc ở tab Trường dữ liệu rồi bấm Bắt đầu. |
| Xóa ghim | tab_xoa | Mở thư mục / file — [Mở thư mục] [Mở file PDF]; "kéo thả thư mục, file PDF" | tab_crop · Chọn vùng · Crop — Bật góc, mép hoặc vẽ vùng; Crop theo khổ giấy. | chay · Thực hiện — Trang B bị bỏ; kiểm kết quả ở khung Đích. |
| Đổi tên (Bàn giao) | ten | Chọn thư mục (tắt) | ngoac · Đặt quy tắc tên | chay · Xem trước, đổi tên |
| Ký số | ky | Chọn thư mục (tắt) | bao_ve · Chọn chứng thư | chay · Ký hàng loạt |
| Đóng gói AIP | goi | Chọn hồ sơ (tắt) | duyet · Kiểm tra | chay · Đóng gói |

Nhóm Gần đây: Đếm, Tách, Bóc tách chỉ có Thư mục; Mục lục chỉ có File; Xóa ghim có cả hai.

## Khác với yêu cầu / cần chốt
- Tình trạng Xóa ghim dùng đúng chữ app đang ghi ("Đã xoá ghim 5/7 file", "18 file") thay cho ví dụ "7 file · 2 đã xoá".
- Bỏ dãy nhãn khổ A0–A7 dưới bước của màn Đếm (đưa vào gợi ý bước 2) cho gọn.
- Màn Xóa ghim thật hiện vẫn có thanh công cụ + khung Gốc/Đích khi chưa mở; prototype giả định màn đầu chiếm cả vùng nội dung như các chức năng khác. Cần chốt có giữ thanh công cụ ở trên hay không.
- Link "Hướng dẫn" ở đầu trang là mới (mở Hướng dẫn sử dụng đúng mục).
