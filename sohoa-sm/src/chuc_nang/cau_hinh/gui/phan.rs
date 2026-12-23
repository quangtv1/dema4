//! Phần cấu hình mỗi chức năng sửa ở trang Cấu hình — để biết chức năng nào còn thay đổi chưa lưu (chấm cam).
//! Trường không thuộc chức năng nào là trạng thái giao diện các màn tự nhớ (độ rộng cột, cỡ ảnh, file gần nhất…).

use crate::chung::cau_hinh::{CauHinh, CauHinhBocTach, CauHinhMucLuc, CauHinhXoaGhim};
use super::hop_cau_hinh::TabCauHinh;

/// Bản cấu hình chỉ giữ các trường của `tab` (còn lại mặc định) — so 2 bản này để biết `tab` có đổi.
pub fn chi_phan(tab: TabCauHinh, c: &CauHinh) -> CauHinh {
    let md = CauHinh::default();
    match tab {
        TabCauHinh::Dem => CauHinh { he_so: c.he_so, ranh_gioi: c.ranh_gioi, a0_lon: c.a0_lon, a0_lon_he_so: c.a0_lon_he_so, a0_nguong_mm: c.a0_nguong_mm, ..md },
        TabCauHinh::Tach => CauHinh {
            quet_trang: c.quet_trang,
            quet_ma: c.quet_ma,
            quet_xoay: c.quet_xoay,
            quet_tach: c.quet_tach,
            tu_nghi_tach: c.tu_nghi_tach.clone(),
            nguong_trang: c.nguong_trang,
            nguong_nghi: c.nguong_nghi,
            loai_ma: c.loai_ma,
            ma_index: c.ma_index.clone(),
            tin_cay_xoay: c.tin_cay_xoay,
            dpi_phan_tich: c.dpi_phan_tich,
            thu_muc_ra: c.thu_muc_ra.clone(),
            mau_ten: c.mau_ten.clone(),
            luu_nhan: c.luu_nhan,
            nen: c.nen,
            tao_pdf_2_lop: c.tao_pdf_2_lop,
            ..md
        },
        TabCauHinh::MucLuc => {
            let m = &c.muc_luc;
            CauHinh { muc_luc: CauHinhMucLuc { thu_muc_ra: m.thu_muc_ra.clone(), mau_ten: m.mau_ten.clone(), ghi_de: m.ghi_de, ..Default::default() }, ..md }
        }
        // Danh sách kho đã đăng nhập là của mục Kho đám mây, không tính vào Bóc tách
        // Danh sách kho lưu trữ, mô hình đọc, Google Sheet là của mục Kho đám mây (dùng chung mọi profile)
        TabCauHinh::BocTach => CauHinh { boc_tach: CauHinhBocTach { kho: Vec::new(), ds_mo_hinh: Vec::new(), ds_sheet: Vec::new(), ma_tiep: 0, ..c.boc_tach.clone() }, ..md },
        TabCauHinh::KhoDamMay => {
            let b = &c.boc_tach;
            CauHinh { boc_tach: CauHinhBocTach { kho: b.kho.clone(), ds_mo_hinh: b.ds_mo_hinh.clone(), ds_sheet: b.ds_sheet.clone(), ..CauHinhBocTach::default() }, ..md }
        }
        // Độ rộng danh sách do màn Xóa ghim tự nhớ
        TabCauHinh::XoaGhim => CauHinh { xoa_ghim: CauHinhXoaGhim { rong_ds: CauHinhXoaGhim::default().rong_ds, ..c.xoa_ghim.clone() }, ..md },
        TabCauHinh::KySo => CauHinh { ky_so: c.ky_so.chi_phan_cau_hinh(), ..md },
        TabCauHinh::ScanCanon => CauHinh { scan_canon: c.scan_canon.clone(), ..md },
        // Giao diện áp và ghi ngay, Dữ liệu ứng dụng không có tuỳ chọn: không có phần "chưa lưu"
        TabCauHinh::Chung => md,
    }
}

