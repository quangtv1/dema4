//! Chụp ảnh màn hình các màn (chạy tay: `cargo test --release -- --ignored chup_`).

use std::sync::mpsc;

use super::*;

/// Ảnh màn Xóa ghim (thanh menu + màn, đã mở thư mục mẫu) cùng tỉ lệ ảnh prototype chụp ở 1,25×.
/// Chạy: DEMA4_MAU_XG=<thư mục PDF mẫu> DEMA4_ANH=<thư mục ảnh> cargo test --release -- --ignored chup_xoa_ghim_doi_chieu
#[test]
#[ignore = "cần GPU và thư mục mẫu"]
fn chup_xoa_ghim_doi_chieu() {
    let (Some(mau), Some(anh)) = (std::env::var_os("DEMA4_MAU_XG"), std::env::var_os("DEMA4_ANH")) else { return };
    let mau = PathBuf::from(mau);
    let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(2061.0, 1076.0)).with_pixels_per_point(1.25).build_eframe(move |cc| {
        cai_giao_dien(&cc.egui_ctx);
        let mut app = UngDungChinh { man: Man::XoaGhim, cfg: crate::chung::cau_hinh::CauHinh::default(), ..Default::default() };
        app.xoa_ghim.mo_thu_muc(mau.clone());
        app
    });
    for _ in 0..90 {
        h.run_steps(1);
        std::thread::sleep(Duration::from_millis(40));
    }
    h.render().unwrap().save(PathBuf::from(anh).join("app-xoa-ghim.png")).unwrap();
}

/// Chụp màn Xóa ghim (`crop` = false) hoặc Crop (`crop` = true) rộng `rong` điểm, đã mở thư mục mẫu, lưu `<ten>`.
fn chup_man_xoa_ghim(mau: &std::path::Path, anh: &std::path::Path, ten: &str, rong: f32, crop: bool) {
    let mau = mau.to_path_buf();
    let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(rong, 900.0)).with_pixels_per_point(1.0).build_eframe(move |cc| {
        cai_giao_dien(&cc.egui_ctx);
        let mut app = UngDungChinh { man: Man::XoaGhim, cfg: crate::chung::cau_hinh::CauHinh::default(), ..Default::default() };
        app.xoa_ghim.mo_thu_muc(mau.clone());
        app
    });
    let cho = |h: &mut egui_kittest::Harness<'_, UngDungChinh>, n: usize| {
        for _ in 0..n {
            h.run_steps(1);
            std::thread::sleep(Duration::from_millis(40));
        }
    };
    cho(&mut h, 60);
    if crop {
        use egui_kittest::kittest::Queryable;
        h.get_by_label("Crop").click();
        cho(&mut h, 20);
    }
    h.render().unwrap().save(anh.join(ten)).unwrap();
}

/// Chụp màn Xóa ghim (cả thanh menu) ở trạng thái tương ứng `#hash` của prototype, rộng `rong` × 870 (ảnh prototype 900
/// gồm thanh tiêu đề giả 30 px), lưu `<ra>/<hash>.png`.
/// `thu_muc` = thư mục mở sẵn (`None` = màn đầu); `nghi` = chờ dữ liệu Scan hướng đã đọc.
fn chup_trang_thai_xg(thu_muc: Option<&std::path::Path>, nghi: bool, hash: &str, rong: f32, ra: &std::path::Path) {
    use crate::chuc_nang::xoa_ghim::gui::tests::chup as tt;
    use egui_kittest::kittest::Queryable;
    let mo = thu_muc.map(|p| p.to_path_buf());
    let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(rong, 870.0)).with_pixels_per_point(1.0).build_eframe(move |cc| {
        cai_giao_dien(&cc.egui_ctx);
        let mut app = UngDungChinh { man: Man::XoaGhim, cfg: crate::chung::cau_hinh::CauHinh::default(), ..Default::default() };
        if let Some(p) = &mo {
            app.xoa_ghim.mo_thu_muc(p.clone());
        }
        app
    });
    let cho = |h: &mut egui_kittest::Harness<'_, UngDungChinh>, n: usize| {
        for _ in 0..n {
            h.run_steps(1);
            std::thread::sleep(Duration::from_millis(40));
        }
    };
    let cho_den = |h: &mut egui_kittest::Harness<'_, UngDungChinh>, dk: &dyn Fn(&UngDungChinh) -> bool| {
        let het = Instant::now() + Duration::from_secs(30);
        while !dk(h.state()) && Instant::now() < het {
            h.run_steps(1);
            std::thread::sleep(Duration::from_millis(20));
        }
    };
    cho(&mut h, 5);
    if thu_muc.is_some() {
        cho_den(&mut h, &|a| tt::san_sang(&a.xoa_ghim, nghi));
        cho(&mut h, 20);
        let ctx = h.ctx.clone();
        tt::dat(&mut h.state_mut().xoa_ghim, &ctx, hash);
    }
    match hash {
        "mo-quet" => cho(&mut h, 3),
        "mo-thuc-hien" | "mo-chua-duyet" => {
            cho_den(&mut h, &|a| !tt::dang_cho_nghi(&a.xoa_ghim));
            cho(&mut h, 10);
        }
        "mo-menu" => {
            cho(&mut h, 10);
            if let Some(o) = tt::o_trang_goc(&h.state().xoa_ghim, 0) {
                let p = o.left_top() + egui::vec2(o.width() * 0.93, o.height() * 0.05);
                h.hover_at(p);
                h.run_steps(2);
                for nhan in [true, false] {
                    h.event(egui::Event::PointerButton { pos: p, button: egui::PointerButton::Secondary, pressed: nhan, modifiers: egui::Modifiers::NONE });
                }
                cho(&mut h, 5);
            }
        }
        "mo-tep" => {
            h.get_by_label("Tệp tin").click();
            cho(&mut h, 5);
        }
        "mo-cfg" => {
            use crate::chuc_nang::cau_hinh::gui::hop_cau_hinh::{HopCauHinh, TabCauHinh};
            let ctx = h.ctx.clone();
            let hop = HopCauHinh::moi(&h.state().cfg, TabCauHinh::XoaGhim);
            h.state_mut().mo_cau_hinh(&ctx, hop);
            cho(&mut h, 10);
        }
        _ => cho(&mut h, 40),
    }
    std::fs::create_dir_all(ra).unwrap();
    h.render().unwrap().save(ra.join(format!("{hash}.png"))).unwrap();
}

/// Các trạng thái màn Xóa ghim tương ứng hash của prototype (`plans/…prototype-man-xoa-ghim/`) để đặt cạnh nhau: 1600 × 870
/// vào `<DEMA4_ANH>/app/`, #trong / #mo / #mo-cat-giu thêm bản 1900 × 870 (thanh công cụ đủ chữ) vào `<DEMA4_ANH>/app1900/`.
/// `DEMA4_TRANG_THAI=mo,mo-cat` chỉ chụp các hash này. Chạy:
/// DEMA4_MAU_XG=<thư mục PDF mẫu> DEMA4_ANH=<thư mục ảnh> cargo test --release -- --ignored chup_xoa_ghim_trang_thai
#[test]
#[ignore = "cần GPU và thư mục mẫu"]
fn chup_xoa_ghim_trang_thai() {
    let (Some(mau), Some(anh)) = (std::env::var_os("DEMA4_MAU_XG"), std::env::var_os("DEMA4_ANH")) else { return };
    let (mau, anh) = (PathBuf::from(mau), PathBuf::from(anh));
    let chi: Option<Vec<String>> = std::env::var("DEMA4_TRANG_THAI").ok().map(|v| v.split(',').map(|x| x.trim().to_string()).collect());
    let can = |hash: &str| chi.as_ref().is_none_or(|ds| ds.iter().any(|x| x == hash));
    let nghi = crate::chuc_nang::xoa_ghim::gui::tests::chup::thu_muc_nghi();
    // (hash, thư mục mở, cần dữ liệu Nghi)
    let ds: [(&str, Option<&std::path::Path>, bool); 18] = [
        ("trong", None, false),
        ("mo", Some(&mau), false),
        ("mo-chon", Some(&mau), false),
        ("mo-cat", Some(&mau), false),
        ("mo-cat-giu", Some(&mau), false),
        ("mo-nghieng", Some(&mau), false),
        ("mo-quet", Some(&mau), false),
        ("mo-nghi-trang", Some(&nghi), true),
        ("mo-nghi-xoay", Some(&nghi), true),
        ("mo-nghi-xoay-to", Some(&nghi), true),
        ("mo-trang", Some(&nghi), true),
        ("mo-hoi-scan", Some(&nghi), true),
        ("mo-to", Some(&mau), false),
        ("mo-chua-duyet", Some(&nghi), true),
        ("mo-thuc-hien", Some(&mau), false),
        ("mo-menu", Some(&mau), false),
        ("mo-tep", Some(&mau), false),
        ("mo-cfg", Some(&mau), false),
    ];
    // Mỗi lần chụp mở 1 bản chép riêng của thư mục mẫu, đuôi PDF thêm 1 dòng chú thích → id nội dung mới, vùng / xoay /
    // nghiêng của trạng thái trước không lẫn sang (kho lưu theo id nội dung và theo thư mục)
    let ban_rieng = |tm: &std::path::Path, ten: &str| -> PathBuf {
        let d = std::env::temp_dir().join(format!("dema4_chup_xg_{ten}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        for f in std::fs::read_dir(tm).unwrap().flatten().filter(|f| f.path().extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf"))) {
            let mut b = std::fs::read(f.path()).unwrap();
            b.extend_from_slice(format!("\n%chup {ten} {}\n", std::process::id()).as_bytes());
            std::fs::write(d.join(f.file_name()), b).unwrap();
        }
        d
    };
    for (hash, tm, can_nghi) in ds {
        for (rong, thu_muc) in [(1600.0, "app"), (1900.0, "app1900")] {
            if !can(hash) || (rong > 1600.0 && !matches!(hash, "trong" | "mo" | "mo-cat-giu")) {
                continue;
            }
            let rieng = tm.filter(|_| !can_nghi).map(|p| ban_rieng(p, &format!("{hash}_{rong}")));
            chup_trang_thai_xg(rieng.as_deref().or(tm), can_nghi, hash, rong, &anh.join(thu_muc));
            if let Some(d) = rieng {
                let _ = std::fs::remove_dir_all(d);
            }
        }
    }
    let _ = std::fs::remove_dir_all(&nghi);
}

/// Ảnh màn Xóa ghim và Crop ở 1900 / 1700 px (thanh công cụ đủ chữ). Chạy:
/// DEMA4_MAU_XG=<thư mục PDF mẫu> DEMA4_ANH=<thư mục ảnh> cargo test --release -- --ignored chup_xoa_ghim_rong
#[test]
#[ignore = "cần GPU và thư mục mẫu"]
fn chup_xoa_ghim_rong() {
    let (Some(mau), Some(anh)) = (std::env::var_os("DEMA4_MAU_XG"), std::env::var_os("DEMA4_ANH")) else { return };
    for rong in [1900.0, 1700.0] {
        for (crop, ten) in [(false, "xoa-ghim"), (true, "crop")] {
            chup_man_xoa_ghim(&PathBuf::from(&mau), &PathBuf::from(&anh), &format!("xg-{ten}-{rong}.png"), rong, crop);
        }
    }
}

