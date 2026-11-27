# Đánh giá khả thi + dùng lại Tách — plan `261127-2022-crop-xoay-trong-xoa-ghim`

Ngày 27/11/2026 · đọc tĩnh, không build. Đường dẫn code dưới `dema4_rs/src/`.

## 0. Kết luận nhanh

- Plan **làm được** với egui 0.37 + mupdf 0.8 như hiện có. Không có chặn cứng nào về thư viện: `/Rotate`, `CropBox` / `MediaBox`, trang ảnh mới và mesh UV đều đã có mẫu trong code.
- Có **4 giả định sai** làm hỏng tiêu chí đo được: số luồng, trang nào chạy mô hình hướng, ngưỡng hướng tách riêng, đơn vị ngưỡng. Thêm **1 chặn chức năng**: giới hạn 500 vùng khi dùng Trang chọn với Crop.
- Phần dùng lại Tách **lệch chỗ**:
  - Plan rút nhiều phần giao diện (phase 02, có viết lại vỏ `hop_phong_to` 660 dòng, rủi ro cao).
  - Nhưng lại **viết lại toàn bộ pipeline phân tích** (phase 05: hàng đợi, luồng, codec đệm), dù Tách đã có pipeline chạy không cần giao diện, tăng dần và cùng định dạng lưu.
- Ước lượng 106h là lạc quan. Thực tế theo đúng phạm vi đã viết khoảng **~157h**. Theo phương án đề xuất dưới đây khoảng **~142h**, trong đó ~15h tiết kiệm trực tiếp nhờ dùng lại Tách đúng chỗ (~17h nếu user duyệt phương án C).

## 1. Khả thi từng phase

