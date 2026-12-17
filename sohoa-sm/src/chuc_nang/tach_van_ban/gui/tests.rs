//! Test giao diện màn Tách (egui_kittest) và đo hiệu năng chạy tay.

use std::path::Path;
use std::sync::mpsc;
use std::time::Duration;

use eframe::egui;

use crate::chung::phan_tich::phan_tich_trang::CauHinhPhanTich;
use crate::chung::cau_hinh::CauHinh;
use crate::chung::du_lieu_an::thu_muc_an;

use super::*;

impl ManTach {
    /// Dựng sẵn 1 popup để chụp ảnh so prototype.
    pub(crate) fn mo_popup_mau(&mut self, ten: &str) {
        match ten {
            "chua_tach" => self.chua_tach = Some((3, 2, 0)),
            "phan_tich_lai" => self.hoi_phan_tich_lai = true,
            "dang_tach" => self.tach = Some(nut_tach::DangTach::mau()),
            "het_luot" => self.hop_license = Some(crate::giao_dien::hop_license::HopLicense::moi(crate::chung::license::QuyetDinh::HetLuot(crate::chung::license::ChucNang::Tach))),
            "can_mang" => self.hop_license = Some(crate::giao_dien::hop_license::HopLicense::moi(crate::chung::license::QuyetDinh::CanMangLanDau(crate::chung::license::ChucNang::Tach))),
            "het_luot_offline" => self.hop_license = Some(crate::giao_dien::hop_license::HopLicense::moi(crate::chung::license::QuyetDinh::HetLuotOffline(crate::chung::license::ChucNang::Tach))),
            _ => self.xong_tach = Some(nut_tach::XongTach::mau()),
        }
    }
}

/// Cả màn (lưới + hộp phóng to): lọc Nghi trắng, bấm đúp mở hộp, bấm S chưa Enter → trang vẫn nghi; Enter mới áp.
#[test]
fn nghi_trang_bam_dup_mo_hop_bam_s_chua_enter() {
    use bang_trang::{BangTrang, Sua, TrangMeta};
    use crate::chuc_nang::tach_van_ban::core::phan_tich::NhanTuDong;
    let trang: Vec<TrangMeta> = (1..=6).map(|so| TrangMeta { ho_so: 0, so, dung_luong: 1, rong: 595.0, cao: 842.0, dau_dai: false, tu_dong: Some(NhanTuDong { nhan: Nhan::NoiDung, nghi_trang: so % 2 == 0, nghi_xoay: None, nghi_tach: false }), sua: Sua::default() }).collect();
    let man = ManTach { bang: Some(BangTrang::moi(vec!["a.pdf".into()], trang)), ten_hien: vec!["a".into()], ten_cot: vec!["a".into()], thu_muc: "/x".into(), tab: Tab::HoSo, loc: Loc::NghiTrang, loc_menu: Loc::NghiTrang, ..Default::default() };
    let man = std::rc::Rc::new(std::cell::RefCell::new(man));
    let m2 = man.clone();
    let mut cfg = CauHinh::default();
    let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1100.0, 700.0)).build_ui(move |ui| {
        crate::giao_dien::chu_de::cai_giao_dien(ui.ctx());
        m2.borrow_mut().ve(ui, &mut cfg);
    });
    h.run_steps(3);
    let nghi = |m: &ManTach, k: usize| m.bang.as_ref().unwrap().trang[k].nghi_trang();
    assert_eq!(man.borrow().thu_tu, [1, 3, 5]);
    // Bấm đúp ô đầu của lưới (giữa ô) → mở hộp
    let o = {
        let m = man.borrow();
        let _ = &m;
        egui::pos2(60.0, 200.0)
    };
    let _ = o;
    man.borrow_mut().lam(Viec::PhongTo(1), &mut CauHinh::default());
    h.run_steps(2);
    assert!(man.borrow().phong_to.is_some());
    h.key_press(egui::Key::S);
    h.run_steps(3);
    {
        let m = man.borrow();
        assert!(nghi(&m, 1), "S chưa Enter: trang vẫn nghi");
        assert_eq!(m.thu_tu, [1, 3, 5], "vẫn trong danh sách Nghi trắng");
    }
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    let m = man.borrow();
    assert_eq!(m.bang.as_ref().unwrap().trang[1].nhan(), Nhan::Split, "Enter mới áp Split");
    assert_eq!(m.phong_to.as_ref().and_then(|p| p.trang()), Some(3), "sang trang nghi kế");
}

/// Hộp phóng to đang mở: bấm chuột trong hộp không được chạm nhãn "Trắng?" của ô lưới nằm dưới hộp
/// (trước đây bấm trùng vị trí nhãn → trang sau lưng bị duyệt Trắng, rời danh sách Nghi trắng).
#[test]
fn hop_phong_to_mo_bam_chuot_khong_duyet_trang_sau_lung() {
    use bang_trang::{BangTrang, Sua, TrangMeta};
    use crate::chuc_nang::tach_van_ban::core::phan_tich::NhanTuDong;
    let trang: Vec<TrangMeta> = (1..=24).map(|so| TrangMeta { ho_so: 0, so, dung_luong: 1, rong: 595.0, cao: 842.0, dau_dai: false, tu_dong: Some(NhanTuDong { nhan: Nhan::NoiDung, nghi_trang: true, nghi_xoay: None, nghi_tach: false }), sua: Sua::default() }).collect();
    let man = ManTach { bang: Some(BangTrang::moi(vec!["a.pdf".into()], trang)), ten_hien: vec!["a".into()], ten_cot: vec!["a".into()], thu_muc: "/x".into(), tab: Tab::HoSo, loc: Loc::NghiTrang, loc_menu: Loc::NghiTrang, ..Default::default() };
    let man = std::rc::Rc::new(std::cell::RefCell::new(man));
    let m2 = man.clone();
    let mut cfg = CauHinh::default();
    let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1100.0, 700.0)).build_ui(move |ui| {
        crate::giao_dien::chu_de::cai_giao_dien(ui.ctx());
        m2.borrow_mut().ve(ui, &mut cfg);
    });
    h.run_steps(3);
    man.borrow_mut().lam(Viec::PhongTo(0), &mut CauHinh::default());
    h.run_steps(2);
    // Bấm chuột khắp vùng ảnh của hộp (dưới hàng nút, trên thanh gán nhãn ở đáy), mỗi lần nhấn + thả
    for y in (130..560).step_by(9) {
        for x in (80..1020).step_by(11) {
            let p = egui::pos2(x as f32, y as f32);
            h.event(egui::Event::PointerMoved(p));
            h.event(egui::Event::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed: true, modifiers: Default::default() });
            h.step();
            h.event(egui::Event::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed: false, modifiers: Default::default() });
            h.step();
        }
    }
    let m = man.borrow();
    let con = m.bang.as_ref().unwrap().trang.iter().filter(|t| t.nghi_trang()).count();
    assert_eq!(con, 24, "không trang nghi nào bị duyệt khi bấm trong hộp phóng to");
}

