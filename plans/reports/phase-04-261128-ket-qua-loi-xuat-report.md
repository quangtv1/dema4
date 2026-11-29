# Phase 04 — lõi xuất xoay / nghiêng / cắt: kết quả

## Đã làm

- `xoa_ghim/loi/bien_doi.rs` (mới): `xoay_90`, `khung_sau_xoay`, `mau_nen_vien`, `xoay_nghieng` (song tuyến, song song theo dòng), `khung_diem`, `cat`, `kho_ra`, `xu_ly_anh`.
- `loi/xuat.rs`: `VungChay`, vòng trang mới, `co_lo`, `KetQuaFile` thêm trường, `xoa_ghim_file_voi` nhận `&VungChay`.
- `chung/pdf/cat.rs`: `ghep_trang_cat` (+ hộp trang). `ghep_trang` đổi thân thành gọi hàm chung, chữ ký / hành vi không đổi.
- `loi/lo.rs`: `chay_thao_tac`, `trang_thai_thao_tac`, `TinhTrangFile.thao_tac`; `doc_tinh_trang` nạp thao tác riêng.
- Sửa ngoài danh sách: `xoa_ghim/loi.rs` (+1 dòng `pub mod bien_doi;`). Không đụng `gui/*`, `cau_hinh.rs`, `quet.rs`, `nghieng.rs`, `kho.rs`, `xu_ly.rs`.

## Quy ước hình học (quan trọng cho GUI)

- `KhungCat` = tỉ lệ của trang **đã xoay 90°** (không phải trang gốc chưa xoay). Nghiêng giữ nguyên khổ nên không đổi tỉ lệ. Lớp Crop trong GUI vẽ theo trang đã xoay, khớp với chỗ này.
- Vùng xoá / bảo vệ vẫn theo toạ độ trang gốc (chưa xoay): xoá ghim chạy trước xoay.
- Nghiêng dương = theo kim đồng hồ, đơn vị 0,1°, quanh tâm ảnh, ảnh nguồn lấy mẫu qua phép xoay ngược, ngoài ảnh tính là màu nền nên mép hoà vào nền (không viền tối).
- Màu nền hở = trung vị từng kênh của dải viền 2 % cạnh ngắn (bỏ điểm xám < 80), tính trên ảnh đã xoay 90° trước nghiêng; `TuyChon.nen_trang` → trắng.

## Ưu tiên và quyết định từng trang

`VungChay::bien_doi(so)` = `thao_tac::giai_trang(chung, rieng, tt_chung, tt_rieng, so, None)`: Trang chọn > Lẻ / Chẵn > Mọi; nghiêng tay thắng tự động (tham số tự động hiện truyền `None`, chờ phase đo nghiêng).

| Trang | Cách xử lý |
|---|---|
| nằm trong `trang_trang` | bỏ (không có trong file ra, không tính vào cỡ lô) |
| có vùng xoá / bảo vệ / vô đối, hoặc nghiêng ≠ 0 | vẽ → `xu_ly_anh` → trang ảnh mới |
| chỉ khung cắt (± xoay) | `ghep_trang_cat`: chép + CropBox = MediaBox, giữ ảnh / chữ vector |
| chỉ xoay | `ghep_trang(.., xoay)`: chép + `/Rotate` cộng thêm |
| còn lại | chép như cũ (`ghep_trang(.., 0)`) |

Chỉ số đích `thu_tu` tách khỏi chỉ số nguồn (bỏ trang không làm lệch). `KetQuaFile` thêm `so_trang_ra, so_xoay, so_nghieng, so_cat`.

`ghep_trang_cat`: hộp hiện thị gốc = `CropBox ∩ MediaBox` (thiếu → MediaBox, thiếu cả hai → 612×792); `/Rotate` nguồn được giữ rồi cộng xoay thêm; khung (tỉ lệ trang đã xoay tổng) đổi ngược về hộp chưa xoay theo 4 góc rồi đặt vào toạ độ trang cộng gốc hộp (gốc MediaBox khác 0 đúng). `UserUnit` không cần nhân vì tỉ lệ độc lập (MuPDF nhân vào khổ hiển thị; test UserUnit 2 xác nhận). `TrimBox` / `BleedBox` / `ArtBox` của nguồn bị kẹp vào hộp mới, rỗng → xoá.

Lô: `co_lo(lo_10, co_nghieng)` = 1 khi tắt Lô 10; 10 khi bật; **4 khi bật Lô 10 và file có trang nghiêng** (trang bỏ không tính). Tắt Lô 10 vẫn từng trang (không tăng lên 4).

## API cho xem trước (phase 07)

Để Đích = ảnh ra thật, gọi đúng chuỗi lõi xuất dùng:

```text
let (anh, dpi, kho_goc) = xuat::ve_trang(doc, so, dpi_chon)?;          // như cũ
let vc = VungChay { chung, rieng, tt_chung, tt_rieng, trang_trang };   // 'a slices
let bd = vc.bien_doi(so);                                              // BienDoiTrang { xoay, nghieng, khung }
let ai = xu_ly::khung_ai(&anh, &vung_tat_ca, so as u32, &tc);          // nếu nhan_dien (như cũ)
let dich = bien_doi::xu_ly_anh(anh, dpi, &vung_tat_ca, so as u32, &bd, &tc, &ai);
let kho_ra_pt = bien_doi::kho_ra(kho_goc, &bd);                        // khổ trang ra (điểm)
```

