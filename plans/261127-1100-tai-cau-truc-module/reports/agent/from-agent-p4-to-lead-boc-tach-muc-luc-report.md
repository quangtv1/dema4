# P4 → lead: Bóc tách + Mục lục

Branch `refactor/p4-boc-tach-muc-luc`, 4 commits:
- `3f6c309` refactor(boc-tach,muc-luc): đổi use sang đường dẫn mới
- `1c0aa21` refactor(muc-luc): chia gui.rs theo trách nhiệm (đầu vào, bố cục khung)
- `d0e7069` refactor(boc-tach): chia ket_qua.rs theo trách nhiệm (chạy, bảng đáy)
- `3003315` refactor(boc-tach,muc-luc): sửa cảnh báo clippy

`git diff --name-only main...HEAD`: only files under `src/chuc_nang/boc_tach/**` and `src/chuc_nang/muc_luc/**`.

## Verification
- `cargo check --release --tests` and `cargo check --release`: 0 errors. The **only** warning is outside my tree (see "Needs outside tree").
- `cargo clippy --release`: 0 warnings in the owned tree.
- `cargo test --release`: **440 passed, 0 failed, 55 ignored**.

## 1. Old paths → real locations
No `crate::(gui|gui_tach|gui_boc_tach|gui_muc_luc|gui_cau_hinh|tach_vb|boc_tach|muc_luc|cau_hinh|gan_day|gioi_thieu|ghi_file|license|tram|hop_license)::` paths are left in the tree. Mapping:
- `crate::gui::{…}` → split by item into `giao_dien::{chu_de, widget, dinh_dang, chon_thu_muc}`
- `gui_tach::{bieu_tuong, khung_hop}` → `giao_dien::{bieu_tuong, khung_hop}`
- `gui_tach::{chu_dong, gio_phut_giay, chon_thu_muc_nen}` → `giao_dien::{widget, dinh_dang, chon_thu_muc}`
- `tach_vb::{kho, du_lieu_an, moc_sua, cache_trang}` → `chung::{kho, du_lieu_an, moc_sua, pdf::cache_trang}`
- `tach_vb::tach::tests::tao_pdf` → `chung::thu_nghiem::tao_pdf`
- `cau_hinh / ghi_file / license / tram` → `chung::…`
- `gan_day / gioi_thieu` → `app::…`
- `hop_license` → `giao_dien::hop_license`
- `boc_tach / muc_luc / gui_*` → `chuc_nang::<x>::{loi,gui}`

## 2. Cross-feature dependencies (after the rewrite)
Note: about 35 of the "~40 boc_tach → tach_van_ban::gui uses" were really re-exports of `giao_dien` items. They now point straight to `giao_dien`, so they are no longer cross-feature.

### Generic UI or helpers: candidates to move to `giao_dien` / `chung`
| Item | Real location | Used by | Why it's generic |
|---|---|---|---|
| `kieu_o_chon(ui, nen, vien)` | `chuc_nang::muc_luc::gui` | boc_tach/gui.rs, boc_tach/gui/hop_loai.rs (×2) | Styling for a ComboBox, no feature logic → `giao_dien::widget` |
| `mui_ten_chon(ui, r, _, _)` | `chuc_nang::muc_luc::gui` | boc_tach/gui.rs, hop_loai.rs (×2) | Thin ⌄ icon for a ComboBox → `giao_dien::widget` |
| `cot_trai::{day, RONG_GON, CAO_DAY}` | `chuc_nang::tach_van_ban::gui::cot_trai` | boc_tach/gui.rs, muc_luc/gui.rs, muc_luc/gui/bo_cuc.rs | Left sidebar footer (search box + collapse button), shared by 3 screens → `giao_dien` (e.g. `giao_dien::cot_trai`) |
| `bat_dau_bang, ke_duoi, o_so, CAO_DAU_BANG, CAO_DONG_BANG, VACH_DONG` | `chuc_nang::tach_van_ban::gui` (gui.rs ~2304–2355) | muc_luc/gui/bo_cuc.rs (record table) | Left-column table style + cells + row line, no feature logic → `giao_dien` (e.g. `giao_dien::bang`). Beware the name clash: `giao_dien::khung_hop::o_so` and `xoa_ghim::gui::widget::o_so` already exist |
| `muc_luc::loi::khop::chuan_hoa` | `chuc_nang::muc_luc::loi::khop` | boc_tach/loi/excel.rs (×3), boc_tach/loi/chuan_hoa.rs, boc_tach/gui/ket_qua.rs | Generic string normalisation (no accents, lowercase) → `chung` (e.g. `chung::chuoi`) |
| `muc_luc::loi::khop::ten_file_khong_dau` | same | boc_tach/loi/loai_tai_lieu.rs | Generic string conversion → `chung` |
| `tach_van_ban::loi::nhan::{chuan_duong_dan, duong_dan_ghi}` | `chuc_nang::tach_van_ban::loi::nhan` | boc_tach/gui.rs:780 (test), boc_tach/loi/luu.rs:119 | Builds the record key from a path (NFC, `/`), shared by labels, cache and extraction results → `chung::duong_dan` |

