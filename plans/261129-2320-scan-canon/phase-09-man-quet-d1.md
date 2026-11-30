# Phase 09 — Màn Scan Canon: D1 (hồ sơ, Gần đây, lô chưa lưu) + màn quét trực tiếp (18h)

## Overview
- **D1:** dải đầu "Scan Canon", hàng "Hồ sơ quét: [chọn ▾] · Máy: [tên / Chưa thấy máy] [Tìm lại]", nút **Quét**, Gần đây (thư mục đích đã lưu) và mục "Lô chưa lưu" ở đầu danh sách.
- **Màn quét:** thanh trên (Quét tiếp / Dừng / Lưu / Bỏ lô), số trang, tờ / phút trực tiếp, hàng đợi xử lý, lưới ảnh nhỏ cập nhật trực tiếp, thông báo lỗi (nạp chồng, hết giấy, treo) có nút "Quét tiếp".

Phần duyệt Nghi trắng + Lưu ở phase 10.

## Requirements
- Theo luồng D1 của v2.9.0: trong `ve`, theo thứ tự nhận việc nền → `if man_dau() { D1 } else { màn quét }` → hộp / toast. `man_dau()` = không có lô đang mở và không đang quét.
- Backend theo HĐH:
  - Windows: `MayQuetTwain`.
  - macOS: `MayQuetSane` nếu `sane::ho_tro()`, ngược lại D1 hiện ô ghi chú "Scan Canon chưa hỗ trợ trên macOS" và không có nút Quét.
  - Bản debug có thêm "Máy giả (thử)" (`MayQuetGia`) để thử giao diện không cần phần cứng.
- `liet_ke` chạy ở luồng nền khi mở màn và khi bấm "Tìm lại" (TWAIN mở DSM tốn ~1 s). UI không đứng.
- Bấm Quét:
  1. `license.quyet_dinh(ScanCanon)` (`R/chung/license.rs:506`). Không phải `Cho` thì hiện `HopLicense` ngay, để không quét xong rồi mới bị chặn.
  2. Kiểm chỗ trống.
  3. `Lo::moi` → `ChayTienTrinh::bat_dau`.
- Lưới: dùng `giao_dien::bo_chon::BoChon` (chọn kiểu Explorer, `R/giao_dien/bo_chon.rs:41`) và `giao_dien::anh_nho::AnhNho` (`:88`, đẩy ảnh bằng `them_anh_xam` `:149`). Ảnh bị LRU đẩy ra thì đẩy lại từ ảnh nhỏ trong RAM. Ô ảnh vẽ theo mẫu ô `.nxTile` của Xóa ghim nhưng **viết riêng** trong `SC/gui/luoi.rs`. Lưới Xóa ghim gắn chặt với `ManXoaGhim` (`R/chuc_nang/xoa_ghim/gui/luoi_trang.rs:67-148` là `pub(super)` method), nên không tổng quát hoá nó (tránh hồi quy Xóa ghim).
- Phóng to một trang (Space hoặc nhấp đúp): nạp JPEG gốc vào texture bậc lớn (giới hạn `SO_ANH_LON_TOI_DA` `:13`).
- Khôi phục: mục "Lô chưa lưu (N trang, <thời gian>)" có hai nút "Mở lại" và "Bỏ" (bỏ thì hỏi lại).
- Đóng app khi đang quét hoặc lô chưa lưu: hỏi (hook đã có từ phase 07).
- Gần đây: bấm dòng thì mở thư mục đích bằng `giao_dien::chon_thu_muc::mo_bang_he_dieu_hanh` (`R/giao_dien/chon_thu_muc.rs:9`).

## Files
| File | Việc |
|---|---|
| `SC/gui.rs` | `ManScanCanon` đầy đủ: trạng thái (`Option<Lo>`, `Option<ChayTienTrinh>`, `ds_thiet_bi`, `ho_so_chon`), `ve`, `man_dau`, `muc_gan_day`, `dang_ban` |
| `SC/gui/man_quet.rs` | thanh trên, thống kê trực tiếp, vùng thông báo lỗi |
| `SC/gui/luoi.rs` | lưới ảnh nhỏ, nhãn B / C trên ô (dùng ở phase 10), phóng to |
| `SC/gui/tests.rs` | kittest |

## Steps
1. **Test trước (kittest, `MayQuetGia`):**
   - D1 có "Hồ sơ quét", nút "Quét", "Cách làm", "Trang chủ" ở thanh đáy.
   - macOS no-go (giả lập `ho_tro = false`): có "chưa hỗ trợ trên macOS", không có nút Quét.
   - Quét giả 20 trang: lưới có 20 ô theo đúng thứ tự, bộ đếm 20, có hiện tờ / phút.
   - Sự kiện `NapChong` ở trang 12: dừng, có thông báo "Nạp chồng", 11 trang còn; "Quét tiếp" nối vào cùng lô thành 20 trang với `lan_nap` thứ 2.
   - Dừng: không thêm trang sau khi đã nhận `Xong`.
   - Có lô tạm trên đĩa: D1 hiện "Lô chưa lưu"; Mở lại thì lưới đủ trang; Bỏ thì hỏi rồi xoá thư mục.
   - Hết lượt (license giả trả `HetLuot`): bấm Quét hiện hộp license, không spawn tiến trình con.
