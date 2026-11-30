# Phase 05 — Backend SANE `scanimage` trên macOS (10h; no-go: 2h)

## Overview
`MayQuetSane: MayQuet` chạy `scanimage` như tiến trình con. Nó dựng đối số từ `CauHinhQuet`, đổi mỗi dòng `--batch-print` thành `SuKienQuet::Trang`, và đổi mã thoát / stderr thành `LoiQuet`. Nếu spike 03 kết luận no-go, chỉ làm `MayQuetKhongHoTro` (trả `Err` với lời báo) và cờ `ho_tro_macos() == false`.

## Requirements
- Tên tuỳ chọn chính xác lấy từ báo cáo spike 03. Không đoán.
- Không nhúng, không link SANE. Tìm `scanimage` theo thứ tự `/opt/homebrew/bin`, `/usr/local/bin`, rồi `PATH`.
- Luôn tắt `swskip` (quyết định 9).
- Hủy: gửi `SIGINT` (`libc::kill`). Nếu không muốn thêm crate thì dùng `Command::new("kill").arg("-INT")`. Sau 5 s mà chưa dừng thì `Child::kill`.

## Files
| File | Việc |
|---|---|
| `SC/loi/sane.rs` | `tim_scanimage() -> Option<PathBuf>` (cfg macos; nơi khác trả `None`); `doi_so(tb, ch, thu_muc, so_dau) -> Vec<OsString>` (hàm thuần, chạy được mọi HĐH); `doc_dong(dong) -> Option<SuKienQuet>` (tên file → `Trang`, kèm đọc kích thước ảnh từ header JPEG); `loi_tu_thoat(ma, stderr) -> LoiQuet`; `liet_ke()` = `scanimage -L` → lọc `canon_dr:` |
| `SC/loi/sane.rs` (no-go) | chỉ `pub fn ho_tro() -> bool { false }` + `MayQuetKhongHoTro` |

`--batch-start=<so_dau>` cho đánh số liên tục khi "Quét tiếp".

## Steps
1. **Test trước:**
   - `doi_so` cho các hồ sơ: Màu / Xám, Một / Hai mặt, dpi 300 / 600, nghiêng bật / tắt. Kiểm đúng tên tuỳ chọn theo spike và luôn có `--format=jpeg`, `--batch-print`.
   - `doc_dong` với dòng tên file có dấu cách và tiếng Việt.
   - `loi_tu_thoat`: mẫu stderr thật lấy từ spike → `NapChong` / `HetGiay` / `MatKetNoi`. Chuỗi lạ → `Khac`.
   - `liet_ke`: đầu ra `scanimage -L` mẫu, gồm cả máy không phải Canon.
2. Code cho tới khi xanh.
3. Thiếu `scanimage`: `LoiQuet::KhongCoDsm` với chữ "Chưa có SANE. Cài bằng: brew install sane-backends".

## Tests
- Đơn vị, mọi HĐH: `sane::tests::*` (≥ 8).
- **Checklist máy thật (Mac + G1130, nếu go):**
  - Thấy máy.
  - 100 tờ hai mặt 300 dpi Màu, đủ 200 sự kiện.
  - Dừng ≤ 5 s, quét lại được ngay.
  - Hai tờ dính: báo `NapChong` nếu backend có.
  - Chạy app từ Finder (không có `PATH` của shell) vẫn tìm thấy `scanimage`.

## Success criteria
- Test xanh. Checklist đạt (go), hoặc màn macOS báo chưa hỗ trợ (no-go, kiểm ở phase 09).

## Risks
- Mã thoát hoặc chữ stderr khác giữa các phiên bản SANE: chỉ khớp chuỗi con chắc chắn, phần còn lại → `Khac` + hiện nguyên stderr.
- `--batch-print` bị đệm khi stdout là pipe (spike kiểm). Nếu bị đệm, chuyển sang theo dõi thư mục lô (quét file mới mỗi 200 ms) làm dự phòng.
- Rollback: xoá `sane.rs` thân thật, giữ bản no-go.

## Trạng thái: completed phần code (30/11/2026); chờ kiểm thiết bị
- [x] 16 test `sane::tests` xanh trên macOS (11 thuần: khả năng từ `--help`, `doi_so` ở nhiều hồ sơ, `liet_ke`, `doc_dong` tên Việt / dấu cách, `loi_tu_thoat`, khay cạn, tìm `scanimage`, thiếu SANE; 5 chạy tiến trình thật với `scanimage` giả: quét tới khi cạn khay, khay rỗng, dừng êm, bỏ phiên không để tiến trình mồ côi, lỗi kẹt giấy).
- [ ] Chờ kiểm thiết bị (Mac + DR-G1130): toàn bộ checklist "Máy thật" ở trên, cộng các giả định ở dưới.

