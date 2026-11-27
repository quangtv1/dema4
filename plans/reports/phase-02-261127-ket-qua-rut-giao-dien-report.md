# Kết quả rút thành phần giao diện Tách sang giao_dien

## Đã chuyển (dưới `dema4_rs/src/`)

| Từ | Sang | Ghi chú |
|---|---|---|
| `chuc_nang/tach_van_ban/gui/chon.rs` (git mv) | `giao_dien/bo_chon.rs` | `BoChon`, `PhimPhu`, `PhimDiChuyen`, `BoCucLuoi` + test; thêm `BoChon::dao_tieu_diem_k` (trước ở `luoi.rs`, `pub(super)`) và `PhongTo` + test đi trước / sau |
| `gui/anh_nho.rs` (git mv) | `giao_dien/anh_nho.rs` | `AnhNho`, `Lru`, `KhoaAnh`, `YeuCau`, `bac_cho`, `ve_xoay`, `BE_NGANG` + test |
| `gui/luoi.rs` (`ChuotLuoi`, `chuot_luoi`) | `giao_dien/luoi_chon.rs` | Nguyên văn (hàm vốn đã trả `ChuotLuoi`, không đẩy `Viec`, nên không đổi thứ tự xử lý); thêm hằng `NEN_CHON`, `XANH_NUT` |
| `gui/thanh_cong_cu.rs` (`tab_loc`, `RONG_MENU_LOC`) | `giao_dien/tab_loc.rs` | thêm `MucLoc` + `menu_loc` (menu thả xuống của tab lọc) |
| `gui/thanh_cong_cu.rs` (khung `thanh_hoi_cua`) | `giao_dien/thanh_hoi.rs` | `thanh_hoi`; nút của Tách ở lại `ManTach::thanh_hoi_cua` |

Ở lại Tách: vỏ `hop_phong_to`, `ManTach`, `Viec`, `Nhan`, `BangTrang`, `menu_phai`, vẽ ô.
`phong_to.rs` có `pub use crate::giao_dien::bo_chon::PhongTo` để `app/tests/chup.rs` (ngoài phạm vi) không đổi.
`gui.rs` giữ `use ... bo_chon::{self as chon}` và `anh_nho` để `du_lieu.rs`, `ve.rs` (ngoài phạm vi) vẫn biên dịch; đổi đường dẫn ở hai file đó khi phase sở hữu chúng chạm tới.
`NEN_CHON`, `XANH_NUT` của Tách nay re-export từ `giao_dien::luoi_chon` (một nguồn).

## Chữ ký công khai cho các phase sau (`crate::giao_dien::...`)

- `bo_chon`: `BoChon::{default, co, so_luong, theo_thu_tu, bo_het, chon_rieng, giu_trong, nhan(Option<u32>, PhimPhu, &[u32]), keo(&[u32]), tha, bam_phai, chon_tat, dao_tieu_diem, dao_tieu_diem_k, phim(PhimDiChuyen, PhimPhu, &[u32], so_cot) -> Option<u32>}`, trường `neo`, `tieu_diem`; `BoCucLuoi::{deu, moi, goc_o, so_hang, cao_hang, o_tai, o_giao_khung}`; `PhongTo::{moi(ds, k), trang, di(bool), co_truoc, co_sau}` (trường `ds, i, nac, cuon_cot`).
- `anh_nho`: `AnhNho::{moi(Vec<PathBuf>, so_luong, Context), co, lay(trang, bac), yeu_cau(Vec<YeuCau>), nhan_anh(&Context), them_anh_xam}`, `bac_cho(rong_px)`, `ve_xoay(painter, hop, tex, goc) -> Rect`.
- `luoi_chon`: `chuot_luoi(ui, &phan_hoi, &BoCucLuoi, goc, vung_nhin, thu_tu, &mut BoChon, &mut Option<Pos2>) -> ChuotLuoi { hover, nhan, vi_tri, bam_dup }`, `NEN_CHON`, `XANH_NUT`.
- `tab_loc`: `tab_loc(ui, chu, chon, mui) -> Response`, `menu_loc(&Response, &[MucLoc{icon, chu, dang_chon, ngan_truoc}]) -> Option<usize>`, `RONG_MENU_LOC`.
- `thanh_hoi`: `thanh_hoi(ui, nen: Color32, |ui| ...)`, `NEN_HOI_NGHI_TRANG`, `NEN_HOI_NGHI_XOAY`, `NEN_HOI_XAC_NHAN`.

## Kiểm thử

- `cargo test --release -j 4`: 443 passed, 0 failed, 60 ignored (bỏ qua sẵn từ trước). Test chọn / lưới / LRU / render / `PhongTo` chạy từ vị trí mới; test hộp phóng to và snapshot giao diện không đổi kỳ vọng.
- `cargo clippy --release -j 4 --all-targets`: không cảnh báo ở file đã sửa; các cảnh báo còn lại có sẵn ở `boc_tach`, `muc_luc`, `xoa_ghim`, `chung` (không thuộc phạm vi).
- Chưa chạy tay app Tách (không có màn hình trong môi trường này).
