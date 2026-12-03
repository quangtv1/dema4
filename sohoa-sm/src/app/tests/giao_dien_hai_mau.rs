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
    /// Nhãn mục trong ô Mẫu giao diện
    ten_muc: &'static str,
}

const HAI_MAU: [KieuMau; 2] = [
    KieuMau { ten: "Red Hat Console", ma: "redhat", mau: MauGiaoDien::RedHat, ten_muc: "Red Hat Console (mặc định)" },
    KieuMau { ten: "Cổ điển", ma: "codien", mau: MauGiaoDien::CoDien, ten_muc: "Cổ điển" },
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
/// có nhãn; Ký số Cổ điển không có "Danh sách chứng thư".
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
                if matches!(man, Man::ChuanTen | Man::Aip) {
                    assert!(co_nhan(&h, "Chức năng này chưa dùng được"), "{ctx}: thiếu nhãn chưa dùng được");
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

/// Màn làm việc có thư mục: Đếm, Tách (phân tích → nút Tách → hộp xác nhận Huỷ), Xóa ghim, Ký số vào được và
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
        }
    }
}

/// Cấu hình: mỗi mục mở đúng tab; Giao diện đổi mẫu → vẫn ở mục Giao diện, `cfg.giao_dien.mau` đổi; đổi cỡ chữ →
/// `co_chu` đổi; Quay lại đóng hộp.
#[test]
fn cau_hinh_hai_mau_moi_muc_mo_dung_tab_va_doi_giao_dien() {
    for km in HAI_MAU {
        let ctx = km.ten;
        let mut h = harness(Man::Dem, km.mau, 14);
        h.run_steps(4);
        h.get_by_label("Cấu hình").click();
        h.run_steps(4);
        for tab in [TabCauHinh::Dem, TabCauHinh::Tach, TabCauHinh::MucLuc, TabCauHinh::BocTach, TabCauHinh::XoaGhim, TabCauHinh::KySo, TabCauHinh::ScanCanon, TabCauHinh::GiaoDien, TabCauHinh::DuLieu] {
            bam_den(&mut h, Role::Tab, tab.ten(), |h| h.state().hop_cau_hinh.as_ref().map(|x| x.tab) == Some(tab));
            assert_eq!(h.state().hop_cau_hinh.as_ref().map(|x| x.tab), Some(tab), "{ctx}: mục {} không mở", tab.ten());
        }

        let kia = HAI_MAU.into_iter().find(|k| k.mau != km.mau).unwrap();
        bam_den(&mut h, Role::Tab, "Giao diện", |h| h.state().hop_cau_hinh.as_ref().map(|x| x.tab) == Some(TabCauHinh::GiaoDien));
        bam_den(&mut h, Role::ComboBox, "Mẫu giao diện", |h| co_nhan(h, kia.ten_muc));
        // Mục trong danh sách thả: rê trước rồi bấm (như chuột thật)
        for _ in 0..4 {
            h.get_by_label(kia.ten_muc).hover();
            h.run_steps(2);
            h.get_by_label(kia.ten_muc).click();
            h.run_steps(6);
            if h.state().cfg.giao_dien.mau == kia.mau {
                break;
            }
        }
        assert_eq!(h.state().cfg.giao_dien.mau, kia.mau, "{ctx}: đổi mẫu chưa áp");
        assert_eq!(h.state().hop_cau_hinh.as_ref().map(|x| x.tab), Some(TabCauHinh::GiaoDien), "{ctx}: đổi mẫu phải ở lại mục Giao diện");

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