2. Code UI. Mọi việc nặng (liệt kê, xử lý trang, xoá lô) chạy ở luồng nền.
3. Thử tay trên Windows và Mac với máy giả, sau đó với máy thật (chưa cần duyệt và lưu).

## Tests
- `chuc_nang::scan_canon::gui::tests::*` (≥ 8 kittest).

## Success criteria
- Kittest xanh. Quét giả 1.000 trang: khung hình ≤ 16 ms ở cửa sổ 1600×870 (đo bằng thời gian `ve` trong test `#[ignore]`), RAM tăng ≤ 60 MB.
- Máy thật (Windows): 200 tờ, lưới cập nhật trực tiếp, UI không đứng khi kéo cuộn.

## Risks
- Nhiều ảnh nhỏ làm RAM tăng: chỉ giữ ảnh xám 165 px (~20 KB / trang); texture có LRU.
- Thứ tự sự kiện lệch do rayon: chèn theo số trang, không theo thứ tự đến (test).
- Rollback: phase 07 đã có `ManScanCanon` tối thiểu; revert phase này thì về bản đó.

## Trạng thái: completed phần code (30/11/2026); chờ kiểm thiết bị
- [x] 20 test mới xanh trên macOS (865 → 885): kittest với máy giả chạy tiến trình con thật, test thuần của `luoi`, `man_quet`, `gui`; thêm 1 đo hiệu năng và 1 chụp màn hình `#[ignore]`. `cargo test --release` đủ: 885 xanh (74 ignored); tập con CI Tách 120 xanh; `cargo clippy --release --bin dema4_saomai` không cảnh báo.
- [x] Kittest phủ: D1 (Máy, Hồ sơ, Quét, Tìm lại, Tùy chỉnh…, Cách làm, Trang chủ), macOS không hỗ trợ (không nút Quét), không thấy máy, quét giả 20 trang (lưới đúng thứ tự, bộ đếm), nạp chồng ở trang 12 (11 trang, băng lỗi, ô "Tờ 6 chưa nhận") rồi Quét tiếp nối vào cùng lô (`lan_nap` 2), Dừng (không thêm trang sau `Xong`), tab Nghi trắng, lô chưa lưu (hiện, Mở lại, Bỏ có hỏi, xoá thư mục), hết lượt (hộp license, không tạo lô, không chạy con).
- [x] Đo `do_khung_hinh_luoi_1000_trang` (`--ignored`): 0,18 ms / khung hình ở lô 1.000 trang (chỉ vẽ hàng đang thấy), texture giữ 79 (≤ 300). Chưa đo RAM bằng công cụ; ảnh nhỏ 117×165 xám ≈ 19 KB × 1.000 = 19 MB.
- [x] Ảnh chụp màn: `ss/scan/` (scan, scan-khong-thay-may, scan-mac-thu-nghiem, scan-lam, scan-loi, scan-loi-ket-giay, scan-loi-mat-ket-noi, scan-nghi-trang), so với `anh/*.png` của prototype.
- [ ] Chờ kiểm thiết bị (Win 11 + DR-G1130): 200 tờ, lưới cập nhật trực tiếp, kéo cuộn không đứng; `--quet-gia` đã thử được giao diện không cần máy.

