//! Màn Bóc tách chạy trong cửa sổ chính (máy chủ mô hình giả).

use super::*;

/// Bấm nút chạy ở thanh dưới. Mẫu Red Hat mở hộp xác nhận (nút xác nhận mang nhãn không kèm số, vd "Tiếp tục (1)" →
/// "Tiếp tục"): bấm tiếp để chạy; Cổ điển chạy ngay.
fn bam_chay(h: &mut egui_kittest::Harness<'_, UngDungChinh>, nhan: &str) {
    use egui_kittest::kittest::Queryable;
    let bat_dau = std::time::Instant::now();
    while h.query_by_label(nhan).is_none() {
        assert!(bat_dau.elapsed() < std::time::Duration::from_secs(10), "không thấy nút {nhan}");
        std::thread::sleep(std::time::Duration::from_millis(20));
        h.run_steps(2);
    }
    h.get_by_label(nhan).click();
    h.run_steps(3);
    let cho_xn = |h: &egui_kittest::Harness<'_, UngDungChinh>| matches!(h.state().boc_tach.hop, Some(crate::chuc_nang::boc_tach::gui::Hop::XacNhanChay(..)));
    if !cho_xn(h) {
        return;
    }
    // Hộp phủ lên thanh dưới (bấm nền hộp là huỷ): thử từ nút trên cùng xuống, dừng khi hộp đóng
    let xac_nhan = nhan.split(" (").next().unwrap_or(nhan);
    let so_nut = h.get_all_by_label(xac_nhan).count();
    for k in (0..so_nut).rev() {
        if !cho_xn(h) {
            break;
        }
        h.get_all_by_label(xac_nhan).nth(k).unwrap().click();
        h.run_steps(3);
    }
    let bt = &h.state().boc_tach;
    assert!(!cho_xn(h) && (bt.dang_chay() || bt.tong_ket.is_some() || bt.hop_license.is_some()), "bấm xác nhận {xac_nhan} phải chạy (không phải huỷ)");
}