Quyết định / sai khác:
- Spike 03 bỏ qua (không có máy): mặc định kế hoạch là **go** (`ho_tro()` = `cfg!(unix)`), lấy tên tuỳ chọn từ trang man `scanimage(1)` / `sane-canon_dr(5)`. Nếu máy thật cho no-go thì phase 09 chỉ cần gọi `ho_tro()` = false cho macOS; không đổi kiến trúc.
- **Dò khả năng thay cho đoán:** `liet_ke` hỏi sẵn `scanimage -d <máy> --help` từng máy (lưu bộ nhớ). Nhóm cốt lõi (`--source`, `--mode`, `--resolution`, `--format=jpeg`, `--batch*`) luôn đưa; nhóm canon_dr (`--swdeskew`, `--rollerdeskew`, `--swcrop`, `--swskip=0`, `--df-action=Stop`, `--page-width/height`) chỉ đưa khi máy báo có. Không đọc được `--help` thì chỉ dùng nhóm cốt lõi.
- **Dừng êm thay cho kill:** con là `/bin/sh -c <đoạn sh> sh scanimage ...`. Đoạn sh đọc dòng `dung` trên stdin (giao thức sẵn có, không đổi `tien_trinh`) rồi gửi `SIGTERM` cho `scanimage` (scanimage xử lý như SIGINT: huỷ êm, giữ trang đã ghi). Dùng SIGTERM vì tiến trình nền của `sh` bỏ qua SIGINT. Stdin đóng (app thoát / `Drop`) cũng dừng quét, nên không còn `scanimage` mồ côi giữ máy dù `sh` bị kill. Vẫn còn đường kill sau 10 s của `tien_trinh` nếu scanimage không đáp ứng.
- **Thêm vào phase đã đóng (nhỏ, tương thích ngược):** `MayQuet::ket_thuc_tu_thoat(ma, stderr) -> Option<SuKienQuet>` (mặc định `None`) trong `may_quet.rs`, `tien_trinh.rs` gọi nó khi con thoát lỗi mà không tự in `xong` / `loi`. Lý do: `scanimage` không nói giao thức JSON, mã thoát + stderr phải đổi thành `Loi` ở backend. Khay cạn sau khi đã có trang → `Xong` (kết thúc lô bình thường), khay rỗng từ đầu → `HetGiay`. Thêm `may_quet::chay_gom_dong` (chạy lệnh ngắn, gom stdout, hết giờ thì kill); `twain::chay_liet_ke` dùng lại. `LoiQuet::KhongCoDsm.chu()` trả "Chưa có SANE. Cài bằng: brew install sane-backends" khi không phải Windows.
- `--batch` là mẫu printf: dấu `%` trong đường dẫn lô nhân đôi. `--batch-start=<so_dau>` cho đánh số nối tiếp khi "Quét tiếp". Mặt trước / sau theo chẵn lẻ so với `so_dau` của lượt quét (nguồn "ADF Duplex" xen kẽ mặt).
- `--jpeg-quality` của hồ sơ **không dùng**: `scanimage` không có tuỳ chọn chất lượng JPEG; ảnh JPEG do `scanimage` mã hoá với chất lượng mặc định của nó (ghi cho phase 13 khi đo kích thước file). Máy không hỗ trợ `--format=jpeg` (scanimage quá cũ) thì báo lỗi nguyên văn từ stderr.
- Chỉ lọc máy `canon_dr:` ở `liet_ke`, theo kế hoạch.

Giả định chờ kiểm (đánh dấu cho phase nghiệm thu):
- `--batch-print` có bị đệm khi stdout là ống không (nếu đệm: trang tới app theo cụm cuối lô; phương án dự phòng theo dõi thư mục lô chưa làm).
- Tên và giá trị tuỳ chọn thật của canon_dr trên G1130 / G1100 (kể cả `--source "ADF Duplex"`, `--df-action`); nạp chồng có báo `Document feeder jammed` không (hiện ánh xạ thành `KetGiay`, chưa tách được `NapChong`).
- scanimage có thoát mã 0 hay mã khác khi khay cạn (cả hai đều được xử lý nếu stderr có "out of documents").
- `scanimage` có dừng êm khi nhận SIGTERM trên máy thật không; nếu không, quay về kill sau 10 s.
- Chạy app từ Finder tìm được `scanimage` ở `/opt/homebrew/bin` hoặc `/usr/local/bin`.