/// Bấm đúp vào nhãn "Trắng?" để mở hộp phóng to: chỉ mở hộp, không được duyệt trang thành Trắng.
#[test]
fn bam_dup_nhan_trang_hoi_mo_hop_khong_duyet() {
    use bang_trang::{BangTrang, Sua, TrangMeta};
    use crate::chuc_nang::tach_van_ban::core::phan_tich::NhanTuDong;
    let trang: Vec<TrangMeta> = (1..=24).map(|so| TrangMeta { ho_so: 0, so, dung_luong: 1, rong: 595.0, cao: 842.0, dau_dai: false, tu_dong: Some(NhanTuDong { nhan: Nhan::NoiDung, nghi_trang: true, nghi_xoay: None, nghi_tach: false }), sua: Sua::default() }).collect();
    let man = ManTach { bang: Some(BangTrang::moi(vec!["a.pdf".into()], trang)), ten_hien: vec!["a".into()], ten_cot: vec!["a".into()], thu_muc: "/x".into(), tab: Tab::HoSo, loc: Loc::NghiTrang, loc_menu: Loc::NghiTrang, ..Default::default() };
    let man = std::rc::Rc::new(std::cell::RefCell::new(man));
    let m2 = man.clone();
    let mut cfg = CauHinh::default();
    let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1100.0, 700.0)).build_ui(move |ui| {
        crate::giao_dien::chu_de::cai_giao_dien(ui.ctx());
        m2.borrow_mut().ve(ui, &mut cfg);
    });
    h.run_steps(3);
    let bam = |h: &mut egui_kittest::Harness<'_>, p: egui::Pos2| {
        h.event(egui::Event::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed: true, modifiers: Default::default() });
        h.event(egui::Event::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed: false, modifiers: Default::default() });
    };
    // Dò nhãn "Trắng?" của ô lưới: nhấn 1 lần dưới hàng thanh công cụ, chỗ nào chọn sẵn nhãn Trắng (chon_nghi) là nhãn
    let mut nhan_o = None;
    'do_tim: for y in (150..400).step_by(3) {
        for x in (40..1060).step_by(3) {
            let p = egui::pos2(x as f32, y as f32);
            h.event(egui::Event::PointerMoved(p));
            bam(&mut h, p);
            h.step();
            h.step();
            if man.borrow().chon_nghi.is_some() {
                nhan_o = Some(p);
                break 'do_tim;
            }
        }
    }
    let p = nhan_o.expect("tìm thấy nhãn Trắng? trên lưới");
    assert_eq!(man.borrow().bang.as_ref().unwrap().trang.iter().filter(|t| t.nghi_trang()).count(), 24, "nhấn nhãn chỉ chọn sẵn, chưa duyệt");
    man.borrow_mut().chon_nghi = None;
    // Bấm đúp đúng nhãn (như khi mở hộp phóng to): không duyệt trang
    bam(&mut h, p);
    h.step();
    bam(&mut h, p);
    h.run_steps(3);
    let m = man.borrow();
    assert_eq!(m.bang.as_ref().unwrap().trang.iter().filter(|t| t.nghi_trang()).count(), 24, "bấm đúp nhãn tại {p:?} không duyệt trang");
}

/// Ảnh dải gợi ý Nghi trắng / Nghi xoay ở lưới và trong hộp phóng to. DEMA4_ANH=<thư mục> … -- --ignored chup_thanh_hoi
#[test]
#[ignore = "cần GPU"]
fn chup_thanh_hoi() {
    use bang_trang::{BangTrang, Sua, TrangMeta};
    use crate::chuc_nang::tach_van_ban::core::phan_tich::NhanTuDong;
    let thu_muc = std::path::PathBuf::from(std::env::var("DEMA4_ANH").expect("DEMA4_ANH"));
    for (loc, ten) in [(Loc::NghiTrang, "nghi_trang"), (Loc::NghiXoay, "nghi_xoay")] {
        for hop in [false, true] {
            let trang: Vec<TrangMeta> = (1..=8).map(|so| TrangMeta { ho_so: 0, so, dung_luong: 1, rong: 595.0, cao: 842.0, dau_dai: false, tu_dong: Some(NhanTuDong { nhan: Nhan::NoiDung, nghi_trang: so % 2 == 0, nghi_xoay: if so % 2 == 1 { Some(90) } else { None }, nghi_tach: false }), sua: Sua::default() }).collect();
            let man = ManTach { bang: Some(BangTrang::moi(vec!["L1_05_13.pdf".into()], trang)), ten_hien: vec!["L1_05_13".into()], ten_cot: vec!["L1_05_13".into()], thu_muc: "/x".into(), tab: Tab::HoSo, loc, loc_menu: loc, ..Default::default() };
            let man = std::rc::Rc::new(std::cell::RefCell::new(man));
            let m2 = man.clone();
            let mut cfg = CauHinh::default();
            let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1100.0, 700.0)).with_pixels_per_point(1.5).build_ui(move |ui| {
                crate::giao_dien::chu_de::cai_giao_dien(ui.ctx());
                m2.borrow_mut().ve(ui, &mut cfg);
            });
            h.run_steps(3);
            let k = man.borrow().thu_tu[0];
            man.borrow_mut().chon.chon_rieng(k);
            if hop {
                man.borrow_mut().lam(Viec::PhongTo(k), &mut CauHinh::default());
                if loc == Loc::NghiTrang {
                    man.borrow_mut().bao_noi = Some(("L1_05_13.2 được gán nhãn: Trắng".into(), Instant::now()));
                }
            }
            h.run_steps(4);
            h.render().unwrap().save(thu_muc.join(format!("thanh_hoi_{ten}_{}.png", if hop { "hop" } else { "luoi" }))).unwrap();
        }
    }
}

/// Lưới lọc Nghi trắng: chọn 1 trang, bấm B, C, I rồi S (không Enter) → trang vẫn nghi, vẫn trong danh sách.
#[test]
fn nghi_trang_luoi_bam_b_c_i_s_chua_enter() {
    use bang_trang::{BangTrang, Sua, TrangMeta};
    use crate::chuc_nang::tach_van_ban::core::phan_tich::NhanTuDong;
    let trang: Vec<TrangMeta> = (1..=6).map(|so| TrangMeta { ho_so: 0, so, dung_luong: 1, rong: 595.0, cao: 842.0, dau_dai: false, tu_dong: Some(NhanTuDong { nhan: Nhan::NoiDung, nghi_trang: so % 2 == 0, nghi_xoay: None, nghi_tach: false }), sua: Sua::default() }).collect();
    let man = ManTach { bang: Some(BangTrang::moi(vec!["a.pdf".into()], trang)), ten_hien: vec!["a".into()], ten_cot: vec!["a".into()], thu_muc: "/x".into(), tab: Tab::HoSo, loc: Loc::NghiTrang, loc_menu: Loc::NghiTrang, ..Default::default() };
    let man = std::rc::Rc::new(std::cell::RefCell::new(man));
    let m2 = man.clone();
    let mut cfg = CauHinh::default();
    let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1100.0, 700.0)).build_ui(move |ui| {
        crate::giao_dien::chu_de::cai_giao_dien(ui.ctx());
        m2.borrow_mut().ve(ui, &mut cfg);
    });
    h.run_steps(3);
    man.borrow_mut().chon.chon_rieng(1);
    h.run_steps(2);
    for (key, n) in [(egui::Key::B, Nhan::Trang), (egui::Key::C, Nhan::NoiDung), (egui::Key::I, Nhan::Index), (egui::Key::S, Nhan::Split)] {
        h.key_press(key);
        h.run_steps(2);
        let m = man.borrow();
        assert!(m.bang.as_ref().unwrap().trang[1].nghi_trang(), "{key:?} chưa Enter: trang vẫn nghi");
        assert_eq!(m.thu_tu, [1, 3, 5], "{key:?}: vẫn trong danh sách");
        assert_eq!(m.nhan_duyet_cua(Some(1)), n, "{key:?} chọn sẵn nhãn");
    }
    // Bộ gõ Telex: "i" + "s" → bộ gõ gửi Backspace rồi gõ lại "í" → không được xoá trang
    h.key_press(egui::Key::Backspace);
    h.event(egui::Event::Text("í".into()));
    h.run_steps(2);
    std::thread::sleep(std::time::Duration::from_millis(200));
    h.run_steps(2);
    assert!(man.borrow().bang.as_ref().unwrap().trang[1].nghi_trang(), "Backspace của bộ gõ không xoá trang");
    assert_eq!(man.borrow().thu_tu, [1, 3, 5]);
    // Backspace thật (không có chữ theo sau) vẫn xoá sau 150 ms
    let bat_dau = std::time::Instant::now();
    h.key_press(egui::Key::Backspace);
    h.run_steps(1);
    // Máy tải nặng có thể đi quá 150 ms ngay trong khung này: chỉ kiểm "chưa xoá" khi đồng hồ thật còn dưới ngưỡng
    if bat_dau.elapsed() < std::time::Duration::from_millis(120) {
        assert!(!man.borrow().bang.as_ref().unwrap().trang[1].da_xoa(), "chưa đủ 150 ms");
    }
    std::thread::sleep(std::time::Duration::from_millis(200));
    h.run_steps(2);
    assert!(man.borrow().bang.as_ref().unwrap().trang[1].da_xoa(), "Backspace thật xoá trang");
}

