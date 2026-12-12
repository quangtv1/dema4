//! Scan Canon ở Trang chủ, menu, Cấu hình và Gần đây.
use egui_kittest::kittest::Queryable;

use super::*;

#[test]
fn bam_o_scan_canon_o_trang_chu_mo_man_dau_khong_con_dang_phat_trien() {
    let mut h = harness_chinh(Man::TrangChu);
    h.run();
    h.get_by_label("Scan Canon").click();
    h.run_steps(3);
    assert_eq!(h.state().man, Man::ScanCanon);
    h.get_by_label("Tùy chỉnh:");
    assert!(h.query_by_role_and_label(egui::accesskit::Role::Label, "Gần đây").is_none(), "Scan Canon thay hàng Đầu vào bằng hàng Máy scan và Tùy chỉnh");
    h.get_by_role_and_label(egui::accesskit::Role::Label, "Hướng dẫn");
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Quét");
    assert!(h.query_by_label("ĐANG PHÁT TRIỂN").is_none());
    assert!(h.query_by_label_contains("để dán đường dẫn").is_none(), "Scan Canon không nhận đường dẫn");
}

#[test]
fn nut_quet_khi_chua_thay_may_khong_lam_gi_va_khong_khoa_menu() {
    let mut h = harness_chinh(Man::ScanCanon);
    h.run();
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Quét").click();
    h.run_steps(3);
    assert_eq!(h.state().man, Man::ScanCanon);
    assert!(!h.state().dang_chay());
}

#[test]
fn man_scan_canon_co_tieu_de_ten_ngan_va_tab_cau_hinh() {
    use crate::chuc_nang::cau_hinh::gui::hop_cau_hinh::TabCauHinh;
    assert_eq!(man_cua(crate::app::trang_chu::ChonChucNang::ScanCanon), Man::ScanCanon);
    assert_eq!(Man::ScanCanon.ten_ngan(), "Scan Canon");
    assert!(Man::ScanCanon.tieu_de().contains("Scan Canon"));
    let mut h = harness_chinh(Man::ScanCanon);
    h.run();
    h.get_by_label("Cấu hình").click();
    h.run();
    let hop = h.state().hop_cau_hinh.as_ref().expect("mở Cấu hình");
    assert_eq!((hop.tab, hop.tu), (TabCauHinh::ScanCanon, "Scan Canon"));
}

#[test]
fn dong_gan_day_scan_canon_mo_man_scan_canon() {
    use crate::giao_dien::gan_day::{ChucNang, MucGanDay, TinhTrang};
    let d = std::env::temp_dir().join(format!("dema4_sc_gd_{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let mut h = harness_chinh(Man::TrangChu);
    h.run();
    let ctx = h.ctx.clone();
    let app = h.state_mut();
    app.gan_day.them(MucGanDay::moi(ChucNang::ScanCanon, d.display().to_string(), TinhTrang { chu: "2 file · 40 trang".into(), ..Default::default() }));
    let i = app.gan_day.ds.iter().position(|m| m.cn == ChucNang::ScanCanon).unwrap();
    app.mo_gan_day(i, &ctx);
    assert_eq!(app.man, Man::ScanCanon);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn luu_xong_bat_o_boc_tach_chuyen_man_va_mo_dung_thu_muc_voi_cac_pdf_moi() {
    let d = std::env::temp_dir().join(format!("dema4_sc_bt_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    for t in ["cu.pdf", "scan_0001.pdf"] {
        crate::chung::thu_nghiem::tao_pdf(&d.join(t), 1);
    }
    let mut h = harness_chinh(Man::ScanCanon);
    h.run();
    // Mặc định Bóc tách đã chọn sẵn loại + profile Mặc định có mô hình; bỏ chọn loại và gỡ mô hình khỏi profile để kiểm nhánh
    // "chưa đủ bước thì không chạy" (và không gọi mạng)
    h.state_mut().boc_tach.loai = None;
    h.state_mut().cfg.boc_tach.ds_profile[0].mo_hinh.clear();
    h.state_mut().scan_canon.mo_boc_tach = Some((d.clone(), vec![d.join("scan_0001.pdf")]));
    h.run_steps(3);
    let app = h.state();
    assert_eq!(app.man, Man::BocTach);
    assert!(app.scan_canon.mo_boc_tach.is_none());
    assert_eq!(app.boc_tach.thu_muc, d.display().to_string());
    // Danh sách quét xong: chưa chọn loại + mô hình thì không chạy, chỉ nhắc
    for _ in 0..100 {
        h.run_steps(1);
        std::thread::sleep(std::time::Duration::from_millis(20));
        if h.state().boc_tach.files.len() == 2 {
            break;
        }
    }
    h.run_steps(2);
    assert_eq!(h.state().boc_tach.files.len(), 2);
    assert!(!h.state().boc_tach.dang_chay());
    h.get_by_label("Chọn loại tài liệu và kiểm tra mô hình của profile rồi bấm Bắt đầu.");
    let _ = std::fs::remove_dir_all(&d);
}