/// Ảnh màn Xóa ghim và Crop ở 1500 / 1300 px (thanh công cụ thu gọn, không chồng nút). Chạy như `chup_xoa_ghim_rong`.
#[test]
#[ignore = "cần GPU và thư mục mẫu"]
fn chup_xoa_ghim_hep() {
    let (Some(mau), Some(anh)) = (std::env::var_os("DEMA4_MAU_XG"), std::env::var_os("DEMA4_ANH")) else { return };
    for rong in [1500.0, 1300.0] {
        for (crop, ten) in [(false, "xoa-ghim"), (true, "crop")] {
            chup_man_xoa_ghim(&PathBuf::from(&mau), &PathBuf::from(&anh), &format!("xg-{ten}-{rong}.png"), rong, crop);
        }
    }
}

/// Ảnh trang Cấu hình 1600 × 900 để đặt cạnh ảnh prototype (`plans/…prototype-cau-hinh-toan-cua-so/assets/`).
/// Chạy: DEMA4_ANH=<thư mục ảnh> cargo test --release -- --ignored chup_trang_cau_hinh
#[test]
#[ignore = "cần GPU"]
fn chup_trang_cau_hinh() {
    use crate::chuc_nang::cau_hinh::gui::hop_cau_hinh::TabCauHinh;
    let thu_muc_anh = PathBuf::from(std::env::var("DEMA4_ANH").expect("DEMA4_ANH"));
    type Sua = fn(&mut crate::chuc_nang::cau_hinh::gui::hop_cau_hinh::HopCauHinh);
    let chup = |ten: &str, man: Man, tab: TabCauHinh, nho: bool, thu: bool, sua: Option<Sua>| {
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1600.0, 900.0)).with_pixels_per_point(1.0).build_eframe(move |cc| {
            cai_giao_dien(&cc.egui_ctx);
            let cfg = crate::chung::cau_hinh::CauHinh { ch_cua_so_nho: nho, ch_thu_ds: thu, ..Default::default() };
            let mut app = UngDungChinh { man, cfg: cfg.clone(), ..Default::default() };
            app.mo_cau_hinh(&cc.egui_ctx, crate::chuc_nang::cau_hinh::gui::hop_cau_hinh::HopCauHinh::moi(&cfg, tab));
            if let Some(f) = sua {
                f(app.hop_cau_hinh.as_mut().unwrap());
            }
            app
        });
        for _ in 0..6 {
            h.run_steps(1);
            std::thread::sleep(Duration::from_millis(30));
        }
        h.render().unwrap().save(thu_muc_anh.join(ten)).unwrap();
    };
    // 2 chức năng chưa lưu (Tách, Xóa ghim)
    let sua: Sua = |h| {
        h.nhap.nguong_nghi = 3.5;
        h.nhap.xoa_ghim.lo_10 = false;
    };
    chup("ch-dem.png", Man::Dem, TabCauHinh::Dem, false, false, None);
    chup("ch-tach.png", Man::Tach, TabCauHinh::Tach, false, false, None);
    chup("ch-ml.png", Man::MucLuc, TabCauHinh::MucLuc, false, false, None);
    chup("ch-bt.png", Man::BocTach, TabCauHinh::BocTach, false, false, None);
    chup("ch-bt-gemini.png", Man::BocTach, TabCauHinh::BocTach, false, false, Some(|h| h.bt.ncc = NhaCungCap::Gemini));
    chup("ch-bt-ghi.png", Man::BocTach, TabCauHinh::BocTach, false, false, Some(|h| h.bt.muc = crate::chuc_nang::boc_tach::gui::cau_hinh::Muc::Ghi));
    chup("ch-xg.png", Man::XoaGhim, TabCauHinh::XoaGhim, false, false, None);
    chup("ch-ks.png", Man::Ky, TabCauHinh::KySo, false, false, None);
    chup("ch-sc.png", Man::ScanCanon, TabCauHinh::ScanCanon, false, false, None);
    chup("ch-chung.png", Man::Tach, TabCauHinh::Chung, false, false, None);
    chup("ch-chua-luu.png", Man::Tach, TabCauHinh::Tach, false, false, Some(sua));
    chup("ch-cua-so-nho.png", Man::Tach, TabCauHinh::Tach, true, false, Some(sua));
    chup("ch-thu-nho.png", Man::Tach, TabCauHinh::Tach, false, true, Some(sua));
}

/// Chụp màn Đếm sau khi đếm xong thư mục mẫu 1 (cùng biến môi trường như `chup_man_tach`).
#[test]
#[ignore = "cần GPU và thư mục mẫu"]
fn chup_man_dem() {
    let mau = crate::chuc_nang::tach_van_ban::core::thu_muc_mau().expect("DEMA4_MAU_TACH");
    let thu_muc_anh = PathBuf::from(std::env::var("DEMA4_ANH").expect("DEMA4_ANH"));
    let mut harness = egui_kittest::Harness::builder().with_size(egui::vec2(1200.0, 760.0)).with_pixels_per_point(1.5).build_eframe(|cc| {
        cai_giao_dien(&cc.egui_ctx);
        let mut app = UngDungChinh { man: Man::Dem, ..Default::default() };
        app.cfg = crate::chung::cau_hinh::CauHinh::default();
        app.dem.thu_muc = mau.join("pdf_goc").display().to_string();
        app
    });
    harness.run_steps(2);
    harness.render().unwrap().save(thu_muc_anh.join("dem_mo_dau.png")).unwrap();
    let ctx = harness.ctx.clone();
    harness.state_mut().dem.bat_dau_dem(&ctx);
    let bat_dau = Instant::now();
    while harness.state().dem.dang_dem.is_some() && bat_dau.elapsed() < Duration::from_secs(120) {
        harness.run_steps(1);
        std::thread::sleep(Duration::from_millis(50));
    }
    harness.run_steps(3);
    harness.render().unwrap().save(thu_muc_anh.join("dem_ket_qua.png")).unwrap();
}

/// Chụp màn Tách sau khi phân tích thư mục mẫu 1.
/// Chạy: DEMA4_MAU_TACH=<thư mục mẫu> DEMA4_ANH=<thư mục ảnh> cargo test --release -- --ignored chup_man_tach
#[test]
#[ignore = "cần GPU và thư mục mẫu"]
fn chup_man_tach() {
    let mau = crate::chuc_nang::tach_van_ban::core::thu_muc_mau().expect("DEMA4_MAU_TACH");
    let thu_muc_anh = PathBuf::from(std::env::var("DEMA4_ANH").expect("DEMA4_ANH"));
    let mut harness = egui_kittest::Harness::builder().with_size(egui::vec2(1200.0, 760.0)).with_pixels_per_point(1.5).build_eframe(|cc| {
        cai_giao_dien(&cc.egui_ctx);
        let mut app = UngDungChinh { man: Man::Tach, ..Default::default() };
        app.cfg = crate::chung::cau_hinh::CauHinh::default();
        app.tach.thu_muc = mau.join("pdf_goc").display().to_string();
        app
    });
    // Vừa chọn thư mục, chưa Phân tích: cột trái hiện ngay tên các PDF
    for _ in 0..30 {
        harness.run_steps(1);
        std::thread::sleep(Duration::from_millis(50));
    }
    harness.render().unwrap().save(thu_muc_anh.join("tach_0_xem_truoc.png")).unwrap();
    let ch = harness.state().cfg.cau_hinh_phan_tich();
    harness.state_mut().tach.bam_phan_tich(&ch);
    let bat_dau = Instant::now();
    while harness.state().tach.dang_chay() && bat_dau.elapsed() < Duration::from_secs(120) {
        harness.run_steps(1);
        std::thread::sleep(Duration::from_millis(50));
    }
    // Chờ luồng ảnh nhỏ render các ô đang hiện
    for _ in 0..40 {
        harness.run_steps(1);
        std::thread::sleep(Duration::from_millis(50));
    }
    harness.render().unwrap().save(thu_muc_anh.join("tach_1_tat_ca.png")).unwrap();
    // Chọn 1 trang ở cuối danh sách → cột trái đánh dấu + tự cuộn tới hồ sơ; rồi thu gọn cột, rồi tìm
    let cuoi = harness.state().tach.thu_tu_hien().last().copied();
    if let Some(k) = cuoi {
        harness.state_mut().tach.chon.chon_rieng(k);
    }
    harness.run_steps(3);
    harness.render().unwrap().save(thu_muc_anh.join("tach_1b_dang_xem.png")).unwrap();
    harness.state_mut().tach.trai_gon = true;
    harness.run_steps(3);
    harness.render().unwrap().save(thu_muc_anh.join("tach_1c_gon.png")).unwrap();
    harness.state_mut().tach.trai_gon = false;
    harness.state_mut().tach.chon.bo_het();
    harness.state_mut().tach.loc = crate::chuc_nang::tach_van_ban::gui::bang_trang::Loc::NghiTrang;
    harness.run_steps(2);
    let dau = harness.state().tach.thu_tu_hien().first().copied();
    if let Some(k) = dau {
        harness.state_mut().tach.chon.chon_rieng(k);
    }
    for _ in 0..20 {
        harness.run_steps(1);
        std::thread::sleep(Duration::from_millis(50));
    }
    harness.render().unwrap().save(thu_muc_anh.join("tach_2_nghi_trang.png")).unwrap();
    let cfg = harness.state().cfg.clone();
    harness.state_mut().hop_cau_hinh = Some(crate::chuc_nang::cau_hinh::gui::hop_cau_hinh::HopCauHinh::moi(&cfg, crate::chuc_nang::cau_hinh::gui::hop_cau_hinh::TabCauHinh::Tach));
    harness.run_steps(3);
    harness.render().unwrap().save(thu_muc_anh.join("tach_3_cau_hinh.png")).unwrap();
    let mut cfg_dem = cfg.clone();
    cfg_dem.ranh_gioi[3] = 380.0;
    let mut hop = crate::chuc_nang::cau_hinh::gui::hop_cau_hinh::HopCauHinh::moi(&cfg_dem, crate::chuc_nang::cau_hinh::gui::hop_cau_hinh::TabCauHinh::Dem);
    hop.dat_o_thu("370");
    harness.state_mut().hop_cau_hinh = Some(hop);
    harness.run_steps(3);
    harness.render().unwrap().save(thu_muc_anh.join("tach_4_cau_hinh_dem.png")).unwrap();
    // Hộp Cấu hình với giá trị mặc định, đủ 3 tab (ảnh README)
    for (ten, tab) in [("cau_hinh_dem", crate::chuc_nang::cau_hinh::gui::hop_cau_hinh::TabCauHinh::Dem), ("cau_hinh_tach", crate::chuc_nang::cau_hinh::gui::hop_cau_hinh::TabCauHinh::Tach), ("cau_hinh_muc_luc", crate::chuc_nang::cau_hinh::gui::hop_cau_hinh::TabCauHinh::MucLuc)] {
        harness.state_mut().hop_cau_hinh = Some(crate::chuc_nang::cau_hinh::gui::hop_cau_hinh::HopCauHinh::moi(&cfg, tab));
        harness.run_steps(3);
        harness.render().unwrap().save(thu_muc_anh.join(format!("{ten}.png"))).unwrap();
    }
    harness.state_mut().hop_cau_hinh = None;
    harness.state_mut().tro_giup = Some(crate::app::tro_giup::HopTroGiup::HuongDan(crate::app::tro_giup::TabHuongDan::Tach));
    harness.run_steps(3);
    harness.render().unwrap().save(thu_muc_anh.join("tach_5_huong_dan.png")).unwrap();
    // Tab Văn bản: Lưới, 1 trang 100 %, 2 trang 75 %, hộp phóng to
    harness.state_mut().tro_giup = None;
    harness.state_mut().tach.tab = crate::chuc_nang::tach_van_ban::gui::Tab::VanBan;
    harness.state_mut().tach.vb = std::env::var("DEMA4_VB").ok().and_then(|v| v.parse().ok()).unwrap_or(1);
    for (ten, che_do, ty_le) in [("tach_6_vb_luoi", crate::chung::cau_hinh::CheDoVb::Luoi, 100), ("tach_7_vb_1trang", crate::chung::cau_hinh::CheDoVb::MotTrang, 100), ("tach_8_vb_2trang", crate::chung::cau_hinh::CheDoVb::HaiTrang, 75)] {
        harness.state_mut().cfg.che_do_vb = che_do;
        harness.state_mut().cfg.ty_le_vb = ty_le;
        for _ in 0..30 {
            harness.run_steps(1);
            std::thread::sleep(Duration::from_millis(50));
        }
        harness.render().unwrap().save(thu_muc_anh.join(format!("{ten}.png"))).unwrap();
    }
    let ds = harness.state().tach.thu_tu_hien().to_vec();
    harness.state_mut().tach.phong_to = Some(crate::chuc_nang::tach_van_ban::gui::phong_to::PhongTo::moi(ds.clone(), ds[0]));
    for _ in 0..30 {
        harness.run_steps(1);
        std::thread::sleep(Duration::from_millis(50));
    }
    harness.render().unwrap().save(thu_muc_anh.join("tach_9_phong_to.png")).unwrap();
    // Hộp phóng to ở tab Hồ sơ (có S I B)
    harness.state_mut().tach.phong_to = None;
    harness.state_mut().tach.tab = crate::chuc_nang::tach_van_ban::gui::Tab::HoSo;
    harness.state_mut().tach.loc = crate::chuc_nang::tach_van_ban::gui::bang_trang::Loc::TatCa;
    harness.run_steps(2);
    let ds = harness.state().tach.thu_tu_hien().to_vec();
    harness.state_mut().tach.phong_to = Some(crate::chuc_nang::tach_van_ban::gui::phong_to::PhongTo::moi(ds.clone(), ds[ds.len().min(10) - 1]));
    for _ in 0..20 {
        harness.run_steps(1);
        std::thread::sleep(Duration::from_millis(50));
    }
    harness.render().unwrap().save(thu_muc_anh.join("tach_9b_phong_to_hs.png")).unwrap();
    // Hộp phóng to trong bộ lọc Nghi trắng: có thanh hỏi duyệt như lưới
    harness.state_mut().tach.phong_to = None;
    harness.state_mut().tach.loc = crate::chuc_nang::tach_van_ban::gui::bang_trang::Loc::NghiTrang;
    harness.run_steps(2);
    let ds = harness.state().tach.thu_tu_hien().to_vec();
    if let Some(&k) = ds.first() {
        harness.state_mut().tach.phong_to = Some(crate::chuc_nang::tach_van_ban::gui::phong_to::PhongTo::moi(ds.clone(), k));
        for _ in 0..30 {
            harness.run_steps(1);
            std::thread::sleep(Duration::from_millis(50));
        }
        harness.render().unwrap().save(thu_muc_anh.join("tach_9c_phong_to_nghi.png")).unwrap();
    }
}

