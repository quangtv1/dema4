//! Kiểm thử giao diện Scan Canon bằng máy quét giả (tiến trình con là chính file test này).

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT, Queryable};

use super::*;
use crate::chuc_nang::scan_canon::loi::gia::{self, MayQuetGia};
use crate::chuc_nang::scan_canon::loi::giao_thuc;
use crate::chuc_nang::scan_canon::loi::lo::Nhan;
use crate::chuc_nang::scan_canon::loi::may_quet::{CauHinhQuet, LenhCon, SuKienQuet};

struct Th {
    man: ManScanCanon,
    cfg: CauHinhScanCanon,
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

fn cfg_nho() -> CauHinhScanCanon {
    // 100 dpi cho ảnh giả nhỏ, chạy nhanh
    let mut h = HoSoQuet::mac_dinh();
    h.dpi = 150;
    CauHinhScanCanon { ho_so_json: serde_json::to_string(&[h]).unwrap(), ..Default::default() }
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
    let th = Th { man: ManScanCanon::moi(may, ten, goc.to_path_buf(), license), cfg: cfg_nho() };
    let mut da_cai = false;
    egui_kittest::Harness::builder().with_size(egui::vec2(1600.0, 870.0)).build_ui_state(
        move |ui, th: &mut Th| {
            if !std::mem::replace(&mut da_cai, true) {
                crate::giao_dien::chu_de::cai_giao_dien(ui.ctx());
            }
            crate::giao_dien::chan_trang::dat_thong_tin(ui.ctx(), crate::giao_dien::chan_trang::ThongTinMay { ten_pc: "PC".into(), mac: "AA".into(), ip: "1.2.3.4".into() });
            crate::giao_dien::lich_su_mo::dat_du_lieu(ui.ctx(), &[], &[]);
            th.man.ve(ui, &mut th.cfg);
        },
        th,
    )
}

/// Chạy khung hình tới khi `dk` đúng (tối đa 60 giây).
fn cho(h: &mut egui_kittest::Harness<'static, Th>, dk: impl Fn(&Th) -> bool) {
    let het = Instant::now() + Duration::from_secs(60);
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

fn cho_thay_may(h: &mut egui_kittest::Harness<'static, Th>) {
    cho(h, |t| matches!(t.man.ds_may, DsMay::Co(_) | DsMay::Loi(_)));
}

fn so_o(h: &egui_kittest::Harness<'static, Th>) -> usize {
    h.query_all_by_role(Role::ListItem).count()
}

#[test]
fn man_dau_co_may_ho_so_quet_cach_lam_va_thanh_dau() {
    let goc = goc_tam("d1");
    let mut h = dung(Some(MayTheoLuot::moi(vec![(3, None, 0)])), &goc);
    cho_thay_may(&mut h);
    h.get_by_label("Máy:");
    h.get_by_label("Hồ sơ:");
    h.get_by_label("Cách làm");
    h.get_by_label_contains("Máy quét giả");
    h.get_by_role_and_label(Role::RadioButton, "Màu 150 dpi · 2 mặt");
    h.get_by_role_and_label(Role::Button, "Quét");
    h.get_by_role_and_label(Role::Button, "Tìm lại");
    h.get_by_role_and_label(Role::Button, "Tùy chỉnh…");
    h.get_by_role_and_label(Role::Link, "Hướng dẫn");
    h.get_by_role_and_label(Role::Link, "Trang chủ");
    h.get_by_label_contains("Đã lưu gần đây");
    assert!(h.query_by_label("Đầu vào:").is_none(), "Scan Canon không có hàng Đầu vào");
    // Bấm "Tùy chỉnh…" báo mở Cấu hình
    h.get_by_role_and_label(Role::Button, "Tùy chỉnh…").click();
    h.step();
    assert!(std::mem::take(&mut h.state_mut().man.mo_cau_hinh));
    let _ = std::fs::remove_dir_all(&goc);
}

#[test]
fn man_dau_macos_khong_ho_tro_co_ghi_chu_va_khong_co_nut_quet() {
    let goc = goc_tam("macos");
    let mut h = dung(None, &goc);
    h.run();
    h.get_by_label_contains("chưa hỗ trợ trên macOS");
    assert!(h.query_by_role_and_label(Role::Button, "Quét").is_none());
    assert!(h.query_by_role_and_label(Role::Button, "Tìm lại").is_none());
    assert!(h.query_by_label("Hồ sơ:").is_none());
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

/// Máy có hai thiết bị; kiểm tra kết nối trả kết quả đặt trước sau `tre_kiem` ms.
pub(crate) struct MayHaiMay {
    ket_qua_kiem: Result<(), LoiQuet>,
    tre_liet_ke: u64,
    tre_kiem: u64,
}

impl MayQuet for MayHaiMay {
    fn liet_ke(&self) -> Result<Vec<ThietBi>, LoiQuet> {
        std::thread::sleep(Duration::from_millis(self.tre_liet_ke));
        Ok(vec![ThietBi { ma: "may:a".into(), ten: "Máy A".into() }, ThietBi { ma: "may:b".into(), ten: "Máy B".into() }])
    }
    fn kiem_tra_ket_noi(&self, _: &ThietBi) -> Result<(), LoiQuet> {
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
    Some(Arc::new(MayHaiMay { ket_qua_kiem, tre_liet_ke, tre_kiem }))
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
    h.get_by_label_contains("Máy A · máy giả · sẵn sàng");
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
    h.get_by_label_contains("Máy B · máy giả · sẵn sàng");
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
    h.get_by_label_contains("Kết nối tốt · ");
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
    assert!(h.query_by_label_contains("Kết nối tốt").is_none());
    // Đổi sang máy khác thì kết quả của máy trước không còn hiện
    h.state_mut().man.chon_may_cho_ho_so("may:b");
    h.step();
    assert!(h.query_by_label_contains("Máy quét không phản hồi.").is_none());
    let _ = std::fs::remove_dir_all(&goc);
}

#[test]
fn kiem_tra_ket_noi_khoa_nut_va_doi_chu_khi_dang_kiem_va_khi_dang_tim() {
    let goc = goc_tam("kt_ban");
    let mut h = dung(hai_may(Ok(()), 300, 600), &goc);
    // Đang tìm máy: ô máy, Tìm lại, Kiểm tra kết nối đều khoá
    h.step();
    h.step();
    h.get_by_label("Đang tìm máy quét…");
    assert!(bi_khoa(&h, Role::ComboBox, "Máy quét"));
    assert!(bi_khoa(&h, Role::Button, "Kiểm tra kết nối"));
    assert!(bi_khoa(&h, Role::Button, "Tìm lại"));
    cho_thay_may(&mut h);
    assert!(!bi_khoa(&h, Role::Button, "Kiểm tra kết nối"));
    bam_nut(&mut h, "Kiểm tra kết nối");
    h.step();
    h.step();
    assert!(h.state().man.dang_kiem_tra(), "kiểm ở luồng nền, giao diện không bị chặn");
    assert!(bi_khoa(&h, Role::Button, "Đang kiểm…"));
    assert!(bi_khoa(&h, Role::Button, "Tìm lại"));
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
    h.get_by_role_and_label(Role::Button, "Tìm lại");
    h.get_by_role_and_label(Role::Button, "Quét").click();
    h.run();
    assert!(h.state().man.lo.is_none(), "không có máy: bấm Quét không tạo lô");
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
            std::fs::write(lo.thu_muc.join(crate::chuc_nang::scan_canon::loi::may_quet::ten_tep_trang(so)), gia::sinh_jpeg(gia::kieu_trang(so), 100, Mau::Mau, 80).unwrap()).unwrap();
            lo.them_trang(TrangLo::moi(crate::chuc_nang::scan_canon::loi::may_quet::ten_tep_trang(so), if so % 2 == 1 { MatTrang::Truoc } else { MatTrang::Sau }, LoaiMay::NoiDung, 1));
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
    use crate::chuc_nang::scan_canon::loi::may_quet::ten_tep_trang;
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
    h.get_by_label_contains("30 trang quét · bỏ 11 trang Trắng (B) → 19 trang trong 2 PDF");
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
    let moi = HoSoQuet { ten: "Đất đai".into(), dpi: 200, mau: Mau::Xam, jpeg_q: 60, ..HoSoQuet::mac_dinh() };
    h.state_mut().cfg.ho_so_json = serde_json::to_string(&[HoSoQuet { dpi: 150, ..HoSoQuet::mac_dinh() }, moi.clone()]).unwrap();
    h.state_mut().cfg.ho_so_chon = 1;
    h.step();
    h.step();
    h.get_by_role_and_label(Role::Button, "Quét").click();
    cho(&mut h, |t| t.man.lo.as_ref().is_some_and(|l| l.trang.len() == 2) && t.man.phien.is_none());
    let lo = h.state().man.lo.as_ref().unwrap();
    assert_eq!((lo.ho_so.ten.as_str(), lo.ho_so.dpi, lo.ho_so.mau, lo.ho_so.jpeg_q), ("Đất đai", 200, Mau::Xam, 60));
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
    h.get_by_label("Lý do: Số lần dùng còn lại (");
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
    let anh = |so: u32| -> Result<crate::chuc_nang::scan_canon::loi::trang::KetQuaTrang, String> { Err(format!("không xử lý {so}")) };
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
    assert_eq!(doc_ds_ho_so("").len(), 2);
    assert_eq!(doc_ds_ho_so("khong phai json").len(), 2);
    assert_eq!(doc_ds_ho_so("[]").len(), 2);
    let ds = doc_ds_ho_so(r#"[{"ten":"A","dpi":200,"mau":"Xam"},{"ten":"B"}]"#);
    assert_eq!((ds.len(), ds[0].dpi, ds[0].mau), (2, 200, Mau::Xam));
    assert_eq!(ten_the(&ds[0]), "Xám 200 dpi · 2 mặt");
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
        lo.them_trang(TrangLo::moi(crate::chuc_nang::scan_canon::loi::may_quet::ten_tep_trang(so), if so % 2 == 1 { MatTrang::Truoc } else { MatTrang::Sau }, LoaiMay::NoiDung, 1 + so / 300));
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