| # | Plan | Khả thi | Giả định sai / chặn ẩn (bằng chứng) | Ước lượng thực |
|---|---|---|---|---|
| 01 | 4h | Có | `cache_trang.rs:10` còn `use tach_van_ban::loi::dung_luong::ThongTinTrang` và `kho.rs:19` còn `Nhan, Xoay`, nên ngoại lệ kiến trúc không gỡ hết. Nếu Xóa ghim tự dựng `TrangCache` thì vẫn chạm kiểu của Tách → chuyển luôn struct `ThongTinTrang`. Test `hang_doi.rs:244,280` dùng `Nhan`. | 5h |
| 02 | 10h | Có, rủi ro cao | Viết lại `hop_phong_to` (`phong_to.rs:96`…) trên vỏ chung: logic phím, nhãn, `Viec` đan vào `ManTach` (`phong_to.rs:13`, `:118-140`). Cái thật sự dùng chung được là `chuot_luoi` (`luoi.rs:231`, chỉ cần `BoCucLuoi` + `BoChon`) — plan **không rút**, nên Xóa ghim phải tự viết lại phần chuột của lưới (quét khung, bấm đúp). | 12h |
| 03 | 10h | Có | **Chặn chức năng**: Trang chọn = mỗi trang 1 `Vung` `MotTrang`, trong khi `TOI_DA_VUNG = 500` (`loi/kho.rs:28,231`, `sua_vung.rs:148,281`). Crop mặc định Trang chọn + Ctrl+A trên file 200 trang + 4 mép = 800 vùng → vượt giới hạn. Đây là thao tác thường gặp, không phải ca biên. Phần chuyển vùng cũ + ghi lại nhật ký + gói phiên + `giai_trang` là việc nặng. | 14h |
| 04 | 10h | Có | `ghep_trang` chép cả `CropBox` / `MediaBox` / `Rotate` kế thừa (`cat.rs:11,49-55`). Còn `ve_trang` lấy `bounds()` **sau** `/Rotate` + `CropBox` (`xuat.rs:149-155`), nên toạ độ vùng là toạ độ đã xoay; `ghep_trang_cat` phải đổi ngược cả hai. Plan chưa nhắc: cần cắt `TrimBox` / `BleedBox` / `ArtBox` và `UserUnit`. Riêng `bien_doi.rs` (xoay, nghiêng song tuyến, màu nền viền, cắt, khổ) + `VungChay` + tách `thu_tu` + `lo.rs` + test 4 góc `/Rotate` đã quá 10h. | 18h |
| 05 | 10h | Có, nhưng **trượt tiêu chí 5 và 9** | (a) `xuat::pool()` = N/2, tối đa 8 luồng (`xuat.rs:463-471`), Tách dùng N−1 luồng (`du_lieu.rs:166`). Plan ghi "cùng số luồng" là sai → lần quét đầu chậm ~1,7–2× trên máy ≥ 8 nhân. (b) Plan cho hướng chạy ở "trang không Trắng", Tách chỉ chạy ở trang Nội dung, không chạy ở Nghi trắng (`phan_tich.rs:120-123`). Hệ quả: trang Nghi trắng trong kho Tách có `huong = None` → Xóa ghim chạy lại mô hình → trượt "0 lần chạy mô hình" khi dùng kết quả Tách. (c) `nguong_huong` riêng (phase 06) ≠ `tin_cay_xoay` của Tách. `phan_bo` chỉ chạy tầng 2 khi tầng 1 < ngưỡng (`huong_trang.rs:53-57`), plan không có `can_tang_2` (`huong_trang.rs:97`); điều này cũng trái quyết định 5 ("ngưỡng dùng chung Cấu hình Tách"). (d) Ngưỡng trong `CauHinh` là % (1,0 / 3,2 — `cau_hinh.rs:279-280`), `phan_loai` cần tỷ lệ (0,01) → dùng `cfg.cau_hinh_phan_tich()` (`cau_hinh.rs:579`). | 14h nếu tự viết · **7h nếu dùng lại** (mục 2) |
| 06 | 15h | Có | **Gãy test**: `xoa_ghim/gui/tests.rs:56` (`LocTrang::TungTrang`), `:106` (`PhamVi::File`), `:355` (`khoi_vung`), `:707-733` (dropdown Ghi đè) không còn biên dịch sau 03/06, mà file đó thuộc phase 10 → `cargo test` đỏ suốt đợt 2–3, không có lưới chặn hồi quy. Thanh 1 hàng × 4 mức bề rộng + Trang chọn + `BoVung` + phím + Cấu hình + biểu tượng + trợ giúp là việc lớn. Trợ giúp prototype còn **2 dòng trái quyết định** ngoài 2 dòng plan đã bỏ: "Crop mặc định cắt 4 dải mép 3 %" (trái QĐ 1) và "Trang dưới ngưỡng trắng tự gán Trắng… bỏ khi xuất" (trái QĐ 2). | 24h |
| 07 | 17h | Có | Mesh UV có sẵn nhưng chỉ cho bội 90° (`anh_nho.rs:209-227`); nghiêng thì phải tính 4 đỉnh, việc nhỏ. Phần nặng: bắt chuột trên trang nghiêng, lớp Crop + hoa văn, khung giữ 8 nút + khoá tỉ lệ Frame + dời nhiều trang, thanh nổi, menu, huy hiệu ảnh nhỏ, đổi luồng xem trước, tiêu đề / thanh đáy. | **30h (~1,8×)** |
| 08 | 14h | Có | Cần gọi `phim_nghi` / `hop_quet` / `hop_phong_to` từ `gui.rs` (`ve` / `phim`), không chỉ thêm dòng `mod` → đụng file của phase 06 (xem mục 3). | 16h |
| 09 | 8h | Có | Như 08: phải gọi hộp từ `gui.rs`. `bam_chay` / `da_sua` (`chay.rs:128,146`) đổi nghĩa. | 10h |
| 10 | 6h | Có | 4 bài tải mới + chạy 10k nhiều lượt (thời gian máy) + kittest cho cả màn mới. | 12h |
| 11 | 2h | Có | — | 2h |
| | **106h** | | | **~157h** (theo đúng phạm vi đang viết) |

Phase dễ vượt ~2×: **07** (1,8×), **04** (1,8×), **06** (1,6×), **10** (2×).

## 2. Dùng lại Tách

### 2.1 Tách đang có gì

