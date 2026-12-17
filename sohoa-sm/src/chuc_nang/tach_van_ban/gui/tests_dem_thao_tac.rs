//! Bộ đếm thao tác theo thư mục: đếm đúng từng loại, lưu kho khứ hồi, popup mở lại thư mục làm dở, Phân tích lại xoá sạch.

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

use eframe::egui;

use crate::chung::cau_hinh::CauHinh;
use crate::chung::du_lieu_an::thu_muc_an;
use crate::chung::phan_tich::phan_tich_trang::CauHinhPhanTich;
use crate::chuc_nang::tach_van_ban::core::dem_thao_tac;
use crate::chuc_nang::tach_van_ban::core::phan_tich::NhanTuDong;
use crate::chuc_nang::tach_van_ban::core::xoa_ghim_trang::{self, HinhXoa, LanXoa, TapTrang};

use super::bang_trang::{BangTrang, Loc, Nhom, Sua, TrangMeta};
use super::sap_xep::Dich;
use egui_kittest::kittest::Queryable;
use super::*;

fn man_mau(loc: Loc) -> ManTach {
    let trang: Vec<TrangMeta> = (1..=8)
        .map(|so| TrangMeta { ho_so: 0, so, dung_luong: 1, rong: 595.0, cao: 842.0, dau_dai: false, tu_dong: Some(NhanTuDong { nhan: Nhan::NoiDung, nghi_trang: so % 2 == 0, nghi_xoay: if so % 2 == 1 { Some(90) } else { None }, nghi_tach: false }), sua: Sua::default() })
        .collect();
    let mut m = ManTach { bang: Some(BangTrang::moi(vec!["a.pdf".into()], trang)), ten_hien: vec!["a".into()], ten_cot: vec!["a".into()], thu_muc: "/x".into(), tab: Tab::HoSo, loc, loc_menu: loc, ..Default::default() };
    m.cap_nhat_thu_tu();
    m
}

#[test]
fn dem_cong_mot_moi_loai_thao_tac_khong_dem_hoan_tac_va_xem() {
    let mut cfg = CauHinh::default();
    let mut m = man_mau(Loc::TatCa);
    let tat_ca = m.thu_tu.clone();
    // Gán nhiều trang một lần = 1
    m.chon.chon_tat(&tat_ca);
    m.lam(Viec::Gan(Nhan::Index), &mut cfg);
    assert_eq!(m.dem.tong, 1);
    // Chưa chọn trang nào: không đổi gì → không đếm
    m.chon.bo_het();
    m.lam(Viec::Xoay(90), &mut cfg);
    assert_eq!(m.dem.tong, 1);
    // Xoay
    m.chon.chon_rieng(0);
    m.lam(Viec::Xoay(90), &mut cfg);
    assert_eq!(m.dem.tong, 2);
    // Hoàn tác / làm lại không đổi
    m.lam(Viec::HoanTac, &mut cfg);
    m.lam(Viec::LamLai, &mut cfg);
    assert_eq!(m.dem.tong, 2);
    // Xoá trang (bỏ nhãn)
    m.chon.chon_rieng(1);
    m.lam(Viec::Xoa, &mut cfg);
    assert_eq!(m.dem.tong, 3);
    // Kéo đổi thứ tự
    m.chon.chon_rieng(0);
    m.lam(Viec::KeoTha(0, Dich::Sau(3)), &mut cfg);
    assert_eq!(m.dem.tong, 4);
    m.cap_nhat_thu_tu();
    // Đảo ngược
    let ds: Vec<u32> = m.thu_tu[2..5].to_vec();
    m.chon.chon_tat(&ds);
    m.lam(Viec::DaoNguoc, &mut cfg);
    assert_eq!(m.dem.tong, 5);
    // Chỉ xem: chọn, lọc, sắp xếp, phóng to, bỏ chọn
    m.lam(Viec::ChonTat, &mut cfg);
    m.lam(Viec::BoChon, &mut cfg);
    m.lam(Viec::DatSap(Sap::ThuTu), &mut cfg);
    m.lam(Viec::PhongTo(0), &mut cfg);
    m.lam(Viec::DatLoc(Loc::Index), &mut cfg);
    m.lam(Viec::MoCatNangCao, &mut cfg);
    assert_eq!(m.dem.tong, 5);
    assert!(m.dem_doi);
}

