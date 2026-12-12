//! Kiểm thử giao diện Scan Canon bằng máy quét giả (tiến trình con là chính file test này).

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT, Queryable};

use super::*;
use crate::chuc_nang::scan_canon::core::gia::{self, MayQuetGia};
use crate::chuc_nang::scan_canon::core::bi_mat::{self, KhoBoNho};
use crate::chuc_nang::scan_canon::core::giao_thuc;
use crate::chuc_nang::scan_canon::core::luu_tru::CauHinhLuuTru;
use crate::chung::luu_tru_s3::kho_dang_nhap::ViTriKho;
use crate::chuc_nang::scan_canon::core::s3::may_chu_gia::{KichBan, MayChuGia};
use crate::chuc_nang::scan_canon::core::lo::Nhan;
use crate::chuc_nang::scan_canon::core::may_quet::{CauHinhQuet, KhoGiay, LenhCon, SuKienQuet};

struct Th {
    man: ManScanCanon,
    cfg: CauHinhScanCanon,
    /// Kho đã đăng nhập dùng chung (trong app là `cfg.boc_tach.kho`).
    kho: Vec<KhoDangNhap>,
}

/// Việc của tiến trình con: chạy lại file test này với con giả; chỉ làm gì khi có biến môi trường.
#[test]
#[ignore]
fn con_gia() {
    if std::env::var(gia::BIEN_MOI_TRUONG).is_ok() {
        // Bộ chạy test in "test <tên> ... " không xuống dòng: xuống dòng để sự kiện đầu nằm trên dòng riêng
        println!();
        gia::chay_con().expect("con giả chạy được");
    }
}

fn lenh_con_gia() -> LenhCon {
    let ten = format!("{}::con_gia", module_path!().split_once("::").map_or("", |(_, r)| r));
    LenhCon { chuong_trinh: std::env::current_exe().unwrap(), doi_so: ["--exact", &ten, "--ignored", "--nocapture", "--test-threads=1"].map(String::from).to_vec(), moi_truong: vec![] }
}

/// Máy giả mỗi lần nạp một cấu hình riêng: (số trang, trang nạp chồng, nghỉ giữa trang ms).
pub(crate) struct MayTheoLuot {
    luot: Mutex<Vec<(u32, Option<u32>, u64)>>,
}

impl MayTheoLuot {
    pub(crate) fn moi(luot: Vec<(u32, Option<u32>, u64)>) -> Arc<dyn MayQuet> {
        Arc::new(Self { luot: Mutex::new(luot) })
    }
}

impl MayQuet for MayTheoLuot {
    fn liet_ke(&self) -> Result<Vec<ThietBi>, LoiQuet> {
        Ok(vec![ThietBi { ma: "gia:0".into(), ten: "Máy quét giả".into() }])
    }

    fn lenh_con(&self, tb: &ThietBi, ch: &CauHinhQuet, thu_muc: &Path, so_dau: u32) -> Result<LenhCon, LoiQuet> {
        let mut ds = self.luot.lock().unwrap();
        let (so_trang, nap_chong_o, tre_ms) = if ds.len() > 1 { ds.remove(0) } else { ds[0] };
        MayQuetGia { so_trang, nap_chong_o, tre_ms, lenh: Some(lenh_con_gia()), loi_kiem_tra: None }.lenh_con(tb, ch, thu_muc, so_dau)
    }

    fn doc_dong(&self, dong: &str) -> Option<SuKienQuet> {
        giao_thuc::giai_ma(dong)
    }
}

pub(crate) fn goc_tam(ten: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("dema4_sc_gui_{ten}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn cfg_nho(thu_muc_luu: &Path) -> CauHinhScanCanon {
    // 100 dpi cho ảnh giả nhỏ, chạy nhanh; lưu vào thư mục tạm để kiểm tra nơi lưu đạt
    let mut h = HoSoQuet::mac_dinh();
    h.dpi = 150;
    let luu = CauHinhLuuTru { thu_muc: thu_muc_luu.display().to_string(), ..Default::default() };
    CauHinhScanCanon { ho_so_json: serde_json::to_string(&[h]).unwrap(), luu_tru_json: luu.ghi_json(), ..Default::default() }
}

/// Đặt thư mục lưu của nơi lưu trong cấu hình (nguồn duy nhất của thư mục lưu PDF).
fn dat_thu_muc_luu(h: &mut egui_kittest::Harness<'static, Th>, thu_muc: &Path) {
    let cfg = &mut h.state_mut().cfg;
    let luu = CauHinhLuuTru { thu_muc: thu_muc.display().to_string(), ..CauHinhLuuTru::doc_json(&cfg.luu_tru_json) };
    cfg.luu_tru_json = luu.ghi_json();
}

/// License giả còn lượt, đã hỏi trạm giả (nếu không, lần đầu dùng máy bị chặn chờ mạng).
pub(crate) fn license_con_luot() -> Arc<KiemTra> {
    let kt = KiemTra::gia(Arc::new(crate::chung::tram::KhoGia::moi(1_000_000)));
    kt.mo_app();
    kt.moc().recv().unwrap();
    kt
}

fn dung(may: Option<Arc<dyn MayQuet>>, goc: &Path) -> egui_kittest::Harness<'static, Th> {
    dung_voi(may, goc, license_con_luot())
}

fn dung_voi(may: Option<Arc<dyn MayQuet>>, goc: &Path, license: Arc<KiemTra>) -> egui_kittest::Harness<'static, Th> {
    let ten = if may.is_some() { "máy giả" } else { "" };
    dung_backend(may, ten, goc, license)
}

fn dung_backend(may: Option<Arc<dyn MayQuet>>, ten: &'static str, goc: &Path, license: Arc<KiemTra>) -> egui_kittest::Harness<'static, Th> {
    dung_backend_mau(may, ten, goc, license, crate::chung::cau_hinh::MauGiaoDien::RedHat)
}

/// Như `dung` nhưng ở mẫu giao diện `mau`.
fn dung_mau(may: Option<Arc<dyn MayQuet>>, goc: &Path, mau: crate::chung::cau_hinh::MauGiaoDien) -> egui_kittest::Harness<'static, Th> {
    dung_backend_mau(may, "máy giả", goc, license_con_luot(), mau)
}

fn dung_backend_mau(may: Option<Arc<dyn MayQuet>>, ten: &'static str, goc: &Path, license: Arc<KiemTra>, mau: crate::chung::cau_hinh::MauGiaoDien) -> egui_kittest::Harness<'static, Th> {
    let th = Th { man: ManScanCanon::moi(may, ten, goc.to_path_buf(), license), cfg: cfg_nho(goc), kho: Vec::new() };
    let mut da_cai = false;
    egui_kittest::Harness::builder().with_size(egui::vec2(1600.0, 870.0)).build_ui_state(
        move |ui, th: &mut Th| {
            if !std::mem::replace(&mut da_cai, true) {
                let cd = crate::giao_dien::chu_de::ChuDe::tu_cau_hinh(&crate::chung::cau_hinh::CauHinhGiaoDien { mau, ..Default::default() });
                crate::giao_dien::chu_de::dat(ui.ctx(), cd);
                crate::giao_dien::chu_de::cai_giao_dien(ui.ctx());
            }
            crate::giao_dien::chan_trang::dat_thong_tin(ui.ctx(), crate::giao_dien::chan_trang::ThongTinMay { ten_pc: "PC".into(), mac: "AA".into(), ip: "1.2.3.4".into() });
            crate::giao_dien::lich_su_mo::dat_du_lieu(ui.ctx(), &[], &[]);
            th.man.ve(ui, &mut th.cfg, &mut th.kho);
        },
        th,
    )
}

/// Chạy khung hình tới khi `dk` đúng (tối đa 60 giây).
fn cho(h: &mut egui_kittest::Harness<'static, Th>, dk: impl Fn(&Th) -> bool) {
    // Chỉ là chốt chặn treo (máy chạy cả bộ test cùng build khác có thể rất chậm), không phải ngưỡng hiệu năng
    let het = Instant::now() + Duration::from_secs(180);
    loop {
        h.step();
        if dk(h.state()) {
            h.step();
            return;
        }
        assert!(Instant::now() < het, "hết thời gian chờ");
        std::thread::sleep(Duration::from_millis(15));
    }
}

/// Bấm nút như người dùng: đưa chuột tới nút trước (một khung hình), rồi mới nhấn. egui xác định đích nhấn theo vùng
/// widget của khung hình trước, nên chuột "nhảy" tới nút và nhấn trong cùng một khung hình thì không trúng nút vừa hiện.
fn bam_nut(h: &mut egui_kittest::Harness<'static, Th>, nhan: &str) {
    h.get_by_role_and_label(Role::Button, nhan).hover();
    h.step();
    h.get_by_role_and_label(Role::Button, nhan).click();
}

/// Chờ thấy máy và (nếu có máy) hai lượt tự kiểm máy / nơi lưu đã xong.
fn cho_thay_may(h: &mut egui_kittest::Harness<'static, Th>) {
    cho(h, |t| matches!(t.man.ds_may, DsMay::Loi(_)) || (matches!(t.man.ds_may, DsMay::Co(_)) && t.man.tinh_trang_kiem().0.is_some() && t.man.tinh_trang_kiem().1.is_some()));
}

fn so_o(h: &egui_kittest::Harness<'static, Th>) -> usize {
    h.query_all_by_role(Role::ListItem).count()
}

/// Máy giả báo vùng quét tối đa 219 × 355 mm (như Canon DR-M140).
struct MayKhoNho(Arc<dyn MayQuet>);

impl MayQuet for MayKhoNho {
    fn liet_ke(&self) -> Result<Vec<ThietBi>, LoiQuet> {
        self.0.liet_ke()
    }
    fn lenh_con(&self, tb: &ThietBi, ch: &CauHinhQuet, thu_muc: &Path, so_dau: u32) -> Result<LenhCon, LoiQuet> {
        self.0.lenh_con(tb, ch, thu_muc, so_dau)
    }
    fn kho_toi_da_mm(&self, _: &ThietBi) -> Option<(f32, f32)> {
        Some((219.428, 355.554))
    }
    fn doc_dong(&self, dong: &str) -> Option<SuKienQuet> {
        self.0.doc_dong(dong)
    }
}

#[test]
fn khoi_giay_o_chon_mac_dinh_tu_dong_doi_a4_ghi_cau_hinh_va_a3_bi_khoa_khi_may_nho() {
    let goc = goc_tam("kho_giay");
    let mut h = dung(Some(MayTheoLuot::moi(vec![(3, None, 0)])), &goc);
    cho_thay_may(&mut h);
    h.get_by_role_and_label(Role::ComboBox, "Khổ giấy");
    assert_eq!(h.state().man.ho_so[0].kho_giay, KhoGiay::TuDong, "mặc định tự động phát hiện");
    chon_o(&mut h, "Khổ giấy", "A4 (210 × 297 mm)");
    assert_eq!(h.state().man.ho_so[0].kho_giay, KhoGiay::A4);
    assert_eq!(ho_so_trong_cau_hinh(&h).kho_giay, KhoGiay::A4, "đã ghi vào cấu hình");
    assert!(h.state().man.ho_tro_a3(), "máy chưa báo giới hạn thì coi như đủ");
    let _ = std::fs::remove_dir_all(&goc);

    let goc = goc_tam("kho_giay_nho");
    let may: Arc<dyn MayQuet> = Arc::new(MayKhoNho(MayTheoLuot::moi(vec![(3, None, 0)])));
    let mut h = dung(Some(may), &goc);
    cho_thay_may(&mut h);
    assert!(!h.state().man.ho_tro_a3());
    h.get_by_role_and_label(Role::ComboBox, "Khổ giấy").hover();
    h.step();
    h.get_by_role_and_label(Role::ComboBox, "Khổ giấy").click();
    h.step();
    h.step();
    assert!(h.get_by_label("A3 (297 × 420 mm)").accesskit_node().is_disabled(), "A3 bị khoá vì máy chỉ rộng 219 mm");
    assert!(!h.get_by_label("A4 (210 × 297 mm)").accesskit_node().is_disabled());
    let _ = std::fs::remove_dir_all(&goc);
}

#[test]
fn chat_luong_jpeg_la_o_so_khong_con_thanh_truot() {
    let goc = goc_tam("d1_jpeg");
    let mut h = dung(Some(MayTheoLuot::moi(vec![(3, None, 0)])), &goc);
    cho_thay_may(&mut h);
    h.get_by_label("Chất lượng JPEG");
    h.get_by_role_and_label(Role::SpinButton, "Chất lượng JPEG");
    assert!(h.query_by_role(Role::Slider).is_none(), "không còn thanh trượt ở màn đầu");
    let _ = std::fs::remove_dir_all(&goc);
}

#[test]
fn ghi_chu_macos_khong_con_o_rieng_chi_tiet_nam_trong_chip_may() {
    let goc = goc_tam("d1_ghi_chu_mac");
    let mut h = dung_backend(Some(MayTheoLuot::moi(vec![(3, None, 0)])), "SANE", &goc, license_con_luot());
    cho_thay_may(&mut h);
    assert!(h.query_by_label_contains("đang thử nghiệm").is_none(), "không còn ô ghi chú macOS");
    assert!(h.query_by_role_and_label(Role::Button, "Chi tiết").is_none());
    assert!(h.query_by_label_contains("thử nghiệm").is_none() && h.query_by_label("THỬ NGHIỆM").is_none());
    h.get_by_label_contains("· sẵn sàng");
    let chi_tiet = h.state().man.chi_tiet_may_cho_thu();
    assert!(chi_tiet.contains("SANE") && chi_tiet.contains("brew install sane-backends"), "{chi_tiet}");
    let _ = std::fs::remove_dir_all(&goc);
}

/// Chụp màn đầu bản 2 (thẻ cài đặt, ghi chú macOS thu gọn / mở, danh sách thả): `DEMA4_ANH=<thư mục> cargo test --release chup_man_dau_v2 -- --ignored`.
#[test]
#[ignore = "cần GPU"]
fn chup_man_dau_v2() {
    let Some(anh) = std::env::var_os("DEMA4_ANH") else { return };
    let anh = PathBuf::from(anh);
    std::fs::create_dir_all(&anh).unwrap();
    let luu = |h: &mut egui_kittest::Harness<'static, Th>, ten: &str| {
        for _ in 0..4 {
            h.step();
            std::thread::sleep(Duration::from_millis(30));
        }
        h.render().unwrap().save(anh.join(format!("{ten}.png"))).unwrap();
    };
    let goc = goc_tam("chup_v2");
    let mut h = dung_backend(Some(MayTheoLuot::moi(vec![(3, None, 0)])), "SANE", &goc, license_con_luot());
    cho_thay_may(&mut h);
    luu(&mut h, "v2-thu-gon");
    h.get_by_role_and_label(Role::ComboBox, "Độ phân giải").hover();
    h.step();
    h.get_by_role_and_label(Role::ComboBox, "Độ phân giải").click();
    h.step();
    luu(&mut h, "v2-danh-sach-mo");
    let _ = std::fs::remove_dir_all(&goc);
}

