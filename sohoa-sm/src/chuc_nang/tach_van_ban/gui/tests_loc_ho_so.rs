//! Test lọc hồ sơ ở cột trái tab Hồ sơ (khối Lọc nâng cao kiểu Lọc chữ ký, áp ngay), thông báo nổi trong vùng lưới và
//! nút thu gọn cột trái ở hàng tab; lọc chỉ là hiển thị (cột hồ sơ, lưới, danh sách văn bản) và không đổi nhãn.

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
        .flat_map(|(h, &(n, w, c))| (1..=n).map(move |so| TrangMeta { ho_so: h as u32, so, dung_luong: 1, rong: w, cao: c, dau_dai: false, tu_dong: Some(NhanTuDong { nhan: Nhan::NoiDung, nghi_trang: false, nghi_xoay: None, nghi_tach: false }), sua: Sua::default() }))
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

/// Khối Lọc nâng cao nằm đáy cột trái, không còn ô Tìm hồ sơ; mặc định thu gọn, chưa lọc, không có Reset.
#[test]
fn khoi_loc_o_day_cot_khong_con_o_tim() {
    let (man, h) = chay(man_mau());
    assert!(h.query_by_label("Tìm hồ sơ").is_none(), "không còn ô Tìm hồ sơ");
    assert!(h.query_by_label("Bật / tắt lọc nâng cao").is_none(), "không còn ô bật / tắt");
    let td = h.get_by_label("Lọc nâng cao").rect();
    assert!(h.query_by_label("ho_so_a.pdf").is_some_and(|n| n.rect().max.y < td.min.y), "danh sách hồ sơ nằm trên khối");
    assert!(h.query_by_label("Reset").is_none(), "chưa lọc: không có Reset");
    assert!(h.query_by_label("Thu gọn cột trái — mở rộng vùng xem").is_some_and(|n| n.rect().max.y < td.min.y), "nút thu gọn không còn ở đáy cột");
    let m = man.borrow();
    assert!(!m.loc_hs.mo, "mặc định thu gọn");
    assert!(!m.dang_loc_ho_so());
    assert_eq!(ho_so_cua_luoi(&m), [0, 1, 2]);
}

/// Bấm tiêu đề mở / thu gọn; chỉ liệt kê khổ / chiều có trong thư mục, mặc định tick hết.
#[test]
fn tieu_de_mo_thu_chi_liet_ke_kho_chieu_co_mat() {
    let (man, mut h) = chay(man_mau());
    assert!(h.query_by_label("A3").is_none(), "thu gọn: chưa liệt kê");
    h.get_by_label("Lọc nâng cao").click();
    h.run_steps(3);
    assert!(man.borrow().loc_hs.mo);
    for ten in ["A3", "A4", "Dọc", "Ngang"] {
        assert!(h.query_by_label(ten).is_some(), "{ten} có trong thư mục");
    }
    for ten in ["A0", "A1", "A2", "A5", "A6", "A7"] {
        assert!(h.query_by_label(ten).is_none(), "{ten} không có trang nào");
    }
    assert!(!man.borrow().dang_loc_ho_so(), "tick hết = không lọc");
    h.get_by_label("Lọc nâng cao").click();
    h.run_steps(3);
    assert!(!man.borrow().loc_hs.mo && h.query_by_label("A3").is_none(), "bấm lần nữa: thu gọn");
}

/// Bỏ tick 1 khổ → lưới bớt hồ sơ ngay, hiện Reset; Reset đưa về đủ. Bỏ tick Dọc → chỉ hồ sơ có trang ngang.
#[test]
fn bo_tick_ap_ngay_va_reset() {
    let (man, mut h) = chay(man_mau());
    h.get_by_label("Lọc nâng cao").click();
    h.run_steps(3);
    h.get_by_label("A3").click();
    h.run_steps(4);
    assert_eq!(ho_so_cua_luoi(&man.borrow()), [0, 2], "bỏ A3: lưới bớt hồ sơ chỉ có A3");
    assert!(h.query_by_label("Đất.pdf").is_none() && h.query_by_label("Hồ sơ Đất.pdf").is_none(), "cột hồ sơ cũng bớt");
    assert!(h.query_by_label("Reset").is_some(), "đang lọc: có Reset");
    h.get_by_label("Reset").click();
    h.run_steps(4);
    assert_eq!(ho_so_cua_luoi(&man.borrow()), [0, 1, 2], "Reset: đủ lại");
    assert!(h.query_by_label("Reset").is_none() && h.query_by_label("Hồ sơ Đất.pdf").is_some());
    h.get_by_label("Dọc").click();
    h.run_steps(4);
    assert_eq!(ho_so_cua_luoi(&man.borrow()), [2], "bỏ Dọc: chỉ hồ sơ có trang ngang");
    // Đang lọc mà thu gọn: tiêu đề vẫn có Reset
    h.get_by_label("Lọc nâng cao").click();
    h.run_steps(3);
    assert!(h.query_by_label("Reset").is_some());
    assert!(man.borrow().dang_loc_ho_so());
}

