//! Màn Bóc tách chạy trong cửa sổ chính (máy chủ mô hình giả).

use super::*;

/// Bấm nút chạy ở thanh dưới. Mẫu Red Hat mở hộp xác nhận (nút xác nhận mang nhãn không kèm số, vd "Tiếp tục (1)" →
/// "Tiếp tục"): bấm tiếp để chạy; Cổ điển chạy ngay.
fn bam_chay(h: &mut egui_kittest::Harness<'_, UngDungChinh>, nhan: &str) {
    use egui_kittest::kittest::Queryable;
    use crate::chuc_nang::boc_tach::gui::{ket_qua, Hop};
    // Đã có kết quả: nút chạy cả thư mục mang nhãn "Chạy…" (hộp chọn file chưa OK / toàn bộ)
    let nhan = if nhan.starts_with("Tiếp tục") || nhan == "Chạy lại tất cả" { "Chạy…" } else { nhan };
    let bat_dau = std::time::Instant::now();
    while h.query_by_label(nhan).is_none() {
        assert!(bat_dau.elapsed() < std::time::Duration::from_secs(10), "không thấy nút {nhan}");
        std::thread::sleep(std::time::Duration::from_millis(20));
        h.run_steps(2);
    }
    h.get_by_label(nhan).click();
    h.run_steps(3);
    // Hộp chọn file: chờ đọc xong trạng thái OK rồi bấm "Chạy chưa OK và mới (n)"
    if matches!(h.state().boc_tach.hop, Some(Hop::ChonChay(_))) {
        let bat_dau = std::time::Instant::now();
        let can = loop {
            if let ket_qua::NguonOk::San { ok, .. } = h.state().boc_tach.nguon_ok() {
                break h.state().boc_tach.chi_so_theo_sheet(&ok, ket_qua::ChonSheet::ChuaOkHoacMoi).len();
            }
            assert!(bat_dau.elapsed() < std::time::Duration::from_secs(10), "hộp chọn file không đọc xong trạng thái");
            std::thread::sleep(std::time::Duration::from_millis(20));
            h.run_steps(2);
        };
        h.run_steps(2);
        h.get_by_label(&format!("Chạy chưa OK và mới ({})", crate::giao_dien::dinh_dang::so_nguyen(can))).click();
        h.run_steps(3);
        let bt = &h.state().boc_tach;
        assert!(bt.dang_chay() || bt.tong_ket.is_some() || bt.hop_license.is_some(), "chọn chạy chưa OK và mới phải chạy");
        return;
    }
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

/// Cấu hình › Kho đám mây › sửa mô hình Nội bộ: "Test kết nối" gọi máy chủ giả, máy chủ chỉ có 1 model nên model cũ (không
/// còn trên máy chủ) được thay bằng model đó; Lưu hộp rồi Lưu cấu hình thì Kho mô hình dùng ngay.
#[test]
fn cau_hinh_kho_mo_hinh_test_ket_noi_tu_dien_model_va_luu() {
    use egui_kittest::kittest::Queryable;
    const MODEL_MOI: &str = "5CD-AI/Vintern-1B-v3_5";
    let ds = serde_json::json!({ "object": "list", "data": [{ "id": MODEL_MOI }] }).to_string();
    let (dc, _nhan) = crate::chuc_nang::boc_tach::core::mo_hinh::tests::may_chu_gia(vec![(200, vec![], ds)]);
    let ma = NhaCungCap::NoiBo.ma();
    let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1100.0, 720.0)).build_eframe(move |cc| {
        cai_giao_dien(&cc.egui_ctx);
        let mut cfg = crate::chung::cau_hinh::CauHinh::default();
        let kho = cfg.boc_tach.ds_mo_hinh.iter_mut().find(|m| m.ma == ma).expect("Kho có mô hình Nội bộ");
        (kho.dia_chi, kho.model) = (dc.clone(), "model-cu-da-ngung".into());
        let mut app = UngDungChinh { man: Man::BocTach, cfg: cfg.clone(), khoa_bt: Default::default(), ..Default::default() };
        app.hop_cau_hinh = Some(crate::chuc_nang::cau_hinh::gui::hop_cau_hinh::HopCauHinh::moi(&cfg, crate::chuc_nang::cau_hinh::gui::hop_cau_hinh::TabCauHinh::KhoDamMay));
        app
    });
    h.run();
    h.get_all_by_label("Sửa mô hình").next().expect("dòng mô hình Nội bộ").click();
    h.run_steps(4);
    h.get_by_label("Test kết nối").click();
    for _ in 0..100 {
        h.run_steps(1);
        if h.query_all_by_value(MODEL_MOI).next().is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(h.query_all_by_value(MODEL_MOI).next().is_some(), "máy chủ 1 model → tự điền model vào ô Model");
    assert!(h.query_all_by_label_contains("Kết nối được · 1 model").next().is_some(), "hiện kết quả test");
    // Nút Lưu của hộp vẽ sau nút Lưu ở đầu trang
    h.get_all_by_label("Lưu").last().expect("nút Lưu của hộp").click();
    h.run_steps(4);
    let hop = h.state().hop_cau_hinh.as_ref().unwrap();
    assert_eq!(hop.nhap.boc_tach.ds_mo_hinh.iter().find(|m| m.ma == ma).map(|m| m.model.as_str()), Some(MODEL_MOI), "bản nháp đã nhận model mới");
    assert!(!hop.ds_doi().is_empty(), "có thay đổi chưa lưu");
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Lưu").click();
    h.run();
    assert_eq!(h.state().cfg.boc_tach.ds_mo_hinh.iter().find(|m| m.ma == ma).map(|m| m.model.as_str()), Some(MODEL_MOI), "Kho mô hình dùng model mới sau khi Lưu");
    assert!(h.state().hop_cau_hinh.as_ref().is_some_and(|x| x.ds_doi().is_empty()), "Lưu ở lại trang, hết thay đổi");
}