| Phần của Tách | Chỗ | Phụ thuộc | Dùng lại cho Xóa ghim |
|---|---|---|---|
| `phan_tich_trang(trang, ch, mo_hinh)` | `phan_tich.rs:104` | `gan_nhan`, `Nhan` (chỉ để biết trang Nội dung) | **Trực tiếp** với `ch.quet_ma = false`: vẽ 150 dpi → chỉ số 100 dpi → hướng (cùng ngưỡng, cùng điều kiện trang). Bỏ `Nhan` bằng hàm thuần `la_noi_dung(kq, ch)` (`la_index` + `phan_loai`). |
| `HangDoi` + `chay` + `lam_viec` (mỗi luồng 1 phiên mô hình, giữ ≤ 4 PDF mở, dừng < 1 s, ưu tiên) + `XepThuTu` | `hang_doi.rs:39-178` | `SuKienPhanTich::Trang.nhan: NhanTuDong` | **Trực tiếp** sau khi bỏ trường `nhan` (bên nhận đã bỏ qua bằng `..` ở `du_lieu.rs:193`). Thay hẳn `quet.rs` song song của plan. Tiêu chí 9 tự đạt vì chạy cùng code, cùng N−1 luồng. |
| `viec_con_thieu` (thiếu chỉ số / hướng / `can_tang_2`, bỏ trang đã xoá) | `phien.rs:119-145` | `PhienPhanTich` + kho toàn cục | **Tổng quát hoá nhỏ**: đổi thành hàm trên `&[Vec<TrangCache>]` → Xóa ghim biết đúng trang cần chạy (kể cả `can_tang_2`). |
| Định dạng lưu `TrangCache` / `cache_trang::ma_hoa` / `giai_ma` | `cache_trang.rs:127,168` | — | **Trực tiếp** làm nội dung bản ghi `QUET` của kho Xóa ghim: `ghi_khac(QUET, id, &cache_trang::ma_hoa(..))` (`chung/kho.rs:669`). Khỏi viết codec `QUET` mới, khỏi giới hạn 100 000 trang tự đặt. Nghiêng để bản ghi nhỏ riêng. |
| Tăng dần giữa các loại quét (`da_quet_ma`) | `phan_tich.rs:40-41`, test `phien.rs:213-235` | — | Bằng chứng: kết quả chỉ có chỉ số + hướng **vẫn hợp lệ** cho Tách; Tách chỉ chạy thêm phần mã. Đây là cơ sở cho phương án C. |
| `AnhNho` (nhiều file, 5 bậc, LRU, luồng nền) + `ve_xoay` | `gui/anh_nho.rs:88-227` | không phụ thuộc Tách | **Chuyển nguyên** (plan làm đúng). |
| `BoChon`, `PhimPhu`, `PhimDiChuyen`, **`BoCucLuoi`** | `gui/chon.rs:8-300` | `HashSet` | **Chuyển nguyên** (plan chưa ghi rõ `BoCucLuoi`). |
| **`chuot_luoi`** (hover, bấm, Ctrl / Shift, quét khung, bấm đúp) + `dao_tieu_diem_k` | `gui/luoi.rs:211-272` | `BoCucLuoi`, `BoChon` | **Chuyển nguyên** — plan bỏ sót; nếu không, 08 phải tự viết (~2–3h). |
| `tab_loc`, khung `thanh_hoi_cua`, `PhongTo` | `thanh_cong_cu.rs:234,140`, `phong_to.rs:27-64` | nhẹ | Chuyển (plan đúng). |
| Vỏ `hop_phong_to` | `phong_to.rs:96-500` | `ManTach`, `Viec`, `Nhan`, `BangTrang` | **Không nên rút**. Xóa ghim tự viết hộp mỏng (~150 dòng) trên `PhongTo` + `AnhNho`; Tách giữ nguyên. |
| `BangTrang` (bảng phẳng mọi trang mọi file, Nghi trắng / Nghi xoay, `xoay_de_xuat`, `xac_nhan_xoay`, `viec_enter_xoay`, hoàn tác theo nhóm) | `bang_trang.rs:201-420` | `Nhan` (Index / Split…), `PhienPhanTich` | Mô hình **khớp đúng** cái Xóa ghim cần, nhưng gắn chặt với `Nhan` (`nhan.rs` 442 dòng). Rút xuống tốn > 10h → **không rút**. Bê nguyên **ngữ nghĩa + kịch bản test** (`phong_to.rs:502-645`, các hàm trên) sang `loi/quet.rs` + `BoVung` như plan. |

### 2.2 Đáp các câu hỏi chính

