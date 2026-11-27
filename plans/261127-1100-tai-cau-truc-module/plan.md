---
title: "Tái cấu trúc module theo chức năng (song song nhiều agent)"
description: "Gom code dema4_rs theo chức năng (loi + gui), rút giao diện và lõi dùng chung, chia nhỏ file lớn — chạy song song nhiều agent theo quyền sở hữu file, không đổi hành vi"
status: completed
priority: P2
branch: "main"
tags: [refactor, cau-truc, song-song]
blockedBy: []
blocks: []
created: "2026-11-27T04:00:29.969Z"
createdBy: "ck:plan"
source: skill
---

# Tái cấu trúc module theo chức năng — song song nhiều agent

## Overview

`dema4_rs/src` (~47k dòng, 120 file) chia theo lớp (`xoa_ghim/` ↔ `gui_xoa_ghim/`…). Đo ngày 27/11/2026:
`gui_tach` là thư viện UI ngầm (`hop_cau_hinh` 34 lần, `chu_dong`/`bieu_tuong` 23, `khung_hop` 18 ở module khác);
`tach_vb` là lõi PDF ngầm (`xoa_ghim` gọi 32 lần); `gui.rs` 3705 dòng, `gui_tach.rs` 3215 dòng; hai bộ màu song song;
`#[allow(dead_code)]` cấp module che code thừa.

Mục tiêu: cấu trúc theo chức năng, phụ thuộc 1 chiều, **không đổi hành vi, không đổi định dạng dữ liệu lưu**.
Quyết định của user: đổi `tach_vb` → `tach_van_ban`; 3 plan dở (muc-luc-ho-so, boc-tach-du-lieu, code-man-xoa-ghim-theo-prototype) đã đánh dấu completed, không cập nhật.

## Cấu trúc đích

```
src/
├── main.rs                 khai báo mod + gọi app::chay / dong_lenh::chay
├── dong_lenh.rs            CLI rút từ main.rs
├── app/                    vỏ ứng dụng: mod.rs (UngDungChinh, Man, chay) · dai_tieu_de · wgpu · viec_nen
│                           · trang_chu · gioi_thieu · tro_giup · gan_day · logo_chuc_nang
├── chung/                  lõi dùng chung, KHÔNG dùng egui
│   ├── pdf/                dem (dem_pdf) · cat (cat_pdf) · anh · cache_trang · render
│   ├── kho.rs  du_lieu_an.rs  moc_sua.rs  duyet_thu_muc.rs  duong_dan.rs
│   ├── phien_lam_viec/     cau_hinh.rs  ghi_file.rs  license.rs  tram.rs  telegram.rs
├── giao_dien/              UI dùng chung (≥2 chức năng dùng)
│   ├── chu_de.rs  widget.rs  dinh_dang.rs  chon_thu_muc.rs
│   ├── bieu_tuong.rs  khung_hop.rs  hop_license.rs  logo_sao_mai.rs
└── chuc_nang/
    ├── dem_a4/gui/         màn Đếm A4 (phần UngDung của gui.rs)
    ├── tach_van_ban/{loi/, gui/}
    ├── xoa_ghim/{loi/, gui/}
    ├── boc_tach/{loi/, gui/}
    ├── muc_luc/{loi/, gui/}
    └── cau_hinh/           màn Cấu hình (gui_cau_hinh + gui_tach/{hop_cau_hinh,thanh_nguong,thuoc_kho}) + gui_phien
```

Quy tắc phụ thuộc: `app → chuc_nang/* → giao_dien → chung`. Chức năng không `use` chức năng khác (ngoại lệ: `chuc_nang/cau_hinh` đọc kiểu cấu hình từng chức năng). `chung/` và `*/loi` không import `eframe`/`egui`.

Đặt tên: tiếng Việt không dấu, snake_case; bỏ tiền tố `gui_`; tiền tố UI `hop_` `thanh_` `khung_` `nut_` `the_` `bang_`; kiểu module 2018 (`ten.rs` + `ten/`); test lớn ở `tests.rs`; file > ~800 dòng thì chia theo trách nhiệm.

## Chiến lược song song

Refactor di chuyển file vốn xung đột (mọi file đều sửa `use`). Giải pháp: **bí danh tạm + quyền sở hữu file tách rời**.

1. **Đợt 0 (lead, tuần tự)**: chuyển nguyên file/thư mục sang cây đích bằng 1 script `git mv`, thêm **bí danh ở gốc crate**
   (`pub(crate) use chuc_nang::xoa_ghim::loi as xoa_ghim;` …) để mọi đường dẫn cũ `crate::xoa_ghim::…` vẫn biên dịch. Code không đổi một dòng nào ngoài khai báo `mod` và `include_*`.
2. **Đợt 1 (2 agent song song)**: rút phần dùng chung khỏi file lớn — mỗi agent sở hữu tập file riêng, để lại `pub(crate) use` tại chỗ cũ.
3. **Đợt 2 (5 agent song song)**: mỗi agent sở hữu 1 cây chức năng: đổi `use` sang đường dẫn mới, chia file lớn, sửa clippy trong cây của mình.
4. **Đợt 3 (lead, tuần tự)**: gỡ bí danh/re-export, bỏ `allow(dead_code)` cấp module, test đủ, tài liệu.

