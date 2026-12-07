//! Test giao diện Đóng gói SIP (egui_kittest): màn đầu, quét thư mục, chặn khi thiếu mã phông, đóng gói thật ra ZIP.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

use eframe::egui;
use egui_kittest::kittest::Queryable;

use super::{ManDongGoi, Xem};

fn thu_muc(ten: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("dema4_dg_gui_{ten}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn harness(man: Rc<RefCell<ManDongGoi>>) -> egui_kittest::Harness<'static> {
    let mut da_cai = false;
    egui_kittest::Harness::builder().with_size(egui::vec2(1500.0, 860.0)).build_ui(move |ui| {
        if !std::mem::replace(&mut da_cai, true) {
            crate::giao_dien::chu_de::cai_giao_dien(ui.ctx());
        }
        crate::giao_dien::chan_trang::dat_thong_tin(ui.ctx(), crate::giao_dien::chan_trang::ThongTinMay { ten_pc: "PC-01".into(), mac: "A4:5E:60:12:9C:0F".into(), ip: "192.168.1.25".into() });
        crate::giao_dien::lich_su_mo::dat_du_lieu(ui.ctx(), &[], &[]);
        man.borrow_mut().ve(ui);
    })
}

/// Chạy khung hình tới khi `xong` (tối đa 30 giây).
fn cho(h: &mut egui_kittest::Harness<'static>, man: &Rc<RefCell<ManDongGoi>>, xong: impl Fn(&ManDongGoi) -> bool) {
    let bat_dau = Instant::now();
    loop {
        h.step();
        if xong(&man.borrow()) {
            h.step();
            return;
        }
        assert!(bat_dau.elapsed() < Duration::from_secs(30), "quá thời gian chờ");
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn man_dau_co_nut_mo_va_link_excel_mau() {
    let man = Rc::new(RefCell::new(ManDongGoi::default()));
    let mut h = harness(man.clone());
    h.run();
    assert!(h.query_all_by_label_contains("gói thông tin nộp lưu (SIP)").next().is_some());
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Mở thư mục");
    h.get_by_role_and_label(egui::accesskit::Role::Label, "Hướng dẫn");
    h.get_by_label("Mở thư mục hồ sơ");
    h.get_by_label("File Excel biên mục");
    h.get_by_label("Sheet “Văn bản”");
    h.get_by_role_and_label(egui::accesskit::Role::Button, crate::giao_dien::man_dau::NUT_EXCEL_MAU);
    assert!(h.query_by_label("Chức năng này chưa dùng được").is_none(), "chức năng đã ra mắt");
}

#[test]
fn quet_chan_thieu_ma_phong_roi_dong_goi() {
    let d = thu_muc("goi");
    let goc = d.join("nguon");
    std::fs::create_dir_all(&goc).unwrap();
    crate::chuc_nang::dong_goi_sip::core::tests::dung_mau(&goc);
    let man = Rc::new(RefCell::new(ManDongGoi::default()));
    assert!(man.borrow_mut().mo_duong_dan(goc.clone()));
    man.borrow_mut().thu_muc_ra_rieng = Some(d.join("ra"));
    let mut h = harness(man.clone());
    cho(&mut h, &man, |m| !m.dang_chay());
    {
        let m = man.borrow();
        let kq = m.kq.as_ref().unwrap();
        assert_eq!(kq.ho_so.len(), 1);
        assert_eq!(m.xem, Some(Xem::HoSo(0)), "tự chọn hồ sơ đầu");
        assert!(m.ly_do_tat().unwrap().contains("Mã phông"));
    }
    h.get_by_label("Xem H49.2001.160");
    h.get_by_label("Xem Chưa ghép được");
    // Thiếu mã phông: bấm nút không làm gì
    h.get_by_label("Đóng gói SIP (1)").click();
    h.run_steps(3);
    assert!(!man.borrow().dang_goi());

    man.borrow_mut().cd.ma_phong = "P_KHCN".into();
    man.borrow_mut().cd.nguoi_dong_goi = "cvlt".into();
    h.run_steps(2);
    h.get_by_label("Đóng gói SIP (1)").click();
    h.run_steps(2);
    cho(&mut h, &man, |m| !m.dang_chay());
    let m = man.borrow();
    assert_eq!(m.da_goi.len(), 1, "lỗi: {:?}", m.loi_goi);
    assert!(m.da_goi[0].zip.exists());
    assert!(m.da_goi[0].zip.starts_with(d.join("ra")));
    assert!(m.bao_cao.as_ref().is_some_and(|p| p.exists()));
    drop(m);
    h.get_by_label("Mở thư mục kết quả");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn bo_tick_thi_khong_dong_va_loc_theo_muc() {
    let d = thu_muc("loc");
    let goc = d.join("nguon");
    std::fs::create_dir_all(&goc).unwrap();
    crate::chuc_nang::dong_goi_sip::core::tests::dung_mau(&goc);
    let man = Rc::new(RefCell::new(ManDongGoi::default()));
    man.borrow_mut().mo_duong_dan(goc.clone());
    man.borrow_mut().cd.ma_phong = "P".into();
    let mut h = harness(man.clone());
    cho(&mut h, &man, |m| !m.dang_chay());
    assert_eq!(man.borrow().ho_so_se_dong().len(), 1);
    h.get_by_label("Đóng gói H49.2001.160").click();
    h.run_steps(2);
    assert_eq!(man.borrow().ho_so_se_dong().len(), 0);
    assert!(man.borrow().ly_do_tat().is_some());
    // Lọc Lỗi: chỉ còn nhóm "Chưa ghép được"
    h.get_by_label("Lọc Lỗi").click();
    h.run_steps(2);
    assert_eq!(man.borrow().dong_hien(), vec![Xem::ChuaGhep]);
    // Không đóng hồ sơ có cảnh báo → hồ sơ (chỉ cảnh báo) không đủ điều kiện
    man.borrow_mut().cd.dong_ca_canh_bao = false;
    man.borrow_mut().bo_chon.clear();
    assert_eq!(man.borrow().ho_so_se_dong().len(), 0);
    let _ = std::fs::remove_dir_all(&d);
}
