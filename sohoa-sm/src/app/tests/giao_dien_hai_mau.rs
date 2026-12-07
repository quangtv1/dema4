//! Giao diện từ đầu đến cuối cho hai mẫu (Red Hat Console, Cổ điển) ở cỡ chữ Vừa 14 và Rất lớn 18: Trang chủ, menu thả,
//! trang chính các chức năng, màn làm việc có thư mục, Cấu hình, Trợ giúp.
//!
//! Test thường khẳng định qua nhãn truy cập (không cần GPU). Test `#[ignore]` lưu ảnh `<mẫu>-co<cỡ>-<màn>.png` vào
//! thư mục `DEMA4_ANH` để so với prototype:
//! `DEMA4_ANH=<thư mục ảnh> cargo test --release giao_dien_hai_mau -- --ignored`

use std::path::PathBuf;
use std::time::{Duration, Instant};

use egui::accesskit::{Role, Toggled};
use egui_kittest::kittest::{NodeT, Queryable};

use super::*;
use crate::app::tro_giup::{HopTroGiup, TabHuongDan};
use crate::chuc_nang::cau_hinh::gui::hop_cau_hinh::TabCauHinh;
use crate::chung::cau_hinh::{CauHinhGiaoDien, MauGiaoDien};
use crate::chung::thu_nghiem::tao_pdf;

type H = egui_kittest::Harness<'static, UngDungChinh>;

#[derive(Clone, Copy, Debug)]
struct KieuMau {
    ten: &'static str,
    /// Tiền tố tên ảnh
    ma: &'static str,
    mau: MauGiaoDien,
    /// Nhãn nút đổi mẫu ở thanh menu Trang chủ khi đang dùng mẫu này (chỉ tên mẫu sẽ chuyển sang)
    nut_doi: &'static str,
}

const HAI_MAU: [KieuMau; 2] = [
    KieuMau { ten: "Red Hat Console", ma: "redhat", mau: MauGiaoDien::RedHat, nut_doi: "Cổ điển" },
    KieuMau { ten: "Cổ điển", ma: "codien", mau: MauGiaoDien::CoDien, nut_doi: "Hiện đại" },
];

/// Cỡ Vừa (mặc định) và Rất lớn.
const CO_CHINH: [u8; 2] = [14, 18];

const TAT_CA_MAN: [Man; 9] = [Man::Dem, Man::Tach, Man::MucLuc, Man::BocTach, Man::XoaGhim, Man::Ky, Man::ScanCanon, Man::ChuanTen, Man::Aip];

const O_TRANG_CHU: [&str; 9] = ["Đếm trang A4", "Tách văn bản", "Sinh mục lục", "Bóc tách dữ liệu", "Xóa ghim", "Đổi tên (Bàn giao)", "Ký số", "Đóng gói SIP", "Scan Canon"];

/// Tên mục trong menu Chức năng / tiêu đề chức năng của màn.
fn ten_chuc_nang(man: Man) -> &'static str {
    match man {
        Man::TrangChu => "Trang chủ",
        Man::Dem => "Đếm trang A4",
        Man::Tach => "Tách văn bản",
        Man::MucLuc => "Sinh mục lục",
        Man::BocTach => "Bóc tách dữ liệu",
        Man::XoaGhim => "Xóa ghim",
        Man::ScanCanon => "Scan Canon",
        Man::ChuanTen => "Đổi tên (Bàn giao)",
        Man::Ky => "Ký số",
        Man::Aip => "Đóng gói SIP",
    }
}

fn harness(man: Man, mau: MauGiaoDien, co: u8) -> H {
    egui_kittest::Harness::builder().with_size(egui::vec2(1100.0, 780.0)).build_eframe(move |cc| {
        cai_giao_dien(&cc.egui_ctx);
        UngDungChinh { man, cfg: crate::chung::cau_hinh::CauHinh { giao_dien: CauHinhGiaoDien { mau, co_chu: co, ..Default::default() }, ..Default::default() }, ..Default::default() }
    })
}

fn co_nhan(h: &H, ten: &str) -> bool {
    h.query_all_by_label(ten).next().is_some()
}

/// Rê chuột vào nút menu là xổ tấm thả (không cần bấm; bấm lại sẽ đóng).
fn mo_menu(h: &mut H, ten: &str) {
    h.get_by_label(ten).hover();
    h.run_steps(3);
}

/// Hộp Trợ giúp: Esc đóng (nút ✕ có nhãn "Đóng (Esc)").
fn dong_hop(h: &mut H) {
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
}

/// Rê chuột rồi bấm; khi `xong` chưa đúng thì bấm lại (egui đôi khi bỏ lần bấm vừa vẽ lại khung), tối đa 4 lần.
/// Không thay đổi điều kiện khẳng định: `xong` là trạng thái app thật.
fn bam_den(h: &mut H, vai: Role, ten: &str, xong: impl Fn(&H) -> bool) {
    for _ in 0..4 {
        h.get_by_role_and_label(vai, ten).hover();
        h.run_steps(2);
        h.get_by_role_and_label(vai, ten).click();
        h.run_steps(4);
        if xong(h) {
            return;
        }
    }
    assert!(xong(h), "bấm {ten} không có tác dụng");
}

fn dong_menu(h: &mut H) {
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
}

/// Tệp tin › Đóng thư mục bật ⇔ màn đang mở một thư mục.
fn co_thu_muc_dang_mo(h: &mut H) -> bool {
    mo_menu(h, "Tệp tin");
    let bat = !h.get_by_role_and_label(Role::MenuItem, "Đóng thư mục").accesskit_node().is_disabled();
    dong_menu(h);
    bat
}

/// Thư mục tạm, xoá khi hết phạm vi (kể cả khi test trượt).
struct ThuMucTam(PathBuf);

