use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use super::viec_nen::ViecDangChay;
use super::wgpu::backend_wgpu;
use super::*;
use crate::chuc_nang::dem_a4::gui::tests::app_mau;
use crate::chuc_nang::boc_tach::core::mo_hinh::NhaCungCap;

mod boc_tach;
mod chup;
mod giao_dien_hai_mau;
mod ky_so_app;
mod man_dau_boc_tach_xoa_ghim;
mod scan_canon;

#[test]
fn xuat_nhap_phien_chi_o_tach_boc_tach_xoa_ghim_khi_da_mo_thu_muc() {
    let d = std::env::temp_dir().join(format!("dema4_menu_phien_{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let mut app = UngDungChinh::default();
    for man in [Man::TrangChu, Man::Dem, Man::MucLuc] {
        app.man = man;
        assert!(app.thu_muc_phien().is_none());
    }
    app.man = Man::BocTach;
    assert!(app.thu_muc_phien().is_none(), "chưa chọn thư mục");
    app.boc_tach.thu_muc = d.display().to_string();
    assert_eq!(app.thu_muc_phien(), Some(d.clone()));
    app.man = Man::XoaGhim;
    assert!(app.thu_muc_phien().is_none(), "Xóa ghim chưa mở thư mục");
    app.xoa_ghim.thu_muc = Some(d.clone());
    assert_eq!(app.thu_muc_phien(), Some(d.clone()));
    app.man = Man::Tach;
    app.tach.thu_muc = d.join("khong_co").display().to_string();
    assert!(app.thu_muc_phien().is_none(), "thư mục không tồn tại");
    assert_eq!(ViecDangChay { phien: true, ..Default::default() }.mo_ta().as_deref(), Some("xuất / nhập phiên làm việc — chờ xong"), "đang xuất / nhập → khoá menu, đóng app thì hỏi");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn dong_app_hoi_khi_bat_ky_chuc_nang_nao_dang_chay() {
    let khong = ViecDangChay::default();
    assert_eq!(khong.mo_ta(), None, "không chạy gì → đóng luôn");
    let boc = ViecDangChay { boc_tach: Some((12, 40)), ..Default::default() };
    assert_eq!(boc.mo_ta().as_deref(), Some("bóc tách 12/40 file — file đang đọc dở sẽ mất, lượt gọi mô hình đã tốn"));
    assert_eq!(ViecDangChay { dem: true, ..Default::default() }.mo_ta().as_deref(), Some("đếm trang"));
    assert_eq!(ViecDangChay { muc_luc: true, ..Default::default() }.mo_ta().as_deref(), Some("sinh mục lục"));
    assert_eq!(ViecDangChay { ky_so: true, ..Default::default() }.mo_ta().as_deref(), Some("ký số — file đang ký dở không ghi"));
    assert_eq!(ViecDangChay { tach: true, ..Default::default() }.mo_ta().as_deref(), Some("tách văn bản"));
    assert_eq!(ViecDangChay { phan_tich: true, ..Default::default() }.mo_ta().as_deref(), Some("phân tích"));
}

#[test]
fn windows_khong_do_vulkan_tru_khi_ep_bang_bien_moi_truong() {
    use eframe::wgpu::Backends;
    let w = backend_wgpu(true, None);
    assert!(!w.contains(Backends::VULKAN), "driver Vulkan Intel cũ crash khi bị dò");
    assert!(w.contains(Backends::DX12) && w.contains(Backends::GL));
    assert_eq!(backend_wgpu(true, Some("  ")), w, "biến rỗng = mặc định");
    assert_eq!(backend_wgpu(true, Some("vulkan")), Backends::VULKAN, "WGPU_BACKEND vẫn ép được để chẩn đoán");
    assert_eq!(backend_wgpu(true, Some("gl")), Backends::GL);
    assert_eq!(backend_wgpu(false, None), Backends::PRIMARY | Backends::GL, "macOS / Linux giữ như cũ");
}

/// Lưu Cấu hình › Đếm → màn Đếm tính lại Quy A4 theo hệ số mới
#[test]
fn luu_cau_hinh_cap_nhat_quy_a4_man_dem() {
    let mut app = UngDungChinh { dem: app_mau("1/1\t/a/x.pdf => trang: 1\t842.0\t1191.0\tDoc\tA3\t300\t\t-"), ..Default::default() };
    let mut cfg = crate::chung::cau_hinh::CauHinh::default();
    app.ap_cau_hinh(cfg.clone(), false);
    assert_eq!(app.dem.quy_a4_hien_tai(), Some(2.0));
    cfg.he_so[3] = 5.0;
    app.ap_cau_hinh(cfg, false);
    assert_eq!(app.dem.quy_a4_hien_tai(), Some(5.0));
}

fn harness_chinh(man: Man) -> egui_kittest::Harness<'static, UngDungChinh> {
    egui_kittest::Harness::builder().with_size(egui::vec2(1100.0, 700.0)).build_eframe(move |cc| {
        cai_giao_dien(&cc.egui_ctx);
        UngDungChinh { man, cfg: crate::chung::cau_hinh::CauHinh::default(), ..Default::default() }
    })
}

/// Hết lượt Đếm: popup Liên hệ Sao Mai (lý do, mã máy), không đếm; Sao Mai nâng hạn → Kiểm tra lại thì đếm luôn.
#[test]
fn het_luot_dem_hien_popup_kiem_tra_lai_thi_dem() {
    use egui_kittest::kittest::Queryable;
    let goc = std::env::temp_dir().join(format!("dema4_het_luot_dem_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&goc);
    std::fs::create_dir_all(&goc).unwrap();
    crate::chung::thu_nghiem::tao_pdf(&goc.join("a.pdf"), 1);
    let kho = Arc::new(crate::chung::tram::KhoGia::moi(0));
    let kt = crate::chung::license::KiemTra::gia(kho.clone());
    kt.mo_app();
    kt.moc().recv().unwrap();
    let ma = kt.ma_may().to_string();
    let tm = goc.display().to_string();
    let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1100.0, 700.0)).build_eframe(move |cc| {
        cai_giao_dien(&cc.egui_ctx);
        let mut app = UngDungChinh { man: Man::Dem, cfg: crate::chung::cau_hinh::CauHinh::default(), ..Default::default() };
        app.dem.license = kt.clone();
        app.dem.thu_muc = tm.clone();
        app
    });
    h.run();
    // Nút Đếm ở thanh chọn thư mục (nút đầu tiên có nhãn "Đếm")
    h.get_all_by_label("Đếm").next().unwrap().click();
    h.run();
    h.get_by_label(crate::giao_dien::hop_license::HUONG_DAN);
    h.get_by_label(&ma);
    h.get_by_label(crate::giao_dien::hop_license::DIEN_THOAI);
    assert!(h.state().dem.dang_dem.is_none(), "hết lượt: không chạy đếm");
    *kho.han.lock().unwrap() = 5;
    h.get_by_label("Kiểm tra lại").click();
    let bat_dau = Instant::now();
    while h.state().dem.hop_license.is_some() {
        assert!(bat_dau.elapsed() < Duration::from_secs(20), "Kiểm tra lại không xong");
        std::thread::sleep(Duration::from_millis(20));
        // Khi được cấp lượt, luồng đếm nền chạy và bảng vẽ lại mỗi khung hình: chờ theo từng khung, không đợi "hết vẽ lại"
        h.step();
    }
    assert!(h.state().dem.dang_dem.is_some() || h.state().dem.thong_bao.is_some(), "được cấp lượt → đếm chạy luôn");
    let _ = std::fs::remove_dir_all(&goc);
}

/// Làm tiếp gần đây: rời màn Tách (đã Phân tích) → dòng Tách lên đầu, đúng tình trạng; bấm dòng Tách ở Trang chủ →
/// về màn Tách và mở lại thư mục; bấm dòng Bóc tách → đúng thư mục + loại tài liệu + tab Kết quả; thư mục mất → không mở.
#[test]
fn lam_tiep_gan_day_ghi_khi_roi_man_va_mo_lai_dung_cho() {
    use crate::giao_dien::gan_day::{ChucNang, MucGanDay, TinhTrang};
    let goc = std::env::temp_dir().join(format!("dema4_gan_day_app_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&goc);
    std::fs::create_dir_all(&goc).unwrap();
    crate::chung::thu_nghiem::tao_pdf(&goc.join("a.pdf"), 2);
    let _ = std::fs::remove_dir_all(crate::chung::du_lieu_an::thu_muc_an(&goc));
    let mut h = harness_chinh(Man::Tach);
    h.state_mut().cfg.quet_ma = false;
    h.state_mut().cfg.quet_xoay = false;
    h.state_mut().tach.mo_tu_gan_day(&goc.display().to_string());
    let t = Instant::now();
    while h.state().tach.muc_gan_day().is_none() || h.state().tach.dang_chay() {
        assert!(t.elapsed() < Duration::from_secs(30), "không mở được thư mục");
        std::thread::sleep(Duration::from_millis(20));
        h.run_steps(2);
    }
    h.state_mut().chuyen_man(Man::TrangChu);
    let m = h.state().gan_day.ds[0].clone();
    assert_eq!((m.cn, Path::new(&m.duong_dan) == goc, m.tinh.tong), (ChucNang::Tach, true, 1), "dòng Tách đứng đầu: {m:?}");
    assert!(m.tinh.chu.contains("hồ sơ"), "{}", m.tinh.chu);
    // Dòng Bóc tách: loại đầu tiên của danh sách có sẵn
    let loai = crate::chuc_nang::boc_tach::core::loai_tai_lieu::doc(&crate::chuc_nang::boc_tach::core::loai_tai_lieu::file_mac_dinh())[0].ten.clone();
    let mut bt = MucGanDay::moi(ChucNang::BocTach, goc.display().to_string(), TinhTrang::default());
    bt.loai = Some(loai.clone());
    h.state_mut().gan_day.them(bt);
    h.state_mut().gan_day.them(MucGanDay::moi(ChucNang::Dem, "/khong/co/HS", TinhTrang::default()));
    let t = Instant::now();
    while !h.state().gan_day.mat(0) {
        assert!(t.elapsed() < Duration::from_secs(5), "chưa kiểm xong thư mục mất");
        std::thread::sleep(Duration::from_millis(10));
        h.run_steps(1);
    }
    let ctx = h.ctx.clone();
    h.state_mut().mo_gan_day(0, &ctx);
    assert_eq!(h.state().man, Man::TrangChu, "thư mục không còn → không chuyển màn");
    h.state_mut().mo_gan_day(1, &ctx);
    // Bóc tách mở thư mục ở khung hình kế (qua hàng chờ mở từ ngoài)
    let t = Instant::now();
    while h.state().boc_tach.thu_muc.is_empty() {
        assert!(t.elapsed() < Duration::from_secs(5), "Bóc tách chưa mở thư mục từ Gần đây");
        h.run_steps(1);
    }
    let s = h.state();
    assert_eq!((s.man, s.boc_tach.thu_muc.as_str(), s.boc_tach.loai_chon().map(|l| l.ten.clone()), s.boc_tach.tab == crate::chuc_nang::boc_tach::gui::Tab::KetQua), (Man::BocTach, goc.to_str().unwrap(), Some(loai), true));
    assert_eq!(s.gan_day.ds[0].cn, ChucNang::BocTach, "dòng vừa mở lên đầu");
    h.state_mut().gan_day.xoa_het();
    let _ = std::fs::remove_dir_all(crate::chung::du_lieu_an::thu_muc_an(&goc));
    let _ = std::fs::remove_dir_all(&goc);
}

/// Màn Tách: chưa chọn thư mục → giới thiệu; chọn thư mục → bỏ giới thiệu, hiện số hồ sơ + nút Phân tích.
#[test]
fn chon_thu_muc_tach_bo_gioi_thieu() {
    use egui_kittest::kittest::Queryable;
    let goc = std::env::temp_dir().join(format!("dema4_bo_gioi_thieu_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&goc);
    std::fs::create_dir_all(goc.join("con")).unwrap();
    for f in ["a.pdf", "b.pdf", "con/c.pdf"] {
        std::fs::write(goc.join(f), b"%PDF-1.4").unwrap();
    }
    let mut h = harness_chinh(Man::Tach);
    h.run();
    h.get_by_role_and_label(egui::accesskit::Role::Label, "Duyệt nhãn");
    h.get_by_role_and_label(egui::accesskit::Role::Label, "Gần đây");
    h.state_mut().tach.thu_muc = goc.display().to_string();
    let bat_dau = Instant::now();
    while h.query_by_label("3 hồ sơ PDF — bấm Phân tích để xem trang và gắn nhãn").is_none() {
        assert!(bat_dau.elapsed() < Duration::from_secs(5), "không hiện số hồ sơ");
        std::thread::sleep(Duration::from_millis(20));
        h.run_steps(2); // đang đọc danh sách: app tự vẽ lại liên tục
    }
    assert!(h.query_by_label("Duyệt nhãn").is_none() && h.query_by_role_and_label(egui::accesskit::Role::Label, "Gần đây").is_none(), "đã chọn thư mục → bỏ màn đầu");
    h.get_by_label("Thư mục hồ sơ PDF:");
    assert_eq!(h.get_all_by_label("Phân tích").count(), 2, "nút Phân tích ở thanh thư mục + ở khung gợi ý");
    let _ = std::fs::remove_dir_all(&goc);
}

/// Tệp tin › Đóng thư mục ở Tách: mở thư mục rồi đóng thì về màn đầu; chưa mở thư mục thì mục bị tắt.
#[test]
fn tep_tin_dong_thu_muc_tach_ve_man_dau() {
    use egui::accesskit::Role;
    use egui_kittest::kittest::{NodeT, Queryable};
    let goc = std::env::temp_dir().join(format!("dema4_dong_tm_tach_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&goc);
    std::fs::create_dir_all(&goc).unwrap();
    std::fs::write(goc.join("a.pdf"), b"%PDF-1.4").unwrap();
    let mut h = harness_chinh(Man::Tach);
    h.run();
    // Rê chuột vào "Tệp tin" là menu sổ xuống (như người dùng)
    let mo_menu = |h: &mut egui_kittest::Harness<'static, UngDungChinh>| {
        h.get_by_label("Tệp tin").hover();
        h.run_steps(3);
    };
    mo_menu(&mut h);
    assert!(h.get_by_role_and_label(Role::MenuItem, "Đóng thư mục").accesskit_node().is_disabled(), "chưa mở thư mục: mục tắt");
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    h.state_mut().tach.thu_muc = goc.display().to_string();
    let bat_dau = Instant::now();
    while h.query_by_label("Thư mục hồ sơ PDF:").is_none() {
        assert!(bat_dau.elapsed() < Duration::from_secs(5), "không vào màn làm việc");
        std::thread::sleep(Duration::from_millis(20));
        h.run_steps(2);
    }
    assert!(!h.state().tach.man_dau());
    mo_menu(&mut h);
    h.get_by_role_and_label(Role::MenuItem, "Đóng thư mục").click();
    h.run_steps(3);
    assert!(h.state().tach.man_dau(), "đóng thư mục → về màn đầu");
    assert!(h.state().tach.thu_muc.is_empty());
    let _ = std::fs::remove_dir_all(&goc);
}

/// Menu Chức năng 3 mục đổi màn; F1 mở Hướng dẫn đúng tab của màn đang dùng; Đóng tắt hộp.
#[test]
fn menu_chuc_nang_doi_man_va_f1_mo_huong_dan() {
    use egui::accesskit::Role;
    use egui_kittest::kittest::Queryable;
    let mut h = harness_chinh(Man::Dem);
    h.run();
    h.get_by_label("Chức năng").click();
    h.run();
    for ten in ["Đếm trang A4", "Tách văn bản", "Ký số"] {
        h.get_by_role_and_label(egui::Role::MenuItem, ten);
    }
    h.get_by_role_and_label(egui::Role::MenuItem, "Tách văn bản").click();
    h.run();
    assert_eq!(h.state().man, Man::Tach);
    h.get_by_role_and_label(egui::accesskit::Role::Label, "Gần đây");
    h.get_by_role_and_label(Role::Label, "Hướng dẫn");
    assert!(h.query_by_label("Thư mục hồ sơ PDF:").is_none(), "màn đầu: chưa có ô đường dẫn của màn làm việc");
    h.key_press(egui::Key::F1);
    h.run();
    assert!(matches!(h.state().tro_giup, Some(crate::app::tro_giup::HopTroGiup::HuongDan(crate::app::tro_giup::TabHuongDan::Tach))));
    // Hộp mẫu Red Hat có nút ✕ ở đầu và nút "Đóng" ở chân, cùng tên trợ năng: bấm nút ở chân
    h.get_all_by_label("Đóng").last().unwrap().click();
    h.run();
    assert!(h.state().tro_giup.is_none());
    h.get_by_label("Chức năng").click();
    h.run();
    h.get_by_role_and_label(Role::MenuItem, "Sinh mục lục").click();
    h.run();
    assert_eq!(h.state().man, Man::MucLuc);
    h.get_by_role_and_label(egui::accesskit::Role::Label, "Gần đây");
    assert!(h.query_by_label("File biên mục:").is_none(), "màn đầu: chưa có ô đường dẫn của màn làm việc");
    h.key_press(egui::Key::F1);
    h.run();
    assert!(matches!(h.state().tro_giup, Some(crate::app::tro_giup::HopTroGiup::HuongDan(crate::app::tro_giup::TabHuongDan::MucLuc))));
    h.get_all_by_label("Đóng").last().unwrap().click();
    h.run();
    h.get_by_label("Chức năng").click();
    h.run();
    h.get_by_role_and_label(Role::MenuItem, "Ký số").click();
    h.run();
    assert_eq!(h.state().man, Man::Ky);
    h.get_by_role_and_label(egui::accesskit::Role::Label, "Gần đây");
    assert!(h.query_by_label_contains("Chức năng đang phát triển").is_none(), "Ký số là chức năng thật, không còn ô đang phát triển");
    h.key_press(egui::Key::F1);
    h.run();
    assert!(matches!(h.state().tro_giup, Some(crate::app::tro_giup::HopTroGiup::HuongDan(crate::app::tro_giup::TabHuongDan::KySo))));
    h.get_all_by_label("Đóng").last().unwrap().click();
    h.run();
    h.get_by_label("Chức năng").click();
    h.run();
    h.get_by_role_and_label(Role::MenuItem, "Đóng gói SIP").click();
    h.run();
    assert_eq!(h.state().man, Man::Aip);
    h.get_by_role_and_label(egui::accesskit::Role::Label, "Gần đây");
    h.get_by_role_and_label(Role::Button, crate::giao_dien::man_dau::NUT_EXCEL_MAU);
    assert!(h.query_by_label("Chức năng này chưa dùng được").is_none(), "Đóng gói SIP là chức năng thật");
    h.key_press(egui::Key::F1);
    h.run();
    assert!(matches!(h.state().tro_giup, Some(crate::app::tro_giup::HopTroGiup::HuongDan(crate::app::tro_giup::TabHuongDan::DongGoi))));
}

/// Đang phân tích: khoá menu Chức năng + Cấu hình; nút Dừng vẫn bấm được.
#[test]
fn menu_khoa_khi_dang_phan_tich_nut_dung_van_bam_duoc() {
    use egui_kittest::kittest::{NodeT, Queryable};
    let mut h = harness_chinh(Man::Tach);
    h.state_mut().tach.thu_muc = "/x".into();
    h.run();
    assert!(!h.get_by_label("Chức năng").accesskit_node().is_disabled());
    h.state_mut().tach.gia_dang_chay();
    h.run_steps(4); // vạch đang đọc chạy liên tục, không "lặng"
    assert!(h.get_by_label("Chức năng").accesskit_node().is_disabled());
    assert!(h.get_by_label("Cấu hình").accesskit_node().is_disabled());
    assert!(!h.get_by_label("Dừng").accesskit_node().is_disabled());
    assert!(h.query_by_label("Phân tích").is_none());
}

/// Trang Cấu hình: mở đúng chức năng của màn; thay đổi → chấm / nhãn chưa lưu; ô sai khoá Lưu; Huỷ thay đổi trả
/// bản cũ; Quay lại đóng không đổi cấu hình.
#[test]
fn cau_hinh_huy_va_o_sai_khoa_luu() {
    use crate::chuc_nang::cau_hinh::gui::hop_cau_hinh::TabCauHinh;
    use egui_kittest::kittest::{NodeT, Queryable};
    let mut h = harness_chinh(Man::Tach);
    h.run();
    h.get_by_label("Cấu hình").click();
    h.run();
    assert_eq!(h.state().hop_cau_hinh.as_ref().map(|x| x.tab), Some(TabCauHinh::Tach));
    assert!(h.get_by_label("Lưu").accesskit_node().is_disabled(), "chưa đổi gì → Lưu mờ");
    h.state_mut().hop_cau_hinh.as_mut().unwrap().nhap.mau_ten = "{hoso}".into();
    h.run();
    assert_eq!(h.state().hop_cau_hinh.as_ref().unwrap().ds_doi(), [TabCauHinh::Tach]);
    h.get_by_label("Chưa lưu");
    assert!(h.get_by_label("Lưu").accesskit_node().is_disabled(), "mẫu tên thiếu {{n}} → khoá Lưu");
    h.get_by_label_contains("Mẫu phải có");
    h.get_by_label("Huỷ thay đổi").click();
    h.run();
    assert!(h.state().hop_cau_hinh.as_ref().unwrap().ds_doi().is_empty());
    h.get_by_label("Quay lại").click();
    h.run();
    assert!(h.state().hop_cau_hinh.is_none());
    assert_eq!(h.state().cfg.mau_ten, "{hoso}.{n}");
}

/// Còn thay đổi mà rời trang (Esc / Quay lại) → hỏi; Ở lại giữ trang; Không lưu đóng, cấu hình không đổi; Lưu ở lại trang.
#[test]
fn cau_hinh_hoi_khi_roi_va_luu_o_lai_trang() {
    use egui_kittest::kittest::Queryable;
    let mut h = harness_chinh(Man::Dem);
    h.run();
    h.get_by_label("Cấu hình").click();
    h.run();
    h.state_mut().hop_cau_hinh.as_mut().unwrap().nhap.xoa_ghim.lo_10 = false;
    h.run();
    h.key_press(egui::Key::Escape);
    h.run();
    h.get_by_label("Ở lại").click();
    h.run();
    assert!(h.state().hop_cau_hinh.is_some());
    h.get_by_label("Lưu").click();
    h.run();
    assert!(h.state().hop_cau_hinh.as_ref().is_some_and(|x| x.ds_doi().is_empty()), "Lưu không đóng trang");
    assert!(!h.state().cfg.xoa_ghim.lo_10);
    h.state_mut().hop_cau_hinh.as_mut().unwrap().nhap.xoa_ghim.lo_10 = true;
    h.run();
    h.get_by_label("Quay lại").click();
    h.run();
    h.get_by_label("Không lưu").click();
    h.run();
    assert!(h.state().hop_cau_hinh.is_none());
    assert!(!h.state().cfg.xoa_ghim.lo_10, "Không lưu → giữ bản đã lưu");
}

/// Chỉ xem từng mục (không sửa gì) → không mục nào báo chưa lưu; Quay lại đóng ngay, không hỏi.
#[test]
fn cau_hinh_xem_khong_sua_quay_lai_khong_hoi() {
    use crate::chuc_nang::cau_hinh::gui::hop_cau_hinh::TabCauHinh;
    use egui_kittest::kittest::Queryable;
    for man in [Man::Tach, Man::XoaGhim, Man::BocTach, Man::ScanCanon] {
        let mut h = harness_chinh(man);
        h.run();
        h.get_by_label("Cấu hình").click();
        h.run();
        for t in TabCauHinh::CHUC_NANG.into_iter().chain([TabCauHinh::KhoDamMay, TabCauHinh::Chung]) {
            h.get_by_role_and_label(egui::accesskit::Role::Tab, t.ten()).click();
            h.run_steps(3);
            let ds = h.state().hop_cau_hinh.as_ref().unwrap().ds_doi();
            assert!(ds.is_empty(), "{man:?}: xem mục {} → báo đổi {ds:?}", t.ten());
        }
        h.get_by_label("Quay lại").click();
        h.run();
        assert!(h.state().hop_cau_hinh.is_none(), "{man:?}: không đổi gì → đóng ngay");
    }
}

/// Mở từ từng màn → đúng chức năng; "Quay lại <màn>".
#[test]
fn cau_hinh_mo_dung_chuc_nang_cua_man() {
    use crate::chuc_nang::cau_hinh::gui::hop_cau_hinh::TabCauHinh;
    use egui_kittest::kittest::Queryable;
    for (man, tab) in [(Man::TrangChu, TabCauHinh::Dem), (Man::Dem, TabCauHinh::Dem), (Man::Tach, TabCauHinh::Tach), (Man::MucLuc, TabCauHinh::MucLuc), (Man::BocTach, TabCauHinh::BocTach), (Man::XoaGhim, TabCauHinh::XoaGhim), (Man::ScanCanon, TabCauHinh::ScanCanon)] {
        let mut h = harness_chinh(man);
        h.run();
        // Trang chủ có thêm nút "Cấu hình" ở tấm đầu; nút trên thanh menu đứng trước
        h.get_all_by_label("Cấu hình").next().expect("nút Cấu hình").click();
        h.run();
        let hop = h.state().hop_cau_hinh.as_ref().expect("mở Cấu hình");
        assert_eq!((hop.tab, hop.tu), (tab, man.ten_ngan()), "{man:?}");
    }
}

/// Ctrl+M / Ctrl+B đổi dạng hiển thị và nhớ vào cấu hình ngay; nút Quay lại (cột trái, cả khi thu gọn) đóng trang cửa sổ thu nhỏ.
#[test]
fn cau_hinh_cua_so_nho_va_thu_sidebar_nho_vao_cau_hinh() {
    use egui_kittest::kittest::Queryable;
    let mut h = harness_chinh(Man::Tach);
    h.run();
    h.get_by_label("Cấu hình").click();
    h.run();
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::M);
    h.run();
    assert!(h.state().hop_cau_hinh.as_ref().unwrap().cua_so_nho);
    assert!(h.state().cfg.ch_cua_so_nho, "nhớ ngay, không cần Lưu");
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::B);
    h.run();
    assert!(h.state().cfg.ch_thu_ds);
    h.get_by_label("Quay lại").click();
    h.run();
    assert!(h.state().hop_cau_hinh.is_none());
}

/// Cửa sổ thấp (980×600) hay mặc định: nút Lưu / Huỷ thay đổi trên tiêu đề vẫn nằm trong cửa sổ, cả 2 dạng hiển thị.
#[test]
fn cau_hinh_khong_tran_cua_so() {
    use egui_kittest::kittest::Queryable;
    for nho in [false, true] {
        for (rong, cao) in [(980.0, 600.0), (1100.0, 720.0), (800.0, 420.0)] {
            let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(rong, cao)).build_eframe(move |cc| {
                cai_giao_dien(&cc.egui_ctx);
                UngDungChinh { man: Man::Dem, cfg: crate::chung::cau_hinh::CauHinh { ch_cua_so_nho: nho, ..Default::default() }, ..Default::default() }
            });
            h.run();
            h.get_by_label("Cấu hình").click();
            h.run();
            for tab in ["Đếm trang A4", "Tách văn bản", "Bóc tách dữ liệu"] {
                h.get_by_role_and_label(egui::accesskit::Role::Tab, tab).click();
                h.run();
                for nut in ["Lưu", "Huỷ thay đổi"] {
                    let r = h.get_by_label(nut).rect();
                    assert!(r.min.y >= 0.0 && r.max.y <= cao && r.max.x <= rong, "{rong}×{cao} nhỏ={nho} {tab}: nút {nut} tràn ({r:?})");
                }
            }
        }
    }
}

/// Chụp màn Sinh mục lục (fixture trong repo): mở đầu, tab Mẫu, đang sửa nguồn, tab Kết quả, popup đã sinh.
/// Mở app vào Trang chủ; bấm ô chức năng vào màn đầu; bấm "Trang chủ" ở thanh đáy → về Trang chủ.
#[test]
fn thanh_day_trang_chu_ve_trang_chu_tu_man_dau() {
    use egui::accesskit::Role;
    use egui_kittest::kittest::Queryable;
    let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1240.0, 820.0)).build_eframe(|cc| {
        cai_giao_dien(&cc.egui_ctx);
        UngDungChinh { cfg: crate::chung::cau_hinh::CauHinh::default(), muc_luc: crate::chuc_nang::muc_luc::gui::ManMucLuc::tu_cau_hinh(&Default::default()), ..Default::default() }
    });
    h.run();
    assert_eq!(h.state().man, Man::TrangChu);
    h.get_by_label("Đếm trang A4").click();
    h.run();
    assert_eq!(h.state().man, Man::Dem);
    h.get_by_role_and_label(Role::Link, "Trang chủ").click();
    // Logo Sao Mai động ở Trang chủ luôn xin vẽ lại → chạy số bước cố định
    h.run_steps(4);
    assert_eq!(h.state().man, Man::TrangChu, "thanh đáy → Trang chủ");
}

/// Thư mục 3 PDF tổng hợp + máy chủ giả trả lần lượt `phan_hoi` (nội dung JSON hoặc mã lỗi).
fn boc_tach_thu(ten: &str, phan_hoi: Vec<Result<&str, u16>>) -> (PathBuf, crate::chung::cau_hinh::CauHinh) {
    // Thư mục nguồn tên "Van_ban" trong thư mục tạm riêng → Excel "Van_ban_boc_tach.xlsx" như dùng thật
    let goc = std::env::temp_dir().join(format!("dema4_bt_{ten}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&goc);
    let d = goc.join("Van_ban");
    std::fs::create_dir_all(&d).unwrap();
    for (f, n) in [("VB01.pdf", 4), ("VB02.pdf", 2), ("VB03.pdf", 3)] {
        crate::chung::thu_nghiem::tao_pdf(&d.join(f), n);
    }
    let ph = phan_hoi
        .into_iter()
        .map(|p| match p {
            Ok(s) => (200, vec![], serde_json::json!({ "choices": [{ "message": { "content": s }, "finish_reason": "stop" }] }).to_string()),
            Err(ma) => (ma, vec![], serde_json::json!({ "error": { "message": "lỗi máy chủ" } }).to_string()),
        })
        .collect();
    let (dc, _n) = crate::chuc_nang::boc_tach::core::mo_hinh::tests::may_chu_gia(ph);
    let mut cfg = crate::chung::cau_hinh::CauHinh::default();
    // Màn chạy theo profile "Mặc định" + mô hình trong Kho: đặt máy chủ giả vào mô hình Nội bộ của Kho
    let kho = cfg.boc_tach.ds_mo_hinh.iter_mut().find(|m| m.ma == NhaCungCap::NoiBo.ma()).expect("Kho có mô hình Nội bộ");
    (kho.dia_chi, kho.model) = (dc, "5CD-AI/Vintern-1B-v3_5".into());
    // Mỗi file 1 yêu cầu, chạy lần lượt (1 luồng) để máy giả trả đúng thứ tự: file thứ k nhận phản hồi thứ k
    cfg.boc_tach.ds_profile[0].mo_hinh[0].gioi_han.song_song = Some(1);
    (d, cfg)
}

/// Kết quả 1 yêu cầu đọc 1 file (mỗi file 1 yêu cầu: PDF cả file hoặc ảnh 1 trang, đủ mọi trường).
const BT_FILE: &str = r#"{"loai_van_ban": "Tờ trình", "so_ky_hieu": "15/TTr-TCKH", "ngay_thang": "20/01/2015", "tac_gia": "Phòng A", "trich_yeu": "Dự toán", "nguoi_ky": "Trần Thị B"}"#;

/// Chờ tối đa ~15 s (chạy cả bộ test song song thì máy giả mô hình trả chậm hơn nhiều so với chạy lẻ).
fn cho_boc_tach(h: &mut egui_kittest::Harness<'_, UngDungChinh>, xong: impl Fn(&UngDungChinh) -> bool) {
    for _ in 0..750 {
        h.run_steps(1);
        if xong(h.state()) {
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("quá thời gian chờ");
}

/// Lưu Cấu hình giữ thứ tự ô Trang chủ đang có, không ghi đè bằng bản cũ trong hộp.
#[test]
fn luu_cau_hinh_giu_thu_tu_o_trang_chu() {
    use crate::chuc_nang::cau_hinh::gui::hop_cau_hinh::{HopCauHinh, TabCauHinh};
    use crate::chuc_nang::cau_hinh::gui::khung::KetQuaTrang;
    let mut app = UngDungChinh { cfg: crate::chung::cau_hinh::CauHinh::default(), ..Default::default() };
    app.hop_cau_hinh = Some(HopCauHinh::moi(&app.cfg, TabCauHinh::Dem));
    // Sắp xếp ở Trang chủ sau khi hộp đã mở
    app.cfg.tc_thu_tu = vec!["xoa_ghim".into(), "dem".into()];
    app.sau_cau_hinh(KetQuaTrang::Luu(crate::chung::cau_hinh::CauHinh::default()));
    assert_eq!(app.cfg.tc_thu_tu, ["xoa_ghim", "dem"]);
}

/// Đổi thứ tự ô ở Trang chủ thì danh sách menu Chức năng đổi theo (không có mục "Trang chủ", không có ô chưa có màn).
#[test]
fn doi_thu_tu_o_thi_menu_chuc_nang_doi_theo() {
    use egui_kittest::kittest::Queryable;
    const MUC: [&str; 9] = ["Đếm trang A4", "Tách văn bản", "Sinh mục lục", "Bóc tách dữ liệu", "Xóa ghim", "Đổi tên (Bàn giao)", "Ký số", "Đóng gói SIP", "Scan Canon"];
    fn thu_tu_menu(h: &mut egui_kittest::Harness<'static, UngDungChinh>) -> Vec<&'static str> {
        h.get_by_label("Chức năng").click();
        h.run_steps(4);
        let mut ds: Vec<(f32, &'static str)> = MUC.iter().map(|t| (h.get_by_role_and_label(egui::Role::MenuItem, t).rect().top(), *t)).collect();
        assert!(h.query_by_role_and_label(egui::Role::MenuItem, "Nhaplieu.com").is_none());
        assert!(h.query_by_role_and_label(egui::Role::MenuItem, "Trang chủ").is_none(), "về Trang chủ bằng nút nhà đầu thanh, menu không có mục này");
        h.key_press(egui::Key::Escape);
        h.run_steps(4);
        ds.sort_by(|a, b| a.0.total_cmp(&b.0));
        ds.into_iter().map(|(_, t)| t).collect()
    }
    // Logo Sao Mai động của Trang chủ luôn xin vẽ lại: chạy số bước cố định
    let mut h = harness_chinh(Man::TrangChu);
    h.run_steps(4);
    assert_eq!(thu_tu_menu(&mut h), MUC, "mặc định theo thứ tự ô gốc");
    h.get_by_label("Sắp xếp chức năng").click();
    h.run_steps(4);
    h.get_by_label("Xóa ghim").focus();
    h.run_steps(4);
    for _ in 0..4 {
        h.key_press(egui::Key::ArrowLeft);
        h.run_steps(4);
    }
    assert_eq!(h.state().cfg.tc_thu_tu.first().map(String::as_str), Some("xoa_ghim"));
    h.get_by_label("Xong").click();
    h.run_steps(4);
    let ds = thu_tu_menu(&mut h);
    assert_eq!(ds[..2], ["Xóa ghim", "Đếm trang A4"]);
    assert_eq!(ds.len(), 9);
}

/// Thư mục tạm có 1 PDF và 1 file CSV biên mục, dùng làm đầu vào thật cho các màn đầu.
fn dau_vao_tam(ten: &str) -> (PathBuf, PathBuf) {
    let goc = std::env::temp_dir().join(format!("dema4_man_dau_{ten}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&goc);
    std::fs::create_dir_all(&goc).unwrap();
    crate::chung::thu_nghiem::tao_pdf(&goc.join("a.pdf"), 1);
    let csv = goc.join("bien_muc.csv");
    std::fs::write(&csv, "ho_so,ten\nHS1,Văn bản 1\n").unwrap();
    (goc, csv)
}

/// Nhãn chỉ có ở màn làm việc của từng chức năng có màn đầu: ô đường dẫn (Đếm, Tách, Mục lục), nút thu gọn thanh công cụ
/// (Xóa ghim, không có ô đường dẫn). Bóc tách không có màn đầu (luôn là màn làm việc): nút Bắt đầu có ở cả hai trạng thái.
const O_DUONG_DAN: [(Man, &str); 5] = [
    (Man::Dem, "Thư mục PDF:"),
    (Man::Tach, "Thư mục hồ sơ PDF:"),
    (Man::MucLuc, "File biên mục:"),
    (Man::BocTach, "Bắt đầu"),
    (Man::XoaGhim, "Thu gọn / mở thanh công cụ"),
];

fn mo_dau_vao(h: &mut egui_kittest::Harness<'_, UngDungChinh>, man: Man, goc: &Path, csv: &Path) {
    let ctx = h.ctx.clone();
    let s = h.state_mut();
    let ok = match man {
        Man::Dem => s.dem.mo_duong_dan(goc.to_path_buf(), &ctx),
        Man::Tach => s.tach.mo_duong_dan(goc.to_path_buf()),
        Man::BocTach => s.boc_tach.mo_duong_dan(goc.to_path_buf(), &ctx),
        Man::XoaGhim => s.xoa_ghim.mo_duong_dan(goc.to_path_buf()),
        _ => s.muc_luc.mo_duong_dan(csv.to_path_buf(), &ctx),
    };
    assert!(ok, "{man:?} phải nhận đường dẫn đúng loại");
}

/// Đếm, Tách, Mục lục, Bóc tách, Xóa ghim: chưa có đầu vào → màn đầu (Đầu vào, Cách làm, thanh đáy), không có ô của màn làm việc; có đầu vào
/// → màn làm việc; mở sai loại thì không mở.
#[test]
fn man_dau_moi_chuc_nang_roi_vao_man_lam_viec_khi_co_dau_vao() {
    use egui::accesskit::Role;
    use egui_kittest::kittest::Queryable;
    let (goc, csv) = dau_vao_tam("roi");
    for (man, o) in O_DUONG_DAN.into_iter().filter(|(m, _)| *m != Man::BocTach) {
        let mut h = harness_chinh(man);
        h.run();
        h.get_by_role_and_label(egui::accesskit::Role::Label, "Gần đây");
        h.get_by_role_and_label(Role::Label, "Hướng dẫn");
        h.get_by_role_and_label(Role::Link, "Trang chủ");
        assert!(h.query_by_label(o).is_none(), "{man:?}: màn đầu không có ô {o}");
        let ctx = h.ctx.clone();
        let sai = match man {
            Man::MucLuc => h.state_mut().muc_luc.mo_duong_dan(goc.clone(), &ctx),
            Man::Dem => h.state_mut().dem.mo_duong_dan(csv.clone(), &ctx),
            Man::BocTach => h.state_mut().boc_tach.mo_duong_dan(csv.clone(), &ctx),
            Man::XoaGhim => h.state_mut().xoa_ghim.mo_duong_dan(csv.clone()),
            _ => h.state_mut().tach.mo_duong_dan(csv.clone()),
        };
        assert!(!sai, "{man:?}: sai loại không mở");
        h.run();
        h.get_by_role_and_label(egui::accesskit::Role::Label, "Gần đây");
        mo_dau_vao(&mut h, man, &goc, &csv);
        man_dau_boc_tach_xoa_ghim::cho_quet(&mut h);
        h.run_steps(3);
        assert!(h.query_by_role_and_label(egui::accesskit::Role::Label, "Gần đây").is_none(), "{man:?}: có đầu vào → bỏ màn đầu");
        assert!(h.query_all_by_label(o).next().is_some(), "{man:?}: màn làm việc có {o}");
    }
    // Bóc tách luôn ở màn làm việc (Gần đây nằm ở cột trái, không có màn đầu riêng); mở sai loại (file) thì không mở, mở thư mục thì nạp file
    let mut h = harness_chinh(Man::BocTach);
    h.run();
    assert!(h.query_by_role_and_label(Role::Link, "Trang chủ").is_none(), "BocTach: không có liên kết của màn đầu");
    let ctx = h.ctx.clone();
    assert!(!h.state_mut().boc_tach.mo_duong_dan(csv.clone(), &ctx), "BocTach: sai loại không mở");
    mo_dau_vao(&mut h, Man::BocTach, &goc, &csv);
    man_dau_boc_tach_xoa_ghim::cho_quet(&mut h);
    h.run_steps(3);
    assert_eq!(h.state().boc_tach.files.len(), 1, "BocTach: mở thư mục thì nạp file");
    let _ = std::fs::remove_dir_all(&goc);
}

/// Ở màn làm việc, focus ô đường dẫn rồi xoá hết chữ: vẫn ở màn làm việc (có thể dán đường dẫn khác), không về màn đầu.
#[test]
fn xoa_het_o_duong_dan_o_man_lam_viec_khong_ve_man_dau() {
    use egui_kittest::kittest::Queryable;
    let (goc, csv) = dau_vao_tam("xoa_o");
    // Xóa ghim không có ô đường dẫn, ô của Bóc tách không có nhãn (đã có test riêng ở màn đầu Bóc tách / Xóa ghim)
    for (man, o) in O_DUONG_DAN.into_iter().filter(|(m, _)| !matches!(m, Man::XoaGhim | Man::BocTach)) {
        let mut h = harness_chinh(man);
        h.run();
        mo_dau_vao(&mut h, man, &goc, &csv);
        h.run_steps(3);
        if man == Man::Tach {
            // Danh sách PDF đọc ở luồng nền, đang đọc thì app vẽ lại liên tục: chờ đọc xong rồi mới thao tác ô
            let bat_dau = Instant::now();
            while h.query_by_label("1 hồ sơ PDF — bấm Phân tích để xem trang và gắn nhãn").is_none() {
                assert!(bat_dau.elapsed() < Duration::from_secs(5), "không hiện số hồ sơ");
                std::thread::sleep(Duration::from_millis(20));
                h.run_steps(2);
            }
        }
        h.get_by_label(o).focus();
        h.run();
        h.key_combination_modifiers(egui::Modifiers::COMMAND, &[egui::Key::A]);
        h.key_press(egui::Key::Backspace);
        h.run_steps(3);
        h.get_by_label(o);
        assert!(h.query_by_role_and_label(egui::accesskit::Role::Label, "Gần đây").is_none(), "{man:?}: xoá hết ô khi đang gõ không về màn đầu");
    }
    let _ = std::fs::remove_dir_all(&goc);
}

/// Dán (Ctrl+V) ở màn đầu: đường dẫn đúng loại mở (kể cả trong ngoặc kép); sai loại không mở và có báo.
#[test]
fn dan_duong_dan_o_man_dau_mo_dung_loai() {
    use egui_kittest::kittest::Queryable;
    let (goc, csv) = dau_vao_tam("dan");
    let mut h = harness_chinh(Man::Dem);
    h.run();
    h.event(egui::Event::Paste(goc.display().to_string()));
    h.run_steps(3);
    assert_eq!(Path::new(h.state().dem.thu_muc.trim()), goc, "dán thư mục vào Đếm → mở");
    let mut h = harness_chinh(Man::Tach);
    h.run();
    h.event(egui::Event::Paste(format!("\"{}\"", goc.display())));
    h.run_steps(3);
    assert_eq!(Path::new(h.state().tach.thu_muc.trim()), goc, "đường dẫn trong ngoặc kép vẫn nhận");
    let mut h = harness_chinh(Man::MucLuc);
    h.run();
    h.event(egui::Event::Paste(goc.display().to_string()));
    h.run_steps(3);
    assert!(h.state().muc_luc.file.is_empty(), "Mục lục không nhận thư mục");
    h.get_by_label_contains("Không phải file biên mục có trên máy");
    h.event(egui::Event::Paste(csv.display().to_string()));
    h.run_steps(3);
    assert_eq!(Path::new(h.state().muc_luc.file.trim()), csv, "dán file biên mục → mở");
    let _ = std::fs::remove_dir_all(&goc);
}

/// Bấm dòng Gần đây ở màn đầu Đếm → mở đúng thư mục đó.
#[test]
fn gan_day_o_man_dau_mo_dung_thu_muc() {
    use crate::giao_dien::gan_day::{ChucNang, MucGanDay, TinhTrang};
    use egui_kittest::kittest::Queryable;
    let (goc, _csv) = dau_vao_tam("gan_day");
    let mut h = harness_chinh(Man::Dem);
    h.state_mut().gan_day.xoa_het();
    h.state_mut().gan_day.them(MucGanDay::moi(ChucNang::Dem, goc.display().to_string(), TinhTrang::default()));
    h.run_steps(3);
    let ten = goc.file_name().unwrap().to_string_lossy().to_string();
    h.get_by_role_and_label(egui::accesskit::Role::Button, &ten).click();
    h.run_steps(3);
    assert_eq!(Path::new(h.state().dem.thu_muc.trim()), goc);
    assert!(h.query_by_role_and_label(egui::accesskit::Role::Label, "Gần đây").is_none());
    h.state_mut().gan_day.xoa_het();
    let _ = std::fs::remove_dir_all(&goc);
}

/// Bóc tách vào thẳng màn làm việc: "Gần đây" nằm ở cột trái (tên + đường dẫn), bấm một dòng mở lại nguồn đó, thu gọn cột
/// trái thì ẩn.
#[test]
fn gan_day_o_cot_trai_boc_tach_mo_dung_thu_muc_va_an_khi_thu_gon() {
    use crate::giao_dien::gan_day::{ChucNang, MucGanDay, TinhTrang};
    use egui_kittest::kittest::Queryable;
    let (goc, _csv) = dau_vao_tam("gan_day_boc_tach");
    let mut h = harness_chinh(Man::BocTach);
    h.state_mut().gan_day.xoa_het();
    h.state_mut().gan_day.them(MucGanDay::moi(ChucNang::BocTach, goc.display().to_string(), TinhTrang::default()));
    h.run_steps(4);
    assert!(h.query_by_role_and_label(egui::accesskit::Role::Link, "Trang chủ").is_none(), "Bóc tách không còn màn đầu riêng");
    h.get_by_role_and_label(egui::accesskit::Role::Label, "Gần đây");
    let ten = goc.file_name().unwrap().to_string_lossy().to_string();
    h.get_by_role_and_label(egui::accesskit::Role::Button, &ten).click();
    h.run_steps(4);
    assert_eq!(Path::new(h.state().boc_tach.thu_muc.trim()), goc, "bấm dòng Gần đây mở lại đúng nguồn");
    // Cột trái thu gọn: ẩn danh sách
    let mut h = harness_chinh(Man::BocTach);
    h.state_mut().gan_day.xoa_het();
    h.state_mut().gan_day.them(MucGanDay::moi(ChucNang::BocTach, goc.display().to_string(), TinhTrang::default()));
    h.run_steps(4);
    h.get_by_label("Thu gọn cột trái — mở rộng vùng xem").click();
    h.run_steps(4);
    assert!(h.query_by_role_and_label(egui::accesskit::Role::Label, "Gần đây").is_none(), "thu gọn cột trái thì ẩn Gần đây");
    h.state_mut().gan_day.xoa_het();
    let _ = std::fs::remove_dir_all(&goc);
}

/// Đường dẫn gõ sai: Đếm / Tách không để màn trống mà nhắc kiểm tra lại đường dẫn.
#[test]
fn duong_dan_sai_o_dem_va_tach_hien_dong_nhac() {
    use egui_kittest::kittest::Queryable;
    let sai = std::env::temp_dir().join("dema4_khong_co_thu_muc_nay").display().to_string();
    let mut h = harness_chinh(Man::Dem);
    h.state_mut().dem.thu_muc = sai.clone();
    h.run_steps(3);
    h.get_by_label_contains("Không đọc được thư mục");
    let mut h = harness_chinh(Man::Tach);
    h.state_mut().tach.thu_muc = sai;
    h.run_steps(3);
    h.get_by_label_contains("Chưa đọc được thư mục");
}