#[test]
fn man_dau_co_may_ho_so_quet_cach_lam_va_thanh_dau() {
    let goc = goc_tam("d1");
    let mut h = dung(Some(MayTheoLuot::moi(vec![(3, None, 0)])), &goc);
    cho_thay_may(&mut h);
    h.get_by_label("Máy scan:");
    h.get_by_label("Tùy chỉnh:");
    h.get_by_label("Lưu vào:");
    h.get_by_role_and_label(egui::accesskit::Role::Label, "Hướng dẫn");
    h.get_by_label_contains("Máy quét giả");
    h.get_by_role_and_label(Role::ComboBox, "Độ phân giải");
    h.get_by_role_and_label(Role::CheckBox, "2 mặt");
    h.get_by_role_and_label(Role::RadioButton, "Màu");
    h.get_by_role_and_label(Role::RadioButton, "Đen trắng");
    h.get_by_role_and_label(Role::ComboBox, "Lưu vào");
    h.get_by_role_and_label(Role::Button, "Quét");
    h.get_by_role_and_label(Role::Button, "Cập nhật");
    h.get_by_role_and_label(Role::Button, "Kiểm tra nơi lưu");
    h.get_by_role_and_label(Role::Link, "Hướng dẫn");
    h.get_by_role_and_label(Role::Link, "Trang chủ");
    h.get_by_label_contains("Đã lưu gần đây");
    assert!(h.query_by_role_and_label(egui::accesskit::Role::Label, "Gần đây").is_none(), "Scan Canon không có hàng Đầu vào");
    assert!(h.query_by_label("Hồ sơ:").is_none() && h.query_by_label("Máy:").is_none(), "không còn thẻ hồ sơ, nhãn cũ đã đổi");
    assert!(h.query_by_role_and_label(Role::Button, "Tìm lại").is_none(), "nút Tìm lại đã đổi thành Cập nhật");
    assert!(h.query_by_label("Xám").is_none() && h.query_by_label_contains("Xám").is_none(), "Xám bị ẩn");
    let _ = std::fs::remove_dir_all(&goc);
}

#[test]
fn man_dau_macos_khong_ho_tro_co_ghi_chu_va_khong_co_nut_quet() {
    let goc = goc_tam("macos");
    let mut h = dung(None, &goc);
    h.run();
    h.get_by_label_contains("chưa hỗ trợ trên macOS");
    assert!(h.query_by_role_and_label(Role::Button, "Quét").is_none());
    assert!(h.query_by_role_and_label(Role::Button, "Cập nhật").is_none());
    assert!(h.query_by_label("Tùy chỉnh:").is_none());
    let _ = std::fs::remove_dir_all(&goc);
}

/// Máy quét không có thiết bị nào.
pub(crate) struct MayTrong;

impl MayQuet for MayTrong {
    fn liet_ke(&self) -> Result<Vec<ThietBi>, LoiQuet> {
        Ok(vec![])
    }
    fn lenh_con(&self, _: &ThietBi, _: &CauHinhQuet, _: &Path, _: u32) -> Result<LenhCon, LoiQuet> {
        Err(LoiQuet::KhongThayMay)
    }
    fn doc_dong(&self, _: &str) -> Option<SuKienQuet> {
        None
    }
}

/// Cổng do test đóng/mở: việc nền chờ cổng mở mới chạy tiếp, nên test giữ được trạng thái "đang tìm / đang kiểm" bao lâu tuỳ ý
/// mà không phụ thuộc đồng hồ (máy chạy song song nhiều test chậm thất thường).
pub(crate) type Cong = Arc<std::sync::atomic::AtomicBool>;

