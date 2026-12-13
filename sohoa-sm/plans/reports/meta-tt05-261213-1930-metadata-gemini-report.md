# Loại tài liệu "Mẫu TT05" cho Bóc tách: thử bằng Gemini và so với bảng mẫu

Ngày 13/12/2026. Mô hình dùng: `gemini-2.5-flash` trên Vertex, xác thực bằng file JSON (mô hình "Gemini JSON" trong Kho của app). Khoá do code app tự nạp, không mở hay in ra.

## Cập nhật mới nhất: viết hoa theo chuẩn văn bản hành chính (vòng 10–11)

- Người dùng chọn viết hoa theo Nghị định 30/2020 và duyệt sửa 3 ô nội dung.
- **Khớp đúng 102/112 = 91,1%, khớp gần 92,0%**, chạy 16 file bằng lõi app, so với tab `mau_chuan_hoa`. Đạt mục tiêu ≥ 90%.
- Không sửa thêm code Rust. Chi tiết ở mục 9.

## Cập nhật: chuẩn hoá viết hoa (vòng 7–9)

Người dùng đồng ý chuẩn hoá cách viết hoa. Kết quả sau khi chuẩn hoá cả hai phía (bảng mẫu và kết quả app) bằng cùng một bộ quy tắc, chạy lại 16 file bằng lõi app:

- **Khớp đúng 99/112 = 88,4%**, khớp gần 102/112 = 91,1%. Trước chuẩn hoá là 77,7% / 91,1%.
- **Chưa đạt mục tiêu khớp đúng ≥ 90%.** 13 ô còn lệch không phải do viết hoa: mô hình đọc sai chữ, số, ngày viết tay (6 ô), và mẫu nhập nội dung không theo quy tắc chung (7 ô). Chi tiết ở mục 8.
- Cột Cơ quan ban hành tăng từ 8/16 lên **16/16**; Trích yếu từ 5/16 lên 11/16.

Chi tiết quy tắc, bảng mẫu chuẩn hoá và code ở mục 8. Các mục 1–7 bên dưới là báo cáo vòng 1–6 (trước chuẩn hoá); mục 2 và 6 đã sửa theo bản hiện tại.

## Kết quả chính (vòng 1–6, trước chuẩn hoá)

- Đã thêm loại tài liệu **"Mẫu TT05"** vào danh sách loại của người dùng. Có 7 trường, tên trùng đúng tên cột của Sheet mẫu.
- Lần chạy cuối dùng lõi đọc file thật của app (`doc_file`), nạp loại từ đúng file người dùng, đọc 16 URL thử. Cả 16 file đọc được, kể cả 3 file trên 15 MB nhờ sửa code (mục 5):
  - **Khớp đúng (chỉ gộp khoảng trắng): 87/112 ô = 77,7%**
  - **Khớp gần: 102/112 ô = 91,1%.** "Khớp gần" nghĩa là: giống nhau khi bỏ hoa/thường và dấu câu, hoặc giống ≥ 90% với ô dài trên 20 ký tự.
- Mục tiêu ≥ 90% chỉ đạt theo cách tính khớp gần. Theo cách tính khớp đúng thì chưa đạt. Phần lệch còn lại phần lớn do mẫu nhập tay không thống nhất (cách viết hoa, lỗi gõ trong mẫu, cùng loại tài liệu mà nhập khác nhau), không phải do mô hình đọc sai. Chi tiết ở mục 4.

## 1. Quy tắc rút từ bảng mẫu (99 dòng)

- **Tên loại tài liệu**: mẫu chỉ có 9 mã. Có dấu cách cuối: `02: Quyết định `, `07: Thông báo `, `14: Báo cáo `, `15: Tờ trình `, `21: Hợp đồng `, `22: Công văn `, `30: Bản đồ `. Không có dấu cách cuối: `20: Biên bản`, `32: Khác`. Danh sách giữ đúng như vậy. Tôi không chắc thứ tự mã đầy đủ của danh mục TT05 (thứ tự này khác danh sách trong Nghị định 30/2020), nên **không thêm mã đoán**. Loại khác (thuyết minh, hồ sơ, đơn, phiếu, phụ lục hợp đồng, mục lục…) xếp vào `32: Khác`.
- **Số / Ký hiệu**: tách riêng.
  - `3900` / `/QĐ-UBND`; `362` / `-TB/BCSĐ`; `117/2019` / `/HĐ-TVLNV`; số để trống thì `` / `/AEC-QH`.
  - Bản đồ: Số = mã bản vẽ (`QH-06`, `QH02a`), Ký hiệu trống.
- **Ngày**: `dd/mm/yyyy`, thiếu ngày thì `mm/yyyy`, chỉ có năm thì `yyyy`.
- **Cơ quan ban hành**: ghi kèm cơ quan chủ quản ("Ủy ban nhân dân Tỉnh Quảng Ninh Ban quản lý khu kinh tế"). Hợp đồng và biên bản chỉ ghi bên A. Bản đồ ghi cơ quan phê duyệt hoặc đơn vị tư vấn. Mục lục để trống.
- **Trích yếu**: bắt đầu bằng tên loại ("Quyết định về việc…", "Tờ trình về việc…"). Công văn bắt đầu "Về việc…". Trang mục lục ghi "Mục lục văn bản tài liệu".
- **Địa chỉ**: thưa và không đều (khoảng 20/99 dòng có). Chủ yếu là bản đồ, báo cáo, hồ sơ có dòng địa điểm.

Bộ thử 16 dòng: mục lục, Khác (có 3 file lớn), Báo cáo, Bản đồ (2), Quyết định (3), Thông báo (2), Biên bản, Hợp đồng, Tờ trình, Công văn, Đơn. Trong đó có dòng có và không có địa chỉ.

## 2. Metadata (bản v6; bản đang dùng là v7, khác v6 ở mục 8.3)

**Tên loại**: `Mẫu TT05`

**Hướng dẫn chung (`huong_dan`)**:

```text
Tài liệu lưu trữ trong hồ sơ dự án quy hoạch, xây dựng của Việt Nam; mỗi file PDF là MỘT tài liệu, nhập liệu theo mẫu TT05. Thông tin lấy ở trang đầu (trang bìa hoặc trang có tên loại văn bản và số, ký hiệu).
Quy tắc:
1) Trang "Mục lục văn bản" / danh mục tài liệu của hồ sơ: Tên loại = 32: Khác, Trích yếu đúng "Mục lục văn bản tài liệu", các trường còn lại để trống.
2) Tên loại tài liệu theo tên loại in trên tài liệu: Quyết định → 02; Thông báo → 07; Báo cáo (cả báo cáo tóm tắt, báo cáo tổng kết, báo cáo thẩm định) → 14; Tờ trình → 15; Biên bản → 20; Hợp đồng (không gồm phụ lục hợp đồng) → 21; Công văn (văn bản có dòng "V/v" dưới số, ký hiệu, không in tên loại) → 22; Bản đồ, bản vẽ, sơ đồ quy hoạch → 30; còn lại (thuyết minh, hồ sơ, quy định quản lý, phụ lục hợp đồng, đơn, phiếu, bảng, sổ, giải trình, mục lục…) → 32: Khác. Trả đúng nguyên văn một giá trị trong danh sách, gồm cả mã số.
3) Số và Ký hiệu tách riêng từ dòng "Số: …": Số = phần số đứng đầu (giữ chữ cái dính với số như 75a, 706A; hợp đồng có năm ngay sau số thì giữ cả năm: 117/2019). Ký hiệu = phần còn lại, bắt đầu bằng dấu "/" hoặc "-" đúng như in. Ví dụ: "3900/QĐ-UBND" → Số 3900, Ký hiệu /QĐ-UBND; "362-TB/BCSĐ" → Số 362, Ký hiệu -TB/BCSĐ; "117/2019/HĐ-TVLNV" → Số 117/2019, Ký hiệu /HĐ-TVLNV; "Số: …/AEC-QH" (để trống số) → Số trống, Ký hiệu /AEC-QH. Bản đồ: Số = mã bản vẽ ở khung tên (QH-06, QH02a…), Ký hiệu trống. Số, ký hiệu và mã viết liền, bỏ mọi dấu cách bên trong ("/TTr- BQLKKT" → /TTr-BQLKKT) (QH-06, không viết "QH - 06"). Chữ Đ trong ký hiệu là chữ Đ tiếng Việt (QĐ, HĐ, BQLKKTVĐ), không bỏ dấu thành D. Không có thì để trống.
4) Ngày, tháng, năm: ngày ký / ban hành dạng dd/mm/yyyy; chỉ có tháng và năm → mm/yyyy (vd "tháng 6 năm 2020" → 06/2020); chỉ có năm → yyyy; không có → trống. Ngày, tháng viết tay vào chỗ trống ("ngày 10 tháng 2 năm 2020" viết tay) PHẢI lấy đủ (10/02/2020); chữ viết tay khó đọc thì đối chiếu "Thời gian ký" của chữ ký số nếu có. Chỗ ngày, tháng để trống (vd "Ngày: / /2020", "ngày … tháng … năm 2020") thì KHÔNG tự điền, chỉ ghi phần có (2020). Bản đồ có dòng "Kèm theo quyết định số … ngày …" đã điền ngày → lấy ngày quyết định đó; nếu không, lấy ngày / năm ở khung tên.
5) Cơ quan ban hành: tên cơ quan, tổ chức ở góc trên bên trái (dưới đó là số, ký hiệu); viết như câu thường, chỉ hoa chữ cái đầu và tên riêng, KHÔNG viết in hoa toàn bộ (vd "Ủy ban nhân dân Tỉnh Quảng Ninh"). Ở trường cơ quan ban hành (chỉ trường này) luôn viết đầy đủ chữ viết tắt, không để UBND, KKT: UBND → Ủy ban nhân dân, KKT → khu kinh tế, "UBND tỉnh" ghi kèm tên tỉnh ở dòng trên ("Uỷ ban nhân dân tỉnh Quảng Ninh"). Chỉ viết hoa chữ cái đầu tiên của tên và tên riêng, địa danh; các từ chung viết thường: "Ban quản lý khu kinh tế Vân Đồn", "Ban quản lý khu kinh tế Quảng Ninh". Có cơ quan chủ quản ở dòng trên thì ghi cả hai, cách nhau dấu cách (vd "Ủy ban nhân dân Tỉnh Quảng Ninh Ban quản lý khu kinh tế"); riêng văn bản của Đảng (góc trên trái có "Đảng bộ …" / "Tỉnh ủy …" rồi "Ban cán sự đảng …") chỉ ghi dòng cơ quan ban hành trực tiếp, vd "Ban cán sự đảng Uỷ ban nhân dân tỉnh Quảng Ninh". Hợp đồng, biên bản không có góc trên trái: chỉ ghi MỘT bên là bên giao / chủ đầu tư (bên A), không ghi bên nhận thầu. Bìa thuyết minh, hồ sơ, báo cáo của đơn vị tư vấn: ghi đơn vị tư vấn lập. Bản đồ: cơ quan phê duyệt nếu khung tên có quyết định phê duyệt đã điền số, ngày; nếu không, ghi đơn vị tư vấn thiết kế. Mục lục, đơn của cá nhân / tập thể nhân dân: trống.
6) Trích yếu nội dung: bắt đầu bằng tên loại văn bản (chỉ hoa chữ đầu) rồi trích yếu, giữ nguyên chữ trên tài liệu (giữ nguyên chữ viết tắt như UBND, HKQT, không tự viết đầy đủ), viết thường như câu: "Quyết định Phê duyệt …", "Quyết định về việc …", "Thông báo Ý kiến chỉ đạo …", "Tờ trình về việc …", "Báo cáo …", "Biên bản …". Trích yếu in "V/v" hoặc "Về việc" thì viết thường "về việc" sau tên loại ("Quyết định về việc …", "Tờ trình về việc …"); trích yếu bắt đầu bằng động từ thì giữ hoa chữ đầu như in ("Quyết định Phê duyệt …"). Chữ in hoa toàn bộ trên tài liệu thì chuyển về chữ thường, chỉ hoa tên riêng, địa danh. Cách viết hoa theo mẫu nhập liệu: luôn viết "khu vực" thường (kể cả khi tài liệu in "Khu vực"), viết hoa chữ Q của "Quy hoạch" khi là tên đồ án ("Bản đồ Quy hoạch tổng mặt bằng…", "đồ án Quy hoạch phân khu…"), "Khu kinh tế" hoa chữ K, "tỉnh Quảng Ninh" viết thường chữ tỉnh. Không thêm dấu chấm ở cuối. Công văn: bắt đầu "Về việc …" (viết đầy đủ chữ V/v), không thêm chữ Công văn. Bản đồ: tên bản vẽ (mục "Tên bản vẽ" ở khung tên, hoặc dòng tên bản đồ ở đầu; bắt đầu "Bản đồ …" hoặc "Sơ đồ …") nối tiếp tên công trình / đồ án (mục "Công trình" ở khung tên, hoặc dòng tên quy hoạch ở đầu), không ghi tỷ lệ bản vẽ. Tài liệu có tên loại là Hợp đồng: chỉ ghi tên hợp đồng in to (vd "Hợp đồng kinh tế"), không thêm nội dung; biên bản về hợp đồng vẫn ghi đủ trích yếu ("Biên bản thương thảo hoàn thiện hợp đồng về việc …"). Đơn, phiếu: chỉ ghi tên đơn, phiếu (vd "Đơn kiến nghị", "Phiếu lấy ý kiến"). Tài liệu khác: tiêu đề in trên bìa (Thuyết minh …, Hồ sơ …, Quy định quản lý …).
7) Địa chỉ: quyết định, thông báo, tờ trình, công văn, biên bản luôn để trống. Chỉ điền khi tài liệu có dòng địa điểm ghi riêng (dòng địa danh ở đầu bản đồ, "Địa điểm: …" ở khung tên hoặc bìa), dạng "Xã …, Huyện …, Tỉnh …" (viết hoa chữ đầu Xã, Huyện, Tỉnh), chép đủ mọi địa danh trong dòng đó (nhiều xã thì giữ cả: "Xã A, B, Huyện C, Tỉnh D"); chữ quá nhỏ, mờ không đọc chắc chắn thì để trống. Không lấy địa danh nằm trong câu trích yếu hay tên đồ án. Không có → trống.
```