#[test]
fn boc_tach_chay_hang_loat_loi_loc_chay_lai_va_mo_lai() {
    use crate::chuc_nang::boc_tach::gui::ket_qua::TrangThai;
    use egui_kittest::kittest::Queryable;
    // VB01: 2 trang đọc; VB02: lỗi 500 ở trang đầu; VB03: 2 trang đọc
    let (d, cfg) = boc_tach_thu("hang_loat", vec![Ok(BT_FILE), Err(500), Ok(BT_FILE)]);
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
    (h.state_mut().boc_tach.mo_hinh_ok, h.state_mut().boc_tach.loai) = (true, Some(0));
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
    let (d, mut cfg) = boc_tach_thu("excel_sheet", vec![Ok(BT_FILE), Err(500), Ok(BT_FILE)]);
    let ok = serde_json::json!({ "ok": true }).to_string();
    let (dc_as, nhan_as) = crate::chuc_nang::boc_tach::core::mo_hinh::tests::may_chu_gia((0..6).map(|_| (200, vec![], ok.clone())).collect());
    // Profile Mặc định ghi vào Sheet Apps Script có sẵn trong Kho (URL Web app ở kho khoá, mã `sheet`)
    let ma_sheet = crate::chuc_nang::boc_tach::core::profile::MA_SHEET_CU;
    cfg.boc_tach.ds_sheet.push(crate::chuc_nang::boc_tach::core::profile::SheetKho { ma: ma_sheet.into(), ten: "Google Sheet".into(), link: String::new(), cach: crate::chung::cau_hinh::CachGhiSheet::AppsScript, file_khoa: String::new(), tab: String::new(), ds_tab: Vec::new() });
    cfg.boc_tach.ds_profile[0].sheet = vec![crate::chuc_nang::boc_tach::core::profile::SheetProfile::co_san(ma_sheet.into())];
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
    (h.state_mut().boc_tach.mo_hinh_ok, h.state_mut().boc_tach.loai) = (true, Some(0));
    h.run_steps(2);
    bam_chay(&mut h, "Bắt đầu");
    cho_boc_tach(&mut h, |s| !s.boc_tach.dang_chay() && s.boc_tach.tt.iter().all(|t| !matches!(t, TrangThai::Cho)));
    cho_boc_tach(&mut h, |s| s.boc_tach.sheet.first().is_some_and(|q| q.ds.trang_thai().so_dong == 3 && !q.ds.trang_thai().con_doi));
    // Excel cạnh thư mục nguồn: 3 dòng (1 lỗi), ngày giữ dạng chữ
    let f = crate::chuc_nang::boc_tach::core::excel::duong_dan(&d, "");
    assert!(matches!(&h.state().boc_tach.excel, Some(Ok(p)) if *p == f));
    let bang = crate::chuc_nang::muc_luc::core::doc_bang::doc(&f, None, 1).unwrap();
    assert_eq!(bang.dong.len(), 3);
    // Excel cùng cột với Google Sheet: Đường dẫn, Trạng thái, Độ tin cậy đứng đầu, không có cột Ô cần kiểm (ô cần kiểm
    // tô nền; mô hình không trả xác suất chữ, file qua quy tắc → không có điểm, vẫn OK)
    assert_eq!(&bang.tieu_de[..4], ["Đường dẫn", "Trạng thái", "Độ tin cậy", "Tên file"]);
    assert!(bang.dong[0][0].ends_with("VB01.pdf") && bang.dong[0][1] == "OK" && bang.dong[1][1] == "Lỗi");
    assert_eq!(bang.dong[0][2], "");
    let cot = |ten: &str| bang.tieu_de.iter().position(|t| t == ten).unwrap_or_else(|| panic!("thiếu cột {ten}"));
    assert_eq!((bang.dong[0][cot("Tên file")].as_str(), bang.dong[0][cot("Ngày tháng")].as_str(), bang.dong[0][cot("Người ký")].as_str()), ("VB01.pdf", "20/01/2015", "Trần Thị B"));
    assert!(bang.dong[1][cot("Lỗi bóc tách")].contains("500"));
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
    (h.state_mut().boc_tach.mo_hinh_ok, h.state_mut().boc_tach.loai) = (true, Some(0));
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
    (h.state_mut().boc_tach.mo_hinh_ok, h.state_mut().boc_tach.loai) = (true, Some(0));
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
    let (d, mut h, kt) = boc_tach_license("tru_luot", 5, vec![Ok(BT_FILE), Err(500), Err(500), Err(500), Err(500), Err(500)]);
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
    // Lần 1 đọc cả 3 file (VB02 lỗi 500 → chưa OK); lần 2 (chưa OK và mới) chỉ đọc VB02 và VB03 chưa có kết quả
    let (d, mut h, kt) = boc_tach_license("tiep_tuc", 10, vec![Ok(BT_FILE), Err(500), Ok(BT_FILE), Ok(BT_FILE), Ok(BT_FILE)]);
    let dem_dong = || std::fs::read_to_string(crate::chuc_nang::boc_tach::core::luu::file_jsonl(&d)).map_or(0, |s| s.lines().count());
    bam_chay(&mut h, "Bắt đầu");
    cho_boc_tach(&mut h, |s| !s.boc_tach.dang_chay() && s.boc_tach.tt.iter().all(|t| !matches!(t, TrangThai::Cho)));
    h.state_mut().boc_tach.tong_ket = None;
    // Mô phỏng mở lại khi VB03 chưa đọc (tắt app giữa chừng, chưa ghi Excel): không có Sheet / Excel → trạng thái theo
    // kết quả trên máy
    h.state_mut().boc_tach.tt[2] = TrangThai::Cho;
    if let Some(Ok(f)) = h.state().boc_tach.excel.clone() {
        std::fs::remove_file(f).unwrap();
    }
    h.run_steps(2);
    // Lượt của lần 1 ghi lên trạm ở luồng nền: chờ xong rồi mới chụp số lượt (không thì lần sau thấy +2)
    let _ = kt.moc().recv_timeout(Duration::from_secs(5));
    let (truoc, luot) = (dem_dong(), kt.luot().unwrap().0);
    bam_chay(&mut h, "Tiếp tục (1)");
    cho_boc_tach(&mut h, |s| !s.boc_tach.dang_chay() && matches!(s.boc_tach.tt[2], TrangThai::Xong(_)) && matches!(s.boc_tach.tt[1], TrangThai::Xong(_)));
    assert_eq!(dem_dong(), truoc + 2, "chỉ đọc VB02 (chưa OK) và VB03 (chưa có kết quả), không đọc lại VB01 đã OK");
    h.state_mut().boc_tach.tong_ket = None;
    let _ = kt.moc().recv_timeout(Duration::from_secs(5));
    // Chạy lại toàn bộ (hộp chọn) → hộp xác nhận; Huỷ → không đọc, không trừ lượt
    h.run_steps(2);
    let luot_sau_tiep_tuc = kt.luot().unwrap().0;
    assert_eq!(luot_sau_tiep_tuc, luot + 1, "Tiếp tục = 1 lượt");
    h.get_by_label("Chạy…").click();
    // Hộp chọn đọc trạng thái OK ở luồng nền trước khi hiện các nút (máy bận thì lâu hơn vài khung hình): chờ nút có,
    // rồi cho hộp đổi cỡ xong mới bấm để cú bấm không rơi ra ngoài hộp
    for _ in 0..750 {
        if h.query_by_label("Chạy lại toàn bộ (3)").is_some() {
            break;
        }
        h.run_steps(1);
        std::thread::sleep(Duration::from_millis(20));
    }
    h.run_steps(3);
    h.get_by_label("Chạy lại toàn bộ (3)").click();
    cho_boc_tach(&mut h, |s| matches!(s.boc_tach.hop, Some(crate::chuc_nang::boc_tach::gui::Hop::XacNhanChayLai)));
    h.run_steps(3);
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
    let (d, mut h, _) = boc_tach_license("dong_app", 10, vec![Ok(BT_FILE), Ok(BT_FILE), Ok(BT_FILE)]);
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
    let (d, mut h, _) = boc_tach_license("reocr", 10, vec![Ok(BT_FILE), Err(500), Ok(BT_FILE), Ok(BT_FILE)]);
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
    let cot_so = bang.tieu_de.iter().position(|t| t == "Số, ký hiệu").expect("cột Số, ký hiệu");
    assert_eq!(bang.dong[1][cot_so], "15/TTr-TCKH", "Excel cập nhật dòng VB02");
    let _ = std::fs::remove_dir_all(crate::chung::du_lieu_an::thu_muc_an(&d));
    let _ = std::fs::remove_dir_all(d.parent().unwrap());
}