fn cho_cong(cong: &Option<Cong>) {
    let het = Instant::now() + Duration::from_secs(60);
    while let Some(c) = cong {
        if c.load(std::sync::atomic::Ordering::SeqCst) || Instant::now() > het {
            return;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// Máy có hai thiết bị; liệt kê / kiểm tra kết nối trả kết quả đặt trước sau `tre_*` ms và sau khi cổng tương ứng mở.
pub(crate) struct MayHaiMay {
    ket_qua_kiem: Result<(), LoiQuet>,
    tre_liet_ke: u64,
    tre_kiem: u64,
    cong_liet_ke: Option<Cong>,
    cong_kiem: Option<Cong>,
}

impl MayQuet for MayHaiMay {
    fn liet_ke(&self) -> Result<Vec<ThietBi>, LoiQuet> {
        cho_cong(&self.cong_liet_ke);
        std::thread::sleep(Duration::from_millis(self.tre_liet_ke));
        Ok(vec![ThietBi { ma: "may:a".into(), ten: "Máy A".into() }, ThietBi { ma: "may:b".into(), ten: "Máy B".into() }])
    }
    fn kiem_tra_ket_noi(&self, _: &ThietBi) -> Result<(), LoiQuet> {
        cho_cong(&self.cong_kiem);
        std::thread::sleep(Duration::from_millis(self.tre_kiem));
        self.ket_qua_kiem.clone()
    }
    fn lenh_con(&self, _: &ThietBi, _: &CauHinhQuet, _: &Path, _: u32) -> Result<LenhCon, LoiQuet> {
        Err(LoiQuet::KhongThayMay)
    }
    fn doc_dong(&self, _: &str) -> Option<SuKienQuet> {
        None
    }
}

pub(crate) fn hai_may(ket_qua_kiem: Result<(), LoiQuet>, tre_liet_ke: u64, tre_kiem: u64) -> Option<Arc<dyn MayQuet>> {
    Some(Arc::new(MayHaiMay { ket_qua_kiem, tre_liet_ke, tre_kiem, cong_liet_ke: None, cong_kiem: None }))
}

/// Như `hai_may` nhưng liệt kê và kiểm tra kết nối chỉ chạy khi test mở cổng (đóng sẵn): trả (máy, cổng liệt kê, cổng kiểm).
fn hai_may_cong(ket_qua_kiem: Result<(), LoiQuet>) -> (Option<Arc<dyn MayQuet>>, Cong, Cong) {
    let (cl, ck): (Cong, Cong) = Default::default();
    (Some(Arc::new(MayHaiMay { ket_qua_kiem, tre_liet_ke: 0, tre_kiem: 0, cong_liet_ke: Some(cl.clone()), cong_kiem: Some(ck.clone()) })), cl, ck)
}

/// Chuột tới `nhan` (một khung hình) rồi bấm, theo `bam_nut` nhưng với widget bất kỳ nhãn `nhan`.
fn bam_nhan(h: &mut egui_kittest::Harness<'static, Th>, nhan: &str) {
    h.get_by_label(nhan).hover();
    h.step();
    h.get_by_label(nhan).click();
}

fn bi_khoa(h: &egui_kittest::Harness<'static, Th>, vai_tro: Role, nhan: &str) -> bool {
    h.get_by_role_and_label(vai_tro, nhan).accesskit_node().is_disabled()
}

#[test]
fn o_chon_may_liet_ke_hai_may_doi_may_thi_doi_ho_so_va_ghi_cau_hinh() {
    let goc = goc_tam("chon_may");
    let mut h = dung(hai_may(Ok(()), 0, 0), &goc);
    cho_thay_may(&mut h);
    assert!(!bi_khoa(&h, Role::ComboBox, "Máy quét"));
    h.get_by_label_contains("Máy A · sẵn sàng");
    // Mở danh sách: thấy cả hai máy
    h.get_by_role_and_label(Role::ComboBox, "Máy quét").hover();
    h.step();
    h.get_by_role_and_label(Role::ComboBox, "Máy quét").click();
    h.step();
    h.step();
    h.get_by_label("Máy B");
    bam_nhan(&mut h, "Máy B");
    h.step();
    h.step();
    assert_eq!(h.state().man.ho_so[0].thiet_bi, "may:b");
    assert_eq!(doc_ds_ho_so(&h.state().cfg.ho_so_json)[0].thiet_bi, "may:b", "đã ghi vào cấu hình");
    h.get_by_label_contains("Máy B · sẵn sàng");
    let _ = std::fs::remove_dir_all(&goc);
}

#[test]
fn kiem_tra_ket_noi_tot_hien_gio_va_bo_bang_do_mat_ket_noi() {
    let goc = goc_tam("kt_tot");
    let mut h = dung(hai_may(Ok(()), 0, 0), &goc);
    cho_thay_may(&mut h);
    h.state_mut().man.thu_dat_loi(LoiQuet::MatKetNoi);
    bam_nut(&mut h, "Kiểm tra kết nối");
    cho(&mut h, |t| t.man.ket_qua_kiem_tra.is_some());
    assert_eq!(h.query_all_by_label_contains("Kết nối tốt · ").count(), 2, "dòng của máy và dòng của nơi lưu");
    assert!(h.state().man.loi.is_none(), "kết nối tốt thì bỏ băng đỏ mất kết nối");
    h.get_by_role_and_label(Role::Button, "Kiểm tra kết nối");
    let _ = std::fs::remove_dir_all(&goc);
}

#[test]
fn kiem_tra_ket_noi_loi_hien_ly_do_va_cach_khac_phuc() {
    let goc = goc_tam("kt_loi");
    let mut h = dung(hai_may(Err(LoiQuet::Treo), 0, 0), &goc);
    cho_thay_may(&mut h);
    bam_nut(&mut h, "Kiểm tra kết nối");
    cho(&mut h, |t| t.man.ket_qua_kiem_tra.is_some());
    h.get_by_label_contains("Máy quét không phản hồi.");
    assert_eq!(h.query_all_by_label_contains("Kết nối tốt").count(), 1, "chỉ còn dòng nơi lưu");
    // Đổi sang máy khác thì kết quả của máy trước không còn hiện
    h.state_mut().man.chon_may_cho_ho_so("may:b");
    h.step();
    assert!(h.query_by_label_contains("Máy quét không phản hồi.").is_none());
    let _ = std::fs::remove_dir_all(&goc);
}

#[test]
fn kiem_tra_ket_noi_khoa_nut_va_doi_chu_khi_dang_kiem_va_khi_dang_tim() {
    let goc = goc_tam("kt_ban");
    let (may, cong_liet_ke, cong_kiem) = hai_may_cong(Ok(()));
    let mut h = dung(may, &goc);
    // Đang tìm máy (cổng liệt kê đóng): ô máy, Cập nhật, Kiểm tra kết nối đều khoá
    h.step();
    h.step();
    h.get_by_label("Đang tìm máy quét…");
    assert!(bi_khoa(&h, Role::ComboBox, "Máy quét"));
    assert!(bi_khoa(&h, Role::Button, "Kiểm tra kết nối"));
    assert!(bi_khoa(&h, Role::Button, "Cập nhật"));
    let mo = std::sync::atomic::Ordering::SeqCst;
    cong_liet_ke.store(true, mo);
    cong_kiem.store(true, mo);
    cho_thay_may(&mut h);
    assert!(!bi_khoa(&h, Role::Button, "Kiểm tra kết nối"));
    // Đóng cổng kiểm: lần bấm tay dừng ở trạng thái "Đang kiểm…" tới khi test mở cổng
    cong_kiem.store(false, mo);
    bam_nut(&mut h, "Kiểm tra kết nối");
    h.step();
    h.step();
    assert!(h.state().man.dang_kiem_tra(), "kiểm ở luồng nền, giao diện không bị chặn");
    assert!(bi_khoa(&h, Role::Button, "Đang kiểm…"));
    assert!(bi_khoa(&h, Role::Button, "Cập nhật"));
    cong_kiem.store(true, mo);
    cho(&mut h, |t| t.man.ket_qua_kiem_tra.is_some());
    assert!(!bi_khoa(&h, Role::Button, "Kiểm tra kết nối"));
    let _ = std::fs::remove_dir_all(&goc);
}

#[test]
fn may_quet_gia_kiem_tra_ket_noi_theo_loi_dat_truoc() {
    let tb = ThietBi { ma: "gia:0".into(), ten: "Máy quét giả".into() };
    assert_eq!(MayQuetGia::moi(1).kiem_tra_ket_noi(&tb), Ok(()));
    assert_eq!(MayQuetGia { loi_kiem_tra: Some(LoiQuet::KetGiay), ..MayQuetGia::moi(1) }.kiem_tra_ket_noi(&tb), Err(LoiQuet::KetGiay));
}

#[test]
fn khong_thay_may_tat_nut_quet_va_chi_cach_khac_phuc() {
    let goc = goc_tam("khong_may");
    let mut h = dung(Some(Arc::new(MayTrong)), &goc);
    cho_thay_may(&mut h);
    h.get_by_label("Chưa thấy máy scan");
    h.get_by_label("Chưa kết nối được máy quét");
    h.get_by_role_and_label(Role::Button, "Cập nhật");
    h.get_by_role_and_label(Role::Button, "Quét").click();
    h.run();
    assert!(h.state().man.lo.is_none(), "không có máy: bấm Quét không tạo lô");
    let _ = std::fs::remove_dir_all(&goc);
}

#[test]
fn mo_man_dau_tu_kiem_may_va_noi_luu_va_chi_quet_khi_ca_hai_dat() {
    let goc = goc_tam("tu_kiem");
    let mut h = dung(hai_may(Ok(()), 0, 0), &goc);
    cho_thay_may(&mut h);
    assert!(h.state().man.san_sang_quet(), "tự kiểm khi mở, không cần bấm");
    assert_eq!(h.query_all_by_label_contains("Kết nối tốt · ").count(), 2, "dòng của máy và dòng của nơi lưu");
    let _ = std::fs::remove_dir_all(&goc);
}

#[test]
fn bam_quet_khi_chua_dat_hien_hop_ly_do_ca_hai_muc_va_khong_tao_lo() {
    let goc = goc_tam("chua_san_sang");
    let mut h = dung(hai_may(Err(LoiQuet::KhongThayMay), 0, 0), &goc);
    h.state_mut().man.dat_thu_muc_luu(goc.join("khong_co").display().to_string());
    cho_thay_may(&mut h);
    assert!(!bi_khoa(&h, Role::Button, "Quét"), "nút Quét vẫn bấm được");
    h.get_by_role_and_label(Role::Button, "Quét").click();
    h.step();
    h.step();
    h.get_by_label("Chưa sẵn sàng quét");
    h.get_by_label("Máy scan");
    h.get_by_label("Nơi lưu");
    assert!(h.query_all_by_label_contains("Thư mục không tồn tại.").count() >= 2, "hiện cả ở hộp và ở màn đầu");
    h.get_by_role_and_label(Role::Button, "Kiểm tra lại");
    h.get_by_role_and_label(Role::Button, "Chọn thư mục…");
    assert!(h.query_by_role_and_label(Role::Button, "Quét ngay").is_none());
    assert!(h.state().man.lo.is_none() && h.state().man.phien.is_none(), "không tạo lô khi chưa sẵn sàng");
    bam_nut(&mut h, "Đóng");
    h.step();
    h.step();
    assert!(!h.state().man.hop_chua_san_sang);
    assert!(h.query_by_label("Chưa sẵn sàng quét").is_none());
    let _ = std::fs::remove_dir_all(&goc);
}

#[test]
fn hop_chua_san_sang_kiem_tra_lai_dat_thi_quet_ngay_chay_quet() {
    let goc = goc_tam("quet_ngay");
    let mut h = dung(Some(MayTheoLuot::moi(vec![(3, None, 0)])), &goc);
    h.state_mut().man.dat_thu_muc_luu(goc.join("khong_co").display().to_string());
    cho_thay_may(&mut h);
    h.get_by_role_and_label(Role::Button, "Quét").click();
    h.step();
    h.step();
    assert!(h.query_all_by_label_contains("Thư mục không tồn tại.").count() >= 2);
    // Sửa nơi lưu rồi kiểm tra lại: hộp báo đạt và cho quét ngay
    h.state_mut().man.dat_thu_muc_luu(goc.display().to_string());
    // Đổi thư mục thì màn đầu tự kiểm lại; "Kiểm tra lại" trong hộp mở lại được khi lượt đó xong
    cho(&mut h, |t| t.man.san_sang_quet());
    assert!(h.state().man.hop_chua_san_sang, "hộp vẫn mở");
    h.get_by_label("Sẵn sàng quét");
    assert!(h.state().man.lo.is_none());
    bam_nut(&mut h, "Quét ngay");
    cho(&mut h, |t| t.man.lo.as_ref().is_some_and(|l| l.trang.len() == 3) && t.man.phien.is_none());
    assert!(!h.state().man.hop_chua_san_sang);
    let _ = std::fs::remove_dir_all(&goc);
}

#[test]
fn quet_gia_20_trang_luoi_dung_thu_tu_va_bo_dem() {
    let goc = goc_tam("20");
    let mut h = dung(Some(MayTheoLuot::moi(vec![(20, None, 0)])), &goc);
    cho_thay_may(&mut h);
    h.get_by_role_and_label(Role::Button, "Quét").click();
    cho(&mut h, |t| t.man.lo.as_ref().is_some_and(|l| l.trang.len() == 20) && t.man.phien.is_none());
    assert!(!h.state().man.man_dau());
    let nhan: Vec<String> = h.query_all_by_role(Role::ListItem).filter_map(|n| n.accesskit_node().label()).collect();
    assert_eq!(nhan.len(), 20);
    assert_eq!(nhan[0], "1 · tờ 1 trước");
    assert_eq!(nhan[1], "2 · tờ 1 sau");
    assert_eq!(nhan[19], "20 · tờ 10 sau");
    // Bộ đếm: trang, tờ, tờ / phút, đang xử lý
    h.get_by_role_and_label(Role::Status, "20 trang, 10 tờ, — tờ / phút, 0 đang xử lý");
    h.get_by_role_and_label(Role::Tab, "Tất cả (20)");
    let _ = std::fs::remove_dir_all(&goc);
}

#[test]
fn nap_chong_o_trang_12_dung_bao_loi_va_quet_tiep_noi_vao_cung_lo() {
    let goc = goc_tam("chong");
    // Lượt 1: 20 trang nhưng nạp chồng ở trang 12; lượt 2: nối tiếp 9 trang (12..20)
    let mut h = dung(Some(MayTheoLuot::moi(vec![(20, Some(12), 0), (9, None, 0)])), &goc);
    cho_thay_may(&mut h);
    h.get_by_role_and_label(Role::Button, "Quét").click();
    cho(&mut h, |t| t.man.loi == Some(LoiQuet::NapChong) && t.man.phien.is_none());
    assert_eq!(h.state().man.lo.as_ref().unwrap().trang.len(), 11);
    h.get_by_label_contains("Nạp chồng ở tờ 6");
    h.get_by_label("Dừng: nạp chồng");
    h.get_by_role_and_label(Role::ListItem, "Tờ 6 chưa nhận");
    assert_eq!(so_o(&h), 12, "11 trang + ô tờ chưa nhận");
    h.get_by_role_and_label(Role::Button, "Lưu phần đã quét…");
    // Quét tiếp (nút trên thanh hoặc ở băng lỗi): nối vào cùng lô
    h.get_all_by_role_and_label(Role::Button, "Quét tiếp").next().unwrap().click();
    cho(&mut h, |t| t.man.lo.as_ref().is_some_and(|l| l.trang.len() == 20) && t.man.phien.is_none());
    let lo = h.state().man.lo.as_ref().unwrap();
    assert_eq!(lo.trang.iter().map(|t| t.lan_nap).collect::<Vec<_>>(), [vec![1; 11], vec![2; 9]].concat());
    assert_eq!(lo.trang[11].tep, "p000012.jpg");
    assert!(h.state().man.loi.is_none());
    assert!(h.query_by_label_contains("Nạp chồng ở tờ").is_none(), "băng lỗi mất khi quét tiếp xong");
    h.get_by_role_and_label(Role::Heading, "Lần nạp 2");
    h.get_by_role_and_label(Role::Heading, "Lần nạp 1");
    let _ = std::fs::remove_dir_all(&goc);
}

#[test]
fn bam_dung_khong_them_trang_sau_khi_nhan_xong() {
    let goc = goc_tam("dung");
    let mut h = dung(Some(MayTheoLuot::moi(vec![(200, None, 60)])), &goc);
    cho_thay_may(&mut h);
    h.get_by_role_and_label(Role::Button, "Quét").click();
    cho(&mut h, |t| t.man.lo.as_ref().is_some_and(|l| l.trang.len() >= 3));
    h.get_by_role_and_label(Role::Button, "Dừng").click();
    cho(&mut h, |t| t.man.phien.is_none());
    let n = h.state().man.lo.as_ref().unwrap().trang.len();
    assert!((3..200).contains(&n), "dừng giữa chừng, được {n} trang");
    // Sau khi nhận Xong không còn trang nào đến
    for _ in 0..20 {
        h.step();
        std::thread::sleep(Duration::from_millis(30));
    }
    assert_eq!(h.state().man.lo.as_ref().unwrap().trang.len(), n);
    h.get_by_label("Đã dừng");
    assert!(h.state().man.loi.is_none(), "dừng theo ý người dùng không phải lỗi");
    let _ = std::fs::remove_dir_all(&goc);
}

#[test]
fn tab_nghi_trang_chi_con_trang_trang_va_nghi() {
    let goc = goc_tam("nghi");
    let mut h = dung(Some(MayTheoLuot::moi(vec![(8, None, 0)])), &goc);
    cho_thay_may(&mut h);
    h.get_by_role_and_label(Role::Button, "Quét").click();
    cho(&mut h, |t| t.man.lo.as_ref().is_some_and(|l| l.trang.len() == 8) && t.man.phien.is_none());
    // Mẫu giả: 1 chữ, 2 trắng, 3 chữ, 4 dấu nhỏ (nghi), …
    let so_nghi = h.state().man.lo.as_ref().unwrap().trang.iter().filter(|t| t.loai_may != LoaiMay::NoiDung).count();
    assert_eq!(so_nghi, 4);
    h.get_by_role_and_label(Role::Tab, &format!("Nghi trắng ({so_nghi})")).click();
    h.step();
    h.step();
    assert_eq!(so_o(&h), 4);
    assert!(h.query_by_role_and_label(Role::Heading, "Lần nạp 1").is_none(), "tab Nghi trắng không có dòng ngăn");
    h.get_by_role_and_label(Role::Tab, "Tất cả (8)").click();
    h.step();
    h.step();
    assert_eq!(so_o(&h), 8);
    let _ = std::fs::remove_dir_all(&goc);
}

/// Dựng sẵn một lô `n` trang trong `goc` (như app bị tắt giữa lúc quét).
pub(crate) fn dung_lo_san(goc: &Path, n: u32) -> PathBuf {
    let lo_moi = {
        let mut lo = Lo::moi_trong(goc, HoSoQuet::mac_dinh()).unwrap();
        for so in 1..=n {
            std::fs::write(lo.thu_muc.join(crate::chuc_nang::scan_canon::core::may_quet::ten_tep_trang(so)), gia::sinh_jpeg(gia::kieu_trang(so), 100, Mau::Mau, 80).unwrap()).unwrap();
            lo.them_trang(TrangLo::moi(crate::chuc_nang::scan_canon::core::may_quet::ten_tep_trang(so), if so % 2 == 1 { MatTrang::Truoc } else { MatTrang::Sau }, LoaiMay::NoiDung, 1));
        }
        lo.ghi().unwrap();
        lo.thu_muc.clone()
    };
    lo_moi
}

#[test]
fn lo_chua_luu_hien_o_man_dau_mo_lai_du_trang_va_bo_thi_hoi_roi_xoa() {
    let goc = goc_tam("lo_cu");
    let thu_muc_lo = dung_lo_san(&goc, 6);
    let mut h = dung(Some(MayTheoLuot::moi(vec![(3, None, 0)])), &goc);
    cho(&mut h, |t| t.man.lo_chua_luu.is_some() && matches!(t.man.ds_may, DsMay::Co(_)));
    h.get_by_label("Lô chưa lưu: 6 trang (3 tờ)");
    // Mở lại: lưới đủ trang
    h.get_by_role_and_label(Role::Button, "Mở lại").click();
    h.step();
    h.step();
    assert!(!h.state().man.man_dau());
    assert_eq!(so_o(&h), 6);
    // Bỏ lô đang mở: hỏi rồi xoá thư mục
    h.get_by_role_and_label(Role::Button, "Bỏ lô…").click();
    h.step();
    h.step();
    h.get_by_label("Bỏ lô này?");
    h.get_by_role_and_label(Role::Button, "Bỏ lô").click();
    cho(&mut h, |t| t.man.man_dau() && !thu_muc_lo.exists());
    assert!(h.query_by_label_contains("Lô chưa lưu:").is_none(), "đã bỏ thì băng vàng mất");
    let _ = std::fs::remove_dir_all(&goc);
}

/// Lô 30 trang để duyệt: trang 2, 4, …, 16 máy chắc là trắng (8), 20 / 22 / 24 nghi (3), còn lại nội dung;
/// trang 1–15 lần nạp 1, 16–30 lần nạp 2. Hồ sơ lưu vào `dich`.
pub(crate) fn dung_lo_duyet(goc: &Path, dich: &Path, mo_boc_tach: bool) -> PathBuf {
    use crate::chuc_nang::scan_canon::core::may_quet::ten_tep_trang;
    let mut ho_so = HoSoQuet::mac_dinh();
    (ho_so.dpi, ho_so.thu_muc_dich, ho_so.mo_boc_tach) = (150, dich.display().to_string(), mo_boc_tach);
    let mut lo = Lo::moi_trong(goc, ho_so).unwrap();
    for so in 1..=30u32 {
        let (loai, kieu) = match so {
            2 | 4 | 6 | 8 | 10 | 12 | 14 | 16 => (LoaiMay::Trang, gia::KieuTrang::Trang),
            20 | 22 | 24 => (LoaiMay::Nghi, gia::KieuTrang::DauNho),
            _ => (LoaiMay::NoiDung, gia::KieuTrang::ChuDam),
        };
        let tep = ten_tep_trang(so);
        std::fs::write(lo.thu_muc.join(&tep), gia::sinh_jpeg(kieu, 150, Mau::Mau, 80).unwrap()).unwrap();
        lo.them_trang(TrangLo::moi(tep, if so % 2 == 1 { MatTrang::Truoc } else { MatTrang::Sau }, loai, if so <= 15 { 1 } else { 2 }));
    }
    lo.ghi().unwrap();
    lo.thu_muc.clone()
}

/// Mở lại lô chưa lưu duy nhất của `goc` ở màn đầu.
fn mo_lo_duyet(h: &mut egui_kittest::Harness<'static, Th>) {
    cho(h, |t| t.man.lo_chua_luu.as_ref().is_some_and(|v| !v.is_empty()) && matches!(t.man.ds_may, DsMay::Co(_)));
    h.get_by_role_and_label(Role::Button, "Mở lại").click();
    h.step();
    h.step();
    h.step();
    assert_eq!(h.state().man.thu_so_trang(), 30);
}

fn so_trang_pdf(p: &Path) -> usize {
    mupdf::Document::open(p.to_str().unwrap()).unwrap().page_count().unwrap() as usize
}

fn pdf_trong(dich: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dich).map(|rd| rd.filter_map(Result::ok).map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "pdf")).collect()).unwrap_or_default();
    v.sort();
    v
}