**Các trường**:

| Tên cột | Biến | Chuẩn hoá | Bắt buộc | Mô tả gửi mô hình |
|---|---|---|---|---|
| Tên loại tài liệu | `loai_tai_lieu` | Danh sách (9 giá trị ở mục 1, giữ dấu cách cuối) | có | Mã và tên loại tài liệu theo tên loại in ở trang đầu, chọn đúng nguyên văn một giá trị trong danh sách |
| Số của tài liệu | `so` | Giữ nguyên | không | Số của tài liệu ở trang đầu: chỉ phần số đứng trước ký hiệu (bản đồ: mã bản vẽ ở khung tên) |
| Ký hiệu của tài liệu | `ky_hieu` | Giữ nguyên | không | Ký hiệu của tài liệu ở trang đầu: phần sau số, giữ dấu gạch chéo hoặc gạch ngang đứng đầu |
| Ngày, tháng, năm tài liệu | `ngay` | Ngày dd/mm/yyyy (giá trị `mm/yyyy` / `yyyy` được giữ nguyên) | không | Ngày tháng năm của tài liệu ở trang đầu: dd/mm/yyyy, thiếu ngày thì mm/yyyy, chỉ có năm thì yyyy |
| Tên cơ quan, tổ chức, cá nhân ban hành tài liệu | `tac_gia` | Giữ nguyên | không | Tên cơ quan, tổ chức, cá nhân ban hành tài liệu ở trang đầu, kèm cơ quan chủ quản nếu có, viết đầy đủ chữ viết tắt, không viết in hoa toàn bộ; văn bản của Đảng bỏ dòng tỉnh ủy, đảng bộ, chỉ ghi cơ quan ban hành trực tiếp |
| Trích yếu nội dung | `trich_yeu` | Giữ nguyên | có | Trích yếu nội dung ở trang đầu: tên loại văn bản rồi nội dung trích yếu, giữ nguyên chữ và chữ viết tắt trên tài liệu; riêng đơn, phiếu và tài liệu có tên loại là hợp đồng chỉ ghi tên tài liệu in to, không thêm nội dung (biên bản vẫn ghi đủ trích yếu) |
| Địa chỉ | `dia_chi` | Giữ nguyên | không | Địa điểm dự án ghi riêng trên bản đồ, báo cáo, thuyết minh, hồ sơ (dòng địa điểm) dạng Xã, Huyện, Tỉnh; quyết định, thông báo, tờ trình, công văn, biên bản để trống; không có thì để trống |

Lưu ý khi sửa loại này trong app (vì cách lõi chuẩn hoá giá trị, `core/chuan_hoa.rs`):

- **Ví dụ cụ thể chỉ đặt trong Hướng dẫn chung, không đặt trong Mô tả trường.**
  - App coi giá trị trả về là "chép mẫu" và xoá trắng nếu giá trị (≥ 6 ký tự, sau khi bỏ dấu) có trong mô tả của trường.
  - Ví dụ: mô tả Ký hiệu có `/QĐ-UBND` thì mọi ký hiệu `/QĐ-UBND` bị xoá. Mô tả Trích yếu có "Mục lục văn bản tài liệu" thì trích yếu của trang mục lục bị xoá.
- **Mô hình phải trả đủ cả mã ("02: Quyết định").**
  - Chuẩn hoá Danh sách không khớp "Quyết định" với "02: Quyết định". Trả thiếu mã thì ô thành trống. Hướng dẫn đã yêu cầu trả cả mã.
- **Không bật trang đọc riêng.** Nguồn URL luôn gửi cả file (Nâng cao của đầu vào chỉ áp dụng cho thư mục máy). Câu lệnh đã ghi "thông tin lấy ở trang đầu".

## 3. Tỉ lệ khớp từng vòng

Từ vòng 2 đến vòng 5 chỉ chạy 13 file. 3 file trên 15 MB tạm bỏ vì Vertex không tải được qua URL (mục 5).

| Vòng | Thay đổi chính | File | Khớp đúng | Khớp gần |
|---|---|---|---|---|
| v1 | Bản đầu: quy tắc 1–7 | 16 (3 lỗi 400) | 71/112 = 63,4% (13 file: 64/91 = 70,3%) | 73,2% (13 file: 82,4%) |
| v2 | Mã viết liền, chữ Đ, ngày viết tay, Đảng, hợp đồng chỉ bên A, "về việc" viết thường, tên bản đồ lấy theo khung tên, hợp đồng / đơn chỉ ghi tên | 13 | 66/91 = 72,5% | 81/91 = 89,0% |
| v3 | Viết đầy đủ chữ viết tắt ở cơ quan, cách viết hoa theo mẫu, văn bản hành chính không có địa chỉ | 13 | 69/91 = 75,8% | 81/91 = 89,0% |
| v4 | Chỉ viết đầy đủ chữ viết tắt ở cơ quan (giữ UBND trong trích yếu), địa chỉ chép đủ, đơn / phiếu chỉ ghi tên (đưa vào mô tả) | 13 | 70/91 = 76,9% | 82/91 = 90,1% |
| v5 | Quy tắc Đảng, chữ viết tắt, địa chỉ đưa vào mô tả trường | 13 | 70/91 = 76,9% | 83/91 = 91,2% |
| **v6 (cuối, chạy qua app)** | Biên bản về hợp đồng vẫn ghi đủ trích yếu; nạp loại từ file của người dùng; đọc cả 3 file lớn | **16** | **87/112 = 77,7%** (13 file: 71/91 = 78,0%) | **102/112 = 91,1%** (13 file: 91,2%) |

Tỉ lệ khớp từng cột ở vòng cuối (16 file):

| Cột | Khớp đúng | Khớp gần |
|---|---|---|
| Tên loại tài liệu | 16 | 16 |
| Số | 15 | 15 |
| Ký hiệu | 14 | 15 |
| Ngày | 14 | 14 |
| Cơ quan ban hành | 8 | 14 |
| Trích yếu | 5 | 13 |
| Địa chỉ | 15 | 15 |

Gemini trả kết quả hơi khác nhau giữa các lần chạy, dù câu lệnh giống nhau. Cùng một quy tắc, lần này đúng, lần sau có thể sai (ví dụ cơ quan của văn bản Đảng). Vì vậy chênh 1–2 ô giữa các vòng là bình thường.

## 4. Ô còn lệch ở vòng cuối và lý do

**Không sửa được bằng metadata vì mẫu nhập tay không nhất quán hoặc có lỗi gõ:**

- **Trích yếu**: lệch đúng/sai phần lớn chỉ do viết hoa và lỗi gõ trong mẫu.
  - Viết hoa: tài liệu in "Khu vực Cái Rồng", mẫu ghi "khu vực". Mô hình vẫn hay giữ chữ hoa dù đã dặn.
  - Lỗi gõ trong mẫu: "chỉ phí" (tài liệu in "chi phí"), "Vần Đôn", "chỉ tiết", "hàng sửa chữa" (tài liệu in "hangar").
  - Vì vậy trích yếu chỉ 5/16 khớp đúng nhưng 13/16 khớp gần.
- **Cơ quan**: chủ yếu lệch viết hoa: "Ban Quản lý Khu kinh tế" so với "Ban quản lý khu kinh tế"; "Tỉnh" so với "tỉnh"; "Ủy" so với "Uỷ". Chính mẫu cũng viết lúc "tỉnh", lúc "Tỉnh".
- **84/90/2 Ký hiệu**: mẫu ghi `/TB-BCSĐ`, nhưng văn bản cùng loại 84/90/4 trong mẫu lại ghi `-TB/BCSĐ`. App trả `-TB/BCSĐ`, đúng như in trên tài liệu.
- **83/89/10 (bản đồ QH-06)**:
  - Mẫu ghi cơ quan là đơn vị tư vấn, năm 2020, trích yếu chỉ có tên bản vẽ.
  - 13 bản vẽ khác cùng hồ sơ trong mẫu lại ghi cơ quan phê duyệt, ngày quyết định 09/12/2020, kèm tên công trình. App đi theo cách làm của số đông.
  - Ngày app trả (29/10/2019) cũng sai: chữ trong khung tên khổ A0 quá nhỏ.
- **83/89/3 (hồ sơ 68 MB)**: mẫu ghi trích yếu "Hồ sơ Quy hoạch xây dựng", app ghi "Thuyết minh Quy hoạch …". File quá lớn nên app chỉ gửi 4 trang đầu và trang cuối; chưa rõ trang bìa mẫu dùng là trang nào. Các ô còn lại của file này khớp.
- **58/64/11 Địa chỉ**: mẫu lấy "Khu vực Cái Rồng, …" từ câu trích yếu của hợp đồng. Điều này trái với quy tắc chung của mẫu: các quyết định, tờ trình cùng chủ đề đều để trống địa chỉ.

**Mô hình đọc sai:**

- **58/64/8 Số**: mẫu `76a`, app `762`. Chữ "a" đánh máy hoặc viết tay bị đọc thành "2".
- **58/64/11 Ký hiệu**: mẫu `/HĐ-TVLNV`, app `/HD-TVLNV`. Mô hình bỏ dấu Đ dù đã dặn.
- **58/64/12 Ngày**: mẫu `10/02/2020`, app `02/2020`. Ngày viết tay, mô hình không đọc được. Đã dặn đối chiếu thời gian ký số nhưng mô hình không làm theo.
- **84/91/2 Trích yếu**: app chỉ lấy dòng đầu của tiêu đề (file 24 MB, cũng đọc qua đường tải về máy).
- **84/90/2 Cơ quan**: app ghi "Ban cán sự đảng Ủy ban nhân dân tỉnh", thiếu "Quảng Ninh". Lần chạy khác lại đúng.

## 5. Code đã sửa (chỉ trong `core/`, chưa commit)

1. `sohoa-sm/src/chuc_nang/boc_tach/core/chay.rs`: sửa lỗi thật, ảnh hưởng tới người dùng.
   - Lỗi: nguồn URL (không phải GCS) có file trên 15 MB thì Vertex báo `400 File content exceeded the size limit. max_bytes_fetched: 15728640`; file 68 MB thì báo `400 Request contains an invalid argument`. App ghi lỗi cho file đó. Trong bộ thử có 3/16 file như vậy.
   - Sửa: gặp đúng 2 lỗi này thì tải file về máy rồi đọc như file trên máy. Gửi PDF các trang cần đọc; vẫn quá 15 MB thì gửi 4 trang đầu và trang cuối (cách làm sẵn có của app).
   - URL `storage.googleapis.com` không bị ảnh hưởng, vì app đọc thẳng bucket.
   - Thêm hàm `url_qua_lon` và test `url_qua_lon_thi_tai_ve_may`. 9 test của `core::chay` đều qua.
2. `sohoa-sm/src/chuc_nang/boc_tach/core/thu_quota.rs`: công cụ thử chạy tay (bị `#[ignore]`), không ảnh hưởng app.
   - `DEMA4_FILE_LOAI=<file loai_tai_lieu.json>` để chọn loại của người dùng.
   - `DEMA4_PDF=<file .txt>` đọc danh sách URL, giữ thứ tự.
   - Nguồn URL thì cột Tên file ghi cả URL, vì tên file trùng nhau giữa các thư mục.

Không sửa `gui/**`, `giao_dien/**`, `.sohoa-sm.cfg`. Không build release, không đụng tới app đang chạy.

## 6. Cách đưa vào app và cách người dùng chọn dùng

- **Cách đưa vào**: thêm bản ghi "Mẫu TT05" vào cuối file loại tài liệu của người dùng: `~/Library/Application Support/sohoa-sm/boc_tach/loai_tai_lieu.json`. Bản sao lưu: `loai_tai_lieu.json.truoc-mau-tt05-261213`, cùng thư mục.
- **Lý do chọn file này**:
  - App đọc loại tài liệu từ file này lúc mở. Người dùng thêm loại trong hộp "Chỉnh sửa loại" cũng ghi vào đây.
  - Loại có sẵn trong `co_san()` chỉ dùng khi chưa có file này, nên máy đã có file (như máy này) sẽ không thấy loại mới nếu thêm vào code.
  - Loại tài liệu không nằm trong `.sohoa-sm.cfg`, nên không cần sửa file đó.
  - Lần chạy cuối nạp đúng file này qua `loai_tai_lieu::doc`, chứng tỏ app đọc được.
- **Cách dùng**:
  1. Mở lại app (phiên chính lo việc này).
  2. Ở màn Bóc tách, chọn loại tài liệu **"Mẫu TT05"**.
  3. Chọn đầu vào là kho chứa PDF (URL công khai) và mô hình Gemini.
  4. Chạy. Kết quả ra Excel / Sheet với 7 cột đúng tên cột của mẫu.
- **Lưu ý quan trọng**: app đang chạy giữ danh sách loại cũ trong bộ nhớ. Nếu trước khi mở lại app, người dùng thêm, sửa hoặc xoá một loại trong app đang mở, app sẽ ghi đè file và **mất "Mẫu TT05"**. Khi đó chép lại bản ghi từ `/private/tmp/claude-501/s/584503786297/scratchpad/meta-tt05/loai_v7.json` (bản hiện tại, có chuẩn hoá viết hoa).

## 7. File liên quan

- Excel kết quả lần chạy cuối (file mới, không ghi vào Sheet mẫu): `/private/tmp/claude-501/s/584503786297/scratchpad/meta-tt05/kq_cuoi.xlsx`
- Excel từng vòng: `/private/tmp/claude-501/s/584503786297/scratchpad/meta-tt05/kq_v1.xlsx` … `kq_v5.xlsx`
- Metadata từng vòng: `/private/tmp/claude-501/s/584503786297/scratchpad/meta-tt05/loai_v1.json` … `loai_v6.json`; hướng dẫn chung `hd_v*.txt`, mô tả trường `mt_v*.json`
- Bộ thử: `/private/tmp/claude-501/s/584503786297/scratchpad/meta-tt05/urls.txt` (16 URL); bảng mẫu đã đọc: `mau.json`
- Script: `chay.py` (chạy thu_quota, đường dẫn khoá chỉ truyền qua biến môi trường, không in), `so_sanh.py` (so từng ô với mẫu)

