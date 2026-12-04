//! Ký số ở cấp app (Trang chủ, Gần đây, khoá menu khi đang chạy) và chụp ảnh màn Ký số với nguồn khoá giả (dữ liệu
//! mẫu trung tính) để đối chiếu với prototype.
//! Chụp: DEMA4_ANH=<thư mục ảnh> cargo test --release -- --ignored chup_ky_so

use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;

use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;

use super::*;
use crate::chuc_nang::ky_so::gui::tests::{muc, thu_muc, NguonGia, PIN_DUNG};
use crate::chuc_nang::ky_so::gui::vi_tri::tests::{pdf_thu, TrangThu};
use crate::chuc_nang::ky_so::gui::{ManKySo, TrangThaiFile};
use crate::chuc_nang::ky_so::core::cau_hinh::{CauHinhKySo, SignatureMode};
use crate::chuc_nang::ky_so::core::pdf::fixture;
use crate::chuc_nang::ky_so::core::pin::KhoPinBoNho;
use crate::giao_dien::gan_day::{ChucNang, MucGanDay, TinhTrang};

fn nguon_mau(co_chung_thu: bool) -> Arc<NguonGia> {
    let mut n = NguonGia::moi();
    if co_chung_thu {
        let tp = n.thumbprint();
        let mut hai = muc("UBND XÃ TÂN LẬP", "TOCHUC0002", true);
        hai.subject = "CN=UBND XÃ TÂN LẬP, T=Chứng thư tổ chức, O=UBND xã Tân Lập, L=Quảng Trị, C=VN".into();
        n.certs = vec![muc("NGUYỄN VĂN AN", &tp, true), hai, muc("TRẦN THỊ BÌNH", "HETHAN0001", false)];
    } else {
        n.certs.clear();
        n.chan_doan = vec!["Không nạp được thư viện token (PKCS#11) /Library/bit4id/pkcs11/libbit4xpki.dylib: bản driver này chỉ có cho máy Intel, máy này là Apple Silicon.".into()];
    }
    Arc::new(n)
}

/// Thư mục mẫu: 3 thư mục con, mỗi nơi vài PDF.
fn thu_muc_mau() -> PathBuf {
    // Mỗi lần gọi một thư mục riêng: các test chạy song song không xoá / ghi đè file của nhau
    static SO: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    thu_muc_mau_ten(&format!("chup{}", SO.fetch_add(1, Ordering::SeqCst)))
}

fn thu_muc_mau_ten(ten: &str) -> PathBuf {
    let d = thu_muc(ten);
    let goc = d.join("VanBan_DaTach_T11");
    let ten = [("HS_011", ["CV_101_UBND.pdf", "CV_102_UBND.pdf", "QD_31_QD-UBND.pdf"]), ("HS_012", ["QD_45_QD-UBND.pdf", "CV_123_UBND.pdf", "To_trinh_45-TTr.pdf"]), ("HS_013", ["QD_47_QD-UBND.pdf", "CV_130_UBND.pdf", "TB_08_TB-UBND.pdf"])];
    for (i, (thu, ds)) in ten.iter().enumerate() {
        for (j, f) in ds.iter().enumerate() {
            let p = goc.join(thu).join(f);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(&p, fixture(["table-xref.pdf", "xref-stream.pdf", "word-hybrid-xref.pdf"][(i + j) % 3])).unwrap();
        }
    }
    std::path::absolute(goc).unwrap()
}

fn gan_day_mau() -> Vec<MucGanDay> {
    let gio = crate::giao_dien::gan_day::bay_gio_ms();
    let m = |p: &str, chu: &str, xong, tong, loi, phut: u64| MucGanDay { luc: gio - phut * 60_000, ..MucGanDay::moi(ChucNang::KySo, p, TinhTrang { chu: chu.into(), xong, tong, loi }) };
    vec![
        m(r"D:\SoHoa\Lo_03\VanBan_DaTach_T11", "Đã ký 46/48 file · 1 lỗi", 46, 48, true, 12),
        m(r"D:\SoHoa\Lo_03\VanBan_DaTach_T11\HS_012\QD_45_QD-UBND.pdf", "Đã ký 1/1 file", 1, 1, false, 60),
        m(r"D:\SoHoa\Lo_03\HS_UBND_Xa_TanLap_tach", "Đã ký 120/120 file", 120, 120, false, 180),
        m(r"E:\Ban_giao\2026-11\To_trinh_12-TTr.pdf", "Đã ký 1/1 file", 1, 1, false, 60 * 24 * 4),
        m(r"D:\SoHoa\Lo_02_So_XayDung_tach", "Đã ký 18/40 file", 18, 40, false, 60 * 24 * 3),
    ]
}