#[test]
fn tab_nghi_trang_dem_chua_duyet_b_giam_dem_ctrl_z_hoan_lai_va_khong_trang_nao_mat() {
    let goc = goc_tam("duyet");
    dung_lo_duyet(&goc, &goc.join("ra"), false);
    let mut h = dung(Some(MayTheoLuot::moi(vec![(3, None, 0)])), &goc);
    mo_lo_duyet(&mut h);
    h.get_by_role_and_label(Role::Tab, "Nghi trắng (11)").click();
    h.step();
    h.step();
    h.step();
    assert_eq!(so_o(&h), 11);
    // Chọn trang 2 rồi bấm B; chọn trang 4 rồi Delete
    h.get_by_role_and_label(Role::ListItem, "2 · tờ 1 sau").click();
    h.key_press(egui::Key::B);
    h.step();
    h.step();
    h.step();
    h.get_by_role_and_label(Role::Tab, "Nghi trắng (10)");
    h.get_by_role_and_label(Role::ListItem, "4 · tờ 2 sau").click();
    h.key_press(egui::Key::Delete);
    h.step();
    h.step();
    h.step();
    h.get_by_role_and_label(Role::Tab, "Nghi trắng (9)");
    assert_eq!(so_o(&h), 11, "trang đã gán nhãn vẫn nằm trong tab");
    // Ctrl+Z hoàn tác từng bước
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
    h.step();
    h.step();
    h.step();
    h.get_by_role_and_label(Role::Tab, "Nghi trắng (10)");
    // C trên trang 4 (nhãn Nội dung cũng tính là đã duyệt)
    h.key_press(egui::Key::C);
    h.step();
    h.step();
    h.step();
    h.get_by_role_and_label(Role::Tab, "Nghi trắng (9)");
    // Không trang nào biến mất khỏi "Tất cả"
    h.get_by_role_and_label(Role::Tab, "Tất cả (30)").click();
    h.step();
    h.step();
    h.step();
    assert_eq!(so_o(&h), 30);
    // Nhãn nằm trong lo.json để khôi phục
    let lo = h.state().man.lo.as_ref().unwrap();
    lo.ghi().unwrap();
    let doc = Lo::doc(&lo.thu_muc).unwrap();
    assert_eq!(doc.trang.iter().filter(|t| t.nhan.is_some()).count(), 2);
    let _ = std::fs::remove_dir_all(&goc);
}

#[test]
fn hoan_tac_gioi_han_50_buoc() {
    let goc = goc_tam("hoan_tac_50");
    dung_lo_duyet(&goc, &goc.join("ra"), false);
    let mut h = dung(Some(MayTheoLuot::moi(vec![(3, None, 0)])), &goc);
    mo_lo_duyet(&mut h);
    let man = &mut h.state_mut().man;
    for i in 0..60u32 {
        man.chon_trang.chon_rieng(1 + (i % 2) * 2);
        man.lam_duyet(duyet::ViecDuyet::Gan(if i % 2 == 0 { Nhan::Trang } else { Nhan::NoiDung }));
        // đổi nhãn qua lại để mỗi lần đều có thay đổi
        man.chon_trang.chon_rieng(1 + (i % 2) * 2);
        man.lam_duyet(duyet::ViecDuyet::Gan(if i % 2 == 0 { Nhan::NoiDung } else { Nhan::Trang }));
    }
    assert_eq!(man.hoan_tac.len(), duyet::HOAN_TAC_TOI_DA);
    let _ = std::fs::remove_dir_all(&goc);
}

#[test]
fn xac_nhan_tat_ca_trang_may_chac_la_trang_chi_dung_vao_trang_chac() {
    let goc = goc_tam("xn_chac");
    dung_lo_duyet(&goc, &goc.join("ra"), false);
    let mut h = dung(Some(MayTheoLuot::moi(vec![(3, None, 0)])), &goc);
    mo_lo_duyet(&mut h);
    h.get_by_role_and_label(Role::Tab, "Nghi trắng (11)").click();
    h.step();
    h.step();
    h.step();
    h.get_by_label("11 trang nghi trắng chưa duyệt");
    h.get_by_role_and_label(Role::Button, "Xác nhận 8 trang máy chắc là Trắng").click();
    h.step();
    h.step();
    h.step();
    h.get_by_role_and_label(Role::Tab, "Nghi trắng (3)");
    let lo = h.state().man.lo.as_ref().unwrap();
    assert_eq!(lo.trang.iter().filter(|t| t.nhan == Some(Nhan::Trang)).count(), 8);
    assert!(lo.trang.iter().filter(|t| t.loai_may == LoaiMay::Nghi).all(|t| t.nhan.is_none()), "trang nghi vẫn phải xem");
    let _ = std::fs::remove_dir_all(&goc);
}

#[test]
fn luu_khi_con_nghi_hoi_huy_khong_ghi_bo_het_ra_dung_so_trang_va_ve_man_dau() {
    let goc = goc_tam("luu_nghi");
    let dich = goc.join("ra");
    let thu_muc_lo = dung_lo_duyet(&goc, &dich, false);
    let mut h = dung(Some(MayTheoLuot::moi(vec![(3, None, 0)])), &goc);
    dat_thu_muc_luu(&mut h, &dich);
    mo_lo_duyet(&mut h);
    // Duyệt 8 trang chắc là trắng, còn 3 nghi: bấm Lưu thì hỏi
    h.get_by_role_and_label(Role::Tab, "Nghi trắng (11)").click();
    h.step();
    h.get_by_role_and_label(Role::Button, "Xác nhận 8 trang máy chắc là Trắng").click();
    h.step();
    h.get_by_role_and_label(Role::Button, "Lưu… (2 PDF)").click();
    h.step();
    h.step();
    h.step();
    h.get_by_label("Còn 3 trang nghi trắng chưa duyệt");
    h.get_by_role_and_label(Role::Button, "Huỷ").click();
    h.step();
    h.step();
    h.step();
    assert!(h.query_by_label("Còn 3 trang nghi trắng chưa duyệt").is_none());
    assert!(!dich.exists() || pdf_trong(&dich).is_empty(), "Huỷ thì không ghi gì");
    // Bỏ hết (B): gán B cho 3 trang nghi rồi mở hộp Lưu
    h.get_by_role_and_label(Role::Button, "Lưu… (2 PDF)").click();
    h.step();
    h.step();
    h.step();
    h.get_by_role_and_label(Role::Button, "Bỏ hết (B)").click();
    h.step();
    h.step();
    h.step();
    h.get_by_label("Lưu PDF");
    h.get_by_label_contains("30 quét · bỏ 11 trắng (B) · ghi 19 trang");
    h.get_by_label_contains("Mỗi PDF tính 1 lượt. Lần lưu này dùng 2 lượt");
    h.get_by_role_and_label(Role::Button, "Lưu 2 PDF").click();
    cho(&mut h, |t| t.man.man_dau() && t.man.xuat.is_none());
    let pdf = pdf_trong(&dich);
    assert_eq!(pdf.len(), 2);
    assert_eq!(pdf.iter().map(|p| so_trang_pdf(p)).sum::<usize>(), 30 - 11, "30 − 11 trang bỏ = 19");
    assert!(!thu_muc_lo.exists(), "lưu xong thì xoá lô tạm");
    let gn = h.state().man.gan_nhat.clone().expect("dòng Gần đây");
    assert_eq!((gn.duong_dan.as_str(), gn.tinh.chu.as_str()), (dich.to_str().unwrap(), "2 file · 19 trang"));
    assert!(h.state().man.mo_boc_tach.is_none(), "ô Bóc tách tắt thì ở lại Scan Canon");
    let _ = std::fs::remove_dir_all(&goc);
}

#[test]
fn luu_voi_o_boc_tach_bat_giao_ong_dung_cac_pdf_vua_ghi() {
    let goc = goc_tam("luu_bt");
    let dich = goc.join("ra");
    std::fs::create_dir_all(&dich).unwrap();
    for i in 1..=5 {
        std::fs::write(dich.join(format!("cu_{i}.pdf")), b"%PDF-1.4").unwrap();
    }
    dung_lo_duyet(&goc, &dich, true);
    let mut h = dung(Some(MayTheoLuot::moi(vec![(3, None, 0)])), &goc);
    dat_thu_muc_luu(&mut h, &dich);
    mo_lo_duyet(&mut h);
    h.state_mut().man.lam_duyet(duyet::ViecDuyet::GiuHet);
    h.get_by_role_and_label(Role::Button, "Lưu… (2 PDF)").click();
    h.step();
    h.step();
    h.step();
    h.get_by_label("Chuyển sang Bóc tách sau khi lưu");
    bam_nut(&mut h, "Lưu 2 PDF");
    cho(&mut h, |t| t.man.mo_boc_tach.is_some());
    let (thu_muc, files) = h.state().man.mo_boc_tach.clone().unwrap();
    assert_eq!(thu_muc, dich);
    assert_eq!(files.len(), 2, "chỉ các PDF mới, không có 5 file cũ");
    assert!(files.iter().all(|f| f.file_name().unwrap().to_string_lossy().starts_with("scan_")));
    assert_eq!(pdf_trong(&dich).len(), 7);
    let _ = std::fs::remove_dir_all(&goc);
}

#[test]
fn het_luot_giua_luc_luu_giu_pdf_da_ghi_lo_con_va_hien_hop_license() {
    let goc = goc_tam("luu_het_luot");
    let dich = goc.join("ra");
    let thu_muc_lo = dung_lo_duyet(&goc, &dich, false);
    // Còn đúng 1 lượt: PDF đầu ghi được, PDF thứ hai bị chặn
    let kt = KiemTra::gia(Arc::new(crate::chung::tram::KhoGia::moi(1)));
    kt.mo_app();
    kt.moc().recv().unwrap();
    let mut h = dung_voi(Some(MayTheoLuot::moi(vec![(3, None, 0)])), &goc, kt);
    dat_thu_muc_luu(&mut h, &dich);
    mo_lo_duyet(&mut h);
    h.state_mut().man.lam_duyet(duyet::ViecDuyet::GiuHet);
    h.get_by_role_and_label(Role::Button, "Lưu… (2 PDF)").click();
    h.step();
    h.step();
    h.step();
    bam_nut(&mut h, "Lưu 2 PDF");
    cho(&mut h, |t| t.man.hop_license.is_some() && t.man.xuat.is_none());
    assert_eq!(pdf_trong(&dich).len(), 1, "PDF đã ghi giữ nguyên");
    assert!(thu_muc_lo.exists());
    assert_eq!(h.state().man.thu_so_trang(), 15, "lô còn các trang chưa lưu (lần nạp 2)");
    assert!(!h.state().man.man_dau());
    assert_eq!(h.state().man.gan_nhat.as_ref().map(|g| g.tinh.chu.as_str()), Some("1 file · 15 trang"));
    assert!(Lo::doc(&thu_muc_lo).unwrap().trang.len() == 15, "lô tạm trên đĩa cũng chỉ còn phần chưa lưu");
    let _ = std::fs::remove_dir_all(&goc);
}

#[test]
fn het_luot_truoc_khi_ghi_hien_hop_license_ngay_va_khong_ghi_gi() {
    let goc = goc_tam("luu_het_ngay");
    let dich = goc.join("ra");
    dung_lo_duyet(&goc, &dich, false);
    let kt = KiemTra::gia(Arc::new(crate::chung::tram::KhoGia::moi(0)));
    kt.mo_app();
    kt.moc().recv().unwrap();
    let mut h = dung_voi(Some(MayTheoLuot::moi(vec![(3, None, 0)])), &goc, kt);
    dat_thu_muc_luu(&mut h, &dich);
    mo_lo_duyet(&mut h);
    h.state_mut().man.lam_duyet(duyet::ViecDuyet::GiuHet);
    h.get_by_role_and_label(Role::Button, "Lưu… (2 PDF)").click();
    h.step();
    h.step();
    h.step();
    bam_nut(&mut h, "Lưu 2 PDF");
    h.step();
    h.step();
    h.step();
    assert!(h.state().man.hop_license.is_some() && h.state().man.xuat.is_none());
    assert!(pdf_trong(&dich).is_empty());
    assert_eq!(h.state().man.thu_so_trang(), 30);
    let _ = std::fs::remove_dir_all(&goc);
}

#[test]
fn doi_ho_so_o_cau_hinh_thi_lan_quet_sau_dung_gia_tri_moi() {
    let goc = goc_tam("ho_so_moi");
    let mut h = dung(Some(MayTheoLuot::moi(vec![(2, None, 0)])), &goc);
    cho_thay_may(&mut h);
    let dich = goc.display().to_string();
    let moi = HoSoQuet { ten: "Đất đai".into(), dpi: 200, mau: Mau::DenTrang, jpeg_q: 60, thu_muc_dich: dich.clone(), ..HoSoQuet::mac_dinh() };
    h.state_mut().cfg.ho_so_json = serde_json::to_string(&[HoSoQuet { dpi: 150, thu_muc_dich: dich, ..HoSoQuet::mac_dinh() }, moi.clone()]).unwrap();
    h.state_mut().cfg.ho_so_chon = 1;
    h.step();
    h.step();
    cho_thay_may(&mut h);
    h.get_by_role_and_label(Role::Button, "Quét").click();
    cho(&mut h, |t| t.man.lo.as_ref().is_some_and(|l| l.trang.len() == 2) && t.man.phien.is_none());
    let lo = h.state().man.lo.as_ref().unwrap();
    assert_eq!((lo.ho_so.ten.as_str(), lo.ho_so.dpi, lo.ho_so.mau, lo.ho_so.jpeg_q), ("Đất đai", 200, Mau::DenTrang, 60));
    assert_eq!(lo.ho_so.cau_hinh_quet().dpi, 200);
    let _ = std::fs::remove_dir_all(&goc);
}