#[test]
fn cau_hinh_boc_tach_chon_ncc_mac_dinh_va_kiem_tra_ket_noi() {
    use egui_kittest::kittest::Queryable;
    let ds = serde_json::json!({ "object": "list", "data": [{ "id": "5CD-AI/Vintern-1B-v3_5" }] }).to_string();
    let (dc, _nhan) = crate::chuc_nang::boc_tach::core::mo_hinh::tests::may_chu_gia(vec![(200, vec![], ds)]);
    let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1100.0, 720.0)).build_eframe(move |cc| {
        cai_giao_dien(&cc.egui_ctx);
        let mut cfg = crate::chung::cau_hinh::CauHinh::default();
        cfg.boc_tach.mo_hinh_mut(NhaCungCap::NoiBo).dia_chi = dc.clone();
        let mut app = UngDungChinh { man: Man::BocTach, cfg: cfg.clone(), khoa_bt: Default::default(), ..Default::default() };
        app.hop_cau_hinh = Some(crate::chuc_nang::cau_hinh::gui::hop_cau_hinh::HopCauHinh::moi(&cfg, crate::chuc_nang::cau_hinh::gui::hop_cau_hinh::TabCauHinh::BocTach));
        app
    });
    h.run();
    h.get_by_label("Kiểm tra kết nối").click();
    for _ in 0..50 {
        h.run_steps(1);
        if h.state().hop_cau_hinh.as_ref().unwrap().nhap.boc_tach.mo_hinh(NhaCungCap::NoiBo).model == "5CD-AI/Vintern-1B-v3_5" {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let hop = h.state().hop_cau_hinh.as_ref().unwrap();
    assert_eq!(hop.nhap.boc_tach.mo_hinh(NhaCungCap::NoiBo).model, "5CD-AI/Vintern-1B-v3_5", "máy chủ 1 model → tự điền model");
    h.get_by_label("Gemini").click();
    h.run();
    assert_eq!(h.state().hop_cau_hinh.as_ref().unwrap().bt.ncc, NhaCungCap::Gemini);
    h.get_by_label("Đặt làm mặc định").click();
    h.run();
    assert_eq!(h.state().hop_cau_hinh.as_ref().unwrap().nhap.boc_tach.mac_dinh, Some(NhaCungCap::Gemini));
    h.get_by_label("Lưu").click();
    h.run();
    assert_eq!(h.state().cfg.boc_tach.mac_dinh, Some(NhaCungCap::Gemini));
    assert!(h.state().hop_cau_hinh.as_ref().is_some_and(|x| x.ds_doi().is_empty()), "Lưu ở lại trang, hết thay đổi");
}

#[test]
fn boc_tach_chay_hang_loat_loi_loc_chay_lai_va_mo_lai() {
    use crate::chuc_nang::boc_tach::gui::ket_qua::TrangThai;
    use egui_kittest::kittest::Queryable;
    // VB01: 2 trang đọc; VB02: lỗi 500 ở trang đầu; VB03: 2 trang đọc
    let (d, cfg) = boc_tach_thu("hang_loat", vec![Ok(BT_DAU), Ok(BT_CUOI), Err(500), Ok(BT_DAU), Ok(BT_CUOI)]);
    let goc = d.display().to_string();
    let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1240.0, 820.0)).build_eframe({
        let cfg = cfg.clone();
        move |cc| {
            cai_giao_dien(&cc.egui_ctx);
            UngDungChinh { man: Man::BocTach, cfg: cfg.clone(), khoa_bt: Default::default(), ..Default::default() }
        }
    });
    let ctx = h.ctx.clone();
    let _ = std::fs::remove_file(crate::chuc_nang::boc_tach::core::luu::file_jsonl(&d));
    h.state_mut().boc_tach.chon_thu_muc(goc.clone(), &ctx);
    cho_boc_tach(&mut h, |s| s.boc_tach.files.len() == 3);
    (h.state_mut().boc_tach.ncc, h.state_mut().boc_tach.loai) = (Some(NhaCungCap::NoiBo), Some(0));
    h.run_steps(2);
    bam_chay(&mut h, "Bắt đầu");
    cho_boc_tach(&mut h, |s| !s.boc_tach.dang_chay() && s.boc_tach.tt.iter().all(|t| !matches!(t, TrangThai::Cho)));
    h.run_steps(2);
    let bt = &h.state().boc_tach;
    assert!(matches!(&bt.tt[0], TrangThai::Xong(b) if b.gia_tri["nguoi_ky"] == "Trần Thị B" && b.gia_tri["so_ky_hieu"] == "15/TTr-TCKH"));
    assert!(matches!(&bt.tt[1], TrangThai::Loi(e) if e.contains("500")));
    assert!(matches!(&bt.tt[2], TrangThai::Xong(_)));
    assert!(bt.tong_ket.is_some(), "popup Đã bóc tách xong");
    assert_eq!(bt.canh_bao().as_deref(), Some("Kiểm tra: 1 file lỗi (VB02.pdf)"));
    h.get_by_label("Xem file lỗi").click();
    h.run_steps(2);
    assert_eq!(h.state().boc_tach.kq.loc, "lỗi");
    assert_eq!(h.state().boc_tach.hien(), [1]);
    h.get_by_label("Chạy lại (1)");
    // Mở lại (chuyển chức năng rồi quay về): kết quả nạp từ jsonl
    h.state_mut().boc_tach.dat_lai();
    h.state_mut().boc_tach.chon_thu_muc(goc.clone(), &ctx);
    cho_boc_tach(&mut h, |s| s.boc_tach.files.len() == 3);
    h.state_mut().boc_tach.loai = Some(0);
    h.state_mut().boc_tach.nap_ket_qua();
    assert!(matches!(&h.state().boc_tach.tt[0], TrangThai::Xong(_)));
    assert!(matches!(&h.state().boc_tach.tt[1], TrangThai::Loi(_)));
    let _ = std::fs::remove_dir_all(crate::chung::du_lieu_an::thu_muc_an(&d));
    let _ = std::fs::remove_dir_all(d.parent().unwrap());
}