1. **Xóa ghim có gọi thẳng pipeline / cache của Tách thay cho Scan hướng mới được không?** Được, ở mức lõi. Ba cách, xếp theo mức đổi quyết định của user:
   - **B (đề xuất, giữ QĐ 5)**:
     - Rút *động cơ* phân tích xuống `chung/phan_tich/`: `huong_trang`, `chi_so_trang`, `doc_ma` (cả file — `phan_tich_trang` cần), `KetQuaTrang`, `CauHinhPhanTich`, `phan_tich_trang`, `hang_doi`, `viec_con_thieu` dạng hàm, `ThongTinTrang`. `gan_nhan` / `NhanTuDong` / `Nhan` ở lại Tách.
     - Scan hướng: đọc chỉ-đọc `PHAN_TICH` của Tách, rồi bản ghi `QUET` (định dạng `cache_trang`), lập `ViecTrang` còn thiếu, chạy `hang_doi::chay` với `cfg.cau_hinh_phan_tich()` có `quet_ma = false`, N−1 luồng, rồi ghi `QUET`.
     - Bỏ: codec `QUET` riêng, vòng luồng / `thread_local` riêng, `nguong_huong` riêng.
   - **C (đổi QĐ 5 — cần user duyệt)**:
     - Scan ghi thẳng vào `PHAN_TICH` của kho Tách (cùng id). Tách mở sau chỉ chạy thêm phần mã, Xóa ghim mở sau không chạy gì. Bỏ luôn bản ghi `QUET` (thêm −2h) và 1 bản sao dữ liệu.
     - Rủi ro: 2 màn cùng ghi 1 id thì "sau cùng thắng", chỉ làm mất phần mã → Tách chạy lại, vô hại.
     - Đánh đổi: Xóa ghim làm thay đổi kho Tách (đúng điều QĐ 5 muốn tránh).
   - **D (không đề xuất)**: thêm ngoại lệ `xoa_ghim → tach_van_ban::loi` (đã có tiền lệ `boc_tach → tach_van_ban::loi::nhan`, `docs/system-architecture.md:48`). Tiết kiệm toàn bộ 01 nhưng đi ngược hướng gỡ đã ghi trong docs.
2. **Lưới Nghi có dùng nguyên `BangTrang` / `luoi` qua adapter / trait được không?**
   - Không đáng làm: `luoi()` là `impl ManTach` đọc `self.bang`, `self.thu_tu`, `self.anh`, `Viec`, `Nhan` (`luoi.rs:20-130`). Đưa nó qua trait thì phải trừu tượng hoá cả `Viec` / `Nhan` / menu chuột phải (`luoi.rs:274`).
   - Điểm cân bằng: chuyển `chuot_luoi` + `BoCucLuoi` + `BoChon` + `AnhNho` + `ve_xoay`. Phần vẽ ô của Xóa ghim chỉ ~80 dòng (ảnh + viền đứt + nhãn).
3. **Phase 01–02 rút có đúng cỡ không?**
   - 01 **thiếu**: chưa rút động cơ (`phan_tich_trang`, `hang_doi`, `doc_ma`, `ThongTinTrang`), nên 05 phải viết lại.
   - 02 **thừa**: viết lại vỏ `hop_phong_to`; và **thiếu**: chưa rút `chuot_luoi`, `BoCucLuoi`.

### 2.3 Số giờ tiết kiệm (so với ước lượng thực ở mục 1)

| Thay đổi | Giờ thực theo plan | Đề xuất | Chênh |
|---|---|---|---|
| 01 rút thêm động cơ (`phan_tich_trang`, `hang_doi`, `doc_ma`, `ThongTinTrang`, `viec_con_thieu` dạng hàm) | 5 | 7 | +2 |
| 02 bỏ vỏ `hop_phong_to`, thêm `chuot_luoi` / `BoCucLuoi` | 12 | 5 | −7 |
| 05 dùng `hang_doi::chay` + codec `cache_trang` + `viec_con_thieu` (giữ `nghieng.rs`, `phan_nhom`, `DUYET_FILE`) | 14 | 7 | −7 |
| 08 hộp phóng to mỏng riêng (+2), lưới dùng `chuot_luoi` (−3) | 16 | 15 | −1 |
| 10 bỏ phần đo / chỉnh tốc độ Scan so với Tách (cùng code; chỉ giữ 1 lượt đo) | 12 | 10 | −2 |
| Phương án C thêm (nếu user duyệt) | — | — | −2 |
| **Cộng phần dùng lại** | | | **≈ −15h (B) / −17h (C)**, kèm bỏ được rủi ro trượt tiêu chí 9 và rủi ro hồi quy Tách ở hộp phóng to |

