# Phase 09 — hộp Thực hiện, chặn khi còn Nghi, kết quả + nối đường chạy: kết quả

Branch `xg-p09`. Gồm 3 phần: A nối đường chạy (04/05/06 để lại), B hộp Thực hiện / kết quả, C gói phiên.

## A. Nối đường chạy

- `gui/chay.rs::bat_dau` gọi `lo::chay_thao_tac` với vùng + thao tác chung của thư mục (`bo.tm.vung`, `bo.tm.thao_tac`); mỗi file nạp vùng + thao tác riêng + trang bỏ từ kho. Đã **xoá** `lo::chay_voi` và `lo::trang_thai` (không còn chỗ dùng; `lo::chay` giữ làm lối tắt cho test, gọi `chay_thao_tac`).
- `TinhTrangFile` thêm `trang_trang` (cạnh `thao_tac` riêng đã có từ lõi xuất). `trang_thai_file` (file đang xem lấy bản đang sửa: vùng riêng + thao tác riêng) và `ma_cau_hinh` tính **đúng như lúc chạy** → đổi xoay / nghiêng / cắt / nhãn Trắng của bất kỳ file nào đưa file đó về "cấu hình đã đổi".
- `da_sua(i)` đổi nghĩa: **có sửa = cần chạy** (chưa chạy / đổi cấu hình / mất kết quả / chưa biết trạng thái), cho mọi file (không còn "file có vùng riêng"). Thao tác riêng của file đang xem được đồng bộ vào `tinh_trang` mỗi khung hình (`dong_bo_tinh_trang_dang_xem` trong `cac_hop`) nên file vừa rời đi cũng có thao tác đúng mà không sửa `chon_file` trong `gui.rs`.
- **Tự chỉnh nghiêng** (`xuat.rs::nghieng_tu_dong`, gọi trong `xoa_ghim_file_voi` khi `tc.tu_nghieng`): đo `nghieng::do_nghieng` ở 100 dpi cho từng trang chưa có góc ở kho `NGHIENG` (khoá id nguồn gốc), lưu cả trang đo ra 0, đưa góc vào `VungChay.nghieng_tu` (mới) → `bien_doi` → `giai_trang(.., Some(g))`. Đo song song trên `pool()`, mỗi luồng mở PDF riêng; dừng được (`DA_DUNG`); trang không dựng được ảnh đo → 0 (trang vẫn chép bình thường).
  - Không đo trang bỏ (gán Trắng) và trang có nghiêng tay (`co_nghieng_tay`).
  - Trang xoay 90°: đo trên ảnh đã xoay (đúng hướng ảnh được nghiêng) và **không lưu** (góc lưu không gắn hướng xoay; đổi xoay sau đó sẽ làm góc cũ sai).
  - Mới ghi vào kho bộ nhớ; nhật ký ghi sau đó `day()` nên đẩy xuống đĩa cùng lúc.
- **Quy ước nghiêng tay (chốt)**: nghiêng tay lưu là **tổng góc** của trang (phase 06 `dat_nghieng`), `giai_trang` cho nghiêng tay thắng tự động (kể cả tay đặt 0°); tự động chỉ dùng khi không có nghiêng tay nào áp dụng cho trang. Không tách "tay = tổng − tự động" → không cần đổi `giai_trang` / định dạng kho; giao diện tự chỉnh nghiêng hiển thị = tổng (nếu có tay) hoặc góc đo. Ghi chú nằm đầu `loi/xuat.rs`.
- **Bỏ trang**: `lo::chay_thao_tac` đọc `DUYET_FILE` (nhãn Trắng) theo id nguồn gốc → `VungChay.trang_trang`; `doc_tinh_trang` đọc cùng nguồn. `VungChay::ma_cau_hinh` trộn danh sách trang bỏ (đã sắp, bỏ trùng) khi **không rỗng**; rỗng = đúng mã cũ → file không đổi gì giữ mã + byte cũ. Bỏ hết mọi trang → lỗi rõ "mọi trang đều bị bỏ…" (không ghi PDF rỗng).
- `lo::doc_nghi(kho_tach, kho_xg, viec, &CauHinhPhanTich) -> Vec<NhomTrang>` (id nguồn gốc, `quet::ket_qua_da_co` + `doc_duyet` + `phan_nhom`) và `quet::con_lai_tung_loai` (số trang Nghi trắng / Nghi xoay riêng, để báo).

