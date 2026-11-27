# Phase 05 (lõi): Scan hướng + đo nghiêng + duyệt — kết quả

Branch `xg-p05`. Chỉ lõi, chưa nối vào xuất / giao diện / gói phiên.

## File
- Mới: `xoa_ghim/loi/quet.rs`, `xoa_ghim/loi/nghieng.rs`.
- Sửa: `xoa_ghim/loi/kho.rs` (3 bản ghi mới + `don`), `xoa_ghim/loi.rs` (2 dòng `mod`).

## Kho (`loi/kho.rs`, phiên bản ghi 3)
| Bản ghi | Mã | API |
|---|---|---|
| `QUET` | KHAC_TU+6 | `doc_quet(k, id) -> Option<Vec<TrangCache>>`, `ghi_quet(k, id, &[TrangCache])` — đúng định dạng `cache_trang` |
| `NGHIENG` | KHAC_TU+7 | `DoNghieng { luc, trang: BTreeMap<u32, i16> }`, `doc_nghieng`, `ghi_nghieng`; trang từ 0, đơn vị 0,1°, có cả trang đo ra 0 |
| `DUYET_FILE` | KHAC_TU+8 | `DuyetFile { luc, trang: BTreeMap<u32, DuyetTrang { nhan: Option<NhanDuyet{Trang, NoiDung}>, xac_nhan_xoay }> }`, `doc_duyet`, `ghi_duyet` |

Rỗng = bỏ bản ghi. Giải mã kiểm `số mục × cỡ ≤ byte còn lại`, từ chối mục thừa / cụt / trùng trang / nhãn lạ / nghiêng ngoài ±45°. `don` giữ cả 3 theo `con_song`. Bản ghi cũ không đổi byte.

## API cho giao diện (`loi/quet.rs`)
Trang đánh số từ 0 (như `ApTrang::MotTrang`).

```rust
// Quét
pub fn cau_hinh_quet(ch: &CauHinhPhanTich) -> CauHinhPhanTich          // ép quet_trang + quet_xoay, tắt quet_ma
pub struct FileQuet { pub pdf: PathBuf, pub id: Id }
PhienQuet::bat_dau(kho_tach: &'static Mutex<Kho>, kho_xg: &'static Mutex<Kho>, file: Vec<FileQuet>,
                   ch: &CauHinhPhanTich /* cfg.cau_hinh_phan_tich() */, bao: Box<dyn Fn(&TienDo) + Send>) -> PhienQuet
phien.tien_do() -> TienDo   // GiaiDoan{ChuanBi,DangQuet,Xong,DaDung}, tong_trang, dung_lai, can_quet, da_quet, so_loi, thong_bao_loi
phien.dung(); phien.da_ket_thuc(); phien.cho() -> TienDo   // Drop = dừng
pub fn ket_qua_da_co(kho_tach: &Mutex<Kho>, kho_xg: &Mutex<Kho>, ids: &[Id]) -> Vec<Vec<TrangCache>>  // Tách + QUET, chỉ đọc

// Nhóm / duyệt (thuần)
pub fn phan_nhom(ket_qua: &[TrangCache], duyet: &DuyetFile, ch: &CauHinhPhanTich) -> NhomTrang
//   NhomTrang { nghi_trang: Vec<NghiTrang{trang, goi_y_trang}>, nghi_xoay: Vec<NghiXoay{trang, goc, tin_cay}>, bo: Vec<u32>, chua_quet: usize }
//   NhomTrang::con_lai()
pub fn liet_ke_nghi(&[NhomTrang]) -> Vec<TrangNghi{file, trang, nghi_trang, nghi_xoay}>
pub fn con_lai_tat_ca(&[NhomTrang]) -> usize                              // != 0 → chặn Thực hiện
pub fn gan_nhan / xac_nhan_xoay / xoay_thu(&mut Vec<ThaoTac>, trang, goc) -> bool / ve_nhu_cu
pub enum QuyetDinh { GanNhan, ChapNhanXoay, GiuHuong, VeNhuCu }
pub fn ap_quyet_dinh(duyet, thao_tac, &[QuyetDinh], luc) -> usize         // hàng loạt, đặt duyet.luc
```
Dùng: màn hình đọc `kho::doc_duyet` + `ket_qua_da_co`, gọi `phan_nhom` (đổi ngưỡng / `tin_cay_xoay` chỉ gọi lại, không quét lại), áp quyết định rồi `kho::ghi_duyet` + ghi `thao_tac` riêng của file (`VungFile.thao_tac`). Kết quả mới ghi xuống kho mỗi ~1 s và khi kết thúc / dừng; màn hình gọi lại `ket_qua_da_co` khi `bao` báo.