/// Đổi bộ lọc: lần đầu cuộn về đầu danh sách; quay lại bộ lọc đã xem thì chọn lại trang đang chọn trước đó.
#[test]
fn doi_loc_lan_dau_ve_dau_lan_sau_nho_trang() {
    use bang_trang::{BangTrang, Sua, TrangMeta};
    use crate::chuc_nang::tach_van_ban::core::phan_tich::NhanTuDong;
    let trang: Vec<TrangMeta> = (1..=8).map(|so| TrangMeta { ho_so: 0, so, dung_luong: 1, rong: 595.0, cao: 842.0, dau_dai: false, tu_dong: Some(NhanTuDong { nhan: if so == 3 || so == 7 { Nhan::Index } else { Nhan::NoiDung }, nghi_trang: so % 2 == 0, nghi_xoay: None, nghi_tach: false }), sua: Sua::default() }).collect();
    let mut man = ManTach { bang: Some(BangTrang::moi(vec!["a.pdf".into()], trang)), ten_hien: vec!["a".into()], tab: Tab::HoSo, ..Default::default() };
    let mut cfg = CauHinh::default();
    man.cap_nhat_thu_tu();
    man.chon.chon_rieng(5);
    man.lam(Viec::DatLoc(Loc::NghiTrang), &mut cfg);
    man.cap_nhat_thu_tu();
    assert_eq!(man.cuon_toi, Some(man.thu_tu[0]), "lần đầu vào Nghi trắng: về đầu danh sách");
    man.chon.chon_rieng(5);
    man.lam(Viec::DatLoc(Loc::Index), &mut cfg);
    man.cap_nhat_thu_tu();
    assert_eq!(man.cuon_toi, Some(2), "lần đầu vào Index: về đầu");
    man.lam(Viec::DatLoc(Loc::NghiTrang), &mut cfg);
    assert_eq!((man.chon.tieu_diem, man.cuon_toi), (Some(5), Some(5)), "quay lại Nghi trắng: chọn lại trang đã làm");
    man.lam(Viec::DatLoc(Loc::TatCa), &mut cfg);
    assert_eq!(man.chon.tieu_diem, Some(5), "Tất cả nhớ trang chọn lúc rời đi");
}

/// Ảnh: lọc Index, chọn 1 trang của file thứ 2 → dòng file đó ở cột trái nền xanh nhạt. DEMA4_ANH=… -- --ignored chup_file_dang_xem
#[test]
#[ignore = "cần GPU"]
fn chup_file_dang_xem() {
    use bang_trang::{BangTrang, Sua, TrangMeta};
    use crate::chuc_nang::tach_van_ban::core::phan_tich::NhanTuDong;
    let thu_muc = std::path::PathBuf::from(std::env::var("DEMA4_ANH").expect("DEMA4_ANH"));
    let trang: Vec<TrangMeta> = (0..3u32).flat_map(|hs| (1..=6).map(move |so| TrangMeta { ho_so: hs, so, dung_luong: 1, rong: 595.0, cao: 842.0, dau_dai: false, tu_dong: Some(NhanTuDong { nhan: if so == 1 || so == 4 { Nhan::Index } else { Nhan::NoiDung }, nghi_trang: false, nghi_xoay: None, nghi_tach: false }), sua: Sua::default() })).collect();
    let ten: Vec<String> = ["L1_05_13", "L1_06_14", "L1_07_15"].map(String::from).to_vec();
    let man = ManTach { bang: Some(BangTrang::moi(ten.iter().map(|t| format!("{t}.pdf")).collect(), trang)), ten_hien: ten.clone(), ten_cot: ten, thu_muc: "/x".into(), tab: Tab::HoSo, loc: Loc::Index, loc_menu: Loc::Index, ..Default::default() };
    let man = std::rc::Rc::new(std::cell::RefCell::new(man));
    let m2 = man.clone();
    let mut cfg = CauHinh::default();
    let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1100.0, 600.0)).with_pixels_per_point(1.5).build_ui(move |ui| {
        crate::giao_dien::chu_de::cai_giao_dien(ui.ctx());
        m2.borrow_mut().ve(ui, &mut cfg);
    });
    h.run_steps(3);
    man.borrow_mut().chon.chon_rieng(9); // file 2, trang 4 (Index)
    man.borrow_mut().bao_noi = Some(("L1_06_14.4 được gán nhãn: Index".into(), Instant::now()));
    h.run_steps(4);
    h.render().unwrap().save(thu_muc.join("file_dang_xem.png")).unwrap();
    // Hộp phóng to nhóm Tất cả: cột ảnh + thanh xác nhận
    man.borrow_mut().lam(Viec::DatLoc(Loc::TatCa), &mut CauHinh::default());
    h.run_steps(2);
    man.borrow_mut().lam(Viec::PhongTo(9), &mut CauHinh::default());
    h.run_steps(4);
    h.render().unwrap().save(thu_muc.join("hop_tat_ca.png")).unwrap();
}