#[test]
fn boc_tach_ghi_excel_va_google_sheet_qua_apps_script() {
    use crate::chuc_nang::boc_tach::gui::ket_qua::TrangThai;
    let (d, mut cfg) = boc_tach_thu("excel_sheet", vec![Ok(BT_DAU), Ok(BT_CUOI), Err(500), Ok(BT_DAU), Ok(BT_CUOI)]);
    let ok = serde_json::json!({ "ok": true }).to_string();
    let (dc_as, nhan_as) = crate::chuc_nang::boc_tach::core::mo_hinh::tests::may_chu_gia((0..6).map(|_| (200, vec![], ok.clone())).collect());
    (cfg.boc_tach.ghi_sheet, cfg.boc_tach.sheet_cach) = (true, crate::chung::cau_hinh::CachGhiSheet::AppsScript);
    let khoa: std::collections::BTreeMap<String, String> = [("apps_script".to_string(), format!("{dc_as}/exec"))].into();
    let goc = d.display().to_string();
    let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1240.0, 820.0)).build_eframe(move |cc| {
        cai_giao_dien(&cc.egui_ctx);
        UngDungChinh { man: Man::BocTach, cfg: cfg.clone(), khoa_bt: khoa.clone(), ..Default::default() }
    });
    let ctx = h.ctx.clone();
    let _ = std::fs::remove_file(crate::chuc_nang::boc_tach::core::luu::file_jsonl(&d));
    h.state_mut().boc_tach.chon_thu_muc(goc, &ctx);
    // Khoảng ghi lại cả tab rút ngắn cho test (thật: 1 phút)
    h.state_mut().boc_tach.khoang_sheet = std::time::Duration::from_millis(300);
    cho_boc_tach(&mut h, |s| s.boc_tach.files.len() == 3);
    (h.state_mut().boc_tach.ncc, h.state_mut().boc_tach.loai) = (Some(NhaCungCap::NoiBo), Some(0));
    h.run_steps(2);
    bam_chay(&mut h, "Bắt đầu");
    cho_boc_tach(&mut h, |s| !s.boc_tach.dang_chay() && s.boc_tach.tt.iter().all(|t| !matches!(t, TrangThai::Cho)));
    cho_boc_tach(&mut h, |s| s.boc_tach.sheet.as_ref().is_some_and(|q| q.trang_thai().so_dong == 3 && !q.trang_thai().con_doi));
    // Excel cạnh thư mục nguồn: 3 dòng (1 lỗi), ngày giữ dạng chữ
    let f = crate::chuc_nang::boc_tach::core::excel::duong_dan(&d, "");
    assert!(matches!(&h.state().boc_tach.excel, Some(Ok(p)) if *p == f));
    let bang = crate::chuc_nang::muc_luc::core::doc_bang::doc(&f, None, 1).unwrap();
    assert_eq!(bang.dong.len(), 3);
    assert_eq!((bang.dong[0][0].as_str(), bang.dong[0][5].as_str(), bang.dong[0][8].as_str()), ("VB01.pdf", "20/01/2015", "Trần Thị B"));
    assert!(bang.dong[1][9].contains("500"));
    // Ghi lại cả tab (tab trống ở Cấu hình = tên thư mục nguồn); lần ghi cuối chứa đủ 3 file
    let yc: Vec<String> = nhan_as.try_iter().collect();
    assert!(yc.len() < 6, "gom theo cờ, không gọi API mỗi file");
    let cuoi = yc.last().unwrap();
    let tab = d.file_name().unwrap().to_string_lossy();
    assert!(cuoi.contains(&format!("\"tab\":\"{tab}\"")) && cuoi.contains("\"ghi_lai\":true") && cuoi.contains("VB01.pdf") && cuoi.contains("VB03.pdf") && cuoi.contains("Lỗi bóc tách"));
    let _ = std::fs::remove_file(&f);
    let _ = std::fs::remove_dir_all(crate::chung::du_lieu_an::thu_muc_an(&d));
    let _ = std::fs::remove_dir_all(&d);
}

