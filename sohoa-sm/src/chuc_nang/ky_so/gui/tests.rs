//! Test giao diện Ký số (egui_kittest) với nguồn khoá giả: không cần token hay mạng.

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui;
use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT, Queryable};
use sha2_011::{Digest, Sha256};
use zeroize::Zeroizing;

use super::{Loai, ManKySo, Tab};
use crate::chung::license::KiemTra;
use crate::chung::tram::KhoGia;
use crate::chuc_nang::ky_so::core::cau_hinh::{CauHinhKySo, SignatureMode};
use crate::chuc_nang::ky_so::core::loi_ky::{ErrorCode, LoiKy, Result};
use crate::chuc_nang::ky_so::core::mat_ma::chung_thu::Cert;
use crate::chuc_nang::ky_so::core::mat_ma::khoa::{software::SoftwareKey, SigAlg};
use crate::chuc_nang::ky_so::core::mat_ma::thu_pki::TestPki;
use crate::chuc_nang::ky_so::core::nguon_khoa::{CachNhapPin, CertEntry, CertScan, CertSource, NguonKhoa, SigningKey};
use crate::chuc_nang::ky_so::core::pdf::fixture;
use crate::chuc_nang::ky_so::core::pin::{KhoPin, KhoPinBoNho};

const FIXTURES: [&str; 3] = ["table-xref.pdf", "xref-stream.pdf", "word-hybrid-xref.pdf"];
pub(crate) const PIN_DUNG: &str = "123456";