fn bao_noi_trong_luoi(tab: Tab) {
    let mut man = man_mau();
    man.cap_nhat_thu_tu();
    man.cap_nhat_ds_vb();
    man.tab = tab;
    let chu = "Thông báo nổi rất dài để kiểm tra việc xuống dòng khi vùng lưới xem PDF hẹp, không được tràn ra ngoài vùng lưới";
    man.bao_noi = Some((chu.to_string(), std::time::Instant::now()));
    let (man, mut h) = chay_kiem_a11y(man, false);
    h.run_steps(3);
    let luoi = man.borrow().khung_luoi.expect("đã ghi vùng lưới");
    assert!(luoi.left() > 150.0 && luoi.top() > 40.0, "lưới nằm bên phải cột trái, dưới hàng tab: {luoi:?}");
    let o = h.get_by_label(chu).rect();
    assert!(luoi.contains_rect(o), "thông báo nằm trong vùng lưới: {o:?} / {luoi:?}");
    assert!(o.right() <= luoi.right() - 12.0 + 1.0 && o.top() >= luoi.top() + 12.0 - 1.0, "cách mép ~12: {o:?} / {luoi:?}");
}

/// Thông báo nổi nằm trong vùng lưới xem PDF của từng tab (không phải cả khung làm việc).
#[test]
fn thong_bao_noi_nam_trong_vung_luoi_hai_tab() {
    bao_noi_trong_luoi(Tab::HoSo);
    bao_noi_trong_luoi(Tab::VanBan);
}

/// Nút thu gọn / mở rộng cột trái nằm ở hàng tab, bên phải tab Văn bản, ở cả hai tab; bấm đổi được.
#[test]
fn nut_cot_trai_o_hang_tab_ben_phai_tab_van_ban() {
    for tab in [Tab::HoSo, Tab::VanBan] {
        let mut man = man_mau();
        man.cap_nhat_thu_tu();
        man.cap_nhat_ds_vb();
        man.tab = tab;
        let (man, mut h) = chay_kiem_a11y(man, false);
        // Nút tab Văn bản: nút khớp tên nằm cao nhất, ngoài cột trái / lưới
        let tab_vb = h.query_all_by_label_contains("Văn bản").map(|n| n.rect()).min_by(|a, b| a.top().total_cmp(&b.top()).then(a.left().total_cmp(&b.left()))).expect("tab Văn bản");
        let nut = h.get_by_label("Thu gọn cột trái — mở rộng vùng xem").rect();
        assert!(nut.left() >= tab_vb.right() && nut.center().y > tab_vb.top() && nut.center().y < tab_vb.bottom(), "{tab:?}: nút ở hàng tab, bên phải tab Văn bản ({nut:?} / {tab_vb:?})");
        let y_hang = nut.center().y;
        h.get_by_label("Thu gọn cột trái — mở rộng vùng xem").click();
        h.run_steps(4);
        assert!(man.borrow().trai_gon, "{tab:?}: thu gọn");
        let nut = h.get_by_label("Mở rộng cột trái").rect();
        assert!((nut.center().y - y_hang).abs() < 2.0, "{tab:?}: nút vẫn ở hàng tab khi thu gọn");
        h.get_by_label("Mở rộng cột trái").click();
        h.run_steps(4);
        assert!(!man.borrow().trai_gon, "{tab:?}: mở rộng lại");
    }
}

