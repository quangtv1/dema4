//! Test lọc hồ sơ ở cột trái tab Hồ sơ: ô Tìm kiếm ở đầu khối Lọc nâng cao, khối nằm đáy cột; lọc chỉ là hiển thị
//! (cột hồ sơ, lưới, danh sách văn bản) và không đổi nhãn.

use std::cell::RefCell;
use std::rc::Rc;

use eframe::egui;
use egui_kittest::kittest::Queryable;

use crate::chung::cau_hinh::CauHinh;

use super::bang_trang::{BangTrang, Sua, TrangMeta};
use super::*;

/// 3 hồ sơ: `ho_so_a` 6 trang A4 dọc · `Hồ sơ Đất` 4 trang A3 dọc · `c` 3 trang A4 ngang.
fn man_mau() -> ManTach {
    use crate::chuc_nang::tach_van_ban::core::phan_tich::NhanTuDong;
    let kich = [(6u32, 595.0f32, 842.0f32), (4, 842.0, 1191.0), (3, 842.0, 595.0)];
    let trang: Vec<TrangMeta> = kich
        .iter()
        .enumerate()
        .flat_map(|(h, &(n, w, c))| (1..=n).map(move |so| TrangMeta { ho_so: h as u32, so, dung_luong: 1, rong: w, cao: c, tu_dong: Some(NhanTuDong { nhan: Nhan::NoiDung, nghi_trang: false, nghi_xoay: None }), sua: Sua::default() }))
        .collect();
    let ten = ["ho_so_a.pdf", "Hồ sơ Đất.pdf", "c.pdf"];
    ManTach { bang: Some(BangTrang::moi(ten.iter().map(|t| t.to_string()).collect(), trang)), ten_hien: ten.iter().map(|t| t.trim_end_matches(".pdf").to_string()).collect(), ten_cot: ten.iter().map(|t| t.to_string()).collect(), thu_muc: "/x".into(), tab: Tab::HoSo, ..Default::default() }
}

fn chay(man: ManTach) -> (Rc<RefCell<ManTach>>, egui_kittest::Harness<'static>) {
    chay_kiem_a11y(man, true)
}

/// `kiem_a11y` = false: bỏ kiểm tên truy cập (ô số văn bản ở thanh điều hướng tab Văn bản chưa có nhãn khi chưa mở văn bản).
fn chay_kiem_a11y(man: ManTach, kiem_a11y: bool) -> (Rc<RefCell<ManTach>>, egui_kittest::Harness<'static>) {
    let man = Rc::new(RefCell::new(man));
    let m2 = man.clone();
    let mut cfg = CauHinh::default();
    let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1100.0, 800.0)).with_accessibility_check(kiem_a11y).build_ui(move |ui| {
        crate::giao_dien::chu_de::cai_giao_dien(ui.ctx());
        m2.borrow_mut().ve(ui, &mut cfg);
    });
    h.run_steps(4);
    (man, h)
}

fn ho_so_cua_luoi(m: &ManTach) -> Vec<u32> {
    let b = m.bang.as_ref().unwrap();
    let mut hs: Vec<u32> = m.thu_tu.iter().map(|&k| b.trang[k as usize].ho_so).collect();
    hs.dedup();
    hs
}

/// Khối Lọc nâng cao nằm đáy cột trái, ô Tìm kiếm ở đầu khối; mặc định thu gọn, chưa lọc gì.
#[test]
fn khoi_loc_o_day_cot_o_tim_o_dau_khoi() {
    let (man, h) = chay(man_mau());
    let tim = h.get_by_label("Tìm hồ sơ").rect();
    let bat = h.get_by_label("Bật / tắt lọc nâng cao").rect();
    let thu_gon = h.get_by_label("Thu gọn cột trái — mở rộng vùng xem").rect();
    assert!(tim.max.y <= bat.min.y, "ô tìm nằm trên hàng Lọc nâng cao ({tim:?} / {bat:?})");
    assert!(bat.max.y <= thu_gon.min.y, "khối nằm trên dải thu gọn ở đáy cột ({bat:?} / {thu_gon:?})");
    assert!(h.query_by_label("ho_so_a.pdf").is_some_and(|n| n.rect().max.y < tim.min.y), "danh sách hồ sơ nằm trên khối");
    let m = man.borrow();
    assert!(!m.loc_hs.mo, "mặc định thu gọn");
    assert!(!m.dang_loc_ho_so());
    assert_eq!(ho_so_cua_luoi(&m), [0, 1, 2]);
}