/// Chạy thật đầu-cuối: mô hình + trạm license thật, sao lưu lên Drive.
/// DEMA4_E2E_THU_MUC=<thư mục PDF> DEMA4_E2E_CFG=<file .sohoa-sm.cfg> (dùng 1 lượt license của máy này).
#[test]
#[ignore]
fn boc_tach_that_dau_cuoi_sao_luu_len_tram() {
    use crate::chuc_nang::boc_tach::gui::ket_qua::TrangThai;
    let (Ok(thu_muc), Ok(f_cfg)) = (std::env::var("DEMA4_E2E_THU_MUC"), std::env::var("DEMA4_E2E_CFG")) else { return };
    let cfg = crate::chung::cau_hinh::CauHinh::phan_tich(&std::fs::read_to_string(f_cfg).unwrap());
    let kt = crate::chung::license::KiemTra::that();
    kt.mo_app();
    let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1240.0, 820.0)).build_eframe(move |cc| {
        cai_giao_dien(&cc.egui_ctx);
        let mut app = UngDungChinh { man: Man::BocTach, cfg: cfg.clone(), ..Default::default() };
        app.boc_tach.license = kt.clone();
        app
    });
    let ctx = h.ctx.clone();
    let cho = |h: &mut egui_kittest::Harness<'_, UngDungChinh>, giay: u64, xong: &dyn Fn(&UngDungChinh) -> bool| {
        let het = std::time::Instant::now() + Duration::from_secs(giay);
        while std::time::Instant::now() < het {
            h.run_steps(1);
            if xong(h.state()) {
                return;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        panic!("quá thời gian chờ");
    };
    h.state_mut().boc_tach.chon_thu_muc(thu_muc, &ctx);
    cho(&mut h, 60, &|s| !s.boc_tach.files.is_empty());
    let n = h.state().boc_tach.files.len();
    (h.state_mut().boc_tach.ncc, h.state_mut().boc_tach.loai) = (Some(NhaCungCap::NoiBo), Some(0));
    h.run_steps(2);
    bam_chay(&mut h, "Bắt đầu");
    cho(&mut h, 900, &|s| !s.boc_tach.dang_chay() && s.boc_tach.tt.iter().all(|t| !matches!(t, TrangThai::Cho)));
    let tt = &h.state().boc_tach.tt;
    eprintln!("bóc xong: {} đọc được, {} lỗi / {n} file", tt.iter().filter(|t| matches!(t, TrangThai::Xong(_))).count(), tt.iter().filter(|t| matches!(t, TrangThai::Loi(_))).count());
    // Sao lưu: lần đầu ghi ngay, các thay đổi sau gom ≤ 1 phút → chờ tới khi hết thay đổi chưa ghi
    cho(&mut h, 300, &|s| s.boc_tach.sao_luu.as_ref().is_some_and(|q| q.trang_thai().so_dong == n && !q.trang_thai().con_doi));
    let tt = h.state().boc_tach.sao_luu.as_ref().unwrap().trang_thai();
    assert!(tt.loi.is_none(), "{:?}", tt.loi);
    eprintln!("sao lưu: {} dòng, mã máy {}", tt.so_dong, crate::chung::license::ma_may());
}

/// Màn Bóc tách với license giả hạn mức `han` (đã kiểm tra với trạm giả).
fn boc_tach_license(ten: &str, han: u32, phan_hoi: Vec<Result<&'static str, u16>>) -> (PathBuf, egui_kittest::Harness<'static, UngDungChinh>, Arc<crate::chung::license::KiemTra>) {
    let (d, cfg) = boc_tach_thu(ten, phan_hoi);
    let kt = crate::chung::license::KiemTra::gia(Arc::new(crate::chung::tram::KhoGia::moi(han)));
    kt.mo_app();
    kt.moc().recv().unwrap();
    let kt2 = kt.clone();
    let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1240.0, 820.0)).build_eframe(move |cc| {
        cai_giao_dien(&cc.egui_ctx);
        let mut app = UngDungChinh { man: Man::BocTach, cfg: cfg.clone(), khoa_bt: Default::default(), ..Default::default() };
        app.boc_tach.license = kt2.clone();
        app
    });
    let ctx = h.ctx.clone();
    let _ = std::fs::remove_file(crate::chuc_nang::boc_tach::core::luu::file_jsonl(&d));
    h.state_mut().boc_tach.chon_thu_muc(d.display().to_string(), &ctx);
    // Khoảng ghi lại cả bảng rút ngắn cho test (thật: 1 phút)
    h.state_mut().boc_tach.khoang_sheet = std::time::Duration::from_millis(300);
    cho_boc_tach(&mut h, |s| s.boc_tach.files.len() == 3);
    (h.state_mut().boc_tach.ncc, h.state_mut().boc_tach.loai) = (Some(NhaCungCap::NoiBo), Some(0));
    h.run_steps(2);
    (d, h, kt)
}