## B. Hộp Thực hiện / kết quả (`gui/hop_thuc_hien.rs` mới)

- `bam_chay(tat_ca)` → `bam_chay_voi(tat_ca, &CauHinhPhanTich)`: kiểm Nghi trên **mọi file đã tick** → còn → hộp "Chưa thực hiện được"; không còn → hộp Thực hiện (luôn hiện). Ngưỡng Nghi lấy `crate::chung::cau_hinh::doc().cau_hinh_phan_tich()` lúc bấm.
- Hộp Thực hiện: dòng "n file đã tick · m có chỉnh sửa · k không sửa" (tooltip giải thích); Lưu kết quả: Thư mục riêng (+ đường dẫn + **Đổi…**, chặn thư mục trong nguồn) / Cạnh file gốc / Ghi đè file gốc (chữ đỏ, nút chính đỏ "Ghi đè & thực hiện (n)"); Xử lý (chỉ khi m > 0 và k > 0): Chỉ file có sửa (m) mặc định / Tất cả file đã tick (n); ☐ Nhớ lựa chọn này; Enter = thực hiện, Esc / nền = huỷ. Thay hẳn hộp hỏi cũ (đã xoá `hop_hoi_chay`).
- Chọn nơi lưu áp vào nơi lưu của thư mục qua `ap_cau_hinh_thu_muc` (như Cấu hình › Lưu kết quả): đích từng file dựng lại, ô tick giữ nguyên. Nơi lưu đổi → kết quả ở đích mới chưa biết → **xử lý mọi file đã tick** (bỏ qua "Chỉ file có sửa").
- **Nhớ lựa chọn** → `CauHinhXoaGhim.nho_thuc_hien: Option<(KieuGhi, bool /* ghi đè */)>` (khoá `xg_nho_thuc_hien=nhan_ban|canh_file|ghi_de`, file cũ → `None`). Chỉ **chọn sẵn** (ưu tiên hơn nơi lưu của thư mục) — hộp vẫn luôn hiện. Bỏ tick Nhớ rồi Thực hiện → xoá lựa chọn nhớ. Ghi qua `doi_cfg` (app ghi file cấu hình).
- Tiến độ: hộp "Đang thực hiện" (như cũ + đếm trang). Kết quả: dải đầu "✓ Đã xong N file (X trang xoá ghim · Y crop · Z xoay [· W nghiêng] [· V trang trắng bỏ]) · t giây" (nền xanh nhạt; dừng giữa chừng: "Đã dừng — a / b file đã xong"), thanh tiến độ, "Nơi lưu" theo cách lưu **lúc chạy**, lỗi, [Mở thư mục kết quả] [Mở ở Tách] [Đóng]. `DaChay::tieu_de()` / `noi_luu()` là hàm thuần có test. Dấu ✓ **vẽ bằng nét** (`dau_tich`): phông app không có glyph U+2713 (egui báo thiếu glyph, test kittest panic) — không dùng ký tự ✓ trong nhãn vẽ ra.
- Báo nhỏ xanh góc dưới phải 4 s (`toast_xong`, `THOI_BAO_XONG`), vẽ trong `cac_hop_thuc_hien`.
- Ghi đè + file đang xem trong số file ghi xong → `nap_lai_file_dang_xem` (như trước, theo cách lưu lúc chạy); dòng "Nơi lưu" ghi "đã nạp lại file đang xem".
- Danh sách: chấm màu cam file có xoay / nghiêng (chung hoặc riêng) + huy hiệu số trang bỏ (tooltip). `so_trang_bo()` trong `hop_thuc_hien.rs` (số trang gán Trắng của file đang xem, đọc từ `tinh_trang`, rẻ mỗi khung hình) cho thanh đáy của `khung_trang.rs` gọi (`#[allow(dead_code)]` tới khi có chỗ gọi).