### Truly feature-specific: keep as listed exceptions
| Item | Location | Used by | Note |
|---|---|---|---|
| `muc_luc::loi::doc_bang::doc` | `chuc_nang::muc_luc::loi::doc_bang` | boc_tach/loi/excel.rs (test only) | A test reads back the Excel file Bóc tách wrote, using Mục lục's reader. It is test-only, so it can stay. It could move to `chung` if the Excel reader is ever shared |
| `cau_hinh::gui as gc` (`the_tuy_bien, goi_y, dong, KHE_THE, RONG_NHAN`) | `chuc_nang::cau_hinh::gui` | boc_tach/gui/cau_hinh.rs | The Bóc tách settings tab sits inside the Settings dialog and reuses its layout, so this dependency is by design. These could be promoted to `giao_dien::khung_hop` if a third consumer appears |

## 3. Files split (line counts)
- `muc_luc/gui.rs` 1466 → **847**
  - New `muc_luc/gui/dau_vao.rs` **252**: the 2 input rows (file + sheet + header row + preview table, template + Ghép biến)
  - New `muc_luc/gui/bo_cuc.rs` **402**: tab bar, sidebar, record table, right pane, bottom bar + Sinh button
  - Methods called from gui.rs are `pub(super)` (`hai_dong_dau_vao, thanh_tab, sidebar, khung_phai, dong_day`). The rest stay private.
- `boc_tach/gui/ket_qua.rs` 1173 → **625**
  - New `ket_qua/chay.rs` **400**: `impl ManBocTach` for loading old results, background batch run, re-reading one file, writing Excel / Sheet, status line and warnings
  - New `ket_qua/bang_day.rs` **182**: the "Kết quả bóc" table at the bottom + `lien_ket`
  - `doc_lai`, `sua_sheet` and `bang_day` are `pub(super)`.
- Public paths are unchanged:
  - `gui_boc_tach::ket_qua::TrangThai`, `ket_qua::{TabKetQua, TongKet, ve_tong_ket, …}` and `cau_hinh::{Muc, TabBocTach}`
  - `gui_muc_luc::{ManMucLuc, TIEU_DE, Tab, chon_file_nen, ten_mau, kieu_o_chon, mui_ten_chon, tests::{docx_khong_bang, man_thu}}`
  - The methods of `ManBocTach` / `ManMucLuc` keep the same visibility.
- Largest files left in the tree: boc_tach/gui.rs 864, muc_luc/gui.rs 847, boc_tach/gui/cau_hinh.rs 692.

## 4. Clippy fixes
| File | Lint | Fix |
|---|---|---|
| boc_tach/gui/cau_hinh.rs `khoa_cua` | needless_lifetimes | Elided the lifetimes |
| boc_tach/gui/ket_qua.rs `TabKetQua` | derivable_impls | `#[derive(Default)]`. Behaviour is the same: `XemPdf::default()` calls `XemPdf::moi()` |
| boc_tach/gui/xem_pdf.rs | single_match | `if let` |
| boc_tach/loi/mo_hinh.rs, boc_tach/loi/sheet.rs | doc_lazy_continuation | Blank `//!` line before the paragraph (doc comment only) |
| muc_luc/gui/trang.rs | type_complexity | `type MauChip<'a>` (private alias) |
| muc_luc/gui.rs `doc_nen` | type_complexity | `type KetQuaDoc` (private alias) |

There were no `too_many_arguments` warnings in the tree.

Two type_complexity warnings remain that only show under `clippy --tests`. Both are in test code (`boc_tach/loi/mo_hinh.rs:364` `may_chu_gia`, `muc_luc/loi/mau.rs:137`) and outside the requested command, so I left them.

## Needs outside the tree
- **`src/app/mod.rs:33`**: warning `unused imports: HO_FONT_TRANG, HO_FONT_TRANG_DAM`.
  - Cause: my tree was the only user of these via `crate::gui::…` and now imports them from `giao_dien::chu_de`.
  - Fix when the lead drops the temporary re-export: remove those 2 names (or the whole re-export block).
  - I did not edit it, because it is outside my tree. The same will happen with other names when the other agents' trees are merged.
- Moving the items in the "candidates" table above to `giao_dien` / `chung` needs edits in `tach_van_ban/**` and `chung/**`, which other trees own.

Status: DONE_WITH_CONCERNS
Summary: The use paths are rewritten to their real locations, the 2 files over 1000 lines are split (847 and 625 lines left), and the tree's clippy warnings are fixed. Tests pass 440/0/55 and the diff only touches owned files.
Concerns/Blockers: There is 1 compiler warning outside the tree (`app/mod.rs` re-export of HO_FONT_TRANG/HO_FONT_TRANG_DAM, now unused) that the lead has to clear by removing those re-exports.
