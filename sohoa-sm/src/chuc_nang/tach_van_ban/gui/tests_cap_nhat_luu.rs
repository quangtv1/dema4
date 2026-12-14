//! Test nút Cập nhật, dừng giữa chừng, Phân tích lại với PDF trùng ở thư mục khác và hộp "Nhãn chưa lưu" (chế độ lưu tay).

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use eframe::egui;
use egui_kittest::kittest::Queryable;

use crate::chung::cau_hinh::{CauHinh, LuuNhan};
use crate::chung::phan_tich::phan_tich_trang::CauHinhPhanTich;

use super::*;

/// Thư mục tạm riêng của từng test.
fn thu_muc_tam(ten: &str) -> PathBuf {
    let goc = std::env::temp_dir().join(format!("dema4_{ten}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&goc);
    std::fs::create_dir_all(&goc).unwrap();
    goc
}

/// PDF có nội dung riêng (thêm dòng chú thích sau %%EOF) — không trùng id với PDF của test khác.
fn tao_pdf_rieng(p: &Path, so_trang: usize) {
    use std::io::Write;
    crate::chung::thu_nghiem::tao_pdf(p, so_trang);
    let dau = format!("% {} {:?}\n", p.display(), Instant::now());
    std::fs::OpenOptions::new().append(true).open(p).unwrap().write_all(dau.as_bytes()).unwrap();
}

fn cho_xong(man: &mut ManTach, ch: &CauHinhPhanTich) {
    let t = Instant::now();
    while man.dang_chay() {
        assert!(t.elapsed() < Duration::from_secs(30));
        std::thread::sleep(Duration::from_millis(20));
        man.nhan_su_kien(ch, None);
    }
}

fn cau_hinh() -> CauHinh {
    CauHinh { quet_ma: false, quet_xoay: false, ..Default::default() }
}

fn mo(goc: &Path, ch: &CauHinhPhanTich) -> ManTach {
    let mut m = ManTach { thu_muc: goc.display().to_string(), ..Default::default() };
    m.bam_phan_tich(ch);
    cho_xong(&mut m, ch);
    m
}

/// Gán nhãn Index cho trang `so` của hồ sơ `ten` rồi lưu.
fn gan_index(m: &mut ManTach, cfg: &mut CauHinh, ten: &str, so: u32) {
    m.cap_nhat_thu_tu();
    let b = m.bang.as_ref().unwrap();
    let h = b.ho_so.iter().position(|x| x == ten).unwrap() as u32;
    let t = b.trang.iter().position(|t| t.ho_so == h && t.so == so).unwrap() as u32;
    m.chon.chon_rieng(t);
    m.lam(Viec::Gan(Nhan::Index), cfg);
    m.luu_nhan();
}

fn nhan_cua(m: &ManTach, ten: &str, so: u32) -> Nhan {
    let b = m.bang.as_ref().unwrap();
    let h = b.ho_so.iter().position(|x| x == ten).unwrap() as u32;
    b.trang.iter().find(|t| t.ho_so == h && t.so == so).unwrap().nhan()
}

/// Cập nhật: file mới thêm vào thư mục con được phân tích, file đã xoá rơi khỏi danh sách, nhãn cũ giữ nguyên.
#[test]
fn cap_nhat_them_file_moi_bo_file_xoa_giu_nhan() {
    let goc = thu_muc_tam("cap_nhat");
    std::fs::create_dir_all(goc.join("con")).unwrap();
    tao_pdf_rieng(&goc.join("a.pdf"), 3);
    tao_pdf_rieng(&goc.join("b.pdf"), 2);
    let mut cfg = cau_hinh();
    let ch = cfg.cau_hinh_phan_tich();
    let mut m = mo(&goc, &ch);
    gan_index(&mut m, &mut cfg, "a.pdf", 2);
    tao_pdf_rieng(&goc.join("con/c.pdf"), 4);
    std::fs::remove_file(goc.join("b.pdf")).unwrap();
    m.bam_cap_nhat(&ch);
    cho_xong(&mut m, &ch);
    let b = m.bang.as_ref().unwrap();
    let mut ten = b.ho_so.clone();
    ten.sort();
    assert_eq!(ten, ["a.pdf", "con/c.pdf"], "thêm file mới trong thư mục con, bỏ file đã xoá");
    assert_eq!(b.trang.len(), 7, "tổng trang tính lại: 3 + 4");
    assert_eq!(nhan_cua(&m, "a.pdf", 2), Nhan::Index, "nhãn sửa tay của file cũ còn");
    assert!(m.hoi_phien_dang_do.is_none(), "Cập nhật không hỏi làm tiếp / làm lại");
    assert!(m.bao.as_ref().is_some_and(|(s, _)| s.contains("thêm 1") && s.contains("bỏ 1")), "báo số file thêm / bớt: {:?}", m.bao);
    let _ = std::fs::remove_dir_all(&goc);
}

/// Cập nhật khi thư mục đã bị xoá: báo lỗi, lần mở sau không bị coi là Cập nhật.
#[test]
fn cap_nhat_thu_muc_da_xoa_khong_treo_co() {
    let goc = thu_muc_tam("cap_nhat_xoa");
    tao_pdf_rieng(&goc.join("a.pdf"), 2);
    let ch = cau_hinh().cau_hinh_phan_tich();
    let mut m = mo(&goc, &ch);
    std::fs::remove_dir_all(&goc).unwrap();
    m.bam_cap_nhat(&ch);
    assert_eq!(m.trang_thai, "Thư mục không tồn tại");
    assert!(m.cap_nhat_tu.is_none(), "không giữ cờ Cập nhật");
}

/// Sửa ô đường dẫn sang thư mục khác rồi bấm Cập nhật: mở thư mục mới như bình thường (không so thêm / bớt với thư mục cũ).
#[test]
fn cap_nhat_sau_khi_sua_duong_dan_mo_thu_muc_moi() {
    let a = thu_muc_tam("cap_nhat_a");
    let b = thu_muc_tam("cap_nhat_b");
    tao_pdf_rieng(&a.join("a.pdf"), 2);
    tao_pdf_rieng(&b.join("x.pdf"), 3);
    let ch = cau_hinh().cau_hinh_phan_tich();
    let mut m = mo(&a, &ch);
    m.thu_muc = b.display().to_string();
    m.bam_cap_nhat(&ch);
    assert!(m.cap_nhat_tu.is_none(), "thư mục khác → không phải Cập nhật");
    cho_xong(&mut m, &ch);
    assert_eq!(m.bang.as_ref().unwrap().ho_so, ["x.pdf"]);
    assert!(!m.bao.as_ref().is_some_and(|(s, _)| s.starts_with("Cập nhật")), "không báo thêm / bớt");
    let _ = std::fs::remove_dir_all(&a);
    let _ = std::fs::remove_dir_all(&b);
}

/// Dừng lúc đang đọc thư mục: không mở danh sách thiếu, không đụng kho.
#[test]
fn dung_luc_doc_thu_muc_tra_phien_rong() {
    let goc = thu_muc_tam("dung_doc");
    tao_pdf_rieng(&goc.join("a.pdf"), 2);
    let dung = std::sync::atomic::AtomicBool::new(true);
    let p = crate::chuc_nang::tach_van_ban::core::phien::PhienPhanTich::mo_lam_lai(&goc, &dung, true);
    assert!(p.ho_so.is_empty(), "đã dừng → phiên rỗng");
    let _ = std::fs::remove_dir_all(&goc);
}

/// Dừng giữa chừng → "Phân tích tiếp": chạy nốt, không hỏi, không xoá nhãn đã sửa.
#[test]
fn phan_tich_tiep_sau_khi_dung_khong_xoa_nhan() {
    let goc = thu_muc_tam("pt_tiep");
    tao_pdf_rieng(&goc.join("a.pdf"), 3);
    let mut cfg = cau_hinh();
    let ch = cfg.cau_hinh_phan_tich();
    let mut m = mo(&goc, &ch);
    gan_index(&mut m, &mut cfg, "a.pdf", 2);
    m.pt_do_dang = true; // như vừa bấm Dừng giữa lúc phân tích
    m.bam_phan_tich(&ch);
    cho_xong(&mut m, &ch);
    assert!(!m.hoi_phan_tich_lai, "không hỏi Phân tích lại");
    assert!(!m.pt_do_dang, "chạy xong → hết trạng thái dở");
    assert_eq!(nhan_cua(&m, "a.pdf", 2), Nhan::Index, "nhãn sửa tay còn");
    let _ = std::fs::remove_dir_all(&goc);
}

/// Phân tích lại ở thư mục A: PDF giống hệt nằm ở thư mục B giữ nhãn sửa tay; PDF chỉ có ở A thì làm lại từ đầu.
#[test]
fn phan_tich_lai_giu_nhan_pdf_trung_o_thu_muc_khac() {
    let a = thu_muc_tam("pt_lai_a");
    let b = thu_muc_tam("pt_lai_b");
    tao_pdf_rieng(&a.join("chung.pdf"), 3);
    tao_pdf_rieng(&a.join("rieng.pdf"), 3);
    std::fs::copy(a.join("chung.pdf"), b.join("chung.pdf")).unwrap();
    let mut cfg = cau_hinh();
    let ch = cfg.cau_hinh_phan_tich();
    let mut mb = mo(&b, &ch);
    gan_index(&mut mb, &mut cfg, "chung.pdf", 2);
    drop(mb);
    let mut ma = mo(&a, &ch);
    gan_index(&mut ma, &mut cfg, "rieng.pdf", 2);
    ma.bat_dau(&ch, true); // Phân tích lại (đã xác nhận)
    cho_xong(&mut ma, &ch);
    assert_ne!(nhan_cua(&ma, "rieng.pdf", 2), Nhan::Index, "PDF chỉ có ở A: làm lại từ đầu");
    assert_eq!(nhan_cua(&ma, "chung.pdf", 2), Nhan::Index, "PDF trùng ở B: giữ nhãn");
    assert!(ma.bao.as_ref().is_some_and(|(s, _)| s.contains("1 file giống hệt")), "báo giữ nhãn: {:?}", ma.bao);
    let mb = mo(&b, &ch);
    assert_eq!(nhan_cua(&mb, "chung.pdf", 2), Nhan::Index, "mở B vẫn thấy nhãn");
    let _ = std::fs::remove_dir_all(&a);
    let _ = std::fs::remove_dir_all(&b);
}

/// Dựng màn Tách chế độ lưu tay trong harness, có nhãn chưa lưu.
fn man_luu_tay(goc: &Path) -> (std::rc::Rc<std::cell::RefCell<ManTach>>, egui_kittest::Harness<'static>, CauHinhPhanTich) {
    let mut cfg = CauHinh { luu_nhan: LuuNhan::BangTay, ..cau_hinh() };
    let ch = cfg.cau_hinh_phan_tich();
    let mut m = mo(goc, &ch);
    m.cap_nhat_thu_tu();
    let t = m.thu_tu[1];
    m.chon.chon_rieng(t);
    m.lam(Viec::Gan(Nhan::Index), &mut cfg);
    assert!(m.chua_luu(), "lưu tay: gán nhãn → chưa lưu");
    let man = std::rc::Rc::new(std::cell::RefCell::new(m));
    let m2 = man.clone();
    let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1200.0, 760.0)).build_ui(move |ui| {
        crate::giao_dien::chu_de::cai_giao_dien(ui.ctx());
        m2.borrow_mut().ve(ui, &mut cfg);
    });
    h.run_steps(3);
    (man, h, ch)
}