### Hành động giao diện lọc Nghi (pha sau) phải xử lý

```rust
// xoa_ghim/gui/hop_thuc_hien.rs
pub enum YeuCauDuyet { NghiTrang, NghiXoay }
// ManXoaGhim::yeu_cau_duyet: Option<YeuCauDuyet>  (pub)
```
Bấm [Duyệt Nghi trắng] / [Duyệt Nghi xoay] ở hộp chặn chỉ đặt `man.yeu_cau_duyet = Some(..)` rồi đóng hộp. Màn Duyệt mỗi khung hình `man.yeu_cau_duyet.take()` → đặt bộ lọc Nghi trắng / Nghi xoay. Sau khi duyệt (ghi `kho::ghi_duyet` / thao tác riêng) phải gọi `man.doc_trang_thai()` để `tinh_trang[..].trang_trang` (danh sách bỏ, `so_trang_bo()`, mã cấu hình) cập nhật.

## C. Gói phiên (`app/phien_lam_viec/xoa_ghim.rs`)

Thêm `DUYET_FILE` (nhãn Trắng / Nội dung + xác nhận xoay, theo id nội dung PDF): đóng gói, kiểm khi nhập (`DuyetFile::giai_ma`, kẹp mốc), bỏ nếu PDF không có trên máy, mốc sau thắng. Không gói `QUET` / `NGHIENG` (tính lại được) và `GHI_THU_MUC` (đường dẫn máy khác). Bản cũ bỏ qua loại bản ghi lạ → không đổi phiên bản gói.

## Sửa ngoài file được phép (tối thiểu, cần để nối)

`xoa_ghim/gui.rs` (nhờ phần nối): `mod hop_thuc_hien;`, kiểu trường `hoi_chay` → `Option<hop_thuc_hien::Hop>`, thêm 2 trường `yeu_cau_duyet`, `toast_xong` (+ khởi tạo). Dòng chặn phím tắt `self.hoi_chay.is_none()` giữ nguyên nên chặn cả 2 hộp. Không đụng `khung_trang / ve_vung / xem_truoc / bien_hinh`.
`gui/tests.rs`: thay test cũ `hoi_truoc_khi_chay…` (hộp hỏi cũ không còn) bằng `bam_thuc_hien_mo_hop_va_chua_chay_ngay`; khối mới cuối file `mod thuc_hien`.

## Kiểm thử

`cargo test --release -j 4`: 532 test xanh (lần chạy đầu có 1 test chập chờn có sẵn `app::tests::trang_chu_mo_mac_dinh_va_logo_goc_ve_trang_chu` — hoạt ảnh logo vượt `max_steps` khi máy bận; chạy riêng 3/3 xanh, không liên quan thay đổi này), 60 ignored. `cargo clippy --release --all-targets`: không cảnh báo mới (còn 2 cảnh báo cũ ở `gui/tests.rs:89,200`).