#[test]
fn dem_duyet_nghi_trang_va_xac_nhan_xoay() {
    let mut cfg = CauHinh::default();
    let mut m = man_mau(Loc::NghiTrang);
    m.chon.chon_rieng(1);
    m.lam(Viec::DuyetNghiTrang(Nhan::Trang), &mut cfg);
    assert_eq!(m.dem.tong, 1);
    m.loc = Loc::NghiXoay;
    m.cap_nhat_thu_tu();
    m.chon.chon_rieng(0);
    m.lam(Viec::XacNhanXoay, &mut cfg);
    assert_eq!(m.dem.tong, 2);
}

#[test]
fn kho_dem_khu_hoi_kho_cu_bang_khong_du_lieu_cut_khong_panic() {
    use crate::chung::kho::KHAC_TU;
    let goc = std::env::temp_dir().join(format!("dema4_dem_kho_{}", std::process::id()));
    std::fs::create_dir_all(&goc).unwrap();
    let mut k = crate::chung::kho::kho();
    assert_eq!(dem_thao_tac::doc(&mut k, &goc), Default::default(), "kho cũ không có bản ghi → 0");
    let d = dem_thao_tac::DemThaoTac { tong: 12, luc_cuoi: 1_700_000_000 };
    dem_thao_tac::ghi(&mut k, &goc, &d);
    k.day().unwrap();
    assert_eq!(dem_thao_tac::doc(&mut k, &goc), d);
    // Thư mục khác không dùng chung
    let khac = goc.join("con");
    std::fs::create_dir_all(&khac).unwrap();
    assert_eq!(dem_thao_tac::doc(&mut k, &khac).tong, 0);
    // Bản ghi cụt → đọc như 0
    k.ghi_khac(dem_thao_tac::DEM_THAO_TAC, (crate::chung::du_lieu_an::khoa_thu_muc(&goc), 0), &[1, 2, 3]);
    assert_eq!(dem_thao_tac::doc(&mut k, &goc).tong, 0);
    k.ghi_khac(dem_thao_tac::DEM_THAO_TAC, (crate::chung::du_lieu_an::khoa_thu_muc(&goc), 0), &[]);
    let _ = (k.day(), KHAC_TU);
    drop(k);
    let _ = std::fs::remove_dir_all(&goc);
}

fn cho_xong(m: &mut ManTach, ch: &CauHinhPhanTich) {
    let t = std::time::Instant::now();
    while m.dang_chay() {
        assert!(t.elapsed() < std::time::Duration::from_secs(30));
        std::thread::sleep(std::time::Duration::from_millis(20));
        m.nhan_su_kien(ch, None);
    }
}