#[test]
fn bo_lo_chua_luu_o_man_dau_phai_hoi_lai() {
    let goc = goc_tam("bo_cu");
    let thu_muc_lo = dung_lo_san(&goc, 2);
    let mut h = dung(Some(MayTheoLuot::moi(vec![(3, None, 0)])), &goc);
    cho(&mut h, |t| t.man.lo_chua_luu.as_ref().is_some_and(|v| !v.is_empty()));
    h.get_by_role_and_label(Role::Button, "Bỏ…").click();
    h.step();
    h.step();
    h.get_by_label("Bỏ lô này?");
    assert!(thu_muc_lo.exists(), "chưa xác nhận thì chưa xoá");
    h.get_by_role_and_label(Role::Button, "Huỷ").click();
    h.step();
    h.step();
    assert!(h.query_by_label("Bỏ lô này?").is_none() && thu_muc_lo.exists());
    h.get_by_role_and_label(Role::Button, "Bỏ…").click();
    h.step();
    h.step();
    h.get_by_role_and_label(Role::Button, "Bỏ lô").click();
    cho(&mut h, |t| !thu_muc_lo.exists() && t.man.lo_chua_luu.as_ref().is_some_and(|v| v.is_empty()));
    let _ = std::fs::remove_dir_all(&goc);
}

#[test]
fn het_luot_hien_hop_license_khong_tao_lo_va_khong_chay_tien_trinh() {
    let goc = goc_tam("het_luot");
    let kt = KiemTra::gia(Arc::new(crate::chung::tram::KhoGia::moi(0)));
    kt.mo_app();
    kt.moc().recv().unwrap();
    let mut h = dung_voi(Some(MayTheoLuot::moi(vec![(3, None, 0)])), &goc, kt);
    cho_thay_may(&mut h);
    h.get_by_role_and_label(Role::Button, "Quét").click();
    h.step();
    h.step();
    h.get_by_label(crate::giao_dien::hop_license::HUONG_DAN);
    assert!(h.state().man.lo.is_none() && h.state().man.phien.is_none());
    assert!(Lo::tim_lo_chua_luu(&goc).is_empty() && !lo::thu_muc_cac_lo(&goc).exists(), "không để lại lô nào");
    assert_eq!(h.state().man.hop_license.as_ref().map(|x| x.qd), Some(QuyetDinh::HetLuot(ChucNang::ScanCanon)));
    let _ = std::fs::remove_dir_all(&goc);
}

#[test]
fn them_trang_xep_theo_so_file_du_den_lech_thu_tu() {
    let goc = goc_tam("lech");
    let mut man = ManScanCanon::moi(None, "", goc.clone(), KiemTra::mac_dinh());
    man.lo = Some(Lo::moi_trong(&goc, HoSoQuet::mac_dinh()).unwrap());
    let anh = |so: u32| -> Result<crate::chuc_nang::scan_canon::core::trang::KetQuaTrang, String> { Err(format!("không xử lý {so}")) };
    for so in [3u32, 1, 2] {
        man.them_trang(so, Path::new(&format!("/x/p{so:06}.jpg")), MatTrang::Truoc, anh(so));
    }
    let ten: Vec<&str> = man.lo.as_ref().unwrap().trang.iter().map(|t| t.tep.as_str()).collect();
    assert_eq!(ten, ["p000001.jpg", "p000002.jpg", "p000003.jpg"]);
    assert!(man.canh_bao.is_some(), "ảnh lỗi vẫn giữ trang và báo cảnh báo");
    // Cùng một trang đến hai lần chỉ tính một
    man.them_trang(2, Path::new("/x/p000002.jpg"), MatTrang::Truoc, anh(2));
    assert_eq!(man.lo.as_ref().unwrap().trang.len(), 3);
    let _ = std::fs::remove_dir_all(&goc);
}

#[test]
fn ho_so_tu_cau_hinh_hong_thi_dung_ho_so_co_san() {
    assert_eq!(doc_ds_ho_so("").len(), 1);
    assert_eq!(doc_ds_ho_so("khong phai json").len(), 1);
    assert_eq!(doc_ds_ho_so("[]").len(), 1);
    let ds = doc_ds_ho_so(r#"[{"ten":"A","dpi":200,"mau":"Xam"},{"ten":"B","mau":"DenTrang"}]"#);
    assert_eq!((ds.len(), ds[0].dpi, ds[0].mau), (2, 200, Mau::Mau), "hồ sơ cũ lưu Xám chuyển thành Màu");
    assert_eq!(ten_the(&ds[0]), "Màu 200 dpi · 2 mặt");
    assert_eq!(ten_the(&ds[1]), "Đen trắng 300 dpi · 2 mặt");
    assert_eq!(ten_the(&HoSoQuet::mac_dinh()), "Màu 300 dpi · 2 mặt");
}

#[test]
fn chi_so_to_va_to_ke_tiep() {
    let t = |so: u32, mat, lan| TrangLo::moi(format!("p{so:06}.jpg"), mat, LoaiMay::NoiDung, lan);
    use MatTrang::{Sau, Truoc};
    let ds = vec![t(1, Truoc, 1), t(2, Sau, 1), t(3, Truoc, 1), t(4, Sau, 1), t(5, Truoc, 2)];
    assert_eq!(chi_so_to(&ds), [1, 1, 2, 2, 3]);
    assert_eq!(to_ke_tiep(&ds), 3, "mặt sau của tờ 3 chưa tới");
    assert_eq!(to_ke_tiep(&ds[..4]), 3, "tờ 2 đủ hai mặt: tờ kế là 3");
    assert_eq!(to_ke_tiep(&[]), 1);
    // Một mặt: mọi trang là "trước", mỗi trang một tờ
    let mot = vec![t(1, Truoc, 1), t(2, Truoc, 1)];
    assert_eq!(chi_so_to(&mot), [1, 2]);
    assert_eq!(to_ke_tiep(&mot), 3);
}

/// Đo thời gian vẽ khi lô lớn: `cargo test --release -- --ignored do_khung_hinh`.
#[test]
#[ignore = "đo hiệu năng, chạy tay"]
fn do_khung_hinh_luoi_1000_trang() {
    let goc = goc_tam("do");
    let mut h = dung(None, &goc);
    let mut lo = Lo::moi_trong(&goc, HoSoQuet::mac_dinh()).unwrap();
    for so in 1..=1000u32 {
        lo.them_trang(TrangLo::moi(crate::chuc_nang::scan_canon::core::may_quet::ten_tep_trang(so), if so % 2 == 1 { MatTrang::Truoc } else { MatTrang::Sau }, LoaiMay::NoiDung, 1 + so / 300));
    }
    for so in 1..=1000u32 {
        let mut du_lieu = vec![230u8; 117 * 165];
        du_lieu[(so as usize * 7) % (117 * 165)] = 10;
        h.state_mut().man.anh.insert(so, Anh { rong: 117, cao: 165, kenh: 1, du_lieu });
    }
    h.state_mut().man.lo = Some(lo);
    h.run();
    let t0 = Instant::now();
    for _ in 0..30 {
        h.step();
    }
    let ms = t0.elapsed().as_secs_f64() * 1000.0 / 30.0;
    eprintln!("khung hình: {ms:.2} ms; texture: {}", h.state().man.luoi.tex.so_luong());
    assert!(ms <= 16.0, "khung hình {ms:.1} ms vượt 16 ms");
    let _ = std::fs::remove_dir_all(&goc);
}

// ---- Tùy chỉnh và nơi lưu ở màn đầu ----

/// Bấm widget theo vai trò và nhãn như người dùng: chuột tới (một khung hình) rồi mới nhấn.
fn bam_vai_tro(h: &mut egui_kittest::Harness<'static, Th>, vai_tro: Role, nhan: &str) {
    h.get_by_role_and_label(vai_tro, nhan).hover();
    h.step();
    h.get_by_role_and_label(vai_tro, nhan).click();
    h.step();
    h.step();
}

/// Mở ô chọn `nhan` rồi chọn mục `muc`.
fn chon_o(h: &mut egui_kittest::Harness<'static, Th>, nhan: &str, muc: &str) {
    h.get_by_role_and_label(Role::ComboBox, nhan).hover();
    h.step();
    h.get_by_role_and_label(Role::ComboBox, nhan).click();
    h.step();
    h.step();
    bam_nhan(h, muc);
    h.step();
    h.step();
}

fn ho_so_trong_cau_hinh(h: &egui_kittest::Harness<'static, Th>) -> HoSoQuet {
    doc_ds_ho_so(&h.state().cfg.ho_so_json).remove(0)
}

/// Mã và tên kho thử trong danh sách chung.
const MA_KHO: &str = "k1";
const TEN_KHO: &str = "RustFS thu";

/// Kho RustFS / MinIO thử trỏ vào máy chủ giả.
fn kho_thu(may_chu: &MayChuGia) -> KhoDangNhap {
    KhoDangNhap { ma: MA_KHO.into(), ten: TEN_KHO.into(), loai: LoaiLuuTru::MinIo, dia_chi: may_chu.dia_chi(), khong_liet_ke_bucket: false, lan_cuoi: None, goi_y_khoa: String::new() }
}

/// Đăng nhập kho thử (khoá vào kho bí mật giả, kho vào danh sách chung) và chưa chọn nơi lưu.
fn dang_nhap_kho_thu(h: &mut egui_kittest::Harness<'static, Th>, may_chu: &MayChuGia) -> Arc<KhoBoNho> {
    let kho = Arc::new(KhoBoNho::default());
    bi_mat::luu_truy_cap_ma(&*kho, MA_KHO, "AKIAEXAMPLE", "SECRET-KHONG-DUOC-LO").unwrap();
    h.state_mut().kho = vec![kho_thu(may_chu)];
    h.state_mut().man.kho_bi_mat = kho.clone();
    h.state_mut().man.nghi_thu_lai = Duration::from_millis(1);
    kho
}

/// Đặt nơi lưu là kho thử trỏ vào máy chủ giả (bucket "kho", thư mục "quet/") và cho khoá vào kho giả.
fn dat_may_chu(h: &mut egui_kittest::Harness<'static, Th>, may_chu: &MayChuGia) -> Arc<KhoBoNho> {
    let kho = dang_nhap_kho_thu(h, may_chu);
    let c = CauHinhLuuTru { loai: LoaiLuuTru::MinIo, thu_muc: CauHinhLuuTru::doc_json(&h.state().cfg.luu_tru_json).thu_muc, kho_ma: MA_KHO.into(), vi_tri: ViTriKho { bucket: "kho".into(), tien_to: "quet/".into(), vung: "us-east-1".into() }, ..Default::default() };
    h.state_mut().cfg.luu_tru_json = c.ghi_json();
    // Đổi đích thì màn đầu tự kiểm lại nơi lưu: chờ xong rồi bỏ các yêu cầu đó để test đếm đúng việc mình bấm
    h.step();
    cho_thay_may(h);
    may_chu.yeu_cau.lock().unwrap().clear();
    kho
}

/// Số yêu cầu tải PDF tới máy chủ giả, không tính file thử của lượt kiểm tra nơi lưu.
fn so_yeu_cau_tai_len(may_chu: &MayChuGia) -> usize {
    may_chu.yeu_cau.lock().unwrap().iter().filter(|y| !y.duong_dan.contains(".sohoa-sm-kiem-tra")).count()
}

#[test]
fn tuy_chinh_mac_dinh_ghi_vao_cau_hinh_va_xam_bi_an() {
    let goc = goc_tam("tuy_chinh");
    let mut h = dung(Some(MayTheoLuot::moi(vec![(3, None, 0)])), &goc);
    cho_thay_may(&mut h);
    let md = HoSoQuet::mac_dinh();
    assert_eq!((md.dpi, md.jpeg_q, md.mat, md.mau), (300, 100, Mat::HaiMat, Mau::Mau), "mặc định: 300 dpi, JPEG 100, 2 mặt, màu");
    assert_eq!(h.state().man.ho_so_chon().jpeg_q, 100);
    assert!(!bi_khoa(&h, Role::CheckBox, "2 mặt"), "máy chưa báo gì thì coi như có hai mặt");
    assert!(h.query_by_role_and_label(Role::RadioButton, "Xám").is_none());
    // Đổi màu, hai mặt: ghi vào cấu hình
    let (r_radio, r_quet) = (h.get_by_role_and_label(Role::RadioButton, "Đen trắng").rect(), h.get_by_role_and_label(Role::Button, "Quét").rect());
    assert!(!r_radio.intersects(r_quet), "các ô Tùy chỉnh không đè lên nút Quét");
    bam_vai_tro(&mut h, Role::RadioButton, "Đen trắng");
    assert_eq!(h.state().man.ho_so_chon().mau, Mau::DenTrang);
    assert_eq!(ho_so_trong_cau_hinh(&h).mau, Mau::DenTrang, "đã ghi vào cấu hình");
    bam_vai_tro(&mut h, Role::CheckBox, "2 mặt");
    assert_eq!(ho_so_trong_cau_hinh(&h).mat, Mat::MotMat);
    bam_vai_tro(&mut h, Role::RadioButton, "Màu");
    assert_eq!(ho_so_trong_cau_hinh(&h).mau, Mau::Mau);
    // Độ phân giải
    chon_o(&mut h, "Độ phân giải", "600 dpi");
    assert_eq!(ho_so_trong_cau_hinh(&h).dpi, 600);
    let _ = std::fs::remove_dir_all(&goc);
}

/// Máy không quét được hai mặt.
struct MayMotMat(Arc<dyn MayQuet>);

impl MayQuet for MayMotMat {
    fn liet_ke(&self) -> Result<Vec<ThietBi>, LoiQuet> {
        self.0.liet_ke()
    }
    fn lenh_con(&self, tb: &ThietBi, ch: &CauHinhQuet, thu_muc: &Path, so_dau: u32) -> Result<LenhCon, LoiQuet> {
        self.0.lenh_con(tb, ch, thu_muc, so_dau)
    }
    fn ho_tro_hai_mat(&self, _: &ThietBi) -> Option<bool> {
        Some(false)
    }
    fn doc_dong(&self, dong: &str) -> Option<SuKienQuet> {
        self.0.doc_dong(dong)
    }
}

#[test]
fn may_khong_co_hai_mat_khoa_o_2_mat_o_trang_thai_tat_va_quet_mot_mat() {
    let goc = goc_tam("mot_mat");
    let mut h = dung(Some(Arc::new(MayMotMat(MayTheoLuot::moi(vec![(2, None, 0)])))), &goc);
    cho_thay_may(&mut h);
    assert!(bi_khoa(&h, Role::CheckBox, "2 mặt"));
    assert_eq!(h.state().man.ho_so_chon().mat, Mat::HaiMat, "lựa chọn đã lưu không bị đổi");
    h.get_by_role_and_label(Role::Button, "Quét").click();
    cho(&mut h, |t| t.man.lo.as_ref().is_some_and(|l| l.trang.len() == 2) && t.man.phien.is_none());
    assert_eq!(h.state().man.lo.as_ref().unwrap().ho_so.mat, Mat::MotMat, "quét một mặt vì máy không hỗ trợ");
    let _ = std::fs::remove_dir_all(&goc);
}

/// Chụp màn đầu tự kiểm xong và hộp "Chưa sẵn sàng quét": `DEMA4_ANH=<thư mục> cargo test --release chup_man_dau_v3 -- --ignored`.
#[test]
#[ignore = "cần GPU"]
fn chup_man_dau_v3() {
    let Some(anh) = std::env::var_os("DEMA4_ANH") else { return };
    let anh = PathBuf::from(anh);
    std::fs::create_dir_all(&anh).unwrap();
    let luu = |h: &mut egui_kittest::Harness<'static, Th>, ten: &str| {
        for _ in 0..4 {
            h.step();
            std::thread::sleep(Duration::from_millis(30));
        }
        h.render().unwrap().save(anh.join(format!("{ten}.png"))).unwrap();
    };
    let goc = goc_tam("chup_v3");
    let mut h = dung_backend(Some(MayTheoLuot::moi(vec![(3, None, 0)])), "SANE", &goc, license_con_luot());
    cho_thay_may(&mut h);
    luu(&mut h, "v3-man-dau");
    h.state_mut().man.dat_thu_muc_luu(goc.join("khong_co").display().to_string());
    cho_thay_may(&mut h);
    h.get_by_role_and_label(Role::Button, "Quét").click();
    luu(&mut h, "v3-chua-san-sang");
    let _ = std::fs::remove_dir_all(&goc);
}