impl ThuMucTam {
    fn moi(ten: &str) -> Self {
        let d = std::env::temp_dir().join(format!("dema4_gd_hai_mau_{ten}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        ThuMucTam(d)
    }

    /// Hai PDF mẫu (2 và 3 trang) để màn Tách / Đếm có dữ liệu.
    fn hai_pdf(ten: &str) -> Self {
        let t = Self::moi(ten);
        tao_pdf(&t.0.join("a.pdf"), 2);
        tao_pdf(&t.0.join("b.pdf"), 3);
        t
    }
}

impl Drop for ThuMucTam {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
        // Tách ghi kết quả ra thư mục cạnh thư mục nguồn: `<nguồn>_vanban`
        let _ = std::fs::remove_dir_all(format!("{}_vanban", self.0.display()));
    }
}

/// Màn Tách có giấy phép giả trong bộ nhớ (đủ lượt), như các test license khác: bấm Tách không hỏi mạng.
fn harness_tach_co_giay_phep(mau: MauGiaoDien, co: u8) -> H {
    let kt = crate::chung::license::KiemTra::gia(std::sync::Arc::new(crate::chung::tram::KhoGia::moi(100)));
    kt.mo_app();
    kt.moc().recv().unwrap();
    egui_kittest::Harness::builder().with_size(egui::vec2(1100.0, 780.0)).build_eframe(move |cc| {
        cai_giao_dien(&cc.egui_ctx);
        let mut app = UngDungChinh { man: Man::Tach, cfg: crate::chung::cau_hinh::CauHinh { giao_dien: CauHinhGiaoDien { mau, co_chu: co, ..Default::default() }, ..Default::default() }, ..Default::default() };
        app.dem.license = kt.clone();
        app.tach.license = kt.clone();
        app
    })
}

fn cho(h: &mut H, ten: &str, xong: impl Fn(&UngDungChinh) -> bool) {
    let t = Instant::now();
    while !xong(h.state()) {
        assert!(t.elapsed() < Duration::from_secs(60), "{ten}: quá thời gian chờ");
        std::thread::sleep(Duration::from_millis(20));
        h.run_steps(2);
    }
}

/// Trang chủ hai mẫu: đủ ô chức năng và thanh menu ở cỡ Vừa và Rất lớn; Cổ điển không có khối "Làm tiếp gần đây".
#[test]
fn trang_chu_hai_mau_co_o_chuc_nang_va_thanh_menu() {
    for km in HAI_MAU {
        for co in CO_CHINH {
            let ctx = format!("{} cỡ {co}", km.ten);
            let mut h = harness(Man::TrangChu, km.mau, co);
            h.run_steps(6);
            for ten in O_TRANG_CHU {
                assert!(co_nhan(&h, ten), "{ctx}: thiếu ô {ten}");
            }
            for ten in ["Tệp tin", "Chức năng", "Cấu hình", "Trợ giúp", "Trang chủ"] {
                assert!(co_nhan(&h, ten), "{ctx}: thiếu nút thanh menu {ten}");
            }
            if km.mau == MauGiaoDien::CoDien {
                assert!(!co_nhan(&h, "Làm tiếp gần đây"), "{ctx}: Cổ điển không có khối Làm tiếp gần đây");
            }
        }
    }
}

/// Menu thả Tệp tin / Chức năng / Trợ giúp: có đủ mục; Chức năng bấm mục nào chuyển đúng màn đó.
#[test]
fn menu_tha_hai_mau_co_muc_va_chuc_nang_chuyen_man() {
    for km in HAI_MAU {
        let ctx = km.ten;
        let mut h = harness(Man::TrangChu, km.mau, 14);
        h.run_steps(4);
        mo_menu(&mut h, "Tệp tin");
        for ten in ["Mở file PDF…", "Mở thư mục…", "Mở thư mục kết quả", "Xuất phiên làm việc…", "Nhập phiên làm việc…", "Đóng thư mục"] {
            h.get_by_role_and_label(Role::MenuItem, ten);
        }
        dong_menu(&mut h);

        for man in TAT_CA_MAN {
            mo_menu(&mut h, "Chức năng");
            for ten_muc in O_TRANG_CHU {
                h.get_by_role_and_label(Role::MenuItem, ten_muc);
            }
            h.get_by_role_and_label(Role::MenuItem, ten_chuc_nang(man)).hover();
            h.run_steps(2);
            h.get_by_role_and_label(Role::MenuItem, ten_chuc_nang(man)).click();
            h.run_steps(4);
            assert_eq!(h.state().man, man, "{ctx}: bấm {} phải sang đúng màn", ten_chuc_nang(man));
        }

        mo_menu(&mut h, "Trợ giúp");
        for ten in ["Kiểm tra cập nhật…", "Hướng dẫn sử dụng", "Thông tin"] {
            h.get_by_role_and_label(Role::MenuItem, ten);
        }
        dong_menu(&mut h);
    }
}

/// Mỗi màn chính dựng được ở hai mẫu, hai cỡ; menu Chức năng đánh dấu đúng mục đang mở; hai chức năng đang phát triển
/// có nhãn, Đóng gói SIP có nút tải file mẫu; Ký số Cổ điển không có "Danh sách chứng thư".
#[test]
fn trang_chinh_chuc_nang_hai_mau_co_vao_duoc() {
    for km in HAI_MAU {
        for co in CO_CHINH {
            for man in TAT_CA_MAN {
                let ctx = format!("{} cỡ {co} màn {}", km.ten, ten_chuc_nang(man));
                let mut h = harness(man, km.mau, co);
                h.run_steps(6);
                assert_eq!(h.state().man, man, "{ctx}");
                mo_menu(&mut h, "Chức năng");
                let muc = h.get_by_role_and_label(Role::MenuItem, ten_chuc_nang(man));
                assert_eq!(muc.accesskit_node().toggled(), Some(Toggled::True), "{ctx}: mục menu không đánh dấu đang mở");
                dong_menu(&mut h);
                if man == Man::ChuanTen {
                    assert!(co_nhan(&h, "Chức năng này chưa dùng được"), "{ctx}: thiếu nhãn chưa dùng được");
                }
                if man == Man::Aip {
                    assert!(!co_nhan(&h, "Chức năng này chưa dùng được"), "{ctx}: Đóng gói SIP là chức năng thật");
                    assert!(co_nhan(&h, crate::giao_dien::man_dau::NUT_EXCEL_MAU), "{ctx}: màn đầu Đóng gói SIP thiếu nút tải file mẫu");
                }
                if man == Man::Ky {
                    let co_ds = co_nhan(&h, "Danh sách chứng thư");
                    if km.mau == MauGiaoDien::CoDien {
                        assert!(!co_ds, "{ctx}: Cổ điển không có Danh sách chứng thư");
                    }
                }
            }
        }
    }
}

/// Màn làm việc có thư mục: Đếm, Tách (phân tích → nút Tách → hộp xác nhận Huỷ), Xóa ghim, Ký số, Đóng gói SIP vào được và
/// Tệp tin › Đóng thư mục bật.
#[test]
fn man_lam_viec_hai_mau_co_vao_duoc_khi_co_thu_muc() {
    for km in HAI_MAU {
        for co in CO_CHINH {
            let ctx = format!("{} cỡ {co}", km.ten);

            // Đếm trang A4
            let dir = ThuMucTam::hai_pdf("dem");
            let mut h = harness(Man::Dem, km.mau, co);
            h.state_mut().dem.thu_muc = dir.0.display().to_string();
            h.run_steps(6);
            assert!(co_nhan(&h, "Đếm"), "{ctx}: màn Đếm có nút Đếm");

            // Tách văn bản: phân tích xong rồi bấm Tách → hộp xác nhận
            let dir = ThuMucTam::hai_pdf("tach");
            let mut h = harness_tach_co_giay_phep(km.mau, co);
            // Không quét trang / ngưỡng: PDF mẫu không có trang Nghi nên bấm Tách mở hộp xác nhận
            h.state_mut().cfg.quet_trang = false;
            h.state_mut().cfg.quet_ma = false;
            h.state_mut().cfg.quet_xoay = false;
            h.state_mut().tach.thu_muc = dir.0.display().to_string();
            h.run_steps(6);
            let t = Instant::now();
            while h.query_by_label_contains("hồ sơ PDF — bấm Phân tích").is_none() {
                assert!(t.elapsed() < Duration::from_secs(10), "{ctx}: không hiện danh sách hồ sơ");
                std::thread::sleep(Duration::from_millis(20));
                h.run_steps(2);
            }
            assert!(co_nhan(&h, "Phân tích"), "{ctx}: thiếu nút Phân tích");
            h.get_all_by_label("Phân tích").next().unwrap().click();
            h.run_steps(3);
            cho(&mut h, "Tách phân tích", |s| s.tach.da_phan_tich());
            h.run_steps(4);
            h.get_by_label("Tách").hover();
            h.run_steps(2);
            h.get_by_label("Tách").click();
            h.run_steps(4);
            if km.mau == MauGiaoDien::RedHat {
                // Red Hat: bấm Tách mở hộp xác nhận (tóm tắt hồ sơ, nơi ghi), Huỷ thì không tách
                assert!(co_nhan(&h, "Huỷ"), "{ctx}: bấm Tách phải hiện hộp xác nhận (có nút Huỷ)");
                h.get_by_label("Huỷ").click();
                h.run_steps(4);
                assert!(!h.state().tach.dang_chay(), "{ctx}: Huỷ không tách");
            } else {
                // Cổ điển: không có hộp xác nhận, bấm Tách chạy luôn. PDF mẫu tách trong vài ms nên chờ trạng thái xong
                let t = Instant::now();
                while !h.state().tach.trang_thai.contains("Đã tách xong") {
                    assert!(t.elapsed() < Duration::from_secs(15), "{ctx}: bấm Tách không tách xong (trạng thái: {:?})", h.state().tach.trang_thai);
                    std::thread::sleep(Duration::from_millis(20));
                    h.run_steps(2);
                }
            }

            // Xóa ghim
            let dir = ThuMucTam::hai_pdf("xoa_ghim");
            let mut h = harness(Man::XoaGhim, km.mau, co);
            h.state_mut().xoa_ghim.mo_thu_muc(dir.0.clone());
            h.run_steps(6);
            assert!(h.state().xoa_ghim.dang_mo(), "{ctx}: Xóa ghim mở được thư mục");
            assert!(co_thu_muc_dang_mo(&mut h), "{ctx}: Xóa ghim có thư mục → Đóng thư mục bật");

            // Ký số
            let dir = ThuMucTam::hai_pdf("ky_so");
            let mut h = harness(Man::Ky, km.mau, co);
            assert!(h.state_mut().ky_so.mo_duong_dan(dir.0.clone()), "{ctx}: Ký số mở được thư mục PDF");
            h.run_steps(6);
            assert!(h.state().ky_so.dang_mo(), "{ctx}: Ký số đang mở thư mục");

            // Đóng gói SIP: màn làm việc dựng được ở cả hai mẫu (kiểu Red Hat) sau khi quét xong
            let dir = ThuMucTam::moi("dong_goi");
            crate::chuc_nang::dong_goi_sip::core::tests::dung_mau(&dir.0);
            let mut h = harness(Man::Aip, km.mau, co);
            assert!(h.state_mut().dong_goi.mo_duong_dan(dir.0.clone()), "{ctx}: Đóng gói SIP mở được thư mục");
            let t = Instant::now();
            while h.state().dong_goi.dang_chay() {
                assert!(t.elapsed() < Duration::from_secs(15), "{ctx}: Đóng gói SIP quét không xong");
                std::thread::sleep(Duration::from_millis(20));
                h.run_steps(2);
            }
            h.run_steps(4);
            assert!(h.state().dong_goi.dang_mo(), "{ctx}: Đóng gói SIP đang mở thư mục");
            assert!(co_thu_muc_dang_mo(&mut h), "{ctx}: Đóng gói SIP có thư mục → Đóng thư mục bật");
        }
    }
}

/// Cấu hình: mỗi mục mở đúng tab; đổi cỡ chữ →
/// `co_chu` đổi; Quay lại đóng hộp.
#[test]
fn cau_hinh_hai_mau_moi_muc_mo_dung_tab_va_doi_giao_dien() {
    for km in HAI_MAU {
        let ctx = km.ten;
        let mut h = harness(Man::Dem, km.mau, 14);
        h.run_steps(4);
        h.get_by_label("Cấu hình").click();
        h.run_steps(4);
        for tab in [TabCauHinh::Dem, TabCauHinh::Tach, TabCauHinh::MucLuc, TabCauHinh::BocTach, TabCauHinh::XoaGhim, TabCauHinh::KySo, TabCauHinh::ScanCanon, TabCauHinh::GiaoDien, TabCauHinh::KhoDamMay, TabCauHinh::DuLieu] {
            bam_den(&mut h, Role::Tab, tab.ten(), |h| h.state().hop_cau_hinh.as_ref().map(|x| x.tab) == Some(tab));
            assert_eq!(h.state().hop_cau_hinh.as_ref().map(|x| x.tab), Some(tab), "{ctx}: mục {} không mở", tab.ten());
        }

        bam_den(&mut h, Role::Tab, "Giao diện", |h| h.state().hop_cau_hinh.as_ref().map(|x| x.tab) == Some(TabCauHinh::GiaoDien));

        // Nhóm nút cỡ chữ: rê trước rồi bấm (egui nhận bấm khi đã có khung rê)
        bam_den(&mut h, Role::RadioButton, "Rất lớn", |h| h.state().cfg.giao_dien.co_chu == 18);
        assert_eq!(h.state().cfg.giao_dien.co_chu, 18, "{ctx}: Rất lớn → co_chu 18");
        bam_den(&mut h, Role::RadioButton, "Vừa", |h| h.state().cfg.giao_dien.co_chu == 14);
        assert_eq!(h.state().cfg.giao_dien.co_chu, 14, "{ctx}: Vừa → co_chu 14");

        h.get_by_label_contains("Quay lại").click();
        h.run_steps(3);
        assert!(h.state().hop_cau_hinh.is_none(), "{ctx}: Quay lại đóng Cấu hình");
    }
}

/// Trợ giúp: Hướng dẫn sử dụng (F1 tab theo màn), Thông tin, Kiểm tra cập nhật mở được và đóng bằng Đóng.
/// Kiểm tra cập nhật gọi GitHub trên luồng nền (không chờ kết quả).
#[test]
fn tro_giup_hai_mau_mo_ba_hop() {
    for km in HAI_MAU {
        let ctx = km.ten;
        let mut h = harness(Man::TrangChu, km.mau, 14);
        h.run_steps(4);

        mo_menu(&mut h, "Trợ giúp");
        h.get_by_role_and_label(Role::MenuItem, "Hướng dẫn sử dụng").click();
        h.run_steps(4);
        assert!(matches!(h.state().tro_giup, Some(HopTroGiup::HuongDan(TabHuongDan::Dem))), "{ctx}: Hướng dẫn ở Trang chủ phải mở tab Đếm");
        dong_hop(&mut h);
        assert!(h.state().tro_giup.is_none(), "{ctx}: Đóng hộp Hướng dẫn");

        mo_menu(&mut h, "Trợ giúp");
        h.get_by_role_and_label(Role::MenuItem, "Thông tin").click();
        h.run_steps(4);
        assert!(matches!(h.state().tro_giup, Some(HopTroGiup::ThongTin)), "{ctx}: mở hộp Thông tin");
        dong_hop(&mut h);
        assert!(h.state().tro_giup.is_none(), "{ctx}: Đóng hộp Thông tin");

        mo_menu(&mut h, "Trợ giúp");
        h.get_by_role_and_label(Role::MenuItem, "Kiểm tra cập nhật…").click();
        h.run_steps(4);
        assert!(matches!(h.state().tro_giup, Some(HopTroGiup::CapNhat { .. })), "{ctx}: mở hộp Kiểm tra cập nhật");
        dong_hop(&mut h);
        assert!(h.state().tro_giup.is_none(), "{ctx}: Đóng hộp Kiểm tra cập nhật");
    }
}

// ---------- Ảnh để so với prototype (cần GPU, chạy tay) ----------

fn anh_dir() -> Option<PathBuf> {
    std::env::var_os("DEMA4_ANH").map(PathBuf::from)
}

fn chup(h: &mut H, anh: &std::path::Path, ten: &str) {
    for _ in 0..30 {
        h.run_steps(1);
        std::thread::sleep(Duration::from_millis(30));
    }
    h.render().unwrap().save(anh.join(ten)).unwrap();
}

/// Đoạn tên ảnh ASCII của từng màn.
fn slug_man(man: Man) -> &'static str {
    match man {
        Man::TrangChu => "trang-chu",
        Man::Dem => "dem-a4",
        Man::Tach => "tach-van-ban",
        Man::MucLuc => "muc-luc",
        Man::BocTach => "boc-tach",
        Man::XoaGhim => "xoa-ghim",
        Man::Ky => "ky-so",
        Man::ScanCanon => "scan-canon",
        Man::ChuanTen => "doi-ten",
        Man::Aip => "goi-sip",
    }
}