fn thu_muc_mau(ten: &str) -> std::path::PathBuf {
    let goc = std::env::temp_dir().join(format!("dema4_{ten}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&goc);
    std::fs::create_dir_all(&goc).unwrap();
    crate::chung::thu_nghiem::tao_pdf(&goc.join("a.pdf"), 4);
    goc
}

fn lan_mau() -> LanXoa {
    LanXoa { hinh: HinhXoa::chu_nhat(0.1, 0.2, 0.3, 0.1), trang: TapTrang::moi([1, 3], Default::default()), chan: vec![], ai: false, nen_trang: true }
}

/// Mở thư mục, làm `n` thao tác thật (gán nhãn, xoá ghim), lưu rồi đóng.
fn lam_do(goc: &Path, cfg: &mut CauHinh, ch: &CauHinhPhanTich) {
    let mut m = ManTach { thu_muc: goc.display().to_string(), ..Default::default() };
    m.bam_phan_tich(ch);
    cho_xong(&mut m, ch);
    m.cap_nhat_thu_tu();
    let k = m.thu_tu[0];
    m.chon.chon_rieng(k);
    m.lam(Viec::Gan(Nhan::Index), cfg);
    m.lam(Viec::Xoay(90), cfg);
    m.bang.as_mut().unwrap().them_xoa_ghim(Nhom::VanBan, 0, lan_mau(), &[]);
    m.dem_them();
    assert_eq!(m.dem.tong, 3);
    m.ghi_het_xuong_dia();
}

#[test]
fn mo_lai_nap_bo_dem_va_phan_tich_lai_xoa_sach() {
    let goc = thu_muc_mau("dem_mo_lai");
    let mut cfg = CauHinh { quet_ma: false, quet_xoay: false, ..Default::default() };
    let ch = cfg.cau_hinh_phan_tich();
    lam_do(&goc, &mut cfg, &ch);
    // Mở lại: bộ đếm nạp từ kho, có popup
    let mut m = ManTach { thu_muc: goc.display().to_string(), ..Default::default() };
    m.bam_phan_tich(&ch);
    cho_xong(&mut m, &ch);
    assert_eq!(m.dem.tong, 3);
    assert_eq!(m.hoi_phien_dang_do.map(|d| d.tong), Some(3));
    assert!(m.can_hoi_phan_tich_lai());
    assert!(m.chu_hoi_phan_tich_lai().contains("*3 thao tác*"));
    // Phân tích lại: hỏi, xác nhận → mọi thứ về 0, không còn trong kho
    m.bam_phan_tich(&ch);
    assert!(m.hoi_phan_tich_lai);
    m.hoi_phan_tich_lai = false;
    m.bat_dau(&ch, true);
    cho_xong(&mut m, &ch);
    assert_eq!(m.dem.tong, 0);
    assert!(m.hoi_phien_dang_do.is_none(), "ngay sau Phân tích lại không popup");
    assert!(!m.co_xoa_ghim() && !m.co_sua_tay());
    let id = m.phien.as_ref().unwrap().ho_so[0].id.unwrap();
    {
        let mut k = crate::chung::kho::kho();
        assert!(xoa_ghim_trang::doc_kho(&mut k, id).lan.is_empty());
        let d = dem_thao_tac::doc(&mut k, &goc);
        assert_eq!(d.tong, 0);
        assert!(d.luc_cuoi > 0);
    }
    drop(m);
    let mut m2 = ManTach { thu_muc: goc.display().to_string(), ..Default::default() };
    m2.bam_phan_tich(&ch);
    cho_xong(&mut m2, &ch);
    assert!(m2.hoi_phien_dang_do.is_none() && m2.dem.tong == 0);
    assert!(!m2.can_hoi_phan_tich_lai());
    drop(m2);
    let _ = std::fs::remove_dir_all(thu_muc_an(&goc));
    let _ = std::fs::remove_dir_all(&goc);
}

fn chay_den(h: &mut egui_kittest::Harness<'_>, dieu_kien: impl Fn() -> bool) {
    let t = std::time::Instant::now();
    while !dieu_kien() {
        assert!(t.elapsed() < std::time::Duration::from_secs(30), "quá hạn chờ");
        std::thread::sleep(std::time::Duration::from_millis(20));
        h.step();
    }
    h.run_steps(2);
}

/// Cả 2 kiểu hộp: popup đúng chữ + giờ; "Tiếp tục" đóng; "Phân tích lại từ đầu" → hộp hỏi có "N thao tác" → xác nhận về 0.
fn kiem_popup(red_hat: bool) {
    use crate::chung::cau_hinh::{CauHinhGiaoDien, MauGiaoDien};
    use crate::giao_dien::chu_de::{self, ChuDe};
    let goc = thu_muc_mau(if red_hat { "popup_rh" } else { "popup_thuong" });
    let mut cfg0 = CauHinh { quet_ma: false, quet_xoay: false, ..Default::default() };
    let ch = cfg0.cau_hinh_phan_tich();
    lam_do(&goc, &mut cfg0, &ch);
    let luc = {
        let mut k = crate::chung::kho::kho();
        dem_thao_tac::doc(&mut k, &goc).luc_cuoi
    };
    let man = Rc::new(RefCell::new(ManTach { thu_muc: goc.display().to_string(), ..Default::default() }));
    let m2 = man.clone();
    let mut cfg = cfg0.clone();
    let mau = if red_hat { MauGiaoDien::RedHat } else { MauGiaoDien::CoDien };
    let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1100.0, 700.0)).build_ui(move |ui| {
        chu_de::dat(ui.ctx(), ChuDe::tu_cau_hinh(&CauHinhGiaoDien { mau, ..Default::default() }));
        chu_de::cai_giao_dien(ui.ctx());
        m2.borrow_mut().ve(ui, &mut cfg);
    });
    h.run_steps(3);
    man.borrow_mut().bam_phan_tich(&ch);
    let m3 = man.clone();
    chay_den(&mut h, || m3.borrow().hoi_phien_dang_do.is_some());
    h.get_by_label(&format!("Phiên làm cuối được load: {}", dem_thao_tac::chu_gio(luc)));
    h.get_by_label("Tổng số thao tác: 3");
    // Tiếp tục: đóng, không hỏi lại
    h.get_by_label("Tiếp tục").click();
    h.run_steps(3);
    assert!(man.borrow().hoi_phien_dang_do.is_none() && !man.borrow().hoi_phan_tich_lai);
    assert_eq!(man.borrow().dem.tong, 3);
    // Mở lại popup rồi chọn Phân tích lại từ đầu
    let dem = man.borrow().dem;
    man.borrow_mut().hoi_phien_dang_do = Some(dem);
    h.run_steps(3);
    h.get_by_label("Phân tích lại từ đầu").click();
    h.run_steps(3);
    assert!(man.borrow().hoi_phien_dang_do.is_none() && man.borrow().hoi_phan_tich_lai);
    assert!(man.borrow().chu_hoi_phan_tich_lai().contains("3 thao tác"));
    // Cùng chữ với nút Phân tích lại trên thanh công cụ: nút của hộp hỏi nằm sau cùng
    h.query_all_by_label("Phân tích lại").last().expect("nút trong hộp hỏi").click();
    let m3 = man.clone();
    chay_den(&mut h, || m3.borrow().bang.is_some() && !m3.borrow().dang_chay());
    {
        let m = man.borrow();
        assert_eq!(m.dem.tong, 0);
        assert!(m.hoi_phien_dang_do.is_none());
        assert!(!m.co_xoa_ghim() && !m.co_sua_tay());
    }
    drop(h);
    let mut m4 = ManTach { thu_muc: goc.display().to_string(), ..Default::default() };
    m4.bam_phan_tich(&ch);
    cho_xong(&mut m4, &ch);
    assert!(m4.hoi_phien_dang_do.is_none() && m4.dem.tong == 0, "mở lại không popup");
    drop(m4);
    let _ = std::fs::remove_dir_all(thu_muc_an(&goc));
    let _ = std::fs::remove_dir_all(&goc);
}