/// Chụp lúc đang Phân tích (bản sao thư mục mẫu không có cache): vạch tiến độ hồ sơ ở cột trái.
/// Chạy: DEMA4_MAU_TACH=<thư mục mẫu> DEMA4_ANH=<thư mục ảnh> cargo test -- --ignored chup_dang_phan_tich
#[test]
#[ignore = "cần GPU và thư mục mẫu"]
fn chup_dang_phan_tich() {
    let mau = crate::chuc_nang::tach_van_ban::core::thu_muc_mau().expect("DEMA4_MAU_TACH");
    let thu_muc_anh = PathBuf::from(std::env::var("DEMA4_ANH").expect("DEMA4_ANH"));
    let ban_sao = std::env::temp_dir().join(format!("dema4_dang_pt_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&ban_sao);
    std::fs::create_dir_all(&ban_sao).unwrap();
    for f in std::fs::read_dir(mau.join("pdf_goc")).unwrap().flatten() {
        if f.path().extension().is_some_and(|e| e == "pdf") {
            std::fs::copy(f.path(), ban_sao.join(f.file_name())).unwrap();
        }
    }
    let tm = ban_sao.display().to_string();
    let mut harness = egui_kittest::Harness::builder().with_size(egui::vec2(1200.0, 760.0)).with_pixels_per_point(1.5).build_eframe(move |cc| {
        cai_giao_dien(&cc.egui_ctx);
        let mut app = UngDungChinh { man: Man::Tach, ..Default::default() };
        app.cfg = crate::chung::cau_hinh::CauHinh::default();
        app.tach.thu_muc = tm.clone();
        let ch = app.cfg.cau_hinh_phan_tich();
        app.tach.bam_phan_tich(&ch);
        app
    });
    let bat_dau = Instant::now();
    let mut lan = 0;
    while harness.state().tach.dang_chay() && bat_dau.elapsed() < Duration::from_secs(120) {
        harness.run_steps(1);
        std::thread::sleep(Duration::from_millis(50));
        lan += 1;
        if lan % 40 == 0 && lan <= 160 {
            harness.render().unwrap().save(thu_muc_anh.join(format!("dang_pt_{lan}.png"))).unwrap();
        }
    }
    let _ = std::fs::remove_dir_all(&ban_sao);
}

/// Vẽ giao diện ra ảnh PNG (không mở cửa sổ) từ một file chi tiết thật để xem bố cục.
/// Chạy: DEMA4_MAU=<..._dem_chitiet.txt> DEMA4_ANH=<thư mục ảnh> cargo test -- --ignored chup_giao_dien
/// Chụp hộp Cấu hình (2 tab) và Hướng dẫn để so với prototype. Chạy: DEMA4_ANH=<thư mục ảnh> cargo test -- --ignored chup_hop
#[test]
#[ignore = "cần GPU, chỉ chạy tay khi chỉnh giao diện"]
fn chup_hop() {
    use egui_kittest::kittest::Queryable;
    let thu_muc_anh = PathBuf::from(std::env::var("DEMA4_ANH").expect("DEMA4_ANH"));
    for (ten, tab) in [("ch_dem", "Đếm trang A4"), ("ch_tach", "Tách PDF")] {
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1100.0, 720.0)).with_pixels_per_point(1.5).build_eframe(|cc| {
            cai_giao_dien(&cc.egui_ctx);
            UngDungChinh { man: Man::Dem, cfg: crate::chung::cau_hinh::CauHinh::default(), ..Default::default() }
        });
        h.run();
        h.get_by_label("Cấu hình").click();
        h.run();
        h.get_by_label(tab).click();
        h.run_steps(4);
        h.render().unwrap().save(thu_muc_anh.join(format!("{ten}.png"))).unwrap();
    }
    use crate::app::tro_giup::{HopTroGiup, TabHuongDan};
    let hop_mau = |ten: &str| match ten {
        "hd_dem" => HopTroGiup::HuongDan(TabHuongDan::Dem),
        "hd_tach" => HopTroGiup::HuongDan(TabHuongDan::Tach),
        "thong_tin" => HopTroGiup::ThongTin,
        _ => {
            let (gui, nhan) = mpsc::channel();
            gui.send(Ok("v9.9.9".to_string())).unwrap();
            HopTroGiup::CapNhat { nhan, kq: None, tu_kiem: true }
        }
    };
    for ten in ["hd_dem", "hd_tach", "thong_tin", "cap_nhat"] {
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1100.0, 720.0)).with_pixels_per_point(1.5).build_eframe(|cc| {
            cai_giao_dien(&cc.egui_ctx);
            UngDungChinh { man: Man::Dem, cfg: crate::chung::cau_hinh::CauHinh::default(), tro_giup: Some(hop_mau(ten)), ..Default::default() }
        });
        h.run_steps(4);
        h.render().unwrap().save(thu_muc_anh.join(format!("{ten}.png"))).unwrap();
    }
    {
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1100.0, 720.0)).with_pixels_per_point(1.5).build_eframe(|cc| {
            cai_giao_dien(&cc.egui_ctx);
            UngDungChinh { man: Man::Ky, cfg: crate::chung::cau_hinh::CauHinh::default(), ..Default::default() }
        });
        h.run_steps(4);
        h.render().unwrap().save(thu_muc_anh.join("ky_mo_dau.png")).unwrap();
    }
    for ten in ["chua_tach", "phan_tich_lai", "dang_tach", "tach_xong", "het_luot", "het_luot_offline"] {
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1100.0, 720.0)).with_pixels_per_point(1.5).build_eframe(|cc| {
            cai_giao_dien(&cc.egui_ctx);
            let mut app = UngDungChinh { man: Man::Tach, cfg: crate::chung::cau_hinh::CauHinh::default(), ..Default::default() };
            app.tach.mo_popup_mau(ten);
            app
        });
        h.run_steps(4);
        h.render().unwrap().save(thu_muc_anh.join(format!("{ten}.png"))).unwrap();
    }
}

/// Trang chủ và màn đầu D1 của mọi chức năng (kể cả ba màn đang phát triển).
/// Chạy: DEMA4_ANH=<thư mục ảnh> cargo test --release -- --ignored chup_gioi_thieu
#[test]
#[ignore = "cần GPU"]
fn chup_gioi_thieu() {
    let thu_muc_anh = PathBuf::from(std::env::var("DEMA4_ANH").expect("DEMA4_ANH"));
    for (man, ten) in [(Man::TrangChu, "gt_trang_chu.png"), (Man::Dem, "gt_dem.png"), (Man::Tach, "gt_tach.png"), (Man::MucLuc, "gt_muc_luc.png"), (Man::BocTach, "gt_boc_tach.png"), (Man::XoaGhim, "gt_xoa_ghim.png"), (Man::ChuanTen, "gt_doi_ten.png"), (Man::Ky, "gt_ky.png"), (Man::Aip, "gt_aip.png")] {
        // DEMA4_RONG / DEMA4_CAO: thử cỡ cửa sổ khác (mặc định app 1100 × 720)
        let rong = std::env::var("DEMA4_RONG").ok().and_then(|v| v.parse().ok()).unwrap_or(1240.0);
        let cao = std::env::var("DEMA4_CAO").ok().and_then(|v| v.parse().ok()).unwrap_or(820.0);
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(rong, cao)).with_pixels_per_point(1.5).build_eframe(move |cc| {
            cai_giao_dien(&cc.egui_ctx);
            UngDungChinh { man, cfg: crate::chung::cau_hinh::CauHinh::default(), muc_luc: crate::chuc_nang::muc_luc::gui::ManMucLuc::tu_cau_hinh(&Default::default()), trang_chu: crate::app::trang_chu::TrangChu::thu("192.168.1.5"), ..Default::default() }
        });
        h.run_steps(3);
        h.render().unwrap().save(thu_muc_anh.join(ten)).unwrap();
    }
}