/// ✕ (đặt lại) khi còn nhãn chưa lưu: hỏi; Huỷ → ở lại; Bỏ → đóng thư mục, nhãn không vào kho.
#[test]
fn luu_tay_dong_thu_muc_hoi_huy_va_bo() {
    let goc = thu_muc_tam("luu_tay_dong");
    tao_pdf_rieng(&goc.join("a.pdf"), 3);
    let (man, mut h, ch) = man_luu_tay(&goc);
    man.borrow_mut().dat_lai();
    h.run_steps(3);
    assert!(man.borrow().phien.is_some() && man.borrow().hoi_luu.is_some(), "chưa đóng, đang hỏi");
    h.get_by_label("Huỷ").click();
    h.run_steps(3);
    assert!(man.borrow().phien.is_some() && man.borrow().hoi_luu.is_none() && man.borrow().chua_luu(), "Huỷ: ở lại, nhãn còn trong bộ nhớ");
    man.borrow_mut().dat_lai();
    h.run_steps(3);
    h.get_by_label("Bỏ").click();
    h.run_steps(3);
    assert!(man.borrow().phien.is_none() && man.borrow().thu_muc.is_empty(), "Bỏ: đóng thư mục");
    drop(h);
    let m = mo(&goc, &ch);
    assert_ne!(nhan_cua(&m, "a.pdf", 2), Nhan::Index, "nhãn đã Bỏ không được lưu");
    let _ = std::fs::remove_dir_all(&goc);
}

