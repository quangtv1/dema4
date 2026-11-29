---
title: "Màn đầu D1 cho mọi chức năng + Trang chủ mới (sắp xếp ô)"
description: "Code prototype đã chốt: màn đầu D1 (dải đầu, Đầu vào + dán đường dẫn, Gần đây 10 mục, Cách làm, thanh đáy có Trang chủ), Trang chủ mới cuộn được, có sắp xếp ô lưu vào cấu hình và áp vào menu Chức năng, đổi tên 4 chức năng đang phát triển, v2.9.0."
status: in-progress
priority: P2
effort: 30h
branch: main
tags: [gui, egui, trang-chu, man-dau, gan-day, cau-hinh]
created: 2026-11-29
---

# Màn đầu D1 + Trang chủ mới

Nguồn duy nhất về thiết kế: `plans/261129-2030-prototype-man-dau-chuc-nang/` (`ghi-chu-thiet-ke.md`, `prototype-man-dau.html`, ảnh `anh/trang-chu.png`, `anh/trang-chu-sap-xep.png`, `anh/<màn>-d1.png`, `anh/dang-phat-trien-d1.png`).
Nhánh làm việc: tạo `feat/man-dau-d1` từ `main` trước commit đầu (đang ở `main`).

## Các phase

| # | Phase | Effort | Phụ thuộc | Trạng thái |
|---|---|---|---|---|
| 1 | [Nền dùng chung: icon SVG, màu nhấn, dấu Sao Mai, Gần đây 10 mục](phase-01-nen-dung-chung.md) | 4h | — | completed |
| 2 | [Widget màn đầu D1 + thanh đáy + dán đường dẫn](phase-02-widget-man-dau-va-thanh-day.md) | 7h | 1 | completed |
| 3 | [Trang chủ mới + sắp xếp + lưu cấu hình + menu theo thứ tự ô](phase-03-trang-chu-va-sap-xep.md) | 7h | 1, 2 | completed |
| 4 | [Gắn D1 vào 5 chức năng, ẩn thanh công cụ + nút ^ Xóa ghim, bỏ logo nổi](phase-04-gan-man-dau-vao-chuc-nang.md) | 6h | 2, 3 | completed |
| 5 | [Đổi tên + màn đang phát triển D1](phase-05-doi-ten-va-man-dang-phat-trien.md) | 2h | 4 | completed |
| 6 | [Kiểm thử tích hợp, ảnh đối chiếu, tài liệu, phát hành](phase-06-kiem-thu-anh-tai-lieu-phat-hanh.md) | 4h | 1–5 | chờ phát hành |

Chạy tuần tự. Phase 3, 4, 5 cùng sửa `app/mod.rs` và `app/menu.rs` nên không chạy song song.
**Cổng mỗi phase:** cuối phase, toàn bộ `cargo test --release` xanh. Test sẵn có bị đỏ vì thay đổi của phase nào thì sửa trong chính phase đó (danh sách ở mục Tests của từng phase).
Red-team: `reports/red-team-261129-2152-ke-hoach-man-dau-report.md`. Đã xử lý mọi mục Critical / High / Medium và phần lớn mục Low (xem cuối file).

## Luồng dữ liệu