Lệnh chạy lại vòng cuối:

```text
CHE_DO=pdf ~/.claude/skills/.venv/bin/python3 chay.py "$HOME/Library/Application Support/sohoa-sm/boc_tach/loai_tai_lieu.json" kq.xlsx urls.txt
~/.claude/skills/.venv/bin/python3 so_sanh.py kq.xlsx -v
```

## 8. Chuẩn hoá viết hoa

### 8.1 Quy tắc viết hoa (theo đa số dòng trong tab `mau`)

| Cột | Quy tắc | Số dòng trong mẫu (đa số / còn lại) |
|---|---|---|
| Cơ quan ban hành | "Ủy ban nhân dân", viết đầy đủ, không viết tắt UBND; "Uỷ" chuyển thành "Ủy" | Ủy 16 / Uỷ 14 |
| Cơ quan ban hành | "Tỉnh Quảng Ninh", "Huyện Vân Đồn", "Xã Đông Xá": hoa chữ đầu cấp hành chính | Tỉnh 25 / tỉnh 3 |
| Cơ quan ban hành | "Ban quản lý khu kinh tế …": chỉ hoa chữ B; KKT viết thành "khu kinh tế" | thường 34 / không có dòng viết khác; KKT 4 dòng |
| Cơ quan ban hành | "Công ty Cổ phần …"; CP viết thành "Cổ phần" | 8 / 2 |
| Cơ quan ban hành | Tên riêng giữ đúng cách viết đa số: "Cục Hàng không Việt Nam", "Viện nghiên cứu thiết kế đô thị", "Công ty Cổ phần công nghệ dịch vụ Tài nguyên và môi trường"… | theo từng tên |
| Trích yếu | Chữ đầu viết hoa; sau tên loại viết "về việc" (thường); công văn bắt đầu "Về việc" | về việc 16 / Về việc 7 (đều ở đầu câu) |
| Trích yếu | "khu vực", "tỉnh Quảng Ninh", "huyện Vân Đồn", "khu đô thị", "gói thầu", "đồ án", "phân khu", "phê duyệt", "cơ quan": chữ thường | khu vực 62/0; tỉnh 52/0; gói thầu 12/2; đồ án 13/11; phê duyệt 14/3; cơ quan 3/1 |
| Trích yếu | "Quy hoạch", "Điều chỉnh", "Khu kinh tế", "Dự án", "Nhiệm vụ", "Tư vấn", "Nhà ga hàng hóa", "Hangar", "Cảng hàng không quốc tế": hoa chữ đầu | Quy hoạch 89/0; Điều chỉnh 49/0; Khu kinh tế 56/0; Tư vấn 18/2; Hangar 4/3 (HANGAR) |
| Trích yếu | "Quyết định Phê duyệt" (động từ đứng ngay sau tên loại) | 3/0 |
| Trích yếu | Địa danh: Cái Rồng, Vân Đồn, Bắc Cái Bầu, Đông Xá, Quảng Ninh, Hòn Rồng | — |
| Trích yếu | Bỏ dấu chấm cuối | đa số không có dấu chấm |
| Địa chỉ | "Xã …, Huyện …, Tỉnh …", "Thị trấn", "Khu vực", "Khu kinh tế": hoa chữ đầu | Tỉnh 14/0; Huyện 11/0; Xã 12/0 |
| Ký hiệu | Chữ Ð (eth, U+00D0) chuyển thành Đ; "QD" chuyển thành "QĐ" | — |

Có 2 điểm **khác ví dụ trong yêu cầu của phiên chính**. Tôi làm theo đa số trong mẫu:

- Mẫu viết "Ủy ban nhân dân **Tỉnh** Quảng Ninh" (25 dòng), không phải "tỉnh" (3 dòng).
- Mẫu viết "Ban **quản lý khu** kinh tế" (34 dòng), không có dòng nào viết "Ban Quản lý Khu kinh tế".

Muốn đổi thì chỉ cần sửa danh sách cụm của trường. Không phải sửa code.

### 8.2 Bảng mẫu đã chuẩn hoá

- Đã ghi vào **tab mới `mau_chuan_hoa`** trong cùng Sheet "Mẫu TT05" (service account ghi được). Tab `mau` gốc không bị đụng tới.
- Dùng đúng quy tắc 8.1 (bản Python giống hệt code app), cộng thêm các sửa riêng sau:
  - Lỗi gõ rõ ràng: "chỉ phí"/"chi·phí" thành "chi phí"; "chỉ tiết" thành "chi tiết"; "Vần Đôn" thành "Vân Đồn"; "phân sân đỗ" thành "phần sân đỗ"; "hàng sửa chữa tàu bay" thành "Hangar sửa chữa tàu bay"; "tý lệ" thành "tỷ lệ"; "Cải Rồng" thành "Cái Rồng"; "phần khu xây dựng" thành "phân khu xây dựng"; "1/⁄2.000" thành "1/2.000"; "nội dụng" thành "nội dung".
  - "thương thảo hoàn thiện hợp đồng" thành "thương thảo **và** hoàn thiện hợp đồng". Đã xem trang 1 của 58/64/10: tài liệu in có chữ "và".
  - Ký hiệu 84/90/2: `/TB-BCSĐ` thành `-TB/BCSĐ`. Đã xem trang 1: tài liệu in "Số: 348 -TB/BCSĐ", và 84/90/4 cùng loại cũng nhập như vậy.
  - Cơ quan "Ban quản lý khu kinh tế Tỉnh Quảng Ninh" (1 dòng) thành "Ban quản lý khu kinh tế Quảng Ninh", theo 7 dòng ghi cùng cơ quan này.
- **60 ô đã đổi** liệt kê ở mục 8.6 để người dùng duyệt.
- Một tác dụng phụ cần duyệt: ô 55/60/13 có "liên danh tư vấn" bị đổi thành "Tư vấn", vì "Tư vấn" viết hoa ở 18/20 dòng.

### 8.3 Đưa chuẩn hoá vào app

- **Code mới, chỉ trong `core/`:** thêm cách chuẩn hoá thứ 6 là **"Viết hoa theo danh sách"** (`viet_hoa_theo_danh_sach`).
  - Danh sách giá trị của trường (`danh_sach`) dùng làm từ điển. Mỗi dòng là cách viết chuẩn của một cụm (vd "khu vực"), hoặc `biến thể => chuẩn` để viết đầy đủ chữ tắt (vd "UBND => Ủy ban nhân dân").
  - So khớp không phân biệt hoa thường; "Uỷ" khớp với "Ủy", "hoà" khớp với "hòa". Cụm dài được thử trước. Dấu câu quanh cụm giữ nguyên. Có dấu câu chen giữa thì không khớp ("Tỉnh, Quảng Ninh" không đổi).
  - Từ ghép bằng `-` hoặc `/` được khớp từng đoạn (`/QD-UBND` thành `/QĐ-UBND`).
  - Sau đó: chữ đầu giá trị viết hoa, bỏ dấu chấm cuối, chữ Ð thành Đ. Từ không có trong danh sách giữ nguyên.
  - **Chỉ chạy khi trường chọn cách chuẩn hoá này.** Các loại tài liệu khác và các cách chuẩn hoá cũ không đổi; có test kiểm tra điều này.
- **File đã sửa:**
  - `sohoa-sm/src/chuc_nang/boc_tach/core/loai_tai_lieu.rs`: thêm biến thể `VietHoaTheoDanhSach`, tên hiện "Viết hoa theo danh sách"; `TAT_CA` từ 5 lên 6 nên tự hiện trong ô chọn của hộp sửa loại, không phải sửa giao diện.
  - `sohoa-sm/src/chuc_nang/boc_tach/core/chuan_hoa.rs`: thêm `viet_hoa_theo_danh_sach`, `sua_doan`, `tach_tu`, `khoa_tu` và test `viet_hoa_theo_danh_sach_cum`. Test `core::chuan_hoa` (7), `core::loai_tai_lieu`, `core::cau_lenh`, `gui::hop_loai` đều qua.
  - `sohoa-sm/src/chuc_nang/boc_tach/core/thu_quota.rs`: `max_tokens` mặc định đổi từ 4096 lên 8192, như mặc định Nâng cao của app. Ở 4096, Gemini 2.5 dùng hết token cho phần suy nghĩ và 1 file không trả JSON (vòng 7). Có thể đặt khác bằng `DEMA4_MAX_TOKENS`.
- **Loại "Mẫu TT05" bản v7** (đã ghi vào `~/Library/Application Support/sohoa-sm/boc_tach/loai_tai_lieu.json`; sao lưu trước khi sửa: `loai_tai_lieu.json.truoc-chuan-hoa-viet-hoa-261213`):
  - Ký hiệu: Viết hoa theo danh sách, danh sách `QD => QĐ`.
  - Cơ quan ban hành, Trích yếu, Địa chỉ: Viết hoa theo danh sách, dùng danh sách cụm ở 8.4.
  - Hướng dẫn chung thêm 2 ý so với v6:
    - Giữ "tỷ lệ 1/2000" khi nó nằm trong tên đồ án; chỉ bỏ tỷ lệ của riêng bản vẽ. Bản v6 làm mất "tỷ lệ 1/2000" ở trích yếu của bản đồ 84/91/6.
    - Bỏ phần viết tắt cơ quan chủ quản sau dấu gạch ("… quốc gia – BXD").
- **Giới hạn của giao diện:** hộp "Chỉnh sửa loại" (`gui/hop_loai.rs`, không thuộc phạm vi tôi được sửa) chỉ hiện ô nhập danh sách khi chọn "Danh sách". Với "Viết hoa theo danh sách", danh sách vẫn được giữ khi lưu, nhưng người dùng chưa sửa được trong app (sửa trong file JSON). Muốn sửa được trong app thì đổi điều kiện ở `hop_loai.rs` dòng 235 thành `DanhSach || VietHoaTheoDanhSach`. Danh sách không được chứa dấu `,` hoặc `;`, vì hộp sửa tách giá trị theo các dấu đó; danh sách hiện tại không có.

### 8.4 Danh sách cụm đang dùng

- **Cơ quan ban hành** (22): Ủy ban nhân dân · UBND => Ủy ban nhân dân · KKT => khu kinh tế · CP => Cổ phần · Tỉnh Quảng Ninh · Huyện Vân Đồn · Xã Đông Xá · Ban quản lý khu kinh tế · Ban cán sự đảng · Công ty Cổ phần · Cục Hàng không Việt Nam · Viện nghiên cứu thiết kế đô thị · Viện quy hoạch đô thị và nông thôn quốc gia · Trung tâm kiến trúc quy hoạch Hà Nội · tư vấn xây dựng và dịch vụ hàng không · công nghệ dịch vụ Tài nguyên và môi trường · Bộ Giao thông vận tải · Bộ tài nguyên và môi trường · Cục đo đạc và bản đồ · Sở Xây dựng · Vân Đồn · Quảng Ninh
- **Trích yếu** (45): khu vực · Khu kinh tế · tỉnh Quảng Ninh · huyện Vân Đồn · Quy hoạch · Điều chỉnh · cục bộ · khu đô thị · về việc · phê duyệt · Quyết định Phê duyệt · Dự án · Nhiệm vụ · gói thầu · Tư vấn · đồ án · phân khu · xây dựng · tỷ lệ · khu chức năng · Nhà ga hàng hóa · Hangar · sân đỗ · tàu bay · Cảng hàng không quốc tế · hạng mục · nhà thầu · lựa chọn · chỉ định · khảo sát địa hình · thương thảo · hoàn thiện · nghiệm thu · lấy ý kiến · cộng đồng dân cư · cơ quan · Ý kiến chỉ đạo · Thường trực · thị trấn · Cái Rồng · Vân Đồn · Bắc Cái Bầu · Đông Xá · Quảng Ninh · Hòn Rồng
- **Địa chỉ** (8): Xã · Huyện · Tỉnh · Thị trấn · Khu vực · Khu kinh tế · Vân Đồn · Quảng Ninh
- **Ký hiệu** (1): QD => QĐ. Không thêm "HD => HĐ", vì "HD" là ký hiệu hợp lệ của Hướng dẫn.

Danh sách cụm gắn với dữ liệu dự án Vân Đồn, Quảng Ninh. Dự án khác cần thêm địa danh và tên cơ quan của dự án đó.

### 8.5 Kết quả các vòng sau chuẩn hoá (16 file, so với tab `mau_chuan_hoa`)

| Vòng | Thay đổi | Khớp đúng | Khớp gần |
|---|---|---|---|
| (v6 so với bảng chuẩn hoá) | Kết quả cũ của v6, chỉ chuẩn hoá phía mẫu | 89/112 = 79,5% | 91,1% |
| v7 | Thêm "Viết hoa theo danh sách" cho 4 trường; sửa hướng dẫn | 96/112 = 85,7% | 88,4% (1 file không trả JSON vì max_tokens 4096) |
| v8 | max_tokens 8192; thêm "cơ quan"; thống nhất tên "Ban quản lý khu kinh tế Quảng Ninh" | 98/112 = 87,5% | 88,4% |
| **v9 (cuối)** | Ký hiệu khớp từng đoạn (QD => QĐ) | **99/112 = 88,4%** | **102/112 = 91,1%** |

Từng cột ở v9 (khớp đúng):

| Cột | Khớp đúng |
|---|---|
| Tên loại | 15/16 |
| Số | 15/16 |
| Ký hiệu | 15/16 |
| Ngày | 13/16 |
| Cơ quan | 16/16 |
| Trích yếu | 11/16 |
| Địa chỉ | 14/16 |

Kết quả Gemini thay đổi giữa các lần chạy:

- Cùng file 84/91/7, v6 đọc đúng số 3900 và ngày 09/10/2020; v7 và v8 đọc thành "J700" và 04/10; v9 đọc đúng số nhưng ngày ra 22/10.
- 58/64/25 đúng là Công văn ở v6–v8, nhưng v9 xếp thành Báo cáo.

Vì vậy tỉ lệ khớp đúng dao động khoảng ±2 điểm giữa các lần chạy.

**13 ô còn lệch ở v9:**

Mô hình đọc sai (6 ô):

