use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::mpsc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui;

use super::*;
use crate::chung::pdf::dem::KetQuaDem;
use crate::giao_dien::chu_de::cai_giao_dien;
use crate::giao_dien::dinh_dang::{so_nguyen, so_thuc, thoi_gian_phut_giay};

#[test]
fn dinh_dang_so_kieu_viet_nam() {
    assert_eq!(so_nguyen(5063), "5.063");
    assert_eq!(so_nguyen(999), "999");
    assert_eq!(so_nguyen(1234567), "1.234.567");
    assert_eq!(so_thuc(885.0), "885");
    assert_eq!(so_thuc(885.5), "885,5");
    assert_eq!(so_thuc(12345.126), "12.345,13");
    assert_eq!(thoi_gian_phut_giay(Duration::from_millis(65_400)), "1 phút, 5,4 giây");
    assert_eq!(thoi_gian_phut_giay(Duration::from_millis(1_900)), "0 phút, 1,9 giây");
}

pub(crate) fn app_mau(noi_dung: &str) -> UngDung {
    let mut app = UngDung::default();
    for dong in noi_dung.lines() {
        app.them_dong(dong.to_string());
    }
    app
}

#[test]
fn loc_theo_kho_hien_moi_trang_cua_file_co_kho_do() {
    let noi_dung = "1/2\t/a/x.pdf => trang: 1\t595.0\t842.0\tDoc\tA4\t300\t\t-\n\
                    1/2\t/a/x.pdf => trang: 2\t842.0\t1191.0\tDoc\tA3\t300\t\t-\n\
                    2/2\t/a/y.pdf => trang: 1\t595.0\t842.0\tDoc\tA4\t300\tSat nguong A5 (90%)\tCó";
    let mut app = app_mau(noi_dung);
    app.bo_loc = BoLoc::Kho(3); // A3: chỉ file x.pdf, cả 2 trang
    assert_eq!(app.dong_hien().unwrap(), &[0, 1]);
    app.bo_loc = BoLoc::Kho(4); // A4: cả 2 file
    assert_eq!(app.dong_hien().unwrap(), &[0, 1, 2]);
    app.bo_loc = BoLoc::CanhBao;
    assert_eq!(app.dong_hien().unwrap(), &[2]);
    app.them_dong("Lỗi mở tệp: /a/z.pdf".into());
    app.bo_loc = BoLoc::Loi;
    assert_eq!(app.dong_hien().unwrap(), &[3]);
    app.bo_loc = BoLoc::CanhBao; // lỗi không lẫn vào cảnh báo
    assert_eq!(app.dong_hien().unwrap(), &[2]);
    app.bo_loc = BoLoc::TatCa;
    assert!(app.dong_hien().is_none());

    // Lọc theo cột Ký số: x.pdf (2 trang) = "-", y.pdf (1 trang) = "Có"
    app.loc_ky_so = LocKySo::Co;
    assert_eq!(app.dong_hien().unwrap(), &[2]);
    app.loc_ky_so = LocKySo::TatCa;
    // Kết hợp tab A4 + ký số Có: chỉ trang A4 của y.pdf
    app.bo_loc = BoLoc::Kho(4);
    app.loc_ky_so = LocKySo::Co;
    assert_eq!(app.dong_hien().unwrap(), &[2]);
}

#[test]
fn quy_a4_tinh_lai_khi_doi_he_so() {
    let mut app = app_mau("1/1\t/a/x.pdf => trang: 1\t595.0\t842.0\tDoc\tA4\t300\t\t-\n1/1\t/a/x.pdf => trang: 2\t842.0\t1191.0\tDoc\tA3\t300\t\t-");
    assert_eq!(app.quy_a4_hien_tai(), Some(3.0)); // mặc định: 1 trang A4 × 1 + 1 trang A3 × 2
    app.quy_tac.he_so[3] = 2.5;
    assert_eq!(app.quy_a4_hien_tai(), Some(3.5));
}

#[test]
fn trang_lon_hon_a0_quy_a4_theo_dien_tich_that() {
    // Trang A0 chuẩn tính 16; trang 2x A0 (4767,88 x 3370,39) vẫn là khổ A0 nhưng quy ~32,06 A4
    let mut app = app_mau(
        "1/1\t/a/x.pdf => trang: 1\t2383.94\t3370.39\tDọc\tA0\t-\t\t-\n\
         1/1\t/a/x.pdf => trang: 2\t4767.88\t3370.39\tNgang\tA0\t-\t\t-",
    );
    let q = app.quy_a4_hien_tai().unwrap();
    assert_eq!(q, 48.06); // 16 + 32,06 (2 x 16,03), làm tròn 2 chữ số
    // Hệ số A0 là mức sàn: nâng lên 40 thì trang chuẩn tính 40, trang lớn (~32) cũng lên 40
    app.quy_tac.he_so[0] = 40.0;
    assert_eq!(app.quy_a4_hien_tai(), Some(80.0));
}

#[test]
fn luong_dem_chet_khong_lam_sap_giao_dien() {
    let mut app = UngDung::default();
    let (gui, nhan) = mpsc::channel::<SuKien>();
    app.dang_dem = Some(DangDem { nhan, dung: Arc::new(AtomicBool::new(false)), thu_muc: "x".into(), bat_dau: Instant::now(), lan: app.license.bat_dau(crate::chung::license::ChucNang::Dem).unwrap() });
    drop(gui); // luồng đếm panic/chết: đầu gửi bị huỷ mà chưa có Xong
    assert!(app.nhan_su_kien().is_none());
    assert!(app.dang_dem.is_none());
    assert!(app.trang_thai.starts_with("Lỗi"), "{}", app.trang_thai);
}