fn ten_anh(km: KieuMau, co: u8, man: &str) -> String {
    format!("{}-co{co}-{man}.png", km.ma)
}

/// Ảnh Trang chủ và các màn chính (cỡ Vừa 14 + Rất lớn 18, hai mẫu).
#[test]
#[ignore = "cần GPU"]
fn chup_giao_dien_hai_mau_man_chinh() {
    let Some(anh) = anh_dir() else { return };
    for km in HAI_MAU {
        for co in CO_CHINH {
            let mut h = harness(Man::TrangChu, km.mau, co);
            h.run_steps(4);
            chup(&mut h, &anh, &ten_anh(km, co, "trang-chu"));
            for man in TAT_CA_MAN {
                let mut h = harness(man, km.mau, co);
                h.run_steps(4);
                chup(&mut h, &anh, &ten_anh(km, co, slug_man(man)));
            }
        }
    }
}

/// Ảnh menu thả Chức năng, menu Tệp tin, Cấu hình › Giao diện, hộp Thông tin (hai mẫu, cỡ Vừa 14 + Rất lớn 18).
#[test]
#[ignore = "cần GPU"]
fn chup_giao_dien_hai_mau_menu_cau_hinh_tro_giup() {
    let Some(anh) = anh_dir() else { return };
    for km in HAI_MAU {
        for co in CO_CHINH {
            let mut h = harness(Man::Tach, km.mau, co);
            h.run_steps(4);
            mo_menu(&mut h, "Chức năng");
            chup(&mut h, &anh, &ten_anh(km, co, "menu-chuc-nang"));
            dong_menu(&mut h);

            mo_menu(&mut h, "Tệp tin");
            chup(&mut h, &anh, &ten_anh(km, co, "menu-tep-tin"));
            dong_menu(&mut h);

            h.get_by_label("Cấu hình").click();
            h.run_steps(4);
            h.get_by_role_and_label(Role::Tab, "Giao diện").click();
            h.run_steps(4);
            chup(&mut h, &anh, &ten_anh(km, co, "cau-hinh-giao-dien"));
            h.get_by_label_contains("Quay lại").click();
            h.run_steps(3);

            h.state_mut().tro_giup = Some(HopTroGiup::ThongTin);
            chup(&mut h, &anh, &ten_anh(km, co, "tro-giup-thong-tin"));
        }
    }
}

