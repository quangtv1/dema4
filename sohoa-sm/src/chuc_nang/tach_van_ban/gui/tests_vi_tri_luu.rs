//! Popup Vị trí lưu và ô Kiểu lưu trên màn Tách: chọn mẫu Hay dùng, Tuỳ chỉnh, khung cố định, hỏi khi thoát chưa lưu,
//! mặc định Cạnh file gốc.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use eframe::egui;
use egui_kittest::kittest::{NodeT, Queryable};

use super::*;
use crate::chuc_nang::tach_van_ban::core::dau_ra::GhiRa;
use crate::chung::cau_hinh::{CauHinh, CauHinhGiaoDien, MauGiaoDien};
use crate::chung::phan_tich::phan_tich_trang::CauHinhPhanTich;
use crate::giao_dien::chu_de::{self, ChuDe};

struct Mau {
    goc: std::path::PathBuf,
    man: Rc<RefCell<ManTach>>,
    cfg: Rc<RefCell<CauHinh>>,
}

impl Drop for Mau {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(crate::chung::du_lieu_an::thu_muc_an(&self.goc));
        let _ = std::fs::remove_dir_all(&self.goc);
    }
}

/// Thư mục 2 hộp, 3 hồ sơ, đã phân tích xong; màn Tách vẽ trong harness kiểu `mau`.
fn mo(ten: &str, mau: MauGiaoDien) -> (Mau, egui_kittest::Harness<'static>) {
    let goc = std::env::temp_dir().join(format!("dema4_vtl_{ten}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&goc);
    for (p, n) in [("HOP 1/a.pdf", 3), ("HOP 1/b.pdf", 2), ("HOP 2/c.pdf", 2)] {
        let f = goc.join(p);
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        crate::chung::thu_nghiem::tao_pdf(&f, n);
    }
    let cfg = CauHinh { quet_ma: false, quet_xoay: false, ..Default::default() };
    let ch: CauHinhPhanTich = cfg.cau_hinh_phan_tich();
    let mut m = ManTach { thu_muc: goc.display().to_string(), ..Default::default() };
    m.bam_phan_tich(&ch);
    let t = Instant::now();
    while m.dang_chay() {
        assert!(t.elapsed() < Duration::from_secs(30));
        std::thread::sleep(Duration::from_millis(20));
        m.nhan_su_kien(&ch, None);
    }
    let man = Rc::new(RefCell::new(m));
    let cfg = Rc::new(RefCell::new(cfg));
    let (m2, c2) = (man.clone(), cfg.clone());
    let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1280.0, 820.0)).build_ui(move |ui| {
        chu_de::dat(ui.ctx(), ChuDe::tu_cau_hinh(&CauHinhGiaoDien { mau, ..Default::default() }));
        chu_de::cai_giao_dien(ui.ctx());
        m2.borrow_mut().ve(ui, &mut c2.borrow_mut());
    });
    h.run_steps(3);
    (Mau { goc, man, cfg }, h)
}

fn mo_popup(m: &Mau, h: &mut egui_kittest::Harness) {
    h.get_by_label("Vị trí lưu").click();
    h.run_steps(4);
    assert!(m.man.borrow().hop_dau_ra.is_some(), "bấm Vị trí lưu mở popup");
}

fn nhap(m: &Mau) -> (GhiRa, String, bool) {
    let b = m.man.borrow();
    let h = b.hop_dau_ra.as_ref().expect("popup đang mở");
    (h.ghi_ra, h.mau.clone(), h.giu_ten)
}

/// Vị trí nút Lưu và nút ✕: hai góc đối của popup, đứng yên nghĩa là popup không đổi cỡ / không xê dịch.
fn goc_popup(h: &egui_kittest::Harness) -> (egui::Rect, egui::Rect) {
    (h.query_all_by_label("Lưu").last().expect("nút Lưu").rect(), h.query_all_by_label("Đóng").last().expect("nút ✕").rect())
}