- 84/91/7 Ngày: `22/10/2020`, đúng là `09/10/2020`. Bản scan 14 trang, kết quả thay đổi giữa các lần chạy.
- 58/64/12 Ngày: `02/2020`, đúng là `10/02/2020`. Ngày viết tay.
- 58/64/8 Số: `762`, đúng là `76a`.
- 58/64/11 Ký hiệu: `/HD-TVLNV`, đúng là `/HĐ-TVLNV`. Không sửa bằng danh sách được, vì HD còn là ký hiệu của Hướng dẫn.
- 58/64/25 Tên loại: Báo cáo, đúng là Công văn. Kết quả thay đổi giữa các lần chạy; trích yếu vì thế bị thêm chữ "Báo cáo" ở đầu, nhưng vẫn khớp gần.
- 84/91/2 và 84/91/4 Trích yếu: thiếu dấu phẩy ("Bắc Cái Bầu Khu kinh tế"), "Giải trình" viết hoa, thêm "xây dựng". Hai ô này vẫn khớp gần.

Mẫu nhập không theo quy tắc chung hoặc không kiểm chứng được (5 ô, đều có ở báo cáo vòng 1–6):

- 83/89/10 (bản đồ QH-06): Ngày, Trích yếu, Địa chỉ. Mẫu nhập khác 13 bản vẽ cùng hồ sơ.
- 83/89/3 Trích yếu: "Hồ sơ Quy hoạch xây dựng"; với file 68 MB, app chỉ gửi 4 trang đầu và trang cuối.
- 58/64/11 Địa chỉ: mẫu lấy địa danh từ câu trích yếu của hợp đồng.

Tôi không đổi nội dung các ô ở nhóm sau trong tab `mau_chuan_hoa`, vì đây là chuyện nội dung chứ không phải viết hoa hay lỗi gõ. Nếu người dùng xác nhận theo quy tắc chung (bản đồ ghi cơ quan phê duyệt; hợp đồng để trống địa chỉ), thì sửa 3 ô của 83/89/10 và 58/64/11, tỉ lệ khớp đúng của v9 lên khoảng 91%.

File của phần này:

- Kết quả lần cuối: `/private/tmp/claude-501/s/584503786297/scratchpad/meta-tt05/kq_v9.xlsx`
- Bảng chuẩn hoá: `mau_chuan_hoa.json`
- Danh sách ô đã đổi: `o_da_doi.json`
- Script: `chuan_hoa_mau.py` (sinh bảng chuẩn hoá), `norm.py` (bản Python của quy tắc), `tu_dien.py` (danh sách cụm), `ghi_tab.py` (ghi tab mới), `tao_loai_v7.py`

Tất cả nằm cùng thư mục scratchpad trên. So sánh: `MAU=mau_chuan_hoa.json so_sanh.py kq.xlsx -v`.

### 8.6 Các ô đã đổi (bản theo đa số mẫu)

Đã thay bằng bảng 9.5, theo quy tắc hành chính người dùng chọn.

## 9. Viết hoa theo chuẩn văn bản hành chính (quyết định của người dùng, vòng 10–11)

Mục này thay cho quy tắc theo đa số mẫu ở 8.1, danh sách cụm ở 8.4 và bảng ô đổi ở 8.6. Phần code mô tả ở 8.3 giữ nguyên.

### 9.1 Kết quả

**Chạy 16 file bằng lõi app, so với tab `mau_chuan_hoa` mới: khớp đúng 102/112 = 91,1%, khớp gần 103/112 = 92,0%.** Đạt mục tiêu ≥ 90%.

Đã dùng 2/2 vòng Gemini:

| Vòng | Thay đổi | Khớp đúng | Khớp gần |
|---|---|---|---|
| v10 | Quy tắc hành chính, sửa 3 ô nội dung, sửa lại ô 55/60/13 | 101/112 = 90,2% (so với tab cuối: 102/112 = 91,1%) | 92,9% |
| **v11 (cuối)** | Thêm cụm "tư vấn", "dự án" viết thường | **102/112 = 91,1%** | **92,0%** |

Khớp đúng từng cột ở v11:

| Cột | Khớp đúng |
|---|---|
| Tên loại | 16/16 |
| Số | 14/16 |
| Ký hiệu | 15/16 |
| Ngày | 14/16 |
| Cơ quan | 15/16 |
| Trích yếu | 13/16 |
| Địa chỉ | 15/16 |

**10 ô còn lệch ở v11, đều do mô hình đọc sai hoặc kết quả thay đổi giữa các lần chạy, không còn ô nào lệch vì viết hoa:**

- **83/89/10 (bản đồ QH-06), 4 ô:**
  - Ngày `01/2020`, đúng là `09/12/2020`.
  - Cơ quan ra đơn vị tư vấn, đúng là Cục Hàng không Việt Nam (v10 đọc đúng).
  - Trích yếu ghép theo dòng tên ở đầu bản vẽ thay vì mục "Công trình" của khung tên.
  - Địa chỉ đọc sai địa danh ("Xã Kết").
  - Lý do: chữ trong khung tên khổ A0 quá nhỏ khi mô hình đọc cả file.
- **58/64/12, 2 ô:** Số `376`, đúng là `236`; Ngày `2020`, đúng là `10/02/2020`. Cả hai viết tay.
- **58/64/8 Số:** `762`, đúng là `76a`.
- **58/64/11 Ký hiệu:** `/HD-TVLNV`, đúng là `/HĐ-TVLNV`. Không sửa bằng danh sách được, vì "HD" còn là ký hiệu của Hướng dẫn.
- **84/91/2 Trích yếu:** chỉ lấy dòng đầu của tiêu đề (file 24 MB, đọc 5 trang qua đường tải về máy). v10 đọc đủ.
- **84/91/4 Trích yếu:** thêm "xây dựng" và thiếu dấu phẩy; vẫn khớp gần.

### 9.2 Quy tắc viết hoa (Nghị định 30/2020/NĐ-CP, Phụ lục II)

| Cột | Quy tắc | Ví dụ |
|---|---|---|
| Cơ quan ban hành | Hoa chữ đầu của từ chỉ loại hình cơ quan, tổ chức (Ủy ban nhân dân, Ban, Bộ, Cục, Sở, Viện, Trung tâm, Công ty Cổ phần) và chữ đầu của cụm chỉ chức năng, lĩnh vực; địa danh viết hoa; tỉnh, huyện, xã đứng sau tên cơ quan viết thường | Ủy ban nhân dân tỉnh Quảng Ninh Ban Quản lý Khu kinh tế · Ban Quản lý Khu kinh tế Vân Đồn · Ủy ban nhân dân huyện Vân Đồn · Bộ Tài nguyên và Môi trường Cục Đo đạc và Bản đồ · Viện Nghiên cứu thiết kế đô thị · Công ty Cổ phần Tư vấn xây dựng và dịch vụ hàng không |
| Cơ quan ban hành | Viết đầy đủ chữ tắt; "Uỷ" chuyển thành "Ủy" | UBND → Ủy ban nhân dân · KKT → Khu kinh tế · CP → Cổ phần |
| Trích yếu | Chữ đầu câu hoa; tên riêng, địa danh, tên cơ quan hoa; danh từ chung viết thường, kể cả khi tài liệu in hoa | Quyết định phê duyệt quy hoạch phân khu tỷ lệ 1/2000 khu vực Cái Rồng, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh |
| Trích yếu | "Khu kinh tế Vân Đồn", "Cảng hàng không quốc tế Vân Đồn", "Ban Quản lý Khu kinh tế", "Ban cán sự đảng", "Thường trực" là tên riêng hoặc tên cơ quan nên viết hoa | — |
| Địa chỉ | Giữ quy ước của mẫu: "Xã …, Huyện …, Tỉnh …" | Xã Đông Xá, Huyện Vân Đồn, Tỉnh Quảng Ninh |
| Ký hiệu | Ð (eth) chuyển thành Đ; QD chuyển thành QĐ | /QĐ-BQLKKT |

Hai điểm tôi tự chọn khi Nghị định 30 không ghi rõ, người dùng có thể đổi trong danh sách cụm:

- Tên doanh nghiệp: chỉ hoa chữ đầu của cụm lĩnh vực ("Công ty Cổ phần Tư vấn xây dựng và dịch vụ hàng không"), không hoa từng từ.
- Tên viện: "Viện Quy hoạch đô thị và nông thôn quốc gia" theo cùng cách đó, dù tên giao dịch chính thức của viện này hay viết "Viện Quy hoạch Đô thị và Nông thôn Quốc gia".

### 9.3 Danh sách cụm đang dùng (loại "Mẫu TT05" bản v11)

- **Cơ quan ban hành** (23): Ủy ban nhân dân · UBND => Ủy ban nhân dân · KKT => Khu kinh tế · CP => Cổ phần · tỉnh Quảng Ninh · huyện Vân Đồn · xã Đông Xá · Ban Quản lý Khu kinh tế · Ban cán sự đảng · Công ty Cổ phần · Cục Hàng không Việt Nam · Viện Nghiên cứu thiết kế đô thị · Viện Quy hoạch đô thị và nông thôn quốc gia · Trung tâm Kiến trúc quy hoạch Hà Nội · Trung tâm Hỗ trợ phát triển khoa học kỹ thuật · Tư vấn xây dựng và dịch vụ hàng không · Công nghệ dịch vụ tài nguyên và môi trường · Bộ Giao thông vận tải · Bộ Tài nguyên và Môi trường · Cục Đo đạc và Bản đồ · Sở Xây dựng · Vân Đồn · Quảng Ninh
- **Trích yếu** (51): khu vực · Khu kinh tế · Ban Quản lý Khu kinh tế · tỉnh Quảng Ninh · huyện Vân Đồn · xã Đông Xá · thị trấn Cái Rồng · quy hoạch · điều chỉnh · cục bộ · khu đô thị · về việc · phê duyệt · nhiệm vụ · tư vấn · dự án · gói thầu · đồ án · phân khu · xây dựng · tỷ lệ · khu chức năng · nhà ga hàng hóa · hangar · sân đỗ · tàu bay · Cảng hàng không quốc tế · hạng mục · nhà thầu · lựa chọn · chỉ định · khảo sát địa hình · thương thảo · hoàn thiện · nghiệm thu · lấy ý kiến · cộng đồng dân cư · cơ quan · ý kiến chỉ đạo · Thường trực · Ban cán sự đảng · tổ chuyên gia · hồ sơ mời thầu · dự toán · kế hoạch · Cái Rồng · Vân Đồn · Bắc Cái Bầu · Đông Xá · Quảng Ninh · Hòn Rồng
- **Địa chỉ** (8, không đổi): Xã · Huyện · Tỉnh · Thị trấn · Khu vực · Khu kinh tế · Vân Đồn · Quảng Ninh
- **Ký hiệu** (1): QD => QĐ

Hướng dẫn chung (`huong_dan`) bỏ hết các ví dụ viết hoa theo mẫu cũ ("Tỉnh Quảng Ninh", "Ban quản lý khu kinh tế", "Quyết định Phê duyệt", chữ Q hoa của "Quy hoạch"). Thay bằng câu quy tắc theo Nghị định 30 cho cột Cơ quan và cột Trích yếu. Bản đầy đủ: `/private/tmp/claude-501/s/584503786297/scratchpad/meta-tt05/hd_v10.txt`.

### 9.4 Đã làm

- **Loại tài liệu:** `~/Library/Application Support/sohoa-sm/boc_tach/loai_tai_lieu.json`, "Mẫu TT05" bản v11. Sao lưu trước khi sửa: `loai_tai_lieu.json.truoc-viet-hoa-hanh-chinh-261213`, cùng thư mục. Bản ghi để chép lại nếu bị ghi đè: `/private/tmp/claude-501/s/584503786297/scratchpad/meta-tt05/loai_v11.json`.
- **Không sửa thêm code Rust.** Chỉ sửa JSON loại tài liệu và Sheet.
- **Tab `mau_chuan_hoa`** đã xoá trắng rồi ghi lại theo quy tắc 9.2. Tab `mau` không bị đụng tới. Các sửa nội dung người dùng đã duyệt:
  - **83/89/10 (QH-06), theo 13 bản vẽ cùng hồ sơ:**
    - Ngày: `2020` thành `09/12/2020`, ngày của quyết định phê duyệt 2430/QĐ-CHK ghi ở khung tên.
    - Cơ quan: thành "Cục Hàng không Việt Nam".
    - Trích yếu: thêm tên công trình theo cách ghi của QH-10…QH-13.
    - Địa chỉ: giữ trống.
  - **58/64/11 Địa chỉ:** "Khu vực Cái Rồng, Khu kinh tế Vân Đồn, Tỉnh Quảng Ninh" thành trống, theo quy tắc hợp đồng không ghi địa chỉ.
  - **55/60/13:** "liên danh tư vấn" giữ đúng chữ thường như bản gốc, không còn bị đổi thành "Tư vấn".
- **Tổng cộng 152 ô** khác tab `mau`: Trích yếu 78, Cơ quan 70, Ký hiệu 2, Ngày 1, Địa chỉ 1. Liệt kê đủ ở 9.5.
- Kết quả: `/private/tmp/claude-501/s/584503786297/scratchpad/meta-tt05/kq_v10.xlsx`, `kq_v11.xlsx`. Script sinh bảng: `chuan_hoa_mau.py`; danh sách cụm: `tu_dien.py`.

### 9.5 Các ô khác nhau giữa tab `mau` và tab `mau_chuan_hoa` (cũ → mới), cần người dùng duyệt

