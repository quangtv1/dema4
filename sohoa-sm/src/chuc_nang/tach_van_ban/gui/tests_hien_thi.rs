//! Test màn Tách cho Sắp xếp ▸ Lát văn bản và Hiển thị (ẩn trang theo loại): chọn trang, kéo thả, Ctrl+A, vẽ lưới.

use eframe::egui;
use egui_kittest::kittest::Queryable;

use crate::chung::cau_hinh::CauHinh;

use super::bang_trang::{BangTrang, HienThiTrang, Sua, TrangMeta};
use super::*;

/// 10 trang: 1 Index · 2-4 nội dung · 5 Split · 6 nội dung · 7 Trắng · 8 nội dung · 9 Split · 10 nội dung.
fn man_mau() -> ManTach {
    use crate::chuc_nang::tach_van_ban::core::phan_tich::NhanTuDong;
    use Nhan::*;
    let nhan = [Index, NoiDung, NoiDung, NoiDung, Split, NoiDung, Trang, NoiDung, Split, NoiDung];
    let trang: Vec<TrangMeta> = nhan.iter().enumerate().map(|(i, &n)| TrangMeta { ho_so: 0, so: i as u32 + 1, dung_luong: 1, rong: 595.0, cao: 842.0, dau_dai: false, tu_dong: Some(NhanTuDong { nhan: n, nghi_trang: false, nghi_xoay: None, nghi_tach: false }), sua: Sua::default() }).collect();
    let mut man = ManTach { bang: Some(BangTrang::moi(vec!["a.pdf".into()], trang)), ten_hien: vec!["a".into()], ten_cot: vec!["a".into()], thu_muc: "/x".into(), tab: Tab::HoSo, ..Default::default() };
    man.cap_nhat_thu_tu();
    man
}

const AN_TRANG: HienThiTrang = HienThiTrang { an_trang: true, an_index: false, an_noi_dung: false };
const AN_HET: HienThiTrang = HienThiTrang { an_trang: true, an_index: true, an_noi_dung: true };

#[test]
fn ctrl_a_chi_chon_trang_dang_hien() {
    let mut man = man_mau();
    let mut cfg = CauHinh::default();
    man.lam(Viec::DatAn(HienThiTrang { an_noi_dung: true, ..Default::default() }), &mut cfg);
    man.cap_nhat_thu_tu();
    assert_eq!(man.thu_tu, [0, 6], "còn Index + Trắng");
    man.lam(Viec::ChonTat, &mut cfg);
    assert_eq!(man.chon.theo_thu_tu(&man.thu_tu), [0, 6]);
    assert_eq!(man.chon.so_luong(), 2, "không chọn ngầm trang đang ẩn");
}

#[test]
fn bat_an_bo_chon_trang_vua_bi_an_va_giu_trang_con_hien() {
    let mut man = man_mau();
    let mut cfg = CauHinh::default();
    man.lam(Viec::ChonTat, &mut cfg);
    assert_eq!(man.chon.so_luong(), 10);
    man.lam(Viec::DatAn(AN_TRANG), &mut cfg);
    man.cap_nhat_thu_tu();
    assert_eq!(man.chon.so_luong(), 9, "trang Trắng vừa ẩn rời vùng chọn");
    assert!(!man.chon.co(6));
    // Thao tác trên vùng chọn không chạm trang ẩn: gán Index cho cả vùng chọn
    man.lam(Viec::Gan(Nhan::Index), &mut cfg);
    assert_eq!(man.bang.as_ref().unwrap().trang[6].nhan(), Nhan::Trang, "trang ẩn giữ nhãn cũ");
    // Bỏ ẩn: trang hiện lại ở đúng vị trí, chưa chọn
    man.lam(Viec::DatAn(HienThiTrang::default()), &mut cfg);
    man.cap_nhat_thu_tu();
    assert_eq!(man.thu_tu.len(), 10);
    assert!(!man.chon.co(6));
}

#[test]
fn an_trang_khong_doi_ket_qua_tach_cua_man() {
    let mut man = man_mau();
    let mut cfg = CauHinh::default();
    let truoc = man.bang.as_ref().unwrap().van_ban(0);
    man.lam(Viec::DatAn(AN_HET), &mut cfg);
    man.cap_nhat_thu_tu();
    assert!(man.thu_tu.is_empty());
    assert_eq!(man.bang.as_ref().unwrap().van_ban(0), truoc);
    assert!(!man.bang.as_ref().unwrap().chua_luu, "ẩn trang không đánh dấu chưa lưu");
}

