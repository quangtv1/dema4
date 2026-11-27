# Kết quả: rút động cơ phân tích của Tách xuống `chung/phan_tich/`

Branch `xg-p01`. Chỉ di chuyển / đổi đường `use`, không đổi hành vi, không đổi định dạng cache / kho.

## Đã chuyển (`chuc_nang/tach_van_ban/loi/` -> `chung/phan_tich/`)

| Mục | Đích |
|---|---|
| `huong_trang.rs` (+ `mau_dau_vao_huong.f32` cho test) | `huong_trang.rs` |
| `chi_so_trang.rs` | `chi_so_trang.rs` |
| `doc_ma.rs` | `doc_ma.rs` |
| `dung_luong.rs` (`ThongTinTrang`, `doc_thong_tin_file`) + `LOI_MAT_KHAU` (từ `tach.rs`) | `dung_luong.rs` |
| `hang_doi.rs` | `hang_doi.rs` |
| `phan_tich.rs`: `CauHinhPhanTich`, `KetQuaTrang`, `lech_ky_tu`, `la_index`, `anh_nho`, `phan_tich_trang`, hằng `LECH_MA_TOI_DA`, `CANH_ANH_NHO`, test đo thời gian | `phan_tich_trang.rs` |

Ở lại Tách (`loi/phan_tich.rs`): `NhanTuDong`, `gan_nhan`, cùng hai test mẫu thật chạy tay (`phan_tich_mau_1/2`, chuyển từ `hang_doi.rs` vì cần `Nhan`).

Mới trong `chung`:
- `phan_tich_trang::la_noi_dung(&KetQuaTrang, &CauHinhPhanTich) -> bool` — hàm thuần, thay `gan_nhan` ở chỗ quyết định trang nào chạy hướng.
- `phan_tich_trang::viec_con_thieu(trang, ch) -> Vec<ViecTrang>` — hàm; `PhienPhanTich::viec_con_thieu` gọi lại.
- `hang_doi::so_luong_mac_dinh()` — N−1 luồng (tối thiểu 1); `gui/du_lieu.rs` dùng.
- `SuKienPhanTich::Trang` bỏ trường `nhan`; Tách tự gọi `gan_nhan` ở bên nhận (`du_lieu.rs` đã làm sẵn).

Sai khác nhỏ so với phase file: `viec_con_thieu` nhận `impl IntoIterator<Item = &[TrangCache]>` thay vì `&[Vec<TrangCache>]` để `PhienPhanTich` không phải sao chép (`ho_so.iter().map(|h| h.trang.as_slice())`). Truyền `v.iter().map(Vec::as_slice)` nếu có `&[Vec<_>]`.

## API cho Xóa ghim (Scan hướng)

```rust
use crate::chung::phan_tich::hang_doi::{self, HangDoi, SuKienPhanTich, ViecTrang, XepThuTu};
use crate::chung::phan_tich::phan_tich_trang::{CauHinhPhanTich, KetQuaTrang, la_noi_dung, viec_con_thieu};

// 1. Cấu hình: CauHinh::cau_hinh_phan_tich() (chung/cau_hinh.rs) hoặc CauHinhPhanTich { quet_trang, quet_ma: false, quet_xoay: true, .. }
// 2. Việc: viec_con_thieu(trang_theo_file, &ch)  (theo TrangCache đã nạp từ kho)  hoặc  hang_doi::viec_ca_thu_muc(&[so_trang_moi_file])
// 3. Chạy:
let (gui, nhan) = std::sync::mpsc::channel();
let hang = HangDoi::moi(viec.clone());                 // Arc<HangDoi>; hang.uu_tien(&[..]) / hang.bo(v) / hang.dung() (dừng < 1 s)
let xep = XepThuTu::moi(viec);                          // tuỳ chọn: đưa kết quả ra đúng thứ tự (hồ sơ, trang)
hang_doi::chay(hang.clone(), Arc::new(duong_dan_pdf), ch.clone(), hang_doi::so_luong_mac_dinh(), gui);
// 4. Đọc: lặp nhan.try_recv():
//    SuKienPhanTich::Trang { viec, kq: KetQuaTrang, anh_nho: Option<Anh> } | Loi { viec, loi } | Xong
// 5. Ghi cache: gán kq vào TrangCache.ket_qua (chung/pdf/cache_trang.rs) rồi lưu qua chung::kho (kho.phan_tich(id) đọc lại).
//    Hướng: kq.huong (Option<PhanBoHuong>) -> huong_trang::ket_luan(&pb, tin_cay) -> goc != 0 = nghi xoay.
```
`la_noi_dung(&kq, &ch)` cho biết trang có thuộc diện chạy hướng (Xóa ghim nên đặt `quet_ma` đúng theo ý định để index không bị loại).

## Kiểm thử

- `cargo test --release -j 3`: 446 passed, 0 failed, 60 ignored.
- `cargo clippy --release --all-targets`: không có cảnh báo ở file thuộc phase; còn cảnh báo cũ ở `boc_tach/loi/mo_hinh.rs`, `muc_luc/loi/mau.rs`, `xoa_ghim/{gui/tests,loi/ai,hinh_thai,kho,doi_chieu}.rs`, `chung/license/tests.rs`, `chung/pdf/anh.rs` (không sửa, ngoài quyền sở hữu).
- Test mới (chung): `la_noi_dung` các trường hợp index / trắng / nghi trắng / tắt quét; `viec_con_thieu` hàm (loại quét, trang đã xoá).
- Test mới (Tách): `la_noi_dung_khop_gan_nhan` so với `gan_nhan(.. quet_xoay:false)` trên 144 tổ hợp mã / chỉ số / ngưỡng / loại quét.
- Test `hang_doi` còn nguyên kỳ vọng; ý khẳng định nhãn Trắng đổi thành `phan_loai(chi_so) == LoaiTrang::Trang`.
- Chưa chạy: `kiem_thu_tai::tach` so TSV mốc (`$S/kho/pdf_10k` không có trong môi trường; mốc phase 10a chưa chụp).

## Ghi chú cho docs (chưa sửa)

`docs/system-architecture.md` dòng 45: ngoại lệ `chung/pdf/cache_trang.rs → tach_van_ban::loi` (kết quả phân tích) đã hết. `chung/kho.rs → tach_van_ban::loi::nhan::{Nhan, Xoay}` và `chung/moc_sua.rs → BangNhan` còn lại. `chung/cau_hinh.rs::cau_hinh_phan_tich` giờ trả kiểu `chung`, không còn là ngoại lệ (dòng 44 còn `ket_noi`, `anh`). Test chạy tay trong `chung/phan_tich/{doc_ma,hang_doi,dung_luong,huong_trang}.rs` vẫn gọi `tach_van_ban::loi::thu_muc_mau` / `nhan::doc_file_nhan` (như `chung/pdf/cat.rs` đã làm).