Quyết định / sai khác:
- **Màu nhấn đổi teal → magenta** `#a21caf` / `#86198f` (`NHAN_SCAN_CANON`) theo chốt của người điều phối; test khẳng định mã màu và khác 6 màu còn lại.
- **`man_dau.rs` thêm `trait PhanRieng` + `ve_voi`** (thay hàng "Đầu vào:", chèn khối trước "Gần đây", đổi tiêu đề "Đã lưu gần đây", nhãn "THỬ NGHIỆM"); `lich_su_mo::ve` nhận thêm tham số tiêu đề (bỏ hàm bọc). Các màn khác gọi `ve` như cũ, không đổi hành vi.
- **`app/mod.rs`**: `ManScanCanon::moi_voi_license` dùng chung license; `ve(ui, &cfg.scan_canon)` trả `true` khi đổi hồ sơ (ghi `sc_chon`); "Tùy chỉnh…" / "Sửa hồ sơ…" mở Cấu hình › Scan Canon; bấm dòng Gần đây của Scan Canon mở thư mục đích bằng hệ điều hành (test không mở).
- **`--quet-gia [số trang] [trang nạp chồng]`**: mở app với máy giả (`gia::bat_demo`, `may_demo`); `main.rs` phân biệt tiến trình con giả (có biến `SC_CON_GIA`) với chế độ thử (không có); thân `main` tách thành `chay_giao_dien`.
- **Hồ sơ từ cấu hình**: `sc_ho_so` là mảng JSON các hồ sơ (rỗng / hỏng → hai hồ sơ có sẵn Màu và Xám 300 dpi 2 mặt). D1 hiện hồ sơ đang chọn + một hồ sơ khác + thẻ "Tùy chỉnh…"; chọn hồ sơ ghi `sc_chon`. Sửa danh sách hồ sơ là việc của bước Cấu hình.
- **Lô chưa lưu**: một băng cho lô mới nhất, kèm "còn k lô khác"; số tờ và hồ sơ đọc ở luồng nền (`Lo::doc`) cùng lúc quét thư mục; mở lại / xoá lô chạy nền (xoá) hoặc đọc nhanh (mở lại).
- **Dòng ngăn lần nạp** ghi "→ PDF thứ k" (hoặc "gộp vào một PDF cho tới khi Lưu"), không ghi tên file như prototype vì tên thật chỉ có khi đã chọn thư mục lúc Lưu.
- **Tờ**: trang "trước" mở tờ mới, trang "sau" cùng tờ với trang trước trong cùng lần nạp; ô "Tờ N chưa nhận" khi dừng vì nạp chồng / kẹt giấy; tờ / phút = (trang − 1) / số mặt / thời gian từ trang đầu tới trang cuối của lượt, chỉ hiện sau ≥ 3 trang và ≥ 1 giây, "—" khi không đang quét.
- **Chỗ trống đĩa** (`cho_trong`, trên unix gọi `df`) và `Lo::moi_trong` / `Lo::doc` chạy ngay ở luồng giao diện lúc bấm Quét / Mở lại (vài chục ms); liệt kê máy, đọc lô chưa lưu, xử lý ảnh trang, ảnh nhỏ của lô mở lại, nạp ảnh phóng to, xoá lô đều ở luồng nền.
- **Ảnh nhỏ**: giữ ảnh xám 165 px trong RAM theo số file, texture tạo khi ô hiện ra và bỏ bớt khi vượt 300 (không dùng `AnhNho` vì nó gắn với PDF); chọn ô dùng `BoChon` (nhấp, Ctrl, Shift), chưa kéo khung. Phóng to: nhấp đúp hoặc Space, ← → đổi trang, Esc đóng; nạp JPEG gốc ở luồng nền, thu về cạnh dài 1.800 px.
- **Việc chờ bước Lưu**: nút "Lưu… (n PDF)" và "Lưu phần đã quét…" đặt cờ `yeu_cau_luu`; bước Lưu lấy cờ này (`take`), gọi `xuat::xuat_nen`, rồi `ap_ket_qua_vao_lo`, đặt `gan_nhat` (dòng Gần đây). Nhãn B / C đã vẽ được trên ô (chưa có thao tác gán).
- **`#[allow(dead_code)]` trên `mod loi` đã bỏ**; còn lại hẹp: `mod xuat` (chờ bước Lưu), `chon_trang_xuat`, `KetQuaTrang`, và các mô-đun `twain::{con, ffi, may_trang_thai}` chỉ khi không phải Windows (`cfg_attr`). Đã bỏ `Lo::moi` (không dùng), `LOI_THIEU_SANE`; `da_thoat` chỉ cho test. `giai_jpeg` thành `pub(crate)` để phóng to dùng lại.
- Icon mới: `dung`, `luu`, `thung_rac`, `nap_chong`, `ket_giay`, `mat_ket_noi`, `lam_moi`, `ho_so`, `trang_trang`, `thong_tin`, `canh_bao_net` (nguồn prototype / Lucide, đã ghi `LICENSE.md`). Nút "Quét tiếp" dùng `chay_net` vì `chay` là hình trắng cố định.
- Các ô ✓ ở ghi chú macOS vẽ bằng icon `tt_xong` (font app không có ✓).

Giả định chờ kiểm (đánh dấu cho nghiệm thu):
- Hành vi cuộn tự theo trang mới (`stick_to_bottom`) với 200 tờ trên máy thật và khi người dùng kéo lên.
- Mất kết nối thật (rút cáp) → `MatKetNoi` / `Treo` đưa đúng băng đỏ và "Tìm lại máy" bật lại Quét tiếp.

## Bổ sung 30/11/2026: ô chọn máy + Kiểm tra kết nối

- Hàng "Máy:" ở D1: chip trạng thái thành ô thả xuống (Popup, accessible "Máy quét"), chọn máy ghi `thiet_bi` của hồ sơ đang chọn và ghi lại cấu hình; khoá khi đang tìm / lỗi.
- Nút "Kiểm tra kết nối" (icon `ket_noi`) sau "Tìm lại": `MayQuet::kiem_tra_ket_noi` chạy luồng nền. TWAIN: con `--quet-twain --kiem-tra <JSON>` (liệt kê → mở DS → đóng, không đọc CAP riêng); SANE: `scanimage -d <mã> -A`; máy giả: `loi_kiem_tra`. Kết quả hiện cạnh nút; kết nối tốt thì bỏ băng đỏ mất kết nối.
- Quyết định: kết quả lỗi chỉ hiện inline, không đổi `ds_may` (danh sách máy vẫn hợp lệ, người dùng bấm Tìm lại nếu cần). Đang kiểm thì khoá Tìm lại / Quét. Gợi ý đặt giấy nhường chỗ khi không vừa hàng.
- Chờ kiểm trên thiết bị thật: `--kiem-tra` của TWAIN (Windows, DS Canon) và `-A` của SANE.