/// Đổi ô đường dẫn sang thư mục khác khi còn nhãn chưa lưu: hỏi; Huỷ trả đường dẫn cũ; Lưu → lưu rồi đổi thư mục.
#[test]
fn luu_tay_doi_thu_muc_hoi_huy_va_luu() {
    let goc = thu_muc_tam("luu_tay_doi");
    let khac = thu_muc_tam("luu_tay_doi_khac");
    tao_pdf_rieng(&goc.join("a.pdf"), 3);
    tao_pdf_rieng(&khac.join("x.pdf"), 2);
    let (man, mut h, ch) = man_luu_tay(&goc);
    man.borrow_mut().thu_muc = khac.display().to_string();
    h.run_steps(3);
    assert!(matches!(man.borrow().hoi_luu, Some(super::ViecChoLuu::DoiThuMuc)) && man.borrow().bang.is_some(), "đang hỏi, chưa bỏ bảng");
    h.get_by_label("Huỷ").click();
    h.run_steps(3);
    assert_eq!(Path::new(&man.borrow().thu_muc), goc.as_path(), "Huỷ: trả đường dẫn cũ");
    man.borrow_mut().thu_muc = khac.display().to_string();
    h.run_steps(3);
    h.get_by_label("Lưu").click();
    h.run_steps(5);
    assert!(man.borrow().phien.as_ref().is_none_or(|p| p.goc != goc), "Lưu: rời thư mục cũ");
    drop(h);
    let m = mo(&goc, &ch);
    assert_eq!(nhan_cua(&m, "a.pdf", 2), Nhan::Index, "nhãn đã Lưu");
    let _ = std::fs::remove_dir_all(&goc);
    let _ = std::fs::remove_dir_all(&khac);
}

/// Chế độ tự lưu: ✕ không hỏi, lưu luôn.
#[test]
fn tu_luu_dong_thu_muc_khong_hoi() {
    let goc = thu_muc_tam("tu_luu_dong");
    tao_pdf_rieng(&goc.join("a.pdf"), 3);
    let mut cfg = cau_hinh();
    let ch = cfg.cau_hinh_phan_tich();
    let mut m = mo(&goc, &ch);
    gan_index(&mut m, &mut cfg, "a.pdf", 2);
    m.dat_lai();
    assert!(m.phien.is_none() && m.hoi_luu.is_none());
    let m = mo(&goc, &ch);
    assert_eq!(nhan_cua(&m, "a.pdf", 2), Nhan::Index);
    let _ = std::fs::remove_dir_all(&goc);
}
