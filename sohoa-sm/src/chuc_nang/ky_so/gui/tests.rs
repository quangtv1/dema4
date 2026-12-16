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
        title: "Chủ tịch".into(),
        organization: "UBND xã Tân Lập".into(),
        email: String::new(),
        subject: format!("CN={cn}, T=Chủ tịch, O=UBND xã Tân Lập, L=Quảng Trị, C=VN"),
        issuer: "CN=CA Nhà nước G2, O=Ban Cơ yếu Chính phủ, C=VN".into(),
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
    // Các test cũ viết theo: dấu ở trang cuối, một mẫu cho tất cả, không nhớ PIN; mặc định mới có test riêng
    CauHinhKySo { hien_thi: SignatureMode::Hidden, tsa: String::new(), song_song: 2, nho_pin: false, dau_trang: crate::chuc_nang::ky_so::core::cau_hinh::TrangMacDinh::Cuoi, dau_rieng: false, ..CauHinhKySo::default() }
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
        // Các test ký số không bàn tới việc đặt dấu: thêm sẵn dấu mặc định cho mọi file
        self.man.borrow_mut().them_dau_moi_file();
        self.h.run_steps(2);
    }

    /// Mở popup "Sửa dấu và kết nối" (chứng thư, thông tin hiển thị, mã PIN).
    fn mo_hop_dau(&mut self) {
        self.h.get_by_role_and_label(Role::Button, "Sửa dấu và kết nối…").click();
        self.h.run_steps(4);
        assert!(self.man.borrow().hop_dau);
    }

    /// Đóng popup bằng nút "Đóng" (giữ thiết kế; chỉ bấm được khi thiết kế đã nằm trong một mẫu).
    fn dong_hop_dau(&mut self) {
        self.h.get_by_role_and_label(Role::Button, "Đóng").click();
        self.h.run_steps(4);
        assert!(!self.man.borrow().hop_dau);
    }

    fn ky(&mut self) {
        let n = self.man.borrow().so_se_ky();
        self.h.get_by_role_and_label(Role::Button, &format!("Ký số ({n})")).click();
        self.h.run_steps(3);
    }

    fn go_pin(&mut self, pin: &str) {
        // Chưa kết nối: bấm Ký số mở popup "Sửa dấu và kết nối" có ô mã PIN (hộp PIN riêng chỉ còn khi ký tiếp)
        self.cho(|m| m.chay.hop_pin_dang_mo() || m.hop_dau);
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
    t.h.get_by_role_and_label(egui::accesskit::Role::Label, "Gần đây");
    t.h.get_by_role_and_label(Role::Button, "Mở thư mục");
    t.h.get_by_role_and_label(Role::Button, "Mở file PDF");
    t.h.get_by_role_and_label(egui::accesskit::Role::Label, "Hướng dẫn");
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
    assert!(t.h.query_by_label("Phong1").is_none(), "danh sách chỉ hiện tên file, không có dòng thư mục");
    assert_eq!(t.man.borrow().dong_hien().len(), 3);
    // Chứng thư (trong popup): dùng được chọn sẵn, hết hạn mờ kèm lý do và không chọn được
    t.h.get_by_role_and_label(Role::Button, "Ký số (3)");
    t.mo_hop_dau();
    t.h.get_by_role_and_label(Role::RadioButton, "NGUYỄN VĂN AN");
    // Chứng thư không dùng được gom vào mục "Chứng thư khác", mặc định thu gọn
    assert!(t.h.query_by_role_and_label(Role::RadioButton, "TRẦN THỊ BÌNH").is_none());
    t.h.get_by_role_and_label(Role::Link, "Chứng thư khác (1)").click();
    t.h.run_steps(3);
    t.h.get_by_label("Hết hạn 02/01/2026 — không dùng được để ký.");
    assert_eq!(t.man.borrow().chung_thu.chon.as_deref(), Some(t.nguon.thumbprint().as_str()), "chứng thư ký được đầu tiên được chọn sẵn");
    t.h.get_by_role_and_label(Role::RadioButton, "TRẦN THỊ BÌNH").click();
    t.h.run_steps(3);
    assert_eq!(t.man.borrow().chung_thu.chon.as_deref(), Some(t.nguon.thumbprint().as_str()), "bấm chứng thư hết hạn không đổi lựa chọn");
    t.dong_hop_dau();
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
    t.mo_hop_dau();
    t.h.get_by_role_and_label(Role::Button, "Làm mới chứng thư").click();
    t.cho(|m| !m.chung_thu.dang_tai() && m.chung_thu.quet.is_some());
    t.h.run_steps(2);
    t.cho(|_| true);
    assert!(t.nguon.so_lan_liet_ke.load(Ordering::SeqCst) > truoc);
    let _ = std::fs::remove_dir_all(&d);
}

// ---- hộp PIN ----