/// Sinh mục lục: Red Hat bấm "Sinh mục lục" mở hộp xác nhận (Huỷ thì không sinh, Sinh thì chạy rồi hiện hộp kết quả);
/// Cổ điển bấm là sinh luôn, không qua hộp xác nhận.
#[test]
fn muc_luc_hai_mau_nut_sinh_qua_hop_xac_nhan_o_red_hat() {
    for km in HAI_MAU {
        let ctx = km.ten;
        let ra = std::env::temp_dir().join(format!("dema4_ml_hai_mau_{}_{}", km.ma, std::process::id()));
        let _ = std::fs::remove_dir_all(&ra);
        let mut h = harness(Man::MucLuc, km.mau, 14);
        h.state_mut().muc_luc = crate::chuc_nang::muc_luc::gui::tests::man_thu(5);
        h.state_mut().cfg.muc_luc.thu_muc_ra = ra.display().to_string();
        h.run_steps(6);
        let bam_sinh = |h: &mut H| {
            let ds: Vec<_> = h.get_all_by_role_and_label(Role::Button, "Sinh mục lục").collect();
            ds.last().expect("nút Sinh mục lục").click();
            h.run_steps(4);
        };
        if km.mau == MauGiaoDien::RedHat {
            bam_sinh(&mut h);
            assert!(co_nhan(&h, "Huỷ"), "{ctx}: bấm Sinh mục lục phải hiện hộp xác nhận (có nút Huỷ)");
            h.get_by_label("Huỷ").click();
            h.run_steps(4);
            assert!(!h.state().muc_luc.dang_chay() && !ra.exists(), "{ctx}: Huỷ không sinh");
            bam_sinh(&mut h);
            bam_sinh(&mut h);
        } else {
            bam_sinh(&mut h);
            assert!(!co_nhan(&h, "Huỷ"), "{ctx}: Cổ điển không có hộp xác nhận");
        }
        cho(&mut h, "Sinh mục lục", |s| !s.muc_luc.dang_chay());
        h.run_steps(4);
        assert!(ra.is_dir() && std::fs::read_dir(&ra).unwrap().count() > 0, "{ctx}: phải ghi ra file DOCX");
        assert!(co_nhan(&h, "Mở thư mục"), "{ctx}: sinh xong hiện hộp kết quả");
        let _ = std::fs::remove_dir_all(&ra);
    }
}