/// Tab Văn bản chỉ liệt kê văn bản của hồ sơ khớp; chọn riêng 1 hồ sơ ở cột thì lưới giữ nguyên hồ sơ đó.
#[test]
fn tab_van_ban_va_chon_rieng_ho_so() {
    let mut man = man_mau();
    man.cap_nhat_thu_tu();
    man.cap_nhat_ds_vb();
    let so_vb = man.ds_vb.len();
    assert!(man.ds_vb.iter().any(|v| v.ho_so == 0) && man.ds_vb.iter().any(|v| v.ho_so == 1));
    man.loc_hs.dk.kho[4] = false;
    man.cap_nhat_loc_hs();
    assert!(man.dang_loc_ho_so() && man.ho_so_hien(1) && !man.ho_so_hien(0) && !man.ho_so_hien(2));
    man.cap_nhat_thu_tu();
    assert_eq!(ho_so_cua_luoi(&man), [1]);
    // Chọn riêng hồ sơ không còn trang khớp: lưới lọc theo từng trang nên trống
    man.ho_so_loc = Some(0);
    man.cap_nhat_thu_tu();
    assert!(man.thu_tu.is_empty());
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

/// 2 hồ sơ A4: `a` = 2 trang dọc (k 0, 1) + 1 trang ngang (k 2) · `b` = 2 trang dọc (k 3, 4).
fn man_mix() -> ManTach {
    use crate::chuc_nang::tach_van_ban::core::phan_tich::NhanTuDong;
    let (doc, ngang) = ((595.0f32, 842.0f32), (842.0f32, 595.0f32));
    let ho_so: [&[(f32, f32)]; 2] = [&[doc, doc, ngang], &[doc, doc]];
    let trang: Vec<TrangMeta> = ho_so
        .iter()
        .enumerate()
        .flat_map(|(h, ds)| ds.iter().enumerate().map(move |(i, &(w, c))| TrangMeta { ho_so: h as u32, so: i as u32 + 1, dung_luong: 1, rong: w, cao: c, dau_dai: false, tu_dong: Some(NhanTuDong { nhan: Nhan::NoiDung, nghi_trang: false, nghi_xoay: None, nghi_tach: false }), sua: Sua::default() }))
        .collect();
    let ten = ["a.pdf", "b.pdf"];
    ManTach { bang: Some(BangTrang::moi(ten.iter().map(|t| t.to_string()).collect(), trang)), ten_hien: vec!["a".into(), "b".into()], ten_cot: ten.iter().map(|t| t.to_string()).collect(), thu_muc: "/x".into(), tab: Tab::HoSo, ..Default::default() }
}

fn lam_moi(m: &mut ManTach) {
    m.cap_nhat_thu_tu();
    m.cap_nhat_ds_vb();
}

const TAT_CA: bang_trang::Nhom = bang_trang::Nhom::Loc(bang_trang::Loc::TatCa);

/// Chỉ tick Ngang → lưới, văn bản và hộp Xem lớn chỉ còn trang ngang (hồ sơ có cả hai chiều hiện đúng phần ngang);
/// cột hồ sơ chỉ còn hồ sơ có trang khớp, kèm số trang khớp.
#[test]
fn loc_theo_tung_trang_khong_theo_ho_so() {
    let mut m = man_mix();
    lam_moi(&mut m);
    assert_eq!(m.thu_tu, [0, 1, 2, 3, 4]);
    m.loc_hs.dk.doc = false;
    lam_moi(&mut m);
    assert_eq!(m.thu_tu, [2], "chỉ trang ngang, trang dọc cùng hồ sơ không hiện");
    assert!(m.ho_so_hien(0) && !m.ho_so_hien(1), "cột: hồ sơ không có trang ngang bị ẩn");
    assert_eq!(m.so_trang_khop(0), Some(1));
    assert_eq!(m.ds_cho_hop(), [2], "hộp Xem lớn cùng danh sách");
    m.vb = 0;
    assert_eq!(m.trang_vb_hien(), [2], "tab Văn bản chỉ còn trang khớp");
    m.chon_vb.chon_tat(&[0, 1, 2]);
    m.cap_nhat_loc_hs();
    m.loc_hs.dk.doc = true;
    m.loc_hs.dk.ngang = false;
    lam_moi(&mut m);
    assert_eq!(m.thu_tu, [0, 1, 3, 4]);
    m.loc_hs.dat_lai();
    lam_moi(&mut m);
    assert_eq!(m.thu_tu, [0, 1, 2, 3, 4]);
}

/// Chiều tính sau xoay: xoay 90° trang dọc → thành ngang → hiện ra; xoá trang không đếm / không hiện, khôi phục thì quay lại.
#[test]
fn chieu_sau_xoay_va_trang_da_xoa() {
    let mut m = man_mix();
    m.loc_hs.dk.doc = false;
    lam_moi(&mut m);
    assert_eq!(m.thu_tu, [2]);
    m.bang.as_mut().unwrap().xoay(TAT_CA, &[0], &[0], 90, false);
    lam_moi(&mut m);
    assert_eq!(m.thu_tu, [0, 2], "trang dọc xoay 90° thành ngang");
    m.bang.as_mut().unwrap().xoay(TAT_CA, &[0], &[0], 90, false);
    lam_moi(&mut m);
    assert_eq!(m.thu_tu, [2], "xoay 180°: lại dọc");
    m.bang.as_mut().unwrap().xoa(TAT_CA, &[2], &[2]);
    lam_moi(&mut m);
    assert!(m.thu_tu.is_empty() && m.so_trang_khop(0) == Some(0), "trang ngang đã xoá: không hiện, không đếm");
    m.bang.as_mut().unwrap().khoi_phuc(TAT_CA, None, &[2]);
    lam_moi(&mut m);
    assert_eq!(m.thu_tu, [2], "khôi phục: quay lại");
}

/// Chọn + xoay / xoá khi đang lọc áp đúng trang thật; Tách vẫn tính đủ trang.
#[test]
fn thao_tac_khi_dang_loc_ap_dung_dung_trang() {
    let mut cfg = CauHinh::default();
    let mut m = man_mix();
    lam_moi(&mut m);
    let tong = m.tong_thong_tin(&cfg.quy_tac()).expect("đã phân tích").so_trang;
    m.loc_hs.dk.doc = false;
    lam_moi(&mut m);
    assert_eq!(m.tong_thong_tin(&cfg.quy_tac()).unwrap().so_trang, tong, "lọc chỉ là hiển thị: Tách vẫn đủ trang");
    m.chon.chon_tat(&m.thu_tu.clone());
    m.lam(Viec::Xoay(90), &mut cfg);
    let goc: Vec<u16> = m.bang.as_ref().unwrap().trang.iter().map(|t| t.sua.goc).collect();
    assert_eq!(goc, [0, 0, 90, 0, 0], "chỉ trang đang hiện bị xoay");
    lam_moi(&mut m);
    assert!(m.thu_tu.is_empty(), "trang vừa xoay thành dọc: rời lưới ngay");
    m.loc_hs.dat_lai();
    lam_moi(&mut m);
    m.chon.chon_rieng(1);
    m.lam(Viec::Xoa, &mut cfg);
    let xoa: Vec<bool> = m.bang.as_ref().unwrap().trang.iter().map(|t| t.da_xoa()).collect();
    assert_eq!(xoa, [false, true, false, false, false]);
    lam_moi(&mut m);
    assert_eq!(m.thu_tu, [0, 2, 3, 4], "trang đã xoá rời lưới, trang khác còn nguyên");
}

/// Ô tick tính lại sau xoay: xoay trang ngang duy nhất → mục Ngang biến mất, điều kiện bỏ tick của nó cũng bỏ.
#[test]
fn xoay_trang_ngang_duy_nhat_mat_o_ngang() {
    let mut man = man_mix();
    man.loc_hs.mo = true;
    man.loc_hs.dk.ngang = false;
    let (man, mut h) = chay_kiem_a11y(man, false);
    assert!(h.query_by_label("Ngang").is_some() && h.query_by_label("Dọc").is_some());
    assert_eq!(ho_so_cua_luoi(&man.borrow()), [0, 1], "bỏ Ngang: chỉ trang dọc");
    man.borrow_mut().bang.as_mut().unwrap().xoay(TAT_CA, &[2], &[2], 90, false);
    h.run_steps(4);
    assert!(h.query_by_label("Ngang").is_none(), "không còn trang ngang: mất ô Ngang");
    assert!(h.query_by_label("Dọc").is_some());
    assert!(man.borrow().loc_hs.dk.ngang, "điều kiện của mục đã mất được bỏ");
    assert!(!man.borrow().dang_loc_ho_so());
    assert_eq!(man.borrow().thu_tu, [0, 1, 2, 3, 4], "hết lọc: đủ trang");
}