/// `tab` có khác nhau giữa 2 bản cấu hình.
pub fn khac(tab: TabCauHinh, a: &CauHinh, b: &CauHinh) -> bool {
    chi_phan(tab, a) != chi_phan(tab, b)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chung::cau_hinh::CauHinhScanCanon;

    const MOI_TAB: [TabCauHinh; 9] = [TabCauHinh::Dem, TabCauHinh::Tach, TabCauHinh::MucLuc, TabCauHinh::BocTach, TabCauHinh::XoaGhim, TabCauHinh::KySo, TabCauHinh::ScanCanon, TabCauHinh::Chung, TabCauHinh::KhoDamMay];

    /// Đổi 1 trường của 1 chức năng → chỉ chức năng đó báo đổi; trường giao diện không làm chức năng nào đổi.
    #[test]
    fn doi_mot_truong_chi_bao_dung_chuc_nang() {
        let goc = CauHinh::default();
        let bao = |c: &CauHinh| MOI_TAB.into_iter().filter(|t| khac(*t, &goc, c)).collect::<Vec<_>>();
        assert_eq!(bao(&CauHinh { he_so: [1.0; 8], ..goc.clone() }), [TabCauHinh::Dem]);
        assert_eq!(bao(&CauHinh { mau_ten: "{n}".into(), ..goc.clone() }), [TabCauHinh::Tach]);
        assert_eq!(bao(&CauHinh { muc_luc: CauHinhMucLuc { ghi_de: !goc.muc_luc.ghi_de, ..goc.muc_luc.clone() }, ..goc.clone() }), [TabCauHinh::MucLuc]);
        let mut bt = goc.clone();
        bt.boc_tach.jpeg = bt.boc_tach.jpeg.wrapping_add(1);
        assert_eq!(bao(&bt), [TabCauHinh::BocTach]);
        assert_eq!(bao(&CauHinh { xoa_ghim: CauHinhXoaGhim { lo_10: false, ..Default::default() }, ..goc.clone() }), [TabCauHinh::XoaGhim]);
        assert_eq!(bao(&CauHinh { scan_canon: CauHinhScanCanon { ho_so_chon: 1, ..Default::default() }, ..goc.clone() }), [TabCauHinh::ScanCanon]);
        // Trạng thái giao diện
        assert!(bao(&CauHinh { rong_cot_trai: 999.0, ch_thu_ds: true, xoa_ghim: CauHinhXoaGhim { rong_ds: 400.0, ..Default::default() }, ..goc.clone() }).is_empty());
    }

    /// Thêm trường vào `CauHinh` mà quên xếp vào chức năng / giao diện → không biên dịch (liệt kê đủ, không `..`).
    #[test]
    fn moi_truong_deu_da_xep_loai() {
        let CauHinh {
            // Đếm trang A4
            he_so: _,
            ranh_gioi: _,
            a0_lon: _,
            a0_lon_he_so: _,
            a0_nguong_mm: _,
            // Tách
            quet_trang: _,
            quet_ma: _,
            quet_xoay: _,
            quet_tach: _,
            tu_nghi_tach: _,
            nguong_trang: _,
            nguong_nghi: _,
            loai_ma: _,
            ma_index: _,
            tin_cay_xoay: _,
            dpi_phan_tich: _,
            thu_muc_ra: _,
            mau_ten: _,
            luu_nhan: _,
            nen: _,
            // Mục lục (thư mục ra / mẫu tên / ghi đè) — còn lại là lựa chọn gần nhất của màn
            muc_luc: _,
            boc_tach: _,
            xoa_ghim: _,
            ky_so: _,
            scan_canon: _,
            // Trạng thái giao diện
            rong_cot_trai: _,
            co_anh_hs: _,
            co_anh_vb: _,
            ty_le_vb: _,
            che_do_vb: _,
            an_dong_thu_muc: _,
            ch_cua_so_nho: _,
            ch_thu_ds: _,
            // Giao diện: áp và ghi ngay ở mục Giao diện
            giao_dien: _,
            // Thứ tự ô Trang chủ: sửa ngay ở Trang chủ, không nằm trong hộp Cấu hình
            tc_thu_tu: _,
            tc_so_cot: _,
            // Ô tick ở hộp Kiểm tra cập nhật, không nằm ở trang Cấu hình
            tu_kiem_cap_nhat: _,
            // Đầu ra Tách: sửa ở popup Kết quả tách của màn Tách, không nằm trong hộp Cấu hình
            thu_muc_dich: _,
            ghi_ra: _,
            so_bat_dau: _,
            giu_ten_1vb: _,
            tao_pdf_2_lop: _,
            // Trạng thái nút PDF/A của hộp Xem lớn — màn Tách tự nhớ
            xem_pdfa: _,
            da_chon_dau_ra: _,
        } = CauHinh::default();
    }
}
