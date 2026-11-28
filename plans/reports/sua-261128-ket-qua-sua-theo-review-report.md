# Kết quả sửa theo review nhánh Xóa ghim (Crop, xoay, Scan hướng)

Worktree `wt/sua`, nhánh `xg-sua`. Mọi phát hiện đều được đối chiếu code trước khi sửa: **không có phát hiện nào bị bác**.
Kiểm thử: `cargo test --release` xanh (586 qua, 0 lỗi); `clippy --release --all-targets` 16 cảnh báo = đúng bằng trước khi sửa (không thêm).

| Mã | Kết luận | Cách sửa | Test |
|---|---|---|---|
| H1 | Đúng (`thay_thao_tac_rieng` không ghi bước, bước cũ chụp `tt_rieng` làm mất xoay đã duyệt) | Quyết định duyệt của file đang xem ghi 1 bước hoàn tác mang cả duyệt cũ (`ghi_buoc_duyet`); `hoan_tac_chinh` trả lại thao tác riêng + duyệt (bộ nhớ, kho, nhóm Nghi → trang về hàng Nghi xoay / Nghi trắng). Đổi file thì bước cũ mất phần riêng; hoàn tác bằng lịch sử của bộ lọc bỏ bước chính tương ứng | `hoan_tac_buoc_duyet_tra_lai_duyet_va_xoay_rieng_theo_thu_tu`, `ctrl_z_man_chinh_hoan_tac_xac_nhan_nghi_xoay_va_nhan_trang_nhat_quan` |
| H2 | Đúng | (a) File là kết quả ghi đè (id ∈ nhật ký): mở như hiện có, `BoVung.da_ghi_de` → không áp thao tác hình học, không đặt thêm xoay / nghiêng / cắt, thông báo "Đã ghi đè — thao tác đã áp vào file" (toast + dòng đáy); mọi dữ liệu riêng / duyệt / quét khoá theo id hiện tại, bản của nguồn gốc giữ nguyên trong kho, không áp lại. (b) Chạy lại cho phép khi cấu hình chỉ có vùng xoá / bảo vệ / vô đối (`lo::chay_lai_duoc`); có xoay ≠ 0, nghiêng (tay / tự động), cắt, trang bỏ → `DA_GHI_DE_TRUOC`. (c) Nhật ký ghi đè lưu mã của phần chung (nội dung mới không mang dữ liệu riêng); `trang_thai_thao_tac` coi file bị bỏ qua là xong → không đếm ở "Thực hiện (n)" / `da_sua` | `ghi_de_chay_lai_chi_xoa_ghim_theo_du_lieu_moi_va_khong_dem_file_bo_qua`, `ghi_de_trang_thai_..._khong_ap_lai_sau_khi_ghi_de`, `mo_file_da_ghi_de_khong_ap_lai_thao_tac_cu_va_du_lieu_moi_khoa_theo_id_hien_tai`, `ghi_de_lan_hai_bo_qua_file_da_ghi_de_truoc_khong_xoay_cong_don` (cập nhật) |
| M1 | Đúng | Ô "Tự chỉnh nghiêng" ở Cấu hình › Nhận diện & bảo vệ nối `tu_nghieng`; xem trước xin đo góc ở luồng xem trước (`do_nghieng_trang_da_xoay`, góc đã lưu ở kho nếu có), cache theo (trang, góc xoay), Gốc / Đích / dòng đáy dùng cùng góc với file xuất; nghiêng tay thắng; tắt thì bỏ góc | `tu_chinh_nghieng_bat_o_cau_hinh_va_xem_truoc_dung_goc_do` |
| M2 | Đúng | `BoVung::gia_tri_hien`: mức chung lấy giá trị đúng mức (mục của Mọi / Lẻ / Chẵn, không có thì thừa hưởng mức thấp hơn); R, `[ ]`, thanh nghiêng, +/− dùng nó. Trang chọn giữ góc đang áp ở trang xem | `xoay_nghieng_muc_chung_tinh_tu_gia_tri_cua_muc` |
| M3 | Đúng | Khung giữ / dải mép lưu theo trang gốc chưa xoay; `giai_trang` đổi sang trang đã xoay (`xoay_khung`), nên lõi xuất + `cat.rs` + khổ ra (= khung đã đổi × khổ đã xoay) không đổi. GUI đổi ở chỗ vẽ / ghi (`khung_ve_goc`, `canh_goc`, `khung_hien`); sửa chú thích; sửa phase-04 | `khung_luu_theo_trang_goc_doi_goc_xoay_van_giu_dung_noi_dung`, `dai_mep_luu_theo_canh_trang_goc_va_doi_mep_khi_xoay`, `dai_cat_va_khung_giu_theo_trang_goc_khi_doi_xoay`, `ve_khung_giu_tren_trang_xoay_luu_theo_trang_goc_va_hien_dung_cho`; 2 test xuất cập nhật khung theo trang gốc |
| M4 | Đúng | Bấm Thực hiện: dùng số Nghi đã đọc nền của bộ lọc khi còn mới (`LocNghi::nhom_da_doc`), không thì đọc ở luồng nền, hộp "Đang kiểm tra…" rồi mở hộp (`ChoNghi`); Scan hướng lấy id nội dung ở luồng nền (`cho_quet`) | `bam_thuc_hien_kiem_nghi_o_nen_khong_chan_luong_giao_dien` (+ các test bấm Thực hiện cũ đổi sang đợi nền) |
| M5 | Đúng | `loi/gioi_han.rs`: ngân sách byte toàn cục (1/3 RAM, kẹp 0,5–4 GiB, mặc định 1,5 GiB), mỗi trang nghiêng xin ~3 ảnh cỡ trang trước khi vẽ; trang quá lớn vẫn chạy khi không ai giữ | `gioi_han::tests::*` (4 test: trong ngân sách, vượt thì đợi, trang lớn, nhiều luồng không vượt đỉnh) |
| L1 | Đúng | Gỡ `allow(dead_code)` ở `thao_tac`, `quet`, `nghieng`, `kho`, `vung`; hàm chỉ test dùng → `#[cfg(test)]` | clippy không thêm cảnh báo |
| L2 | Đúng | Dòng đáy thêm "· N trang trắng bỏ" | (dòng đáy dùng `so_trang_bo`) |
| L3 | Đúng | `KieuGhi` chuyển xuống `chung::cau_hinh`, `kho.rs` re-export | biên dịch + test cấu hình |
| L4 | Đúng | Mã nhật ký khi chuyển vùng riêng cũ tính qua `VungChay` có trang bỏ | `chuyen_vung_rieng_cu_tinh_ca_trang_bo_khi_cap_nhat_nhat_ky` |
| L5 | Đúng, tinh chỉnh | Đặt về giá trị mức dưới (Mọi → 0, Lẻ / Chẵn → Mọi, Trang chọn → chung) thì bỏ mục; 0 khi mức dưới ≠ 0 vẫn giữ ("giữ nguyên") | `dat_ve_gia_tri_mac_dinh_bo_muc_o_moi_muc` |
| L6 | Đúng | Nhân bản vùng chung ra vùng chung | `nhan_ban_vung_chung_ra_vung_chung` |
| L7 | Đúng | Mã ảnh Đích theo từng trang (`ma_trang`: vùng áp trang đó + biến đổi cuối + tuỳ chọn) | `ma_anh_dich_theo_tung_trang` |

## Về lần biên dịch kéo dài

Lần `cargo test --release` treo ~46 phút trùng lúc máy tải rất cao (load average 222 do tiến trình khác). Biên dịch lại bằng `perl` đặt nhóm tiến trình + hẹn giờ diệt cả `rustc` (`cg2.sh`) xong trong 3 phút 41 giây với cùng mã nguồn → nguyên nhân là tranh tài nguyên, không phải hàm quá lớn trong `tests.rs`. `alarm` trước đó chỉ diệt `cargo`, `rustc` mồ côi vẫn chạy.

## Chưa làm / lưu ý

- Chưa đo RSS thực và chưa chạy `kiem_thu_tai::xoa_ghim` trên 10 k file (file thuộc agent khác; máy đang tải).
- Windows không có đọc RAM (dùng ngân sách mặc định 1,5 GiB) vì thêm phụ thuộc nằm ngoài phạm vi file được sửa.
- Nghiêng tự động: bấm `]` cộng vào giá trị nghiêng tay của mức (không cộng góc đo tự động).
- Scan hướng trên file đã ghi đè vẫn cho (khoá theo id hiện tại), nhưng xoay / bỏ trang duyệt ra sẽ bị bỏ qua khi chạy lại theo (b).