- **Gần đây:** `gan_day.json` → `DanhSach` (app) → `lich_su_mo::dat_du_lieu(ctx)` mỗi khung hình (`app/mod.rs:472`) → widget D1 lọc theo chức năng (≤ 10, mới nhất trước) → bấm dòng / × → `ctx` (`Viec`) → app `lay_viec` (`app/mod.rs:536-540`) → `mo_gan_day` / `gan_day.xoa`. Định dạng JSON giữ nguyên.
- **Thứ tự ô:** `.dema4_saomai.cfg` khoá `tc_thu_tu` → `CauHinh.tc_thu_tu: Vec<String>` → `trang_chu::chuan_thu_tu` → (a) `TrangChu::ve(.., thu_tu)` và (b) danh sách menu Chức năng (`app/menu.rs:179-189`). Sửa ở Trang chủ → `ChonTrangChu::DoiThuTu(Vec<String>)` → app gán `cfg.tc_thu_tu` + `cau_hinh::ghi` → khung hình sau menu theo thứ tự mới.
- **Thanh đáy / lối tắt:** app đặt `ThongTinMay` (tên PC, MAC từ license; IP từ `TrangChu`) vào `ctx` mỗi khung hình → thanh đáy đọc. Bấm "Trang chủ", "Hướng dẫn", link chức năng ở màn đang phát triển → `ctx` (`ViecChung`) → app xử lý sau khi vẽ. Phase 2 thêm đường này và giữ cờ cũ `id_ve_trang_chu` (`app/mod.rs:542-545`); phase 4 bỏ logo nổi cùng cờ cũ.
- **Màn đầu ↔ màn làm việc:**
  - App luôn gọi `ve(ui)` của chức năng trên `ui` gốc. Chức năng tự bọc khung làm việc.
  - Trong `ve`, theo thứ tự: nhận việc nền → `if man_dau() { D1 } else { khung làm việc }` → hộp / toast (luôn chạy).
  - `man_dau()` chỉ dựa trên **trạng thái đã chốt** (đã có kết quả / danh sách / đang quét / đang chạy) và cờ "ô đường dẫn đang focus". Không dựa vào chữ đang gõ.
- **Mở đầu vào:** mọi lối vào gọi `mo_duong_dan(p)` của chức năng (kiểm đúng loại):
  - Nút D1, hộp chọn chạy luồng nền.
  - Kéo thả: `UngDungChinh::tha_vao`, `ManXoaGhim::tha_vao`.
  - Dán: `Event::Paste` → `duong_dan_dan` → `BamManDau::Dan(p)`.

## Quyết định

1. Màn đầu = **D1**, theo prototype: không có ô gõ đường dẫn.
   - D1 chiếm cả vùng dưới thanh menu: không có dòng đầu vào / tab / thanh công cụ của màn làm việc. Riêng Xóa ghim: không có danh sách trái, thanh công cụ, thanh đáy `xg_duoi`.
   - **Dán đường dẫn:** ở màn đầu, Ctrl+V (macOS ⌘V) mở đường dẫn trong clipboard nếu là thư mục / file có thật, đúng loại chức năng nhận. Dưới hàng Đầu vào có dòng nhắc "Ctrl+V để dán đường dẫn"; sai loại thì báo ngắn (người dùng chốt).
   - Ở màn làm việc vẫn gõ / dán vào ô như cũ. Xoá hết ô không làm về D1.
2. **Thanh menu:** giữ 4 nút Tệp tin / Chức năng / Cấu hình / Trợ giúp và icon các mục menu Chức năng như hiện tại. Có 3 chỗ đổi:
   - **Menu Chức năng theo thứ tự ô Trang chủ** (người dùng chốt lại; khớp ghi chú thiết kế). "Trang chủ" luôn đứng đầu. Các mục sau xếp theo `tc_thu_tu`, chỉ gồm chức năng có màn (8 mục như hiện nay; Scan Canon, Nhaplieu.com không có trong menu). Tên mới áp dụng. Danh sách dựng từ `CAC_O` của Trang chủ (một nguồn tên + thứ tự, DRY). Làm ở phase 3.
   - **Nút ^ (thu gọn thanh công cụ) của Xóa ghim ẩn khi chưa mở gì** (`app/menu.rs:232-236` thêm điều kiện `self.xoa_ghim.dang_mo()`). Làm ở phase 4.
   - Đổi chữ "Đổi tên (Bàn giao)", "Ký số" (tự có khi dựng từ `CAC_O`).
   - Không thêm breadcrumb, không thêm nút về nhà trên thanh menu.