#[test]
fn mac_dinh_canh_file_goc_khi_chua_tu_chon() {
    let c = CauHinh::default();
    assert_eq!((c.ghi_ra, c.giu_ten_1vb, c.da_chon_dau_ra), (GhiRa::CanhGocThuMuc, false, false));
    // File cấu hình cũ còn ghi_ra từ bản thử nhưng chưa từng tự chọn → vẫn Cạnh file gốc
    let c = CauHinh::phan_tich("ghi_ra=ho_so\ngiu_ten_1vb=1\n");
    assert_eq!((c.ghi_ra, c.giu_ten_1vb), (GhiRa::CanhGocThuMuc, false));
    // Đã tự chọn và lưu → giữ đúng lựa chọn, qua cả vòng ghi / đọc
    let c = CauHinh::phan_tich("ghi_ra=don\nda_chon_dau_ra=1\n");
    assert_eq!(c.ghi_ra, GhiRa::DonChung);
    let c2 = CauHinh::phan_tich(&c.noi_dung());
    assert_eq!((c2.ghi_ra, c2.da_chon_dau_ra), (GhiRa::DonChung, true));
}

#[test]
fn hay_dung_doi_mau_popup_dung_yen_va_sua_thong_so_thi_ve_tuy_chinh() {
    let (m, mut h) = mo("hay_dung", MauGiaoDien::RedHat);
    mo_popup(&m, &mut h);
    assert_eq!(nhap(&m).0, GhiRa::CanhGocThuMuc, "mặc định mở ra Cạnh file gốc");
    let goc = goc_popup(&h);
    for (ten, g, giu) in [("Cạnh gốc, ghi đè", GhiRa::GhiDe, true), ("Tuỳ chỉnh", GhiRa::TheoHoSo, false), ("Dồn một thư mục", GhiRa::DonChung, false), ("Cạnh file gốc", GhiRa::CanhGocThuMuc, false)] {
        h.get_by_label(ten).click();
        h.run_steps(4);
        let (gr, _, gt) = nhap(&m);
        assert_eq!((gr, gt), (g, giu), "chọn {ten}");
        assert_eq!(goc_popup(&h), goc, "{ten}: popup giữ nguyên cỡ và vị trí");
        // Đổi lọc trạng thái / kiểu xem cũng không làm popup co giãn
        h.get_by_label(if m.man.borrow().hop_dau_ra.as_ref().unwrap().rut_gon { "Đầy đủ" } else { "Rút gọn" }).click();
        h.run_steps(3);
        assert_eq!(goc_popup(&h), goc, "{ten}: đổi kiểu xem");
    }
    // Đang ở Cạnh file gốc, đổi mẫu tên → không còn khớp mẫu nào → Tuỳ chỉnh được chọn
    m.man.borrow_mut().hop_dau_ra.as_mut().unwrap().mau = "{thumuc}_{hoso}.{n}".into();
    h.run_steps(3);
    let chon = |h: &egui_kittest::Harness, ten: &str| h.get_by_label(ten).accesskit_node().toggled() == Some(egui::accesskit::Toggled::True);
    assert!(chon(&h, "Tuỳ chỉnh") && !chon(&h, "Cạnh file gốc"), "sửa thông số → Tuỳ chỉnh");
    // Bấm Tuỳ chỉnh khi đang tuỳ chỉnh: giữ nguyên thông số người dùng đặt
    h.get_by_label("Tuỳ chỉnh").click();
    h.run_steps(3);
    assert_eq!(nhap(&m), (GhiRa::CanhGocThuMuc, "{thumuc}_{hoso}.{n}".into(), false));
}