/// Nút Đếm: Red Hat mở hộp xác nhận (Huỷ thì không đếm; Đếm thì đếm xong, hộp "Đã đếm xong" đóng được); Cổ điển đếm luôn
/// và hiện popup kết quả.
#[test]
fn nut_dem_hai_mau_hop_xac_nhan_chi_co_o_red_hat() {
    for km in HAI_MAU {
        let dir = ThuMucTam::hai_pdf("dem_nut");
        let kt = crate::chung::license::KiemTra::gia(std::sync::Arc::new(crate::chung::tram::KhoGia::moi(100)));
        kt.mo_app();
        kt.moc().recv().unwrap();
        let mut h = harness(Man::Dem, km.mau, 14);
        h.state_mut().dem.license = kt;
        h.state_mut().dem.thu_muc = dir.0.display().to_string();
        h.run_steps(6);
        h.get_all_by_label("Đếm").next().unwrap().click();
        h.run_steps(4);
        if km.mau == MauGiaoDien::RedHat {
            assert!(co_nhan(&h, "Huỷ"), "{}: bấm Đếm phải hiện hộp xác nhận (có nút Huỷ)", km.ten);
            assert!(h.state().dem.dang_dem.is_none(), "{}: chưa xác nhận thì chưa đếm", km.ten);
            h.get_by_label("Huỷ").click();
            h.run_steps(4);
            assert!(!co_nhan(&h, "Huỷ") && h.state().dem.dang_dem.is_none(), "{}: Huỷ đóng hộp, không đếm", km.ten);
            h.get_all_by_label("Đếm").next().unwrap().click();
            h.run_steps(4);
            // Hộp vẽ sau cùng nên nút Đếm của hộp là nút cuối
            h.get_all_by_label("Đếm").last().unwrap().click();
            h.run_steps(4);
        }
        cho(&mut h, "đếm xong", |s| s.dem.thong_bao.is_some());
        h.run_steps(4);
        assert!(co_nhan(&h, "Đóng"), "{}: hộp kết quả có nút Đóng", km.ten);
        // Red Hat: nút ✕ của hộp cũng có nhãn "Đóng"; nút ở chân hộp vẽ sau cùng
        h.get_all_by_label("Đóng").last().unwrap().click();
        h.run_steps(4);
        assert!(h.state().dem.thong_bao.is_none(), "{}: Đóng đóng hộp kết quả", km.ten);
        assert!(h.state().dem.dang_dem.is_none());
    }
}

// ---------- Bóc tách dữ liệu ----------

/// Bóc tách ở hai mẫu: màn làm việc có nút chạy; Red Hat mở hộp xác nhận (Huỷ thì không chạy, xác nhận thì chạy rồi hiện
/// hộp kết quả), Cổ điển chạy ngay không hỏi.
#[test]
fn boc_tach_hai_mau_nut_chay_hop_xac_nhan_va_hop_xong() {
    use crate::chuc_nang::boc_tach::gui::{ket_qua::TrangThai, Hop};
    for km in HAI_MAU {
        let ctx = km.ten;
        let (d, mut cfg) = boc_tach_thu(&format!("hai_mau_{}", km.ma), vec![Ok(BT_DAU), Ok(BT_CUOI), Ok(BT_DAU), Ok(BT_CUOI), Ok(BT_DAU), Ok(BT_CUOI)]);
        cfg.giao_dien = CauHinhGiaoDien { mau: km.mau, ..Default::default() };
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1240.0, 820.0)).build_eframe(move |cc| {
            cai_giao_dien(&cc.egui_ctx);
            UngDungChinh { man: Man::BocTach, cfg: cfg.clone(), khoa_bt: Default::default(), ..Default::default() }
        });
        let c = h.ctx.clone();
        let _ = std::fs::remove_file(crate::chuc_nang::boc_tach::core::luu::file_jsonl(&d));
        h.state_mut().boc_tach.chon_thu_muc(d.display().to_string(), &c);
        cho_boc_tach(&mut h, |s| s.boc_tach.files.len() == 3);
        (h.state_mut().boc_tach.ncc, h.state_mut().boc_tach.loai) = (Some(NhaCungCap::NoiBo), Some(0));
        h.run_steps(3);
        assert!(co_nhan(&h, "Bắt đầu"), "{ctx}: thiếu nút Bắt đầu");
        assert!(!h.state().boc_tach.man_dau(), "{ctx}: đã có thư mục thì vào màn làm việc");

        h.get_by_label("Bắt đầu").click();
        h.run_steps(3);
        if km.mau == MauGiaoDien::RedHat {
            assert!(matches!(h.state().boc_tach.hop, Some(Hop::XacNhanChay(..))), "{ctx}: bấm Bắt đầu phải mở hộp xác nhận");
            assert!(co_nhan(&h, "Huỷ"), "{ctx}: hộp xác nhận có nút Huỷ");
            h.get_by_label("Huỷ").click();
            h.run_steps(3);
            assert!(h.state().boc_tach.hop.is_none() && !h.state().boc_tach.dang_chay(), "{ctx}: Huỷ không chạy");
            assert!(h.state().boc_tach.tt.iter().all(|t| matches!(t, TrangThai::Cho)), "{ctx}: Huỷ không đọc file nào");
            h.get_by_label("Bắt đầu").click();
            h.run_steps(3);
            // Nút "Bắt đầu" của thanh dưới nằm sau lớp phủ của hộp: thử từng nút cùng nhãn, chỉ nút trong hộp nhận bấm
            let so = h.get_all_by_label("Bắt đầu").count();
            for k in (0..so).rev() {
                if !matches!(h.state().boc_tach.hop, Some(Hop::XacNhanChay(..))) {
                    break;
                }
                h.get_all_by_label("Bắt đầu").nth(k).unwrap().click();
                h.run_steps(3);
            }
            assert!(!matches!(h.state().boc_tach.hop, Some(Hop::XacNhanChay(..))), "{ctx}: xác nhận đóng hộp");
        }
        cho_boc_tach(&mut h, |s| !s.boc_tach.dang_chay() && s.boc_tach.tt.iter().all(|t| !matches!(t, TrangThai::Cho)));
        h.run_steps(3);
        assert!(h.state().boc_tach.tong_ket.is_some(), "{ctx}: chạy xong hiện hộp kết quả");
        assert!(co_nhan(&h, "Đóng"), "{ctx}: hộp kết quả có nút Đóng");
        // Red Hat có thêm nút ✕ cùng tên "Đóng" ở đầu hộp: bấm nút đầu tiên
        h.get_all_by_label("Đóng").next().unwrap().click();
        h.run_steps(3);
        assert!(h.state().boc_tach.tong_ket.is_none(), "{ctx}: Đóng tắt hộp kết quả");
        let _ = std::fs::remove_dir_all(crate::chung::du_lieu_an::thu_muc_an(&d));
        let _ = std::fs::remove_dir_all(d.parent().unwrap());
    }
}

/// Cấu hình có một kho RustFS đã đăng nhập (địa chỉ không có máy chủ thật: các test này không đụng mạng).
fn cfg_co_kho(mau: MauGiaoDien) -> crate::chung::cau_hinh::CauHinh {
    use crate::chung::luu_tru_s3::kho_dang_nhap::KhoDangNhap;
    use crate::chung::luu_tru_s3::luu_tru::LoaiLuuTru;
    let mut cfg = crate::chung::cau_hinh::CauHinh::default();
    cfg.giao_dien = CauHinhGiaoDien { mau, ..Default::default() };
    cfg.boc_tach.kho = vec![KhoDangNhap { ma: "k1".into(), ten: "RustFS 10.20.0.36".into(), loai: LoaiLuuTru::MinIo, dia_chi: "http://127.0.0.1:9".into(), khong_liet_ke_bucket: true, lan_cuoi: None, goi_y_khoa: String::new() }];
    cfg
}