#[test]
fn lat_van_ban_cap_nhat_khoi_va_cho_keo_tha_trang() {
    let mut man = man_mau();
    let mut cfg = CauHinh::default();
    man.lam(Viec::DatSap(Sap::LatVanBan), &mut cfg);
    man.cap_nhat_thu_tu();
    assert_eq!(man.khoi_vb.iter().map(|k| k.so_o).collect::<Vec<_>>(), [1, 3, 4, 2]);
    // Kéo thả khi Lát: đổi chỗ trang 3 (VB1) với trang 9 (VB3) → thứ tự đổi, khối tính lại
    man.chon.chon_rieng(2);
    man.lam(Viec::KeoTha(2, sap_xep::Dich::DoiCho(8)), &mut cfg);
    man.cap_nhat_thu_tu();
    assert_eq!(man.thu_tu[2], 8, "trang 9 đã lên vị trí 3");
    assert_eq!(man.khoi_vb.iter().map(|k| k.so_o).sum::<usize>(), 10);
    // Đổi sang sắp theo dung lượng: bỏ khối, không còn kéo thả
    man.lam(Viec::DatSap(Sap::DungLuongTang), &mut cfg);
    man.cap_nhat_thu_tu();
    assert!(man.khoi_vb.is_empty());
}

#[test]
fn lat_van_ban_trong_bo_loc_khac_khong_co_khoi() {
    let mut man = man_mau();
    let mut cfg = CauHinh::default();
    man.lam(Viec::DatSap(Sap::LatVanBan), &mut cfg);
    man.lam(Viec::DatLoc(Loc::Index), &mut cfg);
    man.cap_nhat_thu_tu();
    assert_eq!(man.thu_tu, [0]);
    assert!(man.khoi_vb.is_empty());
    man.lam(Viec::DatLoc(Loc::TatCa), &mut cfg);
    man.cap_nhat_thu_tu();
    assert_eq!(man.khoi_vb.len(), 4, "về Tất cả: Lát có lại");
}

/// Vẽ cả màn ở 3 trạng thái (Lát, Lát + ẩn một phần, ẩn hết) và mở menu Sắp xếp: không panic, trạng thái giữ nguyên.
#[test]
fn ve_luoi_lat_an_het_va_menu_sap_xep() {
    let man = std::rc::Rc::new(std::cell::RefCell::new(man_mau()));
    let m2 = man.clone();
    let mut cfg = CauHinh::default();
    let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1100.0, 700.0)).build_ui(move |ui| {
        crate::giao_dien::chu_de::cai_giao_dien(ui.ctx());
        m2.borrow_mut().ve(ui, &mut cfg);
    });
    h.run_steps(3);
    let mut cfg2 = CauHinh::default();
    man.borrow_mut().lam(Viec::DatSap(Sap::LatVanBan), &mut cfg2);
    h.run_steps(3);
    assert_eq!(man.borrow().khoi_vb.len(), 4);
    man.borrow_mut().lam(Viec::DatAn(AN_TRANG), &mut cfg2);
    h.run_steps(3);
    assert_eq!(man.borrow().thu_tu.len(), 9);
    // Bấm nút Sắp xếp (hiện tên "Lát văn bản") mở menu
    h.get_by_label("Lát văn bản").click();
    h.run_steps(3);
    assert!(h.query_by_label("Ẩn trang trắng").is_some(), "menu có dòng Hiển thị");
    assert!(h.query_by_label("Ẩn trang index").is_some() && h.query_by_label("Ẩn nội dung").is_some());
    // Tick Ẩn nội dung: menu giữ mở, trạng thái đổi
    h.get_by_label("Ẩn nội dung").click();
    h.run_steps(3);
    assert!(man.borrow().an.an_noi_dung);
    assert!(h.query_by_label("Ẩn nội dung").is_some(), "menu còn mở sau khi tick");
    // Tick nốt 2 ô còn lại → ẩn hết, lưới hiện dòng nhắc
    h.get_by_label("Ẩn trang index").click();
    h.run_steps(3);
    man.borrow_mut().lam(Viec::DatAn(AN_HET), &mut CauHinh::default());
    h.run_steps(3);
    assert!(man.borrow().thu_tu.is_empty());
    assert_eq!(man.borrow().an, AN_HET);
}
