---
phase: 2
title: "Mô hình nhãn BangNhanXg (chép BangTrang của Tách)"
status: completed
priority: P1
dependencies: []
---

# Phase 02 — Mô hình nhãn BangNhanXg

## Overview
Chép `TA/gui/bang_trang.rs` (582 dòng, thuần, không egui) thành mô hình thuần `XG/loi/bang_nhan.rs` cho Xóa ghim: nhãn B / C, cờ Nghi trắng / Nghi xoay, góc xoay riêng, bộ lọc, số đếm cộng dồn, hoàn tác / làm lại riêng từng bộ lọc. Chưa nối vào màn (phase 03).

## Requirements
- Nhãn mặc định = C (Nội dung) cho mọi trang chưa có nhãn tay, kể cả khi chưa phân tích.
- B / C gán được cho bất kỳ trang nào (không cần kết quả phân tích).
- Cờ Nghi tính **giống hệt** `quet::phan_nhom` (`XG/loi/quet.rs:342`): trang B → bỏ, không nghi; nhãn tay bất kỳ → không Nghi trắng; `xac_nhan_xoay` → không Nghi xoay; ngưỡng từ `CauHinhPhanTich` dùng chung.
- Bộ lọc: `TatCa` (không là lưới, chỉ để đếm), `Trang` (nhãn B), `NghiTrang`, `NghiXoay`.
- Hoàn tác / làm lại theo nhóm = bộ lọc (Tách `Nhom::Loc`, `bang_trang.rs:91-103`), tối đa 100 bước (`BUOC_TOI_DA`).
- Không Index / Split / DiemCat / VanBan / đã xoá / sắp theo dung lượng / `tinh_dai`.
- Số đếm theo **file** (`dem_file: Vec<Dem>` theo `vao`) + tổng đã tick cache theo `tick` — mô hình chứa mọi file nhưng tab chỉ đếm file tick; đổi tick chỉ cộng lại `dem_file` (O(số file)), không quét `trang`.
- Bỏ lịch sử: `bo_lich_su()` (Phân tích lại) và `bo_lich_su_file(vao)` (file đổi id sau Ghi đè — số trang đổi vì trang B đã bị bỏ, bước cũ trỏ sai trang).

## Architecture
Dữ liệu (thưa — chỉ trang có gì đó khác mặc định, vì 10k file ≈ 65k trang, phần lớn mặc định):
```rust
pub struct KhoaTrang { pub vao: u32, pub trang: u32 }   // vao = chỉ số file trong ManXoaGhim::ds, trang từ 0
pub struct GoiY { pub nghi_trang: Option<bool /*gợi ý Trắng*/>, pub nghi_xoay: Option<(u16, f32)> } // từ ket_qua + ch
pub struct SuaXg { pub tay: Option<NhanDuyet>, pub xac_nhan_xoay: bool, pub goc: Option<u16> /*xoay riêng MotTrang*/ }
pub struct TrangXg { pub goi_y: GoiY, pub sua: SuaXg }
pub enum LocXg { TatCa, Trang, NghiTrang, NghiXoay }
pub struct BangNhanXg { trang: BTreeMap<KhoaTrang, TrangXg>, da_quet: BTreeSet<u32>, dem_file: Vec<Dem>, dem_tick: (Vec<bool>, Dem), lich_su: [LichSu; 4], pub phien_ban: u64, sua_tu: BTreeMap<u32 /*vao*/, u64 /*phien_ban lần sửa cuối*/> }
```
- `TrangXg::nhan()` = `sua.tay.unwrap_or(NoiDung)`; `nghi_trang()` = `goi_y.nghi_trang.is_some() && sua.tay.is_none()`; `nghi_xoay()` = `goi_y.nghi_xoay` khi `nhan() == NoiDung && !xac_nhan_xoay`; `da_chinh()` = `sua.goc.is_some()`.
- Dựng: `BangNhanXg::tu_du_lieu(files: &[(u32 vao, bool da_quet, &[TrangCache], &DuyetFile, &[ThaoTac] rieng)], ch)` — gợi ý chỉ cho file `da_quet`; nhãn từ `DuyetFile`; `goc` từ thao tác xoay `ApTrang::MotTrang(t)` riêng.
- `sua(nhom, mo_ta, ds, f) -> Vec<(KhoaTrang, SuaXg cũ, SuaXg mới)>` chép từ `bang_trang.rs:286-308` (bước chỉ chứa trang đổi; trả danh sách đổi để lớp trên ghi kho). Bỏ trang về mặc định khỏi map khi cả gợi ý trống.
- API chép + rút gọn: `gan`, `xoay(them)`, `xoay_de_xuat`, `ve_chieu_goc`, `xac_nhan_xoay`, `duyet_nghi_trang`, `viec_enter_xoay` (`EnterXoay`), `thuoc_loc`, `thu_tu(loc, chi_vao: &[bool] tick)`, `dem(loc)`, `hoan_tac(nhom)`, `lam_lai(nhom)`, `trang_b(vao) -> Vec<u32>`, `duyet_file(vao, luc) -> DuyetFile`, `co_sua_tay(vao_tick)`.
- Khác Tách có chủ ý: C ở Nghi trắng = `tay = NoiDung` (Xóa ghim không có cờ `GIU_NOI_DUNG`; khớp `NhanDuyet::NoiDung` đang lưu). Ghi rõ trong doc comment.
- Lớp chuyển: `duyet_file(vao)` ↔ `DuyetFile` (`XG/loi/kho.rs:660`); `goc` ↔ `quet::xoay_thu` / `bo_xoay_rieng` (`quet.rs:420-441`). Mô hình không chạm kho — thuần, test nhanh.