#[test]
fn boc_tach_het_luot_hien_popup_khong_chay() {
    let (d, mut h, _) = boc_tach_license("het_luot", 0, vec![]);
    bam_chay(&mut h, "Bắt đầu");
    h.run_steps(3);
    assert!(h.state().boc_tach.hop_license.is_some(), "hết lượt → popup license");
    assert!(!h.state().boc_tach.dang_chay());
    let _ = std::fs::remove_dir_all(d.parent().unwrap());
}

#[test]
fn boc_tach_tru_1_luot_va_hoan_luot_khi_moi_file_loi() {
    use crate::chuc_nang::boc_tach::gui::ket_qua::TrangThai;
    use egui_kittest::kittest::Queryable;
    // Lần 1: có file đọc được → trừ 1 lượt, gửi thống kê
    let (d, mut h, kt) = boc_tach_license("tru_luot", 5, vec![Ok(BT_DAU), Ok(BT_CUOI), Err(500), Err(500), Err(500), Err(500), Err(500)]);
    let truoc = kt.luot().unwrap().0;
    bam_chay(&mut h, "Bắt đầu");
    cho_boc_tach(&mut h, |s| !s.boc_tach.dang_chay() && s.boc_tach.tt.iter().all(|t| !matches!(t, TrangThai::Cho)));
    h.run_steps(2);
    assert!(h.state().boc_tach.tong_ket.is_some());
    let _ = kt.moc().recv_timeout(Duration::from_secs(5));
    assert_eq!(kt.luot().unwrap().0, truoc + 1, "1 lần Bắt đầu = 1 lượt");
    // Sao lưu kết quả lên trạm luôn chạy (không cần bật Google Sheet ở Cấu hình)
    cho_boc_tach(&mut h, |s| s.boc_tach.sao_luu.as_ref().is_some_and(|q| q.trang_thai().so_dong == 3 && !q.trang_thai().con_doi));
    // Lần 2: lọc file lỗi, chạy lại, vẫn lỗi hết → hoàn lượt
    h.get_by_label("Xem file lỗi").click();
    h.run_steps(2);
    bam_chay(&mut h, "Chạy lại (2)");
    cho_boc_tach(&mut h, |s| !s.boc_tach.dang_chay() && s.boc_tach.tong_ket.is_some());
    let _ = kt.moc().recv_timeout(Duration::from_secs(5));
    assert_eq!(kt.luot().unwrap().0, truoc + 1, "không file nào đọc được → hoàn lượt");
    let _ = std::fs::remove_dir_all(crate::chung::du_lieu_an::thu_muc_an(&d));
    let _ = std::fs::remove_dir_all(d.parent().unwrap());
}