## 3. Rủi ro

| Rủi ro | Mức | Bằng chứng / ghi chú | Giảm thiểu |
|---|---|---|---|
| Tách lệch byte trên kho 10k | Thấp nếu chỉ chuyển chỗ | Rút động cơ chỉ đổi `use`, trừ việc bỏ `SuKienPhanTich::Trang.nhan` (bên nhận không đọc: `du_lieu.rs:193`; test `hang_doi.rs:244,280` đọc → tính `gan_nhan` ngay trong test). Bản 02 của plan (viết lại vỏ phóng to) mới là rủi ro hành vi thật. | Bỏ viết lại vỏ; chụp mốc `kiem_thu_tai::tach` trước 01. |
| Đo tốc độ `tach` bị cache làm lệch | TB | `kiem_thu_tai::tach` dùng `kho::kho()` toàn cục (`kiem_thu_tai.rs:134`, `phien.rs:83`). Lượt 2 lấy cache, thời gian không so được. | Mỗi lượt dùng gốc dữ liệu trống; ghi rõ ở phase 10. |
| Trượt tiêu chí 9 | Cao (plan hiện tại) | Mục 1, phase 05 (a)(b)(c) | Dùng `hang_doi::chay` (phương án B). |
| Bị chặn ở `TOI_DA_VUNG` | Cao | `kho.rs:28` | Bản ghi mới (v3) mã hoá **tập trang theo dải** (`thanh_dai` đã có ở `kho.rs:137`) cho vùng cắt + thao tác; giới hạn riêng theo số dải. Vùng xoá Trang chọn giữ `MotTrang` (ít khi nhiều). |
| Chuyển dữ liệu kho | TB | Plan đã tính kỹ (tiền tố byte 2, loại mới bị bản cũ bỏ qua — `chung/kho.rs:11-12`). Sót: bản cũ mở thư mục đã có thao tác thì thấy "đổi cấu hình" (mã nhật ký mới gồm thao tác). | Chấp nhận, ghi hướng dẫn. |
| Bộ nhớ khi nghiêng | TB × Cao | A4 600 dpi ~100 MB/ảnh (`xuat.rs:23`); xoay nghiêng cần ảnh thứ 2; Lô 10 → ~2 GB. | Lô 10 tự hạ còn 4 khi có nghiêng; đo RSS. |
| Đụng file giữa các phase chạy song song | Cao | 07 / 08 / 09 cùng phải gọi hàm từ `gui.rs` (`ve`, `phim`) — plan chỉ cho thêm dòng `mod`. 08 nói duyệt "đi qua `BoVung`" → sửa `sua_vung.rs` (thuộc 06). | 06 dựng sẵn **điểm gọi + chữ ký rỗng có tài liệu** cho `hop_quet`, `phim_nghi`, `hop_phong_to`, `hop_thuc_hien`, `nut_chay`, và kiểu `Buoc` gồm cả duyệt. |
| Thứ tự: test đỏ suốt đợt 2–3 | Cao | `gui/tests.rs:56,106,355,707` | Test bị gãy sửa / bỏ ngay trong phase gây gãy (03 / 06), không dồn về 10. |
| `bounds()` / `CropBox` sai khi nguồn có `/Rotate` hoặc MediaBox lệch gốc | TB × Cao | `xuat.rs:152`, `cat.rs:49-55` | Plan đã có test 4 góc; thêm `TrimBox` / `ArtBox` / `BleedBox` và `UserUnit`. |
| Trợ giúp lệch quyết định | Thấp | Prototype `helpHtml` dòng "Crop mặc định 3 %", "Trang dưới ngưỡng tự gán Trắng" | Sửa lời ở 06. |

## 4. Đề xuất (xếp theo tác động)

