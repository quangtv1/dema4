# Mốc trước tái cấu trúc (27/11/2026)

- Commit gốc: `129551a` (v2.7.0)
- `cargo test --release`: 439 passed, 0 failed, 55 ignored (~3 phút 28 giây gồm biên dịch)
- `cargo clippy --release`: 34 cảnh báo
- Khoá lưu trữ: không dùng `module_path!` / `type_name` / `file!()` / `serde(tag)` → đổi tên module không ảnh hưởng dữ liệu đã lưu
- 10 file lớn nhất: gui.rs 3705 · gui_tach.rs 3215 · gui_muc_luc.rs 1466 · tach_vb/kho.rs 1206 · gui_boc_tach/ket_qua.rs 1173 · gui_tach/hop_cau_hinh.rs 1099 · license.rs 980 · cau_hinh.rs 905 · gui_xoa_ghim.rs 893 · gui_tach/bang_trang.rs 874
- Tham chiếu ngoài src: `dema4_rs/scripts/tong-hop-nguong.py:11`
- Lệch plan: `gui_phien.rs` (Xuất/Nhập phiên, chỉ app dùng) → `app/phien.rs` thay vì cau_hinh