3. **Thanh đáy chung** (Trang chủ + mọi màn đầu D1): trái = dấu Sao Mai + "Trang chủ" (ở Trang chủ thì ở trạng thái "đang ở đây"), rồi Website · Email; phải = Tên PC · MAC · IP · Phiên bản. Bỏ logo Sao Mai nổi góc dưới phải (`gioi_thieu.rs:334-348`).
4. **Gần đây:** gộp **tối đa 10 mục mỗi chức năng** (thư mục + file), mới nhất trước. Trang chủ và menu Tệp tin › Gần đây vẫn hiện 5 dòng như cũ. `TOI_DA_LUU` = 50 không đổi (5 chức năng × 10). JSON tương thích hai chiều.
5. **Icon:** chuyển `xoa_ghim/gui/icon_svg.rs` sang `giao_dien/icon_svg.rs`, vì menu chung (`app/menu.rs:143`), Trang chủ và D1 đều dùng. Xóa ghim giữ đường dẫn cũ bằng `pub(crate) use` lại, nên 11 file Xóa ghim không phải sửa. Asset vẫn ở `assets/icon_xg/`: đổi tên thư mục là thêm việc mà không được gì. Icon mới chép nguyên văn từ prototype. Icon `chay` mới (play nét) **trùng khoá** với `chay.svg` sẵn có (tam giác đặc trắng), nên đặt khoá là `chay_net`.
6. **Ô Trang chủ, đầu trang D1 và dòng Làm tiếp gần đây** dùng bộ icon SVG của prototype (ô tô ~16 % màu nhấn, nét bản đậm). Menu Chức năng và các thẻ bước còn lại vẫn dùng `logo_chuc_nang` (logo vẽ bằng painter). `Logo::Scan` / `Logo::NghiemThu` không còn chỗ dùng nên xoá. "Scan Canon" = SVG `quet`, "Nhaplieu.com" = SVG `web`.
7. **Thứ tự ô** lưu ở `CauHinh` (khoá `tc_thu_tu=dem,tach,…`). Thứ tự mặc định thì không ghi khoá. Khoá lạ / trùng → bỏ. Khoá thiếu → thêm vào cuối theo thứ tự gốc. File cũ không có khoá → thứ tự gốc. Lưu Cấu hình (`sau_cau_hinh`) phải giữ `tc_thu_tu` đang có, như cách đang giữ `ch_cua_so_nho` (`app/mod.rs:582-594`).
8. Đổi tên chỉ ở **chữ người dùng thấy**. Tên biến thể nội bộ (`Man::ChuanTen`, `Man::Ky`, `ChonChucNang::ChuanTen`…) giữ nguyên để diff gọn.
9. Trạng thái trung gian sau khi đã có đầu vào (Bóc tách chưa đủ mô hình / loại; Mục lục có file chưa có mẫu) vẫn dùng thẻ 3 bước của `gioi_thieu.rs` (bỏ logo nổi và khối Gần đây). Không vẽ lại các màn này.
10. (Người dùng đã xác nhận) Dòng Gần đây mất ở màn chức năng: mờ + chữ "Không còn trên máy". Màn đầu Xóa ghim ẩn thanh công cụ và nút ^ trên thanh menu.
11. (Yêu cầu mới) Tiêu đề dải đầu Trang chủ: "Bộ công cụ SaoMai-SoHoa hỗ trợ nghiệp vụ số hóa". Dòng phụ "Chọn chức năng để bắt đầu" giữ nguyên. Chuỗi cũ chỉ có ở `app/trang_chu.rs:39`. Tiêu đề cửa sổ là chuỗi khác (`app/mod.rs:79`) nên không đổi. Làm ở phase 3.
12. Không đổi logic xử lý: Tách chỉ thêm móc giao diện (`man_dau()` + rẽ nhánh trong `ve`). Không đụng `tach_van_ban/loi/`.
13. Phát hành **v2.9.0** (người dùng chốt).
14. **Trang chủ cuộn dọc** ở cửa sổ nhỏ (phần dưới dải đầu). Không đổi cỡ cửa sổ tối thiểu 800×420 (người dùng chốt).
15. Đếm chuyển sang hộp chọn thư mục chạy luồng nền (`chon_thu_muc_nen`), như 3 chức năng kia, để giao diện Windows không đứng lúc chọn.

## Tiêu chí nghiệm thu (đo được)