1. **Dùng lại động cơ phân tích của Tách** (phương án B):
   - 01 rút thêm `phan_tich_trang` / `hang_doi` / `doc_ma` / `ThongTinTrang` / `viec_con_thieu`.
   - 05 chỉ còn: lập việc → `hang_doi::chay` → ghi `QUET` bằng `cache_trang`, cộng `nghieng.rs` + `phan_nhom` + `DUYET_FILE`.
   - Bỏ `nguong_huong` (dùng `tin_cay_xoay`); dùng `cfg.cau_hinh_phan_tich()`.
   - Tác động: tiêu chí 5 / 9 tự đạt, −7h.
2. **Sửa mô hình tập trang** cho vùng cắt + thao tác trong bản ghi v3 (dải trang thay cho N vùng `MotTrang`) → gỡ chặn 500 vùng. Thêm ~1h ở 03, bớt ~2h ở 06 (không phải xử lý "quá 500").
3. **Thu nhỏ 02**: không viết lại vỏ `hop_phong_to`; rút thêm `chuot_luoi` + `BoCucLuoi`. −7h, Tách gần như hết rủi ro hồi quy giao diện.
4. **06 nhận việc của "điểm gọi"**: sửa ngay test bị gãy, dựng sẵn chữ ký / điểm gọi cho 07–09 → đợt 3 chạy song song thật, `cargo test` xanh mỗi phase.
5. **Hỏi user về phương án C** (Scan ghi vào `PHAN_TICH` của Tách): thêm −2h và một nguồn kết quả duy nhất; đổi lại là bỏ QĐ 5. Chỉ làm khi user duyệt.
6. **Chia bản phát hành** (giảm rủi ro "06–09 cùng 1 bản"): R1 = 03 + 04 + phần xoay / Crop của 06 + 07 (lõi + hiển thị), R2 = 05 + 08 + 09 (Scan hướng, Nghi, hộp Thực hiện). Lý do: 05 / 08 phụ thuộc nhau nhiều, ít dính 07.

### Phase đề xuất

| # | Phase | Giờ |
|---|---|---|
| 01 | Rút động cơ phân tích (+ `ThongTinTrang`, `viec_con_thieu` dạng hàm, bỏ `nhan` trong sự kiện) | 7 |
| 02 | Rút `AnhNho`, `BoChon`, `BoCucLuoi`, `chuot_luoi`, `tab_loc`, khung `thanh_hoi`, `PhongTo` (không vỏ hộp) | 5 |
| 03 | Mô hình + kho v3, tập trang theo dải, chuyển vùng cũ, gói phiên | 14 |
| 04 | Lõi xuất: `bien_doi`, `VungChay`, `/Rotate`, `CropBox` (+ Trim / Art / Bleed) | 18 |
| 05 | Scan hướng trên `hang_doi::chay` + `QUET` (`cache_trang`) + `nghieng` + `phan_nhom` / duyệt | 7 |
| 06 | Thanh công cụ, Trang chọn, phím, Cấu hình, trợ giúp + sửa test gãy + điểm gọi cho 07–09 | 24 |
| 07 | Gốc / Đích biến hình, Crop, khung giữ, xem trước | 30 |
| 08 | Lọc Nghi, lưới, thanh hỏi, hộp phóng to mỏng, hộp Scan | 15 |
| 09 | Hộp Thực hiện, chặn Nghi, kết quả | 10 |
| 10 | kittest, ảnh chụp, tải 10k (gốc dữ liệu trống mỗi lượt) | 10 |
| 11 | Tài liệu | 2 |
| | **Tổng** | **~142h** (B) · ~140h (C) |

So sánh số giờ: plan ghi 106h · làm đúng phạm vi đang viết thực tế ~157h · theo đề xuất ~142h (B) / ~140h (C). Nếu chia 2 bản phát hành (đề xuất 6), R1 ≈ 03 + 04 + 07 + ~⅔ của 06 ≈ 78h.

## Câu hỏi còn mở

1. Phương án C (ghi kết quả Scan vào `PHAN_TICH` của Tách) có được bỏ QĐ 5 không?
2. Lô 10 có tự hạ khi có nghiêng (bộ nhớ), hay giữ nguyên và chỉ cảnh báo?
3. Vùng **xoá** ở Trang chọn có dùng chung mã hoá dải trang như vùng cắt (đổi bản ghi `VUNG_FILE` sang v3), hay giữ `MotTrang` để bản cũ còn đọc được?