/// Trang chủ có Làm tiếp gần đây (5 dòng mẫu, 1 dòng thư mục không còn) cho `docs/anh/trang-chu.png`.
/// Trang chính của vài chức năng kèm thanh menu (nhãn tên chức năng ở mép phải) → `<DEMA4_ANH>/trang-chinh-<màn>.png`.
/// Chạy: DEMA4_ANH=<thư mục ảnh> cargo test --release -- --ignored chup_trang_chinh_chuc_nang
#[test]
#[ignore = "cần GPU"]
fn chup_trang_chinh_chuc_nang() {
    let thu_muc_anh = PathBuf::from(std::env::var("DEMA4_ANH").expect("DEMA4_ANH"));
    for (ten, man) in [("dem", Man::Dem), ("boc-tach", Man::BocTach), ("doi-ten", Man::ChuanTen)] {
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1366.0, 764.0)).build_eframe(move |cc| {
            cai_giao_dien(&cc.egui_ctx);
            UngDungChinh { man, cfg: crate::chung::cau_hinh::CauHinh::default(), trang_chu: crate::app::trang_chu::TrangChu::thu("192.168.1.5"), ..Default::default() }
        });
        h.run_steps(4);
        h.render().unwrap().save(thu_muc_anh.join(format!("trang-chinh-{ten}.png"))).unwrap();
    }
}

/// Chạy: DEMA4_ANH=<thư mục ảnh> cargo test --release -- --ignored chup_trang_chu_gan_day
#[test]
#[ignore = "cần GPU"]
fn chup_trang_chu_gan_day() {
    use crate::giao_dien::gan_day::{ChucNang, MucGanDay, TinhTrang};
    let thu_muc_anh = PathBuf::from(std::env::var("DEMA4_ANH").expect("DEMA4_ANH"));
    let gio = crate::giao_dien::gan_day::bay_gio_ms();
    let muc = |cn, p: &str, chu: &str, xong, tong, loi, truoc_phut: u64| MucGanDay { luc: gio - truoc_phut * 60_000, ..MucGanDay::moi(cn, p, TinhTrang { chu: chu.into(), xong, tong, loi }) };
    let mut bt = muc(ChucNang::BocTach, r"D:\SoHoa\Phong_Noi_vu\VB_2023", "60/100 file · 2 lỗi", 62, 100, true, 12);
    bt.loai = Some("Văn bản hành chính".into());
    let mut ml = muc(ChucNang::MucLuc, r"D:\SoHoa\Bien_muc\bien_muc_2024.xlsx", "Đã sinh 35 mục lục", 0, 0, false, 60 * 26);
    ml.mau = Some("1".into());
    let ds = vec![
        muc(ChucNang::Tach, r"D:\SoHoa\Phong_Noi_vu\HS_2024", "42/120 hồ sơ đã duyệt · 3 nghi trắng, 1 xoay", 42, 120, false, 3),
        bt,
        muc(ChucNang::XoaGhim, r"D:\SoHoa\Phong_Noi_vu\HS_2025", "Đã xoá ghim 86/86 file", 86, 86, false, 40),
        ml,
        muc(ChucNang::Dem, r"E:\USB\Ho_so_ban_giao", "1.234 trang A4 · 87 file", 0, 0, false, 60 * 24 * 3),
    ];
    let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1200.0, 800.0)).with_pixels_per_point(1.5).build_eframe(move |cc| {
        cai_giao_dien(&cc.egui_ctx);
        let mut app = UngDungChinh { cfg: crate::chung::cau_hinh::CauHinh::default(), muc_luc: crate::chuc_nang::muc_luc::gui::ManMucLuc::tu_cau_hinh(&Default::default()), trang_chu: crate::app::trang_chu::TrangChu::thu("192.168.1.5"), ..Default::default() };
        app.gan_day.ds = ds.clone();
        app.gan_day.mat = vec![false, false, false, false, true];
        app
    });
    h.run_steps(3);
    h.render().unwrap().save(thu_muc_anh.join("trang-chu.png")).unwrap();
}

/// Cấu hình › Bóc tách: Mô hình đọc (Nội bộ, Gemini có khoá, Nâng cao), Nguồn văn bản, Ghi kết quả.
/// Chạy: DEMA4_ANH=<thư mục ảnh> cargo test --release -- --ignored chup_cau_hinh_boc_tach
#[test]
#[ignore = "cần GPU"]
fn chup_cau_hinh_boc_tach() {
    use crate::chuc_nang::boc_tach::gui::cau_hinh::Muc;
    let thu_muc_anh = PathBuf::from(std::env::var("DEMA4_ANH").expect("DEMA4_ANH"));
    let mut cfg = crate::chung::cau_hinh::CauHinh::default();
    let b = &mut cfg.boc_tach;
    (b.mo_hinh_mut(NhaCungCap::NoiBo).dia_chi, b.mo_hinh_mut(NhaCungCap::NoiBo).model) = ("http://192.168.1.5:8001/v1".into(), "5CD-AI/Vintern-1B-v3_5".into());
    b.mo_hinh_mut(NhaCungCap::Gemini).model = "gemini-2.5-flash".into();
    b.mac_dinh = Some(NhaCungCap::NoiBo);
    b.sheet_link = "https://docs.google.com/spreadsheets/d/1AbC/edit".into();
    let khoa: std::collections::BTreeMap<String, String> = [("gemini".to_string(), "khoa-minh-hoa".to_string())].into();
    let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1240.0, 860.0)).with_pixels_per_point(1.5).build_eframe({
        let cfg = cfg.clone();
        move |cc| {
            cai_giao_dien(&cc.egui_ctx);
            UngDungChinh { man: Man::BocTach, cfg: cfg.clone(), ..Default::default() }
        }
    });
    for (ten, muc, ncc, nang_cao) in [("cau_hinh_bt_noi_bo", Muc::MoHinh, NhaCungCap::NoiBo, false), ("cau_hinh_bt_gemini", Muc::MoHinh, NhaCungCap::Gemini, true), ("cau_hinh_bt_nguon", Muc::Nguon, NhaCungCap::NoiBo, false), ("cau_hinh_bt_ghi", Muc::Ghi, NhaCungCap::NoiBo, false)] {
        let mut hop = crate::chuc_nang::cau_hinh::gui::hop_cau_hinh::HopCauHinh::moi(&cfg, crate::chuc_nang::cau_hinh::gui::hop_cau_hinh::TabCauHinh::BocTach);
        hop.khoa = khoa.clone();
        (hop.bt.muc, hop.bt.ncc) = (muc, ncc);
        if nang_cao {
            hop.bt.mo_nang_cao();
        }
        h.state_mut().hop_cau_hinh = Some(hop);
        h.run_steps(3);
        h.render().unwrap().save(thu_muc_anh.join(format!("{ten}.png"))).unwrap();
    }
}

/// Màn Bóc tách với 3 PDF tổng hợp + máy chủ giả: giới thiệu, tab Trường dữ liệu, sau Thử đọc, popup Câu lệnh / Chỉnh sửa loại.
/// Chạy: DEMA4_ANH=<thư mục ảnh> cargo test --release -- --ignored chup_man_boc_tach
#[test]
#[ignore = "cần GPU"]
fn chup_man_boc_tach() {
    let thu_muc_anh = PathBuf::from(std::env::var("DEMA4_ANH").expect("DEMA4_ANH"));
    let d = std::env::temp_dir().join(format!("dema4_chup_bt_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("HS-01")).unwrap();
    for (f, n) in [("HS-01/HS01_VB01.pdf", 4), ("HS-01/HS01_VB02.pdf", 2), ("HS-01/HS01_VB03.pdf", 3)] {
        crate::chung::thu_nghiem::tao_pdf(&d.join(f), n);
    }
    let tl = |s: &str| serde_json::json!({ "choices": [{ "message": { "content": s }, "finish_reason": "stop" }] }).to_string();
    let dau = r#"{"loai_van_ban": "Tờ trình", "so_ky_hieu": "Số 15/TTr-TCKH", "ngay_thang": "20 tháng 01 năm 2015", "tac_gia": "Phòng Tài chính - Kế hoạch", "trich_yeu": "Phê duyệt dự toán kinh phí", "nguoi_ky": ""}"#;
    let cuoi = r#"{"loai_van_ban": "", "so_ky_hieu": "", "ngay_thang": "", "tac_gia": "", "trich_yeu": "", "nguoi_ky": "Trần Thị B"}"#;
    let (dc, _n) = crate::chuc_nang::boc_tach::core::mo_hinh::tests::may_chu_gia(vec![(200, vec![], tl(dau)), (200, vec![], tl(cuoi))]);
    let mut cfg = crate::chung::cau_hinh::CauHinh::default();
    (cfg.boc_tach.mo_hinh_mut(NhaCungCap::NoiBo).dia_chi, cfg.boc_tach.mo_hinh_mut(NhaCungCap::NoiBo).model) = (dc, "5CD-AI/Vintern-1B-v3_5".into());
    let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1240.0, 820.0)).with_pixels_per_point(1.5).build_eframe(move |cc| {
        cai_giao_dien(&cc.egui_ctx);
        UngDungChinh { man: Man::BocTach, cfg: cfg.clone(), khoa_bt: Default::default(), ..Default::default() }
    });
    h.run_steps(3);
    h.render().unwrap().save(thu_muc_anh.join("bt_gioi_thieu.png")).unwrap();
    let ctx = h.ctx.clone();
    h.state_mut().boc_tach.chon_thu_muc(r"/tmp/SoHoa/Van_ban".into(), &ctx);
    h.state_mut().boc_tach.chon_thu_muc(d.display().to_string(), &ctx);
    for _ in 0..40 {
        h.run_steps(1);
        if !h.state().boc_tach.files.is_empty() {
            break;
        }
        std::thread::sleep(Duration::from_millis(30));
    }
    h.state_mut().boc_tach.mo_hinh_ok = true;
    h.state_mut().boc_tach.thu_muc = r"D:\SoHoa\Van_ban".into();
    h.run_steps(3);
    h.render().unwrap().save(thu_muc_anh.join("bt_gioi_thieu_2_buoc.png")).unwrap();
    h.state_mut().boc_tach.loai = Some(0);
    h.state_mut().boc_tach.truong.i_file = 2;
    h.state_mut().boc_tach.truong.chon = 1;
    for _ in 0..20 {
        h.run_steps(1);
        std::thread::sleep(Duration::from_millis(30));
    }
    h.render().unwrap().save(thu_muc_anh.join("bt_truong.png")).unwrap();
    use egui_kittest::kittest::Queryable;
    h.get_by_label("Thử đọc").click();
    for _ in 0..60 {
        h.run_steps(1);
        std::thread::sleep(Duration::from_millis(30));
    }
    h.render().unwrap().save(thu_muc_anh.join("bt_truong_thu.png")).unwrap();
    h.get_by_label("Câu lệnh").click();
    h.run_steps(3);
    h.render().unwrap().save(thu_muc_anh.join("bt_cau_lenh.png")).unwrap();
    h.state_mut().boc_tach.hop = None;
    h.get_by_label("Chỉnh sửa loại tài liệu").click();
    h.run_steps(3);
    h.render().unwrap().save(thu_muc_anh.join("bt_sua_loai.png")).unwrap();
    let _ = std::fs::remove_dir_all(&d);
}