#[test]
fn boc_tach_xoa_hoac_sua_loai_giua_chung_khong_treo_khong_lech_cot() {
    use crate::chuc_nang::boc_tach::gui::ket_qua::TrangThai;
    let (d, mut h, _) = boc_tach_license("doi_loai", 10, vec![Ok(BT_FILE), Ok(BT_FILE), Ok(BT_FILE)]);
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

/// Đổi qua lại hai profile (một profile tên dài, ghi Google Sheet) ở cửa sổ hẹp: khối đầu vào dài hơn cửa sổ chỉ bị cắt ở
/// mép, không kéo giãn cả màn — nút thu phóng của khung PDF và nút Bắt đầu vẫn nằm trong cửa sổ.
#[test]
fn doi_profile_cua_so_hep_khung_pdf_khong_tran_phai() {
    use crate::chuc_nang::boc_tach::core::profile::{NguonProfile, ProfileBocTach, SheetProfile, ViTriNguon};
    use egui_kittest::kittest::Queryable;
    let d = std::env::temp_dir().join(format!("dema4_doi_pf_hep_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let (a, b) = (d.join("HS-A"), d.join("Ho_so_luu_tru_phong_tai_chinh_ke_hoach_nam_2015"));
    std::fs::create_dir_all(&a).unwrap();
    std::fs::create_dir_all(&b).unwrap();
    crate::chung::thu_nghiem::tao_pdf(&a.join("A01.pdf"), 2);
    crate::chung::thu_nghiem::tao_pdf(&b.join("To_trinh_so_15_TTr_TCKH_phe_duyet_du_toan_kinh_phi_hoat_dong_nam_2015_ban_chinh_thuc.pdf"), 3);
    let nguon = |p: &std::path::Path| vec![NguonProfile::moi(ViTriNguon::May { thu_muc: p.display().to_string() })];
    let mut cfg = crate::chung::cau_hinh::CauHinh::default();
    cfg.boc_tach.ds_profile.push(ProfileBocTach { ma: "pa".into(), ten: "Hồ sơ A".into(), dung: true, nguon: nguon(&a), ..ProfileBocTach::nhanh() });
    let sheet = SheetProfile { ma: String::new(), tab: String::new(), bat: true, tao_moi: true, ten_moi: String::new(), link: String::new() };
    cfg.boc_tach.ds_profile.push(ProfileBocTach { ma: "pb".into(), ten: "Văn bản hành chính phòng Tài chính - Kế hoạch".into(), dung: true, nguon: nguon(&b), sheet: vec![sheet], ..ProfileBocTach::nhanh() });
    cfg.boc_tach.profile_chon = "pa".into();
    let rong = 900.0;
    let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(rong, 700.0)).build_eframe(move |cc| {
        cai_giao_dien(&cc.egui_ctx);
        UngDungChinh { man: Man::BocTach, cfg: cfg.clone(), ..Default::default() }
    });
    let cho = |h: &mut egui_kittest::Harness<'_, UngDungChinh>| {
        let t = std::time::Instant::now();
        loop {
            h.run_steps(1);
            std::thread::sleep(std::time::Duration::from_millis(20));
            if (!h.state().boc_tach.files.is_empty() && t.elapsed() > std::time::Duration::from_millis(600)) || t.elapsed() > std::time::Duration::from_secs(10) {
                break;
            }
        }
        h.run_steps(3);
    };
    cho(&mut h);
    for ma in ["pb", "pa", "pb"] {
        let ctx = h.ctx.clone();
        let s = h.state_mut();
        s.boc_tach.chon_profile(ma, &mut s.cfg.boc_tach, &ctx);
        cho(&mut h);
        assert!(!h.state().boc_tach.files.is_empty(), "{ma}: đã nạp PDF nguồn");
        for nhan in ["Phóng to", "Bắt đầu"] {
            let r = h.get_by_label(nhan).rect();
            assert!(r.right() <= rong + 0.5, "{ma}: «{nhan}» tràn khỏi cửa sổ: {r:?}");
        }
    }
    let _ = std::fs::remove_dir_all(&d);
}

/// Chạy thật nối mọi bước với 1 PDF: bóc tách (mô hình + OCR + điểm tin cậy theo cấu hình) → ghi Excel và Google Sheet
/// → sửa 1 ô, Lưu → bấm "Đẩy lên" › "Xoá và ghi lại" → sửa ô đó trên Sheet → bấm "Kéo về" › "Nhận bản Sheet" → app và Excel nhận
/// giá trị Sheet → Kéo về lần nữa: không còn gì khác. Dùng 1 lượt license.
/// DEMA4_E2E_THU_MUC=<thư mục 1 PDF> DEMA4_E2E_CFG=<.sohoa-sm.cfg> DEMA4_E2E_SHEET=<link Sheet thử> DEMA4_E2E_TAB=<tab>
/// DEMA4_E2E_EXCEL=<file .xlsx ghi ra> DEMA4_E2E_SA=<khoá service account ghi Sheet>
#[test]
#[ignore]
fn boc_tach_that_1_pdf_excel_sheet_day_len_keo_ve() {
    use crate::chuc_nang::boc_tach::gui::ket_qua::{HuongDongBo, SheetChon, TrangThai};
    use egui_kittest::kittest::Queryable;
    let bien = |k: &str| std::env::var(k).unwrap_or_else(|_| panic!("thiếu {k}"));
    let (thu_muc, link, tab, excel) = (bien("DEMA4_E2E_THU_MUC"), bien("DEMA4_E2E_SHEET"), bien("DEMA4_E2E_TAB"), PathBuf::from(bien("DEMA4_E2E_EXCEL")));
    let _ = std::fs::remove_file(&excel);
    let mut cfg = crate::chung::cau_hinh::CauHinh::phan_tich(&std::fs::read_to_string(bien("DEMA4_E2E_CFG")).unwrap());
    // Đọc trực tiếp (không gửi lô Vertex: kết quả về sau vài phút tới 24 giờ)
    cfg.boc_tach.ds_profile.iter_mut().for_each(|p| p.lo = false);
    cfg.boc_tach.profile_nhanh.lo = false;
    // Test chạy trong thư mục dữ liệu tạm (không có phiên đăng nhập Google của app) → ghi Sheet bằng khoá service account
    if let Ok(sa) = std::env::var("DEMA4_E2E_SA") {
        cfg.boc_tach.drive_sheet.email.clear();
        cfg.boc_tach.drive_sheet.file_khoa = sa;
    }
    let cfg_bt = cfg.boc_tach.clone();
    let kt = crate::chung::license::KiemTra::that();
    kt.mo_app();
    let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1400.0, 900.0)).build_eframe(move |cc| {
        cai_giao_dien(&cc.egui_ctx);
        let mut app = UngDungChinh { man: Man::BocTach, cfg: cfg.clone(), ..Default::default() };
        app.boc_tach.license = kt.clone();
        app
    });
    let ctx = h.ctx.clone();
    let cho = |h: &mut egui_kittest::Harness<'_, UngDungChinh>, giay: u64, viec: &str, xong: &dyn Fn(&UngDungChinh) -> bool| {
        let het = std::time::Instant::now() + Duration::from_secs(giay);
        while std::time::Instant::now() < het {
            h.run_steps(1);
            if xong(h.state()) {
                return;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        let bt = &h.state().boc_tach;
        panic!("quá thời gian chờ: {viec} · Sheet {:?} xin_bang={:?} · tin {:?}", bt.sheet.first().map(|x| x.ds.trang_thai()), bt.sheet.first().map(|x| x.ds.xin_bang()), bt.kq.tin_dong_bo);
    };
    let bam = |h: &mut egui_kittest::Harness<'_, UngDungChinh>, nhan: &str| {
        let bd = std::time::Instant::now();
        while h.query_by_label(nhan).is_none() {
            assert!(bd.elapsed() < Duration::from_secs(20), "không thấy nút {nhan}");
            std::thread::sleep(Duration::from_millis(50));
            h.run_steps(2);
        }
        h.get_by_label(nhan).click();
        h.run_steps(3);
    };
    let sheet_ghi_xong = |s: &UngDungChinh| s.boc_tach.sheet.first().is_some_and(|x| !x.ds.con_cho() && x.ds.trang_thai().lan_ghi.is_some() && !x.ds.trang_thai().con_doi);

    // 1. Bóc tách 1 file, ghi Excel + Sheet chọn
    h.state_mut().boc_tach.chon_thu_muc(thu_muc.clone(), &ctx);
    cho(&mut h, 60, "liệt kê PDF", &|s| !s.boc_tach.files.is_empty());
    assert_eq!(h.state().boc_tach.files.len(), 1, "thư mục phải có đúng 1 PDF");
    {
        let bt = &mut h.state_mut().boc_tach;
        bt.mo_hinh_ok = true;
        bt.loai = bt.ds_loai.iter().position(|l| l.ten == "Văn bản hành chính");
        bt.excel_chon = Some(excel.clone());
        bt.sheet_dich = Some(SheetChon { ten: String::new(), link: link.clone(), tab: tab.clone() });
    }
    h.run_steps(2);
    bam_chay(&mut h, "Bắt đầu");
    cho(&mut h, 600, "bóc tách", &|s| !s.boc_tach.dang_chay() && s.boc_tach.tt.iter().all(|t| !matches!(t, TrangThai::Cho)));
    let b = match &h.state().boc_tach.tt[0] {
        TrangThai::Xong(b) => b.clone(),
        t => panic!("bóc tách không xong: {t:?}"),
    };
    let loai = h.state().boc_tach.loai_chon().unwrap().clone();
    eprintln!("1. bóc: {}/{} trường · điểm {:?} · vùng {} · {:.1}s", b.gia_tri.values().filter(|v| !v.is_empty()).count(), loai.truong.len(), b.diem.values().map(|d| d.diem).collect::<Vec<_>>(), b.vung.len(), b.giay);
    {
        let bt = &h.state().boc_tach;
        eprintln!("   Sheet: {} đích · lỗi tạo {:?} · {:?}", bt.sheet.len(), bt.loi_sheet, bt.sheet.first().map(|x| x.ds.trang_thai()));
    }
    cho(&mut h, 180, "ghi Sheet lần đầu", &sheet_ghi_xong);
    assert!(h.state().boc_tach.sheet[0].ds.trang_thai().loi.is_none(), "{:?}", h.state().boc_tach.sheet[0].ds.trang_thai().loi);
    assert!(excel.exists(), "Excel: {:?}", h.state().boc_tach.excel);
    let d = crate::chuc_nang::boc_tach::gui::ket_qua::dich_sa(&cfg_bt, &link, &tab).unwrap();
    let khoa = h.state().boc_tach.khoa_file(0, &h.state().boc_tach.files[0].ten);
    let dong_sheet = |d: &crate::chuc_nang::boc_tach::core::sheet::DichSheet| -> (Vec<String>, Vec<String>) {
        let bang = d.doc_bang().unwrap();
        let r = bang.iter().find(|r| r.first() == Some(&khoa)).cloned().unwrap_or_else(|| panic!("Sheet không có dòng {khoa}"));
        (bang[0].clone(), r)
    };
    let (td, _) = dong_sheet(&d);
    eprintln!("   Excel + Sheet đã ghi ({} cột)", td.len());

    // 2. Sửa 1 ô (như Lưu) → Đẩy lên › Xoá và ghi lại
    let t = &loai.truong[1];
    let k = td.iter().position(|c| *c == t.ten_cot).unwrap();
    if let TrangThai::Xong(b) = &mut h.state_mut().boc_tach.tt[0] {
        b.gia_tri.insert(t.bien.clone(), "E2E-SUA-APP".into());
        b.sua.push(t.bien.clone());
        b.chua_day = true;
    }
    bam(&mut h, "Đẩy lên (1)");
    // Đẩy lên ghi lại cả tab theo bảng: hỏi ngay, không so với Sheet
    cho(&mut h, 60, "hộp Đẩy lên", &|s| s.boc_tach.kq.xac_nhan.is_some());
    let x = h.state().boc_tach.kq.xac_nhan.as_ref().unwrap();
    assert_eq!((x.huong, x.so_file, x.so_truong), (HuongDongBo::Day, h.state().boc_tach.files.len(), None));
    bam(&mut h, "Xoá và ghi lại");
    assert!(h.state().boc_tach.kq.xac_nhan.is_none());
    cho(&mut h, 120, "ghi Sheet sau Đẩy lên", &sheet_ghi_xong);
    assert_eq!(dong_sheet(&d).1[k], "E2E-SUA-APP", "Sheet nhận giá trị Đẩy lên");
    eprintln!("2. Đẩy lên: Sheet có giá trị vừa sửa · {:?}", h.state().boc_tach.kq.tin_dong_bo);

    // 3. Sửa ô đó trên Sheet → Kéo về › Nhận bản Sheet
    let mut bang = d.doc_bang().unwrap();
    let r = bang.iter().position(|r| r.first() == Some(&khoa)).unwrap();
    bang[r][k] = "E2E-SUA-SHEET".into();
    d.ghi_lai(&bang[0], &bang[1..]).unwrap();
    bam(&mut h, "Kéo về");
    cho(&mut h, 60, "so sánh Kéo về", &|s| s.boc_tach.kq.xac_nhan.is_some());
    let x = h.state().boc_tach.kq.xac_nhan.as_ref().unwrap();
    assert_eq!((x.huong, x.so_file, x.so_truong), (HuongDongBo::Keo, 1, Some(1)));
    bam(&mut h, "Nhận bản Sheet");
    let TrangThai::Xong(b) = &h.state().boc_tach.tt[0] else { unreachable!() };
    assert_eq!((b.gia_tri[&t.bien].as_str(), b.diem[&t.bien].diem), ("E2E-SUA-SHEET", 100));
    let ex = crate::chuc_nang::boc_tach::core::excel::doc_bang_tab(&excel, &h.state().boc_tach.tab_excel_ghi()).unwrap();
    assert!(ex.iter().any(|r| r.iter().any(|o| o == "E2E-SUA-SHEET")), "Excel nhận giá trị Kéo về");
    eprintln!("3. Kéo về: app + Excel có giá trị sửa trên Sheet");

    // 4. Kéo về lần nữa: không còn khác
    bam(&mut h, "Kéo về");
    cho(&mut h, 60, "so sánh Kéo về lần 2", &|s| s.boc_tach.kq.xac_nhan.is_some());
    let x = h.state().boc_tach.kq.xac_nhan.as_ref().unwrap();
    assert_eq!((x.so_file, x.so_truong), (0, Some(0)));
    bam(&mut h, "Huỷ");
    eprintln!("4. Kéo về lần 2: 0 file khác · Huỷ đóng hộp");
    let _ = std::fs::remove_dir_all(crate::chung::du_lieu_an::thu_muc_an(Path::new(&thu_muc)));
}