```
Đợt 0 ──► Đợt 1 [G ‖ C] ──► gộp ──► Đợt 2 [P1 ‖ P2 ‖ P3 ‖ P4 ‖ P5] ──► gộp ──► Đợt 3
 40'          ~45'          10'               ~60–90'                  20'       30'
```

Tổng thời gian chờ ~3,5 giờ (so với ~5 giờ tuần tự). Tốn token gấp ~3 lần làm tuần tự.

## Phases

| Phase | Đợt | Ai | Name | Status |
|-------|-----|----|------|--------|
| 1 | 0 | lead | [Mốc so sánh và di chuyển nguyên file](./phase-01-moc-va-di-chuyen-nguyen-file.md) | Completed |
| 2 | 1 | agent G | [Rút giao diện dùng chung](./phase-02-rut-giao-dien-dung-chung.md) | Completed |
| 3 | 1 | agent C | [Rút lõi dùng chung](./phase-03-rut-loi-dung-chung.md) | Completed |
| 4 | 2 | agent P1–P5 | [Hoàn thiện từng chức năng](./phase-04-hoan-thien-tung-chuc-nang.md) | Completed |
| 5 | 3 | lead | [Gỡ bí danh, dọn dẹp, tài liệu](./phase-05-go-bi-danh-don-dep-tai-lieu.md) | Completed |

Phase 2 ‖ 3 chạy song song; phase 4 chờ cả hai gộp xong.

## Môi trường làm việc song song (bắt buộc)

- **Worktree ngoài Google Drive, đường dẫn không dấu cách** (mupdf-sys không build được khi có dấu cách; Drive sẽ đồng bộ thư mục build hàng GB):
  `W=$S/wt/<ten>` với `$S` = scratchpad của phiên; `git worktree add -b refactor/<ten> $W main`.
- Thư mục build riêng mỗi worktree, nhân bản nhanh từ bản có sẵn (APFS clone): `cp -cR $S/target $W/target`; chạy cargo với `CARGO_TARGET_DIR=$W/target`, `cd $W/dema4_rs`.
- Agent chỉ chạy `cargo check` + `cargo test --release <bộ lọc module của mình>`; **bộ test đầy đủ chỉ lead chạy khi gộp** (10 CPU / 16 GB — 5 bản release song song là giới hạn).
- Agent commit trong nhánh của mình, **không push, không merge, không sửa file ngoài quyền sở hữu**. Cần đổi file người khác → ghi vào báo cáo, lead xử lý.
- Gộp: lead `git merge --no-ff refactor/<ten>` lần lượt vào `main`, chạy check + test đủ sau mỗi lần gộp; xong thì `git worktree remove`.

## Quy trình mỗi commit

`git mv` (giữ lịch sử) → sửa `mod`/`use` → check → test → commit `refactor(<phạm-vi>): …` tiếng Việt, không nhắc AI/plan.

## Acceptance (toàn plan)

- [ ] Cây thư mục khớp “Cấu trúc đích”; gốc `src/` không còn `gui_*`, `tach_vb`; không còn bí danh tạm ở `main.rs`.
- [ ] `grep -rn "crate::chuc_nang::<A>" src/chuc_nang/<B>` rỗng với A≠B (trừ ngoại lệ cau_hinh đã ghi).
- [ ] `grep -rln "egui" src/chung src/chuc_nang/*/loi` rỗng.
- [ ] Số test pass = mốc; clippy không thêm cảnh báo; không file > 1200 dòng (mục tiêu ≤ 800).
- [ ] Dữ liệu làm dở / cấu hình của 2.7.0 mở được (định dạng không đổi).
- [ ] App release mở đủ 7 màn trên macOS. CI Windows kiểm khi user cho push.

## Dependencies

Không chặn plan khác. Không còn plan in-progress nào. 2 plan pending (`261027-1736-tach-van-ban-tu-dong`, `261125-1750-chuc-nang-xoa-ghim`) dùng đường dẫn cũ → phase 5 thêm 1 dòng trỏ bảng đổi đường dẫn.

## Rủi ro chính

| Rủi ro | Giảm thiểu |
|---|---|
| Agent sửa lấn file người khác → xung đột khi gộp | Bảng sở hữu file trong phase 2–4; lead kiểm `git diff --stat main...refactor/<ten>` chỉ chạm file được giao trước khi gộp |
| Bí danh gốc crate che lỗi phụ thuộc chéo | Đợt 3 gỡ hết bí danh; check fail chỉ rõ chỗ còn dùng đường dẫn cũ |
| `include_bytes!` tương đối gãy | Đợt 0 đổi hết sang `concat!(env!("CARGO_MANIFEST_DIR"), "/…")` |
| 5 bản build song song làm máy chậm | Agent chỉ check + test lọc; nếu chậm, chạy đợt 2 thành 2 nhóm (P1‖P2‖P3, rồi P4‖P5) |
| Tách `kho.rs` sai ranh giới (khoá ứng dụng) | Agent C: ranh giới mơ hồ → chuyển nguyên file sang `chung/`, không tách |

## Câu hỏi mở

Không.