/// Kho khoá trong bộ nhớ đã có khoá của mọi kho trong `cfg` (kho "đã lưu khoá": chọn kho là mở thẳng hộp duyệt).
fn kho_bm_co_khoa(cfg: &crate::chung::cau_hinh::CauHinh) -> std::sync::Arc<crate::chung::luu_tru_s3::bi_mat::KhoBoNho> {
    let kho = std::sync::Arc::new(crate::chung::luu_tru_s3::bi_mat::KhoBoNho::default());
    for k in &cfg.boc_tach.kho {
        crate::chung::luu_tru_s3::bi_mat::luu_truy_cap_ma(&*kho, &k.ma, "AKIAEXAMPLE", "SECRET-KHONG-DUOC-LO").unwrap();
    }
    kho
}

fn harness_boc_tach(cfg: crate::chung::cau_hinh::CauHinh) -> H {
    egui_kittest::Harness::builder().with_size(egui::vec2(1240.0, 820.0)).build_eframe(move |cc| {
        cai_giao_dien(&cc.egui_ctx);
        let mut u = UngDungChinh { man: Man::BocTach, cfg: cfg.clone(), khoa_bt: Default::default(), ..Default::default() };
        u.boc_tach.dat_kho_bi_mat(kho_bm_co_khoa(&cfg));
        u
    })
}

/// Màn đầu Bóc tách ở hai mẫu: nút "Nguồn khác…" mở menu có kho đã đăng nhập, "+ Đăng nhập kho…" và Google Drive (sắp có);
/// chọn kho mở hộp duyệt, "+ Đăng nhập kho…" mở hộp đăng nhập; Huỷ đóng hộp.
#[test]
fn boc_tach_hai_mau_man_dau_co_menu_nguon_kho_va_hai_hop() {
    for km in HAI_MAU {
        let ctx = km.ten;
        let mut h = harness_boc_tach(cfg_co_kho(km.mau));
        h.run_steps(4);
        assert!(h.state().boc_tach.man_dau(), "{ctx}: chưa có thư mục: màn đầu");
        assert!(co_nhan(&h, "Nguồn khác…"), "{ctx}: màn đầu thiếu ô nguồn");
        let mo_menu_nguon = |h: &mut H| {
            for _ in 0..4 {
                h.get_by_label("Nguồn khác…").hover();
                h.run_steps(2);
                h.get_by_label("Nguồn khác…").click();
                h.run_steps(4);
                if co_nhan(h, "+ Đăng nhập kho…") {
                    return;
                }
            }
            panic!("{ctx}: menu nguồn không mở");
        };
        mo_menu_nguon(&mut h);
        for nhan in ["RustFS 10.20.0.36", "+ Đăng nhập kho…", "Google Drive (Sắp có)"] {
            assert!(co_nhan(&h, nhan), "{ctx}: menu nguồn thiếu {nhan}");
        }
        // Chọn kho: hộp duyệt (khoá không có trong kho bí mật thử nên chỉ báo cần đăng nhập lại)
        h.get_by_label("RustFS 10.20.0.36").click();
        h.run_steps(4);
        assert_eq!(h.state().boc_tach.ten_hop_kho(), "duyet", "{ctx}: chọn kho phải mở hộp duyệt");
        assert!(co_nhan(&h, "Chọn thư mục này (0 PDF)"), "{ctx}: hộp duyệt thiếu nút chọn");
        h.get_by_label("Huỷ").click();
        h.run_steps(4);
        assert_eq!(h.state().boc_tach.ten_hop_kho(), "", "{ctx}: Huỷ đóng hộp");
        // Đăng nhập kho
        mo_menu_nguon(&mut h);
        h.get_by_label("+ Đăng nhập kho…").click();
        h.run_steps(4);
        assert_eq!(h.state().boc_tach.ten_hop_kho(), "dang_nhap", "{ctx}: phải mở hộp đăng nhập");
        for nhan in ["Địa chỉ máy chủ", "Access key", "Secret key", "Tên kho", "Đăng nhập"] {
            assert!(co_nhan(&h, nhan), "{ctx}: hộp đăng nhập thiếu {nhan}");
        }
        h.get_by_label("Huỷ").click();
        h.run_steps(4);
        assert_eq!(h.state().boc_tach.ten_hop_kho(), "", "{ctx}: Huỷ đóng hộp đăng nhập");
        assert!(h.state().boc_tach.man_dau(), "{ctx}: chưa chọn thư mục thì vẫn ở màn đầu");
    }
}

/// Nguồn là thư mục trên kho ở hai mẫu: vào thẳng màn làm việc (không nhường cho màn đầu), ô Nguồn hiện tên kho, ô đường
/// dẫn hiện `s3://…` và có nút Đồng bộ thay cho nút Chọn; mất kho khỏi cấu hình thì về Máy tính (màn đầu).
#[test]
fn boc_tach_hai_mau_nguon_kho_co_duong_dan_s3_va_nut_dong_bo() {
    use crate::chung::luu_tru_s3::kho_dang_nhap::NguonKho;
    for km in HAI_MAU {
        let ctx = km.ten;
        let mut h = harness_boc_tach(cfg_co_kho(km.mau));
        h.state_mut().boc_tach.thu_dat_nguon(NguonKho { ma_kho: "k1".into(), bucket: "kho".into(), tien_to: "boc/2026/".into(), vung: "us-east-1".into() });
        h.run_steps(4);
        assert!(!h.state().boc_tach.man_dau(), "{ctx}: nguồn kho vào màn làm việc để có nút Đồng bộ");
        assert!(co_nhan(&h, "Đồng bộ"), "{ctx}: thiếu nút Đồng bộ");
        assert!(h.query_all_by_value("s3://kho/boc/2026").next().is_some(), "{ctx}: ô đường dẫn phải hiện s3://kho/boc/2026");
        assert!(h.query_all_by_value("RustFS 10.20.0.36").next().is_some() || co_nhan(&h, "RustFS 10.20.0.36"), "{ctx}: ô Nguồn phải hiện tên kho");
        // Đăng xuất kho ở Cấu hình: về Máy tính, chưa có thư mục → màn đầu
        h.state_mut().cfg.boc_tach.kho.clear();
        h.run_steps(4);
        assert!(h.state().boc_tach.man_dau(), "{ctx}: kho đã đăng xuất, chưa có thư mục: màn đầu");
    }
}