/// Tab Kết quả bóc: popup xong, sau khi đóng, lọc "lỗi", file đang bóc (vòng xoay).
/// Chạy: DEMA4_ANH=<thư mục ảnh> cargo test --release -- --ignored chup_ket_qua_boc_tach
#[test]
#[ignore = "cần GPU"]
fn chup_ket_qua_boc_tach() {
    use crate::chuc_nang::boc_tach::gui::ket_qua::TrangThai;
    use egui_kittest::kittest::Queryable;
    let thu_muc_anh = PathBuf::from(std::env::var("DEMA4_ANH").expect("DEMA4_ANH"));
    let (d, cfg) = boc_tach_thu("chup_kq", vec![Ok(BT_FILE), Err(500), Ok(BT_FILE)]);
    let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1240.0, 820.0)).with_pixels_per_point(1.5).build_eframe(move |cc| {
        cai_giao_dien(&cc.egui_ctx);
        UngDungChinh { man: Man::BocTach, cfg: cfg.clone(), khoa_bt: Default::default(), ..Default::default() }
    });
    let ctx = h.ctx.clone();
    let _ = std::fs::remove_file(crate::chuc_nang::boc_tach::core::luu::file_jsonl(&d));
    h.state_mut().boc_tach.chon_thu_muc(d.display().to_string(), &ctx);
    cho_boc_tach(&mut h, |s| s.boc_tach.files.len() == 3);
    (h.state_mut().boc_tach.mo_hinh_ok, h.state_mut().boc_tach.loai) = (true, Some(0));
    h.run_steps(2);
    h.get_by_label("Bắt đầu").click();
    cho_boc_tach(&mut h, |s| !s.boc_tach.dang_chay() && s.boc_tach.tt.iter().all(|t| !matches!(t, TrangThai::Cho)));
    h.state_mut().boc_tach.kq.i_xem = 0;
    for _ in 0..20 {
        h.run_steps(1);
        std::thread::sleep(Duration::from_millis(30));
    }
    h.render().unwrap().save(thu_muc_anh.join("bt_xong.png")).unwrap();
    h.state_mut().boc_tach.tong_ket = None;
    // Ảnh tài liệu: đường dẫn trung tính (chỉ đổi chữ hiển thị, không chạy gì thêm)
    let that = std::mem::replace(&mut h.state_mut().boc_tach.thu_muc, r"D:\SoHoa\Van_ban".into());
    h.run_steps(3);
    h.render().unwrap().save(thu_muc_anh.join("bt_ket_qua.png")).unwrap();
    h.state_mut().boc_tach.thu_muc = that;
    h.state_mut().boc_tach.kq.xem.hai_trang = true;
    h.run_steps(5);
    h.render().unwrap().save(thu_muc_anh.join("bt_hai_trang.png")).unwrap();
    h.state_mut().boc_tach.kq.xem.hai_trang = false;
    h.state_mut().boc_tach.kq.loc = "lỗi".into();
    h.state_mut().boc_tach.kq.i_xem = 1;
    h.run_steps(5);
    h.render().unwrap().save(thu_muc_anh.join("bt_loc_loi.png")).unwrap();
    h.state_mut().boc_tach.kq.loc.clear();
    h.state_mut().boc_tach.tt[2] = TrangThai::Dang;
    h.state_mut().boc_tach.kq.i_xem = 2;
    h.run_steps(5);
    h.render().unwrap().save(thu_muc_anh.join("bt_dang_boc.png")).unwrap();
    let _ = std::fs::remove_dir_all(crate::chung::du_lieu_an::thu_muc_an(&d));
    let _ = std::fs::remove_dir_all(d.parent().unwrap());
}

/// Ô thư mục có nút ⓧ ở màn Đếm và Tách (đường dẫn giả, không cần dữ liệu mẫu).
/// Chạy: DEMA4_ANH=<thư mục ảnh> cargo test --release -- --ignored chup_o_thu_muc
#[test]
#[ignore = "cần GPU"]
fn chup_o_thu_muc() {
    let thu_muc_anh = PathBuf::from(std::env::var("DEMA4_ANH").expect("DEMA4_ANH"));
    for (man, ten) in [(Man::Dem, "o_dem.png"), (Man::Tach, "o_tach.png")] {
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1240.0, 300.0)).with_pixels_per_point(1.5).build_eframe(move |cc| {
            cai_giao_dien(&cc.egui_ctx);
            let mut app = UngDungChinh { man, cfg: crate::chung::cau_hinh::CauHinh::default(), ..Default::default() };
            app.dem.thu_muc = r"D:\SoHoa\Ho_so_PDF".into();
            app.dem.so_pdf = Some(48);
            app.tach.thu_muc = r"D:\SoHoa\Ho_so_PDF".into();
            app
        });
        h.run_steps(3);
        h.render().unwrap().save(thu_muc_anh.join(ten)).unwrap();
    }
}

/// Chạy: DEMA4_ANH=<thư mục ảnh> cargo test --release -- --ignored chup_man_muc_luc
#[test]
#[ignore = "cần GPU"]
fn chup_man_muc_luc() {
    let thu_muc_anh = PathBuf::from(std::env::var("DEMA4_ANH").expect("DEMA4_ANH"));
    let tao = |nap: bool| {
        // DEMA4_RONG / DEMA4_PPP: thử bề rộng cửa sổ và tỉ lệ điểm ảnh khác (kiểm tra thẳng hàng)
        let rong = std::env::var("DEMA4_RONG").ok().and_then(|v| v.parse().ok()).unwrap_or(1240.0);
        let ppp = std::env::var("DEMA4_PPP").ok().and_then(|v| v.parse().ok()).unwrap_or(1.5);
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(rong, 820.0)).with_pixels_per_point(ppp).build_eframe(move |cc| {
            cai_giao_dien(&cc.egui_ctx);
            let mut app = UngDungChinh { man: Man::MucLuc, cfg: crate::chung::cau_hinh::CauHinh::default(), ..Default::default() };
            app.muc_luc = if nap { crate::chuc_nang::muc_luc::gui::tests::man_thu(5) } else { crate::chuc_nang::muc_luc::gui::ManMucLuc::tu_cau_hinh(&Default::default()) };
            if nap {
                // Ảnh dùng cho README (repo công khai): đường dẫn hiển thị trung tính, không lộ thư mục máy dev
                app.muc_luc.file = r"D:\SoHoa\Bien_muc\Bien_muc_tong_hop.xlsx".into();
            }
            app
        });
        h.run_steps(3);
        h
    };
    let mut h = tao(false);
    h.render().unwrap().save(thu_muc_anh.join("ml_1_mo_dau.png")).unwrap();
    let mut h = tao(true);
    h.render().unwrap().save(thu_muc_anh.join("ml_2_mau.png")).unwrap();
    h.state_mut().muc_luc.mo_xem_dong_thu();
    h.run_steps(3);
    h.render().unwrap().save(thu_muc_anh.join("ml_7_xem_dong.png")).unwrap();
    let mut h = tao(true);
    h.state_mut().muc_luc.mo = Some("nguoi_lap".into());
    h.run_steps(3);
    h.render().unwrap().save(thu_muc_anh.join("ml_3_sua_nguon.png")).unwrap();
    h.state_mut().muc_luc.mo = None;
    h.state_mut().muc_luc.tab = crate::chuc_nang::muc_luc::gui::Tab::KetQua;
    h.run_steps(3);
    h.render().unwrap().save(thu_muc_anh.join("ml_4_ket_qua.png")).unwrap();
    h.state_mut().muc_luc.mo_hop_ghep_thu();
    h.run_steps(3);
    h.render().unwrap().save(thu_muc_anh.join("ml_5_hop_ghep.png")).unwrap();
    let mut h = tao(true);
    let cfg = h.state().cfg.clone();
    h.state_mut().hop_cau_hinh = Some(crate::chuc_nang::cau_hinh::gui::hop_cau_hinh::HopCauHinh::moi(&cfg, crate::chuc_nang::cau_hinh::gui::hop_cau_hinh::TabCauHinh::MucLuc));
    h.run_steps(3);
    h.render().unwrap().save(thu_muc_anh.join("ml_6_cau_hinh.png")).unwrap();
    // Mẫu riêng (đường dẫn + ⓧ), mẫu sai yêu cầu (vẫn xem nội dung), bỏ mẫu (nổi bước 2)
    let rieng = std::env::temp_dir().join("Mau_rieng_don_vi.docx");
    std::fs::write(&rieng, crate::chuc_nang::muc_luc::core::mau::MAU_CO_SAN[1].1).unwrap();
    let mut h = tao(true);
    h.state_mut().muc_luc.dat_mau_thu(&rieng.display().to_string());
    h.run_steps(3);
    h.render().unwrap().save(thu_muc_anh.join("ml_8_mau_rieng.png")).unwrap();
    let sai = std::env::temp_dir().join("Mau_sai.docx");
    std::fs::write(&sai, crate::chuc_nang::muc_luc::gui::tests::docx_khong_bang()).unwrap();
    h.state_mut().muc_luc.dat_mau_thu(&sai.display().to_string());
    h.run_steps(3);
    h.render().unwrap().save(thu_muc_anh.join("ml_9_mau_sai.png")).unwrap();
    h.state_mut().muc_luc.bo_mau_thu();
    h.run_steps(3);
    h.render().unwrap().save(thu_muc_anh.join("ml_10_bo_mau.png")).unwrap();
    // Chọn mẫu trước file biên mục: tab Mẫu xem ngay
    let mut h = tao(false);
    h.state_mut().muc_luc.dat_mau_thu("1");
    h.run_steps(3);
    h.render().unwrap().save(thu_muc_anh.join("ml_11_chi_mau.png")).unwrap();
    // Mẫu 04 – Vĩnh Phúc: tab Mẫu và tab Kết quả sau khi ghép biến (ảnh README)
    let mut h = tao(true);
    // Dữ liệu minh hoạ tổng hợp (đủ cột cho mọi biến của mẫu 04), đường dẫn hiển thị trung tính
    h.state_mut().muc_luc.nap_thu(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests_data/muc_luc/bien_muc_minh_hoa.xlsx"), "Bien muc", 1);
    h.state_mut().muc_luc.file = r"D:\SoHoa\Bien_muc\Bien_muc_tong_hop.xlsx".into();
    h.state_mut().muc_luc.dat_mau_thu("4");
    h.run_steps(3);
    h.render().unwrap().save(thu_muc_anh.join("ml_12_mau04_mau.png")).unwrap();
    h.state_mut().muc_luc.tab = crate::chuc_nang::muc_luc::gui::Tab::KetQua;
    h.run_steps(3);
    h.render().unwrap().save(thu_muc_anh.join("ml_13_mau04_ket_qua.png")).unwrap();
    let _ = std::fs::remove_file(&rieng);
    let _ = std::fs::remove_file(&sai);
}