Hành vi:
- Thứ tự nguồn: `PHAN_TICH` của kho Tách (chỉ đọc, không bao giờ ghi) → `QUET` → `viec_con_thieu` → `hang_doi::chay` (`so_luong_mac_dinh()` luồng). Trạng thái duyệt của Tách (`DA_XOA`…) bị bỏ khi gộp.
- Trang index đã đọc mã trong kết quả Tách không bị vẽ lại chỉ để chạy hướng.
- `dung_lai` = tổng trang − số trang phải chạy. Lượt có kết quả Tách đủ / lượt 2: `can_quet = 0` (0 lần vẽ, 0 mô hình).
- Nghi trắng gồm trang dưới ngưỡng (`goi_y_trang = true`); không tự bỏ trang nào. Nhãn Trắng → `bo`; nhãn Nội dung → không vào Nghi trắng.
- Nghi xoay = `ket_luan(.., tin_cay_xoay)` ≠ 0° và chưa `xac_nhan_xoay`. Xoay thử = `ThaoTac Xoay MotTrang`; xác nhận giữ thao tác; `ve_nhu_cu` xoá thao tác + xác nhận.
- Lỗi: file không đọc được / trang lỗi → `so_loi` + `thong_bao_loi`, file khác vẫn quét; lỗi ghi kho báo vào `thong_bao_loi` (kho chỉ-bộ-nhớ cũng báo, dữ liệu vẫn giữ trong bộ nhớ).

## Đo nghiêng (`loi/nghieng.rs`)
`do_nghieng(&Anh) -> i16` (0,1°, dương = xoay ảnh theo kim để thẳng; cùng dấu `ThaoTac` nghiêng), `do_nghieng_trang(&mupdf::Page) -> Result<i16, String>` (render 100 dpi). Hình chiếu theo dòng, thô 0,5° → tinh 0,1° trong ±5°; < 0,3°, mực < 0,5 %, hoặc đỉnh / trung vị < 1,05 → 0. Hằng số: `GIOI_HAN = 50`, `NGHIENG_TOI_THIEU = 3`.

## Cần nối sau (chưa làm, file thuộc agent khác)
- `loi/{lo,xuat}.rs`: khi `tc.tu_nghieng`: trang chưa có trong `kho::doc_nghieng(id)` → render gốc, `nghieng::do_nghieng(&anh)`, ghi `DoNghieng` (kể cả 0). Truyền giá trị vào `thao_tac::giai_trang(.., nghieng_tu_dong: Some(g))`. Đo 0 và không việc khác → chép nguyên trang.
- Bỏ trang: `VungChay.bo_trang` = `phan_nhom(..).bo` (hoặc các trang có `NhanDuyet::Trang` trong `doc_duyet`); `ma_cau_hinh` nối danh sách bỏ khi có.
- `gui/xem_truoc.rs`: đo trang đang xem bằng `do_nghieng_trang`.
- `app/phien_lam_viec/xoa_ghim.rs`: gói `DUYET_FILE` (nhãn người dùng); không gói `QUET` / `NGHIENG`. Thêm `DuyetFile::giai_ma` vào bước kiểm gói.
- Hộp Scan: gọi `PhienQuet::bat_dau` với `kho::chung()` của Xóa ghim và `crate::chung::kho::chung()` (cả hai đều `&'static`).