/// Nguồn là kho và thư mục đang mở là bộ đệm của nó: thanh đáy có nút "Đổi…" nơi đẩy kết quả; menu có Mặc định, kho đã đăng
/// nhập, "+ Đăng nhập kho…"; chọn kho mở hộp "Chọn nơi lưu", Huỷ đóng. Hai mẫu giao diện.
#[test]
fn boc_tach_hai_mau_thanh_day_co_nut_doi_noi_day_ket_qua() {
    use crate::chuc_nang::boc_tach::core::nguon_s3;
    use crate::chung::luu_tru_s3::kho_dang_nhap::NguonKho;
    for km in HAI_MAU {
        let ctx = km.ten;
        let cfg = cfg_co_kho(km.mau);
        let nguon = NguonKho { ma_kho: "k1".into(), bucket: "kho".into(), tien_to: "boc/2026/".into(), vung: "us-east-1".into() };
        let bo_dem = nguon_s3::thu_muc_bo_dem(crate::chung::du_lieu_an::goc_du_lieu(), cfg.boc_tach.kho[0].loai, &cfg.boc_tach.kho[0].dich_nguon(&nguon));
        std::fs::create_dir_all(&bo_dem).unwrap();
        let mut h = harness_boc_tach(cfg);
        h.state_mut().boc_tach.thu_dat_nguon(nguon);
        h.state_mut().boc_tach.thu_muc = bo_dem.display().to_string();
        h.run_steps(6);
        assert!(co_nhan(&h, "Đổi…"), "{ctx}: thanh đáy thiếu nút Đổi… nơi đẩy kết quả");
        for _ in 0..4 {
            h.get_by_label("Đổi…").hover();
            h.run_steps(2);
            h.get_by_label("Đổi…").click();
            h.run_steps(4);
            if co_nhan(&h, "+ Đăng nhập kho…") {
                break;
            }
        }
        for nhan in ["Mặc định (cạnh thư mục nguồn)", "RustFS 10.20.0.36", "+ Đăng nhập kho…"] {
            assert!(co_nhan(&h, nhan), "{ctx}: menu Đổi… thiếu {nhan}");
        }
        h.get_by_label("RustFS 10.20.0.36").click();
        h.run_steps(6);
        assert_eq!(h.state().boc_tach.ten_hop_kho(), "noi_ket_qua", "{ctx}: chọn kho mở hộp chọn nơi lưu");
        assert!(co_nhan(&h, "Lưu vào thư mục này"), "{ctx}: hộp thiếu nút Lưu vào thư mục này");
        h.get_by_label("Huỷ").click();
        h.run_steps(4);
        assert_eq!(h.state().boc_tach.ten_hop_kho(), "", "{ctx}: Huỷ đóng hộp");
        assert!(h.state().cfg.boc_tach.noi_ket_qua.is_none(), "{ctx}: Huỷ không đổi nơi đẩy");
        let _ = std::fs::remove_dir_all(&bo_dem);
    }
}

/// Cấu hình › Kho đám mây: danh sách kho đã đăng nhập dùng chung (Đổi tên / Đăng xuất) và "+ Đăng nhập kho…" mở hộp đăng
/// nhập; không còn ô nhập vùng, bucket hay thư mục con. Cấu hình › Bóc tách › Nguồn văn bản trỏ sang mục này. Hai mẫu.
#[test]
fn cau_hinh_hai_mau_kho_dam_may_liet_ke_kho_chung_va_mo_hop_dang_nhap() {
    use crate::chuc_nang::boc_tach::gui::cau_hinh::Muc;
    for km in HAI_MAU {
        let ctx = km.ten;
        let mut h = harness(Man::Dem, km.mau, 14);
        h.state_mut().cfg.boc_tach.kho = cfg_co_kho(km.mau).boc_tach.kho;
        h.run_steps(4);
        h.get_by_label("Cấu hình").click();
        h.run_steps(4);
        // Mục Bóc tách › Nguồn văn bản chỉ trỏ sang Kho đám mây
        bam_den(&mut h, Role::Tab, TabCauHinh::BocTach.ten(), |h| h.state().hop_cau_hinh.as_ref().map(|x| x.tab) == Some(TabCauHinh::BocTach));
        h.state_mut().hop_cau_hinh.as_mut().unwrap().bt.muc = Muc::Nguon;
        h.run_steps(4);
        assert!(co_nhan(&h, "Quản lý kho đám mây…"), "{ctx}: Nguồn văn bản thiếu nút sang Kho đám mây");
        for nhan in ["Đổi tên", "Đăng xuất", "Kiểm tra"] {
            assert!(!co_nhan(&h, nhan), "{ctx}: Bóc tách không còn tự quản lý kho: {nhan}");
        }
        h.get_by_label("Quản lý kho đám mây…").click();
        h.run_steps(4);
        assert_eq!(h.state().hop_cau_hinh.as_ref().map(|x| x.tab), Some(TabCauHinh::KhoDamMay), "{ctx}: sang mục Kho đám mây");
        // Kho chưa có khoá trong kho khoá thử: nhóm theo loại, thẻ hiện "Chưa lưu khoá", nút chính Kết nối và nút ⋯
        for nhan in ["RustFS / MinIO (1)", "RustFS 10.20.0.36", "Chưa lưu khoá", "Kết nối", "Thao tác khác", "+ Đăng nhập kho…"] {
            assert!(co_nhan(&h, nhan), "{ctx}: thiếu {nhan}");
        }
        for nhan in ["Bucket", "Thư mục con", "Vùng (region)", "Lưu khoá", "Loại máy chủ"] {
            assert!(!co_nhan(&h, nhan), "{ctx}: form cũ còn {nhan}");
        }
        h.get_by_label("+ Đăng nhập kho…").click();
        h.run_steps(4);
        for nhan in ["Access key", "Secret key", "Tên kho"] {
            assert!(co_nhan(&h, nhan), "{ctx}: hộp đăng nhập thiếu {nhan}");
        }
        // Xoá kho: kho rời khỏi cấu hình ngay (không chờ nút Lưu), không còn mục nào báo chưa lưu
        h.get_by_label("Huỷ").click();
        h.run_steps(4);
        assert!(!h.state().hop_cau_hinh.as_ref().unwrap().doi(TabCauHinh::KhoDamMay));
        h.get_by_label("Thao tác khác").click();
        h.run_steps(4);
        for nhan in ["Kiểm tra", "Đổi tên", "Xoá kho"] {
            assert!(co_nhan(&h, nhan), "{ctx}: menu ⋯ thiếu {nhan}");
        }
        h.get_by_label("Xoá kho").click();
        h.run_steps(4);
        assert_eq!(h.state().hop_cau_hinh.as_ref().unwrap().nhap.boc_tach.kho.len(), 1, "{ctx}: Xoá kho phải hỏi lại trước");
        h.get_by_label("Xoá").click();
        h.run_steps(4);
        let hop = h.state().hop_cau_hinh.as_ref().unwrap();
        assert!(hop.nhap.boc_tach.kho.is_empty(), "{ctx}: Xoá kho bỏ kho khỏi cấu hình");
        assert!(!hop.doi(TabCauHinh::KhoDamMay) && !hop.doi(TabCauHinh::BocTach), "{ctx}: xoá kho lưu ngay");
        assert!(h.state().cfg.boc_tach.kho.is_empty(), "{ctx}: cấu hình đang dùng đã bỏ kho");
    }
}