pub(crate) fn thu_muc(ten: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("dema4_ks_gui_{ten}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Thư mục `Goc` có `so` PDF: file đầu ở gốc, các file sau chia vào `Phong1` / `Phong2`.
fn tao_goc(d: &Path, so: usize) -> PathBuf {
    let goc = d.join("Goc");
    for i in 0..so {
        let p = if i == 0 { goc.join(format!("f{i}.pdf")) } else { goc.join(format!("Phong{}", 1 + i % 2)).join(format!("f{i}.pdf")) };
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, fixture(FIXTURES[i % FIXTURES.len()])).unwrap();
    }
    std::path::absolute(goc).unwrap()
}

fn sha(p: &Path) -> String {
    Sha256::digest(std::fs::read(p).unwrap()).iter().map(|x| format!("{x:02x}")).collect()
}

/// Khoá giả: bọc khoá phần mềm, đếm lệnh ký, giả rút token và giả chậm.
struct KhoaGia {
    trong: SoftwareKey,
    cam: Arc<AtomicBool>,
    so_lenh: Arc<AtomicUsize>,
    rut_o_lenh: usize,
    ngu: Duration,
}

impl SigningKey for KhoaGia {
    fn certificate(&self) -> &Cert {
        self.trong.certificate()
    }
    fn algorithm(&self) -> SigAlg {
        self.trong.algorithm()
    }
    fn sign_digest(&self, d: &[u8; 32]) -> Result<Vec<u8>> {
        let n = self.so_lenh.fetch_add(1, Ordering::SeqCst) + 1;
        if n == self.rut_o_lenh {
            self.cam.store(false, Ordering::SeqCst);
        }
        if !self.cam.load(Ordering::SeqCst) {
            return Err(LoiKy::from_code(ErrorCode::TokenRemoved));
        }
        std::thread::sleep(self.ngu);
        self.trong.sign_digest(d)
    }
    fn provider(&self) -> String {
        "khoá giả".into()
    }
}

/// Nguồn khoá giả: hai chứng thư (một dùng được, một hết hạn) hoặc danh sách tuỳ ý.
pub(crate) struct NguonGia {
    pub(crate) pki: TestPki,
    pub(crate) certs: Vec<CertEntry>,
    pub(crate) chan_doan: Vec<String>,
    pub(crate) cam: Arc<AtomicBool>,
    so_lenh: Arc<AtomicUsize>,
    so_lan_mo: AtomicUsize,
    so_lan_liet_ke: AtomicUsize,
    pub(crate) rut_o_lenh: AtomicUsize,
    pub(crate) ngu: Duration,
}

pub(crate) fn muc(cn: &str, tp: &str, dung_duoc: bool) -> CertEntry {
    CertEntry {
        thumbprint: tp.into(),
        common_name: cn.into(),
        subject: format!("CN={cn}, T=Chủ tịch, O=UBND xã Tân Lập, L=Quảng Trị, C=VN"),
        issuer: "CN=CA Nhà nước G2".into(),
        issuer_common_name: "CA Nhà nước G2".into(),
        serial_number: "01".into(),
        valid_from: 1_600_000_000,
        valid_to: if dung_duoc { 1_900_000_000 } else { 1_767_312_000 },
        source: CertSource::UsbToken,
        key_provider: Some("bit4id".into()),
        has_secret_key: true,
        is_expired: !dung_duoc,
        allows_signing: true,
        is_trusted: true,
        can_sign: dung_duoc,
        reason: (!dung_duoc).then(|| "Hết hạn 02/01/2026 — không dùng được để ký.".to_owned()),
    }
}

impl NguonGia {
    pub(crate) fn moi() -> Self {
        let pki = TestPki::new();
        let tp = pki.signer.thumbprint();
        let certs = vec![muc("NGUYỄN VĂN AN", &tp, true), muc("TRẦN THỊ BÌNH", "HETHAN0001", false)];
        Self { pki, certs, chan_doan: Vec::new(), cam: Arc::new(AtomicBool::new(true)), so_lenh: Arc::new(AtomicUsize::new(0)), so_lan_mo: AtomicUsize::new(0), so_lan_liet_ke: AtomicUsize::new(0), rut_o_lenh: AtomicUsize::new(0), ngu: Duration::ZERO }
    }

    pub(crate) fn thumbprint(&self) -> String {
        self.pki.signer.thumbprint()
    }
}

impl NguonKhoa for NguonGia {
    fn liet_ke(&self) -> CertScan {
        self.so_lan_liet_ke.fetch_add(1, Ordering::SeqCst);
        CertScan { certificates: self.certs.clone(), diagnostics: self.chan_doan.clone() }
    }
    fn con_cam(&self, _: &str) -> bool {
        self.cam.load(Ordering::SeqCst)
    }
    fn cach_nhap_pin(&self, _: &str) -> CachNhapPin {
        CachNhapPin::App
    }
    fn mo(&self, _: &str, pin: Option<&Zeroizing<String>>) -> Result<Box<dyn SigningKey>> {
        self.so_lan_mo.fetch_add(1, Ordering::SeqCst);
        if pin.is_none_or(|p| p.as_str() != PIN_DUNG) {
            return Err(LoiKy::new(ErrorCode::PinIncorrect, "Mã PIN không đúng."));
        }
        Ok(Box::new(KhoaGia { trong: self.pki.software_key(), cam: self.cam.clone(), so_lenh: self.so_lenh.clone(), rut_o_lenh: self.rut_o_lenh.load(Ordering::SeqCst), ngu: self.ngu }))
    }
}

struct Th {
    h: egui_kittest::Harness<'static>,
    man: Rc<RefCell<ManKySo>>,
    cfg: Rc<RefCell<CauHinhKySo>>,
    nguon: Arc<NguonGia>,
    kho_pin: Arc<KhoPinBoNho>,
    kho_gia: Arc<KhoGia>,
    ghi_cfg: Rc<Cell<u32>>,
}

/// Cấu hình thử: không có máy chủ dấu thời gian, chữ ký ẩn (không cần font).
fn cau_hinh_thu() -> CauHinhKySo {
    CauHinhKySo { hien_thi: SignatureMode::Hidden, tsa: String::new(), song_song: 2, ..CauHinhKySo::default() }
}

fn dung(nguon: NguonGia, han_luot: u32) -> Th {
    let nguon = Arc::new(nguon);
    let kho_pin = Arc::new(KhoPinBoNho::default());
    let kho_gia = Arc::new(KhoGia::moi(han_luot));
    let kt = KiemTra::gia(kho_gia.clone());
    kt.mo_app();
    kt.moc().recv_timeout(Duration::from_secs(5)).unwrap();
    let mut m = ManKySo::voi_nguon(nguon.clone(), kho_pin.clone(), kt);
    m.chay.thu_khong_tin_cay = true;
    m.chay.chuoi_thu = vec![nguon.pki.ca.clone()];
    let man = Rc::new(RefCell::new(m));
    let cfg = Rc::new(RefCell::new(cau_hinh_thu()));
    let ghi_cfg = Rc::new(Cell::new(0u32));
    let (m2, c2, g2) = (man.clone(), cfg.clone(), ghi_cfg.clone());
    let mut da_cai = false;
    let h = egui_kittest::Harness::builder().with_size(egui::vec2(1500.0, 860.0)).build_ui(move |ui| {
        if !std::mem::replace(&mut da_cai, true) {
            crate::giao_dien::chu_de::cai_giao_dien(ui.ctx());
        }
        crate::giao_dien::chan_trang::dat_thong_tin(ui.ctx(), crate::giao_dien::chan_trang::ThongTinMay { ten_pc: "PC-01".into(), mac: "A4:5E:60:12:9C:0F".into(), ip: "192.168.1.25".into() });
        crate::giao_dien::lich_su_mo::dat_du_lieu(ui.ctx(), &[], &[]);
        let (mut m, mut c) = (m2.borrow_mut(), c2.borrow_mut());
        if m.ve(ui, &mut c) {
            g2.set(g2.get() + 1);
        }
    });
    Th { h, man, cfg, nguon, kho_pin, kho_gia, ghi_cfg }
}

impl Th {
    /// Chạy khung hình cho tới khi `f` đúng (tối đa ~15 s).
    fn cho(&mut self, f: impl Fn(&ManKySo) -> bool) {
        let han = Instant::now() + Duration::from_secs(15);
        loop {
            self.h.run_steps(2);
            if f(&self.man.borrow()) {
                return;
            }
            assert!(Instant::now() < han, "hết giờ chờ trạng thái mong đợi");
            std::thread::sleep(Duration::from_millis(15));
        }
    }

    fn mo(&mut self, goc: &Path, so_file: usize) {
        assert!(self.man.borrow_mut().mo_duong_dan(goc.to_path_buf()));
        self.cho(|m| m.ds.len() == so_file && m.chung_thu.quet.is_some());
        self.h.run_steps(2);
    }

    fn ky(&mut self) {
        let n = self.man.borrow().so_se_ky();
        self.h.get_by_role_and_label(Role::Button, &format!("Ký số ({n})")).click();
        self.h.run_steps(3);
    }

    fn go_pin(&mut self, pin: &str) {
        self.cho(|m| m.chay.hop_pin_dang_mo());
        self.h.run_steps(4);
        self.h.get_by_role_and_label(Role::PasswordInput, "Mã PIN").focus();
        self.h.get_by_role_and_label(Role::PasswordInput, "Mã PIN").type_text(pin);
        self.h.run_steps(2);
        assert!(self.h.query_by_label_contains(pin).is_none(), "mã PIN không hiện ra trong cây giao diện");
        self.h.key_press(egui::Key::Enter);
        self.h.run_steps(3);
    }

    fn so_ds(&self, l: Loai) -> usize {
        self.man.borrow().dem(l)
    }
}

// ---- màn đầu ----

#[test]
fn man_dau_ky_so_co_dau_vao_cach_lam_va_khong_dang_phat_trien() {
    let mut t = dung(NguonGia::moi(), 10);
    t.h.run_steps(3);
    t.h.get_by_label("Đầu vào:");
    t.h.get_by_role_and_label(Role::Button, "Mở thư mục");
    t.h.get_by_role_and_label(Role::Button, "Mở file PDF");
    t.h.get_by_label("Cách làm");
    t.h.get_by_role_and_label(Role::Link, "Trang chủ");
    assert!(t.h.query_by_label("ĐANG PHÁT TRIỂN").is_none());
    assert!(t.h.query_by_label_contains("vẫn kiểm tra chữ ký được").is_none(), "có chứng thư thì không có ô vàng");
}

#[test]
fn dan_thu_muc_mo_duoc_con_file_khong_phai_thu_muc_hoac_pdf_thi_bao() {
    let d = thu_muc("dan");
    let goc = tao_goc(&d, 3);
    let txt = d.join("x.txt");
    std::fs::write(&txt, b"x").unwrap();
    let mut t = dung(NguonGia::moi(), 10);
    t.h.run_steps(2);
    t.h.event(egui::Event::Paste(txt.display().to_string()));
    t.h.run_steps(3);
    assert!(!t.man.borrow().dang_mo());
    t.h.get_by_label_contains("Không phải thư mục hoặc file PDF có trên máy");
    t.h.event(egui::Event::Paste(goc.display().to_string()));
    t.h.run_steps(3);
    t.cho(|m| m.ds.len() == 3);
    assert!(t.man.borrow().dang_mo());
    let _ = std::fs::remove_dir_all(&d);
}

// ---- màn làm việc ----

#[test]
fn thu_muc_3_pdf_hien_3_dong_nhom_theo_thu_muc_con_va_chung_thu_het_han_mo() {
    let d = thu_muc("ds");
    let goc = tao_goc(&d, 3);
    let mut t = dung(NguonGia::moi(), 10);
    t.mo(&goc, 3);
    for ten in ["f0.pdf", "f1.pdf", "f2.pdf"] {
        t.h.get_by_role_and_label(Role::CheckBox, ten);
    }
    t.h.get_by_label("Phong1");
    t.h.get_by_label("Phong2");
    assert_eq!(t.man.borrow().dong_hien().len(), 3);
    // Chứng thư: dùng được chọn sẵn, hết hạn mờ kèm lý do và không chọn được
    t.h.get_by_role_and_label(Role::RadioButton, "NGUYỄN VĂN AN");
    t.h.get_by_label("Hết hạn 02/01/2026 — không dùng được để ký.");
    assert_eq!(t.man.borrow().chung_thu.chon.as_deref(), Some(t.nguon.thumbprint().as_str()), "chứng thư ký được đầu tiên được chọn sẵn");
    t.h.get_by_role_and_label(Role::RadioButton, "TRẦN THỊ BÌNH").click();
    t.h.run_steps(3);
    assert_eq!(t.man.borrow().chung_thu.chon.as_deref(), Some(t.nguon.thumbprint().as_str()), "bấm chứng thư hết hạn không đổi lựa chọn");
    t.h.get_by_role_and_label(Role::Button, "Ký số (3)");
    t.h.get_by_label_contains("3 file chờ ký");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn nut_x_cuoi_o_duong_dan_dong_dau_vao_ve_man_dau() {
    let d = thu_muc("dong_x");
    let goc = tao_goc(&d, 2);
    let mut t = dung(NguonGia::moi(), 10);
    t.mo(&goc, 2);
    t.h.get_by_role_and_label(Role::Button, "Đóng thư mục đang mở").click();
    t.h.run_steps(3);
    assert!(t.man.borrow().duong_dan_mo().is_none(), "× đóng đầu vào");
    assert!(t.man.borrow().ds.is_empty());
    t.h.get_by_role_and_label(Role::Button, "Mở thư mục");
    assert!(t.h.query_by_label("Đóng thư mục đang mở").is_none(), "màn đầu không có ×");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn nut_ky_tat_khi_khong_co_chung_thu_ky_duoc_hoac_het_file_chon() {
    let d = thu_muc("tat");
    let goc = tao_goc(&d, 2);
    let mut n = NguonGia::moi();
    n.certs = vec![muc("TRẦN THỊ BÌNH", "HETHAN0001", false)];
    let mut t = dung(n, 10);
    t.mo(&goc, 2);
    assert!(t.h.get_by_role_and_label(Role::Button, "Ký số (2)").accesskit_node().is_disabled(), "chưa có chứng thư ký được");
    assert!(t.man.borrow().chung_thu.chung_thu_chon().is_none());
    // Có chứng thư nhưng bỏ tick hết file
    let d2 = thu_muc("tat2");
    let goc2 = tao_goc(&d2, 2);
    let mut t2 = dung(NguonGia::moi(), 10);
    t2.mo(&goc2, 2);
    t2.h.get_by_role_and_label(Role::CheckBox, "Chọn tất cả").click();
    t2.h.run_steps(3);
    assert!(t2.h.get_by_role_and_label(Role::Button, "Ký số (0)").accesskit_node().is_disabled());
    let _ = std::fs::remove_dir_all(&d);
    let _ = std::fs::remove_dir_all(&d2);
}

#[test]
fn lam_moi_chung_thu_liet_ke_lai_o_luong_nen() {
    let d = thu_muc("lm");
    let goc = tao_goc(&d, 1);
    let mut t = dung(NguonGia::moi(), 10);
    t.mo(&goc, 1);
    let truoc = t.nguon.so_lan_liet_ke.load(Ordering::SeqCst);
    t.h.get_by_role_and_label(Role::Button, "Làm mới chứng thư").click();
    t.cho(|m| !m.chung_thu.dang_tai() && m.chung_thu.quet.is_some());
    t.h.run_steps(2);
    t.cho(|_| true);
    assert!(t.nguon.so_lan_liet_ke.load(Ordering::SeqCst) > truoc);
    let _ = std::fs::remove_dir_all(&d);
}

// ---- hộp PIN ----

#[test]
fn hop_pin_esc_huy_khong_chay_lo_va_khong_lo_pin() {
    let d = thu_muc("pin_esc");
    let goc = tao_goc(&d, 2);
    let mut t = dung(NguonGia::moi(), 10);
    t.mo(&goc, 2);
    t.ky();
    t.cho(|m| m.chay.hop_pin_dang_mo());
    t.h.get_by_role_and_label(Role::PasswordInput, "Mã PIN");
    t.h.get_by_label("Nhập mã PIN của token");
    t.h.get_by_label("Nhớ mã PIN trên máy này");
    t.h.key_press(egui::Key::Escape);
    t.cho(|m| !m.chay.hop_pin_dang_mo() && !m.dang_chay());
    t.h.run_steps(3);
    assert_eq!(t.so_ds(Loai::Xong), 0);
    assert_eq!(t.nguon.so_lan_mo.load(Ordering::SeqCst), 0, "huỷ ở hộp PIN thì không mở khoá");
    assert!(!d.join("Goc_DaKySo").exists());
    assert_eq!(t.kho_gia.da_dung(), 0, "huỷ không tốn lượt");
    assert!(t.h.query_by_label_contains("Không ký được").is_none(), "huỷ PIN không báo lỗi");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn pin_sai_khong_luu_bao_loi_roi_hoi_lai_pin_dung_thi_ky_va_nho_pin_luu() {
    let d = thu_muc("pin_nho");
    let goc = tao_goc(&d, 2);
    let mut t = dung(NguonGia::moi(), 10);
    t.mo(&goc, 2);
    // Bật "Nhớ mã PIN" ở thẻ cột phải
    t.h.get_by_role_and_label(Role::CheckBox, "Nhớ mã PIN").click();
    t.h.run_steps(3);
    assert!(t.cfg.borrow().nho_pin);
    assert!(t.ghi_cfg.get() > 0, "đổi 'Nhớ mã PIN' được ghi vào cấu hình");
    t.ky();
    t.go_pin("999999");
    // PIN sai: hộp PIN mở lại ở biến thể lỗi, PIN không được lưu, không tốn lượt
    t.cho(|m| m.chay.hop_pin_dang_mo());
    t.h.run_steps(3);
    t.h.get_by_label_contains("Mã PIN không đúng");
    assert!(t.h.query_by_label_contains("Hết số lần thử thì token bị khoá").is_some());
    assert!(!t.kho_pin.co(&t.nguon.thumbprint()), "PIN sai không được lưu");
    assert_eq!(t.kho_gia.da_dung(), 0);
    // PIN đúng: ký xong, PIN được lưu
    t.go_pin(PIN_DUNG);
    t.cho(|m| m.chay.da_ket_thuc());
    assert!(t.kho_pin.co(&t.nguon.thumbprint()), "bật Nhớ + PIN đúng thì lưu");
    assert_eq!(t.so_ds(Loai::Xong), 2, "{}", t.man.borrow().chay.chi_tiet());
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn pin_da_luu_thi_khong_hoi_va_nut_xoa_pin_da_luu_xoa_het() {
    let d = thu_muc("pin_luu");
    let goc = tao_goc(&d, 2);
    let mut t = dung(NguonGia::moi(), 10);
    t.kho_pin.luu(&t.nguon.thumbprint(), PIN_DUNG).unwrap();
    t.mo(&goc, 2);
    t.ky();
    t.cho(|m| m.chay.da_ket_thuc());
    assert!(!t.man.borrow().chay.hop_pin_dang_mo());
    assert_eq!(t.so_ds(Loai::Xong), 2, "{} — có PIN đã lưu thì ký luôn, không hỏi", t.man.borrow().chay.chi_tiet());
    t.h.get_by_role_and_label(Role::Button, "Đóng").click();
    t.h.run_steps(3);
    t.h.get_by_role_and_label(Role::Link, "Xoá PIN đã lưu").click();
    t.h.run_steps(3);
    assert!(!t.kho_pin.co(&t.nguon.thumbprint()));
    t.h.get_by_label("Đã xoá 1 mã PIN đã lưu");
    let _ = std::fs::remove_dir_all(&d);
}

// ---- chạy lô ----

#[test]
fn chay_lo_3_file_ra_thu_muc_da_ky_goc_khong_doi_va_tinh_mot_luot() {
    let d = thu_muc("lo3");
    let goc = tao_goc(&d, 3);
    let truoc: Vec<String> = ["f0.pdf", "Phong2/f1.pdf", "Phong1/f2.pdf"].iter().map(|r| sha(&goc.join(r))).collect();
    let mut t = dung(NguonGia::moi(), 10);
    t.mo(&goc, 3);
    t.ky();
    t.go_pin(PIN_DUNG);
    t.cho(|m| m.chay.da_ket_thuc());
    t.h.get_by_label("Đã ký xong — 3 file");
    t.h.get_by_label("Lô này đã tính 1 lượt.");
    assert_eq!(t.so_ds(Loai::Xong), 3, "{}", t.man.borrow().chay.chi_tiet());
    assert!(!t.man.borrow().dang_chay(), "kết thúc thì không còn khoá menu");
    let ra = d.join("Goc_DaKySo");
    for r in ["f0.pdf", "Phong2/f1.pdf", "Phong1/f2.pdf"] {
        assert!(ra.join(r).is_file(), "thiếu {r}");
    }
    let sau: Vec<String> = ["f0.pdf", "Phong2/f1.pdf", "Phong1/f2.pdf"].iter().map(|r| sha(&goc.join(r))).collect();
    assert_eq!(truoc, sau, "file gốc không đổi");
    assert_eq!(t.man.borrow().thu_muc_ket_qua(), Some(ra));
    let kho = t.kho_gia.clone();
    t.cho(|_| kho.da_dung() == 1);
    t.h.get_by_role_and_label(Role::Button, "Đóng").click();
    t.h.run_steps(3);
    assert!(t.h.query_by_label("Đã ký xong — 3 file").is_none());
    // Dòng gần đây: Đã ký 3/3
    let m = t.man.borrow().muc_gan_day().unwrap();
    assert_eq!((m.tinh.xong, m.tinh.tong, m.tinh.loi), (3, 3, false));
    assert!(m.tinh.chu.starts_with("Đã ký 3/3"));
    assert_eq!(m.cn, crate::giao_dien::gan_day::ChucNang::KySo);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn dung_giua_chung_ket_qua_co_so_da_ky() {
    let d = thu_muc("dung");
    let goc = tao_goc(&d, 8);
    let mut n = NguonGia::moi();
    n.ngu = Duration::from_millis(250);
    let mut t = dung(n, 10);
    t.mo(&goc, 8);
    t.ky();
    t.go_pin(PIN_DUNG);
    t.cho(|m| m.chay.da_ky_duoc() >= 1);
    assert!(t.man.borrow().dang_chay());
    t.h.get_by_role_and_label(Role::Button, "Dừng").click();
    t.cho(|m| m.chay.da_ket_thuc());
    let xong = t.so_ds(Loai::Xong);
    assert!((1..8).contains(&xong), "đã ký {xong}");
    t.h.get_by_label_contains("Đã dừng —");
    assert_eq!(t.so_ds(Loai::Loi), 0, "file chưa ký vì dừng không tính là lỗi");
    // Không còn file tạm trong thư mục ra
    let mut tam = 0;
    for e in walk(&d.join("Goc_DaKySo")) {
        if e.extension().is_none_or(|x| x != "pdf") {
            tam += 1;
        }
    }
    assert_eq!(tam, 0);
    let _ = std::fs::remove_dir_all(&d);
}

fn walk(d: &Path) -> Vec<PathBuf> {
    let mut v = Vec::new();
    if let Ok(rd) = std::fs::read_dir(d) {
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                v.extend(walk(&p));
            } else {
                v.push(p);
            }
        }
    }
    v
}

#[test]
fn rut_token_giua_lo_hien_hop_do_cam_lai_bam_ky_tiep_ky_not() {
    let d = thu_muc("rut");
    let goc = tao_goc(&d, 6);
    let mut n = NguonGia::moi();
    n.rut_o_lenh.store(3, Ordering::SeqCst);
    n.ngu = Duration::from_millis(40);
    let mut t = dung(n, 10);
    t.mo(&goc, 6);
    t.ky();
    t.go_pin(PIN_DUNG);
    t.cho(|m| m.chay.dang_tam_dung_rut_token());
    t.h.run_steps(3);
    t.h.get_by_label("Lô đã dừng: mất kết nối token");
    t.h.get_by_label_contains("Token đã bị rút ra");
    assert!(t.man.borrow().dang_chay(), "đang tạm dừng vẫn khoá menu / hỏi khi đóng app");
    let con = 6 - t.man.borrow().chay.da_ky_duoc();
    t.h.get_by_role_and_label(Role::Button, &format!("Ký tiếp {con} file"));
    // Cắm lại token rồi ký tiếp: hỏi PIN lại (không nhớ) rồi ký nốt
    t.nguon.cam.store(true, Ordering::SeqCst);
    t.nguon.rut_o_lenh.store(0, Ordering::SeqCst);
    t.h.run_steps(4);
    t.h.get_by_role_and_label(Role::Button, &format!("Ký tiếp {con} file")).click();
    t.h.run_steps(3);
    t.go_pin(PIN_DUNG);
    t.cho(|m| m.chay.da_ket_thuc());
    assert_eq!(t.so_ds(Loai::Xong), 6, "ký đủ sau khi cắm lại: {}", t.man.borrow().chay.chi_tiet());
    t.h.get_by_label("Đã ký xong — 6 file");
    let kho = t.kho_gia.clone();
    t.cho(|_| kho.da_dung() == 1);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn tsa_khong_tra_loi_hoi_ky_khong_dau_thoi_gian_dong_y_thi_ky() {
    let d = thu_muc("tsa");
    let goc = tao_goc(&d, 2);
    let mut t = dung(NguonGia::moi(), 10);
    // Cổng đóng: từ chối kết nối ngay
    t.cfg.borrow_mut().tsa = "http://127.0.0.1:9/".into();
    t.mo(&goc, 2);
    t.ky();
    t.go_pin(PIN_DUNG);
    t.cho(|m| m.chay.hoi_khong_tsa());
    assert!(t.h.get_all_by_label_contains("Không lấy được giờ của máy chủ dấu thời gian").next().is_some());
    assert_eq!(t.so_ds(Loai::Xong), 0, "mặc định không ký khi không có dấu thời gian");
    assert_eq!(t.kho_gia.da_dung(), 0, "lô không ký file nào thì hoàn lượt");
    t.h.run_steps(4);
    t.h.get_by_role_and_label(Role::Button, "Ký không có dấu thời gian").click();
    t.h.run_steps(3);
    t.cho(|m| m.chay.da_ket_thuc());
    assert_eq!(t.so_ds(Loai::Xong), 2, "{}", t.man.borrow().chay.chi_tiet());
    assert!(t.h.get_all_by_label_contains("không có dấu thời gian").next().is_some());
    assert_eq!(t.nguon.so_lan_mo.load(Ordering::SeqCst), 1, "dùng lại khoá đã mở, không hỏi PIN lần nữa");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn trung_ten_hoi_giu_ca_hai_hoac_ghi_de() {
    let d = thu_muc("trung");
    let goc = tao_goc(&d, 2);
    std::fs::create_dir_all(d.join("Goc_DaKySo")).unwrap();
    std::fs::write(d.join("Goc_DaKySo/f0.pdf"), b"cu").unwrap();
    let mut t = dung(NguonGia::moi(), 10);
    t.mo(&goc, 2);
    t.ky();
    t.h.get_by_label("File kết quả đã có");
    t.h.get_by_role_and_label(Role::Button, "Giữ cả hai").click();
    t.h.run_steps(3);
    t.go_pin(PIN_DUNG);
    t.cho(|m| m.chay.da_ket_thuc());
    assert_eq!(std::fs::read(d.join("Goc_DaKySo/f0.pdf")).unwrap(), b"cu", "giữ cả hai: không đụng bản cũ");
    assert!(d.join("Goc_DaKySo/f0 (1).pdf").is_file());
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn het_luot_hien_popup_lien_he_khong_hoi_pin() {
    let d = thu_muc("het_luot");
    let goc = tao_goc(&d, 2);
    let mut t = dung(NguonGia::moi(), 0);
    t.mo(&goc, 2);
    t.ky();
    t.h.get_by_label("Lý do: Số lần dùng còn lại (");
    assert!(!t.man.borrow().chay.hop_pin_dang_mo(), "hết lượt thì không hỏi PIN");
    assert_eq!(t.nguon.so_lan_mo.load(Ordering::SeqCst), 0);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn ky_so_dang_chay_khi_mo_khoa_hoac_dang_ky() {
    let d = thu_muc("dang_chay");
    let goc = tao_goc(&d, 2);
    let mut n = NguonGia::moi();
    n.ngu = Duration::from_millis(150);
    let mut t = dung(n, 10);
    t.mo(&goc, 2);
    assert!(!t.man.borrow().dang_chay() && !t.man.borrow().co_hop());
    t.ky();
    t.cho(|m| m.chay.hop_pin_dang_mo());
    assert!(t.man.borrow().dang_chay() && t.man.borrow().co_hop(), "đang hỏi PIN: khoá menu, không nhận kéo thả");
    t.go_pin(PIN_DUNG);
    t.cho(|m| m.chay.da_ket_thuc());
    assert!(!t.man.borrow().dang_chay());
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn doi_sang_tab_kiem_tra_hien_man_kiem_tra_khong_tinh_luot() {
    let d = thu_muc("tab");
    let goc = tao_goc(&d, 1);
    let mut t = dung(NguonGia::moi(), 10);
    t.mo(&goc, 1);
    t.h.get_by_role_and_label(Role::Tab, "Ký số");
    t.h.get_by_role_and_label(Role::Tab, "Kiểm tra chữ ký").click();
    t.h.run_steps(3);
    assert_eq!(t.man.borrow().tab, Tab::KiemTra);
    t.man.borrow_mut().kt.thu_hoi = false;
    t.h.get_by_label_contains("Kiểm tra không tính lượt");
    let _ = std::fs::remove_dir_all(&d);
}

// ---- máy chỉ kiểm tra chữ ký ----

#[cfg(not(windows))]
#[test]
fn khong_co_token_man_dau_co_o_vang_mo_file_vao_thang_tab_kiem_tra() {
    let d = thu_muc("chi_kt");
    let goc = tao_goc(&d, 1);
    let mut n = NguonGia::moi();
    n.certs.clear();
    n.chan_doan = vec!["bit4id: không nạp được thư viện (bản Intel, máy này là Apple Silicon).".into(), "Chưa ký được trên máy này (không có driver USB token cho macOS hoặc chưa cắm token); vẫn kiểm tra chữ ký được.".into()];
    let mut t = dung(n, 10);
    t.cho(|m| m.chi_kiem_tra());
    t.h.run_steps(3);
    t.h.get_by_label_contains("chưa hỗ trợ token này; vẫn kiểm tra chữ ký được.");
    t.h.get_by_label_contains("không nạp được thư viện");
    t.h.get_by_role_and_label(Role::Button, "Cách cài driver token");
    t.h.get_by_label("Đầu vào:");
    let truoc = t.nguon.so_lan_liet_ke.load(Ordering::SeqCst);
    t.h.get_by_role_and_label(Role::Button, "Tìm lại token").click();
    let nguon = t.nguon.clone();
    t.cho(|_| nguon.so_lan_liet_ke.load(Ordering::SeqCst) > truoc);
    t.h.get_by_role_and_label(Role::Button, "Cách cài driver token").click();
    t.h.run_steps(3);
    assert!(t.man.borrow().mo_huong_dan);
    // Mở file: vào thẳng tab Kiểm tra, không có tab Ký số
    t.mo(&goc, 1);
    assert_eq!(t.man.borrow().tab, Tab::KiemTra);
    t.h.get_by_role_and_label(Role::Tab, "Kiểm tra chữ ký");
    assert!(t.h.query_by_role_and_label(Role::Tab, "Ký số").is_none());
    let _ = std::fs::remove_dir_all(&d);
}

// ---- cấu hình thẻ hiển thị ----

#[test]
fn doi_ly_do_va_nho_pin_ghi_cau_hinh_ra_ngoai() {
    let d = thu_muc("cfg");
    let goc = tao_goc(&d, 1);
    let mut t = dung(NguonGia::moi(), 10);
    t.mo(&goc, 1);
    t.h.get_by_role_and_label(Role::TextInput, "Lý do").focus();
    t.h.get_by_role_and_label(Role::TextInput, "Lý do").type_text("Phê duyệt");
    t.h.run_steps(3);
    assert_eq!(t.cfg.borrow().ly_do, "Phê duyệt");
    t.h.key_press(egui::Key::Enter);
    t.h.run_steps(3);
    assert!(t.ghi_cfg.get() > 0, "rời ô chữ thì báo app ghi cấu hình");
    let _ = std::fs::remove_dir_all(&d);
}


// ---- vị trí chữ ký ----

use super::vi_tri::tests::{pdf_thu, TrangThu};

/// Thư mục `Goc` có một PDF 3 trang.
fn tao_goc_3_trang(d: &Path) -> PathBuf {
    let goc = d.join("Goc");
    std::fs::create_dir_all(&goc).unwrap();
    std::fs::write(goc.join("ba_trang.pdf"), pdf_thu(&[TrangThu::a4(), TrangThu::a4(), TrangThu::a4()])).unwrap();
    std::path::absolute(goc).unwrap()
}

fn dung_vi_tri(ten: &str) -> (Th, PathBuf) {
    let d = thu_muc(ten);
    let goc = tao_goc_3_trang(&d);
    let mut t = dung(NguonGia::moi(), 10);
    t.cfg.borrow_mut().hien_thi = SignatureMode::Text;
    t.mo(&goc, 1);
    t.cho(|m| m.vt.so_trang() == 3);
    t.h.run_steps(3);
    (t, d)
}

fn khung_cua(t: &Th) -> Vec<crate::chuc_nang::ky_so::core::pdf::hinh_hoc::Placement> {
    let m = t.man.borrow();
    let f = m.ds[0].f.duong_dan.clone();
    m.vt.khung_hien(&t.cfg.borrow(), &f)
}

fn keo(t: &mut Th, tu: egui::Pos2, den: egui::Pos2) {
    t.h.event(egui::Event::PointerMoved(tu));
    t.h.run_steps(1);
    t.h.event(egui::Event::PointerButton { pos: tu, button: egui::PointerButton::Primary, pressed: true, modifiers: Default::default() });
    t.h.run_steps(1);
    let nua = tu + (den - tu) * 0.5;
    t.h.event(egui::Event::PointerMoved(nua));
    t.h.run_steps(1);
    t.h.event(egui::Event::PointerMoved(den));
    t.h.run_steps(1);
    t.h.event(egui::Event::PointerButton { pos: den, button: egui::PointerButton::Primary, pressed: false, modifiers: Default::default() });
    t.h.run_steps(2);
}

#[test]
fn xem_trang_3_trang_co_mot_khung_theo_mau_o_trang_cuoi() {
    let (mut t, d) = dung_vi_tri("vt_mau");
    t.h.get_by_role_and_label(Role::Image, "Trang xem");
    for so in 1..=3 {
        t.h.get_by_role_and_label(Role::Button, &format!("Trang {so}"));
    }
    let k = khung_cua(&t);
    assert_eq!(k.len(), 1);
    assert_eq!(k[0].page, 3);
    // Mở file thì nhảy tới trang có khung; sang trang 1 thì không còn thấy khung
    assert_eq!(t.man.borrow().vt.trang_dang_xem(), 3);
    t.h.get_by_role_and_label(Role::Button, "Khung chữ ký 1");
    t.h.get_by_role_and_label(Role::Button, "Trang 1").click();
    t.h.run_steps(3);
    assert!(t.h.query_by_label_contains("Khung chữ ký").is_none());
    t.h.get_by_role_and_label(Role::Button, "Trang 3").click();
    t.h.run_steps(3);
    t.h.get_by_role_and_label(Role::Button, "Khung chữ ký 1");
    // Ảnh trang được render ở luồng nền
    t.cho(|m| m.vt.lon_da_co(3));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn keo_khung_doi_vi_tri_va_chi_ghi_khung_chung_khong_sua_mau() {
    let (mut t, d) = dung_vi_tri("vt_keo");
    t.h.get_by_role_and_label(Role::Button, "Trang 3").click();
    t.h.run_steps(3);
    let truoc = khung_cua(&t)[0];
    let mau_truoc = t.cfg.borrow().mau.clone();
    let r = t.h.get_by_role_and_label(Role::Button, "Khung chữ ký 1").rect();
    keo(&mut t, r.center(), r.center() + egui::vec2(-60.0, -40.0));
    let sau = khung_cua(&t)[0];
    assert!(sau.x_ratio < truoc.x_ratio - 0.01 && sau.y_ratio < truoc.y_ratio - 0.01, "{truoc:?} → {sau:?}");
    assert!((sau.width_ratio - truoc.width_ratio).abs() < 1e-9, "dời khung không đổi cỡ");
    assert!(t.man.borrow().vt.chung.is_some(), "mặc định áp cho mọi file");
    assert_eq!(t.cfg.borrow().mau, mau_truoc);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn keo_goc_doi_co_va_khong_ra_ngoai_trang() {
    let (mut t, d) = dung_vi_tri("vt_goc");
    t.h.get_by_role_and_label(Role::Button, "Trang 3").click();
    t.h.run_steps(3);
    t.h.get_by_role_and_label(Role::Button, "Khung chữ ký 1").click();
    t.h.run_steps(3);
    let truoc = khung_cua(&t)[0];
    let r = t.h.get_by_role_and_label(Role::Button, "Khung chữ ký 1").rect();
    // Góc dưới phải của khung kéo ra xa quá mép trang
    keo(&mut t, r.right_bottom(), r.right_bottom() + egui::vec2(400.0, 400.0));
    let sau = khung_cua(&t)[0];
    assert!(sau.width_ratio >= truoc.width_ratio && sau.height_ratio >= truoc.height_ratio, "{truoc:?} → {sau:?}");
    assert!(sau.x_ratio + sau.width_ratio <= 1.0 + 1e-9 && sau.y_ratio + sau.height_ratio <= 1.0 + 1e-9);
    assert!((sau.x_ratio - truoc.x_ratio).abs() < 1e-9, "góc đối diện đứng yên");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn chuot_phai_them_khung_delete_xoa_khung_va_khung_cuoi_khong_xoa_duoc() {
    let (mut t, d) = dung_vi_tri("vt_them");
    t.h.get_by_role_and_label(Role::Button, "Trang 3").click();
    t.h.run_steps(3);
    t.h.get_by_role_and_label(Role::Image, "Trang xem").click_secondary();
    t.h.run_steps(3);
    t.h.get_by_label("Thêm chữ ký ở đây").click();
    t.h.run_steps(3);
    assert_eq!(khung_cua(&t).len(), 2);
    t.h.get_by_role_and_label(Role::Button, "Khung chữ ký 2");
    // Khung mới đang được chọn: Delete xoá nó
    t.h.key_press(egui::Key::Delete);
    t.h.run_steps(3);
    assert_eq!(khung_cua(&t).len(), 1);
    // Khung cuối: không xoá
    t.h.get_by_role_and_label(Role::Button, "Khung chữ ký 1").click();
    t.h.run_steps(2);
    t.h.key_press(egui::Key::Delete);
    t.h.run_steps(3);
    assert_eq!(khung_cua(&t).len(), 1);
    t.h.get_by_label_contains("Cần ít nhất một khung chữ ký");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn phim_mui_ten_doi_trang_va_khung_di_vao_lo_ky_theo_tung_file() {
    let (mut t, d) = dung_vi_tri("vt_phim");
    assert_eq!(t.man.borrow().vt.trang_dang_xem(), 3, "mở file thì tới trang có khung");
    t.h.key_press(egui::Key::ArrowRight);
    t.h.run_steps(2);
    assert_eq!(t.man.borrow().vt.trang_dang_xem(), 3, "không quá trang cuối");
    t.h.key_press(egui::Key::ArrowLeft);
    t.h.run_steps(2);
    t.h.key_press(egui::Key::ArrowLeft);
    t.h.run_steps(2);
    assert_eq!(t.man.borrow().vt.trang_dang_xem(), 1);
    t.h.key_press(egui::Key::ArrowRight);
    t.h.run_steps(2);
    assert_eq!(t.man.borrow().vt.trang_dang_xem(), 2);
    // Đặt khung ở trang 2 rồi bấm Ký: yêu cầu của lô mang đúng khung cho file đó
    t.h.get_by_role_and_label(Role::Image, "Trang xem").click_secondary();
    t.h.run_steps(3);
    t.h.get_by_label("Thêm chữ ký ở đây").click();
    t.h.run_steps(3);
    let f = t.man.borrow().ds[0].f.duong_dan.clone();
    let m = t.man.borrow().vt.yeu_cau_cho(std::slice::from_ref(&f));
    assert_eq!(m[&f].len(), 2);
    assert!(m[&f].iter().any(|p| p.page == 2));
    let _ = std::fs::remove_dir_all(&d);
}

// ---- kiểm tra chữ ký ----

use crate::chuc_nang::ky_so::core::bao_cao::NhomKq;

/// Thư mục `Goc`: một file đã ký (khoá thử, không thuộc CA Ban Cơ yếu), một file ký rồi bị sửa 1 byte trong thư mục
/// `*_DaKySo`, một file không có chữ ký.
pub(crate) fn tao_goc_kiem_tra(d: &Path) -> PathBuf {
    let goc = d.join("Goc");
    std::fs::create_dir_all(goc.join("Phong_DaKySo")).unwrap();
    std::fs::write(goc.join("a_da_ky.pdf"), fixture("verify/ky-tsa.pdf")).unwrap();
    let mut hong = fixture("verify/ky-tsa.pdf");
    hong[200] ^= 0x01;
    std::fs::write(goc.join("Phong_DaKySo").join("b_bi_sua.pdf"), hong).unwrap();
    std::fs::write(goc.join("c_khong_ky.pdf"), fixture("table-xref.pdf")).unwrap();
    std::path::absolute(goc).unwrap()
}

fn kiem_tra_xong(han_luot: u32, ten: &str) -> (Th, PathBuf) {
    let d = thu_muc(ten);
    let goc = tao_goc_kiem_tra(&d);
    let mut t = dung(NguonGia::moi(), han_luot);
    t.man.borrow_mut().kt.thu_hoi = false;
    // Danh sách Ký bỏ thư mục *_DaKySo (2 file); tab Kiểm tra vẫn kiểm cả thư mục đó (3 file)
    t.mo(&goc, 2);
    t.man.borrow_mut().tab = Tab::KiemTra;
    t.cho(|m| m.kt.da_kiem);
    t.h.run_steps(3);
    (t, d)
}

#[test]
fn kiem_tra_thu_muc_di_vao_ca_thu_muc_ket_qua_va_khong_tinh_luot() {
    let (t, d) = kiem_tra_xong(10, "kt_luot");
    let m = t.man.borrow();
    assert_eq!(m.kt.ds.len(), 3, "kiểm cả file trong thư mục *_DaKySo");
    assert_eq!(m.kt.dem(NhomKq::KhongHopLe), 2, "chữ ký của khoá thử và file bị sửa");
    assert_eq!(m.kt.dem(NhomKq::KhongCoChuKy), 1);
    drop(m);
    assert_eq!(t.kho_gia.da_dung(), 0, "kiểm tra không tính lượt");
    t.h.get_by_label_contains("Không hợp lệ 2");
    t.h.get_by_label_contains("Không có chữ ký 1");
    t.h.get_by_label_contains("Kiểm tra không tính lượt");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn het_luot_van_kiem_tra_duoc() {
    let (t, d) = kiem_tra_xong(0, "kt_het_luot");
    assert_eq!(t.man.borrow().kt.ds.len(), 3);
    assert_eq!(t.kho_gia.da_dung(), 0);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn file_sua_mot_byte_bao_khong_hop_le_file_khong_chu_ky_bao_khong_co_chu_ky() {
    let (mut t, d) = kiem_tra_xong(10, "kt_chi_tiet");
    // Danh sách theo tên tương đối: a_da_ky, c_khong_ky, Phong_DaKySo/b_bi_sua
    t.h.get_by_role_and_label(Role::Button, "Phong_DaKySo/b_bi_sua.pdf").click();
    t.h.run_steps(3);
    t.h.get_by_label_contains("Chữ ký 1/1");
    let g = {
        let m = t.man.borrow();
        let i = m.kt.ds.iter().position(|x| x.ten.ends_with("b_bi_sua.pdf")).unwrap();
        crate::chuc_nang::ky_so::core::bao_cao::nhom_file(m.kt.ds[i].kq.as_ref().unwrap())
    };
    assert_eq!(g, NhomKq::KhongHopLe);
    t.h.get_by_role_and_label(Role::Button, "c_khong_ky.pdf").click();
    t.h.run_steps(3);
    t.h.get_by_label_contains("Văn bản này chưa có chữ ký số nào.");
    // Lọc theo nhóm: chỉ còn file không có chữ ký trong danh sách
    t.h.get_by_role_and_label(Role::Button, "Không có chữ ký 1").click();
    t.h.run_steps(3);
    assert!(t.h.query_by_role_and_label(Role::Button, "a_da_ky.pdf").is_none());
    t.h.get_by_role_and_label(Role::Button, "c_khong_ky.pdf");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn gan_day_ghi_ket_qua_kiem_tra_khi_chua_ky_file_nao() {
    let (t, d) = kiem_tra_xong(10, "kt_gan_day");
    let m = t.man.borrow().muc_gan_day().unwrap();
    assert_eq!(m.tinh.chu, "Kiểm tra: 0 hợp lệ · 2 không hợp lệ");
    assert_eq!(m.tinh.tong, 0, "kiểm tra không có thanh tiến độ");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn xuat_bao_cao_ra_pdf_mo_duoc_chi_co_duong_dan_tuong_doi() {
    let (mut t, d) = kiem_tra_xong(10, "kt_bao_cao");
    t.man.borrow_mut().kt.mo_sau_khi_luu = false;
    let dich = d.join("bao_cao.pdf");
    let ctx = t.h.ctx.clone();
    t.man.borrow_mut().xuat_bao_cao_vao(dich.clone(), &ctx);
    let han = Instant::now() + Duration::from_secs(20);
    while !dich.exists() {
        t.h.run_steps(2);
        std::thread::sleep(Duration::from_millis(20));
        assert!(Instant::now() < han, "báo cáo không được ghi");
    }
    t.h.run_steps(3);
    let bytes = std::fs::read(&dich).unwrap();
    let tl = mupdf::Document::from_bytes(&bytes, "application/pdf").unwrap();
    let mut chu = String::new();
    for i in 0..tl.page_count().unwrap() {
        chu.push_str(&tl.load_page(i).unwrap().to_text_page(mupdf::TextPageFlags::empty()).unwrap().to_text().unwrap());
    }
    for can in ["Phong_DaKySo/b_bi_sua.pdf", "c_khong_ky.pdf", "Goc"] {
        assert!(chu.contains(can), "thiếu {can}");
    }
    assert!(!chu.contains(d.to_string_lossy().as_ref()), "báo cáo không được chứa đường dẫn tuyệt đối");
    assert!(!dich.with_extension("pdf.tmp").exists());
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn kiem_tra_lai_va_nut_xuat_bao_cao_theo_trang_thai() {
    let (mut t, d) = kiem_tra_xong(10, "kt_nut");
    assert!(!t.h.get_by_role_and_label(Role::Button, "Xuất báo cáo PDF…").accesskit_node().is_disabled(), "kiểm xong thì xuất được");
    t.h.get_by_role_and_label(Role::Button, "Kiểm tra lại").click();
    t.cho(|m| m.kt.da_kiem && !m.kt.dang_chay());
    assert_eq!(t.man.borrow().kt.ds.len(), 3);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn liet_ke_kiem_tra_de_quy_nhan_file_pdf_le_va_bao_loi_thu_muc_khong_co() {
    let d = thu_muc("kt_liet_ke");
    let goc = tao_goc_kiem_tra(&d);
    let ds = super::kiem_tra::liet_ke(&goc).unwrap();
    assert_eq!(ds.iter().map(|(t, _)| t.as_str()).collect::<Vec<_>>(), ["a_da_ky.pdf", "c_khong_ky.pdf", "Phong_DaKySo/b_bi_sua.pdf"]);
    let le = super::kiem_tra::liet_ke(&goc.join("a_da_ky.pdf")).unwrap();
    assert_eq!(le.len(), 1);
    assert!(super::kiem_tra::liet_ke(&goc.join("khong_co")).is_err());
    std::fs::write(goc.join("x.txt"), b"x").unwrap();
    assert!(super::kiem_tra::liet_ke(&goc.join("x.txt")).is_err());
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn sao_khung_vao_moi_trang_them_khung_o_trang_chua_co_va_khong_nhan_doi() {
    let (t, d) = dung_vi_tri("vt_sao");
    assert_eq!(khung_cua(&t).len(), 1);
    {
        let mut m = t.man.borrow_mut();
        let f = m.ds[0].f.duong_dan.clone();
        let cfg = t.cfg.borrow();
        m.vt.sao_moi_trang(&cfg, &f, 0);
        m.vt.sao_moi_trang(&cfg, &f, 0);
    }
    let k = khung_cua(&t);
    assert_eq!(k.len(), 3, "mỗi trang đúng một khung, gọi lại không thêm");
    let mut trang: Vec<u32> = k.iter().map(|p| p.page).collect();
    trang.sort_unstable();
    assert_eq!(trang, vec![1, 2, 3]);
    let _ = std::fs::remove_dir_all(&d);
}