- Mở Đếm / Tách / Mục lục / Bóc tách / Xóa ghim khi chưa có đầu vào: test kittest thấy "Đầu vào:", đúng nút của chức năng, "Cách làm", "Trang chủ" ở thanh đáy, **không** thấy nhãn của màn làm việc ("Thư mục hồ sơ PDF:", "File biên mục:", nút thanh công cụ Xóa ghim).
- Ở màn làm việc, focus ô đường dẫn rồi xoá hết chữ: vẫn ở màn làm việc (test cho 4 chức năng có ô).
- Dán (`Event::Paste`) đường dẫn đúng loại ở màn đầu thì mở; sai loại thì không mở và có báo; đường dẫn trong ngoặc kép vẫn nhận.
- D1 Xóa ghim: Tab chuyển focus qua nút / dòng; Ctrl+O, Ctrl+Shift+O, F1 chạy.
- Gần đây ở màn chức năng: 12 mục cùng chức năng → hiện đúng 10, mới nhất trước. Dòng mất → chữ "Không còn trên máy", bấm không mở, × vẫn bỏ được. Xóa ghim có đủ 2 loại → có bộ lọc Tất cả / Thư mục / File kèm số mục.
- Menu Chức năng: "Trang chủ" đứng đầu, 8 mục còn lại theo thứ tự ô (test đổi thứ tự ô → thứ tự mục menu đổi theo). Màn đầu Xóa ghim không có nút ^; mở thư mục thì có lại.
- Trang chủ: 10 ô đúng tên mới, tiêu đề mới. Bút chì → chế độ sửa (bấm ô không mở chức năng). Nhấn ← 4 lần liên tiếp vẫn dời đúng một ô (focus không nhảy). Kéo chuột chỉ ghi cấu hình một lần lúc thả; Esc khi đang kéo thì huỷ. "Mặc định" về thứ tự gốc; Esc / "Xong" thoát. Cửa sổ 800×420 cuộn được tới hết Làm tiếp gần đây. Thứ tự còn đúng sau khi ghi rồi đọc lại cấu hình. File cấu hình cũ đọc ra thứ tự gốc.
- `gan_day.json` của bản 2.8.1 (5 + 5 mục mỗi chức năng) đọc đủ, không mất mục.
- Phiên bản 2.9.0 ở `Cargo.toml` và Thông tin.
- `cargo build --release` sạch cảnh báo mới. `cargo test --release` (trừ `--ignored`) xanh. Bộ test Tách như CI (`cargo test --release -- tach_van_ban chung::kho chung::pdf chung::du_lieu_an chung::moc_sua chung::duyet_thu_muc`) xanh. CI Windows + macOS xanh.
- Ảnh `chup_man_dau_d1` ở 1600×870 khớp bố cục `anh/*-d1.png` / `anh/trang-chu*.png` khi so bằng mắt (vị trí khối, màu nhấn, thanh đáy).

## Quy ước

- **Không** ghi mã plan / số phase / nhãn audit vào code, comment, tên test, commit. Comment và tên test mô tả hành vi.
- Commit kiểu conventional, tiếng Việt như lịch sử repo, không nhắc AI.
- TDD: logic thuần viết test trước. UI dùng `egui_kittest` như `app/tests.rs`, `app/trang_chu.rs`, `xoa_ghim/gui/tests.rs`.

## Rủi ro / câu hỏi mở

Rủi ro: xem cuối từng phase.

Mục Low của red-team:
- Đã đưa vào plan:
  - L1 nét icon nhỏ (phase 1).
  - L2 giữ asset dấu Sao Mai (phase 1, 2).
  - L4 test chỉ assert `cfg` trong bộ nhớ (phase 3).
  - L5 test dùng role + nhãn (phase 2–4).
  - L6 lớp phủ chỉ hiện khi chức năng nhận loại đó (phase 2).
  - L7 Đếm chọn thư mục ở luồng nền (phase 4).
  - L9 tiêu đề cửa sổ Đổi tên (phase 5).
  - L10 số dòng đã sửa.
  - L11 commit `Cargo.lock` (phase 6).
- Chấp nhận, ghi ở phase 6: L3 kiểm dòng mất tuần tự (hành vi cũ), L8 Hướng dẫn ở màn đang phát triển mở tab Đếm.

Câu hỏi mở: không còn.
