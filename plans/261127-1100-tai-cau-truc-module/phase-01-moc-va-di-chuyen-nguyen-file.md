---
phase: 1
title: "Mốc so sánh và di chuyển nguyên file"
status: completed
priority: P1
effort: "40m"
dependencies: []
---

# Phase 1 (Đợt 0, lead): Mốc so sánh và di chuyển nguyên file

## Overview
Lead làm tuần tự trên `main`. Ghi mốc, rồi chuyển **nguyên file/thư mục** sang cây đích, thêm bí danh gốc crate để không phải sửa `use` nào. Kết quả: cây đích đã có hình, code biên dịch y nguyên → nền cho các agent làm song song.

## Requirements
- Không sửa thân hàm, không sửa `use` trong file (trừ `mod`, `include_*`).
- Dữ liệu lưu không đổi: phải xác nhận không có khoá phụ thuộc đường dẫn module.

## Implementation Steps
1. **Mốc**: `git status` sạch; ghi commit gốc. `$S/chay_test.sh test --release` → số pass/ignored; `$S/chay_test.sh clippy --release` → 34 cảnh báo; 10 file lớn nhất. Ghi vào `reports/moc-truoc-tai-cau-truc-report.md`.
2. **Kiểm khoá lưu trữ**: grep `module_path!`, `type_name`, `file!()`, `#[serde(tag` — kỳ vọng không chứa tên module.
3. **Chuyển nguyên file** (1 script `git mv`, chạy 1 lần):

   | Cũ | Mới |
   |---|---|
   | `tach_vb.rs`, `tach_vb/` | `chuc_nang/tach_van_ban/loi.rs`, `loi/` |
   | `gui_tach.rs`, `gui_tach/` | `chuc_nang/tach_van_ban/gui.rs`, `gui/` |
   | `xoa_ghim.rs`, `xoa_ghim/` | `chuc_nang/xoa_ghim/loi.rs`, `loi/` |
   | `gui_xoa_ghim.rs`, `gui_xoa_ghim/` | `chuc_nang/xoa_ghim/gui.rs`, `gui/` |
   | `boc_tach.rs`, `boc_tach/` | `chuc_nang/boc_tach/loi.rs`, `loi/` |
   | `gui_boc_tach.rs`, `gui_boc_tach/` | `chuc_nang/boc_tach/gui.rs`, `gui/` |
   | `muc_luc.rs`, `muc_luc/` | `chuc_nang/muc_luc/loi.rs`, `loi/` |
   | `gui_muc_luc.rs`, `gui_muc_luc/` | `chuc_nang/muc_luc/gui.rs`, `gui/` |
   | `gui_cau_hinh.rs`, `gui_cau_hinh/` | `chuc_nang/cau_hinh/gui.rs`, `gui/` |
   | `gui_phien.rs` | `chuc_nang/cau_hinh/gui/phien.rs` |
   | `gui.rs` | `app/mod.rs` (agent G/P1 chia sau) |
   | `trang_chu.rs`, `gioi_thieu.rs`, `tro_giup.rs`, `gan_day.rs`, `logo_chuc_nang.rs` | `app/` |
   | `dem_pdf.rs` | `chung/pdf/dem.rs` |
   | `cau_hinh.rs`, `ghi_file.rs`, `license.rs`, `tram.rs`, `telegram.rs`, `phien_lam_viec.rs` + `phien_lam_viec/` | `chung/` |
   | `hop_license.rs`, `logo_sao_mai.rs` | `giao_dien/` |

   `gui_tach/{hop_cau_hinh,thanh_nguong,thuoc_kho,bieu_tuong,khung_hop}.rs` **chưa chuyển** ở đây (được `gui_tach` khai báo con, agent G xử lý).
4. Tạo file khai báo: `chuc_nang.rs`, `chuc_nang/<ten>.rs` (`pub(crate) mod loi; pub(crate) mod gui;`), `chung.rs`, `chung/pdf.rs`, `giao_dien.rs`, cùng **stub rỗng** đã khai báo mod cho file đích của đợt 1: `giao_dien/{chu_de,widget,dinh_dang,chon_thu_muc}.rs`, `chung/{kho,duyet_thu_muc,duong_dan}.rs`, `chung/pdf/{cat,anh,cache_trang,render}.rs` → agent G, C chỉ việc điền, không phải sửa `giao_dien.rs`/`chung.rs`.
5. **Bí danh gốc crate** trong `main.rs` (đánh dấu khối `// Bí danh tạm trong lúc tái cấu trúc — gỡ ở cuối`):
   `pub(crate) use chuc_nang::tach_van_ban::loi as tach_vb;` `… ::gui as gui_tach;` tương tự cho xoa_ghim, gui_xoa_ghim, boc_tach, gui_boc_tach, muc_luc, gui_muc_luc, gui_cau_hinh, gui_phien; `app as gui`; `app::{trang_chu, gioi_thieu, tro_giup, gan_day, logo_chuc_nang}`; `chung::pdf::dem as dem_pdf`; `chung::{cau_hinh, ghi_file, license, tram, telegram, phien_lam_viec}`; `giao_dien::{hop_license, logo_sao_mai}`.
   Giữ nguyên `#[allow(dead_code)]` hiện có (gắn lên `mod chuc_nang`… tương ứng) — gỡ ở đợt 3.
6. **include_*** → `concat!(env!("CARGO_MANIFEST_DIR"), "/assets/…")` cho: logo_sao_mai (2 png), icon.png (`/../icon.png`), tram (pem), muc_luc/mau (4 docx), boc_tach cau_hinh (`/apps-script-mau/boc_tach.gs`), huong_trang (onnx). `mau_dau_vao_huong.f32` nằm cạnh nguồn → đã đi cùng thư mục, giữ tương đối.
7. `$S/chay_test.sh check` → test đủ → build release + mở app qua 7 màn.
8. Commit `refactor: chuyển file về cây chuc_nang / chung / giao_dien / app (giữ bí danh đường dẫn cũ)`. Kiểm `git diff -M --stat HEAD~1` toàn rename.
9. Chuẩn bị đợt 1: `cp -cR $S/target` sẵn cho worktree; ghi `docs/code-standards.md` (quy tắc đặt tên + phụ thuộc từ plan.md).

## Success Criteria
- [ ] Cây thư mục mới tồn tại; `src/` gốc chỉ còn `main.rs`, `app/`, `chung*`, `giao_dien*`, `chuc_nang*`.
- [ ] Số test pass = mốc; app chạy như cũ.
- [ ] Mọi thay đổi ngoài rename chỉ ở `main.rs`, file khai báo mod, stub rỗng, dòng `include_*`.

## Risk Assessment
- Bí danh `use … as gui` có thể trùng tên với mod con → nếu `cargo check` báo ambiguous, đổi bí danh tạm tên khác và sed đường dẫn chỗ đó.
- `pub(super)` nay khác “cha” do đổi độ sâu: `chuc_nang/xoa_ghim/gui.rs` có cha là `chuc_nang::xoa_ghim` thay vì gốc crate → chỗ nào lỗi nâng lên `pub(crate)`.