/// Ở cả hai mẫu giao diện (Red Hat và Cổ điển): dòng "Lưu vào" có menu Ổ cứng / kho / đăng nhập; chọn kho mở hộp chọn nơi lưu.
#[test]
fn chon_noi_luu_menu_co_o_cung_kho_va_dang_nhap_chon_kho_mo_hop_chon_thu_muc() {
    use crate::chung::cau_hinh::MauGiaoDien;
    for mau in [MauGiaoDien::RedHat, MauGiaoDien::CoDien] {
        kiem_chon_noi_luu(mau);
    }
}

fn kiem_chon_noi_luu(mau: crate::chung::cau_hinh::MauGiaoDien) {
    let goc = goc_tam(&format!("noi_luu_{mau:?}"));
    let may_chu = MayChuGia::chay(kich_ban_chon_noi_luu());
    let mut h = dung_mau(Some(MayTheoLuot::moi(vec![(3, None, 0)])), &goc, mau);
    cho_thay_may(&mut h);
    h.get_by_label(goc.display().to_string().as_str());
    h.state_mut().man.dat_thu_muc_luu(String::new());
    h.step();
    h.step();
    h.get_by_label("Chưa chọn thư mục");
    h.get_by_role_and_label(Role::Button, "Chọn…");
    let _kho = dang_nhap_kho_thu(&mut h, &may_chu);
    h.step();
    // Menu: Ổ cứng, kho đã đăng nhập, + Đăng nhập kho…
    h.get_by_role_and_label(Role::ComboBox, "Lưu vào").hover();
    h.step();
    h.get_by_role_and_label(Role::ComboBox, "Lưu vào").click();
    h.step();
    h.step();
    for muc in ["Ổ cứng", TEN_KHO, "+ Đăng nhập kho…"] {
        assert!(h.query_all_by_label(muc).count() >= 1, "thiếu mục {muc}");
    }
    // Chọn kho: mở hộp "Chọn nơi lưu"; huỷ thì nơi lưu không đổi
    bam_nhan(&mut h, TEN_KHO);
    cho(&mut h, |t| t.man.ten_hop_kho() == "noi_luu");
    h.step();
    assert!(h.query_all_by_label("Lưu vào thư mục này").count() >= 1, "hộp Chọn nơi lưu có nút xác nhận");
    assert_eq!(h.state().man.luu_tru.loai, LoaiLuuTru::OCung, "chưa xác nhận thì chưa đổi");
    bam_nut(&mut h, "Huỷ");
    // Hộp đóng ở khung hình sau cú bấm (một bước đôi khi chưa kịp xử lý): chờ đóng rồi mới khẳng định
    cho(&mut h, |t| t.man.ten_hop_kho().is_empty());
    assert_eq!(h.state().man.ten_hop_kho(), "");
    assert_eq!(h.state().man.luu_tru.loai, LoaiLuuTru::OCung);
    // Chọn lại, vào thư mục, xác nhận: ghi thử được thì lưu vào cấu hình
    chon_o(&mut h, "Lưu vào", TEN_KHO);
    cho(&mut h, |t| t.man.ten_hop_kho() == "noi_luu");
    cho_hop_san_sang(&mut h);
    bam_nut(&mut h, "Lưu vào thư mục này");
    cho(&mut h, |t| t.man.ten_hop_kho().is_empty());
    h.step();
    let luu = CauHinhLuuTru::doc_json(&h.state().cfg.luu_tru_json);
    assert_eq!((luu.loai, luu.kho_ma.as_str(), luu.vi_tri.bucket.as_str(), luu.vi_tri.tien_to.as_str()), (LoaiLuuTru::MinIo, MA_KHO, "kho", ""), "đã ghi vào cấu hình");
    h.get_by_label_contains("RustFS thu · s3://kho");
    h.get_by_role_and_label(Role::Button, "Chọn thư mục…");
    {
        let g = may_chu.yeu_cau.lock().unwrap();
        assert!(g.iter().any(|y| y.phuong_thuc == "PUT" && y.duong_dan == "/kho/.sohoa-sm-kiem-tra-ghi"), "ghi thử một đối tượng nhỏ trước khi nhận");
        assert!(g.iter().any(|y| y.phuong_thuc == "DELETE" && y.duong_dan == "/kho/.sohoa-sm-kiem-tra-ghi"), "rồi xoá nó");
    }
    // Về Ổ cứng
    chon_o(&mut h, "Lưu vào", "Ổ cứng");
    assert_eq!(h.state().man.luu_tru.loai, LoaiLuuTru::OCung);
    h.get_by_role_and_label(Role::Button, "Chọn…");
    // "+ Đăng nhập kho…" mở hộp đăng nhập
    chon_o(&mut h, "Lưu vào", "+ Đăng nhập kho…");
    assert_eq!(h.state().man.ten_hop_kho(), "dang_nhap");
    let _ = std::fs::remove_dir_all(&goc);
}

/// Máy chủ giả có một bucket "kho", gốc trống; PUT / DELETE nhận hết.
fn kich_ban_chon_noi_luu() -> KichBan {
    Arc::new(|y, _| {
        if y.phuong_thuc != "GET" {
            return (200, String::new());
        }
        if y.duong_dan == "/" {
            return (200, "<ListAllMyBucketsResult><Buckets><Bucket><Name>kho</Name></Bucket></Buckets></ListAllMyBucketsResult>".into());
        }
        (200, "<ListBucketResult><IsTruncated>false</IsTruncated></ListBucketResult>".into())
    })
}

/// Chờ hộp "Chọn nơi lưu" liệt kê xong (nút xác nhận bật).
fn cho_hop_san_sang(h: &mut egui_kittest::Harness<'static, Th>) {
    cho(h, |t| matches!(&t.man.hop_kho, Some(HopKhoSc::NoiLuu(d)) if d.san_sang()));
}

#[test]
fn chon_noi_luu_khong_ghi_duoc_thi_bao_loi_va_giu_hop() {
    let goc = goc_tam("noi_luu_403");
    let may_chu = MayChuGia::chay(Arc::new(|y, _| {
        if y.phuong_thuc == "PUT" {
            return (403, "<Error><Code>AccessDenied</Code></Error>".into());
        }
        if y.duong_dan == "/" {
            return (200, "<ListAllMyBucketsResult><Buckets><Bucket><Name>kho</Name></Bucket></Buckets></ListAllMyBucketsResult>".into());
        }
        (200, "<ListBucketResult><IsTruncated>false</IsTruncated></ListBucketResult>".into())
    }));
    let mut h = dung(Some(MayTheoLuot::moi(vec![(3, None, 0)])), &goc);
    cho_thay_may(&mut h);
    let _kho = dang_nhap_kho_thu(&mut h, &may_chu);
    h.step();
    chon_o(&mut h, "Lưu vào", TEN_KHO);
    cho(&mut h, |t| t.man.ten_hop_kho() == "noi_luu");
    cho_hop_san_sang(&mut h);
    bam_nut(&mut h, "Lưu vào thư mục này");
    cho(&mut h, |t| matches!(&t.man.hop_kho, Some(HopKhoSc::NoiLuu(d)) if d.loi().is_some()));
    h.step();
    h.get_by_label_contains("Không ghi được vào s3://kho");
    assert_eq!(h.state().man.ten_hop_kho(), "noi_luu", "lỗi thì không đóng hộp");
    assert_eq!(h.state().man.luu_tru.loai, LoaiLuuTru::OCung, "nơi lưu chưa đổi");
    assert!(!h.state().cfg.luu_tru_json.contains("SECRET-KHONG-DUOC-LO"));
    let _ = std::fs::remove_dir_all(&goc);
}

#[test]
fn kiem_tra_o_cung_bao_chua_chon_khong_ton_tai_va_ghi_duoc() {
    let goc = goc_tam("kt_o_cung");
    let mut h = dung(Some(MayTheoLuot::moi(vec![(3, None, 0)])), &goc);
    cho_thay_may(&mut h);
    h.state_mut().man.dat_thu_muc_luu(String::new());
    h.step();
    cho_thay_may(&mut h);
    h.get_by_label_contains("Chưa chọn thư mục lưu PDF.");
    bam_nut(&mut h, "Kiểm tra nơi lưu");
    cho(&mut h, |t| t.man.ket_qua_kiem_tra_luu.is_some());
    h.get_by_label_contains("Chưa chọn thư mục lưu PDF.");
    for (thu_muc, mong) in [(goc.join("khong_co").display().to_string(), "Thư mục không tồn tại."), (goc.display().to_string(), "thư mục có thật")] {
        h.state_mut().man.dat_thu_muc_luu(thu_muc);
        h.step();
        cho_thay_may(&mut h);
        bam_nut(&mut h, "Kiểm tra nơi lưu");
        cho(&mut h, |t| t.man.ket_qua_kiem_tra_luu.is_some());
        h.get_by_label_contains(mong);
    }
    assert!(std::fs::read_dir(&goc).unwrap().filter_map(Result::ok).all(|e| !e.file_name().to_string_lossy().starts_with(".sohoa-sm-kiem-tra")), "file thử đã được xoá");
    let _ = std::fs::remove_dir_all(&goc);
}

#[test]
fn kiem_tra_may_chu_ket_noi_tot_va_sai_khoa_hien_mau_va_ly_do() {
    let goc = goc_tam("kt_minio");
    let ok = MayChuGia::chay(Arc::new(|_, _| (200, String::new())));
    let mut h = dung(Some(MayTheoLuot::moi(vec![(3, None, 0)])), &goc);
    cho_thay_may(&mut h);
    let _kho = dat_may_chu(&mut h, &ok);
    h.step();
    h.step();
    assert!(h.query_all_by_label_contains("s3://kho/quet").count() >= 1);
    bam_nut(&mut h, "Kiểm tra nơi lưu");
    cho(&mut h, |t| t.man.ket_qua_kiem_tra_luu.is_some());
    h.get_by_label_contains("Kết nối tốt · ghi được vào kho/quet/");
    assert_eq!(ok.so_yeu_cau(), 2, "ghi một file thử rồi xoá");
    // Đổi sang đích khác thì kết quả của đích trước biến mất
    chon_o(&mut h, "Lưu vào", "Ổ cứng");
    assert!(h.query_by_label_contains("ghi được vào kho/quet/").is_none());
    // Sai khoá: 403
    let hong = MayChuGia::chay(Arc::new(|_, _| (403, "<Error><Code>SignatureDoesNotMatch</Code></Error>".into())));
    let _kho = dat_may_chu(&mut h, &hong);
    h.step();
    h.step();
    bam_nut(&mut h, "Kiểm tra nơi lưu");
    cho(&mut h, |t| t.man.ket_qua_kiem_tra_luu.is_some());
    h.get_by_label_contains("Sai khoá truy cập");
    assert!(h.query_by_label_contains("ghi được vào").is_none());
    assert!(h.state().man.ket_qua_kiem_tra_luu.as_ref().is_some_and(|k| k.ket_qua.is_err()));
    // Thiếu bucket
    let thieu = MayChuGia::chay(Arc::new(|_, _| (404, "<Error><Code>NoSuchBucket</Code></Error>".into())));
    let _kho = dat_may_chu(&mut h, &thieu);
    h.step();
    h.step();
    bam_nut(&mut h, "Kiểm tra nơi lưu");
    cho(&mut h, |t| t.man.ket_qua_kiem_tra_luu.is_some());
    h.get_by_label_contains("Không có bucket này");
    // Chưa có khoá trong kho: báo ngay, không gửi gì
    h.state_mut().man.kho_bi_mat = Arc::new(KhoBoNho::default());
    h.state_mut().man.ket_qua_kiem_tra_luu = None;
    h.step();
    let truoc = thieu.so_yeu_cau();
    bam_nut(&mut h, "Kiểm tra nơi lưu");
    h.step();
    h.get_by_label_contains("Chưa có khoá truy cập của kho RustFS thu");
    assert_eq!(thieu.so_yeu_cau(), truoc);
    let _ = std::fs::remove_dir_all(&goc);
}