fn dung_app(n: Arc<NguonGia>, tuy: impl FnOnce(&mut CauHinhKySo) + 'static) -> egui_kittest::Harness<'static, UngDungChinh> {
    dung_app_co(n, tuy, egui::vec2(1600.0, 900.0))
}

fn dung_app_co(n: Arc<NguonGia>, tuy: impl FnOnce(&mut CauHinhKySo) + 'static, co: egui::Vec2) -> egui_kittest::Harness<'static, UngDungChinh> {
    let kho = Arc::new(crate::chung::tram::KhoGia::moi(100));
    let kt = crate::chung::license::KiemTra::gia(kho);
    kt.mo_app();
    let _ = kt.moc().recv_timeout(Duration::from_secs(5));
    let mut cfg = crate::chung::cau_hinh::CauHinh::default();
    cfg.ky_so = CauHinhKySo { hien_thi: SignatureMode::Hidden, tsa: String::new(), ly_do: "Ban hành văn bản".into(), noi_ky: "Tân Lập, Quảng Trị".into(), song_song: 2, ..CauHinhKySo::default() };
    tuy(&mut cfg.ky_so);
    let mut cho = Some((n, cfg, kt));
    egui_kittest::Harness::builder().with_size(co).with_pixels_per_point(1.0).build_eframe(move |cc| {
        cai_giao_dien(&cc.egui_ctx);
        let (n, cfg, kt) = cho.take().expect("khởi tạo một lần");
        let mut ky_so = ManKySo::voi_nguon(n.clone(), Arc::new(KhoPinBoNho::default()), kt);
        ky_so.chay.thu_khong_tin_cay = true;
        ky_so.chay.chuoi_thu = vec![n.pki.ca.clone()];
        let mut app = UngDungChinh { man: Man::Ky, cfg, ky_so, trang_chu: crate::app::trang_chu::TrangChu::thu("192.168.1.25"), ..Default::default() };
        app.gan_day.ds = gan_day_mau();
        app.gan_day.mat = vec![false; 5];
        app
    })
}

fn chay(h: &mut egui_kittest::Harness<'_, UngDungChinh>, n: usize) {
    for _ in 0..n {
        h.run_steps(1);
        std::thread::sleep(Duration::from_millis(30));
    }
}

fn luu(h: &mut egui_kittest::Harness<'_, UngDungChinh>, anh: &std::path::Path, ten: &str) {
    h.render().unwrap().save(anh.join(format!("{ten}.png"))).unwrap();
}

/// File đang xem: 3 trang có nội dung để xem trước trang và khung chữ ký, vài file đã xong / lỗi.
fn chuan_bi_file_xem(h: &mut egui_kittest::Harness<'_, UngDungChinh>) {
        // Danh sách đọc ở luồng nền: chờ đủ 9 file của thư mục mẫu rồi mới sửa từng dòng
        cho(h, |a| a.ky_so.ds.len() >= 9);
        // File đang xem: 3 trang có nội dung để xem trước trang và khung chữ ký
        let m = &mut h.state_mut().ky_so;
        let van_ban = vec![TrangThu {
            rong: 595.0,
            cao: 842.0,
            xoay: 0,
            chu: vec![
                ("UBND XA TAN LAP", 70.0, 780.0),
                ("CONG HOA XA HOI CHU NGHIA VIET NAM", 250.0, 780.0),
                ("QUYET DINH SO 45/QD-UBND", 200.0, 700.0),
                ("Ve viec ban hanh quy che lam viec", 190.0, 680.0),
                ("Dieu 1. Ban hanh kem theo Quyet dinh nay Quy che lam viec.", 70.0, 620.0),
                ("Dieu 2. Quyet dinh nay co hieu luc ke tu ngay ky.", 70.0, 600.0),
                ("CHU TICH", 430.0, 200.0),
            ],
        }];
        let mut trang = van_ban;
        trang.push(TrangThu::a4());
        trang.push(TrangThu::a4());
        std::fs::write(&m.ds[3].f.duong_dan, pdf_thu(&trang)).unwrap();
        m.chay.xem = Some(3);
        m.ds[0].tt = TrangThaiFile::Xong;
        m.ds[0].chon = false;
        m.ds[1].tt = TrangThaiFile::Xong;
        m.ds[1].chon = false;
        m.ds[4].tt = TrangThaiFile::Loi("File có mật khẩu chủ, không cho sửa — bỏ qua".into());
        m.ds[5].f.so_chu_ky = 1;
}

/// Màn làm việc đang xem một file, ở cỡ cửa sổ `co`.
fn man_lam_viec_co(co: egui::Vec2) -> (egui_kittest::Harness<'static, UngDungChinh>, PathBuf) {
    man_lam_viec_voi(nguon_mau(true), co)
}

/// Chứng thư như kho Windows thật: CN là mã khoá dài liền, tên nhà cung cấp khoá dài, lý do không ký được dài.
fn nguon_chung_thu_dai() -> Arc<NguonGia> {
    let mut n = NguonGia::moi();
    let tp = n.thumbprint();
    let mut dai = Vec::new();
    for (i, cn) in ["te-8f3c2a1d-5e6b-4bc-b0ac-69725e167149", "te-1a2b3c4d-9e8f-4ad-a1b2-0c9d8e7f6a5b"].iter().enumerate() {
        let mut c = crate::chuc_nang::ky_so::gui::tests::muc(cn, &format!("DAI{i:07}"), false);
        c.key_provider = Some("Microsoft Software Key Storage Provider".into());
        c.reason = Some("Chứng thư không thuộc CA Ban Cơ yếu (chain không về Root G2) nên chữ ký bằng chứng thư này sẽ bị đánh giá là không hợp lệ".into());
        dai.push(c);
    }
    let mut dung = crate::chuc_nang::ky_so::gui::tests::muc("NGUYỄN VĂN AN", &tp, true);
    dung.key_provider = Some("Microsoft Smart Card Key Storage Provider".into());
    dai.push(dung);
    n.certs = dai;
    Arc::new(n)
}

fn man_lam_viec_voi(nguon: Arc<NguonGia>, co: egui::Vec2) -> (egui_kittest::Harness<'static, UngDungChinh>, PathBuf) {
    let mut h = dung_app_co(nguon, |c| c.hien_thi = SignatureMode::Text, co);
    chay(&mut h, 8);
    let goc = thu_muc_mau();
    h.state_mut().ky_so.mo_duong_dan(goc.clone());
    chay(&mut h, 30);
    chuan_bi_file_xem(&mut h);
    chay(&mut h, 25);
    (h, goc)
}

#[test]
#[ignore = "cần GPU"]
fn chup_ky_so_cua_so_nho() {
    let Some(anh) = std::env::var_os("DEMA4_ANH") else { return };
    let anh = PathBuf::from(anh);
    for (w, c) in [(1100.0, 720.0), (1600.0, 900.0), (800.0, 600.0)] {
        let (mut h, goc) = man_lam_viec_co(egui::vec2(w, c));
        luu(&mut h, &anh, &format!("ky-so-lam-{w}x{c}"));
        let _ = std::fs::remove_dir_all(goc.parent().unwrap());
    }
    // Chứng thư chữ dài như kho Windows thật, cửa sổ rộng và mặc định
    for (w, c) in [(1900.0, 1000.0), (1100.0, 720.0)] {
        let (mut h, goc) = man_lam_viec_voi(nguon_chung_thu_dai(), egui::vec2(w, c));
        luu(&mut h, &anh, &format!("ky-so-chung-thu-dai-{w}x{c}"));
        let _ = std::fs::remove_dir_all(goc.parent().unwrap());
    }
}

/// Mọi điều khiển của thanh công cụ và thẻ "Dấu và thông tin" đều hiện đủ, không đè lên nhau; trang xem không đè
/// lên cột phải.
fn kiem_bo_cuc(co: egui::Vec2) {
    let (h, goc) = man_lam_viec_co(co);
    let man = egui::Rect::from_min_size(egui::Pos2::ZERO, co);
    let the = h.get_by_label("Dấu và thông tin").rect();
    let le_phai = co.x - crate::chuc_nang::ky_so::gui::man_ky::rong_cot_phai(co.x);
    assert!(the.left() >= le_phai, "thẻ Dấu và thông tin nằm trong cột phải (từ {le_phai}): {the:?}");
    let xem = h.get_by_role_and_label(Role::Image, "Trang xem").rect();
    assert!(xem.right() <= le_phai, "trang xem không đè lên cột phải (từ {le_phai}): {xem:?}");
    // Không ô chọn nào của cột phải tràn quá mép cửa sổ (tràn làm cột bị đẩy lùi, vùng giữa đè lên thẻ)
    for o in h.query_all_by_role(Role::ComboBox).filter(|o| o.rect().left() >= le_phai) {
        assert!(o.rect().right() <= co.x - 12.0 + 0.5, "ô chọn tràn ra ngoài cột phải: {:?}", o.rect());
    }
    let cac: Vec<(&str, egui::Rect)> = ["Trang ký", "Vị trí dấu", "Áp dụng", "Thêm", "Reset"].iter().map(|t| (*t, h.get_by_label(t).rect())).collect();
    for (t, r) in &cac {
        assert!(man.contains_rect(*r), "{t} nằm trong cửa sổ {co:?}: {r:?}");
    }
    for (i, (ta, ra)) in cac.iter().enumerate() {
        for (tb, rb) in &cac[i + 1..] {
            assert!(!ra.intersects(*rb), "{ta} {ra:?} chồng lên {tb} {rb:?}");
        }
    }
    let _ = std::fs::remove_dir_all(goc.parent().unwrap());
}

/// Chữ dài trong thẻ chứng thư (mã khoá, tên nhà cung cấp, lý do) phải xuống hàng / cắt bớt trong popup "Sửa dấu
/// và kết nối", không tràn ra ngoài cửa sổ.
fn kiem_cot_phai_chu_dai(co: egui::Vec2) {
    let (mut h, goc) = man_lam_viec_voi(nguon_chung_thu_dai(), co);
    h.get_by_role_and_label(Role::Button, "Sửa dấu và kết nối…").click();
    chay(&mut h, 6);
    // Hai chứng thư không dùng được nằm trong mục "Chứng thư khác", mặc định thu gọn
    h.get_by_role_and_label(Role::Link, "Chứng thư khác (2)").click();
    chay(&mut h, 4);
    let the = h.get_by_label("Chứng thư số").rect();
    assert!(the.left() >= 0.0 && the.right() <= co.x, "tiêu đề Chứng thư số nằm trong cửa sổ: {the:?}");
    for ten in ["te-8f3c2a1d-5e6b-4bc-b0ac-69725e167149", "NGUYỄN VĂN AN"] {
        let r = h.get_by_role_and_label(Role::RadioButton, ten).rect();
        assert!(r.left() >= the.left() - 24.0 && r.right() <= co.x - 16.0, "thẻ {ten} nằm gọn trong popup (cửa sổ rộng {}): {r:?}", co.x);
    }
    let _ = std::fs::remove_dir_all(goc.parent().unwrap());
}

#[test]
fn chung_thu_chu_dai_khong_day_lech_cot_phai_cua_so_rong() {
    kiem_cot_phai_chu_dai(egui::vec2(2500.0, 1300.0));
}

#[test]
fn chung_thu_chu_dai_khong_day_lech_cot_phai_cua_so_mac_dinh() {
    kiem_cot_phai_chu_dai(egui::vec2(1100.0, 720.0));
}

#[test]
fn bo_cuc_ky_so_o_cua_so_mac_dinh_khong_che_chung_thu_va_thanh_vi_tri() {
    kiem_bo_cuc(egui::vec2(1100.0, 720.0));
}

#[test]
fn bo_cuc_ky_so_o_cua_so_nho_khong_che_chung_thu_va_thanh_vi_tri() {
    kiem_bo_cuc(egui::vec2(800.0, 600.0));
}

#[test]
#[ignore = "cần GPU"]
fn chup_ky_so() {
    let Some(anh) = std::env::var_os("DEMA4_ANH") else { return };
    let anh = PathBuf::from(anh);
    // D1
    let mut h = dung_app(nguon_mau(true), |c| c.hien_thi = SignatureMode::Text);
    chay(&mut h, 8);
    luu(&mut h, &anh, "ky-so");
    // Màn làm việc
    let goc = thu_muc_mau();
    h.state_mut().ky_so.mo_duong_dan(goc.clone());
    chay(&mut h, 30);
    chuan_bi_file_xem(&mut h);
    chay(&mut h, 25);
    luu(&mut h, &anh, "ky-so-lam");
    // Hộp PIN rồi PIN sai
    h.state_mut().ky_so.them_dau_moi_file();
    chay(&mut h, 2);
    h.get_by_role_and_label(Role::Button, "Ký số (7)").click();
    chay(&mut h, 12);
    luu(&mut h, &anh, "ky-so-pin");
    h.get_by_role_and_label(Role::PasswordInput, "Mã PIN").focus();
    h.get_by_role_and_label(Role::PasswordInput, "Mã PIN").type_text("0000");
    h.key_press(egui::Key::Enter);
    chay(&mut h, 25);
    luu(&mut h, &anh, "ky-so-pin-sai");
    // Ký thật (khoá chậm) để chụp tiến độ
    h.get_by_role_and_label(Role::PasswordInput, "Mã PIN").focus();
    h.get_by_role_and_label(Role::PasswordInput, "Mã PIN").type_text(PIN_DUNG);
    h.key_press(egui::Key::Enter);
    chay(&mut h, 30);
    luu(&mut h, &anh, "ky-so-tien-do-chay-hoac-xong");
    let _ = std::fs::remove_dir_all(goc.parent().unwrap());

    // Tiến độ chạy dở và rút token (khoá chậm, rút ở lệnh thứ 4)
    let goc2 = thu_muc_mau();
    let mut n = NguonGia::moi();
    n.certs = nguon_mau(true).certs.clone();
    n.ngu = Duration::from_millis(400);
    n.rut_o_lenh.store(5, Ordering::SeqCst);
    let mut h = dung_app(Arc::new(n), |_| {});
    chay(&mut h, 6);
    h.state_mut().ky_so.mo_duong_dan(goc2.clone());
    chay(&mut h, 30);
    h.state_mut().ky_so.them_dau_moi_file();
    chay(&mut h, 2);
    h.get_by_role_and_label(Role::Button, "Ký số (9)").click();
    chay(&mut h, 12);
    h.get_by_role_and_label(Role::PasswordInput, "Mã PIN").focus();
    h.get_by_role_and_label(Role::PasswordInput, "Mã PIN").type_text(PIN_DUNG);
    h.key_press(egui::Key::Enter);
    chay(&mut h, 25);
    luu(&mut h, &anh, "ky-so-tien-do-chay");
    chay(&mut h, 60);
    luu(&mut h, &anh, "ky-so-tien-do");
    let _ = std::fs::remove_dir_all(goc2.parent().unwrap());

    // Tab Kiểm tra chữ ký
    let d = thu_muc("chup_kt");
    let goc = crate::chuc_nang::ky_so::gui::tests::tao_goc_kiem_tra(&d);
    let mut h = dung_app(nguon_mau(true), |_| {});
    chay(&mut h, 6);
    h.state_mut().ky_so.kt.thu_hoi = false;
    h.state_mut().ky_so.mo_duong_dan(goc);
    chay(&mut h, 20);
    h.state_mut().ky_so.tab = crate::chuc_nang::ky_so::gui::Tab::KiemTra;
    chay(&mut h, 40);
    luu(&mut h, &anh, "ky-so-kiem-tra");
    let _ = std::fs::remove_dir_all(&d);

    // Máy chỉ kiểm tra chữ ký
    let mut h = dung_app(nguon_mau(false), |_| {});
    chay(&mut h, 15);
    luu(&mut h, &anh, "ky-so-mac-chua-ho-tro");
}

/// Chụp màn Ký số với một thư mục / file PDF thật của máy (để soi lỗi hiển thị trên bản scan thật).
/// Chạy: DEMA4_KS_THAT=<thư mục hoặc file PDF> DEMA4_ANH=<thư mục ảnh> cargo test --release -- --ignored chup_ky_so_du_lieu_that
#[test]
#[ignore = "cần GPU và dữ liệu thật"]
fn chup_ky_so_du_lieu_that() {
    let (Some(that), Some(anh)) = (std::env::var_os("DEMA4_KS_THAT"), std::env::var_os("DEMA4_ANH")) else { return };
    let anh = PathBuf::from(anh);
    let mut h = dung_app(nguon_mau(true), |c| c.hien_thi = SignatureMode::Text);
    chay(&mut h, 8);
    h.state_mut().ky_so.mo_duong_dan(PathBuf::from(that));
    chay(&mut h, 150);
    luu(&mut h, &anh, "ky-so-that");
    h.state_mut().ky_so.vt.den_trang_thu(1);
    chay(&mut h, 80);
    luu(&mut h, &anh, "ky-so-that-trang-1");
    // File cuối danh sách (thường là bản đã ký): trang ký và danh sách chữ ký đã có
    let cuoi = h.state().ky_so.ds.len().saturating_sub(1);
    h.state_mut().ky_so.chay.xem = Some(cuoi);
    chay(&mut h, 200);
    luu(&mut h, &anh, "ky-so-that-file-cuoi");
    h.get_by_role_and_label(Role::Button, "Sửa dấu và kết nối…");
    if let Some(n) = h.query_by_label_contains("Chữ ký của ") {
        n.click();
    }
    chay(&mut h, 120);
    luu(&mut h, &anh, "ky-so-that-chu-ky-mo");
    // Cột trang thu nhỏ kéo rộng thành lưới
    h.state_mut().ky_so.rong_nho = Some(330.0);
    chay(&mut h, 120);
    luu(&mut h, &anh, "ky-so-that-luoi-nho");
    h.state_mut().ky_so.rong_nho = None;
    h.state_mut().ky_so.tab = crate::chuc_nang::ky_so::gui::Tab::KiemTra;
    chay(&mut h, 200);
    luu(&mut h, &anh, "ky-so-that-kiem-tra");
}

/// Chụp popup "Sửa dấu và kết nối" với dấu có ảnh: một ảnh xếp ngang, rồi hai ảnh và đang chọn phần chữ.
#[test]
#[ignore = "cần GPU"]
fn chup_ky_so_thiet_ke_dau() {
    let Some(anh) = std::env::var_os("DEMA4_ANH") else { return };
    let anh = PathBuf::from(anh);
    let d = thu_muc("chup_tk");
    std::fs::create_dir_all(&d).unwrap();
    // Ảnh thử: dấu tròn đỏ và nét chữ ký xanh, nền trong suốt
    let dau = d.join("dau_tron.png");
    image::RgbaImage::from_fn(200, 200, |x, y| {
        let r = ((x as f32 - 100.0).powi(2) + (y as f32 - 100.0).powi(2)).sqrt();
        image::Rgba(if (84.0..96.0).contains(&r) || (40.0..44.0).contains(&r) { [200, 20, 20, 255] } else { [0, 0, 0, 0] })
    })
    .save(&dau)
    .unwrap();
    let chu_ky = d.join("chu_ky.png");
    image::RgbaImage::from_fn(300, 120, |x, y| {
        let y0 = 60.0 + 40.0 * (x as f32 / 22.0).sin() * (1.0 - x as f32 / 400.0);
        image::Rgba(if (y as f32 - y0).abs() < 3.0 { [20, 40, 160, 255] } else { [0, 0, 0, 0] })
    })
    .save(&chu_ky)
    .unwrap();
    let duong_dau = dau.display().to_string();
    let mut h = dung_app(nguon_mau(true), move |c| {
        c.hien_thi = SignatureMode::ImageAndText;
        c.anh = duong_dau.clone();
        c.dong.co_quan = true;
    });
    chay(&mut h, 8);
    let goc = thu_muc_mau();
    h.state_mut().ky_so.mo_duong_dan(goc.clone());
    chay(&mut h, 30);
    chuan_bi_file_xem(&mut h);
    h.state_mut().ky_so.them_dau_moi_file();
    chay(&mut h, 25);
    luu(&mut h, &anh, "ky-so-lam-co-dau");
    h.get_by_role_and_label(Role::Button, "Sửa dấu và kết nối…").click();
    chay(&mut h, 8);
    luu(&mut h, &anh, "ky-so-thiet-ke");
    assert!(crate::chuc_nang::ky_so::gui::thiet_ke_dau::them_anh(&mut h.state_mut().cfg.ky_so, &chu_ky.display().to_string()));
    chay(&mut h, 4);
    h.get_by_role_and_label(Role::Button, "Phần chữ").click();
    chay(&mut h, 6);
    luu(&mut h, &anh, "ky-so-thiet-ke-2-anh");
    let _ = std::fs::remove_dir_all(goc.parent().unwrap());
    let _ = std::fs::remove_dir_all(&d);
}

fn cho(h: &mut egui_kittest::Harness<'_, UngDungChinh>, f: impl Fn(&UngDungChinh) -> bool) {
    let han = std::time::Instant::now() + Duration::from_secs(15);
    loop {
        h.run_steps(2);
        if f(h.state()) {
            return;
        }
        assert!(std::time::Instant::now() < han, "hết giờ chờ");
        std::thread::sleep(Duration::from_millis(15));
    }
}

#[test]
fn trang_chu_o_ky_so_mo_man_that_va_menu_gan_day_co_ky_so() {
    let mut h = dung_app(nguon_mau(true), |_| {});
    h.state_mut().man = Man::TrangChu;
    h.run_steps(3);
    h.get_by_label("Ký số").click();
    h.run_steps(4);
    assert_eq!(h.state().man, Man::Ky);
    h.get_by_role_and_label(egui::accesskit::Role::Label, "Gần đây");
    assert!(h.query_by_label("ĐANG PHÁT TRIỂN").is_none());
    // Mở thư mục rồi về Trang chủ: dòng Ký số vào Gần đây; bấm lại từ Gần đây mở đúng màn + thư mục
    let goc = thu_muc_mau();
    h.state_mut().ky_so.mo_duong_dan(goc.clone());
    cho(&mut h, |a| a.ky_so.ds.len() == 9);
    h.state_mut().chuyen_man(Man::TrangChu);
    assert!(h.state().gan_day.ds.iter().any(|m| m.cn == ChucNang::KySo && m.duong_dan == goc.display().to_string()), "Gần đây có dòng Ký số vừa mở");
    assert_eq!(h.state().gan_day.ds[0].duong_dan, goc.display().to_string(), "dòng mới nhất đứng đầu");
    h.state_mut().man = Man::Dem;
    let ctx = h.ctx.clone();
    h.state_mut().mo_gan_day(0, &ctx);
    assert_eq!(h.state().man, Man::Ky);
    let _ = std::fs::remove_dir_all(goc.parent().unwrap());
}

#[test]
fn ky_so_dang_chay_khoa_menu_va_hoi_khi_dong_app() {
    let mut h = dung_app(nguon_mau(true), |_| {});
    let goc = thu_muc_mau();
    h.state_mut().ky_so.mo_duong_dan(goc.clone());
    cho(&mut h, |a| a.ky_so.ds.len() == 9 && a.ky_so.dang_mo());
    cho(&mut h, |a| !a.ky_so.dang_chay());
    assert!(!h.state().dang_chay());
    h.state_mut().ky_so.them_dau_moi_file();
    chay(&mut h, 2);
    h.get_by_role_and_label(Role::Button, "Ký số (9)").click();
    // Chưa kết nối: hộp nhập PIN mở (dùng chung với nút Kết nối); luồng mở khoá đã chạy nên đã khoá menu
    cho(&mut h, |a| a.ky_so.chay.hop_pin_dang_mo());
    assert!(!h.state().ky_so.hop_dau, "không mở popup thiết kế dấu");
    assert!(h.state().dang_chay(), "đang mở khoá token: khoá menu chuyển màn");
    assert!(!h.state().viec_dang_chay().ky_so, "đang nhập PIN: chưa ghi file nào, đóng app không hỏi");
    h.run_steps(4);
    h.get_by_role_and_label(Role::PasswordInput, "Mã PIN").focus();
    h.get_by_role_and_label(Role::PasswordInput, "Mã PIN").type_text(crate::chuc_nang::ky_so::gui::tests::PIN_DUNG);
    h.run_steps(2);
    h.key_press(egui::Key::Enter);
    // Kết nối xong thì ký luôn: đang ghi file
    cho(&mut h, |a| a.ky_so.dang_ghi_file());
    let viec = h.state().viec_dang_chay();
    assert!(viec.ky_so, "cờ ký số của việc đang chạy nối vào màn Ký số");
    assert_eq!(viec.mo_ta().as_deref(), Some("ký số — file đang ký dở không ghi"));
    assert!(h.state().dang_chay(), "khoá menu chuyển màn");
    // Lô xong: hết chạy
    cho(&mut h, |a| !a.ky_so.dang_chay());
    assert!(!h.state().viec_dang_chay().ky_so);
    let _ = std::fs::remove_dir_all(goc.parent().unwrap());
}