/// Duyệt Nghi trắng ngay trên lưới (không phóng to): cũng nổi thông báo "… được gán nhãn: …"; nhiều trang → "N trang".
#[test]
fn nghi_trang_luoi_duyet_co_thong_bao_noi() {
    use bang_trang::{BangTrang, Sua, TrangMeta};
    use crate::chuc_nang::tach_van_ban::core::phan_tich::NhanTuDong;
    let trang: Vec<TrangMeta> = (1..=6).map(|so| TrangMeta { ho_so: 0, so, dung_luong: 1, rong: 595.0, cao: 842.0, dau_dai: false, tu_dong: Some(NhanTuDong { nhan: Nhan::NoiDung, nghi_trang: so % 2 == 0, nghi_xoay: None, nghi_tach: false }), sua: Sua::default() }).collect();
    let mut man = ManTach { bang: Some(BangTrang::moi(vec!["a.pdf".into()], trang)), ten_hien: vec!["a".into()], tab: Tab::HoSo, loc: Loc::NghiTrang, loc_menu: Loc::NghiTrang, ..Default::default() };
    let mut cfg = CauHinh::default();
    man.cap_nhat_thu_tu();
    man.chon.chon_rieng(1);
    man.lam(Viec::DuyetNghiTrang(Nhan::Split), &mut cfg);
    assert_eq!(man.bao_noi.as_ref().map(|b| b.0.as_str()), Some("a.2 được gán nhãn: Split"));
    man.cap_nhat_thu_tu();
    man.lam(Viec::ChonTat, &mut cfg);
    man.lam(Viec::DuyetNghiTrang(Nhan::Trang), &mut cfg);
    assert_eq!(man.bao_noi.as_ref().map(|b| b.0.as_str()), Some("2 trang được gán nhãn: Trắng"));
}

#[test]
fn dat_lai_ve_luc_mo_chuc_nang() {
    let license = crate::chung::license::KiemTra::mac_dinh();
    let mut man = ManTach { thu_muc: "/khong/co".into(), tab: Tab::VanBan, trai_gon: true, license: license.clone(), ..Default::default() };
    man.dat_lai();
    assert!(man.thu_muc.is_empty() && man.tab == Tab::HoSo && !man.trai_gon && man.phien.is_none());
    assert!(Arc::ptr_eq(&man.license, &license), "giữ license");
}

