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
