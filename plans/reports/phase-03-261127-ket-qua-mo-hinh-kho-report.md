# Phase 03 — mô hình + kho Xóa ghim: kết quả

## API mới (cho phase 04 / 06 / 07)

`xoa_ghim/loi/vung.rs`
- `LoaiVung::{Cat, Giu}`, `LoaiVung::la_cat()`; `SAU_CAT_MAC_DINH = 0.03`; `co_san_cat(vi_tri: ViTri) -> Vung` (chỉ `Canh*`; trái/phải dùng `rong`, trên/dưới dùng `cao`; áp `TatCa`).
- Khung giữ = `Vung { vi_tri: Tay, loai: Giu, x, y, rong, cao }` (rong, cao ≥ 0,02).

`xoa_ghim/loi/thao_tac.rs` (mới)
- `LoaiThaoTac::{Xoay, Nghieng}`; `ThaoTac { loai, ap_trang, gia_tri: i16 }` (+ `hop_le()`); xoay ∈ {0,90,180,270}, nghiêng −450…450 (0,1°, dương = theo kim).
- `KhungCat { x, y, rong, cao }` (tỉ lệ trang gốc), `BienDoiTrang { xoay: u16, nghieng: i16, khung: Option<KhungCat> }`.
- `giai_trang(vung_chung, vung_rieng, tt_chung, tt_rieng, trang, nghieng_tu_dong: Option<i16>) -> BienDoiTrang`. Nghiêng đo tự động chỉ dùng khi không có thao tác nghiêng nào áp trang (tay thắng tự động).
- `goc_tu_thanh(t) -> f64` (độ), `thanh_tu_goc(g) -> f64`; `NGHIENG_TOI_DA = 450`, `KHUNG_TOI_THIEU = 0.02`.

`xoa_ghim/loi/xu_ly.rs`: `TuyChon.tu_nghieng: bool` (mặc định false).

`xoa_ghim/loi/kho.rs`
- `THAO_TAC_THU_MUC = KHAC_TU+4`, `THAO_TAC_FILE = KHAC_TU+5`. `TOI_DA_VUNG` đã bỏ.
- `ThuMuc.thao_tac: Vec<ThaoTac>`, `VungFile.thao_tac: Vec<ThaoTac>`. `ThuMuc.vung` / `VungFile.vung` trong bộ nhớ chứa vùng xoá rồi vùng cắt; `ma_hoa()` của hai struct chỉ ghi vùng xoá (đúng byte cũ).
- `doc_thu_muc / ghi_thu_muc / doc_vung_file / ghi_vung_file` tự tách khi ghi, gộp khi đọc. `doc_vung_file` trả `Some` nếu có ít nhất một trong hai bản ghi (file chỉ có xoay vẫn đọc được).
- `DuLieuThaoTac { luc, vung, thao_tac }` + `tu(luc, vung, tt)`, `rong()`, `ma_hoa()`, `giai_ma(b, rieng: bool)` (chung chỉ Mọi/Lẻ/Chẵn, riêng chỉ `MotTrang`, sai phạm vi → `None`).
- `ma_cau_hinh(vung /* xoá + cắt */, thao_tac, tc, xuat) -> u64`.
- `chuyen_vung_rieng_cu(vf: &mut VungFile, so_trang) -> bool`; `chuyen_vung_rieng_file(k, id_file, id_nguon, so_trang, chung: &ThuMuc, luc) -> bool` (ghi lại VUNG_FILE, cập nhật mã nhật ký nếu đang đúng mã cũ).
- `hop_le(&Vung)` thêm: `Cat` phải ở `Canh*`, `Giu` phải `Tay` với cạnh ≥ 0,02.

## Định dạng bản ghi
- `VUNG_THU_MUC / VUNG_FILE / NHAT_KY / GHI_THU_MUC`: phiên bản 2, không đổi; bit 5 cờ tuỳ chọn = `tu_nghieng` (bản cũ chỉ đọc bit 0–3). Đọc 1…3.
- `THAO_TAC_*`: `[3][luc u64][n_vung u32][vùng × 48 B, loại 3 = Cat, 4 = Giu][n_tt u32][thao tác × 8 B: loại u8, kiểu trang u8, trang u32, giá trị i16]`. Mã loại 3/4 chỉ hợp lệ ở phiên bản ≥ 3.
- Giải mã: `số khai báo × cỡ mục ≤ byte còn lại` (checked_mul) trước khi cấp bộ nhớ.
- `ma_cau_hinh`: tiền tố byte 2 cố định; phần cắt + thao tác chỉ nối khi có. Không thao tác mới = mã cũ.
- Gói phiên: 2 loại mới được đóng / nhập / kiểm; `PHIEN_BAN_GOI` vẫn 2.

## Migration
`chuyen_vung_rieng_cu` đổi vùng xoá riêng Mọi/Lẻ/Chẵn thành `MotTrang(t)` giữ thứ tự; test chứng minh tập vùng áp từng trang không đổi. Chưa gọi từ màn hình (phase 06 gọi khi mở file biết `so_trang`; truyền `chung` = ThuMuc đang mở, `id_nguon` = id gốc theo ghi đè).

## Test mới
thao_tac.rs: ưu tiên Trang chọn > Lẻ/Chẵn > Mọi, không cộng dồn, tự động vs tay, khung (dải sâu nhất, khung giữ thắng, ≥ 0,02), góc thanh khứ hồi, 800 vùng × 200 trang < 5 ms.
kho.rs: khứ hồi mọi bản ghi mới; bản ghi cũ byte-identical + `ban_cu::giai_ma` đọc đủ vùng xoá khi có dữ liệu mới; thư mục cũ mở lại không dải cắt, mã không đổi; `ma_cau_hinh` đổi theo từng thao tác mới; v1 đọc được; số khai vượt byte / tràn nhân → `None`; 501 và 800 vùng lưu / đọc qua kho; cụt / thừa / loại 3 ở bản 2 / nghiêng > 450 / sai phạm vi; `don`; chuyển vùng cũ + nhật ký.
app/phien_lam_viec/tests.rs: gói phiên mang vùng cắt + thao tác chung / riêng, bản ghi sai phạm vi bị bỏ.

## Lệch / lưu ý
- Sửa tối thiểu ngoài danh sách: `loi/lo.rs` (gọi `ma_cau_hinh(.., &[], ..)` + literal `VungFile` trong test) và `loi/xuat.rs` (3 chỗ gọi `ma_cau_hinh`) — chỉ để biên dịch; phase 04 phải truyền thao tác thật (hiện mã cấu hình ở lõi chưa gồm xoay / nghiêng, chỉ gồm vùng cắt do `vung` đã chứa).
- `lo::chay` / `doc_tinh_trang` chưa nạp `thao_tac` (chỉ `vung`) — phase 04.
- Vùng `Cat` / `Giu` nằm trong `vung` mà lõi xử lý nhận: `xu_ly` chỉ lọc `Xoa/BaoVe/VoDoi` nên bỏ qua, an toàn.