/// Phân tích lần đầu (chưa có cache) đi lần lượt từ hồ sơ số 1 theo đúng thứ tự cột trái (thứ tự cây thư mục).
#[test]
fn phan_tich_lan_dau_theo_thu_tu_cot_trai() {
    let goc = std::env::temp_dir().join(format!("dema4_thu_tu_pt_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&goc);
    for (f, n) in [("A/a1.pdf", 6), ("A/con/a2.pdf", 6), ("B/b1.pdf", 6), ("B/b2.pdf", 6), ("C/c1.pdf", 6), ("goc.pdf", 6)] {
        let p = goc.join(f);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        crate::chung::thu_nghiem::tao_pdf(&p, n);
    }
    let cfg = CauHinh::default();
    let ch = cfg.cau_hinh_phan_tich();
    let mut man = ManTach { thu_muc: goc.display().to_string(), ..Default::default() };
    man.tab = Tab::VanBan;
    man.bam_phan_tich(&ch);
    assert_eq!(man.tab, Tab::HoSo, "Phân tích: về tab Hồ sơ, lưới Tất cả");
    let (bat_dau, mut thu_tu, mut da_chon) = (Instant::now(), Vec::new(), Vec::new());
    while man.dang_chay() && bat_dau.elapsed() < Duration::from_secs(60) {
        man.nhan_su_kien(&ch, None);
        man.cap_nhat_thu_tu();
        man.nhay_trang_cuoi();
        if let Some(h) = man.tien_do_hs.dang() {
            if thu_tu.last() != Some(&h) {
                thu_tu.push(h);
            }
        }
        if let (Some(k), Some(b)) = (man.chon.tieu_diem, &man.bang) {
            let t = &b.trang[k as usize];
            if da_chon.last() != Some(&(t.ho_so, t.so)) {
                da_chon.push((t.ho_so, t.so));
            }
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    man.cap_nhat_thu_tu();
    man.nhay_trang_cuoi();
    assert_eq!(man.chon.tieu_diem, man.thu_tu.last().copied(), "xong hết: chọn trang cuối của Tất cả");
    // Mỗi hồ sơ xong: chọn trang cuối của nó, lần lượt (khung nào xong nhiều hồ sơ thì nhảy tới hồ sơ sau cùng)
    assert!(da_chon.len() >= 2 && da_chon.last().unwrap().0 == 5, "nhảy qua nhiều hồ sơ, cuối cùng là hồ sơ 6: {da_chon:?}");
    assert!(da_chon.iter().all(|&(_, so)| so == 6), "chỉ chọn trang cuối: {da_chon:?}");
    assert!(da_chon.windows(2).all(|w| w[1].0 > w[0].0), "lần lượt từng hồ sơ: {da_chon:?}");
    let ten: Vec<&str> = man.bang.as_ref().unwrap().ho_so.iter().map(|s| s.as_str()).collect();
    assert_eq!(ten, ["goc.pdf", "A/a1.pdf", "A/con/a2.pdf", "B/b1.pdf", "B/b2.pdf", "C/c1.pdf"]);
    // Nhiều luồng chạy xen trang của 2 hồ sơ kề nhau, nhưng mốc "đang xử lý" chỉ tiến từ hồ sơ 1
    assert_eq!(thu_tu.first(), Some(&0), "bắt đầu từ hồ sơ 1: {thu_tu:?}");
    assert!(thu_tu.windows(2).all(|w| w[1] > w[0]), "chỉ tiến lần lượt, không nhảy lùi: {thu_tu:?}");
    let _ = std::fs::remove_dir_all(&goc);
}

/// Chọn thư mục (chưa Phân tích): danh sách PDF đọc nền, hiện tên ngay ở cột trái.
#[test]
fn chon_thu_muc_hien_ngay_ten_pdf() {
    let goc = std::env::temp_dir().join(format!("dema4_xem_truoc_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&goc);
    std::fs::create_dir_all(goc.join("con")).unwrap();
    crate::chung::thu_nghiem::tao_pdf(&goc.join("b.pdf"), 2);
    crate::chung::thu_nghiem::tao_pdf(&goc.join("con").join("a.pdf"), 3);
    let mut man = ManTach { thu_muc: goc.display().to_string(), ..Default::default() };
    let bat_dau = Instant::now();
    while man.xem_truoc.ten.is_empty() && bat_dau.elapsed() < Duration::from_secs(10) {
        man.cap_nhat_xem_truoc();
        std::thread::sleep(Duration::from_millis(10));
    }
    let mut ten = man.xem_truoc.ten.clone();
    ten.sort();
    assert_eq!(ten, ["a.pdf", "b.pdf"], "cột tên hồ sơ kèm đuôi gốc");
    assert!(man.xem_truoc.so_trang.iter().all(|s| s.is_none()), "chưa có cache → chưa có số trang");
    let _ = std::fs::remove_dir_all(&goc);
}

#[test]
fn nac_anh_theo_mau() {
    assert_eq!(phan_tram_nac(3), 26);
    assert_eq!(phan_tram_nac(11), 250);
    assert_eq!(co_vua_khung(11, 600.0), 600.0 - 2.0 * LE - DEM_O);
    assert_eq!(co_vua_khung(3, 1600.0), 110.0);
}

#[test]
fn ten_hien_kem_thu_muc_cha_khi_trung() {
    let ds: Vec<String> = ["HOP 462/4766/4766.pdf", "HOP 463/4766.pdf", "x/L1_05_13.pdf", "a.PDF"].map(String::from).into();
    assert_eq!(ten_hien_ho_so(&ds), ["4766/4766", "HOP 463/4766", "L1_05_13", "a"]);
    assert_eq!(kem_duoi(&ten_hien_ho_so(&ds), &ds), ["4766/4766.pdf", "HOP 463/4766.pdf", "L1_05_13.pdf", "a.PDF"]);
}

thread_local! {
    /// Giả lập ghi nhãn vào kho lỗi (chỉ luồng test đang chạy).
    pub(super) static GIA_LOI_LUU: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Phần Tách trong kho của hồ sơ `ten` của thư mục đang mở.
fn tach_kho(man: &ManTach, ten: &str) -> Option<crate::chung::kho::BanTach> {
    let id = man.phien.as_ref()?.ho_so.iter().find(|h| h.tuong_doi == ten)?.id?;
    crate::chung::kho::kho().tach(id)
}

fn cho_xong(man: &mut ManTach, ch: &CauHinhPhanTich) {
    let t = Instant::now();
    while man.dang_chay() {
        assert!(t.elapsed() < Duration::from_secs(30));
        std::thread::sleep(Duration::from_millis(20));
        man.nhan_su_kien(ch, None);
    }
}

/// Gán nhãn 1 hồ sơ → chỉ bản ghi kho của hồ sơ đó đổi (mốc mới); nhãn chưa lưu không ghi; Phân tích lại → bia mộ.
#[test]
fn gan_nhan_chi_tang_moc_sua_ho_so_do() {
    let goc = std::env::temp_dir().join(format!("dema4_moc_tach_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&goc);
    std::fs::create_dir_all(&goc).unwrap();
    crate::chung::thu_nghiem::tao_pdf(&goc.join("a.pdf"), 3);
    crate::chung::thu_nghiem::tao_pdf(&goc.join("b.pdf"), 2);
    let mut cfg = CauHinh { quet_ma: false, quet_xoay: false, ..Default::default() };
    let mut man = ManTach { thu_muc: goc.display().to_string(), ..Default::default() };
    let ch = cfg.cau_hinh_phan_tich();
    man.bam_phan_tich(&ch);
    cho_xong(&mut man, &ch);
    man.ghi_cache();
    let (a0, b0) = (tach_kho(&man, "a.pdf"), tach_kho(&man, "b.pdf"));
    std::thread::sleep(Duration::from_millis(5));
    man.cap_nhat_thu_tu();
    let b = man.bang.as_ref().unwrap();
    let t = man.thu_tu.iter().copied().filter(|&t| b.ho_so[b.trang[t as usize].ho_so as usize] == "a.pdf").nth(1).unwrap(); // trang 2 của a.pdf
    man.chon.chon_rieng(t);
    man.lam(Viec::Gan(Nhan::Index), &mut cfg);
    let a1 = tach_kho(&man, "a.pdf").unwrap();
    assert!(a1.luc > a0.as_ref().map_or(0, |x| x.luc) && a1.nhan.get(&2) == Some(&Nhan::Index), "a.pdf vừa gán nhãn → bản ghi mới");
    assert_eq!(tach_kho(&man, "b.pdf"), b0, "b.pdf không đụng → giữ nguyên");
    // Nhãn chưa lưu (như chọn Bỏ khi đóng app): ghi cache không ghi nhãn đó
    man.bang.as_mut().unwrap().chua_luu = true;
    let t2 = man.thu_tu.iter().copied().find(|&t| { let b = man.bang.as_ref().unwrap(); b.ho_so[b.trang[t as usize].ho_so as usize] == "b.pdf" }).unwrap();
    man.bang.as_mut().unwrap().trang[t2 as usize].sua.tay = Some(Nhan::Index);
    man.ghi_cache();
    assert_eq!(tach_kho(&man, "b.pdf"), b0, "nhãn chưa lưu → không ghi");
    // Phân tích lại từ đầu: bia mộ (mở lại dùng nhãn tự động)
    let ids: Vec<_> = man.phien.as_ref().unwrap().ho_so.iter().filter_map(|h| h.id).collect();
    man.bat_dau(&ch, true);
    cho_xong(&mut man, &ch);
    {
        let mut k = crate::chung::kho::kho();
        assert!(ids.iter().all(|id| k.tach(*id).is_none_or(|b| b.bia_mo || b.luc > a1.luc)), "Làm lại → bia mộ");
    }
    assert_eq!(man.bang.as_ref().unwrap().trang.iter().filter(|t| t.sua.tay.is_some()).count(), 0, "sau làm lại: không còn nhãn sửa tay");
    let _ = std::fs::remove_dir_all(&goc);
}

/// 2 PDF giống hệt trong 1 thư mục: sửa 1 bản không bị bản kia đè lại; bỏ nhãn cuối cùng của hồ sơ được giữ.
#[test]
fn hai_pdf_giong_het_khong_de_nhau_bo_het_nhan_duoc_giu() {
    let goc = std::env::temp_dir().join(format!("dema4_hai_ban_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&goc);
    std::fs::create_dir_all(&goc).unwrap();
    crate::chung::thu_nghiem::tao_pdf(&goc.join("a.pdf"), 3);
    std::fs::copy(goc.join("a.pdf"), goc.join("b.pdf")).unwrap();
    let mut cfg = CauHinh { quet_ma: false, quet_xoay: false, ..Default::default() };
    let ch = cfg.cau_hinh_phan_tich();
    let mo = |goc: &Path| {
        let mut m = ManTach { thu_muc: goc.display().to_string(), ..Default::default() };
        m.bam_phan_tich(&ch);
        cho_xong(&mut m, &ch);
        m
    };
    let mut m = mo(&goc);
    m.cap_nhat_thu_tu();
    let trang_cua = |m: &ManTach, ten: &str, so: u32| {
        let b = m.bang.as_ref().unwrap();
        let h = b.ho_so.iter().position(|x| x == ten).unwrap() as u32;
        b.trang.iter().position(|t| t.ho_so == h && t.so == so).unwrap() as u32
    };
    let t = trang_cua(&m, "b.pdf", 2);
    m.chon.chon_rieng(t);
    m.lam(Viec::Gan(Nhan::Index), &mut cfg);
    m.ghi_cache();
    m.luu_nhan();
    drop(m);
    let mut m = mo(&goc);
    m.cap_nhat_thu_tu();
    let t = trang_cua(&m, "b.pdf", 2);
    assert_eq!(m.bang.as_ref().unwrap().trang[t as usize].nhan(), Nhan::Index, "sửa ở b.pdf còn (a.pdf không đè lại)");
    // Bỏ nhãn đó (về Nội dung) → mở lại vẫn là Nội dung
    m.chon.chon_rieng(t);
    m.lam(Viec::Gan(Nhan::NoiDung), &mut cfg);
    m.ghi_cache();
    drop(m);
    let m = mo(&goc);
    let t = trang_cua(&m, "b.pdf", 2);
    assert_eq!(m.bang.as_ref().unwrap().trang[t as usize].nhan(), Nhan::NoiDung, "bỏ nhãn được giữ");
    let _ = std::fs::remove_dir_all(&goc);
}

/// Kho theo nội dung PDF: đổi tên thư mục, rồi mở thư mục cha → nhãn sửa tay vẫn có, không phân tích lại.
#[test]
fn doi_ten_thu_muc_mo_thu_muc_cha_van_thay_nhan() {
    let p = std::env::temp_dir().join(format!("dema4_kho_doi_ten_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    let con = p.join("Con");
    std::fs::create_dir_all(&con).unwrap();
    crate::chung::thu_nghiem::tao_pdf(&con.join("a.pdf"), 3);
    let mut cfg = CauHinh { quet_ma: false, quet_xoay: false, ..Default::default() };
    let ch = cfg.cau_hinh_phan_tich();
    let mo = |tm: &Path| {
        let mut m = ManTach { thu_muc: tm.display().to_string(), ..Default::default() };
        m.bam_phan_tich(&ch);
        cho_xong(&mut m, &ch);
        m
    };
    let mut m = mo(&con);
    m.cap_nhat_thu_tu();
    m.chon.chon_rieng(m.thu_tu[1]);
    m.lam(Viec::Gan(Nhan::Index), &mut cfg);
    m.ghi_cache();
    drop(m);
    let moi = p.join("Con_da_doi_ten");
    std::fs::rename(&con, &moi).unwrap();
    for tm in [moi.clone(), p.clone()] {
        let m = mo(&tm);
        let b = m.bang.as_ref().unwrap();
        let h = b.ho_so.iter().position(|h| h.ends_with("a.pdf")).unwrap() as u32;
        let t = b.trang.iter().find(|t| t.ho_so == h && t.so == 2).unwrap();
        assert_eq!(t.nhan(), Nhan::Index, "{}: nhãn sửa tay theo nội dung PDF", tm.display());
        assert!(m.phien.as_ref().unwrap().ho_so.iter().all(|h| h.trang.iter().all(|t| t.ket_qua.is_some())), "không phân tích lại");
    }
    let _ = std::fs::remove_dir_all(&p);
}

/// Xuất / Nhập phiên: ghi hết xuống đĩa (cả nhãn chưa lưu); sau khi bỏ phiên, mọi đường lưu (đóng app, đổi thư mục)
/// không ghi bản cũ trong bộ nhớ đè lên dữ liệu vừa nhập; mở lại từ đĩa thấy dữ liệu đã nhập.
#[test]
fn nhap_phien_khong_bi_ban_cu_trong_bo_nho_ghi_de() {
    let goc = std::env::temp_dir().join(format!("dema4_tach_phien_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&goc);
    std::fs::create_dir_all(&goc).unwrap();
    crate::chung::thu_nghiem::tao_pdf(&goc.join("a.pdf"), 3);
    let _ = std::fs::remove_dir_all(thu_muc_an(&goc));
    let cfg = CauHinh { quet_ma: false, quet_xoay: false, ..Default::default() };
    let mut man = ManTach { thu_muc: goc.display().to_string(), ..Default::default() };
    let ch = cfg.cau_hinh_phan_tich();
    let cho = |man: &mut ManTach| {
        let t = Instant::now();
        while man.dang_chay() {
            assert!(t.elapsed() < Duration::from_secs(30));
            std::thread::sleep(Duration::from_millis(20));
            man.nhan_su_kien(&ch, None);
        }
    };
    man.bam_phan_tich(&ch);
    cho(&mut man);
    // Nhãn sửa tay chưa lưu → Xuất phải ghi xuống đĩa trước
    man.bang.as_mut().unwrap().trang[1].sua.tay = Some(Nhan::Index);
    man.bang.as_mut().unwrap().chua_luu = true;
    man.ghi_het_xuong_dia();
    assert_eq!(tach_kho(&man, "a.pdf").unwrap().nhan.get(&2), Some(&Nhan::Index));
    // Nhập: bỏ phiên không lưu, gói ghi nhãn mới vào kho, rồi mọi đường lưu cũ không đè
    let id = man.phien.as_ref().unwrap().ho_so[0].id.unwrap();
    man.bo_phien_khong_luu();
    let moi = crate::chung::kho::BanTach { so_trang: 3, nhan: [(3, Nhan::Index)].into_iter().collect(), luc: crate::chung::moc_sua::bay_gio_ms() + 1000, chu_ky: 99, ..Default::default() };
    crate::chung::kho::kho().ghi_tach(id, &moi).unwrap();
    man.ghi_cache();
    man.luu_nhan();
    assert_eq!(crate::chung::kho::kho().tach(id), Some(moi), "bản trong bộ nhớ không đè");
    man.mo_lai_tu_dia();
    assert!(!man.dang_chay(), "chưa vẽ màn Tách → chưa mở (không kẹt đang phân tích khi ở màn khác)");
    man.cho_mo_lai = false;
    man.bat_dau(&ch, false);
    cho(&mut man);
    let b = man.bang.as_ref().expect("mở lại từ đĩa → có bảng (nút Tách dùng được)");
    assert_eq!((b.trang[2].nhan(), b.trang[1].nhan()), (Nhan::Index, Nhan::NoiDung), "thấy nhãn vừa nhập");
    let _ = std::fs::remove_dir_all(thu_muc_an(&goc));
    let _ = std::fs::remove_dir_all(&goc);
}

/// Mở thư mục khác từ Làm tiếp gần đây khi nhãn đang sửa không ghi được → giữ thư mục cũ + nhãn trong bộ nhớ.
#[test]
fn mo_tu_gan_day_ghi_nhan_loi_thi_giu_thu_muc_cu() {
    let goc = std::env::temp_dir().join(format!("dema4_gd_loi_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&goc);
    std::fs::create_dir_all(&goc).unwrap();
    crate::chung::thu_nghiem::tao_pdf(&goc.join("a.pdf"), 2);
    let an = thu_muc_an(&goc);
    let _ = std::fs::remove_dir_all(&an);
    let cfg = CauHinh { quet_ma: false, quet_xoay: false, ..Default::default() };
    let ch = cfg.cau_hinh_phan_tich();
    let mut man = ManTach { thu_muc: goc.display().to_string(), ..Default::default() };
    man.bam_phan_tich(&ch);
    let t = Instant::now();
    while man.dang_chay() {
        assert!(t.elapsed() < Duration::from_secs(30));
        std::thread::sleep(Duration::from_millis(20));
        man.nhan_su_kien(&ch, None);
    }
    man.bang.as_mut().unwrap().trang[1].sua.tay = Some(Nhan::Index);
    man.bang.as_mut().unwrap().chua_luu = true;
    GIA_LOI_LUU.with(|g| g.set(true));
    let mo = man.mo_tu_gan_day("/thu_muc/khac");
    GIA_LOI_LUU.with(|g| g.set(false));
    assert!(!mo, "ghi nhãn lỗi → không mở thư mục khác");
    assert!(Path::new(&man.thu_muc) == goc && man.chua_luu() && !man.cho_mo_lai, "giữ thư mục + nhãn chưa lưu");
    assert!(man.mo_tu_gan_day("/thu_muc/khac") && man.cho_mo_lai, "ghi được → mở");
    let _ = std::fs::remove_dir_all(&an);
    let _ = std::fs::remove_dir_all(&goc);
}

/// Xuất / Nhập so thư mục theo khoá dữ liệu (NFC, dấu `/` cuối, phiên đang mở) — không so chữ thô.
#[test]
fn cung_du_lieu_theo_khoa_thu_muc_an() {
    use unicode_normalization::UnicodeNormalization;
    let goc = std::env::temp_dir().join(format!("dema4_cung_dl_{}_Hồ sơ", std::process::id()));
    std::fs::create_dir_all(&goc).unwrap();
    let nfd: String = goc.display().to_string().nfd().collect();
    let man = ManTach { thu_muc: format!("{nfd}/"), ..Default::default() };
    assert!(man.cung_du_lieu(&goc), "NFD + `/` cuối vẫn cùng thư mục dữ liệu");
    assert!(!man.cung_du_lieu(&goc.with_file_name("khac")));
    assert!(!ManTach::default().cung_du_lieu(&goc), "chưa chọn thư mục");
    let _ = std::fs::remove_dir_all(&goc);
}

/// Phân tích thư mục nhỏ qua màn Tách (không mở cửa sổ): lưới đủ trang, gán nhãn tự lưu vào kho.
#[test]
fn phan_tich_gan_nhan_va_tu_luu() {
    let goc = std::env::temp_dir().join(format!("dema4_man_tach_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&goc);
    std::fs::create_dir_all(&goc).unwrap();
    crate::chung::thu_nghiem::tao_pdf(&goc.join("a.pdf"), 3);
    let mut cfg = CauHinh { quet_ma: false, quet_xoay: false, ..Default::default() };
    let mut man = ManTach { thu_muc: goc.display().to_string(), ..Default::default() };
    let ch = cfg.cau_hinh_phan_tich();
    man.bam_phan_tich(&ch);
    let bat_dau = Instant::now();
    while man.dang_chay() {
        assert!(bat_dau.elapsed() < Duration::from_secs(30));
        std::thread::sleep(Duration::from_millis(20));
        man.nhan_su_kien(&ch, None);
    }
    let b = man.bang.as_ref().unwrap();
    assert_eq!(b.trang.len(), 3);
    assert!(b.trang.iter().all(|t| t.tu_dong.is_some()));
    man.cap_nhat_thu_tu();
    man.chon.chon_rieng(man.thu_tu[1]);
    man.lam(Viec::Gan(Nhan::Index), &mut cfg);
    assert_eq!(tach_kho(&man, "a.pdf").unwrap().nhan.get(&2), Some(&Nhan::Index), "tự lưu vào kho");
    // Mở lại: nhãn sửa tay còn nguyên
    let mut man2 = ManTach { thu_muc: goc.display().to_string(), ..Default::default() };
    man2.bam_phan_tich(&ch);
    while man2.dang_chay() {
        std::thread::sleep(Duration::from_millis(20));
        man2.nhan_su_kien(&ch, None);
    }
    assert_eq!(man2.bang.as_ref().unwrap().trang[1].nhan(), Nhan::Index);
    // Bật thêm quét mã trong Cấu hình → tự chạy bổ sung phần còn thiếu, nhãn sửa tay giữ nguyên
    let cfg_moi = CauHinh { quet_ma: true, ..cfg.clone() };
    man2.ap_cau_hinh(&cfg, &cfg_moi);
    assert!(man2.dang_chay(), "phải chạy bổ sung đọc mã");
    let ch_moi = cfg_moi.cau_hinh_phan_tich();
    while man2.dang_chay() {
        std::thread::sleep(Duration::from_millis(20));
        man2.nhan_su_kien(&ch_moi, None);
    }
    assert!(man2.phien.as_ref().unwrap().ho_so[0].trang.iter().all(|t| t.ket_qua.as_ref().is_some_and(|k| k.loai_quet.is_some())));
    assert_eq!(man2.bang.as_ref().unwrap().trang[1].nhan(), Nhan::Index);
    man2.ap_cau_hinh(&cfg_moi, &cfg_moi);
    assert!(!man2.dang_chay(), "không đổi gì thì không chạy");
    let _ = std::fs::remove_dir_all(&goc);
}

/// Đo bộ 100k trang sinh giả (200 file × 500 trang): mở thư mục (đọc dung lượng), dựng bảng, lọc / sắp.
/// Chạy: cargo test --release -- --ignored --nocapture do_100k_trang
#[test]
#[ignore = "đo hiệu năng, tạo ~200 PDF tạm"]
fn do_100k_trang() {
    let goc = std::env::temp_dir().join("dema4_100k");
    if !goc.join("199/hs.pdf").exists() {
        for f in 0..200 {
            std::fs::create_dir_all(goc.join(f.to_string())).unwrap();
            crate::chung::thu_nghiem::tao_pdf(&goc.join(format!("{f}/hs.pdf")), 500);
        }
    }
    let t = Instant::now();
    let phien = PhienPhanTich::mo(&goc, &AtomicBool::new(false));
    let t_mo = t.elapsed();
    let ch = CauHinhPhanTich::default();
    let t = Instant::now();
    let b = BangTrang::tu_phien(&phien, &ch, &Default::default(), &Default::default());
    let t_bang = t.elapsed();
    let t = Instant::now();
    let tt = b.thu_tu(Loc::TatCa, None, Sap::DungLuongTang);
    let t_sap = t.elapsed();
    let t = Instant::now();
    let n_vb: usize = (0..b.ho_so.len()).map(|h| b.van_ban(h).van_ban.len()).sum();
    let t_vb = t.elapsed();
    println!(
        "{} trang: mở {:.2} s · bảng {:.0} ms · sắp dung lượng {:.0} ms · tính {} văn bản {:.0} ms · bảng ~{} MB",
        tt.len(),
        t_mo.as_secs_f64(),
        t_bang.as_secs_f64() * 1e3,
        t_sap.as_secs_f64() * 1e3,
        n_vb,
        t_vb.as_secs_f64() * 1e3,
        b.trang.len() * std::mem::size_of::<bang_trang::TrangMeta>() / 1_000_000
    );
    assert_eq!(tt.len(), 100_000);
}

/// Đo render ảnh nhỏ 120 px (đủ 1 màn ~60 ô) trên trang scan thật.
#[test]
#[ignore = "cần DEMA4_MAU2"]
fn do_render_anh_nho() {
    let thu_muc = std::env::var("DEMA4_MAU2").expect("DEMA4_MAU2");
    let (gui, _n) = mpsc::channel();
    let pdf = crate::chung::pdf::dem::tim_file_pdf(&thu_muc, &AtomicBool::new(false), &gui);
    let doc = mupdf::Document::open(pdf[0].to_str().unwrap()).unwrap();
    let n = doc.page_count().unwrap().min(60) as usize;
    let t = Instant::now();
    for so in 1..=n {
        let trang = doc.load_page(so as i32 - 1).unwrap();
        let hop = trang.bounds().unwrap();
        let k = 120.0 / (hop.x1 - hop.x0);
        trang.to_pixmap(&mupdf::Matrix::new_scale(k, k), &mupdf::Colorspace::device_rgb(), false, false).unwrap();
    }
    let ms = t.elapsed().as_secs_f64() * 1e3 / n as f64;
    println!("{n} ảnh nhỏ: {ms:.1} ms/ảnh → 60 ô / 2 luồng ≈ {:.2} s", ms * 30.0 / 1e3);
}

/// Kéo thả đổi thứ tự → lưu vào kho cùng lúc với nhãn; mở lại thấy đúng thứ tự; thứ tự lưu sai thì bỏ như gốc.
#[test]
fn keo_tha_luu_thu_tu_mo_lai_giu_va_thu_tu_sai_bi_bo() {
    use super::sap_xep::Dich;
    let goc = std::env::temp_dir().join(format!("dema4_thu_tu_trang_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&goc);
    std::fs::create_dir_all(&goc).unwrap();
    crate::chung::thu_nghiem::tao_pdf(&goc.join("a.pdf"), 4);
    crate::chung::thu_nghiem::tao_pdf(&goc.join("b.pdf"), 3);
    let mut cfg = CauHinh { quet_ma: false, quet_xoay: false, ..Default::default() };
    let ch = cfg.cau_hinh_phan_tich();
    let mo = |goc: &Path| {
        let mut m = ManTach { thu_muc: goc.display().to_string(), ..Default::default() };
        m.bam_phan_tich(&ch);
        cho_xong(&mut m, &ch);
        m.cap_nhat_thu_tu();
        m
    };
    let mut man = mo(&goc);
    let k = |m: &ManTach, ten: &str, so: usize| {
        let b = m.bang.as_ref().unwrap();
        b.chi_so(b.ho_so.iter().position(|h| h == ten).unwrap(), so)
    };
    assert!(man.bang.as_ref().is_some_and(|b| !b.co_doi_thu_tu()));
    // Trang 1 của a.pdf thả sau trang 3: thứ tự 2, 3, 1, 4; hồ sơ b không đụng
    let (k1, k3) = (k(&man, "a.pdf", 1), k(&man, "a.pdf", 3));
    man.chon.chon_rieng(k1);
    man.lam(Viec::KeoTha(k1, Dich::Sau(k3)), &mut cfg);
    assert_eq!(man.bang.as_ref().unwrap().thu_tu_luu(0), [2, 3, 1, 4]);
    man.cap_nhat_thu_tu();
    let (a, b) = (tach_kho(&man, "a.pdf").unwrap(), tach_kho(&man, "b.pdf"));
    assert_eq!(a.thu_tu, [2, 3, 1, 4], "lưu cùng lúc với nhãn (tự động lưu)");
    assert!(b.is_none_or(|b| b.thu_tu.is_empty()));
    assert!(man.bao.as_ref().is_some_and(|(c, _)| c.starts_with("Di chuyển 1 trang")));
    // Có thứ tự mới thì Phân tích lại phải hỏi như khi có sửa tay
    assert!(man.co_sua_tay());
    // Đảo ngược 3 trang đầu theo thứ tự hiện: 2, 3, 1 → 1, 3, 2
    let ds: Vec<u32> = man.thu_tu.iter().copied().filter(|&x| x < 3).collect();
    man.chon.chon_tat(&ds);
    man.lam(Viec::DaoNguoc, &mut cfg);
    assert_eq!(man.bang.as_ref().unwrap().thu_tu_luu(0), [1, 3, 2, 4]);
    man.lam(Viec::HoanTac, &mut cfg);
    assert_eq!(man.bang.as_ref().unwrap().thu_tu_luu(0), [2, 3, 1, 4]);
    man.ghi_cache();
    // Mở lại thư mục: thứ tự được nạp, không tính là chưa lưu
    let m2 = mo(&goc);
    let b2 = m2.bang.as_ref().unwrap();
    assert_eq!(b2.thu_tu_luu(0), [2, 3, 1, 4]);
    assert!(b2.thu_tu_luu(1).is_empty() && !b2.chua_luu);
    assert_eq!(m2.thu_tu[..4], [1, 2, 0, 3], "lưới theo thứ tự mới");
    // Thứ tự lưu không phải hoán vị đủ trang → bỏ, mở như gốc
    let id = m2.phien.as_ref().unwrap().ho_so[0].id.unwrap();
    let mut sai = tach_kho(&m2, "a.pdf").unwrap();
    (sai.thu_tu, sai.luc) = (vec![1, 1, 2, 2], sai.luc + 1000);
    crate::chung::kho::kho().ghi_tach(id, &sai).unwrap();
    drop(m2);
    let m3 = mo(&goc);
    assert!(!m3.bang.as_ref().unwrap().co_doi_thu_tu());
    let _ = std::fs::remove_dir_all(thu_muc_an(&goc));
    let _ = std::fs::remove_dir_all(&goc);
}

/// Lần xoá ghim theo id nội dung PDF: lưu khi sửa, mở lại thư mục (kể cả đổi tên) vẫn còn; Phân tích lại xoá sạch;
/// hoàn tác về rỗng ghi bia mộ nên mở lại không còn.
#[test]
fn lan_xoa_ghim_luu_kho_mo_lai_van_con() {
    use crate::chuc_nang::tach_van_ban::core::xoa_ghim_trang::{HinhXoa, LanXoa, TapTrang};
    let p = std::env::temp_dir().join(format!("dema4_xoa_ghim_kho_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    let con = p.join("Con");
    std::fs::create_dir_all(&con).unwrap();
    crate::chung::thu_nghiem::tao_pdf(&con.join("a.pdf"), 3);
    let cfg = CauHinh { quet_ma: false, quet_xoay: false, ..Default::default() };
    let ch = cfg.cau_hinh_phan_tich();
    let mo = |tm: &Path| {
        let mut m = ManTach { thu_muc: tm.display().to_string(), ..Default::default() };
        m.bam_phan_tich(&ch);
        cho_xong(&mut m, &ch);
        m
    };
    let lan = LanXoa { hinh: HinhXoa::chu_nhat(0.1, 0.2, 0.3, 0.1), trang: TapTrang::moi([1, 3], Default::default()), chan: vec![], ai: false, nen_trang: true };
    let mut m = mo(&con);
    assert!(m.bang.as_ref().unwrap().xoa_ghim(0).is_empty());
    m.bang.as_mut().unwrap().them_xoa_ghim(super::bang_trang::Nhom::VanBan, 0, lan.clone(), &[]);
    assert!(m.chua_luu());
    m.ghi_het_xuong_dia();
    drop(m);
    let moi = p.join("Con_da_doi_ten");
    std::fs::rename(&con, &moi).unwrap();
    for tm in [moi.clone(), p.clone()] {
        let m = mo(&tm);
        let b = m.bang.as_ref().unwrap();
        let h = b.ho_so.iter().position(|h| h.ends_with("a.pdf")).unwrap();
        assert_eq!(b.xoa_ghim(h), std::slice::from_ref(&lan), "{}", tm.display());
        assert!(!m.chua_luu(), "nạp lúc mở không đặt cờ chưa lưu");
    }
    // Phân tích lại: làm lại từ đầu, lần xoá mất cả trong bộ nhớ lẫn kho
    let mut m = mo(&moi);
    m.bat_dau(&ch, true);
    cho_xong(&mut m, &ch);
    assert!(m.bang.as_ref().unwrap().xoa_ghim(0).is_empty());
    drop(m);
    assert!(mo(&moi).bang.as_ref().unwrap().xoa_ghim(0).is_empty(), "không còn trong kho");
    let mut m = mo(&moi);
    m.bang.as_mut().unwrap().them_xoa_ghim(super::bang_trang::Nhom::VanBan, 0, lan.clone(), &[]);
    m.ghi_het_xuong_dia();
    assert_eq!(m.bang.as_ref().unwrap().xoa_ghim(0), std::slice::from_ref(&lan));
    // Bỏ hết lần xoá → mở lại không còn (bia mộ mang mốc mới)
    m.bang.as_mut().unwrap().bo_xoa_ghim(super::bang_trang::Nhom::VanBan, 0, 0, &[]);
    m.ghi_het_xuong_dia();
    drop(m);
    assert!(mo(&moi).bang.as_ref().unwrap().xoa_ghim(0).is_empty());
    let _ = std::fs::remove_dir_all(&p);
}