/// Cấu hình › Bóc tách › Ghi kết quả có thẻ "Kho đám mây": nơi đẩy kết quả, nút Đổi… mở menu có mặc định + kho đã đăng nhập.
#[test]
fn cau_hinh_hai_mau_ghi_ket_qua_co_the_kho_dam_may_voi_nut_doi() {
    use crate::chuc_nang::boc_tach::gui::cau_hinh::Muc;
    for km in HAI_MAU {
        let ctx = km.ten;
        let mut h = harness(Man::Dem, km.mau, 14);
        h.state_mut().cfg.boc_tach.kho = cfg_co_kho(km.mau).boc_tach.kho;
        h.run_steps(4);
        h.get_by_label("Cấu hình").click();
        h.run_steps(4);
        bam_den(&mut h, Role::Tab, TabCauHinh::BocTach.ten(), |h| h.state().hop_cau_hinh.as_ref().map(|x| x.tab) == Some(TabCauHinh::BocTach));
        let bm = kho_bm_co_khoa(&h.state().cfg);
        let hop = h.state_mut().hop_cau_hinh.as_mut().unwrap();
        hop.bt.dat_kho_bi_mat(bm);
        hop.bt.muc = Muc::Ghi;
        h.run_steps(4);
        assert!(co_nhan(&h, "Đẩy kết quả lên") && co_nhan(&h, "Đổi…"), "{ctx}: thiếu hàng nơi đẩy kết quả");
        for _ in 0..4 {
            h.get_by_label("Đổi…").hover();
            h.run_steps(2);
            h.get_by_label("Đổi…").click();
            h.run_steps(4);
            if co_nhan(&h, "+ Đăng nhập kho…") {
                break;
            }
        }
        for nhan in ["Mặc định (cạnh thư mục nguồn)", "RustFS 10.20.0.36", "+ Đăng nhập kho…"] {
            assert!(co_nhan(&h, nhan), "{ctx}: menu Đổi… thiếu {nhan}");
        }
        h.get_by_label("RustFS 10.20.0.36").click();
        h.run_steps(4);
        assert!(co_nhan(&h, "Lưu vào thư mục này") && co_nhan(&h, "+ Thư mục mới"), "{ctx}: hộp Chọn nơi lưu");
        h.get_by_label("Huỷ").click();
        h.run_steps(4);
        assert!(!co_nhan(&h, "Lưu vào thư mục này"), "{ctx}: Huỷ đóng hộp");
        assert!(h.state().hop_cau_hinh.as_ref().unwrap().nhap.boc_tach.noi_ket_qua.is_none(), "{ctx}: Huỷ không đổi nơi đẩy");
    }
}

/// Ảnh màn Bóc tách hai mẫu (giới thiệu, Trường dữ liệu, Kết quả bóc, hộp xác nhận, đang bóc, xong).
/// Chạy: DEMA4_ANH=<thư mục ảnh> cargo test --release chup_boc_tach_hai_mau -- --ignored
#[test]
#[ignore = "cần GPU"]
fn chup_boc_tach_hai_mau() {
    use crate::chuc_nang::boc_tach::gui::ket_qua::TrangThai;
    let Some(anh) = anh_dir() else { return };
    for km in HAI_MAU {
        let (d, mut cfg) = boc_tach_thu(&format!("chup_hai_mau_{}", km.ma), vec![Ok(BT_DAU), Ok(BT_CUOI), Err(500), Ok(BT_DAU), Ok(BT_CUOI)]);
        cfg.giao_dien = CauHinhGiaoDien { mau: km.mau, ..Default::default() };
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1440.0, 900.0)).build_eframe(move |cc| {
            cai_giao_dien(&cc.egui_ctx);
            UngDungChinh { man: Man::BocTach, cfg: cfg.clone(), khoa_bt: Default::default(), ..Default::default() }
        });
        let c = h.ctx.clone();
        let _ = std::fs::remove_file(crate::chuc_nang::boc_tach::core::luu::file_jsonl(&d));
        h.state_mut().boc_tach.chon_thu_muc(d.display().to_string(), &c);
        cho_boc_tach(&mut h, |s| s.boc_tach.files.len() == 3);
        h.state_mut().boc_tach.ncc = Some(NhaCungCap::NoiBo);
        h.state_mut().boc_tach.loai = None;
        chup(&mut h, &anh, &format!("{}-boc-tach-gioi-thieu.png", km.ma));
        h.state_mut().boc_tach.loai = Some(0);
        h.state_mut().boc_tach.tab = crate::chuc_nang::boc_tach::gui::Tab::Truong;
        chup(&mut h, &anh, &format!("{}-boc-tach-truong.png", km.ma));
        h.state_mut().boc_tach.tab = crate::chuc_nang::boc_tach::gui::Tab::KetQua;
        chup(&mut h, &anh, &format!("{}-boc-tach-ket-qua-chua-chay.png", km.ma));
        h.get_by_label("Bắt đầu").click();
        chup(&mut h, &anh, &format!("{}-boc-tach-xac-nhan.png", km.ma));
        if km.mau == MauGiaoDien::RedHat {
            let so = h.get_all_by_label("Bắt đầu").count();
            for k in (0..so).rev() {
                h.get_all_by_label("Bắt đầu").nth(k).unwrap().click();
                h.run_steps(2);
            }
        }
        cho_boc_tach(&mut h, |s| !s.boc_tach.dang_chay() && s.boc_tach.tt.iter().all(|t| !matches!(t, TrangThai::Cho)));
        chup(&mut h, &anh, &format!("{}-boc-tach-xong.png", km.ma));
        h.state_mut().boc_tach.tong_ket = None;
        h.state_mut().boc_tach.kq.i_xem = 0;
        chup(&mut h, &anh, &format!("{}-boc-tach-ket-qua.png", km.ma));
        let _ = std::fs::remove_dir_all(crate::chung::du_lieu_an::thu_muc_an(&d));
        let _ = std::fs::remove_dir_all(d.parent().unwrap());
    }
}

/// Trang chủ: nút ở mép phải thanh menu đổi mẫu (Hiện đại ⇄ Cổ điển), nhãn là tên mẫu sẽ chuyển sang; màn khác không có nút.
#[test]
fn trang_chu_nut_doi_mau_giao_dien() {
    for km in HAI_MAU {
        let mut h = harness(Man::TrangChu, km.mau, 14);
        h.run_steps(4);
        h.get_by_label(km.nut_doi).click();
        h.run_steps(4);
        let kia = HAI_MAU.into_iter().find(|k| k.mau != km.mau).unwrap();
        assert_eq!(h.state().cfg.giao_dien.mau, kia.mau, "{}: bấm nút đổi mẫu chưa áp", km.ten);
        assert!(h.query_by_label(kia.nut_doi).is_some(), "{}: nút đổi thành \"{}\"", km.ten, kia.nut_doi);
    }
    let mut h = harness(Man::Dem, MauGiaoDien::RedHat, 14);
    h.run_steps(4);
    assert!(h.query_by_label("Cổ điển").is_none(), "nút đổi mẫu chỉ có ở Trang chủ");
}

/// Đang mở Cấu hình (chưa sửa gì): bấm Trang chủ trên thanh menu thì đóng Cấu hình và về Trang chủ.
#[test]
fn cau_hinh_bam_trang_chu_roi_cau_hinh() {
    for km in HAI_MAU {
        let mut h = harness(Man::Dem, km.mau, 14);
        h.run_steps(4);
        h.get_by_label("Cấu hình").click();
        h.run_steps(4);
        assert!(h.state().hop_cau_hinh.is_some(), "{}: Cấu hình chưa mở", km.ten);
        h.get_by_label("Trang chủ").click();
        h.run_steps(4);
        assert!(h.state().hop_cau_hinh.is_none(), "{}: bấm Trang chủ phải đóng Cấu hình", km.ten);
        assert_eq!(h.state().man, Man::TrangChu, "{}: bấm Trang chủ phải về Trang chủ", km.ten);
    }
}