#[test]
fn popup_phien_dang_do_kieu_thuong() {
    kiem_popup(false);
}

#[test]
fn popup_phien_dang_do_kieu_red_hat() {
    kiem_popup(true);
}

fn chu_bao(m: &ManTach) -> String {
    m.bao_noi.as_ref().map(|(c, _)| c.clone()).unwrap_or_default()
}

/// Mỗi loại thao tác được đếm đều có thông báo nổi đúng chữ; kéo / đảo thứ tự còn đặt nháy ô trên lưới.
#[test]
fn thong_bao_noi_cho_tung_loai_thay_doi() {
    let mut cfg = CauHinh::default();
    let mut m = man_mau(Loc::TatCa);
    m.chon.chon_rieng(0);
    m.lam(Viec::Xoay(90), &mut cfg);
    assert_eq!(chu_bao(&m), "Đã xoay a.1 90°");
    let ds: Vec<u32> = m.thu_tu[..3].to_vec();
    m.chon.chon_tat(&ds);
    m.lam(Viec::Xoay(180), &mut cfg);
    assert_eq!(chu_bao(&m), "Đã xoay 3 trang 180°");
    m.chon.chon_rieng(1);
    m.lam(Viec::Xoa, &mut cfg);
    assert_eq!(chu_bao(&m), "Đã xoá trang a.2");
    m.chon.bo_het();
    m.chon.chon_tat(&[4, 5, 6]);
    m.lam(Viec::Xoa, &mut cfg);
    assert_eq!(chu_bao(&m), "Đã xoá 3 trang");
    m.cap_nhat_thu_tu();
    // Kéo 1 trang tới sau trang khác: tên tính theo vị trí trước khi đổi; ô được nháy + cuộn tới
    m.chon.chon_rieng(0);
    m.lam(Viec::KeoTha(0, Dich::Sau(2)), &mut cfg);
    assert_eq!(chu_bao(&m), "Đã chuyển trang a.1 tới sau a.3");
    assert_eq!(m.nhay_o.as_ref().map(|(d, _)| d.clone()), Some(vec![0]));
    assert_eq!(m.cuon_toi, Some(0));
    m.cap_nhat_thu_tu();
    m.chon.bo_het();
    m.chon.chon_tat(&[0, 2]);
    m.lam(Viec::DaoNguoc, &mut cfg);
    assert!(chu_bao(&m).starts_with("Đã đảo ngược thứ tự 2 trang"), "{}", chu_bao(&m));
    // Hoàn tác / chỉ xem: không thông báo mới
    m.bao_noi = None;
    m.lam(Viec::HoanTac, &mut cfg);
    m.lam(Viec::ChonTat, &mut cfg);
    assert!(m.bao_noi.is_none());
}

#[test]
fn bao_thay_doi_dat_thong_bao_noi() {
    let mut m = ManTach::default();
    m.bao_thay_doi("Đã xoay a.5 90°".into());
    assert_eq!(chu_bao(&m), "Đã xoay a.5 90°");
}