/// Mở hộp Lưu của lô duyệt và bấm "Lưu 2 PDF".
fn luu_hai_pdf(h: &mut egui_kittest::Harness<'static, Th>) {
    h.state_mut().man.lam_duyet(duyet::ViecDuyet::GiuHet);
    h.get_by_role_and_label(Role::Button, "Lưu… (2 PDF)").click();
    h.step();
    h.step();
    h.step();
    bam_nut(h, "Lưu 2 PDF");
}

#[test]
fn luu_len_may_chu_ghi_pdf_o_may_truoc_roi_tai_len_tung_file_va_khong_lo_khoa() {
    let goc = goc_tam("luu_len");
    let dich = goc.join("ra");
    dung_lo_duyet(&goc, &dich, false);
    let may_chu = MayChuGia::chay(Arc::new(|_, _| (200, String::new())));
    let mut h = dung(Some(MayTheoLuot::moi(vec![(3, None, 0)])), &goc);
    dat_thu_muc_luu(&mut h, &dich);
    let kho = dat_may_chu(&mut h, &may_chu);
    mo_lo_duyet(&mut h);
    h.state_mut().man.lam_duyet(duyet::ViecDuyet::GiuHet);
    h.get_by_role_and_label(Role::Button, "Lưu… (2 PDF)").click();
    h.step();
    h.step();
    h.step();
    h.get_by_label_contains("RustFS thu · s3://kho/quet — tải sau khi lưu xong");
    bam_nut(&mut h, "Lưu 2 PDF");
    cho(&mut h, |t| t.man.man_dau() && t.man.xuat.is_none() && t.man.tai_len.is_none() && t.man.tai_len_loi.is_none());
    let pdf = pdf_trong(&dich);
    assert_eq!(pdf.len(), 2, "bản trên máy được giữ");
    let g = may_chu.yeu_cau.lock().unwrap();
    // Về màn đầu, nơi lưu tự kiểm lại bằng file thử: không tính vào các lần tải PDF
    let duong: Vec<&str> = g.iter().map(|y| y.duong_dan.as_str()).filter(|d| !d.contains(".sohoa-sm-kiem-tra")).collect();
    assert_eq!(duong, ["/kho/quet/scan_0001.pdf", "/kho/quet/scan_0002.pdf"]);
    assert!(g.iter().filter(|y| !y.duong_dan.contains(".sohoa-sm-kiem-tra")).all(|y| y.phuong_thuc == "PUT" && y.than.starts_with(b"%PDF")));
    assert_eq!(g[0].than, std::fs::read(&pdf[0]).unwrap(), "nội dung tải lên đúng bằng file trên máy");
    drop(g);
    let cfg = &h.state().cfg;
    assert!(![&cfg.luu_tru_json, &cfg.ho_so_json].iter().any(|j| j.contains("SECRET-KHONG-DUOC-LO") || j.contains("AKIAEXAMPLE")), "khoá chỉ nằm trong kho bí mật");
    assert_eq!(kho.so_muc(), 2);
    let _ = std::fs::remove_dir_all(&goc);
}

#[test]
fn tai_len_loi_giu_pdf_tren_may_hien_hop_thu_lai_va_boc_tach_cho_den_khi_xong() {
    let goc = goc_tam("tai_loi");
    let dich = goc.join("ra");
    dung_lo_duyet(&goc, &dich, true);
    let tot = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let tot2 = tot.clone();
    let kich_ban: KichBan = Arc::new(move |_, _| {
        if tot2.load(std::sync::atomic::Ordering::SeqCst) { (200, String::new()) } else { (403, "<Error><Code>SignatureDoesNotMatch</Code></Error>".into()) }
    });
    let may_chu = MayChuGia::chay(kich_ban);
    let mut h = dung(Some(MayTheoLuot::moi(vec![(3, None, 0)])), &goc);
    dat_thu_muc_luu(&mut h, &dich);
    dat_may_chu(&mut h, &may_chu);
    mo_lo_duyet(&mut h);
    luu_hai_pdf(&mut h);
    cho(&mut h, |t| t.man.tai_len_loi.is_some());
    h.get_by_label("Chưa tải lên được");
    h.get_by_label_contains("Đã tải 0 PDF lên RustFS thu · kho/quet/; còn 2 PDF chưa lên.");
    h.get_by_label_contains("scan_0001.pdf — Sai khoá truy cập");
    h.get_by_role_and_label(Role::Button, "Thử lại tải lên");
    assert_eq!(pdf_trong(&dich).len(), 2, "PDF vẫn nằm trên máy");
    assert!(h.state().man.mo_boc_tach.is_none(), "Bóc tách đợi tải lên xong");
    assert_eq!(so_yeu_cau_tai_len(&may_chu), 1, "sai khoá: một lần thử rồi dừng");
    // Sửa xong: thử lại tải đủ hai file
    tot.store(true, std::sync::atomic::Ordering::SeqCst);
    bam_nut(&mut h, "Thử lại tải lên");
    cho(&mut h, |t| t.man.tai_len.is_none() && t.man.tai_len_loi.is_none());
    assert_eq!(so_yeu_cau_tai_len(&may_chu), 3);
    let (thu_muc, files) = h.state().man.mo_boc_tach.clone().expect("giao Bóc tách sau khi tải lên xong");
    assert_eq!((thu_muc, files.len()), (dich.clone(), 2));
    assert!(files.iter().all(|f| f.exists()), "Bóc tách dùng bản trên máy");
    let _ = std::fs::remove_dir_all(&goc);
}

#[test]
fn dong_hop_tai_len_loi_van_giao_boc_tach_va_giu_file_tren_may() {
    let goc = goc_tam("tai_loi_dong");
    let dich = goc.join("ra");
    dung_lo_duyet(&goc, &dich, true);
    let may_chu = MayChuGia::chay(Arc::new(|_, _| (404, "<Error><Code>NoSuchBucket</Code></Error>".into())));
    let mut h = dung(Some(MayTheoLuot::moi(vec![(3, None, 0)])), &goc);
    dat_thu_muc_luu(&mut h, &dich);
    dat_may_chu(&mut h, &may_chu);
    mo_lo_duyet(&mut h);
    luu_hai_pdf(&mut h);
    cho(&mut h, |t| t.man.tai_len_loi.is_some());
    assert!(h.query_all_by_label_contains("Không có bucket này").count() >= 1);
    bam_nut(&mut h, "Đóng");
    h.step();
    h.step();
    assert!(h.state().man.tai_len_loi.is_none());
    assert!(h.state().man.mo_boc_tach.is_some() && pdf_trong(&dich).len() == 2);
    let _ = std::fs::remove_dir_all(&goc);
}

#[test]
fn luu_len_may_chu_chua_co_khoa_bao_truoc_khi_ghi_pdf() {
    let goc = goc_tam("luu_thieu_khoa");
    let dich = goc.join("ra");
    dung_lo_duyet(&goc, &dich, false);
    let may_chu = MayChuGia::chay(Arc::new(|_, _| (200, String::new())));
    let mut h = dung(Some(MayTheoLuot::moi(vec![(3, None, 0)])), &goc);
    dat_thu_muc_luu(&mut h, &dich);
    dat_may_chu(&mut h, &may_chu);
    h.state_mut().man.kho_bi_mat = Arc::new(KhoBoNho::default());
    mo_lo_duyet(&mut h);
    luu_hai_pdf(&mut h);
    h.step();
    h.step();
    h.get_by_label("Không lưu được");
    h.get_by_label_contains("Chưa có khoá truy cập của kho RustFS thu");
    assert!(pdf_trong(&dich).is_empty() && h.state().man.xuat.is_none(), "chưa ghi gì khi chưa đủ cấu hình");
    assert_eq!(may_chu.so_yeu_cau(), 0);
    let _ = std::fs::remove_dir_all(&goc);
}

/// Chụp màn đầu (Máy scan, Tùy chỉnh, Lưu vào): `DEMA4_ANH=<thư mục> cargo test --release chup_man_dau_tuy_chinh -- --ignored`.
#[test]
#[ignore = "cần GPU"]
fn chup_man_dau_tuy_chinh() {
    let Some(anh) = std::env::var_os("DEMA4_ANH") else { return };
    let anh = PathBuf::from(anh);
    std::fs::create_dir_all(&anh).unwrap();
    let luu = |h: &mut egui_kittest::Harness<'static, Th>, ten: &str| {
        for _ in 0..4 {
            h.step();
            std::thread::sleep(Duration::from_millis(30));
        }
        h.render().unwrap().save(anh.join(format!("{ten}.png"))).unwrap();
    };
    // Mặc định: ổ cứng, chưa chọn thư mục
    let goc = goc_tam("chup_d1");
    let mut h = dung(Some(MayTheoLuot::moi(vec![(3, None, 0)])), &goc);
    cho_thay_may(&mut h);
    luu(&mut h, "man-dau-o-cung");
    for rong in [1366.0, 1200.0, 1000.0] {
        h.set_size(egui::vec2(rong, 760.0));
        luu(&mut h, &format!("man-dau-rong-{rong}"));
    }
    h.set_size(egui::vec2(1600.0, 870.0));
    h.step();
    // Ổ cứng đã chọn thư mục và kiểm tra tốt
    h.state_mut().man.dat_thu_muc_luu(goc.display().to_string());
    h.step();
    h.step();
    bam_nut(&mut h, "Kiểm tra nơi lưu");
    cho(&mut h, |t| t.man.ket_qua_kiem_tra_luu.is_some());
    luu(&mut h, "man-dau-o-cung-kiem-tra");
    // Danh sách nơi lưu mở
    h.get_by_role_and_label(Role::ComboBox, "Lưu vào").hover();
    h.step();
    h.get_by_role_and_label(Role::ComboBox, "Lưu vào").click();
    h.step();
    luu(&mut h, "man-dau-chon-noi-luu");
    bam_nhan(&mut h, "Ổ cứng");
    h.step();
    // MinIO đã cấu hình, kiểm tra kết nối tốt
    let may_chu = MayChuGia::chay(Arc::new(|_, _| (200, String::new())));
    let _kho = dat_may_chu(&mut h, &may_chu);
    h.step();
    h.step();
    bam_nut(&mut h, "Kiểm tra nơi lưu");
    cho(&mut h, |t| t.man.ket_qua_kiem_tra_luu.is_some());
    luu(&mut h, "man-dau-minio-kiem-tra-tot");
    // Sai khoá
    let hong = MayChuGia::chay(Arc::new(|_, _| (403, "<Error><Code>SignatureDoesNotMatch</Code></Error>".into())));
    let _kho = dat_may_chu(&mut h, &hong);
    h.step();
    h.step();
    bam_nut(&mut h, "Kiểm tra nơi lưu");
    cho(&mut h, |t| t.man.ket_qua_kiem_tra_luu.is_some());
    luu(&mut h, "man-dau-minio-sai-khoa");
    // Máy không có hai mặt, đen trắng
    let goc2 = goc_tam("chup_d1_mot_mat");
    let mut h = dung(Some(Arc::new(MayMotMat(MayTheoLuot::moi(vec![(3, None, 0)])))), &goc2);
    cho_thay_may(&mut h);
    h.state_mut().man.sua_ho_so(|x| {
        x.mau = Mau::DenTrang;
        x.dpi = 300;
        x.jpeg_q = 85;
    });
    luu(&mut h, "man-dau-may-mot-mat");
    let _ = std::fs::remove_dir_all(&goc);
    let _ = std::fs::remove_dir_all(&goc2);
}

#[test]
fn thu_muc_luu_la_mot_gia_tri_chung_man_dau_va_cau_hinh_thay_nhau() {
    let goc = goc_tam("thu_muc_chung");
    let mut h = dung(Some(MayTheoLuot::moi(vec![(3, None, 0)])), &goc);
    cho_thay_may(&mut h);
    h.get_by_label(goc.display().to_string().as_str());
    // Sửa trong Cấu hình (ghi vào cấu hình): màn đầu hiện giá trị mới
    let moi = goc.join("moi");
    dat_thu_muc_luu(&mut h, &moi);
    h.step();
    h.step();
    h.get_by_label(moi.display().to_string().as_str());
    // Sửa ở màn đầu: cấu hình nhận giá trị mới, hồ sơ không giữ thư mục riêng
    let khac = goc.join("khac");
    h.state_mut().man.dat_thu_muc_luu(khac.display().to_string());
    h.step();
    h.step();
    assert_eq!(CauHinhLuuTru::doc_json(&h.state().cfg.luu_tru_json).thu_muc, khac.display().to_string());
    h.get_by_label(khac.display().to_string().as_str());
    let _ = std::fs::remove_dir_all(&goc);
}