- Trang đã xoay 90° chưa nghiêng / cắt (nền cho lớp Gốc biến hình): `bien_doi::xoay_90(anh, bd.xoay)`; khổ: `bien_doi::khung_sau_xoay(rong, cao, bd.xoay)`.
- Hình chữ nhật cắt trên ảnh: `bien_doi::khung_diem(rong, cao, &khung)` → `(x, y, rộng, cao)` điểm ảnh (cùng hàm `cat` dùng).
- Màu hở để vẽ viền: `bien_doi::mau_nen_vien(&anh)`.
- Nghiêng của trang chạy tay: `bd.nghieng` (đơn vị 0,1°); chuyển thanh trượt ↔ góc đã có ở `thao_tac::{goc_tu_thanh, thanh_tu_goc}`.
- `xu_ly_anh` nhận `anh` theo giá trị (nhả bộ nhớ sớm); xem trước cần giữ ảnh gốc thì `clone()` trước.
- Mã cấu hình / trạng thái: `VungChay::ma_cau_hinh(&tc, &xuat)` dùng chung cho nhật ký và `lo::trang_thai_thao_tac`.

## Việc GUI cần nối (không thuộc phase này)

- `gui/chay.rs:206` còn gọi `lo::chay_voi` (không thao tác chung) và `:62` gọi `lo::trang_thai` → hai hàm giữ nguyên chữ ký để không vỡ biên dịch. Cần đổi sang `lo::chay_thao_tac(.., &chung, &tt_chung, ..)` và `lo::trang_thai_thao_tac(tt, &chung, &tt_chung, ..)`, đồng thời gán `thao_tac: self.bo.vf.thao_tac.clone()` khi dựng `TinhTrangFile { vung_rieng, .. }` ở `:61`; sau đó `chay_voi` / `trang_thai` có thể bỏ.
- Ghi chú: file ra được tạo mới với nhật ký mã gồm thao tác chung + riêng — thao tác thiếu ở trạng thái → "cấu hình đã đổi".
- Trang gán Trắng: trường `VungChay.trang_trang` đã hỗ trợ; `lo.rs` hiện truyền `&[]` (dữ liệu nhãn đến sau). Nhãn Trắng chưa vào `ma_cau_hinh` (phase nhãn tự quyết định có thêm vào mã không).
- Tự chỉnh nghiêng (`TuyChon.tu_nghieng`): `bien_doi(so)` truyền `None` cho nghiêng tự động; phase đo nghiêng cần thêm đầu vào góc theo trang.

## Test

- `bien_doi`: `xoay_90` ×4 = gốc + đúng hướng, `khung_sau_xoay` khứ hồi, +2° / −3,5° đo đúng ± 0,1°, góc hở = nền, `mau_nen_vien` bỏ viền đen / trắng khi toàn đen, `cat` + `kho_ra`, `xu_ly_anh` ra đúng khổ khung, hở tô nền / trắng, không thao tác = ảnh xoá ghim.
- `xuat` (PDF `thu_nghiem` + PDF ảnh của file test):
  - chỉ xoay: `/Rotate` đúng, băm ảnh nhúng = nguồn, `dpi = 0`, không trang vẽ; Trang chọn 180° thắng Mọi 90°;
  - chỉ cắt: ma trận `/Rotate` nguồn {0, 90, 180, 270} × xoay thêm {0, 90, 180, 270} × UserUnit {1, 2}, MediaBox gốc (50, 20), Trim / Bleed / Art → khổ ra ± 0,5 pt, CropBox = MediaBox, hộp phụ trong khung (ArtBox ngoài khung bị bỏ), và ảnh vẽ 72 dpi của trang cắt khớp vùng tương ứng của trang chỉ xoay (lưới ô xám); ảnh nhúng giữ byte, chữ vector trích được;
  - xoay 90° + nghiêng 10° + khung → khổ = khung × khổ đã xoay; hở tô trắng (Nền trắng) / nền ảnh, không viền tối;
  - bỏ trang: thứ tự và số trang ra đúng, lô = từng trang byte-for-byte;
  - `co_lo` = 1 / 1 / 10 / 4; `ma_cau_hinh` không đổi khi không thao tác, đổi khi có.
- `lo`: thao tác chung (Mọi 90°, Chẵn 270°) + riêng file A (Trang chọn 3 → 180°): `/Rotate` từng trang của 2 file đúng; trạng thái `DaXoa { dung_cau_hinh }` đúng / sai khi bỏ / đổi thao tác.
- Kết quả: `cargo test --release` 479 passed, 0 failed, 60 ignored; `clippy --all-targets` không cảnh báo mới (các cảnh báo còn lại sẵn có ở `ai.rs`, `hinh_thai.rs`, `doi_chieu.rs`, `kho.rs`, `gui/tests.rs`...).

## Byte-identical khi không thao tác

Đường cũ giữ nguyên: trang không có thao tác hình học đi qua `ve_trang → khung_ai → xoa_ghim_trang → ma_hoa_anh → them_trang_anh` với khổ `ve_trang` (không nhân khung), trang không vùng đi `ghep_trang(.., 0)` như cũ; `xoay_90(0)` / không nghiêng / không cắt trả đúng ảnh vào. Khác biệt duy nhất: vùng `Cat` / `Giu` không còn khiến trang bị vẽ lại (chỉ vùng xoá / bảo vệ / vô đối) — chỉ ảnh hưởng dữ liệu mới. Chưa chạy `kiem_thu_tai::xoa_ghim` trùng byte (để phase kiểm thử tải).

## Chưa giải quyết

- Chưa đo RSS đỉnh khi nghiêng (phase kiểm thử tải).
- `xoay_nghieng` dùng `par_chunks_mut` lồng trong pool trang: tận dụng nhân khi chỉ 1 trang vẽ; chưa đo ảnh hưởng thông lượng với lô 4 trang nghiêng.