/// Chụp các màn Scan Canon bằng máy quét giả, cùng tên với `#hash` của prototype.
/// Chạy: DEMA4_ANH=<thư mục ảnh> cargo test --release -- --ignored chup_scan_canon
#[test]
#[ignore = "cần GPU"]
fn chup_scan_canon() {
    use crate::chuc_nang::scan_canon::gui::tests as th;
    use crate::chuc_nang::scan_canon::gui::ManScanCanon;
    use crate::chuc_nang::scan_canon::core::may_quet::LoiQuet;
    use crate::giao_dien::gan_day::{ChucNang, MucGanDay, TinhTrang};
    let Some(anh) = std::env::var_os("DEMA4_ANH") else { return };
    let anh = PathBuf::from(anh);
    let goc = th::goc_tam("chup");
    let thu_muc_mau = goc.join("mau");
    let hang = [("Lo_03_PhongTN", "3 PDF · 214 trang"), ("HS_DatDai_Q2", "12 PDF · 1.020 trang"), ("Scan_2026-11-28", "5 PDF · 388 trang"), ("HS_UBND_Xa_TanLap", "8 PDF · 642 trang"), ("Phong_NoiVu", "20 PDF · 1.866 trang"), ("HS_TuPhap", "6 PDF · 151 trang"), ("Thu_may_moi", "1 PDF · 12 trang")];
    let ds: Vec<MucGanDay> = hang
        .iter()
        .map(|(ten, tt)| {
            let d = thu_muc_mau.join(ten);
            std::fs::create_dir_all(&d).unwrap();
            MucGanDay::moi(ChucNang::ScanCanon, d.display().to_string(), TinhTrang { chu: (*tt).into(), ..Default::default() })
        })
        .collect();
    let cho = |h: &mut egui_kittest::Harness<'_, UngDungChinh>, n: usize| {
        for _ in 0..n {
            h.run_steps(1);
            std::thread::sleep(Duration::from_millis(30));
        }
    };
    let cho_den = |h: &mut egui_kittest::Harness<'_, UngDungChinh>, dk: &dyn Fn(&UngDungChinh) -> bool| {
        let het = Instant::now() + Duration::from_secs(60);
        while !dk(h.state()) && Instant::now() < het {
            h.run_steps(1);
            std::thread::sleep(Duration::from_millis(20));
        }
    };
    let tao = |may: Option<Arc<dyn crate::chuc_nang::scan_canon::core::may_quet::MayQuet>>, ten: &'static str, goc_lo: PathBuf, ds: Vec<MucGanDay>| {
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1600.0, 870.0)).with_pixels_per_point(1.0).build_eframe(move |cc| {
            cai_giao_dien(&cc.egui_ctx);
            let mut app = UngDungChinh { man: Man::ScanCanon, cfg: crate::chung::cau_hinh::CauHinh::default(), trang_chu: crate::app::trang_chu::TrangChu::thu("192.168.1.5"), ..Default::default() };
            app.scan_canon = ManScanCanon::moi(may.clone(), ten, goc_lo.clone(), th::license_con_luot());
            app.gan_day.mat = vec![false; ds.len()];
            if let Some(m) = app.gan_day.mat.get_mut(3) {
                *m = true;
            }
            app.gan_day.ds = ds.clone();
            app
        });
        cho(&mut h, 3);
        h
    };
    let luu = |h: &mut egui_kittest::Harness<'_, UngDungChinh>, ten: &str| {
        cho(h, 4);
        h.render().unwrap().save(anh.join(format!("{ten}.png"))).unwrap();
    };
    // D1 có lô chưa lưu
    let goc_lo = th::goc_tam("chup_lo");
    th::dung_lo_san(&goc_lo, 86);
    let mut h = tao(Some(th::MayTheoLuot::moi(vec![(3, None, 0)])), "TWAIN", goc_lo.clone(), ds.clone());
    cho_den(&mut h, &|a| a.scan_canon.thu_san_sang());
    luu(&mut h, "scan");
    // Không thấy máy
    let mut h = tao(Some(Arc::new(th::MayTrong)), "TWAIN", th::goc_tam("chup_khong_may"), ds.clone());
    cho_den(&mut h, &|a| a.scan_canon.thu_san_sang());
    luu(&mut h, "scan-khong-thay-may");
    // macOS thử nghiệm (SANE)
    let mut h = tao(Some(th::MayTheoLuot::moi(vec![(3, None, 0)])), "SANE", th::goc_tam("chup_sane"), ds.clone());
    h.state_mut().scan_canon.thu_dat_scanimage("/opt/homebrew/bin/scanimage");
    cho_den(&mut h, &|a| a.scan_canon.thu_san_sang());
    luu(&mut h, "scan-mac-thu-nghiem");
    // Đang quét: 44 trang đầu rồi chụp khi còn quét
    let goc_quet = th::goc_tam("chup_quet");
    let mut h = tao(Some(th::MayTheoLuot::moi(vec![(400, None, 25)])), "TWAIN", goc_quet.clone(), ds.clone());
    cho_den(&mut h, &|a| a.scan_canon.thu_san_sang());
    let ctx = h.ctx.clone();
    h.state_mut().scan_canon.bam_quet(&ctx);
    cho_den(&mut h, &|a| a.scan_canon.thu_so_trang() >= 44);
    luu(&mut h, "scan-lam");
    // Nạp chồng ở tờ 22 (trang 44)
    let mut h = tao(Some(th::MayTheoLuot::moi(vec![(100, Some(44), 0)])), "TWAIN", th::goc_tam("chup_chong"), ds.clone());
    cho_den(&mut h, &|a| a.scan_canon.thu_san_sang());
    let ctx = h.ctx.clone();
    h.state_mut().scan_canon.bam_quet(&ctx);
    cho_den(&mut h, &|a| a.scan_canon.thu_so_trang() == 43 && !a.scan_canon.thu_phien_dang_chay());
    luu(&mut h, "scan-loi");
    // Duyệt Nghi trắng và hộp Lưu trên lô 30 trang (8 trắng, 3 nghi)
    let goc_duyet = th::goc_tam("chup_duyet");
    th::dung_lo_duyet(&goc_duyet, &goc_duyet.join("Scan").join("Lo_03_PhongTN"), false);
    let mut h = tao(Some(th::MayTheoLuot::moi(vec![(3, None, 0)])), "TWAIN", goc_duyet.clone(), ds.clone());
    cho_den(&mut h, &|a| a.scan_canon.thu_san_sang());
    let ctx = h.ctx.clone();
    let thu_muc_lo = crate::chuc_nang::scan_canon::core::lo::Lo::tim_lo_chua_luu(&goc_duyet)[0].thu_muc.clone();
    h.state_mut().scan_canon.mo_lai_lo(&thu_muc_lo, &ctx);
    cho(&mut h, 6);
    h.state_mut().scan_canon.thu_chon_tab_nghi();
    h.state_mut().scan_canon.thu_chon_trang(&[20, 22]);
    luu(&mut h, "scan-nghi-trang");
    h.state_mut().scan_canon.thu_chon_trang(&[]);
    h.state_mut().scan_canon.mo_luu();
    luu(&mut h, "scan-luu-hoi");
    h.state_mut().scan_canon.thu_bo_het_va_mo_luu();
    luu(&mut h, "scan-luu");
    // Kẹt giấy, mất kết nối: đặt lỗi sau khi quét xong một lượt ngắn
    for (loi, ten) in [(LoiQuet::KetGiay, "scan-loi-ket-giay"), (LoiQuet::MatKetNoi, "scan-loi-mat-ket-noi")] {
        let mut h = tao(Some(th::MayTheoLuot::moi(vec![(30, None, 0)])), "TWAIN", th::goc_tam(ten), ds.clone());
        cho_den(&mut h, &|a| a.scan_canon.thu_san_sang());
        let ctx = h.ctx.clone();
        h.state_mut().scan_canon.bam_quet(&ctx);
        cho_den(&mut h, &|a| a.scan_canon.thu_so_trang() == 30 && !a.scan_canon.thu_phien_dang_chay());
        h.state_mut().scan_canon.thu_dat_loi(loi);
        luu(&mut h, ten);
    }
    // Cấu hình › Scan Canon
    {
        use crate::chuc_nang::cau_hinh::gui::hop_cau_hinh::{HopCauHinh, TabCauHinh};
        use crate::chuc_nang::scan_canon::core::ho_so::HoSoQuet;
        let mut cfg = crate::chung::cau_hinh::CauHinh::default();
        let ds = [HoSoQuet { ten: "Màu 300 dpi · 2 mặt".into(), thu_muc_dich: r"D:\SoHoa\Scan".into(), ..HoSoQuet::mac_dinh() }, HoSoQuet { ten: "Đen trắng 300 dpi · 2 mặt".into(), mau: crate::chuc_nang::scan_canon::core::may_quet::Mau::DenTrang, ..HoSoQuet::mac_dinh() }, HoSoQuet { ten: "Hồ sơ đất đai 400 dpi".into(), dpi: 400, ..HoSoQuet::mac_dinh() }];
        cfg.scan_canon.ho_so_json = serde_json::to_string(&ds).unwrap();
        let mut h = tao(Some(th::MayTheoLuot::moi(vec![(3, None, 0)])), "TWAIN", th::goc_tam("chup_cau_hinh"), Vec::new());
        cho_den(&mut h, &|a| a.scan_canon.thu_san_sang());
        let ctx = h.ctx.clone();
        let mut hop = HopCauHinh::moi(&cfg, TabCauHinh::ScanCanon);
        hop.scan.dat_may(h.state().scan_canon.thiet_bi());
        h.state_mut().cfg = cfg;
        h.state_mut().mo_cau_hinh(&ctx, hop);
        h.state_mut().hop_cau_hinh.as_mut().unwrap().nhap.scan_canon.nguong_trang = 1.0;
        luu(&mut h, "cau-hinh-scan");
    }
    let _ = std::fs::remove_dir_all(&goc);
}

/// Chụp hàng "Máy:" của Scan Canon (ô chọn máy mở, kết quả kiểm tra tốt / lỗi) ở màn rộng 1100.
/// Chạy: DEMA4_ANH=<thư mục ảnh> cargo test --release -- --ignored chup_scan_canon_hang_may
#[test]
#[ignore = "cần GPU"]
fn chup_scan_canon_hang_may() {
    use crate::chuc_nang::scan_canon::gui::tests as th;
    use crate::chuc_nang::scan_canon::gui::ManScanCanon;
    use crate::chuc_nang::scan_canon::core::may_quet::LoiQuet;
    let Some(anh) = std::env::var_os("DEMA4_ANH") else { return };
    let anh = PathBuf::from(anh);
    for (ten, kq, mo_ds) in [("scan-hang-may-tot", Ok(()), false), ("scan-hang-may-loi", Err(LoiQuet::KhongThayMay), false), ("scan-hang-may-danh-sach", Ok(()), true)] {
        let goc = th::goc_tam("chup_hang_may");
        let may = th::hai_may(kq, 0, 0);
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1100.0, 700.0)).with_pixels_per_point(1.0).build_eframe(move |cc| {
            cai_giao_dien(&cc.egui_ctx);
            let mut app = UngDungChinh { man: Man::ScanCanon, cfg: crate::chung::cau_hinh::CauHinh::default(), ..Default::default() };
            app.scan_canon = ManScanCanon::moi(may.clone(), "TWAIN", goc.clone(), th::license_con_luot());
            app
        });
        let het = Instant::now() + Duration::from_secs(30);
        while !h.state().scan_canon.thu_san_sang_may() && Instant::now() < het {
            h.run_steps(1);
            std::thread::sleep(Duration::from_millis(20));
        }
        let ctx = h.ctx.clone();
        h.state_mut().scan_canon.kiem_tra_ket_noi(&ctx);
        while h.state().scan_canon.dang_kiem_tra() && Instant::now() < het {
            h.run_steps(1);
            std::thread::sleep(Duration::from_millis(20));
        }
        if mo_ds {
            use egui_kittest::kittest::Queryable;
            h.get_by_role_and_label(egui::accesskit::Role::ComboBox, "Máy quét").hover();
            h.run_steps(1);
            h.get_by_role_and_label(egui::accesskit::Role::ComboBox, "Máy quét").click();
        }
        for _ in 0..6 {
            h.run_steps(1);
            std::thread::sleep(Duration::from_millis(40));
        }
        h.render().unwrap().save(anh.join(format!("{ten}.png"))).unwrap();
    }
}