Test mới:
- `xuat`: tự nghiêng đo / lưu kho (kể cả 0°) / trang ra thẳng lại ≤ 0,3° / lượt sau dùng góc kho / nghiêng tay thắng (kể cả 0°) và không đo / trang xoay 90° không lưu / tắt tự nghiêng không nghiêng; `ma_cau_hinh` trang bỏ (rỗng = mã cũ, theo nhãn không theo thứ tự); bỏ hết trang báo lỗi.
- `lo`: nhãn Trắng → trang bỏ khỏi file ra + mã đổi khi gán thêm / bỏ nhãn (đúng file đó); `doc_nghi` (chưa quét → 0, Nghi trắng dưới ngưỡng, duyệt Trắng / Nội dung → hết nghi, `bo`).
- `gui::tests::thuc_hien`: chạy thật xoay chung 90° áp mọi file đã tick + Trang chọn 180° thắng + file bỏ tick không chạy + dải kết quả; `da_sua` file không đang xem chỉ có xoay riêng, nghiêng riêng chưa lưu của file đang xem, Chỉ file có sửa vs Tất cả chạy đúng tập; nghiêng chung đổi → "cấu hình đã đổi"; hộp 3 cách lưu (kittest: nhãn radio, Ghi đè đổi nút, Esc huỷ không đổi gì, Cạnh file gốc + Nhớ + Enter chạy ra `*_xoaghim.pdf` cạnh gốc, lần sau chọn sẵn mà hộp vẫn hiện, bỏ tick Nhớ xoá); chọn sẵn Ghi đè từ lựa chọn nhớ + Ghi đè nạp lại file đang xem; chặn khi còn Nghi (nút Duyệt, `yeu_cau_duyet`), duyệt Trắng → chạy bỏ đúng trang, bỏ nhãn → có sửa.
- `chung::cau_hinh`: `xg_nho_thuc_hien` khứ hồi / giá trị lạ / file cũ.
- `app::phien_lam_viec`: gói `DUYET_FILE` khứ hồi, mốc sau thắng, ngoài thư mục bị bỏ, nhãn lạ bị bỏ.

## Byte-identical

File không có thao tác mới: đường chạy không đổi (`VungChay` thêm 2 trường mặc định rỗng; mã cấu hình không đổi khi không trang bỏ / thao tác; không đo nghiêng khi `tu_nghieng` tắt; vẫn `ghep_trang(.., 0)` / vẽ như cũ). Chưa chạy `kiem_thu_tai::xoa_ghim` (so 10k byte) — để bước sau.

## Lưu ý / rủi ro cần quyết

1. **Ghi đè + thao tác không lặp lại được.** File ghi đè mất bản gốc; lần chạy lại (sau đổi cấu hình) làm việc trên file đã xử lý. Xoá ghim gần như lặp lại được, nhưng xoay Trang chọn / chung (90° + 90° = 180°), nghiêng, cắt, **bỏ trang** thì cộng dồn hoặc lệch chỉ số trang (nhãn Trắng theo chỉ số trang gốc, file đã mất trang). Cần chặn / cảnh báo (vd. khi Ghi đè mà file hiện tại là kết quả đã biết và cấu hình có xoay / nghiêng / cắt / bỏ trang) hoặc sao lưu nguồn — chưa làm vì ngoài phạm vi; hộp chỉ cảnh báo "không hoàn tác được".
2. **Chặn theo kết quả Tách.** `ket_qua_da_co` gộp kết quả Tách; thư mục đã Phân tích ở Tách sẽ có Nghi trắng (dưới ngưỡng) dù người dùng chưa Scan ở Xóa ghim → Thực hiện bị chặn tới khi duyệt. Đúng yêu cầu ("kể cả dưới ngưỡng trắng chưa duyệt") nhưng có thể bất ngờ; muốn nới thì chỉ cần thêm cờ "đã Scan" ở `bam_chay_voi`.
3. Hai file nguồn giống hệt nội dung sinh ra file kết quả giống hệt → bảo vệ "kết quả của PDF khác" (có từ trước) báo lỗi ở lượt chạy lại; không đổi.
4. Đo tự nghiêng trong lượt chạy đầu làm chậm lượt đầu (100 dpi + hình chiếu mỗi trang chưa có góc); lượt sau đọc kho.
5. `bam_chay` đọc file cấu hình mỗi lần bấm để lấy ngưỡng Nghi (nhỏ); app có thể truyền thẳng qua `bam_chay_voi` khi nối pha duyệt.