#[test]
fn thoat_chua_luu_thi_hoi_o_lai_khong_luu_va_luu() {
    let (m, mut h) = mo("thoat", MauGiaoDien::RedHat);
    // Không đổi gì: Huỷ đóng ngay, không hỏi
    mo_popup(&m, &mut h);
    h.get_by_label("Huỷ").click();
    h.run_steps(4);
    assert!(m.man.borrow().hop_dau_ra.is_none());
    // Đổi rồi Esc → hỏi; Ở lại → popup còn, bản nháp giữ
    mo_popup(&m, &mut h);
    h.get_by_label("Dồn một thư mục").click();
    h.run_steps(3);
    h.key_press(egui::Key::Escape);
    h.run_steps(4);
    assert!(m.man.borrow().hop_dau_ra.as_ref().is_some_and(|x| x.hoi_thoat));
    h.get_by_label("Ở lại").click();
    h.run_steps(4);
    assert_eq!(nhap(&m).0, GhiRa::DonChung);
    assert!(!m.man.borrow().hop_dau_ra.as_ref().unwrap().hoi_thoat);
    // ✕ → hỏi; Không lưu → đóng, cấu hình giữ nguyên
    h.query_all_by_label("Đóng").last().expect("nút ✕").click();
    h.run_steps(4);
    h.get_by_label("Không lưu").click();
    h.run_steps(4);
    assert!(m.man.borrow().hop_dau_ra.is_none());
    assert_eq!((m.cfg.borrow().ghi_ra, m.cfg.borrow().da_chon_dau_ra), (GhiRa::CanhGocThuMuc, false));
    // Đổi rồi Huỷ → hỏi; Lưu (trong hộp hỏi) → ghi cấu hình và nhớ đã tự chọn
    mo_popup(&m, &mut h);
    h.get_by_label("Cạnh gốc, ghi đè").click();
    h.run_steps(3);
    h.get_by_label("Huỷ").click();
    h.run_steps(4);
    h.query_all_by_label("Lưu").last().unwrap().click();
    h.run_steps(4);
    assert!(m.man.borrow().hop_dau_ra.is_none());
    let c = m.cfg.borrow();
    assert_eq!((c.ghi_ra, c.giu_ten_1vb, c.da_chon_dau_ra), (GhiRa::GhiDe, true, true));
}

#[test]
fn mau_thieu_n_khoa_luu_va_hop_hoi_chi_cho_khong_luu() {
    let (m, mut h) = mo("thieu_n", MauGiaoDien::RedHat);
    mo_popup(&m, &mut h);
    m.man.borrow_mut().hop_dau_ra.as_mut().unwrap().mau = "{hoso}".into();
    h.run_steps(3);
    assert!(h.query_all_by_label("Lưu").last().unwrap().accesskit_node().is_disabled(), "Lưu bị khoá khi mẫu thiếu {{n}}");
    h.get_by_label("Huỷ").click();
    h.run_steps(4);
    assert!(h.query_by_label("Không lưu").is_some() && h.query_by_label("Ở lại").is_some());
    h.get_by_label("Không lưu").click();
    h.run_steps(4);
    assert!(m.man.borrow().hop_dau_ra.is_none());
    assert_eq!(m.cfg.borrow().mau_ten, crate::chuc_nang::tach_van_ban::core::tach::MAU_TEN_MAC_DINH);
}

/// Ô Kiểu lưu ở hàng thư mục (cả hai kiểu giao diện): chọn là lưu ngay và tính là đã tự chọn.
fn kieu_luu_ngoai(mau: MauGiaoDien) {
    let (m, mut h) = mo(if mau == MauGiaoDien::RedHat { "kl_rh" } else { "kl_cd" }, mau);
    h.get_by_role_and_label(egui::accesskit::Role::ComboBox, "Kiểu lưu").click();
    h.run_steps(4);
    h.get_by_label("Dồn chung").click();
    h.run_steps(4);
    let c = m.cfg.borrow();
    assert_eq!((c.ghi_ra, c.da_chon_dau_ra), (GhiRa::DonChung, true));
    assert!(m.man.borrow().cfg_doi, "đánh dấu cần lưu cấu hình");
}

#[test]
fn kieu_luu_ngoai_red_hat() {
    kieu_luu_ngoai(MauGiaoDien::RedHat);
}

#[test]
fn kieu_luu_ngoai_co_dien() {
    kieu_luu_ngoai(MauGiaoDien::CoDien);
}