#[test]
fn them_dong_du_lieu_di_dang_khong_panic() {
    let mut app = UngDung::default();
    for dong in [
        "",
        "\t",
        "STT\tTrang",
        "1/2",
        "a\tb\tc\td\te\tf\tg\th",       // thiếu cột
        "a\tb\tc\td\te\tf\tg\th\ti\tj", // thừa cột
        "abc/5\t/a/x.pdf => trang: 1\t595\t842\tDọc\tA4\t300\t\tCó",
        "0/5\t/a/x.pdf => trang: 2\t595\t842\tDọc\tA4\t300\t\tCó",
        "18446744073709551615/18446744073709551615\t/a/y.pdf => trang: 1\t\t\t\tZZ\t\t\t",
        "5/0\t/a/z.pdf\t-\t-\t-\t-\t-\t-\t-",
        "Lỗi mở tệp: ",
    ] {
        app.them_dong(dong.to_string());
    }
    // 4 dòng 9 cột + 1 dòng lỗi được nhận, các dòng khác bị bỏ qua; mọi bộ lọc chạy không panic
    assert_eq!(app.dong.len(), 5);
    assert_eq!(app.kho_cua_file.len(), 3, "x.pdf, y.pdf, z.pdf là 3 file");
    for loc in [BoLoc::CanhBao, BoLoc::Loi, BoLoc::Kho(0), BoLoc::Kho(4), BoLoc::TatCa] {
        app.bo_loc = loc;
        let _ = app.dong_hien();
    }
    app.loc_ky_so = LocKySo::Co;
    assert_eq!(app.dong_hien().unwrap(), &[0, 1]);
}

#[test]
fn nut_copy_chi_co_ket_qua_sau_khi_dem_xong() {
    let mut app = UngDung::default();
    assert!(app.ket_qua_chep.is_none());
    let kq = KetQuaDem { dong_tong_hop: vec![], dong_chi_tiet: vec![], tong_hop: "\nKẾT QUẢ ĐẾM\n===\n".into(), so_file_loi: 0, tong_so_trang: 0, quy_a4: None, so_trang_canh_bao: 0 };
    app.thu_muc = std::env::temp_dir().display().to_string();
    let xong = DaXong { thu_muc: std::env::temp_dir().join("dema4_kiem_thu_copy").display().to_string(), thoi_gian: Duration::from_secs(1), da_dung: false };
    std::fs::create_dir_all(&xong.thu_muc).unwrap();
    app.luu_va_thong_bao(&kq, xong);
    assert_eq!(app.ket_qua_chep.as_deref(), Some("KẾT QUẢ ĐẾM\n===\n"));
    let _ = std::fs::remove_dir_all(std::env::temp_dir().join("dema4_kiem_thu_copy"));
}

#[test]
#[ignore = "cần GPU và file mẫu, chỉ chạy tay khi chỉnh giao diện"]
fn chup_giao_dien() {
    let mau = std::env::var("DEMA4_MAU").expect("DEMA4_MAU");
    let thu_muc_anh = PathBuf::from(std::env::var("DEMA4_ANH").expect("DEMA4_ANH"));
    let noi_dung = std::fs::read_to_string(&mau).unwrap();

    let tao_app = |dang_dem: bool, bo_loc: BoLoc, popup: bool| {
        let mut app = app_mau(&noi_dung);
        app.thu_muc = Path::new(&mau).parent().unwrap().display().to_string();
        app.them_dong(format!("Lỗi mở tệp: {}/loi/file_hong.pdf", app.thu_muc));
        app.bo_loc = bo_loc;
        if dang_dem {
            let (gui, nhan) = mpsc::channel();
            std::mem::forget(gui); // giữ kênh mở để app coi như đang đếm
            app.dang_dem = Some(DangDem { nhan, dung: Arc::new(AtomicBool::new(false)), thu_muc: app.thu_muc.clone(), bat_dau: Instant::now(), lan: app.license.bat_dau(crate::chung::license::ChucNang::Dem).unwrap() });
            app.tien_do = Some((48, 121));
        } else {
            app.tien_do = Some((121, 121));
            app.ket_qua_chep = Some("KẾT QUẢ ĐẾM".into());
        }
        if popup {
            app.co_telegram = true;
            app.thong_bao = Some(ThongBaoXong {
                ten_thu_muc: "appt".into(),
                so_file_dem: 115,
                so_file_loi: 6,
                so_trang: 849,
                quy_a4: 885.0,
                thoi_gian: Duration::from_millis(65_400),
                da_dung: false,
                ket_qua: Ok(PathBuf::from("appt_dem.txt")),
            });
        }
        app
    };

    for (ten, dang_dem, bo_loc, popup) in [
        ("1_xong", false, BoLoc::TatCa, false),
        ("2_loc_a0", false, BoLoc::Kho(0), false),
        ("3_loc_canh_bao", false, BoLoc::CanhBao, false),
        ("4_dang_dem", true, BoLoc::TatCa, false),
        ("5_popup_xong", false, BoLoc::TatCa, true),
    ] {
        let mut harness = egui_kittest::Harness::builder().with_size(egui::vec2(980.0, 600.0)).with_pixels_per_point(2.0).build_eframe(|cc| {
            cai_giao_dien(&cc.egui_ctx);
            tao_app(dang_dem, bo_loc, popup)
        });
        harness.run_steps(4);
        harness.render().unwrap().save(thu_muc_anh.join(format!("{ten}.png"))).unwrap();
    }
}