#[test]
fn boc_tach_tiep_tuc_chi_doc_file_chua_co_ket_qua_chay_lai_tat_ca_phai_xac_nhan() {
    use crate::chuc_nang::boc_tach::gui::ket_qua::TrangThai;
    use egui_kittest::kittest::Queryable;
    // Lần 1 đọc cả 3 file; lần 2 (Tiếp tục) chỉ được đọc VB03
    let (d, mut h, kt) = boc_tach_license("tiep_tuc", 10, vec![Ok(BT_DAU), Ok(BT_CUOI), Err(500), Ok(BT_DAU), Ok(BT_CUOI), Ok(BT_DAU), Ok(BT_CUOI)]);
    let dem_dong = || std::fs::read_to_string(crate::chuc_nang::boc_tach::core::luu::file_jsonl(&d)).map_or(0, |s| s.lines().count());
    bam_chay(&mut h, "Bắt đầu");
    cho_boc_tach(&mut h, |s| !s.boc_tach.dang_chay() && s.boc_tach.tt.iter().all(|t| !matches!(t, TrangThai::Cho)));
    h.state_mut().boc_tach.tong_ket = None;
    // Mô phỏng mở lại khi VB03 chưa đọc (tắt app giữa chừng)
    h.state_mut().boc_tach.tt[2] = TrangThai::Cho;
    h.run_steps(2);
    h.get_by_label("Chạy lại tất cả"); // nút phụ có mặt
    // Lượt của lần 1 ghi lên trạm ở luồng nền: chờ xong rồi mới chụp số lượt (không thì lần sau thấy +2)
    let _ = kt.moc().recv_timeout(Duration::from_secs(5));
    let (truoc, luot) = (dem_dong(), kt.luot().unwrap().0);
    bam_chay(&mut h, "Tiếp tục (1)");
    cho_boc_tach(&mut h, |s| !s.boc_tach.dang_chay() && matches!(s.boc_tach.tt[2], TrangThai::Xong(_)));
    assert_eq!(dem_dong(), truoc + 1, "chỉ đọc 1 file chưa có kết quả, không đọc lại VB01 / VB02");
    h.state_mut().boc_tach.tong_ket = None;
    let _ = kt.moc().recv_timeout(Duration::from_secs(5));
    // Đọc hết → nút chính là Chạy lại tất cả; Huỷ ở hộp xác nhận → không đọc, không trừ lượt
    h.run_steps(2);
    let luot_sau_tiep_tuc = kt.luot().unwrap().0;
    assert_eq!(luot_sau_tiep_tuc, luot + 1, "Tiếp tục = 1 lượt");
    h.get_by_label("Chạy lại tất cả").click();
    h.run_steps(2);
    assert!(matches!(h.state().boc_tach.hop, Some(crate::chuc_nang::boc_tach::gui::Hop::XacNhanChayLai)));
    let truoc = dem_dong();
    h.get_by_label("Huỷ").click();
    h.run_steps(3);
    assert!(h.state().boc_tach.hop.is_none() && !h.state().boc_tach.dang_chay());
    assert_eq!((dem_dong(), kt.luot().unwrap().0), (truoc, luot_sau_tiep_tuc), "Huỷ: không gọi mô hình, không trừ lượt");
    let _ = std::fs::remove_dir_all(crate::chung::du_lieu_an::thu_muc_an(&d));
    let _ = std::fs::remove_dir_all(d.parent().unwrap());
}

#[test]
fn dong_app_luc_dang_boc_tach_thi_hoi_khong_dong_ngay() {
    use egui_kittest::kittest::Queryable;
    let (d, mut h, _) = boc_tach_license("dong_app", 10, vec![Ok(BT_DAU), Ok(BT_CUOI), Ok(BT_DAU), Ok(BT_CUOI), Ok(BT_DAU), Ok(BT_CUOI)]);
    bam_chay(&mut h, "Bắt đầu");
    h.run_steps(1);
    assert!(h.state().boc_tach.dang_chay(), "đã bắt đầu chạy");
    h.input_mut().viewports.entry(egui::ViewportId::ROOT).or_default().events.push(egui::ViewportEvent::Close);
    h.run_steps(1);
    assert!(h.state().hoi_dong_chay, "đóng app lúc đang bóc tách → hỏi Thoát luôn / Huỷ");
    assert!(!h.state().cho_dong, "chưa đóng");
    h.run_steps(2);
    h.get_by_label("Thoát luôn");
    h.get_by_label("Huỷ").click();
    h.run_steps(2);
    // Không chờ lần chạy xong (máy chạy test song song có thể chậm): chỉ cần hộp đóng và app vẫn mở
    assert!(!h.state().hoi_dong_chay && !h.state().cho_dong, "Huỷ: app vẫn mở, lần chạy tiếp tục");
    let _ = std::fs::remove_dir_all(crate::chung::du_lieu_an::thu_muc_an(&d));
    let _ = std::fs::remove_dir_all(d.parent().unwrap());
}