#[test]
fn cau_hinh_cu_chua_co_thu_muc_o_noi_luu_lay_thu_muc_cua_ho_so_cu() {
    let goc = goc_tam("thu_muc_cu");
    let mut h = dung(Some(MayTheoLuot::moi(vec![(3, None, 0)])), &goc);
    let cu = goc.join("cu");
    h.state_mut().cfg.ho_so_json = serde_json::to_string(&[HoSoQuet { thu_muc_dich: cu.display().to_string(), ..HoSoQuet::mac_dinh() }]).unwrap();
    h.state_mut().cfg.luu_tru_json = String::new();
    h.step();
    h.step();
    cho_thay_may(&mut h);
    assert_eq!(CauHinhLuuTru::doc_json(&h.state().cfg.luu_tru_json).thu_muc, cu.display().to_string());
    h.get_by_label(cu.display().to_string().as_str());
    let _ = std::fs::remove_dir_all(&goc);
}

// ---- Hai mẫu giao diện ----

/// Ba hồ sơ quét cho cấu hình của harness: tên ngắn (đủ chỗ thành ba ô riêng ở màn đầu Cổ điển).
fn ba_ho_so(cfg: &mut CauHinhScanCanon) {
    let ds = [HoSoQuet { ten: "Màu 150 dpi".into(), dpi: 150, ..HoSoQuet::mac_dinh() }, HoSoQuet { ten: "Đen trắng 300 dpi".into(), mau: Mau::DenTrang, ..HoSoQuet::mac_dinh() }, HoSoQuet { ten: "Đất đai 400 dpi".into(), dpi: 400, ..HoSoQuet::mac_dinh() }];
    cfg.ho_so_json = serde_json::to_string(&ds).unwrap();
}

#[test]
fn co_dien_man_dau_co_hang_ho_so_mot_dong_cung_nut_quet() {
    use crate::chung::cau_hinh::MauGiaoDien;
    let goc = goc_tam("cd_ho_so");
    let mut h = dung_mau(Some(MayTheoLuot::moi(vec![(3, None, 0)])), &goc, MauGiaoDien::CoDien);
    ba_ho_so(&mut h.state_mut().cfg);
    cho_thay_may(&mut h);
    h.get_by_label("Máy:");
    h.get_by_label("Hồ sơ:");
    h.get_by_label("Lưu vào:");
    // Một dòng: ô hồ sơ, Tùy chỉnh… và Quét cùng tâm dọc, cùng cao
    let o_chon = h.get_by_role_and_label(Role::RadioButton, "Màu 150 dpi").rect();
    let o_khac = h.get_by_role_and_label(Role::RadioButton, "Đất đai 400 dpi").rect();
    let tuy_chinh = h.get_by_role_and_label(Role::Button, "Tùy chỉnh…").rect();
    let quet = h.get_by_role_and_label(Role::Button, "Quét").rect();
    for r in [o_khac, tuy_chinh, quet] {
        assert!((r.center().y - o_chon.center().y).abs() < 1.0 && (r.height() - o_chon.height()).abs() < 1.0, "cùng một dòng, cùng cao: {r:?} / {o_chon:?}");
    }
    assert!(o_chon.right() < o_khac.left() && o_khac.right() < tuy_chinh.left() && tuy_chinh.right() < quet.left(), "thứ tự trái → phải: hồ sơ, Tùy chỉnh…, Quét");
    // Các ô Tùy chỉnh nhập trực tiếp không còn ở màn đầu Cổ điển
    assert!(h.query_by_role_and_label(Role::ComboBox, "Độ phân giải").is_none() && h.query_by_role_and_label(Role::CheckBox, "2 mặt").is_none());
    // Hồ sơ đang chọn đánh dấu chọn; mặc định thông tin máy và nơi lưu vẫn còn
    assert_eq!(h.get_by_role_and_label(Role::RadioButton, "Màu 150 dpi").accesskit_node().toggled(), Some(egui::accesskit::Toggled::True));
    h.get_by_label_contains("Máy quét giả");
    h.get_by_role_and_label(Role::ComboBox, "Lưu vào");
    h.get_by_role_and_label(Role::Button, "Kiểm tra nơi lưu");
    let _ = std::fs::remove_dir_all(&goc);
}

#[test]
fn co_dien_chon_ho_so_doi_ho_so_dang_dung_va_tuy_chinh_mo_cau_hinh() {
    use crate::chung::cau_hinh::MauGiaoDien;
    let goc = goc_tam("cd_chon_ho_so");
    let mut h = dung_mau(Some(MayTheoLuot::moi(vec![(3, None, 0)])), &goc, MauGiaoDien::CoDien);
    ba_ho_so(&mut h.state_mut().cfg);
    cho_thay_may(&mut h);
    assert_eq!(h.state().man.chon_ho_so(), 0);
    bam_vai_tro(&mut h, Role::RadioButton, "Đất đai 400 dpi");
    assert_eq!(h.state().man.chon_ho_so(), 2);
    assert_eq!(h.state().man.ho_so_chon().dpi, 400);
    assert_eq!(h.get_by_role_and_label(Role::RadioButton, "Đất đai 400 dpi").accesskit_node().toggled(), Some(egui::accesskit::Toggled::True));
    assert_eq!(h.get_by_role_and_label(Role::RadioButton, "Màu 150 dpi").accesskit_node().toggled(), Some(egui::accesskit::Toggled::False));
    // Quét bằng hồ sơ vừa chọn
    h.get_by_role_and_label(Role::Button, "Quét").click();
    cho(&mut h, |t| t.man.lo.as_ref().is_some_and(|l| l.trang.len() == 3) && t.man.phien.is_none());
    assert_eq!(h.state().man.lo.as_ref().unwrap().ho_so.dpi, 400, "lượt quét dùng hồ sơ đã chọn");
    let _ = std::fs::remove_dir_all(&goc);

    let goc = goc_tam("cd_tuy_chinh");
    let mut h = dung_mau(Some(MayTheoLuot::moi(vec![(3, None, 0)])), &goc, MauGiaoDien::CoDien);
    cho_thay_may(&mut h);
    assert!(!h.state().man.mo_cau_hinh);
    bam_vai_tro(&mut h, Role::Button, "Tùy chỉnh…");
    assert!(h.state().man.mo_cau_hinh, "Tùy chỉnh… mở Cấu hình › Scan Canon");
    let _ = std::fs::remove_dir_all(&goc);
}

#[test]
fn co_dien_nhieu_ho_so_khong_du_cho_gom_vao_o_khac_va_ho_so_dang_chon_van_thay() {
    use crate::chung::cau_hinh::MauGiaoDien;
    let goc = goc_tam("cd_o_khac");
    let mut h = dung_mau(Some(MayTheoLuot::moi(vec![(3, None, 0)])), &goc, MauGiaoDien::CoDien);
    let ds: Vec<HoSoQuet> = (1..=12).map(|i| HoSoQuet { ten: format!("Hồ sơ số {i} màu 300 dpi hai mặt"), ..HoSoQuet::mac_dinh() }).collect();
    h.state_mut().cfg.ho_so_json = serde_json::to_string(&ds).unwrap();
    h.state_mut().cfg.ho_so_chon = 11;
    cho_thay_may(&mut h);
    // Hồ sơ thứ 12 bị gom nhưng đang chọn nên hiện tên ở ô gom; hồ sơ đầu vẫn là ô riêng
    h.get_by_role_and_label(Role::RadioButton, "Hồ sơ số 1 màu 300 dpi hai mặt");
    assert!(h.query_by_role_and_label(Role::RadioButton, "Hồ sơ số 12 màu 300 dpi hai mặt").is_none(), "tên đầy đủ nằm trong danh sách xổ");
    assert_eq!(h.get_by_role_and_label(Role::RadioButton, "Hồ sơ khác").accesskit_node().toggled(), Some(egui::accesskit::Toggled::True));
    let _ = std::fs::remove_dir_all(&goc);
}

#[test]
fn red_hat_man_dau_giu_hang_tuy_chinh_va_khong_co_o_ho_so() {
    let goc = goc_tam("rh_giu");
    let mut h = dung(Some(MayTheoLuot::moi(vec![(3, None, 0)])), &goc);
    cho_thay_may(&mut h);
    h.get_by_label("Tùy chỉnh:");
    h.get_by_role_and_label(Role::ComboBox, "Độ phân giải");
    assert!(h.query_by_role_and_label(Role::RadioButton, "Mặc định").is_none());
    let _ = std::fs::remove_dir_all(&goc);
}

#[test]
fn red_hat_man_quet_co_tab_chip_va_hop_luu_kieu_tam() {
    let goc = goc_tam("rh_quet");
    let dich = goc.join("ra");
    dung_lo_duyet(&goc, &dich, false);
    let mut h = dung(Some(MayTheoLuot::moi(vec![(3, None, 0)])), &goc);
    dat_thu_muc_luu(&mut h, &dich);
    mo_lo_duyet(&mut h);
    h.get_by_role_and_label(Role::Tab, "Tất cả (30)");
    h.get_by_role_and_label(Role::Tab, "Nghi trắng (11)");
    h.get_by_role_and_label(Role::Button, "Dừng");
    h.get_by_role_and_label(Role::Button, "Bỏ lô…");
    h.get_by_role_and_label(Role::RadioButton, "Mỗi lần nạp = 1 PDF");
    // Đổi cách chia ở đầu lưới ghi vào lô
    bam_vai_tro(&mut h, Role::RadioButton, "Gộp đến khi Lưu");
    assert_eq!(h.state().man.lo.as_ref().unwrap().ho_so.chia, ChiaFile::GopToiKhiLuu);
    // Lưu… mở hộp xác nhận; trống thư mục thì báo, Huỷ đóng không ghi gì
    h.state_mut().man.lam_duyet(duyet::ViecDuyet::GiuHet);
    bam_vai_tro(&mut h, Role::Button, "Lưu… (1 PDF)");
    h.run_steps(3);
    h.get_by_label("Lưu PDF");
    h.get_by_role_and_label(Role::Button, "Lưu 1 PDF");
    bam_vai_tro(&mut h, Role::Button, "Huỷ");
    h.run_steps(3);
    assert!(h.query_by_label("Lưu PDF").is_none());
    assert!(!dich.exists() || pdf_trong(&dich).is_empty(), "Huỷ thì không ghi gì");
    let _ = std::fs::remove_dir_all(&goc);
}

/// Chụp màn đầu Cổ điển, màn quét và hộp Lưu Red Hat: `DEMA4_ANH=<thư mục> cargo test --release chup_scan_canon_hai_mau -- --ignored`.
#[test]
#[ignore = "cần GPU"]
fn chup_scan_canon_hai_mau() {
    use crate::chung::cau_hinh::MauGiaoDien;
    let Some(anh) = std::env::var_os("DEMA4_ANH") else { return };
    let anh = PathBuf::from(anh);
    std::fs::create_dir_all(&anh).unwrap();
    let luu = |h: &mut egui_kittest::Harness<'static, Th>, ten: &str| {
        for _ in 0..5 {
            h.step();
            std::thread::sleep(Duration::from_millis(30));
        }
        h.render().unwrap().save(anh.join(format!("{ten}.png"))).unwrap();
    };
    // Cổ điển: màn đầu với ba hồ sơ, rồi cửa sổ hẹp để gom hồ sơ
    let goc = goc_tam("chup_cd");
    let mut h = dung_mau(Some(MayTheoLuot::moi(vec![(3, None, 0)])), &goc, MauGiaoDien::CoDien);
    h.set_size(egui::vec2(1100.0, 700.0));
    ba_ho_so(&mut h.state_mut().cfg);
    cho_thay_may(&mut h);
    luu(&mut h, "cd-man-dau");
    let dai = [HoSoQuet { ten: "Màu 300 dpi · 2 mặt".into(), ..HoSoQuet::mac_dinh() }, HoSoQuet { ten: "Đen trắng 300 dpi · 2 mặt".into(), mau: Mau::DenTrang, ..HoSoQuet::mac_dinh() }, HoSoQuet { ten: "Hồ sơ đất đai 400 dpi".into(), dpi: 400, ..HoSoQuet::mac_dinh() }];
    h.state_mut().cfg.ho_so_json = serde_json::to_string(&dai).unwrap();
    luu(&mut h, "cd-man-dau-ho-so-dai");
    h.set_size(egui::vec2(760.0, 700.0));
    luu(&mut h, "cd-man-dau-hep");
    let _ = std::fs::remove_dir_all(&goc);
    // Red Hat: màn quét có lỗi, duyệt, hộp Lưu
    for (ma, mau) in [("rh", MauGiaoDien::RedHat), ("cd", MauGiaoDien::CoDien)] {
        let goc = goc_tam("chup_quet_mau");
        let dich = goc.join("ra");
        dung_lo_duyet(&goc, &dich, false);
        let mut h = dung_mau(Some(MayTheoLuot::moi(vec![(3, None, 0)])), &goc, mau);
        h.set_size(egui::vec2(1440.0, 800.0));
        dat_thu_muc_luu(&mut h, &dich);
        mo_lo_duyet(&mut h);
        luu(&mut h, &format!("{ma}-man-quet"));
        h.state_mut().man.thu_chon_tab_nghi();
        luu(&mut h, &format!("{ma}-man-quet-nghi"));
        h.state_mut().man.thu_dat_loi(LoiQuet::KetGiay);
        luu(&mut h, &format!("{ma}-man-quet-loi"));
        h.state_mut().man.loi = None;
        h.state_mut().man.lam_duyet(duyet::ViecDuyet::GiuHet);
        h.state_mut().man.mo_luu();
        luu(&mut h, &format!("{ma}-hop-luu"));
        let _ = std::fs::remove_dir_all(&goc);
    }
}