/// Chụp ba hộp của menu Trợ giúp: `DEMA4_ANH=<thư mục> cargo test --release chup_hop_tro_giup -- --ignored`.
#[test]
#[ignore = "cần GPU"]
fn chup_hop_tro_giup() {
    use crate::app::tro_giup::{HopTroGiup, TabHuongDan};
    let thu_muc_anh = PathBuf::from(std::env::var("DEMA4_ANH").expect("DEMA4_ANH"));
    let chup = |ten: &str, hop: fn() -> HopTroGiup| {
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1366.0, 768.0)).with_pixels_per_point(1.0).build_eframe(move |cc| {
            cai_giao_dien(&cc.egui_ctx);
            UngDungChinh { man: Man::Tach, tro_giup: Some(hop()), ..Default::default() }
        });
        for _ in 0..6 {
            h.run_steps(1);
            std::thread::sleep(Duration::from_millis(30));
        }
        h.render().unwrap().save(thu_muc_anh.join(ten)).unwrap();
    };
    chup("tg-huong-dan.png", || HopTroGiup::HuongDan(TabHuongDan::Tach));
    chup("tg-thong-tin.png", || HopTroGiup::ThongTin);
    chup("tg-cap-nhat.png", || HopTroGiup::co_ban_moi("v99.0.0".into()));
}

/// Chụp ba tấm thả của thanh menu (rê chuột là xổ): `DEMA4_ANH=<thư mục> cargo test --release chup_menu_tha -- --ignored`.
#[test]
#[ignore = "cần GPU"]
fn chup_menu_tha() {
    use egui_kittest::kittest::Queryable;
    let thu_muc_anh = PathBuf::from(std::env::var("DEMA4_ANH").expect("DEMA4_ANH"));
    for (ten, nut) in [("menu-tep.png", "Tệp tin"), ("menu-chuc-nang.png", "Chức năng"), ("menu-tro-giup.png", "Trợ giúp")] {
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1366.0, 768.0)).with_pixels_per_point(1.0).build_eframe(|cc| {
            cai_giao_dien(&cc.egui_ctx);
            UngDungChinh { man: Man::Ky, ..Default::default() }
        });
        h.run_steps(2);
        h.get_by_label(nut).hover();
        for _ in 0..6 {
            h.run_steps(1);
            std::thread::sleep(Duration::from_millis(30));
        }
        h.render().unwrap().save(thu_muc_anh.join(ten)).unwrap();
    }
}

/// Cấu hình mẫu giống dữ liệu prototype "profile + kho": 2 kho, 7 mô hình, 2 Sheet, 3 profile.
fn cau_hinh_mau_profile() -> crate::chung::cau_hinh::CauHinh {
    use crate::chuc_nang::boc_tach::core::profile::*;
    use crate::chung::luu_tru_s3::kho_dang_nhap::NguonKho;
    let mut c = crate::chung::cau_hinh::CauHinh::default();
    let b = &mut c.boc_tach;
    b.kho = serde_json::from_value(serde_json::json!([
        {"ma": "gcs", "ten": "Google Cloud · saomai-sohoa-2026", "loai": "Gcs", "dia_chi": ""},
        {"ma": "minio", "ten": "MinIO 10.20.0.56:9000 · kho-scan", "loai": "MinIo", "dia_chi": "http://10.20.0.56:9000"}
    ]))
    .unwrap();
    let mh = |ma: &str, ten: &str, loai: LoaiMoHinh, dia_chi: &str, model: &str| MoHinhKho {
        ma: ma.into(),
        ten: ten.into(),
        loai,
        dia_chi: dia_chi.into(),
        model: model.into(),
        vertex: false,
        lo_vung: String::new(),
        lo_file_khoa: String::new(),
        xac_thuc_json: ma == "lo",
        gui_anh: None,
        ocr: Default::default(),
        tat_suy_nghi: false,
    };
    b.ds_mo_hinh = vec![
        mh("g1", "GPU-01", LoaiMoHinh::NoiBo, "http://10.20.0.36:8001/v1", "Vintern-1B-v3_5"),
        mh("g2", "GPU-02", LoaiMoHinh::NoiBo, "http://10.20.0.37:8001/v1", "Vintern-1B-v3_5"),
        mh("g3", "GPU-03", LoaiMoHinh::NoiBo, "http://10.20.0.38:8001/v1", "Vintern-1B-v3_5"),
        mh("gm", "Gemini · Sở Nội vụ", LoaiMoHinh::Gemini, "", "gemini-3.7-flash"),
        mh("lo", "Gemini JSON · dongda-sohoa-sm", LoaiMoHinh::Gemini, "", "gemini-3.8-flash"),
        mh("cl", "Claude · cá nhân", LoaiMoHinh::Claude, "", "claude-haiku-4-5"),
        mh("gp", "GPT · Phòng CNTT", LoaiMoHinh::Gpt, "", "gpt-4.1-mini"),
    ];
    b.ds_sheet = vec![
        SheetKho { ma: "sh1".into(), ten: "Theo dõi hộ tịch 2026".into(), link: "https://docs.google.com/spreadsheets/d/1AbX/edit".into(), cach: crate::chung::cau_hinh::CachGhiSheet::AppsScript, file_khoa: String::new(), tab: String::new(), ds_tab: Vec::new() },
        SheetKho { ma: "sh2".into(), ten: "Tổng hợp đất đai".into(), link: "https://docs.google.com/spreadsheets/d/9QwE/edit".into(), cach: crate::chung::cau_hinh::CachGhiSheet::ServiceAccount, file_khoa: "/khoa.json".into(), tab: String::new(), ds_tab: Vec::new() },
    ];
    let g = b.nang_cao;
    let m = |ma: &str, w: u32, bat: bool| MoHinhProfile { ma: ma.into(), trong_so: w, bat, gioi_han: g };
    let kho = |tien_to: &str| ViTriNguon::Kho(NguonKho { ma_kho: "gcs".into(), bucket: "saomai-sohoa-2026".into(), tien_to: tien_to.into(), vung: String::new() });
    b.ds_profile = vec![
        ProfileBocTach {
            ma: "p1".into(),
            ten: "Hộ tịch Đống Đa".into(),
            dung: true,
            nguon: vec![NguonProfile::moi(ViTriNguon::May { thu_muc: "D:\\SoHoa\\HoTich".into() }), NguonProfile::moi(kho("ho-tich/2026/"))],
            mo_hinh: vec![m("g1", 3, true), m("g3", 2, true), m("gm", 1, true), m("g2", 1, false)],
            sheet: vec![SheetProfile::co_san("sh1".into())],
            thu_muc_excel: "D:\\SoHoa\\KetQua\\HoTich".into(),
            noi_ket_qua: None,
            excel: true,
            lo: false, ten_excel: String::new(),
        },
        ProfileBocTach { ma: "p2".into(), ten: "Đất đai — Gemini lô".into(), dung: true, nguon: vec![NguonProfile::moi(kho("dat-dai/"))], mo_hinh: vec![m("lo", 1, true)], sheet: vec![], thu_muc_excel: String::new(), noi_ket_qua: None, excel: true, lo: true, ten_excel: String::new() },
        ProfileBocTach { ma: "p3".into(), ten: "Thử Claude".into(), dung: false, nguon: vec![NguonProfile::moi(ViTriNguon::May { thu_muc: "C:\\Users\\sohoa\\Documents".into() })], mo_hinh: vec![m("cl", 1, true)], sheet: vec![], thu_muc_excel: String::new(), noi_ket_qua: None, excel: true, lo: false, ten_excel: String::new() },
    ];
    b.profile_chon = "p1".into();
    c
}

/// Ảnh đối chiếu prototype "profile + kho": Cấu hình › Bóc tách, Kho đám mây, popup profile 3 bước (1600 × 900).
/// Chạy: DEMA4_ANH=<thư mục ảnh> cargo test --release -- --ignored chup_profile_kho
#[test]
#[ignore = "cần GPU"]
fn chup_profile_kho() {
    use crate::chuc_nang::cau_hinh::gui::hop_cau_hinh::{HopCauHinh, TabCauHinh};
    let ra = PathBuf::from(std::env::var("DEMA4_ANH").expect("DEMA4_ANH"));
    let chup = |ten: &str, tab: TabCauHinh, buoc: u8, bam: Option<&str>| {
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1600.0, 900.0)).with_pixels_per_point(1.0).build_eframe(move |cc| {
            cai_giao_dien(&cc.egui_ctx);
            let cfg = cau_hinh_mau_profile();
            let mut app = UngDungChinh { man: Man::BocTach, cfg: cfg.clone(), ..Default::default() };
            let mut hop = HopCauHinh::moi(&cfg, tab);
            if buoc > 0 {
                hop.bt.mo_profile_thu(&cfg.boc_tach, 0, buoc);
            }
            app.mo_cau_hinh(&cc.egui_ctx, hop);
            app
        });
        for _ in 0..8 {
            h.run_steps(1);
            std::thread::sleep(Duration::from_millis(40));
        }
        if let Some(nhan) = bam {
            use egui_kittest::kittest::Queryable;
            h.query_all_by_label(nhan).next().unwrap().click();
            for _ in 0..4 {
                h.run_steps(1);
            }
        }
        h.render().unwrap().save(ra.join(ten)).unwrap();
    };
    // Màn Bóc tách (không mở Cấu hình)
    {
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1600.0, 900.0)).with_pixels_per_point(1.0).build_eframe(move |cc| {
            cai_giao_dien(&cc.egui_ctx);
            UngDungChinh { man: Man::BocTach, cfg: cau_hinh_mau_profile(), ..Default::default() }
        });
        for _ in 0..10 {
            h.run_steps(1);
            std::thread::sleep(Duration::from_millis(40));
        }
        h.render().unwrap().save(ra.join("app_man_bt.png")).unwrap();
    }
    // Màn Bóc tách, chế độ Mặc định: 1 nguồn trên máy + 1 mô hình, ghi Excel + Sheet
    {
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1600.0, 900.0)).with_pixels_per_point(1.0).build_eframe(move |cc| {
            cai_giao_dien(&cc.egui_ctx);
            use crate::chuc_nang::boc_tach::core::profile::*;
            let mut cfg = cau_hinh_mau_profile();
            let b = &mut cfg.boc_tach;
            b.profile_chon = MA_NHANH.into();
            b.profile_nhanh.nguon = vec![NguonProfile::moi(ViTriNguon::May { thu_muc: std::env::temp_dir().display().to_string() })];
            b.profile_nhanh.mo_hinh = vec![MoHinhProfile { ma: "gm".into(), trong_so: 1, bat: true, gioi_han: b.nang_cao }];
            b.profile_nhanh.sheet = vec![SheetProfile::co_san("sh1".into())];
            UngDungChinh { man: Man::BocTach, cfg, ..Default::default() }
        });
        for _ in 0..10 {
            h.run_steps(1);
            std::thread::sleep(Duration::from_millis(40));
        }
        h.render().unwrap().save(ra.join("app_man_bt_nhanh.png")).unwrap();
    }
    chup("app_bt.png", TabCauHinh::BocTach, 0, None);
    chup("app_kho.png", TabCauHinh::KhoDamMay, 0, None);
    chup("app_kho_menu.png", TabCauHinh::KhoDamMay, 0, Some("Thao tác khác"));
    chup("app_pf_dv.png", TabCauHinh::BocTach, 1, None);
    chup("app_pf_mh.png", TabCauHinh::BocTach, 2, None);
    chup("app_pf_mh_menu.png", TabCauHinh::BocTach, 2, Some("Thêm mô hình"));
    chup("app_pf_dr.png", TabCauHinh::BocTach, 3, None);
}