| # | File | Cột | Cũ (tab `mau`) | Mới (tab `mau_chuan_hoa`) |
|---|---|---|---|---|
| 1 | 84/91/2.pdf | Trích yếu | Hồ sơ pháp lý, giải trình tiếp thu ý kiến Cơ quan, tổ chức, cá nhân và cộng đồng dân cư đối với Quy hoạch phân khu tỷ lệ 1/2000 khu vực Bắc Cái Bầu, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh | Hồ sơ pháp lý, giải trình tiếp thu ý kiến cơ quan, tổ chức, cá nhân và cộng đồng dân cư đối với quy hoạch phân khu tỷ lệ 1/2000 khu vực Bắc Cái Bầu, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh |
| 2 | 84/91/3.pdf | Cơ quan | Trung tâm kiến trúc quy hoạch Hà Nội | Trung tâm Kiến trúc quy hoạch Hà Nội |
| 3 | 84/91/3.pdf | Trích yếu | Thuyết minh Quy hoạch phân khu tỷ lệ 1/2000 khu vực Bắc Cái Bầu, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh | Thuyết minh quy hoạch phân khu tỷ lệ 1/2000 khu vực Bắc Cái Bầu, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh |
| 4 | 84/91/4.pdf | Cơ quan | Viện quy hoạch đô thị và nông thôn quốc gia | Viện Quy hoạch đô thị và nông thôn quốc gia |
| 5 | 84/91/4.pdf | Trích yếu | Báo cáo tóm tắt Quy hoạch phân khu tỷ lệ 1/2000 khu vực Bắc Cái Bầu, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh | Báo cáo tóm tắt quy hoạch phân khu tỷ lệ 1/2000 khu vực Bắc Cái Bầu, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh |
| 6 | 84/91/5.pdf | Cơ quan | Trung tâm kiến trúc quy hoạch Hà Nội | Trung tâm Kiến trúc quy hoạch Hà Nội |
| 7 | 84/91/5.pdf | Trích yếu | Quy định quản lý Quy hoạch phân khu xây dựng tỷ lệ 1/2000 khu vực Bắc Cái Bầu Khu kinh tế Vân Đồn, tỉnh Quảng Ninh | Quy định quản lý quy hoạch phân khu xây dựng tỷ lệ 1/2000 khu vực Bắc Cái Bầu Khu kinh tế Vân Đồn, tỉnh Quảng Ninh |
| 8 | 84/91/6.pdf | Trích yếu | Bản đồ Quy hoạch tổng mặt bằng sử dụng đất Quy hoạch phân khu xây dựng tỷ lệ 1/2000 khu vực Bắc Cái Bầu, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh | Bản đồ quy hoạch tổng mặt bằng sử dụng đất quy hoạch phân khu xây dựng tỷ lệ 1/2000 khu vực Bắc Cái Bầu, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh |
| 9 | 84/91/7.pdf | Trích yếu | Quyết định Phê duyệt Quy hoạch phân khu tỷ lệ 1/2000 khu vực Bắc Cái Bầu, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh | Quyết định phê duyệt quy hoạch phân khu tỷ lệ 1/2000 khu vực Bắc Cái Bầu, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh |
| 10 | 84/90/2.pdf | Ký hiệu | /TB-BCSĐ | -TB/BCSĐ |
| 11 | 84/90/2.pdf | Cơ quan | Ban cán sự đảng Uỷ ban nhân dân tỉnh Quảng Ninh | Ban cán sự đảng Ủy ban nhân dân tỉnh Quảng Ninh |
| 12 | 84/90/2.pdf | Trích yếu | Thông báo Ý kiến chỉ đạo của Ban cán sự đảng UBND tỉnh và Thường trực UBND tỉnh tại cuộc họp ngày 03/7/2020 | Thông báo ý kiến chỉ đạo của Ban cán sự đảng UBND tỉnh và Thường trực UBND tỉnh tại cuộc họp ngày 03/7/2020 |
| 13 | 84/90/3.pdf | Cơ quan | Ban quản lý KKT Vân Đồn | Ban quản lý Khu kinh tế Vân Đồn |
| 14 | 84/90/3.pdf | Trích yếu | Báo cáo Đồ án Quy hoạch phân khu xây dựng tỷ lệ 1/2000: (i) khu vực Bắc Cái Bầu, (ii) khu vực sân bay, (iii) khu vực Cái Rồng thuộc Khu kinh tế Vân Đồn | Báo cáo đồ án quy hoạch phân khu xây dựng tỷ lệ 1/2000: (i) khu vực Bắc Cái Bầu, (ii) khu vực sân bay, (iii) khu vực Cái Rồng thuộc Khu kinh tế Vân Đồn |
| 15 | 84/90/4.pdf | Cơ quan | Ban cán sự đảng Uỷ ban nhân dân tỉnh Quảng Ninh | Ban cán sự đảng Ủy ban nhân dân tỉnh Quảng Ninh |
| 16 | 84/90/4.pdf | Trích yếu | Thông báo Ý kiến chỉ đạo của Ban cán sự đảng UBND tỉnh và Thường trực UBND tỉnh tại cuộc họp ngày 11/7/2020 | Thông báo ý kiến chỉ đạo của Ban cán sự đảng UBND tỉnh và Thường trực UBND tỉnh tại cuộc họp ngày 11/7/2020 |
| 17 | 84/90/5.pdf | Cơ quan | Ban quản lý KKT Vân Đồn | Ban quản lý Khu kinh tế Vân Đồn |
| 18 | 84/90/5.pdf | Trích yếu | Báo cáo Đồ án Quy hoạch phân khu xây dựng tỷ lệ 1/2000: (i) khu vực Bắc Cái Bầu, (ii) khu vực sân bay, (iii) khu vực Cái Rồng thuộc Khu kinh tế Vân Đồn | Báo cáo đồ án quy hoạch phân khu xây dựng tỷ lệ 1/2000: (i) khu vực Bắc Cái Bầu, (ii) khu vực sân bay, (iii) khu vực Cái Rồng thuộc Khu kinh tế Vân Đồn |
| 19 | 84/90/6.pdf | Cơ quan | Ban quản lý KKT Vân Đồn | Ban quản lý Khu kinh tế Vân Đồn |
| 20 | 84/90/6.pdf | Trích yếu | Hồ sơ lấy ý kiến cơ quan, tổ chức, cá nhân và cộng đồng dân cư đối với Quy hoạch phân khu tỷ lệ 1/2000 khu vực Bắc Cái Bầu, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh. | Hồ sơ lấy ý kiến cơ quan, tổ chức, cá nhân và cộng đồng dân cư đối với quy hoạch phân khu tỷ lệ 1/2000 khu vực Bắc Cái Bầu, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh |
| 21 | 83/89/10.pdf | Ngày | 2020 | 09/12/2020 |
| 22 | 83/89/10.pdf | Cơ quan | Công ty Cổ phần tư vấn xây dựng và dịch vụ hàng không | Cục Hàng không Việt Nam |
| 23 | 83/89/10.pdf | Trích yếu | Bản đồ Quy hoạch chỉ giới đường đỏ chỉ giới xây dựng và hành lang bảo vệ các tuyến hạ tầng kỹ thuật | Bản đồ quy hoạch chỉ giới đường đỏ chỉ giới xây dựng và hành lang bảo vệ các tuyến hạ tầng kỹ thuật Lập quy hoạch chi tiết xây dựng khu chức năng (1/500), hạng mục công trình nhà ga HH, hangar sửa chữa tàu bay, khu chế biến suất ăn và phần sân đỗ tàu bay - Cảng hàng không quốc tế Vân Đồn |
| 24 | 83/89/11.pdf | Trích yếu | Bản đồ Quy hoạch giao thông, sân đỗ máy bay | Bản đồ quy hoạch giao thông, sân đỗ máy bay |
| 25 | 83/89/12.pdf | Trích yếu | Bản đồ Quy hoạch giao thông, sân đỗ máy bay | Bản đồ quy hoạch giao thông, sân đỗ máy bay |
| 26 | 83/89/13.pdf | Trích yếu | Bản đồ Quy hoạch chuẩn bị kỹ thuật | Bản đồ quy hoạch chuẩn bị kỹ thuật |
| 27 | 83/89/14.pdf | Trích yếu | Bản đồ Quy hoạch cấp nước | Bản đồ quy hoạch cấp nước |
| 28 | 83/89/15.pdf | Trích yếu | Bản đồ Quy hoạch cấp điện Lập Quy hoạch chi tiết xây dựng khu chức năng (1/500), hạng mục công trình nhà ga HH, Hangar sửa chữa tàu bay, khu chế biến suất ăn và phần sân đỗ tàu bay - Cảng hàng không quốc tế Vân Đồn | Bản đồ quy hoạch cấp điện Lập quy hoạch chi tiết xây dựng khu chức năng (1/500), hạng mục công trình nhà ga HH, hangar sửa chữa tàu bay, khu chế biến suất ăn và phần sân đỗ tàu bay - Cảng hàng không quốc tế Vân Đồn |
| 29 | 83/89/16.pdf | Trích yếu | Bản đồ Quy hoạch thông tin liên lạc Lập Quy hoạch chi tiết xây dựng khu chức năng (1/500), hạng mục công trình nhà ga HH, Hangar sửa chữa tàu bay, khu chế biến suất ăn và phần sân đỗ tàu bay - Cảng hàng không quốc tế Vân Đồn | Bản đồ quy hoạch thông tin liên lạc Lập quy hoạch chi tiết xây dựng khu chức năng (1/500), hạng mục công trình nhà ga HH, hangar sửa chữa tàu bay, khu chế biến suất ăn và phần sân đỗ tàu bay - Cảng hàng không quốc tế Vân Đồn |
| 30 | 83/89/17.pdf | Trích yếu | Bản đồ Quy hoạch thoát nước thải, thu gom CTR và VSMT Lập Quy hoạch chi tiết xây dựng khu chức năng (1/500), hạng mục công trình nhà ga HH, Hangar sửa chữa tàu bay, khu chế biến suất ăn và phần sân đỗ tàu bay - Cảng hàng không quốc tế Vân Đồn | Bản đồ quy hoạch thoát nước thải, thu gom CTR và VSMT Lập quy hoạch chi tiết xây dựng khu chức năng (1/500), hạng mục công trình nhà ga HH, hangar sửa chữa tàu bay, khu chế biến suất ăn và phần sân đỗ tàu bay - Cảng hàng không quốc tế Vân Đồn |
| 31 | 83/89/18.pdf | Trích yếu | Bản đồ Quy hoạch tổng hợp đường dây đường ống Lập Quy hoạch chi tiết xây dựng khu chức năng (1/500), hạng mục công trình nhà ga HH, Hangar sửa chữa tàu bay, khu chế biến suất ăn và phần sân đỗ tàu bay - Cảng hàng không quốc tế Vân Đồn | Bản đồ quy hoạch tổng hợp đường dây đường ống Lập quy hoạch chi tiết xây dựng khu chức năng (1/500), hạng mục công trình nhà ga HH, hangar sửa chữa tàu bay, khu chế biến suất ăn và phần sân đỗ tàu bay - Cảng hàng không quốc tế Vân Đồn |
| 32 | 83/89/2.pdf | Trích yếu | Quyết định về việc phê duyệt đồ án Quy hoạch chỉ tiết xây dựng khu chức năng (1/500) hạng mục Nhà ga hàng hóa, hàng sửa chữa tàu bay, khu chế biến suất ăn và phân sân đỗ tàu bay - Cảng hàng không quốc tế Vân Đồn | Quyết định về việc phê duyệt đồ án quy hoạch chi tiết xây dựng khu chức năng (1/500) hạng mục nhà ga hàng hóa, hangar sửa chữa tàu bay, khu chế biến suất ăn và phần sân đỗ tàu bay - Cảng hàng không quốc tế Vân Đồn |
| 33 | 83/89/3.pdf | Cơ quan | Công ty CP tư vấn xây dựng và dịch vụ hàng không | Công ty Cổ phần Tư vấn xây dựng và dịch vụ hàng không |
| 34 | 83/89/3.pdf | Trích yếu | Hồ sơ Quy hoạch xây dựng | Hồ sơ quy hoạch xây dựng |
| 35 | 83/89/4.pdf | Trích yếu | Sơ đồ vị trí và giới hạn khu đất Lập Quy hoạch chỉ tiết xây dựng khu chức năng (1/500) hạng mục Nhà ga hàng hóa, hàng sửa chữa tàu bay, khu chế biến suất ăn và phân sân đỗ tàu bay - Cảng hàng không quốc tế Vân Đồn | Sơ đồ vị trí và giới hạn khu đất Lập quy hoạch chi tiết xây dựng khu chức năng (1/500) hạng mục nhà ga hàng hóa, hangar sửa chữa tàu bay, khu chế biến suất ăn và phần sân đỗ tàu bay - Cảng hàng không quốc tế Vân Đồn |
| 36 | 83/89/5.pdf | Trích yếu | Bản đồ hiện trạng kiến trúc, cảnh quan, HTKT Lập Quy hoạch chỉ tiết xây dựng khu chức năng (1/500) hạng mục Nhà ga hàng hóa, hàng sửa chữa tàu bay, khu chế biến suất ăn và phân sân đỗ tàu bay - Cảng hàng không quốc tế Vân Đồn | Bản đồ hiện trạng kiến trúc, cảnh quan, HTKT Lập quy hoạch chi tiết xây dựng khu chức năng (1/500) hạng mục nhà ga hàng hóa, hangar sửa chữa tàu bay, khu chế biến suất ăn và phần sân đỗ tàu bay - Cảng hàng không quốc tế Vân Đồn |
| 37 | 83/89/6.pdf | Cơ quan | Ủy ban nhân dân Tỉnh Quảng Ninh | Ủy ban nhân dân tỉnh Quảng Ninh |
| 38 | 83/89/6.pdf | Trích yếu | Mặt bằng, mặt cắt quản lý tĩnh không Lập Quy hoạch chỉ tiết xây dựng khu chức năng (1/500) hạng mục Nhà ga hàng hóa, hàng sửa chữa tàu bay, khu chế biến suất ăn và phân sân đỗ tàu bay - Cảng hàng không quốc tế Vân Đồn | Mặt bằng, mặt cắt quản lý tĩnh không Lập quy hoạch chi tiết xây dựng khu chức năng (1/500) hạng mục nhà ga hàng hóa, hangar sửa chữa tàu bay, khu chế biến suất ăn và phần sân đỗ tàu bay - Cảng hàng không quốc tế Vân Đồn |
| 39 | 83/89/7.pdf | Trích yếu | Bản đồ tổ chức không gian - kiến trúc - cảnh quan Lập Quy hoạch chỉ tiết xây dựng khu chức năng (1/500) hạng mục Nhà ga hàng hóa, HANGAR sửa chữa tàu bay, khu chế biến suất ăn và phân sân đỗ tàu bay - Cảng hàng không quốc tế Vân Đồn | Bản đồ tổ chức không gian - kiến trúc - cảnh quan Lập quy hoạch chi tiết xây dựng khu chức năng (1/500) hạng mục nhà ga hàng hóa, hangar sửa chữa tàu bay, khu chế biến suất ăn và phần sân đỗ tàu bay - Cảng hàng không quốc tế Vân Đồn |
| 40 | 83/89/8.pdf | Trích yếu | Bản đồ tổ chức không gian - kiến trúc - cảnh quan Lập Quy hoạch chỉ tiết xây dựng khu chức năng (1/500) hạng mục Nhà ga hàng hóa, HANGAR sửa chữa tàu bay, khu chế biến suất ăn và phân sân đỗ tàu bay - Cảng hàng không quốc tế Vân Đồn | Bản đồ tổ chức không gian - kiến trúc - cảnh quan Lập quy hoạch chi tiết xây dựng khu chức năng (1/500) hạng mục nhà ga hàng hóa, hangar sửa chữa tàu bay, khu chế biến suất ăn và phần sân đỗ tàu bay - Cảng hàng không quốc tế Vân Đồn |
| 41 | 83/89/9.pdf | Trích yếu | Bản đồ Quy hoạch tổng mặt bằng sử dụng đất Lập Quy hoạch chỉ tiết xây dựng khu chức năng (1/500) hạng mục Nhà ga hàng hóa, HANGAR sửa chữa tàu bay, khu chế biến suất ăn và phân sân đỗ tàu bay - Cảng hàng không quốc tế Vân Đồn | Bản đồ quy hoạch tổng mặt bằng sử dụng đất Lập quy hoạch chi tiết xây dựng khu chức năng (1/500) hạng mục nhà ga hàng hóa, hangar sửa chữa tàu bay, khu chế biến suất ăn và phần sân đỗ tàu bay - Cảng hàng không quốc tế Vân Đồn |
| 42 | 58/64/10.pdf | Cơ quan | Ban quản lý khu kinh tế Tỉnh Quảng Ninh | Ban Quản lý Khu kinh tế Quảng Ninh |
| 43 | 58/64/10.pdf | Trích yếu | Biên bản thương thảo hoàn thiện hợp đồng về việc Tư vấn lập Nhiệm vụ Quy hoạch phân khu tỷ lệ 1/2000 khu vực Cái Rồng, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh | Biên bản thương thảo và hoàn thiện hợp đồng về việc tư vấn lập nhiệm vụ quy hoạch phân khu tỷ lệ 1/2000 khu vực Cái Rồng, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh |
| 44 | 58/64/11.pdf | Cơ quan | Ban quản lý khu kinh tế Quảng Ninh | Ban Quản lý Khu kinh tế Quảng Ninh |
| 45 | 58/64/11.pdf | Địa chỉ | Khu vực Cái Rồng, Khu kinh tế Vân Đồn, Tỉnh Quảng Ninh |  |
| 46 | 58/64/12.pdf | Cơ quan | Ủy ban nhân dân Tỉnh Quảng Ninh Ban quản lý khu kinh tế | Ủy ban nhân dân tỉnh Quảng Ninh Ban Quản lý Khu kinh tế |
| 47 | 58/64/12.pdf | Trích yếu | Tờ trình về việc thẩm định và phê duyệt Nhiệm vụ và Dự toán chỉ phí khảo sát lập Điều chỉnh Quy hoạch phân khu tỷ lệ 1/2000 khu vực Cái Rồng, thuộc Khu kinh tế Vân Đồn, tỉnh Quảng Ninh | Tờ trình về việc thẩm định và phê duyệt nhiệm vụ và dự toán chi phí khảo sát lập điều chỉnh quy hoạch phân khu tỷ lệ 1/2000 khu vực Cái Rồng, thuộc Khu kinh tế Vân Đồn, tỉnh Quảng Ninh |
| 48 | 58/64/13.pdf | Cơ quan | Ủy ban nhân dân Tỉnh Quảng Ninh | Ủy ban nhân dân tỉnh Quảng Ninh |
| 49 | 58/64/13.pdf | Trích yếu | Quyết định Phê duyệt Dự toán kinh phí khảo sát địa hình và chi phí lập Điều chỉnh Quy hoạch phân khu tỷ lệ 1/2000 khu vực Cái Rồng, thuộc Khu kinh tế Vân Đồn, tỉnh Quảng Ninh | Quyết định phê duyệt dự toán kinh phí khảo sát địa hình và chi phí lập điều chỉnh quy hoạch phân khu tỷ lệ 1/2000 khu vực Cái Rồng, thuộc Khu kinh tế Vân Đồn, tỉnh Quảng Ninh |
| 50 | 58/64/14.pdf | Cơ quan | Ủy ban nhân dân Tỉnh Quảng Ninh Sở Xây dựng | Ủy ban nhân dân tỉnh Quảng Ninh Sở Xây dựng |
| 51 | 58/64/14.pdf | Trích yếu | Tờ trình về việc phê duyệt dự toán chỉ phí lập Điều chỉnh Quy hoạch và chi·phí khảo sát lập Điều chỉnh Quy hoạch phân khu tỷ lệ 1/2000 khu vực Cái Rồng, thuộc Khu kinh tế Vân Đồn, tỉnh Quảng Ninh | Tờ trình về việc phê duyệt dự toán chi phí lập điều chỉnh quy hoạch và chi phí khảo sát lập điều chỉnh quy hoạch phân khu tỷ lệ 1/2000 khu vực Cái Rồng, thuộc Khu kinh tế Vân Đồn, tỉnh Quảng Ninh |
| 52 | 58/64/15.pdf | Cơ quan | Ban quản lý khu kinh tế Vân Đồn | Ban Quản lý Khu kinh tế Vân Đồn |
| 53 | 58/64/16.pdf | Cơ quan | Ủy ban nhân dân Tỉnh Quảng Ninh Ban quản lý khu kinh tế | Ủy ban nhân dân tỉnh Quảng Ninh Ban Quản lý Khu kinh tế |
| 54 | 58/64/16.pdf | Trích yếu | Quyết định về việc phê duyệt Điều chỉnh giá gói thầu: Tư vấn lập Nhiệm vụ Điều chỉnh Quy hoạch phân khu xây dựng tỷ lệ 1/2000 khu vực Cái Rồng, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh | Quyết định về việc phê duyệt điều chỉnh giá gói thầu: tư vấn lập nhiệm vụ điều chỉnh quy hoạch phân khu xây dựng tỷ lệ 1/2000 khu vực Cái Rồng, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh |
| 55 | 58/64/17.pdf | Cơ quan | Ban quản lý khu kinh tế Quảng Ninh | Ban Quản lý Khu kinh tế Quảng Ninh |
| 56 | 58/64/17.pdf | Trích yếu | Phụ lục hợp đồng về việc Tư vấn lập Nhiệm vụ Quy hoạch phần khu xây dựng tỷ lệ 1/2000 khu vực Cái Rồng, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh | Phụ lục hợp đồng về việc tư vấn lập nhiệm vụ quy hoạch phân khu xây dựng tỷ lệ 1/2000 khu vực Cái Rồng, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh |
| 57 | 58/64/18.pdf | Cơ quan | Ban quản lý khu kinh tế Quảng Ninh | Ban Quản lý Khu kinh tế Quảng Ninh |
| 58 | 58/64/18.pdf | Trích yếu | Biên bản nghiệm thu khối lượng thiết kế Quy hoạch | Biên bản nghiệm thu khối lượng thiết kế quy hoạch |
| 59 | 58/64/19.pdf | Cơ quan | Ban quản lý khu kinh tế Quảng Ninh | Ban Quản lý Khu kinh tế Quảng Ninh |
| 60 | 58/64/2.pdf | Cơ quan | Ủy ban nhân dân Xã Đông Xá | Ủy ban nhân dân xã Đông Xá |
| 61 | 58/64/2.pdf | Trích yếu | Thông báo về việc lấy ý kiến vào Điều chỉnh cục bộ Quy hoạch phân khu tỷ lệ 1/2000 khu vực Cái Rồng, Khu kinh tế Vân Đồn, Quảng Ninh | Thông báo về việc lấy ý kiến vào điều chỉnh cục bộ quy hoạch phân khu tỷ lệ 1/2000 khu vực Cái Rồng, Khu kinh tế Vân Đồn, Quảng Ninh |
| 62 | 58/64/20.pdf | Cơ quan | Uỷ ban nhân dân Tỉnh Quảng Ninh Ban quản lý KKT Vân Đồn | Ủy ban nhân dân tỉnh Quảng Ninh Ban quản lý Khu kinh tế Vân Đồn |
| 63 | 58/64/20.pdf | Trích yếu | Báo cáo đồ án Quy hoạch phân khu xây dựng tỷ lệ 1/2000: (i) khu vực Bắc Cái Bầu, (ii) khu vực sân bay, (iii) khu vực Cái Rồng thuộc Khu kinh tế Vân Đồn | Báo cáo đồ án quy hoạch phân khu xây dựng tỷ lệ 1/2000: (i) khu vực Bắc Cái Bầu, (ii) khu vực sân bay, (iii) khu vực Cái Rồng thuộc Khu kinh tế Vân Đồn |
| 64 | 58/64/21.pdf | Cơ quan | Ủy ban nhân dân Tỉnh Quảng Ninh | Ủy ban nhân dân tỉnh Quảng Ninh |
| 65 | 58/64/21.pdf | Trích yếu | Quyết định Phê duyệt Điều chỉnh Quy hoạch phân khu tỷ lệ 1/2000 khu vực Cái Rồng, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh | Quyết định phê duyệt điều chỉnh quy hoạch phân khu tỷ lệ 1/2000 khu vực Cái Rồng, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh |
| 66 | 58/64/22.pdf | Cơ quan | Viện nghiên cứu thiết kế đô thị | Viện Nghiên cứu thiết kế đô thị |
| 67 | 58/64/22.pdf | Trích yếu | Giải trình tiếp thu ý kiến góp ý của cơ quan, tổ chức, cá nhân và cộng đồng dân cư đối với đồ án: Điều chỉnh Quy hoạch phân khu tỷ lệ 1/2000 khu vực Cái Rồng Khu kinh tế Vân Đồn, tỉnh Quảng Ninh | Giải trình tiếp thu ý kiến góp ý của cơ quan, tổ chức, cá nhân và cộng đồng dân cư đối với đồ án: điều chỉnh quy hoạch phân khu tỷ lệ 1/2000 khu vực Cái Rồng Khu kinh tế Vân Đồn, tỉnh Quảng Ninh |
| 68 | 58/64/23.pdf | Cơ quan | Viện nghiên cứu thiết kế đô thị | Viện Nghiên cứu thiết kế đô thị |
| 69 | 58/64/23.pdf | Trích yếu | Thuyết minh Điều chỉnh Quy hoạch phân khu tỷ lệ 1/2000 khu vực Cái Rồng Khu kinh tế Vân Đồn, tỉnh Quảng Ninh | Thuyết minh điều chỉnh quy hoạch phân khu tỷ lệ 1/2000 khu vực Cái Rồng Khu kinh tế Vân Đồn, tỉnh Quảng Ninh |
| 70 | 58/64/24.pdf | Cơ quan | Viện nghiên cứu thiết kế đô thị | Viện Nghiên cứu thiết kế đô thị |
| 71 | 58/64/24.pdf | Trích yếu | Báo cáo tóm tắt Điều chỉnh Quy hoạch phân khu tỷ lệ 1/2000 khu vực Cái Rồng Khu kinh tế Vân Đồn, tỉnh Quảng Ninh | Báo cáo tóm tắt điều chỉnh quy hoạch phân khu tỷ lệ 1/2000 khu vực Cái Rồng Khu kinh tế Vân Đồn, tỉnh Quảng Ninh |
| 72 | 58/64/25.pdf | Cơ quan | Ủy ban nhân dân Tỉnh Quảng Ninh Ban quản lý khu kinh tế Vân Đồn | Ủy ban nhân dân tỉnh Quảng Ninh Ban Quản lý Khu kinh tế Vân Đồn |
| 73 | 58/64/25.pdf | Trích yếu | Về việc đề nghị Điều chỉnh cục bộ Quy hoạch phân khu tỷ lệ 1/2000 khu vực Cái Rồng, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh để triển khai Dự án đường dây và trạm biến áp 110kV khu đô thị mới Đông Xá, huyện Vân Đồn, Quảng Ninh | Về việc đề nghị điều chỉnh cục bộ quy hoạch phân khu tỷ lệ 1/2000 khu vực Cái Rồng, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh để triển khai dự án đường dây và trạm biến áp 110kV khu đô thị mới Đông Xá, huyện Vân Đồn, Quảng Ninh |
| 74 | 58/64/26.pdf | Cơ quan | Ban quản lý khu kinh tế Vân Đồn | Ban Quản lý Khu kinh tế Vân Đồn |
| 75 | 58/64/26.pdf | Trích yếu | Bản đồ Quy hoạch tổng mặt bằng sử dụng đất Điều chỉnh cục bộ Quy hoạch phân khu tỷ lệ 1/2000 khu vực Cái Rồng, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh | Bản đồ quy hoạch tổng mặt bằng sử dụng đất điều chỉnh cục bộ quy hoạch phân khu tỷ lệ 1/2000 khu vực Cái Rồng, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh |
| 76 | 58/64/27.pdf | Cơ quan | Ban quản lý khu kinh tế Vân Đồn | Ban Quản lý Khu kinh tế Vân Đồn |
| 77 | 58/64/27.pdf | Trích yếu | Báo cáo Điều chỉnh cục bộ Quy hoạch phân khu tỷ lệ 1/2000 khu vực Cái Rồng, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh | Báo cáo điều chỉnh cục bộ quy hoạch phân khu tỷ lệ 1/2000 khu vực Cái Rồng, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh |
| 78 | 58/64/28.pdf | Cơ quan | Viện nghiên cứu thiết kế đô thị | Viện Nghiên cứu thiết kế đô thị |
| 79 | 58/64/28.pdf | Trích yếu | Thuyết minh Điều chỉnh cục bộ Quy hoạch phân khu tỷ lệ 1/2000 khu vực Cái Rồng, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh | Thuyết minh điều chỉnh cục bộ quy hoạch phân khu tỷ lệ 1/2000 khu vực Cái Rồng, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh |
| 80 | 58/64/29.pdf | Cơ quan | Viện nghiên cứu thiết kế đô thị | Viện Nghiên cứu thiết kế đô thị |
| 81 | 58/64/29.pdf | Trích yếu | Quy định quản lý Điều chỉnh Quy hoạch phân khu tỷ lệ 1/2000 khu vực Cái Rồng Khu kinh tế Vân Đồn, tỉnh Quảng Ninh | Quy định quản lý điều chỉnh quy hoạch phân khu tỷ lệ 1/2000 khu vực Cái Rồng Khu kinh tế Vân Đồn, tỉnh Quảng Ninh |
| 82 | 58/64/3.pdf | Cơ quan | Ủy ban nhân dân Tỉnh Quảng Ninh Ban quản lý khu kinh tế Vân Đồn | Ủy ban nhân dân tỉnh Quảng Ninh Ban Quản lý Khu kinh tế Vân Đồn |
| 83 | 58/64/30.pdf | Cơ quan | Viện nghiên cứu thiết kế đô thị | Viện Nghiên cứu thiết kế đô thị |
| 84 | 58/64/30.pdf | Trích yếu | Sơ đồ vị trí và giới hạn khu đất Điều chỉnh cục bộ Quy hoạch phân khu tỷ lệ 1/2000 khu vực Cái Rồng, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh | Sơ đồ vị trí và giới hạn khu đất điều chỉnh cục bộ quy hoạch phân khu tỷ lệ 1/2000 khu vực Cái Rồng, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh |
| 85 | 58/64/31.pdf | Cơ quan | Viện nghiên cứu thiết kế đô thị | Viện Nghiên cứu thiết kế đô thị |
| 86 | 58/64/31.pdf | Trích yếu | Bản đồ Quy hoạch tổng mặt bằng sử dụng đất đã phê duyệt Điều chỉnh cục bộ Quy hoạch phân khu tỷ lệ 1/2000 khu vực Cái Rồng, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh | Bản đồ quy hoạch tổng mặt bằng sử dụng đất đã phê duyệt điều chỉnh cục bộ quy hoạch phân khu tỷ lệ 1/2000 khu vực Cái Rồng, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh |
| 87 | 58/64/32.pdf | Cơ quan | Viện nghiên cứu thiết kế đô thị | Viện Nghiên cứu thiết kế đô thị |
| 88 | 58/64/32.pdf | Trích yếu | Bản đồ Quy hoạch tổng mặt bằng sử dụng đất Điều chỉnh cục bộ Quy hoạch phân khu tỷ lệ 1/2000 khu vực Cái Rồng, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh | Bản đồ quy hoạch tổng mặt bằng sử dụng đất điều chỉnh cục bộ quy hoạch phân khu tỷ lệ 1/2000 khu vực Cái Rồng, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh |
| 89 | 58/64/33.pdf | Cơ quan | Ủy ban nhân dân Tỉnh Quảng Ninh | Ủy ban nhân dân tỉnh Quảng Ninh |
| 90 | 58/64/33.pdf | Trích yếu | Bản đồ Quy hoạch tổng mặt bằng sử dụng đất Điều chỉnh Quy hoạch phân khu tỷ lệ 1/2000 khu vực Cái Rồng, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh | Bản đồ quy hoạch tổng mặt bằng sử dụng đất điều chỉnh quy hoạch phân khu tỷ lệ 1/2000 khu vực Cái Rồng, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh |
| 91 | 58/64/34.pdf | Cơ quan | Viện nghiên cứu thiết kế đô thị | Viện Nghiên cứu thiết kế đô thị |
| 92 | 58/64/34.pdf | Trích yếu | Sơ đồ tổ chức không gian kiến trúc cảnh quan Điều chỉnh cục bộ Quy hoạch phân khu tỷ lệ 1/2000 khu vực Cái Rồng, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh | Sơ đồ tổ chức không gian kiến trúc cảnh quan điều chỉnh cục bộ quy hoạch phân khu tỷ lệ 1/2000 khu vực Cái Rồng, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh |
| 93 | 58/64/35.pdf | Cơ quan | Viện nghiên cứu thiết kế đô thị | Viện Nghiên cứu thiết kế đô thị |
| 94 | 58/64/35.pdf | Trích yếu | Bản đồ Quy hoạch cấp điện và chiếu sáng công cộng Điều chỉnh cục bộ Quy hoạch phân khu tỷ lệ 1/2000 khu vực Cái Rồng, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh | Bản đồ quy hoạch cấp điện và chiếu sáng công cộng điều chỉnh cục bộ quy hoạch phân khu tỷ lệ 1/2000 khu vực Cái Rồng, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh |
| 95 | 58/64/4.pdf | Trích yếu | Biên bản hội nghị lấy ý kiến cơ quan, tổ chức, cá nhân và cộng đồng dân cư về nội dụng Điều chỉnh Quy hoạch phân khu tỷ lệ 1/2000 khu vực Cái Rồng, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh | Biên bản hội nghị lấy ý kiến cơ quan, tổ chức, cá nhân và cộng đồng dân cư về nội dung điều chỉnh quy hoạch phân khu tỷ lệ 1/2000 khu vực Cái Rồng, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh |
| 96 | 58/64/5.pdf | Cơ quan | Ban quản lý khu kinh tế Vân Đồn | Ban Quản lý Khu kinh tế Vân Đồn |
| 97 | 58/64/7.pdf | Cơ quan | Ủy ban nhân dân Tỉnh Quảng Ninh Ban quản lý khu kinh tế | Ủy ban nhân dân tỉnh Quảng Ninh Ban Quản lý Khu kinh tế |
| 98 | 58/64/7.pdf | Trích yếu | Quyết định về việc phê duyệt dự toán gói thầu: Tư vấn lập Nhiệm vụ Điều chỉnh Quy hoạch phân khu xây dựng tỷ lệ 1/2000 khu vực Cái Rồng, Khu kinh tế Vần Đôn, tỉnh Quảng Ninh | Quyết định về việc phê duyệt dự toán gói thầu: tư vấn lập nhiệm vụ điều chỉnh quy hoạch phân khu xây dựng tỷ lệ 1/2000 khu vực Cái Rồng, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh |
| 99 | 58/64/8.pdf | Cơ quan | Ủy ban nhân dân Tỉnh Quảng Ninh Ban quản lý khu kinh tế | Ủy ban nhân dân tỉnh Quảng Ninh Ban Quản lý Khu kinh tế |
| 100 | 58/64/8.pdf | Trích yếu | Quyết định về việc phê duyệt kế hoạch chỉ định nhà thầu gói thầu Tư vấn lập Nhiệm vụ Điều chỉnh Quy hoạch phân khu xây dựng tỷ lệ 1/2000 khu vực Cái Rồng, Khu kinh tế Vần Đôn, tỉnh Quảng Ninh | Quyết định về việc phê duyệt kế hoạch chỉ định nhà thầu gói thầu tư vấn lập nhiệm vụ điều chỉnh quy hoạch phân khu xây dựng tỷ lệ 1/2000 khu vực Cái Rồng, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh |
| 101 | 58/64/9.pdf | Cơ quan | Ủy ban nhân dân Tỉnh Quảng Ninh Ban quản lý khu kinh tế | Ủy ban nhân dân tỉnh Quảng Ninh Ban Quản lý Khu kinh tế |
| 102 | 58/64/9.pdf | Trích yếu | Quyết định về việc phê duyệt kết quả chỉ định nhà thầu gói Tư vấn lập Nhiệm vụ Điều chỉnh Quy hoạch phân khu xây dựng tý lệ 1/2000 khu vực Cái Rồng, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh | Quyết định về việc phê duyệt kết quả chỉ định nhà thầu gói tư vấn lập nhiệm vụ điều chỉnh quy hoạch phân khu xây dựng tỷ lệ 1/2000 khu vực Cái Rồng, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh |
| 103 | 57/63/2.pdf | Cơ quan | Viện nghiên cứu thiết kế đô thị | Viện Nghiên cứu thiết kế đô thị |
| 104 | 57/63/2.pdf | Trích yếu | Hồ sơ đề xuất tài chính Tên gói thầu: Tư vấn khảo sát địa hình, lập đồ án Điều chỉnh Quy hoạch phân khu tỷ lệ 1/2.000 khu vực Cái Rồng, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh Dự án: Lập đồ án Điều chỉnh Quy hoạch phân khu tỷ lệ 1/2.000 khu vực Cái Rồng, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh. | Hồ sơ đề xuất tài chính Tên gói thầu: tư vấn khảo sát địa hình, lập đồ án điều chỉnh quy hoạch phân khu tỷ lệ 1/2.000 khu vực Cái Rồng, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh dự án: Lập đồ án điều chỉnh quy hoạch phân khu tỷ lệ 1/2.000 khu vực Cái Rồng, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh |
| 105 | 57/63/3.pdf | Cơ quan | Viện nghiên cứu thiết kế đô thị | Viện Nghiên cứu thiết kế đô thị |
| 106 | 57/63/3.pdf | Trích yếu | Hồ sơ đề xuất kỹ thuật Tên gói thầu: Tư vấn khảo sát địa hình, lập đồ án Điều chỉnh Quy hoạch phân khu tỷ lệ 1/2.000 khu vực Cái Rồng, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh; Dự án: Lập đồ án Điều chỉnh Quy hoạch phân khu tỷ lệ 1/2.000 khu vực Cái Rồng, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh | Hồ sơ đề xuất kỹ thuật Tên gói thầu: tư vấn khảo sát địa hình, lập đồ án điều chỉnh quy hoạch phân khu tỷ lệ 1/2.000 khu vực Cái Rồng, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh; dự án: Lập đồ án điều chỉnh quy hoạch phân khu tỷ lệ 1/2.000 khu vực Cái Rồng, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh |
| 107 | 56/62/2.pdf | Cơ quan | Công ty Cổ phần công nghệ dịch vụ tài nguyên và môi trường | Công ty Cổ phần Công nghệ dịch vụ tài nguyên và môi trường |
| 108 | 56/62/2.pdf | Trích yếu | Tài liệu kiểm nghiệm máy đo (6 máy GPS 2 tần, 1 máy thủy chuẩn điện tử, 2 máy toàn đạc) Công trình: Khảo sát thành lập Bản đồ địa hình tỷ lệ 1/2.000 Dự án: Lập đồ án Điều chỉnh Quy hoạch phân khu tỷ lệ 1/2000 khu vực Cái Rồng, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh | Tài liệu kiểm nghiệm máy đo (6 máy GPS 2 tần, 1 máy thủy chuẩn điện tử, 2 máy toàn đạc) Công trình: Khảo sát thành lập Bản đồ địa hình tỷ lệ 1/2.000 dự án: Lập đồ án điều chỉnh quy hoạch phân khu tỷ lệ 1/2000 khu vực Cái Rồng, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh |
| 109 | 56/62/3.pdf | Cơ quan | Công ty CP Công nghệ dịch vụ tài nguyên và môi trường | Công ty Cổ phần Công nghệ dịch vụ tài nguyên và môi trường |
| 110 | 56/62/3.pdf | Trích yếu | Sơ đồ ghi chú điểm lưới khống chế (12 điểm GPS hạng IV, 32 điểm giải tích I, 48 điểm giải tích II) Công trình: Khảo sát thành lập Bản đồ địa hình tỷ lệ 1/2.000 Dự án: Lập đồ án Điều chỉnh Quy hoạch phân khu tỷ lệ 1/2000 khu vực Cái Rồng, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh | Sơ đồ ghi chú điểm lưới khống chế (12 điểm GPS hạng IV, 32 điểm giải tích I, 48 điểm giải tích II) Công trình: Khảo sát thành lập Bản đồ địa hình tỷ lệ 1/2.000 dự án: Lập đồ án điều chỉnh quy hoạch phân khu tỷ lệ 1/2000 khu vực Cái Rồng, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh |
| 111 | 56/62/4.pdf | Cơ quan | Công ty Cổ phần công nghệ dịch vụ tài nguyên và môi trường | Công ty Cổ phần Công nghệ dịch vụ tài nguyên và môi trường |
| 112 | 56/62/4.pdf | Trích yếu | Bảng thành quả tính toán lưới GPS hạng IV, lưới độ cao hạng IV Lưới giải tích I, giải tích II Công trình: Khảo sát thành lập Bản đồ địa hình tỷ lệ 1/2000 Dự án: Lập đồ án Điều chỉnh Quy hoạch phân khu tỷ lệ 1/2000 khu vực Cái Rồng, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh | Bảng thành quả tính toán lưới GPS hạng IV, lưới độ cao hạng IV Lưới giải tích I, giải tích II Công trình: Khảo sát thành lập Bản đồ địa hình tỷ lệ 1/2000 dự án: Lập đồ án điều chỉnh quy hoạch phân khu tỷ lệ 1/2000 khu vực Cái Rồng, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh |
| 113 | 56/62/5.pdf | Cơ quan | Công ty Cổ phần công nghệ dịch vụ Tài nguyên và môi trường | Công ty Cổ phần Công nghệ dịch vụ tài nguyên và môi trường |
| 114 | 56/62/5.pdf | Trích yếu | Báo cáo tổng kết kỹ thuật Công trình: Khảo sát thành lập Bản đồ địa hình tỷ lệ 1/⁄2.000 Dự án: Lập đồ án Điều chỉnh Quy hoạch phân khu tỷ lệ 1/2000 khu vực Cái Rồng, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh. | Báo cáo tổng kết kỹ thuật Công trình: Khảo sát thành lập Bản đồ địa hình tỷ lệ 1/2.000 dự án: Lập đồ án điều chỉnh quy hoạch phân khu tỷ lệ 1/2000 khu vực Cái Rồng, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh |
| 115 | 56/62/6.pdf | Cơ quan | Trung tâm hỗ trợ phát triển khoa học kỹ thuật | Trung tâm Hỗ trợ phát triển khoa học kỹ thuật |
| 116 | 56/62/7.pdf | Cơ quan | Công ty Cổ phần công nghệ dịch vụ Tài nguyên và môi trường | Công ty Cổ phần Công nghệ dịch vụ tài nguyên và môi trường |
| 117 | 56/62/8.pdf | Cơ quan | Công ty Cổ phần công nghệ dịch vụ Tài nguyên và môi trường | Công ty Cổ phần Công nghệ dịch vụ tài nguyên và môi trường |
| 118 | 56/62/8.pdf | Trích yếu | Khảo sát địa hình phục vụ Điều chỉnh Quy hoạch phân khu tỷ lệ 1/2000 khu vực cái rồng | Khảo sát địa hình phục vụ điều chỉnh quy hoạch phân khu tỷ lệ 1/2000 khu vực Cái Rồng |
| 119 | 55/60/10.pdf | Cơ quan | Uỷ ban nhân dân Tỉnh Quảng Ninh Ban quản lý khu kinh tế | Ủy ban nhân dân tỉnh Quảng Ninh Ban Quản lý Khu kinh tế |
| 120 | 55/60/10.pdf | Trích yếu | Quyết định về việc phê duyệt kết quả lựa chọn nhà thầu gói thầu: Tư vấn khảo sát địa hình, lập Đồ án Điều chỉnh Quy hoạch phân khu tỷ lệ 1/2000 khu vực Cải Rồng, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh | Quyết định về việc phê duyệt kết quả lựa chọn nhà thầu gói thầu: tư vấn khảo sát địa hình, lập đồ án điều chỉnh quy hoạch phân khu tỷ lệ 1/2000 khu vực Cái Rồng, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh |
| 121 | 55/60/11.pdf | Cơ quan | Uỷ ban nhân dân Tỉnh Quảng Ninh Ban quản lý khu kinh tế | Ủy ban nhân dân tỉnh Quảng Ninh Ban Quản lý Khu kinh tế |
| 122 | 55/60/11.pdf | Trích yếu | Về việc Thông báo kết quả lựa chọn nhà thầu gói thầu: Tư vấn khảo sát địa hình, lập Đồ án Điều chỉnh Quy hoạch phân khu tỷ lệ 1/2000 khu vực Cái Rồng, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh. | Về việc Thông báo kết quả lựa chọn nhà thầu gói thầu: tư vấn khảo sát địa hình, lập đồ án điều chỉnh quy hoạch phân khu tỷ lệ 1/2000 khu vực Cái Rồng, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh |
| 123 | 55/60/12.pdf | Cơ quan | Uỷ ban nhân dân Tỉnh Quảng Ninh Ban quản lý khu kinh tế | Ủy ban nhân dân tỉnh Quảng Ninh Ban Quản lý Khu kinh tế |
| 124 | 55/60/12.pdf | Trích yếu | Về việc rà soát, tổng hợp tình hình triển khai theo Danh mục Dự án ưu tiên đầu tư Việt - Nga | Về việc rà soát, tổng hợp tình hình triển khai theo Danh mục dự án ưu tiên đầu tư Việt - Nga |
| 125 | 55/60/13.pdf | Cơ quan | Ban quản lý khu kinh tế Quảng Ninh | Ban Quản lý Khu kinh tế Quảng Ninh |
| 126 | 55/60/13.pdf | Trích yếu | Hợp đồng kinh tế : số: /2020/HĐ - TVKS - QH ngày 06/4/2020 tư vấn khảo sát địa hình, lập đồ án Điều chỉnh Quy hoạch phân khu tỷ lệ 1/2000 khu vực cái rồng, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh giữa ban quản lý Khu kinh tế Quảng Ninh và liên danh tư vấn viện nghiên cứu thiết kế đô thị - công ty cổ phần công nghệ, dịch vụ tài nguyên và môi trường | Hợp đồng kinh tế : số: /2020/HĐ - TVKS - QH ngày 06/4/2020 tư vấn khảo sát địa hình, lập đồ án điều chỉnh quy hoạch phân khu tỷ lệ 1/2000 khu vực Cái Rồng, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh giữa Ban Quản lý Khu kinh tế Quảng Ninh và liên danh tư vấn viện nghiên cứu thiết kế đô thị - công ty cổ phần công nghệ, dịch vụ tài nguyên và môi trường |
| 127 | 55/60/14.pdf | Cơ quan | Công ty Cổ phần công nghệ dịch vụ Tài nguyên và môi trường | Công ty Cổ phần Công nghệ dịch vụ tài nguyên và môi trường |
| 128 | 55/60/15.pdf | Cơ quan | Công ty Cổ phần công nghệ dịch vụ Tài nguyên và môi trường | Công ty Cổ phần Công nghệ dịch vụ tài nguyên và môi trường |
| 129 | 55/60/16.pdf | Cơ quan | Uỷ ban nhân dân Tỉnh Quảng Ninh Ban quản lý khu kinh tế Vân Đồn | Ủy ban nhân dân tỉnh Quảng Ninh Ban Quản lý Khu kinh tế Vân Đồn |
| 130 | 55/60/18.pdf | Cơ quan | Bộ tài nguyên và môi trường Cục đo đạc và bản đồ | Bộ Tài nguyên và Môi trường Cục Đo đạc và Bản đồ |
| 131 | 55/60/2.pdf | Cơ quan | Uỷ ban nhân dân Tỉnh Quảng Ninh Ban quản lý khu kinh tế | Ủy ban nhân dân tỉnh Quảng Ninh Ban Quản lý Khu kinh tế |
| 132 | 55/60/2.pdf | Trích yếu | Quyết định về việc phê duyệt dự toán gói thầu: Tư vấn khảo sát địa hình, lập Đồ án Điều chỉnh Quy hoạch phân khu tỷ lệ 1/2000 khu vực Cái Rồng, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh | Quyết định về việc phê duyệt dự toán gói thầu: tư vấn khảo sát địa hình, lập đồ án điều chỉnh quy hoạch phân khu tỷ lệ 1/2000 khu vực Cái Rồng, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh |
| 133 | 55/60/3.pdf | Cơ quan | Uỷ ban nhân dân Tỉnh Quảng Ninh Ban quản lý khu kinh tế | Ủy ban nhân dân tỉnh Quảng Ninh Ban Quản lý Khu kinh tế |
| 134 | 55/60/3.pdf | Trích yếu | Quyết định về việc phê duyệt kế hoạch lựa chọn nhà thầu gói thầu: Tư vấn khảo sát địa hình, lập Đồ án Điều chỉnh Quy hoạch phân khu tỷ lệ 1/2000 khu vực Cải Rồng, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh | Quyết định về việc phê duyệt kế hoạch lựa chọn nhà thầu gói thầu: tư vấn khảo sát địa hình, lập đồ án điều chỉnh quy hoạch phân khu tỷ lệ 1/2000 khu vực Cái Rồng, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh |
| 135 | 55/60/4.pdf | Cơ quan | Uỷ ban nhân dân Tỉnh Quảng Ninh Ban quản lý khu kinh tế | Ủy ban nhân dân tỉnh Quảng Ninh Ban Quản lý Khu kinh tế |
| 136 | 55/60/4.pdf | Trích yếu | Quyết định về việc phê duyệt Hồ sơ mời thầu gói thầu: Tư vấn khảo sát địa hình, lập Đồ án Điều chỉnh Quy hoạch phân khu tỷ lệ 1/2000 khu vực Cái Rồng, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh. | Quyết định về việc phê duyệt hồ sơ mời thầu gói thầu: tư vấn khảo sát địa hình, lập đồ án điều chỉnh quy hoạch phân khu tỷ lệ 1/2000 khu vực Cái Rồng, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh |
| 137 | 55/60/5.pdf | Ký hiệu | /QÐ-BQLKKT | /QĐ-BQLKKT |
| 138 | 55/60/5.pdf | Cơ quan | Uỷ ban nhân dân Tỉnh Quảng Ninh Ban quản lý khu kinh tế | Ủy ban nhân dân tỉnh Quảng Ninh Ban Quản lý Khu kinh tế |
| 139 | 55/60/5.pdf | Trích yếu | Quyết định về việc phê duyệt Tổ chuyên gia đấu thầu gói thầu: Tư vấn khảo sát địa hình, lập Đồ án Điều chỉnh Quy hoạch phân khu tỷ lệ 1/2000 khu vực Cái Rồng, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh | Quyết định về việc phê duyệt tổ chuyên gia đấu thầu gói thầu: tư vấn khảo sát địa hình, lập đồ án điều chỉnh quy hoạch phân khu tỷ lệ 1/2000 khu vực Cái Rồng, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh |
| 140 | 55/60/6.pdf | Cơ quan | Uỷ ban nhân dân Tỉnh Quảng Ninh Ban quản lý khu kinh tế | Ủy ban nhân dân tỉnh Quảng Ninh Ban Quản lý Khu kinh tế |
| 141 | 55/60/6.pdf | Trích yếu | Về việc tham dự mở thầu đề xuất tài chính gói thầu: Tư vấn khảo sát địa hình, lập Đồ án Điều chỉnh Quy hoạch phân khu tỷ lệ 1/2000 khu vực Cái Rồng, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh. | Về việc tham dự mở thầu đề xuất tài chính gói thầu: tư vấn khảo sát địa hình, lập đồ án điều chỉnh quy hoạch phân khu tỷ lệ 1/2000 khu vực Cái Rồng, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh |
| 142 | 55/60/7.pdf | Cơ quan | Ban quản lý khu kinh tế Quảng Ninh | Ban Quản lý Khu kinh tế Quảng Ninh |
| 143 | 55/60/7.pdf | Trích yếu | Hồ sơ mời thầu Gói thầu: Tư vấn khảo sát địa hình, lập đồ án Điều chỉnh Quy hoạch phân khu tỷ lệ 1/2000 khu vực Cải Rồng, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh | Hồ sơ mời thầu gói thầu: tư vấn khảo sát địa hình, lập đồ án điều chỉnh quy hoạch phân khu tỷ lệ 1/2000 khu vực Cái Rồng, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh |
| 144 | 55/60/8.pdf | Cơ quan | Uỷ ban nhân dân Tỉnh Quảng Ninh Ban quản lý khu kinh tế | Ủy ban nhân dân tỉnh Quảng Ninh Ban Quản lý Khu kinh tế |
| 145 | 55/60/8.pdf | Trích yếu | Quyết định về việc phê duyệt danh sách nhà thầu đáp ứng yêu cầu về kỹ thuật Gói thầu: Tư vấn khảo sát địa hình, lập Đồ án Điều chỉnh Quy hoạch phân khu tỷ lệ 1/2000 khu vực Cái Rồng, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh. | Quyết định về việc phê duyệt danh sách nhà thầu đáp ứng yêu cầu về kỹ thuật gói thầu: tư vấn khảo sát địa hình, lập đồ án điều chỉnh quy hoạch phân khu tỷ lệ 1/2000 khu vực Cái Rồng, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh |
| 146 | 55/60/9.pdf | Cơ quan | Ban quản lý khu kinh tế Quảng Ninh | Ban Quản lý Khu kinh tế Quảng Ninh |
| 147 | 55/60/9.pdf | Trích yếu | Biên bản thương thảo và hoàn thiện hợp đồng Tư vấn Khảo sát địa hình, lập Đồ án Điều chỉnh Quy hoạch phân khu tỷ lệ 1/2000 khu vực Cái Rồng, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh | Biên bản thương thảo và hoàn thiện hợp đồng tư vấn khảo sát địa hình, lập đồ án điều chỉnh quy hoạch phân khu tỷ lệ 1/2000 khu vực Cái Rồng, Khu kinh tế Vân Đồn, tỉnh Quảng Ninh |
| 148 | 52/55/10.pdf | Cơ quan | Uỷ ban nhân dân Tỉnh Quảng Ninh Ban quản lý khu kinh tế | Ủy ban nhân dân tỉnh Quảng Ninh Ban Quản lý Khu kinh tế |
| 149 | 52/55/10.pdf | Trích yếu | Về việc Công ty Đầu tư Thương mại Thủy sản Thống Nhất đề nghị lập Điều chỉnh Quy hoạch chi tiết xây dựng tỷ lệ 1/500 khu công viên du lịch Hòn Rồng | Về việc Công ty Đầu tư Thương mại Thủy sản Thống Nhất đề nghị lập điều chỉnh quy hoạch chi tiết xây dựng tỷ lệ 1/500 khu công viên du lịch Hòn Rồng |
| 150 | 52/55/11.pdf | Trích yếu | Về việc xin lập Quy hoạch chi tiết Điều chỉnh cục bộ tỷ lệ 1/500 khu công viên du lịch Hòn Rồng tại thị trấn Cái Rồng, huyện Vân Đồn, tỉnh Quảng Ninh. | Về việc xin lập quy hoạch chi tiết điều chỉnh cục bộ tỷ lệ 1/500 khu công viên du lịch Hòn Rồng tại thị trấn Cái Rồng, huyện Vân Đồn, tỉnh Quảng Ninh |
| 151 | 52/55/12.pdf | Cơ quan | Ủy ban nhân dân Huyện Vân Đồn | Ủy ban nhân dân huyện Vân Đồn |
| 152 | 52/55/12.pdf | Trích yếu | Về việc thỏa thuận Nhiệm vụ và Quy hoạch Điều chỉnh cục bộ Dự án khu công viên du lịch Hòn Rồng, thị trấn Cái Rồng, huyện Vân Đồn | Về việc thỏa thuận nhiệm vụ và quy hoạch điều chỉnh cục bộ dự án khu công viên du lịch Hòn Rồng, thị trấn Cái Rồng, huyện Vân Đồn |

## Câu hỏi còn mở

- Có danh mục chính thức "Tên loại tài liệu" theo TT05 (đủ mã 01–32) không? Hiện chỉ có 9 mã thấy trong mẫu.
- Người dùng duyệt 152 ô khác nhau giữa tab `mau` và tab `mau_chuan_hoa` (mục 9.5), nhất là cách viết tên doanh nghiệp và tên viện (mục 9.2).
- Có cho phép giao diện nhập danh sách khi chọn "Viết hoa theo danh sách" không? Cần sửa `gui/hop_loai.rs` dòng 235.
- Danh sách cụm hiện gắn với dự án Vân Đồn, Quảng Ninh. Dự án khác cần thêm địa danh và tên cơ quan.
