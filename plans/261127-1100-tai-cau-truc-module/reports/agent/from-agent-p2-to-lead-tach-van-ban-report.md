# P2 Tách văn bản → lead

Nhánh `refactor/p2-tach-van-ban`, 3 commit:
- f61145a refactor(tach-van-ban): đổi use sang đường dẫn mới
- 3cce35d refactor(tach-van-ban): chia gui.rs theo trách nhiệm, tách test bang_trang
- b45c549 refactor(tach-van-ban): sửa cảnh báo clippy

Kiểm tra: `cargo check --release --tests` 0 lỗi / 0 cảnh báo; clippy (cả có và không `--tests`) không còn cảnh báo trong cây; `cargo test --release` 440 đạt / 0 lỗi / 55 bỏ qua. `git diff --name-only main...HEAD` chỉ gồm file trong cây.

## File mới / đã chia (số dòng)
- `gui.rs`: 380
- `gui/du_lieu.rs`: 590
- `gui/xu_ly_viec.rs`: 347
- `gui/ve.rs`: 315
- `gui/bang_ho_so.rs`: 281
- `gui/thanh_cong_cu.rs`: 340
- `gui/luoi.rs`: 324
- `gui/tests.rs`: 727
- `gui/bang_trang.rs`: 580
- `gui/bang_trang/tests.rs`: 293

gui.rs giữ: khai báo mod, re-export, hằng số lưới, enum Tab/Chay/KetQuaVe/Viec, struct ManTach + XemTruoc + Default, ten_loc/ten_hien_ho_so/kem_duoi. Struct vẫn nằm ở gui.rs nên các file con dùng trường riêng tư mà không phải đổi tầm nhìn trường. File lớn nhất trong cây: gui/tests.rs (727 dòng).
loi/: không file nào quá 800 dòng nên không chia (cây này không có loi/kho.rs).

## Re-export tạm trong cây (giữ lại để lead gỡ)
- `loi.rs`: anh, cache_trang, kho, cat_pdf (=chung::pdf::cat), du_lieu_an, moc_sua
- `loi/phien.rs`: thu_muc_an, duyet_pdf_theo_cay, so_ten_tu_nhien
- `loi/phan_tich.rs`: render_rgb
- `loi/tach.rs`: nam_trong, thu_muc_ra_hau_to; `tach::tests::tao_pdf`
- `gui.rs`: hop_cau_hinh, bieu_tuong, chon_thu_muc_nen, gio_phut_giay, khung_hop, chu_dong

Mã trong cây không còn đi qua các re-export này (cũng không qua alias cũ trong main.rs). Một số re-export cũng là nơi import của chính file đó (vd `tach.rs` tự dùng nam_trong) — khi gỡ thì đổi thành `use` thường, đừng xoá hẳn.

## Đường dẫn công khai giữ nguyên sau khi chia
- `gui::{bat_dau_bang, ke_duoi, o_so, CAO_DAU_BANG, CAO_DONG_BANG, VACH_DONG}` → `pub(crate) use bang_ho_so::…` (muc_luc dùng)
- `gui::{chuot_luoi, ChuotLuoi}` → `pub(crate) use luoi::…`
- ManTach, Tab, NAC_ANH, PX_100, phan_tram_nac, ten_hien_ho_so, kem_duoi, các mod con công khai: không đổi chỗ.
- Mod mới là mod riêng (`mod ve;` …); gui.rs import riêng các mục pub(super) mà file con cũ gọi qua `super::` (cot_trai_panel, LE_O_BANG, ngan, ngan_nho, nhom_nut, nut_nhom, nut_thu_phong, nut_xoay, ve_net_dut, NoiDungNut, MAU_S).

## Đổi tầm nhìn (chỉ trong gui/)
- Các method của ManTach trước là riêng tư, nay được gọi từ file khác → `pub(super)` (= thấy trong gui/): bao, bat_dau, nhan_su_kien, cap_nhat_xem_truoc, nhay_trang_cuoi, cap_nhat_thu_tu, nhom, lam, phim_tat, ve phụ (dat_lai, goi_y_phan_tich, bao_tam), bang_ho_so, thanh_cong_cu, thanh_hoi_cua, luoi; BoChon::dao_tieu_diem_k.
- Hàm/hằng tự do trước là riêng tư → pub(super): nut_thu_phong, nut_xoay. Method/hằng chỉ dùng trong file của mình vẫn để riêng tư.
- Test `GIA_LOI_LUU`: đường dẫn trong du_lieu.rs đổi thành `super::tests::GIA_LOI_LUU` (cùng module gui::tests, cfg(test)).

## Sửa clippy (chỉ đổi cơ học, giữ nguyên hành vi)
- `#[allow(clippy::too_many_arguments)]`: cot_trai::cot_so_gon, chuot_luoi, thanh_hoi_cua, nut_thu_phong
- luoi.rs: manual_map → `nghi_x.map(..)`
- huong_trang.rs: `chunks_exact(3|4)` → `as_chunks::<N>().0`; `r % 4 == 0` → `is_multiple_of(4)`
- phien.rs: `map_or(true, ..)` → `is_none_or(..)`
- test: tach.rs `slice::from_ref`; thong_ke_nguong.rs dùng vòng lặp trên lát cắt thay cho chỉ số

## Việc cần ngoài cây
- Không có việc chặn. Cây này vẫn phụ thuộc chéo sang chức năng khác qua re-export `gui::hop_cau_hinh` (= chuc_nang::cau_hinh::gui); app/ và cau_hinh/ vẫn dùng nó qua `crate::gui_tach::hop_cau_hinh`. Mã trong cây không dùng nó.
- Nếu cây khác đã đổi `crate::gui_tach::X` thành `crate::chuc_nang::tach_van_ban::gui::X` thì mọi X vẫn còn ở đường dẫn đó.

Status: DONE
Summary: Đã đổi use trong cây sang đường dẫn thật. Đã chia gui.rs (3176 dòng) thành 7 file con và tách test bang_trang; mọi file ≤ 727 dòng. Đã sửa clippy trong cây; check sạch, test 440/0/55.
Concerns/Blockers: không có