#[test]
fn popup_ket_noi_esc_huy_khong_chay_lo_va_khong_lo_pin() {
    let d = thu_muc("pin_esc");
    let goc = tao_goc(&d, 2);
    let mut t = dung(NguonGia::moi(), 10);
    t.mo(&goc, 2);
    t.ky();
    // Chưa kết nối: mở hộp nhập mã PIN (nút chính ghi rõ số file sẽ ký), không mở popup thiết kế dấu
    t.cho(|m| m.chay.hop_pin_dang_mo());
    t.h.run_steps(3);
    assert!(!t.man.borrow().hop_dau);
    t.h.get_by_role_and_label(Role::PasswordInput, "Mã PIN");
    t.h.get_by_role_and_label(Role::Button, "Ký 2 file");
    t.h.key_press(egui::Key::Escape);
    t.cho(|m| !m.hop_dau && !m.chay.hop_pin_dang_mo() && !m.dang_chay());
    t.h.run_steps(3);
    assert_eq!(t.so_ds(Loai::Xong), 0);
    assert_eq!(t.nguon.so_lan_mo.load(Ordering::SeqCst), 0, "huỷ ở hộp PIN thì không mở khoá");
    assert!(walk(&goc).iter().all(|p| !p.to_string_lossy().contains("_signed")), "huỷ thì không ra file nào");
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
    // "Nhớ mã PIN" bật ở trang Cấu hình › Ký số
    t.cfg.borrow_mut().nho_pin = true;
    t.ky();
    t.go_pin("999999");
    // PIN sai: hộp PIN mở lại kèm lý do, PIN không được lưu, không tốn lượt
    t.cho(|m| m.chay.hop_pin_dang_mo());
    t.h.run_steps(3);
    assert!(!t.man.borrow().da_ket_noi());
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
fn pin_da_luu_thi_ky_luon_khong_hoi() {
    let d = thu_muc("pin_luu");
    let goc = tao_goc(&d, 2);
    let mut t = dung(NguonGia::moi(), 10);
    t.kho_pin.luu(&t.nguon.thumbprint(), PIN_DUNG).unwrap();
    t.mo(&goc, 2);
    t.ky();
    t.cho(|m| m.chay.da_ket_thuc());
    assert!(!t.man.borrow().chay.hop_pin_dang_mo());
    assert_eq!(t.so_ds(Loai::Xong), 2, "{} — có PIN đã lưu thì ký luôn, không hỏi", t.man.borrow().chay.chi_tiet());
    assert!(!t.man.borrow().hop_dau, "có PIN đã lưu thì không mở popup kết nối");
    let _ = std::fs::remove_dir_all(&d);
}

// ---- chạy lô ----

#[test]
fn chay_lo_3_file_ra_canh_file_goc_goc_khong_doi_va_tinh_mot_luot() {
    let d = thu_muc("lo3");
    let goc = tao_goc(&d, 3);
    let truoc: Vec<String> = ["f0.pdf", "Phong2/f1.pdf", "Phong1/f2.pdf"].iter().map(|r| sha(&goc.join(r))).collect();
    let mut t = dung(NguonGia::moi(), 10);
    t.mo(&goc, 3);
    t.ky();
    t.go_pin(PIN_DUNG);
    t.cho(|m| m.chay.da_ket_thuc());
    // Hộp kết quả gọn: dòng trạng thái, dòng chính "N file đã ký", ba con số; lượt license được kiểm ở dưới
    t.h.get_by_label("KÝ SỐ XONG");
    t.h.get_by_label("3 file đã ký");
    assert_eq!(t.so_ds(Loai::Xong), 3, "{}", t.man.borrow().chay.chi_tiet());
    assert!(!t.man.borrow().dang_chay(), "kết thúc thì không còn khoá menu");
    // Mặc định ghi cạnh file gốc, tên thêm _signed
    let ra = goc.clone();
    for r in ["f0_signed.pdf", "Phong2/f1_signed.pdf", "Phong1/f2_signed.pdf"] {
        assert!(ra.join(r).is_file(), "thiếu {r}");
    }
    let sau: Vec<String> = ["f0.pdf", "Phong2/f1.pdf", "Phong1/f2.pdf"].iter().map(|r| sha(&goc.join(r))).collect();
    assert_eq!(truoc, sau, "file gốc không đổi");
    assert_eq!(t.man.borrow().thu_muc_ket_qua(), Some(ra));
    let kho = t.kho_gia.clone();
    t.cho(|_| kho.da_dung() == 1);
    t.h.get_by_role_and_label(Role::Button, "Đóng").click();
    t.h.run_steps(3);
    assert!(t.h.query_by_label("KÝ SỐ XONG").is_none());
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
    let da = t.man.borrow().chay.da_ky_duoc();
    t.h.get_by_label("ĐÃ DỪNG KÝ");
    t.h.get_by_label(&format!("{da} file đã ký · {} chưa ký", 8 - da));
    assert_eq!(t.so_ds(Loai::Loi), 0, "file chưa ký vì dừng không tính là lỗi");
    // Không còn file tạm trong thư mục ra
    let mut tam = 0;
    for e in walk(&goc) {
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
    t.h.get_by_label("MẤT KẾT NỐI TOKEN");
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
    t.h.get_by_label("KÝ SỐ XONG");
    t.h.get_by_label("6 file đã ký");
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
fn ghi_de_hoi_mot_lan_roi_thay_file_goc_bang_ban_da_ky() {
    let d = thu_muc("ghi_de_gui");
    let goc = tao_goc(&d, 2);
    let truoc: Vec<Vec<u8>> = ["f0.pdf", "Phong2/f1.pdf"].iter().map(|r| std::fs::read(goc.join(r)).unwrap()).collect();
    let mut t = dung(NguonGia::moi(), 10);
    t.cfg.borrow_mut().ra = OutputMode::Overwrite;
    t.mo(&goc, 2);
    // Huỷ ở hộp hỏi: không ký, file gốc nguyên vẹn
    t.ky();
    t.h.get_by_label("Ghi đè file gốc?");
    t.h.get_by_role_and_label(Role::Button, "Huỷ").click();
    t.h.run_steps(3);
    assert!(!t.man.borrow().hoi_ghi_de && !t.man.borrow().chay.hop_pin_dang_mo());
    assert_eq!(std::fs::read(goc.join("f0.pdf")).unwrap(), truoc[0]);
    // Đồng ý: ký và thay file gốc
    t.ky();
    t.h.get_by_role_and_label(Role::Button, "Ghi đè và ký").click();
    t.h.run_steps(3);
    t.go_pin(PIN_DUNG);
    t.cho(|m| m.chay.da_ket_thuc());
    assert_eq!(t.so_ds(Loai::Xong), 2, "{}", t.man.borrow().chay.chi_tiet());
    for (r, cu) in ["f0.pdf", "Phong2/f1.pdf"].iter().zip(&truoc) {
        let moi = std::fs::read(goc.join(r)).unwrap();
        assert!(moi.len() > cu.len() && moi.starts_with(cu), "{r}: file gốc được thay bằng bản nối thêm chữ ký");
    }
    assert_eq!(walk(&goc).len(), 2, "không có file nào khác ngoài hai file gốc");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn trung_ten_hoi_giu_ca_hai_hoac_ghi_de() {
    let d = thu_muc("trung");
    let goc = tao_goc(&d, 2);
    let mut t = dung(NguonGia::moi(), 10);
    t.mo(&goc, 2);
    // Bản ký cũ xuất hiện cạnh file gốc sau khi đã liệt kê thư mục
    std::fs::write(goc.join("f0_signed.pdf"), b"cu").unwrap();
    t.ky();
    t.h.get_by_label("File kết quả đã có");
    t.h.get_by_role_and_label(Role::Button, "Giữ cả hai").click();
    t.h.run_steps(3);
    t.go_pin(PIN_DUNG);
    t.cho(|m| m.chay.da_ket_thuc());
    assert_eq!(std::fs::read(goc.join("f0_signed.pdf")).unwrap(), b"cu", "giữ cả hai: không đụng bản cũ");
    assert!(goc.join("f0_signed (1).pdf").is_file());
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn het_luot_hien_popup_lien_he_khong_hoi_pin() {
    let d = thu_muc("het_luot");
    let goc = tao_goc(&d, 2);
    let mut t = dung(NguonGia::moi(), 0);
    t.mo(&goc, 2);
    t.ky();
    t.h.get_by_label(crate::giao_dien::hop_license::HUONG_DAN);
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
    assert!(t.man.borrow().co_hop(), "hộp PIN đang mở: không nhận kéo thả");
    t.go_pin(PIN_DUNG);
    t.cho(|m| m.da_ket_noi());
    assert!(!t.man.borrow().hop_dau, "nhập PIN xong thì ký luôn, không mở popup thiết kế dấu");
    t.cho(|m| m.chay.da_ket_thuc());
    assert!(!t.man.borrow().dang_chay());
    // Lô thứ hai: đã kết nối nên ký luôn, không mở khoá lại
    t.h.get_by_role_and_label(Role::Button, "Đóng").click();
    t.h.run_steps(3);
    let truoc = t.nguon.so_lan_mo.load(Ordering::SeqCst);
    // Danh sách được liệt kê lại ở luồng nền sau khi ký (thêm hai bản _signed, không tick sẵn): chờ xong rồi mới chọn
    // lại hai file gốc, để kết quả không phụ thuộc lúc danh sách nạp xong
    t.cho(|m| !m.dang_lam_moi() && !m.chay.can_ve_lai());
    for m in &mut t.man.borrow_mut().ds {
        let la_ban_ky = m.f.duong_dan.to_string_lossy().contains("_signed");
        m.tt = super::TrangThaiFile::Chua;
        m.chon = !la_ban_ky;
    }
    t.h.run_steps(2);
    t.ky();
    // Bản _signed của lô đầu đã có: trả lời hộp trùng tên rồi lô chạy
    t.h.get_by_label("File kết quả đã có");
    t.h.get_by_role_and_label(Role::Button, "Ghi đè").click();
    t.h.run_steps(3);
    t.cho(|m| m.chay.da_ket_thuc());
    assert_eq!(t.so_ds(Loai::Xong), 2, "{}", t.man.borrow().chay.chi_tiet());
    assert!(!t.man.borrow().hop_dau && !t.man.borrow().chay.hop_pin_dang_mo());
    assert_eq!(t.nguon.so_lan_mo.load(Ordering::SeqCst), truoc, "dùng lại khoá đang kết nối");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn doi_sang_tab_kiem_tra_hien_man_kiem_tra_khong_tinh_luot() {
    let d = thu_muc("tab");
    let goc = tao_goc(&d, 1);
    let mut t = dung(NguonGia::moi(), 10);
    t.mo(&goc, 1);
    t.h.get_by_role_and_label(Role::Tab, "Ký số");
    t.h.get_by_role_and_label(Role::Tab, "Kiểm tra").click();
    t.h.run_steps(3);
    assert_eq!(t.man.borrow().tab, Tab::KiemTra);
    t.man.borrow_mut().kt.thu_hoi = false;
    // Thanh đáy của tab Kiểm tra (đang kiểm thì có nút Dừng, xong thì Kiểm tra lại; ô thu hồi luôn có)
    t.h.get_by_role_and_label(Role::CheckBox, "Kiểm tra thu hồi (cần mạng)");
    let _ = std::fs::remove_dir_all(&d);
}

// ---- máy không thấy chứng thư nào ----

#[cfg(not(windows))]
#[test]
fn khong_co_token_van_hien_man_ky_so_binh_thuong_va_nut_ky_tat() {
    let d = thu_muc("chi_kt");
    let goc = tao_goc(&d, 1);
    let mut n = NguonGia::moi();
    n.certs.clear();
    n.chan_doan = vec!["bit4id: không nạp được thư viện (bản Intel, máy này là Apple Silicon).".into()];
    let mut t = dung(n, 10);
    t.mo(&goc, 1);
    assert_eq!(t.man.borrow().tab, Tab::Ky);
    t.h.get_by_role_and_label(Role::Tab, "Ký số");
    t.h.get_by_role_and_label(Role::Tab, "Kiểm tra");
    t.h.get_by_label("Dấu và thông tin");
    t.h.get_by_label("Chưa có chứng thư");
    // Trang mở ở luồng nền: chờ có số trang rồi mới tìm vùng xem
    t.cho(|m| m.vt.so_trang() > 0);
    t.h.run_steps(3);
    t.h.get_by_role_and_label(Role::Image, "Trang xem");
    assert!(t.h.get_by_role_and_label(Role::Button, "Ký số (1)").accesskit_node().is_disabled());
    t.mo_hop_dau();
    t.h.get_by_label("Chứng thư số");
    t.h.get_by_label_contains("không nạp được thư viện");
    let _ = std::fs::remove_dir_all(&d);
}

// ---- cấu hình thẻ hiển thị ----

#[test]
fn doi_ly_do_va_nho_pin_ghi_cau_hinh_ra_ngoai() {
    let d = thu_muc("cfg");
    let goc = tao_goc(&d, 1);
    let mut t = dung(NguonGia::moi(), 10);
    t.mo(&goc, 1);
    t.mo_hop_dau();
    // Ô lý do chỉ nhập được khi đã tick dòng "Lý do" trong dấu
    assert!(t.h.get_by_role_and_label(Role::TextInput, "Lý do").accesskit_node().is_disabled());
    t.h.get_by_role_and_label(Role::CheckBox, "Lý do").click();
    t.h.run_steps(3);
    assert!(t.cfg.borrow().dong.ly_do);
    t.h.get_by_role_and_label(Role::TextInput, "Lý do").focus();
    t.h.get_by_role_and_label(Role::TextInput, "Lý do").type_text("Phê duyệt");
    t.h.run_steps(3);
    assert_eq!(t.cfg.borrow().ly_do, "Phê duyệt");
    t.h.key_press(egui::Key::Enter);
    t.h.run_steps(3);
    assert!(t.ghi_cfg.get() > 0, "rời ô chữ thì báo app ghi cấu hình");
    let _ = std::fs::remove_dir_all(&d);
}


/// Popup "Sửa dấu và kết nối": đổi cỡ phần chữ bằng tay nắm thì dấu chuyển sang bố cục tự do; bật thêm dòng thông
/// tin; nút × trả mọi thứ về như lúc mở, Cập nhật mẫu rồi "Đóng" thì giữ lại.
#[test]
fn popup_thiet_ke_dau_keo_phan_chu_huy_thi_tra_lai_luu_thi_giu() {
    let d = thu_muc("tk_dau");
    let goc = tao_goc(&d, 1);
    let mut t = dung(NguonGia::moi(), 10);
    t.cfg.borrow_mut().hien_thi = SignatureMode::Text;
    // Cấu hình của app luôn đã qua `lam_sach` (máy chủ dấu thời gian rỗng thành mặc định); popup đóng bằng × cũng làm
    // sạch bản trả lại, nên bản so sánh phải ở dạng đó từ đầu
    t.cfg.borrow_mut().lam_sach();
    t.mo(&goc, 1);
    let truoc = t.cfg.borrow().clone();
    assert!(truoc.dau_o.is_none());
    t.mo_hop_dau();
    for ten in ["Đóng", "Đóng cửa sổ", "Cập nhật", "Lưu mẫu mới…"] {
        t.h.get_by_role_and_label(Role::Button, ten);
    }
    // Kiểu xếp ảnh / chữ nay chọn qua khung "Mẫu", không còn ba nút Ngang / Dọc / Chồng
    assert!(t.h.get_all_by_label("Mẫu").next().is_some());
    for cu in ["Ngang", "Dọc", "Chồng"] {
        assert!(t.h.query_by_role_and_label(Role::Button, cu).is_none(), "{cu}");
    }
    t.h.get_by_label("Ảnh trong dấu");
    t.h.get_by_role_and_label(Role::Button, "Phần chữ").click();
    t.h.run_steps(3);
    assert_eq!(t.man.borrow().tk.chon, Some(crate::chuc_nang::ky_so::gui::thiet_ke_dau::Phan::Chu));
    let o = t.h.get_by_role_and_label(Role::Button, "Tay nắm phần -1 0").rect();
    keo(&mut t, o.center(), o.center() + egui::vec2(80.0, 0.0));
    let chu = t.cfg.borrow().dau_o.expect("kéo tay nắm thì sang bố cục tự do").chu;
    assert!(chu.x > 0.05 && (chu.x + chu.w - 1.0).abs() < 1e-6 && chu.h == 1.0, "cạnh trái vào trong, cạnh phải đứng yên: {chu:?}");
    t.h.get_by_role_and_label(Role::CheckBox, "Chức vụ").click();
    t.h.run_steps(3);
    assert!(!t.cfg.borrow().dong.chuc_vu, "Chức vụ mặc định bật, bấm thì tắt");
    // Thiết kế đã khác mẫu đang chọn: "Đóng" tắt cho tới khi Cập nhật mẫu; nút × đóng và bỏ thay đổi
    assert!(t.h.get_by_role_and_label(Role::Button, "Đóng").accesskit_node().is_disabled());
    t.h.get_by_role_and_label(Role::Button, "Đóng cửa sổ").click();
    t.h.run_steps(4);
    assert!(!t.man.borrow().hop_dau);
    assert_eq!(*t.cfg.borrow(), truoc, "Bấm × trả cấu hình về như lúc mở popup");
    // Lần hai: tắt dòng Cơ quan, Cập nhật mẫu rồi Đóng
    t.mo_hop_dau();
    t.h.get_by_role_and_label(Role::CheckBox, "Cơ quan").click();
    t.h.run_steps(3);
    t.h.get_by_role_and_label(Role::Button, "Cập nhật").click();
    t.h.run_steps(3);
    t.dong_hop_dau();
    assert!(!t.cfg.borrow().dong.co_quan && t.ghi_cfg.get() > 0);
    let _ = std::fs::remove_dir_all(&d);
}

/// Đổi "Cỡ khung" trong popup thì dấu chung trên trang đổi cỡ theo và cấu hình nhớ cỡ mới; "Về mặc định" đưa lại.
#[test]
fn popup_thiet_ke_dau_co_khung_ap_cho_dau_tren_trang() {
    let d = thu_muc("tk_co");
    let goc = tao_goc(&d, 1);
    let mut t = dung(NguonGia::moi(), 10);
    t.mo(&goc, 1);
    t.mo_hop_dau();
    // Ô số là ô gõ có nút tăng / giảm hiện khi ô có tiêu điểm (không còn kéo chuột để đổi giá trị)
    t.h.get_by_role_and_label(Role::SpinButton, "Khung rộng (mm)").focus();
    t.h.run_steps(3);
    t.h.get_by_role_and_label(Role::Button, "Khung rộng (mm): tăng").click();
    t.h.run_steps(3);
    let rong = t.man.borrow().vt.bo.chung.co_mm.0;
    assert!(rong > 86.5, "bấm nút tăng ở ô rộng thì khung rộng ra: {rong}");
    assert_eq!(t.cfg.borrow().dau_co_mm.0, rong);
    t.h.get_by_role_and_label(Role::Link, "Về mặc định").click();
    t.h.run_steps(3);
    assert_eq!(t.man.borrow().vt.bo.chung.co_mm, crate::chuc_nang::ky_so::core::cau_hinh::DAU_CO_MAC_DINH_MM);
    t.dong_hop_dau();
    let _ = std::fs::remove_dir_all(&d);
}

// ---- trang xem và dấu ký ----

use super::vi_tri::tests::{pdf_thu, TrangThu};
use super::vi_tri::{ApDung, ViTriDau};
use crate::chuc_nang::ky_so::core::cau_hinh::OutputMode;
use crate::chuc_nang::ky_so::core::pdf::hinh_hoc::Anchor;

/// Thư mục `Goc` có một PDF 3 trang.
fn tao_goc_3_trang(d: &Path) -> PathBuf {
    let goc = d.join("Goc");
    std::fs::create_dir_all(&goc).unwrap();
    std::fs::write(goc.join("ba_trang.pdf"), pdf_thu(&[TrangThu::a4(), TrangThu::a4(), TrangThu::a4()])).unwrap();
    std::path::absolute(goc).unwrap()
}

/// Mở thư mục có một file 3 trang, chưa thêm dấu.
fn dung_vi_tri(ten: &str) -> (Th, PathBuf) {
    let d = thu_muc(ten);
    let goc = tao_goc_3_trang(&d);
    let mut t = dung(NguonGia::moi(), 10);
    t.cfg.borrow_mut().hien_thi = SignatureMode::Text;
    assert!(t.man.borrow_mut().mo_duong_dan(goc));
    t.cho(|m| m.ds.len() == 1 && m.chung_thu.quet.is_some() && m.vt.so_trang() == 3);
    t.h.run_steps(3);
    assert_eq!(t.man.borrow().vt.trang_dang_xem(), 1, "chọn file thì mở ở trang 1");
    // Các test đặt dấu làm việc ở trang ký (trang cuối)
    t.man.borrow_mut().vt.den_trang(3);
    t.h.run_steps(12);
    (t, d)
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

/// Dấu đặt trùng chỗ một chữ ký đã có (cùng trang) thì dòng file có ⚠; dời dấu sang góc khác thì hết.
#[test]
fn dau_de_len_chu_ky_cu_thi_dong_file_co_canh_bao() {
    use crate::chuc_nang::ky_so::core::pdf::hinh_hoc::Placement;
    let (mut t, d) = dung_vi_tri("vt_de");
    {
        let mut m = t.man.borrow_mut();
        m.them_dau_moi_file();
        // Chữ ký cũ ở góc dưới phải trang 3, đúng chỗ dấu mặc định (góc dưới phải, cách mép 14 mm)
        m.ds[0].chu_ky = vec![super::ChuKyCu { ten: "Người ký cũ".into(), thoi_gian: String::new(), nhom: NhomKq::HopLe, ket_luan: "Hợp lệ", trang: Some(3), khung: Some(Placement { page: 3, x_ratio: 0.6, y_ratio: 0.88, width_ratio: 0.2, height_ratio: 0.05 }), kich_trang: Some((595.0, 842.0)), don_vi: "UBND xã Tân Lập".into(), noi_cap: "CA thử".into(), nguon_gio: "Giờ tự khai".into(), toan_ven: true }];
    }
    t.h.run_steps(3);
    assert_eq!(t.man.borrow().dau_de_chu_ky(&t.man.borrow().ds[0]), Some(3));
    t.h.get_by_role_and_label(Role::Image, "Dấu đè lên chữ ký đã có ở trang 3");
    t.man.borrow_mut().vt.bo.dat_goc(Anchor::Tl);
    t.h.run_steps(3);
    assert_eq!(t.man.borrow().dau_de_chu_ky(&t.man.borrow().ds[0]), None);
    assert!(t.h.query_by_label_contains("Dấu đè lên chữ ký").is_none());
    // Chữ ký cũ ở trang khác trang ký thì không tính
    t.man.borrow_mut().vt.bo.dat_goc(Anchor::Br);
    t.man.borrow_mut().ds[0].chu_ky[0].trang = Some(1);
    assert_eq!(t.man.borrow().dau_de_chu_ky(&t.man.borrow().ds[0]), None);
    let _ = std::fs::remove_dir_all(&d);
}

/// Chữ ký đã có: bấm dòng ở cột phải thì mở chi tiết và nhảy tới trang có chữ ký, bấm lần nữa thì thu lại; bấm vùng
/// chữ ký trên trang cũng mở đúng dòng đó.
#[test]
fn chu_ky_da_co_bam_dong_mo_chi_tiet_va_nhay_trang_bam_vung_tren_trang_mo_dong_tuong_ung() {
    use crate::chuc_nang::ky_so::core::pdf::hinh_hoc::Placement;
    let (mut t, d) = dung_vi_tri("vt_ck_cu");
    t.man.borrow_mut().ds[0].chu_ky = vec![super::ChuKyCu { ten: "Người ký cũ".into(), thoi_gian: "12/11/2026 09:14:05".into(), nhom: NhomKq::HopLe, ket_luan: "Hợp lệ", trang: Some(1), khung: Some(Placement { page: 1, x_ratio: 0.5, y_ratio: 0.1, width_ratio: 0.3, height_ratio: 0.08 }), kich_trang: Some((595.0, 842.0)), don_vi: "UBND xã Tân Lập".into(), noi_cap: "CA thử".into(), nguon_gio: "Giờ tự khai".into(), toan_ven: true }];
    t.h.run_steps(3);
    assert_eq!(t.man.borrow().vt.trang_dang_xem(), 3);
    t.h.get_by_role_and_label(Role::Button, "Chữ ký của Người ký cũ").click();
    t.h.run_steps(4);
    assert_eq!(t.man.borrow().mo_chu_ky, Some((0, 0)));
    assert_eq!(t.man.borrow().vt.trang_dang_xem(), 1, "nhảy tới trang có chữ ký");
    t.h.get_by_label("UBND xã Tân Lập");
    t.h.get_by_label("Không đổi kể từ khi ký");
    t.h.get_by_role_and_label(Role::Button, "Chữ ký của Người ký cũ").click();
    t.h.run_steps(3);
    assert_eq!(t.man.borrow().mo_chu_ky, None, "bấm lần nữa thì thu lại");
    // Chọn lại ở danh sách: vùng chữ ký trên trang được chọn theo; bấm chỗ trống của trang thì bỏ chọn
    t.h.get_by_role_and_label(Role::Button, "Chữ ký của Người ký cũ").click();
    t.h.run_steps(6);
    assert_eq!(t.man.borrow().mo_chu_ky, Some((0, 0)));
    t.h.get_by_role_and_label(Role::Button, "Chữ ký đã có của Người ký cũ");
    t.h.get_by_role_and_label(Role::Image, "Trang xem").click();
    t.h.run_steps(3);
    assert_eq!(t.man.borrow().mo_chu_ky, None, "bấm chỗ trống của trang thì bỏ chọn");
    assert!(t.h.query_by_label("UBND xã Tân Lập").is_none());
    // Bấm vùng chữ ký trên trang 1
    t.h.get_by_role_and_label(Role::Button, "Chữ ký đã có của Người ký cũ").click();
    t.h.run_steps(3);
    assert_eq!(t.man.borrow().mo_chu_ky, Some((0, 0)));
    let _ = std::fs::remove_dir_all(&d);
}

/// Mặc định của app: Trang ký Tự chọn, Vị trí Tự do, Riêng từng file. Phím: ở vùng xem / trang thu nhỏ thì đổi trang,
/// thêm Ctrl (hoặc khi đang ở danh sách file) thì đổi file.
#[test]
fn mac_dinh_tu_chon_rieng_tung_file_va_phim_doi_trang_doi_file() {
    use super::vi_tri::{TrangKy, VungFocus};
    let d = thu_muc("vt_phim");
    let goc = d.join("Goc");
    std::fs::create_dir_all(&goc).unwrap();
    for ten in ["a.pdf", "b.pdf"] {
        std::fs::write(goc.join(ten), pdf_thu(&[TrangThu::a4(), TrangThu::a4(), TrangThu::a4()])).unwrap();
    }
    let mut t = dung(NguonGia::moi(), 10);
    *t.cfg.borrow_mut() = CauHinhKySo { hien_thi: SignatureMode::Text, tsa: String::new(), ..CauHinhKySo::default() };
    assert!(t.man.borrow_mut().mo_duong_dan(std::path::absolute(&goc).unwrap()));
    t.cho(|m| m.ds.len() == 2 && m.vt.so_trang() == 3);
    t.h.run_steps(3);
    {
        let m = t.man.borrow();
        assert_eq!((m.vt.bo.trang_ky, m.vt.bo.vi_tri, m.vt.bo.ap_dung), (TrangKy::TuChon, ViTriDau::TuDo, ApDung::Rieng));
        assert_eq!((m.chay.xem, m.vt.trang_dang_xem()), (Some(0), 1));
    }
    t.man.borrow_mut().vt.focus = VungFocus::Xem;
    t.h.key_press(egui::Key::PageDown);
    t.h.run_steps(3);
    assert_eq!(t.man.borrow().vt.trang_dang_xem(), 2);
    t.h.key_press(egui::Key::End);
    t.h.run_steps(3);
    assert_eq!(t.man.borrow().vt.trang_dang_xem(), 3);
    t.h.key_press(egui::Key::Home);
    t.h.run_steps(3);
    assert_eq!(t.man.borrow().vt.trang_dang_xem(), 1);
    // Ctrl + ↓: sang file sau, mở ở trang 1
    t.h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::ArrowDown);
    t.cho(|m| m.chay.xem == Some(1) && m.vt.so_trang() == 3);
    assert_eq!(t.man.borrow().vt.trang_dang_xem(), 1);
    // Đang ở danh sách file: phím không cần Ctrl cũng đổi file
    t.man.borrow_mut().vt.focus = VungFocus::DanhSach;
    t.h.key_press(egui::Key::ArrowUp);
    t.h.run_steps(3);
    assert_eq!(t.man.borrow().chay.xem, Some(0));
    let _ = std::fs::remove_dir_all(&d);
}

/// Tab Kiểm tra: khoảng cách giữa hai lần ký và giờ kiểu PDF đọc được.
#[test]
fn kiem_tra_khoang_cach_giua_hai_lan_ky_va_gio_pdf() {
    use super::kiem_tra::{cach_nhau, gio_pdf_de_doc};
    assert_eq!(cach_nhau(5 * 3600 + 34 * 60 + 52), "5 giờ 34 phút");
    assert_eq!(cach_nhau(86_400 + 17 * 3600 + 10), "1 ngày 17 giờ");
    assert_eq!(cach_nhau(35 * 60 + 25), "35 phút");
    assert_eq!(cach_nhau(12), "12 giây");
    assert_eq!(cach_nhau(-5), "0 giây", "giờ tự khai lệch ngược không ra số âm");
    assert_eq!(gio_pdf_de_doc("D:20261201174001+07'00'"), "01/12/2026 17:40:01 (+07:00)");
    assert_eq!(gio_pdf_de_doc("D:20261201104001Z"), "01/12/2026 10:40:01 (UTC)");
    assert_eq!(gio_pdf_de_doc("hôm qua"), "hôm qua");
}

/// Cùng một chứng thư do hai nguồn báo chỉ còn một dòng, ưu tiên dòng ký được.
#[test]
fn chung_thu_trung_thumbprint_chi_giu_mot_dong() {
    let mut ds = vec![muc("AN", "T1", false), muc("AN", "T1", true), muc("BINH", "T2", true), muc("AN", "T1", true)];
    super::chon_chung_thu::bo_chung_thu_trung(&mut ds);
    assert_eq!(ds.iter().map(|c| (c.thumbprint.as_str(), c.can_sign)).collect::<Vec<_>>(), [("T1", true), ("T2", true)]);
}

/// Thả ô xem trước dấu vào trang thì trang đó nhận dấu ở chỗ thả; kéo khe cạnh cột trái thì cột rộng ra.
#[test]
fn tha_dau_vao_trang_thi_dat_dau_va_keo_khe_doi_be_rong_cot() {
    let (mut t, d) = dung_vi_tri("vt_tha");
    let file = t.man.borrow().ds[0].f.duong_dan.clone();
    assert!(!t.man.borrow().vt.co_dau(&file));
    let trang = t.h.get_by_role_and_label(Role::Image, "Trang xem").rect();
    t.man.borrow_mut().vt.tha_dau(Some(trang.center()));
    t.h.run_steps(3);
    assert!(t.man.borrow().vt.co_dau(&file), "thả vào trang thì file có dấu");
    // Thả ra ngoài trang: không có gì xảy ra ở các khung hình sau
    t.man.borrow_mut().vt.tha_dau(Some(egui::pos2(2.0, 2.0)));
    t.h.run_steps(3);
    let khe = t.h.get_by_role_and_label(Role::Splitter, "Kéo đổi bề rộng danh sách").rect();
    keo(&mut t, khe.center(), khe.center() + egui::vec2(60.0, 0.0));
    let rong = t.man.borrow().rong_trai.expect("kéo khe thì nhớ bề rộng mới");
    assert!(rong > 330.0, "cột trái rộng ra: {rong}");
    let khe = t.h.get_by_role_and_label(Role::Splitter, "Kéo đổi bề rộng cột phải").rect();
    keo(&mut t, khe.center(), khe.center() + egui::vec2(-50.0, 0.0));
    assert!(t.man.borrow().rong_phai.is_some_and(|r| r > 360.0), "cột phải rộng ra khi kéo mép sang trái");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn file_moi_mo_chua_co_dau_nut_ky_tat_bam_them_roi_bam_trang_thi_dat_dau() {
    let (mut t, d) = dung_vi_tri("vt_them");
    assert_eq!(t.man.borrow().vt.trang_dang_xem(), 3, "mở file thì tới trang ký (trang cuối)");
    assert_eq!(t.man.borrow().thieu_dau(), Some((0, 1)), "file đã tick nhưng chưa có dấu");
    assert!(t.h.query_by_role_and_label(Role::Button, "Dấu ký").is_none());
    t.h.get_by_role_and_label(Role::Button, "Thêm").click();
    t.h.run_steps(2);
    assert!(t.man.borrow().vt.dang_dat, "Tự do: bấm Thêm rồi chờ bấm vào trang");
    t.h.get_by_role_and_label(Role::Image, "Trang xem").click();
    t.h.run_steps(3);
    let m = t.man.borrow();
    let file = m.ds[0].f.duong_dan.clone();
    assert!(m.vt.co_dau(&file) && !m.vt.dang_dat && m.vt.chon);
    drop(m);
    t.h.get_by_role_and_label(Role::Button, "Dấu ký");
    assert!(!t.h.get_by_role_and_label(Role::Button, "Ký số (1)").accesskit_node().is_disabled());
    // Reset xoá dấu, Ctrl+Z trả lại
    t.h.get_by_role_and_label(Role::Button, "Reset").click();
    t.h.run_steps(2);
    assert!(!t.man.borrow().vt.co_dau(&file));
    t.h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
    t.h.run_steps(2);
    assert!(t.man.borrow().vt.co_dau(&file));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn keo_dau_doi_vi_tri_chung_va_tay_nam_doi_co_khong_ra_ngoai_trang() {
    let (mut t, d) = dung_vi_tri("vt_keo");
    t.man.borrow_mut().them_dau_moi_file();
    t.man.borrow_mut().vt.bo.dat_goc(Anchor::Bl);
    t.h.run_steps(3);
    let truoc = t.man.borrow().vt.bo.chung;
    let o = t.h.get_by_role_and_label(Role::Button, "Dấu ký").rect();
    keo(&mut t, o.center(), o.center() + egui::vec2(40.0, -60.0));
    let sau = t.man.borrow().vt.bo.chung;
    assert_eq!(t.man.borrow().vt.bo.vi_tri, ViTriDau::TuDo, "kéo khỏi góc có sẵn thì về Tự do");
    assert!(sau.le_mm.0 > truoc.le_mm.0 + 1.0 && sau.le_mm.1 > truoc.le_mm.1 + 1.0, "dời sang phải và lên trên: {truoc:?} → {sau:?}");
    assert!((sau.co_mm.0 - truoc.co_mm.0).abs() < 0.01, "kéo không đổi cỡ");
    // Tay nắm góc dưới phải: kéo rất xa vẫn nằm trong trang
    let o = t.h.get_by_role_and_label(Role::Button, "Tay nắm 1 1").rect();
    keo(&mut t, o.center(), o.center() + egui::vec2(3000.0, 3000.0));
    let m = t.man.borrow();
    let file = m.ds[0].f.duong_dan.clone();
    let (x, y, w, h) = crate::chuc_nang::ky_so::core::lo::bo_tri_file::hop_neo((595.0, 842.0), &m.vt.bo.neo(&file));
    assert!(w > truoc.co_mm.0 * 72.0 / 25.4 && x + w <= 595.0 + 1e-6 && y + h <= 842.0 + 1e-6, "{:?}", (x, y, w, h));
    drop(m);
    // Delete xoá dấu của file
    t.h.key_press(egui::Key::Delete);
    t.h.run_steps(2);
    assert!(!t.man.borrow().vt.co_dau(&file));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn rieng_tung_file_chi_them_dau_cho_file_dang_xem_va_lo_ky_nhan_dau_neo_theo_file() {
    let d = thu_muc("vt_rieng");
    let goc = tao_goc(&d, 3);
    let mut t = dung(NguonGia::moi(), 10);
    assert!(t.man.borrow_mut().mo_duong_dan(goc));
    t.cho(|m| m.ds.len() == 3 && m.chung_thu.quet.is_some() && m.vt.so_trang() > 0);
    t.cfg.borrow_mut().hien_thi = SignatureMode::Text;
    t.man.borrow_mut().vt.bo.ap_dung = ApDung::Rieng;
    t.man.borrow_mut().vt.bo.dat_goc(Anchor::Tr);
    t.h.run_steps(2);
    t.h.get_by_role_and_label(Role::Button, "Thêm").click();
    t.h.run_steps(3);
    let m = t.man.borrow();
    let files: Vec<PathBuf> = m.ds.iter().map(|x| x.f.duong_dan.clone()).collect();
    let neo = m.vt.neo_cho(&files);
    assert_eq!(neo.len(), 1, "chỉ file đang xem có dấu");
    assert_eq!(neo[&files[0]].goc, Anchor::Tr);
    assert_eq!(m.thieu_dau(), Some((1, 2)), "hai file còn lại chưa có dấu");
    drop(m);
    // Bấm Ký số khi còn file chưa có dấu: không ký, nhảy tới file đó và bật sẵn chế độ đặt dấu
    t.h.get_by_role_and_label(Role::Button, "Ký số (3)").click();
    t.h.run_steps(3);
    let m = t.man.borrow();
    assert_eq!(m.chay.xem, Some(1));
    assert!(m.vt.dang_dat && !m.dang_chay() && !m.hop_dau);
    drop(m);
    t.h.get_by_label_contains("chưa có vùng ký");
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
    t.h.get_by_role_and_label(Role::Button, "Kiểm tra lại");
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
    // Tab Kiểm tra dùng chung danh sách file với tab Ký số: bấm dòng file để xem kết quả của file đó
    t.h.get_by_role_and_label(Role::Button, "Xem a_da_ky.pdf").click();
    t.h.run_steps(3);
    t.h.get_by_label_contains("Chữ ký 1/1");
    let g = {
        let m = t.man.borrow();
        let i = m.kt.ds.iter().position(|x| x.ten.ends_with("b_bi_sua.pdf")).unwrap();
        crate::chuc_nang::ky_so::core::bao_cao::nhom_file(m.kt.ds[i].kq.as_ref().unwrap())
    };
    assert_eq!(g, NhomKq::KhongHopLe);
    t.h.get_by_role_and_label(Role::Button, "Xem c_khong_ky.pdf").click();
    t.h.run_steps(3);
    t.h.get_by_label_contains("Văn bản này chưa có chữ ký số nào.");
    // Bộ lọc chữ ký ở cuối cột trái giữ nguyên như tab Ký số: chỉ còn file không có chữ ký trong danh sách
    t.cho(|m| m.ds.iter().all(|x| x.nhom_ck.is_some()));
    // Khối lọc mặc định thu lại (chỉ còn dòng tiêu đề): bấm tiêu đề để mở các nút lọc
    assert!(t.h.query_by_role_and_label(Role::Button, "Lọc Không có").is_none());
    t.h.get_by_role_and_label(Role::Button, "Lọc chữ ký").click();
    t.h.run_steps(3);
    t.h.get_by_role_and_label(Role::Button, "Lọc Không có").click();
    t.h.run_steps(3);
    assert!(t.h.query_by_role_and_label(Role::Button, "Xem a_da_ky.pdf").is_none());
    t.h.get_by_role_and_label(Role::Button, "Xem c_khong_ky.pdf");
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
    assert!(t.h.query_by_role_and_label(Role::Button, "Xuất báo cáo PDF…").is_none(), "tab Kiểm tra không còn nút xuất báo cáo");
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
fn trang_thai_hop_tien_do_cho_co_dien_chi_hoa_chu_dau() {
    assert_eq!(super::chay_lo::chu_thuong_dau("ĐANG KÝ SỐ"), "Đang ký số");
    assert_eq!(super::chay_lo::chu_thuong_dau("KÝ XONG, CÓ FILE LỖI"), "Ký xong, có file lỗi");
    assert_eq!(super::chay_lo::chu_thuong_dau(""), "");
}