/// Popup profile xếp dọc + cột các bước, ô Nâng cao đã mở, profile gửi theo lô, thẻ Cấu hình mặc định (1600 × 900).
/// Chạy: DEMA4_ANH=<thư mục ảnh> cargo test --release -- --ignored chup_profile_doc
#[test]
#[ignore = "cần GPU"]
fn chup_profile_doc() {
    use crate::chuc_nang::cau_hinh::gui::hop_cau_hinh::{HopCauHinh, TabCauHinh};
    let ra = PathBuf::from(std::env::var("DEMA4_ANH").expect("DEMA4_ANH"));
    // `pf` = None: chỉ trang Cấu hình › Bóc tách; Some((profile, bước, mở Nâng cao))
    let chup = |ten: &str, pf: Option<(usize, u8, bool)>| {
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1600.0, 900.0)).with_pixels_per_point(1.0).build_eframe(move |cc| {
            cai_giao_dien(&cc.egui_ctx);
            let cfg = cau_hinh_mau_profile();
            let mut app = UngDungChinh { man: Man::BocTach, cfg: cfg.clone(), ..Default::default() };
            let mut hop = HopCauHinh::moi(&cfg, TabCauHinh::BocTach);
            match pf {
                Some((i, b, true)) => hop.bt.mo_profile_mo_rong(&cfg.boc_tach, i, b),
                Some((i, b, false)) => hop.bt.mo_profile_thu(&cfg.boc_tach, i, b),
                None => {}
            }
            app.mo_cau_hinh(&cc.egui_ctx, hop);
            app
        });
        for _ in 0..12 {
            h.run_steps(1);
            std::thread::sleep(Duration::from_millis(40));
        }
        h.render().unwrap().save(ra.join(ten)).unwrap();
    };
    chup("doc_bt.png", None);
    chup("doc_pf1.png", Some((0, 1, false)));
    chup("doc_pf1_nc_dv.png", Some((0, 1, true)));
    chup("doc_pf1_nc_mh.png", Some((0, 2, true)));
    chup("doc_pf1_dr.png", Some((0, 3, false)));
    chup("doc_pf2_lo.png", Some((1, 2, true)));
}

/// Hai dòng đầu vào màn Bóc tách: chế độ Mặc định 1-1 và profile, ba kiểu nơi ghi (Cạnh gốc / Đường dẫn / Google Sheet),
/// ba bề rộng cửa sổ + thẻ Tài khoản Google ở Cấu hình › Kho đám mây.
/// Chạy: DEMA4_ANH=<thư mục ảnh> cargo test --release -- --ignored chup_dau_vao_boc_tach
#[test]
#[ignore = "cần GPU"]
fn chup_dau_vao_boc_tach() {
    use crate::chuc_nang::boc_tach::core::profile::{NguonProfile, ProfileBocTach, SheetProfile, ViTriNguon, MA_NHANH};
    let thu_muc_anh = PathBuf::from(std::env::var("DEMA4_ANH").expect("DEMA4_ANH"));
    let d = std::env::temp_dir().join(format!("dema4_chup_dau_vao_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let nguon_tm = d.join("Ho_so_610");
    std::fs::create_dir_all(&nguon_tm).unwrap();
    crate::chung::thu_nghiem::tao_pdf(&nguon_tm.join("610.1.pdf"), 2);
    let nguon = vec![NguonProfile::moi(ViTriNguon::May { thu_muc: nguon_tm.display().to_string() })];
    let sheet = |link: &str| vec![SheetProfile { ma: String::new(), tab: String::new(), bat: true, tao_moi: link.is_empty(), ten_moi: String::new(), link: link.into() }];
    let link = "https://docs.google.com/spreadsheets/d/1AbCdEfGhIjKlMnOpQrStUvWxYz0123456789/edit";
    let mut goc = crate::chung::cau_hinh::CauHinh::default();
    goc.boc_tach.ds_profile.push(ProfileBocTach { ma: "p1".into(), ten: "Văn bản hành chính".into(), dung: true, nguon: nguon.clone(), ..ProfileBocTach::nhanh() });
    goc.boc_tach.ds_profile.push(ProfileBocTach { ma: "p2".into(), ten: "Hồ sơ ghi Sheet".into(), dung: true, nguon: nguon.clone(), sheet: sheet(link), ..ProfileBocTach::nhanh() });
    // (tên ảnh, rộng, profile, kiểu nơi ghi của chế độ Mặc định: "goc" | "dd" | "sheet")
    let ca = [
        ("bt_dau_1_1_goc_1920.png", 1920.0, MA_NHANH, "goc"),
        ("bt_dau_1_1_goc_1440.png", 1440.0, MA_NHANH, "goc"),
        ("bt_dau_1_1_goc_1200.png", 1200.0, MA_NHANH, "goc"),
        ("bt_dau_1_1_dd_1440.png", 1440.0, MA_NHANH, "dd"),
        ("bt_dau_1_1_sheet_1440.png", 1440.0, MA_NHANH, "sheet"),
        ("bt_dau_profile_goc_1920.png", 1920.0, "p1", ""),
        ("bt_dau_profile_goc_1440.png", 1440.0, "p1", ""),
        ("bt_dau_profile_goc_1200.png", 1200.0, "p1", ""),
        ("bt_dau_profile_sheet_1440.png", 1440.0, "p2", ""),
        ("bt_dau_1_1_sheet_1000.png", 1000.0, MA_NHANH, "sheet"),
        ("bt_dau_profile_sheet_1000.png", 1000.0, "p2", ""),
    ];
    for (ten, rong, profile, kieu) in ca {
        let mut cfg = goc.clone();
        cfg.boc_tach.profile_chon = profile.into();
        let pn = &mut cfg.boc_tach.profile_nhanh;
        pn.nguon = nguon.clone();
        match kieu {
            "dd" => pn.thu_muc_excel = d.join("Ket_qua_boc_tach").display().to_string(),
            "sheet" => {
                pn.excel = false;
                pn.sheet = sheet(link);
            }
            _ => {}
        }
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(rong, 360.0)).with_pixels_per_point(1.25).build_eframe(move |cc| {
            cai_giao_dien(&cc.egui_ctx);
            UngDungChinh { man: Man::BocTach, cfg: cfg.clone(), ..Default::default() }
        });
        for _ in 0..40 {
            h.run_steps(1);
            std::thread::sleep(Duration::from_millis(30));
        }
        h.render().unwrap().save(thu_muc_anh.join(ten)).unwrap();
    }
    let _ = std::fs::remove_dir_all(&d);
    let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1440.0, 700.0)).with_pixels_per_point(1.25).build_eframe(move |cc| {
        cai_giao_dien(&cc.egui_ctx);
        let cfg = crate::chung::cau_hinh::CauHinh::default();
        let mut app = UngDungChinh { man: Man::BocTach, cfg: cfg.clone(), ..Default::default() };
        app.mo_cau_hinh(&cc.egui_ctx, crate::chuc_nang::cau_hinh::gui::hop_cau_hinh::HopCauHinh::moi(&cfg, crate::chuc_nang::cau_hinh::gui::hop_cau_hinh::TabCauHinh::KhoDamMay));
        app
    });
    for _ in 0..6 {
        h.run_steps(1);
        std::thread::sleep(Duration::from_millis(30));
    }
    h.render().unwrap().save(thu_muc_anh.join("ch_kho_google.png")).unwrap();
}

/// Đổi qua lại hai profile có nguồn PDF thật (B: tên file rất dài + ghi Google Sheet) rồi chụp cả màn: khung PDF và hai
/// dòng đầu vào không được tràn khỏi cửa sổ. Chạy: DEMA4_ANH=<thư mục ảnh> cargo test --release -- --ignored chup_doi_profile_boc_tach
#[test]
#[ignore = "cần GPU"]
fn chup_doi_profile_boc_tach() {
    use crate::chuc_nang::boc_tach::core::profile::{NguonProfile, ProfileBocTach, SheetProfile, ViTriNguon};
    let thu_muc_anh = PathBuf::from(std::env::var("DEMA4_ANH").expect("DEMA4_ANH"));
    let d = std::env::temp_dir().join(format!("dema4_chup_doi_pf_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let (a, b) = (d.join("HS-A"), d.join("Ho_so_luu_tru_phong_tai_chinh_ke_hoach_nam_2015"));
    std::fs::create_dir_all(&a).unwrap();
    std::fs::create_dir_all(&b).unwrap();
    crate::chung::thu_nghiem::tao_pdf(&a.join("A01.pdf"), 2);
    crate::chung::thu_nghiem::tao_pdf(&b.join("To_trinh_so_15_TTr_TCKH_phe_duyet_du_toan_kinh_phi_hoat_dong_nam_2015_ban_chinh_thuc_da_ky.pdf"), 3);
    let nguon = |p: &std::path::Path| vec![NguonProfile::moi(ViTriNguon::May { thu_muc: p.display().to_string() })];
    let mut cfg = crate::chung::cau_hinh::CauHinh::default();
    cfg.boc_tach.ds_profile.push(ProfileBocTach { ma: "pa".into(), ten: "Hồ sơ A".into(), dung: true, nguon: nguon(&a), ..ProfileBocTach::nhanh() });
    let sheet = SheetProfile { ma: String::new(), tab: String::new(), bat: true, tao_moi: true, ten_moi: String::new(), link: String::new() };
    cfg.boc_tach.ds_profile.push(ProfileBocTach { ma: "pb".into(), ten: "Văn bản hành chính phòng Tài chính - Kế hoạch".into(), dung: true, nguon: nguon(&b), sheet: vec![sheet], ..ProfileBocTach::nhanh() });
    cfg.boc_tach.profile_chon = "pa".into();
    for (rong, hau_to) in [(1440.0, "1440"), (1200.0, "1200"), (1000.0, "1000")] {
        let cfg = cfg.clone();
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(rong, 760.0)).with_pixels_per_point(1.25).build_eframe(move |cc| {
            cai_giao_dien(&cc.egui_ctx);
            UngDungChinh { man: Man::BocTach, cfg: cfg.clone(), ..Default::default() }
        });
        let cho = |h: &mut egui_kittest::Harness<'_, UngDungChinh>| {
            for _ in 0..60 {
                h.run_steps(1);
                std::thread::sleep(Duration::from_millis(30));
            }
        };
        cho(&mut h);
        h.render().unwrap().save(thu_muc_anh.join(format!("doi_pf_a_{hau_to}.png"))).unwrap();
        for (ma, ten) in [("pb", "b"), ("pa", "a2"), ("pb", "b2")] {
            let ctx = h.ctx.clone();
            let s = h.state_mut();
            s.boc_tach.chon_profile(ma, &mut s.cfg.boc_tach, &ctx);
            cho(&mut h);
            h.render().unwrap().save(thu_muc_anh.join(format!("doi_pf_{ten}_{hau_to}.png"))).unwrap();
        }
    }
    let _ = std::fs::remove_dir_all(&d);
}