## Kiểm thử
- `cargo test --release -j 3`: 482 passed, 0 failed, 60 ignored (tất cả test mới chạy cả mô hình hướng thật — mô hình nhúng sẵn trong exe, không cần CI cấu hình).
- `cargo clippy --release --all-targets`: không cảnh báo mới ở 3 file (còn cảnh báo cũ `kho.rs` `type_complexity` ở `ban_cu::giai_ma`).
- Test mới:
  - `nghieng`: ±0,5 / ±1,5 / ±3 / ±5° sai ≤ 0,2° trên PDF thật (khối chữ xoay bằng ma trận `cm`); 0° và 0,2° → 0; trang trắng / vài chấm / ảnh nhỏ → 0; viền đen thẳng trục 2,5 % + 2° → ≈ 2°.
  - `quet` (PDF 4 trang thật + động cơ thật): lượt 1 quét 4/4, kho Tách không ghi, `QUET` có 4 trang; trang xoay 90° gắn Nghi xoay 270°; trang trống + trang 1 dấu chấm vào Nghi trắng (gợi ý Trắng, `bo` rỗng); lượt 2 `can_quet = 0`, `dung_lai = 4`; có sẵn kết quả Tách (chạy động cơ kiểu Tách rồi `ghi_phan_tich`) → `can_quet = 0`, `dung_luong()` kho Tách không đổi, không ghi `QUET`; dừng giữa chừng giữ phần đã quét, lượt sau quét tiếp phần còn lại; file hỏng báo lỗi, file khác vẫn quét.
  - `phan_nhom` / duyệt: dưới ngưỡng không bị bỏ; gán Trắng → `bo`; nhãn Nội dung → không bỏ; đổi ngưỡng nghi / `tin_cay_xoay` đổi nhóm không quét lại; xoay thử → xác nhận → rời Nghi xoay, thao tác còn; xoay thử lại thay chứ không cộng dồn; về như cũ → mất; liệt kê nhiều file; gộp Tách + QUET (ưu tiên Tách, tầng 2 thắng).
  - `kho`: khứ hồi `QUET` / `NGHIENG` / `DUYET_FILE` qua file kho (mở lại), rỗng = bỏ, `don`; cụt / thừa / nhãn lạ / mục vô nghĩa / trùng trang / số khai vượt / nghiêng > 45° / phiên bản lạ bị bỏ.
- Chưa đo: thời gian lượt 1 so với Phân tích Tách trên bộ mẫu lớn (cùng `hang_doi::chay`, cùng số luồng; thêm việc đọc `doc_thong_tin_file` cho file chưa có kết quả — cùng bước Tách làm).

## Lệch so với phase file / giới hạn
- `phan_nhom` không nhận tham số `thao_tac` (không cần: Nghi xoay chỉ phụ thuộc xác nhận).
- Trang gán Nội dung mà trước đó là Nghi trắng (không có hướng): Scan lại **không** chạy hướng cho trang đó. `viec_con_thieu` / `phan_tich_trang` của động cơ quyết định "nội dung" theo ngưỡng, không theo nhãn người dùng, nên trang dưới ngưỡng không bao giờ vào mô hình. Muốn hỗ trợ cần động cơ nhận danh sách trang ép chạy hướng (đổi `chung/phan_tich`, ngoài phạm vi). Mục rủi ro "Trang Nghi trắng không có hướng" trong phase file cần sửa lời.
- Trang index (tờ mã vạch) trông như trang trắng nên vẫn hiện ở Nghi trắng khi Xóa ghim không quét mã; người dùng gán Nội dung hoặc Trắng.
- Phiên quét nhận kho `&'static Mutex<Kho>` (luồng nền giữ kho); test dùng `Box::leak` kho file tạm.