/// Gõ tìm không dấu: cột hồ sơ + lưới chỉ còn hồ sơ khớp, hiện "x / y hồ sơ"; xoá chữ → đủ lại. Nhãn không đổi.
#[test]
fn tim_khong_dau_loc_cot_va_luoi_xoa_chu_ve_du() {
    let (man, mut h) = chay(man_mau());
    let nhan_truoc: Vec<_> = man.borrow().bang.as_ref().unwrap().trang.iter().map(|t| t.nhan()).collect();
    h.get_by_label("Tìm hồ sơ").click();
    h.run_steps(1);
    h.get_by_label("Tìm hồ sơ").type_text("ho so dat");
    h.run_steps(4);
    {
        let m = man.borrow();
        assert_eq!(ho_so_cua_luoi(&m), [1], "lưới chỉ còn hồ sơ khớp");
        assert_eq!(m.thu_tu.len(), 4);
    }
    assert!(h.query_by_label("Hồ sơ Đất.pdf").is_some());
    assert!(h.query_by_label("ho_so_a.pdf").is_none() && h.query_by_label("c.pdf").is_none(), "cột chỉ còn hồ sơ khớp");
    assert!(h.query_by_label("1 / 3 hồ sơ").is_some(), "số đếm khi đang lọc");
    assert_eq!(man.borrow().bang.as_ref().unwrap().trang.iter().map(|t| t.nhan()).collect::<Vec<_>>(), nhan_truoc, "lọc không đổi nhãn");
    man.borrow_mut().tim_hs.clear();
    h.run_steps(4);
    assert_eq!(ho_so_cua_luoi(&man.borrow()), [0, 1, 2], "xoá chữ: đủ lại");
    assert!(h.query_by_label("ho_so_a.pdf").is_some() && h.query_by_label("c.pdf").is_some());
    assert!(h.query_by_label("1 / 3 hồ sơ").is_none(), "hết lọc: không còn số đếm");
}

/// Lọc khổ A3 rồi Áp dụng → chỉ hồ sơ có trang A3; tắt ô bật / tắt → đủ lại (giữ điều kiện); lọc chiều ngang.
#[test]
fn loc_kho_ap_dung_tat_o_hien_du() {
    let (man, mut h) = chay(man_mau());
    man.borrow_mut().loc_hs.mo = true;
    man.borrow_mut().loc_hs.nhap.kho = [false, false, false, true, false, false, false, false];
    h.run_steps(3);
    assert_eq!(ho_so_cua_luoi(&man.borrow()), [0, 1, 2], "đổi điều kiện chưa áp thì chưa lọc");
    h.get_by_label("Áp dụng").click();
    h.run_steps(4);
    assert_eq!(ho_so_cua_luoi(&man.borrow()), [1], "chỉ hồ sơ có trang A3");
    assert!(h.query_by_label("ho_so_a.pdf").is_none() && h.query_by_label("Hồ sơ Đất.pdf").is_some());
    assert!(h.query_by_label("1 / 3 hồ sơ").is_some());
    h.get_by_label("Bật / tắt lọc nâng cao").click();
    h.run_steps(4);
    assert_eq!(ho_so_cua_luoi(&man.borrow()), [0, 1, 2], "tắt ô: hiện đủ");
    assert!(man.borrow().loc_hs.ap.is_some(), "tắt ô vẫn giữ điều kiện");
    h.get_by_label("Bật / tắt lọc nâng cao").click();
    h.run_steps(4);
    assert_eq!(ho_so_cua_luoi(&man.borrow()), [1]);
    h.get_by_label("Bỏ lọc").click();
    h.run_steps(4);
    assert_eq!(ho_so_cua_luoi(&man.borrow()), [0, 1, 2], "Bỏ lọc: đủ lại");
    // Chiều: chọn đủ khổ, bỏ Dọc → chỉ hồ sơ có trang ngang (hồ sơ c)
    man.borrow_mut().loc_hs.nhap = Default::default();
    man.borrow_mut().loc_hs.nhap.doc = false;
    h.get_by_label("Áp dụng").click();
    h.run_steps(4);
    assert_eq!(ho_so_cua_luoi(&man.borrow()), [2]);
}

/// Tab Văn bản chỉ liệt kê văn bản của hồ sơ khớp; chọn riêng 1 hồ sơ ở cột thì lưới giữ nguyên hồ sơ đó.
#[test]
fn tab_van_ban_va_chon_rieng_ho_so() {
    let mut man = man_mau();
    man.cap_nhat_thu_tu();
    man.cap_nhat_ds_vb();
    let so_vb = man.ds_vb.len();
    assert!(man.ds_vb.iter().any(|v| v.ho_so == 0) && man.ds_vb.iter().any(|v| v.ho_so == 1));
    man.tim_hs = "Đất".into();
    man.cap_nhat_loc_hs();
    assert!(man.dang_loc_ho_so() && man.ho_so_hien(1) && !man.ho_so_hien(0) && !man.ho_so_hien(2));
    man.cap_nhat_thu_tu();
    assert_eq!(ho_so_cua_luoi(&man), [1]);
    // Chọn riêng hồ sơ không khớp: lưới giữ nguyên lựa chọn rõ ràng
    man.ho_so_loc = Some(0);
    man.cap_nhat_thu_tu();
    assert_eq!(ho_so_cua_luoi(&man), [0]);
    man.ho_so_loc = None;
    man.tab = Tab::VanBan;
    let (man, h) = chay_kiem_a11y(man, false);
    let m = man.borrow();
    let mau = CauHinh::default().mau_ten;
    let b = m.bang.as_ref().unwrap();
    let ten = |v: &super::van_ban::MucVanBan| super::van_ban::ten(&mau, &b.ho_so[v.ho_so as usize], v.so) + ".pdf";
    assert_eq!(m.ds_vb.len(), so_vb, "danh sách văn bản không đổi, chỉ ẩn khi hiển thị");
    for v in &m.ds_vb {
        assert_eq!(h.query_by_label(&ten(v)).is_some(), v.ho_so == 1, "{}", ten(v));
    }
}
