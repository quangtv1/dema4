# Agent C → lead: rút lõi dùng chung (phase 3)

Nhánh `refactor/loi-chung`, 2 commit:
- `fa7702f` chuyển nguyên file: cat_pdf→chung/pdf/cat.rs, anh→chung/pdf/anh.rs, cache_trang→chung/pdf/cache_trang.rs, du_lieu_an→chung/du_lieu_an.rs, moc_sua→chung/moc_sua.rs
- `4200d76` kho (nguyên file) → chung/kho.rs; render_rgb → chung/pdf/render.rs; duyet_pdf_theo_cay + so_ten_tu_nhien (+ test của chúng) → chung/duyet_thu_muc.rs; nam_trong + thu_muc_ra_hau_to → chung/duong_dan.rs; tao_pdf → chung/thu_nghiem.rs (`#[cfg(test)]`)

Kiểm: `cargo check --release` và `--tests` 0 lỗi, 0 cảnh báo; test đầy đủ 439 passed / 0 failed / 55 ignored; `grep -rln egui src/chung` rỗng; `git diff --name-only main...HEAD` chỉ chạm file được giao. Thân hàm, hằng số, tên file lưu, serde không đổi (chỉ sửa `use`/`super::`/đường dẫn).

## Re-export tạm để lại (gỡ ở phase 5)
- `chuc_nang/tach_van_ban/loi.rs`: `pub(crate) use crate::chung::pdf::anh;` · `…::pdf::cache_trang;` · `…::pdf::cat as cat_pdf;` · `…::du_lieu_an;` · `…::moc_sua;` · `…::kho;`
- `loi/phan_tich.rs`: `pub(crate) use crate::chung::pdf::render::render_rgb;`
- `loi/phien.rs`: `pub(crate) use crate::chung::duyet_thu_muc::{duyet_pdf_theo_cay, so_ten_tu_nhien};`
- `loi/tach.rs`: `pub(crate) use crate::chung::duong_dan::{nam_trong, thu_muc_ra_hau_to};`; trong `mod tests`: `pub(crate) use crate::chung::thu_nghiem::tao_pdf;` (xoa_ghim… vẫn gọi `tach_vb::tach::tests::tao_pdf`)

## Quyết định kho: chuyển NGUYÊN file
`Kho` không tách được sạch: chính struct/định dạng file mang loại bản ghi riêng của Tách (`PHAN_TICH`, `TACH`, `BanTach`, `TrangCache` qua `phan_tich`/`ghi_phan_tich`, `lam_lai`, `chu_ky_tach`), `nap`/`nen`/`don` xử lý chung mọi loại trong cùng 1 hàm. Tách ra phải sửa thân hàm → theo luật “ranh giới mơ hồ → chuyển nguyên”.

## Thay đổi tầm nhìn / thuộc tính
- Không nâng tầm nhìn item nào (đều `pub` sẵn; `tao_pdf` vốn `pub(crate)`).
- Thêm `#[allow(dead_code)]` trên khai báo `mod kho`, `mod moc_sua` (chung.rs), `mod cache_trang`, `mod cat` (chung/pdf.rs): trước đây chúng nằm dưới `#[allow(dead_code)]` cấp module của `tach_van_ban::loi`; bỏ allow sẽ hiện cảnh báo dead code có sẵn (vd `cat_bang_xoa`, `cache_trang::ghi/xoa_het`, `moc_sua::ghi/chu_ky_tu_nhan`, `Kho::dau_file/chi_doc`). Phase 5 dọn.
- Trong file đã chuyển, đổi `crate::ghi_file`/`crate::cau_hinh`/`crate::dem_pdf`/`crate::tach_vb::tach::tests::tao_pdf` sang đường dẫn mới `crate::chung::…` (cùng item). `chung/phien_lam_viec/tests.rs` đổi import `tao_pdf` sang `crate::chung::thu_nghiem`.

## Phụ thuộc ngược còn lại (chung → tach_van_ban), cần quyết ở đợt sau
- `chung/pdf/cache_trang.rs` dùng `tach_van_ban::loi::{chi_so_trang::ChiSoTrang, doc_ma::MaDoc, dung_luong::ThongTinTrang, huong_trang::PhanBoHuong, phan_tich::KetQuaTrang}` (định dạng cache là kết quả phân tích của Tách).
- `chung/kho.rs` dùng `tach_van_ban::loi::nhan::{Nhan, Xoay, nfc}`; test của nó gọi `crate::tach_vb::phien::phan_tich_thu_muc`.
- `chung/du_lieu_an.rs`, `chung/duong_dan.rs`, `chung/kho.rs` dùng `nhan::nfc`; `chung/moc_sua.rs` dùng `nhan::{chuan_duong_dan, BangNhan}`.
- `chung/phien_lam_viec.rs` (có sẵn từ trước) dùng `tach_vb::{cache_trang, nhan, kho…}`.
Gợi ý: đưa `nhan::nfc`/`chuan_duong_dan` xuống `chung/duong_dan.rs`; các kiểu kết quả phân tích (hoặc cả cache_trang + phần Tách của kho) cần quyết thiết kế — không làm ở đây vì sửa nhiều file ngoài quyền.

## Cần sửa ngoài quyền sở hữu
Không có (mọi đường dẫn cũ vẫn chạy qua re-export).

Status: DONE_WITH_CONCERNS
Summary: Đã chuyển các file và hàm lẻ dùng chung sang `chung/` (kho chuyển nguyên file), để lại re-export ở chỗ cũ; check sạch, 439/0/55.
Concerns/Blockers: `chung/` vẫn phụ thuộc ngược vào `tach_van_ban::loi` (nhan, kiểu kết quả phân tích) — xem mục trên.