#[test]
fn boc_tach_reocr_doc_lai_1_file_cap_nhat_bang_va_excel() {
    use crate::chuc_nang::boc_tach::gui::ket_qua::TrangThai;
    use egui_kittest::kittest::Queryable;
    // Chạy: VB01 đọc được, VB02 lỗi 500, VB03 đọc được; ReOCR VB02 (2 trang) đọc được
    let (d, mut h, _) = boc_tach_license("reocr", 10, vec![Ok(BT_DAU), Ok(BT_CUOI), Err(500), Ok(BT_DAU), Ok(BT_CUOI), Ok(BT_DAU), Ok(BT_CUOI)]);
    bam_chay(&mut h, "Bắt đầu");
    cho_boc_tach(&mut h, |s| !s.boc_tach.dang_chay() && s.boc_tach.tt.iter().all(|t| !matches!(t, TrangThai::Cho)));
    h.state_mut().boc_tach.tong_ket = None;
    h.state_mut().boc_tach.kq.i_xem = 1;
    h.run_steps(3);
    assert!(matches!(h.state().boc_tach.tt[1], TrangThai::Loi(_)));
    h.get_by_label("ReOCR").click();
    cho_boc_tach(&mut h, |s| s.boc_tach.kq.doc_lai.is_none() && matches!(s.boc_tach.tt[1], TrangThai::Xong(_)));
    assert!(matches!(&h.state().boc_tach.tt[1], TrangThai::Xong(b) if b.gia_tri["so_ky_hieu"] == "15/TTr-TCKH"));
    let ds = crate::chuc_nang::boc_tach::core::luu::doc(&crate::chuc_nang::boc_tach::core::luu::file_jsonl(&d), "Văn bản hành chính");
    assert!(ds["VB02.pdf"].loi.is_none(), "jsonl ghi bản đọc lại");
    let bang = crate::chuc_nang::muc_luc::core::doc_bang::doc(&crate::chuc_nang::boc_tach::core::excel::duong_dan(&d, ""), None, 1).unwrap();
    assert_eq!(bang.dong[1][4], "15/TTr-TCKH", "Excel cập nhật dòng VB02");
    let _ = std::fs::remove_dir_all(crate::chung::du_lieu_an::thu_muc_an(&d));
    let _ = std::fs::remove_dir_all(d.parent().unwrap());
}

#[test]
fn boc_tach_xoa_hoac_sua_loai_giua_chung_khong_treo_khong_lech_cot() {
    use crate::chuc_nang::boc_tach::gui::ket_qua::TrangThai;
    let (d, mut h, _) = boc_tach_license("doi_loai", 10, vec![Ok(BT_DAU), Ok(BT_CUOI), Ok(BT_DAU), Ok(BT_CUOI), Ok(BT_DAU), Ok(BT_CUOI)]);
    bam_chay(&mut h, "Bắt đầu");
    h.run_steps(1);
    // Giữa lúc chạy: đảo thứ tự trường của loại đang dùng rồi bỏ chọn loại (như xoá loại)
    h.state_mut().boc_tach.ds_loai[0].truong.reverse();
    h.state_mut().boc_tach.loai = None;
    cho_boc_tach(&mut h, |s| !s.boc_tach.dang_chay());
    let bt = &h.state().boc_tach;
    assert!(bt.tong_ket.is_some(), "lần chạy vẫn kết thúc (không treo)");
    assert!(bt.tt.iter().all(|t| matches!(t, TrangThai::Xong(b) if b.gia_tri["so_ky_hieu"] == "15/TTr-TCKH" && b.gia_tri["nguoi_ky"] == "Trần Thị B")), "đúng cột theo loại lúc bấm Bắt đầu");
    let _ = std::fs::remove_dir_all(crate::chung::du_lieu_an::thu_muc_an(&d));
    let _ = std::fs::remove_dir_all(d.parent().unwrap());
}