## Related Code Files
- Create: `XG/loi/bang_nhan.rs` (mô hình + `#[cfg(test)] mod tests`).
- Modify: `XG/loi.rs` (thêm `pub mod bang_nhan;`).
- Read (chép): `TA/gui/bang_trang.rs`, `XG/loi/quet.rs:300-470`, `XG/loi/kho.rs:636-700`.

## Implementation Steps
1. Viết test (mục dưới) với API rỗng `todo!()` → đỏ.
2. Chép `Sua/TrangMeta/Loc/Nhom/Dem/Buoc/LichSu/KetQuaDao/EnterXoay` + `sua/dao/hoan_tac/lam_lai/gan/xoay/xoay_de_xuat/ve_chieu_goc/xac_nhan_xoay/duyet_nghi_trang/viec_enter_xoay/thuoc_loc/thu_tu`; đổi khoá `u32` chỉ số bảng → `KhoaTrang`, bỏ nhánh I / S / xoá.
3. Viết `tu_du_lieu` dùng lại `chi_so_trang::phan_loai` + `huong_trang::ket_luan` như `phan_nhom`. Cập nhật `sua_tu[vao] = phien_ban` trong `sua` (lớp trên dùng để gộp kết quả đọc nền về muộn **theo file**).
4. Viết `duyet_file`, `trang_b`, `co_sua_tay`.
5. `cargo test xoa_ghim::loi::bang_nhan` xanh; clippy sạch.

## Tests First
(tất cả trong `XG/loi/bang_nhan.rs`, đỏ trước khi viết thân)
- `trang_chua_nhan_mac_dinh_noi_dung_ke_ca_chua_phan_tich`
- `gan_b_cho_trang_bat_ky_chua_phan_tich_vao_loc_trang_va_trang_b`
- `goi_y_khop_phan_nhom_tren_to_hop_ngau_nhien` — sinh ngẫu nhiên (seed cố định; dùng LCG nhỏ trong test, crate không có `rand` — chỉ `rand_core` dev-dep) ket_qua + DuyetFile + ch, gồm cả file **chưa quét** (ket_qua rỗng) có nhãn B: `trang_b` phải trả trang B dù `phan_nhom` trả `bo` rỗng (`quet.rs:344` lặp theo `ket_qua`, file rỗng không lặp) — xuất dùng `lo::trang_bo` đọc DUYET_FILE trực tiếp (`lo.rs:99-101`) nên mô hình phải khớp `trang_bo`, không khớp `phan_nhom.bo`; so `thu_tu(NghiTrang/NghiXoay)` và `trang_b` với `quet::phan_nhom` (nghi_trang, nghi_xoay, bo).
- `nhan_tay_bo_co_nghi_trang_b_bo_co_nghi_xoay` (như `TrangMeta::nghi_xoay` Tách: B ẩn Nghi xoay; về C hiện lại).
- `enter_xoay_lan_dau_xoay_de_xuat_lan_hai_xac_nhan`
- `hoan_tac_rieng_tung_bo_loc_va_lam_lai` — sửa ở NghiTrang rồi Trang; hoàn tác Trang không đụng bước NghiTrang; bỏ qua trang đã bị sửa tiếp ở nhóm khác (`KetQuaDao::bo_qua`).
- `dem_cong_don_khop_dem_lai_tu_dau` sau chuỗi thao tác ngẫu nhiên.
- `duyet_file_khu_hoi_ma_hoa_giai_ma` — `duyet_file(vao)` → `DuyetFile::ma_hoa/giai_ma` → dựng lại bảng → cùng nhãn / xác nhận.
- `co_sua_tay_chi_tinh_file_tick_da_quet` — file tick chưa quét có B không tính (khớp "chưa quét lần nào: giữ nhãn tay").
- `dem_theo_tick_khong_tinh_file_bo_tick_va_doi_tick_khong_quet_lai`.
- `bo_lich_su_file_sau_ghi_de_hoan_tac_khong_dung_trang_cu`.

## Success Criteria
- [x] Mọi test trên xanh; `bang_nhan.rs` không import egui / kho (chỉ dùng kiểu `DuyetFile` / `NhanDuyet`); không file `TA/` nào đổi (`git diff --stat -- dema4_rs/src/chuc_nang/tach_van_ban` rỗng).

## Risk Assessment
| Rủi ro | K × A | Giảm thiểu |
|---|---|---|
| Lệch ngữ nghĩa với `phan_nhom` → số Nghi chặn Thực hiện sai | Trung × Cao | Test thuộc tính so với `phan_nhom`; phase 03 cho `nhom_da_doc` đọc từ mô hình |
| Khoá thưa làm `thu_tu` chậm khi nhiều trang nghi | Thấp × Thấp | BTreeMap đã theo thứ tự; chỉ lặp trang có mục |
| Hai bản code (Tách / Xóa ghim) lệch dần | Cao × Thấp | Chấp nhận theo quyết định B; doc comment ghi nguồn chép |

Rollback: file mới độc lập → xoá file + dòng `mod`.

## Ghi chú hoàn thành / lệch so với thiết kế
- Test nằm cùng file (`mod tests` trong `bang_nhan.rs`), thêm: `buoc_hoan_tac_toi_da_100`, `goc_xoay_rieng_doc_tu_thao_tac_mot_trang`, `sua_tu_ghi_phien_ban_cua_file_vua_sua_va_nap_file_giu_lich_su`.
- Đầu vào: struct `DuLieuFile {vao, da_quet, ket_qua, duyet, thao_tac}` thay tuple; `nap_file(&DuLieuFile, ch)` thay lại dữ liệu 1 file (đổi ngưỡng / đọc nền về) mà không đụng lịch sử.
- Hàm sửa trả `Vec<Doi>` = `(KhoaTrang, SuaXg trước, SuaXg sau)` để lớp trên ghi kho; `KetQuaDao` thêm `doi` (hoàn tác / làm lại cũng trả trang đã đổi thực sự). `sua` / `gan` / ... nhận thêm `chon` như Tách.
- `LocXg` có 4 nhóm lịch sử (TatCa dùng cho B/C ở màn chính). `dem(TatCa)` = 0: tổng trang không nằm trong bảng thưa. `thu_tu(TatCa)` rỗng.
- Không giữ cache tổng tick: `dem_tick(tick)` cộng lại `dem_file` (O(số file)), đủ nhanh.
- `co_sua_tay(tick: &[bool])` tính nhãn B/C hoặc xác nhận xoay ở file tick đã quét; không tính góc xoay riêng (phân tích lại giữ xoay làm bằng thanh công cụ).
- `loi.rs`: `#[allow(dead_code)]` trên `pub mod bang_nhan` tới khi màn nối mô hình (phase 03 bỏ dòng này).
- Mới đủ cho phase 03: `sua_tu(vao)` (so với `phien_ban` lúc bắt đầu đọc nền), `duyet_file(vao, luc)`, `trang_b(vao)`, `goc` qua `trang(k).sua.goc` (ghi xuống `quet::xoay_thu` / `bo_xoay_rieng` do lớp trên).
- Test thuộc tính chạy 200 tổ hợp ngẫu nhiên (LCG seed cố định) so với `quet::phan_nhom`.
- Không viết bước "đỏ" riêng bằng `todo!()`; viết test cùng thân hàm rồi sửa 1 test sai kỳ vọng (chỉ số hướng = góc / 90).
